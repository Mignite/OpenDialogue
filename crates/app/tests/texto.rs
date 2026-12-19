use egui_kittest::kittest::Queryable;
use rod_app::comandos::Comando;
use rod_app::editor_app::{EditorApp, MensajeEditor};
use rod_app::textos::ES;
use rod_app::ui::tema;

const VIDEO: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../testdata/clip-15s-2audio.mp4"
);

fn editor() -> EditorApp {
    let mut proyecto = rod_core::Proyecto::nuevo(VIDEO);
    proyecto.captions.push(rod_core::Caption {
        id: "cap-1".into(),
        inicio: 1.0,
        fin: 2.0,
        texto: "uno".into(),
        hablante_id: None,
    });
    proyecto.captions.push(rod_core::Caption {
        id: "cap-2".into(),
        inicio: 3.0,
        fin: 4.0,
        texto: "dos".into(),
        hablante_id: None,
    });
    EditorApp::desde_proyecto_en(proyecto, None, 0.0, &std::env::temp_dir())
        .expect("abre el clip de prueba")
}

#[test]
fn objetivo_es_seleccion_o_playhead() {
    let mut app = editor();
    rod_app::editor_app::update(&mut app, MensajeEditor::Seleccionar("cap-2".into()));
    assert_eq!(
        rod_app::editor_app::EstadoTexto::objetivo(&app).as_deref(),
        Some("cap-2")
    );

    app.editor_mut().seleccion.clear();
    rod_app::editor_app::update(&mut app, MensajeEditor::Step(3.5));
    assert_eq!(
        rod_app::editor_app::EstadoTexto::objetivo(&app).as_deref(),
        Some("cap-2")
    );

    rod_app::editor_app::update(&mut app, MensajeEditor::Step(8.0));
    assert_eq!(rod_app::editor_app::EstadoTexto::objetivo(&app), None);
}

#[test]
fn cerrar_sesion_por_inactividad_es_un_solo_paso() {
    let mut app = editor();
    rod_app::editor_app::update(&mut app, MensajeEditor::Seleccionar("cap-1".into()));
    app.texto.foco = true;
    app.texto.original = "uno".into();
    app.texto.borrador = "uno".into();
    for letra in "abcde".chars() {
        app.texto.borrador.push(letra);
        let borrador = app.texto.borrador.clone();
        rod_app::editor_app::update(
            &mut app,
            MensajeEditor::EditarEnVivo("cap-1".into(), borrador),
        );
        app.texto.ultimo_tipeo = Some(std::time::Instant::now());
    }
    app.texto.ultimo_tipeo =
        Some(std::time::Instant::now() - std::time::Duration::from_millis(1100));
    rod_app::editor_app::EstadoTexto::cerrar_sesion(&mut app);
    assert!(!app.texto.foco);
    assert_eq!(app.proyecto().captions[0].texto, "unoabcde");
    assert!(app.editor_mut().puede_deshacer());
    assert!(app.editor_mut().deshacer());
    assert_eq!(app.proyecto().captions[0].texto, "uno");
    assert!(
        !app.editor_mut().deshacer(),
        "el tipeo debía ser un solo paso de historial"
    );
}

#[test]
fn enter_crea_linea_de_dos_segundos_sin_objetivo() {
    let mut app = editor();
    rod_app::editor_app::update(&mut app, MensajeEditor::Step(8.0));
    app.texto.borrador = "hola".into();
    app.texto.nueva_linea = true;
    rod_app::editor_app::EstadoTexto::cerrar_sesion(&mut app);
    let nueva = app
        .proyecto()
        .captions
        .iter()
        .find(|caption| caption.texto == "hola")
        .expect("creó la línea");
    assert!((nueva.inicio - 8.0).abs() < 0.001);
    assert!((nueva.fin - 10.0).abs() < 0.001);
}

#[test]
fn esc_revierte_y_devuelve_foco_a_timeline() {
    let mut app = editor();
    rod_app::editor_app::update(&mut app, MensajeEditor::Seleccionar("cap-1".into()));
    app.texto.foco = true;
    app.texto.original = "uno".into();
    app.texto.borrador = "cambiado".into();
    rod_app::editor_app::update(
        &mut app,
        MensajeEditor::EditarEnVivo("cap-1".into(), "cambiado".into()),
    );
    rod_app::editor_app::EstadoTexto::revertir(&mut app);
    assert!(!app.texto.foco);
    assert_eq!(app.texto.borrador, "uno");
    assert_eq!(app.proyecto().captions[0].texto, "uno");
}

#[test]
fn punto_del_chip_usa_el_color_de_identidad_no_el_hex_del_proyecto() {
    let mut proyecto = rod_core::Proyecto::nuevo(VIDEO);
    proyecto.hablantes.push(rod_core::Hablante {
        id: "h1".into(),
        nombre: "Ana".into(),
        tecla: "1".into(),
        color: String::new(), // color viejo: blanco, no identidad
        preset_id: None,
    });
    proyecto.captions.push(rod_core::Caption {
        id: "cap-1".into(),
        inicio: 1.0,
        fin: 2.0,
        texto: "uno".into(),
        hablante_id: Some("h1".into()),
    });
    let mut app = EditorApp::desde_proyecto_en(proyecto, None, 0.0, &std::env::temp_dir())
        .expect("abre el clip de prueba");
    rod_app::editor_app::update(&mut app, MensajeEditor::Seleccionar("cap-1".into()));
    let esperado = tema::color(&rod_core::color_identidad(
        &app.proyecto().hablantes[0],
        0,
        &app.proyecto().presets,
    ));

    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1440.0, 900.0))
        .build_ui_state(
            |ui, editor: &mut EditorApp| {
                let _ = rod_app::ui::texto::mostrar(ui, editor, &ES);
            },
            app,
        );
    h.run();
    assert!(
        h.output().shapes.iter().any(|recorte| matches!(
            &recorte.shape,
            egui::Shape::Circle(circulo) if circulo.fill == esperado
        )),
        "el punto del chip debe usar el color de la barra de identidad"
    );
}

