//! Pestaña Subtítulos: búsqueda y lista a todo el alto.
//! El texto se edita en la barra bajo el video (`ui/texto.rs`).

use egui::{RichText, Sense, Stroke, Vec2};

use crate::comandos::{self, Comando};
use crate::editor_app::{EditorApp, MensajeEditor};
use crate::textos::Textos;
use crate::ui::kit::{self, Icono};
use crate::ui::tema::{self, Estilo};
use crate::ui::texto;

/// Resultado del filtro, guardado entre frames en la memoria de egui (C12).
#[derive(Clone)]
struct CacheFiltro {
    firma: u64,
    filtro: String,
    sin_asignar: bool,
    cps_alto: bool,
    cps: Option<f32>,
    indices: Vec<usize>,
}

/// Firma barata de lo que puede afectar al filtro. Recorrer los bytes sale
/// más barato que clonar 543 `Caption` (con su `String`) y bajar cada texto a
/// minúsculas en cada frame.
fn firma(proyecto: &rod_core::Proyecto) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64; // FNV-1a
    let mut alimentar = |bytes: &[u8]| {
        for byte in bytes {
            hash ^= *byte as u64;
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
    };
    for hablante in &proyecto.hablantes {
        alimentar(hablante.id.as_bytes());
        alimentar(hablante.nombre.as_bytes());
    }
    for caption in &proyecto.captions {
        alimentar(caption.id.as_bytes());
        alimentar(caption.texto.as_bytes());
        alimentar(&caption.inicio.to_bits().to_le_bytes());
        alimentar(&caption.fin.to_bits().to_le_bytes());
        if let Some(id) = &caption.hablante_id {
            alimentar(id.as_bytes());
        }
    }
    hash
}

/// Índices de las captions que pasan el filtro. Sin filtro son todas; con
/// filtro se calculan una vez y se reutilizan hasta que cambia el proyecto.
fn indices_filtrados(
    ui: &egui::Ui,
    proyecto: &rod_core::Proyecto,
    filtro: &str,
    sin_asignar: bool,
    cps_alto: bool,
    cps: Option<f32>,
) -> Vec<usize> {
    let id = egui::Id::new("filtro-lista-subtitulos");
    let firma_actual = firma(proyecto);
    if let Some(cache) = ui.data(|datos| datos.get_temp::<CacheFiltro>(id))
        && cache.firma == firma_actual
        && cache.filtro == filtro
        && cache.sin_asignar == sin_asignar
        && cache.cps_alto == cps_alto
        && cache.cps == cps
    {
        return cache.indices;
    }

    let pasa = |caption: &rod_core::Caption| {
        (!sin_asignar || caption.hablante_id.is_none())
            && (cps.is_none() || !cps_alto || texto::cps_de(caption) > cps.unwrap_or_default())
    };
    let indices: Vec<usize> = if filtro.is_empty() {
        (0..proyecto.captions.len())
            .filter(|&indice| pasa(&proyecto.captions[indice]))
            .collect()
    } else {
        proyecto
            .captions
            .iter()
            .enumerate()
            .filter(|(_, caption)| {
                pasa(caption)
                    && (caption.texto.to_lowercase().contains(filtro)
                        || caption
                            .hablante_id
                            .as_deref()
                            .and_then(|id| {
                                proyecto.hablantes.iter().find(|hablante| hablante.id == id)
                            })
                            .is_some_and(|hablante| {
                                hablante.nombre.to_lowercase().contains(filtro)
                            }))
            })
            .map(|(indice, _)| indice)
            .collect()
    };
    ui.data_mut(|datos| {
        datos.insert_temp(
            id,
            CacheFiltro {
                firma: firma_actual,
                filtro: filtro.to_owned(),
                sin_asignar,
                cps_alto,
                cps,
                indices: indices.clone(),
            },
        );
    });
    indices
}

