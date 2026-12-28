use super::{Console, boxes, palette, screen::Size};
use crate::theme::{Colors, MONO, colors};
use alacritty_terminal::term::TermMode;
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::vte::ansi::CursorShape;
use gpui::{
    App, Bounds, Element, ElementId, ElementInputHandler, Entity, Font, FontStyle, FontWeight, GlobalElementId, Hsla, InspectorElementId, LayoutId,
    Pixels, ShapedLine, StrikethroughStyle, Style, TextAlign, TextRun, UnderlineStyle, Window, fill, font, outline, point, px, relative, size,
};

pub const TEXT: Pixels = px(13.5);
pub const ROW: Pixels = px(20.);

pub struct Grid(pub Entity<Console>);

#[derive(PartialEq, Clone, Copy)]
struct Look {
    color: Hsla,
    flags: Flags,
}

struct Piece {
    column: usize,
    row: usize,
    text: String,
    look: Look,
    wide: bool,
}

#[derive(Default)]
pub struct Picture {
    backs: Vec<(Bounds<Pixels>, Hsla)>,
    lines: Vec<(ShapedLine, usize, usize)>,
    boxes: Vec<(char, usize, usize, Hsla)>,
    cursor: Option<(CursorShape, Bounds<Pixels>, Option<ShapedLine>)>,
    cell: Pixels,
}

pub fn mono() -> Font {
    Font { features: gpui::FontFeatures::disable_ligatures(), ..font(MONO) }
}

impl Element for Grid {
    type RequestLayoutState = ();
    type PrepaintState = Picture;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, window: &mut Window, cx: &mut App) -> (LayoutId, ()) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        style.size.height = relative(1.).into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Picture {
        let text = window.text_system().clone();
        let cell = text.ch_advance(text.resolve_font(&mono()), TEXT).unwrap_or(px(8.1));
        let fits = Size { columns: ((bounds.size.width / cell) as usize).max(4), rows: ((bounds.size.height / ROW) as usize).max(2) };
        self.0.update(cx, |console, _| console.fit(fits, bounds, cell));
        let (c, focused) = (colors(cx), self.0.read(cx).focus.is_focused(window));
        draw(self.0.read(cx), bounds, cell, focused, &c, window)
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        picture: &mut Picture,
        window: &mut Window,
        cx: &mut App,
    ) {
        let focus = self.0.read(cx).focus.clone();
        window.handle_input(&focus, ElementInputHandler::new(bounds, self.0.clone()), cx);
        let place = |column: usize, row: usize| point(bounds.origin.x + picture.cell * column as f32, bounds.origin.y + ROW * row as f32);
        for (area, color) in picture.backs.drain(..) {
            window.paint_quad(fill(area, color));
        }
        for (letter, column, row, color) in picture.boxes.drain(..) {
            boxes::paint(letter, Bounds::new(place(column, row), size(picture.cell, ROW)), color, window);
        }
        for (line, column, row) in &picture.lines {
            let _ = line.paint(place(*column, *row), ROW, TextAlign::Left, None, window, cx);
        }
        let main = colors(cx).main;
        if let Some((shape, area, letter)) = picture.cursor.take() {
            match shape {
                CursorShape::HollowBlock => window.paint_quad(outline(area, main, gpui::BorderStyle::Solid)),
                CursorShape::Beam => window.paint_quad(fill(Bounds::new(area.origin, size(px(2.), ROW)), main)),
                CursorShape::Underline => {
                    window.paint_quad(fill(Bounds::new(point(area.origin.x, area.bottom() - px(3.)), size(area.size.width, px(2.))), main));
                }
                _ => window.paint_quad(fill(area, main)),
            }
            if let Some(letter) = letter {
                let _ = letter.paint(area.origin, ROW, TextAlign::Left, None, window, cx);
            }
        }
    }
}

