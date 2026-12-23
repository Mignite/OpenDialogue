//! Timeline dibujada con `egui::Painter`: regla con marcas, carriles con
//! nombre, clips con el color del hablante y playhead. El significado de cada
//! gesto sigue en `timeline::pulsar`, que es código probado.

use std::collections::HashSet;

use egui::{Color32, FontId, RichText, Ui, Vec2};

use crate::comandos::{Comando, MapaAtajos};
use crate::editor_app::{CampoHablante, EditorApp, MensajeEditor};
use crate::textos::Textos;
use crate::timeline::{self, ALTO_CARRIL, ALTO_REGLA, Mensaje, Vista};
use crate::ui::editor::{AlturaPista, MedidasEditor};
use crate::ui::kit::{self, Icono};
use crate::ui::tema::{self, Estilo};

/// El slider va en 0–100; `Vista.escala` está en segundos/píxel, así que el
/// mapeo es logarítmico entre los límites de la vista. El máximo lo pasa
/// quien llama (`ESCALA_MAXIMA` o la escala actual si el encaje la dejó por
/// encima): con el tope manual fijo, el slider se clavaba en 100 en vídeos
/// largos y el primer toque saltaba al rango manual.
pub fn zoom_desde_slider(valor: f32, maxima: f64) -> f64 {
    let t = f64::from(valor.clamp(0.0, 100.0)) / 100.0;
    Vista::ESCALA_MINIMA * (maxima / Vista::ESCALA_MINIMA).powf(t)
}

pub fn slider_desde_zoom(escala: f64, maxima: f64) -> f32 {
    let escala = escala.clamp(Vista::ESCALA_MINIMA, maxima);
    (100.0 * (escala / Vista::ESCALA_MINIMA).ln() / (maxima / Vista::ESCALA_MINIMA).ln()) as f32
}

/// Suelo de la escala de la onda: por debajo de −48 dB respecto al pico del
/// video se pinta el trazo mínimo. En lineal, un golpe fuerte al final deja
/// el resto del vídeo plano contra el centro; en decibelios se sigue leyendo.
pub const SUELO_DB: f64 = -48.0;

/// Altura (medio alto) de un pico de la onda en escala logarítmica de
/// decibelios relativos al pico global del video.
pub fn altura_pico(valor: f32, pico: f32, altura: f32) -> f32 {
    let relativo = (f64::from(valor) / f64::from(pico.max(0.001))).clamp(0.0, 1.0);
    let db = 20.0 * relativo.max(1e-4).log10();
    let normalizado = ((db - SUELO_DB) / -SUELO_DB).clamp(0.0, 1.0);
    (normalizado as f32 * altura * 0.5).max(tema::GROSOR_BORDE)
}

/// Divisor vertical de un píxel entre grupos de la cabecera.
fn divisor_vertical(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(tema::GROSOR_BORDE, tema::ALTO_CHIP),
        egui::Sense::hover(),
    );
    ui.painter()
        .rect_filled(rect, egui::CornerRadius::ZERO, tema::BORDE);
}

/// Botón de la cabecera: la misma caja para iconos y texto, 28 px de alto y
/// relleno de selección cuando está activo. El atajo va siempre en mono.
fn boton_toolbar(
    ui: &mut Ui,
    contenido: &str,
    icono: bool,
    tooltip: &str,
    atajo: &str,
    activo: bool,
) -> egui::Response {
    let fuente = if icono {
        FontId::proportional(tema::TAMANO_ICONO)
    } else {
        tema::fuente(Estilo::Pequeno)
    };
    let respuesta = ui.add(
        egui::Button::new(RichText::new(contenido).font(fuente).color(if activo {
            tema::TEXTO
        } else {
            tema::TEXTO_2
        }))
        .fill(if activo {
            tema::SELECCION_FILA
        } else {
            Color32::TRANSPARENT
        })
        .stroke(egui::Stroke::NONE)
        .corner_radius(tema::radio_control())
        .min_size(Vec2::new(tema::ANCHO_BOTON_28, tema::ALTO_CONTROL)),
    );
    if respuesta.has_focus() {
        kit::anillo_foco(ui, &respuesta);
    }
    respuesta.on_hover_ui(move |ui| {
        ui.label(
            RichText::new(tooltip)
                .font(tema::fuente(Estilo::Base))
                .color(tema::TEXTO),
        );
        ui.label(
            RichText::new(atajo)
                .font(tema::fuente(Estilo::Mono))
                .color(tema::TEXTO_3),
        );
    })
}

/// Qué borde del área de pistas tiene captiones fuera de vista:
/// (ocultas arriba, ocultas abajo).
pub fn pistas_ocultas_en_bordes(scroll: f32, max_scroll: f32) -> (bool, bool) {
    (scroll > 0.5, max_scroll > 0.5 && scroll < max_scroll - 0.5)
}

/// Barra de herramientas de 32 px: tamaño | ajuste y filtro | edición |
/// vista | zoom. Ratón, menú contextual y atajos emiten los mismos comandos.
pub fn toolbar(
    ui: &mut Ui,
    state: &mut EditorApp,
    textos: &Textos,
    medidas: &mut MedidasEditor,
) -> Vec<MensajeEditor> {
    // `editor::show` todavía no pasa el mapa configurable; mientras tanto el
    // registro por defecto es la fuente de los atajos que se muestran.
    let atajos = MapaAtajos::por_defecto();
    let mut mensajes = Vec::new();
    ui.allocate_ui_with_layout(
        Vec2::new(ui.available_width(), tema::ALTO_TOOLBAR_TIMELINE),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.spacing_mut().item_spacing.x = tema::ESP_4;
            tema::etiqueta(ui, textos.timeline.to_uppercase());
            ui.add_space(tema::ESP_8);

            // Vista: altura de pista y filtro de vacías viven en un menú
            // (se tocan una vez); la toolbar deja solo lo frecuente.
            let (respuesta_vista, _interior_vista) =
                egui::containers::menu::MenuButton::from_button(
                    egui::Button::new(textos.seccion_ver)
                        .frame(false)
                        .min_size(egui::Vec2::new(tema::ESP_8, tema::ALTO_CONTROL)),
                )
                .ui(ui, |ui| {
                    for (altura, etiqueta) in [
                        (AlturaPista::Pequeña, "S"),
                        (AlturaPista::Mediana, "M"),
                        (AlturaPista::Grande, "L"),
                    ] {
                        ui.selectable_value(&mut medidas.altura_pista, altura, etiqueta);
                    }
                    ui.separator();
                    let mut ocultar = medidas.ocultar_vacios;
                    if ui
                        .checkbox(&mut ocultar, textos.hide_empty_tracks)
                        .changed()
                    {
                        medidas.ocultar_vacios = ocultar;
                        state.scroll_pistas = 0.0;
                    }
                });
            respuesta_vista.widget_info(|| {
                egui::WidgetInfo::labeled(egui::WidgetType::Button, true, textos.seccion_ver)
            });
            let _ = respuesta_vista.on_hover_text(textos.seccion_ver);
            divisor_vertical(ui);

            // Ajuste y filtro.
            // El ancho publicado por la timeline es el del frame anterior;
            // antes de la primera medida se usa el ancho disponible.
            let ancho = if state.ancho_timeline > 0.0 {
                state.ancho_timeline
            } else {
                ui.available_width() - medidas.ancho_gutter - tema::ANCHO_SCROLLBAR
            };
            if boton_toolbar(
                ui,
                textos.fit_all,
                false,
                textos.fit_all,
                textos.sin_atajo,
                false,
            )
            .clicked()
            {
                state.vista = state.vista.encajar(state.duration, ancho);
                state.scroll_pistas = 0.0;
            }
            let atajo_snap = atajos.atajo(Comando::AlternarSnap).map(|a| a.to_string());
            if kit::icon_button(
                ui,
                Icono::Iman,
                state.snap,
                textos.comando(Comando::AlternarSnap),
                atajo_snap.as_deref(),
            )
            .clicked()
            {
                mensajes.push(MensajeEditor::Comando(Comando::AlternarSnap));
            }
            divisor_vertical(ui);

            // Edición.
            for (comando, icono) in [
                (Comando::Eliminar, Icono::Papelera),
                (Comando::Dividir, Icono::Dividir),
                (Comando::Unir, Icono::Unir),
            ] {
                let atajo = atajos.atajo(comando).map(|a| a.to_string());
                if kit::icon_button(ui, icono, false, textos.comando(comando), atajo.as_deref())
                    .clicked()
                {
                    mensajes.push(MensajeEditor::Comando(comando));
                }
            }
            divisor_vertical(ui);

            // Vista. El ojo muestra/oculta el inspector derecho; no hay un
            // `Comando` registrado para él, así que no lleva atajo fingido.
            if kit::icon_button(ui, Icono::Objetivo, state.seguir, textos.seguir, None).clicked() {
                mensajes.push(MensajeEditor::Seguir);
            }
            if kit::icon_button(
                ui,
                Icono::Ojo,
                medidas.panel_visible,
                textos.seccion_ver,
                None,
            )
            .clicked()
            {
                medidas.panel_visible = !medidas.panel_visible;
            }
            divisor_vertical(ui);

            // Zoom pegado al borde derecho.
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let maxima = Vista::escala_maxima(state.duration, state.ancho_timeline)
                    .max(state.vista.escala);
                let mut zoom = slider_desde_zoom(state.vista.escala, maxima);
                let slider = ui.add_sized(
                    Vec2::new(tema::ANCHO_SLIDER_ZOOM, tema::ALTO_CHIP),
                    egui::Slider::new(&mut zoom, 0.0..=100.0)
                        .show_value(false)
                        .handle_shape(egui::style::HandleShape::Rect { aspect_ratio: 0.5 }),
                );
                if slider.changed() {
                    let nueva = zoom_desde_slider(zoom, maxima);
                    mensajes.push(MensajeEditor::Zoom(state.vista.escala / nueva));
                }
                let respuesta = slider.on_hover_ui(|ui| {
                    ui.label(
                        RichText::new("Zoom")
                            .font(tema::fuente(Estilo::Base))
                            .color(tema::TEXTO),
                    );
                    ui.label(
                        RichText::new("Rueda: desplaza · Shift: pistas · Ctrl: zoom")
                            .font(tema::fuente(Estilo::Mono))
                            .color(tema::TEXTO_3),
                    );
                });
                if respuesta.has_focus() {
                    kit::anillo_foco(ui, &respuesta);
                }
            });
        },
    );
    mensajes
}

