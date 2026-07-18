# Normalización mejorada del plan

**Estado: completado (6 propuestas, cada una en su propio commit).**

## Origen

Surgió de una investigación manual sobre las carpetas reales del usuario (`~/Downloads`, `~/Desktop`, `~/Documents`, usando `atlas-order plan` de forma solo-lectura) para identificar qué tipo de contenido caía en `Review` sin distinción alguna, aunque algunos casos eran mucho más delicados que otros. El detalle completo del hallazgo está en la conversación que originó este trabajo; este documento cubre las mejoras que se implementaron a partir de ahí.

Ninguna de las seis propuestas cambia el comportamiento de `apply`: `apply` solo mueve `Ready`, y ahora hay más formas de que algo *no* termine en `Ready` por error. El objetivo es visibilidad y clasificación más fina, no automatización nueva.

## Las seis mejoras

### 1. Detección de almacenes git crudos sin nombre `.git`
`projects/detector.rs::is_project` ahora también reconoce un directorio que *tiene la forma interna* de un `.git` (`objects/` + `index` como hijos directos), sin importar cómo se llame la carpeta contenedora. Cubre backups manuales tipo `.git.backup-20260420-200036`, que antes pasaban como carpeta normal.

### 2. Categoría `Protected` para cachés de herramientas externas
`Categoria::Protected` / `ActionStatus::SkippedProtected` para carpetas de primer nivel con nombres conocidos de caché o datos de herramientas externas (`huggingface`, `.cache`, `node_modules`, `models`, `.ollama`, `.npm`, `.cargo`, `.rustup`, `.venv`/`venv`) — casi siempre referenciadas por ruta absoluta desde fuera de Atlas-Order. Se tratan igual que `Projects`/`Sensitive`: nunca se mueven.

### 3. Advertencia de archivos `Ready` grandes (≥1GB)
Un archivo `Ready` de 1GB o más lleva ahora un `reason` de advertencia ("revisa si está referenciado por ruta exacta en otra herramienta (VM, backup) antes de moverlo"), sin cambiar su estado. Los archivos ya clasificados como `Review` por extensión desconocida no duplican el aviso.

### 4. Avisos de nombres de carpeta casi-duplicados
`planner/warnings.rs::detect_similar_directory_names` compara, dentro de cada fuente, los nombres de las carpetas de primer nivel por distancia de Levenshtein (case-insensitive, distancia ≤ 2, nombres de al menos 4 caracteres). Aparece como una sección "Avisos" al final del reporte de `plan`. Puramente informativo — nunca fusiona ni renombra nada. Pensado para casos como `Projects` vs `Proyects`.

### 5. Motivo específico para carpetas con nombre sensible
`classifier::sensitive_keyword_in_name` detecta palabras clave (dental, médico, salud, clínica, legal, tax, financiero, contable, nómina, confidencial) en el nombre de una carpeta no-proyecto. No cambia el comportamiento — esas carpetas ya quedaban en `Review` — pero el `reason` deja de ser genérico y explica *por qué* conviene mirarla con más cuidado.

### 6. Categoría `Backups` explícita
`Categoria::Backups` / `ActionStatus::SkippedBackup` para archivos y carpetas cuyo nombre indica respaldo (`backup-*`, `*_backup*`, `*.backup`, `*.backup-*`). Se comprueba **antes** que la detección de proyecto: una carpeta de backup que además contenga marcadores de proyecto se etiqueta como `Backup`, la categoría más específica y útil.

## Verificación contra las carpetas reales del usuario

Cada propuesta se validó con `cargo test` (51/51 al final) y además contra el `$HOME` real del usuario mediante `atlas-order plan` (solo lectura, sin aplicar nunca):

- `.git.backup-20260420-200036` pasó de `Review` genérico a `SkippedBackup` (vía la propuesta 6; la propuesta 1 también lo habría capturado como `SkippedProject`, pero `Backups` es más específico y se comprueba primero).
- `huggingface` pasó de `Review` a `SkippedProtected`.
- `Documentos Mdental` mantiene su categoría (`Review`) pero ahora el motivo dice explícitamente "posible contenido sensible (palabra clave: 'dental')".
- El reporte de `plan` mostró un aviso nuevo: `'Projects' y 'Proyects' tienen nombres casi idénticos`.

## Módulos involucrados

`projects/detector.rs`, `classifier/category.rs` (+ `mod.rs`), `planner/core.rs`, `planner/warnings.rs` (nuevo), `report/printer.rs`, `ui/view.rs`, `types.rs` (nuevas variantes `Categoria::Protected`/`Backups` y `ActionStatus::SkippedProtected`/`SkippedBackup`).

## Decisiones de diseño

- **Orden de comprobación en `plan_directory`**: backup → proyecto → protegido → sensible-por-palabra-clave/genérico. Un backup gana sobre proyecto porque es la etiqueta más accionable para el usuario, aunque ambas impliquen "no tocar".
- **Los avisos de nombres similares se calculan dentro de `report::print_plan`**, no se pasan como parámetro extra desde `app.rs`: es un dato derivado del plan, no una entrada nueva del comando.
- **Ningún archivo de test creó datos reales de 1GB**: la advertencia de tamaño se probó con un archivo disperso (`File::set_len`, sin escribir bytes) para no ocupar disco ni ralentizar la suite.
