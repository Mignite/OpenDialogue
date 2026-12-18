//! Regresiones del scroll del timeline: al desplazar las pistas, el audio
//! fijo no se mueve y nada se pinta sobre la regla ni sobre la barra de
//! herramientas; y dos captions solapados en el mismo carril no enciman sus
//! etiquetas.

use egui_kittest::Harness;
use rod_app::editor_app::{EditorApp, MensajeEditor};
use rod_app::textos::EN;
use rod_app::timeline::Mensaje;

const VIDEO: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../testdata/clip-15s-2audio.mp4"
);

fn editor(hablantes: usize, captions: Vec<rod_core::Caption>) -> EditorApp {
    let mut proyecto = rod_core::Proyecto::nuevo(VIDEO);
    for i in 0..hablantes {
        proyecto.hablantes.push(rod_core::Hablante {
            id: format!("h{i}"),
            nombre: format!("Hablante {i}"),
            tecla: (i + 1).to_string(),
            color: String::new(),
            preset_id: None,
        });
    }
    proyecto.captions = captions;
    let mut editor =
        EditorApp::desde_proyecto_en(proyecto, None, 0.0, &std::env::temp_dir()).expect("abre");
    rod_app::editor_app::update(&mut editor, MensajeEditor::Timeline(Mensaje::Ancho(1400.0)));
    editor
}

fn caption(id: &str, inicio: f64, fin: f64, texto: &str, hablante: &str) -> rod_core::Caption {
    rod_core::Caption {
        id: id.into(),
        inicio,
        fin,
        texto: texto.into(),
        hablante_id: Some(hablante.into()),
    }
}

/// Textos dibujados en el último frame, con su rect en coordenadas del panel.
fn textos_de(h: &egui_kittest::Harness<'_, EditorApp>) -> Vec<(String, egui::Rect)> {
    h.output()
        .shapes
        .iter()
        .filter_map(|recorte| {
            if let egui::Shape::Text(texto) = &recorte.shape {
                Some((
                    texto.galley.job.text.clone(),
                    texto.galley.rect.translate(texto.pos.to_vec2()),
                ))
            } else {
                None
            }
        })
        .collect()
}

fn pisan(a: egui::Rect, b: egui::Rect) -> bool {
    a.shrink(0.5).intersects(b.shrink(0.5))
}

fn assert_sin_solapes(textos: &[(String, egui::Rect)]) {
    for i in 0..textos.len() {
        for j in (i + 1)..textos.len() {
            if textos[i].0.is_empty() || textos[j].0.is_empty() {
                continue;
            }
            assert!(
                !pisan(textos[i].1, textos[j].1),
                "textos encimados: {:?} {:?} con {:?} {:?}",
                textos[i].0,
                textos[i].1,
                textos[j].0,
                textos[j].1
            );
        }
    }
}

fn buscar<'a>(textos: &'a [(String, egui::Rect)], etiqueta: &str) -> &'a egui::Rect {
    &textos
        .iter()
        .find(|(texto, _)| texto == etiqueta)
        .unwrap_or_else(|| panic!("no se dibujó {etiqueta:?}"))
        .1
}

/// Misma composición que el panel inferior real: barra de herramientas y
/// timeline en el mismo `Ui`, con scroll de pistas aplicado.
fn harness_con_scroll(scroll: f32, editor: EditorApp) -> egui_kittest::Harness<'static, EditorApp> {
    let mut editor = editor;
    rod_app::editor_app::update(&mut editor, MensajeEditor::ScrollPistas(scroll));
    let mut h = Harness::builder()
        .with_size(egui::vec2(1500.0, 260.0))
        .build_ui_state(
            |ui, estado: &mut EditorApp| {
                let mut medidas = rod_app::ui::editor::MedidasEditor::default();
                let _ = rod_app::ui::timeline::toolbar(ui, estado, &EN, &mut medidas);
                let _ = rod_app::ui::timeline::mostrar(ui, estado, &EN);
            },
            editor,
        );
    rod_app::ui::tema::aplicar(&h.ctx);
    h.run();
    h
}

#[test]
fn al_desplazar_las_pistas_el_audio_no_se_sube_a_la_barra() {
    let captions = (0..24)
        .map(|i| {
            let inicio = i as f64 * 2.0;
            caption(
                &format!("c{i}"),
                inicio,
                inicio + 1.8,
                &format!("Texto de la línea {i}"),
                &format!("h{}", i % 4),
            )
        })
        .collect();
    // Una fila de pista (56 px): en el bug, el nombre del audio quedaba
    // centrado sobre la barra de herramientas.
    let h = harness_con_scroll(56.0, editor(4, captions));
    let textos = textos_de(&h);
    // Mientras el hilo analiza, la etiqueta es «Audio…»: vale el prefijo.
    let audio = *textos
        .iter()
        .find(|(texto, _)| texto.starts_with(EN.pista_audio))
        .map(|(_, rect)| rect)
        .expect("la fila de audio se dibuja");
    let barra = *buscar(&textos, &EN.timeline.to_uppercase());
    let regla = *buscar(&textos, &EN.tiempo.to_uppercase());
    assert!(
        !pisan(audio, barra),
        "el audio se pintó sobre la barra: {audio:?} vs {barra:?}"
    );
    assert!(
        audio.min.y > regla.max.y,
        "el audio quedó sobre la regla: {audio:?} vs {regla:?}"
    );
    assert_sin_solapes(&textos);
}

#[test]
fn captions_solapados_en_el_mismo_carril_no_enciman_sus_etiquetas() {
    let captions = vec![
        caption("c1", 0.0, 10.0, "Primera etiqueta solapada", "h0"),
        caption("c2", 0.0, 10.0, "Segunda etiqueta solapada", "h0"),
    ];
    let h = harness_con_scroll(0.0, editor(1, captions));
    let textos = textos_de(&h);
    assert_sin_solapes(&textos);
}
