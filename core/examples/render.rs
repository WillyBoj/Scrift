//! Typesets a document (Scrift JSON) to a PDF, to look at layout details:
//! `cargo run -p scrift-core --example render -- doc.json out.pdf [layout.json]`.
use scrift_core::{Engine, convert, layout::Layout, template};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let doc: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&args[1]).unwrap()).unwrap();
    let layout: Layout = match args.get(3) {
        Some(p) => serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap(),
        None => Layout::default(),
    };
    let options = convert::Options {
        lang: "en".into(),
        bibliography: None,
        layout: layout.sanitized(),
        markers: false,
    };
    let source = template::document(
        &convert::to_typst_with(&doc, &options),
        &options.layout,
        "en",
    );
    let dir = std::path::Path::new(&args[1])
        .parent()
        .unwrap()
        .to_path_buf();
    let mut engine = Engine::new(&dir);
    let compiled = engine
        .compile(&source)
        .unwrap_or_else(|p| panic!("{:?}", p.first().map(|x| &x.message)));
    Engine::export_pdf(&compiled, std::path::Path::new(&args[2])).unwrap();
}
