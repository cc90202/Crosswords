//! Le regole di vincolo per le ricerche delle parole e i suoi metodi.

use im::HashMap;
use std::error::Error;

/// Enumerazione delle regole di vincolo per le ricerche delle parole.
#[derive(Debug, Clone, PartialEq)]
pub enum Rule {
    Diversity(u32),
    Equality(Vec<u32>), // u32 è index nella string, es: "123133" -> per 1: equality([4,5])
}

/// Struttura che contiene le regole di vincolo per le ricerche delle parole.
#[derive(Debug, Clone)]
pub struct Rules {
    pub rules: HashMap<u32, Rule>,
}

impl Rules {
    /// Data una maschera es("12313"), crea le regole per
    /// filtrare le parole nella ricerca.
    ///
    /// # Arguments
    /// * `mask` - La maschera da cui creare le regole.
    ///
    /// # Returns
    /// Ok oppure Error
    pub fn create_rules_from_mask(&mut self, mask: &str) -> Result<(), Box<dyn Error>> {
        // Dato una mask con numeri, creare l'hashmap delle regole.
        // La mask deve essere nel formato: "123341789" come esempio.
        for (idx, c) in mask.chars().enumerate() {
            if let Some(digit) = c.to_digit(10) {
                if !self.rules.contains_key(&digit) {
                    self.rules.insert(digit, Rule::Diversity(idx as u32));
                } else {
                    self.rules
                        .entry(digit)
                        .and_modify(|rule| {
                            if let Rule::Equality(indices) = rule {
                                // Se la regola è già di tipo Equality, aggiunge l'indice.
                                indices.push(idx as u32);
                            } else {
                                // Altrimenti, sovrascrive la regola esistente con una nuova.
                                *rule = Rule::Equality(vec![idx as u32]);
                            }
                        })
                        .or_insert_with(|| {
                            // Se non esiste alcuna regola per `digit`, ne crea una nuova.
                            Rule::Equality(vec![idx as u32])
                        });
                }
            } else {
                Err("Errore nella maschera")?
            }
        }
        // dbg!(&self.rules);
        Ok(())
    }
}

/// Vista indicizzabile di una parola:
/// - Bytes per ASCII (velocissima, O(1))
/// - Vec<char> per Unicode (O(1) dopo la costruzione una tantum)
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
    pub fn char_at(&self, idx: usize) -> Option<char> {
        match self {
            WordView::Bytes(b) => b.get(idx).map(|&u| u as char), // sicuro perché ASCII
            WordView::Chars(v) => v.get(idx).copied(),
        }
    }
}
