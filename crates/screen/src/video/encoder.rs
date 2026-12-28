use super::codec::{bytes, picture_type};
use super::convert::{Mill, Way, whole};
use super::gpu::{Gpu, size};
use super::pick::Choice;
use crate::words::{Codec, Mode};
use anyhow::{Context, Result, bail};
use std::mem::ManuallyDrop;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_NV12, DXGI_MODE_ROTATION};
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Variant::VARIANT;
use windows::core::{GUID, Interface};

const RING: usize = 4;
const PATIENCE: Duration = Duration::from_millis(700);
const ENDLESS: u32 = 1 << 24;

pub struct Encoded {
    pub data: Vec<u8>,
    pub key: bool,
}

pub struct Encoder {
    pub codec: Codec,
    pub name: String,
    pub size: (u32, u32),
    gpu: Gpu,
    transform: IMFTransform,
    knobs: Option<ICodecAPI>,
    events: Option<IMFMediaEventGenerator>,
    mill: Mill,
    ring: Vec<ID3D11Texture2D>,
    staging: Option<ID3D11Texture2D>,
    turn: usize,
    count: i64,
    frames: u32,
    kilobits: u32,
    header: Vec<u8>,
    begun: bool,
    hungry: u32,
}

pub struct Plan {
    pub size: (u32, u32),
    pub frames: u32,
    pub kilobits: u32,
    pub mode: Mode,
    pub turned: DXGI_MODE_ROTATION,
}

impl Encoder {
    pub fn open(choice: &Choice, gpu: &Gpu, source: (u32, u32), plan: &Plan) -> Result<Self> {
        let transform = choice.open()?;
        let rules = unsafe { transform.GetAttributes() }.ok();
        let is_async = rules.as_ref().is_some_and(|rules| unsafe { rules.GetUINT32(&MF_TRANSFORM_ASYNC) }.is_ok_and(|value| value != 0));
        let knobs = transform.cast::<ICodecAPI>().ok();
        unsafe {
            if let Some(rules) = &rules {
                if is_async {
                    rules.SetUINT32(&MF_TRANSFORM_ASYNC_UNLOCK, 1)?;
                }
                let _ = rules.SetUINT32(&MF_LOW_LATENCY, 1);
            }
            if choice.hardware {
                transform.ProcessMessage(MFT_MESSAGE_SET_D3D_MANAGER, gpu.manager.as_raw() as usize)?;
            }
            if let Some(knobs) = &knobs {
                tune(knobs, plan, choice.hardware);
            }
            let coded = picture_type(&choice.codec.format(), plan.size, plan.frames)?;
            coded.SetUINT32(&MF_MT_AVG_BITRATE, plan.kilobits * 1000)?;
            let profile = if choice.codec == Codec::H264 { eAVEncH264VProfile_High.0 } else { eAVEncH265VProfile_Main_420_8.0 };
            coded.SetUINT32(&MF_MT_MPEG2_PROFILE, profile as u32)?;
            transform.SetOutputType(0, &coded, 0).context("Der Encoder nimmt das Format nicht an.")?;
            transform.SetInputType(0, &picture_type(&MFVideoFormat_NV12, plan.size, plan.frames)?, 0)?;
        }
        let bind = (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_VIDEO_ENCODER.0) as u32;
        let bind = if choice.hardware { bind } else { D3D11_BIND_RENDER_TARGET.0 as u32 };
        let ring = (0..RING).map(|_| gpu.texture(plan.size, DXGI_FORMAT_NV12, D3D11_USAGE_DEFAULT, bind)).collect::<Result<_>>()?;
        let staging = if choice.hardware { None } else { Some(gpu.texture(plan.size, DXGI_FORMAT_NV12, D3D11_USAGE_STAGING, 0)?) };
        Ok(Self {
            codec: choice.codec,
            name: choice.name.clone(),
            size: plan.size,
            gpu: gpu.clone(),
            events: if is_async { Some(transform.cast()?) } else { None },
            transform,
            knobs,
            mill: Mill::new(gpu, source, plan.size, Way::ToVideo, plan.turned)?,
            ring,
            staging,
            turn: 0,
            count: 0,
            frames: plan.frames,
            kilobits: plan.kilobits,
            header: Vec::new(),
            begun: false,
            hungry: 0,
        })
    }

