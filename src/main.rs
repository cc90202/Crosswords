use dialoguer::Confirm;
use dialoguer::theme::ColorfulTheme;
use tracing::info;
use tracing_subscriber::{EnvFilter, layer::SubscriberExt, util::SubscriberInitExt};

mod constants;
mod crossword;
mod dictionary;

use crossword::Crossword;
use crossword::ask_dimension;
use dictionary::Dictionary;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Inizializza il logger
    let env_filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| "Crosswords=info".into());
    tracing_subscriber::registry()
        .with(env_filter)
        .with(tracing_subscriber::fmt::layer())
        .init();

    info!("Welcome to Parole Crociate Crittografate!");

    // Carica il dizionario di parole italiane
    info!("Carico dizionario...");
    let mut dictionary = Dictionary::default();
    dictionary
        .load_from_file("resources/660000_parole_italiane.txt")
        .await?;
    info!("Dizionario caricato con {}", dictionary.count());

    let mut crossword = Crossword::default();

    // Chiede se si vuole caricare uno schema da file
    if Confirm::with_theme(&ColorfulTheme::default())
        .with_prompt("Caricare uno schema da file?")
        .default(false)
        .interact()?
    {
        // Chiede il percorso del file
        let file_path = dialoguer::Input::<String>::with_theme(&ColorfulTheme::default())
            .with_prompt("Inserisci il percorso del file dello schema")
            .interact_text()?;

        // Carica lo schema dal file
        info!("Carico schema da {}", file_path);
        // let crossword = Crossword::load_from_file(&file_path, &dictionary).await?;
        crossword.populate_from_file(&file_path).await?;
    } else {
        let theme = ColorfulTheme::default();
        let rows = ask_dimension("Quante righe", &theme)?;
        let cols = ask_dimension("Quante colonne", &theme)?;

        crossword.set_rows(rows)?;
        crossword.set_cols(cols)?;

        if !Confirm::with_theme(&theme)
            .with_prompt("Procedo con gli inserimenti?")
            .default(true)
            .interact()?
        {
            info!("Annullato");
            return Err(Box::from("Operazione annullata dall'utente"));
        }

        // Chiediamo per ogni riga, per ogni colonna di inserire il codice numerico della lettera ed
        // eventualmente una lettera
        crossword.populate_grid()?;
    }

    println!("{crossword}");

    // Riempie con le prime lettere fornite
    crossword.fill_with_provided_letters()?;
    println!();
    println!("{crossword}");

    let _words = crossword.extract_words();
    crossword.debug_print_words();

    let pattern = crossword.find_words_with_strong_patterns();
    for p in &pattern {
        println!("Pattern: {}", crossword.get_word_pattern_as_string(p));
    }

    let shortest = crossword.find_patterns(&dictionary).await;
    dbg!(shortest);

    // // per pattern troviamo le parole nel dizionario
    // for p in &pattern {
    //     let matches = dictionary.find_matches_for_pattern(&crossword.get_word_pattern_as_string(&p)).await?;
    //     for m in matches {
    //         println!("Parola trovata: {}", m);
    //     }
    // }

    // println!();
    // let filtered_words = crossword.filter_words_with_consecutive_numbers(&pattern);
    // for p in &filtered_words {
    //     println!(
    //         "Pattern filtrato: {}",
    //         crossword.get_word_pattern_as_string(p)
    //     );
    // }
    //
    // let mut patterns = vec![];
    //
    // for word in &filtered_words {
    //     let display_pattern = crossword.get_word_pattern_as_string(word);
    //
    //     // Genera il pattern e i vincoli di uguaglianza
    //     let (base_pattern, constraints) = crossword.get_word_pattern_and_constraints(word);
    //
    //     patterns.push((base_pattern, constraints, display_pattern));
    // }
    //
    // let mut matching_words = vec![];
    // for (base_pattern, constraints, display_pattern) in &patterns {
    //     println!(
    //         "Pattern: {} -> Regex: {}, Vincoli: {:?}",
    //         &display_pattern, &base_pattern, &constraints
    //     );
    //
    //     // Cerca nel dizionario usando il nuovo metodo
    //     match dictionary
    //         .find_matches_with_constraints(&base_pattern, &constraints)
    //         .await
    //     {
    //         Ok(matches) if !matches.is_empty() => {
    //             println!(" -> Corrispondenze trovate: {:?}", matches);
    //             matching_words.push(matches);
    //         }
    //         Ok(_) => {
    //             // Nessuna corrispondenza trovata
    //         }
    //         Err(e) => {
    //             eprintln!(" -> Errore nella ricerca con vincoli: {}", e);
    //         }
    //     }
    // }
    //
    // // cerca le parole più corte in matching_words
    // let min_len = matching_words
    //     .iter()
    //     .flat_map(|matches| matches.iter().map(|word| word.len()))
    //     .min()
    //     .unwrap_or(0);
    //
    // let shortest_words: Vec<String> = matching_words
    //     .iter()
    //     .flat_map(|matches| {
    //         matches
    //             .iter()
    //             .filter(|word| word.len() == min_len)
    //             .cloned()
    //     })
    //     .collect();
    //
    //
    // dbg!(&shortest_words);
    Ok(())
}
