# MVP2 — Apply

**Estado: completado (implementado y validado con tests; no ejecutado todavía contra carpetas reales de ningún usuario).**

## Objetivo

Mover archivos de verdad, pero solo los que el plan marcó como `Ready`, nunca sin confirmación explícita, y dejando un registro auditable de cada movimiento.

## Cómo funciona

1. **Confirmación primero** (`app::run_apply`) — se construye el plan (igual que en `plan`) y se muestra un resumen:
   ```
   N archivos serán movidos.
   N conflictos (no se tocarán).
   N proyectos omitidos (no se tocarán).
   ¿Continuar? [y/N]
   ```
   Solo una respuesta afirmativa (`y`, `yes`, `s`, `si`, `sí`) continúa. Cualquier otra cosa, o un error de lectura de stdin, cancela sin tocar nada.

2. **Ejecución** (`actions/executor.rs`) — `apply_ready_actions` recorre las acciones del plan y **solo actúa sobre `ActionStatus::Ready`**. Para cada una:
   - Crea la carpeta destino con `create_dir_all` si no existe (p. ej. `Downloads/Images/`).
   - Mueve el archivo con `fs::rename`.
   - Si falla (permisos, disco distinto, etc.), se registra el error y se sigue con el resto — un fallo individual no aborta la operación completa.

   `Conflict`, `SkippedProject`, `SkippedSensitive`, `SkippedUnknown` y `Review` **nunca se tocan**, sin excepción: el filtro por `ActionStatus::Ready` es la única puerta de entrada a `move_file`.

3. **Log JSON** (`actions/log.rs`) — cada movimiento exitoso se registra en `~/.atlas-order/logs/<timestamp_unix>.json`:
   ```json
   {
     "timestamp_unix": 1737229200,
     "moves": [
       { "source": "/Users/tu/Downloads/foto.png", "destination": "/Users/tu/Downloads/Images/foto.png" }
     ]
   }
   ```
   Este formato es el que leerá MVP3 (`undo`) para revertir la última ejecución.

4. **Reporte final** — cuántos archivos se movieron correctamente y el detalle de cualquier fallo.

## Comando

```bash
cargo run -- apply
```

## Módulos involucrados

`actions/executor.rs` (mover), `actions/log.rs` (registrar), `app.rs` (orquestación + prompt interactivo), `cli.rs`, `main.rs`.

## Tests

- `actions::executor::mueve_solo_acciones_ready_y_crea_carpeta_destino` — verifica creación de carpeta destino y movimiento real en un directorio temporal.
- `actions::executor::nunca_toca_acciones_que_no_son_ready` — verifica que un archivo `SkippedSensitive` permanece intacto.
- `actions::log::escribe_y_relee_el_log` — verifica que el JSON escrito es válido y se puede volver a deserializar (contrato que usará `undo`).

Todos los tests usan directorios temporales aislados; ninguno toca `~/.atlas-order` real ni las carpetas fuente reales del usuario.

## Decisiones de diseño

- `fs::rename` en vez de copiar+borrar: es atómico dentro del mismo volumen y evita estados intermedios inconsistentes. Si el usuario tiene las carpetas fuente en volúmenes distintos, `rename` fallaría con `EXDEV` y ese archivo caería en `failed` sin afectar al resto — un caso a revisar si aparece en uso real, pero no se resuelve de forma especulativa aquí.
- El timestamp del log es Unix epoch en segundos (sin dependencia de `chrono`), suficiente para ordenar y para que MVP3 identifique "la última ejecución".
- La confirmación es un simple prompt de texto (`y/N`) por stdin, coherente con que MVP1-2 son CLI puro; la confirmación interactiva rica (con checkboxes, etc.) es cosa de la TUI futura.
