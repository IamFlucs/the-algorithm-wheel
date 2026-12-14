//! Icône de l'exécutable Windows (assets/icon.ico).
fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico")
            .set("FileDescription", "La roue de l’algorithme")
            .set("ProductName", "La roue de l’algorithme");
        res.compile().expect("compilation de l'icône");
    }
}
