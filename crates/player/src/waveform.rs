//! Picos de audio para la pista de waveform. Se decodifica una sola vez con
//! symphonia, sin ffmpeg, y se publica por canal desde un hilo propio.

use std::fmt;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};

use symphonia::core::audio::AudioBufferRef;
use symphonia::core::codecs::{CODEC_TYPE_NULL, DecoderOptions};
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

/// Picos por segundo.
pub const POR_SEGUNDO: u32 = 100;

#[derive(Debug, Clone, PartialEq)]
pub struct ErrorWaveform(String);

impl fmt::Display for ErrorWaveform {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ErrorWaveform {}

#[derive(Debug, Clone, PartialEq)]
pub struct Picos {
    pub por_segundo: u32,
    /// Valor absoluto máximo por ventana de 10 ms.
    pub max: Vec<f32>,
    /// RMS por ventana de 10 ms.
    pub rms: Vec<f32>,
}

/// Acumula máximo y RMS por ventana. Avanza un frame por vez (no una muestra
/// por plano): en estéreo, si el índice contara los dos planos, la waveform
/// saldría comprimida a la mitad y desalineada del audio.
fn acumular(
    muestras: &[&[f32]],
    por_ventana: u64,
    indice: &mut u64,
    max: &mut Vec<f32>,
    sumas: &mut Vec<f64>,
    cuentas: &mut Vec<u64>,
) {
    let frames = muestras.iter().map(|plano| plano.len()).max().unwrap_or(0);
    for frame in 0..frames {
        let ventana = (*indice / por_ventana) as usize;
        while max.len() <= ventana {
            max.push(0.0);
            sumas.push(0.0);
            cuentas.push(0);
        }
        for plano in muestras {
            let Some(&valor) = plano.get(frame) else {
                continue;
            };
            let abs = valor.abs();
            if abs > max[ventana] {
                max[ventana] = abs;
            }
            sumas[ventana] += f64::from(valor) * f64::from(valor);
            cuentas[ventana] += 1;
        }
        *indice += 1;
    }
}

/// Avance publicado mientras se analiza: instantáneas parciales (la onda
/// se dibuja por el principio mientras el resto sigue decodificando; que
/// llegue más lejos a la derecha es el progreso, sin barra aparte) y el
/// resultado final.
#[derive(Debug, Clone, PartialEq)]
pub enum ProgresoWaveform {
    Parcial(Picos),
    Completa(Picos),
}

fn instantanea(max: &[f32], sumas: &[f64], cuentas: &[u64]) -> Picos {
    let rms = sumas
        .iter()
        .zip(cuentas.iter())
        .map(|(suma, cuenta)| {
            if *cuenta == 0 {
                0.0
            } else {
                (*suma / *cuenta as f64).sqrt() as f32
            }
        })
        .collect();
    Picos {
        por_segundo: POR_SEGUNDO,
        max: max.to_vec(),
        rms,
    }
}

/// Decodifica la primera pista de audio y acumula máximo y RMS por décima de
/// segundo. Un archivo sin audio, roto o con códec no soportado da error.
pub fn analizar(ruta: &Path) -> Result<Picos, ErrorWaveform> {
    analizar_con_progreso(ruta, &mut |_| {})
}

/// Como [`analizar`], pero avisando cada ~2 s de audio con una instantánea
/// parcial (para pintar la onda por el principio mientras decodifica).
pub fn analizar_con_progreso(
    ruta: &Path,
    progreso: &mut dyn FnMut(ProgresoWaveform),
) -> Result<Picos, ErrorWaveform> {
    let archivo = File::open(ruta).map_err(|e| ErrorWaveform(e.to_string()))?;
    let fuente = MediaSourceStream::new(Box::new(archivo), Default::default());
    let mut hint = Hint::new();
    if let Some(extension) = ruta.extension().and_then(|e| e.to_str()) {
        hint.with_extension(extension);
    }
    let sondeo = symphonia::default::get_probe()
        .format(
            &hint,
            fuente,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )
        .map_err(|e| ErrorWaveform(e.to_string()))?;
    let mut formato = sondeo.format;
    let (id, tasa, parametros) = {
        let pista_audio = formato
            .tracks()
            .iter()
            .find(|pista| pista.codec_params.codec != CODEC_TYPE_NULL)
            .ok_or_else(|| ErrorWaveform("sin pista de audio".into()))?;
        let tasa = pista_audio
            .codec_params
            .sample_rate
            .ok_or_else(|| ErrorWaveform("sin frecuencia de muestreo".into()))?;
        (pista_audio.id, tasa, pista_audio.codec_params.clone())
    };
    let mut decodificador = symphonia::default::get_codecs()
        .make(&parametros, &DecoderOptions::default())
        .map_err(|e| ErrorWaveform(e.to_string()))?;

    let por_ventana = (tasa / POR_SEGUNDO).max(1) as u64;
    let mut max: Vec<f32> = Vec::new();
    let mut sumas: Vec<f64> = Vec::new();
    let mut cuentas: Vec<u64> = Vec::new();
    let mut indice: u64 = 0;
    let mut proximo_envio: u64 = por_ventana * 200;

    while let Ok(paquete) = formato.next_packet() {
        if paquete.track_id() != id {
            continue;
        }
        let decodificado = match decodificador.decode(&paquete) {
            Ok(buffer) => buffer,
            Err(_) => continue,
        };
        // Sin copiar muestra a muestra: los planos F32 se prestan tal cual
        // del buffer del decodificador; solo S16/S32 materializan la
        // conversión. Copiar todo era lo que hacía lento el análisis.
        match &decodificado {
            AudioBufferRef::F32(buffer) => {
                let contenedor = buffer.planes();
                let planos: Vec<&[f32]> = contenedor
                    .planes()
                    .iter()
                    .map(|plano| plano.as_ref())
                    .collect();
                acumular(
                    &planos,
                    por_ventana,
                    &mut indice,
                    &mut max,
                    &mut sumas,
                    &mut cuentas,
                );
            }
            AudioBufferRef::S16(buffer) => {
                let planos: Vec<Vec<f32>> = buffer
                    .planes()
                    .planes()
                    .iter()
                    .map(|plano| plano.as_ref().iter().map(|v| *v as f32 / 32768.0).collect())
                    .collect();
                let referencias: Vec<&[f32]> =
                    planos.iter().map(|plano| plano.as_slice()).collect();
                acumular(
                    &referencias,
                    por_ventana,
                    &mut indice,
                    &mut max,
                    &mut sumas,
                    &mut cuentas,
                );
            }
            AudioBufferRef::S32(buffer) => {
                let planos: Vec<Vec<f32>> = buffer
                    .planes()
                    .planes()
                    .iter()
                    .map(|plano| {
                        plano
                            .as_ref()
                            .iter()
                            .map(|v| *v as f32 / 2147483648.0)
                            .collect()
                    })
                    .collect();
                let referencias: Vec<&[f32]> =
                    planos.iter().map(|plano| plano.as_slice()).collect();
                acumular(
                    &referencias,
                    por_ventana,
                    &mut indice,
                    &mut max,
                    &mut sumas,
                    &mut cuentas,
                );
            }
            _ => continue,
        }
        if indice >= proximo_envio {
            while indice >= proximo_envio {
                proximo_envio += por_ventana * 200;
            }
            progreso(ProgresoWaveform::Parcial(instantanea(
                &max, &sumas, &cuentas,
            )));
        }
    }

    if max.is_empty() {
        return Err(ErrorWaveform("sin muestras de audio".into()));
    }
    Ok(instantanea(&max, &sumas, &cuentas))
}

/// Archivo de caché de un video: subcarpeta `waveform` de `dir_cache`, con
/// clave por ruta + tamaño + fecha de modificación. Si el archivo cambia,
/// la clave cambia y la entrada vieja simplemente deja de usarse.
fn ruta_cache(dir_cache: &Path, ruta: &Path) -> Option<PathBuf> {
    let meta = std::fs::metadata(ruta).ok()?;
    let modificado = meta
        .modified()
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?;
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut mezclar = |bytes: &[u8]| {
        for byte in bytes {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
    };
    mezclar(ruta.to_string_lossy().as_bytes());
    mezclar(&meta.len().to_le_bytes());
    mezclar(&modificado.as_nanos().to_le_bytes());
    Some(
        dir_cache
            .join("waveform")
            .join(format!("{hash:016x}.wavebin")),
    )
}

fn leer_cache(archivo: &Path) -> Option<Picos> {
    let bytes = std::fs::read(archivo).ok()?;
    // Formato: magia (8) + por_segundo (u32) + n (u64) + max (n×f32) + rms (n×f32), LE.
    let cabecera = 8 + 4 + 8;
    if bytes.len() < cabecera || &bytes[..8] != b"RODWAVE1" {
        return None;
    }
    let por_segundo = u32::from_le_bytes(bytes[8..12].try_into().ok()?);
    if por_segundo != POR_SEGUNDO {
        return None;
    }
    let n = usize::try_from(u64::from_le_bytes(bytes[12..20].try_into().ok()?)).ok()?;
    if bytes.len() != cabecera + n * 4 * 2 {
        return None;
    }
    let leer = |desde: usize| -> Vec<f32> {
        (0..n)
            .map(|i| {
                f32::from_le_bytes(bytes[desde + i * 4..desde + i * 4 + 4].try_into().unwrap())
            })
            .collect()
    };
    Some(Picos {
        por_segundo,
        max: leer(cabecera),
        rms: leer(cabecera + n * 4),
    })
}

fn escribir_cache(archivo: &Path, picos: &Picos) {
    let Some(padre) = archivo.parent() else {
        return;
    };
    if std::fs::create_dir_all(padre).is_err() {
        return;
    }
    let mut bytes = Vec::with_capacity(20 + picos.max.len() * 8);
    bytes.extend_from_slice(b"RODWAVE1");
    bytes.extend_from_slice(&picos.por_segundo.to_le_bytes());
    bytes.extend_from_slice(&(picos.max.len() as u64).to_le_bytes());
    for valor in picos.max.iter().chain(picos.rms.iter()) {
        bytes.extend_from_slice(&valor.to_le_bytes());
    }
    // Atómico por rename: un cierre a mitad no deja una caché a medias que
    // la próxima lectura tome por válida.
    let temporal = archivo.with_extension(format!("tmp{}", std::process::id()));
    if std::fs::write(&temporal, &bytes).is_ok() {
        let _ = std::fs::rename(&temporal, archivo);
    }
}

/// Borra la entrada de caché de un video (botón de regenerar): la próxima
/// apertura vuelve a decodificar. `true` si había algo que borrar.
pub fn invalidar_cache(dir_cache: &Path, ruta: &Path) -> bool {
    ruta_cache(dir_cache, ruta).is_some_and(|archivo| std::fs::remove_file(archivo).is_ok())
}

/// Lanza el análisis en un hilo y devuelve el canal de resultados. Con
/// `dir_cache` presente, los picos se reutilizan entre aperturas (clave por
/// ruta+tamaño+fecha del video) y el análisis completo se guarda al terminar;
/// sin él —o si la lectura falla— se decodifica como siempre. Durante la
/// decodificación se publican instantáneas parciales cada ~2 s de audio.
pub fn analizar_en_hilo(
    ruta: PathBuf,
    dir_cache: Option<PathBuf>,
) -> Receiver<Result<ProgresoWaveform, ErrorWaveform>> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        if let Some(dir) = &dir_cache
            && let Some(archivo) = ruta_cache(dir, &ruta)
            && let Some(picos) = leer_cache(&archivo)
        {
            let _ = tx.send(Ok(ProgresoWaveform::Completa(picos)));
            return;
        }
        let tx_parcial = tx.clone();
        let resultado = analizar_con_progreso(&ruta, &mut |progreso| {
            let _ = tx_parcial.send(Ok(progreso));
        });
        drop(tx_parcial);
        if let (Ok(picos), Some(dir)) = (&resultado, &dir_cache)
            && let Some(archivo) = ruta_cache(dir, &ruta)
        {
            escribir_cache(&archivo, picos);
        }
        let _ = tx.send(resultado.map(ProgresoWaveform::Completa));
    });
    rx
}

