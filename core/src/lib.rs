//! Scrift core: compiles a document with Typst and produces
//! preview pages (SVG) and the exported PDF.
//!
//! The rest of the app only talks to [`Engine`]; nothing outside this
//! crate needs to know how Typst works.

pub mod abbreviations;
pub mod assets;
pub mod bib;
pub mod columns;
pub mod convert;
pub mod credits;
pub mod cv;
pub mod docx;
pub mod docx_import;
pub mod drawing;
pub mod export;
pub mod frontpage;
pub mod grammar;
pub mod history;
pub mod language;
pub mod latex_import;
pub mod latex_math;
pub mod layout;
pub mod locate;
pub mod numbering;
pub mod package;
mod pictures;
pub mod proofing;
pub mod refs;
pub mod starters;
pub mod template;

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;

use chrono::{Datelike, Local, Timelike, Utc};
use typst::diag::{FileError, FileResult, Severity, SourceDiagnostic};
use typst::foundations::{Bytes, Datetime, Duration};
use typst::syntax::{FileId, RootedPath, Source, VirtualPath, VirtualRoot};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Library, LibraryExt, World, WorldExt};
use typst_kit::fonts::{self as kit_fonts, FontStore};
use typst_layout::PagedDocument;

/// A time as ISO 8601 in UTC, such as `2026-12-11T16:57:07Z`.
pub fn iso_utc(t: SystemTime) -> String {
    chrono::DateTime::<Utc>::from(t)
        .format("%Y-%m-%dT%H:%M:%SZ")
        .to_string()
}

/// A time (seconds since 1970) in this computer's time zone, for file names:
/// `2026-12-22 23.15`.
pub fn local_time(secs: i64) -> String {
    chrono::DateTime::from_timestamp(secs, 0)
        .unwrap_or_default()
        .with_timezone(&Local)
        .format("%Y-%m-%d %H.%M")
        .to_string()
}

/// A page as SVG. Typst writes the addresses of links as they are, but in XML
/// `&` and `<` must be escaped: with "watch?v=1&list=2" on it, the whole page
/// would not show.
pub(crate) fn page_svg(page: &typst_layout::Page) -> String {
    escape_addresses(typst_svg::svg(page, &typst_svg::SvgOptions::default()))
}

/// A page as SVG for the window, with smaller copies of large photos.
fn screen_svg(page: &typst_layout::Page) -> String {
    pictures::for_screen(page_svg(page), pictures::PREVIEW)
}

/// Escapes the values of the `href` attributes in an SVG from Typst, where
/// only `"` is escaped already.
fn escape_addresses(svg: String) -> String {
    const ATTR: &str = "href=\"";
    let mut out = String::with_capacity(svg.len() + 64);
    let mut rest = svg.as_str();
    while let Some(at) = rest.find(ATTR) {
        let (before, value) = rest.split_at(at + ATTR.len());
        out.push_str(before);
        let end = value.find('"').unwrap_or(value.len());
        let address = &value[..end];
        // Pictures are addresses too (data:…), and long: copied as they are.
        if address.contains(|c: char| c == '&' || c == '<' || c.is_control()) {
            for (i, c) in address.char_indices() {
                match c {
                    '&' if !address[i..].starts_with("&quot;") => out.push_str("&amp;"),
                    '<' => out.push_str("&lt;"),
                    c if c.is_control() => {}
                    c => out.push(c),
                }
            }
        } else {
            out.push_str(address);
        }
        rest = &value[end..];
    }
    out.push_str(rest);
    out
}

/// One problem reported by the compiler, ready to show to the user.
#[derive(Debug, Clone, serde::Serialize)]
pub struct Problem {
    pub error: bool,
    pub message: String,
    /// 1-based line in the main document, if the problem is located there.
    pub line: Option<usize>,
    pub hints: Vec<String>,
}

/// A compiled document, kept so export does not need a second compile.
pub struct Compiled {
    pub document: PagedDocument,
    pub warnings: Vec<Problem>,
}