    pub fn steer(&mut self, kilobits: u32) {
        let change = kilobits.abs_diff(self.kilobits) as f32 / self.kilobits as f32;
        if change < 0.1 {
            return;
        }
        self.kilobits = kilobits;
        if let Some(knobs) = &self.knobs {
            set(knobs, &CODECAPI_AVEncCommonMeanBitRate, VARIANT::from(kilobits * 1000));
            set(knobs, &CODECAPI_AVEncCommonBufferSize, VARIANT::from(self.buffer()));
        }
    }

    fn buffer(&self) -> u32 {
        self.kilobits * 1000 / self.frames * 4
    }

    pub fn encode(&mut self, picture: &ID3D11Texture2D, key: bool) -> Result<Encoded> {
        let target = self.ring[self.turn].clone();
        self.turn = (self.turn + 1) % RING;
        let part: RECT = whole(size(picture));
        self.mill.run((picture, 0), &target, part, whole(self.size))?;
        if (key || !self.begun)
            && let Some(knobs) = &self.knobs
        {
            set(knobs, &CODECAPI_AVEncVideoForceKeyFrame, VARIANT::from(1u32));
        }
        let sample = self.sample(&target)?;
        let limit = Instant::now() + PATIENCE;
        unsafe {
            if !self.begun {
                self.transform.ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0)?;
                self.transform.ProcessMessage(MFT_MESSAGE_NOTIFY_START_OF_STREAM, 0)?;
                self.begun = true;
            }
            while self.events.is_some() && self.hungry == 0 {
                self.wait(limit)?;
            }
            self.hungry = self.hungry.saturating_sub(1);
            self.transform.ProcessInput(0, &sample, 0)?;
        }
        loop {
            if self.events.is_some() {
                while !self.wait(limit)? {}
            }
            if let Some(coded) = self.collect()? {
                return Ok(coded);
            }
            if self.events.is_none() {
                bail!("Der Encoder hält Bilder zurück.");
            }
        }
    }

    fn wait(&mut self, limit: Instant) -> Result<bool> {
        let Some(events) = &self.events else { return Ok(true) };
        loop {
            match unsafe { events.GetEvent(MF_EVENT_FLAG_NO_WAIT) } {
                Ok(event) => {
                    let kind = unsafe { event.GetType()? } as i32;
                    if kind == METransformNeedInput.0 {
                        self.hungry += 1;
                        return Ok(false);
                    }
                    if kind == METransformHaveOutput.0 {
                        return Ok(true);
                    }
                }
                Err(error) if error.code() == MF_E_NO_EVENTS_AVAILABLE => {
                    if Instant::now() > limit {
                        bail!("Der Encoder antwortet nicht.");
                    }
                    std::thread::sleep(Duration::from_micros(200));
                }
                Err(error) => return Err(error.into()),
            }
        }
    }

    fn sample(&mut self, target: &ID3D11Texture2D) -> Result<IMFSample> {
        let length = 10_000_000 / i64::from(self.frames);
        self.count += 1;
        unsafe {
            let buffer = match &self.staging {
                None => MFCreateDXGISurfaceBuffer(&ID3D11Texture2D::IID, target, 0, false)?,
                Some(staging) => {
                    self.gpu.context.CopyResource(staging, target);
                    load(&self.gpu, staging, self.size)?
                }
            };
            if let Ok(flat) = buffer.cast::<IMF2DBuffer>()
                && self.staging.is_none()
            {
                buffer.SetCurrentLength(flat.GetContiguousLength()?)?;
            }
            let sample = MFCreateSample()?;
            sample.AddBuffer(&buffer)?;
            sample.SetSampleTime(self.count * length)?;
            sample.SetSampleDuration(length)?;
            Ok(sample)
        }
    }

    fn collect(&mut self) -> Result<Option<Encoded>> {
        unsafe {
            let about = self.transform.GetOutputStreamInfo(0)?;
            let own = about.dwFlags & (MFT_OUTPUT_STREAM_PROVIDES_SAMPLES.0 | MFT_OUTPUT_STREAM_CAN_PROVIDE_SAMPLES.0) as u32 != 0;
            let given = if own {
                None
            } else {
                let sample = MFCreateSample()?;
                sample.AddBuffer(&MFCreateMemoryBuffer(about.cbSize.max(self.size.0 * self.size.1 * 2))?)?;
                Some(sample)
            };
            let mut out = [MFT_OUTPUT_DATA_BUFFER { pSample: ManuallyDrop::new(given), ..Default::default() }];
            let mut status = 0;
            let done = self.transform.ProcessOutput(0, &mut out, &mut status);
            let sample = ManuallyDrop::take(&mut out[0].pSample);
            drop(ManuallyDrop::take(&mut out[0].pEvents));
            match done {
                Ok(()) => {}
                Err(error) if error.code() == MF_E_TRANSFORM_NEED_MORE_INPUT => return Ok(None),
                Err(error) if error.code() == MF_E_TRANSFORM_STREAM_CHANGE => {
                    let kind = self.transform.GetOutputAvailableType(0, 0)?;
                    self.transform.SetOutputType(0, &kind, 0)?;
                    return Ok(None);
                }
                Err(error) => return Err(error.into()),
            }
            let sample = sample.context("Kein Bild vom Encoder")?;
            let key = sample.GetUINT32(&MFSampleExtension_CleanPoint).is_ok_and(|value| value != 0);
            let mut data = bytes(&sample)?;
            if key && !self.codec.has_header(&data) {
                self.learn();
                data.splice(0..0, self.header.iter().copied());
            }
            Ok(Some(Encoded { data, key }))
        }
    }

    fn learn(&mut self) {
        unsafe {
            let Ok(kind) = self.transform.GetOutputCurrentType(0) else { return };
            let Ok(length) = kind.GetBlobSize(&MF_MT_MPEG_SEQUENCE_HEADER) else { return };
            self.header = vec![0; length as usize];
            let _ = kind.GetBlob(&MF_MT_MPEG_SEQUENCE_HEADER, &mut self.header, None);
        }
    }
}

