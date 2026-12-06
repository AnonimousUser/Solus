//  Actualizaciones de Solus.
//
//  Una vez al día se mira en GitHub si hay una versión nueva. Si la hay y las actualizaciones
//  automáticas están encendidas, se descarga, se comprueba y se instala al CERRAR Solus (nunca a
//  media sesión). Siempre se avisa: antes de instalar y después.
//
//  Seguridad: solo se instala lo que va firmado con la clave de Solus (herramientas\firmar.ps1).
//  Aunque alguien entrara en la cuenta de GitHub, sin la clave no puede colar un programa.
//
//  No se instala solo si Solus corre desde la carpeta del código (compilando): ahí solo avisa.

use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

pub const CADA: Duration = Duration::from_secs(24 * 60 * 60);
pub const PAGINA: &str = "https://github.com/AnonimousUser/Solus/releases";
const API: &str = "https://api.github.com/repos/AnonimousUser/Solus/releases?per_page=10";
const DESCARGAS: &str = "https://github.com/AnonimousUser/Solus/releases/download/";
const FICHA: &str = "solus-actualizacion.txt";
/// Parte pública de la clave de firma (la privada solo está en el PC del autor).
const CLAVE: &str = "45435331200000000a16844129bc03464ea2ed95950def8020d057f87f5fea4a8fe7e775bdc17402fece6ac7498869fb0d3ab48cbc1551d5c545800a305c8f79829a1324b74c83b3";

/// Lo que hay que contarle al usuario.
#[derive(Debug, Clone, PartialEq)]
pub enum Aviso {
    /// Se está descargando ahora.
    Descargando(String),
    /// Descargada y comprobada: se instala al cerrar Solus.
    Lista(String),
    /// Hay una nueva, pero no se instala sola (apagado, o no se puede aquí).
    Disponible(String),
    /// Solus acaba de actualizarse a esta versión.
    Instalada(String),
}

fn numeros(v: &str) -> Option<(u32, u32, u32)> {
    let limpio = v.trim().trim_start_matches('v').split('-').next()?;
    let mut p = limpio.split('.').map(|n| n.parse::<u32>().ok());
    let r = (p.next()??, p.next()??, p.next()??);
    p.next().is_none().then_some(r)
}

fn es_mas_nueva(otra: &str, esta: &str) -> bool {
    matches!((numeros(otra), numeros(esta)), (Some(a), Some(b)) if a > b)
}

struct Publicada {
    version: String,
    /// (zip, ficha firmada). Vacío si esa versión no se puede instalar sola.
    archivos: Option<(String, String)>,
}

/// De la lista de versiones de GitHub, la más nueva que supera a la instalada.
fn elegir(lista: &Value, esta: &str) -> Option<Publicada> {
    lista.as_array()?.iter()
        .filter(|r| !r["draft"].as_bool().unwrap_or(false))
        .filter_map(|r| {
            let (a, b, c) = numeros(r["tag_name"].as_str()?)?;
            Some(((a, b, c), r))
        })
        .filter(|(n, _)| numeros(esta).is_some_and(|e| *n > e))
        .max_by_key(|(n, _)| *n)
        .map(|((a, b, c), r)| {
            let buscar = |sirve: &dyn Fn(&str) -> bool| r["assets"].as_array()?.iter()
                .find(|x| x["name"].as_str().is_some_and(sirve))
                .and_then(|x| x["browser_download_url"].as_str())
                .filter(|u| u.starts_with(DESCARGAS))
                .map(String::from);
            let zip = buscar(&|n| n.starts_with("Solus-") && n.ends_with(".zip"));
            let ficha = buscar(&|n| n == FICHA);
            Publicada { version: format!("{a}.{b}.{c}"), archivos: zip.zip(ficha) }
        })
}

fn de_hex(s: &str) -> Option<Vec<u8>> {
    if s.len() % 2 != 0 || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok()).collect()
}

#[cfg(windows)]
fn sha256(datos: &[u8]) -> Option<[u8; 32]> {
    use windows::Win32::Security::Cryptography::{BCRYPT_SHA256_ALG_HANDLE, BCryptHash};
    let mut salida = [0u8; 32];
    unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, datos, &mut salida) }.is_ok().then_some(salida)
}

