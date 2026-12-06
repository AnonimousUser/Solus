// =====================================================================
//  PARTES DEL MOTOR QUE SOLO EXISTEN EN WINDOWS (WebView2)
//  - Intercepta cada petición de las páginas para bloquear rastreadores.
//  - Añade la señal de privacidad "Sec-GPC: 1" a cada conexión.
//  - Cifra datos con la llave de tu usuario de Windows (DPAPI).
// =====================================================================
use crate::bloqueo::Bloqueo;
use std::sync::Arc;
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::{
    CallDevToolsProtocolMethodCompletedHandler, ClearBrowsingDataCompletedHandler,
    ContainsFullScreenElementChangedEventHandler, ContextMenuRequestedEventHandler, CoreWebView2EnvironmentOptions,
    CustomItemSelectedEventHandler, GetNonDefaultPermissionSettingsCompletedHandler, PermissionRequestedEventHandler,
    SetPermissionStateCompletedHandler,
    CreateCoreWebView2EnvironmentCompletedHandler, DevToolsProtocolEventReceivedEventHandler, GetCookiesCompletedHandler,
    AddScriptToExecuteOnDocumentCreatedCompletedHandler, NavigationCompletedEventHandler, NavigationStartingEventHandler,
    ProcessFailedEventHandler, TrySuspendCompletedHandler,
    WebResourceRequestedEventHandler, take_pwstr,
    BytesReceivedChangedEventHandler, DownloadStartingEventHandler, StateChangedEventHandler,
};
use windows::Win32::Foundation::{HLOCAL, LocalFree};
use windows::Win32::Security::Cryptography::{
    CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
};
use windows::Win32::UI::Shell::{ABM_GETSTATE, ABS_AUTOHIDE, APPBARDATA, SHAppBarMessage, SHCreateMemStream};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
use windows::core::{HSTRING, Interface, PCWSTR, PWSTR, w};

pub type Aviso = Arc<dyn Fn(u32) + Send + Sync>;

/// Scriptlets del bloqueador (los de uBlock Origin): al EMPEZAR a cargar una página se deja preparado
/// su código para que corra en cuanto nazca el documento, antes que el de la web. Si llegara tarde
/// (como pasaba antes, con un mensaje), webs como YouTube ya habrían leído sus anuncios.
pub fn scriptlets_al_navegar(vista: &ICoreWebView2, id: u32, bloqueo: Arc<Bloqueo>) {
    use std::cell::RefCell;
    use std::rc::Rc;
    unsafe {
        let anterior: Rc<RefCell<Option<String>>> = Rc::new(RefCell::new(None));
        let manejador = NavigationStartingEventHandler::create(Box::new(move |emisor, args| {
            let (Some(v), Some(args)) = (emisor, args) else { return Ok(()) };
            let mut uri = PWSTR::null();
            args.Uri(&mut uri)?;
            let uri = take_pwstr(uri);
            // Lo de la página anterior ya no sirve
            if let Some(viejo) = anterior.borrow_mut().take() {
                let _ = v.RemoveScriptToExecuteOnDocumentCreated(&HSTRING::from(viejo));
            }
            let codigo = if uri.starts_with("http") { bloqueo.scriptlets(&uri) } else { String::new() };
            let web = crate::bloqueo::host_de(&uri);
            if codigo.trim().is_empty() {
                bloqueo.anotar_temprano(id, "");
                return Ok(());
            }
            // Solo en esa web (el script se queda para todos los documentos y marcos de la pestaña)
            let envuelto = format!(
                "if (location.hostname === {}) {{ (function () {{ const scriptletGlobals = {{}}; try {{ {codigo} }} catch (e) {{}} }})(); }}",
                serde_json::Value::from(web.clone())
            );
            let guardar = anterior.clone();
            let listo = AddScriptToExecuteOnDocumentCreatedCompletedHandler::create(Box::new(move |_, ficha: String| {
                *guardar.borrow_mut() = Some(ficha);
                Ok(())
            }));
            if v.AddScriptToExecuteOnDocumentCreated(&HSTRING::from(envuelto), &listo).is_ok() {
                bloqueo.anotar_temprano(id, &web);
            }
            Ok(())
        }));
        let mut ficha: i64 = 0;
        let _ = vista.add_NavigationStarting(&manejador, &mut ficha);
    }
}

