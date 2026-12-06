// =====================================================================
//  INTERFAZ DEL NAVEGADOR
//  Habla con Rust por window.ipc.postMessage(...) y recibe llamadas
//  en window.navegador.*
// =====================================================================
'use strict';

const $ = (s) => document.querySelector(s);
const enviar = (tipo, datos = {}) => window.ipc.postMessage(JSON.stringify({ tipo, ...datos }));
// Si algo falla aquí, queda anotado en el registro de diagnóstico
window.addEventListener('error', (e) => enviar('error_js', { texto: `${e.message} (${e.filename}:${e.lineno})` }));
window.addEventListener('unhandledrejection', (e) => enviar('error_js', { texto: String(e.reason) }));

let estado = { pestanas: [], activa: 0 };
let config = null;
let fondoActual = '';
let videoFondo = null;
let ventanaVisible = true;
let ventanaConFoco = true;
let editandoDireccion = false;
let cuentas = { lista: [], activa: {}, proveedor: '' };

const EXT_VIDEO = ['mp4', 'webm', 'm4v', 'ogv'];

// ---------- Utilidades ----------
function rgba(hex, alfa) {
  const v = parseInt((hex || '#000000').replace('#', ''), 16) || 0;
  return `rgba(${(v >> 16) & 255}, ${(v >> 8) & 255}, ${v & 255}, ${alfa})`;
}
const pestanaActiva = () => estado.pestanas.find((p) => p.id === estado.activa);
const esVideo = (ruta) => EXT_VIDEO.includes((ruta.split('.').pop() || '').toLowerCase());

function nombreBonito(p) {
  if (p.titulo) return p.titulo;
  if (!p.url) return 'Nueva pestaña';
  try { return new URL(p.url).hostname.replace(/^www\./, '') || p.url; } catch { return p.url; }
}

// ---------- Tema (sale de tu config.json) ----------
function aplicarTema() {
  const t = config.tema;
  const r = document.documentElement.style;
  r.setProperty('--acento', t.acento);
  r.setProperty('--texto-activa', t.texto_activa);
  r.setProperty('--texto-inactiva', t.texto_inactiva);
  r.setProperty('--texto-barra', t.texto_barra);
  r.setProperty('--velo-superior', rgba('#000000', t.velo_superior));
  r.setProperty('--desenfoque-superior', `${t.desenfoque_superior}px`);
  r.setProperty('--hover', rgba(t.color_hover, t.oscurecer_hover));
  r.setProperty('--transicion', `${t.transicion_ms}ms`);
  r.setProperty('--fuente', `"${t.fuente}", "Segoe UI", system-ui, sans-serif`);
  r.setProperty('--tamano-fuente', `${t.tamano_fuente}px`);
  r.setProperty('--alerta', t.color_alerta || '#3de8ff');
  r.setProperty('--fondo-elementos', rgba('#000000', t.fondo_elementos || 0));
  // Tema: esquinas e iluminación de los grupos de botones
  r.setProperty('--radio', { rectas: '3px', redondeadas: '8px', capsula: '999px' }[t.esquinas] || '8px');
  const brillo = t.brillo_grupos ?? 0.6;
  r.setProperty('--brillo-zona', `${Math.round(36 * brillo)}%`);
  r.setProperty('--brillo-boton', `${Math.min(95, Math.round(100 * brillo))}%`);
  // Línea entre pestañas y barra: se puede apagar, cambiar de color, grosor y brillo
  const linea = $('#linea');
  linea.hidden = t.linea === false;
  // Colores y brillos de cada pieza (Personalización > Tema > Avanzado). Lo que no elegiste
  // sigue al acento; el brillo sigue al color general de brillo o, si no hay, al de su pieza.
  // (Con su interruptor apagado, se recuerdan pero no se usan: todo sigue al color general)
  const colores = t.avanzado_colores ? t.colores || {} : {}, brillos = t.avanzado_brillos ? t.brillos || {} : {};
  // RGB: qué piezas recorren el arcoíris, y a qué velocidad
  const rgb = t.rgb || {};
  document.documentElement.classList.toggle('rgb-acento', !!rgb.acento);
  for (const p of ['barrita', 'fin', 'grupos', 'estrella', 'descargas', 'foto', 'pestanas', 'barra', 'iconos']) {
    document.body.classList.toggle(`rgb-${p}`, !!rgb[p]);
  }
  r.setProperty('--velocidad-rgb', `${(6 / (t.velocidad_rgb || 1)).toFixed(2)}s`);
  // Con el acento en RGB, lo que sigue al acento tiene que seguirlo "en vivo" (no una copia fija)
  const acento = rgb.acento ? 'var(--acento)' : t.acento;
  const colorDe = (p) => colores[p] || (p === 'linea' && t.color_linea) || acento;
  for (const p of ['linea', 'barrita', 'fin', 'grupos', 'estrella', 'descargas', 'foto', 'pestanas', 'barra', 'menus']) {
    r.setProperty(`--c-${p}`, colorDe(p));
  }
  for (const p of ['linea', 'barrita', 'fin', 'grupos', 'descargas', 'logo']) {
    r.setProperty(`--b-${p}`, brillos[p] || t.color_brillo || (p === 'logo' ? acento : colorDe(p)));
  }
  r.setProperty('--color-linea', colorDe('linea'));
  // Iconos: un color para todos (vacío = el del texto de la barra) y, si quieres, uno por icono
  const colorIconos = t.color_iconos || t.texto_barra || '#ffffff';
  r.setProperty('--color-iconos', colorIconos);
  const iconos = t.avanzado_iconos ? t.iconos || {} : {};
  for (const p of ['ventana', 'lupa', 'mas', 'cerrar_pestana', 'navegacion', 'buscador', 'estrella', 'descargas', 'escudo', 'menu']) {
    r.setProperty(`--i-${p}`, iconos[p] || colorIconos);
  }
  // Marco de tu foto: "ninguno", uno de los incluidos, o "propio:<archivo>" (uno que subiste)
  const marco = t.marco || 'ninguno';
  if (marco === 'ninguno') delete document.body.dataset.marco;
  else document.body.dataset.marco = marco.startsWith('propio:') ? 'propio' : marco;
  r.setProperty('--marco-c1', t.marco_color || acento);
  r.setProperty('--marco-c2', t.marco_color2 || '#ff3d7f');
  const archivoMarco = marco.startsWith('propio:') ? marco.slice(7) : '';
  r.setProperty('--marco-imagen', /^[a-z0-9]+\.(png|gif|webp|svg)$/.test(archivoMarco) ? `url("/marcos/${archivoMarco}")` : 'none');
  // Pestañas: estilo de la activa, indicador, ancho, color por web, animación y diseño propio
  const b = document.body.dataset;
  if ((t.estilo_pestana || 'lleno') === 'lleno') delete b.pestEstilo; else b.pestEstilo = t.estilo_pestana;
  if ((t.indicador_pestana || 'ninguno') === 'ninguno') delete b.pestIndicador; else b.pestIndicador = t.indicador_pestana;
  r.setProperty('--c-indicador', t.color_indicador || acento);
  r.setProperty('--ancho-pestana', `${t.ancho_pestana || 220}px`);
  document.body.classList.toggle('color-por-web', !!t.color_por_web);
  const anim = t.animacion_pestanas || 'normal';
  DURACION_ABRIR = anim === 'rapida' ? 130 : anim === 'rebote' ? 420 : 240;
  DURACION_CERRAR = anim === 'rapida' ? 110 : 200;
  r.setProperty('--pest-abrir', `${DURACION_ABRIR}ms`);
  r.setProperty('--pest-cerrar', `${DURACION_CERRAR}ms`);
  r.setProperty('--pest-curva', anim === 'rebote' ? 'cubic-bezier(.34, 1.56, .64, 1)' : 'cubic-bezier(.2, .8, .2, 1)');
  for (const [cual, clave] of [['activa', 'piel_activa'], ['inactiva', 'piel_inactiva']]) {
    const archivo = /^[0-9]+\.(png|gif|webp|svg)$/.test(t[clave] || '') ? t[clave] : '';
    document.body.classList.toggle(`piel-${cual}`, !!archivo);
    r.setProperty(`--piel-${cual}`, archivo ? `url("/pestanas/${archivo}")` : 'none');
  }
  efectos.configurar(t, acento);
  // Diseño de los iconos: una clase en <body> cambia su trazo
  for (const e of ['fino', 'grueso', 'anguloso', 'duotono', 'neon']) {
    document.body.classList.toggle(`iconos-${e}`, t.estilo_iconos === e);
  }
  // La línea (Tema > Línea): colores, forma (cómo se desvanece), grosor, brillo y animación
  let trazo = linea.querySelector('.trazo');
  if (!trazo) {
    trazo = document.createElement('div');
    trazo.className = 'trazo';
    linea.appendChild(trazo);
  }
  const c1 = colorDe('linea');
  r.setProperty('--linea-colores', t.color2_linea ? `linear-gradient(to right, ${c1}, ${t.color2_linea})` : c1);
  const desvanecer = t.desvanecer_linea || 'derecha';
  r.setProperty('--linea-forma', {
    derecha: 'linear-gradient(to right, #000, transparent)', izquierda: 'linear-gradient(to left, #000, transparent)',
    centro: 'linear-gradient(to right, transparent, #000 30%, #000 70%, transparent)', no: 'linear-gradient(#000, #000)',
  }[desvanecer] || 'linear-gradient(to right, #000, transparent)');
  r.setProperty('--grosor-linea', `${t.grosor_linea || 1}px`);
  r.setProperty('--opacidad-linea', t.opacidad_linea ?? 0.85);
  // Forma: recta, o un tramo dibujado que se repite (onda, zigzag, sierra, escalones, puntos, guiones)
  const forma = t.forma_linea || 'recta';
  const g = t.grosor_linea || 1;
  const ondulada = ['onda', 'triangular', 'sierra', 'escalones'].includes(forma);
  const esEcualizador = forma === 'ecualizador';
  const alto = forma === 'recta' ? g : esEcualizador ? (t.altura_ecualizador || 12) : ondulada ? (t.amplitud_linea || 5) + g : Math.max(g, 2) + 1;
  const largo = t.longitud_linea || 16;
  const svg = patronLinea(forma, largo, alto, g);
  r.setProperty('--linea-alto', `${alto}px`);
  // Con forma, el dibujo se separa 2 px de las pestañas y otro poco de la barra. (Medido: las
  // pestañas acaban 1,5 px antes de la línea y la caja de direcciones empieza 5 px después)
  const sobra = (alto - g) / 2;
  const conForma = !!svg || esEcualizador;
  r.setProperty('--linea-desfase', `${-Math.round(sobra)}px`); // Centrada sobre la línea (recta: 0)
  r.setProperty('--linea-subir', `${Math.round(t.posicion_linea || 0)}px`); // A mano: + sube, − baja
  r.setProperty('--linea-margen-arriba', conForma ? `${Math.round(sobra) + 1}px` : '0px');
  r.setProperty('--linea-margen-abajo', conForma ? `${Math.max(0, Math.round(sobra) - 3)}px` : '0px');
  linea.classList.toggle('ecualizador', esEcualizador);
  ecualizador.configurar(t, esEcualizador, c1, g);
  r.setProperty('--linea-largo', `${largo}px`);
  r.setProperty('--linea-patron', svg ? `url("data:image/svg+xml,${encodeURIComponent(svg)}")` : 'linear-gradient(#000, #000)');
  r.setProperty('--linea-patron-tam', svg ? `${largo}px ${alto}px` : '100% 100%');
  linea.classList.toggle('mover', !!svg && !!t.mover_linea);
  const nivel = t.brillo_linea ? t.nivel_brillo_linea || 'suave' : 'no';
  linea.classList.toggle('brillo', nivel !== 'no');
  r.setProperty('--linea-brillo-1', nivel === 'fuerte' ? '4px' : '3px');
  r.setProperty('--linea-brillo-2', nivel === 'fuerte' ? '12px' : '6px');
  r.setProperty('--b-linea', t.color_brillo_linea || brillos.linea || t.color_brillo || c1);
  for (const a of ['latido', 'flujo', 'arcoiris']) linea.classList.toggle(`anim-${a}`, t.animacion_linea === a);
  r.setProperty('--linea-velocidad', t.velocidad_linea || 1);
  document.body.classList.toggle('con-sombra', !!t.sombra_texto);
  document.body.classList.toggle('siempre-oscura', !!t.activa_siempre_oscura);
  avisarAltoBarra();
}

