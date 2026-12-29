use vibebird_speech::say;
use super::whirl::waiting;
use super::widgets::{check, field, icon, main_button, problem, quiet_button};
use crate::connect::Trouble;
use crate::device::Target;
use crate::hub::{Given, hub};
use crate::theme::colors;
use gpui::{AnyElement, Context, Entity, EventEmitter, FontWeight, Subscription, Window, div, prelude::*, px};
use gpui_component::input::{InputEvent, InputState};
use vibebird_remote::Session;

pub struct Opened(pub Session);

enum State {
    Connecting,
    Asking(Option<String>),
    Changed(String),
    Failed(String),
}

pub struct Gate {
    target: Target,
    state: State,
    user: Entity<InputState>,
    password: Entity<InputState>,
    remember: bool,
    trusted: Option<String>,
    _watch: Vec<Subscription>,
}

impl EventEmitter<Opened> for Gate {}

impl Gate {
    pub fn new(target: Target, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let known = hub(cx).read(cx).saved.known.get(&target.address).cloned().unwrap_or_default();
        let user = cx.new(|cx| crate::language::input("Benutzername", window, cx).default_value(known.user));
        let password = cx.new(|cx| crate::language::input("Leer lassen für SSH-Schlüssel", window, cx).masked(true));
        let watch = vec![cx.subscribe_in(&user, window, Self::typed), cx.subscribe_in(&password, window, Self::typed)];
        let mut gate = Self { target, state: State::Connecting, user, password, remember: true, trusted: None, _watch: watch };
        gate.open(false, window, cx);
        gate
    }

    fn typed(&mut self, _: &Entity<InputState>, event: &InputEvent, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(event, InputEvent::PressEnter { .. }) {
            self.open(true, window, cx);
        }
    }

    fn open(&mut self, with_form: bool, window: &mut Window, cx: &mut Context<Self>) {
        let user = self.user.read(cx).value().trim().to_string();
        if with_form && user.is_empty() {
            return;
        }
        let given = with_form.then(|| Given { user, password: self.password.read(cx).value().to_string(), remember: self.remember });
        self.state = State::Connecting;
        cx.notify();
        let (target, trusted) = (self.target.clone(), self.trusted.clone());
        let opening = hub(cx).update(cx, |hub, cx| hub.connect(target, given, trusted, cx));
        cx.spawn_in(window, async move |this, cx| {
            let opened = opening.await;
            let _ = this.update_in(cx, |gate, window, cx| {
                match opened {
                    Ok(session) => cx.emit(Opened(session)),
                    Err(Trouble::Access(problem)) => {
                        gate.state = State::Asking(problem);
                        let first = if gate.user.read(cx).value().is_empty() { &gate.user } else { &gate.password };
                        first.clone().update(cx, |input, cx| input.focus(window, cx));
                    }
                    Err(Trouble::Changed(found)) => gate.state = State::Changed(found),
                    Err(Trouble::Failed(problem)) => gate.state = State::Failed(problem),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn form(&self, trouble: Option<String>, cx: &mut Context<Self>) -> AnyElement {
        let c = colors(cx);
        div()
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(field(say("Benutzer"), &self.user, &c))
            .child(field(say("Passwort"), &self.password, &c))
            .child(check("remember", self.remember, say("Passwort auf diesem PC merken"), &c).on_click(cx.listener(|gate, _, _, cx| {
                gate.remember = !gate.remember;
                cx.notify();
            })))
            .children(trouble.map(|text| problem(text, &c)))
            .child(main_button("open", say("Verbinden"), &c).on_click(cx.listener(|gate, _, window, cx| gate.open(true, window, cx))))
            .into_any_element()
    }

    fn changed(&self, found: String, cx: &mut Context<Self>) -> AnyElement {
        let c = colors(cx);
        let trust = found.clone();
        div()
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(say("Das Gerät hat eine andere Kennung als beim letzten Mal. Das ist normal, wenn es neu installiert wurde. Sonst brich hier ab."))
            .child(div().text_size(px(12.)).font_family(crate::theme::MONO).text_color(c.mid).child(found))
            .child(quiet_button("trust", say("Neue Kennung übernehmen"), &c).on_click(cx.listener(move |gate, _, window, cx| {
                gate.trusted = Some(trust.clone());
                gate.open(false, window, cx);
            })))
            .into_any_element()
    }

    fn failed(&self, text: String, cx: &mut Context<Self>) -> AnyElement {
        let c = colors(cx);
        div()
            .flex()
            .flex_col()
            .gap(px(18.))
            .child(div().text_color(c.mid).child(text))
            .child(main_button("retry", say("Erneut versuchen"), &c).on_click(cx.listener(|gate, _, window, cx| gate.open(false, window, cx))))
            .into_any_element()
    }
}

impl Render for Gate {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = colors(cx);
        let content = match &self.state {
            State::Connecting => return waiting(self.target.name.clone().into(), say("Verbinde …"), &c),
            State::Asking(problem) => self.form(problem.clone(), cx),
            State::Changed(found) => self.changed(found.clone(), cx),
            State::Failed(text) => self.failed(text.clone(), cx),
        };
        div().size_full().flex().items_center().justify_center().bg(c.bg).pb(px(40.)).child(
            div()
                .w(px(340.))
                .flex()
                .flex_col()
                .child(icon(self.target.icon(), 34., c.main))
                .child(div().mt(px(14.)).text_size(px(22.)).font_weight(FontWeight::SEMIBOLD).child(self.target.name.clone()))
                .child(div().mb(px(22.)).text_size(px(13.)).text_color(c.low).font_family(crate::theme::MONO).child(self.target.address.clone()))
                .child(content),
        )
    }
}
