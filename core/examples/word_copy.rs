//! Writes a Word copy of the sample document, with citations and a
//! table, for checking in Word: `cargo run --example word_copy -- <folder>`.
use scrift_core::Engine;
use scrift_core::docx::{self, WordOptions};
use scrift_core::layout::Layout;
use serde_json::{Value, json};

fn text(t: &str) -> Value {
    json!({"type": "text", "text": t})
}
fn para(t: &str) -> Value {
    json!({"type": "paragraph", "content": [text(t)]})
}
fn heading(level: u8, t: &str, label: &str) -> Value {
    json!({"type": "heading", "attrs": {"level": level, "label": label}, "content": [text(t)]})
}
fn list(kind: &str, attrs: Value, items: &[&str]) -> Value {
    json!({"type": kind, "attrs": attrs, "content": items.iter().map(|i| json!({"type": "listItem", "content": [para(i)]})).collect::<Vec<_>>()})
}

const LOREM: &str = "Register-based studies follow whole populations over long periods. Each person is linked across registers by a personal identification number, so exposures, outcomes and covariates can be measured without recall bias. The price is that only what was recorded for administrative purposes can be studied, and definitions change over time.";

fn sample() -> Value {
    let mut blocks = vec![
        json!({"type": "title", "content": [text("Type 2 diabetes and later dementia: a nationwide cohort study")]}),
        para("Ada Example, Department of Epidemiology"),
        json!({"type": "tableOfContents", "attrs": {"depth": 3}}),
        heading(1, "Introduction", "sec:intro"),
        para(LOREM),
        para(LOREM),
        heading(2, "Aims", "sec:aims"),
        para("We had three aims:"),
        list(
            "orderedList",
            json!({"numbering": "a)"}),
            &[
                "estimate the risk",
                "compare with controls",
                "study effect modification",
            ],
        ),
        heading(1, "Methods", "sec:methods"),
        heading(2, "Data sources", "sec:data"),
        para(LOREM),
        list(
            "bulletList",
            json!({"marker": "dash"}),
            &[
                "The National Patient Register",
                "The Register of Medicinal Product Statistics",
            ],
        ),
        heading(3, "Linkage", "sec:link"),
        para(LOREM),
        heading(4, "Sensitivity analyses", "sec:sens"),
        para(LOREM),
        json!({"type": "figure", "attrs": {"src": "chart.svg", "width": "span", "placement": "top", "label": "fig:chart"}, "content": [text("Cumulative incidence of dementia by diabetes status.")]}),
        json!({"type": "paragraph", "content": [text("See "), json!({"type": "crossRef", "attrs": {"target": "fig:chart"}}), text(", "), json!({"type": "crossRef", "attrs": {"target": "sec:link"}}), text(" and "), json!({"type": "crossRef", "attrs": {"target": "sec:sens"}}), text(".")]}),
        heading(1, "Results", "sec:results"),
    ];
    for _ in 0..6 {
        blocks.push(para(LOREM));
    }
    blocks.push(heading(1, "Discussion", "sec:disc"));
    for _ in 0..4 {
        blocks.push(para(LOREM));
    }
    json!({"type": "doc", "content": blocks})
}

fn main() {
    let out = std::path::PathBuf::from(std::env::args().nth(1).expect("output folder"));
    std::fs::create_dir_all(&out).unwrap();
    std::fs::write(
        out.join("chart.svg"),
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="400" height="160"><rect width="400" height="160" fill="#f4f1ec"/><polyline points="20,140 120,120 220,80 380,30" fill="none" stroke="#8a3b2e" stroke-width="3"/></svg>"##,
    )
    .unwrap();
    std::fs::write(out.join("references.bib"), "@article{smith2020, title = {Incidence of diabetes in {Denmark}}, author = {Smith, Anna and Jensen, Lars}, year = {2020}, journal = {Clinical Epidemiology}, volume = {12}, pages = {1--9}}\n@book{rothman2008, title = {Modern Epidemiology}, author = {Rothman, Kenneth J. and Greenland, Sander}, year = {2008}, publisher = {Lippincott}}").unwrap();
    let mut doc = sample();
    let blocks = doc["content"].as_array_mut().unwrap();
    blocks.insert(5, json!({"type": "paragraph", "content": [
        text("Diabetes is common "),
        json!({"type": "citation", "attrs": {"keys": ["smith2020"], "supplement": "", "form": "normal"}}),
        text(" and well studied "),
        json!({"type": "citation", "attrs": {"keys": ["rothman2008", "smith2020"], "supplement": "p. 12", "form": "normal"}}),
        text(". "),
        json!({"type": "text", "text": "Bold", "marks": [{"type": "bold"}]}),
        text(", "),
        json!({"type": "text", "text": "italic", "marks": [{"type": "italic"}]}),
        text(" and x"),
        json!({"type": "text", "text": "2", "marks": [{"type": "superscript"}]}),
        text(".")
    ]}));
    let cell = |kind: &str, t: &str, attrs: Value| json!({"type": kind, "attrs": attrs, "content": [para(t)]});
    blocks.push(json!({"type": "tableFigure", "attrs": {"style": "booktabs", "captionPosition": "above", "label": "tab:base"}, "content": [
        {"type": "table", "content": [
            {"type": "tableRow", "content": [cell("tableHeader", "Characteristic", json!({"rowspan": 2})), cell("tableHeader", "Cases", json!({"colspan": 2, "align": "center"}))]},
            {"type": "tableRow", "content": [cell("tableHeader", "n", json!({"align": "right"})), cell("tableHeader", "%", json!({"align": "right"}))]},
            {"type": "tableRow", "content": [cell("tableCell", "Women", json!({})), cell("tableCell", "2,190", json!({"align": "right"})), cell("tableCell", "52.0", json!({"align": "right"}))]}
        ]},
        {"type": "tableCaption", "content": [text("Baseline characteristics")]}
    ]}));
    blocks.push(json!({"type": "paragraph", "content": [text("As shown in "), json!({"type": "crossRef", "attrs": {"target": "tab:base"}}), text(".")]}));
    for design in ["paper", "report"] {
        let layout = Layout::preset(design);
        let mut engine = Engine::new(&out);
        let mut raster = |src: &str, w: f64| engine.rasterize(src, w);
        let options = WordOptions {
            lang: "en",
            layout: &layout,
            bibliography: Some(("references.bib", "apa")),
            title: "Type 2 diabetes",
            comments: &[],
        };
        let bytes = docx::export(&doc, &out, &options, &mut raster).expect("docx");
        std::fs::write(out.join(format!("{design}.docx")), bytes).unwrap();
        println!("wrote {design}.docx");
    }
}
