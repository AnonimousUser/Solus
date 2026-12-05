// =====================================================================
//  BLOQUEADOR DE RASTREADORES Y ANUNCIOS
//  Usa la lista pública "HaGeZi Multi PRO" (la misma idea que uBlock):
//  se descarga en segundo plano y se actualiza cada semana.
//  Recuerda qué bloqueó en cada pestaña, para que tú decidas qué permitir.
// =====================================================================
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

const URL_LISTA: &str = "https://raw.githubusercontent.com/hagezi/dns-blocklists/main/wildcard/pro-onlydomains.txt";
const DIAS_ACTUALIZAR: u64 = 7;

/// Listas de ANUNCIOS (las mismas que usa uBlock Origin). Se descargan solas y se
/// actualizan cada semana; el motor de bloqueo es el de Brave (adblock-rust).
const LISTAS_ANUNCIOS: &[(&str, &str)] = &[
    ("ubo-filtros", "https://raw.githubusercontent.com/uBlockOrigin/uAssets/master/filters/filters.txt"),
    ("ubo-privacidad", "https://raw.githubusercontent.com/uBlockOrigin/uAssets/master/filters/privacy.txt"),
    ("ubo-arreglos", "https://raw.githubusercontent.com/uBlockOrigin/uAssets/master/filters/quick-fixes.txt"),
    ("ubo-desbloqueos", "https://raw.githubusercontent.com/uBlockOrigin/uAssets/master/filters/unbreak.txt"),
    ("easylist", "https://raw.githubusercontent.com/uBlockOrigin/uAssets/master/thirdparties/easylist/easylist.txt"),
    ("easyprivacy", "https://raw.githubusercontent.com/uBlockOrigin/uAssets/master/thirdparties/easylist/easyprivacy.txt"),
];
/// Listas de "molestias" (interruptor "Quitar molestias" del escudo): avisos de cookies, botones y
/// widgets de redes sociales, ventanas de boletines, avisos de notificaciones y chats.
/// Las páginas cargan menos código y son más privadas. Se actualizan cada semana, como las demás.
const LISTAS_MOLESTIAS: &[(&str, &str)] = &[
    ("ubo-molestias-cookies", "https://raw.githubusercontent.com/uBlockOrigin/uAssets/master/filters/annoyances-cookies.txt"),
    ("ubo-molestias-otras", "https://raw.githubusercontent.com/uBlockOrigin/uAssets/master/filters/annoyances-others.txt"),
    ("easylist-molestias", "https://raw.githubusercontent.com/uBlockOrigin/uAssets/master/thirdparties/easylist/easylist-annoyances.txt"),
    ("easylist-redes", "https://raw.githubusercontent.com/uBlockOrigin/uAssets/master/thirdparties/easylist/easylist-social.txt"),
    ("easylist-boletines", "https://raw.githubusercontent.com/uBlockOrigin/uAssets/master/thirdparties/easylist/easylist-newsletters.txt"),
    ("easylist-notificaciones", "https://raw.githubusercontent.com/uBlockOrigin/uAssets/master/thirdparties/easylist/easylist-notifications.txt"),
    ("easylist-chats", "https://raw.githubusercontent.com/uBlockOrigin/uAssets/master/thirdparties/easylist/easylist-chat.txt"),
];
const URL_RECURSOS: &str = "https://raw.githubusercontent.com/brave/adblock-resources/master/dist/resources.json";
/// Scriptlets de uBlock Origin (GPLv3), sacados con herramientas/scriptlets-ubo.mjs.
const SCRIPTLETS_UBO: &str = include_str!("../recursos/scriptlets-ubo.json");

/// Lista mínima de emergencia (si aún no se descargó la grande o no hay internet).
const LISTA_BASICA: &[&str] = &[
    "google-analytics.com", "googleadservices.com", "googlesyndication.com", "doubleclick.net",
    "adservice.google.com", "pagead2.googlesyndication.com", "connect.facebook.net", "pixel.facebook.com",
    "analytics.tiktok.com", "ads.tiktok.com", "hotjar.com", "scorecardresearch.com", "criteo.com",
    "criteo.net", "taboola.com", "outbrain.com", "adnxs.com", "amazon-adsystem.com", "quantserve.com",
    "mixpanel.com", "segment.io", "segment.com", "fullstory.com", "mouseflow.com", "clarity.ms",
    "bat.bing.com", "ads.linkedin.com", "px.ads.linkedin.com", "ads.twitter.com", "analytics.twitter.com",
    "static.ads-twitter.com", "adsrvr.org", "rubiconproject.com", "pubmatic.com", "openx.net",
    "casalemedia.com", "moatads.com", "yieldmo.com", "smartadserver.com", "teads.tv", "zedo.com",
];

