//! Selector de la biblioteca global: plantillas de estilo, de hablante y
//! sets. Aplicar copia al proyecto (nunca referencia); el `···` de cada
//! tarjeta gestiona la plantilla en sí (renombrar/eliminar) sin tocar las
//! copias ya aplicadas en proyectos.

use egui::{RichText, Stroke, Vec2};

use crate::editor_app::{EditorApp, MensajeEditor, TipoBiblioteca};
use crate::textos::Textos;
use crate::ui::kit::{self, Icono};
use crate::ui::paneles::estilos::vista_previa;
use crate::ui::tema::{self, Estilo};

#[derive(Clone)]
struct Entrada {
    kind: TipoBiblioteca,
    id: String,
    nombre: String,
    meta: String,
    rev: u32,
    ultimo_uso: f64,
    preset: Option<rod_core::PresetAss>,
    color: Option<String>,
    colores: Vec<String>,
}

fn entradas(state: &EditorApp) -> Vec<Entrada> {
    let mut todas: Vec<Entrada> = match state.bib_tipo {
        TipoBiblioteca::Estilo => state
            .biblioteca
            .plantillas_estilo
            .iter()
            .map(|entrada| Entrada {
                kind: TipoBiblioteca::Estilo,
                id: entrada.preset.id.clone(),
                nombre: entrada.preset.nombre.clone(),
                meta: format!(
                    "{} · {}px · {}",
                    entrada.preset.fontname, entrada.preset.fontsize, entrada.preset.color
                ),
                rev: entrada.rev,
                ultimo_uso: entrada.ultimo_uso,
                preset: Some(entrada.preset.clone()),
                color: Some(entrada.preset.color.clone()),
                colores: Vec::new(),
            })
            .collect(),
        TipoBiblioteca::Hablante => state
            .biblioteca
            .plantillas_hablante
            .iter()
            .map(|entrada| Entrada {
                kind: TipoBiblioteca::Hablante,
                id: entrada.id.clone(),
                nombre: entrada.name.clone(),
                meta: format!("speaker · {} · {}", entrada.tecla, entrada.estilo.fontname),
                rev: entrada.rev,
                ultimo_uso: entrada.ultimo_uso,
                preset: Some(entrada.estilo.clone()),
                color: Some(entrada.color.clone()),
                colores: Vec::new(),
            })
            .collect(),
        TipoBiblioteca::Set => state
            .biblioteca
            .sets_hablantes
            .iter()
            .map(|entrada| Entrada {
                kind: TipoBiblioteca::Set,
                id: entrada.id.clone(),
                nombre: entrada.nombre.clone(),
                meta: format!("{} speakers", entrada.hablantes.len()),
                rev: entrada.rev,
                ultimo_uso: entrada.ultimo_uso,
                preset: None,
                color: None,
                colores: entrada
                    .hablantes
                    .iter()
                    .map(|hablante| hablante.color.clone())
                    .collect(),
            })
            .collect(),
    };
    let consulta = state.bib_busqueda.trim().to_lowercase();
    if !consulta.is_empty() {
        todas.retain(|entrada| {
            entrada.nombre.to_lowercase().contains(&consulta)
                || entrada.meta.to_lowercase().contains(&consulta)
        });
    }
    todas
}

fn relativo(ts: f64) -> String {
    if ts <= 0.0 {
        return "nunca".to_owned();
    }
    let ahora = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duracion| duracion.as_millis() as f64)
        .unwrap_or(ts);
    let dias = ((ahora - ts) / 86_400_000.0).floor() as i64;
    if dias <= 0 {
        "hoy".to_owned()
    } else if dias == 1 {
        "hace 1 d".to_owned()
    } else if dias < 30 {
        format!("hace {dias} d")
    } else {
        format!("hace {} sem", dias / 7)
    }
}

