//! Save figure as / Save table as: one figure or table typeset on its own
//! and written as its own file. PDF and SVG stay vector; PNG and TIFF are
//! drawn at the resolution asked for, with that resolution written into
//! the file so journals' tools read the right size.

use serde_json::{Value, json};

use crate::{Engine, convert, layout, template};

/// The file formats a figure can be saved in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Format {
    Pdf,
    Svg,
    Png,
    Tiff,
}

impl Format {
    pub fn parse(name: &str) -> Option<Format> {
        match name.to_ascii_lowercase().as_str() {
            "pdf" => Some(Format::Pdf),
            "svg" => Some(Format::Svg),
            "png" => Some(Format::Png),
            "tif" | "tiff" => Some(Format::Tiff),
            _ => None,
        }
    }

    pub fn extension(self) -> &'static str {
        match self {
            Format::Pdf => "pdf",
            Format::Svg => "svg",
            Format::Png => "png",
            Format::Tiff => "tif",
        }
    }
}

/// Resolutions offered for pictures.
pub const DPI_CHOICES: [u32; 3] = [300, 600, 1200];

/// Width of the document's text (one column) in cm.
pub fn text_width_cm(l: &layout::Layout) -> f64 {
    let l = l.sanitized();
    let (w, _) = layout::paper_cm(&l.paper);
    let margins = match l.margins.as_str() {
        "narrow" => 3.6,
        "wide" => 5.8,
        _ => 5.0,
    };
    let mut text = w - margins;
    if l.columns > 1 {
        let n = l.columns as f64;
        text = (text - (n - 1.0) * 0.55) / n;
    }
    text
}

impl Engine {
    /// A figure node (picture, PDF figure, drawing or panels) without its
    /// caption, typeset on a page as big as the figure, in the document's
    /// fonts, as a file in `format` (`dpi` for PNG and TIFF).
    pub fn figure_file(
        &mut self,
        figure: &Value,
        options: &convert::Options,
        lang: &str,
        format: Format,
        dpi: u32,
    ) -> Result<Vec<u8>, String> {
        if figure["type"].as_str() != Some("figure") {
            return Err("Not a figure".into());
        }
        let width = text_width_cm(&options.layout);
        let body = convert::figure_export_body(&figure["attrs"], width)
            .ok_or("This figure has no picture to save")?;
        let raster = matches!(format, Format::Png | Format::Tiff);
        let page = format!(
            "#set page(width: auto, height: auto, margin: {}, columns: 1, header: none, footer: none, numbering: none, fill: {}, background: none, foreground: none)\n#set par.line(numbering: none)\n",
            // Drawings get a little room, so the outer lines are not cut.
            if crate::convert::drawing_of(&figure["attrs"]).is_some() {
                "3pt"
            } else {
                "0pt"
            },
            if raster { "white" } else { "none" }
        );
        let source = template::document(&format!("{page}#{body}\n"), &options.layout, lang);
        self.page_file(&source, format, dpi)
    }

    /// A table (a `tableFigure` node) with its caption and notes, as
    /// typeset in the document, as a PDF.
    pub fn table_pdf(
        &mut self,
        figure: &Value,
        options: &convert::Options,
        lang: &str,
    ) -> Result<Vec<u8>, String> {
        if figure["type"].as_str() != Some("tableFigure") {
            return Err("Not a table".into());
        }
        let mut figure = figure.clone();
        let wide = figure["attrs"]["width"].as_str() == Some("span");
        if let Some(a) = figure["attrs"].as_object_mut() {
            for k in ["landscape", "breakable", "placement"] {
                a.remove(k);
            }
            if wide {
                a.insert("width".into(), "full".into());
            }
        }
        let mut l = options.layout.clone();
        if wide {
            l.columns = 1;
        }
        let width = text_width_cm(&l);
        let doc = json!({"type": "doc", "content": [figure]});
        let options = convert::Options {
            markers: false,
            ..options.clone()
        };
        let body = format!(
            "#set page(width: {}cm, height: auto, margin: 0.5cm, columns: 1, header: none, footer: none, numbering: none, background: none, foreground: none)\n#set par.line(numbering: none)\n{}",
            convert::fmt_num(width + 1.0),
            convert::to_typst_with(&doc, &options)
        );
        let source = template::document(&body, &options.layout, lang);
        self.page_file(&source, Format::Pdf, 0)
    }

