//! Regresiones del kit: iconos sin tofu y pestanas pulsables.

use egui_kittest::kittest::Queryable;
use rod_app::editor_app::Panel;

#[test]
fn todos_los_iconos_existen_en_la_fuente() {
    use rod_app::ui::kit::{Icono, glifo};

    let bytes = egui_phosphor::Variant::Regular.font_bytes();
    let cara = ttf_parser::Face::parse(bytes, 0).expect("fuente válida");
    for icono in Icono::TODAS {
        let texto = glifo(*icono);
        let mut chars = texto.chars();
        let c = chars.next().expect("un glifo");
        assert!(chars.next().is_none(), "{icono:?} debe ser un solo glifo");
        assert!(
            cara.glyph_index(c).is_some(),
            "{icono:?} no está en la fuente"
        );
    }
}

#[test]
fn tab_bar_devuelve_la_pestana_pulsada() {
    let pulsada = std::cell::Cell::new(None);
    let mut harness = egui_kittest::Harness::builder().build_ui(|ui| {
        if let Some(p) = rod_app::ui::kit::tab_bar(
            ui,
            &[(Panel::Hablantes, "Hablantes", Some(3))],
            Panel::Subtitulos,
        ) {
            pulsada.set(Some(p));
        }
    });
    harness.get_by_label("Hablantes").click();
    harness.run();
    assert_eq!(pulsada.get(), Some(Panel::Hablantes));
}

#[test]
fn boton_con_variante_es_accesible_por_su_texto_sin_el_glifo() {
    use rod_app::ui::kit::{Icono, VarianteBoton};

    let pulsado = std::cell::Cell::new(false);
    let mut harness = egui_kittest::Harness::builder().build_ui(|ui| {
        if rod_app::ui::kit::boton(ui, "Guardar", Some(Icono::Guardar), VarianteBoton::Primario)
            .clicked()
        {
            pulsado.set(true);
        }
    });
    harness.get_by_label("Guardar").click();
    harness.run();
    assert!(pulsado.get());
}

#[test]
fn campo_linea_es_localizable_por_su_hint() {
    let mut harness = egui_kittest::Harness::builder().build_ui_state(
        |ui, valor: &mut String| {
            rod_app::ui::kit::campo_linea(ui, valor, "Buscar texto", 160.0);
        },
        String::new(),
    );
    harness.get_by_label("Buscar texto").click();
    harness.run();
    assert!(harness.state().is_empty());
}

#[test]
fn menu_boton_abre_y_publica_la_opcion() {
    let elegida = std::cell::Cell::new(false);
    let mut harness = egui_kittest::Harness::builder().build_ui(|ui| {
        rod_app::ui::kit::menu_boton(ui, "Más acciones", |ui| {
            if ui.button("Duplicar").clicked() {
                elegida.set(true);
            }
        });
    });
    harness.get_by_label("Más acciones").click();
    harness.run();
    harness.get_by_label("Duplicar").click();
    harness.run();
    assert!(elegida.get());
}
