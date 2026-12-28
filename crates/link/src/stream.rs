use crate::library::Calls;
use std::io::{self, Read, Write};
use std::sync::Arc;

struct Handle {
    calls: Arc<Calls>,
    id: u64,
}

impl Drop for Handle {
    fn drop(&mut self) {
        unsafe { (self.calls.close)(self.id) }
    }
}

#[derive(Clone)]
pub struct Stream(Arc<Handle>);

impl Stream {
    pub(crate) fn new(calls: Arc<Calls>, id: u64) -> Self {
        Self(Arc::new(Handle { calls, id }))
    }

    pub(crate) fn id(&self) -> u64 {
        self.0.id
    }

    pub fn close(&self) {
        unsafe { (self.0.calls.close)(self.0.id) }
    }

    pub fn receive(&self, data: &mut [u8]) -> io::Result<usize> {
        let size = data.len().min(u32::MAX as usize) as u32;
        let count = unsafe { (self.0.calls.read)(self.0.id, data.as_mut_ptr(), size) };
        usize::try_from(count).map_err(|_| io::ErrorKind::ConnectionAborted.into())
    }

    pub fn send(&self, data: &[u8]) -> io::Result<usize> {
        let size = data.len().min(u32::MAX as usize) as u32;
        let count = unsafe { (self.0.calls.write)(self.0.id, data.as_ptr(), size) };
        usize::try_from(count).map_err(|_| io::ErrorKind::BrokenPipe.into())
    }
}

impl Read for Stream {
    fn read(&mut self, data: &mut [u8]) -> io::Result<usize> {
        self.receive(data)
    }
}

impl Write for Stream {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        self.send(data)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
