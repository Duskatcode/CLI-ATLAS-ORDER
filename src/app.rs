use crate::config::default_sources;
use crate::planner::build_plan;
use crate::report::print_plan;
use crate::scanner::scan_sources;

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
