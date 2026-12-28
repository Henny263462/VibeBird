use std::io::{Read, Write};
use std::time::{Duration, Instant};
use vibebird_link::{NetBird, Options};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut arguments = std::env::args().skip(1);
    let library = arguments.next().ok_or("library path missing")?;
    let server = arguments.next().ok_or("server missing")?;
    let net = NetBird::load(library)?;
    let Some(setup_key) = arguments.next() else {
        let login = net.begin_login(&server)?;
        println!("sign-in link received, {} letters, code {} letters", login.link.len(), login.code.len());
        return Ok(());
    };
    let folder = std::env::temp_dir().join(format!("vibebird-probe-{}", std::process::id()));
    std::fs::create_dir_all(&folder)?;
    let path = |name: &str| folder.join(name).to_string_lossy().into_owned();
    let mut options = Options { server, name: "probe".into(), setup_key, config: path("config.json"), state: path("state.json"), ..Default::default() };
    let began = Instant::now();
    net.start(&options)?;
    println!("connected in {:?}", began.elapsed());
    let overview = loop {
        let overview = net.overview()?;
        if overview.devices.iter().any(|d| d.online) || began.elapsed() > Duration::from_secs(20) {
            break overview;
        }
        std::thread::sleep(Duration::from_millis(200));
    };
    println!("{overview:?}");
    let host = overview.devices.first().ok_or("no device")?.address.clone();
    let mut echo = net.dial("tcp", &format!("{host}:7000"))?;
    let mut data = vec![0u8; 5];
    echo.write_all(b"hallo")?;
    echo.read_exact(&mut data)?;
    println!("echo {}", String::from_utf8_lossy(&data));
    let mut times = Vec::new();
    for _ in 0..2000 {
        let sent = Instant::now();
        echo.write_all(&data)?;
        echo.read_exact(&mut data)?;
        times.push(sent.elapsed());
    }
    times.sort();
    println!("round trip median {:?} p99 {:?}", times[1000], times[1980]);
    drop(echo);
    net.stop()?;
    options.setup_key.clear();
    let again = Instant::now();
    net.start(&options)?;
    println!("second start without key {:?}", again.elapsed());
    net.stop()?;
    std::fs::remove_dir_all(folder)?;
    Ok(())
}