#[cfg(test)]
mod tests {
    use super::{POR_SEGUNDO, Picos, acumular};
    use std::path::PathBuf;

    fn dir_temporal(nombre: &str) -> PathBuf {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static CONTADOR: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "rod-wave-{}-{}-{nombre}",
            std::process::id(),
            CONTADOR.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&dir).expect("crea el temporal");
        dir
    }

    #[test]
    fn la_cache_de_picos_sobrevive_la_ida_y_vuelta() {
        let dir = dir_temporal("cache");
        let video = dir.join("clip.mp4");
        std::fs::write(&video, b"fake").expect("escribe el fake");
        let picos = Picos {
            por_segundo: POR_SEGUNDO,
            max: vec![0.1, 0.5, 0.25],
            rms: vec![0.05, 0.25, 0.1],
        };
        let archivo = super::ruta_cache(&dir, &video).expect("clave de caché");
        super::escribir_cache(&archivo, &picos);
        assert_eq!(super::leer_cache(&archivo), Some(picos.clone()));
        assert!(
            super::invalidar_cache(&dir, &video),
            "había una entrada que borrar"
        );
        assert_eq!(super::leer_cache(&archivo), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn la_clave_cambia_si_el_video_cambia() {
        let dir = dir_temporal("clave");
        let video = dir.join("clip.mp4");
        std::fs::write(&video, b"fake").expect("escribe el fake");
        let primera = super::ruta_cache(&dir, &video).expect("clave");
        std::fs::write(&video, b"fake-distinto-y-mas-largo").expect("reescribe");
        let segunda = super::ruta_cache(&dir, &video).expect("clave");
        assert_ne!(primera, segunda, "otro archivo, otra entrada de caché");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn el_estereo_avanza_una_ventana_por_frame() {
        let mono_datos = vec![0.5_f32; 2_000];
        let estereo_datos = [vec![0.5_f32; 2_000], vec![0.25_f32; 2_000]];
        let mono: Vec<&[f32]> = vec![&mono_datos];
        let estereo: Vec<&[f32]> = vec![&estereo_datos[0], &estereo_datos[1]];
        for muestras in [&mono, &estereo] {
            let (mut max, mut sumas, mut cuentas, mut indice) =
                (Vec::new(), Vec::new(), Vec::new(), 0_u64);
            acumular(
                muestras.as_slice(),
                100,
                &mut indice,
                &mut max,
                &mut sumas,
                &mut cuentas,
            );
            assert_eq!(indice, 2_000, "un frame por ventana, no uno por plano");
            assert_eq!(max.len(), 20, "2000 frames / 100 = 20 ventanas");
            assert_eq!(max[0], 0.5);
        }
    }
}
