# TUI — Interfaz interactiva (v5: todas las acciones a través de un único endpoint)

**Estado: completado. Las siete acciones de Atlas-Order (Scan, Plan, Apply, Undo, Duplicates, Config, Audit) son alcanzables desde la TUI, cada una pasando por el mismo mecanismo de despacho.**

## Objetivo

Dar a `atlas-order` (sin subcomando) una interfaz interactiva de paneles con `ratatui` + `crossterm`, navegable por teclado, donde **toda acción de Atlas-Order se realice a través de la interfaz** — no solo un subconjunto — y donde cualquier acción nueva se integre por el mismo mecanismo, sin caminos especiales por fuera de él.

```
Pantalla principal → Seleccionar acción → Escaneo/Cálculo → Revisión → Confirmación → Aplicación → Estado
```

## v4: el endpoint unificado

Hasta la versión anterior, la TUI solo cubría Plan y Apply (archivos `Ready`); el resto de comandos de la CLI (`scan`, `undo`, `duplicates`, `config`, mover proyectos dentro de `apply`) no tenían camino en la interfaz. Se pidió explícitamente que **toda acción pase por la interfaz**, y que cualquier acción sin representación ahí tenga "un endpoint" — es decir, un mecanismo único y consistente, no un método distinto por cada comando.

### El endpoint (`ui/state.rs`)

Dos funciones, una de salida y una de entrada, son el único camino de cualquier acción:

- **`dispatch(kind: ActionKind)`** — el endpoint de salida. Recibe un `ActionKind` (`Scan`, `Plan`, `Apply`, `Undo`, `Duplicates`, `Config` o `Audit`), lanza un `std::thread::spawn` que ejecuta la lógica correspondiente (siempre reutilizando las mismas funciones que usa la CLI: `app::build_configured_plan`, `app::duplicate_candidates`, `actions::find_latest_log`, `config::write_default_config_if_missing`, `audit::audit_projects`, etc.) y envía un `ActionOutput` por un `mpsc::channel`. Mientras tanto, `main_content` pasa a `Loading(kind)` con el spinner animado.
- **`on_action_output(kind, output)`** — el endpoint de entrada, llamado desde `on_tick` cuando el canal entrega el resultado. Decide qué `MainContent` mostrar según `(kind, output)`. Agregar una acción nueva significa añadir una rama en `dispatch` y una rama aquí — nada más; no hay lógica de negocio duplicada en `ui/view.rs`, que solo dibuja lo que ya calculó el endpoint.

Ninguna tecla del sidebar ejecuta nada directamente: todas pasan por `dispatch`.

### Sidebar completo

```
Scan       -> listar lo que hay, sin clasificar
Plan       -> revisar el plan de organización, sin modificar nada
Apply      -> mover archivos Ready + proyectos confirmados uno a uno
Undo       -> revertir la última aplicación
Duplicates -> detectar y resolver duplicados por contenido (SHA-256)
Config     -> crear/ver la configuración efectiva
Audit      -> revisar si Projects/ está bien organizada por tecnología
Salir      -> cerrar Atlas-Order
```

### Qué hace cada acción en la TUI

- **Scan** — lista de rutas sin clasificar (`[archivo]`/`[carpeta]`/`[symlink]`), navegable, solo lectura.
- **Plan** — igual que antes: lista coloreada por `ActionStatus` con línea de conteos arriba, solo lectura.
- **Apply** — dos fases, igual que la CLI:
  1. Popup de confirmación por lotes para los archivos `Ready`.
  2. Si el plan incluye carpetas de proyecto (`SkippedProject`), pasa a `ConfirmProjects`: un popup **por cada proyecto, uno a la vez** (nunca "sí a todos"), con una vista de progreso ("Proyecto 2/3") detrás. Al terminar, todos los movimientos (archivos + proyectos) se combinan en un único log, igual que en la CLI.
