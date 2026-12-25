//! Every CV design, and every layout choice, must compile: with short
//! sample content, with a CV that runs over several pages, and with text
//! that would break a naive conversion.

use scrift_core::{Engine, cv, refs::Reference};

/// Text that would break a naive conversion.
const NASTY: &[&str] = &[
    "Costs were $5 and $10 (total: 15$).",
    "Email me at someone@example.com or #hashtag",
    "Use *stars* and _underscores_ and `backticks`",
    "Brackets [like this] and <angles> and ~tilde",
    "A path C:\\Users\\data and a URL https://example.com/a//b",
    "/* not a comment */ and // not a comment either",
    "= not a heading",
    "- not a list",
    "+ not a numbered list",
    "/ not a term: list",
    "2021. The year of the study",
    "Semicolons; parentheses (a) [b]; dots...",
    "Danish: æøå ÆØÅ, Greek: α β γ, ≤ ≥ ± ×",
    "** unclosed * stars ***",
];

fn engine() -> Engine {
    let dir = std::env::temp_dir().join("scrift-cv-test");
    std::fs::create_dir_all(&dir).unwrap();
    Engine::new(&dir)
}

/// Compiles and returns the page count, or the compiler's messages.
fn pages(engine: &mut Engine, c: &cv::Cv, refs: &[Reference]) -> Result<usize, String> {
    let source = cv::to_typst(c, refs, None);
    engine
        .compile(&source)
        .map(|compiled| compiled.document.pages().len())
        .map_err(|p| {
            format!(
                "{}\n--- source ---\n{source}",
                p.iter()
                    .map(|x| x.message.clone())
                    .collect::<Vec<_>>()
                    .join("\n")
            )
        })
}

fn long(design: &str) -> cv::Cv {
    let mut c = cv::sample(design);
    for s in &mut c.content.sections {
        let items = s.items.clone();
        for n in 0..8 {
            s.items.extend(items.iter().cloned().map(|mut i| {
                i.id = format!("{}-{n}", i.id);
                i
            }));
        }
    }
    c
}

#[test]
fn every_design_compiles_on_one_page() {
    let mut e = engine();
    for (id, _, _) in cv::DESIGNS {
        let n = pages(&mut e, &cv::sample(id), &[]).unwrap_or_else(|m| panic!("{id}: {m}"));
        assert_eq!(n, 1, "{id} sample should fit on one page");
    }
}

#[test]
fn long_cvs_run_over_several_pages() {
    let mut e = engine();
    for (id, _, _) in cv::DESIGNS {
        let n = pages(&mut e, &long(id), &[]).unwrap_or_else(|m| panic!("{id}: {m}"));
        assert!(n >= 3, "{id}: {n} pages");
    }
}

#[test]
fn every_layout_choice_compiles() {
    let mut e = engine();
    let base = cv::sample("contrast");
    let choices: &[(&str, &[&str])] = &[
        ("arrangement", &["one", "side-left", "side-right", "two"]),
        ("sidebarStyle", &["full", "card", "raised", "none"]),
        ("header", &["top", "side", "ribbon"]),
        ("headerAlign", &["left", "center"]),
        (
            "nameStyle",
            &[
                "plain", "caps", "spaced", "block", "duo", "monogram", "giant",
            ],
        ),
        ("photo", &["none", "round", "rounded", "square"]),
        ("photoPlace", &["header", "side"]),
        ("contactStyle", &["icons", "labels", "text"]),
        (
            "headingStyle",
            &[
                "label", "rule", "bigrule", "margin", "plain", "centred", "tab", "over", "numbered",
            ],
        ),
        ("dates", &["right", "left"]),
        (
            "skills",
            &["list", "lines", "tags", "bars", "sliders", "inline"],
        ),
        ("spacing", &["compact", "normal", "airy"]),
        ("paper", &["a4", "us-letter"]),
    ];
    for (key, values) in choices {
        for arrangement in ["one", "side-left", "two"] {
            for v in *values {
                let mut c = base.clone();
                let mut layout = serde_json::to_value(&c.versions[0].layout).unwrap();
                layout["arrangement"] = arrangement.into();
                layout[*key] = (*v).into();
                c.versions[0].layout = serde_json::from_value(layout).unwrap();
                pages(&mut e, &c, &[]).unwrap_or_else(|m| panic!("{key}={v} ({arrangement}): {m}"));
            }
        }
    }
}

