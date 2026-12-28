use crate::words::Shape;
use windows::Win32::Graphics::Dxgi::{
    DXGI_OUTDUPL_POINTER_SHAPE_INFO, DXGI_OUTDUPL_POINTER_SHAPE_TYPE_COLOR, DXGI_OUTDUPL_POINTER_SHAPE_TYPE_MASKED_COLOR,
    DXGI_OUTDUPL_POINTER_SHAPE_TYPE_MONOCHROME,
};

const CLEAR: [u8; 4] = [0, 0, 0, 0];
const BLACK: [u8; 4] = [0, 0, 0, 255];
const WHITE: [u8; 4] = [255, 255, 255, 255];

pub fn read(about: &DXGI_OUTDUPL_POINTER_SHAPE_INFO, bytes: &[u8]) -> Option<Shape> {
    let kind = about.Type as i32;
    let mono = kind == DXGI_OUTDUPL_POINTER_SHAPE_TYPE_MONOCHROME.0;
    let (width, height, pitch) = (about.Width as usize, if mono { about.Height / 2 } else { about.Height } as usize, about.Pitch as usize);
    let mut pixels = Vec::with_capacity(width * height * 4);
    for y in 0..height {
        for x in 0..width {
            let pixel = if mono {
                let bit = |row: usize| bytes.get(row * pitch + x / 8).map(|byte| byte >> (7 - x % 8) & 1);
                match (bit(y)?, bit(y + height)?) {
                    (0, 0) => BLACK,
                    (0, _) => WHITE,
                    (_, 0) => CLEAR,
                    _ => BLACK,
                }
            } else {
                let at = y * pitch + x * 4;
                let pixel: [u8; 4] = bytes.get(at..at + 4)?.try_into().ok()?;
                match kind {
                    kind if kind == DXGI_OUTDUPL_POINTER_SHAPE_TYPE_COLOR.0 => pixel,
                    kind if kind == DXGI_OUTDUPL_POINTER_SHAPE_TYPE_MASKED_COLOR.0 => masked(pixel),
                    _ => return None,
                }
            };
            pixels.extend_from_slice(&pixel);
        }
    }
    let (hot_x, hot_y) = (about.HotSpot.x.max(0) as u32, about.HotSpot.y.max(0) as u32);
    Some(Shape { width: width as u32, height: height as u32, hot_x, hot_y, pixels })
}

fn masked([blue, green, red, mask]: [u8; 4]) -> [u8; 4] {
    match (mask, blue | green | red) {
        (0, _) => [blue, green, red, 255],
        (_, 0) => CLEAR,
        _ => BLACK,
    }
}
