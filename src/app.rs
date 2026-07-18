use std::fs;
use std::io::{self, Write};
use std::path::PathBuf;

use crate::actions::{
    apply_ready_actions, find_latest_log, mark_as_undone, move_path, read_log, undo_moves,
    write_log, MoveRecord,
};
use crate::audit::audit_projects;
use crate::config::{
    config_path, is_excluded, load_config, resolve_sources, write_default_config_if_missing,
    AtlasConfig,
};
use crate::duplicates::{find_duplicate_groups, rename_with_suffix, DuplicateGroup};
use crate::planner::build_plan;
use crate::report::print_plan;
use crate::scanner::scan_sources;
use crate::types::{ActionStatus, FileAction};

fn excluded_by_config(config: &AtlasConfig, path: &std::path::Path) -> bool {
    let filename = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("");
    is_excluded(config, filename)
}

/// Construye el plan completo aplicando la configuración del usuario:
/// fuentes resueltas contra `$HOME` y exclusiones filtradas.
pub fn build_configured_plan(config: &AtlasConfig) -> Vec<FileAction> {
    let sources = resolve_sources(config);
    build_plan(&sources)
        .into_iter()
        .filter(|action| !excluded_by_config(config, &action.source))
        .collect()
}

/// Comando `scan`: solo observa las carpetas fuente y lista lo
/// encontrado, sin clasificar ni proponer destinos.
pub fn run_scan() {
    let config = load_config();
    let sources = resolve_sources(&config);
    let entries: Vec<_> = scan_sources(&sources)
        .into_iter()
        .filter(|entry| !excluded_by_config(&config, &entry.path))
        .collect();

    if entries.is_empty() {
        println!("No se encontraron elementos en las carpetas fuente.");
        return;
    }

    println!("Elementos encontrados: {}", entries.len());
    for entry in entries {
        let kind = if entry.is_symlink {
            "symlink"
        } else if entry.is_dir {
            "carpeta"
        } else {
            "archivo"
        };
        println!("  [{kind}] {}", entry.path.display());
    }
}

/// Comando `plan`: escanea, clasifica y muestra el plan completo.
/// No modifica el sistema de archivos.
pub fn run_plan() {
    let config = load_config();
    let actions = build_configured_plan(&config);
    print_plan(&actions);
}

/// Comando `config`: crea `~/.atlas-order/config.toml` con valores
/// por defecto si todavía no existe (nunca sobrescribe uno existente)
/// y muestra la configuración efectiva: fuentes resueltas y
/// exclusiones activas.
pub fn run_config() {
    let path = config_path();

    match write_default_config_if_missing(&path) {
        Ok(true) => println!(
            "No existía configuración: se creó una por defecto en {}",
            path.display()
        ),
        Ok(false) => println!("Archivo de configuración: {}", path.display()),
        Err(err) => eprintln!("Aviso: no se pudo crear {}: {err}", path.display()),
    }

    let config = load_config();

    println!("\nFuentes configuradas:");
    for source in resolve_sources(&config) {
        println!("  {}", source.display());
    }

    if config.exclusions.is_empty() {
        println!("\nSin exclusiones configuradas.");
    } else {
        println!("\nExclusiones configuradas:");
        for pattern in &config.exclusions {
            println!("  {pattern}");
        }
    }
}

/// Comando `audit`: revisa la carpeta `Projects/` de cada fuente y
/// reporta qué no está bien organizado por tecnología. Solo lee:
/// nunca mueve ni corrige nada, ni siquiera con confirmación — es
/// puramente informativo, para que el usuario decida qué hacer con
/// cada aviso (a mano, o dejando que `apply` lo reorganice la
/// próxima vez que lo detecte).
pub fn run_audit() {
    let config = load_config();
    let sources = resolve_sources(&config);
    let issues = audit_projects(&sources);

    if issues.is_empty() {
        println!("La carpeta Projects está bien organizada: no se encontraron problemas.");
        return;
    }

    println!(
        "Se encontraron {} problemas de organización en Projects:",
        issues.len()
    );
    for issue in &issues {
        println!("  {} -> {}", issue.path.display(), issue.message);
    }
}

