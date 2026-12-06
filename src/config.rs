// =====================================================================
//  CONFIGURACIÓN
//  Se guarda en %APPDATA%\Solus\config.json
//  Vive FUERA del programa: al actualizar el .exe o la interfaz,
//  tu configuración se conserva intacta.
// =====================================================================
use serde_json::{Value, json};
use std::path::PathBuf;

/// Minutos sin ver una pestaña para liberarla de la memoria (menú ⋯ > "Liberar pestañas sin usar").
pub const LIBERAR_MINUTOS: u64 = 15;

/// Valores por defecto. Si agregamos opciones nuevas en una
/// actualización, se suman solas a tu configuración sin borrar nada.
pub fn por_defecto() -> Value {
    json!({
        "version": 4,
        "idioma": "en",                 // Idioma de Solus: "en" (inglés, por defecto) o "es" (español)
        "buscador": "https://duckduckgo.com/?q=",
        "privacidad": {
            "incognito": false,         // true = olvida sesiones y cookies al cerrar
            "bloqueador": true,         // Escudo contra rastreadores y anuncios
            "anuncios": true,           // Reglas de anuncios de uBlock Origin y EasyList
            "molestias": true,          // Quita avisos de cookies, widgets de redes, boletines, chats...
            "webs_peligrosas": true,    // Avisa antes de entrar en webs de estafa, phishing o virus (listas en tu PC)
            "senal_gpc": true,          // Pide a las webs que no vendan tus datos
            "smartscreen": false,       // Filtro de Microsoft (envía las URLs a Microsoft)
            "autocompletar": false,     // Guardar y sugerir lo que escribes en formularios
            "guardar_contrasenas": false, // Ofrecer guardar contraseñas
            "firma_comun": true,        // Presentarse como Chrome (el más común) en vez de Edge
            "webrtc_privado": true,     // Las videollamadas nunca muestran tus IP privadas
            "cuentas_separadas": false, // false = todas tus cuentas en un solo espacio (rápido; Google y YouTube las ven todas)
                                        // true = cada cuenta en su propio espacio aislado (más separación, más lento)
            "conservar_cookies": false, // false = al cerrar Solus se borran TODAS las cookies (también las de tus cuentas)
            "cookies_terceros": false,  // false = una web no puede dejarte cookies desde dentro de otra
            "rastreo_estricto": true,   // Protección de rastreo del motor: true = estricta, false = equilibrada
            "ocultar_pc": true,         // Las webs reciben componentes inventados en vez de los de tu PC
            "pc_aleatorio": true,       // true = componentes distintos en cada sesión y en cada web; false = siempre el mismo PC "común"
            "ruido_huella": true,       // Ruido imperceptible en lo que tu PC dibuja y en el sonido
            "dns_cifrado": true,        // DNS sobre HTTPS con Quad9 (nadie en tu red ve qué webs pides)
            "solo_https": true,         // Siempre intenta la versión segura de cada web; avisa si no existe
            "limpiar_enlaces": true     // Quita de las direcciones las etiquetas de rastreo (fbclid, gclid, utm_...)
        },
        "bienvenida": {
            "vista": false,             // true = ya viste la bienvenida (no vuelve a salir)
            "modo": ""                  // Lo que elegiste: "maxima" o "comodidad"
        },
        "rapidos": [],                  // Acceso rápido (botón ⚡): [{ "nombre", "url" }], Alt+1…9
        "pestanas": {
            "liberar_minutos": LIBERAR_MINUTOS, // Una pestaña que no ves en este tiempo se libera de la memoria (0 = nunca)
            "video_flotante": true      // Al dejar una pestaña con un video sonando, sigue en una ventanita encima
        },
        "actualizaciones": {
            "automaticas": true         // true = Solus se actualiza solo y te avisa (menú ⋯); false = solo avisa
        },
        "sesion": {
            "restaurar": false          // true = al abrir Solus vuelven las pestañas que tenías (menú ⋯)
        },
        "historial": {
            "guardar": true,            // Solo en tu PC, escondido y cifrado
            "dias": 15                  // Se borra lo que lleve estos días sin visitarse
        },
        "excepciones": {},              // Lo que tú permitiste en cada sitio
        "iconos_servicios": {},         // Iconos reales de Google/Microsoft, aprendidos al visitarlos
        "descargas": {
            "carpeta": "",              // Dónde se guardan (vacío = la carpeta Descargas de Windows)
            "preguntar": false          // true = en cada descarga te pregunta dónde guardarla
        },
        "fondo": {
            "activo": true,             // false = sin fondo (se ve el degradado de Solus)
            "lista": [],                // Tu biblioteca de fondos (rutas de imágenes, GIF o videos)
            "ruta": "",                 // El fondo elegido (vacío = degradado)
            "ajuste": "cubrir",         // cubrir | ajustar | centrar | estirar
            "oscurecer": 0.0,           // 0 a 1
            "desenfoque": 0,            // píxeles
            "pausar_sin_foco": false,   // Pausar video si usas otra aplicación
            "vineta": 0.0               // Oscurece los bordes de todo el fondo (0 a 1)
        },
        // Cómo se ve tu fondo DETRÁS de las páginas web (panel Personalización, sección Páginas)
        "paginas": {
            "tema": "auto",             // Tema que se pide a las webs: "claro", "oscuro" o "auto" (el de Windows)
            "transparencia": true,      // Interruptor de PÁGINAS: false = las webs normales (los ajustes se recuerdan)
            "solidez": 1.0,             // 1 = las webs con su fondo de siempre; menos = se va viendo tu fondo; 0 = invisible
            "velo": 0.0,                // Oscurece tu fondo detrás de la página (0 a 1)
            "desenfoque": 0,            // Lo difumina (píxeles)
            "vineta": 0.0               // Oscurece los bordes (0 a 1)
        },
        "tema": {
            "acento": "#ff7a1a",
            "color_alerta": "#3de8ff",  // Color del escudito cuando una página pide algo
            "texto_activa": "#ffffff",
            "texto_inactiva": "#d6d6d6",
            "texto_barra": "#ffffff",
            "sombra_texto": true,
            "fondo_elementos": 0.0,     // Fondo propio de pestañas y caja de direcciones (0 a 1)
            "velo_superior": 0.35,      // Oscurecido general de la parte de arriba (0 a 1)
            "desenfoque_superior": 0,   // Efecto cristal de la parte de arriba (píxeles)
            "color_hover": "#000000",
            "oscurecer_hover": 0.45,    // Qué tan oscuro al pasar el mouse (0 a 1)
            "activa_siempre_oscura": true,
            "transicion_ms": 150,
            "fuente": "Segoe UI",
            "tamano_fuente": 13
        }
    })
}

