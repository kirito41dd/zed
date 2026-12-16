use super::{Appearance, Glass, Wallpaper};
use gpui::{
    BorderStyle, Canvas, Styled, canvas, fill, hsla, linear_color_stop, linear_gradient, px, rgb,
    rgba,
};

// GPUI 0.3.15 的画面原语没有自定义数据槽。独占宽度为零的虚线边框作为
// 材质通道，背景仍携带正常的回退色。普通控件的可见颜色从不参与匹配。
// 材质层必须保持单个矩形，圆角由后处理计算，防止 GPUI 分割圆角后打乱取样顺序。
const PANEL: f32 = 0.8125;
const SILK: f32 = 0.84375;
const BANNER: f32 = 0.875;

impl Glass {
    /// 放在相对定位容器内、所有前景内容之前。不创建热区，不修改焦点。
    pub fn layer(self, appearance: Appearance) -> Canvas<()> {
        canvas(
            |_, _, _| (),
            move |bounds, _, window, _| {
                if appearance == Appearance::Solid {
                    window.paint_quad(fill(bounds, rgb(0xffffff)).corner_radii(px(self.radius)));
                    return;
                }
                if !cfg!(feature = "backdrop") {
                    let pearly = linear_gradient(
                        152.,
                        linear_color_stop(rgba(0xffffffed), 0.),
                        linear_color_stop(rgba(0xf1f8ffdb), 1.),
                    );
                    window.paint_quad(
                        fill(bounds, pearly)
                            .corner_radii(px(self.radius))
                            .border_widths(px(1.))
                            .border_color(rgba(0xffffffeb)),
                    );
                    return;
                }
                // 纯白色的明度为 1，色相、饱和度不会影响回退色。用这两个分量
                // 保存光学参数，避免为每个 GPUI 图元扩充数据结构。
                let mut quad = fill(
                    bounds,
                    hsla(self.refraction * 0.5, self.shadow * 0.5, 1., 236. / 255.),
                );
                quad.border_style = BorderStyle::Dashed;
                quad.border_color = hsla(
                    PANEL,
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
