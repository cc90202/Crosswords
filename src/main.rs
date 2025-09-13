use dialoguer::Confirm;
use dialoguer::theme::ColorfulTheme;
use tracing::{info, warn};
use tracing_subscriber::{EnvFilter, layer::SubscriberExt, util::SubscriberInitExt};
mod constants;
pub mod crossword;
pub mod dictionary;
mod rules;
pub mod word;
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

    info!("Benvenuti in Parole Crociate Crittografate!");

    // Carica il dizionario di parole italiane
    info!("Carico dizionario...");
    let mut dictionary = Dictionary::default();
    dictionary
        .load_from_file("resources/dizionario_ita.txt")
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

    loop {
        crossword.solve(&dictionary)?;

        let unresolved = crossword.get_unresolved_cells();
        if !unresolved.is_empty() {
            unresolved.iter().for_each(|cell| {
                warn!("Cella non risolta: [{}]", cell.number.unwrap());
            });
        }

        // Chiedi se lo schema è corretto
        if Confirm::with_theme(&ColorfulTheme::default())
            .with_prompt("Lo schema è corretto?")
            .default(true)
            .interact()?
        {
            break;
        }

        // Chiedi se si vuole aggiungere una parola
        if Confirm::with_theme(&ColorfulTheme::default())
            .with_prompt("Vuoi aggiungere una parola?")
            .default(false)
            .interact()?
        {
            let parola = dialoguer::Input::<String>::with_theme(&ColorfulTheme::default())
                .with_prompt("Inserisci la parola da aggiungere")
                .interact_text()?;
            // aggiungiamo la parola al dizionario
            dictionary.add_word(&parola)?;
            info!("Parola aggiunta: {}", parola);
        }
    }

    Ok(())
}
