# Bitácora

## 2026-12-14 — Foco al crear subtítulo y modal de biblioteca desbordado

- **Problema (foco):** `agregar_fragmento` creaba la línea vacía pero no la
  seleccionaba ni pedía el foco: el autoselector del playhead podía quedarse
  con la línea anterior y las teclas iban a los atajos, no al texto.
- **Decisión:** al crear, la línea queda seleccionada, con
  `texto.manual = true` (el playhead no la roba), borrador/original vacíos y
  `texto.foco = true`; el bucle de `ui/texto.rs` ya pide el foco del widget
  cuando ese flag está puesto.
- **Problema (biblioteca):** el modal medía 1935 px en una ventana de 1440
  (marco en `x ∈ [-248, 1688]`). Dos causas: `set_max_width` no acota el área
  que `Modal` mide desde el contenido (el scroll estiraba las tarjetas), y
  `Frame::show` hereda el layout del padre, así que dentro de la fila
  horizontal de recientes el contenido seguía en horizontal y nombre/botones
  se encadenaban a la derecha del preview solapándose.
- **Decisión:** ancho cerrado del modal (`set_width`), tarjeta siempre en
  vertical con el ancho útil descontando el margen del marco, y «Todos los
  demás» en la misma rejilla de 3 columnas que los recientes.
- **Evidencia:** tests rojos antes de tocar producción
  (`agregar_fragmento_selecciona_la_linea_y_captura_el_teclado`,
  `biblioteca_sin_overflow`) y capturas kittest
  `docs/checklists/rediseno/biblioteca-1440.png` /
  `biblioteca-1914.png` (fase `biblioteca` del ejemplo `capturas`).

## 2026-12-11 — Revisión de código antes de 2.0.8

Revisión completa del workspace (dos revisores en paralelo). Corregido y con
test:

- `ass_color_to_hex` cortaba por bytes antes de validar: un color no ASCII
  hacía panic. Ahora valida primero.
- `parse_ass_time` leía la fracción como centésimas fijas: `0:00:01.500` daba
  6 s. Se interpreta como decimal según sus dígitos.
- `unescape_ass_text` no era la inversa de `escape_ass_text`: un `\N` literal
  se volvía salto. Ahora se desescapa en una sola pasada.
- `format_time` truncaba la fracción (`0.29` → `.28`) y admitía negativos;
  ahora redondea centésimas y acota a cero.
- `recolectar` (subs) descarta nodos de libass con ancho/alto no positivos,
  stride inválido o bitmap nulo antes de formar un `Bitmap`.
- El log de libass conserva solo las últimas 200 líneas.
- `mpv_render::render` valida tamaño de buffer y dimensiones antes de dejar que
  mpv escriba por el puntero crudo.
- La waveform avanzaba el índice por muestra de cada plano: en estéreo salía a
  la mitad de largo y desalineada. Ahora avanza un frame por vez.
- Arrastre del timeline: el borde izquierdo de un clip de menos de 0.1 s hacía
  panic por `clamp` con min > max; un bloque que acaba más allá de la duración
  ya no salta al agarrarlo.
- Atajos: cualquier campo de texto con foco (`ctx.wants_keyboard_input`) capta
  las teclas desnudas, no solo la barra de texto del caption.
- Errores al guardar/abrir proyecto se muestran en la barra de estado, no solo
  en `eprintln` (en release no hay consola).
- Pasos de historial que faltaban: nudge, marcar tiempo, dividir y edición de
  tiempos; al crear una línea desde la barra de texto la instantánea se toma
  antes de agregarla.
- La rueda solo hace zoom/pan si el puntero está sobre el timeline.
- Las preferencias de layout se guardan al soltar el divisor, no a 60 Hz.
- Escrituras de datos: un helper `escritura::atomica` (temporal único por
  escritura, `sync_all` antes del rename) reemplaza las cinco copias de
  `write` + `rename`; un corte de corriente ya no puede dejar un JSON vacío.
- Tests que escribían en datos reales del usuario: los presets (hoy) y los
  recientes/recovery en `app_de_prueba`; el picker de color dependía de los
  presets reales. Todos usan rutas temporales.

Pendiente (documentado, no tocado en esta pasada): abrir otro proyecto con
cambios sin guardar no pide confirmación y puede perder ediciones; un archivo
de configuración corrupto se sobrescribe con la semilla en el primer guardado;
importación ASS tolerante con variantes de `ScriptType`; persistencia del
ancho del gutter y pistas colapsadas; clonado del frame de 8.3 MB durante la
reproducción.

## 2026-12-10 — Presets reales pisados, DragValue y scroll del timeline

- Los tests y capturas guardaban sus presets de fixture en el
  `presets_ass.json` real: `desde_proyecto_en` carga los del usuario y
  cualquier `EditarPreset`/`BorrarPreset` los sobrescribía. El archivo del
  usuario quedó con «Kiwi»/«P2» de los fixtures. Ahora hay
  `EditorApp::fijar_ruta_presets` y cada arnés usa un temporal; un test
  comprueba que editar en un test no toca el archivo real. Alternativa
  descartada: cambiar solo los ids de los fixtures, que no protege de futuros
  tests que reutilicen la ruta real.
- El tamaño de fuente del panel de Estilos no cambiaba al arrastrarlo: el
  `DragValue` solo escribe en la variable local durante `dragged()` y el
  panel publicaba en `drag_stopped()`, cuando el frame ya se había
  reconstruido desde el preset. El valor se guarda como borrador en cada
  frame con cambios y se publica el borrador al soltar. Test de UI con
  kittest (`arrastrar_el_tamano_publica_el_valor_arrastrado`).
- Scroll de pistas del timeline: `y_de_fila` restaba el scroll también a la
  fila de audio (que debe quedar fija) y nada recortaba las filas a la región
  bajo el audio, así que al desplazar se pintaban sobre la regla y la barra
  de herramientas. La fila 0 ya no se desplaza, todo lo móvil se pinta con un
  `Painter` recortado a esa región y el hit-test del chevron usa el mismo
  recorte. Test de UI que busca `Audio` y `TIMELINE` y exige que no se pisen.
- Etiquetas de clips solapados: dos captions en el mismo carril pintaban su
  texto en el mismo punto. Las etiquetas se pintan al final, de la última a
  la primera, y se descarta la que se pisa con otra ya visible.
- `preferencias::guardar_en` borraba el archivo bueno antes del rename: un
  fallo entre ambos pasos perdía las preferencias. Ahora el rename
  reemplaza el destino (Windows lo soporta vía `MoveFileEx`) y el temporal
  se limpia si falla.

## 2026-11-26 — Divisor lateral, picker y playhead

- El ancho del panel lateral volvía a su valor inicial por la misma causa que
  el timeline: `lado.response.rect.width()` crecía con el `PanelState` de egui.
  Ahora usa `exact_width` con el valor de preferencias y un `interact` propio.
- Color: el swatch abría un popup que contenía otro botón que había que pulsar
  para ver el picker. Se usa `color_picker_color32` con `Alpha::Opaque`, así
  que el selector completo aparece al primer clic.
- Enfocar el campo de texto emitía `Seleccionar`, cuyo handler hace seek al
  inicio del caption; mpv aterrizaba un frame antes. El foco ahora emite
  `SeleccionarSinSeek`: resalta la línea sin mover el playhead.


## 2026-11-26 — Tres arreglos de paneles

- Buscar fuente en Styles cerraba el desplegable: el `ComboBox` de egui 0.33
  usa `CloseOnClick` por defecto, que cierra con **cualquier** clic, incluso
  dentro del popup. Ahora usa `CloseOnClickOutside`; test de UI con kittest que
  escribe en el campo y comprueba que la opción sigue accesible.
- El selector de estilo de Speakers se salía del panel: nombre, contador,
  keycap, mute, solo y estilo competían por la misma fila de 284 px y la
  tarjeta crecía a 357 px. Ahora es tarjeta de dos líneas: arriba color/nombre/
  contador/keycap/···, abajo mute/solo/estilo con ancho calculado. Test de
  no-desborde a 300 px.
- Subtitles: cada fila tiene basura junto al lápiz. Borra esa línea sin
  cambiar la selección (`BorrarCaption`), con un paso de historial y el toast
  de «línea eliminada». Alternativa descartada: seleccionar la fila y usar
  `BorrarSeleccion`, que robaba la selección del usuario.


## 2026-11-26 — Layout del editor: divisor y pistas

- El divisor del timeline parecía no responder hacia arriba: `editor.rs` le
  ponía `max_height(alto_abajo)`, igual a su altura actual, así que el video
  tenía un mínimo efectivo de ~580 px y solo se veían 2–3 pistas. Ahora el
  tope es el 70 % de la ventana, con suelo de 160 px y la altura sigue
  guardada en `Preferencias`.
- Las pistas que no cabían simplemente no se dibujaban (`timeline.rs` rompía
  el bucle al llegar al borde). Se añadió scroll con la regla fija y una
  scrollbar de 10 px. El offset se suma en `ui/timeline.rs` a la `y` del
  `Punto`, así que `timeline.rs` y `arrastre.rs` no cambiaron: sus tests
  siguen pasando sin reescribir geometría.
