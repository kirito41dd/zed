#![forbid(unsafe_code)]
use gpui_kit::{
    self as kit,
    component::{
        Sizable, Size as KitSize,
        button::Button,
        input::{Input, InputState},
    },
    *,
};
use gpui_liquid_glass::{Appearance, ButtonFace, Glass, GlassTheme, GlassWallpaper};
use std::{borrow::Cow, cell::RefCell, rc::Rc};
use wasm_bindgen::prelude::*;

thread_local! {
    static APP: RefCell<Option<ApplicationHandle>> = const { RefCell::new(None) };
}

struct Studio {
    art: GlassWallpaper,
    name: Entity<InputState>,
    current: usize,
    animated: bool,
}

impl Render for Studio {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = if self.current == 0 {
            GlassTheme::LIGHT
                .brand(0x08776d)
                .ink(0x133d43)
                .refraction(1.25)
                .roundness(0.85)
        } else {
            GlassTheme::LIGHT
                .brand(0x6344be)
                .refraction(0.45)
                .shadow(0.7)
                .opacity(1.15)
        };
        let tabs = theme.tabs("palette", 102.);
        let mut row = div().flex().items_center();
        for (index, label) in ["青瓷", "紫藤"].into_iter().enumerate() {
            let button = Button::new(("tab", index))
                .label(label)
                .compact()
                .w(px(102.))
                .h(px(40.))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.current = index;
                    cx.notify();
                }));
            row = row.child(tabs.button(button, index == self.current, cx));
        }
        let switcher = div()
            .relative()
            .child(tabs.indicator(self.current, self.animated))
            .child(row);
        let bar = div()
            .relative()
            .p_2()
            .child(theme.panel(Glass::BAR.radius(28.), Appearance::Glass))
            .child(switcher);
        let focused = self.name.focus_handle(cx).is_focused(window);
        let field = theme.input(Input::new(&self.name).with_size(KitSize::Large), focused);
        let reset = Button::new("reset")
            .label("恢复默认")
            .h(px(40.))
            .on_click(cx.listener(|this, _, window, cx| {
                this.name
                    .update(cx, |name, cx| name.set_value("", window, cx));
                this.current = 0;
                cx.notify();
            }));
        let toggle = Button::new("toggle")
            .label("切换主题")
            .h(px(40.))
            .on_click(cx.listener(|this, _, _, cx| {
                this.current = 1 - this.current;
                cx.notify();
            }));
        let actions = div()
            .flex()
            .justify_end()
            .gap_2()
            .child(
                theme
                    .button(reset, ButtonFace::Secondary)
                    .build("reset-shell", window, cx),
            )
            .child(
                theme
                    .button(toggle, ButtonFace::Primary)
                    .build("toggle-shell", window, cx),
            );
        let card = theme
            .card(div().flex().flex_col().gap_4().w_full().p_6())
            .child(
                div()
                    .text_size(px(26.))
                    .font_weight(FontWeight::BOLD)
                    .child("潮汐工作室"),
            )
            .child(
                theme
                    .reading(
                        div().p_3().rounded(px(theme.radius(14.))),
                        self.current == 0,
                    )
                    .child(
                        "在青瓷和紫藤之间切换，看看高光、阴影和圆角的变化。你输入的名字会保留。",
                    ),
            )
            .child(field)
            .child(actions);
        let frame = self.art.frame(window, false);
        let stage = div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .text_color(rgb(0x193347))
            .text_size(px(15.))
            .line_height(px(23.))
            .gap_5()
            .p_4();
        frame.background(stage, 0.88).child(bar).child(
            div()
                .max_w(px(460.))
                .w_full()
                .child(frame.frost(card, theme.radius(20.))),
        )
    }
}

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_name = showLaunchError)]
    fn show_launch_error(message: &str);
}

#[wasm_bindgen]
pub fn start(animated: bool) {
    kit::platform::web_init();
    let platform = Rc::new(kit::web::WebPlatform::new_with_backend_and_font_fallback(
        false,
        kit::web::WebBackendPreference::Auto,
        kit::web::CanvasFontFallback::EmojiAndCjk,
    ));
    let handle = Application::with_platform(platform).run_embedded(move |cx| {
        if let Err(error) = launch(animated, cx) {
            show_launch_error(&error.to_string());
        }
    });
    APP.with_borrow_mut(|app| *app = Some(handle));
}

fn launch(animated: bool, cx: &mut App) -> kit::Result<()> {
    kit::init(cx);
    kit::component::Theme::change(kit::component::ThemeMode::Light, None, cx);
    let bytes: &'static [u8] =
        include_bytes!("../../../../assets/fonts/ibm-plex-sans/IBMPlexSans-Regular.ttf");
    cx.text_system().add_fonts(vec![Cow::Borrowed(bytes)])?;
    let art = GlassWallpaper::from_svg(include_str!("tide.svg"), 1440, 960, cx)?;
    kit::open_window(WindowOptions::default(), cx, |window, cx| {
        let name = cx.new(|cx| InputState::new(window, cx).placeholder("给这个主题起个名字"));
        cx.new(|_| Studio {
            art,
            name,
            current: 0,
            animated,
        })
    })?;
    Ok(())
}
