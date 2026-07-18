mod category;
mod extensions;

pub use category::{is_loose_code, is_sensitive};
pub use extensions::classify_extension;
