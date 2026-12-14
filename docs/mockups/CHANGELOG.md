# CHANGELOG del ciclo de mockup (prototipo interactivo)

## Ronda 1 — sobre `mockup-r1.html` (probador ciego vía Playwright/Edge)
- Entorno: la 1ª sub-sesión del probador no tenía namespace `browser` (0 tareas posibles) → descartado como hallazgo de entorno; se relanzó vía Playwright/Edge.
- H1 (T7, 5 clics vs mín. 2): dividir solo por clip del timeline o Edit→«en el playhead» → **aplicado en R2**: menú contextual también en la fila y acción «Dividir por la mitad».
- H2 (T3): sin salto de teclado desde los campos de tiempo (foco atrapado) → **aplicado en R2**: Enter/↓ confirma y salta a la siguiente línea, foco al texto; Esc revierte.
- H3 (T4+T5, repetido ×2): ambigüedad estilo/biblioteca y etiquetas truncadas → **aplicado en R2**: «Estilo desde biblioteca» / «Guardar speaker» / «Guardar preset en biblioteca», opciones de estilo con fuente·tamaño, nombres de estilo distintos del hablante, toast de alcance al cambiar estilo.
- H4 (T9): dos botones «Importar» seguidos → **aplicado en R2**: el primero pasa a «Continuar: mapear hablantes…».
- H5 (T8): el diálogo de importar enseñaba la tarjeta «Solo vídeo» → **aplicado en R2**: en modo importar solo se muestran SRT/AutoSubs.
- Descartado: T1 «clic extra» sobre la opción ya marcada (contar la apertura; sin bloqueo). Descartado: T6 contar el Cancelar como uso (leer el resumen = 1 clic).
- Verificación propia R1: T1–T9 ejecutadas con navegador; corregidos ↑↓ en el editor inline y el estilo de los chips de verificación.

## Ronda 2 — sobre `mockup-r2.html` (probador ciego vía Playwright/Edge)
- Resultado: 9/9 completadas; clics = mínimo en T1–T5 y T7–T9; T6 2 vs 1 (abrir + Cancelar).
- Criterio de parada cumplido: ninguna bloqueada y ninguna por encima del doble de clics mínimos → **fin del ciclo en R2, sin R3** (los hallazgos de abajo no bloquean y no duplican clics).
- H1 (T8+T9): importar reutiliza cabecera «EMPEZAR CON»/campo de vídeo y el botón primario cambia de nombre sin aviso (en T9 esperó 30 s un «Importar» inexistente) → **no implementado en mockup**; queda como propuesta para el port (diálogo de import propio).
- H2 (T4+T5): botones repetidos por speaker («Guardar speaker», «Estilo desde biblioteca») sin el nombre del hablante en el nombre accesible → **no implementado en mockup**; recogido en el inventario final como requisito de `widget_info`.
- H3 (T7): dividir solo se descubre por clic derecho y el menú sale recortado junto al borde → **no implementado**; propuesta: botón «Dividir» visible en la barra de la línea activa y clamp de menús al viewport.
- Descartado: T3 «sin botón de siguiente línea» (↓ funciona y total = mínimo). Descartado: T6 «chips vs resumen» (1 clic real hasta el resumen; sin bloqueo).

## Propuestas no implementadas (fuera del mockup, para el port a egui)
- Diálogo de importación propio, separado del de «Nuevo proyecto» (título, sin campo de vídeo, primario estable «Importar») — hallazgo H1/R2.
- Nombres accesibles con el hablante incluido en toda acción repetida por speaker (`widget_info`) — H2/R2; el tooltip/texto en pantalla no basta.
- Botón visible «Dividir» en la barra de la línea activa y clamp de menús contextuales al área de la ventana — H3/R2.
- Escala de preview: el tamaño px del campo (p. ej. 56) no es el tamaño rendered de la muestra; documentarlo en el helper `preview_estilo` para que nadie lo lea como zoom real.
- Zoom/pan reales del timeline, reproducción real, persistencia y undo global: fuera del alcance «estados falsos» del prototipo; se diseñan en el port.

