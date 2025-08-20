use crate::constants::CROSSWORDS_MAX_ROW;
use crate::constants::CROSSWORDS_MIN_ROW;
use dialoguer::Input;
use dialoguer::console::Style;
use dialoguer::theme::ColorfulTheme;
use std::error::Error;
use std::fmt;
use std::str::FromStr;
use tokio::fs::read_to_string;

// Modella la cella di un cruciverba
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

// Wrapper per gestire input opzionale di un singolo char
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
            // Converte in maiscolo il primo carattere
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

// Modella un cruciverba
// Contiene le dimensioni e la griglia di celle
// La griglia è una matrice di CrosswordCell
// Ogni cella può contenere una lettera e un numero
// Le dimensioni sono limitate tra CROSSWORDS_MIN_ROW e CROSSWORDS_MAX_ROW
#[derive(Debug, Clone, Default)]
pub struct Crossword {
    rows: usize,
    cols: usize,
    grid: Vec<Vec<CrosswordCell>>,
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
                continue; // riga vuota (es. newline finale)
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
}
