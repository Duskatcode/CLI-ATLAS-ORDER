mod detector;
mod technology;

pub use detector::{is_note_vault, is_project};
pub use technology::{detect_technology, Technology, ALL_TECHNOLOGIES};
