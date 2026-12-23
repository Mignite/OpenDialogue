//! Textos visibles en los dos idiomas soportados.
//!
//! Una tabla por idioma, ambas del mismo tipo: si falta una frase, no compila.
//! No hay claves de cadena que admitan erratas silenciosas.

use crate::comandos::Comando;

/// Datos de release que se muestran en Help → About.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const NOMBRE_PRODUCTO: &str = "OpenDialogue";
pub const REPOSITORIO: &str = "https://github.com/Mignite/OpenDialogue";
pub const LICENCIA: &str = "MIT";

/// Días completos entre la modificación de un reciente y ahora.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FechaRelativa {
    pub dias: u64,
    pub horas: u64,
}

/// Idioma de la interfaz. Por defecto, inglés: el producto es global.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Idioma {
    Es,
    #[default]
    En,
}

impl Idioma {
    pub fn textos(self) -> &'static Textos {
        match self {
            Idioma::Es => &ES,
            Idioma::En => &EN,
        }
    }
}

/// Todas las frases de la interfaz. Los plurales van en métodos.
pub struct Textos {
    /// Discriminador para los métodos con `match` por tabla.
    pub es: bool,
    pub inicio_titulo: &'static str,
    pub inicio_subtitulo: &'static str,
    pub abrir_video: &'static str,
    pub abrir_proyecto: &'static str,
    pub recientes: &'static str,
    pub texto_vacio_recientes: &'static str,
    pub guardado: &'static str,
    pub sin_guardar: &'static str,
    pub seccion_archivo: &'static str,
    pub seccion_importar: &'static str,
    pub seccion_edicion: &'static str,
    pub seccion_ver: &'static str,
    pub seccion_exportar: &'static str,
    pub seccion_estilos: &'static str,
    pub seccion_ayuda: &'static str,
    pub confirmar_importar_titulo: &'static str,
    pub confirmar_importar: &'static str,
    pub nombre: &'static str,
    pub tecla: &'static str,
    pub color_identidad: &'static str,
    pub color_subtitulo: &'static str,
    pub agregar_hablante: &'static str,
    pub quitar_de_la_seleccion: &'static str,
    pub borrar_hablante: &'static str,
    pub ajustes: &'static str,
    pub pestana_atajos: &'static str,
    pub pestana_idioma: &'static str,
    pub pestana_editor: &'static str,
    /// Ajustes de CPS: marcar/avisar y límite.
    pub cps_avisar: &'static str,
    pub cps_limite: &'static str,
    pub cambiar: &'static str,
    pub intercambiar: &'static str,
    pub cancelar: &'static str,
    pub restablecer: &'static str,
    pub buscar: &'static str,
    pub pulsa_una_tecla: &'static str,
    pub arrastrar_video: &'static str,
    pub mas_recientes: &'static str,
    pub orden_nombre: &'static str,
    pub orden_lineas: &'static str,
    pub abrir_otro: &'static str,
    pub inicio: &'static str,
    pub tab_subtitulos: &'static str,
    pub tab_hablantes: &'static str,
    pub tab_estilos: &'static str,
    pub aplicar: &'static str,
    pub sin_hablante: &'static str,
    pub entrada: &'static str,
    pub salida: &'static str,
    pub sin_seleccion: &'static str,
    pub linea_eliminada: &'static str,
    pub ver_todos: &'static str,
    pub editar: &'static str,
    pub timeline: &'static str,
    pub seguir: &'static str,
    pub pista_sin_hablantes: &'static str,
    pub mostrar_vacios: &'static str,
    pub abrir: &'static str,
    pub mostrar_en_carpeta: &'static str,
    pub quitar_de_recientes: &'static str,
    pub drop_titulo: &'static str,
    pub drop_subtitulo: &'static str,
    pub drop_activo: &'static str,
    pub buscar_subtitulos: &'static str,
    pub anadir_linea: &'static str,
    pub importar_subtitulos: &'static str,
    pub exportar_subtitulos: &'static str,
    pub seleccionar_todas: &'static str,
    pub divisor: &'static str,
    pub unir_siguiente: &'static str,
    pub aplicar_a_seleccion: &'static str,
    pub nuevo_preset: &'static str,
    pub duplicar: &'static str,
    pub renombrar: &'static str,
    pub mas_acciones: &'static str,
    pub guardar_preset_biblioteca: &'static str,
    pub guardar_hablante_biblioteca: &'static str,
    pub actualizar_biblioteca: &'static str,
    pub sobrescribir_plantilla: &'static str,
    pub escuchar_solo: &'static str,
    pub sin_asignar: &'static str,
    /// Filtro de la lista: solo líneas por encima de `CPS_MAXIMO`.
    pub cps_alto: &'static str,
    /// Título de cabecera cuando el proyecto aún no tiene `.cdp` guardado.
    pub proyecto_sin_nombre: &'static str,
    pub biblioteca: &'static str,
    pub sets_hablantes: &'static str,
    pub buscar_biblioteca: &'static str,
    pub todos_demas: &'static str,
    pub aplicar_plantilla: &'static str,
    pub eliminar_plantilla: &'static str,
    pub desde_biblioteca: &'static str,
    pub estilo_desde_biblioteca: &'static str,
    pub mostrar_vacios_toggle: &'static str,
    pub suelta_subtitulos: &'static str,
    pub encontrar_subtitulo: &'static str,
    pub fuente: &'static str,
    pub tamano: &'static str,
    pub color: &'static str,
    pub contorno: &'static str,
    pub sombra: &'static str,
    pub fondo: &'static str,
    pub posicion: &'static str,
    pub negrita: &'static str,
    pub cursiva: &'static str,
    pub mayusculas: &'static str,
    pub estilo: &'static str,
    pub fuente_no_encontrada: &'static str,
    pub margen_v: &'static str,
    pub buscar_fuente: &'static str,
    pub preset_eliminado: &'static str,
    pub sin_subtitulos: &'static str,
    pub importar_archivo: &'static str,
    // Fundación: claves compartidas por las áreas A–E.
    pub tiempo: &'static str,
    pub pista_audio: &'static str,
    pub sin_estilo: &'static str,
    pub fit_all: &'static str,
    pub hide_empty_tracks: &'static str,
    pub collapse_track: &'static str,
    pub restore: &'static str,
    pub discard: &'static str,
    pub video_not_found: &'static str,
    pub locate_video: &'static str,
    pub sin_atajo: &'static str,
    pub preview_texto: &'static str,
    pub variante_no_disponible: &'static str,
    pub minimizar: &'static str,
    pub maximizar: &'static str,
    pub cerrar_ventana: &'static str,
    pub arrastrar_ventana: &'static str,
    pub atajo_abrir_proyecto: &'static str,
    pub inicio_transporte: &'static str,
    pub cuadro_anterior: &'static str,
    pub cuadro_siguiente: &'static str,
    pub fin_transporte: &'static str,
    pub volumen: &'static str,
    pub sin_audio: &'static str,
    pub silenciar: &'static str,
    pub activar_sonido: &'static str,
    // About (Help) y estados de error/vacío. La acción que acompaña a cada
    // mensaje vive en la vista que lo muestra; aquí está solo la frase.
    pub about: &'static str,
    pub about_version: &'static str,
    pub about_licencia: &'static str,
    pub about_creditos: &'static str,
    pub error_importar: &'static str,
    pub error_proyecto_corrupto: &'static str,
    pub error_sin_permisos: &'static str,
    pub error_sin_lineas: &'static str,
    pub accion_elegir_otro: &'static str,
    // Mensajes de estado y errores del editor (`editor_app` no recibe la
    // tabla al actualizar: guarda el idioma y compone con estas plantillas;
    // los huecos van como `{nombre}` y se rellenan con `plantilla`).
    pub msg_biblioteca_bloqueada: &'static str,
    pub msg_biblioteca_bloqueada_escritura: &'static str,
    pub msg_guardar_biblioteca_error: &'static str,
    pub msg_sin_hablante_tecla: &'static str,
    pub msg_un_solo_subtitulo: &'static str,
    pub msg_ayuda_atajos: &'static str,
    pub msg_menu_inicio: &'static str,
    pub msg_srt_ilegible: &'static str,
    /// Resumen al importar un SRT diarizado: {lineas} y {asignados}.
    pub msg_diarizado_importado: &'static str,
    /// Resumen al importar autosubs (SRT + TXT de turnos): {lineas} y {asignados}.
    pub msg_autosubs_importados: &'static str,
    pub msg_srt_vacio: &'static str,
    pub msg_txt_ilegible: &'static str,
    pub msg_subtitulos_ilegible: &'static str,
    pub msg_subtitulos_error: &'static str,
    pub msg_archivo_vacio: &'static str,
    pub msg_recientes_error: &'static str,
    pub msg_guardar_proyecto_error: &'static str,
    pub msg_exportar_json_ok: &'static str,
    pub msg_exportar_json_error: &'static str,
    pub msg_exportar_ass_ok: &'static str,
    pub msg_exportar_ass_error: &'static str,
    pub msg_abrir_proyecto_error: &'static str,
    pub msg_abrir_video_error: &'static str,
    pub msg_waveform_error: &'static str,
    pub msg_abrir_proyecto_ilegible: &'static str,
    pub msg_sin_subtitulos_exportar: &'static str,
    pub msg_tecla_en_uso: &'static str,
    pub msg_plantilla_guardada: &'static str,
    pub msg_plantilla_actualizada: &'static str,
    pub msg_speaker_guardado: &'static str,
    pub msg_plantilla_eliminada: &'static str,
    pub msg_plantilla_sobrescrita: &'static str,
    pub msg_biblioteca_ilegible: &'static str,
    pub msg_biblioteca_version: &'static str,
    pub msg_biblioteca_importada: &'static str,
    pub msg_estilo_copiado_asignado: &'static str,
    pub msg_estilo_copiado: &'static str,
    pub msg_speaker_anadido: &'static str,
    pub msg_set_anadido: &'static str,
    pub msg_plantilla_renombrada: &'static str,
    pub msg_exportados_srt_cero: &'static str,
    pub msg_exportados_srt: &'static str,
    pub msg_exportados_sin_hablante: &'static str,
    pub msg_exportados_solapes: &'static str,
    pub msg_importado_ass: &'static str,
    pub msg_importado_srt: &'static str,
    pub msg_biblioteca_exportada_ok: &'static str,
    pub msg_biblioteca_exportada_error: &'static str,
    pub confirmar_sobrescribir_titulo: &'static str,
    pub confirmar_sobrescribir_cuerpo: &'static str,
    pub confirmar_sobrescribir: &'static str,
    pub confirmar_eliminar_plantilla_titulo: &'static str,
    pub confirmar_eliminar_plantilla_cuerpo: &'static str,
    pub confirmar_eliminar_plantilla: &'static str,
    pub confirmar_eliminar_speaker_titulo: &'static str,
    pub confirmar_eliminar_speaker_cuerpo: &'static str,
    pub confirmar_eliminar_speaker: &'static str,
    pub confirmar_exportar_titulo: &'static str,
    pub confirmar_exportar_cuerpo: &'static str,
    pub confirmar_exportar: &'static str,
    pub cambios_sin_guardar_titulo: &'static str,
    pub cambios_cuerpo_abrir: &'static str,
    pub cambios_cuerpo_cerrar: &'static str,
    pub descartar_y_abrir: &'static str,
    pub cerrar_sin_guardar: &'static str,
    /// Botón de la confirmación de descarte: guardar el proyecto y cerrar.
    pub guardar_y_cerrar: &'static str,
}

