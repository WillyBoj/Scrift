//! Click the preview to jump to the text, and the start screen's documents.

use scrift_core::layout::Layout;
use scrift_core::{Engine, convert, locate, package, starters, template};
use serde_json::{Value, json};

fn para(s: &str) -> Value {
    json!({"type": "paragraph", "content": [{"type": "text", "text": s}]})
}

fn compile(name: &str, doc: &Value, layout: &Layout) -> scrift_core::Compiled {
    let dir = std::env::temp_dir().join(format!("scrift-it7-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let options = convert::Options {
        lang: "en".into(),
        bibliography: None,
        layout: layout.clone(),
        markers: true,
    };
    let source = template::document(&convert::to_typst_with(doc, &options), layout, "en");
    let compiled = Engine::new(&dir).compile(&source);
    let _ = std::fs::remove_dir_all(dir);
    compiled.unwrap_or_else(|p| panic!("{name}: {:?}", p[0].message))
}

/// Clicks all over the pages; returns the hits.
fn sweep(c: &scrift_core::Compiled) -> Vec<locate::Hit> {
    let mut hits = Vec::new();
    for page in 1..=c.document.pages().len() {
        for y in 0..100 {
            for x in [0.2, 0.35, 0.65, 0.8] {
                hits.extend(locate::hit(c, page, x, f64::from(y) / 100.0));
            }
        }
    }
    hits
}

#[test]
fn a_click_finds_the_words_and_their_paragraph() {
    let long = "The cohort was followed from the first questionnaire until death or emigration. ";
    let doc = json!({"type": "doc", "content": [
        {"type": "heading", "attrs": {"level": 1}, "content": [{"type": "text", "text": "Methods"}]},
        para(&format!("Alpha {}", long.repeat(6))),
        para(&format!("Bravo {}", long.repeat(6))),
    ]});
    for design in ["paper", "journal"] {
        let c = compile("click", &doc, &Layout::preset(design));
        let hits = sweep(&c);
        for (word, block) in [("Methods", 0), ("Alpha", 1), ("Bravo", 2)] {
            let found: Vec<_> = hits.iter().filter(|h| h.text.contains(word)).collect();
            assert!(!found.is_empty(), "{design}: {word} can be clicked");
            assert!(
                found.iter().all(|h| h.block == Some(block)),
                "{design}: {word}"
            );
        }
        // Lines further down know how much of the paragraph came before.
        assert!(hits.iter().any(|h| h.block == Some(2) && h.before > 200));
        assert!(hits.iter().all(|h| h.offset <= h.text.chars().count()));
    }
    let c = compile("click", &doc, &Layout::default());
    assert_eq!(locate::hit(&c, 0, 0.5, 0.5), None);
    assert_eq!(locate::hit(&c, 99, 0.5, 0.5), None);
}

#[test]
fn every_starter_typesets_under_its_title() {
    for id in ["paper", "thesis", "report"] {
        let s = starters::starter(id, "Sleep & <coffee> #1").unwrap();
        assert_eq!(s.layout.sanitized(), s.layout, "{id}");
        let c = compile(id, &s.doc, &s.layout);
        assert!(
            sweep(&c).iter().any(|h| h.text.contains("coffee")),
            "{id}: title"
        );
    }
    assert!(starters::starter("novel", "x").is_none());
}

#[test]
fn the_example_paper_opens() {
    let dir = std::env::temp_dir().join(format!("scrift-it7-example-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("Example.scrift");
    std::fs::write(&file, starters::EXAMPLE).unwrap();
    package::unpack(&file, &dir.join("open")).unwrap();
    assert!(dir.join("open/document.json").is_file());
    let _ = std::fs::remove_dir_all(dir);
}
