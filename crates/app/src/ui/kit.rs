//! Componentes compartidos. Ningún widget suelto en las vistas: tamaños,
//! colores y tipografía vienen siempre de `tema`.

use egui::{Color32, CornerRadius, FontId, Rect, Response, RichText, Sense, Stroke, Ui, Vec2};

use super::tema::{self, Estilo};
use crate::editor_app::Panel;

/// Iconos Phosphor (Regular) usados por la interfaz.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icono {
    Play,
    Pausa,
    Inicio,
    Fin,
    CuadroAnterior,
    CuadroSiguiente,
    Video,
    Carpeta,
    Mas,
    Menos,
    Cerrar,
    Minimizar,
    Maximizar,
    /// Ventana maximizada: el mismo botón devuelve el tamaño anterior.
    Restaurar,
    Ajustes,
    Recientes,
    Inicio2,
    Buscar,
    Papelera,
    Deshacer,
    Rehacer,
    Volumen,
    Bucle,
    Candado,
    Ojo,
    Mute,
    Solo,
    /// Tres puntos horizontales (`···`) de menú «más opciones».
    Puntos,
    ChevronAbajo,
    /// Imán de Snap.
    Iman,
    /// Punto de mira de Follow playhead.
    Objetivo,
    Punto,
    Reloj,
    Subir,
    Flecha,
    Descargar,
    Guardar,
    Rayo,
    Dividir,
    Unir,
    Editar,
}

impl Icono {
    pub const TODAS: &'static [Icono] = &[
        Icono::Play,
        Icono::Pausa,
        Icono::Inicio,
        Icono::Fin,
        Icono::CuadroAnterior,
        Icono::CuadroSiguiente,
        Icono::Video,
        Icono::Carpeta,
        Icono::Mas,
        Icono::Menos,
        Icono::Cerrar,
        Icono::Minimizar,
        Icono::Maximizar,
        Icono::Restaurar,
        Icono::Ajustes,
        Icono::Recientes,
        Icono::Inicio2,
        Icono::Buscar,
        Icono::Papelera,
        Icono::Deshacer,
        Icono::Rehacer,
        Icono::Volumen,
        Icono::Bucle,
        Icono::Candado,
        Icono::Ojo,
        Icono::Mute,
        Icono::Solo,
        Icono::Puntos,
        Icono::ChevronAbajo,
        Icono::Iman,
        Icono::Objetivo,
        Icono::Punto,
        Icono::Reloj,
        Icono::Subir,
        Icono::Flecha,
        Icono::Descargar,
        Icono::Guardar,
        Icono::Rayo,
        Icono::Dividir,
        Icono::Unir,
        Icono::Editar,
    ];
}

/// Glifo de la fuente Phosphor. Nunca un carácter unicode escrito a mano.
pub fn glifo(icono: Icono) -> &'static str {
    use egui_phosphor::regular as r;
    match icono {
        Icono::Play => r::PLAY,
        Icono::Pausa => r::PAUSE,
        Icono::Inicio => r::SKIP_BACK,
        Icono::Fin => r::SKIP_FORWARD,
        Icono::CuadroAnterior => r::REWIND,
        Icono::CuadroSiguiente => r::FAST_FORWARD,
        Icono::Video => r::VIDEO,
        Icono::Carpeta => r::FOLDER_SIMPLE,
        Icono::Mas => r::PLUS,
        Icono::Menos => r::MINUS,
        Icono::Cerrar => r::X,
        Icono::Minimizar => r::MINUS,
        Icono::Maximizar => r::SQUARE,
        Icono::Restaurar => r::COPY,
        Icono::Ajustes => r::GEAR,
        Icono::Recientes => r::CLOCK_COUNTER_CLOCKWISE,
        Icono::Inicio2 => r::HOUSE,
        Icono::Buscar => r::MAGNIFYING_GLASS,
        Icono::Papelera => r::TRASH,
        Icono::Deshacer => r::ARROW_COUNTER_CLOCKWISE,
        Icono::Rehacer => r::ARROW_CLOCKWISE,
        Icono::Volumen => r::SPEAKER_HIGH,
        Icono::Bucle => r::REPEAT,
        Icono::Candado => r::LOCK,
        Icono::Ojo => r::EYE,
        Icono::Mute => r::SPEAKER_SLASH,
        Icono::Solo => r::HEADPHONES,
        Icono::Puntos => r::DOTS_THREE,
        Icono::ChevronAbajo => r::CARET_DOWN,
        Icono::Iman => r::MAGNET,
        Icono::Objetivo => r::CROSSHAIR,
        Icono::Punto => r::DOT,
        Icono::Reloj => r::CLOCK,
        Icono::Subir => r::UPLOAD,
        Icono::Flecha => r::ARROW_RIGHT,
        Icono::Descargar => r::DOWNLOAD,
        Icono::Guardar => r::FLOPPY_DISK,
        Icono::Rayo => r::LIGHTNING,
        Icono::Dividir => r::SCISSORS,
        Icono::Unir => r::ARROWS_MERGE,
        Icono::Editar => r::PENCIL,
    }
}

