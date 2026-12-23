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

/// Firma barata de todo lo que `entradas` deriva: pestaña, búsqueda y los
/// campos que la tarjeta muestra. Permite cachear la lista sin clonar cada
/// `PresetAss` en cada frame.
fn firma(state: &EditorApp) -> u64 {
    use std::hash::{Hash, Hasher};

    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    (state.bib_tipo as u8).hash(&mut hasher);
    state.bib_busqueda.hash(&mut hasher);
    for entrada in &state.biblioteca.plantillas_estilo {
        entrada.preset.id.hash(&mut hasher);
        entrada.preset.nombre.hash(&mut hasher);
        rod_core::hash_estilo(&entrada.preset).hash(&mut hasher);
        entrada.rev.hash(&mut hasher);
        entrada.ultimo_uso.to_bits().hash(&mut hasher);
    }
    for entrada in &state.biblioteca.plantillas_hablante {
        entrada.id.hash(&mut hasher);
        entrada.name.hash(&mut hasher);
        entrada.tecla.hash(&mut hasher);
        entrada.color.hash(&mut hasher);
        rod_core::hash_estilo(&entrada.estilo).hash(&mut hasher);
        entrada.rev.hash(&mut hasher);
        entrada.ultimo_uso.to_bits().hash(&mut hasher);
    }
    for set in &state.biblioteca.sets_hablantes {
        set.id.hash(&mut hasher);
        set.nombre.hash(&mut hasher);
        set.rev.hash(&mut hasher);
        set.ultimo_uso.to_bits().hash(&mut hasher);
        for hablante in &set.hablantes {
            hablante.id.hash(&mut hasher);
            hablante.name.hash(&mut hasher);
            hablante.color.hash(&mut hasher);
            hablante.tecla.hash(&mut hasher);
            rod_core::hash_estilo(&hablante.estilo).hash(&mut hasher);
        }
    }
    hasher.finish()
}

