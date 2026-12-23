#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, Sender};
use std::time::Duration;

use rod_app::comandos::Comando;
use rod_app::dialogos::{self, RespuestaDialogo};
use rod_app::editor_app::{self, EditorApp, MensajeEditor};
use rod_app::inicio::{self, Aviso, EstadoInicio, MensajeInicio, Salida};
use rod_app::preferencias::Preferencias;
use rod_app::project_io::abrir_proyecto;
use rod_app::tarea::Tarea;
use rod_app::video::Gpu;
use rod_app::{recientes, recovery_io, ui};

/// Las dos pantallas. El editor solo existe cuando se abrió un video o un
/// proyecto: el arranque no construye mpv.
#[allow(clippy::large_enum_variant)] // el editor es grande por mpv y el preview
enum Pantalla {
    Inicio(EstadoInicio),
    Editor(Box<EditorApp>),
}

struct RustyDialogue {
    pantalla: Pantalla,
    tx_dialogos: Sender<RespuestaDialogo>,
    rx_dialogos: Receiver<RespuestaDialogo>,
    /// Formato real del framebuffer, tomado del `CreationContext`.
    formato: wgpu::TextureFormat,
    /// Un único pipeline de composición para toda la sesión.
    gpu: Arc<Mutex<Option<Gpu>>>,
    preferencias: Preferencias,
    ajustes: ui::ajustes::EstadoAjustes,
    toasts: ui::toast::Toasts,
    panel_atajos: ui::atajos::EstadoAtajos,
    acerca_de: ui::chrome::EstadoAcercaDe,
    /// Hay medidas de layout cambiadas sin escribir en preferencias.
    prefs_pendientes: bool,
    /// El editor confirmó el cierre (o no había cambios). Una vez puesto no
    /// se quita: el `Close` programático vuelve a entrar como petición en el
    /// siguiente frame y hay que dejarlo pasar, no interceptarlo otra vez
    /// (si no, la app no cierra nunca).
    cerrar_pendiente: bool,
}

/// Qué hacer con una petición de cierre en un frame. El `Close` programático
/// vuelve a entrar como `close_requested` al frame siguiente: una vez
/// confirmado, hay que dejarlo pasar siempre (`Cerrar`), no interceptarlo
/// otra vez o la ventana no cierra nunca.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DecisionCierre {
    Seguir,
    Cerrar,
    Interceptar,
}

fn decision_cierre(solicitado: bool, confirmado: bool) -> DecisionCierre {
    if confirmado {
        DecisionCierre::Cerrar
    } else if solicitado {
        DecisionCierre::Interceptar
    } else {
        DecisionCierre::Seguir
    }
}

/// Alt+F4 que llega como tecla en vez de `close_requested` (algunos
/// compositores lo entregan así): debe pasar por la misma confirmación que
/// la X, no cerrar a quemarropa ni ignorarse.
fn alt_f4_pulsado(eventos: &[egui::Event]) -> bool {
    eventos.iter().any(|evento| {
        matches!(
            evento,
            egui::Event::Key {
                key: egui::Key::F4,
                pressed: true,
                modifiers,
                ..
            } if modifiers.alt
        )
    })
}

/// Id del hablante cuyo keybind coincide con la tecla pulsada. El keybind es
/// dato del proyecto (puede ser «p», no solo un número), así que se resuelve
/// contra los hablantes abiertos y no contra el mapa de atajos fijo.
fn hablante_de_tecla(teclas: &[(String, String)], tecla: &str) -> Option<String> {
    teclas
        .iter()
        .find(|(asignada, _)| asignada.eq_ignore_ascii_case(tecla))
        .map(|(_, id)| id.clone())
}

/// Una sola definición de «hay un modal abierto»: si se añade un modal nuevo
/// se toca aquí, no en cada lista suelta. `hay_modal_egui` cubre los del
/// editor (confirmación, importación, biblioteca), que se dibujan con
/// `egui::Modal` y registran su capa; las tres capas propias se preguntan a su
/// estado.
fn hay_modal_abierto(hay_modal_egui: bool, ajustes: bool, atajos: bool, acerca_de: bool) -> bool {
    hay_modal_egui || ajustes || atajos || acerca_de
}

/// Abre lo que pide «Mostrar en carpeta». En Linux se abre la carpeta: pasar
/// el `.cdp` a `xdg-open` lo lanzaba con la app asociada en vez de enseñarlo.
fn ruta_mostrar_en_carpeta(ruta: &Path) -> PathBuf {
    #[cfg(target_os = "linux")]
    {
        ruta.parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| ruta.to_path_buf())
    }
    #[cfg(not(target_os = "linux"))]
    {
        ruta.to_path_buf()
    }
}

