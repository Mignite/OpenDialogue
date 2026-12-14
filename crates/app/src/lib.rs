pub mod biblioteca_io;
pub mod comandos;
pub mod dialogos;
pub mod editor;
pub mod editor_app;
pub mod escritura;
pub mod inicio;
pub mod menu;
pub mod preferencias;
pub mod presets_edicion;
pub mod presets_io;
pub mod preview;
pub mod project_io;
pub mod recientes;
pub mod recovery_io;
pub mod rutas;
pub mod tarea;
pub mod textos;
pub mod thumbnail;
pub mod timeline;
pub mod ui;
pub mod video;

/// Identificador de la ventana. En Wayland es el `app_id` que usa el
/// compositor para asociar el icono y agrupar la ventana en la barra.
pub const ID_APLICACION: &str = "com.migue.opendialogue";

/// PNG del logotipo del producto (el SVG con el círculo de fondo), tal como
/// lo necesitan Windows y Wayland para el icono de la ventana. Se embute para
/// que el binario no dependa de archivos junto al ejecutable.
pub fn icono_ventana() -> egui::IconData {
    eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png"))
        .expect("el PNG del icono está embebido y es válido")
}

/// Opciones de la ventana nativa. Windows toma el icono de aquí; Wayland usa
/// además el `app_id` para asociar icono y agrupar la ventana en el dock.
pub fn opciones_ventana() -> eframe::NativeOptions {
    eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1600.0, 900.0])
            .with_decorations(false)
            .with_icon(icono_ventana())
            .with_app_id(ID_APLICACION),
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::{ID_APLICACION, icono_ventana, opciones_ventana};

    #[test]
    fn la_ventana_lleva_icono_y_app_id() {
        let opciones = opciones_ventana();
        assert!(
            opciones.viewport.icon.is_some(),
            "sin icono no hay imagen en la barra de tareas"
        );
        assert_eq!(opciones.viewport.app_id.as_deref(), Some(ID_APLICACION));
    }

    #[test]
    fn el_icono_del_sistema_es_cuadrado_y_opaco_donde_toca() {
        let icono = icono_ventana();
        assert!(!icono.is_empty());
        assert_eq!(icono.width, icono.height);
        assert_eq!(icono.rgba.len(), (icono.width * icono.height * 4) as usize);
        assert!(icono.rgba.as_chunks::<4>().0.iter().any(|px| px[3] == 255));
    }
}
