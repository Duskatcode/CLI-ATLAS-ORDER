# TUI — Interfaz interactiva (v2: paneles persistentes)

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
- **`MainContent`** — qué muestra el panel principal: `Welcome` (presentación de qué es Atlas-Order, visible al iniciar y cada vez que se vuelve del panel de lista) o `Plan { actions, list_state, confirm_apply }` (la lista calculada al elegir una acción).
- **`LastRun`** — resultado de la última vez que se ejecutó `apply` en esta sesión (resumen + ruta del log), para la barra de Estado. Persiste hasta la siguiente ejecución; no se pierde al volver al sidebar.

### Flujo

1. Al iniciar: sidebar con foco, panel principal en `Welcome`, barra de Estado con "Todavía no se ejecutó ningún plan en esta sesión."
2. `↑/↓`/`j/k` mueven la selección del sidebar; `Enter` sobre "Plan" o "Apply" construye el plan (`app::build_configured_plan`, la misma función que la CLI) y pasa el foco al panel principal, que ahora muestra la lista coloreada por `ActionStatus` con una línea de conteos arriba. "Apply" además añade un pie `y/n`.
3. Con foco en la lista: `↑/↓`/`j/k` recorren los elementos. `Esc`/`q` devuelve el foco al sidebar y el panel principal vuelve a `Welcome`. Si venía de "Apply" y hay al menos un archivo `Ready`, `y` ejecuta `actions::apply_ready_actions` + `actions::write_log`, actualiza la barra de Estado con el resumen y la ruta del log, y vuelve al sidebar.
4. La barra de Estado es la única fuente visible de "¿se ejecutó algo y dónde quedó el backup?" — no hay una pantalla de reporte separada como en v1.

### Entrypoint y terminal (`ui/mod.rs`, sin cambios respecto a v1)

`run()` activa el modo raw y la pantalla alterna de la terminal, corre el loop de eventos, y **siempre** restaura la terminal al salir, incluso ante error.

## Alcance (sin cambios respecto a v1)

- **Incluido**: sidebar de acciones, panel principal con presentación/lista coloreada, barra de estado con última operación + backup.
- **No incluido todavía**: mover proyectos completos (MVP6), duplicados (MVP4), undo (MVP3) y config (MVP5) dentro de la TUI. El sidebar solo lista lo que está realmente implementado.

## Verificación manual

Igual que en v1, no hay tests automatizados para el loop de eventos ni el render (dependen de una terminal real). Se verificó end-to-end en una sesión de `tmux` real, con un `$HOME` temporal, sin tocar carpetas reales de ningún usuario:

1. Pantalla inicial: caja "atlas order", sidebar "Acciones" con Plan/Apply/Salir, panel "Bienvenida" con el texto de presentación, barra "Estado" con el mensaje inicial — capturada y comparada visualmente contra el boceto proporcionado por el usuario, coincide.
2. `↓` + `Enter` sobre "Apply": el panel principal cambia a la lista con la línea de conteos (`Ready: 1 Conflict: 0 ...`) y aparece el pie `y: mover · n: cancelar`.
3. `y`: el panel principal vuelve a "Bienvenida"; la barra de Estado pasa a mostrar `Apply: 1 archivos movidos correctamente.` y `Último backup: .../.atlas-order/logs/<timestamp>.json`. En el sistema de archivos, el archivo apareció realmente en `Downloads/Images/`.
4. `q` desde el sidebar cierra la aplicación con la terminal restaurada a su estado normal.

## Módulos involucrados

`ui/mod.rs` (sin cambios), `ui/state.rs` (modelo `App`/`Focus`/`MainContent`/`LastRun`), `ui/view.rs` (layout de tres paneles con `ratatui`: `Layout` horizontal sidebar+columna derecha, `Layout` vertical contenido+estado dentro de la columna derecha). Sigue reutilizando `app::build_configured_plan`, `actions::apply_ready_actions` y `actions::write_log` sin duplicar lógica.

## Decisiones de diseño

- **Paneles persistentes en vez de pantallas completas**: el sidebar nunca desaparece, coincide con el boceto del usuario y con el modelo mental de lazygit (siempre ves dónde estás y qué más puedes hacer).
- **La barra de Estado reemplaza a la pantalla de "Reporte" de v1**: es más lazygit-like mostrar el resultado como un dato persistente de la sesión (visible todo el tiempo) que como una pantalla que hay que "cerrar" presionando cualquier tecla.
- **`return_to_sidebar` resetea `main_content` a `Welcome`**: evita arrastrar una lista obsoleta después de aplicar o cancelar; la próxima vez que se elija Plan/Apply, se recalcula desde cero.
- **`y` para confirmar Apply se ignora si no hay archivos `Ready`**: evita escribir un log vacío por una pulsación accidental.

## Próximos pasos naturales para la TUI

- Confirmación por proyecto dentro de la TUI (hoy solo cubre archivos `Ready`).
- Pantallas/paneles para `duplicates`, `undo` y `config`, integrados al mismo sidebar.
- Colores/tema configurables (retomaría el campo `colores` de MVP5, diferido por falta de consumidor).