#[test]
fn header_band_and_timeline_compile_in_every_arrangement() {
    let mut e = engine();
    for arrangement in ["one", "side-left", "side-right", "two"] {
        for header in ["top", "side", "ribbon"] {
            for name in ["plain", "block", "duo", "monogram", "giant"] {
                let mut c = cv::sample("contrast");
                let l = &mut c.versions[0].layout;
                l.arrangement = arrangement.into();
                l.header = header.into();
                l.name_style = name.into();
                l.header_fill = true;
                l.dates = "left".into();
                l.timeline = true;
                pages(&mut e, &c, &[])
                    .unwrap_or_else(|m| panic!("{arrangement}, {header}, {name}: {m}"));
            }
        }
    }
}

#[test]
fn dark_and_light_colours_compile() {
    let mut e = engine();
    for design in ["contrast", "ribbon"] {
        for colour in ["#000000", "#ffffff", "#f4d03f", "#123"] {
            let mut c = cv::sample(design);
            c.versions[0].layout.accent = colour.into();
            c.versions[0].layout.sidebar_color = colour.into();
            pages(&mut e, &c, &[]).unwrap_or_else(|m| panic!("{design} {colour}: {m}"));
        }
    }
}

#[test]
fn nasty_text_compiles() {
    let mut e = engine();
    for (design, _, _) in cv::DESIGNS {
        let mut c = cv::sample(design);
        let nasty = NASTY.join("\n- ");
        c.content.name = NASTY[1].into();
        c.content.headline = NASTY[3].into();
        c.content.contacts.push(cv::Contact {
            kind: "web".into(),
            value: NASTY[4].into(),
        });
        for s in &mut c.content.sections {
            s.title = NASTY[5].into();
            s.text = nasty.clone();
            for i in &mut s.items {
                i.title = NASTY[2].into();
                i.organisation = NASTY[0].into();
                i.place = NASTY[6].into();
                i.from = NASTY[10].into();
                i.details = format!("- {nasty}");
                i.level = NASTY[12].into();
                i.years = "lots".into();
            }
        }
        pages(&mut e, &c, &[]).unwrap_or_else(|m| panic!("{design}: {m}"));
    }
}

#[test]
fn publications_come_from_the_library() {
    let mut e = engine();
    let r = |key: &str, year: &str, title: &str| Reference {
        key: key.into(),
        kind: "article".into(),
        title: title.into(),
        authors: vec!["Morgan, Alex".into(), "Berg, Maria".into()],
        year: year.into(),
        container: "Journal of Things".into(),
        volume: "12".into(),
        issue: "3".into(),
        pages: "45-67".into(),
        doi: "10.1000/xyz".into(),
        ..Default::default()
    };
    let refs = vec![
        r("a", "2019", "Older work"),
        r("b", "2024", "Newer work [with] #signs"),
        r("c", "2021", "Not chosen"),
    ];
    for by_year in [false, true] {
        let mut c = cv::sample("poster");
        c.content.sections.push(cv::Section {
            id: "pubs".into(),
            kind: "publications".into(),
            title: "Publications".into(),
            keys: vec!["a".into(), "b".into()],
            own_name: "Morgan, A".into(),
            by_year,
            ..Default::default()
        });
        let src = cv::to_typst(&c, &refs, None);
        assert!(src.contains("#strong[Morgan A]"));
        assert!(!src.contains("Not chosen"));
        // Newest first.
        assert!(src.find("Newer work").unwrap() < src.find("Older work").unwrap());
        pages(&mut e, &c, &refs).unwrap();
    }
}