fn draw(console: &Console, bounds: Bounds<Pixels>, cell: Pixels, focused: bool, c: &Colors, window: &mut Window) -> Picture {
    let mut picture = Picture { cell, ..Default::default() };
    let content = console.screen.term.renderable_content();
    let offset = content.display_offset as i32;
    let area = |column: usize, row: usize, width: usize| {
        let left = (bounds.origin.x + cell * column as f32).floor();
        let right = (bounds.origin.x + cell * (column + width) as f32).floor();
        Bounds::new(point(left, bounds.origin.y + ROW * row as f32), size(right - left, ROW))
    };
    let mut pieces: Vec<Piece> = Vec::new();
    let mut under_cursor = None;
    for item in content.display_iter {
        let (row, column) = ((item.point.line.0 + offset) as usize, item.point.column.0);
        let flags = item.flags;
        if flags.intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER) {
            continue;
        }
        let wide = flags.contains(Flags::WIDE_CHAR);
        let mut front = palette::color(item.fg, content.colors, c);
        let mut back = palette::color(item.bg, content.colors, c);
        if flags.contains(Flags::INVERSE) {
            std::mem::swap(&mut front, &mut back);
        }
        if flags.contains(Flags::DIM) {
            front = front.opacity(0.65);
        }
        if content.selection.is_some_and(|range| range.contains(item.point)) {
            back = if c.dark { gpui::rgb(0x6b3320) } else { gpui::rgb(0xf7c9b5) }.into();
        }
        if back != Hsla::from(c.term) {
            picture.backs.push((area(column, row, 1 + wide as usize), back));
        }
        if item.point == content.cursor.point {
            under_cursor = Some((item.c, wide));
        }
        let decorated = flags.intersects(Flags::ALL_UNDERLINES | Flags::STRIKEOUT);
        if flags.contains(Flags::HIDDEN) || (item.c == ' ' && !decorated) || item.c == '\t' {
            continue;
        }
        if boxes::is_drawn(item.c) {
            picture.boxes.push((item.c, column, row, front));
            continue;
        }
        let look = Look { color: front, flags: flags & (Flags::BOLD_ITALIC | Flags::ALL_UNDERLINES | Flags::STRIKEOUT) };
        let special = wide || !item.c.is_ascii() || item.zerowidth().is_some();
        match pieces.last_mut() {
            Some(last) if !special && !last.wide && last.row == row && last.look == look && last.column + last.text.len() == column => {
                last.text.push(item.c)
            }
            _ => {
                let mut text = String::from(item.c);
                text.extend(item.zerowidth().into_iter().flatten());
                pieces.push(Piece { column, row, text, look, wide: special });
            }
        }
    }
    picture.lines =
        pieces.into_iter().map(|piece| (shape(piece.text, piece.look, (!piece.wide).then_some(cell), window), piece.column, piece.row)).collect();
    let row = content.cursor.point.line.0 + offset;
    let visible = content.mode.contains(TermMode::SHOW_CURSOR) && content.cursor.shape != CursorShape::Hidden;
    if visible && console.is_live() && (0..console.screen.size.rows as i32).contains(&row) {
        let (letter, wide) = under_cursor.unwrap_or((' ', false));
        let column = content.cursor.point.column.0;
        let form = if focused { content.cursor.shape } else { CursorShape::HollowBlock };
        let white = Look { color: gpui::white(), flags: Flags::empty() };
        let letter = (form == CursorShape::Block && letter != ' ').then(|| shape(letter.to_string(), white, None, window));
        picture.cursor = Some((form, area(column, row as usize, 1 + wide as usize), letter));
    }
    picture
}

fn shape(text: String, look: Look, width: Option<Pixels>, window: &mut Window) -> ShapedLine {
    let mut font = mono();
    if look.flags.contains(Flags::BOLD) {
        font.weight = FontWeight::BOLD;
    }
    if look.flags.contains(Flags::ITALIC) {
        font.style = FontStyle::Italic;
    }
    let underline = look.flags.intersects(Flags::ALL_UNDERLINES).then(|| UnderlineStyle {
        color: Some(look.color),
        thickness: px(1.),
        wavy: look.flags.contains(Flags::UNDERCURL),
    });
    let strikethrough = look.flags.contains(Flags::STRIKEOUT).then(|| StrikethroughStyle { color: Some(look.color), thickness: px(1.) });
    let run = TextRun { len: text.len(), font, color: look.color, background_color: None, underline, strikethrough };
    window.text_system().shape_line(text.into(), TEXT, &[run], width)
}
