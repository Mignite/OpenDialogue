# Rediseño UI + Presets/Biblioteca Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [x]`) syntax for tracking.

**Goal:** Portar el mockup aprobado (`docs/mockups/mockup-r4.html`) a egui: rediseño por frecuencia de uso, pestaña «Presets» separada de Speakers con estilos copiados dentro del proyecto, y biblioteca global de plantillas por copia.

**Architecture:** Primero tokens/estados y helpers de widgets (sin cambiar datos), después el modelo (`Proyecto.presets` incrustados + `OrigenPlantilla`) y la migración de persistencia (materializar copias al abrir `.cdp` viejos), y por último las pantallas (Presets sobre incrustados, selector de biblioteca, timeline). Cada slice compila y pasa tests antes de seguir; egui no se tocó durante el diseño.

**Tech Stack:** Rust, egui 0.33 + eframe 0.33, serde/serde_json, `rod-core` (datos puros) + `rod-app` (disco/UI). Sin crates nuevas.

**Spec:** `docs/superpowers/specs/2026-12-11-presets-biblioteca-design.md` (decisiones R3/R4 del mockup en `docs/mockups/CHANGELOG.md` prevalecen donde esta spec quedó grande: sin diálogo de nuevo proyecto de tres orígenes, sin mapeo de AutoSubs; imports directos como hoy en egui).

## Global Constraints

- Styles es pestaña separada renombrada «Presets». Speakers y Presets NO se fusionan.
- Cada speaker guarda una COPIA de su estilo dentro del proyecto; biblioteca global fuera del proyecto; aplicar = copiar, nunca referenciar.
- El acceso sigue a la frecuencia de uso; simplificar sobre añadir.
- Sin diálogo de nuevo proyecto de tres orígenes: arrancar como egui hoy (vídeo → proyecto en blanco); speaker nuevo o sin estilo usa el preset Default.
- Solo radios 4/6 px, bordes de 1 px, colores planos de `tema.rs`, tamaños en múltiplos de 4, máximo 4 tamaños de texto (11/12/14/20), un único acento `#3b8eff`.
- Todo componente nuevo como helper reutilizable en `kit.rs` (boton, boton_icono, chip, campo, menu) con nombre accesible (`widget_info`) — en acciones repetidas por speaker, el nombre accesible incluye al hablante.
- Paquetes: nunca `core`; `rod-core` datos/JSON puro, `rod-app` disco/UI. Nada de `unsafe` nuevo ni macros.
- Cierre por slice: `cargo fmt --check`, `cargo clippy -p rod-core -p rod-app -- -D warnings` (o workspace si aplica), `cargo test -p rod-core -p rod-app`, y una verificación observable.

## Review Focus

- Abrir un `.cdp` viejo con `presetId` que ya no existe en ningún global: debe exportar con Default sin error y sin ensuciar el proyecto solo por abrirlo.
- Editar un preset incrustado usado por varios speakers: cambia solo este proyecto; la biblioteca y otros proyectos no se enteran.
- «Sobrescribir plantilla» sobre una plantilla aplicada luego en otro proyecto: el otro proyecto conserva su copia (rev vieja) intacta.
- Asignar con teclas 1–5 con el filtro «sin asignar» activo: el avance cae en la siguiente línea *visible*, nunca en una oculta (bug B2 de R3).
- Scroll de la lista de subtítulos tras asignar/navegar/renderizar: se conserva y la línea activa queda visible (bug B1 de R3).
- Importar `biblioteca.json` de otra versión: no se sobrescribe el archivo actual y las entradas inválidas se descartan sin romper el arranque.

---

### Task 1: Tokens y estados del tema (slice A)

**Files:**
- Modify: `crates/app/src/ui/tema.rs` (alias `COLOR_BORDE=BORDE`, `COLOR_HOVER=CONTROL`, `LOGO_FONDO=PANEL`; `PRIMARIO_HOVER` a `#2B6BDD`; retirar `ACTIVO` sin usos; `pub fn texto_disabled()`)
- Test: `crates/app/src/ui/tema.rs` (tests de contraste existentes)

