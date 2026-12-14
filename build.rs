//! Windows executable icon (assets/icon.ico).
fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico")
            .set("FileDescription", "The Algorithm Wheel")
            .set("ProductName", "The Algorithm Wheel");
        res.compile().expect("icon resource compilation");
    }
}
