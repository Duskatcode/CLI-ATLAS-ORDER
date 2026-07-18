use std::fs;
use std::path::Path;

/// Profundidad máxima de recursión al buscar marcadores de proyecto,
/// para evitar recorrer árboles enormes o cíclicos por symlinks.
const MAX_DEPTH: u32 = 10;

/// Nombres de archivo/carpeta que indican que un directorio es la raíz
/// (o parte) de un proyecto de código, y por lo tanto nunca debe
/// clasificarse ni reorganizarse internamente.
const PROJECT_MARKERS: &[&str] = &[
    ".git",
    ".gitignore",
    ".gitattributes",
    "Cargo.toml",
    "Cargo.lock",
    "package.json",
    "package-lock.json",
    "yarn.lock",
    "node_modules",
    "composer.json",
    "go.mod",
    "Dockerfile",
    "docker-compose.yml",
    "pyproject.toml",
    "requirements.txt",
    "Pipfile",
    "pom.xml",
    "build.gradle",
    "build.gradle.kts",
    "Gemfile",
    "Gemfile.lock",
    "Rakefile",
];

/// Determina si `path` (una carpeta) parece ser un proyecto de código,
/// buscando marcadores conocidos hasta `MAX_DEPTH` niveles de profundidad.
/// No sigue symlinks, para evitar recursión peligrosa o infinita.
pub fn is_project(path: &Path) -> bool {
    has_project_marker(path, 0)
}

fn has_project_marker(dir: &Path, depth: u32) -> bool {
    if depth > MAX_DEPTH {
        return false;
    }

    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(_) => return false,
    };

    let mut subdirs = Vec::new();

    for entry in entries.flatten() {
        let file_type = match entry.file_type() {
            Ok(file_type) => file_type,
            Err(_) => continue,
        };

        // No seguir symlinks: evita recursión peligrosa o infinita.
        if file_type.is_symlink() {
            continue;
        }

        let name = entry.file_name();
        let name = name.to_string_lossy();

        if PROJECT_MARKERS.contains(&name.as_ref()) {
            return true;
        }

        if file_type.is_dir() {
            subdirs.push(entry.path());
        }
    }

    subdirs
        .into_iter()
        .any(|subdir| has_project_marker(&subdir, depth + 1))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn temp_dir(name: &str) -> std::path::PathBuf {
        let dir =
            std::env::temp_dir().join(format!("atlas-order-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn detecta_proyecto_rust_en_raiz() {
        let dir = temp_dir("rust-root");
        fs::write(dir.join("Cargo.toml"), "").unwrap();
        assert!(is_project(&dir));
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn detecta_proyecto_node_anidado() {
        let dir = temp_dir("node-nested");
        let nested = dir.join("nested");
        fs::create_dir_all(&nested).unwrap();
        fs::write(nested.join("package.json"), "{}").unwrap();
        assert!(is_project(&dir));
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn carpeta_normal_no_es_proyecto() {
        let dir = temp_dir("plain");
        fs::write(dir.join("foto.png"), "").unwrap();
        assert!(!is_project(&dir));
        fs::remove_dir_all(&dir).unwrap();
    }
}
