//! Widths of figures, drawings and tables: the choices in the menus, a
//! share of the text or a width in centimetres, in the PDF and in Word.

use scrift_core::{Engine, convert, template};
use serde_json::{Value, json};

fn text(s: &str) -> Value {
    json!([{"type": "text", "text": s}])
}

/// A drawing 200 pt (7.06 cm) wide.
fn drawing(width: &str, enlarge: &str) -> Value {
    let d = json!({"w": 200, "h": 80, "links": [], "shapes": [
        {"id": "a", "kind": "box", "x": 10, "y": 10, "w": 150, "h": 40, "text": "Assessed"}]});
    json!({"type": "figure", "attrs": {"src": "", "drawing": d.to_string(), "width": width, "enlarge": enlarge},
        "content": text("Flow")})
}

fn table(width: &str) -> Value {
    let cell = |s: &str| json!({"type": "tableCell", "content": [{"type": "paragraph", "content": text(s)}]});
    json!({"type": "tableFigure", "attrs": {"width": width}, "content": [
        {"type": "table", "content": [{"type": "tableRow", "content": [cell("One"), cell("Two")]}]},
        {"type": "tableCaption", "content": text("Results")}]})
}

fn engine() -> (Engine, std::path::PathBuf) {
    let dir = std::env::temp_dir().join("scrift-sizes-test");
    std::fs::create_dir_all(&dir).unwrap();
    (Engine::new(&dir), dir)
}

fn word(block: Value) -> String {
    let (mut engine, dir) = engine();
    let layout = scrift_core::layout::Layout::default();
    let options = scrift_core::docx::WordOptions {
        lang: "en",
        layout: &layout,
        bibliography: None,
        title: "Test",
        comments: &[],
    };
    let doc = json!({"type": "doc", "content": [block]});
    let mut raster = |src: &str, width: f64| engine.rasterize(src, width);
    let bytes = scrift_core::docx::export(&doc, &dir, &options, &mut raster).expect("export");
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut xml = String::new();
    std::io::Read::read_to_string(&mut zip.by_name("word/document.xml").unwrap(), &mut xml)
        .unwrap();
    xml
}

/// The number right after `before` in `s`.
fn number_after(s: &str, before: &str) -> f64 {
    let rest = &s[s.find(before).unwrap_or_else(|| panic!("{before} in {s}")) + before.len()..];
    let end = rest.find(|c: char| !c.is_ascii_digit()).unwrap();
    rest[..end].parse().unwrap()
}

#[test]
fn every_width_typesets() {
    let (mut engine, _) = engine();
    for width in [
        "100%", "67%", "25%", "42.5%", "8cm", "60cm", "span", "-3cm", "cm", "NaNcm", "",
    ] {
        for block in [drawing(width, ""), drawing(width, "yes"), table(width)] {
            let doc = json!({"type": "doc", "content": [block]});
            let source = template::paper(&convert::to_typst(&doc));
            engine.compile(&source).unwrap_or_else(|p| {
                panic!(
                    "{width}: {:?}\n{source}",
                    p.iter().map(|p| &p.message).collect::<Vec<_>>()
                )
            });
        }
    }
}

#[test]
fn shares_of_the_text_width() {
    let close = |a: f64, b: f64| assert!((a - b).abs() < 1e-9, "{a} is not {b}");
    close(convert::width_share("67%", 16.0), 0.67);
    close(convert::width_share("67", 16.0), 0.67);
    close(convert::width_share("8cm", 16.0), 0.5);
    close(convert::width_share("40cm", 16.0), 1.0);
    for full in ["full", "natural", "span", "", "-5%", "NaN"] {
        close(convert::width_share(full, 16.0), 1.0);
    }
}

#[test]
fn word_copy_has_the_same_widths() {
    let cm = |block: Value| number_after(&word(block), "<wp:extent cx=\"") / 360_000.0;
    let near = |a: f64, b: f64| assert!((a - b).abs() < 0.05, "{a} cm is not {b} cm");
    // As drawn: its own size, and no larger in a wider figure.
    near(cm(drawing("100%", "")), 7.06);
    near(cm(drawing("5cm", "")), 5.0);
    // A width picked for it is the width it gets.
    near(cm(drawing("12cm", "yes")), 12.0);

    let table_cm = |w: &str| number_after(&word(table(w)), "<w:tblW w:w=\"") / 566.93;
    near(table_cm("8cm"), 8.0);
    near(table_cm("50"), table_cm("full") / 2.0);
}

/// Splitting a cell makes the cells above it span its parts: a long word
/// there still fits, in the PDF and in Word.
#[test]
fn a_cell_over_split_columns_keeps_its_room() {
    let cell = |s: &str, span: u32| json!({"type": "tableCell", "attrs": {"colspan": span}, "content": [{"type": "paragraph", "content": text(s)}]});
    let row = |cells: Vec<Value>| json!({"type": "tableRow", "content": cells});
    let table = |attrs: Value| {
        json!({"type": "tableFigure", "attrs": attrs, "content": [
        {"type": "table", "content": [
            row(vec![cell("A", 1), cell("Electroencephalography", 2)]),
            row(vec![cell("B", 1), cell("1", 1), cell("2", 1)]),
        ]}, {"type": "tableCaption", "content": text("Results")}]})
    };
    let (mut engine, dir) = engine();
    for attrs in [
        json!({}),
        json!({"width": "full", "firstColBold": "yes"}),
        json!({"colWidths": "2cm,1cm,auto|0,0,0"}),
        json!({"colWidths": "auto,1fr,auto|0,0,0"}),
    ] {
        let doc = json!({"type": "doc", "content": [table(attrs.clone())]});
        let compiled = engine
            .compile(&template::paper(&convert::to_typst(&doc)))
            .unwrap_or_else(|p| panic!("{attrs}: {:?}", p[0].message));
        assert!(compiled.warnings.is_empty(), "{attrs}");
        if attrs.get("colWidths").is_some() {
            continue;
        }
        // The two columns under the long word are equally wide, and wider
        // together than the word.
        let pdf = dir.join("spans.pdf");
        Engine::export_pdf(&compiled, &pdf).unwrap();
        let out = std::process::Command::new("pdftotext")
            .args(["-bbox", pdf.to_str().unwrap(), "-"])
            .output()
            .expect("pdftotext");
        let html = String::from_utf8_lossy(&out.stdout).to_string();
        let x = |word: &str, side: &str| -> f64 {
            let line = html
                .lines()
                .find(|l| l.contains(&format!(">{word}<")))
                .unwrap_or_else(|| panic!("{word} in {html}"));
            let from = line.find(&format!("{side}=\"")).unwrap() + side.len() + 2;
            line[from..].split('"').next().unwrap().parse().unwrap()
        };
        let word = x("Electroencephalography", "xMax") - x("Electroencephalography", "xMin");
        let half = x("2", "xMin") - x("1", "xMin");
        assert!(half * 2.0 > word + 5.0, "{half} for {word}");
    }
    let xml = word(table(json!({})));
    let cols: Vec<f64> = xml
        .split("<w:gridCol w:w=\"")
        .skip(1)
        .map(|s| s.split('"').next().unwrap().parse().unwrap())
        .collect();
    assert!(
        (cols[1] - cols[2]).abs() < 2.0 && cols[1] > 3.0 * cols[0],
        "{cols:?}"
    );
}
