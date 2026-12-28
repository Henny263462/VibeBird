use super::Console;
use super::screen::Screen;
use alacritty_terminal::index::Point;
use alacritty_terminal::term::cell::Flags;
use gpui::{App, Context, Modifiers, Pixels};
use std::ops::Range;

#[derive(Clone, PartialEq)]
pub struct Link {
    pub address: String,
    pub from: Point,
    pub to: Point,
}

impl Link {
    pub fn open(&self, cx: &App) {
        if ["http://", "https://"].iter().any(|start| self.address.starts_with(start)) {
            cx.open_url(&self.address);
        }
    }
}

impl Screen {
    pub fn link(&self, point: Point) -> Option<Link> {
        let grid = self.term.grid();
        let (first, last) = (self.term.line_search_left(point), self.term.line_search_right(point));
        let mut cells = vec![(grid[first].c, first)];
        cells.extend(
            grid.iter_from(first)
                .take_while(|cell| cell.point <= last)
                .filter(|cell| !cell.flags.intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER))
                .map(|cell| (cell.c, cell.point)),
        );
        let at = cells.iter().rposition(|(_, place)| *place <= point)?;
        let (address, found) = match grid[point].hyperlink() {
            Some(link) => {
                let same = |index: &usize| grid[cells[*index].1].hyperlink().as_ref() == Some(&link);
                let from = (0..=at).rev().take_while(same).last().unwrap_or(at);
                (link.uri().to_string(), from..(at..cells.len()).take_while(same).last().unwrap_or(at) + 1)
            }
            None => {
                let letters: Vec<char> = cells.iter().map(|(letter, _)| *letter).collect();
                let found = address(&letters, at)?;
                (letters[found.clone()].iter().collect(), found)
            }
        };
        Some(Link { address, from: cells[found.start].1, to: cells[found.end - 1].1 })
    }
}

impl Console {
    pub(super) fn hover(&mut self, position: gpui::Point<Pixels>, held: Modifiers, cx: &mut Context<Self>) {
        let link = held.control.then(|| self.link_at(position)).flatten();
        if self.link != link {
            self.link = link;
            cx.notify();
        }
    }

    pub(super) fn link_at(&self, position: gpui::Point<Pixels>) -> Option<Link> {
        let (column, row, _) = self.cell_at(position);
        self.screen.link(self.screen.point(column, row))
    }
}

fn address(letters: &[char], at: usize) -> Option<Range<usize>> {
    let begins = |index: usize, word: &str| word.chars().enumerate().all(|(step, letter)| letters.get(index + step) == Some(&letter));
    let start = (0..=at).rev().find(|index| begins(*index, "https://") || begins(*index, "http://"))?;
    let stops = |letter: &char| letter.is_whitespace() || letter.is_control() || "<>\"'`{}|\\^│".contains(*letter);
    let mut end = start + letters[start..].iter().take_while(|letter| !stops(letter)).count();
    loop {
        let found = &letters[start..end];
        let more = |open: char, close: char| {
            found.iter().filter(|letter| **letter == close).count() > found.iter().filter(|letter| **letter == open).count()
        };
        let loose = match found.last()? {
            '.' | ',' | ';' | ':' | '!' | '?' => true,
            ')' => more('(', ')'),
            ']' => more('[', ']'),
            _ => false,
        };
        if !loose {
            break;
        }
        end -= 1;
    }
    (at < end).then_some(start..end)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terminal::screen::Size;

    #[test]
    fn finds_addresses_under_the_mouse() {
        let find = |text: &str, at: usize| {
            let letters: Vec<char> = text.chars().collect();
            address(&letters, at).map(|found| letters[found].iter().collect::<String>())
        };
        assert_eq!(find("Siehe https://a.de/b?c=1, dort", 12).as_deref(), Some("https://a.de/b?c=1"));
        assert_eq!(find("(https://a.de/x_(y))", 3).as_deref(), Some("https://a.de/x_(y)"));
        assert_eq!(find("https://a.de dort", 14), None);
        assert_eq!(find("kein Link", 3), None);
    }

    #[test]
    fn addresses_go_over_the_end_of_a_line() {
        let mut screen = Screen::new(Size { columns: 12, rows: 4 });
        screen.feed(b"\r\nx https://example.org/lang ok");
        let link = screen.link(screen.point(2, 2)).unwrap();
        assert_eq!(link.address, "https://example.org/lang");
        assert_eq!((link.from, link.to), (screen.point(2, 1), screen.point(1, 3)));
        screen.feed(b"\r\n\x1b]8;;https://a.de\x1b\\Hier\x1b]8;;\x1b\\ da");
        let row = screen.term.grid().cursor.point.line.0 as usize;
        assert_eq!(screen.link(screen.point(1, row)).unwrap().address, "https://a.de");
        assert!(screen.link(screen.point(5, row)).is_none());
    }
}
