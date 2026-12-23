//! Pantalla de arranque: arrastrar video, abrir proyecto, recientes y recovery.
//!
//! No conoce mpv ni el editor: solo decide qué quiere hacer el usuario.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use crate::recientes::Reciente;
use crate::recovery_io::AvisoRecovery;
use crate::tarea::Tarea;
use crate::thumbnail;

/// Lo que la vista necesita para dibujarse. Los recientes ya vienen resueltos
/// (metadata leída del `.cdp` al arrancar); aquí no se toca ningún archivo.
/// Criterio de orden de las tarjetas de recientes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OrdenRecientes {
    /// Fecha de modificación, de más reciente a más viejo (el orden del índice).
    #[default]
    Recientes,
    Nombre,
    Lineas,
}

/// Aviso de la pantalla de inicio. Lo que necesita traducción se guarda como
/// dato (la ruta) y la vista lo compone con `Textos`: el modelo no conoce el
/// idioma.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Aviso {
    /// Mensaje ya compuesto (errores de apertura que vienen del sistema).
    Texto(String),
    /// Se intentó abrir un archivo que no es un video soportado.
    ArchivoInvalido(PathBuf),
}

impl From<String> for Aviso {
    fn from(texto: String) -> Self {
        Self::Texto(texto)
    }
}

/// Resultado de la decodificación que deja el hilo de la miniatura.
#[derive(Default)]
pub enum CargaMiniatura {
    /// El hilo todavía no terminó.
    #[default]
    Pendiente,
    /// Imagen decodificada, lista para subir a la GPU.
    Lista(egui::ColorImage),
    /// No se pudo decodificar: la tarjeta pasa a `Ausente` y no reintenta.
    Fallo,
}

/// Miniatura de una tarjeta reciente. El PNG se decodifica en un hilo y la
/// textura se sube cuando llega: `image::open` en el hilo de la UI congelaba
/// el frame con muchos recientes.
#[derive(Clone)]
pub enum Miniatura {
    /// Se comprobó el disco y no hay PNG: no se vuelve a mirar cada frame.
    Ausente,
    /// Decodificación en curso; el hilo deja aquí el resultado y pide repintado.
    Cargando(Arc<Mutex<CargaMiniatura>>),
    /// Ya subida a la GPU.
    Lista(egui::TextureHandle),
}

#[derive(Clone)]
pub struct EstadoInicio {
    pub recientes: Vec<Reciente>,
    pub expandido: bool,
    pub aviso: Option<AvisoRecovery>,
    pub mensaje: Option<Aviso>,
    pub orden: OrdenRecientes,
    /// Índice de la tarjeta con el foco del teclado.
    pub destacado: Option<usize>,
    /// Incluir proyectos con cero líneas en la lista.
    pub mostrar_vacios: bool,
    /// Miniatura de cada proyecto (textura, carga en curso o ausencia).
    pub miniaturas: HashMap<PathBuf, Miniatura>,
}

impl EstadoInicio {
    pub fn nuevo(recientes: Vec<Reciente>, aviso: Option<AvisoRecovery>) -> Self {
        // Misma ruta absoluta, una sola tarjeta.
        let mut vistos = HashSet::new();
        let recientes = recientes
            .into_iter()
            .filter(|reciente| {
                vistos.insert(
                    std::fs::canonicalize(&reciente.ruta).unwrap_or_else(|_| reciente.ruta.clone()),
                )
            })
            .collect();
        Self {
            recientes,
            expandido: false,
            aviso,
            mensaje: None,
            orden: OrdenRecientes::default(),
            destacado: None,
            mostrar_vacios: false,
            miniaturas: HashMap::new(),
        }
    }
}

#[derive(Debug, Clone)]
pub enum MensajeInicio {
    ArchivoSoltado(PathBuf),
    AbrirVideo,
    AbrirProyecto,
    AbrirReciente(PathBuf),
    MostrarEnCarpeta(PathBuf),
    QuitarDeRecientes(PathBuf),
    VerTodos,
    Recuperar,
    DescartarRecovery,
    DialogoVideo(Option<PathBuf>),
    DialogoProyecto(Option<PathBuf>),
}

/// Una intención que el enrutador convierte en editor o en una acción de
/// recovery. `inicio` no construye editores: solo dice qué se pidió.
#[derive(Debug, Clone, PartialEq)]
pub enum Salida {
    Video(PathBuf),
    Proyecto(PathBuf),
    Recuperar,
    DescartarRecovery,
}

