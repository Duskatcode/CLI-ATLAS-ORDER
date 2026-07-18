use std::fs::File;
use std::io::{self, BufReader, Read};
use std::path::Path;

use sha2::{Digest, Sha256};

/// Calcula el hash SHA-256 de un archivo, leyendo en streaming para
/// no cargar archivos grandes completos en memoria.
pub fn hash_file(path: &Path) -> io::Result<String> {
    let file = File::open(path)?;
    let mut reader = BufReader::new(file);
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 8192];

    loop {
        let read = reader.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }

    Ok(format!("{:x}", hasher.finalize()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn temp_file(name: &str, contents: &str) -> std::path::PathBuf {
        let path = std::env::temp_dir().join(format!(
            "atlas-order-hash-test-{name}-{}",
            std::process::id()
        ));
        fs::write(&path, contents).unwrap();
        path
    }

    #[test]
    fn mismo_contenido_produce_el_mismo_hash() {
        let a = temp_file("a", "hola mundo");
        let b = temp_file("b", "hola mundo");

        assert_eq!(hash_file(&a).unwrap(), hash_file(&b).unwrap());

        fs::remove_file(&a).unwrap();
        fs::remove_file(&b).unwrap();
    }

    #[test]
    fn contenido_distinto_produce_hash_distinto() {
        let a = temp_file("distinct-a", "hola mundo");
        let b = temp_file("distinct-b", "otro contenido");

        assert_ne!(hash_file(&a).unwrap(), hash_file(&b).unwrap());

        fs::remove_file(&a).unwrap();
        fs::remove_file(&b).unwrap();
    }
}
