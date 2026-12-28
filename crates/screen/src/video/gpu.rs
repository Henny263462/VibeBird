use anyhow::{Context, Result};
use windows::Win32::Foundation::{HMODULE, LUID};
use windows::Win32::Graphics::Direct3D::{D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_UNKNOWN, D3D_FEATURE_LEVEL_11_0};
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT, DXGI_SAMPLE_DESC};
use windows::Win32::Graphics::Dxgi::{IDXGIAdapter, IDXGIDevice1};
use windows::Win32::Media::MediaFoundation::{IMFDXGIDeviceManager, MFCreateDXGIDeviceManager};
use windows::core::Interface;

#[derive(Clone)]
pub struct Gpu {
    pub device: ID3D11Device,
    pub context: ID3D11DeviceContext,
    pub manager: IMFDXGIDeviceManager,
    pub luid: LUID,
}

impl Gpu {
    pub fn on(adapter: Option<&IDXGIAdapter>) -> Result<Self> {
        let kind = if adapter.is_some() { D3D_DRIVER_TYPE_UNKNOWN } else { D3D_DRIVER_TYPE_HARDWARE };
        #[cfg(not(feature = "trial"))]
        let flags = D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT;
        #[cfg(feature = "trial")]
        let flags = D3D11_CREATE_DEVICE_BGRA_SUPPORT;
        let (mut device, mut context, mut token) = (None, None, 0);
        unsafe {
            D3D11CreateDevice(
                adapter,
                kind,
                HMODULE::default(),
                flags,
                Some(&[D3D_FEATURE_LEVEL_11_0]),
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                Some(&mut context),
            )
            .context("Die Grafikkarte lässt sich nicht öffnen.")?;
            let (device, context) = (device.context("Keine Grafikkarte")?, context.context("Keine Grafikkarte")?);
            let _ = device.cast::<ID3D11Multithread>()?.SetMultithreadProtected(true);
            let mut manager = None;
            MFCreateDXGIDeviceManager(&mut token, &mut manager)?;
            let manager = manager.context("Kein Geräteverwalter")?;
            manager.ResetDevice(&device, token)?;
            let dxgi: IDXGIDevice1 = device.cast()?;
            dxgi.SetMaximumFrameLatency(1)?;
            let _ = dxgi.SetGPUThreadPriority(5);
            let luid = dxgi.GetAdapter()?.GetDesc()?.AdapterLuid;
            Ok(Self { device, context, manager, luid })
        }
    }

    pub fn texture(&self, (width, height): (u32, u32), format: DXGI_FORMAT, usage: D3D11_USAGE, bind: u32) -> Result<ID3D11Texture2D> {
        let about = D3D11_TEXTURE2D_DESC {
            Width: width,
            Height: height,
            MipLevels: 1,
            ArraySize: 1,
            Format: format,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Usage: usage,
            BindFlags: bind,
            CPUAccessFlags: if usage == D3D11_USAGE_STAGING { D3D11_CPU_ACCESS_READ.0 as u32 } else { 0 },
            MiscFlags: 0,
        };
        let mut texture = None;
        unsafe { self.device.CreateTexture2D(&about, None, Some(&mut texture))? };
        texture.context("Kein Bildspeicher")
    }
}

pub fn size(texture: &ID3D11Texture2D) -> (u32, u32) {
    let mut about = D3D11_TEXTURE2D_DESC::default();
    unsafe { texture.GetDesc(&mut about) };
    (about.Width, about.Height)
}
