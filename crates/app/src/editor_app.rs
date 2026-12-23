use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::biblioteca_io;
use crate::comandos::Comando;
use crate::editor::{EstadoEditor, normalizar_tecla};
use crate::presets_edicion::{CampoPreset, aplicar_campo};
use crate::presets_io;
use crate::preview::{CANVAS, ass_del_proyecto};
use crate::project_io::{
    Documento, ExportacionSrt, FormatoSubtitulo, abrir_proyecto, exportar_json_combinado,
    exportar_srt_por_hablante, guardar_proyecto,
};
use crate::recovery_io::{self, AvisoRecovery};
use crate::tarea::Tarea;
use crate::timeline::{self, Vista};
use crate::ui::editor::AlturaPista;
use crate::video::Capa;
use crate::{recientes, thumbnail};
use rod_core::{
    Biblioteca, OrigenPlantilla, PlantillaEstilo, PlantillaHablante, PresetAss, Proyecto,
    hash_estilo, nombre_libre, nuevo_preset_desde, preset_por_defecto,
};
use rod_player::AudioTrack;

const WIDTH: usize = CANVAS.0 as usize;
const HEIGHT: usize = CANVAS.1 as usize;
/// Velocidades que ofrece la barra de transporte. `pick_list` necesita un tipo
/// propio porque `f32` no es `Display` y el texto de la lista es la etiqueta.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Velocidad(f32);

impl std::fmt::Display for Velocidad {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let texto = if self.0.fract() == 0.0 {
            format!("{}x", self.0 as i64)
        } else {
            format!("{}x", self.0)
        };
        formatter.write_str(&texto)
    }
}

pub const VELOCIDADES: [Velocidad; 6] = [
    Velocidad(0.5),
    Velocidad(0.75),
    Velocidad(1.0),
    Velocidad(1.25),
    Velocidad(1.5),
    Velocidad(2.0),
];

#[derive(Debug, Clone, PartialEq)]
pub enum CampoHablante {
    Nombre,
    Tecla,
    /// Color de identidad de UI, siempre una de las doce muestras.
    Color,
}

/// Campo de tiempo editable en el inspector de subtítulos.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CampoTiempo {
    Entrada,
    Salida,
}

/// Las tres pestañas de la columna derecha, como en el oráculo (`PanelTabs`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Panel {
    Subtitulos,
    Hablantes,
    Estilos,
}

/// Importación ya leída y parseada que espera confirmación: reemplaza todos
/// los subtítulos del proyecto, y eso no puede pasar por un clic accidental
/// en el menú. El diálogo nativo ya cerró cuando esto existe, así que el
/// contenido tiene que vivir en el estado de la app.
#[derive(Debug)]
pub(crate) struct ImportacionPendiente {
    pub documento: Documento,
    /// Nombre con el que crear el preset desde el `Style Default` del archivo.
    /// Solo lo trae un `.ass`; `None` no crea preset.
    pub preset_desde_archivo: Option<String>,
    /// Lo que dirá la barra de estado al aplicar.
    pub resumen: String,
}

/// Desde dónde se abrió el selector de biblioteca: qué hacer con lo aplicado.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContextoBiblioteca {
    /// Aplicar la plantilla como copia suelta en el proyecto.
    Proyecto,
    /// Aplicar el estilo además al speaker indicado.
    Speaker(String),
    /// Crear un speaker en el proyecto desde una plantilla de hablante.
    AnadirSpeaker,
}

/// Qué tipo de plantilla muestra el selector de biblioteca.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TipoBiblioteca {
    Estilo,
    Hablante,
    Set,
}

/// Acción destructiva que espera confirmación explícita del usuario.
#[derive(Debug, Clone)]
pub(crate) enum AccionConfirmable {
    SobrescribirPlantilla(String),
    EliminarHablante(String),
    EliminarPlantillaEstilo(String),
    EliminarPlantillaHablante(String),
    /// Exportar pese a los avisos: el payload es el formato («ASS»/«SRT»/«JSON»).
    ExportarConAvisos(String),
    /// Abrir otro proyecto descartando los cambios sin guardar (con copia de
    /// recuperación previa). El payload ya viene leído del disco.
    CargarProyectoDescartando(Box<Proyecto>, PathBuf),
    /// Cerrar la app con cambios sin guardar (con copia de recuperación).
    CerrarApp,
}

/// Confirmación modal pendiente: sobrescribir una plantilla de la biblioteca
/// o eliminar un hablante con líneas afectan más allá de un clic; el estado
/// vive aquí porque el diálogo nativo ya cerró cuando se necesita.
#[derive(Debug, Clone)]
pub(crate) struct ConfirmacionPendiente {
    pub titulo: String,
    pub cuerpo: String,
    pub confirmar: String,
    pub accion: AccionConfirmable,
}

#[derive(Debug, Clone)]
pub enum MensajeEditor {
    /// Un comando del menú o del teclado. Un solo manejador para los dos.
    Comando(Comando),
    Tick,
    AbrirVideo,
    AudioTrack(AudioTrack),
    /// Volumen 0..100. Se escribe en mpv, que es la fuente del valor.
    Volumen(f64),
    /// Alterna el mute de mpv.
    Silenciar,
    Velocidad(Velocidad),
    PlayPause,
    /// El usuario mueve el slider pero todavía no suelta: solo se mueve el
    /// thumb, no se le pide nada a mpv.
    Arrastrar(f32),
    /// Soltó el slider: aquí sí se busca.
    Soltar,
    Step(f64),
    Seleccionar(String),
    SeleccionarConModificador {
        id: String,
        ctrl: bool,
        shift: bool,
    },
    BorrarSeleccion,
    /// Borra una línea concreta desde el botón de basura de su fila.
    BorrarCaption(String),
    Deshacer,
    Rehacer,
    /// Texto que el usuario escribe. No toca el proyecto hasta `AplicarTexto`:
    /// así un Ctrl+Z deshace el texto confirmado, no cada tecla.
    Borrador(String),
    AplicarTexto,
    /// Confirmación de la edición inline de una fila (id, texto nuevo).
    EditarInline(String, String),
    CancelarInline,
    /// Aplicación en vivo del inspector (un paso de deshacer por sesión).
    EditarEnVivo(String, String),
    /// Restaura el texto original sin crear un paso de historial.
    RevertirTexto(String, String),
    TerminarEdicionTexto,
    UnirConSiguiente(String),
    MarcarEntrada,
    MarcarSalida,
    AlternarSnap,
    SeleccionarTodosHablante(String),
    /// Entrada/salida del caption seleccionado. Se aplica al confirmar; un
    /// valor inválido o invertido se descarta sin tocar el proyecto.
    EditarTiempo(String, CampoTiempo, String),
    BorradorInicio(String),
    BorradorFin(String),
    AgregarHablante,
    DuplicarHablante(String),
    AlternarMute(String),
    AlternarSolo(String),
    /// Edición en vivo de un hablante: el campo decide qué se toca.
    EditarHablante(String, CampoHablante, String),
    BorrarHablante(String),
    /// `None` deja los captions seleccionados sin hablante.
    AsignarHablante(Option<String>),
    /// Cambia el preset `.ass` de un hablante (`None` = sin preset).
    AsignarPreset(String, Option<String>),
    /// Pestaña de la columna derecha.
    Panel(Panel),
    /// Preset abierto en el panel de estilos.
    SeleccionarPreset(String),
    /// Duplica el preset seleccionado (parte del actual, como el oráculo).
    NuevoPreset,
    BorrarPreset(String),
    RestaurarPreset,
    /// Un campo del preset. El id y el campo son la clave del borrador.
    EditarPreset(String, CampoPreset, String),
    /// Guarda la copia de un preset del proyecto en la biblioteca global (1 clic).
    GuardarPresetBiblioteca(String),
    /// Copia los campos de la plantilla de origen sobre la copia local.
    ActualizarOrigen(String),
    /// Pide confirmación para sobrescribir la plantilla de origen.
    SobrescribirPlantilla(String),
    /// Guarda un speaker completo como plantilla en la biblioteca global.
    GuardarHablanteBiblioteca(String),
    /// Confirma o descarta la acción destructiva pendiente.
    ConfirmarAccion,
    /// Como `ConfirmarAccion`, pero guardando el proyecto antes: solo para
    /// los descartes (cerrar la app o abrir otro proyecto). Sin ruta pide el
    /// diálogo de guardar-como y ejecuta al guardar.
    GuardarYConfirmar,
    /// La X de la cabecera o el cierre del SO: con cambios sin guardar pide
    /// confirmación; sin ellos devuelve la tarea de cerrar.
    PedirCerrarApp,
    CancelarAccion,
    AbrirBiblioteca(ContextoBiblioteca),
    CerrarBiblioteca,
    AplicarPlantillaEstilo(String),
    AplicarPlantillaHablante(String),
    AplicarSet(String),
    RenombrarPlantillaEstilo(String, String),
    RenombrarPlantillaHablante(String, String),
    EliminarPlantillaEstilo(String),
    EliminarPlantillaHablante(String),
    SolicitarImportarBiblioteca,
    SolicitarExportarBiblioteca,
    DialogoBibliotecaImportar(Option<PathBuf>),
    DialogoBibliotecaExportar(Option<PathBuf>),
    Timeline(timeline::Mensaje),
    /// Primera fila visible del timeline, ya limitada por la UI.
    ScrollPistas(f32),
    /// Zoom del timeline: `factor > 1` acerca. El ancla es el playhead.
    Zoom(f64),
    /// El usuario enciende o apaga el seguimiento del playhead.
    Seguir,
    /// Scrubbing optimista: la UI manda y el decoder sigue al último objetivo.
    ScrubInicio(f64),
    ScrubMover(f64),
    ScrubFin(f64),
    /// Modificadores del teclado, para que la rueda sepa si hay Shift.
    Modificadores(egui::Modifiers),
    /// Abre un `.cdp`: proyecto, video y playhead.
    AbrirProyecto,
    /// Guarda en la ruta actual o, si no hay, pregunta una.
    GuardarProyecto,
    /// Pregunta ruta siempre.
    GuardarProyectoComo,
    /// Acepta la copia automática que se ofreció al arrancar.
    Recuperar,
    /// Rechaza la copia automática y la borra.
    DescartarRecovery,
    /// Un `.srt` por hablante (y `solapes.txt`) en una carpeta elegida.
    ExportarSrtHablantes,
    /// `subtitulos_combinado.json` con tiempos, texto y hablante.
    ExportarJson,
    /// El `.ass` del preview, con los presets guardados.
    ExportarAss,
    /// Respuestas de los diálogos nativos pedidos desde el editor.
    DialogoVideoEditor(Option<PathBuf>),
    DialogoProyecto(Option<PathBuf>),
    DialogoSubtitulos(Option<PathBuf>, bool),
    DialogoGuardarProyecto(Option<PathBuf>),
    DialogoCarpetaExportar(Option<PathBuf>),
    DialogoJson(Option<PathBuf>),
    DialogoAssExportar(Option<PathBuf>),
    DialogoAutosubsSrt(Option<PathBuf>),
    DialogoAutosubsTxt(Option<PathBuf>),
    /// SRT ya diarizado elegido en el diálogo.
    DialogoDiarizado(Option<PathBuf>),
    /// El usuario acepta reemplazar los subtítulos con la importación pendiente.
    ConfirmarImportacion,
    /// El usuario descarta la importación pendiente.
    CancelarImportacion,
}

/// Estado de la única barra de edición de texto (bajo el video).
#[derive(Debug)]
pub struct EstadoTexto {
    /// Línea que se edita: selección, o la del playhead si no hay selección.
    pub objetivo: Option<String>,
    pub borrador: String,
    pub original: String,
    pub foco: bool,
    /// Pedido de dejar todo seleccionado al enfocar (tecla de editar): la
    /// vista lo consume en el primer frame con foco. Teclear reemplaza.
    pub seleccionar_todo: bool,
    pub ultimo_tipeo: Option<std::time::Instant>,
    pub nueva_linea: bool,
    /// Líneas visibles del campo (1–3).
    pub lineas: u8,
    /// Modo de selección de la app (ver `ModoSeleccion` en este módulo): en
    /// suave el playhead elige la línea que se edita; en duro la selección a
    /// mano manda hasta soltarla. `manual=true` es el duro.
    pub manual: bool,
    /// Ciclo alcanzado con Alt+←/→ en suave: con diálogos solapados, el
    /// autoselector elegiría siempre el primero que contiene el playhead y
    /// la navegación oscilaría entre dos. Esta ancla manda mientras el
    /// playhead siga dentro de ese diálogo; al soltar la selección, al
    /// hacer scrub o al dar un paso se limpia.
    pub salto: Option<String>,
}

impl Default for EstadoTexto {
    fn default() -> Self {
        Self {
            lineas: 1,
            ..Self::vacio()
        }
    }
}

impl EstadoTexto {
    fn vacio() -> Self {
        Self {
            objetivo: None,
            borrador: String::new(),
            original: String::new(),
            foco: false,
            seleccionar_todo: false,
            ultimo_tipeo: None,
            nueva_linea: false,
            lineas: 1,
            manual: false,
            salto: None,
        }
    }

    /// Línea seleccionada o, si no hay, la que contiene el playhead.
    pub fn objetivo(state: &EditorApp) -> Option<String> {
        let captions = &state.editor.proyecto().captions;
        if let Some(id) = state.editor.seleccion.first()
            && captions.iter().any(|caption| &caption.id == id)
        {
            return Some(id.clone());
        }
        captions
            .iter()
            .find(|caption| state.position >= caption.inicio && state.position <= caption.fin)
            .map(|caption| caption.id.clone())
    }

    /// Cierra la sesión: aplica el texto, crea la línea si no había objetivo y
    /// devuelve el foco a la timeline.
    pub fn cerrar_sesion(state: &mut EditorApp) {
        let borrador = state.texto.borrador.clone();
        let original = state.texto.original.clone();
        let objetivo = Self::objetivo(state);
        state.texto.foco = false;
        state.texto.seleccionar_todo = false;
        state.texto.ultimo_tipeo = None;
        let mut texto_final = borrador.clone();
        if let Some(id) = objetivo {
            if borrador != original {
                update(
                    state,
                    MensajeEditor::EditarEnVivo(id.clone(), borrador.clone()),
                );
            }
            update(state, MensajeEditor::TerminarEdicionTexto);
            state.texto.objetivo = Some(id);
        } else if !borrador.is_empty() {
            let id = id_nuevo();
            let caption = rod_core::Caption {
                id: id.clone(),
                inicio: state.position,
                fin: (state.position + 2.0).min(state.duration),
                texto: borrador.clone(),
                hablante_id: None,
            };
            state.editor.registrar_historial();
            state.editor.agregar(caption);
            state.editor.seleccionar_uno(&id);
            state.texto.objetivo = Some(id);
            refrescar_preview(state);
        } else {
            state.texto.objetivo = None;
            texto_final.clear();
        }
        // El campo sigue mostrando lo editado hasta que la selección cambie:
        // limpiarlo aquí obligaba a salir y volver a entrar en la línea.
        state.texto.borrador = texto_final.clone();
        state.texto.original = texto_final;
        state.texto.nueva_linea = false;
        state.texto.lineas = 1;
        // Terminó la edición: si la pausamos nosotros, el video sigue.
        reanudar_tras_editar(state);
    }

    /// Marquesina con Shift: añade sin quitar lo ya seleccionado.
    pub fn sumar_seleccion(state: &mut EditorApp, ids: Vec<String>) {
        for id in ids {
            if !state.editor.seleccion.contains(&id) {
                state.editor.seleccion.push(id);
            }
        }
    }

    /// Esc: vuelve al texto que había al enfocar y suelta el foco.
    pub fn revertir(state: &mut EditorApp) {
        let original = state.texto.original.clone();
        if let Some(id) = Self::objetivo(state) {
            update(state, MensajeEditor::RevertirTexto(id, original.clone()));
        }
        state.texto.borrador = original;
        state.texto.foco = false;
        state.texto.seleccionar_todo = false;
        state.texto.ultimo_tipeo = None;
        state.texto.nueva_linea = false;
        state.texto.lineas = 1;
        // Esc cancela la edición, no la reproducción previa.
        reanudar_tras_editar(state);
    }
}

pub struct EditorApp {
    pub(crate) editor: EstadoEditor,
    pub texto: EstadoTexto,
    /// Idioma de los avisos que `update` compone (la tabla vive en `main`).
    pub idioma: crate::textos::Idioma,
    pub(crate) player: rod_player::Player,
    pub(crate) subtitles: rod_subs::Subtitulos,
    pub(crate) pixels: Vec<u8>,
    pub(crate) layers: Arc<Vec<Capa>>,
    pub(crate) duration: f64,
    /// Cuadros por segundo del video (25 si mpv no lo reporta): el scrub
    /// redondea a esta rejilla, no a una fija.
    pub(crate) fps: f64,
    pub(crate) position: f64,
    /// El usuario tiene el slider tomado: `time-pos` no debe pisar el thumb.
    pub(crate) arrastrando: bool,
    pub(crate) paused: bool,
    /// La edición de texto pausó el video: al cerrar la sesión se reanuda.
    /// Un play/pausa manual mientras se edita lo limpia (manda el usuario).
    pub(crate) reanudar_al_terminar_edicion: bool,
    /// Umbral de CPS alto (preferencia): por encima se marca en ámbar.
    pub cps_limite: f32,
    /// Si se marcan/avisan las líneas de CPS alto (preferencia).
    pub cps_avisos: bool,
    /// Un seek en pausa necesita otro frame para que mpv entregue la imagen.
    pub frame_pendiente: bool,
    pub(crate) video_path: String,
    pub(crate) audio_tracks: Vec<AudioTrack>,
    pub(crate) selected_audio: Option<AudioTrack>,
    pub(crate) velocidad: Velocidad,
    /// Espejo de mpv: consultar `volume`/`mute` en cada frame costaba 4 ms en
    /// release con 543 líneas. mpv sigue siendo la fuente al abrir y al escribir.
    pub(crate) volumen: f64,
    pub(crate) silenciado: bool,
    /// Lo que hay en el `text_input` del caption seleccionado.
    pub(crate) borrador: String,
    /// Fila en edición inline: (id del caption, borrador).
    pub inline: Option<(String, String)>,
    /// Tiempo optimista mientras se arrastra el playhead.
    pub scrub_ui_time: Option<f64>,
    /// Texto buscado en la pestaña de subtítulos.
    pub busqueda_subtitulos: String,
    /// Ctrl+F pide el foco del buscador de la lista al pintarlo (un solo uso).
    pub buscar_foco: bool,
    /// Sesión de edición en vivo del inspector (para un solo paso de deshacer).
    pub editando_texto: Option<String>,
    /// Textos que había en cada línea tocada por la sesión en vivo: con
    /// multiselección el mismo texto fue a todas, pero cada una tiene su
    /// original y Esc debe devolver a cada una el suyo.
    pub(crate) originales_texto: Vec<(String, String)>,
    /// Hablantes silenciados / en solo, estado de UI.
    pub mute_hablantes: std::collections::HashSet<String>,
    pub solo_hablantes: std::collections::HashSet<String>,
    /// Picos de la waveform, cuando el análisis en hilo terminó.
    pub picos: Option<rod_player::waveform::Picos>,
    pub rx_picos: Option<
        std::sync::mpsc::Receiver<
            Result<rod_player::waveform::ProgresoWaveform, rod_player::waveform::ErrorWaveform>,
        >,
    >,
    /// Si este editor puede usar la caché de la onda en disco (la app sí; el
    /// arnés de tests, no, para no escribir en la configuración real).
    pub(crate) cache_waveform: bool,
    /// Resultado del registro en recientes tras guardar (hilo aparte: la
    /// miniatura PNG no debe dar el lagazo en el guardado).
    pub rx_registro: Option<std::sync::mpsc::Receiver<Result<(), String>>>,
    /// Borradores de entrada y salida del caption seleccionado.
    pub(crate) borrador_inicio: String,
    pub(crate) borrador_fin: String,
    /// Pestaña visible de la columna derecha.
    pub(crate) panel: Panel,
    /// Campo de hablante que está recibiendo teclas. iced no da un evento de
    /// foco por widget, así que la sesión se cierra al tocar cualquier otra
    /// cosa: es el equivalente al `onFocus={onCommit}` del oráculo (una sesión
    /// de tecleo = un paso de historial).
    pub(crate) editando_hablante: Option<(String, CampoHablante)>,
    /// Arrastre en curso en el timeline. Vive en la app y no en el canvas
    /// porque el historial y el proyecto también viven aquí.
    pub(crate) arrastre: Option<timeline::Arrastre>,
    /// Ventana visible del timeline (inicio y escala).
    pub(crate) vista: Vista,
    /// Ancho del canvas del timeline, que lo publica el propio canvas. Sin él
    /// no se puede saber cuántos segundos caben (pan, seguimiento, zoom).
    pub(crate) ancho_timeline: f32,
    /// Primera fila visible del timeline, en carriles. Lo mueve la rueda y la
    /// scrollbar; es estado de vista, no entra en `Historial`.
    pub scroll_pistas: f32,
    /// La vista persigue al playhead mientras se reproduce. Se apaga al usar
    /// la rueda o la barra, y se enciende con el botón.
    pub seguir: bool,
    /// Ajustar bordes de clip y playhead al arrastrar.
    pub snap: bool,
    /// Inicio hacia el que se desliza la vista, si hay un seguimiento en curso.
    pub(crate) objetivo_vista: Option<f64>,
    /// Modificadores del teclado. La rueda no los lleva en su evento, así que
    /// el «Shift para acercar» se decide con este espejo.
    pub(crate) modificadores: egui::Modifiers,
    /// Dónde se guardó el proyecto. `None` = nunca se guardó: «Guardar» pide
    /// ruta y «Guardar como» la vuelve a pedir.
    pub(crate) ruta_proyecto: Option<PathBuf>,
    /// El proyecto tal como está en disco (o como arrancó la app). Es la línea
    /// base del «hay cambios sin guardar»: el playhead no cuenta, porque se
    /// mueve solo al reproducir y marcaría el proyecto sucio 60 veces por
    /// segundo.
    pub(crate) limpio: Proyecto,
    /// Copia automática pendiente de aceptar. Se lee una sola vez, al
    /// arrancar; el texto se formatea ahí mismo para no leer el reloj en cada
    /// frame.
    pub(crate) recovery: Option<AvisoRecovery>,
    /// Epoch ms de la última escritura del recovery (`None` = ninguna todavía)
    /// y del último chequeo del autosave. El chequeo va a 1 Hz: comparar el
    /// proyecto entero en cada frame para nada es tirar CPU.
    pub(crate) ultima_escritura: Option<f64>,
    pub(crate) ultimo_chequeo: f64,
    /// Biblioteca global de plantillas cargada al arrancar. Es solo procedencia
    /// para aplicar copias: los estilos efectivos viven en el proyecto.
    pub(crate) biblioteca: Biblioteca,
    /// Ruta de `biblioteca.json`, resuelta una vez al arrancar.
    pub(crate) ruta_biblioteca: PathBuf,
    /// El archivo de biblioteca es de otra versión: se arranca con la vacía
    /// y no se escribe sobre él hasta que el usuario resuelva.
    pub(crate) biblioteca_bloqueada: bool,
    /// Preset abierto en el panel de estilos. Si el archivo traía presets, el
    /// primero; `None` solo si el panel no tiene nada que mostrar (no pasa:
    /// siempre hay al menos la semilla).
    pub preset_seleccionado: Option<String>,
    /// Previews rasterizados: una textura por preset, con la clave de su
    /// contenido para reemplazarla cuando cambia en vez de acumular handles.
    pub texturas_preset: std::collections::HashMap<String, (String, egui::TextureHandle)>,
    pub busqueda_fuente_preset: String,
    pub preset_renombrando: Option<String>,
    /// Preset borrado y su posición, para restaurarlo desde el toast.
    pub ultimo_preset_borrado: Option<(rod_core::PresetAss, usize)>,
    /// Texto a medias de los campos numéricos, por id de preset y campo. Sin
    /// esto, escribir `72.5` se quedaría en `72` al llegar al punto.
    pub(crate) borradores_preset: HashMap<(String, CampoPreset), String>,
    /// Resultado de la última acción que no tiene otro lugar donde contarse
    /// (exportar, por ahora). iced no tiene toasts; la barra de estado es el
    /// sitio donde el usuario ya mira el estado del proyecto.
    pub(crate) mensaje: Option<String>,
    /// La miniatura del reciente faltaba al abrir: se genera con el primer
    /// frame que rasterice mpv, no con el buffer vacío del constructor.
    pub(crate) miniatura_pendiente: bool,
    /// Portapapeles interno para Ctrl+C/V entre captions.
    pub(crate) portapapeles: String,
    /// Contenido del SRT leído mientras se pide el TXT gemelo del autosubs.
    pub(crate) pendiente_srt: Option<String>,
    /// Importación leída que espera confirmación porque el proyecto ya tiene
    /// subtítulos. Ver [`solicitar_importacion`].
    pub(crate) importacion_pendiente: Option<ImportacionPendiente>,
    /// Acción destructiva esperando confirmación en el modal genérico.
    pub(crate) confirmacion_pendiente: Option<ConfirmacionPendiente>,
    /// Tras «Guardar y cerrar» sin ruta: al guardar en el diálogo se ejecuta
    /// la acción pendiente; si se cancela el diálogo, se aborta (la modal se
    /// cierra sin cerrar la app).
    pub(crate) confirmar_tras_guardar: bool,
    /// Selector de biblioteca: abierto, pestaña activa y contexto de aplicación.
    pub(crate) biblioteca_abierta: bool,
    pub(crate) bib_tipo: TipoBiblioteca,
    pub(crate) bib_contexto: ContextoBiblioteca,
    pub(crate) bib_busqueda: String,
    pub(crate) bib_seleccion_id: Option<String>,
    pub(crate) bib_renombrando: Option<String>,
    pub(crate) bib_borrador: String,
    /// Borradores de tecla de hablante (mismo patrón que el nombre).
    pub(crate) borradores_tecla: HashMap<String, String>,
    /// Filtro «sin asignar» de la lista de subtítulos (compartido con el
    /// avance tras asignar con teclas).
    pub(crate) filtro_sin_asignar: bool,
    /// Filtro «CPS alto» de la lista: solo líneas que se leen demasiado rápido.
    pub(crate) filtro_cps_alto: bool,
    /// Última fila a la que el panel de subtítulos hizo scroll_to_me: evita
    /// pelear con el scroll manual en cada frame.
    pub(crate) ultima_fila_scroll: Option<String>,
    /// Vista del timeline del proyecto abierto (menú Vista): altura de carril
    /// y filtro de vacías. Se siembra desde `proyecto.vista` con fallback a
    /// los defaults de `MedidasEditor` si el proyecto no la trae.
    pub(crate) altura_pista: AlturaPista,
    pub(crate) ocultar_vacios: bool,
    /// Offset vertical conocido de la lista de subtítulos, sincronizado con
    /// el ScrollArea tras cada frame para poder traer la activa a la vista.
    pub(crate) scroll_lista_y: f32,
    /// Borradores de nombre de hablante: la vista no muta el proyecto antes del
    /// historial, así que renombrar sigue siendo deshacible en un paso.
    pub(crate) borradores_hablante: HashMap<String, String>,
}

impl EditorApp {
    /// Acceso a la selección compartida por lista y timeline.
    pub fn editor_mut(&mut self) -> &mut EstadoEditor {
        &mut self.editor
    }

    /// Ids seleccionados, compartidos por lista, timeline y barra de texto.
    pub fn seleccion(&self) -> &[String] {
        &self.editor.seleccion
    }

    /// Presets incrustados del proyecto, para el panel de Presets y sus pruebas.
    /// Los estilos efectivos viven en el proyecto; la biblioteca solo aporta
    /// plantillas para copiar.
    pub fn presets_mut(&mut self) -> &mut Vec<rod_core::PresetAss> {
        &mut self.editor.proyecto_mut().presets
    }

    /// Ruta a la que se guarda la biblioteca. Los tests y arneses de captura
    /// la apuntan a un temporal: `desde_proyecto_en` carga la biblioteca real
    /// del usuario, y cualquier guardado de fixture la sobrescribiría.
    pub fn fijar_ruta_biblioteca(&mut self, ruta: PathBuf) {
        self.ruta_biblioteca = ruta;
        self.biblioteca = biblioteca_io::leer(&self.ruta_biblioteca);
    }

    /// Ruta a la que se guarda la biblioteca, para comprobar en tests que un
    /// guardado se persistió donde debía.
    pub fn ruta_biblioteca(&self) -> &std::path::Path {
        &self.ruta_biblioteca
    }

    /// Espejo de los modificadores del teclado, para la marquesina con Shift.
    pub fn set_modificadores(&mut self, modificadores: egui::Modifiers) {
        self.modificadores = modificadores;
    }

    /// Hay una fila en edición inline.
    pub fn texto_inline_activo(&self) -> bool {
        self.inline.is_some()
    }

    /// Tiempo que debe mostrar la UI (optimista mientras se arrastra).
    pub fn tiempo_ui(&self) -> f64 {
        self.scrub_ui_time.unwrap_or(self.position)
    }

    /// Está arrastrando el playhead: hay que repintar cada frame.
    pub fn scrubbing(&self) -> bool {
        self.scrub_ui_time.is_some()
    }

    /// Posición del playhead, para el transporte y las pruebas.
    pub fn set_position(&mut self, posicion: f64) {
        self.position = posicion;
    }

    /// Proyecto en memoria, solo lectura.
    pub fn proyecto(&self) -> &rod_core::Proyecto {
        self.editor.proyecto()
    }

    /// Proyecto nuevo en memoria: captions vacíos y todavía sin `.cdp`.
    pub fn desde_video(path: &str) -> Result<Self, String> {
        Self::desde_proyecto(Proyecto::nuevo(path), None, 0.0)
    }

    /// Abre un `.cdp` ya cargado. `posicion` es su `playhead` guardado.
    /// Usa la salida de audio del sistema: es la ruta de la app real.
    pub fn desde_proyecto(
        proyecto: Proyecto,
        ruta: Option<PathBuf>,
        posicion: f64,
    ) -> Result<Self, String> {
        Self::desde_proyecto_con(
            proyecto,
            ruta,
            posicion,
            &thumbnail::carpeta_cache(),
            rod_player::SalidaAudio::Sistema,
            true,
        )
    }

    /// Igual que [`Self::desde_proyecto`] pero con carpeta de miniaturas propia
    /// y salida de audio nula: es el arnés de tests y capturas, que no debe
    /// sonar ni depender de una tarjeta de sonido.
    pub fn desde_proyecto_en(
        proyecto: Proyecto,
        ruta: Option<PathBuf>,
        posicion: f64,
        base_thumbs: &Path,
    ) -> Result<Self, String> {
        Self::desde_proyecto_con(
            proyecto,
            ruta,
            posicion,
            base_thumbs,
            rod_player::SalidaAudio::Nula,
            // El arnés no escribe en la configuración real del usuario.
            false,
        )
    }

