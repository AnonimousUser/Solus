// =====================================================================
//  PESTAÑAS DE ANTES ("Abrir con las pestañas de antes", menú ⋯ — apagado por defecto)
//  - Guarda qué pestañas tenías abiertas (dirección, título, cuenta) y cuál estabas viendo.
//  - Cifrado con tu usuario de Windows, como el historial. Nunca en ventanas privadas.
//  - Al apagar la opción, el archivo se borra.
// =====================================================================
use serde_json::{Value, json};
use std::path::PathBuf;

pub struct Guardada {
    pub url: String,
    pub titulo: String,
    pub cuenta: Option<String>,
}

fn ruta() -> PathBuf {
    crate::config::carpeta_config().join("sesion.bin")
}

/// Guarda las pestañas (solo las que tienen una web) y cuál era la activa.
pub fn guardar(pestanas: &[Guardada], activa: usize) {
    let lista: Vec<Value> = pestanas
        .iter()
        .map(|p| json!({ "u": p.url, "t": p.titulo.chars().take(200).collect::<String>(), "c": p.cuenta }))
        .collect();
    let datos = json!({ "pestanas": lista, "activa": activa }).to_string();
    let Some(cifrado) = crate::historial::cifrar(datos.as_bytes()) else { return };
    let temporal = ruta().with_extension("tmp");
    if std::fs::write(&temporal, cifrado).is_ok() {
        let _ = std::fs::rename(&temporal, ruta());
    }
}

/// Las pestañas de la última vez (y cuál era la activa), si hay.
pub fn cargar() -> Option<(Vec<Guardada>, usize)> {
    let datos = std::fs::read(ruta()).ok().and_then(|b| crate::historial::descifrar(&b))?;
    let v: Value = serde_json::from_slice(&datos).ok()?;
    let pestanas: Vec<Guardada> = v["pestanas"]
        .as_array()?
        .iter()
        .filter_map(|p| {
            let url = p["u"].as_str()?.to_string();
            (url.starts_with("https://") || url.starts_with("http://")).then(|| Guardada {
                url,
                titulo: p["t"].as_str().unwrap_or("").to_string(),
                cuenta: p["c"].as_str().map(String::from),
            })
        })
        .collect();
    if pestanas.is_empty() {
        return None;
    }
    let activa = v["activa"].as_u64().unwrap_or(0) as usize;
    let activa = activa.min(pestanas.len() - 1);
    Some((pestanas, activa))
}

pub fn borrar() {
    let _ = std::fs::remove_file(ruta());
}
