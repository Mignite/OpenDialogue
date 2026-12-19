use std::cell::RefCell;
use std::rc::Rc;

use egui::Key;
use egui_kittest::kittest::Queryable;
use rod_app::comandos::Comando;
use rod_app::editor_app::{EditorApp, MensajeEditor};
use rod_app::textos::ES;
use rod_app::ui::kit::{self, Icono};

fn editor() -> EditorApp {
    let video = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../testdata/clip-15s-2audio.mp4"
    );
    let mut proyecto = rod_core::Proyecto::nuevo(video);
    proyecto.captions.push(rod_core::Caption {
        id: "cap-1".into(),
        inicio: 1.0,
        fin: 2.0,
        texto: "texto original".into(),
        hablante_id: None,
    });
    EditorApp::desde_proyecto_en(proyecto, None, 0.0, &std::env::temp_dir())
        .expect("abre el clip de prueba")
}

#[test]
fn ctrl_buscar_abre_la_lista_y_enfoca_el_buscador() {
    let mut app = editor();
    let _ = rod_app::editor_app::update(&mut app, MensajeEditor::Comando(Comando::Buscar));
    assert!(app.buscar_foco);

    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::vec2(320.0, 700.0))
        .build_ui_state(
            |ui, editor: &mut EditorApp| {
                let _ = rod_app::ui::paneles::subtitulos::mostrar(ui, editor, &ES);
            },
            app,
        );
    h.run();
    assert!(
        h.ctx.memory(|memoria| memoria.focused().is_some()),
        "el buscador recibe el foco"
    );
    assert!(!h.state().buscar_foco, "la petición se consume al usarla");
}

#[test]
fn doble_clic_en_la_fila_enfoca_la_barra_y_escape_no_cambia_el_texto() {
    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1440.0, 900.0))
        .with_step_dt(0.01)
        .build_ui_state(
            |ui, editor: &mut EditorApp| {
                for mensaje in rod_app::ui::paneles::subtitulos::mostrar(ui, editor, &ES) {
                    match mensaje {
                        MensajeEditor::Comando(Comando::EditarTexto) => editor.texto.foco = true,
                        otro => {
                            rod_app::editor_app::update(editor, otro);
                        }
                    }
                }
                let _ = rod_app::ui::texto::mostrar(ui, editor, &ES);
            },
            editor(),
        );
    h.run();

    // El lápiz se retiró: doble clic y Enter cubren la edición.
    assert!(
        h.query_all_by_label(kit::glifo(Icono::Editar))
            .next()
            .is_none()
    );
    // Timecode compacto, compartido con el transporte; sin horas en 15 s.
    h.get_by_label("00:01.00 → 00:02.00 · 1.00 s");

    h.get_by_role_and_label(egui::accesskit::Role::Label, "texto original")
        .click();
    h.step();
    h.get_by_role_and_label(egui::accesskit::Role::Label, "texto original")
        .click();
    h.run();
    assert!(h.state().texto.foco);
    assert!(h.ctx.memory(|memoria| memoria.focused().is_some()));
    h.key_press(Key::Escape);
    h.run();
    assert_eq!(h.state().proyecto().captions[0].texto, "texto original");
    assert!(!h.state().texto.foco);
}

#[test]
fn papelera_solo_se_dibuja_en_hover_o_seleccion_y_publica_el_borrado() {
    let mensajes = Rc::new(RefCell::new(Vec::new()));
    let recolector = Rc::clone(&mensajes);
    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1440.0, 900.0))
        .build_ui_state(
            move |ui, editor: &mut EditorApp| {
                recolector
                    .borrow_mut()
                    .extend(rod_app::ui::paneles::subtitulos::mostrar(ui, editor, &ES));
            },
            editor(),
        );
    h.run();

    let basura = kit::glifo(Icono::Papelera);
    assert!(h.query_all_by_label(basura).next().is_none());
    h.get_by_role_and_label(egui::accesskit::Role::Label, "texto original")
        .hover();
    h.run();
    // Con widget_info el nombre accesible del botón es su tooltip («Eliminar (Delete)»),
    // no el glifo que dibuja.
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Eliminar (Delete)")
        .click();
    h.run();
    assert!(
        mensajes
            .borrow()
            .iter()
            .any(|mensaje| matches!(mensaje, MensajeEditor::BorrarCaption(id) if id == "cap-1"))
    );
}