## Ronda 3 — correcciones sobre `mockup-r2.html` → `mockup-r3.html` (sin probador nuevo: parada ya cumplida en R2)
- B1 scroll: se perdía al re-renderizar el panel → restaurado tras insertar filas; la línea activa queda visible al asignar/navegar (verificado: scroll 600→600 y activa en viewport en T2).
- B2 avance tras asignar saltaba a líneas ocultas por el filtro → ahora salta a la siguiente **visible** (con «sin asignar», la siguiente sin asignar).
- B3 menú Vista con etiquetas «vista-h» y marca siempre activa → reescrito: Pequeña/Mediana/Grande con ● solo en la altura activa.
- B4 biblioteca: menú «···» también en las filas de Todos; sin ids repetidos al renombrar; «Todos los demás» excluye lo ya mostrado en Recientes.
- B5/B6 menú «···» del preset como menú global fuera de `overflow:hidden` (cierra con Esc y clic fuera, integrado en `closeMenus`) y select «Speaker» con `selected` correcto.
- B7 Esc cierra nuevo proyecto, mapeo y confirmación devolviendo el foco al elemento previo; Backspace ya no borra líneas (solo Supr, con Deshacer en toast).
- B8 conteo de avisos solo en el tab Subtitles; fuera «1 pista»; `--texto-disabled` (#949494) distinto de `--texto3` y estado disabled con borde punteado.
- B9 regresión: el editor de preset recupera Contorno (con su color), Sombra, Márgenes L/R/V y Alineación en la sección plegable «Avanzado».
- B10 regresión Speakers: «+ Añadir speaker» (en blanco o desde biblioteca), eliminar con confirmación si tiene líneas, tecla editable con validación de duplicados; mute/solo en menú «•••» junto a Guardar speaker.
- B11 zoom simulado real: Ctrl+rueda cambia el span visible (etiqueta en min) y el minimapa es una ventana arrastrable; datos falsos repartidos en 20:47 conservando duraciones y CPS.
- B12 código muerto borrado (funciones `…Old` y binds vacíos; grep sin coincidencias). Verificación R3 por bug con Playwright (antes en R2, después en R3) y T1–T9 re-ejecutadas; capturas finales de T2 y T8 en la entrega.

## Ronda 4 — recorte de alcance por decisión del usuario (`mockup-r3.html` → `mockup-r4.html`)
- Fuera el diálogo de «Nuevo proyecto» de tres orígenes (y el mapeo de AutoSubs): el prototipo arranca directo en el editor, como egui hoy; `File ▸ Nuevo proyecto` crea un proyecto en blanco demo (sin speakers, preset Default único).
- El modelo queda simple: renombrar Styles→Presets, cada speaker con un estilo seleccionable (desplegable de presets del proyecto) y Default de fábrica para el speaker nuevo o sin estilo.
- La biblioteca se mantiene porque aporta el «guardar global» en un clic: «Guardar preset en biblioteca» / «Guardar speaker» (1 clic + toast con Deshacer) y «Desde biblioteca…» / «Estilo desde biblioteca» aplican copias en cualquier momento del proyecto abierto.
- Imports directos sin diálogo: `Import ▸ Subtítulos SRT` carga las líneas sin asignar y abre filtrado por «sin asignar» con el foco en la lista; `Import ▸ AutoSubs` crea «Speaker 1/2/3» con estilo Default (renombrables en Speakers).
- Borrado el código del flujo eliminado (overlays de nuevo proyecto/mapeo, `renderNpOptions`, `createProjectFromDialog`, handlers `np-*`/`map-choice`, CSS de diálogo) y simplificado `buildProject` al set de ejemplo inicial; grep sin restos.
- Verificado con Playwright sobre la R4 (sin errores de consola): arranque sin diálogo con 5 speakers; guardar preset en biblioteca (toast) y aplicar copia desde biblioteca (5→6 presets); nuevo en blanco (0 speakers, 44 sin asignar); SRT directo asignado entero con 1–3 (14/14); AutoSubs directo con sus 3 speakers (39 líneas, 0 sin asignar).
