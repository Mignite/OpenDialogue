//! Cabecera de ventana propia: marca, menús, nombre del proyecto y controles.

use crate::comandos::{Comando, MapaAtajos};
use crate::menu;
use crate::textos::{self, Textos};

use super::kit::{self, Icono};
use super::tema::{self, Estilo};

/// Lo que la cabecera necesita saber del estado de la app.
pub struct EstadoCabecera<'a> {
    pub en_inicio: bool,
    pub proyecto: Option<&'a str>,
    pub sucio: bool,
    /// Captions sin hablante: se cuentan al lado del estado de guardado.
    pub sin_asignar: usize,
}

/// Texto del contador de sin asignar; `None` con cero (sin ruido).
pub fn contador_sin_asignar(n: usize, textos: &Textos) -> Option<String> {
    (n > 0).then(|| format!("{n} {}", textos.sin_asignar))
}

/// Solo los menús, para pruebas de accesibilidad sin ventana.
pub fn mostrar_menu_para_test(ui: &mut egui::Ui, textos: &Textos, atajos: &MapaAtajos) {
    menu::mostrar(ui, false, textos, atajos);
}

/// Estado del diálogo About. Lo abre el comando del menú Help.
#[derive(Debug, Default)]
pub struct EstadoAcercaDe {
    pub abierto: bool,
}

impl EstadoAcercaDe {
    pub fn abrir(&mut self) {
        self.abierto = true;
    }
}

/// Dibuja el diálogo modal Help → About. `Esc` o el botón cerrar lo cierran.
pub fn mostrar_acerca_de(ctx: &egui::Context, textos: &Textos, estado: &mut EstadoAcercaDe) {
    if !estado.abierto {
        return;
    }
    let marco = egui::Frame {
        inner_margin: egui::Margin::same(tema::ESP_16 as i8),
        fill: tema::PANEL,
        stroke: egui::Stroke::new(tema::GROSOR_BORDE, tema::BORDE_CONTROL),
        corner_radius: egui::CornerRadius::same(tema::RADIO_SUPERFICIE as u8),
        ..egui::Frame::NONE
    };
    let ancho = (ctx.content_rect().width() * 0.4).clamp(320.0, 440.0);
    let modal = egui::Modal::new(egui::Id::new("rod.acerca-de"))
        .frame(marco)
        .show(ctx, |ui| {
            ui.set_width(ancho);
            ui.horizontal(|ui| {
                kit::logo(ui, tema::TAMANO_LOGO);
                ui.add_space(tema::ESP_8);
                ui.label(
                    egui::RichText::new(textos::NOMBRE_PRODUCTO)
                        .font(tema::fuente(Estilo::CuerpoFuerte))
                        .color(tema::TEXTO),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if kit::icon_button(ui, Icono::Cerrar, false, textos.cerrar_ventana, None)
                        .clicked()
                    {
                        estado.abierto = false;
                    }
                });
            });
            ui.add_space(tema::ESP_8);
            ui.label(
                egui::RichText::new(format!("{} {}", textos.about_version, textos::VERSION))
                    .font(tema::fuente(Estilo::Base))
                    .color(tema::TEXTO_2),
            );
            ui.add_space(tema::ESP_4);
            ui.label(
                egui::RichText::new(textos.about_licencia)
                    .font(tema::fuente(Estilo::Base))
                    .color(tema::TEXTO_2),
            );
            ui.add_space(tema::ESP_8);
            ui.hyperlink_to(textos::REPOSITORIO, textos::REPOSITORIO);
            ui.add_space(tema::ESP_8);
            ui.label(
                egui::RichText::new(textos.about_creditos)
                    .font(tema::fuente(Estilo::Pequeno))
                    .color(tema::TEXTO_3),
            );
        });
    if modal.should_close() {
        estado.abierto = false;
    }
}

/// Color del punto de estado delante de «Saved»/«Unsaved».
pub fn color_punto_estado(sucio: bool) -> egui::Color32 {
    if sucio { tema::AMBAR } else { tema::TEXTO_2 }
}

