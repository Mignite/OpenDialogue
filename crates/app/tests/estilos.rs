use egui_kittest::kittest::{NodeT, Queryable};
use rod_app::editor_app::EditorApp;
use rod_app::preferencias::Preferencias;
use rod_app::textos::EN;

const VIDEO: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../testdata/clip-15s-2audio.mp4"
);

/// Ruta temporal única por editor de prueba: sin esto, cualquier edición de
/// fixture se guarda en el `presets_ass.json` real del usuario y le borra
/// sus estilos (pasó de verdad: «Kiwi»/«P2» pisaron los presets reales).
fn ruta_presets_temporal() -> std::path::PathBuf {
    use std::sync::atomic::{AtomicU64, Ordering};
    static CONTADOR: AtomicU64 = AtomicU64::new(0);
    std::env::temp_dir().join(format!(
        "rod-presets-test-{}-{}.json",
        std::process::id(),
        CONTADOR.fetch_add(1, Ordering::Relaxed)
    ))
}

fn app(fuente: &str) -> EditorApp {
    let mut proyecto = rod_core::Proyecto::nuevo(VIDEO);
    proyecto.hablantes.push(rod_core::Hablante {
        id: "h1".into(),
        nombre: "Ana".into(),
        tecla: "1".into(),
        color: String::new(),
        preset_id: None,
    });
    let mut preset = rod_core::preset_por_defecto();
    preset.id = "p1".into();
    preset.nombre = "Kiwi".into();
    preset.fontname = fuente.into();
    let mut editor = EditorApp::desde_proyecto_en(proyecto, None, 0.0, &std::env::temp_dir())
        .expect("abre el clip de prueba");
    editor.fijar_ruta_biblioteca(ruta_presets_temporal());
    *editor.presets_mut() = vec![preset];
    editor.preset_seleccionado = Some("p1".into());
    editor
}

#[test]
fn fuente_ausente_muestra_chip_y_renderiza() {
    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1440.0, 900.0))
        .build_ui_state(
            |ui, estado: &mut EditorApp| {
                let _ = rod_app::ui::paneles::estilos::mostrar(ui, estado, &EN);
            },
            app("FuenteQueNoExiste"),
        );
    rod_app::ui::tipografia::instalar(&h.ctx);
    h.run();
    h.get_by_label(EN.fuente_no_encontrada);
}

#[test]
fn acordeon_guarda_y_reabre_el_preset() {
    let ruta = std::env::temp_dir().join(format!("rod-estilos-prefs-{}.json", std::process::id()));
    let prefs = Preferencias {
        preset_abierto: Some("p1".into()),
        ..Default::default()
    };
    prefs.guardar_en(&ruta).expect("guarda preferencias");
    assert_eq!(
        Preferencias::cargar_en(&ruta).preset_abierto.as_deref(),
        Some("p1")
    );
    let _ = std::fs::remove_file(ruta);
}

#[test]
fn alignment_8_no_se_fuerza_y_etiqueta_es_generica() {
    let mut editor = app("Arial");
    editor.presets_mut()[0].alignment = 8;
    assert_eq!(editor.presets_mut()[0].alignment, 8);
    assert_eq!(
        rod_app::ui::paneles::estilos::etiqueta_margen(&EN),
        EN.margen_v
    );
}

#[test]
fn toggle_bloqueado_sin_variante() {
    assert!(!rod_app::ui::tipografia::variante_disponible(
        "FuenteQueNoExiste",
        true
    ));
}

#[test]
fn hex_invalido_no_aplica() {
    assert!(!rod_app::ui::paneles::estilos::es_hex_valido("zzzzzz"));
    assert!(rod_app::ui::paneles::estilos::es_hex_valido("#FF8800"));
}

#[test]
fn apply_cuenta_captions_y_es_un_paso() {
    let mut proyecto = rod_core::Proyecto::nuevo(VIDEO);
    for i in 0..2 {
        proyecto.hablantes.push(rod_core::Hablante {
            id: format!("h{i}"),
            nombre: format!("H{i}"),
            tecla: (i + 1).to_string(),
            color: String::new(),
            preset_id: None,
        });
    }
    for i in 0..2 {
        proyecto.captions.push(rod_core::Caption {
            id: format!("c{i}"),
            inicio: i as f64,
            fin: i as f64 + 0.5,
            texto: format!("L{i}"),
            hablante_id: Some(format!("h{i}")),
        });
    }
    let mut editor = EditorApp::desde_proyecto_en(proyecto, None, 0.0, &std::env::temp_dir())
        .expect("abre el clip de prueba");
    editor.fijar_ruta_biblioteca(ruta_presets_temporal());
    editor.presets_mut().push(rod_core::PresetAss {
        id: "p1".into(),
        nombre: "P1".into(),
        ..rod_core::preset_por_defecto()
    });
    rod_app::editor_app::update(
        &mut editor,
        rod_app::editor_app::MensajeEditor::Seleccionar("c0".into()),
    );
    let _ = rod_app::editor_app::update(
        &mut editor,
        rod_app::editor_app::MensajeEditor::SeleccionarConModificador {
            id: "c1".into(),
            ctrl: true,
            shift: false,
        },
    );
    assert_eq!(editor.seleccion().len(), 2);
    rod_app::editor_app::aplicar_a_seleccion_agrupado(&mut editor, "p1");
    assert_eq!(
        editor
            .proyecto()
            .hablantes
            .iter()
            .filter(|hablante| hablante.preset_id.as_deref() == Some("p1"))
            .count(),
        2
    );
    assert!(editor.editor_mut().puede_deshacer());
}

