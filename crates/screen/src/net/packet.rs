use crate::words::Act;

pub const PIECE: usize = 1200;
pub const HEAD: usize = 20;
pub const LARGEST: usize = PIECE + HEAD;

const VIDEO: u8 = 1;
const SOUND: u8 = 2;
const PONG: u8 = 3;
const ACTS: u8 = 10;
const REPORT: u8 = 11;
const MISS: u8 = 12;
const FRESH: u8 = 13;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Head {
    pub key: bool,
    pub frame: u32,
    pub index: u16,
    pub pieces: u16,
    pub spare: u16,
    pub length: u32,
    pub stamp: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Report {
    pub stamp: u32,
    pub loss: u16,
    pub queue: u16,
    pub kilobits: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Pong {
    pub stamp: u32,
    pub newest: u32,
    pub done: u32,
    pub encode: u16,
}

#[derive(Debug, PartialEq)]
pub enum Packet<'a> {
    Video(Head, &'a [u8]),
    Sound(u32, &'a [u8]),
    Pong(Pong),
    Acts(u32, Vec<Act>),
    Report(Report),
    Miss(u32, Vec<u16>),
    Fresh,
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
        let (first, rest) = self.0.split_first_chunk::<N>()?;
        self.0 = rest;
        Some(*first)
    }

    fn byte(&mut self) -> Option<u8> {
        self.take::<1>().map(|[byte]| byte)
    }

    fn short(&mut self) -> Option<u16> {
        self.take().map(u16::from_le_bytes)
    }

    fn long(&mut self) -> Option<u32> {
        self.take().map(u32::from_le_bytes)
    }
}

pub fn read(bytes: &[u8]) -> Option<Packet<'_>> {
    let mut from = Reader(bytes);
    Some(match from.byte()? {
        VIDEO => {
            let head = Head {
                key: from.byte()? != 0,
                frame: from.long()?,
                index: from.short()?,
                pieces: from.short()?,
                spare: from.short()?,
                length: from.long()?,
                stamp: from.long()?,
            };
            Packet::Video(head, from.0)
        }
        SOUND => Packet::Sound(from.long()?, from.0),
        PONG => Packet::Pong(Pong { stamp: from.long()?, newest: from.long()?, done: from.long()?, encode: from.short()? }),
        ACTS => Packet::Acts(from.long()?, postcard::from_bytes(from.0).ok()?),
        REPORT => Packet::Report(Report { stamp: from.long()?, loss: from.short()?, queue: from.short()?, kilobits: from.long()? }),
        MISS => {
            let frame = from.long()?;
            Packet::Miss(frame, from.0.as_chunks::<2>().0.iter().map(|pair| u16::from_le_bytes(*pair)).collect())
        }
        FRESH => Packet::Fresh,
        _ => return None,
    })
}

pub fn video(head: &Head, piece: &[u8]) -> Vec<u8> {
    let mut packet = Vec::with_capacity(HEAD + piece.len());
    packet.extend_from_slice(&[VIDEO, u8::from(head.key)]);
    packet.extend_from_slice(&head.frame.to_le_bytes());
    packet.extend_from_slice(&head.index.to_le_bytes());
    packet.extend_from_slice(&head.pieces.to_le_bytes());
    packet.extend_from_slice(&head.spare.to_le_bytes());
    packet.extend_from_slice(&head.length.to_le_bytes());
    packet.extend_from_slice(&head.stamp.to_le_bytes());
    packet.extend_from_slice(piece);
    packet
}

pub fn sound(number: u32, body: &[u8]) -> Vec<u8> {
    [&[SOUND][..], &number.to_le_bytes(), body].concat()
}

pub fn pong(pong: &Pong) -> Vec<u8> {
    [&[PONG][..], &pong.stamp.to_le_bytes(), &pong.newest.to_le_bytes(), &pong.done.to_le_bytes(), &pong.encode.to_le_bytes()].concat()
}

pub fn acts(first: u32, acts: &[Act]) -> Vec<u8> {
    [&[ACTS][..], &first.to_le_bytes(), &postcard::to_stdvec(acts).unwrap_or_default()].concat()
}

pub fn report(report: &Report) -> Vec<u8> {
    [&[REPORT][..], &report.stamp.to_le_bytes(), &report.loss.to_le_bytes(), &report.queue.to_le_bytes(), &report.kilobits.to_le_bytes()].concat()
}

pub fn miss(frame: u32, pieces: &[u16]) -> Vec<u8> {
    let mut packet = [&[MISS][..], &frame.to_le_bytes()].concat();
    packet.extend(pieces.iter().take(PIECE / 2).flat_map(|piece| piece.to_le_bytes()));
    packet
}

pub fn fresh() -> Vec<u8> {
    vec![FRESH]
}
