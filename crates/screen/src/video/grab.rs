use super::gpu::{Gpu, size};
use super::pointer;
use crate::words::{Monitor, Shape};
use anyhow::{Context, Result};
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_MODE_ROTATION, DXGI_MODE_ROTATION_ROTATE90, DXGI_MODE_ROTATION_ROTATE270,
};
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITORINFO};
use windows::Win32::UI::WindowsAndMessaging::MONITORINFOF_PRIMARY;
use windows::core::Interface;

pub struct Output {
    pub about: Monitor,
    output: IDXGIOutput1,
    adapter: IDXGIAdapter,
}

pub fn outputs() -> Vec<Output> {
    let Ok(factory) = (unsafe { CreateDXGIFactory1::<IDXGIFactory1>() }) else { return Vec::new() };
    let mut found = Vec::new();
    let adapters = (0..).map_while(|index| unsafe { factory.EnumAdapters(index) }.ok());
    for adapter in adapters {
        for output in (0..).map_while(|index| unsafe { adapter.EnumOutputs(index) }.ok()) {
            if let Ok(output) = output.cast()
                && let Some(about) = describe(&output)
            {
                found.push(Output { about, output, adapter: adapter.clone() });
            }
        }
    }
    found.sort_by_key(|output| (output.about.left, output.about.top));
    for (index, output) in found.iter_mut().enumerate() {
        output.about.name = format!("Bildschirm {}", index + 1);
    }
    found
}

fn describe(output: &IDXGIOutput1) -> Option<Monitor> {
    let about = unsafe { output.GetDesc() }.ok()?;
    if !about.AttachedToDesktop.as_bool() {
        return None;
    }
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    let _ = unsafe { GetMonitorInfoW(about.Monitor, &mut info) };
    let place = about.DesktopCoordinates;
    Some(Monitor {
        name: String::new(),
        left: place.left,
        top: place.top,
        width: (place.right - place.left) as u32,
        height: (place.bottom - place.top) as u32,
        main: info.dwFlags & MONITORINFOF_PRIMARY != 0,
    })
}

#[derive(Default)]
pub struct News {
    pub picture: bool,
    pub shape: Option<Shape>,
    pub shown: Option<bool>,
}

pub struct Grab {
    pub gpu: Gpu,
    pub picture: ID3D11Texture2D,
    pub about: Monitor,
    pub turn: DXGI_MODE_ROTATION,
    copy: IDXGIOutputDuplication,
    held: bool,
    shown: Option<bool>,
}

impl Grab {
    pub fn open(wanted: &Output) -> Result<Self> {
        let gpu = Gpu::on(Some(&wanted.adapter))?;
        let copy = unsafe { wanted.output.DuplicateOutput(&gpu.device) }
            .context("Der Bildschirm ist gesperrt oder zeigt eine Abfrage von Windows. Damit das auch von hier geht, schalte dort in den Einstellungen „Admin-Abfragen und Sperrbildschirm“ ein.")?;
        let turn = unsafe { copy.GetDesc() }.Rotation;
        let (width, height) = (wanted.about.width, wanted.about.height);
        let raw = if turn == DXGI_MODE_ROTATION_ROTATE90 || turn == DXGI_MODE_ROTATION_ROTATE270 { (height, width) } else { (width, height) };
        let bind = (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32;
        let picture = gpu.texture(raw, DXGI_FORMAT_B8G8R8A8_UNORM, D3D11_USAGE_DEFAULT, bind)?;
        Ok(Self { gpu, picture, about: wanted.about.clone(), turn, copy, held: false, shown: None })
    }

    pub fn next(&mut self, patience: u32) -> Result<News> {
        self.free();
        let (mut info, mut resource) = (DXGI_OUTDUPL_FRAME_INFO::default(), None);
        match unsafe { self.copy.AcquireNextFrame(patience, &mut info, &mut resource) } {
            Ok(()) => self.held = true,
            Err(error) if error.code() == DXGI_ERROR_WAIT_TIMEOUT => return Ok(News::default()),
            Err(error) => return Err(error.into()),
        }
        let mut news = News::default();
        if info.LastPresentTime != 0
            && let Some(resource) = resource
        {
            let fresh: ID3D11Texture2D = resource.cast()?;
            anyhow::ensure!(size(&fresh) == size(&self.picture), "Die Auflösung hat sich geändert.");
            unsafe { self.gpu.context.CopyResource(&self.picture, &fresh) };
            news.picture = true;
        }
        if info.LastMouseUpdateTime != 0 {
            let shown = info.PointerPosition.Visible.as_bool();
            if self.shown != Some(shown) {
                self.shown = Some(shown);
                news.shown = Some(shown);
            }
        }
        if info.PointerShapeBufferSize > 0 {
            news.shape = self.shape(info.PointerShapeBufferSize);
        }
        Ok(news)
    }

    fn shape(&self, length: u32) -> Option<Shape> {
        let (mut bytes, mut about, mut needed) = (vec![0u8; length as usize], DXGI_OUTDUPL_POINTER_SHAPE_INFO::default(), 0);
        unsafe { self.copy.GetFramePointerShape(length, bytes.as_mut_ptr().cast(), &mut needed, &mut about) }.ok()?;
        pointer::read(&about, &bytes)
    }

    pub fn free(&mut self) {
        if std::mem::take(&mut self.held) {
            let _ = unsafe { self.copy.ReleaseFrame() };
        }
    }
}
