use dialoguer::Confirm;
use dialoguer::theme::ColorfulTheme;
use tracing::info;
use tracing_subscriber::{EnvFilter, layer::SubscriberExt, util::SubscriberInitExt};
mod constants;
mod crossword;
mod dictionary;
mod rules;
mod word;
use crossword::Crossword;
use crossword::ask_dimension;
use dictionary::Dictionary;
use mimalloc::MiMalloc;

#[global_allocator]
static GLOBAL: MiMalloc = MiMalloc;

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
    crossword.solve(&dictionary)?;

    /*

    if crossword.get_solutions().is_empty() {
        println!("Nessuna mappatura trovata.");
    } else {
        for (i, sol) in crossword.get_solutions().iter().enumerate() {
            println!("Soluzione #{}:", i + 1);
            let mut nums: Vec<_> = sol.keys().cloned().collect();
            nums.sort();
            for num in nums {
                println!(" {} -> {}", num, sol.get(&num).unwrap());
            }

            println!("Parole decifrate:");
            for word in &crossword.get_coded_words() {
                let decoded: String = word
                    .iter()
                    .map(|t| match (t.get_letter(), t.get_number()) {
                        (Some(c), _) => c,
                        (None, Some(n)) => *sol.get(&n).expect("mancante in mapping"),
                        (None, None) => '?',
                    })
                    .collect();
                println!("{}", decoded);
            }
            println!("---------------------");
        }
    }
    */
    Ok(())
}
