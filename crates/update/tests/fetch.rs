use ring::rand::SystemRandom;
use ring::signature::{Ed25519KeyPair, KeyPair};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::Path;
use vibebird_update::{Release, newest_at};

fn pair() -> Ed25519KeyPair {
    Ed25519KeyPair::from_pkcs8(Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).unwrap().as_ref()).unwrap()
}

fn serve(pages: HashMap<&'static str, Vec<u8>>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let place = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut lines = BufReader::new(stream.try_clone().unwrap()).lines();
            let first = lines.next().unwrap().unwrap();
            while lines.next().is_some_and(|line| line.is_ok_and(|line| !line.is_empty())) {}
            let page = pages.get(first.split(' ').nth(1).unwrap());
            let (state, body) = page.map_or(("404 Not Found", &[][..]), |body| ("200 OK", body));
            let _ = write!(stream, "HTTP/1.1 {state}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
            let _ = stream.write_all(body);
        }
    });
    place
}

fn offer(folder: &Path, version: &str, pair: &Ed25519KeyPair, sent: &[u8]) -> String {
    let file = folder.join("tool.exe");
    std::fs::write(&file, b"good program").unwrap();
    let list = Release::describe(version, &[&file]).unwrap().sign(pair);
    std::fs::remove_file(file).unwrap();
    serve(HashMap::from([("/latest/download/update.txt", list.into_bytes()), ("/download/v1.2.3/tool.exe", sent.to_vec())]))
}

#[test]
fn signed_release_arrives() {
    let (folder, pair) = (tempfile::tempdir().unwrap(), pair());
    let place = offer(folder.path(), "1.2.3", &pair, b"good program");
    let release = newest_at(&place, pair.public_key().as_ref()).unwrap();
    assert!(release.is_newer_than("1.2.2") && !release.is_newer_than("1.2.3") && !release.is_newer_than("1.10.0"));
    let target = folder.path().join("new").join("tool.exe");
    release.fetch("tool.exe", &target).unwrap();
    assert_eq!(std::fs::read(&target).unwrap(), b"good program");
    assert!(release.fetch("other.exe", &target).is_err());
}

#[test]
fn foreign_key_is_refused() {
    let (folder, right, wrong) = (tempfile::tempdir().unwrap(), pair(), pair());
    let place = offer(folder.path(), "1.2.3", &wrong, b"good program");
    assert!(newest_at(&place, right.public_key().as_ref()).unwrap_err().contains("Signatur"));
}

#[test]
fn changed_file_is_refused() {
    let (folder, pair) = (tempfile::tempdir().unwrap(), pair());
    for sent in [&b"evil program"[..], b"good", b"good program and more"] {
        let place = offer(folder.path(), "1.2.3", &pair, sent);
        let target = folder.path().join("tool.exe");
        assert!(newest_at(&place, pair.public_key().as_ref()).unwrap().fetch("tool.exe", &target).is_err());
        assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 0);
    }
}

#[test]
fn strange_versions_are_refused() {
    let (folder, pair) = (tempfile::tempdir().unwrap(), pair());
    let place = offer(folder.path(), "../../1", &pair, b"good program");
    assert!(newest_at(&place, pair.public_key().as_ref()).is_err());
}
