// =====================================================================
//  ECUALIZADOR: escucha SOLO el sonido de Solus (sus pestañas) y lo separa en franjas,
//  de graves a agudos, para que la línea baile con la música.
//  - Usa la grabación "por programa" de Windows 10 (process loopback): no oye Spotify,
//    juegos ni nada más; nada se guarda ni sale de tu PC.
//  - Solo funciona mientras el ecualizador está elegido. En silencio no manda nada.
// =====================================================================
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// Cuántas franjas de frecuencia se mandan a la interfaz (ella las agrupa en las barras que elijas)
pub const FRANJAS: usize = 64;
const MUESTRAS: usize = 2048; // Ventana de análisis (≈ 43 ms a 48 kHz)
const FRECUENCIA: f32 = 48000.0;

// ---------------------------------------------------------------------
//  Análisis (FFT): de muestras de sonido a franjas de 0 a 1
// ---------------------------------------------------------------------

/// FFT clásica (radix-2, en el sitio). `re` e `im` deben medir una potencia de 2.
fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut largo = 2;
    while largo <= n {
        let angulo = -2.0 * std::f32::consts::PI / largo as f32;
        let (wr, wi) = (angulo.cos(), angulo.sin());
        for inicio in (0..n).step_by(largo) {
            let (mut cr, mut ci) = (1.0f32, 0.0f32);
            for k in 0..largo / 2 {
                let (a, b) = (inicio + k, inicio + k + largo / 2);
                let tr = re[b] * cr - im[b] * ci;
                let ti = re[b] * ci + im[b] * cr;
                re[b] = re[a] - tr;
                im[b] = im[a] - ti;
                re[a] += tr;
                im[a] += ti;
                let nr = cr * wr - ci * wi;
                ci = cr * wi + ci * wr;
                cr = nr;
            }
        }
        largo <<= 1;
    }
}

/// De `MUESTRAS` muestras (mono) a `FRANJAS` valores de 0 a 1, repartidos como el oído:
/// muchas franjas para graves y medios, menos para agudos (de 30 Hz a 16 kHz).
pub fn franjas(muestras: &[f32]) -> Vec<f32> {
    let n = muestras.len();
    let mut re: Vec<f32> = muestras
        .iter()
        .enumerate()
        .map(|(i, m)| m * (0.5 - 0.5 * (2.0 * std::f32::consts::PI * i as f32 / (n as f32 - 1.0)).cos())) // Ventana de Hann
        .collect();
    let mut im = vec![0.0f32; n];
    fft(&mut re, &mut im);
    let por_bin = FRECUENCIA / n as f32;
    let (bajo, alto) = (30.0f32, 16000.0f32);
    (0..FRANJAS)
        .map(|f| {
            let desde = bajo * (alto / bajo).powf(f as f32 / FRANJAS as f32);
            let hasta = bajo * (alto / bajo).powf((f + 1) as f32 / FRANJAS as f32);
            let (a, b) = ((desde / por_bin) as usize, ((hasta / por_bin) as usize).max(desde as usize / por_bin as usize + 1));
            let (a, b) = (a.max(1), b.min(n / 2).max(a.max(1) + 1));
            let pico = (a..b).map(|k| (re[k] * re[k] + im[k] * im[k]).sqrt()).fold(0.0f32, f32::max);
            // A decibelios y de -70 dB (nada) a -10 dB (muy fuerte) → 0..1
            let db = 20.0 * (pico * 2.0 / n as f32 + 1e-9).log10();
            ((db + 70.0) / 60.0).clamp(0.0, 1.0)
        })
        .collect()
}

// ---------------------------------------------------------------------
//  Grabación: solo el sonido de Solus y de los procesos que lanza (sus pestañas)
// ---------------------------------------------------------------------
#[cfg(windows)]
mod captura {
    use super::*;
    use windows::Win32::Media::Audio::*;
    use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
    use windows::Win32::System::Com::{BLOB, COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};
    use windows::Win32::System::Variant::VT_BLOB;
    use windows::core::{Interface, implement};

    /// Avisa cuando Windows termina de preparar la grabación
    #[implement(IActivateAudioInterfaceCompletionHandler)]
    struct Avisador(std::sync::Mutex<Option<std::sync::mpsc::Sender<()>>>);

    impl IActivateAudioInterfaceCompletionHandler_Impl for Avisador_Impl {
        fn ActivateCompleted(&self, _op: windows::core::Ref<IActivateAudioInterfaceAsyncOperation>) -> windows::core::Result<()> {
            if let Some(tx) = self.0.lock().ok().and_then(|mut t| t.take()) {
                let _ = tx.send(());
            }
            Ok(())
        }
    }