fn mostrar_en_carpeta(ruta: &Path) -> std::io::Result<()> {
    let objetivo = ruta_mostrar_en_carpeta(ruta);
    #[cfg(target_os = "windows")]
    let resultado = std::process::Command::new("explorer").arg(objetivo).spawn();
    #[cfg(target_os = "linux")]
    let resultado = std::process::Command::new("xdg-open").arg(objetivo).spawn();
    #[cfg(target_os = "macos")]
    let resultado = std::process::Command::new("open")
        .arg("-R")
        .arg(objetivo)
        .spawn();
    resultado.map(|_| ())
}

/// Errores que no se pueden contar por la interfaz (guardar preferencias,
/// lanzar el explorador): en release de Windows no hay consola, así que se
/// escriben a un log junto a la configuración. En el resto, a stderr.
fn registrar_error(contexto: &str, error: &dyn std::fmt::Display) {
    let mensaje = format!("{contexto}: {error}");
    #[cfg(all(target_os = "windows", not(debug_assertions)))]
    {
        use std::io::Write as _;
        let ruta = rod_app::rutas::archivo_config("errores.log");
        if let Some(carpeta) = ruta.parent() {
            let _ = std::fs::create_dir_all(carpeta);
        }
        if let Ok(mut archivo) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&ruta)
        {
            let _ = writeln!(archivo, "{mensaje}");
        }
    }
    #[cfg(not(all(target_os = "windows", not(debug_assertions))))]
    eprintln!("{mensaje}");
}

/// Un pánico en release de Windows (sin consola) deja de ser invisible: se
/// escribe al log antes de dejar morir el proceso. En el resto de casos el
/// hook por defecto ya informa y no se toca.
fn instalar_panic_hook() {
    #[cfg(all(target_os = "windows", not(debug_assertions)))]
    {
        let anterior = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |informacion| {
            let ubicacion = informacion
                .location()
                .map(|lugar| format!("{}:{}", lugar.file(), lugar.line()))
                .unwrap_or_else(|| "sin ubicación".to_owned());
            registrar_error("pánico", &format_args!("{informacion} ({ubicacion})"));
            anterior(informacion);
        }));
    }
}

fn nuevo() -> Pantalla {
    nuevo_con(&recientes::ruta_indice(), &recovery_io::ruta())
}

fn nuevo_con(ruta_indice: &Path, ruta_recovery: &Path) -> Pantalla {
    let ahora = recovery_io::ms_ahora();
    let rutas = recientes::leer_indice(ruta_indice);
    let total = rutas.len();
    let (visibles, validas): (Vec<_>, Vec<_>) = rutas
        .into_iter()
        .filter_map(|ruta| recientes::metadata(&ruta, ahora).map(|meta| (meta, ruta)))
        .unzip();
    if validas.len() != total {
        let _ = recientes::escribir_indice(ruta_indice, &validas);
    }
    let aviso = recovery_io::pendiente(ruta_recovery, ahora);
    Pantalla::Inicio(inicio::nuevo(visibles, aviso))
}

impl RustyDialogue {
    fn nuevo(formato: wgpu::TextureFormat) -> Self {
        Self::nuevo_en(
            formato,
            &recientes::ruta_indice(),
            &recovery_io::ruta(),
            Preferencias::cargar(),
        )
    }

    /// Constructor con las rutas inyectadas: los tests no deben leer ni
    /// reescribir los recientes/recovery/preferencias reales del usuario
    /// (`nuevo_con` poda entradas inválidas y reescribe el índice al arrancar).
    fn nuevo_en(
        formato: wgpu::TextureFormat,
        ruta_indice: &Path,
        ruta_recovery: &Path,
        preferencias: Preferencias,
    ) -> Self {
        let (tx_dialogos, rx_dialogos) = std::sync::mpsc::channel();
        Self {
            pantalla: nuevo_con(ruta_indice, ruta_recovery),
            tx_dialogos,
            rx_dialogos,
            formato,
            gpu: Arc::new(Mutex::new(None)),
            preferencias,
            ajustes: Default::default(),
            toasts: Default::default(),
            panel_atajos: Default::default(),
            acerca_de: Default::default(),
            prefs_pendientes: false,
            cerrar_pendiente: false,
        }
    }

    /// Guarda preferencias dejando rastro del error: un archivo de solo
    /// lectura no debe impedir usar la app, pero tampoco fallar en silencio.
    fn guardar_preferencias(&self) {
        if let Err(error) = self.preferencias.guardar() {
            registrar_error("guardar preferencias", &error);
        }
    }