/// The compiler engine for one open document folder.
pub struct Engine {
    world: DocWorld,
}

/// Where each top-level block of the document is: its index (from the
/// invisible `#metadata(i) <td-block>` markers the converter writes before
/// blocks), the page (from 1) and the height on that page as a share of the
/// page height. Lets the preview follow the cursor.
pub fn block_positions(compiled: &Compiled) -> Vec<(usize, usize, f64)> {
    use typst::foundations::{Label, Selector, Value};
    use typst::introspection::MetadataElem;
    let Some(label) = Label::new(typst::utils::PicoStr::intern("td-block")) else {
        return vec![];
    };
    let doc = &compiled.document;
    let intro = doc.introspector();
    let mut out = Vec::new();
    for elem in intro.elements().query(&Selector::Label(label)) {
        let (Some(loc), Some(meta)) = (elem.location(), elem.to_packed::<MetadataElem>()) else {
            continue;
        };
        let Value::Int(index) = meta.value else {
            continue;
        };
        let Some(pos) = intro.position(loc) else {
            continue;
        };
        let page = pos.page.get();
        let height = doc
            .pages()
            .get(page - 1)
            .map(|p| p.frame.height().to_pt())
            .unwrap_or(1.0)
            .max(1.0);
        out.push((
            index.max(0) as usize,
            page,
            (pos.point.y.to_pt() / height).clamp(0.0, 1.0),
        ));
    }
    out.sort_by_key(|x| x.0);
    out
}