/// Cosas que las páginas suelen NECESITAR: si se bloquean, el escudo avisa.
const NECESARIOS: &[(&str, &str)] = &[
    ("recaptcha.net", "Verificación anti-robots de Google (reCAPTCHA)"),
    ("hcaptcha.com", "Verificación anti-robots (hCaptcha)"),
    ("challenges.cloudflare.com", "Verificación anti-robots de Cloudflare"),
    ("arkoselabs.com", "Verificación anti-robots (Arkose)"),
    ("funcaptcha.com", "Verificación anti-robots (FunCaptcha)"),
    ("stripe.com", "Pagos con Stripe"),
    ("paypal.com", "Pagos con PayPal"),
    ("paypalobjects.com", "Pagos con PayPal"),
    ("accounts.google.com", "Inicio de sesión de Google"),
    ("login.microsoftonline.com", "Inicio de sesión de Microsoft"),
    ("login.live.com", "Inicio de sesión de Microsoft"),
    ("appleid.apple.com", "Inicio de sesión de Apple"),
];

/// Nombres amigables para los rastreadores más conocidos.
const ETIQUETAS: &[(&str, &str)] = &[
    ("google-analytics.com", "Analítica de Google"),
    ("googletagmanager.com", "Etiquetas de Google"),
    ("doubleclick.net", "Publicidad de Google"),
    ("googlesyndication.com", "Anuncios de Google"),
    ("googleadservices.com", "Anuncios de Google"),
    ("facebook.net", "Rastreador de Facebook"),
    ("facebook.com", "Facebook"),
    ("hotjar.com", "Hotjar (graba lo que haces en la página)"),
    ("clarity.ms", "Microsoft Clarity (graba lo que haces en la página)"),
    ("scorecardresearch.com", "Comscore (medición de audiencia)"),
    ("criteo.com", "Criteo (anuncios)"),
    ("taboola.com", "Taboola (anuncios)"),
    ("outbrain.com", "Outbrain (anuncios)"),
    ("tiktok.com", "Rastreador de TikTok"),
    ("bing.com", "Rastreador de Microsoft Bing"),
    ("linkedin.com", "Rastreador de LinkedIn"),
    ("amazon-adsystem.com", "Anuncios de Amazon"),
];

pub fn nombre_permiso(clave: &str) -> &'static str {
    match clave {
        "camara" => "Usar tu cámara",
        "microfono" => "Usar tu micrófono",
        "ubicacion" => "Saber tu ubicación",
        "notificaciones" => "Enviarte notificaciones",
        "portapapeles" => "Leer tu portapapeles",
        "fuentes" => "Ver tus fuentes instaladas",
        "sensores" => "Usar sensores del equipo",
        "midi" => "Controlar dispositivos MIDI",
        "descargas" => "Descargar varios archivos seguidos",
        "archivos" => "Leer o modificar archivos de tu PC",
        "ventanas" => "Manejar ventanas en tus pantallas",
        _ => "Otro permiso",
    }
}

/// "www.ejemplo.com" → "ejemplo.com" (aproximado, suficiente para decidir qué es "de la misma web").
pub fn dominio_base(host: &str) -> String {
    let partes: Vec<&str> = host.trim_end_matches('.').split('.').collect();
    let n = partes.len();
    if n <= 2 {
        return host.to_string();
    }
    let segundo = partes[n - 2];
    let compuesto = partes[n - 1].len() == 2 && ["co", "com", "org", "net", "gob", "gov", "edu", "ac", "or", "ne"].contains(&segundo);
    let tomar = if compuesto { 3 } else { 2 };
    partes[n - tomar..].join(".")
}

pub fn host_de(url: &str) -> String {
    let sin_esquema = url.split("://").nth(1).unwrap_or("");
    let fin = sin_esquema.find(['/', '?', '#']).unwrap_or(sin_esquema.len());
    let con_puerto = &sin_esquema[..fin];
    let sin_usuario = con_puerto.rsplit('@').next().unwrap_or("");
    sin_usuario.split(':').next().unwrap_or("").to_lowercase()
}

/// Busca el dominio o cualquiera de sus "padres" en una lista ordenada.
#[cfg_attr(not(windows), allow(dead_code))]
/// Lo que sabemos de cada cosa bloqueada, para explicarla en el escudo
#[derive(Default, Clone)]
pub struct InfoBloqueo {
    pub categoria: &'static str, // "anuncio" o "rastreo"
    pub tipo: String,            // script, image, xmlhttprequest, sub_frame, media...
    pub ejemplo: String,         // Lo que intentó cargar (sin los datos de después del "?")
    pub misma_web: bool,
}

