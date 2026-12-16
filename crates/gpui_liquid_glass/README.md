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

先给 GPUI Kit 的按钮设置图标、标题、焦点和点击回调，再传给主题。外壳使用独立且稳定的 ID。悬停时才读背景。禁用操作可以直接用 Kit 的禁用按钮。每帧渲染可以重复创建主题，不需要全局注册。

| 接口 | 用法 |
| --- | --- |
| `theme.brand(rgb).ink(rgb)` | 主色色相和普通按钮文字颜色使用 0xRRGGBB。主按钮会限制亮度，危险操作保留红色。 |
| `opacity`、`refraction`、`shadow`、`roundness` | 乘数范围 0 到 2，默认 1。只改变背景与装饰，不改变文字透明度。 |
| `theme.panel(Glass::BAR, appearance)` | 放在相对定位的父容器内，先画材质，再画文字与控件。也可使用 `Glass::PANEL.radius(28.).frost(0.58)`。 |
| `theme.card(div())`、`theme.reading(div(), tinted)` | 外卡和阅读底色。先指定布局和内边距，再由主题添加亮边与阴影。 |
| `theme.input(field, focused)` | 单行输入和多行编辑均可使用。密码框应传入 false。 |
| `theme.tabs(id, width)` | 在等宽标签下方先放 `indicator(index, animated)`，再用 `button` 装饰固定的点击区域。多个导航条分配不同 ID。 |
| `theme.track`、`theme.badge` | 分段选择底座和带业务颜色的状态标签。 |

## 固定背景和长列表

首次加载时调用 `GlassWallpaper::from_svg(art, width, height, cx)?`，传入受信任的 SVG 字符串与原始画布宽高。把结果保存在视图中，避免每帧解析。用 `.anchor(0.5, 0.5)` 控制竖屏取景位置。也可直接使用内置 `Wallpaper::Silk` 和 `Wallpaper::Banner`。

每帧先取 `let frame = art.frame(window, false);`，在铺满视口的根容器调用 `frame.background(root, 0.88)`，让列表在它上方滚动。阅读卡片用 `frame.frost(card, theme.radius(20.))` 裁取同一画面的柔焦版本。开启指针视差时，背景和卡片共用同一帧的指针位置。宿主负责鼠标移动时请求重绘。

实时面板能折射其下方已经画好的内容。单层使用一张全屏纹理，多层交替使用两张。每层增加一次合成，长列表优先使用柔焦底片。保持材质父层的不透明度为 1。减少动态效果时关闭视差和页签弹簧。需要完全停止采样时，将面板切到 `Appearance::Solid`，跳过壁纸、玻璃指示器和交互材质，整帧使用普通控件。单个密码框关闭自身折射无法阻止上层菜单采样。

## 运行示例

在 [examples/studio](examples/studio) 目录，用安装了 wasm32-unknown-unknown 目标的 Rust 与 wasm-pack 构建。示例使用仓库内的 [IBM Plex Sans 字体及其许可](../../assets/fonts/ibm-plex-sans/license.txt)。下面两条命令适用于 Bash 和 Nushell。

```shell
wasm-pack build --release --target web --no-pack --no-opt
python3 -m http.server 8787 --bind 127.0.0.1
```

打开 [本地示例](http://127.0.0.1:8787/) 即可。示例只在窗口内保留输入，无需后端。
