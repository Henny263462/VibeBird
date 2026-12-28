use super::{Console, boxes, palette, screen::Size, style};
use crate::theme::{MONO, colors};
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::term::TermMode;
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::vte::ansi::CursorShape;
use gpui::{
    App, Bounds, Element, ElementId, ElementInputHandler, Entity, Font, FontStyle, FontWeight, GlobalElementId, Hsla, InspectorElementId, LayoutId,
    Pixels, ShapedLine, StrikethroughStyle, Style, TextAlign, TextRun, UnderlineStyle, Window, fill, font, outline, point, px, relative, rgb, size,
};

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
    under: Vec<Bounds<Pixels>>,
    thumb: Option<(Bounds<Pixels>, Hsla)>,
    cell: Pixels,
    row: Pixels,
    main: Hsla,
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
        let pen = self.0.read(cx).pen.clone();
        let (letters, high) = (style::text(&pen), style::row(&pen));
        let cell = text.ch_advance(text.resolve_font(&mono()), letters).unwrap_or(letters * 0.6);
        let fits = Size { columns: ((bounds.size.width / cell) as usize).max(4), rows: ((bounds.size.height / high) as usize).max(2) };
        self.0.update(cx, |console, _| console.fit(fits, bounds, cell, high));
        let theme = palette::theme(&pen, &colors(cx));
        let focused = self.0.read(cx).focus.is_focused(window);
        draw(self.0.read(cx), bounds, focused, theme, window)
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
        let (high, main) = (picture.row, picture.main);
        let place = |column: usize, row: usize| point(bounds.origin.x + picture.cell * column as f32, bounds.origin.y + high * row as f32);
        for (area, color) in picture.backs.drain(..) {
            window.paint_quad(fill(area, color));
        }
        for (letter, column, row, color) in picture.boxes.drain(..) {
            boxes::paint(letter, Bounds::new(place(column, row), size(picture.cell, high)), color, window);
        }
        for (line, column, row) in &picture.lines {
            let _ = line.paint(place(*column, *row), high, TextAlign::Left, None, window, cx);
        }
        for area in picture.under.drain(..) {
            window.paint_quad(fill(area, main));
        }
        if let Some((area, color)) = picture.thumb {
            window.paint_quad(fill(area, color).corner_radii(px(3.)));
        }
        if let Some((shape, area, letter)) = picture.cursor.take() {
            match shape {
                CursorShape::HollowBlock => window.paint_quad(outline(area, main, gpui::BorderStyle::Solid)),
                CursorShape::Beam => window.paint_quad(fill(Bounds::new(area.origin, size(px(2.), high)), main)),
                CursorShape::Underline => {
                    window.paint_quad(fill(Bounds::new(point(area.origin.x, area.bottom() - px(3.)), size(area.size.width, px(2.))), main));
                }
                _ => window.paint_quad(fill(area, main)),
            }
            if let Some(letter) = letter {
                let _ = letter.paint(area.origin, high, TextAlign::Left, None, window, cx);
            }
        }
    }
}

fn draw(console: &Console, bounds: Bounds<Pixels>, focused: bool, theme: &palette::Theme, window: &mut Window) -> Picture {
    let (cell, high, letters) = (console.cell, console.row, style::text(&console.pen));
    let mut picture = Picture { cell, row: high, main: rgb(theme.cursor).into(), thumb: thumb(console, bounds, theme), ..Default::default() };
    let content = console.screen.term.renderable_content();
    let offset = content.display_offset as i32;
    let area = |column: usize, row: usize, width: usize| {
        let left = (bounds.origin.x + cell * column as f32).floor();
        let right = (bounds.origin.x + cell * (column + width) as f32).floor();
        Bounds::new(point(left, bounds.origin.y + high * row as f32), size(right - left, high))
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
        let mut front = palette::color(item.fg, content.colors, theme);
        let mut back = palette::color(item.bg, content.colors, theme);
        if flags.contains(Flags::INVERSE) {
            std::mem::swap(&mut front, &mut back);
        }
        if flags.contains(Flags::DIM) {
            front = front.opacity(0.65);
        }
        if content.selection.is_some_and(|range| range.contains(item.point)) {
            back = rgb(theme.mark).into();
        }
        if back != Hsla::from(rgb(theme.back)) {
            picture.backs.push((area(column, row, 1 + wide as usize), back));
        }
        if console.link.as_ref().is_some_and(|link| (link.from..=link.to).contains(&item.point)) {
            let whole = area(column, row, 1 + wide as usize);
            picture.under.push(Bounds::new(point(whole.origin.x, whole.bottom() - px(2.)), size(whole.size.width, px(1.))));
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
    picture.lines = pieces
        .into_iter()
        .map(|piece| (shape(piece.text, piece.look, (!piece.wide).then_some(cell), letters, window), piece.column, piece.row))
        .collect();
    let row = content.cursor.point.line.0 + offset;
    let visible = content.mode.contains(TermMode::SHOW_CURSOR) && content.cursor.shape != CursorShape::Hidden;
    if visible && console.is_live() && (0..console.screen.size.rows as i32).contains(&row) {
        let (letter, wide) = under_cursor.unwrap_or((' ', false));
        let column = content.cursor.point.column.0;
        let form = if focused { content.cursor.shape } else { CursorShape::HollowBlock };
        let inside = Look { color: rgb(theme.back).into(), flags: Flags::empty() };
        let letter = (form == CursorShape::Block && letter != ' ').then(|| shape(letter.to_string(), inside, None, letters, window));
        picture.cursor = Some((form, area(column, row as usize, 1 + wide as usize), letter));
    }
    picture
}

pub fn thumb(console: &Console, bounds: Bounds<Pixels>, theme: &palette::Theme) -> Option<(Bounds<Pixels>, Hsla)> {
    let term = &console.screen.term;
    let (rows, history, offset) = (console.screen.size.rows as f32, term.history_size() as f32, term.grid().display_offset() as f32);
    if history == 0. {
        return None;
    }
    let long = (bounds.size.height * (rows / (rows + history))).max(px(28.));
    let top = bounds.origin.y + (bounds.size.height - long) * ((history - offset) / history);
    let strong = offset > 0. || console.sliding;
    Some((Bounds::new(point(bounds.right() + px(8.), top), size(px(5.), long)), theme.dims(if strong { 0.45 } else { 0.16 })))
}

fn shape(text: String, look: Look, width: Option<Pixels>, letters: Pixels, window: &mut Window) -> ShapedLine {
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
    window.text_system().shape_line(text.into(), letters, &[run], width)
}