pub fn carpeta_config() -> PathBuf {
    std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("Solus")
}

/// Carpeta de la versión anterior (cuando se llamaba "Navegador")
fn carpeta_vieja() -> PathBuf {
    std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("NavegadorRust")
}

pub fn carpeta_datos() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(carpeta_config)
        .join("Solus")
        .join("WebView2")
}

/// DNS cifrado (DNS sobre HTTPS) con Quad9. El motor no hace caso a la opción de arranque, así que se
/// escribe en su propio archivo de ajustes ("Local State") antes de arrancarlo. Modo "automatic": si el
/// cifrado fallara, se usa el DNS normal y ninguna web deja de cargar.
pub fn poner_dns_cifrado(activo: bool) {
    let ruta = carpeta_datos().join("EBWebView").join("Local State");
    let mut estado = match std::fs::read_to_string(&ruta) {
        Ok(t) => match serde_json::from_str::<Value>(t.trim_start_matches('\u{feff}')) {
            Ok(v) if v.is_object() => v,
            _ => return, // Si no se entiende, no se toca (mejor sin DNS cifrado que romper el motor)
        },
        Err(_) if activo => json!({}),
        Err(_) => return,
    };
    let deseado = json!({ "mode": "automatic", "templates": "https://dns.quad9.net/dns-query" });
    let mapa = estado.as_object_mut().unwrap();
    if activo {
        if mapa.get("dns_over_https") == Some(&deseado) { return; }
        mapa.insert("dns_over_https".into(), deseado);
    } else {
        if mapa.remove("dns_over_https").is_none() { return; }
    }
    let _ = std::fs::create_dir_all(ruta.parent().unwrap());
    let temporal = ruta.with_extension("solus-tmp");
    if std::fs::write(&temporal, estado.to_string()).is_ok() {
        let _ = std::fs::rename(&temporal, &ruta);
    }
}

