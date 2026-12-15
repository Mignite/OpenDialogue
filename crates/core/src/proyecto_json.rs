//! El `.cdp`: un proyecto como JSON.
//!
//! Formato y nombres de clave son los del oráculo (`src-tauri/src/lib.rs`,
//! `guardar_proyecto`/`cargar_proyecto`): `{ ruta_video, hablantes, captions,
//! playhead }` con `presetId` en el hablante y `hablante_id` en el caption. Un
//! archivo guardado por cualquiera de las dos apps abre en la otra, que es lo
//! que permite seguir usando la Tauri mientras esta crece.
//!
//! Aquí solo hay texto ↔ struct; el disco lo toca `rod-app`. Bonito (2 espacios)
//! porque el archivo se versiona con git y se lee a mano.

use serde_json::Error;

use crate::Proyecto;

pub fn a_json(proyecto: &Proyecto) -> Result<String, Error> {
    let mut texto = serde_json::to_string_pretty(proyecto)?;
    // `serde_json` no cierra con \n; git y los editores sí lo esperan, y el
    // oráculo escribe el archivo sin él (una diferencia de un byte inofensiva).
    texto.push('\n');
    Ok(texto)
}

pub fn desde_json(texto: &str) -> Result<Proyecto, Error> {
    serde_json::from_str(texto)
}

#[cfg(test)]
mod tests {
    use super::{a_json, desde_json};
    use crate::{
        Caption, Hablante, OrigenPlantilla, PresetAss, Proyecto, VistaProyecto, preset_por_defecto,
    };

    fn proyecto() -> Proyecto {
        Proyecto {
            ruta_video: "C:/videos/clip.mp4".into(),
            hablantes: vec![Hablante {
                id: "sp-1".into(),
                nombre: "Ana".into(),
                tecla: "1".into(),
                color: "#3B82F6".into(),
                preset_id: Some("p-1".into()),
            }],
            captions: vec![Caption {
                id: "cap-1".into(),
                inicio: 1.0,
                fin: 2.5,
                texto: "Hola, ¿qué tal?".into(),
                hablante_id: Some("sp-1".into()),
            }],
            presets: vec![],
            vista: None,
            playhead: 7.25,
        }
    }

