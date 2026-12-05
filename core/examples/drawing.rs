//! Draws a drawing (JSON, as stored on a figure) to a PNG, to check how it
//! looks: `cargo run -p scrift-core --example drawing -- in.json out.png`.
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let json = std::fs::read_to_string(&args[1]).expect("read the drawing");
    let d: serde_json::Value = serde_json::from_str(&json).expect("JSON");
    let code = scrift_core::drawing::to_typst(&d).expect("a drawing");
    let dir = std::env::temp_dir();
    let mut engine = scrift_core::Engine::new(&dir);
    let src = format!("drawing:{{ set text(font: \"Libertinus Serif\"); {code} }}");
    let (png, w, h) = engine.rasterize(&src, 20.0).expect("drawn");
    std::fs::write(&args[2], png).unwrap();
    println!("{w} × {h}");
}