/// Glifo suelto, sin caja ni fondo.
pub fn icono(ui: &mut Ui, icono: Icono) -> Response {
    ui.label(
        RichText::new(glifo(icono))
            .font(FontId::proportional(tema::TAMANO_ICONO))
            .color(tema::TEXTO_MENU),
    )
}

/// Glifo suelto con tooltip accesible (texto + atajo mono). Para los lugares
/// donde el área no puede colocar un botón, pero el icono sigue siendo accionable.
pub fn icono_con_tooltip(ui: &mut Ui, icon: Icono, tooltip: &str, atajo: Option<&str>) -> Response {
    icono(ui, icon).on_hover_ui(|ui| {
        ui.label(RichText::new(tooltip).font(tema::fuente(Estilo::Base)));
        if let Some(atajo) = atajo {
            ui.label(RichText::new(atajo).font(tema::fuente(Estilo::Mono)));
        }
    })
}

/// Botón de icono con hover, estado activo y tooltip con atajo opcional.
pub fn icon_button(
    ui: &mut Ui,
    icono: Icono,
    activo: bool,
    tooltip: &str,
    atajo: Option<&str>,
) -> Response {
    let tamaño = Vec2::splat(tema::ANCHO_BOTON_28);
    let respuesta = ui.add(
        egui::Button::new(
            RichText::new(glifo(icono))
                .font(FontId::proportional(tema::TAMANO_ICONO))
                .color(if activo { tema::TEXTO } else { tema::TEXTO_2 }),
        )
        .fill(if activo {
            tema::CONTROL
        } else {
            Color32::TRANSPARENT
        })
        .stroke(Stroke::NONE)
        .corner_radius(CornerRadius::same(tema::RADIO_CONTROL as u8))
        .min_size(tamaño),
    );
    if respuesta.has_focus() {
        anillo_foco(ui, &respuesta);
    }
    respuesta.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, tooltip));
    respuesta.on_hover_ui(|ui| {
        ui.label(RichText::new(tooltip).font(tema::fuente(Estilo::Base)));
        if let Some(atajo) = atajo {
            ui.label(RichText::new(atajo).font(tema::fuente(Estilo::Mono)));
        }
    })
}

/// Icono colocado en un rect explícito: no consume ancho del layout, así que
/// no puede desbordar el `min_rect` del panel que lo contiene. Hover, active y
/// foco igual que `icon_button`.
pub fn icon_button_en(ui: &mut Ui, rect: Rect, icono: Icono, tooltip: &str) -> Response {
    // Hueco reservado para el fondo: se rellena cuando el botón ya existe (su
    // `hovered()` sí respeta capas modales y popups) y queda debajo del glifo.
    // Antes se pintaba antes con `rect_contains_pointer`, que no distingue un
    // modal encima.
    let fondo = ui.painter().add(egui::Shape::Noop);
    let respuesta = ui.put(
        rect,
        egui::Button::new(
            RichText::new(glifo(icono))
                .font(FontId::proportional(tema::TAMANO_ICONO))
                .color(tema::TEXTO_2),
        )
        .fill(Color32::TRANSPARENT)
        .stroke(Stroke::NONE)
        .corner_radius(CornerRadius::same(tema::RADIO_CONTROL as u8))
        .min_size(rect.size()),
    );
    if respuesta.hovered() || respuesta.is_pointer_button_down_on() {
        ui.painter().set(
            fondo,
            egui::Shape::rect_filled(
                rect,
                CornerRadius::same(tema::RADIO_CONTROL as u8),
                if respuesta.is_pointer_button_down_on() {
                    tema::CONTROL
                } else {
                    tema::COLOR_HOVER
                },
            ),
        );
    }
    if respuesta.has_focus() {
        anillo_foco(ui, &respuesta);
    }
    respuesta.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, tooltip));
    respuesta.on_hover_ui(|ui| {
        ui.label(RichText::new(tooltip).font(tema::fuente(Estilo::Base)));
    })
}

