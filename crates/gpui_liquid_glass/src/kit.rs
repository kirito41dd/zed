//! 实时折射留给悬浮层和交互中的控件。其余控件在自身边界内绘制透色、亮边和内阴影。
use crate::{Appearance, Glass, bounded};
use gpui::prelude::FluentBuilder;
use gpui::*;
use gpui_kit::component::button::{Button, ButtonCustomVariant, ButtonVariants};

/// 轻量值，可在同一窗口并用多个主题。所有颜色参数使用 0xRRGGBB。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlassTheme {
    brand: u32,
    ink: u32,
    opacity: f32,
    refraction: f32,
    shadow: f32,
    roundness: f32,
}

impl Default for GlassTheme {
    fn default() -> Self {
        Self::LIGHT
    }
}

impl GlassTheme {
    pub const LIGHT: Self = Self {
        brand: 0x115bd4,
        ink: 0x293b54,
        opacity: 1.,
        refraction: 1.,
        shadow: 1.,
        roundness: 1.,
    };

    /// 用主色的色相给蓝色玻璃着色，控制主按钮亮度并保留危险操作的红色。
    #[must_use]
    pub fn brand(mut self, color: u32) -> Self {
        self.brand = color & 0xffffff;
        self
    }

    #[must_use]
    pub fn ink(mut self, color: u32) -> Self {
        self.ink = color & 0xffffff;
        self
    }

    /// 控件底色和面板雾度的乘数。文字本身始终保持清晰。
    #[must_use]
    pub fn opacity(mut self, value: f32) -> Self {
        self.opacity = bounded(value, self.opacity, 2.);
        self
    }

    #[must_use]
    pub fn refraction(mut self, value: f32) -> Self {
        self.refraction = bounded(value, self.refraction, 2.);
        self
    }

    #[must_use]
    pub fn shadow(mut self, value: f32) -> Self {
        self.shadow = bounded(value, self.shadow, 2.);
        self
    }

    #[must_use]
    pub fn roundness(mut self, value: f32) -> Self {
        self.roundness = bounded(value, self.roundness, 2.);
        self
    }

    pub fn radius(self, nominal: f32) -> f32 {
        bounded(nominal * self.roundness, 0., 128.)
    }

    pub fn panel(self, surface: Glass, appearance: Appearance) -> Canvas<()> {
        surface
            .radius(self.radius(surface.radius))
            .frost(surface.frost * self.opacity)
            .refraction(self.refraction * surface.refraction)
            .shadow(self.shadow * surface.shadow)
            .layer(appearance)
    }

    fn tint(self, value: u32) -> Hsla {
        let mut color: Hsla = rgba(value).into();
        if self.brand != Self::LIGHT.brand && (0.46..=0.68).contains(&color.h) && color.s > 0. {
            let target = Hsla::from(rgb(self.brand));
            let base = Hsla::from(rgb(Self::LIGHT.brand));
            color.h = (color.h + target.h - base.h).rem_euclid(1.);
            color.s = (color.s * target.s / base.s).min(1.);
        }
        color
    }

    // 同一 HSL 明度下，青绿和黄色比蓝色亮得多。限制主按钮与选中文字的
    // 感知亮度，保留边缘的白色高光，避免浅色壁纸透过按钮后吞掉白字。
    fn accent(self, value: u32) -> Hsla {
        let mut color = self.tint(value);
        if self.brand != Self::LIGHT.brand {
            let mut channels = Rgba::from(color);
            let brightness = (0.2126 * channels.r.powi(2)
                + 0.7152 * channels.g.powi(2)
                + 0.0722 * channels.b.powi(2))
            .sqrt();
            let factor = (0.40 / brightness.max(0.40)).min(1.);
            channels.r *= factor;
            channels.g *= factor;
            channels.b *= factor;
            color = channels.into();
        }
        color
    }

    fn wash(self, angle: f32, from: u32, to: u32) -> Background {
        let stop = |value, position| {
            let mut color = self.tint(value);
            color.a = (color.a * self.opacity).min(1.);
            linear_color_stop(color, position)
        };
        linear_gradient(angle, stop(from, 0.), stop(to, 1.))
    }

