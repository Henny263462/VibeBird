use std::sync::atomic::Ordering::Relaxed;
use std::time::Duration;
use tokio::time::timeout;
use vibebird_remote::{Access, Error, Extra, HOST_USER, HostKey, Peer, Place, Progress, Session, Shell, copy, serve};

async fn join(folder: &std::path::Path, access: Access) -> Result<Session, Error> {
    let key = HostKey::load(&folder.join("host.key")).unwrap();
    let (near, far) = tokio::io::duplex(256 * 1024);
    tokio::spawn(async move { serve(far, &key, None, Extra::default()).await });
    Session::open(near, &access).await
}

fn guest() -> Access {
    Access { user: HOST_USER.into(), ..Default::default() }
}

#[tokio::test(flavor = "multi_thread")]
async fn terminal_answers_and_resizes() {
    let folder = tempfile::tempdir().unwrap();
    let session = join(folder.path(), guest()).await.unwrap();
    let (shell, mut output) = Shell::open(&session, "", 80, 24).await.unwrap();
    shell.resize(100, 30);
    shell.send("echo vibe$((20+22))bird\r");
    let mut text = String::new();
    let found = timeout(Duration::from_secs(30), async {
        while let Some(data) = output.recv().await {
            text.push_str(&String::from_utf8_lossy(data.data()));
            if text.contains("\x1b[6n") {
                shell.send("\x1b[1;1R");
                text = text.replace("\x1b[6n", "");
            }
            if text.contains("vibe42bird") {
                return true;
            }
        }
        false
    })
    .await;
    assert_eq!(found, Ok(true), "{text:?}");
    shell.send("exit\r");
    timeout(Duration::from_secs(10), async { while output.recv().await.is_some() {} }).await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn host_knows_when_guests_are_gone() {
    let folder = tempfile::tempdir().unwrap();
    let key = HostKey::load(&folder.path().join("host.key")).unwrap();
    let (near, far) = tokio::io::duplex(256 * 1024);
    let extra = Extra::default();
    let shared = extra.clone();
    tokio::spawn(async move { serve(far, &key, None, shared).await });
    let session = Session::open(near, &guest()).await.unwrap();
    assert!(!extra.is_busy());
    let shell = Shell::open(&session, "", 80, 24).await.unwrap();
    let files = Place::remote(&session).await.unwrap();
    assert!(extra.is_busy());
    drop(shell);
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(extra.is_busy());
    drop(files);
    calm(&extra).await;
    let (shell, _output) = Shell::open(&session, "", 80, 24).await.unwrap();
    assert!(extra.is_busy());
    shell.send(if cfg!(windows) { "\x1b[1;1Rexit\r" } else { "exit\r" });
    calm(&extra).await;
}

async fn calm(extra: &Extra) {
    let wait = async {
        while extra.is_busy() {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    };
    timeout(Duration::from_secs(40), wait).await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn wrong_user_and_changed_identity_are_refused() {
    let folder = tempfile::tempdir().unwrap();
    let other = Access { user: "jemand".into(), password: Some("falsch".into()), ..Default::default() };
    assert!(matches!(join(folder.path(), other).await, Err(Error::Denied)));
    let first = join(folder.path(), guest()).await.unwrap().identity;
    let same = Access { known: Some(first.clone()), ..guest() };
    assert_eq!(join(folder.path(), same).await.unwrap().identity, first);
    let strange = Access { known: Some("SHA256:anders".into()), ..guest() };
    assert!(matches!(join(folder.path(), strange).await, Err(Error::Changed { found }) if found == first));
}

#[tokio::test(flavor = "multi_thread")]
async fn folders_travel_both_ways() {
    let folder = tempfile::tempdir().unwrap();
    let session = join(folder.path(), guest()).await.unwrap();
    let there = Place::remote(&session).await.unwrap();
    let source = folder.path().join("quelle");
    std::fs::create_dir_all(source.join("unter")).unwrap();
    let large: Vec<u8> = (0..20_000_000u32).map(|number| (number % 251) as u8).collect();
    std::fs::write(source.join("groß.bin"), &large).unwrap();
    std::fs::write(source.join("unter/leer.txt"), b"").unwrap();
    let remote = |name: &str| format!("/{}/{name}", folder.path().to_string_lossy().replace('\\', "/"));
    let progress = Progress::default();
    copy(&Place::Here, &source.to_string_lossy(), &there, &remote("ziel"), &progress).await.unwrap();
    assert_eq!(progress.done.load(Relaxed), 20_000_000);
    assert_eq!(progress.total.load(Relaxed), 20_000_000);
    let names: Vec<_> = there.list(&remote("ziel")).await.unwrap().into_iter().map(|entry| (entry.name, entry.folder, entry.size)).collect();
    assert_eq!(names, [("unter".into(), true, names[0].2), ("groß.bin".into(), false, 20_000_000)]);
    let back = folder.path().join("zurück");
    copy(&there, &remote("ziel"), &Place::Here, &back.to_string_lossy(), &Progress::default()).await.unwrap();
    assert_eq!(std::fs::read(back.join("groß.bin")).unwrap(), large);
    assert!(back.join("unter/leer.txt").is_file());
    assert!(there.rename(&remote("ziel"), &remote("quelle")).await.is_err());
    there.rename(&remote("ziel"), &remote("neu")).await.unwrap();
    assert!(folder.path().join("neu/unter").is_dir() && source.is_dir());
}

#[tokio::test(flavor = "multi_thread")]
async fn cancelled_copy_leaves_nothing() {
    let folder = tempfile::tempdir().unwrap();
    let session = join(folder.path(), guest()).await.unwrap();
    let there = Place::remote(&session).await.unwrap();
    let source = folder.path().join("a.bin");
    std::fs::write(&source, vec![1u8; 1_000_000]).unwrap();
    let progress = Progress::default();
    progress.cancelled.store(true, Relaxed);
    let target = format!("/{}/b.bin", folder.path().to_string_lossy().replace('\\', "/"));
    let result = copy(&Place::Here, &source.to_string_lossy(), &there, &target, &progress).await;
    assert!(matches!(result, Err(Error::Cancelled)));
    assert!(there.list(&there.start().await.unwrap()).await.is_ok());
    let left: Vec<_> = std::fs::read_dir(folder.path()).unwrap().map(|item| item.unwrap().file_name()).collect();
    assert!(!left.iter().any(|name| name.to_string_lossy().starts_with("b.bin")), "{left:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn missing_screen_is_reported_as_old() {
    let folder = tempfile::tempdir().unwrap();
    let session = join(folder.path(), guest()).await.unwrap();
    let answer = timeout(Duration::from_secs(10), session.screen()).await.unwrap();
    assert!(matches!(answer.err(), Some(Error::Old)));
}

#[tokio::test(flavor = "multi_thread")]
async fn guests_get_the_list_of_devices_only_where_there_is_one() {
    let folder = tempfile::tempdir().unwrap();
    let session = join(folder.path(), guest()).await.unwrap();
    assert!(matches!(session.roster().await, Err(Error::Old)));
    let key = HostKey::load(&folder.path().join("host.key")).unwrap();
    let (near, far) = tokio::io::duplex(256 * 1024);
    let list = vec![Peer { name: "büro".into(), address: "100.64.0.2".into(), linked: true, own: false }; 3000];
    let told = list.clone();
    tokio::spawn(async move { serve(far, &key, None, Extra::default().roster(move || told.clone())).await });
    let session = Session::open(near, &guest()).await.unwrap();
    assert_eq!(session.roster().await.unwrap(), list);
}