- Alternativa descartada: envolver el timeline en `ScrollArea::vertical()`.
  Sale gratis pero desplaza también la regla y cambia el rect que recibe los
  eventos; había que rehacer la geometría de clics.
- Rueda: antes simple = pan horizontal, Ctrl/Shift = zoom. Ahora simple =
  pistas, Ctrl = zoom, Shift = pan. Es la única regresión de gesto aceptada y
  fue decisión del autor. El slider de zoom sigue disponible.
- El divisor saltaba de vuelta al 70 % al arrastrarlo: `abajo.response.rect.height()`
  no es la altura del panel, sino un rect que egui acumula entre frames (en una
  ventana de 700 px llegó a medir 930 px), así que el clamp la devolvía al tope.
  Medido con `arrastrar_el_divisor_encoge_el_timeline`: antes 490 → 930 → 490.
  Ahora el panel usa `exact_height` con `medidas.alto_timeline` y un `interact`
  propio en su borde superior escribe directamente esa altura. El vector de
  arrastre se registra dentro del `Ui` del panel; un `Ui::new` externo nunca
  recibía el puntero.
- Revisión final: Shift+rueda no hacía pan porque egui 0.33 mueve la muesca a
  `raw_scroll_delta.x` y deja `.y = 0`; el handler además trataba Shift como
  zoom. Y la rueda simple iba al revés de la scrollbar: `.y` negativo es girar
  hacia abajo. `gesto_rueda` reparte ahora los tres gestos con el convenio
  nativo, y `scroll_visible` acota el desplazamiento cada frame por si se
  borran hablantes mientras el timeline está abierto.
- Coste si falla: el usuario vuelve a quedarse sin ver las pistas de los
  hablantes restantes, que era el problema reportado.


## 2026-11-26 — `mpv.lib` no encontrado al compilar

- `cargo run` fallaba en el linker con `LNK1181: cannot open input file
  'mpv.lib'`. El `LIBPATH` emitido apuntaba a
  `...\Temp\opencode\rod-base-review\crates\player\..\..\third_party\mpv`,
  un worktree que usó el revisor de código, en vez del checkout real.
- Causa: `crates/player/build.rs` usaba `env!("CARGO_MANIFEST_DIR")`, que se
  resuelve al **compilar el build script** y queda horneado en el binario.
  Cargo no incluye esa ruta en la huella del script, así que reutilizó el
  artifact del worktree en el `target/` principal.
- Corregido leyendo `std::env::var("CARGO_MANIFEST_DIR")` en runtime: cada
  invocación apunta a su propio checkout y la caché deja de ser venenosa.
  Verificado con `cargo build` y `cargo test --workspace` en el target por
  defecto. Coste si falla: el proyecto deja de compilar en la máquina.


## 2026-11-26 — Revisiones del rediseño de Styles

- Selector de fuente: `aplicar_campo` publicaba solo con `drag_stopped` o
  `lost_focus`, pero el botón del `ComboBox` de egui 0.33 no pide foco: elegir
  una familia no emitía `EditarPreset` y el dropdown saltaba hacia atrás al
  frame siguiente. La selección se publica ahora desde el closure de
  `show_ui`, que es el único sitio que sabe qué opción se pulsó. Test de UI
  `combo_box_cambia_la_fuente_del_preset` (kittest). Coste si falla: el control
  central del editor no guarda lo que el usuario elige.
- `componer` guardaba `RGB = color*alfa` y se lo entregaba a
  `from_rgba_unmultiplied`: egui volvía a multiplicar por alfa y el borde se
  veía más oscuro que en el video. Ahora acumula source-over en RGBA recto y
  despremultiplica al final, como el shader `subs.wgsl`. Test
  `color_de_borde_es_recto_no_premultiplicado`. Coste si falla: divergencia
  preview/overlay en los bordes, justo el invariante del proyecto.
- Ctrl+Z estaba secuestrado por el preset borrado: `Deshacer` restauraba el
  preset antes de tocar `Historial` y el slot nunca se limpiaba, así que
  cualquier deshacer posterior restauraba el estilo indefinidamente. El toast
  del preset envía ahora `RestaurarPreset` y `Deshacer` queda para el
  `Historial`. Tests: `restaurar_preset_recupera_el_borrado` y
  `deshacer_no_restaura_el_preset_borrado`. Coste si falla: se pierde una
  edición real al pulsar Ctrl+Z.
- Desviación del plan §5.4: no hay debounce de ~1 s. `EditarPreset` se publica
  al soltar el control (`lost_focus`/`drag_stopped`), así que no se escribe en
  cada tecla ni en cada frame, que es el objetivo real del debounce.
- Auto-scroll al abrir una tarjeta: `abrir` guardaba el id y solo pedía un
  repaint. Ahora guarda el `Rect` y llama `ui.scroll_to_rect`.
- Texturas de preview: se acumulaban por cada contenido distinto. Ahora hay
  una por preset, se reemplaza al cambiar el contenido y se podan las de
  presets borrados.


## 2026-11-26 — Muestra de Styles recortada

- La tarjeta de Estilos pedía `render_subtitle` con un canvas de 64 px pero
  pasaba el `fontsize` y los márgenes del preset sin escalar: con 48 px de tipo
  y `margin_v = 40` sobre 64 px de alto, libass dibujaba solo la parte baja de
  las letras («mundo» cortado arriba de la banda). Lo detectó la captura
  `revision-estilos-1440.png`, no los tests: la prueba de byte-identidad usa
  `escala = 1.0` y no ejercita la miniatura.
- `render_subtitle` escala ahora fontsize, contorno, sombra y márgenes con el
  factor efectivo y frena el tipo en 20 px para que se lea. Con `escala = 1.0`
  no toca ningún valor, así que la imagen sigue siendo byte-idéntica a la del
  overlay y el invariante del proyecto queda intacto.
- Alternativa descartada: dibujar el texto con egui. Rompía el invariante
  porque el preview dejaría de ser un render del `.ass` que se exporta.
- Coste si falla: el usuario ajusta un estilo viendo algo distinto del video.


## 2026-11-26 — Texto tras confirmar con Enter

- `cerrar_sesion` limpiaba `borrador` y `original` al aplicar el texto; como
  `objetivo` no cambiaba, `sincronizar_objetivo` no volvía a cargarlo y el campo
  quedaba vacío hasta salir y reentrar en la línea. Ahora conserva el texto
  aplicado como borrador/original y mantiene `objetivo` apuntando a la línea;
  si Enter crea una línea nueva, se selecciona para que el campo siga
  mostrándola. Test: `tras_enter_el_campo_sigue_mostrando_el_texto_editado`.


## 2026-11-26 — Frame tras seek en pausa

- Al buscar con la app pausada, mpv podía entregar el frame del seek en un
  frame posterior y la política de repintado ya no pedía más frames: la imagen
  quedaba en la anterior. Añadido `EditorApp::frame_pendiente`, activado por
  `buscar`, `Step`, `Soltar` y `ScrubFin`, y limpiado cuando `frame_changed`
  renderiza; `main.rs` pide repaints de 100 ms mientras siga activo.
- Descartado repintar siempre en pausa: despertaba la app en reposo sin necesidad.


## 2026-11-26 — Clic simple en la timeline

- El timeline solo reaccionaba a `drag_started()`: un clic sin mover el ratón
  no emitía `Pulsar`, así que no buscaba el tiempo ni seleccionaba el clip.
  Medido con kittest: con movimiento de 30 px el playhead pasaba a 5.44 s; sin
  movimiento se quedaba en 0. Añadido el camino de `respuesta.clicked()` que
  despacha `Pulsar` + `Soltar`, sin duplicar el de arrastre.
- Tests nuevos `tests/click_timeline.rs`: clic simple en vacío mueve el
  playhead y clic sobre un clip lo selecciona.


## 2026-11-26 — Selección y campo de texto

- El clic en un clip de la timeline no seleccionaba: el `ui.interact` que se
  registraba bajo el puntero para el menú contextual se comía el clic antes del
  `allocate` principal, así que `Mensaje::Pulsar` nunca llegaba. El menú ahora
  se engancha a la respuesta del timeline y el clip se identifica por geometría;
  el clic vuelve a seleccionar y el menú sigue actuando sobre lo señalado.
- El campo conservaba el texto de una línea ya pasada: `sincronizar_objetivo`
  solo cargaba cuando había objetivo, nunca limpiaba al desaparecer. Ahora
  limpia borrador/original al no quedar línea bajo el playhead ni selección, y
  dibuja borde rayado gris para expresar que no hay nada que editar; con línea
  el borde es normal y con foco, de acento.
- Unificado con la selección: clic en el campo selecciona arriba la línea que
  edita; el playhead autoselecciona la primera línea que lo contiene mientras
  no haya selección manual; las flechas verticales dentro del campo alternan
  entre líneas solapadas. Alternativas descartadas: seguir priorizando la
  selección antigua (dejaba texto stale) y dejar el menú contextual en un
  widget por clip (rompía el clic y el test de rendimiento).
