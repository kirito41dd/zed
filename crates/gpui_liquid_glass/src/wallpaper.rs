//! 同一幅画在窗口下方保持清晰，透过阅读区时使用预先渲染的柔焦版本。
//! 长列表的卡片只裁剪图片，不采集文字或触发额外的全屏合成。
use crate::{Foreground, bounded, foreground::luminance};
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
        let blur = width.max(height) as f32 * (12. / 1600.);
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
    /// 区域坐标为窗口逻辑像素。取柔焦壁纸的分位亮度，忽略点状高光。
    /// 仅适用于不透明壁纸直接承托的元素，不读取窗口、文字或纹理附件。
    pub fn foreground(&self, area: Bounds<Pixels>, previous: Foreground) -> Foreground {
        self.range(area)
            .map_or(previous, |(low, high)| previous.choose(low, high))
    }

    /// 为直接悬浮在插画上的短标题组选择字色。只在明暗混杂时为这一区域调整底色。
    pub fn protect(
        &self,
        base: Div,
        area: Bounds<Pixels>,
        previous: Foreground,
    ) -> (Div, Foreground) {
        let Some((low, high)) = self.range(area) else {
            return (base, previous);
        };
        let ink = previous.choose(low, high);
        let Some(shadow) = ink.protection(low, high) else {
            return (base, ink);
        };
        let veil = canvas(
            |_, _, _| (),
            move |_, _, window, _| {
                window.paint_drop_shadows(area, Corners::all(px(30.)), &[shadow]);
            },
        )
        .absolute()
        .inset_0()
        .size_full();
        (base.child(veil), ink)
    }

    fn range(&self, area: Bounds<Pixels>) -> Option<(f32, f32)> {
        let area = area.intersect(&self.bounds);
        if area.is_empty() {
            return None;
        }
        let data = self.art.soft.as_bytes(0)?;
        let extent = self.art.soft.size(0);
        let to_pixel = |start: Pixels,
                        length: Pixels,
                        origin: Pixels,
                        total: Pixels,
                        pixels: DevicePixels,
                        t: f32| {
            let value = f32::from(start - origin + length * t) / f32::from(total);
            ((value * pixels.0 as f32) as usize).min((pixels.0 - 1).max(0) as usize)
        };
        let mut levels = [0.; 45];
        for (i, sample) in levels.iter_mut().enumerate() {
            let x = to_pixel(
                area.left(),
                area.size.width,
                self.bounds.left(),
                self.bounds.size.width,
                extent.width,
                ((i % 9) as f32 + 0.5) / 9.,
            );
            let y = to_pixel(
                area.top(),
                area.size.height,
                self.bounds.top(),
                self.bounds.size.height,
                extent.height,
                ((i / 9) as f32 + 0.5) / 5.,
            );
            let offset = (y * extent.width.0 as usize + x) * 4;
            // GPUI 的 SVG 光栅图以 BGRA 存储。
            let &[b, g, r, _] = data.get(offset..offset + 4)? else {
                return None;
            };
            *sample = luminance([r, g, b].map(|byte| f32::from(byte) / 255.));
        }
        levels.sort_unstable_by(f32::total_cmp);
        Some((levels[4], levels[40]))
    }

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

    /// 遮住悬浮导航上方空隙里的半行正文。只在导航上沿内侧渐隐，
    /// 让栏内其余区域直接采样滚动内容，避免取到一整块静止壁纸。
    pub fn scroll_edge(&self, base: Div, bar_top: Pixels, amount: f32) -> Div {
        let amount = bounded(amount, 0., 1.);
        if amount == 0. {
            return base;
        }
        let frame = self.bounds;
        const BANDS: usize = 8;
        let step = px(2.);
        let bands = (0..BANDS).map(|i| {
            let image = self.art.clear.clone();
            let height = if i == 0 { bar_top.max(px(0.)) } else { step };
            let opacity =
                amount * (1. + (std::f32::consts::PI * i as f32 / BANDS as f32).cos()) * 0.5;
            div().w_full().h(height).flex_none().opacity(opacity).child(
                canvas(
                    |_, _, _| (),
                    move |bounds, _, window, _| {
                        if let Err(error) = window.paint_image(
                            bounds,
                            frame,
                            Corners::default(),
                            image.clone(),
                            0,
                            false,
                        ) {
                            eprintln!("无法绘制顶部壁纸，保留原来的画面。{error}");
                        }
                    },
                )
                .size_full(),
            )
        });
        base.child(
            div()
                .absolute()
                .top_0()
                .left_0()
                .w_full()
                .flex()
                .flex_col()
                .children(bands),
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
                let corners = frost_corners(top, bottom);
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

// 柔焦底片左右对称。仅与支持 backdrop 的渲染器配对时，右边两项保留为
// 负的 1:2 标记。GPUI 会缩放半径，渲染器可直接取得设备比例，左边仍是实际圆角。
// 纵向裁切时保留 0 半径，避免把视口裁切线当成需要渐隐的卡片边缘。
fn frost_corners(top: Pixels, bottom: Pixels) -> Corners<Pixels> {
    let feather = cfg!(feature = "backdrop");
    Corners {
        top_left: top,
        bottom_left: bottom,
        top_right: if feather { px(-1.) } else { top },
        bottom_right: if feather { px(-2.) } else { bottom },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frost_preserves_clipped_ends_and_device_scale() {
        for (top, bottom) in [(27., 27.), (0., 27.), (27., 0.), (0., 0.)] {
            for scale in [1., 1.5, 2.] {
                let corners = frost_corners(px(top), px(bottom))
                    .clamp_radii_for_quad_size(size(px(320.), px(180.)))
                    .scale(scale);
                assert_eq!(corners.top_left, px(top).scale(scale));
                assert_eq!(corners.bottom_left, px(bottom).scale(scale));
                if cfg!(feature = "backdrop") {
                    assert_eq!(corners.top_right, px(-1.).scale(scale));
                    assert_eq!(corners.bottom_right, corners.top_right * 2.);
                } else {
                    assert_eq!(corners.top_right, corners.top_left);
                    assert_eq!(corners.bottom_right, corners.bottom_left);
                }
            }
        }
    }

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