    /// Ejecuta los efectos que el front-end solo describe.
    fn ejecutar_tarea(&mut self, tarea: Tarea) {
        let tx = &self.tx_dialogos;
        match tarea {
            Tarea::MostrarEnCarpeta(ruta) => {
                if let Err(error) = mostrar_en_carpeta(&ruta) {
                    registrar_error("mostrar en carpeta", &error);
                }
            }
            Tarea::DialogoVideo => dialogos::pedir_video(tx.clone()),
            Tarea::DialogoProyecto => dialogos::pedir_proyecto(tx.clone()),
            Tarea::DialogoCarpeta => dialogos::pedir_carpeta(tx.clone()),
            Tarea::DialogoGuardar => dialogos::pedir_guardar(tx.clone()),
            Tarea::AbrirVideoEditor => dialogos::pedir_video_editor(tx.clone()),
            Tarea::CargarSrt => dialogos::pedir_srt(tx.clone()),
            Tarea::CargarAss => dialogos::pedir_ass(tx.clone()),
            Tarea::GuardarJson => dialogos::pedir_json(self.nombre_export(), tx.clone()),
            Tarea::GuardarAss => dialogos::pedir_ass_guardar(self.nombre_export(), tx.clone()),
            Tarea::AbrirBibliotecaJson => dialogos::pedir_biblioteca_json(tx.clone()),
            Tarea::GuardarBibliotecaJson => dialogos::pedir_biblioteca_guardar(tx.clone()),
            Tarea::ImportarSrt => dialogos::pedir_autosubs_srt(tx.clone()),
            Tarea::ImportarDiarizado => dialogos::pedir_diarizado(tx.clone()),
            Tarea::ImportarTxt => dialogos::pedir_autosubs_txt(tx.clone()),
            Tarea::CerrarApp => {
                self.cerrar_pendiente = true;
            }
            Tarea::EnfocarTexto | Tarea::Ninguna => {}
        }
    }

    /// Nombre base para los diálogos de exportar: el del proyecto abierto o
    /// el genérico en el inicio.
    fn nombre_export(&self) -> String {
        match &self.pantalla {
            Pantalla::Editor(editor) => editor_app::nombre_export(editor),
            Pantalla::Inicio(_) => "subtitulos".to_owned(),
        }
    }

    fn abrir(&mut self, editor: Result<EditorApp, String>) -> bool {
        match editor {
            Ok(mut editor) => {
                editor.idioma = self.preferencias.idioma;
                editor.snap = self.preferencias.snap;
                editor.seguir = self.preferencias.seguir;
                editor.cps_limite = self.preferencias.cps_limite;
                editor.cps_avisos = self.preferencias.cps_avisos;
                editor.preset_seleccionado = self.preferencias.preset_abierto.clone();
                self.pantalla = Pantalla::Editor(Box::new(editor));
                true
            }
            Err(error) => {
                if let Pantalla::Inicio(estado) = &mut self.pantalla {
                    estado.mensaje = Some(error.into());
                }
                false
            }
        }
    }

    fn despachar_salida(&mut self, salida: Salida) {
        match salida {
            Salida::Video(ruta) => {
                let ruta = ruta.to_string_lossy().into_owned();
                self.abrir(EditorApp::desde_video(&ruta));
            }
            Salida::Proyecto(ruta) => {
                let editor = abrir_proyecto(&ruta)
                    .map_err(|error| error.to_string())
                    .and_then(|proyecto| {
                        EditorApp::desde_proyecto(
                            proyecto.clone(),
                            Some(ruta.clone()),
                            proyecto.playhead,
                        )
                    });
                // Abrir un proyecto también lo promueve al tope de recientes:
                // antes solo «Guardar» escribía el índice y la lista quedaba
                // clavada en lo último guardado.
                if self.abrir(editor) {
                    let _ = recientes::registrar(&recientes::ruta_indice(), &ruta);
                }
            }
            Salida::Recuperar => {
                let aviso = match &self.pantalla {
                    Pantalla::Inicio(estado) => estado.aviso.clone(),
                    Pantalla::Editor(_) => None,
                };
                if let Some(aviso) = aviso {
                    let recovery = aviso.recovery;
                    let ruta = if recovery.ruta_proyecto.is_empty() {
                        None
                    } else {
                        Some(PathBuf::from(&recovery.ruta_proyecto))
                    };
                    let posicion = recovery.proyecto.playhead;
                    if self.abrir(EditorApp::desde_proyecto(recovery.proyecto, ruta, posicion)) {
                        if let Pantalla::Inicio(estado) = &mut self.pantalla {
                            estado.aviso = None;
                        }
                        let _ = recovery_io::escribir(&recovery_io::ruta(), None);
                    }
                }
            }
            Salida::DescartarRecovery => {
                let _ = recovery_io::escribir(&recovery_io::ruta(), None);
            }
        }
    }

