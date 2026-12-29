use std::time::Duration;
use tokio::sync::mpsc::Receiver;
use tokio::time::{sleep, timeout};
use vibebird_remote::{Access, Deed, End, Extra, HOST_USER, HostKey, Lan, Output, Power, Session, Shell, serve};

const ENTER: &str = "\r";

async fn join(folder: &std::path::Path, extra: &Extra) -> Session {
    let key = HostKey::load(&folder.join("host.key")).unwrap();
    let (near, far) = tokio::io::duplex(256 * 1024);
    let extra = extra.clone();
    tokio::spawn(async move { serve(far, &key, None, extra).await });
    Session::open(near, &Access { user: HOST_USER.into(), ..Default::default() }).await.unwrap()
}

async fn read(shell: &Shell, output: &mut Receiver<Output>, wanted: &str) -> String {
    let mut text = String::new();
    let found = timeout(Duration::from_secs(40), async {
        while let Some(shown) = output.recv().await {
            let data = match shown {
                Output::Fresh(data) => data,
                Output::Past { data, columns, .. } => format!("<{columns}>{}", String::from_utf8_lossy(&data).replace("\x1b[6n", "")).into_bytes(),
            };
            text.push_str(&String::from_utf8_lossy(&data));
            if text.contains("\x1b[6n") {
                shell.send("\x1b[1;1R");
                text = text.replace("\x1b[6n", "");
            }
            if text.contains(wanted) {
                return true;
            }
        }
        false
    });
    assert_eq!(found.await, Ok(true), "{wanted}: {text:?}");
    text
}

#[tokio::test(flavor = "multi_thread")]
async fn a_console_outlives_its_guest() {
    let folder = tempfile::tempdir().unwrap();
    let extra = Extra::default();
    let first = join(folder.path(), &extra).await;
    let (shell, mut output) = Shell::open(&first, "eins", 90, 24).await.unwrap();
    shell.send(format!("echo a$((40+2))b{ENTER}"));
    read(&shell, &mut output, "a42b").await;
    let listed = first.shells().await.unwrap();
    assert_eq!(listed.iter().map(|one| (one.id.as_str(), one.used)).collect::<Vec<_>>(), [("eins", true)]);
    first.close().await;
    while output.recv().await.is_some() {}
    assert_eq!(shell.end(), End::Cut);
    sleep(Duration::from_millis(300)).await;
    assert!(!extra.is_busy());

    let second = join(folder.path(), &extra).await;
    assert!(!second.shells().await.unwrap()[0].used);
    let (shell, mut output) = Shell::open(&second, "eins", 100, 30).await.unwrap();
    let text = read(&shell, &mut output, "a42b").await;
    assert!(text.contains("<90>"), "{text:?}");
    shell.send(format!("echo c$((50+2))d{ENTER}"));
    read(&shell, &mut output, "c52d").await;

    let third = join(folder.path(), &extra).await;
    let (taker, mut taken) = Shell::open(&third, "eins", 80, 24).await.unwrap();
    read(&taker, &mut taken, "c52d").await;
    timeout(Duration::from_secs(10), async { while output.recv().await.is_some() {} }).await.unwrap();
    assert_eq!(shell.end(), End::Taken);
    drop(shell);
    sleep(Duration::from_millis(300)).await;
    taker.send(format!("echo e$((60+2))f{ENTER}"));
    read(&taker, &mut taken, "e62f").await;

    taker.finish();
    timeout(Duration::from_secs(20), async { while taken.recv().await.is_some() {} }).await.unwrap();
    assert_eq!(taker.end(), End::Over);
    assert!(third.shells().await.unwrap().is_empty());
}

struct Table;

impl Power for Table {
    fn lans(&self) -> Vec<Lan> {
        vec![Lan { mac: [2, 0, 0, 0, 0, 1], address: [203, 0, 113, 7].into(), prefix: 24 }]
    }

    fn act(&self, deed: Deed) {
        std::fs::write(std::env::temp_dir().join(format!("vibebird-tat-{}", std::process::id())), format!("{deed:?}")).unwrap();
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn power_is_asked_and_done() {
    let folder = tempfile::tempdir().unwrap();
    let session = join(folder.path(), &Extra::default().power(std::sync::Arc::new(Table))).await;
    let lans = session.lans().await.unwrap();
    assert_eq!(lans, Table.lans());
    assert!(!session.wake(lans).await.unwrap());
    session.power(Deed::Restart).await.unwrap();
    sleep(Duration::from_millis(900)).await;
    let note = std::env::temp_dir().join(format!("vibebird-tat-{}", std::process::id()));
    assert_eq!(std::fs::read_to_string(&note).unwrap(), "Restart");
    std::fs::remove_file(note).unwrap();
    let server = join(folder.path(), &Extra::default()).await;
    assert!(server.lans().await.unwrap().is_empty());
    assert!(server.power(Deed::Off).await.is_err());
}
