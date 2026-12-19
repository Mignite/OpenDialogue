use egui_kittest::kittest::Queryable;
use rod_app::comandos::{Comando, MapaAtajos};
use rod_app::textos::{EN, ES};
use rod_app::ui::chrome::{self, EstadoCabecera};

fn cabecera() -> egui_kittest::Harness<'static, ()> {
    let mut harness = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1440.0, 900.0))
        .build_state(
            |ctx, ()| {
                let _ = chrome::mostrar(
                    ctx,
                    &ES,
                    &MapaAtajos::por_defecto(),
                    EstadoCabecera {
                        en_inicio: true,
                        proyecto: None,
                        sucio: false,
                        sin_asignar: 0,
                    },
                );
            },
            (),
        );
    rod_app::ui::tema::aplicar(&harness.ctx);
    harness.run();
    harness
}

fn comandos_de_vista(harness: &egui_kittest::Harness<'_, ()>) -> Vec<egui::ViewportCommand> {
    harness
        .output()
        .viewport_output
        .get(&egui::ViewportId::ROOT)
        .map(|vista| vista.commands.clone())
        .unwrap_or_default()
}

#[test]
fn estado_guardado_lleva_punto() {
    assert_eq!(
        rod_app::ui::chrome::color_punto_estado(true),
        rod_app::ui::tema::AMBAR
    );
    assert_eq!(
        rod_app::ui::chrome::color_punto_estado(false),
        rod_app::ui::tema::TEXTO_2
    );
}

#[test]
fn la_cabecera_cuenta_los_sin_asignar() {
    assert_eq!(chrome::contador_sin_asignar(0, &ES), None);
    assert_eq!(
        chrome::contador_sin_asignar(3, &ES).as_deref(),
        Some("3 Sin asignar")
    );

    let mut harness = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1440.0, 900.0))
        .build_state(
            |ctx, ()| {
                // El primer frame corre al construir el harness: las fuentes
                // con nombre tienen que estar antes de pintar el título.
                rod_app::ui::tema::aplicar(ctx);
                let _ = chrome::mostrar(
                    ctx,
                    &ES,
                    &MapaAtajos::por_defecto(),
                    EstadoCabecera {
                        en_inicio: false,
                        proyecto: Some("mi proyecto"),
                        sucio: false,
                        sin_asignar: 3,
                    },
                );
            },
            (),
        );
    harness.run();
    let textos: Vec<String> = harness
        .output()
        .shapes
        .iter()
        .filter_map(|recorte| match &recorte.shape {
            egui::Shape::Text(texto) => Some(texto.galley.job.text.clone()),
            _ => None,
        })
        .collect();
    assert!(
        textos.iter().any(|texto| texto == "3 Sin asignar"),
        "{textos:?}"
    );
}

#[test]
fn el_menu_muestra_los_atajos_en_la_columna_derecha() {
    let mut harness = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1440.0, 900.0))
        .build_ui(|ui| {
            rod_app::ui::chrome::mostrar_menu_para_test(ui, &ES, &MapaAtajos::por_defecto());
        });
    harness.get_by_label("Archivo").click();
    harness.run();
    // Columna de atajos a la derecha, alineada con la etiqueta.
    harness.get_by_label("Guardar");
    assert_eq!(harness.query_all_by_label("Ctrl+S").count(), 1);
}

#[test]
fn el_menu_importar_ofrece_srt_ass_y_autosubs() {
    let mut harness = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1440.0, 900.0))
        .build_ui(|ui| {
            rod_app::ui::chrome::mostrar_menu_para_test(ui, &ES, &MapaAtajos::por_defecto());
        });
    harness.get_by_label("Importar").click();
    harness.run();
    for etiqueta in ["Importar SRT…", "Importar ASS…", "Importar auto-subs…"] {
        harness.get_by_label(etiqueta);
    }
}

#[test]
fn el_menu_archivo_ofrece_volver_al_inicio_en_ambos_idiomas() {
    for (textos, seccion, etiqueta) in [
        (&ES, ES.seccion_archivo, "Volver al menú"),
        (&EN, EN.seccion_archivo, "Back to menu"),
    ] {
        let mut harness = egui_kittest::Harness::builder()
            .with_size(egui::vec2(1440.0, 900.0))
            .build_ui(|ui| {
                rod_app::ui::chrome::mostrar_menu_para_test(ui, textos, &MapaAtajos::por_defecto());
            });
        harness.get_by_label(seccion).click();
        harness.run();
        harness.get_by_label(etiqueta);
    }
}

#[test]
fn el_menu_archivo_ofrece_nuevo_proyecto_en_ambos_idiomas() {
    for (textos, seccion, etiqueta) in [
        (&ES, ES.seccion_archivo, "Nuevo proyecto"),
        (&EN, EN.seccion_archivo, "New project"),
    ] {
        let mut harness = egui_kittest::Harness::builder()
            .with_size(egui::vec2(1440.0, 900.0))
            .build_ui(|ui| {
                rod_app::ui::chrome::mostrar_menu_para_test(ui, textos, &MapaAtajos::por_defecto());
            });
        harness.get_by_label(seccion).click();
        harness.run();
        harness.get_by_label(etiqueta);
    }
}

#[test]
fn el_menu_importar_devuelve_el_comando_elegido() {
    let elegido = std::cell::Cell::new(false);
    let mut harness = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1440.0, 900.0))
        .build_ui(|ui| {
            if rod_app::menu::mostrar(ui, false, &ES, &MapaAtajos::por_defecto())
                == Some(Comando::CargarSrt)
            {
                elegido.set(true);
            }
        });
    harness.get_by_label("Importar").click();
    harness.run();
    harness.get_by_label("Importar SRT…").click();
    harness.run();
    assert!(elegido.get(), "el clic debe publicar CargarSrt");
}

#[test]
fn la_cabecera_solo_lleva_los_tres_controles_de_ventana() {
    let harness = cabecera();
    // Ajustes vive en Editar; el engranaje de la cabecera se retiró.
    assert_eq!(
        harness
            .query_all_by_label(rod_app::ui::kit::glifo(rod_app::ui::kit::Icono::Ajustes))
            .count(),
        0
    );
    for tooltip in [ES.minimizar, ES.maximizar, ES.cerrar_ventana] {
        harness.get_by_label(tooltip);
    }
}

#[test]
fn arrastrar_la_cabecera_emite_start_drag() {
    let mut h = cabecera();
    let centro = h.get_by_label(ES.arrastrar_ventana).rect().center();
    let destino = centro + egui::vec2(60.0, 40.0);
    let mut enviados = Vec::new();
    h.input_mut().events.push(egui::Event::PointerMoved(centro));
    h.step();
    h.input_mut().events.push(egui::Event::PointerButton {
        pos: centro,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: egui::Modifiers::default(),
    });
    h.step();
    h.input_mut()
        .events
        .push(egui::Event::PointerMoved(destino));
    h.step();
    enviados.extend(comandos_de_vista(&h));
    h.input_mut().events.push(egui::Event::PointerButton {
        pos: destino,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::default(),
    });
    h.step();
    assert!(
        enviados.contains(&egui::ViewportCommand::StartDrag),
        "{enviados:?}"
    );
}

#[test]
fn los_controles_de_ventana_emiten_su_comando() {
    let mut harness = cabecera();
    harness.get_by_label(ES.minimizar).click();
    harness.step();
    assert!(
        comandos_de_vista(&harness).contains(&egui::ViewportCommand::Minimized(true)),
        "{:?}",
        comandos_de_vista(&harness)
    );
}
