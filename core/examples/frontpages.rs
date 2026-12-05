//! Renders every front page template with sample text to SVG files, to see
//! how they look: `cargo run -p scrift-core --example frontpages -- outdir [lang] [paper] [logo] [picture] [logo place]`.
use scrift_core::{Engine, convert, frontpage, layout::Layout};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let out = std::path::PathBuf::from(&args[1]);
    let lang = args.get(2).cloned().unwrap_or_else(|| "en".into());
    std::fs::create_dir_all(&out).unwrap();
    let mut engine = Engine::new(&out);
    for (id, _, _) in frontpage::TEMPLATES {
        let mut layout = Layout::default();
        if let Some(p) = args.get(3) {
            layout.paper = p.clone();
        }
        let options = convert::Options {
            lang: lang.clone(),
            bibliography: None,
            layout,
            markers: false,
        };
        let mut fields = frontpage::sample(id, &lang);
        // Optional: `cargo run … -- outdir en a4 assets/logo.png assets/photo.jpg right`
        // (pictures relative to outdir) shows a logo and a middle picture.
        if let Some(logo) = args.get(4) {
            fields["logo"] = logo.clone().into();
            fields["cosupervisor"] = "Maria Berg".into();
        }
        if let Some(image) = args.get(5) {
            fields["image"] = image.clone().into();
        }
        if let Some(place) = args.get(6) {
            fields["logoPlace"] = place.clone().into();
        }
        let block = serde_json::json!({"type": "frontPage", "attrs": {"template": id,
            "fields": fields.to_string()}});
        match engine.front_page_preview(&block, &options, &lang) {
            Ok(svg) => std::fs::write(out.join(format!("{id}.svg")), svg).unwrap(),
            Err(e) => eprintln!("{id}: {e}"),
        }
    }
}
