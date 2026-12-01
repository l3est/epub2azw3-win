// Uncomment for a pure GUI release .exe with no console window:
// #![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod converter;
mod preprocess;

use converter::convert_epub_to_azw3;
use eframe::egui;
use preprocess::{LanguageMode, PreprocessOptions, ResolvedLanguage};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();

    if args.len() > 1 {
        if let Err(err) = run_cli(&args[1..]) {
            eprintln!("Error: {err:#}");
            std::process::exit(1);
        }
        return Ok(());
    }

    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([560.0, 420.0])
            .with_min_inner_size([460.0, 360.0])
            .with_drag_and_drop(true),
        ..Default::default()
    };

    eframe::run_native(
        "EPUB to AZW3 Converter (Persian / English)",
        native_options,
        Box::new(|_cc| Ok(Box::new(ConverterApp::default()))),
    )
}

fn run_cli(args: &[String]) -> anyhow::Result<()> {
    let mut input: Option<PathBuf> = None;
    let mut output: Option<PathBuf> = None;
    let mut language = LanguageMode::Auto;
    let mut embed_font_path: Option<PathBuf> = None;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--persian" | "--fa" => language = LanguageMode::Persian,
            "--english" | "--en" => language = LanguageMode::English,
            "--font" => {
                i += 1;
                if let Some(p) = args.get(i) {
                    embed_font_path = Some(PathBuf::from(p));
                }
            }
            val if input.is_none() => input = Some(PathBuf::from(val)),
            val if output.is_none() => output = Some(PathBuf::from(val)),
            _ => {}
        }
        i += 1;
    }

    let input = input.ok_or_else(|| {
        anyhow::anyhow!(
            "Usage: epub2azw3-win <input.epub> [output.azw3] [--persian|--english] [--font font.ttf]"
        )
    })?;
    let output = output.unwrap_or_else(|| input.with_extension("azw3"));

    let opts = PreprocessOptions {
        language,
        normalize_persian_chars: true,
        embed_font_path,
    };

    let report = convert_epub_to_azw3(&input, &output, &opts)?;
    println!(
        "Converted '{}' -> '{}' ({:.1} KB, language: {:?})",
        input.display(),
        output.display(),
        report.output_bytes as f64 / 1024.0,
        report.detected_language
    );
    Ok(())
}

struct ConverterApp {
    input_path: Option<PathBuf>,
    output_path: Option<PathBuf>,
    font_path: Option<PathBuf>,
    language: LanguageMode,
    normalize_persian: bool,
    status: String,
    is_converting: bool,
    rx: Option<Receiver<Result<String, String>>>,
}

impl Default for ConverterApp {
    fn default() -> Self {
        Self {
            input_path: None,
            output_path: None,
            font_path: None,
            language: LanguageMode::Auto,
            normalize_persian: true,
            status: "Drop an .epub file here or click Browse to begin.".to_string(),
            is_converting: false,
            rx: None,
        }
    }
}

impl ConverterApp {
    fn start_conversion(&mut self) {
        let Some(input) = self.input_path.clone() else {
            self.status = "Select an input EPUB file first.".to_string();
            return;
        };
        let output = self
            .output_path
            .clone()
            .unwrap_or_else(|| input.with_extension("azw3"));

        let opts = PreprocessOptions {
            language: self.language,
            normalize_persian_chars: self.normalize_persian,
            embed_font_path: self.font_path.clone(),
        };

        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        self.is_converting = true;
        self.status = "Converting EPUB to AZW3...".to_string();

        std::thread::spawn(move || {
            let result = convert_epub_to_azw3(&input, &output, &opts).map(|report| {
                let lang_label = match report.detected_language {
                    ResolvedLanguage::Persian => "Persian (RTL)",
                    ResolvedLanguage::English => "English (LTR)",
                };
                format!(
                    "Done! Saved {} ({:.1} KB)\nMode: {}",
                    output.display(),
                    report.output_bytes as f64 / 1024.0,
                    lang_label,
                )
            });
            let _ = tx.send(result.map_err(|e| format!("Conversion failed: {e:#}")));
        });
    }
}

