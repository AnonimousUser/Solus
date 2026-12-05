// =====================================================================
//  CUENTAS
//  Por defecto todas tus cuentas viven en UN solo espacio, como en
//  cualquier navegador: Google y YouTube las ven todas y Solus cambia
//  de una a otra desde la tira de cuentas.
//  Con "cuentas_separadas", cada cuenta vive en su propio "contenedor":
//  un espacio aparte del motor, con sus propias cookies y sesiones.
//  La lista se guarda escondida y cifrada, igual que el historial.
// =====================================================================
use crate::historial::{cifrar, descifrar};
use serde_json::{Value, json};
use std::path::PathBuf;

pub struct Cuentas {
    datos: Value, // { "lista": [...], "activa": { proveedor: id }, "proveedor": "google" }
    ruta: PathBuf,
}

fn ruta_escondida() -> PathBuf {
    crate::config::carpeta_datos().join("EBWebView").join("x64").join("c4").join("1b7e.bin")
}

/// Nombre del contenedor del motor para una cuenta (solo letras y números).
#[cfg_attr(not(windows), allow(dead_code))]
pub fn contenedor(id: &str) -> String {
    format!("solus{}", id.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>())
}

/// ¿De quién es esta web? (para abrirla con tu cuenta de ese tipo)
pub fn proveedor_de(host: &str) -> Option<&'static str> {
    let base = crate::bloqueo::dominio_base(host);
    match base.as_str() {
        "google.com" | "youtube.com" | "gmail.com" | "blogger.com" => Some("google"),
        "live.com" | "microsoft.com" | "microsoft365.com" | "office.com" | "outlook.com" | "xbox.com"
        | "skype.com" | "onedrive.com" | "microsoftonline.com" | "bing.com" | "onenote.com" => Some("microsoft"),
        _ => None,
    }
}

impl Cuentas {
    pub fn cargar() -> Self {
        let ruta = ruta_escondida();
        let datos = std::fs::read(&ruta)
            .ok()
            .and_then(|b| descifrar(&b))
            .and_then(|d| serde_json::from_slice::<Value>(&d).ok())
            .filter(|v| v["lista"].is_array())
            .unwrap_or_else(|| json!({ "lista": [], "activa": {}, "proveedor": "" }));
        Cuentas { datos, ruta }
    }

    fn guardar(&self) {
        let Ok(plano) = serde_json::to_vec(&self.datos) else { return };
        let Some(cifrado) = cifrar(&plano) else { return };
        if let Some(c) = self.ruta.parent() {
            let _ = std::fs::create_dir_all(c);
        }
        let temporal = self.ruta.with_extension("tmp");
        if std::fs::write(&temporal, cifrado).is_ok() {
            let _ = std::fs::rename(&temporal, &self.ruta);
        }
    }

    pub fn datos(&self) -> &Value {
        &self.datos
    }

    pub fn buscar(&self, id: &str) -> Option<Value> {
        self.datos["lista"].as_array()?.iter().find(|c| c["id"] == id).cloned()
    }

    /// La cuenta activa del tipo (proveedor) que tienes seleccionado.
    pub fn activa(&self) -> Option<Value> {
        let proveedor = self.datos["proveedor"].as_str()?;
        let id = self.datos["activa"][proveedor].as_str()?;
        self.buscar(id)
    }