    fn responder(&mut self, respuesta: RespuestaDialogo) {
        use rod_app::editor_app::MensajeEditor as E;
        match &mut self.pantalla {
            Pantalla::Inicio(estado) => {
                let mensaje = match respuesta {
                    RespuestaDialogo::Video(ruta) => Some(MensajeInicio::DialogoVideo(ruta)),
                    RespuestaDialogo::Proyecto(ruta) => Some(MensajeInicio::DialogoProyecto(ruta)),
                    _ => None,
                };
                if let Some(mensaje) = mensaje {
                    let (tarea, salida) = inicio::update(estado, mensaje);
                    self.ejecutar_tarea(tarea);
                    if let Some(salida) = salida {
                        self.despachar_salida(salida);
                    }
                }
            }
            Pantalla::Editor(editor) => {
                let mensaje = match respuesta {
                    RespuestaDialogo::VideoEditor(ruta) => E::DialogoVideoEditor(ruta),
                    RespuestaDialogo::Proyecto(ruta) => E::DialogoProyecto(ruta),
                    RespuestaDialogo::Srt(ruta) => E::DialogoSubtitulos(ruta, false),
                    RespuestaDialogo::Ass(ruta) => E::DialogoSubtitulos(ruta, true),
                    RespuestaDialogo::AssGuardar(ruta) => E::DialogoAssExportar(ruta),
                    RespuestaDialogo::Guardar(ruta) => E::DialogoGuardarProyecto(ruta),
                    RespuestaDialogo::Carpeta(ruta) => E::DialogoCarpetaExportar(ruta),
                    RespuestaDialogo::Json(ruta) => E::DialogoJson(ruta),
                    RespuestaDialogo::BibliotecaJson(ruta) => E::DialogoBibliotecaImportar(ruta),
                    RespuestaDialogo::BibliotecaGuardar(ruta) => E::DialogoBibliotecaExportar(ruta),
                    RespuestaDialogo::Diarizado(ruta) => E::DialogoDiarizado(ruta),
                    RespuestaDialogo::AutosubsSrt(ruta) => E::DialogoAutosubsSrt(ruta),
                    RespuestaDialogo::AutosubsTxt(ruta) => E::DialogoAutosubsTxt(ruta),
                    RespuestaDialogo::Video(_) => return,
                };
                let tarea = editor_app::update(editor, mensaje);
                self.ejecutar_tarea(tarea);
            }
        }
    }

    fn aplicar_comando(&mut self, comando: Comando) {
        if comando == Comando::Ajustes {
            self.ajustes.abrir();
            return;
        }
        if comando == Comando::Ayuda {
            self.panel_atajos.abierto = true;
            return;
        }
        if comando == Comando::AcercaDe {
            self.acerca_de.abrir();
            return;
        }
        if comando == Comando::CerrarApp {
            let tarea = match &mut self.pantalla {
                Pantalla::Editor(editor) => {
                    Some(editor_app::update(editor, MensajeEditor::PedirCerrarApp))
                }
                // En el inicio no hay nada que confirmar: la X cierra.
                Pantalla::Inicio(_) => Some(Tarea::CerrarApp),
            };
            if let Some(tarea) = tarea {
                self.ejecutar_tarea(tarea);
            }
            return;
        }
        if comando == Comando::VolverAlInicio {
            if let Pantalla::Editor(editor) = &mut self.pantalla {
                editor_app::cerrar(editor);
            }
            // `nuevo()` vuelve a leer recientes y el recovery que acabamos de
            // escribir: el aviso para recuperar el trabajo aparece en el inicio.
            self.pantalla = nuevo();
            return;
        }
        match &mut self.pantalla {
            Pantalla::Inicio(estado) => {
                let mensaje = match comando {
                    Comando::NuevoProyecto | Comando::AbrirVideo => Some(MensajeInicio::AbrirVideo),
                    Comando::AbrirProyecto => Some(MensajeInicio::AbrirProyecto),
                    Comando::Ayuda => {
                        estado.mensaje = Some(Aviso::Texto(
                            self.preferencias
                                .idioma
                                .textos()
                                .msg_ayuda_atajos
                                .to_owned(),
                        ));
                        None
                    }
                    _ => None,
                };
                if let Some(mensaje) = mensaje {
                    let (tarea, salida) = inicio::update(estado, mensaje);
                    self.ejecutar_tarea(tarea);
                    if let Some(salida) = salida {
                        self.despachar_salida(salida);
                    }
                }
            }
            Pantalla::Editor(editor) => {
                let mensaje = match comando {
                    Comando::NuevoProyecto | Comando::AbrirVideo => MensajeEditor::AbrirVideo,
                    Comando::AbrirProyecto => MensajeEditor::AbrirProyecto,
                    Comando::Guardar => MensajeEditor::GuardarProyecto,
                    Comando::GuardarComo => MensajeEditor::GuardarProyectoComo,
                    _ => MensajeEditor::Comando(comando),
                };
                let tarea = editor_app::update(editor, mensaje);
                self.ejecutar_tarea(tarea);
            }
        }
        if comando == Comando::AlternarSnap
            && let Pantalla::Editor(editor) = &self.pantalla
        {
            self.preferencias.snap = editor.snap;
            self.guardar_preferencias();
        }
    }
}

