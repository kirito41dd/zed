# GPUI 液态玻璃

`gpui-liquid-glass` 提供悬浮栏、面板和可随光源移动的背景。应用保留布局、控件、输入、焦点和偏好设置。实时折射依赖同一分支的 [WGPU 扩展](../gpui_wgpu/LIQUID-GLASS.md)，当前对齐 GPUI Kit 0.12.0 与 gpui-pre 0.3.15。

## 接入

将第一项加入使用方的依赖，第二项放到工作区根清单。两项必须来自同一次提交。下面用分支便于试用，发布时建议把两处 `branch` 都改为 `rev` 并填入同一完整提交哈希，提交应用的 Cargo.lock。

```toml
[dependencies]
gpui-kit = { version = "=0.12.0", default-features = false, features = ["gpui-pre", "component", "assets"] }
gpui-liquid-glass = { git = "https://github.com/kirito41dd/zed.git", branch = "liquid-glass", features = ["backdrop"] }

[patch.crates-io]
gpui-pre-wgpu = { git = "https://github.com/kirito41dd/zed.git", branch = "liquid-glass" }
```

只想用原版 GPUI 的渐变和圆角时，改用 `gpui` 特性并省去补丁。原生 macOS Metal 等未接入本扩展的后端也应使用这个模式。使用 `backdrop` 时，确认 Cargo 的依赖树中 `gpui-pre-wgpu` 来自这个 Git 仓库。

## 叠放顺序

在有明确尺寸的容器里先画背景或列表。玻璃作为浮动容器的第一个子元素，文字和控件放到后面。在外层处理滚动和点击。下面演示一块带有标题的玻璃面板。

```rust
use gpui_kit::*;
use gpui_liquid_glass::{Appearance, Glass, Light, Wallpaper};

fn panel(appearance: Appearance, light: Light) -> Div {
    let mut root = div().relative().size_full().bg(rgb(0xeff4fc));
    if appearance == Appearance::Glass {
        root = root.child(Wallpaper::Silk(light).layer());
    }
    root.child(
        div().relative().w(px(360.)).p_6()
            .child(Glass::PANEL.radius(28.).frost(0.58).layer(appearance))
            .child("工作空间"),
    )
}
```

- `Glass::BAR` 适合悬浮导航，`Glass::PANEL` 适合登录面板。圆角使用逻辑像素，范围 0 到 128。雾度范围 0 到 1，值越大背景色越淡。
- `Wallpaper::Banner` 在下沿淡入浅色。静态背景可用 `Light::default()`，跟随指针时传入 `Light::from_position(x, y, width, height)`，四个值使用相同坐标单位。
- 一个窗口每帧仅对首个标记面板做实时折射。选择其他面板时可使用 `Appearance::Solid`。保留父层不透明度为 1，优先通过雾度调整观感。
- 表面上方的控件不会被折射。需要让下层私密内容完全避开采样纹理时，整帧使用 `Appearance::Solid` 并取消背景。应用负责响应系统降低透明度或减少动态效果的偏好。
