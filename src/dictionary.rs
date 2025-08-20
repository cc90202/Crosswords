use std::collections::HashSet;
use std::error::Error;
use tokio::{
    fs::File,
    io::{AsyncBufReadExt, BufReader},
};

// Modello di un dizionario di parole
#[derive(Debug, Clone, Default)]
pub struct Dictionary {
    words: HashSet<String>,
}

impl Dictionary {
    /// # load_from_file - Carica le parole da un file txt
    ///
    /// # Arguments
    /// * `file_path` - Il percorso del file da cui caricare le parole.
    ///
    /// # Returns
    /// Un `Result` che indica se l'operazione è riuscita o meno.
    pub async fn load_from_file(&mut self, file_path: &str) -> Result<(), Box<dyn Error>> {
        let file = File::open(file_path).await?;
        let mut reader = BufReader::new(file).lines();
        let mut set = HashSet::new();
        while let Some(line) = reader.next_line().await? {
            let w = line.trim();
            if !w.is_empty() {
                set.insert(w.to_string());
            }
        }
        self.words = set;

        Ok(())
    }

    /// # count - Ritorna le parole caricate nel dizionario
    ///
    /// # Returns
    /// Il numero di parole nel dizionario.
    pub fn count(&self) -> usize {
        self.words.len()
    }
}