    fn shade(self, y: f32, blur: f32, color: u32) -> BoxShadow {
        let mut color = self.tint(color);
        color.a = (color.a * self.shadow).min(1.);
        BoxShadow::new(px(0.), px(y), color).blur_radius(px(blur))
    }

    /// 浮起的表面上沿受光，下沿透出背景。正文下方保留柔和的明暗层次。
    pub fn card(self, el: Div) -> Div {
        el.rounded(px(self.radius(20.)))
            .border_1()
            .bg(self.wash(153., 0xffffffaf, 0xf7fbff86))
            .border_color(rgba(0xfffffff2))
            .shadow(vec![
                self.shade(6., 18., 0x214e910f).spread_radius(px(-4.)),
                self.shade(1., 3., 0x31487e0a),
                self.shade(1., 2., 0xffffffff).inset(),
                self.shade(-2., 5., 0x84acf01c).inset(),
            ])
    }

    /// 阅读区沿用按钮的亮边和冷色渐变。整块正文共用一层底色，避免逐行高光干扰阅读。
    /// 文字保持可选中，不接入按钮的悬停、按压和实时折射。
    pub fn reading(self, el: Div, tinted: bool) -> Div {
        let (top, bottom, rim) = if tinted {
            (0xeaf5ffea, 0xd3e7ffda, 0x9cc6f0d9)
        } else {
            (0xffffffd9, 0xf0f6ffc3, 0xfffffff5)
        };
        el.bg(self.wash(172., top, bottom))
            .border_1()
            .border_color(self.tint(rim))
            .shadow(vec![
                self.shade(1., 2., 0xfffffff0).inset(),
                self.shade(-1., 3., 0x37649716).inset(),
                self.shade(2., 5., 0x27487b0f),
            ])
    }

    pub fn badge(self, el: Div, tint: u32) -> Div {
        el.bg(linear_gradient(
            165.,
            linear_color_stop(rgba(0xffffff7d), 0.),
            linear_color_stop(rgba((tint << 8) | 0xef), 1.),
        ))
        .shadow(vec![
            self.shade(1., 2., 0xffffffc9).inset(),
            self.shade(-1., 2., 0x425a8c1a).inset(),
        ])
    }

    pub fn track(self, el: Div) -> Div {
        el.bg(self.wash(172., 0xe1ebfbba, 0xf8fbffd1))
            .border_color(rgba(0xffffffbd))
            .rounded(px(self.radius(27.)))
            .shadow(vec![
                self.shade(1., 3., 0x284f8b1c).inset(),
                self.shade(-1., 2., 0xffffffbd).inset(),
                self.shade(1., 1., 0xffffff20),
            ])
    }

    /// 输入区用内凹边缘与只读正文区分。外部的键盘焦点环仍由 GPUI Kit 绘制。
    fn well<T: Styled>(self, field: T) -> T {
        field
            .rounded(px(self.radius(16.)))
            .bg(self.wash(174., 0xe6f0ff99, 0xf8fcff8a))
            .border_color(self.tint(0x8ba8cc7a))
            .shadow(vec![
                self.shade(2., 5., 0x3b60852a).inset(),
                self.shade(-1., 2., 0xffffffc9).inset(),
            ])
    }

    /// 包装现有 GPUI Kit 输入框或多行编辑器。密码框应传 false。
    pub fn input(self, field: impl Styled + IntoElement, focused: bool) -> Div {
        div()
            .relative()
            .min_w_0()
            .w_full()
            .flex_none()
            .when(focused, |el| {
                el.child(self.panel(Glass::BAR.radius(16.).frost(0.48), Appearance::Glass))
            })
            .child(self.well(field))
    }

    pub fn button(self, button: Button, face: ButtonFace) -> GlassButton {
        GlassButton {
            button,
            face,
            radius: 24.,
            theme: self,
        }
    }