/// Dibuja la cabecera y devuelve el comando elegido en los menús.
pub fn mostrar(
    ctx: &egui::Context,
    textos: &Textos,
    atajos: &MapaAtajos,
    estado: EstadoCabecera<'_>,
) -> Option<Comando> {
    let marco = egui::Frame {
        inner_margin: egui::Margin::symmetric(tema::ESP_12 as i8, 0),
        outer_margin: egui::Margin::ZERO,
        corner_radius: egui::CornerRadius::ZERO,
        shadow: egui::Shadow::NONE,
        fill: tema::FONDO,
        stroke: egui::Stroke::new(tema::GROSOR_BORDE, tema::BORDE),
    };
    let mut elegido = None;
    egui::TopBottomPanel::top("cabecera")
        .exact_height(tema::ALTO_CABECERA)
        .frame(marco)
        .show(ctx, |ui| {
            // Align::Center: la marca, los menús y los botones comparten el
            // centro vertical de la cabecera (FilmCraft header.rs).
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = tema::ESP_12;

                kit::logo(ui, tema::TAMANO_LOGO);
                ui.label(
                    egui::RichText::new("OpenDialogue")
                        .font(egui::FontId::proportional(
                            tema::fuente(Estilo::CuerpoFuerte).size,
                        ))
                        .color(tema::TEXTO),
                );

                ui.add_space(tema::ESP_16);
                elegido = menu::mostrar(ui, estado.en_inicio, textos, atajos);
                ui.add_space(tema::ESP_16);

                // Reservar primero el sitio de los controles: si la franja de
                // arrastre toma todo el ancho, los botones se salen del rect.
                let ancho_botones = 3.0 * tema::ANCHO_BOTON_VENTANA + tema::ESP_12;
                let ancho_arrastre = (ui.available_width() - ancho_botones).max(tema::ESP_4);
                let (franja, respuesta) = ui.allocate_exact_size(
                    egui::vec2(ancho_arrastre, tema::ALTO_CABECERA - tema::ESP_8),
                    egui::Sense::click_and_drag(),
                );
                respuesta.widget_info(|| {
                    egui::WidgetInfo::labeled(
                        egui::WidgetType::Button,
                        true,
                        textos.arrastrar_ventana,
                    )
                });
                let respuesta = respuesta.on_hover_text(textos.arrastrar_ventana);
                if respuesta.drag_started() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                }
                if respuesta.double_clicked() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(
                        !ctx.input(|entrada| entrada.viewport().maximized.unwrap_or(false)),
                    ));
                }
                if let Some(proyecto) = estado.proyecto {
                    let texto = if estado.sucio {
                        format!("{} · {}", tema::acortar(proyecto, 40), textos.sin_guardar)
                    } else {
                        format!("{} · {}", tema::acortar(proyecto, 40), textos.guardado)
                    };
                    // Solo la franja de arrastre está libre entre los menús y
                    // los botones: el título se centra en la ventana pero se
                    // acota a esa franja y se recorta si no cabe, en vez de
                    // pintarse encima de unos u otros.
                    let zona = egui::Rect::from_min_max(
                        egui::pos2(franja.min.x + tema::ESP_12, franja.top()),
                        egui::pos2(franja.max.x - tema::ESP_8, franja.bottom()),
                    );
                    let centro = ui.max_rect().center();
                    let fuente_titulo = tema::fuente(Estilo::Pequeno);
                    // `len() * size * 0,5` fallaba con títulos no ASCII: la
                    // galley da el ancho real de la cadena ya compuesta.
                    let medir = |texto: &str| {
                        ui.painter()
                            .layout_no_wrap(texto.to_owned(), fuente_titulo.clone(), tema::TEXTO_2)
                            .size()
                            .x
                    };
                    let ancho_contador = |contador: &str| {
                        // Hueco + punto de 8 px + hueco + texto.
                        tema::ESP_8 + tema::ESP_8 + tema::ESP_4 + medir(contador)
                    };
                    let mut texto = texto;
                    let mut ancho_titulo = medir(&texto);
                    let mut contador = contador_sin_asignar(estado.sin_asignar, textos);
                    if let Some(c) = contador.as_deref()
                        && ancho_titulo + ancho_contador(c) > zona.width()
                    {
                        // El contador es secundario: cede antes que el nombre.
                        contador = None;
                    }
                    if ancho_titulo > zona.width() {
                        texto = acortar_a(&texto, zona.width(), medir);
                        ancho_titulo = medir(&texto);
                        contador = None;
                    }
                    let ancho_total =
                        ancho_titulo + contador.as_deref().map_or(0.0, ancho_contador);
                    let x0 = (centro.x - ancho_total * 0.5)
                        .clamp(zona.min.x, (zona.max.x - ancho_total).max(zona.min.x));
                    ui.painter().circle_filled(
                        egui::pos2(x0 - tema::ESP_8, centro.y),
                        tema::ESP_4,
                        color_punto_estado(estado.sucio),
                    );
                    ui.painter().text(
                        egui::pos2(x0, centro.y),
                        egui::Align2::LEFT_CENTER,
                        texto,
                        fuente_titulo.clone(),
                        tema::TEXTO_2,
                    );
                    if let Some(contador) = contador {
                        // La bolita explica el contador: es el color de la
                        // franja sin asignar del timeline.
                        let x_punto = x0 + ancho_titulo + tema::ESP_8 + tema::ESP_4;
                        ui.painter().circle_filled(
                            egui::pos2(x_punto, centro.y),
                            tema::ESP_4,
                            tema::COLOR_SIN_HABLANTE,
                        );
                        ui.painter().text(
                            egui::pos2(x_punto + tema::ESP_4 + tema::ESP_4, centro.y),
                            egui::Align2::LEFT_CENTER,
                            contador,
                            fuente_titulo,
                            tema::TEXTO_2,
                        );
                    }
                }

                let maximizado = ctx.input(|entrada| entrada.viewport().maximized.unwrap_or(false));
                ui.spacing_mut().item_spacing.x = 0.0;
                boton_ventana(ui, Icono::Minimizar, textos.minimizar, || {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                });
                boton_ventana(
                    ui,
                    if maximizado {
                        Icono::Restaurar
                    } else {
                        Icono::Maximizar
                    },
                    if maximizado {
                        textos.restore
                    } else {
                        textos.maximizar
                    },
                    || {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximizado));
                    },
                );
                boton_ventana(ui, Icono::Cerrar, textos.cerrar_ventana, || {
                    // Siempre por el comando: con cambios pide confirmación
                    // en el editor; limpio, sale sin preguntar.
                    elegido = Some(crate::comandos::Comando::CerrarApp);
                });
            });
        });
    elegido
}