impl eframe::App for RustyDialogue {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        match decision_cierre(
            ctx.input(|entrada| entrada.viewport().close_requested()),
            self.cerrar_pendiente,
        ) {
            // Confirmado (o sin cambios): se envía el cierre y no se vuelve
            // a interceptar la petición que el propio `Close` genera.
            DecisionCierre::Cerrar => {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                return;
            }
            DecisionCierre::Interceptar => {
                let tarea = match &mut self.pantalla {
                    Pantalla::Editor(editor) => {
                        Some(editor_app::update(editor, MensajeEditor::PedirCerrarApp))
                    }
                    Pantalla::Inicio(_) => None,
                };
                if let Some(tarea) = tarea {
                    ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                    self.ejecutar_tarea(tarea);
                } else {
                    return;
                }
            }
            DecisionCierre::Seguir => {}
        }
        // Alt+F4 como tecla: mismo camino que la X. Si el SO ya lo entregó
        // como close_requested, la rama de arriba lo acaba de interceptar.
        let alt_f4 = ctx.input(|entrada| {
            !entrada.viewport().close_requested() && alt_f4_pulsado(&entrada.events)
        });
        if alt_f4 {
            self.aplicar_comando(Comando::CerrarApp);
        }
        // Al minimizar, wgpu recibe una superficie de 0x0 y el renderizador
        // puede fallar. No pintamos ni pedimos frames mientras no haya área.
        let minimizado = ctx.input(|entrada| {
            entrada
                .viewport()
                .inner_rect
                .is_some_and(|rect| rect.width() <= 1.0 || rect.height() <= 1.0)
        });
        if minimizado {
            // La superficie wgpu desaparece al minimizar: soltar la pipeline
            // cacheada evita usar un formato/dispositivo inválidos al volver.
            if let Ok(mut gpu) = self.gpu.lock() {
                gpu.take();
            }
            return;
        }

        // Ventana sin marco: devolver los bordes al SO con WM_NCHITTEST.
        ui::borde::mostrar(ctx, frame);

        if let Pantalla::Editor(editor) = &mut self.pantalla {
            editor.idioma = self.preferencias.idioma;
            editor.cps_limite = self.preferencias.cps_limite;
            editor.cps_avisos = self.preferencias.cps_avisos;
        }

        // Respuestas de los diálogos que se abrieron en otro hilo.
        let pendientes: Vec<_> = self.rx_dialogos.try_iter().collect();
        for respuesta in pendientes {
            self.responder(respuesta);
        }

        // Un único registro de atajos para menú y teclado. Con un modal
        // abierto o editando una fila, la tecla va al widget, no al proyecto.
        // La capa modal de egui cubre los modales del editor que se dibujan
        // después (confirmación, importación, biblioteca).
        let capturando_teclado = hay_modal_abierto(
            ctx.memory(|memoria| memoria.top_modal_layer().is_some()),
            self.ajustes.abierto,
            self.panel_atajos.abierto,
            self.acerca_de.abierto,
        ) || matches!(&self.pantalla, Pantalla::Editor(editor) if editor.texto_inline_activo());
        // Cualquier campo de texto con foco consume las teclas desnudas: el
        // buscador de subtítulos, el nombre de un hablante o el hex de color
        // también reciben S/M/A/dígitos/Espacio si no se mira. El foco en un
        // botón, slider o combo no bloquea los atajos.
        let foco_en_texto = matches!(&self.pantalla, Pantalla::Editor(editor) if editor.texto.foco)
            || capturando_teclado
            || ctx.wants_keyboard_input();
        let atajos = &self.preferencias.atajos;
        // Keybind de hablante: dato del proyecto, así que se resuelve contra
        // los hablantes abiertos (un tecla puede ser «p», no solo 1-9).
        let teclas_hablante = match &self.pantalla {
            Pantalla::Editor(editor) => editor_app::teclas_de_hablante(editor),
            Pantalla::Inicio(_) => Vec::new(),
        };
        let (pulsaciones, hablantes_pulsados): (Vec<Comando>, Vec<String>) = if capturando_teclado {
            (Vec::new(), Vec::new())
        } else {
            ctx.input(|entrada| {
                let mut comandos = Vec::new();
                let mut hablantes = Vec::new();
                for evento in &entrada.events {
                    let egui::Event::Key {
                        key,
                        modifiers,
                        pressed: true,
                        ..
                    } = evento
                    else {
                        continue;
                    };
                    if let Some(comando) = atajos.comando_de(*key, *modifiers, foco_en_texto) {
                        comandos.push(comando);
                    } else if !foco_en_texto
                        && !modifiers.ctrl
                        && !modifiers.alt
                        && !modifiers.command
                        && let Some(id) = hablante_de_tecla(&teclas_hablante, key.name())
                    {
                        hablantes.push(id);
                    }
                }
                (comandos, hablantes)
            })
        };
        let hubo_pulsaciones = !pulsaciones.is_empty();
        for comando in pulsaciones {
            self.aplicar_comando(comando);
        }
        for id in hablantes_pulsados {
            let tarea = match &mut self.pantalla {
                Pantalla::Editor(editor) => {
                    editor_app::update(editor, MensajeEditor::AsignarHablante(Some(id)))
                }
                Pantalla::Inicio(_) => Tarea::Ninguna,
            };
            self.ejecutar_tarea(tarea);
        }
        if hubo_pulsaciones {
            // Igual que los mensajes de la UI: el comando cambió el estado
            // después de pintar y hace falta un frame más para verlo.
            ctx.request_repaint();
        }

