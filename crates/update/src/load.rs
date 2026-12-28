use crate::Done;
use crate::list::{File, hex};
use ring::digest::{Context, SHA256};
use std::io::{Read, Write};
use std::path::Path;
use std::time::Duration;
use ureq::Agent;

const LIST_LIMIT: u64 = 64 * 1024;

fn agent(limit: Duration) -> Agent {
    Agent::config_builder().timeout_connect(Some(Duration::from_secs(20))).timeout_global(Some(limit)).user_agent("VibeBird").build().into()
}

fn said(error: impl std::fmt::Display) -> String {
    error.to_string()
}

pub fn text(address: &str) -> Done<String> {
    let mut answer = agent(Duration::from_secs(60)).get(address).call().map_err(said)?;
    answer.body_mut().with_config().limit(LIST_LIMIT).read_to_string().map_err(said)
}

pub fn file(address: &str, wanted: &File, target: &Path) -> Done {
    let partial = target.with_extension("teil");
    if let Some(folder) = target.parent() {
        std::fs::create_dir_all(folder).map_err(said)?;
    }
    let answer = agent(Duration::from_secs(30 * 60)).get(address).call().map_err(said)?;
    let source = answer.into_body().into_reader().take(wanted.size + 1);
    let output = std::fs::File::create(&partial).map_err(said)?;
    let done = pour(source, output).and_then(|found| {
        if found != *wanted {
            return Err("Die Datei ist beschädigt angekommen.".into());
        }
        std::fs::rename(&partial, target).map_err(said)
    });
    if done.is_err() {
        let _ = std::fs::remove_file(&partial);
    }
    done
}

pub fn measure(path: &Path) -> Done<File> {
    let source = std::fs::File::open(path).map_err(|error| format!("{}: {error}", path.display()))?;
    pour(source, std::io::sink())
}

fn pour(mut source: impl Read, mut target: impl Write) -> Done<File> {
    let (mut sum, mut size, mut buffer) = (Context::new(&SHA256), 0, vec![0; 64 * 1024]);
    loop {
        let count = source.read(&mut buffer).map_err(said)?;
        if count == 0 {
            break;
        }
        sum.update(&buffer[..count]);
        target.write_all(&buffer[..count]).map_err(said)?;
        size += count as u64;
    }
    target.flush().map_err(said)?;
    Ok(File { size, sha256: hex(sum.finish().as_ref()) })
}