**Interfaces:**
- Consumes: `mezclar(a, b, t)` existente (`tema.rs:166`)
- Produces: `tema::texto_disabled() -> Color32`, constantes alias con los mismos valores actuales

- [x] **Step 1: Ampliar el test `todo_texto_cumple_aa`** con los pares que hoy quedan fuera: `(TEXTO_2, ELEVADO)`, `(WHITE, PRIMARIO)`, `(WHITE, PRIMARIO_HOVER)` con el valor nuevo; debe fallar antes del cambio de `PRIMARIO_HOVER` (4,47:1).
- [x] **Step 2: Run** `cargo test -p rod-app tema` — Expected: FAIL en el par `PRIMARIO_HOVER`.
- [x] **Step 3: Implementar** alias como referencias (`pub const COLOR_BORDE: Color32 = BORDE;` etc.), `PRIMARIO_HOVER = #2B6BDD`, borrar `ACTIVO` (verificar antes con grep que tiene 0 usos), añadir `texto_disabled()`.
- [x] **Step 4: Run** `cargo test -p rod-app tema` + `cargo fmt --check` — Expected: PASS.
- [x] **Step 5: Commit** `refactor(tema): alias sin duplicar literales y hover primario AA`

### Task 2: `icon_button` canónico (slice A)

**Files:**
- Modify: `crates/app/src/ui/kit.rs:170-251` (`icon_button`, `icon_button_en`)
- Test: tests de UI existentes en `crates/app/src/ui/` (harness egui sin ventana)

**Interfaces:**
- Produces: `icon_button(ui, icono, activo, tooltip, atajo) -> Response` con `widget_info(label=tooltip)`; hover solo de `Visuals` (sin pintado manual posterior que tapa el glifo)

- [x] **Step 1:** Localizar el pintado manual de hover posterior a la creación del botón (`kit.rs:193-199`) y confirmar por lectura de egui 0.33 que `fill=TRANSPARENT` deja pintar el estado hovered del tema.
- [x] **Step 2: Implementar:** retirar el pintado manual, añadir `respuesta.widget_info(|| WidgetInfo::labeled(Button, true, tooltip))` en ambas variantes.
- [x] **Step 3: Run** `cargo test -p rod-app` + clippy del paquete — Expected: PASS.
- [x] **Step 4: Commit** `fix(ui): boton de icono con nombre accesible y hover del tema`

### Task 3: Activo B/I legible y no-disponible distinguible (slice A)

**Files:**
- Modify: `crates/app/src/ui/paneles/estilos.rs:406-432`
- Test: existente de panel (si hay harness de captura) o verificación manual con captura

**Interfaces:**
- Consumes: patrón fila seleccionada (`paneles/subtitulos.rs:246-254`): fondo `SELECCION_FILA` + `TEXTO`

- [x] **Step 1: Implementar:** activo = relleno `SELECCION_FILA` y texto `TEXTO` (sustituye fondo `ACENTO` ≈3,23:1); no disponible = texto `TEXTO_3` + tooltip existente `variante_no_disponible`.
- [x] **Step 2: Run** tests del paquete + captura del panel — Expected: B activo legible sobre el fondo del botón.
- [x] **Step 3: Commit** `fix(estilos): toggle B/I con contraste AA y estado no disponible visible`

### Task 4: Renombrar Styles→Presets y limpiar el menú de Speakers (slice A)

**Files:**
- Modify: `crates/app/src/textos.rs` (`tab_estilos`, `seccion_estilos`, etiquetas de comandos en ES/EN), `crates/app/src/ui/paneles/hablantes.rs:209-229`
- Test: grep de restos + tests de textos existentes

**Interfaces:**
- Produces: textos visibles «Presets» en ambos idiomas; los nombres internos (`estilos.rs`, `seccion_estilos`) no cambian en este slice

