//! 实时折射留给悬浮层和交互中的控件。其余控件在自身边界内绘制透色、亮边和内阴影。
use crate::{Appearance, Foreground, Glass, bounded, foreground::luminance, paint::rim};
use gpui::prelude::FluentBuilder;
use gpui::*;
use gpui_kit::base;
use gpui_kit::component::button::{Button, ButtonCustomVariant, ButtonVariants};
use std::time::Duration;

/// 轻量值，可在同一窗口并用多个主题。所有颜色参数使用 0xRRGGBB。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlassTheme {
    brand: u32,
    ink: u32,
    opacity: f32,
    refraction: f32,
    shadow: f32,
    roundness: f32,
    foreground: Foreground,
    motion: bool,
}

impl Default for GlassTheme {
    fn default() -> Self {
        Self::LIGHT
    }
}

impl GlassTheme {
    pub const LIGHT: Self = Self {
        brand: 0x115bd4,
        ink: 0x1e304c,
        opacity: 1.,
        refraction: 1.,
        shadow: 1.,
        roundness: 1.,
        foreground: Foreground::Ink,
        motion: true,
    };

    /// 主色决定按钮和图标的色相与明暗，危险操作保留红色。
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

    /// 导航的基底和指示器使用同一极性，滑动时不改变相邻标签的字色。
    #[must_use]
    pub fn foreground(mut self, foreground: Foreground) -> Self {
        self.foreground = foreground;
        self
    }

