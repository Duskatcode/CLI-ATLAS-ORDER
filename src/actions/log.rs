use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use super::executor::MoveRecord;
use crate::utils::home_dir;

#[derive(Debug, Serialize, Deserialize)]
pub struct ApplyLog {
    pub timestamp_unix: u64,
    pub moves: Vec<MoveRecord>,
}

fn logs_dir() -> PathBuf {
    home_dir().join(".atlas-order").join("logs")
}

/// Escribe un log JSON con los movimientos aplicados en
/// `~/.atlas-order/logs/<timestamp>.json`. MVP3 (`undo`) leerá este
/// mismo formato para revertir la última ejecución. Devuelve la ruta
/// del archivo escrito.
pub fn write_log(moves: &[MoveRecord]) -> io::Result<PathBuf> {
    write_log_to(&logs_dir(), moves)
}

fn write_log_to(dir: &Path, moves: &[MoveRecord]) -> io::Result<PathBuf> {
    fs::create_dir_all(dir)?;

    let timestamp_unix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();

    let log = ApplyLog {
        timestamp_unix,
        moves: moves.to_vec(),
    };

    let path = dir.join(format!("{timestamp_unix}.json"));
    let json = serde_json::to_string_pretty(&log)?;
    fs::write(&path, json)?;

    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn escribe_y_relee_el_log() {
        let dir = std::env::temp_dir().join(format!("atlas-order-log-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);

        let moves = vec![MoveRecord {
            source: PathBuf::from("/tmp/a.png"),
            destination: PathBuf::from("/tmp/Images/a.png"),
        }];

        let path = write_log_to(&dir, &moves).unwrap();
        assert!(path.exists());

        let contents = fs::read_to_string(&path).unwrap();
        let parsed: ApplyLog = serde_json::from_str(&contents).unwrap();
        assert_eq!(parsed.moves.len(), 1);
        assert_eq!(parsed.moves[0].source, PathBuf::from("/tmp/a.png"));

        fs::remove_dir_all(&dir).unwrap();
    }
}
