use std::io::{self, Write};

use crate::actions::{apply_ready_actions, write_log};
use crate::config::default_sources;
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