/// Trazo de 2 px en acento alrededor del widget con foco.
pub fn anillo_foco(ui: &mut Ui, respuesta: &Response) {
    ui.painter().rect_stroke(
        respuesta.rect.expand(tema::EXPANSION_FOCO),
        CornerRadius::same(tema::RADIO_CONTROL as u8),
        Stroke::new(tema::GROSOR_FOCO, tema::ACENTO),
        egui::StrokeKind::Outside,
    );
}

/// Variante visual de [`boton`]: una sola receta por fuerza de la acción.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VarianteBoton {
    /// Acción principal del diálogo: fondo primario, 36 px.
    Primario,
    /// Acción secundaria con borde: fondo de control, 36 px.
    Secundario,
    /// Acción discreta sin fondo: texto atenuado, 28 px.
    Fantasma,
    /// Acción destructiva confirmada: fondo peligro, 36 px.
    Peligro,
}

/// Botón de texto con icono opcional. El nombre accesible es el texto, sin el glifo.
pub fn boton(ui: &mut Ui, texto: &str, icono: Option<Icono>, variante: VarianteBoton) -> Response {
    let etiqueta = match icono {
        Some(icono) => format!("{}  {texto}", glifo(icono)),
        None => texto.to_owned(),
    };
    let (relleno, trazo, color_texto, tamano_minimo, radio) = match variante {
        VarianteBoton::Primario => (
            tema::PRIMARIO,
            Stroke::NONE,
            Color32::WHITE,
            Vec2::new(tema::ANCHO_BOTON_MIN, tema::ALTO_BOTON),
            tema::RADIO_SUPERFICIE,
        ),
        VarianteBoton::Secundario => (
            tema::CONTROL,
            Stroke::new(tema::GROSOR_BORDE, tema::BORDE_CONTROL),
            tema::TEXTO,
            Vec2::new(tema::ANCHO_BOTON_MIN, tema::ALTO_BOTON),
            tema::RADIO_SUPERFICIE,
        ),
        VarianteBoton::Peligro => (
            tema::PELIGRO,
            Stroke::NONE,
            Color32::WHITE,
            Vec2::new(tema::ANCHO_BOTON_MIN, tema::ALTO_BOTON),
            tema::RADIO_SUPERFICIE,
        ),
        VarianteBoton::Fantasma => (
            Color32::TRANSPARENT,
            Stroke::NONE,
            tema::TEXTO_2,
            Vec2::new(0.0, tema::ALTO_CONTROL),
            tema::RADIO_CONTROL,
        ),
    };
    let respuesta = ui.add(
        egui::Button::new(
            RichText::new(etiqueta)
                .font(tema::fuente(Estilo::Base))
                .color(color_texto),
        )
        .fill(relleno)
        .stroke(trazo)
        .corner_radius(CornerRadius::same(radio as u8))
        .min_size(tamano_minimo),
    );
    if respuesta.has_focus() {
        anillo_foco(ui, &respuesta);
    }
    respuesta.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, texto));
    respuesta
}

/// Botón principal: fondo primario, 36 de alto.
pub fn boton_primario(ui: &mut Ui, texto: &str, icono: Icono) -> Response {
    boton(ui, texto, Some(icono), VarianteBoton::Primario)
}

/// Botón secundario: fondo de control y borde de un píxel.
pub fn boton_secundario(ui: &mut Ui, texto: &str, icono: Icono) -> Response {
    boton(ui, texto, Some(icono), VarianteBoton::Secundario)
}