        let soltados: Vec<PathBuf> = ctx.input(|entrada| {
            entrada
                .raw
                .dropped_files
                .iter()
                .filter_map(|archivo| archivo.path.clone())
                .collect()
        });
        for ruta in soltados {
            if matches!(self.pantalla, Pantalla::Inicio(_)) {
                let (tarea, salida) = match &mut self.pantalla {
                    Pantalla::Inicio(estado) => {
                        inicio::update(estado, MensajeInicio::ArchivoSoltado(ruta))
                    }
                    Pantalla::Editor(_) => (Tarea::Ninguna, None),
                };
                self.ejecutar_tarea(tarea);
                if let Some(salida) = salida {
                    self.despachar_salida(salida);
                }
            }
        }

        // mpv entrega frames por eventos: se sondea una vez por frame y se pide
        // repintado mientras haya video abierto.
        if let Pantalla::Editor(editor) = &mut self.pantalla {
            let tarea = editor_app::update(editor, MensajeEditor::Tick);
            self.ejecutar_tarea(tarea);
        }
        // Una sola lectura de `sucio` por frame: la usan la política de
        // repintado y la cabecera.
        let sucio_editor = match &self.pantalla {
            Pantalla::Editor(editor) => editor_app::sucio(editor),
            Pantalla::Inicio(_) => false,
        };
        let repintado = match &self.pantalla {
            // En pausa, mpv puede entregar el frame del seek en un frame
            // posterior: seguimos sondeando hasta que `frame_pendiente` se
            // limpia al renderizar.
            Pantalla::Editor(editor) if editor.frame_pendiente => Some(Duration::from_millis(100)),
            Pantalla::Editor(editor) => ui::repintado::politica(
                !editor_app::pausado(editor),
                sucio_editor,
                editor_app::buscando(editor),
                editor.scrubbing(),
                editor.rx_picos.is_some(),
                editor.rx_registro.is_some(),
            ),
            Pantalla::Inicio(_) => None,
        };
        match repintado {
            Some(Duration::ZERO) => ctx.request_repaint(),
            Some(delay) => ctx.request_repaint_after(delay),
            None => {}
        }

        let textos = self.preferencias.idioma.textos();
        let proyecto = match &self.pantalla {
            Pantalla::Editor(editor) => Some(editor_app::nombre_proyecto(
                editor,
                textos.proyecto_sin_nombre,
            )),
            Pantalla::Inicio(_) => None,
        };
        // Sin `.cdp` no hay nada guardado: la cabecera se pinta como sin
        // guardar aunque el proyecto no tenga cambios.
        let sucio = match &self.pantalla {
            Pantalla::Editor(editor) => !editor_app::guardado_con(editor, sucio_editor),
            Pantalla::Inicio(_) => false,
        };
        let sin_asignar = match &self.pantalla {
            Pantalla::Editor(editor) => editor_app::sin_asignar(editor),
            Pantalla::Inicio(_) => 0,
        };
        let comando_menu = ui::chrome::mostrar(
            ctx,
            textos,
            &self.preferencias.atajos,
            ui::chrome::EstadoCabecera {
                en_inicio: matches!(self.pantalla, Pantalla::Inicio(_)),
                proyecto,
                sucio,
                sin_asignar,
            },
        );
        if let Some(comando) = comando_menu {
            self.aplicar_comando(comando);
        }
        if ui::ajustes::mostrar(ctx, &mut self.preferencias, &mut self.ajustes) {
            self.guardar_preferencias();
        }

