//! The look of a LaTeX template as Scrift's own layout settings.
//!
//! The class (`article`, `IEEEtran`, a journal's own `.cls`), its options
//! and what the preamble and the template's own files set are read for:
//! fonts and sizes, paper, margins, columns, line spacing, how headings look
//! and are numbered, headers and footers, and line numbers. TeX is not run,
//! so what a template makes in other ways is not seen.

use std::collections::HashMap;

use super::project::Project;
use super::text::Cur;
use crate::layout::{HeadingStyle, Layout, LineNumbers, Look};

/// What the document says about its look.
pub struct Found {
    pub layout: Layout,
    /// The class has chapters, so `\section` is a level down.
    pub chapters: bool,
    pub class: String,
    pub language: Option<String>,
    /// Languages Scrift does not have.
    pub other_language: Option<String>,
    /// Set when a template's font is not on this computer: (wanted, used).
    pub font_missing: Option<(String, String)>,
    /// The margins in the template, in cm, when Scrift's nearest differ.
    pub margins: Option<(f64, f64)>,
    /// A class Scrift knows nothing about and whose file is not there.
    pub unknown_class: bool,
    pub colors: HashMap<String, u32>,
    /// Title page wanted by the class or its options.
    pub title_page: bool,
}

/// How a class sets its text, for the ones people meet most.
struct Base {
    design: &'static str,
    size: f64,
    columns: u8,
    font: &'static str,
    us_letter: bool,
    margins: &'static str,
    /// `latex`: bold headings in LaTeX's sizes; the others are named after
    /// the publisher they belong to.
    headings: &'static str,
}

const ARTICLE: Base = Base {
    design: "paper",
    size: 10.0,
    columns: 1,
    font: "",
    us_letter: false,
    margins: "wide",
    headings: "latex",
};

/// The class's own settings; `None` for a class that is not known.
fn base_of(class: &str) -> Option<Base> {
    let two = |font, headings, us_letter| Base {
        design: "journal",
        columns: 2,
        margins: "narrow",
        font,
        headings,
        us_letter,
        ..ARTICLE
    };
    let one = |font, headings| Base {
        font,
        headings,
        margins: "normal",
        ..ARTICLE
    };
    Some(match class {
        "article" | "extarticle" | "amsart" | "minimal" | "proc" | "ltxdoc" => Base {
            headings: if class == "amsart" { "ams" } else { "latex" },
            ..ARTICLE
        },
        "report" | "extreport" | "book" | "extbook" | "memoir" | "amsbook" | "octavo" => Base {
            design: "thesis",
            headings: "chapters",
            ..ARTICLE
        },
        "scrartcl" => Base {
            size: 11.0,
            headings: "koma",
            ..ARTICLE
        },
        "scrreprt" | "scrreport" | "scrbook" => Base {
            design: "thesis",
            size: 11.0,
            headings: "koma-chapters",
            ..ARTICLE
        },
        "IEEEtran" | "IEEEconf" | "ieeeconf" | "ieeecolor" => two("times", "ieee", true),
        "acmart" | "sig-alternate" | "acm_proc_article-sp" => Base {
            size: 9.0,
            ..two("libertine", "acm", true)
        },
        "revtex4" | "revtex4-1" | "revtex4-2" => two("", "aps", true),
        "elsarticle" => one("", "elsevier"),
        "cas-sc" => one("charter", "elsevier"),
        "cas-dc" => two("charter", "elsevier", false),
        "llncs" => Base {
            headings: "lncs",
            ..ARTICLE
        },
        "svjour" | "svjour3" | "sn-jnl" => {
            one(if class == "sn-jnl" { "times" } else { "" }, "springer")
        }
        "svmult" | "svmono" => Base {
            design: "thesis",
            headings: "chapters",
            ..ARTICLE
        },
        "mdpi" => one("palatino", "mdpi"),
        "mnras" => Base {
            size: 9.0,
            ..two("times", "latex-small", false)
        },
        "aastex" | "aastex62" | "aastex63" | "aastex631" | "aastex7" => one("times", "aps"),
        "aa" => two("times", "latex-small", false),
        "siamart" | "siamltex" | "siamart190516" | "siamart220329" => one("", "ams"),
        "achemso" => one("", "latex-small"),
        "wlscirep" | "nature" | "naturemag" => one("", "latex-small"),
        "PNAS" | "pnas-new" => two("times", "latex-small", true),
        "interact" | "tfnlm" | "WileyNJD-v2" | "USG" => one("times", "latex-small"),
        "frontiersSCNS" | "FrontiersinHarvard" | "FrontiersinVancouver" | "frontiersinFPHY" => {
            one("times", "latex-small")
        }
        "ifacconf" | "asme2ej" | "asmeconf" => two("times", "latex-small", false),
        "jss"
        | "jasa"
        | "statsoc"
        | "biometrika"
        | "imsart"
        | "bmcart"
        | "oup-authoring-template"
        | "copernicus" => one("times", "latex-small"),
        "tufte-handout" | "tufte-book" => Base {
            headings: "italic",
            font: "palatino",
            ..ARTICLE
        },
        "beamer" => Base {
            size: 11.0,
            ..one("sans", "latex")
        },
        "letter" | "scrlttr2" | "exam" | "standalone" | "subfiles" => ARTICLE,
        _ => return None,
    })
}

/// Conference styles are packages on top of `article`.
fn conference(package: &str) -> Option<Base> {
    let p = package.to_lowercase();
    let has = |names: &[&str]| names.iter().any(|n| p.starts_with(n));
    if has(&["neurips", "nips", "iclr", "colm"]) {
        Some(Base {
            font: "times",
            us_letter: true,
            headings: "latex-small",
            ..ARTICLE
        })
    } else if has(&[
        "icml", "cvpr", "iccv", "eccv", "aaai", "ijcai", "aistats", "wacv", "uai",
    ]) {
        Some(Base {
            design: "journal",
            columns: if p.starts_with("eccv") { 1 } else { 2 },
            font: "times",
            us_letter: true,
            margins: "narrow",
            headings: "latex-small",
            ..ARTICLE
        })
    } else if has(&["acl", "emnlp", "naacl", "eacl", "coling"]) {
        Some(Base {
            design: "journal",
            columns: 2,
            size: 11.0,
            font: "times",
            headings: "latex-small",
            ..ARTICLE
        })
    } else {
        None
    }
}