/// ¿Es publicidad o rastreo? Se mira la web y la ruta (las listas no dicen de cuál salió cada regla).
fn clasificar(host: &str, url: &str, de_lista_rastreo: bool) -> &'static str {
    let h = host.to_lowercase();
    let ruta = url.split(['?', '#']).next().unwrap_or("").to_lowercase();
    let ruta = ruta.split_once("://").map(|(_, r)| r).unwrap_or(&ruta);
    let ruta = ruta.split_once('/').map(|(_, r)| r).unwrap_or("");
    let consulta = url.to_lowercase();
    const RASTREO: &[&str] = &["analytics", "metric", "telemetry", "statistic", "stats.", "/stats", "collect", "track", "pixel",
        "beacon", "tagmanager", "googletagmanager", "hotjar", "clarity.ms", "mixpanel", "segment.", "fullstory", "mouseflow",
        "scorecardresearch", "quantserve", "chartbeat", "newrelic", "nr-data", "sentry", "bugsnag", "improving.duckduckgo",
        "/log", "log.", "logs.", "logging", "/ping", "gen_204", "generate_204", "/jserror", "qoe", "ptracking", "heartbeat",
        "events.", "/event", "insights", "measure", "omtrdc", "demdex", "everesttech", "branch.io", "appsflyer", "adjust.com"];
    const ANUNCIO: &[&str] = &["doubleclick", "googlesyndication", "googleadservices", "adservice", "adsystem", "adnxs",
        "taboola", "outbrain", "criteo", "pubmatic", "rubiconproject", "openx", "casalemedia", "smartadserver", "teads",
        "yieldmo", "moatads", "adsrvr", "pagead", "adserver", "prebid", "sponsor", "banner", "/ads", "ads.", "/ad/", "ad.",
        "/adv", "advert", "adform", "zedo", "media.net", "popads", "propellerads", "ctier=l", "&oad=", "/api/stats/ads",
        "get_midroll", "/ad_", "_ad.", "adunit", "amazon-adsystem"];
    let todo = format!("{h}/{ruta}");
    // "stats.g.doubleclick.net" y similares miden, no anuncian
    if h.starts_with("stats.") || h.contains("analytics") {
        return "rastreo";
    }
    if ANUNCIO.iter().any(|p| todo.contains(p) || (p.contains('=') && consulta.contains(p))) {
        return "anuncio";
    }
    if RASTREO.iter().any(|p| todo.contains(p)) {
        return "rastreo";
    }
    if de_lista_rastreo { "rastreo" } else { "anuncio" }
}

/// La empresa que hay detrás de una web (para dar un nombre que se entienda)
pub fn dueno(host: &str) -> &'static str {
    let base = dominio_base(host);
    let b = base.as_str();
    if b.starts_with("google.") || ["googlevideo.com", "gstatic.com", "googleapis.com", "doubleclick.net", "googlesyndication.com",
        "googleadservices.com", "googletagmanager.com", "google-analytics.com", "youtube.com", "ytimg.com", "ggpht.com", "app-measurement.com"].contains(&b) {
        return "Google";
    }
    if ["facebook.com", "facebook.net", "fbcdn.net", "instagram.com", "whatsapp.com", "meta.com"].contains(&b) { return "Meta"; }
    if ["microsoft.com", "bing.com", "clarity.ms", "msn.com", "live.com", "office.com", "linkedin.com", "licdn.com"].contains(&b) {
        return if b.contains("linkedin") || b == "licdn.com" { "LinkedIn" } else { "Microsoft" };
    }
    if ["amazon.com", "amazon-adsystem.com", "media-amazon.com", "amazonaws.com"].contains(&b) { return "Amazon"; }
    if ["tiktok.com", "tiktokcdn.com", "byteoversea.com"].contains(&b) { return "TikTok"; }
    if ["twitter.com", "x.com", "twimg.com", "ads-twitter.com"].contains(&b) { return "X (Twitter)"; }
    if b == "duckduckgo.com" { return "DuckDuckGo"; }
    if ["criteo.com", "criteo.net"].contains(&b) { return "Criteo"; }
    if b == "taboola.com" { return "Taboola"; }
    if b == "outbrain.com" { return "Outbrain"; }
    if b == "hotjar.com" { return "Hotjar"; }
    if b == "yahoo.com" { return "Yahoo"; }
    if b == "adobe.com" || b == "omtrdc.net" || b == "demdex.net" { return "Adobe"; }
    ""
}

