//! Panel de estilos: tarjetas con vista previa viva y editor inline.

use egui::{RichText, Stroke, Vec2};

use crate::editor_app::{EditorApp, MensajeEditor};
use crate::presets_edicion::{CampoPreset, valor_campo};
use crate::textos::Textos;
use crate::ui::kit::{self, Icono};
use crate::ui::tema::{self, Estilo};

pub fn mostrar(ui: &mut egui::Ui, state: &mut EditorApp, textos: &Textos) -> Vec<MensajeEditor> {
    let mut mensajes = Vec::new();

    // La caché de previews se comparte con el selector de biblioteca: la clave
    // lleva el ámbito delante para que un preset del proyecto y una plantilla
    // con el mismo id no se pisen (se re-rasterizaban el uno al otro).
    {
        let proyecto = state.editor.proyecto();
        let biblioteca = &state.biblioteca;
        state.texturas_preset.retain(|clave, _| {
            let Some((ambito, id)) = clave.split_once('/') else {
                let id = clave.as_str();
                return proyecto.presets.iter().any(|preset| preset.id == id);
            };
            match ambito {
                "panel" => proyecto.presets.iter().any(|preset| preset.id == id),
                "bib-estilo" => biblioteca
                    .plantillas_estilo
                    .iter()
                    .any(|entrada| entrada.preset.id == id),
                "bib-hablante" => biblioteca
                    .plantillas_hablante
                    .iter()
                    .any(|entrada| entrada.id == id),
                _ => false,
            }
        });
    }

    if ui
        .add_sized(
            Vec2::new(ui.available_width(), tema::ALTO_NAV),
            egui::Button::new(
                RichText::new(format!(
                    "{}  {}",
                    kit::glifo(Icono::Mas),
                    textos.nuevo_preset
                ))
                .font(tema::fuente(Estilo::Base)),
            ),
        )
        .clicked()
    {
        mensajes.push(MensajeEditor::NuevoPreset);
    }
    if ui
        .add_sized(
            Vec2::new(ui.available_width(), tema::ALTO_NAV),
            egui::Button::new(textos.desde_biblioteca).frame(false),
        )
        .clicked()
    {
        mensajes.push(MensajeEditor::AbrirBiblioteca(
            crate::editor_app::ContextoBiblioteca::Proyecto,
        ));
    }

    let nombres: Vec<String> = state
        .editor
        .proyecto()
        .presets
        .iter()
        .map(|p| p.fontname.clone())
        .collect();
    crate::ui::tipografia::registrar_fuentes(ui.ctx(), &nombres);

    let mut abrir: Option<egui::Rect> = None;
    egui::ScrollArea::vertical().show(ui, |ui| {
        let presets = state.editor.proyecto().presets.clone();
        for preset in &presets {
            let abierto = state.preset_seleccionado.as_deref() == Some(&preset.id);
            let altura = tema::ALTO_PREVIEW_STYLES + tema::ALTO_CABECERA_PRESET;
            let (rect, respuesta) = ui.allocate_exact_size(
                Vec2::new(ui.available_width(), altura),
                egui::Sense::click(),
            );
            let pintor = ui.painter();
            pintor.rect_filled(
                rect,
                tema::radio_superficie(),
                if abierto { tema::CONTROL } else { tema::PANEL },
            );
            pintor.rect_stroke(
                rect,
                tema::radio_superficie(),
                Stroke::new(1.0_f32, tema::BORDE),
                egui::StrokeKind::Inside,
            );

            let ancho_cabecera = rect.width();
            ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
                ui.set_width(rect.width());
                ui.vertical(|ui| {
                    vista_previa(ui, state, preset, textos, &format!("panel/{}", preset.id));
                    ui.horizontal(|ui| {
                        ui.set_height(tema::ALTO_CABECERA_PRESET);
                        ui.add_space(tema::ESP_8);
                        if state.preset_renombrando.as_deref() == Some(&preset.id) {
                            let clave = (preset.id.clone(), CampoPreset::Nombre);
                            let valor =
                                valor_campo(preset, CampoPreset::Nombre, &state.borradores_preset);
                            let borrador = state.borradores_preset.entry(clave).or_insert(valor);
                            let respuesta = ui.add_sized(
                                Vec2::new(ancho_cabecera * 0.4, tema::ALTO_CONTROL),
                                egui::TextEdit::singleline(borrador)
                                    .font(tema::fuente_segura(Estilo::CuerpoFuerte)),
                            );
                            // El campo nace al doble clic: sin pedir foco, el
                            // primer Enter o clic fuera no llega a él.
                            let id_foco = egui::Id::new(("preset-renombrar-foco", &preset.id));
                            if ui.data(|datos| datos.get_temp::<bool>(id_foco).unwrap_or(false)) {
                                respuesta.request_focus();
                                ui.data_mut(|datos| {
                                    let _ = datos.remove_temp::<bool>(id_foco);
                                });
                            }
                            if respuesta.lost_focus()
                                || ui.input(|entrada| entrada.key_pressed(egui::Key::Enter))
                            {
                                mensajes.push(MensajeEditor::EditarPreset(
                                    preset.id.clone(),
                                    CampoPreset::Nombre,
                                    borrador.clone(),
                                ));
                                state.preset_renombrando = None;
                            }
                        } else {
                            let nombre = ui.add(
                                egui::Label::new(
                                    RichText::new(&preset.nombre)
                                        .font(tema::fuente_segura(Estilo::CuerpoFuerte))
                                        .color(tema::TEXTO),
                                )
                                .sense(egui::Sense::click()),
                            );
                            if nombre.double_clicked() {
                                state.preset_renombrando = Some(preset.id.clone());
                                ui.data_mut(|datos| {
                                    datos.insert_temp(
                                        egui::Id::new(("preset-renombrar-foco", &preset.id)),
                                        true,
                                    );
                                });
                            }
                        }
                        if !crate::ui::tipografia::fuente_disponible(&preset.fontname) {
                            tema::chip(ui, textos.fuente_no_encontrada, tema::AMBAR);
                        }
                        if !state
                            .editor
                            .proyecto()
                            .hablantes
                            .iter()
                            .any(|hablante| hablante.preset_id.as_deref() == Some(&preset.id))
                        {
                            tema::chip(ui, textos.sin_asignar, tema::TEXTO_3);
                        }
                        for (indice, hablante) in
                            state.editor.proyecto().hablantes.iter().enumerate()
                        {
                            if hablante.preset_id.as_deref() == Some(&preset.id) {
                                let (punto, respuesta) = ui.allocate_exact_size(
                                    Vec2::splat(tema::TAMANO_PUNTO_ESTILO),
                                    egui::Sense::hover(),
                                );
                                ui.painter().circle_filled(
                                    punto.center(),
                                    tema::TAMANO_PUNTO_ESTILO * 0.5,
                                    tema::color(&rod_core::color_identidad(
                                        hablante,
                                        indice,
                                        &state.editor.proyecto().presets,
                                    )),
                                );
                                respuesta.on_hover_text(&hablante.nombre);
                            }
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let giro = ui.ctx().animate_bool_with_time(
                                egui::Id::new(("chevron", &preset.id)),
                                abierto,
                                tema::ANIMACION,
                            );
                            let galley = ui.ctx().fonts_mut(|f| {
                                f.layout_job(egui::text::LayoutJob::simple_singleline(
                                    kit::glifo(Icono::ChevronAbajo).to_owned(),
                                    egui::FontId::proportional(tema::TAMANO_ICONO),
                                    tema::TEXTO_2,
                                ))
                            });
                            let mut forma = egui::epaint::TextShape::new(
                                ui.cursor().min,
                                galley,
                                tema::TEXTO_2,
                            );
                            forma.angle = giro * std::f32::consts::FRAC_PI_2;
                            ui.painter().add(forma);
                        });
                    });
                });
            });

            if respuesta.clicked() {
                state.preset_seleccionado = Some(preset.id.clone());
                abrir = Some(rect);
                mensajes.push(MensajeEditor::SeleccionarPreset(preset.id.clone()));
            }
            if abierto {
                editor_preset(ui, state, preset, textos, &mut mensajes);
            }
        }
    });
    if let Some(rect) = abrir {
        ui.scroll_to_rect(rect, Some(egui::Align::TOP));
        ui.ctx().request_repaint();
    }
    mensajes
}

