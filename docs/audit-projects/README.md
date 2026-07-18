# Audit — auditoría de Projects/

**Estado: completado.**

## Origen

El usuario pidió, junto con la organización por tecnología, "un botón de acción que audite las carpetas y mire si está bien organizado". Es la séptima acción de Atlas-Order, integrada al mismo endpoint unificado que las otras seis (CLI + TUI).

## Cómo funciona

`audit::audit_projects(sources)` recorre la carpeta `Projects/` de cada fuente configurada y reporta, sin corregir nada, tres tipos de problema:

1. **Proyecto suelto directamente en `Projects/`**, sin ninguna subcarpeta de tecnología — típicamente un proyecto que Atlas-Order todavía no organizó (se resolvería con `apply`).
2. **Proyecto guardado en la subcarpeta de tecnología equivocada** — p. ej. un proyecto Rust dentro de `Projects/Node/`. Puede pasar si el proyecto cambió de tecnología principal después de haberse movido, o si se movió a mano.
3. **Algo dentro de `Projects/` (o de una subcarpeta de tecnología) que no es un proyecto de código** — un archivo suelto, o una carpeta que no tiene ningún marcador reconocible.

Es puramente informativo: **nunca mueve, renombra ni corrige nada**, ni siquiera con confirmación — a diferencia de `apply`/`undo`/`duplicates`, que sí actúan sobre el sistema de archivos. El usuario decide qué hacer con cada aviso: correrlo a mano, o esperar a que `apply` lo detecte y proponga organizarlo la próxima vez.

### Vaults de notas (Obsidian y similares) quedan excluidos

Una carpeta versionada con git (como un vault de Obsidian, que además de `.git` tiene `.obsidian`) es protegida correctamente por `is_project` — nunca se toca, nunca se dispersa — pero no es un proyecto de código, así que no tiene sentido que `audit` sugiera organizarla por tecnología. `is_note_vault(path)` detecta la carpeta `.obsidian` y excluye esa entrada por completo del reporte, tanto si está suelta directamente en `Projects/` como si ya está (bien o mal) dentro de una subcarpeta de tecnología. Se descubrió esto al revisar por qué el `Obsidian Vault` real del usuario aparecía en el audit: seguía protegida como proyecto (correcto), pero el aviso de "sin organizar por tecnología" era ruido.

## Comando

```bash
atlas-order audit
```

En la TUI: "Audit" en el sidebar, junto a las otras seis acciones, con el mismo spinner mientras corre y el mismo layout de solo-lectura que `Scan`/`Config` (cualquier tecla vuelve al menú).

Verificado contra `~/Documents/Projects` real: encontró 30 problemas reales, incluyendo que este mismo repositorio (`Atlas-Order`) está sin organizar por tecnología, y que la carpeta `Projects/Rust/` (creada manualmente antes de este cambio) contiene subcarpetas que no son proyectos reales (`practice--rust`, `hello--rust`, sin `Cargo.toml`). Tras excluir los vaults de notas, bajó a 29 (el `Obsidian Vault` real del usuario dejó de aparecer).

## Módulos involucrados

`audit/mod.rs` (nuevo: `AuditIssue`, `audit_projects`), `app.rs` (`run_audit`, comando CLI), `cli.rs`/`main.rs` (subcomando `audit`), `ui/state.rs` (`ActionKind::Audit`, `MainContent::Audit`), `ui/view.rs` (`draw_audit`).

## Tests

- `proyecto_bien_organizado_no_genera_avisos` — un proyecto Rust dentro de `Projects/Rust/` no produce ningún aviso.
- `proyecto_suelto_sin_carpeta_de_tecnologia_se_reporta` — un proyecto directamente en `Projects/`, sin subcarpeta, se reporta con la tecnología detectada.
- `proyecto_en_carpeta_de_tecnologia_incorrecta_se_reporta` — un proyecto Rust guardado en `Projects/Node/` se reporta mencionando ambas tecnologías (la detectada y la que dice el nombre de la carpeta).
- `carpeta_no_proyecto_dentro_de_tecnologia_se_reporta` — una carpeta sin marcadores de proyecto dentro de una subcarpeta de tecnología se reporta.
- `sin_carpeta_projects_no_hay_avisos` — si la fuente no tiene ninguna carpeta `Projects/` todavía, no hay nada que auditar.
- `vault_de_notas_suelto_no_genera_aviso` / `vault_de_notas_dentro_de_carpeta_de_tecnologia_no_genera_aviso` — un vault con `.git` + `.obsidian` nunca aparece en el reporte, ni suelto ni dentro de una subcarpeta de tecnología.

## Decisiones de diseño

- **Solo audita `Projects/` directamente bajo cada fuente configurada**, no cualquier carpeta llamada "Projects" que pudiera aparecer más profundo por la recursión del planner. Cubre el caso real (`~/Downloads/Projects`, `~/Documents/Projects`) sin complicar el alcance.
- **Nunca corrige, ni con confirmación**: a diferencia de `apply`, que sí modifica el sistema de archivos tras confirmar, `audit` es deliberadamente de solo lectura. Si el usuario quiere corregir lo que encuentra, el camino es `apply` (que reorganiza automáticamente lo que detecta como proyecto) o hacerlo a mano para los casos que `apply` no cubre (archivos sueltos, carpetas no reconocidas).
- **Reutiliza `is_project` y `detect_technology`** en vez de duplicar lógica de detección: la auditoría usa exactamente los mismos criterios que el planner para decidir qué es y no es un proyecto, y de qué tecnología.