    /// The first page of `source` as a file.
    fn page_file(&mut self, source: &str, format: Format, dpi: u32) -> Result<Vec<u8>, String> {
        let compiled = self.compile(source).map_err(|p| {
            p.into_iter()
                .filter(|p| p.error)
                .map(|p| p.message)
                .next()
                .unwrap_or_else(|| "It could not be typeset".into())
        })?;
        let pages = compiled.document.pages();
        let page = pages.first().ok_or("Nothing to save")?;
        match format {
            Format::Pdf => {
                // A document of one page: the first.
                Engine::pdf_bytes(&compiled).map_err(|p| {
                    p.into_iter()
                        .map(|p| p.message)
                        .collect::<Vec<_>>()
                        .join("; ")
                })
            }
            Format::Svg => Ok(typst_svg::svg(page, &typst_svg::SvgOptions::default()).into_bytes()),
            Format::Png | Format::Tiff => {
                let dpi = dpi.clamp(72, 2400);
                let options = typst_render::RenderOptions {
                    pixel_per_pt: (dpi as f64 / 72.0).into(),
                    ..Default::default()
                };
                let pixmap = typst_render::render(page, &options);
                if format == Format::Png {
                    let png = pixmap.encode_png().map_err(|e| e.to_string())?;
                    return Ok(png_with_dpi(png, dpi));
                }
                // Straight (not premultiplied) RGBA.
                let (w, h) = (pixmap.width(), pixmap.height());
                let mut rgba = Vec::with_capacity((w * h * 4) as usize);
                for p in pixmap.pixels() {
                    let c = p.demultiply();
                    rgba.extend_from_slice(&[c.red(), c.green(), c.blue(), c.alpha()]);
                }
                Ok(tiff_rgb(&rgba, w, h, dpi))
            }
        }
    }
}

// ---- PNG resolution ----

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

/// Puts a pHYs chunk (pixels per metre) after the PNG's header chunk.
pub fn png_with_dpi(png: Vec<u8>, dpi: u32) -> Vec<u8> {
    // Signature (8) + IHDR (4 length + 4 type + 13 data + 4 crc) = 33.
    if png.len() < 33 || &png[12..16] != b"IHDR" {
        return png;
    }
    let ppm = (dpi as f64 / 0.0254).round() as u32;
    let mut chunk = Vec::with_capacity(21);
    chunk.extend_from_slice(&9u32.to_be_bytes());
    let mut body = b"pHYs".to_vec();
    body.extend_from_slice(&ppm.to_be_bytes());
    body.extend_from_slice(&ppm.to_be_bytes());
    body.push(1); // unit: metre
    chunk.extend_from_slice(&body);
    chunk.extend_from_slice(&crc32(&body).to_be_bytes());
    let mut out = Vec::with_capacity(png.len() + chunk.len());
    out.extend_from_slice(&png[..33]);
    out.extend_from_slice(&chunk);
    out.extend_from_slice(&png[33..]);
    out
}

// ---- TIFF ----

