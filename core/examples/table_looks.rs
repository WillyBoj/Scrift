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
        "Event N (%)",
        "Total time at risk",
        "Rate per 1,000 person-years",
        "Rate ratio",
        "Crude HR (95% CI)",
        "Adjusted HR (95% CI)",
        "Sensitivity analysis HR (95% CI)",
    ];
    let mut first = vec![cell("tableHeader", "Outcome", json!({"colspan": 2}))];
    first.extend(head.iter().map(|h| cell("tableHeader", h, json!({}))));
    let mut rows = vec![json!({"type": "tableRow", "content": first})];
    let mut overall = vec![cell("tableCell", "Overall", json!({"colspan": 2}))];
    overall.extend(
        [
            "10000 (100%)",
            "500 (100%)",
            "80000.00",
            "6.25",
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
            "4000 (40.0%)",
            "240 (48.0%)",
            "31500.00",
            "7.62",
            "1",
            "1",
            "1",
            "1",
        ],
        [
            "< 1 h",
            "500 (5.0%)",
            "25 (5.0%)",
            "4000.00",
            "6.25",
            "0.82",
            "0.82 (0.54-1.24)",
            "0.88 (0.58-1.33)",
            "0.90 (0.59-1.37)",
        ],
        [
            "1- <4h",
            "3000 (30.0%)",
            "135 (27.0%)",
            "24000.00",
            "5.63",
            "0.74",
            "0.74 (0.60-0.91)",
            "0.79 (0.64-0.98)",
            "0.80 (0.64-1.00)",
        ],
        [
            "4-7 h",
            "2000 (20.0%)",
            "84 (16.8%)",
            "16400.00",
            "5.12",
            "0.67",
            "0.67 (0.52-0.86)",
            "0.73 (0.57-0.94)",
            "0.74 (0.56-0.98)",
        ],
        [
            "> 7 h",
            "500 (5.0%)",
            "16 (3.2%)",
            "4100.00",
            "3.90",
            "0.51",
            "0.51 (0.31-0.85)",
            "0.56 (0.34-0.93)",
            "0.58 (0.34-0.99)",
        ],
    ];
    for (i, r) in data.iter().enumerate() {
        let mut cells = vec![];
        if i == 0 {
            cells.push(cell(
                "tableCell",
                "Exposure (h/week)",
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
            {"type": "paragraph", "content": [{"type": "text", "text": "Of 10000 participants, 500 had an event during follow-up. All numbers here are invented."}]}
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
