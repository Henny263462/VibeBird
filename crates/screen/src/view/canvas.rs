use super::Place;
use crate::video::convert::{Mill, Way};
use crate::video::decoder::Picture;
use crate::video::gpu::Gpu;
use anyhow::Result;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Direct3D11::ID3D11Texture2D;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::core::Interface;

const FLAGS: DXGI_SWAP_CHAIN_FLAG = DXGI_SWAP_CHAIN_FLAG_ALLOW_TEARING;

type Size = (u32, u32);

pub struct Canvas {
    pub window: isize,
    chain: IDXGISwapChain1,
    drawn: Option<Place>,
    mill: Option<(Size, Size, Mill)>,
}

pub fn area(place: &Place) -> (RECT, RECT) {
    let (wide, high) = (place.picture.0.max(1) as f32, place.picture.1.max(1) as f32);
    let (room_x, room_y) = (place.width as f32, (place.height + place.hidden) as f32);
    let zoom = (room_x / wide).min(room_y / high);
    let (width, height) = ((wide * zoom).round(), (high * zoom).round());
    let left = ((room_x - width) / 2.).floor();
    let top = ((room_y - height) / 2.).floor() - place.hidden as f32;
    let cut = (-top).max(0.);
    let source = RECT { left: 0, top: (cut / zoom) as i32, right: wide as i32, bottom: high as i32 };
    let target = RECT { left: left as i32, top: (top + cut) as i32, right: (left + width) as i32, bottom: (top + height) as i32 };
    (source, target)
}

impl Canvas {
    pub fn new(gpu: &Gpu, place: &Place) -> Result<Self> {
        let device: IDXGIDevice = gpu.device.cast()?;
        let about = DXGI_SWAP_CHAIN_DESC1 {
            Width: place.width,
            Height: place.height,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
            BufferCount: 3,
            Scaling: DXGI_SCALING_NONE,
            SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
            Flags: FLAGS.0 as u32,
            ..Default::default()
        };
        unsafe {
            let factory: IDXGIFactory2 = device.GetAdapter()?.GetParent()?;
            let window = HWND(place.window as *mut _);
            let chain = factory.CreateSwapChainForHwnd(&gpu.device, window, &about, None, None)?;
            factory.MakeWindowAssociation(window, DXGI_MWA_NO_ALT_ENTER | DXGI_MWA_NO_WINDOW_CHANGES)?;
            Ok(Self { window: place.window, chain, drawn: None, mill: None })
        }
    }

    pub fn fit(&mut self, place: &Place) -> Result<bool> {
        if self.drawn == Some(*place) {
            return Ok(false);
        }
        let same = self.drawn.is_some_and(|old| (old.width, old.height) == (place.width, place.height));
        if self.drawn.is_some() && !same {
            unsafe { self.chain.ResizeBuffers(0, place.width, place.height, DXGI_FORMAT_UNKNOWN, FLAGS)? };
        }
        self.drawn = Some(*place);
        Ok(true)
    }

    pub fn draw(&mut self, gpu: &Gpu, picture: &Picture, place: &Place) -> Result<()> {
        let room = (place.width, place.height);
        if self.mill.as_ref().is_none_or(|(from, to, _)| *from != picture.size || *to != room) {
            self.mill = Some((picture.size, room, Mill::new(gpu, picture.size, room, Way::ToScreen, DXGI_MODE_ROTATION_IDENTITY)?));
        }
        let Some((.., mill)) = &self.mill else { return Ok(()) };
        let (source, target) = area(place);
        unsafe {
            let back: ID3D11Texture2D = self.chain.GetBuffer(0)?;
            mill.run((&picture.texture, picture.index), &back, source, target)?;
            let flags = DXGI_PRESENT_ALLOW_TEARING;
            self.chain.Present(0, flags).ok()?;
        }
        Ok(())
    }
}
