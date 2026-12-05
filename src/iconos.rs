// =====================================================================
//  ICONOS DE LAS WEBS (para tus marcadores)
//  - Se descargan UNA vez de la propia web (nunca de un servicio ajeno como el
//    de Google, que así sabría la lista de tus marcadores) y se guardan en tu PC.
//  - La descarga va sin tus cookies ni sesiones.
//  - Si una web no tiene icono, se anota y no se vuelve a intentar en una semana.
//  - Carpeta: %LOCALAPPDATA%\Solus\iconos\<web>.<png|ico|svg|...>
// =====================================================================
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

const EXTENSIONES: &[&str] = &["png", "ico", "svg", "gif", "jpg", "webp"];

pub fn carpeta() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(".")).join("Solus").join("iconos")
}

/// Solo nombres de web normales (letras, números, puntos y guiones): nada de rutas raras.
fn valido(host: &str) -> bool {
    !host.is_empty() && host.len() < 254 && !host.contains("..")
        && host.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'.' || b == b'-')
}

/// El icono guardado de esa web, si lo hay.
pub fn archivo(host: &str) -> Option<PathBuf> {
    if !valido(host) {
        return None;
    }
    EXTENSIONES.iter().map(|e| carpeta().join(format!("{host}.{e}"))).find(|p| p.exists())
}

/// ¿Ya se intentó hace poco y esa web no tenía icono?
fn sin_icono_hace_poco(host: &str) -> bool {
    std::fs::metadata(carpeta().join(format!("{host}.no")))
        .and_then(|m| m.modified())
        .is_ok_and(|t| SystemTime::now().duration_since(t).unwrap_or_default() < Duration::from_secs(7 * 86400))
}

/// Qué tipo de imagen es, mirando sus primeros bytes (no nos fiamos de lo que diga la web).
pub fn tipo(datos: &[u8]) -> Option<&'static str> {
    let inicio = String::from_utf8_lossy(&datos[..datos.len().min(300)]).to_lowercase();
    if datos.starts_with(&[0x89, b'P', b'N', b'G']) {
        Some("png")
    } else if datos.starts_with(&[0, 0, 1, 0]) {
        Some("ico")
    } else if datos.starts_with(b"GIF8") {
        Some("gif")
    } else if datos.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("jpg")
    } else if datos.starts_with(b"RIFF") && datos.get(8..12) == Some(b"WEBP") {
        Some("webp")
    } else if inicio.contains("<svg") {
        Some("svg")
    } else {
        None
    }
}

/// Descarga algo con curl (sin cookies), como mucho 1 MB y 10 segundos.
fn bajar(url: &str) -> Option<Vec<u8>> {
    let mut cmd = std::process::Command::new("curl");
    cmd.args(["-sfL", "--max-time", "10", "--max-filesize", "1000000", "-A", "Mozilla/5.0 (Windows NT 10.0; Win64; x64)", url]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // Sin ventana negra de consola
    }
    let salida = cmd.output().ok()?;
    (salida.status.success() && !salida.stdout.is_empty()).then_some(salida.stdout)
}

/// Busca en la página principal el icono que ella misma declara (<link rel="icon" href="...">).
fn icono_declarado(host: &str) -> Option<String> {
    let html = bajar(&format!("https://{host}/"))?;
    let html = String::from_utf8_lossy(&html[..html.len().min(300_000)]).to_string();
    let bajo = html.to_lowercase();
    let mut mejor: Option<(u8, String)> = None;
    let mut desde = 0;
    while let Some(i) = bajo[desde..].find("<link") {
        let ini = desde + i;
        let fin = bajo[ini..].find('>').map(|f| ini + f).unwrap_or(bajo.len());
        desde = fin;
        let etiqueta = &bajo[ini..fin];
        let Some(rel) = atributo(etiqueta, "rel") else { continue };
        let prioridad = if rel.split_whitespace().any(|r| r == "icon") {
            3
        } else if rel.contains("apple-touch-icon") {
            2
        } else {
            continue;
        };
        // El href se toma del original (respetando mayúsculas en la ruta)
        let Some(href) = atributo(&html[ini..fin], "href") else { continue };
        if href.starts_with("data:") {
            continue;
        }
        if mejor.as_ref().is_none_or(|(p, _)| prioridad > *p) {
            mejor = Some((prioridad, href));
        }
    }
    let href = mejor?.1.replace("&amp;", "&");
    Some(if href.starts_with("https://") || href.starts_with("http://") {
        href
    } else if let Some(r) = href.strip_prefix("//") {
        format!("https://{r}")
    } else if href.starts_with('/') {
        format!("https://{host}{href}")
    } else {
        format!("https://{host}/{href}")
    })
}

