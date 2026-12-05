// =====================================================================
//  OCULTAR TU PC A LAS WEBS (contra la "huella digital")
//  Este script entra en cada página ANTES que el código de la web.
//  - VALORES: la web recibe componentes inventados (procesador, memoria,
//    tarjeta gráfica, disco, batería, red) en vez de los de tu PC.
//  - RUIDO: lo que tu PC dibuja o calcula con sonido lleva una alteración
//    imperceptible, para que no sirva como firma.
//  Los componentes inventados cambian en cada sesión de Solus y son
//  distintos para cada web (misma web + misma sesión = mismos valores,
//  para que la página no note cambios raros mientras la usas).
//  También entra en los "trabajadores" (código en segundo plano de la web):
//  ahí lo mete motor::ocultar_en_trabajadores, por eso se usa `self` y no `window`.
//  Rust rellena las cinco palabras entre guiones bajos.
// =====================================================================
(function () {
  'use strict';
  var SEMILLA = '__SEMILLA__', VALORES = __VALORES__, RUIDO = __RUIDO__, EXENTOS = __EXENTOS__;
  var ARRIBA = "__ARRIBA__"; // Dirección de la pestaña; solo viene rellena en los trabajadores
  if (!VALORES && !RUIDO) return;

  // --- ¿En qué web estamos? (la de la pestaña, aunque este código corra en un marco de otra web) ---
  var host = '';
  try {
    // (en un trabajador recién creado `location` aún no existe: tocarla tumba la pestaña)
    var arriba = ARRIBA ? null : location.ancestorOrigins;
    host = ARRIBA ? new URL(ARRIBA).hostname
      : arriba && arriba.length ? new URL(arriba[arriba.length - 1]).hostname : location.hostname;
  } catch (e) { host = ARRIBA ? '' : location.hostname || ''; }
  var partes = host.split('.');
  var compuesto = partes.length > 2 && partes[partes.length - 1].length === 2 &&
    ['co', 'com', 'org', 'net', 'gob', 'gov', 'edu', 'ac'].indexOf(partes[partes.length - 2]) >= 0;
  var sitio = /^[\d.]+$/.test(host) ? host : partes.slice(compuesto ? -3 : -2).join('.');
  // Donde desactivaste el escudo "siempre", tampoco se toca nada
  for (var i = 0; i < EXENTOS.length; i++) {
    if (sitio === EXENTOS[i] || host === EXENTOS[i]) return;
  }

  // --- Azar repetible: misma sesión + misma web = mismos números ---
  function resumen(s) {
    var h = 1779033703 ^ s.length;
    for (var i = 0; i < s.length; i++) {
      h = Math.imul(h ^ s.charCodeAt(i), 3432918353);
      h = (h << 13) | (h >>> 19);
    }
    h = Math.imul(h ^ (h >>> 16), 2246822507);
    h = Math.imul(h ^ (h >>> 13), 3266489909);
    return (h ^ (h >>> 16)) >>> 0;
  }
  function azar(a) {
    return function () {
      a |= 0; a = (a + 0x6D2B79F5) | 0;
      var t = Math.imul(a ^ (a >>> 15), 1 | a);
      t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
      return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
    };
  }

  // --- Que las funciones cambiadas sigan pareciendo las originales del navegador ---
  var originales = new WeakMap();
  var aTexto = Function.prototype.toString;
  function disfrazar(nueva, original) {
    try { originales.set(nueva, aTexto.call(original)); } catch (e) {}
    return nueva;
  }
  var nuevoATexto = function toString() {
    return originales.has(this) ? originales.get(this) : aTexto.call(this);
  };
  originales.set(nuevoATexto, aTexto.call(aTexto));
  try { Function.prototype.toString = nuevoATexto; } catch (e) {}

  // Cambia lo que devuelve una propiedad del navegador (por ejemplo, el número de núcleos)
  function fijar(proto, prop, valor) {
    try {
      var d = Object.getOwnPropertyDescriptor(proto, prop);
      if (!d || !d.get) return;
      Object.defineProperty(proto, prop, {
        get: disfrazar(function () { return valor; }, d.get),
        set: d.set, enumerable: d.enumerable, configurable: true,
      });
    } catch (e) {}
  }

  // =================================================================
  //  VALORES: componentes inventados
  // =================================================================
  if (VALORES) {
    var FIJO = SEMILLA === '0'; // Sin aleatoriedad: siempre el mismo PC "común"
    var r = azar(resumen(SEMILLA + '|' + sitio + '|pc'));
    var elegir = function (lista, comun) { return FIJO ? lista[comun] : lista[Math.floor(r() * lista.length)]; };
    var GRAFICAS = [
      ['Intel', 'Intel(R) UHD Graphics 620'], ['Intel', 'Intel(R) UHD Graphics 630'],
      ['Intel', 'Intel(R) Iris(R) Xe Graphics'], ['NVIDIA', 'NVIDIA GeForce GTX 1050 Ti'],
      ['NVIDIA', 'NVIDIA GeForce GTX 1650'], ['NVIDIA', 'NVIDIA GeForce GTX 1660 SUPER'],
      ['NVIDIA', 'NVIDIA GeForce RTX 2060'], ['NVIDIA', 'NVIDIA GeForce RTX 3060'],
      ['AMD', 'AMD Radeon RX 580 2048SP'], ['AMD', 'AMD Radeon(TM) Graphics'], ['AMD', 'AMD Radeon RX 6600'],
    ];
    var grafica = elegir(GRAFICAS, 0);
    var nucleos = elegir([4, 6, 8, 12, 16], 2);
    // La memoria acompaña al procesador, para que el PC inventado sea creíble
    var memoria = elegir(nucleos <= 4 ? [4, 8] : [8, 16], 0);
    var disco = Math.floor(elegir([128, 256, 512, 1024], 1) * 1073741824 * 0.6);

    // Procesador y memoria
    var Nav = (self.Navigator || self.WorkerNavigator).prototype;
    fijar(Nav, 'hardwareConcurrency', nucleos);
    fijar(Nav, 'deviceMemory', memoria);

    // Tarjeta gráfica (WebGL): marca y modelo
    var marca = 'Google Inc. (' + grafica[0] + ')';
    var modelo = 'ANGLE (' + grafica[0] + ', ' + grafica[1] + ' Direct3D11 vs_5_0 ps_5_0, D3D11)';
    [self.WebGLRenderingContext, self.WebGL2RenderingContext].forEach(function (C) {
      if (!C) return;
      var original = C.prototype.getParameter;
      C.prototype.getParameter = disfrazar(function (p) {
        if (p === 37445) return marca;
        if (p === 37446) return modelo;
        return original.apply(this, arguments);
      }, original);
    });
    // Tarjeta gráfica (WebGPU)
    if (self.GPUAdapterInfo) {
      fijar(GPUAdapterInfo.prototype, 'vendor', grafica[0].toLowerCase());
      fijar(GPUAdapterInfo.prototype, 'architecture', '');
      fijar(GPUAdapterInfo.prototype, 'device', '');
      fijar(GPUAdapterInfo.prototype, 'description', '');
    }

    // Pantalla: una resolución COMÚN en vez de la tuya (la más habitual que sea igual o mayor,
    // para que la ventana nunca parezca más grande que la pantalla). Colores: los de casi todos.
    if (self.Screen && self.screen) {
      var COMUNES = [[1366, 768], [1536, 864], [1920, 1080], [2560, 1440], [3840, 2160]];
      var real = [screen.width, screen.height];
      var comun = COMUNES[COMUNES.length - 1];
      for (var c = 0; c < COMUNES.length; c++) {
        if (COMUNES[c][0] >= real[0] && COMUNES[c][1] >= real[1]) { comun = COMUNES[c]; break; }
      }
      var Pant = Screen.prototype;
      fijar(Pant, 'width', comun[0]);
      fijar(Pant, 'height', comun[1]);
      fijar(Pant, 'availWidth', comun[0]);
      fijar(Pant, 'availHeight', comun[1] - 40); // Lo que deja la barra de tareas de Windows
      fijar(Pant, 'availLeft', 0);
      fijar(Pant, 'availTop', 0);
      fijar(Pant, 'colorDepth', 24);
      fijar(Pant, 'pixelDepth', 24);
    }

    // Disco: el espacio que el navegador dice tener disponible
    if (self.StorageManager && StorageManager.prototype.estimate) {
      var estimar = StorageManager.prototype.estimate;
      StorageManager.prototype.estimate = disfrazar(function () {
        return estimar.apply(this, arguments).then(function (e) {
          return { quota: disco, usage: e.usage, usageDetails: e.usageDetails };
        });
      }, estimar);
    }

    // Batería: siempre "enchufado y al 100 %"
    if (self.BatteryManager) {
      fijar(BatteryManager.prototype, 'charging', true);
      fijar(BatteryManager.prototype, 'level', 1);
      fijar(BatteryManager.prototype, 'chargingTime', 0);
      fijar(BatteryManager.prototype, 'dischargingTime', Infinity);
    }

    // Red: una conexión normal y corriente
    if (self.NetworkInformation) {
      fijar(NetworkInformation.prototype, 'effectiveType', '4g');
      fijar(NetworkInformation.prototype, 'downlink', 10);
      fijar(NetworkInformation.prototype, 'rtt', 50);
      fijar(NetworkInformation.prototype, 'saveData', false);
    }
  }

  // =================================================================
  //  RUIDO: lo que tu PC dibuja y calcula con sonido
  // =================================================================
  if (RUIDO) {
    var semillaRuido = resumen(SEMILLA + '|' + sitio + '|ruido');

    // Cambia en 1 (de 255) el color de unos pocos puntos: invisible, pero la "firma" ya no es la tuya
    var ensuciar = function (datos) {
      var puntos = datos.length >>> 2;
      if (!puntos) return;
      var r = azar(semillaRuido ^ datos.length);
      var veces = Math.min(48, puntos);
      for (var i = 0; i < veces; i++) {
        var p = Math.floor(r() * puntos) * 4;
        if (datos[p + 3] === 0) continue; // Los puntos transparentes se dejan como están
        var canal = p + Math.floor(r() * 3);
        datos[canal] = datos[canal] ^ 1;
      }
    };

    // Dibujo en 2D (canvas), en pantalla y fuera de ella
    var leerFuera = self.OffscreenCanvasRenderingContext2D && OffscreenCanvasRenderingContext2D.prototype.getImageData;
    [self.CanvasRenderingContext2D, self.OffscreenCanvasRenderingContext2D].forEach(function (C) {
      if (!C) return;
      var leer = C.prototype.getImageData;
      C.prototype.getImageData = disfrazar(function () {
        var imagen = leer.apply(this, arguments);
        try { ensuciar(imagen.data); } catch (e) {}
        return imagen;
      }, leer);
    });

    // Al exportar el dibujo como imagen, se exporta una copia con el ruido
    var copiaConRuido = function (lienzo, mismoTipo) {
      var copia;
      if (mismoTipo || !self.document) copia = new OffscreenCanvas(lienzo.width, lienzo.height);
      else { copia = document.createElement('canvas'); copia.width = lienzo.width; copia.height = lienzo.height; }
      var ctx = copia.getContext('2d');
      ctx.drawImage(lienzo, 0, 0);
      var leer = copia instanceof OffscreenCanvas ? leerFuera : ctx.getImageData;
      // (en pantalla, ctx.getImageData ya mete el ruido por sí sola)
      var imagen = leer.call(ctx, 0, 0, copia.width, copia.height);
      if (leer === leerFuera) ensuciar(imagen.data);
      ctx.putImageData(imagen, 0, 0);
      return copia;
    };
    [[self.HTMLCanvasElement, 'toDataURL'], [self.HTMLCanvasElement, 'toBlob'], [self.OffscreenCanvas, 'convertToBlob']].forEach(function (par) {
      var C = par[0], metodo = par[1];
      var original = C && C.prototype[metodo];
      if (!original) return;
      C.prototype[metodo] = disfrazar(function () {
        var lienzo = this;
        try {
          if (this.width && this.height && this.width * this.height <= 4000000) lienzo = copiaConRuido(this, metodo === 'convertToBlob');
        } catch (e) { lienzo = this; }
        return original.apply(lienzo, arguments);
      }, original);
    });

    // Dibujo en 3D (WebGL): lo que la web lee de vuelta de la tarjeta gráfica
    [self.WebGLRenderingContext, self.WebGL2RenderingContext].forEach(function (C) {
      if (!C) return;
      var original = C.prototype.readPixels;
      C.prototype.readPixels = disfrazar(function () {
        var resultado = original.apply(this, arguments);
        try {
          var destino = arguments[6];
          if (destino && destino.length && destino.BYTES_PER_ELEMENT === 1) ensuciar(destino);
        } catch (e) {}
        return resultado;
      }, original);
    });

    // Sonido: una variación inaudible (una diezmillonésima) en lo que la web lee del audio
    var AB = self.AudioBuffer;
    if (AB) {
      var tocados = new WeakMap();
      var leerCanal = AB.prototype.getChannelData;
      AB.prototype.getChannelData = disfrazar(function (canal) {
        var datos = leerCanal.apply(this, arguments);
        try {
          var hechos = tocados.get(this) || {};
          if (!hechos[canal]) {
            hechos[canal] = 1;
            tocados.set(this, hechos);
            var r = azar(semillaRuido ^ (canal + 1));
            for (var i = 0; i < datos.length; i += 97) datos[i] += (r() - 0.5) * 1e-7;
          }
        } catch (e) {}
        return datos;
      }, leerCanal);
      var copiarCanal = AB.prototype.copyFromChannel;
      if (copiarCanal) {
        AB.prototype.copyFromChannel = disfrazar(function (destino, canal) {
          var resultado = copiarCanal.apply(this, arguments);
          try {
            var r = azar(semillaRuido ^ ((canal || 0) + 1));
            for (var i = 0; i < destino.length; i += 97) destino[i] += (r() - 0.5) * 1e-7;
          } catch (e) {}
          return resultado;
        }, copiarCanal);
      }
    }
  }
})();
