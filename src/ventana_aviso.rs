//  Ventanita propia (sin el motor web) para decir qué está haciendo Solus cuando su ventana
//  no está, por ejemplo mientras instala una actualización al cerrarse.

use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, w};

static TEXTOS: Mutex<(String, String)> = Mutex::new((String::new(), String::new()));
const ANCHO: i32 = 480;
const ALTO: i32 = 130;

fn color(r: u8, g: u8, b: u8) -> COLORREF {
    COLORREF(r as u32 | (g as u32) << 8 | (b as u32) << 16)
}

unsafe fn rellenar(lienzo: HDC, zona: &RECT, tono: COLORREF) {
    unsafe {
        let pincel = CreateSolidBrush(tono);
        FillRect(lienzo, zona, pincel);
        let _ = DeleteObject(pincel.into());
    }
}

unsafe fn escribir(lienzo: HDC, texto: &str, arriba: i32, alto: i32, peso: i32, tono: COLORREF) {
    unsafe {
        let letra = CreateFontW(-alto, 0, 0, 0, peso, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, w!("Segoe UI"));
        let antes = SelectObject(lienzo, letra.into());
        SetTextColor(lienzo, tono);
        let mut zona = RECT { left: 16, top: arriba, right: ANCHO - 16, bottom: arriba + alto + 10 };
        let mut letras: Vec<u16> = texto.encode_utf16().collect();
        DrawTextW(lienzo, &mut letras, &mut zona, DT_CENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
        SelectObject(lienzo, antes);
        let _ = DeleteObject(letra.into());
    }
}

unsafe extern "system" fn atender(ventana: HWND, mensaje: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        if mensaje != WM_PAINT {
            return DefWindowProcW(ventana, mensaje, w, l);
        }
        let mut pintura = PAINTSTRUCT::default();
        let lienzo = BeginPaint(ventana, &mut pintura);
        let naranja = color(255, 140, 50);
        rellenar(lienzo, &RECT { left: 0, top: 0, right: ANCHO, bottom: ALTO }, color(24, 20, 28));
        rellenar(lienzo, &RECT { left: 0, top: 0, right: ANCHO, bottom: 4 }, naranja);
        SetBkMode(lienzo, TRANSPARENT);
        if let Ok(t) = TEXTOS.lock() {
            escribir(lienzo, &t.0, 34, 22, 600, color(255, 255, 255));
            escribir(lienzo, &t.1, 78, 16, 400, color(190, 185, 200));
        }
        let _ = EndPaint(ventana, &pintura);
        LRESULT(0)
    }
}

/// Muestra la ventanita en el centro hasta que `terminado` diga que sí (y como poco `minimo`).
pub fn mostrar_mientras(titulo: &str, detalle: &str, minimo: Duration, terminado: impl Fn() -> bool) {
    if let Ok(mut t) = TEXTOS.lock() {
        *t = (titulo.to_string(), detalle.to_string());
    }
    let desde = Instant::now();
    let ventana: Option<HWND> = unsafe {
        let Ok(programa) = GetModuleHandleW(PCWSTR::null()) else { return };
        let clase = w!("SolusAviso");
        let datos = WNDCLASSW {
            lpfnWndProc: Some(atender),
            hInstance: programa.into(),
            lpszClassName: clase,
            hCursor: LoadCursorW(None, IDC_WAIT).unwrap_or_default(),
            ..Default::default()
        };
        RegisterClassW(&datos);
        let (x, y) = ((GetSystemMetrics(SM_CXSCREEN) - ANCHO) / 2, (GetSystemMetrics(SM_CYSCREEN) - ALTO) / 2);
        CreateWindowExW(WS_EX_TOPMOST, clase, w!("Solus"), WS_POPUP | WS_VISIBLE, x, y, ANCHO, ALTO,
            None, None, Some(programa.into()), None).ok()
    };
    while !terminado() || (ventana.is_some() && desde.elapsed() < minimo) {
        unsafe {
            let mut m = MSG::default();
            // Solo los mensajes de esta ventanita: se puede llamar desde dentro del bucle de Solus
            while ventana.is_some() && PeekMessageW(&mut m, ventana, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&m);
                DispatchMessageW(&m);
            }
        }
        std::thread::sleep(Duration::from_millis(30));
    }
    if let Some(v) = ventana {
        unsafe {
            let _ = DestroyWindow(v);
        }
    }
}

#[cfg(test)]
mod pruebas {
    // Para verla: cargo test ver_la_ventanita -- --ignored (se queda 8 segundos)
    #[test]
    #[ignore]
    fn ver_la_ventanita() {
        super::mostrar_mientras("Actualizando Solus a la versión 0.5.0…",
            "Se abrirá solo en un momento. No apagues el PC.", std::time::Duration::from_secs(8), || true);
    }
}
