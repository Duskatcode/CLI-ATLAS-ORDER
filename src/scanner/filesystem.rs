use std::fs;
use std::path::{Path, PathBuf};

/// Información mínima de una entrada de directorio, obtenida sin
/// seguir symlinks y tolerando errores de permisos por entrada.
#[derive(Debug, Clone)]
pub struct EntryInfo {
    pub path: PathBuf,
    pub is_dir: bool,
    pub is_symlink: bool,
}

/// Lista las entradas de primer nivel de `dir`. Si `dir` no existe o
/// no se puede leer (permisos, etc.), devuelve una lista vacía en vez
/// de fallar: Atlas-Order nunca debe interrumpirse por una carpeta
/// fuente inaccesible.
pub fn list_top_level(dir: &Path) -> Vec<EntryInfo> {
    let read_dir = match fs::read_dir(dir) {
        Ok(read_dir) => read_dir,
        Err(_) => return Vec::new(),
    };

    read_dir
        .flatten()
        .filter_map(|entry| {
            let file_type = entry.file_type().ok()?;
            Some(EntryInfo {
                path: entry.path(),
                is_dir: file_type.is_dir(),
                is_symlink: file_type.is_symlink(),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn lista_entradas_de_carpeta_existente() {
        let dir = std::env::temp_dir().join(format!("atlas-order-fs-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("a.txt"), "").unwrap();
        fs::create_dir(dir.join("sub")).unwrap();

        let entries = list_top_level(&dir);
        assert_eq!(entries.len(), 2);

        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn carpeta_inexistente_devuelve_vacio() {
        let entries = list_top_level(Path::new("/ruta/que/no/existe/atlas-order"));
        assert!(entries.is_empty());
    }
}
