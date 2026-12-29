use gpui::{App, AssetSource, Result, SharedString};
use std::borrow::Cow;

pub struct Assets;

macro_rules! icons {
    ($($name:literal)*) => {
        const ICONS: &[(&str, &[u8])] = &[$((concat!("icons/", $name, ".svg"), include_bytes!(concat!("../assets/icons/", $name, ".svg")))),*];
    };
}

icons!(
    "above" "again" "android" "app" "apple" "back" "bolt" "box" "check" "clock" "code" "cog" "copy" "debian" "disk" "doc" "down" "eye" "film" "folder" "full" "gear"
    "globe" "grid" "help" "home" "key" "left" "linux" "logo" "max" "min" "mon" "music" "mute" "newfolder" "newwindow" "palette" "pen" "phone" "picture" "plane" "plus" "power"
    "restore" "right" "search" "send" "server" "shield" "sound" "term" "trash" "ubuntu" "up" "user" "win" "wire" "x"
);

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        Ok(ICONS.iter().find(|(name, _)| *name == path).map(|(_, data)| Cow::Borrowed(*data)))
    }

    fn list(&self, _: &str) -> Result<Vec<SharedString>> {
        Ok(ICONS.iter().map(|(name, _)| SharedString::from(*name)).collect())
    }
}

pub fn load_fonts(cx: &App) {
    let fonts = vec![
        Cow::Borrowed(include_bytes!("../assets/fonts/inter.ttf").as_slice()),
        Cow::Borrowed(include_bytes!("../assets/fonts/mono.ttf").as_slice()),
    ];
    if let Err(error) = cx.text_system().add_fonts(fonts) {
        eprintln!("{error:#}");
    }
}
