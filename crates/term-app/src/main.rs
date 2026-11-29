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
            "Waston {} — Terminal nativa de Windows en Rust con panel Uso de agentes\n\nOpciones:\n  --demo       Iniciar con datos de ejemplo en el panel Uso de agentes\n  -V, --version Mostrar versión\n  -h, --help    Mostrar esta ayuda",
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
        Box::new(move |cc| Ok(Box::new(WastonApp::new(cc, force_demo)))),
    )
}
