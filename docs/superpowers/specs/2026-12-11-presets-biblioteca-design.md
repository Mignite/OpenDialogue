# Presets incrustados + Biblioteca global — diseño

Fecha: 2026-12-11. Estado: propuesta aprobada en conversación, pendiente de plan por slices.

Este documento une dos trabajos revisados en la misma sesión: (1) la revisión UI/UX
del editor egui (barra superior/reproductor, timeline, panel derecho y sistema de
diseño) y (2) el rediseño de estilos como **Presets del proyecto + Biblioteca global**.
Ambos comparten la misma causa raíz: hay sistema de diseño a medias —tokens que los
widgets no usan de forma uniforme— y los estilos viven en un único global referenciado
por id, fuera del proyecto.

## Restricciones no negociables

- Los Styles se mantienen como **pestaña separada**, renombrada a **«Presets»**. No se
  fusionan Speakers y Presets en ninguna fase.
- Cada speaker guarda una **copia** de su estilo **dentro del proyecto** (proyecto
  autocontenido). Referencia a la biblioteca = solo en el momento de copiar, nunca viva.
- Existe una **biblioteca global persistente**, fuera del proyecto. Se puede guardar un
  estilo o un speaker completo, y aplicarlos a proyectos nuevos (copia, no referencia).
- Prioridad: simplificar sobre añadir. Nada de cajas negras: cada pieza se explica en
  dos frases.

## 1. Estado actual verificado

### Persistencia de estilos hoy

| Pieza | Hoy |
|---|---|
| Estilos de usuario | Globales y únicos: `presets_ass.json` en `rutas::carpeta_config()` (`%APPDATA%\RustyOpenDialogue` en Windows, XDG en Linux), mismo archivo que la app Tauri (`crates/app/src/presets_io.rs:17-19`, `crates/app/src/rutas.rs:15-27`) |
| Formato global | `{"presets":[PresetAss camelCase]}`, **sin campo de versión**; parseo manual tolerante (`crates/core/src/ass_presets.rs:25-115`): entrada mala se descarta, archivo roto/ausente → semilla Default |
| Proyecto `.cdp` | `Proyecto { ruta_video, hablantes, captions, playhead }`, sin versión (`crates/core/src/model.rs:7-14`, `proyecto_json.rs:16-26`) |
| Vínculo speaker↔estilo | Solo `hablante.presetId: Option<String>` (`crates/core/src/ass.rs:5-15`). El proyecto **no** es autocontenido: id inexistente en el global → preview y export caen en silencio al preset por defecto (`crates/app/src/preview.rs:21-32`, `project_io.rs:79-92`) |
| Edición en Styles | Escribe el global al instante, sin botón Guardar (`editor_app.rs:987-998,2293-2306`). Editar un preset afecta a todos los proyectos que lo referencian |
| Escritura | Atómica tmp+rename (`escritura::atomica`, p. ej. `presets_io.rs:30-32`, `project_io.rs:237-240`) |
| Versionado previo | Recovery sí versiona (`version: 1`, se descarta otra versión: `core/src/recovery.rs:25-37,88-94`). El `.cdp` evoluciona con campos `#[serde(default)]` (`playhead`, `presetId`). Preferencias sin versión, fallback a fábrica (`preferencias.rs:3-5`) |
| Asignación | Combo en Speakers → `AsignarPreset` → `hablante.preset_id` con paso de historial propio (`ui/paneles/hablantes.rs:258-290`, `editor.rs:227-249`). «Aplicar a líneas» pone el mismo `preset_id` a los hablantes de los captions seleccionados (`editor_app.rs:1365-1397`) |
| Preview | `render_subtitle(preset, texto, escala)` ya es el pipeline único libass (`build_ass` + `rod_subs`), compartido por tarjeta y overlay (`ui/estilos_render.rs:73-108`) |

### Sistema de diseño hoy (resumen de la revisión)

- Sano: paleta/tipografía centralizadas en `ui/tema.rs` (0 hex fuera de ahí), escala
  `ESP_*`, radios 3/4/6/8, alturas 24/28/32/36/40, `Estilo` 11–24 px, test AA de los
  pares principales (`tema.rs:439-465`).