pub const ES: Textos = Textos {
    es: true,
    inicio_titulo: "OpenDialogue",
    inicio_subtitulo: "Abre un video o continúa un proyecto guardado.",
    abrir_video: "Abrir video",
    abrir_proyecto: "Abrir proyecto",
    recientes: "Recientes",
    texto_vacio_recientes: "Todavía no hay proyectos. El primero aparece aquí al guardar.",
    guardado: "Guardado",
    sin_guardar: "Sin guardar",
    seccion_archivo: "Archivo",
    seccion_importar: "Importar",
    seccion_edicion: "Edición",
    seccion_ver: "Ver",
    seccion_exportar: "Exportar",
    seccion_estilos: "Presets",
    seccion_ayuda: "Ayuda",
    confirmar_importar_titulo: "Reemplazar subtítulos",
    confirmar_importar: "Reemplazar",
    nombre: "Nombre",
    tecla: "Tecla",
    color_identidad: "Color de identidad",
    color_subtitulo: "Color del subtítulo (preset)",
    agregar_hablante: "Agregar hablante",
    quitar_de_la_seleccion: "Quitar de la selección",
    borrar_hablante: "Borrar hablante",
    ajustes: "Ajustes",
    pestana_atajos: "Atajos",
    pestana_idioma: "Idioma",
    pestana_editor: "Editor",
    cps_avisar: "Avisar CPS alto",
    cps_limite: "Límite de CPS",
    cambiar: "Cambiar",
    intercambiar: "Intercambiar",
    cancelar: "Cancelar",
    restablecer: "Restablecer",
    buscar: "Buscar",
    pulsa_una_tecla: "Pulsa una tecla…",
    arrastrar_video: "Suelta aquí un MP4, MKV, MOV, AVI o WebM",
    mas_recientes: "Más recientes",
    orden_nombre: "Nombre",
    orden_lineas: "Líneas",
    abrir_otro: "Abrir otro proyecto",
    inicio: "Inicio",
    tab_subtitulos: "Subtítulos",
    tab_hablantes: "Hablantes",
    tab_estilos: "Presets",
    aplicar: "Aplicar",
    sin_hablante: "Sin hablante",
    entrada: "Entrada",
    salida: "Salida",
    sin_seleccion: "Selecciona una línea para editarla",
    linea_eliminada: "Línea eliminada",
    ver_todos: "Ver todos",
    editar: "Editar",
    timeline: "Línea de tiempo",
    seguir: "Seguir al playhead",
    pista_sin_hablantes: "Asigna un hablante para ver su pista",
    mostrar_vacios: "Mostrar vacíos",
    abrir: "Abrir",
    mostrar_en_carpeta: "Mostrar en carpeta",
    quitar_de_recientes: "Quitar de recientes",
    drop_titulo: "Suelta un video aquí",
    drop_subtitulo: "MP4, MKV, MOV, AVI o WebM",
    drop_activo: "Suelta para abrir",
    buscar_subtitulos: "Buscar texto o hablante",
    anadir_linea: "Añadir línea",
    importar_subtitulos: "Importar subtítulos…",
    exportar_subtitulos: "Exportar…",
    seleccionar_todas: "Seleccionar todas las líneas del hablante",
    divisor: "Dividir en el playhead",
    unir_siguiente: "Unir con la siguiente",
    aplicar_a_seleccion: "Aplicar a la selección",
    nuevo_preset: "Nuevo preset",
    duplicar: "Duplicar",
    renombrar: "Renombrar",
    mas_acciones: "Más acciones",
    guardar_preset_biblioteca: "Guardar preset en biblioteca",
    guardar_hablante_biblioteca: "Guardar speaker",
    actualizar_biblioteca: "Actualizar desde biblioteca",
    sobrescribir_plantilla: "Sobrescribir plantilla…",
    escuchar_solo: "Escuchar solo",
    sin_asignar: "Sin asignar",
    cps_alto: "CPS alto",
    proyecto_sin_nombre: "Sin nombre",
    biblioteca: "Biblioteca",
    sets_hablantes: "Sets de hablantes",
    buscar_biblioteca: "Buscar por nombre o fuente…",
    todos_demas: "Todos los demás",
    aplicar_plantilla: "Aplicar plantilla",
    eliminar_plantilla: "Eliminar plantilla",
    desde_biblioteca: "Desde biblioteca…",
    estilo_desde_biblioteca: "Estilo desde biblioteca",
    mostrar_vacios_toggle: "Mostrar vacíos",
    suelta_subtitulos: "Suelta para importar subtítulos",
    encontrar_subtitulo: "Se encontró {} · Importar",
    fuente: "Fuente",
    tamano: "Tamaño",
    color: "Color",
    contorno: "Contorno",
    sombra: "Sombra",
    fondo: "Fondo",
    posicion: "Posición",
    negrita: "Negrita",
    cursiva: "Cursiva",
    mayusculas: "Mayúsculas",
    estilo: "Estilo",
    fuente_no_encontrada: "Fuente no encontrada",
    margen_v: "Margen V",
    buscar_fuente: "Buscar fuente…",
    preset_eliminado: "Estilo eliminado",
    sin_subtitulos: "Aún no hay subtítulos",
    importar_archivo: "Importar archivo",
    tiempo: "Tiempo",
    pista_audio: "Audio",
    sin_estilo: "Estilo / Sin estilo",
    fit_all: "Ajustar todo",
    hide_empty_tracks: "Ocultar pistas vacías",
    collapse_track: "Contraer pista",
    restore: "Restaurar",
    discard: "Descartar",
    video_not_found: "Video no encontrado",
    locate_video: "Localizar video…",
    sin_atajo: "Sin atajo",
    preview_texto: "Vista previa",
    variante_no_disponible: "Variante no disponible",
    minimizar: "Minimizar",
    maximizar: "Maximizar",
    cerrar_ventana: "Cerrar ventana",
    arrastrar_ventana: "Arrastrar ventana",
    atajo_abrir_proyecto: "Ctrl+O",
    inicio_transporte: "Inicio",
    cuadro_anterior: "Cuadro anterior",
    cuadro_siguiente: "Cuadro siguiente",
    fin_transporte: "Fin",
    volumen: "Volumen",
    sin_audio: "Sin audio",
    silenciar: "Silenciar",
    activar_sonido: "Activar sonido",
    about: "Acerca de",
    about_version: "Versión",
    about_licencia: "Licencia MIT · Copyright (c) 2026 Migue Echeverri.",
    about_creditos: "Tipografías: Inter y JetBrains Mono (SIL OFL 1.1) · Iconos: Phosphor (MIT). Bibliotecas visibles: egui/eframe, wgpu, image, serde, rfd y fontdb (MIT o Apache-2.0); libmpv y libass bajo sus propias licencias.",
    error_importar: "No se pudo importar el archivo. Comprueba el formato y vuelve a intentarlo.",
    error_proyecto_corrupto: "No se pudo abrir el proyecto: el archivo está dañado o no es un .cdp válido.",
    error_sin_permisos: "No hay permisos de escritura. Elige otra carpeta o cambia los permisos.",
    error_sin_lineas: "El proyecto no tiene líneas. Importa subtítulos o añade una línea.",
    accion_elegir_otro: "Elegir otro archivo…",
    msg_biblioteca_bloqueada: "Biblioteca de otra versión: no se sobrescribirá. Haz una copia del archivo antes de reemplazarla.",
    msg_biblioteca_bloqueada_escritura: "Biblioteca bloqueada por versión incompatible: no se escribió el archivo.",
    msg_guardar_biblioteca_error: "No se pudo guardar en la biblioteca: {error}",
    msg_sin_hablante_tecla: "No hay hablante con la tecla {tecla}",
    msg_un_solo_subtitulo: "Selecciona un solo subtítulo para editar su texto",
    msg_ayuda_atajos: "Atajos: Space, ←/→, Alt+←/→, Shift+←/→, Ctrl+Shift+←/→, E, A, C, Delete, Ctrl+Z/Y/C/V, ?, +/−",
    msg_menu_inicio: "Usa el menú de inicio para abrir un proyecto",
    msg_srt_ilegible: "No se pudo leer el SRT",
    msg_diarizado_importado: "SRT diarizado importado: {lineas} subtítulos, {asignados} con hablante",
    msg_autosubs_importados: "Autosubs importados: {lineas} subtítulos, {asignados} con hablante",
    msg_srt_vacio: "El SRT no tiene subtítulos",
    msg_txt_ilegible: "No se pudo leer el TXT de turnos",
    msg_subtitulos_ilegible: "No se pudo leer el archivo de subtítulos",
    msg_subtitulos_error: "No se pudieron cargar los subtítulos: {error}",
    msg_archivo_vacio: "El archivo no tiene subtítulos",
    msg_recientes_error: "Proyecto guardado, pero no se pudo registrar en recientes: {error}",
    msg_guardar_proyecto_error: "No se pudo guardar el proyecto: {error}",
    msg_exportar_json_ok: "JSON exportado: {ruta}",
    msg_exportar_json_error: "No se pudo exportar el JSON: {error}",
    msg_exportar_ass_ok: "ASS exportado: {ruta}",
    msg_exportar_ass_error: "No se pudo exportar el .ass: {error}",
    msg_abrir_proyecto_error: "No se pudo abrir el proyecto: {error}",
    msg_abrir_video_error: "No se pudo abrir el video seleccionado.",
    msg_waveform_error: "No se pudo analizar la onda de audio.",
    msg_abrir_proyecto_ilegible: "No se pudo leer el proyecto: {error}",
    msg_sin_subtitulos_exportar: "No hay subtítulos para exportar.",
    msg_tecla_en_uso: "La tecla «{tecla}» ya la usa {nombre}",
    msg_plantilla_guardada: "«{nombre}» guardada en la biblioteca",
    msg_plantilla_actualizada: "«{nombre}» actualizada desde la biblioteca (rev {rev})",
    msg_speaker_guardado: "Speaker «{nombre}» guardado en la biblioteca",
    msg_plantilla_eliminada: "Plantilla eliminada de la biblioteca",
    msg_plantilla_sobrescrita: "Plantilla «{nombre}» sobrescrita (rev {rev})",
    msg_biblioteca_ilegible: "No se pudo leer la biblioteca: {error}",
    msg_biblioteca_version: "Biblioteca no compatible (versión {version})",
    msg_biblioteca_importada: "Biblioteca importada: {n} plantillas nuevas",
    msg_estilo_copiado_asignado: "Estilo «{nombre}» copiado y asignado a {speaker} (solo este proyecto)",
    msg_estilo_copiado: "Copia «{nombre}» añadida a este proyecto",
    msg_speaker_anadido: "Speaker «{nombre}» añadido desde la biblioteca (copia)",
    msg_set_anadido: "Set «{nombre}» añadido a este proyecto ({n} speakers, copias)",
    msg_plantilla_renombrada: "Plantilla renombrada a «{nombre}»",
    msg_exportados_srt_cero: "No se exportó ningún SRT: ningún caption tiene hablante.",
    msg_exportados_srt: "Exportados {n} SRT",
    msg_exportados_sin_hablante: "; {n} caption(s) sin hablante",
    msg_exportados_solapes: "; {n} solape(s) en solapes.txt",
    msg_importado_ass: "ASS importado: {n} subtítulos, {h} hablantes. Estilo «{nombre}» agregado",
    msg_importado_srt: "SRT importado: {n} subtítulos",
    msg_biblioteca_exportada_ok: "Biblioteca exportada: {ruta}",
    msg_biblioteca_exportada_error: "No se pudo exportar la biblioteca: {error}",
    confirmar_sobrescribir_titulo: "¿Sobrescribir la plantilla «{nombre}»?",
    confirmar_sobrescribir_cuerpo: "La rev {rev} de la biblioteca se reemplazará por la copia de este proyecto: «{nombre}». Los proyectos que ya la aplicaron no cambian (tienen su copia); solo afecta a aplicaciones futuras.",
    confirmar_sobrescribir: "Sobrescribir plantilla",
    confirmar_eliminar_plantilla_titulo: "¿Eliminar la plantilla «{nombre}»?",
    confirmar_eliminar_plantilla_cuerpo: "Se borra de la biblioteca. Los proyectos que ya la copiaron no cambian (tienen su copia).",
    confirmar_eliminar_plantilla: "Eliminar plantilla",
    confirmar_eliminar_speaker_titulo: "¿Eliminar a {nombre}?",
    confirmar_eliminar_speaker_cuerpo: "Tiene {n} líneas asignadas. Quedarán sin asignar.",
    confirmar_eliminar_speaker: "Eliminar speaker",
    confirmar_exportar_titulo: "Exportar con avisos",
    confirmar_exportar_cuerpo: "{sin} sin hablante · {vacias} vacías · {solapes} solapes · {cps} con CPS > {limite}. Se exportarán tal cual (sin hablante usa el estilo por defecto).",
    confirmar_exportar: "Exportar de todos modos",
    cambios_sin_guardar_titulo: "Cambios sin guardar",
    cambios_cuerpo_abrir: "Hay cambios sin guardar en este proyecto. Si abres otro, se guardará una copia de recuperación con estos cambios, pero el proyecto en disco seguirá como estaba. ¿Abrir de todos modos?",
    cambios_cuerpo_cerrar: "Hay cambios sin guardar. Se guardará una copia de recuperación, pero el proyecto en disco seguirá como estaba. ¿Cerrar de todos modos?",
    descartar_y_abrir: "Abrir sin guardar",
    cerrar_sin_guardar: "Cerrar sin guardar",
    guardar_y_cerrar: "Guardar y cerrar",
};

