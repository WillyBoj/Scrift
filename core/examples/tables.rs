//! Renders a sample Table 1 in each style, for eyeballing during development.
use scrift_core::{Engine, convert, template};
use serde_json::json;

fn cell(kind: &str, text: &str, attrs: serde_json::Value) -> serde_json::Value {
    json!({"type": kind, "attrs": attrs, "content": [{"type": "paragraph", "content": [{"type": "text", "text": text}]}]})
}

fn main() {
    let out = std::path::PathBuf::from(std::env::args().nth(1).expect("output folder"));
    std::fs::create_dir_all(&out).unwrap();
    let mut blocks = vec![];
    for (style, size) in [
        ("booktabs", "normal"),
        ("striped", "small"),
        ("grid", "normal"),
    ] {
        let rows = vec![
            json!({"type": "tableRow", "content": [
                cell("tableHeader", "Characteristic", json!({"rowspan": 2})),
                cell("tableHeader", "Cases (n = 4,210)", json!({"colspan": 2, "align": "center"})),
                cell("tableHeader", "Controls (n = 42,100)", json!({"colspan": 2, "align": "center"})),
            ]}),
            json!({"type": "tableRow", "content": [
                cell("tableHeader", "n", json!({"align": "right"})), cell("tableHeader", "%", json!({"align": "right"})),
                cell("tableHeader", "n", json!({"align": "right"})), cell("tableHeader", "%", json!({"align": "right"})),
            ]}),
            json!({"type": "tableRow", "content": [
                cell("tableCell", "Women", json!({})), cell("tableCell", "2,190", json!({"align": "right"})), cell("tableCell", "52.0", json!({"align": "right"})),
                cell("tableCell", "21,893", json!({"align": "right"})), cell("tableCell", "52.0", json!({"align": "right"})),
            ]}),
            json!({"type": "tableRow", "content": [
                cell("tableCell", "Age 18–39", json!({})), cell("tableCell", "1,011", json!({"align": "right"})), cell("tableCell", "24.0", json!({"align": "right"})),
                cell("tableCell", "10,104", json!({"align": "right"})), cell("tableCell", "24.0", json!({"align": "right"})),
            ]}),
            json!({"type": "tableRow", "content": [
                cell("tableCell", "Higher education", json!({})), cell("tableCell", "1,389", json!({"align": "right"})), cell("tableCell", "33.0", json!({"align": "right"})),
                cell("tableCell", "14,735", json!({"align": "right"})), cell("tableCell", "35.0", json!({"align": "right"})),
            ]}),
        ];
        blocks.push(json!({"type": "paragraph", "content": [{"type": "text", "text": format!("Style: {style}, size: {size}")}]}));
        blocks.push(json!({"type": "tableFigure", "attrs": {"style": style, "fontSize": size, "captionPosition": "above", "label": format!("tab:{style}")},
            "content": [{"type": "table", "content": rows}, {"type": "tableCaption", "content": [{"type": "text", "text": "Baseline characteristics of cases and controls"}]}]}));
    }
    let doc = json!({"type": "doc", "content": blocks});
    let mut engine = Engine::new(&out);
    let compiled = engine
        .compile(&template::paper(&convert::to_typst(&doc)))
        .expect("compiles");
    Engine::export_pdf(&compiled, &out.join("tables.pdf")).unwrap();
}
