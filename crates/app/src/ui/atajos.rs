//! Panel de atajos de teclado (`?` / F1).

use egui::RichText;

use crate::comandos::{Comando, MapaAtajos, Seccion};
use crate::textos::Textos;

use super::kit::{self, Icono};
use super::tema::{self, Estilo};

#[derive(Debug, Default)]
pub struct EstadoAtajos {
    pub abierto: bool,
}

/// Ancho de una cadena con la fuente dada, para alinear columnas sin estimar.
fn ancho_texto(ui: &egui::Ui, texto: &str, fuente: egui::FontId) -> f32 {
    ui.painter()
        .layout_no_wrap(texto.to_owned(), fuente, tema::TEXTO)
        .size()
        .x
}

/// Dibuja el panel. `Esc` lo cierra.
pub fn mostrar(
    ctx: &egui::Context,
    textos: &Textos,
    atajos: &MapaAtajos,
    estado: &mut EstadoAtajos,
) {
    if !estado.abierto {
        return;
    }

    // Tamaño derivado de la ventana, con topes del tema para que no se coma
    // la pantalla ni quede ilegible en las medidas pequeñas.
    let pantalla = ctx.content_rect().size();
    let ancho =
        (pantalla.x * 0.35).clamp(tema::ANCHO_PANEL_DEFECTO * 1.5, tema::ANCHO_FILTRO * 4.0);
    let alto = (pantalla.y - tema::ESP_32 * 2.0).min(tema::ESP_72 * 8.0);
    let marco = egui::Frame {
        inner_margin: egui::Margin::same(tema::ESP_16 as i8),
        fill: tema::PANEL,
        stroke: egui::Stroke::new(tema::GROSOR_BORDE, tema::BORDE_CONTROL),
        corner_radius: egui::CornerRadius::same(tema::RADIO_SUPERFICIE as u8),
        ..egui::Frame::NONE
    };
    let modal = egui::Modal::new(egui::Id::new("rod.atajos"))
        .frame(marco)
        .show(ctx, |ui| {
            ui.set_width(ancho);
            ui.set_height(alto);
            ui.horizontal(|ui| {
                // Solo el tamaño: las familias con nombre (Medium/SemiBold)
                // no están registradas en los tests que no aplican el tema.
                ui.label(
                    RichText::new(textos.comando(Comando::Ayuda))
                        .font(egui::FontId::proportional(
                            tema::fuente(Estilo::Subtitulo).size,
                        ))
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
            let fuente_base = tema::fuente(Estilo::Base);
            let ancho_etiqueta = Comando::todas()
                .iter()
                .map(|comando| ancho_texto(ui, textos.comando(*comando), fuente_base.clone()))
                .fold(0.0, f32::max)
                + tema::ESP_12;
            ui.visuals_mut().widgets.inactive.bg_fill = tema::CONTROL;
            egui::ScrollArea::vertical()
                .auto_shrink(false)
                .max_height(alto - tema::ESP_72 * 2.0)
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
                .show(ui, |ui| {
                    let mut seccion_actual = None;
                    for comando in Comando::todas() {
                        let seccion = crate::comandos::seccion(*comando);
                        if Some(seccion) != seccion_actual {
                            seccion_actual = Some(seccion);
                            ui.add_space(tema::ESP_8);
                            // Etiqueta de sección con familia siempre registrada:
                            // `set_fonts` solo activa las fuentes nombradas en el
                            // siguiente pass, y este panel se dibuja en el primero.
                            tema::etiqueta(ui, nombre_seccion(seccion, textos));
                        }
                        ui.horizontal(|ui| {
                            ui.allocate_ui_with_layout(
                                egui::vec2(ancho_etiqueta, tema::ALTO_CONTROL),
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| {
                                    ui.label(
                                        RichText::new(textos.comando(*comando))
                                            .font(fuente_base.clone())
                                            .color(tema::TEXTO),
                                    );
                                },
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    let atajo = atajos
                                        .atajo(*comando)
                                        .map(|atajo| atajo.to_string())
                                        .unwrap_or_else(|| textos.sin_atajo.to_owned());
                                    ui.label(
                                        RichText::new(atajo)
                                            .font(tema::fuente(Estilo::Mono))
                                            .color(tema::TEXTO_2),
                                    );
                                },
                            );
                        });
                    }
                });
            let r = ui.button(textos.cancelar);
            if r.has_focus() {
                kit::anillo_foco(ui, &r);
            }
            if r.clicked() {
                estado.abierto = false;
            }
        });
    // Escape o clic en el velo cierran el panel. `should_close` solo consume
    // el Escape si este es el modal de arriba.
    if modal.should_close() {
        estado.abierto = false;
    }
}

fn nombre_seccion(seccion: Seccion, textos: &Textos) -> &'static str {
    match seccion {
        Seccion::Archivo => textos.seccion_archivo,
        Seccion::Importar => textos.seccion_importar,
        Seccion::Edicion => textos.seccion_edicion,
        Seccion::Ver => textos.seccion_ver,
        Seccion::Exportar => textos.seccion_exportar,
        Seccion::Estilos => textos.seccion_estilos,
        Seccion::Ayuda => textos.seccion_ayuda,
    }
}