/// Campo de texto de una línea con anillo de foco y nombre accesible = su hint.
pub fn campo_linea(ui: &mut Ui, valor: &mut String, hint: &str, ancho: f32) -> Response {
    let respuesta = ui.add(
        egui::TextEdit::singleline(valor)
            .hint_text(hint)
            .font(tema::fuente(Estilo::Base))
            .desired_width(ancho),
    );
    if respuesta.has_focus() {
        anillo_foco(ui, &respuesta);
    }
    respuesta.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::TextEdit, true, hint));
    respuesta
}

/// Botón «···» con menú: el nombre accesible y el tooltip son `tooltip`.
pub fn menu_boton<R>(
    ui: &mut Ui,
    tooltip: &str,
    contenido: impl FnOnce(&mut Ui) -> R,
) -> (Response, Option<egui::InnerResponse<R>>) {
    let (respuesta, interior) = egui::containers::menu::MenuButton::from_button(
        egui::Button::new(
            RichText::new(glifo(Icono::Puntos))
                .font(FontId::proportional(tema::TAMANO_ICONO))
                .color(tema::TEXTO_2),
        )
        .frame(false)
        .min_size(Vec2::splat(tema::ANCHO_BOTON_28)),
    )
    .ui(ui, contenido);
    let respuesta = respuesta.on_hover_text(tooltip);
    respuesta.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, tooltip));
    (respuesta, interior)
}

/// Cabecera de panel de 28 px con el título a la izquierda.
pub fn panel_header(ui: &mut Ui, titulo: &str) -> Response {
    ui.horizontal(|ui| {
        ui.set_height(tema::ALTO_CONTROL);
        ui.label(
            RichText::new(titulo)
                .font(tema::fuente(Estilo::Base))
                .color(tema::TEXTO_2),
        );
    })
    .response
}

/// Pestañas con subrayado de 2 px en la activa y contador opcional.
pub fn tab_bar(
    ui: &mut Ui,
    pestanas: &[(Panel, &str, Option<usize>)],
    activa: Panel,
) -> Option<Panel> {
    let mut elegida = None;
    ui.horizontal(|ui| {
        ui.set_height(tema::ALTO_TABS);
        ui.spacing_mut().item_spacing.x = tema::SEPARACION_TABS;
        for (panel, texto, contador) in pestanas {
            let es_activa = *panel == activa;
            let respuesta = ui.add(
                egui::Button::new(
                    RichText::new(*texto)
                        .font(tema::fuente(Estilo::Base))
                        .color(if es_activa {
                            tema::TEXTO
                        } else {
                            tema::TEXTO_2
                        }),
                )
                .frame(false),
            );
            if let Some(n) = contador {
                egui::Frame {
                    inner_margin: egui::Margin::symmetric(
                        tema::MARGEN_CONTADOR_X,
                        tema::MARGEN_CONTADOR_Y,
                    ),
                    fill: tema::COLOR_HOVER,
                    corner_radius: tema::radio_control(),
                    ..egui::Frame::NONE
                }
                .show(ui, |ui| {
                    ui.label(RichText::new(n.to_string()).font(tema::fuente(Estilo::Pequeno)));
                });
            }
            if es_activa {
                let subrayado = egui::Rect::from_min_max(
                    egui::pos2(respuesta.rect.min.x, respuesta.rect.max.y - 2.0),
                    respuesta.rect.max,
                );
                ui.painter().rect_filled(subrayado, 0.0, tema::ACENTO);
            }
            if respuesta.has_focus() {
                anillo_foco(ui, &respuesta);
            }
            if respuesta.clicked() {
                elegida = Some(*panel);
            }
        }
    });
    let y = ui.cursor().top();
    ui.painter().line_segment(
        [
            egui::pos2(ui.max_rect().min.x, y),
            egui::pos2(ui.max_rect().max.x, y),
        ],
        egui::Stroke::new(1.0_f32, tema::COLOR_BORDE),
    );
    elegida
}

/// Punto de color de hablante.
pub fn punto(ui: &mut Ui, color: Color32, diametro: f32) {
    let (_id, rect) = ui.allocate_space(Vec2::splat(diametro));
    ui.painter()
        .circle_filled(rect.center(), diametro / 2.0, color);
}

