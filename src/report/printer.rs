use std::collections::BTreeMap;

use crate::planner::detect_similar_directory_names;
use crate::types::{ActionStatus, FileAction};

fn status_label(status: ActionStatus) -> &'static str {
    match status {
        ActionStatus::Ready => "Ready",
        ActionStatus::Conflict => "Conflict",
        ActionStatus::SkippedProject => "SkippedProject",
        ActionStatus::SkippedSensitive => "SkippedSensitive",
        ActionStatus::SkippedProtected => "SkippedProtected",
        ActionStatus::SkippedBackup => "SkippedBackup",
        ActionStatus::SkippedUnknown => "SkippedUnknown",
        ActionStatus::Review => "Review",
    }
}

/// Imprime el plan agrupado por categoría, con el estado de cada
/// acción, y un resumen final de totales por estado.
pub fn print_plan(actions: &[FileAction]) {
    if actions.is_empty() {
        println!("No se encontraron archivos ni carpetas en las carpetas fuente configuradas.");
        return;
    }

    let mut by_categoria: BTreeMap<&'static str, Vec<&FileAction>> = BTreeMap::new();
    for action in actions {
        by_categoria
            .entry(action.categoria.folder_name())
            .or_default()
            .push(action);
    }

    for (categoria, group) in &by_categoria {
        println!("\n== {categoria} ({}) ==", group.len());
        for action in group {
            let destino = action
                .destination
                .as_ref()
                .map(|d| d.display().to_string())
                .unwrap_or_else(|| "(sin destino)".to_string());

            println!(
                "  [{}] {} -> {}",
                status_label(action.status),
                action.source.display(),
                destino
            );

            if let Some(reason) = &action.reason {
                println!("      motivo: {reason}");
            }
        }
    }

    print_summary(actions);
    print_similar_name_warnings(actions);
}

fn print_similar_name_warnings(actions: &[FileAction]) {
    let warnings = detect_similar_directory_names(actions);
    if warnings.is_empty() {
        return;
    }

    println!("\n== Avisos ({}) ==", warnings.len());
    for warning in &warnings {
        println!(
            "  '{}' y '{}' tienen nombres casi idénticos: ¿son la misma carpeta escrita dos veces?",
            warning.a.display(),
            warning.b.display()
        );
    }
}

fn print_summary(actions: &[FileAction]) {
    let mut totals: BTreeMap<&'static str, usize> = BTreeMap::new();
    for action in actions {
        *totals.entry(status_label(action.status)).or_default() += 1;
    }

    println!("\n== Resumen ({} elementos) ==", actions.len());
    for (status, count) in &totals {
        println!("  {status}: {count}");
    }
}
