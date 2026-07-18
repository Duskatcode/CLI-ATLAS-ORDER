use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::types::{ActionStatus, FileAction};

/// Un movimiento ya ejecutado, para reportar y para el log de MVP3 (undo).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MoveRecord {
    pub source: PathBuf,
    pub destination: PathBuf,
}

#[derive(Debug, Default)]
pub struct ExecutionResult {
    pub moved: Vec<MoveRecord>,
    pub failed: Vec<(PathBuf, String)>,
}

/// Ejecuta únicamente las acciones en estado `Ready`. Cualquier otro
/// estado (`Conflict`, `SkippedProject`, `SkippedSensitive`,
/// `SkippedUnknown`, `Review`) nunca se toca: esto es lo que garantiza
/// que Atlas-Order no mueva nada peligroso, sin importar qué contenga
/// el plan.
pub fn apply_ready_actions(actions: &[FileAction]) -> ExecutionResult {
    let mut result = ExecutionResult::default();

    for action in actions {
        if action.status != ActionStatus::Ready {
            continue;
        }

        let Some(destination) = &action.destination else {
            continue;
        };

        match move_path(&action.source, destination) {
            Ok(()) => result.moved.push(MoveRecord {
                source: action.source.clone(),
                destination: destination.clone(),
            }),
            Err(err) => result.failed.push((action.source.clone(), err.to_string())),
        }
    }

    result
}

/// Mueve un archivo o una carpeta completa de `source` a
/// `destination`, creando la carpeta padre del destino si hace falta.
/// La usan tanto `apply_ready_actions` (archivos `Ready`) como MVP6
/// (mover una carpeta de proyecto completa, siempre con confirmación
/// explícita de quien la invoca: esta función no confirma nada, solo
/// mueve).
pub fn move_path(source: &Path, destination: &Path) -> io::Result<()> {
    if let Some(parent) = destination.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::rename(source, destination)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::Categoria;
    use std::fs;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "atlas-order-executor-test-{name}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn mueve_solo_acciones_ready_y_crea_carpeta_destino() {
        let src = temp_dir("ready");
        let file = src.join("foto.png");
        fs::write(&file, "contenido").unwrap();
        let destination = src.join("Images").join("foto.png");

        let actions = vec![FileAction::new(
            file.clone(),
            Some(destination.clone()),
            Categoria::Images,
            ActionStatus::Ready,
            None,
        )];

        let result = apply_ready_actions(&actions);

        assert_eq!(result.moved.len(), 1);
        assert!(result.failed.is_empty());
        assert!(!file.exists());
        assert!(destination.exists());

        fs::remove_dir_all(&src).unwrap();
    }

    #[test]
    fn nunca_toca_acciones_que_no_son_ready() {
        let src = temp_dir("skip");
        let file = src.join("id_rsa");
        fs::write(&file, "clave").unwrap();

        let actions = vec![FileAction::new(
            file.clone(),
            None,
            Categoria::Sensitive,
            ActionStatus::SkippedSensitive,
            None,
        )];

        let result = apply_ready_actions(&actions);

        assert!(result.moved.is_empty());
        assert!(file.exists());

        fs::remove_dir_all(&src).unwrap();
    }

    #[test]
    fn move_path_mueve_una_carpeta_completa_con_su_contenido() {
        let src = temp_dir("project-dir");
        let project = src.join("mi-proyecto");
        fs::create_dir_all(&project).unwrap();
        fs::write(project.join("Cargo.toml"), "").unwrap();
        fs::write(project.join("main.rs"), "").unwrap();

        let destination = src.join("Projects").join("mi-proyecto");

        move_path(&project, &destination).unwrap();

        assert!(!project.exists());
        assert!(destination.join("Cargo.toml").exists());
        assert!(destination.join("main.rs").exists());

        fs::remove_dir_all(&src).unwrap();
    }
}