/// Comando `apply`: construye el plan y ejecuta dos pasos separados,
/// cada uno con su propia confirmación.
///
/// 1. Archivos `Ready`: una única confirmación por lotes, como en
///    MVP2. Solo se mueven acciones `Ready`; `Conflict`,
///    `SkippedSensitive`, `SkippedUnknown` y `Review` nunca se tocan.
/// 2. Carpetas de proyecto (`SkippedProject`, MVP6): **nunca** se
///    mueven junto con el lote de archivos. Cada una requiere su
///    propia confirmación individual, una por una.
///
/// Todos los movimientos exitosos (de archivos y de proyectos) se
/// registran juntos en un único log, para que `undo` pueda revertir
/// toda la ejecución de una vez.
pub fn run_apply() {
    let config = load_config();
    let actions = build_configured_plan(&config);

    let ready_count = count_status(&actions, ActionStatus::Ready);
    let conflict_count = count_status(&actions, ActionStatus::Conflict);
    let project_count = count_status(&actions, ActionStatus::SkippedProject);

    if ready_count == 0 && project_count == 0 {
        println!("No hay acciones listas para aplicar. Nada que mover.");
        return;
    }

    let mut all_moved: Vec<MoveRecord> = Vec::new();
    let mut all_failed: Vec<(PathBuf, String)> = Vec::new();

    if ready_count > 0 {
        println!("{ready_count} archivos serán movidos.");
        println!("{conflict_count} conflictos (no se tocarán).");
        if project_count > 0 {
            println!(
                "{project_count} proyectos detectados (se preguntará por cada uno más abajo)."
            );
        }

        if confirm("¿Mover los archivos Ready? [y/N] ") {
            let result = apply_ready_actions(&actions);
            all_moved.extend(result.moved);
            all_failed.extend(result.failed);
        } else {
            println!("Movimiento de archivos Ready cancelado.");
        }
    }

    if project_count > 0 {
        all_moved.extend(apply_confirmed_projects(&actions));
    }

    if !all_moved.is_empty() {
        match write_log(&all_moved) {
            Ok(path) => println!("Log de la operación guardado en {}", path.display()),
            Err(err) => eprintln!("Aviso: no se pudo guardar el log de la operación: {err}"),
        }
    }

    println!("{} elementos movidos correctamente.", all_moved.len());

    if !all_failed.is_empty() {
        println!("{} elementos fallaron al mover:", all_failed.len());
        for (path, error) in &all_failed {
            println!("  {} -> error: {error}", path.display());
        }
    }
}

/// Pregunta, una por una, si mover cada carpeta de proyecto detectada
/// a `<carpeta_fuente>/Projects/<Tecnología>/<nombre>` (el destino ya
/// lo calculó el planner, con la subcarpeta de tecnología incluida).
/// Nunca mueve nada sin una confirmación explícita `y` para esa
/// carpeta en concreto; cualquier otra respuesta (incluida vacía) la
/// deja intacta.
fn apply_confirmed_projects(actions: &[FileAction]) -> Vec<MoveRecord> {
    let projects: Vec<&FileAction> = actions
        .iter()
        .filter(|action| action.status == ActionStatus::SkippedProject)
        .collect();

    if projects.is_empty() {
        return Vec::new();
    }

    println!(
        "\nProyectos detectados: cada uno requiere confirmación individual; nunca se mueven automáticamente."
    );

    let mut moved = Vec::new();

    for project in projects {
        let Some(destination) = project.destination.clone() else {
            continue;
        };

        if destination.exists() {
            println!(
                "  {} -> ya existe algo en {}: se omite.",
                project.source.display(),
                destination.display()
            );
            continue;
        }

        let prompt = format!(
            "  ¿Mover el proyecto completo '{}' a '{}'? [y/N] ",
            project.source.display(),
            destination.display()
        );

        if !confirm(&prompt) {
            println!("    -> conservado en su lugar");
            continue;
        }

        match move_path(&project.source, &destination) {
            Ok(()) => {
                println!("    -> movido");
                moved.push(MoveRecord {
                    source: project.source.clone(),
                    destination,
                });
            }
            Err(err) => eprintln!("    -> no se pudo mover: {err}"),
        }
    }

    moved
}

/// Comando `undo`: busca el último log de aplicación no revertido,
/// pide confirmación y restaura cada archivo a su ubicación original.
/// Nunca sobrescribe: si algo ya ocupa el lugar original, o el
/// archivo ya no está en el destino registrado, esa entrada se
/// omite y se reporta en vez de forzarse.
pub fn run_undo() {
    let Some(log_path) = find_latest_log() else {
        println!("No hay ninguna operación previa registrada para deshacer.");
        return;
    };

    let log = match read_log(&log_path) {
        Ok(log) => log,
        Err(err) => {
            eprintln!("No se pudo leer el log {}: {err}", log_path.display());
            return;
        }
    };

    if log.moves.is_empty() {
        println!("El último log no registró ningún movimiento. Nada que deshacer.");
        return;
    }

    println!(
        "Se restaurarán {} archivos a su ubicación original.",
        log.moves.len()
    );
    println!("Log: {}", log_path.display());

    if !confirm("¿Continuar? [y/N] ") {
        println!("Operación cancelada. No se restauró nada.");
        return;
    }

    let result = undo_moves(&log.moves);

    println!(
        "{} archivos restaurados correctamente.",
        result.restored.len()
    );
    if !result.skipped.is_empty() {
        println!("{} archivos omitidos:", result.skipped.len());
        for (path, reason) in &result.skipped {
            println!("  {} -> {reason}", path.display());
        }
    }

    if result.restored.len() == log.moves.len() {
        if let Err(err) = mark_as_undone(&log_path) {
            eprintln!("Aviso: no se pudo marcar el log como deshecho: {err}");
        }
    } else {
        println!(
            "El log no se marcó como deshecho porque quedaron elementos pendientes; puedes volver a ejecutar 'atlas-order undo'."
        );
    }
}

