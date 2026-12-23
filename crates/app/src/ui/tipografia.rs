//! Fuentes embebidas (Inter y JetBrains Mono) y familias nombradas.
//!
//! Se instalan antes de cualquier pintado: pedir `FontFamily::Name` sin
//! registrar la familia hace que epaint entre en pánito al dibujar el primer
//! texto. El mono queda reservado a cifras, atajos y códigos de tecla.

const INTER_REGULAR: &[u8] = include_bytes!("../../assets/fonts/Inter-Regular.ttf");
const INTER_MEDIUM: &[u8] = include_bytes!("../../assets/fonts/Inter-Medium.ttf");
const INTER_SEMIBOLD: &[u8] = include_bytes!("../../assets/fonts/Inter-SemiBold.ttf");
const MONO_REGULAR: &[u8] = include_bytes!("../../assets/fonts/JetBrainsMono-Regular.ttf");
const MONO_MEDIUM: &[u8] = include_bytes!("../../assets/fonts/JetBrainsMono-Medium.ttf");

/// Pesos disponibles en la interfaz.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Peso {
    Regular,
    Medium,
    SemiBold,
    Mono,
}

/// Familia de egui correspondiente a cada peso.
pub fn familia(peso: Peso) -> egui::FontFamily {
    match peso {
        Peso::Regular => egui::FontFamily::Proportional,
        Peso::Medium => egui::FontFamily::Name("inter-medium".into()),
        Peso::SemiBold => egui::FontFamily::Name("inter-semibold".into()),
        Peso::Mono => egui::FontFamily::Monospace,
    }
}

/// Registra las cinco fuentes en el contexto. Llamar una sola vez al arrancar.
pub fn instalar(ctx: &egui::Context) {
    let mut defs = egui::FontDefinitions::default();

    defs.font_data.insert(
        "inter-regular".into(),
        egui::FontData::from_static(INTER_REGULAR).into(),
    );
    defs.font_data.insert(
        "inter-medium".into(),
        egui::FontData::from_static(INTER_MEDIUM).into(),
    );
    defs.font_data.insert(
        "inter-semibold".into(),
        egui::FontData::from_static(INTER_SEMIBOLD).into(),
    );
    defs.font_data.insert(
        "jetbrains-mono-regular".into(),
        egui::FontData::from_static(MONO_REGULAR).into(),
    );
    defs.font_data.insert(
        "jetbrains-mono-medium".into(),
        egui::FontData::from_static(MONO_MEDIUM).into(),
    );

    // Inter manda en Proportional; NotoEmoji se conserva como reserva para no
    // dejar tofu en nombres de hablante que incluyan emoji.
    if let Some(fuentes) = defs.families.get_mut(&egui::FontFamily::Proportional) {
        fuentes.insert(0, "inter-regular".into());
    }
    defs.families.insert(
        egui::FontFamily::Name("inter-medium".into()),
        vec!["inter-medium".into(), "inter-regular".into()],
    );
    defs.families.insert(
        egui::FontFamily::Name("inter-semibold".into()),
        vec!["inter-semibold".into(), "inter-regular".into()],
    );
    defs.families.insert(
        egui::FontFamily::Monospace,
        vec![
            "jetbrains-mono-regular".into(),
            "jetbrains-mono-medium".into(),
        ],
    );

    // Phosphor entra como reserva de Proportional en el índice 1: los glifos
    // se pintan con cualquier texto sin familia explícita.
    egui_phosphor::add_to_fonts(&mut defs, egui_phosphor::Variant::Regular);
    ctx.set_fonts(defs);
}

/// Base de fuentes del sistema, cargada una sola vez.
fn base_del_sistema() -> &'static fontdb::Database {
    static BASE: std::sync::OnceLock<fontdb::Database> = std::sync::OnceLock::new();
    BASE.get_or_init(|| {
        let mut base = fontdb::Database::new();
        base.load_system_fonts();
        base
    })
}

/// ¿La familia está instalada en el sistema?
pub fn fuente_disponible(nombre: &str) -> bool {
    if nombre.is_empty() || nombre.eq_ignore_ascii_case("arial") {
        return true; // libass la resuelve siempre como fuente por defecto.
    }
    base_del_sistema()
        .query(&fontdb::Query {
            families: &[fontdb::Family::Name(nombre)],
            ..Default::default()
        })
        .is_some()
}

/// ¿La familia instalada tiene cara bold/italic?
pub fn variante_disponible(nombre: &str, negrita: bool) -> bool {
    if !fuente_disponible(nombre) {
        return false;
    }
    let mut consulta = fontdb::Query {
        families: &[fontdb::Family::Name(nombre)],
        ..Default::default()
    };
    if negrita {
        consulta.weight = fontdb::Weight::BOLD;
    } else {
        consulta.style = fontdb::Style::Italic;
    }
    base_del_sistema().query(&consulta).is_some()
}