// Un tramo de la línea con su forma (Tema > Línea > Forma), como dibujo SVG que se repite.
// l = largo del tramo, h = alto total, g = grosor del trazo. Devuelve el SVG (o '' si es recta).
function patronLinea(forma, l, h, g) {
  const a = g / 2, b = h - g / 2, m = h / 2; // arriba, abajo y centro (dejando sitio al grosor)
  const trazo = (d) => `<path d="${d}" fill="none" stroke="#000" stroke-width="${g}" stroke-linejoin="round" stroke-linecap="round"/>`;
  const dibujos = {
    onda: trazo(`M0 ${m} C${l * 0.18} ${a} ${l * 0.32} ${a} ${l / 2} ${m} S${l * 0.82} ${b} ${l} ${m}`),
    triangular: trazo(`M0 ${b} L${l / 2} ${a} L${l} ${b}`),
    sierra: `<path d="M0 ${b} L${l} ${a} L${l} ${b}" fill="none" stroke="#000" stroke-width="${g}" stroke-linejoin="miter"/>`,
    escalones: `<path d="M0 ${b} H${l / 2} V${a} H${l} V${b}" fill="none" stroke="#000" stroke-width="${g}" stroke-linejoin="miter"/>`,
    puntos: `<circle cx="${l / 2}" cy="${m}" r="${Math.max(0.8, g / 2 + 0.4)}" fill="#000"/>`,
    guiones: `<path d="M${g} ${m} H${l * 0.62}" stroke="#000" stroke-width="${g}" stroke-linecap="round"/>`,
  };
  if (!dibujos[forma]) return '';
  return `<svg xmlns="http://www.w3.org/2000/svg" width="${l}" height="${h}" viewBox="0 0 ${l} ${h}">${dibujos[forma]}</svg>`;
}