        let mut mensaje_inicio = None;
        let mut mensajes_editor = Vec::new();
        let formato = self.formato;
        let gpu = Arc::clone(&self.gpu);
        let textos = self.preferencias.idioma.textos();
        let atajos = &self.preferencias.atajos;
        let mut medidas = ui::editor::MedidasEditor::from(&self.preferencias);
        match &mut self.pantalla {
            Pantalla::Inicio(estado) => {
                egui::CentralPanel::default()
                    .frame(ui::tema::panel(ui::tema::FONDO))
                    .show(ctx, |ui| {
                        let textos = self.preferencias.idioma.textos();
                        let (mensaje, abrir_ajustes) =
                            ui::inicio::mostrar(ui, estado, textos, &mut self.preferencias);
                        mensaje_inicio = mensaje;
                        if abrir_ajustes {
                            self.ajustes.abrir();
                        }
                    });
            }
            Pantalla::Editor(editor) => {
                mensajes_editor =
                    ui::editor::show(ctx, editor, formato, gpu, textos, atajos, &mut medidas);
            }
        }
        if medidas != ui::editor::MedidasEditor::from(&self.preferencias) {
            self.preferencias.ancho_panel = medidas.ancho_panel;
            self.preferencias.alto_timeline = medidas.alto_timeline;
            self.preferencias.panel_visible = medidas.panel_visible;
            // Arrastrar un divisor cambia las medidas en cada frame: se
            // escribe una sola vez, al soltar el ratón, y no a 60 Hz.
            self.prefs_pendientes = true;
        }
        if self.prefs_pendientes && !ctx.input(|entrada| entrada.pointer.any_down()) {
            self.guardar_preferencias();
            self.prefs_pendientes = false;
        }
        if let Pantalla::Editor(editor) = &self.pantalla
            && (editor.seguir != self.preferencias.seguir
                || editor.preset_seleccionado != self.preferencias.preset_abierto)
        {
            self.preferencias.seguir = editor.seguir;
            self.preferencias.preset_abierto = editor.preset_seleccionado.clone();
            self.guardar_preferencias();
        }
        if let Some(mensaje) = mensaje_inicio {
            let (tarea, salida) = match &mut self.pantalla {
                Pantalla::Inicio(estado) => inicio::update(estado, mensaje),
                Pantalla::Editor(_) => (Tarea::Ninguna, None),
            };
            self.ejecutar_tarea(tarea);
            if let Some(salida) = salida {
                self.despachar_salida(salida);
            }
        }
        let borro = mensajes_editor.iter().any(|mensaje| {
            matches!(
                mensaje,
                MensajeEditor::BorrarSeleccion
                    | MensajeEditor::BorrarCaption(_)
                    | MensajeEditor::Comando(Comando::Eliminar)
            )
        });
        let borro_preset = mensajes_editor
            .iter()
            .any(|mensaje| matches!(mensaje, MensajeEditor::BorrarPreset(_)));
        let hubo_mensajes = !mensajes_editor.is_empty();
        for mensaje in mensajes_editor {
            if let Pantalla::Editor(editor) = &mut self.pantalla {
                let tarea = editor_app::update(editor, mensaje);
                self.ejecutar_tarea(tarea);
            }
        }
        if hubo_mensajes {
            // Los mensajes cambian el estado DESPUÉS de pintar: sin pedir otro
            // frame el cambio no se vería hasta la próxima entrada (el chip de
            // la tecla quedaba vacío hasta mover el ratón).
            ctx.request_repaint();
        }
        if borro {
            self.toasts.push(textos.linea_eliminada.to_owned(), true);
        }
        if borro_preset {
            self.toasts
                .push_restaurar_preset(textos.preset_eliminado.to_owned());
        }
        ui::atajos::mostrar(
            ctx,
            textos,
            &self.preferencias.atajos,
            &mut self.panel_atajos,
        );
        ui::chrome::mostrar_acerca_de(ctx, textos, &mut self.acerca_de);
        if let Some(mensaje) = self.toasts.mostrar(ctx, textos)
            && let Pantalla::Editor(editor) = &mut self.pantalla
        {
            let tarea = editor_app::update(editor, mensaje);
            self.ejecutar_tarea(tarea);
        }
    }
}

