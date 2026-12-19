use egui_kittest::kittest::Queryable;
use rod_app::editor_app::EditorApp;
use rod_app::textos::ES;

const VIDEO: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../testdata/clip-15s-2audio.mp4"
);

fn app() -> EditorApp {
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
    for n in 0..6 {
        proyecto.captions.push(rod_core::Caption {
            id: format!("c{n}"),
            inicio: n as f64 * 2.0,
            fin: n as f64 * 2.0 + 0.8,
            texto: format!("L{n}"),
            hablante_id: Some(format!("h{}", n % 2)),
        });
    }
    EditorApp::desde_proyecto_en(proyecto, None, 0.0, &std::env::temp_dir()).unwrap()
}

#[test]
fn el_gutter_muestra_el_keybind_junto_al_nombre_del_hablante() {
    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1000.0, 700.0))
        .build_ui_state(
            |ui, app: &mut EditorApp| {
                let msgs = rod_app::ui::timeline::mostrar(ui, app, &ES);
                for m in msgs {
                    rod_app::editor_app::update(app, m);
                }
            },
            app(),
        );
    h.run();
    let textos: Vec<String> = h
        .output()
        .shapes
        .iter()
        .filter_map(|forma| match &forma.shape {
            egui::Shape::Text(texto) => Some(texto.galley.text().to_owned()),
            _ => None,
        })
        .collect();
    assert!(
        textos.iter().any(|texto| texto == "H0"),
        "el gutter muestra el nombre: {textos:?}"
    );
    assert!(textos.iter().any(|texto| texto == "H1"), "{textos:?}");
    // El keybind va en su propia cajita, como texto aparte del nombre.
    assert!(textos.iter().any(|texto| texto == "1"), "{textos:?}");
    assert!(textos.iter().any(|texto| texto == "2"), "{textos:?}");
    // La franja sin asignar no es un hablante: va al final y sin número.
    let sin_asignar = textos
        .iter()
        .position(|texto| texto == ES.sin_asignar)
        .expect("la franja sin asignar se pinta");
    let ultimo_hablante = textos
        .iter()
        .position(|texto| texto == "H1")
        .expect("los hablantes se pintan");
    assert!(sin_asignar > ultimo_hablante, "{textos:?}");
}

#[test]
fn clic_en_el_minimapa_reencuadra_la_vista() {
    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1000.0, 700.0))
        .build_ui_state(
            |ui, app: &mut EditorApp| {
                let msgs = rod_app::ui::timeline::mostrar(ui, app, &ES);
                for m in msgs {
                    rod_app::editor_app::update(app, m);
                }
            },
            app(),
        );
    h.run();
    // Zoom dentro: la ventana visible es media duración.
    let _ =
        rod_app::editor_app::update(h.state_mut(), rod_app::editor_app::MensajeEditor::Zoom(2.0));
    h.run();

    let x_ventana = |h: &egui_kittest::Harness<EditorApp>| {
        h.output()
            .shapes
            .iter()
            .filter_map(|forma| match &forma.shape {
                egui::Shape::Rect(rect)
                    if rect.fill
                        == rod_app::ui::tema::mezclar(
                            rod_app::ui::tema::ACENTO,
                            rod_app::ui::tema::FONDO,
                            0.85,
                        ) =>
                {
                    Some(rect.rect.min.x)
                }
                _ => None,
            })
            .next()
            .expect("la ventana del minimapa se pinta")
    };
    let antes = x_ventana(&h);

    // La barra del minimapa va a ras del fondo: en 700 px de alto, 684..700.
    h.input_mut()
        .events
        .push(egui::Event::PointerMoved(egui::pos2(900.0, 692.0)));
    h.step();
    h.input_mut().events.push(egui::Event::PointerButton {
        pos: egui::pos2(900.0, 692.0),
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: egui::Modifiers::default(),
    });
    h.step();
    h.input_mut().events.push(egui::Event::PointerButton {
        pos: egui::pos2(900.0, 692.0),
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::default(),
    });
    h.run();

    assert!(
        x_ventana(&h) > antes + 100.0,
        "clicar el minimapa reencuadra la ventana a la derecha"
    );
}

