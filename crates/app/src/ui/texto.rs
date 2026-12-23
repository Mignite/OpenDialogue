//! Barra única de edición del texto de un subtítulo, bajo el video.

use std::time::Duration;

use egui::{Key, RichText, Stroke, TextEdit, Vec2};

use crate::editor_app::{EditorApp, EstadoTexto, MensajeEditor};
use crate::textos::Textos;
use crate::ui::kit::{self, Icono};
use crate::ui::tema::{self, Estilo};

/// Alto extra que la barra añade al transporte cuando crece a varias líneas.
pub fn alto_extra(state: &EditorApp, _ancho: f32) -> f32 {
    (state.texto.lineas.saturating_sub(1)) as f32 * tema::ALTO_BARRA_TEXTO
}

/// Único formateador de timecode: `mm:ss.cc`, con `hh:` solo cuando el valor
/// llega a una hora. La lista y el transporte llaman a esta misma función, así
/// que no puede haber dos formatos distintos (C2/C3). Las centésimas se
/// redondean para que la duración reste exactamente los tiempos visibles.
///
/// Un vídeo de menos de una hora nunca alcanza el umbral, por lo que no muestra
/// horas; uno de una hora o más las muestra en los timecodes que las necesitan.
pub fn tiempo(segundos: f64) -> String {
    let centesimas = (segundos.max(0.0) * 100.0).round() as u64;
    let segundos = centesimas / 100;
    let centesima = centesimas % 100;
    if segundos >= 3600 {
        format!(
            "{:02}:{:02}:{:02}.{:02}",
            segundos / 3600,
            (segundos / 60) % 60,
            segundos % 60,
            centesima
        )
    } else {
        format!("{:02}:{:02}.{:02}", segundos / 60, segundos % 60, centesima)
    }
}

/// Duración calculada sobre las mismas centésimas que `tiempo`.
pub fn duracion(inicio: f64, fin: f64) -> String {
    let inicio = (inicio.max(0.0) * 100.0).round() as u64;
    let fin = (fin.max(0.0) * 100.0).round() as u64;
    let centesimas = fin.saturating_sub(inicio);
    format!("{}.{:02} s", centesimas / 100, centesimas % 100)
}

/// Ancho que el transporte pinta a la derecha del campo: velocidad, pista de
/// audio y el botón de volumen (el slider va dentro de su desplegable). Se
/// resta **antes** de fijar el ancho del `TextEdit` para que los controles no
/// se pinten encima del texto (C1).
pub fn ancho_reservado_derecha() -> f32 {
    // Huecos de 8: CPS→altavoz, altavoz→velocidad y el aire derecho.
    tema::ANCHO_BOTON_28 + (tema::ANCHO_DROPDOWN_VELOCIDAD - tema::ESP_8) + tema::ESP_8 * 3.0
}

/// Una sesión de tipeo se cierra sola tras ~3 s sin teclear: margen para
/// pensar a mitad de frase sin que el foco salte a los atajos, y aun así el
/// teclado vuelve a la timeline para asignar speakers al terminar la línea.
pub fn sesion_vencida(ultimo: Option<std::time::Instant>, ahora: std::time::Instant) -> bool {
    ultimo.is_some_and(|instante| ahora.duration_since(instante) > Duration::from_millis(3000))
}

/// Sincroniza el borrador con la línea activa (selección o playhead). Cuando
/// no hay línea, limpia el campo en vez de conservar el texto de la anterior.
pub fn sincronizar_objetivo(state: &mut EditorApp) {
    let objetivo = EstadoTexto::objetivo(state);
    let mismo = state.texto.objetivo == objetivo;
    // Con el mismo objetivo no hay nada que mirar salvo undo/redo: con foco
    // manda lo que el usuario escribe y sin objetivo se conserva el borrador
    // de una línea nueva.
    if mismo && (state.texto.foco || objetivo.is_none()) {
        return;
    }
    let texto = objetivo
        .as_ref()
        .and_then(|id| {
            state
                .editor
                .proyecto()
                .captions
                .iter()
                .find(|caption| &caption.id == id)
        })
        .map(|caption| caption.texto.clone())
        .unwrap_or_default();
    if mismo {
        // Undo/redo (o la edición inline) cambia el caption sin mover el
        // objetivo: sin foco, el borrador sigue al proyecto.
        if state.texto.borrador != texto {
            state.texto.borrador = texto.clone();
            state.texto.original = texto;
            state.texto.lineas = 1;
        }
        return;
    }
    state.texto.objetivo = objetivo;
    state.texto.borrador = texto.clone();
    state.texto.original = texto;
    state.texto.lineas = 1;
}

