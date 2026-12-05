// =====================================================================
//  PINBOARDS: tableros con notas e imágenes
//  - Varios tableros con nombre. Cada uno guarda notas (texto) e imágenes.
//  - Todo cifrado con tu usuario de Windows (como el historial) y solo en tu PC:
//      %APPDATA%\Solus\pinboards\tableros.bin   (los tableros y sus notas)
//      %APPDATA%\Solus\pinboards\img-XXXX.bin   (cada imagen, cifrada)
//  - Nada funciona en segundo plano: se lee al abrir un tablero y se guarda al cambiar algo.
// =====================================================================
use serde_json::{json, Value};
use std::path::PathBuf;

/// Una imagen no puede pasar de esto (evita llenar el disco por error)
pub const MAX_IMAGEN: usize = 15 * 1024 * 1024;
/// Colores de las notas (el primero es el de siempre)
pub const COLORES: &[&str] = &["amarillo", "rosa", "verde", "azul", "morado", "gris"];
const TIPOS_IMAGEN: &[&str] = &["image/png", "image/jpeg", "image/gif", "image/webp", "image/bmp", "image/avif"];

pub fn carpeta() -> PathBuf {
    crate::config::carpeta_config().join("pinboards")
}

fn ruta() -> PathBuf {
    carpeta().join("tableros.bin")
}

/// Identificador corto y único (hora en microsegundos en base 36)
fn nuevo_id() -> String {
    let mut n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_micros()).unwrap_or(0);
    let mut s = String::new();
    while n > 0 {
        let d = (n % 36) as u32;
        s.insert(0, std::char::from_digit(d, 36).unwrap_or('0'));
        n /= 36;
    }
    s
}

fn ahora() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Solo letras y números (los ids y nombres de archivo que llegan de una página)
pub fn id_valido(id: &str) -> bool {
    !id.is_empty() && id.len() <= 40 && id.chars().all(|c| c.is_ascii_alphanumeric())
}

pub struct Pinboards {
    datos: Value, // { "tableros": [ { id, nombre, color, creado, items: [ ... ] } ] }
}

impl Pinboards {
    pub fn cargar() -> Self {
        let datos = std::fs::read(ruta())
            .ok()
            .and_then(|b| crate::historial::descifrar(&b))
            .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
            .filter(|v| v["tableros"].is_array())
            .unwrap_or_else(|| json!({ "tableros": [] }));
        Pinboards { datos }
    }

    fn guardar(&self) {
        let _ = std::fs::create_dir_all(carpeta());
        if let Some(cifrado) = serde_json::to_vec(&self.datos).ok().and_then(|b| crate::historial::cifrar(&b)) {
            let temporal = ruta().with_extension("tmp");
            if std::fs::write(&temporal, cifrado).is_ok() {
                let _ = std::fs::rename(&temporal, ruta());
            }
        }
    }

    fn tableros_mut(&mut self) -> &mut Vec<Value> {
        if !self.datos["tableros"].is_array() {
            self.datos["tableros"] = json!([]);
        }
        self.datos["tableros"].as_array_mut().expect("es una lista")
    }

    fn tablero_mut(&mut self, id: &str) -> Option<&mut Value> {
        self.tableros_mut().iter_mut().find(|t| t["id"] == id)
    }

    /// Resumen para la lupa: id, nombre, color y cuántas cosas tiene (sin el contenido)
    pub fn resumen(&self) -> Value {
        let lista: Vec<Value> = self.datos["tableros"].as_array().map(|l| l.iter().map(|t| json!({
            "id": t["id"], "nombre": t["nombre"], "color": t["color"],
            "notas": t["items"].as_array().map_or(0, |i| i.iter().filter(|x| x["tipo"] == "nota").count()),
            "imagenes": t["items"].as_array().map_or(0, |i| i.iter().filter(|x| x["tipo"] == "imagen").count()),
        })).collect()).unwrap_or_default();
        json!(lista)
    }

    /// Un tablero entero (para su página)
    pub fn tablero(&self, id: &str) -> Option<Value> {
        self.datos["tableros"].as_array()?.iter().find(|t| t["id"] == id).cloned()
    }

    pub fn crear(&mut self, nombre: &str, color: &str) -> String {
        let id = nuevo_id();
        let nombre = limpiar_nombre(nombre);
        let color = if COLORES.contains(&color) { color } else { "amarillo" };
        self.tableros_mut().push(json!({ "id": id, "nombre": nombre, "color": color, "creado": ahora(), "items": [] }));
        self.guardar();
        id
    }

