// benches/reduce_bench.rs
use criterion::{Criterion, criterion_group, criterion_main};
use crosswords::Crossword;
use im::{HashSet, hashset};
use std::rc::Rc;

fn bench_reduce(c: &mut Criterion) {
    let crossword = Crossword::default();
    let mapped: HashSet<String> = hashset!["abc".to_string(), "de".to_string()];
    let words = Rc::new(vec!["abcde", "ab", "de", "cde", "abc"]);

    c.bench_function("reduce", |b| {
        b.iter(|| {
            let _ = crossword.reduce(&mapped, words.clone());
        })
    });
}

fn bench_reduce_fast(c: &mut Criterion) {
    let crossword = Crossword::default();
    let mapped: HashSet<String> = hashset!["abc".to_string(), "de".to_string()];
    let words = Rc::new(vec!["abcde", "ab", "de", "cde", "abc"]);

    c.bench_function("reduce_fast", |b| {
        b.iter(|| {
            let _ = crossword.reduce_fast(&mapped, words.clone());
        })
    });
}

criterion_group!(benches, bench_reduce, bench_reduce_fast);
criterion_main!(benches);