/// Conecta el bloqueador a una vista web.
pub fn instalar(
    vista: ICoreWebView2,
    entorno: ICoreWebView2Environment,
    id: u32,
    bloqueo: Arc<Bloqueo>,
    avisar: Aviso,
    gpc: bool,
    firma: bool,
) {
    unsafe {
        // Queremos ver TODAS las peticiones de la página
        if vista.AddWebResourceRequestedFilter(w!("*"), COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL).is_err() {
            return;
        }
        let manejador = WebResourceRequestedEventHandler::create(Box::new(move |emisor, args| {
            let Some(args) = args else { return Ok(()) };
            let peticion = args.Request()?;

            // Señal de privacidad también como encabezado de la conexión
            if let Ok(cabeceras) = peticion.Headers() {
                if gpc {
                    let _ = cabeceras.SetHeader(w!("Sec-GPC"), w!("1"));
                }
                // Firma común: las "pistas" que aún dicen "soy Edge" pasan a decir "soy Chrome"
                if firma {
                    for nombre in [w!("sec-ch-ua"), w!("sec-ch-ua-full-version-list")] {
                        let mut hay = windows::core::BOOL::default();
                        if cabeceras.Contains(nombre, &mut hay).is_err() || !hay.as_bool() {
                            continue;
                        }
                        let mut valor = PWSTR::null();
                        if cabeceras.GetHeader(nombre, &mut valor).is_ok() {
                            let nuevo = marcas_chrome(&take_pwstr(valor));
                            let _ = cabeceras.SetHeader(nombre, &HSTRING::from(nuevo));
                        }
                    }
                    let _ = cabeceras.RemoveHeader(w!("sec-ch-ua-full-version")); // Solo trae la versión de Edge
                }
            }

            // Qué tipo de recurso es (las reglas de anuncios lo necesitan)
            let mut contexto = COREWEBVIEW2_WEB_RESOURCE_CONTEXT::default();
            args.ResourceContext(&mut contexto)?;
            let tipo = tipo_de(contexto);

            let mut uri = PWSTR::null();
            peticion.Uri(&mut uri)?;
            let uri = take_pwstr(uri);
            let pagina = match &emisor {
                Some(v) => {
                    let mut p = PWSTR::null();
                    v.Source(&mut p)?;
                    take_pwstr(p)
                }
                None => String::new(),
            };

            if bloqueo.decidir(id, &pagina, &uri, tipo) {
                // En YouTube, lo bloqueado contesta "todo bien" (vacío) en vez de fallar: YouTube manda
                // peticiones "cebo" a sus anuncios y, si fallan, sabe que hay un bloqueador y no deja ver videos
                let respuesta = match cebo(&pagina, &uri, tipo) {
                    Some((codigo, cabeceras, cuerpo)) => {
                        let flujo = (!cuerpo.is_empty()).then(|| SHCreateMemStream(Some(cuerpo.as_bytes()))).flatten();
                        entorno.CreateWebResourceResponse(flujo.as_ref(), codigo, w!("OK"), &HSTRING::from(cabeceras))?
                    }
                    None => entorno.CreateWebResourceResponse(None, 403, w!("Bloqueado por Solus"), w!(""))?,
                };
                args.SetResponse(&respuesta)?;
                avisar(id);
            }
            Ok(())
        }));
        let mut ficha: i64 = 0;
        let _ = vista.add_WebResourceRequested(&manejador, &mut ficha);
    }
}

