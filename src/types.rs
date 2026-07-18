use std::path::PathBuf;

/// Categoría de destino propuesta para un archivo o carpeta.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Categoria {
    Images,
    Videos,
    Documents,
    Audio,
    Archives,
    Installers,
    Projects,
    Sensitive,
    Protected,
    Backups,
    Review,
}

impl Categoria {
    /// Nombre de la subcarpeta destino dentro de cada carpeta fuente.
    pub fn folder_name(self) -> &'static str {
        match self {
            Categoria::Images => "Images",
            Categoria::Videos => "Videos",
            Categoria::Documents => "Documents",
            Categoria::Audio => "Audio",
            Categoria::Archives => "Archives",
            Categoria::Installers => "Installers",
            Categoria::Projects => "Projects",
            Categoria::Sensitive => "Sensitive",
            Categoria::Protected => "Protected",
            Categoria::Backups => "Backups",
            Categoria::Review => "Review",
        }
    }
}

/// Estado de una acción planificada. Solo `Ready` es elegible para
/// aplicarse automáticamente en MVP2; el resto siempre requiere
/// intervención manual o simplemente nunca se toca.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionStatus {
    Ready,
    Conflict,
    SkippedProject,
    SkippedSensitive,
    SkippedProtected,
    SkippedBackup,
    SkippedUnknown,
    Review,
}

/// Una acción de reubicación planificada para un archivo o carpeta.
#[derive(Debug, Clone)]
pub struct FileAction {
    pub source: PathBuf,
    pub destination: Option<PathBuf>,
    pub categoria: Categoria,
    pub status: ActionStatus,
    pub reason: Option<String>,
}

impl FileAction {
    pub fn new(
        source: PathBuf,
        destination: Option<PathBuf>,
        categoria: Categoria,
        status: ActionStatus,
        reason: Option<String>,
    ) -> Self {
        Self {
            source,
            destination,
            categoria,
            status,
            reason,
        }
    }
}
