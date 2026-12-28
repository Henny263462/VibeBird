use crate::words::Shape;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::WindowsAndMessaging::{CreateIconIndirect, DestroyCursor, HCURSOR, ICONINFO};

pub struct Cursor(pub HCURSOR);

impl Drop for Cursor {
    fn drop(&mut self) {
        let _ = unsafe { DestroyCursor(self.0) };
    }
}

impl Cursor {
    pub fn new(shape: &Shape) -> Option<Self> {
        let (width, height) = (shape.width as i32, shape.height as i32);
        if shape.pixels.len() != shape.width as usize * shape.height as usize * 4 || width == 0 || height == 0 || width > 512 || height > 512 {
            return None;
        }
        let about = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        unsafe {
            let mut bits = std::ptr::null_mut();
            let color = CreateDIBSection(None, &about, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
            std::ptr::copy_nonoverlapping(shape.pixels.as_ptr(), bits.cast(), shape.pixels.len());
            let mask = CreateBitmap(width, height, 1, 1, None);
            let info = ICONINFO { fIcon: false.into(), xHotspot: shape.hot_x, yHotspot: shape.hot_y, hbmMask: mask, hbmColor: color };
            let made = CreateIconIndirect(&info);
            let _ = DeleteObject(color.into());
            let _ = DeleteObject(mask.into());
            made.ok().map(|icon| Self(HCURSOR(icon.0)))
        }
    }
}
