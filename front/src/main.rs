mod app;

fn main() -> eframe::Result<()> {
    eframe::run_native(
        "RustiDoc",
        eframe::NativeOptions::default(),
        Box::new(|_| Box::new(app::FrontApp::new())),
    )
}
