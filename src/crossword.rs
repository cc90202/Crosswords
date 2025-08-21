use crate::constants::CROSSWORDS_MAX_ROW;
use crate::constants::CROSSWORDS_MIN_ROW;
use crate::dictionary::Dictionary;
use dialoguer::Input;
use dialoguer::console::Style;
use dialoguer::theme::ColorfulTheme;
use std::error::Error;
use std::fmt;
use std::str::FromStr;
use tokio::fs::read_to_string;

/// # Direction - Enum per rappresentare la direzione di una parola nel cruciverba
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
    /// # as_string - Converte le celle della parola in una stringa
    ///
    /// # Arguments
    /// * `grid` - La griglia del cruciverba, usata per ottenere
    ///   le lettere delle celle.
    ///
    /// # Returns
    /// Una stringa che rappresenta la parola, con le lettere delle celle
    fn as_string(&self, grid: &[Vec<CrosswordCell>]) -> String {
        self.cells
            .iter()
            .map(|&(r, c)| grid[r][c].letter.unwrap_or('_'))
            .collect()
    }
}

/// # CrosswordCell - Struttura che rappresenta una cella del cruciverba
#[derive(Debug, Clone, Default)]
struct CrosswordCell {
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
    /// # from_str - Converte una stringa in un OptionalChar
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
    /// # fmt - Formatta l'OptionalChar per la visualizzazione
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

/// # ask_dimension - Chiede all'utente di inserire una dimensione per il cruciverba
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

/// # Crossword - Struttura che rappresenta un cruciverba
/// Questa struttura contiene le dimensioni del cruciverba,
/// la griglia di celle e le lettere fornite inizialmente.
/// Le dimensioni sono limitate tra `CROSSWORDS_MIN_ROW`
/// e `CROSSWORDS_MAX_ROW`.
#[derive(Debug, Clone, Default)]
pub struct Crossword {
    rows: usize,
    cols: usize,
    grid: Vec<Vec<CrosswordCell>>,
    provided_letters: Vec<(u8, char)>, // Numeri e lettere fornite inizialmente
    found_letters: Vec<(u8, char)>,    // Lettere trovate durante la risoluzione
}

impl fmt::Display for Crossword {
    /// # fmt - Formatta il cruciverba per la visualizzazione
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

impl Crossword {
    /// # set_rows - Imposta il numero di righe del cruciverba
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

    /// # set_cols - Imposta il numero di colonne del cruciverba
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

    /// # populate_grid - Popola la griglia del cruciverba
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

    /// # populate_from_file - Popola il cruciverba da un file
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

    /// # fill_number_with_letter - Riempie il numero con la lettera corrispondente
    ///
    /// # Arguments
    /// * `number` - Il numero chiave.
    /// * `letter` - La lettera da inserire nel numero.
    ///
    /// # Returns
    /// Un `Result` che indica se l'operazione è riuscita o meno.
    fn fill_number_with_letter(&mut self, number: u8, letter: char) -> Result<(), Box<dyn Error>> {
        // data il numero, trova la cella corrispondente e riempi con la lettera
        for row in &mut self.grid {
            for cell in row {
                match cell.number {
                    Some(n) if n == number => cell.letter = Some(letter),
                    _ => {}
                }
            }
        }

        Ok(())
    }

    /// # get_cells_from_word - Ottiene le celle associate a una parola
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

    /// # missing_letters_in_found - Trova le lettere mancanti in una parola rispetto a quelle già trovate
    /// Questa funzione prende una parola e restituisce
    /// un `Vec` di caratteri che rappresentano
    /// le lettere mancanti rispetto a quelle già trovate.
    ///
    /// # Arguments
    /// * `word` - Una stringa che rappresenta la parola da analizzare.
    ///
    /// # Returns
    /// Un `Vec<char>` contenente le lettere mancanti
    fn missing_letters_in_found(&self, word: &str) -> Vec<char> {
        let found: Vec<char> = self.found_letters.iter().map(|&(_, c)| c).collect();
        word.chars().filter(|c| !found.contains(c)).collect()
    }

    /// # fill_with_provided_letters - Riempi le celle con le lettere fornite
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
        self.found_letters = provided;
        Ok(())
    }

    /// # is_block - Verifica se una cella è un vuota (senza lettera e numero)
    ///
    /// # Arguments
    /// * `cell` - Un riferimento alla cella da verificare.
    ///
    /// # Returns
    /// `true` se la cella è vuota (senza lettera e numero), `false` altrimenti.
    fn is_block(cell: &CrosswordCell) -> bool {
        cell.letter.is_none() && cell.number.is_none()
    }

