//! Color efectivo de un hablante en la UI.

use crate::{Hablante, PresetAss};

// La identidad visual sale del preset asignado (ver `color_identidad`); la
// paleta de doce muestras accesibles sobre fondo oscuro es el respaldo para
// proyectos viejos sin preset. El azul de acento queda reservado.
pub fn paleta_identidad() -> &'static [&'static str] {
    &[
        "#FF6B4A", "#FFB020", "#C8E02B", "#34D36B", "#00C9A7", "#22D3EE", "#4FA8FF", "#6C7BFF",
        "#8F6BFF", "#D86BFF", "#FF4FA3", "#FF5C7A",
    ]
}

/// ¿Es este hex una de las doce muestras? Se compara sin distinción de caso.
pub fn es_color_de_paleta(hex: &str) -> bool {
    paleta_identidad()
        .iter()
        .any(|paleta| paleta.eq_ignore_ascii_case(hex.trim()))
}

/// Color de identidad en la UI: el color principal del preset asignado (el
/// mismo con que se pinta su texto en el `.ass`), para que el hablante se
/// reconozca por el color con el que habla; dos hablantes con el mismo
/// estilo comparten color a propósito. Sin preset válido manda el color de
/// paleta guardado en proyectos viejos; si tampoco hay, el de la paleta por
/// posición. Determinista y sin campo nuevo en el `.cdp`.
pub fn color_identidad(hablante: &Hablante, indice: usize, presets: &[PresetAss]) -> String {
    if let Some(color) = hablante
        .preset_id
        .as_deref()
        .and_then(|id| presets.iter().find(|preset| preset.id == id))
        .map(|preset| preset.color.trim())
        .filter(|color| !color.is_empty())
    {
        return color.to_string();
    }
    if es_color_de_paleta(&hablante.color) {
        return paleta_identidad()
            .iter()
            .copied()
            .find(|paleta| paleta.eq_ignore_ascii_case(hablante.color.trim()))
            .unwrap_or(paleta_identidad()[0])
            .to_string();
    }
    paleta_identidad()[indice % paleta_identidad().len()].to_string()
}

pub fn color_hablante(hablante: &Hablante, presets: &[PresetAss]) -> String {
    hablante
        .preset_id
        .as_deref()
        .and_then(|id| presets.iter().find(|preset| preset.id == id))
        .map_or_else(|| "#FFFFFF".to_string(), |preset| preset.color.clone())
}

#[cfg(test)]
mod tests {
    use super::color_hablante;
    use crate::{Hablante, PresetAss, preset_por_defecto};

    // Casos portados de `__tests__/colorHablante.test.ts`, uno por `it`.

    fn hablante(preset_id: Option<&str>, color: &str) -> Hablante {
        Hablante {
            id: "sp1".into(),
            nombre: "Ana".into(),
            tecla: "1".into(),
            color: color.into(),
            preset_id: preset_id.map(str::to_string),
        }
    }

    fn rojo() -> PresetAss {
        PresetAss {
            id: "p-rojo".into(),
            nombre: "Rojo".into(),
            color: "#E85D4E".into(),
            ..preset_por_defecto()
        }
    }

    fn azul() -> PresetAss {
        PresetAss {
            id: "p-azul".into(),
            nombre: "Azul".into(),
            color: "#4EA8E8".into(),
            ..preset_por_defecto()
        }
    }

    #[test]
    fn without_a_preset_it_returns_white() {
        assert_eq!(color_hablante(&hablante(None, "#E85D4E"), &[]), "#FFFFFF");
    }

    #[test]
    fn without_a_preset_id_it_returns_white_even_with_presets() {
        assert_eq!(
            color_hablante(&hablante(None, "#E85D4E"), &[rojo(), azul()]),
            "#FFFFFF"
        );
    }

    #[test]
    fn an_id_that_does_not_exist_returns_white() {
        assert_eq!(
            color_hablante(&hablante(Some("p-fantasma"), "#E85D4E"), &[rojo()]),
            "#FFFFFF"
        );
    }

    #[test]
    fn with_a_preset_it_returns_the_preset_color_not_the_saved_one() {
        assert_eq!(
            color_hablante(&hablante(Some("p-azul"), "#E85D4E"), &[rojo(), azul()]),
            "#4EA8E8"
        );
    }

    #[test]
    fn ignores_the_speaker_color_completely() {
        assert_eq!(
            color_hablante(&hablante(Some("p-rojo"), "#FF00FF"), &[rojo()]),
            "#E85D4E"
        );
    }

    #[test]
    fn the_default_preset_is_white() {
        let por_defecto = preset_por_defecto();
        assert_eq!(
            color_hablante(&hablante(Some(&por_defecto.id), "#E85D4E"), &[por_defecto]),
            "#FFFFFF"
        );
    }

    fn hablante_color(color: Option<&str>) -> Hablante {
        hablante(None, color.unwrap_or(""))
    }

    #[test]
    fn la_paleta_tiene_doce_colores_unicos_y_ninguno_es_el_acento() {
        use super::paleta_identidad;

        let paleta = paleta_identidad();
        assert_eq!(paleta.len(), 12);
        let mut vistos = std::collections::HashSet::new();
        for color in paleta {
            assert!(vistos.insert(*color), "{color} repetido");
            assert_ne!(*color, "#3B8EFF");
        }
    }

    #[test]
    fn un_color_de_paleta_guardado_manda_sobre_el_indice() {
        use super::color_identidad;

        let h = hablante_color(Some("#FF4FA3"));
        assert_eq!(color_identidad(&h, 0, &[]), "#FF4FA3");
        assert_eq!(color_identidad(&h, 5, &[]), "#FF4FA3");
    }

    #[test]
    fn un_color_invalido_o_blanco_cae_al_indice_sin_repetir_en_los_doce_primeros() {
        use super::{color_identidad, es_color_de_paleta};

        for i in 0..12 {
            let color = color_identidad(&hablante_color(None), i, &[]);
            assert!(es_color_de_paleta(&color));
            assert_ne!(
                color,
                color_identidad(&hablante_color(None), (i + 1) % 12, &[])
            );
        }
        assert_eq!(
            color_identidad(&hablante_color(None), 12, &[]),
            color_identidad(&hablante_color(None), 0, &[])
        );
    }

    #[test]
    fn el_color_del_preset_manda_sobre_la_paleta_guardada_y_el_indice() {
        use super::color_identidad;

        // Con preset azul, la identidad es su color principal aunque el
        // campo viejo guarde otro de paleta.
        let h = hablante(Some("p-azul"), "#FF4FA3");
        assert_eq!(color_identidad(&h, 0, &[rojo(), azul()]), "#4EA8E8");
    }

    #[test]
    fn sin_preset_o_con_un_id_que_no_existe_manda_la_paleta() {
        use super::color_identidad;

        let sin_preset = hablante(None, "#FF4FA3");
        assert_eq!(color_identidad(&sin_preset, 2, &[rojo()]), "#FF4FA3");

        let fantasma = hablante(Some("p-fantasma"), "#FF4FA3");
        assert_eq!(color_identidad(&fantasma, 2, &[rojo()]), "#FF4FA3");
    }

    #[test]
    fn un_preset_con_color_vacio_cae_a_la_paleta() {
        use super::color_identidad;

        let vacio = PresetAss {
            id: "p-vacio".into(),
            nombre: "Vacío".into(),
            color: String::new(),
            ..preset_por_defecto()
        };
        let h = hablante(Some("p-vacio"), "#FF4FA3");
        assert_eq!(color_identidad(&h, 0, &[vacio]), "#FF4FA3");
    }
}
