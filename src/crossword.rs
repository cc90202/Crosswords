use crate::constants::CROSSWORDS_MAX_ROW;
use crate::constants::CROSSWORDS_MIN_ROW;
use crate::dictionary::Dictionary;
use crate::word::Direction;
use crate::word::Word;
use dialoguer::Input;
use dialoguer::console::Style;
use dialoguer::theme::ColorfulTheme;
use im::hashmap;
use im::hashset;
use im::{HashMap, HashSet};
use rayon::prelude::*;
use std::error::Error;
use std::fmt;
use std::rc::Rc;
use std::str::FromStr;
use tokio::fs::read_to_string;
use tracing::info;

#[cfg(debug_assertions)]
use colored::Colorize;

/// Struttura che rappresenta una cella del cruciverba
#[derive(Debug, Clone, Default, Hash, PartialEq, Eq)]
pub struct CrosswordCell {
    pub letter: Option<char>, // La lettera inserita, se presente
    pub number: Option<u8>,   // Il numero della cella, se presente, potrebbe esser vuota
}

impl CrosswordCell {
    /// Crea una nuova cella di cruciverba con lettera e numero opzionali
    ///
    /// # Arguments
    /// * `letter` - Un carattere opzionale che rappresenta la lettera della cella, se presente.
    /// * `number` - Un numero opzionale che rappresenta il numero della cella se presente.
    ///
    /// # Returns
    /// Un'istanza di `CrosswordCell` con i campi `letter` e `number` impostati
    /// ai valori forniti.
    fn new(letter: Option<char>, number: Option<u8>) -> Self {
        CrosswordCell { letter, number }
    }
}

impl fmt::Display for CrosswordCell {
    /// Formatta la cella per la visualizzazione
    ///
    /// # Arguments
    /// * `f` - Un formatter per scrivere l'output.
    ///
    /// # Returns
    /// Un `fmt::Result` che indica se la formattazione è riuscita o meno.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        use colored::Colorize;

        let out = match (self.letter, self.number) {
            (None, None) => "   ".to_string(),
            (None, Some(n)) if n < 10 => format!(" {n} "),
            (None, Some(n)) => format!("{n:02} "), // due cifre + spazio
            (Some(l), None) => format!("{l}  "),   // lettera + '_' + '_'
            (Some(l), Some(n)) if n < 10 => format!("{l}{n} "),
            (Some(l), Some(n)) => format!("{l}{n:02}"), // occupa tutte e 3 le posizioni
        };

        // Garantisce lunghezza esatta 3 (se stringhe alternative cambiano)
        let mut chars = out.chars();
        let a = chars.next().unwrap_or(' ');
        let b = chars.next().unwrap_or(' ');
        let c = chars.next().unwrap_or(' ');
        // Color only the letter (first char) if present
        if self.letter.is_some() {
            write!(f, "{}{}{}", a.to_string().green(), b, c)
        } else {
            write!(f, "{a}{b}{c}")
        }
    }
}

/// Struttura per rappresentare un carattere opzionale
#[derive(Debug, Clone, Copy)]
struct OptionalChar(pub Option<char>);

impl FromStr for OptionalChar {
    type Err = &'static str;
    /// Converte una stringa in un OptionalChar
    ///
    /// # Arguments
    /// * `s` - Una stringa che rappresenta un carattere opzionale.
    ///
    /// # Returns
    /// Un `Result` che contiene un `OptionalChar` se la conversione ha successo
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let s = s.trim();
        if s.is_empty() {
            Ok(OptionalChar(None))
        } else if s.chars().count() == 1 {
            // Converte in maiuscolo il primo carattere
            let c = s.chars().next().unwrap().to_ascii_uppercase();
            Ok(OptionalChar(Some(c)))
        } else {
            Err("Inserisci un solo carattere")
        }
    }
}

// Implementazione necessaria per dialoguer (richiesto da interact_text)
impl fmt::Display for OptionalChar {
    /// Formatta l'OptionalChar per la visualizzazione
    ///
    /// # Arguments
    /// * `f` - Un formatter per scrivere l'output.
    ///
    /// # Returns
    /// Un `fmt::Result` che indica se la formattazione è riuscita o meno.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(c) = self.0 {
            write!(f, "{c}")
        } else {
            Ok(())
        }
    }
}

/// Chiede all'utente di inserire una dimensione per il cruciverba
///
/// # Arguments
/// * `label` - Una stringa che rappresenta l'etichetta della dimensione
/// * `theme` - Un tema per il dialogo, usato per personalizzare l
///
/// # Returns
/// Un `Result` che contiene la dimensione inserita come `usize` se l'input è valido,
/// altrimenti una `String` con un messaggio di errore.
pub fn ask_dimension(label: &str, theme: &ColorfulTheme) -> Result<usize, String> {
    let prompt = format!("{label} ({CROSSWORDS_MIN_ROW} - {CROSSWORDS_MAX_ROW})?");
    let raw: String = Input::with_theme(theme)
        .with_prompt(prompt)
        .validate_with(|s: &String| {
            s.parse::<usize>()
                .map_err(|_| "Deve essere un numero intero positivo")
                .and_then(|n| {
                    if (CROSSWORDS_MIN_ROW..=CROSSWORDS_MAX_ROW).contains(&n) {
                        Ok(())
                    } else {
                        Err("Fuori intervallo")
                    }
                })
        })
        .interact_text()
        .map_err(|e| e.to_string())?;

    raw.parse::<usize>()
        .map_err(|e: std::num::ParseIntError| e.to_string())
}