/// LZW as TIFF uses it (MSB first, code width growing early).
fn lzw(data: &[u8]) -> Vec<u8> {
    use std::collections::HashMap;
    const CLEAR: u32 = 256;
    const END: u32 = 257;
    let mut out = Vec::with_capacity(data.len() / 2);
    let mut acc: u64 = 0;
    let mut nbits = 0u32;
    let mut put = |code: u32, width: u32, out: &mut Vec<u8>| {
        acc = (acc << width) | code as u64;
        nbits += width;
        while nbits >= 8 {
            out.push((acc >> (nbits - 8)) as u8);
            nbits -= 8;
        }
    };
    let mut table: HashMap<(u32, u8), u32> = HashMap::new();
    let mut next = 258u32;
    let mut width = 9u32;
    put(CLEAR, width, &mut out);
    let mut prefix: Option<u32> = None;
    for &b in data {
        match prefix {
            None => prefix = Some(b as u32),
            Some(p) => {
                if let Some(&c) = table.get(&(p, b)) {
                    prefix = Some(c);
                } else {
                    put(p, width, &mut out);
                    table.insert((p, b), next);
                    next += 1;
                    // The reader widens codes one entry early.
                    if next + 1 > (1 << width) && width < 12 {
                        width += 1;
                    }
                    if next >= 4093 {
                        put(CLEAR, width, &mut out);
                        table.clear();
                        next = 258;
                        width = 9;
                    }
                    prefix = Some(b as u32);
                }
            }
        }
    }
    if let Some(p) = prefix {
        put(p, width, &mut out);
        next += 1;
        if next + 1 > (1 << width) && width < 12 {
            width += 1;
        }
    }
    put(END, width, &mut out);
    if nbits > 0 {
        out.push((acc << (8 - nbits)) as u8);
    }
    out
}

