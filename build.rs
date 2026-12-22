//! Icono y datos de versión del ejecutable.
fn main() {
    println!("cargo:rerun-if-changed=assets/vitral.ico");
    let mut r = winresource::WindowsResource::new();
    r.set_icon("assets/vitral.ico");
    r.set("ProductName", "Vitral");
    r.set("FileDescription", "Vitral");
    r.compile().expect("no se pudo incrustar el icono");
}
