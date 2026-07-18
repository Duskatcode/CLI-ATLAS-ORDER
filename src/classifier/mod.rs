mod category;
mod extensions;

pub use category::{
    is_backup_name, is_loose_code, is_protected_directory_name, is_sensitive,
    sensitive_keyword_in_name,
};
pub use extensions::classify_extension;
