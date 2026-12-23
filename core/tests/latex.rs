//! LaTeX import: four small projects made for this (a paper, a thesis in
//! several files, a paper in the IEEE template, and one in a template of
//! its own), read as a user would open them, and typeset.
use std::io::Write;
use std::path::{Path, PathBuf};

use scrift_core::convert::{self, Bibliography, Options};
use scrift_core::latex_import::{self, Imported, Project};
use scrift_core::{Engine, assets, refs, template};
use serde_json::Value;

fn samples() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/latex")
}

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("scrift-latex-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn import(project: &Project, work: &Path) -> Imported {
    let mut store = |name: &str, bytes: &[u8]| assets::import_bytes(work, name, bytes);
    let mut engine = Engine::new(work);
    let fonts = engine.font_families();
    let mut check = |m: &str, d: bool| engine.math_svg(m, d, 11.0).is_ok();
    latex_import::import(project, &mut store, &mut check, &fonts).unwrap()
}

/// Imports a sample and typesets it, as the app does.
fn sample(path: &str) -> Imported {
    let work = folder(&path.replace('/', "-"));
    let imported = import(&Project::open(&samples().join(path)).unwrap(), &work);
    std::fs::write(
        work.join("lib.bib"),
        refs::merge(&imported.references, None),
    )
    .unwrap();
    let options = Options {
        lang: imported.language.clone(),
        layout: imported.layout.clone(),
        bibliography: Some(Bibliography {
            file: "lib.bib".into(),
            style: imported
                .citation_style
                .clone()
                .unwrap_or("elsevier-vancouver".into()),
            keys: imported.references.iter().map(|r| r.key.clone()).collect(),
        }),
        ..Default::default()
    };
    let source = template::document(
        &convert::to_typst_with(&imported.doc, &options),
        &imported.layout,
        &imported.language,
    );
    if let Err(e) = Engine::new(&work).compile(&source) {
        panic!(
            "{path}: {:?}",
            e.iter().map(|p| &p.message).collect::<Vec<_>>()
        );
    }
    let _ = std::fs::remove_dir_all(&work);
    imported
}

/// LaTeX text without a project around it.
fn body(tex: &str) -> Imported {
    let work = folder(&format!("{:?}", std::thread::current().id()));
    let file = work.join("t.tex");
    let whole = format!("\\documentclass{{article}}\\begin{{document}}{tex}\\end{{document}}");
    std::fs::write(&file, whole).unwrap();
    let imported = import(&Project::open(&file).unwrap(), &work);
    let _ = std::fs::remove_dir_all(&work);
    imported
}

fn find<'a>(v: &'a Value, kind: &str, out: &mut Vec<&'a Value>) {
    if v["type"] == kind {
        out.push(v);
    }
    for x in v["content"].as_array().into_iter().flatten() {
        find(x, kind, out);
    }
}

fn all<'a>(v: &'a Value, kind: &str) -> Vec<&'a Value> {
    let mut out = vec![];
    find(v, kind, &mut out);
    out
}

fn text(v: &Value) -> String {
    match v["text"].as_str() {
        Some(t) => t.to_string(),
        None => v["content"]
            .as_array()
            .into_iter()
            .flatten()
            .map(text)
            .collect(),
    }
}

fn has_note(i: &Imported, part: &str) -> bool {
    i.notes.iter().any(|n| n.contains(part))
}