- Verificación: `cargo test --workspace` y `cargo clippy -p rod-app -- -D
  warnings` limpios; tests nuevos en `tests/seleccion_texto.rs`; capturas
  `revision-editor-{1100,1440,2560}` regeneradas.


## 2026-11-25 — Reorganización de la edición de subtítulos

- Spec `docs/superpowers/specs/2026-11-25-editor-subtitulos-design.md` y plan
  `docs/superpowers/plans/2026-11-25-editor-subtitulos.md`, ejecutados en 4
  tareas TDD con ledger en `.superpowers/sdd/2026-11-25-editor-subtitulos/`.
- Texto en un solo sitio: nueva barra en `ui/texto.rs`; desaparecen el inspector
  inferior y el editor inline de la lista. El tipeo se agrupa en un paso de
  historial que se cierra con Enter, pérdida de foco o ~1 s; Esc revierte.
  Alternativas descartadas: mantener el inspector (dos sitios de edición) y
  un borrador que se aplicara solo al salir (no era «en vivo»).
- Acciones: toolbar de 32 px en la timeline, menú contextual en fila y clip,
  atajos `[` `]` `S` `M` `Supr` y `E`. Todas pasan por `Comando` →
  `editor_app::update`, así que ratón, menú y teclado no divergen.
- Multiselección: marquesina con Shift+arrastrar en timeline y Ctrl/Shift+clic
  en lista comparten `state.editor.seleccion`. Borrar en grupo no pide
  confirmación extra (decisión propia: el plan la había inventado y la spec
  solo pide toast con «Deshacer»).
- Pulido: tokens nuevos en `tema.rs`, badges en pestañas, tres botones fantasma
  en el transporte, dropdown de 56 px, preview a sangre y clip sin hablante
  con gris/punteado (el acento gana si está seleccionado). No se tocó
  `ass.rs`: el overlay sigue siendo exactamente el `.ass` exportado; el autor
  decidió que el video no muestre quién habla.
- Rendimiento: el menú contextual de clip solo se registra bajo el puntero y
  los de fila; con 543 líneas el pintado volvió a pasar el límite de 30 ms
  en debug (en release, objetivo 8 ms, pasa).
- Verificación: `cargo test --workspace` y `cargo clippy -p rod-app -- -D
  warnings` limpios; capturas `revision-editor-{1100,1440,2560}.png` y
  `revision-transporte.png` sin superposiciones.


## 2026-11-25 — Ventana y scroll

- Ventana no redimensionable: `with_decorations(false)` hace que winit quite
  `WS_SIZEBOX` del estilo (`window_state.rs:435-436`), así que aunque
  `resizable` sea `true` por defecto no hay bordes del SO que arrastrar.
  Medido: `WM_NCLBUTTONDOWN` con `HTRIGHT` dejaba la ventana en 1600×900;
  `ViewportCommand::BeginResize` tampoco respondía.
  Intentos descartados: (1) tiras `egui` con `InnerSize`/`OuterPosition` —
  el Area en foreground se comía los clics de la cabecera y, al reposicionarse
  la ventana cada frame, el arrastre se reiniciaba y parpadeaba; (2) deltas
  incrementales — mitigaba el salto pero no eliminaba el jitter.
  Solución final, igual que PhotoCraft: subclass de `WM_NCHITTEST` en
  `ui/borde.rs`, que devuelve HTLEFT/HTRIGHT/HTTOP… al DefWindowProc y deja
  que Windows haga el resize nativo. `unsafe` justificado: winit 0.30 no
  expone el window procedure; se aísla en un `extern "system"` que solo lee
  `GetWindowRect` y delega el resto. `raw-window-handle` solo para obtener
  el HWND de `eframe::Frame`. Verificado arrastrando de verdad con Win32:
  1620 → 1760 px, monótono, sin rebotes. Las esquinas y lados se cubren
  con la función pura `borde_en`, con tests unitarios.
- «Ver todos» sin scroll: `inicio::mostrar` dibujaba en `available_size()` y
  el contenido desbordaba pantalla. Añadido `ScrollArea::vertical`. El primer
  intento seguía sin moverse: el `scope_builder(max_rect(contenido))` interno
  usaba coordenadas absolutas y anulaba la traslación del ScrollArea. Ahora
  el contenido se centra con `ui.horizontal` + `add_space` y un `ui.vertical`
  con `set_width`, sin `max_rect` fijo (probar `top_down_justified(Center)`
  rompía el centrado de los `ui.horizontal` internos). Regresión en
  `tests/inicio.rs` (rueda -600 mueve el último proyecto de y=1771 a y=1171).
- Las tiras egui también enseñaron que un `Area` en `Order::Foreground` con
  `interactable(true)` captura `Sense::click()` en toda la ventana: hay que
  poner `interactable(false)`, `movable(false)` y `sense(Sense::empty())`.

## 2026-11-25 — Cabecera, Ajustes y recientes

- Botones de ventana: `Button.fill(TRANSPARENT)` no basta; egui pinta
  `widgets.inactive.weak_bg_fill` detrás del glifo, de ahí los cuadrados
  grises. Descartado seguir anulando `visuals`: el glifo se dibuja con
  `painter.text` sobre un rect con `Sense::click()` y el realce es un chip
  interior. En reposo no hay caja.
- Engranaje retirado por decisión del autor: Ajustes queda en Edit → Ajustes
  y Ctrl+,. Hubo que añadir `Comando::Ajustes` a `disponible_en_inicio`:
  antes esa entrada estaba deshabilitada en Inicio y, sin engranaje, no
  había forma de abrir la capa.
- Ajustes se cerraba en el mismo frame en que se abría: el
  `pointer.button_clicked` del clic del menú se leía como clic fuera.
  Descartado contar frames, porque el clic del menú se suelta después;
  `abrir()` marca `recien_abierto` y se ignoran clics hasta que no quede
  ningún botón pulsado. Regresión en `tests/ajustes.rs`.
- Tarjetas de recientes: solo el marco tenía `Sense::click()`; miniatura,
  título y metadatos se quedaban con el hover. El título deja de ser botón
  y un `ui.interact` sobre toda la burbuja se registra al final del dibujo.
  El «···» se pinta después, en la esquina de la miniatura: antes caía fuera
  de la tarjeta y ahora su menú sigue siendo clicable sin abrir el proyecto
  (regresión en `tests/inicio.rs`).
- Recientes clavados: solo `guardar_en` escribía el índice. Al abrir un
  proyecto, `Salida::Proyecto` llama a `recientes::registrar` para que suba
  al tope de la lista.
- Rectángulo fantasma alrededor de la tarjeta: la celda reservada medía
  `ALTO_TARJETA = 210`, pero el `Frame` crece con la miniatura y el texto
  (~273 px a 360 de ancho). El borde dibujado a mano y el rect de clic usaban
  la celda, así que la zona baja de la burbuja no abría nada. Descartado
  subir la constante: con ventanas anchas la miniatura vuelve a desbordar.
  La tarjeta toma su rect del `Frame` y la fila usa `ui.horizontal` para que
  el alto lo marque el contenido. `set_width` debe ir en un `Ui` hijo por
  tarjeta: en el `Ui` de la fila limita toda la fila y solo cabe la primera.
  Regresión con clic 40 px bajo los metadatos en `tests/inicio.rs`.
- Verificación: `cargo test --workspace`, `cargo fmt --all -- --check`,
  `cargo clippy -p rod-app -- -D warnings` y capturas `revision-*`.

## 2026-11-24 — Rediseño visual (fases 1–5)

- `Hablante.color` pasa a ser identidad de UI (12 muestras fijas); el texto del
  subtítulo sigue usando el preset con `rod_core::color_hablante`. El `.ass` no
  cambia. Coste: colores arbitrarios de `.cdp` viejos se respetan hasta que se
  elija una muestra.
- Inter y JetBrains Mono se instalan en la app. `tema::fuente_segura` conserva
  el tamaño del estilo con una familia siempre registrada en las vistas que
  prueba kittest, que no puede instalar familias con nombre antes del primer
  paint.
- kittest no ejecuta el `PaintCallback` de mpv: las capturas finales del editor
  son headless con el monitor vacío. El «antes» real con video quedó en
  `docs/checklists/rediseno/antes-editor-1440.png`.
- Panel derecho: ancho común 360/300/520 persistido; sin título duplicado;
  pestañas de 36 px con badges; lista con búsqueda y panel fijo de inspector;
  Speakers con tarjetas y paleta saturada en popover; Styles con vista previa
  y campos rotulados; `Apply` desaparece (edición en vivo).
- Sidebar que crecía sola: en cada fila, `add_space(available - ALTO_CHIP)`
  para el lápiz sumaba el espaciado del layout y desbordaba `min_rect`; el
  `SidePanel` guardaba ese rect como estado y volvía a aplicarlo al frame
  siguiente (+1 px/frame hasta el máximo). El lápiz ahora se coloca con
  `ui.put` en un rect explícito (`icon_button_en`), sin consumir ancho del
  layout. Regresión en `tests/editor.rs` con el tema aplicado (sin él el bug
  no aparece). El ancho se acota al persistir y un valor fuera de rango se
  descarta.
