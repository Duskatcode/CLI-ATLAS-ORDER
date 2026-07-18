/// Nombres de archivo sensibles que nunca deben moverse, solo reportarse.
const SENSITIVE_NAMES: &[&str] = &["credentials.json", "token.json", "id_rsa", "id_ed25519"];

/// Extensiones que marcan un archivo como sensible independientemente
/// del nombre (p. ej. claves y certificados).
const SENSITIVE_EXTENSIONS: &[&str] = &["env", "pem", "key", "p12"];

/// Extensiones de código fuente. Un archivo suelto con una de estas
/// extensiones en la raíz de una carpeta fuente nunca se mueve
/// automáticamente a su categoría "natural": va a Review.
const CODE_EXTENSIONS: &[&str] = &[
    "rs", "ts", "tsx", "js", "jsx", "py", "rb", "go", "swift", "java", "kt", "c", "cpp", "h",
    "hpp", "php", "sh", "bash",
];

pub fn is_sensitive(filename: &str) -> bool {
    let lower = filename.to_lowercase();

    if SENSITIVE_NAMES.contains(&lower.as_str()) {
        return true;
    }

    // ".env" y variantes como ".env.local" no tienen "extension()" util
    // porque empiezan con punto; se detectan por prefijo.
    if lower == ".env" || lower.starts_with(".env.") {
        return true;
    }

    match lower.rsplit_once('.') {
        Some((_, ext)) => SENSITIVE_EXTENSIONS.contains(&ext),
        None => false,
    }
}

pub fn is_loose_code(filename: &str) -> bool {
    let lower = filename.to_lowercase();
    match lower.rsplit_once('.') {
        Some((_, ext)) => CODE_EXTENSIONS.contains(&ext),
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detecta_archivos_sensibles_por_nombre() {
        assert!(is_sensitive("credentials.json"));
        assert!(is_sensitive("id_rsa"));
        assert!(is_sensitive(".env"));
        assert!(is_sensitive(".env.local"));
    }

    #[test]
    fn detecta_archivos_sensibles_por_extension() {
        assert!(is_sensitive("server.pem"));
        assert!(is_sensitive("cert.p12"));
        assert!(is_sensitive("secret.key"));
    }

    #[test]
    fn archivo_normal_no_es_sensible() {
        assert!(!is_sensitive("foto.png"));
    }

    #[test]
    fn detecta_codigo_suelto() {
        assert!(is_loose_code("main.rs"));
        assert!(is_loose_code("index.ts"));
        assert!(is_loose_code("app.py"));
        assert!(is_loose_code("script.sh"));
        assert!(!is_loose_code("foto.png"));
    }
}
