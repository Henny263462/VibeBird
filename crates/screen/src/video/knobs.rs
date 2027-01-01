use super::encoder::Plan;
use crate::words::Mode;
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Variant::VARIANT;
use windows::core::GUID;

const ENDLESS: u32 = 1 << 24;

pub fn set(knobs: &ICodecAPI, what: &GUID, value: VARIANT) {
    let _ = unsafe { knobs.SetValue(what, &value) };
}

pub fn tune(knobs: &ICodecAPI, plan: &Plan, hardware: bool) {
    let rate = if hardware { eAVEncCommonRateControlMode_CBR } else { eAVEncCommonRateControlMode_Quality };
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
