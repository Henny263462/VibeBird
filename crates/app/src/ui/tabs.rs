use vibebird_speech::{fill, say};
use super::devices::{Kind, Open};
use super::widgets::{icon, logo, main_button, small_icon};
use super::window::Main;
use crate::device::Target;
use crate::files::Files;
use crate::hub::hub;
use crate::renew::News;
use crate::screen::{ANY, Screen};
use crate::terminal::Console;
use crate::theme::{Colors, colors};
use gpui::{
    AnyElement, Context, Div, Entity, FontWeight, MouseButton, SharedString, Stateful, Subscription, Window, WindowControlArea, div, prelude::*, px,
};

pub enum Tab {
    Console(Entity<Console>, #[allow(dead_code)] Subscription),
    Files(Entity<Files>),
    Screen(Entity<Screen>),
}

impl Tab {
    pub fn new(target: Target, kind: Kind, window: &mut Window, cx: &mut Context<Main>) -> Self {
        match kind {
            Kind::Terminal => {
                let console = cx.new(|cx| Console::new(target, window, cx));
                let opened = cx.subscribe_in(&console, window, |main, _, Open(target, kind): &Open, window, cx| {
                    main.open(target.clone(), *kind, window, cx);
                });
                Self::Console(console, opened)
            }
            Kind::Screen => Self::Screen(cx.new(|cx| Screen::new(target, ANY, false, window, cx))),
            Kind::Files => Self::Files(cx.new(|cx| Files::new(target, window, cx))),
        }
    }

    fn label(&self, cx: &Context<Main>) -> (SharedString, &'static str) {
        match self {
            Self::Console(console, _) => (console.read(cx).target.name.clone().into(), "term"),
            Self::Files(files) => (files.read(cx).target.name.clone().into(), "folder"),
            Self::Screen(screen) => (screen.read(cx).target.name.clone().into(), "mon"),
        }
    }

    pub fn shows(&self, target: &Target, kind: Kind, cx: &Context<Main>) -> bool {
        match self {
            Self::Console(..) => false,
            Self::Files(files) => kind == Kind::Files && files.read(cx).target.address == target.address,
            Self::Screen(screen) => kind == Kind::Screen && screen.read(cx).target.address == target.address,
        }
    }

    pub fn view(&self) -> AnyElement {
        match self {
            Self::Console(console, _) => console.clone().into_any_element(),
            Self::Files(files) => files.clone().into_any_element(),
            Self::Screen(screen) => screen.clone().into_any_element(),
        }
    }

    pub fn focus(&self, window: &mut Window, cx: &mut Context<Main>) {
        match self {
            Self::Console(console, _) => {
                let focus = console.read(cx).focus.clone();
                window.focus(&focus, cx);
            }
            Self::Screen(screen) => screen.read(cx).show(),
            Self::Files(_) => {}
        }
    }

    pub fn leave(&self, cx: &Context<Main>) {
        if let Self::Screen(screen) = self {
            screen.read(cx).hide();
        }
    }

    pub fn is_live(&self, cx: &Context<Main>) -> bool {
        match self {
            Self::Console(console, _) => console.read(cx).is_live(),
            Self::Files(files) => files.read(cx).is_live(),
            Self::Screen(screen) => screen.read(cx).is_live(),
        }
    }

    pub fn part(&self, cx: &mut Context<Main>) {
        if !self.is_live(cx) {
            return;
        }
        match self {
            Self::Console(console, _) => console.update(cx, |console, cx| console.part(cx)),
            Self::Files(files) => files.update(cx, |files, cx| files.part(cx)),
            Self::Screen(screen) => screen.update(cx, |screen, cx| screen.part(cx)),
        }
    }

    pub fn finish(&self, cx: &Context<Main>) {
        if let Self::Console(console, _) = self {
            console.read(cx).finish();
        }
    }

    pub fn renew(&self, window: &mut Window, cx: &mut Context<Main>) {
        if self.is_live(cx) {
            return;
        }
        match self {
            Self::Console(console, _) => console.update(cx, |console, cx| console.knock(window, cx)),
            Self::Files(files) => files.update(cx, |files, cx| files.knock(window, cx)),
            Self::Screen(screen) => screen.update(cx, |screen, cx| screen.renew(window, cx)),
        }
    }