/// A font's name for people, and the fonts that can stand in for it, the
/// closest first.
fn font_family(key: &str) -> Option<(&'static str, &'static [&'static str])> {
    Some(match key {
        "times" => (
            "Times",
            &[
                "TeX Gyre Termes",
                "Times New Roman",
                "Times",
                "Nimbus Roman",
                "Liberation Serif",
                "Libertinus Serif",
            ],
        ),
        "palatino" => (
            "Palatino",
            &[
                "TeX Gyre Pagella",
                "Palatino Linotype",
                "Palatino",
                "Book Antiqua",
                "Libertinus Serif",
            ],
        ),
        "charter" => (
            "Charter",
            &["Charter", "Bitstream Charter", "XCharter", "Source Serif 4"],
        ),
        "garamond" => ("Garamond", &["EB Garamond", "Garamond", "Libertinus Serif"]),
        "utopia" => ("Utopia", &["Utopia", "Source Serif 4"]),
        "schoolbook" => (
            "Century Schoolbook",
            &[
                "TeX Gyre Schola",
                "Century Schoolbook",
                "New Century Schoolbook",
                "New Computer Modern",
            ],
        ),
        "sans" => (
            "Helvetica",
            &[
                "TeX Gyre Heros",
                "Helvetica",
                "Arial",
                "Liberation Sans",
                "Source Sans 3",
            ],
        ),
        "source-serif" => ("Source Serif", &["Source Serif 4"]),
        "source-sans" => ("Source Sans", &["Source Sans 3"]),
        "libertine" => ("Linux Libertine", &["Libertinus Serif"]),
        "" => ("Computer Modern", &["New Computer Modern"]),
        _ => return None,
    })
}

/// The font a package brings: (body font, sans font).
fn package_font(p: &str) -> Option<(&'static str, bool)> {
    Some(match p {
        "times" | "mathptmx" | "txfonts" | "newtxtext" | "newtx" | "tgtermes" | "stix"
        | "stix2" => ("times", false),
        "palatino" | "mathpazo" | "pxfonts" | "newpxtext" | "tgpagella" => ("palatino", false),
        "charter" | "XCharter" | "bera" => ("charter", false),
        "libertine" | "libertinus" | "libertinus-type1" | "libertineRoman" => ("libertine", false),
        "garamondx" | "ebgaramond" | "garamond" => ("garamond", false),
        "fourier" | "utopia" => ("utopia", false),
        "newcent" | "tgschola" | "fouriernc" => ("schoolbook", false),
        "sourceserifpro" | "sourceserif4" => ("source-serif", false),
        "helvet" | "tgheros" | "uarial" | "arial" => ("sans", true),
        "sourcesanspro" | "sourcesans" => ("source-sans", true),
        _ => return None,
    })
}

/// LaTeX's named text sizes for a body size of 10, 11 or 12 pt.
pub fn named_size(name: &str, body: f64) -> Option<f64> {
    let i = if body >= 11.5 {
        2
    } else if body >= 10.5 {
        1
    } else {
        0
    };
    Some(
        match name {
            "tiny" => [5.0, 6.0, 6.0],
            "scriptsize" => [7.0, 8.0, 8.0],
            "footnotesize" => [8.0, 9.0, 10.0],
            "small" => [9.0, 10.0, 11.0],
            "normalsize" => [body, body, body],
            "large" => [12.0, 12.0, 14.0],
            "Large" => [14.0, 14.0, 17.0],
            "LARGE" => [17.0, 17.0, 20.0],
            "huge" => [20.0, 20.0, 25.0],
            "Huge" => [25.0, 25.0, 25.0],
            _ => return None,
        }[i],
    )
}

/// A TeX length in cm ("2.5cm", "1in", "12pt").
pub fn length_cm(s: &str) -> Option<f64> {
    let s = s.trim().trim_start_matches("true").trim();
    let split = s.find(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | '-' | '+')))?;
    let n: f64 = s[..split].parse().ok()?;
    let unit: String = s[split..]
        .trim_start()
        .trim_start_matches("true")
        .chars()
        .take_while(|c| c.is_ascii_alphabetic())
        .collect();
    let f = match unit.as_str() {
        "cm" => 1.0,
        "mm" => 0.1,
        "in" => 2.54,
        "pt" => 2.54 / 72.27,
        "bp" => 2.54 / 72.0,
        "pc" => 12.0 * 2.54 / 72.27,
        "em" => 0.35,
        _ => return None,
    };
    let v = n * f;
    v.is_finite().then_some(v)
}

/// Splits "a, b={x, y}, c" at commas outside braces.
pub fn options(s: &str) -> Vec<(String, String)> {
    let mut out = vec![];
    let mut depth = 0;
    let mut cur = String::new();
    for c in s.chars().chain([',']) {
        match c {
            '{' | '[' => depth += 1,
            '}' | ']' => depth -= 1,
            ',' if depth <= 0 => {
                let t = cur.trim();
                if !t.is_empty() {
                    let (k, v) = t.split_once('=').unwrap_or((t, ""));
                    let v = v.trim();
                    let v = v
                        .strip_prefix('{')
                        .and_then(|v| v.strip_suffix('}'))
                        .unwrap_or(v);
                    out.push((k.trim().to_string(), v.trim().to_string()));
                }
                cur.clear();
                continue;
            }
            _ => {}
        }
        cur.push(c);
    }
    out
}