    pub fn renombrar(&mut self, id: &str, nombre: &str) {
        let nombre = limpiar_nombre(nombre);
        if let Some(t) = self.tablero_mut(id) {
            t["nombre"] = json!(nombre);
            self.guardar();
        }
    }

    pub fn color_tablero(&mut self, id: &str, color: &str) {
        if !COLORES.contains(&color) {
            return;
        }
        if let Some(t) = self.tablero_mut(id) {
            t["color"] = json!(color);
            self.guardar();
        }
    }

    /// Borra el tablero y sus imágenes del disco
    pub fn borrar(&mut self, id: &str) {
        let Some(i) = self.datos["tableros"].as_array().and_then(|l| l.iter().position(|t| t["id"] == id)) else { return };
        let t = self.tableros_mut().remove(i);
        for item in t["items"].as_array().cloned().unwrap_or_default() {
            for a in archivos_de(&item) {
                let _ = std::fs::remove_file(carpeta().join(format!("img-{a}.bin")));
            }
        }
        self.guardar();
    }

    /// Nota nueva al principio del tablero
    pub fn nota(&mut self, tablero: &str, texto: &str, color: &str) -> Option<Value> {
        let color = if COLORES.contains(&color) { color } else { "amarillo" };
        let item = json!({ "id": nuevo_id(), "tipo": "nota", "texto": limpiar_texto(texto), "color": color, "creado": ahora() });
        let t = self.tablero_mut(tablero)?;
        t["items"].as_array_mut()?.insert(0, item.clone());
        self.guardar();
        Some(item)
    }

    pub fn editar_nota(&mut self, tablero: &str, item: &str, texto: Option<&str>, color: Option<&str>, bloques: Option<&Value>) {
        let Some(t) = self.tablero_mut(tablero) else { return };
        let Some(n) = t["items"].as_array_mut().and_then(|l| l.iter_mut().find(|x| x["id"] == item && x["tipo"] == "nota")) else { return };
        if let Some(texto) = texto {
            n["texto"] = json!(limpiar_texto(texto));
        }
        // La nota como documento: [{ "t": "texto", "v": "..." }, { "t": "imagen", "archivo": "..." }, ...]
        // Solo se aceptan esas dos formas, y solo imágenes que pertenecen a esta nota.
        if let Some(lista) = bloques.and_then(|b| b.as_array()) {
            let mut limpios = Vec::new();
            let mut todo_texto = String::new();
            for b in lista.iter().take(2000) {
                match b["t"].as_str() {
                    Some("texto") => {
                        let v = limpiar_texto(b["v"].as_str().unwrap_or(""));
                        todo_texto.push_str(&v);
                        limpios.push(json!({ "t": "texto", "v": v }));
                    }
                    Some("imagen") => {
                        let a = b["archivo"].as_str().unwrap_or("");
                        if id_valido(a) && n["adjuntos"].get(a).is_some() {
                            limpios.push(json!({ "t": "imagen", "archivo": a }));
                        }
                    }
                    _ => {}
                }
            }
            n["bloques"] = json!(limpios);
            n["texto"] = json!(todo_texto.chars().take(5000).collect::<String>());
        }
        if let Some(c) = color.filter(|c| COLORES.contains(c)) {
            n["color"] = json!(c);
        }
        self.guardar();
    }

    /// Imagen nueva (ya en bytes). Se guarda cifrada en su propio archivo.
    pub fn imagen(&mut self, tablero: &str, bytes: &[u8], tipo: &str, nombre: &str) -> Option<Value> {
        if bytes.is_empty() || bytes.len() > MAX_IMAGEN || !TIPOS_IMAGEN.contains(&tipo) {
            return None;
        }
        self.tablero(tablero)?;
        let archivo = nuevo_id();
        let cifrado = crate::historial::cifrar(bytes)?;
        let _ = std::fs::create_dir_all(carpeta());
        std::fs::write(carpeta().join(format!("img-{archivo}.bin")), cifrado).ok()?;
        let item = json!({ "id": nuevo_id(), "tipo": "imagen", "archivo": archivo, "mime": tipo,
            "nombre": limpiar_nombre(nombre), "creado": ahora() });
        let t = self.tablero_mut(tablero)?;
        t["items"].as_array_mut()?.insert(0, item.clone());
        self.guardar();
        Some(item)
    }