    #[test]
    fn una_vista_vieja_sin_zoom_cae_a_none() {
        // `.cdp` guardado antes de persistir escala/inicio: debe abrir con
        // el fallback por defecto, no fallar.
        let texto = r#"{
  "ruta_video": "C:/videos/clip.mp4",
  "hablantes": [],
  "captions": [],
  "vista": { "alturaPista": "grande", "ocultarVacios": true },
  "playhead": 0
}"#;
        let proyecto = desde_json(texto).expect("deserializa una vista vieja");
        let vista = proyecto.vista.expect("trae vista");
        assert_eq!(vista.escala, None);
        assert_eq!(vista.inicio, None);
    }

    #[test]
    fn ida_y_vuelta_sin_perder_nada() {
        let original = proyecto();
        let texto = a_json(&original).expect("serializa");
        let vuelta = desde_json(&texto).expect("deserializa");
        assert_eq!(vuelta, original);
    }

    #[test]
    fn las_claves_son_las_del_oraculo() {
        let texto = a_json(&proyecto()).expect("serializa");
        for clave in [
            "\"ruta_video\"",
            "\"hablantes\"",
            "\"captions\"",
            "\"playhead\"",
            "\"hablante_id\"",
            "\"presetId\"",
        ] {
            assert!(texto.contains(clave), "falta {clave} en\n{texto}");
        }
        // `preset_id` en snake_case sería un archivo que el oráculo no lee.
        assert!(!texto.contains("\"preset_id\""));
    }

    #[test]
    fn es_json_bonito_y_termina_en_salto() {
        let texto = a_json(&proyecto()).expect("serializa");
        assert!(texto.starts_with("{\n  \"ruta_video\""));
        // git y los editores esperan un archivo de texto que acabe en \n.
        assert!(texto.ends_with('\n'));
    }

    #[test]
    fn un_proyecto_viejo_sin_preset_ni_playhead_carga() {
        // Lo que guardaba la app antes de tener presets de estilo.
        let viejo = r##"{
            "ruta_video": "v.mp4",
            "hablantes": [
                {"id": "h1", "nombre": "A", "tecla": "1", "color": "#fff"}
            ],
            "captions": [
                {"id": "c1", "inicio": 0.0, "fin": 1.0, "texto": "x", "hablante_id": null}
            ]
        }"##;
        let proyecto = desde_json(viejo).expect("un archivo viejo carga");
        assert_eq!(proyecto.playhead, 0.0);
        assert!(proyecto.presets.is_empty());
        assert!(
            proyecto.vista.is_none(),
            "sin vista guardada: la app usa defaults"
        );
        assert_eq!(proyecto.hablantes[0].preset_id, None);
        assert_eq!(proyecto.captions[0].hablante_id, None);
    }

    #[test]
    fn los_presets_incrustados_viajan_en_el_json_y_conservan_su_origen() {
        let mut proyecto = proyecto();
        proyecto.presets = vec![PresetAss {
            id: "local-1".into(),
            nombre: "Neón".into(),
            fontname: "Playball".into(),
            fontsize: 48.0,
            color: "#d004d2".into(),
            outline_color: "#000000".into(),
            outline: 3.0,
            shadow: 1.0,
            alignment: 2,
            margin_l: 10,
            margin_r: 10,
            margin_v: 40,
            bold: false,
            italic: true,
            origin: Some(OrigenPlantilla {
                plantilla_id: "tpl-neon".into(),
                nombre_biblioteca: "Neón".into(),
                rev: 3,
                huella: 12345,
            }),
        }];
        proyecto.vista = Some(VistaProyecto {
            altura_pista: "pequena".into(),
            ocultar_vacios: true,
            escala: Some(0.005),
            inicio: Some(3.25),
        });
        let texto = a_json(&proyecto).expect("serializa");
        assert!(texto.contains("\"presets\""), "{texto}");
        assert!(texto.contains("\"origin\""), "{texto}");
        assert!(texto.contains("\"plantillaId\""), "{texto}");
        assert_eq!(desde_json(&texto).expect("deserializa"), proyecto);
    }

    #[test]
    fn la_biblioteca_viaja_y_una_version_desconocida_cae_a_vacia() {
        use crate::{Biblioteca, PlantillaEstilo};

        let mut biblioteca = Biblioteca::default();
        biblioteca.plantillas_estilo.push(PlantillaEstilo {
            preset: preset_por_defecto(),
            rev: 2,
            creado: 1.0,
            actualizado: 2.0,
            ultimo_uso: 3.0,
        });
        biblioteca.plantillas_estilo.push(PlantillaEstilo {
            preset: preset_por_defecto(),
            rev: 3,
            creado: 1.0,
            actualizado: 2.0,
            ultimo_uso: 3.0,
        });
        let texto = crate::biblioteca_a_json(&biblioteca).expect("serializa la biblioteca");
        assert!(texto.contains("\"version\""), "{texto}");
        assert_eq!(crate::biblioteca_desde_json(Some(&texto)), biblioteca);
        // Una entrada rota (sin `rev`) se descarta sin tumbar las demás.
        let mut valor: serde_json::Value = serde_json::from_str(&texto).expect("json válido");
        valor["plantillasEstilo"].as_array_mut().expect("array")[0]
            .as_object_mut()
            .expect("objeto")
            .remove("rev");
        let leida = crate::biblioteca_desde_json(Some(&valor.to_string()));
        assert_eq!(
            leida.plantillas_estilo.len(),
            1,
            "la entrada rota se descarta y la válida queda"
        );
        assert_eq!(leida.plantillas_estilo[0].rev, 3);
        assert!(crate::biblioteca_es_incompatible(Some("{\"version\":99}")));
        assert!(!crate::biblioteca_es_incompatible(Some(&texto)));
        assert!(!crate::biblioteca_es_incompatible(None));
        assert_eq!(
            crate::biblioteca_desde_json(Some("{\"version\":99,\"plantillasEstilo\":[]}")),
            Biblioteca::default()
        );
        assert_eq!(crate::biblioteca_desde_json(None), Biblioteca::default());
        assert_eq!(
            crate::biblioteca_desde_json(Some("{no es json")),
            Biblioteca::default()
        );
    }

    #[test]
    fn un_json_roto_es_un_error_y_no_un_panico() {
        assert!(desde_json("{\"ruta_video\": ").is_err());
        assert!(desde_json("[]").is_err(), "una lista no es un proyecto");
    }
}
