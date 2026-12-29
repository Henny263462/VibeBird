use crate::hub::Hub;
use gpui::{App, ClipboardItem, Context, Global, SystemNotification, SystemNotificationAction};
use std::collections::HashMap;
use std::net::IpAddr;
use std::path::PathBuf;
use vibebird_remote::Came;
use vibebird_speech::{fill, say};

const OPEN: &str = "open";
const HARMLESS: [&str; 30] = [
    "png", "jpg", "jpeg", "gif", "webp", "bmp", "heic", "tif", "tiff", "mp4", "mov", "mkv", "avi", "webm", "m4v", "mp3", "wav", "flac", "ogg",
    "m4a", "opus", "aac", "pdf", "txt", "md", "csv", "docx", "xlsx", "pptx", "odt",
];

enum Goal {
    File(PathBuf),
    Link(String),
}

#[derive(Default)]
struct Landed(HashMap<String, Goal>);

impl Global for Landed {}

fn is_harmless(path: &std::path::Path) -> bool {
    path.is_file() && path.extension().is_some_and(|end| HARMLESS.contains(&end.to_string_lossy().to_lowercase().as_str()))
}

fn is_link(text: &str) -> bool {
    let text = text.trim();
    (text.starts_with("https://") || text.starts_with("http://")) && !text.contains(char::is_whitespace)
}

pub fn install(cx: &mut App) {
    cx.set_global(Landed::default());
    cx.on_system_notification_response(|answer, cx| {
        let wants_open = answer.action_id.as_deref() == Some(OPEN);
        match cx.global::<Landed>().0.get(answer.tag.as_ref()) {
            Some(Goal::File(path)) if wants_open && is_harmless(path) => cx.open_with_system(path),
            Some(Goal::File(path)) => cx.reveal_path(path),
            Some(Goal::Link(link)) if wants_open => cx.open_url(link),
            _ => {}
        }
    });
}

pub fn show(hub: &Hub, from: IpAddr, what: Came, cx: &mut Context<Hub>) {
    let from = from.to_string();
    let name = hub.items.iter().find(|item| item.target.place() == from).map_or(from, |item| item.target.name.clone());
    let action = |id: &str, label: &'static str| SystemNotificationAction { id: id.to_string().into(), label: label.into() };
    let (title, body, actions, goal) = match what {
        Came::Files(paths) => {
            let Some(first) = paths.first().cloned() else { return };
            let body = super::Things::Files(paths.clone()).label();
            let opens = paths.len() == 1 && is_harmless(&first);
            let mut actions = vec![action("show", say("Im Ordner zeigen"))];
            if opens {
                actions.insert(0, action(OPEN, say("Öffnen")));
            }
            (fill("Von {}", &[&name]), body, actions, Goal::File(first))
        }
        Came::Text(text) => {
            cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
            let body = super::Things::Text(text.clone()).label();
            let actions = if is_link(&text) { vec![action(OPEN, say("Öffnen"))] } else { Vec::new() };
            (fill("Von {}, liegt in der Zwischenablage", &[&name]), body, actions, Goal::Link(text.trim().into()))
        }
    };
    let landed = cx.global_mut::<Landed>();
    let tag = format!("came-{}-{}", crate::device::now(), landed.0.len());
    landed.0.insert(tag.clone(), goal);
    cx.show_system_notification(SystemNotification { tag: tag.into(), title: title.into(), body: body.into(), actions });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_plain_links_and_harmless_files_are_opened() {
        assert!(is_link("https://example.com/a?b=c") && is_link(" http://example.com\n"));
        for wrong in ["file:///c:/windows", "javascript:alert(1)", "https://a b", "calc.exe", ""] {
            assert!(!is_link(wrong), "{wrong}");
        }
        let folder = std::env::temp_dir().join(format!("vibebird-landed-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = |name: &str| {
            std::fs::write(folder.join(name), b"x").unwrap();
            is_harmless(&folder.join(name))
        };
        assert!(file("Foto.JPG") && file("Brief.pdf"));
        assert!(!file("setup.exe") && !file("foto.jpg.lnk") && !file("ohne") && !is_harmless(&folder));
        std::fs::remove_dir_all(folder).unwrap();
    }
}