#[test]
fn clic_en_la_regla_busca_aunque_haya_un_clip_debajo() {
    // Con zoom, c0 (fila 0) ocupa buena parte del eje. Un clic en la regla
    // debe buscar tiempo, no agarrar el clip que hay debajo.
    let mut app = app();
    let _ = rod_app::editor_app::update(&mut app, rod_app::editor_app::MensajeEditor::Zoom(10.0));
    let (tiempo, seleccion, _, _, _) = clic_con(app, 120.0, 13.0);
    assert!(
        seleccion.is_empty(),
        "la regla no agarra clips: {seleccion:?}"
    );
    assert!(tiempo > 0.0, "busca bajo el cursor: {tiempo}");
}

#[test]
fn las_etiquetas_de_tiempo_van_centradas_en_su_marca_y_sin_time() {
    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1000.0, 700.0))
        .build_ui_state(
            |ui, app: &mut EditorApp| {
                let msgs = rod_app::ui::timeline::mostrar(ui, app, &ES);
                for m in msgs {
                    rod_app::editor_app::update(app, m);
                }
            },
            app(),
        );
    h.run();
    let mut marcas = Vec::new();
    let mut etiquetas = Vec::new();
    let mut origen = f32::INFINITY;
    for forma in &h.output().shapes {
        match &forma.shape {
            egui::Shape::LineSegment { points, .. }
                if points[0].x == points[1].x && points[0].y < rod_app::timeline::ALTO_REGLA =>
            {
                marcas.push(points[0].x);
            }
            egui::Shape::LineSegment { points, .. } if points[0].y == points[1].y => {
                origen = origen.min(points[0].x.min(points[1].x));
            }
            egui::Shape::Text(texto) if texto.pos.y < rod_app::timeline::ALTO_REGLA => {
                etiquetas.push((
                    texto.galley.text().to_owned(),
                    texto.pos.x,
                    texto.galley.size().x,
                ));
            }
            _ => {}
        }
    }
    assert!(!etiquetas.is_empty(), "la regla pinta segundos");
    // El eje arranca tras el gutter; el margen del panel se toma del separador
    // de fila (empieza en el origen del timeline), no de un literal.
    let area_min = origen + rod_app::ui::tema::ANCHO_GUTTER;
    for (texto, izquierda, ancho) in &etiquetas {
        assert!(
            !texto.eq_ignore_ascii_case(ES.tiempo),
            "TIME no aporta: {texto}"
        );
        // La marca más cercana al centro de la etiqueta.
        let centro = izquierda + ancho / 2.0;
        let marca = marcas
            .iter()
            .copied()
            .min_by(|a, b| (a - centro).abs().total_cmp(&(b - centro).abs()))
            .expect("hay marcas");
        // Centrada sobre su línea; en el borde izquierdo se pega a la orilla.
        let esperado = (marca - ancho / 2.0).max(area_min);
        assert!(
            (izquierda - esperado).abs() < 1.0,
            "«{texto}» no está centrada en su marca: izquierda {izquierda}, esperado {esperado}"
        );
    }
}

#[test]
fn el_separador_de_fila_cruza_el_gutter() {
    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1000.0, 700.0))
        .build_ui_state(
            |ui, app: &mut EditorApp| {
                let msgs = rod_app::ui::timeline::mostrar(ui, app, &ES);
                for m in msgs {
                    rod_app::editor_app::update(app, m);
                }
            },
            app(),
        );
    h.run();
    let ancho_gutter = rod_app::ui::tema::ANCHO_GUTTER;
    let horizontales: Vec<(f32, f32, f32)> = h
        .output()
        .shapes
        .iter()
        .filter_map(|forma| match &forma.shape {
            egui::Shape::LineSegment { points, .. } if points[0].y == points[1].y => Some((
                points[0].x.min(points[1].x),
                points[0].x.max(points[1].x),
                points[0].y,
            )),
            _ => None,
        })
        .collect();
    let cruza = horizontales
        .iter()
        .any(|&(izquierda, derecha, _)| izquierda < ancho_gutter && derecha > ancho_gutter);
    assert!(
        cruza,
        "el separador de fila debe empezar en el gutter: {horizontales:?}"
    );
}