- Corrección de la lista de subtítulos: el `ScrollArea` anidado comía el alto
  y el inspector se pintaba encima. Ahora cada zona tiene un rect explícito
  (barra 36 px / lista acotada / inspector fijo); las filas son de 44 px con
  la barra de hablante desplazada del texto, y el CPS se calcula con
  `parse_time_input` (antes `parse::<f64>` daba 20000 CPS). El editor de texto
  vive en el espacio libre del inspector: Enter termina, Shift+Enter añade
  línea; cubierto por un test de kittest.
- Scrubbing: tiempo de UI optimista al arrastrar, redondeado al cuadro, seek
  último-gana y el decoder no sobreescribe mientras se arrastra.
- Pendiente del rediseño del panel: diálogo completo de importación con
  detección de codificación/desfase/mapeo, toast del `.srt` vecino, campos de
  mayúsculas/fondo en estilos, mute/solo reales y scroll automático de la
  selección. Los puntos de entrada (menú, Ctrl+Shift+I y estado vacío) sí están.
- Inicio (pulido): fila de Recientes con etiqueta espaciada, filtro y See all;
  grilla de 3/2/1 columnas con celdas posicionadas a mano (el `Grid` y el
  `horizontal_wrapped` escalonaban las tarjetas); tarjetas con meta a la
  derecha, puntos por hablante, menú ⋯ en hover y barra segmentada; proyectos
  vacíos ocultos con interruptor en el filtro; dedupe por ruta absoluta.
  Drop zone de 96 px con icono y estados de arrastre. Preferences pasó a la
  cabecera como engranaje con Ctrl+,; cerrar solo se pinta rojo en hover.
- Inicio: el título pasa a ser el nombre de la app con subrayado de acento. El
  logo se usa también en la cabecera. Las miniaturas ocupan un rect 16:9 y se
  encajan conservando el aspecto, con barras negras para vídeos no 16:9.
- Inicio: logo del SVG del usuario dibujado con shapes de egui (sin decoder
  SVG). Miniaturas: mpv rellena RGB con alfa basura; se fuerza alfa 255 al
  guardar y al cargar caches viejas antes de subir la textura. Las tarjetas
  llevan un botón real con el nombre: `Frame::show` solo percibía hover y el
  clic no abría el proyecto.
- Minimizar quedó confirmado por el usuario: ya no crashea.
- Menús: reducidos a cuatro (Archivo, Edición, Exportar, Ayuda) y a lo
  esencial; sin columna de atajos y con ancho de 160 px (antes 226 px).
- Cabecera: el usuario aclaró que el problema era el centrado **vertical**, no
  el horizontal. Se usa `horizontal_centered` y la referencia de FilmCraft
  (`storytold/filmcraft`, `crates/ui-egui/src/header.rs`): menú en
  `Align::Center`, 12 px entre menús y 16 px entre marca y menú. La sidebar se
  retiró y Preferences pasó a la vista principal.
- Ajustes de layout tras captura del usuario: margen lateral de 48 px en el
  contenido, rejilla con `horizontal_wrapped` (el `Grid` apilaba las tarjetas
  en la app real), más aire entre bloques y Ajustes al pie sobre la versión.
- Minimizar: se suelta la pipeline wgpu cacheada y no se pinta ni se piden
  frames mientras la superficie tiene tamaño 0.
- Revisión final de rama: se corrigieron foco del editor inline, atajos que se
  ejecutaban con modales abiertos, color de identidad en los clips, pista por
  hablante, seek al seleccionar, zoom con `Ctrl+rueda`, waveform al cambiar de
  video y cadenas sin traducir. Quedan como menores: toast que se congela al
  guardar, tres textos de 9/10 px en la regla, navegación `Home`/`End`/`Tab` y
  tooltips de los botones de ventana.
- Pendiente: marquesina y guía visual de `snapping` en el timeline; se conserva
  la lógica de arrastre ya probada.
- Pendiente: errores de `rod-core` y del sistema de archivos siguen en español
  con prefijo traducido; traducirlos exige un enum de errores.
- Pendiente: `panel_visible` se persiste pero falta el control para colapsar y
  reabrir el panel derecho.
- Evidencia: tests de atajos, ajustes, inicio, editor, subtítulos, inspector,
  timeline, transporte, rendimiento y waveform; capturas `finales-*.png` a
  1100/1440/2560 y una pasada ES a 1100. 543 líneas: <8 ms de media en release
  (23 ms en debug).

Una entrada por tropiezo que costó más de 20 minutos. El valor está en el
diagnóstico, no en la solución: el mismo malentendido suele repetirse con otra
cara.

## Formato

```md
## AAAA-MM-DD — título corto

- **Intentaba:**
- **Error literal:**
  ```
  (pegar el mensaje completo, no un resumen)
  ```
- **Qué estaba mal** (concepto, no síntoma):
- **Qué aprendí:**
- **Dónde quedó** (archivo:línea, commit):
```

---

## 2026-11-11 — libmpv2 no expone el render por software

- **Intentaba:** usar `libmpv2` como fachada única para video, incluyendo el
  render a memoria.
- **Error:** ninguno de compilación; el problema es de API. El enum
  `libmpv2::render::RenderParam` solo tiene variantes para OpenGL
  (`ApiType`, `InitParams`, `FBO`, …). No existen `SW_SIZE`, `SW_FORMAT`,
  `SW_STRIDE` ni `SW_POINTER`.
- **Qué estaba mal:** asumí que la crate cubría la API de render completa porque
  el módulo se llama `render`. La cubre a medias: OpenGL sí, software no.
- **Qué aprendí:** `libmpv2-sys` 4.0.1 sí trae los parámetros `SW_*` (bindings
  pregenerados, sin libclang) y enlaza con `cargo:rustc-link-lib=mpv`. El
  contexto de render por software se escribe a mano sobre el crate `-sys`, con
  una API segura encima. De paso: `libmpv-sys` en crates.io es de otro autor y
  está muerto (2020); el bueno es `libmpv2-sys`.
- **Dónde quedó:** spec §3.2 y §4.3; checklist `slice-0a-mpv.md`, paso 3.

## 2026-11-13 - la ventana de iced se queda gris con el frame de mpv

- **Intentaba:** mostrar el frame de mpv (1920x1080, RGBA) en un widget `image`
  con un `Handle::from_rgba` nuevo por frame.
- **Error literal:** ninguno. La ventana se queda en el fondo gris y el contador
  marca 18 fps.
- **Qué estaba mal:** `iced_wgpu` 0.14 no sube imágenes grandes dentro del
  frame. En `image/cache.rs`, `upload_raster` solo sube de forma síncrona si
  `image.len() < 2 * 1024 * 1024`; un frame de 1080p son 8 294 400 bytes, así
  que cae en el camino asíncrono (hilo worker) y esa llamada devuelve `None`,
  o sea que no se añade ninguna instancia y no se dibuja nada. Y como
  `Handle::from_rgba` estrena `Id::unique()` cada vez, `trim()` suelta toda
  imagen que no se haya dibujado en ese frame: la textura que el worker sube
  llega cuando su handle ya no se usa, y se tira. El ciclo sube y tira 8 MiB
  por frame sin pintar un solo píxel, y de ahí los 18 fps.
  El video que sí se vio antes no contradice esto: el clip había terminado
  (timecode 00:00:02.933 de un clip de 3 s), el handle dejó de cambiar y ese
  único frame sí llegó a dibujarse desde la caché.
- **Qué aprendí:** el widget `image` de iced es para iconos, no para video: hay
  un umbral de 2 MiB y la caché va por identidad de handle, no por contenido.
  Para un flujo de frames hay que gestionar la textura uno mismo
  (`shader::Primitive` + `queue.write_texture` sobre una textura creada una
  sola vez).
- **Dónde quedó:** `crates/app/examples/video.rs`; checklist `slice-0c-iced.md`
  paso 3.

## 2026-11-15 - el rojo del subtítulo no coincide con mpv

- **Intentaba:** cerrar el invariante del slice 0b comparando nuestro render
  (libass de vcpkg, composición alfa en CPU) contra el frame de mpv con el mismo
  `.ass` al mismo instante.
- **Error literal:** ninguno. Resultado de la comparación: 0.426 % de píxeles
  distintos, máximo 24/255. El PNG de diferencias dibujaba exactamente
  "Arriba centrado" y nada más.
  ```
  (760,320) propio=(255,0,0)   oraculo=(255,24,0)
  (800,345) propio=(255,241,0) oraculo=(255,241,0)
  ```
- **Qué estaba mal:** no era el render propio. mpv emula por defecto el defecto
  de VSFilter: el color del subtítulo se codifica asumiendo BT.601 y se mezcla
  en un video BT.709. Codificar `(255,0,0)` como BT.601 y decodificarlo como
  BT.709 da `(255,24,0)`, ni más ni menos. Por eso el texto blanco coincidía
  exacto (los grises son invariantes al cambio de matriz) y solo fallaban los
  colores saturados, que es la firma del problema.
