//! Typesets one sample document in every design (and a few hand-made
//! layouts) to PDFs, for eyeballing during development:
//! `cargo run --example designs -- <output folder>`.
use scrift_core::convert::{self, Options};
use scrift_core::layout::{DESIGNS, Layout};
use scrift_core::{Engine, template};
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
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="400" height="160"><rect width="400" height="160" fill="#f4f1ec"/><polyline points="20,140 120,120 220,80 380,30" fill="none" stroke="#8a3b2e" stroke-width="3"/><polyline points="20,140 120,132 220,115 380,95" fill="none" stroke="#3b5e8a" stroke-width="3"/></svg>"##,
    )
    .unwrap();
    let doc = sample();
    let mut layouts: Vec<(String, Layout)> = DESIGNS
        .iter()
        .map(|d| (d.to_string(), Layout::preset(d)))
        .collect();
    let mut custom = Layout::preset("paper");
    custom.numbering = "I.A.1".into();
    custom.numbered_depth = 2;
    custom.page_numbers = "top-right".into();
    custom.page_number_format = "page-of".into();
    custom.header_text = "Draft – not for circulation".into();
    custom.header_align = "left".into();
    custom.contents.page_numbers = "inline".into();
    custom.contents.dots = false;
    custom.contents.title = "Table of contents".into();
    custom.columns = 3;
    custom.body_font = "Libertinus Serif".into();
    custom.headings[0].small_caps = true;
    layouts.push(("custom".into(), custom));
    let mut none = Layout::preset("report");
    none.numbering = "none".into();
    layouts.push(("unnumbered".into(), none));

    let mut engine = Engine::new(&out);
    for (name, layout) in layouts {
        for lang in ["en", "da"] {
            let options = Options {
                lang: lang.into(),
                bibliography: None,
                layout: layout.clone(),
                markers: false,
            };
            let source = template::document(&convert::to_typst_with(&doc, &options), &layout, lang);
            std::fs::write(out.join(format!("{name}-{lang}.typ")), &source).unwrap();
            match engine.compile(&source) {
                Ok(c) => {
                    for w in &c.warnings {
                        println!("{name}/{lang} warning: {}", w.message);
                    }
                    Engine::export_pdf(&c, &out.join(format!("{name}-{lang}.pdf"))).unwrap();
                    println!("{name}/{lang}: {} pages", c.document.pages().len());
                }
                Err(e) => {
                    for p in e {
                        println!(
                            "{name}/{lang} ERROR line {:?}: {} {:?}",
                            p.line, p.message, p.hints
                        );
                    }
                }
            }
        }
    }
}