    /// Prepara la grabación del sonido de este programa (y sus hijos) en float 32, estéreo, 48 kHz.
    /// El proceso principal del motor web de Solus (msedgewebview2 hijo de Solus, sin "--type").
    /// Hay que grabar ESE, no Solus: Windows no cuenta el motor como parte de Solus para grabar
    /// (lo medimos: Solus daba silencio y el motor, el sonido de YouTube).
    fn motor_de_solus() -> Option<u32> {
        use windows::Win32::Foundation::CloseHandle;
        use windows::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS};
        unsafe {
            let foto = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).ok()?;
            let mut e = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
            let yo = std::process::id();
            let mut hallado = None;
            let mut hay = Process32FirstW(foto, &mut e).is_ok();
            while hay {
                let largo = e.szExeFile.iter().position(|c| *c == 0).unwrap_or(e.szExeFile.len());
                let nombre = String::from_utf16_lossy(&e.szExeFile[..largo]).to_lowercase();
                if e.th32ParentProcessID == yo && nombre == "msedgewebview2.exe" {
                    hallado = Some(e.th32ProcessID);
                    break;
                }
                hay = Process32NextW(foto, &mut e).is_ok();
            }
            let _ = CloseHandle(foto);
            hallado
        }
    }

    unsafe fn abrir(motor: u32) -> windows::core::Result<(IAudioClient, IAudioCaptureClient)> {
        unsafe {
            // OJO: Windows guarda la dirección de estos parámetros y la sigue usando después de que
            // termine esta función. Si se liberan, se daña la memoria y Solus se cierra de golpe
            // (lo comprobamos). Por eso viven para siempre: son unos 40 bytes cada vez que se enciende.
            let params: &'static AUDIOCLIENT_ACTIVATION_PARAMS = Box::leak(Box::new(AUDIOCLIENT_ACTIVATION_PARAMS {
                ActivationType: AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
                Anonymous: AUDIOCLIENT_ACTIVATION_PARAMS_0 {
                    ProcessLoopbackParams: AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS {
                        TargetProcessId: motor,
                        ProcessLoopbackMode: PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE,
                    },
                },
            }));
            let pv: &'static mut PROPVARIANT = Box::leak(Box::new(PROPVARIANT::default()));
            {
                let interior = &mut *pv.Anonymous.Anonymous;
                interior.vt = VT_BLOB;
                interior.Anonymous.blob = BLOB {
                    cbSize: std::mem::size_of::<AUDIOCLIENT_ACTIVATION_PARAMS>() as u32,
                    pBlobData: params as *const _ as *mut u8,
                };
            }
            let (tx, rx) = std::sync::mpsc::channel();
            let avisador: IActivateAudioInterfaceCompletionHandler = Avisador(std::sync::Mutex::new(Some(tx))).into();
            let operacion = ActivateAudioInterfaceAsync(VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK, &IAudioClient::IID, Some(pv as *const _), &avisador)?;
            rx.recv_timeout(std::time::Duration::from_secs(5)).map_err(|_| windows::core::Error::from_hresult(windows::core::HRESULT(-1)))?;
            let mut resultado = windows::core::HRESULT(0);
            let mut interfaz: Option<windows::core::IUnknown> = None;
            operacion.GetActivateResult(&mut resultado, &mut interfaz)?;
            resultado.ok()?;
            let cliente: IAudioClient = interfaz.ok_or_else(|| windows::core::Error::from_hresult(windows::core::HRESULT(-1)))?.cast()?;
            let formato = WAVEFORMATEX {
                wFormatTag: 3, // WAVE_FORMAT_IEEE_FLOAT
                nChannels: 2,
                nSamplesPerSec: FRECUENCIA as u32,
                nAvgBytesPerSec: FRECUENCIA as u32 * 8,
                nBlockAlign: 8,
                wBitsPerSample: 32,
                cbSize: 0,
            };
            cliente.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK, 2_000_000, 0, &formato, None)?;
            let captura: IAudioCaptureClient = cliente.GetService()?;
            cliente.Start()?;
            Ok((cliente, captura))
        }
    }

    /// Hilo del ecualizador: graba, analiza ~30 veces por segundo y manda las franjas.
    /// Termina cuando `activo` pasa a false.
    pub fn hilo(activo: Arc<AtomicBool>, mandar: Box<dyn Fn(Vec<f32>) + Send>) {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let mut error_avisado = false;
            let inicio_diag = std::time::Instant::now();
            // Vuelta exterior: buscar el motor de Solus y engancharse a él (y otra vez si se reinicia)
            while activo.load(Ordering::SeqCst) {
            let Some(motor) = motor_de_solus() else {
                std::thread::sleep(std::time::Duration::from_secs(1)); // Aún no arrancó el motor
                continue;
            };
            let (cliente, captura) = match abrir(motor) {
                Ok(c) => c,
                Err(e) => {
                    if !error_avisado {
                        crate::config::registrar(&format!("ecualizador: no se pudo escuchar el sonido de Solus ({e})"));
                        error_avisado = true;
                    }
                    std::thread::sleep(std::time::Duration::from_secs(5));
                    continue;
                }
            };
            crate::config::registrar(&format!("ecualizador: escuchando el sonido de Solus (motor {motor})"));
            let mut anillo = vec![0.0f32; MUESTRAS];
            let mut pos = 0usize;
            let mut ultimo_envio = std::time::Instant::now();
            let mut callado_desde: Option<std::time::Instant> = None;
            let mut avisado_silencio = false;
            // Diagnóstico (al registro, cada 5 s): ¿llega sonido? ¿cuánto?
            let (mut paquetes, mut silenciosos, mut nivel_max, mut envios) = (0u32, 0u32, 0.0f32, 0u32);
            let mut ultimo_diag = std::time::Instant::now();
            while activo.load(Ordering::SeqCst) {
                std::thread::sleep(std::time::Duration::from_millis(10));
                // Recoger lo que haya sonado
                while let Ok(n) = captura.GetNextPacketSize() {
                    if n == 0 {
                        break;
                    }
                    let (mut datos, mut cuadros, mut marcas) = (std::ptr::null_mut(), 0u32, 0u32);
                    if captura.GetBuffer(&mut datos, &mut cuadros, &mut marcas, None, None).is_err() {
                        break;
                    }
                    let silencio = marcas & (AUDCLNT_BUFFERFLAGS_SILENT.0 as u32) != 0;
                    paquetes += 1;
                    if silencio {
                        silenciosos += 1;
                    }
                    let muestras = std::slice::from_raw_parts(datos as *const f32, cuadros as usize * 2);
                    for c in 0..cuadros as usize {
                        anillo[pos] = if silencio { 0.0 } else { (muestras[c * 2] + muestras[c * 2 + 1]) * 0.5 };
                        nivel_max = nivel_max.max(anillo[pos].abs());
                        pos = (pos + 1) % MUESTRAS;
                    }
                    let _ = captura.ReleaseBuffer(cuadros);
                }
                if ultimo_diag.elapsed() >= std::time::Duration::from_secs(5) {
                    // (Solo los primeros 30 s, para no llenar el registro)
                    if inicio_diag.elapsed() < std::time::Duration::from_secs(35) {
                        crate::config::registrar(&format!(
                            "ecualizador: 5 s → paquetes={paquetes} (silenciosos={silenciosos}) nivel_max={nivel_max:.3} envíos={envios}"
                        ));
                    }
                    // ¿Sigue vivo el mismo motor? Si se reinició, hay que engancharse al nuevo
                    if motor_de_solus() != Some(motor) {
                        crate::config::registrar("ecualizador: el motor cambió, me engancho al nuevo");
                        break;
                    }
                    (paquetes, silenciosos, nivel_max, envios) = (0, 0, 0.0, 0);
                    ultimo_diag = std::time::Instant::now();
                }
                // ~30 veces por segundo: analizar y mandar (en silencio, solo un último "todo a cero")
                if ultimo_envio.elapsed() < std::time::Duration::from_millis(33) {
                    continue;
                }
                ultimo_envio = std::time::Instant::now();
                let ventana: Vec<f32> = (0..MUESTRAS).map(|i| anillo[(pos + i) % MUESTRAS]).collect();
                let energia = ventana.iter().map(|m| m * m).sum::<f32>() / MUESTRAS as f32;
                if energia < 1e-9 {
                    let desde = *callado_desde.get_or_insert_with(std::time::Instant::now);
                    if !avisado_silencio && desde.elapsed() > std::time::Duration::from_millis(300) {
                        mandar(vec![0.0; FRANJAS]);
                        avisado_silencio = true;
                    }
                    continue;
                }
                callado_desde = None;
                avisado_silencio = false;
                envios += 1;
                mandar(franjas(&ventana));
            }
            let _ = cliente.Stop();
            drop(captura);
            drop(cliente);
            }
            crate::config::registrar("ecualizador: dejó de escuchar");
            CoUninitialize();
        }
    }
}