fn en_lista(lista: &[Box<str>], host: &str) -> Option<String> {
    let mut h = host;
    loop {
        if lista.binary_search_by(|x| (**x).cmp(h)).is_ok() {
            return Some(h.to_string());
        }
        match h.find('.') {
            Some(i) if h[i + 1..].contains('.') => h = &h[i + 1..],
            _ => return None,
        }
    }
}

fn coincide(host: &str, sufijo: &str) -> bool {
    host == sufijo || host.ends_with(&format!(".{sufijo}"))
}

#[derive(Default)]
pub struct Registro {
    pub pagina: String,
    pub navegacion: String, // Dirección a la que va la pestaña (para no bloquear la página principal)
    pub bloqueados: BTreeMap<String, u32>,
    pub info: BTreeMap<String, InfoBloqueo>, // Qué es cada cosa bloqueada (para explicarla)
    pub necesarios: BTreeSet<String>,
    pub permisos: BTreeSet<String>,
}

#[derive(Default)]
struct Datos {
    lista: Vec<Box<str>>,
    activo: bool,
    /// Excepciones guardadas: sitio → {"dominios": [...], "permisos": [...], "sin_bloqueo": bool}
    siempre: Value,
    /// Excepciones "solo esta vez" (se olvidan al cerrar Solus)
    temporales: HashMap<String, HashSet<String>>,
    pestanas: HashMap<u32, Registro>,
    anuncios: Option<Arc<adblock::Engine>>,
    anuncios_activo: bool,
    /// Pestañas a las que ya se les puso los scriptlets al empezar a cargar (pestaña → web)
    temprano: HashMap<u32, String>,
}

pub struct Bloqueo {
    datos: Mutex<Datos>,
}

impl Bloqueo {
    pub fn nuevo(cfg: &Value) -> Self {
        let mut lista: Vec<Box<str>> = LISTA_BASICA.iter().map(|s| Box::from(*s)).collect();
        lista.sort();
        let b = Bloqueo { datos: Mutex::new(Datos::default()) };
        if let Ok(mut d) = b.datos.lock() {
            d.lista = lista;
        }
        b.aplicar_config(cfg);
        b
    }

    pub fn aplicar_config(&self, cfg: &Value) {
        if let Ok(mut d) = self.datos.lock() {
            d.activo = cfg["privacidad"]["bloqueador"].as_bool().unwrap_or(true);
            d.anuncios_activo = cfg["privacidad"]["anuncios"].as_bool().unwrap_or(true);
            d.siempre = cfg["excepciones"].clone();
        }
    }