/// `entradas` memoizada en la memoria de egui: el modal se repinta en cada
/// frame y clonar la biblioteca entera para dibujar era trabajo repetido.
fn entradas_cacheadas(ui: &egui::Ui, state: &EditorApp) -> std::sync::Arc<Vec<Entrada>> {
    let id = egui::Id::new("rod.biblioteca.entradas");
    let actual = firma(state);
    if let Some((guardada, entradas)) =
        ui.data(|datos| datos.get_temp::<(u64, std::sync::Arc<Vec<Entrada>>)>(id))
        && guardada == actual
    {
        return entradas;
    }
    let entradas = std::sync::Arc::new(entradas(state));
    ui.data_mut(|datos| {
        datos.insert_temp(id, (actual, std::sync::Arc::clone(&entradas)));
    });
    entradas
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
            let todas = entradas_cacheadas(ui, state);
            let mut por_uso: Vec<&Entrada> = todas.iter().collect();
            por_uso.sort_by(|a, b| b.ultimo_uso.total_cmp(&a.ultimo_uso));
            let recientes: Vec<&Entrada> = por_uso.into_iter().take(3).collect();
            let ids_recientes: Vec<&str> = recientes.iter().map(|e| e.id.as_str()).collect();
            let resto: Vec<&Entrada> = todas
                .iter()
                .filter(|entrada| !ids_recientes.contains(&entrada.id.as_str()))
                .collect();
            // Una fila de la rejilla: cabecera de sección o hasta tres
            // tarjetas. Se dibujan solo las que cruzan el viewport: con cien
            // plantillas, pintarlas todas por frame no aportaba nada.
            enum Fila<'a> {
                Cabecera(&'a str),
                Tarjetas(Vec<&'a Entrada>),
            }
            let mut filas = vec![Fila::Cabecera(textos.mas_recientes)];
            filas.extend(
                recientes
                    .chunks(3)
                    .map(|grupo| Fila::Tarjetas(grupo.to_vec())),
            );
            filas.push(Fila::Cabecera(textos.todos_demas));
            filas.extend(resto.chunks(3).map(|grupo| Fila::Tarjetas(grupo.to_vec())));

            let alto_nombre =
                ui.fonts_mut(|fuentes| fuentes.row_height(&tema::fuente(Estilo::CuerpoFuerte)));
            let alto_meta =
                ui.fonts_mut(|fuentes| fuentes.row_height(&tema::fuente(Estilo::Pequeno)));
            // Espejo del alto real de una tarjeta: margen 8×2, preview,
            // nombre, meta y botones, con 4 de aire entre bloques. La holgura
            // solo puede dibujar una fila de más (recortada), nunca solapar.
            let alto_tarjeta = tema::ESP_8 * 2.0
                + tema::ALTO_PREVIEW_STYLES
                + tema::ESP_4 * 3.0
                + alto_nombre
                + alto_meta
                + tema::ALTO_CONTROL
                + tema::ESP_2;
            let alto_cabecera = alto_meta + tema::ESP_8;
            let alturas: Vec<f32> = filas
                .iter()
                .map(|fila| match fila {
                    Fila::Cabecera(_) => alto_cabecera,
                    Fila::Tarjetas(_) => alto_tarjeta + tema::ESP_8,
                })
                .collect();
            let total: f32 = alturas.iter().sum();
            egui::ScrollArea::vertical()
                .max_height(420.0)
                .show_viewport(ui, |ui, viewport| {
                    ui.set_min_height(total);
                    // El alto de cada fila lo manda la estimación: el cursor
                    // se coloca sumando alturas, no con el layout de lo ya
                    // dibujado (que solo existe para las filas visibles).
                    ui.spacing_mut().item_spacing.y = 0.0;
                    let mut offset = 0.0_f32;
                    let mut inicio = 0;
                    while inicio < filas.len() && offset + alturas[inicio] <= viewport.min.y {
                        offset += alturas[inicio];
                        inicio += 1;
                    }
                    ui.add_space(offset);
                    let ancho_tarjeta = (ui.available_width() / 3.0 - tema::ESP_8).max(160.0);
                    for (indice, fila) in filas.iter().enumerate().skip(inicio) {
                        if offset >= viewport.max.y {
                            break;
                        }
                        let alto = alturas[indice];
                        let y = ui.cursor().min.y;
                        ui.scope_builder(
                            egui::UiBuilder::new()
                                .id_salt(("fila-biblioteca", indice))
                                .max_rect(egui::Rect::from_min_size(
                                    egui::pos2(ui.cursor().min.x, y),
                                    Vec2::new(ui.available_width(), alto),
                                )),
                            |ui| {
                                ui.spacing_mut().item_spacing.y = tema::ESP_4;
                                match fila {
                                    Fila::Cabecera(texto) => {
                                        ui.label(
                                            RichText::new(texto.to_uppercase())
                                                .font(tema::fuente(Estilo::Pequeno))
                                                .color(tema::TEXTO_2),
                                        );
                                    }
                                    Fila::Tarjetas(grupo) => {
                                        ui.horizontal(|ui| {
                                            for entrada in grupo {
                                                tarjeta(
                                                    ui,
                                                    state,
                                                    textos,
                                                    entrada,
                                                    mensajes,
                                                    ancho_tarjeta,
                                                );
                                            }
                                        });
                                    }
                                }
                            },
                        );
                        // Completa la fila hasta su alto estimado: si el
                        // contenido fue menor, el hueco deja el cursor donde
                        // dicen las alturas.
                        let usado = ui.cursor().min.y - y;
                        if usado < alto {
                            ui.add_space(alto - usado);
                        }
                        offset += alto;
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
                Some(preset) => {
                    let ambito = match entrada.kind {
                        TipoBiblioteca::Estilo => "bib-estilo",
                        TipoBiblioteca::Hablante => "bib-hablante",
                        TipoBiblioteca::Set => "bib-set",
                    };
                    vista_previa(
                        ui,
                        state,
                        preset,
                        textos,
                        &format!("{ambito}/{}", entrada.id),
                    );
                }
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
                // El campo nace al pulsar «Renombrar»: sin pedir foco, el
                // primer Enter o clic fuera no llega a él.
                let id_foco = egui::Id::new(("bib-renombrar-foco", &entrada.id));
                if ui.data(|datos| datos.get_temp::<bool>(id_foco).unwrap_or(false)) {
                    respuesta_campo.request_focus();
                    ui.data_mut(|datos| {
                        let _ = datos.remove_temp::<bool>(id_foco);
                    });
                }
                // «Cancelar» le quita el foco al campo: hay que mirar su clic
                // antes que el `lost_focus` o cancelar acababa guardando.
                let cancelar = ui.button(textos.cancelar);
                if cancelar.clicked() {
                    state.bib_renombrando = None;
                } else if respuesta_campo.lost_focus() {
                    let nombre = state.bib_borrador.clone();
                    mensajes.push(match entrada.kind {
                        TipoBiblioteca::Estilo => {
                            MensajeEditor::RenombrarPlantillaEstilo(entrada.id.clone(), nombre)
                        }
                        _ => MensajeEditor::RenombrarPlantillaHablante(entrada.id.clone(), nombre),
                    });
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
                    // La tarjeta aplica de verdad: antes solo seleccionaba y
                    // el usuario tenía que pulsar otra vez abajo.
                    mensajes.push(match entrada.kind {
                        TipoBiblioteca::Estilo => {
                            MensajeEditor::AplicarPlantillaEstilo(entrada.id.clone())
                        }
                        TipoBiblioteca::Hablante => {
                            MensajeEditor::AplicarPlantillaHablante(entrada.id.clone())
                        }
                        TipoBiblioteca::Set => MensajeEditor::AplicarSet(entrada.id.clone()),
                    });
                }
                if entrada.kind != TipoBiblioteca::Set {
                    kit::menu_boton(ui, textos.mas_acciones, |ui| {
                        if ui.button(textos.renombrar).clicked() {
                            state.bib_renombrando = Some(entrada.id.clone());
                            state.bib_borrador = entrada.nombre.clone();
                            ui.data_mut(|datos| {
                                datos.insert_temp(
                                    egui::Id::new(("bib-renombrar-foco", &entrada.id)),
                                    true,
                                );
                            });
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
        // La biblioteca real del usuario no entra en las pruebas.
        app.fijar_ruta_biblioteca(
            std::env::temp_dir().join(format!("rod-app-test-bib-{}.json", std::process::id())),
        );
        app
    }

    /// Arnés con el modal; `pintar` evita el primer frame, donde `set_fonts`
    /// todavía no se aplica (igual que el resto de pruebas de UI).
    fn arnes<'a>(
        estado: &'a mut EditorApp,
        mensajes: &'a std::cell::RefCell<Vec<MensajeEditor>>,
        pintar: &'a std::cell::Cell<bool>,
    ) -> egui_kittest::Harness<'a> {
        let mut harness = egui_kittest::Harness::builder()
            .with_size(egui::vec2(900.0, 700.0))
            .build_ui(move |ui| {
                if pintar.get() {
                    mostrar(ui.ctx(), estado, &ES, &mut mensajes.borrow_mut());
                }
            });
        crate::ui::tipografia::instalar(&harness.ctx);
        harness.run();
        pintar.set(true);
        harness.run();
        harness
    }

    fn plantilla(nombre: &str) -> rod_core::PlantillaEstilo {
        let mut preset = rod_core::preset_por_defecto();
        preset.id = format!("p-{nombre}");
        preset.nombre = nombre.to_owned();
        rod_core::PlantillaEstilo {
            preset,
            rev: 1,
            creado: 0.0,
            actualizado: 0.0,
            ultimo_uso: 0.0,
        }
    }

    #[test]
    fn la_tarjeta_de_la_biblioteca_aplica_la_plantilla() {
        use egui_kittest::kittest::Queryable;

        let mut estado = editor();
        estado.biblioteca_abierta = true;
        estado.bib_tipo = TipoBiblioteca::Estilo;
        estado.biblioteca.plantillas_estilo.push(plantilla("Única"));
        let mensajes = std::cell::RefCell::new(Vec::new());
        let pintar = std::cell::Cell::new(false);
        let mut harness = arnes(&mut estado, &mensajes, &pintar);
        // Sin selección previa, el único «Aplicar plantilla» es el de la
        // tarjeta: el de la barra inferior solo aparece con selección.
        harness.get_by_label(ES.aplicar_plantilla).click();
        harness.run();
        let emitidos = mensajes.borrow().clone();
        assert!(
            emitidos
                .iter()
                .any(|mensaje| matches!(mensaje, MensajeEditor::AplicarPlantillaEstilo(_))),
            "la tarjeta debe aplicar, no solo seleccionar: {emitidos:?}"
        );
    }

    #[test]
    fn la_rejilla_deja_de_dibujar_lo_que_queda_fuera_del_viewport() {
        use egui_kittest::kittest::Queryable;

        let mut estado = editor();
        estado.biblioteca_abierta = true;
        estado.bib_tipo = TipoBiblioteca::Estilo;
        for indice in 0..30 {
            estado
                .biblioteca
                .plantillas_estilo
                .push(plantilla(&format!("Plantilla {indice:02}")));
        }
        let mensajes = std::cell::RefCell::new(Vec::new());
        let pintar = std::cell::Cell::new(false);
        let mut harness = arnes(&mut estado, &mensajes, &pintar);
        assert!(harness.query_by_label("Plantilla 00").is_some());
        // La última fila no se dibuja hasta desplazarse.
        assert!(harness.query_by_label("Plantilla 29").is_none());
        harness.get_by_label("Plantilla 00").hover();
        harness.input_mut().events.push(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, -5000.0),
            modifiers: egui::Modifiers::NONE,
        });
        harness.run_steps(20);
        assert!(
            harness.query_by_label("Plantilla 00").is_none(),
            "la primera fila ya no está en el viewport"
        );
        assert!(
            harness.query_by_label("Plantilla 29").is_some(),
            "la última fila entra al desplazarse"
        );
    }
}