impl Engine {
    /// Creates an engine whose files (figures, bibliography) are read
    /// relative to `root`, the document folder.
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self {
            world: DocWorld::new(root.into()),
        }
    }

    /// The document folder.
    pub fn root(&self) -> &Path {
        &self.world.root
    }

    /// Renders an image of the document folder (PDF, SVG, PNG or JPG) to
    /// PNG at the given width, for the Word copy. Returns the PNG and its
    /// size in pixels.
    ///
    /// `src` may also be `drawing:` followed by a drawing's Typst code
    /// (from [`drawing::to_typst`]), which is drawn at most `width_cm` wide.
    pub fn rasterize(&mut self, src: &str, width_cm: f64) -> Result<(Vec<u8>, u32, u32), String> {
        let width = width_cm.clamp(1.0, 40.0);
        // `crop:l,t,r,b:path`: a picture cut down to its crop.
        if let Some(rest) = src.strip_prefix("crop:")
            && let Some((nums, path)) = rest.split_once(':')
        {
            let v: Vec<f64> = nums.split(',').filter_map(|n| n.parse().ok()).collect();
            if v.len() == 4
                && let Some(c) = assets::clean_crop([v[0], v[1], v[2], v[3]])
            {
                let source = format!(
                    "#set page(width: auto, height: auto, margin: 0pt, fill: white)\n#{}",
                    convert::cropped_image(
                        &convert::string_literal(path),
                        &format!("{width:.2}cm"),
                        c
                    )
                );
                return self.raster_of(&source);
            }
        }
        let source = if let Some(code) = src.strip_prefix("drawing:") {
            format!(
                "#set page(width: auto, height: auto, margin: 4pt, fill: white)\n#context {{ let d = {code}; let s = measure(d); let r = calc.min(1.0, {width:.2}cm / s.width); scale(r * 100%, reflow: true, d) }}"
            )
        } else {
            format!(
                "#set page(width: auto, height: auto, margin: 0pt, fill: white)\n#image({}, width: {width:.2}cm)",
                convert::string_literal(src),
            )
        };
        self.raster_of(&source)
    }

    /// The first page of a small Typst source as a PNG (about 220 dpi).
    fn raster_of(&mut self, source: &str) -> Result<(Vec<u8>, u32, u32), String> {
        let compiled = self.compile(source).map_err(|p| {
            p.into_iter()
                .map(|p| p.message)
                .collect::<Vec<_>>()
                .join("; ")
        })?;
        let page = compiled
            .document
            .pages()
            .first()
            .ok_or("The image is empty")?;
        // About 220 dpi: sharp in Word and in print, still a modest file.
        let options = typst_render::RenderOptions {
            pixel_per_pt: (220.0 / 72.0).into(),
            ..Default::default()
        };
        let pixmap = typst_render::render(page, &options);
        let png = pixmap.encode_png().map_err(|e| e.to_string())?;
        Ok((png, pixmap.width(), pixmap.height()))
    }

    /// Typesets one equation (Typst math notation) on its own, for the
    /// editor and the equation dialog. `display` is a centred equation on
    /// its own line; otherwise it is set as in running text.
    pub fn math_svg(&mut self, math: &str, display: bool, size_pt: f64) -> Result<String, String> {
        let compiled = self.compile_math(math, display, size_pt)?;
        let page = compiled
            .document
            .pages()
            .first()
            .ok_or("The equation is empty")?;
        Ok(page_svg(page))
    }

    /// Typesets one table (a `tableFigure` node) on its own, as wide as it
    /// is in the document, for Table → Design…'s live preview. Returns the
    /// page as SVG.
    /// The first page of a document holding only this front page (and a
    /// line of text after it, for the article template), as SVG.
    pub fn front_page_preview(
        &mut self,
        block: &serde_json::Value,
        options: &convert::Options,
        lang: &str,
    ) -> Result<String, String> {
        if block["type"].as_str() != Some("frontPage") {
            return Err("Not a front page".into());
        }
        let filler = if !frontpage::own_page(frontpage::template_of(&block["attrs"])) {
            serde_json::json!([{"type": "paragraph", "content": [{"type": "text",
                "text": "The text of the document follows here, under the title block. Lorem ipsum dolor sit amet, consectetur adipiscing elit, sed do eiusmod tempor incididunt ut labore et dolore magna aliqua."}]}])
        } else {
            serde_json::json!([])
        };
        let mut content = vec![block.clone()];
        content.extend(filler.as_array().cloned().unwrap_or_default());
        let doc = serde_json::json!({"type": "doc", "content": content});
        let options = convert::Options {
            markers: false,
            ..options.clone()
        };
        let source = template::document(
            &convert::to_typst_with(&doc, &options),
            &options.layout,
            lang,
        );
        let compiled = self.compile(&source).map_err(|problems| {
            problems
                .first()
                .map(|p| p.message.clone())
                .unwrap_or_else(|| "The front page could not be typeset".into())
        })?;
        let page = compiled
            .document
            .pages()
            .first()
            .ok_or("The front page is empty")?;
        Ok(screen_svg(page))
    }

    pub fn table_preview(
        &mut self,
        figure: &serde_json::Value,
        options: &convert::Options,
        lang: &str,
    ) -> Result<String, String> {
        if figure["type"].as_str() != Some("tableFigure") {
            return Err("Not a table".into());
        }
        let mut figure = figure.clone();
        let attrs = &mut figure["attrs"];
        let landscape = attrs["landscape"].as_str() == Some("yes");
        let wide = attrs["width"].as_str() == Some("span");
        // Shown in place: no floating, page breaks or turned pages.
        if let Some(a) = attrs.as_object_mut() {
            for k in ["landscape", "breakable", "placement"] {
                a.remove(k);
            }
            if wide {
                a.insert("width".into(), "full".into());
            }
        }
        let doc = serde_json::json!({"type": "doc", "content": [figure]});
        let options = convert::Options {
            markers: false,
            ..options.clone()
        };
        let body = format!(
            "{}{}",
            layout::preview_page(&options.layout, wide, landscape),
            convert::to_typst_with(&doc, &options)
        );
        let source = template::document(&body, &options.layout, lang);
        let compiled = self.compile(&source).map_err(|problems| {
            problems
                .first()
                .map(|p| p.message.clone())
                .unwrap_or_else(|| "The table could not be typeset".into())
        })?;
        let page = compiled
            .document
            .pages()
            .first()
            .ok_or("The table is empty")?;
        Ok(screen_svg(page))
    }

    /// The same as a PNG (for the Word copy), with its size in pixels at
    /// 220 dpi.
    pub fn math_png(
        &mut self,
        math: &str,
        display: bool,
        size_pt: f64,
    ) -> Result<(Vec<u8>, u32, u32), String> {
        let compiled = self.compile_math(math, display, size_pt)?;
        let page = compiled
            .document
            .pages()
            .first()
            .ok_or("The equation is empty")?;
        let options = typst_render::RenderOptions {
            pixel_per_pt: (220.0 / 72.0).into(),
            ..Default::default()
        };
        let pixmap = typst_render::render(page, &options);
        let png = pixmap.encode_png().map_err(|e| e.to_string())?;
        Ok((png, pixmap.width(), pixmap.height()))
    }

    fn compile_math(
        &mut self,
        math: &str,
        display: bool,
        size_pt: f64,
    ) -> Result<Compiled, String> {
        if math.trim().is_empty() {
            return Err("The equation is empty".into());
        }
        let body = convert::math_source(math);
        // In running text a tall equation reaches into the space between the
        // lines; without any, the page is as tall as all of it.
        let source = format!(
            "#set page(width: auto, height: auto, margin: (x: 1pt, y: 2pt), fill: none)\n#set par(leading: 0pt)\n#set text(font: \"New Computer Modern\", size: {:.1}pt)\n{}",
            size_pt.clamp(6.0, 40.0),
            if display {
                format!("$ {body} $")
            } else {
                format!("${body}$")
            }
        );
        match self.compile(&source) {
            Ok(c) => Ok(c),
            Err(problems) => Err(problems
                .into_iter()
                .filter(|p| p.error)
                .map(|p| p.message)
                .next()
                .unwrap_or_else(|| "The equation has an error".into())),
        }
    }

    /// Every font family Typst can use: the bundled fonts and those
    /// installed on this PC, sorted by name.
    pub fn font_families(&self) -> Vec<String> {
        let mut names: Vec<String> = self
            .world
            .fonts
            .book()
            .families()
            .map(|(name, _)| name.to_string())
            .collect();
        names.sort_by_key(|n| n.to_lowercase());
        names.dedup();
        names
    }

    /// Compiles Typst source. Unchanged parts are reused from the previous
    /// compile, so repeated calls while typing are fast.
    pub fn compile(&mut self, source: &str) -> Result<Compiled, Vec<Problem>> {
        self.world.set_main(source);
        let result = typst::compile::<PagedDocument>(&self.world);
        let warnings = self.problems(&result.warnings);
        match result.output {
            Ok(document) => Ok(Compiled { document, warnings }),
            Err(errors) => Err(self.problems(&errors)),
        }
    }

    /// Lets go of what Typst has kept from earlier compiles and not used in
    /// the last ten. To be called after each compile of a document that is
    /// being written: without it every edit takes up more memory, several
    /// megabytes each, for as long as the app is open.
    pub fn forget_unused() {
        comemo::evict(10);
    }

    /// The pages for the live preview: each page's hash, and its SVG only
    /// when the preview does not have that page already (`known` holds the
    /// hashes it shows). Typing on page 12 of 30 redraws one page, not 30.
    /// Large photos are smaller here than in the document (see `pictures`).
    pub fn preview_pages(compiled: &Compiled, known: &[String]) -> Vec<(String, Option<String>)> {
        compiled
            .document
            .pages()
            .iter()
            .enumerate()
            .map(|(i, page)| {
                let hash = format!("{:032x}", typst::utils::hash128(page));
                let svg = (known.get(i) != Some(&hash)).then(|| screen_svg(page));
                (hash, svg)
            })
            .collect()
    }

    /// Produces the PDF bytes. Figures are embedded as-is (PDF figures stay
    /// vector), and all fonts are embedded.
    pub fn pdf_bytes(compiled: &Compiled) -> Result<Vec<u8>, Vec<Problem>> {
        Self::pdf_bytes_as(compiled, false)
    }

    /// The PDF, or (`archival`) a PDF/A-2b file for long-term archiving, as
    /// many universities ask for theses. PDF/A needs a creation date: now,
    /// unless the document sets one.
    pub fn pdf_bytes_as(compiled: &Compiled, archival: bool) -> Result<Vec<u8>, Vec<Problem>> {
        let problem = |message: String, hints: Vec<String>| Problem {
            error: true,
            message,
            line: None,
            hints,
        };
        let mut options = typst_pdf::PdfOptions::default();
        if archival {
            options.standards = typst_pdf::PdfStandards::new(&[typst_pdf::PdfStandard::A_2b])
                .map_err(|e| vec![problem(e.message().to_string(), vec![])])?;
            let now = Utc::now();
            options.timestamp = Datetime::from_ymd_hms(
                now.year(),
                now.month() as u8,
                now.day() as u8,
                now.hour() as u8,
                now.minute() as u8,
                now.second() as u8,
            )
            .map(typst_pdf::Timestamp::new_utc);
        }
        typst_pdf::pdf(&compiled.document, &options).map_err(|errors| {
            errors
                .iter()
                .map(|d| {
                    problem(
                        d.message.to_string(),
                        d.hints.iter().map(|h| h.v.to_string()).collect(),
                    )
                })
                .collect()
        })
    }

    /// Writes the PDF to `path`.
    pub fn export_pdf(compiled: &Compiled, path: &Path) -> Result<(), String> {
        Self::export_pdf_as(compiled, path, false)
    }

    /// Writes the PDF, or (`archival`) a PDF/A-2b file, to `path`.
    pub fn export_pdf_as(compiled: &Compiled, path: &Path, archival: bool) -> Result<(), String> {
        let bytes = Self::pdf_bytes_as(compiled, archival).map_err(|problems| {
            let text = problems
                .into_iter()
                .map(|p| p.message)
                .collect::<Vec<_>>()
                .join("; ");
            if archival {
                format!("This document can't be saved as PDF/A: {text}")
            } else {
                text
            }
        })?;
        fs::write(path, bytes).map_err(|e| format!("Could not write {}: {e}", path.display()))
    }

    /// Typesets `source` (a whole document) again and writes it as a
    /// PDF/A-2b file. PDF/A files can't hold PDF figures, so each PDF figure
    /// is first turned into an SVG copy (`build/pdfa/`): still vector, so
    /// it stays sharp, and it looks the same.
    pub fn export_pdfa(&mut self, source: &str, path: &Path) -> Result<(), String> {
        const CALL: &str = "image(\"";
        let mut out = String::with_capacity(source.len());
        let mut rest = source;
        let mut converted: HashMap<String, String> = HashMap::new();
        while let Some(at) = rest.find(CALL) {
            let start = at + CALL.len();
            out.push_str(&rest[..start]);
            rest = &rest[start..];
            let Some(end) = rest.find('"') else { break };
            let src = &rest[..end];
            let is_pdf = src.to_ascii_lowercase().ends_with(".pdf")
                && !src.contains('\\')
                && !src.contains("..");
            if is_pdf {
                let svg_path = match converted.get(src) {
                    Some(p) => p.clone(),
                    None => {
                        let p = self.pdf_figure_as_svg(src)?;
                        converted.insert(src.to_string(), p.clone());
                        p
                    }
                };
                out.push_str(&svg_path);
            } else {
                out.push_str(src);
            }
            rest = &rest[end..];
        }
        out.push_str(rest);
        let compiled = self.compile(&out).map_err(|p| {
            p.into_iter()
                .map(|p| p.message)
                .collect::<Vec<_>>()
                .join("; ")
        })?;
        Self::export_pdf_as(&compiled, path, true)
    }

    /// A PDF figure as an SVG file in `build/pdfa/`, at its own size.
    /// Returns the SVG's path in the document folder.
    fn pdf_figure_as_svg(&mut self, src: &str) -> Result<String, String> {
        let source = format!(
            "#set page(width: auto, height: auto, margin: 0pt)\n#image({})\n",
            convert::string_literal(src)
        );
        let compiled = self.compile(&source).map_err(|p| {
            p.into_iter()
                .map(|p| p.message)
                .collect::<Vec<_>>()
                .join("; ")
        })?;
        let page = compiled
            .document
            .pages()
            .first()
            .ok_or("The figure is empty")?;
        let svg = page_svg(page);
        let name: String = src
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '.' || c == '-' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        let rel = format!("build/pdfa/{name}.svg");
        let file = self.root().join(&rel);
        if let Some(dir) = file.parent() {
            fs::create_dir_all(dir)
                .map_err(|e| format!("Could not write {}: {e}", dir.display()))?;
        }
        fs::write(&file, svg).map_err(|e| format!("Could not write {}: {e}", file.display()))?;
        Ok(rel)
    }

    /// Copies a figure file into the document's `assets/` folder and returns
    /// the path to use in the document (e.g. `assets/figure1.pdf`). The
    /// original's location is remembered, so the image can be updated later.
    pub fn import_asset(&self, source: &Path) -> Result<String, String> {
        assets::import(&self.world.root, source)
            .map(|name| format!("{}/{name}", assets::ASSETS_DIR))
    }

    /// Renders an image from the document folder (PDF, SVG, PNG…) as a small
    /// SVG, for thumbnails in the image library. Use a separate engine from
    /// the one compiling the document, so its cache is not disturbed.
    pub fn thumbnail_svg(&mut self, src: &str) -> Result<String, String> {
        let source = format!(
            "#set page(width: auto, height: auto, margin: 0pt)\n#image({}, width: 6cm)\n",
            convert::string_literal(src)
        );
        let compiled = self.compile(&source).map_err(|p| {
            p.into_iter()
                .map(|p| p.message)
                .collect::<Vec<_>>()
                .join("; ")
        })?;
        compiled
            .document
            .pages()
            .first()
            .map(|page| pictures::for_screen(page_svg(page), pictures::THUMBNAIL))
            .ok_or_else(|| "Nothing to show".to_string())
    }

    fn problems(&self, diags: &[SourceDiagnostic]) -> Vec<Problem> {
        diags
            .iter()
            .map(|d| {
                let line = d
                    .span
                    .id()
                    .filter(|id| *id == self.world.main)
                    .and_then(|_| {
                        let range = self.world.range(d.span)?;
                        let source = self.world.main_source.lock().unwrap();
                        source.lines().byte_to_line(range.start).map(|l| l + 1)
                    });
                Problem {
                    error: d.severity == Severity::Error,
                    message: d.message.to_string(),
                    line,
                    hints: d.hints.iter().map(|h| h.v.to_string()).collect(),
                }
            })
            .collect()
    }
}