    fn desde_proyecto_con(
        proyecto: Proyecto,
        ruta: Option<PathBuf>,
        posicion: f64,
        base_thumbs: &Path,
        salida: rod_player::SalidaAudio,
        persistir_semilla: bool,
    ) -> Result<Self, String> {
        let video_path = proyecto.ruta_video.clone();
        let player = rod_player::Player::open_con_salida(&video_path, salida)
            .map_err(|error| format!("no se pudo abrir {video_path}: {error}"))?;
        let documento = Documento {
            proyecto,
            formato: FormatoSubtitulo::Srt,
            estilos_ass: Vec::new(),
        };
        let mut editor = EstadoEditor::nuevo(documento);
        let duration = player.duration();
        let fps = player.fps().unwrap_or(25.0);
        let paused = player.paused();
        let audio_tracks = player.audio_tracks();
        let selected_audio = audio_tracks.first().cloned();
        let velocidad = Velocidad(player.speed() as f32);
        let volumen = player.volume();
        let silenciado = player.muted();
        // La biblioteca global se carga una vez; si aún no existe, se siembra
        // desde el archivo legado que comparte el oráculo (que no se toca).
        // Los estilos efectivos se materializan como copias dentro del
        // proyecto: un `.cdp` viejo con solo `presetId` queda autocontenido.
        let ruta_biblioteca = biblioteca_io::ruta();
        let texto_biblioteca = std::fs::read_to_string(&ruta_biblioteca).ok();
        let biblioteca_bloqueada_en_arranque = ruta_biblioteca.exists()
            && rod_core::biblioteca_es_incompatible(texto_biblioteca.as_deref());
        let mut biblioteca = if biblioteca_bloqueada_en_arranque {
            Biblioteca::default()
        } else {
            biblioteca_io::leer(&ruta_biblioteca)
        };
        let legados = presets_io::leer(&presets_io::ruta());
        if !ruta_biblioteca.exists() && presets_io::ruta().exists() {
            biblioteca.plantillas_estilo = legados
                .iter()
                .map(|preset| PlantillaEstilo {
                    preset: preset.clone(),
                    rev: 1,
                    creado: 0.0,
                    actualizado: 0.0,
                    ultimo_uso: 0.0,
                })
                .collect();
            if persistir_semilla {
                let _ = biblioteca_io::escribir(&ruta_biblioteca, &biblioteca);
            }
        }
        materializar_presets(&mut editor, &biblioteca, &legados);
        if editor.proyecto().presets.is_empty() {
            editor.proyecto_mut().presets.push(preset_por_defecto());
        }
        let (altura_inicial, ocultar_inicial) = match &editor.proyecto().vista {
            Some(vista) => (
                AlturaPista::desde_texto(&vista.altura_pista),
                vista.ocultar_vacios,
            ),
            None => (AlturaPista::default(), false),
        };
        let vista_inicial = vista_restaurada(editor.proyecto().vista.as_ref()).unwrap_or_default();
        let preset_seleccionado = editor
            .proyecto()
            .presets
            .first()
            .map(|preset| preset.id.clone());
        let ass = ass_del_proyecto(&editor, &editor.proyecto().presets);
        let subtitles = rod_subs::Subtitulos::nuevo(WIDTH as u32, HEIGHT as u32, &ass);
        let limpio = editor.proyecto().clone();
        let miniatura_pendiente = ruta
            .as_ref()
            .is_some_and(|ruta| !thumbnail::ruta_cache_en(base_thumbs, ruta).is_file());

        let ruta_audio = std::path::PathBuf::from(&video_path);
        let mut estado = Self {
            editor,
            texto: EstadoTexto::default(),
            idioma: crate::textos::Idioma::default(),
            player,
            subtitles,
            pixels: vec![0; WIDTH * HEIGHT * 4],
            layers: Arc::new(Vec::new()),
            duration,
            fps,
            position: posicion,
            arrastrando: false,
            paused,
            reanudar_al_terminar_edicion: false,
            cps_limite: crate::ui::tema::CPS_MAXIMO,
            cps_avisos: true,
            frame_pendiente: false,
            video_path,
            audio_tracks,
            selected_audio,
            velocidad,
            volumen,
            silenciado,
            borrador: String::new(),
            inline: None,
            borrador_inicio: String::new(),
            borrador_fin: String::new(),
            panel: Panel::Subtitulos,
            editando_hablante: None,
            arrastre: None,
            // 15 s caben en ~750 px: el clip de prueba entra completo.
            vista: vista_inicial,
            // Ancho 0 = el canvas todavía no se midió. Con 0 el pan no tiene
            // sentido y el seguimiento espera; el primer `Ancho` lo arregla y,
            // de paso, ajusta la ventana al video.
            ancho_timeline: 0.0,
            scroll_pistas: 0.0,
            seguir: true,
            snap: true,
            objetivo_vista: None,
            modificadores: egui::Modifiers::default(),
            ruta_proyecto: ruta,
            limpio,
            recovery: None,
            ultima_escritura: None,
            // 0 = todavía no se ha chequeado; el primer `Tick` ya decide con
            // el proyecto limpio y no escribe nada.
            ultimo_chequeo: 0.0,
            biblioteca,
            ruta_biblioteca,
            biblioteca_bloqueada: biblioteca_bloqueada_en_arranque,
            preset_seleccionado,
            texturas_preset: std::collections::HashMap::new(),
            busqueda_fuente_preset: String::new(),
            preset_renombrando: None,
            ultimo_preset_borrado: None,
            borradores_preset: HashMap::new(),
            mensaje: None,
            miniatura_pendiente,
            portapapeles: String::new(),
            pendiente_srt: None,
            importacion_pendiente: None,
            borradores_hablante: HashMap::new(),
            borradores_tecla: HashMap::new(),
            filtro_sin_asignar: false,
            filtro_cps_alto: false,
            ultima_fila_scroll: None,
            scroll_lista_y: 0.0,
            altura_pista: altura_inicial,
            ocultar_vacios: ocultar_inicial,
            confirmacion_pendiente: None,
            confirmar_tras_guardar: false,
            biblioteca_abierta: false,
            bib_tipo: TipoBiblioteca::Estilo,
            bib_contexto: ContextoBiblioteca::Proyecto,
            bib_busqueda: String::new(),
            bib_seleccion_id: None,
            bib_renombrando: None,
            bib_borrador: String::new(),
            scrub_ui_time: None,
            busqueda_subtitulos: String::new(),
            buscar_foco: false,
            editando_texto: None,
            originales_texto: Vec::new(),
            mute_hablantes: std::collections::HashSet::new(),
            solo_hablantes: std::collections::HashSet::new(),
            picos: None,
            rx_picos: Some(rod_player::waveform::analizar_en_hilo(
                ruta_audio,
                persistir_semilla.then(thumbnail::carpeta_cache),
            )),
            rx_registro: None,
            cache_waveform: persistir_semilla,
        };
        if estado.biblioteca_bloqueada {
            estado.mensaje = Some(txt(&estado).msg_biblioteca_bloqueada.to_owned());
        }
        // El playhead del `.cdp` no se copia solo al estado: mpv sigue en 0.
        // Sin este seek, el primer `Tick` sobreescribe `position` con 0 y la
        // reanudación se pierde (y con ella la miniatura del reciente).
        if estado.position > 0.0
            && let Err(error) = estado.player.seek(estado.position)
        {
            eprintln!("no se pudo buscar el playhead guardado: {error}");
        }
        refrescar_preview(&mut estado);
        Ok(estado)
    }

    /// Arnés de capturas (`--features test-video`): fija duración, playhead y
    /// el frame compuesto sin depender de lo que entregue mpv. No existe en
    /// builds normales, así que no puede filtrarse a la app.
    #[cfg(feature = "test-video")]
    pub fn preparar_captura(&mut self, duracion: f64, posicion: f64, pixels: Vec<u8>) {
        self.duration = duracion;
        self.position = posicion;
        self.paused = true;
        self.pixels = pixels;
        self.rx_picos = None;
        self.rx_registro = None;
        refrescar_preview(self);
    }

    /// Arnés de capturas: fija el ancho del eje y encaja la vista con él.
    /// El widget lo mide en el primer frame y lo publica con `Ancho`; la app
    /// normal lo aplica en su bucle, el arnés lo aplica aquí.
    #[cfg(feature = "test-video")]
    pub fn encuadrar_timeline(&mut self, ancho_px: f32) {
        self.ancho_timeline = ancho_px;
        self.vista = self.vista.encajar(self.duration, ancho_px);
    }

    /// Con el primer frame ya rasterizado se regenera la miniatura que faltaba
    /// al abrir. No se hace en el constructor: allí `pixels` está a ceros.
    fn regenerar_miniatura_en(&mut self, base: &Path) {
        if self.miniatura_pendiente
            && let Some(ruta) = self.ruta_proyecto.clone()
        {
            let _ = thumbnail::guardar_en(base, &ruta, &self.pixels, WIDTH as u32, HEIGHT as u32);
            self.miniatura_pendiente = false;
        }
    }
}

/// Cambia el video de la app sin tocar el proyecto. `position` es dónde queda
/// el playhead: 0 al abrir un video suelto, el guardado al abrir un proyecto.
fn reemplazar_player(
    state: &mut EditorApp,
    ruta_video: &str,
    player: rod_player::Player,
    position: f64,
) {
    state.duration = player.duration();
    state.fps = player.fps().unwrap_or(25.0);
    state.position = position.clamp(0.0, state.duration.max(0.0));
    state.paused = player.paused();
    state.video_path = ruta_video.to_owned();
    // El `.cdp` se escribe desde el proyecto del editor, no desde `video_path`.
    // Sin esto, abrir otro video y guardar dejaba la ruta vieja en el archivo
    // y al reabrir cargaba el video anterior.
    state.editor.proyecto_mut().ruta_video = state.video_path.clone();
    state.audio_tracks = player.audio_tracks();
    state.selected_audio = state.audio_tracks.first().cloned();
    state.velocidad = Velocidad(player.speed() as f32);
    state.volumen = player.volume();
    state.silenciado = player.muted();
    state.player = player;
    state.layers = Arc::new(Vec::new());
    // La waveform del video anterior no sirve para el nuevo.
    state.picos = None;
    state.rx_picos = Some(rod_player::waveform::analizar_en_hilo(
        std::path::PathBuf::from(ruta_video),
        state.cache_waveform.then(thumbnail::carpeta_cache),
    ));
    // Otro video, otra escala: se encaja entero en la ventana.
    state.vista = state.vista.encajar(state.duration, state.ancho_timeline);
    state.objetivo_vista = None;
    if state.position > 0.0
        && let Err(error) = state.player.seek(state.position)
    {
        eprintln!("no se pudo buscar el playhead guardado: {error}");
    }
}

/// Pausa el video al empezar a editar texto y recuerda que lo pausamos
/// nosotros: al cerrar la sesión se reanuda. Idempotente, porque el campo
/// conserva el foco muchos frames y esto se llama en cada uno.
pub(crate) fn pausar_para_editar(state: &mut EditorApp) {
    if !state.player.paused() {
        state.reanudar_al_terminar_edicion = true;
        if let Err(error) = state.player.set_paused(true) {
            eprintln!("no se pudo pausar al editar texto: {error}");
        }
    }
    state.paused = state.player.paused();
}

/// Cierra la pausa de edición: si la pusimos nosotros y el video sigue en
/// pausa, vuelve a correr. Si el usuario tocó play/pausa mientras editaba, la
/// bandera ya está limpia y no se le pisa la decisión.
pub(crate) fn reanudar_tras_editar(state: &mut EditorApp) {
    if std::mem::take(&mut state.reanudar_al_terminar_edicion)
        && state.player.paused()
        && let Err(error) = state.player.set_paused(false)
    {
        eprintln!("no se pudo reanudar tras editar texto: {error}");
    }
    state.paused = state.player.paused();
}

/// Prepara el editor para volver al inicio: aplica el texto que se estaba
/// tecleando y fuerza la copia de recuperación si hay cambios sin guardar.
/// El intervalo de autosave no puede dejar fuera los últimos segundos de
/// trabajo solo porque el usuario haya cerrado la pantalla.
pub fn cerrar(state: &mut EditorApp) {
    // Salir no reanuda lo que la edición pausó: el editor se descarta.
    state.reanudar_al_terminar_edicion = false;
    EstadoTexto::cerrar_sesion(state);
    state.ultimo_chequeo = 0.0;
    state.ultima_escritura = None;
    autosave(state);
}

/// Tabla de textos del idioma activo, para los avisos que compone `update`.
fn txt(state: &EditorApp) -> &'static crate::textos::Textos {
    state.idioma.textos()
}

/// ¿El proyecto en memoria difiere del que está en disco? Cuentan captions,
/// hablantes, presets incrustados y el video abierto: editar un estilo sin
/// tocar texto también es un cambio sin guardar (y el autosave debe
/// recogerlo), y cambiar de video sin guardar se perdería al cerrar. El
/// playhead se mueve al reproducir y no es una edición.
pub fn sucio(state: &EditorApp) -> bool {
    let proyecto = state.editor.proyecto();
    proyecto.captions != state.limpio.captions
        || proyecto.hablantes != state.limpio.hablantes
        || proyecto.presets != state.limpio.presets
        || proyecto.ruta_video != state.limpio.ruta_video
}

/// ¿Hay un `.cdp` guardado y al día? Sin ruta no hay nada contra qué guardar:
/// un video recién abierto no está «sucio», pero decir «Saved» mentiría. Lo
/// usan la cabecera y la barra de estado; `sucio` a secas sigue gobernando
/// las confirmaciones de cierre.
pub fn guardado(state: &EditorApp) -> bool {
    guardado_con(state, sucio(state))
}

/// Igual que [`guardado`], pero reusa un `sucio` ya calculado en el frame.
pub fn guardado_con(state: &EditorApp, sucio: bool) -> bool {
    state.ruta_proyecto.is_some() && !sucio
}

/// Captions sin hablante asignado (los de la franja gris del final), para el
/// contador de la cabecera.
pub fn sin_asignar(state: &EditorApp) -> usize {
    state
        .editor
        .proyecto()
        .captions
        .iter()
        .filter(|caption| caption.hablante_id.is_none())
        .count()
}

/// Pares `(tecla, id)` de los hablantes abiertos, para resolver sus keybinds
/// (que son datos del proyecto, no atajos fijos de la app).
pub fn teclas_de_hablante(state: &EditorApp) -> Vec<(String, String)> {
    state
        .editor
        .proyecto()
        .hablantes
        .iter()
        .filter(|hablante| !hablante.tecla.is_empty())
        .map(|hablante| (hablante.tecla.clone(), hablante.id.clone()))
        .collect()
}

/// Estado de reproducción, para la política de repintado.
pub fn pausado(state: &EditorApp) -> bool {
    state.paused
}

/// mpv todavía está sirviendo un seek.
pub fn buscando(state: &EditorApp) -> bool {
    state.player.seeking()
}

/// Nombre base para los diálogos de exportar: el del proyecto (`mi.cdp` →
/// «mi») o, si aún no se guardó, el del video abierto. Sin ambos, genérico.
pub fn nombre_export(state: &EditorApp) -> String {
    state
        .ruta_proyecto
        .as_deref()
        .and_then(|ruta| ruta.file_stem())
        .or_else(|| std::path::Path::new(&state.video_path).file_stem())
        .and_then(|stem| stem.to_str())
        .filter(|stem| !stem.is_empty())
        .unwrap_or("subtitulos")
        .to_owned()
}

/// Nombre visible en la cabecera: el del proyecto (el `.cdp`), no
/// el del video. Sin ruta guardada no hay nombre: `sin_nombre` («Unnamed»).
pub fn nombre_proyecto<'a>(state: &'a EditorApp, sin_nombre: &'static str) -> &'a str {
    state
        .ruta_proyecto
        .as_deref()
        .and_then(|ruta| ruta.file_stem())
        .and_then(|stem| stem.to_str())
        .filter(|stem| !stem.is_empty())
        .unwrap_or(sin_nombre)
}

/// Seguro ante crash: cada 15 s, si hay cambios sin guardar, escribe una copia
/// del proyecto en `recovery.json`. Falla en silencio a propósito: si el disco
/// está lleno o no hay permisos, el aviso al usuario sigue siendo el guardado
/// manual, no esto.
fn autosave(state: &mut EditorApp) {
    let ahora = recovery_io::ms_ahora();
    // La decisión (¿toca escribir?) se toma una vez por segundo, no por frame:
    // comparar el proyecto entero 60 veces por segundo para nada es tirar CPU.
    if ahora - state.ultimo_chequeo < 1000.0 {
        return;
    }
    state.ultimo_chequeo = ahora;
    let n_captions = state.editor.proyecto().captions.len();
    if !rod_core::debe_guardar_recovery(sucio(state), n_captions, state.ultima_escritura, ahora) {
        return;
    }
    sincronizar_vista_en_proyecto(state);
    let mut proyecto = state.editor.proyecto().clone();
    proyecto.playhead = state.position;
    let ruta_proyecto = state
        .ruta_proyecto
        .as_ref()
        .map(|ruta| ruta.to_string_lossy().into_owned())
        .unwrap_or_default();
    let copia = rod_core::construir_recovery(proyecto, ruta_proyecto, ahora);
    state.ultima_escritura = Some(ahora);
    // Serializar y escribir fuera del hilo de la UI: en síncrono era el
    // lagazo periódico al guardar la copia automática.
    std::thread::spawn(move || {
        let texto = match rod_core::recovery::a_json(&copia) {
            Ok(texto) => texto,
            Err(error) => {
                eprintln!("no se pudo serializar la copia automática: {error}");
                return;
            }
        };
        if let Err(error) = recovery_io::escribir(&recovery_io::ruta(), Some(&texto)) {
            eprintln!("no se pudo escribir la copia automática: {error}");
        }
    });
}

/// Carga la copia automática ofrecida al arrancar. Es un proyecto completo con
/// su ruta de origen; si el video no abre no se toca nada y el aviso sigue en
/// pantalla, porque no hay otra forma de arreglarlo desde aquí.
fn recuperar(state: &mut EditorApp) {
    let Some(aviso) = state.recovery.take() else {
        return;
    };
    let ruta = if aviso.recovery.ruta_proyecto.is_empty() {
        None
    } else {
        Some(PathBuf::from(&aviso.recovery.ruta_proyecto))
    };
    if let Err(error) = cargar_proyecto(state, aviso.recovery.proyecto.clone(), ruta) {
        eprintln!("no se pudo recuperar el proyecto: {error}");
        state.recovery = Some(aviso);
        return;
    }
    // Recuperar no limpia el proyecto (`limpio` sigue siendo el de arranque):
    // el `.cdp` en disco es más viejo que lo recuperado, así que sigue
    // habiendo cambios sin guardar. Es lo que hace el oráculo, y además
    // protege el caso de un video que sí abrió pero cuyo proyecto estaba sin
    // guardar: lo recuperado solo existe en memoria.
    borrar_recovery(state);
}

/// Rechaza la copia automática: se borra para no volver a preguntar en cada
/// arranque.
fn descartar_recovery(state: &mut EditorApp) {
    state.recovery = None;
    borrar_recovery(state);
}

fn borrar_recovery(state: &mut EditorApp) {
    if let Err(error) = recovery_io::escribir(&recovery_io::ruta(), None) {
        eprintln!("no se pudo borrar la copia automática: {error}");
    }
    // Sin archivo no hay nada escrito: la próxima edición guarda al instante
    // en vez de esperar los 15 s del intervalo.
    state.ultima_escritura = None;
}

/// Resumen de «Exportar SRT por hablante» para la barra de estado. Dice lo que
/// el usuario no ve: cuántos captions quedaron sin hablante y si hubo solapes.
fn resumen_srt(
    exportacion: &ExportacionSrt,
    escritos: usize,
    textos: &crate::textos::Textos,
) -> String {
    if escritos == 0 {
        return textos.msg_exportados_srt_cero.to_owned();
    }
    let mut texto = textos.plantilla(textos.msg_exportados_srt, &[("n", escritos.to_string())]);
    if exportacion.sin_asignar > 0 {
        texto.push_str(&textos.plantilla(
            textos.msg_exportados_sin_hablante,
            &[("n", exportacion.sin_asignar.to_string())],
        ));
    }
    if exportacion.solapes > 0 {
        texto.push_str(&textos.plantilla(
            textos.msg_exportados_solapes,
            &[("n", exportacion.solapes.to_string())],
        ));
    }
    texto
}

/// Abre el video de un proyecto. No toca el estado: quien llama decide qué
/// hacer si falla (aviso, o seguir con lo que había).
fn abrir_video_de_proyecto(proyecto: &Proyecto) -> Result<rod_player::Player, String> {
    rod_player::Player::open(&proyecto.ruta_video).map_err(|error| {
        format!(
            "no se pudo abrir el video '{}': {error}",
            proyecto.ruta_video
        )
    })
}

/// Reemplaza el proyecto abierto entero: editor (con su historial), video y
/// playhead. Si el video del proyecto no abre, no se toca nada: esta app no
/// sabe trabajar un proyecto sin video (el oráculo ofrece seguir sin él; aquí
/// eso sería un estado que ninguna de las otras piezas entiende).
///
/// `ruta` es `None` cuando el proyecto nunca se guardó (un recovery de un
/// proyecto nuevo): se puede editar, pero «Guardar» volverá a preguntar dónde.
fn cargar_proyecto(
    state: &mut EditorApp,
    proyecto: Proyecto,
    ruta: Option<PathBuf>,
) -> Result<(), String> {
    let player = abrir_video_de_proyecto(&proyecto)?;
    cargar_proyecto_con_player(state, proyecto, ruta, player);
    Ok(())
}

/// La parte de [`cargar_proyecto`] que ya no puede fallar: con el reproductor
/// abierto, pisa editor, video y playhead. Separada para que un descarte abra
/// el video ANTES de cerrar la sesión que hay abierta.
fn cargar_proyecto_con_player(
    state: &mut EditorApp,
    proyecto: Proyecto,
    ruta: Option<PathBuf>,
    player: rod_player::Player,
) {
    let playhead = proyecto.playhead;
    let ruta_video = proyecto.ruta_video.clone();
    state.editor = EstadoEditor::nuevo(Documento {
        proyecto,
        // El `.cdp` no recuerda de qué formato venían los subtítulos; el
        // proyecto ya tiene los captions, así que da igual mientras no se
        // exporte.
        formato: FormatoSubtitulo::Srt,
        estilos_ass: Vec::new(),
    });
    // Igual que al abrir desde Inicio: un `.cdp` viejo (solo `presetId`)
    // materializa sus copias aquí también, antes de fijar `limpio`.
    let legados = presets_io::leer(&presets_io::ruta());
    materializar_presets(&mut state.editor, &state.biblioteca, &legados);
    if state.editor.proyecto().presets.is_empty() {
        state
            .editor
            .proyecto_mut()
            .presets
            .push(preset_por_defecto());
    }
    // Nada del proyecto anterior puede sobrevivir: ni sesiones de edición a
    // medias, ni borradores, ni filtros de audio, ni el preset que esperaba
    // restaurarse desde el toast.
    state.texto = EstadoTexto::vacio();
    state.editando_hablante = None;
    state.editando_texto = None;
    state.originales_texto.clear();
    state.inline = None;
    state.arrastre = None;
    state.borrador = String::new();
    state.borradores_preset.clear();
    state.borradores_hablante.clear();
    state.borradores_tecla.clear();
    state.ultimo_preset_borrado = None;
    state.mute_hablantes.clear();
    state.solo_hablantes.clear();
    state.pendiente_srt = None;
    state.importacion_pendiente = None;
    state.preset_seleccionado = None;
    // El registro en recientes del proyecto viejo no debe contar su
    // resultado en el nuevo.
    state.rx_registro = None;
    state.recovery = None;
    state.texturas_preset.clear();
    state.busqueda_subtitulos.clear();
    state.filtro_sin_asignar = false;
    state.filtro_cps_alto = false;
    state.portapapeles.clear();
    reemplazar_player(state, &ruta_video, player, playhead);
    // Después del reproductor: la ubicación restaurada se acota contra la
    // duración del video nuevo, no la del anterior.
    aplicar_vista_del_proyecto(state);
    state.ruta_proyecto = ruta;
    refrescar_preview(state);
    sincronizar_borrador(state);
}

/// Mueve el reproductor al segundo pedido. Un clic en la regla o en un hueco
/// del carril no es una edición: no toca el proyecto ni el historial.
/// Redondea al cuadro del video (`fps`; 25 si se desconoce) y acota a la
/// duración.
fn snap_a_frame(tiempo: f64, duracion: f64, fps: f64) -> f64 {
    let fps = if fps.is_finite() && fps > 0.0 {
        fps
    } else {
        25.0
    };
    let cuadro = 1.0 / fps;
    ((tiempo / cuadro).round() * cuadro).clamp(0.0, duracion.max(0.0))
}

fn buscar(state: &mut EditorApp, tiempo: f64) {
    state.position = tiempo.clamp(0.0, state.duration);
    state.frame_pendiente = true;
    if let Err(error) = state.player.seek(state.position) {
        eprintln!("no se pudo hacer seek desde el timeline: {error}");
    }
}

/// Modo de selección de la app. Es el comportamiento central del editor:
///
/// - **Suave** (`texto.manual == false`): manda el playhead. La línea que se
///   edita es la que contiene al playhead, y cambia sola al reproducir o
///   hacer scrub. No hay selección «puesta» por el usuario (la lista de
///   `editor.seleccion` está vacía o es residual).
/// - **Duro** (`texto.manual == true`): el usuario fijó la selección a mano
///   (clic en lista o clip, Ctrl/Shift, atajos de hablante) y esa manda hasta
///   soltarla, aunque el playhead pase por encima de otras líneas.
///
/// Se suelta a suave con clic en el fondo o la regla, scrub, paso de cuadro
/// (`Step`) o Escape en la timeline. Arrastrar un clip (bordes o bloque) NO
/// cambia de modo: en suave no crea selección dura, porque el arrastre lleva
/// sus propios ids; en duro conserva la selección que ya había. Un clic sin
/// arrastre sobre un clip sí lo fija al soltar (en suave pasa a duro con ese
/// clip), igual que hacer clic en la lista. En suave,
/// Alt+←/→ navega diálogos sin salir de suave: el playhead entra un cuadro
/// dentro del diálogo alcanzado y `texto.salto` lo retiene ahí aunque haya
/// solapes.
pub(crate) enum ModoSeleccion {
    Suave,
    Duro,
}

impl ModoSeleccion {
    /// El modo actual según el booleano de `EstadoTexto`.
    pub fn de(state: &EditorApp) -> Self {
        if state.texto.manual {
            Self::Duro
        } else {
            Self::Suave
        }
    }

    /// `true` si el usuario fijó la selección a mano.
    pub fn es_duro(&self) -> bool {
        matches!(self, Self::Duro)
    }
}

/// Clic en el fondo o en la regla: la selección manual se suelta para que el
/// playhead vuelva a elegir la línea (el `Tick` autoselecciona mientras
/// `texto.manual` sea falso).
fn soltar_seleccion(state: &mut EditorApp) {
    state.editor.seleccion.clear();
    state.texto.manual = false;
    state.texto.salto = None;
    sincronizar_borrador(state);
}

/// Hay un arrastre de clip (borde o bloque) en curso: durante el gesto el
/// scrub no debe mover el playhead.
fn arrastre_de_clip(state: &EditorApp) -> bool {
    matches!(
        state.arrastre.as_ref().map(|arrastre| &arrastre.modo),
        Some(timeline::Modo::Borde { .. } | timeline::Modo::Bloque { .. })
    )
}

/// Cambia el zoom dejando quieto `ancla` (px) y deja la ventana dentro del
/// video: al alejarse, un inicio que cabía puede quedar más allá del final.
fn aplicar_escala(state: &mut EditorApp, escala: f64, ancla: f32) {
    let maxima = timeline::Vista::escala_maxima(state.duration, state.ancho_timeline);
    let vista = state.vista.con_escala(escala, ancla, maxima);
    state.vista = vista.acotar(state.duration, state.ancho_timeline);
}

/// La ventana del timeline persigue al playhead mientras el usuario no la haya
/// tomado a mano (rueda o botón «manual»).
///
/// Se hace en el `Tick` y no al cambiar `position` porque el desplazamiento es
/// animado: cada frame avanza un 12 % del camino que falta, así un seek grande
/// no da un salto seco. Durante un arrastre no se toca la vista: el usuario
/// tiene el ratón en un punto concreto y moverle el mundo bajo el dedo es un
/// bug de sensación.
fn seguir_playhead(state: &mut EditorApp) {
    if !state.seguir || state.ancho_timeline <= 0.0 || state.arrastre.is_some() || state.arrastrando
    {
        return;
    }
    if let Some(objetivo) = timeline::objetivo_de_seguimiento(
        state.vista,
        state.position,
        state.duration,
        state.ancho_timeline,
    ) {
        state.objetivo_vista = Some(objetivo);
    }
    let Some(objetivo) = state.objetivo_vista else {
        return;
    };
    let (duracion, ancho) = (state.duration, state.ancho_timeline);
    if !timeline::acercar(&mut state.vista, objetivo, duracion, ancho) {
        state.objetivo_vista = None;
    }
}

/// Reconstruye el `.ass` del proyecto y rasteriza las capas de la posición
/// actual. Se llama tras cada edición: el video no cambia, pero los subtítulos
/// sí, y en pausa mpv no entrega un frame nuevo para disparar el repintado.
fn refrescar_preview(state: &mut EditorApp) {
    let ass = ass_del_proyecto(&state.editor, &state.editor.proyecto().presets);
    state.subtitles.cargar(&ass);
    let position = state.position;
    state.layers = Arc::new(
        state
            .subtitles
            .render((position * 1000.0) as i64)
            .iter()
            .map(Capa::desde)
            .collect(),
    );
}

/// Copia dentro del proyecto los estilos que sus hablantes referencian por
/// `presetId` y aún no están incrustados (proyectos viejos): primero la
/// biblioteca global, después el archivo legado del oráculo. Un id que no
/// está en ninguna parte queda colgando y exporta con el Default, como antes.
fn materializar_presets(editor: &mut EstadoEditor, biblioteca: &Biblioteca, legados: &[PresetAss]) {
    let ids: Vec<String> = editor
        .proyecto()
        .hablantes
        .iter()
        .filter_map(|hablante| hablante.preset_id.clone())
        .collect();
    for id in ids {
        if editor.proyecto().presets.iter().any(|p| p.id == id) {
            continue;
        }
        let copia = if let Some(plantilla) = biblioteca
            .plantillas_estilo
            .iter()
            .find(|t| t.preset.id == id)
        {
            let mut copia = plantilla.preset.clone();
            copia.origin = Some(OrigenPlantilla {
                plantilla_id: id.clone(),
                nombre_biblioteca: plantilla.preset.nombre.clone(),
                rev: plantilla.rev,
                huella: hash_estilo(&copia),
            });
            Some(copia)
        } else if let Some(legado) = legados.iter().find(|p| p.id == id) {
            let mut copia = legado.clone();
            copia.origin = Some(OrigenPlantilla {
                plantilla_id: id.clone(),
                nombre_biblioteca: legado.nombre.clone(),
                rev: 1,
                huella: hash_estilo(&copia),
            });
            Some(copia)
        } else {
            None
        };
        if let Some(copia) = copia {
            editor.proyecto_mut().presets.push(copia);
        }
    }
}

/// Escribe la biblioteca global. `false` deja el error en `state.mensaje`.
fn guardar_biblioteca(state: &mut EditorApp) -> bool {
    if state.biblioteca_bloqueada {
        state.mensaje = Some(txt(state).msg_biblioteca_bloqueada_escritura.to_owned());
        return false;
    }
    match biblioteca_io::escribir(&state.ruta_biblioteca, &state.biblioteca) {
        Ok(()) => true,
        Err(error) => {
            state.mensaje = Some(txt(state).plantilla(
                txt(state).msg_guardar_biblioteca_error,
                &[("error", error.to_string())],
            ));
            false
        }
    }
}

/// Ahora en epoch ms, como las fechas del recovery del oráculo.
fn ahora_ms() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duracion| duracion.as_millis() as f64)
        .unwrap_or(0.0)
}

