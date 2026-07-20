# Projects organizado por tecnología

**Estado: completado.**

## Origen

El usuario pidió que la carpeta `Projects` se organizara según el lenguaje/tecnología principal de cada proyecto detectado, en vez de guardar todos los proyectos sueltos en un mismo nivel.

## Cómo funciona

### Detección de tecnología (`projects/technology.rs`)

`detect_technology(path)` busca, con la misma recursión (hasta 10 niveles, sin symlinks) que ya usaba `is_project`, marcadores específicos de lenguaje:

| Marcador | Tecnología |
|---|---|
| `Cargo.toml`, `Cargo.lock` | Rust |
| `go.mod` | Go |
| `pyproject.toml`, `requirements.txt`, `Pipfile` | Python |
| `package.json`, `package-lock.json`, `yarn.lock` | Node |
| `pom.xml`, `build.gradle`, `build.gradle.kts` | Java |
| `Gemfile`, `Gemfile.lock` | Ruby |
| `composer.json` | PHP |
| (solo `.git`, `Dockerfile`, etc.) | Other |

Si un proyecto tiene marcadores de más de una tecnología (p. ej. un backend Python con un frontend Node adentro), gana la primera de la lista de prioridad — deliberadamente los lenguajes de sistema/backend antes que Node, que suele aparecer como dependencia secundaria (herramientas de build, frontend embebido).

### Destino: `Projects/<Tecnología>/<nombre>`

Cuando `planner::build_plan` detecta un proyecto, calcula su destino incluyendo la subcarpeta de tecnología: `Projects/Rust/mi-app`, `Projects/Node/mi-web`, etc. El destino se calcula una sola vez, en el planner, y tanto la CLI (`app::apply_confirmed_projects`) como la TUI (`ui::state::move_current_project`) lo reutilizan directamente (`project.destination`) en vez de recalcularlo cada una por su lado.

### El bug de auto-anidamiento (y por qué "Projects" es un caso especial)

Al verificar contra las carpetas reales del usuario, aparecieron dos problemas serios:

1. **Una carpeta llamada literalmente `Projects` desapareció del plan.** Un cambio anterior (recursión limitada) trataba cualquier carpeta con nombre de categoría como "ya organizada por Atlas-Order, nunca tocar". Pero `Projects` es, casi siempre, la carpeta de proyectos *real* del usuario (como en este caso: `~/Documents/Projects` contiene decenas de repositorios reales, incluido este mismo). Tratarla como "propia de Atlas-Order" la volvía invisible.
2. **Una carpeta `Downloads/Projects` (creada por una aplicación anterior) se proponía mover dentro de sí misma** (`Downloads/Projects -> Downloads/Projects/Node/Projects`), porque contenía un proyecto real adentro y `is_project()` (que busca marcadores recursivamente) marcó **todo el contenedor** como "un proyecto", en vez de fijarse en su contenido.

La causa raíz de ambos: `Projects` es, por definición, un contenedor — nunca debería evaluarse a sí mismo como "¿es esto un proyecto?". La solución: **una carpeta llamada exactamente `Projects` nunca pasa por `is_project()`**. En vez de eso, siempre se entra a mirar qué hay adentro (sujeto al mismo límite de recursión de 2 niveles que cualquier otra carpeta), y cada hijo se evalúa individualmente. Si un hijo es un proyecto real, se propone moverlo a `Projects/<Tecnología>/<nombre>` — y si ya estábamos dentro de una carpeta `Projects` (el caso normal), el destino no vuelve a anidar otro `Projects/`: queda `Projects/<Tecnología>/<nombre>`, no `Projects/Projects/<Tecnología>/<nombre>`.

Verificado contra `~/Documents/Projects` real (con más de 20 proyectos reales: Rust, Node, y varios sin marcador de lenguaje específico): cada uno aparece individualmente con su tecnología detectada y su destino correcto, y el contenedor `Projects` en sí nunca aparece como una acción del plan.

### Un tercer bug: `Projects/` recursaba como una fuente genérica

Tras ejecutar un `apply` real, aparecieron dentro de `Projects/` carpetas `Archives/` y `Review/` — es decir, **subcarpetas de categoría general anidadas dentro de la carpeta de proyectos**. La causa: al entrar a un contenedor `Projects/`, el planner llamaba a la misma función de recursión genérica que usa para cualquier carpeta fuente, así que un `.zip` suelto directamente en `Projects/` se clasificaba como cualquier archivo normal (`Archives`), y una carpeta sin marcadores se recursaba buscando fotos/vídeos sueltos (`Review`).

Se corrigió separando el comportamiento: una vez que se entra a un contenedor `Projects/` (`projects_root: Option<&Path>` viaja por toda la recursión), cualquier cosa que se encuentre solo puede tener tres desenlaces — es una subcarpeta de tecnología (se entra siempre), es un proyecto real (se organiza dentro de `projects_root`, sin volver a anidar `Projects/`), o no es ninguna de las dos (se reporta con `Review` **sin destino y sin explorarse más**). Nunca se vuelve a clasificar nada por extensión ni se crean subcarpetas `Images/Archives/Videos/...` dentro de `Projects/`.

