//! Builds the example document shown in the README (all data invented):
//! `cargo run --example demo -- figure.pdf "docs/example/Example paper.scrift"`
//!
//! The figure is any PDF (the README's is drawn by matplotlib from made-up
//! numbers); it goes in as a vector figure, like a figure from R or Stata.
use serde_json::{Value, json};

fn t(text: &str) -> Value {
    json!({"type": "text", "text": text})
}
fn italic(text: &str) -> Value {
    json!({"type": "text", "text": text, "marks": [{"type": "italic"}]})
}
fn p(parts: Vec<Value>) -> Value {
    json!({"type": "paragraph", "content": parts})
}
fn h(level: u8, text: &str) -> Value {
    json!({"type": "heading", "attrs": {"level": level}, "content": [t(text)]})
}
fn cite(keys: &[&str]) -> Value {
    json!({"type": "citation", "attrs": {"keys": keys}})
}
fn math(m: &str) -> Value {
    json!({"type": "mathInline", "attrs": {"math": m}})
}
fn reference(target: &str) -> Value {
    json!({"type": "crossRef", "attrs": {"target": target}})
}
fn cell(kind: &str, text: &str, attrs: Value) -> Value {
    json!({"type": kind, "attrs": attrs, "content": [p(vec![t(text)])]})
}

const BIB: &str = r#"@article{kaplan1958,
  author = {Kaplan, E. L. and Meier, Paul},
  title = {Nonparametric Estimation from Incomplete Observations},
  journal = {Journal of the American Statistical Association},
  year = {1958},
  volume = {53},
  number = {282},
  pages = {457--481},
  doi = {10.1080/01621459.1958.10501452}
}
@article{cox1972,
  author = {Cox, D. R.},
  title = {Regression Models and Life-Tables},
  journal = {Journal of the Royal Statistical Society. Series B (Methodological)},
  year = {1972},
  volume = {34},
  number = {2},
  pages = {187--220},
  doi = {10.1111/j.2517-6161.1972.tb00899.x}
}
@article{schmidt2014,
  author = {Schmidt, Morten and Pedersen, Lars and S{\o}rensen, Henrik Toft},
  title = {The {Danish} Civil Registration System as a tool in epidemiology},
  journal = {European Journal of Epidemiology},
  year = {2014},
  volume = {29},
  number = {8},
  pages = {541--549},
  doi = {10.1007/s10654-014-9930-3}
}
"#;