/// Menú contextual compartido por filas y clips.
pub fn menu_contexto(ui: &mut Ui, id: &str, mensajes: &mut Vec<MensajeEditor>, textos: &Textos) {
    // El menú actúa sobre lo que el usuario señaló, no sobre la selección previa.
    mensajes.push(MensajeEditor::Seleccionar(id.to_owned()));
    if ui.button(textos.comando(Comando::Eliminar)).clicked() {
        mensajes.push(MensajeEditor::Comando(Comando::Eliminar));
        ui.close();
    }
    if ui.button(textos.comando(Comando::Dividir)).clicked() {
        mensajes.push(MensajeEditor::Comando(Comando::Dividir));
        ui.close();
    }
    if ui.button(textos.comando(Comando::Unir)).clicked() {
        mensajes.push(MensajeEditor::UnirConSiguiente(id.to_owned()));
        ui.close();
    }
}

/// Carriles que caben bajo la regla en un panel de la altura dada.
pub fn filas_visibles(alto: f32) -> usize {
    (((alto - ALTO_REGLA) / ALTO_CARRIL).floor().max(1.0)) as usize
}

/// Cuántas filas se pueden desplazar: las que sobran tras las visibles.
pub fn max_scroll_pistas(filas: usize, alto: f32) -> f32 {
    filas.saturating_sub(filas_visibles(alto)) as f32
}

/// Nueva posición de scroll tras una muesca de rueda, acotada al rango útil.
pub fn desplazar(scroll: f32, lineas: f32, filas: usize, alto: f32) -> f32 {
    (scroll + lineas).clamp(0.0, max_scroll_pistas(filas, alto))
}

/// Gestos posibles de la rueda sobre el timeline. `Zoom` y `Pan` van
/// invertidos respecto al delta crudo (rueda arriba acerca o lleva al
/// principio); `Pistas` usa el convenio nativo (girar hacia abajo avanza
/// por los carriles).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Rueda {
    Zoom(f32),
    Pan(f32),
    Pistas(f32),
}

/// Reparte la rueda según el modificador: sin modificador desplaza en el
/// tiempo (lo más frecuente), Shift recorre las pistas y Ctrl hace zoom.
/// egui 0.33 mueve la muesca a `.x` cuando Shift está pulsado y deja `.y` a
/// 0, así que en ese caso las pistas leen `.x`. El pan y el zoom van
/// invertidos respecto al delta crudo: rueda arriba (delta positivo) lleva
/// la ventana hacia el principio y acerca, como en el resto de editores.
pub fn gesto_rueda(modificadores: egui::Modifiers, delta: egui::Vec2) -> Rueda {
    if modificadores.ctrl || modificadores.command {
        Rueda::Zoom(-delta.y / 40.0)
    } else if modificadores.shift {
        Rueda::Pistas(-delta.x / 40.0)
    } else {
        let vertical = if delta.y != 0.0 { delta.y } else { delta.x };
        Rueda::Pan(-vertical / 40.0)
    }
}

/// Scroll que se puede usar este frame, aunque el estado venga de una vista
/// con más hablantes (se borran y el recorrido desaparece).
pub fn scroll_visible(scroll: f32, filas: usize, alto: f32) -> f32 {
    scroll.clamp(0.0, max_scroll_pistas(filas, alto))
}

/// Posición de scroll que corresponde a un punto de la scrollbar.
pub fn scroll_desde_barra(y_rel: f32, alto: f32, filas: usize) -> f32 {
    let max = max_scroll_pistas(filas, alto);
    if alto <= 0.0 || max <= 0.0 {
        return 0.0;
    }
    (y_rel / alto * max).clamp(0.0, max)
}

/// Etiqueta adaptativa: `m:ss` para ticks de 1 s o más, `m:ss.d` si no.
fn etiqueta_regla(segundos: f64, paso: f64) -> String {
    let minutos = (segundos / 60.0).floor() as u64;
    let resto = segundos - minutos as f64 * 60.0;
    if paso >= 1.0 {
        format!("{minutos}:{:02}", resto.floor() as u64)
    } else {
        format!("{minutos}:{:04.1}", resto)
    }
}

/// Coordenada local -> carril absoluto. La regla no se desplaza: un clic ahí
/// sigue pidiendo buscar tiempo, aunque las pistas estén bajadas.
pub fn punto(rel: egui::Vec2, scroll: f32) -> timeline::Punto {
    let y = if rel.y < ALTO_REGLA {
        rel.y
    } else {
        rel.y + scroll * ALTO_CARRIL
    };
    timeline::Punto::new(rel.x - tema::ANCHO_GUTTER, y)
}

/// Punto lógico para `pulsar`: la y sintética conserva la altura fija que la
/// lógica de arrastre espera, aunque en pantalla el carril esté contraído.
fn punto_en_fila(x: f32, fila_modelo: usize) -> timeline::Punto {
    timeline::Punto::new(
        x,
        ALTO_REGLA + fila_modelo as f32 * ALTO_CARRIL + ALTO_CARRIL / 2.0,
    )
}

/// Marcador de borde cuando el tiempo sale del área visible. `true` = izquierda.
pub fn marca_borde(x: f32, min: f32, max: f32) -> Option<(f32, bool)> {
    if x < min {
        Some((min, true))
    } else if x > max {
        Some((max, false))
    } else {
        None
    }
}

pub fn playhead(state: &EditorApp) -> f64 {
    if state.position.is_finite() && state.duration.is_finite() {
        state.tiempo_ui()
    } else {
        0.0
    }
}

fn pintar_borde_punteado(painter: &egui::Painter, rect: egui::Rect, color: Color32) {
    const PASO: f32 = 12.0;
    let mut x = rect.min.x;
    while x < rect.max.x {
        painter.line_segment(
            [
                egui::pos2(x.min(rect.max.x), rect.min.y),
                egui::pos2((x + tema::ESP_2).min(rect.max.x), rect.min.y),
            ],
            egui::Stroke::new(tema::GROSOR_BORDE, color),
        );
        painter.line_segment(
            [
                egui::pos2(x.min(rect.max.x), rect.max.y),
                egui::pos2((x + tema::ESP_2).min(rect.max.x), rect.max.y),
            ],
            egui::Stroke::new(tema::GROSOR_BORDE, color),
        );
        x += PASO;
    }
}

/// Un clip seleccionado siempre gana; sin hablante y sin selección usa el gris.
pub fn color_borde_clip(
    hablante: Option<(usize, &rod_core::Hablante)>,
    seleccionado: bool,
    presets: &[rod_core::PresetAss],
) -> egui::Color32 {
    if seleccionado {
        return tema::ACENTO;
    }
    hablante.map_or(tema::COLOR_SIN_HABLANTE, |(indice, hablante)| {
        tema::color(&rod_core::color_identidad(hablante, indice, presets))
    })
}

/// Paso de regla redondo: 0,5 / 1 / 2 / 5 / 10 s… hasta días según el zoom. La
/// escalera no se queda en un minuto: en vídeos largos alejados al encaje, un
/// paso fijo de 60 s deja las etiquetas pegadas unas a otras.
fn paso_de_regla(escala: f64) -> f64 {
    for paso in [
        0.5, 1.0, 2.0, 5.0, 10.0, 30.0, 60.0, 120.0, 300.0, 600.0, 1800.0, 3600.0, 7200.0, 14400.0,
        28800.0, 86400.0,
    ] {
        if paso / escala >= 70.0 {
            return paso;
        }
    }
    86400.0
}

/// Un carril tal como se ve: el índice `modelo` es el que entiende `pulsar`.
/// Id de la franja de captions sin asignar en la lista de filas.
const ID_SIN_ASIGNAR: &str = "sin-asignar";

/// Qué representa una fila del timeline.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TipoFila {
    /// Carril de un hablante: punto de color, chevron y altura de pista.
    Hablante,
    /// Franja fina al final para lo pendiente de asignar: sin punto ni
    /// chevron, siempre de altura reducida. No es un hablante real.
    SinAsignar,
}

struct Fila {
    id: String,
    nombre: String,
    /// Keybind del hablante para el gutter; vacío en la franja sin asignar.
    tecla: String,
    color: Color32,
    alto: f32,
    modelo: usize,
    tipo: TipoFila,
}