pub fn ruta_archivo() -> PathBuf {
    carpeta_config().join("config.json")
}

/// Mezcla `encima` sobre `base`, respetando lo que ya tenías.
fn mezclar(base: &mut Value, encima: &Value) {
    match (base, encima) {
        (Value::Object(b), Value::Object(e)) => {
            for (clave, valor) in e {
                mezclar(b.entry(clave.clone()).or_insert(Value::Null), valor);
            }
        }
        (b, e) => *b = e.clone(),
    }
}

/// true si config.json existe pero no se pudo leer. Mientras sea así, Solus NO borra cookies
/// ni pisa tu archivo (arranca con los valores por defecto solo en memoria).
pub static CON_ERROR: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn con_error() -> bool {
    CON_ERROR.load(std::sync::atomic::Ordering::Relaxed)
}

pub fn cargar() -> Value {
    let mut cfg = por_defecto();
    // Si es la primera vez como Solus, rescatamos tu configuración anterior
    let texto = std::fs::read_to_string(ruta_archivo())
        .or_else(|_| std::fs::read_to_string(carpeta_vieja().join("config.json")));
    if let Ok(texto) = texto {
        // El Bloc de notas (y PowerShell) a veces ponen una marca invisible al principio (BOM): se quita
        let leida = serde_json::from_str::<Value>(texto.trim_start_matches('\u{feff}'));
        if let Err(e) = &leida {
            // El archivo tiene un error de escritura: lo guardamos aparte para que no se
            // pierdan tus ajustes, y Solus arranca con los valores por defecto
            let _ = std::fs::write(carpeta_config().join("config.con-error.json"), &texto);
            registrar(&format!("config.json con error (línea {}, columna {}); copia en config.con-error.json", e.line(), e.column()));
            CON_ERROR.store(true, std::sync::atomic::Ordering::Relaxed);
            return cfg; // Sin guardar: tu archivo se queda como estaba para que puedas arreglarlo
        }
        if let Ok(mut guardada) = leida {
            migrar(&mut guardada);
            mezclar(&mut cfg, &guardada);
        }
    }
    guardar(&cfg); // Así el archivo siempre tiene todas las opciones visibles
    cfg
}

/// Cambios que se hacen UNA vez en tu archivo al pasar a una versión nueva de Solus.
fn migrar(guardada: &mut Value) {
    if !guardada.is_object() {
        return;
    }
    let version = guardada["version"].as_u64().unwrap_or(0);
    // Versión 3: decidiste guardar las sesiones (el escudo se ocupa de los rastreadores)
    if version < 3 {
        guardada["privacidad"]["incognito"] = json!(false);
    }
    // Versión 4: las pestañas sin usar se liberan antes (30 minutos era el valor de siempre; apagado se respeta)
    if version < 4 && guardada["pestanas"]["liberar_minutos"].as_u64() == Some(30) {
        guardada["pestanas"]["liberar_minutos"] = json!(LIBERAR_MINUTOS);
    }
    if version < 4 {
        guardada["version"] = json!(4);
    }
}

