//! Política de repintado: solo se piden frames cuando hay algo que ver.

use std::time::Duration;

/// Cuándo debe la app pedir otro frame.
///
/// - Reproduciendo: mpv entrega frames, hace falta cada frame.
/// - Buscando: se sondea `seeking` hasta que termina.
/// - Analizando la waveform: el hilo publica los picos por un canal que solo
///   se sondea en `Tick`; sin repintados periódicos la onda no aparecería
///   hasta la próxima entrada.
/// - Registrando en recientes: el resultado llega por `rx_registro` y también
///   se drena en `Tick`; sin repintado el aviso de error esperaría a la
///   próxima entrada.
/// - Con cambios sin guardar: el autosave vive en `Tick` y necesita un
///   repintado periódico; en reposo limpio, la entrada despierta la app.
pub fn politica(
    reproduciendo: bool,
    sucio: bool,
    buscando: bool,
    scrubbing: bool,
    analizando: bool,
    registrando: bool,
) -> Option<Duration> {
    if reproduciendo || scrubbing {
        Some(Duration::ZERO)
    } else if buscando || analizando || registrando {
        Some(Duration::from_millis(100))
    } else if sucio {
        Some(Duration::from_secs(1))
    } else {
        None
    }
}