/// Struttura che rappresenta un cruciverba
/// Questa struttura contiene le dimensioni del cruciverba,
/// la griglia di celle e le lettere fornite inizialmente.
/// Le dimensioni sono limitate tra `CROSSWORDS_MIN_ROW`
/// e `CROSSWORDS_MAX_ROW`.
#[derive(Debug, Clone, Default)]
pub struct Crossword {
    rows: usize,
    cols: usize,
    grid: Vec<Vec<CrosswordCell>>,
    words: Vec<Vec<CrosswordCell>>,
    provided_letters: Vec<(u8, char)>, // Numeri e lettere fornite inizialmente
    no_clear: bool,
}

// Sposta questi alias dopo gli import, prima della definizione delle struct
type HashMapLettersSet = HashMap<usize, Vec<u8>>;
type HashMapFoundWords<'a> = HashMap<usize, Rc<Vec<&'a str>>>;

impl fmt::Display for Crossword {
    /// Formatta il cruciverba per la visualizzazione
    ///
    /// # Arguments
    /// * `f` - Un formatter per scrivere l'output.
    ///
    /// # Returns
    /// Un `fmt::Result` che indica se la formattazione è riuscita o meno.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.rows == 0 || self.cols == 0 {
            return writeln!(f, "(vuoto)");
        }

        // Larghezza riga separatrice: per ogni cella 4 char (3 + '|') più '|' iniziale
        let sep_len = 1 + self.cols * 4;
        writeln!(f, "{}", "-".repeat(sep_len))?;
        for row in &self.grid {
            write!(f, "|")?;
            for cell in row {
                write!(f, "{cell}|")?; // cella (3) + separatore
            }
            writeln!(f)?;
        }
        writeln!(f, "{}", "-".repeat(sep_len))
    }
}

impl Crossword {
    /// Imposta il numero di righe del cruciverba
    ///
    /// # Arguments
    /// * `rows` - Il numero di righe da impostare
    ///
    /// # Returns
    /// Un `Result` che indica se l'operazione è riuscita o meno.
    /// Se il numero di righe è fuori intervallo, restituisce un errore.
    pub fn set_rows(&mut self, rows: usize) -> Result<(), Box<dyn Error>> {
        if !(CROSSWORDS_MIN_ROW..=CROSSWORDS_MAX_ROW).contains(&rows) {
            return Err(format!(
                "Il numero di righe deve essere tra {CROSSWORDS_MIN_ROW} e {CROSSWORDS_MAX_ROW}"
            )
            .into());
        }
        self.rows = rows;
        Ok(())
    }

    /// Getter per la griglia del cruciverba
    ///
    /// # Returns
    /// Un riferimento alla griglia del cruciverba, che è una matrice di `CrosswordCell`.
    pub fn get_grid(&self) -> &Vec<Vec<CrosswordCell>> {
        &self.grid
    }

    /// Imposta il numero di colonne del cruciverba
    ///
    /// # Arguments
    /// * `cols` - Il numero di colonne da impostare
    ///
    /// # Returns
    /// Un `Result` che indica se l'operazione è riuscita o meno.
    /// Se il numero di colonne è fuori intervallo, restituisce un errore.
    pub fn set_cols(&mut self, cols: usize) -> Result<(), Box<dyn Error>> {
        if !(CROSSWORDS_MIN_ROW..=CROSSWORDS_MAX_ROW).contains(&cols) {
            return Err(format!(
                "Il numero di colonne deve essere tra {CROSSWORDS_MIN_ROW} e {CROSSWORDS_MAX_ROW}"
            )
            .into());
        }
        self.cols = cols;
        Ok(())
    }

    /// Setter per la griglia del cruciverba
    ///
    /// # Arguments
    /// * `grid` - Un riferimento a una matrice di `CrosswordCell` da impostare come griglia del cruciverba.
    pub fn set_grid(&mut self, grid: &[Vec<CrosswordCell>]) {
        _ = std::mem::replace(&mut self.grid, grid.to_vec());
    }

