//! La biblioteca global de plantillas en disco: `biblioteca.json` dentro de
//! la carpeta de configuración del sistema (`rutas::carpeta_config`), junto
//! a `presets_ass.json` y `preferencias.json`. Aquí solo viven la ruta y la
//! E/S; el formato lo define `rod_core::biblioteca`.
//!
//! Leer nunca falla: un archivo ausente, corrupto o de otra versión cae a
//! una biblioteca vacía, porque la app tiene que abrir siempre. Y escribir
//! es atómico (tmp + `rename`): un crash a mitad no deja un JSON truncado.

use std::path::{Path, PathBuf};

use rod_core::{Biblioteca, biblioteca_a_json, biblioteca_desde_json};

/// `biblioteca.json` dentro de la carpeta de configuración del sistema.
pub fn ruta() -> PathBuf {
    crate::rutas::archivo_config("biblioteca.json")
}

/// Biblioteca del archivo. Cualquier problema devuelve la vacía.
pub fn leer(ruta: &Path) -> Biblioteca {
    let texto = std::fs::read_to_string(ruta).ok();
    biblioteca_desde_json(texto.as_deref())
}

/// Escribe la biblioteca con `tmp` + `rename` (ver `escritura::atomica`).
pub fn escribir(ruta: &Path, biblioteca: &Biblioteca) -> std::io::Result<()> {
    let texto = biblioteca_a_json(biblioteca)
        .map_err(|error| std::io::Error::new(std::io::ErrorKind::InvalidData, error))?;
    crate::escritura::atomica(ruta, texto.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::{escribir, leer};

    #[test]
    fn escribir_y_leer_devuelve_la_misma_biblioteca() {
        let ruta = std::env::temp_dir().join(format!(
            "rod-biblioteca-{}-ida-vuelta.json",
            std::process::id()
        ));
        let mut biblioteca = rod_core::Biblioteca::default();
        biblioteca
            .plantillas_estilo
            .push(rod_core::PlantillaEstilo {
                preset: rod_core::preset_por_defecto(),
                rev: 2,
                creado: 1.0,
                actualizado: 2.0,
                ultimo_uso: 3.0,
            });
        escribir(&ruta, &biblioteca).expect("escribe");
        assert_eq!(leer(&ruta), biblioteca);
        assert!(!ruta.with_extension("tmp").exists());
        std::fs::remove_file(&ruta).expect("limpia");
    }

    #[test]
    fn sin_archivo_devuelve_la_vacia() {
        let ruta = std::env::temp_dir().join(format!(
            "rod-biblioteca-{}-inexistente.json",
            std::process::id()
        ));
        assert_eq!(leer(&ruta), rod_core::Biblioteca::default());
    }
}
