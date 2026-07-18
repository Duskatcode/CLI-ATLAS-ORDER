# Documentación de Atlas-Order

Cada paso del roadmap tiene su propia carpeta con el detalle de qué hace, cómo funciona, qué módulos toca y qué tests lo cubren.

| Paso | Estado | Documentación |
|---|---|---|
| MVP1 — Scan y Plan | Completado | [mvp1-scan-plan/README.md](mvp1-scan-plan/README.md) |
| MVP2 — Apply | Completado | [mvp2-apply/README.md](mvp2-apply/README.md) |
| MVP3 — Undo | Completado | [mvp3-undo/README.md](mvp3-undo/README.md) |
| MVP4 — Duplicados (SHA-256) | Completado | [mvp4-duplicates/README.md](mvp4-duplicates/README.md) |
| MVP5 — Configuración TOML | Completado (alcance reducido, ver detalle) | [mvp5-config/README.md](mvp5-config/README.md) |
| MVP6 — Mover proyectos completos | Completado | [mvp6-move-projects/README.md](mvp6-move-projects/README.md) |
| TUI (ratatui + crossterm) | Completado — todas las acciones a través de un endpoint único | [tui/README.md](tui/README.md) |
| Normalización mejorada (6 propuestas) | Completado | [normalizacion-mejorada/README.md](normalizacion-mejorada/README.md) |
| Recursión limitada dentro de subcarpetas | Completado | [recursion-limitada/README.md](recursion-limitada/README.md) |
| Projects organizado por tecnología | Completado | [projects-por-tecnologia/README.md](projects-por-tecnologia/README.md) |
| Audit — auditoría de Projects/ | Completado | [audit-projects/README.md](audit-projects/README.md) |

## Cómo se organiza esto

Cuando se implementa un paso nuevo, se crea una carpeta `docs/<paso>/README.md` con: objetivo, cómo funciona, comandos, módulos involucrados, tests y decisiones de diseño relevantes. Este archivo (`docs/README.md`) solo indexa.

## Empezar

```bash
cargo check
cargo clippy --all-targets
cargo test
cargo run -- plan
```

Ver [mvp1-scan-plan/README.md](mvp1-scan-plan/README.md) para el detalle de cada comando.
