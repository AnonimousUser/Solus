// =====================================================================
//  IDIOMA DE SOLUS
//  Solus está escrito en español. Este archivo cambia sus textos al idioma elegido
//  (por defecto, inglés) justo cuando aparecen en pantalla: menús, paneles, botones y avisos.
//  - Ligero: solo actúa cuando cambia algo en pantalla, y busca en un diccionario (sin internet).
//  - Cada idioma (menos inglés y español) vive en su archivo idioma-xx.js y SOLO se carga si lo eliges.
//    Esos archivos traen las traducciones EN EL MISMO ORDEN que el bloque EN de aquí.
//    ¡Textos nuevos, siempre AL FINAL del bloque EN! (si no, se descolocarían las traducciones)
//  - Los nombres propios (Gmail, Consolas, YouTube...) no se tocan.
// =====================================================================
(function () {
  'use strict';

  // ---------- Inglés ----------
  const EN = {
    // Ventana y barra
    'Minimizar': 'Minimize', 'Maximizar': 'Maximize', 'Restaurar': 'Restore', 'Cerrar': 'Close',
    'Cerrar Solus': 'Close Solus', 'Nueva pestaña': 'New tab', 'Nueva pestaña (+)': 'New tab (+)',
    'Cerrar pestaña (×)': 'Close tab (×)', 'Cerrar (Ctrl+W)': 'Close (Ctrl+W)', 'Cerrar (Esc)': 'Close (Esc)',
    'Atrás': 'Back', 'Adelante': 'Forward', 'Atrás (Alt+←)': 'Back (Alt+←)', 'Adelante (Alt+→)': 'Forward (Alt+→)',
    'Recargar': 'Reload', 'Recargar (F5)': 'Reload (F5)', 'Marcadores': 'Bookmarks', 'Menú': 'Menu', 'Menú (⋯)': 'Menu (⋯)',
    'Pestañas e historial (Ctrl+H)': 'Tabs and history (Ctrl+H)', 'Escudo de Solus': 'Solus Shield', 'Cuentas': 'Accounts',
    'Cuenta': 'Account', 'Cambiar de tipo de cuenta': 'Switch account type', 'Privada': 'Private',
    'Busca con DuckDuckGo o escribe una dirección': 'Search with DuckDuckGo or type an address',
    'Buscar una web': 'Search the web', 'Guardar en marcadores': 'Add to bookmarks', 'Descargas': 'Downloads',
    'Cambiar de buscador': 'Change search engine', 'Esta página pide algo: haz clic para ver qué': 'This page is asking for something: click to see what',
    'Logo de Solus': 'Solus logo', 'Logo de Solus (marcadores)': 'Solus logo (bookmarks)',
    'Descargas: terminó algo nuevo': 'Downloads: something new finished',

    // Menú ⋯
    'Zoom': 'Zoom', 'Personalización': 'Customization', 'Cookies': 'Cookies', 'Guardar pestañas': 'Save tabs',
    'Información': 'About', 'Editar configuración (archivo)': 'Edit settings (file)', 'Recargar interfaz': 'Reload interface',
    'Herramientas de desarrollo': 'Developer tools', 'Nueva ventana': 'New window', 'Nueva ventana privada': 'New private window',
    'Cambiar fondo…': 'Change wallpaper…', 'Quitar fondo': 'Remove wallpaper', 'Pausar video': 'Pause video', 'Reanudar video': 'Resume video',
    'Llenar la ventana': 'Fill the window', 'Ajustar sin recortar': 'Fit without cropping', 'Tamaño original': 'Original size', 'Estirar': 'Stretch',

    // Bienvenida
    'Bienvenido a Solus': 'Welcome to Solus',
    'Un navegador ligero, privado y hecho para que se vea como tú quieras.': 'A lightweight, private browser made to look the way you want.',
    'Antes de empezar, te contamos un par de cosas y eliges cómo quieres usarlo. Es solo un momento.': 'Before you start, here are a couple of things, and then you choose how you want to use it. It only takes a moment.',
    'Esta es una versión de prueba': 'This is a test version',
    'Solus está en': 'Solus is in', 'beta': 'beta', ': todavía tiene': ': it still has', 'fallos': 'bugs',
    'y cosas a medio pulir. Puede que alguna web no se vea bien o que algo se cierre de golpe. Si te pasa, cuéntaselo a quien te lo pasó: así se arregla para todos.': 'and rough edges. Some websites may not look right or something may suddenly close. If that happens, tell whoever shared it with you: that way it gets fixed for everyone.',
    'El autor de Solus es': 'The author of Solus is', 'anónimo': 'anonymous',
    '. No hay empresa detrás, ni publicidad, ni se recoge nada de lo que haces.': '. There is no company behind it, no ads, and nothing you do is collected.',
    'Solus se ha programado con': 'Solus was built with', ', la herramienta de programación de Anthropic.': ', the coding tool by Anthropic.',
    'Lo que trae Solus': 'What Solus includes', 'Escudo': 'Shield',
    'Bloquea anuncios, rastreadores y avisos molestos de cookies.': 'Blocks ads, trackers and annoying cookie banners.',
    'Webs peligrosas': 'Dangerous sites',
    'Te avisa antes de entrar en estafas, phishing o virus. Se comprueba en tu PC: nadie sabe qué visitas.': 'Warns you before you enter scams, phishing or malware. It is checked on your PC: nobody knows what you visit.',
    'Huella oculta': 'Hidden fingerprint',
    'Las webs ven un PC inventado, no el tuyo, y siempre se intenta la versión segura (https).': 'Websites see a made-up PC, not yours, and the secure version (https) is always tried.',
    'Cambia entre tus cuentas de Google y Microsoft desde la tira de arriba.': 'Switch between your Google and Microsoft accounts from the strip at the top.',
    'A tu gusto': 'Your way',
    'Fondos (imágenes, GIF o video), colores, línea, iconos, efectos y páginas transparentes.': 'Wallpapers (images, GIFs or video), colors, line, icons, effects and transparent pages.',
    'Lo de siempre': 'The essentials',
    'Marcadores, descargas, historial y pestañas guardadas, todo cifrado y solo en tu PC.': 'Bookmarks, downloads, history and saved tabs, all encrypted and only on your PC.',
    '¿Cómo quieres usar Solus?': 'How do you want to use Solus?',
    'Elige una. Las dos traen todas las protecciones; cambia lo que Solus recuerda.': 'Pick one. Both include every protection; what changes is what Solus remembers.',
    'Protección máxima': 'Maximum protection', 'Todas las protecciones activas desde el inicio.': 'Every protection on from the start.',
    'Sin historial': 'No history', 'Las cookies se borran al cerrar': 'Cookies are deleted on close', 'No guarda tus pestañas': 'Your tabs are not saved',
    'Tendrás que iniciar sesión en tus cuentas cada vez que abras Solus.': 'You will have to sign in to your accounts every time you open Solus.',
    'Comodidad y protección': 'Comfort and protection', 'Las mismas protecciones, pero Solus te recuerda.': 'The same protections, but Solus remembers you.',
    'Guarda tu historial': 'Keeps your history', 'Conserva tus cookies y sesiones': 'Keeps your cookies and sessions', 'Vuelven tus pestañas al abrir': 'Your tabs come back when you open it',
    'Todo se guarda cifrado y solo en tu PC.': 'Everything is stored encrypted and only on your PC.',
    'Podrás cambiarlo cuando quieras desde el escudo y el menú ⋯.': 'You can change this anytime from the shield and the ⋯ menu.',
    'Empezar': 'Start', 'Siguiente': 'Next', 'Empezar a navegar': 'Start browsing', 'BETA': 'BETA',

    // Lupa
    'Buscar en pestañas e historial': 'Search tabs and history', 'Pestañas abiertas': 'Open tabs', 'Cerradas hace poco': 'Recently closed',
    'Historial': 'History', 'Borrar todo el historial': 'Clear all history', '¿Seguro? Haz clic otra vez para borrarlo todo': 'Sure? Click again to clear everything',
    'No encontré nada con eso.': 'Nothing found.', 'Todavía no hay nada por aquí.': 'Nothing here yet.',

    // Escudo
    'Aviso del escudo': 'Shield alert', 'Esta página pide': 'This page is asking to', 'Rastreadores y anuncios bloqueados (§)': 'Trackers and ads blocked (§)',
    'Nada bloqueado en esta página. Todo tranquilo.': 'Nothing blocked on this page. All quiet.',
    'Desactivar el escudo en este sitio': 'Turn off the shield on this site', 'Volver a proteger este sitio': 'Protect this site again',
    'El escudo está apagado en tu configuración.': 'The shield is off in your settings.', 'El escudo está desactivado en este sitio.': 'The shield is off on this site.',
    'Al permitir algo, la página se recarga. Nada se concede solo.': 'Allowing something reloads the page. Nothing is granted on its own.',
    'Parece necesario para la página': 'Looks necessary for the page', 'Solo esta vez': 'Just this once', 'Siempre aquí': 'Always here',
    'Negado por ahora': 'Denied for now', 'Reactivar': 'Re-enable',
    'Protección contra webs peligrosas': 'Protection against dangerous sites',
    'Antes de entrar en una web de estafa, phishing o virus, Solus te avisa. Se comprueba en tu PC: nadie sabe qué visitas. §': 'Before you enter a scam, phishing or malware site, Solus warns you. It is checked on your PC: nobody knows what you visit. §',
    'Solus no te avisará si entras en una web de estafa o con virus.': 'Solus will not warn you if you enter a scam or malware site.',
    'La lista se está descargando…': 'The list is downloading…',
    'Quitar molestias': 'Remove annoyances',
    'Quita avisos de cookies, botones y widgets de redes sociales, ventanas de boletines, avisos de notificaciones y chats. Las páginas cargan menos y son más privadas.': 'Removes cookie banners, social media buttons and widgets, newsletter pop-ups, notification prompts and chats. Pages load less and are more private.',
    'Las webs muestran sus avisos de cookies, widgets de redes sociales y ventanas emergentes.': 'Websites show their cookie banners, social widgets and pop-ups.',
    'Protección de rastreo estricta': 'Strict tracking protection',
    'El motor frena casi todos los rastreadores en todas las webs. Si una página se rompe, prueba a apagarlo.': 'The engine stops almost every tracker on every site. If a page breaks, try turning it off.',
    'Nivel equilibrado: el motor es más permisivo con las webs que usas a menudo.': 'Balanced level: the engine is more lenient with sites you use often.',
    'Inventar los componentes de mi PC': 'Make up my PC components',
    'Las webs reciben un procesador, memoria, tarjeta gráfica y disco inventados, distintos en cada sesión y en cada web.': 'Websites get a made-up processor, memory, graphics card and disk, different in every session and on every site.',
    'Las webs pueden leer los componentes reales de tu PC.': 'Websites can read your real PC components.',
    'Ruido en dibujo y sonido': 'Noise in drawing and sound',
    'Lo que tu PC dibuja y calcula con sonido lleva una alteración imperceptible. Si una web se ve o funciona mal, prueba a apagarlo.': 'What your PC draws and computes with sound gets an imperceptible change. If a site looks or works wrong, try turning it off.',
    'Las webs pueden usar cómo dibuja y suena tu PC para reconocerte.': 'Websites can use how your PC draws and sounds to recognize you.',
    'Usar tu cámara': 'Use your camera', 'Usar tu micrófono': 'Use your microphone', 'Saber tu ubicación': 'Know your location',
    'Enviarte notificaciones': 'Send you notifications', 'Leer tu portapapeles': 'Read your clipboard', 'Ver tus fuentes instaladas': 'See your installed fonts',
    'Usar sensores del equipo': 'Use device sensors', 'Controlar dispositivos MIDI': 'Control MIDI devices', 'Descargar varios archivos seguidos': 'Download several files in a row',
    'Leer o modificar archivos de tu PC': 'Read or change files on your PC', 'Manejar ventanas en tus pantallas': 'Manage windows on your screens', 'Otro permiso': 'Other permission',
    'Analítica de Google': 'Google Analytics', 'Etiquetas de Google': 'Google Tag Manager', 'Publicidad de Google': 'Google advertising', 'Anuncios de Google': 'Google ads',
    'Rastreador de Facebook': 'Facebook tracker', 'Hotjar (graba lo que haces en la página)': 'Hotjar (records what you do on the page)',
    'Microsoft Clarity (graba lo que haces en la página)': 'Microsoft Clarity (records what you do on the page)', 'Comscore (medición de audiencia)': 'Comscore (audience measurement)',
    'Criteo (anuncios)': 'Criteo (ads)', 'Taboola (anuncios)': 'Taboola (ads)', 'Outbrain (anuncios)': 'Outbrain (ads)', 'Rastreador de TikTok': 'TikTok tracker',
    'Rastreador de Microsoft Bing': 'Microsoft Bing tracker', 'Rastreador de LinkedIn': 'LinkedIn tracker', 'Anuncios de Amazon': 'Amazon ads',
    'Verificación anti-robots de Google (reCAPTCHA)': 'Google anti-bot check (reCAPTCHA)', 'Verificación anti-robots (hCaptcha)': 'Anti-bot check (hCaptcha)',
    'Verificación anti-robots de Cloudflare': 'Cloudflare anti-bot check', 'Verificación anti-robots (Arkose)': 'Anti-bot check (Arkose)', 'Verificación anti-robots (FunCaptcha)': 'Anti-bot check (FunCaptcha)',
    'Pagos con Stripe': 'Stripe payments', 'Pagos con PayPal': 'PayPal payments', 'Inicio de sesión de Google': 'Google sign-in', 'Inicio de sesión de Microsoft': 'Microsoft sign-in', 'Inicio de sesión de Apple': 'Apple sign-in',

    // Cookies
    'COOKIES': 'COOKIES', 'Conservar al cerrar': 'Keep on close', 'Tus cookies se conservan al cerrar Solus': 'Your cookies are kept when you close Solus',
    'Al cerrar Solus se borran todas las cookies, también las de tus cuentas': 'Closing Solus deletes every cookie, including your accounts’',
    'Leyendo tus cookies…': 'Reading your cookies…', 'No tienes cookies guardadas.': 'You have no saved cookies.', 'No hay cookies de esa web.': 'No cookies from that site.',
    'Selecciona cookies o webs': 'Select cookies or sites', 'Borrar': 'Delete', 'Abrir y ver sesiones': 'Open and view sessions', 'Espacio general': 'General space',
    'Las ventanas privadas no guardan cookies.': 'Private windows do not keep cookies.', 'Caduca hoy': 'Expires today', 'Caduca en § día(s)': 'Expires in § day(s)',
    'Caduca en § año(s)': 'Expires in § year(s)', 'Se borra al cerrar Solus': 'Deleted when Solus closes', '§ seleccionada(s)': '§ selected', '¿Borrar §?': 'Delete §?',

    // Cuentas y servicios
    'Tu cuenta': 'Your account', 'Iniciar sesión': 'Sign in', 'Iniciando sesión…': 'Signing in…', 'Sin sesión iniciada': 'Not signed in', 'Cuenta (sin foto)': 'Account (no photo)',
    'Iniciar sesión con §': 'Sign in with §', '+ Iniciar sesión con §': '+ Sign in with §', '+ Iniciar sesión con otra cuenta de §': '+ Sign in with another § account',
    'Cuentas de §': '§ accounts', 'Tus cuentas de §': 'Your § accounts', 'Aún no tienes cuentas de §.': 'You have no § accounts yet.',
    '§ (sin cuenta todavía)': '§ (no account yet)', '§ (sin sesión iniciada)': '§ (not signed in)', 'Volver a los servicios': 'Back to services',
    'Quitar esta cuenta de Solus': 'Remove this account from Solus', '¿Quitar?': 'Remove?', 'Sí': 'Yes', 'No': 'No', 
    'Las cuentas no se usan en las ventanas privadas.': 'Accounts are not used in private windows.',
    'Se abrirá la página oficial para iniciar sesión. Tu nombre y tu foto aparecerán solos al entrar. Cada cuenta vive en su propio espacio separado.': 'The official sign-in page will open. Your name and photo will appear on their own once you sign in. Each account lives in its own separate space.',
    'Cada cuenta en un espacio aparte': 'Each account in its own space',
    'Cada cuenta vive en su propio espacio aislado. Más separación, pero las webs de Google tardan más en abrir y no ven tus otras cuentas.': 'Each account lives in its own isolated space. More separation, but Google sites take longer to open and cannot see your other accounts.',
    'Todas tus cuentas comparten un solo espacio, como en cualquier navegador. Al cambiar esto, la lista de cuentas empieza de cero.': 'All your accounts share one space, like in any browser. Changing this starts the account list from scratch.',
    'Mi centro de anuncios': 'My Ad Center', 'Contactos': 'Contacts', 'Calendario': 'Calendar', 'Fotos': 'Photos', 'Noticias': 'News', 'Libros': 'Books', 'Viajes': 'Travel',
    'Traductor': 'Translate', 'Documentos': 'Docs', 'Hojas de cálculo': 'Sheets', 'Presentaciones': 'Slides', 'Formularios': 'Forms', 'Contraseñas': 'Passwords',
    'Arte y cultura': 'Arts & Culture', 'Búsqueda': 'Search',

    // Descargas
    'Aún no has descargado nada en esta sesión.': 'You haven’t downloaded anything this session.', 'Limpiar lista': 'Clear list', 'Preguntar': 'Ask',
    'Abrir carpeta': 'Open folder', 'Abrir página': 'Open page', 'Mostrar en su carpeta': 'Show in folder', 'Cancelar la descarga': 'Cancel download', 'Pausar': 'Pause', 'Reanudar': 'Resume',
    'Reintentar desde donde se quedó': 'Retry from where it stopped', 'No se pudo descargar': 'Could not download', 'Quitar de la lista (el archivo no se borra)': 'Remove from list (the file is not deleted)',
    '§ (ya no está en tu PC)': '§ (no longer on your PC)', '· quedan §': '· § left', 'Cambiar carpeta…': 'Change folder…',
    'Preguntar dónde guardar cada descarga: apagado.\nLas descargas se guardan solas en tu carpeta, sin preguntar.': 'Ask where to save each download: off.\nDownloads are saved to your folder automatically, without asking.',
    'Preguntar dónde guardar cada descarga: encendido.\nEn cada descarga, Solus te pregunta dónde guardarla.': 'Ask where to save each download: on.\nFor each download, Solus asks you where to save it.',
    'Ahora se guardan en:\n§\n\nClic para elegir otra carpeta.': 'Saved to:\n§\n\nClick to choose another folder.',
    'Abrir la carpeta de tus descargas:\n§': 'Open your downloads folder:\n§',

    // Marcadores
    'Buscar marcadores': 'Search bookmarks', 'Aún no tienes marcadores. Guarda páginas con la estrella de la barra.': 'No bookmarks yet. Save pages with the star in the bar.',
    'No encontré ningún marcador con eso.': 'No bookmark matches that.', 'Nueva carpeta': 'New folder', 'Nueva carpeta dentro': 'New folder inside', 'Cambiar nombre': 'Rename',
    'Eliminar': 'Delete', 'Eliminar carpeta': 'Delete folder', 'Abrir en una pestaña nueva': 'Open in new tab', 'Editar este marcador': 'Edit this bookmark',
    'Quitar esta página de tus marcadores': 'Remove this page from your bookmarks', 'Marcador guardado': 'Bookmark saved', 'Nombre': 'Name', 'Carpeta': 'Folder',
    'Guardar': 'Save', 'Guardado': 'Saved', 'Cancelar': 'Cancel', 'Listo': 'Done', 'Importar o exportar': 'Import or export', 'Importar de Opera GX': 'Import from Opera GX',
    'Exportar a un archivo…': 'Export to a file…', '(sin nombre)': '(untitled)', 'Importados de Opera GX': 'Imported from Opera GX',

    // Buscador
    'Buscar con': 'Search with', 'Solo siguiente búsqueda': 'Next search only', 'tu buscador': 'your search engine',
    'Encendido: el buscador que elijas se usa solo en tu siguiente búsqueda y luego vuelve el de siempre': 'On: the engine you pick is used only for your next search, then your usual one comes back',
    'Busca con § o escribe una dirección': 'Search with § or type an address', 'Buscas con § (clic para cambiar)': 'Searching with § (click to change)',
    '§, solo para la siguiente búsqueda (clic para cambiar)': '§, only for the next search (click to change)', 'Lupa del buscador': 'Search engine magnifier',

    // Personalización: general
    'PERSONALIZACIÓN': 'CUSTOMIZATION', 'General': 'General', 'Tema': 'Theme', 'FONDOS': 'WALLPAPERS', 'ASPECTO': 'APPEARANCE', 'PÁGINAS': 'PAGES', 'VIDEO': 'VIDEO',
    'IDIOMA': 'LANGUAGE', 'Idioma de Solus': 'Solus language',
    'Añadir fondo': 'Add wallpaper', 'Imágenes, GIF o videos. Puedes elegir varios a la vez.': 'Images, GIFs or videos. You can pick several at once.',
    'Apagar los fondos (se verá el degradado de Solus)': 'Turn off wallpapers (the Solus gradient will show)', 'Encender los fondos': 'Turn on wallpapers',
    'Quitar de tus fondos (el archivo no se borra de tu PC)': 'Remove from your wallpapers (the file stays on your PC)',
    'Fondo invisible encendido: las webs dejan ver tu fondo según los ajustes de abajo. Clic para apagarlo': 'Invisible background on: websites show your wallpaper according to the settings below. Click to turn it off',
    'Fondo invisible apagado: las webs se ven con su fondo de siempre. Tus ajustes se recuerdan': 'Invisible background off: websites look as usual. Your settings are remembered',
    'Claro': 'Light', 'Oscuro': 'Dark', 'Windows': 'Windows', 'El mismo tema que tengas puesto en Windows': 'The same theme you use in Windows',
    'Solidificación': 'Solidity', 'Opacidad': 'Opacity', 'Difuminar': 'Blur', 'Viñeta': 'Vignette', 'Oscurecer': 'Darken', 'Desenfoque': 'Blur',
    'Restablecer': 'Reset', 'Solo disponible en Windows.': 'Only available on Windows.',

    // Personalización: tema
    'COLOR': 'COLOR', 'LÍNEA': 'LINE', 'TEXTO': 'TEXT', 'ICONOS': 'ICONS', 'MARCO DE TU FOTO': 'PHOTO FRAME', 'PESTAÑAS': 'TABS', 'EFECTOS': 'EFFECTS',
    'FORMAS': 'SHAPES', 'BRILLOS': 'GLOWS', 'MIS TEMAS': 'MY THEMES',
    'Acento': 'Accent', 'El color de Solus: barritas, brillos, botones activos...': 'The Solus color: bars, glows, active buttons...',
    'Elegir otro color': 'Pick another color', 'Naranja Solus': 'Solus orange', 'Rosa Solus': 'Solus pink', 'Rojo': 'Red', 'Amarillo': 'Yellow', 'Verde': 'Green',
    'Cian': 'Cyan', 'Azul': 'Blue', 'Morado': 'Purple', 'Rosa': 'Pink', 'Blanco': 'White',
    'Colores por pieza': 'Colors per piece', 'Brillo por pieza': 'Glow per piece', 'Iconos por pieza': 'Icons per piece',
    'Activado: cada pieza puede tener su propio color': 'On: each piece can have its own color',
    'Desactivado: todas las piezas siguen al color general (lo que elegiste se recuerda)': 'Off: every piece follows the main color (your choices are remembered)',
    'Activado': 'On', 'Desactivado': 'Off', 'Activo': 'On', 'Activa': 'Active', 'Oculta': 'Hidden', 'Visible': 'Visible',
    'Menús y paneles': 'Menus and panels', 'Barrita de cuentas': 'Accounts bar', 'Barrita del final de la barra': 'End-of-bar marker', 'Botón de descargas': 'Downloads button',
    'Puntito de descargas': 'Downloads dot', 'Punto de pestaña cargando': 'Loading tab dot', 'Selección de texto en la barra': 'Text selection in the bar',
    'Estrella de marcadores': 'Bookmarks star', 'Borde de tu foto de cuenta': 'Account photo border', 'Borde de los grupos': 'Group border',
    'Lupa (pestañas e historial)': 'Magnifier (tabs and history)', 'Minimizar, maximizar y cerrar': 'Minimize, maximize and close',
    'Atrás, adelante y recargar': 'Back, forward and reload', 'Página de inicio': 'Home page', 'Sigue al acento': 'Follows the accent',
    'Sigue a su pieza': 'Follows its piece', 'Sigue al color de los iconos': 'Follows the icon color', 'Sigue al color del brillo': 'Follows the glow color',
    'Como el acento': 'Like the accent', 'Como la línea': 'Like the line', 'Como su pieza': 'Like its piece',
    'Esta pieza recorre los colores del arcoíris': 'This piece cycles through the rainbow',
    'RGB': 'RGB', 'Apagar todo el RGB': 'Turn off all RGB', 'Quita el efecto RGB del acento, de cada pieza, de los iconos y de la línea': 'Removes the RGB effect from the accent, each piece, the icons and the line',
    'Todo lo que sigue al acento recorre los colores del arcoíris (gasta un poco más que el RGB por pieza)': 'Everything that follows the accent cycles through the rainbow (uses a bit more than per-piece RGB)',
    'Velocidad del RGB': 'RGB speed', 'Lo rápido que cambian de color las piezas en RGB': 'How fast RGB pieces change color',
    'Color del escudo cuando una página pide algo (un permiso, algo bloqueado...)': 'Shield color when a page asks for something (a permission, something blocked...)',
    'Color de los iconos': 'Icon color', 'El color de los iconos de Solus (ventana, lupa, escudo, descargas...)': 'The color of Solus icons (window, magnifier, shield, downloads...)',
    'Volver al color de siempre (el del texto de la barra)': 'Back to the usual color (the bar text color)', 'Los iconos recorren los colores del arcoíris': 'Icons cycle through the rainbow',
    'Iconos propios': 'Custom icons', 'Sube tus propios iconos para los botones de Solus, o importa un pack que hayas descargado': 'Upload your own icons for the Solus buttons, or import a pack you downloaded',
    'Elegir una imagen para este icono (SVG, PNG, ICO, WebP, GIF o JPG)': 'Pick an image for this icon (SVG, PNG, ICO, WebP, GIF or JPG)',
    'Volver al icono original de Solus': 'Back to the original Solus icon', 'Teñir': 'Tint',
    'Teñido: el icono toma el color de los iconos de Solus (ideal para iconos de un solo color)': 'Tinted: the icon takes the Solus icon color (ideal for single-color icons)',
    'Sin teñir: el icono se ve con sus propios colores': 'Not tinted: the icon keeps its own colors', 'Iconos: §': 'Icons: §',
    'Guardar todos tus iconos en un archivo para compartirlos': 'Save all your icons to a file to share them', 'Exportar pack…': 'Export pack…', 'Importar pack…': 'Import pack…',
    'Abrir un pack de iconos (.solusiconos) que hayas descargado o te hayan pasado': 'Open an icon pack (.solusiconos) you downloaded or were given',
    'Estilo': 'Style', 'Fino': 'Thin', 'Normal': 'Normal', 'Grueso': 'Thick', 'Relleno': 'Filled',
    'Mostrar la línea': 'Show the line', 'La línea de color entre las pestañas y la barra de direcciones': 'The colored line between the tabs and the address bar',
    'Color': 'Color', 'Segundo color': 'Second color', 'Elige un segundo color para que la línea sea un degradado entre los dos': 'Pick a second color to make the line a gradient between the two',
    'Un solo color': 'Single color', 'Grosor': 'Thickness', 'Brillo': 'Glow', 'Color del brillo': 'Glow color', 'Desvanecido': 'Fade',
    'Hacia dónde se va desvaneciendo la línea (o sólida, sin desvanecer)': 'Which way the line fades (or solid, no fade)', 'Sólida': 'Solid',
    'Animación': 'Animation', 'Sin animación': 'No animation', 'Latido': 'Pulse', 'Flujo': 'Flow',
    'Latido: respira. Flujo: un destello la recorre. RGB: los colores del arcoíris se desplazan por ella.': 'Pulse: it breathes. Flow: a flash runs along it. RGB: rainbow colors move along it.',
    'Velocidad': 'Speed', 'Forma': 'Shape', 'Recta': 'Straight', 'Onda': 'Wave', 'Sierra': 'Zigzag', 'Escalones': 'Steps', 'Puntos': 'Dots', 'Guiones': 'Dashes',
    'Ecualizador': 'Equalizer', 'Altura de la onda': 'Wave height', 'Lo alta que es la onda, el zigzag o los escalones': 'How tall the wave, zigzag or steps are',
    'Largo de cada tramo': 'Length of each segment', 'Cada cuánto se repite la forma': 'How often the shape repeats',
    'Desplazar': 'Scroll', 'La forma avanza a lo largo de la línea (usa la velocidad de la animación)': 'The shape moves along the line (uses the animation speed)',
    'Posición': 'Position', 'Sube (derecha) o baja (izquierda) la línea, píxel a píxel': 'Moves the line up (right) or down (left), pixel by pixel',
    'Estilo del ecualizador': 'Equalizer style', 'Barras': 'Bars', 'Espejo': 'Mirror',
    'Barras: crecen hacia arriba. Espejo: hacia arriba y abajo. Onda: una línea que sube y baja. Puntos: solo la punta': 'Bars: grow upward. Mirror: up and down. Wave: a line that rises and falls. Dots: just the tip',
    'Cuántas barras a lo ancho (de graves a la izquierda a agudos a la derecha)': 'How many bars across (bass on the left, treble on the right)',
    'Altura': 'Height', 'Sensibilidad': 'Sensitivity', 'Más = las barras suben más con poco volumen': 'More = bars rise higher at low volume',
    'Fuente': 'Font', 'La letra de pestañas, barra y menús de Solus': 'The font for Solus tabs, bar and menus', 'Tamaño': 'Size', 'Texto': 'Text',
    'Sin marco': 'No frame', 'Anillo': 'Ring', 'Degradado': 'Gradient', 'Neón': 'Neon', 'Sol': 'Sun', 'Chispas': 'Sparks', 'Pulso': 'Pulse', 'Tu marco': 'Your frame',
    'Color del marco': 'Frame color', 'Para los marcos Anillo, Degradado, Neón, Sol, Chispas y Pulso': 'For the Ring, Gradient, Neon, Sun, Sparks and Pulse frames',
    'Para los marcos Degradado y Chispas': 'For the Gradient and Sparks frames', 'Subir marco': 'Upload frame',
    'Subir tu propio marco: una imagen PNG, GIF, WebP o SVG con el centro transparente (los animados también valen)': 'Upload your own frame: a PNG, GIF, WebP or SVG image with a transparent center (animated ones work too)',
    'Borrar este marco': 'Delete this frame', 'Guardar todos tus marcos en un archivo para compartirlos': 'Save all your frames to a file to share them',
    'Abrir un pack de marcos (.solusmarcos) que hayas descargado o te hayan pasado': 'Open a frame pack (.solusmarcos) you downloaded or were given',
    'Estilo de la activa': 'Active tab style', 'Cómo se distingue la pestaña que estás viendo': 'How the tab you are viewing stands out',
    'Clásico': 'Classic', 'Subrayada': 'Underlined', 'Flotante': 'Floating', 'Llena': 'Filled', 'Borde': 'Border',
    'Indicador': 'Indicator', 'Una marca extra en la pestaña activa': 'An extra mark on the active tab', 'Punto': 'Dot', 'Arriba': 'Top', 'Abajo': 'Bottom',
    'Color del indicador': 'Indicator color', 'Ancho': 'Width', 'Color por web': 'Color per site',
    'Cada pestaña se tiñe con un color propio de su web (siempre el mismo para la misma web)': 'Each tab is tinted with its site’s own color (always the same for the same site)',
    'Al abrir y cerrar': 'On open and close', 'Cómo aparecen y desaparecen las pestañas al abrirlas y cerrarlas': 'How tabs appear and disappear when you open and close them',
    'Suave': 'Smooth', 'Rebote': 'Bounce', 'Rápida': 'Fast',
    'Diseño': 'Design', 'Diseño: activa': 'Design: active', 'Diseño: las demás': 'Design: the others', 'Sube tu propio diseño de pestaña': 'Upload your own tab design',
    'Una imagen (PNG, GIF, WebP o SVG) que se estira al tamaño de la pestaña. Ideal: unos 220 × 32 px': 'An image (PNG, GIF, WebP or SVG) stretched to the tab size. Ideal: about 220 × 32 px',
    'Subir…': 'Upload…', 'Quitar': 'Remove', 'Volver al diseño normal': 'Back to the normal design',
    'Guardar tus dos imágenes de pestaña en un archivo para compartirlas': 'Save your two tab images to a file to share them',
    'Exportar diseño…': 'Export design…', 'Importar diseño…': 'Import design…', 'Abrir un diseño de pestañas (.soluspestanas)': 'Open a tab design (.soluspestanas)',
    'Efecto': 'Effect', 'Nieve': 'Snow', 'Lluvia': 'Rain', 'Estrellas': 'Stars', 'Luciérnagas': 'Fireflies', 'Cantidad': 'Amount',
    'Partículas suaves sobre la parte de arriba de Solus. Se detienen solas cuando Solus no está al frente': 'Soft particles over the top of Solus. They stop on their own when Solus is not in front',
    'Automático: blanco para nieve y estrellas, el acento para lo demás': 'Automatic: white for snow and stars, the accent for the rest', 'Automático': 'Automatic',
    'Esquinas': 'Corners', 'Forma de pestañas, barra de direcciones y botones': 'Shape of tabs, address bar and buttons',
    'Rectas': 'Square', 'Redondeadas': 'Rounded', 'Cápsula': 'Pill', 'Anguloso': 'Angular', 'Triangular': 'Triangular',
    'Fondo de los elementos': 'Element background', 'Iluminación de los grupos': 'Group highlight',
    'Cuánto se iluminan los grupos de botones al pasar el ratón (0 = nada)': 'How much button groups light up on hover (0 = none)',
    'Que cada brillo tenga el color de su pieza': 'Make each glow the color of its piece',
    'El color de los resplandores (línea con brillo, barritas, puntito de descargas...)': 'The color of glows (glowing line, bars, downloads dot...)',
    'Guarda tu combinación para volver a ella cuando quieras.': 'Save your combination to come back to it whenever you want.', 'Nombre para este tema': 'Name for this theme',
    'Poner el tema "§"': 'Apply the "§" theme', 'Borrar este tema': 'Delete this theme', 'Volver al tema de siempre de Solus': 'Back to the default Solus theme',
    'Por defecto': 'Default', 'Exportar…': 'Export…', 'Importar…': 'Import…', 'Guardar el tema actual en un archivo para compartirlo': 'Save the current theme to a file to share it',
    'Abrir un archivo de tema (.solustema)': 'Open a theme file (.solustema)', 'Cambiar…': 'Change…', 'Cargando…': 'Loading…', 'No encontrado': 'Not found',
    'Fuerte': 'Strong', 'Duotono': 'Duotone', 'Aquí': 'Here',

    // Tiempos y medidas
    // Pinboards (añadidos el 12 nov: siempre al final)
    "Tus tableros de notas e imágenes": "Your boards of notes and images",
    "Pinboards": "Pinboards",
    "Tus tableros": "Your boards",
    "Nombre del tablero": "Board name",
    "Crear": "Create",
    "Tablero": "Board",
    "Aún no tienes tableros. Crea uno para guardar notas e imágenes.": "No boards yet. Create one to save notes and images.",
    "¿Seguro? Clic otra vez para borrar el tablero y todo lo que tiene": "Sure? Click again to delete the board and everything in it",
    "Borrar tablero": "Delete board",
    "Abrir tablero": "Open board",
    "Color del tablero": "Board color",
    "Nota nueva": "New note",
    "Añadir imagen": "Add image",
    "Pega (Ctrl+V) o arrastra imágenes aquí": "Paste (Ctrl+V) or drag images here",
    "Escribe algo…": "Write something…",
    "Este tablero está vacío.": "This board is empty.",
    "Añade una nota o una imagen para empezar.": "Add a note or an image to get started.",
    "Este tablero ya no existe.": "This board no longer exists.",
    "Suelta las imágenes para añadirlas": "Drop the images to add them",
    "Ese archivo no es una imagen.": "That file is not an image.",
    "La imagen es demasiado grande (máximo 15 MB).": "The image is too large (15 MB max).",
    "Gris": "Gray",
    // Notas como documento (12 nov)
    "Nota vacía": "Empty note",
    "Volver al tablero": "Back to board",
    "Borrar nota": "Delete note",
    "Guardando…": "Saving…",
    "Subiendo imagen…": "Uploading image…",
    "No se pudo guardar la imagen.": "The image could not be saved.",
    // Memoria (13 nov)
    "Liberar pestañas sin usar": "Free up unused tabs",
    // SmartScreen (13 nov)
    "SmartScreen de Microsoft": "Microsoft SmartScreen",
    "Encendido: Microsoft revisa las webs y las descargas para avisarte de estafas y virus. Para eso, las direcciones que visitas y datos de lo que descargas se envían a Microsoft.": "On: Microsoft checks websites and downloads to warn you about scams and malware. To do this, the addresses you visit and data about your downloads are sent to Microsoft.",
    "Apagado: no se envía nada a Microsoft. Solus sigue avisándote de webs peligrosas con su lista, en tu PC.": "Off: nothing is sent to Microsoft. Solus still warns you about dangerous sites with its own list, on your PC.",
    "¿Encender SmartScreen?": "Turn on SmartScreen?",
    "Microsoft revisará las webs que abres y los archivos que descargas para avisarte de estafas y virus. Para eso, Solus enviará a Microsoft las direcciones que visitas y datos de tus descargas.": "Microsoft will check the websites you open and the files you download to warn you about scams and malware. To do this, Solus will send Microsoft the addresses you visit and data about your downloads.",
    "Microsoft podrá saber qué webs visitas. Con él apagado, no se envía nada.": "Microsoft will be able to know which websites you visit. With it off, nothing is sent.",
    "Encender de todos modos": "Turn on anyway",
    "SmartScreen cambiará la próxima vez que abras Solus.": "SmartScreen will change the next time you open Solus.",
    // Cuentas aparte (13 nov)
    "¿Volver a un solo espacio?": "Go back to one shared space?",
    "¿Separar cada cuenta?": "Separate each account?",
    "Tus cuentas volverán a compartir un solo espacio. Las sesiones de Google que tenías antes de separarlas vuelven solas; las de los espacios aparte se pierden.": "Your accounts will share one space again. The Google sessions you had before separating them come back on their own; the ones in the separate spaces are lost.",
    "Cada cuenta tendrá su propio espacio aislado, que empieza vacío: tendrás que volver a iniciar sesión en cada una. Tus sesiones actuales no se borran: vuelven si desactivas esta opción.": "Each account will get its own isolated space, which starts empty: you'll have to sign in to each one again. Your current sessions aren't deleted: they come back if you turn this off.",
    "Cambiar": "Change",
    // Video flotante (13 nov)
    "Video flotante": "Floating video",
    // Acceso rápido (13 nov)
    "Acceso rápido (Alt+1…9)": "Quick access (Alt+1…9)",
    "Aún no tienes páginas rápidas. Abre una web y pulsa «Añadir esta página».": "No quick pages yet. Open a website and click “Add this page”.",
    "Quitar de acceso rápido": "Remove from quick access",
    "+ Añadir esta página": "+ Add this page",
    "Esta página ya está en tu acceso rápido": "This page is already in your quick access",
    // Escudo en dos secciones (13 nov)
    "Rastreadores bloqueados (§)": "Trackers blocked (§)",
    "Anuncios bloqueados (§)": "Ads blocked (§)",
    "Registran lo que haces o miden tus visitas para crear un perfil tuyo. Bloquearlos no cambia cómo se ve la página.": "They record what you do or measure your visits to build a profile of you. Blocking them doesn't change how the page looks.",
    "Cargan publicidad o miden si la viste. Bloquearlos quita anuncios y hace la página más ligera.": "They load ads or measure whether you saw them. Blocking them removes ads and makes the page lighter.",
    "Rastreo de §": "§ tracking",
    "Anuncio de §": "§ ad",
    "Rastreo: registra lo que haces o mide tus visitas para crear un perfil tuyo. Bloquearlo no cambia cómo se ve la página.": "Tracking: it records what you do or measures your visits to build a profile of you. Blocking it doesn't change how the page looks.",
    "Publicidad: carga anuncios o mide si los viste. Bloquearlo quita anuncios y hace la página más ligera.": "Advertising: it loads ads or measures whether you saw them. Blocking it removes ads and makes the page lighter.",
    "Es un programa (script) que la página quería ejecutar.": "It's a program (script) the page wanted to run.",
    "Es una imagen: un banner o un píxel invisible que avisa de que abriste la página.": "It's an image: a banner or an invisible pixel that reports you opened the page.",
    "Es un aviso que la página manda en segundo plano.": "It's a signal the page sends in the background.",
    "Es un envío o una petición de datos en segundo plano.": "It's data being sent or requested in the background.",
    "Es un recuadro de otra web metido dentro de la página.": "It's a frame from another website embedded in the page.",
    "Es un video o un sonido publicitario.": "It's an advertising video or sound.",
    "Es un estilo (diseño) de otra web.": "It's a style (design) from another website.",
    "Es un tipo de letra de otra web.": "It's a font from another website.",
    "Viene de la propia web que visitas.": "It comes from the website you're visiting.",
    "Es de §, no de la web que visitas.": "It's from §, not from the website you're visiting.",
    "Es de otra empresa, no de la web que visitas.": "It's from another company, not the website you're visiting.",
    "Ojo: suele hacer falta para que algo de la página funcione (inicios de sesión, pagos, verificaciones).": "Note: it's often needed for something on the page to work (sign-ins, payments, verifications).",
    "Intentó cargar:": "It tried to load:",
    "1 vez": "1 time",
    // DNS cifrado (13 nov)
    "DNS cifrado": "Encrypted DNS",
    "Encendido: las direcciones de las webs que abres se piden cifradas a Quad9, una entidad sin ánimo de lucro que no guarda tu IP. Ni tu proveedor de internet ni nadie en tu red ve qué webs visitas. Si fallara, se usa el DNS normal.": "On: the addresses of the websites you open are looked up encrypted through Quad9, a non-profit that doesn't keep your IP. Neither your internet provider nor anyone on your network sees which websites you visit. If it fails, normal DNS is used.",
    "Apagado: se usa el DNS de tu conexión, y tu proveedor de internet puede ver qué webs visitas.": "Off: your connection's DNS is used, and your internet provider can see which websites you visit.",
    "El DNS cifrado cambiará la próxima vez que abras Solus.": "Encrypted DNS will change the next time you open Solus.",
    // Navegador predeterminado (16 nov)
    "NAVEGADOR PREDETERMINADO": "DEFAULT BROWSER",
    "Solus es tu navegador predeterminado": "Solus is your default browser",
    "Abrir los enlaces de otros programas con Solus": "Open links from other programs with Solus",
    "Hacer predeterminado": "Make default",
    "Los enlaces de otros programas (correo, chats, documentos) ya se abren en Solus.": "Links from other programs (email, chats, documents) already open in Solus.",
    "Se abrirá la Configuración de Windows: en \"Navegador web\", elige Solus.": "Windows Settings will open: under \"Web browser\", choose Solus.",
    // Motivos de descargas fallidas (16 nov)
    "Cancelada": "Canceled",
    "Se cerró Solus antes de terminar": "Solus was closed before it finished",
    "No queda espacio en el disco": "No space left on the disk",
    "Sin permiso para guardar en esa carpeta": "No permission to save in that folder",
    "Bloqueada por seguridad de Windows": "Blocked by Windows security",
    "Se cortó la conexión": "The connection was lost",
    "La web no dejó descargarlo": "The website didn't allow the download",
    "No se pudo seguir la descarga": "The download could not be tracked",
    // Menú ⋯ (16 nov)
    "Hacer Solus predeterminado": "Make Solus the default browser",
    // Componentes (17 nov)
    "Componentes distintos en cada web": "Different components on each site",
    "Cada web recibe un procesador, memoria, tarjeta gráfica y disco inventados, distintos en cada web y en cada sesión: así no pueden unir lo que haces en una web con lo que haces en otra.": "Each site gets a made-up processor, memory, graphics card and disk, different on each site and in each session, so they can't link what you do on one site with what you do on another.",
    "Todas las webs reciben el mismo PC básico y común (8 núcleos, 8 GB, gráfica Intel). Tus componentes reales siguen ocultos.": "Every site gets the same basic, common PC (8 cores, 8 GB, Intel graphics). Your real components stay hidden.",
    // Editor de notas (17 nov)
    "Color de la nota": "Note color",
    // Opiniones (5 dic)
    "Enviar opinión": "Send feedback",
    // Actualizaciones (5 dic)
    "Actualizar Solus automáticamente": "Update Solus automatically",
    "Solus § al cerrar": "Solus § on close",
    "Solus § disponible": "Solus § available",
    "Solus actualizado a §": "Solus updated to §",
    "Se instalará cuando cierres Solus. Clic para ver las novedades.": "It will be installed when you close Solus. Click to see what's new.",
    "Hay una versión nueva. Clic para descargarla.": "There is a new version. Click to download it.",
    "Clic para ver las novedades.": "Click to see what's new.",
    "Descargando Solus §…": "Downloading Solus §…",
    "Se está descargando la versión nueva. Puedes seguir navegando.": "The new version is downloading. You can keep browsing.",
  };
  // Huecos que solo pueden ser números (así no se cuelan en frases normales)
  const NUMEROS_EN = [
    [/^(\d+) de (\d+)$/, '$1 of $2'],
    [/^(\d+) cookies?$/, (m, n) => n + (n === '1' ? ' cookie' : ' cookies')],
    [/^Escudo de Solus: (\d+) cosas? bloqueadas?$/, (m, n) => `Solus Shield: ${n} ${n === '1' ? 'thing' : 'things'} blocked`],
    [/^Sí, eliminarla con (\d+) marcador(?:es)?$/, (m, n) => `Yes, delete it with ${n} ${n === '1' ? 'bookmark' : 'bookmarks'}`],
    [/^Descargando (\d+) archivos?( \(\d+ %\))?$/, (m, n, pct) => `Downloading ${n} ${n === '1' ? 'file' : 'files'}${pct || ''}`],
    [/^Lista con ([\d.,\s]+) webs, actualizada (?:hace menos de 1 hora|hace (\d+) h) \(se renueva cada 4 h\)\.$/,
      (m, n, h) => `List with ${n.trim()} sites, updated ${h ? h + ' h ago' : 'less than 1 hour ago'} (refreshed every 4 h).`],
    [/^(\d+) veces$/, '$1 times'],
    [/^hace (\d+) min$/, '$1 min ago'], [/^hace (\d+) h$/, '$1 h ago'], [/^hace (\d+) días?$/, '$1 days ago'],
  ];

  // Idiomas: inglés y español vienen aquí; los demás se cargan de su archivo al elegirlos
  const IDIOMAS = {
    en: { nombre: 'English', textos: EN, numeros: NUMEROS_EN },
    es: { nombre: 'Español', textos: null, numeros: [] },
    pt: { nombre: 'Português', archivo: 'idioma-pt.js' },
    fr: { nombre: 'Français', archivo: 'idioma-fr.js' },
    de: { nombre: 'Deutsch', archivo: 'idioma-de.js' },
    it: { nombre: 'Italiano', archivo: 'idioma-it.js' },
    ru: { nombre: 'Русский', archivo: 'idioma-ru.js' },
  };
  const CLAVES = Object.keys(EN);

  // Textos con huecos (§): se convierten en patrones. Solo los que llevan §.
  function patrones(textos) {
    const lista = [];
    for (const [es, otro] of Object.entries(textos)) {
      if (!es.includes('§')) continue;
      const re = new RegExp('^' + es.split('§').map((p) => p.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')).join('(.+?)') + '$', 's');
      lista.push([re, otro]);
    }
    return lista;
  }

  let actual = null, textos = null, conHuecos = [], numeros = [];
  const originalTexto = new WeakMap(), puesto = new WeakMap(), originalAttr = new WeakMap();
  const ATRIBUTOS = ['title', 'placeholder', 'aria-label', 'alt'];

  function traducir(s) {
    if (!textos || !s) return s;
    const limpio = s.trim().replace(/[ \t]+/g, ' ');
    if (!limpio) return s;
    let r = textos[limpio];
    if (r === undefined) r = textos[limpio.replace(/\s+/g, ' ')];
    if (r === undefined) {
      for (const [re, otro] of numeros) if (re.test(limpio)) { r = limpio.replace(re, otro); break; }
    }
    if (r === undefined) {
      for (const [re, otro] of conHuecos) {
        const m = limpio.match(re);
        if (m) { let i = 1; r = otro.replace(/§/g, () => traducir(m[i++])); break; }
      }
    }
    if (r === undefined) return s;
    return s.match(/^\s*/)[0] + r + s.match(/\s*$/)[0];
  }

  function nodoTexto(n) {
    const padre = n.parentNode;
    if (!padre || padre.nodeName === 'SCRIPT' || padre.nodeName === 'STYLE' || padre.closest?.('[data-sin-traducir]')) return;
    // ¿El texto lo cambió Solus (nuevo original) o somos nosotros?
    if (puesto.get(n) !== n.nodeValue) originalTexto.set(n, n.nodeValue);
    const nuevo = textos ? traducir(originalTexto.get(n)) : originalTexto.get(n);
    if (nuevo !== n.nodeValue) n.nodeValue = nuevo;
    puesto.set(n, n.nodeValue);
  }

  function elemento(e) {
    if (e.closest?.('[data-sin-traducir]')) return;
    let o = originalAttr.get(e);
    for (const a of ATRIBUTOS) {
      if (!e.hasAttribute(a)) continue;
      const v = e.getAttribute(a);
      if (!o) { o = {}; originalAttr.set(e, o); }
      if (!o[a] || o[a].puesto !== v) o[a] = { es: v, puesto: v };
      const nuevo = textos ? traducir(o[a].es) : o[a].es;
      o[a].puesto = nuevo;
      if (nuevo !== v) e.setAttribute(a, nuevo);
    }
  }

  function recorrer(raiz) {
    if (raiz.nodeType === 3) return nodoTexto(raiz);
    if (raiz.nodeType !== 1) return;
    elemento(raiz);
    const w = document.createTreeWalker(raiz, NodeFilter.SHOW_TEXT | NodeFilter.SHOW_ELEMENT);
    let n;
    while ((n = w.nextNode())) n.nodeType === 3 ? nodoTexto(n) : elemento(n);
  }

  const vigia = new MutationObserver((cambios) => {
    for (const c of cambios) {
      if (c.type === 'characterData') nodoTexto(c.target);
      else if (c.type === 'attributes') elemento(c.target);
      else c.addedNodes.forEach(recorrer);
    }
  });

  function poner(codigo) {
    codigo = IDIOMAS[codigo] ? codigo : 'en';
    if (codigo === actual) return;
    const idioma = IDIOMAS[codigo];
    if (idioma.archivo && !idioma.textos) {
      // Aún no está cargado: se pide su archivo (mientras, se queda el idioma de antes)
      if (!idioma.pidiendo) {
        idioma.pidiendo = true;
        const s = document.createElement('script');
        s.src = idioma.archivo;
        s.onload = () => { if (pendiente === codigo) poner(codigo); };
        document.head.appendChild(s);
      }
      pendiente = codigo;
      return;
    }
    pendiente = null;
    try { localStorage.setItem('solus-idioma', codigo); } catch (e) {}
    actual = codigo;
    textos = idioma.textos;
    numeros = idioma.numeros || [];
    conHuecos = textos ? patrones(textos) : [];
    document.documentElement.lang = codigo;
    if (document.body) recorrer(document.body);
  }
  let pendiente = null;

  // Lo llaman los archivos idioma-xx.js: traducciones en el orden de EN (vacío = se deja en inglés)
  function registrar(codigo, lista, nums) {
    const idioma = IDIOMAS[codigo];
    if (!idioma) return;
    const mapa = {};
    CLAVES.forEach((es, i) => { mapa[es] = lista[i] || EN[es]; });
    idioma.textos = mapa;
    idioma.numeros = nums || [];
  }

  function empezar() {
    let ultimo = 'en';
    try { ultimo = localStorage.getItem('solus-idioma') || 'en'; } catch (e) {}
    poner(ultimo);
    vigia.observe(document.body, { childList: true, subtree: true, characterData: true, attributes: true, attributeFilter: ATRIBUTOS });
  }
  if (document.body) empezar(); else document.addEventListener('DOMContentLoaded', empezar);

  window.Idioma = {
    poner,
    registrar,
    get actual() { return pendiente || actual; },
    t: traducir, // Para textos que no están en pantalla (p. ej. avisos)
    lista: () => Object.entries(IDIOMAS).map(([codigo, i]) => ({ codigo, nombre: i.nombre })),
  };
})();
