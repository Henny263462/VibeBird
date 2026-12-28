fn main() {
    println!("cargo:rerun-if-changed=assets/vibebird.ico");
    let mut resource = winresource::WindowsResource::new();
    resource
        .set_icon_with_id("assets/vibebird.ico", "1")
        .set("ProductName", "VibeBird")
        .set("FileDescription", "VibeBird")
        .compile()
        .expect("resource");
}