    /// # extract_words - Estrae le parole orizzontali e verticali dal cruciverba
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

    /// # debug_print_words - Stampa le parole estratte per il debug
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

    /// # find_words_with_strong_patterns - Trova parole con pattern significativi.
    ///
    /// Questa funzione analizza le parole estratte dallo schema e restituisce un sottoinsieme
    /// di quelle che soddisfano almeno una delle seguenti condizioni:
    /// 1. Hanno sia una lettera iniziale che una finale (es. "A__E").
    /// 2. Terminano con un gruppo di almeno due lettere (es. "___MIA").
    /// 3. Iniziano con un gruppo di lettere più lungo della metà della parola (es. "CONTROPA___").
    ///
    /// # Returns
    /// Un `Vec<Word>` contenente le parole che soddisfano i criteri.
    fn find_words_with_strong_patterns(&self) -> Vec<Word> {
        self.extract_words()
            .into_iter()
            .filter(|word| {
                let pattern = self.get_word_pattern_as_string(word);
                let len = pattern.len();
                if len < 2 {
                    return false;
                }

                // Condizione 1: la parola deve avere almeno una cella vuota.
                // Se non ci sono celle vuote, la parola è già completa e non ci interessa.
                if !pattern.contains('_') {
                    return false;
                }

                // Condizione 2: Inizia e finisce con una lettera.
                let starts_with_letter = !pattern.starts_with('_');
                let ends_with_letter = !pattern.ends_with('_');
                if starts_with_letter && ends_with_letter {
                    return true;
                }

                // Condizione 3: Finisce con un gruppo di lettere >= 2.
                if len >= 2 {
                    let end_slice = &pattern[len - 2..];
                    if !end_slice.contains('_') {
                        return true;
                    }
                }

                // Condizione 4: Inizia con un gruppo di lettere > metà lunghezza.
                let initial_letters_count = pattern.chars().take_while(|&c| c != '_').count();
                if initial_letters_count > len / 2 {
                    return true;
                }

                false
            })
            .collect()
    }

    // In src/crossword.rs

    // In src/crossword.rs, dentro impl Crossword

    /// # filter_words_with_consecutive_numbers - Filtra parole con numeri consecutivi uguali.
    ///
    /// Data una lista di parole, restituisce solo quelle che soddisfano entrambe le condizioni:
    /// 1. Hanno una lunghezza di almeno 4 caratteri.
    /// 2. Contengono almeno due celle adiacenti con lo stesso numero.
    ///
    /// # Arguments
    /// * `words` - Una slice di `Word` da filtrare.
    ///
    /// # Returns
    /// Un `Vec<Word>` contenente solo le parole che soddisfano i criteri.
    // Rust
    fn filter_words_with_consecutive_numbers(&self, words: &[Word]) -> Vec<Word> {
        words
            .iter()
            .filter(|word| {
                word.cells.len() >= 4
                    && word.cells.windows(2).any(|pair| {
                        let (r1, c1) = pair[0];
                        let (r2, c2) = pair[1];
                        matches!(
                            (&self.grid[r1][c1].number, &self.grid[r2][c2].number),
                            (Some(n1), Some(n2)) if n1 == n2
                        )
                    })
            })
            .cloned()
            .collect()
    }

    /// # filter_words_len3_with_2letters_and_1number - Filtra parole di lunghezza 3 con 2 lettere e 1 numero.
    ///
    /// Data una lista di parole, restituisce solo quelle che soddisfano le seguenti condizioni:
    /// 1. Hanno una lunghezza esatta di 3 caratteri.
    /// 2. Contengono esattamente 2 celle con lettere e 1 cella con un numero.
    ///
    /// # Arguments
    /// * `words` - Una slice di `Word` da filtrare.
    ///
    /// # Returns
    /// Un `Vec<Word>` contenente solo le parole che soddisfano i criteri.
    // Rust
    fn filter_words_len3_with_2letters_and_1number(&self, words: &[Word]) -> Vec<Word> {
        words
            .iter()
            .filter(|word| {
                word.cells.len() == 3
                    && word.cells.iter().map(|&(r, c)| &self.grid[r][c]).fold(
                        (0, 0),
                        |(l, n), cell| match (cell.letter, cell.number) {
                            (Some(_), _) => (l + 1, n),
                            (None, Some(_)) => (l, n + 1),
                            _ => (l, n),
                        },
                    ) == (2, 1)
            })
            .cloned()
            .collect()
    }

