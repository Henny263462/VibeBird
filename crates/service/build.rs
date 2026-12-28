fn main() {
    #[cfg(windows)]
    winresource::WindowsResource::new()
        .set_icon_with_id("../app/assets/vibebird.ico", "1")
        .set("ProductName", "VibeBird")
        .set("FileDescription", "VibeBird Dienst")
        .compile()
        .expect("resource");
}
