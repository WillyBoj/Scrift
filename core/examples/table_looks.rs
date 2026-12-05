//! Renders a wide results table (10 columns, a merged label column) with
//! different Table → Design… settings, for checking by eye:
//! `cargo run --example table_looks -- out_folder`
use scrift_core::{Engine, convert, template};
use serde_json::{Value, json};

fn cell(kind: &str, text: &str, attrs: Value) -> Value {
    json!({"type": kind, "attrs": attrs, "content": [{"type": "paragraph", "content": [{"type": "text", "text": text}]}]})
}

fn results_table(attrs: Value, caption: &str) -> Value {
    let head = [
        "Total N (%)",
        "Death N (%)",
        "Total time at risk",
        "Mortality rate in 100,000 person-years",
        "Mortality rate ratio",
        "Crude HR (95% CI)",
        "Adjusted HR (95% CI)",
        "Literature results HR (95% CI)",
    ];
    let mut first = vec![cell(
        "tableHeader",
        "Cancer Mortality",
        json!({"colspan": 2}),
    )];
    first.extend(head.iter().map(|h| cell("tableHeader", h, json!({}))));
    let mut rows = vec![json!({"type": "tableRow", "content": first})];
    let mut overall = vec![cell("tableCell", "Overall", json!({"colspan": 2}))];
    overall.extend(
        [
            "16606 (100%)",
            "474 (100%)",
            "222499.80",
            "213.03",
            "-",
            "-",
            "-",
            "-",
        ]
        .iter()
        .map(|t| cell("tableCell", t, json!({}))),
    );
    rows.push(json!({"type": "tableRow", "attrs": {"lineBelow": "0.5"}, "content": overall}));
    let data = [
        [
            "0 h (ref)",
            "7936 (47.4%)",
            "286 (60.3%)",
            "105290.98",
            "271.63",
            "1",
            "1",
            "1",
            "1",
        ],
        [
            "< 1 h",
            "224 (1.3%)",
            "7 (1.5%)",
            "3037.57",
            "230.45",
            "0.85",
            "0.84 (0.40-1.78)",
            "0.99 (0.47-2.10)",
            "0.95 (0.89-1.01)",
        ],
        [
            "1- <4h",
            "5957 (36.1%)",
            "126 (26.6%)",
            "80689.09",
            "156.15",
            "0.57",
            "0.57 (0.46-0.70)",
            "0.64 (0.52-0.80)",
            "0.93 (0.88-0.98)",
        ],
        [
            "4-7 h",
            "2039 (12.3%)",
            "49 (10.3%)",
            "27440.81",
            "178.57",
            "0.66",
            "0.65 (0.48-0.89)",
            "0.75 (0.55-1.02)",
            "0.90 (0.85-0.95)",
        ],
        [
            "> 7 h",
            "450 (2.8%)",
            "6 (1.3%)",
            "6041.40",
            "99.31",
            "0.37",
            "0.36 (0.16-0.82)",
            "0.39 (0.17-0.87)",
            "0.89 (0.84-0.94)",
        ],
    ];
    for (i, r) in data.iter().enumerate() {
        let mut cells = vec![];
        if i == 0 {
            cells.push(cell(
                "tableCell",
                "Physical Activity (h/week)",
                json!({"rowspan": 5}),
            ));
        }
        cells.extend(r.iter().map(|t| cell("tableCell", t, json!({}))));
        rows.push(json!({"type": "tableRow", "content": cells}));
    }
    json!({"type": "tableFigure", "attrs": attrs, "content": [
        {"type": "table", "content": rows},
        {"type": "tableCaption", "content": [{"type": "text", "text": caption}]}
    ]})
}

fn main() {
    // `-- --typ doc.json`: print the Typst for a saved document.
    if std::env::args().nth(1).as_deref() == Some("--typ") {
        let path = std::env::args().nth(2).expect("document.json");
        let doc: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        println!("{}", convert::to_typst(&doc));
        return;
    }
    let out = std::path::PathBuf::from(std::env::args().nth(1).expect("output folder"));
    std::fs::create_dir_all(&out).unwrap();
    let looks = [
        (
            "Grid, full width (the old problem)",
            json!({"style": "grid", "width": "full", "fontSize": "9"}),
        ),
        (
            "Grid, full width, 11 pt: too wide, so the text is made smaller",
            json!({"style": "grid", "width": "full"}),
        ),
        (
            "Academic, fit content",
            json!({"style": "booktabs", "width": "natural", "fontSize": "9"}),
        ),
        (
            "Academic, full, numbers right, bold header, notes",
            json!({"style": "booktabs", "width": "full", "fontSize": "8", "numbers": "right", "headerBold": "yes", "headerAlign": "center", "notes": "HR: hazard ratio. CI: confidence interval.\nAdjusted for age, sex and education."}),
        ),
        (
            "Custom lines and widths",
            json!({"style": "booktabs", "width": "full", "fontSize": "8", "rowLines": "0.3", "colLines": "0.3", "frame": "0.8", "headRule": "1.2", "valign": "top", "padding": "2,4", "colWidths": "1.6cm,1.2cm,auto,auto,auto,auto,auto,auto,auto,auto|0,0,0,0,0,0,0,0,0,0"}),
        ),
        (
            "Landscape, breakable, Source Sans",
            json!({"style": "striped", "width": "full", "fontSize": "10", "landscape": "yes", "breakable": "yes", "font": "Source Sans 3", "headerFill": "#1f3a5f", "firstColBold": "yes"}),
        ),
    ];
    let blocks: Vec<Value> = looks
        .iter()
        .map(|(name, attrs)| results_table(attrs.clone(), name))
        .collect();
    let doc = json!({"type": "doc", "content": blocks});
    // With a second argument: also a .scrift document holding the table,
    // for trying the editor and Table → Design….
    if let Some(file) = std::env::args().nth(2) {
        let folder = out.join("doc");
        std::fs::create_dir_all(&folder).unwrap();
        let mut table = results_table(
            json!({"style": "grid", "width": "full", "label": "tab:results"}),
            "Table of results",
        );
        table["content"][0]["content"][0]["content"][0]["attrs"]["colwidth"] = json!([290]);
        let d = json!({"type": "doc", "content": [
            {"type": "heading", "attrs": {"level": 1}, "content": [{"type": "text", "text": "Results"}]},
            table,
            {"type": "paragraph", "content": [{"type": "text", "text": "In the final dataset we observed that out of 16606 participants, 1677 died during the follow-up."}]}
        ]});
        std::fs::write(folder.join("document.json"), d.to_string()).unwrap();
        scrift_core::package::pack(&folder, std::path::Path::new(&file)).unwrap();
        println!("wrote {file}");
    }
    let body = convert::to_typst(&doc);
    std::fs::write(out.join("tables.typ"), &body).unwrap();
    let source = template::document(&body, &Default::default(), "en");
    let mut engine = Engine::new(&out);
    match engine.compile(&source) {
        Ok(c) => {
            Engine::export_pdf(&c, &out.join("tables.pdf")).unwrap();
            println!(
                "{} pages, {} warnings",
                c.document.pages().len(),
                c.warnings.len()
            );
            for w in &c.warnings {
                println!("warning: {}", w.message);
            }
        }
        Err(p) => {
            for e in p {
                println!("error: {}", e.message);
            }
            std::process::exit(1);
        }
    }
}
