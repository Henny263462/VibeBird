mod library;
mod stream;

use library::Calls;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::ffi::{CStr, CString, c_char};
use std::path::Path;
use std::sync::Arc;

pub use stream::Stream;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Library(#[from] libloading::Error),
    #[error(transparent)]
    Format(#[from] serde_json::Error),
    #[error(transparent)]
    Text(#[from] std::ffi::NulError),
    #[error("{0}")]
    NetBird(String),
}

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Clone, Deserialize)]
pub struct Login {
    pub link: String,
    pub code: String,
}

#[derive(Default, Serialize)]
pub struct Options {
    pub server: String,
    pub name: String,
    pub token: String,
    pub setup_key: String,
    pub config: String,
    pub state: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Device {
    pub name: String,
    pub address: String,
    pub online: bool,
    pub linked: bool,
    pub relayed: bool,
    pub latency_ms: f64,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Overview {
    pub name: String,
    pub address: String,
    pub devices: Vec<Device>,
}

#[derive(Deserialize)]
struct Accepted {
    id: u64,
    from: String,
}

#[derive(Deserialize)]
struct Reply {
    error: Option<String>,
    #[serde(default)]
    value: serde_json::Value,
}

#[derive(Clone)]
pub struct NetBird(Arc<Calls>);

impl NetBird {
    pub fn load(path: impl AsRef<Path>) -> Result<Self> {
        Ok(Self(Arc::new(Calls::load(path.as_ref())?)))
    }

    pub fn begin_login(&self, server: &str) -> Result<Login> {
        let server = CString::new(server)?;
        self.answer(unsafe { (self.0.login_begin)(server.as_ptr()) })
    }

    pub fn wait_login(&self) -> Result<String> {
        self.answer(unsafe { (self.0.login_wait)() })
    }

    pub fn start(&self, options: &Options) -> Result<()> {
        let options = CString::new(serde_json::to_string(options)?)?;
        self.answer(unsafe { (self.0.start)(options.as_ptr()) })
    }

    pub fn stop(&self) -> Result<()> {
        self.answer(unsafe { (self.0.stop)() })
    }

    pub fn overview(&self) -> Result<Overview> {
        self.answer(unsafe { (self.0.status)() })
    }

    pub fn dial(&self, network: &str, address: &str) -> Result<Stream> {
        let (network, address) = (CString::new(network)?, CString::new(address)?);
        let id = self.answer(unsafe { (self.0.dial)(network.as_ptr(), address.as_ptr()) })?;
        Ok(Stream::new(self.0.clone(), id))
    }

    pub fn listen(&self, network: &str, address: &str) -> Result<Stream> {
        let (network, address) = (CString::new(network)?, CString::new(address)?);
        let id = self.answer(unsafe { (self.0.listen)(network.as_ptr(), address.as_ptr()) })?;
        Ok(Stream::new(self.0.clone(), id))
    }

    pub fn accept(&self, listener: &Stream) -> Result<(Stream, String)> {
        let accepted: Accepted = self.answer(unsafe { (self.0.accept)(listener.id()) })?;
        Ok((Stream::new(self.0.clone(), accepted.id), accepted.from))
    }

    fn answer<T: DeserializeOwned>(&self, text: *mut c_char) -> Result<T> {
        let reply = unsafe { serde_json::from_slice::<Reply>(CStr::from_ptr(text).to_bytes()) };
        unsafe { (self.0.free)(text) };
        let reply = reply?;
        match reply.error {
            Some(error) => Err(Error::NetBird(error)),
            None => Ok(serde_json::from_value(reply.value)?),
        }
    }
}