/// Chip con punto de color y nombre de hablante.
pub fn chip_hablante(ui: &mut Ui, nombre: &str, color: Color32) -> Response {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = tema::ESP_4;
        punto(ui, color, tema::ESP_8);
        ui.label(
            RichText::new(nombre)
                .font(tema::fuente(Estilo::Pequeno))
                .color(tema::TEXTO_2),
        );
    })
    .response
}

/// Campo de timecode de ancho fijo; en rojo si el valor no es válido.
pub fn campo_tiempo(ui: &mut Ui, valor: &mut String, invalido: bool) -> Response {
    let fuente = tema::fuente(Estilo::Timecode);
    let ancho = ui.fonts_mut(|f| f.glyph_width(&fuente, '0')) * 14.0;
    let respuesta = ui.add(
        egui::TextEdit::singleline(valor)
            .font(fuente)
            .desired_width(ancho)
            .text_color(if invalido {
                tema::ERROR_TEXTO
            } else {
                tema::TEXTO
            }),
    );
    if invalido {
        ui.painter().rect_stroke(
            respuesta.rect,
            CornerRadius::same(tema::RADIO_CONTROL as u8),
            Stroke::new(1.0_f32, tema::PELIGRO),
            egui::StrokeKind::Inside,
        );
    }
    respuesta
}

/// Campo de texto que crece con el contenido hasta `alto_max`.
pub fn campo_texto(ui: &mut Ui, valor: &mut String, alto_max: f32) -> Response {
    // El tope es del campo, no del panel: `set_max_height` en el Ui padre
    // recortaba también todo lo que se dibujara después.
    ui.scope(|ui| {
        ui.set_max_height(alto_max);
        ui.add(
            egui::TextEdit::multiline(valor)
                .font(tema::fuente(Estilo::Cuerpo))
                .desired_rows(3),
        )
    })
    .inner
}

/// Recuadro punteado para estados vacíos.
pub fn recuadro_punteado(ui: &mut Ui, alto: f32, texto: &str) {
    let (rect, _) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), alto), egui::Sense::hover());
    // egui 0.33 no tiene trazo discontinuo: se dibuja a segmentos.
    let trazo = Stroke::new(tema::GROSOR_PUNTEADO, tema::BORDE_HOVER);
    let pintor = ui.painter();
    let dash = tema::ESP_8;
    let hueco = tema::ESP_4;
    let mut barrido = 0.0;
    while barrido < rect.width() {
        let fin = (barrido + dash).min(rect.width());
        pintor.line_segment(
            [
                egui::pos2(rect.min.x + barrido, rect.min.y),
                egui::pos2(rect.min.x + fin, rect.min.y),
            ],
            trazo,
        );
        pintor.line_segment(
            [
                egui::pos2(rect.min.x + barrido, rect.max.y),
                egui::pos2(rect.min.x + fin, rect.max.y),
            ],
            trazo,
        );
        barrido += dash + hueco;
    }
    barrido = 0.0;
    while barrido < rect.height() {
        let fin = (barrido + dash).min(rect.height());
        pintor.line_segment(
            [
                egui::pos2(rect.min.x, rect.min.y + barrido),
                egui::pos2(rect.min.x, rect.min.y + fin),
            ],
            trazo,
        );
        pintor.line_segment(
            [
                egui::pos2(rect.max.x, rect.min.y + barrido),
                egui::pos2(rect.max.x, rect.min.y + fin),
            ],
            trazo,
        );
        barrido += dash + hueco;
    }
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
        ui.centered_and_justified(|ui| {
            ui.label(
                egui::RichText::new(texto)
                    .font(tema::fuente(Estilo::Base))
                    .color(tema::TEXTO_3),
            );
        });
    });
}

/// Tarjeta con superficie, borde y radio del tema.
pub fn tarjeta<R>(ui: &mut Ui, contenido: impl FnOnce(&mut Ui) -> R) -> (Response, R) {
    let marco = tema::panel(tema::PANEL).show(ui, contenido);
    (marco.response, marco.inner)
}

