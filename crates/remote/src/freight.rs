use crate::copy::{Progress, pump};
use crate::parcel::{Packed, Parcel, clean_path, numbered, unreadable};
use crate::{Error, Result};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering::Relaxed;
use tokio::fs::{self, File};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

struct Stage(PathBuf);

impl Stage {
    async fn new(folder: &Path) -> Result<Self> {
        let mut number = [0u8; 8];
        getrandom::fill(&mut number).map_err(|error| io::Error::other(error.to_string()))?;
        let place = folder.join(format!(".vibebird-{:016x}", u64::from_le_bytes(number)));
        fs::create_dir_all(folder).await?;
        fs::create_dir(&place).await?;
        Ok(Self(place))
    }
}

impl Drop for Stage {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub(crate) async fn load(packed: &Packed, to: &mut (impl AsyncWrite + Send + Unpin), progress: &Progress) -> Result<()> {
    progress.total.store(packed.parcel.size(), Relaxed);
    let sizes = packed.parcel.pieces.iter().filter(|piece| !piece.folder).map(|piece| piece.size);
    for (path, size) in packed.files.iter().zip(sizes) {
        let file = File::open(path).await.map_err(|error| unreadable(path, &error))?;
        if pump(&mut file.take(size), to, progress).await? != size {
            return Err(unreadable(path, &io::ErrorKind::UnexpectedEof.into()));
        }
    }
    to.flush().await?;
    Ok(())
}

pub(crate) async fn unload(parcel: &Parcel, from: &mut (impl AsyncRead + Send + Unpin), folder: &Path, progress: &Progress) -> Result<Vec<PathBuf>> {
    let unfit = || Error::from(io::Error::other("Ein Dateiname passt nicht."));
    let places = parcel.pieces.iter().map(|piece| clean_path(&piece.path)).collect::<Option<Vec<_>>>().ok_or_else(unfit)?;
    progress.total.store(parcel.size(), Relaxed);
    let stage = Stage::new(folder).await?;
    for (piece, place) in parcel.pieces.iter().zip(&places) {
        let target = stage.0.join(place);
        if piece.folder {
            fs::create_dir_all(&target).await?;
            continue;
        }
        let mut file = File::create_new(&target).await?;
        if pump(&mut (&mut *from).take(piece.size), &mut file, progress).await? != piece.size {
            return Err(io::Error::from(io::ErrorKind::UnexpectedEof).into());
        }
        file.shutdown().await?;
    }
    let mut landed = Vec::new();
    for name in places.iter().filter(|place| place.components().count() == 1) {
        let name = name.to_string_lossy();
        let free = |number: usize| Some(folder.join(numbered(&name, number))).filter(|place| !place.exists());
        let target = (1..10_000).find_map(free).ok_or_else(unfit)?;
        fs::rename(stage.0.join(&*name), &target).await?;
        landed.push(target);
    }
    Ok(landed)
}
