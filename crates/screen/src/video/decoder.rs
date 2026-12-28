use super::codec::picture_type;
use super::gpu::Gpu;
use super::pick;
use crate::words::Codec;
use anyhow::{Context, Result};
use std::mem::ManuallyDrop;
use windows::Win32::Graphics::Direct3D11::ID3D11Texture2D;
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Variant::VARIANT;
use windows::core::Interface;

pub struct Picture {
    pub texture: ID3D11Texture2D,
    pub index: u32,
    pub size: (u32, u32),
    _sample: IMFSample,
}

pub struct Decoder {
    transform: IMFTransform,
    size: (u32, u32),
    count: i64,
}

impl Decoder {
    pub fn open(codec: Codec, gpu: &Gpu, size: (u32, u32)) -> Result<Self> {
        let choice = pick::decoder(codec).with_context(|| format!("Diesem PC fehlt der Decoder für {}.", codec.name()))?;
        let transform = choice.open()?;
        unsafe {
            if let Ok(rules) = transform.GetAttributes() {
                let _ = rules.SetUINT32(&MF_LOW_LATENCY, 1);
            }
            if let Ok(knobs) = transform.cast::<ICodecAPI>() {
                let _ = knobs.SetValue(&CODECAPI_AVLowLatencyMode, &VARIANT::from(true));
            }
            transform
                .ProcessMessage(MFT_MESSAGE_SET_D3D_MANAGER, gpu.manager.as_raw() as usize)
                .context("Die Grafikkarte kann das Video nicht entpacken.")?;
            transform.SetInputType(0, &picture_type(&codec.format(), size, 60)?, 0)?;
            let decoder = Self { transform, size, count: 0 };
            decoder.shape()?;
            decoder.transform.ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0)?;
            decoder.transform.ProcessMessage(MFT_MESSAGE_NOTIFY_START_OF_STREAM, 0)?;
            Ok(decoder)
        }
    }

    fn shape(&self) -> Result<()> {
        for index in 0.. {
            let kind = unsafe { self.transform.GetOutputAvailableType(0, index) }.context("Der Decoder kennt kein passendes Bildformat.")?;
            if unsafe { kind.GetGUID(&MF_MT_SUBTYPE)? } == MFVideoFormat_NV12 {
                unsafe { self.transform.SetOutputType(0, &kind, 0)? };
                return Ok(());
            }
        }
        Ok(())
    }

    pub fn decode(&mut self, data: &[u8]) -> Result<Option<Picture>> {
        self.count += 1;
        unsafe {
            let buffer = MFCreateMemoryBuffer(data.len() as u32)?;
            let mut start = std::ptr::null_mut();
            buffer.Lock(&mut start, None, None)?;
            std::ptr::copy_nonoverlapping(data.as_ptr(), start, data.len());
            buffer.Unlock()?;
            buffer.SetCurrentLength(data.len() as u32)?;
            let sample = MFCreateSample()?;
            sample.AddBuffer(&buffer)?;
            sample.SetSampleTime(self.count * 100_000)?;
            sample.SetSampleDuration(100_000)?;
            self.transform.ProcessInput(0, &sample, 0)?;
        }
        let mut last = None;
        while let Some(picture) = self.collect()? {
            last = Some(picture);
        }
        Ok(last)
    }

    fn collect(&mut self) -> Result<Option<Picture>> {
        loop {
            let mut out = [MFT_OUTPUT_DATA_BUFFER::default()];
            let mut status = 0;
            let (done, sample) = unsafe {
                let done = self.transform.ProcessOutput(0, &mut out, &mut status);
                drop(ManuallyDrop::take(&mut out[0].pEvents));
                (done, ManuallyDrop::take(&mut out[0].pSample))
            };
            match done {
                Ok(()) => {
                    let Some(sample) = sample else { return Ok(None) };
                    return self.picture(sample).map(Some);
                }
                Err(error) if error.code() == MF_E_TRANSFORM_NEED_MORE_INPUT => return Ok(None),
                Err(error) if error.code() == MF_E_TRANSFORM_STREAM_CHANGE => self.shape()?,
                Err(error) => return Err(error.into()),
            }
        }
    }

    fn picture(&self, sample: IMFSample) -> Result<Picture> {
        unsafe {
            let buffer: IMFDXGIBuffer = sample.GetBufferByIndex(0)?.cast().context("Das Video liegt nicht auf der Grafikkarte.")?;
            let mut texture: Option<ID3D11Texture2D> = None;
            buffer.GetResource(&ID3D11Texture2D::IID, (&raw mut texture).cast())?;
            let index = buffer.GetSubresourceIndex()?;
            Ok(Picture { texture: texture.context("Kein Bild vom Decoder")?, index, size: self.size, _sample: sample })
        }
    }
}