/// A colour as written: a name, one defined in the document, or a mix such
/// as `blue!60!black`.
pub fn color(name: &str, own: &HashMap<String, u32>) -> Option<u32> {
    let mut parts = name.trim().split('!');
    let one = |n: &str| -> Option<u32> {
        let n = n.trim();
        if let Some(c) = own.get(n) {
            return Some(*c);
        }
        Some(match n {
            "black" => 0,
            "white" => 0xFFFFFF,
            "red" => 0xFF0000,
            "green" => 0x00FF00,
            "blue" => 0x0000FF,
            "cyan" => 0x00FFFF,
            "magenta" => 0xFF00FF,
            "yellow" => 0xFFFF00,
            "gray" | "grey" => 0x808080,
            "darkgray" => 0x404040,
            "lightgray" => 0xBFBFBF,
            "brown" => 0xBF8040,
            "lime" => 0xBFFF00,
            "olive" => 0x808000,
            "orange" => 0xFF8000,
            "pink" => 0xFFBFBF,
            "purple" => 0xBF0040,
            "teal" => 0x008080,
            "violet" => 0x800080,
            "navy" | "NavyBlue" => 0x000080,
            "ForestGreen" => 0x228B22,
            "RoyalBlue" => 0x4169E1,
            "Maroon" | "BrickRed" => 0xB22222,
            _ => return None,
        })
    };
    let mut c = one(parts.next()?)?;
    while let Some(p) = parts.next() {
        let share = p.trim().parse::<f64>().ok()?.clamp(0.0, 100.0) / 100.0;
        let with = match parts.next() {
            Some(n) => one(n)?,
            None => 0xFFFFFF,
        };
        let mix = |s: u32| {
            let (a, b) = (((c >> s) & 255) as f64, ((with >> s) & 255) as f64);
            ((a * share + b * (1.0 - share)).round() as u32) << s
        };
        c = mix(16) | mix(8) | mix(0);
    }
    Some(c)
}

/// `\definecolor{name}{model}{value}`.
pub fn define_color(model: &str, value: &str) -> Option<u32> {
    let nums: Vec<f64> = value
        .split(',')
        .filter_map(|v| v.trim().parse().ok())
        .collect();
    let rgb = |r: f64, g: f64, b: f64| {
        let p = |v: f64| v.clamp(0.0, 255.0).round() as u32;
        (p(r) << 16) | (p(g) << 8) | p(b)
    };
    match (model.trim(), nums.as_slice()) {
        ("HTML", _) => u32::from_str_radix(value.trim().trim_start_matches('#'), 16)
            .ok()
            .filter(|v| *v <= 0xFFFFFF),
        ("rgb", [r, g, b]) => Some(rgb(r * 255.0, g * 255.0, b * 255.0)),
        ("RGB", [r, g, b]) => Some(rgb(*r, *g, *b)),
        ("gray", [v]) => Some(rgb(v * 255.0, v * 255.0, v * 255.0)),
        ("cmyk", [c, m, y, k]) => {
            let f = |v: f64| 255.0 * (1.0 - v) * (1.0 - k);
            Some(rgb(f(*c), f(*m), f(*y)))
        }
        _ => None,
    }
}

/// How a heading looks, from the commands in its format
/// (`\normalfont\Large\bfseries\color{navy}`).
fn heading_look(format: &str, body: f64, colors: &HashMap<String, u32>, fonts: &Fonts) -> Look {
    let mut look = Look::default();
    let mut cur = Cur::new(format);
    while let Some(c) = cur.peek() {
        if c != '\\' {
            cur.bump();
            continue;
        }
        let name = cur.command();
        match name.as_str() {
            "bfseries" | "bf" | "textbf" | "boldmath" => look.bold = Some(true),
            "mdseries" => look.bold = Some(false),
            "itshape" | "it" | "textit" | "slshape" | "sl" | "em" => look.italic = Some(true),
            "upshape" => look.italic = Some(false),
            "scshape" | "sc" | "textsc" => look.small_caps = Some(true),
            "normalfont" | "reset@font" | "rmfamily" => {
                look.bold = Some(false);
                look.italic = Some(false);
                look.small_caps = Some(false);
            }
            "sffamily" | "sf" | "textsf" => look.font = Some(fonts.sans.clone()),
            "centering" | "filcenter" | "center" => look.align = Some("center".into()),
            "raggedright" | "filright" => look.align = Some("left".into()),
            "raggedleft" | "filleft" => look.align = Some("right".into()),
            "color" => {
                if let Some(v) = cur.group().and_then(|n| color(&n, colors)) {
                    look.color = Some(format!("#{v:06x}"));
                }
            }
            "fontsize" => {
                let n = cur.arg();
                let n = n.trim().trim_end_matches("pt");
                if let Ok(v) = n.trim().parse::<f64>() {
                    look.size = Some(v);
                }
                cur.arg();
            }
            n => {
                if let Some(v) = named_size(n, body) {
                    look.size = Some(v);
                }
            }
        }
    }
    look
}

struct Fonts {
    body: String,
    sans: String,
}

/// Calls `f` with the place just after each use of the command `name`.
fn each(text: &str, name: &str, mut f: impl FnMut(&mut Cur)) {
    let cmd = format!("\\{name}");
    for (i, _) in text.match_indices(&cmd) {
        let rest = &text[i + cmd.len()..];
        if rest.starts_with(|c: char| c.is_ascii_alphabetic() || c == '@') {
            continue;
        }
        // `\newcommand{\onehalfspacing}` and the like only define it.
        if text[..i].ends_with(['{', '\\']) && rest.starts_with('}') {
            continue;
        }
        // Arguments are near: no need to copy the whole preamble.
        let near: String = rest.chars().take(4000).collect();
        f(&mut Cur::new(&near));
    }
}

fn has(text: &str, name: &str) -> bool {
    let mut found = false;
    each(text, name, |_| found = true);
    found
}

