use std::io::Write;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use vibebird_phone::{Arrow, Door, Frame, News, ScreenWatcher, Target, Wish, look};

struct Notes(Mutex<(std::fs::File, usize)>);

impl ScreenWatcher for Notes {
    fn frame(&self, frame: Frame) {
        let mut notes = self.0.lock().unwrap();
        notes.1 += 1;
        for set in &frame.sets {
            let _ = notes.0.write_all(&[&[0, 0, 0, 1], &set[..]].concat());
        }
        let mut rest = &frame.body[..];
        while let Some((length, more)) = rest.split_first_chunk::<4>() {
            let (unit, more) = more.split_at(u32::from_be_bytes(*length) as usize);
            let _ = notes.0.write_all(&[&[0, 0, 0, 1], unit].concat());
            rest = more;
        }
    }

    fn news(&self, news: News) {
        println!("{news:?}");
    }

    fn pointer(&self, shape: Arrow) {
        println!("Zeiger {}x{}", shape.width, shape.height);
    }

    fn pointer_shown(&self, _: bool) {}

    fn clip(&self, _: String) {}
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let given: Vec<String> = std::env::args().skip(1).collect();
    let found = look(given[0].clone()).await?;
    println!("{found:?}");
    let target = Target {
        name: given[0].clone(),
        address: given[0].clone(),
        kind: found.kind,
        stage: found.stage,
        version: found.version,
        port: None,
        user: String::new(),
        password: None,
        key: None,
        known: None,
    };
    let door = Door::open(target).await?;
    println!("{:?}", door.peers().await);
    let Some(path) = given.get(1) else { return Ok(()) };
    let notes = Arc::new(Notes(Mutex::new((std::fs::File::create(path)?, 0))));
    let wish = Wish { gaming: false, frames: 60, megabits: 0, percent: 100, sound: true, clipboard: false };
    let screen = door.screen(wish, u32::MAX, notes.clone()).await?;
    tokio::time::sleep(Duration::from_secs(6)).await;
    screen.close();
    println!("{} Bilder", notes.0.lock().unwrap().1);
    Ok(())
}