// ---------- Ecualizador (Personalización > Tema > Línea > Forma: Ecualizador) ----------
// Solus le manda ~30 veces por segundo cómo suena (64 franjas de graves a agudos) y aquí se
// dibujan en la línea. Solo se dibuja mientras suena algo (o mientras las barras bajan a cero).
const ecualizador = (() => {
  let activo = false, estilo = 'barras', barras = 64, sens = 1, grosor = 1, color = '#ff7a1a', color2 = '', rgb = false;
  let objetivo = new Array(64).fill(0), mostrado = [], ultimaLlegada = 0, pedido = 0;
  const lienzo = () => {
    const trazo = document.querySelector('#linea .trazo');
    if (!trazo) return null;
    let cv = trazo.querySelector('canvas');
    if (!cv) { cv = document.createElement('canvas'); trazo.appendChild(cv); }
    return cv;
  };
  const colorReal = (c) => c && c.startsWith('var(') ? getComputedStyle(document.documentElement).getPropertyValue('--acento').trim() || '#ff7a1a' : c;
  // De las 64 franjas a las barras que quieras: si son menos se agrupan, si son más se reparten
  const valor = (i) => {
    const desde = (i / barras) * objetivo.length, hasta = ((i + 1) / barras) * objetivo.length;
    let suma = 0, n = 0;
    for (let k = Math.floor(desde); k < Math.max(Math.floor(desde) + 1, Math.ceil(hasta)); k++) { suma = Math.max(suma, objetivo[Math.min(k, objetivo.length - 1)]); n++; }
    return Math.min(1, suma * sens);
  };
  function dibujar(ahora) {
    pedido = 0;
    const cv = lienzo();
    if (!activo || !cv || !ventanaVisible) return;
    const w = cv.clientWidth, h = cv.clientHeight, escala = devicePixelRatio || 1;
    if (!w || !h) return;
    if (cv.width !== Math.round(w * escala) || cv.height !== Math.round(h * escala)) { cv.width = Math.round(w * escala); cv.height = Math.round(h * escala); }
    const ctx = cv.getContext('2d');
    ctx.setTransform(escala, 0, 0, escala, 0, 0);
    ctx.clearRect(0, 0, w, h);
    if (mostrado.length !== barras) mostrado = new Array(barras).fill(0);
    let quedaAlgo = false;
    for (let i = 0; i < barras; i++) {
      const v = valor(i);
      mostrado[i] += (v - mostrado[i]) * (v > mostrado[i] ? 0.6 : 0.18); // Sube rápido, baja suave
      if (mostrado[i] > 0.01) quedaAlgo = true;
    }
    // Colores: los de la línea (uno, degradado o RGB que se desplaza)
    let relleno;
    if (rgb) {
      relleno = ctx.createLinearGradient(0, 0, w, 0);
      const giro = (ahora / 40) % 360;
      for (let k = 0; k <= 6; k++) relleno.addColorStop(k / 6, `hsl(${(giro + k * 60) % 360}, 95%, 60%)`);
    } else if (color2) {
      relleno = ctx.createLinearGradient(0, 0, w, 0);
      relleno.addColorStop(0, colorReal(color)); relleno.addColorStop(1, colorReal(color2));
    } else relleno = colorReal(color);
    ctx.fillStyle = relleno; ctx.strokeStyle = relleno;
    const ancho = w / barras, hueco = ancho > 4 ? Math.max(1, ancho * 0.25) : 0, base = Math.min(h, grosor);
    if (estilo === 'onda') {
      ctx.lineWidth = Math.max(1, grosor); ctx.lineJoin = 'round'; ctx.beginPath();
      for (let i = 0; i < barras; i++) {
        const x = i * ancho + ancho / 2, y = h - base / 2 - mostrado[i] * (h - base);
        if (i === 0) ctx.moveTo(0, y); else ctx.lineTo(x, y);
      }
      ctx.lineTo(w, h - base / 2); ctx.stroke();
    } else {
      for (let i = 0; i < barras; i++) {
        const alto = Math.max(base, mostrado[i] * h), x = i * ancho + hueco / 2, a = ancho - hueco;
        if (estilo === 'espejo') ctx.fillRect(x, (h - alto) / 2, a, alto);
        else if (estilo === 'puntos') { const r = Math.max(1, Math.min(a / 2, 2)); ctx.beginPath(); ctx.arc(x + a / 2, h - alto + r, r, 0, Math.PI * 2); ctx.fill(); }
        else ctx.fillRect(x, h - alto, a, alto);
      }
    }
    // Sigue mientras llegue sonido, o mientras las barras terminan de bajar
    if (quedaAlgo || ahora - ultimaLlegada < 400) pedido = requestAnimationFrame(dibujar);
  }
  const seguir = () => { if (!pedido && activo && ventanaVisible) pedido = requestAnimationFrame(dibujar); };
  return {
    configurar(t, encendido, c1, g) {
      activo = encendido;
      estilo = t.estilo_ecualizador || 'barras';
      barras = t.barras_ecualizador || 64;
      sens = t.sensibilidad_ecualizador || 1;
      grosor = g;
      color = c1; color2 = t.color2_linea || ''; rgb = t.animacion_linea === 'arcoiris';
      if (activo) { requestAnimationFrame(() => dibujar(performance.now())); } // La base, aunque no suene nada
    },
    llegan(franjas) { objetivo = franjas; ultimaLlegada = performance.now(); seguir(); },
    seguir,
  };
})();

// ---------- Efectos sobre la barra (Personalización > Tema > Efectos) ----------
// Nieve, chispas, luciérnagas, estrellas o lluvia de neón en un lienzo detrás de los botones.
// Ligero: como mucho 30 dibujos por segundo, y se detiene del todo si no hay efecto, si Solus
// está minimizado o si no está al frente.
const efectos = (() => {
  let tipo = 'ninguno', cantidad = 50, velocidad = 1, color = '#ff7a1a', parts = [], ultimo = 0, pedido = 0;
  const lienzo = () => document.getElementById('efectos');
  const azar = (a, b) => a + Math.random() * (b - a);
  const colorReal = (c) => {
    // "var(--acento)" (acento en RGB) no sirve en el lienzo: se usa el color que tenga ahora
    if (!c.startsWith('var(')) return c;
    return getComputedStyle(document.documentElement).getPropertyValue('--acento').trim() || '#ff7a1a';
  };
  function nueva(w, h, inicio) {
    const p = { x: azar(0, w), y: inicio ? azar(0, h) : 0, f: azar(0, Math.PI * 2) };
    if (tipo === 'nieve') { p.r = azar(0.8, 2.2); p.vy = azar(8, 22); p.vx = azar(-4, 4); if (!inicio) p.y = -3; }
    if (tipo === 'chispas') { p.r = azar(0.6, 1.6); p.vy = -azar(8, 26); p.vx = azar(-6, 6); p.vida = azar(0.6, 1); if (!inicio) p.y = h + 2; }
    if (tipo === 'luciernagas') { p.r = azar(1, 2); p.vx = azar(-6, 6); p.vy = azar(-4, 4); }
    if (tipo === 'estrellas') { p.r = azar(0.4, 1.3); p.vx = 0; p.vy = 0; }
    if (tipo === 'lluvia') { p.l = azar(6, 14); p.vy = azar(70, 120); p.vx = -p.vy * 0.25; if (!inicio) { p.y = -14; p.x = azar(0, w + 40); } }
    return p;
  }
  function dibujar(ahora) {
    pedido = 0;
    const cv = lienzo();
    if (!cv || tipo === 'ninguno' || !ventanaVisible || !ventanaConFoco) return; // Quieto = no gasta
    pedido = requestAnimationFrame(dibujar);
    if (ahora - ultimo < 33) return; // ~30 por segundo
    const dt = Math.min(0.1, (ahora - (ultimo || ahora)) / 1000) * velocidad;
    ultimo = ahora;
    const escala = devicePixelRatio || 1;
    const w = cv.clientWidth, h = cv.clientHeight;
    if (cv.width !== Math.round(w * escala) || cv.height !== Math.round(h * escala)) {
      cv.width = Math.round(w * escala); cv.height = Math.round(h * escala);
    }
    const ctx = cv.getContext('2d');
    ctx.setTransform(escala, 0, 0, escala, 0, 0);
    ctx.clearRect(0, 0, w, h);
    while (parts.length < cantidad) parts.push(nueva(w, h, true));
    if (parts.length > cantidad) parts.length = cantidad;
    const c = colorReal(color);
    for (let i = 0; i < parts.length; i++) {
      const p = parts[i];
      p.f += dt * 2;
      p.x += (p.vx + (tipo === 'nieve' ? Math.sin(p.f) * 6 : 0)) * dt;
      p.y += p.vy * dt;
      if (tipo === 'luciernagas') { p.vx += azar(-10, 10) * dt; p.vy += azar(-10, 10) * dt; p.vx = Math.max(-8, Math.min(8, p.vx)); p.vy = Math.max(-6, Math.min(6, p.vy)); }
      if (tipo === 'chispas') p.vida -= dt * 0.5;
      const fuera = p.y > h + 16 || p.y < -16 || p.x < -40 || p.x > w + 40 || (tipo === 'chispas' && p.vida <= 0);
      if (fuera) { parts[i] = nueva(w, h, false); continue; }
      if (tipo === 'luciernagas') { if (p.x < 0) p.x = w; if (p.x > w) p.x = 0; if (p.y < 0) p.y = h; if (p.y > h) p.y = 0; }
      let alfa = 1;
      if (tipo === 'estrellas' || tipo === 'luciernagas') alfa = 0.35 + 0.65 * (0.5 + 0.5 * Math.sin(p.f * (tipo === 'estrellas' ? 1.3 : 0.8)));
      if (tipo === 'chispas') alfa = Math.max(0, p.vida);
      ctx.globalAlpha = alfa * 0.9;
      ctx.fillStyle = c; ctx.strokeStyle = c;
      if (tipo === 'lluvia') {
        ctx.lineWidth = 1.2; ctx.shadowBlur = 6; ctx.shadowColor = c;
        ctx.beginPath(); ctx.moveTo(p.x, p.y); ctx.lineTo(p.x - p.vx * 0.12, p.y - p.l); ctx.stroke();
      } else {
        ctx.shadowBlur = tipo === 'nieve' ? 0 : tipo === 'estrellas' ? 3 : 8; ctx.shadowColor = c;
        ctx.beginPath(); ctx.arc(p.x, p.y, p.r, 0, Math.PI * 2); ctx.fill();
      }
    }
    ctx.globalAlpha = 1; ctx.shadowBlur = 0;
  }
  return {
    configurar(t, acento) {
      const nuevoTipo = t.efecto || 'ninguno';
      if (nuevoTipo !== tipo) parts = [];
      tipo = nuevoTipo;
      cantidad = t.efecto_cantidad || 50;
      velocidad = t.efecto_velocidad || 1;
      color = t.efecto_color || (tipo === 'nieve' || tipo === 'estrellas' ? '#ffffff' : acento);
      document.body.classList.toggle('con-efectos', tipo !== 'ninguno');
      this.seguir();
    },
    // Al volver al frente o al restaurar la ventana, continúa
    seguir() { if (!pedido && tipo !== 'ninguno' && ventanaVisible && ventanaConFoco) { ultimo = 0; pedido = requestAnimationFrame(dibujar); } },
  };
})();

