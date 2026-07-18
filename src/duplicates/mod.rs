mod hash;

pub use hash::hash_file;

use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Un grupo de archivos con contenido idéntico (mismo SHA-256). Nunca
/// se agrupa por nombre: dos archivos con nombres distintos pero el
/// mismo contenido son duplicados; dos archivos con el mismo nombre
/// pero contenido distinto no lo son.
#[derive(Debug, Clone)]
pub struct DuplicateGroup {
    pub hash: String,
    pub paths: Vec<PathBuf>,
}

/// Agrupa una lista de archivos por hash SHA-256 y devuelve solo los
/// grupos con más de un archivo. Un archivo que no se puede leer
/// (permisos, etc.) simplemente se excluye del análisis en vez de
/// abortar todo el proceso.
pub fn find_duplicate_groups(paths: &[PathBuf]) -> Vec<DuplicateGroup> {
    let mut by_hash: HashMap<String, Vec<PathBuf>> = HashMap::new();

    for path in paths {
        if let Ok(hash) = hash_file(path) {
            by_hash.entry(hash).or_default().push(path.clone());
        }
    }

    let mut groups: Vec<DuplicateGroup> = by_hash
        .into_iter()
        .filter(|(_, paths)| paths.len() > 1)
        .map(|(hash, mut paths)| {
            paths.sort();
            DuplicateGroup { hash, paths }
        })
        .collect();

    groups.sort_by(|a, b| a.hash.cmp(&b.hash));
    groups
}

/// Renombra `path` añadiendo un sufijo `_copiaN` antes de la
/// extensión, incrementando `N` hasta encontrar un nombre libre. No
/// sobrescribe nunca un archivo existente.
pub fn rename_with_suffix(path: &Path) -> io::Result<PathBuf> {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("archivo");
    let extension = path.extension().and_then(|s| s.to_str());

    let mut counter = 1u32;
    loop {
        let candidate_name = match extension {
            Some(ext) => format!("{stem}_copia{counter}.{ext}"),
            None => format!("{stem}_copia{counter}"),
        };
        let candidate = parent.join(candidate_name);
        if !candidate.exists() {
            fs::rename(path, &candidate)?;
            return Ok(candidate);
        }
        counter += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "atlas-order-duplicates-test-{name}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn agrupa_por_contenido_no_por_nombre() {
        let dir = temp_dir("groups");
        let a = dir.join("foto.jpg");
        let b = dir.join("copia_de_foto.png");
        let c = dir.join("distinto.txt");
        fs::write(&a, "mismo contenido").unwrap();
        fs::write(&b, "mismo contenido").unwrap();
        fs::write(&c, "contenido diferente").unwrap();

        let groups = find_duplicate_groups(&[a.clone(), b.clone(), c.clone()]);

        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].paths.len(), 2);
        assert!(groups[0].paths.contains(&a));
        assert!(groups[0].paths.contains(&b));

        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn sin_duplicados_no_hay_grupos() {
        let dir = temp_dir("no-dupes");
        let a = dir.join("a.txt");
        let b = dir.join("b.txt");
        fs::write(&a, "uno").unwrap();
        fs::write(&b, "dos").unwrap();

        let groups = find_duplicate_groups(&[a, b]);
        assert!(groups.is_empty());

        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn renombra_con_sufijo_incremental_libre() {
        let dir = temp_dir("rename");
        let original = dir.join("foto.jpg");
        fs::write(&original, "contenido").unwrap();
        fs::write(dir.join("foto_copia1.jpg"), "ya ocupado").unwrap();

        let renamed = rename_with_suffix(&original).unwrap();

        assert_eq!(renamed, dir.join("foto_copia2.jpg"));
        assert!(renamed.exists());
        assert!(!original.exists());

        fs::remove_dir_all(&dir).unwrap();
    }
}