- Roto en la capa de widgets: 4 recetas de botón-icono (`kit::icon_button` 28×28,
  `boton_toolbar` del timeline 28×24, Play 36×36, ventana a medida), 3 formas de
  «crear», activo/hover/foco resueltos a mano por sitio, sin estado `disabled` en el
  sistema, `widget_info` solo en 3 sitios, helpers de `kit.rs` definidos y sin usar
  (`tarjeta`, `campo_color`, `etiqueta_seccion`, `campo_texto`, `toggle`…) mientras las
  vistas reimplementan lo mismo. Fallos de contraste medidos: B/I activo ≈3,23:1
  (`paneles/estilos.rs:412-420`), `TEXTO_3` sobre `SELECCION_FILA` 3,87:1
  (`paneles/subtitulos.rs:309-310`).
- Transporte con atajos falsos: Inicio/Fin y cuadro anuncian un comando y emiten otro,
  y se descartan los atajos remapeados del usuario (`ui/transporte.rs:52,64,74,104,114,116`;
  `ui/editor.rs:147,426`).
- Timeline a 20 min: `Fit all` topado por `ESCALA_MAXIMA = 0.5` s/px
  (`timeline.rs:65`), clips de 2–4 px sin texto ni tooltip, sin overview horizontal,
  marquesina sin pintar.

## 2. Modelo de datos propuesto

### Proyecto `.cdp` (aditivo, compatible hacia atrás)

```rust
pub struct Proyecto {
    pub ruta_video: String,
    pub hablantes: Vec<Hablante>,
    pub captions: Vec<Caption>,
    #[serde(default)] pub playhead: f64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub presets: Vec<PresetAss>,            // copias incrustadas del proyecto
}

pub struct PresetAss { /* campos actuales (ass.rs:18-33) + */ 
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origen: Option<OrigenPlantilla>,
}

pub struct OrigenPlantilla {
    pub plantilla_id: String,        // id en la biblioteca al copiar
    pub nombre_biblioteca: String,   // foto del nombre en ese momento
    pub rev: u32,                    // revisión de biblioteca aplicada
    pub huella: u64,                 // FNV-1a de los campos al copiar (sin crates nuevos)
}
```

- `PresetAss` deriva `Serialize/Deserialize` con `rename_all = "camelCase"`
  (claves resultantes idénticas a las del parser manual actual: `outlineColor`,
  `marginL`… en `ass_presets.rs:64-84`).
- `Hablante` no cambia su forma: `presetId` apunta ahora a una copia **incrustada**.
- Copia por aplicación: aplicar una plantilla crea una entrada propia en
  `proyecto.presets` (id local nuevo, `origen` rellenado) y asigna ese id al speaker.
  Dos speakers con la misma plantilla pueden divergir.
- Sin campo `version` en el `.cdp`, a propósito: el precedente sano del proyecto es
  aditivo (`playhead`, `presetId` con `#[serde(default)]`, `model.rs:6-14`). Un archivo
  viejo abre igual; el test «un proyecto viejo sin preset ni playhead carga»
  (`proyecto_json.rs:87-103`) se extiende con «sin presets incrustados».

### Biblioteca global (`biblioteca.json`, nuevo)

Datos puros en `crates/core/src/biblioteca.rs`; disco en
`crates/app/src/biblioteca_io.rs` siguiendo el patrón de `presets_io.rs`
(ruta en `carpeta_config()`, escritura atómica). Ubicación:
`%APPDATA%\RustyOpenDialogue\biblioteca.json` /
`$XDG_CONFIG_HOME/RustyOpenDialogue/biblioteca.json` — la misma carpeta que
`presets_ass.json`, `preferencias.json` y `recientes.json` (`rutas.rs:15-27`).

```rust
pub struct Biblioteca {
    pub version: u32,                              // 1, comprobado al leer (patrón Recovery)
    pub plantillas_estilo: Vec<PlantillaEstilo>,
    pub plantillas_hablante: Vec<PlantillaHablante>,
    pub sets_hablantes: Vec<SetHablantes>,
}
// PlantillaEstilo:   PresetAss (flatten) + rev, creado, actualizado, ultimo_uso (epoch ms, como Recovery.escrito)
// PlantillaHablante: id, nombre (de la plantilla), rev, fechas,
//                    nombre_hablante, tecla y color sugeridos, estilo: PresetAss (copia)
// SetHablantes:      id, nombre, rev, fechas, hablantes: Vec<snapshot de PlantillaHablante sin rev>
```

- `version != 1` al leer → no se sobrescribe el archivo; biblioteca vacía + aviso.
  Entradas inválidas se descartan (patrón `preset_desde_valor`, `ass_presets.rs:25-62`).
- `ultimo_uso` se actualiza en cada aplicación: alimenta «Recientes» sin archivo extra.