pub fn color_borde_campo(hay_linea: bool, foco: bool) -> egui::Color32 {
    if foco {
        tema::ACENTO
    } else if hay_linea {
        tema::BORDE
    } else {
        tema::COLOR_SIN_HABLANTE
    }
}

fn pintar_borde_rayado(painter: &egui::Painter, rect: egui::Rect, color: egui::Color32) {
    /// Paso y longitud de trazo del borde del campo sin línea activa.
    const PASO: f32 = tema::ANCHO_SCROLLBAR;
    const TRAZO: f32 = PASO / 2.0;
    let trazo = Stroke::new(tema::GROSOR_BORDE, color);
    let mut x = rect.min.x;
    while x < rect.max.x {
        painter.line_segment(
            [
                egui::pos2(x, rect.min.y),
                egui::pos2((x + TRAZO).min(rect.max.x), rect.min.y),
            ],
            trazo,
        );
        painter.line_segment(
            [
                egui::pos2(x, rect.max.y),
                egui::pos2((x + TRAZO).min(rect.max.x), rect.max.y),
            ],
            trazo,
        );
        x += PASO;
    }
}

/// Caracteres por segundo de una línea: largo del texto sobre su duración.
/// Es la métrica de legibilidad de subtítulos; por encima de
/// [`tema::CPS_MAXIMO`] se marca en ámbar. Duración cero no divide por cero.
pub fn cps_de(caption: &rod_core::Caption) -> f32 {
    let duracion = (caption.fin - caption.inicio).max(0.001) as f32;
    caption.texto.chars().count() as f32 / duracion
}

fn cps(state: &EditorApp) -> f32 {
    let Some(id) = EstadoTexto::objetivo(state) else {
        return 0.0;
    };
    let Some(caption) = state
        .editor
        .proyecto()
        .captions
        .iter()
        .find(|caption| caption.id == id)
    else {
        return 0.0;
    };
    cps_de(caption)
}

/// Deja todo el borrador seleccionado en el campo (como Ctrl+A): con la
/// tecla de editar, teclear reemplaza el texto en vez de insertar al final.
pub(crate) fn seleccionar_todo(ui: &egui::Ui, respuesta: &egui::Response, caracteres: usize) {
    let mut estado = egui::TextEdit::load_state(ui.ctx(), respuesta.id).unwrap_or_default();
    let inicio = egui::text::CCursor {
        index: 0,
        prefer_next_row: false,
    };
    let fin = egui::text::CCursor {
        index: caracteres,
        prefer_next_row: true,
    };
    estado
        .cursor
        .set_char_range(Some(egui::text::CCursorRange::two(inicio, fin)));
    egui::TextEdit::store_state(ui.ctx(), respuesta.id, estado);
}

