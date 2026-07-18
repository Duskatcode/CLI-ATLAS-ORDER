# MVP3 — Undo

**Estado: completado (implementado y validado con tests; no ejecutado todavía contra un log real de un usuario).**

## Objetivo

Poder revertir la última ejecución de `apply`, restaurando cada archivo a su ubicación original, sin arriesgarse a sobrescribir nada que haya cambiado desde entonces.

## Cómo funciona

1. **Localizar el último log** (`actions/undo.rs::find_latest_log`) — busca en `~/.atlas-order/logs/` el archivo `<timestamp>.json` con el timestamp más alto. Los logs ya deshechos se renombran a `<timestamp>.json.undone` (ver paso 4), así que dejan de tener extensión `.json` y quedan excluidos automáticamente de la búsqueda — no hace falta un índice aparte.

2. **Confirmación** (`app::run_undo`) — igual que en `apply`, se muestra cuántos archivos se van a restaurar y se pide `y/N` antes de tocar nada.

3. **Restauración** (`actions/undo.rs::undo_moves`) — para cada `MoveRecord` del log (origen y destino originales de `apply`), se intenta mover el archivo de vuelta de `destination` a `source`, pero **nunca a la fuerza**:
   - Si `destination` ya no existe (el usuario lo movió, renombró o borró después de aplicar) → se omite y se reporta el motivo.
   - Si `source` ya tiene algo (un archivo nuevo, o el usuario deshizo el cambio a mano) → se omite y se reporta el motivo, para no sobrescribir.
   - Si ninguna de esas condiciones aplica, se mueve de verdad con `fs::rename`, creando la carpeta padre del origen si hiciera falta.

4. **Marcar como deshecho** (`actions/undo.rs::mark_as_undone`) — solo si **todos** los movimientos del log se restauraron con éxito, el log se renombra a `.json.undone`. Si quedó algo pendiente (omitido), el log se deja tal cual para que el usuario pueda volver a correr `undo` después de resolver el conflicto manualmente.

## Comando

```bash
cargo run -- undo
```

## Módulos involucrados

`actions/undo.rs` (buscar log, revertir, marcar como deshecho), `actions/log.rs` (formato `ApplyLog` compartido con `apply`), `app.rs` (orquestación + prompt), `cli.rs`, `main.rs`.

## Tests

- `encuentra_el_log_mas_reciente_e_ignora_los_deshechos` — con tres logs (`100.json`, `300.json`, `200.json.undone`), confirma que se elige `300.json` y se ignora el ya deshecho.
- `restaura_archivos_a_su_ubicacion_original` — caso feliz: el archivo vuelve a su origen y desaparece del destino.
- `no_sobrescribe_si_ya_hay_algo_en_el_origen` — si el origen ya está ocupado, no se toca nada y se reporta como omitido.
- `omite_si_el_destino_registrado_ya_no_existe` — si el archivo ya no está donde el log dice, se omite en vez de fallar con pánico.
- `marcar_como_deshecho_renombra_el_log` — confirma que tras marcarlo, `find_latest_log` deja de verlo.

Todos usan directorios temporales aislados; ninguno lee ni escribe en `~/.atlas-order` real.

## Decisiones de diseño

- **Nunca sobrescribir** es la regla central de este módulo: el costo de omitir una entrada y que el usuario la resuelva a mano es mucho menor que el de un `undo` que borre por accidente algo que el usuario creó después de la aplicación original.
- El log solo se marca como deshecho si el undo fue 100% exitoso, para evitar el caso "deshice 8 de 10 archivos, pero el log ya no aparece como pendiente y pierdo rastro de los otros 2".
- No hay borrado de logs `.undone`: se acumulan en `~/.atlas-order/logs/` como historial. Una posible limpieza periódica queda fuera de alcance de MVP3.
- `undo` solo revierte **la última** ejecución no deshecha, no un histórico completo con selección — eso, si se necesita, sería una extensión natural para la futura TUI (listar logs y elegir cuál deshacer).