pub fn mostrar(
    ctx: &egui::Context,
    state: &mut EditorApp,
    textos: &Textos,
    mensajes: &mut Vec<MensajeEditor>,
) {
    if !state.biblioteca_abierta {
        return;
    }
    let marco = egui::Frame {
        inner_margin: egui::Margin::same(tema::ESP_16 as i8),
        corner_radius: egui::CornerRadius::same(tema::RADIO_SUPERFICIE as u8),
        fill: tema::PANEL,
        stroke: Stroke::new(tema::GROSOR_BORDE, tema::BORDE_CONTROL),
        ..egui::Frame::NONE
    };
    let modal = egui::Modal::new(egui::Id::new("rod.biblioteca"))
        .frame(marco)
        .show(ctx, |ui| {
            // Ancho cerrado, no solo máximo: el `Modal` mide su área con el
            // contenido, y con solo máximo el scroll estiraba las tarjetas
            // hasta el ancho de la pantalla (modal fuera de la ventana).
            let ancho_modal = (tema::ANCHO_PANEL_MAX * 2.0).min(ui.available_width());
            ui.set_width(ancho_modal);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(textos.biblioteca)
                        .font(tema::fuente(Estilo::Subtitulo))
                        .color(tema::TEXTO),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if kit::icon_button(ui, Icono::Cerrar, false, textos.cancelar, None).clicked() {
                        mensajes.push(MensajeEditor::CerrarBiblioteca);
                    }
                });
            });
            ui.add_space(tema::ESP_8);
            ui.horizontal(|ui| {
                for (tipo, etiqueta) in [
                    (TipoBiblioteca::Estilo, textos.tab_estilos),
                    (TipoBiblioteca::Hablante, textos.tab_hablantes),
                    (TipoBiblioteca::Set, textos.sets_hablantes),
                ] {
                    if ui
                        .selectable_label(state.bib_tipo == tipo, etiqueta)
                        .clicked()
                    {
                        state.bib_tipo = tipo;
                        state.bib_seleccion_id = None;
                        state.bib_renombrando = None;
                    }
                }
            });
            ui.add_space(tema::ESP_8);
            kit::campo_linea(
                ui,
                &mut state.bib_busqueda,
                textos.buscar_biblioteca,
                ui.available_width(),
            );
            let todas = entradas(state);
            let mut por_uso: Vec<&Entrada> = todas.iter().collect();
            por_uso.sort_by(|a, b| b.ultimo_uso.total_cmp(&a.ultimo_uso));
            let recientes: Vec<&Entrada> = por_uso.into_iter().take(3).collect();
            let ids_recientes: Vec<&str> = recientes.iter().map(|e| e.id.as_str()).collect();
            let resto: Vec<&Entrada> = todas
                .iter()
                .filter(|entrada| !ids_recientes.contains(&entrada.id.as_str()))
                .collect();
            egui::ScrollArea::vertical()
                .max_height(420.0)
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(textos.mas_recientes.to_uppercase())
                            .font(tema::fuente(Estilo::Pequeno))
                            .color(tema::TEXTO_2),
                    );
                    ui.add_space(tema::ESP_8);
                    let ancho_tarjeta = (ui.available_width() / 3.0 - tema::ESP_8).max(160.0);
                    for grupo in recientes.chunks(3) {
                        ui.horizontal(|ui| {
                            for entrada in grupo {
                                tarjeta(ui, state, textos, entrada, mensajes, ancho_tarjeta);
                            }
                        });
                        ui.add_space(tema::ESP_8);
                    }
                    ui.label(
                        RichText::new(textos.todos_demas.to_uppercase())
                            .font(tema::fuente(Estilo::Pequeno))
                            .color(tema::TEXTO_2),
                    );
                    ui.add_space(tema::ESP_8);
                    for grupo in resto.chunks(3) {
                        ui.horizontal(|ui| {
                            for entrada in grupo {
                                tarjeta(ui, state, textos, entrada, mensajes, ancho_tarjeta);
                            }
                        });
                        ui.add_space(tema::ESP_8);
                    }
                });
            ui.add_space(tema::ESP_8);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!(
                        "{} ▸ {} · biblioteca.json v{}",
                        textos.seccion_archivo,
                        textos.biblioteca,
                        rod_core::BIBLIOTECA_VERSION
                    ))
                    .font(tema::fuente(Estilo::Pequeno))
                    .color(tema::TEXTO_3),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if let Some(id) = state.bib_seleccion_id.clone()
                        && kit::boton(
                            ui,
                            textos.aplicar_plantilla,
                            None,
                            kit::VarianteBoton::Primario,
                        )
                        .clicked()
                    {
                        mensajes.push(match state.bib_tipo {
                            TipoBiblioteca::Estilo => MensajeEditor::AplicarPlantillaEstilo(id),
                            TipoBiblioteca::Hablante => MensajeEditor::AplicarPlantillaHablante(id),
                            TipoBiblioteca::Set => MensajeEditor::AplicarSet(id),
                        });
                    }
                    if kit::boton(ui, textos.cancelar, None, kit::VarianteBoton::Fantasma).clicked()
                    {
                        mensajes.push(MensajeEditor::CerrarBiblioteca);
                    }
                });
            });
        });
    if modal.should_close() {
        mensajes.push(MensajeEditor::CerrarBiblioteca);
    }
}

