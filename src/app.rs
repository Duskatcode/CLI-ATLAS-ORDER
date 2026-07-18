use std::fs;
use std::io::{self, Write};
use std::path::PathBuf;

use crate::actions::{
    apply_ready_actions, find_latest_log, mark_as_undone, read_log, undo_moves, write_log,
};
use crate::config::default_sources;
use crate::duplicates::{find_duplicate_groups, rename_with_suffix, DuplicateGroup};
use crate::planner::build_plan;
use crate::report::print_plan;
use crate::scanner::scan_sources;
use crate::types::ActionStatus;

/// Comando `scan`: solo observa las carpetas fuente y lista lo
/// encontrado, sin clasificar ni proponer destinos.
pub fn run_scan() {
    let sources = default_sources();
    let entries = scan_sources(&sources);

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
    let sources = default_sources();
    let actions = build_plan(&sources);
    print_plan(&actions);
}

pub fn run_not_implemented(command: &str, mvp: &str) {
    println!("El comando '{command}' todavía no está implementado ({mvp}). Por ahora usa 'atlas-order plan'.");
}

/// Comando `apply`: construye el plan, muestra un resumen y pide
/// confirmación explícita antes de mover un solo archivo. Solo se
/// mueven las acciones en estado `Ready`; todo lo demás
/// (`Conflict`, `SkippedProject`, `SkippedSensitive`,
/// `SkippedUnknown`, `Review`) se queda exactamente donde está.
pub fn run_apply() {
    let sources = default_sources();
    let actions = build_plan(&sources);

    let ready_count = count_status(&actions, ActionStatus::Ready);
    let conflict_count = count_status(&actions, ActionStatus::Conflict);
    let skipped_project_count = count_status(&actions, ActionStatus::SkippedProject);

    if ready_count == 0 {
        println!("No hay acciones listas para aplicar. Nada que mover.");
        return;
    }

    println!("{ready_count} archivos serán movidos.");
    println!("{conflict_count} conflictos (no se tocarán).");
    println!("{skipped_project_count} proyectos omitidos (no se tocarán).");

    if !confirm("¿Continuar? [y/N] ") {
        println!("Operación cancelada. No se movió nada.");
        return;
    }

    let result = apply_ready_actions(&actions);

    if !result.moved.is_empty() {
        match write_log(&result.moved) {
            Ok(path) => println!("Log de la operación guardado en {}", path.display()),
            Err(err) => eprintln!("Aviso: no se pudo guardar el log de la operación: {err}"),
        }
    }

    println!("{} archivos movidos correctamente.", result.moved.len());

    if !result.failed.is_empty() {
        println!("{} archivos fallaron al mover:", result.failed.len());
        for (path, error) in &result.failed {
            println!("  {} -> error: {error}", path.display());
        }
    }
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

/// Comando `duplicates`: escanea las fuentes, calcula SHA-256 de cada
/// archivo elegible (nunca de proyectos, sensibles o symlinks) y, por
/// cada grupo de contenido idéntico, pregunta qué hacer con cada
/// copia adicional. La primera ruta de cada grupo (orden alfabético)
/// se trata como el "original" y nunca se toca automáticamente.
pub fn run_duplicates() {
    let sources = default_sources();
    let actions = build_plan(&sources);

    let candidate_files: Vec<PathBuf> = actions
        .iter()
        .filter(|action| {
            !matches!(
                action.status,
                ActionStatus::SkippedProject
                    | ActionStatus::SkippedSensitive
                    | ActionStatus::SkippedUnknown
            ) && action.source.is_file()
        })
        .map(|action| action.source.clone())
        .collect();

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