- **Qué aprendí:** con `sub-ass-vsfilter-color-compat=no` el oráculo coincide:
  **0.000 %** de píxeles con diferencia > 8/255, 0.064 % con cualquier
  diferencia y máximo 2/255 (el redondeo de la mezcla). Esa es la línea base:
  libass 0.17.5 de vcpkg, proveedor de fuentes **directwrite (with GDI)**,
  Arial → ArialMT. Y la app no va a emular el mangleo: es un defecto ajeno, no
  una decisión de diseño.
- **Dónde quedó:** `crates/subs/examples/componer.rs`,
  `crates/player/examples/oracle_subs.rs`; checklist `slice-0b-libass.md`
  pasos 4-6 y hallazgos.

## 2026-11-15 - los subtitulos hunden el primer segundo a 13 fps

- **Intentaba:** medir el paso 5 del slice 0c (video de mpv + capas de libass
  con blending) y quedarme con los fps sostenidos.
- **Error literal:** ninguno; el contador arrancaba en `12.9 fps - 5 capas -
  mpv 2.4 ms, libass 15.5 ms` y a partir del segundo siguiente saltaba a
  `60.7 fps - mpv 10.7 ms, libass 0.2 ms`.
- **Que estaba mal:** no era el render. La primera llamada a
  `ass_render_frame` hace que libass inicialice el proveedor de fuentes
  (directwrite) y cachee los glifos de la fuente; esos 15 ms se pagaban en el
  primer frame visible, con la ventana ya abierta, asi que el primer segundo
  entero se dibujaba a media cadencia. Al calentar con un `render()` en el
  constructor del `Subtitulos`, el coste se va antes de que haya ventana.
- **Que aprendi:** el coste de inicializacion de libass es de decenas de ms y
  solo aparece una vez, pero cae justo en el peor momento (primer frame). Cualquier
  medicion de fps de los primeros 1-2 s sin warm-up es basura. Y el coste real
  de rasterizar 5 capas por frame es 0.2 ms: despreciable frente a los 12 ms
  de mpv.
- **Donde quede:** `crates/app/examples/video.rs`,
  `crates/subs/src/lib.rs` (`Subtitulos`); checklist `slice-0c-iced.md` paso 5.

## 2026-11-15 - "arregle" una geometria que ya estaba bien

- **Intentaba:** meter la barra de transporte debajo del video (paso 6a del slice
  0c). Di por hecho que el quad del video se dibujaba en NDC del target completo y
  que iced solo recortaba con scissor, asi que al dejar de llenar la ventana el
  video se iria hacia abajo. Cambie `Escala` por un rectangulo en NDC calculado
  desde `bounds` y `viewport`.
- **Error literal:** ninguno; el video aparecio a 461x305 pegado a la esquina
  superior izquierda de un widget de 768x507. Los numeros no cuadraban con el
  uniform (`rect=[-1.0, 0.8956, 0.2, -0.3044]` imprimia `prepare`).
- **Que estaba mal:** el diagnostico. `iced_wgpu` recorre las primitivas y por
  cada una hace `set_viewport(bounds.x, bounds.y, w, h, 0.0, 1.0)` antes de
  dibujar, asi que NDC -1..1 **es el widget**. Al pasarle un rect en NDC de la
  ventana lo escale dos veces: 461/768 = 0.60 = 768/1280 y 305/432 = 0.70 =
  507/720. Esas dos razones fueron la pista.
- **Que aprendi:** para ver la geometria de un quad sin que el contenido del video
  estorbe, pintar el fragment de magenta y medir el bbox. Tardo un minuto y delata
  el rectangulo exacto. Y al leer el codigo de iced, `set_viewport` esta a seis
  lineas de donde estaba mirando (`lib.rs` ~551).
- **Donde quede:** `docs/checklists/slice-0c-iced.md` paso 6a y hallazgos;
  `crates/app/examples/video.rs` con el esqueleto de la ventana.

## 2026-11-15 — el render SW de mpv deja margen de sobra

- **Intentaba:** medir el coste de 100 renders consecutivos a 1080p para decidir
  si el pipeline de libmpv por software podía sostener el plan.
- **Error literal:** ninguno. `cargo run -p rod-player --example measure`
  terminó correctamente y reportó:
  ```
  media 1.80 ms   p95 2.40 ms   fps 556.1
  ```
- **Qué estaba mal:** no había evidencia numérica del coste, solo la impresión
  de que el vídeo iba fluido en la ventana. La medición usa `untimed` y un
  buffer RGBA de 1920×1080, aislando la llamada de render.
- **Qué aprendí:** 1.80 ms está muy por debajo del límite de 33 ms para 30 fps,
  así que el render SW no obliga a cambiar de arquitectura; el techo observado
  en la ventana viene de la cadencia del vídeo, no de esta conversión.
- **Dónde quedó:** `crates/player/examples/measure.rs`,
  `docs/checklists/slice-0a-mpv.md` pasos 6-7.

## 2026-11-15 - una hora persiguiendo una captura que mentia

- **Intentaba:** verificar en la ventana real que pausar congela el timecode y que
  el seek del slider cae donde se pide, sin pedirle a nadie que mirara la pantalla.
- **Error literal:** ninguna excepcion. Dos capturas separadas 800 ms daban la
  misma firma de pixeles (`2458368/1656`) en la region del timecode Y en la del
  video, en tres procesos distintos. Conclui que la app estaba congelada.
- **Que estaba mal:** la herramienta. `PrintWindow(hdc, 2)` devuelve el ultimo
  frame compuesto de la ventana; con wgpu y la ventana ocluida no se recompone
  nada, asi que la captura es una foto vieja. Lo descarte midiendo el proceso:
  vivo y con 11.8 s de CPU en 9 s de reloj, o sea dibujando a 60 fps.
- **Que aprendi:** para verificar movimiento hay que capturar la pantalla real
  (`CopyFromScreen`) con la ventana restaurada y al frente, no la ventana. Y que
  cuando el resultado es "una persona mira y dice si se congela", pedirlo cuesta
  treinta segundos: los tres controles se confirmaron asi al primer intento,
  despues de una hora de scripts. La medicion automatica se queda donde si vale:
  `cargo run -p rod-player --example controles`, que mide sin ventana y sin
  capturas (seek 7.370 -> 7.371, pausa 0.050 -> 0.050, aid 1 -> 2, ao wasapi).
- **Donde quede:** slice 0c cerrado (commit `0535a91`); checklist con las
  desviaciones frente al oraculo y el paso 6c pendiente (selector de velocidad).

## 2026-11-16 — dos búsquedas en mpv no dan el mismo frame

- **Intentaba:** automatizar en `cargo test` la comparación contra mpv que en el
  slice 0b se hacía a ojo, guardando solo el recorte del subtítulo como golden.
- **Error literal:** ninguno; la comparación daba `0.000 %` desde el primer
  intento. Pero el generador imprimía `frame de mpv en time-pos` dos veces con
  valores distintos — `1.08` y `1.04` — para el mismo `seek` a `1.0`. Con el
  `\fad(1000,1000)` del fixture de variantes, medio frame de diferencia es un
  4 % de alfa: el golden y el render propio habrían estado comparando instantes
  distintos, y el fallo habría apuntado al código de composición.
- **Qué estaba mal:** pedía el frame dos veces, en dos sesiones (una sin
  subtítulos y otra con ellos). Cada `seek` aterriza en el frame más cercano y
  no necesariamente en el mismo. Además `time-pos` no es el instante pedido:
  pedir `1.0` da `1.08` con una fuente de 25 fps.
- **Qué aprendí:** para comparar dos renders hay que fijar el instante con el
  que **dice** mpv, no con el que se pidió: se busca una vez, se captura el
  frame limpio, se añade el `.ass` y `sub-add` redibuja el mismo instante. Y un
  golden con desvanecido es un detector de imprecisiones temporales gratis: fue
  el que delató el problema.
- **Dónde quedé:** slice 2 cerrado. `rod-subs` ya tiene `Lienzo`/`caja` como
  biblioteca (12 tests), `examples/golden.rs` para regenerar y
  `tests/oraculo.rs` con dos golden (`basico`, `variantes`): 0 píxeles por
  encima de 8/255 y máximo 2/255, con libass 0.17.5 y Arial por DirectWrite.
  De paso se arregló `version()`: la versión viene en BCD (`0x01705000` =
  0.17.5) y el primer intento imprimía `112.80.0`.

## 2026-11-16 — mi primer test de Windows CI que no podía arrancar

- **Intentaba:** que los tests nuevos de `rod-subs` pasaran en el CI de Windows.
  Corrían bien en local y en Ubuntu; en Windows el job terminó con
  `STATUS_DLL_NOT_FOUND` (0xc0000135) sobre
  `target/debug/build/rod-subs/<hash>/out/rod_subs-<hash>.exe`.
- **Error literal:** `error: test failed, to rerun pass '-p rod-subs --lib'` y,
  debajo, `process didn't exit successfully ... (exit code: 0xc0000135,
  STATUS_DLL_NOT_FOUND)`.
