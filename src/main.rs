#![windows_subsystem = "windows"]
fn main() -> eframe::Result<()> {
    let cwd = std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("/"));
    let args = match folio::cli::parse(std::env::args().skip(1), &cwd) {
        Ok(args) => args,
        Err(err) => {
            eprintln!("{err}");
            std::process::exit(2);
        }
    };
    if args.help {
        print!("{}", folio::cli::USAGE);
        return Ok(());
    }
    if args.version {
        println!("Folio {}", folio::version::full());
        return Ok(());
    }
    let title = format!("Folio {}", folio::version::full());
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title(title)
            .with_app_id("folio")
            .with_icon(eframe::icon_data::from_png_bytes(include_bytes!("../assets/folio.png"))
                .expect("bundled Folio icon must be a valid PNG"))
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([960.0, 560.0]),
        persist_window: true,
        ..Default::default()
    };
    eframe::run_native(
        // 存储位置跟着 app_id「folio」，这里的名字随版本变也不影响会话。
        "Folio",
        options,
        Box::new(move |cc| Ok(Box::new(folio::FolioApp::new(cc, args)))),
    )
}