pub fn guardar(cfg: &Value) {
    if con_error() {
        return; // No se pisa un config.json que no se pudo leer (ver cargar)
    }
    let _ = std::fs::create_dir_all(carpeta_config());
    if let Ok(texto) = serde_json::to_string_pretty(cfg) {
        let _ = std::fs::write(ruta_archivo(), texto);
    }
}

pub fn abrir_en_editor() {
    #[cfg(windows)]
    let _ = std::process::Command::new("notepad").arg(ruta_archivo()).spawn();
    #[cfg(not(windows))]
    let _ = std::process::Command::new("xdg-open").arg(ruta_archivo()).spawn();
}

/// Registro de diagnóstico: %LOCALAPPDATA%\Solus\registro.txt
/// Solo guarda qué pasó por dentro (nada de lo que visitas), para encontrar errores.
pub fn registrar(mensaje: &str) {
    use std::io::Write;
    let ruta = carpeta_datos().with_file_name("registro.txt");
    if std::fs::metadata(&ruta).map(|m| m.len() > 200_000).unwrap_or(false) {
        let _ = std::fs::remove_file(&ruta);
    }
    let segundos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&ruta) {
        let _ = writeln!(f, "[{segundos}] {mensaje}");
    }
}

/// Cómo estaba la ventana al cerrar Solus (posición, tamaño y si estaba maximizada).
pub fn cargar_ventana() -> Option<Value> {
    let texto = std::fs::read_to_string(carpeta_config().join("ventana.json")).ok()?;
    serde_json::from_str(&texto).ok()
}

pub fn guardar_ventana(estado: &Value) {
    let _ = std::fs::create_dir_all(carpeta_config());
    let _ = std::fs::write(carpeta_config().join("ventana.json"), estado.to_string());
}

/// Deja una marca de "esta ventana de Solus está abierta" (no cuentan las privadas).
/// El archivo queda tomado mientras Solus viva; Windows lo suelta solo si Solus se cierra o se cae.
pub fn marcar_abierta() -> Option<std::fs::File> {
    let carpeta = carpeta_datos().with_file_name("abiertas");
    let _ = std::fs::create_dir_all(&carpeta);
    let mut opciones = std::fs::OpenOptions::new();
    opciones.write(true).create(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        opciones.share_mode(0); // Nadie más puede tocarlo: así se nota que seguimos vivos
    }
    opciones.open(carpeta.join(std::process::id().to_string())).ok()
}

/// Marca de "Solus se está cerrando" (borrando cookies y soltando el motor).
/// Queda tomada hasta que el proceso termina del todo.
pub fn marcar_cierre() -> Option<std::fs::File> {
    let mut opciones = std::fs::OpenOptions::new();
    opciones.write(true).create(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        opciones.share_mode(0);
    }
    opciones.open(carpeta_datos().with_file_name("cerrando")).ok()
}

