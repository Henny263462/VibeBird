use std::net::{IpAddr, Ipv4Addr};
use std::time::{Duration, Instant};
use tokio::io::{AsyncRead, AsyncWrite};
use vibebird_remote::{Access, HOST_USER, STAGE_PORT, Session, Shell};
use vibebird_screen::net::join::Join;
use vibebird_screen::net::packet::{self, Packet, Report};
use vibebird_screen::net::socket;
use vibebird_screen::video::convert::{Mill, Way, whole};
use vibebird_screen::video::decoder::Decoder;
use vibebird_screen::video::{codec, gpu};
use vibebird_screen::words::{Act, Ask, Codec, Tell, Wish, hear, say, unmark};
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_MODE_ROTATION_IDENTITY};

const HERE: IpAddr = IpAddr::V4(Ipv4Addr::LOCALHOST);

fn store(path: &str, card: &gpu::Gpu, picture: &ID3D11Texture2D) -> anyhow::Result<()> {
    let (width, height) = gpu::size(picture);
    let staging = card.texture((width, height), DXGI_FORMAT_B8G8R8A8_UNORM, D3D11_USAGE_STAGING, 0)?;
    let mut map = D3D11_MAPPED_SUBRESOURCE::default();
    let length = width * height * 4;
    let mut all = Vec::from(*b"BM");
    for number in [54 + length, 0, 54, 40, width, height.wrapping_neg(), 0x0020_0001, 0, length, 0, 0, 0, 0] {
        all.extend_from_slice(&number.to_le_bytes());
    }
    unsafe {
        card.context.CopyResource(&staging, picture);
        card.context.Map(&staging, 0, D3D11_MAP_READ, 0, Some(&mut map))?;
        for row in 0..height {
            all.extend_from_slice(std::slice::from_raw_parts(map.pData.cast::<u8>().add((row * map.RowPitch) as usize), width as usize * 4));
        }
        card.context.Unmap(&staging, 0);
    }
    Ok(std::fs::write(path, all)?)
}

async fn greet<S: AsyncRead + AsyncWrite + Send + 'static>(stream: S) -> anyhow::Result<std::net::UdpSocket> {
    let (mut reader, mut writer) = tokio::io::split(stream);
    let own = socket(HERE)?;
    let wish = Wish { sound: false, clipboard: false, ..Default::default() };
    say(&mut writer, &Ask::Hello { port: own.local_addr()?.port(), codecs: vec![Codec::H264], wish, monitor: u32::MAX }).await?;
    let Tell::Welcome { port, monitors } = hear(&mut reader).await? else { anyhow::bail!("welcome") };
    println!("{monitors:?}");
    own.connect((HERE, port))?;
    tokio::spawn(async move {
        let _writer = writer;
        while let Ok(word) = hear::<_, Tell>(&mut reader).await {
            match word {
                Tell::Pointer(_) | Tell::PointerShown(_) => {}
                word => println!("{word:?}"),
            }
        }
    });
    Ok(own)
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let given: Vec<String> = std::env::args().skip(1).collect();
    let (path, seconds) = (&given[0], given[1].parse::<u64>()?);
    let keys: Vec<u16> = given[2..].iter().map(|code| u16::from_str_radix(code, 16)).collect::<Result<_, _>>()?;
    let stream = tokio::net::TcpStream::connect((HERE, STAGE_PORT)).await?;
    let session = Session::open(stream, &Access { user: HOST_USER.into(), ..Default::default() }).await?;
    println!("Konsole verweigert: {}", Shell::open(&session, "", 80, 24).await.is_err() || refused(&session).await);
    let own = greet(session.screen().await?).await?;
    codec::begin()?;
    let card = gpu::Gpu::on(None)?;
    let (mut join, mut buffer, mut frames) = (Join::new(), [0u8; 2048], 0);
    let mut open: Option<((u32, u32), Decoder, Mill, ID3D11Texture2D)> = None;
    let (begun, mut told, mut typed) = (Instant::now(), Instant::now(), false);
    while begun.elapsed() < Duration::from_secs(seconds) {
        if told.elapsed() > Duration::from_millis(100) {
            told = Instant::now();
            own.send(&packet::report(&Report { stamp: 1, loss: 0, queue: 0, kilobits: 20_000 }))?;
        }
        if !typed && begun.elapsed() > Duration::from_secs(seconds / 2) {
            typed = true;
            for (at, code) in keys.iter().enumerate() {
                let acts = [Act::Key { code: *code, down: true }, Act::Key { code: *code, down: false }];
                own.send(&packet::acts(at as u32 * 2, &acts))?;
                std::thread::sleep(Duration::from_millis(if at == 0 { 1500 } else { 60 }));
            }
        }
        let Ok(length) = own.recv(&mut buffer) else { continue };
        let Some(Packet::Video(head, piece)) = packet::read(&buffer[..length]) else { continue };
        join.put(head, piece, Instant::now());
        while let Some(frame) = join.take() {
            let Some((codec, size, data)) = unmark(&frame.data) else { continue };
            if open.as_ref().is_none_or(|(known, ..)| *known != size) {
                let bind = (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32;
                let shown = card.texture(size, DXGI_FORMAT_B8G8R8A8_UNORM, D3D11_USAGE_DEFAULT, bind)?;
                open = Some((
                    size,
                    Decoder::open(codec, &card, size)?,
                    Mill::new(&card, size, size, Way::ToScreen, DXGI_MODE_ROTATION_IDENTITY)?,
                    shown,
                ));
            }
            if let Some((_, decoder, mill, shown)) = &mut open
                && let Some(picture) = decoder.decode(data)?
            {
                mill.run((&picture.texture, picture.index), shown, whole(picture.size), whole(picture.size))?;
                frames += 1;
            }
        }
    }
    println!("{frames} Bilder");
    if let Some((.., shown)) = &open {
        store(path, &card, shown)?;
    }
    Ok(())
}

async fn refused(session: &Session) -> bool {
    let Ok((_shell, mut output)) = Shell::open(session, "", 80, 24).await else { return true };
    !matches!(tokio::time::timeout(Duration::from_secs(3), output.recv()).await, Ok(Some(_)))
}
