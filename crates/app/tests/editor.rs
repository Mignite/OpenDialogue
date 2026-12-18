use std::sync::{Arc, Mutex};

use egui_kittest::kittest::Queryable;
use rod_app::comandos::MapaAtajos;
use rod_app::editor_app::{EditorApp, MensajeEditor};
use rod_app::textos::ES;
use rod_app::ui::editor::MedidasEditor;

type Estado = (EditorApp, MedidasEditor);

fn editor() -> EditorApp {
    let video = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../testdata/clip-15s-2audio.mp4"
    );
    EditorApp::desde_proyecto_en(
        rod_core::Proyecto::nuevo(video),
        None,
        0.0,
        &std::env::temp_dir(),
    )
    .expect("abre el clip de prueba")
}

#[test]
fn el_editor_pinta_monitor_panel_y_timeline() {
    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1440.0, 900.0))
        .build_state(
            |ctx, (editor, medidas): &mut Estado| {
                rod_app::ui::editor::show(
                    ctx,
                    editor,
                    wgpu::TextureFormat::Bgra8Unorm,
                    Arc::new(Mutex::new(None)),
                    &ES,
                    &MapaAtajos::por_defecto(),
                    medidas,
                );
            },
            (editor(), MedidasEditor::default()),
        );
    h.run();
    for etiqueta in ["Subtítulos", "Hablantes", "Presets"] {
        assert!(h.query_all_by_label(etiqueta).count() >= 1, "{etiqueta}");
    }
}

#[test]
fn la_confirmacion_de_cierre_ofrece_guardar_y_cerrar() {
    let mut editor = editor();
    editor.editor_mut().agregar(rod_core::Caption {
        id: "c1".into(),
        inicio: 1.0,
        fin: 2.0,
        texto: "uno".into(),
        hablante_id: None,
    });
    // Con ruta guardada y un cambio encima: la X pide confirmación…
    let ruta = std::env::temp_dir().join("rod-modal-guardar-cerrar.cdp");
    let _ = rod_app::editor_app::update(
        &mut editor,
        MensajeEditor::DialogoGuardarProyecto(Some(ruta.clone())),
    );
    let _ = rod_app::editor_app::update(
        &mut editor,
        MensajeEditor::EditarEnVivo("c1".into(), "editado".into()),
    );

    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1440.0, 900.0))
        .build_state(
            |ctx, (editor, medidas): &mut Estado| {
                // El harness corre un frame al construir: las fuentes con
                // nombre tienen que estar instaladas antes de pintar.
                rod_app::ui::tema::aplicar(ctx);
                let mensajes = rod_app::ui::editor::show(
                    ctx,
                    editor,
                    wgpu::TextureFormat::Bgra8Unorm,
                    Arc::new(Mutex::new(None)),
                    &ES,
                    &MapaAtajos::por_defecto(),
                    medidas,
                );
                for mensaje in mensajes {
                    let _ = rod_app::editor_app::update(editor, mensaje);
                }
            },
            (editor, MedidasEditor::default()),
        );
    h.run();
    // La confirmación se pide ya con las fuentes aplicadas en un frame previo
    // (la modal usa familias con nombre y el frame de construcción no las tiene).
    let _ = rod_app::editor_app::update(&mut h.state_mut().0, MensajeEditor::PedirCerrarApp);
    h.run_steps(2);
    // …y la modal ofrece guardar antes de cerrar, además de descartar.
    h.get_by_label("Guardar y cerrar").click();
    h.run_steps(2);

    let editor = &h.state().0;
    assert!(
        !rod_app::editor_app::sucio(editor),
        "el proyecto quedó guardado"
    );
    let contenido = std::fs::read_to_string(&ruta).expect("el .cdp quedó escrito");
    assert!(contenido.contains("editado"), "{contenido}");
    let _ = std::fs::remove_file(&ruta);
}

/// El ancho del panel no debe crecer solo. Un `add_space(available - ancho)`
/// en una fila desbordaba el `min_rect` un píxel por frame y el `SidePanel`
/// lo guardaba como estado, hasta tocar el máximo.
#[test]
fn el_ancho_del_panel_no_crece_solo() {
    let video = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../testdata/clip-15s-2audio.mp4"
    );
    let mut proyecto = rod_core::Proyecto::nuevo(video);
    proyecto.captions.push(rod_core::Caption {
        id: "cap-1".into(),
        inicio: 7.13,
        fin: 9.13,
        texto: "hola".into(),
        hablante_id: None,
    });
    let mut app = EditorApp::desde_proyecto_en(proyecto, None, 0.0, &std::env::temp_dir())
        .expect("abre el clip de prueba");
    rod_app::editor_app::update(&mut app, MensajeEditor::Seleccionar("cap-1".into()));

    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1440.0, 900.0))
        .build_state(
            |ctx, (editor, medidas): &mut Estado| {
                rod_app::ui::tema::aplicar(ctx);
                rod_app::ui::editor::show(
                    ctx,
                    editor,
                    wgpu::TextureFormat::Bgra8Unorm,
                    Arc::new(Mutex::new(None)),
                    &ES,
                    &MapaAtajos::por_defecto(),
                    medidas,
                );
            },
            (app, MedidasEditor::default()),
        );

    for _ in 0..10 {
        h.run();
    }
    let inicial = h.state().1.ancho_panel;
    for _ in 0..30 {
        h.run();
    }
    let posterior = h.state().1.ancho_panel;
    assert!(
        (posterior - inicial).abs() < 1.0,
        "el ancho creció de {inicial} a {posterior}"
    );
}
