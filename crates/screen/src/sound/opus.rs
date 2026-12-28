use super::{FRAME, RATE};
use anyhow::{Result, ensure};
use unsafe_libopus::{
    OPUS_APPLICATION_RESTRICTED_LOWDELAY, OPUS_SET_BITRATE_REQUEST, OpusDecoder, OpusEncoder, opus_decode, opus_decoder_create, opus_decoder_destroy,
    opus_encode, opus_encoder_create, opus_encoder_ctl, opus_encoder_destroy,
};

const BITS: i32 = 160_000;

pub struct Packer(*mut OpusEncoder);

unsafe impl Send for Packer {}

impl Packer {
    pub fn new() -> Result<Self> {
        let mut error = 0;
        let made = unsafe { opus_encoder_create(RATE as i32, 2, OPUS_APPLICATION_RESTRICTED_LOWDELAY, &mut error) };
        ensure!(error == 0 && !made.is_null(), "Der Ton lässt sich nicht packen.");
        unsafe { opus_encoder_ctl!(made, OPUS_SET_BITRATE_REQUEST, BITS) };
        Ok(Self(made))
    }

    pub fn pack(&mut self, samples: &[i16]) -> Vec<u8> {
        assert_eq!(samples.len(), FRAME * 2);
        let mut out = vec![0u8; 600];
        let length = unsafe { opus_encode(self.0, samples.as_ptr(), FRAME as i32, out.as_mut_ptr(), out.len() as i32) };
        out.truncate(length.max(0) as usize);
        out
    }
}

impl Drop for Packer {
    fn drop(&mut self) {
        unsafe { opus_encoder_destroy(self.0) };
    }
}

pub struct Unpacker(*mut OpusDecoder);

unsafe impl Send for Unpacker {}

impl Unpacker {
    pub fn new() -> Result<Self> {
        let mut error = 0;
        let made = unsafe { opus_decoder_create(RATE as i32, 2, &mut error) };
        ensure!(error == 0 && !made.is_null(), "Der Ton lässt sich nicht entpacken.");
        Ok(Self(made))
    }

    pub fn unpack(&mut self, packet: Option<&[u8]>) -> Vec<i16> {
        let mut out = vec![0i16; FRAME * 2];
        let (start, length) = packet.map_or((std::ptr::null(), 0), |packet| (packet.as_ptr(), packet.len() as i32));
        let count = unsafe { opus_decode(&mut *self.0, start, length, out.as_mut_ptr(), FRAME as i32, 0) };
        out.truncate(count.max(0) as usize * 2);
        out
    }
}

impl Drop for Unpacker {
    fn drop(&mut self) {
        unsafe { opus_decoder_destroy(self.0) };
    }
}