/// Without comments, for a class or package file.
pub fn plain_source(text: &str) -> String {
    text.lines()
        .map(|l| {
            let mut end = l.len();
            for (i, _) in l.match_indices('%') {
                if !l[..i].ends_with('\\') {
                    end = i;
                    break;
                }
            }
            &l[..end]
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Text for a header or footer, with Scrift's fields.
fn slot(s: &str) -> String {
    let mut s = s.to_string();
    for (from, to) in [
        ("\\thepage", "{page}"),
        ("\\pageref{LastPage}", "{pages}"),
        ("\\pageref*{LastPage}", "{pages}"),
        ("\\leftmark", "{section}"),
        ("\\rightmark", "{section}"),
        ("\\nouppercase", ""),
        ("\\today", "{date}"),
        ("\\@title", "{title}"),
        ("\\thetitle", "{title}"),
        ("\\@author", "{authors}"),
        ("\\theauthor", "{authors}"),
    ] {
        s = s.replace(from, to);
    }
    // What is left are font commands and the like.
    let mut out = String::new();
    let mut cur = Cur::new(&s);
    while let Some(c) = cur.peek() {
        if c == '\\' {
            let name = cur.command();
            if let Some(t) = super::text::sign(&name) {
                out.push_str(t);
            } else if matches!(
                name.as_str(),
                "includegraphics" | "vspace" | "hspace" | "color"
            ) {
                cur.opt();
                cur.group();
            }
            continue;
        }
        cur.bump();
        // The braces that are left are Scrift's fields.
        if c == '{' {
            let mut name = String::new();
            let mut n = 0;
            while let Some(x) = cur.at(n).filter(|x| x.is_ascii_lowercase()) {
                name.push(x);
                n += 1;
            }
            if cur.at(n) == Some('}')
                && ["page", "pages", "section", "date", "title", "authors"].contains(&name.as_str())
            {
                out.push_str(&format!("{{{name}}}"));
                for _ in 0..=n {
                    cur.bump();
                }
            }
            continue;
        }
        if c != '}' && c != '$' {
            out.push(if c == '~' { ' ' } else { c });
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The first of a font's stand-ins that this computer has.
fn pick_font(key: &str, available: &[String], missing: &mut Option<(String, String)>) -> String {
    let Some((name, list)) = font_family(key) else {
        return "New Computer Modern".into();
    };
    let chosen = list
        .iter()
        .find(|f| available.iter().any(|a| a.eq_ignore_ascii_case(f)))
        .copied()
        .unwrap_or("New Computer Modern");
    // The first few of a list are the same design under other names.
    let close = list.len() == 1 || list.iter().position(|f| *f == chosen) < Some(list.len() - 1);
    if !close {
        *missing = Some((name.to_string(), chosen.to_string()));
    }
    chosen.to_string()
}

/// Reads the look from the preamble, the class and the project's own style
/// files.
pub fn read(preamble: &str, body: &str, project: &Project, fonts: &[String]) -> Found {
    let mut class = String::from("article");
    let mut class_options = vec![];
    each(preamble, "documentclass", |c| {
        class_options = options(&c.opt().unwrap_or_default());
        if let Some(n) = c.group() {
            // Some projects keep the class in a folder: `styles/mythesis`.
            class = n.trim().to_string();
        }
    });
    // The template's own files: the class, and packages in the project.
    let mut source = String::new();
    let mut packages: Vec<(String, String)> = vec![];
    let mut known = base_of(class.rsplit('/').next().unwrap_or(&class));
    let own_class = project.read_text(&class, "cls").map(|t| plain_source(&t));
    let unknown_class = known.is_none() && own_class.is_none();
    if let Some(t) = &own_class {
        if known.is_none() {
            for load in ["LoadClass", "LoadClassWithOptions"] {
                each(t, load, |c| {
                    let opts = options(&c.opt().unwrap_or_default());
                    if let Some(n) = c.group()
                        && let Some(b) = base_of(n.trim())
                    {
                        known = Some(b);
                        class_options.extend(opts);
                    }
                });
            }
        }
        // A class Scrift knows is described above; its file is TeX's inner
        // workings, and reading it would only add mistakes.
        if base_of(&class).is_none() {
            source.push_str(t);
        }
    }
    let mut seen = vec![];
    let list_packages = |text: &str, out: &mut Vec<(String, String)>| {
        for cmd in ["usepackage", "RequirePackage"] {
            each(text, cmd, |c| {
                let opts = c.opt().unwrap_or_default();
                for p in c.group().unwrap_or_default().split(',') {
                    out.push((p.trim().to_string(), opts.clone()));
                }
            });
        }
    };
    list_packages(&source, &mut packages);
    list_packages(preamble, &mut packages);
    let mut i = 0;
    while i < packages.len() && i < 400 {
        let name = packages[i].0.clone();
        i += 1;
        if name.is_empty() || seen.contains(&name) {
            continue;
        }
        seen.push(name.clone());
        if let Some(b) = conference(name.rsplit('/').next().unwrap_or(&name)) {
            known = Some(b);
            continue;
        }
        // Packages people put in a project because their TeX lacks them.
        if [
            "algorithm",
            "natbib",
            "cite",
            "fancyhdr",
            "multirow",
            "subfig",
            "caption",
            "titlesec",
        ]
        .iter()
        .any(|p| name.starts_with(p))
        {
            continue;
        }
        if let Some(t) = project.read_text(&name, "sty") {
            let t = plain_source(&t);
            list_packages(&t, &mut packages);
            source.push('\n');
            source.push_str(&t);
        }
    }
    // Later settings win, and the document's own come last.
    source.push('\n');
    source.push_str(preamble);
    let text = source.as_str();

    let base = known.unwrap_or(ARTICLE);
    let mut l = Layout::preset(base.design);
    let mut size = base.size;
    let mut columns = base.columns;
    let mut paper = if base.us_letter { "us-letter" } else { "a4" };
    let mut language = None;
    let mut other_language = None;
    let mut title_page = base.design == "thesis";
    let mut set_language = |name: &str| {
        let known = match name {
            "danish" | "da" | "da-DK" => Some("da"),
            "english" | "british" | "UKenglish" | "USenglish" | "american" | "en" | "en-US"
            | "en-GB" | "australian" | "canadian" => Some("en"),
            _ => None,
        };
        match known {
            Some(k) => language = Some(k.to_string()),
            None => {
                if [
                    "german",
                    "ngerman",
                    "french",
                    "spanish",
                    "swedish",
                    "norsk",
                    "nynorsk",
                    "dutch",
                    "italian",
                    "portuguese",
                    "brazil",
                    "finnish",
                    "polish",
                    "czech",
                    "icelandic",
                    "russian",
                    "greek",
                    "turkish",
                    "hungarian",
                    "naustrian",
                    "nswissgerman",
                ]
                .contains(&name)
                {
                    other_language = Some(name.trim_start_matches('n').to_string());
                    language = None;
                }
            }
        }
    };

    for (k, v) in &class_options {
        match k.as_str() {
            "a4paper" => paper = "a4",
            "letterpaper" | "letter" => paper = "us-letter",
            "b5paper" | "a5paper" => paper = "iso-b5",
            "paper" => {
                paper = match v.as_str() {
                    "letter" | "letterpaper" => "us-letter",
                    "b5" | "b5paper" => "iso-b5",
                    _ => "a4",
                }
            }
            "twocolumn" | "5p" | "iicol" | "sigconf" | "sigplan" | "reprint" => columns = 2,
            "onecolumn" | "preprint" | "manuscript" | "acmsmall" | "acmlarge" | "draftcls"
            | "draftclsnofoot" | "peerreview" | "1p" | "3p" | "review" => {
                if !(k == "3p" && class_options.iter().any(|(o, _)| o == "twocolumn"))
                    && !(k == "review" && base.columns == 2 && class == "acmart")
                {
                    columns = 1;
                }
                if matches!(k.as_str(), "manuscript" | "acmsmall" | "acmlarge") {
                    size = 10.0;
                }
            }
            "titlepage" => title_page = v != "false",
            "notitlepage" => title_page = false,
            "fontsize" => {
                if let Ok(n) = v.trim_end_matches("pt").trim().parse::<f64>() {
                    size = n;
                }
            }
            "lineno" | "linenumbers" => l.line_numbers.on = true,
            "doublespacing" | "doublespace" | "draftclsnofoot " => l.line_spacing = "double".into(),
            "onehalfspacing" => l.line_spacing = "onehalf".into(),
            _ => {
                if let Some(n) = k.strip_suffix("pt").and_then(|n| n.parse::<f64>().ok()) {
                    size = n;
                } else {
                    set_language(k);
                }
            }
        }
    }
    if class == "acmart" && !class_options.iter().any(|(o, _)| o.starts_with("sig")) {
        // Without a format, acmart is a one-column manuscript.
        columns = 1;
        size = 10.0;
    }
    if class == "elsarticle" && class_options.iter().any(|(o, _)| o == "review") {
        l.line_spacing = "onehalf".into();
    }
    each(preamble, "twocolumn", |_| columns = 2);
    for t in [own_class.as_deref().unwrap_or("")] {
        if base_of(&class).is_none() {
            each(t, "twocolumn", |_| columns = 2);
        }
    }

    // Packages: fonts, page, language, spacing.
    let mut serif = base.font.to_string();
    let mut sans = String::from("sans");
    let mut space = false;
    let mut geometry: Vec<(String, String)> = vec![];
    for (p, opts) in &packages {
        if let Some((key, is_sans)) = package_font(p) {
            if is_sans {
                sans = key.to_string();
            } else {
                serif = key.to_string();
            }
        }
        match p.as_str() {
            "geometry" => geometry.extend(options(opts)),
            "fullpage" => geometry.push(("margin".into(), "1in".into())),
            "a4wide" => geometry.push(("margin".into(), "2.5cm".into())),
            "parskip" => space = true,
            "babel" => {
                let o = options(opts);
                // The last language is the document's, unless one is `main`.
                for (k, v) in &o {
                    set_language(if v.is_empty() { k } else { "" });
                }
                if let Some((_, v)) = o.iter().find(|(k, _)| k == "main") {
                    set_language(v);
                }
            }
            "lineno" if has(preamble, "linenumbers") || has(body, "linenumbers") => {
                l.line_numbers.on = true
            }
            _ => {}
        }
    }
    each(text, "geometry", |c| {
        geometry.extend(options(&c.group().unwrap_or_default()))
    });
    each(text, "setdefaultlanguage", |c| {
        c.opt();
        set_language(c.arg().trim());
    });
    each(text, "setmainlanguage", |c| {
        c.opt();
        set_language(c.arg().trim());
    });

    // Colours, for headings and for coloured text.
    let mut colors = HashMap::new();
    each(text, "definecolor", |c| {
        c.opt();
        let name = c.arg();
        let model = c.arg();
        let value = c.arg();
        if let Some(v) = define_color(&model, &value) {
            colors.insert(name.trim().to_string(), v);
        }
    });
    each(text, "colorlet", |c| {
        let name = c.arg();
        if let Some(v) = color(&c.arg(), &colors) {
            colors.insert(name.trim().to_string(), v);
        }
    });

    // Fonts. A font named with fontspec is used when the computer has it.
    let mut font_missing = None;
    let mut named = |cmd: &str| -> Option<String> {
        let mut name = None;
        each(text, cmd, |c| {
            c.opt();
            name = c.group();
        });
        let name = name?.trim().to_string();
        let on_computer = fonts
            .iter()
            .find(|f| f.eq_ignore_ascii_case(&name))
            .cloned();
        if on_computer.is_some() {
            return on_computer;
        }
        let low = name.to_lowercase();
        let key = [
            ("times", "times"),
            ("termes", "times"),
            ("stix", "times"),
            ("palatino", "palatino"),
            ("pagella", "palatino"),
            ("garamond", "garamond"),
            ("charter", "charter"),
            ("libert", "libertine"),
            ("source serif", "source-serif"),
            ("source sans", "source-sans"),
            ("arial", "sans"),
            ("helvetica", "sans"),
            ("heros", "sans"),
            ("latin modern", ""),
            ("cmu", ""),
        ]
        .iter()
        .find(|(w, _)| low.contains(w))
        .map(|(_, k)| *k);
        Some(match key {
            Some(k) => pick_font(k, fonts, &mut None),
            None => {
                font_missing = Some((name, "New Computer Modern".to_string()));
                "New Computer Modern".into()
            }
        })
    };
    let main_font = named("setmainfont");
    let sans_font = named("setsansfont");
    let mut sans_missing = None;
    let mut f = Fonts {
        body: main_font.unwrap_or_else(|| pick_font(&serif, fonts, &mut font_missing)),
        sans: sans_font.unwrap_or_else(|| pick_font(&sans, fonts, &mut sans_missing)),
    };
    // `\renewcommand{\familydefault}{\sfdefault}`: the whole text in sans.
    let flat: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    let all_sans = [
        "{\\familydefault}{\\sfdefault}",
        "\\familydefault{\\sfdefault}",
    ]
    .iter()
    .any(|w| flat.contains(w));
    if all_sans || base.font == "sans" {
        f.body = f.sans.clone();
        font_missing = sans_missing.take();
    }
    l.body_font = f.body.clone();
    l.heading_font = String::new();
    l.font_size = size;

    // Page.
    for (k, v) in &geometry {
        match k.as_str() {
            "a4paper" => paper = "a4",
            "letterpaper" => paper = "us-letter",
            "b5paper" => paper = "iso-b5",
            "paper" => {
                paper = match v.as_str() {
                    "letterpaper" => "us-letter",
                    "b5paper" => "iso-b5",
                    _ => "a4",
                }
            }
            "twocolumn" => columns = 2,
            _ => {}
        }
    }
    l.paper = paper.into();
    let width = crate::layout::paper_cm(paper).0;
    let mut side: Option<f64> = None;
    let (mut left, mut right) = (None, None);
    for (k, v) in &geometry {
        // `hmargin={2cm,3cm}` holds both sides.
        let v = v.trim_matches(['{', '}']);
        let one = length_cm(v.split(',').next().unwrap_or(v));
        match k.as_str() {
            "margin" | "hmargin" => {
                side = one;
                left = None;
                right = None;
            }
            "left" | "inner" | "lmargin" | "inside" => left = one,
            "right" | "outer" | "rmargin" | "outside" => right = one,
            "textwidth" | "width" => side = one.map(|w| (width - w) / 2.0),
            _ => {}
        }
    }
    if let (Some(a), Some(b)) = (left.or(right), right.or(left)) {
        side = Some((a + b) / 2.0);
    }
    if side.is_none() {
        each(text, "setlength", |c| {
            let what = c.arg();
            let v = c.arg();
            if what.trim() == "\\textwidth" {
                side = length_cm(&v).map(|w| (width - w) / 2.0);
            }
        });
    }
    let side = side.filter(|s| (0.3..9.0).contains(s));
    let mut margins = None;
    match side {
        Some(s) => {
            let near = [("narrow", 1.8), ("normal", 2.5), ("wide", 2.9)]
                .into_iter()
                .min_by(|a, b| (a.1 - s).abs().total_cmp(&(b.1 - s).abs()))
                .unwrap();
            l.margins = near.0.into();
            if (near.1 - s).abs() > 0.35 {
                margins = Some((s, near.1));
            }
        }
        None => {
            l.margins = match (columns, base.margins) {
                (2.., _) => "narrow",
                (_, "narrow") => "normal",
                (_, m) => m,
            }
            .into();
        }
    }
    l.columns = columns;

    // Lines and paragraphs.
    let mut stretch: Option<f64> = None;
    for cmd in ["linespread", "setstretch"] {
        each(text, cmd, |c| {
            stretch = c.arg().trim().parse().ok().or(stretch)
        });
    }
    each(text, "renewcommand", |c| {
        if c.arg().trim() == "\\baselinestretch" {
            stretch = c.arg().trim().parse().ok().or(stretch);
        }
    });
    if let Some(s) = stretch {
        l.line_spacing = if s < 1.13 {
            "single"
        } else if s < 1.5 {
            "onehalf"
        } else {
            "double"
        }
        .into();
    } else if own_class.is_some() || base.design != "thesis" || !l.line_numbers.on {
        // Scrift's thesis design has open lines; LaTeX's classes do not.
        if l.line_spacing == "onehalf" && class != "elsarticle" {
            l.line_spacing = "single".into();
        }
    }
    let start: String = body.chars().take(3000).collect();
    for t in [text, start.as_str()] {
        // Only in the document itself: a package may define a command that
        // uses them.
        if has(t, "onehalfspacing") {
            l.line_spacing = "onehalf".into();
        }
        if has(t, "doublespacing") {
            l.line_spacing = "double".into();
        }
    }
    each(text, "setlength", |c| {
        let what = c.arg();
        let v = c.arg();
        if what.trim() == "\\parindent" {
            space = length_cm(&v).is_some_and(|v| v.abs() < 0.01)
                || matches!(v.trim(), "0" | "\\z@" | "0pt" | "0em" | "0cm");
        }
    });
    each(preamble, "parindent", |c| {
        let v: String = std::iter::from_fn(|| c.bump()).take(6).collect();
        let v = v.trim_start_matches([' ', '=']);
        if v.starts_with("0") && !v.starts_with("0.") {
            space = true;
        }
    });
    l.paragraphs = if space { "space" } else { "indent" }.into();
    l.justify = !(has(preamble, "raggedright") || has(&start, "raggedright"))
        || own_class.is_some() && !has(preamble, "raggedright");

    // Headings.
    let chapters = matches!(base.headings, "chapters" | "koma-chapters")
        || body.contains("\\chapter{")
        || body.contains("\\chapter*{");
    let style = |size: f64, bold: bool, italic: bool, above: f64, below: f64| HeadingStyle {
        size,
        bold,
        italic,
        small_caps: false,
        above,
        below,
    };
    let s = |n: &str| named_size(n, size).unwrap_or(size);
    let sections = vec![
        style(s("Large"), true, false, 1.2, 0.8),
        style(s("large"), true, false, 1.2, 0.7),
        style(size, true, false, 1.2, 0.7),
        style(size, true, false, 1.0, 0.5),
    ];
    l.headings = match base.headings {
        "chapters" | "koma-chapters" => {
            let top = if base.headings == "chapters" {
                "Huge"
            } else {
                "huge"
            };
            let mut h = vec![style(s(top), true, false, 0.0, 1.4)];
            h.extend(sections.into_iter().take(3));
            h
        }
        _ if chapters => {
            let mut h = vec![style(s("Huge"), true, false, 0.0, 1.4)];
            h.extend(sections.into_iter().take(3));
            h
        }
        "ieee" => vec![
            HeadingStyle {
                small_caps: true,
                ..style(size, false, false, 1.4, 0.7)
            },
            style(size, false, true, 1.2, 0.5),
            style(size, false, true, 1.0, 0.4),
            style(size, false, true, 1.0, 0.4),
        ],
        "acm" => vec![
            style(size + 2.0, true, false, 1.1, 0.5),
            style(size + 2.0, true, false, 1.0, 0.5),
            style(size, false, true, 1.0, 0.4),
            style(size, false, true, 1.0, 0.4),
        ],
        "aps" => vec![
            style(size, true, false, 1.6, 0.8),
            style(size, true, false, 1.4, 0.7),
            style(size, false, true, 1.2, 0.6),
            style(size, false, true, 1.0, 0.5),
        ],
        "ams" => vec![
            HeadingStyle {
                small_caps: true,
                ..style(size, false, false, 1.4, 0.7)
            },
            style(size, true, false, 1.2, 0.5),
            style(size, false, true, 1.0, 0.4),
            style(size, false, true, 1.0, 0.4),
        ],
        "elsevier" => vec![
            style(size, true, false, 1.6, 0.8),
            style(size, false, true, 1.4, 0.7),
            style(size, false, true, 1.2, 0.6),
            style(size, false, true, 1.0, 0.5),
        ],
        "lncs" => vec![
            style(12.0, true, false, 1.5, 1.0),
            style(size, true, false, 1.5, 0.8),
            style(size, true, false, 1.3, 0.5),
            style(size, false, true, 1.0, 0.4),
        ],
        "springer" | "latex-small" => vec![
            style(12.0, true, false, 1.3, 0.7),
            style(size, true, false, 1.2, 0.6),
            style(size, false, true, 1.1, 0.5),
            style(size, false, true, 1.0, 0.4),
        ],
        "mdpi" => vec![
            style(size, true, false, 1.3, 0.5),
            style(size, false, true, 1.2, 0.5),
            style(size, false, false, 1.1, 0.4),
            style(size, false, false, 1.0, 0.4),
        ],
        "italic" => vec![
            style(s("Large"), false, true, 1.3, 0.7),
            style(s("large"), false, true, 1.2, 0.6),
            style(size, false, true, 1.1, 0.5),
            style(size, false, true, 1.0, 0.4),
        ],
        _ => sections,
    };
    if base.headings.starts_with("koma") {
        l.heading_font = f.sans.clone();
    }
    l.numbering = match base.headings {
        "ieee" | "aps" => "I.A.1",
        "acm" => "1.1",
        "elsevier" | "ams" | "mdpi" => "1.1.",
        _ => "1.1",
    }
    .into();
    if matches!(base.headings, "ieee" | "aps" | "ams") {
        l.styles.headings[0].align = Some("center".into());
        if base.headings == "aps" {
            l.styles.headings[1].align = Some("center".into());
        }
    }
    l.numbered_depth = 3;
    l.chapter_new_page = chapters;

    // Headings the template restyles. The level each command has here:
    let level = |name: &str| -> Option<usize> {
        let i = match name.trim().trim_start_matches('\\') {
            "chapter" => 0,
            "section" => usize::from(chapters),
            "subsection" => 1 + usize::from(chapters),
            "subsubsection" => 2 + usize::from(chapters),
            _ => return None,
        };
        (i < 4 && (chapters || !name.contains("chapter"))).then_some(i)
    };
    let mut set = |i: usize, look: Look| {
        let to = &mut l.styles.headings[i];
        let old = std::mem::take(to);
        *to = Look {
            font: look.font.or(old.font),
            size: look.size.or(old.size),
            color: look.color.or(old.color),
            bold: look.bold.or(old.bold),
            italic: look.italic.or(old.italic),
            small_caps: look.small_caps.or(old.small_caps),
            align: look.align.or(old.align),
            ..old
        };
    };
    // `\@startsection{section}{1}{indent}{before}{after}{style}`
    each(text, "@startsection", |c| {
        let name = c.arg();
        for _ in 0..4 {
            c.arg();
        }
        let format = c.arg();
        if let Some(i) = level(&name) {
            set(i, heading_look(&format, size, &colors, &f));
        }
    });
    for (cmd, first) in [
        ("sectionfont", 0usize),
        ("subsectionfont", 1),
        ("subsubsectionfont", 2),
    ] {
        each(text, cmd, |c| {
            let i = first + usize::from(chapters);
            if i < 4 {
                set(i, heading_look(&c.arg(), size, &colors, &f));
            }
        });
    }
    each(text, "chapterfont", |c| {
        if chapters {
            set(0, heading_look(&c.arg(), size, &colors, &f));
        }
    });
    each(text, "allsectionsfont", |c| {
        let look = heading_look(&c.arg(), size, &colors, &f);
        for i in 0..4 {
            set(i, look.clone());
        }
    });
    each(text, "titleformat", |c| {
        let star = c.eat("*");
        let name = c.arg();
        if star {
            let format = c.arg();
            if let Some(i) = level(&name) {
                set(i, heading_look(&format, size, &colors, &f));
            }
            return;
        }
        let shape = c.opt();
        let format = c.arg();
        c.arg(); // the number
        c.arg(); // the space after it
        let before = c.arg();
        if let Some(i) = level(&name) {
            let mut look = heading_look(&format!("{format}{before}"), size, &colors, &f);
            if shape.as_deref() == Some("display") && look.align.is_none() {
                look.align = Some("left".into());
            }
            set(i, look);
        }
    });
    // KOMA: `\setkomafont{section}{…}`, `\addtokomafont{disposition}{\rmfamily}`.
    for cmd in ["setkomafont", "addtokomafont"] {
        each(text, cmd, |c| {
            let name = c.arg();
            let format = c.arg();
            if matches!(name.trim(), "disposition" | "sectioning") {
                if format.contains("\\rmfamily") || format.contains("\\normalfont") {
                    l.heading_font = String::new();
                }
                if let Some(v) = heading_look(&format, size, &colors, &f).color {
                    for h in &mut l.styles.headings {
                        h.color = Some(v.clone());
                    }
                }
            } else if let Some(i) = level(&name) {
                let look = heading_look(&format, size, &colors, &f);
                let h = &mut l.styles.headings[i];
                h.color = look.color.or(h.color.take());
                h.size = look.size.or(h.size);
                h.font = look.font.or(h.font.take());
            }
        });
    }

    // Numbers.
    each(text, "setcounter", |c| {
        if c.arg().trim() == "secnumdepth"
            && let Ok(n) = c.arg().trim().parse::<i32>()
        {
            let depth = n + i32::from(chapters);
            if depth <= 0 {
                l.numbering = "none".into();
            } else {
                l.numbered_depth = depth.clamp(1, 4) as u8;
            }
        }
    });
    let top = if chapters {
        "\\thechapter"
    } else {
        "\\thesection"
    };
    each(text, "renewcommand", |c| {
        c.eat("*");
        if c.arg().trim() != top {
            return;
        }
        let how = c.arg();
        if how.contains("\\Roman") {
            l.numbering = "I.A.1".into();
        } else if how.contains("\\Alph") {
            l.numbering = "A.1".into();
        } else if how.contains("\\arabic") {
            l.numbering = if how.trim_end().ends_with('.') {
                "1.1."
            } else {
                "1.1"
            }
            .into();
        }
    });

    // Headers, footers and page numbers.
    l.page_numbers = "bottom-center".into();
    l.page_number_format = "1".into();
    l.plain_first_page = false;
    let mut style_name = String::new();
    each(text, "pagestyle", |c| {
        style_name = c.arg().trim().to_string()
    });
    if style_name == "empty" {
        l.page_numbers = "none".into();
    }
    if style_name == "headings" || style_name == "myheadings" {
        l.page_numbers = "top-right".into();
        l.header[0] = "{section}".into();
        l.plain_first_page = true;
    }
    if style_name == "fancy" || has(text, "fancyhead") || has(text, "fancyfoot") {
        let mut head = [String::new(), String::new(), String::new()];
        let mut foot = [String::new(), "{page}".to_string(), String::new()];
        each(text, "fancyhf", |c| {
            c.opt();
            if c.arg().trim().is_empty() {
                foot[1].clear();
            }
        });
        for (cmd, top) in [("fancyhead", true), ("fancyfoot", false)] {
            each(text, cmd, |c| {
                let places = c.opt();
                let t = slot(&c.arg());
                let to = if top { &mut head } else { &mut foot };
                match places {
                    None => {
                        for s in to.iter_mut() {
                            s.clear();
                        }
                        to[1] = t;
                    }
                    Some(places) => {
                        for p in places.to_uppercase().split(',') {
                            // Right pages count: `LE` is a left page's left.
                            if p.contains('E') && !p.contains('O') {
                                continue;
                            }
                            let i = match () {
                                _ if p.contains('L') => 0,
                                _ if p.contains('C') => 1,
                                _ if p.contains('R') => 2,
                                _ => continue,
                            };
                            to[i] = t.clone();
                        }
                    }
                }
            });
        }
        for (cmd, top, i) in [
            ("lhead", true, 0),
            ("chead", true, 1),
            ("rhead", true, 2),
            ("lfoot", false, 0),
            ("cfoot", false, 1),
            ("rfoot", false, 2),
        ] {
            each(text, cmd, |c| {
                c.opt();
                let t = slot(&c.arg());
                if top {
                    head[i] = t;
                } else {
                    foot[i] = t;
                }
            });
        }
        // A page number on its own is Scrift's page number setting.
        l.page_numbers = "none".into();
        for (slots, at) in [(&mut head, "top"), (&mut foot, "bottom")] {
            for (i, side) in ["left", "center", "right"].iter().enumerate() {
                if slots[i] == "{page}" && l.page_numbers == "none" {
                    l.page_numbers = format!("{at}-{side}");
                    slots[i].clear();
                }
            }
        }
        l.header = head.to_vec();
        l.footer = foot.to_vec();
        l.plain_first_page = l.header.iter().any(|h| !h.is_empty());
    }
    if l.line_numbers.on {
        l.line_numbers = LineNumbers {
            on: true,
            every: if has(text, "modulolinenumbers") { 5 } else { 1 },
            restart: if packages
                .iter()
                .any(|(p, o)| p == "lineno" && o.contains("pagewise"))
            {
                "page"
            } else {
                "document"
            }
            .into(),
            ..Default::default()
        };
    }
    l.references.numbered = false;
    l.references.font_size = if columns > 1 {
        (size - 1.0).max(8.0)
    } else {
        0.0
    };
    l.references.spacing = if columns > 1 { "compact" } else { "normal" }.into();
    // The front page made from \maketitle takes the design's place.
    l.title_page = false;
    Found {
        layout: l.sanitized(),
        chapters,
        class,
        language,
        other_language,
        font_missing,
        margins,
        unknown_class,
        colors,
        title_page,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lengths_and_colours() {
        assert!((length_cm("1in").unwrap() - 2.54).abs() < 1e-9);
        assert!((length_cm("25 mm").unwrap() - 2.5).abs() < 1e-9);
        assert_eq!(length_cm("\\textwidth"), None);
        let none = HashMap::new();
        assert_eq!(color("blue!50!black", &none), Some(0x000080));
        assert_eq!(color("red!20", &none), Some(0xFFCCCC));
        assert_eq!(define_color("rgb", "0,0.5,1"), Some(0x0080FF));
        assert_eq!(define_color("HTML", "7D2A35"), Some(0x7D2A35));
    }

    #[test]
    fn own_colours_and_mixes() {
        let own = HashMap::from([("house".to_string(), 0x0B5C6B)]);
        assert_eq!(color("house", &own), Some(0x0B5C6B));
        assert_eq!(color("black!50", &own), Some(0x808080));
        assert_eq!(color("nothing", &own), None);
    }

    #[test]
    fn header_text_gets_fields() {
        assert_eq!(
            slot("\\small Page \\thepage\\ of \\pageref{LastPage}"),
            "Page {page} of {pages}"
        );
        assert_eq!(slot("\\nouppercase{\\leftmark}"), "{section}");
        assert_eq!(slot("\\textit{My paper}"), "My paper");
    }
}