## 3. UI propuesta (sin fusionar pestañas)

| Acción pedida | Propuesta |
|---|---|
| Styles → Presets | Cambia solo el texto (`textos.rs:83,216,346`: «Styles»/«Estilos» → «Presets»). La pestaña lista los **presets incrustados del proyecto**; editar uno marca el proyecto como sucio y entra en autosave/recovery, deja de escribir un global al instante. Proyecto nuevo en blanco nace con una copia Default incrustada (la pestaña nunca queda vacía, como hoy con la semilla) |
| Guardar en biblioteca en un clic | Sin diálogo. En Speakers: «Guardar en biblioteca» crea la plantilla de speaker completo (nombre actual, deduplicado con `nombre_libre`, `ass_presets.rs:167-181`). En Presets: «Guardar en biblioteca» crea la plantilla de estilo. Toast de confirmación; renombrar después, en el selector |
| Aplicar plantilla a un speaker | En Speakers: «Estilo desde biblioteca…» abre el selector de plantillas de estilo → crea copia incrustada propia y la asigna (paso de historial, como el combo actual). El combo de presets del proyecto se mantiene para asignación rápida. «Aplicar a líneas seleccionadas» sigue existiendo, ahora copia la plantilla elegida a los hablantes de la selección |
| Indicador de origen opcional | Preferencia `mostrar_origen` (defecto sí) en `preferencias.json`. Si hay `origen`: fila «Origen: plantilla «Cine» rev 2». Biblioteca con rev mayor → **Actualizar desde biblioteca** (copia campos de estilo; conserva nombre local; actualiza rev/huella; el speaker conserva su nombre). Copia local divergente (huella ≠ campos actuales) → **Sobrescribir plantilla** (escribe campos en la biblioteca, `rev += 1`, `actualizado = ahora`; **no** renombra la plantilla) |
| Proyecto nuevo con set guardado | En el flujo de inicio, tras elegir vídeo: «Empezar con» → En blanco (defecto) / Set de la biblioteca / Speakers sueltos (multiselección). Los speakers entran como copias: ids nuevos, tecla reasignada si colisiona, color y estilo copiados |
| Selector visual con búsqueda y recientes | Componente único `selector_biblioteca(tipo)`: buscador por nombre de plantilla, nombre de speaker y fuente; secciones **Recientes** (`ultimo_uso` desc) y **Todos**; tarjeta = preview + nombre + metadatos. Invocado desde Speakers, desde Presets y desde proyecto nuevo |
| Componente de preview único | Widget `preview_estilo(ui, preset, texto_muestra, alto)` sobre el `render_subtitle` existente (`estilos_render.rs:73-108`), con la caché de texturas por contenido actual (`editor_app.rs:428-430`). Lo usan tarjetas de Presets, selector y plantillas de hablante |
| Nombres independientes | El nombre de la plantilla de biblioteca y el del preset incrustado son espacios distintos: renombrar uno no toca el otro; «Sobrescribir» nunca renombra. Igual para nombre de plantilla de speaker vs nombre del speaker en el proyecto tras aplicar |
| Import/export de biblioteca | Pie del selector + menú Archivo. Exportar = copia del archivo (mismo esquema versionado). Importar = validar `version == 1` (otra versión: rechazar sin tocar lo actual), descartar entradas inválidas, fusionar por id (colisión → id nuevo vía `id_nuevo` + `nombre_libre`, `ass_presets.rs:135-181`) |

Speakers y Presets quedan como pestañas separadas con trabajos separados: Speakers
asigna y guarda hablantes; Presets edita los estilos del proyecto y su origen.

## 4. Sistema de diseño: tokens y helpers (propuesta UI transversal)

Conservar tal cual paleta, escala `ESP_*`, radios (clip 3 / control 4 / superficie 6 /
pill 8, nada más) y `Estilo` de `tema.rs`. Solo se añaden huecos semánticos:

```rust
pub const COLOR_BORDE: Color32 = BORDE;        // hoy el mismo #2E repetido como literal (tema.rs:104)
pub const COLOR_HOVER: Color32 = CONTROL;      // hoy repetido (tema.rs:105)
pub const LOGO_FONDO: Color32 = PANEL;         // hoy repetido (tema.rs:39)
pub const TEXTO_SOBRE_PRIMARIO: Color32 = Color32::WHITE; // literal suelto en kit.rs:269
pub fn texto_disabled() -> Color32 { mezclar(TEXTO_2, FONDO, 0.5) } // reusar mezclar (tema.rs:166)
```