/// Crea un speaker en el proyecto desde una plantilla de la biblioteca: el
/// estilo entra como copia (id local nuevo, sin origen) y la tecla del
/// template solo se respeta si está libre; si no, queda la libre automática.
fn crear_speaker_desde_plantilla(state: &mut EditorApp, plantilla: &PlantillaHablante) -> String {
    let mut estilo = plantilla.estilo.clone();
    estilo.id = rod_core::nuevo_preset().id;
    estilo.origin = None;
    state.editor.proyecto_mut().presets.push(estilo.clone());
    let nuevo_id = state.editor.agregar_hablante().unwrap_or_default();
    let tecla_libre = plantilla.tecla.len() == 1
        && !state
            .editor
            .proyecto()
            .hablantes
            .iter()
            .any(|hablante| hablante.id != nuevo_id && hablante.tecla == plantilla.tecla);
    if let Some(hablante) = state
        .editor
        .proyecto_mut()
        .hablantes
        .iter_mut()
        .find(|hablante| hablante.id == nuevo_id)
    {
        if !plantilla.speaker_name.is_empty() {
            hablante.nombre = plantilla.speaker_name.clone();
        }
        if !plantilla.color.is_empty() {
            hablante.color = plantilla.color.clone();
        }
        hablante.preset_id = Some(estilo.id.clone());
        if tecla_libre {
            hablante.tecla = plantilla.tecla.clone();
        }
    }
    nuevo_id
}

/// Zoom y ubicación guardados en el proyecto, si los hay. Sin escala
/// guardada (proyecto viejo) devuelve `None`: manda el encaje por defecto.
fn vista_restaurada(vista: Option<&rod_core::VistaProyecto>) -> Option<timeline::Vista> {
    let vista = vista?;
    let escala = vista.escala.filter(|escala| escala.is_finite())?;
    Some(timeline::Vista {
        escala: escala.max(timeline::Vista::ESCALA_MINIMA),
        inicio: vista.inicio.unwrap_or(0.0).max(0.0),
    })
}

/// Aplica al estado la vista del timeline guardada en el proyecto (o los
/// defaults si el proyecto no trae ninguna: proyectos viejos).
fn aplicar_vista_del_proyecto(state: &mut EditorApp) {
    let (altura, ocultar) = match &state.editor.proyecto().vista {
        Some(vista) => (
            AlturaPista::desde_texto(&vista.altura_pista),
            vista.ocultar_vacios,
        ),
        None => (AlturaPista::default(), false),
    };
    state.altura_pista = altura;
    state.ocultar_vacios = ocultar;
    state.vista = match vista_restaurada(state.editor.proyecto().vista.as_ref()) {
        Some(restaurada) => restaurada.acotar(state.duration, state.ancho_timeline),
        None => timeline::Vista::default(),
    };
}

/// Confirmación genérica de descarte por cambios sin guardar: el cuerpo y el
/// botón varian si se va a abrir otro proyecto o a cerrar la app; el aviso de
/// la copia de recuperación es el mismo y va en el cuerpo de cada caso.
fn pedir_confirmacion_cambios(
    state: &mut EditorApp,
    cuerpo: &'static str,
    confirmar: &'static str,
    accion: AccionConfirmable,
) {
    let textos = txt(state);
    state.confirmacion_pendiente = Some(ConfirmacionPendiente {
        titulo: textos.cambios_sin_guardar_titulo.to_owned(),
        cuerpo: cuerpo.to_owned(),
        confirmar: confirmar.to_owned(),
        accion,
    });
}

/// Deja el zoom y la ubicación actuales escritos en la vista del proyecto.
/// Se llama al guardar (y en la copia de recuperación): la vista no cuenta
/// como cambio sin guardar (`sucio` no la compara).
fn sincronizar_vista_en_proyecto(state: &mut EditorApp) {
    state.editor.proyecto_mut().vista = Some(rod_core::VistaProyecto {
        altura_pista: state.altura_pista.como_texto().to_owned(),
        ocultar_vacios: state.ocultar_vacios,
        escala: Some(state.vista.escala),
        inicio: Some(state.vista.inicio),
    });
}

/// Borra un hablante y sus referencias, refrescando el preview si cambió algo.
fn borrar_hablante_directo(state: &mut EditorApp, id: &str) {
    state.editando_hablante = None;
    if state.editor.borrar_hablante(id) {
        refrescar_preview(state);
    }
}

/// Deja lista la confirmación para sobrescribir la plantilla de origen de un
/// preset que divergió de ella.
fn pedir_confirmacion_sobrescribir(state: &mut EditorApp, preset: &PresetAss) {
    let Some(origen) = &preset.origin else {
        return;
    };
    let Some(entrada) = state
        .biblioteca
        .plantillas_estilo
        .iter()
        .find(|entrada| entrada.preset.id == origen.plantilla_id)
    else {
        return;
    };
    state.confirmacion_pendiente = Some(ConfirmacionPendiente {
        titulo: txt(state).plantilla(
            txt(state).confirmar_sobrescribir_titulo,
            &[("nombre", entrada.preset.nombre.clone())],
        ),
        cuerpo: txt(state).plantilla(
            txt(state).confirmar_sobrescribir_cuerpo,
            &[
                ("rev", entrada.rev.to_string()),
                ("nombre", preset.nombre.clone()),
            ],
        ),
        confirmar: txt(state).confirmar_sobrescribir.to_owned(),
        accion: AccionConfirmable::SobrescribirPlantilla(preset.id.clone()),
    });
}

/// Los estilos viven en el proyecto: editarlos ya no escribe ningún archivo
/// global. Se persisten con el proyecto (`.cdp` y recovery, que lo envuelve
/// entero) y aquí solo queda refrescar el preview, que lee los incrustados.
fn guardar_presets(state: &mut EditorApp) -> Tarea {
    refrescar_preview(state);
    Tarea::Ninguna
}

/// El `text_input` muestra el texto del caption seleccionado. Sin selección
/// (o con varios) queda vacío: no hay un texto único que editar.
/// Fila compacta de la lista de captions: índice, tiempos y texto.
pub fn etiqueta_caption(indice: usize, inicio: f64, fin: f64, texto: &str) -> String {
    format!(
        "{indice:02}  {} → {}  {texto}",
        rod_core::format_time(inicio),
        rod_core::format_time(fin)
    )
}

/// Duración en segundos con dos decimales, como la muestra el inspector.
pub fn duracion_texto(inicio: f64, fin: f64) -> String {
    format!("{:.2} s", (fin - inicio).max(0.0))
}

fn sincronizar_borrador(state: &mut EditorApp) {
    let id = match state.editor.seleccion.as_slice() {
        [id] => Some(id.clone()),
        _ => None,
    };
    state.borrador = id
        .as_deref()
        .and_then(|id| state.editor.texto_de(id).map(str::to_owned))
        .unwrap_or_default();
    let tiempos = id.and_then(|id| {
        state
            .editor
            .proyecto()
            .captions
            .iter()
            .find(|caption| caption.id == id)
            .map(|caption| (caption.inicio, caption.fin))
    });
    state.borrador_inicio = tiempos
        .map(|(inicio, _)| rod_core::format_time(inicio))
        .unwrap_or_default();
    state.borrador_fin = tiempos
        .map(|(_, fin)| rod_core::format_time(fin))
        .unwrap_or_default();
}

/// Identificador único para captions nuevos, sin depender de una crate más.
/// Lleva un contador además del reloj: dos llamadas en el mismo tick de nanos
/// no pueden colisionar.
fn id_nuevo() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static CONTADOR: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duracion| duracion.as_nanos())
        .unwrap_or(0);
    let n = CONTADOR.fetch_add(1, Ordering::Relaxed);
    format!("cap-{nanos}-{n}")
}

/// Compone la lógica pura de `rod_core::autosubs`: turnos del TXT → números
/// asignados a cada cue → hablantes con ids → captions con `hablante_id`.
/// El orden de los hablantes es el de `hablantes_desde_nombres` (numérico).
fn aplicar_autosubs(
    captions: &[rod_core::Caption],
    turnos: &[rod_core::TurnoAutosubs],
) -> (Vec<rod_core::Hablante>, Vec<rod_core::Caption>) {
    use rod_core::{asignar_hablantes_por_texto, hablantes_desde_nombres};

    let numeros = asignar_hablantes_por_texto(captions, turnos);
    let distintos: Vec<String> = numeros
        .iter()
        .flatten()
        .cloned()
        .collect::<std::collections::HashSet<_>>()
        .into_iter()
        .collect();
    let hablantes = hablantes_desde_nombres(&distintos);
    let id_por_numero: std::collections::HashMap<String, String> = hablantes
        .iter()
        .map(|hablante| {
            (
                hablante
                    .nombre
                    .strip_prefix("Hablante ")
                    .unwrap_or_default()
                    .to_owned(),
                hablante.id.clone(),
            )
        })
        .collect();
    let captions_asignados = captions
        .iter()
        .zip(numeros)
        .map(|(caption, numero)| rod_core::Caption {
            hablante_id: numero.and_then(|numero| id_por_numero.get(&numero).cloned()),
            ..caption.clone()
        })
        .collect();
    (hablantes, captions_asignados)
}

/// Un único manejador para el menú y el teclado: los dos entregan un `Comando`.
fn ejecutar_comando(state: &mut EditorApp, comando: Comando) -> Tarea {
    use Comando as C;
    match comando {
        C::Guardar => update(state, MensajeEditor::GuardarProyecto),
        C::GuardarComo => update(state, MensajeEditor::GuardarProyectoComo),
        C::ExportarSrt => update(state, MensajeEditor::ExportarSrtHablantes),
        C::ExportarJson => update(state, MensajeEditor::ExportarJson),
        C::ExportarAss => update(state, MensajeEditor::ExportarAss),
        C::Estilos => update(state, MensajeEditor::Panel(Panel::Estilos)),
        C::AbrirBiblioteca => update(
            state,
            MensajeEditor::AbrirBiblioteca(ContextoBiblioteca::Proyecto),
        ),
        C::ImportarBiblioteca => update(state, MensajeEditor::SolicitarImportarBiblioteca),
        C::ExportarBiblioteca => update(state, MensajeEditor::SolicitarExportarBiblioteca),
        C::PanelSubtitulos => update(state, MensajeEditor::Panel(Panel::Subtitulos)),
        C::PanelHablantes => update(state, MensajeEditor::Panel(Panel::Hablantes)),
        C::PanelEstilos => update(state, MensajeEditor::Panel(Panel::Estilos)),
        C::Deshacer => update(state, MensajeEditor::Deshacer),
        C::Rehacer => update(state, MensajeEditor::Rehacer),
        C::ReproducirPausa => update(state, MensajeEditor::PlayPause),
        C::Retroceder => update(state, MensajeEditor::Step(-5.0)),
        C::Avanzar => update(state, MensajeEditor::Step(5.0)),
        C::RetrocederFino => update(state, MensajeEditor::Step(-0.1)),
        C::AvanzarFino => update(state, MensajeEditor::Step(0.1)),
        C::Eliminar => update(state, MensajeEditor::BorrarSeleccion),
        C::Hablante(numero) => {
            let tecla = numero.to_string();
            let id = state
                .editor
                .proyecto()
                .hablantes
                .iter()
                .find(|hablante| hablante.tecla == tecla)
                .map(|hablante| hablante.id.clone());
            match id {
                Some(id) => update(state, MensajeEditor::AsignarHablante(Some(id))),
                None => {
                    state.mensaje = Some(txt(state).plantilla(
                        txt(state).msg_sin_hablante_tecla,
                        &[("tecla", numero.to_string())],
                    ));
                    Tarea::Ninguna
                }
            }
        }
        C::NudgeIzquierda => nudge_seleccion(state, -0.1),
        C::NudgeDerecha => nudge_seleccion(state, 0.1),
        C::AgregarFragmento => agregar_fragmento(state),
        C::Dividir => dividir_en_playhead(state),
        C::Entrada => update(state, MensajeEditor::MarcarEntrada),
        C::Salida => update(state, MensajeEditor::MarcarSalida),
        C::AlternarSnap => update(state, MensajeEditor::AlternarSnap),
        C::Unir => {
            let id = state.editor.seleccion.first().cloned();
            id.map_or(Tarea::Ninguna, |id| {
                update(state, MensajeEditor::UnirConSiguiente(id))
            })
        }
        C::CaptionAnterior => ciclar_caption(state, -1),
        C::CaptionSiguiente => ciclar_caption(state, 1),
        C::SimultaneoArriba => ciclar_simultaneo(state, -1),
        C::SimultaneoAbajo => ciclar_simultaneo(state, 1),
        C::Copiar => copiar(state),
        C::Pegar => pegar(state),
        C::VelocidadMas | C::VelocidadMenos => {
            let actual = VELOCIDADES
                .iter()
                .position(|velocidad| velocidad == &state.velocidad)
                .unwrap_or(2);
            let salto = if comando == C::VelocidadMas { 1 } else { -1 };
            let indice =
                (actual as isize + salto).clamp(0, VELOCIDADES.len() as isize - 1) as usize;
            update(state, MensajeEditor::Velocidad(VELOCIDADES[indice]))
        }
        C::EditarTexto => {
            if state.editor.seleccion.len() > 1 {
                state.mensaje = Some(txt(state).msg_un_solo_subtitulo.to_owned());
                Tarea::Ninguna
            } else {
                // Editar con el video corriendo es imposible: el objetivo salta
                // con el playhead. Se pausa y se reanuda al cerrar la sesión.
                pausar_para_editar(state);
                state.texto.foco = true;
                // Como Ctrl+A: teclear reemplaza el texto entero.
                state.texto.seleccionar_todo = true;
                Tarea::Ninguna
            }
        }
        C::Buscar => {
            state.panel = Panel::Subtitulos;
            state.buscar_foco = true;
            Tarea::Ninguna
        }
        C::SoltarSeleccion => {
            // Esc: de selección manual a suave (el playhead vuelve a elegir).
            // Con un modal abierto el Escape es del modal, no de esto.
            if state.confirmacion_pendiente.is_none() && !state.biblioteca_abierta {
                soltar_seleccion(state);
            }
            Tarea::Ninguna
        }
        C::RegenerarWaveform => {
            regenerar_waveform(state);
            Tarea::Ninguna
        }
        C::Ayuda => {
            state.mensaje = Some(txt(state).msg_ayuda_atajos.to_owned());
            Tarea::Ninguna
        }
        C::ImportarAutosubs => importar_autosubs(state),
        C::ImportarDiarizado => Tarea::ImportarDiarizado,
        C::CargarSrt | C::CargarAss => cargar_subtitulos(state, comando == C::CargarAss),
        C::NuevoProyecto | C::AbrirProyecto | C::AbrirVideo => {
            state.mensaje = Some(txt(state).msg_menu_inicio.to_owned());
            Tarea::Ninguna
        }
        C::CerrarApp => update(state, MensajeEditor::PedirCerrarApp),
        // El enrutador abre Ajustes, AcercaDe y vuelve al inicio antes de llegar aquí.
        C::Ajustes | C::VolverAlInicio | C::AcercaDe => Tarea::Ninguna,
    }
}

/// Par SRT+TXT del oráculo: se pide el SRT, se busca el TXT gemelo en la misma
/// carpeta y, si no está, se pide en un segundo diálogo.
fn importar_autosubs(_state: &mut EditorApp) -> Tarea {
    // El primer diálogo (SRT) se pide al front-end; el resultado llega como
    // `MensajeEditor::DialogoAutosubsSrt`.
    Tarea::ImportarSrt
}

fn importar_autosubs_srt(state: &mut EditorApp, ruta_srt: Option<PathBuf>) -> Tarea {
    use rod_core::parse_srt;

    let Some(ruta_srt) = ruta_srt else {
        return Tarea::Ninguna;
    };
    let Ok(texto_srt) = std::fs::read_to_string(&ruta_srt) else {
        state.mensaje = Some(txt(state).msg_srt_ilegible.to_owned());
        return Tarea::Ninguna;
    };
    let captions = parse_srt(&texto_srt);
    if captions.is_empty() {
        state.mensaje = Some(txt(state).msg_srt_vacio.to_owned());
        return Tarea::Ninguna;
    }

    // El texto se guarda antes de buscar el gemelo: `importar_autosubs_txt`
    // lo necesita tanto si el TXT ya está al lado como si hay que pedirlo en
    // un segundo diálogo. Guardarlo solo en la segunda rama hacía que un par
    // SRT+TXT completo importara cero captions sin ningún mensaje de error.
    state.pendiente_srt = Some(texto_srt);
    let gemelo = ruta_srt.with_extension("txt");
    if gemelo.is_file() {
        return importar_autosubs_txt(state, Some(gemelo));
    }
    Tarea::ImportarTxt
}

fn importar_autosubs_txt(state: &mut EditorApp, ruta_txt: Option<PathBuf>) -> Tarea {
    use rod_core::{parse_autosubs_txt, parse_srt};

    // Se toma siempre: si el TXT no llega o no se puede leer, el SRT que lo
    // esperaba no queda colgado para la próxima importación.
    let Some(texto_srt) = state.pendiente_srt.take() else {
        return Tarea::Ninguna;
    };
    let Some(ruta_txt) = ruta_txt else {
        return Tarea::Ninguna;
    };
    let Ok(texto_txt) = std::fs::read_to_string(&ruta_txt) else {
        state.mensaje = Some(txt(state).msg_txt_ilegible.to_owned());
        return Tarea::Ninguna;
    };
    let captions = parse_srt(&texto_srt);
    let turnos = parse_autosubs_txt(&texto_txt);
    let (hablantes, captions) = aplicar_autosubs(&captions, &turnos);
    let asignados = captions
        .iter()
        .filter(|caption| caption.hablante_id.is_some())
        .count();

    let mut proyecto = state.editor.proyecto().clone();
    proyecto.hablantes = hablantes;
    proyecto.captions = captions;
    let documento = Documento {
        proyecto,
        formato: FormatoSubtitulo::Srt,
        estilos_ass: Vec::new(),
    };
    let resumen = txt(state).plantilla(
        txt(state).msg_autosubs_importados,
        &[
            ("lineas", documento.proyecto.captions.len().to_string()),
            ("asignados", asignados.to_string()),
        ],
    );
    solicitar_importacion(state, documento, None, resumen);
    Tarea::Ninguna
}

/// Importa un SRT ya diarizado: cada cue trae `[Speaker N]` al inicio del
/// texto. Crea un hablante por número distinto y quita la etiqueta.
fn importar_diarizado_srt(state: &mut EditorApp, ruta: Option<PathBuf>) -> Tarea {
    use rod_core::parse_srt;

    let Some(ruta) = ruta else {
        return Tarea::Ninguna;
    };
    let Ok(texto) = std::fs::read_to_string(&ruta) else {
        state.mensaje = Some(txt(state).msg_srt_ilegible.to_owned());
        return Tarea::Ninguna;
    };
    let captions = parse_srt(&texto);
    if captions.is_empty() {
        state.mensaje = Some(txt(state).msg_srt_vacio.to_owned());
        return Tarea::Ninguna;
    }
    let (hablantes, captions) = captions_diarizados(captions);
    let asignados = captions
        .iter()
        .filter(|caption| caption.hablante_id.is_some())
        .count();

    let mut proyecto = state.editor.proyecto().clone();
    proyecto.hablantes = hablantes;
    proyecto.captions = captions;
    let documento = Documento {
        proyecto,
        formato: FormatoSubtitulo::Srt,
        estilos_ass: Vec::new(),
    };
    let resumen = txt(state).plantilla(
        txt(state).msg_diarizado_importado,
        &[
            ("lineas", documento.proyecto.captions.len().to_string()),
            ("asignados", asignados.to_string()),
        ],
    );
    solicitar_importacion(state, documento, None, resumen);
    Tarea::Ninguna
}

/// Reparte los cues diarizados por hablante: un hablante por número de
/// etiqueta (con su tecla de turno) y el texto sin `[Speaker N]`.
fn captions_diarizados(
    captions: Vec<rod_core::Caption>,
) -> (Vec<rod_core::Hablante>, Vec<rod_core::Caption>) {
    use rod_core::{hablantes_desde_nombres, separar_etiqueta_hablante};

    let mut numeros: Vec<String> = Vec::new();
    for caption in &captions {
        if let (Some(numero), _) = separar_etiqueta_hablante(&caption.texto)
            && !numeros.iter().any(|visto| visto == numero)
        {
            numeros.push(numero.to_owned());
        }
    }
    let hablantes = hablantes_desde_nombres(&numeros);
    let id_por_numero: std::collections::HashMap<String, String> = hablantes
        .iter()
        .map(|hablante| {
            (
                hablante
                    .nombre
                    .strip_prefix("Hablante ")
                    .unwrap_or_default()
                    .to_owned(),
                hablante.id.clone(),
            )
        })
        .collect();
    let captions = captions
        .into_iter()
        .map(|caption| {
            let (numero, texto) = separar_etiqueta_hablante(&caption.texto);
            rod_core::Caption {
                hablante_id: numero.and_then(|numero| id_por_numero.get(numero).cloned()),
                texto: texto.to_owned(),
                ..caption
            }
        })
        .collect();
    (hablantes, captions)
}

fn nudge_seleccion(state: &mut EditorApp, delta: f64) -> Tarea {
    let duracion = state.duration;
    let ids = state.editor.seleccion.clone();
    if ids.is_empty() {
        return Tarea::Ninguna;
    }
    // Tiempos capturados en una pasada: `editar_tiempos` reordena la lista
    // entera en cada caption y aquí se mueven todos de golpe. El clamp por
    // caption es el mismo que el suyo y el orden se restaura una sola vez.
    let en_seleccion: std::collections::HashSet<&str> = ids.iter().map(String::as_str).collect();
    let tiempos: HashMap<String, (f64, f64)> = state
        .editor
        .proyecto()
        .captions
        .iter()
        .filter(|caption| en_seleccion.contains(caption.id.as_str()))
        .map(|caption| (caption.id.clone(), (caption.inicio, caption.fin)))
        .collect();
    // Un solo paso de historial para todo el nudge.
    state.editor.registrar_historial();
    {
        let captions = &mut state.editor.proyecto_mut().captions;
        for id in &ids {
            let Some(&(inicio, fin)) = tiempos.get(id) else {
                continue;
            };
            let Some(caption) = captions.iter_mut().find(|caption| &caption.id == id) else {
                continue;
            };
            let actual = caption.clone();
            let (inicio, fin) = rod_core::clamp_caption_tiempos(
                inicio + delta,
                fin + delta,
                duracion,
                Some(&actual),
            );
            caption.inicio = inicio;
            caption.fin = fin;
        }
        captions.sort_by(|left, right| left.inicio.total_cmp(&right.inicio));
    }
    refrescar_preview(state);
    Tarea::Ninguna
}

fn agregar_fragmento(state: &mut EditorApp) -> Tarea {
    let inicio = state.position;
    let fin = (inicio + 2.0).min(state.duration.max(inicio + 0.5));
    let caption = rod_core::Caption {
        id: id_nuevo(),
        inicio,
        fin,
        texto: String::new(),
        hablante_id: None,
    };
    let id = caption.id.clone();
    // Un fragmento nuevo es una edición: tiene que poder deshacerse.
    state.editor.registrar_historial();
    state.editor.agregar(caption);
    // La línea nace seleccionada y con el teclado capturado: crearla vacía
    // y dejar el foco en la timeline obligaba a hacer clic en el campo.
    state.editor.seleccionar_uno(&id);
    state.texto.objetivo = Some(id);
    state.texto.borrador = String::new();
    state.texto.original = String::new();
    state.texto.manual = true;
    pausar_para_editar(state);
    state.texto.foco = true;
    state.texto.lineas = 1;
    refrescar_preview(state);
    Tarea::Ninguna
}

/// El playhead elige la primera línea que lo contiene mientras el usuario no
/// haya fijado una a mano.
pub fn autoseleccionar_bajo_playhead(state: &mut EditorApp) {
    if state.texto.manual {
        return;
    }
    // El ancla de Alt+flechas manda sobre el primero del solape mientras el
    // playhead siga dentro del diálogo anclado.
    let id = state
        .texto
        .salto
        .as_ref()
        .filter(|id| {
            state.editor.proyecto().captions.iter().any(|caption| {
                &caption.id == *id
                    && state.position >= caption.inicio
                    && state.position <= caption.fin
            })
        })
        .cloned()
        .or_else(|| estado_bajo_playhead(state).first().cloned());
    if let Some(id) = id {
        if state.editor.seleccion != [id.clone()] {
            state.editor.seleccionar_uno(&id);
            sincronizar_borrador(state);
        }
    } else if !state.editor.seleccion.is_empty() {
        state.editor.seleccion.clear();
    }
}

/// Ids de las líneas que contienen el playhead, en orden de lista.
pub fn estado_bajo_playhead(state: &EditorApp) -> Vec<String> {
    state
        .editor
        .proyecto()
        .captions
        .iter()
        .filter(|caption| state.position >= caption.inicio && state.position <= caption.fin)
        .map(|caption| caption.id.clone())
        .collect()
}

/// Flechas verticales dentro del campo: alterna entre líneas solapadas.
/// Flechas verticales dentro del campo: alterna entre las líneas solapadas
/// bajo el playhead. En duro cambia la selección manual; en suave deja un
/// ancla (`salto`) en la elegida para que el autoselector la respete mientras
/// el playhead siga dentro, sin salir del modo suave.
pub fn ciclar_bajo_playhead(state: &mut EditorApp, paso: i32) {
    let ids = estado_bajo_playhead(state);
    if ids.is_empty() {
        return;
    }
    let actual = state
        .editor
        .seleccion
        .first()
        .and_then(|id| ids.iter().position(|otro| otro == id))
        .unwrap_or(0);
    let siguiente = (actual as i32 + paso).rem_euclid(ids.len() as i32) as usize;
    state.editor.seleccionar_uno(&ids[siguiente]);
    if state.texto.manual {
        state.texto.salto = None;
    } else {
        state.texto.salto = Some(ids[siguiente].clone());
    }
    sincronizar_borrador(state);
}

/// Devuelve al mismo sitio el último preset borrado. Lo usan el toast y
/// `Deshacer`, para que restaurar desde uno y desde el otro sea idéntico.
fn restaurar_ultimo_preset(state: &mut EditorApp) -> Tarea {
    if let Some((preset, posicion)) = state.ultimo_preset_borrado.take() {
        let posicion = posicion.min(state.editor.proyecto().presets.len());
        state
            .editor
            .proyecto_mut()
            .presets
            .insert(posicion, preset.clone());
        state.preset_seleccionado = Some(preset.id);
        return guardar_presets(state);
    }
    Tarea::Ninguna
}

/// Asigna el preset a todos los hablantes de los captions seleccionados en
/// un solo paso de historial (el patrón de `asignar_a_seleccion`).
pub fn aplicar_a_seleccion_agrupado(state: &mut EditorApp, preset_id: &str) {
    let ids: Vec<String> = {
        let proyecto = state.editor.proyecto();
        let mut vistos = Vec::new();
        for caption_id in &state.editor.seleccion {
            if let Some(hablante_id) = proyecto
                .captions
                .iter()
                .find(|caption| &caption.id == caption_id)
                .and_then(|caption| caption.hablante_id.clone())
                && !vistos.contains(&hablante_id)
            {
                vistos.push(hablante_id);
            }
        }
        vistos
    };
    if ids.is_empty() {
        return;
    }
    state.editor.registrar_historial();
    {
        let hablantes = &mut state.editor.proyecto_mut().hablantes;
        for hablante in hablantes.iter_mut() {
            if ids.contains(&hablante.id) {
                hablante.preset_id = Some(preset_id.to_owned());
            }
        }
    }
    refrescar_preview(state);
}

/// `[` fija la entrada y `]` la salida en el playhead, sobre la selección.
fn marcar_tiempo(state: &mut EditorApp, entrada: bool) {
    let Some(id) = state.editor.seleccion.first().cloned() else {
        return;
    };
    let Some(caption) = state
        .editor
        .proyecto()
        .captions
        .iter()
        .find(|caption| caption.id == id)
        .cloned()
    else {
        return;
    };
    let t = state.position.clamp(0.0, state.duration);
    let (inicio, fin) = if entrada {
        (t.min(caption.fin), caption.fin)
    } else {
        (caption.inicio, t.max(caption.inicio))
    };
    if (inicio, fin) == (caption.inicio, caption.fin) {
        return;
    }
    state.editor.registrar_historial();
    state
        .editor
        .editar_tiempos(&id, inicio, fin, state.duration);
    refrescar_preview(state);
}

fn dividir_en_playhead(state: &mut EditorApp) -> Tarea {
    let Some(id) = state.editor.seleccion.first().cloned() else {
        return Tarea::Ninguna;
    };
    let Some(caption) = state
        .editor
        .proyecto()
        .captions
        .iter()
        .find(|caption| caption.id == id)
        .cloned()
    else {
        return Tarea::Ninguna;
    };
    let corte = state
        .position
        .clamp(caption.inicio + 0.05, caption.fin - 0.05);
    if corte <= caption.inicio || corte >= caption.fin {
        return Tarea::Ninguna;
    }
    // Las dos ediciones (recortar y crear la segunda) son un solo paso.
    state.editor.registrar_historial();
    state
        .editor
        .editar_tiempos(&id, caption.inicio, corte, state.duration);
    let segunda = rod_core::Caption {
        id: id_nuevo(),
        inicio: corte,
        fin: caption.fin,
        texto: caption.texto.clone(),
        hablante_id: caption.hablante_id.clone(),
    };
    state.editor.agregar(segunda);
    refrescar_preview(state);
    Tarea::Ninguna
}

/// Alt+←/→: ir al diálogo anterior/siguiente conservando el modo: si la
/// selección era suave (la del playhead) sigue suave —el playhead entra en
/// el diálogo y el autoselector lo elige— y si era manual sigue manual, con
/// el playhead al inicio exacto. Sin el seek, el autoselector revertía el
/// salto en el siguiente frame cuando la selección era suave.
fn ciclar_caption(state: &mut EditorApp, paso: i32) -> Tarea {
    let captions = &state.editor.proyecto().captions;
    if captions.is_empty() {
        return Tarea::Ninguna;
    }
    let manual_previo = state.texto.manual;
    // En suave la base es el ancla del salto anterior, no la selección que el
    // autoselector haya puesto en el solape (el primero que contiene el
    // playhead): si no, cada Alt+→ vuelve al mismo par de diálogos.
    let actual = if manual_previo {
        EstadoTexto::objetivo(state).or_else(|| state.editor.seleccion.first().cloned())
    } else {
        state
            .texto
            .salto
            .clone()
            .filter(|id| captions.iter().any(|caption| &caption.id == id))
            .or_else(|| EstadoTexto::objetivo(state))
            .or_else(|| state.editor.seleccion.first().cloned())
    }
    .and_then(|id| captions.iter().position(|caption| caption.id == id));
    let indice = match actual {
        // Sin envolver: en el último diálogo, Alt+→ se queda en el último.
        Some(actual) => {
            (actual as isize + paso as isize).clamp(0, captions.len() as isize - 1) as usize
        }
        None => {
            if paso < 0 {
                captions
                    .iter()
                    .rposition(|caption| caption.inicio < state.position)
                    .unwrap_or(0)
            } else {
                captions
                    .iter()
                    .position(|caption| caption.fin > state.position)
                    .unwrap_or(captions.len() - 1)
            }
        }
    };
    let (id, inicio, fin) = {
        let caption = &captions[indice];
        (caption.id.clone(), caption.inicio, caption.fin)
    };
    state.texto.salto = if manual_previo {
        None
    } else {
        Some(id.clone())
    };
    state.editor.seleccionar_uno(&id);
    // Sin fijar `texto.objetivo` a mano: si quedara igual al nuevo objetivo,
    // la sincronización de la barra saldría temprano y el campo seguiría
    // mostrando el borrador del diálogo anterior.
    state.texto.manual = manual_previo;
    sincronizar_borrador(state);
    let destino = if manual_previo {
        inicio
    } else {
        // Suave: un cuadro dentro del diálogo. En el inicio exacto, si el
        // anterior termina ahí mismo, el autoselector elegiría el anterior.
        let cuadro = 1.0 / state.fps.max(1.0);
        inicio + ((fin - inicio) / 2.0).min(cuadro).max(0.0)
    };
    buscar(state, destino);
    Tarea::Ninguna
}

