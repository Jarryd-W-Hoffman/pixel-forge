mod anim;
mod app;
mod canvas;
mod devshot;
mod dialogs;
mod document;
mod edit;
mod files;
mod history;
mod icons;
mod io;
mod palette;
mod panels;
mod raster;
mod selection;
mod settings;
mod timeline;
mod tools;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("Pixel Forge")
            .with_app_id("pixel-forge")
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([800.0, 500.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Pixel Forge",
        options,
        Box::new(|cc| Ok(Box::new(app::App::new(cc)))),
    )
}
