# TUI — Interfaz interactiva (v3: paneles persistentes + animaciones)

**Estado: completado para el flujo principal (Plan → Revisión → Confirmación → Aplicación → Estado). Duplicados, undo, config y mover proyectos completos siguen siendo exclusivos de la CLI en esta versión.**

## Objetivo

Dar a `atlas-order` (sin subcomando) una interfaz interactiva de paneles con `ratatui` + `crossterm`, navegable por teclado, que cubra el flujo principal descrito en el master prompt:

```
Pantalla principal → Seleccionar acción → Escaneo → Planificación → Revisión → Confirmación → Aplicación → Reporte
```

## v2: rediseño a paneles persistentes (estilo lazygit)

La v1 usaba pantallas completas que se reemplazaban entre sí (menú → lista → reporte). El usuario pidió un layout de paneles fijos, al estilo lazygit, y proporcionó un boceto: una caja externa "atlas order" con un sidebar de **Acciones** siempre visible a la izquierda, un panel principal grande a la derecha que cambia de contenido, y una barra de **Estado** abajo a la derecha con el resultado de la última operación y su backup/log.

```
┌ atlas order ───────────────────────────────────┐
│┌ Acciones ┐┌ Bienvenida / Plan ────────────────┐│
││ Plan     ││ (presentación al iniciar, o la    ││
││ Apply    ││  lista del plan con colores)       ││
││ Salir    ││                                    ││
││          │└────────────────────────────────────┘│
││          │┌ Estado ────────────────────────────┐│
││          ││ última operación + último backup   ││
│└──────────┘└─────────────────────────────────────┘│
└─────────────────────────────────────────────────┘
```

## Cómo funciona

### Modelo (`ui/state.rs`)

- **`Focus`** — qué panel recibe las teclas: `Sidebar` (siempre al iniciar) o `MainList` (tras elegir Plan/Apply, mientras se recorre la lista).
- **`MainContent`** — qué muestra el panel principal: `Welcome` (presentación, al iniciar y al volver del panel de lista), `Loading { confirm_apply, receiver }` (el plan se está calculando en un hilo aparte) o `Plan { actions, list_state, confirm_apply }` (la lista ya calculada).
- **`LastRun`** — resultado de la última vez que se ejecutó `apply` en esta sesión (resumen + ruta del log + `finished_at`), para la barra de Estado. `is_flashing()` compara `finished_at.elapsed()` contra `STATUS_FLASH_DURATION` (1.2s) para decidir si mostrarlo resaltado.

### Flujo

1. Al iniciar: sidebar con foco, panel principal en `Welcome`, barra de Estado con "Todavía no se ejecutó ningún plan en esta sesión."
2. `↑/↓`/`j/k` mueven la selección del sidebar; `Enter` sobre "Plan" o "Apply" lanza el cálculo del plan **en un hilo aparte** (`app::build_configured_plan`, la misma función que la CLI) y muestra `Loading` con un spinner animado mientras tanto. Cuando el hilo termina, `on_tick` recibe el resultado por el canal y pasa a `Plan` con el foco en la lista.
3. Con foco en la lista: `↑/↓`/`j/k` recorren los elementos. `Esc`/`q` devuelve el foco al sidebar y el panel principal vuelve a `Welcome`. Si venía de "Apply", aparece un **popup centrado** pidiendo confirmación; `y` (si hay al menos un `Ready`) ejecuta `actions::apply_ready_actions` + `actions::write_log`, actualiza la barra de Estado (con un resaltado breve) y vuelve al sidebar. `n`/Esc cierra el popup sin mover nada.
4. La barra de Estado es la única fuente visible de "¿se ejecutó algo y dónde quedó el backup?" — no hay una pantalla de reporte separada.

### Entrypoint y terminal (`ui/mod.rs`)

`run()` activa el modo raw y la pantalla alterna de la terminal, corre el loop de eventos, y **siempre** restaura la terminal al salir, incluso ante error. El loop ya no bloquea esperando una tecla: usa `event::poll(timeout)` con un `TICK_RATE` de 80ms, así la pantalla se refresca sola aunque no llegue ninguna entrada — es lo que permite animar el spinner y el flash de la barra de Estado.

## Animaciones (inspiradas en lazygit)