/// Nombres de familia instalados en el sistema, ordenados y sin duplicados.
pub fn fuentes_del_sistema() -> Vec<String> {
    let base = base_del_sistema();
    let mut nombres: Vec<String> = base
        .faces()
        .flat_map(|face| face.families.iter().map(|(nombre, _)| nombre.clone()))
        .collect();
    nombres.sort();
    nombres.dedup();
    nombres
}

/// Id del conjunto de familias ya registradas en un `egui::Context`.
const ID_REGISTRADAS: &str = "rod.fuentes-registradas";

/// Registra en egui las familias visibles del panel, una sola vez por lote.
///
/// El registro vive en los datos del `Context`, no en un estático global:
/// un segundo contexto (tests, otra ventana) empieza vacío en vez de creer
/// que ya tiene fuentes que nunca recibió. Una familia que no se pudo cargar
/// no se marca: el siguiente intento la vuelve a probar.
pub fn registrar_fuentes(ctx: &egui::Context, nombres: &[String]) {
    let registradas: std::collections::HashSet<String> = ctx
        .data(|datos| datos.get_temp(egui::Id::new(ID_REGISTRADAS)))
        .unwrap_or_default();
    let mut defs = ctx.fonts(|fuentes| fuentes.definitions().clone());
    let mut nuevas = Vec::new();
    for nombre in nombres {
        if nombre.is_empty() || registradas.contains(nombre) || nuevas.contains(nombre) {
            continue;
        }
        let Some(id) = base_del_sistema().query(&fontdb::Query {
            families: &[fontdb::Family::Name(nombre)],
            ..Default::default()
        }) else {
            continue;
        };
        let Some(fuente) = base_del_sistema().face(id) else {
            continue;
        };
        let fontdb::Source::File(ruta) = &fuente.source else {
            continue;
        };
        let Ok(bytes) = std::fs::read(ruta) else {
            continue;
        };
        let clave = format!("preset-{}", nombre);
        defs.font_data
            .insert(clave.clone(), egui::FontData::from_owned(bytes).into());
        defs.families.insert(
            egui::FontFamily::Name(nombre.clone().into()),
            vec![clave, "inter-regular".into(), "phosphor".into()],
        );
        nuevas.push(nombre.clone());
    }
    if nuevas.is_empty() {
        return;
    }
    ctx.set_fonts(defs);
    // Se marca después del `set_fonts`: lo que falló antes no queda como
    // hecho y se reintenta en la siguiente llamada.
    ctx.data_mut(|datos| {
        let mut vistas: std::collections::HashSet<String> = datos
            .get_temp(egui::Id::new(ID_REGISTRADAS))
            .unwrap_or_default();
        vistas.extend(nuevas);
        datos.insert_temp(egui::Id::new(ID_REGISTRADAS), vistas);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn las_familias_nombradas_se_registran_y_miden_distinto() {
        let ctx = egui::Context::default();
        instalar(&ctx);
        // epaint solo crea el Fonts view después del primer `run`.
        let _ = ctx.run(Default::default(), |_| {});
        let medir = |peso| {
            ctx.fonts_mut(|f| {
                f.layout_no_wrap(
                    "Hablante".into(),
                    egui::FontId::new(13.0, familia(peso)),
                    egui::Color32::WHITE,
                )
                .size()
                .x
            })
        };
        assert!(medir(Peso::Regular) > 0.0);
        assert_ne!(
            medir(Peso::Medium),
            medir(Peso::Regular),
            "Medium no se cargó"
        );
        assert_ne!(
            medir(Peso::Mono),
            medir(Peso::Regular),
            "la mono no se cargó"
        );
        let _ = medir(Peso::SemiBold);
    }

    #[test]
    fn una_familia_que_no_carga_no_se_marca_y_se_puede_reintentar() {
        let ctx = egui::Context::default();
        instalar(&ctx);
        let _ = ctx.run(Default::default(), |_| {});
        let fantasma = "FamiliaQueNoExiste-1234".to_owned();
        registrar_fuentes(&ctx, std::slice::from_ref(&fantasma));
        let registradas: std::collections::HashSet<String> = ctx
            .data(|datos| datos.get_temp(egui::Id::new(ID_REGISTRADAS)))
            .unwrap_or_default();
        assert!(
            !registradas.contains(&fantasma),
            "una familia que no se cargó quedó marcada y no se reintenta"
        );
        // El registro es por contexto: otro contexto no hereda nada.
        let otro = egui::Context::default();
        instalar(&otro);
        let _ = otro.run(Default::default(), |_| {});
        let en_otro: std::collections::HashSet<String> = otro
            .data(|datos| datos.get_temp(egui::Id::new(ID_REGISTRADAS)))
            .unwrap_or_default();
        assert!(en_otro.is_empty());
    }
}