/// Valor de un atributo dentro de una etiqueta HTML (entre comillas dobles o simples).
fn atributo(etiqueta: &str, nombre: &str) -> Option<String> {
    let bajo = etiqueta.to_lowercase();
    let mut desde = 0;
    while let Some(i) = bajo[desde..].find(nombre) {
        let pos = desde + i;
        desde = pos + nombre.len();
        let antes_ok = pos == 0 || bajo.as_bytes()[pos - 1].is_ascii_whitespace();
        let resto = etiqueta[pos + nombre.len()..].trim_start();
        if !antes_ok || !resto.starts_with('=') {
            continue;
        }
        let resto = resto[1..].trim_start();
        let comilla = resto.chars().next()?;
        return if comilla == '"' || comilla == '\'' {
            resto[1..].split(comilla).next().map(String::from)
        } else {
            resto.split(|c: char| c.is_whitespace() || c == '>').next().map(String::from)
        };
    }
    None
}

// ---------------------------------------------------------------------
//  ICONOS PROPIOS: los que subes tú para los botones de Solus (o vienen en un pack)
//  Carpeta: %LOCALAPPDATA%\Solus\iconos-propios\<icono>.<svg|png|...>
// ---------------------------------------------------------------------
/// Los iconos de Solus que se pueden cambiar por uno tuyo.
pub const PROPIOS: &[&str] = &["atras", "adelante", "recargar", "minimizar", "maximizar", "restaurar", "cerrar", "lupa", "mas",
    "cerrar_pestana", "buscador", "estrella", "descargas", "escudo", "menu", "cuenta", "logo"];
/// Tamaño máximo de un icono subido (de sobra para un icono)
pub const MAX_PROPIO: usize = 512 * 1024;

pub fn carpeta_propios() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(".")).join("Solus").join("iconos-propios")
}

/// Ruta de un icono propio por su nombre de archivo ("atras.svg"). Solo nombres de la lista.
pub fn archivo_propio(nombre: &str) -> Option<PathBuf> {
    let (icono, ext) = nombre.split_once('.')?;
    (PROPIOS.contains(&icono) && EXTENSIONES.contains(&ext)).then(|| carpeta_propios().join(nombre))
}

/// Guarda un icono tuyo (comprobando que de verdad es una imagen). Devuelve el nombre del archivo.
pub fn guardar_propio(icono: &str, datos: &[u8]) -> Option<String> {
    if !PROPIOS.contains(&icono) || datos.len() > MAX_PROPIO {
        return None;
    }
    let ext = tipo(datos)?;
    let _ = std::fs::create_dir_all(carpeta_propios());
    quitar_propio(icono); // El de antes de ese botón, con la extensión que tuviera
    let nombre = format!("{icono}.{ext}");
    std::fs::write(carpeta_propios().join(&nombre), datos).ok()?;
    Some(nombre)
}

pub fn quitar_propio(icono: &str) {
    for e in EXTENSIONES {
        let _ = std::fs::remove_file(carpeta_propios().join(format!("{icono}.{e}")));
    }
}

// ---------------------------------------------------------------------
//  MARCOS PROPIOS de tu foto de cuenta: %LOCALAPPDATA%\Solus\marcos\<número>.<png|gif|webp|svg>
// ---------------------------------------------------------------------
pub const MAX_MARCO: usize = 4 * 1024 * 1024; // Los animados pesan más que un icono

pub fn carpeta_marcos() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(".")).join("Solus").join("marcos")
}