#[cfg(windows)]
fn firma_buena(mensaje: &[u8], firma: &[u8]) -> bool {
    use windows::Win32::Security::Cryptography::*;
    let (Some(clave), Some(resumen)) = (de_hex(CLAVE), sha256(mensaje)) else { return false };
    unsafe {
        let mut llave = BCRYPT_KEY_HANDLE::default();
        if BCryptImportKeyPair(BCRYPT_ECDSA_P256_ALG_HANDLE, None, BCRYPT_ECCPUBLIC_BLOB, &mut llave, &clave, 0).is_err() {
            return false;
        }
        let bien = BCryptVerifySignature(llave, None, &resumen, firma, BCRYPT_FLAGS(0)).is_ok();
        let _ = BCryptDestroyKey(llave);
        bien
    }
}

#[cfg(not(windows))]
fn sha256(_: &[u8]) -> Option<[u8; 32]> { None }
#[cfg(not(windows))]
fn firma_buena(_: &[u8], _: &[u8]) -> bool { false }

/// La ficha firmada dice qué versión es y cómo tiene que ser el zip. Devuelve la huella del zip
/// solo si la firma es buena y es justo la versión que esperamos.
fn leer_ficha(texto: &str, version: &str) -> Option<String> {
    let campo = |n: &str| texto.lines().find_map(|l| l.trim().strip_prefix(n)?.strip_prefix('='));
    let (v, sha, firma) = (campo("version")?, campo("sha256")?, de_hex(campo("firma")?)?);
    (v == version && sha.len() == 64 && firma_buena(format!("solus\n{v}\n{sha}").as_bytes(), &firma))
        .then(|| sha.to_string())
}

fn zip_correcto(zip: &Path, sha: &str) -> bool {
    std::fs::read(zip).ok().and_then(|d| sha256(&d))
        .is_some_and(|r| r.iter().map(|b| format!("{b:02x}")).collect::<String>() == sha)
}

/// Programas de Windows, por su ruta completa (para no ejecutar otro con el mismo nombre).
fn de_windows(nombre: &str) -> Command {
    let raiz = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| "C:\\Windows".into());
    let mut c = Command::new(raiz.join("System32").join(nombre));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // Sin ventana de consola
    }
    c
}

fn bajar(url: &str, destino: &Path) -> bool {
    de_windows("curl.exe")
        .args(["-sfL", "--proto", "=https", "--max-time", "600", "--max-filesize", "104857600", "-A", "Solus", "-o"])
        .arg(destino)
        .arg(url)
        .status()
        .is_ok_and(|s| s.success())
}

/// La carpeta de Solus, solo si es una instalación normal (solus.exe junto a "interfaz")
/// y no la carpeta del código: ahí instalar encima pisaría el trabajo sin guardar.
fn carpeta_instalada(exe: &Path) -> Option<PathBuf> {
    let carpeta = exe.parent()?;
    let del_codigo = carpeta.ancestors().any(|d| d.join("Cargo.toml").exists());
    (carpeta.join("interfaz").join("index.html").exists() && !del_codigo).then(|| carpeta.to_path_buf())
}

fn se_puede_instalar() -> bool {
    std::env::current_exe().ok().and_then(|e| carpeta_instalada(&e)).is_some()
}

