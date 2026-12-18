//! 在壁纸或有色玻璃上为一组内容选择字色。取样只依赖应用提供的底图。
use gpui::{BoxShadow, Hsla, Window, hsla, px, rgb};

/// 同一标题、导航栏或按钮只选一种极性。滚动内容不参与壁纸采样。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Foreground {
    #[default]
    Ink,
    White,
}

/// sRGB 转线性亮度。输入为未预乘的 0..=1 通道。
pub(crate) fn luminance([red, green, blue]: [f32; 3]) -> f32 {
    let linear = |v: f32| {
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(red) + 0.7152 * linear(green) + 0.0722 * linear(blue)
}

impl Foreground {
    /// 明暗交界优先保护较差的一侧。只有新方案明显更好才切换，避免在取景边界反复跳色。
    pub(crate) fn choose(self, low: f32, high: f32) -> Self {
        let white = 1.05 / (high + 0.05);
        let ink = (low + 0.05) / (luminance([20. / 255., 32. / 255., 58. / 255.]) + 0.05);
        match self {
            Self::Ink if white > ink * 1.12 || (ink < 4.5 && white >= 4.5) => Self::White,
            Self::White if ink > white * 1.12 || (white < 4.5 && ink >= 4.5) => Self::Ink,
            _ => self,
        }
    }

    // 只在字形柔影不足的明暗交界补光。圆角投影的羽化区比字行宽，
    // 让壁纸在文字周围逐渐恢复原色。
    pub(crate) fn protection(self, low: f32, high: f32) -> Option<BoxShadow> {
        let (tone, alpha) = match self {
            Self::Ink => (0xe6f3ff, (0.665 - low.sqrt()).max(0.) * 1.42),
            Self::White => (0x061c46, (high.sqrt() - 0.36).max(0.) * 1.24),
        };
        if alpha < 0.025 {
            return None;
        }
        let mut color = Hsla::from(rgb(tone));
        color.a = alpha.min(0.68);
        Some(
            BoxShadow::new(px(0.), px(0.), color)
                .blur_radius(px(42.))
                .spread_radius(px(43.)),
        )
    }

    /// 短标题、按钮与图标使用。正文无需柔影。白色的色相和饱和度不影响普通后端的颜色。
    pub fn label(self, ink: u32, window: &Window) -> Hsla {
        self.label_with_shadow(ink, window, 0.9375)
    }

    /// 清透玻璃上的白字仅在笔画附近加深，浅背景下也不需要给整块玻璃染色。
    pub fn clear_label(self, ink: u32, window: &Window) -> Hsla {
        self.label_with_shadow(ink, window, 0.96875)
    }

    fn label_with_shadow(self, ink: u32, window: &Window, marker: f32) -> Hsla {
        match self {
            Self::Ink => rgb(ink).into(),
            Self::White if cfg!(feature = "backdrop") => hsla(
                marker,
                (window.scale_factor() / 8.).clamp(0.03125, 1.),
                1.,
                1.,
            ),
            Self::White => rgb(0xffffff).into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn light_dark_and_dead_band() {
        assert_eq!(Foreground::Ink.choose(0.04, 0.12), Foreground::White);
        assert_eq!(Foreground::White.choose(0.52, 0.97), Foreground::Ink);
        for mode in [Foreground::White, Foreground::Ink] {
            assert_eq!(mode.choose(0.20, 0.22), mode);
        }
        assert!(Foreground::White.protection(0., 0.10).is_none());
        assert!(Foreground::Ink.protection(0.52, 1.).is_none());
        for mode in [Foreground::White, Foreground::Ink] {
            assert!(mode.protection(0.04, 0.9).is_some());
        }
        assert!((luminance([1., 1., 1.]) - 1.).abs() < 1e-5);
        assert!((luminance([0.5; 3]) - 0.21404).abs() < 1e-4);
    }
}