fn main() -> eframe::Result<()> {
    instalar_panic_hook();
    eframe::run_native(
        "OpenDialogue",
        rod_app::opciones_ventana(),
        Box::new(|cc| {
            ui::tema::aplicar(&cc.egui_ctx);
            let formato = cc
                .wgpu_render_state
                .as_ref()
                .map(|estado| estado.target_format)
                .unwrap_or(wgpu::TextureFormat::Bgra8Unorm);
            Ok(Box::new(RustyDialogue::nuevo(formato)))
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::{Comando, EditorApp, Pantalla, RustyDialogue};
    use rod_app::inicio::Salida;

    fn app_de_prueba() -> RustyDialogue {
        let base = std::env::temp_dir().join(format!("rod-main-{}", std::process::id()));
        RustyDialogue::nuevo_en(
            wgpu::TextureFormat::Bgra8Unorm,
            &base.join("recientes.json"),
            &base.join("recovery.json"),
            super::Preferencias::default(),
        )
    }

    #[test]
    fn un_cierre_confirmado_no_se_vuelve_a_interceptar() {
        use super::{DecisionCierre, decision_cierre};
        assert_eq!(decision_cierre(true, true), DecisionCierre::Cerrar);
        assert_eq!(decision_cierre(false, true), DecisionCierre::Cerrar);
        assert_eq!(decision_cierre(true, false), DecisionCierre::Interceptar);
        assert_eq!(decision_cierre(false, false), DecisionCierre::Seguir);
    }

    #[test]
    fn el_keybind_del_hablante_no_es_solo_numero() {
        let teclas = vec![
            ("1".to_owned(), "h1".to_owned()),
            ("p".to_owned(), "h2".to_owned()),
        ];
        assert_eq!(
            super::hablante_de_tecla(&teclas, "P"),
            Some("h2".to_owned())
        );
        assert_eq!(
            super::hablante_de_tecla(&teclas, "1"),
            Some("h1".to_owned())
        );
        assert_eq!(super::hablante_de_tecla(&teclas, "g"), None);
        assert_eq!(super::hablante_de_tecla(&[], "p"), None);
    }

    #[test]
    fn alt_f4_como_tecla_se_detecta() {
        let evento = |alt: bool, pressed: bool| egui::Event::Key {
            key: egui::Key::F4,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: egui::Modifiers {
                alt,
                ..Default::default()
            },
        };
        assert!(super::alt_f4_pulsado(&[evento(true, true)]));
        assert!(
            !super::alt_f4_pulsado(&[evento(false, true)]),
            "F4 sin Alt no cierra"
        );
        assert!(
            !super::alt_f4_pulsado(&[evento(true, false)]),
            "soltar no cuenta"
        );
        assert!(!super::alt_f4_pulsado(&[]));
    }

    #[test]
    fn cualquier_modal_bloquea_el_teclado() {
        use super::hay_modal_abierto;
        assert!(!hay_modal_abierto(false, false, false, false));
        assert!(hay_modal_abierto(true, false, false, false));
        assert!(hay_modal_abierto(false, true, false, false));
        assert!(hay_modal_abierto(false, false, true, false));
        assert!(hay_modal_abierto(false, false, false, true));
    }

    #[test]
    fn mostrar_en_carpeta_senala_el_archivo_salvo_en_linux() {
        use super::ruta_mostrar_en_carpeta;
        let ruta = std::path::Path::new("/proyectos/mi.cdp");
        #[cfg(target_os = "linux")]
        assert_eq!(
            ruta_mostrar_en_carpeta(ruta),
            std::path::PathBuf::from("/proyectos"),
            "xdg-open sobre el .cdp lo abre con la app asociada"
        );
        #[cfg(not(target_os = "linux"))]
        assert_eq!(ruta_mostrar_en_carpeta(ruta), ruta.to_path_buf());
    }

    #[test]
    fn arranca_en_inicio_sin_abrir_player() {
        assert!(matches!(app_de_prueba().pantalla, Pantalla::Inicio(_)));
    }

    #[test]
    fn volver_al_inicio_cierra_el_editor() {
        let mut app = app_de_prueba();
        let video = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../testdata/clip-15s-2audio.mp4"
        );
        let editor = EditorApp::desde_proyecto_en(
            rod_core::Proyecto::nuevo(video),
            None,
            0.0,
            &std::env::temp_dir(),
        )
        .expect("abre el video de prueba");
        app.pantalla = Pantalla::Editor(Box::new(editor));

        app.aplicar_comando(Comando::VolverAlInicio);

        assert!(matches!(app.pantalla, Pantalla::Inicio(_)));
    }

    #[test]
    fn recuperar_con_video_inexistente_conserva_el_aviso() {
        let mut app = app_de_prueba();
        let proyecto = rod_core::Proyecto::nuevo("C:/no/existe/clip.mp4");
        let recovery = rod_core::construir_recovery(proyecto, "C:/no/existe.cdp", 1_000.0);
        let texto = rod_core::formatear_recovery(&recovery, "existe.cdp", 1_000.0);
        let aviso = rod_app::recovery_io::AvisoRecovery { recovery, texto };
        if let Pantalla::Inicio(estado) = &mut app.pantalla {
            estado.aviso = Some(aviso);
        }
        app.despachar_salida(Salida::Recuperar);
        assert!(matches!(app.pantalla, Pantalla::Inicio(_)));
    }
}