    /// Popola la griglia del cruciverba
    /// Questa funzione chiede all'utente di inserire i numeri e le lettere per
    /// ogni cella del cruciverba, creando una griglia di celle.
    ///
    /// # Returns
    /// Un `Result` che indica se l'operazione è riuscita o meno.
    pub fn populate_grid(&mut self) -> Result<(), Box<dyn Error>> {
        // Inizializza la griglia con celle vuote
        self.grid = vec![vec![CrosswordCell::default(); self.cols]; self.rows];

        // Popola la griglia.
        for (row, row_vec) in self.grid.iter_mut().enumerate() {
            for (col, cell) in row_vec.iter_mut().enumerate() {
                // Alterna colori basandosi sulla posizione
                let color = if (row + col).is_multiple_of(2) {
                    46
                } else {
                    196
                }; // Verde/Rosso

                // Crea un tema personalizzato con il colore per questa cella
                let cell_theme = ColorfulTheme {
                    prompt_style: Style::new().for_stderr().color256(color),
                    prompt_prefix: Style::new().apply_to(format!("📍 [{row},{col}] ")),
                    ..ColorfulTheme::default()
                };

                let number_input: String = Input::<String>::with_theme(&cell_theme)
                    .with_prompt(format!(
                        "Inserisci il numero della cella ({row}, {col}) (premi invio per cella vuota)"
                    ))
                    .allow_empty(true)
                    .validate_with(|s: &String| {
                        let t = s.trim();
                        if t.is_empty() {
                            return Ok(());
                        }
                        match t.parse::<u8>() {
                            Ok(n) if n > 0 => Ok(()),
                            Ok(_) => Err("Il numero deve essere > 0"),
                            Err(_) => Err("Inserisci solo cifre"),
                        }
                    })
                    .interact_text()?;

                let number: Option<u8> = if number_input.is_empty() {
                    None
                } else {
                    Some(number_input.parse()?)
                };

                // Se non c'è numero, assegna cella vuota e continua
                if number.is_none() {
                    *cell = CrosswordCell::new(None, None);
                    continue;
                }

                // Solo se c'è un numero, chiedi la lettera
                let OptionalChar(letter) = Input::<OptionalChar>::with_theme(&cell_theme)
                    .with_prompt(format!(
                        "Inserisci la lettera della cella ({row}, {col}) (invio per nessuna)"
                    ))
                    .allow_empty(true)
                    .interact_text()?; // Restituisce OptionalChar

                *cell = CrosswordCell::new(letter, number);
            }
        }
        Ok(())
    }

    /// Popola il cruciverba da un file
    ///
    /// # Arguments
    /// * `file_path` - Il percorso del file da cui caricare lo schema del cruciverba.
    ///
    /// # Returns
    /// Un `Result` che indica se l'operazione è riuscita o meno.
    pub async fn populate_from_file(&mut self, file_path: &str) -> Result<(), Box<dyn Error>> {
        let content = read_to_string(file_path).await?;
        let mut rows_vec: Vec<Vec<CrosswordCell>> = Vec::new();
        let mut expected_cols: Option<usize> = None;

        for (line_idx, line) in content.lines().enumerate() {
            let mut cells_row: Vec<CrosswordCell> = Vec::new();

            // Split per virgola; eliminiamo eventuale token vuoto finale (trailing comma)
            for raw_tok in line.split(',') {
                let tok = raw_tok.trim();
                if tok.is_empty() {
                    continue; // ignora token vuoto (virgola finale)
                }

                let lower = tok.to_ascii_lowercase();
                if lower == "vuoto" || lower == "nero" {
                    cells_row.push(CrosswordCell::new(None, None));
                    continue;
                }

                // Parsing numero + eventuale lettera
                // Formati validi: 12 / 12A
                let mut digits = String::new();
                let mut chars = tok.chars();
                while let Some(ch) = chars.next() {
                    if ch.is_ascii_digit() {
                        digits.push(ch);
                    } else {
                        // Primo non-digit: deve essere l'unica lettera residua
                        let letter = ch;
                        let rest: String = chars.collect();
                        if !rest.is_empty() {
                            return Err(format!(
                                "Token '{}' (riga {}) ha più di una lettera",
                                tok,
                                line_idx + 1
                            )
                            .into());
                        }
                        if digits.is_empty() {
                            return Err(format!(
                                "Token '{}' (riga {}) manca la parte numerica",
                                tok,
                                line_idx + 1
                            )
                            .into());
                        }
                        let number: u8 = digits.parse().map_err(|_| {
                            format!("Numero fuori range in '{}' (riga {})", tok, line_idx + 1)
                        })?;
                        cells_row.push(CrosswordCell::new(
                            Some(letter.to_ascii_uppercase()),
                            Some(number),
                        ));
                        digits.clear();
                        break;
                    }
                }

                // Solo numero senza lettera
                if !digits.is_empty() {
                    let number: u8 = digits.parse().map_err(|_| {
                        format!("Numero fuori range in '{}' (riga {})", tok, line_idx + 1)
                    })?;
                    cells_row.push(CrosswordCell::new(None, Some(number)));
                }
            }

            if cells_row.is_empty() {
                continue; // Riga vuota (es: newline finale)
            }

            if let Some(cols) = expected_cols {
                if cols != cells_row.len() {
                    return Err(format!(
                        "Numero colonne incoerente alla riga {}: attese {}, trovate {}",
                        line_idx + 1,
                        cols,
                        cells_row.len()
                    )
                    .into());
                }
            } else {
                expected_cols = Some(cells_row.len());
            }

            rows_vec.push(cells_row);
        }

        if rows_vec.is_empty() {
            return Err("File vuoto o senza righe valide".into());
        }

        self.rows = rows_vec.len();
        self.cols = expected_cols.unwrap();
        self.grid = rows_vec;

        Ok(())
    }

