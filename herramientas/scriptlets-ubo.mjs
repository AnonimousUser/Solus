// Convierte los "scriptlets" de uBlock Origin en recursos para el motor de bloqueo de Solus
// (adblock-rust, el de Brave). El resultado es el mismo que arma Brave al empaquetar su bloqueador
// (brave-core-crx-packager, lib/adBlockRustUtils.js), pero SIN ejecutar el código de uBlock:
// se leen sus archivos como texto y se sacan las funciones y sus dependencias.
//
// Uso:  node herramientas/scriptlets-ubo.mjs <carpeta uBlock/src/js/resources> recursos/scriptlets-ubo.json
// Rehacerlo de vez en cuando con la última versión de uBlock Origin (sus listas ya se actualizan solas).
// Licencia: los scriptlets son de uBlock Origin (GPLv3, https://github.com/gorhill/uBlock).
import fs from 'fs';
import path from 'path';

const [carpeta, salida] = process.argv.slice(2);
if (!carpeta || !salida) {
  console.error('Uso: node scriptlets-ubo.mjs <carpeta resources de uBlock> <salida.json>');
  process.exit(1);
}
const archivos = fs.readdirSync(carpeta).filter((f) => f.endsWith('.js'));
const textos = Object.fromEntries(archivos.map((f) => [f, fs.readFileSync(path.join(carpeta, f), 'utf8')]));
// Ayudantes que uBlock trae de la carpeta de arriba (src/js)
for (const f of ['arglist-parser.js', 'jsonpath.js', 'urlskip.js']) {
  const ruta = path.join(carpeta, '..', f);
  if (fs.existsSync(ruta)) textos['../' + f] = fs.readFileSync(ruta, 'utf8');
}

// Busca el final de un bloque que empieza en `i` (con '{', '(' o '['), saltando textos, comentarios y regex
function cierre(t, i) {
  const pila = [];
  let previo = '';
  for (let k = i; k < t.length; k++) {
    const c = t[k];
    if (c === '/' && t[k + 1] === '/') { k = t.indexOf('\n', k); if (k < 0) return -1; continue; }
    if (c === '/' && t[k + 1] === '*') { k = t.indexOf('*/', k + 2) + 1; continue; }
    if (c === '"' || c === "'") {
      for (k++; k < t.length && t[k] !== c; k++) if (t[k] === '\\') k++;
      previo = 'x'; continue;
    }
    if (c === '`') {
      for (k++; k < t.length && t[k] !== '`'; k++) {
        if (t[k] === '\\') { k++; continue; }
        if (t[k] === '$' && t[k + 1] === '{') { k = cierre(t, k + 1); }
      }
      previo = 'x'; continue;
    }
    if (c === '/' && (previo === '' || '(,=:[!&|?{};+-*%<>~^'.includes(previo) || /\b(return|typeof|case|in|of)$/.test(t.slice(Math.max(0, k - 8), k).trimEnd()))) {
      let enClase = false;
      for (k++; k < t.length; k++) {
        if (t[k] === '\\') { k++; continue; }
        if (t[k] === '[') enClase = true;
        else if (t[k] === ']') enClase = false;
        else if (t[k] === '/' && !enClase) break;
      }
      while (/[a-z]/i.test(t[k + 1])) k++;
      previo = 'x'; continue;
    }
    if ('{(['.includes(c)) pila.push(c);
    else if ('})]'.includes(c)) { pila.pop(); if (!pila.length) return k; }
    if (!/\s/.test(c)) previo = c;
  }
  return -1;
}

// Todas las funciones con nombre de primer nivel: nombre → código
const funciones = {};
for (const t of Object.values(textos)) {
  for (const m of t.matchAll(/^(?:export\s+)?((?:async\s+)?function\s+([A-Za-z0-9_$]+)\s*\(|class\s+([A-Za-z0-9_$]+)\s*\{)/gm)) {
    const inicio = m.index + m[0].indexOf(m[1]);
    const llave = m[3] ? t.indexOf('{', inicio) : t.indexOf('{', cierre(t, t.indexOf('(', inicio)));
    const fin = cierre(t, llave);
    if (fin > 0) funciones[m[2] || m[3]] = t.slice(inicio, fin + 1);
  }
}

// Los datos de cada scriptlet: registerScriptlet(fn, {...}) y builtinScriptlets.push({...})
const valor = (obj, clave) => { const m = obj.match(new RegExp(`\\b${clave}\\s*:\\s*'([^']*)'`)); return m && m[1]; };
const lista = (obj, clave) => {
  const m = obj.match(new RegExp(`\\b${clave}\\s*:\\s*\\[([^\\]]*)\\]`));
  return m ? m[1].split(',').map((x) => x.trim()).filter(Boolean) : [];
};
const registros = [];
for (const t of Object.values(textos)) {
  for (const m of t.matchAll(/registerScriptlet\(\s*([A-Za-z0-9_$]+)\s*,\s*\{/g)) {
    const llave = t.indexOf('{', m.index);
    registros.push({ fn: m[1], obj: t.slice(llave, cierre(t, llave) + 1) });
  }
  for (const m of t.matchAll(/builtinScriptlets\.push\(\s*\{/g)) {
    const llave = t.indexOf('{', m.index);
    const obj = t.slice(llave, cierre(t, llave) + 1);
    const fn = obj.match(/\bfn\s*:\s*([A-Za-z0-9_$]+)/);
    if (fn) registros.push({ fn: fn[1], obj });
  }
}
const nombreDe = Object.fromEntries(registros.map((r) => [r.fn, valor(r.obj, 'name')]));
const recursos = [];
const problemas = [];
for (const r of registros) {
  const nombre = valor(r.obj, 'name');
  const codigo = funciones[r.fn];
  if (!nombre || !codigo) { problemas.push(`sin ${!nombre ? 'nombre' : 'función'}: ${r.fn}`); continue; }
  const dependencias = lista(r.obj, 'dependencies').map((d) => {
    if (/^'.*'$/.test(d)) return d.slice(1, -1);
    if (!nombreDe[d]) problemas.push(`${nombre}: dependencia desconocida ${d}`);
    return nombreDe[d];
  }).filter(Boolean);
  recursos.push({
    name: nombre,
    aliases: lista(r.obj, 'aliases').map((a) => a.replace(/^'|'$/g, '')),
    kind: { mime: 'application/javascript' },
    content: Buffer.from(codigo).toString('base64'),
    dependencies: dependencias,
  });
}
// Comprobación: todas las funciones juntas deben ser JavaScript válido (se compila aparte, no se ejecuta)
fs.writeFileSync(salida + '.comprobar.js', recursos.map((r) => Buffer.from(r.content, 'base64').toString()).join('\n;\n'));
fs.writeFileSync(salida, JSON.stringify(recursos));
console.log(`${recursos.length} scriptlets → ${salida}`);
if (problemas.length) console.log('Problemas:\n  ' + problemas.join('\n  '));
