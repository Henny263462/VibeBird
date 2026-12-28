use super::packet::{Head, PIECE, video};
use std::collections::VecDeque;

const KEPT: usize = 240;

pub fn split(frame: u32, key: bool, stamp: u32, data: &[u8], spare: f32) -> Vec<Vec<u8>> {
    let pieces: Vec<Vec<u8>> = data
        .chunks(PIECE)
        .map(|chunk| {
            let mut piece = chunk.to_vec();
            piece.resize(PIECE, 0);
            piece
        })
        .collect();
    let extra = if spare > 0. { ((pieces.len() as f32 * spare).ceil() as usize).max(1) } else { 0 };
    let extra = if extra > 0 { reed_solomon_simd::encode(pieces.len(), extra, &pieces).unwrap_or_default() } else { Vec::new() };
    let mut head = Head { key, frame, index: 0, pieces: pieces.len() as u16, spare: extra.len() as u16, length: data.len() as u32, stamp };
    let last = pieces.len() - 1;
    let tail = data.len() - last * PIECE;
    let whole = pieces.iter().chain(extra.iter()).enumerate();
    whole
        .map(|(index, piece)| {
            head.index = index as u16;
            video(&head, if index == last { &piece[..tail] } else { piece })
        })
        .collect()
}

#[derive(Default)]
pub struct Shelf(VecDeque<(u32, Vec<Vec<u8>>)>);

impl Shelf {
    pub fn keep(&mut self, frame: u32, packets: Vec<Vec<u8>>) {
        self.0.push_back((frame, packets));
        if self.0.len() > KEPT {
            self.0.pop_front();
        }
    }

    pub fn find<'a>(&'a self, frame: u32, wanted: &'a [u16]) -> impl Iterator<Item = &'a Vec<u8>> + 'a {
        let packets = self.0.iter().rev().find(|(number, _)| *number == frame).map(|(_, packets)| packets);
        let all = wanted.is_empty();
        packets.into_iter().flat_map(move |packets| {
            packets.iter().enumerate().filter(move |(index, _)| all || wanted.contains(&(*index as u16))).map(|(_, packet)| packet)
        })
    }
}
