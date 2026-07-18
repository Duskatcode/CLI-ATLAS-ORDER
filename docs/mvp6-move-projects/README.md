# MVP6 — Mover proyectos completos

**Estado: completado. Verificado con un smoke test end-to-end en un `$HOME` temporal (no se tocaron carpetas reales de ningún usuario).**

## Objetivo

Permitir mover una carpeta de proyecto completa (detectada por `projects::is_project`) a `<carpeta_fuente>/Projects/<nombre>`, sin romper la garantía central de Atlas-Order: **nunca automáticamente**, siempre con confirmación explícita — y en este caso, una confirmación por proyecto, no por lote.

## Cómo funciona

No se añadió un comando nuevo: el master prompt no define uno para este paso, así que MVP6 extiende `atlas-order apply`, que ya era "el comando que cambia el disco". Ahora `apply` tiene dos fases independientes:

1. **Archivos `Ready`** (igual que MVP2): una sola confirmación por lotes cubre todos los archivos con extensión reconocida.
2. **Carpetas de proyecto** (`ActionStatus::SkippedProject`, MVP1): **nunca** entran en el lote anterior. Por cada una, `app::apply_confirmed_projects` pregunta individualmente:
   ```
   ¿Mover el proyecto completo '<origen>' a '<destino>'? [y/N]
   ```
   Solo una `y` explícita para *esa carpeta en concreto* la mueve. Cualquier otra respuesta —incluida vacía— la deja intacta y se sigue con la siguiente. No hay opción de "sí a todos".

3. **Destino**: `<carpeta_fuente>/Projects/<nombre-original-de-la-carpeta>`. Si ya existe algo ahí, esa carpeta se omite automáticamente (sin preguntar) y se reporta — nunca se sobrescribe.

4. **Ejecución**: `actions::move_path` (antes `move_file`, renombrado y hecho público en este paso) — crea la carpeta padre del destino si hace falta y usa `fs::rename`, que mueve una carpeta completa con todo su contenido en una sola operación atómica dentro del mismo volumen.

5. **Log y undo**: los movimientos de archivos `Ready` y de proyectos confirmados se combinan en **un solo log JSON** por invocación de `apply` (en vez de dos logs separados), para que `undo` revierta toda la ejecución de una sola vez. `actions::undo_moves` no necesitó ningún cambio: ya operaba de forma genérica sobre pares origen/destino con `fs::rename`, sin importar si es un archivo o una carpeta.

## Comando

```bash
cargo run -- apply
```

Verificado manualmente end-to-end con un `$HOME` temporal: un archivo `Ready` y una carpeta de proyecto (`Cargo.toml` + `main.rs` dentro) confirmados por separado; ambos aparecieron movidos correctamente (la carpeta con su contenido intacto en `Projects/`), y un `undo` posterior restauró los dos a su ubicación original en una sola operación.

## Módulos involucrados

`actions/executor.rs` (`move_path` genérico, reutilizado por MVP2 y MVP6), `app.rs` (`apply_confirmed_projects`, orquestación de las dos fases + log combinado), `cli.rs`.

## Tests

- `actions::executor::move_path_mueve_una_carpeta_completa_con_su_contenido` — confirma que una carpeta con varios archivos dentro se mueve completa y su contenido permanece íntegro en el destino.
- El flujo interactivo de confirmación por proyecto (`apply_confirmed_projects`) no tiene test automatizado por la misma razón que el resto de prompts de esta CLI (`ask_duplicate_action` en MVP4, `confirm` en MVP2/3): dependen de stdin. Su comportamiento de seguridad —cualquier respuesta que no sea `y` explícita deja la carpeta intacta— se verificó con el smoke test manual descrito arriba.

## Decisiones de diseño

- **Sin comando nuevo**: se prefirió extender `apply` (que ya requiere confirmación y ya escribe logs) en vez de introducir `atlas-order move-projects`, que no está en la lista de comandos del master prompt y hubiera duplicado la lógica de resumen/log/confirmación.
- **Confirmación por proyecto, no por lote**: a diferencia de los archivos `Ready` (donde un solo "sí" mueve todos los archivos reconocidos de una vez, porque son acciones de bajo riesgo e individualmente reversibles), cada proyecto es una decisión de mayor peso —puede ser un repositorio de trabajo activo— así que exige su propio "sí" explícito.
- **Log combinado, no dos logs**: una ejecución de `apply` es, desde la perspectiva del usuario, "una operación". Que `undo` la revierta completa de una sola vez es más predecible que tener que correr `undo` dos veces para deshacer una sola invocación de `apply`.
- **Conflicto de destino se omite en silencio, no se pregunta**: si `Projects/<nombre>` ya existe, no tiene sentido preguntar "¿mover de todas formas?" cuando la respuesta correcta nunca es sobrescribir; se reporta y se sigue, igual que el resto de conflictos en Atlas-Order.
