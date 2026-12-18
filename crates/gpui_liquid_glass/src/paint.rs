use super::{Appearance, Glass, Wallpaper};
use gpui::{
    BorderStyle, Canvas, Styled, canvas, fill, hsla, linear_color_stop, linear_gradient, px, rgb,
    rgba,
};

// GPUI 0.3.15 的画面原语没有自定义数据槽。独占宽度为零的虚线边框作为
// 材质通道，背景仍携带正常的回退色。普通控件的可见颜色从不参与匹配。
// 材质层必须保持单个矩形，圆角由后处理计算，防止 GPUI 分割圆角后打乱取样顺序。
const PANEL: f32 = 0.8125;
const UNTINTED_PANEL: f32 = 0.78125;
const SILK: f32 = 0.84375;
const BANNER: f32 = 0.875;

// 阅读底色与柔焦底片分别绘制，沿用相同的渐隐宽度。渐变自身携带颜色与透明度。
#[cfg(feature = "kit")]
pub(super) fn paper(radius: f32, wash: gpui::Background) -> Canvas<()> {
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            // 还原透明边框占用的一个逻辑像素，与底片共用卡片外框。
            let mut quad = fill(bounds.dilate(px(1.)), wash);
            quad.border_style = BorderStyle::Dashed;
            quad.border_color = hsla(0.75, radius / 128., window.scale_factor() / 8., 1.);
            window.paint_quad(quad);
        },
    )
    .absolute()
    .inset_0()
    .size_full()
}

// 静止控件只画倒角的反射光。零透明度图元会被 GPUI 丢弃，保留最小可见
// 底色以携带像素比例。父级透明度由边框 alpha 独立传递，不影响曲面尺寸。
#[cfg(feature = "kit")]
pub(super) fn rim(radius: f32, strength: f32, inset: f32) -> Canvas<()> {
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let bounds = bounds.dilate(px(inset));
            let mut quad = fill(bounds, hsla(window.scale_factor() / 8., 0., 1., 1. / 255.));
            quad.border_style = BorderStyle::Dashed;
            quad.border_color = hsla(0.90625, radius / 128., strength, 1.);
            window.paint_quad(quad);
        },
    )
    .absolute()
    .inset_0()
    .size_full()
}

impl Glass {
    /// 放在相对定位容器内、所有前景内容之前。不创建热区，不修改焦点。
    pub fn layer(self, appearance: Appearance) -> Canvas<()> {
        canvas(
            |_, _, _| (),
            move |bounds, _, window, _| {
                if appearance == Appearance::Solid {
                    window.paint_quad(
                        fill(bounds, rgb(if self.dark { 0x15243e } else { 0xffffff }))
                            .corner_radii(px(self.radius)),
                    );
                    return;
                }
                if !cfg!(feature = "backdrop") {
                    let pearly = if self.dark {
                        linear_gradient(
                            152.,
                            linear_color_stop(rgba(0x192f55ed), 0.),
                            linear_color_stop(rgba(0x0d1d39ef), 1.),
                        )
                    } else {
                        linear_gradient(
                            152.,
                            linear_color_stop(rgba(0xffffffed), 0.),
                            linear_color_stop(rgba(0xf1f8ffdb), 1.),
                        )
                    };
                    window.paint_quad(
                        fill(bounds, pearly)
                            .corner_radii(px(self.radius))
                            .border_widths(px(1.))
                            .border_color(rgba(0xffffffeb)),
                    );
                    return;
                }
                // 纯黑和纯白的色相、饱和度不会影响回退色。用这两个分量
                // 保存光学参数，避免为每个 GPUI 图元扩充数据结构。
                let mut quad = fill(
                    bounds,
                    hsla(
                        self.refraction * 0.5,
                        self.shadow * 0.5,
                        if self.dark { 0. } else { 1. },
                        236. / 255.,
                    ),
                );
                quad.border_style = BorderStyle::Dashed;
                quad.border_color = hsla(
                    if self.untinted { UNTINTED_PANEL } else { PANEL },
                    self.radius / 128.,
                    self.frost,
                    window.scale_factor() / 8.,
                );
                window.paint_quad(quad);
            },
        )
        .absolute()
        .inset_0()
        .size_full()
    }
}

impl Wallpaper {
    /// 占满父容器，背景的实际高度由父容器控制。
    pub fn layer(self) -> Canvas<()> {
        canvas(
            |_, _, _| (),
            move |bounds, _, window, _| {
                let (a, b, marker) = match self {
                    Self::Silk(light) => (
                        0xbddaff,
                        0xeadffe,
                        hsla(SILK, 0.5 + light.x * 0.5, 0.5 + light.y * 0.5, 0.),
                    ),
                    Self::Banner => (0xdbeaff, 0xeff4fc, hsla(BANNER, 0.5, 0.5, 0.)),
                };
                let angle = if matches!(self, Self::Banner) {
                    180.
                } else {
                    157.
                };
                let gradient = linear_gradient(
                    angle,
                    linear_color_stop(rgb(a), 0.),
                    linear_color_stop(rgb(b), 1.),
                );
                let mut quad = fill(bounds, gradient);
                if cfg!(feature = "backdrop") {
                    quad.border_style = BorderStyle::Dashed;
                    quad.border_color = marker;
                }
                window.paint_quad(quad);
            },
        )
        .absolute()
        .inset_0()
        .size_full()
    }
}