/// Tecla de atajo: glifo mono en una caja pequeña con borde de control.
pub fn keycap(ui: &mut Ui, texto: &str) -> Response {
    ui.scope(|ui| {
        let widgets = &mut ui.visuals_mut().widgets;
        widgets.inactive.bg_fill = tema::CONTROL;
        widgets.hovered.bg_fill = tema::ELEVADO;
        widgets.active.bg_fill = tema::CONTROL;
        let respuesta = ui.add(
            egui::Button::new(
                RichText::new(texto)
                    .font(tema::fuente(Estilo::Mono))
                    .color(tema::TEXTO),
            )
            .corner_radius(tema::radio_control())
            .min_size(Vec2::new(tema::ANCHO_KEYCAP_MIN, tema::ALTO_KEYCAP)),
        );
        if respuesta.has_focus() {
            anillo_foco(ui, &respuesta);
        }
        respuesta
    })
    .inner
}

/// Pestaña o chip compacto de exactamente `ALTO_PILL` px, sin margen vertical.
/// `color` es el color del texto (por ejemplo el tinte del hablante).
pub fn pill(ui: &mut Ui, texto: &str, color: Color32) -> Response {
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        let widgets = &mut ui.visuals_mut().widgets;
        widgets.inactive.bg_fill = tema::CONTROL;
        widgets.hovered.bg_fill = tema::ELEVADO;
        widgets.active.bg_fill = tema::CONTROL;
        let respuesta = ui.add(
            egui::Button::new(
                RichText::new(texto)
                    .font(tema::fuente(Estilo::Pequeno))
                    .color(color),
            )
            .corner_radius(tema::radio_pill())
            .min_size(Vec2::new(tema::ANCHO_PILL_MIN, tema::ALTO_PILL)),
        );
        if respuesta.has_focus() {
            anillo_foco(ui, &respuesta);
        }
        respuesta
    })
    .inner
}

/// Etiqueta de sección: 11 px medium, gris terciario y letra espaciada.
pub fn etiqueta_seccion(ui: &mut Ui, texto: &str) {
    let fuente = tema::fuente(Estilo::Etiqueta);
    let mut trabajo =
        egui::text::LayoutJob::simple_singleline(texto.into(), fuente.clone(), tema::TEXTO_3);
    if let Some(seccion) = trabajo.sections.first_mut() {
        seccion.format.extra_letter_spacing = fuente.size * tema::LETRA_ESPACIADO;
    }
    ui.add(egui::Label::new(trabajo).selectable(false));
}

/// Aviso informativo con fondo tenue. El color se compone con rgba *sin*
/// premultiplicar: `Color32::from_rgb` + `gamma_multiply` produce un halo
/// saturado con el painter de egui.
pub fn banner_informativo(ui: &mut Ui, texto: &str, color: Color32) {
    let fondo = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), tema::ALFA_BANNER);
    egui::Frame {
        inner_margin: egui::Margin::symmetric(tema::ESP_12 as i8, tema::ESP_8 as i8),
        fill: fondo,
        stroke: Stroke::new(tema::GROSOR_BORDE, color),
        corner_radius: tema::radio_superficie(),
        ..egui::Frame::NONE
    }
    .show(ui, |ui| {
        ui.label(
            RichText::new(texto)
                .font(tema::fuente(Estilo::Base))
                .color(color),
        );
    });
}

/// Punto de color y campo hex editable, con foco de 2 px en el campo.
pub fn campo_color(ui: &mut Ui, hex: &mut String) -> Response {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = tema::ESP_8;
        let color = tema::color_de_hex(hex);
        let (rect, _) =
            ui.allocate_exact_size(Vec2::splat(tema::TAMANO_PUNTO_COLOR), Sense::hover());
        let centro = rect.center();
        let radio = rect.width() / 2.0;
        ui.painter().circle_filled(centro, radio, color);
        ui.painter().circle_stroke(
            centro,
            radio,
            Stroke::new(tema::GROSOR_BORDE, tema::BORDE_CONTROL),
        );
        let respuesta = ui.add(
            egui::TextEdit::singleline(hex)
                .font(tema::fuente(Estilo::Mono))
                .desired_width(tema::ANCHO_CAMPO_HEX),
        );
        if respuesta.has_focus() {
            anillo_foco(ui, &respuesta);
        }
        respuesta
    })
    .inner
}