pub const EN: Textos = Textos {
    es: false,
    inicio_titulo: "OpenDialogue",
    inicio_subtitulo: "Open a video or continue a saved project.",
    abrir_video: "Open video",
    abrir_proyecto: "Open project",
    recientes: "Recent",
    texto_vacio_recientes: "No projects yet. The first one appears here when you save.",
    guardado: "Saved",
    sin_guardar: "Unsaved",
    seccion_archivo: "File",
    seccion_importar: "Import",
    seccion_edicion: "Edit",
    seccion_ver: "View",
    seccion_exportar: "Export",
    seccion_estilos: "Presets",
    seccion_ayuda: "Help",
    confirmar_importar_titulo: "Replace subtitles",
    confirmar_importar: "Replace",
    nombre: "Name",
    tecla: "Key",
    color_identidad: "Identity color",
    color_subtitulo: "Subtitle color (preset)",
    agregar_hablante: "Add speaker",
    quitar_de_la_seleccion: "Clear speaker of selection",
    borrar_hablante: "Delete speaker",
    ajustes: "Preferences",
    pestana_atajos: "Shortcuts",
    pestana_idioma: "Language",
    pestana_editor: "Editor",
    cps_avisar: "Warn on high CPS",
    cps_limite: "CPS limit",
    cambiar: "Change",
    intercambiar: "Swap",
    cancelar: "Cancel",
    restablecer: "Reset",
    buscar: "Search",
    pulsa_una_tecla: "Press a key…",
    arrastrar_video: "Drop an MP4, MKV, MOV, AVI or WebM here",
    mas_recientes: "Most recent",
    orden_nombre: "Name",
    orden_lineas: "Lines",
    abrir_otro: "Open another project",
    inicio: "Home",
    tab_subtitulos: "Subtitles",
    tab_hablantes: "Speakers",
    tab_estilos: "Presets",
    aplicar: "Apply",
    sin_hablante: "No speaker",
    entrada: "In",
    salida: "Out",
    sin_seleccion: "Select a line to edit it",
    linea_eliminada: "Line deleted",
    ver_todos: "See all",
    editar: "Edit",
    timeline: "Timeline",
    seguir: "Follow playhead",
    pista_sin_hablantes: "Assign a speaker to see their track",
    mostrar_vacios: "Show empty",
    abrir: "Open",
    mostrar_en_carpeta: "Show in folder",
    quitar_de_recientes: "Remove from recent",
    drop_titulo: "Drop a video here",
    drop_subtitulo: "MP4, MKV, MOV, AVI or WebM",
    drop_activo: "Drop to open",
    buscar_subtitulos: "Find text or speaker",
    anadir_linea: "Add line",
    importar_subtitulos: "Import subtitles…",
    exportar_subtitulos: "Export…",
    seleccionar_todas: "Select all lines from speaker",
    divisor: "Split at playhead",
    unir_siguiente: "Join with next",
    aplicar_a_seleccion: "Apply to selection",
    nuevo_preset: "New preset",
    duplicar: "Duplicate",
    renombrar: "Rename",
    mas_acciones: "More actions",
    guardar_preset_biblioteca: "Save preset to library",
    guardar_hablante_biblioteca: "Save speaker",
    actualizar_biblioteca: "Update from library",
    sobrescribir_plantilla: "Overwrite template…",
    escuchar_solo: "Solo",
    sin_asignar: "Unassigned",
    cps_alto: "High CPS",
    proyecto_sin_nombre: "Unnamed",
    biblioteca: "Library",
    sets_hablantes: "Speaker sets",
    buscar_biblioteca: "Search by name or font…",
    todos_demas: "Everything else",
    aplicar_plantilla: "Apply template",
    eliminar_plantilla: "Delete template",
    desde_biblioteca: "From library…",
    estilo_desde_biblioteca: "Style from library",
    mostrar_vacios_toggle: "Show empty",
    suelta_subtitulos: "Drop to import subtitles",
    encontrar_subtitulo: "Found {} · Import",
    fuente: "Font",
    tamano: "Size",
    color: "Color",
    contorno: "Outline",
    sombra: "Shadow",
    fondo: "Background",
    posicion: "Position",
    negrita: "Bold",
    cursiva: "Italic",
    mayusculas: "Uppercase",
    estilo: "Style",
    fuente_no_encontrada: "Font not found",
    margen_v: "Margin V",
    buscar_fuente: "Search font…",
    preset_eliminado: "Style deleted",
    sin_subtitulos: "No subtitles yet",
    importar_archivo: "Import file",
    tiempo: "Time",
    pista_audio: "Audio",
    sin_estilo: "Style / No style",
    fit_all: "Fit all",
    hide_empty_tracks: "Hide empty tracks",
    collapse_track: "Collapse track",
    restore: "Restore",
    discard: "Discard",
    video_not_found: "Video not found",
    locate_video: "Locate video…",
    sin_atajo: "None",
    preview_texto: "Preview",
    variante_no_disponible: "Variant not available",
    minimizar: "Minimize",
    maximizar: "Maximize",
    cerrar_ventana: "Close window",
    arrastrar_ventana: "Drag window",
    atajo_abrir_proyecto: "Ctrl+O",
    inicio_transporte: "Start",
    cuadro_anterior: "Previous frame",
    cuadro_siguiente: "Next frame",
    fin_transporte: "End",
    volumen: "Volume",
    sin_audio: "No audio",
    silenciar: "Mute",
    activar_sonido: "Unmute",
    about: "About",
    about_version: "Version",
    about_licencia: "MIT license · Copyright (c) 2026 Migue Echeverri.",
    about_creditos: "Fonts: Inter and JetBrains Mono (SIL OFL 1.1) · Icons: Phosphor (MIT). Visible libraries: egui/eframe, wgpu, image, serde, rfd and fontdb (MIT or Apache-2.0); libmpv and libass under their own licenses.",
    error_importar: "Could not import the file. Check the format and try again.",
    error_proyecto_corrupto: "Could not open the project: the file is damaged or is not a valid .cdp.",
    error_sin_permisos: "No write permission. Choose another folder or change its permissions.",
    error_sin_lineas: "The project has no lines. Import subtitles or add a line.",
    accion_elegir_otro: "Choose another file…",
    msg_biblioteca_bloqueada: "Library from another version: it will not be overwritten. Make a copy of the file before replacing it.",
    msg_biblioteca_bloqueada_escritura: "Library blocked by incompatible version: the file was not written.",
    msg_guardar_biblioteca_error: "Could not save to the library: {error}",
    msg_sin_hablante_tecla: "No speaker with key {tecla}",
    msg_un_solo_subtitulo: "Select a single subtitle to edit its text",
    msg_ayuda_atajos: "Shortcuts: Space, ←/→, Alt+←/→, Shift+←/→, Ctrl+Shift+←/→, E, A, C, Delete, Ctrl+Z/Y/C/V, ?, +/−",
    msg_menu_inicio: "Use the start screen to open a project",
    msg_srt_ilegible: "Could not read the SRT",
    msg_diarizado_importado: "Diarized SRT imported: {lineas} subtitles, {asignados} with speaker",
    msg_autosubs_importados: "Autosubs imported: {lineas} subtitles, {asignados} with speaker",
    msg_srt_vacio: "The SRT has no subtitles",
    msg_txt_ilegible: "Could not read the turns TXT",
    msg_subtitulos_ilegible: "Could not read the subtitle file",
    msg_subtitulos_error: "Could not load the subtitles: {error}",
    msg_archivo_vacio: "The file has no subtitles",
    msg_recientes_error: "Project saved, but could not register it in recents: {error}",
    msg_guardar_proyecto_error: "Could not save the project: {error}",
    msg_exportar_json_ok: "JSON exported: {ruta}",
    msg_exportar_json_error: "Could not export the JSON: {error}",
    msg_exportar_ass_ok: "ASS exported: {ruta}",
    msg_exportar_ass_error: "Could not export the .ass: {error}",
    msg_abrir_proyecto_error: "Could not open the project: {error}",
    msg_abrir_video_error: "Could not open the selected video.",
    msg_waveform_error: "Could not analyze the audio waveform.",
    msg_abrir_proyecto_ilegible: "Could not read the project: {error}",
    msg_sin_subtitulos_exportar: "There are no subtitles to export.",
    msg_tecla_en_uso: "Key «{tecla}» is already used by {nombre}",
    msg_plantilla_guardada: "«{nombre}» saved to the library",
    msg_plantilla_actualizada: "«{nombre}» updated from the library (rev {rev})",
    msg_speaker_guardado: "Speaker «{nombre}» saved to the library",
    msg_plantilla_eliminada: "Template deleted from the library",
    msg_plantilla_sobrescrita: "Template «{nombre}» overwritten (rev {rev})",
    msg_biblioteca_ilegible: "Could not read the library: {error}",
    msg_biblioteca_version: "Incompatible library (version {version})",
    msg_biblioteca_importada: "Library imported: {n} new templates",
    msg_estilo_copiado_asignado: "Style «{nombre}» copied and assigned to {speaker} (this project only)",
    msg_estilo_copiado: "Copy «{nombre}» added to this project",
    msg_speaker_anadido: "Speaker «{nombre}» added from the library (copy)",
    msg_set_anadido: "Set «{nombre}» added to this project ({n} speakers, copies)",
    msg_plantilla_renombrada: "Template renamed to «{nombre}»",
    msg_exportados_srt_cero: "No SRT exported: no caption has a speaker.",
    msg_exportados_srt: "Exported {n} SRT",
    msg_exportados_sin_hablante: "; {n} caption(s) without speaker",
    msg_exportados_solapes: "; {n} overlap(s) in solapes.txt",
    msg_importado_ass: "ASS imported: {n} subtitles, {h} speakers. Style «{nombre}» added",
    msg_importado_srt: "SRT imported: {n} subtitles",
    msg_biblioteca_exportada_ok: "Library exported: {ruta}",
    msg_biblioteca_exportada_error: "Could not export the library: {error}",
    confirmar_sobrescribir_titulo: "Overwrite the template «{nombre}»?",
    confirmar_sobrescribir_cuerpo: "Library rev {rev} will be replaced by this project's copy: «{nombre}». Projects that already applied it do not change (they have their copy); only future applications are affected.",
    confirmar_sobrescribir: "Overwrite template",
    confirmar_eliminar_plantilla_titulo: "Delete the template «{nombre}»?",
    confirmar_eliminar_plantilla_cuerpo: "It will be removed from the library. Projects that already copied it do not change (they have their copy).",
    confirmar_eliminar_plantilla: "Delete template",
    confirmar_eliminar_speaker_titulo: "Delete {nombre}?",
    confirmar_eliminar_speaker_cuerpo: "It has {n} assigned lines. They will become unassigned.",
    confirmar_eliminar_speaker: "Delete speaker",
    confirmar_exportar_titulo: "Export with warnings",
    confirmar_exportar_cuerpo: "{sin} without speaker · {vacias} empty · {solapes} overlaps · {cps} with CPS > {limite}. They will be exported as-is (lines without speaker use the default style).",
    confirmar_exportar: "Export anyway",
    cambios_sin_guardar_titulo: "Unsaved changes",
    cambios_cuerpo_abrir: "This project has unsaved changes. If you open another one, a recovery copy with these changes will be saved, but the project on disk will stay as it was. Open anyway?",
    cambios_cuerpo_cerrar: "There are unsaved changes. A recovery copy will be saved, but the project on disk will stay as it was. Close anyway?",
    descartar_y_abrir: "Open without saving",
    cerrar_sin_guardar: "Close without saving",
    guardar_y_cerrar: "Save and close",
};

