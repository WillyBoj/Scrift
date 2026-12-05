//! Compiles a .typ file in its folder to PDF (development helper).
use scrift_core::Engine;
fn main() {
    let path = std::path::PathBuf::from(std::env::args().nth(1).unwrap());
    let mut engine = Engine::new(path.parent().unwrap());
    let src = std::fs::read_to_string(&path).unwrap();
    match engine.compile(&src) {
        Ok(c) => Engine::export_pdf(&c, &path.with_extension("pdf")).unwrap(),
        Err(p) => eprintln!("{:?}", p.iter().map(|p| &p.message).collect::<Vec<_>>()),
    }
}