fn ciclar_simultaneo(state: &mut EditorApp, paso: i32) -> Tarea {
    // Misma lógica que las flechas dentro del campo: en suave deja ancla para
    // que el autoselector no revierta lo ciclado; en duro cambia la selección.
    if estado_bajo_playhead(state).is_empty() {
        return ciclar_caption(state, paso);
    }
    ciclar_bajo_playhead(state, paso);
    Tarea::Ninguna
}

fn copiar(state: &mut EditorApp) -> Tarea {
    // Todas las líneas seleccionadas (en duro puede ser más de una), en el
    // orden del timeline y como SRT: `pegar` es el mismo camino para lo
    // copiado aquí que para un SRT pegado de fuera.
    let mut captions: Vec<&rod_core::Caption> = state
        .editor
        .proyecto()
        .captions
        .iter()
        .filter(|caption| state.editor.seleccion.contains(&caption.id))
        .collect();
    captions.sort_by(|left, right| left.inicio.total_cmp(&right.inicio));
    if captions.is_empty() {
        return Tarea::Ninguna;
    }
    state.portapapeles = captions
        .iter()
        .enumerate()
        .map(|(indice, caption)| {
            format!(
                "{}\n{} --> {}\n{}\n",
                indice + 1,
                rod_core::format_srt_timestamp(caption.inicio),
                rod_core::format_srt_timestamp(caption.fin),
                caption.texto
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    Tarea::Ninguna
}

/// Reordena los captions por inicio, con el mismo criterio que
/// `EstadoEditor::ordenar` (privado). Para los bucles que insertan o mueven
/// varios de golpe: cada llamada a `agregar`/`editar_tiempos` reordena la
/// lista entera y aquí basta con una al final.
fn ordenar_captions(state: &mut EditorApp) {
    state
        .editor
        .proyecto_mut()
        .captions
        .sort_by(|left, right| left.inicio.total_cmp(&right.inicio));
}

fn pegar(state: &mut EditorApp) -> Tarea {
    if state.portapapeles.trim().is_empty() {
        return Tarea::Ninguna;
    }
    // Insertar fragmentos, nunca reconstruir el editor: `EstadoEditor::nuevo`
    // reinicia el historial y `limpio`, y un Ctrl+V con el portapapeles vacío
    // borraría el proyecto sin posibilidad de deshacer.
    let Ok(documento) = crate::project_io::cargar(&state.portapapeles, &state.video_path) else {
        return Tarea::Ninguna;
    };
    let captions = documento.proyecto.captions;
    if captions.is_empty() {
        return Tarea::Ninguna;
    }
    // La copia arranca en el playhead conservando duraciones y el desfase
    // entre líneas (como pegar en la timeline de Premiere).
    let inicio_min = captions
        .iter()
        .map(|caption| caption.inicio)
        .fold(f64::INFINITY, f64::min);
    let delta = state.position - inicio_min;
    state.editor.registrar_historial();
    let mut ids = Vec::with_capacity(captions.len());
    for mut caption in captions {
        // Ids nuevos: el parse los genera por índice y chocarían con los que
        // ya viven en el proyecto.
        caption.id = id_nuevo();
        caption.inicio = (caption.inicio + delta).max(0.0);
        caption.fin = (caption.fin + delta).max(caption.inicio + rod_core::DURACION_MINIMA);
        ids.push(caption.id.clone());
        // Inserción directa y una sola ordenación al final: `agregar`
        // reordena toda la lista por cada línea pegada.
        state.editor.proyecto_mut().captions.push(caption);
    }
    ordenar_captions(state);
    // La copia queda seleccionada para moverla o editarla enseguida; es una
    // acción explícita del usuario, así que se fija como selección dura.
    state.editor.reemplazar_seleccion(ids);
    state.texto.manual = true;
    sincronizar_borrador(state);
    refrescar_preview(state);
    Tarea::Ninguna
}

fn cargar_subtitulos(_state: &mut EditorApp, ass: bool) -> Tarea {
    if ass {
        Tarea::CargarAss
    } else {
        Tarea::CargarSrt
    }
}

fn aplicar_subtitulos_cargados(state: &mut EditorApp, ruta: Option<PathBuf>) -> Tarea {
    let Some(ruta) = ruta else {
        return Tarea::Ninguna;
    };
    let Ok(texto) = std::fs::read_to_string(&ruta) else {
        state.mensaje = Some(txt(state).msg_subtitulos_ilegible.to_owned());
        return Tarea::Ninguna;
    };
    let documento = match crate::project_io::cargar(&texto, &state.video_path) {
        Ok(documento) => documento,
        Err(error) => {
            state.mensaje = Some(txt(state).plantilla(
                txt(state).msg_subtitulos_error,
                &[("error", error.to_string())],
            ));
            return Tarea::Ninguna;
        }
    };
    let captions = documento.proyecto.captions.len();
    if captions == 0 {
        state.mensaje = Some(txt(state).msg_archivo_vacio.to_owned());
        return Tarea::Ninguna;
    }
    // El import de `.ass` crea un preset con el `Style Default` del archivo:
    // la vía para traer estilos de un `.ass` de Premiere sin tipearlos
    // (oráculo `handleCargarAss`). El nombre es el del archivo, sin extensión.
    let nombre_preset = nombre_desde_ruta(&ruta);
    let preset = (documento.formato == FormatoSubtitulo::Ass).then(|| nombre_preset.clone());
    let textos = txt(state);
    let resumen = match documento.formato {
        FormatoSubtitulo::Ass => textos.plantilla(
            textos.msg_importado_ass,
            &[
                ("n", captions.to_string()),
                ("h", documento.proyecto.hablantes.len().to_string()),
                ("nombre", nombre_preset.clone()),
            ],
        ),
        FormatoSubtitulo::Srt => {
            textos.plantilla(textos.msg_importado_srt, &[("n", captions.to_string())])
        }
    };
    solicitar_importacion(state, documento, preset, resumen);
    Tarea::Ninguna
}

/// Nombre del estilo importado: el del archivo sin la extensión.
fn nombre_desde_ruta(ruta: &Path) -> String {
    ruta.file_stem()
        .and_then(|nombre| nombre.to_str())
        .unwrap_or("Importado")
        .to_string()
}

/// Aplica el import sin preguntar cuando el proyecto no tiene subtítulos; si
/// ya los tiene, lo deja pendiente y la UI muestra la confirmación. No devuelve
/// `Tarea`: el modal se pinta desde el estado, no pide otro diálogo nativo.
fn solicitar_importacion(
    state: &mut EditorApp,
    documento: Documento,
    preset_desde_archivo: Option<String>,
    resumen: String,
) {
    if state.editor.proyecto().captions.is_empty() {
        aplicar_importacion(state, documento, preset_desde_archivo, resumen);
    } else {
        state.importacion_pendiente = Some(ImportacionPendiente {
            documento,
            preset_desde_archivo,
            resumen,
        });
    }
}

fn aplicar_importacion(
    state: &mut EditorApp,
    documento: Documento,
    preset_desde_archivo: Option<String>,
    resumen: String,
) {
    let preset_importado = preset_desde_archivo
        .as_deref()
        .map(|nombre| crear_preset_importado(nombre, &documento.estilos_ass));
    // Un solo paso de historial: Ctrl+Z devuelve lo que había antes.
    state.editor.reemplazar(documento);
    // El preset creado desde el archivo entra en el proyecto ya reemplazado:
    // antes de `reemplazar` quedaría en el documento saliente y se perdería.
    if let Some(preset) = preset_importado {
        state.editor.proyecto_mut().presets.push(preset);
    }
    if state.editor.proyecto().presets.is_empty() {
        state
            .editor
            .proyecto_mut()
            .presets
            .push(preset_por_defecto());
    }
    aplicar_vista_del_proyecto(state);
    // Recién importado: si hay líneas sin asignar, la lista abre filtrada por
    // ellas para asignarlas en cadena con las teclas.
    state.filtro_sin_asignar = state
        .editor
        .proyecto()
        .captions
        .iter()
        .any(|caption| caption.hablante_id.is_none());
    // Misma semántica que `limpiarBanderasTrasCarga` del oráculo: con un
    // `.cdp` guardado el import deja cambios sin guardar; sin ruta, el
    // proyecto arranca limpio.
    if state.ruta_proyecto.is_none() {
        state.limpio = state.editor.proyecto().clone();
    }
    refrescar_preview(state);
    state.mensaje = Some(resumen);
}

/// Crea un preset con los valores del `Style Default` del `.ass`; si el
/// archivo no trae `Default` se usa el preset de fábrica con el nombre del
/// archivo. Lo inserta el llamante en el proyecto ya reemplazado.
fn crear_preset_importado(nombre: &str, estilos: &[rod_core::EstiloAss]) -> PresetAss {
    let id = rod_core::nuevo_preset().id;
    rod_core::preset_desde_estilos(estilos, nombre, &id).unwrap_or_else(|| rod_core::PresetAss {
        id: id.clone(),
        nombre: nombre.to_string(),
        ..rod_core::preset_por_defecto()
    })
}

/// Registra el guardado en recientes (índice + miniatura PNG) en un hilo
/// aparte y devuelve el receptor del resultado. El `.cdp` ya está escrito
/// cuando esto corre: codificar el PNG en el hilo de la UI era el lagazo.
fn lanzar_registro(
    ruta: PathBuf,
    indice: PathBuf,
    thumbs: PathBuf,
    pixels: Vec<u8>,
) -> std::sync::mpsc::Receiver<Result<(), String>> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let resultado = recientes::registrar_guardado(
            &ruta,
            &indice,
            &thumbs,
            &pixels,
            WIDTH as u32,
            HEIGHT as u32,
        )
        .map_err(|error| error.to_string());
        let _ = tx.send(resultado);
    });
    rx
}

/// Guarda el proyecto en `ruta`. `Err` si no se pudo escribir (el mensaje ya
/// quedó en la barra de estado): quien fuera a descartar cambios después
/// (cerrar la app, abrir otro proyecto) debe abortar en vez de seguir.
fn guardar_en(state: &mut EditorApp, ruta: PathBuf) -> Result<(), ()> {
    // El playhead no es parte de la edición (vive fuera del editor y del
    // historial), pero sí del proyecto: se escribe al guardar y se restaura al
    // abrir. Con el zoom y la ubicación del timeline, igual.
    sincronizar_vista_en_proyecto(state);
    let mut proyecto = state.editor.proyecto().clone();
    proyecto.playhead = state.position;
    match guardar_proyecto(&ruta, &proyecto) {
        Ok(()) => {
            state.rx_registro = Some(lanzar_registro(
                ruta.clone(),
                recientes::ruta_indice(),
                thumbnail::carpeta_cache(),
                state.pixels.clone(),
            ));
            state.miniatura_pendiente = false;
            state.ruta_proyecto = Some(ruta);
            state.limpio = proyecto;
            state.recovery = None;
            borrar_recovery(state);
            Ok(())
        }
        Err(error) => {
            state.mensaje = Some(txt(state).plantilla(
                txt(state).msg_guardar_proyecto_error,
                &[("error", error.to_string())],
            ));
            Err(())
        }
    }
}

fn exportar_srt_en(state: &mut EditorApp, carpeta: PathBuf) {
    let exportacion = exportar_srt_por_hablante(state.editor.proyecto());
    let mut escritos = 0;
    for (nombre, contenido) in &exportacion.archivos {
        let ruta = carpeta.join(nombre);
        match std::fs::write(&ruta, contenido) {
            Ok(()) => escritos += 1,
            Err(error) => eprintln!("no se pudo escribir '{}': {error}", ruta.display()),
        }
    }
    if let Some(reporte) = &exportacion.reporte_solapes {
        let ruta = carpeta.join("solapes.txt");
        if let Err(error) = std::fs::write(&ruta, reporte) {
            eprintln!("no se pudo escribir '{}': {error}", ruta.display());
        }
    }
    state.mensaje = Some(resumen_srt(&exportacion, escritos, txt(state)));
}

fn exportar_json_en(state: &mut EditorApp, ruta: PathBuf) {
    let texto = exportar_json_combinado(state.editor.proyecto());
    state.mensaje = Some(match std::fs::write(&ruta, texto) {
        Ok(()) => txt(state).plantilla(
            txt(state).msg_exportar_json_ok,
            &[("ruta", ruta.display().to_string())],
        ),
        Err(error) => {
            eprintln!("no se pudo escribir el JSON: {error}");
            txt(state).plantilla(
                txt(state).msg_exportar_json_error,
                &[("error", error.to_string())],
            )
        }
    });
}

/// Conteos para el resumen previo a exportar: (sin hablante, vacías, solapes
/// entre líneas, con CPS alto). Los solapes salen del reporte del núcleo y el
/// umbral de CPS es el de la preferencia (`None` = avisos de CPS apagados).
fn contar_avisos(proyecto: &Proyecto, cps: Option<f32>) -> (usize, usize, usize, usize) {
    let sin_hablante = proyecto
        .captions
        .iter()
        .filter(|caption| caption.hablante_id.is_none())
        .count();
    let vacias = proyecto
        .captions
        .iter()
        .filter(|caption| caption.texto.trim().is_empty())
        .count();
    let solapes = rod_core::build_overlap_report(&proyecto.captions, &proyecto.hablantes).len();
    let cps_alto = cps.map_or(0, |limite| {
        proyecto
            .captions
            .iter()
            .filter(|caption| {
                !caption.texto.trim().is_empty() && crate::ui::texto::cps_de(caption) > limite
            })
            .count()
    });
    (sin_hablante, vacias, solapes, cps_alto)
}

/// Si hay avisos, deja la confirmación lista y devuelve `true` para que el
/// handler no abra el diálogo de exportación todavía.
fn avisos_exportacion(state: &mut EditorApp, kind: &str) -> bool {
    let cps = state.cps_avisos.then_some(state.cps_limite);
    let (sin_hablante, vacias, solapes, cps_alto) = contar_avisos(state.editor.proyecto(), cps);
    if sin_hablante + vacias + solapes + cps_alto == 0 {
        return false;
    }
    let textos = txt(state);
    state.confirmacion_pendiente = Some(ConfirmacionPendiente {
        titulo: textos.confirmar_exportar_titulo.to_owned(),
        cuerpo: textos.plantilla(
            textos.confirmar_exportar_cuerpo,
            &[
                ("sin", sin_hablante.to_string()),
                ("vacias", vacias.to_string()),
                ("solapes", solapes.to_string()),
                ("cps", cps_alto.to_string()),
                ("limite", state.cps_limite.to_string()),
            ],
        ),
        confirmar: textos.confirmar_exportar.to_owned(),
        accion: AccionConfirmable::ExportarConAvisos(kind.to_owned()),
    });
    true
}

fn exportar_ass_en(state: &mut EditorApp, ruta: PathBuf) {
    // La misma cadena que rasteriza el preview: si el archivo y la imagen
    // divergieran, sería un bug (invariante del proyecto).
    let texto = ass_del_proyecto(&state.editor, &state.editor.proyecto().presets);
    state.mensaje = Some(match std::fs::write(&ruta, texto) {
        Ok(()) => txt(state).plantilla(
            txt(state).msg_exportar_ass_ok,
            &[("ruta", ruta.display().to_string())],
        ),
        Err(error) => {
            eprintln!("no se pudo escribir el .ass: {error}");
            txt(state).plantilla(
                txt(state).msg_exportar_ass_error,
                &[("error", error.to_string())],
            )
        }
    });
}

/// Publica lo que el hilo de la waveform tenga listo: cada instantánea
/// parcial reemplaza los picos (la onda crece de izquierda a derecha) y la
/// completa cierra el análisis. En error se conserva la última parcial.
fn procesar_picos(state: &mut EditorApp) {
    use rod_player::waveform::ProgresoWaveform;
    let Some(receptor) = state.rx_picos.take() else {
        return;
    };
    match receptor.try_recv() {
        Ok(Ok(ProgresoWaveform::Parcial(picos))) => {
            state.picos = Some(picos);
            state.rx_picos = Some(receptor);
        }
        Ok(Ok(ProgresoWaveform::Completa(picos))) => {
            state.picos = Some(picos);
        }
        Ok(Err(error)) => {
            // La última parcial se conserva, pero el fallo no se traga: sin
            // onda el usuario no tiene por qué adivinar por qué.
            eprintln!("no se pudo analizar la onda de audio: {error}");
            let aviso = txt(state).msg_waveform_error.to_owned();
            state.mensaje = Some(aviso);
        }
        Err(std::sync::mpsc::TryRecvError::Empty) => {
            state.rx_picos = Some(receptor);
        }
        Err(std::sync::mpsc::TryRecvError::Disconnected) => {
            eprintln!("el análisis de la onda terminó sin mensaje final");
            let aviso = txt(state).msg_waveform_error.to_owned();
            state.mensaje = Some(aviso);
        }
    }
}

/// Borra la caché de la onda del video actual y la reanaliza desde cero
/// (menú Archivo): la red de seguridad si la entrada corrupta deja una onda
/// que no cuadra con el audio.
fn regenerar_waveform(state: &mut EditorApp) {
    let ruta = std::path::PathBuf::from(&state.video_path);
    let dir_cache = state.cache_waveform.then(thumbnail::carpeta_cache);
    if let Some(dir) = &dir_cache {
        rod_player::waveform::invalidar_cache(dir, &ruta);
    }
    state.picos = None;
    state.rx_picos = Some(rod_player::waveform::analizar_en_hilo(ruta, dir_cache));
}

