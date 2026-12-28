use std::io::Write;
use std::thread;
use tokio::io::{AsyncReadExt, AsyncWriteExt, DuplexStream, duplex, split};
use tokio::runtime::Handle;
use vibebird_link::Stream;

const BUFFER: usize = 256 * 1024;
const CHUNK: usize = 64 * 1024;

pub fn pipe(stream: Stream) -> DuplexStream {
    let (near, far) = duplex(BUFFER);
    let (mut outgoing, mut incoming) = split(far);
    let runtime = Handle::current();
    let mut writer = stream.clone();
    let writing = runtime.clone();
    thread::spawn(move || {
        let mut data = vec![0u8; CHUNK];
        while let Ok(count) = stream.receive(&mut data) {
            if count == 0 || runtime.block_on(incoming.write_all(&data[..count])).is_err() {
                break;
            }
        }
        let _ = runtime.block_on(incoming.shutdown());
    });
    thread::spawn(move || {
        let mut data = vec![0u8; CHUNK];
        while let Ok(count) = writing.block_on(outgoing.read(&mut data)) {
            if count == 0 || writer.write_all(&data[..count]).is_err() {
                break;
            }
        }
        writer.close();
    });
    near
}
