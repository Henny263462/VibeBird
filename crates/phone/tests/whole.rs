mod stage;

use stage::{Diary, Film, open};
use std::net::{Ipv4Addr, SocketAddr};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use vibebird_phone::{Arrow, Deed, Door, Ending, Frame, Kind, Load, News, ScreenWatcher, ShellWatcher, Target, Trouble, Wish, look};
use vibebird_remote::Peer;
use vibebird_screen::words::{Codec, mark};

#[derive(Default)]
struct Notes {
    frames: Mutex<Vec<Frame>>,
    news: Mutex<Vec<News>>,
    shapes: Mutex<Vec<Arrow>>,
    clips: Mutex<Vec<String>>,
    text: Mutex<String>,
    past: Mutex<String>,
    ended: Mutex<Option<Ending>>,
}

impl ScreenWatcher for Notes {
    fn frame(&self, frame: Frame) {
        self.frames.lock().unwrap().push(frame);
    }

    fn news(&self, news: News) {
        self.news.lock().unwrap().push(news);
    }

    fn pointer(&self, shape: Arrow) {
        self.shapes.lock().unwrap().push(shape);
    }

    fn pointer_shown(&self, _: bool) {}

    fn clip(&self, text: String) {
        self.clips.lock().unwrap().push(text);
    }
}

impl ShellWatcher for Notes {
    fn past(&self, columns: u32, _: u32, data: Vec<u8>) {
        assert_eq!(columns, 90);
        self.past.lock().unwrap().push_str(&String::from_utf8_lossy(&data));
    }

    fn output(&self, data: Vec<u8>) {
        self.text.lock().unwrap().push_str(&String::from_utf8_lossy(&data));
    }

    fn ended(&self, how: Ending) {
        *self.ended.lock().unwrap() = Some(how);
    }
}

