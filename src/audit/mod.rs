use std::fs;
use std::path::{Path, PathBuf};

use crate::projects::{detect_technology, is_project, Technology};
use crate::types::Categoria;

/// Un problema encontrado al auditar `Projects/`: nunca se corrige
/// solo, es puramente informativo para que el usuario decida qué
/// hacer (moverlo a mano, o con `apply` la próxima vez que
/// Atlas-Order lo detecte).
#[derive(Debug, Clone)]
pub struct AuditIssue {
    pub path: PathBuf,
    pub message: String,
}

/// Audita la carpeta `Projects/` de cada fuente configurada: revisa
/// que cada proyecto esté dentro de la subcarpeta de tecnología que
/// le corresponde, y que no haya nada suelto que no pertenezca ahí.
/// Solo lee: nunca mueve ni corrige nada.
pub fn audit_projects(sources: &[PathBuf]) -> Vec<AuditIssue> {
    let mut issues = Vec::new();

    for source in sources {
        let projects_dir = source.join(Categoria::Projects.folder_name());
        if projects_dir.is_dir() {
            audit_container(&projects_dir, &mut issues);
        }
    }

    issues
}

fn audit_container(projects_dir: &Path, issues: &mut Vec<AuditIssue>) {
    let entries = match fs::read_dir(projects_dir) {
        Ok(entries) => entries,
        Err(_) => return,
    };

    for entry in entries.flatten() {
        let file_type = match entry.file_type() {
            Ok(file_type) => file_type,
            Err(_) => continue,
        };

        if file_type.is_symlink() {
            continue;
        }

        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();

        if !file_type.is_dir() {
            issues.push(AuditIssue {
                path,
                message: "archivo suelto directamente dentro de Projects/: debería estar en una subcarpeta de tecnología, o no ser un proyecto en absoluto".to_string(),
            });
            continue;
        }

        match Technology::from_folder_name(&name) {
            Some(expected) => audit_technology_folder(&path, expected, issues),
            None => audit_loose_entry(path, issues),
        }
    }
}

/// Una carpeta versionada con git pero que en realidad es un vault de
/// notas (Obsidian y similares dejan una carpeta `.obsidian`), no un
/// proyecto de código. `is_project` la protege igual (nunca se toca,
/// nunca se dispersa: eso es correcto y deseable), pero no tiene
/// sentido pedirle que se organice por tecnología de programación.
fn is_note_vault(path: &Path) -> bool {
    path.join(".obsidian").is_dir()
}

/// Una carpeta directamente dentro de `Projects/` que no es ninguna
/// subcarpeta de tecnología conocida: o es un proyecto todavía sin
/// organizar, o no debería estar ahí.
fn audit_loose_entry(path: PathBuf, issues: &mut Vec<AuditIssue>) {
    if is_note_vault(&path) {
        return;
    }

    if is_project(&path) {
        let technology = detect_technology(&path);
        issues.push(AuditIssue {
            message: format!(
                "proyecto sin organizar por tecnología (detectado: {}); debería estar en Projects/{}/",
                technology.folder_name(),
                technology.folder_name()
            ),
            path,
        });
    } else {
        issues.push(AuditIssue {
            path,
            message: "no parece un proyecto de código ni una subcarpeta de tecnología reconocida"
                .to_string(),
        });
    }
}