    /// 关闭动效时直接显示目标状态，保留焦点、悬停和按下的颜色反馈。
    #[must_use]
    pub fn motion(mut self, enabled: bool) -> Self {
        self.motion = enabled;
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
            .for_foreground(self.foreground)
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

    fn primary_ink(self) -> Foreground {
        let brand = rgb(self.brand);
        if luminance([brand.r, brand.g, brand.b]) >= 0.24 {
            Foreground::Ink
        } else {
            Foreground::White
        }
    }

    // 按最不利的底色计算半透明合成后的亮度，让浅色品牌保留明亮底色和深字。
    fn primary(self) -> (Foreground, Hsla, Hsla) {
        let brand = rgb(self.brand);
        let foreground = self.primary_ink();
        let stop = |shift: f32, alpha: f32| {
            let mut color = Hsla::from(brand);
            color.h = (color.h + shift * 0.12).rem_euclid(1.);
            color.s = (color.s * 1.12).min(1.);
            color.l = (color.l - shift).clamp(0.05, 0.95);
            let tint = Rgba::from(color);
            let rgb = [tint.r, tint.g, tint.b];
            let white_text = foreground == Foreground::White;
            let mix = |fraction: f32| {
                rgb.map(|v| {
                    if white_text {
                        v * (1. - fraction)
                    } else {
                        v + (1. - v) * fraction
                    }
                })
            };
            let passes = |channels: [f32; 3]| {
                let value = luminance(
                    channels.map(|v| v * alpha + if white_text { 1. - alpha } else { 0. }),
                );
                if white_text {
                    value <= 0.178
                } else {
                    value >= 0.29
                }
            };
            let [r, g, b] = if passes(rgb) {
                rgb
            } else {
                let (mut low, mut high) = (0., 1.);
                for _ in 0..8 {
                    let mid = (low + high) * 0.5;
                    if passes(mix(mid)) {
                        high = mid
                    } else {
                        low = mid
                    }
                }
                mix(high)
            };
            Hsla::from(Rgba { r, g, b, a: alpha })
        };
        (foreground, stop(-0.038, 0.86), stop(0.053, 0.95))
    }

    /// 短图标可独立使用主色玻璃。保留控件原有的尺寸、焦点和图标布局。
    pub fn emblem(self, el: Div, radius: f32, window: &Window) -> Div {
        let (foreground, top, bottom) = self.primary();
        el.relative()
            .rounded(px(radius))
            .text_color(foreground.label(0x14203a, window))
            .bg(linear_gradient(
                154.,
                linear_color_stop(top, 0.),
                linear_color_stop(bottom, 1.),
            ))
            .shadow(vec![
                self.shade(2., 5., 0x1854bd19),
                self.shade(1., 2., 0xffffff9c).inset(),
            ])
            .when(cfg!(feature = "backdrop"), |el| {
                el.child(rim(radius, 0.92, 0.))
            })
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

    fn card_wash(self) -> Background {
        self.wash(153., 0xffffff78, 0xffffff57)
    }

    /// 浮起的表面上沿受光，下沿透出背景。正文下方保留柔和的明暗层次。
    pub fn card(self, el: Div) -> Div {
        let radius = self.radius(20.);
        el.rounded(px(radius))
            .border_1()
            .bg(self.card_wash())
            .border_color(rgba(if cfg!(feature = "backdrop") {
                0xffffff77
            } else {
                0xfffffff2
            }))
            .shadow(vec![
                self.shade(6., 18., 0x123a6606).spread_radius(px(-4.)),
                self.shade(1., 3., 0x111f3b05),
                self.shade(1., 2., 0xffffff60).inset(),
            ])
            .when(cfg!(feature = "backdrop"), |el| {
                el.relative().child(rim(radius, 0.78, 1.))
            })
    }

    /// 配合壁纸的柔焦底片使用。保留卡片内距，底色在外沿逐渐过渡到壁纸。
    pub fn frosted_card(self, el: Div) -> Div {
        if !cfg!(feature = "backdrop") {
            return self.card(el);
        }
        let radius = self.radius(20.);
        el.relative()
            .rounded(px(radius))
            .border_1()
            .border_color(transparent_black())
            .shadow(vec![self.shade(4., 16., 0x123a660a).spread_radius(px(-5.))])
            .child(crate::paint::paper(radius, self.card_wash()))
    }

    /// 阅读区沿用按钮的亮边和冷色渐变。整块正文共用一层底色，避免逐行高光干扰阅读。
    /// 文字保持可选中，不接入按钮的悬停、按压和实时折射。
    pub fn reading(self, el: Div, tinted: bool) -> Div {
        let (top, bottom, rim) = if tinted {
            (0xe8f6ffca, 0xcfe8ff93, 0xbdddf0b8)
        } else {
            (0xffffffa6, 0xffffff6d, 0xffffffbd)
        };
        el.bg(self.wash(172., top, bottom))
            .border_1()
            .border_color(self.tint(rim))
            .shadow(vec![
                self.shade(1., 2., 0xffffff94).inset(),
                self.shade(2., 5., 0x15325508),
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
        el.bg(self.wash(172., 0xffffff75, 0xffffff9c))
            .border_color(rgba(0xffffffbd))
            .rounded(px(self.radius(27.)))
            .shadow(vec![
                self.shade(1., 3., 0x1129490f).inset(),
                self.shade(-1., 2., 0xffffffbd).inset(),
                self.shade(1., 1., 0xffffff20),
            ])
    }

    /// 输入区用内凹边缘与只读正文区分。外部的键盘焦点环仍由 GPUI Kit 绘制。
    fn well<T: Styled>(self, field: T) -> T {
        field
            .rounded(px(self.radius(16.)))
            .bg(self.wash(174., 0xffffff74, 0xffffff90))
            .border_color(self.tint(0x3866a048))
            .shadow(vec![
                self.shade(2., 5., 0x243d6416).inset(),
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
                el.child(self.panel(Glass::BAR.radius(16.).frost(0.27), Appearance::Glass))
            })
            .child(self.well(field))
    }

    /// 由 GPUI 的开关负责键盘、读屏和点击。滑块形变只反映已提交的选中状态。
    pub fn toggle(
        self,
        id: impl Into<ElementId>,
        checked: bool,
        label: impl Into<SharedString>,
        window: &mut Window,
        cx: &mut App,
    ) -> base::Switch {
        let id = id.into();
        let label = label.into();
        let position = base::spring(
            (id.clone(), "slide"),
            if checked { 1.0_f32 } else { 0.0 },
            base::Spring::new(Duration::from_millis(218))
                .with_damping(0.81)
                .with_epsilon(0.003)
                .with_travel(self.motion),
            window,
            cx,
        );
        let (left, width) = thumb_bounds(position);
        let color = self.brand;
        // 未选中时轨道和滑块都不继承开启态的色相。
        let clear = self.brand(Self::LIGHT.brand);
        let track = clear.wash(172., 0x71819eb7, 0x98a9c2cb);
        let fill = self.wash(165., 0x277fffee, 0x0050e9ff);
        let thumb = div()
            .absolute()
            .top(px(3.))
            .left(px(left))
            .w(px(width))
            .h(px(20.))
            .rounded(px(10.))
            .bg(clear.wash(158., 0xffffffff, 0xe7f5fff1))
            .shadow(vec![
                clear.shade(1., 3., 0x0c27595c),
                self.shade(1., 2., 0xffffffff).inset(),
                clear.shade(-1., 3., 0x7998be51).inset(),
            ])
            .when(cfg!(feature = "backdrop"), |el| {
                el.child(rim(10., 0.65, 0.))
            });
        let rail = div()
            .relative()
            .flex_none()
            .w(px(46.))
            .h(px(26.))
            .rounded(px(13.))
            .bg(track)
            .shadow(vec![
                clear.shade(1., 3., 0x182e5540).inset(),
                self.shade(-1., 1., 0xffffff7e).inset(),
            ])
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .rounded(px(13.))
                    .opacity(position.clamp(0., 1.))
                    .bg(fill),
            )
            .when(cfg!(feature = "backdrop"), |el| {
                el.child(rim(13., 0.84, 0.))
            })
            .child(thumb);
        base::Switch::new(id)
            .checked(checked)
            .accessibility_label(label.clone())
            .cursor_pointer()
            .flex()
            .items_center()
            .min_w_0()
            .gap(px(10.))
            // 透明轨道后方的外阴影会透过整行，用预留的边框显示键盘焦点。
            .min_h(px(34.))
            .rounded(px(17.))
            .border_2()
            .border_color(transparent_black())
            .px(px(2.))
            .mx(px(-4.))
            .focus_visible(move |el| el.border_color(rgb(color)))
            .child(rail)
            .child(
                div()
                    .min_w_0()
                    .text_size(px(14.))
                    .line_height(px(21.))
                    .font_weight(FontWeight::MEDIUM)
                    .child(label),
            )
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
            label: None,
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

// 滑块在轨道中央拉长。反向连点或弹簧略微越界时仍与两端保持间隙。
fn thumb_bounds(position: f32) -> (f32, f32) {
    let t = position.clamp(0., 1.);
    let width = 24. + 16. * t * (1. - t);
    (3. + (40. - width) * t, width)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Contact {
    Idle,
    Hover,
    Down,
}

impl Contact {
    fn set(self, entity: &Entity<Self>, cx: &mut App) {
        if self != *entity.read(cx) {
            entity.update(cx, |current, cx| {
                *current = self;
                cx.notify();
            });
        }
    }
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
            window.use_keyed_state("glass-contact", cx, |_, _| Contact::Idle)
        });
        let contact = *active.read(cx);
        let hovered = contact != Contact::Idle;
        let pressure = base::spring(
            (id.clone(), "pressure"),
            if contact == Contact::Down && self.theme.motion {
                1.0_f32
            } else {
                0.0
            },
            base::Spring::new(Duration::from_millis(148))
                .with_damping(0.78)
                .with_epsilon(0.005)
                .with_travel(self.theme.motion),
            window,
            cx,
        );
        let down = active.clone();
        let up = active.clone();
        let radius = self.theme.radius(self.radius);
        let ink = if self.face == ButtonFace::Primary {
            Some(self.theme.primary_ink().label(0x14203a, window))
        } else {
            None
        };
        let button = self.face.control(self.theme, self.button, radius, ink, cx);
        // 装饰层单独下沉，前景、命中区域和父布局在整段交互中保持不变。
        let inset = 1.4 * pressure;
        let surface = div()
            .absolute()
            .left(px(1.3 * inset))
            .right(px(1.3 * inset))
            .top(px(1.45 * inset))
            .bottom(px(0.55 * inset))
            .rounded(px(radius))
            .when(hovered, |el| {
                el.child(self.theme.panel(
                    Glass::BAR.radius(self.radius).frost(0.13 + pressure * 0.06),
                    Appearance::Glass,
                ))
            });
        let theme = self
            .theme
            .shadow(self.theme.shadow * (1. - 0.62 * pressure));
        div()
            .relative()
            .min_w_0()
            .rounded(px(radius))
            .child(self.face.finish(theme, surface, radius, hovered))
            .child(button)
            .id(id)
            .capture_any_mouse_down(move |event, _, cx| {
                if event.button == MouseButton::Left {
                    Contact::Down.set(&down, cx);
                }
            })
            .capture_any_mouse_up(move |event, _, cx| {
                if event.button == MouseButton::Left && *up.read(cx) == Contact::Down {
                    Contact::Hover.set(&up, cx);
                }
            })
            .when(contact == Contact::Down, |el| {
                let outside = active.clone();
                el.on_mouse_up_out(MouseButton::Left, move |_, _, cx| {
                    Contact::Idle.set(&outside, cx);
                })
            })
            .on_hover(move |over, _, cx| {
                if !*over {
                    Contact::Idle.set(&active, cx);
                } else if *active.read(cx) != Contact::Down {
                    Contact::Hover.set(&active, cx);
                }
            })
    }
}

impl ButtonFace {
    /// 真正接收键盘和鼠标事件的仍是原按钮。只在其下方增加装饰层，按下
    /// 时透出更深的底色，焦点、文字及图标不会被高光覆盖。
    fn control(
        self,
        theme: GlassTheme,
        button: Button,
        radius: f32,
        label: Option<Hsla>,
        cx: &mut App,
    ) -> Button {
        let (ink, hover, press) = match self {
            Self::Primary if label.is_some_and(|ink| ink.l < 0.5) => {
                (0x14203a, 0xffffff22, 0xffffff40)
            }
            Self::Primary => (0xffffff, 0x093eb325, 0x00176554),
            Self::Selected | Self::Quiet if theme.foreground == Foreground::White => {
                (0xffffff, 0xffffff17, 0xffffff24)
            }
            Self::Selected => (0x063d8e, 0xffffff4d, 0x2260d62b),
            Self::Danger => (0x8c0a28, 0xe92d4f14, 0xb1113433),
            Self::Secondary | Self::Subtle | Self::Quiet => (theme.ink, 0xc2dcff69, 0x6b9fea5c),
        };
        let ink = label.unwrap_or_else(|| rgb(ink).into());
        button.rounded(px(radius)).custom(
            ButtonCustomVariant::new(cx)
                .foreground(ink)
                .hover_foreground(ink)
                .hover(theme.tint(hover))
                .active(theme.tint(press)),
        )
    }

    fn finish(self, theme: GlassTheme, shell: Div, radius: f32, sampled: bool) -> Div {
        let (from, to, border, shadow) = match self {
            Self::Primary => (0, 0, 0xe0f4ffd9, 0x155edf2e),
            Self::Secondary => (0xffffffac, 0xe0f3ff65, 0xffffffed, 0x33588e10),
            Self::Selected if theme.foreground == Foreground::White => {
                (0x1d80fff5, 0x0640c4cc, 0xffffffea, 0x125ed94f)
            }
            Self::Selected => (0xc0edffed, 0x54abff8a, 0xffffffea, 0x235da82e),
            Self::Danger => (0xffdadbef, 0xff819fd6, 0xffffffe0, 0xa9113721),
            Self::Subtle => {
                return shell
                    .bg(theme.wash(170., 0xffffff8a, 0xc8e4ff62))
                    .when(cfg!(feature = "backdrop") && !sampled, |el| {
                        el.child(rim(radius, 0.52, 0.))
                    })
                    .shadow(vec![
                        theme.shade(1., 1., 0xffffffef).inset(),
                        theme.shade(-1., 2., 0x294e920d).inset(),
                    ]);
            }
            Self::Quiet => return shell,
        };
        let background = if self == Self::Primary {
            let (_, top, bottom) = theme.primary();
            linear_gradient(
                166.,
                linear_color_stop(top, 0.),
                linear_color_stop(bottom, 1.),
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
            .border_color(theme.tint(if cfg!(feature = "backdrop") {
                (border & 0xffffff00) | 0x44
            } else {
                border
            }))
            .shadow(vec![
                theme.shade(1., 2., 0xffffff66).inset(),
                theme.shade(-1., 2., 0xeef9ff70).inset(),
            ]);
        shell
            .shadow(vec![
                theme.shade(3., 7., shadow).spread_radius(px(-1.)),
                theme.shade(1., 2., 0x13254714),
            ])
            .child(face)
            .when(cfg!(feature = "backdrop"), |el| {
                // 着色面会覆盖其下方的折射高光。只补回被覆盖的部分。
                let amount = match self {
                    Self::Primary => 1.,
                    _ if sampled => 0.53,
                    _ => 0.88,
                };
                el.child(rim(radius, amount, 0.))
            })
            .when(
                matches!(self, Self::Primary | Self::Selected | Self::Danger),
                |el| {
                    // 弧形反光不改变按钮尺寸和文字布局。
                    el.child(
                        div()
                            .absolute()
                            .top(px(1.5))
                            .left(px(9.))
                            .right(px(9.))
                            .h(px(6.))
                            .rounded(px(12.))
                            .bg(theme.wash(177., 0xffffff36, 0xffffff00)),
                    )
                },
            )
    }
}

/// 等宽导航。一个稳定的 id 对应一条弹簧，多个导航条可以同时存在。
pub struct GlassTabs {
    id: ElementId,
    width: f32,
    theme: GlassTheme,
    label: Option<Hsla>,
}
impl GlassTabs {
    /// 清透表面上的白字用字形轮廓投影，保留原来的按钮尺寸与点击区域。
    #[must_use]
    pub fn label_shadow(mut self, window: &Window) -> Self {
        if self.theme.foreground == Foreground::White {
            self.label = Some(Foreground::White.clear_label(self.theme.ink, window));
        }
        self
    }

    pub fn button(&self, button: Button, selected: bool, cx: &mut App) -> Button {
        let face = if selected {
            ButtonFace::Selected
        } else {
            ButtonFace::Quiet
        };
        face.control(self.theme, button, self.theme.radius(20.), self.label, cx)
    }

    /// 导航文字和命中区域固定，玻璃底片在下方独立滑动。切换目标时 GPUI 保留
    /// 弹簧的当前速度，快速来回切页也不会重新从上个按钮的中心起步。
    pub fn indicator(&self, index: usize, animated: bool) -> AnyElement {
        let width = self.width;
        let target = width * index as f32;
        let radius = self.theme.radius(20.);
        let panel = div().absolute().top_0().h_full().rounded(px(radius)).child(
            self.theme
                .panel(Glass::BAR.radius(20.).frost(0.18), Appearance::Glass),
        );
        let panel = ButtonFace::Selected.finish(self.theme, panel, radius, true);
        if !animated || !self.theme.motion {
            return panel.left(px(target)).w(px(width)).into_any_element();
        }
        let spring = SpringAnimation::new(SpringConfig::new(1140., 64., 1.))
            .to(target)
            .with_epsilon(0.15);
        panel
            .with_spring(self.id.clone(), spring, move |el, x| {
                // 最初向目标拉伸，随后随着位移缩短而恢复，横跨多个页签也不拖出长尾。
                let stretch = ((target - x) * 0.21).clamp(-width * 0.22, width * 0.22);
                let squeeze = stretch.abs() * 0.075;
                el.top(px(squeeze))
                    .h(relative(1. - squeeze * 0.05))
                    .left(px(x + stretch.min(0.)))
                    .w(px(width + stretch.abs()))
            })
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::{GlassTheme, thumb_bounds};

    #[test]
    fn toggle_stretches_symmetrically_and_stays_on_track() {
        assert_eq!(thumb_bounds(-0.1), (3., 24.));
        assert_eq!(thumb_bounds(1.1), (19., 24.));
        assert_eq!(thumb_bounds(0.5), (9., 28.));
        for i in 0..=100 {
            let position = i as f32 / 100.;
            let (left, width) = thumb_bounds(position);
            let (reverse, _) = thumb_bounds(1. - position);
            assert!(left >= 3. && left + width <= 43.);
            assert!((left + width + reverse - 46.).abs() < 0.0001);
        }
    }

    #[test]
    fn changing_brand_recolors_the_surface_without_touching_alerts() {
        let base = GlassTheme::LIGHT;
        let mint = base.brand(0x08776d);
        let blue = base.tint(0x1967edf7);
        let green = mint.tint(0x1967edf7);
        assert_ne!(blue.h, green.h);
        assert_eq!((blue.l, blue.a), (green.l, green.a));
        for fixed in [0xffffffaa, 0x8c0a28ff, 0xffc4ce95] {
            assert_eq!(base.tint(fixed), mint.tint(fixed));
        }
    }

    #[test]
    fn primary_tints_select_contrasting_ink_even_on_opposite_backdrops() {
        use super::{Foreground, luminance};
        for brand in [
            0x115bd4, 0xea133d, 0x049d70, 0x08776d, 0xffe000, 0xaaffaa, 0x9a21ff, 0xdddddd,
            0x000000, 0xffffff,
        ] {
            let (ink, top, bottom) = GlassTheme::LIGHT.brand(brand).primary();
            if brand == 0xffe000 {
                assert_eq!(ink, Foreground::Ink);
            }
            if brand == 0xea133d {
                assert_eq!(ink, Foreground::White);
            }
            for stop in [top, bottom] {
                let c = gpui::Rgba::from(stop);
                let bg = if ink == Foreground::White { 1. } else { 0. };
                let y = luminance([c.r, c.g, c.b].map(|channel| channel * c.a + bg * (1. - c.a)));
                let ratio = if ink == Foreground::White {
                    1.05 / (y + 0.05)
                } else {
                    (y + 0.05) / (luminance([20. / 255., 32. / 255., 58. / 255.]) + 0.05)
                };
                assert!(ratio >= 4.5, "{brand:x}: {ratio}");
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