#[test]
fn la_tecla_del_hablante_se_edita_desde_su_cajita() {
    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1000.0, 700.0))
        .build_ui_state(
            |ui, app: &mut EditorApp| {
                let msgs = rod_app::ui::timeline::mostrar(ui, app, &ES);
                for m in msgs {
                    rod_app::editor_app::update(app, m);
                }
            },
            app(),
        );
    h.run();
    // La tecla de h0 es «1» y vive en una cajita pulsable del gutter.
    h.get_by_role_and_label(egui::accesskit::Role::Button, "1")
        .click();
    h.run_steps(2);
    // Editar ahí: el campo aparece en el mismo sitio.
    h.get_by_role(egui::accesskit::Role::TextInput);
    h.input_mut().events.push(egui::Event::Text("7".into()));
    h.step();
    h.input_mut().events.push(egui::Event::Key {
        key: egui::Key::Enter,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::default(),
    });
    h.run_steps(2);
    assert_eq!(h.state().proyecto().hablantes[0].tecla, "7");
}

fn clic_sin_arrastre(x: f32, y: f32) -> (f64, Vec<String>, bool) {
    let (tiempo, seleccion, pendiente, _, _) = clic_con(app(), x, y);
    (tiempo, seleccion, pendiente)
}

fn clic_con(app: EditorApp, x: f32, y: f32) -> (f64, Vec<String>, bool, bool, Vec<(f64, f64)>) {
    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1000.0, 700.0))
        .build_ui_state(
            |ui, app: &mut EditorApp| {
                let msgs = rod_app::ui::timeline::mostrar(ui, app, &ES);
                for m in msgs {
                    rod_app::editor_app::update(app, m);
                }
            },
            app,
        );
    h.run();
    h.input_mut()
        .events
        .push(egui::Event::PointerMoved(egui::pos2(x, y)));
    h.step();
    h.input_mut().events.push(egui::Event::PointerButton {
        pos: egui::pos2(x, y),
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: egui::Modifiers::default(),
    });
    h.step();
    h.input_mut().events.push(egui::Event::PointerButton {
        pos: egui::pos2(x, y),
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::default(),
    });
    h.step();
    (
        h.state().tiempo_ui(),
        h.state().seleccion().to_vec(),
        h.state().frame_pendiente,
        h.state().texto.manual,
        h.state()
            .proyecto()
            .captions
            .iter()
            .map(|caption| (caption.inicio, caption.fin))
            .collect(),
    )
}

type ResultadoArrastre = (f64, Vec<(f64, f64)>, Vec<String>);

fn arrastrar(x0: f32, y0: f32, x1: f32, y1: f32) -> ResultadoArrastre {
    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1000.0, 700.0))
        .build_ui_state(
            |ui, app: &mut EditorApp| {
                let msgs = rod_app::ui::timeline::mostrar(ui, app, &ES);
                for m in msgs {
                    rod_app::editor_app::update(app, m);
                }
            },
            app(),
        );
    h.run();
    h.input_mut()
        .events
        .push(egui::Event::PointerMoved(egui::pos2(x0, y0)));
    h.step();
    h.input_mut().events.push(egui::Event::PointerButton {
        pos: egui::pos2(x0, y0),
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: egui::Modifiers::default(),
    });
    h.step();
    // Salto único, como un gesto rápido real: egui declara el arrastre
    // cuando el puntero ya se movió >6 px, lejos del punto de pulsación.
    h.input_mut()
        .events
        .push(egui::Event::PointerMoved(egui::pos2(x1, y1)));
    h.step();
    h.input_mut().events.push(egui::Event::PointerButton {
        pos: egui::pos2(x1, y1),
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::default(),
    });
    h.step();
    h.run();
    (
        h.state().tiempo_ui(),
        h.state()
            .proyecto()
            .captions
            .iter()
            .map(|caption| (caption.inicio, caption.fin))
            .collect(),
        h.state().seleccion().to_vec(),
    )
}

#[test]
fn clic_en_la_franja_sin_asignar_busca_si_no_toca_un_clip() {
    let mut proyecto = rod_core::Proyecto::nuevo(VIDEO);
    proyecto.captions.push(rod_core::Caption {
        id: "c0".into(),
        inicio: 0.0,
        fin: 0.8,
        texto: "sin asignar".into(),
        hablante_id: None,
    });
    let app = EditorApp::desde_proyecto_en(proyecto, None, 0.0, &std::env::temp_dir()).unwrap();
    // y=42: centro de la franja fina (32 px) que arranca bajo la regla en 26.
    let (tiempo, seleccion, _, _, _) = clic_con(app, 400.0, 42.0);
    assert!(tiempo > 0.1, "clicar un hueco de la franja busca: {tiempo}");
    assert!(seleccion.is_empty(), "{seleccion:?}");
}