/// Archivos elegibles para el análisis de duplicados: nunca se lee ni
/// se hashea el contenido de proyectos, sensibles, protegidos,
/// backups o symlinks — la misma regla de "nunca tocar" que aplica en
/// el resto de Atlas-Order. Compartida por la CLI y la TUI para que
/// ambas apliquen exactamente el mismo criterio.
pub fn duplicate_candidates(actions: &[FileAction]) -> Vec<PathBuf> {
    actions
        .iter()
        .filter(|action| {
            !matches!(
                action.status,
                ActionStatus::SkippedProject
                    | ActionStatus::SkippedSensitive
                    | ActionStatus::SkippedProtected
                    | ActionStatus::SkippedBackup
                    | ActionStatus::SkippedUnknown
            ) && action.source.is_file()
        })
        .map(|action| action.source.clone())
        .collect()
}

/// Comando `duplicates`: escanea las fuentes, calcula SHA-256 de cada
/// archivo elegible (nunca de proyectos, sensibles o symlinks) y, por
/// cada grupo de contenido idéntico, pregunta qué hacer con cada
/// copia adicional. La primera ruta de cada grupo (orden alfabético)
/// se trata como el "original" y nunca se toca automáticamente.
pub fn run_duplicates() {
    let config = load_config();
    let actions = build_configured_plan(&config);

    let candidate_files: Vec<PathBuf> = duplicate_candidates(&actions);

    let groups = find_duplicate_groups(&candidate_files);

    if groups.is_empty() {
        println!("No se encontraron archivos duplicados.");
        return;
    }

    println!(
        "Se encontraron {} grupos de archivos duplicados (comparados por contenido, SHA-256).",
        groups.len()
    );

    for group in &groups {
        resolve_duplicate_group(group);
    }
}

fn resolve_duplicate_group(group: &DuplicateGroup) {
    let Some((original, duplicates)) = group.paths.split_first() else {
        return;
    };

    println!("\n== Duplicado (hash {}...) ==", &group.hash[..12]);
    println!("  Original (se conserva): {}", original.display());

    for duplicate in duplicates {
        println!("  Idéntico: {}", duplicate.display());
        match ask_duplicate_action() {
            DuplicateAction::Keep => println!("    -> conservado sin cambios"),
            DuplicateAction::Delete => match fs::remove_file(duplicate) {
                Ok(()) => println!("    -> eliminado"),
                Err(err) => eprintln!("    -> no se pudo eliminar: {err}"),
            },
            DuplicateAction::Rename => match rename_with_suffix(duplicate) {
                Ok(new_path) => println!("    -> renombrado a {}", new_path.display()),
                Err(err) => eprintln!("    -> no se pudo renombrar: {err}"),
            },
        }
    }
}

enum DuplicateAction {
    Keep,
    Delete,
    Rename,
}

fn ask_duplicate_action() -> DuplicateAction {
    print!("    ¿Qué hacer? [k]eep / [d]elete / [r]ename (Enter = keep, opción segura) ");
    if io::stdout().flush().is_err() {
        return DuplicateAction::Keep;
    }

    let mut input = String::new();
    if io::stdin().read_line(&mut input).is_err() {
        return DuplicateAction::Keep;
    }

    match input.trim().to_lowercase().as_str() {
        "d" | "delete" | "eliminar" => DuplicateAction::Delete,
        "r" | "rename" | "renombrar" => DuplicateAction::Rename,
        _ => DuplicateAction::Keep,
    }
}

fn count_status(actions: &[crate::types::FileAction], status: ActionStatus) -> usize {
    actions
        .iter()
        .filter(|action| action.status == status)
        .count()
}

fn confirm(prompt: &str) -> bool {
    print!("{prompt}");
    if io::stdout().flush().is_err() {
        return false;
    }

    let mut input = String::new();
    if io::stdin().read_line(&mut input).is_err() {
        return false;
    }

    matches!(
        input.trim().to_lowercase().as_str(),
        "y" | "yes" | "s" | "si" | "sí"
    )
}