    /// Riempie il numero con la lettera corrispondente
    ///
    /// # Arguments
    /// * `number` - Il numero chiave.
    /// * `letter` - La lettera da inserire nel numero.
    ///
    /// # Returns
    /// Un `Result` che indica se l'operazione è riuscita o meno.
    fn fill_number_with_letter(&mut self, number: u8, letter: char) -> Result<(), Box<dyn Error>> {
        let uppercase = letter.to_ascii_uppercase();
        self.grid
            .iter_mut()
            .flat_map(|row| row.iter_mut())
            .filter(|cell| cell.number == Some(number))
            .for_each(|cell| cell.letter = Some(uppercase));
        Ok(())
    }

    /// Ottiene le celle associate a una parola
    /// Questa funzione prende una `Word` e restituisce
    /// un `Vec` di riferimenti alle celle
    ///
    /// # Arguments
    /// * `word` - Un riferimento alla `Word` di cui ottenere le celle.
    ///
    /// # Returns
    /// Un `Vec` di riferimenti a `CrosswordCell` che rappresentano le celle della parola.
    fn get_cells_from_word(&self, word: &Word) -> Vec<&CrosswordCell> {
        word.cells.iter().map(|&(r, c)| &self.grid[r][c]).collect()
    }

    /// Crea il dizionario zip tra cells.number e word.chars()
    /// es: [(1, 'A'), (2, 'B'), (3, 'C')]
    /// La lunghezza della parola deve essere uguale al numerodelle celle.
    ///
    /// # Arguments
    /// * `cells` - Un slice di riferimenti a `CrosswordCell`.
    /// * `word` - La parola da cui creare il dizionario.
    ///
    /// # Returns
    /// Un `Result` che contiene un `HashMap` con la mappatura tra numero e carattere
    fn join(
        &self,
        cells: &[&CrosswordCell],
        word: &str,
    ) -> Result<HashMap<u8, char>, Box<dyn Error>> {
        if cells.len() != word.len() {
            return Err(
                "La lunghezza della parola deve essere uguale alla lunghezza delle celle".into(),
            );
        }
        // La lunghezza della parola deve essere uguale alla lunghezza delle celle
        let zip: HashMap<u8, char> = cells
            .iter()
            .map(|cell| cell.number.expect("Cella senza numero"))
            .zip(word.chars())
            .collect();

        Ok(zip)
    }

    /// Riempi le celle con le lettere fornite
    /// Operazione che viene fatta inizialmente per fare un primo popolamento dello schema
    ///
    /// # Returns
    /// Un `Result` che indica se l'operazione è riuscita o meno.
    fn fill_with_provided_letters(&mut self) -> Result<(), Box<dyn Error>> {
        // Evita duplicati se richiamata più volte
        self.provided_letters.clear();

        // Cerco le lettere e il numero dentro lo schema inizialmente fornite.
        for row in &self.grid {
            for cell in row {
                if let (Some(letter), Some(number)) = (cell.letter, cell.number) {
                    self.provided_letters.push((number, letter))
                }
            }
        }

        // riempio le celle con le lettere fornite
        let provided = std::mem::take(&mut self.provided_letters);

        for (number, letter) in &provided {
            self.fill_number_with_letter(*number, *letter)?;
        }

        self.provided_letters = provided.clone(); // clone di pochissimi elementi
        Ok(())
    }

    /// Aggiunge una lettera a quelle già fornite inizialmente
    ///
    /// # Arguments
    /// * `cells` - il numero della cella a cui far corrispondere la lettera.
    /// * `letter` - la lettera da aggiungere.
    pub fn set_cell_and_letter(&mut self, cell: u8, letter: char) -> Result<(), Box<dyn Error>> {
        // riempio le celle con le lettere fornite
        let mut provided = std::mem::take(&mut self.provided_letters);
        provided.push((cell, letter.to_ascii_uppercase()));

        for (number, letter) in &provided {
            self.fill_number_with_letter(*number, *letter)?;
        }

        self.provided_letters = provided.clone(); // clone di pochissimi elementi
        self.no_clear = true;
        Ok(())
    }

    /// Verifica se una cella è un vuota (senza lettera e numero)
    ///
    /// # Arguments
    /// * `cell` - Un riferimento alla cella da verificare.
    ///
    /// # Returns
    /// `true` se la cella è vuota (senza lettera e numero), `false` altrimenti.
    fn is_block(cell: &CrosswordCell) -> bool {
        cell.letter.is_none() && cell.number.is_none()
    }

