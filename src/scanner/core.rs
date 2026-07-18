use std::path::PathBuf;

use super::filesystem::list_top_level;

/// Una entrada encontrada en una carpeta fuente, lista para pasar al
/// planner. El scanner solo observa: no clasifica ni decide destino.
#[derive(Debug, Clone)]
pub struct ScanEntry {
    pub path: PathBuf,
    pub source_root: PathBuf,
    pub is_dir: bool,
    pub is_symlink: bool,
}

/// Escanea el primer nivel de cada carpeta fuente. No recorre
/// subcarpetas: la decisión de qué hacer con una subcarpeta (¿es un
/// proyecto?) la toma el planner, no el scanner.
pub fn scan_sources(sources: &[PathBuf]) -> Vec<ScanEntry> {
    sources
        .iter()
        .flat_map(|source_root| {
            list_top_level(source_root)
                .into_iter()
                .map(move |entry| ScanEntry {
                    path: entry.path,
                    source_root: source_root.clone(),
                    is_dir: entry.is_dir,
                    is_symlink: entry.is_symlink,
                })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn escanea_multiples_fuentes() {
        let base =
            std::env::temp_dir().join(format!("atlas-order-scan-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let src_a = base.join("a");
        let src_b = base.join("b");
        fs::create_dir_all(&src_a).unwrap();
        fs::create_dir_all(&src_b).unwrap();
        fs::write(src_a.join("foto.png"), "").unwrap();
        fs::write(src_b.join("video.mp4"), "").unwrap();

        let entries = scan_sources(&[src_a.clone(), src_b.clone()]);
        assert_eq!(entries.len(), 2);
        assert!(entries.iter().any(|e| e.source_root == src_a));
        assert!(entries.iter().any(|e| e.source_root == src_b));

        fs::remove_dir_all(&base).unwrap();
    }
}
