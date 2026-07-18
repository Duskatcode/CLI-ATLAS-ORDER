use std::fs;
use std::path::Path;

/// Profundidad máxima al buscar marcadores de tecnología, igual que
/// `is_project`.
const MAX_DEPTH: u32 = 10;

/// Tecnología principal detectada en un proyecto, a partir de sus
/// marcadores de dependencias/build. `Other` cubre proyectos
/// detectados solo por `.git`/`Dockerfile`/etc., sin ningún marcador
/// específico de lenguaje.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Technology {
    Rust,
    Node,
    Python,
    Go,
    Java,
    Ruby,
    Php,
    Other,
}

/// Todas las tecnologías reconocidas, para poder recorrerlas (p. ej.
/// al auditar qué subcarpetas de `Projects/` existen).
pub const ALL_TECHNOLOGIES: [Technology; 8] = [
    Technology::Rust,
    Technology::Node,
    Technology::Python,
    Technology::Go,
    Technology::Java,
    Technology::Ruby,
    Technology::Php,
    Technology::Other,
];

impl Technology {
    /// Nombre de la subcarpeta dentro de `Projects/` para esta
    /// tecnología.
    pub fn folder_name(self) -> &'static str {
        match self {
            Technology::Rust => "Rust",
            Technology::Node => "Node",
            Technology::Python => "Python",
            Technology::Go => "Go",
            Technology::Java => "Java",
            Technology::Ruby => "Ruby",
            Technology::Php => "PHP",
            Technology::Other => "Other",
        }
    }

    /// La tecnología cuya `folder_name()` coincide exactamente con
    /// `name`, si existe.
    pub fn from_folder_name(name: &str) -> Option<Technology> {
        ALL_TECHNOLOGIES
            .iter()
            .copied()
            .find(|tech| tech.folder_name() == name)
    }
}

/// Marcador -> tecnología, en orden de prioridad: si un proyecto
/// tiene marcadores de más de una tecnología (p. ej. un backend
/// Python con un frontend Node adentro), gana el primero de esta
/// lista que se encuentre.
const TECHNOLOGY_MARKERS: &[(&str, Technology)] = &[
    ("Cargo.toml", Technology::Rust),
    ("Cargo.lock", Technology::Rust),
    ("go.mod", Technology::Go),
    ("pyproject.toml", Technology::Python),
    ("requirements.txt", Technology::Python),
    ("Pipfile", Technology::Python),
    ("package.json", Technology::Node),
    ("package-lock.json", Technology::Node),
    ("yarn.lock", Technology::Node),
    ("pom.xml", Technology::Java),
    ("build.gradle", Technology::Java),
    ("build.gradle.kts", Technology::Java),
    ("Gemfile", Technology::Ruby),
    ("Gemfile.lock", Technology::Ruby),
    ("composer.json", Technology::Php),
];

/// Detecta la tecnología principal de un proyecto, buscando
/// marcadores hasta `MAX_DEPTH` niveles de profundidad (igual que
/// `is_project`, sin seguir symlinks). Si no encuentra ningún
/// marcador específico de lenguaje (solo `.git`, `Dockerfile`, etc.),
/// devuelve `Technology::Other`.
pub fn detect_technology(path: &Path) -> Technology {
    let mut found = Vec::new();
    collect_markers(path, 0, &mut found);

    for (marker, technology) in TECHNOLOGY_MARKERS {
        if found.iter().any(|name| name == marker) {
            return *technology;
        }
    }

    Technology::Other
}

fn collect_markers(dir: &Path, depth: u32, found: &mut Vec<String>) {
    if depth > MAX_DEPTH {
        return;
    }

    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(_) => return,
    };

    let mut subdirs = Vec::new();

    for entry in entries.flatten() {
        let file_type = match entry.file_type() {
            Ok(file_type) => file_type,
            Err(_) => continue,
        };

        if file_type.is_symlink() {
            continue;
        }

        let name = entry.file_name().to_string_lossy().to_string();
        if TECHNOLOGY_MARKERS.iter().any(|(marker, _)| *marker == name) {
            found.push(name);
        }

        if file_type.is_dir() {
            subdirs.push(entry.path());
        }
    }

    for subdir in subdirs {
        collect_markers(&subdir, depth + 1, found);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn temp_dir(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "atlas-order-technology-test-{name}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn detecta_rust_por_cargo_toml() {
        let dir = temp_dir("rust");
        fs::write(dir.join("Cargo.toml"), "").unwrap();
        assert_eq!(detect_technology(&dir), Technology::Rust);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn detecta_node_por_package_json_anidado() {
        let dir = temp_dir("node");
        let nested = dir.join("src");
        fs::create_dir_all(&nested).unwrap();
        fs::write(nested.join("package.json"), "{}").unwrap();
        assert_eq!(detect_technology(&dir), Technology::Node);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn detecta_python_por_pyproject() {
        let dir = temp_dir("python");
        fs::write(dir.join("pyproject.toml"), "").unwrap();
        assert_eq!(detect_technology(&dir), Technology::Python);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn sin_marcador_de_lenguaje_especifico_es_other() {
        let dir = temp_dir("generic");
        fs::write(dir.join("Dockerfile"), "").unwrap();
        assert_eq!(detect_technology(&dir), Technology::Other);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn rust_gana_sobre_node_por_prioridad() {
        let dir = temp_dir("mixed");
        fs::write(dir.join("Cargo.toml"), "").unwrap();
        let frontend = dir.join("frontend");
        fs::create_dir_all(&frontend).unwrap();
        fs::write(frontend.join("package.json"), "{}").unwrap();
        assert_eq!(detect_technology(&dir), Technology::Rust);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn from_folder_name_reconoce_nombres_validos() {
        assert_eq!(Technology::from_folder_name("Rust"), Some(Technology::Rust));
        assert_eq!(Technology::from_folder_name("PHP"), Some(Technology::Php));
        assert_eq!(Technology::from_folder_name("Cobol"), None);
    }
}