    /// Imagen pegada dentro de una nota: se guarda cifrada y queda "adjunta" a esa nota.
    pub fn adjuntar(&mut self, tablero: &str, item: &str, bytes: &[u8], tipo: &str) -> Option<String> {
        if bytes.is_empty() || bytes.len() > MAX_IMAGEN || !TIPOS_IMAGEN.contains(&tipo) {
            return None;
        }
        let archivo = nuevo_id();
        let cifrado = crate::historial::cifrar(bytes)?;
        {
            let t = self.tablero_mut(tablero)?;
            let n = t["items"].as_array_mut()?.iter_mut().find(|x| x["id"] == item && x["tipo"] == "nota")?;
            let _ = std::fs::create_dir_all(carpeta());
            std::fs::write(carpeta().join(format!("img-{archivo}.bin")), cifrado).ok()?;
            if !n["adjuntos"].is_object() {
                n["adjuntos"] = json!({});
            }
            n["adjuntos"][&archivo] = json!(tipo);
        }
        self.guardar();
        Some(archivo)
    }

    /// Al cerrar una nota: se borran del disco las imágenes que ya no están en ella
    pub fn podar(&mut self, tablero: &str, item: &str) {
        let Some(t) = self.tablero_mut(tablero) else { return };
        let Some(n) = t["items"].as_array_mut().and_then(|l| l.iter_mut().find(|x| x["id"] == item)) else { return };
        let usados: Vec<String> = n["bloques"].as_array().map(|l| l.iter().filter_map(|b| b["archivo"].as_str().map(String::from)).collect()).unwrap_or_default();
        let Some(adj) = n["adjuntos"].as_object_mut() else { return };
        let sobran: Vec<String> = adj.keys().filter(|k| !usados.contains(k)).cloned().collect();
        if sobran.is_empty() {
            return;
        }
        for a in &sobran {
            adj.remove(a);
            if id_valido(a) {
                let _ = std::fs::remove_file(carpeta().join(format!("img-{a}.bin")));
            }
        }
        self.guardar();
    }

    pub fn borrar_item(&mut self, tablero: &str, item: &str) {
        let Some(t) = self.tablero_mut(tablero) else { return };
        let Some(lista) = t["items"].as_array_mut() else { return };
        let Some(i) = lista.iter().position(|x| x["id"] == item) else { return };
        let quitado = lista.remove(i);
        for a in archivos_de(&quitado) {
            let _ = std::fs::remove_file(carpeta().join(format!("img-{a}.bin")));
        }
        self.guardar();
    }

    /// Nuevo orden de las cosas del tablero (lista de ids). Lo que no venga se queda al final.
    pub fn ordenar(&mut self, tablero: &str, orden: &[String]) {
        let Some(t) = self.tablero_mut(tablero) else { return };
        let Some(lista) = t["items"].as_array_mut() else { return };
        let mut nueva: Vec<Value> = orden.iter().filter_map(|id| lista.iter().find(|x| x["id"] == id.as_str()).cloned()).collect();
        for x in lista.iter() {
            if !nueva.iter().any(|n| n["id"] == x["id"]) {
                nueva.push(x.clone());
            }
        }
        *lista = nueva;
        self.guardar();
    }

    /// Bytes y tipo de una imagen (descifrada), para enseñarla en su tablero
    pub fn leer_imagen(&self, archivo: &str) -> Option<(Vec<u8>, String)> {
        if !id_valido(archivo) {
            return None;
        }
        let mime = self.datos["tableros"].as_array()?.iter()
            .flat_map(|t| t["items"].as_array().cloned().unwrap_or_default())
            .find_map(|x| {
                if x["archivo"] == archivo { x["mime"].as_str().map(String::from) } else { x["adjuntos"][archivo].as_str().map(String::from) }
            })?;
        let cifrado = std::fs::read(carpeta().join(format!("img-{archivo}.bin"))).ok()?;
        Some((crate::historial::descifrar(&cifrado)?, mime))
    }
}

/// Todos los archivos de imagen de una cosa del tablero (la imagen suelta, o las de dentro de una nota)
fn archivos_de(item: &Value) -> Vec<String> {
    let mut v: Vec<String> = item["adjuntos"].as_object().map(|o| o.keys().cloned().collect()).unwrap_or_default();
    if let Some(a) = item["archivo"].as_str() {
        v.push(a.to_string());
    }
    v.retain(|a| id_valido(a));
    v
}

fn limpiar_nombre(t: &str) -> String {
    let t: String = t.chars().filter(|c| !c.is_control()).take(60).collect();
    let t = t.trim();
    if t.is_empty() { "Tablero".into() } else { t.to_string() }
}

fn limpiar_texto(t: &str) -> String {
    t.chars().filter(|c| !c.is_control() || *c == '\n' || *c == '\t').take(5000).collect()
}