/// Muestra el mismo raster libass que usa el overlay, en miniatura centrada.
/// La reutiliza el selector de biblioteca para previsualizar plantillas.
///
/// `clave_cache` identifica la entrada en `texturas_preset`: el panel y la
/// biblioteca comparten mapa, así que el llamador antepone su ámbito para que
/// dos presets con el mismo id no alternen en la misma ranura.
pub(crate) fn vista_previa(
    ui: &mut egui::Ui,
    state: &mut EditorApp,
    preset: &rod_core::PresetAss,
    textos: &Textos,
    clave_cache: &str,
) {
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), tema::ALTO_PREVIEW_STYLES),
        egui::Sense::hover(),
    );
    let radio = egui::CornerRadius {
        nw: tema::RADIO_SUPERFICIE as u8,
        ne: tema::RADIO_SUPERFICIE as u8,
        sw: 0,
        se: 0,
    };
    ui.painter()
        .rect_filled(rect, radio, tema::COLOR_PREVIEW_STYLES);

    let clave = format!(
        "{:?}",
        (
            textos.preview_texto,
            &preset.id,
            &preset.fontname,
            preset.fontsize,
            &preset.color,
            &preset.outline_color,
            preset.outline,
            preset.shadow,
            preset.bold,
            preset.italic,
            (
                preset.alignment,
                preset.margin_l,
                preset.margin_r,
                preset.margin_v,
            ),
        )
    );
    let textura = state
        .texturas_preset
        .entry(clave_cache.to_owned())
        .or_insert_with(|| {
            let escala = tema::ALTO_PREVIEW_STYLES / crate::preview::CANVAS.1 as f32;
            let imagen =
                crate::ui::estilos_render::render_subtitle(preset, textos.preview_texto, escala);
            let color = egui::ColorImage::from_rgba_unmultiplied(
                [imagen.width() as usize, imagen.height() as usize],
                imagen.as_raw(),
            );
            (
                clave.clone(),
                ui.ctx()
                    .load_texture("preset-preview", color, egui::TextureOptions::LINEAR),
            )
        });
    if textura.0 != clave {
        let escala = tema::ALTO_PREVIEW_STYLES / crate::preview::CANVAS.1 as f32;
        let imagen =
            crate::ui::estilos_render::render_subtitle(preset, textos.preview_texto, escala);
        let color = egui::ColorImage::from_rgba_unmultiplied(
            [imagen.width() as usize, imagen.height() as usize],
            imagen.as_raw(),
        );
        textura.0 = clave;
        textura.1 = ui
            .ctx()
            .load_texture("preset-preview", color, egui::TextureOptions::LINEAR);
    }
    let id = textura.1.id();
    let tamano = textura.1.size_vec2();
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
        ui.centered_and_justified(|ui| {
            ui.image((id, tamano));
        });
    });
}