    pub fn fills(&self, cx: &Context<Main>) -> bool {
        matches!(self, Self::Screen(screen) if screen.read(cx).is_live())
    }
}

impl Main {
    pub(super) fn header(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let c = colors(cx);
        let fresh = !hub(cx).read(cx).saved.legacy;
        let (home, symbol) = if fresh { (say("Start"), "home") } else { (say("Geräte"), "grid") };
        div()
            .h(px(46.))
            .flex_none()
            .flex()
            .items_center()
            .child(div().pl(px(16.)).pr(px(10.)).h_full().flex().items_center().window_control_area(WindowControlArea::Drag).child(logo(18., cx)))
            .when(self.signed_in, |header| {
                header.child(self.tab(None, home.into(), symbol, &c, cx)).child(div().flex().min_w_0().overflow_hidden().children(
                    self.tabs.iter().enumerate().map(|(index, tab)| {
                        let (label, symbol) = tab.label(cx);
                        self.tab(Some(index), label, symbol, &c, cx)
                    }),
                ))
            })
            .child(div().flex_1().h_full().min_w(px(40.)).window_control_area(WindowControlArea::Drag))
            .children(offer(cx))
            .when(fresh && self.signed_in, |header| header.child(self.pill(&c, cx)))
            .child(div().px(px(6.)).child(small_icon("settings", "cog", &c).on_click(|_, _, cx| crate::windows::settings(cx))))
            .child(control("min", WindowControlArea::Min, &c))
            .child(control(if window.is_maximized() { "restore" } else { "max" }, WindowControlArea::Max, &c))
            .child(control("x", WindowControlArea::Close, &c))
    }

    fn tab(&self, index: Option<usize>, label: SharedString, symbol: &str, c: &Colors, cx: &mut Context<Self>) -> Stateful<Div> {
        let on = self.active == index;
        let (color, hover) = (if on { c.text } else { c.mid }, c.hover);
        div()
            .id(("tab", index.map_or(0, |index| index + 1)))
            .h(px(32.))
            .ml(px(4.))
            .px(px(13.))
            .flex()
            .flex_none()
            .items_center()
            .gap(px(9.))
            .rounded(px(8.))
            .text_size(px(13.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(color)
            .cursor_pointer()
            .when(on, |tab| tab.bg(c.hover))
            .hover(move |style| style.bg(hover))
            .child(icon(symbol, 15., color))
            .child(div().max_w(px(160.)).truncate().child(label))
            .on_click(cx.listener(move |main, _, window, cx| main.show(index, window, cx)))
            .when_some(index, |tab, index| {
                let line = c.line;
                tab.on_mouse_down(MouseButton::Middle, cx.listener(move |main, _, window, cx| main.close(index, window, cx))).child(
                    div()
                        .id(("close", index))
                        .size(px(18.))
                        .mr(px(-5.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(5.))
                        .hover(move |style| style.bg(line))
                        .child(icon("x", 12., c.low))
                        .on_click(cx.listener(move |main, _, window, cx| {
                            cx.stop_propagation();
                            main.close(index, window, cx);
                        })),
                )
            })
    }
}

fn offer(cx: &Context<Main>) -> Option<Stateful<Div>> {
    let News::Ready(version) = &hub(cx).read(cx).news else { return None };
    let button = main_button("offer", fill("Update auf {}", &[&version]), &colors(cx)).h(px(28.)).px(px(12.)).rounded(px(8.)).text_size(px(12.5));
    Some(button.on_click(|_, _, cx| hub(cx).update(cx, |hub, cx| hub.renew(true, cx))))
}

pub fn control(name: &'static str, area: WindowControlArea, c: &Colors) -> Stateful<Div> {
    let closes = matches!(area, WindowControlArea::Close);
    let hover = if closes { gpui::rgb(0xc42b1c) } else { c.hover };
    div()
        .id(name)
        .w(px(46.))
        .h_full()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .window_control_area(area)
        .hover(move |style| style.bg(hover))
        .child(icon(name, 15., c.mid))
}
