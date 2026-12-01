use crate::preprocess::{preprocess_epub, PreprocessOptions, ResolvedLanguage};
use anyhow::{Context, Result};
use epub3_kindle::common::{ConvertOptions, OutputFormat};
use epub3_kindle::memory;
use std::path::Path;

pub struct ConversionReport {
    pub detected_language: ResolvedLanguage,
    pub output_bytes: usize,
}

pub fn convert_epub_to_azw3(
    input_path: &Path,
    output_path: &Path,
    preprocess_opts: &PreprocessOptions,
) -> Result<ConversionReport> {
    let raw_epub = std::fs::read(input_path)
        .with_context(|| format!("Failed to read input EPUB: {}", input_path.display()))?;

    let prepared = preprocess_epub(&raw_epub, preprocess_opts)
        .context("Failed while preprocessing EPUB for language/RTL support")?;

    let kindle_opts = ConvertOptions {
        format: OutputFormat::Azw3,
        ..ConvertOptions::default()
    };

    let azw3_bytes = memory::convert(&prepared.epub_bytes, &kindle_opts)
        .map_err(|e| anyhow::anyhow!("AZW3 conversion failed: {e}"))?;

    std::fs::write(output_path, &azw3_bytes)
        .with_context(|| format!("Failed to write AZW3 file: {}", output_path.display()))?;

    Ok(ConversionReport {
        detected_language: prepared.detected_language,
        output_bytes: azw3_bytes.len(),
    })
}