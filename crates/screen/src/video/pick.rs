use crate::words::Codec;
use windows::Win32::Foundation::LUID;
use windows::Win32::Graphics::Direct3D11::{D3D11_DECODER_PROFILE_HEVC_VLD_MAIN, ID3D11VideoDevice};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_NV12;
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::core::{GUID, Interface, PWSTR};

use super::gpu::Gpu;

pub struct Choice {
    pub name: String,
    pub codec: Codec,
    pub hardware: bool,
    maker: IMFActivate,
}

impl Choice {
    pub fn open(&self) -> windows::core::Result<IMFTransform> {
        unsafe { self.maker.ActivateObject() }
    }
}

fn find(category: GUID, flags: MFT_ENUM_FLAG, codec: Codec, encodes: bool, luid: Option<LUID>) -> Vec<Choice> {
    let coded = MFT_REGISTER_TYPE_INFO { guidMajorType: MFMediaType_Video, guidSubtype: codec.format() };
    let plain = MFT_REGISTER_TYPE_INFO { guidMajorType: MFMediaType_Video, guidSubtype: MFVideoFormat_NV12 };
    let (input, output) = if encodes { (&plain, Some(&coded as *const _)) } else { (&coded, None) };
    let hardware = flags.0 & MFT_ENUM_FLAG_HARDWARE.0 != 0;
    let (mut list, mut count, mut rules) = (std::ptr::null_mut(), 0, None);
    unsafe {
        if let Some(luid) = luid
            && MFCreateAttributes(&mut rules, 1).is_ok()
            && let Some(rules) = &rules
        {
            let bytes = std::slice::from_raw_parts((&raw const luid).cast::<u8>(), size_of::<LUID>());
            let _ = rules.SetBlob(&MFT_ENUM_ADAPTER_LUID, bytes);
        }
        if MFTEnum2(category, flags, Some(input), output, rules.as_ref(), &mut list, &mut count).is_err() || list.is_null() {
            return Vec::new();
        }
        let makers: Vec<IMFActivate> = std::slice::from_raw_parts_mut(list, count as usize).iter_mut().filter_map(Option::take).collect();
        CoTaskMemFree(Some(list.cast()));
        makers.into_iter().map(|maker| Choice { name: name(&maker), codec, hardware, maker }).collect()
    }
}

fn name(maker: &IMFActivate) -> String {
    let (mut text, mut length) = (PWSTR::null(), 0);
    unsafe {
        if maker.GetAllocatedString(&MFT_FRIENDLY_NAME_Attribute, &mut text, &mut length).is_err() {
            return String::new();
        }
        let name = text.to_string().unwrap_or_default();
        CoTaskMemFree(Some(text.0.cast()));
        name
    }
}

pub fn encoders(codecs: &[Codec], luid: LUID) -> Vec<Choice> {
    let real = MFT_ENUM_FLAG(MFT_ENUM_FLAG_HARDWARE.0 | MFT_ENUM_FLAG_SORTANDFILTER.0);
    let soft = MFT_ENUM_FLAG(MFT_ENUM_FLAG_SYNCMFT.0 | MFT_ENUM_FLAG_SORTANDFILTER.0);
    let mut found = Vec::new();
    for codec in [Codec::Hevc, Codec::H264].into_iter().filter(|codec| codecs.contains(codec)) {
        found.extend(find(MFT_CATEGORY_VIDEO_ENCODER, real, codec, true, Some(luid)));
    }
    found.extend(find(MFT_CATEGORY_VIDEO_ENCODER, soft, Codec::H264, true, None));
    found
}

pub fn decoder(codec: Codec) -> Option<Choice> {
    let flags = MFT_ENUM_FLAG(MFT_ENUM_FLAG_SYNCMFT.0 | MFT_ENUM_FLAG_LOCALMFT.0 | MFT_ENUM_FLAG_SORTANDFILTER.0);
    find(MFT_CATEGORY_VIDEO_DECODER, flags, codec, false, None).into_iter().next()
}

pub fn readable(gpu: &Gpu) -> Vec<Codec> {
    let hevc = gpu.device.cast::<ID3D11VideoDevice>().is_ok_and(|device| unsafe {
        device.CheckVideoDecoderFormat(&D3D11_DECODER_PROFILE_HEVC_VLD_MAIN, DXGI_FORMAT_NV12).is_ok_and(|fits| fits.as_bool())
    });
    let mut codecs = vec![Codec::H264];
    if hevc && decoder(Codec::Hevc).is_some() {
        codecs.push(Codec::Hevc);
    }
    codecs
}