- [x] **Step 1: Implementar:** `tab_estilos`/`seccion_estilos` a `Presets` (ES) y `Presets` (EN); etiquetas de `Comando::Estilos`/`PanelEstilos` a «Presets»/«Presets panel» según idioma.
- [x] **Step 2: Implementar:** menú `···` de Speakers con glifo `Icono::Puntos` vía `kit::glifo` (sustituye el literal Unicode de `hablantes.rs:212`), tooltip, y **eliminar el ítem «Renombrar»** que solo cerraba el menú (el nombre ya es editable en la tarjeta).
- [x] **Step 3: Run** `cargo test -p rod-app` + `rg "Styles|Estilos" crates/app/src/textos.rs` — Expected: solo quedan nombres internos, ningún texto visible viejo.
- [x] **Step 4: Commit** `refactor(ui): pestana Presets y menu de hablante sin item sin efecto`

### Task 5: Toolbar del timeline igualada a 28 px (slice A)

**Files:**
- Modify: `crates/app/src/ui/timeline.rs:49-94` (`boton_toolbar`)
- Test: tests de timeline existentes

**Interfaces:**
- Consumes: `tema::ALTO_CONTROL` (28), `tema::SELECCION_FILA`

- [x] **Step 1: Implementar:** altura `ALTO_CHIP`(24) → `ALTO_CONTROL`(28); activo = fondo `SELECCION_FILA` (sustituye `mezclar(CONTROL, ACENTO, 0.2)`).
- [x] **Step 2: Run** `cargo test -p rod-app` — Expected: PASS.
- [x] **Step 3: Commit** `refactor(timeline): botones de toolbar a 28 px y activo legible`

### Task 6: Helpers `boton`/`campo`/`menu` y migración de sitios (slice B)

**Files:**
- Modify: `crates/app/src/ui/kit.rs` (nuevos `boton`, `campo_linea`, `menu_boton`), `ui/transporte.rs` (Play con anillo de foco), `ui/timeline.rs` (iconos de toolbar → `icon_button`), `ui/paneles/subtitulos.rs` e `hablantes.rs` (anillo en `TextEdit`)
- Test: tests de UI existentes + captura de transporte/timeline

**Interfaces:**
- Produces: `kit::boton(ui, texto, icono: Option<Icono>, variante)`, `kit::campo_linea(ui, valor, hint, ancho)`, `kit::menu_boton(ui, tooltip, contenido)`; todos con foco y `widget_info`

- [x] **Step 1:** Añadir los tres helpers reutilizando `boton_primario`/`boton_secundario`/`icon_button` actuales (absorber, no duplicar).
- [x] **Step 2:** Migrar Play (anillo de foco que hoy falta), iconos de la toolbar del timeline y los `TextEdit` sin anillo (buscador, nombre de hablante).
- [x] **Step 3: Run** tests + clippy + captura — Expected: foco visible en todos los campos migrados.
- [x] **Step 4: Commit** `refactor(ui): helpers boton/campo/menu y foco uniforme`

### Task 7: Modelo de datos — presets incrustados y biblioteca (slice C, `rod-core`)

**Files:**
- Create: `crates/core/src/biblioteca.rs` (`Biblioteca`, `PlantillaEstilo`, `PlantillaHablante`, `SetHablantes`, `OrigenPlantilla`, JSON con `version`)
- Modify: `crates/core/src/ass.rs` (`PresetAss` serde camelCase + `origen`, `hash_estilo`), `crates/core/src/model.rs` (`Proyecto.presets` con `#[serde(default)]`), `crates/core/src/lib.rs` (exports)
- Test: `crates/core/src/proyecto_json.rs`, `crates/core/src/biblioteca.rs` (nuevos)

**Interfaces:**
- Produces: `rod_core::Biblioteca { version, plantillas_estilo, plantillas_hablante, sets_hablantes }`, `biblioteca_desde_json(Option<&str>) -> Biblioteca` (versión desconocida → vacía, sin romper), `biblioteca_a_json(&Biblioteca) -> String`, `OrigenPlantilla { plantilla_id, nombre_biblioteca, rev, huella }`, `hash_estilo(&PresetAss) -> u64`