fn tarjeta(
    ui: &mut egui::Ui,
    state: &mut EditorApp,
    textos: &Textos,
    entrada: &Entrada,
    mensajes: &mut Vec<MensajeEditor>,
    ancho: f32,
) {
    let seleccionada = state.bib_seleccion_id.as_deref() == Some(entrada.id.as_str());
    let marco = egui::Frame {
        inner_margin: egui::Margin::same(tema::ESP_8 as i8),
        corner_radius: egui::CornerRadius::same(tema::RADIO_SUPERFICIE as u8),
        fill: tema::PANEL,
        stroke: Stroke::new(
            if seleccionada {
                tema::GROSOR_FOCO
            } else {
                tema::GROSOR_BORDE
            },
            if seleccionada {
                tema::ACENTO
            } else {
                tema::BORDE_CONTROL
            },
        ),
        ..egui::Frame::NONE
    };
    // `ancho` es el exterior; el marco consume su margen interior.
    let ancho_contenido = (ancho - tema::ESP_8 * 2.0).max(tema::ESP_72);
    let respuesta = marco.show(ui, |ui| {
        // El marco hereda el layout del padre: en la fila de recientes ese
        // layout es horizontal y encadenaba nombre y botones a la derecha
        // del preview en vez de debajo. La tarjeta siempre es vertical.
        ui.vertical(|ui| {
            ui.set_width(ancho_contenido);
            match &entrada.preset {
                Some(preset) => vista_previa(ui, state, preset, textos),
                None => {
                    let (rect, _) = ui.allocate_exact_size(
                        Vec2::new(ui.available_width(), tema::ALTO_PREVIEW_STYLES),
                        egui::Sense::hover(),
                    );
                    ui.painter().rect_filled(
                        rect,
                        egui::CornerRadius {
                            nw: tema::RADIO_SUPERFICIE as u8,
                            ne: tema::RADIO_SUPERFICIE as u8,
                            sw: 0,
                            se: 0,
                        },
                        tema::COLOR_PREVIEW_STYLES,
                    );
                    let total =
                        entrada.colores.len() as f32 * (tema::ESP_16 + tema::ESP_4) - tema::ESP_4;
                    let mut x = rect.center().x - total / 2.0;
                    for color in &entrada.colores {
                        ui.painter().rect_filled(
                            egui::Rect::from_min_size(
                                egui::pos2(x, rect.center().y - tema::ESP_8),
                                Vec2::splat(tema::ESP_16),
                            ),
                            tema::radio_control(),
                            tema::color(color),
                        );
                        x += tema::ESP_16 + tema::ESP_4;
                    }
                }
            }
            if state.bib_renombrando.as_deref() == Some(entrada.id.as_str()) {
                let respuesta_campo = kit::campo_linea(
                    ui,
                    &mut state.bib_borrador,
                    &entrada.nombre,
                    ancho_contenido,
                );
                if respuesta_campo.lost_focus() {
                    let nombre = state.bib_borrador.clone();
                    mensajes.push(match entrada.kind {
                        TipoBiblioteca::Estilo => {
                            MensajeEditor::RenombrarPlantillaEstilo(entrada.id.clone(), nombre)
                        }
                        _ => MensajeEditor::RenombrarPlantillaHablante(entrada.id.clone(), nombre),
                    });
                }
                if ui.button(textos.cancelar).clicked() {
                    state.bib_renombrando = None;
                }
            } else {
                ui.horizontal(|ui| {
                    if let Some(color) = &entrada.color {
                        let (cuadro, _) =
                            ui.allocate_exact_size(Vec2::splat(tema::ESP_12), egui::Sense::hover());
                        ui.painter()
                            .rect_filled(cuadro, tema::radio_control(), tema::color(color));
                    }
                    let etiqueta_nombre = ui.label(
                        RichText::new(&entrada.nombre)
                            .font(tema::fuente(Estilo::CuerpoFuerte))
                            .color(tema::TEXTO),
                    );
                    if etiqueta_nombre.clicked() {
                        state.bib_seleccion_id = Some(entrada.id.clone());
                    }
                });
            }
            ui.label(
                RichText::new(format!(
                    "rev {} · usado {} · {}",
                    entrada.rev,
                    relativo(entrada.ultimo_uso),
                    entrada.meta
                ))
                .font(tema::fuente(Estilo::Pequeno))
                .color(tema::TEXTO_3),
            );
            ui.horizontal(|ui| {
                if ui.button(textos.aplicar_plantilla).clicked() {
                    state.bib_seleccion_id = Some(entrada.id.clone());
                }
                if entrada.kind != TipoBiblioteca::Set {
                    kit::menu_boton(ui, textos.mas_acciones, |ui| {
                        if ui.button(textos.renombrar).clicked() {
                            state.bib_renombrando = Some(entrada.id.clone());
                            state.bib_borrador = entrada.nombre.clone();
                            ui.close();
                        }
                        if ui.button(textos.eliminar_plantilla).clicked() {
                            mensajes.push(match entrada.kind {
                                TipoBiblioteca::Estilo => {
                                    MensajeEditor::EliminarPlantillaEstilo(entrada.id.clone())
                                }
                                _ => MensajeEditor::EliminarPlantillaHablante(entrada.id.clone()),
                            });
                            ui.close();
                        }
                    });
                }
            });
        });
    });
    if respuesta.response.clicked() && state.bib_renombrando.as_deref() != Some(entrada.id.as_str())
    {
        state.bib_seleccion_id = Some(entrada.id.clone());
    }
}