    /// Estrae le parole orizzontali e verticali dal cruciverba
    /// Questa funzione cerca parole orizzontali e verticali nella griglia del cruciverba.
    /// Le parole sono definite come sequenze di celle non vuote (senza blocchi)
    /// con una lunghezza minima di 2 caratteri per le parole orizzontali
    /// e di 3 caratteri per le parole verticali.
    ///
    /// # Returns
    /// Un `Vec` di `Word` che rappresentano le parole trovate nel cruciverba.
    /// Ogni `Word` contiene la direzione (orizzontale o verticale)
    /// e le coordinate delle celle che compongono la parola.
    fn extract_words(&self) -> Vec<Word> {
        const MIN_WORD_LENGTH: usize = 2;
        let mut words = Vec::with_capacity(self.rows + self.cols);

        if self.rows == 0 || self.cols == 0 {
            return words;
        }

        // Orizzontali
        for (r, row) in self.grid.iter().enumerate() {
            let mut col = 0;
            while col < self.cols {
                // Trova inizio sequenza non-block
                let start = (col..self.cols)
                    .find(|&c| !Self::is_block(&row[c]))
                    .unwrap_or(self.cols);

                if start == self.cols {
                    break;
                }

                // Trova fine sequenza
                let end = (start..self.cols)
                    .find(|&c| Self::is_block(&row[c]))
                    .unwrap_or(self.cols);

                let len = end - start;
                if len >= MIN_WORD_LENGTH {
                    words.push(Word {
                        direction: Direction::Horizontal,
                        cells: (start..end).map(|c| (r, c)).collect(),
                    });
                }
                col = end;
            }
        }

        // Verticali
        for c in 0..self.cols {
            let mut row = 0;
            while row < self.rows {
                // Trova inizio sequenza non-block
                let start = (row..self.rows)
                    .find(|&r| !Self::is_block(&self.grid[r][c]))
                    .unwrap_or(self.rows);

                if start == self.rows {
                    break;
                }

                // Trova fine sequenza
                let end = (start..self.rows)
                    .find(|&r| Self::is_block(&self.grid[r][c]))
                    .unwrap_or(self.rows);

                let len = end - start;
                if len >= MIN_WORD_LENGTH {
                    words.push(Word {
                        direction: Direction::Vertical,
                        cells: (start..end).map(|r| (r, c)).collect(),
                    });
                }
                row = end;
            }
        }

        words
    }

    /// Converte le parole estratte in CrosswordCells con le loro coordinate e valore e
    /// le assegna a self.words.
    ///
    /// # Arguments
    /// * `words` - Un slice di `Word` da convertire.
    fn convert_to_crossword_cells(&mut self, words: &[Word]) {
        self.words = words
            .iter()
            .map(|word| {
                word.cells
                    .iter()
                    .map(|&(r, c)| self.grid[r][c].clone())
                    .collect::<Vec<CrosswordCell>>()
            })
            .collect();
    }

    /// Risolve con map e riduzioni il cruciverba.
    ///
    /// # Args
    /// * `dictionary` - Un riferimento a un dizionario di parole.
    ///
    /// # Returns
    /// * `Result<(), Box<dyn Error>>` - Un risultato che indica se il cruciverba è stato risolto correttamente.
    pub fn solve(&mut self, dictionary: &Dictionary) -> Result<(), Box<dyn Error>> {
        if !self.no_clear {
            self.fill_with_provided_letters()?;
            info!("Provided letters");
        }

        let words = self.extract_words();
        info!("Words: {}", words.len());

        self.convert_to_crossword_cells(&words);

        #[cfg(debug_assertions)]
        {
            words.iter().enumerate().for_each(|(index, word)| {
                println!(
                    "{}: {} - {:?}",
                    index + 1,
                    word.as_string(&self.grid),
                    word.as_mask(&self.grid)
                );
            });
        }

        // Cerca le parole nel dizionario che corrispondono alla maschera ricavata da words
        let (word_set, mut found) = self.find_words_with_mask(&words, dictionary);

        // Calcola l'intersezione tra gli insiemi di numeri corrispondenti alle lettere
        let intersections = self.calculate_intersections(&word_set);
        #[cfg(debug_assertions)]
        {
            for ((k1, k2), intersection) in &intersections {
                println!("Intersezione tra {k1} e {k2}: {intersection:?}");
            }
        }

        for ((k1, k2), intersection) in &intersections {
            let mapped = self.mapping(*k1, *k2, intersection, &found)?;
            #[cfg(debug_assertions)]
            {
                println!("==== Mapping di {k1} e {k2}, lettere comuni {mapped:?}");
            }

            if mapped.is_empty() {
                continue;
            }
            let reduction_1 =
                self.reduce_fast(&mapped, found.get(&(k1 - 1)).unwrap().clone(), *k1 - 1);
            let reduction_2 =
                self.reduce_fast(&mapped, found.get(&(k2 - 1)).unwrap().clone(), *k2 - 1);

            #[cfg(debug_assertions)]
            {
                println!("Mapping riduzione [{k1}]: {reduction_1:?}");
                println!("Mapping riduzione [{k2}]: {reduction_2:?}");

                println!(
                    "{} [{k1}] => {:?}",
                    "BEFORE REDUX: FOUND".green(),
                    found.get(&(k1 - 1)).unwrap()
                );
                println!(
                    "{} [{k2}] => {:?}",
                    "BEFORE REDUX: FOUND".green(),
                    found.get(&(k2 - 1)).unwrap()
                );
                println!("{}: {:?}", "RIDUZIONE_1".blue(), reduction_1);
                println!("{}: {:?}", "RIDUZIONE_2".blue(), reduction_2);
            }

            found.insert(k1 - 1, Rc::new(reduction_1));
            found.insert(k2 - 1, Rc::new(reduction_2));

            #[cfg(debug_assertions)]
            {
                // premi un tasto per continuare con Dialoguer
                let _ = Input::<String>::with_theme(&ColorfulTheme::default())
                    .with_prompt("Premi invio per continuare...")
                    .allow_empty(true)
                    .interact_text();

                println!(
                    "{} [{k1}]=> {:?}",
                    "AFTER REDUX: FOUND".yellow(),
                    found.get(&(k1 - 1)).unwrap()
                );
                println!(
                    "{} [{k2}]=> {:?}",
                    "AFTER REDUX: FOUND".yellow(),
                    found.get(&(k2 - 1)).unwrap()
                );

                let _ = Input::<String>::with_theme(&ColorfulTheme::default())
                    .with_prompt("Premi invio per continuare...")
                    .allow_empty(true)
                    .interact_text();
            }
        }

        for (index, item) in found {
            if item.len() == 1 {
                //println!("{} [{}] => {:?}", "FOUND".green(), index + 1, item);
                self.fill_grid_with_found(item[0], index)?;
            } else {
                //println!("\t{} [{}] => {:?}", "FOUND".yellow(), index + 1, item);
            }
        }

        println!("{self}"); // stampa il cruciverba
        Ok(())
    }