/// Recorta `texto` con elipsis hasta que `medir` no supere `max_ancho`.
/// La cabecera cambia de ancho con la ventana: se mide, no se estima.
fn acortar_a(texto: &str, max_ancho: f32, medir: impl Fn(&str) -> f32) -> String {
    if medir(texto) <= max_ancho {
        return texto.to_owned();
    }
    let mut corto = texto.to_owned();
    while corto.pop().is_some() {
        let con_puntos = format!("{corto}…");
        if medir(&con_puntos) <= max_ancho {
            return con_puntos;
        }
    }
    String::new()
}

/// Botón de ventana sin caja en reposo: solo el glifo. El realce es un chip
/// interior para que minimizar, maximizar y cerrar no se lean como un bloque
/// de cuadrados pegados.
fn boton_ventana(ui: &mut egui::Ui, icono: Icono, tooltip: &str, accion: impl FnOnce()) {
    let (rect, respuesta) = ui.allocate_exact_size(
        egui::vec2(tema::ANCHO_BOTON_VENTANA, tema::ALTO_CABECERA),
        egui::Sense::click(),
    );
    let cerrar = icono == Icono::Cerrar;
    let realzado = respuesta.hovered() || respuesta.is_pointer_button_down_on();
    if realzado {
        let chip = egui::Rect::from_center_size(
            rect.center(),
            egui::vec2(
                tema::ANCHO_BOTON_VENTANA - tema::ESP_8,
                tema::ALTO_BOTON_CHICO,
            ),
        );
        ui.painter().rect_filled(
            chip,
            tema::radio_control(),
            if cerrar { tema::PELIGRO } else { tema::CONTROL },
        );
    }
    let color = if realzado {
        tema::TEXTO
    } else {
        tema::TEXTO_MENU
    };
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        kit::glifo(icono),
        egui::FontId::proportional(tema::TAMANO_ICONO),
        color,
    );
    if respuesta.has_focus() {
        kit::anillo_foco(ui, &respuesta);
    }
    if respuesta.clicked() {
        accion();
    }
    respuesta.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, tooltip));
    let _ = respuesta.on_hover_ui(|ui| {
        ui.label(egui::RichText::new(tooltip).font(tema::fuente(Estilo::Base)));
    });
}

#[cfg(test)]
mod tests {
    use super::acortar_a;

    /// Medidor de mentira: cada carácter mide 10 px.
    fn medir(texto: &str) -> f32 {
        texto.chars().count() as f32 * 10.0
    }

    #[test]
    fn el_titulo_cabe_y_no_se_toca() {
        assert_eq!(acortar_a("hola", 100.0, medir), "hola");
    }

    #[test]
    fn el_titulo_largo_se_recorta_con_elipsis_al_ancho_libre() {
        let recortado = acortar_a("hola mundo largo", 50.0, medir);
        assert!(recortado.ends_with('…'), "{recortado:?}");
        assert!(medir(&recortado) <= 50.0, "{recortado:?}");
        assert_eq!(acortar_a("hola", 0.0, medir), "");
    }
}
