use regex::Regex;
use std::collections::HashSet;
use std::error::Error;
use std::sync::Arc;
use tokio::{
    fs::File,
    io::{AsyncBufReadExt, BufReader},
};

// Modello di un dizionario di parole
#[derive(Debug, Clone, Default)]
pub struct Dictionary {
    pub words: Arc<HashSet<String>>,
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
        self.words = Arc::new(set);

        Ok(())
    }

    /// # count - Ritorna le parole caricate nel dizionario
    ///
    /// # Returns
    /// Il numero di parole nel dizionario.
    pub fn count(&self) -> usize {
        self.words.len()
    }

    /// # find_matches_for_pattern - Trova le parole che corrispondono a un pattern.
    ///
    /// Data una stringa pattern (es. "C_S_"), trova tutte le parole nel dizionario
    /// che hanno la stessa lunghezza e le stesse lettere nelle posizioni specificate.
    /// Il carattere '_' funge da jolly. La ricerca è case-insensitive.
    ///
    /// # Arguments
    /// * `pattern` - Il pattern da cercare (es. "PRO_R_MMA").
    ///
    /// # Returns
    /// Un `Result<Vec<String>, Box<dyn Error>>` con le parole corrispondenti.
    pub async fn find_matches_for_pattern(
        &self,
        pattern: &str,
    ) -> Result<Vec<String>, Box<dyn Error>> {
        // La creazione della Regex è veloce e può rimanere qui.
        let regex_pattern = format!("(?i)^{}$", pattern.replace('_', "."));
        let re = Regex::new(&regex_pattern)?;

        // Cloniamo i dati necessari per spostarli nel thread di blocco.
        // `Regex` è economico da clonare (usa un Arc internamente).
        let words_clone = Arc::clone(&self.words);

        // Eseguiamo il calcolo intensivo (iterazione e filtro) su un thread dedicato.
        let matches = tokio::task::spawn_blocking(move || {
            words_clone
                .iter()
                .filter(|word| re.is_match(word))
                .cloned()
                .collect::<Vec<String>>()
        })
        .await?; // Attendiamo il completamento del task.

        Ok(matches)
    }

    /// # find_matches_with_constraints - Trova parole che corrispondono a un pattern e a vincoli.
    ///
    /// Cerca parole usando una regex semplice e poi filtra i risultati per soddisfare
    /// vincoli aggiuntivi, come la richiesta che lettere in posizioni diverse siano uguali.
    ///
    /// # Arguments
    /// * `base_pattern` - Il pattern regex semplice (es. "C..A").
    /// * `constraints` - Un vettore di gruppi di indici. Per ogni gruppo, tutte le lettere
    ///   nelle posizioni corrispondenti devono essere uguali.
    ///
    /// # Returns
    /// Un `Result<Vec<String>, Box<dyn Error>>` con le parole corrispondenti.
    pub async fn find_matches_with_constraints(
        &self,
        base_pattern: &str,
        constraints: &[Vec<usize>],
    ) -> Result<Vec<String>, Box<dyn Error>> {
        let re = Regex::new(&format!("(?i)^{}$", base_pattern))?;
        let words_arc = Arc::clone(&self.words);
        let constraints_clone = constraints.to_vec();

        let matches = tokio::task::spawn_blocking(move || {
            words_arc
                .iter()
                .filter(|word| {
                    // 1. Filtro veloce con la regex di base
                    if !re.is_match(word) {
                        return false;
                    }

                    // 2. Se ci sono vincoli, controllali
                    if constraints_clone.is_empty() {
                        return true; // Nessun vincolo, la parola è valida
                    }

                    let word_chars: Vec<char> = word.chars().collect();
                    // Controlla ogni gruppo di vincoli
                    constraints_clone.iter().all(|group| {
                        if group.is_empty() {
                            return true;
                        }
                        // Prendi la prima lettera del gruppo come riferimento
                        let first_char = word_chars[group[0]];
                        // Tutte le altre lettere nel gruppo devono essere uguali alla prima
                        group
                            .iter()
                            .skip(1)
                            .all(|&index| word_chars[index] == first_char)
                    })
                })
                .cloned()
                .collect::<Vec<String>>()
        })
        .await?;

        Ok(matches)
    }
}