- [ ] **Step 1: Test que falla:** round-trip de `.cdp` con presets incrustados y lectura de `.cdp` sin `presets` ni `presetId` (fixture viejo de `proyecto_json.rs:87-103` extendida).
- [ ] **Step 2: Run** `cargo test -p rod-core proyecto` — Expected: FAIL (campos inexistentes).
- [ ] **Step 3: Implementar** serde en `PresetAss` (mismas claves camelCase que `ass_presets.rs`), `origen` con `default + skip_serializing_if`, `Proyecto.presets` aditivo, y `biblioteca.rs` con el patrón tolerante de `ass_presets.rs`.
- [ ] **Step 4: Run** `cargo test -p rod-core` — Expected: PASS, incluido el archivo viejo.
- [ ] **Step 5: Commit** `feat(core): presets incrustados en el proyecto y tipos de biblioteca`

### Task 8: Persistencia y migración (slice D, `rod-app`)

**Files:**
- Create: `crates/app/src/biblioteca_io.rs` (`ruta()`, `leer()`, `escribir()` atómico, espejo de `presets_io.rs`)
- Modify: `crates/app/src/project_io.rs` (export/preview desde `proyecto.presets`), `crates/app/src/preview.rs`, `crates/app/src/editor_app.rs` (fuera `state.presets` global; entra `state.biblioteca`; materializar copias al abrir), `crates/app/src/lib.rs`

**Interfaces:**
- Consumes: tipos de Task 7; `escritura::atomica` existente
- Produces: `biblioteca_io::ruta() -> PathBuf` = `archivo_config("biblioteca.json")`; al abrir proyecto, `presetId` resuelto contra biblioteca (o legado `presets_ass.json` en la primera migración) se materializa como copia incrustada conservando id y `origen`

- [ ] **Step 1: Test que falla:** abrir `.cdp` viejo con `presetId` presente solo en el global → el proyecto en memoria tiene la copia incrustada y exporta igual que antes.
- [ ] **Step 2: Implementar** migración primera ejecución (`presets_ass.json` → plantillas, archivo intacto para la app Tauri), materialización al abrir sin ensuciar el proyecto, y preview/export leyendo `proyecto.presets` con fallback Default para ids colgantes.
- [ ] **Step 3: Run** `cargo test -p rod-app -p rod-core` — Expected: PASS, export idéntico en el fixture.
- [ ] **Step 4: Commit** `feat(app): biblioteca global y materializacion de estilos al abrir`

### Task 9: Pantallas Presets/Speakers sobre incrustados (slice E)

**Files:**
- Modify: `crates/app/src/ui/paneles/estilos.rs` (edita `proyecto.presets`, marca sucio; fila de origen con Actualizar/Sobrescribir+confirmación; «Guardar preset en biblioteca»), `crates/app/src/ui/paneles/hablantes.rs` («+ Añadir speaker» en blanco/desde biblioteca, eliminar con confirmación si tiene líneas, tecla editable validada, mute/solo en menú `···`), `crates/app/src/ui/kit.rs` (`campo_color` único, `etiqueta_seccion` única)

**Interfaces:**
- Consumes: `state.biblioteca`, `OrigenPlantilla`/`hash_estilo` (Task 7), helpers de Task 6

- [ ] **Step 1:** Presets edita incrustados (dirty + recovery, fuera del historial de captions); origen divergente muestra Actualizar (campos, conserva nombre local) y Sobrescribir… con confirmación y toast Deshacer.
- [ ] **Step 2:** Speakers con alta/baja/tecla del mockup R3; acciones repetidas con nombre accesible que incluye al hablante.
- [ ] **Step 3: Run** tests + captura de ambas pestañas — Expected: editar un preset no toca la biblioteca ni otros proyectos.
- [ ] **Step 4: Commit** `feat(ui): presets del proyecto editables y speakers gestionables`

### Task 10: Selector de biblioteca y preview único (slice F)

**Files:**
- Create: `crates/app/src/ui/paneles/biblioteca.rs` (modal con tabs Estilos/Hablantes/Sets, búsqueda, Recientes por `ultimo_uso`, renombrar/eliminar plantilla)
- Modify: `crates/app/src/ui/estilos_render.rs` (widget `preview_estilo` reutilizable), `crates/app/src/menu.rs` (`Biblioteca ▸ Importar/Exportar`, con validación de versión y fusión por id)