    /// Riempie l grid con la parola trovata
    ///
    /// # Arguments
    /// * `found` - La parola trovata da inserire nella griglia.
    /// * `index` - L'indice della parola nella lista delle parole.
    ///
    /// # Returns
    /// Un `Result` che indica se l'operazione è riuscita o meno.
    fn fill_grid_with_found(&mut self, found: &str, index: usize) -> Result<(), Box<dyn Error>> {
        let word_cells: Vec<&CrosswordCell> = self.words[index].iter().collect();
        let map_letters = self.join(&word_cells, found);

        if let Err(err) = map_letters {
            println!("Errore: {err}");
            return Err(err);
        }

        for (number, letter) in map_letters.unwrap() {
            self.fill_number_with_letter(number, letter)?;
        }
        Ok(())
    }

    /// Estrae le lettere di una word dalla celle della griglia che corrispondono a un set di numeri (common).
    /// Esempio; word_cells = [ (0,0)=1, (0,1)=2, (0,2)=3 ]
    ///          word = "ABC"
    ///          common = {2,3}
    ///          restituisce "BC"
    /// # Arguments
    /// * `word_cells` - Un slice di riferimenti alle celle della parola.
    /// * `word` - La parola da cui estrarre le lettere.
    /// * `common` - Un riferimento a un insieme di numeri comuni tra le due parole.
    ///
    /// # Returns
    /// Un `Result` che contiene una stringa con le lettere comuni estratte
    fn get_common_letters_between_words(
        &self,
        word_cells: &[&CrosswordCell],
        word: &str,
        common: &HashSet<u8>,
    ) -> Result<String, Box<dyn std::error::Error>> {
        let map_letters = self.join(word_cells, word);
        if let Err(err) = map_letters {
            println!("Errore: {err}");
            return Err(err);
        }

        let mut result = String::new();
        for letter in common {
            result.push(*map_letters.as_ref().unwrap().get(letter).unwrap());
        }
        Ok(result)
    }
    /// Trova l'intersezione delle lettere comuni tra due parole (map & reduce)
    ///
    /// # Arguments
    /// * `set_1` - L'indice della prima parola.
    /// * `set_2` - L'indice della seconda parola.
    /// * `intersection` - Un riferimento a un insieme di numeri comuni tra le due parole.
    /// * `found` - Un riferimento a una mappa che associa gli indici delle parole alle parole trovate.
    ///
    /// # Returns
    /// Un `Result` che contiene un insieme di stringhe con le lettere comuni tra le due parole
    fn mapping(
        &self,
        set_1: usize,
        set_2: usize,
        intersection: &HashSet<u8>,
        found: &HashMap<usize, Rc<Vec<&str>>>,
    ) -> Result<HashSet<String>, Box<dyn std::error::Error>> {
        let mut per_riduzione_1 = hashset![];
        let word_cells: Vec<&CrosswordCell> = self.words[set_1 - 1].iter().collect();

        let f = found.get(&(set_1 - 1)).unwrap();
        for word in f.as_ref() {
            let s = self.get_common_letters_between_words(&word_cells, word, intersection)?;
            per_riduzione_1.insert(s);
        }

        let mut per_riduzione_2 = hashset![];
        let word_cells: Vec<&CrosswordCell> = self.words[set_2 - 1].iter().collect();

        let f = found.get(&(set_2 - 1)).unwrap();
        for word in f.as_ref() {
            let s = self.get_common_letters_between_words(&word_cells, word, intersection)?;
            per_riduzione_2.insert(s);
        }

        let intersezione = per_riduzione_1.intersection(per_riduzione_2);
        Ok(intersezione)
    }

