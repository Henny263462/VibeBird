use vibebird_screen::words::{Codec, unmark};

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct Frame {
    pub hevc: bool,
    pub width: u32,
    pub height: u32,
    pub key: bool,
    pub sets: Vec<Vec<u8>>,
    pub body: Vec<u8>,
}

fn units(data: &[u8]) -> Vec<&[u8]> {
    let mut starts = Vec::new();
    let mut at = 0;
    while at + 3 <= data.len() {
        match &data[at..at + 3] {
            [0, 0, 1] => {
                starts.push(at);
                at += 3;
            }
            [_, _, last] if *last > 1 => at += 3,
            _ => at += 1,
        }
    }
    let ends = starts.iter().skip(1).copied().chain([data.len()]);
    let unit = |(start, end): (&usize, usize)| {
        let unit = &data[start + 3..end];
        &unit[..unit.iter().rposition(|byte| *byte != 0).map_or(0, |last| last + 1)]
    };
    starts.iter().zip(ends).map(unit).filter(|unit| !unit.is_empty()).collect()
}

fn is_set(codec: Codec, first: u8) -> bool {
    match codec {
        Codec::H264 => matches!(first & 0x1f, 7 | 8),
        Codec::Hevc => matches!(first >> 1 & 0x3f, 32..=34),
    }
}

fn is_divider(codec: Codec, first: u8) -> bool {
    match codec {
        Codec::H264 => matches!(first & 0x1f, 9..=12),
        Codec::Hevc => matches!(first >> 1 & 0x3f, 35..=38),
    }
}

pub fn frame(data: &[u8], key: bool) -> Option<Frame> {
    let (codec, (width, height), data) = unmark(data)?;
    let (mut sets, mut body) = (Vec::<Vec<u8>>::new(), Vec::with_capacity(data.len() + 16));
    for unit in units(data) {
        if is_set(codec, unit[0]) {
            if !sets.iter().any(|set| set == unit) {
                sets.push(unit.to_vec());
            }
        } else if !is_divider(codec, unit[0]) {
            body.extend_from_slice(&(unit.len() as u32).to_be_bytes());
            body.extend_from_slice(unit);
        }
    }
    if codec == Codec::Hevc {
        sets.sort_by_key(|set| set[0] >> 1 & 0x3f);
    } else {
        sets.sort_by_key(|set| set[0] & 0x1f);
    }
    (!body.is_empty()).then_some(Frame { hevc: codec == Codec::Hevc, width, height, key, sets, body })
}

#[cfg(test)]
mod tests {
    use super::*;
    use vibebird_screen::words::mark;

    #[test]
    fn a_stream_becomes_sets_and_sized_units() {
        let stream =
            [&[0, 0, 0, 1, 9, 0xf0][..], &[0, 0, 0, 1, 0x68, 5], &[0, 0, 1, 0x67, 4, 4], &[0, 0, 1, 0x67, 4, 4], &[0, 0, 1, 0x65, 0, 0, 3, 1, 8]]
                .concat();
        let data = [&mark(Codec::H264, (1920, 1080))[..], &stream].concat();
        let made = frame(&data, true).unwrap();
        assert_eq!((made.hevc, made.width, made.height, made.key), (false, 1920, 1080, true));
        assert_eq!(made.sets, [vec![0x67, 4, 4], vec![0x68, 5]]);
        assert_eq!(made.body, [0, 0, 0, 6, 0x65, 0, 0, 3, 1, 8]);

        let hevc = [&mark(Codec::Hevc, (64, 64))[..], &[0, 0, 1, 0x42, 1], &[0, 0, 1, 0x40, 1], &[0, 0, 1, 0x02, 1, 7]].concat();
        let made = frame(&hevc, false).unwrap();
        assert_eq!(made.sets, [vec![0x40, 1], vec![0x42, 1]]);
        assert_eq!(made.body, [0, 0, 0, 3, 2, 1, 7]);
        assert_eq!(frame(&mark(Codec::H264, (2, 2)), true), None);
        assert_eq!(frame(&[1], true), None);
    }
}
