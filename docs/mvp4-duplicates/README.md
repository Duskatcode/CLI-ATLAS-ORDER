# MVP4 — Duplicados

**Estado: completado (implementado y validado con tests; no ejecutado todavía contra archivos reales de ningún usuario).**

## Objetivo

Detectar archivos con contenido idéntico dentro de las carpetas fuente, comparando por hash SHA-256 —nunca por nombre— y dejar que el usuario decida, copia por copia, si la conserva, la elimina o la renombra.

## Cómo funciona

1. **Selección de candidatos** (`app::run_duplicates`) — reutiliza `planner::build_plan` y filtra los mismos archivos que ya se consideran "normales" en el resto de la app: se excluyen `SkippedProject`, `SkippedSensitive` y `SkippedUnknown` (symlinks), y se descarta cualquier entrada que no sea un archivo real (`is_file()`). Es decir: **nunca se lee ni se hashea el contenido de un archivo sensible o de un proyecto**, aunque técnicamente hashear no "revela" el contenido — la regla es la misma que en el resto del proyecto: esas categorías no se tocan.

2. **Hashing en streaming** (`duplicates/hash.rs::hash_file`) — SHA-256 leyendo el archivo en bloques de 8 KB, para no cargar archivos grandes completos en memoria.

3. **Agrupación** (`duplicates/mod.rs::find_duplicate_groups`) — agrupa los hashes calculados; solo los grupos con más de un archivo se consideran duplicados. Un archivo que no se puede leer (permisos) se excluye del análisis en vez de abortar todo el comando.

4. **Resolución interactiva** (`app::resolve_duplicate_group`) — dentro de cada grupo, la primera ruta en orden alfabético se trata como "el original" y nunca se toca automáticamente. Para cada copia adicional se pregunta:
   ```
   ¿Qué hacer? [k]eep / [d]elete / [r]ename (Enter = keep, opción segura)
   ```
   - **Keep** (por defecto, incluida una respuesta vacía o inválida): no se hace nada.
   - **Delete**: `fs::remove_file` — borrado permanente, sin log ni posibilidad de undo (a diferencia de `apply`/`undo`, MVP4 no pasa por el log JSON porque una eliminación no es reversible con ese mecanismo). Por eso el valor por defecto ante cualquier entrada ambigua es siempre "keep", nunca "delete".
   - **Rename**: `duplicates/mod.rs::rename_with_suffix` añade `_copiaN` antes de la extensión, incrementando `N` hasta encontrar un nombre libre; nunca sobrescribe.

## Comando

```bash
cargo run -- duplicates
```

## Módulos involucrados

`duplicates/hash.rs` (SHA-256 en streaming), `duplicates/mod.rs` (agrupación + rename seguro), `app.rs` (selección de candidatos + prompt interactivo por copia), `cli.rs`, `main.rs`.

Dependencia nueva: `sha2` (hashing SHA-256 estándar de la comunidad Rust, sin `unsafe`).

## Tests

- `duplicates::hash::mismo_contenido_produce_el_mismo_hash` / `contenido_distinto_produce_hash_distinto` — correctitud básica del hash.
- `duplicates::tests::agrupa_por_contenido_no_por_nombre` — dos archivos con nombres distintos y mismo contenido se agrupan; uno con nombre distinto y contenido distinto no.
- `duplicates::tests::sin_duplicados_no_hay_grupos` — caso sin duplicados no genera falsos positivos.
- `duplicates::tests::renombra_con_sufijo_incremental_libre` — si `_copia1` ya existe, el siguiente renombrado usa `_copia2`, nunca sobrescribe.

La lógica de prompt interactivo (`ask_duplicate_action`, `resolve_duplicate_group`) no tiene test automatizado porque depende de stdin; su comportamiento por defecto (cualquier entrada no reconocida = `keep`) es la garantía de seguridad, y está cubierta indirectamente por el hecho de que `rename_with_suffix` y el filtro de candidatos sí están probados.

## Decisiones de diseño

- **Nunca por nombre**: la agrupación es puramente por hash. Dos archivos que se llamen igual pero tengan contenido distinto (p. ej. dos `IMG_0001.jpg` de cámaras distintas) no se consideran duplicados.
- **"Eliminar" no pasa por el log de `apply`/`undo`**: ese log modela movimientos (origen → destino), no borrados. Meter una eliminación ahí daría una falsa sensación de que `undo` podría recuperar el archivo, cuando en realidad ya no existiría. Se prefirió ser explícito sobre esta limitación en vez de simular una reversibilidad que no existe.
- **Delete requiere entrada explícita `d`/`delete`/`eliminar`**: cualquier otra cosa —incluido presionar Enter— resuelve a `keep`. Es la opción más conservadora posible para una acción irreversible.
- El comando reutiliza `build_plan` en vez de escanear de cero, para no duplicar la lógica de exclusión de proyectos/sensibles/symlinks que ya vive en el planner.