// ---------- Iconos propios (Personalización > Tema > Iconos) ----------
// Dónde está cada icono en la interfaz. Se cambia con estilos (no tocando los botones), así
// también sirve para lo que se crea después, como la × de cada pestaña nueva.
const SELECTOR_ICONO = {
  atras: '#btn-atras svg', adelante: '#btn-adelante svg', recargar: '#btn-recargar svg',
  minimizar: '#controles [data-accion="minimizar"] svg', maximizar: '#controles svg.maximizar', restaurar: '#controles svg.restaurar',
  cerrar: '#controles [data-accion="cerrar"] svg', lupa: '#btn-lupa svg', mas: '#btn-mas svg', cerrar_pestana: '.pestana .x svg',
  buscador: '#lupa-buscador', estrella: '#btn-estrella svg', descargas: '#btn-descargas svg', escudo: '#btn-escudo svg',
  menu: '#btn-menu svg', cuenta: '#icono-persona', logo: '#logo-solus',
};
function aplicarIconosPropios() {
  let estilo = document.getElementById('estilo-iconos-propios');
  if (!estilo) {
    estilo = document.createElement('style');
    estilo.id = 'estilo-iconos-propios';
    document.head.appendChild(estilo);
  }
  const propios = config.iconos_propios_activo ? config.iconos_propios || {} : {};
  let css = '';
  for (const [icono, info] of Object.entries(propios)) {
    const sel = SELECTOR_ICONO[icono];
    if (!sel || !info || !/^[a-z_]+\.(svg|png|ico|gif|jpg|webp)$/.test(info.archivo || '')) continue;
    const url = `url("/iconos-propios/${info.archivo}?v=${info.v || 0}")`;
    if (icono === 'logo') { css += `${sel} { content: ${url}; }\n`; continue; }
    // Teñido: la forma del icono, pintada con su color. Si no: la imagen tal cual
    const pintar = info.tenir
      ? `background: currentColor; -webkit-mask: ${url} center / contain no-repeat; mask: ${url} center / contain no-repeat;`
      : `background: ${url} center / contain no-repeat;`;
    css += `${sel} { ${pintar} fill: none !important; stroke: none !important; }\n${sel} > * { display: none; }\n`;
  }
  estilo.textContent = css;
}

// ---------- Fondo global ----------
function aplicarFondo() {
  const f = config.fondo;
  const caja = $('#fondo');
  const ruta = f.activo === false ? '' : f.ruta; // Fondos apagados: solo el degradado
  if (ruta !== fondoActual) {
    fondoActual = ruta;
    caja.innerHTML = '';
    videoFondo = null;
    if (ruta) {
      const src = `/fondo?v=${Date.now()}`;
      if (esVideo(ruta)) {
        videoFondo = Object.assign(document.createElement('video'), {
          src, autoplay: true, loop: true, muted: true, playsInline: true,
        });
        caja.appendChild(videoFondo);
      } else {
        caja.appendChild(Object.assign(document.createElement('img'), { src, draggable: false }));
      }
    }
  }
  const ajuste = { cubrir: 'cover', ajustar: 'contain', centrar: 'none', estirar: 'fill' }[f.ajuste] || 'cover';
  const medio = caja.firstElementChild;
  if (medio) {
    medio.style.objectFit = ajuste;
    medio.style.filter = f.desenfoque > 0 ? `blur(${f.desenfoque}px)` : '';
  }
  caja.classList.toggle('desenfocado', f.desenfoque > 0);
  $('#fondo-velo').style.opacity = f.oscurecer || 0;
  $('#fondo-vineta').style.opacity = f.vineta || 0;
  controlarVideo();
}

// Lo que hay entre tu fondo y la página web cuando las páginas son transparentes
// (solidez menor que 1). De abajo arriba: el color de la propia web, según la solidez;
// el velo negro; y la viñeta. El difuminado afecta a tu fondo, que queda detrás.
function aplicarVeloPagina() {
  const velo = $('#velo-pagina');
  const p = (config && config.paginas) || {};
  const pestana = estado.pestanas.find((x) => x.id === estado.activa);
  const solidez = p.solidez ?? 1;
  const activo = !!(pestana && pestana.url) && solidez < 1 && p.transparencia !== false;
  velo.style.display = activo ? 'block' : 'none';
  if (!activo) return;
  const n = (pestana.fondo || 'rgb(255, 255, 255)').match(/[\d.]+/g) || [255, 255, 255];
  const color = `rgba(${n[0]}, ${n[1]}, ${n[2]}, ${solidez})`;
  const negro = `rgba(0, 0, 0, ${p.velo || 0})`;
  velo.style.backdropFilter = p.desenfoque ? `blur(${p.desenfoque}px)` : 'none';
  velo.style.background =
    `radial-gradient(ellipse at center, transparent 35%, rgba(0, 0, 0, ${0.95 * (p.vineta || 0)}) 100%), ` +
    `linear-gradient(${negro}, ${negro}), linear-gradient(${color}, ${color})`;
}