/// Carril contraído: lo justo para el nombre y el chevron.
fn alto_colapsado() -> f32 {
    tema::ALTO_PILL * 2.0
}

/// y (en coordenadas de pantalla) del carril `indice` de la lista visible.
/// Rect de la marquesina en pantalla desde el origen lógico del arrastre
/// (x desde el eje, y como fila sintética de `ALTO_CARRIL`) y el puntero.
fn rect_marquesina(
    origen: timeline::Punto,
    actual: egui::Pos2,
    area_min_x: f32,
    filas: &[Fila],
    y_filas: f32,
    scroll: f32,
    rect: egui::Rect,
) -> egui::Rect {
    if filas.is_empty() {
        return egui::Rect::NOTHING;
    }
    // `origen.y` guarda la fila del modelo (la que entiende `pulsar`), pero
    // `filas` solo trae las visibles: con «ocultar vacíos» el índice del modelo
    // ya no coincide con el de la lista. Se busca la visible que lo representa.
    let fila_modelo = ((origen.y - ALTO_REGLA) / ALTO_CARRIL).floor().max(0.0) as usize;
    let indice = filas
        .iter()
        .position(|fila| fila.modelo == fila_modelo)
        .or_else(|| filas.iter().rposition(|fila| fila.modelo < fila_modelo))
        .unwrap_or(0);
    let inicio = egui::pos2(
        area_min_x + origen.x,
        y_de_fila(filas, indice, y_filas, scroll) + filas[indice].alto / 2.0,
    );
    egui::Rect::from_two_pos(inicio, actual).intersect(rect)
}

/// y (en coordenadas de pantalla) del carril `indice` de la lista visible.
/// Todas las filas se desplazan por igual: el audio dejó de ser una fila fija.
fn y_de_fila(filas: &[Fila], indice: usize, inicio: f32, scroll: f32) -> f32 {
    let mut y = inicio - scroll;
    for fila in filas.iter().take(indice) {
        y += fila.alto;
    }
    y
}

/// Índice visible bajo una y de pantalla (relativa al rect del timeline);
/// `None` fuera de las filas (bajo la última). `inicio` es el origen de las
/// filas en pantalla y `scroll` su desplazamiento.
fn fila_en_y(filas: &[Fila], inicio: f32, scroll: f32, y: f32) -> Option<usize> {
    // Sobre la regla no hay fila: el clic ahí busca tiempo.
    if y < inicio {
        return None;
    }
    let mut tope = inicio - scroll;
    for (indice, fila) in filas.iter().enumerate() {
        tope += fila.alto;
        if y < tope {
            return Some(indice);
        }
    }
    None
}

/// ¿Dos etiquetas se pisan de verdad? egui considera que dos rects que se
/// tocan en el borde se intersectan; medio píxel de margen evita descartar
/// etiquetas de clips contiguos.
fn se_pisan(a: egui::Rect, b: egui::Rect) -> bool {
    a.shrink(0.5).intersects(b.shrink(0.5))
}

/// Origen del texto de un clip: 4 px desde el borde izquierdo y centrado
/// vertical en el clip. Sin recortar por arriba: en pista pequeña, donde el
/// texto no cabe, lo que sobra se reparte a ambos lados; el pintado clipa al
/// rect del clip.
fn posicion_etiqueta(clip: egui::Rect, tamano: egui::Vec2) -> egui::Pos2 {
    egui::pos2(clip.min.x + tema::ESP_4, clip.center().y - tamano.y / 2.0)
}

/// Máximo global de la onda, cacheado por identidad de los picos: el fold
/// recorre una entrada por cada 10 ms de audio y los picos solo cambian cuando
/// el análisis publica una instantánea nueva. La clave suma longitud y
/// extremos a la dirección del `Vec`: el asignador puede reutilizarla, y un
/// máximo viejo solo descuadraría la escala de la onda.
fn pico_global(ctx: &egui::Context, picos: &rod_player::waveform::Picos) -> f32 {
    let Some(&primero) = picos.max.first() else {
        return 0.001;
    };
    let ultimo = picos.max.last().copied().unwrap_or(primero);
    let id = egui::Id::new((
        "rod.timeline.pico-global",
        picos.max.as_ptr() as usize,
        picos.max.len(),
    ));
    let cache = ctx.data(|memoria| memoria.get_temp::<(u32, f32, f32, f32)>(id));
    let maximo = match cache {
        Some((por_segundo, extremo_izq, extremo_der, maximo))
            if por_segundo == picos.por_segundo
                && extremo_izq == primero
                && extremo_der == ultimo =>
        {
            maximo
        }
        _ => {
            let maximo = picos.max.iter().copied().fold(0.0_f32, f32::max);
            ctx.data_mut(|memoria| {
                memoria.insert_temp(id, (picos.por_segundo, primero, ultimo, maximo));
            });
            maximo
        }
    };
    maximo.max(0.001)
}

