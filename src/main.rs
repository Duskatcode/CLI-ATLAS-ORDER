use clap::Parser;

use atlas_order::app;
use atlas_order::cli::{Cli, Command};

fn main() {
    let cli = Cli::parse();

    match cli.command {
        Some(Command::Scan) => app::run_scan(),
        Some(Command::Plan) => app::run_plan(),
        Some(Command::Apply) => app::run_not_implemented("apply", "MVP2"),
        Some(Command::Undo) => app::run_not_implemented("undo", "MVP3"),
        Some(Command::Duplicates) => app::run_not_implemented("duplicates", "MVP4"),
        Some(Command::Config) => app::run_not_implemented("config", "MVP5"),
        None => {
            println!("Atlas-Order todavía no tiene interfaz TUI (llegará más adelante).");
            println!("Usa 'atlas-order plan' para ver el plan de organización, o 'atlas-order scan' para solo listar.");
        }
    }
}
