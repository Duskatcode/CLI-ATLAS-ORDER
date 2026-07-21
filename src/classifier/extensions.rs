use crate::types::Categoria;

/// Devuelve la categoría asociada a una extensión de archivo, o `None`
/// si la extensión no está reconocida (el llamador debe tratarla como
/// `Categoria::Review`).
pub fn classify_extension(extension: &str) -> Option<Categoria> {
    match extension.to_lowercase().as_str() {
        "jpg" | "jpeg" | "png" | "gif" | "webp" | "bmp" | "tiff" | "heic" | "heif" | "svg"
        | "ai" | "psd" | "raw" | "cr2" | "nef" => Some(Categoria::Images),

        "mp4" | "mov" | "m4v" | "avi" | "mkv" | "flv" | "webm" | "mpeg" | "mpg" => {
            Some(Categoria::Videos)
        }

        // Nota: ".key" (Keynote) NO está aquí a propósito, aunque es
        // una extensión de documento válida: `is_sensitive` (ver
        // classifier/category.rs) trata ".key" como clave privada y
        // se evalúa antes que esta función en el planner, así que
        // cualquier archivo ".key" siempre termina en Sensitive de
        // todas formas — incluirlo aquí sería código muerto.
        "pdf" | "txt" | "rtf" | "csv" | "docx" | "doc" | "xlsx" | "xls" | "pptx" | "ppt"
        | "pages" | "numbers" | "epub" | "mobi" | "md" => Some(Categoria::Documents),

        "mp3" | "wav" | "m4a" | "aac" | "flac" | "ogg" | "wma" | "aif" | "aiff" => {
            Some(Categoria::Audio)
        }

        "zip" | "rar" | "7z" | "tar" | "gz" | "bz2" => Some(Categoria::Archives),

        "dmg" | "pkg" | "iso" => Some(Categoria::Installers),

        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reconoce_extensiones_conocidas() {
        assert_eq!(classify_extension("PNG"), Some(Categoria::Images));
        assert_eq!(classify_extension("mp4"), Some(Categoria::Videos));
        assert_eq!(classify_extension("pdf"), Some(Categoria::Documents));
        assert_eq!(classify_extension("mp3"), Some(Categoria::Audio));
        assert_eq!(classify_extension("zip"), Some(Categoria::Archives));
        assert_eq!(classify_extension("dmg"), Some(Categoria::Installers));
    }

    #[test]
    fn extension_desconocida_devuelve_none() {
        assert_eq!(classify_extension("xyz123"), None);
    }
}
