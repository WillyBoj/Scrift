//! Converts a LaTeX document (.tex or a zipped project) to Scrift JSON and
//! typesets it, for checking:
//! `cargo run --example latex_import -- file.tex <output folder>`.
use scrift_core::convert::{self, Bibliography, Options};
use scrift_core::latex_import::{self, Project};
use scrift_core::{Engine, assets, refs, template};

fn main() {
    let src = std::path::PathBuf::from(std::env::args().nth(1).expect("tex or zip"));
    let out = std::path::PathBuf::from(std::env::args().nth(2).expect("output folder"));
    std::fs::create_dir_all(&out).unwrap();
    let project = Project::open(&src).expect("open");
    let mut store = |name: &str, bytes: &[u8]| assets::import_bytes(&out, name, bytes);
    let mut engine = Engine::new(&out);
    let fonts = engine.font_families();
    let mut check = |m: &str, d: bool| engine.math_svg(m, d, 11.0).is_ok();
    let imported = latex_import::import(&project, &mut store, &mut check, &fonts).expect("import");
    std::fs::write(
        out.join("document.json"),
        serde_json::to_string_pretty(&imported.doc).unwrap(),
    )
    .unwrap();
    println!("language: {}", imported.language);
    println!("citation style: {:?}", imported.citation_style);
    for n in &imported.notes {
        println!("note: {n}");
    }
    let bibliography = (!imported.references.is_empty()).then(|| {
        std::fs::write(
            out.join("library.bib"),
            refs::merge(&imported.references, None),
        )
        .unwrap();
        Bibliography {
            file: "library.bib".into(),
            style: imported
                .citation_style
                .clone()
                .unwrap_or_else(|| "elsevier-vancouver".into()),
            keys: imported.references.iter().map(|r| r.key.clone()).collect(),
        }
    });
    let options = Options {
        lang: imported.language.clone(),
        layout: imported.layout.clone(),
        bibliography,
        ..Default::default()
    };
    let doc = assets::apply_crops(&imported.doc, &out);
    let source = template::document(
        &convert::to_typst_with(&doc, &options),
        &imported.layout,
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
