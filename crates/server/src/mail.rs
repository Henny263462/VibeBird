use std::net::IpAddr;
use std::path::PathBuf;
use vibebird_remote::{Came, Mail};
use vibebird_speech::fill;

pub struct Home;

impl Mail for Home {
    fn folder(&self) -> Option<PathBuf> {
        std::env::home_dir()
    }

    fn came(&self, from: IpAddr, what: Came) {
        if let Came::Files(paths) = what {
            paths.iter().for_each(|path| println!("{}", fill("{} kam von {}", &[&path.display(), &from])));
        }
    }
}
