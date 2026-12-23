//! Panel de hablantes: tarjetas compactas con color, atajo, estilo y mute/solo.

use std::collections::HashMap;
use std::sync::Arc;

use egui::{RichText, Stroke, Vec2};

use crate::editor_app::{CampoHablante, ContextoBiblioteca, EditorApp, MensajeEditor};
use crate::textos::Textos;
use crate::ui::kit::{self, Icono};
use crate::ui::tema::{self, Estilo};

#[derive(Clone, Copy, Default)]
struct Conteo {
    lineas: usize,
    segundos: f64,
}

#[derive(Clone, Default)]
struct Contadores {
    firma: u64,
    por_hablante: Arc<HashMap<String, Conteo>>,
}

/// Huella de lo que afecta a los contadores. Recorrer los captions para hacer
/// este hash es O(captions), pero evita el producto hablantes × captions y
/// cualquier clonación del proyecto en cada frame.
fn firma_captions(proyecto: &rod_core::Proyecto) -> u64 {
    use std::hash::{Hash, Hasher};

    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    proyecto.captions.len().hash(&mut hasher);
    for caption in &proyecto.captions {
        caption.hablante_id.hash(&mut hasher);
        caption.inicio.to_bits().hash(&mut hasher);
        caption.fin.to_bits().hash(&mut hasher);
    }
    for hablante in &proyecto.hablantes {
        hablante.id.hash(&mut hasher);
    }
    hasher.finish()
}

/// Contadores agrupados de una pasada, recalculados solo cuando cambia el
/// proyecto. Viven en la memoria de egui porque la vista no puede añadir
/// campos al modelo sin tocar otros archivos.
fn contadores(ui: &egui::Ui, state: &EditorApp) -> Arc<HashMap<String, Conteo>> {
    let firma = firma_captions(state.editor.proyecto());
    let id = egui::Id::new("contadores-hablantes");
    ui.memory_mut(|memoria| {
        let cache = memoria.data.get_temp_mut_or(id, Contadores::default());
        if cache.firma != firma {
            let mut por_hablante: HashMap<String, Conteo> = HashMap::new();
            for caption in &state.editor.proyecto().captions {
                if let Some(id) = &caption.hablante_id {
                    let entrada = por_hablante.entry(id.clone()).or_default();
                    entrada.lineas += 1;
                    entrada.segundos += (caption.fin - caption.inicio).max(0.0);
                }
            }
            cache.firma = firma;
            cache.por_hablante = Arc::new(por_hablante);
        }
        Arc::clone(&cache.por_hablante)
    })
}