pub fn nuevo(recientes: Vec<Reciente>, aviso: Option<AvisoRecovery>) -> EstadoInicio {
    EstadoInicio::nuevo(recientes, aviso)
}

/// El botón «Ver todos» solo aparece cuando hay más de tres recientes.
pub fn mostrar_ver_todos(recientes: &[Reciente]) -> bool {
    recientes.len() > 3
}

/// Solo tres recientes hasta que el usuario pide `Ver todos`.
pub fn cantidad_visible(total: usize, expandido: bool) -> usize {
    if expandido { total } else { total.min(3) }
}

/// Extensiones que el menú acepta (las mismas del diálogo, `.avi` incluido).
/// Es un filtro de interfaz: mpv decide si el archivo abre de verdad.
fn es_video(ruta: &Path) -> bool {
    ruta.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            ["mp4", "mkv", "mov", "webm", "avi"]
                .iter()
                .any(|valida| extension.eq_ignore_ascii_case(valida))
        })
}

pub fn update(estado: &mut EstadoInicio, mensaje: MensajeInicio) -> (Tarea, Option<Salida>) {
    match mensaje {
        MensajeInicio::ArchivoSoltado(ruta) => {
            if es_video(&ruta) {
                estado.mensaje = None;
                (Tarea::Ninguna, Some(Salida::Video(ruta)))
            } else {
                estado.mensaje = Some(Aviso::ArchivoInvalido(ruta));
                (Tarea::Ninguna, None)
            }
        }
        MensajeInicio::AbrirVideo => (Tarea::DialogoVideo, None),
        MensajeInicio::AbrirProyecto => (Tarea::DialogoProyecto, None),
        MensajeInicio::DialogoVideo(Some(ruta)) => {
            if es_video(&ruta) {
                (Tarea::Ninguna, Some(Salida::Video(ruta)))
            } else {
                estado.mensaje = Some(Aviso::ArchivoInvalido(ruta));
                (Tarea::Ninguna, None)
            }
        }
        MensajeInicio::DialogoProyecto(Some(ruta)) => {
            (Tarea::Ninguna, Some(Salida::Proyecto(ruta)))
        }
        MensajeInicio::DialogoVideo(None) | MensajeInicio::DialogoProyecto(None) => {
            (Tarea::Ninguna, None)
        }
        MensajeInicio::AbrirReciente(ruta) => (Tarea::Ninguna, Some(Salida::Proyecto(ruta))),
        MensajeInicio::MostrarEnCarpeta(ruta) => (Tarea::MostrarEnCarpeta(ruta), None),
        MensajeInicio::QuitarDeRecientes(ruta) => {
            estado.recientes.retain(|reciente| reciente.ruta != ruta);
            let indice = crate::recientes::ruta_indice();
            let rutas: Vec<_> = estado
                .recientes
                .iter()
                .map(|reciente| reciente.ruta.clone())
                .collect();
            let _ = crate::recientes::escribir_indice(&indice, &rutas);
            (Tarea::Ninguna, None)
        }
        MensajeInicio::VerTodos => {
            estado.expandido = !estado.expandido;
            (Tarea::Ninguna, None)
        }
        MensajeInicio::Recuperar => (Tarea::Ninguna, Some(Salida::Recuperar)),
        MensajeInicio::DescartarRecovery => {
            estado.aviso = None;
            (Tarea::Ninguna, Some(Salida::DescartarRecovery))
        }
    }
}

