# Recursión limitada dentro de subcarpetas

**Estado: completado.**

## Origen

El usuario preguntó si Atlas-Order solo miraba las tres carpetas fuente de primer nivel, o si también indagaba dentro de cada subcarpeta (p. ej. dentro de `Documents/Proyects`). La respuesta era que no: `scanner::scan_sources` solo lista el primer nivel; cualquier subcarpeta que no fuera un proyecto se reportaba entera en `Review` sin abrirse. Se preguntó explícitamente si el usuario quería cambiar eso, y eligió **recursión limitada (1-2 niveles)** frente a dejarlo igual o hacerla completamente configurable sin límite.

## Cómo funciona

`planner::build_plan` ahora explora subcarpetas "planas" (sin ninguna señal especial) hasta `MAX_RECURSION_DEPTH = 2` niveles por debajo de cada carpeta fuente. El orden de comprobación por carpeta, de más a menos específico, es:

1. **¿Es una carpeta de categoría propia de Atlas-Order?** (`Categoria::is_own_folder_name`, ver más abajo) → se ignora por completo, ni se lista ni se recursa.
2. **¿Tiene nombre de backup?** (`is_backup_name`) → `Backups`, nunca se abre.
3. **¿Es un proyecto?** (`is_project`, que ya recorre su interior buscando marcadores) → `Projects`, nunca se abre.
4. **¿Tiene nombre de caché/herramienta externa protegida?** (`is_protected_directory_name`) → `Protected`, nunca se abre.
5. **¿Tiene una palabra clave sensible en el nombre?** (`sensitive_keyword_in_name`) → `Review` con motivo específico, **nunca se abre**: es justamente la señal de que un humano debe mirarla completa, no que se disperse automáticamente archivo por archivo.
6. Si no es nada de lo anterior y todavía no se alcanzó el límite de profundidad → se recursa: se escanea su contenido igual que si fuera una carpeta fuente, usando **esa misma subcarpeta** como raíz de destino (así, un archivo suelto dentro de `Documents/Proyects/sounddeck/foto.png` se clasificaría hacia `Documents/Proyects/sounddeck/Images/foto.png`, no hacia `Documents/Images/foto.png`).
7. Si se alcanzó el límite de profundidad → se reporta entera en `Review`, con un motivo que aclara que fue por el límite, no por sospecha de sensibilidad.

Una carpeta que se abre para recursar **no genera ninguna acción por sí misma**: solo aparecen en el plan sus contenidos individuales (o, si algo dentro de ella también es especial — otro proyecto, otro backup —, esa subcarpeta anidada).

## El bug que expuso la verificación contra datos reales

Al probar contra el `$HOME` real del usuario (que ya había corrido `apply` antes, así que `~/Downloads` ya tenía `Images/`, `Videos/`, `Review/`, etc.), la recursión sin más generaba disparates como:

```
Downloads/Videos/musica.webm -> Downloads/Videos/Videos/musica.webm
Downloads/Review/.DS_Store -> Downloads/Review/Review/.DS_Store
```

Es decir: `plan` recursaba dentro de las carpetas de destino que el propio Atlas-Order ya había creado, proponiendo anidarlas dentro de sí mismas. Se corrigió con `Categoria::is_own_folder_name(name)`: cualquier carpeta cuyo nombre coincida exactamente con el `folder_name()` de alguna categoría (`Images`, `Videos`, `Documents`, `Audio`, `Archives`, `Installers`, `Projects`, `Sensitive`, `Protected`, `Backups`, `Review`) se ignora por completo — nunca se lista, nunca se recursa — sin importar en qué nivel de profundidad aparezca. Verificado: sobre el `$HOME` real, el plan pasó de 67 a 41 elementos al eliminarse las entradas redundantes de doble anidado, y ningún `Images/Images`, `Videos/Videos`, etc. vuelve a aparecer.

## Comando

Sin cambios en la interfaz: `atlas-order plan`, `atlas-order apply` y las acciones equivalentes de la TUI ya usan `build_plan` internamente, así que la recursión aplica automáticamente a todas.

## Módulos involucrados

`planner/core.rs` (`collect_plan`, `plan_entry`, `plan_directory` con el nuevo parámetro `depth`), `types.rs` (`Categoria::is_own_folder_name`, `ALL_CATEGORIAS`).

## Tests

- `recursa_en_carpetas_planas_hasta_el_limite_de_profundidad` — un archivo a 2 niveles de profundidad dentro de carpetas planas se clasifica individualmente, con destino relativo a su carpeta contenedora inmediata.
- `deja_de_recursar_al_superar_el_limite_de_profundidad` — a 3 niveles, la subcarpeta se reporta entera en `Review` sin explorarse.
- `carpeta_con_palabra_clave_sensible_nunca_se_explora_adentro` — una carpeta con contenido real pero nombre sensible sigue siendo una sola entrada, nunca se abre.
- `proyecto_anidado_dentro_de_carpeta_plana_protege_la_carpeta_completa` — si una carpeta plana contiene un proyecto real en su interior, `is_project` (que ya recorre hasta 10 niveles buscando marcadores, independiente de esta recursión) protege la carpeta completa desde afuera; nunca se llega a recursar dentro de ella.
- `carpeta_de_categoria_propia_nunca_se_reprocesa` — el test de regresión del bug: una carpeta `Images/` con contenido no genera ninguna acción.

## Decisiones de diseño

- **Las carpetas con palabra clave sensible nunca se recursan**, a diferencia de una carpeta "plana" cualquiera. Es la única categoría de la lista de "nunca abrir" que compite directamente con la nueva recursión (las demás — proyecto, backup, protegida — ya eran indivisibles antes de este cambio), así que se dejó explícito en el código y en este documento por qué se prioriza sobre explorar el contenido.
- **El límite es fijo en código (2), no configurable todavía**: el usuario eligió explícitamente la opción de recursión limitada frente a la de "recursión completa configurable"; añadir un campo de configuración para un número que el usuario ya decidió hubiera sido trabajo sin uso real.
- **El comando `scan` (listado crudo, sin clasificar) se dejó sin cambios**, deliberadamente: su propósito siempre fue mostrar solo el primer nivel; la exploración profunda es responsabilidad de `plan`, no de `scan`.