/// An RGB TIFF (LZW, white under transparent parts) with its resolution.
pub fn tiff_rgb(rgba: &[u8], w: u32, h: u32, dpi: u32) -> Vec<u8> {
    let rows_per_strip = (65536 / (w * 3).max(1)).clamp(1, h.max(1));
    let mut strips: Vec<Vec<u8>> = vec![];
    let mut y = 0;
    while y < h {
        let rows = rows_per_strip.min(h - y);
        let mut rgb = Vec::with_capacity((w * rows * 3) as usize);
        for i in (y * w) as usize..((y + rows) * w) as usize {
            let p = &rgba[i * 4..i * 4 + 4];
            let a = p[3] as u32;
            for c in &p[..3] {
                rgb.push(((*c as u32 * a + 255 * (255 - a)) / 255) as u8);
            }
        }
        strips.push(lzw(&rgb));
        y += rows;
    }
    // Header, then the image data, then the directory and its values.
    let mut out = b"II*\0\0\0\0\0".to_vec();
    let mut offsets = vec![];
    for s in &strips {
        offsets.push(out.len() as u32);
        out.extend_from_slice(s);
        if out.len() % 2 == 1 {
            out.push(0);
        }
    }
    let counts: Vec<u32> = strips.iter().map(|s| s.len() as u32).collect();
    // Values that don't fit in an entry go after the directory.
    let entries = 13u32;
    let ifd = out.len() as u32;
    let after = ifd + 2 + entries * 12 + 4;
    let bits_at = after;
    let xres_at = bits_at + 6 + 2;
    let yres_at = xres_at + 8;
    let offsets_at = yres_at + 8;
    let counts_at = offsets_at + 4 * offsets.len() as u32;
    let n = strips.len() as u32;
    let mut dir: Vec<(u16, u16, u32, u32)> = vec![
        (256, 4, 1, w),
        (257, 4, 1, h),
        (258, 3, 3, bits_at),
        (259, 3, 1, 5),
        (262, 3, 1, 2),
        (273, 4, n, if n == 1 { offsets[0] } else { offsets_at }),
        (277, 3, 1, 3),
        (278, 4, 1, rows_per_strip),
        (279, 4, n, if n == 1 { counts[0] } else { counts_at }),
        (282, 5, 1, xres_at),
        (283, 5, 1, yres_at),
        (284, 3, 1, 1),
        (296, 3, 1, 2),
    ];
    dir.sort_by_key(|e| e.0);
    out.extend_from_slice(&(entries as u16).to_le_bytes());
    for (tag, kind, count, value) in dir {
        out.extend_from_slice(&tag.to_le_bytes());
        out.extend_from_slice(&kind.to_le_bytes());
        out.extend_from_slice(&count.to_le_bytes());
        if kind == 3 && count == 1 {
            out.extend_from_slice(&(value as u16).to_le_bytes());
            out.extend_from_slice(&[0, 0]);
        } else {
            out.extend_from_slice(&value.to_le_bytes());
        }
    }
    out.extend_from_slice(&0u32.to_le_bytes());
    for _ in 0..3 {
        out.extend_from_slice(&8u16.to_le_bytes());
    }
    out.extend_from_slice(&[0, 0]);
    for _ in 0..2 {
        out.extend_from_slice(&dpi.to_le_bytes());
        out.extend_from_slice(&1u32.to_le_bytes());
    }
    if n > 1 {
        for o in &offsets {
            out.extend_from_slice(&o.to_le_bytes());
        }
        for c in &counts {
            out.extend_from_slice(&c.to_le_bytes());
        }
    }
    out[4..8].copy_from_slice(&ifd.to_le_bytes());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Decodes TIFF LZW, to check the encoder.
    fn unlzw(data: &[u8]) -> Vec<u8> {
        let mut table: Vec<Vec<u8>> = (0..=255u8).map(|b| vec![b]).collect();
        table.push(vec![]);
        table.push(vec![]);
        let (mut pos, mut width) = (0usize, 9u32);
        let mut read = |width: u32| -> Option<u32> {
            let mut v = 0u32;
            for _ in 0..width {
                let byte = *data.get(pos / 8)?;
                v = (v << 1) | ((byte >> (7 - pos % 8)) & 1) as u32;
                pos += 1;
            }
            Some(v)
        };
        let mut out = vec![];
        let mut prev: Option<Vec<u8>> = None;
        while let Some(code) = read(width) {
            if code == 257 {
                break;
            }
            if code == 256 {
                table.truncate(258);
                width = 9;
                prev = None;
                continue;
            }
            let entry = if (code as usize) < table.len() {
                table[code as usize].clone()
            } else {
                let p = prev.clone().unwrap();
                let mut e = p.clone();
                e.push(p[0]);
                e
            };
            if let Some(p) = prev {
                let mut n = p.clone();
                n.push(entry[0]);
                table.push(n);
            }
            out.extend_from_slice(&entry);
            prev = Some(entry);
            if table.len() + 1 >= (1 << width) && width < 12 {
                width += 1;
            }
        }
        out
    }

    #[test]
    fn lzw_round_trips() {
        let mut data = vec![];
        for i in 0..40000u32 {
            data.push(((i * 7) % 251) as u8);
            if i % 3 == 0 {
                data.push(255);
            }
        }
        data.extend(std::iter::repeat_n(255u8, 20000));
        assert_eq!(unlzw(&lzw(&data)), data);
        assert_eq!(
            unlzw(&lzw(b"TOBEORNOTTOBEORTOBEORNOT")),
            b"TOBEORNOTTOBEORTOBEORNOT"
        );
    }

    #[test]
    fn png_gets_its_resolution() {
        let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
        png.extend_from_slice(&[0; 17]);
        let out = png_with_dpi(png, 600);
        assert_eq!(&out[37..41], b"pHYs");
        assert_eq!(u32::from_be_bytes(out[41..45].try_into().unwrap()), 23622);
    }

    #[test]
    fn tiff_has_a_directory() {
        let rgba = vec![255u8; 4 * 30 * 20];
        let t = tiff_rgb(&rgba, 30, 20, 300);
        assert_eq!(&t[..4], b"II*\0");
        let ifd = u32::from_le_bytes(t[4..8].try_into().unwrap()) as usize;
        assert_eq!(u16::from_le_bytes(t[ifd..ifd + 2].try_into().unwrap()), 13);
    }
}