- **Qué estaba mal:** no era el código. Cargo 1.100 mueve los binarios de test de
  un paquete con build script a `build/<paquete>/<hash>/out`, y ese hash no es el
  `OUT_DIR` del build script (otro hash), así que las DLLs de libass que el
  `build.rs` deja junto a `deps/` no están al lado del `.exe`. Como el import de
  `ass-9.dll` es estático, el proceso muere antes de `main`. En local no se veía
  porque la máquina tiene su propio camino feliz.
- **Qué aprendí:** reproducir la versión del CI (`rustup toolchain install
  1.100.0`, `cargo +1.100.0 test`) convierte "no entiendo el log" en un fallo
  local en dos minutos. Mi primer remedio (copiar las DLLs al `OUT_DIR`) no
  servía, y lo delató comparar los dos hashes. El arreglo real es por PATH en el
  CI; el definitivo es enlazar libass estáticamente en el slice 8.
- **Dónde quedé:** `.github/workflows/ci.yml` (paso de dependencias de Windows),
  `crates/subs/build.rs` (comentario con el porqué) y
  `docs/checklists/slice-2-subs.md` (hallazgo).

## 2026-11-16 — el 2x que medía 1.61x

- **Intentaba:** cerrar el slice 3 con un test que demostrara que `speed = 2`
  duplica el ritmo de reproducción, midiendo reloj de pared contra `time-pos`.
- **Error literal:** ninguna aserción falló, y ese fue el problema: daba
  `1x avanzó 0.660 s, 2x avanzó 1.060 s (1.61x)` en una ventana de 600 ms. Con
  un 2x de verdad, 1.060/0.660 no cuadra.
- **Qué estaba mal:** no era la velocidad. La ventana empezaba en el mismo
  instante en que se quitaba la pausa, y mpv aprovecha ese momento para
  recuperar el retraso del reloj de audio: ese salto inicial es igual con 1x y
  con 2x, así que diluía la razón. En el ejemplo manual, con 800 ms, salía
  `0.651` de 0.800 posibles por lo mismo.
- **Qué aprendí:** para medir una tasa hay que medir en régimen, no en el
  transitorio. Dejar 150 ms de asentamiento, tomar la posición ahí y medir la
  ventana siguiente da `0.600` y `1.200` —2.00x— y el margen del test deja de
  ser una apuesta. Lo mismo sirve para cualquier medición de rendimiento sobre
  mpv: el primer tramo después de un cambio de estado no representa la tasa.
- **Dónde quedé:** `crates/player/tests/controles.rs` (4 tests: pausa, seek,
  `aid` y velocidad; `#![cfg(unix)]` porque el CI de Windows no puede cargar
  libmpv), `crates/player/examples/controles.rs` (la versión manual para
  Windows, ahora con velocidad), `set_speed`/`speed` en `Player`, el selector
  `0.5x…2x` en la barra de transporte, y el CI de Linux generando el clip de 3 s
  con `ffmpeg -f lavfi` antes de los tests.

## 2026-11-17 — capturar la ventana de fuera miente (y molesta)

- **Intentaba:** adjuntar al slice 4 una captura del compositor en una ventana
  más alta que 16:9, para ver las barras negras y los subtítulos alineados.
- **Error literal:** ninguna excepción. La primera captura salió desalineada
  (el video ocupaba 720 px de una imagen de 1000) y la segunda salió con el
  escritorio de Minecraft y un vídeo de YouTube de fondo.
- **Qué estaba mal:** dos cosas distintas. Sin
  `SetProcessDpiAwarenessContext`, `SetWindowPos`/`GetWindowRect`/
  `CopyFromScreen` hablan en unidades virtualizadas: pedí 1000×800 lógicos y
  capturé 1000×800 físicos de una ventana de 1250×1000. Y `SetForegroundWindow`
  no puede traer al frente un proceso que el usuario no pidió, así que
  `CopyFromScreen` copió lo que estaba encima.
- **Qué aprendí:** una captura es evidencia solo si el script controla DPI y
  primer plano; si el escritorio está en uso, no hay captura honesta. Mejor un
  test de la aritmética (que sí se puede repetir) y la captura del slice 0c para
  lo visual, que insistir y grabar la pantalla de otra persona.
- **Dónde quedé:** `crates/app/src/video/geometria.rs` con `escala_letterbox` y
  `rect_de_capa` (9 tests nuevos, 14 en `rod-app`), `video/mod.rs` usando la
  biblioteca, y la desviación del canvas fijo 1920×1080 anotada en la spec.

## 2026-11-17 — `PrintWindow` sí captura una ventana en segundo plano

- **Intentaba:** recuperar la evidencia visual para el slice 6, después de que
  el slice 4 diera la captura por imposible.
- **Error literal:** ninguno; el primer intento funcionó. `PrintWindow(hwnd, hdc,
  PW_RENDERFULLCONTENT)` con `SetProcessDpiAwarenessContext(-4)` devolvió la
  ventana de iced/wgpu completa —157 509 píxeles con contenido en una muestra de
  1/9— con la app detrás de otras ventanas.
- **Qué estaba mal antes:** no era la captura, era el método. `CopyFromScreen`
  copia píxeles de la pantalla, y para eso hay que estar encima; `PrintWindow`
  le pide a la ventana que se dibuje a sí misma en un DC, sin importar qué haya
  arriba. La conclusión del slice 4 («no hay captura honesta con el escritorio
  en uso») valía para `CopyFromScreen`, no para esto.
- **Qué aprendí:** separar «no se puede» de «no lo intenté de la otra forma». La
  captura es barata y repetible; lo que sigue sin poder automatizarse es el
  clic: `PostMessage(WM_LBUTTONDOWN)` no llega a winit, así que la interacción
  se prueba por el `update` del `Program` de canvas con un `Cursor::Available`.
- **Dónde quedé:** `docs/checklists/slice-6-timeline.png` como evidencia del
  slice 6a. El script de captura vive fuera del repo
  (`%TEMP%\opencode\capturar.ps1`) porque es herramienta, no código del proyecto.

## 2026-11-19 — `mouse_event` inyecta el clic en la ventana en primer plano

- **Intentaba:** verificar el botón «Recuperar» del aviso de recovery con un
  clic real, ya que `PostMessage` no llega a winit.
- **Error literal:** ninguno. `SetForegroundWindow(hwnd)` no dio error, pero
  `GetForegroundWindow()` siguió devolviendo otra ventana y los dos clics
  cayeron ahí, no en la app.
- **Qué estaba mal:** `mouse_event`/`SendInput` inyecta en el escritorio, en
  coordenadas de pantalla, y el sistema entrega el botón a quien tenga el foco.
  Windows niega `SetForegroundWindow` a un proceso que no está en primer plano
  (regla anti-robo-de-foco), así que sin `AttachThreadInput` o simular Alt no se
  puede activar nuestra ventana; y activarla le quita el foco a lo que el
  usuario esté haciendo.
- **Qué aprendí:** la evidencia de un clic en una GUI se consigue probando la
  lógica (`update`, `Program::update`) o con un estado sembrado que la app pinte
  al arrancar. Inyectar clics en el escritorio de alguien que está usando la
  máquina no es una opción, ni siquiera «un segundo».
- **Dónde quedé:** `docs/checklists/slice-7b-recovery.md`; el aviso se verifica
  con `slice-7b-recovery-aviso.png` y el camino «Recuperar» con los tests de
  `recovery_pendiente` más `cargar_proyecto`.

## 2026-11-23 - `la_pista_de_audio_cambia_en_mpv` dependía del hardware de audio

- **Intentaba:** verificar en CI que el slice 7d no rompiera nada. El job de
  Ubuntu del run 45186579223 llevaba más de una hora `in_progress` sin logs; se
  canceló y se relanzó.
- **Error literal:** `assertion left == right failed`, `left: None`,
  `right: Some(1)` en `crates/player/tests/controles.rs:96`, junto a
  `couldn't open play stream: No such file or directory` y varios errores ALSA
  (`Unknown PCM default`).
- **Qué estaba mal:** el runner de Ubuntu no tiene dispositivo de audio. mpv
  abre el clip con dos pistas, intenta la salida por defecto, falla y
  deselecciona la pista, así que `aid` pasa a `no` (`None`). El test pasó en el
  run anterior y falló en este: era no determinista, no un regreso de 7d ni de
  8. El test comprueba el mapeo de `set_audio_track`/`audio_track` a la
  propiedad `aid`, no el hardware.
- **Qué aprendí:** un test de propiedades de mpv debe fijar su propio entorno.
  Se llama a `mpv().set_property("ao", "null")` dentro del test antes de cambiar
  de pista; con salida nula la selección no depende de ALSA. El run de 8
  (45196981951) ya había pasado en Ubuntu, así que la corrección se verifica
  con un rerun posterior.
- **Dónde quedó:** `crates/player/tests/controles.rs` y esta entrada.

---

## 2026-11-23 — el menú no mostraba recientes ni recovery en la prueba GUI

- **Intentaba:** verificar con una captura que el menú lee `recientes.json` y
  `recovery.json` de un `%APPDATA%` aislado.
