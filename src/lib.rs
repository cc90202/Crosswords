#![doc = r#"
Libreria del crate Crosswords

Questo file espone i moduli principali come libreria, così che possano essere
riutilizzati dai benchmark (cargo bench), dai test e da altri binari.
"#]

pub mod constants;
pub mod crossword;
pub mod dictionary;
pub mod rules;
pub mod word;

// Re-export utili per un accesso più comodo nei benchmark e nei client.
pub use crossword::Crossword;
pub use dictionary::Dictionary;
pub use rules::{Rule, Rules};
pub use word::Word;