/// Fonts shipped with Scrift on top of Typst's own (SIL Open Font
/// License; see `fonts/LICENSE.md`): a serif and a sans for the designs.
const BUNDLED_FONTS: [&[u8]; 9] = [
    include_bytes!("../fonts/SourceSerif4-Regular.otf"),
    include_bytes!("../fonts/SourceSerif4-It.otf"),
    include_bytes!("../fonts/SourceSerif4-Bold.otf"),
    include_bytes!("../fonts/SourceSerif4-BoldIt.otf"),
    include_bytes!("../fonts/SourceSans3-Regular.otf"),
    include_bytes!("../fonts/SourceSans3-It.otf"),
    include_bytes!("../fonts/SourceSans3-Semibold.otf"),
    include_bytes!("../fonts/SourceSans3-Bold.otf"),
    include_bytes!("../fonts/SourceSans3-BoldIt.otf"),
];

fn bundled_fonts() -> impl Iterator<Item = (Font, typst::text::FontInfo)> {
    BUNDLED_FONTS.into_iter().flat_map(|data| {
        Font::iter(Bytes::new(data)).map(|font| {
            let info = font.info().clone();
            (font, info)
        })
    })
}

/// The fonts, found once and shared by every engine (each window, the
/// thumbnails and equations): scanning the PC's fonts takes a while.
fn shared_fonts() -> std::sync::Arc<FontStore> {
    static FONTS: std::sync::OnceLock<std::sync::Arc<FontStore>> = std::sync::OnceLock::new();
    FONTS
        .get_or_init(|| {
            let mut fonts = FontStore::new();
            // Bundled fonts first (New Computer Modern, Libertinus, DejaVu
            // Sans Mono), so documents look the same on every computer.
            fonts.extend(kit_fonts::embedded());
            fonts.extend(bundled_fonts());
            fonts.extend(kit_fonts::system());
            std::sync::Arc::new(fonts)
        })
        .clone()
}

