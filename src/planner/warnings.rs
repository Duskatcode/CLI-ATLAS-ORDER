use std::path::{Path, PathBuf};

use crate::types::FileAction;

/// A partir de esta distancia de edición, dos nombres ya no se
/// consideran "casi iguales".
const MAX_DISTANCE: usize = 2;

/// Nombres más cortos que esto se ignoran: con pocas letras, casi
/// cualquier par de carpetas parecería "casi igual" y el aviso
/// dejaría de ser útil.
const MIN_NAME_LEN: usize = 4;

/// Dos carpetas de primer nivel, dentro de la misma fuente, con
/// nombres casi idénticos (p. ej. "Projects" y "Proyects"). Es
/// puramente informativo: Atlas-Order nunca fusiona ni renombra
/// carpetas por su cuenta, solo avisa para que el usuario decida.
#[derive(Debug, Clone)]
pub struct SimilarNameWarning {
    pub a: PathBuf,
    pub b: PathBuf,
}

/// Busca pares de carpetas (dentro de la misma carpeta fuente) cuyos
/// nombres difieren muy poco entre sí, comparando por distancia de
/// Levenshtein sin distinguir mayúsculas/minúsculas.
pub fn detect_similar_directory_names(actions: &[FileAction]) -> Vec<SimilarNameWarning> {
    let mut directories: Vec<&PathBuf> = actions
        .iter()
        .map(|action| &action.source)
        .filter(|path| path.is_dir())
        .collect();
    directories.sort();

    let mut warnings = Vec::new();

    for i in 0..directories.len() {
        for j in (i + 1)..directories.len() {
            let a = directories[i];
            let b = directories[j];

            if a.parent() != b.parent() {
                continue;
            }

            let name_a = name_of(a).to_lowercase();
            let name_b = name_of(b).to_lowercase();

            if name_a.len() < MIN_NAME_LEN || name_b.len() < MIN_NAME_LEN {
                continue;
            }

            if levenshtein(&name_a, &name_b) <= MAX_DISTANCE {
                warnings.push(SimilarNameWarning {
                    a: a.clone(),
                    b: b.clone(),
                });
            }
        }
    }

    warnings
}

fn name_of(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_default()
}

/// Distancia de Levenshtein clásica, sin dependencias externas.
fn levenshtein(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut dp = vec![vec![0usize; b.len() + 1]; a.len() + 1];

    for (i, row) in dp.iter_mut().enumerate() {
        row[0] = i;
    }
    for (j, cell) in dp[0].iter_mut().enumerate() {
        *cell = j;
    }

    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            dp[i][j] = (dp[i - 1][j] + 1)
                .min(dp[i][j - 1] + 1)
                .min(dp[i - 1][j - 1] + cost);
        }
    }

    dp[a.len()][b.len()]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{ActionStatus, Categoria};
    use std::fs;

    fn dir_action(path: PathBuf) -> FileAction {
        FileAction::new(path, None, Categoria::Review, ActionStatus::Review, None)
    }

    fn temp_source(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "atlas-order-warnings-test-{name}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn detecta_nombres_casi_identicos_en_la_misma_fuente() {
        let src = temp_source("similar");
        let a = src.join("Projects");
        let b = src.join("Proyects");
        fs::create_dir_all(&a).unwrap();
        fs::create_dir_all(&b).unwrap();

        let actions = vec![dir_action(a.clone()), dir_action(b.clone())];
        let warnings = detect_similar_directory_names(&actions);

        assert_eq!(warnings.len(), 1);
        assert!(
            (warnings[0].a == a && warnings[0].b == b)
                || (warnings[0].a == b && warnings[0].b == a)
        );

        fs::remove_dir_all(&src).unwrap();
    }

    #[test]
    fn nombres_distintos_no_generan_aviso() {
        let src = temp_source("different");
        let a = src.join("Images");
        let b = src.join("Documents");
        fs::create_dir_all(&a).unwrap();
        fs::create_dir_all(&b).unwrap();

        let actions = vec![dir_action(a), dir_action(b)];
        assert!(detect_similar_directory_names(&actions).is_empty());

        fs::remove_dir_all(&src).unwrap();
    }

    #[test]
    fn no_compara_carpetas_de_fuentes_distintas() {
        let src_a = temp_source("root-a");
        let src_b = temp_source("root-b");
        let a = src_a.join("Projects");
        let b = src_b.join("Proyects");
        fs::create_dir_all(&a).unwrap();
        fs::create_dir_all(&b).unwrap();

        let actions = vec![dir_action(a), dir_action(b)];
        assert!(detect_similar_directory_names(&actions).is_empty());

        fs::remove_dir_all(&src_a).unwrap();
        fs::remove_dir_all(&src_b).unwrap();
    }
}
