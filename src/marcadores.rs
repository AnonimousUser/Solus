// =====================================================================
//  MARCADORES (páginas guardadas, por carpetas)
//  - Solo en tu PC. Cifrados con Windows, como el historial.
//  - Copia de seguridad automática (marcadores.bak) cada vez que se guardan.
//  - Si el archivo no se puede leer, se aparta (nunca se sobrescribe).
//  - Se pueden exportar a un archivo HTML estándar que cualquier navegador importa.
//  - La primera vez, se traen solos los de Opera GX (si está instalado).
//
//  Forma de cada elemento:
//    carpeta: { "id": 3, "tipo": "carpeta", "nombre": "Juegos", "hijos": [ ... ] }
//    enlace:  { "id": 7, "tipo": "enlace",  "nombre": "YouTube", "url": "https://..." }
//  La raíz es una carpeta con id 0 (no se ve: se ven sus hijos).
// =====================================================================
use serde_json::{Value, json};
use std::path::PathBuf;

pub struct Marcadores {
    pub raiz: Value,
    ruta: PathBuf,
    siguiente: u64,
    pub ultima_carpeta: u64, // Donde guarda la estrella (la última carpeta que elegiste)
}

fn ruta() -> PathBuf {
    crate::config::carpeta_config().join("marcadores.bin")
}

/// Dónde guarda Opera GX sus marcadores.
fn rutas_opera() -> Vec<PathBuf> {
    let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_default().join("Opera Software").join("Opera GX Stable");
    vec![base.join("Default").join("Bookmarks"), base.join("Bookmarks")]
}

pub fn hay_opera() -> bool {
    rutas_opera().iter().any(|r| r.exists())
}

fn carpeta_vacia(id: u64, nombre: &str) -> Value {
    json!({ "id": id, "tipo": "carpeta", "nombre": nombre, "hijos": [] })
}

fn es_carpeta(n: &Value) -> bool {
    n["tipo"] == "carpeta"
}

fn max_id(n: &Value) -> u64 {
    let mut m = n["id"].as_u64().unwrap_or(0);
    for c in n["hijos"].as_array().into_iter().flatten() {
        m = m.max(max_id(c));
    }
    m
}

fn buscar(n: &Value, id: u64) -> Option<&Value> {
    if n["id"].as_u64() == Some(id) {
        return Some(n);
    }
    n["hijos"].as_array()?.iter().find_map(|c| buscar(c, id))
}

fn buscar_mut(n: &mut Value, id: u64) -> Option<&mut Value> {
    if n["id"].as_u64() == Some(id) {
        return Some(n);
    }
    n.get_mut("hijos")?.as_array_mut()?.iter_mut().find_map(|c| buscar_mut(c, id))
}

fn quitar(n: &mut Value, id: u64) -> Option<Value> {
    let hijos = n.get_mut("hijos")?.as_array_mut()?;
    if let Some(i) = hijos.iter().position(|c| c["id"].as_u64() == Some(id)) {
        return Some(hijos.remove(i));
    }
    hijos.iter_mut().find_map(|c| quitar(c, id))
}

fn padre(n: &Value, id: u64) -> Option<u64> {
    let hijos = n["hijos"].as_array()?;
    if hijos.iter().any(|c| c["id"].as_u64() == Some(id)) {
        return n["id"].as_u64();
    }
    hijos.iter().find_map(|c| padre(c, id))
}

fn buscar_url(n: &Value, url: &str) -> Option<u64> {
    if n["tipo"] == "enlace" && n["url"].as_str() == Some(url) {
        return n["id"].as_u64();
    }
    n["hijos"].as_array()?.iter().find_map(|c| buscar_url(c, url))
}

fn listar_carpetas(n: &Value, profundidad: usize, salida: &mut Vec<Value>) {
    if !es_carpeta(n) {
        return;
    }
    salida.push(json!({ "id": n["id"], "nombre": n["nombre"], "profundidad": profundidad }));
    for c in n["hijos"].as_array().into_iter().flatten() {
        listar_carpetas(c, profundidad + 1, salida);
    }
}

