use std::path::PathBuf;

use crate::utils::home_dir;

/// Carpetas fuente analizadas por Atlas-Order en MVP1. La
/// configuración TOML personalizable llega en MVP5; por ahora estas
/// tres rutas están fijas, tal como especifica el diseño del proyecto.
pub fn default_sources() -> Vec<PathBuf> {
    let home = home_dir();
    vec![
        home.join("Downloads"),
        home.join("Desktop"),
        home.join("Documents"),
    ]
}
