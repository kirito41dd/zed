# GPUI 液态玻璃

`gpui-liquid-glass` 是独立的 Rust crate。它绘制悬浮面板、固定壁纸和控件表面。应用负责布局、导航、输入状态、业务回调和主题偏好。组件层使用 GPUI Kit 0.12.0，底层对齐 gpui-pre 0.3.15。

[潮汐工作室](examples/studio/studio.rs) 是独立 Web 示例。青瓷和紫藤使用同一套控件，切换主题可以观察按钮、输入框、阴影、折射和弹簧页签的变化。示例中的 [SVG 壁纸](examples/studio/tide.svg) 可以直接替换。

## 接入另一个项目

在应用清单添加依赖，将补丁放到工作区根清单。两项必须来自同一次提交。下面用分支方便试用。发布时把两处 `branch` 都换成 `rev` 并填入同一个完整提交哈希，提交应用的 Cargo.lock。

```toml
[dependencies]
gpui-kit = { version = "=0.12.0", default-features = false, features = ["gpui-pre", "component"] }
gpui-liquid-glass = { git = "https://github.com/kirito41dd/zed.git", branch = "liquid-glass", features = ["kit", "backdrop"] }

[patch.crates-io]
gpui-pre-wgpu = { git = "https://github.com/kirito41dd/zed.git", branch = "liquid-glass" }
```

| 需要的能力 | feature | 额外配置 |
| --- | --- | --- |
| 壁纸、渐变、圆角、面板 | `gpui` | 无 |
| 上述能力和 GPUI Kit 按钮、输入框、页签、阅读区 | `kit` | 无 |
| 实时折射叠加在前两种模式上 | 追加 `backdrop` | [WGPU 补丁](../gpui_wgpu/LIQUID-GLASS.md) |

Web 端使用 WebGPU 或 WebGL2。原生 macOS Metal 没有接入这一渲染扩展，使用 `kit` 并省略补丁即可保留渐变、柔焦壁纸和交互。启用 `backdrop` 后，请确认目标平台依赖树里的 `gpui-pre-wgpu` 来自这个 fork。

## 主题与控件

```rust
use gpui_kit::{*, component::button::Button};
use gpui_liquid_glass::{ButtonFace, GlassTheme};

fn confirm(button: Button, window: &mut Window, cx: &mut App) -> impl IntoElement {
    let theme = GlassTheme::LIGHT.brand(0x08776d).refraction(1.25).roundness(0.85);
    theme.button(button, ButtonFace::Primary).build("confirm-shell", window, cx)
}
```

先给 GPUI Kit 的按钮设置图标、标题、焦点和点击回调，再传给主题。外壳使用独立且稳定的 ID。启用 `backdrop` 后，静止按钮和卡片也使用与面板相同的曲面高光，按钮悬停时才读背景。禁用操作可以直接用 Kit 的禁用按钮。每帧渲染可以重复创建主题，不需要全局注册。

| 接口 | 用法 |
| --- | --- |
| `theme.brand(rgb).ink(rgb)` | 主色色相和普通按钮文字颜色使用 0xRRGGBB。主按钮和图标会根据品牌色选白字或深色字，并调整透色渐变两端的亮度。危险操作保留红色。 |
| `opacity`、`refraction`、`shadow`、`roundness` | 乘数范围 0 到 2，默认 1。只改变背景与装饰，不改变文字透明度。 |
| `theme.panel(Glass::BAR, appearance)` | 放在相对定位的父容器内，先画材质，再画文字与控件。也可使用 `Glass::PANEL.radius(28.).frost(0.58)`。 |
| `theme.card(div())`、`theme.reading(div(), tinted)` | 外卡和阅读底色。先指定布局和内边距，再由主题添加亮边与阴影。 |
| `theme.input(field, focused)` | 单行输入和多行编辑均可使用。密码框应传入 false。 |
| `theme.tabs(id, width)` | 在等宽标签下方先放 `indicator(index, animated)`，再用 `button` 装饰固定的点击区域。多个导航条分配不同 ID。 |
| `theme.toggle(id, checked, label, window, cx)` | 返回 GPUI Kit 的开关，调用方通过 `on_change` 更新选中状态。开启态使用品牌色，关闭态为中性灰。 |
| `theme.motion(false)` | 让页签与开关直接抵达目标位置，并关闭按钮按压形变。焦点和点击行为保持不变。 |
| `theme.track`、`theme.badge` | 分段选择底座和带业务颜色的状态标签。 |

## 固定背景和长列表

