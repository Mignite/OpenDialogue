//! Biblioteca global de plantillas: estilos, speakers completos y sets,
//! persistentes fuera de cualquier proyecto. Aplicar una plantilla es siempre
//! copiar (con id local nuevo y `origen` rellenado en el proyecto); esta
//! biblioteca nunca es una referencia viva.
//!
//! El disco lo toca `rod-app` (`biblioteca_io`), que sabe dónde vive el
//! archivo. Aquí solo hay datos y JSON puro, con el mismo patrón tolerante
//! que `ass_presets`: cualquier problema cae a una biblioteca vacía usable,
//! y una versión desconocida se ignora sin romper el arranque.

use serde::{Deserialize, Serialize};

use crate::PresetAss;

/// Versión del esquema de `biblioteca.json`. Sube cuando un campo cambie de
/// significado; los campos nuevos entran con `#[serde(default)]`.
pub const BIBLIOTECA_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Biblioteca {
    pub version: u32,
    #[serde(default)]
    pub plantillas_estilo: Vec<PlantillaEstilo>,
    #[serde(default)]
    pub plantillas_hablante: Vec<PlantillaHablante>,
    #[serde(default)]
    pub sets_hablantes: Vec<SetHablantes>,
}

impl Default for Biblioteca {
    fn default() -> Self {
        Self {
            version: BIBLIOTECA_VERSION,
            plantillas_estilo: Vec::new(),
            plantillas_hablante: Vec::new(),
            sets_hablantes: Vec::new(),
        }
    }
}

/// Una plantilla de estilo: el preset completo más su revisión y fechas.
/// Las fechas van en epoch ms (como `Recovery.escrito` del oráculo).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlantillaEstilo {
    #[serde(flatten)]
    pub preset: PresetAss,
    pub rev: u32,
    #[serde(default)]
    pub creado: f64,
    #[serde(default)]
    pub actualizado: f64,
    #[serde(default)]
    pub ultimo_uso: f64,
}

/// Un speaker completo guardado: nombre, tecla y color sugeridos más su estilo.
///
/// El nombre de la plantilla (`name`) y el nombre sugerido del hablante
/// (`speaker_name`) son espacios distintos a propósito: aplicar la plantilla
/// crea un hablante con nombre propio en el proyecto, y renombrar uno no
/// toca el otro.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlantillaHablante {
    pub id: String,
    pub name: String,
    pub speaker_name: String,
    pub tecla: String,
    pub color: String,
    pub estilo: PresetAss,
    pub rev: u32,
    #[serde(default)]
    pub creado: f64,
    #[serde(default)]
    pub actualizado: f64,
    #[serde(default)]
    pub ultimo_uso: f64,
}

/// Un conjunto de speakers listo para empezar un proyecto (copias al aplicar).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetHablantes {
    pub id: String,
    pub nombre: String,
    pub rev: u32,
    #[serde(default)]
    pub ultimo_uso: f64,
    #[serde(default)]
    pub hablantes: Vec<PlantillaHablante>,
}

/// Lee la biblioteca desde el JSON guardado. `None`, vacío, corrupto o de
/// otra versión caen a la biblioteca vacía: una biblioteca ilegible nunca
/// debe impedir abrir la app (y el archivo en disco no se toca al leer).
/// Dentro de una versión conocida, cada entrada se parsea por separado: una
/// entrada inválida se descarta sin tumbar las demás (patrón `preset_desde_valor`).
pub fn biblioteca_desde_json(texto: Option<&str>) -> Biblioteca {
    let Some(texto) = texto.filter(|texto| !texto.is_empty()) else {
        return Biblioteca::default();
    };
    let Ok(valor) = serde_json::from_str::<serde_json::Value>(texto) else {
        return Biblioteca::default();
    };
    if valor.get("version").and_then(serde_json::Value::as_u64)
        != Some(u64::from(BIBLIOTECA_VERSION))
    {
        return Biblioteca::default();
    }
    fn entradas<T: serde::de::DeserializeOwned>(valor: &serde_json::Value, clave: &str) -> Vec<T> {
        valor
            .get(clave)
            .and_then(serde_json::Value::as_array)
            .map(|entradas| {
                entradas
                    .iter()
                    .filter_map(|entrada| serde_json::from_value(entrada.clone()).ok())
                    .collect()
            })
            .unwrap_or_default()
    }
    Biblioteca {
        version: BIBLIOTECA_VERSION,
        plantillas_estilo: entradas(&valor, "plantillasEstilo"),
        plantillas_hablante: entradas(&valor, "plantillasHablante"),
        sets_hablantes: entradas(&valor, "setsHablantes"),
    }
}

/// ¿Este texto es una biblioteca de otra versión (o ilegible) que no se debe
/// sobrescribir? Sin archivo no hay nada que proteger; con archivo presente
/// e incompatible, la app arranca con la biblioteca vacía y bloquea la
/// escritura hasta que el usuario resuelva (copiar el archivo aparte).
pub fn biblioteca_es_incompatible(texto: Option<&str>) -> bool {
    let Some(texto) = texto.filter(|texto| !texto.is_empty()) else {
        return false;
    };
    match serde_json::from_str::<serde_json::Value>(texto) {
        Ok(valor) => {
            valor.get("version").and_then(serde_json::Value::as_u64)
                != Some(u64::from(BIBLIOTECA_VERSION))
        }
        Err(_) => true,
    }
}

/// Serializa la biblioteca en JSON legible (2 espacios), como el resto de
/// archivos de configuración del oráculo.
pub fn biblioteca_a_json(biblioteca: &Biblioteca) -> Result<String, serde_json::Error> {
    let mut texto = serde_json::to_string_pretty(biblioteca)?;
    texto.push('\n');
    Ok(texto)
}