    /// Descarga un archivo si no existe o tiene más de una semana.
    fn descargar_si_toca(archivo: &std::path::Path, url: &str) {
        let vieja = std::fs::metadata(archivo)
            .and_then(|m| m.modified())
            .map(|t| SystemTime::now().duration_since(t).unwrap_or_default() > Duration::from_secs(DIAS_ACTUALIZAR * 86400))
            .unwrap_or(true);
        if !vieja {
            return;
        }
        if let Some(c) = archivo.parent() {
            let _ = std::fs::create_dir_all(c);
        }
        let temporal = archivo.with_extension("descarga");
        let mut cmd = std::process::Command::new("curl");
        cmd.args(["-sfL", "--max-time", "120", "-o"]).arg(&temporal).arg(url);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000); // Sin ventana negra de consola
        }
        if cmd.status().is_ok_and(|s| s.success()) {
            let _ = std::fs::rename(&temporal, archivo);
        }
    }

    /// Carga (o descarga) las listas de anuncios y arma el motor. Desde un hilo aparte.
    /// `molestias` = sumar también las listas de molestias (avisos de cookies, redes sociales...).
    pub fn cargar_anuncios(&self, carpeta: PathBuf, molestias: bool) {
        use adblock::lists::{FilterSet, ParseOptions};
        let mut filtros = FilterSet::new(false);
        let mut alguna = false;
        let extra: &[(&str, &str)] = if molestias { LISTAS_MOLESTIAS } else { &[] };
        for (nombre, url) in LISTAS_ANUNCIOS.iter().chain(extra) {
            let archivo = carpeta.join(format!("{nombre}.txt"));
            Self::descargar_si_toca(&archivo, url);
            if let Ok(texto) = std::fs::read_to_string(&archivo) {
                filtros.add_filter_list(texto, ParseOptions::default());
                alguna = true;
            }
        }
        if !alguna {
            return;
        }
        let mut motor = adblock::Engine::new_with_filter_set(filtros);
        let recursos = carpeta.join("recursos.json");
        Self::descargar_si_toca(&recursos, URL_RECURSOS);
        let mut todos: Vec<adblock::resources::Resource> = std::fs::read_to_string(&recursos)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        // Los "scriptlets" de uBlock Origin (lo que usan sus reglas de YouTube y de muchas webs), igual
        // que los mete Brave. Van dentro de Solus: herramientas/scriptlets-ubo.mjs los saca de uBlock.
        if let Ok(ubo) = serde_json::from_str::<Vec<adblock::resources::Resource>>(SCRIPTLETS_UBO) {
            let ya: HashSet<String> = todos.iter().map(|r| r.name.clone()).collect();
            todos.extend(ubo.into_iter().filter(|r| !ya.contains(&r.name)));
        }
        motor.use_resources(todos);
        if let Ok(mut d) = self.datos.lock() {
            d.anuncios = Some(Arc::new(motor));
        }
    }

    /// Carga (o descarga) la lista grande. Se llama desde un hilo aparte.
    pub fn cargar_lista_grande(&self, carpeta: PathBuf) {
        let archivo = carpeta.join("rastreadores.txt");
        Self::descargar_si_toca(&archivo, URL_LISTA);
        let Ok(texto) = std::fs::read_to_string(&archivo) else { return };
        let mut lista: Vec<Box<str>> = texto
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('#') && !l.starts_with('!'))
            .map(|l| l.rsplit(' ').next().unwrap_or(l).to_lowercase().into_boxed_str())
            .collect();
        lista.extend(LISTA_BASICA.iter().map(|s| Box::from(*s)));
        lista.sort();
        lista.dedup();
        lista.shrink_to_fit();
        if let Ok(mut d) = self.datos.lock() {
            d.lista = lista;
        }
    }

    pub fn nueva_pagina(&self, id: u32, url: &str) {
        if let Ok(mut d) = self.datos.lock() {
            let r = d.pestanas.entry(id).or_default();
            r.pagina = host_de(url);
            r.navegacion = url.to_string();
            r.bloqueados.clear();
            r.necesarios.clear();
            r.permisos.clear();
        }
    }

    /// La pestaña va a navegar a esta dirección (su página principal nunca se bloquea).
    pub fn navegacion(&self, id: u32, url: &str) {
        if let Ok(mut d) = self.datos.lock() {
            d.pestanas.entry(id).or_default().navegacion = url.to_string();
        }
    }

    pub fn olvidar_pestana(&self, id: u32) {
        if let Ok(mut d) = self.datos.lock() {
            d.pestanas.remove(&id);
        }
    }

    /// ¿Hay que bloquear esta petición? (la llama el motor por cada recurso)
    /// `tipo`: "script", "image", "stylesheet", "document"... como lo describe el motor.
    #[cfg_attr(not(windows), allow(dead_code))]
    pub fn decidir(&self, id: u32, url_pagina: &str, url_recurso: &str, tipo: &str) -> bool {
        let Ok(mut d) = self.datos.lock() else { return false };
        if !d.activo {
            return false;
        }
        // Un documento es la página principal (nunca se bloquea) o un marco interno
        let tipo = if tipo == "document" {
            if d.pestanas.get(&id).is_some_and(|r| r.navegacion == url_recurso) {
                return false;
            }
            "sub_frame"
        } else {
            tipo
        };
        let pagina = host_de(url_pagina);
        let recurso = host_de(url_recurso);
        if recurso.is_empty() || pagina.is_empty() {
            return false;
        }
        let misma_web = dominio_base(&recurso) == dominio_base(&pagina);
        if misma_web && tipo == "sub_frame" {
            return false;
        }
        let sitio = dominio_base(&pagina);
        if d.siempre[&sitio]["sin_bloqueo"].as_bool().unwrap_or(false)
            || d.temporales.get(&sitio).is_some_and(|t| t.contains("*"))
        {
            return false;
        }
        // 1) Rastreadores (lista de dominios), solo de otras webs
        let mut encontrado = if misma_web { None } else { en_lista(&d.lista, &recurso) };
        let de_lista_rastreo = encontrado.is_some();
        // 2) Anuncios (reglas de uBlock Origin/EasyList), también dentro de la misma web
        if encontrado.is_none() && d.anuncios_activo {
            if let Some(motor) = &d.anuncios {
                if let Ok(peticion) = adblock::request::Request::new(url_recurso, url_pagina, tipo, "GET") {
                    if motor.check_network_request(&peticion).should_block() {
                        encontrado = Some(recurso.clone());
                    }
                }
            }
        }
        let Some(encontrado) = encontrado else { return false };
        // ¿Lo permitiste tú en este sitio?
        let permitido_siempre = d.siempre[&sitio]["dominios"]
            .as_array()
            .is_some_and(|l| l.iter().filter_map(|x| x.as_str()).any(|x| coincide(&recurso, x)));
        let permitido_ahora = d.temporales.get(&sitio).is_some_and(|t| t.iter().any(|x| coincide(&recurso, x)));
        if permitido_siempre || permitido_ahora {
            return false;
        }
        let r = d.pestanas.entry(id).or_default();
        if r.pagina != pagina {
            let navegacion = std::mem::take(&mut r.navegacion);
            *r = Registro { pagina, navegacion, ..Default::default() };
        }
        *r.bloqueados.entry(encontrado.clone()).or_insert(0) += 1;
        if !r.info.contains_key(&encontrado) {
            let ejemplo: String = url_recurso.split(['?', '#']).next().unwrap_or("").chars().take(160).collect();
            r.info.insert(encontrado.clone(), InfoBloqueo {
                categoria: clasificar(&recurso, url_recurso, de_lista_rastreo),
                tipo: tipo.to_string(),
                ejemplo,
                misma_web,
            });
        }
        if NECESARIOS.iter().any(|(n, _)| coincide(&recurso, n)) {
            r.necesarios.insert(encontrado);
        }
        true
    }

    /// ¿Está el escudo apagado en la web de esta dirección?
    /// Los scriptlets de una web (lo que hay que meter en la página ANTES de que arranque su código).
    /// Vacío si no hay ninguno o si el bloqueo está apagado ahí.
    pub fn scriptlets(&self, url: &str) -> String {
        let Ok(d) = self.datos.lock() else { return String::new() };
        if Self::sitio_libre(&d, url) {
            return String::new();
        }
        let Some(motor) = d.anuncios.clone() else { return String::new() };
        drop(d);
        motor.url_cosmetic_resources(url).injected_script
    }

    /// Anota que esa pestaña ya lleva puestos los scriptlets de esa web (o los quita: `web` vacía).
    pub fn anotar_temprano(&self, id: u32, web: &str) {
        if let Ok(mut d) = self.datos.lock() {
            if web.is_empty() { d.temprano.remove(&id); } else { d.temprano.insert(id, web.to_string()); }
        }
    }

    /// ¿Esa pestaña ya tiene los scriptlets de esta dirección desde que empezó a cargar?
    pub fn tiene_temprano(&self, id: u32, url: &str) -> bool {
        self.datos.lock().is_ok_and(|d| d.temprano.get(&id).is_some_and(|w| *w == host_de(url)))
    }

    fn sitio_libre(d: &Datos, url: &str) -> bool {
        let sitio = dominio_base(&host_de(url));
        !d.activo
            || !d.anuncios_activo
            || d.siempre[&sitio]["sin_bloqueo"].as_bool().unwrap_or(false)
            || d.temporales.get(&sitio).is_some_and(|t| t.contains("*"))
    }

    /// Lo que hay que esconder en una página (anuncios que ya están dentro de ella):
    /// (reglas CSS, script de ayuda, ¿usar también las reglas genéricas?)
    pub fn cosmetico(&self, url: &str) -> Option<(String, String, bool)> {
        let d = self.datos.lock().ok()?;
        if Self::sitio_libre(&d, url) {
            return None;
        }
        let motor = d.anuncios.clone()?;
        drop(d);
        let r = motor.url_cosmetic_resources(url);
        let css: String = r.hide_selectors.iter().map(|s| format!("{s}{{display:none!important}}\n")).collect();
        Some((css, r.injected_script, !r.generichide))
    }

    /// Reglas genéricas para las clases e ids que aparecieron en la página.
    pub fn genericos(&self, url: &str, clases: &[String], ids: &[String]) -> String {
        let Ok(d) = self.datos.lock() else { return String::new() };
        if Self::sitio_libre(&d, url) {
            return String::new();
        }
        let Some(motor) = d.anuncios.clone() else { return String::new() };
        drop(d);
        let excepciones = motor.url_cosmetic_resources(url).exceptions;
        motor
            .hidden_class_id_selectors(clases, ids, &excepciones)
            .iter()
            .map(|s| format!("{s}{{display:none!important}}\n"))
            .collect()
    }

    /// ¿Se concede este permiso? Nunca automáticamente: solo si tú lo permitiste.
    pub fn permiso(&self, id: u32, clave: &str) -> bool {
        let Ok(mut d) = self.datos.lock() else { return false };
        let pagina = d.pestanas.get(&id).map(|r| r.pagina.clone()).unwrap_or_default();
        let sitio = dominio_base(&pagina);
        let marca = format!("permiso:{clave}");
        let concedido = d.siempre[&sitio]["permisos"]
            .as_array()
            .is_some_and(|l| l.iter().any(|x| x.as_str() == Some(clave)))
            || d.temporales.get(&sitio).is_some_and(|t| t.contains(&marca));
        if !concedido {
            d.pestanas.entry(id).or_default().permisos.insert(clave.to_string());
        }
        concedido
    }

    pub fn permitir_ahora(&self, sitio: &str, clave: &str) {
        if let Ok(mut d) = self.datos.lock() {
            d.temporales.entry(sitio.to_string()).or_default().insert(clave.to_string());
        }
    }

    pub fn quitar_ahora(&self, sitio: &str, clave: &str) {
        if let Ok(mut d) = self.datos.lock() {
            if let Some(t) = d.temporales.get_mut(sitio) {
                t.remove(clave);
            }
        }
    }

    /// Resumen de una pestaña para el escudito: (cantidad bloqueada, ¿hay alerta?)
    pub fn resumen(&self, id: u32) -> (u32, bool) {
        let Ok(d) = self.datos.lock() else { return (0, false) };
        d.pestanas.get(&id).map_or((0, false), |r| {
            (r.bloqueados.values().sum(), !r.necesarios.is_empty() || !r.permisos.is_empty())
        })
    }

    /// Todo lo de una pestaña, para el panel del escudo.
    pub fn detalle(&self, id: u32) -> Value {
        let Ok(d) = self.datos.lock() else { return json!({}) };
        let Some(r) = d.pestanas.get(&id) else { return json!({ "sitio": "" }) };
        let sitio = dominio_base(&r.pagina);
        let etiqueta = |dom: &str| {
            NECESARIOS.iter().chain(ETIQUETAS.iter()).find(|(n, _)| coincide(dom, n)).map(|(_, e)| *e).unwrap_or("")
        };
        let bloqueados: Vec<Value> = r
            .bloqueados
            .iter()
            .map(|(dom, n)| {
                let i = r.info.get(dom).cloned().unwrap_or_default();
                json!({ "dominio": dom, "veces": n, "necesario": r.necesarios.contains(dom), "etiqueta": etiqueta(dom),
                        "categoria": if i.categoria.is_empty() { "anuncio" } else { i.categoria }, "tipo": i.tipo,
                        "ejemplo": i.ejemplo, "misma_web": i.misma_web, "dueno": dueno(dom) })
            })
            .collect();
        let permisos: Vec<Value> = r
            .permisos
            .iter()
            .map(|p| json!({ "clave": p, "nombre": nombre_permiso(p) }))
            .collect();
        let sin_bloqueo = d.siempre[&sitio]["sin_bloqueo"].as_bool().unwrap_or(false)
            || d.temporales.get(&sitio).is_some_and(|t| t.contains("*"));
        json!({ "sitio": sitio, "bloqueados": bloqueados, "permisos": permisos, "sin_bloqueo": sin_bloqueo, "activo": d.activo })
    }

    /// La web (completa, p. ej. "mail.google.com") que tiene ahora esa pestaña.
    pub fn pagina_de(&self, id: u32) -> String {
        self.datos.lock().ok().and_then(|d| d.pestanas.get(&id).map(|r| r.pagina.clone())).unwrap_or_default()
    }

    pub fn sitio_de(&self, id: u32) -> String {
        self.datos.lock().ok().and_then(|d| d.pestanas.get(&id).map(|r| dominio_base(&r.pagina))).unwrap_or_default()
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn separa_anuncios_y_rastreo() {
        let c = |h: &str, u: &str, lista: bool| clasificar(h, u, lista);
        assert_eq!(c("g.doubleclick.net", "https://g.doubleclick.net/pagead/ads?x=1", false), "anuncio");
        assert_eq!(c("static.doubleclick.net", "https://static.doubleclick.net/instream/ad_status.js", false), "anuncio");
        assert_eq!(c("improving.duckduckgo.com", "https://improving.duckduckgo.com/t/page_home", false), "rastreo");
        assert_eq!(c("rr2---sn-4qflrnek.googlevideo.com", "https://rr2---sn-4qflrnek.googlevideo.com/videoplayback?ctier=L&oad=1", false), "anuncio");
        assert_eq!(c("www.google.com", "https://www.google.com/gen_204?x", false), "rastreo");
        assert_eq!(c("www.youtube.com", "https://www.youtube.com/api/stats/qoe?x", false), "rastreo");
        assert_eq!(c("www.youtube.com", "https://www.youtube.com/pagead/viewthroughconversion/1", false), "anuncio");
        assert_eq!(c("www.google-analytics.com", "https://www.google-analytics.com/g/collect", true), "rastreo");
        assert_eq!(c("stats.g.doubleclick.net", "https://stats.g.doubleclick.net/j/collect", true), "rastreo");
        assert_eq!(dueno("rr2---sn-4qflrnek.googlevideo.com"), "Google");
        assert_eq!(dueno("www.google.com.pa"), "Google");
        assert_eq!(dueno("improving.duckduckgo.com"), "DuckDuckGo");
    }

    #[test]
    fn bloquea_y_permite_a_mano() {
        let cfg = crate::config::por_defecto();
        let b = Bloqueo::nuevo(&cfg);
        b.nueva_pagina(1, "https://www.ejemplo.com/");
        // Rastreador conocido: bloqueado
        assert!(b.decidir(1, "https://www.ejemplo.com/", "https://www.google-analytics.com/collect", "script"));
        // Lo de la misma web: nunca
        assert!(!b.decidir(1, "https://www.ejemplo.com/", "https://cdn.ejemplo.com/app.js", "script"));
        // Algo que no está en la lista: pasa
        assert!(!b.decidir(1, "https://www.ejemplo.com/", "https://fonts.gstatic.com/x.woff2", "font"));
        let (n, alerta) = b.resumen(1);
        assert_eq!((n, alerta), (1, false));
        // Permitido "solo esta vez" en ese sitio
        b.permitir_ahora("ejemplo.com", "google-analytics.com");
        assert!(!b.decidir(1, "https://www.ejemplo.com/", "https://www.google-analytics.com/collect", "script"));
        // Permisos: negados y registrados hasta que tú digas
        assert!(!b.permiso(1, "camara"));
        assert!(b.resumen(1).1);
        b.permitir_ahora("ejemplo.com", "permiso:camara");
        assert!(b.permiso(1, "camara"));
        assert_eq!(dominio_base("a.b.ejemplo.co.uk"), "ejemplo.co.uk");
        assert_eq!(host_de("https://user@Sub.Ejemplo.com:8080/x?y"), "sub.ejemplo.com");
    }

    #[test]
    fn lista_grande() {
        let b = Bloqueo::nuevo(&crate::config::por_defecto());
        let dir = std::env::temp_dir().join("solus-prueba-listas");
        let _ = std::fs::create_dir_all(&dir);
        std::fs::write(dir.join("rastreadores.txt"), "# comentario\npixel.ejemplo-ads.net\nhotjar.com\n").unwrap();
        b.cargar_lista_grande(dir);
        b.nueva_pagina(2, "https://noticias.com/");
        assert!(b.decidir(2, "https://noticias.com/", "https://x.pixel.ejemplo-ads.net/p", "image"));
        assert!(!b.decidir(2, "https://noticias.com/", "https://ejemplo-ads.net/p", "image"));
    }
}