/// Al abrir: si otro Solus todavía se está cerrando, se le espera (como mucho 10 segundos).
/// Abrir encima de un cierre a medias dejaba el motor atascado.
pub fn esperar_cierre() {
    let inicio = std::time::Instant::now();
    while marcar_cierre().is_none() && inicio.elapsed() < std::time::Duration::from_secs(10) {
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    // El motor del Solus anterior tarda un poco más en apagarse que Solus mismo. Mientras se apaga
    // deja un archivo "lockfile"; engancharse a un motor que se está yendo dejaba la ventana colgada.
    // (Si hay otra ventana de Solus abierta, el motor está vivo de verdad y no hay nada que esperar.)
    if !otras_abiertas() {
        let candado = carpeta_datos().join("EBWebView").join("lockfile");
        let inicio = std::time::Instant::now();
        while candado.exists() && inicio.elapsed() < std::time::Duration::from_secs(4) {
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    }
}

/// "Limpieza pendiente": se anota al abrir Solus y se quita cuando las cookies se borraron bien
/// al cerrar. Si al abrir sigue ahí, es que Solus se cerró mal y hay que borrarlas ahora.
fn ruta_limpieza() -> PathBuf {
    carpeta_datos().with_file_name("limpieza_pendiente")
}

pub fn limpieza_pendiente() -> bool {
    ruta_limpieza().exists()
}

pub fn anotar_limpieza(pendiente: bool) {
    if pendiente {
        let _ = std::fs::write(ruta_limpieza(), "");
    } else {
        let _ = std::fs::remove_file(ruta_limpieza());
    }
}

/// Borra los informes de caídas que el motor deja guardados en el disco
/// (pueden contener restos de lo que estabas viendo). Devuelve cuántos borró.
pub fn borrar_informes_de_fallos() -> usize {
    let mut borrados = 0;
    for sub in ["reports", "attachments"] {
        let carpeta = carpeta_datos().join("EBWebView").join("Crashpad").join(sub);
        if let Ok(lista) = std::fs::read_dir(carpeta) {
            for archivo in lista.flatten() {
                if archivo.path().is_file() && std::fs::remove_file(archivo.path()).is_ok() {
                    borrados += 1;
                }
            }
        }
    }
    borrados
}

/// Borra del disco los contenedores de cuentas que ya no existen (cuentas quitadas u olvidadas
/// al cerrar): así no quedan guardados sus datos. `vivos` = contenedores de las cuentas actuales.
pub fn borrar_contenedores_huerfanos(vivos: &[String]) -> usize {
    let mut borrados = 0;
    let Ok(lista) = std::fs::read_dir(carpeta_datos().join("EBWebView")) else { return 0 };
    for carpeta in lista.flatten() {
        let nombre = carpeta.file_name().to_string_lossy().to_string();
        let Some(contenedor) = nombre.strip_prefix("WV2Profile_") else { continue };
        if contenedor.starts_with("solus") && !vivos.iter().any(|v| v == contenedor) {
            if std::fs::remove_dir_all(carpeta.path()).is_ok() {
                borrados += 1;
            }
        }
    }
    borrados
}

/// ¿Hay otra ventana normal de Solus abierta? (comparten las cookies del espacio general)
pub fn otras_abiertas() -> bool {
    let yo = std::process::id().to_string();
    let Ok(lista) = std::fs::read_dir(carpeta_datos().with_file_name("abiertas")) else { return false };
    let mut otras = false;
    for marca in lista.flatten() {
        if marca.file_name().to_string_lossy() == yo.as_str() {
            continue;
        }
        // Si la marca se deja borrar, era de un Solus que ya no existe
        if std::fs::remove_file(marca.path()).is_err() {
            otras = true;
        }
    }
    otras
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn liberar_pasa_de_30_a_15_una_sola_vez() {
        let mut vieja = json!({ "version": 3, "pestanas": { "liberar_minutos": 30 } });
        migrar(&mut vieja);
        assert_eq!(vieja["pestanas"]["liberar_minutos"], json!(LIBERAR_MINUTOS));
        assert_eq!(vieja["version"], json!(4));
        // Apagado (0) se respeta
        let mut apagado = json!({ "version": 3, "pestanas": { "liberar_minutos": 0 } });
        migrar(&mut apagado);
        assert_eq!(apagado["pestanas"]["liberar_minutos"], json!(0));
        // Un archivo ya en la versión 4 no se vuelve a tocar
        let mut nueva = json!({ "version": 4, "pestanas": { "liberar_minutos": 30 } });
        migrar(&mut nueva);
        assert_eq!(nueva["pestanas"]["liberar_minutos"], json!(30));
        // Lo de antes sigue igual: sin versión, se quita el modo incógnito
        let mut antigua = json!({ "privacidad": { "incognito": true } });
        migrar(&mut antigua);
        assert_eq!(antigua["privacidad"]["incognito"], json!(false));
        assert_eq!(antigua["version"], json!(4));
        // Un Solus nuevo ya empieza así
        assert_eq!(por_defecto()["version"], json!(4));
        assert_eq!(por_defecto()["pestanas"]["liberar_minutos"], json!(LIBERAR_MINUTOS));
    }
}