/// Dibuja la barra. Devuelve mensajes para el bucle del editor.
pub fn mostrar(ui: &mut egui::Ui, state: &mut EditorApp, textos: &Textos) -> Vec<MensajeEditor> {
    let mut mensajes = Vec::new();
    sincronizar_objetivo(state);
    let objetivo = EstadoTexto::objetivo(state);
    // El punto usa el color de identidad del hablante (el de su preset): el
    // campo `color` guardado es de proyectos viejos y ya no manda en la UI.
    let (nombre, color) = objetivo
        .as_ref()
        .and_then(|id| {
            let proyecto = state.editor.proyecto();
            let hablante_id = proyecto
                .captions
                .iter()
                .find(|caption| &caption.id == id)
                .and_then(|caption| caption.hablante_id.as_ref())?;
            proyecto
                .hablantes
                .iter()
                .enumerate()
                .find(|(_, hablante)| &hablante.id == hablante_id)
                .map(|(indice, hablante)| {
                    (
                        hablante.nombre.clone(),
                        tema::color(&rod_core::color_identidad(
                            hablante,
                            indice,
                            &proyecto.presets,
                        )),
                    )
                })
        })
        .unwrap_or_else(|| (textos.sin_hablante.to_owned(), tema::TEXTO_3));

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = tema::ESP_8;
        kit::punto(ui, color, tema::ESP_8);
        // Nombre + chevron en un solo `LayoutJob`: el glifo de Phosphor entra
        // como reserva de Proportional, así que comparte botón sin familia propia.
        let mut etiqueta = egui::text::LayoutJob::default();
        etiqueta.append(
            &nombre,
            0.0,
            egui::text::TextFormat {
                font_id: tema::fuente(Estilo::Pequeno),
                color: tema::TEXTO,
                ..Default::default()
            },
        );
        etiqueta.append(
            kit::glifo(Icono::ChevronAbajo),
            tema::ESP_4,
            egui::text::TextFormat {
                font_id: egui::FontId::proportional(tema::TAMANO_ICONO),
                color: tema::TEXTO_2,
                ..Default::default()
            },
        );
        let chip = egui::containers::menu::MenuButton::from_button(
            egui::Button::new(etiqueta)
                .frame(false)
                .min_size(egui::vec2(tema::ANCHO_BOTON_28, tema::ALTO_BOTON_CHICO)),
        )
        .ui(ui, |ui| {
            if ui.button(textos.sin_hablante).clicked() {
                mensajes.push(MensajeEditor::AsignarHablante(None));
                ui.close();
            }
            for hablante in &state.editor.proyecto().hablantes {
                let nombre = RichText::new(&hablante.nombre).font(tema::fuente(Estilo::Pequeno));
                if ui.button(nombre).clicked() {
                    mensajes.push(MensajeEditor::AsignarHablante(Some(hablante.id.clone())));
                    ui.close();
                }
            }
        });
        let _ = chip;

        let reserva = ancho_reservado_derecha();
        let libre = (ui.available_width() - reserva).max(0.0);
        let mostrar_cps = libre >= tema::ANCHO_MINIMO_TEXTO;
        let valor_cps = cps(state);
        let texto_cps = format!("{valor_cps:.1} CPS");
        // El ancho se mide con la fuente real: estimarlo de más dejaba un
        // hueco muerto entre el CPS y el altavoz.
        let ancho_cps = if mostrar_cps {
            ui.fonts_mut(|fuentes| {
                fuentes
                    .layout_no_wrap(
                        texto_cps.clone(),
                        tema::fuente(Estilo::Pequeno),
                        tema::TEXTO,
                    )
                    .size()
                    .x
            })
        } else {
            0.0
        };
        // El ancho del CPS se mide con la fuente real, y se le suman los
        // huecos del layout: 4 tras el campo + 4 de aire antes del CPS +
        // 4 de separación tras la etiqueta + 8 hasta el altavoz.
        let ancho = (libre - ancho_cps - tema::ESP_4 * 3.0 - tema::ESP_8).max(tema::ESP_72);
        // Con una sola línea usamos el TextEdit simple (más barato); si el
        // usuario pide salto, cambiamos a multicampo en este mismo frame para
        // que egui inserte el '\n' en la posición correcta del cursor.
        //
        // Todo se decide con el foco real del frame anterior: con el foco en
        // otro panel, Shift+Enter y Enter son de ese panel, no de esta barra.
        let id_campo = ui.id().with("barra-texto");
        let foco_previo = ui.memory(|memoria| memoria.focused()) == Some(id_campo);
        if foco_previo
            && ui.input(|entrada| entrada.key_pressed(Key::Enter) && entrada.modifiers.shift)
        {
            state.texto.lineas = state.texto.lineas.saturating_add(1).min(3);
        }
        let lineas = state.texto.lineas.clamp(1, 3) as usize;
        // Enter confirma: se consume ANTES del TextEdit para que no inserte el
        // '\n' a mitad de texto (multilínea) y luego se cierre dejándolo.
        let enter_confirmar = foco_previo
            && ui.input(|entrada| entrada.modifiers == egui::Modifiers::NONE)
            && ui.input_mut(|entrada| entrada.consume_key(egui::Modifiers::NONE, Key::Enter));
        let pista = if objetivo.is_some() {
            ""
        } else {
            textos.sin_seleccion
        };
        let respuesta = if lineas == 1 {
            ui.add(
                TextEdit::singleline(&mut state.texto.borrador)
                    .id(id_campo)
                    .hint_text(pista)
                    .font(tema::fuente(Estilo::Cuerpo))
                    .desired_width(ancho)
                    .frame(false),
            )
        } else {
            ui.add(
                TextEdit::multiline(&mut state.texto.borrador)
                    .id(id_campo)
                    .hint_text(pista)
                    .font(tema::fuente(Estilo::Cuerpo))
                    .desired_rows(lineas)
                    .min_size(Vec2::new(ancho, tema::ALTO_BARRA_TEXTO * lineas as f32))
                    .frame(false),
            )
        };
        let color_borde = color_borde_campo(objetivo.is_some(), false);
        if state.texto.foco || respuesta.has_focus() {
            kit::anillo_foco(ui, &respuesta);
        } else if objetivo.is_some() {
            ui.painter().rect_stroke(
                respuesta.rect.expand(tema::ESP_2),
                tema::radio_control(),
                Stroke::new(tema::GROSOR_BORDE, color_borde),
                egui::StrokeKind::Inside,
            );
        } else {
            pintar_borde_rayado(
                ui.painter(),
                respuesta.rect.expand(tema::ESP_2),
                color_borde,
            );
        }
        let solicitar_foco = state.texto.foco && !respuesta.has_focus();
        if solicitar_foco {
            respuesta.request_focus();
        }
        let mut cerrada = false;
        if respuesta.has_focus() {
            // Editar pausa el video (y al terminar se reanuda si corría).
            crate::editor_app::pausar_para_editar(state);
            if state.texto.seleccionar_todo {
                state.texto.seleccionar_todo = false;
                seleccionar_todo(ui, &respuesta, state.texto.borrador.chars().count());
            }
            if objetivo.is_some() && state.texto.borrador != state.texto.original {
                update_texto(state);
            }
            if respuesta.changed() {
                state.texto.ultimo_tipeo = Some(std::time::Instant::now());
            }
            if sesion_vencida(state.texto.ultimo_tipeo, std::time::Instant::now()) {
                EstadoTexto::cerrar_sesion(state);
                respuesta.surrender_focus();
                cerrada = true;
            } else if state.texto.ultimo_tipeo.is_some() {
                ui.ctx().request_repaint_after(Duration::from_millis(200));
            }
            if !cerrada && enter_confirmar {
                // Enter no llegó al TextEdit (se consumió antes): no queda un
                // '\n' suelto a mitad de texto. Se recorta el final igual.
                if state.texto.borrador.ends_with('\n') {
                    state.texto.borrador.pop();
                }
                EstadoTexto::cerrar_sesion(state);
                respuesta.surrender_focus();
                cerrada = true;
            } else if !cerrada && ui.input(|entrada| entrada.key_pressed(Key::Escape)) {
                EstadoTexto::revertir(state);
                respuesta.surrender_focus();
                cerrada = true;
            } else if !cerrada
                && lineas == 1
                && ui.input(|entrada| entrada.key_pressed(Key::ArrowUp))
            {
                crate::editor_app::ciclar_bajo_playhead(state, -1);
                sincronizar_objetivo(state);
            } else if !cerrada
                && lineas == 1
                && ui.input(|entrada| entrada.key_pressed(Key::ArrowDown))
            {
                crate::editor_app::ciclar_bajo_playhead(state, 1);
                sincronizar_objetivo(state);
            } else {
                state.texto.lineas =
                    (state.texto.borrador.matches('\n').count().clamp(0, 2) + 1) as u8;
            }
        }
        if respuesta.lost_focus() && state.texto.foco {
            EstadoTexto::cerrar_sesion(state);
        }
        if !cerrada && !solicitar_foco && !state.texto.foco {
            state.texto.foco = respuesta.has_focus();
        }
        state.texto.nueva_linea = objetivo.is_none();

        if mostrar_cps {
            let color = if state.cps_avisos && valor_cps > state.cps_limite {
                tema::AMBAR
            } else {
                tema::TEXTO_2
            };
            // Huecos explícitos (4 tras el campo, 8 hasta el altavoz): con el
            // spacing automático el CPS quedaba a distancias distintas.
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.add_space(tema::ESP_4);
            ui.label(
                RichText::new(&texto_cps)
                    .font(tema::fuente(Estilo::Pequeno))
                    .color(color),
            );
            ui.add_space(tema::ESP_8);
        }
    });
    mensajes
}