#[test]
fn a_paper_comes_across() {
    let p = sample("paper/paper.tex");
    let d = &p.doc;
    let front = all(d, "frontPage")[0]["attrs"]["fields"].as_str().unwrap();
    assert!(front.contains("Infections and later dementia: a register study"));
    assert!(front.contains("Ada Example, Bo Sørensen") && front.contains("March 2026"));

    let headings: Vec<_> = all(d, "heading")
        .iter()
        .map(|h| (h["attrs"]["level"].as_u64().unwrap(), text(h)))
        .collect();
    assert_eq!(
        headings,
        [
            (1, "Introduction".into()),
            (1, "Methods".into()),
            (2, "Design".into()),
            (1, "Results".into())
        ]
    );
    let words = text(d);
    assert!(words.contains("“in old age” — and not only there"));
    assert!(!words.contains("not this") && !words.contains("\\emph"));

    // Every cross-reference has something to point to.
    let mut labels: Vec<&Value> = vec![];
    for kind in ["heading", "figure", "tableFigure", "mathBlock"] {
        labels.extend(all(d, kind).iter().map(|n| &n["attrs"]["label"]));
    }
    let refs = all(d, "crossRef");
    assert_eq!(refs.len(), 5);
    for r in refs {
        assert!(labels.contains(&&r["attrs"]["target"]), "{r}");
    }

    // Equations: the author's own commands and macros for `equation`.
    let eqs = all(d, "mathBlock");
    assert_eq!(eqs.len(), 2);
    assert!(
        eqs.iter()
            .all(|e| e["attrs"]["valid"] == true && e["attrs"]["numbered"] == true)
    );

    // The table: a merged header, two header rows, a merged cell below.
    let t = all(d, "tableFigure")[0];
    assert_eq!(t["attrs"]["captionPosition"], "above");
    assert_eq!(t["attrs"]["style"], "booktabs");
    let headers = all(t, "tableHeader");
    assert_eq!(headers.len(), 3 + 4);
    assert_eq!(headers[2]["attrs"]["colspan"], 2);
    let cells = all(t, "tableCell");
    assert_eq!(cells[0]["attrs"]["rowspan"], 2);
    assert_eq!(cells.len(), 4 + 3 + 4);

    // Citations find their works.
    assert_eq!(p.references.len(), 2);
    let cites = all(d, "citation");
    assert_eq!(cites[0]["attrs"]["keys"].as_array().unwrap().len(), 2);
    assert_eq!(cites[1]["attrs"]["form"], "prose");
    assert_eq!(cites[2]["attrs"]["supplement"], "p. 12");

    assert_eq!(all(d, "latexCode").len(), 1);
    assert!(has_note(&p, "1 drawing"));
    assert_eq!(p.layout.font_size, 11.0);
    assert_eq!(p.layout.columns, 1);
}

#[test]
fn a_thesis_in_several_files_comes_across() {
    let p = sample("thesis/main.tex");
    assert_eq!(p.language, "da");
    let d = &p.doc;
    let words = text(d);
    assert!(words.contains("Indledning") && words.contains("Resultater"));
    // Written out the first time only.
    assert_eq!(words.matches("International Classification").count(), 1);
    assert!(!words.contains("Kun i kladden"));
    assert!(words.contains("summary(fit) # 100% \\sikker"));

    // `\appendix` starts the lettered chapters.
    let blocks = d["content"].as_array().unwrap();
    let i = blocks
        .iter()
        .position(|b| b["type"] == "partStart")
        .unwrap();
    assert_eq!(blocks[i]["attrs"]["kind"], "appendix");
    assert_eq!(text(&blocks[i + 1]), "Koder");
    assert!(!has_note(&p, "ppendi"));

    // Two panels, one of which has no file; the reference is to panel b.
    let f = all(d, "figure");
    assert_eq!(f.len(), 1);
    assert!(f[0]["attrs"]["panels"].as_str().unwrap().contains("Syd"));
    let panel = all(d, "crossRef")
        .into_iter()
        .find(|r| !r["attrs"]["panel"].is_null())
        .unwrap();
    assert_eq!(panel["attrs"]["panel"], "b");
    assert!(has_note(&p, "gone.png") && has_note(&p, "chapters/missing"));

    // The long table's repeated head and foot are left out.
    let t = all(d, "tableFigure")[0];
    assert_eq!(all(t, "tableRow").len(), 4);
    assert_eq!(t["attrs"]["breakable"], "yes");

    let l = &p.layout;
    assert_eq!((l.font_size, l.line_spacing.as_str()), (12.0, "onehalf"));
    assert!(l.chapter_new_page);
    assert_eq!(l.header[2], "Ph.d.-afhandling");
}

#[test]
fn a_journal_template_gives_its_look() {
    let p = sample("journal/root.tex");
    let l = &p.layout;
    assert_eq!((l.columns, l.font_size), (2, 10.0));
    assert_eq!(
        (l.paper.as_str(), l.numbering.as_str()),
        ("us-letter", "I.A.1")
    );
    assert_eq!(p.citation_style.as_deref(), Some("ieee"));
    assert_eq!(p.references.len(), 2);
    assert_eq!(p.references[0].title, "On certain integrals");
    assert_eq!(p.references[0].authors, ["Eason, G.", "Noble, B."]);
    let f = all(&p.doc, "figure")[0];
    assert_eq!(f["attrs"]["width"], "span");
    assert!(has_note(&p, "1 algorithm"));
}

