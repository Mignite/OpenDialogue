use egui_kittest::kittest::Queryable;
use rod_app::comandos::MapaAtajos;
use rod_app::editor_app::EditorApp;
use rod_app::textos::ES;

#[test]
fn dropdown_de_velocidad_tiene_ancho_definido() {
    assert_eq!(
        rod_app::ui::transporte::ancho_dropdown(),
        rod_app::ui::tema::ANCHO_DROPDOWN_VELOCIDAD
    );
    assert_eq!(rod_app::ui::transporte::ancho_dropdown(), 56.0);
}

#[test]
fn el_grupo_derecho_cabe_en_la_reserva_del_campo() {
    // El campo reserva el sitio exacto del grupo: ni el CPS se pega al
    // altavoz ni sobra hueco muerto entre ellos.
    assert!(
        rod_app::ui::transporte::ancho_grupo_derecho()
            <= rod_app::ui::texto::ancho_reservado_derecha()
    );
}

#[test]
fn el_grupo_derecho_no_lleva_divisores() {
    let video = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../testdata/clip-15s-2audio.mp4"
    );
    let app = EditorApp::desde_proyecto_en(
        rod_core::Proyecto::nuevo(video),
        None,
        0.0,
        &std::env::temp_dir(),
    )
    .expect("abre el clip de prueba");
    use rod_app::ui::tema;
    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1440.0, 56.0))
        .build_ui_state(
            |ui, editor: &mut EditorApp| {
                rod_app::ui::transporte::mostrar(ui, editor, &ES, &MapaAtajos::por_defecto());
            },
            app,
        );
    h.run();
    let divisores = h
        .output()
        .shapes
        .iter()
        .filter(|forma| {
            let egui::Shape::Rect(rect) = &forma.shape else {
                return false;
            };
            (rect.rect.width() - tema::GROSOR_BORDE).abs() < 0.01
                && (rect.rect.height() - tema::ALTO_CONTROL).abs() < 0.01
                && rect.fill == tema::BORDE
        })
        .count();
    assert_eq!(
        divisores, 0,
        "el grupo derecho se separa con espacios, no con líneas"
    );
}

#[test]
fn el_espaciado_entre_cps_audio_y_velocidad_es_consistente() {
    let video = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../testdata/clip-15s-2audio.mp4"
    );
    let app = EditorApp::desde_proyecto_en(
        rod_core::Proyecto::nuevo(video),
        None,
        0.0,
        &std::env::temp_dir(),
    )
    .expect("abre el clip de prueba");
    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1440.0, 56.0))
        .build_ui_state(
            |ui, editor: &mut EditorApp| {
                rod_app::ui::transporte::mostrar(ui, editor, &ES, &MapaAtajos::por_defecto());
            },
            app,
        );
    h.run();
    use rod_app::ui::tema;
    let cps = h.get_by_label("0.0 CPS").rect();
    let audio = h
        .get_by_role_and_label(
            egui::accesskit::Role::Button,
            rod_app::ui::kit::glifo(rod_app::ui::kit::Icono::Volumen),
        )
        .rect();
    let combos: Vec<_> = h
        .query_all_by_role(egui::accesskit::Role::ComboBox)
        .collect();
    assert_eq!(combos.len(), 1, "solo la velocidad queda como desplegable");
    let velocidad = combos[0].rect();
    for (nombre, izquierda, derecha) in [
        ("CPS → audio", cps, audio),
        ("audio → velocidad", audio, velocidad),
    ] {
        let separacion = derecha.min.x - izquierda.max.x;
        assert!(
            (separacion - tema::ESP_8).abs() < 0.5,
            "{nombre}: {separacion} px, se esperaban {}",
            tema::ESP_8
        );
    }
    // Margen del panel descontado con el primer control de la fila (el mismo
    // margen a ambos lados): a la derecha de la velocidad quedan 8 px.
    let margen = h
        .get_by_role_and_label(egui::accesskit::Role::Button, ES.inicio_transporte)
        .rect()
        .min
        .x;
    let aire = 1440.0 - velocidad.max.x - margen;
    assert!(
        (aire - tema::ESP_8).abs() < 0.5,
        "aire a la derecha de la velocidad: {aire} px"
    );
}

#[test]
fn el_timecode_sale_de_format_time_y_hay_controles() {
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
    .expect("abre el clip de prueba");
    app.set_position(19.48);
    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1440.0, 900.0))
        .build_ui_state(
            |ui, editor: &mut EditorApp| {
                rod_app::ui::transporte::mostrar(ui, editor, &ES, &MapaAtajos::por_defecto());
            },
            app,
        );
    h.run();
    h.get_by_label(&rod_app::ui::texto::tiempo(19.48));
    // El nombre accesible del Play es el texto del comando, no su glifo.
    let reproducir = ES.comando(rod_app::comandos::Comando::ReproducirPausa);
    assert!(h.query_all_by_label(reproducir).count() >= 1);
}

#[test]
fn la_pista_de_audio_vive_en_el_menu_del_altavoz() {
    let video = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../testdata/clip-15s-2audio.mp4"
    );
    let pista = rod_player::Player::open_sin_audio(video)
        .expect("abre el clip")
        .audio_tracks()
        .first()
        .expect("el clip tiene audio")
        .label
        .clone();
    let app = EditorApp::desde_proyecto_en(
        rod_core::Proyecto::nuevo(video),
        None,
        0.0,
        &std::env::temp_dir(),
    )
    .expect("abre el clip de prueba");
    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1440.0, 900.0))
        .build_ui_state(
            |ui, editor: &mut EditorApp| {
                rod_app::ui::transporte::mostrar(ui, editor, &ES, &MapaAtajos::por_defecto());
            },
            app,
        );
    h.run();

    // La pista ya no es un desplegable aparte: solo queda la velocidad.
    let combos: Vec<_> = h
        .query_all_by_role(egui::accesskit::Role::ComboBox)
        .collect();
    assert_eq!(combos.len(), 1, "solo el desplegable de velocidad");
    h.get_by_role_and_label(
        egui::accesskit::Role::Button,
        rod_app::ui::kit::glifo(rod_app::ui::kit::Icono::Volumen),
    )
    .click();
    h.run();
    // El menú del altavoz trae la pista y el volumen, sin sacar el slider a la fila.
    h.get_by_label(&pista);
    assert!(
        h.query_all_by_role(egui::accesskit::Role::Slider).count() >= 1,
        "el popup del altavoz debe traer el slider vertical"
    );
    // El follow playhead vive en la timeline; aquí solo estaba duplicado.
    assert_eq!(
        h.query_all_by_label(rod_app::ui::kit::glifo(rod_app::ui::kit::Icono::Objetivo))
            .count(),
        0
    );
}
