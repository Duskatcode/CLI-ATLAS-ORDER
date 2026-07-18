use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(
    name = "atlas-order",
    version,
    about = "Organizador de archivos personales para macOS"
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Command>,
}

#[derive(Subcommand)]
pub enum Command {
    /// Solo escanea las carpetas fuente y lista lo que encuentra.
    Scan,
    /// Escanea, clasifica y muestra el plan completo de organización.
    Plan,
    /// Aplica el plan: mueve las acciones en estado Ready (confirmación
    /// por lotes) y, por separado, ofrece mover cada carpeta de
    /// proyecto detectada, con confirmación individual por carpeta.
    Apply,
    /// Deshace la última aplicación, restaurando cada archivo a su
    /// ubicación original, previa confirmación interactiva.
    Undo,
    /// Busca archivos duplicados por contenido (SHA-256, nunca por
    /// nombre) y pregunta, por cada copia adicional, si conservarla,
    /// eliminarla o renombrarla.
    Duplicates,
    /// Crea ~/.atlas-order/config.toml si no existe, y muestra las
    /// fuentes y exclusiones efectivas.
    Config,
    /// Revisa Projects/ y reporta qué no está organizado por
    /// tecnología. Solo informa: nunca mueve ni corrige nada.
    Audit,
}