    /// Crea una cuenta nueva "esperando inicio de sesión". El nombre, el correo
    /// y la foto se rellenan solos cuando inicias sesión en la página oficial.
    /// La cuenta activa de cada tipo: { "google": id, "microsoft": id }
    pub fn rutas(&self) -> std::collections::HashMap<String, String> {
        self.datos["activa"]
            .as_object()
            .map(|o| o.iter().filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string()))).collect())
            .unwrap_or_default()
    }

    pub fn es_pendiente(&self, id: &str) -> bool {
        self.buscar(id).is_some_and(|c| c["correo"].as_str().unwrap_or("").is_empty())
    }

    /// Borra las cuentas en las que nunca se llegó a iniciar sesión.
    pub fn limpiar_pendientes(&mut self) {
        let pendientes: Vec<String> = self.datos["lista"]
            .as_array()
            .map(|l| l.iter().filter(|c| c["correo"].as_str().unwrap_or("").is_empty()).filter_map(|c| c["id"].as_str().map(String::from)).collect())
            .unwrap_or_default();
        for id in pendientes {
            self.quitar(&id);
        }
    }

    pub fn agregar(&mut self, proveedor: &str) -> String {
        let id = format!("{:x}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0));
        if let Some(l) = self.datos["lista"].as_array_mut() {
            l.push(json!({ "id": id, "proveedor": proveedor, "nombre": "", "correo": "", "foto": "", "pendiente": true }));
        }
        self.activar(&id);
        id
    }

    /// Datos reales de la cuenta, leídos de la propia página de Google o Microsoft.
    /// Devuelve true si algo cambió.
    pub fn actualizar(&mut self, id: &str, nombre: &str, correo: &str, foto: &str) -> bool {
        let Some(l) = self.datos["lista"].as_array_mut() else { return false };
        let Some(c) = l.iter_mut().find(|c| c["id"] == id) else { return false };
        let nombre = if nombre.trim().is_empty() { correo } else { nombre.trim() };
        let nuevo = json!({ "id": id, "proveedor": c["proveedor"], "nombre": nombre, "correo": correo,
                            "foto": if foto.is_empty() { c["foto"].clone() } else { json!(foto) } });
        if *c == nuevo {
            return false;
        }
        *c = nuevo;
        self.guardar();
        true
    }

    /// Espacio único: anota (o actualiza) la cuenta con ese correo. Devuelve su id y si algo cambió.
    pub fn registrar(&mut self, proveedor: &str, nombre: &str, correo: &str, foto: &str) -> (String, bool) {
        let existente = self.datos["lista"].as_array().and_then(|l| {
            l.iter()
                .find(|c| c["proveedor"] == proveedor && c["correo"].as_str().is_some_and(|x| x.eq_ignore_ascii_case(correo)))
                .and_then(|c| c["id"].as_str().map(String::from))
        });
        if let Some(id) = existente {
            let cambio = self.actualizar(&id, nombre, correo, foto);
            return (id, cambio);
        }
        let id = format!("{:x}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0));
        let nombre = if nombre.trim().is_empty() { correo } else { nombre.trim() };
        if let Some(l) = self.datos["lista"].as_array_mut() {
            l.push(json!({ "id": id, "proveedor": proveedor, "nombre": nombre, "correo": correo, "foto": foto }));
        }
        self.guardar();
        (id, true)
    }

    /// Espacio único: las cuentas de ese tipo que ya no tienen sesión salen de la lista.
    /// `correos` = las que siguen con sesión. Devuelve true si quitó alguna.
    pub fn conservar_solo(&mut self, proveedor: &str, correos: &[String]) -> bool {
        let sobran: Vec<String> = self.datos["lista"]
            .as_array()
            .map(|l| {
                l.iter()
                    .filter(|c| c["proveedor"] == proveedor)
                    .filter(|c| !correos.iter().any(|x| c["correo"].as_str().is_some_and(|y| y.eq_ignore_ascii_case(x))))
                    .filter_map(|c| c["id"].as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default();
        for id in &sobran {
            self.quitar(id);
        }
        !sobran.is_empty()
    }

    /// El número que Google le da a cada cuenta con sesión (0 = la primera con la que entraste).
    /// Con ese número Google sabe con cuál de tus cuentas abrir una página.
    pub fn poner_indice(&mut self, id: &str, n: usize) {
        if self.datos["indices"][id] != n {
            self.datos["indices"][id] = json!(n);
            self.guardar();
        }
    }

    pub fn indice(&self, id: &str) -> Option<u64> {
        self.datos["indices"][id].as_u64()
    }

    /// La cuenta activa de ese tipo (proveedor).
    pub fn activa_de(&self, proveedor: &str) -> Option<Value> {
        self.buscar(self.datos["activa"][proveedor].as_str()?)
    }

    /// Olvida todas las cuentas (al cambiar entre espacio único y espacios separados).
    /// Elige el tipo de cuenta (Google o Microsoft), aunque todavía no tengas ninguna de ese tipo.
    pub fn seleccionar_proveedor(&mut self, proveedor: &str) {
        if matches!(proveedor, "google" | "microsoft") {
            self.datos["proveedor"] = json!(proveedor);
            self.guardar();
        }
    }

    pub fn activar(&mut self, id: &str) {
        let Some(c) = self.buscar(id) else { return };
        let proveedor = c["proveedor"].as_str().unwrap_or("").to_string();
        self.datos["activa"][&proveedor] = json!(id);
        self.datos["proveedor"] = json!(proveedor);
        self.guardar();
    }

    /// Cuentas que quitaste de la tira aunque Google siga teniendo su sesión abierta
    /// (Google no deja cerrar la sesión de una sola cuenta desde fuera). Solus las ignora.
    pub fn ocultar(&mut self, correo: &str) {
        if correo.contains('@') && !self.esta_oculta(correo) {
            if !self.datos["ocultas"].is_array() {
                self.datos["ocultas"] = json!([]);
            }
            if let Some(l) = self.datos["ocultas"].as_array_mut() {
                l.push(json!(correo.to_lowercase()));
            }
            self.guardar();
        }
    }

    pub fn esta_oculta(&self, correo: &str) -> bool {
        self.datos["ocultas"].as_array().is_some_and(|l| l.iter().any(|x| x.as_str().is_some_and(|y| y.eq_ignore_ascii_case(correo))))
    }

    /// Vuelve a mostrarla (volviste a iniciar sesión con ella)
    pub fn mostrar(&mut self, correo: &str) {
        if let Some(l) = self.datos["ocultas"].as_array_mut() {
            l.retain(|x| !x.as_str().is_some_and(|y| y.eq_ignore_ascii_case(correo)));
        }
        self.guardar();
    }

    pub fn quitar(&mut self, id: &str) {
        let Some(c) = self.buscar(id) else { return };
        let proveedor = c["proveedor"].as_str().unwrap_or("").to_string();
        if let Some(l) = self.datos["lista"].as_array_mut() {
            l.retain(|x| x["id"] != id);
        }
        // Si era la activa, pasamos a otra del mismo tipo (o a cualquier otra)
        if self.datos["activa"][&proveedor] == id {
            let otra = self.datos["lista"]
                .as_array()
                .and_then(|l| l.iter().find(|x| x["proveedor"] == proveedor.as_str()).or(l.first()))
                .and_then(|x| x["id"].as_str().map(String::from));
            if let Some(o) = self.datos["activa"].as_object_mut() {
                o.remove(&proveedor);
            }
            match otra {
                Some(o) => self.activar(&o),
                None => self.datos["proveedor"] = json!(""),
            }
        }
        self.guardar();
    }
}