#[test]
fn el_cps_se_ve_en_cada_fila_y_el_filtro_de_cps_alto_esconde_lo_legible() {
    let video = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../testdata/clip-15s-2audio.mp4"
    );
    let mut proyecto = rod_core::Proyecto::nuevo(video);
    for (id, inicio, texto) in [
        ("corta", 1.0, "corto"),                 // 5 caracteres en 1 s
        ("rapida", 3.0, "diecinueve letras ya"), // 20 caracteres en 1 s
    ] {
        proyecto.captions.push(rod_core::Caption {
            id: id.into(),
            inicio,
            fin: inicio + 1.0,
            texto: texto.into(),
            hablante_id: None,
        });
    }
    let app = EditorApp::desde_proyecto_en(proyecto, None, 0.0, &std::env::temp_dir())
        .expect("abre el clip de prueba");
    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::vec2(320.0, 700.0))
        .build_ui_state(
            |ui, editor: &mut EditorApp| {
                let _ = rod_app::ui::paneles::subtitulos::mostrar(ui, editor, &ES);
            },
            app,
        );
    // El límite es configurable: con 10 la de 20 CPS ya es alta.
    h.state_mut().cps_limite = 10.0;
    h.run();

    // El CPS va junto a los segundos de duración, con un decimal.
    h.get_by_label("5.0 CPS");
    h.get_by_label("20.0 CPS");

    // El filtro de CPS alto deja solo la línea rápida.
    h.get_by_label("CPS alto").click();
    h.run();
    h.get_by_label("20.0 CPS");
    assert!(
        h.query_all_by_label("5.0 CPS").next().is_none(),
        "la línea legible no debe pasar el filtro"
    );
}

#[test]
fn con_los_avisos_de_cps_apagados_no_hay_marca_ni_filtro() {
    let mut app = editor();
    app.cps_avisos = false;
    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::vec2(320.0, 700.0))
        .build_ui_state(
            |ui, editor: &mut EditorApp| {
                let _ = rod_app::ui::paneles::subtitulos::mostrar(ui, editor, &ES);
            },
            app,
        );
    h.run();
    // El número sigue informando, pero sin el filtro que atrae la atención.
    h.get_by_label("14.0 CPS");
    assert!(
        h.query_all_by_label("CPS alto").next().is_none(),
        "sin avisos no se ofrece el filtro"
    );
}

#[test]
fn seleccionar_una_linea_lejana_la_trae_a_la_vista() {
    let mut editor = editor();
    for i in 2..=100 {
        editor
            .editor_mut()
            .proyecto_mut()
            .captions
            .push(rod_core::Caption {
                id: format!("cap-{i}"),
                inicio: i as f64 * 2.0,
                fin: i as f64 * 2.0 + 1.0,
                texto: format!("línea {i}"),
                hablante_id: None,
            });
    }
    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::vec2(320.0, 300.0))
        .build_ui_state(
            |ui, estado: &mut EditorApp| {
                let _ = rod_app::ui::paneles::subtitulos::mostrar(ui, estado, &ES);
            },
            editor,
        );
    rod_app::ui::tema::aplicar(&h.ctx);
    h.run();
    let _ =
        rod_app::editor_app::update(h.state_mut(), MensajeEditor::Seleccionar("cap-100".into()));
    h.run();
    h.run();
    // Con virtualización (show_rows), la fila 100 solo existe en el árbol si
    // el offset del ScrollArea la trajo a la vista antes de renderizar.
    h.get_by_label("línea 100");
}