// El video se pausa solo cuando no se ve, para no gastar de gratis
function controlarVideo() {
  if (!videoFondo || !config) return;
  const pausarPorFoco = config.fondo.pausar_sin_foco && !ventanaConFoco;
  const debePausar = !ventanaVisible || pausarPorFoco || videoFondo.dataset.pausaManual === '1';
  if (debePausar) videoFondo.pause();
  else videoFondo.play().catch(() => {});
}

// ---------- Pestañas ----------
// Animaciones: cada pestaña recuerda cuándo nació y las cerradas dejan un "fantasma"
// que se encoge. Como las pestañas se redibujan a menudo, la animación continúa
// desde donde iba (con un retraso negativo) en vez de empezar de nuevo.
// (Personalización > Tema > Pestañas > Animación: normal, rápida, con rebote o sin animación)
let DURACION_ABRIR = 240;
let DURACION_CERRAR = 200;
let idsConocidos = null; // null = primer dibujo (sin animar al arrancar)
const nacimientos = new Map(); // id → momento en que apareció
let fantasmas = []; // pestañas cerradas que aún se están encogiendo

function animacionesActivas() {
  return !config || (config.tema.animaciones !== false && config.tema.animacion_pestanas !== 'ninguna');
}

// Color propio de cada web (para "Color por web"): siempre el mismo para la misma web
function colorDeWeb(url) {
  let web = '';
  try { web = new URL(url).hostname.replace(/^www\./, ''); } catch { return ''; }
  if (!web) return '';
  let h = 0;
  for (const c of web) h = (h * 31 + c.charCodeAt(0)) % 360;
  return `hsl(${h}, 70%, 55%)`;
}

function dibujarPestanas() {
  const caja = $('#pestanas');
  const ahora = performance.now();
  const animar = animacionesActivas();
  const actuales = new Set(estado.pestanas.map((p) => p.id));

  // Pestañas que desaparecieron: se convierten en fantasmas que se encogen
  if (animar && idsConocidos) {
    const orden = [...caja.querySelectorAll('.pestana[data-id]')];
    orden.forEach((e, i) => {
      const id = Number(e.dataset.id);
      if (!actuales.has(id)) {
        const f = e.cloneNode(true);
        f.removeAttribute('data-id');
        f.classList.remove('abriendo');
        fantasmas.push({ el: f, indice: i, inicio: ahora });
      }
    });
  }
  fantasmas = fantasmas.filter((f) => ahora - f.inicio < DURACION_CERRAR);

  caja.innerHTML = '';
  for (const p of estado.pestanas) {
    const el = document.createElement('div');
    el.className = 'pestana boton' + (p.id === estado.activa ? ' activa' : '') + (p.cargando ? ' cargando' : '') + (p.liberada ? ' liberada' : '');
    el.dataset.id = p.id;
    el.title = nombreBonito(p);
    el.innerHTML = `<span class="punto"></span><span class="titulo"></span>
      <button class="boton x" title="Cerrar (Ctrl+W)"><svg viewBox="0 0 16 16"><path d="M4 4l8 8M12 4l-8 8"/></svg></button>`;
    const c = p.cuenta && cuentas.lista.find((x) => x.id === p.cuenta);
    if (c) {
      const mini = imagenCuenta(c, 'mini');
      mini.title = `Abierta con: ${nombreCuenta(c)}`;
      el.querySelector('.punto').replaceWith(mini);
    }
    el.querySelector('.titulo').textContent = nombreBonito(p);
    if (p.titulo || p.url) el.querySelector('.titulo').dataset.sinTraducir = ''; // El título es de la web: no se traduce
    if (config && config.tema.color_por_web && p.url) {
      const c = colorDeWeb(p.url);
      if (c) { el.classList.add('con-color'); el.style.setProperty('--c-pest', c); }
    }
    el.addEventListener('mousedown', (e) => {
      if (e.button === 0 && !e.target.closest('.x')) enviar('activar', { id: p.id });
    });
    el.addEventListener('auxclick', (e) => { if (e.button === 1) enviar('cerrar', { id: p.id }); });
    el.querySelector('.x').addEventListener('click', () => enviar('cerrar', { id: p.id }));

    // ¿Es nueva? Que se abra con animación
    if (animar && idsConocidos && !idsConocidos.has(p.id) && !nacimientos.has(p.id)) nacimientos.set(p.id, ahora);
    const nacio = nacimientos.get(p.id);
    if (nacio !== undefined) {
      const pasado = ahora - nacio;
      if (pasado < DURACION_ABRIR) {
        el.classList.add('abriendo');
        el.style.animationDelay = `${-pasado}ms`;
      } else {
        nacimientos.delete(p.id);
      }
    }
    caja.appendChild(el);
  }

  // Volvemos a poner los fantasmas donde estaban, siguiendo su animación
  for (const f of fantasmas) {
    f.el.classList.add('cerrando');
    f.el.style.animationDelay = `${-(ahora - f.inicio)}ms`;
    f.el.addEventListener('animationend', () => f.el.remove(), { once: true });
    caja.insertBefore(f.el, caja.children[f.indice] || null);
  }
  idsConocidos = actuales;
}

function actualizarBarra() {
  const p = pestanaActiva();
  if (!editandoDireccion) $('#direccion').value = p && p.url ? p.url : '';
  const hayPagina = !!(p && p.url);
  for (const id of ['#btn-atras', '#btn-adelante', '#btn-recargar']) $(id).disabled = !hayPagina;
  // Escudito: blanco normalmente, de color cuando la página pide algo
  const escudo = $('#btn-escudo');
  const n = p ? p.bloqueados || 0 : 0;
  escudo.classList.toggle('alerta', !!(p && p.alerta));
  escudo.classList.toggle('apagado', !!(config && !config.privacidad.bloqueador));
  escudo.title = p && p.alerta
    ? 'Esta página pide algo: haz clic para ver qué'
    : `Escudo de Solus: ${n} ${n === 1 ? 'cosa bloqueada' : 'cosas bloqueadas'}`;
  document.body.classList.toggle('en-inicio', !hayPagina);
  // Estrella: solo en páginas web; rellena si ya está en tus marcadores
  const estrella = $('#btn-estrella');
  estrella.hidden = !(p && /^https?:/.test(p.url || ''));
  estrella.classList.toggle('marcada', !!(p && p.marcada));
  estrella.title = p && p.marcada ? 'Editar este marcador' : 'Guardar en marcadores';
}

// ---------- Cuentas ----------
function colorDe(texto) {
  let h = 0;
  for (const ch of texto || '?') h = (h * 31 + ch.charCodeAt(0)) % 360;
  return `hsl(${h}, 55%, 40%)`;
}

const NOMBRE_PROVEEDOR = { google: 'Google', microsoft: 'Microsoft' };
// Páginas OFICIALES de inicio de sesión (se pueden cambiar sin compilar)
const LOGIN = {
  google: 'https://accounts.google.com/ServiceLogin?continue=https%3A%2F%2Fmyaccount.google.com%2F',
  microsoft: 'https://login.live.com/',
};
const nombreCuenta = (c) => c.nombre || c.correo || `${NOMBRE_PROVEEDOR[c.proveedor] || ''} (sin sesión iniciada)`;

const LOGO_PROVEEDOR = { google: 'https://www.google.com/favicon.ico', microsoft: 'https://www.microsoft.com/favicon.ico' };

// Foto de la cuenta; sin sesión iniciada, el logo de Google o Microsoft
function imagenCuenta(c, clase = '') {
  if (!c.correo && LOGO_PROVEEDOR[c.proveedor]) {
    const logo = document.createElement('img');
    logo.src = LOGO_PROVEEDOR[c.proveedor];
    logo.className = `${clase} logo-proveedor`;
    logo.alt = NOMBRE_PROVEEDOR[c.proveedor];
    return logo;
  }
  if (c.foto) {
    const img = document.createElement('img');
    img.src = c.foto;
    img.className = clase;
    img.alt = nombreCuenta(c);
    return img;
  }
  const d = document.createElement('div');
  d.className = `inicial ${clase}`;
  d.textContent = nombreCuenta(c).charAt(0).toUpperCase();
  d.style.background = colorDe(nombreCuenta(c));
  return d;
}