pub fn update(state: &mut EditorApp, message: MensajeEditor) -> Tarea {
    match message {
        MensajeEditor::Comando(comando) => return ejecutar_comando(state, comando),
        MensajeEditor::Tick => {
            procesar_picos(state);
            if let Some(receptor) = state.rx_registro.take() {
                match receptor.try_recv() {
                    Ok(Ok(())) => {}
                    Ok(Err(error)) => {
                        state.mensaje = Some(
                            txt(state)
                                .plantilla(txt(state).msg_recientes_error, &[("error", error)]),
                        );
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => {
                        state.rx_registro = Some(receptor);
                    }
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {}
                }
            }
            let frame_changed = state.player.update() & 1 != 0;

            // `time-pos` sigue en el instante viejo uno o dos frames después de
            // pedir un seek, y no se mueve mientras el usuario arrastra. Si se
            // adopta igual, el thumb salta hacia atrás y pelea con el dedo.
            // Mientras se arrastra, el reloj del decoder NO sobreescribe el
            // tiempo que ve el usuario (llega con retraso tras el seek).
            if state.scrub_ui_time.is_none() && !state.arrastrando && !state.player.seeking() {
                state.position = state.player.position();
            }
            state.paused = state.player.paused();
            autoseleccionar_bajo_playhead(state);
            seguir_playhead(state);
            autosave(state);
            if frame_changed
                && state
                    .player
                    .render(&mut state.pixels, WIDTH, HEIGHT)
                    .is_ok()
            {
                state.frame_pendiente = false;
                let position = state.position;
                state.layers = Arc::new(
                    state
                        .subtitles
                        .render((position * 1000.0) as i64)
                        .iter()
                        .map(Capa::desde)
                        .collect(),
                );
                state.regenerar_miniatura_en(&thumbnail::carpeta_cache());
            }
        }
        MensajeEditor::AbrirVideo => return Tarea::AbrirVideoEditor,
        MensajeEditor::DialogoVideoEditor(path) => {
            let Some(path) = path else {
                return Tarea::Ninguna;
            };

            let Some(path_text) = path.to_str() else {
                eprintln!("la ruta seleccionada no es UTF-8");
                let aviso = txt(state).msg_abrir_video_error.to_owned();
                state.mensaje = Some(aviso);
                return Tarea::Ninguna;
            };

            match rod_player::Player::open(path_text) {
                Ok(player) => reemplazar_player(state, path_text, player, 0.0),
                Err(error) => {
                    eprintln!("no se pudo abrir el video seleccionado: {error}");
                    let aviso = txt(state).msg_abrir_video_error.to_owned();
                    state.mensaje = Some(aviso);
                }
            }
        }
        MensajeEditor::AbrirProyecto => return Tarea::DialogoProyecto,
        MensajeEditor::DialogoProyecto(ruta) => {
            let Some(ruta) = ruta else {
                return Tarea::Ninguna;
            };
            match abrir_proyecto(&ruta) {
                // Con cambios sin guardar no se reemplaza en silencio: se
                // confirma (y al confirmar se deja copia de recuperación).
                Ok(proyecto) if sucio(state) => {
                    let textos = txt(state);
                    pedir_confirmacion_cambios(
                        state,
                        textos.cambios_cuerpo_abrir,
                        textos.descartar_y_abrir,
                        AccionConfirmable::CargarProyectoDescartando(Box::new(proyecto), ruta),
                    );
                }
                Ok(proyecto) => match cargar_proyecto(state, proyecto, Some(ruta)) {
                    Ok(()) => {
                        // Abrir es empezar de cero con un archivo que ya está
                        // en disco: no hay cambios sin guardar.
                        state.limpio = state.editor.proyecto().clone();
                    }
                    Err(error) => {
                        state.mensaje = Some(txt(state).plantilla(
                            txt(state).msg_abrir_proyecto_error,
                            &[("error", error.to_string())],
                        ));
                    }
                },
                Err(error) => {
                    state.mensaje = Some(txt(state).plantilla(
                        txt(state).msg_abrir_proyecto_ilegible,
                        &[("error", error.to_string())],
                    ));
                }
            }
        }
        MensajeEditor::GuardarProyecto | MensajeEditor::GuardarProyectoComo => {
            let pedir_ruta = matches!(message, MensajeEditor::GuardarProyectoComo)
                || state.ruta_proyecto.is_none();
            match state.ruta_proyecto.clone() {
                Some(ruta) if !pedir_ruta => {
                    let _ = guardar_en(state, ruta);
                }
                _ => return Tarea::DialogoGuardar,
            }
        }
        MensajeEditor::DialogoGuardarProyecto(ruta) => {
            if let Some(ruta) = ruta {
                let guardado = guardar_en(state, ruta).is_ok();
                if state.confirmar_tras_guardar {
                    state.confirmar_tras_guardar = false;
                    // Solo se descarta si el guardado salió bien: con el
                    // disco fallando, seguir perdería los cambios.
                    if guardado {
                        return update(state, MensajeEditor::ConfirmarAccion);
                    }
                }
            } else if state.confirmar_tras_guardar {
                // Sin guardar no hay cierre: se aborta la acción pendiente.
                state.confirmar_tras_guardar = false;
                state.confirmacion_pendiente = None;
            }
        }
        MensajeEditor::Recuperar => recuperar(state),
        MensajeEditor::DescartarRecovery => descartar_recovery(state),
        MensajeEditor::ExportarSrtHablantes => {
            if state.editor.proyecto().captions.is_empty() {
                state.mensaje = Some(txt(state).msg_sin_subtitulos_exportar.to_owned());
                return Tarea::Ninguna;
            }
            if avisos_exportacion(state, "SRT") {
                return Tarea::Ninguna;
            }
            return Tarea::DialogoCarpeta;
        }
        MensajeEditor::DialogoCarpetaExportar(carpeta) => {
            if let Some(carpeta) = carpeta {
                exportar_srt_en(state, carpeta);
            }
        }
        MensajeEditor::ExportarJson => {
            if state.editor.proyecto().captions.is_empty() {
                state.mensaje = Some(txt(state).msg_sin_subtitulos_exportar.to_owned());
                return Tarea::Ninguna;
            }
            if avisos_exportacion(state, "JSON") {
                return Tarea::Ninguna;
            }
            return Tarea::GuardarJson;
        }
        MensajeEditor::DialogoJson(ruta) => {
            if let Some(ruta) = ruta {
                exportar_json_en(state, ruta);
            }
        }
        MensajeEditor::ExportarAss => {
            if state.editor.proyecto().captions.is_empty() {
                state.mensaje = Some(txt(state).msg_sin_subtitulos_exportar.to_owned());
                return Tarea::Ninguna;
            }
            if avisos_exportacion(state, "ASS") {
                return Tarea::Ninguna;
            }
            return Tarea::GuardarAss;
        }
        MensajeEditor::DialogoAssExportar(ruta) => {
            if let Some(ruta) = ruta {
                exportar_ass_en(state, ruta);
            }
        }
        MensajeEditor::DialogoSubtitulos(ruta, _ass) => {
            aplicar_subtitulos_cargados(state, ruta);
        }
        MensajeEditor::ConfirmarImportacion => {
            if let Some(pendiente) = state.importacion_pendiente.take() {
                aplicar_importacion(
                    state,
                    pendiente.documento,
                    pendiente.preset_desde_archivo,
                    pendiente.resumen,
                );
            }
        }
        MensajeEditor::CancelarImportacion => {
            state.importacion_pendiente = None;
        }
        MensajeEditor::DialogoAutosubsSrt(ruta) => {
            return importar_autosubs_srt(state, ruta);
        }
        MensajeEditor::DialogoAutosubsTxt(ruta) => {
            importar_autosubs_txt(state, ruta);
        }
        MensajeEditor::DialogoDiarizado(ruta) => {
            importar_diarizado_srt(state, ruta);
        }
        MensajeEditor::PlayPause => {
            // El usuario tomó el control de la reproducción: no se le pisa al
            // cerrar la edición de texto.
            state.reanudar_al_terminar_edicion = false;
            let destino = !state.player.paused();
            if destino && state.player.position() >= state.duration - 0.05 {
                if let Err(error) = state.player.seek(0.0) {
                    eprintln!("no se pudo reiniciar el video: {error}");
                    return Tarea::Ninguna;
                }
                state.position = 0.0;
            }
            match state.player.set_paused(destino) {
                // Se relee en vez de confiar en el espejo: mpv es la fuente.
                Ok(()) => state.paused = state.player.paused(),
                Err(error) => eprintln!("no se pudo cambiar pausa: {error}"),
            }
        }
        MensajeEditor::AudioTrack(track) => match state.player.set_audio_track(track.id) {
            Ok(()) => {
                let activa = state.player.audio_track();
                state.selected_audio = state
                    .audio_tracks
                    .iter()
                    .find(|pista| Some(pista.id) == activa)
                    .cloned();
            }
            Err(error) => eprintln!("no se pudo cambiar la pista de audio: {error}"),
        },
        MensajeEditor::Volumen(volumen) => {
            let destino = volumen.clamp(0.0, 100.0);
            state.volumen = destino;
            if let Err(error) = state.player.set_volume(destino) {
                eprintln!("no se pudo cambiar el volumen: {error}");
            }
        }
        MensajeEditor::Silenciar => {
            let destino = !state.silenciado;
            state.silenciado = destino;
            if let Err(error) = state.player.set_muted(destino) {
                eprintln!("no se pudo cambiar el silencio: {error}");
            }
        }
        MensajeEditor::Velocidad(velocidad) => match state.player.set_speed(velocidad.0 as f64) {
            // Se relee de mpv, que acota la velocidad a su rango.
            Ok(()) => state.velocidad = Velocidad(state.player.speed() as f32),
            Err(error) => eprintln!("no se pudo cambiar la velocidad: {error}"),
        },
        MensajeEditor::Arrastrar(position) => {
            state.arrastrando = true;
            state.position = position as f64;
        }
        MensajeEditor::Soltar => {
            state.arrastrando = false;
            if let Err(error) = state.player.seek(state.position) {
                eprintln!("no se pudo hacer seek: {error}");
            }
            state.frame_pendiente = true;
        }
        MensajeEditor::Step(delta) => {
            state.texto.manual = false;
            state.texto.salto = None;
            state.position = (state.position + delta).clamp(0.0, state.duration);
            autoseleccionar_bajo_playhead(state);
            if let Err(error) = state.player.seek(state.position) {
                eprintln!("no se pudo hacer seek: {error}");
            }
            state.frame_pendiente = true;
        }
        MensajeEditor::SeleccionarConModificador { id, ctrl, shift } => {
            state.texto.manual = true;
            if ctrl {
                state.editor.alternar_seleccion(&id);
            } else if shift {
                let captions = &state.editor.proyecto().captions;
                let destino = captions
                    .iter()
                    .position(|caption| caption.id == id)
                    .unwrap_or(0);
                let origen = state
                    .editor
                    .seleccion
                    .last()
                    .and_then(|last| captions.iter().position(|caption| &caption.id == last))
                    .unwrap_or(destino);
                let (a, b) = (origen.min(destino), origen.max(destino));
                state.editor.reemplazar_seleccion(
                    captions[a..=b]
                        .iter()
                        .map(|caption| caption.id.clone())
                        .collect(),
                );
            }
            sincronizar_borrador(state);
        }
        MensajeEditor::Seleccionar(id) => {
            state.texto.manual = true;
            state.editor.seleccionar_uno(&id);
            sincronizar_borrador(state);
            // Un clic en la lista lleva el preview al inicio del caption.
            if let Some(inicio) = state
                .editor
                .proyecto()
                .captions
                .iter()
                .find(|caption| caption.id == id)
                .map(|caption| caption.inicio)
            {
                match state.player.seek(inicio) {
                    Ok(()) => {
                        // En pausa el frame del seek llega después: sin esto la
                        // imagen se queda en el instante anterior hasta la
                        // próxima entrada. Solo si el seek arrancó: pendiente
                        // para siempre repintaría a 10 Hz sin frame que llegue.
                        state.frame_pendiente = true;
                    }
                    Err(error) => eprintln!("no se pudo buscar el inicio del caption: {error}"),
                }
            }
        }
        MensajeEditor::Borrador(texto) => state.borrador = texto,
        MensajeEditor::BorradorInicio(texto) => state.borrador_inicio = texto,
        MensajeEditor::BorradorFin(texto) => state.borrador_fin = texto,
        MensajeEditor::AplicarTexto => {
            // El botón está apagado sin selección, pero Enter en el `text_input`
            // puede llegar igual: aquí se vuelve a comprobar. Con varios
            // seleccionados, el texto va a todos en un solo paso de historial.
            if state.editor.seleccion.is_empty() {
                return Tarea::Ninguna;
            }
            let texto = state.borrador.clone();
            if state.editor.seleccion.len() > 1 {
                if state.editor.aplicar_texto_a_seleccion(texto) > 0 {
                    refrescar_preview(state);
                }
            } else {
                let id = state.editor.seleccion.first().expect("no vacía").clone();
                if state.editor.aplicar_texto(&id, texto) {
                    refrescar_preview(state);
                }
            }
        }
        MensajeEditor::UnirConSiguiente(id) => {
            // Sin siguiente no hay nada que unir ni paso que registrar: un
            // Ctrl+Z vacío después de M en la última línea es un bug.
            let posicion = state
                .editor
                .proyecto()
                .captions
                .iter()
                .position(|caption| caption.id == id);
            let Some(posicion) = posicion else {
                return Tarea::Ninguna;
            };
            if posicion + 1 >= state.editor.proyecto().captions.len() {
                return Tarea::Ninguna;
            }
            state.editor.registrar_historial();
            let proyecto = state.editor.proyecto_mut();
            let fin = proyecto.captions[posicion + 1].fin;
            let texto_siguiente = proyecto.captions[posicion + 1].texto.clone();
            proyecto.captions[posicion].fin = fin;
            proyecto.captions[posicion].texto =
                format!("{} {}", proyecto.captions[posicion].texto, texto_siguiente);
            proyecto.captions.remove(posicion + 1);
            refrescar_preview(state);
        }
        MensajeEditor::MarcarEntrada => marcar_tiempo(state, true),
        MensajeEditor::MarcarSalida => marcar_tiempo(state, false),
        MensajeEditor::AlternarSnap => state.snap = !state.snap,
        MensajeEditor::SeleccionarTodosHablante(hablante) => {
            let ids: Vec<_> = state
                .editor
                .proyecto()
                .captions
                .iter()
                .filter(|caption| caption.hablante_id.as_deref() == Some(&hablante))
                .map(|caption| caption.id.clone())
                .collect();
            state.editor.seleccion = ids.into_iter().collect();
        }
        MensajeEditor::EditarEnVivo(id, texto) => {
            if state.editando_texto.as_deref() != Some(&id) {
                state.editor.registrar_historial();
                state.editando_texto = Some(id.clone());
                // Qué líneas toca esta sesión y con qué texto arrancaron:
                // Esc revierte cada una a lo suyo, no todas al del objetivo.
                let objetivos: Vec<String> =
                    if state.editor.seleccion.len() > 1 && state.editor.seleccion.contains(&id) {
                        state.editor.seleccion.clone()
                    } else {
                        vec![id.clone()]
                    };
                state.originales_texto = objetivos
                    .iter()
                    .filter_map(|objetivo| {
                        state
                            .editor
                            .texto_de(objetivo)
                            .map(|texto| (objetivo.clone(), texto.to_owned()))
                    })
                    .collect();
            }
            if state.editor.seleccion.len() > 1 && state.editor.seleccion.contains(&id) {
                // Edición en vivo sobre una multiselección: todas reciben el
                // mismo texto (el paso de historial ya se registró una vez).
                for seleccion_id in state.editor.seleccion.clone() {
                    state.editor.editar_texto(&seleccion_id, texto.clone());
                }
            } else {
                state.editor.editar_texto(&id, texto);
            }
            refrescar_preview(state);
        }
        MensajeEditor::RevertirTexto(id, texto) => {
            state.editando_texto = None;
            let originales = std::mem::take(&mut state.originales_texto);
            if originales.is_empty() {
                state.editor.editar_texto(&id, texto);
            } else {
                for (id, original) in originales {
                    state.editor.editar_texto(&id, original);
                }
            }
            refrescar_preview(state);
        }
        MensajeEditor::TerminarEdicionTexto => {
            state.editando_texto = None;
            state.originales_texto.clear();
        }
        MensajeEditor::EditarInline(id, texto) => {
            state.inline = None;
            if state.editor.aplicar_texto(&id, texto) {
                refrescar_preview(state);
            }
        }
        MensajeEditor::CancelarInline => {
            state.inline = None;
        }
        MensajeEditor::EditarTiempo(id, campo, valor) => {
            let tiempo = rod_core::parse_time_input(&valor);
            let actuales = state
                .editor
                .proyecto()
                .captions
                .iter()
                .find(|caption| caption.id == id)
                .map(|caption| (caption.inicio, caption.fin));
            if let (Some(nuevo), Some((inicio, fin))) = (tiempo, actuales) {
                let (inicio, fin) = match campo {
                    CampoTiempo::Entrada if nuevo >= 0.0 && nuevo < fin => (nuevo, fin),
                    CampoTiempo::Salida if nuevo > inicio => (inicio, nuevo),
                    _ => (inicio, fin),
                };
                if (inicio, fin) != actuales.unwrap() {
                    state.editor.registrar_historial();
                    state
                        .editor
                        .editar_tiempos(&id, inicio, fin, state.duration);
                    refrescar_preview(state);
                }
            }
            // Válido o no, el campo vuelve a mostrar el valor del proyecto.
            sincronizar_borrador(state);
        }
        MensajeEditor::BorrarCaption(id) => {
            if state
                .editor
                .proyecto()
                .captions
                .iter()
                .any(|caption| caption.id == id)
            {
                state.editor.registrar_historial();
                state.editor.borrar_caption(&id);
                sincronizar_borrador(state);
                refrescar_preview(state);
            }
        }
        MensajeEditor::BorrarSeleccion => {
            // Sin selección no hay paso de historial: un Ctrl+Z vacío es peor
            // que un botón apagado.
            if !state.editor.seleccion.is_empty() {
                state.editor.registrar_historial();
                state.editor.borrar_seleccion();
                sincronizar_borrador(state);
                refrescar_preview(state);
            }
        }
        MensajeEditor::Deshacer => {
            state.editando_hablante = None;
            if state.editor.deshacer() {
                sincronizar_borrador(state);
                refrescar_preview(state);
            }
        }
        MensajeEditor::Rehacer => {
            state.editando_hablante = None;
            if state.editor.rehacer() {
                sincronizar_borrador(state);
                refrescar_preview(state);
            }
        }
        MensajeEditor::AgregarHablante => {
            state.editando_hablante = None;
            state.editor.agregar_hablante();
        }
        MensajeEditor::DuplicarHablante(id) => {
            let fuente = state.editor.hablante(&id).cloned();
            if let Some(fuente) = fuente {
                // La vía normal de alta: id y tecla libres y un paso de
                // historial. Copiar el id por longitud o la tecla dejaba
                // hablantes que colisionaban y dos atajos iguales.
                if let Some(nuevo_id) = state.editor.agregar_hablante()
                    && let Some(hablante) = state
                        .editor
                        .proyecto_mut()
                        .hablantes
                        .iter_mut()
                        .find(|hablante| hablante.id == nuevo_id)
                {
                    hablante.nombre = format!("{} (copia)", fuente.nombre);
                    hablante.color = fuente.color.clone();
                    hablante.preset_id = fuente.preset_id.clone();
                }
                refrescar_preview(state);
            }
        }
        MensajeEditor::AlternarMute(id) => {
            if !state.mute_hablantes.remove(&id) {
                state.mute_hablantes.insert(id);
            }
        }
        MensajeEditor::AlternarSolo(id) => {
            if !state.solo_hablantes.remove(&id) {
                state.solo_hablantes.insert(id);
            }
        }
        MensajeEditor::EditarHablante(id, campo, valor) => {
            if matches!(campo, CampoHablante::Tecla) {
                let tec = normalizar_tecla(&valor);
                // Vaciar la tecla siempre se puede: «sin atajo» no es un
                // duplicado, aunque otro hablante también esté sin tecla.
                if !tec.is_empty()
                    && let Some(dup) = state
                        .editor
                        .proyecto()
                        .hablantes
                        .iter()
                        .find(|hablante| hablante.id != id && hablante.tecla == tec)
                {
                    state.borradores_tecla.remove(&id);
                    state.mensaje = Some(txt(state).plantilla(
                        txt(state).msg_tecla_en_uso,
                        &[("tecla", tec.to_string()), ("nombre", dup.nombre.clone())],
                    ));
                    return Tarea::Ninguna;
                }
            }
            // Si el texto no cambia no hay nada que registrar: borrar y volver a
            // escribir la misma letra no debe dejar un Ctrl+Z que no hace nada.
            let cambia = match (&campo, state.editor.hablante(&id)) {
                (CampoHablante::Nombre, Some(hablante)) => hablante.nombre != valor,
                (CampoHablante::Tecla, Some(hablante)) => {
                    hablante.tecla != normalizar_tecla(&valor)
                }
                (CampoHablante::Color, Some(hablante)) => hablante.color != valor,
                (_, None) => false,
            };
            if !cambia {
                return Tarea::Ninguna;
            }
            let clave = (id.clone(), campo.clone());
            if state.editando_hablante.as_ref() != Some(&clave) {
                state.editor.registrar_historial();
                state.editando_hablante = Some(clave);
            }
            match campo {
                CampoHablante::Nombre => {
                    state.editor.editar_nombre_hablante(&id, valor);
                }
                CampoHablante::Tecla => {
                    state.editor.editar_tecla_hablante(&id, &valor);
                }
                CampoHablante::Color => {
                    if let Some(hablante) = state
                        .editor
                        .proyecto_mut()
                        .hablantes
                        .iter_mut()
                        .find(|hablante| hablante.id == id)
                    {
                        hablante.color = valor.clone();
                    }
                }
            }
            refrescar_preview(state);
        }
        MensajeEditor::BorrarHablante(id) => {
            let n_lineas = state
                .editor
                .proyecto()
                .captions
                .iter()
                .filter(|caption| caption.hablante_id.as_deref() == Some(id.as_str()))
                .count();
            if n_lineas > 0 {
                let nombre = state
                    .editor
                    .hablante(&id)
                    .map(|hablante| hablante.nombre.clone())
                    .unwrap_or_default();
                state.confirmacion_pendiente = Some(ConfirmacionPendiente {
                    titulo: txt(state).plantilla(
                        txt(state).confirmar_eliminar_speaker_titulo,
                        &[("nombre", nombre.to_string())],
                    ),
                    cuerpo: txt(state).plantilla(
                        txt(state).confirmar_eliminar_speaker_cuerpo,
                        &[("n", n_lineas.to_string())],
                    ),
                    confirmar: txt(state).confirmar_eliminar_speaker.to_owned(),
                    accion: AccionConfirmable::EliminarHablante(id),
                });
            } else {
                borrar_hablante_directo(state, &id);
            }
        }
        MensajeEditor::AsignarHablante(hablante_id) => {
            state.editando_hablante = None;
            // Sin avance automático: si la tecla fue otra, se corrige ahí
            // mismo con la correcta. Para moverse están Alt+←/→.
            if state.editor.asignar_a_seleccion(hablante_id) > 0 {
                refrescar_preview(state);
            }
        }
        MensajeEditor::AsignarPreset(hablante_id, preset_id) => {
            state.editando_hablante = None;
            if state.editor.asignar_preset(&hablante_id, preset_id) {
                refrescar_preview(state);
            }
        }
        MensajeEditor::Panel(panel) => {
            state.panel = panel;
            state.editando_hablante = None;
        }
        MensajeEditor::SeleccionarPreset(id) => {
            state.preset_seleccionado = Some(id);
        }
        MensajeEditor::NuevoPreset => {
            // Parte del preset abierto: casi siempre se quiere ajustar lo que
            // ya gusta, no volver de cero. El nombre se renumera solo.
            let base = state
                .editor
                .proyecto()
                .presets
                .iter()
                .find(|preset| Some(&preset.id) == state.preset_seleccionado.as_ref())
                .or_else(|| state.editor.proyecto().presets.first())
                .cloned();
            let Some(base) = base else {
                return Tarea::Ninguna;
            };
            let nombres = state
                .editor
                .proyecto()
                .presets
                .iter()
                .map(|preset| preset.nombre.clone())
                .collect::<Vec<_>>();
            let mut nuevo = nuevo_preset_desde(&base);
            nuevo.nombre = nombre_libre(&base.nombre, &nombres);
            state.preset_seleccionado = Some(nuevo.id.clone());
            state.editor.proyecto_mut().presets.push(nuevo);
            return guardar_presets(state);
        }
        MensajeEditor::BorrarPreset(id) => {
            if state.editor.proyecto().presets.len() <= 1 {
                return Tarea::Ninguna;
            }
            let posicion = state
                .editor
                .proyecto()
                .presets
                .iter()
                .position(|preset| preset.id == id);
            let Some(posicion) = posicion else {
                return Tarea::Ninguna;
            };
            let borrado = state.editor.proyecto().presets[posicion].clone();
            state.ultimo_preset_borrado = Some((borrado, posicion));
            state
                .editor
                .proyecto_mut()
                .presets
                .retain(|preset| preset.id != id);
            state
                .borradores_preset
                .retain(|(preset_id, _), _| preset_id != &id);
            state.preset_seleccionado = state
                .editor
                .proyecto()
                .presets
                .first()
                .map(|preset| preset.id.clone());
            // No se toca `preset_id` de los hablantes: el oráculo tampoco lo
            // limpia, y `ass_del_proyecto` ya cae al Default si el id no existe.
            return guardar_presets(state);
        }
        MensajeEditor::RestaurarPreset => {
            return restaurar_ultimo_preset(state);
        }
        MensajeEditor::EditarPreset(id, campo, texto) => {
            let aplicado = state
                .editor
                .proyecto_mut()
                .presets
                .iter_mut()
                .find(|preset| preset.id == id)
                .is_some_and(|preset| aplicar_campo(preset, campo, &texto));
            if !aplicado {
                // Valor a medias: el preset sigue intacto y el `text_input`
                // muestra este texto hasta que sea aceptable.
                state.borradores_preset.insert((id, campo), texto);
                return Tarea::Ninguna;
            }
            state.borradores_preset.remove(&(id.clone(), campo));
            return guardar_presets(state);
        }
        MensajeEditor::GuardarPresetBiblioteca(id) => {
            let Some(posicion) = state
                .editor
                .proyecto()
                .presets
                .iter()
                .position(|preset| preset.id == id)
            else {
                return Tarea::Ninguna;
            };
            let preset = state.editor.proyecto().presets[posicion].clone();
            // Con origen vivo: divergencia → sobrescribir con confirmación;
            // al día → nada que hacer. Con origen roto (la plantilla ya no
            // está en la biblioteca), se guarda como plantilla nueva abajo.
            if let Some(origen) = &preset.origin {
                let entrada_viva = state
                    .biblioteca
                    .plantillas_estilo
                    .iter()
                    .any(|entrada| entrada.preset.id == origen.plantilla_id);
                if entrada_viva {
                    if !rod_core::huella_coincide(&preset, origen.huella) {
                        pedir_confirmacion_sobrescribir(state, &preset);
                    }
                    return Tarea::Ninguna;
                }
            }
            let nombre_plantilla = nombre_libre(
                &preset.nombre,
                &state
                    .biblioteca
                    .plantillas_estilo
                    .iter()
                    .map(|entrada| entrada.preset.nombre.clone())
                    .collect::<Vec<_>>(),
            );
            let mut entrada = preset.clone();
            entrada.id = rod_core::nuevo_preset().id;
            entrada.nombre = nombre_plantilla.clone();
            entrada.origin = None;
            let plantilla_id = entrada.id.clone();
            let ahora = ahora_ms();
            state.biblioteca.plantillas_estilo.push(PlantillaEstilo {
                preset: entrada,
                rev: 1,
                creado: ahora,
                actualizado: ahora,
                ultimo_uso: ahora,
            });
            if guardar_biblioteca(state) {
                state.editor.proyecto_mut().presets[posicion].origin = Some(OrigenPlantilla {
                    plantilla_id,
                    nombre_biblioteca: nombre_plantilla.clone(),
                    rev: 1,
                    huella: hash_estilo(&preset),
                });
                state.mensaje = Some(txt(state).plantilla(
                    txt(state).msg_plantilla_guardada,
                    &[("nombre", nombre_plantilla.clone())],
                ));
            } else {
                // Sin escritura no hay plantilla: se retira para no dejar el
                // proyecto apuntando a una entrada que no existe en disco.
                state
                    .biblioteca
                    .plantillas_estilo
                    .retain(|entrada| entrada.preset.id != plantilla_id);
            }
        }
        MensajeEditor::ActualizarOrigen(id) => {
            let Some(posicion) = state
                .editor
                .proyecto()
                .presets
                .iter()
                .position(|preset| preset.id == id)
            else {
                return Tarea::Ninguna;
            };
            let Some(origen) = state.editor.proyecto().presets[posicion].origin.clone() else {
                return Tarea::Ninguna;
            };
            let Some(entrada) = state
                .biblioteca
                .plantillas_estilo
                .iter()
                .find(|entrada| entrada.preset.id == origen.plantilla_id)
                .cloned()
            else {
                return Tarea::Ninguna;
            };
            let nombre_local = state.editor.proyecto().presets[posicion].nombre.clone();
            {
                let copia = &mut state.editor.proyecto_mut().presets[posicion];
                copia.fontname = entrada.preset.fontname.clone();
                copia.fontsize = entrada.preset.fontsize;
                copia.color = entrada.preset.color.clone();
                copia.outline_color = entrada.preset.outline_color.clone();
                copia.outline = entrada.preset.outline;
                copia.shadow = entrada.preset.shadow;
                copia.alignment = entrada.preset.alignment;
                copia.margin_l = entrada.preset.margin_l;
                copia.margin_r = entrada.preset.margin_r;
                copia.margin_v = entrada.preset.margin_v;
                copia.bold = entrada.preset.bold;
                copia.italic = entrada.preset.italic;
            }
            let huella = hash_estilo(&state.editor.proyecto().presets[posicion]);
            if let Some(origen_mut) = &mut state.editor.proyecto_mut().presets[posicion].origin {
                origen_mut.rev = entrada.rev;
                origen_mut.nombre_biblioteca = entrada.preset.nombre.clone();
                origen_mut.huella = huella;
            }
            state.mensaje = Some(txt(state).plantilla(
                txt(state).msg_plantilla_actualizada,
                &[
                    ("nombre", nombre_local.to_string()),
                    ("rev", entrada.rev.to_string()),
                ],
            ));
            refrescar_preview(state);
        }
        MensajeEditor::SobrescribirPlantilla(id) => {
            let preset = state
                .editor
                .proyecto()
                .presets
                .iter()
                .find(|preset| preset.id == id)
                .cloned();
            if let Some(preset) = preset {
                pedir_confirmacion_sobrescribir(state, &preset);
            }
        }
        MensajeEditor::GuardarHablanteBiblioteca(id) => {
            let Some(hablante) = state.editor.hablante(&id).cloned() else {
                return Tarea::Ninguna;
            };
            let estilo = state
                .editor
                .proyecto()
                .presets
                .iter()
                .find(|preset| Some(&preset.id) == hablante.preset_id.as_ref())
                .cloned()
                .unwrap_or_else(preset_por_defecto);
            let nombre = nombre_libre(
                &hablante.nombre,
                &state
                    .biblioteca
                    .plantillas_hablante
                    .iter()
                    .map(|entrada| entrada.name.clone())
                    .collect::<Vec<_>>(),
            );
            let ahora = ahora_ms();
            let plantilla_id = rod_core::nuevo_preset()
                .id
                .replacen("preset-", "hablante-", 1);
            state
                .biblioteca
                .plantillas_hablante
                .push(PlantillaHablante {
                    id: plantilla_id.clone(),
                    name: nombre,
                    speaker_name: hablante.nombre.clone(),
                    tecla: hablante.tecla.clone(),
                    color: hablante.color.clone(),
                    estilo,
                    rev: 1,
                    creado: ahora,
                    actualizado: ahora,
                    ultimo_uso: ahora,
                });
            if guardar_biblioteca(state) {
                state.mensaje = Some(txt(state).plantilla(
                    txt(state).msg_speaker_guardado,
                    &[("nombre", hablante.nombre.clone())],
                ));
            } else {
                // Sin escritura no hay plantilla: se retira de memoria para
                // que la lista no muestre algo que no existe en disco.
                state
                    .biblioteca
                    .plantillas_hablante
                    .retain(|entrada| entrada.id != plantilla_id);
            }
        }
        MensajeEditor::ConfirmarAccion => {
            let Some(pendiente) = state.confirmacion_pendiente.take() else {
                return Tarea::Ninguna;
            };
            state.confirmar_tras_guardar = false;
            match pendiente.accion {
                AccionConfirmable::CargarProyectoDescartando(proyecto, ruta) => {
                    // El video se abre primero: si el nuevo no abre, la
                    // sesión actual (con su texto a medio aplicar y su copia
                    // de recuperación) queda intacta.
                    match abrir_video_de_proyecto(&proyecto) {
                        Ok(player) => {
                            cerrar(state);
                            cargar_proyecto_con_player(state, *proyecto, Some(ruta), player);
                            state.limpio = state.editor.proyecto().clone();
                        }
                        Err(error) => {
                            state.mensaje = Some(txt(state).plantilla(
                                txt(state).msg_abrir_proyecto_error,
                                &[("error", error)],
                            ));
                        }
                    }
                }
                AccionConfirmable::CerrarApp => {
                    cerrar(state);
                    return Tarea::CerrarApp;
                }
                AccionConfirmable::ExportarConAvisos(kind) => {
                    return match kind.as_str() {
                        "ASS" => Tarea::GuardarAss,
                        "JSON" => Tarea::GuardarJson,
                        _ => Tarea::DialogoCarpeta,
                    };
                }
                AccionConfirmable::EliminarPlantillaEstilo(id) => {
                    state
                        .biblioteca
                        .plantillas_estilo
                        .retain(|entrada| entrada.preset.id != id);
                    if guardar_biblioteca(state) {
                        state.mensaje = Some(txt(state).msg_plantilla_eliminada.to_owned());
                    }
                }
                AccionConfirmable::EliminarPlantillaHablante(id) => {
                    state
                        .biblioteca
                        .plantillas_hablante
                        .retain(|entrada| entrada.id != id);
                    if guardar_biblioteca(state) {
                        state.mensaje = Some(txt(state).msg_plantilla_eliminada.to_owned());
                    }
                }
                AccionConfirmable::EliminarHablante(id) => {
                    borrar_hablante_directo(state, &id);
                }
                AccionConfirmable::SobrescribirPlantilla(preset_id) => {
                    let preset = state
                        .editor
                        .proyecto()
                        .presets
                        .iter()
                        .find(|preset| preset.id == preset_id)
                        .cloned();
                    let Some(preset) = preset else {
                        return Tarea::Ninguna;
                    };
                    let Some(origen) = preset.origin.clone() else {
                        return Tarea::Ninguna;
                    };
                    let Some(entrada) = state
                        .biblioteca
                        .plantillas_estilo
                        .iter_mut()
                        .find(|entrada| entrada.preset.id == origen.plantilla_id)
                    else {
                        return Tarea::Ninguna;
                    };
                    entrada.preset.fontname = preset.fontname.clone();
                    entrada.preset.fontsize = preset.fontsize;
                    entrada.preset.color = preset.color.clone();
                    entrada.preset.outline_color = preset.outline_color.clone();
                    entrada.preset.outline = preset.outline;
                    entrada.preset.shadow = preset.shadow;
                    entrada.preset.alignment = preset.alignment;
                    entrada.preset.margin_l = preset.margin_l;
                    entrada.preset.margin_r = preset.margin_r;
                    entrada.preset.margin_v = preset.margin_v;
                    entrada.preset.bold = preset.bold;
                    entrada.preset.italic = preset.italic;
                    entrada.preset.origin = None;
                    entrada.rev += 1;
                    entrada.actualizado = ahora_ms();
                    entrada.ultimo_uso = entrada.actualizado;
                    let rev = entrada.rev;
                    let nombre_entrada = entrada.preset.nombre.clone();
                    if let Some(posicion) = state
                        .editor
                        .proyecto_mut()
                        .presets
                        .iter()
                        .position(|preset| preset.id == preset_id)
                    {
                        let huella = hash_estilo(&preset);
                        let origen_mut = &mut state.editor.proyecto_mut().presets[posicion].origin;
                        if let Some(origen_mut) = origen_mut {
                            origen_mut.rev = rev;
                            origen_mut.huella = huella;
                        }
                    }
                    if guardar_biblioteca(state) {
                        state.mensaje = Some(txt(state).plantilla(
                            txt(state).msg_plantilla_sobrescrita,
                            &[("nombre", nombre_entrada.clone()), ("rev", rev.to_string())],
                        ));
                    }
                    refrescar_preview(state);
                }
            }
        }
        MensajeEditor::GuardarYConfirmar => {
            let Some(pendiente) = state.confirmacion_pendiente.clone() else {
                return Tarea::Ninguna;
            };
            // Guardar antes solo tiene sentido en los descartes por cambios
            // sin guardar; el resto de confirmaciones no toca el proyecto.
            if !matches!(
                pendiente.accion,
                AccionConfirmable::CerrarApp | AccionConfirmable::CargarProyectoDescartando(..)
            ) {
                return Tarea::Ninguna;
            }
            match state.ruta_proyecto.clone() {
                Some(ruta) => {
                    if guardar_en(state, ruta).is_err() {
                        return Tarea::Ninguna;
                    }
                    return update(state, MensajeEditor::ConfirmarAccion);
                }
                None => {
                    state.confirmar_tras_guardar = true;
                    return Tarea::DialogoGuardar;
                }
            }
        }
        MensajeEditor::CancelarAccion => {
            state.confirmacion_pendiente = None;
            state.confirmar_tras_guardar = false;
        }
        MensajeEditor::PedirCerrarApp => {
            if sucio(state) {
                let textos = txt(state);
                pedir_confirmacion_cambios(
                    state,
                    textos.cambios_cuerpo_cerrar,
                    textos.cerrar_sin_guardar,
                    AccionConfirmable::CerrarApp,
                );
            } else {
                cerrar(state);
                return Tarea::CerrarApp;
            }
        }
        MensajeEditor::AbrirBiblioteca(contexto) => {
            state.biblioteca_abierta = true;
            state.bib_tipo = if matches!(contexto, ContextoBiblioteca::AnadirSpeaker) {
                TipoBiblioteca::Hablante
            } else {
                TipoBiblioteca::Estilo
            };
            state.bib_contexto = contexto;
            state.bib_seleccion_id = None;
            state.bib_renombrando = None;
        }
        MensajeEditor::CerrarBiblioteca => {
            state.biblioteca_abierta = false;
            state.bib_renombrando = None;
        }
        MensajeEditor::SolicitarImportarBiblioteca => return Tarea::AbrirBibliotecaJson,
        MensajeEditor::SolicitarExportarBiblioteca => return Tarea::GuardarBibliotecaJson,
        MensajeEditor::DialogoBibliotecaImportar(ruta) => {
            let Some(ruta) = ruta else {
                return Tarea::Ninguna;
            };
            let texto = match std::fs::read_to_string(&ruta) {
                Ok(texto) => texto,
                Err(error) => {
                    state.mensaje = Some(txt(state).plantilla(
                        txt(state).msg_biblioteca_ilegible,
                        &[("error", error.to_string())],
                    ));
                    return Tarea::Ninguna;
                }
            };
            let version = serde_json::from_str::<serde_json::Value>(&texto)
                .ok()
                .and_then(|valor| valor.get("version").and_then(|v| v.as_u64()));
            if version != Some(u64::from(rod_core::BIBLIOTECA_VERSION)) {
                state.mensaje = Some(txt(state).plantilla(
                    txt(state).msg_biblioteca_version,
                    &[("version", format!("{version:?}"))],
                ));
                return Tarea::Ninguna;
            }
            let origen = rod_core::biblioteca_desde_json(Some(&texto));
            let anadidas = biblioteca_io::fusionar_biblioteca(&mut state.biblioteca, origen);
            if guardar_biblioteca(state) {
                state.mensaje = Some(txt(state).plantilla(
                    txt(state).msg_biblioteca_importada,
                    &[("n", anadidas.to_string())],
                ));
            }
        }
        MensajeEditor::DialogoBibliotecaExportar(ruta) => {
            if let Some(ruta) = ruta {
                state.mensaje = match biblioteca_io::escribir(&ruta, &state.biblioteca) {
                    Ok(()) => Some(txt(state).plantilla(
                        txt(state).msg_biblioteca_exportada_ok,
                        &[("ruta", ruta.display().to_string())],
                    )),
                    Err(error) => Some(txt(state).plantilla(
                        txt(state).msg_biblioteca_exportada_error,
                        &[("error", error.to_string())],
                    )),
                };
            }
        }
        MensajeEditor::AplicarPlantillaEstilo(id) => {
            let Some(entrada) = state
                .biblioteca
                .plantillas_estilo
                .iter()
                .find(|entrada| entrada.preset.id == id)
                .cloned()
            else {
                return Tarea::Ninguna;
            };
            let mut copia = entrada.preset.clone();
            copia.id = rod_core::nuevo_preset().id;
            copia.origin = Some(OrigenPlantilla {
                plantilla_id: entrada.preset.id.clone(),
                nombre_biblioteca: entrada.preset.nombre.clone(),
                rev: entrada.rev,
                huella: hash_estilo(&copia),
            });
            let copia_id = copia.id.clone();
            // Un paso de historial para la asignación al speaker. La copia del
            // preset queda fuera: `Instantanea` solo guarda captions y
            // hablantes, así que deshacer no la retira (pendiente conocido).
            state.editor.registrar_historial();
            state.editor.proyecto_mut().presets.push(copia);
            let asignado_a = match &state.bib_contexto {
                ContextoBiblioteca::Speaker(id_speaker) => state
                    .editor
                    .proyecto_mut()
                    .hablantes
                    .iter_mut()
                    .find(|hablante| &hablante.id == id_speaker)
                    .map(|hablante| {
                        hablante.preset_id = Some(copia_id.clone());
                        hablante.nombre.clone()
                    }),
                _ => None,
            };
            if let Some(entrada_mut) = state
                .biblioteca
                .plantillas_estilo
                .iter_mut()
                .find(|entrada| entrada.preset.id == id)
            {
                entrada_mut.ultimo_uso = ahora_ms();
            }
            let guardada = guardar_biblioteca(state);
            state.biblioteca_abierta = false;
            if guardada {
                state.mensaje = Some(match &asignado_a {
                    Some(nombre) => txt(state).plantilla(
                        txt(state).msg_estilo_copiado_asignado,
                        &[
                            ("nombre", entrada.preset.nombre.clone()),
                            ("speaker", nombre.clone()),
                        ],
                    ),
                    None => txt(state).plantilla(
                        txt(state).msg_estilo_copiado,
                        &[("nombre", entrada.preset.nombre.clone())],
                    ),
                });
            }
            state.preset_seleccionado = Some(copia_id);
            refrescar_preview(state);
        }
        MensajeEditor::AplicarPlantillaHablante(id) => {
            let Some(plantilla) = state
                .biblioteca
                .plantillas_hablante
                .iter()
                .find(|entrada| entrada.id == id)
                .cloned()
            else {
                return Tarea::Ninguna;
            };
            let nuevo_id = crear_speaker_desde_plantilla(state, &plantilla);
            if let Some(entrada) = state
                .biblioteca
                .plantillas_hablante
                .iter_mut()
                .find(|entrada| entrada.id == id)
            {
                entrada.ultimo_uso = ahora_ms();
            }
            let guardada = guardar_biblioteca(state);
            state.biblioteca_abierta = false;
            if guardada {
                let nombre_speaker = state
                    .editor
                    .hablante(&nuevo_id)
                    .map(|hablante| hablante.nombre.clone())
                    .unwrap_or_default();
                state.mensaje = Some(txt(state).plantilla(
                    txt(state).msg_speaker_anadido,
                    &[("nombre", nombre_speaker)],
                ));
            }
            refrescar_preview(state);
        }
        MensajeEditor::AplicarSet(id) => {
            let Some(set) = state
                .biblioteca
                .sets_hablantes
                .iter()
                .find(|entrada| entrada.id == id)
                .cloned()
            else {
                return Tarea::Ninguna;
            };
            for plantilla in &set.hablantes {
                crear_speaker_desde_plantilla(state, plantilla);
            }
            if let Some(entrada) = state
                .biblioteca
                .sets_hablantes
                .iter_mut()
                .find(|entrada| entrada.id == id)
            {
                entrada.ultimo_uso = ahora_ms();
            }
            let guardada = guardar_biblioteca(state);
            state.biblioteca_abierta = false;
            if guardada {
                state.mensaje = Some(txt(state).plantilla(
                    txt(state).msg_set_anadido,
                    &[
                        ("nombre", set.nombre.clone()),
                        ("n", set.hablantes.len().to_string()),
                    ],
                ));
            }
            refrescar_preview(state);
        }
        MensajeEditor::RenombrarPlantillaEstilo(id, nombre) => {
            let nombre = nombre.trim();
            if !nombre.is_empty() {
                let mut renombrada = false;
                if let Some(entrada) = state
                    .biblioteca
                    .plantillas_estilo
                    .iter_mut()
                    .find(|entrada| entrada.preset.id == id)
                {
                    entrada.preset.nombre = nombre.to_owned();
                    renombrada = true;
                }
                if renombrada && guardar_biblioteca(state) {
                    state.mensaje = Some(txt(state).plantilla(
                        txt(state).msg_plantilla_renombrada,
                        &[("nombre", nombre.to_string())],
                    ));
                }
            }
            state.bib_renombrando = None;
        }
        MensajeEditor::RenombrarPlantillaHablante(id, nombre) => {
            let nombre = nombre.trim();
            if !nombre.is_empty() {
                let mut renombrada = false;
                if let Some(entrada) = state
                    .biblioteca
                    .plantillas_hablante
                    .iter_mut()
                    .find(|entrada| entrada.id == id)
                {
                    entrada.name = nombre.to_owned();
                    renombrada = true;
                }
                if renombrada && guardar_biblioteca(state) {
                    state.mensaje = Some(txt(state).plantilla(
                        txt(state).msg_plantilla_renombrada,
                        &[("nombre", nombre.to_string())],
                    ));
                }
            }
            state.bib_renombrando = None;
        }
        MensajeEditor::EliminarPlantillaEstilo(id) => {
            let Some(entrada) = state
                .biblioteca
                .plantillas_estilo
                .iter()
                .find(|entrada| entrada.preset.id == id)
            else {
                return Tarea::Ninguna;
            };
            state.confirmacion_pendiente = Some(ConfirmacionPendiente {
                titulo: txt(state).plantilla(
                    txt(state).confirmar_eliminar_plantilla_titulo,
                    &[("nombre", entrada.preset.nombre.clone())],
                ),
                cuerpo: txt(state).confirmar_eliminar_plantilla_cuerpo.to_owned(),
                confirmar: txt(state).confirmar_eliminar_plantilla.to_owned(),
                accion: AccionConfirmable::EliminarPlantillaEstilo(id),
            });
        }
        MensajeEditor::EliminarPlantillaHablante(id) => {
            let Some(entrada) = state
                .biblioteca
                .plantillas_hablante
                .iter()
                .find(|entrada| entrada.id == id)
            else {
                return Tarea::Ninguna;
            };
            state.confirmacion_pendiente = Some(ConfirmacionPendiente {
                titulo: txt(state).plantilla(
                    txt(state).confirmar_eliminar_plantilla_titulo,
                    &[("nombre", entrada.name.clone())],
                ),
                cuerpo: txt(state).confirmar_eliminar_plantilla_cuerpo.to_owned(),
                confirmar: txt(state).confirmar_eliminar_plantilla.to_owned(),
                accion: AccionConfirmable::EliminarPlantillaHablante(id),
            });
        }
        MensajeEditor::ScrollPistas(fila) => {
            state.scroll_pistas = fila.max(0.0);
        }
        MensajeEditor::Timeline(mensaje) => match mensaje {
            timeline::Mensaje::Ancho(ancho) => {
                let primera_medida = state.ancho_timeline <= 0.0;
                state.ancho_timeline = ancho;
                if primera_medida {
                    // Antes de medir no se puede saber cuánto abarca la
                    // ventana. La primera medida ajusta la vista al video: con
                    // la escala por defecto un clip de 15 s ocupaba media
                    // pantalla y el resto era vacío. Si el proyecto guardó su
                    // zoom, se respeta y solo se reacota la ubicación.
                    let restaurada =
                        vista_restaurada(state.editor.proyecto().vista.as_ref()).is_some();
                    state.vista = if restaurada {
                        state.vista.acotar(state.duration, ancho)
                    } else {
                        state.vista.encajar(state.duration, ancho)
                    };
                }
            }
            timeline::Mensaje::Rueda { lineas, punto } => {
                // Girar la rueda es tomar el eje: si la vista siguiera al
                // playhead, el siguiente frame desharía el gesto.
                state.seguir = false;
                state.objetivo_vista = None;
                if state.modificadores.ctrl || state.modificadores.command {
                    // Zoom anclado al cursor: el tiempo bajo el ratón no se
                    // mueve. 1.15 por muesca, el mismo paso que el oráculo.
                    let factor = 1.15_f64.powf(f64::from(lineas));
                    aplicar_escala(state, state.vista.escala * factor, punto.x);
                } else {
                    // Pan proporcional: una muesca mueve un 10 % de lo que se
                    // ve. Con segundos fijos, el gesto sería un salto al zoom
                    // de cerca y un suspiro al de lejos.
                    let visible = state.vista.ancho_visible(state.ancho_timeline);
                    let paso = visible * 0.1 * f64::from(lineas);
                    state.vista = state
                        .vista
                        .desplazar(paso, state.duration, state.ancho_timeline);
                }
            }
            timeline::Mensaje::Pulsar(punto) => {
                // La marquesina es Shift+arrastre: sin Shift, un hueco del
                // carril es buscar (y el arrastre mueve el tiempo), nunca
                // abrir el rectángulo de selección.
                if state.modificadores.shift {
                    state.arrastre = Some(timeline::Arrastre {
                        modo: timeline::Modo::Marquesina { origen: punto },
                        respaldo: None,
                        con_historial: false,
                        snap: state.snap,
                    });
                } else {
                    let respuesta = timeline::pulsar(
                        state.editor.proyecto(),
                        state.vista,
                        punto,
                        &state.editor.seleccion,
                        state.snap,
                    );
                    match respuesta {
                        timeline::Respuesta::Buscar(tiempo) => {
                            soltar_seleccion(state);
                            buscar(state, tiempo);
                        }
                        timeline::Respuesta::Empezar {
                            arrastre,
                            seleccion,
                        } => {
                            if arrastre.es_marquesina() {
                                soltar_seleccion(state);
                                buscar(state, state.vista.tiempo_de(punto.x));
                            } else {
                                state.editando_hablante = None;
                                // Arrastrar no toma la selección a mano: en
                                // suave el playhead sigue mandando sobre la
                                // barra de texto, y el arrastre ya lleva sus
                                // propios ids. En duro se conserva lo de antes.
                                if ModoSeleccion::de(state).es_duro() {
                                    state.editor.reemplazar_seleccion(seleccion);
                                    sincronizar_borrador(state);
                                }
                                state.arrastre = Some(arrastre);
                            }
                        }
                    }
                }
            }
            timeline::Mensaje::Arrastrar(punto) => {
                let mut cambio = false;
                let respaldo = match state.arrastre.as_mut() {
                    Some(arrastre) if !arrastre.es_marquesina() => {
                        let marco = timeline::Marco::nuevo(
                            state.vista,
                            punto,
                            state.duration,
                            state.position,
                        );
                        // Ctrl mantenido apaga el snap de tiempos en vivo
                        // (bordes de vecinos y playhead). El cambio de carril
                        // no pasa por el snap y sigue activo.
                        arrastre.snap =
                            state.snap && !state.modificadores.ctrl && !state.modificadores.command;
                        cambio = arrastre.aplicar(state.editor.proyecto_mut(), marco);
                        // Un arrastre es **uno** en el historial, no uno por
                        // frame: el respaldo es el proyecto de antes de pulsar.
                        if cambio && !arrastre.con_historial {
                            arrastre.con_historial = true;
                            arrastre.respaldo.clone()
                        } else {
                            None
                        }
                    }
                    _ => None,
                };
                if let Some(respaldo) = respaldo {
                    state.editor.registrar_instantanea(respaldo);
                }
                // El preview se reconstruye en cada frame con cambio, no solo
                // cuando se registra el historial: si no, el monitor se
                // queda con los tiempos del primer frame todo el arrastre.
                if cambio {
                    refrescar_preview(state);
                }
            }
            timeline::Mensaje::Soltar(punto) => {
                let Some(arrastre) = state.arrastre.take() else {
                    return Tarea::Ninguna;
                };
                if arrastre.es_marquesina() {
                    let origen = arrastre.origen().unwrap_or(punto);
                    if (punto.x - origen.x).abs() < timeline::UMBRAL_CLIC
                        && (punto.y - origen.y).abs() < timeline::UMBRAL_CLIC
                    {
                        // Fue un clic: en un hueco del carril se busca, como en
                        // el oráculo.
                        buscar(state, state.vista.tiempo_de(punto.x));
                    } else {
                        let marco = timeline::Marco::nuevo(
                            state.vista,
                            punto,
                            state.duration,
                            state.position,
                        );
                        let ids = arrastre.ids_de_marquesina(state.editor.proyecto(), marco);
                        // La marquesina ya exige Shift para empezar: al soltar
                        // el rectángulo manda (reemplaza), no suma. Y es
                        // selección dura: sin fijarla, el autoselector del
                        // Tick la borraba al frame siguiente en modo suave.
                        // Rectángulo vacío = soltar a suave, como un clic al
                        // fondo.
                        state.texto.manual = !ids.is_empty();
                        state.editor.reemplazar_seleccion(ids);
                        sincronizar_borrador(state);
                    }
                } else if !arrastre.con_historial && !ModoSeleccion::de(state).es_duro() {
                    // Fue un clic sin arrastre (ningún frame aplicó cambio):
                    // en suave ese clic sí fija la selección, como hacer clic
                    // en la lista. Un arrastre real no toca el modo.
                    let ids: Vec<String> = match &arrastre.modo {
                        timeline::Modo::Borde { id, .. } => vec![id.clone()],
                        timeline::Modo::Bloque { originales, .. } => originales
                            .iter()
                            .map(|original| original.id.clone())
                            .collect(),
                        timeline::Modo::Marquesina { .. } => Vec::new(),
                    };
                    state.editor.reemplazar_seleccion(ids);
                    state.texto.manual = true;
                    sincronizar_borrador(state);
                }
            }
        },
        MensajeEditor::Zoom(factor) => {
            // El punto bajo el playhead se queda donde está: es lo que el ojo
            // está mirando cuando cambia el zoom.
            let ancla = state.vista.x_de(state.position).max(0.0);
            aplicar_escala(state, state.vista.escala / factor, ancla);
        }
        MensajeEditor::ScrubInicio(tiempo) => {
            state.texto.salto = None;
            // Con un arrastre de clip en curso manda el clip, no el playhead.
            if !arrastre_de_clip(state) {
                let objetivo = snap_a_frame(tiempo, state.duration, state.fps);
                state.scrub_ui_time = Some(objetivo);
                state.position = objetivo;
                let _ = state.player.seek(objetivo);
            }
        }
        MensajeEditor::ScrubMover(tiempo) => {
            // Último gana: no hay cola de seeks, solo el objetivo más reciente.
            if !arrastre_de_clip(state) {
                let objetivo = snap_a_frame(tiempo, state.duration, state.fps);
                state.scrub_ui_time = Some(objetivo);
                state.position = objetivo;
                let _ = state.player.seek(objetivo);
            }
        }
        MensajeEditor::ScrubFin(tiempo) => {
            if arrastre_de_clip(state) {
                // El gesto era de clip: ni mover el playhead ni soltar la
                // selección manual al terminar.
                state.scrub_ui_time = None;
            } else {
                let objetivo = snap_a_frame(tiempo, state.duration, state.fps);
                state.position = objetivo;
                state.scrub_ui_time = None;
                state.texto.manual = false;
                autoseleccionar_bajo_playhead(state);
                state.frame_pendiente = true;
                let _ = state.player.seek(objetivo);
            }
        }
        MensajeEditor::Seguir => {
            state.seguir = !state.seguir;
            state.objetivo_vista = None;
        }
        MensajeEditor::Modificadores(modificadores) => {
            state.modificadores = modificadores;
        }
    }
    Tarea::Ninguna
}

#[cfg(test)]
mod tests {
    use image::GenericImageView;

    use super::{
        CampoTiempo, EditorApp, MensajeEditor, VELOCIDADES, Velocidad, duracion_texto,
        etiqueta_caption, guardar_en, reemplazar_player, resumen_srt, update,
    };
    use crate::comandos::Comando;
    use crate::tarea::Tarea;

    #[test]
    fn etiqueta_caption_include_indice_tiempo_y_texto() {
        assert_eq!(
            etiqueta_caption(7, 72.5, 75.25, "No, eso es lo que cambia todo."),
            "07  00:01:12.50 → 00:01:15.25  No, eso es lo que cambia todo."
        );
    }

    #[test]
    fn duracion_texto_es_segundos_con_dos_decimales() {
        assert_eq!(duracion_texto(72.5, 75.25), "2.75 s");
    }

    fn editor_con_caption() -> super::EditorApp {
        let proyecto = Proyecto {
            ruta_video: format!(
                "{}/../../testdata/clip-15s-2audio.mp4",
                env!("CARGO_MANIFEST_DIR")
            ),
            hablantes: Vec::new(),
            captions: vec![Caption {
                id: "c1".into(),
                inicio: 1.0,
                fin: 2.0,
                texto: "hola".into(),
                hablante_id: None,
            }],
            presets: Vec::new(),
            vista: None,
            playhead: 0.0,
        };
        let mut app =
            super::EditorApp::desde_proyecto_en(proyecto, None, 0.0, &std::env::temp_dir())
                .expect("abre el video de prueba");
        let _ = super::update(&mut app, MensajeEditor::Seleccionar("c1".into()));
        app
    }

    #[test]
    fn la_vista_guardada_en_el_proyecto_se_aplica_al_abrir() {
        let video = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../testdata/clip-15s-2audio.mp4"
        );
        let mut proyecto = Proyecto::nuevo(video);
        proyecto.vista = Some(rod_core::VistaProyecto {
            altura_pista: "pequena".into(),
            ocultar_vacios: true,
            escala: Some(0.005),
            inicio: Some(3.0),
        });
        let editor =
            super::EditorApp::desde_proyecto_en(proyecto, None, 0.0, &std::env::temp_dir())
                .expect("abre el clip de prueba");
        assert_eq!(editor.altura_pista, crate::ui::editor::AlturaPista::Pequeña);
        assert!(editor.ocultar_vacios);
        assert_eq!(editor.vista.escala, 0.005, "el zoom guardado se restaura");
        assert_eq!(
            editor.vista.inicio, 3.0,
            "la ubicación guardada se restaura"
        );
        // Y sin vista guardada, los defaults de la app.
        let sin_vista = super::EditorApp::desde_proyecto_en(
            Proyecto::nuevo(video),
            None,
            0.0,
            &std::env::temp_dir(),
        )
        .expect("abre el clip de prueba");
        assert_eq!(
            sin_vista.altura_pista,
            crate::ui::editor::AlturaPista::default()
        );
        assert!(!sin_vista.ocultar_vacios);
        assert_eq!(
            sin_vista.vista,
            crate::timeline::Vista::default(),
            "sin zoom guardado manda el default (y luego el primer encaje)"
        );
    }

    #[test]
    fn el_primer_ancho_no_pisa_el_zoom_restaurado() {
        let video = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../testdata/clip-15s-2audio.mp4"
        );
        let mut proyecto = Proyecto::nuevo(video);
        proyecto.vista = Some(rod_core::VistaProyecto {
            altura_pista: "grande".into(),
            ocultar_vacios: false,
            escala: Some(0.005),
            inicio: Some(3.0),
        });
        let mut editor =
            super::EditorApp::desde_proyecto_en(proyecto, None, 0.0, &std::env::temp_dir())
                .expect("abre el clip de prueba");

        let _ = super::update(
            &mut editor,
            MensajeEditor::Timeline(crate::timeline::Mensaje::Ancho(800.0)),
        );

        assert_eq!(editor.vista.escala, 0.005);
        assert_eq!(editor.vista.inicio, 3.0);
    }

    #[test]
    fn sincronizar_vista_deja_zoom_y_ubicacion_en_el_proyecto() {
        let mut editor = editor_con_caption();
        editor.vista = crate::timeline::Vista {
            escala: 0.01,
            inicio: 2.0,
        };
        editor.altura_pista = crate::ui::editor::AlturaPista::Mediana;
        editor.ocultar_vacios = true;

        super::sincronizar_vista_en_proyecto(&mut editor);

        assert_eq!(
            editor.editor.proyecto().vista,
            Some(rod_core::VistaProyecto {
                altura_pista: "mediana".into(),
                ocultar_vacios: true,
                escala: Some(0.01),
                inicio: Some(2.0),
            })
        );
        assert!(
            !super::sucio(&editor),
            "sincronizar la vista no cuenta como cambio sin guardar"
        );
    }

    #[test]
    fn abrir_un_cdp_viejo_dentro_del_editor_materializa_sus_estilos() {
        let video = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../testdata/clip-15s-2audio.mp4"
        );
        let mut editor = super::EditorApp::desde_proyecto_en(
            Proyecto::nuevo(video),
            None,
            0.0,
            &std::env::temp_dir(),
        )
        .expect("abre el clip de prueba");
        let carpeta = std::env::temp_dir().join(format!("rod-c2-{}", std::process::id()));
        std::fs::create_dir_all(&carpeta).expect("crea carpeta temporal");
        let ruta_bib = carpeta.join("biblioteca.json");
        let mut estilo = rod_core::preset_por_defecto();
        estilo.id = "tpl-neon".into();
        estilo.nombre = "Neón".into();
        estilo.fontname = "Georgia".into();
        let bib = rod_core::Biblioteca {
            version: 1,
            plantillas_estilo: vec![rod_core::PlantillaEstilo {
                preset: estilo,
                rev: 2,
                creado: 0.0,
                actualizado: 0.0,
                ultimo_uso: 0.0,
            }],
            plantillas_hablante: Vec::new(),
            sets_hablantes: Vec::new(),
        };
        crate::biblioteca_io::escribir(&ruta_bib, &bib).expect("escribe biblioteca");
        editor.fijar_ruta_biblioteca(ruta_bib);
        // `.cdp` viejo: solo presetId, sin presets incrustados.
        let proyecto_viejo = Proyecto {
            ruta_video: video.into(),
            hablantes: vec![rod_core::Hablante {
                id: "sp1".into(),
                nombre: "Ana".into(),
                tecla: "1".into(),
                color: "#FFFFFF".into(),
                preset_id: Some("tpl-neon".into()),
            }],
            captions: vec![Caption {
                id: "c1".into(),
                inicio: 1.0,
                fin: 2.0,
                texto: "hola".into(),
                hablante_id: Some("sp1".into()),
            }],
            presets: Vec::new(),
            vista: None,
            playhead: 0.0,
        };
        let ruta_cdp = carpeta.join("viejo.cdp");
        crate::project_io::guardar_proyecto(&ruta_cdp, &proyecto_viejo).expect("guarda el .cdp");
        let _ = super::update(&mut editor, MensajeEditor::DialogoProyecto(Some(ruta_cdp)));
        let proyecto = editor.editor.proyecto();
        assert_eq!(proyecto.presets.len(), 1, "la copia quedó incrustada");
        assert_eq!(proyecto.presets[0].id, "tpl-neon");
        assert_eq!(proyecto.presets[0].fontname, "Georgia");
        assert_eq!(
            proyecto.presets[0].origin.as_ref().map(|origen| origen.rev),
            Some(2)
        );
        let ass = crate::preview::ass_del_proyecto(&editor.editor, &proyecto.presets);
        assert!(ass.contains("Georgia"), "{ass}");
        let _ = std::fs::remove_dir_all(&carpeta);
    }

    #[test]
    fn guardar_preset_con_origen_roto_lo_guarda_como_nuevo() {
        let mut editor = editor_con_caption();
        let carpeta = std::env::temp_dir().join(format!("rod-i4-{}", std::process::id()));
        std::fs::create_dir_all(&carpeta).expect("crea carpeta temporal");
        let ruta_bib = carpeta.join("biblioteca.json");
        editor.fijar_ruta_biblioteca(ruta_bib.clone());
        editor.presets_mut()[0].origin = Some(rod_core::OrigenPlantilla {
            plantilla_id: "tpl-fantasma".into(),
            nombre_biblioteca: "Fantasma".into(),
            rev: 1,
            huella: 999,
        });
        let id = editor.presets_mut()[0].id.clone();
        let _ = super::update(&mut editor, MensajeEditor::GuardarPresetBiblioteca(id));
        assert_eq!(editor.biblioteca.plantillas_estilo.len(), 1);
        assert!(ruta_bib.is_file(), "la plantilla quedó en disco");
        let origen = editor.presets_mut()[0]
            .origin
            .clone()
            .expect("origen nuevo");
        assert_eq!(
            origen.plantilla_id,
            editor.biblioteca.plantillas_estilo[0].preset.id
        );
        assert_eq!(origen.rev, 1);
        let _ = std::fs::remove_dir_all(&carpeta);
    }

    #[test]
    fn editar_tiempo_rechaza_valor_invalido() {
        let mut app = editor_con_caption();
        let _ = super::update(
            &mut app,
            MensajeEditor::EditarTiempo("c1".into(), CampoTiempo::Entrada, "basura".into()),
        );
        assert_eq!(app.editor.proyecto().captions[0].inicio, 1.0);
    }

    #[test]
    fn editar_tiempo_rechaza_salida_anterior_a_entrada() {
        let mut app = editor_con_caption();
        let _ = super::update(
            &mut app,
            MensajeEditor::EditarTiempo("c1".into(), CampoTiempo::Salida, "0.5".into()),
        );
        assert_eq!(app.editor.proyecto().captions[0].fin, 2.0);
    }

    #[test]
    fn editar_tiempo_acepta_entrada_valida() {
        let mut app = editor_con_caption();
        let _ = super::update(
            &mut app,
            MensajeEditor::EditarTiempo("c1".into(), CampoTiempo::Entrada, "1.5".into()),
        );
        assert_eq!(app.editor.proyecto().captions[0].inicio, 1.5);
    }

    #[test]
    fn aplicar_autosubs_asigna_hablantes_y_produce_ids() {
        let captions = vec![
            rod_core::Caption {
                id: "c1".into(),
                inicio: 0.0,
                fin: 1.0,
                texto: "¡Hola, mundo!".into(),
                hablante_id: None,
            },
            rod_core::Caption {
                id: "c2".into(),
                inicio: 1.0,
                fin: 2.0,
                texto: "Adiós".into(),
                hablante_id: None,
            },
        ];
        let turnos = vec![
            rod_core::TurnoAutosubs {
                speaker: "1".into(),
                texto: "Hola mundo".into(),
            },
            rod_core::TurnoAutosubs {
                speaker: "2".into(),
                texto: "Adiós".into(),
            },
        ];
        let (hablantes, asignados) = super::aplicar_autosubs(&captions, &turnos);
        assert_eq!(hablantes.len(), 2);
        assert_eq!(hablantes[0].nombre, "Hablante 1");
        assert_eq!(asignados.len(), 2);
        assert_eq!(asignados[0].hablante_id, Some(hablantes[0].id.clone()));
        assert_eq!(asignados[1].hablante_id, Some(hablantes[1].id.clone()));
        // Los ids son distintos: no se reutiliza el mismo para dos hablantes.
        assert_ne!(hablantes[0].id, hablantes[1].id);
    }

    /// Copia del clip con otro nombre: abre un "video nuevo" sin depender de
    /// un segundo archivo versionado.
    fn video_renombrado(prueba: &str) -> (String, std::path::PathBuf) {
        let original = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../testdata/clip-15s-2audio.mp4"
        );
        // Cada test usa su nombre: corren en paralelo y Windows no deja copiar
        // encima de un archivo que otro mpv tiene abierto.
        let copia = std::env::temp_dir().join(format!(
            "rod-video-nuevo-{}-{prueba}.mp4",
            std::process::id()
        ));
        std::fs::copy(original, &copia).expect("copia del clip");
        (copia.to_str().expect("ruta UTF-8").to_owned(), copia)
    }

    #[test]
    fn cambiar_de_video_actualiza_la_ruta_del_proyecto() {
        let (nuevo, copia) = video_renombrado("ruta");
        let original = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../testdata/clip-15s-2audio.mp4"
        );
        let mut app = EditorApp::desde_proyecto_en(
            Proyecto::nuevo(original),
            None,
            0.0,
            &std::env::temp_dir(),
        )
        .expect("abre el video inicial");
        let player = rod_player::Player::open_sin_audio(&nuevo).expect("abre el video nuevo");
        reemplazar_player(&mut app, &nuevo, player, 0.0);

        assert_eq!(
            app.proyecto().ruta_video,
            nuevo,
            "el proyecto debe apuntar al video que está abierto"
        );
        let _ = std::fs::remove_file(copia);
    }

    #[test]
    fn guardar_tras_cambiar_de_video_persiste_la_ruta_nueva() {
        let (nuevo, copia) = video_renombrado("guardar");
        let original = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../testdata/clip-15s-2audio.mp4"
        );
        let mut app = EditorApp::desde_proyecto_en(
            Proyecto::nuevo(original),
            None,
            0.0,
            &std::env::temp_dir(),
        )
        .expect("abre el video inicial");
        let player = rod_player::Player::open_sin_audio(&nuevo).expect("abre el video nuevo");
        reemplazar_player(&mut app, &nuevo, player, 0.0);
        let cdp = std::env::temp_dir().join(format!(
            "rod-video-nuevo-{}-guardar.cdp",
            std::process::id()
        ));
        let _ = guardar_en(&mut app, cdp.clone());

        let guardado = crate::project_io::abrir_proyecto(&cdp).expect("lee el .cdp guardado");
        assert_eq!(guardado.ruta_video, nuevo);
        let _ = std::fs::remove_file(cdp);
        let _ = std::fs::remove_file(copia);
    }

    #[test]
    fn al_cambiar_de_video_el_espejo_de_audio_vuelve_al_del_player() {
        let video = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../testdata/clip-15s-2audio.mp4"
        );
        let mut app = EditorApp::desde_proyecto_en(
            rod_core::Proyecto::nuevo(video),
            None,
            0.0,
            &std::env::temp_dir(),
        )
        .expect("video de prueba");
        app.volumen = 12.0;
        app.silenciado = true;
        let player = rod_player::Player::open_sin_audio(video).expect("abre el video");
        super::reemplazar_player(&mut app, video, player, 0.0);
        assert_eq!(app.volumen, 100.0);
        assert!(!app.silenciado);
    }

    #[test]
    fn el_mensaje_de_volumen_cambia_el_volumen_de_mpv() {
        let video = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../testdata/clip-15s-2audio.mp4"
        );
        let mut app = EditorApp::desde_proyecto_en(
            rod_core::Proyecto::nuevo(video),
            None,
            0.0,
            &std::env::temp_dir(),
        )
        .expect("video de prueba");
        update(&mut app, MensajeEditor::Volumen(35.0));
        assert_eq!(app.volumen, 35.0, "el espejo de la UI sigue a mpv");
        assert_eq!(app.player.volume(), 35.0);
    }

    #[test]
    fn el_mensaje_de_silenciar_alterna_el_mute_de_mpv() {
        let video = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../testdata/clip-15s-2audio.mp4"
        );
        let mut app = EditorApp::desde_proyecto_en(
            rod_core::Proyecto::nuevo(video),
            None,
            0.0,
            &std::env::temp_dir(),
        )
        .expect("video de prueba");
        update(&mut app, MensajeEditor::Silenciar);
        assert!(app.silenciado, "el espejo de la UI sigue a mpv");
        assert!(app.player.muted());
        update(&mut app, MensajeEditor::Silenciar);
        assert!(!app.silenciado);
        assert!(!app.player.muted());
    }

    #[test]
    fn importar_srt_diarizado_asigna_hablantes_por_etiqueta() {
        let video = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../testdata/clip-15s-2audio.mp4"
        );
        let mut editor = EditorApp::desde_proyecto_en(
            rod_core::Proyecto::nuevo(video),
            None,
            0.0,
            &std::env::temp_dir(),
        )
        .expect("video de prueba");
        let carpeta = std::env::temp_dir().join(format!("rod-diarizado-{}", std::process::id()));
        std::fs::create_dir_all(&carpeta).expect("carpeta temporal");
        let srt = carpeta.join("diarized.srt");
        std::fs::write(
            &srt,
            "1\n00:00:01,000 --> 00:00:02,000\n[Speaker 1] Hola.\n\n\
             2\n00:00:03,000 --> 00:00:04,000\n[Speaker 2] Adiós.\n\n\
             3\n00:00:05,000 --> 00:00:06,000\n[Speaker 1] Otra vez.\n",
        )
        .expect("escribe SRT");

        update(
            &mut editor,
            MensajeEditor::DialogoDiarizado(Some(srt.clone())),
        );

        let proyecto = editor.proyecto();
        assert_eq!(proyecto.captions.len(), 3, "se cargaron los cues");
        assert_eq!(proyecto.hablantes.len(), 2, "un hablante por etiqueta");
        assert_eq!(proyecto.captions[0].texto, "Hola.", "sin la etiqueta");
        assert_eq!(
            proyecto.captions[0].hablante_id, proyecto.captions[2].hablante_id,
            "el mismo Speaker 1 es el mismo hablante"
        );
        assert_ne!(
            proyecto.captions[0].hablante_id,
            proyecto.captions[1].hablante_id
        );
        std::fs::remove_file(&srt).expect("limpia SRT");
        std::fs::remove_dir(&carpeta).expect("limpia carpeta");
    }

    #[test]
    fn importar_autosubs_con_el_txt_gemelo_carga_captions_y_hablantes() {
        let video = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../testdata/clip-15s-2audio.mp4"
        );
        let mut editor = EditorApp::desde_proyecto_en(
            rod_core::Proyecto::nuevo(video),
            None,
            0.0,
            &std::env::temp_dir(),
        )
        .expect("video de prueba");
        let carpeta = std::env::temp_dir().join(format!("rod-autosubs-{}", std::process::id()));
        std::fs::create_dir_all(&carpeta).expect("carpeta temporal");
        let srt = carpeta.join("subs.srt");
        let txt = carpeta.join("subs.txt");
        std::fs::write(
            &srt,
            "1\n00:00:01,000 --> 00:00:02,000\nHola.\n\n\
             2\n00:00:03,000 --> 00:00:04,000\nAdiós.\n",
        )
        .expect("escribe SRT");
        std::fs::write(&txt, "Speaker 1:\nHola.\n\nSpeaker 2:\nAdiós.\n").expect("escribe TXT");

        update(
            &mut editor,
            MensajeEditor::DialogoAutosubsSrt(Some(srt.clone())),
        );

        assert_eq!(editor.proyecto().captions.len(), 2, "se cargaron los cues");
        assert_eq!(
            editor.proyecto().hablantes.len(),
            2,
            "se crearon los speakers"
        );
        std::fs::remove_file(&srt).expect("limpia SRT");
        std::fs::remove_file(&txt).expect("limpia TXT");
        std::fs::remove_dir(&carpeta).expect("limpia carpeta");
    }

    #[test]
    fn pegar_inserta_fragmento_y_no_reemplaza_el_proyecto() {
        let ruta = format!(
            "{}/../../testdata/clip-15s-2audio.mp4",
            env!("CARGO_MANIFEST_DIR")
        );
        let mut editor = super::EditorApp::desde_proyecto_en(
            rod_core::Proyecto::nuevo(&ruta),
            None,
            0.0,
            &std::env::temp_dir(),
        )
        .expect("abre el video de prueba");
        let antes = editor.editor.proyecto().captions.len();
        editor.portapapeles = "1\n00:00:01,000 --> 00:00:02,000\nHola\n".into();
        let _ = super::pegar(&mut editor);
        assert_eq!(editor.editor.proyecto().captions.len(), antes + 1);
        assert_eq!(editor.limpio.captions.len(), antes);
    }

    #[test]
    fn copiar_y_pegar_duplica_la_linea_en_el_playhead() {
        let mut editor = editor_con_caption();
        assert!(editor.texto.manual, "el fixture selecciona a mano");
        let _ = super::copiar(&mut editor);

        editor.set_position(5.0);
        let _ = super::pegar(&mut editor);

        let captions = &editor.editor.proyecto().captions;
        assert_eq!(captions.len(), 2);
        let copia = captions
            .iter()
            .find(|caption| caption.id != "c1")
            .expect("la copia está");
        // Misma duración y texto, empezando en el playhead.
        assert!((copia.inicio - 5.0).abs() < 1e-6, "inicio {}", copia.inicio);
        assert!((copia.fin - 6.0).abs() < 1e-6, "fin {}", copia.fin);
        assert_eq!(copia.texto, "hola");
        // La copia queda seleccionada y el paso es deshacible.
        assert_eq!(editor.editor.seleccion, vec![copia.id.clone()]);
        assert!(editor.editor.deshacer());
        assert_eq!(editor.editor.proyecto().captions.len(), 1);
    }

    #[test]
    fn copiar_varias_conserva_su_desfase_al_pegar() {
        let mut editor = editor_dos_captions();
        editor
            .editor
            .reemplazar_seleccion(vec!["c1".to_owned(), "c2".to_owned()]);
        let _ = super::copiar(&mut editor);

        editor.set_position(10.0);
        let _ = super::pegar(&mut editor);

        let mut copias: Vec<(f64, f64)> = editor
            .editor
            .proyecto()
            .captions
            .iter()
            .filter(|caption| caption.id != "c1" && caption.id != "c2")
            .map(|caption| (caption.inicio, caption.fin))
            .collect();
        copias.sort_by(|a, b| a.0.total_cmp(&b.0));
        // c1 [1,2] y c2 [2,3]: pegadas en 10 conservan el escalón de 1 s.
        assert_eq!(copias.len(), 2, "{copias:?}");
        assert!((copias[0].0 - 10.0).abs() < 1e-6, "{copias:?}");
        assert!((copias[0].1 - 11.0).abs() < 1e-6, "{copias:?}");
        assert!((copias[1].0 - 11.0).abs() < 1e-6, "{copias:?}");
        assert!((copias[1].1 - 12.0).abs() < 1e-6, "{copias:?}");
    }

    #[test]
    fn pegar_con_portapapeles_vacio_no_hace_nada() {
        let ruta = format!(
            "{}/../../testdata/clip-15s-2audio.mp4",
            env!("CARGO_MANIFEST_DIR")
        );
        let mut editor = super::EditorApp::desde_proyecto_en(
            rod_core::Proyecto::nuevo(&ruta),
            None,
            0.0,
            &std::env::temp_dir(),
        )
        .expect("abre el video de prueba");
        editor.portapapeles.clear();
        let _ = super::pegar(&mut editor);
        assert!(editor.editor.proyecto().captions.is_empty());
    }

    #[test]
    fn abrir_reciente_sin_miniatura_regenera_en_el_playhead() {
        let dir = std::env::temp_dir().join(format!("rod-miniatura-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let cdp = dir.join("mi.cdp");
        let proyecto = Proyecto {
            ruta_video: format!(
                "{}/../../testdata/clip-15s-2audio.mp4",
                env!("CARGO_MANIFEST_DIR")
            ),
            hablantes: Vec::new(),
            captions: Vec::new(),
            presets: Vec::new(),
            vista: None,
            playhead: 3.25,
        };
        let mut editor =
            super::EditorApp::desde_proyecto_en(proyecto, Some(cdp.clone()), 3.25, &dir)
                .expect("abre el video de prueba");
        assert!(editor.miniatura_pendiente);
        assert!((editor.position - 3.25).abs() < 1e-6);
        editor.pixels.fill(9);
        editor.regenerar_miniatura_en(&dir);
        let png = crate::thumbnail::ruta_cache_en(&dir, &cdp);
        assert!(png.is_file(), "no se regeneró la miniatura");
        assert_eq!(
            image::open(&png).unwrap().dimensions(),
            (crate::thumbnail::ANCHO, crate::thumbnail::ALTO)
        );
        assert!(!editor.miniatura_pendiente);
    }

    #[test]
    #[cfg_attr(
        not(target_os = "windows"),
        ignore = "mpv no informa time-pos sin dispositivo de audio en Linux headless"
    )]
    fn desde_proyecto_hace_seek_al_playhead_guardado() {
        let proyecto = Proyecto {
            ruta_video: format!(
                "{}/../../testdata/clip-15s-2audio.mp4",
                env!("CARGO_MANIFEST_DIR")
            ),
            hablantes: Vec::new(),
            captions: Vec::new(),
            presets: Vec::new(),
            vista: None,
            playhead: 3.25,
        };
        let editor =
            super::EditorApp::desde_proyecto_en(proyecto, None, 3.25, &std::env::temp_dir())
                .expect("abre el video de prueba");
        // `seek` es asíncrono: en equipos lentos `time-pos` sigue en 0 justo
        // después de abrir. Se espera hasta 3 s a que mpv informe del instante.
        let limite = std::time::Instant::now() + std::time::Duration::from_secs(3);
        while editor.player.position() < 3.0 && std::time::Instant::now() < limite {
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        assert!(
            (editor.player.position() - 3.25).abs() < 0.5,
            "el player quedó en {}",
            editor.player.position()
        );
    }

    use crate::project_io::ExportacionSrt;
    use crate::recovery_io;
    use rod_core::{Caption, Proyecto};

    #[test]
    fn la_etiqueta_no_arrastra_decimales_inutiles() {
        assert_eq!(Velocidad(1.0).to_string(), "1x");
        assert_eq!(Velocidad(2.0).to_string(), "2x");
        assert_eq!(Velocidad(0.5).to_string(), "0.5x");
        assert_eq!(Velocidad(1.25).to_string(), "1.25x");
    }

    #[test]
    fn la_lista_esta_ordenada_y_contiene_la_normal() {
        assert!(VELOCIDADES.windows(2).all(|par| par[0].0 < par[1].0));
        assert!(VELOCIDADES.contains(&Velocidad(1.0)));
    }

    fn exportacion(sin_asignar: usize, solapes: usize) -> ExportacionSrt {
        ExportacionSrt {
            archivos: vec![("Ana.srt".into(), String::new())],
            reporte_solapes: (solapes > 0).then(|| "reporte".into()),
            sin_asignar,
            solapes,
        }
    }

    #[test]
    fn el_resumen_nombra_lo_que_quedo_fuera() {
        let texto = resumen_srt(&exportacion(2, 1), 1, &crate::textos::ES);
        assert!(texto.contains("Exportados 1 SRT"), "{texto}");
        assert!(texto.contains("2 caption(s) sin hablante"), "{texto}");
        assert!(texto.contains("1 solape(s)"), "{texto}");
    }

    #[test]
    fn el_resumen_no_menciona_lo_que_no_paso() {
        let texto = resumen_srt(&exportacion(0, 0), 3, &crate::textos::ES);
        assert_eq!(texto, "Exportados 3 SRT");
    }

    #[test]
    fn sin_hablantes_el_resumen_lo_dice() {
        let texto = resumen_srt(&exportacion(4, 0), 0, &crate::textos::ES);
        assert!(texto.contains("ningún caption tiene hablante"), "{texto}");
    }

    /// Un recovery propio por test: los tests corren en paralelo.
    fn ruta_temporal(nombre: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!("rod-aviso-{}-{nombre}.json", std::process::id()))
    }

    #[test]
    fn sin_archivo_no_hay_aviso() {
        let ruta = ruta_temporal("inexistente");
        assert!(recovery_io::pendiente(&ruta, 1000.0).is_none());
    }

    #[test]
    fn un_recovery_valido_se_ofrece_con_el_nombre_del_archivo() {
        let ruta = ruta_temporal("valido");
        let proyecto = Proyecto {
            ruta_video: "testdata/clip-15s-2audio.mp4".into(),
            hablantes: Vec::new(),
            captions: vec![Caption {
                id: "cap-1".into(),
                inicio: 1.0,
                fin: 2.0,
                texto: "Hola".into(),
                hablante_id: None,
            }],
            presets: Vec::new(),
            vista: None,
            playhead: 1.5,
        };
        let copia = rod_core::construir_recovery(proyecto, "C:/proyectos/mi-video.cdp", 1000.0);
        let texto = rod_core::recovery::a_json(&copia).expect("serializa");
        std::fs::write(&ruta, texto).expect("escribe");

        let aviso = recovery_io::pendiente(&ruta, 1000.0).expect("hay aviso");
        // El aviso usa el nombre del archivo, no la ruta entera, y cuenta los
        // subtítulos: es lo que el usuario necesita para decidir.
        assert!(aviso.texto.contains("mi-video.cdp"), "{}", aviso.texto);
        assert!(aviso.texto.contains("1 subtítulo"), "{}", aviso.texto);
        assert!(!aviso.texto.contains("C:/proyectos"), "{}", aviso.texto);
        std::fs::remove_file(&ruta).expect("limpia");
    }

    #[test]
    fn un_archivo_corrupto_no_ofrece_nada() {
        let ruta = ruta_temporal("corrupto");
        std::fs::write(&ruta, "{roto").expect("escribe");
        assert!(recovery_io::pendiente(&ruta, 1000.0).is_none());
        std::fs::remove_file(&ruta).expect("limpia");
    }

    #[test]
    fn guardar_como_pide_dialogo() {
        let video = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../testdata/clip-15s-2audio.mp4"
        );
        let mut editor = EditorApp::desde_proyecto_en(
            rod_core::Proyecto::nuevo(video),
            None,
            0.0,
            &std::env::temp_dir(),
        )
        .expect("video de prueba");
        let tarea = update(&mut editor, MensajeEditor::Comando(Comando::GuardarComo));
        assert_eq!(tarea, Tarea::DialogoGuardar);
    }

    fn documento_de(texto: &str) -> crate::project_io::Documento {
        crate::project_io::cargar(
            texto,
            concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../testdata/clip-15s-2audio.mp4"
            ),
        )
        .expect("el documento carga")
    }

    #[test]
    fn importar_sin_subtitulos_aplica_directo() {
        let video = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../testdata/clip-15s-2audio.mp4"
        );
        let mut editor = EditorApp::desde_proyecto_en(
            rod_core::Proyecto::nuevo(video),
            None,
            0.0,
            &std::env::temp_dir(),
        )
        .expect("video de prueba");
        super::solicitar_importacion(
            &mut editor,
            documento_de("1\n00:00:01,000 --> 00:00:02,000\nNuevo"),
            None,
            "resumen".into(),
        );
        assert!(editor.importacion_pendiente.is_none());
        assert_eq!(editor.editor.proyecto().captions[0].texto, "Nuevo");
    }

    #[test]
    fn importar_ass_crea_un_preset_con_el_style_default() {
        let video = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../testdata/clip-15s-2audio.mp4"
        );
        let mut editor = EditorApp::desde_proyecto_en(
            rod_core::Proyecto::nuevo(video),
            None,
            0.0,
            &std::env::temp_dir(),
        )
        .expect("video de prueba");
        // Archivo propio: la ruta real de la biblioteca es la del usuario.
        editor.ruta_biblioteca = std::env::temp_dir().join(format!(
            "rod-biblioteca-{}-import-ass.json",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&editor.ruta_biblioteca);
        let antes = editor.presets_mut().len();

        super::solicitar_importacion(
            &mut editor,
            documento_de(
                "[Script Info]\nScriptType: v4.00+\n\n\
                 [V4+ Styles]\n\
                 Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding\n\
                 Style: Default,Arial,64,&H00FFFFFF,&H000000FF,&H00000000,&H00000000,0,0,0,0,100,100,0,0,1,2,0,2,10,10,10,1\n\n\
                 [Events]\n\
                 Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n\
                 Dialogue: 0,0:00:01.00,0:00:02.00,Default,,0,0,0,,Hola",
            ),
            Some("mi-estilo".into()),
            "resumen".into(),
        );

        // El documento importado reemplaza al proyecto: sus presets son los
        // del archivo (aquí solo el creado desde su `Default`), no se suman.
        assert_eq!(editor.presets_mut().len(), 1);
        let _ = antes;
        let nuevo = editor.presets_mut().last().expect("hay preset");
        assert_eq!(nuevo.nombre, "mi-estilo");
        assert!(
            !editor.ruta_biblioteca.is_file(),
            "el estilo importado vive en el proyecto, no en un archivo global"
        );
        let _ = std::fs::remove_file(&editor.ruta_biblioteca);
    }

    #[test]
    fn importar_con_subtitulos_pide_confirmacion_y_es_deshacible() {
        let video = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../testdata/clip-15s-2audio.mp4"
        );
        let mut editor = EditorApp::desde_proyecto_en(
            rod_core::Proyecto::nuevo(video),
            None,
            0.0,
            &std::env::temp_dir(),
        )
        .expect("video de prueba");
        editor.editor.agregar(Caption {
            id: "c1".into(),
            inicio: 1.0,
            fin: 2.0,
            texto: "Original".into(),
            hablante_id: None,
        });
        let srt = "1\n00:00:05,000 --> 00:00:06,000\nNuevo";

        // Con subtítulos, el import espera confirmación y no toca el proyecto.
        super::solicitar_importacion(&mut editor, documento_de(srt), None, "resumen".into());
        assert!(editor.importacion_pendiente.is_some());
        assert_eq!(editor.editor.proyecto().captions[0].texto, "Original");

        // Cancelar descarta el import sin tocar los subtítulos actuales.
        let _ = update(&mut editor, MensajeEditor::CancelarImportacion);
        assert!(editor.importacion_pendiente.is_none());
        assert_eq!(editor.editor.proyecto().captions[0].texto, "Original");

        // Confirmar aplica y el Ctrl+Z devuelve lo que había.
        super::solicitar_importacion(&mut editor, documento_de(srt), None, "resumen".into());
        let _ = update(&mut editor, MensajeEditor::ConfirmarImportacion);
        assert!(editor.importacion_pendiente.is_none());
        assert_eq!(editor.editor.proyecto().captions[0].texto, "Nuevo");
        assert!(editor.editor.deshacer());
        assert_eq!(editor.editor.proyecto().captions[0].texto, "Original");
    }

    #[test]
    fn agregar_fragmento_selecciona_la_linea_y_captura_el_teclado() {
        let mut editor = editor_con_caption();
        editor.set_position(5.0);

        let _ = update(
            &mut editor,
            MensajeEditor::Comando(Comando::AgregarFragmento),
        );

        let captions = &editor.editor.proyecto().captions;
        assert_eq!(captions.len(), 2, "debe crearse la línea nueva");
        let nueva = captions
            .iter()
            .find(|caption| caption.texto.is_empty())
            .expect("la línea nueva nace vacía");
        assert_eq!(
            editor.seleccion(),
            std::slice::from_ref(&nueva.id),
            "la línea nueva queda seleccionada, no la que había"
        );
        assert_eq!(
            super::EstadoTexto::objetivo(&editor),
            Some(nueva.id.clone()),
            "la barra de texto tiene como objetivo la línea nueva"
        );
        assert!(
            editor.texto.foco,
            "el teclado queda capturado para escribir la línea de inmediato"
        );
        assert!(
            editor.texto.manual,
            "el playhead no debe robar la selección recién creada"
        );
    }

    #[test]
    fn el_scrub_redondea_a_la_rejilla_del_video() {
        let fps = 23.976;
        let valor = super::snap_a_frame(1.234, 10.0, fps);
        assert!((valor - 30.0 / fps).abs() < 1e-9, "valor {valor}");
        assert_eq!(
            super::snap_a_frame(1.234, 10.0, 0.0),
            31.0 / 25.0,
            "sin fps conocido se cae a la rejilla de 25"
        );
    }

    #[test]
    fn los_ids_nuevos_no_colisionan_en_rafaga() {
        let ids: std::collections::HashSet<String> =
            (0..10_000).map(|_| super::id_nuevo()).collect();
        assert_eq!(ids.len(), 10_000);
    }

    fn editor_dos_captions() -> super::EditorApp {
        let mut editor = editor_con_caption();
        editor
            .editor
            .proyecto_mut()
            .captions
            .push(rod_core::Caption {
                id: "c2".into(),
                inicio: 2.0,
                fin: 3.0,
                texto: "mundo".into(),
                hablante_id: None,
            });
        editor
            .editor
            .proyecto_mut()
            .hablantes
            .push(rod_core::Hablante {
                id: "h1".into(),
                nombre: "Ana".into(),
                tecla: "1".into(),
                color: String::new(),
                preset_id: None,
            });
        editor
    }

    #[test]
    fn asignar_hablante_no_avanza_a_la_siguiente_linea() {
        // editor_con_caption deja c1 seleccionada (a mano).
        let mut editor = editor_dos_captions();

        let _ = update(&mut editor, MensajeEditor::Comando(Comando::Hablante(1)));

        let captions = &editor.editor.proyecto().captions;
        assert_eq!(
            captions[0].hablante_id.as_deref(),
            Some("h1"),
            "el speaker se asigna a la línea que estaba"
        );
        assert_eq!(
            editor.seleccion(),
            std::slice::from_ref(&captions[0].id.clone()),
            "asignar no salta a la siguiente: si te equivocas, corriges ahí mismo"
        );
    }

    #[test]
    fn alt_a_la_derecha_pasa_al_siguiente_dialogo_en_modo_soft() {
        let mut editor = editor_dos_captions();
        editor.set_position(1.5);
        editor.texto.manual = false;

        let _ = update(
            &mut editor,
            MensajeEditor::Comando(Comando::CaptionSiguiente),
        );

        assert_eq!(editor.seleccion(), &["c2".to_owned()]);
        assert!(
            editor.position > 2.0 && editor.position < 3.0,
            "en suave el playhead entra en el diálogo siguiente: {}",
            editor.position
        );
        assert!(!editor.texto.manual, "el modo suave se conserva");
        // El Tick autoselecciona bajo el playhead: elige este mismo diálogo
        // porque el playhead quedó dentro de él.
        super::autoseleccionar_bajo_playhead(&mut editor);
        assert_eq!(editor.seleccion(), &["c2".to_owned()]);
    }

    #[test]
    fn alt_a_la_izquierda_vuelve_al_dialogo_anterior_con_seek() {
        let mut editor = editor_dos_captions();
        let _ = update(&mut editor, MensajeEditor::Seleccionar("c2".into()));
        editor.set_position(2.5);

        let _ = update(
            &mut editor,
            MensajeEditor::Comando(Comando::CaptionAnterior),
        );

        assert_eq!(editor.seleccion(), &["c1".to_owned()]);
        assert!(editor.texto.manual, "el modo manual se conserva");
        assert!(
            (editor.position - 1.0).abs() < 1e-9,
            "el playhead va al inicio del diálogo anterior: {}",
            editor.position
        );
    }

    #[test]
    fn alt_a_la_derecha_actualiza_el_borrador_del_campo_de_texto() {
        let mut editor = editor_dos_captions();
        editor.set_position(1.5);
        editor.texto.manual = false;

        let _ = update(
            &mut editor,
            MensajeEditor::Comando(Comando::CaptionSiguiente),
        );
        // La barra de texto sincroniza su borrador en cada frame.
        crate::ui::texto::sincronizar_objetivo(&mut editor);

        assert_eq!(editor.texto.objetivo.as_deref(), Some("c2"));
        assert_eq!(
            editor.texto.borrador, "mundo",
            "el campo muestra el texto del diálogo nuevo, no el anterior"
        );
        assert_eq!(editor.texto.original, "mundo");
    }

    #[test]
    fn alt_a_la_derecha_en_el_ultimo_dialogo_se_queda_en_el_ultimo() {
        let mut editor = editor_dos_captions();
        let _ = update(&mut editor, MensajeEditor::Seleccionar("c2".into()));
        editor.set_position(2.5);

        let _ = update(
            &mut editor,
            MensajeEditor::Comando(Comando::CaptionSiguiente),
        );

        assert_eq!(
            editor.seleccion(),
            &["c2".to_owned()],
            "no envuelve al primero"
        );
        assert!((editor.position - 2.0).abs() < 1e-9);
    }

    #[test]
    fn alt_a_la_izquierda_sin_seleccion_parte_del_playhead() {
        let mut editor = editor_dos_captions();
        editor.editor.seleccion.clear();
        editor.texto.manual = false;
        editor.set_position(2.5);

        let _ = update(
            &mut editor,
            MensajeEditor::Comando(Comando::CaptionAnterior),
        );

        assert_eq!(editor.seleccion(), &["c1".to_owned()]);
        assert!(
            editor.position > 1.0 && editor.position < 2.0,
            "en suave el playhead entra dentro de c1: {}",
            editor.position
        );
        assert!(!editor.texto.manual, "sigue en suave");
    }

    #[test]
    fn abrir_otro_proyecto_con_cambios_pide_confirmacion() {
        let video = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../testdata/clip-15s-2audio.mp4"
        );
        let mut editor = editor_dos_captions();
        assert!(super::sucio(&editor), "el fixture trae cambios sin guardar");
        let carpeta = std::env::temp_dir().join(format!("rod-abrir-{}", std::process::id()));
        std::fs::create_dir_all(&carpeta).expect("crea carpeta temporal");
        let ruta = carpeta.join("otro.cdp");
        super::guardar_proyecto(&ruta, &Proyecto::nuevo(video)).expect("escribe el .cdp");

        let _ = super::update(
            &mut editor,
            MensajeEditor::DialogoProyecto(Some(ruta.clone())),
        );
        let pendiente = editor
            .confirmacion_pendiente
            .as_ref()
            .expect("debe pedir confirmación antes de descartar");
        assert!(matches!(
            pendiente.accion,
            super::AccionConfirmable::CargarProyectoDescartando(_, _)
        ));
        assert_eq!(
            editor.editor.proyecto().captions.len(),
            2,
            "sin confirmar no se reemplaza nada"
        );

        let _ = super::update(&mut editor, MensajeEditor::ConfirmarAccion);
        assert_eq!(
            editor.editor.proyecto().captions.len(),
            0,
            "confirmado, carga el nuevo"
        );
        assert!(!super::sucio(&editor));
        let _ = std::fs::remove_file(&ruta);
    }

    #[test]
    fn cerrar_con_cambios_pide_confirmacion_y_limpio_cierra_directo() {
        let mut editor = editor_dos_captions();
        let tarea = super::update(&mut editor, MensajeEditor::PedirCerrarApp);
        assert_eq!(tarea, Tarea::Ninguna);
        assert!(matches!(
            editor
                .confirmacion_pendiente
                .as_ref()
                .expect("debe pedir confirmación")
                .accion,
            super::AccionConfirmable::CerrarApp
        ));
        let tarea = super::update(&mut editor, MensajeEditor::ConfirmarAccion);
        assert_eq!(tarea, Tarea::CerrarApp);

        let mut limpio = editor_con_caption();
        let tarea = super::update(&mut limpio, MensajeEditor::PedirCerrarApp);
        assert_eq!(tarea, Tarea::CerrarApp, "sin cambios cierra sin preguntar");
        assert!(limpio.confirmacion_pendiente.is_none());
    }

    #[test]
    fn guardar_y_confirmar_con_ruta_escribe_el_proyecto_y_cierra() {
        let mut editor = editor_con_caption();
        let ruta = std::env::temp_dir().join("rod-guardar-cerrar.cdp");
        let _ = super::guardar_en(&mut editor, ruta.clone());
        assert!(!super::sucio(&editor), "recién guardado está limpio");

        let _ = super::update(
            &mut editor,
            MensajeEditor::EditarEnVivo("c1".into(), "editado".into()),
        );
        assert!(super::sucio(&editor));
        let _ = super::update(&mut editor, MensajeEditor::PedirCerrarApp);

        let tarea = super::update(&mut editor, MensajeEditor::GuardarYConfirmar);
        assert_eq!(tarea, Tarea::CerrarApp, "guarda y ejecuta el cierre");
        let contenido = std::fs::read_to_string(&ruta).expect("el .cdp quedó escrito");
        assert!(
            contenido.contains("editado"),
            "el archivo trae el cambio: {contenido}"
        );
        assert!(editor.confirmacion_pendiente.is_none());
        let _ = std::fs::remove_file(&ruta);
    }

    #[test]
    fn guardar_y_confirmar_sin_ruta_pide_dialogo_y_cierra_al_guardar() {
        let mut editor = editor_con_caption();
        let _ = super::update(
            &mut editor,
            MensajeEditor::EditarEnVivo("c1".into(), "editado".into()),
        );
        let _ = super::update(&mut editor, MensajeEditor::PedirCerrarApp);
        assert!(matches!(
            editor
                .confirmacion_pendiente
                .as_ref()
                .expect("pendiente")
                .accion,
            super::AccionConfirmable::CerrarApp
        ));

        // Sin .cdp: primero el diálogo de guardar-como; la acción sigue pendiente.
        let tarea = super::update(&mut editor, MensajeEditor::GuardarYConfirmar);
        assert_eq!(tarea, Tarea::DialogoGuardar);
        assert!(
            editor.confirmacion_pendiente.is_some(),
            "el cierre espera al guardado"
        );
        assert!(editor.confirmar_tras_guardar);

        let ruta = std::env::temp_dir().join("rod-guardar-cerrar-dialogo.cdp");
        let tarea = super::update(
            &mut editor,
            MensajeEditor::DialogoGuardarProyecto(Some(ruta.clone())),
        );
        assert_eq!(tarea, Tarea::CerrarApp, "guardado el diálogo, se cierra");
        assert!(ruta.is_file());
        assert!(editor.confirmacion_pendiente.is_none());
        let _ = std::fs::remove_file(&ruta);
    }

    #[test]
    fn cancelar_guardar_como_aborta_el_cierre() {
        let mut editor = editor_con_caption();
        let _ = super::update(
            &mut editor,
            MensajeEditor::EditarEnVivo("c1".into(), "editado".into()),
        );
        let _ = super::update(&mut editor, MensajeEditor::PedirCerrarApp);
        let _ = super::update(&mut editor, MensajeEditor::GuardarYConfirmar);
        assert!(editor.confirmar_tras_guardar);

        let _ = super::update(&mut editor, MensajeEditor::DialogoGuardarProyecto(None));
        assert!(
            editor.confirmacion_pendiente.is_none(),
            "cancelar guardar-como aborta también el cierre"
        );
        assert!(!editor.confirmar_tras_guardar);
        assert!(super::sucio(&editor), "sigue abierto y con cambios");
    }

    #[test]
    fn los_avisos_salen_en_el_idioma_del_editor() {
        let mut editor = editor_con_caption();
        let _ = super::update(&mut editor, MensajeEditor::Comando(Comando::Hablante(9)));
        assert_eq!(
            editor.mensaje.as_deref(),
            Some("No speaker with key 9"),
            "el idioma por defecto es inglés, no español hardcodeado"
        );
        editor.idioma = crate::textos::Idioma::Es;
        let _ = super::update(&mut editor, MensajeEditor::Comando(Comando::Hablante(9)));
        assert_eq!(
            editor.mensaje.as_deref(),
            Some("No hay hablante con la tecla 9")
        );
    }

    /// c1 (1–3 s) y c2 (1,5–3,5 s) solapados, más c3 (4–5 s) detrás. En suave,
    /// el autoselector elige c1 en el solape: sin ancla, Alt+→ oscila entre
    /// c1 y c2 para siempre.
    fn editor_simultaneos() -> super::EditorApp {
        let mut editor = editor_dos_captions();
        editor.editor.proyecto_mut().captions[0].fin = 3.0;
        editor.editor.proyecto_mut().captions[1].inicio = 1.5;
        editor.editor.proyecto_mut().captions[1].fin = 3.5;
        editor
            .editor
            .proyecto_mut()
            .captions
            .push(rod_core::Caption {
                id: "c3".into(),
                inicio: 4.0,
                fin: 5.0,
                texto: "tercero".into(),
                hablante_id: None,
            });
        editor
    }

    #[test]
    fn alt_flechas_en_suave_atraviesa_dialogos_simultaneos() {
        let mut editor = editor_simultaneos();
        editor.set_position(1.2);
        editor.texto.manual = false;
        super::autoseleccionar_bajo_playhead(&mut editor);
        assert_eq!(editor.seleccion(), &["c1".to_owned()]);

        let _ = update(
            &mut editor,
            MensajeEditor::Comando(Comando::CaptionSiguiente),
        );
        super::autoseleccionar_bajo_playhead(&mut editor);
        assert_eq!(
            editor.seleccion(),
            &["c2".to_owned()],
            "el salto a c2 no debe revertir a c1 en el solape"
        );

        let _ = update(
            &mut editor,
            MensajeEditor::Comando(Comando::CaptionSiguiente),
        );
        assert_eq!(
            editor.seleccion(),
            &["c3".to_owned()],
            "el segundo Alt+→ sigue a c3, no vuelve a oscilar"
        );

        let _ = update(
            &mut editor,
            MensajeEditor::Comando(Comando::CaptionAnterior),
        );
        super::autoseleccionar_bajo_playhead(&mut editor);
        assert_eq!(editor.seleccion(), &["c2".to_owned()]);
    }

    #[test]
    fn esc_pasa_de_manual_a_suave() {
        let mut editor = editor_con_caption();
        assert!(editor.texto.manual, "el fixture selecciona a mano");
        editor.set_position(1.5);

        let _ = update(
            &mut editor,
            MensajeEditor::Comando(Comando::SoltarSeleccion),
        );
        assert!(editor.seleccion().is_empty());
        assert!(!editor.texto.manual);

        super::autoseleccionar_bajo_playhead(&mut editor);
        assert_eq!(
            editor.seleccion(),
            &["c1".to_owned()],
            "el playhead vuelve a elegir la línea en suave"
        );
    }

    #[test]
    fn esc_no_deselecciona_con_una_confirmacion_abierta() {
        let mut editor = editor_con_caption();
        editor.confirmacion_pendiente = Some(super::ConfirmacionPendiente {
            titulo: "t".into(),
            cuerpo: "c".into(),
            confirmar: "ok".into(),
            accion: super::AccionConfirmable::CerrarApp,
        });

        let _ = update(
            &mut editor,
            MensajeEditor::Comando(Comando::SoltarSeleccion),
        );
        assert_eq!(editor.seleccion(), &["c1".to_owned()]);
        assert!(editor.texto.manual);
    }

    #[test]
    fn el_registro_en_segundo_plano_escribe_indice_y_miniatura() {
        let video = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../testdata/clip-15s-2audio.mp4"
        );
        let carpeta = std::env::temp_dir().join(format!("rod-registro-{}", std::process::id()));
        std::fs::create_dir_all(&carpeta).expect("crea carpeta temporal");
        let ruta_cdp = carpeta.join("proyecto.cdp");
        super::guardar_proyecto(&ruta_cdp, &Proyecto::nuevo(video)).expect("escribe el .cdp");
        let indice = carpeta.join("recientes.json");
        let thumbs = carpeta.join("thumbs");
        let frame = vec![128u8; super::WIDTH * super::HEIGHT * 4];

        let rx = super::lanzar_registro(ruta_cdp.clone(), indice.clone(), thumbs.clone(), frame);
        let resultado = rx
            .recv_timeout(std::time::Duration::from_secs(15))
            .expect("el hilo responde");
        assert_eq!(resultado, Ok(()));
        assert!(indice.is_file(), "el índice quedó escrito");
        assert!(
            crate::thumbnail::ruta_cache_en(&thumbs, &ruta_cdp).is_file(),
            "la miniatura quedó escrita"
        );
        let _ = std::fs::remove_dir_all(&carpeta);
    }

    #[test]
    fn arrastrar_un_clip_en_suave_no_lo_convierte_en_seleccion_dura() {
        let mut editor = editor_dos_captions();
        // Modo suave: sin selección dura, la barra de texto sigue al playhead.
        super::soltar_seleccion(&mut editor);
        assert!(!editor.texto.manual);
        editor.set_position(1.5);

        let y = crate::timeline::y_de_carril(1) + crate::timeline::ALTO_CARRIL / 2.0;
        let vista = editor.vista;
        let punto = |segundos: f64| crate::timeline::Punto::new(vista.x_de(segundos), y);
        let _ = update(
            &mut editor,
            MensajeEditor::Timeline(crate::timeline::Mensaje::Pulsar(punto(1.5))),
        );

        assert!(editor.arrastre.is_some(), "el arrastre empieza");
        assert!(
            !editor.texto.manual,
            "arrastrar no toma la selección a mano"
        );
        assert!(
            editor.editor.seleccion.is_empty(),
            "no se crea una selección dura de la nada"
        );

        // Y el clip se mueve igual: el arrastre lleva sus propios ids.
        let _ = update(
            &mut editor,
            MensajeEditor::Timeline(crate::timeline::Mensaje::Arrastrar(punto(2.5))),
        );
        let inicio = editor.editor.proyecto().captions[0].inicio;
        assert!((inicio - 2.0).abs() < 0.02, "el clip se movió: {inicio}");

        // Soltar tras arrastrar tampoco fija nada: sigue en suave.
        let _ = update(
            &mut editor,
            MensajeEditor::Timeline(crate::timeline::Mensaje::Soltar(punto(2.5))),
        );
        assert!(!editor.texto.manual, "soltar un arrastre no fija");
        assert!(editor.editor.seleccion.is_empty());
    }

    #[test]
    fn clic_sin_arrastrar_en_suave_fija_el_clip() {
        let mut editor = editor_dos_captions();
        super::soltar_seleccion(&mut editor);
        assert!(!editor.texto.manual);
        editor.set_position(1.5);

        let y = crate::timeline::y_de_carril(1) + crate::timeline::ALTO_CARRIL / 2.0;
        let vista = editor.vista;
        let punto = crate::timeline::Punto::new(vista.x_de(1.5), y);
        let _ = update(
            &mut editor,
            MensajeEditor::Timeline(crate::timeline::Mensaje::Pulsar(punto)),
        );
        // Al pulsar todavía no: puede venir un arrastre.
        assert!(!editor.texto.manual, "pulsar solo no fija");
        assert!(editor.editor.seleccion.is_empty());

        // Soltar sin arrastrar = clic: ese sí fija la selección (duro).
        let _ = update(
            &mut editor,
            MensajeEditor::Timeline(crate::timeline::Mensaje::Soltar(punto)),
        );
        assert!(editor.texto.manual, "el clic fija el modo duro");
        assert_eq!(
            editor.editor.seleccion,
            vec!["c1".to_owned()],
            "el clip clicado queda seleccionado"
        );
        // El clip no se movió.
        let inicio = editor.editor.proyecto().captions[0].inicio;
        assert!(
            (inicio - 1.0).abs() < 0.02,
            "sin arrastre no se mueve: {inicio}"
        );
    }

    #[test]
    fn arrastrar_refresca_el_preview_en_cada_frame_con_cambio() {
        let mut editor = editor_dos_captions();
        editor.set_position(1.5);
        let y = crate::timeline::y_de_carril(1) + crate::timeline::ALTO_CARRIL / 2.0;
        let vista = editor.vista;
        let punto = |segundos: f64| crate::timeline::Punto::new(vista.x_de(segundos), y);

        let _ = super::update(
            &mut editor,
            MensajeEditor::Timeline(crate::timeline::Mensaje::Pulsar(punto(1.5))),
        );
        let _ = super::update(
            &mut editor,
            MensajeEditor::Timeline(crate::timeline::Mensaje::Arrastrar(punto(2.5))),
        );
        let capas_tras_primero = editor.layers.clone();

        let _ = super::update(
            &mut editor,
            MensajeEditor::Timeline(crate::timeline::Mensaje::Arrastrar(punto(3.5))),
        );
        let inicio = editor.editor.proyecto().captions[0].inicio;
        assert!((inicio - 3.0).abs() < 0.02, "el dato se movió: {inicio}");
        assert!(
            !std::sync::Arc::ptr_eq(&capas_tras_primero, &editor.layers),
            "el preview debe reconstruirse también en el segundo frame del arrastre"
        );
    }

    #[test]
    fn la_marquesina_en_suave_deja_seleccion_dura() {
        let mut editor = editor_dos_captions();
        super::soltar_seleccion(&mut editor);
        assert!(!editor.texto.manual, "arranca en suave");
        editor.modificadores.shift = true;

        let y = crate::timeline::y_de_carril(1) + crate::timeline::ALTO_CARRIL / 2.0;
        let vista = editor.vista;
        let punto = |segundos: f64| crate::timeline::Punto::new(vista.x_de(segundos), y);
        let _ = update(
            &mut editor,
            MensajeEditor::Timeline(crate::timeline::Mensaje::Pulsar(punto(0.5))),
        );
        let _ = update(
            &mut editor,
            MensajeEditor::Timeline(crate::timeline::Mensaje::Arrastrar(punto(3.5))),
        );
        let _ = update(
            &mut editor,
            MensajeEditor::Timeline(crate::timeline::Mensaje::Soltar(punto(3.5))),
        );

        assert_eq!(
            editor.editor.seleccion,
            vec!["c1".to_owned(), "c2".to_owned()],
            "la marquesina selecciona el rectángulo"
        );
        assert!(editor.texto.manual, "la marquesina es selección dura");
        // El Tick no la pisa con el autoselector del playhead.
        let _ = update(&mut editor, MensajeEditor::Tick);
        assert_eq!(
            editor.editor.seleccion,
            vec!["c1".to_owned(), "c2".to_owned()]
        );
    }

    #[test]
    fn la_marquesina_vacia_suelta_a_suave() {
        let mut editor = editor_dos_captions();
        assert!(editor.texto.manual, "el fixture arranca en duro");
        editor.modificadores.shift = true;

        // Rectángulo sobre tiempo sin captions (c1/c2 ocupan 1–3 s).
        let y = crate::timeline::y_de_carril(1) + crate::timeline::ALTO_CARRIL / 2.0;
        let vista = editor.vista;
        let punto = |segundos: f64| crate::timeline::Punto::new(vista.x_de(segundos), y);
        let _ = update(
            &mut editor,
            MensajeEditor::Timeline(crate::timeline::Mensaje::Pulsar(punto(6.0))),
        );
        let _ = update(
            &mut editor,
            MensajeEditor::Timeline(crate::timeline::Mensaje::Arrastrar(punto(7.5))),
        );
        let _ = update(
            &mut editor,
            MensajeEditor::Timeline(crate::timeline::Mensaje::Soltar(punto(7.5))),
        );

        assert!(editor.editor.seleccion.is_empty());
        assert!(
            !editor.texto.manual,
            "sin nada que seleccionar vuelve a suave"
        );
    }

    #[test]
    fn ctrl_durante_el_arrastre_quita_el_snap_de_tiempos_pero_no_el_de_fila() {
        let mut editor = editor_dos_captions();
        super::soltar_seleccion(&mut editor);
        editor.snap = true;
        editor.set_position(3.0);

        let y = crate::timeline::y_de_carril(1) + crate::timeline::ALTO_CARRIL / 2.0;
        let vista = editor.vista;
        let punto = |segundos: f64| crate::timeline::Punto::new(vista.x_de(segundos), y);
        let _ = update(
            &mut editor,
            MensajeEditor::Timeline(crate::timeline::Mensaje::Pulsar(punto(1.5))),
        );

        // Sin Ctrl: el bloque se pega al vecino (2.1 -> 2.0) y no se mueve.
        let _ = update(
            &mut editor,
            MensajeEditor::Timeline(crate::timeline::Mensaje::Arrastrar(punto(1.6))),
        );
        let inicio = editor.editor.proyecto().captions[0].inicio;
        assert!(
            (inicio - 1.0).abs() < 0.02,
            "sin Ctrl el snap lo devuelve: {inicio}"
        );

        // Con Ctrl pulsado a mitad del arrastre, el mismo punto ya no pega.
        editor.modificadores.ctrl = true;
        let _ = update(
            &mut editor,
            MensajeEditor::Timeline(crate::timeline::Mensaje::Arrastrar(punto(1.6))),
        );
        let inicio = editor.editor.proyecto().captions[0].inicio;
        assert!(
            (inicio - 1.1).abs() < 0.02,
            "con Ctrl no hay snap de tiempos: {inicio}"
        );

        // La fila sí cambia con Ctrl: el bloque va al carril del hablante h1
        // (fila 0; la franja sin asignar es la última).
        let y2 = crate::timeline::y_de_carril(0) + crate::timeline::ALTO_CARRIL / 2.0;
        let _ = update(
            &mut editor,
            MensajeEditor::Timeline(crate::timeline::Mensaje::Arrastrar(
                crate::timeline::Punto::new(vista.x_de(1.6), y2),
            )),
        );
        let caption = &editor.editor.proyecto().captions[0];
        assert_eq!(
            caption.hablante_id.as_deref(),
            Some("h1"),
            "el cambio de carril sigue activo con Ctrl"
        );
        assert!((caption.inicio - 1.1).abs() < 0.02);
    }

    #[test]
    fn ctrl_redimensionando_no_pega_al_playhead() {
        let mut editor = editor_con_caption();
        super::soltar_seleccion(&mut editor);
        editor.snap = true;
        editor.set_position(3.0);

        let y = crate::timeline::y_de_carril(0) + crate::timeline::ALTO_CARRIL / 2.0;
        let vista = editor.vista;
        // Presionar el borde derecho de c1 (1.0–2.0).
        let _ = update(
            &mut editor,
            MensajeEditor::Timeline(crate::timeline::Mensaje::Pulsar(
                crate::timeline::Punto::new(vista.x_de(2.0), y),
            )),
        );
        editor.modificadores.ctrl = true;
        // Pedir 3.1 con el playhead en 3.0 (a 0.1 s, dentro del umbral de snap).
        let _ = update(
            &mut editor,
            MensajeEditor::Timeline(crate::timeline::Mensaje::Arrastrar(
                crate::timeline::Punto::new(vista.x_de(3.1), y),
            )),
        );
        let fin = editor.editor.proyecto().captions[0].fin;
        assert!(
            (fin - 3.1).abs() < 0.02,
            "con Ctrl el borde no pega al playhead: {fin}"
        );
    }

    #[test]
    fn editar_texto_pausa_y_al_terminar_reanuda_si_estaba_corriendo() {
        let mut editor = editor_con_caption();
        editor.player.set_paused(false).expect("mpv reproduce");
        assert!(!editor.player.paused());

        super::pausar_para_editar(&mut editor);
        assert!(editor.player.paused(), "editar pausa el video");
        assert!(editor.reanudar_al_terminar_edicion);

        super::reanudar_tras_editar(&mut editor);
        assert!(!editor.player.paused(), "al terminar sigue corriendo");
        assert!(!editor.reanudar_al_terminar_edicion);
        let _ = editor.player.set_paused(true);
    }

    #[test]
    fn si_estaba_pausado_editar_no_lo_reanuda() {
        let mut editor = editor_con_caption();
        let _ = editor.player.set_paused(true);

        super::pausar_para_editar(&mut editor);
        assert!(
            !editor.reanudar_al_terminar_edicion,
            "no lo pausamos nosotros: no hay nada que reanudar"
        );
        super::reanudar_tras_editar(&mut editor);
        assert!(editor.player.paused());
    }

    #[test]
    fn un_play_manual_durante_la_edicion_manda_sobre_la_reanudacion() {
        let mut editor = editor_con_caption();
        editor.player.set_paused(false).expect("mpv reproduce");
        super::pausar_para_editar(&mut editor);
        assert!(editor.player.paused());

        // El usuario le da play mientras edita: al cerrar no se le pisa.
        let _ = super::update(&mut editor, MensajeEditor::PlayPause);
        assert!(!editor.player.paused());
        assert!(!editor.reanudar_al_terminar_edicion);
        super::reanudar_tras_editar(&mut editor);
        assert!(!editor.player.paused());
        let _ = editor.player.set_paused(true);
    }

    #[test]
    fn la_waveform_parcial_se_publica_y_la_completa_cierra() {
        use rod_player::waveform::{Picos, ProgresoWaveform};
        let mut editor = editor_con_caption();
        let (tx, rx) = std::sync::mpsc::channel();
        editor.rx_picos = Some(rx);
        let parcial = Picos {
            por_segundo: 100,
            max: vec![0.5],
            rms: vec![0.25],
        };
        tx.send(Ok(ProgresoWaveform::Parcial(parcial.clone())))
            .expect("envía la parcial");
        super::procesar_picos(&mut editor);
        assert_eq!(editor.picos, Some(parcial));
        assert!(editor.rx_picos.is_some(), "sigue esperando la completa");

        let completa = Picos {
            por_segundo: 100,
            max: vec![0.5, 0.9],
            rms: vec![0.25, 0.4],
        };
        tx.send(Ok(ProgresoWaveform::Completa(completa.clone())))
            .expect("envía la completa");
        super::procesar_picos(&mut editor);
        assert_eq!(editor.picos, Some(completa));
        assert!(editor.rx_picos.is_none());
    }

    #[test]
    fn regenerar_la_waveform_reinicia_el_analisis() {
        let mut editor = editor_con_caption();
        editor.picos = Some(rod_player::waveform::Picos {
            por_segundo: 100,
            max: vec![0.5],
            rms: vec![0.25],
        });

        let _ = super::update(
            &mut editor,
            MensajeEditor::Comando(Comando::RegenerarWaveform),
        );

        assert!(editor.picos.is_none(), "la onda vieja se descarta");
        assert!(editor.rx_picos.is_some(), "arranca un análisis nuevo");
    }

    #[test]
    fn dividir_es_un_solo_paso_de_historial() {
        let mut editor = editor_con_caption();
        editor.editor.proyecto_mut().captions[0].fin = 4.0;
        editor.set_position(2.0);
        let _ = update(&mut editor, MensajeEditor::Seleccionar("c1".into()));

        let _ = update(&mut editor, MensajeEditor::Comando(Comando::Dividir));
        assert_eq!(editor.editor.proyecto().captions.len(), 2);

        assert!(editor.editor.deshacer(), "dividir debe ser deshacible");
        let captions = &editor.editor.proyecto().captions;
        assert_eq!(
            captions.len(),
            1,
            "un solo Ctrl+Z deshace la división entera"
        );
        assert_eq!(captions[0].fin, 4.0);
    }

    #[test]
    fn el_modo_de_seleccion_sigue_al_booleano_manual() {
        let mut editor = editor_con_caption();
        // El fixture selecciona a mano: duro.
        assert!(editor.texto.manual);
        assert!(super::ModoSeleccion::de(&editor).es_duro());

        // Soltar la selección vuelve a suave.
        super::soltar_seleccion(&mut editor);
        assert!(!editor.texto.manual);
        assert!(!super::ModoSeleccion::de(&editor).es_duro());
    }

    #[test]
    fn sin_proyecto_la_cabecera_dice_sin_nombre_y_no_guardado() {
        let mut editor = editor_con_caption();
        // Recién abierto desde un video: no hay cambios…
        assert!(!super::sucio(&editor), "sin edición no está sucio");
        // …pero tampoco hay nada guardado: «Saved» mentiría.
        assert!(!super::guardado(&editor), "sin .cdp no hay guardado");
        assert_eq!(super::nombre_proyecto(&editor, "Unnamed"), "Unnamed");

        // Guardar a un .cdp: el título pasa a ser el del proyecto y sí hay guardado.
        let ruta = std::env::temp_dir().join("rod-cabecera-proyecto.cdp");
        let _ = super::guardar_en(&mut editor, ruta.clone());
        assert!(super::guardado(&editor));
        assert_eq!(
            super::nombre_proyecto(&editor, "Unnamed"),
            "rod-cabecera-proyecto"
        );
        let _ = std::fs::remove_file(&ruta);
    }

    #[test]
    fn las_flechas_verticales_en_suave_ciclan_sin_hacerse_duro() {
        let mut editor = editor_dos_captions();
        super::soltar_seleccion(&mut editor);
        // 2.0 s es el borde en que c1 y c2 se tocan: ambas están bajo el playhead.
        editor.set_position(2.0);
        super::autoseleccionar_bajo_playhead(&mut editor);
        let primero = editor.editor.seleccion[0].clone();

        super::ciclar_bajo_playhead(&mut editor, 1);
        assert!(!editor.texto.manual, "en suave se queda en suave");
        assert_ne!(editor.editor.seleccion[0], primero, "cambió a la otra");
        let elegida = editor.editor.seleccion[0].clone();

        // El autoselector del Tick respeta la elegida mientras siga bajo el playhead.
        super::autoseleccionar_bajo_playhead(&mut editor);
        assert_eq!(editor.editor.seleccion[0], elegida);
    }

    #[test]
    fn en_suave_ciclar_simultaneo_sobrevive_al_autoselector() {
        let mut editor = editor_dos_captions();
        super::soltar_seleccion(&mut editor);
        // 2.0 s: c1 y c2 se tocan y ambas contienen el playhead.
        editor.set_position(2.0);
        super::autoseleccionar_bajo_playhead(&mut editor);
        let primero = editor.editor.seleccion[0].clone();

        let _ = super::update(
            &mut editor,
            MensajeEditor::Comando(Comando::SimultaneoAbajo),
        );
        let elegido = editor.editor.seleccion[0].clone();
        assert_ne!(elegido, primero, "la flecha pasa a la otra");

        // El Tick no lo pisa: en suave se queda en la ciclada.
        super::autoseleccionar_bajo_playhead(&mut editor);
        assert_eq!(editor.editor.seleccion[0], elegido);
        assert!(!editor.texto.manual, "ciclar en suave no pasa a duro");
    }

    #[test]
    fn los_avisos_de_exportacion_usan_el_limite_de_cps_configurado() {
        let mut editor = editor_con_caption();
        // 25 caracteres en 1 s: 25 CPS.
        editor.editor.proyecto_mut().captions[0].texto = "abcdefghijklmnopqrstuvwxy".into();

        let avisos = super::contar_avisos(editor.editor.proyecto(), Some(20.0));
        assert_eq!(avisos.3, 1, "25 CPS pasa de 20");
        let avisos = super::contar_avisos(editor.editor.proyecto(), Some(30.0));
        assert_eq!(avisos.3, 0, "25 CPS no pasa de 30");
        let avisos = super::contar_avisos(editor.editor.proyecto(), None);
        assert_eq!(avisos.3, 0, "sin avisos de CPS no se cuenta");
    }

    #[test]
    fn el_nombre_de_export_sale_del_proyecto_o_del_video() {
        let mut editor = editor_con_caption();
        // Sin .cdp: se usa el nombre del video abierto.
        assert_eq!(super::nombre_export(&editor), "clip-15s-2audio");

        // Con proyecto guardado manda el .cdp, sin extensión.
        let ruta = std::env::temp_dir().join("mi-proyecto.cdp");
        let _ = super::guardar_en(&mut editor, ruta.clone());
        assert_eq!(super::nombre_export(&editor), "mi-proyecto");
        let _ = std::fs::remove_file(&ruta);
    }

    #[test]
    fn nudge_y_marcar_tiempo_son_deshacibles() {
        let mut editor = editor_con_caption();
        let _ = update(&mut editor, MensajeEditor::Seleccionar("c1".into()));
        let _ = update(&mut editor, MensajeEditor::Comando(Comando::NudgeDerecha));
        assert!((editor.editor.proyecto().captions[0].inicio - 1.1).abs() < 1e-6);
        assert!(editor.editor.deshacer());
        assert!((editor.editor.proyecto().captions[0].inicio - 1.0).abs() < 1e-6);
    }

    #[test]
    fn duplicar_hablante_da_id_y_tecla_libres_y_es_un_solo_paso() {
        let mut editor = editor_dos_captions();
        let _ = update(&mut editor, MensajeEditor::DuplicarHablante("h1".into()));

        let hablantes = &editor.editor.proyecto().hablantes;
        assert_eq!(hablantes.len(), 2);
        let copia = hablantes
            .iter()
            .find(|hablante| hablante.id != "h1")
            .expect("la copia existe");
        assert_eq!(copia.nombre, "Ana (copia)");
        assert!(
            hablantes
                .iter()
                .filter(|hablante| hablante.tecla == copia.tecla)
                .count()
                == 1,
            "la copia no comparte la tecla del original: {}",
            copia.tecla
        );
        assert!(editor.editor.deshacer(), "duplicar es un paso de historial");
        assert_eq!(editor.editor.proyecto().hablantes.len(), 1);
    }

    #[test]
    fn vaciar_la_tecla_no_es_un_duplicado_aunque_otro_este_vacio() {
        let mut editor = editor_dos_captions();
        editor
            .editor
            .proyecto_mut()
            .hablantes
            .push(rod_core::Hablante {
                id: "h2".into(),
                nombre: "Sin tecla".into(),
                tecla: String::new(),
                color: String::new(),
                preset_id: None,
            });

        let _ = update(
            &mut editor,
            MensajeEditor::EditarHablante("h1".into(), super::CampoHablante::Tecla, String::new()),
        );

        let h1 = editor
            .editor
            .proyecto()
            .hablantes
            .iter()
            .find(|hablante| hablante.id == "h1")
            .expect("h1 sigue");
        assert_eq!(h1.tecla, "", "vaciar la tecla siempre se puede");
    }

    #[test]
    fn unir_sin_siguiente_no_gasta_un_paso_de_historial() {
        let mut editor = editor_con_caption();
        assert!(!editor.editor.puede_deshacer());
        let antes = editor.editor.proyecto().clone();

        let _ = update(&mut editor, MensajeEditor::UnirConSiguiente("c1".into()));

        assert_eq!(editor.editor.proyecto(), &antes);
        assert!(
            !editor.editor.puede_deshacer(),
            "unir la última línea no debe dejar un Ctrl+Z vacío"
        );
    }

    #[test]
    fn abrir_otro_proyecto_limpia_la_sesion_anterior() {
        let video = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../testdata/clip-15s-2audio.mp4"
        );
        let mut editor =
            EditorApp::desde_proyecto_en(Proyecto::nuevo(video), None, 0.0, &std::env::temp_dir())
                .expect("video de prueba");
        editor.mute_hablantes.insert("h1".into());
        editor.solo_hablantes.insert("h2".into());
        editor.ultimo_preset_borrado = Some((rod_core::preset_por_defecto(), 0));
        editor.borradores_hablante.insert("h1".into(), "Ana".into());
        editor.borradores_tecla.insert("h1".into(), "1".into());
        editor.inline = Some(("c1".into(), "x".into()));
        editor.editando_texto = Some("c1".into());

        let carpeta = std::env::temp_dir().join(format!("rod-c9-{}", std::process::id()));
        std::fs::create_dir_all(&carpeta).expect("carpeta temporal");
        let ruta = carpeta.join("otro.cdp");
        super::guardar_proyecto(&ruta, &Proyecto::nuevo(video)).expect("escribe el .cdp");
        let _ = update(
            &mut editor,
            MensajeEditor::DialogoProyecto(Some(ruta.clone())),
        );

        assert!(
            editor.mute_hablantes.is_empty(),
            "mute es del proyecto viejo"
        );
        assert!(editor.solo_hablantes.is_empty());
        assert!(
            editor.ultimo_preset_borrado.is_none(),
            "el toast viejo no puede restaurar un preset del proyecto anterior"
        );
        assert!(editor.borradores_hablante.is_empty());
        assert!(editor.borradores_tecla.is_empty());
        assert!(editor.inline.is_none());
        assert!(editor.editando_texto.is_none());
        let _ = std::fs::remove_file(&ruta);
        let _ = std::fs::remove_dir(&carpeta);
    }

    #[test]
    fn seleccionar_en_la_lista_pide_el_frame_del_seek() {
        let mut editor = editor_dos_captions();
        editor.frame_pendiente = false;

        let _ = update(&mut editor, MensajeEditor::Seleccionar("c2".into()));

        assert!(
            editor.frame_pendiente,
            "en pausa el frame del seek llega después del clic"
        );
    }

    #[test]
    fn revertir_texto_devuelve_a_cada_linea_su_original() {
        let mut editor = editor_dos_captions();
        editor
            .editor
            .reemplazar_seleccion(vec!["c1".into(), "c2".into()]);

        let _ = update(
            &mut editor,
            MensajeEditor::EditarEnVivo("c1".into(), "mismo".into()),
        );
        assert!(
            editor
                .editor
                .proyecto()
                .captions
                .iter()
                .all(|caption| caption.texto == "mismo")
        );

        let _ = update(
            &mut editor,
            MensajeEditor::RevertirTexto("c1".into(), "hola".into()),
        );
        let textos: Vec<&str> = editor
            .editor
            .proyecto()
            .captions
            .iter()
            .map(|caption| caption.texto.as_str())
            .collect();
        assert_eq!(
            textos,
            ["hola", "mundo"],
            "cada línea vuelve a lo suyo, no todas al texto del objetivo"
        );
    }

    #[test]
    fn aplicar_plantilla_de_estilo_asigna_y_la_asignacion_es_deshacible() {
        let mut editor = editor_dos_captions();
        let carpeta = std::env::temp_dir().join(format!("rod-c10-{}", std::process::id()));
        std::fs::create_dir_all(&carpeta).expect("carpeta temporal");
        editor.fijar_ruta_biblioteca(carpeta.join("biblioteca.json"));
        let mut plantilla = rod_core::preset_por_defecto();
        plantilla.id = "tpl-test".into();
        plantilla.nombre = "Prueba".into();
        editor
            .biblioteca
            .plantillas_estilo
            .push(rod_core::PlantillaEstilo {
                preset: plantilla,
                rev: 1,
                creado: 0.0,
                actualizado: 0.0,
                ultimo_uso: 0.0,
            });
        editor.bib_contexto = super::ContextoBiblioteca::Speaker("h1".into());

        let _ = update(
            &mut editor,
            MensajeEditor::AplicarPlantillaEstilo("tpl-test".into()),
        );
        assert!(
            editor
                .editor
                .hablante("h1")
                .expect("h1")
                .preset_id
                .is_some(),
            "el estilo se asigna al speaker"
        );

        assert!(editor.editor.deshacer());
        assert!(
            editor
                .editor
                .hablante("h1")
                .expect("h1")
                .preset_id
                .is_none(),
            "la asignación vuelve atrás con el mismo paso"
        );
        let _ = std::fs::remove_dir_all(&carpeta);
    }

    #[test]
    fn agregar_fragmento_es_deshacible() {
        let mut editor = editor_con_caption();
        let antes = editor.editor.proyecto().captions.len();

        let _ = update(
            &mut editor,
            MensajeEditor::Comando(Comando::AgregarFragmento),
        );
        assert_eq!(editor.editor.proyecto().captions.len(), antes + 1);

        assert!(editor.editor.deshacer(), "crear el fragmento deja paso");
        assert_eq!(editor.editor.proyecto().captions.len(), antes);
    }

    #[test]
    fn guardar_hablante_en_biblioteca_no_deja_la_plantilla_si_el_disco_falla() {
        let mut editor = editor_dos_captions();
        editor.biblioteca_bloqueada = true;

        let _ = update(
            &mut editor,
            MensajeEditor::GuardarHablanteBiblioteca("h1".into()),
        );

        assert!(
            editor.biblioteca.plantillas_hablante.is_empty(),
            "sin escritura no queda una plantilla fantasma en la lista"
        );
        assert!(editor.mensaje.is_some(), "el fallo se cuenta");
    }

    #[test]
    fn cambiar_de_video_marca_cambios_sin_guardar() {
        let (nuevo, copia) = video_renombrado("sucio");
        let original = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../testdata/clip-15s-2audio.mp4"
        );
        let mut app = EditorApp::desde_proyecto_en(
            Proyecto::nuevo(original),
            None,
            0.0,
            &std::env::temp_dir(),
        )
        .expect("abre el video inicial");
        assert!(!super::sucio(&app));

        let player = rod_player::Player::open_sin_audio(&nuevo).expect("abre el video nuevo");
        reemplazar_player(&mut app, &nuevo, player, 0.0);

        assert!(
            super::sucio(&app),
            "el .cdp guardaría otra ruta de video: hay algo que guardar"
        );
        let _ = std::fs::remove_file(copia);
    }

    #[test]
    fn importar_autosubs_txt_ilegible_no_deja_el_srt_colgado() {
        let mut editor = editor_con_caption();
        editor.pendiente_srt = Some("1\n00:00:01,000 --> 00:00:02,000\nHola\n".into());
        let inexistente =
            std::env::temp_dir().join(format!("rod-no-existe-{}-turnos.txt", std::process::id()));

        let _ = update(
            &mut editor,
            MensajeEditor::DialogoAutosubsTxt(Some(inexistente)),
        );

        assert!(
            editor.pendiente_srt.is_none(),
            "el SRT pendiente se consume aunque el TXT falle"
        );
        assert!(editor.mensaje.is_some(), "el fallo se cuenta");
    }

    #[test]
    fn descartar_para_abrir_otro_no_cierra_si_el_video_nuevo_no_abre() {
        let mut editor = editor_dos_captions();
        let antes = editor.editor.proyecto().clone();
        editor.confirmacion_pendiente = Some(super::ConfirmacionPendiente {
            titulo: "t".into(),
            cuerpo: "c".into(),
            confirmar: "ok".into(),
            accion: super::AccionConfirmable::CargarProyectoDescartando(
                Box::new(Proyecto::nuevo("/no/existe/video.mp4")),
                std::env::temp_dir().join("otro.cdp"),
            ),
        });

        let tarea = update(&mut editor, MensajeEditor::ConfirmarAccion);

        assert_eq!(tarea, Tarea::Ninguna);
        assert_eq!(
            editor.editor.proyecto().captions,
            antes.captions,
            "si el video nuevo no abre, la sesión abierta queda intacta"
        );
        assert_eq!(editor.editor.proyecto().hablantes, antes.hablantes);
        assert!(editor.mensaje.is_some(), "el fallo se cuenta en la barra");
    }

    #[test]
    fn si_guardar_falla_no_se_confirma_el_cierre() {
        let mut editor = editor_con_caption();
        let _ = update(
            &mut editor,
            MensajeEditor::EditarEnVivo("c1".into(), "editado".into()),
        );
        // Un archivo normal como «carpeta»: crear el temporal ahí falla.
        let bloqueo = std::env::temp_dir().join(format!("rod-bloqueo-{}.txt", std::process::id()));
        std::fs::write(&bloqueo, b"x").expect("archivo de bloqueo");
        editor.ruta_proyecto = Some(bloqueo.join("proyecto.cdp"));
        let _ = update(&mut editor, MensajeEditor::PedirCerrarApp);
        assert!(editor.confirmacion_pendiente.is_some());

        let tarea = update(&mut editor, MensajeEditor::GuardarYConfirmar);

        assert_eq!(
            tarea,
            Tarea::Ninguna,
            "sin guardado no se ejecuta el cierre"
        );
        assert!(
            editor.confirmacion_pendiente.is_some(),
            "la confirmación sigue ahí para reintentar o cancelar"
        );
        assert!(super::sucio(&editor), "los cambios siguen en memoria");
        let _ = std::fs::remove_file(&bloqueo);
    }
}
