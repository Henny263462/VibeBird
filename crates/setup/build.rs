use flate2::Compression;
use flate2::write::DeflateEncoder;
use std::io::Write;
use std::path::PathBuf;

fn main() {
    let target = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("../../target");
    let output = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    for (source, name) in [("release/vibebird.exe", "app"), ("release/vibebird-service.exe", "service")] {
        let path = target.join(source);
        println!("cargo:rerun-if-changed={}", path.display());
        let data = std::fs::read(&path).unwrap_or_default();
        if data.is_empty() {
            println!("cargo:warning=missing {}", path.display());
        }
        let mut packed = DeflateEncoder::new(Vec::new(), Compression::best());
        packed.write_all(&data).unwrap();
        std::fs::write(output.join(name), packed.finish().unwrap()).unwrap();
    }
    winresource::WindowsResource::new()
        .set_icon_with_id("../app/assets/vibebird.ico", "1")
        .set("ProductName", "VibeBird")
        .set("FileDescription", "VibeBird Setup")
        .set_manifest(include_str!("setup.manifest"))
        .compile()
        .expect("resource");
}
