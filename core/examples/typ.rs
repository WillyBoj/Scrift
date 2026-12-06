//! Typesets a raw Typst file to a PDF: `cargo run -p scrift-core --example typ -- in.typ out.pdf`.
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let src = std::fs::read_to_string(&args[1]).unwrap();
    let dir = std::path::Path::new(&args[1])
        .parent()
        .unwrap()
        .to_path_buf();
    let mut engine = scrift_core::Engine::new(&dir);
    let compiled = engine.compile(&src).unwrap_or_else(|p| {
        panic!(
            "{:?}",
            p.iter().map(|x| x.message.clone()).collect::<Vec<_>>()
        )
    });
    scrift_core::Engine::export_pdf(&compiled, std::path::Path::new(&args[2])).unwrap();
}