**Interfaces:**
- Produces: `preview_estilo(ui, preset, texto_muestra, alto)` usado en tarjetas y selector; aplicar = copia con id local nuevo y `origen` rellenado

- [ ] **Step 1:** Extraer `preview_estilo` desde `render_subtitle` sin cambiar el pipeline libass (invariante preview = export).
- [ ] **Step 2:** Modal de biblioteca (renombrar inline, eliminar con Deshacer; eliminar nunca toca copias en proyectos) e import/export con `version` comprobada.
- [ ] **Step 3: Run** tests + captura del selector — Expected: aplicar una plantilla crea la copia y el toast lo confirma.
- [ ] **Step 4: Commit** `feat(ui): selector de biblioteca global con preview unico`

### Task 11: Timeline legible y navegación única (slice G)

**Files:**
- Modify: `crates/app/src/ui/timeline.rs` (ancho mínimo pintado de clip 3–4 px, tooltip hover con tiempo+texto, marquesina pintada, cursores de resize, `Fit all` por encima del clamp, minimapa con ventana), `crates/app/src/timeline.rs` (`encajar` sin tope para encajar), menú «Vista» (S/M/L + ocultar vacías fuera de la toolbar)

**Interfaces:**
- Consumes: `Vista { inicio, escala }` existente (`timeline.rs`)

- [ ] **Step 1:** Zoom con ventana visible (`inicio..inicio+ancho`) y minimapa que la refleja; `Fit all` encaja de verdad en vídeos de 20 min.
- [ ] **Step 2:** Clip con mínimo pintado y tooltip; marquesina visible al arrastrar; cursor de resize en asas.
- [ ] **Step 3: Run** tests de timeline + captura a duración larga — Expected: clips legibles y navegación sin `fit` imposible.
- [ ] **Step 4: Commit** `feat(timeline): navegacion unica y clips legibles a 20 min`

### Task 12: Scroll/asignación (fixes R3) y verificación previa a exportar (slice G)

**Files:**
- Modify: `crates/app/src/ui/paneles/subtitulos.rs` (conservar `scrollTop`, activa visible tras asignar/navegar), `crates/app/src/editor.rs` (`asignar_speaker` avanzando a la siguiente línea *visible* según filtro), `crates/app/src/ui/transporte.rs` (barra de verificación + resumen previo en Export)

**Interfaces:**
- Consumes: filtros de la lista (`visibleLines` equivalente en Rust)

- [ ] **Step 1:** El avance tras asignar usa la lista filtrada actual; el scroll se restaura tras re-renderizar y la activa se hace visible sin saltos.
- [ ] **Step 2:** Resumen previo a exportar (sin hablante/vacías/solapes/CPS) con salto a la línea; Export lo muestra siempre antes de exportar.
- [ ] **Step 3: Run** tests + captura — Expected: asignar 40 líneas con 1–5 sin perder de vista la activa.
- [ ] **Step 4: Commit** `feat(ui): asignacion masiva sin perder el scroll y verificacion previa`

---

## Self-review

- **Cobertura:** tokens/estados (T1–T2), contraste B/I (T3), renombre Presets (T4), toolbar (T5), helpers (T6), modelo+versionado (T7–T8), pantallas (T9–T10), timeline (T11) y scroll/verificación (T12) cubren las secciones 1–7 de la spec y los hallazgos R1–R3 del mockup. Queda fuera a propósito: diálogo de nuevo proyecto de tres orígenes (decisión R4: arrancar como egui hoy) y mapeo de AutoSubs (import directo con speakers del fichero y Default).
- **Proporción:** 12 tareas para ~7 archivos nuevos/modificados de fondo; ningún cuerpo de código se transcribe en el plan más allá de firmas y valores de la spec.
- **Tipos:** `OrigenPlantilla { plantilla_id, nombre_biblioteca, rev, huella }`, `hash_estilo(&PresetAss) -> u64`, `Biblioteca { version, plantillas_estilo, plantillas_hablante, sets_hablantes }` se usan igual en T7–T10.