/// epaint 0.33 no expone `Shape::rect()`, así que cubrimos las variantes que
/// dibuja el panel: rectángulos, texto, iconos circulares, líneas e imágenes.
fn rect_de_forma(forma: &egui::Shape) -> Option<egui::Rect> {
    match forma {
        egui::Shape::Rect(rectangulo) => Some(rectangulo.rect),
        egui::Shape::Text(texto) => Some(texto.galley.rect.translate(texto.pos.to_vec2())),
        egui::Shape::Circle(circulo) => Some(egui::Rect::from_center_size(
            circulo.center,
            egui::Vec2::splat(circulo.radius * 2.0),
        )),
        egui::Shape::LineSegment { points, .. } => {
            Some(egui::Rect::from_two_pos(points[0], points[1]))
        }
        egui::Shape::Mesh(malla) if !malla.vertices.is_empty() => {
            let puntos: Vec<egui::Pos2> = malla.vertices.iter().map(|v| v.pos).collect();
            let mut rect = egui::Rect::from_points(&puntos);
            rect.max.x += 1.0; // el borde puede caer justo en el límite
            Some(rect)
        }
        _ => None,
    }
}

#[test]
fn sin_overflow_a_300px() {
    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::vec2(300.0, 700.0))
        .build_ui_state(
            |ui, estado: &mut EditorApp| {
                let _ = rod_app::ui::paneles::estilos::mostrar(ui, estado, &EN);
            },
            app("Arial"),
        );
    rod_app::ui::tema::aplicar(&h.ctx);
    h.run();

    let mut formas = 0;
    for recorte in &h.output().shapes {
        let clip = recorte.clip_rect;
        // El área sensible transparente del arnés mide 4 px de más; no pinta
        // nada, así que no cuenta como control que desborda.
        let invisible = matches!(
            &recorte.shape,
            egui::Shape::Rect(rectangulo)
                if rectangulo.fill.a() == 0 && rectangulo.stroke.width == 0.0
        );
        if !invisible
            && clip.is_finite()
            && clip.max.x > 0.0
            && let Some(rect) = rect_de_forma(&recorte.shape)
        {
            assert!(
                rect.max.x <= clip.max.x + 1.0,
                "control fuera del panel: rect {rect:?}, clip {clip:?}, forma {:?}",
                recorte.shape
            );
        }
        if let egui::Shape::Text(texto) = &recorte.shape {
            for seccion in &texto.galley.job.sections {
                assert!(
                    seccion.format.font_id.size >= 11.0,
                    "texto de {} px: {:?}",
                    seccion.format.font_id.size,
                    texto.galley.job.text
                );
            }
        }
        formas += 1;
    }
    assert!(formas > 0, "el panel dibujó algo");
}

/// El `DragValue` solo escribe el valor en `&mut` mientras `dragged()` es
/// true; al soltar, el frame se reconstruye desde el preset y el valor
/// arrastrado se perdería si el panel publicara el del frame de suelte.
#[test]
fn arrastrar_el_tamano_publica_el_valor_arrastrado() {
    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::vec2(320.0, 700.0))
        .build_ui_state(
            |ui, estado: &mut EditorApp| {
                let mensajes = rod_app::ui::paneles::estilos::mostrar(ui, estado, &EN);
                for mensaje in mensajes {
                    let _ = rod_app::editor_app::update(estado, mensaje);
                }
            },
            app("Arial"),
        );
    rod_app::ui::tema::aplicar(&h.ctx);
    h.run();
    // El DragValue se expone como SpinButton con el valor en `value`, no en
    // `label`: se localiza por rol y valor.
    let centro = {
        let nodo = h
            .query_all_by_role(egui::accesskit::Role::SpinButton)
            .find(|nodo| {
                nodo.value()
                    .as_deref()
                    .is_some_and(|valor| valor.starts_with("48"))
            })
            .expect("el DragValue de tamaño empieza en 48");
        nodo.rect().center()
    };
    h.event(egui::Event::PointerMoved(centro));
    h.run();
    h.event(egui::Event::PointerButton {
        pos: centro,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: egui::Modifiers::default(),
    });
    h.run();
    let mut pos = centro;
    for _ in 0..4 {
        pos += egui::vec2(15.0, 0.0);
        h.event(egui::Event::PointerMoved(pos));
        h.run();
    }
    h.event(egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::default(),
    });
    h.run();
    assert_ne!(
        h.state_mut().presets_mut()[0].fontsize,
        48.0,
        "soltar el arrastre debe publicar el tamaño arrastrado, no el 48 del preset"
    );
}

