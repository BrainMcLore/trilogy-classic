fn main() {
    println!("cargo:rerun-if-changed=docs/icon.ico");
    winresource::WindowsResource::new()
        .set_icon("docs/icon.ico")
        .set("ProductName", "Trilogy Classic")
        .set("FileDescription", "Trilogy Classic Mod Installer")
        .compile()
        .unwrap();
}
