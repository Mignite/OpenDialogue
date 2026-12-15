use crate::{Caption, Hablante, PresetAss};
use serde::{Deserialize, Serialize};

/// El proyecto tal como lo guarda el oráculo (`Proyecto` de `src-tauri`): las
/// claves son las mismas para que un `.cdp` guardado por la app Tauri abra aquí
/// y al revés. `playhead` es lo único que puede faltar en un archivo viejo.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Proyecto {
    pub ruta_video: String,
    pub hablantes: Vec<Hablante>,
    pub captions: Vec<Caption>,
    /// Copias de los estilos que usan los hablantes, dentro del propio proyecto:
    /// un `.cdp` se basta a sí mismo y no depende del archivo global de presets.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub presets: Vec<PresetAss>,
    /// Vista del timeline guardada en el proyecto (altura de carril y
    /// filtro de vacías). `None` en proyectos viejos: la app usa sus defaults.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vista: Option<VistaProyecto>,
    #[serde(default)]
    pub playhead: f64,
}

/// Vista del timeline persistida en el proyecto. Los valores son texto para
/// no acoplar el núcleo al enum de UI: la app traduce con fallback al default.
/// `escala` (segundos por píxel) e `inicio` (segundo en el borde izquierdo)
/// son opcionales: un `.cdp` viejo sin ellos abre con el encaje por defecto.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VistaProyecto {
    pub altura_pista: String,
    pub ocultar_vacios: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub escala: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inicio: Option<f64>,
}

pub type Preset = PresetAss;

impl Proyecto {
    pub fn nuevo(ruta_video: impl Into<String>) -> Self {
        Self {
            ruta_video: ruta_video.into(),
            hablantes: Vec::new(),
            captions: Vec::new(),
            presets: Vec::new(),
            vista: None,
            playhead: 0.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Proyecto;

    #[test]
    fn starts_with_an_empty_editable_project() {
        let project = Proyecto::nuevo("video.mp4");
        assert_eq!(project.ruta_video, "video.mp4");
        assert!(project.hablantes.is_empty());
        assert!(project.captions.is_empty());
        assert_eq!(project.playhead, 0.0);
    }
}