function cuentaActiva() {
  const id = cuentas.activa[cuentas.proveedor];
  return cuentas.lista.find((c) => c.id === id);
}

function dibujarCuentas() {
  const activa = cuentaActiva();
  const foto = $('#foto-cuenta');
  const persona = $('#icono-persona');
  // Quitamos lo que se haya puesto antes (inicial o logo), para que no se amontonen
  $('#btn-cuenta').querySelectorAll('.inicial, .logo-proveedor').forEach((e) => e.remove());
  // (un <svg> no entiende ".hidden", por eso se usa el atributo directamente)
  if (activa && activa.foto) {
    foto.src = activa.foto;
    foto.hidden = false;
    persona.setAttribute('hidden', '');
  } else if (activa) {
    foto.hidden = true;
    persona.setAttribute('hidden', '');
    $('#btn-cuenta').appendChild(imagenCuenta(activa));
  } else if (NOMBRE_PROVEEDOR[cuentas.proveedor]) {
    // Elegiste un tipo sin cuenta: se ve su logo, y al pulsarlo vas a iniciar sesión
    foto.hidden = true;
    persona.setAttribute('hidden', '');
    $('#btn-cuenta').appendChild(imagenCuenta({ proveedor: cuentas.proveedor, correo: '' }));
  } else {
    foto.hidden = true;
    persona.removeAttribute('hidden');
  }
  $('#btn-cuenta').title = activa
    ? nombreCuenta(activa)
    : NOMBRE_PROVEEDOR[cuentas.proveedor] ? `${NOMBRE_PROVEEDOR[cuentas.proveedor]} (sin sesión iniciada)` : 'Cuentas';
  // La tira: una cuenta por cada tipo; si aún no tienes de ese tipo, un botón para iniciar sesión
  const tira = $('#tira-cuentas');
  tira.innerHTML = '';
  for (const proveedor of Object.keys(NOMBRE_PROVEEDOR)) {
    const id = (cuentas.activa || {})[proveedor];
    const c = id && cuentas.lista.find((x) => x.id === id);
    const b = document.createElement('button');
    b.className = 'boton' + (c && proveedor === cuentas.proveedor ? ' actual' : '');
    if (c) {
      b.title = `${nombreCuenta(c)} (${NOMBRE_PROVEEDOR[proveedor]})`;
      b.appendChild(imagenCuenta(c));
      b.addEventListener('click', () => { cerrarTira(); enviar('cuentas_activar', { id: c.id }); });
    } else {
      b.title = `${NOMBRE_PROVEEDOR[proveedor]} (sin cuenta todavía)`;
      b.classList.add('agregar');
      if (proveedor === cuentas.proveedor) b.classList.add('actual');
      const img = document.createElement('img');
      img.src = proveedor === 'google' ? 'https://www.google.com/favicon.ico' : 'https://www.microsoft.com/favicon.ico';
      img.onerror = () => { img.replaceWith(Object.assign(document.createElement('span'), { textContent: NOMBRE_PROVEEDOR[proveedor][0] })); };
      b.appendChild(img);
      // En la tira solo se elige el tipo; para iniciar sesión, luego clic en el iconito
      b.addEventListener('click', () => { cerrarTira(); enviar('cuentas_proveedor', { proveedor }); });
    }
    tira.appendChild(b);
  }
  // La barrita siempre está (salvo en ventanas privadas, donde no hay cuentas)
  $('#barrita').hidden = !!cuentas.privada;
  $('#btn-cuenta').hidden = !!cuentas.privada;
}

function cerrarTira() {
  $('#tira-cuentas').classList.remove('abierta');
  $('#barrita').classList.remove('abierta');
}

// ---------- Menús ----------
function abrirMenu(nombre, items, boton, alinearDerecha = false) {
  const r = boton.getBoundingClientRect();
  const ancho = 240; // aproximado; el menú se ajusta solo
  const x = alinearDerecha ? r.right - ancho : r.left;
  enviar('menu', { nombre, items, x, y: r.bottom + 4 });
}

function abrirPanel(nombre, boton, ancho) {
  const r = boton.getBoundingClientRect();
  enviar('panel', { nombre, x: r.right - ancho, y: r.bottom + 6 });
}

function menuFondo(x, y) {
  const f = config.fondo;
  const items = [
    { id: 'cambiar_fondo', texto: 'Cambiar fondo…' },
  ];
  if (f.ruta) items.push({ id: 'quitar_fondo', texto: 'Quitar fondo' });
  items.push({ separador: true });
  for (const [id, texto] of [['cubrir', 'Llenar la ventana'], ['ajustar', 'Ajustar sin recortar'], ['centrar', 'Tamaño original'], ['estirar', 'Estirar']]) {
    items.push({ id: `ajuste_${id}`, texto, marcado: f.ajuste === id });
  }
  if (videoFondo) {
    items.push({ separador: true });
    const pausado = videoFondo.dataset.pausaManual === '1';
    items.push({ id: 'pausar_video', texto: pausado ? 'Reanudar video' : 'Pausar video' });
  }
  enviar('menu', { nombre: 'fondo', items, x, y });
}

function guardarConfig() {
  enviar('guardar_config', { config });
}

// Formulario donde quien prueba Solus deja su opinión. Vacío = la opción no sale en el menú.
const FORMULARIO_OPINIONES = 'https://docs.google.com/forms/d/e/1FAIpQLSdeoPz-nJOgvOLKjHWV9yBXFVGWAk_PlxL7UoCZWQmqjxEspA/viewform';

// Lo que se eligió en un menú emergente
function alElegir(nombre, id) {
  switch (id) {
    case 'nueva_ventana': return enviar('nueva_ventana', { privada: false });
    case 'ventana_privada': return enviar('nueva_ventana', { privada: true });
    case 'cambiar_fondo': return enviar('elegir_fondo');
    case 'quitar_fondo': config.fondo.ruta = ''; return guardarConfig();
    case 'pausar_video':
      if (videoFondo) videoFondo.dataset.pausaManual = videoFondo.dataset.pausaManual === '1' ? '0' : '1';
      return controlarVideo();
    case 'editar_config': return enviar('editar_config');
    case 'restaurar_pestanas': return enviar('restaurar_pestanas');
    case 'actualizaciones': return enviar('actualizaciones');
    case 'liberar_pestanas': return enviar('liberar_pestanas');
    case 'video_flotante': return enviar('video_flotante');
    // Panel lateral a la derecha, justo debajo de la barra
    case 'personalizacion': return enviar('panel', { nombre: 'personalizacion', x: window.innerWidth - 422, y: $('#superior').getBoundingClientRect().height + 6 });
    case 'cookies': return enviar('panel', { nombre: 'cookies', x: window.innerWidth - 422, y: $('#superior').getBoundingClientRect().height + 6 });
    case 'recargar_interfaz': return enviar('recargar_interfaz');
    case 'herramientas': return enviar('herramientas');
    case 'opinion': return enviar('nueva_pestana', { url: FORMULARIO_OPINIONES });
    case 'informacion': return enviar('informacion');
    case 'predeterminado': return enviar('predeterminado');
  }
  if (typeof id === 'string' && id.startsWith('ajuste_')) {
    config.fondo.ajuste = id.slice(7);
    guardarConfig();
  }
}