/// Convierte la lista de "marcas" del motor en la que mandaría Chrome:
/// quita "Microsoft Edge WebView2" y cambia "Microsoft Edge" por "Google Chrome"
/// (con la versión de Chromium, que es la que tendría un Chrome de verdad).
fn marcas_chrome(lista: &str) -> String {
    let partes: Vec<&str> = lista.split(", ").collect();
    let version_de = |parte: &str| parte.split(";v=").nth(1).unwrap_or("\"0\"").to_string();
    let chromium = partes.iter().find(|p| p.starts_with("\"Chromium\"")).map(|p| version_de(p));
    partes
        .iter()
        .filter(|p| !p.contains("WebView2"))
        .map(|p| {
            if p.starts_with("\"Microsoft Edge\"") {
                format!("\"Google Chrome\";v={}", chromium.clone().unwrap_or_else(|| version_de(p)))
            } else {
                p.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// Crea el "entorno" del motor nosotros mismos (en vez de dejar que lo cree la librería),
/// para poder encender el interruptor oficial que impide enviar informes de fallos a Microsoft.
pub fn crear_entorno(carpeta: &std::path::Path, argumentos: &str) -> Option<ICoreWebView2Environment> {
    let opciones = CoreWebView2EnvironmentOptions::default();
    let (tx, rx) = std::sync::mpsc::channel();
    unsafe {
        opciones.set_additional_browser_arguments(argumentos.to_string());
        opciones.set_is_custom_crash_reporting_enabled(true); // Los informes de fallos NO se envían
        let manejador = CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(move |error, entorno| {
            let _ = tx.send(error.ok().and(entorno));
            Ok(())
        }));
        CreateCoreWebView2EnvironmentWithOptions(
            PCWSTR::null(),
            &HSTRING::from(carpeta.as_os_str()),
            &ICoreWebView2EnvironmentOptions::from(opciones),
            &manejador,
        )
        .ok()?;
    }
    webview2_com::wait_with_pump(rx).ok().flatten()
}

/// Traduce el tipo de recurso del motor de Windows al nombre que usan las listas.
/// Respuesta falsa ("todo bien", sin anuncio) para lo bloqueado dentro de YouTube.
/// Devuelve (código, cabeceras, contenido), o None fuera de YouTube (ahí se bloquea sin más).
fn cebo(pagina: &str, recurso: &str, tipo: &str) -> Option<(i32, &'static str, &'static str)> {
    let host = crate::bloqueo::host_de(pagina);
    if host != "youtube.com" && !host.ends_with(".youtube.com") {
        return None;
    }
    // El cebo clásico: este script, si carga, deja dicho "los anuncios funcionan"
    if recurso.contains("doubleclick.net/instream/ad_status.js") {
        return Some((200, "Content-Type: application/javascript", "window.google_ad_status = 1;"));
    }
    Some(match tipo {
        "script" => (200, "Content-Type: application/javascript", "(function(){})();"),
        "stylesheet" => (200, "Content-Type: text/css", "/* */"),
        "document" => (200, "Content-Type: text/html", "<!doctype html><title></title>"),
        _ => (204, "", ""),
    })
}

fn tipo_de(c: COREWEBVIEW2_WEB_RESOURCE_CONTEXT) -> &'static str {
    match c {
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT => "document",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_STYLESHEET => "stylesheet",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE => "image",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_MEDIA => "media",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FONT => "font",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_SCRIPT => "script",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_XML_HTTP_REQUEST | COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FETCH => "xmlhttprequest",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_WEBSOCKET => "websocket",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_PING => "ping",
        _ => "other",
    }
}

/// Cifra (o descifra) con la llave de tu usuario de Windows.
pub fn dpapi(datos: &[u8], cifrar: bool) -> Option<Vec<u8>> {
    let sal = b"Solus/historial";
    unsafe {
        let entrada = CRYPT_INTEGER_BLOB { cbData: datos.len() as u32, pbData: datos.as_ptr() as *mut u8 };
        let entropia = CRYPT_INTEGER_BLOB { cbData: sal.len() as u32, pbData: sal.as_ptr() as *mut u8 };
        let mut salida = CRYPT_INTEGER_BLOB::default();
        let resultado = if cifrar {
            CryptProtectData(&entrada, w!("Solus"), Some(&entropia), None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut salida)
        } else {
            CryptUnprotectData(&entrada, None, Some(&entropia), None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut salida)
        };
        resultado.ok()?;
        if salida.pbData.is_null() {
            return None;
        }
        let copia = std::slice::from_raw_parts(salida.pbData, salida.cbData as usize).to_vec();
        let _ = LocalFree(Some(HLOCAL(salida.pbData as _)));
        Some(copia)
    }
}

/// La ventana que está al frente ahora mismo (de cualquier aplicación).
pub fn ventana_al_frente() -> isize {
    unsafe { GetForegroundWindow().0 as isize }
}

/// ¿La ventana que está al frente es de Solus? (la principal o cualquiera de sus paneles y menús)
pub fn solus_al_frente() -> bool {
    unsafe {
        let ventana = GetForegroundWindow();
        if ventana.0.is_null() {
            return false;
        }
        let mut proceso = 0u32;
        GetWindowThreadProcessId(ventana, Some(&mut proceso));
        proceso == std::process::id()
    }
}

// ---------------------------------------------------------------------
//  DESCARGAS: Solus las lleva él mismo (sin la ventanita de Edge)
// ---------------------------------------------------------------------
thread_local! {
    // Las descargas en marcha, para poder pausarlas, reanudarlas o cancelarlas.
    // (El motor solo deja tocarlas desde el hilo de la ventana, que es este)
    static DESCARGAS: std::cell::RefCell<std::collections::HashMap<u64, ICoreWebView2DownloadOperation>> = Default::default();
}
static SIGUIENTE_DESCARGA: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
/// Dónde guardar las descargas (vacío = donde diga el motor: tu carpeta Descargas) y si preguntar cada vez.
static DESTINO: std::sync::Mutex<(String, bool)> = std::sync::Mutex::new((String::new(), false));

pub fn destino_descargas(carpeta: &str, preguntar: bool) {
    if let Ok(mut d) = DESTINO.lock() {
        *d = (carpeta.to_string(), preguntar);
    }
}

/// Si ya hay un archivo con ese nombre, "nombre (1).ext", "nombre (2).ext"...
fn nombre_libre(ruta: std::path::PathBuf) -> std::path::PathBuf {
    if !ruta.exists() {
        return ruta;
    }
    let base = ruta.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let ext = ruta.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    let carpeta = ruta.parent().map(|p| p.to_path_buf()).unwrap_or_default();
    (1..1000).map(|n| carpeta.join(format!("{base} ({n}){ext}"))).find(|r| !r.exists()).unwrap_or(ruta)
}

/// Qué pasa con una descarga, en palabras (y si la pausaste tú).
fn estado_descarga(op: &ICoreWebView2DownloadOperation) -> (&'static str, &'static str) {
    unsafe {
        let mut estado = COREWEBVIEW2_DOWNLOAD_STATE::default();
        let _ = op.State(&mut estado);
        if estado == COREWEBVIEW2_DOWNLOAD_STATE_IN_PROGRESS {
            return ("en_curso", "");
        }
        if estado == COREWEBVIEW2_DOWNLOAD_STATE_COMPLETED {
            return ("completa", "");
        }
        let mut motivo = COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON::default();
        let _ = op.InterruptReason(&mut motivo);
        let m = motivo.0;
        let es = |c: COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON| m == c.0;
        if es(COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_USER_PAUSED) {
            ("pausada", "")
        } else if es(COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_USER_CANCELED) {
            ("cancelada", "Cancelada")
        } else if es(COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_USER_SHUTDOWN) {
            ("fallida", "Se cerró Solus antes de terminar")
        } else if es(COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_FILE_NO_SPACE) {
            ("fallida", "No queda espacio en el disco")
        } else if es(COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_FILE_ACCESS_DENIED) {
            ("fallida", "Sin permiso para guardar en esa carpeta")
        } else if es(COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_FILE_MALICIOUS)
            || es(COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_FILE_BLOCKED_BY_POLICY)
            || es(COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_FILE_SECURITY_CHECK_FAILED)
        {
            ("fallida", "Bloqueada por seguridad de Windows")
        } else if es(COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_NETWORK_DISCONNECTED)
            || es(COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_NETWORK_FAILED)
            || es(COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_NETWORK_TIMEOUT)
        {
            ("fallida", "Se cortó la conexión")
        } else if m >= COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_SERVER_FAILED.0
            && m <= COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_SERVER_CROSS_ORIGIN_REDIRECT.0
        {
            ("fallida", "La web no dejó descargarlo")
        } else {
            ("fallida", "No se pudo descargar")
        }
    }
}

fn datos_descarga(id: u64, op: &ICoreWebView2DownloadOperation) -> serde_json::Value {
    unsafe {
        let (mut recibido, mut total) = (0i64, 0i64);
        let _ = op.BytesReceived(&mut recibido);
        let _ = op.TotalBytesToReceive(&mut total);
        let mut ruta = PWSTR::null();
        let _ = op.ResultFilePath(&mut ruta);
        let mut puede = windows::core::BOOL::default();
        let _ = op.CanResume(&mut puede);
        let (estado, motivo) = estado_descarga(op);
        serde_json::json!({ "id": id, "recibido": recibido, "total": total, "ruta": take_pwstr(ruta),
                            "estado": estado, "motivo": motivo, "reanudable": puede.as_bool() })
    }
}

/// Revisión de respaldo de las descargas en marcha (solo se llama mientras hay alguna).
/// A veces el motor no avisa de que una descarga terminó y el panel se quedaba en "124 MB de 124 MB".
/// Devuelve las que cambiaron de estado, como si el motor hubiera avisado.
pub fn revisar_descargas() -> Vec<serde_json::Value> {
    let mut cambiadas = Vec::new();
    DESCARGAS.with(|m| {
        m.borrow_mut().retain(|id, op| {
            let mut d = datos_descarga(*id, op);
            if d["estado"] == "en_curso" {
                // El motor dice "en curso", pero el archivo ya está entero en su sitio
                let total = d["total"].as_i64().unwrap_or(0);
                let ruta = d["ruta"].as_str().unwrap_or("");
                let entero = total > 0 && d["recibido"].as_i64().unwrap_or(0) >= total && !ruta.is_empty()
                    && std::fs::metadata(ruta).is_ok_and(|m| m.len() as i64 == total);
                if !entero {
                    return true;
                }
                d["estado"] = "completa".into();
                crate::config::registrar("descarga completa sin aviso del motor (comprobada en el disco)");
            } else if d["estado"] == "pausada" {
                return true;
            } else {
                crate::config::registrar("descarga terminada sin aviso del motor");
            }
            d["tipo"] = "estado".into();
            cambiadas.push(d);
            false
        });
    });
    cambiadas
}

/// El motor sigue llevando esa descarga (si no, ya no llegará ningún aviso de ella).
pub fn descarga_vigilada(id: u64) -> bool {
    DESCARGAS.with(|m| m.borrow().contains_key(&id))
}

/// Lleva las descargas de una pestaña: esconde la ventanita de Edge y avisa a Solus de cada
/// descarga nueva, de su progreso (como mucho 4 veces por segundo) y de cuando cambia de estado.
pub fn vigilar_descargas(vista: &ICoreWebView2, aviso: Arc<dyn Fn(serde_json::Value) + Send + Sync>) {
    unsafe {
        let Ok(v4) = vista.cast::<ICoreWebView2_4>() else { return };
        let manejador = DownloadStartingEventHandler::create(Box::new(move |_, args| {
            let Some(args) = args else { return Ok(()) };
            args.SetHandled(true)?; // Sin la ventanita de descargas de Edge
            // ¿Dónde se guarda? En tu carpeta elegida, o preguntándote cada vez
            let (carpeta, preguntar) = DESTINO.lock().map(|d| d.clone()).unwrap_or_default();
            let mut propuesta = PWSTR::null();
            let _ = args.ResultFilePath(&mut propuesta);
            let propuesta = std::path::PathBuf::from(take_pwstr(propuesta));
            let nombre = propuesta.file_name().map(|n| n.to_os_string()).unwrap_or_else(|| "descarga".into());
            let carpeta = Some(std::path::PathBuf::from(&carpeta)).filter(|c| !carpeta.is_empty() && c.is_dir());
            if preguntar {
                let mut dialogo = rfd::FileDialog::new()
                    .set_title("¿Dónde guardo esta descarga?")
                    .set_file_name(nombre.to_string_lossy());
                if let Some(dir) = carpeta.clone().or_else(|| propuesta.parent().map(|p| p.to_path_buf())) {
                    dialogo = dialogo.set_directory(dir);
                }
                match dialogo.save_file() {
                    Some(r) => args.SetResultFilePath(&HSTRING::from(r.to_string_lossy().as_ref()))?,
                    None => {
                        args.SetCancel(true)?; // Cerraste la ventana sin elegir: no se descarga
                        return Ok(());
                    }
                }
            } else if let Some(c) = carpeta {
                let destino = nombre_libre(c.join(&nombre));
                args.SetResultFilePath(&HSTRING::from(destino.to_string_lossy().as_ref()))?;
            }
            let op = args.DownloadOperation()?;
            let id = SIGUIENTE_DESCARGA.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let mut url = PWSTR::null();
            let _ = op.Uri(&mut url);
            let mut nueva = datos_descarga(id, &op);
            nueva["tipo"] = "nueva".into();
            nueva["url"] = take_pwstr(url).into();
            // La ruta final a veces aún no está: se toma la que propone el motor
            if nueva["ruta"].as_str().unwrap_or("").is_empty() {
                let mut r = PWSTR::null();
                let _ = args.ResultFilePath(&mut r);
                nueva["ruta"] = take_pwstr(r).into();
            }
            aviso(nueva);
            // Progreso, sin agobiar: como mucho cada 250 ms
            let a = aviso.clone();
            let mut ultimo = std::time::Instant::now();
            let progreso = BytesReceivedChangedEventHandler::create(Box::new(move |op, _| {
                if ultimo.elapsed() < std::time::Duration::from_millis(250) {
                    return Ok(());
                }
                ultimo = std::time::Instant::now();
                if let Some(op) = op {
                    let mut d = datos_descarga(id, &op);
                    d["tipo"] = "progreso".into();
                    a(d);
                }
                Ok(())
            }));
            let a = aviso.clone();
            let cambio = StateChangedEventHandler::create(Box::new(move |op, _| {
                if let Some(op) = op {
                    let mut d = datos_descarga(id, &op);
                    d["tipo"] = "estado".into();
                    if d["estado"] != "en_curso" && d["estado"] != "pausada" {
                        DESCARGAS.with(|m| m.borrow_mut().remove(&id)); // Terminó: ya no hay nada que tocar
                    }
                    a(d);
                }
                Ok(())
            }));
            let (mut f1, mut f2) = (0i64, 0i64);
            let _ = op.add_BytesReceivedChanged(&progreso, &mut f1);
            let _ = op.add_StateChanged(&cambio, &mut f2);
            DESCARGAS.with(|m| m.borrow_mut().insert(id, op));
            Ok(())
        }));
        let mut ficha: i64 = 0;
        let _ = v4.add_DownloadStarting(&manejador, &mut ficha);
    }
}

/// Pausar, reanudar o cancelar una descarga en marcha.
pub fn controlar_descarga(id: u64, que: &str) {
    DESCARGAS.with(|m| {
        if let Some(op) = m.borrow().get(&id) {
            unsafe {
                let _ = match que {
                    "pausar" => op.Pause(),
                    "reanudar" => op.Resume(),
                    "cancelar" => op.Cancel(),
                    _ => Ok(()),
                };
            }
        }
    });
}

/// Red de seguridad: avisa si el motor de una vista se cae.
/// `motor_entero` = true si se cayó el motor completo (no solo una página).
/// También anota en el registro el motivo y el código de salida, para encontrar la causa.
pub fn vigilar(vista: ICoreWebView2, aviso: Arc<dyn Fn(bool, i32) + Send + Sync>) {
    unsafe {
        let manejador = ProcessFailedEventHandler::create(Box::new(move |_, args| {
            let Some(args) = args else { return Ok(()) };
            let mut tipo = COREWEBVIEW2_PROCESS_FAILED_KIND::default();
            args.ProcessFailedKind(&mut tipo)?;
            if let Ok(a2) = args.cast::<ICoreWebView2ProcessFailedEventArgs2>() {
                let mut motivo = COREWEBVIEW2_PROCESS_FAILED_REASON::default();
                let mut codigo = 0i32;
                let _ = a2.Reason(&mut motivo);
                let _ = a2.ExitCode(&mut codigo);
                crate::config::registrar(&format!("  detalle de la caída: motivo={} código={codigo:#x}", motivo.0));
            }
            aviso(tipo == COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED, tipo.0);
            Ok(())
        }));
        let mut ficha: i64 = 0;
        let _ = vista.add_ProcessFailed(&manejador, &mut ficha);
    }
}

/// Avisa cuando una página entra o sale de pantalla completa (por ejemplo, un video de YouTube).
pub fn vigilar_pantalla_completa(vista: ICoreWebView2, aviso: Arc<dyn Fn(bool) + Send + Sync>) {
    unsafe {
        let manejador = ContainsFullScreenElementChangedEventHandler::create(Box::new(move |emisor, _| {
            if let Some(v) = emisor {
                let mut completa = windows::core::BOOL::default();
                v.ContainsFullScreenElement(&mut completa)?;
                aviso(completa.as_bool());
            }
            Ok(())
        }));
        let mut ficha: i64 = 0;
        let _ = vista.add_ContainsFullScreenElementChanged(&manejador, &mut ficha);
    }
}

/// Permisos de las páginas (micrófono, cámara, ubicación...): Solus decide en CADA petición y el
/// motor no guarda la respuesta. Antes la guardaba en su perfil: tras el primer "no", negaba él solo
/// sin volver a preguntar, y aunque lo permitieras en el escudo, el micrófono seguía sin funcionar.
/// `decidir` recibe la clave del permiso ("microfono"...) y dice si se concede.
pub fn vigilar_permisos(vista: &ICoreWebView2, decidir: Arc<dyn Fn(&'static str) -> bool + Send + Sync>) {
    unsafe {
        let manejador = PermissionRequestedEventHandler::create(Box::new(move |_, args| {
            let Some(args) = args else { return Ok(()) };
            let mut tipo = COREWEBVIEW2_PERMISSION_KIND::default();
            args.PermissionKind(&mut tipo)?;
            let estado = match clave_permiso(tipo) {
                None => COREWEBVIEW2_PERMISSION_STATE_ALLOW, // Reproducir video solo: no es un riesgo
                Some(clave) if decidir(clave) => COREWEBVIEW2_PERMISSION_STATE_ALLOW,
                Some(_) => COREWEBVIEW2_PERMISSION_STATE_DENY,
            };
            if let Ok(a3) = args.cast::<ICoreWebView2PermissionRequestedEventArgs3>() {
                let _ = a3.SetSavesInProfile(false);
            }
            args.SetState(estado)?;
            Ok(())
        }));
        let mut ficha: i64 = 0;
        let _ = vista.add_PermissionRequested(&manejador, &mut ficha);
    }
}

/// Nombre que usa Solus (escudo, excepciones) para cada permiso. None = reproducción automática.
fn clave_permiso(tipo: COREWEBVIEW2_PERMISSION_KIND) -> Option<&'static str> {
    Some(match tipo {
        COREWEBVIEW2_PERMISSION_KIND_AUTOPLAY => return None,
        COREWEBVIEW2_PERMISSION_KIND_CAMERA => "camara",
        COREWEBVIEW2_PERMISSION_KIND_MICROPHONE => "microfono",
        COREWEBVIEW2_PERMISSION_KIND_GEOLOCATION => "ubicacion",
        COREWEBVIEW2_PERMISSION_KIND_NOTIFICATIONS => "notificaciones",
        COREWEBVIEW2_PERMISSION_KIND_CLIPBOARD_READ => "portapapeles",
        COREWEBVIEW2_PERMISSION_KIND_LOCAL_FONTS => "fuentes",
        COREWEBVIEW2_PERMISSION_KIND_OTHER_SENSORS => "sensores",
        COREWEBVIEW2_PERMISSION_KIND_MIDI_SYSTEM_EXCLUSIVE_MESSAGES => "midi",
        COREWEBVIEW2_PERMISSION_KIND_MULTIPLE_AUTOMATIC_DOWNLOADS => "descargas",
        COREWEBVIEW2_PERMISSION_KIND_FILE_READ_WRITE => "archivos",
        COREWEBVIEW2_PERMISSION_KIND_WINDOW_MANAGEMENT => "ventanas",
        _ => "otro",
    })
}

/// Borra las respuestas a permisos que el motor guardó en su perfil (las de antes de arreglarlo).
/// Así cada web vuelve a preguntar y decide Solus.
pub fn olvidar_permisos_guardados(vista: &ICoreWebView2) {
    unsafe {
        let Ok(perfil) = vista
            .cast::<ICoreWebView2_13>()
            .and_then(|v| v.Profile())
            .and_then(|p| p.cast::<ICoreWebView2Profile4>())
        else {
            return;
        };
        let p2 = perfil.clone();
        let listo = GetNonDefaultPermissionSettingsCompletedHandler::create(Box::new(move |_, lista| {
            let Some(lista) = lista else { return Ok(()) };
            let mut total = 0u32;
            lista.Count(&mut total)?;
            let mut borrados = 0;
            for i in 0..total {
                let Ok(ajuste) = lista.GetValueAtIndex(i) else { continue };
                let mut tipo = COREWEBVIEW2_PERMISSION_KIND::default();
                let mut origen = PWSTR::null();
                if ajuste.PermissionKind(&mut tipo).is_err() || ajuste.PermissionOrigin(&mut origen).is_err() {
                    continue;
                }
                let origen = take_pwstr(origen);
                let hecho = SetPermissionStateCompletedHandler::create(Box::new(|_| Ok(())));
                if p2
                    .SetPermissionState(tipo, &HSTRING::from(origen), COREWEBVIEW2_PERMISSION_STATE_DEFAULT, &hecho)
                    .is_ok()
                {
                    borrados += 1;
                }
            }
            if borrados > 0 {
                crate::config::registrar(&format!("permisos guardados por el motor: {borrados} borrados (ahora decide Solus)"));
            }
            Ok(())
        }));
        let _ = perfil.GetNonDefaultPermissionSettings(&listo);
    }
}

/// Idioma de Solus para la opción propia del clic derecho ("en", "es"...). Lo pone main.rs.
pub static IDIOMA: std::sync::RwLock<String> = std::sync::RwLock::new(String::new());

fn texto_segundo_plano() -> &'static str {
    match IDIOMA.read().map(|i| i.clone()).unwrap_or_default().as_str() {
        "es" => "Abrir vínculo en segundo plano",
        "pt" => "Abrir link em segundo plano",
        "fr" => "Ouvrir le lien en arrière-plan",
        "de" => "Link im Hintergrund öffnen",
        "it" => "Apri link in background",
        "ru" => "Открыть ссылку в фоне",
        _ => "Open link in background",
    }
}

/// Clic derecho sobre un enlace: añade "Abrir vínculo en segundo plano", justo debajo de
/// "Abrir vínculo en una nueva ventana". Abre el enlace en una pestaña nueva sin dejar de ver esta.
pub fn menu_segundo_plano(vista: &ICoreWebView2, abrir: Arc<dyn Fn(String) + Send + Sync>) {
    unsafe {
        let Ok(v11) = vista.cast::<ICoreWebView2_11>() else { return };
        let Ok(entorno) = vista
            .cast::<ICoreWebView2_2>()
            .and_then(|v| v.Environment())
            .and_then(|e| e.cast::<ICoreWebView2Environment9>())
        else {
            return;
        };
        let manejador = ContextMenuRequestedEventHandler::create(Box::new(move |_, args| {
            let Some(args) = args else { return Ok(()) };
            let destino = args.ContextMenuTarget()?;
            let mut tiene = windows::core::BOOL::default();
            destino.HasLinkUri(&mut tiene)?;
            if !tiene.as_bool() {
                return Ok(());
            }
            let mut p = PWSTR::null();
            destino.LinkUri(&mut p)?;
            let enlace = take_pwstr(p);
            if !enlace.starts_with("http") {
                return Ok(());
            }
            let opcion = entorno.CreateContextMenuItem(
                &HSTRING::from(texto_segundo_plano()),
                None::<&windows::Win32::System::Com::IStream>,
                COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_COMMAND,
            )?;
            let abrir = abrir.clone();
            let al_elegir = CustomItemSelectedEventHandler::create(Box::new(move |_, _| {
                abrir(enlace.clone());
                Ok(())
            }));
            let mut ficha: i64 = 0;
            opcion.add_CustomItemSelected(&al_elegir, &mut ficha)?;
            // Debajo de "Abrir vínculo en una nueva ventana" (si no está, arriba del todo)
            let lista = args.MenuItems()?;
            let mut total = 0u32;
            lista.Count(&mut total)?;
            let mut sitio = 0;
            for i in 0..total {
                let Ok(item) = lista.GetValueAtIndex(i) else { continue };
                let mut nombre = PWSTR::null();
                if item.Name(&mut nombre).is_ok() && take_pwstr(nombre) == "openLinkInNewWindow" {
                    sitio = i + 1;
                    break;
                }
            }
            lista.InsertValueAtIndex(sitio, &opcion)?;
            Ok(())
        }));
        let mut ficha: i64 = 0;
        let _ = v11.add_ContextMenuRequested(&manejador, &mut ficha);
    }
}

/// ¿La barra de tareas de Windows está en modo "ocultar automáticamente"?
pub fn barra_tareas_oculta() -> bool {
    unsafe {
        let mut datos = APPBARDATA { cbSize: std::mem::size_of::<APPBARDATA>() as u32, ..Default::default() };
        (SHAppBarMessage(ABM_GETSTATE, &mut datos) as u32) & ABS_AUTOHIDE != 0
    }
}

/// Autocompletar formularios y guardar contraseñas (Solus los trae apagados).
pub fn ajustar_formularios(vista: &ICoreWebView2, autocompletar: bool, contrasenas: bool) {
    unsafe {
        if let Ok(ajustes) = vista.Settings().and_then(|s| s.cast::<ICoreWebView2Settings4>()) {
            let _ = ajustes.SetIsGeneralAutofillEnabled(autocompletar);
            let _ = ajustes.SetIsPasswordAutosaveEnabled(contrasenas);
        }
    }
}

/// Una cookie, tal como la guarda el motor.
pub struct Galleta {
    pub nombre: String,
    pub dominio: String,
    pub ruta: String,
    pub expira: f64, // segundos desde 1970; -1 = se borra al cerrar
    pub segura: bool,
    pub solo_http: bool,
}

/// Lee TODAS las cookies del espacio (contenedor) de esa vista. La respuesta llega después.
pub fn leer_cookies(vista: &ICoreWebView2, listo: Box<dyn FnOnce(Vec<Galleta>)>) {
    unsafe {
        let Ok(gestor) = vista.cast::<ICoreWebView2_2>().and_then(|v| v.CookieManager()) else {
            listo(Vec::new());
            return;
        };
        let mut listo = Some(listo);
        let manejador = GetCookiesCompletedHandler::create(Box::new(move |_, lista| {
            let mut galletas = Vec::new();
            if let Some(lista) = lista {
                let mut n = 0u32;
                let _ = lista.Count(&mut n);
                for i in 0..n {
                    let Ok(c) = lista.GetValueAtIndex(i) else { continue };
                    let texto = |f: &dyn Fn(*mut PWSTR) -> windows::core::Result<()>| {
                        let mut p = PWSTR::null();
                        if f(&mut p).is_ok() { take_pwstr(p) } else { String::new() }
                    };
                    let mut expira = 0f64;
                    let _ = c.Expires(&mut expira);
                    let mut sesion = windows::core::BOOL::default();
                    let _ = c.IsSession(&mut sesion);
                    let mut segura = windows::core::BOOL::default();
                    let _ = c.IsSecure(&mut segura);
                    let mut solo_http = windows::core::BOOL::default();
                    let _ = c.IsHttpOnly(&mut solo_http);
                    galletas.push(Galleta {
                        nombre: texto(&|p| c.Name(p)),
                        dominio: texto(&|p| c.Domain(p)),
                        ruta: texto(&|p| c.Path(p)),
                        expira: if sesion.as_bool() { -1.0 } else { expira },
                        segura: segura.as_bool(),
                        solo_http: solo_http.as_bool(),
                    });
                }
            }
            if let Some(f) = listo.take() {
                f(galletas);
            }
            Ok(())
        }));
        let _ = gestor.GetCookies(w!(""), &manejador);
    }
}

/// Borra una cookie concreta (por nombre, dominio y ruta) del espacio de esa vista.
pub fn borrar_cookie(vista: &ICoreWebView2, nombre: &str, dominio: &str, ruta: &str) {
    unsafe {
        if let Ok(gestor) = vista.cast::<ICoreWebView2_2>().and_then(|v| v.CookieManager()) {
            let _ = gestor.DeleteCookiesWithDomainAndPath(
                &windows::core::HSTRING::from(nombre),
                &windows::core::HSTRING::from(dominio),
                &windows::core::HSTRING::from(ruta),
            );
        }
    }
}

/// Borra las cookies y los datos que guardan las webs en el espacio (contenedor) de esa vista.
/// Avisa cuando el motor terminó de borrar.
pub fn limpiar_espacio(vista: &ICoreWebView2, listo: Box<dyn FnOnce()>) {
    unsafe {
        let perfil = vista
            .cast::<ICoreWebView2_13>()
            .and_then(|v| v.Profile())
            .and_then(|p| p.cast::<ICoreWebView2Profile2>());
        let Ok(perfil) = perfil else {
            listo();
            return;
        };
        let mut listo = Some(listo);
        let manejador = ClearBrowsingDataCompletedHandler::create(Box::new(move |_| {
            if let Some(f) = listo.take() {
                f();
            }
            Ok(())
        }));
        let _ = perfil.ClearBrowsingData(COREWEBVIEW2_BROWSING_DATA_KINDS_ALL_SITE, &manejador);
    }
}

/// Mete el script que oculta tu PC (src/huella.js) en los "trabajadores": código que una web
/// lanza en segundo plano y al que no llegan los scripts normales de la página.
/// 1) El motor nos avisa de cada trabajador ANTES de que arranque (queda retenido).
/// 2) Le pedimos que se detenga justo antes de ejecutar su primera línea, y lo soltamos.
/// 3) Al detenerse ahí ya está completo: le metemos el script y sigue su camino.
///    (Meterlo en el paso 1 es demasiado pronto: aún le faltan piezas, como la memoria o el disco.)
/// Solo se retienen los trabajadores (el filtro). Retener también los marcos de otras webs detenía
/// su proceso entero y podía dejar Solus sin reaccionar; por eso los trabajadores que nacen DENTRO
/// de un marco de otra web no quedan cubiertos, ni los "de servicio" ni los "compartidos".
pub fn ocultar_en_trabajadores(vista: &ICoreWebView2, script: String) {
    const ADJUNTAR: PCWSTR = w!(r#"{"autoAttach":true,"waitForDebuggerOnStart":true,"flatten":true,"filter":[{"type":"worker","exclude":false},{"type":"service_worker","exclude":false},{"type":"shared_worker","exclude":false}]}"#);
    unsafe {
        let Ok(v) = vista.cast::<ICoreWebView2_11>() else { return };
        let Ok(al_nacer) = vista.GetDevToolsProtocolEventReceiver(w!("Target.attachedToTarget")) else { return };
        let Ok(al_detenerse) = vista.GetDevToolsProtocolEventReceiver(w!("Debugger.paused")) else { return };
        let nada = || CallDevToolsProtocolMethodCompletedHandler::create(Box::new(|_, _| Ok(())));
        let mut ficha: i64 = 0;

        let v1 = v.clone();
        let nacer = DevToolsProtocolEventReceivedEventHandler::create(Box::new(move |_, args| {
            let Some(args) = args else { return Ok(()) };
            let mut texto = PWSTR::null();
            args.ParameterObjectAsJson(&mut texto)?;
            let datos: serde_json::Value = serde_json::from_str(&take_pwstr(texto)).unwrap_or_default();
            let sesion = HSTRING::from(datos["sessionId"].as_str().unwrap_or(""));
            let orden = |metodo: PCWSTR, datos: PCWSTR| {
                let _ = v1.CallDevToolsProtocolMethodForSession(&sesion, metodo, datos, &nada());
            };
            // Trabajadores normales, de servicio (los que funcionan sin conexión o mandan avisos) y compartidos
            if matches!(datos["targetInfo"]["type"].as_str(), Some("worker" | "service_worker" | "shared_worker")) {
                orden(w!("Debugger.enable"), w!("{}"));
                orden(w!("Debugger.setInstrumentationBreakpoint"), w!(r#"{"instrumentation":"beforeScriptExecution"}"#));
            }
            // Pase lo que pase, se suelta: si no, se quedaría esperando para siempre
            orden(w!("Runtime.runIfWaitingForDebugger"), w!("{}"));
            Ok(())
        }));
        let _ = al_nacer.add_DevToolsProtocolEventReceived(&nacer, &mut ficha);

        let detenerse = DevToolsProtocolEventReceivedEventHandler::create(Box::new(move |vista, args| {
            let Some(args) = args.and_then(|a| a.cast::<ICoreWebView2DevToolsProtocolEventReceivedEventArgs2>().ok()) else {
                return Ok(());
            };
            let mut texto = PWSTR::null();
            args.SessionId(&mut texto)?;
            let sesion = HSTRING::from(take_pwstr(texto));
            if sesion.is_empty() {
                return Ok(()); // No es un trabajador nuestro
            }
            // La dirección de la pestaña decide qué PC inventado le toca a esta web
            let mut origen = PWSTR::null();
            let arriba = match vista.map(|x| x.Source(&mut origen)) {
                Some(Ok(())) => take_pwstr(origen),
                _ => String::new(),
            };
            let codigo = script.replace("\"__ARRIBA__\"", &serde_json::Value::from(arriba).to_string());
            let orden = serde_json::json!({ "expression": codigo }).to_string();
            let _ = v.CallDevToolsProtocolMethodForSession(&sesion, w!("Runtime.evaluate"), &HSTRING::from(orden), &nada());
            // Apagar el depurador quita la parada y deja seguir al trabajador
            let _ = v.CallDevToolsProtocolMethodForSession(&sesion, w!("Debugger.disable"), w!("{}"), &nada());
            Ok(())
        }));
        let _ = al_detenerse.add_DevToolsProtocolEventReceived(&detenerse, &mut ficha);

        let _ = vista.CallDevToolsProtocolMethod(w!("Target.setAutoAttach"), ADJUNTAR, &nada());
    }
}

/// Pestaña escondida: le pide al motor que use poca memoria (`true`) o la normal (`false`).
/// La página sigue funcionando; solo suelta lo que puede recuperar después.
pub fn memoria_baja(vista: &ICoreWebView2, baja: bool) {
    unsafe {
        if let Ok(v) = vista.cast::<ICoreWebView2_19>() {
            let _ = v.SetMemoryUsageTargetLevel(if baja {
                COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
            } else {
                COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
            });
        }
    }
}

/// ¿La página está reproduciendo sonido ahora mismo? (música, un video...)
pub fn suena(vista: &ICoreWebView2) -> bool {
    unsafe {
        let mut si = windows::core::BOOL::default();
        vista.cast::<ICoreWebView2_8>().and_then(|v| v.IsDocumentPlayingAudio(&mut si)).is_ok() && si.as_bool()
    }
}

/// Duerme una pestaña escondida: la página se congela y deja de gastar procesador y casi toda
/// su memoria. Se despierta sola, tal como estaba, en cuanto vuelve a mostrarse.
pub fn dormir(vista: &ICoreWebView2) {
    unsafe {
        if let Ok(v) = vista.cast::<ICoreWebView2_3>() {
            let _ = v.TrySuspend(&TrySuspendCompletedHandler::create(Box::new(|_, _| Ok(()))));
        }
    }
}

pub fn despertar(vista: &ICoreWebView2) {
    unsafe {
        if let Ok(v) = vista.cast::<ICoreWebView2_3>() {
            let _ = v.Resume();
        }
    }
}

/// Protección de rastreo del propio motor, para el espacio (contenedor) de esa vista.
/// Es la segunda capa: a lo que el escudo deja pasar, le impide guardar cookies para seguirte.
/// `estricta` = frena casi todos los rastreadores en todas las webs; si no, nivel equilibrado.
pub fn nivel_rastreo(vista: &ICoreWebView2, estricta: bool) {
    unsafe {
        let perfil = vista
            .cast::<ICoreWebView2_13>()
            .and_then(|v| v.Profile())
            .and_then(|p| p.cast::<ICoreWebView2Profile3>());
        if let Ok(perfil) = perfil {
            let nivel = if estricta {
                COREWEBVIEW2_TRACKING_PREVENTION_LEVEL_STRICT
            } else {
                COREWEBVIEW2_TRACKING_PREVENTION_LEVEL_BALANCED
            };
            let _ = perfil.SetPreferredTrackingPreventionLevel(nivel);
        }
    }
}

/// Tema que se pide a las webs: "claro", "oscuro" o cualquier otra cosa = el de Windows.
/// Las webs que tienen los dos temas cambian solas, al instante. Vale para todo el espacio de esa vista.
pub fn tema_paginas(vista: &ICoreWebView2, tema: &str) {
    unsafe {
        if let Ok(perfil) = vista.cast::<ICoreWebView2_13>().and_then(|v| v.Profile()) {
            let _ = perfil.SetPreferredColorScheme(match tema {
                "claro" => COREWEBVIEW2_PREFERRED_COLOR_SCHEME_LIGHT,
                "oscuro" => COREWEBVIEW2_PREFERRED_COLOR_SCHEME_DARK,
                _ => COREWEBVIEW2_PREFERRED_COLOR_SCHEME_AUTO,
            });
        }
    }
}

/// Avisa cuando una página termina de cargar: `true` si cargó bien, `false` si falló.
/// (Las cargas que cancelamos nosotros mismos no cuentan.)
pub fn vigilar_navegacion(vista: ICoreWebView2, aviso: Arc<dyn Fn(bool) + Send + Sync>) {
    unsafe {
        let manejador = NavigationCompletedEventHandler::create(Box::new(move |_, args| {
            let Some(args) = args else { return Ok(()) };
            let mut bien = windows::core::BOOL::default();
            args.IsSuccess(&mut bien)?;
            let mut estado = COREWEBVIEW2_WEB_ERROR_STATUS::default();
            let _ = args.WebErrorStatus(&mut estado);
            if bien.as_bool() || estado != COREWEBVIEW2_WEB_ERROR_STATUS_OPERATION_CANCELED {
                aviso(bien.as_bool());
            }
            Ok(())
        }));
        let mut ficha: i64 = 0;
        let _ = vista.add_NavigationCompleted(&manejador, &mut ficha);
    }
}