async fn until(what: &str, ready: impl Fn() -> bool) {
    for _ in 0..1000 {
        if ready() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("{what}");
}

fn film() -> Film {
    let picture = |index: usize| {
        let kind = if index == 0 { 0x65 } else { 0x41 };
        let sets: &[u8] = if index == 0 { &[0, 0, 0, 1, 0x67, 1, 0, 0, 0, 1, 0x68, 2] } else { &[] };
        let body: Vec<u8> = (0..4000 + index).map(|at| (at % 251) as u8 | 4).collect();
        [&mark(Codec::H264, (640, 360))[..], sets, &[0, 0, 0, 1, kind], &body].concat()
    };
    Film { frames: (0..30).map(|index| (index == 0, picture(index))).collect(), size: (640, 360) }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_phone_uses_a_whole_device() {
    let folder = tempfile::tempdir().unwrap();
    let (address, diary) = (SocketAddr::from((Ipv4Addr::LOCALHOST, 22622)), Diary::default());
    let peers = vec![Peer { name: "büro".into(), address: "100.64.0.2".into(), linked: true, own: true }];
    let (place, told) = (folder.path().to_path_buf(), diary.clone());
    tokio::spawn(async move { open(address, &place, film(), peers, told).await });
    tokio::time::sleep(Duration::from_millis(400)).await;

    let found = look("localhost".into()).await.unwrap();
    assert_eq!((found.kind, found.system.as_str(), found.version.as_str()), (Kind::Desktop, "Windows 11", "9.9.9"));
    let target = Target {
        name: "Büro".into(),
        address: "127.0.0.1".into(),
        kind: Kind::Desktop,
        stage: false,
        version: found.version,
        port: None,
        user: String::new(),
        password: None,
        key: None,
        known: None,
    };
    let door = Door::open(target.clone()).await.unwrap();
    let strange = Target { known: Some("SHA256:anders".into()), ..target.clone() };
    assert!(matches!(Door::open(strange).await, Err(Trouble::Changed { found }) if found == door.identity()));
    let closed = Target { port: Some(22699), ..target };
    assert!(matches!(Door::open(closed).await, Err(Trouble::Failed { reason }) if reason.starts_with("Büro")));
    let peers = door.peers().await.unwrap();
    assert_eq!((peers[0].name.as_str(), peers[0].own), ("büro", true));

    screen(&door, &diary).await;
    files(&door, folder.path()).await;
    post(&door, folder.path(), &diary).await;
    desk(&door, &diary).await;
    shells(&door).await;
    door.close().await;
    until("zu", || door.is_closed()).await;
}

async fn desk(door: &Door, diary: &Diary) {
    let lans = door.lans().await.unwrap();
    assert_eq!((lans[0].mac.len(), lans[0].address.as_str()), (6, "192.0.2.11"));
    assert!(!door.wake(lans).await.unwrap());
    door.power(Deed::Lock).await.unwrap();
    until("Sperren", || diary.lock().unwrap().iter().any(|line| line == "Taste Lock")).await;
}

async fn shells(door: &Door) {
    let (first, second) = (Arc::new(Notes::default()), Arc::new(Notes::default()));
    let shell = door.shell("eins".into(), 80, 24, first.clone()).await.unwrap();
    shell.resize(90, 20);
    until("Konsole", || !first.text.lock().unwrap().is_empty()).await;
    let running = door.shells().await.unwrap();
    assert_eq!((running.len(), running[0].id.as_str(), running[0].used), (1, "eins", true));
    let again = door.shell("eins".into(), 90, 20, second.clone()).await.unwrap();
    until("Verlauf", || !second.past.lock().unwrap().is_empty()).await;
    until("Abgelöst", || *first.ended.lock().unwrap() == Some(Ending::Taken)).await;
    again.finish();
    until("Schluss", || *second.ended.lock().unwrap() == Some(Ending::Over)).await;
    assert!(door.shells().await.unwrap().is_empty());
}

async fn screen(door: &Door, diary: &Diary) {
    let notes = Arc::new(Notes::default());
    let wish = Wish { gaming: false, frames: 60, megabits: 0, percent: 100, sound: true, clipboard: true };
    let screen = door.screen(wish, 0, notes.clone()).await.unwrap();
    until("Bilder", || notes.frames.lock().unwrap().len() > 40).await;
    let first = notes.frames.lock().unwrap()[0].clone();
    assert!(first.key && first.sets == [vec![0x67, 1], vec![0x68, 2]]);
    assert_eq!((first.width, first.body.len()), (640, 4005));
    until("Mauszeiger", || !notes.shapes.lock().unwrap().is_empty()).await;
    screen.point(0.5, 1.);
    screen.button(0, true);
    screen.button(0, false);
    screen.key(0xe0, true);
    screen.write("ä€".into());
    screen.release();
    screen.clip("hallo".into());
    screen.monitor(1);
    let wanted =
        ["Move { x: 32767, y: 65535 }", "Button { which: 0, down: true }", "Button { which: 0, down: false }", "Key { code: 29, down: true }"];
    let wanted = [&wanted[..], &["Type('ä')", "Type('€')", "Release"]].concat();
    until("Eingaben", || diary.lock().unwrap().iter().filter(|line| wanted.contains(&line.as_str())).count() == wanted.len()).await;
    until("Zwischenablage", || *notes.clips.lock().unwrap() == ["zurück: hallo"]).await;
    let has = |check: fn(&News) -> bool| notes.news.lock().unwrap().iter().any(check);
    until("Monitorwechsel", || has(|news| matches!(news, News::Picture { monitor: 1, .. }))).await;
    until("Messwerte", || has(|news| matches!(news, News::Stats { frames, .. } if *frames > 20.))).await;
    assert_eq!(screen.sound(480).len(), 480 * 4);
    screen.watch(true);
    screen.button(1, true);
    screen.close();
    until("Ende", || has(|news| matches!(news, News::Closed { reason: None }))).await;
    assert!(!diary.lock().unwrap().iter().any(|line| line.contains("which: 1")));
}

async fn post(door: &Door, folder: &std::path::Path, diary: &Diary) {
    let photo = folder.join("Foto.jpg");
    std::fs::write(&photo, vec![5; 400_000]).unwrap();
    let load = Load::new();
    door.give_files(vec![photo.to_string_lossy().into()], load.clone()).await.unwrap();
    assert_eq!((load.total(), load.done()), (400_000, 400_000));
    door.give_text("Hallo".into()).await.unwrap();
    assert_eq!(std::fs::read(folder.join("angekommen/Foto.jpg")).unwrap().len(), 400_000);
    let post = door.post().await.unwrap();
    let letters = post.letters().await;
    assert_eq!((letters[0].names[0].as_str(), letters[1].text.as_deref()), ("Packliste.txt", Some("https://netbird.io")));
    let inbox = folder.join("eingang");
    let landed = post.take(letters[0].id.clone(), inbox.to_string_lossy().into(), Load::new()).await.unwrap();
    assert_eq!(std::fs::read_to_string(&landed[0]).unwrap(), "Zelt\nLampe\n");
    post.done(letters[0].id.clone()).await.unwrap();
    assert_eq!(door.post().await.unwrap().letters().await.len(), 1);
    std::thread::spawn(move || drop(post)).join().expect("Wegwerfen ohne Laufzeit");
    until("Post", || {
        let diary = diary.lock().unwrap();
        ["Datei Foto.jpg", "Text Hallo", "Abgeholt brief-0"].iter().all(|line| diary.iter().any(|known| known == line))
    })
    .await;
}

async fn files(door: &Door, folder: &std::path::Path) {
    let files = door.files().await.unwrap();
    assert!(!files.start().await.unwrap().is_empty() && !files.spots().await.is_empty());
    let there = folder.join("dort").to_string_lossy().replace('\\', "/");
    let there = if there.starts_with('/') { there } else { format!("/{there}") };
    files.make_folder(there.clone()).await.unwrap();
    let local = folder.join("bild.txt");
    std::fs::write(&local, "inhalt").unwrap();
    let load = Load::new();
    let target = files.join(there.clone(), "bild.txt".into());
    files.upload(local.to_string_lossy().into(), target.clone(), load.clone()).await.unwrap();
    assert_eq!((load.total(), load.done()), (6, 6));
    let renamed = files.join(there.clone(), "neu.txt".into());
    files.rename(target, renamed.clone()).await.unwrap();
    let list = files.list(there.clone()).await.unwrap();
    assert_eq!((list.len(), list[0].path.as_str(), list[0].size), (1, renamed.as_str(), 6));
    let back = folder.join("zurück.txt");
    files.download(renamed.clone(), back.to_string_lossy().into(), Load::new()).await.unwrap();
    assert_eq!(std::fs::read_to_string(back).unwrap(), "inhalt");
    files.remove(renamed.clone(), false).await.unwrap();
    assert!(!files.exists(renamed).await);
    files.remove(there, true).await.unwrap();
}
