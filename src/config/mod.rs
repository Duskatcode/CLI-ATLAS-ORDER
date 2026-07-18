use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::utils::home_dir;

/// Plantilla escrita la primera vez que se genera `config.toml`, para
/// que el usuario vea ejemplos comentados en vez de un archivo vacío.
const DEFAULT_CONFIG_TEMPLATE: &str = r#"# Configuración de Atlas-Order.

# Carpetas fuente. Rutas relativas se resuelven contra $HOME; también
# se acepta una ruta absoluta.
sources = ["Downloads", "Desktop", "Documents"]

# Nombres de archivo/carpeta a excluir por completo del plan. Admite
# un "*" simple al inicio o al final como comodín (p. ej. "*.tmp" o
# "cache_*"). Sin comodín, se compara el nombre exacto.
exclusions = []
"#;

/// Configuración de Atlas-Order. Cualquier campo ausente en el TOML
/// usa su valor por defecto: el usuario nunca está obligado a tener
/// un archivo de configuración para que la herramienta funcione.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct AtlasConfig {
    pub sources: Vec<String>,
    pub exclusions: Vec<String>,
}

impl Default for AtlasConfig {
    fn default() -> Self {
        Self {
            sources: vec!["Downloads".into(), "Desktop".into(), "Documents".into()],
            exclusions: Vec::new(),
        }
    }
}

fn config_dir() -> PathBuf {
    home_dir().join(".atlas-order")
}

pub fn config_path() -> PathBuf {
    config_dir().join("config.toml")
}

/// Carga la configuración desde `~/.atlas-order/config.toml`. Si el
/// archivo no existe, o no se puede leer o interpretar, se usan los
/// valores por defecto: un error de configuración nunca debe impedir
/// que Atlas-Order funcione.
pub fn load_config() -> AtlasConfig {
    load_config_from(&config_path())
}

fn load_config_from(path: &Path) -> AtlasConfig {
    let Ok(contents) = fs::read_to_string(path) else {
        return AtlasConfig::default();
    };

    match toml::from_str(&contents) {
        Ok(config) => config,
        Err(err) => {
            eprintln!(
                "Aviso: no se pudo interpretar {}: {err}. Usando configuración por defecto.",
                path.display()
            );
            AtlasConfig::default()
        }
    }
}

/// Escribe la plantilla de configuración por defecto en `path`, sin
/// sobrescribir nunca un archivo ya existente.
pub fn write_default_config_if_missing(path: &Path) -> io::Result<bool> {
    if path.exists() {
        return Ok(false);
    }

    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }

    fs::write(path, DEFAULT_CONFIG_TEMPLATE)?;
    Ok(true)
}

/// Resuelve las rutas fuente de la configuración contra `$HOME`
/// (salvo que una ruta ya sea absoluta).
pub fn resolve_sources(config: &AtlasConfig) -> Vec<PathBuf> {
    let home = home_dir();
    config
        .sources
        .iter()
        .map(|source| {
            let path = PathBuf::from(source);
            if path.is_absolute() {
                path
            } else {
                home.join(path)
            }
        })
        .collect()
}

/// Determina si `filename` coincide con algún patrón de `exclusions`.
/// Comparación exacta, o comodín simple `*` al inicio/final del
/// patrón (sin soporte de glob completo: es intencionalmente simple).
pub fn is_excluded(config: &AtlasConfig, filename: &str) -> bool {
    config
        .exclusions
        .iter()
        .any(|pattern| matches_pattern(pattern, filename))
}

fn matches_pattern(pattern: &str, filename: &str) -> bool {
    if let Some(suffix) = pattern.strip_prefix('*') {
        filename.ends_with(suffix)
    } else if let Some(prefix) = pattern.strip_suffix('*') {
        filename.starts_with(prefix)
    } else {
        filename == pattern
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn temp_path(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "atlas-order-config-test-{name}-{}",
            std::process::id()
        ))
    }

    #[test]
    fn archivo_inexistente_usa_valores_por_defecto() {
        let config = load_config_from(&temp_path("missing"));
        assert_eq!(config, AtlasConfig::default());
    }

    #[test]
    fn toml_invalido_cae_a_valores_por_defecto() {
        let path = temp_path("invalid");
        fs::write(&path, "esto no es toml válido [[[").unwrap();

        let config = load_config_from(&path);
        assert_eq!(config, AtlasConfig::default());

        fs::remove_file(&path).unwrap();
    }

    #[test]
    fn toml_valido_sobreescribe_solo_lo_declarado() {
        let path = temp_path("partial");
        fs::write(&path, "exclusions = [\"*.tmp\"]").unwrap();

        let config = load_config_from(&path);
        assert_eq!(config.sources, AtlasConfig::default().sources);
        assert_eq!(config.exclusions, vec!["*.tmp".to_string()]);

        fs::remove_file(&path).unwrap();
    }

    #[test]
    fn resuelve_rutas_relativas_contra_home_y_deja_absolutas_intactas() {
        let config = AtlasConfig {
            sources: vec!["Downloads".to_string(), "/tmp/otra".to_string()],
            exclusions: Vec::new(),
        };

        let resolved = resolve_sources(&config);

        assert_eq!(resolved[0], home_dir().join("Downloads"));
        assert_eq!(resolved[1], PathBuf::from("/tmp/otra"));
    }

    #[test]
    fn exclusiones_soportan_comodin_simple() {
        let config = AtlasConfig {
            sources: Vec::new(),
            exclusions: vec![
                "*.tmp".to_string(),
                "cache_*".to_string(),
                "exacto.txt".to_string(),
            ],
        };

        assert!(is_excluded(&config, "algo.tmp"));
        assert!(is_excluded(&config, "cache_viejo"));
        assert!(is_excluded(&config, "exacto.txt"));
        assert!(!is_excluded(&config, "foto.png"));
    }

    #[test]
    fn no_sobrescribe_config_existente() {
        let path = temp_path("existing");
        fs::write(&path, "sources = []").unwrap();

        let created = write_default_config_if_missing(&path).unwrap();

        assert!(!created);
        assert_eq!(fs::read_to_string(&path).unwrap(), "sources = []");

        fs::remove_file(&path).unwrap();
    }
}