/// Mira en GitHub (y, si toca, descarga). Se llama desde un hilo aparte.
pub fn buscar(trabajo: &Path, automaticas: bool, avisar: &dyn Fn(Aviso)) -> Option<Aviso> {
    std::fs::create_dir_all(trabajo).ok()?;
    let respuesta = trabajo.join("versiones.json");
    if !bajar(API, &respuesta) {
        return None; // Sin internet: ya se mirará mañana
    }
    let lista: Value = serde_json::from_str(&std::fs::read_to_string(&respuesta).ok()?).ok()?;
    let _ = std::fs::remove_file(&respuesta);
    let nueva = elegir(&lista, env!("CARGO_PKG_VERSION"))?;
    let disponible = Some(Aviso::Disponible(nueva.version.clone()));
    let Some((url_zip, url_ficha)) = nueva.archivos else { return disponible };
    if !automaticas || !se_puede_instalar() {
        return disponible;
    }
    let (zip, ficha) = (trabajo.join("nueva.zip"), trabajo.join(FICHA));
    if !bajar(&url_ficha, &ficha) {
        return disponible;
    }
    let Some(sha) = std::fs::read_to_string(&ficha).ok().and_then(|t| leer_ficha(&t, &nueva.version)) else {
        crate::config::registrar("actualización: la firma no es válida, se descarta");
        let _ = std::fs::remove_file(&ficha);
        return None;
    };
    if !zip_correcto(&zip, &sha) {
        avisar(Aviso::Descargando(nueva.version.clone()));
        if !(bajar(&url_zip, &zip) && zip_correcto(&zip, &sha)) {
            let _ = std::fs::remove_file(&zip);
            return disponible;
        }
    }
    std::fs::write(trabajo.join("lista.txt"), &nueva.version).ok()?;
    Some(Aviso::Lista(nueva.version))
}

fn copiar(origen: &Path, destino: &Path) -> std::io::Result<()> {
    if origen.is_dir() {
        std::fs::create_dir_all(destino)?;
        for e in std::fs::read_dir(origen)? {
            let e = e?;
            copiar(&e.path(), &destino.join(e.file_name()))?;
        }
    } else {
        std::fs::copy(origen, destino)?;
    }
    Ok(())
}

/// Cambia el programa y la interfaz por los nuevos. Si algo falla, deja todo como estaba.
/// (Windows permite renombrar un .exe que está en marcha.)
fn reemplazar(nuevo: &Path, exe: &Path) -> std::io::Result<()> {
    let carpeta = exe.parent().ok_or(std::io::ErrorKind::NotFound)?;
    let (exe_viejo, interfaz, interfaz_vieja) =
        (exe.with_extension("old"), carpeta.join("interfaz"), carpeta.join("interfaz.old"));
    if !nuevo.join("Solus.exe").is_file() || !nuevo.join("interfaz").join("index.html").is_file() {
        return Err(std::io::ErrorKind::InvalidData.into());
    }
    let _ = std::fs::remove_file(&exe_viejo);
    let _ = std::fs::remove_dir_all(&interfaz_vieja);
    std::fs::rename(exe, &exe_viejo)?;
    if let Err(e) = std::fs::rename(&interfaz, &interfaz_vieja) {
        let _ = std::fs::rename(&exe_viejo, exe);
        return Err(e);
    }
    let puesto = std::fs::copy(nuevo.join("Solus.exe"), exe).map(|_| ())
        .and_then(|_| copiar(&nuevo.join("interfaz"), &interfaz));
    if let Err(e) = puesto {
        let _ = std::fs::remove_file(exe);
        let _ = std::fs::remove_dir_all(&interfaz);
        let _ = std::fs::rename(&exe_viejo, exe);
        let _ = std::fs::rename(&interfaz_vieja, &interfaz);
        return Err(e);
    }
    // Léeme, licencia y avisos: si no se pueden copiar, no pasa nada
    for e in std::fs::read_dir(nuevo)?.flatten() {
        let ruta = e.path();
        if ruta.is_file() && ruta.extension().is_some_and(|x| x == "txt") {
            let _ = std::fs::copy(&ruta, carpeta.join(e.file_name()));
        }
    }
    Ok(())
}

/// Si hay una versión descargada, la instala mostrando una ventanita que lo dice. Normalmente al
/// cerrar Solus (`al_cerrar`); si no dio tiempo (apagón, otra ventana abierta), al abrirlo.
/// Devuelve true si se instaló.
#[cfg(windows)]
pub fn instalar_avisando(trabajo: &Path, idioma: &str, al_cerrar: bool) -> bool {
    use crate::ventana_aviso::mostrar_mientras;
    let version = std::fs::read_to_string(trabajo.join("lista.txt")).unwrap_or_default();
    let version = version.trim().to_string();
    if !es_mas_nueva(&version, env!("CARGO_PKG_VERSION")) || !se_puede_instalar() {
        return instalar_pendiente(trabajo); // Nada que instalar: sin ventana
    }
    let t = textos(idioma);
    let carpeta = trabajo.to_path_buf();
    let tarea = std::thread::spawn(move || instalar_pendiente(&carpeta));
    // Se queda al menos un par de segundos: que dé tiempo a leerla
    mostrar_mientras(&format!("{} {version}…", t[0]), t[if al_cerrar { 1 } else { 2 }],
        Duration::from_millis(2500), || tarea.is_finished());
    let bien = tarea.join().unwrap_or(false);
    if bien && al_cerrar {
        mostrar_mientras(&format!("{} {version}", t[3]), t[4], Duration::from_millis(2000), || true);
    }
    bien
}

