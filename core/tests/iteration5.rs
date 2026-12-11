//! Figure panels, text boxes, signatures, links, line numbers, document
//! info, and saving a figure or table as its own file.

use scrift_core::docx::{self, WordOptions};
use scrift_core::export::Format;
use scrift_core::layout::{DocumentInfo, Layout};
use scrift_core::{Engine, convert, docx_import, template};
use serde_json::{Value, json};

fn t(s: &str) -> Value {
    json!({"type": "text", "text": s})
}

fn para(s: &str) -> Value {
    json!({"type": "paragraph", "content": [t(s)]})
}

/// A folder of its own with two small pictures, for one test.
fn folder(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("scrift-it5-{name}-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("assets")).unwrap();
    std::fs::write(
        dir.join("assets/a.svg"),
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="300" height="200"><rect width="300" height="200" fill="#6b8"/></svg>"##,
    )
    .unwrap();
    std::fs::write(
        dir.join("assets/b.svg"),
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="200"><circle cx="100" cy="100" r="90" fill="#58b"/></svg>"##,
    )
    .unwrap();
    dir
}

fn compile_in(
    dir: &std::path::Path,
    doc: &Value,
    layout: &Layout,
) -> Result<scrift_core::Compiled, String> {
    let options = convert::Options {
        lang: "en".into(),
        bibliography: None,
        layout: layout.clone(),
        markers: true,
    };
    let source = template::document(&convert::to_typst_with(doc, &options), layout, "en");
    Engine::new(dir).compile(&source).map_err(|p| {
        format!(
            "{:?}\n{source}",
            p.iter().map(|p| &p.message).collect::<Vec<_>>()
        )
    })
}

fn pdf_text(dir: &std::path::Path, compiled: &scrift_core::Compiled, name: &str) -> String {
    let pdf = dir.join(format!("{name}.pdf"));
    Engine::export_pdf(compiled, &pdf).unwrap();
    let out = std::process::Command::new("pdftotext")
        .arg("-layout")
        .arg(&pdf)
        .arg("-")
        .output()
        .expect("pdftotext (poppler) is needed for these tests");
    String::from_utf8_lossy(&out.stdout).to_string()
}

fn panels(position: &str, case: &str) -> String {
    json!({
        "columns": 2, "gap": "normal",
        "labels": {"position": position, "bold": true, "case": case},
        "panels": [
            {"src": "assets/a.svg", "caption": "Men"},
            {"src": "assets/b.svg", "caption": "Women"},
            {"src": "assets/a.svg", "span": 2, "caption": "Both [all] #1"}
        ]
    })
    .to_string()
}

#[test]
fn figure_panels_are_one_figure_with_lettered_panels() {
    let dir = folder("panels");
    for (position, case) in [("inside", "upper"), ("outside", "lower"), ("none", "upper")] {
        let doc = json!({"type": "doc", "content": [
            {"type": "figure", "attrs": {"src": "", "label": "fig:p", "panels": panels(position, case)}, "content": [t("Risk by sex")]},
            {"type": "paragraph", "content": [t("As "), {"type": "crossRef", "attrs": {"target": "fig:p", "panel": "B"}}, t(" shows.")]},
        ]});
        let compiled = compile_in(&dir, &doc, &Layout::default()).unwrap();
        let text = pdf_text(&dir, &compiled, &format!("panels-{position}"));
        assert!(text.contains("Figure 1B"), "{position}: {text}");
        assert!(text.contains("Both [all] #1"), "{text}");
        if position == "outside" {
            assert!(text.contains('c'), "{text}");
        }
    }
    // The whole figure can be saved as one file.
    let fig = json!({"type": "figure", "attrs": {"src": "", "panels": panels("inside", "upper")}});
    let pdf = Engine::new(&dir)
        .figure_file(&fig, &convert::Options::default(), "en", Format::Pdf, 0)
        .unwrap();
    assert!(pdf.starts_with(b"%PDF"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn panel_letters_go_past_z() {
    assert_eq!(convert::panel_letter(0, false), "A");
    assert_eq!(convert::panel_letter(25, true), "z");
    assert_eq!(convert::panel_letter(26, false), "AA");
}

#[test]
fn text_boxes_in_every_layout() {
    let dir = folder("boxes");
    for layout in ["full", "half-left", "half-right", "free"] {
        let doc = json!({"type": "doc", "content": [
            {"type": "textBox", "attrs": {"layout": layout, "caption": "Key points", "label": "box:k", "fill": "#fff8e1", "x": 2, "y": 3}, "content": [
                para("Registers are complete [mostly] $5 #tag."),
                {"type": "bulletList", "content": [{"type": "listItem", "content": [para("First point")]}]}
            ]},
            para("The paragraph after the box runs beside a half-width box. See "),
            {"type": "paragraph", "content": [t("See "), {"type": "crossRef", "attrs": {"target": "box:k"}}, t(".")]},
            {"type": "textBox", "attrs": {"layout": layout, "borderWidth": 0}, "content": [para("No caption, no frame")]},
        ]});
        let compiled =
            compile_in(&dir, &doc, &Layout::default()).unwrap_or_else(|e| panic!("{layout}: {e}"));
        let text = pdf_text(&dir, &compiled, &format!("box-{layout}"));
        assert!(text.contains("Box 1"), "{layout}: {text}");
        assert!(text.contains("See Box 1"), "{layout}: {text}");
        assert!(text.contains("No caption, no frame"));
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn signatures_with_and_without_a_picture() {
    let dir = folder("signature");
    let doc = json!({"type": "doc", "content": [
        {"type": "signature", "attrs": {"src": "assets/a.svg", "name": "Anna Hansen", "role": "PhD student", "place": "Aarhus", "date": "11 December 2026", "align": "right"}},
        {"type": "signature", "attrs": {"name": "Bo #Lund", "line": false}},
        {"type": "signature", "attrs": {"src": "../outside.png", "name": "Not outside"}},
    ]});
    let compiled = compile_in(&dir, &doc, &Layout::default()).unwrap();
    let text = pdf_text(&dir, &compiled, "signature");
    assert!(text.contains("Anna Hansen"));
    assert!(text.contains("Aarhus, 11 December 2026"));
    assert!(text.contains("Bo #Lund"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn links_to_places_in_the_document() {
    let dir = folder("links");
    let link = |text: &str, href: &str| json!({"type": "text", "text": text, "marks": [{"type": "link", "attrs": {"href": href}}]});
    let doc = json!({"type": "doc", "content": [
        {"type": "heading", "attrs": {"level": 1, "label": "sec:methods"}, "content": [t("Methods")]},
        {"type": "paragraph", "content": [
            link("the methods", "#sec:methods"), t(", "),
            link("gone", "#sec:deleted"), t(", "),
            link("odd", "#\")]; evil"), t(", "),
            link("the web", "https://example.com/a?b=1&c=\"2\"")
        ]},
    ]});
    let source = convert::to_typst(&doc);
    assert!(
        source.contains("#link(label(\"sec:methods\"))[the methods];"),
        "{source}"
    );
    assert!(
        !source.contains("sec:deleted"),
        "a link to nothing is plain text"
    );
    compile_in(&dir, &doc, &Layout::default()).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn line_numbers_every_line_or_every_fifth() {
    let dir = folder("lines");
    let text = "A sentence in a long paragraph without any digits in it. ".repeat(60);
    let doc = json!({"type": "doc", "content": [
        {"type": "frontPage", "attrs": {"template": "classic", "fields": "{\"title\": \"Front\"}"}},
        para(&text),
        {"type": "tableFigure", "attrs": {"style": "grid"}, "content": [
            {"type": "table", "content": [{"type": "tableRow", "content": [
                {"type": "tableCell", "content": [para("cell")]}]}]},
            {"type": "tableCaption", "content": [t("A table")]}
        ]},
    ]});
    for (every, restart) in [(1, "page"), (5, "document")] {
        let mut layout = Layout::default();
        layout.line_numbers.on = true;
        layout.line_numbers.every = every;
        layout.line_numbers.restart = restart.into();
        let source = template::document(
            &convert::to_typst_with(
                &doc,
                &convert::Options {
                    layout: layout.clone(),
                    ..Default::default()
                },
            ),
            &layout,
            "en",
        );
        assert!(source.contains("#set par.line(numbering:"), "{source}");
        let compiled = compile_in(&dir, &doc, &layout).unwrap();
        let text = pdf_text(&dir, &compiled, &format!("lines-{every}"));
        assert!(text.contains("10"), "line numbers are printed: {text}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn document_info_goes_into_the_pdf_and_the_front_page() {
    let dir = folder("info");
    let layout = Layout {
        info: DocumentInfo {
            title: "Register \"studies\" #1".into(),
            authors: vec!["Anna Hansen".into(), "Bo Lund".into()],
            subject: "Epidemiology".into(),
            keywords: vec!["registers".into(), "cohort".into()],
            description: "A longer description".into(),
            created: "2026-12-11T10:00:00Z".into(),
        },
        header: vec!["{authors}".into(), String::new(), "{title}".into()],
        ..Default::default()
    };
    let doc = json!({"type": "doc", "content": [
        {"type": "frontPage", "attrs": {"template": "classic", "fields": "{}"}},
        para("Body text."),
    ]});
    let compiled = compile_in(&dir, &doc, &layout).unwrap();
    let text = pdf_text(&dir, &compiled, "info");
    assert!(
        text.contains("Register \"studies\" #1"),
        "front page reads the title: {text}"
    );
    assert!(text.contains("Anna Hansen"), "{text}");
    let pdf = dir.join("info.pdf");
    let out = std::process::Command::new("pdfinfo")
        .arg(&pdf)
        .output()
        .expect("pdfinfo");
    let info = String::from_utf8_lossy(&out.stdout);
    assert!(info.contains("Register \"studies\" #1"), "{info}");
    assert!(
        info.contains("Anna Hansen, Bo Lund") || info.contains("Anna Hansen"),
        "{info}"
    );
    assert!(info.contains("Epidemiology"), "{info}");
    assert!(info.contains("registers"), "{info}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn save_figure_as_every_format() {
    let dir = folder("saveas");
    let options = convert::Options::default();
    let picture = json!({"type": "figure", "attrs": {"src": "assets/a.svg", "width": "50%"}, "content": [t("Caption not saved")]});
    let drawing = json!({"type": "figure", "attrs": {"drawing": json!({"w": 200, "h": 80, "links": [], "shapes": [
        {"id": "a", "kind": "box", "x": 10, "y": 10, "w": 160, "h": 60, "text": "Cohort n = 1000"}
    ]}).to_string()}});
    let mut engine = Engine::new(&dir);
    for fig in [&picture, &drawing] {
        let pdf = engine
            .figure_file(fig, &options, "en", Format::Pdf, 0)
            .unwrap();
        assert!(pdf.starts_with(b"%PDF"));
        let svg = engine
            .figure_file(fig, &options, "en", Format::Svg, 0)
            .unwrap();
        assert!(String::from_utf8(svg).unwrap().contains("<svg"));
        let png = engine
            .figure_file(fig, &options, "en", Format::Png, 300)
            .unwrap();
        assert!(png.starts_with(b"\x89PNG"));
        assert!(png.windows(4).any(|w| w == b"pHYs"));
        let tif = engine
            .figure_file(fig, &options, "en", Format::Tiff, 300)
            .unwrap();
        assert!(tif.starts_with(b"II*\0"));
    }
    // 50% of the text width (16 cm) at 600 dpi: about 8 cm = 1890 pixels.
    let png = engine
        .figure_file(&picture, &options, "en", Format::Png, 600)
        .unwrap();
    let width = u32::from_be_bytes(png[16..20].try_into().unwrap());
    assert!((1850..=1930).contains(&width), "{width}");
    let _ = std::fs::remove_dir_all(&dir);
}

fn table() -> Value {
    json!({"type": "tableFigure", "attrs": {"style": "booktabs", "label": "tab:t", "notes": "n = 10"}, "content": [
        {"type": "table", "content": [
            {"type": "tableRow", "content": [
                {"type": "tableHeader", "content": [para("Group")]},
                {"type": "tableHeader", "content": [para("Cases")]}]},
            {"type": "tableRow", "content": [
                {"type": "tableCell", "content": [para("A")]},
                {"type": "tableCell", "content": [para("12")]}]}
        ]},
        {"type": "tableCaption", "content": [t("Cases by group")]}
    ]})
}

#[test]
fn save_table_as_pdf_and_word() {
    let dir = folder("table");
    let pdf = Engine::new(&dir)
        .table_pdf(&table(), &convert::Options::default(), "en")
        .unwrap();
    assert!(pdf.starts_with(b"%PDF"));
    let doc = json!({"type": "doc", "content": [table()]});
    let layout = Layout::default();
    let options = WordOptions {
        lang: "en",
        layout: &layout,
        bibliography: None,
        title: "",
        comments: &[],
    };
    let mut raster =
        |_: &str, _: f64| -> Result<(Vec<u8>, u32, u32), String> { Err("none".into()) };
    let bytes = docx::export(&doc, &dir, &options, &mut raster).unwrap();
    let xml = docx_part(&bytes, "word/document.xml");
    assert!(
        xml.contains("Cases by group") && xml.contains("n = 10"),
        "{xml}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

fn docx_part(bytes: &[u8], name: &str) -> String {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut f = zip.by_name(name).unwrap();
    let mut s = String::new();
    std::io::Read::read_to_string(&mut f, &mut s).unwrap();
    s
}

#[test]
fn the_word_copy_gets_the_new_parts() {
    let mut layout = Layout::default();
    layout.line_numbers.on = true;
    layout.line_numbers.every = 5;
    layout.info.title = "Info title".into();
    layout.info.authors = vec!["Anna Hansen".into()];
    layout.info.keywords = vec!["k1".into(), "k2".into()];
    let doc = json!({"type": "doc", "content": [
        {"type": "heading", "attrs": {"level": 1, "label": "sec:a"}, "content": [t("Aims")]},
        {"type": "figure", "attrs": {"src": "", "label": "fig:p", "panels": panels("inside", "upper")}, "content": [t("Panels")]},
        {"type": "paragraph", "content": [
            {"type": "text", "text": "to the aims", "marks": [{"type": "link", "attrs": {"href": "#sec:a"}}]},
            t(" and "), {"type": "crossRef", "attrs": {"target": "fig:p", "panel": "B"}}
        ]},
        {"type": "textBox", "attrs": {"caption": "Key points", "fill": "#fff8e1"}, "content": [para("Inside the box")]},
        {"type": "signature", "attrs": {"name": "Anna Hansen", "date": "11 December 2026"}},
    ]});
    let options = WordOptions {
        lang: "en",
        layout: &layout,
        bibliography: None,
        title: "Old",
        comments: &[],
    };
    let mut asked = vec![];
    let mut raster = |src: &str, _: f64| -> Result<(Vec<u8>, u32, u32), String> {
        asked.push(src.to_string());
        Err("none".into())
    };
    let bytes = docx::export(&doc, std::path::Path::new("."), &options, &mut raster).unwrap();
    assert!(
        asked
            .iter()
            .any(|s| s.starts_with("drawing:") && s.contains("grid(")),
        "panels drawn as one picture: {asked:?}"
    );
    let xml = docx_part(&bytes, "word/document.xml");
    assert!(
        xml.contains(r#"<w:lnNumType w:countBy="5""#),
        "line numbers"
    );
    assert!(xml.contains(r#"<w:hyperlink w:anchor="#), "internal link");
    assert!(
        xml.contains("Inside the box") && xml.contains("Box "),
        "text box"
    );
    assert!(xml.contains("Anna Hansen"), "signature");
    assert!(
        xml.contains("<w:t xml:space=\"preserve\">B</w:t>") || xml.contains("<w:t>B</w:t>"),
        "panel letter"
    );
    let core = docx_part(&bytes, "docProps/core.xml");
    assert!(core.contains("<dc:title>Info title</dc:title>"), "{core}");
    assert!(
        core.contains("<dc:creator>Anna Hansen</dc:creator>"),
        "{core}"
    );
    assert!(core.contains("<cp:keywords>k1, k2</cp:keywords>"), "{core}");
}

#[test]
fn word_text_boxes_come_in_as_text_boxes() {
    let body = r#"<w:body><w:p><w:r><w:t>Before.</w:t></w:r><w:r><w:drawing><wp:anchor><wp:extent cx="100" cy="100"/><a:graphic><a:graphicData><wps:wsp><wps:spPr><a:solidFill><a:srgbClr val="FFF8E1"/></a:solidFill><a:ln><a:solidFill><a:srgbClr val="1F3A5F"/></a:solidFill></a:ln></wps:spPr><wps:txbx><w:txbxContent><w:p><w:r><w:t>Key point one</w:t></w:r></w:p><w:p><w:r><w:t>Key point two</w:t></w:r></w:p></w:txbxContent></wps:txbx></wps:wsp></a:graphicData></a:graphic></wp:anchor></w:drawing></w:r></w:p><w:p><w:r><w:t>After.</w:t></w:r></w:p></w:body>"#;
    let document = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:wp="wp" xmlns:a="a" xmlns:wps="wps">{body}</w:document>"#
    );
    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let mut z = zip::ZipWriter::new(&mut buf);
        let opts = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        z.start_file("word/document.xml", opts).unwrap();
        std::io::Write::write_all(&mut z, document.as_bytes()).unwrap();
        z.finish().unwrap();
    }
    let mut store = |_: &str, _: &[u8]| -> Result<String, String> { Err("none".into()) };
    let mut ok = |_: &str, _: bool| true;
    let back = docx_import::import(&buf.into_inner(), &mut store, &mut ok).unwrap();
    let blocks = back.doc["content"].as_array().unwrap();
    let boxed = blocks
        .iter()
        .find(|b| b["type"] == "textBox")
        .expect("a text box");
    assert_eq!(boxed["attrs"]["fill"], "#fff8e1");
    assert_eq!(boxed["attrs"]["border"], "#1f3a5f");
    assert_eq!(boxed["content"].as_array().unwrap().len(), 2);
    assert!(
        back.notes.iter().any(|n| n.contains("text box")),
        "{:?}",
        back.notes
    );
}
