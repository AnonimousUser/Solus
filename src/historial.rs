// =====================================================================
//  HISTORIAL DE NAVEGACIÓN
//  - Solo en tu PC, nunca se comparte.
//  - Escondido: carpeta y nombre que no delatan qué es, formato propio.
//  - Cifrado con Windows (atado a tu usuario): copiado a otro lado es basura.
//  - Lo que lleva 15 días sin visitarse se borra solo.
// =====================================================================
use serde_json::{Value, json};
use std::path::PathBuf;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

const MAXIMO: usize = 5000;
const CABECERA: &[u8] = b"SLX1";

pub struct Entrada {
    pub url: String,
    pub titulo: String,
    pub visto: u64, // segundos desde 1970
}

pub struct Historial {
    entradas: Vec<Entrada>,
    ruta: PathBuf,
    sucio: bool,
    ultimo_guardado: Instant,
    pub activo: bool,
    dias: u64,
}

fn ahora() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Ruta poco obvia: parece un trozo de caché del motor.
fn ruta_escondida() -> PathBuf {
    crate::config::carpeta_datos().join("EBWebView").join("x64").join("c4").join("0f3a.bin")
}

impl Historial {
    pub fn cargar(cfg: &Value) -> Self {
        let mut h = Historial {
            entradas: Vec::new(),
            ruta: ruta_escondida(),
            sucio: false,
            ultimo_guardado: Instant::now(),
            activo: cfg["historial"]["guardar"].as_bool().unwrap_or(true),
            dias: cfg["historial"]["dias"].as_u64().unwrap_or(15).max(1),
        };
        if let Some(datos) = std::fs::read(&h.ruta).ok().and_then(|b| descifrar(&b)) {
            if let Ok(Value::Array(lista)) = serde_json::from_slice::<Value>(&datos) {
                h.entradas = lista
                    .iter()
                    .filter_map(|e| {
                        Some(Entrada {
                            url: e["u"].as_str()?.to_string(),
                            titulo: e["t"].as_str().unwrap_or("").to_string(),
                            visto: e["v"].as_u64()?,
                        })
                    })
                    .collect();
            }
        }
        h.purgar();
        h
    }

    pub fn configurar(&mut self, cfg: &Value) {
        self.activo = cfg["historial"]["guardar"].as_bool().unwrap_or(true);
        self.dias = cfg["historial"]["dias"].as_u64().unwrap_or(15).max(1);
        self.purgar();
    }

    /// Borra lo que lleva más de N días sin visitarse.
    fn purgar(&mut self) {
        let limite = ahora().saturating_sub(self.dias * 86400);
        let antes = self.entradas.len();
        self.entradas.retain(|e| e.visto >= limite);
        self.entradas.truncate(MAXIMO);
        if self.entradas.len() != antes {
            self.sucio = true;
        }
    }

    pub fn visitar(&mut self, url: &str, titulo: &str) {
        if !self.activo || !(url.starts_with("http://") || url.starts_with("https://")) {
            return;
        }
        let titulo = if titulo.is_empty() {
            self.entradas.iter().find(|e| e.url == url).map(|e| e.titulo.clone()).unwrap_or_default()
        } else {
            titulo.to_string()
        };
        self.entradas.retain(|e| e.url != url);
        self.entradas.insert(0, Entrada { url: url.to_string(), titulo, visto: ahora() });
        self.entradas.truncate(MAXIMO);
        self.sucio = true;
        self.guardar_si_toca();
    }

    pub fn poner_titulo(&mut self, url: &str, titulo: &str) {
        if let Some(e) = self.entradas.iter_mut().find(|e| e.url == url) {
            if e.titulo != titulo {
                e.titulo = titulo.to_string();
                self.sucio = true;
            }
        }
    }

    pub fn borrar(&mut self, url: &str) {
        self.entradas.retain(|e| e.url != url);
        self.sucio = true;
        self.guardar();
    }

    pub fn vaciar(&mut self) {
        self.entradas.clear();
        self.sucio = true;
        self.guardar();
    }

    pub fn lista(&self, maximo: usize) -> Vec<Value> {
        self.entradas
            .iter()
            .take(maximo)
            .map(|e| json!({ "url": e.url, "titulo": e.titulo, "visto": e.visto }))
            .collect()
    }

    fn guardar_si_toca(&mut self) {
        if self.ultimo_guardado.elapsed().as_secs() >= 5 {
            self.guardar();
        }
    }

    pub fn guardar(&mut self) {
        if !self.sucio {
            return;
        }
        let lista: Vec<Value> = self.entradas.iter().map(|e| json!({ "u": e.url, "t": e.titulo, "v": e.visto })).collect();
        let Ok(plano) = serde_json::to_vec(&lista) else { return };
        let Some(cifrado) = cifrar(&plano) else { return };
        if let Some(carpeta) = self.ruta.parent() {
            let _ = std::fs::create_dir_all(carpeta);
        }
        let temporal = self.ruta.with_extension("tmp");
        if std::fs::write(&temporal, cifrado).is_ok() && std::fs::rename(&temporal, &self.ruta).is_ok() {
            self.sucio = false;
            self.ultimo_guardado = Instant::now();
        }
    }
}

// ---------- Cifrado con Windows (DPAPI): la llave va atada a tu usuario ----------

#[cfg(windows)]
pub fn cifrar(datos: &[u8]) -> Option<Vec<u8>> {
    crate::motor::dpapi(datos, true).map(|c| [CABECERA, &c].concat())
}

#[cfg(windows)]
pub fn descifrar(datos: &[u8]) -> Option<Vec<u8>> {
    crate::motor::dpapi(datos.strip_prefix(CABECERA)?, false)
}

// En otros sistemas (solo para pruebas) se guarda sin cifrar
#[cfg(not(windows))]
pub fn cifrar(datos: &[u8]) -> Option<Vec<u8>> {
    Some([CABECERA, datos].concat())
}

#[cfg(not(windows))]
pub fn descifrar(datos: &[u8]) -> Option<Vec<u8>> {
    datos.strip_prefix(CABECERA).map(|d| d.to_vec())
}
