# TUI — Interfaz interactiva (v1)

**Estado: completado para el flujo principal (Plan → Revisión → Confirmación → Aplicación → Reporte). Duplicados, undo, config y mover proyectos completos siguen siendo exclusivos de la CLI en esta versión.**

## Objetivo

Dar a `atlas-order` (sin subcomando) una interfaz interactiva de paneles con `ratatui` + `crossterm`, navegable por teclado, que cubra el flujo principal descrito en el master prompt:

```
Pantalla principal → Seleccionar acción → Escaneo → Planificación → Revisión → Confirmación → Aplicación → Reporte
```

## Alcance de esta primera versión

Se decidió acotar la v1 a lo que ese flujo principal necesita, en vez de exponer los cinco comandos de la CLI dentro de la TUI de una sola vez:

- **Incluido**: menú principal, revisión del plan con colores y barra de resumen, confirmación y/n para mover archivos `Ready`, pantalla de reporte.
- **No incluido todavía**: mover proyectos completos (MVP6), duplicados (MVP4), undo (MVP3) y config (MVP5) dentro de la TUI. El menú principal solo muestra las opciones que están realmente implementadas — no hay entradas "no implementado" en la interfaz, porque una TUI con atajos que no hacen nada rompe la sensación de herramienta profesional que pide el master prompt. Esos flujos siguen disponibles vía CLI (`atlas-order undo`, `atlas-order duplicates`, etc.) mientras se añaden a la TUI en una iteración futura.

## Cómo funciona

### Pantallas (`ui/state.rs::Screen`)

1. **MainMenu** — lista navegable: "Plan", "Apply", "Salir". `↑/↓` o `j/k` mueven la selección, `Enter` confirma, `q`/`Esc` sale.
2. **Review** — construye el plan (`app::build_configured_plan`, la misma función que usa la CLI: fuentes resueltas + exclusiones aplicadas) y lo muestra en una lista con scroll. Cada línea está coloreada por `ActionStatus` (verde = Ready, rojo = Conflict, magenta = proyecto, amarillo = Review, gris = omitido). Debajo, una barra (`Gauge`) muestra la proporción de archivos `Ready` sobre el total, más el conteo por estado. Si se entró desde "Apply", aparece un pie de confirmación `y/n`; si se entró desde "Plan", la pantalla es de solo lectura.
3. **Report** — tras confirmar con `y`, se ejecuta `actions::apply_ready_actions` (la misma función que usa `atlas-order apply` en la CLI) y se escribe el log con `actions::write_log`. Se muestra cuántos archivos se movieron, la ruta del log, y cualquier fallo. Cualquier tecla vuelve al menú.

### Entrypoint y terminal (`ui/mod.rs`)

`run()` activa el modo raw y la pantalla alterna de la terminal, corre el loop de eventos, y **siempre** restaura la terminal al salir — incluso si `run_app` devuelve un error a mitad de camino. Esto se verificó deliberadamente: al forzar un error de lectura de eventos en un entorno sin TTY interactivo real, la terminal se restauró correctamente (sin dejar la pantalla alterna ni el modo raw activos).

## Verificación manual

No hay tests automatizados para el loop de eventos ni el render (por la misma razón que los prompts interactivos de la CLI: dependen de una terminal real). Se verificó manualmente end-to-end dentro de una sesión de `tmux` real (con un `$HOME` temporal, sin tocar carpetas reales de ningún usuario):

1. Menú principal se renderiza con las 3 opciones.
2. `Enter` sobre "Plan" muestra la lista con 1 archivo `Ready` y la barra de resumen (`Ready: 1 Conflict: 0 ...`).
3. `q` vuelve al menú; `↓` + `Enter` sobre "Apply" repite el plan y añade el pie `y: mover · n: cancelar`.
4. `y` ejecuta el movimiento real: la pantalla de Reporte mostró "1 archivos movidos correctamente" y la ruta del log; en el sistema de archivos, el archivo efectivamente apareció en `Downloads/Images/`.
5. Cualquier tecla desde Reporte vuelve al menú; `q` desde el menú cierra la aplicación y la terminal quedó en estado normal.

## Módulos involucrados

`ui/mod.rs` (entrypoint, setup/teardown de terminal, loop de eventos), `ui/state.rs` (modelo `App`, transiciones de pantalla, `do_apply`), `ui/view.rs` (render con `ratatui`: `List`, `Gauge`, `Paragraph`, colores por estado). Reutiliza `app::build_configured_plan`, `actions::apply_ready_actions` y `actions::write_log` — la TUI no duplica lógica de negocio, solo la presenta.

Dependencias nuevas: `ratatui` (widgets, layout, estilos) y `crossterm` (terminal raw mode, eventos de teclado).

## Decisiones de diseño

- **Reutilizar, no duplicar**: la TUI llama a las mismas funciones que ya usa y prueba la CLI (`build_configured_plan`, `apply_ready_actions`, `write_log`). Si mañana cambia la lógica de clasificación o de movimiento, la TUI la hereda automáticamente sin tocar `ui/`.
- **Menú solo con lo implementado**: en vez de mostrar 6 opciones y que 4 digan "próximamente", el menú de v1 solo lista lo que funciona de verdad. Es una interfaz más corta pero honesta.
- **Un solo `ListState`, reseteado al volver al menú**: al salir de Review (con Esc/q o tras aplicar), se limpia el estado (`back_to_menu`) para que la próxima vez que se entre al plan se recalcule desde cero, en vez de arrastrar una selección obsoleta sobre datos viejos.
- **`KeyEventKind::Press` explícito**: algunas terminales (especialmente en Windows, pero también algunas configuraciones en Unix con el protocolo Kitty) emiten eventos de press y release por cada tecla; sin este filtro cada tecla se procesaría dos veces.

## Próximos pasos naturales para la TUI

- Confirmación por proyecto dentro de la TUI (hoy solo cubre archivos `Ready`; mover proyectos completos con confirmación individual sigue siendo CLI-only).
- Pantallas para `duplicates`, `undo` y `config`.
- Colores/tema configurables (esto retomaría el campo `colores` de MVP5, diferido en su momento precisamente porque no había todavía un consumidor real).