- **Undo** — busca el último log no revertido; si no hay ninguno, lo dice y no hace nada. Si hay uno, muestra un popup con cuántos archivos se restaurarán; `y` ejecuta `actions::undo_moves` y marca el log como deshecho si se restauró todo.
- **Duplicates** — calcula los grupos por SHA-256 (reutilizando `app::duplicate_candidates`, que excluye proyectos/sensibles/protegidos/backups/symlinks) y los aplana a una lista de "duplicados pendientes" (el original de cada grupo nunca aparece en la lista, nunca se toca). Navegación con `↑/↓`; `d` elimina el duplicado seleccionado, `r` lo renombra con sufijo (nunca sobrescribe); cualquier otra tecla lo deja "pendiente" — el mismo default seguro que la CLI.
- **Config** — crea `~/.atlas-order/config.toml` si falta (nunca sobrescribe uno existente) y muestra fuentes/exclusiones efectivas.
- **Audit** — revisa `Projects/` de cada fuente y reporta proyectos sin organizar por tecnología, en la tecnología equivocada, o cosas que no deberían estar ahí. Solo lectura: nunca corrige nada, ni con confirmación.

## Cómo funciona

### Modelo (`ui/state.rs`)

- **`ActionKind`** — las seis acciones posibles; `SIDEBAR_ACTIONS` mapea cada una a su etiqueta.
- **`Focus`** — `Sidebar` o `MainList`, qué panel recibe las teclas de navegación.
- **`MainContent`** — qué muestra el panel principal: `Welcome`, `Loading(ActionKind)`, `Scan`, `Plan`, `ConfirmProjects`, `UndoEmpty`, `ConfirmUndo`, `Duplicates`, `Config`. Cada variante corresponde 1:1 a una etapa de alguna acción.
- **`LastRun`** — resumen + ruta de log de la última operación mutable (`Apply` o `Undo`) en la sesión, para la barra de Estado, con el flash de 1.2s ya descrito en v3.

### Entrypoint y terminal (`ui/mod.rs`, sin cambios)

`run()` activa el modo raw y la pantalla alterna, corre el loop de eventos con `event::poll` no bloqueante (tick de 80ms), y siempre restaura la terminal al salir.

## Animaciones (inspiradas en lazygit, sin cambios respecto a v3)

1. **Spinner de carga real** — cada `dispatch` corre en un hilo aparte; el spinner braille anima mientras tanto. Ahora cubre las seis acciones, no solo Plan/Apply (p. ej. `Duplicates` puede tardar de verdad si hay muchos archivos que hashear, y el spinner lo refleja).
2. **Popups centrados** — no solo para Apply: `ConfirmProjects` y `ConfirmUndo` usan el mismo patrón (`Clear` + overlay).
3. **Flash de la barra de Estado** — ahora también se dispara tras `Undo`, no solo tras `Apply`.
4. **Cursor `❯`** — en el sidebar y en las listas de Scan/Plan/Duplicates.

## Editar el plan: ignorar elementos antes de aplicar

Dentro de la lista de `Plan` (y de la primera pantalla de `Apply`, que reutiliza el mismo panel), la tecla `i` marca/desmarca el elemento seleccionado como "ignorado". Un elemento ignorado nunca se mueve, sin importar su estado — ni siquiera si es `Ready` o una carpeta de proyecto detectada.

- **Es puramente de esta sesión de pantalla**, no de config: vive en un `HashSet<usize>` dentro de `MainContent::Plan`. Un nuevo `Plan` o `Apply` recalcula el plan desde cero (nuevo `dispatch`) y empieza sin nada ignorado — no hay ningún archivo persistente involucrado.
- El resumen superior del panel (`Ready: N  Conflict: N  ... Ignorados: N`) y el popup de confirmación de `Apply` (`¿Mover N archivos Ready?`) descuentan los elementos ignorados en tiempo real.
- Visualmente, un elemento ignorado se muestra con la etiqueta `[Ignored]` y el origen tachado, en gris.
- La segunda fase de `Apply` (`ConfirmProjects`, una confirmación por carpeta de proyecto) también respeta lo ignorado: un proyecto ignorado en el panel de `Plan` nunca llega a preguntarse.

## Bug corregido: el conteo de fallos se perdía si había proyectos pendientes

`apply_ready_files` movía los archivos `Ready` y, si además había carpetas de proyecto detectadas, pasaba a `ConfirmProjects` — pero solo llevaba `result.moved` a ese estado; `result.failed` se descartaba. `finalize_confirm_projects` terminaba llamando `finish_apply(moved_so_far, 0)`, con el conteo de fallos fijo a `0` sin importar cuántos archivos `Ready` hubieran fallado de verdad (p. ej. un error de permisos). El resumen final ("Apply: N movidos correctamente") ocultaba el fallo por completo cuando, en el mismo `Apply`, también había al menos un proyecto detectado.