Semántica de estados fijada **una vez** en `tema::estilo()` (hoy solo parcial,
`tema.rs:324-348`): hover = `ELEVADO`; activo/toggle = fondo `SELECCION_FILA` + texto
`TEXTO` + marca `ACENTO` (patrón ya probado 9,17:1 en la fila seleccionada); foco =
anillo `ACENTO` 2 px; disabled = `texto_disabled()`; peligro = `ERROR_TEXTO` como
texto/borde, nunca texto sobre `PELIGRO`. Altura objetivo de todo control: 28 (36 en
primario/Play). Test de contraste ampliado: prohibir `TEXTO_2/3` sobre
`SELECCION_FILA`/`ELEVADO` (hoy fallan: 4,38 y 3,87/4,27); borrar o corregir
`PRIMARIO_HOVER` (sin usos y 4,47:1) y `ACTIVO` (sin usos).

Helpers en `kit.rs`, cada uno con foco y `widget_info` por construcción:

```rust
pub enum VarianteBoton { Primario, Secundario, Fantasma }
pub fn boton(ui, texto, icono: Option<Icono>, v: VarianteBoton) -> Response
pub fn boton_icono(ui, icono, activo, ayuda, atajo: Option<&str>) -> Response
    // unifica icon_button (kit.rs:170), boton_toolbar (timeline), Play (transporte) y volumen
pub fn chip(ui, texto, color_texto, fondo) -> Response        // área de clic ≥24
pub fn campo_linea(ui, valor: &mut String, hint, ancho) -> Response  // TextEdit + anillo siempre
pub fn campo_numerico(ui, valor: &mut f64, sufijo, rango, ancho) -> Response // drag_value + ancho por token
pub fn campo_color(ui, hex: &mut String, etiqueta) -> Response       // swatch ≥24 + hex + picker, único
pub fn menu_boton(ui, tooltip, contenido)                             // los tres "···" con una receta
```

Regla: helper definido en `kit.rs` se cablea o se borra en el mismo slice
(hoy hay definidos sin usar: `tarjeta`, `campo_color`, `etiqueta_seccion`,
`campo_texto`, `toggle`, `chip_hablante`…).

## 5. Refactor de UI priorizado (quick wins primero)

**P0 — XS/S, sin tocar layout:** atajos verdaderos del transporte (y pasar los atajos
del usuario en vez de `por_defecto()`); borrar «Renombrar» no-op de Speakers y la línea
«Sin atajo» de tooltips sin atajo; contraste B/I y metadatos en fila seleccionada;
`widget_info` en `icon_button` y tooltip en ambos `···`; áreas de clic ≥24 px en
swatches/punto/chevron; `"···"` literal Unicode → `Icono::Puntos`; aliases duplicados
de `tema.rs` a referencias constantes.

**P1 — Unificación de widgets (S/M):** `boton_icono` único migrando timeline, Play,
volumen y chip de speaker (incluye el orden de pintado del hover, hoy invertido entre
`icon_button` y `icon_button_en`); estados en `tema::estilo()` con disabled real;
`campo_linea` en todos los `TextEdit`; `campo_numerico` con ancho de token
(`ANCHO_DRAG_TAMANO` existe y no se usa, `tema.rs:99`); pauta única de botón «crear».

**P2 — Timeline legible (M):** `Fit all` que de verdad encaje (encajar por encima del
clamp de zoom manual); overview horizontal; ancho mínimo pintado de clip (3–4 px) +
tooltip hover con tiempo/texto; marquesina pintada; cursores de resize en asas;
identidad de hablante no solo por color (inicial/keycap en barra de fila y clip) y
fuera de la paleta el azul ≈ `ACENTO`; etiquetas S/M/L completas y slider de zoom con
dirección habitual −/+.

**P3 — Datos y biblioteca (M, el núcleo de esta spec):** ver §6.

**P4 — Limpieza continua (S):** borrar helpers/tokens/`ui/iconos.rs` muertos (0
llamadores, verificado por grep); marcos de modal replicados a `tema::panel`
parametrizado; truncado de fila por píxeles y no por 34 caracteres; buscador con
estado «sin resultados» ≠ «sin subtítulos» + contador filtrado; clic en vídeo =
play/pause y placeholder sin frame; «Saved» único (cabecera) y nombre completo de
proyecto recuperable por tooltip.

## 6. Migración (proyecto y biblioteca)