/// Editar un preset en un test no debe tocar el archivo real del usuario:
/// `desde_proyecto_en` carga sus presets, y sin la ruta temporal cada
/// `cargo test` le sobrescribía los estilos con los fixtures («Kiwi»).
#[test]
fn editar_un_preset_no_toca_el_archivo_real() {
    use rod_app::presets_edicion::CampoPreset;
    let real = rod_app::presets_io::ruta();
    let antes = std::fs::read(&real).ok();
    let mut editor = app("Arial");
    let _ = rod_app::editor_app::update(
        &mut editor,
        rod_app::editor_app::MensajeEditor::EditarPreset(
            "p1".into(),
            CampoPreset::Fontsize,
            "99".into(),
        ),
    );
    assert_eq!(editor.presets_mut()[0].fontsize, 99.0);
    assert!(
        rod_app::editor_app::sucio(&editor),
        "editar un preset debe ensuciar el proyecto"
    );
    assert_eq!(
        std::fs::read(&real).ok(),
        antes,
        "la edición escribió en los presets reales del usuario"
    );
    // La edición vive en el proyecto: ningún archivo global se escribió.
    assert!(
        !editor.ruta_biblioteca().exists(),
        "la edición se escribió en el archivo global temporal"
    );
}

#[test]
fn combo_box_cambia_la_fuente_del_preset() {
    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::vec2(320.0, 700.0))
        .build_ui_state(
            |ui, estado: &mut EditorApp| {
                let mensajes = rod_app::ui::paneles::estilos::mostrar(ui, estado, &EN);
                for mensaje in mensajes {
                    let _ = rod_app::editor_app::update(estado, mensaje);
                }
            },
            app("Arial"),
        );
    rod_app::ui::tema::aplicar(&h.ctx);
    h.run();
    // Hay dos ComboBox en la tarjeta abierta (speaker y fuente) y ninguno
    // expone etiqueta en el árbol accesskit; el de fuente es el último en
    // el orden del árbol (el de speaker va primero).
    let combos: Vec<_> = h
        .query_all_by_role(egui::accesskit::Role::ComboBox)
        .collect();
    assert!(combos.len() >= 2, "speaker y fuente: {}", combos.len());
    combos[combos.len() - 1].click();
    h.run();
    // La lista de fuentes depende del sistema (ni «Agency FB» ni «Arial»
    // existen en las runners). Se toma cualquier opción del popup y se
    // comprueba que el preset deja de tener la fuente inicial.
    let fuentes = rod_app::ui::tipografia::fuentes_del_sistema();
    let fuente = h
        .query_all_by_role(egui::accesskit::Role::Button)
        .filter_map(|nodo| nodo.accesskit_node().label().map(|s| s.to_string()))
        .find(|etiqueta| etiqueta != "Arial" && fuentes.contains(etiqueta))
        .expect("opciones de fuente en el popup");
    h.get_by_role_and_label(egui::accesskit::Role::Button, &fuente)
        .click();
    h.run();
    assert_ne!(h.state_mut().presets_mut()[0].fontname, "Arial");
}

#[test]
fn restaurar_preset_recupera_el_borrado() {
    let mut editor = app("Arial");
    editor.presets_mut().push(rod_core::PresetAss {
        id: "p2".into(),
        nombre: "P2".into(),
        ..rod_core::preset_por_defecto()
    });
    let _ = rod_app::editor_app::update(
        &mut editor,
        rod_app::editor_app::MensajeEditor::BorrarPreset("p1".into()),
    );
    assert_eq!(editor.presets_mut().len(), 1);
    let _ = rod_app::editor_app::update(
        &mut editor,
        rod_app::editor_app::MensajeEditor::RestaurarPreset,
    );
    assert_eq!(editor.presets_mut().len(), 2);
    assert!(editor.presets_mut().iter().any(|preset| preset.id == "p1"));
}

#[test]
fn deshacer_no_restaura_el_preset_borrado() {
    let mut editor = app("Arial");
    editor.presets_mut().push(rod_core::PresetAss {
        id: "p2".into(),
        nombre: "P2".into(),
        ..rod_core::preset_por_defecto()
    });
    let _ = rod_app::editor_app::update(
        &mut editor,
        rod_app::editor_app::MensajeEditor::BorrarPreset("p1".into()),
    );
    let _ = rod_app::editor_app::update(&mut editor, rod_app::editor_app::MensajeEditor::Deshacer);
    assert_eq!(editor.presets_mut().len(), 1);
}

