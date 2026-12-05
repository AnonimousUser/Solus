// Pone el icono del sol y el nombre "Solus" al archivo .exe (solo en Windows).
fn main() {
    println!("cargo:rerun-if-changed=recursos/solus.ico");
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut recurso = winresource::WindowsResource::new();
        recurso
            .set_icon("recursos/solus.ico")
            .set("ProductName", "Solus")
            .set("FileDescription", "Solus");
        // Si algo falla aquí, Solus se compila igual, solo que sin icono en el .exe
        if let Err(e) = recurso.compile() {
            println!("cargo:warning=No se pudo poner el icono al .exe: {e}");
        }
    }
}