1. **Core**: `PresetAss` serde + `OrigenPlantilla`; `Proyecto.presets` con
   `#[serde(default)]`. Tests: round-trip con presets incrustados y lectura de `.cdp`
   viejos (sin `presets`, sin `presetId`, sin `playhead`).
2. **Disco**: `biblioteca_io.rs` (ruta `archivo_config("biblioteca.json")`, lectura
   tolerante con `version` comprobada, escritura atómica reutilizando `escritura`).
3. **Primera ejecución**: si no existe `biblioteca.json` y sí `presets_ass.json`,
   migrar sus presets a `plantillas_estilo` (ids conservados, `rev` 1, fechas = ahora)
   y escribir la biblioteca. `presets_ass.json` queda intacto para la app Tauri.
4. **Al abrir un `.cdp` viejo** (`presets` vacío): cada `presetId` de hablante se
   resuelve contra la biblioteca (después contra el legado en esa primera migración) y
   se materializa la copia incrustada **conservando el id**, con su `OrigenPlantilla`.
   Id no encontrado en ninguna parte → se deja como hoy (export cae al Default;
   ningún error nuevo). La materialización es en memoria: no ensucia el proyecto por
   el solo hecho de abrirlo; se escribe en el próximo guardado.
5. **Preview/export** leen el mapa desde `proyecto.presets`; desaparece el global
   `state.presets`/`ruta_presets` del editor (`editor_app.rs:421-423,582-584,636-638`)
   y entra `state.biblioteca` cargada al arrancar. El invariante preview = export
   (`build_ass` único) no se toca.
6. **Edición en Presets** pasa a ser edición del proyecto: dirty + recovery
   (Recovery ya envuelve el `Proyecto` completo) en vez de `guardar_presets` global.
   Se mantiene fuera del historial de captions en esta fase (decisión explícita;
   revisable después).
7. **Renombre de pestaña**: textos «Styles»/«Estilos» → «Presets» en ambos idiomas.

**Consecuencia aceptada**: un `.cdp` nuevo pierde round-trip perfecto de estilos con
la app Tauri (ella ignora `presets`/`origen` y resuelve `presetId` contra su global).
La lectura Tauri → Rust queda intacta. Es el coste directo de «proyecto autocontenido».

## 7. Plan por slices (orden propuesto)

| Slice | Contenido | Verificación mínima de cierre |
|---|---|---|
| 1 | Contraste B/I y metadatos + test de tema ampliado; aliases de tema; atajos del transporte | `cargo fmt --check`, `cargo clippy -D warnings`, tests de `tema`, captura |
| 2 | `boton_icono`/`campo_linea`/`menu_boton` + estados en `tema::estilo()`; migración de transporte, toolbar y paneles | tests actuales verdes + revisión de foco/hover en captura |
| 3 | Core: serde de `PresetAss`, `OrigenPlantilla`, `Proyecto.presets`, `biblioteca.rs` (datos + JSON) | tests round-trip y de `.cdp` viejo |
| 4 | `biblioteca_io`, migración primera ejecución, materialización al abrir, preview/export desde incrustados, fuera el global | tests de io con rutas temporales (patrón existente); abrir `.cdp` de fixture y exportar idéntico |
| 5 | Presets: editar incrustados (dirty/recovery), renombre de pestaña, fila de origen (actualizar/sobrescribir), guardar en biblioteca 1 clic (estilo y speaker) | tests de mensajes nuevos; evidencia observable en captura |
| 6 | Selector de biblioteca (preview único, búsqueda, recientes) + aplicar plantilla a speaker/estilo | tests de filtro/recientes; captura del selector |
| 7 | Proyecto nuevo con set / speakers sueltos; import/export de biblioteca | tests de importación con colisiones; round-trip export→import |
| 8 | Timeline legible (§5 P2) y limpieza P4 | tests de vista/timeline; captura a 20 min de fixture |

Cada slice cierra con la evidencia del modo de trabajo del proyecto (build, fmt,
clippy, tests y una verificación observable), y cualquier tropiezo >20 min va a
`BITACORA.md`.

## 8. No-objetivos y decisiones abiertas

- **No-objetivo**: fusionar Speakers y Presets; sincronización en la nube; referencias
  vivas a la biblioteca; reescribir el formato de la app Tauri.
- Abierto pero con propuesta por defecto: edición de presets fuera del historial
  (slice 5 la mantiene fuera; si molesta, entra como paso de historial);
  `mostrar_origen` por defecto visible solo cuando hay divergencia;
  dirección del slider de zoom (derecha = más zoom, convención habitual).