// ---------- Ventana ----------
function avisarAltoBarra() {
  const alto = Math.ceil($('#superior').getBoundingClientRect().height);
  document.documentElement.style.setProperty('--alto-barra', `${alto}px`);
  enviar('alto_barra', { alto });
}

// ---------- Bienvenida (solo la primera vez) ----------
// 4 pasos: bienvenida, aviso de beta, lo que trae y elegir cómo usarlo.
// En el último NO hay nada elegido: hay que escoger a propósito para poder seguir.
const bienvenida = (() => {
  const caja = $('#bienvenida');
  const pasos = [...caja.querySelectorAll('.bv-paso')];
  const puntos = [...caja.querySelectorAll('.bv-puntos i')];
  const atras = caja.querySelector('.bv-atras'), siguiente = caja.querySelector('.bv-siguiente');
  let paso = 0, modo = null, abierta = false;
  function dibujar() {
    pasos.forEach((p, i) => p.classList.toggle('activo', i === paso));
    puntos.forEach((p, i) => p.classList.toggle('activo', i === paso));
    atras.classList.toggle('oculto', paso === 0);
    const ultimo = paso === pasos.length - 1;
    siguiente.textContent = paso === 0 ? 'Empezar' : ultimo ? 'Empezar a navegar' : 'Siguiente';
    siguiente.disabled = ultimo && !modo;
    caja.querySelectorAll('.bv-opcion').forEach(o => o.classList.toggle('elegida', o.dataset.modo === modo));
  }
  atras.addEventListener('click', () => { if (paso > 0) { paso--; dibujar(); } });
  siguiente.addEventListener('click', () => {
    if (paso < pasos.length - 1) { paso++; dibujar(); return; }
    if (!modo) return;
    caja.hidden = true;
    enviar('bienvenida_lista', { modo });
  });
  caja.querySelectorAll('.bv-opcion').forEach(o => o.addEventListener('click', () => { modo = o.dataset.modo; dibujar(); }));
  const idiomas = Idioma.lista().map(({ codigo, nombre }) => {
    const b = document.createElement('button');
    b.dataset.idioma = codigo;
    b.textContent = nombre;
    caja.querySelector('.bv-idiomas').appendChild(b);
    return b;
  });
  const marcarIdioma = () => idiomas.forEach((b) => b.classList.toggle('on', b.dataset.idioma === Idioma.actual));
  idiomas.forEach((b) => b.addEventListener('click', () => {
    Idioma.poner(b.dataset.idioma);
    marcarIdioma();
    enviar('idioma', { valor: b.dataset.idioma });
  }));
  return {
    revisar(datos) {
      const mostrar = !datos.privada && !(datos.config.bienvenida && datos.config.bienvenida.vista);
      if (mostrar && !abierta) { abierta = true; paso = 0; modo = null; dibujar(); }
      marcarIdioma();
      if (!mostrar) abierta = false;
      caja.hidden = !mostrar;
    },
  };
})();

// ---------- Llamadas que llegan desde Rust ----------
window.navegador = {
  // Versión nueva: lista para instalarse, disponible para descargar, o recién instalada
  actualizacion(a) {
    const b = $('#insignia-version');
    b.hidden = !a;
    if (!a) return;
    const [texto, ayuda] = {
      descargando: [`Descargando Solus ${a.version}…`, 'Se está descargando la versión nueva. Puedes seguir navegando.'],
      lista: [`Solus ${a.version} al cerrar`, 'Se instalará cuando cierres Solus. Clic para ver las novedades.'],
      disponible: [`Solus ${a.version} disponible`, 'Hay una versión nueva. Clic para descargarla.'],
      instalada: [`Solus actualizado a ${a.version}`, 'Clic para ver las novedades.'],
    }[a.tipo];
    b.textContent = texto;
    b.title = ayuda;
  },
  config(datos) {
    config = datos.config;
    Idioma.poner(config.idioma || 'en');
    $('#insignia-privada').hidden = !datos.privada;
    aplicarTema();
    aplicarIconosPropios();
    aplicarVeloPagina();
    aplicarFondo();
    bienvenida.revisar(datos);
  },
  estado(e) {
    estado = e;
    dibujarPestanas();
    actualizarBarra();
    aplicarVeloPagina();
  },
  ventana(v) {
    document.body.classList.toggle('maximizada', v.maximizado);
    $('#btn-max').title = v.maximizado ? 'Restaurar' : 'Maximizar'; // el icono lo cambia el CSS (.maximizada)
    ventanaVisible = !v.minimizado;
    controlarVideo();
    efectos.seguir();
    ecualizador.seguir();
  },
  foco(f) { ventanaConFoco = f; controlarVideo(); efectos.seguir(); },
  // Cómo suena Solus ahora (para el ecualizador de la línea)
  ecualizador(franjas) { ecualizador.llegan(franjas); },
  // Botón de descargas: progreso de las que van y aviso de las que terminaron sin que las vieras
  descargas(d) {
    const b = $('#btn-descargas');
    b.classList.toggle('activa', d.activas > 0);
    b.classList.toggle('sin-total', d.activas > 0 && d.progreso < 0);
    b.classList.toggle('nueva', d.nuevas > 0 && d.activas === 0);
    b.style.setProperty('--progreso', Math.max(0, d.progreso));
    b.title = d.activas > 0
      ? `Descargando ${d.activas === 1 ? '1 archivo' : `${d.activas} archivos`}${d.progreso >= 0 ? ` (${Math.round(d.progreso * 100)} %)` : ''}`
      : d.nuevas > 0 ? 'Descargas: terminó algo nuevo' : 'Descargas';
  },
  // Qué buscador se usa: su logo en el botón y su nombre en el texto de la barra
  buscador(d) {
    const url = d.temporal || d.actual;
    const b = (d.lista || []).find((x) => x.url === url) || { nombre: 'tu buscador', icono: '' };
    const logo = $('#logo-buscador');
    const lupa = $('#lupa-buscador');
    // Logo o lupa, nunca los dos. (Ojo: "hidden" no sirve en dibujos SVG, por eso se usa display)
    const ver = (conLogo) => { logo.style.display = conLogo ? 'block' : 'none'; lupa.style.display = conLogo ? 'none' : ''; };
    logo.onerror = () => ver(false);
    if (b.icono) { logo.src = b.icono; ver(true); } else ver(false);
    const boton = $('#btn-buscador');
    boton.classList.toggle('temporal', !!d.temporal);
    boton.title = d.temporal ? `${b.nombre}, solo para la siguiente búsqueda (clic para cambiar)` : `Buscas con ${b.nombre} (clic para cambiar)`;
    $('#direccion').placeholder = `Busca con ${b.nombre} o escribe una dirección`;
  },
  enfocarBarra() {
    const d = $('#direccion');
    d.focus();
    d.select();
  },
  menuElegido: alElegir,
  abrirLupa() { abrirPanel('lupa', $('#btn-lupa'), 420); },
  cuentas(d) {
    cuentas = d;
    dibujarCuentas();
    dibujarPestanas();
  },
  zoom() {},
};

// ---------- Eventos de la interfaz ----------
$('#btn-mas').addEventListener('click', () => enviar('nueva_pestana'));
$('#insignia-version').addEventListener('click', () => enviar('ver_actualizacion'));
$('#btn-mas').addEventListener('contextmenu', (e) => {
  e.preventDefault();
  abrirMenu('mas', [
    { id: 'nueva_ventana', texto: 'Nueva ventana', atajo: 'Ctrl+N' },
    { id: 'ventana_privada', texto: 'Nueva ventana privada', atajo: 'Ctrl+Shift+N' },
  ], e.currentTarget);
});

