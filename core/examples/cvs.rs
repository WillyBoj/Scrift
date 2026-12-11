//! Renders every CV design with sample content to PDF and PNG files, to see
//! how they look: `cargo run -p scrift-core --example cvs -- outdir [photo]`
//! (the photo relative to outdir). Add `long` after the photo for a CV that
//! runs over several pages.
use scrift_core::{Engine, cv};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let out = std::path::PathBuf::from(&args[1]);
    std::fs::create_dir_all(&out).unwrap();
    let mut engine = Engine::new(&out);
    for (id, _, _) in cv::DESIGNS {
        let mut c = cv::sample(id);
        if let Some(p) = args.get(2) {
            c.content.photo = p.clone();
        }
        if args.get(3).map(|a| a == "long").unwrap_or(false) {
            for s in &mut c.content.sections {
                let items = s.items.clone();
                for _ in 0..3 {
                    s.items.extend(items.iter().cloned());
                }
            }
        }
        let source = cv::to_typst(&c, &[], None);
        std::fs::write(out.join(format!("{id}.typ")), &source).unwrap();
        match engine.compile(&source) {
            Ok(compiled) => {
                Engine::export_pdf(&compiled, &out.join(format!("{id}.pdf"))).unwrap();
                eprintln!("{id}: {} page(s)", compiled.document.pages().len());
            }
            Err(e) => eprintln!("{id}: {:?}", e),
        }
    }
}