/// [instalando, espera al cerrar, espera al abrir, hecho, detalle de hecho]
fn textos(idioma: &str) -> [&'static str; 5] {
    match idioma {
        "es" => ["Actualizando Solus a la versión", "Solo tardará un momento. No apagues el PC.", "Se abrirá solo en un momento. No apagues el PC.", "Solus se actualizó a la versión", "La próxima vez se abrirá ya actualizado."],
        "pt" => ["Atualizando o Solus para a versão", "Só vai levar um momento. Não desligue o PC.", "Ele abrirá sozinho em instantes. Não desligue o PC.", "O Solus foi atualizado para a versão", "Da próxima vez ele já abrirá atualizado."],
        "fr" => ["Mise à jour de Solus vers la version", "Cela ne prendra qu’un instant. N’éteignez pas le PC.", "Il s’ouvrira tout seul dans un instant. N’éteignez pas le PC.", "Solus a été mis à jour vers la version", "La prochaine fois, il s’ouvrira déjà à jour."],
        "de" => ["Solus wird aktualisiert auf Version", "Das dauert nur einen Moment. PC nicht ausschalten.", "Er öffnet sich gleich von selbst. PC nicht ausschalten.", "Solus wurde aktualisiert auf Version", "Beim nächsten Mal startet er schon aktualisiert."],
        "it" => ["Aggiornamento di Solus alla versione", "Ci vorrà solo un momento. Non spegnere il PC.", "Si aprirà da solo tra un momento. Non spegnere il PC.", "Solus è stato aggiornato alla versione", "La prossima volta si aprirà già aggiornato."],
        "ru" => ["Solus обновляется до версии", "Это займёт мгновение. Не выключайте ПК.", "Он сам откроется через мгновение. Не выключайте ПК.", "Solus обновлён до версии", "В следующий раз он откроется уже обновлённым."],
        _ => ["Updating Solus to version", "This will only take a moment. Don't turn off your PC.", "It will open by itself in a moment. Don't turn off your PC.", "Solus was updated to version", "Next time it will open already updated."],
    }
}

/// Instala la versión descargada. Devuelve true si se instaló.
pub fn instalar_pendiente(trabajo: &Path) -> bool {
    std::env::current_exe().is_ok_and(|exe| instalar_en(trabajo, &exe))
}

fn instalar_en(trabajo: &Path, exe: &Path) -> bool {
    let Ok(version) = std::fs::read_to_string(trabajo.join("lista.txt")) else { return false };
    let version = version.trim();
    if carpeta_instalada(exe).is_none() {
        return false;
    }
    let _ = std::fs::remove_file(trabajo.join("lista.txt")); // Un solo intento por descarga
    if !es_mas_nueva(version, env!("CARGO_PKG_VERSION")) {
        return false;
    }
    // Se comprueba otra vez justo antes de instalar, y se descomprime de cero
    let zip = trabajo.join("nueva.zip");
    let bueno = std::fs::read_to_string(trabajo.join(FICHA)).ok()
        .and_then(|t| leer_ficha(&t, version))
        .is_some_and(|sha| zip_correcto(&zip, &sha));
    let suelto = trabajo.join("suelto");
    let _ = std::fs::remove_dir_all(&suelto);
    if !bueno || std::fs::create_dir_all(&suelto).is_err()
        || !de_windows("tar.exe").arg("-xf").arg(&zip).arg("-C").arg(&suelto).status().is_ok_and(|s| s.success())
    {
        crate::config::registrar("actualización: no se pudo comprobar o descomprimir");
        return false;
    }
    let dentro = std::fs::read_dir(&suelto).ok().and_then(|d| d.flatten().map(|e| e.path()).find(|p| p.join("Solus.exe").is_file()));
    let Some(nuevo) = dentro else { return false };
    match reemplazar(&nuevo, exe) {
        Ok(()) => {
            let _ = std::fs::write(trabajo.join("instalada.txt"), version);
            crate::config::registrar(&format!("actualizado a la versión {version}"));
            true
        }
        Err(e) => {
            crate::config::registrar(&format!("actualización: no se pudo instalar ({e})"));
            false
        }
    }
}

