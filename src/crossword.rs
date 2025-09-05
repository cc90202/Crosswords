use crate::constants::CROSSWORDS_MAX_ROW;
use crate::constants::CROSSWORDS_MIN_ROW;
use crate::dictionary::Dictionary;
use dialoguer::Input;
use dialoguer::console::Style;
use dialoguer::theme::ColorfulTheme;
use im::{HashMap, HashSet};
use itertools::Itertools;
use std::error::Error;
use std::fmt;
use std::str::FromStr;
use tokio::fs::read_to_string;
use tracing::info;

/// Enum per rappresentare la direzione di una parola nel cruciverba
#[derive(Debug, Clone, Copy)]
enum Direction {
    Horizontal,
    Vertical,
}

/// # Word - Struttura che rappresenta una parola nel cruciverba
#[derive(Debug, Clone)]
pub struct Word {
    direction: Direction,
    // Coordinate delle celle (row, col) nell'ordine della parola
    cells: Vec<(usize, usize)>,
}

impl Word {
    /// Converte le celle della parola in una stringa
    ///
    /// # Arguments
    /// * `grid` - La griglia del cruciverba, usata per ottenere
    ///   le lettere delle celle.
    ///
    /// # Returns
    /// Una stringa che rappresenta la parola, con le lettere delle celle
    pub fn as_string(&self, grid: &[Vec<CrosswordCell>]) -> String {
        self.cells
            .iter()
            .map(|&(r, c)| grid[r][c].letter.unwrap_or('_'))
            .collect()
    }

    /// Converte i numeri delle celle della parola in una stringa che è la maschera
    /// che serve per le ricerche nel dizionario.
    /// Es. "10-21-3-10" -> "ABCA"
    ///
    /// # Arguments
    /// * `grid` - La griglia del cruciverba, usata per ottenere
    ///   i numeri delle celle.
    ///
    /// # Returns
    /// Una stringa che rappresenta la maschera della parola, con i numeri delle celle
    pub fn as_mask(&self, grid: &[Vec<CrosswordCell>]) -> String {
        let numbers: Vec<i32> = self
            .cells
            .iter()
            .map(|&(r, c)| grid[r][c].number.unwrap_or(0) as i32)
            .collect();

        self.normalize_sequence_letters(&numbers)
    }

    /// Trasforma una sequenza di numeri in una sequenza normalizzata che parte da A.
    ///
    /// Ad ogni numero unico nella sequenza di input viene assegnato un numero progressivo
    /// in base all'ordine di apparizione.
    ///
    /// # Esempio
    /// `[100, 101, 20, 100]` -> `[A, B, C, A]`
    ///
    /// # Arguments
    /// * `numbers` - La sequenza di numeri da normalizzare.
    ///
    /// # Returns
    /// * `Vec<char>` - La sequenza normalizzata.
    fn normalize_sequence(&self, numbers: &[i32]) -> Vec<i32> {
        let mut mapping: HashMap<i32, i32> = HashMap::new();
        let mut result: Vec<i32> = Vec::new();

        for &number in numbers {
            // 1. Calcola il prossimo ID *prima* di prendere in prestito la mappa.
            //    Questo valore verrà usato solo se la chiave è nuova.
            let next_id = (mapping.len() + 1) as i32;

            // 2. Usa `or_insert`. Se la chiave `number` non esiste, inserisce `next_id`.
            //    Altrimenti, restituisce il valore esistente.
            //    `id` è un riferimento al valore nella mappa (&mut i32).
            let id = mapping.entry(number).or_insert(next_id);

            // 3. Aggiungi il valore (dereferenziato) al risultato.
            result.push(*id);
        }

        result
    }

