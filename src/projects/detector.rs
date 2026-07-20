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
///
/// También protege carpetas que son, en sí mismas, un almacén crudo de
/// git (por ejemplo `.git.backup-20260420-200036`, un `.git` renombrado
/// a mano como respaldo): aunque no se llamen `.git` ni contengan un
/// marcador con ese nombre, mover o reorganizar sus internos podría
/// arruinar una recuperación.
pub fn is_project(path: &Path) -> bool {
    looks_like_raw_git_store(path) || has_project_marker(path, 0)
}

/// Un directorio "es" un almacén git crudo si tiene la forma interna
/// de un `.git`: una carpeta `objects/` y un archivo `index` como
/// hijos directos. Esto cubre backups manuales donde alguien renombró
/// `.git` a otra cosa en vez de moverlo.
fn looks_like_raw_git_store(dir: &Path) -> bool {
    dir.join("objects").is_dir() && dir.join("index").is_file()
}

/// Un vault de notas (Obsidian y similares dejan una carpeta
/// `.obsidian`) versionado con git es, para `is_project`, "un
/// proyecto" — y con razón: nunca debe reorganizarse ni dispersarse.
/// Pero no es software, así que no tiene tecnología ni debería
/// proponerse moverlo a `Projects/`. Se usa tanto en el planner (para
/// no ofrecer moverlo ahí) como en `audit` (para no pedirle que se
/// organice por tecnología).
pub fn is_note_vault(path: &Path) -> bool {
    path.join(".obsidian").is_dir()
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

    #[test]
    fn detecta_almacen_git_crudo_sin_nombre_git() {
        let dir = temp_dir("git-backup");
        fs::create_dir_all(dir.join("objects")).unwrap();
        fs::write(dir.join("index"), "").unwrap();
        assert!(is_project(&dir));
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn carpeta_con_solo_objects_no_basta() {
        let dir = temp_dir("objects-only");
        fs::create_dir_all(dir.join("objects")).unwrap();
        assert!(!is_project(&dir));
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn detecta_vault_de_notas_por_carpeta_obsidian() {
        let dir = temp_dir("vault");
        fs::create_dir_all(dir.join(".obsidian")).unwrap();
        assert!(is_note_vault(&dir));
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn carpeta_normal_no_es_vault() {
        let dir = temp_dir("not-a-vault");
        fs::write(dir.join("foto.png"), "").unwrap();
        assert!(!is_note_vault(&dir));
        fs::remove_dir_all(&dir).unwrap();
    }
}
