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

#[derive(Debug, Clone)]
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

/// Decodifica la primera pista de audio y acumula máximo y RMS por décima de
/// segundo. Un archivo sin audio, roto o con códec no soportado da error.
pub fn analizar(ruta: &Path) -> Result<Picos, ErrorWaveform> {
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
    }

    if max.is_empty() {
        return Err(ErrorWaveform("sin muestras de audio".into()));
    }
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
    Ok(Picos {
        por_segundo: POR_SEGUNDO,
        max,
        rms,
    })
}

/// Lanza el análisis en un hilo y devuelve el canal de resultados.
pub fn analizar_en_hilo(ruta: PathBuf) -> Receiver<Result<Picos, ErrorWaveform>> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let _ = tx.send(analizar(&ruta));
    });
    rx
}

#[cfg(test)]
mod tests {
    use super::acumular;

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
