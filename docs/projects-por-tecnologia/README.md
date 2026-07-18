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

## Comando

Sin cambios en la interfaz: aplica automáticamente en `atlas-order plan`, `atlas-order apply` y las acciones equivalentes de la TUI.

## Módulos involucrados

`projects/technology.rs` (nuevo: `Technology`, `detect_technology`, `ALL_TECHNOLOGIES`), `projects/mod.rs` (exporta lo anterior), `planner/core.rs` (caso especial para carpetas llamadas `Projects`, cálculo de destino con tecnología), `app.rs` y `ui/state.rs`/`ui/view.rs` (reutilizan `project.destination` en vez de recalcular la ruta).

## Tests

- `projects/technology.rs`: detección por cada tecnología, prioridad entre marcadores mixtos, `Other` cuando no hay marcador específico, `from_folder_name`.
- `planner/core.rs`:
  - `destino_de_proyecto_incluye_subcarpeta_de_tecnologia` — un proyecto normal (no dentro de una carpeta `Projects` previa) obtiene destino `Projects/Rust/nombre`.
  - `carpeta_projects_nunca_se_trata_como_un_proyecto_en_si_misma` — el test de regresión de ambos bugs: una carpeta `Projects/` con un proyecto real adentro nunca aparece ella misma en el plan, y el proyecto que contiene obtiene un destino sin `Projects/Projects`.

## Decisiones de diseño

- **El caso especial de `Projects` se resuelve por nombre exacto, no por heurística de contenido.** Es deliberadamente simple: cualquier carpeta llamada `Projects`, en cualquier nivel de profundidad, se trata siempre como contenedor. Cubre tanto la carpeta de destino que crea Atlas-Order como una carpeta de proyectos preexistente del usuario, que es exactamente el caso más común.
- **La detección de tecnología no distingue "un proyecto" de "un contenedor de varios proyectos del mismo lenguaje"** (p. ej. una carpeta `Documents/Rust` llena de crates independientes seguiría detectándose como un solo proyecto Rust, por la misma limitación que ya tenía `is_project` antes de este cambio). Corregir eso de forma general — para cualquier nombre de carpeta, no solo `Projects` — queda fuera de alcance de este cambio.
- **`Other` como categoría de tecnología**, en vez de omitir el proyecto o forzar una tecnología incorrecta: un proyecto detectado solo por `.git`/`Dockerfile` es real y debe organizarse igual, simplemente sin lenguaje específico identificable.