/// Nombre de archivo de marco válido: solo números y su extensión ("1731400000000.png").
pub fn nombre_marco_valido(nombre: &str) -> bool {
    nombre.split_once('.').is_some_and(|(n, e)| !n.is_empty() && n.len() < 30 && n.bytes().all(|b| b.is_ascii_digit())
        && ["png", "gif", "webp", "svg"].contains(&e))
}

pub fn archivo_marco(nombre: &str) -> Option<PathBuf> {
    nombre_marco_valido(nombre).then(|| carpeta_marcos().join(nombre))
}

/// Guarda un marco (comprobando que es una imagen de las que sirven). Devuelve su nombre de archivo.
pub fn guardar_marco(datos: &[u8], numero: u64) -> Option<String> {
    if datos.len() > MAX_MARCO {
        return None;
    }
    let ext = tipo(datos).filter(|e| ["png", "gif", "webp", "svg"].contains(e))?;
    let _ = std::fs::create_dir_all(carpeta_marcos());
    let nombre = format!("{numero}.{ext}");
    std::fs::write(carpeta_marcos().join(&nombre), datos).ok()?;
    Some(nombre)
}

// ---------------------------------------------------------------------
//  DISEÑOS PROPIOS DE PESTAÑA: %LOCALAPPDATA%\Solus\pestanas\<número>.<png|gif|webp|svg>
//  (Mismas reglas que los marcos: solo números y extensión de imagen)
// ---------------------------------------------------------------------
pub fn carpeta_pieles() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(".")).join("Solus").join("pestanas")
}

pub fn archivo_piel(nombre: &str) -> Option<PathBuf> {
    nombre_marco_valido(nombre).then(|| carpeta_pieles().join(nombre))
}

pub fn guardar_piel(datos: &[u8], numero: u64) -> Option<String> {
    if datos.len() > MAX_MARCO {
        return None;
    }
    let ext = tipo(datos).filter(|e| ["png", "gif", "webp", "svg"].contains(e))?;
    let _ = std::fs::create_dir_all(carpeta_pieles());
    let nombre = format!("{numero}.{ext}");
    std::fs::write(carpeta_pieles().join(&nombre), datos).ok()?;
    Some(nombre)
}

/// Consigue el icono de una web si aún no lo tenemos. Devuelve true si guardó uno nuevo.
pub fn conseguir(host: &str) -> bool {
    if !valido(host) || archivo(host).is_some() || sin_icono_hace_poco(host) {
        return false;
    }
    let _ = std::fs::create_dir_all(carpeta());
    // Primero el sitio de siempre (/favicon.ico); si no, el que declara la página
    let datos = bajar(&format!("https://{host}/favicon.ico"))
        .filter(|d| tipo(d).is_some())
        .or_else(|| icono_declarado(host).and_then(|u| bajar(&u)).filter(|d| tipo(d).is_some()));
    match datos {
        Some(d) => {
            let _ = std::fs::write(carpeta().join(format!("{host}.{}", tipo(&d).unwrap_or("png"))), d);
            true
        }
        None => {
            let _ = std::fs::write(carpeta().join(format!("{host}.no")), b"");
            false
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn leer_atributos() {
        let e = r#"<link rel="shortcut icon" HREF='/static/Fav.ico' type=image/x-icon>"#;
        assert_eq!(atributo(e, "rel").as_deref(), Some("shortcut icon"));
        assert_eq!(atributo(e, "href").as_deref(), Some("/static/Fav.ico"));
        assert_eq!(atributo(e, "type").as_deref(), Some("image/x-icon"));
        assert_eq!(atributo(r#"<link data-href="x" href="y">"#, "href").as_deref(), Some("y"));
    }

    #[test]
    fn nombres_validos() {
        assert!(valido("www.youtube.com"));
        assert!(!valido("../windows"));
        assert!(!valido("a/b"));
        assert!(!valido("Mayus.com"));
    }

    #[test]
    fn tipos_de_imagen() {
        assert_eq!(tipo(&[0x89, b'P', b'N', b'G', 0]), Some("png"));
        assert_eq!(tipo(&[0, 0, 1, 0, 1]), Some("ico"));
        assert_eq!(tipo(b"<?xml version='1.0'?><svg xmlns="), Some("svg"));
        assert_eq!(tipo(b"<html>no es imagen</html>"), None);
    }
}
