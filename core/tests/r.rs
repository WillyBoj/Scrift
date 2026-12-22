//! R blocks in the PDF and the Word copy: results always, code when shown.

use scrift_core::docx::{self, WordOptions};
use scrift_core::layout::Layout;
use scrift_core::{Engine, convert, docx_import, package, template};
use serde_json::{Value, json};

const CODE: &str = "# \"tal\" & #strong[x]\nplot(d$n)";

fn t(s: &str) -> Value {
    json!({"type": "text", "text": s})
}

/// A block with printed text, a plot and a table, then a reference to the plot.
fn report(code: &str) -> Value {
    let cell = |kind: &str, s: &str| json!({"type": kind, "content": [{"type": "paragraph", "content": [t(s)]}]});
    json!({"type": "doc", "content": [
        {"type": "rBlock", "attrs": {"uid": "a", "code": code, "ran": "x"}, "content": [
            {"type": "rCode", "content": [t(CODE)]},
            {"type": "rOutput", "attrs": {"text": "[1] \"ærlig\"  #1 *2*\n    n = 3"}},
            {"type": "figure", "attrs": {"src": "assets/r-plot-1.svg", "width": "100%", "label": "fig:r-a-1"},
             "content": [t("Counts by year")]},
            {"type": "tableFigure", "attrs": {"label": "tab:r-a-1"}, "content": [
                {"type": "table", "content": [
                    {"type": "tableRow", "content": [cell("tableHeader", "navn"), cell("tableHeader", "n")]},
                    {"type": "tableRow", "content": [cell("tableCell", "Øl"), cell("tableCell", "2")]}
                ]},
                {"type": "tableCaption", "content": [t("Drinks")]}
            ]}
        ]},
        {"type": "paragraph", "content": [t("See "), {"type": "crossRef", "attrs": {"target": "fig:r-a-1"}}, t(".")]},
        {"type": "rBlock", "attrs": {"uid": "b"}, "content": [{"type": "rCode"}]}
    ]})
}

fn folder(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("scrift-r-core-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("assets")).unwrap();
    std::fs::write(
        dir.join("assets/r-plot-1.svg"),
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="300" height="200"><rect width="300" height="200"/></svg>"#,
    )
    .unwrap();
    dir
}

fn typst(doc: &Value, layout: &Layout) -> String {
    let options = convert::Options {
        lang: "en".into(),
        bibliography: None,
        layout: layout.clone(),
        markers: true,
    };
    template::document(&convert::to_typst_with(doc, &options), layout, "en")
}

#[test]
fn results_are_typeset_and_code_only_when_shown() {
    let dir = folder("pdf");
    let engine = |source: &str| {
        Engine::new(&dir)
            .compile(source)
            .map_err(|p| {
                format!(
                    "{:?}\n{source}",
                    p.iter().map(|p| &p.message).collect::<Vec<_>>()
                )
            })
            .unwrap()
    };
    let hidden = Layout::default();
    let shown = Layout {
        r_show_code: true,
        ..Layout::default()
    };
    // (the block's own choice, the document's, code in the report)
    for (own, layout, code) in [
        ("", &hidden, false),
        ("", &shown, true),
        ("show", &hidden, true),
        ("hide", &shown, false),
    ] {
        let source = typst(&report(own), layout);
        assert_eq!(source.contains("plot(d$n)"), code, "{own}");
        assert!(source.contains("ærlig") && source.contains("Counts by year"));
        assert!(source.contains("<fig:r-a-1>"));
        engine(&source);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_word_copy_has_the_same() {
    let dir = folder("word");
    let layout = Layout::default();
    for (own, code) in [("", false), ("show", true)] {
        let options = WordOptions {
            lang: "en",
            layout: &layout,
            bibliography: None,
            title: "R",
            comments: &[],
        };
        let mut raster =
            |_: &str, _: f64| -> Result<(Vec<u8>, u32, u32), String> { Err("no pictures".into()) };
        let bytes = docx::export(&report(own), &dir, &options, &mut raster).unwrap();
        // Read back with Word import.
        let mut store = |_: &str, _: &[u8]| -> Result<String, String> { Err("none".into()) };
        let mut ok = |_: &str, _: bool| true;
        let back = docx_import::import(&bytes, &mut store, &mut ok)
            .unwrap()
            .doc
            .to_string();
        assert_eq!(back.contains("plot(d$n)"), code, "{own}");
        for text in ["ærlig", "Counts by year", "Drinks", "Øl"] {
            assert!(back.contains(text), "{text}");
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn attached_data_is_kept_in_the_file() {
    let dir = folder("data");
    std::fs::create_dir_all(dir.join("data")).unwrap();
    std::fs::write(dir.join("document.json"), "{}").unwrap();
    std::fs::write(dir.join("data/tal.csv"), "n\n1\n").unwrap();
    let file = dir.join("Report.scrift");
    package::pack(&dir, &file).unwrap();
    package::unpack(&file, &dir.join("out")).unwrap();
    assert_eq!(
        std::fs::read_to_string(dir.join("out/data/tal.csv")).unwrap(),
        "n\n1\n"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
