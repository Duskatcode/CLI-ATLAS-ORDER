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

/// Nombres de carpeta que suelen ser cachés o directorios de datos de
/// herramientas externas (gestores de paquetes, frameworks de ML,
/// etc.), casi siempre referenciados por ruta absoluta desde fuera de
/// Atlas-Order. Nunca se reorganizan, igual que un proyecto o un
/// archivo sensible.
const PROTECTED_DIRECTORY_NAMES: &[&str] = &[
    "huggingface",
    ".cache",
    "node_modules",
    "models",
    ".ollama",
    ".npm",
    ".cargo",
    ".rustup",
    ".venv",
    "venv",
];

pub fn is_protected_directory_name(name: &str) -> bool {
    PROTECTED_DIRECTORY_NAMES.contains(&name.to_lowercase().as_str())
}

/// Palabras que, dentro de un nombre de carpeta, sugieren contenido
/// personal o de negocio delicado (salud, legal, financiero) aunque
/// ningún archivo individual dispare `is_sensitive`. No cambia el
/// comportamiento (la carpeta ya no se movía, por no ser proyecto):
/// solo hace que el motivo mostrado sea más específico que un genérico
/// "requiere revisión manual".
const SENSITIVE_NAME_KEYWORDS: &[&str] = &[
    "dental",
    "medico",
    "médico",
    "medica",
    "médica",
    "clinica",
    "clínica",
    "salud",
    "legal",
    "tax",
    "impuestos",
    "financiero",
    "financiera",
    "contable",
    "contabilidad",
    "nomina",
    "nómina",
    "confidencial",
];

/// Si `name` contiene alguna palabra clave sensible, devuelve cuál.
pub fn sensitive_keyword_in_name(name: &str) -> Option<&'static str> {
    let lower = name.to_lowercase();
    SENSITIVE_NAME_KEYWORDS
        .iter()
        .find(|keyword| lower.contains(*keyword))
        .copied()
}

/// Reconoce nombres de respaldo (p. ej. `backup-day-zero-2026-06-11`,
/// `.git.backup-20260420-200036`, `config_backup`), tanto de archivos
/// como de carpetas. Un backup nunca debe reorganizarse, renombrarse
/// ni moverse de forma casual: es, por definición, la copia que
/// existe para el caso en que algo más ya salió mal.
pub fn is_backup_name(name: &str) -> bool {
    let lower = name.to_lowercase();
    lower.starts_with("backup-")
        || lower.starts_with("backup_")
        || lower.contains("_backup")
        || lower.contains(".backup-")
        || lower.contains(".backup.")
        || lower.ends_with(".backup")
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

    #[test]
    fn detecta_carpetas_protegidas_conocidas() {
        assert!(is_protected_directory_name("huggingface"));
        assert!(is_protected_directory_name("HuggingFace"));
        assert!(is_protected_directory_name("node_modules"));
        assert!(is_protected_directory_name(".cache"));
        assert!(!is_protected_directory_name("vacaciones"));
    }

    #[test]
    fn detecta_palabra_clave_sensible_en_nombre_de_carpeta() {
        assert_eq!(
            sensitive_keyword_in_name("Documentos Mdental"),
            Some("dental")
        );
        assert_eq!(
            sensitive_keyword_in_name("Carpeta Legal 2026"),
            Some("legal")
        );
        assert_eq!(sensitive_keyword_in_name("Fotos de vacaciones"), None);
    }

    #[test]
    fn detecta_nombres_de_backup() {
        assert!(is_backup_name("backup-day-zero-2026-06-11"));
        assert!(is_backup_name(".git.backup-20260420-200036"));
        assert!(is_backup_name("config_backup"));
        assert!(is_backup_name("database.backup"));
        assert!(!is_backup_name("vacaciones"));
    }
}