$('#btn-menu').addEventListener('click', (e) => {
  e.stopPropagation();
  abrirMenu('principal', [
    { tipo: 'zoom' },
    { separador: true },
    { id: 'personalizacion', texto: 'Personalización' },
    { id: 'cookies', texto: 'Cookies' },
    { separador: true },
    // Opcional, apagado por defecto: al abrir Solus vuelven las pestañas que tenías
    { id: 'restaurar_pestanas', texto: 'Guardar pestañas', interruptor: true, encendido: !!(config && config.sesion && config.sesion.restaurar) },
    // Ahorro de memoria: las pestañas que no miras en 15 min se sueltan (se recargan al volver)
    // Al dejar una pestaña con un video sonando, el video sigue en una ventanita siempre encima
    { id: 'video_flotante', texto: 'Video flotante', interruptor: true, encendido: !(config && config.pestanas && config.pestanas.video_flotante === false) },
    { id: 'liberar_pestanas', texto: 'Liberar pestañas sin usar', interruptor: true, encendido: !(config && config.pestanas && config.pestanas.liberar_minutos === 0) },
    // Versiones nuevas: encendido, se instalan al reabrir Solus; apagado, solo avisa
    { id: 'actualizaciones', texto: 'Actualizar Solus automáticamente', interruptor: true, encendido: !(config && config.actualizaciones && config.actualizaciones.automaticas === false) },
    { separador: true },
    ...(FORMULARIO_OPINIONES ? [{ id: 'opinion', texto: 'Enviar opinión' }] : []),
    { id: 'informacion', texto: 'Información' },
    // Anota Solus en Windows y abre Configuración, donde lo eliges como navegador
    { id: 'predeterminado', texto: 'Hacer Solus predeterminado' },
    { id: 'editar_config', texto: 'Editar configuración (archivo)' },
    { id: 'recargar_interfaz', texto: 'Recargar interfaz', atajo: 'Ctrl+Shift+R' },
    { id: 'herramientas', texto: 'Herramientas de desarrollo' },
  ], e.currentTarget, true);
});

// Descargas: la lista, debajo del botón
$('#btn-descargas').addEventListener('click', (e) => { e.stopPropagation(); abrirPanel('descargas', e.currentTarget, 380); });
// Estrella: guarda la página y abre la ventanita para elegir nombre y carpeta
$('#btn-estrella').addEventListener('click', (e) => {
  e.stopPropagation();
  const r = e.currentTarget.getBoundingClientRect();
  enviar('panel', { nombre: 'marcador', x: r.right - 300, y: r.bottom + 6 });
});
// Botón del buscador: el menú se abre debajo, alineado por la izquierda
$('#btn-buscador').addEventListener('click', (e) => {
  e.stopPropagation();
  const r = e.currentTarget.getBoundingClientRect();
  enviar('panel', { nombre: 'buscador', x: r.left, y: r.bottom + 6 });
});
$('#btn-escudo').addEventListener('click', (e) => { e.stopPropagation(); abrirPanel('escudo', e.currentTarget, 360); });
$('#btn-lupa').addEventListener('click', () => window.navegador.abrirLupa());
// Acceso rápido: basta con pasar el ratón por encima; al sacarlo (y no entrar en la lista), se cierra solo
{
  const b = $('#btn-rapidos');
  const abrir = () => { const r = b.getBoundingClientRect(); enviar('rapidos_abrir', { x: r.right - 280, y: r.bottom + 6 }); };
  b.addEventListener('mouseenter', abrir);
  b.addEventListener('click', abrir);
  b.addEventListener('mouseleave', () => enviar('rapidos_fuera'));
}

// Cuentas: clic = servicios (y desde ahí, con la flechita, tus otras cuentas); barrita = cambiar de tipo
$('#btn-cuenta').addEventListener('click', (e) => { cerrarTira(); abrirPanel('servicios', e.currentTarget, 320); });
$('#barrita').addEventListener('click', () => {
  const abierta = $('#tira-cuentas').classList.toggle('abierta');
  $('#barrita').classList.toggle('abierta', abierta);
});
$('#caja-direccion').addEventListener('mousedown', (e) => {
  if (!e.target.closest('button') && e.target !== $('#direccion')) { e.preventDefault(); $('#direccion').focus(); }
});

$('#btn-flecha').addEventListener('click', (e) => {
  // Tus marcadores, por carpetas (el panel se abre alineado por la izquierda)
  const r = e.currentTarget.getBoundingClientRect();
  enviar('panel', { nombre: 'marcadores', x: r.left, y: r.bottom + 6 });
});

$('#btn-atras').addEventListener('click', () => enviar('atras'));
$('#btn-adelante').addEventListener('click', () => enviar('adelante'));
$('#btn-recargar').addEventListener('click', () => enviar('recargar'));

for (const b of document.querySelectorAll('#controles .control')) {
  b.addEventListener('click', () => enviar('ventana', { accion: b.dataset.accion }));
}

// Arrastrar la ventana desde la zona vacía; doble clic para maximizar
for (const zona of [$('#arrastre'), $('#fila-pestanas')]) {
  zona.addEventListener('mousedown', (e) => {
    if (e.button === 0 && e.target === zona && e.detail === 1) enviar('ventana', { accion: 'arrastrar' });
  });
  zona.addEventListener('dblclick', (e) => {
    if (e.target === zona) enviar('ventana', { accion: 'maximizar' });
  });
}

for (const b of document.querySelectorAll('.borde')) {
  b.addEventListener('mousedown', (e) => {
    if (e.button === 0) enviar('redimensionar', { dir: b.dataset.dir });
  });
}

// Barra de direcciones
const dir = $('#direccion');
dir.addEventListener('focus', () => { editandoDireccion = true; setTimeout(() => dir.select(), 0); });
dir.addEventListener('blur', () => { editandoDireccion = false; actualizarBarra(); });
dir.addEventListener('keydown', (e) => {
  if (e.key === 'Enter' && dir.value.trim()) {
    enviar('navegar', { texto: dir.value });
    editandoDireccion = false;
    dir.blur();
  } else if (e.key === 'Escape') {
    editandoDireccion = false;
    actualizarBarra();
    dir.select();
  }
});

// Clic derecho: en la zona del fondo abre el menú del fondo; en el resto, nada
document.addEventListener('contextmenu', (e) => {
  e.preventDefault();
  const sobreSuperior = e.target.closest('#superior');
  const p = pestanaActiva();
  if (!sobreSuperior && !(p && p.url)) menuFondo(e.clientX, e.clientY);
});

// Atajos de teclado (cuando el foco está en la interfaz)
document.addEventListener('keydown', (e) => {
  const k = e.key.toLowerCase();
  let accion = null;
  if (e.ctrlKey && !e.altKey) {
    if (k === 't') accion = () => enviar('nueva_pestana');
    else if (k === 'w') accion = () => enviar('cerrar', { id: estado.activa });
    else if (k === 'l') accion = () => window.navegador.enfocarBarra();
    else if (k === 'tab') accion = () => enviar(e.shiftKey ? 'anterior' : 'siguiente');
    else if (k === 'n') accion = () => enviar('nueva_ventana', { privada: e.shiftKey });
    else if (k === 'r' && e.shiftKey) accion = () => enviar('recargar_interfaz');
    else if (k === 'h') accion = () => window.navegador.abrirLupa();
  } else if (e.altKey && !e.ctrlKey && /^[1-9]$/.test(k)) accion = () => enviar('rapido', { n: Number(k) });
  else if (e.altKey && k === 'arrowleft') accion = () => enviar('atras');
  else if (e.altKey && k === 'arrowright') accion = () => enviar('adelante');
  else if (k === 'f5') accion = () => enviar('recargar');
  if (accion) { e.preventDefault(); accion(); }
});

new ResizeObserver(avisarAltoBarra).observe($('#superior'));
avisarAltoBarra();
enviar('listo');
