use crate::crossword::CrosswordCell;

/// Enum per rappresentare la direzione di una parola nel cruciverba
#[derive(Debug, Clone, Copy)]
pub enum Direction {
    Horizontal,
    Vertical,
}

/// # Word - Struttura che rappresenta una parola nel cruciverba
/// con le coordinate riga-colonna delle celle che la compongono
/// e la direzione (orizzontale o verticale).
#[derive(Debug, Clone)]
pub struct Word {
    pub direction: Direction,
    // Coordinate delle celle (row, col) nell'ordine della parola
    pub cells: Vec<(usize, usize)>,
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

    /// Trasforma una sequenza di numeri in una sequenza normalizzata che parte da 'A'.
    ///
    /// Ad ogni numero unico nella sequenza di input viene assegnata una lettera progressiva
    /// in base all'ordine di apparizione: 1° distinto → 'A', 2° → 'B', ecc.
    ///
    /// Esempio: [100, 101, 20, 100] -> "ABCA"
    pub fn normalize_sequence_letters(&self, numbers: &[i32]) -> String {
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

/// Vista indicizzabile di una parola:
/// - Bytes per ASCII (velocissima, O(1))
/// - Vec<char> per Unicode (O(1) dopo la costruzione una tantum)
///
/// Usata in Dictionary::check_pattern_fast() per evitare di usare chars().nth()
/// che ha complessità (O(n))
pub enum WordView<'a> {
    Bytes(&'a [u8]),
    Chars(Vec<char>),
}

impl<'a> WordView<'a> {
    pub fn from(word: &'a str) -> Self {
        if word.is_ascii() {
            WordView::Bytes(word.as_bytes())
        } else {
            WordView::Chars(word.chars().collect())
        }
    }

    #[inline]
    pub fn len(&self) -> usize {
        match self {
            WordView::Bytes(b) => b.len(),
            WordView::Chars(v) => v.len(),
        }
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    #[inline]
    pub fn char_at(&self, idx: usize) -> Option<char> {
        match self {
            WordView::Bytes(b) => b.get(idx).map(|&u| u as char), // sicuro perché ASCII
            WordView::Chars(v) => v.get(idx).copied(),
        }
    }
}
