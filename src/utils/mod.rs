use std::path::PathBuf;

/// Devuelve el directorio home del usuario actual.
///
/// # Panics
/// Entra en pánico si el sistema no reporta un `$HOME` válido, lo cual
/// no debería ocurrir en una sesión normal de macOS.
pub fn home_dir() -> PathBuf {
    dirs::home_dir().expect("no se pudo determinar el directorio home del usuario")
}
