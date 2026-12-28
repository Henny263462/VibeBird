use russh_sftp::protocol::{
    Attrs, Data, File as Listed, FileAttributes, Handle, Name, OpenFlags, SftpHandle, SftpString, Status, StatusCode, Version,
};
use russh_sftp::server::Handler;
use std::collections::HashMap;
use std::fs::{self, File, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};
use tokio::task::block_in_place;

type Answer<T> = Result<T, StatusCode>;

enum Item {
    File(File),
    Folder(Vec<Listed>),
}

#[derive(Default)]
pub struct Shelf {
    items: HashMap<Vec<u8>, Item>,
    count: u64,
}

impl Shelf {
    fn keep(&mut self, id: u32, item: Item) -> Handle {
        self.count += 1;
        let name = self.count.to_string().into_bytes();
        self.items.insert(name.clone(), item);
        Handle { id, handle: SftpHandle::from(name) }
    }

    fn file(&self, handle: &SftpHandle) -> Answer<&File> {
        match self.items.get(handle.as_bytes()) {
            Some(Item::File(file)) => Ok(file),
            _ => Err(StatusCode::Failure),
        }
    }
}

impl Handler for Shelf {
    type Error = StatusCode;

    fn unimplemented(&self) -> StatusCode {
        StatusCode::OpUnsupported
    }

    async fn init(&mut self, _: u32, _: HashMap<String, String>) -> Answer<Version> {
        Ok(Version::new())
    }

    async fn open(&mut self, id: u32, filename: SftpString, flags: OpenFlags, _: FileAttributes) -> Answer<Handle> {
        let path = local(&filename);
        let mut options = OpenOptions::new();
        options
            .read(flags.contains(OpenFlags::READ))
            .write(flags.contains(OpenFlags::WRITE))
            .append(flags.contains(OpenFlags::APPEND))
            .truncate(flags.contains(OpenFlags::TRUNCATE))
            .create(flags.contains(OpenFlags::CREATE) && !flags.contains(OpenFlags::EXCLUDE))
            .create_new(flags.contains(OpenFlags::EXCLUDE));
        let file = work(|| options.open(path))?;
        Ok(self.keep(id, Item::File(file)))
    }

    async fn close(&mut self, id: u32, handle: SftpHandle) -> Answer<Status> {
        self.items.remove(handle.as_bytes());
        Ok(fine(id))
    }

    async fn read(&mut self, id: u32, handle: SftpHandle, offset: u64, len: u32) -> Answer<Data> {
        let file = self.file(&handle)?;
        let mut data = vec![0; len.min(1024 * 1024) as usize];
        let count = work(|| read_at(file, &mut data, offset))?;
        if count == 0 {
            return Err(StatusCode::Eof);
        }
        data.truncate(count);
        Ok(Data { id, data })
    }

    async fn write(&mut self, id: u32, handle: SftpHandle, offset: u64, data: Vec<u8>) -> Answer<Status> {
        let file = self.file(&handle)?;
        work(|| {
            let mut done = 0;
            while done < data.len() {
                done += write_at(file, &data[done..], offset + done as u64)?;
            }
            Ok(())
        })?;
        Ok(fine(id))
    }

    async fn stat(&mut self, id: u32, path: SftpString) -> Answer<Attrs> {
        if is_root(&path) {
            return Ok(Attrs { id, attrs: folder() });
        }
        let about = work(|| fs::metadata(local(&path)))?;
        Ok(Attrs { id, attrs: (&about).into() })
    }

    async fn lstat(&mut self, id: u32, path: SftpString) -> Answer<Attrs> {
        self.stat(id, path).await
    }

    async fn fstat(&mut self, id: u32, handle: SftpHandle) -> Answer<Attrs> {
        let file = self.file(&handle)?;
        let about = work(|| file.metadata())?;
        Ok(Attrs { id, attrs: (&about).into() })
    }

    async fn setstat(&mut self, id: u32, _: SftpString, _: FileAttributes) -> Answer<Status> {
        Ok(fine(id))
    }

    async fn fsetstat(&mut self, id: u32, _: SftpHandle, _: FileAttributes) -> Answer<Status> {
        Ok(fine(id))
    }

    async fn opendir(&mut self, id: u32, path: SftpString) -> Answer<Handle> {
        let found = if is_root(&path) { drives() } else { work(|| list(&local(&path)))? };
        Ok(self.keep(id, Item::Folder(found)))
    }

    async fn readdir(&mut self, id: u32, handle: SftpHandle) -> Answer<Name> {
        match self.items.get_mut(handle.as_bytes()) {
            Some(Item::Folder(found)) if !found.is_empty() => {
                let rest = found.len().saturating_sub(200);
                Ok(Name { id, files: found.split_off(rest) })
            }
            Some(Item::Folder(_)) => Err(StatusCode::Eof),
            _ => Err(StatusCode::Failure),
        }
    }

