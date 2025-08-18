use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
use tracing::info;
use dialoguer::{Input, Confirm, theme::ColorfulTheme};
use std::path::{Path, PathBuf};
use imageproc::contrast::otsu_level;
use imageproc::contrast::adaptive_threshold;
use image::GrayImage;



fn default_output_name(input: &str) -> String {
    let p = PathBuf::from(input);
    let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("out");
    format!("{stem}_bin.png")
}


fn main() -> Result<(), Box<dyn std::error::Error>> {
    let env_filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| "Crosswords=debug".into());

    tracing_subscriber::registry()
        .with(env_filter)
        .with(tracing_subscriber::fmt::layer())
        .init();

    info!("Logger initialized");

    let theme = ColorfulTheme::default();

    // Prompt percorso input
    let input_path: String = Input::with_theme(&theme)
        .with_prompt("Percorso immagine input")
        .validate_with(|s: &String| -> Result<(), &str> {
            if Path::new(s).is_file() { Ok(()) } else { Err("File non trovato") }
        })
        .interact_text()?;

    // Output suggerito
    let suggested = default_output_name(&input_path);
    dbg!(&suggested);
    let output_path: String = Input::with_theme(&theme)
        .with_prompt("Percorso output")
        .default(suggested.clone())
        .interact_text()?;


    // Modalità (g = globale regolabile, a = adattiva)
    let mode: String = Input::with_theme(&theme)
        .with_prompt("Modalita' (g=globale, a=adapt)")
        .default("g".into())
        .validate_with(|m: &String| {
            if ["g","a"].contains(&m.as_str()) { Ok(()) } else { Err("Usa g oppure a") }
        })
        .interact_text()?;

    // Offset (per globale)
    let offset: u8 = if mode == "g" {
        Input::with_theme(&theme)
            .with_prompt("Offset da sottrarre alla soglia Otsu (0=nessuno)")
            .default(10u8)
            .interact_text()?
    } else { 0 };

    if !Confirm::with_theme(&theme)
        .with_prompt("Procedo alla binarizzazione?")
        .default(true)
        .interact()?
    {
        info!("Operazione annullata");
        return Ok(());
    }

    // Caricamento
    let img = image::open(&input_path)?;
    let mut gray = img.to_luma8();

    // (Opzionale) leggero blur per stabilizzare (sigma piccolo)
    // use image::imageops::blur;
    // let blurred = blur(&DynamicImage::ImageLuma8(gray.clone()), 0.6).to_luma8();
    // gray = blurred;

    let bin: GrayImage = if mode == "g" {
        // Soglia globale regolabile
        let level = otsu_level(&gray);
        let adj = level.saturating_sub(offset);
        for p in gray.pixels_mut() {
            // >= per preservare toni appena sopra la soglia
            p[0] = if p[0] >= adj { 255 } else { 0 };
        }
        info!(soglia_originale = level, soglia_usata = adj, "Binarizzazione globale");
        gray
    } else {
        // Adaptive: block_radius controlla dimensione finestra locale (r ~ 8..20)
        // c: valore sottratto alla media locale (piu' alto => output piu' chiaro)
        let r: u32 = Input::with_theme(&theme)
            .with_prompt("Raggio finestra locale (es 12)")
            .default(12)
            .interact_text()?;
        let c: i32 = Input::with_theme(&theme)
            .with_prompt("Offset C (es 5)")
            .default(5)
            .interact_text()?;
        let img_adapt = adaptive_threshold(&gray, r);
        info!(r, c, "Binarizzazione adattiva");
        img_adapt
    };

    // (Opzionale) dilatazione per recuperare linee sottili
    // use imageproc::morphology::dilate;
    // let kernel = vec![
    //     vec![1u8,1,1],
    //     vec![1,1,1],
    //     vec![1,1,1],
    // ];
    // let bin = dilate(&bin, &kernel);

    bin.save(&output_path)?;
    info!("Binarizzazione completata, output salvato in {}", output_path);

    Ok(())
}