fn escapar(t: &str) -> String {
    t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn escribir_html(hijos: &Value, nivel: usize, s: &mut String) {
    let sangria = "    ".repeat(nivel);
    for c in hijos.as_array().into_iter().flatten() {
        let nombre = escapar(c["nombre"].as_str().unwrap_or(""));
        if es_carpeta(c) {
            s.push_str(&format!("{sangria}<DT><H3>{nombre}</H3>\n{sangria}<DL><p>\n"));
            escribir_html(&c["hijos"], nivel + 1, s);
            s.push_str(&format!("{sangria}</DL><p>\n"));
        } else {
            let url = escapar(c["url"].as_str().unwrap_or(""));
            s.push_str(&format!("{sangria}<DT><A HREF=\"{url}\">{nombre}</A>\n"));
        }
    }
}

impl Marcadores {
    pub fn cargar() -> Self {
        let mut m = Marcadores { raiz: carpeta_vacia(0, "Marcadores"), ruta: ruta(), siguiente: 1, ultima_carpeta: 0 };
        let leer = |r: &PathBuf| {
            std::fs::read(r).ok()
                .and_then(|b| crate::historial::descifrar(&b))
                .and_then(|d| serde_json::from_slice::<Value>(&d).ok())
                .filter(|v| v["raiz"].is_object())
        };
        let copia = m.ruta.with_extension("bak");
        let existia = m.ruta.exists() || copia.exists();
        match leer(&m.ruta).or_else(|| leer(&copia)) {
            Some(v) => {
                m.raiz = v["raiz"].clone();
                m.ultima_carpeta = v["ultima_carpeta"].as_u64().unwrap_or(0);
            }
            None if existia => {
                // Existe pero no se puede leer (¿otro usuario de Windows?): se aparta, nunca se pisa
                let _ = std::fs::rename(&m.ruta, m.ruta.with_extension("ilegible.bin"));
                crate::config::registrar("marcadores: el archivo no se pudo leer; se apartó como marcadores.ilegible.bin");
            }
            None => {}
        }
        m.siguiente = max_id(&m.raiz) + 1;
        if !existia {
            // Primera vez: tus marcadores de Opera GX, si está instalado
            let n = m.importar_opera(0);
            if n > 0 {
                // La estrella guarda por defecto en "Otros marcadores", si vino de Opera
                let otros = m.raiz["hijos"].as_array().and_then(|h| {
                    h.iter().find(|c| c["nombre"] == "Otros marcadores").and_then(|c| c["id"].as_u64())
                });
                m.ultima_carpeta = otros.unwrap_or(0);
                crate::config::registrar(&format!("marcadores: {n} importados de Opera GX"));
            }
            m.guardar();
        }
        if !buscar(&m.raiz, m.ultima_carpeta).is_some_and(es_carpeta) {
            m.ultima_carpeta = 0;
        }
        m
    }

    pub fn guardar(&self) {
        let datos = json!({ "raiz": self.raiz, "ultima_carpeta": self.ultima_carpeta }).to_string();
        let Some(cifrado) = crate::historial::cifrar(datos.as_bytes()) else { return };
        if let Some(c) = self.ruta.parent() {
            let _ = std::fs::create_dir_all(c);
        }
        if self.ruta.exists() {
            let _ = std::fs::copy(&self.ruta, self.ruta.with_extension("bak"));
        }
        let temporal = self.ruta.with_extension("tmp");
        if std::fs::write(&temporal, cifrado).is_ok() {
            let _ = std::fs::rename(&temporal, &self.ruta);
        }
    }

    fn nuevo_id(&mut self) -> u64 {
        self.siguiente += 1;
        self.siguiente - 1
    }

    /// Mete un elemento al final de una carpeta (si no existe, en la raíz).
    fn meter(&mut self, carpeta: u64, nodo: Value) {
        let destino = if buscar(&self.raiz, carpeta).is_some_and(es_carpeta) { carpeta } else { 0 };
        if let Some(h) = buscar_mut(&mut self.raiz, destino).and_then(|c| c["hijos"].as_array_mut()) {
            h.push(nodo);
        }
    }

    /// Las webs (sin repetir) de todos tus marcadores, para buscarles el icono.
    pub fn webs(&self) -> Vec<String> {
        fn recorrer(n: &Value, salida: &mut Vec<String>) {
            if let Some(url) = n["url"].as_str() {
                let h = crate::bloqueo::host_de(url);
                if !h.is_empty() && !salida.contains(&h) {
                    salida.push(h);
                }
            }
            for c in n["hijos"].as_array().into_iter().flatten() {
                recorrer(c, salida);
            }
        }
        let mut salida = Vec::new();
        recorrer(&self.raiz, &mut salida);
        salida
    }

    pub fn buscar_url(&self, url: &str) -> Option<u64> {
        buscar_url(&self.raiz, url)
    }

    pub fn agregar_enlace(&mut self, carpeta: u64, nombre: &str, url: &str) -> u64 {
        let id = self.nuevo_id();
        let nombre: String = nombre.chars().take(300).collect();
        self.meter(carpeta, json!({ "id": id, "tipo": "enlace", "nombre": nombre, "url": url }));
        id
    }

    pub fn agregar_carpeta(&mut self, padre: u64, nombre: &str) -> u64 {
        let id = self.nuevo_id();
        self.meter(padre, carpeta_vacia(id, nombre));
        id
    }

    pub fn renombrar(&mut self, id: u64, nombre: &str) {
        let nombre: String = nombre.trim().chars().take(300).collect();
        if id == 0 || nombre.is_empty() {
            return;
        }
        if let Some(n) = buscar_mut(&mut self.raiz, id) {
            n["nombre"] = json!(nombre);
        }
    }

    pub fn eliminar(&mut self, id: u64) {
        if id != 0 {
            quitar(&mut self.raiz, id);
            if !buscar(&self.raiz, self.ultima_carpeta).is_some_and(es_carpeta) {
                self.ultima_carpeta = 0;
            }
        }
    }

    pub fn padre_de(&self, id: u64) -> Option<u64> {
        padre(&self.raiz, id)
    }

    /// Mueve un elemento a una carpeta, delante de `antes` (o al final).
    /// Una carpeta nunca se mete dentro de sí misma.
    pub fn mover(&mut self, id: u64, destino: u64, antes: Option<u64>) {
        if id == 0 || id == destino || antes == Some(id) {
            return;
        }
        let Some(nodo) = buscar(&self.raiz, id) else { return };
        if buscar(nodo, destino).is_some() || !buscar(&self.raiz, destino).is_some_and(es_carpeta) {
            return;
        }
        let Some(nodo) = quitar(&mut self.raiz, id) else { return };
        let Some(hijos) = buscar_mut(&mut self.raiz, destino).and_then(|c| c["hijos"].as_array_mut()) else { return };
        let pos = antes.and_then(|a| hijos.iter().position(|c| c["id"].as_u64() == Some(a))).unwrap_or(hijos.len());
        hijos.insert(pos, nodo);
    }

    pub fn carpetas(&self) -> Vec<Value> {
        let mut lista = Vec::new();
        listar_carpetas(&self.raiz, 0, &mut lista);
        if let Some(r) = lista.first_mut() {
            r["nombre"] = json!("Marcadores (sin carpeta)");
        }
        lista
    }

    /// Datos para la ventanita de la estrella.
    pub fn datos_marcador(&self, id: u64) -> Value {
        let n = buscar(&self.raiz, id).cloned().unwrap_or(Value::Null);
        json!({ "id": id, "nombre": n["nombre"], "url": n["url"],
                "carpeta": self.padre_de(id).unwrap_or(0), "carpetas": self.carpetas() })
    }

    /// Trae los marcadores de Opera GX dentro de la carpeta `destino`, cada parte en su carpeta.
    /// Devuelve cuántos enlaces trajo. Opera GX no se toca.
    pub fn importar_opera(&mut self, destino: u64) -> usize {
        let Some(texto) = rutas_opera().iter().find_map(|r| std::fs::read_to_string(r).ok()) else { return 0 };
        let Ok(v) = serde_json::from_str::<Value>(&texto) else { return 0 };
        let r = &v["roots"];
        let partes = [
            (&r["bookmark_bar"], "Barra de marcadores"),
            (&r["custom_root"]["speedDial"], "Acceso rápido"),
            (&r["custom_root"]["userRoot"], "Otros marcadores"),
            (&r["custom_root"]["unsorted"], "Sin ordenar"),
            (&r["custom_root"]["pinboard"], "Pinboard"),
            (&r["other"], "Marcadores importados"),
            (&r["synced"], "Marcadores de móvil"),
        ];
        let mut total = 0;
        for (nodo, nombre) in partes {
            let mut cuenta = 0;
            let hijos = self.convertir_opera(nodo, &mut cuenta);
            if hijos.is_empty() {
                continue;
            }
            let id = self.nuevo_id();
            self.meter(destino, json!({ "id": id, "tipo": "carpeta", "nombre": nombre, "hijos": hijos }));
            total += cuenta;
        }
        total
    }

    fn convertir_opera(&mut self, nodo: &Value, cuenta: &mut usize) -> Vec<Value> {
        let mut salida = Vec::new();
        for c in nodo["children"].as_array().into_iter().flatten() {
            match c["type"].as_str() {
                Some("url") => {
                    let url = c["url"].as_str().unwrap_or("");
                    // Solo webs (las páginas internas de Opera no sirven aquí)
                    if !url.starts_with("https://") && !url.starts_with("http://") {
                        continue;
                    }
                    let nombre = c["name"].as_str().filter(|n| !n.is_empty()).unwrap_or(url);
                    let id = self.nuevo_id();
                    *cuenta += 1;
                    salida.push(json!({ "id": id, "tipo": "enlace", "nombre": nombre, "url": url }));
                }
                Some("folder") => {
                    let hijos = self.convertir_opera(c, cuenta);
                    let id = self.nuevo_id();
                    let nombre = c["name"].as_str().filter(|n| !n.is_empty()).unwrap_or("Carpeta");
                    salida.push(json!({ "id": id, "tipo": "carpeta", "nombre": nombre, "hijos": hijos }));
                }
                _ => {}
            }
        }
        salida
    }

    /// Archivo de marcadores estándar (el que importan Chrome, Firefox, Edge, Opera...).
    pub fn exportar_html(&self) -> String {
        let mut s = String::from(
            "<!DOCTYPE NETSCAPE-Bookmark-file-1>\n<META HTTP-EQUIV=\"Content-Type\" CONTENT=\"text/html; charset=UTF-8\">\n\
             <TITLE>Marcadores de Solus</TITLE>\n<H1>Marcadores de Solus</H1>\n<DL><p>\n",
        );
        escribir_html(&self.raiz["hijos"], 1, &mut s);
        s.push_str("</DL><p>\n");
        s
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn nuevo() -> Marcadores {
        Marcadores { raiz: carpeta_vacia(0, "Marcadores"), ruta: PathBuf::from("prueba.bin"), siguiente: 1, ultima_carpeta: 0 }
    }

    #[test]
    fn carpetas_y_enlaces() {
        let mut m = nuevo();
        let juegos = m.agregar_carpeta(0, "Juegos");
        let sub = m.agregar_carpeta(juegos, "Minecraft");
        let a = m.agregar_enlace(juegos, "Steam", "https://store.steampowered.com/");
        let b = m.agregar_enlace(0, "YouTube", "https://www.youtube.com/");
        assert_eq!(m.buscar_url("https://www.youtube.com/"), Some(b));
        assert_eq!(m.padre_de(a), Some(juegos));
        // Mover delante de otro
        m.mover(b, juegos, Some(a));
        let hijos: Vec<u64> = buscar(&m.raiz, juegos).unwrap()["hijos"].as_array().unwrap().iter().map(|c| c["id"].as_u64().unwrap()).collect();
        assert_eq!(hijos, vec![sub, b, a]);
        // Una carpeta no puede entrar en sí misma ni en una hija suya
        m.mover(juegos, sub, None);
        assert_eq!(m.padre_de(juegos), Some(0));
        // Eliminar una carpeta se lleva su contenido
        m.eliminar(juegos);
        assert_eq!(m.buscar_url("https://www.youtube.com/"), None);
        assert!(m.raiz["hijos"].as_array().unwrap().is_empty());
    }

    #[test]
    fn exportar() {
        let mut m = nuevo();
        let c = m.agregar_carpeta(0, "A & B");
        m.agregar_enlace(c, "Hola <mundo>", "https://x.com/?a=1&b=2");
        let html = m.exportar_html();
        assert!(html.contains("<H3>A &amp; B</H3>"));
        assert!(html.contains("<A HREF=\"https://x.com/?a=1&amp;b=2\">Hola &lt;mundo&gt;</A>"));
    }
}