- **Error literal:** ninguno. La app arrancaba, pero la columna de recientes
  estaba vacía y no aparecía el aviso; un `eprintln!` temporal decía
  `recientes=0 aviso=false`.
- **Qué estaba mal:** escribí los fixtures directamente en `%APPDATA%`, pero
  `recovery_io::ruta()` y `recientes::ruta_indice()` añaden el subdirectorio
  `RustyOpenDialogue`. El diagnóstico costó tres capturas porque el síntoma
  parecía un fallo de parseo de serde, no una ruta mal compuesta.
- **Qué aprendí:** antes de depurar el contenido de un archivo de configuración,
  imprime la ruta resuelta. Un `eprintln!` de dos líneas separó «no lee» de
  «no parsea» en un solo arranque. El `eprintln!` se quitó antes del commit.
- **Dónde quedó:** `docs/checklists/slice-9-arranque.md` (evidencia y nota de
  alcance), commit `861042f`.

---

## 2026-11-23 — giro visual: minimalismo corporativo tipo Adobe

- **Decisión del autor:** después de ver el mockup brutalista terminado, pidió un
  estilo «más profesional, algo como Adobe» y pasó dos capturas de PhotoCraft
  (arranque y editor). En la elección guiada eligió **gris Adobe + azul
  corporativo** e **inspector híbrido de 440 px con timeline abajo**.
- **Qué cambia:** la chrome deja de ser casi negra y mostaza; pasa a gris medio
  neutro con acento azul `#1473E6`. La zona de video sigue siendo casi negra.
  El titular display de 58 px, las marcas de registro y el crosshair del
  dropzone desaparecen: el arranque se parece al `Reciente` de PhotoCraft
  (barra lateral estrecha + rejilla de tarjetas `.cdp`).
- **Alternativa descartada:** conservar el mostaza. Era fiel a la spec anterior,
  pero el autor pidió explícitamente el registro corporativo con azul.
- **Riesgo conocido:** el azul de chrome puede confundirse con el color del
  hablante 1 (`#4C8DFF`). Mitigación: el azul de chrome solo aparece en CTA,
  foco y pestaña activa; los colores de hablante siguen mandando en carril,
  punto de la lista y `.ass`, y se mantienen literals.
- **Qué NO cambia:** el flujo (drop → proyecto en memoria → `.cdp`),
  el preview = `.ass` exportado, los seis apartados del menú, el copy funcional
  de `arranque-ux.md`, sin sombras, radios ≤ 3 px y cero emojis.
- **Dónde queda:** plan revisado en
  `docs/superpowers/plans/2026-11-23-port-mockup-inicio-editor.md` y capturas en
  `docs/checklists/slice-12-*`.

## 2026-11-23 — detalles FilmCraft: esquinas y SVG

- **Petición del autor:** «le faltaron ciertos detalles de más redondeados y
  svgs», con la captura de FilmCraft y `github.com/storytold` como referencia
  directa.
- **Problema:** la chrome era completamente cuadrada (radio 3 px) y usaba
  glifos de texto (`＋`, `↶`, `×`) con trazos inconsistentes. FilmCraft usa
  superficies de ~6 px y controles de ~4 px, con iconos de trazo 1,7 px en
  rejilla de 24.
- **Alternativa descartada:** copiar los SVG del repo de ArtCraft. Están bajo
  licencia de marca/asset y el proyecto no debe incorporarlos; se dibujaron
  iconos propios con la misma gramática.
- **Decisión:** `RADIO = 4` para controles y `RADIO_TARJETA = 6` para paneles,
  tarjetas y avisos; test que exige que la tarjeta sea más redondeada que el
  control. Iconos SVG en memoria en `iconos.rs`, teñidos con el filtro del
  widget; se habilitó el feature `svg` de iced (misma dependencia, sin crate
  nueva). Timeline con tira de herramientas funcional (zoom, dividir, buscar).
- **Regla rota a propósito:** la spec antigua fijaba radios ≤ 3 px; ahora el
  techo es 6 px para superficies. Sin sombras ni gradientes.

## 2026-11-23 — cabecera propia y nombre RustyDialogue

- **Petición del autor:** quitar la barra nativa de Windows, hacer la cabecera
  en código, renombrar la app a `RustyDialogue` y arreglar el texto de la
  derecha sin padding y los objetos descentrados.
- **Problema:** `iced` dibujaba la barra del sistema con el título largo; el
  estado de la derecha quedaba pegado al borde, y el contenido de los botones
  de recientes se centraba dentro de la tarjeta en vez de alinearse a la izquierda.
- **Alternativa descartada:** conservar la barra nativa y dejar el título vacío.
  Seguía ocupando 30 px y no permitía los controles SVG de la misma familia que
  el resto del chrome.
- **Decisión:** `.decorations(false)` en el builder; cabecera de 30 px con
  marca, menú, zona arrastrable, estado y botones minimizar/maximizar/cerrar.
  Las acciones usan `window::latest().and_then(...)` (sin `unsafe` ni crates
  nuevas). El contenido de cada tarjeta va dentro de un `container` de 196 px
  para fijar la alineación izquierda; la cabecera gana 10 px de padding lateral.
- **Verificación:** captura `slice-14-inicio-sin-barra.png` (ventana 1600×900,
  sin barra nativa). Los clics en los botones de ventana no se automatizaron:
  `mouse_event` afecta al proceso en primer plano y aquí solo se verifica con
  `PrintWindow`, limitación ya documentada más arriba.

### Reversión del mismo día

- **Resultado:** el arrastre no funcionó. El mensaje `ArrastrarVentana` sí llegaba
  al `update`, pero `window::drag` no movía la ventana. El autor pidió volver a
  la barra nativa; se restauró `.decorations(true)` y se quitaron los mensajes
  y botones de ventana. Se conservan el nombre `RustyDialogue`, el padding del
  estado y la alineación de las tarjetas.
- **Causa probable:** se usó un `button` como zona de arrastre y el id se
  resolvía de forma asíncrona con `window::latest()`. `drag_window()` de winit
  publica `WM_NCLBUTTONDOWN` con el cursor actual y exige que el botón izquierdo
  esté recién presionado: el `button` captura el ratón y la resolución
  asíncrona rompe esa condición. La instrumentación con `mouse_event` tampoco
  fue fiable mientras el autor usaba el equipo, así que la causa quedó como
  hipótesis, no como hecho confirmado.
- **Guía encontrada (para retomarlo con control del ratón):**
  - iced issue #759, comentario de `tsuza`: «Use a `MouseArea` and then use
    `window::drag` when you're inside it» — https://github.com/iced-rs/iced/issues/759
  - iced 0.14.2 ya trae `iced::widget::MouseArea` (en `iced_widget`), con
    `on_press`; es el patrón que falta probar frente al `button`.
  - `iced-window-chrome` tiene el ejemplo `custom_titlebar` y documenta el
    coste real: al quitar el marco se pierden redimensionado y snap de
    Windows, y hay que dibujar handles invisibles — https://lib.rs/crates/iced-window-chrome
  - `toymil` en el mismo issue dice que CSD funciona bien en `master` y avisa
    de un bug con dos `MouseArea` superpuestos (resize debajo de drag).
- **Decisión:** no añadir `iced-window-chrome` ni volver a intentarlo sin poder
  manipular el ratón de forma controlada. Si se retoma: `MouseArea` + id de
  ventana guardado en el estado en el `boot`, y handles de resize.

### Reintento con control del ratón (éxito)

- El autor confirmó que el arrastre funciona con `MouseArea`. La causa del
  fallo anterior era el `button` como zona de arrastre y/o resolver el id de
  forma asíncrona; con el id guardado en `AppState` desde el `boot` y
  `MouseArea::on_press`, `window::drag` se pide en el mismo evento.
- Se añadieron cuatro franjas invisibles con `MouseArea` +
  `window::drag_resize` para recuperar el redimensionado sin marco nativo, y
  botones SVG de minimizar/maximizar/cerrar. Maximizar consulta
  `window::is_maximized` para alternar.
- **Fuente:** se cambió la tipografía por `Segoe UI Variable` (cuerpo, display
  black y seminegrita) y `Cascadia Mono` para etiquetas en Windows. En otros
  sistemas se cae a las fuentes por defecto de iced: no se distribuyen archivos
  ni licencias nuevas. Se aplicó con `.default_font(tema::CUERPO)`.
- Captura: `slice-15-inicio-fuente.png`.

---

## 2026-11-24 — migración del front-end a egui

- **Petición del autor:** iced tomó mucho trabajo para la interfaz; egui ofrece
  mejores capacidades de UI y la base de los proyectos ArtCraft sirve como
  referencia fuerte. Se mantiene el renderer propio con libass.
- **Decisión:** egui solo como front-end. Se descarta `egui-sharkplayer`: usa
  `libmpv2` 6.0 (aquí 7.0.1), crea otro contexto mpv y con `wgpu` hace un
  roundtrip del frame por RAM. `rod-player` y `rod-subs` siguen mandando.