    /// Trasforma una sequenza di numeri in una sequenza normalizzata che parte da 'A'.
    ///
    /// Ad ogni numero unico nella sequenza di input viene assegnata una lettera progressiva
    /// in base all'ordine di apparizione: 1° distinto → 'A', 2° → 'B', ecc.
    ///
    /// Esempio: [100, 101, 20, 100] -> "ABCA"
    fn normalize_sequence_letters(&self, numbers: &[i32]) -> String {
        use std::collections::HashMap;
        let mut mapping: HashMap<i32, char> = HashMap::new();
        let mut out = String::with_capacity(numbers.len());

        for &number in numbers {
            // Calcola la lettera di default PRIMA di entrare in entry(...)
            let idx = mapping.len(); // 0 -> 'A', 1 -> 'B', ...
            debug_assert!(idx < 26, "Più di 26 simboli distinti nella parola");
            let default_ch = char::from_u32('A' as u32 + idx as u32).unwrap_or('?');

            let ch = *mapping.entry(number).or_insert(default_ch);
            out.push(ch);
        }

        out
    }
}

/// # CrosswordCell - Struttura che rappresenta una cella del cruciverba
#[derive(Debug, Clone, Default)]
pub struct CrosswordCell {
    letter: Option<char>, // La lettera inserita, se presente
    number: Option<u8>,   // Il numero della cella, se presente, potrebbe esser vuota
}

impl CrosswordCell {
    /// # new - Crea una nuova cella di cruciverba con lettera e numero opzionali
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

    pub fn get_letter(&self) -> Option<char> {
        self.letter
    }

    pub fn get_number(&self) -> Option<u8> {
        self.number
    }
}

impl fmt::Display for CrosswordCell {
    /// # fmt - Formatta la cella per la visualizzazione
    ///
    /// # Arguments
    /// * `f` - Un formatter per scrivere l'output.
    ///
    /// # Returns
    /// Un `fmt::Result` che indica se la formattazione è riuscita o meno.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let out = match (self.letter, self.number) {
            (None, None) => "   ".to_string(),
            (None, Some(n)) if n < 10 => format!(" {} ", n),
            (None, Some(n)) => format!("{:02} ", n), // due cifre + spazio
            (Some(l), None) => format!("{}  ", l),   // lettera + '_' + '_'
            (Some(l), Some(n)) if n < 10 => format!("{}{} ", l, n),
            (Some(l), Some(n)) => format!("{}{:02}", l, n), // occupa tutte e 3 le posizioni
        };

        // Garantisce lunghezza esatta 3 (se stringhe alternative cambiano)
        let mut chars = out.chars();
        let a = chars.next().unwrap_or(' ');
        let b = chars.next().unwrap_or(' ');
        let c = chars.next().unwrap_or(' ');
        write!(f, "{}{}{}", a, b, c)
    }
}

/// # OptionalChar - Struttura per rappresentare un carattere opzionale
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
            write!(f, "{}", c)
        } else {
            // Nessun carattere: stampiamo stringa vuota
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
#[derive(Debug, Clone)]
pub struct Crossword {
    rows: usize,
    cols: usize,
    grid: Vec<Vec<CrosswordCell>>,
    words: Vec<Vec<CrosswordCell>>,
    provided_letters: Vec<(u8, char)>, // Numeri e lettere fornite inizialmente
    solutions: Vec<HashMap<u8, char>>, // raccoglie tutte le soluzioni

    assigned: HashMap<u8, char>, // Lettere assegnate al numero durante la risoluzione.
    letters_by_frequency: Vec<char>, // Numeri ordinati per frequenza decrescente
    numbers_by_frequency: Vec<u8>, // Numeri ordinati per frequenza decrescente
}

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
                write!(f, "{}|", cell)?; // cella (3) + separatore
            }
            writeln!(f)?;
        }
        writeln!(f, "{}", "-".repeat(sep_len))
    }
}

impl Default for Crossword {
    fn default() -> Self {
        Self {
            rows: 0,
            cols: 0,
            grid: vec![],
            words: vec![],
            provided_letters: vec![],
            solutions: vec![],
            assigned: HashMap::new(),
            letters_by_frequency: vec![
                'E', 'A', 'I', 'O', 'N', 'L', 'R', 'T', 'S', 'C', 'D', 'U', 'M', 'P', 'V', 'F',
                'G', 'B', 'H', 'Z', 'Q', 'J', 'K', 'W', 'X', 'Y',
            ],
            numbers_by_frequency: vec![],
        }
    }
}

