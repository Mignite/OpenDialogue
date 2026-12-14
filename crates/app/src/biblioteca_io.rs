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

/// Fusiona una biblioteca importada en la actual y devuelve cuántas
/// plantillas entraron. Nunca pisa una entrada existente: si el id ya está,
/// la importada recibe uno nuevo; si el nombre ya está, se renumera con
/// `nombre_libre` (los nombres de plantilla son independientes por tipo).
pub fn fusionar_biblioteca(destino: &mut Biblioteca, origen: Biblioteca) -> usize {
    let mut anadidas = 0;
    for mut entrada in origen.plantillas_estilo {
        if destino
            .plantillas_estilo
            .iter()
            .any(|existente| existente.preset.id == entrada.preset.id)
        {
            entrada.preset.id = rod_core::nuevo_preset().id;
        }
        let nombres: Vec<String> = destino
            .plantillas_estilo
            .iter()
            .map(|existente| existente.preset.nombre.clone())
            .collect();
        entrada.preset.nombre = rod_core::nombre_libre(&entrada.preset.nombre, &nombres);
        destino.plantillas_estilo.push(entrada);
        anadidas += 1;
    }
    for mut entrada in origen.plantillas_hablante {
        if destino
            .plantillas_hablante
            .iter()
            .any(|existente| existente.id == entrada.id)
        {
            entrada.id = rod_core::nuevo_preset()
                .id
                .replacen("preset-", "hablante-", 1);
        }
        let nombres: Vec<String> = destino
            .plantillas_hablante
            .iter()
            .map(|existente| existente.name.clone())
            .collect();
        entrada.name = rod_core::nombre_libre(&entrada.name, &nombres);
        destino.plantillas_hablante.push(entrada);
        anadidas += 1;
    }
    for mut entrada in origen.sets_hablantes {
        if destino
            .sets_hablantes
            .iter()
            .any(|existente| existente.id == entrada.id)
        {
            entrada.id = rod_core::nuevo_preset().id.replacen("preset-", "set-", 1);
        }
        let nombres: Vec<String> = destino
            .sets_hablantes
            .iter()
            .map(|existente| existente.nombre.clone())
            .collect();
        entrada.nombre = rod_core::nombre_libre(&entrada.nombre, &nombres);
        destino.sets_hablantes.push(entrada);
        anadidas += 1;
    }
    anadidas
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
    fn fusionar_no_pisa_ids_y_renumera_nombres_duplicados() {
        use rod_core::{Biblioteca, PlantillaEstilo};
        let mut destino = Biblioteca::default();
        destino.plantillas_estilo.push(PlantillaEstilo {
            preset: rod_core::preset_por_defecto(),
            rev: 1,
            creado: 0.0,
            actualizado: 0.0,
            ultimo_uso: 0.0,
        });
        let mut origen = Biblioteca::default();
        // Mismo id y mismo nombre que la entrada destino: debe entrar con id
        // nuevo y nombre renumerado, sin tocar la existente.
        origen.plantillas_estilo.push(PlantillaEstilo {
            preset: rod_core::preset_por_defecto(),
            rev: 5,
            creado: 0.0,
            actualizado: 0.0,
            ultimo_uso: 0.0,
        });
        let anadidas = super::fusionar_biblioteca(&mut destino, origen);
        assert_eq!(anadidas, 1);
        assert_eq!(destino.plantillas_estilo.len(), 2);
        assert_eq!(destino.plantillas_estilo[0].rev, 1);
        assert_ne!(
            destino.plantillas_estilo[1].preset.id,
            destino.plantillas_estilo[0].preset.id
        );
        assert_eq!(destino.plantillas_estilo[1].preset.nombre, "Default 2");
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
