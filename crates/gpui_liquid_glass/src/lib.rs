#![forbid(unsafe_code)]
#![cfg_attr(
    not(test),
    deny(clippy::string_slice, clippy::expect_used, clippy::unwrap_used)
)]
//! 不持有业务状态的 GPUI 材质。应用负责布局、交互回调和主题偏好。
//! 启用 gpui 特性后，可把材质当作容器的第一个绝对定位子元素。

/// 鼠标相对窗口中心的位置，归一化到 [-1, 1]。不跟随指针时使用默认值。
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Light {
    x: f32,
    y: f32,
}

impl Light {
    pub fn from_position(x: f32, y: f32, width: f32, height: f32) -> Self {
        fn axis(v: f32, extent: f32) -> f32 {
            if v.is_finite() && extent.is_finite() && extent > 0.0 {
                (v / extent * 2.0 - 1.0).clamp(-1.0, 1.0)
            } else {
                0.0
            }
        }
        Self {
            x: axis(x, width),
            y: axis(y, height),
        }
    }
}

/// 同一主题可在不替换控件树的情况下关闭所有透明效果。
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Appearance {
    #[default]
    Glass,
    Solid,
}

/// 整页背景可随光源轻微移动。页首背景在下沿融入素色画布。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Wallpaper {
    Silk(Light),
    Banner,
}

/// 一个面板的形状和透光程度，圆角单位为逻辑像素。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glass {
    radius: f32,
    frost: f32,
    refraction: f32,
    shadow: f32,
    dark: bool,
    untinted: bool,
}

impl Glass {
    pub const BAR: Self = Self {
        radius: 32.0,
        frost: 0.64,
        refraction: 1.,
        shadow: 1.,
        dark: false,
        untinted: false,
    };
    pub const PANEL: Self = Self {
        radius: 36.0,
        frost: 0.54,
        ..Self::BAR
    };

    /// 根据前景选择明暗玻璃，移动的底图只调节透光率，不翻转文字。
    #[cfg(feature = "gpui")]
    #[must_use]
    pub fn for_foreground(mut self, foreground: Foreground) -> Self {
        self.dark = foreground == Foreground::White;
        self
    }

    /// 保留折射和散射，去掉按前景明暗混入的底色。短标签由字形投影保证对比度。
    #[must_use]
    pub fn untinted(mut self) -> Self {
        self.untinted = true;
        self
    }

    /// 0 关闭边缘偏折，1 使用默认强度，最大 2。雾化和高光独立保留。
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
    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = bounded(radius, self.radius, 128.);
        self
    }

    #[must_use]
    pub fn frost(mut self, amount: f32) -> Self {
        self.frost = bounded(amount, self.frost, 1.);
        self
    }
}

fn bounded(value: f32, fallback: f32, max: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0., max)
    } else {
        fallback
    }
}

#[cfg(feature = "gpui")]
mod foreground;
#[cfg(feature = "gpui")]
pub use foreground::Foreground;
#[cfg(feature = "gpui")]
mod paint;
#[cfg(feature = "gpui")]
mod wallpaper;
#[cfg(feature = "gpui")]
pub use wallpaper::{GlassWallpaper, WallpaperFrame};

#[cfg(feature = "kit")]
mod kit;
#[cfg(feature = "kit")]
pub use kit::{ButtonFace, GlassButton, GlassTabs, GlassTheme};

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn moving_outside_or_minimizing_preserves_finite_lighting() {
        assert_eq!(Light::from_position(20., 25., 40., 50.), Light::default());
        assert_eq!(Light::from_position(f32::NAN, 4., 0., 0.), Light::default());
        assert_eq!(
            Light::from_position(-5., 70., 20., 35.),
            Light { x: -1., y: 1. }
        );
    }

    #[test]
    fn public_settings_stay_in_shader_domain() {
        assert_eq!(
            Glass::PANEL.radius(f32::INFINITY).frost(f32::NAN),
            Glass::PANEL
        );
        assert_eq!(
            Glass::BAR.radius(-1.).frost(2.),
            Glass {
                radius: 0.,
                frost: 1.,
                ..Glass::BAR
            }
        );
    }
}