首次加载时调用 `GlassWallpaper::from_svg(art, width, height, cx)?`，传入受信任的 SVG 字符串与原始画布宽高。把结果保存在视图中，避免每帧解析。用 `.anchor(0.5, 0.5)` 控制竖屏取景位置。也可直接使用内置 `Wallpaper::Silk` 和 `Wallpaper::Banner`。

每帧先取 `let frame = art.frame(window, false);`，在铺满视口的根容器调用 `frame.background(root, 0.88)`，让列表在它上方滚动。长列表用 `frame.frost(theme.frosted_card(layout), theme.radius(20.))` 裁取同一画面的柔焦版本。底色与柔焦在相同位置渐隐，侧边不描线。需要清晰分组的表单仍可用 `theme.card(layout)`。关闭 `backdrop` 特性后，两者都使用普通卡片。配套的 `backdrop` 渲染器会在卡片内沿渐变柔焦，滚动时沿用同一张底图。开启指针视差时，背景和卡片共用同一帧的指针位置。宿主负责鼠标移动时请求重绘。

### 前景与壁纸

对不透明壁纸使用 `frame.background(root, 1.)`。为每组短标签保存一个 `Foreground`，默认值是 `Ink`。布局区域传入窗口逻辑坐标，随取景变化重算。采样来自缓存的柔焦 SVG，不会读回整帧。

- 悬浮标题使用 `let (root, ink) = frame.protect(root, area, previous);`，保存返回的 `ink`。对同组标题和说明使用 `ink.label(0x14203a, window)`。当背景跨越明暗边界时，保护层只覆盖标题附近。
- 导航面板和滑动页签共用 `theme.foreground(ink)`。浮在壁纸上时可用 `frame.foreground(area, previous)` 选色。
- 需要让底图保留原色时，配合 `backdrop` 使用 `Glass::BAR.untinted().frost(0.225)`。此时 `frost` 只控制柔焦。白色短标签使用 `Foreground::White.clear_label(ink, window)`，页签使用 `theme.foreground(Foreground::White).tabs(id, width).label_shadow(window)`。两者都只加深笔画附近。长文仍应使用稳定的阅读底色。
- 导航上方留有空隙时，在滚动区后、导航前调用 `frame.scroll_edge(root, bar_top, amount)`。传入导航**上沿**相对窗口的纵坐标和 0 到 1 的渐隐进度。壁纸覆盖空隙，并在导航上沿内侧淡出，保留栏内对滚动内容的实时采样。
- 彩色图标用 `theme.brand(color).emblem(div(), radius, window)`。长文保留稳定的阅读底色。开启高对比度或停用透明度时，宿主使用纯色布局并恢复默认前景。

取样以 9 × 5 个点的明暗分位估算对比度，忽略孤立的高光。切换需要约 12% 的优势，已经跨过 4.5∶1 目标时优先使用达标的字色。它只用来选择样式，具体界面的最差局部对比度需要单独检查。

### 厚玻璃面板

将面板作为容器的第一个绝对定位子元素。下例适合约 200 像素见方的图标组。亮暗背景交界处最容易观察边缘折射。正文较多时可以将雾度提高到 0.35 至 0.55。

```rust
use gpui_kit::*;
use gpui_liquid_glass::{Appearance, Glass};

fn tile() -> impl IntoElement {
    div().relative().size(px(200.)).child(
        Glass::PANEL.radius(52.).frost(0.14).refraction(1.38)
            .layer(Appearance::Glass),
    )
}
```

一排面板可先用同一个横向布局绘制所有底片，再按相同列宽放置前景。相同裁剪、相同材质、相同高度并从左到右排列的同层连续底片，最多四块可共用一次合成。叠放的面板继续逐层合成。

实时面板能折射其下方已经画好的内容。单层使用一张全屏纹理，多层交替使用两张。每层增加一次合成，长列表优先使用柔焦底片。保持材质父层的不透明度为 1。减少动态效果时关闭视差，并设置 `theme.motion(false)`。需要完全停止采样时，将面板切到 `Appearance::Solid`，跳过壁纸、玻璃指示器和交互材质，整帧使用普通控件。单个密码框关闭自身折射无法阻止上层菜单采样。

## 运行示例

在 [examples/studio](examples/studio) 目录，用安装了 wasm32-unknown-unknown 目标的 Rust 与 wasm-pack 构建。示例使用仓库内的 [IBM Plex Sans 字体及其许可](../../assets/fonts/ibm-plex-sans/license.txt)。下面两条命令适用于 Bash 和 Nushell。

```shell
wasm-pack build --release --target web --no-pack --no-opt
python3 -m http.server 8787 --bind 127.0.0.1
```

打开 [本地示例](http://127.0.0.1:8787/) 即可。示例只在窗口内保留输入，无需后端。