Se corrigió agregando `failed_so_far: usize` a `MainContent::ConfirmProjects`, calculado una vez en `apply_ready_files` y arrastrado sin cambios hasta `finish_apply` en `finalize_confirm_projects`. Cubierto por el test `ui::state::tests::fallo_al_mover_ready_no_se_pierde_cuando_hay_proyectos_pendientes`.

## Verificación manual

No hay tests automatizados para el loop de eventos ni el render. Se verificó end-to-end en `tmux`, con un `$HOME` temporal (nunca se tocaron carpetas reales de ningún usuario), cubriendo las seis acciones en una sola sesión:

1. **Scan**: mostró correctamente 4 elementos (1 carpeta, 3 archivos) sin clasificar.
2. **Duplicates**: con dos archivos de contenido idéntico, detectó el par y lo listó como "pendiente"; `r` lo renombró (`copia2_copia1.txt`), verificado en el sistema de archivos.
3. **Config**: creó `config.toml` y mostró las tres fuentes por defecto.
4. **Apply**: con 3 archivos `Ready` + 1 carpeta de proyecto, el popup por lotes movió los archivos y luego apareció el popup individual del proyecto; tras confirmar ambos, los 4 elementos aparecieron movidos en el sistema de archivos real, en un log combinado.
5. **Undo**: mostró "4 archivos serán restaurados", y tras confirmar, los 4 volvieron exactamente a su ubicación original — verificado en disco.
6. **Undo otra vez**: mostró "No hay ninguna operación previa registrada para deshacer" — confirma que el log quedó marcado como consumido.

## Módulos involucrados

`ui/mod.rs` (loop no bloqueante), `ui/state.rs` (el endpoint: `ActionKind`, `dispatch`, `on_action_output`, y el manejo de teclas de cada `MainContent`), `ui/view.rs` (un `draw_*` por variante de `MainContent`, más los popups). Reutiliza `app::build_configured_plan`, `app::duplicate_candidates`, `actions::*`, `config::*` y `duplicates::*` — la TUI no reimplementa ninguna regla de negocio, solo la presenta y la dispara.

## Decisiones de diseño

- **Un solo endpoint de entrada y uno de salida**: `dispatch`/`on_action_output` son el único lugar donde se decide qué hacer con cada `ActionKind`. Añadir una séptima acción no requiere tocar `on_key_sidebar` ni `ui/mod.rs`, solo agregar una rama en cada uno de esos dos métodos.
- **`duplicate_candidates` se extrajo a `app.rs`** para que la CLI y la TUI apliquen exactamente el mismo criterio de exclusión (de paso se corrigió que no excluía `Protected` ni `Backup`, un vacío heredado de antes de que esas categorías existieran).
- **`Apply` con proyectos usa un estado propio (`ConfirmProjects`) en vez de reutilizar `Plan`**: la semántica es distinta (una confirmación por elemento, con progreso, nunca "sí a todos"), así que mezclarlo con la lista de `Plan` hubiera sido forzado.
- **`Duplicates` nunca pregunta con un popup por cada decisión**: a diferencia de Apply/Undo/proyectos (acciones de una sola vez), resolver duplicados es una tarea de navegar y decidir varias veces seguidas; un popup por cada `d`/`r` hubiera sido más lento que útil. La seguridad viene de que el default (cualquier tecla que no sea `d`/`r`) es "no hacer nada".
- **El hilo de `dispatch` no se cancela, se ignora**: igual que en v3, si el usuario sale de `Loading` con Esc, el hilo en segundo plano termina solo y su `send()` falla en silencio.

## Alcance restante

No queda ninguna acción de la CLI sin representación en la TUI. Los próximos pasos naturales son de refinamiento, no de cobertura:

- Colores/tema configurables (retomaría el campo `colores` de MVP5, diferido por falta de consumidor).
- Selección múltiple en `Duplicates` (hoy es de a un elemento por vez).
- Historial de logs navegable en `Undo` (hoy solo ofrece el más reciente, igual que la CLI).
