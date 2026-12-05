//! Solus como navegador predeterminado de Windows.
//!
//! - `registrar`: anota Solus en Windows como navegador (solo para tu usuario, sin permisos de
//!   administrador). Windows no deja que un programa se ponga solo como predeterminado: tras
//!   registrarlo se abre Configuración y lo eliges tú.
//! - Enlaces de otros programas: Windows abre `solus.exe --url "dirección"`. Si ya hay un Solus
//!   abierto, el nuevo deja la dirección en un buzón, avisa al abierto y se cierra; el abierto la
//!   abre en una pestaña nueva. El aviso es un "evento" de Windows: el Solus abierto lo espera
//!   dormido, sin gastar nada.

use std::path::PathBuf;
use std::time::{Duration, Instant};

const PROGID: &str = "SolusHTML";
const CLIENTE: &str = r"Software\Clients\StartMenuInternet\Solus";

fn buzon() -> PathBuf {
    crate::config::carpeta_datos().with_file_name("enlaces")
}

/// La dirección que llegó al abrir Solus (de un enlace de otro programa o un archivo .html).
pub fn url_de_argumentos() -> Option<String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let crudo = match args.iter().position(|a| a == "--url") {
        Some(i) => args.get(i + 1)?.clone(),
        None => args.into_iter().find(|a| !a.starts_with("--"))?,
    };
    normalizar(crudo.trim())
}

fn normalizar(crudo: &str) -> Option<String> {
    let minus = crudo.to_ascii_lowercase();
    if minus.starts_with("http://") || minus.starts_with("https://") {
        return Some(crudo.to_string());
    }
    if minus.starts_with("file:///") {
        return Some(crudo.to_string());
    }
    // Un archivo de tu PC (por ejemplo un .html al que le diste doble clic)
    let ruta = std::path::Path::new(crudo);
    if ruta.is_absolute() && ruta.exists() {
        let mut url = String::from("file:///");
        for c in crudo.replace('\\', "/").chars() {
            match c {
                ' ' => url.push_str("%20"),
                '#' => url.push_str("%23"),
                '%' => url.push_str("%25"),
                '?' => url.push_str("%3F"),
                _ => url.push(c),
            }
        }
        return Some(url);
    }
    None
}

#[cfg(windows)]
mod win {
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, KEY_READ, REG_SZ, RRF_RT_REG_SZ, RegGetValueW, RegSetKeyValueW,
    };
    use windows::Win32::System::Threading::{
        CreateEventW, EVENT_MODIFY_STATE, INFINITE, OpenEventW, SetEvent, WaitForSingleObject,
    };
    use windows::Win32::UI::Shell::{SHCNE_ASSOCCHANGED, SHCNF_IDLIST, SHChangeNotify};
    use windows::Win32::UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow};
    use windows::core::{HSTRING, PCWSTR, w};

    const EVENTO: PCWSTR = w!("Local\\Solus-enlace-nuevo");

    pub fn avisar() -> bool {
        unsafe {
            let Ok(ev) = OpenEventW(EVENT_MODIFY_STATE, false, EVENTO) else { return false };
            // Deja que el Solus abierto se ponga delante (Windows solo se lo permite si alguien le da paso)
            let _ = AllowSetForegroundWindow(ASFW_ANY);
            let bien = SetEvent(ev).is_ok();
            let _ = CloseHandle(ev);
            bien
        }
    }

    pub fn esperar_avisos(mut cada_aviso: impl FnMut() + Send + 'static) {
        let ev: HANDLE = match unsafe { CreateEventW(None, false, false, EVENTO) } {
            Ok(e) => e,
            Err(_) => return,
        };
        let ev = ev.0 as isize; // (para poder pasarlo al hilo)
        std::thread::spawn(move || loop {
            let r = unsafe { WaitForSingleObject(HANDLE(ev as _), INFINITE) };
            if r.0 != 0 {
                return;
            }
            cada_aviso();
        });
    }

    pub fn poner(clave: &str, nombre: Option<&str>, valor: &str) -> bool {
        let datos: Vec<u16> = valor.encode_utf16().chain(Some(0)).collect();
        let nombre = nombre.map(HSTRING::from);
        unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                &HSTRING::from(clave),
                nombre.as_ref().map(|n| PCWSTR(n.as_ptr())).unwrap_or(PCWSTR::null()),
                REG_SZ.0,
                Some(datos.as_ptr() as *const _),
                (datos.len() * 2) as u32,
            )
            .is_ok()
        }
    }

    pub fn leer(clave: &str, nombre: Option<&str>) -> Option<String> {
        let nombre = nombre.map(HSTRING::from);
        let mut buf = vec![0u16; 1024];
        let mut tam = (buf.len() * 2) as u32;
        let _ = KEY_READ; // (solo lectura)
        let r = unsafe {
            RegGetValueW(
                HKEY(HKEY_CURRENT_USER.0),
                &HSTRING::from(clave),
                nombre.as_ref().map(|n| PCWSTR(n.as_ptr())).unwrap_or(PCWSTR::null()),
                RRF_RT_REG_SZ,
                None,
                Some(buf.as_mut_ptr() as *mut _),
                Some(&mut tam),
            )
        };
        if r.is_err() {
            return None;
        }
        let n = (tam as usize / 2).saturating_sub(1);
        Some(String::from_utf16_lossy(&buf[..n.min(buf.len())]))
    }

    pub fn avisar_cambio() {
        unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
    }
}

