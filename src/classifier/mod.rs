mod category;
mod extensions;

pub use category::{is_loose_code, is_protected_directory_name, is_sensitive};
pub use extensions::classify_extension;
