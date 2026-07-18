# MVP1 — Scan y Plan

**Estado: completado.**

## Objetivo

Analizar `~/Downloads`, `~/Desktop` y `~/Documents`, clasificar lo que hay y mostrar un plan de organización propuesto, sin modificar el sistema de archivos en absoluto.

## Cómo funciona

1. **Scan** (`scanner/`) — recorre el primer nivel de cada carpeta fuente. No entra a subcarpetas, no lee contenido de archivos, tolera errores de permisos devolviendo listas vacías en vez de fallar.
2. **Plan** (`planner/`) — para cada elemento escaneado decide categoría y estado:
   - Carpeta con marcadores de proyecto (`projects/detector.rs`: `.git`, `Cargo.toml`, `package.json`, `go.mod`, etc., búsqueda recursiva hasta 10 niveles, sin seguir symlinks) → `Projects` / `SkippedProject`.
   - Archivo sensible (`classifier/category.rs`: `.env`, `.pem`, `.key`, `.p12`, `credentials.json`, `token.json`, `id_rsa`, `id_ed25519`) → `Sensitive` / `SkippedSensitive`.
   - Código suelto en la raíz (`main.rs`, `index.ts`, `app.py`, `script.sh`, ...) → `Review` / `Review`.
   - Extensión reconocida (`classifier/extensions.rs`) → categoría correspondiente / `Ready`.
   - Extensión desconocida o carpeta sin marcadores de proyecto → `Review`.
   - Destino ya existente en disco → `Conflict`, sin importar la categoría original.
   - Symlink → `SkippedUnknown`, nunca se sigue.
3. **Report** (`report/printer.rs`) — imprime el plan agrupado por categoría, con motivo cuando aplica, y un resumen de totales por estado.

## Comandos

```bash
cargo run -- scan   # solo lista lo encontrado
cargo run -- plan   # escanea + clasifica + muestra el plan completo
```

Ninguno de los dos escribe en disco.

## Módulos involucrados

`types.rs`, `scanner/`, `classifier/`, `projects/`, `planner/`, `report/`, `config/` (fuentes fijas), `utils/` (resolución de `$HOME`).

## Tests

`classifier::extensions`, `classifier::category`, `projects::detector`, `planner::core` (incluye detección de conflictos), `scanner::filesystem`, `scanner::core`.

## Limitaciones conocidas

- `.DS_Store` y `.localized` se tratan como cualquier archivo de extensión desconocida (van a `Review`/`Ready`), no se ignoran explícitamente.
- Las tres carpetas fuente están fijas en código; la configuración TOML llega en MVP5.