#[test]
fn la_tecla_de_editar_deja_todo_el_texto_seleccionado() {
    let mut app = editor();
    rod_app::editor_app::update(&mut app, MensajeEditor::Seleccionar("cap-1".into()));
    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1440.0, 900.0))
        .build_ui_state(
            |ui, editor: &mut EditorApp| {
                let _ = rod_app::ui::texto::mostrar(ui, editor, &ES);
            },
            app,
        );
    h.run();
    assert_eq!(h.state().texto.borrador, "uno");

    // La tecla de editar pide el foco…
    let _ =
        rod_app::editor_app::update(h.state_mut(), MensajeEditor::Comando(Comando::EditarTexto));
    // Con el foco, el campo pide repaints (cursor/sesión): pasos contados.
    h.run_steps(3);
    // …y teclear reemplaza TODO, como con Ctrl+A (no inserta al final).
    h.input_mut().events.push(egui::Event::Text("x".into()));
    h.run_steps(2);
    assert_eq!(
        h.state().texto.borrador,
        "x",
        "el texto estaba todo seleccionado"
    );
}

#[test]
fn clic_en_el_campo_no_hace_seleccion_dura() {
    let mut app = editor();
    // Suave con el playhead sobre cap-1: el campo muestra «uno».
    let _ = rod_app::editor_app::update(&mut app, MensajeEditor::Step(1.5));
    assert!(!app.texto.manual);
    let playhead = app.tiempo_ui();

    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1440.0, 900.0))
        .build_ui_state(
            |ui, editor: &mut EditorApp| {
                let _ = rod_app::ui::texto::mostrar(ui, editor, &ES);
            },
            app,
        );
    h.run();
    let rect = h.get_by_role(egui::accesskit::Role::TextInput).rect();
    // En el borde izquierdo del campo, no sobre el texto: ahí el clic no lo
    // consume la selección de texto y el `Response` sí lo reporta.
    let centro = egui::pos2(rect.min.x + 2.0, rect.center().y);
    h.input_mut().events.push(egui::Event::PointerMoved(centro));
    h.step();
    for pressed in [true, false] {
        h.input_mut().events.push(egui::Event::PointerButton {
            pos: centro,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::default(),
        });
        h.step();
    }
    // Con el foco el campo pide repaints (cursor/sesión): pasos contados.
    h.run_steps(2);
    assert!(
        !h.state().texto.manual,
        "clicar el campo no debe fijar la selección (sigue en suave)"
    );
    assert!(
        (h.state().tiempo_ui() - playhead).abs() < 0.01,
        "el playhead no se mueve al enfocar el texto"
    );
}

#[test]
fn en_suave_las_flechas_del_campo_ciclan_entre_solapados() {
    let mut app = editor();
    // Un segundo caption que también contiene el playhead en 1.5 s.
    app.editor_mut().agregar(rod_core::Caption {
        id: "cap-solapa".into(),
        inicio: 1.2,
        fin: 1.8,
        texto: "solapa".into(),
        hablante_id: None,
    });
    app.set_position(1.5);
    app.texto.manual = false;
    app.editor_mut().seleccion.clear();
    rod_app::editor_app::autoseleccionar_bajo_playhead(&mut app);
    let primero = rod_app::editor_app::EstadoTexto::objetivo(&app).expect("hay objetivo");

    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1440.0, 900.0))
        .build_ui_state(
            |ui, editor: &mut EditorApp| {
                let mensajes = rod_app::ui::texto::mostrar(ui, editor, &ES);
                for mensaje in mensajes {
                    rod_app::editor_app::update(editor, mensaje);
                }
            },
            app,
        );
    h.run();
    h.get_by_role(egui::accesskit::Role::TextInput).click();
    h.run_steps(2);
    h.input_mut().events.push(egui::Event::Key {
        key: egui::Key::ArrowDown,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::default(),
    });
    h.run_steps(2);

    assert!(
        !h.state().texto.manual,
        "ciclar en suave no debe pasar a duro"
    );
    let segundo =
        rod_app::editor_app::EstadoTexto::objetivo(h.state()).expect("sigue habiendo objetivo");
    assert_ne!(segundo, primero, "la flecha debe pasar al otro solapado");
}

#[test]
fn campo_crece_a_tres_lineas_y_empuja_timeline() {
    let mut app = editor();
    app.texto.lineas = 3;
    let medidas = rod_app::ui::editor::MedidasEditor::default();
    let alto = rod_app::ui::editor::alto_timeline(&app, &medidas, tema::ANIMACION, 1440.0);
    assert_eq!(app.texto.lineas, 3);
    assert!(
        alto <= medidas.alto_timeline - 2.0 * tema::ALTO_BARRA_TEXTO + 0.001,
        "alto={alto}, base={}",
        medidas.alto_timeline
    );
    let _ = &ES;
}