/// Ya en marcha: borra los restos de la versión anterior y dice si hay que avisar de que se actualizó.
pub fn recoger(trabajo: &Path) -> Option<Aviso> {
    let marca = trabajo.join("instalada.txt");
    if let Some(exe) = std::env::current_exe().ok().filter(|e| carpeta_instalada(e).is_some()) {
        let _ = std::fs::remove_file(exe.with_extension("old"));
        let _ = std::fs::remove_dir_all(exe.with_file_name("interfaz.old"));
    }
    let version = std::fs::read_to_string(&marca).ok()?;
    let _ = std::fs::remove_file(&marca);
    let _ = std::fs::remove_dir_all(trabajo.join("suelto"));
    let _ = std::fs::remove_file(trabajo.join("nueva.zip"));
    (version.trim() == env!("CARGO_PKG_VERSION")).then(|| Aviso::Instalada(version.trim().to_string()))
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use serde_json::json;

    // Firmado con herramientas\firmar.ps1 sobre un archivo de prueba ("hola solus")
    const FICHA_PRUEBA: &str = "version=0.0.1\nsha256=fbe2ccefbf3474f8237b26362bd8b418d0f405ef47dd8c82273efbc60e585635\nfirma=5d4a5e3dc1ef1eb6fbdd39049395f3b6479a73a5b81ffd897bc79d7194965e721e868d1589ee95fa1b6790962004db2c11fa5892e876297ef261143ef89a8841\n";

    // Ensayo completo con un paquete firmado de verdad (se prepara a mano, fuera del proyecto):
    // SOLUS_ENSAYO=carpeta con "trabajo" (nueva.zip, la ficha y lista.txt) e "instalado"
    #[test]
    #[ignore]
    fn ensayo_de_instalacion() {
        let base = PathBuf::from(std::env::var("SOLUS_ENSAYO").unwrap());
        assert!(instalar_en(&base.join("trabajo"), &base.join("instalado").join("Solus.exe")));
    }

    // Antes de publicar: ¿la ficha firmada vale para ese zip? (como lo comprobará Solus al descargarlo)
    // SOLUS_FICHA=ruta de solus-actualizacion.txt, SOLUS_ZIP=ruta del zip, SOLUS_VERSION=0.5.1
    #[test]
    #[ignore]
    fn comprueba_un_paquete_firmado() {
        let ficha = std::fs::read_to_string(std::env::var("SOLUS_FICHA").unwrap()).unwrap();
        let version = std::env::var("SOLUS_VERSION").unwrap();
        let sha = leer_ficha(&ficha, &version).expect("la firma no vale");
        assert!(zip_correcto(Path::new(&std::env::var("SOLUS_ZIP").unwrap()), &sha), "el zip no coincide con la ficha");
    }

    // Pregunta de verdad a GitHub y comprueba la 0.5 publicada, como lo haría una 0.4 (necesita internet)
    #[test]
    #[ignore]
    fn lee_las_versiones_publicadas() {
        let t = std::env::temp_dir().join(format!("solus-api-{}", std::process::id()));
        std::fs::create_dir_all(&t).unwrap();
        assert!(bajar(API, &t.join("v.json")));
        let lista: Value = serde_json::from_str(&std::fs::read_to_string(t.join("v.json")).unwrap()).unwrap();
        let n = elegir(&lista, "0.4.0").expect("hay una versión nueva");
        let (zip, ficha) = n.archivos.expect("con zip y firma");
        assert!(bajar(&zip, &t.join("n.zip")) && bajar(&ficha, &t.join(FICHA)));
        let sha = leer_ficha(&std::fs::read_to_string(t.join(FICHA)).unwrap(), &n.version).expect("firma buena");
        assert!(zip_correcto(&t.join("n.zip"), &sha));
        let _ = std::fs::remove_dir_all(&t);
    }

    #[test]
    fn compara_versiones() {
        assert!(es_mas_nueva("v0.10.0-beta", "0.9.0"));
        assert!(!es_mas_nueva("v0.4.0-beta", "0.4.0"));
        assert!(!es_mas_nueva("v0.3.0", "0.4.0"));
        assert!(!es_mas_nueva("basura", "0.4.0"));
    }

    #[test]
    fn elige_la_mas_nueva_y_solo_de_su_sitio() {
        let archivo = |n: &str, u: &str| json!({ "name": n, "browser_download_url": u });
        let lista = json!([
            { "tag_name": "v0.5.0-beta", "assets": [archivo("Solus-0.5.0-beta.zip", &format!("{DESCARGAS}v0.5.0-beta/a.zip")), archivo(FICHA, &format!("{DESCARGAS}v0.5.0-beta/f"))] },
            { "tag_name": "v0.6.0-beta", "assets": [archivo("Solus-0.6.0-beta.zip", "https://otro.sitio/a.zip"), archivo(FICHA, &format!("{DESCARGAS}x"))] },
            { "tag_name": "v0.9.0", "draft": true, "assets": [] }
        ]);
        let n = elegir(&lista, "0.4.0").unwrap();
        assert_eq!(n.version, "0.6.0");
        assert!(n.archivos.is_none(), "un zip de otro sitio no se instala");
        assert!(elegir(&lista, "0.6.0").is_none());
    }

    #[test]
    fn solo_vale_la_firma_de_solus() {
        let sha = leer_ficha(FICHA_PRUEBA, "0.0.1").expect("la firma buena se acepta");
        assert!(leer_ficha(FICHA_PRUEBA, "0.0.2").is_none(), "otra versión no");
        assert!(leer_ficha(&FICHA_PRUEBA.replace("version=0.0.1", "version=9.0.0"), "9.0.0").is_none());
        assert!(leer_ficha(&FICHA_PRUEBA.replace("sha256=f", "sha256=e"), "0.0.1").is_none());
        let t = std::env::temp_dir().join(format!("solus-prueba-{}", std::process::id()));
        std::fs::write(&t, "hola solus").unwrap();
        assert!(zip_correcto(&t, &sha));
        std::fs::write(&t, "hola solus!").unwrap();
        assert!(!zip_correcto(&t, &sha));
        let _ = std::fs::remove_file(&t);
    }

    #[test]
    fn reemplaza_y_no_toca_la_carpeta_del_codigo() {
        let raiz = std::env::temp_dir().join(format!("solus-instala-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&raiz);
        let (vieja, nueva) = (raiz.join("instalado"), raiz.join("nuevo"));
        for (d, t) in [(&vieja, "viejo"), (&nueva, "nuevo")] {
            std::fs::create_dir_all(d.join("interfaz")).unwrap();
            std::fs::write(d.join("Solus.exe"), t).unwrap();
            std::fs::write(d.join("interfaz").join("index.html"), t).unwrap();
        }
        let exe = vieja.join("Solus.exe");
        assert!(carpeta_instalada(&exe).is_some());
        reemplazar(&nueva, &exe).unwrap();
        assert_eq!(std::fs::read_to_string(&exe).unwrap(), "nuevo");
        assert_eq!(std::fs::read_to_string(vieja.join("interfaz").join("index.html")).unwrap(), "nuevo");
        // Un paquete incompleto no cambia nada
        std::fs::remove_file(nueva.join("Solus.exe")).unwrap();
        assert!(reemplazar(&nueva, &exe).is_err());
        assert_eq!(std::fs::read_to_string(&exe).unwrap(), "nuevo");
        std::fs::write(raiz.join("Cargo.toml"), "").unwrap();
        assert!(carpeta_instalada(&exe).is_none());
        let _ = std::fs::remove_dir_all(&raiz);
    }
}
