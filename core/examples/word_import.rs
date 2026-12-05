//! Converts a .docx to Scrift JSON and typesets it, for checking:
//! `cargo run --example word_import -- file.docx <output folder>`.
use scrift_core::convert::{self, Options};
use scrift_core::{Engine, assets, docx_import, template};

fn main() {
    let src = std::path::PathBuf::from(std::env::args().nth(1).expect("docx"));
    let out = std::path::PathBuf::from(std::env::args().nth(2).expect("output folder"));
    std::fs::create_dir_all(&out).unwrap();
    let data = std::fs::read(&src).unwrap();
    let root = out.clone();
    let mut store = |name: &str, bytes: &[u8]| assets::import_bytes(&root, name, bytes);
    let mut math_engine = Engine::new(&out);
    let mut check = |m: &str, d: bool| math_engine.math_svg(m, d, 11.0).is_ok();
    let imported = docx_import::import(&data, &mut store, &mut check).expect("import");
    std::fs::write(
        out.join("document.json"),
        serde_json::to_string_pretty(&imported.doc).unwrap(),
    )
    .unwrap();
    println!("language: {}", imported.language);
    for n in &imported.notes {
        println!("note: {n}");
    }
    let options = Options {
        lang: imported.language.clone(),
        ..Default::default()
    };
    let source = template::paper_in(
        &convert::to_typst_with(&imported.doc, &options),
        &imported.language,
    );
    std::fs::write(out.join("main.typ"), &source).unwrap();
    let mut engine = Engine::new(&out);
    match engine.compile(&source) {
        Ok(c) => {
            Engine::export_pdf(&c, &out.join("imported.pdf")).unwrap();
            println!("typeset: {} pages", c.document.pages().len());
        }
        Err(e) => println!(
            "ERRORS {:?}",
            e.iter().map(|p| &p.message).collect::<Vec<_>>()
        ),
    }
}