    async fn remove(&mut self, id: u32, path: SftpString) -> Answer<Status> {
        work(|| fs::remove_file(local(&path)))?;
        Ok(fine(id))
    }

    async fn mkdir(&mut self, id: u32, path: SftpString, _: FileAttributes) -> Answer<Status> {
        work(|| fs::create_dir(local(&path)))?;
        Ok(fine(id))
    }

    async fn rmdir(&mut self, id: u32, path: SftpString) -> Answer<Status> {
        work(|| fs::remove_dir(local(&path)))?;
        Ok(fine(id))
    }

    async fn rename(&mut self, id: u32, from: SftpString, to: SftpString) -> Answer<Status> {
        let (from, to) = (local(&from), local(&to));
        let same = from.to_string_lossy().to_lowercase() == to.to_string_lossy().to_lowercase();
        if !same && to.exists() {
            return Err(StatusCode::Failure);
        }
        work(|| fs::rename(from, to))?;
        Ok(fine(id))
    }

    async fn realpath(&mut self, id: u32, path: SftpString) -> Answer<Name> {
        let text = path.to_string_lossy();
        let full = if text == "." || text.is_empty() { shown(&dirs::home_dir().ok_or(StatusCode::NoSuchFile)?) } else { text.into_owned() };
        Ok(Name { id, files: vec![Listed::dummy(full)] })
    }
}

fn work<T>(task: impl FnOnce() -> io::Result<T>) -> Answer<T> {
    block_in_place(task).map_err(|error| match error.kind() {
        io::ErrorKind::NotFound => StatusCode::NoSuchFile,
        io::ErrorKind::PermissionDenied => StatusCode::PermissionDenied,
        _ => StatusCode::Failure,
    })
}

fn fine(id: u32) -> Status {
    Status { id, status_code: StatusCode::Ok, error_message: "Ok".into(), language_tag: "en-US".into() }
}

fn is_root(path: &SftpString) -> bool {
    cfg!(windows) && path.iter().all(|letter| *letter == b'/')
}

fn local(path: &SftpString) -> PathBuf {
    let text = path.to_string_lossy();
    if !cfg!(windows) {
        return text.into_owned().into();
    }
    let mut plain = text.trim_start_matches('/').replace('/', "\\");
    if plain.ends_with(':') {
        plain.push('\\');
    }
    plain.into()
}

fn shown(path: &Path) -> String {
    let text = path.to_string_lossy();
    if cfg!(windows) { format!("/{}", text.replace('\\', "/")) } else { text.into_owned() }
}

fn folder() -> FileAttributes {
    let mut attributes = FileAttributes::empty();
    attributes.permissions = Some(0o755);
    attributes.set_dir(true);
    attributes
}

fn drives() -> Vec<Listed> {
    (b'A'..=b'Z')
        .map(|letter| format!("{}:", letter as char))
        .filter(|drive| Path::new(&format!("{drive}\\")).is_dir())
        .map(|drive| Listed::new(drive, folder()))
        .collect()
}

#[cfg(windows)]
fn is_old_link(item: &fs::DirEntry) -> bool {
    const HIDDEN_SYSTEM_LINK: u32 = 0x2 | 0x4 | 0x400;
    use std::os::windows::fs::MetadataExt;
    item.metadata().is_ok_and(|about| about.file_attributes() & HIDDEN_SYSTEM_LINK == HIDDEN_SYSTEM_LINK)
}

#[cfg(unix)]
fn is_old_link(_: &fs::DirEntry) -> bool {
    false
}

fn list(path: &Path) -> io::Result<Vec<Listed>> {
    let mut found = Vec::new();
    for item in fs::read_dir(path)? {
        let item = item?;
        if is_old_link(&item) {
            continue;
        }
        let Ok(about) = fs::metadata(item.path()) else { continue };
        found.push(Listed::new(item.file_name().to_string_lossy().into_owned(), (&about).into()));
    }
    Ok(found)
}

#[cfg(windows)]
fn read_at(file: &File, data: &mut [u8], offset: u64) -> io::Result<usize> {
    std::os::windows::fs::FileExt::seek_read(file, data, offset)
}

#[cfg(windows)]
fn write_at(file: &File, data: &[u8], offset: u64) -> io::Result<usize> {
    std::os::windows::fs::FileExt::seek_write(file, data, offset)
}

#[cfg(unix)]
fn read_at(file: &File, data: &mut [u8], offset: u64) -> io::Result<usize> {
    std::os::unix::fs::FileExt::read_at(file, data, offset)
}

#[cfg(unix)]
fn write_at(file: &File, data: &[u8], offset: u64) -> io::Result<usize> {
    std::os::unix::fs::FileExt::write_at(file, data, offset)
}
