//! Enlaces copiados, ya limpios.
//!
//! Cuando copias un enlace DESDE SOLUS (la barra de direcciones, "Copiar dirección del enlace" o el
//! botón "Compartir > Copiar" de una web), Windows avisa a Solus y este le quita las etiquetas que
//! dicen quién lo compartió o de dónde vienes. Así no mandas tu marca sin darte cuenta.
//!
//! - Solo se toca si lo copiado es UN enlace y nada más (un texto con un enlace dentro no se toca).
//! - Solo si Solus es la ventana que tienes delante: lo que copias en otros programas no se mira.
//! - El aviso es de Windows: Solus lo espera dormido, sin gastar nada.

use std::sync::OnceLock;

type Limpiador = Box<dyn Fn(&str) -> Option<String> + Send + Sync>;
static LIMPIADOR: OnceLock<Limpiador> = OnceLock::new();

#[cfg(windows)]
mod win {
    use super::LIMPIADOR;
    use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL, HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::System::DataExchange::{
        AddClipboardFormatListener, CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData,
    };
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DispatchMessageW, GetForegroundWindow, GetMessageW, GetWindowThreadProcessId,
        HWND_MESSAGE, MSG, RegisterClassW, WINDOW_EX_STYLE, WINDOW_STYLE, WM_CLIPBOARDUPDATE, WNDCLASSW,
    };
    use windows::core::w;

    const CF_UNICODETEXT: u32 = 13;

    /// ¿La ventana que tienes delante es de Solus?
    fn solus_delante() -> bool {
        unsafe {
            let mut pid = 0u32;
            GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut pid));
            pid == std::process::id()
        }
    }

    /// Abre el portapapeles (otro programa puede tenerlo un momento: se reintenta un poco).
    fn abrir(dueno: HWND) -> bool {
        for _ in 0..10 {
            if unsafe { OpenClipboard(Some(dueno)) }.is_ok() {
                return true;
            }
            std::thread::sleep(std::time::Duration::from_millis(15));
        }
        false
    }

    fn leer_texto() -> Option<String> {
        unsafe {
            let h = GetClipboardData(CF_UNICODETEXT).ok()?;
            let g = HGLOBAL(h.0);
            let p = GlobalLock(g) as *const u16;
            if p.is_null() {
                return None;
            }
            let mut n = 0usize;
            while *p.add(n) != 0 && n < 8192 {
                n += 1;
            }
            let texto = (n < 8192).then(|| String::from_utf16_lossy(std::slice::from_raw_parts(p, n)));
            let _ = GlobalUnlock(g);
            texto
        }
    }

    fn poner_texto(texto: &str) -> bool {
        let datos: Vec<u16> = texto.encode_utf16().chain(Some(0)).collect();
        unsafe {
            let Ok(g) = GlobalAlloc(GMEM_MOVEABLE, datos.len() * 2) else { return false };
            let p = GlobalLock(g) as *mut u16;
            if p.is_null() {
                let _ = GlobalFree(Some(g));
                return false;
            }
            std::ptr::copy_nonoverlapping(datos.as_ptr(), p, datos.len());
            let _ = GlobalUnlock(g);
            if EmptyClipboard().is_err() || SetClipboardData(CF_UNICODETEXT, Some(HANDLE(g.0))).is_err() {
                let _ = GlobalFree(Some(g));
                return false;
            }
            true // El portapapeles se queda con la memoria
        }
    }

    fn al_copiar(ventana: HWND) {
        if !solus_delante() {
            return;
        }
        let Some(limpiar) = LIMPIADOR.get() else { return };
        if !abrir(ventana) {
            return;
        }
        if let Some(limpio) = leer_texto().and_then(|t| limpiar(&t)) {
            // (Al cambiarlo, Windows vuelve a avisar; esa vez ya no queda nada que quitar)
            if poner_texto(&limpio) {
                crate::config::registrar("enlace copiado: etiquetas de rastreo quitadas");
            }
        }
        let _ = unsafe { CloseClipboard() };
    }

    unsafe extern "system" fn procedimiento(ventana: HWND, mensaje: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        if mensaje == WM_CLIPBOARDUPDATE {
            al_copiar(ventana);
            return LRESULT(0);
        }
        unsafe { DefWindowProcW(ventana, mensaje, w, l) }
    }

    pub fn vigilar() {
        std::thread::spawn(|| unsafe {
            let Ok(modulo) = GetModuleHandleW(None) else { return };
            let clase = WNDCLASSW {
                lpfnWndProc: Some(procedimiento),
                hInstance: modulo.into(),
                lpszClassName: w!("SolusPortapapeles"),
                ..Default::default()
            };
            RegisterClassW(&clase);
            // Ventana invisible que solo sirve para recibir avisos
            let Ok(ventana) = CreateWindowExW(WINDOW_EX_STYLE(0), w!("SolusPortapapeles"), w!(""), WINDOW_STYLE(0),
                0, 0, 0, 0, Some(HWND_MESSAGE), None, Some(modulo.into()), None) else { return };
            if AddClipboardFormatListener(ventana).is_err() {
                return;
            }
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                DispatchMessageW(&msg);
            }
        });
    }
}

/// Empieza a vigilar lo que copias desde Solus. `limpiar` recibe lo copiado y devuelve la versión
/// limpia, o None si no hay nada que quitar (o si "Limpiar enlaces" está apagado).
pub fn vigilar(limpiar: impl Fn(&str) -> Option<String> + Send + Sync + 'static) {
    if LIMPIADOR.set(Box::new(limpiar)).is_err() {
        return;
    }
    #[cfg(windows)]
    win::vigilar();
}