pub fn mostrar(ui: &mut Ui, state: &mut EditorApp, textos: &Textos) -> Vec<MensajeEditor> {
    let alto = ui.available_height();
    let mut config = crate::ui::editor::medidas_en_ctx(ui.ctx(), &MedidasEditor::default());
    let gutter_ancho = config
        .ancho_gutter
        .clamp(tema::ALTO_CONTROL, tema::ANCHO_FILTRO);
    let alto_pista = config.altura_pista.px();

    let (rect, respuesta) = ui.allocate_exact_size(
        Vec2::new(ui.available_width() - tema::ANCHO_SCROLLBAR, alto),
        egui::Sense::click_and_drag(),
    );
    let (barra, respuesta_barra) = ui.allocate_exact_size(
        Vec2::new(tema::ANCHO_SCROLLBAR, alto),
        egui::Sense::click_and_drag(),
    );
    // Copia del painter: el campo de la tecla (paso 5) necesita `&mut Ui` y
    // una referencia viva al painter lo impediría. Clonarlo es barato.
    let painter = ui.painter().clone();
    painter.rect_filled(rect, egui::CornerRadius::ZERO, tema::SUPERFICIE);

    let gutter =
        egui::Rect::from_min_max(rect.min, egui::pos2(rect.min.x + gutter_ancho, rect.max.y));
    let area = egui::Rect::from_min_max(egui::pos2(gutter.max.x, rect.min.y), rect.max);
    painter.rect_filled(gutter, egui::CornerRadius::ZERO, tema::PANEL);
    painter.line_segment(
        [
            egui::pos2(gutter.max.x, rect.min.y),
            egui::pos2(gutter.max.x, rect.max.y),
        ],
        egui::Stroke::new(tema::GROSOR_BORDE, tema::BORDE),
    );

    // Ancho real del eje. Solo se envía cuando cambia para no sobrescribir
    // otros mensajes del frame.
    let mut mensajes = Vec::new();
    if (state.ancho_timeline - area.width()).abs() > 0.5 {
        mensajes.push(MensajeEditor::Timeline(Mensaje::Ancho(area.width())));
    }

    // El borde del gutter se arrastra. Se registra sobre el Ui del timeline,
    // que es el que tiene clip rect y capa para recibir el puntero.
    let franja_gutter = egui::Rect::from_x_y_ranges(
        (gutter.max.x - tema::GROSOR_SPLITTER / 2.0)..=(gutter.max.x + tema::GROSOR_SPLITTER / 2.0),
        rect.y_range(),
    );
    let divisor_gutter = ui.interact(
        franja_gutter,
        egui::Id::new("divisor-gutter-timeline"),
        egui::Sense::drag(),
    );
    if divisor_gutter.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
    }
    if divisor_gutter.dragged()
        && let Some(puntero) = divisor_gutter.interact_pointer_pos()
    {
        config.ancho_gutter =
            (puntero.x - rect.min.x).clamp(tema::ALTO_CONTROL, tema::ANCHO_FILTRO);
        crate::ui::editor::guardar_medidas(ui.ctx(), &config);
    }

    let vista = state.vista;
    let proyecto = state.editor.proyecto();
    let hablantes = &proyecto.hablantes;

    // Hablantes primero y la franja sin asignar al final (fina, sin punto de
    // color): no es un hablante real. La onda de audio ya no es una fila:
    // se pinta de fondo, tenue, detrás de los clips.
    let con_captiones: HashSet<&str> = proyecto
        .captions
        .iter()
        .filter_map(|caption| caption.hablante_id.as_deref())
        .collect();
    let hay_sin_asignar = proyecto
        .captions
        .iter()
        .any(|caption| caption.hablante_id.is_none());
    let mut filas = Vec::with_capacity(hablantes.len() + 1);
    let push_fila = |id: String,
                     nombre: String,
                     tecla: String,
                     color: Color32,
                     modelo: usize,
                     tipo: TipoFila,
                     filas: &mut Vec<Fila>| {
        filas.push(Fila {
            id,
            nombre,
            tecla,
            color,
            alto: match tipo {
                // La franja sin asignar es siempre fina: así no parece un
                // carril de hablante.
                TipoFila::SinAsignar => alto_colapsado(),
                TipoFila::Hablante => alto_pista,
            },
            modelo,
            tipo,
        });
    };
    for (indice, hablante) in hablantes.iter().enumerate() {
        if config.ocultar_vacios && !con_captiones.contains(hablante.id.as_str()) {
            continue;
        }
        let nombre = hablante.nombre.clone();
        push_fila(
            hablante.id.clone(),
            nombre,
            hablante.tecla.clone(),
            tema::color(&rod_core::color_identidad(
                hablante,
                indice,
                &proyecto.presets,
            )),
            indice,
            TipoFila::Hablante,
            &mut filas,
        );
    }
    if !(config.ocultar_vacios && !hay_sin_asignar) {
        push_fila(
            ID_SIN_ASIGNAR.to_owned(),
            textos.sin_asignar.to_owned(),
            String::new(),
            tema::COLOR_SIN_HABLANTE,
            hablantes.len(),
            TipoFila::SinAsignar,
            &mut filas,
        );
    }

    let y_filas = rect.min.y + ALTO_REGLA;
    let y_scroll = y_filas;
    // El minimapa no flota sobre las filas: ocupa una franja propia bajo el
    // área de subtítulos, y el área se encoge ese alto cuando se muestra.
    // Como una barra de desplazamiento normal: a ras del borde, sin márgenes
    // de píldora flotante, y solo 16 px de alto.
    let reserva_minimapa = if state.duration > 0.0 {
        tema::ESP_16
    } else {
        0.0
    };
    let y_fin_pistas = rect.max.y - reserva_minimapa;
    let alto_scroll = (y_fin_pistas - y_scroll).max(0.0);
    // Todas las filas se desplazan: el audio dejó de ser una fila fija.
    let total_scroll: f32 = filas.iter().map(|fila| fila.alto).sum();
    let max_scroll = (total_scroll - alto_scroll).max(0.0);
    let scroll = state.scroll_pistas.clamp(0.0, max_scroll);
    // Todo lo que se desplaza se pinta recortado a la región de pistas entre la
    // regla y el minimapa: el `Painter` trae el clip de todo el panel, y sin
    // esto una fila a medio desplazar se dibujaba sobre la regla o la barra.
    let region_scroll = egui::Rect::from_min_max(
        egui::pos2(rect.min.x, y_scroll),
        egui::pos2(rect.max.x, y_fin_pistas),
    );
    let painter_scroll = painter.with_clip_rect(region_scroll);

    // Regla: marcas redondas con etiqueta en mono.
    painter.rect_filled(
        egui::Rect::from_min_max(area.min, egui::pos2(area.max.x, rect.min.y + ALTO_REGLA)),
        egui::CornerRadius::ZERO,
        tema::LATERAL,
    );
    let paso = paso_de_regla(vista.escala);
    let mut t = (vista.inicio / paso).ceil() * paso;
    while t <= vista.tiempo_de(area.width()) + paso {
        let x = area.min.x + vista.x_de(t);
        if (area.min.x..=area.max.x).contains(&x) {
            painter.line_segment(
                [
                    egui::pos2(x, rect.min.y + tema::ESP_16 - tema::ESP_2),
                    egui::pos2(x, rect.min.y + ALTO_REGLA),
                ],
                egui::Stroke::new(tema::GROSOR_BORDE, tema::BORDE),
            );
            // Centrada sobre su marca: el segundo se lee con la línea que lo
            // representa, no a su lado. En el borde izquierdo se pega a la
            // orilla y si no cabe entera a la derecha, se omite.
            let galley = painter.layout_no_wrap(
                etiqueta_regla(t, paso),
                tema::fuente(Estilo::Timecode),
                tema::TEXTO_3,
            );
            let izquierda = (x - galley.size().x / 2.0).max(area.min.x);
            if izquierda + galley.size().x <= area.max.x {
                painter.galley(
                    egui::pos2(izquierda, rect.min.y + tema::ESP_8 - galley.size().y / 2.0),
                    galley,
                    tema::TEXTO_3,
                );
            }
        }
        t += paso;
    }

    // Carriles: fondo alterno, nombre y chevron de colapso. El ancho de una
    // cifra fija el cupo de caracteres del nombre con ellipsis.
    let ancho_caracter = ui.fonts_mut(|f| f.glyph_width(&tema::fuente(Estilo::Pequeno), '0'));
    // Un clic en la cajita de la tecla no debe además arrastrar el clip.
    let mut clique_control = false;
    for indice in 0..filas.len() {
        let y = y_de_fila(&filas, indice, y_filas, scroll);
        let fila = &filas[indice];
        if y + fila.alto <= y_scroll || y >= y_fin_pistas {
            continue;
        }
        let pintor = &painter_scroll;
        pintor.rect_filled(
            egui::Rect::from_min_max(
                egui::pos2(area.min.x, y),
                egui::pos2(area.max.x, y + fila.alto - tema::GROSOR_BORDE),
            ),
            egui::CornerRadius::ZERO,
            if indice % 2 == 0 {
                tema::PANEL
            } else {
                tema::LATERAL
            },
        );
        pintor.line_segment(
            // Separador de fila a todo lo ancho, gutter incluido: así se sigue
            // de un vistazo qué nombre va con qué carril.
            [
                egui::pos2(rect.min.x, y + fila.alto - tema::GROSOR_BORDE),
                egui::pos2(area.max.x, y + fila.alto - tema::GROSOR_BORDE),
            ],
            egui::Stroke::new(tema::GROSOR_BORDE, tema::BORDE),
        );
        let centro = y + fila.alto / 2.0;
        let fuente_chica = tema::fuente(Estilo::Pequeno);
        // Punto de 10 px a 4 px del borde izquierdo.
        let punto_x = gutter.min.x + tema::ESP_4 + tema::TAMANO_PUNTO_COLOR / 2.0;
        // El punto es de los hablantes; la franja sin asignar no es uno.
        let mut nombre_izq = punto_x + tema::TAMANO_PUNTO_COLOR / 2.0 + tema::ESP_4;
        if fila.tipo == TipoFila::Hablante {
            pintor.circle_filled(
                egui::pos2(punto_x, centro),
                tema::TAMANO_PUNTO_COLOR / 2.0,
                fila.color,
            );

            // Keybind en una cajita: pulsarla abre la edición en el sitio.
            let ancho_tecla = pintor
                .layout_no_wrap(fila.tecla.clone(), fuente_chica.clone(), tema::TEXTO)
                .size()
                .x;
            let chip = egui::Rect::from_min_size(
                egui::pos2(nombre_izq, centro - tema::ALTO_PILL / 2.0),
                egui::vec2(
                    (ancho_tecla + tema::ESP_4 * 2.0).max(tema::ALTO_PILL),
                    tema::ALTO_PILL,
                ),
            );
            let editando = state
                .editando_hablante
                .as_ref()
                .is_some_and(|(id, campo)| id == &fila.id && *campo == CampoHablante::Tecla);
            if editando {
                let borrador = state
                    .borradores_tecla
                    .entry(fila.id.clone())
                    .or_insert_with(|| fila.tecla.clone());
                // Dentro del chip: `ui.add` lo colocaba al final del layout
                // del timeline, lejos de la fila que se está editando.
                let campo = ui.put(
                    chip,
                    egui::TextEdit::singleline(borrador)
                        .hint_text(textos.tecla)
                        .font(tema::fuente(Estilo::Base))
                        .desired_width(chip.width()),
                );
                if campo.has_focus() {
                    kit::anillo_foco(ui, &campo);
                }
                campo.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::WidgetType::TextEdit, true, textos.tecla)
                });
                if ui.input(|entrada| entrada.key_pressed(egui::Key::Escape)) {
                    state.editando_hablante = None;
                } else if campo.lost_focus() {
                    // Enter o clic fuera: se confirma con el valor tecleado.
                    let tecla = borrador.clone();
                    mensajes.push(MensajeEditor::EditarHablante(
                        fila.id.clone(),
                        CampoHablante::Tecla,
                        tecla,
                    ));
                    state.editando_hablante = None;
                } else if !campo.has_focus() {
                    campo.request_focus();
                    // Abre con todo seleccionado: teclear reemplaza la tecla.
                    crate::ui::texto::seleccionar_todo(ui, &campo, borrador.chars().count());
                }
            } else {
                pintor.rect_filled(chip, tema::radio_control(), tema::CONTROL);
                pintor.rect_stroke(
                    chip,
                    tema::radio_control(),
                    egui::Stroke::new(tema::GROSOR_BORDE, tema::BORDE_CONTROL),
                    egui::StrokeKind::Inside,
                );
                pintor.text(
                    chip.center(),
                    egui::Align2::CENTER_CENTER,
                    fila.tecla.clone(),
                    fuente_chica.clone(),
                    tema::TEXTO_2,
                );
                let respuesta = ui.interact(
                    chip,
                    egui::Id::new(("tecla-pista", fila.id.clone())),
                    egui::Sense::click(),
                );
                respuesta.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::WidgetType::Button, true, fila.tecla.clone())
                });
                if respuesta.clicked() {
                    clique_control = true;
                    state.editando_hablante = Some((fila.id.clone(), CampoHablante::Tecla));
                    state
                        .borradores_tecla
                        .insert(fila.id.clone(), fila.tecla.clone());
                }
            }
            nombre_izq = chip.max.x + tema::ESP_4;
        }

        let (pos, alineacion, disponible) = match fila.tipo {
            // Centrada en el gutter: es una franja, no una fila de hablante.
            TipoFila::SinAsignar => (
                egui::pos2(gutter.center().x, centro),
                egui::Align2::CENTER_CENTER,
                gutter.width() - tema::ESP_8,
            ),
            TipoFila::Hablante => (
                egui::pos2(nombre_izq, centro),
                egui::Align2::LEFT_CENTER,
                gutter.max.x - nombre_izq - tema::ESP_4,
            ),
        };
        if disponible >= ancho_caracter {
            let max = (disponible / ancho_caracter).floor().max(3.0) as usize;
            pintor.text(
                pos,
                alineacion,
                tema::acortar(&fila.nombre, max),
                fuente_chica,
                tema::TEXTO_2,
            );
        }
    }

    if hablantes.is_empty() {
        painter.text(
            egui::pos2(gutter.max.x + tema::ESP_8, y_scroll + tema::ESP_8),
            egui::Align2::LEFT_TOP,
            textos.pista_sin_hablantes,
            tema::fuente(Estilo::Pequeno),
            tema::TEXTO_2,
        );
    }

    // Waveform de fondo: la onda del audio, tenue, detrás de todos los clips
    // (ya no tiene fila propia). Se pintan los picos ya decodificados, nunca
    // se recalculan por frame.
    if let Some(picos) = &state.picos {
        let alto_pistas = (y_fin_pistas - y_scroll).max(0.0);
        let centro = y_scroll + alto_pistas / 2.0;
        let altura = alto_pistas * 0.45;
        let pico = pico_global(ui.ctx(), picos);
        // Baja opacidad: es contexto, no contenido.
        let color = tema::COLOR_WAVEFORM.gamma_multiply(0.4);
        for xpx in (0..area.width() as i32).step_by(3) {
            let segundo = vista.tiempo_de(xpx as f32);
            let indice = (segundo * picos.por_segundo as f64) as usize;
            let Some(&valor) = picos.max.get(indice) else {
                continue;
            };
            let alto = altura_pico(valor, pico, altura);
            let x = area.min.x + xpx as f32;
            painter_scroll.line_segment(
                [egui::pos2(x, centro - alto), egui::pos2(x, centro + alto)],
                egui::Stroke::new(tema::GROSOR_SPLITTER / 2.0, color),
            );
        }
    }

    // Retícula tenue que baja de cada marca de la regla a los carriles.
    let mut t = (vista.inicio / paso).ceil() * paso;
    while t <= vista.tiempo_de(area.width()) + paso {
        let x = area.min.x + vista.x_de(t);
        if (area.min.x..=area.max.x).contains(&x) {
            painter_scroll.line_segment(
                [egui::pos2(x, y_scroll), egui::pos2(x, y_fin_pistas)],
                egui::Stroke::new(tema::GROSOR_BORDE, tema::BORDE),
            );
        }
        t += paso;
    }

    // Clips: el color del hablante manda; el azul marca selección.
    let puntero = ui.ctx().input(|entrada| entrada.pointer.latest_pos());
    let mut id_bajo_puntero: Option<String> = None;
    let mut cursor_borde = false;
    // Las etiquetas se pintan después de todos los clips y solo si no pisan a
    // otra: dos captions solapados en el mismo carril comparten rect y sus
    // textos se dibujaban uno encima de otro. El rect del clip viaja con la
    // etiqueta para recortarla a él; la fila, para acotar el chequeo de
    // solapes a las etiquetas que pueden pisarse (dos carriles nunca se pisan).
    let mut etiquetas: Vec<(egui::Rect, std::sync::Arc<egui::Galley>, egui::Rect, usize)> =
        Vec::new();
    for caption in proyecto.captions.iter() {
        let indice = match caption.hablante_id.as_deref() {
            Some(id) => filas.iter().position(|fila| fila.id == id),
            None => filas
                .iter()
                .position(|fila| fila.tipo == TipoFila::SinAsignar),
        };
        let Some(indice) = indice else {
            continue;
        };
        let x0 = area.min.x + vista.x_de(caption.inicio);
        let x1 = area.min.x + vista.x_de(caption.fin);
        // Ancho mínimo pintado: a 20 min de vídeo una línea de 1 s mide ~1 px;
        // sin mínimo desaparece del todo. El hit-test sigue usando el rect real.
        let x1 = x1.max(x0 + tema::ESP_4);
        if x1 <= area.min.x || x0 >= area.max.x {
            continue;
        }
        let y = y_de_fila(&filas, indice, y_filas, scroll) + tema::ESP_8;
        if y + filas[indice].alto <= y_scroll || y >= y_fin_pistas {
            continue;
        }
        let clip = egui::Rect::from_min_max(
            egui::pos2(x0.max(area.min.x), y),
            egui::pos2(x1.min(area.max.x), y + filas[indice].alto - tema::ESP_16),
        );
        let identidad = caption.hablante_id.as_deref().and_then(|id| {
            hablantes
                .iter()
                .position(|hablante| hablante.id == id)
                .map(|indice| (indice, &hablantes[indice]))
        });
        let seleccionado = state.editor.seleccion.contains(&caption.id);
        let es_sin_asignar = filas[indice].tipo == TipoFila::SinAsignar;
        let color = identidad.map_or(tema::DIM, |(indice, hablante)| {
            tema::color(&rod_core::color_identidad(
                hablante,
                indice,
                &proyecto.presets,
            ))
        });
        let relleno = if es_sin_asignar {
            // Gris neutro: «pendiente de asignar», no el color de un hablante.
            tema::mezclar(tema::COLOR_SIN_HABLANTE, tema::SUPERFICIE, 0.85)
        } else {
            tema::mezclar(color, tema::SUPERFICIE, 0.78)
        };
        let pintor = &painter_scroll;
        pintor.rect_filled(clip, egui::CornerRadius::same(tema::RADIO_CLIP), relleno);
        if es_sin_asignar && !seleccionado && proyecto.captions.len() <= 120 {
            pintar_borde_punteado(pintor, clip, tema::COLOR_SIN_HABLANTE);
        } else {
            pintor.rect_stroke(
                clip,
                egui::CornerRadius::same(tema::RADIO_CLIP),
                egui::Stroke::new(
                    if seleccionado {
                        tema::GROSOR_FOCO
                    } else {
                        tema::GROSOR_BORDE
                    },
                    color_borde_clip(identidad, seleccionado, &proyecto.presets),
                ),
                egui::StrokeKind::Inside,
            );
        }
        if clip.width() > tema::ANCHO_DRAG_CONTORNO {
            let texto = tema::acortar(
                &caption.texto,
                (clip.width() / tema::ESP_8).max(4.0) as usize,
            );
            let galley = painter.layout_no_wrap(texto, tema::fuente(Estilo::Pequeno), tema::TEXTO);
            let pos = posicion_etiqueta(clip, galley.size());
            etiquetas.push((
                egui::Rect::from_min_size(pos, galley.size()),
                galley,
                clip,
                indice,
            ));
        }
        let clip_visible = clip.intersect(region_scroll);
        if puntero.is_some_and(|punto| clip_visible.contains(punto)) {
            id_bajo_puntero = Some(caption.id.clone());
            let nombre_hablante = identidad
                .map(|(_, hablante)| hablante.nombre.clone())
                .filter(|nombre| !nombre.is_empty())
                .unwrap_or_else(|| textos.sin_hablante.to_owned());
            ui.interact(
                clip_visible,
                egui::Id::new(("clip-hover", &caption.id)),
                egui::Sense::hover(),
            )
            .on_hover_text(format!(
                "{} → {} · {} · {}",
                crate::ui::texto::tiempo(caption.inicio),
                crate::ui::texto::tiempo(caption.fin),
                nombre_hablante,
                caption.texto
            ));
            if let Some(punto) = puntero
                && ((punto.x - x0).abs() <= crate::timeline::AGARRE_BORDE
                    || (punto.x - x1).abs() <= crate::timeline::AGARRE_BORDE)
            {
                cursor_borde = true;
            }
        }
    }

    // De la última a la primera: el clip pintado encima gana la etiqueta. El
    // chequeo de solapes se acota por fila: comparar contra todas era O(L²) y
    // dos etiquetas de carriles distintos no pueden pisarse.
    let mut ocupadas: Vec<Vec<egui::Rect>> = vec![Vec::new(); filas.len()];
    let mut visibles: Vec<(egui::Rect, std::sync::Arc<egui::Galley>, egui::Rect)> = Vec::new();
    for (rect, galley, clip, fila) in etiquetas.into_iter().rev() {
        let en_fila = &mut ocupadas[fila];
        if !en_fila.iter().any(|otra| se_pisan(*otra, rect)) {
            en_fila.push(rect);
            visibles.push((rect, galley, clip));
        }
    }
    for (rect, galley, clip) in visibles {
        // Recortada al clip: en pista pequeña el texto es más alto que el
        // clip y sin esto se derramaba sobre los bordes vecinos.
        painter_scroll
            .with_clip_rect(clip)
            .galley(rect.min, galley, tema::TEXTO);
    }

    // Marquesina en vivo: durante el arrastre de selección se pinta el rect
    // entre el origen del gesto y el puntero, no solo el resultado al soltar.
    if matches!(
        state.arrastre.as_ref().map(|arrastre| &arrastre.modo),
        Some(crate::timeline::Modo::Marquesina { .. })
    ) && let Some(origen_punto) = state
        .arrastre
        .as_ref()
        .and_then(|arrastre| arrastre.origen())
        && let Some(actual) = respuesta.interact_pointer_pos()
    {
        // `origen` viene en coordenadas lógicas del arrastre (x desde el eje,
        // y como fila sintética de ALTO_CARRIL): se invierte con las mismas
        // helpers que lo crearon, no con el delta del frame.
        let rect_marquesina = rect_marquesina(
            origen_punto,
            actual,
            area.min.x,
            &filas,
            y_filas,
            scroll,
            rect,
        );
        painter.rect_filled(
            rect_marquesina,
            egui::CornerRadius::same(tema::RADIO_CONTROL as u8),
            tema::mezclar(tema::ACENTO, tema::FONDO, 0.85),
        );
        painter.rect_stroke(
            rect_marquesina,
            egui::CornerRadius::same(tema::RADIO_CONTROL as u8),
            egui::Stroke::new(tema::GROSOR_BORDE, tema::ACENTO),
            egui::StrokeKind::Inside,
        );
    }
    if cursor_borde {
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
    }

    // El menú se engancha a la respuesta del timeline, no a un widget por clip:
    // un `interact` bajo el cursor se comía el clic y `pulsar` nunca elegía el
    // caption tocado. Con 543 líneas además costaba varios ms por frame.
    if let Some(id) = id_bajo_puntero {
        respuesta.context_menu(|ui| {
            menu_contexto(ui, &id, &mut mensajes, textos);
        });
    }

    // Pistas cortadas por arriba o abajo: franja de 12 px que se desvanece
    // hacia el interior para que se vea que queda recorrido de scroll.
    let (ocultas_arriba, ocultas_abajo) = pistas_ocultas_en_bordes(scroll, max_scroll);
    if ocultas_arriba || ocultas_abajo {
        let paso = tema::GROSOR_BORDE;
        let bandas = (tema::ESP_12 / paso).round() as i32;
        for banda in 0..bandas {
            let t = 1.0 - banda as f32 / bandas as f32;
            let color = tema::mezclar(tema::FONDO, tema::BORDE_CONTROL, t);
            if ocultas_arriba {
                let y = y_scroll + banda as f32 * paso;
                painter.rect_filled(
                    egui::Rect::from_min_max(
                        egui::pos2(rect.min.x, y),
                        egui::pos2(rect.max.x, y + paso),
                    ),
                    egui::CornerRadius::ZERO,
                    color,
                );
            }
            if ocultas_abajo {
                // El degradado termina donde empieza el minimapa: pintarlo
                // hasta el borde inferior lo dejaba debajo de su franja.
                let y = y_fin_pistas - (banda + 1) as f32 * paso;
                painter.rect_filled(
                    egui::Rect::from_min_max(
                        egui::pos2(rect.min.x, y),
                        egui::pos2(rect.max.x, y + paso),
                    ),
                    egui::CornerRadius::ZERO,
                    color,
                );
            }
        }
    }

    // Playhead con tirador y, si el tiempo salió del área, marcador de borde.
    let x = area.min.x + vista.x_de(playhead(state));
    if (area.min.x..=area.max.x).contains(&x) {
        painter.line_segment(
            [
                egui::pos2(x, rect.min.y + tema::ESP_12),
                egui::pos2(x, rect.max.y),
            ],
            egui::Stroke::new(tema::GROSOR_FOCO, tema::ACENTO),
        );
        painter.add(egui::Shape::closed_line(
            vec![
                egui::pos2(x - tema::ESP_8, rect.min.y + tema::ESP_2),
                egui::pos2(x + tema::ESP_8, rect.min.y + tema::ESP_2),
                egui::pos2(x, rect.min.y + tema::ESP_12),
            ],
            egui::Stroke::new(tema::GROSOR_BORDE, tema::ACENTO),
        ));
    } else if let Some((borde, izquierda)) = marca_borde(x, area.min.x, area.max.x) {
        painter.line_segment(
            [egui::pos2(borde, rect.min.y), egui::pos2(borde, rect.max.y)],
            egui::Stroke::new(tema::GROSOR_BORDE, tema::ACENTO),
        );
        let y = rect.min.y + ALTO_REGLA / 2.0;
        let (punta, base) = if izquierda {
            (
                egui::pos2(borde + tema::GROSOR_BORDE, y),
                [
                    egui::pos2(borde + tema::ESP_8, y - tema::ESP_4),
                    egui::pos2(borde + tema::ESP_8, y + tema::ESP_4),
                ],
            )
        } else {
            (
                egui::pos2(borde - tema::GROSOR_BORDE, y),
                [
                    egui::pos2(borde - tema::ESP_8, y - tema::ESP_4),
                    egui::pos2(borde - tema::ESP_8, y + tema::ESP_4),
                ],
            )
        };
        painter.add(egui::Shape::convex_polygon(
            vec![punta, base[0], base[1]],
            tema::ACENTO,
            egui::Stroke::NONE,
        ));
    }

    // Scrollbar: solo cuando hay pistas que no caben bajo la regla fija.
    if max_scroll > 0.0 {
        painter.rect_filled(barra, egui::CornerRadius::ZERO, tema::LATERAL);
        let pulgar_alto = (barra.height() * alto_scroll / total_scroll)
            .max(tema::ALTO_CONTROL)
            .min(barra.height());
        let pulgar_y = barra.min.y + scroll / max_scroll * (barra.height() - pulgar_alto);
        painter.rect_filled(
            egui::Rect::from_min_max(
                egui::pos2(barra.min.x, pulgar_y),
                egui::pos2(barra.max.x, pulgar_y + pulgar_alto),
            ),
            egui::CornerRadius::same(tema::RADIO_CONTROL as u8),
            tema::BORDE_CONTROL,
        );
        if (respuesta_barra.clicked() || respuesta_barra.dragged())
            && barra.height() > 0.0
            && let Some(pos) = respuesta_barra.interact_pointer_pos()
        {
            mensajes.push(MensajeEditor::ScrollPistas(
                (pos.y - barra.min.y) / barra.height() * max_scroll,
            ));
        }
    }

    // Minimapa: la ventana visible sobre la duración completa, como una
    // barra de desplazamiento a ras del borde inferior. Arrastrarlo (o hacer
    // clic fuera de la ventana) recentra la vista en ese tiempo.
    if state.duration > 0.0 {
        let mini = egui::Rect::from_min_max(
            egui::pos2(area.min.x, y_fin_pistas),
            egui::pos2(area.max.x, rect.max.y),
        );
        painter.rect_filled(mini, egui::CornerRadius::ZERO, tema::LATERAL);
        painter.rect_stroke(
            mini,
            egui::CornerRadius::ZERO,
            egui::Stroke::new(tema::GROSOR_BORDE, tema::BORDE),
            egui::StrokeKind::Inside,
        );
        let ancho_visible = vista.ancho_visible(area.width());
        let win_x0 = mini.min.x + (vista.inicio / state.duration) as f32 * mini.width();
        let win_x1 =
            mini.min.x + ((vista.inicio + ancho_visible) / state.duration) as f32 * mini.width();
        let ventana = egui::Rect::from_min_max(
            egui::pos2(win_x0, mini.min.y),
            egui::pos2(win_x1.max(win_x0 + tema::ESP_4), mini.max.y),
        );
        painter.rect_filled(
            ventana,
            tema::radio_control(),
            tema::mezclar(tema::ACENTO, tema::FONDO, 0.85),
        );
        painter.rect_stroke(
            ventana,
            tema::radio_control(),
            egui::Stroke::new(tema::GROSOR_BORDE, tema::ACENTO),
            egui::StrokeKind::Inside,
        );
        let tick_x = mini.min.x + (playhead(state) / state.duration) as f32 * mini.width();
        painter.line_segment(
            [
                egui::pos2(tick_x, mini.min.y),
                egui::pos2(tick_x, mini.max.y),
            ],
            egui::Stroke::new(tema::GROSOR_BORDE, tema::ACENTO),
        );
        let respuesta_mini = ui.interact(
            mini,
            egui::Id::new("timeline-minimapa"),
            egui::Sense::click_and_drag(),
        );
        if (respuesta_mini.clicked() || respuesta_mini.dragged())
            && mini.width() > 0.0
            && let Some(pos) = respuesta_mini.interact_pointer_pos()
        {
            let centro =
                ((pos.x - mini.min.x) / mini.width()).clamp(0.0, 1.0) as f64 * state.duration;
            state.vista =
                state
                    .vista
                    .con_inicio(centro - ancho_visible / 2.0, state.duration, area.width());
        }
    }

    // Los eventos llegan en coordenadas locales del rect del timeline: el
    // margen de nombres ya está descontado por la geometría del eje.
    // `punto_en_fila` devuelve la y lógica de `ALTO_CARRIL` que espera `pulsar`.
    let punto_en = |pos: egui::Pos2| -> timeline::Punto {
        let rel = pos - rect.min;
        match fila_en_y(&filas, y_filas - rect.min.y, scroll, rel.y) {
            Some(fila) => punto_en_fila(rel.x - gutter_ancho, filas[fila].modelo),
            // Regla, o vacío bajo las filas: buscar tiempo, nunca agarrar un
            // clip de la primera fila.
            None => timeline::Punto::new(rel.x - gutter_ancho, 0.0),
        }
    };
    // La pulsación se mide en su origen, no en la posición actual: egui
    // declara el arrastre tras mover >6 px y a esas alturas el puntero ya
    // salió del clip (con un gesto rápido, `clip_en` no encontraba nada y
    // el redimensionado nunca empezaba).
    let pos_origen = ui
        .input(|entrada| entrada.pointer.press_origin())
        .filter(|pos| rect.contains(*pos))
        .or_else(|| respuesta.interact_pointer_pos());
    if respuesta.clicked()
        && !clique_control
        && let Some(pos) = pos_origen
    {
        let punto = punto_en(pos);
        mensajes.push(MensajeEditor::Timeline(Mensaje::Pulsar(punto)));
        mensajes.push(MensajeEditor::Timeline(Mensaje::Soltar(punto)));
    }
    // Sin Shift, arrastrar sobre el fondo mueve el tiempo (scrub); sobre un
    // clip mueve o redimensiona el clip. El orden importa: `Pulsar` y
    // `Arrastrar` van antes que el scrub para que, al aplicar los mensajes,
    // el scrub vea el arrastre de clip ya registrado y no mueva el playhead.
    // Con Shift es la marquesina de selección múltiple y no toca el playhead.
    // Shift se fija al empezar el gesto: leerlo por frame dejaba que soltar o
    // pulsar el modificador a mitad de arrastre cambiara su significado.
    let id_shift = egui::Id::new("rod.timeline.shift-arrastre");
    let con_shift = if respuesta.drag_started() {
        let shift = ui.input(|entrada| entrada.modifiers.shift);
        ui.ctx()
            .data_mut(|memoria| memoria.insert_temp(id_shift, shift));
        shift
    } else {
        ui.ctx()
            .data(|memoria| memoria.get_temp::<bool>(id_shift))
            .unwrap_or(false)
    };
    // Soltar fuera de la ventana deja `interact_pointer_pos` en None (y
    // `press_origin` ya se limpió al soltar): sin una última posición conocida
    // no se enviaban `Soltar`/`ScrubFin` y el gesto quedaba colgado.
    let id_ultimo = egui::Id::new("rod.timeline.ultimo-puntero");
    let puntero = respuesta
        .interact_pointer_pos()
        .or_else(|| ui.input(|entrada| entrada.pointer.latest_pos()));
    if respuesta.dragged()
        && let Some(pos) = puntero
    {
        ui.ctx()
            .data_mut(|memoria| memoria.insert_temp(id_ultimo, pos));
    }
    let puntero = puntero.or_else(|| {
        ui.ctx()
            .data(|memoria| memoria.get_temp::<egui::Pos2>(id_ultimo))
    });
    if respuesta.drag_started()
        && !divisor_gutter.dragged()
        && let Some(pos) = puntero
    {
        let origen = pos_origen.unwrap_or(pos);
        mensajes.push(MensajeEditor::Timeline(Mensaje::Pulsar(punto_en(origen))));
        if !con_shift {
            let tiempo = vista.tiempo_de(punto_en(origen).x).max(0.0);
            mensajes.push(MensajeEditor::ScrubInicio(tiempo));
        }
    }
    if respuesta.dragged()
        && !divisor_gutter.dragged()
        && let Some(pos) = puntero
    {
        mensajes.push(MensajeEditor::Timeline(Mensaje::Arrastrar(punto_en(pos))));
        if !con_shift {
            let tiempo = vista.tiempo_de(punto_en(pos).x).max(0.0);
            mensajes.push(MensajeEditor::ScrubMover(tiempo));
        }
    }
    // `ScrubFin` va antes que `Soltar` a propósito: al procesarlo el
    // arrastre de clip aún está registrado y el fin de scrub lo ignora.
    if respuesta.drag_stopped()
        && !divisor_gutter.dragged()
        && let Some(pos) = puntero.or(pos_origen)
    {
        if !con_shift {
            let tiempo = vista.tiempo_de(punto_en(pos).x).max(0.0);
            mensajes.push(MensajeEditor::ScrubFin(tiempo));
        }
        mensajes.push(MensajeEditor::Timeline(Mensaje::Soltar(punto_en(pos))));
    }
    let modificadores = ui.input(|entrada| entrada.modifiers);
    mensajes.push(MensajeEditor::Modificadores(modificadores));
    // La rueda solo actúa sobre el timeline: girarla en la lista de
    // subtítulos o en el panel de estilos no debe hacer zoom ni pan aquí.
    let sobre_timeline = ui
        .input(|entrada| entrada.pointer.latest_pos())
        .is_some_and(|pos| rect.contains(pos));
    let delta = if sobre_timeline {
        ui.input(|entrada| entrada.raw_scroll_delta)
    } else {
        egui::Vec2::ZERO
    };
    match gesto_rueda(modificadores, delta) {
        Rueda::Zoom(lineas) if lineas != 0.0 => {
            let cursor = ui
                .input(|entrada| entrada.pointer.latest_pos())
                .unwrap_or_else(|| area.center());
            mensajes.push(MensajeEditor::Timeline(Mensaje::Rueda {
                lineas,
                punto: punto_en(cursor),
            }));
        }
        Rueda::Pan(lineas) if lineas != 0.0 => {
            let cursor = ui
                .input(|entrada| entrada.pointer.latest_pos())
                .unwrap_or_else(|| area.center());
            mensajes.push(MensajeEditor::Timeline(Mensaje::Rueda {
                lineas,
                punto: punto_en(cursor),
            }));
        }
        Rueda::Pistas(lineas) if lineas != 0.0 => {
            mensajes.push(MensajeEditor::ScrollPistas(
                (scroll + lineas * alto_pista).clamp(0.0, max_scroll),
            ));
        }
        _ => {}
    }
    let _ = timeline::UMBRAL_CLIC;
    mensajes
}

