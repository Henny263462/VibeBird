use crate::saved::folder;
use gpui::{Image, ImageFormat};
use std::path::PathBuf;
use std::time::Duration;

const KEPT: Duration = Duration::from_secs(14 * 86_400);

fn place() -> PathBuf {
    folder().join("Ablage")
}

pub fn keep(picture: &Image) -> Option<PathBuf> {
    let end = match picture.format {
        ImageFormat::Png => "png",
        ImageFormat::Jpeg => "jpg",
        ImageFormat::Webp => "webp",
        ImageFormat::Gif => "gif",
        ImageFormat::Bmp => "bmp",
        ImageFormat::Tiff => "tif",
        _ => return None,
    };
    std::fs::create_dir_all(place()).ok()?;
    let path = place().join(format!("VibeBird {}.{end}", crate::device::now()));
    std::fs::write(&path, &picture.bytes).ok()?;
    Some(path)
}

pub fn sweep() {
    for item in std::fs::read_dir(place()).into_iter().flatten().flatten() {
        let old = item.metadata().and_then(|about| about.modified()).is_ok_and(|changed| changed.elapsed().is_ok_and(|age| age > KEPT));
        if old {
            let _ = std::fs::remove_file(item.path());
        }
    }
}