impl Crossword {
    /// Ritorna la grid
    ///
    /// # Returns
    /// Un riferimento immutabile alla griglia del cruciverba.
    pub fn get_grid(&self) -> &[Vec<CrosswordCell>] {
        &self.grid
    }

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
                "Il numero di righe deve essere tra {} e {}",
                CROSSWORDS_MIN_ROW, CROSSWORDS_MAX_ROW
            )
            .into());
        }
        self.rows = rows;
        Ok(())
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
                "Il numero di colonne deve essere tra {} e {}",
                CROSSWORDS_MIN_ROW, CROSSWORDS_MAX_ROW
            )
            .into());
        }
        self.cols = cols;
        Ok(())
    }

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
                let color = if (row + col) % 2 == 0 { 46 } else { 196 }; // Verde/Rosso

                // Crea un tema personalizzato con il colore per questa cella
                let cell_theme = ColorfulTheme {
                    prompt_style: Style::new().for_stderr().color256(color),
                    prompt_prefix: Style::new().apply_to(format!("📍 [{},{}] ", row, col)),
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

    pub fn get_solutions(&self) -> Vec<HashMap<u8, char>> {
        self.solutions.clone()
    }

    pub fn get_coded_words(&self) -> Vec<Vec<CrosswordCell>> {
        self.words.clone()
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
        self.grid
            .iter_mut()
            .flat_map(|row| row.iter_mut())
            .filter(|cell| cell.number == Some(number))
            .for_each(|cell| cell.letter = Some(letter));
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
        // Copia le lettere fornite in assigned
        self.provided_letters.iter().for_each(|(number, letter)| {
            //dbg!(number);
            self.assigned = self.assigned.update(*number, *letter);
        });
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

    /// Converte le parole estratte in celle con le loro coordinate e valore e
    /// le assegna a self.words.
    ///
    /// # Arguments
    /// * `words` - Un slice di `Word` da convertire.
    fn convert_to_words(&mut self, words: &[Word]) {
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

    /// Stampa le parole estratte per il debug
    /// Questa funzione stampa le parole estratte dal cruciverba per scopi di debug.
    /// Ogni parola viene stampata con il suo indice, direzione (orizzontale o verticale),
    /// lunghezza, testo della parola e le coordinate delle celle che la compongono.
    ///
    /// # Arguments
    /// * `words` - Un slice di `Word` da stampare.
    fn debug_print_words(&self, words: &[Word]) {
        for (idx, w) in words.iter().enumerate() {
            let dir = match w.direction {
                Direction::Horizontal => "H",
                Direction::Vertical => "V",
            };
            let txt = w.as_string(&self.grid);
            println!(
                "#{idx} {dir} len={} {} cells={:?}",
                w.cells.len(),
                txt,
                w.cells
            );
        }
    }

    /// Ottiene il pattern di una parola dalla griglia.
    ///
    /// Crea una stringa che rappresenta lo stato attuale di una parola, usando
    /// le lettere presenti nella griglia e '_' per le celle vuote.
    ///
    /// # Arguments
    /// * `word` - Un riferimento alla `Word` di cui generare il pattern.
    ///
    /// # Returns
    /// Una `String` con il pattern della parola (es. "A_PL_").
    fn get_word_pattern_as_string(&self, word: &Word) -> String {
        word.cells
            .iter()
            .map(|&(r, c)| self.grid[r][c].letter.unwrap_or('_'))
            .collect()
    }

    /// Crea un pattern Regex e i vincoli di uguaglianza.
    ///
    /// Genera una stringa di pattern semplice e una lista di vincoli.
    /// - Le lettere esistenti vengono inserite direttamente.
    /// - Le celle vuote diventano un punto (`.`).
    /// - Per le sequenze di celle adiacenti con lo stesso numero, aggiunge un vincolo
    ///   che specifica che i caratteri in quelle posizioni devono essere uguali.
    ///
    /// # Arguments
    /// * `word` - La `Word` da cui generare il pattern.
    ///
    /// # Returns
    /// Una tupla `(String, Vec<Vec<usize>>)` dove:
    /// - La `String` è il pattern regex semplice (es. "C..A").
    /// - Il `Vec<Vec<usize>>` contiene i gruppi di indici che devono avere lettere uguali.
    fn get_word_pattern_and_constraints(&self, word: &Word) -> (String, Vec<Vec<usize>>) {
        let mut pattern = String::new();
        let mut constraints: Vec<Vec<usize>> = Vec::new();
        let mut i = 0;
        let cells = &word.cells;

        while i < cells.len() {
            let (r, c) = cells[i];
            let cell = &self.grid[r][c];

            if let Some(letter) = cell.letter {
                pattern.push(letter);
                i += 1;
                continue;
            }

            if let Some(num) = cell.number {
                let mut j = i + 1;
                while j < cells.len() {
                    let (next_r, next_c) = cells[j];
                    let next_cell = &self.grid[next_r][next_c];
                    if next_cell.number != Some(num) || next_cell.letter.is_some() {
                        break;
                    }
                    j += 1;
                }

                let consecutive_count = j - i;
                if consecutive_count > 1 {
                    // Trovata una sequenza. Aggiungi '.' al pattern e crea un vincolo.
                    let mut group_indices = Vec::new();
                    for k in 0..consecutive_count {
                        pattern.push('.');
                        group_indices.push(i + k);
                    }
                    constraints.push(group_indices);
                    i = j; // Salta alla fine della sequenza
                    continue;
                }
            }

            pattern.push('.');
            i += 1;
        }
        (pattern, constraints)
    }

    /// Trova una Word con lettere disponibili
    /// Questa funzione cerca una parola nel dizionario che
    /// può essere completata con le lettere disponibili nella griglia.
    ///
    /// # Arguments
    /// * `words` - Un riferimento a un slice di `Word` da cui cercare.
    /// * `word_str` - Una stringa che rappresenta la parola da cercare.
    ///
    /// # Returns
    /// Un `Option<&Word>` che contiene la parola trovata, se esiste.
    fn find_word_with_available_letters<'a>(
        &self,
        words: &'a [Word],
        word_str: &str,
    ) -> Option<&'a Word> {
        let target: Vec<char> = word_str.to_uppercase().chars().collect();

        words.iter().find(|word| {
            if word.cells.len() != target.len() {
                return false;
            }
            word.cells.iter().zip(target.iter()).all(|(&(r, c), &ch)| {
                match self.grid[r][c].letter {
                    Some(cell_ch) => cell_ch == ch,
                    None => true, // cella vuota, può essere riempita
                }
            })
        })
    }

    fn first_empty_number_in_word(&self, word: &Word) -> Option<u8> {
        for &(r, c) in &word.cells {
            let cell = &self.grid[r][c];
            if cell.letter.is_none() {
                return cell.number;
            }
        }
        None
    }

    pub fn solve(&mut self, dictionary: &Dictionary) -> Result<(), Box<dyn Error>> {
        self.fill_with_provided_letters()?;

        let words = self.extract_words();
        info!("Words: {}", words.len()); // stampa a video lo schema

        self.convert_to_words(&words);

        words.iter().enumerate().for_each(|(index, word)| {
            println!(
                "{}: {} - {:?}",
                index + 1,
                word.as_string(&self.grid),
                word.as_mask(&self.grid)
            );
        });

        words.iter().enumerate().for_each(|(index, word)| {
            let found = dictionary
                .find_words_with_constraints(&word.as_mask(&self.grid))
                .unwrap();
            println!("=================");
            println!("[{index}] - found words: {}", found.len());
        });

        /*
                let (mapping, used) = self.prefill();
                println!("Prefill mapping: {:?}, used: {:?}", mapping, used);

                let mut mappa_assegnazioni = hashmap![];
                for (num, ch) in self.provided_letters.iter() {
                    mappa_assegnazioni.insert(*num, *ch);
                }

                self.calculate_numbers_frequency();
                let mut numeri_da_assegnare = self.numbers_by_frequency.clone();

                // rimuovi le lettere già fornite che sono dentro mappa_assegnazioni
                for (num, ch) in mappa_assegnazioni.iter() {
                    if let Some(pos) = numeri_da_assegnare.iter().position(|&n| n == *num) {
                        numeri_da_assegnare.remove(pos);
                    }
                }
                dbg!(&numeri_da_assegnare);
        */
        Ok(())
    }

    // Pre-popolamento da lettere fisse
    fn prefill(&self) -> (HashMap<u8, char>, HashSet<char>) {
        let mut mapping: HashMap<u8, char> = HashMap::new();
        let mut used: HashSet<char> = HashSet::new();

        for word in &self.words {
            for cell in word {
                if let (Some(letter), Some(num)) = (cell.letter, cell.number) {
                    if let Some(existing) = mapping.get(&num) {
                        if *existing != letter {
                            panic!("Conflitto nella lettera assegnata al numero {}", num);
                        }
                    } else {
                        if used.contains(&letter) {
                            panic!("Lettera '{}' già usata per un altro numero!", letter);
                        }
                        mapping = mapping.update(num, letter);
                        used = used.update(letter);
                    }
                }
            }
        }
        (mapping, used)
    }

    fn calculate_numbers_frequency(&mut self) {
        let mut numbers_frequency: HashMap<u8, u8> = HashMap::new();
        for word in &self.words {
            for cell in word {
                if let Some(num) = cell.number {
                    *numbers_frequency.entry(num).or_insert(0) += 1;
                }
            }
        }

        // ordina per frequenza decrescente e inserisci in self.numbers_by_frequency
        self.numbers_by_frequency = numbers_frequency
            .iter()
            .collect::<Vec<(&u8, &u8)>>()
            .into_iter()
            .sorted_by(|a, b| b.1.cmp(a.1)) // Ordina per frequenza decrescente
            .map(|(num, _)| *num)
            .collect();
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

    #[test]
    fn test_calculate_numbers_frequency() {
        let grid = vec![
            vec![
                CrosswordCell::new(None, Some(1)),
                CrosswordCell::new(None, Some(2)),
                CrosswordCell::new(None, Some(1)),
            ],
            vec![
                CrosswordCell::new(None, Some(2)),
                CrosswordCell::new(None, Some(3)),
                CrosswordCell::new(None, Some(1)),
            ],
        ];

        let mut crossword = Crossword {
            rows: 2,
            cols: 3,
            grid,
            words: vec![
                vec![
                    CrosswordCell::new(None, Some(1)),
                    CrosswordCell::new(None, Some(2)),
                    CrosswordCell::new(None, Some(1)),
                ],
                vec![
                    CrosswordCell::new(None, Some(2)),
                    CrosswordCell::new(None, Some(3)),
                    CrosswordCell::new(None, Some(1)),
                ],
            ],
            provided_letters: vec![],
            solutions: vec![],
            assigned: HashMap::new(),
            letters_by_frequency: vec![],
            numbers_by_frequency: vec![],
        };

        crossword.calculate_numbers_frequency();
        dbg!(&crossword.numbers_by_frequency);

        assert_eq!(crossword.numbers_by_frequency[0], 1);
        assert_eq!(crossword.numbers_by_frequency[1], 2);
        assert_eq!(crossword.numbers_by_frequency[2], 3);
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
        dbg!(&words);

        let mut masks = Vec::new();
        // Per ogni parola disponibile ricava la maschera di ricerca
        words.iter().for_each(|word| {
            // Processa la parola
            masks.push(word.as_mask(crossword.get_grid()));
        });

        dbg!(&masks);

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
}