/// The "world" Typst compiles in: the main source, files in the document
/// folder, and fonts.
struct DocWorld {
    root: PathBuf,
    library: LazyHash<Library>,
    fonts: std::sync::Arc<FontStore>,
    main: FileId,
    main_source: Mutex<Source>,
    /// File contents by path, reloaded only when the file changes on disk.
    files: Mutex<HashMap<PathBuf, (SystemTime, Bytes)>>,
}

impl DocWorld {
    fn new(root: PathBuf) -> Self {
        let fonts = shared_fonts();

        let main = RootedPath::new(
            VirtualRoot::Project,
            VirtualPath::new("main.typ").expect("valid path"),
        )
        .intern();

        Self {
            root,
            library: LazyHash::new(Library::default()),
            fonts,
            main,
            main_source: Mutex::new(Source::new(main, String::new())),
            files: Mutex::new(HashMap::new()),
        }
    }

    fn set_main(&self, text: &str) {
        let mut source = self.main_source.lock().unwrap();
        if source.text() != text {
            // Replacing in place lets Typst reuse unchanged parts.
            source.replace(text);
        }
    }

    fn load(&self, id: FileId) -> FileResult<Bytes> {
        if !matches!(id.root(), VirtualRoot::Project) {
            return Err(FileError::Other(Some(
                "Typst packages are not supported yet".into(),
            )));
        }
        let path = id.vpath().realize(&self.root).map_err(FileError::from)?;
        let meta = fs::metadata(&path).map_err(|e| FileError::from_io(e, &path))?;
        if meta.is_dir() {
            return Err(FileError::IsDirectory);
        }
        let modified = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
        let mut files = self.files.lock().unwrap();
        if let Some((when, bytes)) = files.get(&path)
            && *when == modified
        {
            return Ok(bytes.clone());
        }
        let bytes = Bytes::new(fs::read(&path).map_err(|e| FileError::from_io(e, &path))?);
        files.insert(path, (modified, bytes.clone()));
        Ok(bytes)
    }
}

impl World for DocWorld {
    fn library(&self) -> &LazyHash<Library> {
        &self.library
    }

    fn book(&self) -> &LazyHash<FontBook> {
        self.fonts.book()
    }

    fn main(&self) -> FileId {
        self.main
    }

    fn source(&self, id: FileId) -> FileResult<Source> {
        if id == self.main {
            return Ok(self.main_source.lock().unwrap().clone());
        }
        let bytes = self.load(id)?;
        let text = std::str::from_utf8(&bytes).map_err(|_| FileError::InvalidUtf8)?;
        Ok(Source::new(id, text.into()))
    }

    fn file(&self, id: FileId) -> FileResult<Bytes> {
        if id == self.main {
            return Ok(Bytes::from_string(self.main_source.lock().unwrap().clone()));
        }
        self.load(id)
    }

    fn font(&self, index: usize) -> Option<Font> {
        self.fonts.font(index)
    }

    fn today(&self, offset: Option<Duration>) -> Option<Datetime> {
        let date = match offset {
            None => Local::now().date_naive(),
            Some(o) => (Utc::now() + chrono::Duration::hours(o.hours() as i64)).date_naive(),
        };
        Datetime::from_ymd(date.year(), date.month() as u8, date.day() as u8)
    }
}
