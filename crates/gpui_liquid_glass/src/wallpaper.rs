//! 同一幅画在窗口下方保持清晰，透过阅读区时使用预先渲染的柔焦版本。
//! 长列表的卡片只裁剪图片，不采集文字或触发额外的全屏合成。
use crate::bounded;
use gpui::{
    App, Bounds, Corners, DevicePixels, Div, ParentElement, Pixels, Point, RenderImage, Size,
    Styled, SvgSize, Window, canvas, div, img, point, px, size,
};
use std::sync::Arc;

#[derive(Clone, Copy)]
struct Crop {
    width: f32,
    height: f32,
    anchor: (f32, f32),
}

impl Crop {
    fn frame(self, viewport: Size<Pixels>, pointer: Option<Point<Pixels>>) -> Bounds<Pixels> {
        let width = f32::from(viewport.width);
        let height = f32::from(viewport.height);
        let scale = (width / self.width).max(height / self.height)
            * if pointer.is_some() { 1.03 } else { 1. };
        let size = size(px(self.width * scale), px(self.height * scale));
        let offset = |extent: f32, drawn: Pixels, anchor: f32, cursor: Option<Pixels>| {
            let gap = (extent - f32::from(drawn)).min(0.);
            let shift = cursor.map_or(0., |v| (extent * 0.5 - f32::from(v)) * 0.02);
            px((gap * anchor + shift).clamp(gap, 0.))
        };
        let origin = point(
            offset(width, size.width, self.anchor.0, pointer.map(|p| p.x)),
            offset(height, size.height, self.anchor.1, pointer.map(|p| p.y)),
        );
        Bounds::new(origin, size)
    }
}

/// 由应用缓存。同一主题的多个窗口可以共用一份插画。
pub struct GlassWallpaper {
    clear: Arc<RenderImage>,
    soft: Arc<RenderImage>,
    crop: Crop,
}

impl GlassWallpaper {
    /// 传入受信任的应用内 SVG 和画布尺寸。每边上限为 4096 个像素。
    pub fn from_svg(art: &str, width: i32, height: i32, cx: &App) -> gpui::Result<Self> {
        if !(1..=4096).contains(&width) || !(1..=4096).contains(&height) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "壁纸宽高应在 1 到 4096 之间",
            )
            .into());
        }
        let renderer = cx.svg_renderer();
        let rasterize = |svg: &str, divisor: i32| {
            let extent = size(
                DevicePixels((width / divisor).max(1)),
                DevicePixels((height / divisor).max(1)),
            );
            renderer.render_parsed(
                &renderer.parse_svg(svg.as_bytes())?,
                SvgSize::ExactSize(extent),
            )
        };
        // XML 声明和 DOCTYPE 不能嵌进外层的 svg 标签。
        let clear = rasterize(art, 1)?;
        let art = art
            .find("<svg")
            .and_then(|start| art.get(start..))
            .ok_or_else(|| {
                std::io::Error::new(std::io::ErrorKind::InvalidData, "缺少 SVG 根元素")
            })?;
        let blur = width.max(height) as f32 * (14. / 1600.);
        let soft = format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}">
                <defs><filter id="gpui-wallpaper-frost"><feGaussianBlur stdDeviation="{blur}"/></filter></defs>
                <g filter="url(#gpui-wallpaper-frost)">{art}</g>
            </svg>"##
        );
        Ok(Self {
            clear,
            soft: rasterize(&soft, 4)?,
            crop: Crop {
                width: width as f32,
                height: height as f32,
                anchor: (0.5, 0.5),
            },
        })
    }

    /// 画面超出视口时的取景位置。0 为左端或顶端，1 为右端或底端。
    #[must_use]
    pub fn anchor(mut self, x: f32, y: f32) -> Self {
        self.crop.anchor = (bounded(x, 0.5, 1.), bounded(y, 0.5, 1.));
        self
    }

    /// 在每帧开始时计算一次，让清晰层和所有卡片使用同一坐标。
    pub fn frame(&self, window: &Window, follow_pointer: bool) -> WallpaperFrame<'_> {
        WallpaperFrame {
            art: self,
            bounds: self.crop.frame(
                window.viewport_size(),
                follow_pointer.then(|| window.mouse_position()),
            ),
        }
    }
}

pub struct WallpaperFrame<'a> {
    art: &'a GlassWallpaper,
    bounds: Bounds<Pixels>,
}

impl WallpaperFrame<'_> {
    pub fn background(&self, base: Div, opacity: f32) -> Div {
        let area = self.bounds;
        base.child(
            img(self.art.clear.clone())
                .absolute()
                .left(area.origin.x)
                .top(area.origin.y)
                .w(area.size.width)
                .h(area.size.height)
                .opacity(bounded(opacity, 1., 1.)),
        )
    }

    /// 传入与外框一致的圆角。底片按照当前滚动后的位置取景，无需监听滚动事件。
    pub fn frost(&self, layout: Div, radius: f32) -> Div {
        let image = self.art.soft.clone();
        let frame = self.bounds;
        let underlay = canvas(
            |_, _, _| (),
            move |bounds, _, window, _| {
                if bounds.intersect(&window.content_mask().bounds).is_empty() {
                    return;
                }
                // 超长正文跨出窗口时，裁切线不应再次出现卡片的圆角。
                let radius = px(bounded(radius, 0., 128.));
                let top = if bounds.top() < frame.top() {
                    px(0.)
                } else {
                    radius
                };
                let bottom = if bounds.bottom() > frame.bottom() {
                    px(0.)
                } else {
                    radius
                };
                let corners = Corners {
                    top_left: top,
                    top_right: top,
                    bottom_left: bottom,
                    bottom_right: bottom,
                };
                if let Err(error) =
                    window.paint_image(bounds, frame, corners, image.clone(), 0, false)
                {
                    eprintln!("无法绘制柔焦壁纸，已保留阅读底色。{error}");
                }
            },
        )
        .absolute()
        .inset_0()
        .size_full();
        div()
            .relative()
            .flex()
            .items_stretch()
            .w_full()
            .min_w_0()
            .flex_none()
            .child(underlay)
            .child(layout)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crop_covers_all_viewports_and_limits_parallax() {
        let crop = Crop {
            width: 1600.,
            height: 1000.,
            anchor: (0.98, 0.22),
        };
        for (width, height) in [(320., 720.), (1920., 800.), (0., 0.)] {
            let viewport = size(px(width), px(height));
            for pointer in [
                None,
                Some(point(px(-9999.), px(9999.))),
                Some(point(px(1e6), px(-1e6))),
            ] {
                let bounds = crop.frame(viewport, pointer);
                assert!(bounds.left() <= px(0.) && bounds.top() <= px(0.));
                assert!(bounds.right() >= px(width - 0.01) && bounds.bottom() >= px(height - 0.01));
            }
        }
    }
}