/// La etiqueta es genérica: un preset con `alignment = 8` pone el margen
/// arriba, así que «Bottom margin» mentiría.
pub fn etiqueta_margen(textos: &Textos) -> &'static str {
    textos.margen_v
}

pub fn es_hex_valido(valor: &str) -> bool {
    valor.len() == 7
        && valor.starts_with('#')
        && valor[1..].bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn separador(ui: &mut egui::Ui) {
    ui.add_space(tema::ESP_12);
    let y = ui.cursor().top();
    ui.painter().line_segment(
        [
            egui::pos2(ui.max_rect().min.x, y),
            egui::pos2(ui.max_rect().max.x, y),
        ],
        egui::Stroke::new(1.0_f32, tema::BORDE),
    );
    ui.add_space(tema::ESP_12);
}

/// Etiqueta de sección con familia siempre registrada: `kit::etiqueta_seccion`
/// usa la familia con nombre y revienta en el arnés sin fuentes instaladas.
fn etiqueta(ui: &mut egui::Ui, texto: &str) {
    ui.label(
        RichText::new(texto.to_uppercase())
            .font(tema::fuente_segura(Estilo::Etiqueta))
            .color(tema::TEXTO_2),
    );
}

/// Publica el valor que el widget acaba de producir. Recibir el valor evita
/// leer un borrador viejo: los `DragValue` y el `ComboBox` guardan su estado en
/// una variable local y solo suelta el resultado al terminar el arrastre.
///
/// El `DragValue` solo escribe en la variable local en los frames con
/// `dragged()`; al soltar, el frame se reconstruye desde el preset y el valor
/// arrastrado ya no está. Por eso cada frame con cambios deja el valor en el
/// borrador, y el frame de suelte publica el borrador, no el valor del frame.
fn aplicar_campo(
    preset: &rod_core::PresetAss,
    campo: CampoPreset,
    valor: String,
    respuesta: egui::Response,
    borradores: &mut std::collections::HashMap<(String, CampoPreset), String>,
    mensajes: &mut Vec<MensajeEditor>,
) {
    let clave = (preset.id.clone(), campo);
    if respuesta.changed() {
        borradores.insert(clave.clone(), valor.clone());
    }
    if respuesta.drag_stopped() || respuesta.lost_focus() {
        let valor = borradores.get(&clave).cloned().unwrap_or(valor);
        mensajes.push(MensajeEditor::EditarPreset(preset.id.clone(), campo, valor));
    }
}

fn editor_preset(
    ui: &mut egui::Ui,
    state: &mut EditorApp,
    preset: &rod_core::PresetAss,
    textos: &Textos,
    mensajes: &mut Vec<MensajeEditor>,
) {
    let ancho = ui.available_width();
    ui.add_space(tema::ESP_12);
    // El estilo va por speaker: este selector asigna el preset a un hablante
    // del proyecto (o lo deja sin asignar). No hay overrides por línea.
    etiqueta(
        ui,
        &textos
            .comando(crate::comandos::Comando::Hablante(0))
            .to_uppercase(),
    );
    let usuarios: Vec<String> = state
        .editor
        .proyecto()
        .hablantes
        .iter()
        .filter(|hablante| hablante.preset_id.as_deref() == Some(preset.id.as_str()))
        .map(|hablante| hablante.id.clone())
        .collect();
    let texto_speaker = if usuarios.is_empty() {
        textos.sin_asignar.to_owned()
    } else {
        usuarios
            .iter()
            .filter_map(|id| state.editor.hablante(id))
            .map(|hablante| hablante.nombre.clone())
            .collect::<Vec<_>>()
            .join(", ")
    };
    let mut elegido: Option<String> = usuarios.first().cloned();
    let inicial_speaker = elegido.clone();
    egui::ComboBox::from_id_salt(("preset-speaker", &preset.id))
        .selected_text(texto_speaker)
        .width(ancho)
        .show_ui(ui, |ui| {
            ui.selectable_value(&mut elegido, None, textos.sin_asignar);
            for hablante in &state.editor.proyecto().hablantes {
                ui.selectable_value(&mut elegido, Some(hablante.id.clone()), &hablante.nombre);
            }
        });
    if elegido != inicial_speaker {
        match &elegido {
            Some(id_hablante) => mensajes.push(MensajeEditor::AsignarPreset(
                id_hablante.clone(),
                Some(preset.id.clone()),
            )),
            None => {
                for id_hablante in &usuarios {
                    mensajes.push(MensajeEditor::AsignarPreset(id_hablante.clone(), None));
                }
            }
        }
    }
    // Origen: solo se anuncia (y se ofrecen acciones) cuando hay divergencia
    // entre esta copia local y la plantilla de la biblioteca.
    let mut al_dia = false;
    if let Some(origen) = &preset.origin
        && let Some(entrada) = state
            .biblioteca
            .plantillas_estilo
            .iter()
            .find(|entrada| entrada.preset.id == origen.plantilla_id)
    {
        let divergido = !rod_core::huella_coincide(preset, origen.huella);
        let mas_nueva = entrada.rev > origen.rev;
        al_dia = !divergido && !mas_nueva;
        if divergido || mas_nueva {
            ui.label(
                RichText::new(format!(
                    "Origen: «{}» rev {} · la biblioteca tiene rev {}",
                    entrada.preset.nombre, origen.rev, entrada.rev
                ))
                .font(tema::fuente(Estilo::Pequeno))
                .color(tema::TEXTO_2),
            );
            if mas_nueva
                && ui
                    .add_sized(
                        Vec2::new(ancho, tema::ALTO_CONTROL),
                        egui::Button::new(textos.actualizar_biblioteca),
                    )
                    .clicked()
            {
                mensajes.push(MensajeEditor::ActualizarOrigen(preset.id.clone()));
            }
            if divergido
                && ui
                    .add_sized(
                        Vec2::new(ancho, tema::ALTO_CONTROL),
                        egui::Button::new(textos.sobrescribir_plantilla),
                    )
                    .clicked()
            {
                mensajes.push(MensajeEditor::SobrescribirPlantilla(preset.id.clone()));
            }
        }
    }
    if !al_dia
        && kit::boton(
            ui,
            textos.guardar_preset_biblioteca,
            Some(Icono::Guardar),
            kit::VarianteBoton::Primario,
        )
        .clicked()
    {
        mensajes.push(MensajeEditor::GuardarPresetBiblioteca(preset.id.clone()));
    }
    ui.horizontal(|ui| {
        if ui
            .add_sized(
                Vec2::new(ancho * 0.5, tema::ALTO_CONTROL),
                egui::Button::new(textos.duplicar).frame(false),
            )
            .clicked()
        {
            mensajes.push(MensajeEditor::NuevoPreset);
        }
        // `update` rechaza borrar el último preset: no ofrecer la acción evita
        // un toast que diga «eliminado» cuando no pasó nada.
        if ui
            .add_enabled_ui(state.editor.proyecto().presets.len() > 1, |ui| {
                ui.add_sized(
                    Vec2::new(ancho * 0.5, tema::ALTO_CONTROL),
                    egui::Button::new(textos.comando(crate::comandos::Comando::Eliminar))
                        .frame(false),
                )
            })
            .inner
            .clicked()
        {
            mensajes.push(MensajeEditor::BorrarPreset(preset.id.clone()));
        }
    });

    separador(ui);
    etiqueta(ui, &textos.fuente.to_uppercase());
    let mut fuente = valor_campo(preset, CampoPreset::Fontname, &state.borradores_preset);
    let valor_inicial = fuente.clone();
    // El botón del ComboBox no pide foco en egui 0.33: `lost_focus` no dispara
    // al elegir. La selección se publica desde el propio closure, que es el
    // único sitio donde se sabe qué opción se pulsó.
    let mut elegida: Option<String> = None;
    let respuesta_combo = egui::ComboBox::from_id_salt(("fuente-preset", &preset.id))
        .width(ancho)
        // Por defecto egui cierra el popup con cualquier clic, incluso dentro:
        // el campo de búsqueda se cerraba al pulsarlo. Solo cerrar al clic
        // fuera o con Escape.
        .close_behavior(egui::containers::PopupCloseBehavior::CloseOnClickOutside)
        .selected_text(&fuente)
        .show_ui(ui, |ui| {
            ui.add_sized(
                Vec2::new(ancho, tema::ALTO_CONTROL),
                egui::TextEdit::singleline(&mut state.busqueda_fuente_preset)
                    .hint_text(textos.buscar_fuente),
            );
            let busqueda = state.busqueda_fuente_preset.to_lowercase();
            for nombre in crate::ui::tipografia::fuentes_del_sistema() {
                if nombre.to_lowercase().contains(&busqueda) {
                    ui.selectable_value(&mut fuente, nombre.clone(), &nombre);
                    if fuente != valor_inicial {
                        elegida = Some(fuente.clone());
                    }
                }
            }
        });
    if respuesta_combo.response.has_focus() {
        kit::anillo_foco(ui, &respuesta_combo.response);
    }
    if let Some(nombre) = elegida {
        mensajes.push(MensajeEditor::EditarPreset(
            preset.id.clone(),
            CampoPreset::Fontname,
            nombre,
        ));
    }

    ui.horizontal(|ui| {
        ui.horizontal(|ui| {
            let mut tamano = valor_campo(preset, CampoPreset::Fontsize, &state.borradores_preset)
                .parse::<f64>()
                .unwrap_or(preset.fontsize);
            let respuesta = kit::drag_value_con_sufijo(ui, &mut tamano, " px", 8.0..=200.0);
            aplicar_campo(
                preset,
                CampoPreset::Fontsize,
                tamano.to_string(),
                respuesta,
                &mut state.borradores_preset,
                mensajes,
            );
        });
        for (campo, texto, negrita) in [
            (CampoPreset::Bold, "B", true),
            (CampoPreset::Italic, "I", false),
        ] {
            let activo = valor_campo(preset, campo, &state.borradores_preset) == "true";
            let disponible = crate::ui::tipografia::variante_disponible(&preset.fontname, negrita);
            let boton = egui::Button::new(
                RichText::new(texto)
                    .font(tema::fuente_segura(Estilo::CuerpoFuerte))
                    .color(if activo {
                        tema::TEXTO
                    } else if disponible {
                        tema::TEXTO_2
                    } else {
                        tema::texto_disabled()
                    }),
            )
            .fill(if activo {
                tema::SELECCION_FILA
            } else {
                egui::Color32::TRANSPARENT
            })
            .min_size(Vec2::splat(tema::ANCHO_BOTON_28));
            let respuesta = ui.add_sized(Vec2::splat(tema::ANCHO_BOTON_28), boton);
            if respuesta.clicked() && disponible {
                mensajes.push(MensajeEditor::EditarPreset(
                    preset.id.clone(),
                    campo,
                    (!activo).to_string(),
                ));
            }
            if !disponible {
                respuesta.on_hover_text(textos.variante_no_disponible);
            }
        }
    });

    separador(ui);
    etiqueta(ui, &textos.color.to_uppercase());
    campo_color(
        ui,
        state,
        preset,
        CampoPreset::Color,
        textos,
        ancho,
        mensajes,
    );

    separador(ui);
    etiqueta(ui, &textos.contorno.to_uppercase());
    ui.horizontal(|ui| {
        ui.horizontal(|ui| {
            let mut grosor = valor_campo(preset, CampoPreset::Outline, &state.borradores_preset)
                .parse::<f64>()
                .unwrap_or(preset.outline);
            let respuesta = kit::drag_value_con_sufijo(ui, &mut grosor, " px", 0.0..=20.0);
            aplicar_campo(
                preset,
                CampoPreset::Outline,
                grosor.to_string(),
                respuesta,
                &mut state.borradores_preset,
                mensajes,
            );
        });
        campo_color(
            ui,
            state,
            preset,
            CampoPreset::OutlineColor,
            textos,
            ancho - tema::ANCHO_DRAG_CONTORNO,
            mensajes,
        );
    });

    separador(ui);
    etiqueta(ui, &textos.sombra.to_uppercase());
    ui.horizontal(|ui| {
        let mut sombra = valor_campo(preset, CampoPreset::Shadow, &state.borradores_preset)
            .parse::<f64>()
            .unwrap_or(preset.shadow);
        let respuesta = kit::drag_value_con_sufijo(ui, &mut sombra, " px", 0.0..=20.0);
        aplicar_campo(
            preset,
            CampoPreset::Shadow,
            sombra.to_string(),
            respuesta,
            &mut state.borradores_preset,
            mensajes,
        );
    });

    separador(ui);
    etiqueta(ui, &etiqueta_margen(textos).to_uppercase());
    ui.horizontal(|ui| {
        let mut margen = valor_campo(preset, CampoPreset::MarginV, &state.borradores_preset)
            .parse::<f64>()
            .unwrap_or(f64::from(preset.margin_v));
        let respuesta = kit::drag_value_con_sufijo(ui, &mut margen, " px", 0.0..=200.0);
        aplicar_campo(
            preset,
            CampoPreset::MarginV,
            margen.to_string(),
            respuesta,
            &mut state.borradores_preset,
            mensajes,
        );
    });
    ui.add_space(tema::ESP_12);
}

fn campo_color(
    ui: &mut egui::Ui,
    state: &mut EditorApp,
    preset: &rod_core::PresetAss,
    campo: CampoPreset,
    _textos: &Textos,
    ancho: f32,
    mensajes: &mut Vec<MensajeEditor>,
) {
    let valor = valor_campo(preset, campo, &state.borradores_preset);
    let clave = (preset.id.clone(), campo);
    let color = tema::color_de_hex(&valor);
    let mut borrador = valor;
    let respuesta = ui
        .horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = tema::ESP_8;
            let boton = ui.add(
                egui::Button::new("")
                    .frame(false)
                    .small()
                    .fill(egui::Color32::TRANSPARENT)
                    .stroke(Stroke::NONE)
                    .min_size(Vec2::splat(tema::TAMANO_PUNTO_COLOR)),
            );
            let centro = boton.rect.center();
            let radio = boton.rect.width() * 0.5;
            ui.painter().circle_filled(centro, radio, color);
            ui.painter().circle_stroke(
                centro,
                radio,
                Stroke::new(tema::GROSOR_BORDE, tema::BORDE_CONTROL),
            );
            if boton.has_focus() {
                kit::anillo_foco(ui, &boton);
            }
            egui::Popup::from_toggle_button_response(&boton).show(|ui| {
                let mut editable = color;
                // El picker completo (2D + canales) aparece ya en el popup,
                // sin un segundo botón que haya que pulsar. Los colores del
                // preset son opacos: no se ofrece canal alfa.
                egui::widgets::color_picker::color_picker_color32(
                    ui,
                    &mut editable,
                    egui::widgets::color_picker::Alpha::Opaque,
                );
                if editable != color {
                    borrador = format!(
                        "#{:02X}{:02X}{:02X}",
                        editable.r(),
                        editable.g(),
                        editable.b()
                    );
                    mensajes.push(MensajeEditor::EditarPreset(
                        preset.id.clone(),
                        campo,
                        borrador.clone(),
                    ));
                }
            });
            let respuesta = ui.add_sized(
                Vec2::new(
                    (ancho - tema::TAMANO_PUNTO_COLOR - tema::ESP_8).max(60.0),
                    tema::ALTO_CONTROL,
                ),
                egui::TextEdit::singleline(&mut borrador).font(tema::fuente(Estilo::Mono)),
            );
            if respuesta.has_focus() {
                kit::anillo_foco(ui, &respuesta);
            }
            if !es_hex_valido(&borrador) {
                ui.painter().rect_stroke(
                    respuesta.rect,
                    tema::radio_control(),
                    egui::Stroke::new(1.0_f32, tema::PELIGRO),
                    egui::StrokeKind::Inside,
                );
            }
            respuesta
        })
        .inner;
    // Solo se guarda el borrador cuando el campo cambió: reinsertarlo en cada
    // frame dejaba pegado un texto viejo que tapaba cualquier valor nuevo del
    // preset (undo/redo, aplicar plantilla, actualizar desde la biblioteca).
    if respuesta.changed() {
        state.borradores_preset.insert(clave, borrador.clone());
    }
    // Un hex a medias se conserva como borrador pero no toca el preset.
    if es_hex_valido(&borrador) {
        aplicar_campo(
            preset,
            campo,
            borrador,
            respuesta,
            &mut state.borradores_preset,
            mensajes,
        );
    }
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
    fn el_panel_y_la_biblioteca_no_comparten_ranura_de_preview() {
        let estado = std::cell::RefCell::new(editor());
        let pintar = std::cell::Cell::new(false);
        let mut harness = egui_kittest::Harness::builder()
            .with_size(egui::vec2(400.0, 300.0))
            .build_ui(|ui| {
                if pintar.get() {
                    let mut estado = estado.borrow_mut();
                    // Mismo id en los dos ámbitos, contenido distinto: antes
                    // alternaban en una sola ranura y se re-rasterizaban.
                    let mut preset = rod_core::preset_por_defecto();
                    preset.id = "p-compartido".into();
                    let otro = rod_core::PresetAss {
                        color: "#FF0000".into(),
                        ..preset.clone()
                    };
                    vista_previa(ui, &mut estado, &preset, &ES, "panel/p-compartido");
                    vista_previa(ui, &mut estado, &otro, &ES, "bib-estilo/p-compartido");
                }
            });
        crate::ui::tipografia::instalar(&harness.ctx);
        harness.run();
        pintar.set(true);
        harness.run();
        assert_eq!(
            estado.borrow().texturas_preset.len(),
            2,
            "cada ámbito necesita su propia ranura de textura"
        );
    }

    #[test]
    fn el_campo_color_no_reinserta_su_borrador_cada_frame() {
        let estado = std::cell::RefCell::new(editor());
        let id = estado.borrow().editor.proyecto().presets[0].id.clone();
        estado.borrow_mut().preset_seleccionado = Some(id);
        let pintar = std::cell::Cell::new(false);
        let mut harness = egui_kittest::Harness::builder()
            .with_size(egui::vec2(420.0, 800.0))
            .build_ui(|ui| {
                if pintar.get() {
                    let _ = mostrar(ui, &mut estado.borrow_mut(), &ES);
                }
            });
        crate::ui::tipografia::instalar(&harness.ctx);
        harness.run();
        pintar.set(true);
        harness.run();
        // Sin interacción no hay borrador: reinsertarlo cada frame dejaba
        // texto viejo pegado al preset para siempre.
        assert!(
            estado.borrow().borradores_preset.is_empty(),
            "el campo de color no debe sembrar borradores sin cambios: {:?}",
            estado.borrow().borradores_preset
        );
    }
}
