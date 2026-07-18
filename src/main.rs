use clap::Parser;

use atlas_order::app;
use atlas_order::cli::{Cli, Command};

fn main() {
    let cli = Cli::parse();

    match cli.command {
        Some(Command::Scan) => app::run_scan(),
        Some(Command::Plan) => app::run_plan(),
        Some(Command::Apply) => app::run_apply(),
        Some(Command::Undo) => app::run_undo(),
        Some(Command::Duplicates) => app::run_duplicates(),
        Some(Command::Config) => app::run_config(),
        Some(Command::Audit) => app::run_audit(),
        None => {
            if let Err(err) = atlas_order::ui::run() {
                eprintln!("Error en la interfaz: {err}");
                std::process::exit(1);
            }
        }
    }
}
