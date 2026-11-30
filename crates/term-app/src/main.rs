#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod theme;
mod ui;

use app::WastonApp;
use eframe::egui;

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--version" || a == "-V") {
        println!("waston {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!(
            "Waston {} — Terminal nativa de Windows en Rust con panel Uso de agentes\n\nOpciones:\n  --cwd <RUTA>  Abrir la primera pestaña en la carpeta indicada\n  --demo        Iniciar con datos de ejemplo en el panel Uso de agentes\n  -V, --version Mostrar versión\n  -h, --help    Mostrar esta ayuda",
            env!("CARGO_PKG_VERSION")
        );
        return Ok(());
    }

    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("warn")),
        )
        .init();

    let force_demo = args.iter().any(|a| a == "--demo");
    let cli_cwd = parse_cli_cwd(&args);

    let native_options = eframe::NativeOptions {
        renderer: eframe::Renderer::Wgpu,
        viewport: egui::ViewportBuilder::default()
            .with_title("Waston")
            .with_icon(theme::waston_app_icon())
            .with_inner_size([1360.0, 820.0])
            .with_min_inner_size([860.0, 560.0])
            .with_decorations(false)
            .with_resizable(true)
            .with_transparent(false),
        ..Default::default()
    };

    eframe::run_native(
        "Waston",
        native_options,
        Box::new(move |cc| Ok(Box::new(WastonApp::new(cc, force_demo, cli_cwd)))),
    )
}

fn parse_cli_cwd(args: &[String]) -> Option<std::path::PathBuf> {
    let mut i = 1;
    while i < args.len() {
        let arg = &args[i];
        if arg == "--cwd" || arg == "-d" {
            if let Some(val) = args.get(i + 1) {
                let p = std::path::PathBuf::from(val.trim_matches('"'));
                if p.is_dir() {
                    return Some(p);
                }
            }
            i += 2;
            continue;
        }
        if let Some(val) = arg.strip_prefix("--cwd=") {
            let p = std::path::PathBuf::from(val.trim_matches('"'));
            if p.is_dir() {
                return Some(p);
            }
        } else if !arg.starts_with('-') {
            let p = std::path::PathBuf::from(arg.trim_matches('"'));
            if p.is_dir() {
                return Some(p);
            }
        }
        i += 1;
    }
    None
}
