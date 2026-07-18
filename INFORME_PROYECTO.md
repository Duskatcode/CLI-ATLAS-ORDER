# Atlas-Order

Organizador de archivos personales para macOS, en Rust. Arquitectura modular (scanner, classifier, projects, planner, actions, report, config, utils), CLI con `clap`.

La documentación completa, paso a paso, está en [docs/README.md](docs/README.md) — cada MVP tiene su propia carpeta con objetivo, funcionamiento, comandos, módulos y tests.

## Estado actual

- **MVP1 (Scan/Plan): completado** — [docs/mvp1-scan-plan/](docs/mvp1-scan-plan/README.md)
- **MVP2 (Apply): completado** — [docs/mvp2-apply/](docs/mvp2-apply/README.md)
- **MVP3 (Undo): completado** — [docs/mvp3-undo/](docs/mvp3-undo/README.md)
- **MVP4 (Duplicados): completado** — [docs/mvp4-duplicates/](docs/mvp4-duplicates/README.md)
- **MVP5 (Config): completado, alcance reducido** — [docs/mvp5-config/](docs/mvp5-config/README.md) (sources + exclusions; categorías/colores/idioma diferidos)
- **MVP6 (Mover proyectos): completado** — [docs/mvp6-move-projects/](docs/mvp6-move-projects/README.md)
- **TUI: completado v1** — [docs/tui/](docs/tui/README.md) (flujo principal Plan/Apply; duplicados, undo, config y mover proyectos siguen siendo CLI-only dentro de la interfaz)
- **Normalización mejorada: completado** — [docs/normalizacion-mejorada/](docs/normalizacion-mejorada/README.md) (categorías `Protected` y `Backups`, detección de almacenes git crudos, avisos de nombres casi-duplicados, advertencia de archivos grandes, motivos específicos para carpetas con nombre sensible)

Con esto, todo el roadmap original del master prompt (MVP1-6 + TUI) tiene una primera versión funcional, más seis mejoras de clasificación surgidas de analizar las carpetas reales del usuario.

## Inicio rápido

```bash
cargo check && cargo clippy --all-targets && cargo test
cargo run                  # abre la TUI interactiva
cargo run -- config        # crea config.toml si falta, muestra fuentes/exclusiones
cargo run -- plan          # ver el plan de organización, sin mover nada
cargo run -- apply         # mover archivos Ready + proyectos confirmados uno a uno
cargo run -- undo          # revertir la última aplicación
cargo run -- duplicates    # detectar y resolver duplicados por SHA-256
```