pub fn mostrar(ui: &mut egui::Ui, state: &mut EditorApp, textos: &Textos) -> Vec<MensajeEditor> {
    let mut mensajes = Vec::new();
    let conteos = contadores(ui, state);

    ui.horizontal(|ui| {
        if ui
            .add(
                egui::Button::new(
                    RichText::new(format!(
                        "{}  {}",
                        kit::glifo(Icono::Mas),
                        textos.agregar_hablante
                    ))
                    .font(tema::fuente(Estilo::Base)),
                )
                .frame(false),
            )
            .clicked()
        {
            mensajes.push(MensajeEditor::AgregarHablante);
        }
        if ui
            .add(egui::Button::new(textos.desde_biblioteca).frame(false))
            .clicked()
        {
            mensajes.push(MensajeEditor::AbrirBiblioteca(
                ContextoBiblioteca::AnadirSpeaker,
            ));
        }
    });

    egui::ScrollArea::vertical().show(ui, |ui| {
        for (indice, hablante) in state.editor.proyecto().hablantes.iter().enumerate() {
            let color = tema::color(&rod_core::color_identidad(
                hablante,
                indice,
                &state.editor.proyecto().presets,
            ));
            let conteo = conteos.get(&hablante.id).copied().unwrap_or_default();
            let minutos = (conteo.segundos / 60.0).floor() as u32;
            let resto = (conteo.segundos % 60.0).floor() as u32;

            // 60 px de contenido en dos filas + ESP_12 arriba y abajo.
            let altura = tema::ALTO_TARJETA_HABLANTE + tema::ESP_8;
            let (rect, respuesta) = ui.allocate_exact_size(
                Vec2::new(ui.available_width(), altura),
                egui::Sense::click(),
            );
            let pintor = ui.painter();
            pintor.rect_filled(
                rect,
                tema::radio_superficie(),
                if respuesta.hovered() {
                    tema::CONTROL
                } else {
                    tema::PANEL
                },
            );
            pintor.rect_stroke(
                rect,
                tema::radio_superficie(),
                Stroke::new(tema::GROSOR_BORDE, tema::BORDE),
                egui::StrokeKind::Inside,
            );

            let interior = rect.shrink(tema::ESP_12);
            ui.scope_builder(egui::UiBuilder::new().max_rect(interior), |ui| {
                ui.set_width(interior.width());
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = tema::ESP_8;

                        // Botón sin texto: el hex sigue siendo su etiqueta
                        // accesible, pero no ensancha el punto circular.
                        let (respuesta_color, _) = egui::containers::menu::MenuButton::from_button(
                            egui::Button::new("")
                                .frame(false)
                                .small()
                                .fill(egui::Color32::TRANSPARENT)
                                .stroke(Stroke::NONE)
                                .min_size(Vec2::splat(tema::TAMANO_PUNTO_GRANDE)),
                        )
                        .ui(ui, |ui| {
                            ui.set_min_width(180.0);
                            for muestra in rod_core::paleta_identidad() {
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new(*muestra)
                                                .color(egui::Color32::TRANSPARENT),
                                        )
                                        .fill(tema::color(muestra))
                                        .stroke(Stroke::NONE)
                                        .min_size(Vec2::splat(tema::ALTO_CHIP)),
                                    )
                                    .clicked()
                                {
                                    mensajes.push(MensajeEditor::EditarHablante(
                                        hablante.id.clone(),
                                        CampoHablante::Color,
                                        (*muestra).to_owned(),
                                    ));
                                    ui.close();
                                }
                            }
                        });
                        respuesta_color.widget_info(|| {
                            egui::WidgetInfo::labeled(
                                egui::WidgetType::Button,
                                true,
                                rod_core::color_identidad(
                                    hablante,
                                    indice,
                                    &state.editor.proyecto().presets,
                                ),
                            )
                        });
                        let centro = respuesta_color.rect.center();
                        let radio = respuesta_color.rect.width() * 0.5;
                        ui.painter().circle_filled(centro, radio, color);
                        ui.painter().circle_stroke(
                            centro,
                            radio,
                            Stroke::new(tema::GROSOR_BORDE, tema::BORDE_CONTROL),
                        );
                        if respuesta_color.has_focus() {
                            kit::anillo_foco(ui, &respuesta_color);
                        }

                        let texto_conteo = format!(
                            "{} · {:02}:{:02}",
                            textos.lineas(conteo.lineas),
                            minutos,
                            resto
                        );
                        let ancho_conteo = ui.fonts_mut(|fuentes| {
                            fuentes
                                .layout_no_wrap(
                                    texto_conteo.clone(),
                                    tema::fuente(Estilo::Pequeno),
                                    tema::TEXTO_3,
                                )
                                .size()
                                .x
                        });
                        // El nombre se queda con lo que sobra: el 28 % fijo
                        // desbordaba la tarjeta a 280 px. Se reserva de más
                        // para el menú (su ancho real se conoce al crearlo) y
                        // para el margen propio del TextEdit.
                        let fijo = respuesta_color.rect.width()
                            + tema::ESP_8 * 3.0
                            + tema::ESP_8
                            + ancho_conteo
                            + tema::ANCHO_BOTON_28
                            + tema::ESP_8;
                        let ancho_nombre = (interior.width() - fijo).max(48.0);
                        let borrador = state
                            .borradores_hablante
                            .entry(hablante.id.clone())
                            .or_insert_with(|| hablante.nombre.clone());
                        let nombre_editado =
                            kit::campo_linea(ui, borrador, textos.nombre, ancho_nombre);
                        if nombre_editado.lost_focus() {
                            mensajes.push(MensajeEditor::EditarHablante(
                                hablante.id.clone(),
                                CampoHablante::Nombre,
                                borrador.clone(),
                            ));
                        } else if !nombre_editado.has_focus() && *borrador != hablante.nombre {
                            // Undo/redo restaura el proyecto sin tocar el
                            // borrador: sin foco, manda el proyecto.
                            *borrador = hablante.nombre.clone();
                        }

                        ui.label(
                            RichText::new(&texto_conteo)
                                .font(tema::fuente(Estilo::Pequeno))
                                .color(tema::TEXTO_3),
                        );

                        let es_mudo = state.mute_hablantes.contains(&hablante.id);
                        let es_solo = state.solo_hablantes.contains(&hablante.id);
                        kit::menu_boton(ui, textos.mas_acciones, |ui| {
                            if ui.button(textos.estilo_desde_biblioteca).clicked() {
                                mensajes.push(MensajeEditor::AbrirBiblioteca(
                                    ContextoBiblioteca::Speaker(hablante.id.clone()),
                                ));
                                ui.close();
                            }
                            let etiqueta_mute = if es_mudo {
                                textos.activar_sonido
                            } else {
                                textos.silenciar
                            };
                            if ui
                                .button(format!("{etiqueta_mute} a {}", hablante.nombre))
                                .clicked()
                            {
                                mensajes.push(MensajeEditor::AlternarMute(hablante.id.clone()));
                                ui.close();
                            }
                            let etiqueta_solo = if es_solo {
                                format!("{} ✓", textos.escuchar_solo)
                            } else {
                                textos.escuchar_solo.to_owned()
                            };
                            if ui
                                .button(format!("{etiqueta_solo} a {}", hablante.nombre))
                                .clicked()
                            {
                                mensajes.push(MensajeEditor::AlternarSolo(hablante.id.clone()));
                                ui.close();
                            }
                            ui.separator();
                            if ui.button(textos.duplicar).clicked() {
                                mensajes.push(MensajeEditor::DuplicarHablante(hablante.id.clone()));
                                ui.close();
                            }
                            if ui
                                .button(textos.comando(crate::comandos::Comando::Eliminar))
                                .clicked()
                            {
                                mensajes.push(MensajeEditor::BorrarHablante(hablante.id.clone()));
                                ui.close();
                            }
                        });
                    });
                    // Segunda línea: guardar en la biblioteca (mute/solo viven
                    // en el menú «···» de la cabecera) y el selector de estilo.
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = tema::ESP_8;
                        let guardar = ui.button(textos.guardar_hablante_biblioteca);
                        guardar.widget_info(|| {
                            egui::WidgetInfo::labeled(
                                egui::WidgetType::Button,
                                true,
                                format!("Guardar speaker «{}» en la biblioteca", hablante.nombre),
                            )
                        });
                        let guardar = guardar.on_hover_text(format!(
                            "Guardar speaker «{}» en la biblioteca",
                            hablante.nombre
                        ));
                        if guardar.clicked() {
                            mensajes.push(MensajeEditor::GuardarHablanteBiblioteca(
                                hablante.id.clone(),
                            ));
                        }
                        // La tecla vive aquí: en la primera fila no dejaba
                        // sitio al nombre a 280 px.
                        let borrador_tecla = state
                            .borradores_tecla
                            .entry(hablante.id.clone())
                            .or_insert_with(|| hablante.tecla.clone());
                        let tecla_editada = kit::campo_linea(
                            ui,
                            borrador_tecla,
                            textos.tecla,
                            tema::ANCHO_BOTON_28,
                        );
                        if tecla_editada.lost_focus() {
                            mensajes.push(MensajeEditor::EditarHablante(
                                hablante.id.clone(),
                                CampoHablante::Tecla,
                                borrador_tecla.clone(),
                            ));
                        } else if !tecla_editada.has_focus() && *borrador_tecla != hablante.tecla {
                            // Igual que el nombre: undo/redo no toca el borrador.
                            *borrador_tecla = hablante.tecla.clone();
                        }
                        let nombre_preset = state
                            .editor
                            .proyecto()
                            .presets
                            .iter()
                            .find(|preset| Some(&preset.id) == hablante.preset_id.as_ref())
                            .map(|preset| preset.nombre.clone());
                        let texto = match &nombre_preset {
                            Some(nombre) => tema::acortar(nombre, 14),
                            None => textos.sin_estilo.to_owned(),
                        };
                        let respuesta = egui::ComboBox::from_id_salt(("estilo", &hablante.id))
                            .width(ui.available_width().max(60.0))
                            .selected_text(texto)
                            .show_ui(ui, |ui| {
                                if ui.button(textos.sin_estilo).clicked() {
                                    mensajes.push(MensajeEditor::AsignarPreset(
                                        hablante.id.clone(),
                                        None,
                                    ));
                                    ui.close();
                                }
                                for preset in &state.editor.proyecto().presets {
                                    if ui
                                        .button(format!(
                                            "{} · {} {}px",
                                            preset.nombre, preset.fontname, preset.fontsize
                                        ))
                                        .clicked()
                                    {
                                        mensajes.push(MensajeEditor::AsignarPreset(
                                            hablante.id.clone(),
                                            Some(preset.id.clone()),
                                        ));
                                        ui.close();
                                    }
                                }
                            });
                        if respuesta.response.has_focus() {
                            kit::anillo_foco(ui, &respuesta.response);
                        }
                    });
                });
            });
        }
    });
    mensajes
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::textos::ES;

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
    fn la_tarjeta_cabe_en_el_ancho_minimo_del_panel() {
        use egui_kittest::kittest::Queryable;

        let mut estado = editor();
        estado
            .editor
            .proyecto_mut()
            .hablantes
            .push(rod_core::Hablante {
                id: "sp-1".into(),
                nombre: "Ana Torres".into(),
                tecla: "1".into(),
                color: String::new(),
                preset_id: None,
            });
        let pintar = std::cell::Cell::new(false);
        let mut harness = egui_kittest::Harness::builder()
            .with_size(egui::vec2(tema::ANCHO_PANEL_MIN, 400.0))
            .build_ui(|ui| {
                if pintar.get() {
                    let _ = mostrar(ui, &mut estado, &ES);
                }
            });
        // `set_fonts` se activa en el frame siguiente: primero se registra y
        // luego se pinta, igual que en el resto de pruebas de UI.
        crate::ui::tipografia::instalar(&harness.ctx);
        harness.run();
        pintar.set(true);
        harness.run();
        // La tarjeta se dibuja dentro del panel y su contenido dentro de un
        // interior con ESP_12 de margen: medir contra el ancho del panel dejaba
        // pasar 12 px de desborde.
        let tope = tema::ANCHO_PANEL_MIN - tema::ESP_12;
        let derecha = harness.get_by_label(ES.mas_acciones).rect().max.x;
        assert!(
            derecha <= tope,
            "la tarjeta desborda el interior del panel mínimo: llega a {derecha} (tope {tope})"
        );
        // La segunda fila (Guardar + tecla + estilo) es la que puede desbordar
        // ahora que la tecla se movió ahí.
        let tecla = harness.get_by_label(ES.tecla).rect().max.x;
        assert!(
            tecla <= tope,
            "el campo de tecla desborda: llega a {tecla} (tope {tope})"
        );
    }

    #[test]
    fn los_borradores_de_hablante_y_tecla_siguen_al_proyecto_tras_undo() {
        let estado = std::cell::RefCell::new(editor());
        estado
            .borrow_mut()
            .editor
            .proyecto_mut()
            .hablantes
            .push(rod_core::Hablante {
                id: "sp-1".into(),
                nombre: "Ana".into(),
                tecla: "1".into(),
                color: String::new(),
                preset_id: None,
            });
        let pintar = std::cell::Cell::new(false);
        let mut harness = egui_kittest::Harness::builder()
            .with_size(egui::vec2(tema::ANCHO_PANEL_MIN, 400.0))
            .build_ui(|ui| {
                if pintar.get() {
                    let _ = mostrar(ui, &mut estado.borrow_mut(), &ES);
                }
            });
        crate::ui::tipografia::instalar(&harness.ctx);
        harness.run();
        pintar.set(true);
        harness.run();
        assert_eq!(
            estado
                .borrow()
                .borradores_hablante
                .get("sp-1")
                .map(String::as_str),
            Some("Ana")
        );
        // Undo/redo restaura hablantes sin tocar los borradores de la vista.
        {
            let mut estado = estado.borrow_mut();
            let hablante = &mut estado.editor.proyecto_mut().hablantes[0];
            hablante.nombre = "Otra".into();
            hablante.tecla = "2".into();
        }
        harness.step();
        assert_eq!(
            estado
                .borrow()
                .borradores_hablante
                .get("sp-1")
                .map(String::as_str),
            Some("Otra")
        );
        assert_eq!(
            estado
                .borrow()
                .borradores_tecla
                .get("sp-1")
                .map(String::as_str),
            Some("2")
        );
    }
}