fn tooltip_con_atajo(texto: &str, atajo: String) -> String {
    if atajo.is_empty() {
        texto.to_owned()
    } else {
        format!("{texto} ({atajo})")
    }
}

pub fn mostrar(ui: &mut egui::Ui, state: &mut EditorApp, textos: &Textos) -> Vec<MensajeEditor> {
    let mut mensajes = Vec::new();
    let ancho = ui.available_width();

    // ── Barra superior fija ────────────────────────────────────────────────
    ui.allocate_ui_with_layout(
        Vec2::new(ancho, tema::ALTO_TABS),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.spacing_mut().item_spacing.x = tema::ESP_8;
            let respuesta_busqueda = kit::campo_linea(
                ui,
                &mut state.busqueda_subtitulos,
                textos.buscar_subtitulos,
                ui.available_width() - tema::ESP_72,
            );
            if state.buscar_foco {
                respuesta_busqueda.request_focus();
                state.buscar_foco = false;
            }
            if kit::icon_button(ui, Icono::Mas, false, textos.anadir_linea, None).clicked() {
                mensajes.push(MensajeEditor::Comando(Comando::AgregarFragmento));
            }
            kit::menu_boton(ui, textos.mas_acciones, |ui| {
                ui.set_min_width(tema::ANCHO_FILTRO);
                for comando in [
                    Comando::CargarSrt,
                    Comando::CargarAss,
                    Comando::ImportarAutosubs,
                ] {
                    if ui.button(textos.comando(comando)).clicked() {
                        mensajes.push(MensajeEditor::Comando(comando));
                        ui.close();
                    }
                }
                if ui.button(textos.exportar_subtitulos).clicked() {
                    mensajes.push(MensajeEditor::Comando(Comando::ExportarSrt));
                    ui.close();
                }
                for hablante in &state.editor.proyecto().hablantes {
                    if ui.button(&hablante.nombre).clicked() {
                        mensajes.push(MensajeEditor::SeleccionarTodosHablante(hablante.id.clone()));
                        ui.close();
                    }
                }
            });
        },
    );
    ui.painter().line_segment(
        [
            egui::pos2(ui.max_rect().min.x, ui.cursor().top()),
            egui::pos2(ui.max_rect().max.x, ui.cursor().top()),
        ],
        Stroke::new(tema::GROSOR_BORDE, tema::BORDE),
    );

    ui.horizontal(|ui| {
        ui.checkbox(&mut state.filtro_sin_asignar, textos.sin_asignar);
        // Sin avisos de CPS no se ofrece el filtro: el número sigue en cada fila.
        if state.cps_avisos {
            ui.checkbox(&mut state.filtro_cps_alto, textos.cps_alto);
        }
    });

    // ── Lista a todo el alto restante ──────────────────────────────────────
    let fondo = ui.max_rect().max.y;
    let y_lista = ui.cursor().top();
    let lista = egui::Rect::from_min_max(
        egui::pos2(ui.max_rect().min.x, y_lista),
        egui::pos2(
            ui.max_rect().max.x,
            fondo.max(y_lista + tema::ALTO_FILA_SUB * 2.0),
        ),
    );
    dibujar_lista(ui, lista, state, textos, &mut mensajes);

    mensajes
}