/// Interruptor con etiqueta y foco de 2 px.
pub fn toggle(ui: &mut Ui, activo: &mut bool, etiqueta: &str) -> Response {
    let respuesta = ui.add(egui::Checkbox::new(
        activo,
        RichText::new(etiqueta).font(tema::fuente(Estilo::Base)),
    ));
    if respuesta.has_focus() {
        anillo_foco(ui, &respuesta);
    }
    respuesta
}

/// DragValue con sufijo y rango, y foco de 2 px.
pub fn drag_value_con_sufijo(
    ui: &mut Ui,
    valor: &mut f64,
    sufijo: &str,
    rango: std::ops::RangeInclusive<f64>,
) -> Response {
    let respuesta = ui.add(egui::DragValue::new(valor).suffix(sufijo).range(rango));
    if respuesta.has_focus() {
        anillo_foco(ui, &respuesta);
    }
    respuesta
}

/// Logotipo OpenDialogue: solo las dos burbujas superpuestas. El círculo
/// oscuro del SVG se deja a los iconos del sistema; aquí la cabecera ya pinta
/// ese fondo y dibujarlo encima deja un aro gris. Se dibuja con shapes para no
/// depender de un decoder SVG.
pub fn logo(ui: &mut Ui, tamaño: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(tamaño), Sense::hover());
    for forma in formas_logo(rect, tamaño) {
        ui.painter().add(forma);
    }
}

/// Las cuatro formas del logotipo en el rect dado, sin el círculo de fondo.
fn formas_logo(rect: egui::Rect, tamaño: f32) -> Vec<egui::Shape> {
    let escala = tamaño / tema::ESCALA_LOGO;
    let punto = |x: f32, y: f32| egui::pos2(rect.min.x + x * escala, rect.min.y + y * escala);
    let ambar = tema::LOGO_AMBAR;
    let violeta = tema::LOGO_VIOLETA;

    let radio_ambar = egui::CornerRadius::same((tema::RADIO_LOGO * escala).round() as u8);
    let radio_violeta = egui::CornerRadius::same((tema::RADIO_LOGO * escala).round() as u8);
    let borde = egui::Stroke::new(tema::BORDE_LOGO * escala, tema::LOGO_FONDO);

    vec![
        egui::Shape::rect_filled(
            egui::Rect::from_min_max(punto(85.0, 96.0), punto(330.0, 277.0)),
            radio_ambar,
            ambar,
        ),
        egui::Shape::convex_polygon(
            vec![
                punto(128.0, 256.0),
                punto(107.0, 336.0),
                punto(197.0, 267.0),
            ],
            ambar,
            egui::Stroke::NONE,
        ),
        egui::Shape::rect_filled(
            egui::Rect::from_min_max(punto(181.0, 192.0), punto(426.0, 373.0)),
            radio_violeta,
            violeta,
        ),
        egui::Shape::rect_stroke(
            egui::Rect::from_min_max(punto(181.0, 192.0), punto(426.0, 373.0)),
            radio_violeta,
            borde,
            egui::StrokeKind::Inside,
        ),
        egui::Shape::convex_polygon(
            vec![
                punto(384.0, 352.0),
                punto(405.0, 432.0),
                punto(315.0, 363.0),
            ],
            violeta,
            borde,
        ),
    ]
}

/// Separador de un píxel.
pub fn separador(ui: &mut Ui) {
    ui.add(egui::Separator::default().spacing(tema::ESP_4));
}

#[cfg(test)]
mod tests {
    use super::formas_logo;

    #[test]
    fn el_logo_de_la_interfaz_no_lleva_circulo_de_fondo() {
        let tamaño = 32.0;
        let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::Vec2::splat(tamaño));
        let formas = formas_logo(rect, tamaño);
        assert!(
            formas
                .iter()
                .all(|forma| !matches!(forma, egui::Shape::Circle(_))),
            "el fondo de la cabecera ya hace de círculo: solo van las burbujas"
        );
        assert_eq!(formas.len(), 5, "dos burbujas, dos colas y el borde");
    }
}
