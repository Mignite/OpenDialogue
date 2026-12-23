//! Preferencias persistentes: distribución, idioma y atajos.
//!
//! Se guardan en `preferencias.json` dentro de la carpeta de configuración
//! del sistema (`rutas::carpeta_config`) con escritura atómica. Un archivo roto
//! o de otra versión cae a los valores de fábrica sin impedir que arranque.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::comandos::{Atajo, Comando, MapaAtajos};
use crate::textos::Idioma;

/// Representación serializada de una combinación (sin `egui::Key`, que no
/// tiene serde activado en este workspace).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AtajoGuardado {
    pub tecla: String,
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
struct Datos {
    ancho_panel: f32,
    alto_timeline: f32,
    panel_visible: bool,
    snap: bool,
    seguir: bool,
    preset_abierto: Option<String>,
    idioma: String,
    atajos: Vec<(String, AtajoGuardado)>,
    cps_avisos: bool,
    cps_limite: f32,
}

impl Default for Datos {
    fn default() -> Self {
        Self {
            ancho_panel: 320.0,
            alto_timeline: 260.0,
            panel_visible: true,
            snap: true,
            seguir: false,
            preset_abierto: None,
            idioma: "en".into(),
            atajos: MapaAtajos::por_defecto().guardadas(),
            cps_avisos: true,
            cps_limite: crate::ui::tema::CPS_MAXIMO,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Preferencias {
    pub ancho_panel: f32,
    pub alto_timeline: f32,
    pub panel_visible: bool,
    pub snap: bool,
    pub seguir: bool,
    pub preset_abierto: Option<String>,
    pub idioma: Idioma,
    pub atajos: MapaAtajos,
    /// Marca (ámbar) y filtro de CPS alto en la lista y la barra de texto.
    pub cps_avisos: bool,
    /// Umbral de CPS alto: por encima, una línea se lee demasiado rápido.
    pub cps_limite: f32,
}

impl Default for Preferencias {
    fn default() -> Self {
        Self {
            ancho_panel: Datos::default().ancho_panel,
            alto_timeline: Datos::default().alto_timeline,
            panel_visible: true,
            snap: true,
            seguir: false,
            preset_abierto: None,
            idioma: Idioma::default(),
            atajos: MapaAtajos::por_defecto(),
            cps_avisos: true,
            cps_limite: crate::ui::tema::CPS_MAXIMO,
        }
    }
}

/// Acota el límite de CPS leído del disco. Un valor no finito (JSON corrupto)
/// no se deja pasar: `NaN.clamp` devuelve NaN y rompería el slider y el marcado.
fn limite_cps(valor: f32) -> f32 {
    if valor.is_finite() {
        valor.clamp(5.0, 60.0)
    } else {
        crate::ui::tema::CPS_MAXIMO
    }
}

impl Preferencias {
    /// Ruta canónica. No se cambia: moverla huérfanaría recientes y presets.
    pub fn ruta() -> PathBuf {
        crate::rutas::archivo_config("preferencias.json")
    }

    pub fn cargar() -> Self {
        Self::cargar_en(&Self::ruta())
    }

    pub fn cargar_en(ruta: &Path) -> Self {
        let Ok(texto) = std::fs::read_to_string(ruta) else {
            return Self::default();
        };
        let Ok(datos) = serde_json::from_str::<Datos>(&texto) else {
            return Self::default();
        };
        Self {
            ancho_panel: datos.ancho_panel,
            alto_timeline: datos.alto_timeline,
            panel_visible: datos.panel_visible,
            snap: datos.snap,
            seguir: datos.seguir,
            preset_abierto: datos.preset_abierto,
            idioma: if datos.idioma == "es" {
                Idioma::Es
            } else {
                Idioma::En
            },
            atajos: MapaAtajos::desde_guardadas(&datos.atajos),
            cps_avisos: datos.cps_avisos,
            // Un valor corrupto no debe romper el marcado: se acota.
            cps_limite: limite_cps(datos.cps_limite),
        }
    }

    pub fn guardar(&self) -> std::io::Result<()> {
        self.guardar_en(&Self::ruta())
    }

    pub fn guardar_en(&self, ruta: &Path) -> std::io::Result<()> {
        let datos = Datos {
            ancho_panel: self.ancho_panel,
            alto_timeline: self.alto_timeline,
            panel_visible: self.panel_visible,
            snap: self.snap,
            seguir: self.seguir,
            preset_abierto: self.preset_abierto.clone(),
            idioma: match self.idioma {
                Idioma::Es => "es".into(),
                Idioma::En => "en".into(),
            },
            atajos: self.atajos.guardadas(),
            cps_avisos: self.cps_avisos,
            cps_limite: self.cps_limite,
        };
        let texto = serde_json::to_string_pretty(&datos)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        crate::escritura::atomica(ruta, texto.as_bytes())
    }

    pub fn atajo(&self, comando: Comando) -> Option<Atajo> {
        self.atajos.atajo(comando)
    }
}

#[cfg(test)]
mod tests {
    use super::Preferencias;

    #[test]
    fn guardar_dos_veces_reemplaza_el_archivo_anterior() {
        let ruta = std::env::temp_dir().join(format!("rod-prefs-{}.json", std::process::id()));
        let mut prefs = Preferencias::default();
        prefs.guardar_en(&ruta).expect("primera escritura");
        prefs.ancho_panel = 400.0;
        prefs.guardar_en(&ruta).expect("reemplaza la primera");
        assert_eq!(Preferencias::cargar_en(&ruta).ancho_panel, 400.0);
        assert!(!ruta.with_extension("tmp").exists(), "queda el temporal");
        let _ = std::fs::remove_file(ruta);
    }

    #[test]
    fn el_limite_de_cps_se_guarda_y_los_archivos_viejos_caen_al_default() {
        let ruta = std::env::temp_dir().join(format!("rod-prefs-cps-{}.json", std::process::id()));
        let mut prefs = Preferencias::default();
        assert_eq!(prefs.cps_limite, super::super::ui::tema::CPS_MAXIMO);
        assert!(prefs.cps_avisos);
        prefs.cps_limite = 25.0;
        prefs.cps_avisos = false;
        prefs.guardar_en(&ruta).expect("escritura");
        let cargadas = Preferencias::cargar_en(&ruta);
        assert_eq!(cargadas.cps_limite, 25.0);
        assert!(!cargadas.cps_avisos);
        let _ = std::fs::remove_file(&ruta);

        // Un JSON viejo sin los campos nuevos conserva los defaults.
        let viejo =
            std::env::temp_dir().join(format!("rod-prefs-viejo-{}.json", std::process::id()));
        std::fs::write(&viejo, "{\"ancho_panel\": 300.0}").expect("json viejo");
        let cargadas = Preferencias::cargar_en(&viejo);
        assert_eq!(cargadas.cps_limite, super::super::ui::tema::CPS_MAXIMO);
        assert!(cargadas.cps_avisos);
        let _ = std::fs::remove_file(&viejo);

        // Un límite corrupto se acota en vez de romper el marcado.
        let roto = std::env::temp_dir().join(format!("rod-prefs-roto-{}.json", std::process::id()));
        std::fs::write(&roto, "{\"cps_limite\": -3.0}").expect("json roto");
        assert!(Preferencias::cargar_en(&roto).cps_limite >= 5.0);
        let _ = std::fs::remove_file(&roto);
    }

    #[test]
    fn un_limite_no_finito_cae_al_maximo_en_vez_de_propagarse() {
        // `NaN.clamp(5, 60)` devuelve NaN: dejarlo pasar rompe el slider.
        assert_eq!(
            super::limite_cps(f32::NAN),
            super::super::ui::tema::CPS_MAXIMO
        );
        assert_eq!(
            super::limite_cps(f32::INFINITY),
            super::super::ui::tema::CPS_MAXIMO
        );
        assert_eq!(
            super::limite_cps(f32::NEG_INFINITY),
            super::super::ui::tema::CPS_MAXIMO
        );
        assert_eq!(super::limite_cps(0.0), 5.0);
        assert_eq!(super::limite_cps(100.0), 60.0);
        assert_eq!(super::limite_cps(25.0), 25.0);
    }
}