#[cfg(test)]
mod tests {
    use crate::timeline::Punto as Point;

    use super::{fila_en_y, marca_borde, playhead, punto_en_fila, rect_marquesina, y_de_fila};
    use crate::editor_app::{EditorApp, MensajeEditor, update};
    use crate::timeline::{Mensaje, Vista};

    fn editor() -> EditorApp {
        let video = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../testdata/clip-15s-2audio.mp4"
        );
        let mut editor = EditorApp::desde_proyecto_en(
            rod_core::Proyecto::nuevo(video),
            None,
            0.0,
            &std::env::temp_dir(),
        )
        .expect("video de prueba");
        editor.editor.agregar(rod_core::Caption {
            id: "cap-arrastre".into(),
            inicio: 1.0,
            fin: 2.0,
            texto: "uno".into(),
            hablante_id: None,
        });
        update(&mut editor, MensajeEditor::Timeline(Mensaje::Ancho(800.0)));
        editor.vista = Vista::nueva(0.02);
        editor
    }

    #[test]
    fn la_rueda_sin_modificador_desplaza_el_tiempo_y_shift_las_pistas() {
        let sin = egui::Modifiers::default();
        assert_eq!(
            super::gesto_rueda(sin, egui::vec2(0.0, 40.0)),
            super::Rueda::Pan(-1.0),
            "rueda arriba lleva la ventana hacia el principio"
        );
        assert_eq!(
            super::gesto_rueda(sin, egui::vec2(40.0, 0.0)),
            super::Rueda::Pan(-1.0),
            "el gesto horizontal de trackpad sigue el mismo sentido"
        );
        let shift = egui::Modifiers {
            shift: true,
            ..Default::default()
        };
        assert_eq!(
            super::gesto_rueda(shift, egui::vec2(40.0, 0.0)),
            super::Rueda::Pistas(-1.0)
        );
        let ctrl = egui::Modifiers {
            ctrl: true,
            ..Default::default()
        };
        assert_eq!(
            super::gesto_rueda(ctrl, egui::vec2(0.0, 40.0)),
            super::Rueda::Zoom(-1.0),
            "rueda arriba acerca, como el pan invertido"
        );
        assert_eq!(
            super::gesto_rueda(ctrl, egui::vec2(0.0, -40.0)),
            super::Rueda::Zoom(1.0),
            "rueda abajo aleja"
        );
    }

    #[test]
    fn rect_marquesina_usa_el_origen_del_arrastre() {
        let filas = vec![
            super::Fila {
                id: "".into(),
                nombre: "Audio".into(),
                tecla: String::new(),
                color: egui::Color32::WHITE,
                alto: 40.0,
                modelo: 0,
                tipo: super::TipoFila::Hablante,
            },
            super::Fila {
                id: "sp1".into(),
                nombre: "Ana".into(),
                tecla: String::new(),
                color: egui::Color32::WHITE,
                alto: 36.0,
                modelo: 1,
                tipo: super::TipoFila::Hablante,
            },
        ];
        let origen = Point::new(
            100.0,
            super::ALTO_REGLA + super::ALTO_CARRIL + super::ALTO_CARRIL / 2.0,
        );
        let rect = rect_marquesina(
            origen,
            egui::pos2(428.0, 146.0),
            128.0,
            &filas,
            26.0,
            0.0,
            egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 400.0)),
        );
        // x: 128 + 100; y: fila 0 (40) + centro de la fila 1 (36/2) desde y_audio=26.
        assert_eq!(rect.min, egui::pos2(228.0, 26.0 + 40.0 + 18.0));
        assert_eq!(rect.max, egui::pos2(428.0, 146.0));
    }

    #[test]
    fn rect_marquesina_respeta_las_filas_ocultas() {
        // Con «ocultar vacíos» la lista visible no empieza en el modelo 0: el
        // origen guarda el modelo del hablante (1), no su índice en pantalla.
        let filas = vec![
            super::Fila {
                id: "sp2".into(),
                nombre: "Beto".into(),
                tecla: String::new(),
                color: egui::Color32::WHITE,
                alto: 40.0,
                modelo: 1,
                tipo: super::TipoFila::Hablante,
            },
            super::Fila {
                id: "sp3".into(),
                nombre: "Carla".into(),
                tecla: String::new(),
                color: egui::Color32::WHITE,
                alto: 36.0,
                modelo: 2,
                tipo: super::TipoFila::Hablante,
            },
        ];
        let origen = punto_en_fila(100.0, 1);
        let rect = rect_marquesina(
            origen,
            egui::pos2(300.0, 200.0),
            0.0,
            &filas,
            26.0,
            0.0,
            egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 400.0)),
        );
        // Primera visible: centro a 26 + 40/2. Indexar filas[1] daría 26+40+18.
        assert_eq!(rect.min.y, 26.0 + 20.0);
    }

    #[test]
    fn la_regla_separa_las_marcas_al_menos_70_px_en_cualquier_zoom() {
        for escala in [0.002, 0.02, 0.1, 0.5, 8.0, 400.0] {
            let paso = super::paso_de_regla(escala);
            assert!(paso / escala >= 70.0, "escala {escala}: paso {paso}");
        }
        // El encaje de un vídeo largo (8 s/px) ya no se queda en un minuto.
        assert!(super::paso_de_regla(8.0) >= 600.0);
    }

    #[test]
    fn el_maximo_de_la_onda_se_cachea_y_se_recalcula_si_los_picos_cambian() {
        let ctx = egui::Context::default();
        let mut picos = rod_player::waveform::Picos {
            por_segundo: 100,
            max: vec![0.2, 0.8, 0.1],
            rms: Vec::new(),
        };
        assert_eq!(super::pico_global(&ctx, &picos), 0.8);
        assert_eq!(
            super::pico_global(&ctx, &picos),
            0.8,
            "la segunda lectura sale de la caché"
        );
        picos.max.push(0.9);
        assert_eq!(
            super::pico_global(&ctx, &picos),
            0.9,
            "una instantánea nueva se recalcula"
        );
        let vacio = rod_player::waveform::Picos {
            por_segundo: 100,
            max: Vec::new(),
            rms: Vec::new(),
        };
        assert_eq!(super::pico_global(&ctx, &vacio), 0.001);
    }

    #[test]
    fn la_etiqueta_del_clip_va_centrada_a_cualquier_altura_de_pista() {
        // Las tres alturas (S/M/L) que el menú Vista ofrece, menos el margen
        // vertical que el clip deja en la fila.
        for alto_fila in [
            crate::ui::tema::ALTO_CONTROL,
            crate::ui::tema::ALTO_FILA_SUB,
            crate::ui::tema::ALTO_PISTA_AUDIO,
        ] {
            let clip = egui::Rect::from_min_size(
                egui::pos2(100.0, 30.0),
                egui::vec2(120.0, alto_fila - crate::ui::tema::ESP_16),
            );
            // Texto más alto que el clip incluido: se centra igual (lo que
            // sobra se reparte) en vez de colgarse del borde superior.
            for alto_texto in [8.0, 14.0, 40.0] {
                let tamano = egui::vec2(40.0, alto_texto);
                let pos = super::posicion_etiqueta(clip, tamano);
                assert_eq!(pos.x, clip.min.x + crate::ui::tema::ESP_4);
                assert!(
                    (pos.y + tamano.y / 2.0 - clip.center().y).abs() < 0.01,
                    "fila de {alto_fila} px, texto de {alto_texto} px: {pos:?} no queda centrado en {clip:?}"
                );
            }
        }
    }

    #[test]
    fn la_onda_usa_escala_de_decibelios() {
        // El pico llena media altura; −40 dB respecto a él sigue visible
        // (en lineal sería el 1 %: un trazo mínimo).
        assert!((super::altura_pico(1.0, 1.0, 100.0) - 50.0).abs() < 0.01);
        let bajo = super::altura_pico(0.01, 1.0, 100.0);
        assert!(
            bajo > 5.0,
            "−40 dB no debe aplastarse contra el centro: {bajo}"
        );
        assert!(bajo < 50.0);
        // Silencio: el trazo mínimo, sin logaritmo de cero.
        assert_eq!(super::altura_pico(0.0, 1.0, 100.0), 1.0);
        // Monótona creciente con la amplitud.
        assert!(super::altura_pico(0.5, 1.0, 100.0) > super::altura_pico(0.05, 1.0, 100.0));
    }

    #[test]
    fn arrastre_termina_en_el_tiempo_soltado_y_es_un_paso() {
        let mut editor = editor();
        // La única fila es la franja sin asignar (el proyecto del fixture no
        // tiene hablantes): fila 0.
        let y = super::ALTO_REGLA + crate::timeline::ALTO_CARRIL / 2.0;
        let x_inicio = editor.vista.x_de(1.5);
        let x_fin = editor.vista.x_de(2.5);

        update(
            &mut editor,
            MensajeEditor::Timeline(Mensaje::Pulsar(Point::new(x_inicio, y))),
        );
        update(
            &mut editor,
            MensajeEditor::Timeline(Mensaje::Arrastrar(Point::new(x_fin, y))),
        );
        update(
            &mut editor,
            MensajeEditor::Timeline(Mensaje::Soltar(Point::new(x_fin, y))),
        );

        let caption = &editor.editor.proyecto().captions[0];
        assert!((caption.fin - 3.0).abs() < 0.02, "fin: {}", caption.fin);
        assert!(editor.editor.puede_deshacer());
    }

    #[test]
    fn sin_time_pos_el_playhead_es_cero() {
        let mut editor = editor();
        editor.position = f64::NAN;
        assert_eq!(playhead(&editor), 0.0);
    }

    #[test]
    fn un_carril_contraido_sigue_apuntando_a_su_modelo() {
        // Aunque el carril 3 se vea a 32 px, `pulsar` sigue recibiendo la y
        // lógica de ALTO_CARRIL: el hablante es el mismo en los dos casos.
        let punto = punto_en_fila(200.0, 3);
        let esperado = super::ALTO_REGLA + 3.0 * crate::timeline::ALTO_CARRIL;
        assert!((punto.x - 200.0).abs() < 1e-6);
        assert!(punto.y > esperado && punto.y < esperado + crate::timeline::ALTO_CARRIL);
    }

    #[test]
    fn el_scroll_desplaza_todas_las_filas_por_igual() {
        use super::Fila;
        let filas = |alto: f32| Fila {
            id: String::new(),
            nombre: String::new(),
            tecla: String::new(),
            color: egui::Color32::WHITE,
            alto,
            modelo: 0,
            tipo: super::TipoFila::Hablante,
        };
        let filas = vec![filas(56.0), filas(56.0), filas(56.0), filas(32.0)];
        // Sin scroll las filas nacen bajo la regla, una tras otra.
        assert_eq!(y_de_fila(&filas, 0, 100.0, 0.0), 100.0);
        assert_eq!(y_de_fila(&filas, 1, 100.0, 0.0), 156.0);
        assert_eq!(y_de_fila(&filas, 2, 100.0, 0.0), 212.0);
        // Con scroll todo sube por igual: el audio ya no es una fila fija.
        assert_eq!(y_de_fila(&filas, 0, 100.0, 56.0), 44.0);
        assert_eq!(y_de_fila(&filas, 1, 100.0, 56.0), 100.0);
        assert_eq!(y_de_fila(&filas, 2, 100.0, 56.0), 156.0);
        // El hit-test inverso coincide con lo visible.
        assert_eq!(fila_en_y(&filas, 100.0, 0.0, 120.0), Some(0));
        assert_eq!(fila_en_y(&filas, 100.0, 0.0, 160.0), Some(1));
        assert_eq!(fila_en_y(&filas, 100.0, 0.0, 290.0), Some(3));
        assert_eq!(fila_en_y(&filas, 100.0, 0.0, 310.0), None);
        assert_eq!(
            fila_en_y(&filas, 100.0, 56.0, 60.0),
            None,
            "con ese scroll la fila 0 ya quedó fuera de la región"
        );
        assert_eq!(
            fila_en_y(&filas, 100.0, 56.0, 50.0),
            None,
            "por encima del origen ya es la regla"
        );
        assert_eq!(fila_en_y(&filas, 100.0, 56.0, 120.0), Some(1));
        assert_eq!(fila_en_y(&filas, 100.0, 56.0, 230.0), Some(3));
        assert_eq!(fila_en_y(&filas, 100.0, 56.0, 250.0), None);
    }

    #[test]
    fn el_marcador_solo_aparece_fuera_del_area() {
        assert_eq!(marca_borde(50.0, 10.0, 100.0), None);
        assert_eq!(marca_borde(10.0, 10.0, 100.0), None);
        assert_eq!(marca_borde(100.0, 10.0, 100.0), None);
        assert_eq!(marca_borde(-1.0, 10.0, 100.0), Some((10.0, true)));
        assert_eq!(marca_borde(120.0, 10.0, 100.0), Some((100.0, false)));
    }
}