fn update_texto(state: &mut EditorApp) {
    let Some(id) = EstadoTexto::objetivo(state) else {
        return;
    };
    crate::editor_app::update(
        state,
        MensajeEditor::EditarEnVivo(id, state.texto.borrador.clone()),
    );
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
        app.editor.seleccionar_uno("c1");
        app
    }

    #[test]
    fn el_borrador_sigue_al_proyecto_tras_undo_sin_foco() {
        let mut estado = editor();
        // Estado tras cerrar una sesión sobre «hola».
        estado.texto.objetivo = Some("c1".into());
        estado.texto.borrador = "hola".into();
        estado.texto.original = "hola".into();
        estado.texto.foco = false;
        // Undo/redo restaura otro texto en el caption sin mover el objetivo.
        if let Some(caption) = estado
            .editor
            .proyecto_mut()
            .captions
            .iter_mut()
            .find(|caption| caption.id == "c1")
        {
            caption.texto = "adios".into();
        }
        sincronizar_objetivo(&mut estado);
        assert_eq!(estado.texto.borrador, "adios");
        assert_eq!(estado.texto.original, "adios");
        // Con foco manda lo que el usuario escribe: no se pisa.
        estado.texto.foco = true;
        estado.texto.borrador = "escribiendo".into();
        sincronizar_objetivo(&mut estado);
        assert_eq!(estado.texto.borrador, "escribiendo");
    }

    #[test]
    fn shift_enter_solo_expande_la_barra_con_su_foco() {
        let estado = std::cell::RefCell::new(editor());
        let mut otro_texto = String::new();
        let pintar = std::cell::Cell::new(false);
        // Fase 0: el foco está en otro campo. Fase 1: se deja a la barra.
        let fase = std::cell::Cell::new(0u8);
        let mut harness = egui_kittest::Harness::builder()
            .with_size(egui::vec2(1000.0, 300.0))
            .build_ui(|ui| {
                if pintar.get() {
                    let _ = mostrar(ui, &mut estado.borrow_mut(), &ES);
                    if fase.get() == 0 {
                        let otro = ui.add(egui::TextEdit::singleline(&mut otro_texto));
                        otro.request_focus();
                    }
                }
            });
        crate::ui::tipografia::instalar(&harness.ctx);
        harness.run();
        pintar.set(true);
        harness.run();
        // Con el foco fuera, Shift+Enter no toca las líneas de la barra.
        harness.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::Enter);
        harness.step();
        assert_eq!(
            estado.borrow().texto.lineas,
            1,
            "el salto era de otro panel"
        );
        // Con el foco dentro, sí expande.
        fase.set(1);
        estado.borrow_mut().texto.foco = true;
        harness.run();
        harness.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::Enter);
        // Un paso basta: la barra pide repintado mientras hay tipeo reciente.
        harness.step();
        assert_eq!(
            estado.borrow().texto.lineas,
            2,
            "Shift+Enter debe añadir una línea"
        );
    }

    #[test]
    fn el_cps_es_caracteres_por_segundo() {
        let caption = |texto: &str, inicio: f64, fin: f64| rod_core::Caption {
            id: "c".into(),
            inicio,
            fin,
            texto: texto.into(),
            hablante_id: None,
        };
        assert!((cps_de(&caption("hola", 0.0, 2.0)) - 2.0).abs() < 0.01);
        assert!((cps_de(&caption("12345678901234567890", 0.0, 1.0)) - 20.0).abs() < 0.01);
        // Duración cero no divide por cero ni da NaN.
        assert!(cps_de(&caption("hola", 1.0, 1.0)).is_finite());
    }

    #[test]
    fn timecode_y_duracion_comparten_base() {
        assert_eq!(tiempo(473.13), "07:53.13");
        assert_eq!(tiempo(0.32), "00:00.32");
        // Las horas aparecen solo a partir de una hora de vídeo.
        assert_eq!(tiempo(3600.0), "01:00:00.00");
        assert_eq!(tiempo(3661.5), "01:01:01.50");
        // Antes la lista mostraba 1.54 s para 12.46 − 10.93.
        assert_eq!(duracion(10.93, 12.46), "1.53 s");
        assert_eq!(duracion(2.0, 2.0), "0.00 s");
    }

    #[test]
    fn la_reserva_deja_hueco_para_audio_volumen_y_velocidad() {
        // Huecos de 8 px: CPS→altavoz, altavoz→velocidad y el aire derecho.
        assert_eq!(
            ancho_reservado_derecha(),
            tema::ANCHO_BOTON_28
                + (tema::ANCHO_DROPDOWN_VELOCIDAD - tema::ESP_8)
                + tema::ESP_8 * 3.0
        );
    }
}