    pub fn tabs(self, id: impl Into<ElementId>, width: f32) -> GlassTabs {
        GlassTabs {
            id: id.into(),
            width: width.max(0.),
            theme: self,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonFace {
    Primary,
    Secondary,
    Subtle,
    Selected,
    Quiet,
    Danger,
}

/// 保留原按钮的图标、可访问性、点击回调与焦点。外壳仅承载材质和悬停状态。
pub struct GlassButton {
    button: Button,
    face: ButtonFace,
    radius: f32,
    theme: GlassTheme,
}

impl GlassButton {
    #[must_use]
    pub fn radius(mut self, value: f32) -> Self {
        self.radius = bounded(value, self.radius, 128.);
        self
    }

    /// id 在当前视图内唯一。悬停状态随控件一起回收。
    pub fn build(
        self,
        id: impl Into<ElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> impl IntoElement {
        let id = id.into();
        let active = window.with_id(id.clone(), |window| {
            window.use_keyed_state("glass-hover", cx, |_, _| false)
        });
        let hovered = *active.read(cx);
        let radius = self.theme.radius(self.radius);
        let button = self.face.control(self.theme, self.button, radius, cx);
        let shell = div()
            .relative()
            .min_w_0()
            .rounded(px(radius))
            .when(hovered, |el| {
                el.child(self.theme.panel(
                    Glass::BAR.radius(self.radius).frost(0.28),
                    Appearance::Glass,
                ))
            });
        self.face
            .finish(self.theme, shell, radius)
            .child(button)
            .id(id)
            .on_hover(move |over, _, cx| {
                active.update(cx, |state, cx| {
                    if *state != *over {
                        *state = *over;
                        cx.notify();
                    }
                });
            })
    }
}

impl ButtonFace {
    /// 真正接收键盘和鼠标事件的仍是原按钮。只在其下方增加装饰层，按下
    /// 时透出更深的底色，焦点、文字及图标不会被高光覆盖。
    fn control(self, theme: GlassTheme, button: Button, radius: f32, cx: &mut App) -> Button {
        let (ink, hover, press) = match self {
            Self::Primary => (0xffffff, 0x093eb325, 0x00176554),
            Self::Selected => (0x07469f, 0xffffff4d, 0x2260d62b),
            Self::Danger => (0xa51130, 0xe92d4f14, 0xb1113433),
            Self::Secondary | Self::Subtle | Self::Quiet => (theme.ink, 0xc2dcff69, 0x6b9fea5c),
        };
        let ink = if self == Self::Selected {
            theme.accent(ink << 8 | 0xff)
        } else {
            rgb(ink).into()
        };
        button.rounded(px(radius)).custom(
            ButtonCustomVariant::new(cx)
                .foreground(ink)
                .hover_foreground(ink)
                .hover(theme.tint(hover))
                .active(theme.tint(press)),
        )
    }

    fn finish(self, theme: GlassTheme, shell: Div, radius: f32) -> Div {
        let (from, to, rim, shadow) = match self {
            Self::Primary => (0x1967edf7, 0x1048cef5, 0xc7e5ffd9, 0x155edf2d),
            Self::Secondary => (0xffffffcf, 0xd4e6ff77, 0xffffffed, 0x33588e1c),
            Self::Selected => (0xf2fcffad, 0x87bfff80, 0xffffffea, 0x235da82e),
            Self::Danger => (0xfff9fbde, 0xffc4ce95, 0xffffffe0, 0xa9113721),
            Self::Subtle => {
                return shell
                    .bg(theme.wash(170., 0xffffffaa, 0xe0ecfc6a))
                    .shadow(vec![
                        theme.shade(1., 1., 0xffffffef).inset(),
                        theme.shade(-1., 2., 0x294e921b).inset(),
                    ]);
            }
            Self::Quiet => return shell,
        };
        let background = if self == Self::Primary {
            linear_gradient(
                178.,
                linear_color_stop(theme.accent(from), 0.),
                linear_color_stop(theme.accent(to), 1.),
            )
        } else {
            theme.wash(178., from, to)
        };
        let face = div()
            .absolute()
            .inset_0()
            .rounded(px(radius))
            .bg(background)
            .border_1()
            .border_color(theme.tint(rim))
            .shadow(vec![
                theme.shade(1., 2., 0xffffffc6).inset(),
                theme.shade(-3., 5., 0x163b911e).inset(),
                theme.shade(-1., 2., 0xaff2ff91).inset(),
            ]);
        shell
            .shadow(vec![
                theme.shade(3., 7., shadow).spread_radius(px(-1.)),
                theme.shade(1., 2., 0x183d7624),
            ])
            .child(face)
            .when(matches!(self, Self::Primary | Self::Selected), |el| {
                // 弧形反光不改变按钮尺寸和文字布局。
                el.child(
                    div()
                        .absolute()
                        .top(px(2.))
                        .left(px(8.))
                        .right(px(8.))
                        .h(px(8.))
                        .rounded(px(12.))
                        .bg(theme.wash(180., 0xffffff52, 0xffffff00)),
                )
            })
    }
}

/// 等宽导航。一个稳定的 id 对应一条弹簧，多个导航条可以同时存在。
pub struct GlassTabs {
    id: ElementId,
    width: f32,
    theme: GlassTheme,
}
impl GlassTabs {
    pub fn button(&self, button: Button, selected: bool, cx: &mut App) -> Button {
        let face = if selected {
            ButtonFace::Selected
        } else {
            ButtonFace::Quiet
        };
        face.control(self.theme, button, self.theme.radius(20.), cx)
    }

    /// 导航文字和命中区域固定，玻璃底片在下方独立滑动。切换目标时 GPUI 保留
    /// 弹簧的当前速度，快速来回切页也不会重新从上个按钮的中心起步。
    pub fn indicator(&self, index: usize, animated: bool) -> AnyElement {
        let width = self.width;
        let target = width * index as f32;
        let radius = self.theme.radius(20.);
        let panel = div().absolute().top_0().h_full().rounded(px(radius)).child(
            self.theme
                .panel(Glass::BAR.radius(20.).frost(0.30), Appearance::Glass),
        );
        let panel = ButtonFace::Selected.finish(self.theme, panel, radius);
        if !animated {
            return panel.left(px(target)).w(px(width)).into_any_element();
        }
        let spring = SpringAnimation::new(SpringConfig::new(1500., 74., 1.))
            .to(target)
            .with_epsilon(0.15);
        panel
            .with_spring(self.id.clone(), spring, move |el, x| {
                let stretch = ((target - x) * 0.16).clamp(-14., 14.);
                el.left(px(x + stretch.min(0.)))
                    .w(px(width + stretch.abs()))
            })
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::GlassTheme;

    #[test]
    fn changing_brand_recolors_the_surface_without_touching_alerts() {
        let base = GlassTheme::LIGHT;
        let mint = base.brand(0x08776d);
        let blue = base.tint(0x1967edf7);
        let green = mint.tint(0x1967edf7);
        assert_ne!(blue.h, green.h);
        assert_eq!((blue.l, blue.a), (green.l, green.a));
        for fixed in [0xffffffaa, 0xa51130ff, 0xffc4ce95] {
            assert_eq!(base.tint(fixed), mint.tint(fixed));
        }
    }

    #[test]
    fn bright_accents_keep_the_primary_button_legible() {
        for brand in [0x08776d, 0xffe000, 0xaaffaa, 0x9a21ff, 0xdddddd] {
            for stop in [0x1967edf7, 0x1048cef5] {
                let color = gpui::Rgba::from(GlassTheme::LIGHT.brand(brand).accent(stop));
                let channel = |value: f32| {
                    let mixed = value * color.a + 1. - color.a;
                    if mixed <= 0.04045 {
                        mixed / 12.92
                    } else {
                        ((mixed + 0.055) / 1.055).powf(2.4)
                    }
                };
                let luminance = 0.2126 * channel(color.r)
                    + 0.7152 * channel(color.g)
                    + 0.0722 * channel(color.b);
                assert!(1.05 / (luminance + 0.05) >= 4.5);
            }
        }
    }

    #[test]
    fn invalid_theme_values_cannot_reach_gpu() {
        let theme = GlassTheme::default();
        assert_eq!(
            theme
                .shadow(f32::NAN)
                .opacity(f32::INFINITY)
                .roundness(f32::NAN)
                .refraction(f32::NEG_INFINITY),
            theme
        );
        assert_eq!(theme.roundness(2.).radius(96.), 128.);
        assert_eq!(theme.roundness(-1.).radius(12.), 0.);
        assert_eq!(theme.refraction(3.).refraction, 2.);
        assert_eq!(theme.shadow(-1.).shadow, 0.);
        assert_eq!(theme.opacity(100.).opacity, 2.);
    }
}