De paso, si un proyecto ya está en la subcarpeta de tecnología que le corresponde, el planner ya no genera ninguna acción para él (antes proponía "moverlo" a su propia ubicación actual, un no-op confuso).

## Comando

Sin cambios en la interfaz: aplica automáticamente en `atlas-order plan`, `atlas-order apply` y las acciones equivalentes de la TUI.

## Módulos involucrados

`projects/technology.rs` (nuevo: `Technology`, `detect_technology`, `ALL_TECHNOLOGIES`), `projects/mod.rs` (exporta lo anterior), `planner/core.rs` (caso especial para carpetas llamadas `Projects`, cálculo de destino con tecnología), `app.rs` y `ui/state.rs`/`ui/view.rs` (reutilizan `project.destination` en vez de recalcular la ruta).

## Tests

- `projects/technology.rs`: detección por cada tecnología, prioridad entre marcadores mixtos, `Other` cuando no hay marcador específico, `from_folder_name`.
- `planner/core.rs`:
  - `destino_de_proyecto_incluye_subcarpeta_de_tecnologia` — un proyecto normal (no dentro de una carpeta `Projects` previa) obtiene destino `Projects/Rust/nombre`.
  - `carpeta_projects_nunca_se_trata_como_un_proyecto_en_si_misma` — una carpeta `Projects/` con un proyecto real adentro nunca aparece ella misma en el plan, y el proyecto que contiene obtiene un destino sin `Projects/Projects`.
  - `archivo_suelto_dentro_de_projects_no_crea_subcarpeta_de_categoria` — un `.zip` suelto directamente en `Projects/` se reporta sin destino, nunca como `Archives`.
  - `carpeta_no_proyecto_dentro_de_projects_no_se_explora_ni_se_categoriza` — una carpeta sin marcadores dentro de `Projects/` se reporta tal cual, sin explorar su contenido en busca de fotos/vídeos.
  - `carpeta_no_proyecto_dentro_de_subcarpeta_de_tecnologia_se_reporta` — lo mismo, un nivel más adentro (dentro de `Projects/Rust/`).
  - `proyecto_ya_en_su_subcarpeta_de_tecnologia_no_genera_ninguna_accion` — un proyecto ya bien ubicado no genera ninguna acción (antes proponía un "movimiento" a su propia ubicación).
  - `vault_de_notas_suelto_se_protege_y_no_se_propone_mover_a_projects` — un vault de notas suelto en una carpeta fuente normal se protege en su lugar, sin destino.
  - `vault_de_notas_dentro_de_projects_tambien_se_protege` — lo mismo si el vault ya está dentro de un contenedor `Projects/`.

### Un cuarto bug: el planner no conocía la exclusión de vaults de notas

La auditoría (`audit_projects`) ya excluía vaults de notas (Obsidian y similares, detectados por una carpeta `.obsidian`) de sus avisos — ver `docs/audit-projects/README.md`. Pero esa exclusión vivía únicamente en `audit/mod.rs`; el planner (`planner/core.rs`), que es el que de verdad decide qué mover, no la conocía. Como un vault versionado con git cumple los marcadores de `is_project()`, el planner lo detectaba como "un proyecto de código" y proponía moverlo a `Projects/Other/<nombre>` — deshaciendo silenciosamente la decisión explícita del usuario de mantener su vault en `Documents/` sin reorganizar.

La solución: `is_note_vault()` se movió de `audit/mod.rs` a `projects/detector.rs` (exportado también desde `projects/mod.rs`), y ambos módulos importan la misma función en vez de mantener copias duplicadas. En el planner, un vault detectado se clasifica como `Categoria::Protected`/`ActionStatus::SkippedProtected` (se protege, nunca se mueve, nunca se ofrece como proyecto) tanto si está suelto en una carpeta fuente normal como si ya está dentro de un contenedor `Projects/` (por ejemplo, por una reorganización previa). Verificado contra el vault real del usuario en `~/Documents/Obsidian Vault`: `atlas-order plan` ya no lo propone mover.

## Decisiones de diseño

- **El caso especial de `Projects` se resuelve por nombre exacto, no por heurística de contenido.** Es deliberadamente simple: cualquier carpeta llamada `Projects`, en cualquier nivel de profundidad, se trata siempre como contenedor. Cubre tanto la carpeta de destino que crea Atlas-Order como una carpeta de proyectos preexistente del usuario, que es exactamente el caso más común.
- **La detección de tecnología no distingue "un proyecto" de "un contenedor de varios proyectos del mismo lenguaje"** (p. ej. una carpeta `Documents/Rust` llena de crates independientes seguiría detectándose como un solo proyecto Rust, por la misma limitación que ya tenía `is_project` antes de este cambio). Corregir eso de forma general — para cualquier nombre de carpeta, no solo `Projects` — queda fuera de alcance de este cambio.
- **`Other` como categoría de tecnología**, en vez de omitir el proyecto o forzar una tecnología incorrecta: un proyecto detectado solo por `.git`/`Dockerfile` es real y debe organizarse igual, simplemente sin lenguaje específico identificable.
