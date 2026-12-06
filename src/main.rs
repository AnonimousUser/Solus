// =====================================================================
//  SOLUS — navegador personal (versión 4)
//  Rust se encarga de la ventana, las pestañas y el motor (WebView2).
//  Todo lo visual vive en la carpeta "interfaz" (HTML, CSS y JS),
//  así se puede actualizar sin recompilar.
// =====================================================================
#![windows_subsystem = "windows"]
#![recursion_limit = "256"] // El tema por defecto (json!) es grande

mod actualizador;
mod audio;
mod bloqueo;
mod config;
mod portapapeles;
mod predeterminado;
mod cuentas;
mod historial;
mod peligro;
mod sesion;
#[cfg(windows)]
mod ventana_aviso;
mod iconos;
mod marcadores;
mod pinboards;
#[cfg(windows)]
mod motor;
mod protocolo;

use bloqueo::Bloqueo;
use cuentas::Cuentas;
use historial::Historial;

use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tao::dpi::{LogicalPosition, LogicalSize, PhysicalPosition};
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy, EventLoopWindowTarget};
use tao::window::{Icon, ResizeDirection, Window, WindowBuilder};
use wry::{NewWindowResponse, PageLoadEvent, Rect, WebContext, WebView, WebViewBuilder};

const ESQUEMA: &str = "nav";
#[cfg(windows)]
const BASE: &str = "http://nav.localhost";
#[cfg(not(windows))]
const BASE: &str = "nav://localhost";
// El menú usa su propio esquema (en Linux no se puede registrar el mismo dos veces)
const ESQUEMA_MENU: &str = "navmenu";
#[cfg(windows)]
const BASE_MENU: &str = "http://navmenu.localhost";
#[cfg(not(windows))]
const BASE_MENU: &str = "navmenu://localhost";
const FONDO_VENTANA: (u8, u8, u8, u8) = (18, 18, 22, 255);

/// Mensajes que llegan al bucle principal desde las vistas web.
/// La ventanita del video flotante: qué pestaña lleva y su ventana
struct Flotante {
    id: u32,
    ventana: Window,
}

enum Ev {
    Flotar(u32), // Esa pestaña tiene un video sonando: a la ventanita flotante
    Interfaz(String),
    Menu(String),
    Titulo(u32, String),
    Carga(u32, bool, String),
    AbrirEnPestana(u32, String),
    #[cfg_attr(not(windows), allow(dead_code))]
    AbrirEnFondo(u32, String), // Clic derecho > "Abrir vínculo en segundo plano"
    Atajo(u32, String),
    #[cfg_attr(not(windows), allow(dead_code))]
    Bloqueado, // El escudo bloqueó algo
    Permiso,   // Una página pidió un permiso
    ListaLista,
    Mudar(u32, String), // Una pestaña va a una web de Google/Microsoft: abrirla con tu cuenta
    #[cfg_attr(not(windows), allow(dead_code))]
    PantallaCompleta(u32, bool), // Una página (p. ej. un video) entra o sale de pantalla completa
    #[cfg_attr(not(windows), allow(dead_code))]
    Cookies(String, Vec<Value>), // Llegaron las cookies de un espacio ("" = general, o el id de la cuenta)
    #[cfg_attr(not(windows), allow(dead_code))]
    Caida(u32, bool, i32), // Se cayó una vista (0 = la interfaz); true = el motor entero; tipo de fallo
    Navegar(u32, String), // Esa pestaña debe ir a esta dirección (ya limpia, o en su versión segura)
    SinHttps(u32, String), // Esa web no tiene versión segura: hay que avisar
    Peligro(u32, String), // Esa web está en la lista de webs peligrosas: hay que avisar
    #[cfg_attr(not(windows), allow(dead_code))]
    NavTerminada(u32, bool), // Una página terminó de cargar (true = bien)
    #[cfg_attr(not(windows), allow(dead_code))]
    Limpio, // El motor terminó de borrar las cookies al cerrar
    Iconos, // Llegaron iconos nuevos de webs de tus marcadores
    #[cfg_attr(not(windows), allow(dead_code))]
    Descarga(Value), // Una descarga empezó, avanzó o cambió de estado
    Ecualizador(Vec<f32>), // Cómo suena Solus ahora mismo (franjas de graves a agudos, de 0 a 1)
    Enlace(String), // Un enlace de otro programa (Solus es tu navegador predeterminado)
    Actualizacion(actualizador::Aviso), // Hay una versión nueva de Solus
}

struct Pestana {
    id: u32,
    url: String,
    titulo: String,
    cargando: bool,
    zoom: f64,
    vista: Option<WebView>, // None = pestaña nueva (solo se ve tu fondo)
    cuenta: Option<String>, // Contenedor de la cuenta, si se abrió desde una
    reemplazo: Option<WebView>, // Vista nueva cargando en otro contenedor (se cambia al terminar)
    cuenta_anterior: Option<String>, // Contenedor de la vista vieja, mientras dura la mudanza
    oculta_desde: Option<Instant>, // Desde cuándo no la estás viendo (None = es la que ves)
    dormida: bool, // Lleva rato escondida y en silencio: está congelada para no gastar
    color_fondo: String, // Color de fondo de la web (para la solidificación de Personalización)
    forzar_cuenta: bool, // La abriste desde Solus (barra o menú): YouTube debe entrar con la cuenta de la tira
}

struct Emergente {
    ventana: Window,
    vista: WebView,
    nombre: String,
    pos: (f64, f64),
    lista: bool,
    pendiente: Option<String>,
    mostrado: Instant,
    visible: bool,
}

struct App {
    ventana: Window,
    interfaz: WebView,
    contexto: WebContext,
    proxy: EventLoopProxy<Ev>,
    config: Value,
    fondo: Arc<Mutex<PathBuf>>,
    dir_interfaz: PathBuf,
    privada: bool,
    pestanas: Vec<Pestana>,
    activa: u32,
    siguiente_id: u32,
    alto_barra: f64,
    emergente: Option<Emergente>,
    ultimo_atajo_pagina: Instant,
    bloqueo: Arc<Bloqueo>,
    peligro: Arc<peligro::Peligro>,                  // Lista de webs peligrosas (estafas, phishing, virus)
    peligro_activo: Arc<std::sync::atomic::AtomicBool>, // Protección encendida (escudo)
    peligro_permitidas: Arc<Mutex<std::collections::HashSet<String>>>, // "Continuar bajo mi riesgo" (hasta cerrar Solus)
    avisos_peligro: std::collections::HashMap<u32, (String, String)>, // Pestaña → (web peligrosa, dónde estabas)
    historial: Historial,
    cerradas: Vec<(String, String)>, // (dirección, título) de pestañas cerradas hace poco
    cierre_emergente: Option<(String, Instant)>, // Qué panel se cerró y cuándo
    cuentas: Cuentas,
    rutas: Arc<Mutex<std::collections::HashMap<String, String>>>, // tipo → cuenta activa
    indice_compartido: Arc<std::sync::atomic::AtomicU64>, // Número de tu cuenta de Google activa (u64::MAX = no se sabe)
    /// "Guardianes": una vista escondida y en blanco por cada contenedor de cuenta.
    /// El registro mostró que el motor se caía al cerrar la última pestaña de una
    /// cuenta; así ningún contenedor se queda nunca sin vistas.
    guardianes: std::collections::HashMap<String, WebView>,
    /// Vista escondida leyendo el catálogo de apps de Google: (cuenta, vista)
    lector_catalogo: Option<(Option<String>, WebView)>,
    lector_cuentas: Option<WebView>, // Vista escondida que lee qué cuentas de Google tienen sesión
    lectores_desde: Option<Instant>,
    ventanas_pedidas: Vec<Instant>,
    smartscreen_al_arrancar: bool,
    /// Si el DNS cifrado estaba encendido al arrancar (el motor lo lee solo entonces)
    dns_al_arrancar: bool,
    flotante: Option<Flotante>,
    rapidos_cerrar: Option<Instant>, // El ratón salió del acceso rápido: se cierra a esta hora // Ventanita con el video de una pestaña que dejaste (siempre encima) // Cómo arrancó el motor (SmartScreen solo cambia al reiniciar) // Ventanas nuevas que pidieron las páginas hace poco (freno) // Cuándo se creó la última vista escondida (se cierra sola si no contesta)
    actualizacion: Option<actualizador::Aviso>, // Lo que se muestra en la barra sobre versiones nuevas
    actualizar_solo: Arc<std::sync::atomic::AtomicBool>, // Interruptor del menú ⋯ (lo lee el hilo que busca)
    ultima_lectura_cuentas: Option<Instant>,
    transparentes_ya: bool, // Si las pestañas abiertas ya tienen la transparencia puesta
    bienvenida: bool,       // Se está viendo la bienvenida (primera vez): las páginas quedan escondidas
    marcadores: marcadores::Marcadores,
    pinboards: Arc<Mutex<pinboards::Pinboards>>, // Tableros con notas e imágenes (lupa > Pinboards)
    descargas: Vec<Value>, // Las descargas de esta sesión (la más nueva primero)
    revisar_descargas: Option<Instant>, // Próxima revisión de respaldo (solo con descargas en marcha)
    login_reciente: Option<Instant>, // Cuándo empezaste a iniciar sesión (para volver a mostrar una cuenta oculta)
    ultima_sesion: std::cell::Cell<Option<Instant>>, // Cuándo se guardaron las pestañas por última vez
    ecualizador: std::cell::RefCell<Option<Arc<std::sync::atomic::AtomicBool>>>, // Encendido mientras la línea es un ecualizador
    carpetas_abiertas: std::collections::HashSet<u64>, // Carpetas desplegadas en el panel de marcadores
    buscador_temporal: Option<String>, // Buscador elegido "solo para la siguiente búsqueda"
    foco: bool,                       // Lo último que se le dijo a la interfaz: ¿Solus está al frente?
    revisar_foco: Option<Instant>,    // Cuándo volver a mirar si Solus está al frente
    catalogo_intentado: bool, // Solo un intento escondido por sesión
    pantalla_completa: Option<u32>, // Pestaña que está en pantalla completa
    /// "Maximizado propio": con la barra de tareas oculta, Windows deja una rayita de
    /// 1 px abajo al maximizar. Para que no se vea, Solus ocupa él mismo toda la
    /// pantalla y guarda aquí dónde estaba antes (posición y tamaño).
    max_propio: Option<(PhysicalPosition<i32>, tao::dpi::PhysicalSize<u32>)>,
    /// Última posición y tamaño en modo ventana (para recordarlos aunque cierres maximizado)
    rect_normal: Option<(PhysicalPosition<i32>, tao::dpi::PhysicalSize<u32>)>,
    ultimo_guardado_ventana: Instant,
    cookies: Vec<Value>, // Lo que muestra el panel de Cookies
    cookies_pendientes: usize, // Espacios que todavía no respondieron
    /// Solo HTTPS: pestaña → dirección insegura (http) que estamos intentando abrir en su versión segura
    https_intentos: Arc<Mutex<std::collections::HashMap<u32, String>>>,
    /// Webs sin versión segura que aceptaste abrir igual (solo hasta cerrar Solus)
    http_permitidos: Arc<Mutex<std::collections::HashSet<String>>>,
    /// Pestañas que están mostrando el aviso "sin versión segura" → la dirección que pedían
    avisos_http: std::collections::HashMap<u32, String>,
    cerrando: Option<Instant>, // Solus ya se está cerrando: espera a que el motor borre las cookies
    _cierre: Option<std::fs::File>, // Marca de "cerrándose", para que un Solus nuevo espere (config::marcar_cierre)
    limpiezas: usize,          // Espacios que el motor todavía está borrando
    _marca: Option<std::fs::File>, // Marca de "ventana abierta" (ver config::marcar_abierta)
    semilla: String, // Número al azar de esta sesión: de él salen los componentes inventados de tu PC
}

// ---------------------------------------------------------------------
//  Utilidades
// ---------------------------------------------------------------------

/// Tope en el disco para cada caché del motor: la de las webs (imágenes, scripts...) y la del código
/// que el motor ya dejó preparado. Sin tope llegaron a 343 y 284 MB (medido el 5 dic).
const CACHE_DISCO: u64 = 100 * 1024 * 1024;

/// Argumentos para el motor: menos conexiones de fondo = más privacidad.
fn argumentos_motor(cfg: &Value) -> String {
    let mut desactivar = vec!["msWebOOUI", "msPdfOOUI"];
    if !cfg["privacidad"]["smartscreen"].as_bool().unwrap_or(false) {
        desactivar.push("msSmartScreenProtection");
    }
    let mut args = format!(
        "--disable-features={} --disable-background-networking --disable-sync \
         --disable-domain-reliability --no-pings --disk-cache-size={CACHE_DISCO}",
        desactivar.join(",")
    );
    if cfg["privacidad"]["webrtc_privado"].as_bool().unwrap_or(true) {
        // Las videollamadas solo usan la IP pública (la que ya ven las webs), nunca las de tu casa
        args.push_str(" --force-webrtc-ip-handling-policy=default_public_interface_only");
    }
    if !cfg["privacidad"]["cookies_terceros"].as_bool().unwrap_or(false) {
        // Una web no puede dejarte ni leer cookies desde dentro de otra (así te siguen los rastreadores)
        args.push_str(" --test-third-party-cookie-phaseout");
    }
    args
}

#[cfg(windows)]
thread_local! {
    /// El entorno del motor creado por Solus (sin informes de fallos). Todas las vistas lo comparten.
    static ENTORNO: std::cell::RefCell<Option<webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Environment>> =
        const { std::cell::RefCell::new(None) };
}

fn constructor<'a>(contexto: &'a mut WebContext, cfg: &Value) -> WebViewBuilder<'a> {
    let b = WebViewBuilder::new_with_web_context(contexto).with_background_color(FONDO_VENTANA);
    #[cfg(windows)]
    let b = {
        use wry::WebViewBuilderExtWindows;
        let b = b.with_additional_browser_args(argumentos_motor(cfg));
        match ENTORNO.with(|e| e.borrow().clone()) {
            Some(entorno) => b.with_environment(entorno),
            None => b, // Si no se pudo crear, la librería crea el suyo (como antes)
        }
    };
    #[cfg(not(windows))]
    let _ = argumentos_motor(cfg);
    b
}

/// El fondo que se ve. Vacío si no hay ninguno elegido o si apagaste los fondos.
fn ruta_fondo(cfg: &Value) -> PathBuf {
    if !cfg["fondo"]["activo"].as_bool().unwrap_or(true) {
        return PathBuf::new();
    }
    PathBuf::from(cfg["fondo"]["ruta"].as_str().unwrap_or(""))
}

/// Lo que guarda un tema (Personalización > Tema). Todo lo demás del aspecto va aparte.
const CLAVES_TEMA: &[&str] = &["acento", "color_alerta", "fuente", "tamano_fuente", "esquinas", "linea", "brillo_linea",
                               "brillo_grupos", "color_brillo", "colores", "brillos", "avanzado_colores", "avanzado_brillos",
                               "color_iconos", "iconos", "avanzado_iconos", "estilo_iconos",
                               "color_linea", "color2_linea", "grosor_linea", "opacidad_linea", "desvanecer_linea",
                               "nivel_brillo_linea", "color_brillo_linea", "animacion_linea", "velocidad_linea", "rgb", "velocidad_rgb",
                               "marco", "marco_color", "marco_color2", "forma_linea", "amplitud_linea", "longitud_linea", "mover_linea",
                               "posicion_linea", "estilo_pestana", "indicador_pestana", "color_indicador", "ancho_pestana",
                               "color_por_web", "animacion_pestanas", "piel_activa", "piel_inactiva",
                               "efecto", "efecto_cantidad", "efecto_velocidad", "efecto_color",
                               "estilo_ecualizador", "barras_ecualizador", "altura_ecualizador", "sensibilidad_ecualizador"];
/// Marcos incluidos para tu foto de cuenta (además de los que subas: "propio:<archivo>")
const MARCOS: &[&str] = &["ninguno", "anillo", "degradado", "neon", "rgb", "sol", "chispas", "pulso"];
/// Lo que puede ir en RGB (Tema): el acento entero, cada pieza y los iconos
const PIEZAS_RGB: &[&str] = &["acento", "barrita", "fin", "grupos", "estrella", "descargas", "foto", "pestanas", "barra", "menus", "iconos"];
/// Piezas que pueden tener su propio color, y las que tienen brillo (Tema > Avanzado)
const PIEZAS_COLOR: &[&str] = &["linea", "barrita", "fin", "grupos", "estrella", "descargas", "foto", "pestanas", "barra", "menus"];
const PIEZAS_BRILLO: &[&str] = &["linea", "barrita", "fin", "grupos", "descargas", "logo"];
/// Iconos que pueden tener su propio color, y los diseños de icono que hay
const PIEZAS_ICONO: &[&str] = &["ventana", "lupa", "mas", "cerrar_pestana", "navegacion", "buscador", "estrella", "descargas", "escudo", "menu"];
const ESTILOS_ICONO: &[&str] = &["clasico", "fino", "grueso", "anguloso", "duotono", "neon"];

fn tema_por_defecto() -> Value {
    json!({ "acento": "#ff7a1a", "color_alerta": "#3de8ff", "fuente": "Segoe UI", "tamano_fuente": 13,
            "esquinas": "redondeadas", "linea": true, "brillo_linea": false, "brillo_grupos": 0.6,
            "color_brillo": "", "colores": {}, "brillos": {}, "avanzado_colores": false, "avanzado_brillos": false,
            "color_iconos": "", "iconos": {}, "avanzado_iconos": false, "estilo_iconos": "clasico",
            "color_linea": "", "color2_linea": "", "grosor_linea": 1, "opacidad_linea": 0.85, "desvanecer_linea": "derecha",
            "nivel_brillo_linea": "suave", "color_brillo_linea": "", "animacion_linea": "ninguna", "velocidad_linea": 1.0,
            "rgb": {}, "velocidad_rgb": 1.0, "marco": "ninguno", "marco_color": "", "marco_color2": "",
            "forma_linea": "recta", "amplitud_linea": 5, "longitud_linea": 16, "mover_linea": false, "posicion_linea": 0,
            "estilo_pestana": "lleno", "indicador_pestana": "ninguno", "color_indicador": "", "ancho_pestana": 220,
            "color_por_web": false, "animacion_pestanas": "normal", "piel_activa": "", "piel_inactiva": "",
            "efecto": "ninguno", "efecto_cantidad": 50, "efecto_velocidad": 1.0, "efecto_color": "",
            "estilo_ecualizador": "barras", "barras_ecualizador": 64, "altura_ecualizador": 12, "sensibilidad_ecualizador": 1.0 })
}

/// Comprueba un valor del tema antes de aceptarlo (de tu panel o de un archivo importado).
fn valor_tema(clave: &str, v: &Value) -> Option<Value> {
    let color = |v: &Value| {
        v.as_str()
            .filter(|c| c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|x| x.is_ascii_hexdigit()))
            .map(|c| json!(c.to_lowercase()))
    };
    match clave {
        "acento" | "color_alerta" => color(v),
        "fuente" => v.as_str()
            .map(str::trim)
            .filter(|f| !f.is_empty() && f.len() <= 60 && !f.chars().any(|c| "\"'\\;<>{}()".contains(c)))
            .map(|f| json!(f)),
        "tamano_fuente" => v.as_f64().map(|n| json!(n.round().clamp(11.0, 16.0) as i64)),
        "esquinas" => v.as_str().filter(|e| ["rectas", "redondeadas", "capsula"].contains(e)).map(|e| json!(e)),
        "linea" | "brillo_linea" | "avanzado_colores" | "avanzado_brillos" | "avanzado_iconos" | "mover_linea" => v.as_bool().map(|b| json!(b)),
        "forma_linea" => v.as_str()
            .filter(|f| ["recta", "onda", "triangular", "sierra", "escalones", "puntos", "guiones", "ecualizador"].contains(f))
            .map(|f| json!(f)),
        "estilo_ecualizador" => v.as_str().filter(|e| ["barras", "espejo", "onda", "puntos"].contains(e)).map(|e| json!(e)),
        "barras_ecualizador" => v.as_f64().map(|n| json!(n.round().clamp(16.0, 160.0) as i64)),
        "altura_ecualizador" => v.as_f64().map(|n| json!(n.round().clamp(6.0, 24.0) as i64)),
        "sensibilidad_ecualizador" => v.as_f64().map(|n| json!((n.clamp(0.5, 3.0) * 100.0).round() / 100.0)),
        "amplitud_linea" => v.as_f64().map(|n| json!(n.round().clamp(2.0, 12.0) as i64)),
        "posicion_linea" => v.as_f64().map(|n| json!(n.round().clamp(-10.0, 10.0) as i64)),
        // Pestañas
        "estilo_pestana" => v.as_str().filter(|e| ["lleno", "subrayada", "borde", "flotante", "texto"].contains(e)).map(|e| json!(e)),
        "indicador_pestana" => v.as_str().filter(|e| ["ninguno", "abajo", "arriba", "punto", "brillo"].contains(e)).map(|e| json!(e)),
        "ancho_pestana" => v.as_f64().map(|n| json!(n.round().clamp(120.0, 320.0) as i64)),
        "color_por_web" => v.as_bool().map(|b| json!(b)),
        "animacion_pestanas" => v.as_str().filter(|e| ["normal", "rapida", "rebote", "ninguna"].contains(e)).map(|e| json!(e)),
        "piel_activa" | "piel_inactiva" => v.as_str().filter(|n| n.is_empty() || iconos::nombre_marco_valido(n)).map(|n| json!(n)),
        // Efectos sobre la barra
        "efecto" => v.as_str().filter(|e| ["ninguno", "nieve", "chispas", "luciernagas", "estrellas", "lluvia"].contains(e)).map(|e| json!(e)),
        "efecto_cantidad" => v.as_f64().map(|n| json!(n.round().clamp(10.0, 150.0) as i64)),
        "efecto_velocidad" => v.as_f64().map(|n| json!((n.clamp(0.25, 3.0) * 100.0).round() / 100.0)),
        "longitud_linea" => v.as_f64().map(|n| json!(n.round().clamp(6.0, 48.0) as i64)),
        "estilo_iconos" => v.as_str().filter(|e| ESTILOS_ICONO.contains(e)).map(|e| json!(e)),
        // Vacío = el brillo sigue al color de cada pieza
        "marco" => v.as_str()
            .filter(|m| MARCOS.contains(m) || m.strip_prefix("propio:").is_some_and(iconos::nombre_marco_valido))
            .map(|m| json!(m)),
        "color_brillo" | "color_iconos" | "color_linea" | "color2_linea" | "color_brillo_linea" | "marco_color" | "marco_color2"
        | "color_indicador" | "efecto_color" =>
            if v.as_str() == Some("") { Some(json!("")) } else { color(v) },
        "grosor_linea" => v.as_f64().map(|n| json!(n.round().clamp(1.0, 4.0) as i64)),
        "opacidad_linea" => v.as_f64().map(|n| json!((n.clamp(0.2, 1.0) * 100.0).round() / 100.0)),
        "velocidad_linea" | "velocidad_rgb" => v.as_f64().map(|n| json!((n.clamp(0.25, 4.0) * 100.0).round() / 100.0)),
        // RGB: solo piezas conocidas, y solo las encendidas
        "rgb" => {
            let mapa: serde_json::Map<String, Value> = v.as_object()?
                .iter()
                .filter(|(k, x)| PIEZAS_RGB.contains(&k.as_str()) && x.as_bool() == Some(true))
                .map(|(k, _)| (k.clone(), json!(true)))
                .collect();
            Some(Value::Object(mapa))
        }
        "desvanecer_linea" => v.as_str().filter(|e| ["derecha", "izquierda", "centro", "no"].contains(e)).map(|e| json!(e)),
        "nivel_brillo_linea" => v.as_str().filter(|e| ["suave", "fuerte"].contains(e)).map(|e| json!(e)),
        "animacion_linea" => v.as_str().filter(|e| ["ninguna", "latido", "flujo", "arcoiris"].contains(e)).map(|e| json!(e)),
        // Solo piezas conocidas y colores válidos (lo demás se descarta)
        "colores" | "brillos" | "iconos" => {
            let piezas = match clave { "colores" => PIEZAS_COLOR, "brillos" => PIEZAS_BRILLO, _ => PIEZAS_ICONO };
            let mapa: serde_json::Map<String, Value> = v.as_object()?
                .iter()
                .filter(|(k, _)| piezas.contains(&k.as_str()))
                .filter_map(|(k, x)| color(x).map(|c| (k.clone(), c)))
                .collect();
            Some(Value::Object(mapa))
        }
        "brillo_grupos" => v.as_f64().map(|n| json!((n.clamp(0.0, 1.0) * 100.0).round() / 100.0)),
        _ => None,
    }
}

/// El tema que está puesto (lo que falte o no sea válido, con su valor de siempre).
fn tema_actual(cfg: &Value) -> Value {
    let mut t = tema_por_defecto();
    for clave in CLAVES_TEMA {
        if let Some(v) = valor_tema(clave, &cfg["tema"][*clave]) {
            t[*clave] = v;
        }
    }
    t
}

/// Bytes → texto en base64 (para los packs de iconos).
fn a_base64(datos: &[u8]) -> String {
    const LETRAS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(datos.len().div_ceil(3) * 4);
    for trozo in datos.chunks(3) {
        let n = (trozo[0] as u32) << 16 | (*trozo.get(1).unwrap_or(&0) as u32) << 8 | *trozo.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            if i <= trozo.len() {
                s.push(LETRAS[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                s.push('=');
            }
        }
    }
    s
}

/// Texto en base64 → bytes (para las miniaturas que manda el panel). None si no es válido.
fn desde_base64(texto: &str) -> Option<Vec<u8>> {
    let valor = |c: u8| -> Option<u32> {
        Some(match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        } as u32)
    };
    let limpio: Vec<u8> = texto.bytes().filter(|c| *c != b'=').collect();
    let mut salida = Vec::with_capacity(limpio.len() * 3 / 4);
    for trozo in limpio.chunks(4) {
        let mut n = 0u32;
        for (i, c) in trozo.iter().enumerate() {
            n |= valor(*c)? << (18 - 6 * i);
        }
        let bytes = [(n >> 16) as u8, (n >> 8) as u8, n as u8];
        salida.extend_from_slice(&bytes[..trozo.len().saturating_sub(1)]);
    }
    Some(salida)
}

/// Tu biblioteca de fondos. Si es de antes (sin lista), empieza con el fondo que tenías.
fn lista_fondos(cfg: &mut Value) -> Vec<String> {
    if !cfg["fondo"]["lista"].is_array() {
        cfg["fondo"]["lista"] = json!([]);
    }
    let ruta = cfg["fondo"]["ruta"].as_str().unwrap_or("").to_string();
    let mut lista: Vec<String> = cfg["fondo"]["lista"].as_array().unwrap()
        .iter().filter_map(|v| v.as_str().map(String::from)).collect();
    if !ruta.is_empty() && !lista.contains(&ruta) {
        lista.insert(0, ruta);
        cfg["fondo"]["lista"] = json!(lista);
    }
    lista
}

/// Firma "común" de Chrome con la versión real del motor (para no destacar como Edge).
fn firma_chrome() -> Option<String> {
    let version = wry::webview_version().ok()?;
    let mayor = version.split('.').next()?.parse::<u32>().ok()?;
    Some(format!(
        "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/{mayor}.0.0.0 Safari/537.36"
    ))
}

/// Cierra Solus ya. Todo lo importante (historial, ventana, ajustes) se guardó antes de llamar aquí.
/// Se sale de golpe en vez de desmontar pieza a pieza: ese desmontaje a veces se quedaba colgado
/// y dejaba la ventana pegada. El motor nota que Solus se fue y se apaga solo, guardando lo suyo.
fn terminar(ventana: &tao::window::Window) -> ! {
    ventana.set_visible(false);
    std::process::exit(0)
}

/// Pone en una dirección de Google el número de la cuenta con la que debe abrirse:
/// cambia "/u/N/" si lo trae y deja un único "authuser=N".
fn con_authuser(url: &str, n: u64) -> String {
    let (resto, ancla) = url.split_once('#').map(|(a, b)| (a, format!("#{b}"))).unwrap_or((url, String::new()));
    let (ruta, consulta) = resto.split_once('?').unwrap_or((resto, ""));
    // "/u/3/" → "/u/N/"
    let mut ruta = ruta.to_string();
    if let Some(i) = ruta.find("/u/") {
        let fin = ruta[i + 3..].find('/').map(|f| i + 3 + f).unwrap_or(ruta.len());
        if fin > i + 3 && ruta[i + 3..fin].bytes().all(|b| b.is_ascii_digit()) {
            ruta.replace_range(i + 3..fin, &n.to_string());
        }
    }
    let mut partes: Vec<String> = consulta.split('&').filter(|p| !p.is_empty() && !p.starts_with("authuser=")).map(String::from).collect();
    partes.push(format!("authuser={n}"));
    format!("{ruta}?{}{ancla}", partes.join("&"))
}

/// YouTube no acepta "authuser" en cualquier dirección: para entrar con una cuenta concreta hay que
/// pasar por su puerta de cambio de cuenta (la misma que usa su menú), que te deja en la página pedida.
fn youtube_con_cuenta(url: &str, n: u64) -> String {
    let resto = url.split_once("://").map(|(_, r)| r).unwrap_or(url);
    let destino = resto.find('/').map(|i| &resto[i..]).unwrap_or("/");
    let mut siguiente = String::new();
    for b in destino.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~/".contains(&b) {
            siguiente.push(b as char);
        } else {
            siguiente.push_str(&format!("%{b:02X}"));
        }
    }
    format!("https://www.youtube.com/signin?action_handle_signin=true&authuser={n}&skip_identity_prompt=true&next={siguiente}")
}

/// Script que oculta tu PC a las webs (ver src/huella.js). None si las dos protecciones están apagadas.
/// `semilla` cambia en cada sesión de Solus; `exentos` = webs donde desactivaste el escudo "siempre".
fn script_huella(cfg: &Value, semilla: &str) -> Option<String> {
    let p = &cfg["privacidad"];
    // Tus componentes reales nunca salen: con "Componentes distintos en cada web" apagado, todas
    // las webs ven el mismo PC básico y común (la clave vieja "ocultar_pc" ya no se usa)
    let valores = true;
    let ruido = p["ruido_huella"].as_bool().unwrap_or(true);
    let semilla = if p["pc_aleatorio"].as_bool().unwrap_or(true) { semilla } else { "0" };
    let exentos: Vec<&String> = cfg["excepciones"]
        .as_object()
        .map(|o| o.iter().filter(|(_, v)| v["sin_bloqueo"].as_bool().unwrap_or(false)).map(|(k, _)| k).collect())
        .unwrap_or_default();
    Some(
        include_str!("huella.js")
            .replace("__SEMILLA__", semilla)
            .replace("__VALORES__", if valores { "true" } else { "false" })
            .replace("__RUIDO__", if ruido { "true" } else { "false" })
            .replace("__EXENTOS__", &json!(exentos).to_string()),
    )
}

/// Script que se inyecta en cada página web: privacidad y atajos de teclado.
fn script_pagina(gpc: bool, firma: bool) -> String {
    // Firma común también para JavaScript: las "marcas" del navegador dicen Chrome, no Edge
    let firma = if firma { r#"try{var d=navigator.userAgentData;if(d){var ch=function(l){var c=(l.find(function(b){return b.brand==='Chromium'})||{}).version;return l.filter(function(b){return !/WebView2/.test(b.brand)}).map(function(b){return /Microsoft Edge/.test(b.brand)?{brand:'Google Chrome',version:c||b.version}:b})};var marcas=ch(d.brands),P=Object.getPrototypeOf(d),orig=P.getHighEntropyValues;Object.defineProperty(P,'brands',{get:function(){return marcas},configurable:true});P.getHighEntropyValues=function(h){h=Array.from(h||[]);var pidio=h.indexOf('fullVersionList')>=0;return orig.call(this,h.concat(['fullVersionList'])).then(function(r){if(r.brands)r.brands=ch(r.brands);var f=ch(r.fullVersionList||[]);var c=(f.find(function(b){return b.brand==='Chromium'})||{}).version;if(r.uaFullVersion&&c)r.uaFullVersion=c;if(pidio)r.fullVersionList=f;else delete r.fullVersionList;return r})};P.toJSON=function(){return{brands:marcas,mobile:this.mobile,platform:this.platform}};}}catch(e){}"# } else { "" };
    let gpc = if gpc {
        "try{Object.defineProperty(Navigator.prototype,'globalPrivacyControl',{get:()=>true,configurable:true});}catch(e){}"
    } else {
        ""
    };
    format!(
        r#"(function(){{
  {gpc}
  {firma}
  if (window.top !== window) return;
  addEventListener('keydown', function(e){{
    var k = (e.key || '').toLowerCase(), a = null;
    if (e.ctrlKey && !e.altKey) {{
      if (k === 't') a = 'nueva_pestana';
      else if (k === 'w') a = 'cerrar_pestana';
      else if (k === 'l') a = 'enfocar_barra';
      else if (k === 'tab') a = e.shiftKey ? 'anterior' : 'siguiente';
      else if (k === 'n') a = e.shiftKey ? 'ventana_privada' : 'nueva_ventana';
      else if (k === 'h') a = 'historial';
    }} else if (e.altKey && !e.ctrlKey && /^[1-9]$/.test(k)) a = 'rapido:' + k;
    if (a) {{ e.preventDefault(); e.stopPropagation(); window.ipc.postMessage(a); }}
  }}, true);
  // Icono real de los servicios de Google y Microsoft (para el panel de cuentas)
  if (/(^|\.)(google|youtube|live|microsoft|microsoft365|office|outlook|xbox|blogger|bing|onenote)\.com$/.test(location.hostname)) {{
    addEventListener('load', function(){{
      setTimeout(function(){{
        var mejor = null, tam = -1;
        document.querySelectorAll('link[rel~="icon"], link[rel="apple-touch-icon"]').forEach(function(l){{
          var t = parseInt((l.getAttribute('sizes') || '16').split('x')[0], 10) || 16;
          if (l.href && l.href.indexOf('https://') === 0 && t > tam && t <= 192) {{ mejor = l.href; tam = t; }}
        }});
        var ruta = location.pathname.split('/')[1] || '';
        if (mejor) window.ipc.postMessage('icono:' + JSON.stringify({{ host: location.hostname, ruta: ruta, url: mejor }}));
      }}, 1500);
    }});
  }}
}})();"#
    )
}

/// Se inyecta solo en las pestañas de una cuenta (su contenedor). Cuando inicias
/// sesión, lee de la propia página de Google o Microsoft tu nombre, correo y foto
/// de perfil, y se los pasa a Solus. Nada sale de tu PC.
const SCRIPT_CUENTA: &str = r#"(function(){
  if (window.top !== window) return;
  var h = location.hostname;
  // Vista escondida de Solus: la página oficial de Google que lista TODAS las cuentas con sesión
  if (h === 'accounts.google.com' && location.pathname.indexOf('/SignOutOptions') === 0) {
    var intentos = 0;
    var mirar = setInterval(function(){
      intentos++;
      var vistos = {}, lista = [];
      var els = document.querySelectorAll('button, li, a, [role="button"], [role="link"], [data-email], [data-identifier]');
      for (var i = 0; i < els.length; i++) {
        var e = els[i], t = e.innerText || '';
        if ((t.match(/@/g) || []).length > 1) continue; // Un contenedor con varias cuentas dentro
        var m = t.match(/[^\s@()<>,;]+@[^\s@()<>,;]+\.[a-z]{2,}/i);
        var correo = e.getAttribute('data-email') || e.getAttribute('data-identifier') || (m && m[0]) || '';
        if (correo.indexOf('@') < 0 || vistos[correo.toLowerCase()]) continue;
        vistos[correo.toLowerCase()] = 1;
        var lineas = t.split('\n').map(function(x){ return x.trim(); }).filter(function(x){ return x && x.indexOf('@') < 0; });
        var img = e.querySelector('img');
        lista.push({ nombre: lineas[0] || '', correo: correo, foto: img ? img.src : '' });
      }
      if (!lista.length && intentos < 8) return;
      clearInterval(mirar);
      window.ipc.postMessage('cuentas_lista:' + JSON.stringify({ lista: lista.slice(0, 12),
        pista: { ruta: location.pathname.slice(0, 40), elementos: els.length, imagenes: document.images.length } }));
    }, 700);
    return;
  }
  // YouTube: le pregunta a la propia página qué cuenta tiene activa (la misma lista que usa su menú
  // de cuentas) y se lo dice a Solus. Lo que diga la página manda sobre la tira: así, si cambias de
  // cuenta desde el menú de YouTube, la tira se pone al día, y si algo no cuadra, gana la página.
  if (/(^|\.)youtube\.com$/.test(h)) {
    var esCorreo = /^[^\s@]+@[^\s@]+\.[a-z]{2,}$/i;
    function mirarYoutube() {
      fetch('/getAccountSwitcherEndpoint', { credentials: 'same-origin' }).then(function(r){ return r.text(); }).then(function(t){
        var datos = JSON.parse(t.replace(/^\)\]\}'/, '')), correo = '';
        // El trozo más pequeño de la lista que tiene la cuenta marcada como elegida y un solo correo
        function ver(n) {
          var sel = false, correos = {};
          if (!n || typeof n !== 'object') return { sel: sel, correos: correos };
          for (var k in n) {
            var v = n[k];
            if (k === 'isSelected' && v === true) sel = true;
            else if (typeof v === 'string') { if (esCorreo.test(v)) correos[v.toLowerCase()] = 1; }
            else if (v && typeof v === 'object') {
              var r = ver(v);
              sel = sel || r.sel;
              for (var c in r.correos) correos[c] = 1;
            }
          }
          var lista = Object.keys(correos);
          if (sel && !correo && lista.length === 1) correo = lista[0];
          return { sel: sel, correos: correos };
        }
        ver(datos);
        // El número de sesión con el que YouTube cargó esta página (el "authuser" de Google)
        var indice = null;
        try { indice = window.ytcfg && ytcfg.get ? ytcfg.get('SESSION_INDEX') : null; } catch (e) {}
        // Para el registro: cómo viene la lista (correos tapados, S = elegida, s = no elegida)
        var forma = [];
        (function recorrer(n) {
          if (!n || typeof n !== 'object' || forma.length > 60) return;
          for (var k in n) {
            var v = n[k];
            if (k === 'isSelected') forma.push(v === true ? 'S' : 's');
            else if (typeof v === 'string' && esCorreo.test(v)) forma.push(v.slice(0, 2) + '*@' + v.split('@')[1]);
            else if (v && typeof v === 'object') recorrer(v);
          }
        })(datos);
        window.ipc.postMessage('cuenta_activa:' + JSON.stringify({ correo: correo, indice: indice == null ? null : String(indice), forma: forma.join(' ') }));
      }).catch(function(){});
    }
    if (document.readyState === 'complete') setTimeout(mirarYoutube, 1500);
    else window.addEventListener('load', function(){ setTimeout(mirarYoutube, 1500); });
    return;
  }
  var google = /(^|\.)google\.com$/.test(h);
  var ms = /(^|\.)(live|microsoft|office|outlook|microsoft365)\.com$/.test(h);
  if (!google && !ms) return;
  var enviado = '';
  function aDatos(url) {
    return new Promise(function(listo){
      if (!url || url.indexOf('data:') === 0) return listo(url || '');
      fetch(url, { credentials: 'include' }).then(function(r){ return r.ok ? r.blob() : null; }).then(function(b){
        if (!b || b.size > 3000000) return listo(url);
        var fr = new FileReader();
        fr.onload = function(){ listo(fr.result); };
        fr.onerror = function(){ listo(url); };
        fr.readAsDataURL(b);
      }).catch(function(){ listo(url); });
    });
  }
  function fondo(e) {
    var m = e && (getComputedStyle(e).backgroundImage || '').match(/url\(["']?(.*?)["']?\)/);
    return m ? m[1] : '';
  }
  function buscar() {
    var nombre = '', correo = '', foto = '';
    if (google) {
      var els = document.querySelectorAll('[aria-label]');
      for (var i = 0; i < els.length; i++) {
        var l = els[i].getAttribute('aria-label') || '';
        var m = l.match(/:\s*([^\n(]*?)\s*\(?\s*([^\s()]+@[^\s()]+)\s*\)?\s*$/);
        // Otro formato (el buscador de Google): "Cuenta de Google: Nombre" y el correo en otra línea
        if (!m && /^\s*(cuenta de google|google account)/i.test(l)) {
          var em = l.match(/[^\s@()<>,;:]+@[^\s@()<>,;]+\.[a-z]{2,}/i);
          if (em) m = [l, l.slice(l.indexOf(':') + 1).replace(em[0], ' ').replace(/[()]/g, ' ').replace(/\s+/g, ' ').trim(), em[0]];
        }
        if (m && /google/i.test(l)) {
          nombre = m[1]; correo = m[2];
          var img = els[i].querySelector('img');
          if (img) foto = img.src;
          break;
        }
      }
    } else {
      var p = document.querySelector('#mectrl_currentAccount_primary');
      var s = document.querySelector('#mectrl_currentAccount_secondary');
      if (p) nombre = p.textContent.trim();
      if (s) correo = s.textContent.trim();
      var im = document.querySelector('#mectrl_currentAccount_picture img, #mectrl_headerPicture img, img.mectrl_profilepic');
      foto = im ? im.src : fondo(document.querySelector('#mectrl_headerPicture, .mectrl_profilepic'));
    }
    if (!correo || correo.indexOf('@') < 0) return;
    var clave = nombre + '|' + correo + '|' + foto;
    if (clave === enviado) return;
    enviado = clave;
    aDatos(foto).then(function(f){
      window.ipc.postMessage('cuenta_info:' + JSON.stringify({ nombre: nombre, correo: correo, foto: f }));
    });
  }
  // Busca durante 3 minutos (antes solo 30 s: si tardabas en entrar, se rendía antes de tiempo)
  var veces = 0;
  var reloj = setInterval(function(){
    buscar();
    veces++;
    if (veces === 20 && !enviado) {
      // No se encontró nada todavía: una pista para el registro (solo cantidades, ningún dato tuyo)
      var con = 0, deGoogle = 0, todas = document.querySelectorAll('[aria-label]');
      for (var i = 0; i < todas.length; i++) {
        var t = todas[i].getAttribute('aria-label') || '';
        if (t.indexOf('@') >= 0) { con++; if (/google/i.test(t)) deGoogle++; }
      }
      window.ipc.postMessage('cuenta_pista:' + JSON.stringify({ web: h, ruta: location.pathname.slice(0, 40),
        etiquetas: todas.length, con_correo: con, con_correo_y_google: deGoogle }));
    }
    if (veces > 120) clearInterval(reloj);
  }, 1500);
})();"#;

/// YouTube: cambia a otra de tus cuentas igual que su propio selector. Le pide a YouTube su lista
/// de cuentas (la misma que usa su menú), busca la del correo elegido y va a la dirección de cambio
/// que YouTube mismo da para ella. Así no dependemos de adivinar esa dirección.
/// (Leído del código de YouTube: su menú hace exactamente estos dos pasos, borrar el recuerdo e ir.)
const SCRIPT_CAMBIO_YOUTUBE: &str = r#"(function(correo){
  function pista(o){ try { window.ipc.postMessage('cuenta_pista:' + JSON.stringify(o)); } catch (e) {} }
  fetch('/getAccountSwitcherEndpoint', { credentials: 'same-origin' }).then(function(r){ return r.text(); }).then(function(t){
    var datos = JSON.parse(t.replace(/^\)\]\}'/, ''));
    // Busca el trozo más pequeño de la lista que tenga a la vez ese correo y una dirección de cambio
    var mejor = null, direcciones = 0;
    function ver(n, hondo) {
      var tiene = false, urls = [];
      if (!n || typeof n !== 'object') return { tiene: tiene, urls: urls };
      for (var k in n) {
        var v = n[k];
        if (typeof v === 'string') {
          if (v.toLowerCase() === correo) tiene = true;
          if (k === 'signinUrl') { urls.push(v); direcciones++; }
        } else if (v && typeof v === 'object') {
          var r = ver(v, hondo + 1);
          tiene = tiene || r.tiene;
          urls = urls.concat(r.urls);
        }
      }
      if (tiene && urls.length && (!mejor || hondo > mejor.hondo)) mejor = { hondo: hondo, url: urls[0] };
      return { tiene: tiene, urls: urls };
    }
    ver(datos, 0);
    if (!mejor) return pista({ web: 'youtube', encontrada: false, largo: t.length, direcciones: direcciones });
    var u = new URL(mejor.url, location.origin);
    if (!/(^|\.)(youtube|google)\.com$/.test(u.hostname)) return pista({ web: 'youtube', destino_raro: true });
    if (!u.searchParams.get('next')) u.searchParams.set('next', location.pathname + location.search);
    // Lo mismo que hace el menú de YouTube antes de cambiar: la página recuerda con qué cuenta
    // estabas y, si al volver ve otra, la deshace. Hay que borrarle ese recuerdo y avisarle del cambio.
    try {
      sessionStorage.removeItem('stickiness_reload');
      sessionStorage.removeItem('session_logininfo');
      sessionStorage.setItem('from_switch_account', '1');
    } catch (e) {}
    location.href = u.href;
  }).catch(function(e){ pista({ web: 'youtube', error: String(e).slice(0, 80) }); });
})("__CORREO__");"#;

/// Páginas transparentes (solidez menor que 1 en Personalización): quita el COLOR de fondo a todos
/// los elementos de la web. Las imágenes, gráficos y logos no se tocan.
/// También le dice a Solus de qué color era el fondo de la página, para poder "devolverlo" poco a poco
/// con el deslizador de solidificación (ese color se pinta detrás de la página, no dentro).
/// Se enciende y apaga al vuelo con window.__solusTransparente(true/false).
const SCRIPT_TRANSPARENTE: &str = r#"(function(){
  if (window.top !== window) return;
  var activo = __ACTIVO__, ultimo = null;
  var s = document.createElement('style');
  // Los :not(#_s) no cambian a quién afecta (ningún elemento se llama así), pero le dan a la regla
  // más fuerza que cualquier regla normal de la web. Sin eso, YouTube (html[dark]) ganaba.
  var x = ':not(#_s):not(#_s):not(#_s):not(#_s):not(#_s)';
  s.textContent = '*' + x + ', *' + x + '::before, *' + x + '::after { background-color: transparent !important; }';
  s.media = activo ? 'all' : 'not all';
  var claro = document.createElement('style');
  claro.textContent = 'html, body { color: #e6e6e6 !important; }';
  claro.media = 'not all';
  function poner() {
    if (!document.documentElement) return;
    if (!s.isConnected) document.documentElement.appendChild(s);
    if (!claro.isConnected) document.documentElement.appendChild(claro);
  }
  function avisar() {
    if (!activo || !document.documentElement) return;
    var color = '';
    try {
      s.media = 'not all'; // Un instante sin nuestro estilo, para leer el color original
      var vacio = /^(transparent|rgba\(0, 0, 0, 0\))$/;
      var c = document.body ? getComputedStyle(document.body).backgroundColor : '';
      if (!c || vacio.test(c)) c = getComputedStyle(document.documentElement).backgroundColor;
      color = vacio.test(c) ? 'rgb(255, 255, 255)' : c;
      // Página sin fondo propio (páginas de error, texto simple) con letra oscura: al quitarle el
      // blanco de detrás, quedaría negro sobre negro. Se aclara solo la letra que no tiene color propio.
      var m = (getComputedStyle(document.body || document.documentElement).color.match(/\d+/g) || []).map(Number);
      var oscura = m.length >= 3 && (m[0] * 0.3 + m[1] * 0.59 + m[2] * 0.11) < 110;
      claro.media = vacio.test(c) && oscura ? 'all' : 'not all';
    } catch (e) {}
    s.media = 'all';
    if (color && color !== ultimo) { ultimo = color; try { window.ipc.postMessage('color_fondo:' + color); } catch (e) {} }
  }
  // Volver a leer el color dentro de un rato (la web puede tardar en cambiar de tema)
  var reloj = null;
  function luego() {
    if (!activo) return;
    clearTimeout(reloj);
    reloj = setTimeout(function(){ avisar(); setTimeout(avisar, 700); }, 80);
  }
  window.__solusTransparente = function(a) { activo = !!a; s.media = activo ? 'all' : 'not all'; if (!activo) claro.media = 'not all'; ultimo = null; avisar(); };
  window.__solusReleerColor = luego;
  poner();
  new MutationObserver(poner).observe(document, { childList: true, subtree: true });
  document.addEventListener('DOMContentLoaded', avisar);
  window.addEventListener('load', avisar);
  // Cambio de tema claro/oscuro: por la preferencia (Personalización > Tema) o porque la web
  // cambia sus clases o atributos (YouTube pone o quita "dark" en <html>)
  try { matchMedia('(prefers-color-scheme: dark)').addEventListener('change', luego); } catch (e) {}
  var vigilado = false;
  function vigilarTema() {
    if (vigilado || !document.body) return;
    vigilado = true;
    var mo = new MutationObserver(luego);
    var opciones = { attributes: true, attributeFilter: ['class', 'style', 'dark', 'data-theme', 'data-color-mode', 'theme'] };
    mo.observe(document.documentElement, opciones);
    mo.observe(document.body, opciones);
  }
  document.addEventListener('DOMContentLoaded', vigilarTema);
  window.addEventListener('load', vigilarTema);
})();"#;

/// YouTube solo mira el tema (claro/oscuro) al cargar: si cambias el tema con la página abierta,
/// no se entera. Si su tema no coincide con el nuevo, se recarga (en un video, desde el mismo segundo).
const SCRIPT_TEMA_YOUTUBE: &str = r#"(function(){
  if (window.top !== window || !/(^|\.)youtube\.com$/.test(location.hostname)) return;
  setTimeout(function(){
    var oscuro = matchMedia('(prefers-color-scheme: dark)').matches;
    if (oscuro === document.documentElement.hasAttribute('dark')) return;
    var u = new URL(location.href), v = document.querySelector('video');
    u.searchParams.delete('themeRefresh'); // Con esta marca, YouTube no vuelve a mirar el tema
    if (u.pathname === '/watch' && v && v.currentTime > 1) u.searchParams.set('t', Math.floor(v.currentTime) + 's');
    location.replace(u.href);
  }, 300);
})();"#;

/// Anuncios que ya vienen DENTRO de la página: le pide a Solus las reglas para
/// esconderlos y vigila las clases e ids nuevos para las reglas genéricas.
const SCRIPT_COSMETICO: &str = r#"(function(){
  if (window.top !== window || !window.ipc) return;
  function estilo(css) {
    if (!css) return;
    var st = document.createElement('style');
    st.textContent = css;
    (document.head || document.documentElement).appendChild(st);
  }
  window.__solusEstilo = estilo;
  window.__solusCosmetico = function(css, generico){
    estilo(css);
    if (!generico) return;
    var vistos = new Set(), clases = new Set(), ids = new Set(), reloj = null;
    function revisar(el) {
      if (el.id && !vistos.has('#' + el.id)) { vistos.add('#' + el.id); ids.add(el.id); }
      if (el.classList) el.classList.forEach(function(c){ if (!vistos.has('.' + c)) { vistos.add('.' + c); clases.add(c); } });
    }
    function mandar() {
      reloj = null;
      if (!clases.size && !ids.size) return;
      window.ipc.postMessage('clases:' + JSON.stringify({ u: location.href, c: Array.from(clases), i: Array.from(ids) }));
      clases.clear(); ids.clear();
    }
    function luego() { if (!reloj) reloj = setTimeout(mandar, 300); }
    function empezar() {
      document.querySelectorAll('[id],[class]').forEach(revisar);
      luego();
      new MutationObserver(function(cambios){
        cambios.forEach(function(m){
          m.addedNodes.forEach(function(n){
            if (n.nodeType === 1) { revisar(n); if (n.querySelectorAll) n.querySelectorAll('[id],[class]').forEach(revisar); }
          });
          if (m.type === 'attributes') revisar(m.target);
        });
        luego();
      }).observe(document.documentElement, { childList: true, subtree: true, attributes: true, attributeFilter: ['class', 'id'] });
    }
    if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', empezar); else empezar();
  };
  window.ipc.postMessage('cosmetico:' + location.href);
})();"#;

/// Se usa solo en una vista escondida que abre el menú de apps OFICIAL de Google
/// (el de los 9 puntitos). Lee la lista real de servicios con sus logos actuales.
const SCRIPT_CATALOGO: &str = r#"(function(){
  if (window.top === window) {
    // Página de Google: si abres su menú de apps (los 9 puntitos), ese menú vive en un
    // marco interno; nos manda su lista y aquí se la pasamos a Solus
    window.addEventListener('message', function(e){
      if (e.origin === 'https://ogs.google.com' && e.data && e.data.solusCatalogo && window.ipc) {
        window.ipc.postMessage('catalogo:' + JSON.stringify(e.data.solusCatalogo));
      }
    });
    if (location.hostname !== 'ogs.google.com') return;
  } else if (location.hostname !== 'ogs.google.com') {
    return;
  }
  // Busca el dibujo de un icono: una imagen, o un fondo CSS (Google a veces usa una
  // sola imagen grande con todos los logos, y muestra cada uno moviendo el fondo)
  function dibujo(a) {
    var img = a.querySelector('img');
    if (img && (img.currentSrc || img.src || '').indexOf('https://') === 0) return { icono: img.currentSrc || img.src };
    var todos = [a].concat([].slice.call(a.querySelectorAll('*')));
    for (var i = 0; i < todos.length; i++) {
      var cs = getComputedStyle(todos[i]);
      var m = (cs.backgroundImage || '').match(/url\(["']?(https:[^"')]+)["']?\)/);
      if (m) {
        return { icono: '', sprite: m[1], pos: cs.backgroundPosition, tam: cs.backgroundSize,
                 w: todos[i].offsetWidth, h: todos[i].offsetHeight };
      }
    }
    return null;
  }
  var ultimo = -1, estable = 0, veces = 0;
  var reloj = setInterval(function(){
    var apps = [], vistos = {};
    document.querySelectorAll('a[href]').forEach(function(a){
      var d = dibujo(a);
      var nombre = ((a.innerText || a.textContent || a.getAttribute('aria-label') || a.title || '').trim().split('\n')[0] || '').trim();
      var url = a.href || '';
      if (!d || !nombre || url.indexOf('https://') !== 0 || vistos[url]) return;
      vistos[url] = 1;
      d.nombre = nombre;
      d.url = url;
      apps.push(d);
    });
    if (apps.length === ultimo) estable++; else { estable = 0; ultimo = apps.length; }
    if ((apps.length >= 8 && estable >= 2) || ++veces > 20) {
      clearInterval(reloj);
      if (!apps.length) {
        // No encontramos nada: mandamos una pista de cómo está hecha la página (solo al registro)
        var pista = { enlaces: document.querySelectorAll('a').length, imagenes: document.querySelectorAll('img').length,
                      inicio: (document.body ? document.body.innerHTML : '').replace(/\s+/g, ' ').slice(0, 1200) };
        if (window.top === window && window.ipc) window.ipc.postMessage('catalogo_pista:' + JSON.stringify(pista));
        return;
      }
      if (window.top === window) window.ipc.postMessage('catalogo:' + JSON.stringify(apps));
      else window.top.postMessage({ solusCatalogo: apps }, '*');
    }
  }, 1000);
})();"#;

/// Número especial para la vista escondida que lee el catálogo de Google.
const ID_CATALOGO: u32 = u32::MAX - 1;

/// ¿Toca leer el catálogo de apps de Google? Como mucho una vez por semana, salga bien o mal.
/// `fecha` = última lectura buena, `intento` = último intento (segundos desde 1970; 0 = nunca).
/// Una hora "del futuro" (cambió el reloj del PC) no cuenta: así no bloquea las lecturas.
fn toca_catalogo(fecha: u64, intento: u64, ahora: u64) -> bool {
    const SEMANA: u64 = 7 * 86400;
    let ultima = [fecha, intento].into_iter().filter(|&t| t <= ahora).max().unwrap_or(0);
    ahora - ultima >= SEMANA
}
/// Número especial para las vistas escondidas que leen cookies de una cuenta.
#[cfg_attr(not(windows), allow(dead_code))]
const ID_COOKIES: u32 = u32::MAX - 2;
/// Vista escondida que lee la lista de cuentas de Google con sesión (espacio único).
const ID_LISTA_CUENTAS: u32 = u32::MAX - 3;

fn icono_ventana() -> Option<Icon> {
    // El sol synthwave de Solus, guardado como píxeles RGBA de 64x64
    const PIXELES: &[u8] = include_bytes!("../recursos/icono-64.rgba");
    Icon::from_rgba(PIXELES.to_vec(), 64, 64).ok()
}

/// Aviso que manda el motor si una vista se cae.
#[cfg(windows)]
fn aviso_caida(proxy: &EventLoopProxy<Ev>, id: u32) -> Arc<dyn Fn(bool, i32) + Send + Sync> {
    let p = Mutex::new(proxy.clone());
    Arc::new(move |entero, tipo| {
        if let Ok(p) = p.lock() {
            let _ = p.send_event(Ev::Caida(id, entero, tipo));
        }
    })
}

fn abrir_nueva_ventana(privada: bool) {
    abrir_solus(privada, false);
}

/// `reabierto` = Solus se reabre solo tras una caída del motor (no debe borrar tus cookies).
fn carpeta_actualizacion() -> PathBuf {
    config::carpeta_datos().with_file_name("actualizacion")
}

fn abrir_solus(privada: bool, reabierto: bool) {
    if let Ok(exe) = std::env::current_exe() {
        let mut cmd = std::process::Command::new(exe);
        if privada {
            cmd.arg("--privada");
        }
        if reabierto {
            cmd.arg("--reabierto");
        }
        let _ = cmd.spawn();
    }
}

/// Etiquetas que solo sirven para seguirte de una web a otra.
const ETIQUETAS_RASTREO: &[&str] = &[
    "fbclid", "gclid", "gclsrc", "dclid", "gbraid", "wbraid", "msclkid", "yclid", "twclid", "ttclid",
    "li_fat_id", "igshid", "mc_eid", "mc_cid", "mkt_tok", "_hsenc", "_hsmi", "__hsfp", "__hssc", "__hstc",
    "hsctatracking", "oly_anon_id", "oly_enc_id", "vero_id", "s_cid", "_openstat", "_ga", "_gl", "ref_src",
    "epik", "rdt_cid", "sccid", "srsltid",
];

/// Etiquetas que cada red social pone al compartir (quién lo compartió, desde qué app o teléfono).
/// Solo se quitan en esa red: en otras webs, nombres como "s" o "t" pueden ser algo útil.
/// Las que acaban en '*' valen como comienzo (p. ej. "__cft__[0]").
const ETIQUETAS_REDES: &[(&[&str], &[&str])] = &[
    (&["youtube.com", "youtu.be"], &["si", "feature"]),
    (&["spotify.com"], &["si", "nd", "dlsi"]),
    (&["instagram.com"], &["igsh", "igshid"]),
    (&["facebook.com", "fb.com", "fb.watch", "messenger.com"], &["mibextid", "__cft__*", "__tn__*", "rdid", "sfnsn"]),
    (&["threads.net", "threads.com"], &["xmt", "slof"]),
    (&["tiktok.com"], &["is_from_webapp", "sender_device", "sender_web_id", "share_app_id", "share_item_id",
        "share_link_id", "social_sharing", "u_code", "tt_from", "user_id", "timestamp", "_r", "_t", "_d"]),
    (&["x.com", "twitter.com"], &["s", "t"]),
    (&["reddit.com"], &["share_id", "rdt", "ref", "ref_source"]),
    (&["linkedin.com"], &["trk", "trackingid", "lipi", "midtoken", "midsig", "trkemail"]),
];

/// Quita de una dirección las etiquetas de rastreo (fbclid, gclid, utm_...).
/// Devuelve None si no había ninguna (lo normal).
fn limpiar_enlace(url: &str) -> Option<String> {
    if !url.starts_with("http") {
        return None;
    }
    let (sin_ancla, ancla) = match url.find('#') {
        Some(i) => (&url[..i], &url[i..]),
        None => (url, ""),
    };
    let (base, consulta) = sin_ancla.split_once('?')?;
    let host = bloqueo::host_de(url);
    let de_la_red: Vec<&str> = ETIQUETAS_REDES.iter()
        .filter(|(hosts, _)| hosts.iter().any(|h| host == *h || host.ends_with(&format!(".{h}"))))
        .flat_map(|(_, etiquetas)| etiquetas.iter().copied())
        .collect();
    let es_rastreo = |par: &&str| {
        let clave = par.split('=').next().unwrap_or("").to_lowercase();
        clave.starts_with("utm_") || ETIQUETAS_RASTREO.contains(&clave.as_str())
            || de_la_red.iter().any(|e| match e.strip_suffix('*') {
                Some(comienzo) => clave.starts_with(comienzo),
                None => clave == *e,
            })
    };
    let quedan: Vec<&str> = consulta.split('&').filter(|par| !es_rastreo(par)).collect();
    if quedan.len() == consulta.split('&').count() {
        return None;
    }
    let mut limpia = base.to_string();
    if !quedan.is_empty() {
        limpia.push('?');
        limpia.push_str(&quedan.join("&"));
    }
    limpia.push_str(ancla);
    Some(limpia)
}

/// "Enlaces trampa": al hacer clic en un enlace dentro de una red social, no vas directo a la web,
/// sino que pasas antes por una dirección suya que apunta en qué hiciste clic
/// (l.facebook.com/l.php?u=..., youtube.com/redirect?q=...). Si la dirección real va dentro,
/// se saca y se va directo. (t.co de X no la lleva dentro: con ese no se puede.)
/// Devuelve None si no es un enlace trampa (lo normal).
fn saltar_trampa(url: &str) -> Option<String> {
    if !url.starts_with("https://") && !url.starts_with("http://") {
        return None;
    }
    let host = bloqueo::host_de(url);
    let sin_ancla = url.split('#').next().unwrap_or(url);
    let (antes, consulta) = sin_ancla.split_once('?')?;
    let ruta = antes.splitn(4, '/').nth(3).unwrap_or("");
    // (host, ruta, etiqueta donde va la dirección real)
    let claves: &[&str] = match (host.as_str(), ruta) {
        ("l.facebook.com" | "lm.facebook.com" | "l.messenger.com", "l.php") => &["u"],
        ("l.instagram.com" | "l.threads.net" | "l.threads.com", "") => &["u"],
        ("www.youtube.com" | "youtube.com" | "m.youtube.com", "redirect") => &["q"],
        ("www.google.com" | "google.com", "url") => &["q", "url"],
        ("out.reddit.com", _) => &["url"],
        ("www.linkedin.com" | "linkedin.com", "redir/redirect" | "safety/go") => &["url"],
        _ => return None,
    };
    for par in consulta.split('&') {
        let (clave, valor) = par.split_once('=').unwrap_or((par, ""));
        if claves.contains(&clave) {
            let real = desescapar(valor);
            let minus = real.to_ascii_lowercase();
            // Solo direcciones web normales (nada de "javascript:" ni cosas raras)
            if (minus.starts_with("https://") || minus.starts_with("http://")) && !real.contains(char::is_whitespace) {
                return Some(real);
            }
        }
    }
    None
}

/// "Limpiar enlaces" encendido (lo mira el vigilante del portapapeles, que va en su propio hilo).
static LIMPIAR_COPIADOS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

/// Lo copiado desde Solus: si es un enlace y nada más, su versión limpia (sin enlace trampa ni etiquetas).
fn limpiar_copiado(texto: &str) -> Option<String> {
    if !LIMPIAR_COPIADOS.load(std::sync::atomic::Ordering::Relaxed) {
        return None;
    }
    let t = texto.trim();
    let minus = t.to_ascii_lowercase();
    if t.contains(char::is_whitespace) || !(minus.starts_with("https://") || minus.starts_with("http://")) {
        return None;
    }
    let real = saltar_trampa(t).unwrap_or_else(|| t.to_string());
    let limpio = limpiar_enlace(&real).unwrap_or(real);
    (limpio != t).then_some(limpio)
}

/// "%3A%2F%2F" → "://" (y "+" → espacio, como en los formularios).
fn desescapar(texto: &str) -> String {
    let hex = |c: u8| (c as char).to_digit(16).map(|d| d as u8);
    let b = texto.as_bytes();
    let mut salida = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let (Some(a), Some(c)) = (hex(b[i + 1]), hex(b[i + 2])) {
                salida.push(a * 16 + c);
                i += 3;
                continue;
            }
        }
        salida.push(if b[i] == b'+' { b' ' } else { b[i] });
        i += 1;
    }
    String::from_utf8_lossy(&salida).into_owned()
}

/// Direcciones de tu propia PC o red local (routers, impresoras...): ahí no se exige HTTPS.
fn host_local(host: &str) -> bool {
    host.is_empty()
        || !host.contains('.')
        || host.ends_with(".local")
        || host.ends_with(".localhost")
        || host.ends_with(".test")
        || host.parse::<std::net::Ipv4Addr>().is_ok()
        || host.starts_with('[')
}

/// La página de aviso cuando una web no tiene versión segura.
fn pagina_sin_https(url: &str, acento: &str) -> String {
    let limpio = |t: &str| t.chars().filter(|c| c.is_ascii_alphanumeric() || ".-_:#".contains(*c)).collect::<String>();
    let host = limpio(&bloqueo::host_de(url));
    let acento = limpio(acento);
    format!(
        r##"<!doctype html><html lang="es"><head><meta charset="utf-8"><title>Sin versión segura</title><style>
html,body{{height:100%;margin:0}}
body{{background:#141418;color:#e8e8ee;font-family:"Segoe UI",system-ui,sans-serif;display:grid;place-items:center}}
main{{max-width:460px;padding:28px 30px;text-align:center;border-radius:16px;
background-image:linear-gradient(rgba(20,20,24,.92),rgba(20,20,24,.92));box-shadow:0 10px 40px rgba(0,0,0,.45)}}
.sol{{width:72px;height:72px;border-radius:50%;margin:0 auto 22px;background:linear-gradient(#ffd23f,#ff7a1a 55%,#ff3d81);
-webkit-mask:repeating-linear-gradient(#000 0 9px,transparent 9px 12px) bottom/100% 45% no-repeat,linear-gradient(#000 0 0) top/100% 55% no-repeat}}
h1{{font-size:20px;margin:0 0 10px}}p{{color:#a9a9b6;line-height:1.5;margin:0 0 8px}}b{{color:#fff}}
nav{{margin-top:22px;display:flex;gap:10px;justify-content:center}}
button{{border:0;border-radius:8px;padding:9px 16px;font:inherit;font-size:13px;background-image:linear-gradient(#2c2c34,#2c2c34);color:#e8e8ee;cursor:pointer}}
button:hover{{filter:brightness(1.2)}}#seguro{{background-image:linear-gradient({acento},{acento});color:#1a0d05;font-weight:600}}#seguro:hover{{filter:brightness(1.1)}}
</style></head><body><main><div class="sol"></div>
<h1>Esta web no tiene versión segura</h1>
<p>Solus intentó abrir <b>{host}</b> con conexión cifrada (HTTPS) y no pudo.</p>
<p>Sin ella, cualquiera en tu red puede ver o cambiar lo que envías y recibes. No escribas contraseñas ni datos personales.</p>
<nav><button id="seguro">Reintentar versión segura</button><button id="seguir">Continuar sin protección</button></nav>
</main><script>
document.getElementById('seguro').onclick = () => window.ipc.postMessage('https_reintentar');
document.getElementById('seguir').onclick = () => window.ipc.postMessage('http_continuar');
</script></body></html>"##
    )
}

/// Páginas propias de Solus (Información, avisos) en inglés: se cambian sus frases.
/// (La interfaz y los menús se traducen en interfaz/idioma.js.)
const PAGINAS_EN: &[(&str, &str)] = &[
    ("<td>Versión</td>", "<td>Version</td>"),
    ("<td>Compilación</td>", "<td>Build</td>"),
    ("<td>Optimizada</td>", "<td>Optimized</td>"),
    ("<td>De pruebas</td>", "<td>Debug</td>"),
    ("<td>Ventana</td>", "<td>Window</td>"),
    ("<td>Normal</td>", "<td>Normal</td>"),
    ("<td>Privada</td>", "<td>Private</td>"),
    ("<td>Sistema</td>", "<td>System</td>"),
    ("<td>Lenguaje</td>", "<td>Language</td>"),
    ("<td>Idioma</td>", "<td>Language of Solus</td>"),
    ("<td>Motor</td>", "<td>Engine</td>"),
    ("<td>Versión del motor</td>", "<td>Engine version</td>"),
    ("<td>Cómo te presentas a las webs</td>", "<td>How you appear to websites</td>"),
    ("<td>La propia del motor (Edge WebView2)</td>", "<td>The engine's own (Edge WebView2)</td>"),
    ("<td>Ventanas y pestañas</td>", "<td>Windows and tabs</td>"),
    ("<td>Bloqueador</td>", "<td>Blocker</td>"),
    ("<td>Motor de Brave (adblock-rust) con listas de uBlock Origin y EasyList</td>", "<td>Brave's engine (adblock-rust) with uBlock Origin and EasyList lists</td>"),
    ("<td>Escudo (rastreadores)</td>", "<td>Shield (trackers)</td>"),
    ("<td>Bloquear anuncios</td>", "<td>Block ads</td>"),
    ("<td>Quitar molestias (avisos de cookies, chats...)</td>", "<td>Remove annoyances (cookie banners, chats...)</td>"),
    ("<td>Listas de anuncios y molestias descargadas</td>", "<td>Ad and annoyance lists downloaded</td>"),
    ("<td>Protección contra webs peligrosas</td>", "<td>Protection against dangerous sites</td>"),
    ("<td>Webs peligrosas en la lista</td>", "<td>Dangerous sites on the list</td>"),
    ("<td>Sin cargar</td>", "<td>Not loaded</td>"),
    ("<td>Siempre la versión segura (https)</td>", "<td>Always the secure version (https)</td>"),
    ("<td>Quitar etiquetas de rastreo de los enlaces</td>", "<td>Strip tracking tags from links</td>"),
    ("<td>Pedir a las webs que no vendan tus datos (GPC)</td>", "<td>Ask sites not to sell your data (GPC)</td>"),
    ("<td>Protección de rastreo del motor</td>", "<td>Engine tracking protection</td>"),
    ("<td>Estricta</td>", "<td>Strict</td>"),
    ("<td>Equilibrada</td>", "<td>Balanced</td>"),
    ("<td>Cookies de terceros</td>", "<td>Third-party cookies</td>"),
    ("<td>Bloqueadas</td>", "<td>Blocked</td>"),
    ("<td>Permitidas</td>", "<td>Allowed</td>"),
    ("<td>Ocultar tu PC (huella)</td>", "<td>Hide your PC (fingerprint)</td>"),
    ("<td>PC inventado distinto en cada web</td>", "<td>Different made-up PC on each site</td>"),
    ("<td>Ruido en dibujos y sonido</td>", "<td>Noise in drawing and sound</td>"),
    ("<td>Videollamadas sin mostrar tus IP</td>", "<td>Video calls without showing your IPs</td>"),
    ("<td>Filtro SmartScreen de Microsoft</td>", "<td>Microsoft SmartScreen filter</td>"),
    ("<td>DNS cifrado (Quad9)</td>", "<td>Encrypted DNS (Quad9)</td>"),
    ("<td>Autocompletar formularios</td>", "<td>Autofill forms</td>"),
    ("<td>Ofrecer guardar contraseñas</td>", "<td>Offer to save passwords</td>"),
    ("<td>Modo elegido al empezar</td>", "<td>Mode chosen at start</td>"),
    ("<td>Protección máxima</td>", "<td>Maximum protection</td>"),
    ("<td>Comodidad y protección</td>", "<td>Comfort and protection</td>"),
    ("<td>Sin elegir</td>", "<td>Not chosen</td>"),
    ("<td>Guardar historial</td>", "<td>Save history</td>"),
    ("<td>Días que se guarda el historial</td>", "<td>Days history is kept</td>"),
    ("<td>Webs en el historial</td>", "<td>Sites in history</td>"),
    ("<td>Conservar cookies al cerrar</td>", "<td>Keep cookies on close</td>"),
    ("<td>Guardar pestañas</td>", "<td>Save tabs</td>"),
    ("<td>Pestañas abiertas ahora</td>", "<td>Tabs open now</td>"),
    ("<td>Marcadores</td>", "<td>Bookmarks</td>"),
    ("<td>Cuentas de Google</td>", "<td>Google accounts</td>"),
    ("<td>Cuentas de Microsoft</td>", "<td>Microsoft accounts</td>"),
    ("<td>Cuentas</td>", "<td>Accounts</td>"),
    ("<td>Cada una en su espacio</td>", "<td>Each in its own space</td>"),
    ("<td>Un solo espacio</td>", "<td>One shared space</td>"),
    ("<td>Descargas</td>", "<td>Downloads</td>"),
    ("<td>Carpeta Descargas de Windows</td>", "<td>Windows Downloads folder</td>"),
    ("<td>Preguntar dónde guardar cada descarga</td>", "<td>Ask where to save each download</td>"),
    ("<td>Dónde se guarda</td>", "<td>Where it is stored</td>"),
    ("<td>Solo en tu PC, cifrado con tu usuario de Windows</td>", "<td>Only on your PC, encrypted with your Windows user</td>"),
    ("<td>Fondo</td>", "<td>Wallpaper</td>"),
    ("<td>Degradado de Solus</td>", "<td>Solus gradient</td>"),
    ("<td>Video</td>", "<td>Video</td>"),
    ("<td>GIF animado</td>", "<td>Animated GIF</td>"),
    ("<td>Imagen</td>", "<td>Image</td>"),
    ("<td>Fondos en tu biblioteca</td>", "<td>Wallpapers in your library</td>"),
    ("<td>Páginas transparentes</td>", "<td>Transparent pages</td>"),
    ("<td>Solidez de las páginas</td>", "<td>Page solidity</td>"),
    ("<td>Tema que se pide a las webs</td>", "<td>Theme requested from websites</td>"),
    ("<td>oscuro</td>", "<td>dark</td>"),
    ("<td>claro</td>", "<td>light</td>"),
    ("<td>Color de acento</td>", "<td>Accent color</td>"),
    ("<td>Fuente</td>", "<td>Font</td>"),
    ("<td>Ecualizador</td>", "<td>Equalizer</td>"),
    ("<td>Ajustes</td>", "<td>Settings</td>"),
    ("<td>Datos del motor (cookies, caché)</td>", "<td>Engine data (cookies, cache)</td>"),
    ("<td>Listas de protección</td>", "<td>Protection lists</td>"),
    ("<td>Programa</td>", "<td>Program</td>"),
    ("<td>Navegador predeterminado de Windows</td>", "<td>Default Windows browser</td>"),
    ("<td>Sí</td>", "<td>Yes</td>"),
    ("<td>No</td>", "<td>No</td>"),
    ("<td>Activado</td>", "<td>On</td>"),
    ("<td>Desactivado</td>", "<td>Off</td>"),
    ("<td>Activada</td>", "<td>On</td>"),
    ("<td>Desactivada</td>", "<td>Off</td>"),
    ("<td>Activadas</td>", "<td>On</td>"),
    ("<td>Desactivadas</td>", "<td>Off</td>"),
    ("<td class=\"si\">Sí</td>", "<td class=\"si\">Yes</td>"),
    ("<td class=\"si\">Activado</td>", "<td class=\"si\">On</td>"),
    ("<td class=\"si\">Activada</td>", "<td class=\"si\">On</td>"),
    ("<td class=\"si\">Activadas</td>", "<td class=\"si\">On</td>"),
    ("<td class=\"no\">No</td>", "<td class=\"no\">No</td>"),
    ("<td class=\"no\">Desactivado</td>", "<td class=\"no\">Off</td>"),
    ("<td class=\"no\">Desactivada</td>", "<td class=\"no\">Off</td>"),
    ("<td class=\"no\">Desactivadas</td>", "<td class=\"no\">Off</td>"),
    ("<title>Información de Solus</title>", "<title>About Solus</title>"),
    ("<p>Todo lo que hay dentro de tu navegador.</p>", "<p>Everything inside your browser.</p>"),
    ("<h2>Motor</h2>", "<h2>Engine</h2>"),
    ("<h2>Protección</h2>", "<h2>Protection</h2>"),
    ("<h2>Tus datos</h2>", "<h2>Your data</h2>"),
    ("<h2>Apariencia</h2>", "<h2>Appearance</h2>"),
    ("<h2>Carpetas</h2>", "<h2>Folders</h2>"),
    ("Configuración completa (archivo config.json)", "Full settings (config.json file)"),
    ("Autor anónimo · Hecho con Claude Code", "Anonymous author · Built with Claude Code"),
    (" (beta)</td>", " (beta)</td>"),
    ("(compilación ", "(build "),
    ("(actualizada ", "(updated "),
    ("<html lang=\"es\">", "<html lang=\"en\">"),
    ("<title>Sin versión segura</title>", "<title>No secure version</title>"),
    ("<h1>Esta web no tiene versión segura</h1>", "<h1>This site has no secure version</h1>"),
    ("<p>Solus intentó abrir <b>", "<p>Solus tried to open <b>"),
    ("</b> con conexión cifrada (HTTPS) y no pudo.</p>", "</b> with an encrypted connection (HTTPS) and couldn't.</p>"),
    ("<p>Sin ella, cualquiera en tu red puede ver o cambiar lo que envías y recibes. No escribas contraseñas ni datos personales.</p>", "<p>Without it, anyone on your network can see or change what you send and receive. Don't type passwords or personal data.</p>"),
    (">Reintentar versión segura<", ">Retry secure version<"),
    (">Continuar sin protección<", ">Continue without protection<"),
    ("<title>Web peligrosa</title>", "<title>Dangerous site</title>"),
    ("<h1>Solus ha detenido una web peligrosa</h1>", "<h1>Solus stopped a dangerous site</h1>"),
    ("</b> está en las listas públicas de webs de <b>estafa, phishing o virus</b>.</p>", "</b> is on public lists of <b>scam, phishing or malware</b> sites.</p>"),
    ("<p>Puede intentar robarte contraseñas o datos bancarios, o instalar algo dañino en tu PC.</p>", "<p>It may try to steal your passwords or bank details, or install something harmful on your PC.</p>"),
    (">Volver a lugar seguro<", ">Go back to safety<"),
    (">Entiendo el riesgo, continuar de todos modos<", ">I understand the risk, continue anyway<"),
];

fn en_idioma(html: String, ingles: bool) -> String {
    if !ingles {
        return html;
    }
    // La configuración completa (<pre>) no se toca
    let (antes, resto) = match html.find("<pre>") {
        Some(i) => html.split_at(i),
        None => (html.as_str(), ""),
    };
    let mut t = antes.to_string();
    for (es, en) in PAGINAS_EN {
        t = t.replace(es, en);
    }
    t + resto
}

/// Página de aviso de web peligrosa (lista de estafas, phishing y virus).
/// Texto seguro para meterlo en HTML.
fn esc(t: &str) -> String {
    t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Versión de Windows (solo se mira al abrir la página de información).
fn version_windows() -> String {
    let leer = |valor: &str| -> String {
        let mut cmd = std::process::Command::new("reg");
        cmd.args(["query", r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion", "/v", valor]);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000);
        }
        cmd.output().ok()
            .map(|s| String::from_utf8_lossy(&s.stdout).to_string())
            .and_then(|t| t.lines().find(|l| l.contains(valor)).and_then(|l| l.split("REG_SZ").nth(1)).map(|v| v.trim().to_string()))
            .unwrap_or_default()
    };
    let nombre = leer("ProductName");
    let version = leer("DisplayVersion");
    let compilacion = leer("CurrentBuild");
    // Windows 11 sigue diciendo "Windows 10" en el registro: se nota por la compilación
    let nombre = if compilacion.parse::<u32>().unwrap_or(0) >= 22000 { nombre.replace("Windows 10", "Windows 11") } else { nombre };
    let mut t = if nombre.is_empty() { "Windows".to_string() } else { nombre };
    if !version.is_empty() { t.push_str(&format!(" {version}")); }
    if !compilacion.is_empty() { t.push_str(&format!(" (compilación {compilacion})")); }
    t
}

/// Página "Información" (menú ⋯): todo sobre Solus, del motor a tus ajustes. Se hace al abrirla,
/// con lo que hay en ese momento, y no se queda nada funcionando detrás.
fn pagina_informacion(secciones: &[(&str, Vec<(String, String)>)], config_completa: &str) -> String {
    let mut cuerpo = String::new();
    for (titulo, filas) in secciones {
        cuerpo.push_str(&format!("<section><h2>{}</h2><table>", esc(titulo)));
        for (k, v) in filas {
            let clase = match v.as_str() { "Sí" | "Activada" | "Activado" | "Activadas" => " class=\"si\"", "No" | "Desactivada" | "Desactivado" | "Desactivadas" => " class=\"no\"", _ => "" };
            cuerpo.push_str(&format!("<tr><td>{}</td><td{clase}>{}</td></tr>", esc(k), esc(v)));
        }
        cuerpo.push_str("</table></section>");
    }
    format!(
        r##"<!doctype html><html lang="es"><head><meta charset="utf-8"><title>Información de Solus</title><style>
html,body{{margin:0}}
body{{color:#e8e8ec;font-family:"Segoe UI",system-ui,sans-serif;font-size:13.5px;padding:32px 16px 48px}}
main{{max-width:760px;margin:0 auto}}
header{{display:flex;align-items:center;gap:14px;margin-bottom:22px}}
header h1{{font-size:24px;font-weight:600;margin:0}}header p{{margin:2px 0 0;color:#a8a8b2}}
.beta{{font-size:11px;font-weight:700;letter-spacing:1.5px;padding:3px 8px;border-radius:6px;color:#111;background-image:linear-gradient(#ff9a3d,#ff7a1a)}}
section,details{{background-image:linear-gradient(rgba(20,20,26,.9),rgba(20,20,26,.9));border:1px solid rgba(255,255,255,.07);border-radius:12px;padding:14px 18px;margin-bottom:14px}}
h2{{font-size:12px;letter-spacing:1.4px;text-transform:uppercase;color:#ff9a3d;margin:0 0 8px;font-weight:700}}
table{{width:100%;border-collapse:collapse}}
td{{padding:6px 0;border-top:1px solid rgba(255,255,255,.05);vertical-align:top}}
tr:first-child td{{border-top:0}}
td:first-child{{color:#a8a8b2;width:46%;padding-right:12px}}
td:last-child{{word-break:break-word}}
.si{{color:#5fe08a}}.no{{color:#ff8a8a}}
summary{{cursor:pointer;font-size:12px;letter-spacing:1.4px;text-transform:uppercase;color:#ff9a3d;font-weight:700}}
pre{{font-family:Consolas,monospace;font-size:12px;white-space:pre-wrap;word-break:break-word;color:#c9c9d2;margin:12px 0 0;max-height:520px;overflow:auto}}
footer{{text-align:center;color:#8d8d97;font-size:12px;margin-top:22px}}
</style></head><body><main>
<header><div><h1>Solus <span class="beta">BETA</span></h1><p>Todo lo que hay dentro de tu navegador.</p></div></header>
{cuerpo}
<details><summary>Configuración completa (archivo config.json)</summary><pre>{}</pre></details>
<footer>Autor anónimo · Hecho con Claude Code</footer>
</main></body></html>"##,
        esc(config_completa)
    )
}

fn pagina_peligro(url: &str) -> String {
    let limpio = |t: &str| t.chars().filter(|c| c.is_ascii_alphanumeric() || ".-_:".contains(*c)).collect::<String>();
    let host = limpio(&bloqueo::host_de(url));
    format!(
        r##"<!doctype html><html lang="es"><head><meta charset="utf-8"><title>Web peligrosa</title><style>
html,body{{height:100%;margin:0}}
body{{background:#1a0f12;color:#f2e8ea;font-family:"Segoe UI",system-ui,sans-serif;display:grid;place-items:center}}
main{{max-width:480px;padding:28px 30px;text-align:center;border-radius:16px;
background-image:linear-gradient(rgba(26,15,18,.92),rgba(26,15,18,.92));box-shadow:0 10px 40px rgba(0,0,0,.45)}}
.escudo{{width:76px;height:76px;margin:0 auto 20px;color:#ff4d5e;filter:drop-shadow(0 0 12px rgba(255,77,94,.5))}}
h1{{font-size:21px;margin:0 0 10px}}p{{color:#c9b3b8;line-height:1.5;margin:0 0 8px}}b{{color:#fff}}
nav{{margin-top:24px;display:flex;flex-direction:column;gap:10px;align-items:center}}
button{{border:0;border-radius:8px;padding:10px 18px;font:inherit;font-size:14px;cursor:pointer}}
#volver{{background-image:linear-gradient(#45e48c,#2fc673);color:#06210f;font-weight:600;min-width:240px}}#volver:hover{{filter:brightness(1.08)}}
#seguir{{background:transparent;color:#a08a90;font-size:12px;text-decoration:underline}}#seguir:hover{{color:#ff4d5e}}
</style></head><body><main>
<svg class="escudo" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round">
<path d="M12 2.5l8 3v6c0 5-3.4 8.5-8 10.5-4.6-2-8-5.5-8-10.5v-6z"/><path d="M12 8v5M12 16.2v.1" stroke-linecap="round" stroke-width="2.2"/></svg>
<h1>Solus ha detenido una web peligrosa</h1>
<p><b>{host}</b> está en las listas públicas de webs de <b>estafa, phishing o virus</b>.</p>
<p>Puede intentar robarte contraseñas o datos bancarios, o instalar algo dañino en tu PC.</p>
<nav><button id="volver">Volver a lugar seguro</button><button id="seguir">Entiendo el riesgo, continuar de todos modos</button></nav>
</main><script>
document.getElementById('volver').onclick = () => window.ipc.postMessage('peligro_volver');
document.getElementById('seguir').onclick = () => window.ipc.postMessage('peligro_continuar');
</script></body></html>"##
    )
}

/// Video flotante: ¿la página tiene un video reproduciéndose (visible y con imagen)?
const SCRIPT_HAY_VIDEO: &str = r#"(function(){ return [...document.querySelectorAll('video')].some(function(v){ return !v.paused && !v.ended && v.readyState > 2 && v.videoWidth > 0; }); })()"#;

/// Video flotante: el video ocupa toda la ventanita, con una barra (al pasar el ratón) para volver,
/// cerrar, moverla y cambiarla de tamaño. Todo se deshace al salir (window.__solusFlotante.salir()).
const SCRIPT_FLOTANTE: &str = r##"(function(T){
  if (window.__solusFlotante) return;
  var vids = [].slice.call(document.querySelectorAll('video'));
  // (Todo con DOM normal: YouTube y otras webs bloquean innerHTML con "Trusted Types")
  var v = vids.filter(function(x){ return !x.paused && x.readyState > 2; })
    .sort(function(a, b){ return b.offsetWidth * b.offsetHeight - a.offsetWidth * a.offsetHeight; })[0] || vids[0];
  if (!v) return;
  var guardados = [];
  function poner(el, css) { guardados.push([el, el.getAttribute('style')]); el.style.cssText += css; }
  poner(v, ';position:fixed!important;left:0!important;top:0!important;right:auto!important;bottom:auto!important;width:100vw!important;height:100vh!important;max-width:none!important;max-height:none!important;min-width:0!important;min-height:0!important;margin:0!important;z-index:2147483646!important;background:#000!important;object-fit:contain!important;transform:none!important;');
  // Lo que envuelve al video no puede recortarlo ni taparlo
  for (var a = v.parentElement; a && a !== document.documentElement; a = a.parentElement) {
    var pos = getComputedStyle(a).position;
    poner(a, ';transform:none!important;filter:none!important;contain:none!important;will-change:auto!important;clip-path:none!important;overflow:visible!important;z-index:2147483646!important;' + (pos === 'static' ? 'position:relative!important;' : ''));
  }
  poner(document.documentElement, ';overflow:hidden!important;background:#000!important;');
  var envia = function(m){ try { window.ipc.postMessage('flotante:' + m); } catch (e) {} };
  var barra = document.createElement('div');
  barra.setAttribute('style', 'position:fixed;left:0;top:0;right:0;height:34px;z-index:2147483647;display:flex;align-items:center;gap:4px;padding:0 6px;background:linear-gradient(rgba(0,0,0,.75),rgba(0,0,0,0));opacity:0;transition:opacity .15s;cursor:move;font:13px "Segoe UI",sans-serif;color:#fff;user-select:none');
  var titulo = document.createElement('span');
  titulo.textContent = document.title;
  titulo.setAttribute('style', 'flex:1;min-width:0;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;opacity:.85');
  var NS = 'http://www.w3.org/2000/svg';
  function boton(trazo, ayuda, mensaje) {
    var b = document.createElement('button');
    b.title = ayuda;
    var s = document.createElementNS(NS, 'svg');
    var atributos = { viewBox: '0 0 16 16', width: '16', height: '16', fill: 'none', stroke: '#fff', 'stroke-width': '1.7', 'stroke-linecap': 'round', 'stroke-linejoin': 'round' };
    for (var k in atributos) s.setAttribute(k, atributos[k]);
    var camino = document.createElementNS(NS, 'path');
    camino.setAttribute('d', trazo);
    s.appendChild(camino);
    b.appendChild(s);
    b.setAttribute('style', 'width:28px;height:26px;border:0;border-radius:6px;background:rgba(255,255,255,.12);cursor:pointer;display:grid;place-items:center;padding:0');
    b.onmousedown = function(e){ e.stopPropagation(); };
    b.onclick = function(e){ e.stopPropagation(); if (mensaje) envia(mensaje); };
    return b;
  }
  barra.appendChild(titulo);
  barra.appendChild(boton('M9 3h4v4M13 3L8 8M7 4H3v9h9V9', T.volver, 'volver'));
  barra.appendChild(boton('M4 4l8 8M12 4l-8 8', T.cerrar, 'cerrar'));
  barra.onmousedown = function(e){ if (e.button === 0) envia('mover'); };
  // Controles de abajo: atrasar 10 s, pausar/seguir, adelantar 10 s, barra del video y tiempo
  var abajo = document.createElement('div');
  abajo.setAttribute('style', 'position:fixed;left:0;right:0;bottom:0;z-index:2147483647;display:flex;align-items:center;gap:6px;padding:16px 22px 7px 8px;background:linear-gradient(rgba(0,0,0,0),rgba(0,0,0,.8));opacity:0;transition:opacity .15s;font:12px "Segoe UI",sans-serif;color:#fff;user-select:none');
  abajo.onmousedown = function(e){ e.stopPropagation(); };
  function control(trazo, ayuda, accion, relleno) {
    var b = boton(trazo, ayuda, null);
    if (relleno) { b.firstChild.setAttribute('fill', '#fff'); b.firstChild.setAttribute('stroke', 'none'); }
    b.onclick = function(e){ e.stopPropagation(); accion(); };
    return b;
  }
  var reproducir = control('M5 3.2v9.6L12.5 8z', T.pausar, function(){ if (v.paused) v.play(); else v.pause(); }, true);
  var atras = control('M7.5 4.5L4 8l3.5 3.5M12 4.5L8.5 8l3.5 3.5', T.atras, function(){ v.currentTime = Math.max(0, v.currentTime - 10); });
  var adelante = control('M4 4.5L7.5 8 4 11.5M8.5 4.5L12 8l-3.5 3.5', T.adelante, function(){ v.currentTime = Math.min(v.duration || 0, v.currentTime + 10); });
  var barraVideo = document.createElement('input');
  barraVideo.type = 'range';
  barraVideo.min = 0; barraVideo.max = 1000; barraVideo.step = 1; barraVideo.value = 0;
  barraVideo.setAttribute('style', 'flex:1;min-width:40px;height:4px;accent-color:#ff7a1a;cursor:pointer;margin:0 4px');
  var tiempo = document.createElement('span');
  tiempo.setAttribute('style', 'white-space:nowrap;opacity:.9;font-variant-numeric:tabular-nums');
  var arrastrandoBarra = false;
  barraVideo.oninput = function(){ arrastrandoBarra = true; if (v.duration) v.currentTime = barraVideo.value / 1000 * v.duration; };
  barraVideo.onchange = function(){ arrastrandoBarra = false; };
  function reloj(s) {
    if (!isFinite(s)) return '--:--';
    s = Math.floor(s);
    var h = Math.floor(s / 3600), m = Math.floor(s % 3600 / 60), x = s % 60;
    return (h ? h + ':' + (m < 10 ? '0' : '') : '') + m + ':' + (x < 10 ? '0' : '') + x;
  }
  function pintar() {
    if (v.duration && !arrastrandoBarra) barraVideo.value = Math.round(v.currentTime / v.duration * 1000);
    tiempo.textContent = reloj(v.currentTime) + ' / ' + reloj(v.duration);
    var icono = reproducir.firstChild.firstChild;
    icono.setAttribute('d', v.paused ? 'M5 3.2v9.6L12.5 8z' : 'M4.5 3h2.6v10H4.5zM8.9 3h2.6v10H8.9z');
    reproducir.title = v.paused ? T.reproducir : T.pausar;
  }
  ['timeupdate', 'play', 'pause', 'durationchange', 'seeked'].forEach(function(n){ v.addEventListener(n, pintar); });
  pintar();
  abajo.appendChild(atras);
  abajo.appendChild(reproducir);
  abajo.appendChild(adelante);
  abajo.appendChild(barraVideo);
  abajo.appendChild(tiempo);
  var esquina = document.createElement('div');
  esquina.title = T.tamano;
  esquina.setAttribute('style', 'position:fixed;right:0;bottom:0;width:18px;height:18px;z-index:2147483647;cursor:nwse-resize;opacity:0;transition:opacity .15s;background:linear-gradient(135deg,transparent 50%,rgba(255,255,255,.6) 50%)');
  esquina.onmousedown = function(e){ if (e.button === 0) { e.preventDefault(); envia('redimensionar'); } };
  var mostrar = function(s){ barra.style.opacity = s; esquina.style.opacity = s; abajo.style.opacity = s; };
  document.documentElement.addEventListener('mouseenter', function(){ mostrar(1); });
  document.documentElement.addEventListener('mouseleave', function(){ mostrar(0); });
  var dobleClic = function(e){ e.preventDefault(); e.stopPropagation(); envia('volver'); };
  v.addEventListener('dblclick', dobleClic, true);
  document.documentElement.appendChild(barra);
  document.documentElement.appendChild(abajo);
  document.documentElement.appendChild(esquina);
  mostrar(1);
  setTimeout(function(){ if (!document.documentElement.matches(':hover')) mostrar(0); }, 3000);
  window.__solusFlotante = {
    salir: function(){
      for (var i = guardados.length - 1; i >= 0; i--) {
        var el = guardados[i][0], s = guardados[i][1];
        if (s === null) el.removeAttribute('style'); else el.setAttribute('style', s);
      }
      v.removeEventListener('dblclick', dobleClic, true);
      ['timeupdate', 'play', 'pause', 'durationchange', 'seeked'].forEach(function(n){ v.removeEventListener(n, pintar); });
      barra.remove(); abajo.remove(); esquina.remove();
      delete window.__solusFlotante;
    },
    pausar: function(){ v.pause(); }
  };
})(__TEXTOS__);"##;

/// Convierte lo que escribes en la barra en una dirección o una búsqueda.
/// Buscadores que se pueden elegir con el botón del principio de la barra de direcciones.
/// "url" es la dirección de búsqueda (se le añade lo que escribiste) y "icono", su logo.
const BUSCADORES: &str = r#"[
  { "nombre": "DuckDuckGo", "url": "https://duckduckgo.com/?q=", "icono": "https://duckduckgo.com/favicon.ico" },
  { "nombre": "Google", "url": "https://www.google.com/search?q=", "icono": "https://www.google.com/favicon.ico" },
  { "nombre": "Bing", "url": "https://www.bing.com/search?q=", "icono": "https://www.bing.com/favicon.ico" },
  { "nombre": "Brave Search", "url": "https://search.brave.com/search?q=", "icono": "https://search.brave.com/favicon.ico" },
  { "nombre": "Startpage", "url": "https://www.startpage.com/do/search?q=", "icono": "https://www.startpage.com/favicon.ico" },
  { "nombre": "Ecosia", "url": "https://www.ecosia.org/search?q=", "icono": "https://www.ecosia.org/favicon.ico" }
]"#;

fn a_direccion(texto: &str, buscador: &str) -> String {
    let t = texto.trim();
    let tiene_esquema = ["http://", "https://", "file://", "about:", "data:"]
        .iter()
        .any(|p| t.to_lowercase().starts_with(p));
    if tiene_esquema {
        return t.to_string();
    }
    // Direcciones de tu propia PC o red local: sin https
    let local = ["localhost", "127.", "192.168.", "10."].iter().any(|p| t.starts_with(p));
    if local && !t.contains(' ') {
        return format!("http://{t}");
    }
    let parece_web = !t.contains(' ') && t.contains('.');
    if parece_web {
        return format!("https://{t}");
    }
    let mut q = String::new();
    for b in t.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => q.push(b as char),
            b' ' => q.push('+'),
            _ => q.push_str(&format!("%{b:02X}")),
        }
    }
    format!("{buscador}{q}")
}

// ---------------------------------------------------------------------
//  La aplicación
// ---------------------------------------------------------------------
impl App {
    fn js(&self, codigo: &str) {
        let _ = self.interfaz.evaluate_script(codigo);
    }

    fn incognito(&self) -> bool {
        self.privada || self.config["privacidad"]["incognito"].as_bool().unwrap_or(true)
    }

    /// Le cuenta a la barra qué buscador usar (su logo y su nombre) y si hay uno "solo para la siguiente".
    fn enviar_buscador(&self) {
        let datos = self.datos_buscador();
        self.js(&format!("navegador.buscador({datos})"));
    }

    fn datos_buscador(&self) -> Value {
        json!({ "lista": serde_json::from_str::<Value>(BUSCADORES).unwrap_or(json!([])),
                "actual": self.config["buscador"].as_str().unwrap_or("https://duckduckgo.com/?q="),
                "temporal": self.buscador_temporal })
    }

    /// La línea es un ecualizador: que escuche el sonido de Solus. Si no, que deje de escuchar.
    fn revisar_ecualizador(&self) {
        let t = &self.config["tema"];
        let quiere = t["forma_linea"] == "ecualizador" && t["linea"].as_bool() != Some(false);
        let mut actual = self.ecualizador.borrow_mut();
        let encendido = actual.as_ref().is_some_and(|a| a.load(std::sync::atomic::Ordering::SeqCst));
        if quiere && !encendido {
            let proxy = Mutex::new(self.proxy.clone());
            *actual = Some(audio::arrancar(Box::new(move |franjas| {
                if let Ok(p) = proxy.lock() {
                    let _ = p.send_event(Ev::Ecualizador(franjas));
                }
            })));
        } else if !quiere {
            if let Some(a) = actual.take() {
                a.store(false, std::sync::atomic::Ordering::SeqCst);
            }
        }
    }

    fn enviar_config(&self) {
        let datos = json!({ "config": self.config, "privada": self.privada });
        self.js(&format!("navegador.config({datos})"));
        self.enviar_actualizacion();
        self.revisar_ecualizador();
    }

    /// Al cerrar la última ventana: si hay una versión nueva descargada, se instala ahora.
    fn instalar_al_salir(&mut self) {
        #[cfg(windows)]
        if !self.privada && self.config["actualizaciones"]["automaticas"].as_bool().unwrap_or(true)
            && carpeta_actualizacion().join("lista.txt").exists() && !config::otras_abiertas()
        {
            // Solus ya se está cerrando: fuera las páginas (que no siga sonando nada) y la ventana
            self.ocultar_menu();
            self.ventana.set_visible(false);
            self.flotante = None;
            self.pestanas.clear();
            actualizador::instalar_avisando(&carpeta_actualizacion(), self.config["idioma"].as_str().unwrap_or("en"), true);
        }
    }

    /// El aviso de versión nueva (o de que Solus se acaba de actualizar), en la barra.
    fn enviar_actualizacion(&self) {
        use actualizador::Aviso::*;
        let datos = match &self.actualizacion {
            Some(Descargando(v)) => json!({ "tipo": "descargando", "version": v }),
            Some(Lista(v)) => json!({ "tipo": "lista", "version": v }),
            Some(Disponible(v)) => json!({ "tipo": "disponible", "version": v }),
            Some(Instalada(v)) => json!({ "tipo": "instalada", "version": v }),
            None => Value::Null,
        };
        self.js(&format!("navegador.actualizacion({datos})"));
    }

    /// "Abrir con las pestañas de antes" (menú ⋯, apagado por defecto)
    fn restaurar_activo(&self) -> bool {
        !self.privada && self.config["sesion"]["restaurar"].as_bool().unwrap_or(false)
    }

    /// Guarda qué pestañas hay abiertas. `ya` = sin esperar (al cerrar Solus); si no,
    /// como mucho una vez cada 10 segundos.
    fn guardar_sesion(&self, ya: bool) {
        if !self.restaurar_activo() {
            return;
        }
        if !ya && self.ultima_sesion.get().is_some_and(|t| t.elapsed() < Duration::from_secs(10)) {
            return;
        }
        self.ultima_sesion.set(Some(Instant::now()));
        let con_web: Vec<&Pestana> = self.pestanas.iter().filter(|p| p.url.starts_with("http")).collect();
        let activa = con_web.iter().position(|p| p.id == self.activa).unwrap_or(0);
        let lista: Vec<sesion::Guardada> = con_web
            .iter()
            .map(|p| sesion::Guardada { url: p.url.clone(), titulo: p.titulo.clone(), cuenta: p.cuenta.clone() })
            .collect();
        sesion::guardar(&lista, activa);
    }

    /// Al abrir Solus: las pestañas de la última vez. Solo se carga la que estabas viendo;
    /// las demás aparecen con su nombre y se cargan al hacerles clic. Devuelve false si no había.
    fn restaurar_sesion(&mut self) -> bool {
        if !self.restaurar_activo() {
            return false;
        }
        let Some((lista, activa)) = sesion::cargar() else { return false };
        let mut id_activa = None;
        for (i, p) in lista.into_iter().enumerate() {
            let id = self.siguiente_id;
            self.siguiente_id += 1;
            let cuenta = if self.separadas() { p.cuenta } else { None };
            self.pestanas.push(Pestana { id, url: p.url, titulo: p.titulo, cargando: false, zoom: 1.0, vista: None, cuenta,
                reemplazo: None, cuenta_anterior: None, oculta_desde: None, dormida: false, color_fondo: String::new(), forzar_cuenta: false });
            if i == activa {
                id_activa = Some(id);
            }
        }
        config::registrar(&format!("pestañas de antes: {} restauradas", self.pestanas.len()));
        if let Some(id) = id_activa {
            self.activar(id); // (activar carga la que se ve)
        }
        true
    }

    fn enviar_estado(&self) {
        self.guardar_sesion(false); // Si "pestañas de antes" está encendido (como mucho cada 10 s)
        let lista: Vec<Value> = self
            .pestanas
            .iter()
            .map(|p| {
                let (bloqueados, alerta) = self.bloqueo.resumen(p.id);
                json!({ "id": p.id, "url": p.url, "titulo": p.titulo, "cargando": p.cargando,
                        "bloqueados": bloqueados, "alerta": alerta, "cuenta": p.cuenta, "fondo": p.color_fondo,
                        "marcada": !p.url.is_empty() && self.marcadores.buscar_url(&p.url).is_some(),
                        "liberada": p.vista.is_none() && p.url.starts_with("http") })
            })
            .collect();
        self.js(&format!("navegador.estado({})", json!({ "pestanas": lista, "activa": self.activa })));
        let titulo = self.pestanas.iter().find(|p| p.id == self.activa).map(|p| p.titulo.as_str()).unwrap_or("");
        let nombre = if self.privada { "Solus (privado)" } else { "Solus" };
        self.ventana.set_title(&if titulo.is_empty() { nombre.to_string() } else { format!("{titulo} — {nombre}") });
    }

    /// Recuerda el tamaño y posición "normales" mientras la ventana no está maximizada.
    fn anotar_rect_normal(&mut self) {
        if self.maximizada() || self.pantalla_completa.is_some() || self.ventana.is_minimized() {
            return;
        }
        if let Ok(pos) = self.ventana.outer_position() {
            self.rect_normal = Some((pos, self.ventana.inner_size()));
        }
    }

    /// Guarda cómo está la ventana, para abrirla igual la próxima vez.
    fn guardar_estado_ventana(&mut self, forzar: bool) {
        if !forzar && self.ultimo_guardado_ventana.elapsed() < Duration::from_secs(1) {
            return;
        }
        self.ultimo_guardado_ventana = Instant::now();
        let normal = self.max_propio.or(self.rect_normal);
        let Some((pos, tam)) = normal else { return };
        config::guardar_ventana(&json!({
            "x": pos.x, "y": pos.y, "ancho": tam.width, "alto": tam.height,
            "maximizada": self.maximizada(),
        }));
    }

    fn maximizada(&self) -> bool {
        self.ventana.is_maximized() || self.max_propio.is_some()
    }

    /// Botón de maximizar / doble clic en la barra.
    fn alternar_maximizar(&mut self) {
        if self.ventana.is_maximized() {
            self.ventana.set_maximized(false);
        } else if let Some((pos, tam)) = self.max_propio.take() {
            self.ventana.set_outer_position(pos);
            self.ventana.set_inner_size(tam);
        } else if self.barra_tareas_oculta() {
            if let (Ok(fuera), Ok(dentro), Some(m)) =
                (self.ventana.outer_position(), self.ventana.inner_position(), self.ventana.current_monitor())
            {
                self.max_propio = Some((fuera, self.ventana.inner_size()));
                // La ventana tiene un borde invisible (para la sombra y para redimensionar):
                // colocamos la parte VISIBLE justo en la esquina de la pantalla
                let (dx, dy) = (dentro.x - fuera.x, dentro.y - fuera.y);
                let esquina = m.position();
                self.ventana.set_outer_position(PhysicalPosition::new(esquina.x - dx, esquina.y - dy));
                self.ventana.set_inner_size(m.size());
            } else {
                self.ventana.set_maximized(true);
            }
        } else {
            self.ventana.set_maximized(true);
        }
        self.acomodar();
        self.enviar_ventana();
    }

    fn barra_tareas_oculta(&self) -> bool {
        #[cfg(windows)]
        return motor::barra_tareas_oculta();
        #[cfg(not(windows))]
        return false;
    }

    fn enviar_ventana(&self) {
        let e = json!({ "maximizado": self.maximizada(), "minimizado": self.ventana.is_minimized() });
        self.js(&format!("navegador.ventana({e})"));
    }

    fn tamano(&self) -> LogicalSize<f64> {
        self.ventana.inner_size().to_logical(self.ventana.scale_factor())
    }

    /// Coloca la interfaz (toda la ventana) y la página activa (debajo de la barra).
    fn acomodar(&self) {
        // Minimizada, la ventana "mide cero". Si se encogieran las páginas, al volver habría que
        // redibujarlo todo y se vería negro un par de segundos: mejor no tocarlas.
        if self.ventana.is_minimized() {
            return;
        }
        let t = self.tamano();
        let _ = self.interfaz.set_bounds(Rect {
            position: LogicalPosition::new(0.0, 0.0).into(),
            size: LogicalSize::new(t.width, t.height).into(),
        });
        // Borde fino alrededor de la página para poder redimensionar la ventana
        let m = if self.maximizada() || self.pantalla_completa.is_some() { 0.0 } else { 4.0 };
        let caja = Rect {
            position: LogicalPosition::new(m, self.alto_barra).into(),
            size: LogicalSize::new((t.width - 2.0 * m).max(1.0), (t.height - self.alto_barra - m).max(1.0)).into(),
        };
        let completa = Rect {
            position: LogicalPosition::new(0.0, 0.0).into(),
            size: LogicalSize::new(t.width, t.height).into(),
        };
        let flotando = self.flotante.as_ref().map(|f| f.id);
        for p in &self.pestanas {
            if Some(p.id) == flotando {
                continue; // Está en la ventanita flotante
            }
            if let Some(v) = &p.vista {
                let en_completa = self.pantalla_completa == Some(p.id) && p.id == self.activa;
                let _ = v.set_bounds(if en_completa { completa } else { caja });
                let _ = v.set_visible(p.id == self.activa && !self.bienvenida);
            }
        }
    }

    fn crear_vista(&mut self, id: u32, url: &str, cuenta: Option<&str>) -> Option<WebView> {
        let gpc = self.config["privacidad"]["senal_gpc"].as_bool().unwrap_or(true);
        let firma_comun = self.config["privacidad"]["firma_comun"].as_bool().unwrap_or(true);
        let incognito = self.incognito();
        let unico = !self.privada && !self.separadas(); // Todas las cuentas en un solo espacio
        let transparentes = self.transparentes();
        let config = self.config.clone();
        let (p1, p2, p3, p4) = (self.proxy.clone(), self.proxy.clone(), self.proxy.clone(), self.proxy.clone());
        let p5 = Mutex::new(self.proxy.clone());
        let bloqueo = self.bloqueo.clone();
        let (dir_pin, pins) = (protocolo::carpeta_interfaz(), self.pinboards.clone());
        let base = constructor(&mut self.contexto, &config);
        // Cada cuenta en su propio contenedor (cookies y sesiones separadas)
        #[cfg(windows)]
        let base = match cuenta {
            Some(c) if !self.privada => {
                use wry::WebViewBuilderExtWindows;
                base.with_profile_name(cuentas::contenedor(c))
            }
            _ => base,
        };
        #[cfg(not(windows))]
        let _ = cuenta;
        let base = match cuenta {
            _ if cuenta.is_some() || unico => {
                base.with_initialization_script(SCRIPT_CUENTA).with_initialization_script(SCRIPT_CATALOGO)
            }
            _ => base,
        };
        // Ocultar tu PC a las webs (componentes inventados y ruido)
        let huella = script_huella(&config, &self.semilla);
        let base = match &huella {
            Some(script) => base.with_initialization_script(script.replace("\"__ARRIBA__\"", "\"\"")),
            None => base,
        };
        // Páginas transparentes (ver SCRIPT_TRANSPARENTE): el script va siempre, encendido o apagado
        let base = if id < ID_LISTA_CUENTAS {
            base.with_initialization_script(SCRIPT_TRANSPARENTE.replace("__ACTIVO__", if transparentes { "true" } else { "false" }))
        } else {
            base
        };
        // Bloqueo de anuncios dentro de las páginas
        let anuncios = self.config["privacidad"]["bloqueador"].as_bool().unwrap_or(true)
            && self.config["privacidad"]["anuncios"].as_bool().unwrap_or(true);
        let base = if anuncios {
            base.with_initialization_script(SCRIPT_COSMETICO)
        } else {
            base
        };
        self.bloqueo.navegacion(id, url);
        // Si un enlace lleva a una web de Google/Microsoft y aquí no está tu cuenta de ese
        // tipo, la pestaña se "muda" al contenedor de tu cuenta activa
        let (rutas, mudanza, mi_cuenta, privada, escudo) =
            (self.rutas.clone(), Mutex::new(self.proxy.clone()), cuenta.map(String::from), self.privada, self.bloqueo.clone());
        let limpiar = self.config["privacidad"]["limpiar_enlaces"].as_bool().unwrap_or(true);
        let solo_https = self.config["privacidad"]["solo_https"].as_bool().unwrap_or(true);
        let (intentos, permitidos) = (self.https_intentos.clone(), self.http_permitidos.clone());
        let (peligro, peligro_activo, peligro_permitidas) =
            (self.peligro.clone(), self.peligro_activo.clone(), self.peligro_permitidas.clone());
        let (indice_google, unico_cuentas) = (self.indice_compartido.clone(), unico);
        let base = base.with_navigation_handler(move |destino| {
            // Solo en pestañas de verdad (no en las vistas escondidas)
            if id < ID_COOKIES {
                let pedir = |ev: Ev| {
                    if let Ok(p) = mudanza.lock() {
                        let _ = p.send_event(ev);
                    }
                };
                // Webs peligrosas (estafa, phishing, virus): no se abren; se avisa primero
                if peligro_activo.load(std::sync::atomic::Ordering::Relaxed) && destino.starts_with("http") {
                    let host = bloqueo::host_de(&destino);
                    let permitida = peligro_permitidas.lock().map(|p| p.contains(&host)).unwrap_or(false);
                    if !permitida && peligro.es_peligrosa(&host) {
                        pedir(Ev::Peligro(id, destino.clone()));
                        return false;
                    }
                }
                // Un enlace que ENTRA en un servicio de Google desde otra web (p. ej. a Gmail desde un
                // correo o a Drive desde un chat): que abra con tu cuenta activa de la tira, no con la
                // que Google tenga por defecto. Dentro del mismo servicio no se toca nada.
                if unico_cuentas && destino.starts_with("https://") && !destino.contains("authuser=") && !destino.contains("/u/") {
                    let host = bloqueo::host_de(&destino);
                    let n = indice_google.load(std::sync::atomic::Ordering::Relaxed);
                    if bloqueo::dominio_base(&host) == "google.com" && host != "accounts.google.com"
                        && n != u64::MAX && n > 0 && escudo.pagina_de(id) != host
                    {
                        pedir(Ev::Navegar(id, con_authuser(&destino, n)));
                        return false;
                    }
                }
                // Enlaces limpios: fuera los "enlaces trampa" de las redes sociales y las etiquetas que te
                // siguen de una web a otra (la dirección real vuelve a pasar por aquí: webs peligrosas, etc.)
                if limpiar {
                    if let Some(real) = saltar_trampa(&destino) {
                        pedir(Ev::Navegar(id, real));
                        return false;
                    }
                    if let Some(limpia) = limpiar_enlace(&destino) {
                        pedir(Ev::Navegar(id, limpia));
                        return false;
                    }
                }
                // Solo HTTPS: siempre se intenta primero la versión segura
                if solo_https {
                    if let Some(resto) = destino.strip_prefix("http://") {
                        let host = bloqueo::host_de(&destino);
                        let permitido = permitidos.lock().map(|p| p.contains(&host)).unwrap_or(false);
                        if !host_local(&host) && !permitido {
                            if let Ok(mut i) = intentos.lock() {
                                if i.get(&id).is_some_and(|u| bloqueo::host_de(u) == host) {
                                    // Ya lo intentamos y la propia web nos devuelve a la insegura
                                    i.remove(&id);
                                    pedir(Ev::SinHttps(id, destino.clone()));
                                } else {
                                    i.insert(id, destino.clone());
                                    pedir(Ev::Navegar(id, format!("https://{resto}")));
                                }
                            }
                            return false;
                        }
                    }
                }
            }
            escudo.navegacion(id, &destino); // La página principal nunca se bloquea
            if privada {
                return true;
            }
            let Some(proveedor) = cuentas::proveedor_de(&bloqueo::host_de(&destino)) else { return true };
            if unico_cuentas && proveedor == "google" && mi_cuenta.is_some() {
                // Una pestaña del espacio de una cuenta de Microsoft va a Google: al espacio general
                if let Ok(p) = mudanza.lock() {
                    let _ = p.send_event(Ev::Mudar(id, destino));
                }
                return false;
            }
            let Some(cuenta_activa) = rutas.lock().ok().and_then(|r| r.get(proveedor).cloned()) else { return true };
            if mi_cuenta.as_deref() == Some(cuenta_activa.as_str()) {
                return true;
            }
            if let Ok(p) = mudanza.lock() {
                let _ = p.send_event(Ev::Mudar(id, destino));
            }
            false
        });
        let base = match firma_chrome().filter(|_| config["privacidad"]["firma_comun"].as_bool().unwrap_or(true)) {
            Some(firma) => base.with_user_agent(firma),
            None => base,
        };
        // La dirección se carga al final, cuando el escudo ya está enganchado (ver más abajo)
        let vista = base
            .with_incognito(incognito)
            .with_visible(false)
            .with_devtools(true)
            .with_initialization_script(script_pagina(gpc, firma_comun))
            .with_document_title_changed_handler(move |t| {
                let _ = p1.send_event(Ev::Titulo(id, t));
            })
            .with_on_page_load_handler(move |e, url| {
                let _ = p2.send_event(Ev::Carga(id, matches!(e, PageLoadEvent::Started), url));
            })
            .with_new_window_req_handler(move |url, _| {
                let _ = p3.send_event(Ev::AbrirEnPestana(id, url)); // Ventanas emergentes → pestaña nueva
                NewWindowResponse::Deny
            })
            .with_ipc_handler(move |req| {
                let _ = p4.send_event(Ev::Atajo(id, req.into_body()));
            })
            // Tableros (pinboards): su página y sus imágenes, en http://pin.localhost
            .with_asynchronous_custom_protocol("pin".into(), move |_, req, resp| {
                protocolo::manejar_pin(&dir_pin, &pins, req, resp)
            })
            .build_as_child(&self.ventana);
        let vista = match vista {
            Ok(v) => {
                config::registrar(&format!("vista creada pestaña={id} cuenta={cuenta:?}"));
                v
            }
            Err(e) => {
                config::registrar(&format!("ERROR al crear vista pestaña={id} cuenta={cuenta:?}: {e:?}"));
                return None;
            }
        };

        // El bloqueador de rastreadores se engancha al motor de Windows
        #[cfg(windows)]
        {
            use wry::WebViewExtWindows;
            let aviso_proxy = Mutex::new(self.proxy.clone());
            let aviso: motor::Aviso = Arc::new(move |_id| {
                if let Ok(p) = aviso_proxy.lock() {
                    let _ = p.send_event(Ev::Bloqueado);
                }
            });
            motor::instalar(vista.webview(), vista.environment(), id, self.bloqueo.clone(), aviso, gpc, firma_comun);
            if id < ID_COOKIES {
                motor::scriptlets_al_navegar(&vista.webview(), id, self.bloqueo.clone());
            }
            motor::ajustar_formularios(
                &vista.webview(),
                config["privacidad"]["autocompletar"].as_bool().unwrap_or(false),
                config["privacidad"]["guardar_contrasenas"].as_bool().unwrap_or(false),
            );
            motor::nivel_rastreo(&vista.webview(), config["privacidad"]["rastreo_estricto"].as_bool().unwrap_or(true));
            motor::tema_paginas(&vista.webview(), config["paginas"]["tema"].as_str().unwrap_or("auto"));
            if transparentes && id < ID_LISTA_CUENTAS {
                let _ = vista.set_background_color((0, 0, 0, 0)); // La vista deja ver tu fondo
            }
            // (Solo en pestañas: las vistas escondidas de Solus no lo necesitan)
            if let Some(script) = huella.filter(|_| id < ID_LISTA_CUENTAS) {
                motor::ocultar_en_trabajadores(&vista.webview(), script);
            }
            motor::vigilar(vista.webview(), aviso_caida(&self.proxy, id));
            // Permisos: NUNCA se conceden solos. Se niegan, el escudo te avisa y, si los permites ahí,
            // la siguiente petición se concede (el motor ya no guarda el "no" por su cuenta)
            motor::olvidar_permisos_guardados(&vista.webview());
            motor::vigilar_permisos(&vista.webview(), Arc::new(move |clave| {
                if bloqueo.permiso(id, clave) {
                    return true;
                }
                if let Ok(p) = p5.lock() {
                    let _ = p.send_event(Ev::Permiso);
                }
                false
            }));
            // Las descargas las lleva Solus (panel de descargas), no la ventanita de Edge
            if id < ID_LISTA_CUENTAS {
                let p = Mutex::new(self.proxy.clone());
                motor::vigilar_descargas(&vista.webview(), Arc::new(move |d| {
                    if let Ok(p) = p.lock() {
                        let _ = p.send_event(Ev::Descarga(d));
                    }
                }));
            }
            let nav_proxy = Mutex::new(self.proxy.clone());
            motor::vigilar_navegacion(
                vista.webview(),
                Arc::new(move |bien| {
                    if let Ok(p) = nav_proxy.lock() {
                        let _ = p.send_event(Ev::NavTerminada(id, bien));
                    }
                }),
            );
            let pc_proxy = Mutex::new(self.proxy.clone());
            motor::vigilar_pantalla_completa(
                vista.webview(),
                Arc::new(move |completa| {
                    if let Ok(p) = pc_proxy.lock() {
                        let _ = p.send_event(Ev::PantallaCompleta(id, completa));
                    }
                }),
            );
            // Clic derecho sobre un enlace: "Abrir vínculo en segundo plano"
            if id < ID_LISTA_CUENTAS {
                if let Ok(mut i) = motor::IDIOMA.write() {
                    *i = config["idioma"].as_str().unwrap_or("en").to_string();
                }
                let fondo_proxy = Mutex::new(self.proxy.clone());
                motor::menu_segundo_plano(&vista.webview(), Arc::new(move |url| {
                    if let Ok(p) = fondo_proxy.lock() {
                        let _ = p.send_event(Ev::AbrirEnFondo(id, url));
                    }
                }));
            }
        }
        // Ahora sí: la primera petición de la pestaña ya pasa por el escudo, lleva la señal GPC
        // y la firma común (antes salía sin ellas, porque la carga empezaba antes de engancharlo)
        let _ = vista.load_url(url);
        Some(vista)
    }

    fn nueva_pestana(&mut self, url: Option<String>) {
        self.nueva_pestana_en(url, None);
    }

    /// Pestaña nueva, opcionalmente dentro del contenedor de una cuenta.
    fn nueva_pestana_en(&mut self, url: Option<String>, cuenta: Option<String>) {
        self.nueva_pestana_con(url, cuenta, true);
    }

    /// `al_frente` = false: la pestaña se abre y carga detrás; sigues viendo la que tenías.
    fn nueva_pestana_con(&mut self, url: Option<String>, cuenta: Option<String>, al_frente: bool) {
        // Un enlace trampa que se abre en pestaña nueva: directo a la web de verdad
        let url = match url {
            Some(u) if self.config["privacidad"]["limpiar_enlaces"].as_bool().unwrap_or(true) => {
                let real = saltar_trampa(&u).unwrap_or(u);
                Some(limpiar_enlace(&real).unwrap_or(real))
            }
            otra => otra,
        };
        // Webs de Google/Microsoft: directo con tu cuenta activa de ese tipo
        // (en espacio único, solo las cuentas de Microsoft tienen espacio propio)
        let de_microsoft = cuenta.as_deref().and_then(|c| self.cuentas.buscar(c)).is_some_and(|c| c["proveedor"] == "microsoft");
        let cuenta = if self.separadas() || de_microsoft { cuenta } else { None };
        let cuenta = match &url {
            Some(u) => self.contenedor_para(u, cuenta),
            None => cuenta,
        };
        let id = self.siguiente_id;
        self.siguiente_id += 1;
        let vista = url.as_deref().and_then(|u| self.crear_vista(id, u, cuenta.as_deref()));
        let url = url.unwrap_or_default();
        self.pestanas.push(Pestana { id, url, titulo: String::new(), cargando: vista.is_some(), zoom: 1.0, vista, cuenta, reemplazo: None, cuenta_anterior: None, oculta_desde: None, dormida: false, color_fondo: String::new(), forzar_cuenta: false });
        if al_frente {
            self.activar(id);
        } else {
            self.aligerar_escondidas(); // Cuenta como escondida desde ya (se duerme y libera como las demás)
            self.enviar_estado();
        }
    }

    /// ¿Cada cuenta en su propio espacio aislado? (por defecto no: un solo espacio para todas)
    fn separadas(&self) -> bool {
        self.config["privacidad"]["cuentas_separadas"].as_bool().unwrap_or(false)
    }

    /// Los espacios del motor que existen: el general y, si van separadas, el de cada cuenta.
    fn espacios(&self) -> Vec<String> {
        let mut espacios = vec![String::new()];
        if let Some(l) = self.cuentas.datos()["lista"].as_array() {
            // Separadas: todas las cuentas. Espacio único: solo las de Microsoft tienen espacio propio
            let separadas = self.separadas();
            espacios.extend(
                l.iter()
                    .filter(|c| separadas || c["proveedor"] == "microsoft")
                    .filter_map(|c| c["id"].as_str().map(String::from)),
            );
        }
        espacios
    }

    fn actualizar_rutas(&self) {
        if let Ok(mut r) = self.rutas.lock() {
            // En el espacio único no hay rutas: ninguna web se "muda" a otro contenedor
            *r = if self.separadas() {
                self.cuentas.rutas()
            } else {
                // Espacio único: solo Microsoft se "muda" (al espacio de tu cuenta de Microsoft activa)
                self.cuentas.rutas().into_iter().filter(|(tipo, _)| tipo == "microsoft").collect()
            };
        }
    }

    /// Espacio único: si la dirección es de un servicio de Google y tienes varias cuentas,
    /// le indica a Google con cuál entrar (tu cuenta activa). YouTube va por su puerta de cambio
    /// de cuenta (ver youtube_con_cuenta).
    fn con_cuenta(&self, url: &str) -> String {
        let host = bloqueo::host_de(url);
        let varias = self.cuentas.datos()["lista"].as_array().is_some_and(|l| l.iter().filter(|c| c["proveedor"] == "google").count() > 1);
        // YouTube: directo con la cuenta de la tira (sin entrar primero con la que él recuerde)
        if !self.privada && !self.separadas() && varias && url.starts_with("https://")
            && matches!(host.as_str(), "youtube.com" | "www.youtube.com" | "m.youtube.com")
            && !url.contains("/signin") && !url.contains("authuser=")
        {
            if let Some(n) = self.indice_google() {
                return youtube_con_cuenta(url, n);
            }
        }
        if self.privada || self.separadas() || !varias || !url.starts_with("https://")
            || bloqueo::dominio_base(&host) != "google.com" || host == "accounts.google.com"
            || url.contains("authuser=") || url.contains("/u/")
        {
            return url.to_string();
        }
        match self.indice_google() {
            Some(n) => con_authuser(url, n),
            None => url.to_string(),
        }
    }

    /// El número que Google le da a tu cuenta de Google activa (ver Cuentas::poner_indice).
    fn indice_google(&self) -> Option<u64> {
        let id = self.cuentas.activa_de("google")?["id"].as_str()?.to_string();
        self.cuentas.indice(&id)
    }

    /// Espacio único: tocaste otra cuenta en la tira. Si la pestaña activa está en un servicio
    /// de Google, se recarga ya con esa cuenta (igual que el selector de cuentas de Google).
    /// Google distingue tus cuentas por un número, que va en la dirección ("authuser").
    /// YouTube va aparte: se le pide a la propia página su lista de cuentas (SCRIPT_CAMBIO_YOUTUBE).
    fn cambiar_cuenta_en_pagina(&mut self) {
        if self.privada || self.separadas() {
            return;
        }
        let id = self.activa;
        let Some(url) = self.pestanas.iter().find(|p| p.id == id).map(|p| p.url.clone()) else { return };
        let host = bloqueo::host_de(&url);
        if cuentas::proveedor_de(&host) != Some("google") {
            return;
        }
        let Some(n) = self.indice_google() else {
            config::registrar("cambio de cuenta: aún no se sabe el número de esa cuenta");
            self.ultima_lectura_cuentas = None;
            self.leer_cuentas_google();
            return;
        };
        if bloqueo::dominio_base(&host) == "youtube.com" {
            let Some(correo) = self.cuentas.activa_de("google").and_then(|c| c["correo"].as_str().map(|x| x.to_lowercase())) else { return };
            config::registrar("cambio de cuenta en la página (youtube)");
            self.js_pestana(id, &SCRIPT_CAMBIO_YOUTUBE.replace("\"__CORREO__\"", &json!(correo).to_string()));
            return;
        }
        let destino = con_authuser(&url, n);
        config::registrar(&format!("cambio de cuenta en la página (google, número={n})"));
        self.bloqueo.navegacion(id, &destino);
        if let Some(v) = self.pestanas.iter().find(|p| p.id == id).and_then(|p| p.vista.as_ref()) {
            let _ = v.load_url(&destino);
        }
    }

    /// ¿En qué contenedor debe abrirse esta dirección?
    /// Webs de Google → tu cuenta de Google activa; de Microsoft → tu cuenta de Microsoft activa.
    /// Otras webs: se quedan donde estaban.
    fn contenedor_para(&self, url: &str, actual: Option<String>) -> Option<String> {
        if self.privada {
            return None;
        }
        if !self.separadas() {
            // Espacio único para todo, SALVO Microsoft: cada cuenta de Microsoft vive en su propio
            // espacio (Microsoft solo admite una cuenta abierta a la vez; así se cambia al instante).
            // Las webs de Google vuelven al espacio general, que es donde están sus sesiones.
            return match cuentas::proveedor_de(&bloqueo::host_de(url)) {
                Some("microsoft") => self.rutas.lock().ok().and_then(|r| r.get("microsoft").cloned()).or(actual),
                Some("google") => None,
                _ => actual,
            };
        }
        let destino = cuentas::proveedor_de(&bloqueo::host_de(url))
            .and_then(|p| self.rutas.lock().ok().and_then(|r| r.get(p).cloned()));
        destino.or(actual)
    }

    fn enviar_cuentas(&self) {
        self.actualizar_rutas();
        // Para los enlaces que entran en Google desde otra web (ver crear_vista)
        self.indice_compartido.store(self.indice_google().unwrap_or(u64::MAX), std::sync::atomic::Ordering::Relaxed);
        let mut datos = self.cuentas.datos().clone();
        datos["privada"] = json!(self.privada);
        self.js(&format!("navegador.cuentas({datos})"));
    }

    fn activar(&mut self, id: u32) {
        if !self.pestanas.iter().any(|p| p.id == id) {
            return;
        }
        if self.pantalla_completa.is_some_and(|pc| pc != id) {
            self.pantalla_completa = None;
            self.ventana.set_fullscreen(None);
        }
        let anterior = self.activa;
        if self.flotante.as_ref().is_some_and(|f| f.id == id) {
            self.devolver_flotante(id); // Vuelves a la pestaña que flotaba: el video vuelve a su sitio
        }
        self.activa = id;
        if anterior != id {
            self.quizas_flotar(anterior);
        }
        // ¿Es una pestaña de antes que aún no se cargó? Se carga ahora, al verla
        let sin_cargar = self.pestanas.iter().find(|p| p.id == id)
            .filter(|p| p.vista.is_none() && p.url.starts_with("http"))
            .map(|p| (p.url.clone(), p.cuenta.clone()));
        if let Some((url, cuenta)) = sin_cargar {
            let vista = self.crear_vista(id, &url, cuenta.as_deref());
            if let Some(p) = self.pestanas.iter_mut().find(|p| p.id == id) {
                p.cargando = vista.is_some();
                p.vista = vista;
            }
        }
        self.acomodar();
        self.aligerar_escondidas();
        self.enviar_estado();
        match self.pestanas.iter().find(|p| p.id == id).and_then(|p| p.vista.as_ref()) {
            Some(v) => {
                let _ = v.focus();
            }
            None => self.enfocar_barra(),
        }
    }

    /// La pestaña que ves usa la memoria normal; las escondidas, la mínima.
    /// (Se llama cada vez que cambias de pestaña.)
    fn aligerar_escondidas(&mut self) {
        #[cfg(windows)]
        {
            use wry::WebViewExtWindows;
            let activa = self.activa;
            let flotando = self.flotante.as_ref().map(|f| f.id);
            for p in &mut self.pestanas {
                let Some(v) = &p.vista else { continue };
                if Some(p.id) == flotando {
                    continue; // La estás viendo en la ventanita: ni se aligera ni se duerme
                }
                if p.id == activa {
                    if p.oculta_desde.take().is_some() {
                        motor::memoria_baja(&v.webview(), false);
                    }
                    if std::mem::take(&mut p.dormida) {
                        motor::despertar(&v.webview());
                    }
                } else if p.oculta_desde.is_none() {
                    p.oculta_desde = Some(Instant::now());
                    motor::memoria_baja(&v.webview(), true);
                }
            }
        }
    }

    /// Duerme las pestañas que llevan 5 minutos escondidas. Las que suenan (tu música) o siguen
    /// cargando no se tocan: se vuelven a mirar un minuto después.
    /// Devuelve cuándo toca revisar otra vez (None = no hay nada pendiente).
    fn dormir_pestanas(&mut self) -> Option<Instant> {
        const ESPERA: Duration = Duration::from_secs(300);
        let mut proxima: Option<Instant> = None;
        // Segunda fase: las que llevan MUCHO rato sin verse se liberan del todo (se recargan al volver)
        let liberar = self.tiempo_liberar();
        let hay_descargas = self.descargas.iter().any(|d| d["estado"] == "en_curso");
        let mut a_liberar: Vec<u32> = Vec::new();
        #[cfg(windows)]
        {
            use wry::WebViewExtWindows;
            let ahora = Instant::now();
            let flotando = self.flotante.as_ref().map(|f| f.id);
            for p in &mut self.pestanas {
                if Some(p.id) == flotando {
                    continue;
                }
                let (Some(v), Some(desde)) = (&p.vista, p.oculta_desde) else { continue };
                if p.dormida {
                    let Some(l) = liberar else { continue };
                    let mut toca = desde + l;
                    if toca <= ahora {
                        // No se liberan: si hay una descarga en marcha (se cortaría), si no es una web normal
                        // (avisos, la página de Información...) o si está a medio cambiar de cuenta
                        let especial = !p.url.starts_with("http") || self.avisos_peligro.contains_key(&p.id)
                            || self.avisos_http.contains_key(&p.id) || p.reemplazo.is_some();
                        if hay_descargas || especial {
                            toca = ahora + Duration::from_secs(120);
                            p.oculta_desde = Some(toca - l);
                        } else {
                            a_liberar.push(p.id);
                            continue;
                        }
                    }
                    proxima = Some(proxima.map_or(toca, |x| x.min(toca)));
                    continue;
                }
                let mut toca = desde + ESPERA;
                if toca <= ahora {
                    if p.cargando || p.reemplazo.is_some() || motor::suena(&v.webview()) {
                        p.oculta_desde = Some(ahora - ESPERA + Duration::from_secs(60));
                        toca = ahora + Duration::from_secs(60);
                    } else {
                        motor::dormir(&v.webview());
                        p.dormida = true;
                        config::registrar(&format!("pestaña {} dormida", p.id));
                        continue;
                    }
                }
                proxima = Some(proxima.map_or(toca, |x| x.min(toca)));
            }
        }
        for id in a_liberar {
            self.liberar_pestana(id);
        }
        if let Some(desde) = self.lectores_desde {
            let limite = desde + Duration::from_secs(45);
            if Instant::now() >= limite {
                self.lectores_desde = None;
                if let Some(v) = self.lector_cuentas.take() {
                    config::registrar("la lectura de cuentas de Google no contestó: vista cerrada");
                    self.soltar_vista(v, None);
                }
                if let Some((c, v)) = self.lector_catalogo.take() {
                    config::registrar("el catálogo de Google no contestó: vista cerrada");
                    self.soltar_vista(v, c);
                }
            } else if self.lector_cuentas.is_some() || self.lector_catalogo.is_some() {
                proxima = Some(proxima.map_or(limite, |x| x.min(limite)));
            } else {
                self.lectores_desde = None;
            }
        }
        proxima
    }

    /// Cuánto tiempo sin ver una pestaña para liberarla (menú ⋯ > "Liberar pestañas sin usar").
    /// None = nunca. Por defecto, 15 minutos (config::LIBERAR_MINUTOS).
    fn tiempo_liberar(&self) -> Option<Duration> {
        let m = self.config["pestanas"]["liberar_minutos"].as_u64().unwrap_or(config::LIBERAR_MINUTOS);
        (m > 0).then(|| Duration::from_secs(m.max(5) * 60))
    }

    /// Suelta la página de una pestaña escondida: su memoria vuelve al sistema. La pestaña sigue
    /// en la barra con su nombre, y al pulsarla la web se vuelve a cargar (como al abrir Solus).
    fn liberar_pestana(&mut self, id: u32) {
        if id == self.activa {
            return;
        }
        let Some(p) = self.pestanas.iter_mut().find(|p| p.id == id) else { return };
        let Some(vista) = p.vista.take() else { return };
        p.dormida = false;
        p.oculta_desde = None;
        p.cargando = false;
        let cuenta = p.cuenta.clone();
        self.soltar_vista(vista, cuenta);
        config::registrar(&format!("pestaña {id} liberada (llevaba mucho rato sin verse)"));
        self.enviar_estado();
    }

    fn enfocar_barra(&self) {
        let _ = self.interfaz.focus();
        self.js("navegador.enfocarBarra()");
    }

    fn cerrar(&mut self, id: u32) {
        if self.flotante.as_ref().is_some_and(|f| f.id == id) {
            self.flotante = None; // La ventanita se va con su pestaña
        }
        let Some(i) = self.pestanas.iter().position(|p| p.id == id) else { return };
        let mut cerrada = self.pestanas.remove(i); // Al soltar la vista, su memoria se libera
        config::registrar(&format!("pestaña cerrada {id} cuenta={:?} tenía_vista={}", cerrada.cuenta, cerrada.vista.is_some()));
        self.bloqueo.olvidar_pestana(id);
        self.avisos_http.remove(&id);
        if let Ok(mut i) = self.https_intentos.lock() {
            i.remove(&id);
        }
        // Si era la última vista de su contenedor, se queda como guardián
        if let Some(v) = cerrada.vista.take() {
            self.soltar_vista(v, cerrada.cuenta.clone());
        }
        if let Some(v) = cerrada.reemplazo.take() {
            self.soltar_vista(v, cerrada.cuenta.clone());
        }
        if let Some(c) = &cerrada.cuenta {
            let otra_la_usa = self.pestanas.iter().any(|p| p.cuenta.as_ref() == Some(c));
            if !otra_la_usa && self.cuentas.es_pendiente(c) {
                self.cuentas.quitar(c);
                self.enviar_cuentas();
            }
        }
        if !cerrada.url.is_empty() {
            self.cerradas.retain(|(u, _)| *u != cerrada.url);
            self.cerradas.insert(0, (cerrada.url, cerrada.titulo));
            self.cerradas.truncate(20);
        }
        if self.pestanas.is_empty() {
            // Era la única: en vez de cerrar Solus, abrimos una pestaña nueva
            self.nueva_pestana(None);
            return;
        }
        if self.activa == id {
            let j = i.min(self.pestanas.len() - 1);
            let siguiente = self.pestanas[j].id;
            self.activar(siguiente);
        } else {
            self.enviar_estado();
        }
    }

    /// Suelta una vista. Si era la última de un contenedor de cuenta, no se destruye:
    /// se queda escondida y en blanco como "guardián" de ese contenedor (el registro
    /// mostró que el motor se caía cuando un contenedor se quedaba sin vistas).
    fn soltar_vista(&mut self, vista: WebView, cuenta: Option<String>) {
        let Some(c) = cuenta else { return }; // Sin cuenta: se suelta y listo
        let en_uso = self.pestanas.iter().any(|p| p.cuenta.as_ref() == Some(&c) && p.vista.is_some());
        if en_uso || self.guardianes.contains_key(&c) {
            return;
        }
        let _ = vista.set_visible(false);
        let _ = vista.load_url("about:blank");
        config::registrar(&format!("guardián creado para cuenta={c}"));
        self.guardianes.insert(c, vista);
    }

    fn mover_activa(&mut self, paso: i32) {
        let n = self.pestanas.len() as i32;
        if let Some(i) = self.pestanas.iter().position(|p| p.id == self.activa) {
            let j = ((i as i32 + paso).rem_euclid(n)) as usize;
            let id = self.pestanas[j].id;
            self.activar(id);
        }
    }

    fn navegar(&mut self, texto: &str) {
        let buscador = self.config["buscador"].as_str().unwrap_or("https://duckduckgo.com/?q=").to_string();
        let mut url = a_direccion(texto, &buscador);
        // ¿Era una búsqueda y elegiste otro buscador solo para esta vez? Se usa y se olvida
        if let Some(temporal) = self.buscador_temporal.clone().filter(|_| url.starts_with(&buscador)) {
            url = a_direccion(texto, &temporal);
            self.buscador_temporal = None;
            self.enviar_buscador();
        }
        let url = self.con_cuenta(&url);
        let id = self.activa;
        self.marcar_forzar_cuenta(id, &url);
        let actual = self.pestanas.iter().find(|p| p.id == id).and_then(|p| p.cuenta.clone());
        let destino = self.contenedor_para(&url, actual.clone());
        if destino != actual {
            // Cambia de contenedor: la pestaña se rehace con la cuenta correcta
            self.mudar(id, &url, destino);
            return;
        }
        let tiene_vista = self.pestanas.iter().find(|p| p.id == id).is_some_and(|p| p.vista.is_some());
        if tiene_vista {
            self.bloqueo.navegacion(id, &url);
            if let Some(v) = self.pestanas.iter().find(|p| p.id == id).and_then(|p| p.vista.as_ref()) {
                let _ = v.load_url(&url);
            }
        } else {
            let cuenta = self.pestanas.iter().find(|p| p.id == id).and_then(|p| p.cuenta.clone());
            let vista = self.crear_vista(id, &url, cuenta.as_deref());
            if let Some(p) = self.pestanas.iter_mut().find(|p| p.id == id) {
                p.vista = vista;
            }
        }
        if let Some(p) = self.pestanas.iter_mut().find(|p| p.id == id) {
            p.url = url;
            p.cargando = true;
        }
        self.activar(id);
    }

    /// La vista que está cargando en esa pestaña (la nueva, si se está mudando de cuenta).
    fn vista_cargando(&self, id: u32) -> Option<&WebView> {
        let p = self.pestanas.iter().find(|p| p.id == id)?;
        p.reemplazo.as_ref().or(p.vista.as_ref())
    }

    /// Muestra el aviso "esta web no tiene versión segura" en esa pestaña.
    fn avisar_sin_https(&mut self, id: u32, url: String) {
        let acento = self.config["tema"]["acento"].as_str().unwrap_or("#ff7a1a").to_string();
        let ingles = self.ingles();
        if let Some(v) = self.vista_cargando(id) {
            let _ = v.load_html(&en_idioma(pagina_sin_https(&url, &acento), ingles));
            self.avisos_http.insert(id, url);
        }
    }

    /// Una web peligrosa: en su lugar, la página de aviso (con "Volver" y "Continuar bajo mi riesgo").
    fn avisar_peligro(&mut self, id: u32, url: String) {
        let anterior = self.pestanas.iter().find(|p| p.id == id).map(|p| p.url.clone()).unwrap_or_default();
        let aviso = en_idioma(pagina_peligro(&url), self.ingles());
        config::registrar("web peligrosa: aviso mostrado"); // (sin decir cuál: el registro no guarda qué visitas)
        if let Some(v) = self.vista_cargando(id) {
            let _ = v.load_html(&aviso);
            self.avisos_peligro.insert(id, (url, anterior));
        } else {
            // Pestaña sin cargar (nueva): se crea su vista con el aviso
            let vista = self.crear_vista(id, "about:blank", None);
            if let Some(v) = &vista {
                let _ = v.load_html(&aviso);
            }
            if let Some(p) = self.pestanas.iter_mut().find(|p| p.id == id) {
                p.vista = vista;
            }
            self.avisos_peligro.insert(id, (url, anterior));
            self.acomodar();
        }
    }

    /// Botones del aviso de web peligrosa. Devuelve true si el mensaje era para esto.
    fn al_aviso_peligro(&mut self, id: u32, mensaje: &str) -> bool {
        if mensaje != "peligro_volver" && mensaje != "peligro_continuar" {
            return false;
        }
        let Some((url, anterior)) = self.avisos_peligro.remove(&id) else { return true }; // Solo vale desde el aviso
        if mensaje == "peligro_continuar" {
            // Bajo tu responsabilidad: esa web queda permitida hasta que cierres Solus
            if let Ok(mut p) = self.peligro_permitidas.lock() {
                p.insert(bloqueo::host_de(&url));
            }
            config::registrar("web peligrosa: el usuario decidió continuar");
            if let Some(v) = self.vista_cargando(id) {
                let _ = v.load_url(&url);
            }
        } else if anterior.starts_with("http") && !self.peligro.es_peligrosa(&bloqueo::host_de(&anterior)) {
            // Volver a donde estabas
            if let Some(v) = self.vista_cargando(id) {
                let _ = v.load_url(&anterior);
            }
        } else {
            // No había dónde volver: la pestaña se cierra (si era la única, queda una nueva)
            self.cerrar(id);
        }
        true
    }

    /// Botones de la página de aviso. Devuelve true si el mensaje era para esto.
    fn al_aviso_https(&mut self, id: u32, mensaje: &str) -> bool {
        if mensaje != "http_continuar" && mensaje != "https_reintentar" {
            return false;
        }
        let Some(url) = self.avisos_http.remove(&id) else { return true }; // Solo vale desde el aviso
        if mensaje == "http_continuar" {
            if let Ok(mut p) = self.http_permitidos.lock() {
                p.insert(bloqueo::host_de(&url));
            }
        }
        // Al reintentar, la dirección pasa otra vez por "solo HTTPS", que prueba la versión segura
        if let Some(v) = self.vista_cargando(id) {
            let _ = v.load_url(&url);
        }
        true
    }

    /// ¿Toca borrar las cookies? (al cerrar, o al abrir si Solus se cerró mal)
    fn toca_limpiar(&self) -> bool {
        cfg!(windows)
            && !config::con_error() // Si no se pudo leer tu configuración, nunca se borra nada
            && !self.incognito()
            && !self.config["privacidad"]["conservar_cookies"].as_bool().unwrap_or(false)
            && !config::otras_abiertas()
    }

    /// Borra las cookies y datos de webs de TODOS los espacios: el general y el de cada cuenta.
    /// Las cuentas también se olvidan (ya no tienen sesión): la próxima vez empiezas sin ninguna.
    fn limpiar_todo(&mut self) {
        #[cfg(windows)]
        {
            for espacio in self.espacios() {
                let Some(vista) = self.vista_de_espacio(&espacio) else { continue };
                self.limpiezas += 1;
                let proxy = self.proxy.clone();
                motor::limpiar_espacio(
                    &vista,
                    Box::new(move || {
                        let _ = proxy.send_event(Ev::Limpio);
                    }),
                );
            }
            // Sin cookies ya no hay sesión: las cuentas salen de la lista
            // (sus contenedores se borran del disco la próxima vez que abras Solus)
            let ids: Vec<String> = self.cuentas.datos()["lista"]
                .as_array()
                .map(|l| l.iter().filter_map(|c| c["id"].as_str().map(String::from)).collect())
                .unwrap_or_default();
            for id in ids {
                self.cuentas.quitar(&id);
            }
        }
    }

    /// Rehace la vista de una pestaña dentro de otro contenedor (otra cuenta).
    /// Para que no se note un salto, la página anterior se queda a la vista mientras
    /// la nueva carga escondida, y se cambian cuando la nueva termina.
    fn mudar(&mut self, id: u32, url: &str, cuenta: Option<String>) {
        let Some(i) = self.pestanas.iter().position(|p| p.id == id) else { return };
        self.bloqueo.nueva_pagina(id, url);
        let vista = self.crear_vista(id, url, cuenta.as_deref());
        let p = &mut self.pestanas[i];
        if p.vista.is_some() {
            p.reemplazo = vista;
            p.cuenta_anterior = p.cuenta.clone();
        } else {
            p.vista = vista;
        }
        p.cuenta = cuenta;
        p.url = url.to_string();
        p.cargando = true;
        config::registrar(&format!("pestaña {id} mudada a cuenta={:?}", p.cuenta));
        if self.activa == id {
            self.activar(id);
        } else {
            self.acomodar();
            self.enviar_estado();
        }
    }

    /// La vista nueva terminó de cargar: ocupa el lugar de la vieja.
    fn completar_mudanza(&mut self, id: u32) {
        let Some(p) = self.pestanas.iter_mut().find(|p| p.id == id) else { return };
        let Some(nueva) = p.reemplazo.take() else { return };
        let vieja = p.vista.replace(nueva);
        let cuenta_vieja = p.cuenta_anterior.take();
        if let Some(v) = vieja {
            self.soltar_vista(v, cuenta_vieja);
        }
        self.acomodar();
        if self.activa == id {
            if let Some(v) = self.vista_activa() {
                let _ = v.focus();
            }
        }
    }

    /// Una página pidió (o dejó) la pantalla completa: la ventana entera pasa a
    /// pantalla completa y la página la ocupa toda, sin las barras de Solus.
    fn poner_pantalla_completa(&mut self, id: u32, completa: bool) {
        use tao::window::Fullscreen;
        if completa && self.activa == id {
            self.pantalla_completa = Some(id);
            self.ocultar_menu();
            self.ventana.set_fullscreen(Some(Fullscreen::Borderless(None)));
        } else if self.pantalla_completa == Some(id) || !completa {
            self.pantalla_completa = None;
            self.ventana.set_fullscreen(None);
        }
        self.acomodar();
    }

    fn vista_activa(&self) -> Option<&WebView> {
        self.pestanas.iter().find(|p| p.id == self.activa).and_then(|p| p.vista.as_ref())
    }

    fn cambiar_zoom(&mut self, paso: i32) -> f64 {
        let id = self.activa;
        let Some(p) = self.pestanas.iter_mut().find(|p| p.id == id) else { return 1.0 };
        p.zoom = match paso {
            0 => 1.0,
            99 => p.zoom, // Solo consultar el valor actual
            _ => ((p.zoom + 0.1 * paso as f64) * 10.0).round() / 10.0,
        }
        .clamp(0.3, 3.0);
        if let Some(v) = &p.vista {
            let _ = v.zoom(p.zoom);
        }
        p.zoom
    }

    fn elegir_fondo(&mut self) {
        let elegidos = rfd::FileDialog::new()
            .set_title("Añade fondos: imágenes, GIF o videos")
            .add_filter("Imágenes, GIF y videos", &["png", "jpg", "jpeg", "gif", "webp", "avif", "bmp", "mp4", "webm", "m4v"])
            .pick_files();
        let Some(elegidos) = elegidos.filter(|l| !l.is_empty()) else { return };
        let mut lista = lista_fondos(&mut self.config);
        for ruta in &elegidos {
            let r = ruta.to_string_lossy().to_string();
            if !lista.contains(&r) {
                lista.push(r);
            }
        }
        self.config["fondo"]["lista"] = json!(lista);
        self.config["fondo"]["ruta"] = json!(elegidos[0].to_string_lossy());
        self.config["fondo"]["activo"] = json!(true);
        self.aplicar_config();
        self.refrescar_personalizacion(true);
    }

    /// Botones de la sección Fondos de Personalización.
    fn accion_fondo(&mut self, tipo: &str, v: &Value) {
        let mut lista = lista_fondos(&mut self.config);
        match tipo {
            "fondo_activo" => self.config["fondo"]["activo"] = json!(v["valor"].as_bool().unwrap_or(true)),
            "fondo_elegir" => {
                let Some(r) = v["i"].as_u64().and_then(|i| lista.get(i as usize)) else { return };
                self.config["fondo"]["ruta"] = json!(r);
                self.config["fondo"]["activo"] = json!(true);
            }
            // Quitar de la biblioteca (el archivo de tu PC no se borra)
            "fondo_quitar" => {
                let Some(i) = v["i"].as_u64().map(|i| i as usize).filter(|i| *i < lista.len()) else { return };
                let quitado = lista.remove(i);
                if self.config["fondo"]["ruta"].as_str() == Some(quitado.as_str()) {
                    // Era el que se veía: pasa al siguiente (o a ninguno)
                    let siguiente = lista.get(i).or(lista.last()).cloned().unwrap_or_default();
                    self.config["fondo"]["ruta"] = json!(siguiente);
                }
                self.config["fondo"]["lista"] = json!(lista);
            }
            _ => return,
        }
        self.aplicar_config();
        self.refrescar_personalizacion(false);
    }

    /// Vuelve a dibujar el panel de Personalización (si es el que está puesto).
    /// `forzar` = también si está cerrado (al volver del selector de archivos, que lo esconde).
    fn refrescar_personalizacion(&mut self, forzar: bool) {
        let datos = self.datos_personalizacion();
        if forzar {
            self.cierre_emergente = None; // Que pueda volver a mostrarse
        }
        if let Some(e) = self.emergente.as_mut().filter(|e| e.nombre == "personalizacion" && (e.visible || forzar)) {
            let carga = json!({ "tipo": "personalizacion", "datos": datos });
            let _ = e.vista.evaluate_script(&format!("menu.mostrar({carga})"));
        }
    }

    /// Cambia entre un solo espacio y un espacio por cuenta. Las cuentas anotadas eran
    /// del otro sistema, así que la lista empieza de cero (las pestañas abiertas siguen igual).
    fn poner_cuentas_separadas(&mut self, valor: bool) {
        self.config["privacidad"]["cuentas_separadas"] = json!(valor);
        config::guardar(&self.config);
        config::registrar(&format!("cuentas_separadas = {valor}"));
        // Solo las de Google cambian de sitio (espacio general <-> su propio espacio): esas empiezan
        // de cero. Las de Microsoft tienen su propio espacio en los dos modos: se quedan como están.
        let google: Vec<String> = self.cuentas.datos()["lista"].as_array()
            .map(|l| l.iter().filter(|c| c["proveedor"] == "google").filter_map(|c| c["id"].as_str().map(String::from)).collect())
            .unwrap_or_default();
        for id in google {
            self.cuentas.quitar(&id);
        }
        self.ocultar_menu();
        self.enviar_cuentas();
        self.enviar_estado();
        // De vuelta al espacio único: tus sesiones de Google siguen en el espacio general.
        // Se leen YA (con la vista escondida) para que vuelvan a la tira sin tener que entrar en Google.
        if !valor {
            self.ultima_lectura_cuentas = None;
            self.leer_cuentas_google();
        }
    }

    // ----- Video flotante -----

    /// ¿Está encendido? (menú ⋯ > "Video flotante", encendido por defecto)
    fn video_flotante_activo(&self) -> bool {
        !self.privada && self.config["pestanas"]["video_flotante"].as_bool().unwrap_or(true)
    }

    /// Dejaste una pestaña: si estaba reproduciendo un video, se mira por dentro y, si lo hay, flota.
    fn quizas_flotar(&self, id: u32) {
        if !self.video_flotante_activo() || self.flotante.as_ref().is_some_and(|f| f.id == id) {
            return;
        }
        #[cfg(windows)]
        {
            use wry::WebViewExtWindows;
            let Some(v) = self.pestanas.iter().find(|p| p.id == id).and_then(|p| p.vista.as_ref()) else { return };
            if !motor::suena(&v.webview()) {
                return; // Sin sonido no es un video que estés viendo
            }
            let proxy = self.proxy.clone();
            let _ = v.evaluate_script_with_callback(SCRIPT_HAY_VIDEO, move |r| {
                if r.trim() == "true" {
                    let _ = proxy.send_event(Ev::Flotar(id));
                }
            });
        }
    }

    /// Pasa la página de esa pestaña a una ventanita siempre encima (abajo a la derecha)
    fn flotar(&mut self, objetivo: &EventLoopWindowTarget<Ev>, id: u32) {
        if id == self.activa || !self.pestanas.iter().any(|p| p.id == id && p.vista.is_some()) {
            return; // Volviste a ella antes de que flotara, o ya no existe
        }
        if let Some(anterior) = self.flotante.as_ref().map(|f| f.id) {
            self.devolver_flotante(anterior); // Solo una ventanita a la vez
        }
        let (ancho, alto) = (426.0, 240.0);
        let mut constructor = WindowBuilder::new()
            .with_title("Solus")
            .with_window_icon(icono_ventana())
            .with_decorations(false)
            .with_always_on_top(true)
            .with_resizable(true)
            .with_min_inner_size(LogicalSize::new(200.0, 113.0))
            .with_inner_size(LogicalSize::new(ancho, alto));
        if let Some(m) = self.ventana.current_monitor() {
            let escala = m.scale_factor();
            let (mx, my) = (m.position().x as f64, m.position().y as f64);
            let (mw, mh) = (m.size().width as f64, m.size().height as f64);
            let x = mx + mw - (ancho + 24.0) * escala;
            let y = my + mh - (alto + 64.0) * escala; // Encima de la barra de tareas
            constructor = constructor.with_position(PhysicalPosition::new(x, y));
        }
        #[cfg(windows)]
        let constructor = {
            use tao::platform::windows::WindowBuilderExtWindows;
            constructor.with_skip_taskbar(true)
        };
        let Ok(ventana) = constructor.build(objetivo) else { return };
        let ingles = self.ingles();
        #[cfg(windows)]
        {
            use tao::platform::windows::WindowExtWindows;
            use wry::WebViewExtWindows;
            let Some(p) = self.pestanas.iter_mut().find(|p| p.id == id) else { return };
            let Some(v) = &p.vista else { return };
            if v.reparent(ventana.hwnd()).is_err() {
                return;
            }
            // Que no se duerma ni gaste "como escondida" mientras la estás viendo
            p.oculta_desde = None;
            if std::mem::take(&mut p.dormida) {
                motor::despertar(&v.webview());
            }
            motor::memoria_baja(&v.webview(), false);
            let t = ventana.inner_size().to_logical::<f64>(ventana.scale_factor());
            let _ = v.set_bounds(Rect { position: LogicalPosition::new(0.0, 0.0).into(), size: LogicalSize::new(t.width, t.height).into() });
            let _ = v.set_visible(true);
            let textos = if ingles {
                json!({ "volver": "Back to the tab", "cerrar": "Close (the video keeps going in its tab)", "tamano": "Resize",
                        "pausar": "Pause", "reproducir": "Play", "atras": "Back 10 seconds", "adelante": "Forward 10 seconds" })
            } else {
                json!({ "volver": "Volver a la pestaña", "cerrar": "Cerrar (el video sigue en su pestaña)", "tamano": "Cambiar el tamaño",
                        "pausar": "Pausar", "reproducir": "Reproducir", "atras": "Atrasar 10 segundos", "adelante": "Adelantar 10 segundos" })
            };
            let _ = v.evaluate_script(&SCRIPT_FLOTANTE.replace("__TEXTOS__", &textos.to_string()));
        }
        config::registrar(&format!("video flotante: pestaña {id}"));
        self.flotante = Some(Flotante { id, ventana });
    }

    /// La página vuelve a su pestaña, dentro de la ventana de Solus, y la ventanita se cierra
    fn devolver_flotante(&mut self, id: u32) {
        let Some(f) = self.flotante.take_if(|f| f.id == id) else { return };
        #[cfg(windows)]
        {
            use tao::platform::windows::WindowExtWindows;
            use wry::WebViewExtWindows;
            if let Some(v) = self.pestanas.iter().find(|p| p.id == id).and_then(|p| p.vista.as_ref()) {
                let _ = v.evaluate_script("window.__solusFlotante && window.__solusFlotante.salir()");
                let _ = v.reparent(self.ventana.hwnd());
            }
        }
        drop(f);
        self.acomodar();
        self.aligerar_escondidas();
    }

    /// Botones de la barra de la ventanita (solo valen desde la página que está flotando)
    fn al_flotante(&mut self, origen: u32, que: &str) {
        let Some(f) = self.flotante.as_ref().filter(|f| f.id == origen) else { return };
        match que {
            "mover" => {
                let _ = f.ventana.drag_window();
            }
            "redimensionar" => {
                let _ = f.ventana.drag_resize_window(ResizeDirection::SouthEast);
            }
            "volver" => {
                let _ = self.ventana.set_minimized(false);
                self.ventana.set_focus();
                self.activar(origen); // (activar la devuelve a su sitio)
            }
            // Cerrar la ventanita: el video vuelve a su pestaña tal cual (sonando o pausado, como lo dejaste)
            "cerrar" => self.devolver_flotante(origen),
            _ => {}
        }
    }

    /// Cambiaste el tamaño de la ventanita: el video la llena
    fn acomodar_flotante(&self) {
        let Some(f) = &self.flotante else { return };
        let t = f.ventana.inner_size().to_logical::<f64>(f.ventana.scale_factor());
        if let Some(v) = self.pestanas.iter().find(|p| p.id == f.id).and_then(|p| p.vista.as_ref()) {
            let _ = v.set_bounds(Rect { position: LogicalPosition::new(0.0, 0.0).into(), size: LogicalSize::new(t.width, t.height).into() });
        }
    }

    // ----- Acceso rápido (botón ⚡ junto a la lupa) -----

    fn datos_rapidos(&self) -> Value {
        let actual = self.pestanas.iter().find(|p| p.id == self.activa)
            .filter(|p| p.url.starts_with("https://") || p.url.starts_with("http://"))
            .filter(|p| !p.url.starts_with("http://pin.localhost/"))
            .map(|p| json!({ "titulo": p.titulo, "url": p.url }));
        json!({ "lista": self.config["rapidos"].as_array().cloned().unwrap_or_default(), "actual": actual })
    }

    /// Se despliega al pasar el ratón por el botón (si ya está abierta, solo se queda abierta)
    fn abrir_rapidos(&mut self, objetivo: &EventLoopWindowTarget<Ev>, pos: (f64, f64)) {
        self.rapidos_cerrar = None;
        if self.emergente.as_ref().is_some_and(|e| e.visible && e.nombre == "rapidos") {
            return;
        }
        let webs: Vec<String> = self.config["rapidos"].as_array().map(|l| l.iter()
            .filter_map(|r| r["url"].as_str().map(bloqueo::host_de)).collect()).unwrap_or_default();
        self.buscar_iconos(webs);
        let datos = self.datos_rapidos();
        self.mostrar_emergente(objetivo, "rapidos", pos, json!({ "tipo": "rapidos", "datos": datos }));
    }

    /// El ratón salió del botón o de la lista: se cierra un momento después (si no vuelve a entrar)
    fn rapidos_raton(&mut self, dentro: bool) {
        self.rapidos_cerrar = if dentro { None } else { Some(Instant::now() + Duration::from_millis(350)) };
    }

    fn refrescar_rapidos(&self) {
        if let Some(e) = self.emergente.as_ref().filter(|e| e.visible && e.nombre == "rapidos") {
            let carga = json!({ "tipo": "rapidos", "datos": self.datos_rapidos(), "tema": self.config["tema"],
                                "idioma": self.config["idioma"].as_str().unwrap_or("en") });
            let _ = e.vista.evaluate_script(&format!("menu.mostrar({carga})"));
        }
    }

    /// Abre la página n (empezando en 0). Si ya está abierta en una pestaña, va a esa pestaña.
    fn abrir_rapido(&mut self, n: usize) {
        let Some(url) = self.config["rapidos"][n]["url"].as_str().map(String::from) else { return };
        if !(url.starts_with("https://") || url.starts_with("http://")) {
            return;
        }
        self.ocultar_menu();
        self.rapidos_cerrar = None;
        let host = bloqueo::host_de(&url);
        if let Some(id) = self.pestanas.iter().find(|p| p.url == url).or_else(|| self.pestanas.iter().find(|p| bloqueo::host_de(&p.url) == host)).map(|p| p.id) {
            self.activar(id);
        } else {
            self.nueva_pestana(Some(url));
        }
    }

    /// "+ Añadir esta página": la web que estás viendo pasa a tu acceso rápido (como mucho 20)
    fn anadir_rapido(&mut self) {
        let Some(p) = self.pestanas.iter().find(|p| p.id == self.activa) else { return };
        if !(p.url.starts_with("https://") || p.url.starts_with("http://")) || p.url.starts_with("http://pin.localhost/") {
            return;
        }
        let (url, titulo) = (p.url.clone(), p.titulo.clone());
        if !self.config["rapidos"].is_array() {
            self.config["rapidos"] = json!([]);
        }
        let lista = self.config["rapidos"].as_array_mut().expect("es una lista");
        if lista.iter().any(|r| r["url"] == url.as_str()) || lista.len() >= 20 {
            return;
        }
        let nombre: String = titulo.split(" - ").next().unwrap_or(&titulo).trim().chars().take(40).collect();
        lista.push(json!({ "nombre": nombre, "url": url }));
        config::guardar(&self.config);
        self.buscar_iconos(vec![bloqueo::host_de(&url)]);
        self.refrescar_rapidos();
    }

    fn quitar_rapido(&mut self, n: usize) {
        if let Some(l) = self.config["rapidos"].as_array_mut() {
            if n < l.len() {
                l.remove(n);
                config::guardar(&self.config);
            }
        }
        self.refrescar_rapidos();
    }

    /// ¿Páginas propias en inglés? (todo menos español; los demás idiomas aún las ven en inglés)
    fn ingles(&self) -> bool {
        self.config["idioma"].as_str().unwrap_or("en") != "es"
    }

    /// Cambias el idioma (bienvenida o Personalización > General).
    fn poner_idioma(&mut self, codigo: &str) {
        if !["en", "es", "pt", "fr", "de", "it", "ru"].contains(&codigo) {
            return;
        }
        self.config["idioma"] = json!(codigo);
        config::guardar(&self.config);
        #[cfg(windows)]
        if let Ok(mut i) = motor::IDIOMA.write() {
            *i = codigo.to_string(); // El clic derecho de las páginas, en el idioma nuevo
        }
        self.enviar_config();
        config::registrar(&format!("idioma = {codigo}"));
    }

    // ----- Pinboards (tableros con notas e imágenes) -----

    /// Abre un tablero en una pestaña (o va a la suya si ya está abierta)
    fn abrir_tablero(&mut self, id: &str) {
        if !pinboards::id_valido(id) {
            return;
        }
        self.ocultar_menu();
        let url = format!("http://pin.localhost/tablero/{id}");
        if let Some(p) = self.pestanas.iter().find(|p| p.url == url).map(|p| p.id) {
            self.activar(p);
        } else {
            self.nueva_pestana(Some(url));
        }
    }

    /// Los tableros abiertos en pestañas se vuelven a dibujar (cambió algo desde la lupa)
    fn refrescar_tableros_abiertos(&self) {
        let abiertos: Vec<(u32, String)> = self.pestanas.iter().filter_map(|p| self.tablero_de_pestana(p.id).map(|t| (p.id, t))).collect();
        for (p, t) in abiertos {
            self.enviar_tablero(p, &t);
        }
    }

    /// El tablero abierto en esa pestaña (sacado de su dirección)
    fn tablero_de_pestana(&self, id: u32) -> Option<String> {
        let p = self.pestanas.iter().find(|p| p.id == id)?;
        let t = p.url.strip_prefix("http://pin.localhost/tablero/")?;
        let t = t.split(['?', '#', '/']).next()?;
        pinboards::id_valido(t).then(|| t.to_string())
    }

    /// Le manda a la página del tablero todo su contenido
    fn enviar_tablero(&self, pestana: u32, tablero: &str) {
        let datos = self.pinboards.lock().ok().and_then(|p| p.tablero(tablero));
        let acento = self.config["tema"]["acento"].as_str().unwrap_or("#ff7a1a");
        let paquete = json!({ "tablero": datos, "idioma": self.config["idioma"].as_str().unwrap_or("en"), "acento": acento,
            "fuente": self.config["tema"]["fuente"].as_str().unwrap_or("Segoe UI") });
        if let Some(v) = self.pestanas.iter().find(|p| p.id == pestana).and_then(|p| p.vista.as_ref()) {
            let _ = v.evaluate_script(&format!("window.pinboard && pinboard.datos({paquete})"));
        }
    }

    /// Mensajes de la página de un tablero. Solo valen desde una pestaña que ESTÁ en ese tablero.
    fn al_pin(&mut self, pestana: u32, texto: &str) {
        let Some(tablero) = self.tablero_de_pestana(pestana) else { return };
        let Ok(v) = serde_json::from_str::<Value>(texto) else { return };
        let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
        {
            let Ok(mut p) = self.pinboards.lock() else { return };
            match v["tipo"].as_str().unwrap_or("") {
                "listo" => {}
                "nota" => { p.nota(&tablero, &s("texto"), &s("color")); }
                "editar" => p.editar_nota(&tablero, &s("item"), v["texto"].as_str(), v["color"].as_str(), v.get("bloques")),
                "imagen_nota" => {
                    // Imagen pegada dentro de una nota: se le contesta a la página con su nombre de archivo
                    let archivo = desde_base64(v["datos"].as_str().unwrap_or("")).and_then(|b| p.adjuntar(&tablero, &s("item"), &b, &s("mime")));
                    let token = serde_json::to_string(&s("token")).unwrap_or_default();
                    let respuesta = format!("window.pinboard && pinboard.subida({token}, {})", serde_json::to_string(&archivo).unwrap_or("null".into()));
                    drop(p);
                    if let Some(vista) = self.pestanas.iter().find(|x| x.id == pestana).and_then(|x| x.vista.as_ref()) {
                        let _ = vista.evaluate_script(&respuesta);
                    }
                    return;
                }
                "cerrar_nota" => p.podar(&tablero, &s("item")),
                "imagen" => {
                    let ok = desde_base64(v["datos"].as_str().unwrap_or("")).and_then(|b| p.imagen(&tablero, &b, &s("mime"), &s("nombre")));
                    if ok.is_none() {
                        config::registrar("pinboard: imagen rechazada (tipo no válido o más de 15 MB)");
                    }
                }
                "borrar_item" => p.borrar_item(&tablero, &s("item")),
                "ordenar" => {
                    let orden: Vec<String> = v["orden"].as_array().map(|l| l.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
                    p.ordenar(&tablero, &orden);
                }
                "renombrar" => p.renombrar(&tablero, &s("nombre")),
                "color" => p.color_tablero(&tablero, &s("color")),
                _ => return,
            }
        }
        // "editar" no redibuja (estás escribiendo en la nota); lo demás, sí
        if v["tipo"] != "editar" {
            self.enviar_tablero(pestana, &tablero);
        }
        if ["renombrar", "color", "nota", "imagen", "borrar_item"].contains(&v["tipo"].as_str().unwrap_or("")) {
            self.refrescar_lupa();
        }
    }

    /// Menú ⋯ > Información: abre una pestaña con todo sobre Solus.
    fn abrir_informacion(&mut self) {
        let c = &self.config;
        let si = |v: bool| if v { "Sí".to_string() } else { "No".to_string() };
        let act = |v: bool| if v { "Activado".to_string() } else { "Desactivado".to_string() };
        let acta = |v: bool| if v { "Activada".to_string() } else { "Desactivada".to_string() };
        let b = |seccion: &str, clave: &str, def: bool| c[seccion][clave].as_bool().unwrap_or(def);
        let motor = wry::webview_version().unwrap_or_else(|_| "desconocida".into());
        let firma = if b("privacidad", "firma_comun", true) {
            firma_chrome().unwrap_or_default()
        } else {
            "La propia del motor (Edge WebView2)".into()
        };
        let solus = vec![
            ("Versión".into(), format!("{} (beta)", env!("CARGO_PKG_VERSION"))),
            ("Compilación".into(), if cfg!(debug_assertions) { "De pruebas".into() } else { "Optimizada".into() }),
            ("Ventana".into(), if self.privada { "Privada".into() } else { "Normal".into() }),
            ("Sistema".into(), format!("{} · {}", version_windows(), std::env::consts::ARCH)),
            ("Lenguaje".into(), "Rust".into()),
            ("Idioma".into(), match self.config["idioma"].as_str().unwrap_or("en") {
                "es" => "Español", "pt" => "Português", "fr" => "Français", "de" => "Deutsch", "it" => "Italiano", "ru" => "Русский", _ => "English",
            }.into()),
        ];
        let motor_filas = vec![
            ("Motor".into(), "Microsoft Edge WebView2 (Chromium)".into()),
            ("Versión del motor".into(), motor),
            ("Cómo te presentas a las webs".into(), firma),
            ("Ventanas y pestañas".into(), "tao + wry".into()),
            ("Bloqueador".into(), "Motor de Brave (adblock-rust) con listas de uBlock Origin y EasyList".into()),
        ];
        let (n_peligro, hace) = self.peligro.estado();
        let en = self.ingles();
        let edad = |s: Option<u64>| match s {
            None => "—".to_string(),
            Some(s) if s < 3600 => if en { format!("{} min ago", s / 60) } else { format!("hace {} min", s / 60) },
            Some(s) if s < 86400 => if en { format!("{} h ago", s / 3600) } else { format!("hace {} h", s / 3600) },
            Some(s) => if en { format!("{} days ago", s / 86400) } else { format!("hace {} días", s / 86400) },
        };
        let listas = config::carpeta_datos().with_file_name("listas");
        let n_anuncios = std::fs::read_dir(listas.join("anuncios")).map(|d| d.filter_map(|e| e.ok()).filter(|e| e.path().extension().is_some_and(|x| x == "txt")).count()).unwrap_or(0);
        let p = |clave: &str, def: bool| b("privacidad", clave, def);
        let proteccion = vec![
            ("Escudo (rastreadores)".into(), act(p("bloqueador", true))),
            ("Bloquear anuncios".into(), act(p("anuncios", true))),
            ("Quitar molestias (avisos de cookies, chats...)".into(), act(p("molestias", true))),
            ("Listas de anuncios y molestias descargadas".into(), n_anuncios.to_string()),
            ("Protección contra webs peligrosas".into(), acta(p("webs_peligrosas", true))),
            ("Webs peligrosas en la lista".into(), if n_peligro > 0 { format!("{} (actualizada {})", n_peligro, edad(hace)) } else { "Sin cargar".into() }),
            ("Siempre la versión segura (https)".into(), acta(p("solo_https", true))),
            ("Quitar etiquetas de rastreo de los enlaces".into(), act(p("limpiar_enlaces", true))),
            ("Pedir a las webs que no vendan tus datos (GPC)".into(), act(p("senal_gpc", true))),
            ("Protección de rastreo del motor".into(), if p("rastreo_estricto", true) { "Estricta".into() } else { "Equilibrada".into() }),
            ("Cookies de terceros".into(), if p("cookies_terceros", false) { "Permitidas".into() } else { "Bloqueadas".into() }),
            ("Ocultar tu PC (huella)".into(), act(true)),
            ("PC inventado distinto en cada web".into(), act(p("pc_aleatorio", true))),
            ("Ruido en dibujos y sonido".into(), act(p("ruido_huella", true))),
            ("Videollamadas sin mostrar tus IP".into(), act(p("webrtc_privado", true))),
            ("Filtro SmartScreen de Microsoft".into(), act(p("smartscreen", false))),
            ("DNS cifrado (Quad9)".into(), act(p("dns_cifrado", true))),
            ("Autocompletar formularios".into(), act(p("autocompletar", false))),
            ("Ofrecer guardar contraseñas".into(), si(p("guardar_contrasenas", false))),
        ];
        let lista = self.cuentas.datos()["lista"].as_array().cloned().unwrap_or_default();
        let cuantas = |prov: &str| lista.iter().filter(|x| x["proveedor"] == prov).count();
        let modo = match c["bienvenida"]["modo"].as_str().unwrap_or("") {
            "maxima" => "Protección máxima",
            "comodidad" => "Comodidad y protección",
            _ => "Sin elegir",
        };
        let datos = vec![
            ("Modo elegido al empezar".into(), modo.into()),
            ("Navegador predeterminado de Windows".into(), si(predeterminado::es_predeterminado())),
            ("Guardar historial".into(), si(b("historial", "guardar", true))),
            ("Días que se guarda el historial".into(), c["historial"]["dias"].as_u64().unwrap_or(15).to_string()),
            ("Webs en el historial".into(), self.historial.lista(usize::MAX).len().to_string()),
            ("Conservar cookies al cerrar".into(), si(p("conservar_cookies", false))),
            ("Guardar pestañas".into(), si(b("sesion", "restaurar", false))),
            ("Pestañas abiertas ahora".into(), self.pestanas.len().to_string()),
            ("Marcadores".into(), self.marcadores.webs().len().to_string()),
            ("Cuentas de Google".into(), cuantas("google").to_string()),
            ("Cuentas de Microsoft".into(), cuantas("microsoft").to_string()),
            ("Cuentas".into(), if self.separadas() { "Cada una en su espacio".into() } else { "Un solo espacio".into() }),
            ("Descargas".into(), self.carpeta_descargas().unwrap_or_else(|| "Carpeta Descargas de Windows".into())),
            ("Preguntar dónde guardar cada descarga".into(), si(b("descargas", "preguntar", false))),
            ("Dónde se guarda".into(), "Solo en tu PC, cifrado con tu usuario de Windows".into()),
        ];
        let ruta_fondo = c["fondo"]["ruta"].as_str().unwrap_or("");
        let tipo_fondo = if !b("fondo", "activo", true) || ruta_fondo.is_empty() {
            "Degradado de Solus".to_string()
        } else {
            let ext = ruta_fondo.rsplit('.').next().unwrap_or("").to_lowercase();
            match ext.as_str() { "mp4" | "webm" | "mkv" | "mov" => "Video".into(), "gif" => "GIF animado".into(), _ => "Imagen".into() }
        };
        let apariencia = vec![
            ("Fondo".into(), tipo_fondo),
            ("Fondos en tu biblioteca".into(), c["fondo"]["lista"].as_array().map_or(0, |l| l.len()).to_string()),
            ("Páginas transparentes".into(), if self.transparentes() { "Activadas".into() } else { "Desactivadas".into() }),
            ("Solidez de las páginas".into(), format!("{:.0} %", c["paginas"]["solidez"].as_f64().unwrap_or(1.0) * 100.0)),
            ("Tema que se pide a las webs".into(), c["paginas"]["tema"].as_str().unwrap_or("auto").into()),
            ("Color de acento".into(), c["tema"]["acento"].as_str().unwrap_or("").into()),
            ("Fuente".into(), format!("{} · {} px", c["tema"]["fuente"].as_str().unwrap_or("Segoe UI"), c["tema"]["tamano_fuente"].as_u64().unwrap_or(13))),
            ("Ecualizador".into(), act(self.ecualizador.borrow().is_some())),
        ];
        let carpetas = vec![
            ("Ajustes".into(), config::carpeta_config().display().to_string()),
            ("Datos del motor (cookies, caché)".into(), config::carpeta_datos().display().to_string()),
            ("Listas de protección".into(), listas.display().to_string()),
            ("Programa".into(), std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default()),
        ];
        let ingles = self.ingles();
        let html = pagina_informacion(
            &[("Solus", solus), ("Motor", motor_filas), ("Protección", proteccion), ("Tus datos", datos), ("Apariencia", apariencia), ("Carpetas", carpetas)],
            &serde_json::to_string_pretty(&self.config).unwrap_or_default(),
        );
        let html = en_idioma(html, ingles);
        self.ocultar_menu();
        self.nueva_pestana(None);
        let id = self.activa;
        let vista = self.crear_vista(id, "about:blank", None);
        if let Some(v) = &vista {
            let _ = v.load_html(&html);
        }
        if let Some(p) = self.pestanas.iter_mut().find(|p| p.id == id) {
            p.vista = vista;
            p.titulo = if ingles { "About Solus".into() } else { "Información de Solus".into() };
        }
        self.acomodar();
        self.enviar_estado();
    }

    /// Terminó la bienvenida: se pone el modo que elegiste.
    /// - "maxima": todas las protecciones; nada se recuerda (ni historial, ni cookies, ni pestañas).
    /// - "comodidad": las mismas protecciones, pero recuerda tu historial, tus sesiones y tus pestañas.
    fn terminar_bienvenida(&mut self, modo: &str) {
        let comodidad = match modo {
            "maxima" => false,
            "comodidad" => true,
            _ => return,
        };
        let p = &mut self.config["privacidad"];
        for clave in ["bloqueador", "anuncios", "molestias", "webs_peligrosas", "senal_gpc", "firma_comun",
            "webrtc_privado", "rastreo_estricto", "ocultar_pc", "pc_aleatorio", "ruido_huella", "solo_https", "limpiar_enlaces"] {
            p[clave] = json!(true);
        }
        for clave in ["smartscreen", "autocompletar", "guardar_contrasenas", "cookies_terceros", "incognito"] {
            p[clave] = json!(false);
        }
        p["conservar_cookies"] = json!(comodidad);
        self.config["historial"]["guardar"] = json!(comodidad);
        self.config["sesion"]["restaurar"] = json!(comodidad);
        self.config["bienvenida"]["vista"] = json!(true);
        self.config["bienvenida"]["modo"] = json!(modo);
        self.peligro_activo.store(true, std::sync::atomic::Ordering::Relaxed);
        if !comodidad {
            self.historial.vaciar();
            sesion::borrar();
        }
        self.bienvenida = false;
        self.aplicar_config();
        self.guardar_sesion(true);
        self.acomodar();
        config::registrar(&format!("bienvenida terminada: modo {modo}"));
    }

    fn aplicar_config(&mut self) {
        LIMPIAR_COPIADOS.store(self.config["privacidad"]["limpiar_enlaces"].as_bool().unwrap_or(true), std::sync::atomic::Ordering::Relaxed);
        if let Ok(mut f) = self.fondo.lock() {
            *f = ruta_fondo(&self.config);
        }
        let lista = lista_fondos(&mut self.config);
        protocolo::poner_biblioteca(lista.iter().map(PathBuf::from).collect());
        self.bloqueo.aplicar_config(&self.config);
        self.historial.configurar(&self.config);
        config::guardar(&self.config);
        self.enviar_config();
    }

    // ----- Menús emergentes (ventanita propia, siempre por encima) -----

    /// Muestra la ventanita emergente: un menú, el panel del escudo o la lupa.
    fn mostrar_emergente(&mut self, objetivo: &EventLoopWindowTarget<Ev>, nombre: &str, pos: (f64, f64), carga: Value) {
        // Si este mismo panel se acaba de cerrar (por el clic en su botón), no lo reabrimos:
        // así el botón funciona como interruptor
        if let Some((n, cuando)) = &self.cierre_emergente {
            // (servicios y cuentas son el mismo panel: se pasa de uno a otro con la flechita)
            let mismo = n == nombre || (["servicios", "cuentas"].contains(&n.as_str()) && ["servicios", "cuentas"].contains(&nombre));
            if mismo && cuando.elapsed() < Duration::from_millis(400) {
                return;
            }
        }
        if let Some(e) = &self.emergente {
            if e.visible && e.nombre == nombre {
                self.ocultar_menu();
                return;
            }
        }
        let mut carga = carga;
        carga["tema"] = self.config["tema"].clone();
        carga["idioma"] = json!(self.config["idioma"].as_str().unwrap_or("en"));
        let carga = carga.to_string();
        self.cierre_emergente = None; // Se abre un panel: que no cuente como "cerrado hace rato"
        if self.emergente.is_none() {
            self.emergente = self.crear_emergente(objetivo);
        }
        let Some(e) = self.emergente.as_mut() else { return };
        e.nombre = nombre.to_string();
        e.pos = pos;
        if e.lista {
            let _ = e.vista.evaluate_script(&format!("menu.mostrar({carga})"));
        } else {
            e.pendiente = Some(carga);
        }
    }

    fn datos_lupa(&self) -> Value {
        let pestanas: Vec<Value> = self
            .pestanas
            .iter()
            .map(|p| json!({ "id": p.id, "url": p.url, "titulo": p.titulo, "activa": p.id == self.activa }))
            .collect();
        let cerradas: Vec<Value> = self
            .cerradas
            .iter()
            .enumerate()
            .map(|(i, (u, t))| json!({ "i": i, "url": u, "titulo": t }))
            .collect();
        let ahora = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let tableros = self.pinboards.lock().map(|p| p.resumen()).unwrap_or(json!([]));
        json!({ "pestanas": pestanas, "cerradas": cerradas, "historial": self.historial.lista(2000), "ahora": ahora, "tableros": tableros })
    }

    fn refrescar_lupa(&self) {
        if let Some(e) = &self.emergente {
            if e.nombre == "lupa" {
                let _ = e.vista.evaluate_script(&format!("menu.actualizar({})", self.datos_lupa()));
            }
        }
    }

    /// Guarda una excepción para siempre en tu configuración.
    fn excepcion_siempre(&mut self, sitio: &str, campo: &str, valor: &str) {
        let lista = &mut self.config["excepciones"][sitio][campo];
        if !lista.is_array() {
            *lista = json!([]);
        }
        if let Some(l) = lista.as_array_mut() {
            if !l.iter().any(|x| x.as_str() == Some(valor)) {
                l.push(json!(valor));
            }
        }
        self.aplicar_config();
    }

    fn recargar_activa(&self) {
        if let Some(v) = self.vista_activa() {
            let _ = v.reload();
        }
    }

    /// Acciones que se eligen dentro de los paneles emergentes.
    fn accion_panel(&mut self, v: &Value) {
        let id = v["id"].as_u64().map(|n| n as u32);
        let siempre = v["siempre"].as_bool().unwrap_or(false);
        let sitio = self.bloqueo.sitio_de(self.activa);
        match v["accion"].as_str().unwrap_or("") {
            // --- Lupa ---
            "activar" => {
                self.ocultar_menu();
                self.activar(id.unwrap_or(self.activa));
            }
            "cerrar_pestana" => {
                self.cerrar(id.unwrap_or(self.activa));
                self.refrescar_lupa();
            }
            "abrir" => {
                self.ocultar_menu();
                self.nueva_pestana(v["url"].as_str().map(String::from));
            }
            "reabrir" => {
                self.ocultar_menu();
                let i = v["i"].as_u64().unwrap_or(0) as usize;
                if i < self.cerradas.len() {
                    let (url, _) = self.cerradas.remove(i);
                    self.nueva_pestana(Some(url));
                }
            }
            "borrar_historial" => {
                self.historial.borrar(v["url"].as_str().unwrap_or(""));
                self.refrescar_lupa();
            }
            "vaciar_historial" => {
                self.historial.vaciar();
                self.refrescar_lupa();
            }
            // --- Cookies ---
            "borrar_cookies" => {
                #[cfg(windows)]
                if let Some(lista) = v["lista"].as_array() {
                    for c in lista {
                        let espacio = c["espacio"].as_str().unwrap_or("").to_string();
                        if let Some(vista) = self.vista_de_espacio(&espacio) {
                            motor::borrar_cookie(
                                &vista,
                                c["nombre"].as_str().unwrap_or(""),
                                c["dominio"].as_str().unwrap_or(""),
                                c["ruta"].as_str().unwrap_or("/"),
                            );
                        }
                    }
                }
                config::registrar(&format!("cookies borradas: {}", v["lista"].as_array().map_or(0, |l| l.len())));
                self.leer_todas_las_cookies();
                self.refrescar_cookies();
            }
            "conservar_cookies" => {
                // Solo cambia qué pasará al cerrar Solus: ahora mismo no se borra nada
                self.config["privacidad"]["conservar_cookies"] = json!(v["valor"].as_bool().unwrap_or(false));
                config::guardar(&self.config);
                self.refrescar_cookies();
            }
            "abrir_cookie" => {
                // Se abre en el MISMO espacio de la cookie, para que la sesión esté activa
                let espacio = v["espacio"].as_str().unwrap_or("").to_string();
                let url = v["url"].as_str().filter(|u| u.starts_with("https://") || u.starts_with("http://")).map(String::from);
                self.ocultar_menu();
                if let Some(url) = url {
                    if espacio.is_empty() {
                        self.nueva_pestana_en(Some(url), None);
                    } else {
                        // Esa cuenta pasa a ser la activa de su tipo, así nada la "muda" a otra
                        self.cuentas.activar(&espacio);
                        self.enviar_cuentas();
                        self.nueva_pestana_en(Some(url), Some(espacio));
                    }
                }
            }
            // --- Cuentas ---
            "abrir_servicio" => {
                self.ocultar_menu();
                let cuenta = self.cuentas.activa().and_then(|c| c["id"].as_str().map(String::from));
                self.nueva_pestana_en(v["url"].as_str().map(|u| self.con_cuenta(u)), cuenta);
                let (id, url) = (self.activa, v["url"].as_str().unwrap_or("").to_string());
                self.marcar_forzar_cuenta(id, &url);
            }
            // Elegiste un buscador en el menú del botón de la barra
            "elegir_buscador" => {
                self.ocultar_menu();
                let url = v["url"].as_str().unwrap_or("");
                // Solo se aceptan los de la lista
                let valido = serde_json::from_str::<Value>(BUSCADORES).ok()
                    .and_then(|l| l.as_array().map(|l| l.iter().any(|b| b["url"] == url)))
                    .unwrap_or(false);
                if !valido {
                    return;
                }
                let actual = self.config["buscador"].as_str().unwrap_or("").to_string();
                if v["solo_una"].as_bool().unwrap_or(false) {
                    // Solo para la siguiente búsqueda (si es el de siempre, no hay nada que recordar)
                    self.buscador_temporal = (url != actual).then(|| url.to_string());
                } else {
                    self.config["buscador"] = json!(url);
                    self.buscador_temporal = None;
                    config::guardar(&self.config);
                }
                self.enviar_buscador();
                self.js("navegador.enfocarBarra()");
            }
            // --- Descargas ---
            "descarga_pausar" | "descarga_reanudar" | "descarga_cancelar" => {
                let Some(id) = v["id"].as_u64() else { return };
                let que = v["accion"].as_str().unwrap_or("").trim_start_matches("descarga_").to_string();
                #[cfg(windows)]
                motor::controlar_descarga(id, &que);
                let _ = (id, que);
            }
            "descarga_abrir" | "descarga_carpeta" => {
                let Some(d) = v["id"].as_u64().and_then(|id| self.descargas.iter().find(|d| d["id"] == id)).cloned() else { return };
                let ruta = d["ruta"].as_str().unwrap_or("").to_string();
                if ruta.is_empty() || !std::path::Path::new(&ruta).exists() {
                    return;
                }
                self.ocultar_menu();
                let mut cmd = std::process::Command::new("explorer");
                if v["accion"] == "descarga_abrir" {
                    if d["estado"] != "completa" {
                        return;
                    }
                    cmd.arg(&ruta);
                } else {
                    cmd.arg(format!("/select,{ruta}"));
                }
                let _ = cmd.spawn();
            }
            "descarga_quitar" => {
                let Some(id) = v["id"].as_u64() else { return };
                self.descargas.retain(|d| d["id"] != id || d["estado"] == "en_curso" || d["estado"] == "pausada");
                self.enviar_descargas();
                self.refrescar_descargas();
            }
            "descargas_limpiar" => {
                self.descargas.retain(|d| d["estado"] == "en_curso" || d["estado"] == "pausada");
                self.enviar_descargas();
                self.refrescar_descargas();
            }
            "carpeta_descargas" => {
                self.ocultar_menu();
                let carpeta = self.carpeta_descargas();
                let _ = std::process::Command::new("explorer").arg(carpeta.as_deref().unwrap_or("shell:Downloads")).spawn();
            }
            // Elegir dónde se guardan las descargas
            "descargas_elegir_carpeta" => {
                let mut dialogo = rfd::FileDialog::new().set_title("¿Dónde se guardan tus descargas?");
                if let Some(c) = self.carpeta_descargas() {
                    dialogo = dialogo.set_directory(c);
                }
                if let Some(c) = dialogo.pick_folder() {
                    self.config["descargas"]["carpeta"] = json!(c.to_string_lossy());
                    config::guardar(&self.config);
                    self.aplicar_destino_descargas();
                }
                self.mostrar_descargas_otra_vez(); // El selector esconde el panel: vuelve a aparecer
            }
            // Encendido: en cada descarga te pregunta dónde guardarla. Apagado: a la carpeta elegida, sin preguntar
            "descargas_preguntar" => {
                self.config["descargas"]["preguntar"] = json!(v["valor"].as_bool().unwrap_or(false));
                config::guardar(&self.config);
                self.aplicar_destino_descargas();
                self.mostrar_descargas_otra_vez();
            }
            // --- Marcadores ---
            "marcador_abrir" => {
                self.ocultar_menu();
                let url = v["url"].as_str().unwrap_or("").to_string();
                if url.starts_with("http") {
                    if v["nueva"].as_bool().unwrap_or(false) {
                        self.nueva_pestana(Some(url));
                    } else {
                        self.navegar(&url);
                    }
                }
            }
            // La ventanita de la estrella: nombre y carpeta
            "marcador_editar" => {
                let Some(id) = v["id"].as_u64() else { return };
                if let Some(n) = v["nombre"].as_str() {
                    self.marcadores.renombrar(id, n);
                }
                if let Some(c) = v["carpeta"].as_u64() {
                    if self.marcadores.padre_de(id) != Some(c) {
                        self.marcadores.mover(id, c, None);
                    }
                    self.marcadores.ultima_carpeta = c; // La próxima vez la estrella guarda ahí
                }
                self.marcadores.guardar();
                self.ocultar_menu();
                self.enviar_estado();
            }
            "marcador_quitar" => {
                let Some(id) = v["id"].as_u64() else { return };
                self.marcadores.eliminar(id);
                self.marcadores.guardar();
                self.enviar_estado();
                if v["desde_arbol"].as_bool().unwrap_or(false) {
                    self.refrescar_marcadores(None);
                } else {
                    self.ocultar_menu();
                }
            }
            "marcador_renombrar" => {
                let Some(id) = v["id"].as_u64() else { return };
                self.marcadores.renombrar(id, v["nombre"].as_str().unwrap_or(""));
                self.marcadores.guardar();
                self.refrescar_marcadores(None);
            }
            "marcador_mover" => {
                let (Some(id), Some(destino)) = (v["id"].as_u64(), v["destino"].as_u64()) else { return };
                self.marcadores.mover(id, destino, v["antes"].as_u64());
                self.carpetas_abiertas.insert(destino);
                self.marcadores.guardar();
                self.refrescar_marcadores(None);
            }
            "marcador_carpeta_nueva" => {
                let padre = v["padre"].as_u64().unwrap_or(0);
                let id = self.marcadores.agregar_carpeta(padre, v["nombre"].as_str().unwrap_or("Nueva carpeta"));
                self.carpetas_abiertas.insert(padre);
                self.marcadores.guardar();
                self.refrescar_marcadores(Some(id)); // Se abre ya para escribirle el nombre
            }
            "marcador_abierta" => {
                let Some(id) = v["id"].as_u64() else { return };
                if v["abierta"].as_bool().unwrap_or(false) {
                    self.carpetas_abiertas.insert(id);
                } else {
                    self.carpetas_abiertas.remove(&id);
                }
            }
            "marcadores_importar" => {
                let carpeta = self.marcadores.agregar_carpeta(0, "Importados de Opera GX");
                let n = self.marcadores.importar_opera(carpeta);
                if n == 0 {
                    self.marcadores.eliminar(carpeta);
                } else {
                    self.carpetas_abiertas.insert(carpeta);
                }
                config::registrar(&format!("marcadores: {n} importados de Opera GX (a mano)"));
                self.buscar_iconos(self.marcadores.webs());
                self.marcadores.guardar();
                self.enviar_estado();
                self.refrescar_marcadores(None);
            }
            "marcadores_exportar" => {
                self.ocultar_menu();
                let destino = rfd::FileDialog::new()
                    .set_title("Guardar tus marcadores")
                    .set_file_name("marcadores-solus.html")
                    .add_filter("Archivo de marcadores (HTML)", &["html"])
                    .save_file();
                if let Some(ruta) = destino {
                    let _ = std::fs::write(ruta, self.marcadores.exportar_html());
                }
            }
            "activar_cuenta" => {
                self.ocultar_menu();
                self.cuentas.activar(v["id"].as_str().unwrap_or(""));
                self.enviar_cuentas();
                self.cambiar_cuenta_en_pagina();
                // Microsoft: la pestaña que ves pasa al espacio de esa cuenta (sin volver a iniciar sesión)
                let id = self.activa;
                if let Some((url, actual)) = self.pestanas.iter().find(|p| p.id == id).map(|p| (p.url.clone(), p.cuenta.clone())) {
                    if cuentas::proveedor_de(&bloqueo::host_de(&url)) == Some("microsoft") {
                        let destino = self.contenedor_para(&url, actual.clone());
                        if destino != actual {
                            config::registrar("cambio de cuenta de Microsoft: la pestaña pasa a su espacio");
                            self.mudar(id, &url, destino);
                        }
                    }
                }
            }
            "quitar_cuenta" => {
                let id = v["id"].as_str().unwrap_or("").to_string();
                if !self.separadas() {
                    // Espacio único: Google seguiría teniendo su sesión y la volvería a traer. Se oculta
                    if let Some(correo) = self.cuentas.buscar(&id).and_then(|c| c["correo"].as_str().map(String::from)) {
                        self.cuentas.ocultar(&correo);
                        config::registrar("cuenta quitada: queda oculta (Google mantiene su sesión)");
                    }
                }
                self.cuentas.quitar(&id);
                self.ocultar_menu();
                self.enviar_cuentas();
            }
            "iniciar_sesion" => {
                self.ocultar_menu();
                let proveedor = v["proveedor"].as_str().unwrap_or("").to_string();
                self.iniciar_sesion(&proveedor, v["url"].as_str());
            }
            // --- Escudo: todo es manual, nada se concede solo ---
            "permitir_dominio" => {
                let dominio = v["dominio"].as_str().unwrap_or("").to_string();
                if siempre {
                    self.excepcion_siempre(&sitio, "dominios", &dominio);
                } else {
                    self.bloqueo.permitir_ahora(&sitio, &dominio);
                }
                self.ocultar_menu();
                self.recargar_activa();
            }
            "permitir_permiso" => {
                let clave = v["clave"].as_str().unwrap_or("").to_string();
                if siempre {
                    self.excepcion_siempre(&sitio, "permisos", &clave);
                } else {
                    self.bloqueo.permitir_ahora(&sitio, &format!("permiso:{clave}"));
                }
                self.ocultar_menu();
                self.recargar_activa();
            }
            "sin_bloqueo" => {
                if siempre {
                    self.config["excepciones"][&sitio]["sin_bloqueo"] = json!(true);
                    self.aplicar_config();
                } else {
                    self.bloqueo.permitir_ahora(&sitio, "*");
                }
                self.ocultar_menu();
                self.recargar_activa();
            }
            // "Quitar molestias": el escudo se rehace en segundo plano con (o sin) esas listas,
            // y al terminar se recarga la página que estás viendo para que se note
            // Protección contra webs peligrosas: encender o apagar (apagada, se libera la memoria)
            "webs_peligrosas" => {
                let valor = v["valor"].as_bool().unwrap_or(true);
                self.config["privacidad"]["webs_peligrosas"] = json!(valor);
                config::guardar(&self.config);
                self.peligro_activo.store(valor, std::sync::atomic::Ordering::Relaxed);
                config::registrar(&format!("webs peligrosas = {valor}"));
                self.ocultar_menu();
                if valor {
                    let p = self.peligro.clone();
                    let carpeta = config::carpeta_datos().with_file_name("listas");
                    std::thread::spawn(move || p.cargar(carpeta));
                } else {
                    self.peligro.vaciar();
                }
            }
            // SmartScreen de Microsoft (apagado por defecto: envía a Microsoft las direcciones que visitas).
            // El motor lo lee al arrancar, así que se aplica la próxima vez que abras Solus.
            // Interruptor del panel de cuentas (antes solo se escuchaba desde la barra y no hacía nada)
            "cuentas_separadas" => self.poner_cuentas_separadas(v["valor"].as_bool().unwrap_or(false)),
            "dns_cifrado" => {
                let valor = v["valor"].as_bool().unwrap_or(true);
                self.config["privacidad"]["dns_cifrado"] = json!(valor);
                config::guardar(&self.config);
                config::registrar(&format!("dns_cifrado = {valor} (al reiniciar)"));
                self.ocultar_menu();
            }
            "smartscreen" => {
                let valor = v["valor"].as_bool().unwrap_or(false);
                self.config["privacidad"]["smartscreen"] = json!(valor);
                config::guardar(&self.config);
                config::registrar(&format!("smartscreen = {valor} (al reiniciar)"));
                self.ocultar_menu();
            }
            "molestias" => {
                let valor = v["valor"].as_bool().unwrap_or(true);
                self.config["privacidad"]["molestias"] = json!(valor);
                config::guardar(&self.config);
                config::registrar(&format!("molestias = {valor}"));
                self.ocultar_menu();
                let (b, p) = (self.bloqueo.clone(), self.proxy.clone());
                let id = self.activa;
                let url = self.pestanas.iter().find(|p| p.id == id).map(|p| p.url.clone()).unwrap_or_default();
                let carpeta = config::carpeta_datos().with_file_name("listas").join("anuncios");
                std::thread::spawn(move || {
                    b.cargar_anuncios(carpeta, valor);
                    if url.starts_with("http") {
                        let _ = p.send_event(Ev::Navegar(id, url));
                    }
                });
            }
            "pc_aleatorio" | "ruido_huella" => {
                // Ocultar tu PC a las webs. El script entra al crear la vista, así que la pestaña
                // activa se rehace para que el cambio se note ya (las demás, al abrirlas de nuevo)
                let clave = v["accion"].as_str().unwrap_or("").to_string();
                self.config["privacidad"][&clave] = json!(v["valor"].as_bool().unwrap_or(true));
                config::guardar(&self.config);
                config::registrar(&format!("{clave} = {}", self.config["privacidad"][&clave]));
                self.ocultar_menu();
                let id = self.activa;
                if let Some((url, cuenta)) = self.pestanas.iter().find(|p| p.id == id).map(|p| (p.url.clone(), p.cuenta.clone())) {
                    if !url.is_empty() {
                        self.mudar(id, &url, cuenta);
                    }
                }
            }
            "rastreo_estricto" => {
                // Protección de rastreo del motor: estricta o equilibrada, en todos los espacios
                let estricta = v["valor"].as_bool().unwrap_or(true);
                self.config["privacidad"]["rastreo_estricto"] = json!(estricta);
                config::guardar(&self.config);
                #[cfg(windows)]
                {
                    use wry::WebViewExtWindows;
                    motor::nivel_rastreo(&self.interfaz.webview(), estricta); // espacio general
                    let vistas = self.pestanas.iter().flat_map(|p| p.vista.iter().chain(p.reemplazo.iter()));
                    for vista in vistas.chain(self.guardianes.values()) {
                        motor::nivel_rastreo(&vista.webview(), estricta);
                    }
                }
                config::registrar(&format!("protección de rastreo del motor: estricta={estricta}"));
                self.ocultar_menu();
                self.recargar_activa();
            }
            "reactivar" => {
                if let Some(o) = self.config["excepciones"][&sitio].as_object_mut() {
                    o.remove("sin_bloqueo");
                }
                self.bloqueo.quitar_ahora(&sitio, "*");
                self.aplicar_config();
                self.ocultar_menu();
                self.recargar_activa();
            }
            _ => {}
        }
    }

    fn crear_emergente(&mut self, objetivo: &EventLoopWindowTarget<Ev>) -> Option<Emergente> {
        let constructor_ventana = WindowBuilder::new()
            .with_decorations(false)
            .with_resizable(false)
            // Se crea fuera de la pantalla y luego se oculta (en algunos sistemas
            // la ventana necesita existir "visible" para poder alojar la vista)
            .with_position(PhysicalPosition::new(-20000, -20000))
            .with_inner_size(LogicalSize::new(240.0, 100.0));
        #[cfg(windows)]
        let constructor_ventana = {
            use tao::platform::windows::{WindowBuilderExtWindows, WindowExtWindows};
            constructor_ventana.with_owner_window(self.ventana.hwnd()).with_skip_taskbar(true)
        };
        let ventana = constructor_ventana.build(objetivo).ok()?;
        let (dir, fondo, proxy) = (self.dir_interfaz.clone(), self.fondo.clone(), self.proxy.clone());
        let config = self.config.clone();
        let vista = constructor(&mut self.contexto, &config)
            .with_url(format!("{BASE_MENU}/menu.html"))
            .with_bounds(Rect {
                position: LogicalPosition::new(0.0, 0.0).into(),
                size: LogicalSize::new(240.0, 100.0).into(),
            })
            .with_asynchronous_custom_protocol(ESQUEMA_MENU.into(), move |_, req, resp| {
                protocolo::manejar(&dir, &fondo, req, resp)
            })
            .with_ipc_handler(move |req| {
                let _ = proxy.send_event(Ev::Menu(req.into_body()));
            })
            .build_as_child(&ventana)
            .ok()?;
        ventana.set_visible(false);
        Some(Emergente { ventana, vista, nombre: String::new(), pos: (0.0, 0.0), lista: false, pendiente: None, mostrado: Instant::now(), visible: false })
    }

    fn ocultar_menu(&mut self) {
        if let Some(e) = self.emergente.as_mut() {
            if e.visible {
                e.visible = false;
                e.ventana.set_visible(false);
                let _ = e.vista.evaluate_script("window.menu && menu.vaciar && menu.vaciar()");
                self.cierre_emergente = Some((e.nombre.clone(), Instant::now()));
            }
        }
    }

    /// ¿El panel emergente sigue siendo la ventana activa?
    #[cfg(windows)]
    fn emergente_activo(&self) -> bool {
        use tao::platform::windows::WindowExtWindows;
        self.emergente.as_ref().is_some_and(|e| motor::ventana_al_frente() == e.ventana.hwnd())
    }

    fn al_mensaje_menu(&mut self, texto: &str) {
        let Ok(v) = serde_json::from_str::<Value>(texto) else { return };
        match v["tipo"].as_str().unwrap_or("") {
            "listo" => {
                if let Some(e) = self.emergente.as_mut() {
                    e.lista = true;
                    if let Some(carga) = e.pendiente.take() {
                        let _ = e.vista.evaluate_script(&format!("menu.mostrar({carga})"));
                    }
                }
            }
            "tam" => {
                // El menú ya se dibujó y nos dice cuánto mide: lo colocamos y mostramos
                let (w, h) = (v["w"].as_f64().unwrap_or(200.0), v["h"].as_f64().unwrap_or(100.0));
                let s = self.ventana.scale_factor();
                let origen = self.ventana.inner_position().unwrap_or_default();
                // Un panel que cerraste no se vuelve a mostrar solo (solo cuando tú lo abres)
                if self.cierre_emergente.is_some() {
                    return;
                }
                let Some(e) = self.emergente.as_mut() else { return };
                e.mostrado = Instant::now();
                let mut x = origen.x as f64 + e.pos.0 * s;
                let mut y = origen.y as f64 + e.pos.1 * s;
                if let Some(m) = self.ventana.current_monitor() {
                    let (mx, my) = (m.position().x as f64, m.position().y as f64);
                    let (mw, mh) = (m.size().width as f64, m.size().height as f64);
                    x = x.min(mx + mw - w * s).max(mx);
                    y = y.min(my + mh - h * s).max(my);
                }
                e.ventana.set_inner_size(LogicalSize::new(w, h));
                let _ = e.vista.set_bounds(Rect {
                    position: LogicalPosition::new(0.0, 0.0).into(),
                    size: LogicalSize::new(w, h).into(),
                });
                config::registrar(&format!("panel '{}' {}x{} en ({x:.0},{y:.0})", e.nombre, w, h));
                e.visible = true;
                e.ventana.set_visible(true);
                e.ventana.set_outer_position(PhysicalPosition::new(x, y));
                e.ventana.set_focus();
                let _ = e.vista.focus();
            }
            "elegido" => {
                let nombre = self.emergente.as_ref().map(|e| e.nombre.clone()).unwrap_or_default();
                if v["cerrar"].as_bool().unwrap_or(true) {
                    self.ocultar_menu();
                }
                let id = v["id"].clone();
                self.js(&format!("navegador.menuElegido({}, {id})", json!(nombre)));
            }
            "zoom" => {
                let z = self.cambiar_zoom(v["paso"].as_i64().unwrap_or(0) as i32);
                if let Some(e) = &self.emergente {
                    let _ = e.vista.evaluate_script(&format!("menu.ponerZoom({})", (z * 100.0).round()));
                }
            }
            // ---- Personalización > Tema ----
            // Un cambio en vivo (`final` = soltaste el control: entonces se guarda en el archivo)
            "tema_ajuste" => {
                let clave = v["clave"].as_str().unwrap_or("");
                if let Some(valor) = valor_tema(clave, &v["valor"]) {
                    self.config["tema"][clave] = valor;
                    self.enviar_config();
                    if v["final"].as_bool().unwrap_or(true) {
                        config::guardar(&self.config);
                    }
                }
            }
            // Guardar la combinación actual con un nombre (si ya existe ese nombre, se reemplaza)
            "tema_guardar" => {
                let nombre: String = v["nombre"].as_str().unwrap_or("").trim().chars().take(40).collect();
                if nombre.is_empty() {
                    return;
                }
                if !self.config["temas"].is_array() {
                    self.config["temas"] = json!([]);
                }
                let nuevo = json!({ "nombre": nombre, "valores": tema_actual(&self.config) });
                let temas = self.config["temas"].as_array_mut().unwrap();
                match temas.iter_mut().find(|t| t["nombre"] == nombre.as_str()) {
                    Some(t) => *t = nuevo,
                    None => temas.push(nuevo),
                }
                config::guardar(&self.config);
                self.refrescar_personalizacion(false);
            }
            "tema_aplicar" | "tema_quitar" => {
                let Some(i) = v["i"].as_u64().map(|i| i as usize) else { return };
                let Some(temas) = self.config["temas"].as_array_mut().filter(|t| i < t.len()) else { return };
                if v["tipo"] == "tema_quitar" {
                    temas.remove(i);
                } else {
                    let valores = temas[i]["valores"].clone();
                    for clave in CLAVES_TEMA {
                        if let Some(x) = valor_tema(clave, &valores[*clave]) {
                            self.config["tema"][*clave] = x;
                        }
                    }
                    self.enviar_config();
                }
                config::guardar(&self.config);
                self.refrescar_personalizacion(false);
            }
            // ---- Iconos propios ----
            // ---- Diseño propio de las pestañas (una imagen para la activa y otra para las demás) ----
            "piel_subir" => {
                let cual = if v["cual"] == "inactiva" { "piel_inactiva" } else { "piel_activa" };
                let elegido = rfd::FileDialog::new()
                    .set_title("Elige la imagen de tus pestañas (PNG, GIF, WebP o SVG)")
                    .add_filter("Imágenes", &["png", "gif", "webp", "svg"])
                    .pick_file();
                let ahora = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|t| t.as_millis() as u64).unwrap_or(0);
                if let Some(archivo) = elegido.and_then(|r| std::fs::read(r).ok()).and_then(|d| iconos::guardar_piel(&d, ahora)) {
                    // La imagen de antes de ese hueco se borra (si no la usa el otro)
                    let vieja = self.config["tema"][cual].as_str().unwrap_or("").to_string();
                    let otro = if cual == "piel_activa" { "piel_inactiva" } else { "piel_activa" };
                    if !vieja.is_empty() && self.config["tema"][otro].as_str() != Some(vieja.as_str()) {
                        if let Some(a) = iconos::archivo_piel(&vieja) {
                            let _ = std::fs::remove_file(a);
                        }
                    }
                    self.config["tema"][cual] = json!(archivo);
                    config::guardar(&self.config);
                    self.enviar_config();
                }
                self.refrescar_personalizacion(true);
            }
            "piel_quitar" => {
                let cual = if v["cual"] == "inactiva" { "piel_inactiva" } else { "piel_activa" };
                let vieja = self.config["tema"][cual].as_str().unwrap_or("").to_string();
                let otro = if cual == "piel_activa" { "piel_inactiva" } else { "piel_activa" };
                if !vieja.is_empty() && self.config["tema"][otro].as_str() != Some(vieja.as_str()) {
                    if let Some(a) = iconos::archivo_piel(&vieja) {
                        let _ = std::fs::remove_file(a);
                    }
                }
                self.config["tema"][cual] = json!("");
                config::guardar(&self.config);
                self.enviar_config();
                self.refrescar_personalizacion(false);
            }
            // Pack: las dos imágenes de pestaña en un archivo, para compartirlas
            "pieles_exportar" => {
                let destino = rfd::FileDialog::new()
                    .set_title("Guardar tu diseño de pestañas")
                    .set_file_name("mis-pestanas.soluspestanas")
                    .add_filter("Diseño de pestañas de Solus", &["soluspestanas"])
                    .save_file();
                if let Some(ruta) = destino {
                    let leer = |clave: &str| self.config["tema"][clave].as_str().and_then(iconos::archivo_piel)
                        .and_then(|a| std::fs::read(a).ok()).map(|d| a_base64(&d));
                    let pack = json!({ "formato": "solus-pestanas", "version": 1, "activa": leer("piel_activa"), "inactiva": leer("piel_inactiva") });
                    let _ = std::fs::write(ruta, serde_json::to_string_pretty(&pack).unwrap_or_default());
                }
                self.refrescar_personalizacion(true);
            }
            "pieles_importar" => {
                let elegido = rfd::FileDialog::new()
                    .set_title("Elige un diseño de pestañas de Solus")
                    .add_filter("Diseño de pestañas de Solus", &["soluspestanas", "json"])
                    .pick_file();
                let pack = elegido.as_ref()
                    .filter(|r| std::fs::metadata(r).is_ok_and(|m| m.len() < 20 * 1024 * 1024))
                    .and_then(|r| std::fs::read_to_string(r).ok())
                    .and_then(|t| serde_json::from_str::<Value>(&t).ok())
                    .filter(|p| p["formato"] == "solus-pestanas");
                if let Some(pack) = pack {
                    let ahora = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|t| t.as_millis() as u64).unwrap_or(0);
                    for (n, (cual, clave)) in [("activa", "piel_activa"), ("inactiva", "piel_inactiva")].into_iter().enumerate() {
                        let datos = pack[cual].as_str().and_then(desde_base64);
                        let archivo = datos.as_deref().and_then(|d| iconos::guardar_piel(d, ahora + n as u64));
                        self.config["tema"][clave] = json!(archivo.unwrap_or_default());
                    }
                    config::guardar(&self.config);
                    self.enviar_config();
                }
                self.refrescar_personalizacion(true);
            }
            // ---- Marcos de tu foto ----
            "marco_subir" => {
                let elegido = rfd::FileDialog::new()
                    .set_title("Elige tu marco (PNG, GIF, WebP o SVG con el centro transparente)")
                    .add_filter("Marcos", &["png", "gif", "webp", "svg"])
                    .pick_file();
                let ahora = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|t| t.as_millis() as u64).unwrap_or(0);
                let nombre_original = elegido.as_ref().and_then(|r| r.file_stem()).map(|n| n.to_string_lossy().chars().take(40).collect::<String>());
                let guardado = elegido.and_then(|r| std::fs::read(r).ok()).and_then(|d| iconos::guardar_marco(&d, ahora));
                if let Some(archivo) = guardado {
                    if !self.config["marcos"].is_array() {
                        self.config["marcos"] = json!([]);
                    }
                    self.config["marcos"].as_array_mut().unwrap().push(json!({ "archivo": archivo, "nombre": nombre_original.unwrap_or_default() }));
                    self.config["tema"]["marco"] = json!(format!("propio:{archivo}")); // Se pone ya
                    config::guardar(&self.config);
                    self.enviar_config();
                }
                self.refrescar_personalizacion(true);
            }
            "marco_quitar" => {
                let archivo = v["archivo"].as_str().unwrap_or("").to_string();
                if !iconos::nombre_marco_valido(&archivo) {
                    return;
                }
                if let Some(a) = iconos::archivo_marco(&archivo) {
                    let _ = std::fs::remove_file(a);
                }
                if let Some(l) = self.config["marcos"].as_array_mut() {
                    l.retain(|m| m["archivo"] != archivo.as_str());
                }
                if self.config["tema"]["marco"] == format!("propio:{archivo}").as_str() {
                    self.config["tema"]["marco"] = json!("ninguno");
                }
                config::guardar(&self.config);
                self.enviar_config();
                self.refrescar_personalizacion(false);
            }
            // Pack: todos tus marcos en un archivo
            "marcos_exportar" => {
                let destino = rfd::FileDialog::new()
                    .set_title("Guardar tu pack de marcos")
                    .set_file_name("mis-marcos.solusmarcos")
                    .add_filter("Pack de marcos de Solus", &["solusmarcos"])
                    .save_file();
                if let Some(ruta) = destino {
                    let lista: Vec<Value> = self.config["marcos"].as_array().cloned().unwrap_or_default().iter().filter_map(|m| {
                        let datos = m["archivo"].as_str().and_then(iconos::archivo_marco).and_then(|a| std::fs::read(a).ok())?;
                        Some(json!({ "nombre": m["nombre"], "datos": a_base64(&datos) }))
                    }).collect();
                    let nombre = ruta.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                    let pack = json!({ "formato": "solus-marcos", "version": 1, "nombre": nombre, "marcos": lista });
                    let _ = std::fs::write(ruta, serde_json::to_string_pretty(&pack).unwrap_or_default());
                }
                self.refrescar_personalizacion(true);
            }
            "marcos_importar" => {
                let elegido = rfd::FileDialog::new()
                    .set_title("Elige un pack de marcos de Solus")
                    .add_filter("Pack de marcos de Solus", &["solusmarcos", "json"])
                    .pick_file();
                let pack = elegido.as_ref()
                    .filter(|r| std::fs::metadata(r).is_ok_and(|m| m.len() < 60 * 1024 * 1024))
                    .and_then(|r| std::fs::read_to_string(r).ok())
                    .and_then(|t| serde_json::from_str::<Value>(&t).ok())
                    .filter(|p| p["formato"] == "solus-marcos" && p["marcos"].is_array());
                if let Some(pack) = pack {
                    let base = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|t| t.as_millis() as u64).unwrap_or(0);
                    if !self.config["marcos"].is_array() {
                        self.config["marcos"] = json!([]);
                    }
                    let mut puestos = 0;
                    for (n, m) in pack["marcos"].as_array().unwrap().iter().enumerate().take(200) {
                        let datos = m["datos"].as_str().and_then(desde_base64);
                        if let Some(archivo) = datos.as_deref().and_then(|d| iconos::guardar_marco(d, base + n as u64)) {
                            let nombre: String = m["nombre"].as_str().unwrap_or("").chars().take(40).collect();
                            self.config["marcos"].as_array_mut().unwrap().push(json!({ "archivo": archivo, "nombre": nombre }));
                            puestos += 1;
                        }
                    }
                    config::registrar(&format!("pack de marcos importado: {puestos} marcos"));
                    config::guardar(&self.config);
                }
                self.refrescar_personalizacion(true);
            }
            "iconos_propios_activo" => {
                self.config["iconos_propios_activo"] = json!(v["valor"].as_bool().unwrap_or(false));
                config::guardar(&self.config);
                self.enviar_config();
            }
            "icono_subir" => {
                let icono = v["icono"].as_str().unwrap_or("").to_string();
                if !iconos::PROPIOS.contains(&icono.as_str()) {
                    return;
                }
                let elegido = rfd::FileDialog::new()
                    .set_title("Elige tu icono (SVG, PNG, ICO, WebP, GIF o JPG)")
                    .add_filter("Iconos", &["svg", "png", "ico", "webp", "gif", "jpg", "jpeg"])
                    .pick_file();
                let datos = elegido.and_then(|r| std::fs::read(r).ok());
                if let Some(nombre) = datos.as_deref().and_then(|d| iconos::guardar_propio(&icono, d)) {
                    let ahora = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|t| t.as_millis() as u64).unwrap_or(0);
                    // Los SVG se tiñen con el color de los iconos; las imágenes de color se ven tal cual
                    self.config["iconos_propios"][&icono] = json!({ "archivo": nombre, "tenir": nombre.ends_with(".svg"), "v": ahora });
                    self.config["iconos_propios_activo"] = json!(true);
                    config::guardar(&self.config);
                    self.enviar_config();
                }
                self.refrescar_personalizacion(true);
            }
            "icono_quitar" => {
                let icono = v["icono"].as_str().unwrap_or("");
                if iconos::PROPIOS.contains(&icono) {
                    iconos::quitar_propio(icono);
                    if let Some(m) = self.config["iconos_propios"].as_object_mut() {
                        m.remove(icono);
                    }
                    config::guardar(&self.config);
                    self.enviar_config();
                    self.refrescar_personalizacion(false);
                }
            }
            "icono_tenir" => {
                let icono = v["icono"].as_str().unwrap_or("");
                if self.config["iconos_propios"][icono].is_object() {
                    self.config["iconos_propios"][icono]["tenir"] = json!(v["valor"].as_bool().unwrap_or(true));
                    config::guardar(&self.config);
                    self.enviar_config();
                }
            }
            // Un pack: todos tus iconos en un solo archivo, para compartirlo
            "iconos_exportar" => {
                let destino = rfd::FileDialog::new()
                    .set_title("Guardar tu pack de iconos")
                    .set_file_name("mis-iconos.solusiconos")
                    .add_filter("Pack de iconos de Solus", &["solusiconos"])
                    .save_file();
                if let Some(ruta) = destino {
                    let mut lista = serde_json::Map::new();
                    for (icono, info) in self.config["iconos_propios"].as_object().cloned().unwrap_or_default() {
                        let archivo = info["archivo"].as_str().and_then(iconos::archivo_propio);
                        if let Some(datos) = archivo.and_then(|a| std::fs::read(a).ok()) {
                            lista.insert(icono, json!({ "datos": a_base64(&datos), "tenir": info["tenir"] }));
                        }
                    }
                    let nombre = ruta.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                    let pack = json!({ "formato": "solus-iconos", "version": 1, "nombre": nombre, "iconos": lista });
                    let _ = std::fs::write(ruta, serde_json::to_string_pretty(&pack).unwrap_or_default());
                }
                self.refrescar_personalizacion(true);
            }
            "iconos_importar" => {
                let elegido = rfd::FileDialog::new()
                    .set_title("Elige un pack de iconos de Solus")
                    .add_filter("Pack de iconos de Solus", &["solusiconos", "json"])
                    .pick_file();
                let pack = elegido.as_ref()
                    .filter(|r| std::fs::metadata(r).is_ok_and(|m| m.len() < 20 * 1024 * 1024))
                    .and_then(|r| std::fs::read_to_string(r).ok())
                    .and_then(|t| serde_json::from_str::<Value>(&t).ok())
                    .filter(|p| p["formato"] == "solus-iconos" && p["iconos"].is_object());
                if let Some(pack) = pack {
                    let ahora = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|t| t.as_millis() as u64).unwrap_or(0);
                    let mut puestos = 0;
                    for (icono, info) in pack["iconos"].as_object().unwrap() {
                        let datos = info["datos"].as_str().and_then(desde_base64);
                        if let Some(nombre) = datos.as_deref().and_then(|d| iconos::guardar_propio(icono, d)) {
                            let tenir = info["tenir"].as_bool().unwrap_or(nombre.ends_with(".svg"));
                            self.config["iconos_propios"][icono] = json!({ "archivo": nombre, "tenir": tenir, "v": ahora });
                            puestos += 1;
                        }
                    }
                    config::registrar(&format!("pack de iconos importado: {puestos} iconos"));
                    if puestos > 0 {
                        self.config["iconos_propios_activo"] = json!(true);
                        config::guardar(&self.config);
                        self.enviar_config();
                    }
                }
                self.refrescar_personalizacion(true);
            }
            "tema_restablecer" => {
                let base = tema_por_defecto();
                for clave in CLAVES_TEMA {
                    self.config["tema"][*clave] = base[*clave].clone();
                }
                config::guardar(&self.config);
                self.enviar_config();
                self.refrescar_personalizacion(false);
            }
            // Un tema en un archivo, para compartirlo (o para los packs del futuro)
            "tema_exportar" => {
                let destino = rfd::FileDialog::new()
                    .set_title("Guardar tu tema")
                    .set_file_name("mi-tema.solustema")
                    .add_filter("Tema de Solus", &["solustema"])
                    .save_file();
                if let Some(ruta) = destino {
                    let nombre = ruta.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                    let archivo = json!({ "formato": "solus-tema", "version": 1, "nombre": nombre, "valores": tema_actual(&self.config) });
                    let _ = std::fs::write(ruta, serde_json::to_string_pretty(&archivo).unwrap_or_default());
                }
                self.refrescar_personalizacion(true);
            }
            "tema_importar" => {
                let elegido = rfd::FileDialog::new()
                    .set_title("Elige un tema de Solus")
                    .add_filter("Tema de Solus", &["solustema", "json"])
                    .pick_file();
                let leido = elegido.as_ref()
                    .and_then(|r| std::fs::read_to_string(r).ok())
                    .and_then(|t| serde_json::from_str::<Value>(&t).ok())
                    .filter(|t| t["formato"] == "solus-tema" && t["valores"].is_object());
                if let Some(archivo) = leido {
                    let mut valores = tema_por_defecto();
                    for clave in CLAVES_TEMA {
                        if let Some(x) = valor_tema(clave, &archivo["valores"][*clave]) {
                            valores[*clave] = x.clone();
                            self.config["tema"][*clave] = x;
                        }
                    }
                    // También queda en "Mis temas"
                    let nombre: String = archivo["nombre"].as_str().filter(|n| !n.trim().is_empty()).unwrap_or("Tema importado")
                        .trim().chars().take(40).collect();
                    if !self.config["temas"].is_array() {
                        self.config["temas"] = json!([]);
                    }
                    let temas = self.config["temas"].as_array_mut().unwrap();
                    temas.retain(|t| t["nombre"] != nombre.as_str());
                    temas.push(json!({ "nombre": nombre, "valores": valores }));
                    config::guardar(&self.config);
                    self.enviar_config();
                }
                self.refrescar_personalizacion(true);
            }
            "idioma" => self.poner_idioma(v["valor"].as_str().unwrap_or("")),
            // Acceso rápido
            "rapidos_fuera" => self.rapidos_raton(false),
            "rapidos_dentro" => self.rapidos_raton(true),
            "rapido_abrir" => self.abrir_rapido(v["i"].as_u64().unwrap_or(0) as usize),
            "rapido_quitar" => self.quitar_rapido(v["i"].as_u64().unwrap_or(99) as usize),
            "rapido_anadir" => self.anadir_rapido(),
            // Pinboards (lupa)
            "pin_crear" => {
                let id = self.pinboards.lock().map(|mut p| p.crear(v["nombre"].as_str().unwrap_or(""), v["color"].as_str().unwrap_or(""))).ok();
                self.refrescar_lupa();
                if let (Some(id), true) = (id, v["abrir"].as_bool().unwrap_or(false)) {
                    self.abrir_tablero(&id);
                }
            }
            "pin_renombrar" => {
                if let Ok(mut p) = self.pinboards.lock() { p.renombrar(v["id"].as_str().unwrap_or(""), v["nombre"].as_str().unwrap_or("")); }
                self.refrescar_lupa();
                self.refrescar_tableros_abiertos();
            }
            "pin_borrar" => {
                let id = v["id"].as_str().unwrap_or("").to_string();
                if let Ok(mut p) = self.pinboards.lock() { p.borrar(&id); }
                self.refrescar_lupa();
                self.refrescar_tableros_abiertos();
            }
            "pin_abrir" => self.abrir_tablero(v["id"].as_str().unwrap_or("")),
            // Interruptor de PÁGINAS: fondo invisible encendido o apagado (sin perder los ajustes)
            "paginas_transparencia" => {
                self.config["paginas"]["transparencia"] = json!(v["valor"].as_bool().unwrap_or(true));
                config::guardar(&self.config);
                self.aplicar_transparencia();
                self.enviar_config();
                self.refrescar_personalizacion(false);
            }
            "fondo_activo" | "fondo_elegir" | "fondo_quitar" => {
                let tipo = v["tipo"].as_str().unwrap_or("").to_string();
                self.accion_fondo(&tipo, &v);
            }
            "fondo_anadir" => self.elegir_fondo(),
            "fondo_miniatura" => {
                let fondo = v["i"].as_u64().and_then(|i| protocolo::fondo_de_biblioteca(i as usize));
                let datos = v["datos"].as_str().and_then(|d| d.strip_prefix("data:image/jpeg;base64,")).and_then(desde_base64);
                if let (Some(fondo), Some(datos)) = (fondo, datos.filter(|d| d.len() < 500_000)) {
                    let _ = std::fs::create_dir_all(protocolo::carpeta_miniaturas());
                    let _ = std::fs::write(protocolo::ruta_miniatura(&fondo), datos);
                }
            }
            "tema_paginas" => {
                // Tema claro u oscuro para las webs: se aplica ya en todas las pestañas abiertas
                let tema = match v["valor"].as_str() {
                    Some("claro") => "claro",
                    Some("oscuro") => "oscuro",
                    _ => "auto",
                };
                self.config["paginas"]["tema"] = json!(tema);
                config::guardar(&self.config);
                #[cfg(windows)]
                {
                    use wry::WebViewExtWindows;
                    for vista in self.pestanas.iter().flat_map(|p| [p.vista.as_ref(), p.reemplazo.as_ref()]).flatten() {
                        motor::tema_paginas(&vista.webview(), tema);
                    }
                }
                // Con las páginas transparentes, el color de fondo de cada web cambió: que lo vuelvan a leer
                for vista in self.pestanas.iter().flat_map(|p| [p.vista.as_ref(), p.reemplazo.as_ref()]).flatten() {
                    let _ = vista.evaluate_script("window.__solusReleerColor && window.__solusReleerColor()");
                    let _ = vista.evaluate_script(SCRIPT_TEMA_YOUTUBE);
                }
            }
            "ajuste" => self.ajuste(v["clave"].as_str().unwrap_or(""), v["valor"].as_f64().unwrap_or(0.0), v["final"].as_bool().unwrap_or(false)),
            // La flechita del panel de servicios: el mismo panel pasa a mostrar tus cuentas (y viceversa)
            "accion" if matches!(v["accion"].as_str(), Some("ver_cuentas" | "ver_servicios")) => {
                let (nombre, datos, ancho) = if v["accion"] == "ver_cuentas" {
                    ("cuentas", self.datos_lista_cuentas(), 300.0)
                } else {
                    ("servicios", self.datos_servicios(), 320.0)
                };
                if let Some(e) = self.emergente.as_mut() {
                    // Mismo borde derecho que antes (los dos paneles no miden igual)
                    let antes = if e.nombre == "cuentas" { 300.0 } else { 320.0 };
                    e.pos.0 += antes - ancho;
                    e.nombre = nombre.to_string();
                    let carga = json!({ "tipo": nombre, "datos": datos });
                    let _ = e.vista.evaluate_script(&format!("menu.mostrar({carga})"));
                }
            }
            "restablecer_aspecto" => {
                for (clave, valor) in [("opacidad", 0.35), ("difuminar", 0.0), ("elementos", 0.0), ("vineta", 0.0),
                                       ("pag_solidez", 1.0), ("pag_opacidad", 0.0), ("pag_difuminar", 0.0), ("pag_vineta", 0.0)] {
                    self.ajuste(clave, valor, false);
                }
                config::guardar(&self.config);
                let datos = self.datos_personalizacion();
                if let Some(e) = &self.emergente {
                    let _ = e.vista.evaluate_script(&format!("menu.ponerAspecto({datos})"));
                }
            }
            "accion" => self.accion_panel(&v),
            "error_js" => config::registrar(&format!("ERROR panel: {}", v["texto"].as_str().unwrap_or(""))),
            "cerrar" => self.ocultar_menu(),
            _ => {}
        }
    }

    // ----- Mensajes de la interfaz -----

    /// Devuelve true si hay que cerrar la ventana.
    fn al_mensaje_interfaz(&mut self, objetivo: &EventLoopWindowTarget<Ev>, texto: &str) -> bool {
        let Ok(v) = serde_json::from_str::<Value>(texto) else { return false };
        let id = v["id"].as_u64().map(|n| n as u32);
        match v["tipo"].as_str().unwrap_or("") {
            "listo" => {
                // La interfaz se cargó (o recargó): le contamos todo
                self.enviar_config();
                self.enviar_buscador();
                self.enviar_ventana();
                self.enviar_cuentas();
                self.enviar_estado();
                if self.vista_activa().is_none() {
                    self.enfocar_barra();
                }
            }
            "alto_barra" => {
                self.alto_barra = v["alto"].as_f64().unwrap_or(80.0);
                self.acomodar();
            }
            "nueva_pestana" => self.nueva_pestana(v["url"].as_str().map(String::from)),
            "activar" => self.activar(id.unwrap_or(self.activa)),
            "cerrar" => self.cerrar(id.unwrap_or(self.activa)),
            "siguiente" => self.mover_activa(1),
            "anterior" => self.mover_activa(-1),
            "navegar" => self.navegar(v["texto"].as_str().unwrap_or("")),
            "atras" => { if let Some(w) = self.vista_activa() { let _ = w.evaluate_script("history.back()"); } }
            "adelante" => { if let Some(w) = self.vista_activa() { let _ = w.evaluate_script("history.forward()"); } }
            "recargar" => { if let Some(w) = self.vista_activa() { let _ = w.reload(); } }
            "zoom" => {
                let z = self.cambiar_zoom(v["paso"].as_i64().unwrap_or(0) as i32);
                self.js(&format!("navegador.zoom({})", (z * 100.0).round()));
            }
            "ventana" => match v["accion"].as_str().unwrap_or("") {
                "minimizar" => self.ventana.set_minimized(true),
                "maximizar" => self.alternar_maximizar(),
                "cerrar" => return true,
                "arrastrar" => {
                    // Si estaba en "maximizado propio", al arrastrar vuelve a su tamaño normal
                    if let Some((_, tam)) = self.max_propio.take() {
                        self.ventana.set_inner_size(tam);
                        self.enviar_ventana();
                    }
                    let _ = self.ventana.drag_window();
                }
                _ => {}
            },
            "redimensionar" => {
                let dir = match v["dir"].as_str().unwrap_or("") {
                    "n" => ResizeDirection::North,
                    "s" => ResizeDirection::South,
                    "e" => ResizeDirection::East,
                    "o" => ResizeDirection::West,
                    "ne" => ResizeDirection::NorthEast,
                    "no" => ResizeDirection::NorthWest,
                    "se" => ResizeDirection::SouthEast,
                    _ => ResizeDirection::SouthWest,
                };
                if !self.maximizada() {
                    let _ = self.ventana.drag_resize_window(dir);
                }
            }
            "menu" => {
                let pos = (v["x"].as_f64().unwrap_or(0.0), v["y"].as_f64().unwrap_or(0.0));
                let nombre = v["nombre"].as_str().unwrap_or("").to_string();
                self.mostrar_emergente(objetivo, &nombre, pos, json!({ "tipo": "menu", "items": v["items"] }));
            }
            "panel" => {
                let pos = (v["x"].as_f64().unwrap_or(0.0), v["y"].as_f64().unwrap_or(0.0));
                match v["nombre"].as_str().unwrap_or("") {
                    "escudo" => {
                        let mut datos = self.bloqueo.detalle(self.activa);
                        datos["estricto"] = json!(self.config["privacidad"]["rastreo_estricto"].as_bool().unwrap_or(true));
                        datos["privada"] = json!(self.privada);
                        datos["pc_aleatorio"] = json!(self.config["privacidad"]["pc_aleatorio"].as_bool().unwrap_or(true));
                        datos["molestias"] = json!(self.config["privacidad"]["molestias"].as_bool().unwrap_or(true));
                        datos["webs_peligrosas"] = json!(self.config["privacidad"]["webs_peligrosas"].as_bool().unwrap_or(true));
                        let (n, hace) = self.peligro.estado();
                        datos["peligro_n"] = json!(n);
                        datos["peligro_hace"] = json!(hace);
                        datos["ruido_huella"] = json!(self.config["privacidad"]["ruido_huella"].as_bool().unwrap_or(true));
                        datos["smartscreen"] = json!(self.config["privacidad"]["smartscreen"].as_bool().unwrap_or(false));
                        // Lo que el motor está usando AHORA (si lo cambiaste, falta reiniciar)
                        datos["smartscreen_activo"] = json!(self.smartscreen_al_arrancar);
                        datos["dns_cifrado"] = json!(self.config["privacidad"]["dns_cifrado"].as_bool().unwrap_or(true));
                        datos["dns_cifrado_activo"] = json!(self.dns_al_arrancar);
                        self.mostrar_emergente(objetivo, "escudo", pos, json!({ "tipo": "escudo", "datos": datos }));
                    }
                    "lupa" => {
                        let datos = self.datos_lupa();
                        self.mostrar_emergente(objetivo, "lupa", pos, json!({ "tipo": "lupa", "datos": datos }));
                    }
                    // Cookies guardadas, por espacio (general y cada cuenta) y por web
                    "cookies" => {
                        self.leer_todas_las_cookies();
                        let datos = self.datos_cookies();
                        self.mostrar_emergente(objetivo, "cookies", pos, json!({ "tipo": "cookies", "datos": datos }));
                    }
                    // Botón del buscador (al principio de la barra): elegir con cuál buscar
                    // La estrella de la barra: guarda la página (si no lo estaba) y deja cambiar nombre y carpeta
                    "marcador" => {
                        let id_p = self.activa;
                        let pagina = self.pestanas.iter().find(|p| p.id == id_p).map(|p| (p.url.clone(), p.titulo.clone()));
                        if let Some((url, titulo)) = pagina.filter(|(u, _)| u.starts_with("http")) {
                            let id = match self.marcadores.buscar_url(&url) {
                                Some(id) => id,
                                None => {
                                    let carpeta = self.marcadores.ultima_carpeta;
                                    let nombre = if titulo.trim().is_empty() { url.clone() } else { titulo };
                                    let id = self.marcadores.agregar_enlace(carpeta, &nombre, &url);
                                    self.marcadores.guardar();
                                    self.buscar_iconos(vec![bloqueo::host_de(&url)]);
                                    self.enviar_estado();
                                    id
                                }
                            };
                            let datos = self.marcadores.datos_marcador(id);
                            self.mostrar_emergente(objetivo, "marcador", pos, json!({ "tipo": "marcador", "datos": datos }));
                        }
                    }
                    // Botón de descargas: la lista (y lo nuevo deja de estar "sin ver")
                    "descargas" => {
                        for d in &mut self.descargas {
                            d["vista"] = json!(true);
                        }
                        self.enviar_descargas();
                        let datos = self.datos_descargas();
                        self.mostrar_emergente(objetivo, "descargas", pos, json!({ "tipo": "descargas", "datos": datos }));
                    }
                    // El logo de Solus: tus marcadores, por carpetas
                    "marcadores" => {
                        let datos = self.datos_marcadores(None);
                        self.mostrar_emergente(objetivo, "marcadores", pos, json!({ "tipo": "marcadores", "datos": datos }));
                    }
                    "buscador" => {
                        let datos = self.datos_buscador();
                        self.mostrar_emergente(objetivo, "buscador", pos, json!({ "tipo": "buscador", "datos": datos }));
                    }
                    // Personalización: panel con los 4 ajustes de aspecto
                    "personalizacion" => {
                        let datos = self.datos_personalizacion();
                        self.mostrar_emergente(objetivo, "personalizacion", pos, json!({ "tipo": "personalizacion", "datos": datos }));
                    }
                    // Clic normal en la foto: servicios de la cuenta activa (o agregar la primera)
                    "servicios" => {
                        let datos = self.datos_servicios();
                        self.mostrar_emergente(objetivo, "servicios", pos, json!({ "tipo": "servicios", "datos": datos }));
                    }
                    // Otras cuentas del mismo tipo (normalmente se llega con la flechita de los servicios)
                    "cuentas" => {
                        let datos = self.datos_lista_cuentas();
                        self.mostrar_emergente(objetivo, "cuentas", pos, json!({ "tipo": "cuentas", "datos": datos }));
                    }
                    _ => {}
                }
            }
            "nueva_ventana" => abrir_nueva_ventana(v["privada"].as_bool().unwrap_or(false)),
            "elegir_fondo" => self.elegir_fondo(),
            "iniciar_sesion" => {
                let proveedor = v["proveedor"].as_str().unwrap_or("").to_string();
                self.iniciar_sesion(&proveedor, v["url"].as_str());
            }
            "cuentas_proveedor" => {
                self.cuentas.seleccionar_proveedor(v["proveedor"].as_str().unwrap_or(""));
                self.enviar_cuentas();
            }
            "cuentas_activar" => {
                self.cuentas.activar(v["id"].as_str().unwrap_or(""));
                self.enviar_cuentas();
                self.cambiar_cuenta_en_pagina();
            }
            "cuentas_separadas" => self.poner_cuentas_separadas(v["valor"].as_bool().unwrap_or(false)),
            "guardar_config" => {
                // Mezclamos lo que manda la interfaz con lo que ya había
                if v["config"].is_object() {
                    self.config = v["config"].clone();
                    self.aplicar_config();
                }
            }
            "editar_config" => config::abrir_en_editor(),
            "video_flotante" => {
                let nuevo = !self.config["pestanas"]["video_flotante"].as_bool().unwrap_or(true);
                self.config["pestanas"]["video_flotante"] = json!(nuevo);
                config::guardar(&self.config);
                self.enviar_config();
                if !nuevo {
                    if let Some(id) = self.flotante.as_ref().map(|f| f.id) {
                        self.devolver_flotante(id);
                    }
                }
                config::registrar(&format!("video flotante = {nuevo}"));
            }
            "liberar_pestanas" => {
                let encendido = self.tiempo_liberar().is_some();
                self.config["pestanas"]["liberar_minutos"] = json!(if encendido { 0 } else { config::LIBERAR_MINUTOS });
                config::guardar(&self.config);
                self.enviar_config();
                config::registrar(&format!("liberar pestañas sin usar = {}", !encendido));
            }
            "actualizaciones" => {
                let nuevo = !self.config["actualizaciones"]["automaticas"].as_bool().unwrap_or(true);
                self.config["actualizaciones"]["automaticas"] = json!(nuevo);
                self.actualizar_solo.store(nuevo, std::sync::atomic::Ordering::Relaxed);
                config::guardar(&self.config);
                self.enviar_config();
                config::registrar(&format!("actualizar Solus solo = {nuevo}"));
                if !self.privada {
                    let p = self.proxy.clone();
                    std::thread::spawn(move || {
                        let avisar = |a| { let _ = p.send_event(Ev::Actualizacion(a)); };
                        if let Some(a) = actualizador::buscar(&carpeta_actualizacion(), nuevo, &avisar) {
                            avisar(a);
                        }
                    });
                }
            }
            // Clic en el aviso: las novedades (o la descarga) en una pestaña nueva
            "ver_actualizacion" => {
                if matches!(self.actualizacion, Some(actualizador::Aviso::Instalada(_))) {
                    self.actualizacion = None;
                    self.enviar_actualizacion();
                }
                self.nueva_pestana(Some(actualizador::PAGINA.to_string()));
            }
            "restaurar_pestanas" => {
                let nuevo = !self.config["sesion"]["restaurar"].as_bool().unwrap_or(false);
                self.config["sesion"]["restaurar"] = json!(nuevo);
                config::guardar(&self.config);
                self.enviar_config();
                if nuevo {
                    self.guardar_sesion(true);
                } else {
                    sesion::borrar(); // Apagado: no queda la lista guardada
                }
                config::registrar(&format!("abrir con las pestañas de antes = {nuevo}"));
            }
            "bienvenida_lista" => self.terminar_bienvenida(v["modo"].as_str().unwrap_or("")),
            "rapidos_abrir" => {
                let pos = (v["x"].as_f64().unwrap_or(0.0), v["y"].as_f64().unwrap_or(0.0));
                self.abrir_rapidos(objetivo, pos);
            }
            "rapidos_fuera" => self.rapidos_raton(false),
            "rapidos_dentro" => self.rapidos_raton(true),
            "rapido" => self.abrir_rapido(v["n"].as_u64().unwrap_or(0).saturating_sub(1) as usize),
            "informacion" => self.abrir_informacion(),
            // Menú ⋯ > "Hacer Solus predeterminado": se anota en Windows y se abre Configuración para elegirlo
            "predeterminado" => {
                let bien = predeterminado::registrar();
                config::registrar(&format!("navegador predeterminado: registrado = {bien}"));
                predeterminado::abrir_ajustes_windows();
            }
            "idioma" => self.poner_idioma(v["valor"].as_str().unwrap_or("")),
            "error_js" => config::registrar(&format!("ERROR interfaz: {}", v["texto"].as_str().unwrap_or(""))),
            "recargar_interfaz" => {
                self.config = config::cargar();
                self.aplicar_config();
                let _ = self.interfaz.reload();
            }
            "herramientas" => { if let Some(w) = self.vista_activa() { w.open_devtools(); } }
            _ => {}
        }
        false
    }

    /// Espacio único: pregunta a Google, en una vista escondida, qué cuentas tienen sesión ahora.
    /// (Una página normal solo muestra la cuenta que está usando; las demás no se ven desde ahí.)
    fn leer_cuentas_google(&mut self) {
        // Como mucho una lectura cada 10 segundos
        if self.privada || self.separadas() || self.ultima_lectura_cuentas.is_some_and(|c| c.elapsed() < Duration::from_secs(10)) {
            return;
        }
        self.ultima_lectura_cuentas = Some(Instant::now());
        if let Some(vieja) = self.lector_cuentas.take() {
            self.soltar_vista(vieja, None); // Una que nunca contestó
        }
        self.lector_cuentas = self.crear_vista(ID_LISTA_CUENTAS, "https://accounts.google.com/SignOutOptions?hl=es", None);
        self.lectores_desde = Some(Instant::now());
    }

    /// La vista escondida contestó con la lista de cuentas de Google.
    fn al_lista_cuentas(&mut self, datos: &str) {
        if let Some(vista) = self.lector_cuentas.take() {
            self.soltar_vista(vista, None);
        }
        let Ok(v) = serde_json::from_str::<Value>(datos) else { return };
        let lista = v["lista"].as_array().cloned().unwrap_or_default();
        // Para diagnosticar: solo cantidades, nunca nombres ni correos
        config::registrar(&format!("cuentas de Google con sesión: {} (pista: {})", lista.len(), v["pista"]));
        if lista.is_empty() {
            return;
        }
        let mut cambio = false;
        let mut correos = Vec::new();
        let recien = self.login_reciente.is_some_and(|t| t.elapsed() < Duration::from_secs(600));
        for (n, c) in lista.iter().enumerate() {
            let correo = c["correo"].as_str().unwrap_or("");
            if !correo.contains('@') || correo.len() > 200 {
                continue;
            }
            if self.cuentas.esta_oculta(correo) {
                if !recien {
                    continue; // La quitaste: se ignora aunque Google tenga su sesión
                }
                self.cuentas.mostrar(correo);
            }
            let foto = c["foto"].as_str().unwrap_or("");
            let foto = if foto.starts_with("https://") && foto.len() < 2000 { foto } else { "" };
            let nombre: String = c["nombre"].as_str().unwrap_or("").chars().take(80).collect();
            let (id, nuevo) = self.cuentas.registrar("google", &nombre, correo, foto);
            self.cuentas.poner_indice(&id, n); // Google las numera en el orden en que las lista
            cambio |= nuevo;
            correos.push(correo.to_string());
        }
        cambio |= self.cuentas.conservar_solo("google", &correos);
        if self.cuentas.activa_de("google").is_none() {
            let primera = self.cuentas.datos()["lista"]
                .as_array()
                .and_then(|l| l.iter().find(|c| c["proveedor"] == "google"))
                .and_then(|c| c["id"].as_str().map(String::from));
            if let Some(id) = primera {
                self.cuentas.activar(&id);
                cambio = true;
            }
        }
        if cambio {
            self.enviar_cuentas();
            self.enviar_estado();
        }
    }

    /// La página oficial de Google/Microsoft nos dijo quién inició sesión.
    fn al_info_cuenta(&mut self, origen: u32, datos: &str) {
        let Some(p) = self.pestanas.iter().find(|p| p.id == origen) else { return };
        let unico = p.cuenta.is_none() && !self.privada && !self.separadas();
        let cuenta = match p.cuenta.clone() {
            Some(c) => c,
            None if unico => String::new(),
            None => return,
        };
        // Solo creemos lo que venga de las webs de Google o Microsoft
        let host = bloqueo::host_de(&p.url);
        let base = bloqueo::dominio_base(&host);
        let confiable = ["google.com", "live.com", "microsoft.com", "office.com", "outlook.com", "microsoft365.com"].contains(&base.as_str());
        let Ok(v) = serde_json::from_str::<Value>(datos) else { return };
        // Para diagnosticar: solo se anota de qué web vino y si traía foto (nunca el nombre ni el correo)
        config::registrar(&format!(
            "datos de cuenta recibidos: pestaña={origen} cuenta={cuenta} web={base} aceptados={confiable} con_foto={}",
            !v["foto"].as_str().unwrap_or("").is_empty()
        ));
        if !confiable {
            return;
        }
        let foto = v["foto"].as_str().unwrap_or("");
        let foto = if foto.starts_with("data:image/") || foto.starts_with("https://") { foto } else { "" };
        if unico {
            // Espacio único: la cuenta se anota sola por su correo. Y si es la pestaña que estás
            // viendo, esa pasa a ser la activa (por ejemplo, si cambiaste desde el selector de Google).
            let correo = v["correo"].as_str().unwrap_or("");
            let Some(proveedor) = cuentas::proveedor_de(&host).filter(|_| correo.contains('@')) else { return };
            if proveedor == "microsoft" {
                return; // Las cuentas de Microsoft se anotan desde su propio espacio
            }
            if self.cuentas.esta_oculta(correo) {
                if !self.login_reciente.is_some_and(|t| t.elapsed() < Duration::from_secs(600)) {
                    return; // Una cuenta que quitaste
                }
                self.cuentas.mostrar(correo);
            }
            let (id, mut cambio) = self.cuentas.registrar(proveedor, v["nombre"].as_str().unwrap_or(""), correo, foto);
            let ya_activa = self.cuentas.activa_de(proveedor).is_some_and(|c| c["id"] == id.as_str());
            if origen == self.activa && !ya_activa {
                self.cuentas.activar(&id);
                cambio = true;
            }
            if cambio {
                self.enviar_cuentas();
                self.enviar_estado();
                self.actualizar_catalogo_google();
            }
            return;
        }
        if self.cuentas.actualizar(
            &cuenta,
            v["nombre"].as_str().unwrap_or(""),
            v["correo"].as_str().unwrap_or(""),
            foto,
        ) {
            self.enviar_cuentas();
            self.enviar_estado();
            self.actualizar_catalogo_google();
        }
    }

    /// Abres YouTube desde Solus (barra de direcciones o menú de servicios): se apunta, para que
    /// entre con la cuenta de la tira y no con la última que recuerde YouTube.
    fn marcar_forzar_cuenta(&mut self, id: u32, url: &str) {
        let youtube = bloqueo::dominio_base(&bloqueo::host_de(url)) == "youtube.com";
        if let Some(p) = self.pestanas.iter_mut().find(|p| p.id == id) {
            p.forzar_cuenta = youtube;
        }
    }

    /// Espacio único: la página que estás viendo (YouTube) dice con qué cuenta de Google está.
    /// Lo que dice la página tiene prioridad: si la tira marca otra, la tira se corrige.
    fn al_cuenta_activa(&mut self, origen: u32, datos: &str) {
        if self.privada || self.separadas() || origen != self.activa {
            return;
        }
        let Some(p) = self.pestanas.iter().find(|p| p.id == origen) else { return };
        if cuentas::proveedor_de(&bloqueo::host_de(&p.url)) != Some("google") {
            return;
        }
        let Ok(v) = serde_json::from_str::<Value>(datos) else { return };
        let correo = v["correo"].as_str().unwrap_or("");
        if !correo.is_empty() && self.cuentas.esta_oculta(correo) {
            return;
        }
        let indice = v["indice"].as_str().and_then(|x| x.parse::<u64>().ok());
        let lista: Vec<Value> = self.cuentas.datos()["lista"].as_array().cloned().unwrap_or_default();
        let id_de = |c: &Value| c["id"].as_str().map(String::from);
        // Primero el número de sesión de la página (el más fiable); si no, el correo
        let por_indice = indice.and_then(|n| {
            lista.iter()
                .filter(|c| c["proveedor"] == "google")
                .find(|c| c["id"].as_str().and_then(|id| self.cuentas.indice(id)) == Some(n))
                .and_then(id_de)
        });
        let por_correo = lista.iter()
            .filter(|c| c["proveedor"] == "google")
            .find(|c| !correo.is_empty() && c["correo"].as_str().is_some_and(|x| x.eq_ignore_ascii_case(correo)))
            .and_then(id_de);
        let activa = self.cuentas.activa_de("google").and_then(|c| id_de(&c));
        config::registrar(&format!(
            "cuenta activa en la página (pestaña {origen}): indice={indice:?} tira={:?} por_indice={} por_correo={} coinciden={} forma=[{}]",
            self.indice_google(), por_indice.is_some(), por_correo.is_some(), por_indice == por_correo,
            v["forma"].as_str().unwrap_or("").chars().take(400).collect::<String>()
        ));
        let id = por_indice.or(por_correo);
        let ya_activa = id.is_some() && id == activa;
        // ¿La abriste desde Solus (barra o menú)? Entonces manda la tira: si YouTube entró con otra
        // cuenta, se cambia a la de la tira. Se intenta una sola vez; si no lo logra, gana la página.
        let forzar = self.pestanas.iter_mut().find(|p| p.id == origen).map(|p| std::mem::take(&mut p.forzar_cuenta)).unwrap_or(false);
        if forzar && !ya_activa {
            if let Some(activa) = self.cuentas.activa_de("google").and_then(|c| c["correo"].as_str().map(|x| x.to_lowercase())) {
                config::registrar("youtube abierto desde Solus con otra cuenta: se cambia a la de la tira");
                self.js_pestana(origen, &SCRIPT_CAMBIO_YOUTUBE.replace("\"__CORREO__\"", &json!(activa).to_string()));
                return;
            }
        }
        let Some(id) = id else {
            // Una cuenta que la tira aún no tiene: se vuelve a leer la lista oficial de Google
            self.ultima_lectura_cuentas = None;
            self.leer_cuentas_google();
            return;
        };
        if !ya_activa {
            self.cuentas.activar(&id);
            self.enviar_cuentas();
            self.enviar_estado();
            self.actualizar_catalogo_google();
        }
    }

    /// Una vista del motor que pertenezca a ese espacio, para leer o borrar sus cookies.
    /// Si la cuenta no tiene ninguna abierta, se crea una escondida (y se queda de guardián).
    #[cfg(windows)]
    fn vista_de_espacio(&mut self, cuenta: &str) -> Option<webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2> {
        use wry::WebViewExtWindows;
        if cuenta.is_empty() {
            return Some(self.interfaz.webview()); // La interfaz comparte el espacio general
        }
        let abierta = self.pestanas.iter().find(|p| p.cuenta.as_deref() == Some(cuenta)).and_then(|p| p.vista.as_ref());
        if let Some(v) = abierta.or(self.guardianes.get(cuenta)) {
            return Some(v.webview());
        }
        let v = self.crear_vista(ID_COOKIES, "about:blank", Some(cuenta))?;
        let w = v.webview();
        self.guardianes.insert(cuenta.to_string(), v);
        Some(w)
    }

    /// Pide las cookies de todos los espacios: el general y el de cada cuenta.
    fn leer_todas_las_cookies(&mut self) {
        self.cookies.clear();
        #[cfg(windows)]
        {
            if self.privada {
                return;
            }
            let espacios = self.espacios();
            self.cookies_pendientes = espacios.len();
            for espacio in espacios {
                let Some(vista) = self.vista_de_espacio(&espacio) else {
                    self.cookies_pendientes -= 1;
                    continue;
                };
                let proxy = self.proxy.clone();
                let clave = espacio.clone();
                motor::leer_cookies(
                    &vista,
                    Box::new(move |galletas| {
                        let lista = galletas
                            .into_iter()
                            .map(|g| json!({ "nombre": g.nombre, "dominio": g.dominio, "ruta": g.ruta,
                                             "expira": g.expira, "segura": g.segura, "solo_http": g.solo_http }))
                            .collect();
                        let _ = proxy.send_event(Ev::Cookies(clave, lista));
                    }),
                );
            }
        }
    }

    fn datos_cookies(&self) -> Value {
        json!({ "espacios": self.cookies, "cargando": self.cookies_pendientes > 0,
                "cuentas": self.cuentas.datos()["lista"], "privada": self.privada,
                "conservar": self.config["privacidad"]["conservar_cookies"].as_bool().unwrap_or(false),
                "disponible": cfg!(windows) })
    }

    /// Llegó algo de una descarga (nueva, progreso o cambio de estado).
    fn al_descarga(&mut self, d: Value) {
        let Some(id) = d["id"].as_u64() else { return };
        let ahora = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|t| t.as_millis() as u64).unwrap_or(0);
        if d["tipo"] == "nueva" {
            let ruta = d["ruta"].as_str().unwrap_or("");
            let nombre = std::path::Path::new(ruta).file_name().map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| "descarga".into());
            config::registrar(&format!("descarga nueva ({})", d["estado"]));
            let mut nueva = d.clone();
            nueva["nombre"] = json!(nombre);
            nueva["inicio"] = json!(ahora);
            nueva["marca"] = json!(ahora);
            nueva["velocidad"] = json!(0);
            nueva["vista"] = json!(false);
            self.descargas.insert(0, nueva);
            self.descargas.truncate(100);
        } else if let Some(x) = self.descargas.iter_mut().find(|x| x["id"] == id) {
            // Velocidad (suavizada) a partir de lo recibido desde la última vez
            let (antes, marca) = (x["recibido"].as_i64().unwrap_or(0), x["marca"].as_u64().unwrap_or(ahora));
            let recibido = d["recibido"].as_i64().unwrap_or(antes);
            if ahora > marca + 200 {
                let instantanea = (recibido - antes).max(0) as f64 * 1000.0 / (ahora - marca) as f64;
                let previa = x["velocidad"].as_f64().unwrap_or(0.0);
                x["velocidad"] = json!(if previa > 0.0 { previa * 0.7 + instantanea * 0.3 } else { instantanea });
                x["marca"] = json!(ahora);
                x["recibido"] = json!(recibido);
            }
            for clave in ["total", "estado", "motivo", "reanudable"] {
                x[clave] = d[clave].clone();
            }
            if d["tipo"] == "estado" {
                x["recibido"] = json!(recibido);
                if let Some(r) = d["ruta"].as_str().filter(|r| !r.is_empty()) {
                    x["ruta"] = json!(r);
                    if let Some(n) = std::path::Path::new(r).file_name() {
                        x["nombre"] = json!(n.to_string_lossy());
                    }
                }
                if d["estado"] != "en_curso" {
                    x["velocidad"] = json!(0);
                    config::registrar(&format!("descarga {}", d["estado"]));
                }
            }
            // Si el panel está abierto, lo que termina mientras lo miras ya está "visto"
            let panel_abierto = self.emergente.as_ref().is_some_and(|e| e.nombre == "descargas" && e.visible);
            if panel_abierto {
                x["vista"] = json!(true);
            }
        }
        self.enviar_descargas();
        self.refrescar_descargas();
    }

    /// La carpeta elegida para las descargas, si existe (None = la carpeta Descargas de Windows).
    fn carpeta_descargas(&self) -> Option<String> {
        self.config["descargas"]["carpeta"].as_str()
            .filter(|c| !c.is_empty() && std::path::Path::new(c).is_dir())
            .map(String::from)
    }

    /// Le dice al motor dónde guardar y si preguntar.
    fn aplicar_destino_descargas(&self) {
        let _preguntar = self.config["descargas"]["preguntar"].as_bool().unwrap_or(false);
        #[cfg(windows)]
        motor::destino_descargas(&self.carpeta_descargas().unwrap_or_default(), _preguntar);
    }

    fn datos_descargas(&self) -> Value {
        // La carpeta que se ve en el panel (si no elegiste ninguna, la de Windows)
        let carpeta = self.carpeta_descargas().unwrap_or_else(|| {
            std::env::var_os("USERPROFILE").map(|u| std::path::PathBuf::from(u).join("Downloads").to_string_lossy().to_string())
                .unwrap_or_else(|| "Descargas".into())
        });
        json!({ "lista": self.descargas, "carpeta": carpeta,
                "preguntar": self.config["descargas"]["preguntar"].as_bool().unwrap_or(false) })
    }

    /// Vuelve a dibujar el panel de descargas entero (también si el selector de carpetas lo escondió).
    fn mostrar_descargas_otra_vez(&mut self) {
        let datos = self.datos_descargas();
        if let Some(e) = self.emergente.as_ref().filter(|e| e.nombre == "descargas") {
            self.cierre_emergente = None;
            let carga = json!({ "tipo": "descargas", "datos": datos });
            let _ = e.vista.evaluate_script(&format!("menu.mostrar({carga})"));
        }
    }

    /// El botón de descargas: cuántas van, su progreso y si terminó algo que no has visto.
    fn enviar_descargas(&self) {
        let activas: Vec<&Value> = self.descargas.iter().filter(|d| d["estado"] == "en_curso").collect();
        let (recibido, total) = activas.iter().fold((0i64, 0i64), |(r, t), d| {
            (r + d["recibido"].as_i64().unwrap_or(0), t + d["total"].as_i64().unwrap_or(0))
        });
        let nuevas = self.descargas.iter().filter(|d| d["vista"] == false && d["estado"] != "en_curso").count();
        let datos = json!({ "hay": !self.descargas.is_empty(), "activas": activas.len(), "nuevas": nuevas,
                            "progreso": if total > 0 { recibido as f64 / total as f64 } else { -1.0 } });
        self.js(&format!("navegador.descargas({datos})"));
    }

    /// Actualiza el panel de descargas si está abierto (sin redibujarlo entero).
    fn refrescar_descargas(&self) {
        if let Some(e) = self.emergente.as_ref().filter(|e| e.nombre == "descargas" && e.visible) {
            let datos = json!({ "lista": self.descargas });
            let _ = e.vista.evaluate_script(&format!("menu.descargas({datos})"));
        }
    }

    /// Lo que necesita el panel de marcadores. `editar` = carpeta recién creada (para escribirle el nombre).
    fn datos_marcadores(&self, editar: Option<u64>) -> Value {
        json!({ "raiz": self.marcadores.raiz, "abiertas": self.carpetas_abiertas.iter().collect::<Vec<_>>(),
                "hay_opera": marcadores::hay_opera(), "editar": editar })
    }

    /// Busca en segundo plano los iconos que falten de esas webs (de una en una).
    /// Si llega alguno, se redibuja el panel de marcadores.
    fn buscar_iconos(&self, webs: Vec<String>) {
        if self.privada || webs.is_empty() {
            return;
        }
        let proxy = self.proxy.clone();
        std::thread::spawn(move || {
            let mut nuevos = 0;
            for web in webs {
                if iconos::conseguir(&web) {
                    nuevos += 1;
                    if nuevos % 10 == 0 {
                        let _ = proxy.send_event(Ev::Iconos); // Se van viendo por tandas
                    }
                }
            }
            if nuevos % 10 != 0 {
                let _ = proxy.send_event(Ev::Iconos);
            }
        });
    }

    /// Vuelve a dibujar el panel de marcadores, si es el que está puesto.
    fn refrescar_marcadores(&mut self, editar: Option<u64>) {
        let datos = self.datos_marcadores(editar);
        if let Some(e) = self.emergente.as_mut().filter(|e| e.nombre == "marcadores" && e.visible) {
            let carga = json!({ "tipo": "marcadores", "datos": datos });
            let _ = e.vista.evaluate_script(&format!("menu.mostrar({carga})"));
        }
    }

    /// Lo que necesita el panel de servicios: la cuenta activa y sus apps.
    fn datos_servicios(&self) -> Value {
        json!({ "cuenta": self.cuentas.activa(), "privada": self.privada, "separadas": self.separadas(),
                "proveedor": self.cuentas.datos()["proveedor"],
                "iconos": self.config["iconos_servicios"],
                "catalogo_google": self.config["catalogo_google"]["apps"] })
    }

    /// Lo que necesita la lista de cuentas: las del tipo elegido y cuál está activa.
    fn datos_lista_cuentas(&self) -> Value {
        let activa = self.cuentas.activa();
        let proveedor = self.cuentas.datos()["proveedor"].as_str().unwrap_or("google").to_string();
        let lista: Vec<Value> = self.cuentas.datos()["lista"]
            .as_array()
            .map(|l| l.iter().filter(|c| c["proveedor"] == proveedor.as_str()).cloned().collect())
            .unwrap_or_default();
        json!({ "lista": lista, "activa": activa.map(|c| c["id"].clone()), "proveedor": proveedor,
                "separadas": self.separadas(), "privada": self.privada })
    }

    /// Refresca el panel de Cookies si está abierto.
    fn refrescar_cookies(&mut self) {
        let datos = json!({ "tipo": "cookies", "datos": self.datos_cookies(), "tema": self.config["tema"] }).to_string();
        if let Some(e) = self.emergente.as_mut() {
            if e.nombre == "cookies" && (e.visible || !e.lista) {
                if e.lista {
                    let _ = e.vista.evaluate_script(&format!("menu.mostrar({datos})"));
                } else {
                    e.pendiente = Some(datos);
                }
            }
        }
    }

    /// Valores de los ajustes de aspecto (de 0 a 1) y qué tipo de fondo hay, para las vistas previas.
    fn datos_personalizacion(&self) -> Value {
        let t = &self.config["tema"];
        let activo = self.config["fondo"]["activo"].as_bool().unwrap_or(true);
        let elegido = self.config["fondo"]["ruta"].as_str().unwrap_or("");
        let es_video = |r: &str| [".mp4", ".webm", ".m4v", ".ogv"].iter().any(|e| r.to_lowercase().ends_with(e));
        let biblioteca: Vec<Value> = lista_fondos(&mut self.config.clone())
            .iter().map(|r| r.as_str())
            .map(|r| json!({
                "nombre": std::path::Path::new(r).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(),
                "video": es_video(r), "elegido": r == elegido, "existe": std::path::Path::new(r).exists(),
                "mini": protocolo::ruta_miniatura(std::path::Path::new(r)).exists(),
            }))
            .collect();
        let ruta = if activo { elegido.to_lowercase() } else { String::new() };
        let tipo = if ruta.is_empty() {
            ""
        } else if [".mp4", ".webm", ".m4v", ".ogv"].iter().any(|e| ruta.ends_with(e)) {
            "video"
        } else {
            "imagen"
        };
        json!({
            "opacidad": t["velo_superior"].as_f64().unwrap_or(0.35),
            "difuminar": t["desenfoque_superior"].as_f64().unwrap_or(0.0) / 30.0,
            "elementos": t["fondo_elementos"].as_f64().unwrap_or(0.0),
            "vineta": self.config["fondo"]["vineta"].as_f64().unwrap_or(0.0),
            "tema_paginas": self.config["paginas"]["tema"].as_str().unwrap_or("auto"),
            "pag_solidez": self.config["paginas"]["solidez"].as_f64().unwrap_or(1.0),
            "pag_transparencia": self.config["paginas"]["transparencia"].as_bool().unwrap_or(true),
            "pag_opacidad": self.config["paginas"]["velo"].as_f64().unwrap_or(0.0),
            "pag_difuminar": self.config["paginas"]["desenfoque"].as_f64().unwrap_or(0.0) / 30.0,
            "pag_vineta": self.config["paginas"]["vineta"].as_f64().unwrap_or(0.0),
            "fondo": tipo,
            "fondos": { "activo": activo, "lista": biblioteca },
            "tema_actual": tema_actual(&self.config),
            "iconos_propios": if self.config["iconos_propios"].is_object() { self.config["iconos_propios"].clone() } else { json!({}) },
            "iconos_propios_activo": self.config["iconos_propios_activo"].as_bool().unwrap_or(false),
            "marcos": if self.config["marcos"].is_array() { self.config["marcos"].clone() } else { json!([]) },
            "foto": self.cuentas.activa().map(|c| c["foto"].clone()).unwrap_or(Value::Null),
            "temas": if self.config["temas"].is_array() { self.config["temas"].clone() } else { json!([]) },
        })
    }

    /// ¿Las páginas dejan ver tu fondo? (solidez por debajo del máximo)
    fn transparentes(&self) -> bool {
        self.config["paginas"]["transparencia"].as_bool().unwrap_or(true)
            && self.config["paginas"]["solidez"].as_f64().unwrap_or(1.0) < 1.0
    }

    /// La solidez cruzó el máximo: se enciende o apaga la transparencia en las pestañas abiertas.
    fn aplicar_transparencia(&mut self) {
        let t = self.transparentes();
        if t == self.transparentes_ya {
            return;
        }
        self.transparentes_ya = t;
        let codigo = format!("window.__solusTransparente && window.__solusTransparente({t})");
        for p in &self.pestanas {
            for v in [p.vista.as_ref(), p.reemplazo.as_ref()].into_iter().flatten() {
                let _ = v.set_background_color(if t { (0, 0, 0, 0) } else { FONDO_VENTANA });
                let _ = v.evaluate_script(&codigo);
            }
        }
    }

    /// Mueves un deslizador de Personalización: se aplica al instante.
    /// Solo se guarda en el archivo al soltarlo (`final`), para no escribir a cada momento.
    fn ajuste(&mut self, clave: &str, valor: f64, final_: bool) {
        let v = valor.clamp(0.0, 1.0);
        match clave {
            "opacidad" => self.config["tema"]["velo_superior"] = json!(v),
            "difuminar" => self.config["tema"]["desenfoque_superior"] = json!((v * 30.0).round()),
            "elementos" => self.config["tema"]["fondo_elementos"] = json!(v),
            "vineta" => self.config["fondo"]["vineta"] = json!(v),
            "pag_solidez" => self.config["paginas"]["solidez"] = json!(v),
            "pag_opacidad" => self.config["paginas"]["velo"] = json!(v),
            "pag_difuminar" => self.config["paginas"]["desenfoque"] = json!((v * 30.0).round()),
            "pag_vineta" => self.config["paginas"]["vineta"] = json!(v),
            _ => return,
        }
        self.aplicar_transparencia();
        if final_ {
            config::guardar(&self.config);
        }
        self.enviar_config();
    }

    /// Una web de Google/Microsoft nos dijo cuál es su icono: lo recordamos
    /// para mostrarlo en el panel de servicios.
    fn al_icono(&mut self, origen: u32, datos: &str) {
        let Ok(v) = serde_json::from_str::<Value>(datos) else { return };
        let (Some(host), Some(url)) = (v["host"].as_str(), v["url"].as_str()) else { return };
        let Some(p) = self.pestanas.iter().find(|p| p.id == origen) else { return };
        // Solo si de verdad viene de esa web, y el icono es una dirección segura
        if bloqueo::host_de(&p.url) != host || !url.starts_with("https://") || url.len() > 500 {
            return;
        }
        // En google.com y docs.google.com cada servicio vive en su propia ruta
        // (google.com/maps, docs.google.com/spreadsheets...), así que se guardan aparte
        let clave = match host {
            "www.google.com" | "docs.google.com" => format!("{host}/{}", v["ruta"].as_str().unwrap_or("")),
            _ => host.to_string(),
        };
        if self.config["iconos_servicios"][&clave].as_str() != Some(url) {
            self.config["iconos_servicios"][&clave] = json!(url);
            config::guardar(&self.config);
        }
    }

    /// Abre escondido el menú de apps oficial de Google (con tu cuenta) para leer
    /// la lista real de servicios y sus logos actuales. Se repite cada semana.
    fn actualizar_catalogo_google(&mut self) {
        if self.privada || self.lector_catalogo.is_some() || self.catalogo_intentado {
            return;
        }
        let Some(cuenta) = self.cuentas.activa_de("google").and_then(|c| c["id"].as_str().map(String::from)) else { return };
        if self.cuentas.es_pendiente(&cuenta) {
            return;
        }
        let espacio = self.separadas().then(|| cuenta.clone()); // Espacio único: la vista escondida va en el general
        let ahora = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let fecha = self.config["catalogo_google"]["fecha"].as_u64().unwrap_or(0);
        let intento = self.config["catalogo_google"]["intento"].as_u64().unwrap_or(0);
        if !toca_catalogo(fecha, intento, ahora) {
            return;
        }
        self.catalogo_intentado = true;
        if let Some(v) = self.crear_vista(ID_CATALOGO, "https://ogs.google.com/u/0/widget/app?hl=es", espacio.as_deref()) {
            config::registrar("leyendo el catálogo de apps de Google");
            // Se anota el intento: si Google no contesta bien, no se vuelve a probar hasta dentro de una semana
            // (antes se repetía en cada sesión, con una vista escondida viva unos 20 segundos)
            if !self.config["catalogo_google"].is_object() {
                self.config["catalogo_google"] = json!({});
            }
            self.config["catalogo_google"]["intento"] = json!(ahora);
            config::guardar(&self.config);
            self.lector_catalogo = Some((espacio, v));
            self.lectores_desde = Some(Instant::now());
        }
    }

    fn al_catalogo(&mut self, datos: &str) {
        if let Some((cuenta, vista)) = self.lector_catalogo.take() {
            self.soltar_vista(vista, cuenta);
        }
        let Ok(Value::Array(lista)) = serde_json::from_str::<Value>(datos) else { return };
        let apps: Vec<Value> = lista
            .into_iter()
            .filter(|a| {
                let url = a["url"].as_str().unwrap_or("");
                let icono = a["icono"].as_str().unwrap_or("");
                let hoja = a["sprite"].as_str().unwrap_or("");
                url.starts_with("https://")
                    && (icono.starts_with("https://") || hoja.starts_with("https://"))
                    && icono.len() < 600
                    && hoja.len() < 600
                    && cuentas::proveedor_de(&bloqueo::host_de(url)) == Some("google")
            })
            .take(80)
            .collect();
        config::registrar(&format!("catálogo de Google: {} apps", apps.len()));
        let ahora = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        // Una lista mucho más corta que la guardada suele ser un menú a medio cargar: no pisa la buena
        // (salvo que la guardada tenga más de una semana; entonces Google pudo cambiar de verdad)
        let guardadas = self.config["catalogo_google"]["apps"].as_array().map_or(0, |a| a.len());
        let fecha = self.config["catalogo_google"]["fecha"].as_u64().unwrap_or(0);
        let a_medias = apps.len() * 10 < guardadas * 8 && ahora.saturating_sub(fecha) < 7 * 86400;
        if a_medias {
            config::registrar(&format!("catálogo de Google: se ignora (parece incompleto; hay {guardadas} guardadas)"));
        }
        if apps.len() >= 5 && !a_medias {
            self.config["catalogo_google"] = json!({ "fecha": ahora, "apps": apps });
            config::guardar(&self.config);
        }
    }

    /// Ejecuta código en la vista de una pestaña (y en la que la reemplaza, si se está mudando).
    fn js_pestana(&self, id: u32, codigo: &str) {
        if let Some(p) = self.pestanas.iter().find(|p| p.id == id) {
            for v in [p.vista.as_ref(), p.reemplazo.as_ref()].into_iter().flatten() {
                let _ = v.evaluate_script(codigo);
            }
        }
    }

    /// Una página empezó: le mandamos qué esconder (anuncios ya incrustados).
    fn al_cosmetico(&mut self, origen: u32, url: &str) {
        let Some((css, script, generico)) = self.bloqueo.cosmetico(url) else { return };
        // Los scriptlets van al empezar a cargar (scriptlets_al_navegar); aquí solo si aquello no llegó
        if !script.is_empty() && !self.bloqueo.tiene_temprano(origen, url) {
            self.js_pestana(origen, &format!("(function () {{ const scriptletGlobals = {{}}; try {{ {script} }} catch (e) {{}} }})();"));
        }
        self.js_pestana(origen, &format!("window.__solusCosmetico && window.__solusCosmetico({}, {generico})", json!(css)));
    }

    /// Aparecieron clases e ids nuevos en la página: reglas genéricas para ellos.
    fn al_clases(&mut self, origen: u32, datos: &str) {
        let Ok(v) = serde_json::from_str::<Value>(datos) else { return };
        let lista = |k: &str| -> Vec<String> {
            v[k].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).take(2000).collect()).unwrap_or_default()
        };
        let css = self.bloqueo.genericos(v["u"].as_str().unwrap_or(""), &lista("c"), &lista("i"));
        if !css.is_empty() {
            self.js_pestana(origen, &format!("window.__solusEstilo && window.__solusEstilo({})", json!(css)));
        }
    }

    /// Inicia sesión: crea el contenedor y abre la página OFICIAL de inicio de sesión.
    /// La dirección viene de la interfaz (así se puede cambiar sin compilar), pero
    /// solo se acepta si es de Google o Microsoft.
    fn iniciar_sesion(&mut self, proveedor: &str, url: Option<&str>) {
        self.login_reciente = Some(Instant::now());
        let por_defecto = match proveedor {
            "google" => "https://accounts.google.com/ServiceLogin?continue=https%3A%2F%2Fmyaccount.google.com%2F",
            "microsoft" => "https://login.live.com/",
            _ => return,
        };
        let oficiales: &[&str] = match proveedor {
            "google" => &["google.com"],
            _ => &["live.com", "microsoft.com", "microsoftonline.com"],
        };
        let url = url
            .filter(|u| u.starts_with("https://"))
            .filter(|u| oficiales.contains(&bloqueo::dominio_base(&bloqueo::host_de(u)).as_str()))
            .unwrap_or(por_defecto)
            .to_string();
        if !self.separadas() && !self.privada && proveedor != "microsoft" {
            // Espacio único: no hay contenedor que crear. Si ya tienes una cuenta de Google,
            // se abre la página de "añadir otra cuenta". La cuenta aparece sola en la tira al entrar.
            let ya_hay = self.cuentas.activa_de("google").is_some();
            let url = if proveedor == "google" && ya_hay {
                "https://accounts.google.com/AddSession?continue=https%3A%2F%2Fmyaccount.google.com%2F".to_string()
            } else {
                url
            };
            config::registrar(&format!("iniciar sesión {proveedor} (espacio único)"));
            self.cuentas.seleccionar_proveedor(proveedor);
            self.enviar_cuentas();
            self.nueva_pestana(Some(url));
            return;
        }
        let id = self.cuentas.agregar(proveedor);
        config::registrar(&format!("iniciar sesión {proveedor} cuenta={id}"));
        self.enviar_cuentas();
        self.nueva_pestana_en(Some(url), Some(id));
    }

    /// Atajos de teclado pulsados dentro de una página web.
    fn al_atajo(&mut self, accion: &str) -> bool {
        // Freno de seguridad: una página no puede abrir cientos de pestañas o ventanas
        if self.ultimo_atajo_pagina.elapsed() < Duration::from_millis(300) {
            return false;
        }
        self.ultimo_atajo_pagina = Instant::now();
        if let Some(n) = accion.strip_prefix("rapido:").and_then(|n| n.parse::<usize>().ok()) {
            self.abrir_rapido(n.saturating_sub(1));
            return false;
        }
        match accion {
            "nueva_pestana" => self.nueva_pestana(None),
            "cerrar_pestana" => self.cerrar(self.activa),
            "enfocar_barra" => self.enfocar_barra(),
            "siguiente" => self.mover_activa(1),
            "anterior" => self.mover_activa(-1),
            "nueva_ventana" | "ventana_privada" => {
                // Como mucho 2 ventanas cada 10 segundos desde una página
                self.ventanas_pedidas.retain(|t| t.elapsed() < Duration::from_secs(10));
                if self.ventanas_pedidas.len() < 2 {
                    self.ventanas_pedidas.push(Instant::now());
                    abrir_nueva_ventana(accion == "ventana_privada");
                } else {
                    config::registrar("una página pidió demasiadas ventanas: ignorado");
                }
            }
            "historial" => {
                let _ = self.interfaz.focus();
                self.js("navegador.abrirLupa()");
            }
            _ => {}
        }
        false
    }
}

fn main() {
    let privada = std::env::args().any(|a| a == "--privada");
    // Un enlace de otro programa: si ya hay un Solus abierto, se abre ahí (en una pestaña nueva)
    let url_inicial = if privada { None } else { predeterminado::url_de_argumentos() };
    if let Some(url) = &url_inicial {
        if predeterminado::enviar_a_abierta(url) {
            return;
        }
    }
    config::esperar_cierre();
    let config = config::cargar();
    let automaticas = config["actualizaciones"]["automaticas"].as_bool().unwrap_or(true);
    // Normalmente se instala al cerrar. Si quedó pendiente (apagón...), ahora, y Solus vuelve a abrirse
    #[cfg(windows)]
    if !privada && automaticas && !config::otras_abiertas() {
        let exe = std::env::current_exe();
        if actualizador::instalar_avisando(&carpeta_actualizacion(), config["idioma"].as_str().unwrap_or("en"), false) {
            if let Ok(exe) = exe {
                if std::process::Command::new(exe).args(std::env::args_os().skip(1)).spawn().is_ok() {
                    return;
                }
            }
        }
    }
    let dir_interfaz = protocolo::carpeta_interfaz();
    let fondo = Arc::new(Mutex::new(ruta_fondo(&config)));
    protocolo::poner_biblioteca(lista_fondos(&mut config.clone()).iter().map(PathBuf::from).collect());

    let bucle = EventLoopBuilder::<Ev>::with_user_event().build();
    let proxy = bucle.create_proxy();
    // Enlaces que copias desde Solus: se quedan en el portapapeles ya limpios
    LIMPIAR_COPIADOS.store(config["privacidad"]["limpiar_enlaces"].as_bool().unwrap_or(true), std::sync::atomic::Ordering::Relaxed);
    portapapeles::vigilar(limpiar_copiado);
    if !privada {
        let p = proxy.clone();
        predeterminado::escuchar(move |url| {
            let _ = p.send_event(Ev::Enlace(url));
        });
        // Si moviste Solus de carpeta, Windows se queda con la ubicación vieja: se corrige solo
        if predeterminado::registrado_alguna_vez() && !predeterminado::registrado() {
            predeterminado::registrar();
        }
    }

    // Cómo estaba la ventana la última vez
    let estado_ventana = config::cargar_ventana();
    let rect_guardado = estado_ventana.as_ref().and_then(|e| {
        let (x, y) = (e["x"].as_i64()? as i32, e["y"].as_i64()? as i32);
        let (w, h) = (e["ancho"].as_u64()? as u32, e["alto"].as_u64()? as u32);
        // Solo si esa posición todavía cae dentro de alguna pantalla conectada
        let visible = bucle.available_monitors().any(|m| {
            let (p, t) = (m.position(), m.size());
            x + 50 >= p.x && x + 50 < p.x + t.width as i32 && y + 20 >= p.y && y + 20 < p.y + t.height as i32
        });
        (visible && w >= 400 && h >= 300).then_some((PhysicalPosition::new(x, y), tao::dpi::PhysicalSize::new(w, h)))
    });
    let abrir_maximizada = estado_ventana.as_ref().is_some_and(|e| e["maximizada"].as_bool().unwrap_or(false));

    let constructor_ventana = WindowBuilder::new()
        .with_title(if privada { "Solus (privado)" } else { "Solus" })
        .with_decorations(false) // Dibujamos nuestra propia barra de título
        .with_inner_size(LogicalSize::new(1280.0, 800.0))
        .with_min_inner_size(LogicalSize::new(480.0, 320.0))
        .with_window_icon(icono_ventana());
    let constructor_ventana = match rect_guardado {
        Some((pos, tam)) => constructor_ventana.with_position(pos).with_inner_size(tam),
        None => constructor_ventana,
    };
    #[cfg(windows)]
    let constructor_ventana = {
        use tao::platform::windows::WindowBuilderExtWindows;
        constructor_ventana.with_undecorated_shadow(true)
    };
    let ventana = constructor_ventana.build(&bucle).expect("Solus no pudo crear la ventana");

    config::registrar(&format!("Solus arranca (privada={privada})"));
    #[cfg(windows)]
    {
        if !privada && !config::otras_abiertas() {
            let n = config::borrar_informes_de_fallos();
            if n > 0 {
                config::registrar(&format!("informes de fallos guardados en disco, borrados: {n}"));
            }
            // Contenedores de cuentas que ya no existen: fuera del disco
            let separadas = config::cargar()["privacidad"]["cuentas_separadas"].as_bool().unwrap_or(false);
            // Separadas: cada cuenta tiene su contenedor. Espacio único: solo las de Microsoft
            // (las de Google viven en el espacio general). Antes se borraban TODOS en el espacio único,
            // y con ellos tus sesiones de Microsoft cada vez que abrías Solus.
            let vivos: Vec<String> = Cuentas::cargar().datos()["lista"]
                .as_array()
                .map(|l| l.iter()
                    .filter(|c| separadas || c["proveedor"] == "microsoft")
                    .filter_map(|c| c["id"].as_str().map(cuentas::contenedor)).collect())
                .unwrap_or_default();
            let n = config::borrar_contenedores_huerfanos(&vivos);
            if n > 0 {
                config::registrar(&format!("contenedores de cuentas ya quitadas, borrados del disco: {n}"));
            }
        }
        config::poner_dns_cifrado(config["privacidad"]["dns_cifrado"].as_bool().unwrap_or(true));
        let entorno = motor::crear_entorno(&config::carpeta_datos(), &argumentos_motor(&config));
        if entorno.is_none() {
            config::registrar("AVISO: no se pudo crear el entorno propio del motor; se usa el normal");
        }
        ENTORNO.with(|e| *e.borrow_mut() = entorno);
    }
    let mut contexto = WebContext::new(Some(config::carpeta_datos()));
    let interfaz = {
        let (dir, fondo, p) = (dir_interfaz.clone(), fondo.clone(), proxy.clone());
        let t = ventana.inner_size().to_logical::<f64>(ventana.scale_factor());
        constructor(&mut contexto, &config)
            .with_url(format!("{BASE}/index.html"))
            .with_bounds(Rect {
                position: LogicalPosition::new(0.0, 0.0).into(),
                size: LogicalSize::new(t.width, t.height).into(),
            })
            .with_autoplay(true)
            .with_hotkeys_zoom(false)
            .with_devtools(true)
            .with_asynchronous_custom_protocol(ESQUEMA.into(), move |_, req, resp| {
                protocolo::manejar(&dir, &fondo, req, resp)
            })
            .with_ipc_handler(move |req| {
                let _ = p.send_event(Ev::Interfaz(req.into_body()));
            })
            // La interfaz nunca debe salir de sus propios archivos
            .with_navigation_handler(|url| url.starts_with(BASE))
            .build_as_child(&ventana)
            .expect("No se pudo crear la interfaz")
    };
    #[cfg(windows)]
    {
        use wry::WebViewExtWindows;
        motor::vigilar(interfaz.webview(), aviso_caida(&proxy, 0));
    }

    // Bloqueador: arranca con una lista básica y carga la grande en segundo plano
    let bloqueo = Arc::new(Bloqueo::nuevo(&config));
    {
        let b = bloqueo.clone();
        let p = proxy.clone();
        let carpeta = config::carpeta_datos().with_file_name("listas");
        let molestias = config["privacidad"]["molestias"].as_bool().unwrap_or(true);
        std::thread::spawn(move || {
            b.cargar_lista_grande(carpeta.clone());
            b.cargar_anuncios(carpeta.join("anuncios"), molestias);
            let _ = p.send_event(Ev::ListaLista);
        });
    }
    // Webs peligrosas: se cargan en segundo plano y se renuevan cada 4 horas
    let peligro = Arc::new(peligro::Peligro::default());
    let peligro_activo = Arc::new(std::sync::atomic::AtomicBool::new(
        config["privacidad"]["webs_peligrosas"].as_bool().unwrap_or(true),
    ));
    {
        let (p, activo) = (peligro.clone(), peligro_activo.clone());
        let carpeta = config::carpeta_datos().with_file_name("listas");
        std::thread::spawn(move || loop {
            if activo.load(std::sync::atomic::Ordering::Relaxed) {
                p.cargar(carpeta.clone());
            }
            // Si aún no hay lista (sin internet), se reintenta pronto; si no, a las 4 horas
            let vacia = p.estado().0 == 0;
            std::thread::sleep(if vacia { Duration::from_secs(300) } else { peligro::CADA });
        });
    }
    let historial = Historial::cargar(&config);

    let mut app = App {
        ventana,
        interfaz,
        contexto,
        proxy,
        config,
        fondo,
        dir_interfaz,
        privada,
        pestanas: Vec::new(),
        activa: 0,
        siguiente_id: 1,
        alto_barra: 80.0,
        emergente: None,
        ultimo_atajo_pagina: Instant::now() - Duration::from_secs(1),
        bloqueo,
        peligro: peligro.clone(),
        peligro_activo: peligro_activo.clone(),
        peligro_permitidas: Default::default(),
        avisos_peligro: Default::default(),
        historial,
        cerradas: Vec::new(),
        cierre_emergente: None,
        cuentas: {
            let mut c = Cuentas::cargar();
            c.limpiar_pendientes(); // Cuentas en las que nunca se inició sesión
            c
        },
        rutas: Arc::new(Mutex::new(Default::default())),
        indice_compartido: Arc::new(std::sync::atomic::AtomicU64::new(u64::MAX)),
        guardianes: Default::default(),
        lector_catalogo: None,
        lector_cuentas: None,
        lectores_desde: None,
        ventanas_pedidas: Vec::new(),
        smartscreen_al_arrancar: false,
        dns_al_arrancar: true,
        flotante: None,
        rapidos_cerrar: None, // (se pone justo después, con la configuración ya cargada)
        actualizacion: if privada { None } else { actualizador::recoger(&carpeta_actualizacion()) },
        actualizar_solo: Arc::new(std::sync::atomic::AtomicBool::new(automaticas)),
        ultima_lectura_cuentas: None,
        transparentes_ya: false,
        bienvenida: false,
        foco: true,
        revisar_foco: None,
        buscador_temporal: None,
        marcadores: marcadores::Marcadores::cargar(),
        pinboards: Arc::new(Mutex::new(pinboards::Pinboards::cargar())),
        descargas: Vec::new(),
        revisar_descargas: None,
        login_reciente: None,
        ultima_sesion: std::cell::Cell::new(None),
        ecualizador: Default::default(),
        carpetas_abiertas: Default::default(),
        catalogo_intentado: false,
        pantalla_completa: None,
        max_propio: None,
        cookies: Vec::new(),
        cookies_pendientes: 0,
        https_intentos: Default::default(),
        http_permitidos: Default::default(),
        avisos_http: Default::default(),
        cerrando: None,
        _cierre: None,
        limpiezas: 0,
        _marca: if privada { None } else { config::marcar_abierta() },
        semilla: {
            use std::hash::{BuildHasher, Hasher};
            format!("{:x}", std::collections::hash_map::RandomState::new().build_hasher().finish())
        },
        rect_normal: None,
        ultimo_guardado_ventana: Instant::now(),
    };
    app.actualizar_rutas();
    // Versiones nuevas: se mira al minuto de abrir y luego una vez al día (el hilo duerme el resto)
    if !privada {
        let (p, solo) = (app.proxy.clone(), app.actualizar_solo.clone());
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(60));
            loop {
                let avisar = |a| { let _ = p.send_event(Ev::Actualizacion(a)); };
                if let Some(a) = actualizador::buscar(&carpeta_actualizacion(), solo.load(std::sync::atomic::Ordering::Relaxed), &avisar) {
                    avisar(a);
                }
                std::thread::sleep(actualizador::CADA);
            }
        });
    }
    app.transparentes_ya = app.transparentes();
    app.smartscreen_al_arrancar = app.config["privacidad"]["smartscreen"].as_bool().unwrap_or(false);
    app.dns_al_arrancar = app.config["privacidad"]["dns_cifrado"].as_bool().unwrap_or(true);
    // Primera vez que se abre Solus: bienvenida y elegir cómo quieres usarlo
    app.bienvenida = !app.privada && !app.config["bienvenida"]["vista"].as_bool().unwrap_or(false);
    app.buscar_iconos(app.marcadores.webs()); // Los que falten, en segundo plano
    app.aplicar_destino_descargas();
    // Si la última vez Solus no pudo borrar las cookies al cerrar (apagón, cierre forzado), lo hace ahora
    if !std::env::args().any(|a| a == "--reabierto") && config::limpieza_pendiente() && app.toca_limpiar() {
        config::registrar("Solus se cerró mal la última vez: borrando las cookies ahora");
        app.limpiar_todo();
    }
    if !privada {
        config::anotar_limpieza(true);
    }
    app.rect_normal = rect_guardado;
    if abrir_maximizada {
        app.alternar_maximizar(); // Se abre maximizada, como la dejaste
    }
    // Primera pestaña: las de la última vez (si está encendido) o la de inicio (solo tu fondo)
    let restaurada = app.restaurar_sesion();
    match url_inicial {
        Some(url) => app.nueva_pestana(Some(url)),
        None if !restaurada => app.nueva_pestana(None),
        None => {}
    }

    bucle.run(move |evento, objetivo, flujo| {
        // Si hay pestañas escondidas esperando para dormirse, el bucle se despierta a su hora
        let mut despertar = app.dormir_pestanas();
        // Descargas en marcha: cada 2 segundos se comprueba que no se haya perdido el aviso de "terminada"
        if app.descargas.iter().any(|d| d["estado"] == "en_curso") {
            let ahora = Instant::now();
            match app.revisar_descargas {
                Some(cuando) if cuando > ahora => {}
                Some(_) => {
                    #[cfg(windows)]
                    {
                        for d in motor::revisar_descargas() {
                            app.al_descarga(d);
                        }
                        // Las que el motor ya no lleva: se mira el archivo para saber cómo acabaron
                        let perdidas: Vec<Value> = app.descargas.iter()
                            .filter(|d| d["estado"] == "en_curso" && !motor::descarga_vigilada(d["id"].as_u64().unwrap_or(0)))
                            .map(|d| {
                                let total = d["total"].as_i64().unwrap_or(0);
                                let entera = total > 0 && std::fs::metadata(d["ruta"].as_str().unwrap_or(""))
                                    .is_ok_and(|m| m.len() as i64 == total);
                                json!({ "id": d["id"], "tipo": "estado", "recibido": if entera { total } else { d["recibido"].as_i64().unwrap_or(0) },
                                        "total": total, "estado": if entera { "completa" } else { "fallida" },
                                        "motivo": if entera { "" } else { "No se pudo seguir la descarga" }, "reanudable": false })
                            })
                            .collect();
                        for d in perdidas {
                            app.al_descarga(d);
                        }
                    }
                    app.revisar_descargas = Some(ahora + Duration::from_secs(2));
                }
                None => app.revisar_descargas = Some(ahora + Duration::from_secs(2)),
            }
            let r = app.revisar_descargas.unwrap();
            despertar = Some(despertar.map_or(r, |c| c.min(r)));
        } else {
            app.revisar_descargas = None;
        }
        *flujo = match despertar {
            Some(cuando) => ControlFlow::WaitUntil(cuando),
            None => ControlFlow::Wait,
        };
        let id_principal = app.ventana.id();
        let mut salir = false;
        let mut por_caida = false;
        #[cfg(windows)]
        if let Event::WindowEvent { event: WindowEvent::Focused(_), .. } = &evento {
            app.revisar_foco = Some(Instant::now() + Duration::from_millis(120));
        }
        let id_flotante = app.flotante.as_ref().map(|f| f.ventana.id());
        match evento {
            // La ventanita del video flotante: al cambiarla de tamaño, el video la llena
            Event::WindowEvent { window_id, event, .. } if Some(window_id) == id_flotante => match event {
                WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => app.acomodar_flotante(),
                WindowEvent::CloseRequested => {
                    if let Some(id) = app.flotante.as_ref().map(|f| f.id) {
                        app.devolver_flotante(id);
                    }
                }
                _ => {}
            },
            Event::WindowEvent { window_id, event, .. } if window_id == id_principal => match event {
                WindowEvent::CloseRequested => salir = true,
                WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                    app.acomodar();
                    app.enviar_ventana();
                    app.ocultar_menu();
                    app.anotar_rect_normal();
                    app.guardar_estado_ventana(false);
                }
                WindowEvent::Moved(_) => {
                    app.ocultar_menu();
                    app.anotar_rect_normal();
                    app.guardar_estado_ventana(false);
                }
                // En Windows el foco se comprueba aparte (ver más abajo), porque los paneles de Solus
                // son ventanas propias y al abrirlos la principal "pierde el foco" aunque sigas en Solus
                #[cfg(not(windows))]
                WindowEvent::Focused(foco) => app.js(&format!("navegador.foco({foco})")),
                _ => {}
            },
            #[cfg(not(windows))]
            Event::WindowEvent { event: WindowEvent::Focused(false), window_id, .. } => {
                // El menú emergente se cierra al hacer clic fuera
                // (con un margen al abrirse, para que el mismo clic que lo abrió no lo cierre)
                if app.emergente.as_ref().is_some_and(|e| {
                    e.ventana.id() == window_id && e.mostrado.elapsed() > Duration::from_millis(250)
                }) {
                    app.ocultar_menu();
                }
            }
            Event::UserEvent(ev) => match ev {
                Ev::Interfaz(t) => salir = app.al_mensaje_interfaz(objetivo, &t),
                Ev::Menu(t) => app.al_mensaje_menu(&t),
                Ev::Atajo(origen, a) => {
                    if let Some(que) = a.strip_prefix("flotante:") {
                        app.al_flotante(origen, que);
                    } else if let Some(datos) = a.strip_prefix("pin:") {
                        app.al_pin(origen, datos);
                    } else if let Some(datos) = a.strip_prefix("cuenta_info:") {
                        app.al_info_cuenta(origen, datos);
                    } else if let Some(datos) = a.strip_prefix("cuenta_activa:") {
                        app.al_cuenta_activa(origen, datos);
                    } else if let Some(datos) = a.strip_prefix("cuenta_pista:") {
                        config::registrar(&format!("pista de cuenta (pestaña {origen}): {}", datos.chars().take(300).collect::<String>()));
                    } else if let Some(url) = a.strip_prefix("cosmetico:") {
                        app.al_cosmetico(origen, url);
                    } else if let Some(datos) = a.strip_prefix("clases:") {
                        app.al_clases(origen, datos);
                    } else if let Some(datos) = a.strip_prefix("catalogo_pista:") {
                        if origen == ID_CATALOGO {
                            config::registrar(&format!("pista del catálogo: {}", datos.chars().take(1500).collect::<String>()));
                            if let Some((c, v)) = app.lector_catalogo.take() {
                                app.soltar_vista(v, c);
                            }
                        }
                    } else if let Some(datos) = a.strip_prefix("catalogo:") {
                        // Solo de la vista escondida, o de una pestaña que esté en una web de Google
                        let de_google = app.pestanas.iter().find(|p| p.id == origen)
                            .is_some_and(|p| cuentas::proveedor_de(&bloqueo::host_de(&p.url)) == Some("google"));
                        if origen == ID_CATALOGO || de_google {
                            app.al_catalogo(datos);
                        }
                    } else if let Some(datos) = a.strip_prefix("cuentas_lista:") {
                        if origen == ID_LISTA_CUENTAS {
                            app.al_lista_cuentas(datos);
                        }
                    } else if let Some(color) = a.strip_prefix("color_fondo:") {
                        // Solo se acepta algo con forma de color ("rgb(1, 2, 3)")
                        let valido = color.len() < 40 && color.starts_with("rgb") && color.chars().all(|c| "rgba(),. 0123456789".contains(c));
                        if let Some(p) = app.pestanas.iter_mut().find(|p| p.id == origen).filter(|p| valido && p.color_fondo != color) {
                            p.color_fondo = color.to_string();
                            app.enviar_estado();
                        }
                    } else if let Some(datos) = a.strip_prefix("icono:") {
                        app.al_icono(origen, datos);
                    } else if app.al_aviso_peligro(origen, &a) {
                        // Era un botón del aviso de web peligrosa
                    } else if app.al_aviso_https(origen, &a) {
                        // Era un botón del aviso "sin versión segura"
                    } else if origen == app.activa && app.foco {
                        salir = app.al_atajo(&a);
                    }
                }
                Ev::AbrirEnPestana(origen, url) => {
                    // Una pestaña de fondo (o una vista escondida) no puede abrir pestañas nuevas
                    if origen == app.activa && app.ultimo_atajo_pagina.elapsed() > Duration::from_millis(300) {
                        app.ultimo_atajo_pagina = Instant::now();
                        // Se abre en el mismo contenedor (cuenta) que la pestaña de origen
                        let cuenta = app.pestanas.iter().find(|p| p.id == origen).and_then(|p| p.cuenta.clone());
                        app.nueva_pestana_en(Some(url), cuenta);
                    }
                }
                Ev::AbrirEnFondo(origen, url) => {
                    // Solo desde la pestaña que estás viendo (tú hiciste clic derecho en ella)
                    if origen == app.activa {
                        let cuenta = app.pestanas.iter().find(|p| p.id == origen).and_then(|p| p.cuenta.clone());
                        app.nueva_pestana_con(Some(url), cuenta, false);
                        config::registrar("pestaña abierta en segundo plano");
                    }
                }
                Ev::Titulo(id, t) => {
                    if let Some(p) = app.pestanas.iter_mut().find(|p| p.id == id) {
                        p.titulo = t.clone();
                        if !app.privada {
                            app.historial.poner_titulo(&p.url, &t);
                        }
                    }
                    app.enviar_estado();
                }
                Ev::Carga(id, empezo, mut url) => {
                    // Mientras se ve el aviso "sin versión segura", la barra muestra la web que pedías
                    let mut en_aviso = false;
                    if let Some(pedida) = app.avisos_http.get(&id) {
                        if url.is_empty() || url.starts_with("about:") || url.starts_with("data:") {
                            url = pedida.clone();
                            en_aviso = true;
                        } else if empezo {
                            app.avisos_http.remove(&id);
                        }
                    }
                    let mut visita = None;
                    if let Some(p) = app.pestanas.iter_mut().find(|p| p.id == id) {
                        p.cargando = empezo;
                        if !url.is_empty() {
                            p.url = url.clone();
                        }
                        if !empezo && !en_aviso && !url.starts_with("http://pin.localhost/") {
                            visita = Some((p.url.clone(), p.titulo.clone()));
                        }
                    }
                    if empezo {
                        app.bloqueo.nueva_pagina(id, &url); // el escudo empieza de cero en cada página
                    } else {
                        app.completar_mudanza(id);
                    }
                    if let Some((u, t)) = visita {
                        if !app.privada {
                            app.historial.visitar(&u, &t);
                        }
                    }
                    app.enviar_estado();
                }
                Ev::Bloqueado | Ev::Permiso => app.enviar_estado(),
                Ev::ListaLista => app.actualizar_catalogo_google(),
                Ev::Enlace(url) => {
                    app.nueva_pestana(Some(url));
                    if app.ventana.is_minimized() {
                        app.ventana.set_minimized(false);
                    }
                    app.ventana.set_focus();
                }
                Ev::PantallaCompleta(id, completa) => app.poner_pantalla_completa(id, completa),
                Ev::Cookies(espacio, lista) => {
                    app.cookies.push(json!({ "espacio": espacio, "cookies": lista }));
                    app.cookies_pendientes = app.cookies_pendientes.saturating_sub(1);
                    app.refrescar_cookies();
                }
                Ev::Flotar(id) => app.flotar(objetivo, id),
                Ev::Mudar(id, url) => {
                    let actual = app.pestanas.iter().find(|p| p.id == id).and_then(|p| p.cuenta.clone());
                    let destino = app.contenedor_para(&url, actual.clone());
                    if destino != actual {
                        app.mudar(id, &url, destino);
                    }
                }
                Ev::Navegar(id, url) => {
                    if let Some(v) = app.vista_cargando(id) {
                        let _ = v.load_url(&url);
                    }
                }
                Ev::SinHttps(id, url) => app.avisar_sin_https(id, url),
                Ev::Peligro(id, url) => app.avisar_peligro(id, url),
                Ev::NavTerminada(id, bien) => {
                    let pendiente = app.https_intentos.lock().ok().and_then(|mut i| i.remove(&id));
                    if let (false, Some(url)) = (bien, pendiente) {
                        app.avisar_sin_https(id, url); // La versión segura no cargó
                    }
                    // Terminó de cargar una web de Google: puede que hayas entrado o salido de una cuenta
                    let de_google = app.pestanas.iter().find(|p| p.id == id)
                        .is_some_and(|p| cuentas::proveedor_de(&bloqueo::host_de(&p.url)) == Some("google"));
                    // (Para no abrir la vista escondida a cada rato: solo en las páginas de entrar
                    // o salir de cuentas, o si hace más de 30 minutos de la última lectura)
                    let de_cuentas = app.pestanas.iter().find(|p| p.id == id)
                        .is_some_and(|p| bloqueo::host_de(&p.url) == "accounts.google.com");
                    let hace_rato = app.ultima_lectura_cuentas.is_none_or(|c| c.elapsed() > Duration::from_secs(30 * 60));
                    if bien && de_google && (de_cuentas || hace_rato) {
                        app.leer_cuentas_google();
                    }
                }
                Ev::Limpio => app.limpiezas = app.limpiezas.saturating_sub(1),
                Ev::Iconos => app.refrescar_marcadores(None),
                Ev::Actualizacion(a) => {
                    app.actualizacion = Some(a);
                    app.enviar_actualizacion();
                }
                Ev::Descarga(d) => app.al_descarga(d),
                Ev::Ecualizador(f) => {
                    let lista: Vec<String> = f.iter().map(|v| format!("{:.2}", v)).collect();
                    app.js(&format!("navegador.ecualizador([{}])", lista.join(",")));
                }
                Ev::Caida(id, entero, tipo) => {
                    config::registrar(&format!("CAÍDA vista={id} motor_entero={entero} tipo={tipo}"));
                    if entero {
                        // Se cayó el motor completo: Solus se reabre solo (sin borrar tus cookies)
                        app.historial.guardar();
                        abrir_solus(app.privada, true);
                        por_caida = true;
                        salir = true;
                    } else if id == 0 {
                        let _ = app.interfaz.reload(); // La interfaz vuelve sola
                    } else if let Some(v) = app.pestanas.iter().find(|p| p.id == id).and_then(|p| p.vista.as_ref()) {
                        let _ = v.reload();
                    }
                }
            },
            _ => {}
        }
        // ¿Solus está al frente? Se mira poco después de cualquier cambio de foco (en la ventana
        // principal o en un panel) y, mientras está detrás, cada medio segundo por si Windows no avisa
        // al volver. Así el fondo de video no se queda pausado al usar Personalización y otros paneles.
        #[cfg(windows)]
        {
            if app.revisar_foco.is_some_and(|t| Instant::now() >= t) {
                let al_frente = motor::solus_al_frente();
                if al_frente != app.foco {
                    app.foco = al_frente;
                    app.js(&format!("navegador.foco({al_frente})"));
                }
                app.revisar_foco = (!al_frente).then(|| Instant::now() + Duration::from_millis(500));
            }
            if let Some(t) = app.revisar_foco {
                *flujo = match *flujo {
                    ControlFlow::WaitUntil(antes) if antes < t => ControlFlow::WaitUntil(antes),
                    ControlFlow::Wait | ControlFlow::WaitUntil(_) => ControlFlow::WaitUntil(t),
                    otro => otro,
                };
            }
        }
        // Acceso rápido: el ratón salió y no volvió a entrar → se cierra
        if let Some(t) = app.rapidos_cerrar {
            if Instant::now() >= t {
                app.rapidos_cerrar = None;
                if app.emergente.as_ref().is_some_and(|e| e.visible && e.nombre == "rapidos") {
                    app.ocultar_menu();
                }
            } else {
                *flujo = match *flujo {
                    ControlFlow::WaitUntil(antes) if antes < t => ControlFlow::WaitUntil(antes),
                    ControlFlow::Wait | ControlFlow::WaitUntil(_) => ControlFlow::WaitUntil(t),
                    otro => otro,
                };
            }
        }
        // Panel cerrado hace más de un minuto: se destruye del todo para que no gaste nada.
        // (La próxima vez que abras un panel se vuelve a crear; tarda una fracción de segundo más)
        if app.emergente.as_ref().is_some_and(|e| !e.visible) {
            match app.cierre_emergente.as_ref().map(|(_, c)| *c) {
                Some(c) if c.elapsed() >= Duration::from_secs(60) => {
                    if let Some(e) = app.emergente.take() {
                        let Emergente { ventana, vista, .. } = e;
                        drop(vista);
                        drop(ventana);
                        config::registrar("panel cerrado: liberado");
                    }
                }
                Some(c) => {
                    let t = c + Duration::from_secs(60);
                    *flujo = match *flujo {
                        ControlFlow::WaitUntil(antes) if antes < t => ControlFlow::WaitUntil(antes),
                        ControlFlow::Wait | ControlFlow::WaitUntil(_) => ControlFlow::WaitUntil(t),
                        otro => otro,
                    };
                }
                None => {}
            }
        }
        // Mientras hay un panel abierto, revisamos cada 100 ms si sigue al frente.
        // Si hiciste clic fuera, volviste a pulsar su botón o cambiaste de aplicación, se cierra.
        if app.emergente.as_ref().is_some_and(|e| e.visible) {
            #[cfg(windows)]
            {
                let reciente = app.emergente.as_ref().is_some_and(|e| e.mostrado.elapsed() < Duration::from_millis(300));
                if !reciente && !app.emergente_activo() {
                    app.ocultar_menu();
                }
            }
            *flujo = ControlFlow::WaitUntil(Instant::now() + Duration::from_millis(100));
        }
        if salir && app.cerrando.is_none() && app._cierre.is_none() {
            app._cierre = config::marcar_cierre();
            app.anotar_rect_normal();
            app.guardar_estado_ventana(true); // Para abrir igual la próxima vez
            app.historial.guardar(); // Que no se pierda nada al cerrar
            app.guardar_sesion(true); // Las pestañas de ahora, para la próxima vez (si está encendido)
            if !por_caida && app.toca_limpiar() {
                // Antes de irse, Solus borra las cookies del espacio general.
                // La ventana se esconde ya, y esperamos un momento a que el motor termine.
                app.ocultar_menu();
                app.ventana.set_visible(false);
                app.limpiezas = 0;
                app.limpiar_todo();
                app.cerrando = Some(Instant::now());
            } else {
                // No toca borrar. Si es porque elegiste conservarlas, ya no queda limpieza pendiente
                if !por_caida && !app.privada && !config::otras_abiertas() {
                    config::anotar_limpieza(false);
                }
                if !por_caida {
                    app.instalar_al_salir();
                }
                terminar(&app.ventana);
            }
        }
        if let Some(desde) = app.cerrando {
            if app.limpiezas == 0 || desde.elapsed() > Duration::from_secs(5) {
                config::registrar(&format!("cookies borradas al cerrar (confirmado={})", app.limpiezas == 0));
                if app.limpiezas == 0 {
                    config::anotar_limpieza(false);
                }
                app.instalar_al_salir();
                terminar(&app.ventana);
            } else {
                *flujo = ControlFlow::WaitUntil(Instant::now() + Duration::from_millis(50));
            }
        }
    });
}

#[cfg(test)]
mod pruebas_catalogo {
    use super::toca_catalogo;
    const DIA: u64 = 86400;

    #[test]
    fn como_mucho_una_vez_por_semana() {
        let ahora = 100 * DIA;
        assert!(toca_catalogo(0, 0, ahora)); // Nunca se leyó
        assert!(toca_catalogo(ahora - 11 * DIA, 0, ahora)); // La lectura buena es vieja y no se ha intentado
        assert!(!toca_catalogo(ahora - 11 * DIA, ahora - DIA, ahora)); // Falló ayer: hasta dentro de una semana, nada
        assert!(toca_catalogo(ahora - 11 * DIA, ahora - 7 * DIA, ahora)); // El intento fallido ya tiene una semana
        assert!(!toca_catalogo(ahora - 2 * DIA, 0, ahora)); // Leída bien hace dos días
        assert!(!toca_catalogo(ahora + 30 * DIA, ahora - DIA, ahora)); // Fecha del futuro: manda el intento de ayer
        assert!(toca_catalogo(ahora + 30 * DIA, 0, ahora)); // Solo una fecha del futuro: se lee
    }
}

#[cfg(test)]
mod pruebas_enlaces {
    use super::limpiar_enlace;

    #[test]
    fn quita_etiquetas_de_redes() {
        let casos = [
            ("https://youtu.be/abc123?si=XyZ", Some("https://youtu.be/abc123")),
            ("https://www.youtube.com/watch?v=abc&feature=shared&si=q", Some("https://www.youtube.com/watch?v=abc")),
            ("https://open.spotify.com/track/1?si=a1&nd=1", Some("https://open.spotify.com/track/1")),
            ("https://www.instagram.com/p/C1/?igsh=MWQ", Some("https://www.instagram.com/p/C1/")),
            ("https://www.facebook.com/share/v/1?mibextid=w8&__cft__[0]=AZ&__tn__=R", Some("https://www.facebook.com/share/v/1")),
            ("https://www.tiktok.com/@a/video/1?is_from_webapp=1&sender_device=pc&lang=es", Some("https://www.tiktok.com/@a/video/1?lang=es")),
            ("https://x.com/a/status/1?s=46&t=AbC", Some("https://x.com/a/status/1")),
            ("https://www.reddit.com/r/a/comments/1/?share_id=Z&rdt=1", Some("https://www.reddit.com/r/a/comments/1/")),
            ("https://www.linkedin.com/posts/a?trk=public&lipi=x", Some("https://www.linkedin.com/posts/a")),
            ("https://www.threads.net/@a/post/1?xmt=AQ", Some("https://www.threads.net/@a/post/1")),
            ("https://tienda.com/p?id=4&epik=dj0&srsltid=Af", Some("https://tienda.com/p?id=4")),
            // En otras webs, "s", "t", "si" o "ref" pueden ser útiles: se dejan
            ("https://buscador.com/?s=gatos&t=1&si=2&ref=x", None),
            ("https://www.youtube.com/watch?v=abc&t=42", None),
        ];
        for (entrada, esperado) in casos {
            assert_eq!(limpiar_enlace(entrada).as_deref(), esperado, "{entrada}");
        }
    }

    #[test]
    fn limpia_lo_copiado() {
        use super::limpiar_copiado;
        assert_eq!(limpiar_copiado("https://youtu.be/abc?si=Xy").as_deref(), Some("https://youtu.be/abc"));
        assert_eq!(limpiar_copiado("  https://www.tiktok.com/@a/video/1?is_from_webapp=1&sender_device=pc 
").as_deref(),
            Some("https://www.tiktok.com/@a/video/1"));
        assert_eq!(limpiar_copiado("https://l.facebook.com/l.php?u=https%3A%2F%2Fa.com%2F%3Ffbclid%3DZ").as_deref(), Some("https://a.com/"));
        // Ya limpio, texto normal o un texto con un enlace dentro: no se toca
        assert_eq!(limpiar_copiado("https://youtu.be/abc"), None);
        assert_eq!(limpiar_copiado("mira esto https://youtu.be/abc?si=Xy"), None);
        assert_eq!(limpiar_copiado("hola"), None);
    }

    #[test]
    fn salta_enlaces_trampa() {
        use super::saltar_trampa;
        let casos = [
            ("https://l.facebook.com/l.php?u=https%3A%2F%2Fejemplo.com%2Fnota%3Fid%3D5%26fbclid%3DX&h=AT0", Some("https://ejemplo.com/nota?id=5&fbclid=X")),
            ("https://lm.facebook.com/l.php?u=https%3A%2F%2Fejemplo.com%2F", Some("https://ejemplo.com/")),
            ("https://l.instagram.com/?u=https%3A%2F%2Ftienda.es%2Fp&e=AT1", Some("https://tienda.es/p")),
            ("https://l.threads.net/?u=https%3A%2F%2Fblog.org%2Fx", Some("https://blog.org/x")),
            ("https://www.youtube.com/redirect?event=video_description&redir_token=QU&q=https%3A%2F%2Fgithub.com%2Fa&v=abc", Some("https://github.com/a")),
            ("https://www.google.com/url?sa=t&url=https%3A%2F%2Fes.wikipedia.org%2Fwiki%2FSol&ved=2a", Some("https://es.wikipedia.org/wiki/Sol")),
            ("https://out.reddit.com/t3_abc?url=https%3A%2F%2Fnoticias.com%2F1&token=Aq", Some("https://noticias.com/1")),
            ("https://www.linkedin.com/redir/redirect?url=https%3A%2F%2Fempresa.com&urlhash=x", Some("https://empresa.com")),
            ("https://www.linkedin.com/safety/go?url=https%3A%2F%2Fempresa.com%2Fempleo&trk=x", Some("https://empresa.com/empleo")),
            // Nada raro: solo direcciones web
            ("https://l.facebook.com/l.php?u=javascript%3Aalert(1)", None),
            // No son trampas
            ("https://t.co/AbCdEf", None),
            ("https://www.youtube.com/watch?v=abc&q=hola", None),
            ("https://www.google.com/search?q=https%3A%2F%2Fejemplo.com", None),
            ("https://ejemplo.com/l.php?u=https%3A%2F%2Fotra.com", None),
        ];
        for (entrada, esperado) in casos {
            assert_eq!(saltar_trampa(entrada).as_deref(), esperado, "{entrada}");
        }
    }
}
