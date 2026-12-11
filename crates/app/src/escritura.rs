//! Escritura de archivos de configuración y proyecto sin ventana de
//! corrupción.
//!
//! Los cinco sitios que guardan JSON (presets, preferencias, recientes,
//! recovery y proyecto) repetían `write` + `rename`. Un temporal con nombre
//! fijo se pisa entre dos instancias de la app, y sin `sync_all` un corte de
//! corriente puede dejar el archivo renombrado pero vacío.

use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

/// Escribe `contenido` en `ruta` de forma atómica y duradera: temporal único
/// en la misma carpeta, `sync_all` antes del rename y limpieza si algo falla.
/// El rename reemplaza el destino (en Windows lo hace `MoveFileEx`).
pub fn atomica(ruta: &Path, contenido: &[u8]) -> std::io::Result<()> {
    static CONTADOR: AtomicU64 = AtomicU64::new(0);
    if let Some(carpeta) = ruta.parent() {
        std::fs::create_dir_all(carpeta)?;
    }
    let temporal = ruta.with_extension(format!(
        "tmp-{}-{}",
        std::process::id(),
        CONTADOR.fetch_add(1, Ordering::Relaxed)
    ));
    let resultado = (|| {
        let mut archivo = std::fs::File::create(&temporal)?;
        archivo.write_all(contenido)?;
        archivo.sync_all()?;
        drop(archivo);
        std::fs::rename(&temporal, ruta)
    })();
    if resultado.is_err() {
        let _ = std::fs::remove_file(&temporal);
    }
    resultado
}

#[cfg(test)]
mod tests {
    use super::atomica;

    #[test]
    fn reemplaza_el_archivo_y_no_deja_temporales() {
        let carpeta = std::env::temp_dir().join(format!("rod-escritura-{}", std::process::id()));
        let ruta = carpeta.join("datos.json");
        atomica(&ruta, b"primero").expect("escribe");
        atomica(&ruta, b"segundo").expect("reemplaza");
        assert_eq!(std::fs::read(&ruta).unwrap(), b"segundo");
        let sobrantes: Vec<_> = std::fs::read_dir(&carpeta)
            .unwrap()
            .filter_map(Result::ok)
            .map(|entrada| entrada.file_name().to_string_lossy().into_owned())
            .filter(|nombre| nombre.contains(".tmp-"))
            .collect();
        assert!(sobrantes.is_empty(), "temporales tirados: {sobrantes:?}");
        std::fs::remove_dir_all(carpeta).expect("limpia");
    }
}
