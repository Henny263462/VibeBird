use super::gpu::Gpu;
use anyhow::{Context, Result};
use std::mem::ManuallyDrop;
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::core::Interface;

#[derive(Clone, Copy, PartialEq)]
pub enum Way {
    ToVideo,
    ToScreen,
}

pub struct Mill {
    device: ID3D11VideoDevice,
    context: ID3D11VideoContext1,
    maker: ID3D11VideoProcessorEnumerator,
    processor: ID3D11VideoProcessor,
}

impl Mill {
    pub fn new(gpu: &Gpu, from: (u32, u32), to: (u32, u32), way: Way, turn: DXGI_MODE_ROTATION) -> Result<Self> {
        let rate = DXGI_RATIONAL { Numerator: 60, Denominator: 1 };
        let about = D3D11_VIDEO_PROCESSOR_CONTENT_DESC {
            InputFrameFormat: D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE,
            InputFrameRate: rate,
            InputWidth: from.0,
            InputHeight: from.1,
            OutputFrameRate: rate,
            OutputWidth: to.0,
            OutputHeight: to.1,
            Usage: D3D11_VIDEO_USAGE_PLAYBACK_NORMAL,
        };
        let device: ID3D11VideoDevice = gpu.device.cast()?;
        let context: ID3D11VideoContext1 = gpu.context.cast()?;
        unsafe {
            let maker = device.CreateVideoProcessorEnumerator(&about)?;
            let processor = device.CreateVideoProcessor(&maker, 0)?;
            let (rgb, yuv) = (DXGI_COLOR_SPACE_RGB_FULL_G22_NONE_P709, DXGI_COLOR_SPACE_YCBCR_STUDIO_G22_LEFT_P709);
            let (source, target) = if way == Way::ToVideo { (rgb, yuv) } else { (yuv, rgb) };
            context.VideoProcessorSetStreamColorSpace1(&processor, 0, source);
            context.VideoProcessorSetOutputColorSpace1(&processor, target);
            context.VideoProcessorSetStreamAutoProcessingMode(&processor, 0, false);
            context.VideoProcessorSetStreamFrameFormat(&processor, 0, D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE);
            let turned = match turn {
                DXGI_MODE_ROTATION_ROTATE90 => Some(D3D11_VIDEO_PROCESSOR_ROTATION_90),
                DXGI_MODE_ROTATION_ROTATE180 => Some(D3D11_VIDEO_PROCESSOR_ROTATION_180),
                DXGI_MODE_ROTATION_ROTATE270 => Some(D3D11_VIDEO_PROCESSOR_ROTATION_270),
                _ => None,
            };
            if let Some(turned) = turned {
                context.VideoProcessorSetStreamRotation(&processor, 0, true, turned);
            }
            Ok(Self { device, context, maker, processor })
        }
    }

    pub fn run(&self, from: (&ID3D11Texture2D, u32), to: &ID3D11Texture2D, part: RECT, place: RECT) -> Result<()> {
        let source = D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC {
            FourCC: 0,
            ViewDimension: D3D11_VPIV_DIMENSION_TEXTURE2D,
            Anonymous: D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC_0 { Texture2D: D3D11_TEX2D_VPIV { MipSlice: 0, ArraySlice: from.1 } },
        };
        let target = D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC {
            ViewDimension: D3D11_VPOV_DIMENSION_TEXTURE2D,
            Anonymous: D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC_0 { Texture2D: D3D11_TEX2D_VPOV { MipSlice: 0 } },
        };
        let (mut input, mut output) = (None, None);
        unsafe {
            self.device.CreateVideoProcessorInputView(from.0, &self.maker, &source, Some(&mut input))?;
            self.device.CreateVideoProcessorOutputView(to, &self.maker, &target, Some(&mut output))?;
            let output = output.context("Kein Ziel für das Bild")?;
            self.context.VideoProcessorSetStreamSourceRect(&self.processor, 0, true, Some(&part));
            self.context.VideoProcessorSetStreamDestRect(&self.processor, 0, true, Some(&place));
            let mut stream = D3D11_VIDEO_PROCESSOR_STREAM { Enable: true.into(), pInputSurface: ManuallyDrop::new(input), ..Default::default() };
            let done = self.context.VideoProcessorBlt(&self.processor, &output, 0, std::slice::from_ref(&stream));
            ManuallyDrop::drop(&mut stream.pInputSurface);
            Ok(done?)
        }
    }
}

pub fn whole((width, height): (u32, u32)) -> RECT {
    RECT { left: 0, top: 0, right: width as i32, bottom: height as i32 }
}