fn audit_technology_folder(tech_dir: &Path, expected: Technology, issues: &mut Vec<AuditIssue>) {
    let entries = match fs::read_dir(tech_dir) {
        Ok(entries) => entries,
        Err(_) => return,
    };

    for entry in entries.flatten() {
        let file_type = match entry.file_type() {
            Ok(file_type) => file_type,
            Err(_) => continue,
        };

        if file_type.is_symlink() {
            continue;
        }

        let path = entry.path();

        if !file_type.is_dir() {
            issues.push(AuditIssue {
                path,
                message: format!(
                    "archivo suelto dentro de Projects/{}/: no es un proyecto",
                    expected.folder_name()
                ),
            });
            continue;
        }

        if is_note_vault(&path) {
            continue;
        }

        if !is_project(&path) {
            issues.push(AuditIssue {
                path,
                message: format!(
                    "no parece un proyecto de código; no debería estar dentro de Projects/{}/",
                    expected.folder_name()
                ),
            });
            continue;
        }

        let actual = detect_technology(&path);
        if actual != expected {
            issues.push(AuditIssue {
                path,
                message: format!(
                    "detectado como {}, pero está guardado en Projects/{}/",
                    actual.folder_name(),
                    expected.folder_name()
                ),
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn temp_source(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "atlas-order-audit-test-{name}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn proyecto_bien_organizado_no_genera_avisos() {
        let src = temp_source("well-organized");
        let project = src.join("Projects").join("Rust").join("mi-app");
        fs::create_dir_all(&project).unwrap();
        fs::write(project.join("Cargo.toml"), "").unwrap();

        let issues = audit_projects(std::slice::from_ref(&src));
        assert!(issues.is_empty());

        fs::remove_dir_all(&src).unwrap();
    }

    #[test]
    fn vault_de_notas_suelto_no_genera_aviso() {
        let src = temp_source("vault-loose");
        let vault = src.join("Projects").join("Mi Vault");
        fs::create_dir_all(vault.join(".git")).unwrap();
        fs::create_dir_all(vault.join(".obsidian")).unwrap();

        let issues = audit_projects(std::slice::from_ref(&src));
        assert!(issues.is_empty());

        fs::remove_dir_all(&src).unwrap();
    }

    #[test]
    fn vault_de_notas_dentro_de_carpeta_de_tecnologia_no_genera_aviso() {
        let src = temp_source("vault-in-tech-folder");
        let vault = src.join("Projects").join("Other").join("Mi Vault");
        fs::create_dir_all(vault.join(".git")).unwrap();
        fs::create_dir_all(vault.join(".obsidian")).unwrap();

        let issues = audit_projects(std::slice::from_ref(&src));
        assert!(issues.is_empty());

        fs::remove_dir_all(&src).unwrap();
    }

    #[test]
    fn proyecto_suelto_sin_carpeta_de_tecnologia_se_reporta() {
        let src = temp_source("loose-project");
        let project = src.join("Projects").join("mi-app");
        fs::create_dir_all(&project).unwrap();
        fs::write(project.join("Cargo.toml"), "").unwrap();

        let issues = audit_projects(std::slice::from_ref(&src));

        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].path, project);
        assert!(issues[0].message.contains("sin organizar"));

        fs::remove_dir_all(&src).unwrap();
    }

    #[test]
    fn proyecto_en_carpeta_de_tecnologia_incorrecta_se_reporta() {
        let src = temp_source("wrong-tech");
        let project = src.join("Projects").join("Node").join("mi-app-rust");
        fs::create_dir_all(&project).unwrap();
        fs::write(project.join("Cargo.toml"), "").unwrap();

        let issues = audit_projects(std::slice::from_ref(&src));

        assert_eq!(issues.len(), 1);
        assert!(issues[0].message.contains("Rust"));
        assert!(issues[0].message.contains("Node"));

        fs::remove_dir_all(&src).unwrap();
    }

    #[test]
    fn carpeta_no_proyecto_dentro_de_tecnologia_se_reporta() {
        let src = temp_source("not-a-project");
        let fake = src.join("Projects").join("Rust").join("no-es-proyecto");
        fs::create_dir_all(&fake).unwrap();
        fs::write(fake.join("notas.txt"), "").unwrap();

        let issues = audit_projects(std::slice::from_ref(&src));

        assert_eq!(issues.len(), 1);
        assert!(issues[0].message.contains("no parece un proyecto"));

        fs::remove_dir_all(&src).unwrap();
    }

    #[test]
    fn sin_carpeta_projects_no_hay_avisos() {
        let src = temp_source("no-projects-dir");
        let issues = audit_projects(std::slice::from_ref(&src));
        assert!(issues.is_empty());
        fs::remove_dir_all(&src).unwrap();
    }
}