    /// # get_word_pattern_as_string - Ottiene il pattern di una parola dalla griglia.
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

    /// # get_word_pattern_and_constraints - Crea un pattern Regex e i vincoli di uguaglianza.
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

    /// # find_patterns - Trova pattern di parole nel cruciverba.
    /// Questa funzione analizza le parole nel cruciverba e cerca
    /// di trovare pattern significativi, filtrando le parole
    /// in base a vincoli specifici.
    ///
    /// # Arguments
    /// * `dictionary` - Un riferimento al dizionario da usare per la ricerca delle parole
    ///
    /// # Returns
    /// Un `Vec<String>` contenente le parole che corrispondono ai pattern trovati.
    /// Le parole sono filtrate in base a vincoli di lunghezza e presenza di numeri consecutivi.
    async fn find_patterns(&self, dictionary: &Dictionary) -> Vec<String> {
        println!("Inizio ricerca pattern nel cruciverba");
        let patterns = self.find_words_with_strong_patterns();
        dbg!(&patterns);

        // Solo per debug
        for p in &patterns {
            println!("Pattern: {}", self.get_word_pattern_as_string(p));
        }

        let filtered_words = self.filter_words_with_consecutive_numbers(&patterns);
        let filtered_word_2 = self.filter_words_len3_with_2letters_and_1number(&patterns);

        // Join delle due liste filtrate
        let mut filtered_words = filtered_words;
        filtered_words.extend(filtered_word_2);

        println!("Filtered words: {:?}", &filtered_words);

        // Solo per debug
        for p in &filtered_words {
            println!("Pattern filtrato: {}", self.get_word_pattern_as_string(p));
        }

        let mut patterns = vec![];

        for word in &filtered_words {
            let display_pattern = self.get_word_pattern_as_string(word);

            // Genera il pattern e i vincoli di uguaglianza
            let (base_pattern, constraints) = self.get_word_pattern_and_constraints(word);

            patterns.push((base_pattern, constraints, display_pattern));
        }

        let mut matching_words = vec![];
        for (base_pattern, constraints, display_pattern) in &patterns {
            println!(
                "Pattern: {} -> Regex: {}, Vincoli: {:?}",
                &display_pattern, &base_pattern, &constraints
            );

            // Cerca nel dizionario usando il nuovo metodo
            match dictionary
                .find_matches_with_constraints(base_pattern, constraints)
                .await
            {
                Ok(matches) if !matches.is_empty() => {
                    println!(" -> Corrispondenze trovate: {:?}", matches);
                    matching_words.push(matches);
                }
                Ok(_) => {
                    // Nessuna corrispondenza trovata
                }
                Err(e) => {
                    eprintln!(" -> Errore nella ricerca con vincoli: {}", e);
                }
            }
        }

        // cerca le parole più corte in matching_words
        let min_len = matching_words
            .iter()
            .flat_map(|matches| matches.iter().map(|word| word.len()))
            .min()
            .unwrap_or(0);

        let shortest_words: Vec<String> = matching_words
            .iter()
            .flat_map(|matches| matches.iter().filter(|word| word.len() == min_len).cloned())
            .collect();

        shortest_words
    }

    pub async fn solve(&mut self, dictionary: &Dictionary) -> Result<(), Box<dyn Error>> {
        // Riempie con le prime lettere fornite
        self.fill_with_provided_letters()?;
        println!();
        println!("{self}");

        let words = self.extract_words();
        self.debug_print_words(&words);

        let pattern = self.find_words_with_strong_patterns();
        for p in &pattern {
            println!("Pattern: {}", self.get_word_pattern_as_string(p));
        }

        let shortest = self.find_patterns(&dictionary).await;
        dbg!(shortest);

        //

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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

        let crossword = Crossword {
            rows: 2,
            cols: 2,
            grid: grid.clone(),
            provided_letters: vec![],
            found_letters: vec![],
        };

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
    fn test_missing_letters_in_found() {
        let crossword = Crossword {
            rows: 2,
            cols: 2,
            grid: vec![],
            provided_letters: vec![],
            found_letters: vec![(1, 'A'), (2, 'C')],
        };

        let word = "ABC";
        let missing = crossword.missing_letters_in_found(word);

        assert_eq!(missing, vec!['B']);
    }
}
