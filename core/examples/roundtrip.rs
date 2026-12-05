//! Exports each tricky line as its own paragraph so the PDF text can be
//! compared with the input (checked with pdftotext during development).
use scrift_core::{Engine, convert, template};
use serde_json::json;

#[path = "../tests/convert.rs"]
#[allow(dead_code)]
mod cases;

fn main() {
    let out = std::path::PathBuf::from(std::env::args().nth(1).expect("output folder"));
    std::fs::create_dir_all(&out).unwrap();
    let content: Vec<_> = cases::NASTY
        .iter()
        .map(|t| json!({"type": "paragraph", "content": [{"type": "text", "text": t}]}))
        .collect();
    let doc = json!({"type": "doc", "content": content});
    let source = format!(
        "#set page(width: 40cm, height: auto)\n#set par(first-line-indent: 0pt)\n{}",
        convert::to_typst(&doc)
    );
    let _ = template::paper("");
    let mut engine = Engine::new(&out);
    let compiled = engine.compile(&source).expect("compiles");
    Engine::export_pdf(&compiled, &out.join("roundtrip.pdf")).unwrap();
}
