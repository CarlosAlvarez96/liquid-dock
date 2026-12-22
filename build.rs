//! Icono y datos de versión del ejecutable.
fn main() {
    println!("cargo:rerun-if-changed=assets/liquid-dock.ico");
    let mut r = winresource::WindowsResource::new();
    r.set_icon("assets/liquid-dock.ico");
    r.set("ProductName", "Liquid Dock");
    r.set("FileDescription", "Liquid Dock");
    r.compile().expect("no se pudo incrustar el icono");
}