- **Alternativa descartada:** egui 0.35 (wgpu 29) obligaría a reescribir
  `video/mod.rs`. Se ancla egui 0.33 porque `egui-wgpu` 0.33 depende de
  `wgpu 27.0.1`, la versión ya fijada en `Cargo.lock`. Los `.wgsl` no cambian.
- **Decisión:** la composición sigue en GPU mediante un `egui_wgpu::CallbackFn`,
  no en CPU con `Lienzo`: duplicaría el compositor y cambiaría el resultado de
  píxel sin ventaja.
- **Alcance:** `egui_dock` queda fuera; los paneles siguen fijos. El trabajo se
  hace en el worktree `C:/Dev/RustyOpenDialogue-egui` para no tocar los 7
  archivos modificados que quedaron en `main`.
- **Dónde queda:** `docs/superpowers/specs/2026-11-24-egui-migracion-design.md`.

### Cierre del slice 16

- **Problema:** la primera captura falló porque `FontFamily::Name("Segoe UI
  Variable")` no estaba registrado en epaint y el app entraba en pánico al
  dibujar el primer texto.
- **Alternativa descartada:** cargar la fuente del sistema y registrar sus
  bytes; añade un asset y su licencia para un cambio que no afecta a la
  funcionalidad.
- **Decisión:** usar `FontFamily::Proportional` y `Monospace`, que egui ya trae.
  Coste: se pierde la tipografía corporativa específica en Windows; la app
  arranca. Queda como mejora pendiente si se registra la fuente.
- **Evidencia:** `docs/checklists/slice-16-inicio-egui.png`, captura real de la
  ventana de arranque a 1600×900. El editor con video y Linux siguen pendientes.

## 2026-11-30 — el import de auto-subs no cargaba con el TXT al lado

- **Problema:** el usuario eligió el `.srt` de auto-subs, el diálogo cerró y no
  aparecía nada. Tenía el `.txt` de turnos con el mismo nombre al lado, así que
  `importar_autosubs_srt` encontraba el gemelo y llamaba a
  `importar_autosubs_txt` **antes** de guardar `state.pendiente_srt`. Esa
  función lee el SRT de ahí, no recibe el texto como argumento: devolvía
  `Tarea::Ninguna` sin importar ni escribir mensaje de error.
- **Cómo lo encontré:** probé con los archivos reales del usuario
  (`replay-…031a4eeb.srt/.txt`). El parser puro asignaba bien los 5 speakers a
  los 10 cues; el mismo par por `MensajeEditor::DialogoAutosubsSrt` daba 0
  captions. Eso separó el parseo del cableado y señaló la rama del gemelo.
- **Alternativa descartada:** pasar el texto del SRT como argumento a
  `importar_autosubs_txt`. Cambia la firma y deja dos fuentes de verdad para el
  mismo dato; guardar el texto antes de buscar el gemelo es un movimiento de
  una línea y mantiene un solo sitio.
- **Decisión:** `state.pendiente_srt = Some(texto_srt)` antes de mirar si
  existe el `.txt` hermano. Regresión cubierta por un test con un par SRT+TXT
  temporal: 2 captions y 2 hablantes.
- **Evidencia:** con los archivos reales, `AUTOSUBS captions=10 hablantes=5`
  (antes `0/0`). 568 tests del workspace en verde, clippy y fmt limpios.

### Secuelas: tope de 9 hablantes

- **Decisión del usuario:** sin límite de hablantes, pero `1`–`9` y `0` son los
  únicos atajos; desde el undécimo el slot existe con tecla vacía y se puede
  personalizar. Antes `((indice % 9) + 1)` repetía la tecla `1` en el décimo.
- **Cambio:** `hablantes_desde_nombres` asigna `1`..`9`, `0` y `""`;
  `EstadoEditor::tecla_libre` busca entre esas diez y cae a `""`;
  `Comando::Hablante(0)` se agregó al mapa de atajos con la tecla `0`.

## 2026-11-30 — port del fix de Linux perdido al hacer el UI en egui

- **Problema:** el trabajo de campo del 27-nov en CachyOS vivía en el commit
  `d76abbd` de `C:\Dev\RustyOpenDialogue`. Ese repo se convirtió después en una
  rama (`main`) de la app principal, y el port a egui arrancó de un punto más
  antiguo: el commit **no** es ancestro de `rust-native-ui`. El port heredó los
  tres síntomas: config en `/tmp`, `ao=null` en todo Linux y volumen decorativo.
- **Cómo lo encontré:** `git log --all --grep` en el otro checkout y
  `git merge-base --is-ancestor d76abbd HEAD` (salida 1). Los diffs del commit
  son la especificación; se portaron pieza por pieza con TDD.
- **Decisión:** `rutas.rs` centraliza config/caché (APPDATA en Windows, XDG en
  Linux) y los cinco módulos que repetían el `match APPDATA` delegan en él.
  `rod-player` distingue `SalidaAudio::Sistema` de `Nula`: la app usa la real y
  el arnés de tests (`desde_proyecto_en`) la nula. `EditorApp` guarda un espejo
  de `volumen`/`silenciado` para no consultar mpv dos veces por frame. El
  transporte cambia el segundo botón de follow por el selector de pista y mete
  el slider vertical dentro del popup del altavoz.
- **Alternativas descartadas:** el crate `dirs` para cinco rutas (dependencia
  nueva sin necesidad); detectar `DISPLAY`/`WAYLAND_DISPLAY` para decidir la
  salida (heurística que confunde tests con producto); aflojar el gate de 8 ms
  en vez de evitar las lecturas de mpv.
- **Evidencia:** tests nuevos que fallaron antes de implementar — 9 de rutas,
  uno de volumen en mpv, tres mensajes de `EditorApp` (incluido el refresco al
  cambiar de video), el del transporte con dos ComboBox y sin follow duplicado,
  y el de la reserva de ancho (128 → 156 px). Los tests que abrían video usan
  ahora `desde_proyecto_en` con salida nula.

## 2026-11-30 — guardar escribía el video viejo

- **Problema:** al abrir otro video desde el editor y guardar, el `.cdp`
  conservaba la `ruta_video` anterior. Al reabrir, cargaba el video viejo.
- **Causa:** `reemplazar_player` actualizaba `state.video_path`, pero
  `guardar_en` clona `state.editor.proyecto()`, que seguía con la ruta inicial.
- **Alternativa descartada:** parchear solo `guardar_en` copiando `video_path`
  al proyecto allí. Dejaría el proyecto en memoria apuntando a otro video hasta
  el momento de guardar, con lo que cualquier otra lectura seguiría viendo la
  ruta vieja.
- **Decisión:** `reemplazar_player` escribe la ruta nueva en
  `editor.proyecto_mut().ruta_video`, el mismo sitio del que se clona al
  guardar. Dos tests: uno sobre el proyecto en memoria y otro sobre el `.cdp`
  leído de disco.
- **Menú:** «Nuevo proyecto» vuelve a `TODOS` del menú de la cabecera, con sus
  textos ES/EN que ya existían; el test de menú pasa a 5 acciones en Inicio y
  hay un test de kittest que abre Archivo en ambos idiomas.

## 2026-11-30 — icono de ventana y dos variantes del logo

- **Problema:** la app no ponía icono en la ventana: `NativeOptions` solo
  definía `inner_size` y `with_decorations(false)`. Windows mostraba el icono
  genérico y Wayland no tenía `app_id` con el que asociar uno.
- **Alternativa descartada:** añadir un crate para leer SVG en runtime. El
  SVG se convierte una vez a PNG con ImageMagick y se embute con
  `include_bytes!`; el binario no depende de archivos sueltos.
- **Decisión:** `rod_app::opciones_ventana` construye el `ViewportBuilder` con
  `with_icon` (PNG de 512×512) y `with_app_id("com.migue.opendialogue")`.
  El usuario pidió además que el logo dentro de la app no lleve el círculo
  oscuro: `kit::formas_logo` pinta solo las cinco formas de las burbujas y
  deja el fondo a la cabecera. El PNG del sistema **sí** conserva el círculo,
  que es el borde que quieren los iconos del SO.
- **Evidencia:** tests nuevos que fallaron antes de implementar — opciones con
  icono y `app_id`, PNG cuadrado de 512×512 con píxeles opacos, y formas del
  logo sin `Shape::Circle`. El SVG fuente queda en `crates/app/assets/`.

## 2026-11-30 — «Volver al menú» en Archivo

- **Decisión:** nueva orden `Comando::VolverAlInicio` en `Seccion::Archivo`,
  deshabilitada en el inicio; etiquetas ES/EN en el registro de textos.
  `main.rs` cierra el editor y reconstruye la pantalla de inicio con `nuevo()`.
- **Alternativa descartada:** dejar que `editor_app` tratara la orden. El
  cambio de pantalla es del enrutador; el editor solo prepara el estado.
- **Detalle no obvio:** `editor_app::cerrar` aplica el texto en edición y fuerza
  la copia de recuperación (`ultimo_chequeo`/`ultima_escritura` a cero) antes
  de soltar el editor. Sin eso, salir en los primeros segundos de una edición
  podía perder el trabajo: el autosave de 1 s / 15 s no había corrido.