#[cfg(test)]
mod pruebas_scriptlets {
    /// Con las listas de uBlock ya descargadas (si están en este PC), YouTube debe recibir sus scriptlets.
    #[test]
    fn youtube_recibe_scriptlets_de_ublock() {
        let Some(base) = std::env::var_os("LOCALAPPDATA") else { return };
        let carpeta = std::env::var_os("SOLUS_LISTAS").map(std::path::PathBuf::from)
            .unwrap_or_else(|| std::path::PathBuf::from(base).join("Solus").join("listas").join("anuncios"));
        let Ok(arreglos) = std::fs::read_to_string(carpeta.join("ubo-arreglos.txt")) else { return };
        let filtros_ubo = std::fs::read_to_string(carpeta.join("ubo-filtros.txt")).unwrap_or_default();
        let mut f = adblock::lists::FilterSet::new(false);
        f.add_filter_list(arreglos, adblock::lists::ParseOptions::default());
        f.add_filter_list(filtros_ubo, adblock::lists::ParseOptions::default());
        let mut motor = adblock::Engine::new_with_filter_set(f);
        let ubo: Vec<adblock::resources::Resource> = serde_json::from_str(super::SCRIPTLETS_UBO).unwrap();
        assert!(ubo.len() > 100);
        motor.use_resources(ubo);
        let s = motor.url_cosmetic_resources("https://www.youtube.com/watch?v=dQw4w9WgXcQ").injected_script;
        println!("tamaño del script de YouTube: {} bytes", s.len());
        if let Some(destino) = std::env::var_os("SOLUS_VOLCAR") { let _ = std::fs::write(destino, &s); }
        for funcion in ["jsonPrune", "setConstant", "trustedReplaceXhrResponse"] {
            assert!(s.contains(funcion), "falta {funcion}");
        }
    }
}
