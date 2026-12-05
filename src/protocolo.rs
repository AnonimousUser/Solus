// =====================================================================
//  PROTOCOLO INTERNO
//  Sirve los archivos de la carpeta "interfaz" y tu fondo de pantalla.
//  Como la interfaz se lee desde archivos sueltos, puedes actualizarla
//  reemplazándolos, sin recompilar ni reinstalar nada.
// =====================================================================
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use wry::RequestAsyncResponder;
use wry::http::{Request, Response};

const TROZO: u64 = 4 * 1024 * 1024; // Videos: se envían en trozos de 4 MB

/// Busca la carpeta "interfaz": junto al .exe o en carpetas superiores
/// (así funciona también al usar `cargo run`).
pub fn carpeta_interfaz() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        for dir in exe.ancestors().skip(1) {
            let candidata = dir.join("interfaz");
            if candidata.join("index.html").exists() {
                return candidata;
            }
        }
    }
    PathBuf::from("interfaz")
}

/// Tu biblioteca de fondos (Personalización > Fondos). El panel pide sus miniaturas como
/// "/fondos/N": solo se sirven los archivos de esta lista, nunca otros de tu PC.
static BIBLIOTECA: std::sync::Mutex<Vec<PathBuf>> = std::sync::Mutex::new(Vec::new());

/// Carpeta de las miniaturas de tus fondos (imágenes pequeñas ya hechas, para no cargar
/// el fondo entero cada vez que abres Personalización).
pub fn carpeta_miniaturas() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("Solus")
        .join("miniaturas")
}

/// Archivo de la miniatura de un fondo. Cambia si el fondo cambia (tamaño o fecha),
/// así nunca se ve una miniatura vieja.
pub fn ruta_miniatura(fondo: &Path) -> PathBuf {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    fondo.hash(&mut h);
    if let Ok(m) = std::fs::metadata(fondo) {
        m.len().hash(&mut h);
        if let Ok(t) = m.modified() {
            t.hash(&mut h);
        }
    }
    carpeta_miniaturas().join(format!("{:016x}.jpg", h.finish()))
}

/// El fondo número N de tu biblioteca.
pub fn fondo_de_biblioteca(n: usize) -> Option<PathBuf> {
    BIBLIOTECA.lock().ok().and_then(|b| b.get(n).cloned())
}

pub fn poner_biblioteca(lista: Vec<PathBuf>) {
    if let Ok(mut b) = BIBLIOTECA.lock() {
        *b = lista;
    }
}

pub fn manejar(dir: &Path, fondo: &Arc<Mutex<PathBuf>>, req: Request<Vec<u8>>, resp: RequestAsyncResponder) {
    let ruta = req.uri().path().to_string();
    let rango = req.headers().get("range").and_then(|v| v.to_str().ok()).map(String::from);
    let archivo = if ruta == "/fondo" {
        Some(fondo.lock().map(|f| f.clone()).unwrap_or_default())
    } else if let Some(nombre) = ruta.strip_prefix("/pestanas/") {
        crate::iconos::archivo_piel(nombre)
    } else if let Some(nombre) = ruta.strip_prefix("/marcos/") {
        crate::iconos::archivo_marco(nombre)
    } else if let Some(nombre) = ruta.strip_prefix("/iconos-propios/") {
        crate::iconos::archivo_propio(nombre)
    } else if let Some(web) = ruta.strip_prefix("/iconos/") {
        crate::iconos::archivo(web)
    } else if let Some(n) = ruta.strip_prefix("/miniaturas/") {
        n.parse::<usize>().ok().and_then(fondo_de_biblioteca).map(|f| ruta_miniatura(&f))
    } else if let Some(n) = ruta.strip_prefix("/fondos/") {
        let n = n.parse::<usize>().ok();
        n.and_then(|n| BIBLIOTECA.lock().ok().and_then(|b| b.get(n).cloned()))
    } else {
        let relativa = ruta.trim_start_matches('/');
        let relativa = if relativa.is_empty() { "index.html" } else { relativa };
        // Seguridad: nada de salir de la carpeta de la interfaz (ni "..", ni rutas absolutas como "C:/...")
        let segura = !relativa.contains("..") && !relativa.contains(':') && !relativa.contains('\\') && !relativa.starts_with('/');
        segura.then(|| dir.join(relativa))
    };
    // Leemos en otro hilo para que un video grande nunca congele la ventana
    std::thread::spawn(move || {
        let respuesta = archivo.map(|a| servir(&a, rango.as_deref())).unwrap_or_else(no_encontrado);
        resp.respond(respuesta);
    });
}

fn no_encontrado() -> Response<Vec<u8>> {
    Response::builder().status(404).body(b"No encontrado".to_vec()).unwrap()
}