#[test]
fn clic_sin_arrastre_busca_el_tiempo_bajo_el_cursor() {
    let (tiempo, _, pendiente) = clic_sin_arrastre(400.0, 54.0);
    assert!(tiempo > 1.0, "el clic no movió el playhead: {tiempo}");
    assert!(pendiente, "el seek en pausa debe pedir otro frame");
}

#[test]
fn clic_sobre_un_clip_lo_selecciona_en_modo_duro() {
    // En duro (con la selección tomada a mano), clicar otro clip lo selecciona.
    let (_, seleccion, _) = clic_sin_arrastre_en_duro(125.0, 54.0);
    assert_eq!(seleccion, vec!["c0".to_owned()]);
}

fn clic_sin_arrastre_en_duro(x: f32, y: f32) -> (f64, Vec<String>, bool) {
    let mut app = app();
    // Selección tomada a mano (modo duro) antes del clic.
    let _ = rod_app::editor_app::update(
        &mut app,
        rod_app::editor_app::MensajeEditor::Seleccionar("c1".into()),
    );
    let (tiempo, seleccion, pendiente, _, _) = clic_con(app, x, y);
    (tiempo, seleccion, pendiente)
}

#[test]
fn clic_sobre_un_clip_en_suave_lo_fija() {
    // En suave, un clic (pulsar y soltar sin arrastrar) sobre un clip sí lo
    // fija: pasa a duro con ese clip seleccionado. Arrastrar no.
    let (_, seleccion, _, manual, _) = clic_con(app(), 125.0, 54.0);
    assert_eq!(
        seleccion,
        vec!["c0".to_owned()],
        "el clic sin arrastre fija el clip"
    );
    assert!(manual, "el clic pasa a modo duro");
}

/// Arrastrar el borde derecho de c0 (0–0,8 s en pantalla ≈ x 104–151) lo
/// redimensiona; el playhead no debe seguir al ratón.
#[test]
fn arrastrar_el_borde_redimensiona_sin_mover_el_playhead() {
    let (tiempo, tiempos, _) = arrastrar(149.0, 54.0, 271.0, 54.0);
    assert!(
        tiempos[0].1 > 2.0,
        "el borde derecho no se redimensionó: fin {}",
        tiempos[0].1
    );
    assert!(
        tiempo < 0.2,
        "el playhead siguió al ratón durante el redimensionado: {tiempo}"
    );
}

/// Arrastrar el cuerpo de c0 mueve el clip, no el playhead.
#[test]
fn arrastrar_el_cuerpo_mueve_el_clip_sin_mover_el_playhead() {
    let (tiempo, tiempos, _) = arrastrar(125.0, 54.0, 225.0, 54.0);
    assert!(
        tiempos[0].0 > 1.0,
        "el clip no se movió: inicio {}",
        tiempos[0].0
    );
    assert!(
        tiempo < 0.2,
        "el playhead siguió al ratón durante el movimiento: {tiempo}"
    );
}

/// Arrastrar sobre el fondo (hueco del carril) sí mueve el playhead.
#[test]
fn arrastrar_sobre_el_fondo_mueve_el_playhead() {
    let (tiempo, tiempos, _) = arrastrar(400.0, 54.0, 500.0, 54.0);
    assert!(
        tiempo > 2.0,
        "el scrub sobre el fondo no movió el playhead: {tiempo}"
    );
    assert!(
        (tiempos[0].1 - 0.8).abs() < 1e-6,
        "el scrub no debe tocar los clips: fin {}",
        tiempos[0].1
    );
}

/// Clic en el fondo con una línea seleccionada: deselecciona y suelta la
/// selección manual, para que mande el método de editar bajo el playhead.
#[test]
fn clic_en_el_fondo_deselecciona() {
    let mut app = app();
    let _ = rod_app::editor_app::update(
        &mut app,
        rod_app::editor_app::MensajeEditor::Seleccionar("c0".into()),
    );
    let (tiempo, seleccion, _, manual, _) = clic_con(app, 400.0, 54.0);
    assert!(tiempo > 1.0, "el clic en el fondo debe buscar: {tiempo}");
    assert!(
        seleccion.is_empty(),
        "el clic en el fondo debe deseleccionar: {seleccion:?}"
    );
    assert!(!manual, "la selección manual debe soltarse");
}
