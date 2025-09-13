use std::collections::HashSet;
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::sync::Arc;

use criterion::{BenchmarkId, Criterion, black_box, criterion_group, criterion_main};

// Importa la libreria del crate per usare `Dictionary`.
// NOTA: Il nome del crate corrisponde al campo `name` in Cargo.toml.
// In questo progetto è "Crosswords".
use crosswords::Dictionary;
const DICT_PATH: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/resources/660000_parole_italiane.txt"
);

// Carica il dizionario in modo sincrono per utilizzarlo nei benchmark.
// Evitiamo l'API async qui per semplicità e per non misurare l'I/O.
fn load_dictionary_from_file_sync(path: &str) -> Dictionary {
    let file = File::open(path)
        .unwrap_or_else(|e| panic!("Impossibile aprire il file del dizionario {path}: {e}"));
    let reader = BufReader::new(file);

    let mut set = HashSet::new();
    for line in reader.lines().flatten() {
        let w = line.trim();
        if !w.is_empty() {
            // Manteniamo le parole così come sono nel file.
            // Se necessario, si può normalizzare con to_ascii_lowercase().
            set.insert(w.to_string());
        }
    }

    Dictionary {
        words: Arc::new(set),
        file_path: None,
    }
}

fn bench_find_words_with_constraints(c: &mut Criterion) {
    // Setup: carica il dizionario UNA SOLA VOLTA, non misurato nel benchmark.
    let dictionary = load_dictionary_from_file_sync(DICT_PATH);

    // Maschere di vincoli di complessità diversa
    let masks: Vec<(&str, &str)> = vec![
        ("mask_7_ricorrenze", "ABCAACD"), // equivalente di "1231334"
        ("mask_7_tutti_diversi", "ABCDEFG"),
        ("mask_7_tutti_uguali", "AAAAAAA"),
        ("mask_8_alternata", "ABABABAB"),
        ("mask_8_ibrida", "ABCADBEF"),
        ("mask_10_mista", "ABCDEABCDE"),
    ];

    let mut group = c.benchmark_group("find_words_with_constraints");
    // Riduciamo la sample size per accelerare l'esecuzione del benchmark su dizionari molto grandi.
    group.sample_size(30);

    for (name, mask) in masks {
        // Seriale
        group.bench_with_input(BenchmarkId::new("serial", name), &mask, |b, &m| {
            b.iter(|| {
                let res = dictionary
                    .find_words_with_constraints(black_box(m))
                    .expect("Ricerca fallita");
                black_box(res.len());
            });
        });

        // Parallelo (Rayon)
        group.bench_with_input(BenchmarkId::new("parallel", name), &mask, |b, &m| {
            b.iter(|| {
                let res = dictionary
                    .find_words_with_constraints_par(black_box(m))
                    .expect("Ricerca fallita");
                black_box(res.len());
            });
        });
    }

    group.finish();
}

criterion_group!(benches, bench_find_words_with_constraints);
criterion_main!(benches);