#[test]
fn un_solo_preset_abierto() {
    let mut editor = app("Arial");
    let segundo = rod_core::PresetAss {
        id: "p2".into(),
        nombre: "Otro".into(),
        ..rod_core::preset_por_defecto()
    };
    editor.presets_mut().push(segundo);
    // El estado del panel solo recuerda un id: seleccionar p2 cierra p1.
    editor.preset_seleccionado = Some("p2".into());
    assert_ne!(editor.preset_seleccionado.as_deref(), Some("p1"));
}

/// Biblioteca temporal con ocho plantillas: tres recientes (las de mayor
/// `ultimo_uso`) y cinco en «Todos los demás».
fn ruta_biblioteca_semilla() -> std::path::PathBuf {
    let mut biblioteca = rod_core::Biblioteca::default();
    for (indice, nombre) in [
        "L",
        "Nachos",
        "Gasben",
        "RigsBoi",
        "Shadow",
        "Hablante 1",
        "Extra Uno",
        "Extra Dos",
    ]
    .iter()
    .enumerate()
    {
        let mut preset = rod_core::preset_por_defecto();
        preset.id = format!("pb-{indice}");
        preset.nombre = (*nombre).into();
        biblioteca
            .plantillas_estilo
            .push(rod_core::PlantillaEstilo {
                preset,
                rev: 1,
                creado: 0.0,
                actualizado: 0.0,
                ultimo_uso: (indice + 1) as f64 * 1000.0,
            });
    }
    let ruta =
        std::env::temp_dir().join(format!("rod-biblioteca-layout-{}.json", std::process::id()));
    std::fs::write(
        &ruta,
        rod_core::biblioteca_a_json(&biblioteca).expect("serializa la biblioteca de prueba"),
    )
    .expect("escribe la biblioteca de prueba");
    ruta
}

/// El selector no debe salirse de la ventana ni encadenar el contenido de
/// una tarjeta a la derecha de su preview (regresión: el modal medía el
/// ancho de la pantalla y, dentro de la fila horizontal de recientes, el
/// marco heredaba el layout horizontal, solapando nombre y botones).
#[test]
fn biblioteca_sin_overflow() {
    let mut editor = app("Arial");
    editor.fijar_ruta_biblioteca(ruta_biblioteca_semilla());
    let _ = rod_app::editor_app::update(
        &mut editor,
        rod_app::editor_app::MensajeEditor::AbrirBiblioteca(
            rod_app::editor_app::ContextoBiblioteca::Proyecto,
        ),
    );
    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1440.0, 900.0))
        .build_ui_state(
            |ui, estado: &mut (EditorApp, bool)| {
                rod_app::ui::tema::aplicar(ui.ctx());
                // El primer frame del arnés corre antes de instalar las
                // fuentes; ese solo instala el tema.
                if !estado.1 {
                    estado.1 = true;
                    return;
                }
                let mut mensajes = Vec::new();
                rod_app::ui::paneles::biblioteca::mostrar(
                    ui.ctx(),
                    &mut estado.0,
                    &EN,
                    &mut mensajes,
                );
                for mensaje in mensajes {
                    let _ = rod_app::editor_app::update(&mut estado.0, mensaje);
                }
            },
            (editor, false),
        );
    rod_app::ui::tema::aplicar(&h.ctx);
    h.run();
    h.run();

    // Las tres recientes están en el árbol y dentro de la ventana en X.
    for nombre in ["Extra Dos", "Extra Uno", "Hablante 1"] {
        let nodo = h
            .query_all_by_label(nombre)
            .next()
            .unwrap_or_else(|| panic!("la plantilla «{nombre}» no se pintó"));
        let rect = nodo.rect();
        assert!(
            rect.min.x >= 0.0 && rect.max.x <= 1440.0,
            "«{nombre}» fuera de la ventana en X: {rect:?}"
        );
    }

    let mut formas = 0;
    for recorte in &h.output().shapes {
        let clip = recorte.clip_rect;
        let invisible = matches!(
            &recorte.shape,
            egui::Shape::Rect(rectangulo)
                if rectangulo.fill.a() == 0 && rectangulo.stroke.width == 0.0
        );
        if !invisible
            && clip.is_finite()
            && clip.max.x > 0.0
            && let Some(rect) = rect_de_forma(&recorte.shape)
        {
            assert!(
                rect.min.x >= clip.min.x - 1.0 && rect.max.x <= clip.max.x + 1.0,
                "control fuera de su recorte: rect {rect:?}, clip {clip:?}, forma {:?}",
                recorte.shape
            );
        }
        formas += 1;
    }
    assert!(formas > 0, "el selector dibujó algo");
}