fn set(knobs: &ICodecAPI, what: &GUID, value: VARIANT) {
    let _ = unsafe { knobs.SetValue(what, &value) };
}

fn tune(knobs: &ICodecAPI, plan: &Plan, hardware: bool) {
    let rate = if hardware { eAVEncCommonRateControlMode_CBR } else { eAVEncCommonRateControlMode_LowDelayVBR };
    let bits = plan.kilobits * 1000;
    set(knobs, &CODECAPI_AVLowLatencyMode, VARIANT::from(true));
    set(knobs, &CODECAPI_AVEncCommonRateControlMode, VARIANT::from(rate.0 as u32));
    set(knobs, &CODECAPI_AVEncCommonMeanBitRate, VARIANT::from(bits));
    set(knobs, &CODECAPI_AVEncCommonMaxBitRate, VARIANT::from(bits));
    set(knobs, &CODECAPI_AVEncCommonBufferSize, VARIANT::from(bits / plan.frames * 4));
    set(knobs, &CODECAPI_AVEncMPVGOPSize, VARIANT::from(ENDLESS));
    set(knobs, &CODECAPI_AVEncMPVDefaultBPictureCount, VARIANT::from(0u32));
    let quality = match (hardware, plan.mode) {
        (false, _) => 20u32,
        (true, Mode::Work) => 70,
        (true, Mode::Game) => 33,
    };
    set(knobs, &CODECAPI_AVEncCommonQualityVsSpeed, VARIANT::from(quality));
}

fn load(gpu: &Gpu, staging: &ID3D11Texture2D, (width, height): (u32, u32)) -> Result<IMFMediaBuffer> {
    let (width, height) = (width as usize, height as usize);
    let length = width * height * 3 / 2;
    unsafe {
        let mut map = D3D11_MAPPED_SUBRESOURCE::default();
        gpu.context.Map(staging, 0, D3D11_MAP_READ, 0, Some(&mut map))?;
        let buffer = MFCreateMemoryBuffer(length as u32)?;
        let mut start = std::ptr::null_mut();
        buffer.Lock(&mut start, None, None)?;
        for row in 0..height * 3 / 2 {
            std::ptr::copy_nonoverlapping(map.pData.cast::<u8>().add(row * map.RowPitch as usize), start.add(row * width), width);
        }
        buffer.Unlock()?;
        buffer.SetCurrentLength(length as u32)?;
        gpu.context.Unmap(staging, 0);
        Ok(buffer)
    }
}