#[test]
fn a_template_of_ones_own_gives_its_look() {
    let p = sample("house/sample.tex");
    let l = &p.layout;
    assert_eq!((l.columns, l.margins.as_str()), (2, "narrow"));
    assert_eq!(l.styles.headings[0].color.as_deref(), Some("#0b5c6b"));
    assert_eq!(l.header[0], "House Journal");
    assert_eq!(l.paragraphs, "space");
    // `\important` is defined in the class.
    assert!(!has_note(&p, "\\important") && has_note(&p, "\\unknowncmd"));
}

#[test]
fn a_zipped_project_is_the_same_as_its_folder() {
    let work = folder("zip");
    let file = work.join("Project.zip");
    let mut zip = zip::ZipWriter::new(std::fs::File::create(&file).unwrap());
    let o = zip::write::SimpleFileOptions::default();
    let root = samples().join("thesis");
    for f in [
        "main.tex",
        "library.bib",
        "chapters/intro.tex",
        "chapters/results.tex",
        "figures/map.svg",
    ] {
        zip.start_file(f, o).unwrap();
        zip.write_all(&std::fs::read(root.join(f)).unwrap())
            .unwrap();
    }
    zip.finish().unwrap();
    let z = import(&Project::open(&file).unwrap(), &work);
    let f = import(&Project::open(&root.join("main.tex")).unwrap(), &work);
    assert_eq!(z.doc, f.doc);
    assert_eq!(z.notes, f.notes);
    let _ = std::fs::remove_dir_all(&work);
}

#[test]
fn a_zip_without_latex_says_so() {
    let work = folder("nolatex");
    let file = work.join("a.zip");
    let mut zip = zip::ZipWriter::new(std::fs::File::create(&file).unwrap());
    zip.start_file("a.txt", zip::write::SimpleFileOptions::default())
        .unwrap();
    zip.finish().unwrap();
    let e = Project::open(&file).err().unwrap();
    assert!(e.contains("no LaTeX document"), "{e}");
    let _ = std::fs::remove_dir_all(&work);
}

#[test]
fn files_outside_the_project_stay_out() {
    let p = body("Text \\input{../../../../etc/passwd} \\includegraphics{/etc/hostname}");
    assert!(!text(&p.doc).contains("root:"));
    assert!(has_note(&p, "outside the project"));
}

#[test]
fn broken_latex_still_gives_its_text() {
    for tex in [
        "a { b",
        "a } b",
        "a $x b\n\nc",
        "\\begin{itemize} \\item a",
        "\\begin{tabular}{ll} a & b & c \\\\ \\multirow{9}{*}{d} & \\multicolumn{7}{c}{e}",
        "\\newcommand{\\a}{\\b\\b}\\newcommand{\\b}{\\a\\a} text \\a",
        "a \\end{nothing} b \\begin{",
        "\\multicolumn \\frac \\cite \\ref{} \\footnote a word",
        "\\begin{figure}\\end{figure}\\begin{table}\\end{table} a",
    ] {
        let p = body(tex);
        assert!(!text(&p.doc).trim().is_empty(), "{tex}: {}", p.doc);
    }
    let deep = format!("{}deep{}", "{".repeat(50_000), "}".repeat(50_000));
    body(&format!("a {deep}"));
    let lists = "\\begin{itemize}\\item a ".repeat(500);
    body(&lists);
}

#[test]
fn merged_cells_that_do_not_add_up_are_mended() {
    // Text below a merged cell that was said to reach further.
    let p = body(
        "\\begin{tabular}{lll}\\hline \\multirow{3}{*}{A} & 1 & 2 \\\\ & 3 & 4 \\\\ B & 5 & 6 \\\\ \\hline\\end{tabular}",
    );
    let cells = all(&p.doc, "tableCell");
    assert_eq!(cells[0]["attrs"]["rowspan"], 2);
    assert_eq!(cells.len(), 3 + 2 + 3);
}