    /// Riduce l'insieme delle parole trovate in base alle lettere comuni in modo parallelo.
    /// Esempio: la parola comune è "AB", le parole trovate sono ["ABC", "ABD", "ACD", "BCD"]
    /// La riduzione restituisce ["ABC", "ABD"] perché contengono entrambe le lettere "A" e "B"
    ///
    /// # Arguments
    /// * `mapped` - Un riferimento a un insieme di stringhe con le lettere comuni
    /// * `words` - Un riferimento a un vettore di parole trovate.
    /// * `word_index` - L'indice della parola corrente
    ///
    /// # Returns
    /// Un `Vec` di str con le parole ridotte che contengono tutte le lettere comuni
    fn reduce_fast<'a>(
        &self,
        mapped: &HashSet<String>,
        words: Rc<Vec<&'a str>>,
        word_index: usize,
    ) -> Vec<&'a str> {
        let word_char_sets: HashMap<&str, HashSet<char>> =
            words.iter().map(|&s| (s, s.chars().collect())).collect();

        let mut results = HashSet::new(); // Usa HashSet per evitare duplicati

        for match_str in mapped {
            let match_set: HashSet<char> = match_str.chars().collect();
            for (&candidate, candidate_set) in &word_char_sets {
                if match_set.is_subset(candidate_set) {
                    // Applichiamo un vincolo aggiuntivo:
                    // se una cella corrispondente della parola è tra le lettere provviste iniziali
                    // ed è diversa, scarta la parola.
                    let mut skip = false;
                    // Prendiamo la parola in griglia con index word_index
                    let word_cells: Vec<&CrosswordCell> = self.words[word_index].iter().collect();
                    // crea una map tra lo zip tra word_cells.number e candidate.chars()
                    let candidate_map: HashMap<u8, char> = word_cells
                        .iter()
                        .zip(candidate.chars())
                        .map(|(cell, ch)| (cell.number.expect("Cella senza numero"), ch))
                        .collect();

                    // verifica se una delle lettere fornite è in candidate_map e se è diversa
                    for (num, let_prov) in &self.provided_letters {
                        if let Some(&let_cand) = candidate_map.get(num)
                            && *let_prov != let_cand.to_ascii_uppercase()
                        {
                            skip = true;
                            break;
                        }
                    }
                    if skip {
                        continue;
                    }
                    results.insert(candidate); // insert automaticamente evita duplicati
                }
            }
        }

        results.into_iter().collect() // Converte HashSet in Vec
    }

    /// Cerca le parole nel dizionario che corrispondono alla maschera in words
    /// Esempio: la maschera è "ABCA", il dizionario contiene ["ABLA", "ACMA", "AXLE", "BANE"]
    /// La funzione restituisce ["ABLA", "AXLA"] perché corrispondono alla maschera.
    ///
    /// # Arguments
    /// * `words` - Un slice di parole da cercare nel dizionario
    /// * `dictionary` - Un riferimento al dizionario da cui cercare le parole
    ///
    /// # Returns
    /// Una tupla contenente due HashMap:
    /// - La prima HashMap mappa gli indici delle parole a un vettore di numeri (u8) che compongono
    ///   la parola da cercare.
    /// - La seconda HashMap mappa gli indici delle parole a un Rc<Vec<&str>> di parole trovate
    ///   con la maschera ricavata della word (es: 8,1,7) -> "ABC", (1,2,1) -> "ABA" e cosi via.
    ///
    /// Ad esempio:
    /// letter_set = {12: [8, 1, 7], 49: [11, 5, 1, 5, 14, 9, 10, 8], ...} dove 12 è l'indice
    /// della parola da trovare (3 lettere) e [8, 1, 7] sono i numeri che compongono la parola
    /// nello schema del cruciverba.
    /// found: {12: [le parole di 3 lettere che corrispondono a una maschera "ABC", .]
    /// perchè (8,1,7) -> "ABC"
    fn find_words_with_mask<'a>(
        &self,
        words: &[Word],
        dictionary: &'a Dictionary,
    ) -> (HashMapLettersSet, HashMapFoundWords<'a>) {
        let mut letters_set = hashmap![];
        let mut found = hashmap![];

        words.iter().enumerate().for_each(|(index, word)| {
            // Cerca le parole nel dizionario che corrispondono alla maschera
            let found_words = dictionary
                .find_words_with_constraints_par(&word.as_mask(&self.grid))
                .unwrap();
            #[cfg(debug_assertions)]
            {
                println!("=================");
                println!("[{}] - found words: {}", index + 1, &found_words.len());
            }

            found.insert(index, Rc::new(found_words));

            let cells = self.get_cells_from_word(word);

            // prendi tutti i numeri da cells che compongono la parola
            // da scoprire nel cruciverba.
            let numbers: Vec<u8> = cells.iter().map(|&cell| cell.number.unwrap()).collect();

            #[cfg(debug_assertions)]
            {
                println!("Numbers: {:?}", &numbers);
            }

            letters_set.insert(index + 1, numbers);
        });

        (letters_set, found)
    }

    /// Calcola le intersezioni tra gli insiemi di numeri
    /// Esempio:
    /// dato letters_set = {
    ///     1: [1, 2, 3],
    ///     2: [2, 3, 4],
    ///     3: [3, 4, 5],
    /// }
    /// ritorna:
    /// [
    ///   ((1, 2), {2, 3}), dove 1,2 sono gli indici degli insiemi intersecati e {2,3} sono i numeri in comune
    ///   ((1, 3), {3}),
    ///   ((2, 3), {3, 4})
    /// ]
    /// # Arguments
    /// * `letters_set` - Un HashMap contenente gli insiemi di numeri
    ///
    /// # Returns
    /// * `Vec<((usize, usize), HashSet<u8>)>` - Un vettore di tuple contenenti gli indici delle parole e l'insieme di numeri in comune
    fn calculate_intersections(
        &self,
        letters_set: &HashMap<usize, Vec<u8>>,
    ) -> Vec<((usize, usize), HashSet<u8>)> {
        let keys: Vec<_> = letters_set.keys().cloned().collect();

        // Precalcola tutte le coppie di indici
        let pairs: Vec<(usize, usize)> = (0..keys.len())
            .flat_map(|i| (i + 1..keys.len()).map(move |j| (i, j)))
            .collect();

        // Parallelizza il calcolo delle intersezioni
        let mut intersections: Vec<((usize, usize), im::HashSet<u8>)> = pairs
            .into_par_iter()
            .map(|(i, j)| {
                let k1 = keys[i];
                let k2 = keys[j];
                let v1 = &letters_set[&k1];
                let v2 = &letters_set[&k2];
                let intersection: im::HashSet<u8> =
                    v1.iter().copied().filter(|x| v2.contains(x)).collect();
                ((k1, k2), intersection)
            })
            .filter(|(_, intersection)| intersection.len() >= 2)
            .collect();

        // ordina result per la lunghezza del value (le lettere comuni)
        intersections.sort_by_key(|(_, intersection)| std::cmp::Reverse(intersection.len()));
        intersections
    }

    /// Ottiene tutte le celle non completate (con numero ma senza lettera)
    ///
    /// # Returns
    /// Un `Vec` di riferimenti a `CrosswordCell` che rappresentano le celle non completate.
    pub fn get_unresolved_cells(&self) -> HashSet<&CrosswordCell> {
        self.grid
            .iter()
            .flat_map(|row| row.iter())
            .filter(|cell| cell.number.is_some() && cell.letter.is_none())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::crossword::Crossword;

    #[test]
    fn test_get_cells_from_word() {
        // Crea una griglia 2x2 con lettere e numeri
        let grid = vec![
            vec![
                CrosswordCell::new(Some('A'), Some(1)),
                CrosswordCell::new(Some('B'), Some(2)),
            ],
            vec![
                CrosswordCell::new(Some('C'), Some(3)),
                CrosswordCell::new(None, None),
            ],
        ];

        let mut crossword = Crossword::default();
        crossword.set_grid(&grid);

        // Definisci una parola che prende (0,0), (0,1), (1,0)
        let word = Word {
            direction: Direction::Horizontal,
            cells: vec![(0, 0), (0, 1), (1, 0)],
        };

        let cells = crossword.get_cells_from_word(&word);

        assert_eq!(cells.len(), 3);
        assert_eq!(cells[0].letter, Some('A'));
        assert_eq!(cells[1].letter, Some('B'));
        assert_eq!(cells[2].letter, Some('C'));
    }

    #[tokio::test]
    async fn test_as_mask() {
        let mut dictionary = Dictionary::default();
        dictionary
            .load_from_file("resources/660000_parole_italiane.txt")
            .await
            .expect("Errore caricamento");

        let mut crossword = Crossword::default();
        crossword
            .populate_from_file("resources/schema.txt")
            .await
            .expect("Errore caricamento schema");
        // Cerca le parole disponibili
        let words = crossword.extract_words();

        let mut masks = Vec::new();
        // Per ogni parola disponibile ricava la maschera di ricerca
        words.iter().for_each(|word| {
            // Processa la parola
            masks.push(word.as_mask(crossword.get_grid()));
        });

        assert!(masks.len() > 0);
    }

    #[test]
    fn test_normalize_sequence() {
        let w = Word {
            direction: Direction::Horizontal,
            cells: vec![],
        };

        let input_sequence = vec![100, 101, 20, 100];
        let constraints = w.normalize_sequence_letters(&input_sequence);

        assert_eq!(constraints, "ABCA");
    }

    #[test]
    fn test_join() {
        use crate::crossword::{Crossword, CrosswordCell};
        // Crea una griglia 1x3 con numeri
        let grid = vec![vec![
            CrosswordCell::new(None, Some(1)),
            CrosswordCell::new(None, Some(2)),
            CrosswordCell::new(None, Some(3)),
            CrosswordCell::new(None, Some(3)),
        ]];
        let mut crossword = Crossword::default();
        crossword.set_grid(&grid);

        // Definisci una parola che prende tutte le celle della riga
        let word = crate::word::Word {
            direction: crate::word::Direction::Horizontal,
            cells: vec![(0, 0), (0, 1), (0, 2), (0, 3)],
        };

        let cells = crossword.get_cells_from_word(&word);
        let parola = "ABCC";

        // Chiamata al metodo join (deve essere implementato per restituire una struttura utile)
        let zip = crossword.join(&cells, parola).unwrap();

        assert_eq!(zip.get(&1), Some(&'A'));
        assert_eq!(zip.get(&2), Some(&'B'));
        assert_eq!(zip.get(&3), Some(&'C'));
    }
}
