// =====================================================================
//  PROTECCIÓN CONTRA WEBS PELIGROSAS (estafas, phishing, virus)
//  - Listas públicas, comprobadas EN TU PC: nadie sabe qué webs visitas.
//      · HaGeZi "Threat Intelligence Feeds" (versión media): malware, estafas, phishing.
//      · Phishing Army: webs que imitan bancos, Google, etc. (se renueva cada 4 h).
//  - Se actualizan solas cada 4 horas en segundo plano (y al abrir Solus si toca).
//  - Ligero: de cada web solo se guarda una "huella" de 8 bytes (≈ 4 MB en total).
//  - Si falla la descarga, se sigue usando la última lista buena.
// =====================================================================
use std::path::{Path, PathBuf};
use std::sync::{Mutex, RwLock};
use std::time::{Duration, SystemTime};

const LISTAS: &[(&str, &str)] = &[
    ("peligro-hagezi-tif", "https://raw.githubusercontent.com/hagezi/dns-blocklists/main/wildcard/tif.medium-onlydomains.txt"),
    ("peligro-phishing-army", "https://phishing.army/download/phishing_army_blocklist.txt"),
];
/// Cada cuánto se renuevan (las webs de estafa aparecen y desaparecen en horas)
pub const CADA: Duration = Duration::from_secs(4 * 3600);

#[derive(Default)]
pub struct Peligro {
    huellas: RwLock<Vec<u64>>,          // Ordenadas, para buscar rápido
    actualizada: Mutex<Option<SystemTime>>, // Fecha de la lista más vieja que se cargó
}

/// Huella de un nombre de web (FNV-1a de 64 bits). Dos webs distintas casi nunca coinciden.
fn huella(web: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in web.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

/// Descarga una lista si no existe o tiene más de 4 horas (sin ventana de consola).
fn descargar_si_toca(archivo: &Path, url: &str) {
    let vieja = std::fs::metadata(archivo)
        .and_then(|m| m.modified())
        .map(|t| SystemTime::now().duration_since(t).unwrap_or_default() > CADA)
        .unwrap_or(true);
    if !vieja {
        return;
    }
    if let Some(c) = archivo.parent() {
        let _ = std::fs::create_dir_all(c);
    }
    let temporal = archivo.with_extension("descarga");
    let mut cmd = std::process::Command::new("curl");
    cmd.args(["-sfL", "--max-time", "180", "-o"]).arg(&temporal).arg(url);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    // Solo se cambia la lista si la nueva llegó entera y tiene contenido
    if cmd.status().is_ok_and(|s| s.success()) && std::fs::metadata(&temporal).is_ok_and(|m| m.len() > 1000) {
        let _ = std::fs::rename(&temporal, archivo);
    } else {
        let _ = std::fs::remove_file(&temporal);
    }
}

impl Peligro {
    /// Carga las listas y las renueva si toca. Se llama desde un hilo aparte.
    /// Primero carga al momento las que ya hay en el disco (así protege desde el primer segundo,
    /// aunque estén algo viejas), y después descarga las nuevas y las vuelve a cargar.
    pub fn cargar(&self, carpeta: PathBuf) {
        let hay_en_disco = LISTAS.iter().any(|(n, _)| carpeta.join(format!("{n}.txt")).exists());
        if hay_en_disco && self.estado().0 == 0 {
            self.leer(&carpeta);
        }
        let antes: Vec<Option<SystemTime>> = LISTAS.iter()
            .map(|(n, _)| std::fs::metadata(carpeta.join(format!("{n}.txt"))).and_then(|m| m.modified()).ok())
            .collect();
        for (nombre, url) in LISTAS {
            descargar_si_toca(&carpeta.join(format!("{nombre}.txt")), url);
        }
        let despues: Vec<Option<SystemTime>> = LISTAS.iter()
            .map(|(n, _)| std::fs::metadata(carpeta.join(format!("{n}.txt"))).and_then(|m| m.modified()).ok())
            .collect();
        if antes != despues || self.estado().0 == 0 {
            self.leer(&carpeta); // Llegó algo nuevo (o no había nada cargado)
        }
    }

    /// Lee las listas del disco y las pone en uso.
    fn leer(&self, carpeta: &Path) {
        let mut huellas = Vec::new();
        let mut mas_vieja: Option<SystemTime> = None;
        for (nombre, _) in LISTAS {
            let archivo = carpeta.join(format!("{nombre}.txt"));
            let Ok(texto) = std::fs::read_to_string(&archivo) else { continue };
            if let Ok(t) = std::fs::metadata(&archivo).and_then(|m| m.modified()) {
                mas_vieja = Some(mas_vieja.map_or(t, |v| v.min(t)));
            }
            for linea in texto.lines() {
                let l = linea.trim();
                if l.is_empty() || l.starts_with('#') || l.starts_with('!') {
                    continue;
                }
                // "0.0.0.0 web.com", "*.web.com" o "web.com": nos quedamos con la web
                let web = l.rsplit(' ').next().unwrap_or(l).trim_start_matches("*.").trim_end_matches('.').to_lowercase();
                if web.contains('.') {
                    huellas.push(huella(&web));
                }
            }
        }
        if huellas.is_empty() {
            return; // Sin listas (sin internet la primera vez): se queda como estaba
        }
        huellas.sort_unstable();
        huellas.dedup();
        huellas.shrink_to_fit();
        let n = huellas.len();
        if let Ok(mut h) = self.huellas.write() {
            *h = huellas;
        }
        if let Ok(mut a) = self.actualizada.lock() {
            *a = mas_vieja;
        }
        crate::config::registrar(&format!("webs peligrosas: lista con {n} webs"));
    }

    /// ¿Esta web (o una de sus webs "madre": login.banco-falso.com → banco-falso.com) está en la lista?
    pub fn es_peligrosa(&self, host: &str) -> bool {
        let Ok(h) = self.huellas.read() else { return false };
        if h.is_empty() {
            return false;
        }
        let host = host.trim_end_matches('.').to_lowercase();
        let mut resto = host.as_str();
        loop {
            if h.binary_search(&huella(resto)).is_ok() {
                return true;
            }
            match resto.split_once('.') {
                Some((_, padre)) if padre.contains('.') => resto = padre,
                _ => return false,
            }
        }
    }

    /// Cuántas webs tiene la lista y hace cuántos segundos se actualizó.
    pub fn estado(&self) -> (usize, Option<u64>) {
        let n = self.huellas.read().map(|h| h.len()).unwrap_or(0);
        let hace = self.actualizada.lock().ok().and_then(|a| *a)
            .and_then(|t| SystemTime::now().duration_since(t).ok()).map(|d| d.as_secs());
        (n, hace)
    }

    /// Vacía la lista (protección apagada): libera la memoria.
    pub fn vaciar(&self) {
        if let Ok(mut h) = self.huellas.write() {
            *h = Vec::new();
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn webs_y_sus_subdominios() {
        let p = Peligro::default();
        if let Ok(mut h) = p.huellas.write() {
            *h = vec![huella("banco-falso.com"), huella("estafa.example.org")];
            h.sort_unstable();
        }
        assert!(p.es_peligrosa("banco-falso.com"));
        assert!(p.es_peligrosa("login.banco-falso.com"));
        assert!(p.es_peligrosa("WWW.Banco-Falso.com."));
        assert!(p.es_peligrosa("a.b.estafa.example.org"));
        assert!(!p.es_peligrosa("example.org"));
        assert!(!p.es_peligrosa("banco.com"));
        assert!(!p.es_peligrosa("com"));
    }
}
