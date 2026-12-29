use std::net::{IpAddr, Ipv4Addr};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering::Relaxed;
use std::sync::{Arc, Mutex};
use vibebird_remote::{Access, Came, Error, Extra, HOST_USER, HostKey, Mail, Packed, Progress, Session, serve};

const PHONE: IpAddr = IpAddr::V4(Ipv4Addr::new(100, 64, 0, 9));

#[derive(Default)]
struct Box {
    folder: Option<PathBuf>,
    text: bool,
    came: Mutex<Vec<String>>,
    waiting: Mutex<Vec<Packed>>,
}

impl Mail for Box {
    fn folder(&self) -> Option<PathBuf> {
        self.folder.clone()
    }

    fn takes_text(&self) -> bool {
        self.text
    }

    fn came(&self, from: IpAddr, what: Came) {
        assert_eq!(from, PHONE);
        self.came.lock().unwrap().extend(match what {
            Came::Files(paths) => paths.iter().map(|path| path.file_name().unwrap().to_string_lossy().into_owned()).collect(),
            Came::Text(text) => vec![text],
        });
    }

    fn waiting(&self, to: IpAddr) -> Vec<Packed> {
        assert_eq!(to, PHONE);
        self.waiting.lock().unwrap().clone()
    }

    fn taken(&self, _: IpAddr, id: &str) {
        self.waiting.lock().unwrap().retain(|packed| packed.parcel.id != id);
    }
}

async fn join(folder: &Path, mail: Option<Arc<Box>>) -> Session {
    let key = HostKey::load(&folder.join("host.key")).unwrap();
    let (near, far) = tokio::io::duplex(256 * 1024);
    let extra = match mail {
        Some(mail) => Extra::default().mail(mail),
        None => Extra::default(),
    };
    tokio::spawn(async move { serve(far, &key, Some((Ipv4Addr::LOCALHOST.into(), PHONE)), extra).await });
    Session::open(near, &Access { user: HOST_USER.into(), ..Default::default() }).await.unwrap()
}

fn names(folder: &Path) -> Vec<String> {
    let mut names: Vec<_> = std::fs::read_dir(folder).unwrap().map(|item| item.unwrap().file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

#[tokio::test(flavor = "multi_thread")]
async fn files_and_folders_land_without_replacing_anything() {
    let (home, target) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let large: Vec<u8> = (0..9_000_000u32).map(|number| (number % 251) as u8).collect();
    std::fs::create_dir_all(home.path().join("Urlaub/Tag 1")).unwrap();
    std::fs::write(home.path().join("Urlaub/Tag 1/Meer.jpg"), &large).unwrap();
    std::fs::write(home.path().join("leer.txt"), b"").unwrap();
    std::fs::write(home.path().join("Foto.jpg"), b"neu").unwrap();
    std::fs::write(target.path().join("Foto.jpg"), b"alt").unwrap();
    let mail = Arc::new(Box { folder: Some(target.path().into()), ..Default::default() });
    let session = join(home.path(), Some(mail.clone())).await;
    let packed = Packed::files(&["Urlaub", "leer.txt", "Foto.jpg"].map(|name| home.path().join(name))).unwrap();
    let progress = Progress::default();
    session.give(&packed, &progress).await.unwrap();
    assert_eq!((progress.done.load(Relaxed), progress.total.load(Relaxed)), (9_000_003, 9_000_003));
    assert_eq!(*mail.came.lock().unwrap(), ["Urlaub", "leer.txt", "Foto (2).jpg"]);
    assert_eq!(names(target.path()), ["Foto (2).jpg", "Foto.jpg", "Urlaub", "leer.txt"]);
    assert_eq!(std::fs::read(target.path().join("Urlaub/Tag 1/Meer.jpg")).unwrap(), large);
    assert_eq!(std::fs::read(target.path().join("Foto.jpg")).unwrap(), b"alt");
}

#[tokio::test(flavor = "multi_thread")]
async fn broken_and_cancelled_parcels_leave_nothing() {
    let (home, target) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let mail = Arc::new(Box { folder: Some(target.path().into()), ..Default::default() });
    let session = join(home.path(), Some(mail.clone())).await;
    let file = home.path().join("a.bin");
    std::fs::write(&file, vec![1; 3_000_000]).unwrap();
    let packed = Packed::files(std::slice::from_ref(&file)).unwrap();
    let stopped = Progress::default();
    stopped.cancelled.store(true, Relaxed);
    assert!(matches!(session.give(&packed, &stopped).await, Err(Error::Cancelled)));
    std::fs::write(&file, vec![1; 1000]).unwrap();
    assert!(session.give(&packed, &Progress::default()).await.is_err());
    let mut wicked = Packed::files(&[file]).unwrap();
    wicked.parcel.pieces[0].path = "../außerhalb.bin".into();
    assert!(session.give(&wicked, &Progress::default()).await.unwrap_err().to_string().contains("Dateiname"));
    for _ in 0..100 {
        if names(target.path()).is_empty() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    assert!(names(target.path()).is_empty() && mail.came.lock().unwrap().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn text_goes_only_where_it_is_wanted() {
    let home = tempfile::tempdir().unwrap();
    let text = Packed::text("https://example.com/ä".into());
    let mail = Arc::new(Box { text: true, ..Default::default() });
    join(home.path(), Some(mail.clone())).await.give(&text, &Progress::default()).await.unwrap();
    assert_eq!(*mail.came.lock().unwrap(), ["https://example.com/ä"]);
    let server = Arc::new(Box { folder: Some(home.path().into()), ..Default::default() });
    let refused = join(home.path(), Some(server)).await.give(&text, &Progress::default()).await;
    assert!(refused.unwrap_err().to_string().contains("Zwischenablage"));
    assert!(matches!(join(home.path(), None).await.give(&text, &Progress::default()).await, Err(Error::Old)));
}

#[tokio::test(flavor = "multi_thread")]
async fn the_phone_picks_up_what_waits_for_it() {
    let (home, target) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    std::fs::create_dir(home.path().join("Karten")).unwrap();
    std::fs::write(home.path().join("Karten/Weg.pdf"), vec![7; 700_000]).unwrap();
    let mut files = Packed::files(&[home.path().join("Karten")]).unwrap();
    files.parcel.id = "eins".into();
    let mut text = Packed::text("Hallo".into());
    text.parcel.id = "zwei".into();
    let mail = Arc::new(Box { waiting: Mutex::new(vec![files, text]), ..Default::default() });
    let session = join(home.path(), Some(mail.clone())).await;
    let mut letters = session.mailbox().await.unwrap();
    let shown: Vec<_> = letters.waiting.iter().map(|parcel| (parcel.id.as_str(), parcel.names(), parcel.size(), parcel.text.as_deref())).collect();
    assert_eq!(shown, [("eins", vec!["Karten".to_string()], 700_000, None), ("zwei", vec![], 0, Some("Hallo"))]);
    let landed = letters.take("eins", target.path(), &Progress::default()).await.unwrap();
    assert_eq!(landed, [target.path().join("Karten")]);
    assert_eq!(std::fs::read(target.path().join("Karten/Weg.pdf")).unwrap(), vec![7; 700_000]);
    assert_eq!(mail.waiting.lock().unwrap().len(), 2);
    letters.done("eins").await.unwrap();
    letters.done("zwei").await.unwrap();
    assert!(letters.done("drei").await.is_err());
    assert!(session.mailbox().await.unwrap().waiting.is_empty());
}
