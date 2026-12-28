use ring::rand::SystemRandom;
use ring::signature::{Ed25519KeyPair, KeyPair};
use std::path::Path;
use vibebird_update::Release;

fn pair(path: &str) -> Ed25519KeyPair {
    Ed25519KeyPair::from_pkcs8(&std::fs::read(path).expect("key")).expect("key")
}

fn main() {
    let given: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = given.iter().map(String::as_str).collect();
    match words.as_slice() {
        ["key", secret, public] => {
            assert!(!Path::new(secret).exists(), "{secret} exists");
            let made = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).expect("random");
            std::fs::write(secret, made.as_ref()).expect("write");
            std::fs::write(public, pair(secret).public_key()).expect("write");
        }
        ["sign", secret, version, target, files @ ..] => {
            let pair = pair(secret);
            assert_eq!(pair.public_key().as_ref(), include_bytes!("../release.pub"), "wrong key");
            let files: Vec<&Path> = files.iter().map(Path::new).collect();
            let release = Release::describe(version, &files).expect("files");
            std::fs::write(target, release.sign(&pair)).expect("write");
        }
        _ => panic!("key SECRET PUBLIC | sign SECRET VERSION TARGET FILE..."),
    }
}