/// La vista solo comprueba si el PNG existe en la ruta que ya calculó
/// `thumbnail`: no abre players ni genera nada al arrancar.
pub fn miniatura_en(base: &Path, reciente: &Reciente) -> Option<PathBuf> {
    let ruta = thumbnail::ruta_cache_en(base, &reciente.ruta);
    ruta.is_file().then_some(ruta)
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    #[test]
    fn ver_todos_aparece_solo_con_mas_de_tres_recientes() {
        assert!(!super::mostrar_ver_todos(&[]));
        let tres = (0..3)
            .map(|_| crate::recientes::Reciente {
                ruta: PathBuf::from("a.cdp"),
                lineas: 1,
                hablantes: 1,
                fecha: Default::default(),
                duracion: 0.0,
                tira: Vec::new(),
            })
            .collect::<Vec<_>>();
        assert!(!super::mostrar_ver_todos(&tres));
        let cuatro = (0..4)
            .map(|_| crate::recientes::Reciente {
                ruta: PathBuf::from("a.cdp"),
                lineas: 1,
                hablantes: 1,
                fecha: Default::default(),
                duracion: 0.0,
                tira: Vec::new(),
            })
            .collect::<Vec<_>>();
        assert!(super::mostrar_ver_todos(&cuatro));
    }

    #[test]
    fn cantidad_visible_respeta_el_tope_y_el_expandido() {
        assert_eq!(super::cantidad_visible(0, false), 0);
        assert_eq!(super::cantidad_visible(7, false), 3);
        assert_eq!(super::cantidad_visible(7, true), 7);
    }

    #[test]
    fn soltar_extension_no_valida_avisa_con_la_ruta_real() {
        let mut estado = super::nuevo(Vec::new(), None);
        let (_tarea, salida) = super::update(
            &mut estado,
            super::MensajeInicio::ArchivoSoltado(PathBuf::from("notas.txt")),
        );
        assert!(salida.is_none());
        // El nombre sale del archivo soltado, no de un literal fijo, y el
        // texto lo compone la vista con `Textos` (el modelo no sabe idioma).
        assert_eq!(
            estado.mensaje,
            Some(super::Aviso::ArchivoInvalido(PathBuf::from("notas.txt")))
        );
    }

    #[test]
    fn soltar_avi_abre_el_editor_igual_que_el_dialogo() {
        let mut estado = super::nuevo(Vec::new(), None);
        let (_tarea, salida) = super::update(
            &mut estado,
            super::MensajeInicio::ArchivoSoltado(PathBuf::from("clip.AVI")),
        );
        assert!(matches!(salida, Some(super::Salida::Video(_))));
    }

    #[test]
    fn miniatura_ausente_muestra_placeholder_y_presente_devuelve_ruta() {
        let dir = std::env::temp_dir().join(format!("rod-inicio-miniatura-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let reciente = crate::recientes::Reciente {
            ruta: PathBuf::from("/p/mi.cdp"),
            lineas: 1,
            hablantes: 1,
            fecha: Default::default(),
            duracion: 0.0,
            tira: Vec::new(),
        };
        assert!(super::miniatura_en(&dir, &reciente).is_none());
        let png = crate::thumbnail::ruta_cache_en(&dir, &reciente.ruta);
        std::fs::write(&png, b"png").unwrap();
        assert_eq!(super::miniatura_en(&dir, &reciente), Some(png));
    }

    fn aviso() -> crate::recovery_io::AvisoRecovery {
        let proyecto = rod_core::Proyecto::nuevo("clip.mp4");
        let recovery = rod_core::construir_recovery(proyecto, "", 1_000.0);
        let texto = rod_core::formatear_recovery(&recovery, "clip.cdp", 1_000.0);
        crate::recovery_io::AvisoRecovery { recovery, texto }
    }

    #[test]
    fn soltar_video_con_extension_valida_pide_abrir_editor() {
        let mut estado = super::nuevo(Vec::new(), None);
        let (_tarea, salida) = super::update(
            &mut estado,
            super::MensajeInicio::ArchivoSoltado(PathBuf::from("clip.mp4")),
        );
        assert!(matches!(salida, Some(super::Salida::Video(_))));
    }

    #[test]
    fn soltar_extension_no_valida_deja_mensaje_y_no_sale() {
        let mut estado = super::nuevo(Vec::new(), None);
        let (_tarea, salida) = super::update(
            &mut estado,
            super::MensajeInicio::ArchivoSoltado(PathBuf::from("notas.txt")),
        );
        assert!(salida.is_none());
        assert!(estado.mensaje.is_some());
    }

    #[test]
    fn ver_todos_expande_la_lista() {
        let mut estado = super::nuevo(Vec::new(), None);
        assert!(!estado.expandido);
        let _ = super::update(&mut estado, super::MensajeInicio::VerTodos);
        assert!(estado.expandido);
    }

    #[test]
    fn descartar_recovery_quita_el_aviso() {
        let mut estado = super::nuevo(Vec::new(), Some(aviso()));
        let (_tarea, salida) = super::update(&mut estado, super::MensajeInicio::DescartarRecovery);
        assert!(estado.aviso.is_none());
        assert!(matches!(salida, Some(super::Salida::DescartarRecovery)));
    }
}
