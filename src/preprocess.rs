use anyhow::{anyhow, Context, Result};
use regex::Regex;
use std::collections::HashMap;
use std::io::{Cursor, Read, Write};
use std::path::{Component, Path, PathBuf};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LanguageMode {
    Auto,
    Persian,
    English,
}

#[derive(Debug, Clone)]
pub struct PreprocessOptions {
    pub language: LanguageMode,
    pub normalize_persian_chars: bool,
    pub embed_font_path: Option<PathBuf>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResolvedLanguage {
    Persian,
    English,
}

pub struct PreprocessResult {
    pub epub_bytes: Vec<u8>,
    pub detected_language: ResolvedLanguage,
}

pub fn preprocess_epub(input_bytes: &[u8], opts: &PreprocessOptions) -> Result<PreprocessResult> {
    let mut archive =
        ZipArchive::new(Cursor::new(input_bytes)).context("Input is not a valid EPUB/ZIP file")?;

    let mut files: HashMap<String, Vec<u8>> = HashMap::new();
    let mut order: Vec<String> = Vec::new();

    for i in 0..archive.len() {
        let mut entry = archive.by_index(i)?;
        if entry.is_dir() {
            continue;
        }
        let name = entry.name().replace('\\', "/");
        let mut buf = Vec::with_capacity(entry.size() as usize);
        entry.read_to_end(&mut buf)?;
        order.push(name.clone());
        files.insert(name, buf);
    }

    let opf_path = find_opf_path(&files)?;
    let opf_dir = Path::new(&opf_path)
        .parent()
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .unwrap_or_default();

    let opf_xml = String::from_utf8(
        files
            .get(&opf_path)
            .ok_or_else(|| anyhow!("Missing OPF file: {opf_path}"))?
            .clone(),
    )
    .context("OPF file is not valid UTF-8")?;

    let resolved_lang = match opts.language {
        LanguageMode::Persian => ResolvedLanguage::Persian,
        LanguageMode::English => ResolvedLanguage::English,
        LanguageMode::Auto => detect_language(&opf_xml, &files),
    };

    let mut embedded_font_rel_to_opf: Option<(String, String)> = None;
    let mut embedded_font_full_path: Option<String> = None;

    if let Some(font_path) = &opts.embed_font_path {
        let font_bytes = std::fs::read(font_path)
            .with_context(|| format!("Failed to read font file: {}", font_path.display()))?;
        let ext = font_path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("ttf")
            .to_ascii_lowercase();
        let (filename, media_type) = match ext.as_str() {
            "otf" => ("embedded_book_font.otf", "font/otf"),
            "woff" => ("embedded_book_font.woff", "font/woff"),
            "woff2" => ("embedded_book_font.woff2", "font/woff2"),
            _ => ("embedded_book_font.ttf", "font/ttf"),
        };

        let href = format!("fonts/{filename}");
        let full_path = join_zip_path(&opf_dir, &href);
        if !files.contains_key(&full_path) {
            order.push(full_path.clone());
        }
        files.insert(full_path.clone(), font_bytes);
        embedded_font_rel_to_opf = Some((href, media_type.to_string()));
        embedded_font_full_path = Some(full_path);
    }

    let updated_opf = patch_opf(&opf_xml, resolved_lang, embedded_font_rel_to_opf.as_ref());
    files.insert(opf_path.clone(), updated_opf.into_bytes());

    for name in &order {
        let lower = name.to_ascii_lowercase();
        if lower.ends_with(".xhtml") || lower.ends_with(".html") || lower.ends_with(".htm") {
            if let Some(raw) = files.get(name) {
                let mut text = String::from_utf8_lossy(raw).into_owned();

                if resolved_lang == ResolvedLanguage::Persian && opts.normalize_persian_chars {
                    text = normalize_persian_outside_tags(&text);
                }

                let css_block = build_injected_css(
                    resolved_lang,
                    name,
                    embedded_font_full_path.as_deref(),
                );
                text = patch_xhtml(&text, resolved_lang, &css_block);
                files.insert(name.clone(), text.into_bytes());
            }
        }
    }

    let epub_bytes = repack_epub(&order, &files)?;
    Ok(PreprocessResult {
        epub_bytes,
        detected_language: resolved_lang,
    })
}

fn find_opf_path(files: &HashMap<String, Vec<u8>>) -> Result<String> {
    if let Some(container_bytes) = files.get("META-INF/container.xml") {
        let xml = String::from_utf8_lossy(container_bytes);
        let re = Regex::new(r#"full-path\s*=\s*["']([^"']+)["']"#).unwrap();
        if let Some(caps) = re.captures(&xml) {
            return Ok(caps[1].to_string());
        }
    }
    files
        .keys()
        .find(|k| k.to_ascii_lowercase().ends_with(".opf"))
        .cloned()
        .ok_or_else(|| anyhow!("Could not locate .opf package document in EPUB"))
}

fn detect_language(opf_xml: &str, files: &HashMap<String, Vec<u8>>) -> ResolvedLanguage {
    let lang_re = Regex::new(r"(?is)<dc:language[^>]*>\s*([^<\s]+)").unwrap();
    if let Some(caps) = lang_re.captures(opf_xml) {
        let code = caps[1].to_ascii_lowercase();
        if code.starts_with("fa")
            || code.starts_with("per")
            || code.starts_with("fas")
            || code.starts_with("ar")
            || code.starts_with("ur")
        {
            return ResolvedLanguage::Persian;
        }
        if code.starts_with("en") {
            let (rtl_count, latin_count) = sample_script_counts(files);
            if rtl_count > latin_count {
                return ResolvedLanguage::Persian;
            }
            return ResolvedLanguage::English;
        }
    }

    let (rtl_count, latin_count) = sample_script_counts(files);
    if rtl_count > latin_count / 3 && rtl_count > 30 {
        ResolvedLanguage::Persian
    } else {
        ResolvedLanguage::English
    }
}

fn sample_script_counts(files: &HashMap<String, Vec<u8>>) -> (usize, usize) {
    let mut rtl = 0usize;
    let mut latin = 0usize;

    for (name, bytes) in files {
        let lower = name.to_ascii_lowercase();
        if !(lower.ends_with(".xhtml") || lower.ends_with(".html") || lower.ends_with(".htm")) {
            continue;
        }
        let text = String::from_utf8_lossy(bytes);
        let mut in_tag = false;
        for ch in text.chars() {
            match ch {
                '<' => in_tag = true,
                '>' => in_tag = false,
                _ if !in_tag => {
                    let cp = ch as u32;
                    if (0x0600..=0x06FF).contains(&cp)
                        || (0xFB50..=0xFDFF).contains(&cp)
                        || (0xFE70..=0xFEFF).contains(&cp)
                    {
                        rtl += 1;
                    } else if ch.is_ascii_alphabetic() {
                        latin += 1;
                    }
                }
                _ => {}
            }
            if rtl + latin > 10_000 {
                return (rtl, latin);
            }
        }
    }
    (rtl, latin)
}

fn patch_opf(
    opf_xml: &str,
    lang: ResolvedLanguage,
    embedded_font: Option<&(String, String)>,
) -> String {
    let mut out = opf_xml.to_string();

    let ppd = match lang {
        ResolvedLanguage::Persian => "rtl",
        ResolvedLanguage::English => "ltr",
    };
    let spine_ppd_re = Regex::new(r#"page-progression-direction\s*=\s*["'][^"']*["']"#).unwrap();
    let spine_tag_re = Regex::new(r"(?i)<spine\b([^>]*)>").unwrap();

    if let Some(caps) = spine_tag_re.captures(&out) {
        let full = caps.get(0).unwrap().as_str();
        let attrs = &caps[1];
        let replacement = if spine_ppd_re.is_match(attrs) {
            spine_ppd_re
                .replace(full, format!(r#"page-progression-direction="{ppd}""#))
                .into_owned()
        } else {
            format!(r#"<spine{attrs} page-progression-direction="{ppd}">"#)
        };
        out = out.replacen(full, &replacement, 1);
    }

    if lang == ResolvedLanguage::Persian && !out.contains("primary-writing-mode") {
        let meta_close_re = Regex::new(r"(?i)</metadata>").unwrap();
        out = meta_close_re
            .replace(
                &out,
                "  <meta name=\"primary-writing-mode\" content=\"horizontal-rl\"/>\n  </metadata>",
            )
            .into_owned();
    }

    if let Some((href, media_type)) = embedded_font {
        if !out.contains("id=\"epub2azw3-custom-font\"") {
            let manifest_close_re = Regex::new(r"(?i)</manifest>").unwrap();
            let item = format!(
                "  <item id=\"epub2azw3-custom-font\" href=\"{href}\" media-type=\"{media_type}\"/>\n  </manifest>"
            );
            out = manifest_close_re.replace(&out, item).into_owned();
        }
    }

    out
}

fn patch_xhtml(xhtml: &str, lang: ResolvedLanguage, css_block: &str) -> String {
    let mut out = xhtml.to_string();
    let (dir, lang_code) = match lang {
        ResolvedLanguage::Persian => ("rtl", "fa"),
        ResolvedLanguage::English => ("ltr", "en"),
    };

    let html_re = Regex::new(r"(?i)<html\b([^>]*)>").unwrap();
    if let Some(caps) = html_re.captures(&out) {
        let full = caps.get(0).unwrap().as_str().to_string();
        let mut attrs = caps[1].to_string();
        if !attrs.to_ascii_lowercase().contains("dir=") {
            attrs.push_str(&format!(r#" dir="{dir}""#));
        }
        if !attrs.to_ascii_lowercase().contains("xml:lang=") {
            attrs.push_str(&format!(r#" xml:lang="{lang_code}""#));
        }
        out = out.replacen(&full, &format!("<html{attrs}>"), 1);
    }

    let body_re = Regex::new(r"(?i)<body\b([^>]*)>").unwrap();
    if let Some(caps) = body_re.captures(&out) {
        let full = caps.get(0).unwrap().as_str().to_string();
        let mut attrs = caps[1].to_string();
        if !attrs.to_ascii_lowercase().contains("dir=") {
            attrs.push_str(&format!(r#" dir="{dir}""#));
        }
        out = out.replacen(&full, &format!("<body{attrs}>"), 1);
    }

    if !css_block.is_empty() {
        let head_close_re = Regex::new(r"(?i)</head>").unwrap();
        let style_tag = format!("<style type=\"text/css\">\n{css_block}\n</style>\n</head>");
        if head_close_re.is_match(&out) {
            out = head_close_re.replace(&out, style_tag).into_owned();
        }
    }

    out
}

fn build_injected_css(
    lang: ResolvedLanguage,
    xhtml_zip_path: &str,
    embedded_font_zip_path: Option<&str>,
) -> String {
    let mut css = String::new();

    if let Some(font_zip_path) = embedded_font_zip_path {
        let rel_font = compute_relative_path(xhtml_zip_path, font_zip_path);
        css.push_str(&format!(
            "@font-face {{\n  font-family: 'CustomBookFont';\n  src: url('{rel_font}');\n}}\n"
        ));
    }

    match lang {
        ResolvedLanguage::Persian => {
            css.push_str("html, body {\n  direction: rtl;\n  text-align: right;\n");
            if embedded_font_zip_path.is_some() {
                css.push_str("  font-family: 'CustomBookFont', sans-serif;\n");
            }
            css.push_str("}\n");
            css.push_str(
                "code, pre, .ltr {\n  direction: ltr;\n  unicode-bidi: embed;\n  text-align: left;\n}\n",
            );
        }
        ResolvedLanguage::English => {
            css.push_str("html, body {\n  direction: ltr;\n");
            if embedded_font_zip_path.is_some() {
                css.push_str("  font-family: 'CustomBookFont', serif;\n");
            }
            css.push_str("}\n");
        }
    }

    css
}

fn normalize_persian_outside_tags(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut in_tag = false;
    let mut in_entity = false;

    for ch in input.chars() {
        match ch {
            '<' => {
                in_tag = true;
                out.push(ch);
            }
            '>' => {
                in_tag = false;
                out.push(ch);
            }
            '&' if !in_tag => {
                in_entity = true;
                out.push(ch);
            }
            ';' if in_entity => {
                in_entity = false;
                out.push(ch);
            }
            _ if !in_tag && !in_entity => match ch {
                '\u{064A}' | '\u{0649}' => out.push('\u{06CC}'),
                '\u{0643}' => out.push('\u{06A9}'),
                _ => out.push(ch),
            },
            _ => out.push(ch),
        }
    }
    out
}

fn repack_epub(order: &[String], files: &HashMap<String, Vec<u8>>) -> Result<Vec<u8>> {
    let mut cursor = Cursor::new(Vec::new());
    {
        let mut writer = ZipWriter::new(&mut cursor);

        let mimetype_bytes = files
            .get("mimetype")
            .cloned()
            .unwrap_or_else(|| b"application/epub+zip".to_vec());
        writer.start_file(
            "mimetype",
            SimpleFileOptions::default().compression_method(CompressionMethod::Stored),
        )?;
        writer.write_all(&mimetype_bytes)?;

        let deflated = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        for name in order {
            if name == "mimetype" {
                continue;
            }
            if let Some(data) = files.get(name) {
                writer.start_file(name, deflated)?;
                writer.write_all(data)?;
            }
        }
        writer.finish()?;
    }
    Ok(cursor.into_inner())
}

fn join_zip_path(dir: &str, rel: &str) -> String {
    if dir.is_empty() {
        rel.to_string()
    } else {
        format!("{}/{}", dir.trim_end_matches('/'), rel.trim_start_matches('/'))
    }
}

fn compute_relative_path(from_file: &str, to_file: &str) -> String {
    let from_dir = Path::new(from_file).parent().unwrap_or_else(|| Path::new(""));
    let to_path = Path::new(to_file);

    let from_parts: Vec<_> = from_dir.components().collect();
    let to_parts: Vec<_> = to_path.components().collect();

    let mut common = 0;
    while common < from_parts.len()
        && common < to_parts.len()
        && from_parts[common] == to_parts[common]
    {
        common += 1;
    }

    let mut result = PathBuf::new();
    for _ in common..from_parts.len() {
        result.push(Component::ParentDir);
    }
    for part in &to_parts[common..] {
        result.push(part);
    }
    result.to_string_lossy().replace('\\', "/")
}