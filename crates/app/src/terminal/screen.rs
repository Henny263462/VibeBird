use alacritty_terminal::event::{Event, EventListener};
use alacritty_terminal::grid::{Dimensions, Scroll};
use alacritty_terminal::index::{Column, Line, Point, Side};
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::term::{Config, Term, TermMode};
use alacritty_terminal::vte::ansi::{CursorShape, CursorStyle, Processor};
use std::cell::RefCell;
use std::rc::Rc;

const HISTORY: usize = 20_000;

#[derive(Clone, Default)]
pub struct Mail(Rc<RefCell<Vec<Event>>>);

impl EventListener for Mail {
    fn send_event(&self, event: Event) {
        self.0.borrow_mut().push(event);
    }
}

#[derive(Clone, Copy, PartialEq)]
pub struct Size {
    pub columns: usize,
    pub rows: usize,
}

impl Dimensions for Size {
    fn total_lines(&self) -> usize {
        self.rows
    }

    fn screen_lines(&self) -> usize {
        self.rows
    }

    fn columns(&self) -> usize {
        self.columns
    }
}

pub struct Screen {
    pub term: Term<Mail>,
    pub size: Size,
    parser: Processor,
    mail: Mail,
    bar: bool,
}

impl Screen {
    pub fn new(size: Size) -> Self {
        let mail = Mail::default();
        Self { term: Term::new(config(false), &size, mail.clone()), size, parser: Processor::new(), mail, bar: false }
    }

    pub fn shape(&mut self, bar: bool) {
        if self.bar != bar {
            self.bar = bar;
            self.term.set_options(config(bar));
        }
    }

    pub fn feed(&mut self, data: &[u8]) -> Vec<Event> {
        self.parser.advance(&mut self.term, data);
        self.mail.0.take()
    }

    pub fn is_held(&self) -> bool {
        self.parser.sync_timeout().sync_timeout().is_some()
    }

    pub fn release(&mut self) -> Vec<Event> {
        self.parser.stop_sync(&mut self.term);
        self.mail.0.take()
    }

    pub fn resize(&mut self, size: Size) {
        self.size = size;
        self.term.resize(size);
    }

    pub fn mode(&self) -> TermMode {
        *self.term.mode()
    }

    pub fn scroll(&mut self, lines: i32) {
        self.term.scroll_display(Scroll::Delta(lines));
    }

    pub fn go_bottom(&mut self) {
        self.term.scroll_display(Scroll::Bottom);
    }

    pub fn point(&self, column: usize, row: usize) -> Point {
        let offset = self.term.grid().display_offset() as i32;
        Point::new(Line(row as i32 - offset), Column(column.min(self.size.columns - 1)))
    }

    pub fn select(&mut self, kind: SelectionType, point: Point, side: Side) {
        self.term.selection = Some(Selection::new(kind, point, side));
    }

    pub fn extend(&mut self, point: Point, side: Side) {
        if let Some(selection) = &mut self.term.selection {
            selection.update(point, side);
        }
    }

    pub fn selected(&self) -> Option<String> {
        self.term.selection_to_string().filter(|text| !text.is_empty())
    }

    pub fn paste(&self, text: &str) -> Vec<u8> {
        let plain = text.replace("\r\n", "\r").replace('\n', "\r").replace('\x1b', "");
        if self.mode().contains(TermMode::BRACKETED_PASTE) { format!("\x1b[200~{plain}\x1b[201~").into_bytes() } else { plain.into_bytes() }
    }
}

fn config(bar: bool) -> Config {
    let shape = if bar { CursorShape::Beam } else { CursorShape::Block };
    Config { scrolling_history: HISTORY, default_cursor_style: CursorStyle { shape, blinking: false }, ..Default::default() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_questions_and_keeps_selection() {
        let mut screen = Screen::new(Size { columns: 20, rows: 4 });
        let asked = screen.feed(b"hallo welt\x1b[6n");
        assert!(asked.iter().any(|event| matches!(event, Event::PtyWrite(text) if text == "\x1b[1;11R")));
        screen.select(SelectionType::Semantic, screen.point(7, 0), Side::Left);
        assert_eq!(screen.selected().as_deref(), Some("welt"));
        assert_eq!(screen.paste("a\r\nb\x1bc"), b"a\rbc");
        screen.feed(b"\x1b[?2004h");
        assert_eq!(screen.paste("x"), b"\x1b[200~x\x1b[201~");
    }
}