fn main() {
    // A STROBE participant flow, drawn as Insert → Drawing makes it.
    let flow = json!({"w": 430, "h": 150, "shapes": [
        {"id": "a", "kind": "box", "x": 10, "y": 5, "w": 200, "h": 36, "text": "Adults in the register\n(n = 12 400)"},
        {"id": "x", "kind": "box", "x": 240, "y": 46, "w": 185, "h": 50, "text": "Excluded (n = 400)\n• No questionnaire (n = 290)\n• Poor sleep at start (n = 110)", "align": "left", "size": 9},
        {"id": "b", "kind": "box", "x": 10, "y": 105, "w": 200, "h": 36, "text": "Followed and analysed\n(n = 12 000)", "fill": "#eef3fb"}
    ], "links": [
        {"id": "l1", "from": "a", "to": "b", "head": "end", "pts": [[110, 41], [110, 105]]},
        {"id": "l2", "from": "l1", "to": "x", "head": "end", "pts": [[110, 73], [240, 73]]}
    ]})
    .to_string();

    let mut args = std::env::args().skip(1);
    let figure = std::path::PathBuf::from(args.next().expect("figure PDF"));
    let target = std::path::PathBuf::from(args.next().expect("output .scrift file"));

    let table = {
        let head = |c: &str| cell("tableHeader", c, json!({}));
        let mut rows = vec![
            json!({"type": "tableRow", "content": [
                cell("tableHeader", "Coffee", json!({"rowspan": 2})),
                cell("tableHeader", "Participants", json!({"colspan": 2})),
                cell("tableHeader", "Poor sleep", json!({"colspan": 2})),
                cell("tableHeader", "Hazard ratio (95% CI)", json!({"rowspan": 2}))]}),
            json!({"type": "tableRow", "content": [head("n"), head("%"), head("n"), head("Rate")]}),
        ];
        for r in [
            ["None", "3 912", "32.6", "601", "15.4", "1 (reference)"],
            [
                "1–2 cups/day",
                "5 207",
                "43.4",
                "642",
                "12.3",
                "0.81 (0.73–0.90)",
            ],
            [
                "3+ cups/day",
                "2 881",
                "24.0",
                "553",
                "19.2",
                "1.24 (1.10–1.39)",
            ],
        ] {
            rows.push(json!({"type": "tableRow", "content": r.iter().map(|c| cell("tableCell", c, json!({}))).collect::<Vec<_>>()}));
        }
        rows.push(json!({"type": "tableRow", "content": [
            cell("tableCell", "Total", json!({})), cell("tableCell", "12 000", json!({})),
            cell("tableCell", "100", json!({})), cell("tableCell", "1 796", json!({})),
            cell("tableCell", "14.9", json!({})), cell("tableCell", "–", json!({}))]}));
        json!({"type": "tableFigure", "attrs": {
            "label": "tab:results", "style": "booktabs", "width": "full", "numbers": "right",
            "headerBold": "yes", "notes": "Rate: per 1 000 person-years. CI: confidence interval. Hazard ratios adjusted for age and sex.\nAll numbers in this document are invented."
        }, "content": [
            {"type": "table", "content": rows},
            {"type": "tableCaption", "content": [t("Poor sleep by daily coffee drinking")]}
        ]})
    };

    let doc = json!({"type": "doc", "content": [
        {"type": "title", "content": [t("Coffee drinking and sleep quality: a cohort study")]},
        p(vec![italic("An example document made with Scrift. The study and all its numbers are invented.")]),
        h(1, "Introduction"),
        p(vec![t("Sleep problems are common, and coffee is the most widely used stimulant. Time-to-event methods "), cite(&["kaplan1958", "cox1972"]), t(" let us follow when poor sleep first appears, while people enter and leave the study at different times.")]),
        h(1, "Methods"),
        h(2, "Participants"),
        p(vec![t("We followed 12 000 adults identified through a population register "), cite(&["schmidt2014"]), t(" for up to 12 years, from their first questionnaire until poor sleep, emigration or the end of follow-up. "), reference("fig:flow"), t(" shows who was included.")]),
        {"type": "figure", "attrs": {"src": "", "width": "100%", "label": "fig:flow", "drawing": flow}, "content": [t("Participant flow (a drawing made in Scrift)")]},
        h(2, "Statistical analysis"),
        p(vec![t("Survival without poor sleep was estimated by the Kaplan–Meier method "), cite(&["kaplan1958"]), t(". Hazard ratios came from a Cox model "), cite(&["cox1972"]), t(", in which the hazard at time "), math("t"), t(" for a person with covariates "), math("x"), t(" is")]),
        {"type": "mathBlock", "attrs": {"math": "h(t | x) = h_0(t) exp(beta^T x)", "numbered": true, "label": "eq:cox"}},
        p(vec![t("where "), math("h_0(t)"), t(" is the baseline hazard, left unspecified, and "), math("exp(beta_j)"), t(" is the hazard ratio for covariate "), math("j"), t(" ("), reference("eq:cox"), t(").")]),
        h(1, "Results"),
        p(vec![t("During follow-up, 1 796 participants reported poor sleep ("), reference("tab:results"), t("). Drinking one or two cups a day went with less poor sleep than none, and three or more cups with more ("), reference("fig:curves"), t(").")]),
        table,
        {"type": "figure", "attrs": {"src": "assets/sleep-curves.pdf", "width": "75%", "label": "fig:curves"}, "content": [t("Proportion without poor sleep, by daily coffee drinking (Kaplan–Meier)")]},
        h(1, "Discussion"),
        p(vec![t("In this invented cohort, moderate coffee drinking went with better sleep and heavy drinking with worse. The figure is a vector PDF straight from the analysis, so it stays sharp at any zoom, and the table, equation and figure are numbered and referred to automatically.")]),
        {"type": "bibliography"}
    ]});

    let folder = std::env::temp_dir().join(format!("scrift-demo-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(folder.join("assets")).unwrap();
    std::fs::copy(&figure, folder.join("assets/sleep-curves.pdf")).expect("figure");
    std::fs::write(folder.join("document.json"), doc.to_string()).unwrap();
    std::fs::write(folder.join("references.bib"), BIB).unwrap();
    std::fs::write(
        folder.join("settings.json"),
        json!({"language": "en", "citation_style": "elsevier-vancouver", "layout": scrift_core::layout::Layout::default()}).to_string(),
    )
    .unwrap();
    if let Some(dir) = target.parent() {
        std::fs::create_dir_all(dir).unwrap();
    }
    let _ = std::fs::remove_file(&target);
    scrift_core::package::pack(&folder, &target).unwrap();
    let _ = std::fs::remove_dir_all(&folder);
    println!("wrote {}", target.display());
}