fn tipo_mime(ruta: &Path) -> &'static str {
    let ext = ruta.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    match ext.as_str() {
        "html" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" => "text/javascript; charset=utf-8",
        "json" => "application/json",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "bmp" => "image/bmp",
        "ico" => "image/x-icon",
        "mp4" | "m4v" => "video/mp4",
        "webm" => "video/webm",
        "ogv" | "ogg" => "video/ogg",
        "woff2" => "font/woff2",
        "ttf" => "font/ttf",
        "otf" => "font/otf",
        _ => "application/octet-stream",
    }
}

/// Tableros (pinboards): la página del tablero y sus imágenes, en http://pin.localhost.
/// Lo registran las pestañas. Las imágenes solo se dan a la propia página del tablero
/// (una web cualquiera no puede pedirlas).
pub fn manejar_pin(dir: &Path, pins: &Arc<Mutex<crate::pinboards::Pinboards>>, req: Request<Vec<u8>>, resp: RequestAsyncResponder) {
    let ruta = req.uri().path().to_string();
    let de_tablero = |req: &Request<Vec<u8>>| {
        let h = |n: &str| req.headers().get(n).and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
        h("sec-fetch-site") == "same-origin" || h("referer").starts_with("http://pin.localhost/")
    };
    let respuesta = if ruta.starts_with("/tablero/") {
        servir(&dir.join("pinboard.html"), None)
    } else if let Some(archivo) = ruta.strip_prefix("/imagen/") {
        match pins.lock().ok().and_then(|p| p.leer_imagen(archivo)).filter(|_| de_tablero(&req)) {
            Some((bytes, mime)) => Response::builder()
                .status(200)
                .header("Content-Type", mime)
                .header("Cache-Control", "no-store")
                .body(bytes)
                .unwrap(),
            None => no_encontrado(),
        }
    } else {
        // Archivos de la interfaz que usa la página: estilo e idiomas
        let nombre = ruta.trim_start_matches('/');
        let permitido = nombre == "idioma.js"
            || (nombre.starts_with("idioma-") && nombre.ends_with(".js") && nombre.len() <= 16 && nombre[7..nombre.len() - 3].chars().all(|c| c.is_ascii_lowercase()));
        if permitido { servir(&dir.join(nombre), None) } else { no_encontrado() }
    };
    resp.respond(respuesta);
}

fn servir(ruta: &Path, rango: Option<&str>) -> Response<Vec<u8>> {
    let Ok(mut f) = std::fs::File::open(ruta) else { return no_encontrado() };
    let total = f.metadata().map(|m| m.len()).unwrap_or(0);
    let mime = tipo_mime(ruta);

    // Petición parcial ("Range"): la usan los videos para ir cargando por partes
    if let Some((inicio, fin)) = rango.and_then(|r| leer_rango(r, total)) {
        let largo = fin - inicio + 1;
        let mut datos = vec![0u8; largo as usize];
        if f.seek(SeekFrom::Start(inicio)).is_err() || f.read_exact(&mut datos).is_err() {
            return no_encontrado();
        }
        return Response::builder()
            .status(206)
            .header("Content-Type", mime)
            .header("Accept-Ranges", "bytes")
            .header("Content-Range", format!("bytes {inicio}-{fin}/{total}"))
            .header("Content-Length", largo.to_string())
            .header("Cache-Control", "no-store")
            .body(datos)
            .unwrap();
    }

    let mut datos = Vec::with_capacity(total as usize);
    let _ = f.read_to_end(&mut datos);
    Response::builder()
        .status(200)
        .header("Content-Type", mime)
        .header("Accept-Ranges", "bytes")
        .header("Cache-Control", "no-store")
        .body(datos)
        .unwrap()
}

/// Entiende "bytes=inicio-fin" y "bytes=inicio-".
fn leer_rango(texto: &str, total: u64) -> Option<(u64, u64)> {
    if total == 0 {
        return None;
    }
    let (a, b) = texto.strip_prefix("bytes=")?.split(',').next()?.split_once('-')?;
    let (inicio, fin) = if a.trim().is_empty() {
        let sufijo: u64 = b.trim().parse().ok()?; // "bytes=-500" = últimos 500
        (total.saturating_sub(sufijo), total - 1)
    } else {
        let inicio: u64 = a.trim().parse().ok()?;
        let fin = match b.trim() {
            "" => (inicio + TROZO - 1).min(total - 1),
            n => n.parse::<u64>().ok()?.min(total - 1),
        };
        (inicio, fin)
    };
    let fin = fin.min(inicio + TROZO - 1); // Nunca más de un trozo por petición
    (inicio <= fin && inicio < total).then_some((inicio, fin))
}