fn dibujar_lista(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    state: &mut EditorApp,
    textos: &Textos,
    mensajes: &mut Vec<MensajeEditor>,
) {
    // Préstamo por referencia: ni las captions ni los hablantes se clonan.
    let proyecto = state.editor.proyecto();
    let filtro = state.busqueda_subtitulos.trim().to_lowercase();
    // El límite entra solo con los avisos encendidos: apagados, el filtro no
    // aplica aunque hubiera quedado marcado.
    let cps = state.cps_avisos.then_some(state.cps_limite);
    let indices = indices_filtrados(
        ui,
        proyecto,
        &filtro,
        state.filtro_sin_asignar,
        state.filtro_cps_alto,
        cps,
    );
    let seleccion = &state.editor.seleccion;

    ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
        if indices.is_empty() {
            ui.vertical_centered(|ui| {
                ui.add_space(tema::ESP_16);
                ui.label(
                    RichText::new(kit::glifo(Icono::Subir))
                        .font(egui::FontId::proportional(tema::TAMANO_ICONO_GRANDE))
                        .color(tema::TEXTO_2),
                );
                ui.label(RichText::new(textos.sin_subtitulos).font(tema::fuente(Estilo::Base)));
                ui.add_space(tema::ESP_8);
                if ui
                    .add(
                        egui::Button::new(textos.importar_archivo)
                            .fill(tema::PRIMARIO)
                            .corner_radius(tema::radio_superficie()),
                    )
                    .clicked()
                {
                    mensajes.push(MensajeEditor::Comando(Comando::CargarSrt));
                }
                if ui
                    .add(egui::Button::new(textos.anadir_linea).frame(false))
                    .clicked()
                {
                    mensajes.push(MensajeEditor::Comando(Comando::AgregarFragmento));
                }
            });
            return;
        }

        // La activa a la vista ANTES de virtualizar: `show_rows` solo
        // crea las filas del rango visible, así que un scroll_to_me dentro de
        // la fila jamás se ejecutaría para una línea lejana. El offset solo
        // se ajusta si la activa queda fuera del viewport (sin recentrar).
        let alto_visible = ui.available_height();
        let mut deseado = state.scroll_lista_y;
        if let Some(activa) = state.editor.seleccion.first().cloned()
            && state.ultima_fila_scroll.as_deref() != Some(activa.as_str())
        {
            if let Some(pos) = indices
                .iter()
                .position(|&ci| proyecto.captions[ci].id == activa)
            {
                // show_rows suma el aire entre filas: el paso real es
                // altura + item_spacing.y, no la altura de fila a secas.
                let paso_fila = tema::ALTO_FILA_SUB + ui.spacing().item_spacing.y;
                let top = pos as f32 * paso_fila;
                let bottom = top + tema::ALTO_FILA_SUB;
                if top < deseado {
                    deseado = top;
                } else if bottom > deseado + alto_visible {
                    deseado = bottom - alto_visible;
                }
            }
            state.ultima_fila_scroll = Some(activa);
        }
        let salida_scroll = egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .vertical_scroll_offset(deseado)
            .animated(false)
            .show_rows(ui, tema::ALTO_FILA_SUB, indices.len(), |ui, rango| {
                for fila_indice in rango {
                    let caption = &proyecto.captions[indices[fila_indice]];
                    let seleccionado = seleccion.contains(&caption.id);
                    let color = caption
                        .hablante_id
                        .as_deref()
                        .and_then(|id| proyecto.hablantes.iter().position(|h| h.id == id))
                        .map(|i| {
                            tema::color(&rod_core::color_identidad(
                                &proyecto.hablantes[i],
                                i,
                                &proyecto.presets,
                            ))
                        })
                        .unwrap_or(tema::TEXTO_3);
                    // `available_width` ya descuenta la scrollbar cuando egui
                    // la muestra: el ESP_12 restante es el padding derecho de
                    // la fila, simétrico al del panel por la izquierda.
                    let (fila, respuesta) = ui.allocate_exact_size(
                        Vec2::new(
                            (ui.available_width() - tema::ESP_12).max(0.0),
                            tema::ALTO_FILA_SUB,
                        ),
                        Sense::click(),
                    );
                    // La papelera solo aparece donde tiene sentido: fila
                    // seleccionada o bajo el puntero. El lápiz era redundante
                    // con el doble clic y Enter, así que se retira.

                    let mostrar_iconos = seleccionado || ui.rect_contains_pointer(fila);
                    let pintor = ui.painter();
                    if seleccionado {
                        pintor.rect_filled(fila, tema::radio_control(), tema::SELECCION_FILA);
                        pintor.rect_stroke(
                            fila,
                            tema::radio_control(),
                            Stroke::new(tema::GROSOR_FOCO, tema::ACENTO),
                            egui::StrokeKind::Inside,
                        );
                    }
                    pintor.rect_filled(
                        egui::Rect::from_min_max(
                            fila.min,
                            egui::pos2(fila.min.x + tema::GROSOR_BARRA_HABLANTE, fila.max.y),
                        ),
                        0.0,
                        color,
                    );

                    // 12 px a la izquierda del texto y sitio para la papelera
                    // a la derecha; el borde de la fila ya no se pega a la
                    // scrollbar ni al marco del inspector.
                    let margen = tema::ESP_12;
                    let borde_derecho = fila.max.x;
                    let ancho_iconos = tema::ALTO_CHIP + tema::ESP_4;
                    let interior = egui::Rect::from_min_max(
                        egui::pos2(
                            fila.min.x + tema::GROSOR_BARRA_HABLANTE + margen,
                            fila.min.y + tema::ESP_2,
                        ),
                        egui::pos2(
                            borde_derecho - ancho_iconos - tema::ESP_4,
                            fila.max.y - tema::ESP_2,
                        ),
                    );
                    ui.scope_builder(egui::UiBuilder::new().max_rect(interior), |ui| {
                        ui.set_width(interior.width());
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = tema::ESP_2;
                            let texto_fila =
                                tema::acortar(&caption.texto, tema::CARACTERES_MAXIMOS - 8);
                            let respuesta = ui.add(
                                egui::Label::new(
                                    RichText::new(&texto_fila)
                                        .font(tema::fuente(Estilo::Base))
                                        .color(tema::TEXTO),
                                )
                                .selectable(false),
                            );
                            if respuesta.hovered() {
                                respuesta.on_hover_text(&caption.texto);
                            }
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = tema::ESP_4;
                                let atajo_entrada = comandos::atajo(Comando::Entrada);
                                let tiempos = ui
                                    .add(
                                        egui::Label::new(
                                            RichText::new(format!(
                                                "{} → {} · {}",
                                                texto::tiempo(caption.inicio),
                                                texto::tiempo(caption.fin),
                                                texto::duracion(caption.inicio, caption.fin)
                                            ))
                                            .font(tema::fuente(Estilo::Mono))
                                            .color(tema::TEXTO_3),
                                        )
                                        .sense(Sense::click()),
                                    )
                                    .on_hover_ui(move |ui| {
                                        ui.label(
                                            RichText::new(textos.comando(Comando::Entrada))
                                                .font(tema::fuente(Estilo::Base)),
                                        );
                                        ui.label(
                                            RichText::new(&atajo_entrada)
                                                .font(tema::fuente(Estilo::Mono)),
                                        );
                                    });
                                let id = caption.id.clone();
                                // `context_menu` ya abre solo con el clic derecho
                                // sobre su respuesta: envolverlo en
                                // `rect_contains_pointer` lo cerraba en cuanto el
                                // ratón salía del rect para elegir una opción.
                                tiempos.context_menu(|ui| {
                                    if ui.button(textos.comando(Comando::Entrada)).clicked() {
                                        mensajes.push(MensajeEditor::Seleccionar(id.clone()));
                                        mensajes.push(MensajeEditor::Comando(Comando::Entrada));
                                        ui.close();
                                    }
                                    if ui.button(textos.comando(Comando::Salida)).clicked() {
                                        mensajes.push(MensajeEditor::Seleccionar(id.clone()));
                                        mensajes.push(MensajeEditor::Comando(Comando::Salida));
                                        ui.close();
                                    }
                                });
                                // CPS junto a la duración: la misma métrica
                                // que resalta la barra de texto, para cazar
                                // líneas ilegibles desde la lista.
                                let valor = texto::cps_de(caption);
                                let avisos = state.cps_avisos;
                                let limite = state.cps_limite;
                                ui.label(
                                    RichText::new(format!("{valor:.1} CPS"))
                                        .font(tema::fuente(Estilo::Mono))
                                        .color(if avisos && valor > limite {
                                            tema::AMBAR
                                        } else {
                                            tema::TEXTO_3
                                        }),
                                );
                            });

                            if mostrar_iconos {
                                let y = fila.max.y - tema::ALTO_CHIP - tema::ESP_2;
                                let basura = egui::Rect::from_min_max(
                                    egui::pos2(borde_derecho - tema::ALTO_CHIP, y),
                                    egui::pos2(borde_derecho, y + tema::ALTO_CHIP),
                                );
                                let borrar = tooltip_con_atajo(
                                    textos.comando(Comando::Eliminar),
                                    comandos::atajo(Comando::Eliminar),
                                );
                                // El toast con «Deshacer» ya lo emite `main`
                                // al procesar `BorrarCaption`: aquí solo se
                                // publica el mensaje, sin lógica nueva.
                                if kit::icon_button_en(ui, basura, Icono::Papelera, &borrar)
                                    .clicked()
                                {
                                    mensajes.push(MensajeEditor::BorrarCaption(caption.id.clone()));
                                }
                            }
                        });
                    });

                    if respuesta.clicked() {
                        let modif = ui.input(|entrada| entrada.modifiers);
                        if modif.ctrl || modif.shift {
                            mensajes.push(MensajeEditor::SeleccionarConModificador {
                                id: caption.id.clone(),
                                ctrl: modif.ctrl,
                                shift: modif.shift,
                            });
                        } else {
                            mensajes.push(MensajeEditor::Seleccionar(caption.id.clone()));
                        }
                    }
                    if respuesta.double_clicked() {
                        mensajes.push(MensajeEditor::Seleccionar(caption.id.clone()));
                        mensajes.push(MensajeEditor::Comando(Comando::EditarTexto));
                    }
                    let id = caption.id.clone();
                    // Sin el guard de puntero: el menú se cerraba al mover el
                    // ratón fuera de la fila para pulsar una opción.
                    respuesta.context_menu(|ui| {
                        crate::ui::timeline::menu_contexto(ui, &id, mensajes, textos);
                    });
                }
            });
        state.scroll_lista_y = salida_scroll.state.offset.y;
    });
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
        let mut app = EditorApp::desde_proyecto_en(
            rod_core::Proyecto::nuevo(video),
            None,
            0.0,
            &std::env::temp_dir(),
        )
        .expect("abre el clip de prueba");
        app.editor.proyecto_mut().captions.push(rod_core::Caption {
            id: "c1".into(),
            inicio: 0.0,
            fin: 2.0,
            texto: "hola".into(),
            hablante_id: None,
        });
        app
    }

    #[test]
    fn el_menu_contextual_sigue_abierto_al_mover_el_raton() {
        use egui_kittest::kittest::Queryable;

        let mut estado = editor();
        let pintar = std::cell::Cell::new(false);
        let mut harness = egui_kittest::Harness::builder()
            .with_size(egui::vec2(420.0, 600.0))
            .build_ui(|ui| {
                if pintar.get() {
                    let _ = mostrar(ui, &mut estado, &ES);
                }
            });
        crate::ui::tipografia::instalar(&harness.ctx);
        harness.run();
        pintar.set(true);
        harness.run();
        // Clic derecho sobre la fila: abre su menú.
        harness.get_by_label("hola").click_secondary();
        harness.run();
        let etiqueta = ES.comando(Comando::Eliminar);
        harness.get_by_label(etiqueta);
        // Mover el ratón hasta la opción (fuera del rect de la fila) no debe
        // cerrarlo: era el bug del guard con `rect_contains_pointer`.
        harness.get_by_label(etiqueta).hover();
        harness.run();
        harness.get_by_label(etiqueta);
    }
}
