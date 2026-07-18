use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::executor::MoveRecord;
use super::log::ApplyLog;
use crate::utils::home_dir;

fn logs_dir() -> PathBuf {
    home_dir().join(".atlas-order").join("logs")
}

/// Encuentra el log de aplicación más reciente que todavía no fue
/// deshecho (los ya deshechos se renombran con sufijo `.undone` y
/// dejan de tener extensión `.json`, así que quedan excluidos aquí).
pub fn find_latest_log() -> Option<PathBuf> {
    find_latest_log_in(&logs_dir())
}

fn find_latest_log_in(dir: &Path) -> Option<PathBuf> {
    let entries = fs::read_dir(dir).ok()?;

    entries
        .flatten()
        .filter(|entry| entry.path().extension().and_then(|ext| ext.to_str()) == Some("json"))
        .filter_map(|entry| {
            let path = entry.path();
            let timestamp: u64 = path.file_stem()?.to_str()?.parse().ok()?;
            Some((timestamp, path))
        })
        .max_by_key(|(timestamp, _)| *timestamp)
        .map(|(_, path)| path)
}

pub fn read_log(path: &Path) -> io::Result<ApplyLog> {
    let contents = fs::read_to_string(path)?;
    serde_json::from_str(&contents).map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))
}

#[derive(Debug, Default)]
pub struct UndoResult {
    pub restored: Vec<MoveRecord>,
    pub skipped: Vec<(PathBuf, String)>,
}

/// Revierte una lista de movimientos: mueve cada archivo de su
/// destino registrado de vuelta a su origen original. Nunca
/// sobrescribe nada: si el origen ya tiene algo, o el destino
/// registrado ya no existe (el usuario lo movió, renombró o borró),
/// esa entrada se reporta como omitida en vez de forzar la operación.
pub fn undo_moves(moves: &[MoveRecord]) -> UndoResult {
    let mut result = UndoResult::default();

    for record in moves {
        if !record.destination.exists() {
            result.skipped.push((
                record.destination.clone(),
                "el archivo ya no está en el destino registrado".to_string(),
            ));
            continue;
        }

        if record.source.exists() {
            result.skipped.push((
                record.destination.clone(),
                "ya existe algo en la ubicación original: no se sobrescribe".to_string(),
            ));
            continue;
        }

        match move_back(&record.destination, &record.source) {
            Ok(()) => result.restored.push(record.clone()),
            Err(err) => result
                .skipped
                .push((record.destination.clone(), err.to_string())),
        }
    }

    result
}

fn move_back(from: &Path, to: &Path) -> io::Result<()> {
    if let Some(parent) = to.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::rename(from, to)
}

/// Marca un log como ya deshecho, renombrándolo para que
/// `find_latest_log` deje de considerarlo.
pub fn mark_as_undone(path: &Path) -> io::Result<PathBuf> {
    let undone_path = path.with_extension("json.undone");
    fs::rename(path, &undone_path)?;
    Ok(undone_path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "atlas-order-undo-test-{name}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn encuentra_el_log_mas_reciente_e_ignora_los_deshechos() {
        let dir = temp_dir("latest");
        fs::write(dir.join("100.json"), "{}").unwrap();
        fs::write(dir.join("300.json"), "{}").unwrap();
        fs::write(dir.join("200.json.undone"), "{}").unwrap();

        let latest = find_latest_log_in(&dir).unwrap();
        assert_eq!(latest.file_name().unwrap(), "300.json");

        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn restaura_archivos_a_su_ubicacion_original() {
        let dir = temp_dir("restore");
        let dest_dir = dir.join("Images");
        fs::create_dir_all(&dest_dir).unwrap();
        let destination = dest_dir.join("foto.png");
        fs::write(&destination, "contenido").unwrap();
        let source = dir.join("foto.png");

        let moves = vec![MoveRecord {
            source: source.clone(),
            destination: destination.clone(),
        }];

        let result = undo_moves(&moves);

        assert_eq!(result.restored.len(), 1);
        assert!(result.skipped.is_empty());
        assert!(source.exists());
        assert!(!destination.exists());

        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn no_sobrescribe_si_ya_hay_algo_en_el_origen() {
        let dir = temp_dir("conflict");
        let dest_dir = dir.join("Images");
        fs::create_dir_all(&dest_dir).unwrap();
        let destination = dest_dir.join("foto.png");
        fs::write(&destination, "movido").unwrap();
        let source = dir.join("foto.png");
        fs::write(&source, "algo nuevo ya está aquí").unwrap();

        let moves = vec![MoveRecord {
            source: source.clone(),
            destination: destination.clone(),
        }];

        let result = undo_moves(&moves);

        assert!(result.restored.is_empty());
        assert_eq!(result.skipped.len(), 1);
        assert!(destination.exists());

        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn omite_si_el_destino_registrado_ya_no_existe() {
        let dir = temp_dir("missing");
        let destination = dir.join("Images").join("foto.png");
        let source = dir.join("foto.png");

        let moves = vec![MoveRecord {
            source: source.clone(),
            destination: destination.clone(),
        }];

        let result = undo_moves(&moves);

        assert!(result.restored.is_empty());
        assert_eq!(result.skipped.len(), 1);

        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn marcar_como_deshecho_renombra_el_log() {
        let dir = temp_dir("mark");
        let log_path = dir.join("123.json");
        fs::write(&log_path, "{}").unwrap();

        let undone_path = mark_as_undone(&log_path).unwrap();

        assert!(!log_path.exists());
        assert!(undone_path.exists());
        assert!(find_latest_log_in(&dir).is_none());

        fs::remove_dir_all(&dir).unwrap();
    }
}
