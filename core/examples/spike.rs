//! M0 spike: import a PDF figure, compile, render preview, export PDF.
//! Usage: cargo run --release --example spike -- <doc folder> <figure.pdf>

use std::path::Path;
use std::time::Instant;

use scrift_core::Engine;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let doc = Path::new(&args[1]);
    let figure = Path::new(&args[2]);

    let t = Instant::now();
    let mut engine = Engine::new(doc);
    println!("engine + fonts loaded: {:?}", t.elapsed());

    let asset = engine.import_asset(figure).expect("import figure");
    println!("figure copied to: {asset}");

    let source = scrift_core::template::paper(&format!(
        r#"= Introduction
Register-based studies follow whole populations over time. Trends are shown in @fig:trend, and methods are described in @sec:methods.

= Methods <sec:methods>
We used nationwide registers. The incidence rate was computed as
$ "IR" = (sum_i d_i) / (sum_i "PY"_i) times 10^5 $
where $d_i$ is the number of events and $"PY"_i$ the person-years at risk.

#figure(
  image("{asset}", width: 100%),
  caption: [Incidence per 100,000 person-years by sex, 1995--2023. Dashed lines show 95% confidence limits.],
) <fig:trend>

= Results
#lorem(220)
"#
    ));

    for round in 1..=3 {
        let t = Instant::now();
        let compiled = match engine.compile(&source) {
            Ok(c) => c,
            Err(problems) => {
                for p in problems {
                    eprintln!("error (line {:?}): {} {:?}", p.line, p.message, p.hints);
                }
                std::process::exit(1);
            }
        };
        let compile_time = t.elapsed();

        let t = Instant::now();
        let svgs: Vec<String> = Engine::preview_pages(&compiled, &[])
            .into_iter()
            .filter_map(|(_, s)| s)
            .collect();
        let svg_time = t.elapsed();

        let t = Instant::now();
        let out = doc.join("export.pdf");
        Engine::export_pdf(&compiled, &out).expect("export");
        let pdf_time = t.elapsed();

        println!(
            "round {round}: compile {compile_time:?}, preview {} pages {svg_time:?}, pdf export {pdf_time:?}",
            svgs.len()
        );
        if round == 1 {
            std::fs::write(doc.join("page1.svg"), &svgs[0]).unwrap();
            for w in &compiled.warnings {
                println!("warning: {}", w.message);
            }
        }
    }

    // An error case, to check problems point at the right line.
    match engine.compile("= Fine\n\nThis line is ok.\n\n#image(\"assets/missing.pdf\")\n") {
        Ok(_) => println!("expected an error"),
        Err(p) => println!("error report: line {:?}: {}", p[0].line, p[0].message),
    }
}