impl Textos {
    /// Rellena una plantilla `{nombre}` de `msg_*`/`confirmar_*` sin depender
    /// de que el literal sea el formato: el llamante pasa los huecos por nombre.
    pub fn plantilla(&self, plantilla: &str, valores: &[(&str, String)]) -> String {
        let mut texto = plantilla.to_owned();
        for (nombre, valor) in valores {
            texto = texto.replace(&format!("{{{nombre}}}"), valor);
        }
        texto
    }

    /// Etiqueta de un comando, para menús y tooltips.
    pub fn comando(&self, comando: Comando) -> &'static str {
        if self.es {
            Self::comando_es(comando)
        } else {
            Self::comando_en(comando)
        }
    }

    fn comando_es(comando: Comando) -> &'static str {
        match comando {
            Comando::NuevoProyecto => "Nuevo proyecto",
            Comando::VolverAlInicio => "Volver al menú",
            Comando::CerrarApp => "Cerrar aplicación",
            Comando::AbrirProyecto => "Abrir proyecto",
            Comando::AbrirVideo => "Abrir video",
            Comando::Guardar => "Guardar",
            Comando::GuardarComo => "Guardar como…",
            Comando::CargarSrt => "Importar SRT…",
            Comando::CargarAss => "Importar ASS…",
            Comando::ImportarAutosubs => "Importar auto-subs…",
            Comando::ImportarDiarizado => "Importar SRT diarizado…",
            Comando::ExportarSrt => "Exportar SRT",
            Comando::ExportarJson => "Exportar JSON",
            Comando::ExportarAss => "Exportar ASS",
            Comando::Estilos => "Presets",
            Comando::AbrirBiblioteca => "Biblioteca…",
            Comando::RegenerarWaveform => "Regenerar onda de audio",
            Comando::ImportarBiblioteca => "Importar biblioteca…",
            Comando::ExportarBiblioteca => "Exportar biblioteca…",
            Comando::ReproducirPausa => "Reproducir o pausar",
            Comando::CaptionAnterior => "Subtítulo anterior",
            Comando::CaptionSiguiente => "Subtítulo siguiente",
            Comando::RetrocederFino => "Retroceder un cuadro",
            Comando::AvanzarFino => "Avanzar un cuadro",
            Comando::Retroceder => "Retroceder",
            Comando::Avanzar => "Avanzar",
            Comando::NudgeIzquierda => "Mover al inicio",
            Comando::NudgeDerecha => "Mover al final",
            Comando::EditarTexto => "Editar texto",
            Comando::SimultaneoArriba => "Subir simultáneo",
            Comando::SimultaneoAbajo => "Bajar simultáneo",
            Comando::AgregarFragmento => "Agregar fragmento",
            Comando::Eliminar => "Eliminar",
            Comando::Deshacer => "Deshacer",
            Comando::Rehacer => "Rehacer",
            Comando::Copiar => "Copiar",
            Comando::Pegar => "Pegar",
            Comando::Dividir => "Dividir en el playhead",
            Comando::Unir => "Unir con la siguiente",
            Comando::Entrada => "Fijar entrada",
            Comando::Salida => "Fijar salida",
            Comando::AlternarSnap => "Ajustar al imán",
            Comando::Buscar => "Buscar",
            Comando::SoltarSeleccion => "Soltar selección",
            Comando::Ayuda => "Atajos de teclado",
            Comando::AcercaDe => "Acerca de",
            Comando::VelocidadMas => "Aumentar velocidad",
            Comando::VelocidadMenos => "Reducir velocidad",
            Comando::Hablante(_) => "Hablante",
            Comando::PanelSubtitulos => "Panel de subtítulos",
            Comando::PanelHablantes => "Panel de hablantes",
            Comando::PanelEstilos => "Panel de presets",
            Comando::Ajustes => "Ajustes",
        }
    }

    pub fn lineas(&self, n: usize) -> String {
        if self.es {
            if n == 1 {
                "1 línea".into()
            } else {
                format!("{n} líneas")
            }
        } else if n == 1 {
            "1 line".into()
        } else {
            format!("{n} lines")
        }
    }

    /// Etiqueta del botón que aplica el preset a las líneas seleccionadas.
    pub fn aplicar_a_lineas(&self, n: usize) -> String {
        if self.es {
            if n == 1 {
                "Aplicar a 1 línea seleccionada".into()
            } else {
                format!("Aplicar a {n} líneas seleccionadas")
            }
        } else if n == 1 {
            "Apply to 1 selected line".into()
        } else {
            format!("Apply to {n} selected lines")
        }
    }

    pub fn hablantes(&self, n: usize) -> String {
        if self.es {
            if n == 1 {
                "1 hablante".into()
            } else {
                format!("{n} hablantes")
            }
        } else if n == 1 {
            "1 speaker".into()
        } else {
            format!("{n} speakers")
        }
    }

    /// Aviso del modal de importación: cuántos subtítulos hay y que el import
    /// los reemplaza todos. `Ctrl+Z` lo deshace, así que se dice.
    pub fn confirmar_reemplazo(&self, actuales: usize) -> String {
        let sustantivo = if self.es {
            if actuales == 1 {
                "subtítulo"
            } else {
                "subtítulos"
            }
        } else if actuales == 1 {
            "subtitle"
        } else {
            "subtitles"
        };
        if self.es {
            format!(
                "El proyecto ya tiene {actuales} {sustantivo}. Importar reemplaza todos los subtítulos actuales; puedes deshacerlo con Ctrl+Z."
            )
        } else {
            format!(
                "The project already has {actuales} {sustantivo}. Importing replaces every current subtitle; you can undo it with Ctrl+Z."
            )
        }
    }

    pub fn fecha(&self, fecha: &FechaRelativa) -> String {
        let n = fecha.dias;
        if self.es {
            if n == 0 && fecha.horas > 0 {
                format!("hace {} h", fecha.horas)
            } else {
                match n {
                    0 => "hoy".into(),
                    1 => "ayer".into(),
                    n if n < 7 => format!("hace {n} días"),
                    n => {
                        let semanas = n / 7;
                        if semanas == 1 {
                            "hace 1 semana".into()
                        } else {
                            format!("hace {semanas} semanas")
                        }
                    }
                }
            }
        } else if n == 0 && fecha.horas > 0 {
            format!("{} h ago", fecha.horas)
        } else {
            match n {
                0 => "today".into(),
                1 => "yesterday".into(),
                n if n < 7 => format!("{n} days ago"),
                n => {
                    let semanas = n / 7;
                    if semanas == 1 {
                        "last week".into()
                    } else {
                        format!("{semanas} weeks ago")
                    }
                }
            }
        }
    }

    /// Contador de solapes, con singular y plural en los dos idiomas.
    pub fn solapes(&self, n: usize) -> String {
        if self.es {
            if n == 1 {
                "1 solape".into()
            } else {
                format!("{n} solapes")
            }
        } else if n == 1 {
            "1 overlap".into()
        } else {
            format!("{n} overlaps")
        }
    }

    /// Aviso de recuperación reconstruido en la capa app: el texto del core es
    /// español fijo y no se puede traducir allí. `fecha` ya viene formateada y
    /// `lineas` es `recovery.proyecto.captions.len()`.
    pub fn fecha_recuperacion(&self, fecha: &str, lineas: usize) -> String {
        let subtitulos = if self.es {
            if lineas == 1 {
                "subtítulo"
            } else {
                "subtítulos"
            }
        } else if lineas == 1 {
            "subtitle"
        } else {
            "subtitles"
        };
        if self.es {
            format!("Copia automática de {fecha} · {lineas} {subtitulos}")
        } else {
            format!("Autosaved {fecha} · {lineas} {subtitulos}")
        }
    }
}

