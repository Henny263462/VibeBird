use crate::files::Place;
use crate::{Error, Result};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use tokio::fs::File;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

const CHUNK: usize = 256 * 1024;

#[derive(Default)]
pub struct Progress {
    pub total: AtomicU64,
    pub done: AtomicU64,
    pub cancelled: AtomicBool,
}

struct Job {
    from: String,
    to: String,
    folder: bool,
}

pub async fn copy(from: &Place, source: &str, to: &Place, target: &str, progress: &Progress) -> Result<()> {
    let jobs = plan(from, source, to, target, progress).await?;
    for job in jobs {
        if job.folder {
            if !to.exists(&job.to).await {
                to.make_folder(&job.to).await?;
            }
            continue;
        }
        let partial = format!("{}.vibebird", job.to);
        let mut reader = open(from, &job.from).await?;
        let mut writer = create(to, &partial).await?;
        let moved = transfer(&mut *reader, &mut *writer, progress).await;
        drop(writer);
        if let Err(error) = moved {
            let _ = remove(to, &partial).await;
            return Err(error);
        }
        if to.exists(&job.to).await {
            remove(to, &job.to).await?;
        }
        to.rename(&partial, &job.to).await?;
    }
    Ok(())
}

async fn plan(from: &Place, source: &str, to: &Place, target: &str, progress: &Progress) -> Result<Vec<Job>> {
    let (folder, size) = about(from, source).await?;
    let mut jobs = vec![Job { from: source.into(), to: target.into(), folder }];
    if !folder {
        progress.total.fetch_add(size, Relaxed);
        return Ok(jobs);
    }
    let mut next = 0;
    while next < jobs.len() {
        if jobs[next].folder {
            let (from_folder, to_folder) = (jobs[next].from.clone(), jobs[next].to.clone());
            for entry in from.list(&from_folder).await? {
                if !entry.folder {
                    progress.total.fetch_add(entry.size, Relaxed);
                }
                jobs.push(Job { from: from.join(&from_folder, &entry.name), to: to.join(&to_folder, &entry.name), folder: entry.folder });
            }
        }
        if progress.cancelled.load(Relaxed) {
            return Err(Error::Cancelled);
        }
        next += 1;
    }
    Ok(jobs)
}

async fn transfer(reader: &mut (dyn AsyncRead + Send + Unpin), writer: &mut (dyn AsyncWrite + Send + Unpin), progress: &Progress) -> Result<()> {
    pump(reader, writer, progress).await?;
    writer.shutdown().await?;
    Ok(())
}

pub(crate) async fn pump(
    reader: &mut (dyn AsyncRead + Send + Unpin),
    writer: &mut (dyn AsyncWrite + Send + Unpin),
    progress: &Progress,
) -> Result<u64> {
    let mut data = vec![0u8; CHUNK];
    let mut whole = 0;
    loop {
        if progress.cancelled.load(Relaxed) {
            return Err(Error::Cancelled);
        }
        let count = reader.read(&mut data).await?;
        if count == 0 {
            return Ok(whole);
        }
        writer.write_all(&data[..count]).await?;
        whole += count as u64;
        progress.done.fetch_add(count as u64, Relaxed);
    }
}

async fn about(place: &Place, path: &str) -> Result<(bool, u64)> {
    Ok(match place {
        Place::Here => {
            let about = tokio::fs::metadata(path).await?;
            (about.is_dir(), about.len())
        }
        Place::There(sftp) => {
            let about = sftp.metadata(path).await?;
            (about.file_type().is_dir(), about.len())
        }
    })
}

async fn open(place: &Place, path: &str) -> Result<Box<dyn AsyncRead + Send + Unpin>> {
    Ok(match place {
        Place::Here => Box::new(File::open(path).await?),
        Place::There(sftp) => Box::new(sftp.open(path).await?),
    })
}

async fn create(place: &Place, path: &str) -> Result<Box<dyn AsyncWrite + Send + Unpin>> {
    Ok(match place {
        Place::Here => Box::new(File::create(path).await?),
        Place::There(sftp) => Box::new(sftp.create(path).await?),
    })
}

async fn remove(place: &Place, path: &str) -> Result<()> {
    match place {
        Place::Here => tokio::fs::remove_file(path).await?,
        Place::There(sftp) => sftp.remove_file(path).await?,
    }
    Ok(())
}