Se pidió explícitamente tomar [lazygit](https://github.com/jesseduffield/lazygit) como referencia para detalles de proceso. Cuatro añadidos, todos reales (no cosméticos falsos):

1. **Carga asíncrona del plan con spinner.** `load_plan` lanza `std::thread::spawn` que corre `build_configured_plan` y envía el resultado por un `mpsc::channel`. Mientras tanto, el panel principal muestra un spinner braille (`⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏`, los mismos glifos que usa lazygit) que avanza un fotograma por tick. En una carpeta con pocos archivos el cálculo es tan rápido que el spinner apenas alcanza a rotar un par de fotogramas — se verificó forzando un árbol sintético de ~34.000 subcarpetas y capturando fotogramas sucesivos del spinner en pleno giro (`⠸` → `⠼`) mientras el hilo seguía trabajando de verdad.
2. **Popup de confirmación centrado.** En vez del pie de texto plano de v2, la confirmación de `apply` ahora es un modal (`draw_confirm_popup` + `centered_rect`, con `Clear` antes de dibujar encima) superpuesto al contenido, con botones `y`/`n` resaltados en color — el mismo patrón de popups modales de lazygit.
3. **Flash de la barra de Estado.** Justo después de que `apply` termina, el resumen se muestra en negrita con fondo verde durante `STATUS_FLASH_DURATION` (1.2s), y luego decae solo a texto verde simple. Verificado comparando los códigos ANSI de la línea justo después de confirmar (`\x1b[1m\x1b[38;5;0m\x1b[48;5;2m`, negrita+fondo) contra 1.4s después (`\x1b[38;5;2m`, solo color).
4. **Cursor `❯`.** Tanto el sidebar como la lista del plan usan `highlight_symbol("❯ ")` de `ratatui` en vez de depender solo de un estilo invertido, el mismo indicador visual que usa lazygit en sus paneles.

## Alcance (sin cambios respecto a versiones anteriores)

- **Incluido**: sidebar de acciones, panel principal con presentación/spinner/lista coloreada, barra de estado con última operación + backup, popup de confirmación, animaciones de carga y de finalización.
- **No incluido todavía**: mover proyectos completos (MVP6), duplicados (MVP4), undo (MVP3) y config (MVP5) dentro de la TUI. El sidebar solo lista lo que está realmente implementado.

## Alcance (sin cambios respecto a v1)

- **Incluido**: sidebar de acciones, panel principal con presentación/lista coloreada, barra de estado con última operación + backup.
- **No incluido todavía**: mover proyectos completos (MVP6), duplicados (MVP4), undo (MVP3) y config (MVP5) dentro de la TUI. El sidebar solo lista lo que está realmente implementado.

## Verificación manual

No hay tests automatizados para el loop de eventos ni el render (dependen de una terminal real; ver "Animaciones" arriba para cómo se comprobó cada una específicamente). Además del flujo completo:

1. Pantalla inicial: caja "atlas order", sidebar "Acciones", panel "Bienvenida", barra "Estado" — coincide con el boceto proporcionado por el usuario.
2. `↓` + `Enter` sobre "Apply": aparece `Loading` con spinner, luego la lista con conteos y el popup de confirmación centrado.
3. `y`: el panel principal vuelve a "Bienvenida"; la barra de Estado muestra el resumen con flash verde que decae tras ~1.2s, más la ruta del log. En el sistema de archivos, el archivo apareció realmente movido.
4. `q` desde el sidebar cierra la aplicación con la terminal restaurada a su estado normal.

Todo verificado con un `$HOME` temporal, sin tocar carpetas reales de ningún usuario.

## Módulos involucrados

`ui/mod.rs` (loop no bloqueante con tick), `ui/state.rs` (modelo `App`/`Focus`/`MainContent`/`LastRun`, hilo de carga, `on_tick`), `ui/view.rs` (layout de tres paneles + spinner + popup + flash, con `ratatui`). Sigue reutilizando `app::build_configured_plan`, `actions::apply_ready_actions` y `actions::write_log` sin duplicar lógica.

## Decisiones de diseño

- **Paneles persistentes en vez de pantallas completas**: el sidebar nunca desaparece, coincide con el boceto del usuario y con el modelo mental de lazygit.
- **La barra de Estado reemplaza a una pantalla de "Reporte"**: mostrar el resultado como un dato persistente de la sesión (con un flash de "esto acaba de pasar") en vez de una pantalla que hay que "cerrar".
- **`return_to_sidebar` resetea `main_content` a `Welcome`**: evita arrastrar una lista obsoleta; la próxima vez que se elija Plan/Apply, se recalcula desde cero (con su propio `Loading`).
- **`y` para confirmar Apply se ignora si no hay archivos `Ready`**: evita escribir un log vacío por una pulsación accidental; el popup lo indica explícitamente.
- **El hilo de carga no se cancela, se ignora**: si el usuario presiona `Esc`/`q` mientras `Loading` está activo, `main_content` cambia a `Welcome` y el `Receiver` se suelta; el hilo en segundo plano termina igual (no hay forma segura de interrumpir un `fs::read_dir` a mitad de camino) pero su `send()` simplemente falla en silencio — no hay fuga ni bloqueo.
- **Spinner sin dependencia externa**: los fotogramas braille están escritos a mano en una constante; no se agregó una librería de spinners solo para diez caracteres.

## Próximos pasos naturales para la TUI

- Confirmación por proyecto dentro de la TUI (hoy solo cubre archivos `Ready`).
- Pantallas/paneles para `duplicates`, `undo` y `config`, integrados al mismo sidebar (con sus propios `Loading`/popups reutilizando la misma infraestructura).
- Colores/tema configurables (retomaría el campo `colores` de MVP5, diferido por falta de consumidor).