impl eframe::App for ConverterApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        if let Some(rx) = &self.rx {
            if let Ok(msg) = rx.try_recv() {
                self.status = match msg {
                    Ok(ok) => ok,
                    Err(err) => err,
                };
                self.is_converting = false;
                self.rx = None;
            }
        }

        ui.ctx().input(|i| {
            if let Some(dropped) = i.raw.dropped_files.first() {
                let path = dropped.path();
                let ext = path
                    .extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or("")
                    .to_ascii_lowercase();
                if ext == "epub" {
                    self.input_path = Some(path.to_path_buf());
                    self.output_path = Some(path.with_extension("azw3"));
                    self.status = format!("Loaded: {}", path.display());
                } else if matches!(ext.as_str(), "ttf" | "otf" | "woff" | "woff2") {
                    self.font_path = Some(path.to_path_buf());
                    self.status = format!("Selected font: {}", path.display());
                }
            }
        });

        egui::CentralPanel::default().show(ui, |ui| {
            ui.heading("EPUB to AZW3 Converter");
            ui.label("Supports Persian (RTL) and English (LTR) Kindle eBooks");
            ui.add_space(10.0);

            ui.horizontal(|ui| {
                ui.label("Input EPUB:");
                if ui.button("Browse...").clicked() {
                    if let Some(path) = rfd::FileDialog::new()
                        .add_filter("EPUB eBook", &["epub"])
                        .pick_file()
                    {
                        self.output_path = Some(path.with_extension("azw3"));
                        self.input_path = Some(path);
                    }
                }
            });
            ui.monospace(
                self.input_path
                    .as_ref()
                    .map(|p| p.display().to_string())
                    .unwrap_or_else(|| "None selected (or drag & drop .epub here)".into()),
            );

            ui.add_space(8.0);

            ui.horizontal(|ui| {
                ui.label("Output AZW3:");
                if ui.button("Save As...").clicked() {
                    if let Some(path) = rfd::FileDialog::new()
                        .add_filter("Kindle AZW3", &["azw3"])
                        .save_file()
                    {
                        self.output_path = Some(path);
                    }
                }
            });
            ui.monospace(
                self.output_path
                    .as_ref()
                    .map(|p| p.display().to_string())
                    .unwrap_or_else(|| "Defaults to input filename with .azw3".into()),
            );

            ui.add_space(8.0);

            ui.horizontal(|ui| {
                ui.label("Embed Font (Optional, e.g. Vazirmatn.ttf):");
                if ui.button("Select Font...").clicked() {
                    if let Some(path) = rfd::FileDialog::new()
                        .add_filter("Font Files", &["ttf", "otf", "woff", "woff2"])
                        .pick_file()
                    {
                        self.font_path = Some(path);
                    }
                }
                if self.font_path.is_some() && ui.button("Clear").clicked() {
                    self.font_path = None;
                }
            });
            if let Some(fp) = &self.font_path {
                ui.monospace(fp.display().to_string());
            }

            ui.separator();

            ui.horizontal(|ui| {
                ui.label("Language / Direction:");
                ui.radio_value(&mut self.language, LanguageMode::Auto, "Auto-Detect");
                ui.radio_value(&mut self.language, LanguageMode::Persian, "Persian (RTL)");
                ui.radio_value(&mut self.language, LanguageMode::English, "English (LTR)");
            });

            ui.checkbox(
                &mut self.normalize_persian,
                "Normalize Arabic Yeh/Kaf (ي/ك -> ی/ک) for Persian text",
            );

            ui.add_space(12.0);

            ui.add_enabled_ui(!self.is_converting && self.input_path.is_some(), |ui| {
                if ui
                    .add_sized([180.0, 34.0], egui::Button::new("Convert to AZW3"))
                    .clicked()
                {
                    self.start_conversion();
                }
            });

            if self.is_converting {
                ui.spinner();
                ui.ctx().request_repaint();
            }

            ui.add_space(10.0);
            ui.separator();
            ui.label(&self.status);
        });
    }
}