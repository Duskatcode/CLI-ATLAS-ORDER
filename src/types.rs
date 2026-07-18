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

/// Todas las categorías, para poder recorrerlas (p. ej. reconocer una
/// carpeta de destino propia de Atlas-Order por su nombre).
pub const ALL_CATEGORIAS: [Categoria; 11] = [
    Categoria::Images,
    Categoria::Videos,
    Categoria::Documents,
    Categoria::Audio,
    Categoria::Archives,
    Categoria::Installers,
    Categoria::Projects,
    Categoria::Sensitive,
    Categoria::Protected,
    Categoria::Backups,
    Categoria::Review,
];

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

    /// `true` si `name` coincide exactamente con el nombre de carpeta
    /// destino de alguna categoría (p. ej. "Images", "Review"). Sirve
    /// para reconocer las carpetas que el propio Atlas-Order crea, y
    /// nunca volver a reprocesarlas.
    pub fn is_own_folder_name(name: &str) -> bool {
        ALL_CATEGORIAS.iter().any(|c| c.folder_name() == name)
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