impl Textos {
    /// Tabla inglesa, exhaustiva e independiente de la española.
    fn comando_en(comando: Comando) -> &'static str {
        match comando {
            Comando::NuevoProyecto => "New project",
            Comando::VolverAlInicio => "Back to menu",
            Comando::CerrarApp => "Close application",
            Comando::AbrirProyecto => "Open project",
            Comando::AbrirVideo => "Open video",
            Comando::Guardar => "Save",
            Comando::GuardarComo => "Save as…",
            Comando::CargarSrt => "Import SRT…",
            Comando::CargarAss => "Import ASS…",
            Comando::ImportarAutosubs => "Import auto-subs…",
            Comando::ImportarDiarizado => "Import diarized SRT…",
            Comando::ExportarSrt => "Export SRT",
            Comando::ExportarJson => "Export JSON",
            Comando::ExportarAss => "Export ASS",
            Comando::Estilos => "Presets",
            Comando::AbrirBiblioteca => "Library…",
            Comando::RegenerarWaveform => "Regenerate audio waveform",
            Comando::ImportarBiblioteca => "Import library…",
            Comando::ExportarBiblioteca => "Export library…",
            Comando::ReproducirPausa => "Play or pause",
            Comando::CaptionAnterior => "Previous subtitle",
            Comando::CaptionSiguiente => "Next subtitle",
            Comando::RetrocederFino => "Step back one frame",
            Comando::AvanzarFino => "Step forward one frame",
            Comando::Retroceder => "Rewind",
            Comando::Avanzar => "Fast forward",
            Comando::NudgeIzquierda => "Move to start",
            Comando::NudgeDerecha => "Move to end",
            Comando::EditarTexto => "Edit text",
            Comando::SimultaneoArriba => "Move overlap up",
            Comando::SimultaneoAbajo => "Move overlap down",
            Comando::AgregarFragmento => "Add fragment",
            Comando::Eliminar => "Delete",
            Comando::Deshacer => "Undo",
            Comando::Rehacer => "Redo",
            Comando::Copiar => "Copy",
            Comando::Pegar => "Paste",
            Comando::Dividir => "Split at playhead",
            Comando::Unir => "Join with next line",
            Comando::Entrada => "Set in point",
            Comando::Salida => "Set out point",
            Comando::AlternarSnap => "Toggle snapping",
            Comando::Buscar => "Find",
            Comando::SoltarSeleccion => "Clear selection",
            Comando::Ayuda => "Keyboard shortcuts",
            Comando::AcercaDe => "About",
            Comando::VelocidadMas => "Increase speed",
            Comando::VelocidadMenos => "Decrease speed",
            Comando::Hablante(_) => "Speaker",
            Comando::PanelSubtitulos => "Subtitles panel",
            Comando::PanelHablantes => "Speakers panel",
            Comando::PanelEstilos => "Presets panel",
            Comando::Ajustes => "Preferences",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn las_tablas_traen_las_claves_nuevas_y_los_plurales() {
        for tabla in [&ES, &EN] {
            assert_eq!(tabla.atajo_abrir_proyecto, "Ctrl+O");
            assert!(!tabla.sin_estilo.is_empty());
            assert!(!tabla.tiempo.is_empty());
            assert!(!tabla.pista_audio.is_empty());
            assert!(!tabla.proyecto_sin_nombre.is_empty());
            assert!(!tabla.guardar_y_cerrar.is_empty());
            assert!(tabla.solapes(1).starts_with('1'));
            assert!(tabla.fecha_recuperacion("hace 3 min", 2).contains("2"));
        }
        assert_eq!(ES.sin_estilo, "Estilo / Sin estilo");
        assert_eq!(EN.sin_estilo, "Style / No style");
        assert!(ES.solapes(2).contains("solapes"));
        assert!(EN.solapes(2).contains("overlaps"));
        assert!(ES.fecha_recuperacion("hace 3 min", 1).contains("subtítulo"));
        assert!(EN.fecha_recuperacion("3 min ago", 1).contains("subtitle"));
        for tabla in [&ES, &EN] {
            assert_eq!(tabla.comando(Comando::AcercaDe), tabla.about);
            assert!(tabla.about_creditos.contains("Phosphor"));
            assert!(!tabla.error_importar.is_empty());
            assert!(!tabla.error_proyecto_corrupto.is_empty());
            assert!(!tabla.error_sin_permisos.is_empty());
            assert!(!tabla.error_sin_lineas.is_empty());
        }
        assert_eq!(VERSION, "2.2.1");
        assert_eq!(NOMBRE_PRODUCTO, "OpenDialogue");
    }
}