/// Si hay un Solus abierto, le pasa la dirección y devuelve `true` (este Solus debe cerrarse).
/// Si nadie la recoge en 3 segundos, devuelve `false` y este Solus la abre él mismo.
pub fn enviar_a_abierta(url: &str) -> bool {
    #[cfg(windows)]
    {
        let carpeta = buzon();
        if std::fs::create_dir_all(&carpeta).is_err() {
            return false;
        }
        let nombre = format!("{}-{}.txt", std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0));
        let archivo = carpeta.join(nombre);
        if std::fs::write(&archivo, url).is_err() {
            return false;
        }
        if !win::avisar() {
            let _ = std::fs::remove_file(&archivo);
            return false;
        }
        let inicio = Instant::now();
        while inicio.elapsed() < Duration::from_secs(3) {
            if !archivo.exists() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        // Nadie la recogió (el otro Solus se estaba cerrando): la abre este
        std::fs::remove_file(&archivo).is_err()
    }
    #[cfg(not(windows))]
    {
        let _ = url;
        false
    }
}

/// El Solus abierto: espera direcciones de otros Solus (dormido, sin gastar).
pub fn escuchar(llega: impl Fn(String) + Send + 'static) {
    #[cfg(windows)]
    win::esperar_avisos(move || {
        let Ok(lista) = std::fs::read_dir(buzon()) else { return };
        let mut archivos: Vec<_> = lista.flatten().map(|e| e.path()).collect();
        archivos.sort();
        for ruta in archivos {
            let texto = std::fs::read_to_string(&ruta).unwrap_or_default();
            // Si no se deja borrar, otro Solus abierto ya la está recogiendo
            if std::fs::remove_file(&ruta).is_ok() {
                if let Some(url) = normalizar(texto.trim()) {
                    llega(url);
                }
            }
        }
    });
    #[cfg(not(windows))]
    let _ = llega;
}

fn exe() -> String {
    std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default()
}

/// Anota Solus en Windows como navegador (para tu usuario). Devuelve si salió bien.
pub fn registrar() -> bool {
    #[cfg(windows)]
    {
        let exe = exe();
        if exe.is_empty() {
            return false;
        }
        let icono = format!("{exe},0");
        let abrir = format!("\"{exe}\" --url \"%1\"");
        let clases = format!(r"Software\Classes\{PROGID}");
        let cap = format!(r"{CLIENTE}\Capabilities");
        let mut bien = true;
        let mut p = |c: &str, n: Option<&str>, v: &str| bien &= win::poner(c, n, v);
        // Tipo de documento "página de Solus"
        p(&clases, None, "Solus HTML Document");
        p(&clases, Some("FriendlyTypeName"), "Solus HTML Document");
        p(&format!(r"{clases}\DefaultIcon"), None, &icono);
        p(&format!(r"{clases}\Application"), Some("ApplicationName"), "Solus");
        p(&format!(r"{clases}\Application"), Some("ApplicationIcon"), &icono);
        p(&format!(r"{clases}\shell\open\command"), None, &abrir);
        // El navegador en sí
        p(CLIENTE, None, "Solus");
        p(&format!(r"{CLIENTE}\DefaultIcon"), None, &icono);
        p(&format!(r"{CLIENTE}\shell\open\command"), None, &format!("\"{exe}\""));
        p(&cap, Some("ApplicationName"), "Solus");
        p(&cap, Some("ApplicationDescription"), "Solus, a private browser");
        p(&cap, Some("ApplicationIcon"), &icono);
        p(&format!(r"{cap}\StartMenu"), Some("StartMenuInternet"), "Solus");
        for esquema in ["http", "https"] {
            p(&format!(r"{cap}\URLAssociations"), Some(esquema), PROGID);
        }
        for ext in [".htm", ".html", ".xhtml", ".shtml"] {
            p(&format!(r"{cap}\FileAssociations"), Some(ext), PROGID);
            p(&format!(r"Software\Classes\{ext}\OpenWithProgids"), Some(PROGID), "");
        }
        p(r"Software\RegisteredApplications", Some("Solus"), &cap);
        win::avisar_cambio();
        bien
    }
    #[cfg(not(windows))]
    false
}

/// Solus está anotado en Windows como navegador (con la ubicación actual del programa).
pub fn registrado() -> bool {
    #[cfg(windows)]
    {
        let esperado = format!("\"{}\" --url \"%1\"", exe());
        win::leer(&format!(r"Software\Classes\{PROGID}\shell\open\command"), None).as_deref() == Some(esperado.as_str())
    }
    #[cfg(not(windows))]
    false
}

/// Alguna vez se registró (aunque el programa se haya movido de carpeta desde entonces).
pub fn registrado_alguna_vez() -> bool {
    #[cfg(windows)]
    {
        win::leer(r"Software\RegisteredApplications", Some("Solus")).is_some()
    }
    #[cfg(not(windows))]
    false
}

/// Windows ya abre las webs con Solus.
pub fn es_predeterminado() -> bool {
    #[cfg(windows)]
    {
        let clave = r"Software\Microsoft\Windows\Shell\Associations\UrlAssociations\https\UserChoice";
        win::leer(clave, Some("ProgId")).as_deref() == Some(PROGID)
    }
    #[cfg(not(windows))]
    false
}

/// Abre la página de Windows donde eliges el navegador predeterminado.
pub fn abrir_ajustes_windows() {
    let _ = std::process::Command::new("explorer.exe").arg("ms-settings:defaultapps").spawn();
}