/// Enciende o apaga el ecualizador. Devuelve el interruptor para apagarlo después.
pub fn arrancar(mandar: Box<dyn Fn(Vec<f32>) + Send>) -> Arc<AtomicBool> {
    let activo = Arc::new(AtomicBool::new(true));
    #[cfg(windows)]
    {
        let a = activo.clone();
        std::thread::spawn(move || captura::hilo(a, mandar));
    }
    #[cfg(not(windows))]
    {
        let _ = mandar;
        activo.store(false, Ordering::SeqCst);
    }
    activo
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn un_tono_se_ve_en_su_franja() {
        // Un tono de 1 kHz debe dar su pico en la franja que contiene 1 kHz, no en graves ni agudos
        let tono: Vec<f32> = (0..MUESTRAS).map(|i| (2.0 * std::f32::consts::PI * 1000.0 * i as f32 / FRECUENCIA).sin() * 0.5).collect();
        let f = franjas(&tono);
        let mayor = f.iter().enumerate().max_by(|a, b| a.1.partial_cmp(b.1).unwrap()).unwrap().0;
        let esperada = ((1000.0f32 / 30.0).ln() / (16000.0f32 / 30.0).ln() * FRANJAS as f32) as usize;
        assert!((mayor as i32 - esperada as i32).abs() <= 1, "pico en {mayor}, esperado {esperada}: {f:?}");
        assert!(f[mayor] > 0.7);
        assert!(f[2] < 0.3 && f[FRANJAS - 2] < 0.3);
    }

    #[test]
    fn silencio_da_cero() {
        assert!(franjas(&vec![0.0; MUESTRAS]).iter().all(|v| *v == 0.0));
    }
}
