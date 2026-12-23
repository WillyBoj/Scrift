//! Running text: letters, formatting, and what each command becomes.

use serde_json::{Value, json};

use super::meta::capital;
use super::text::{self, Cur};
use super::words::*;
use super::{Importer, MAX_NESTING, Marks, Out, Target, look, plain_of, trim};
use crate::latex_math;

/// Commands that say how something is set, with nothing to bring along, and
/// what they take: `m` an argument, `o` an option, `d` a bare length.
fn ignored(name: &str) -> Option<&'static str> {
    Some(match name {
        "noindent"
        | "indent"
        | "smallskip"
        | "medskip"
        | "bigskip"
        | "vfill"
        | "hfill"
        | "hfil"
        | "vfil"
        | "vss"
        | "hss"
        | "null"
        | "relax"
        | "protect"
        | "leavevmode"
        | "sloppy"
        | "fussy"
        | "raggedbottom"
        | "flushbottom"
        | "frontmatter"
        | "mainmatter"
        | "backmatter"
        | "makeatletter"
        | "makeatother"
        | "rmfamily"
        | "sffamily"
        | "mdseries"
        | "upshape"
        | "selectfont"
        | "boldmath"
        | "unboldmath"
        | "onehalfspacing"
        | "doublespacing"
        | "singlespacing"
        | "linenumbers"
        | "nolinenumbers"
        | "balance"
        | "FloatBarrier"
        | "hline"
        | "toprule"
        | "midrule"
        | "bottomrule"
        | "displaystyle"
        | "textstyle"
        | "scriptstyle"
        | "nonumber"
        | "notag"
        | "qedhere"
        | "qed"
        | "peerreviewmaketitle"
        | "IEEEpeerreviewmaketitle"
        | "IEEEoverridecommandlockouts"
        | "makeindex"
        | "printindex"
        | "makeglossaries"
        | "printglossary"
        | "printglossaries"
        | "printacronyms"
        | "phantomsection"
        | "strut"
        | "nobreak"
        | "break"
        | "goodbreak"
        | "samepage"
        | "ignorespaces"
        | "unskip"
        | "bgroup"
        | "egroup"
        | "begingroup"
        | "endgroup"
        | "allowdisplaybreaks"
        | "nopagebreak"
        | "nolinebreak"
        | "linebreak"
        | "today"
        | "justifying"
        | "justify"
        | "footnotemark"
        | "do"
        | "else"
        | "fi"
        | "endfirsthead"
        | "endhead"
        | "endfoot"
        | "endlastfoot"
        | "tabularnewline"
        | "twocolumn"
        | "onecolumn"
        | "tightlist"
        | "pause"
        | "nohyphens"
        | "flushcolsend"
        | "IEEEcompsoctitleabstractindextext"
        | "IEEEdisplaynontitleabstractindextext"
        | "IEEEraisesectionheading"
        | "listoftodos"
        | "normalcolor"
        | "itemsep"
        | "newline*"
        | "hbox"
        | "vbox"
        | "par*"
        | "bibliographyfont"
        | "onehalfspace" => "",
        "vspace"
        | "hspace"
        | "thispagestyle"
        | "pagestyle"
        | "pagenumbering"
        | "hyphenation"
        | "phantom"
        | "vphantom"
        | "hphantom"
        | "index"
        | "bibliographystyle"
        | "markright"
        | "selectlanguage"
        | "enlargethispage"
        | "geometry"
        | "nocite"
        | "includeonly"
        | "linespread"
        | "setstretch"
        | "usetikzlibrary"
        | "pgfplotsset"
        | "tikzset"
        | "lstset"
        | "hypersetup"
        | "sisetup"
        | "cline"
        | "stepcounter"
        | "refstepcounter"
        | "bstctlcite"
        | "newcounter"
        | "IEEEpubid"
        | "special"
        | "typeout"
        | "DeclareGraphicsExtensions"
        | "titlerunning"
        | "authorrunning"
        | "tocauthor"
        | "toctitle"
        | "shorttitle"
        | "shortauthor"
        | "shortauthors"
        | "runningtitle"
        | "runningauthor"
        | "logo"
        | "acmYear"
        | "acmDOI"
        | "acmISBN"
        | "acmPrice"
        | "acmJournal"
        | "acmVolume"
        | "acmNumber"
        | "acmArticle"
        | "acmMonth"
        | "copyrightyear"
        | "setcopyright"
        | "received"
        | "journalname"
        | "pubvolume"
        | "issuenum"
        | "articlenumber"
        | "pubyear"
        | "datereceived"
        | "daterevised"
        | "dateaccepted"
        | "datepublished"
        | "firstpage"
        | "lastpage"
        | "newlength"
        | "newsavebox"
        | "theoremstyle"
        | "usebox"
        | "acmBooktitle"
        | "acmSubmissionID"
        | "journal"
        | "bibliographyunit"
        | "addbibresource*"
        | "RestyleAlgo" => "m",
        "captionsetup" | "todo" | "missingfigure" | "ccsdesc" | "usepackage" | "rowcolor"
        | "cellcolor" | "columncolor" | "arrayrulecolor" | "cmidrule" | "fancyhead"
        | "fancyfoot" | "fancyhf" | "lhead" | "rhead" | "chead" | "lfoot" | "rfoot" | "cfoot"
        | "addbibresource" => "om",
        "markboth" | "setlength" | "addtolength" | "setcounter" | "addtocounter" | "settowidth"
        | "pdfbookmark" | "counterwithin" | "counterwithout" | "numberwithin" | "addtocontents"
        | "colorlet" | "titleformat*" | "savebox" | "sbox" => "mm",
        "addcontentsline" | "rowcolors" => "mmm",
        "titlespacing" => "mmmm",
        "titleformat" => "mommmm",
        "acmConference" => "ommm",
        "vskip" | "hskip" | "kern" | "parskip" | "parindent" | "baselineskip" | "tabcolsep"
        | "textwidth" | "textheight" | "topmargin" | "oddsidemargin" | "evensidemargin" => "d",
        _ => return None,
    })
}

/// Commands whose arguments are simply text, so that using them needs no
/// word in the report.
const PLAIN_TEXT: &[&str] = &[
    "mbox",
    "text",
    "textrm",
    "textsf",
    "textmd",
    "textup",
    "textnormal",
    "ensuremath",
    "fnm",
    "sur",
    "spfx",
    "sfx",
    "orgdiv",
    "orgname",
    "orgaddress",
    "street",
    "city",
    "postcode",
    "state",
    "country",
    "streetaddress",
    "position",
    "llap",
    "rlap",
    "lowercase",
    "uppercase",
    "MakeLowercase",
    "firstname",
    "familyname",
    "given",
    "abs",
    "smash",
    "bibinfo",
    "bibnamefont",
    "bibfnamefont",
    "natexlab",
    "multicolumn",
    "makecell",
    "thead",
    "shortstack",
    "specialcell",
    "at",
    "and",
];

impl Importer<'_, '_> {
    /// Reads text to its end, writing paragraphs and blocks to `out`.
    pub(super) fn flow(&mut self, cur: &mut Cur, out: &mut Out, marks: &Marks) {
        if self.depth >= MAX_NESTING {
            return;
        }
        self.depth += 1;
        let mut marks = marks.clone();
        while let Some(c) = cur.peek() {
            match c {
                '\\' => {
                    let name = cur.command();
                    self.command(&name, cur, out, &mut marks);
                }
                '{' => {
                    let group = cur.group().unwrap_or_default();
                    let align = out.align;
                    self.flow(&mut Cur::new(&group), out, &marks);
                    if out.align != align {
                        out.end_paragraph();
                        out.align = align;
                    }
                }
                '}' | '&' => {
                    cur.bump();
                }
                '$' => {
                    cur.bump();
                    if cur.eat("$") {
                        let raw = cur.until("$$");
                        self.equation(&raw, "displaymath", out);
                    } else {
                        let raw = inline_math(cur);
                        self.inline_equation(&raw, out, &marks);
                    }
                }
                '~' => {
                    cur.bump();
                    out.text("\u{a0}", &marks);
                }
                c if c.is_whitespace() && c != '\u{a0}' => {
                    let mut lines = 0;
                    while let Some(c) = cur.peek().filter(|c| c.is_whitespace() && *c != '\u{a0}') {
                        lines += usize::from(c == '\n');
                        cur.bump();
                    }
                    if lines > 1 {
                        out.end_paragraph();
                    } else {
                        out.space(&marks);
                    }
                }
                '`' => {
                    cur.bump();
                    out.text(if cur.eat("`") { "“" } else { "‘" }, &marks);
                }
                '\'' => {
                    cur.bump();
                    out.text(if cur.eat("'") { "”" } else { "’" }, &marks);
                }
                '-' => {
                    let s = if cur.eat("---") {
                        "—"
                    } else if cur.eat("--") {
                        "–"
                    } else {
                        cur.bump();
                        "-"
                    };
                    out.text(s, &marks);
                }
                _ => {
                    // A run of ordinary letters at once.
                    let mut run = String::new();
                    while let Some(c) = cur.peek().filter(|c| {
                        *c == '\u{a0}' || !(c.is_whitespace() || r"\{}$~`'-&".contains(*c))
                    }) {
                        run.push(c);
                        cur.bump();
                    }
                    out.text(&run, &marks);
                }
            }
        }
        self.depth -= 1;
    }

    /// LaTeX as inline content (a caption, a cell, a heading).
    pub(super) fn inline(&mut self, raw: &str) -> Vec<Value> {
        self.inline_with(raw, &Marks::default())
    }

    pub(super) fn inline_with(&mut self, raw: &str, marks: &Marks) -> Vec<Value> {
        let mut out = Out::default();
        self.flow(&mut Cur::new(raw), &mut out, marks);
        let mut inline: Vec<Value> = vec![];
        for b in out.finish() {
            let part = match b["type"].as_str().unwrap_or("") {
                "mathBlock" => vec![json!({"type": "mathInline", "attrs": {
                    "math": b["attrs"]["math"], "valid": b["attrs"]["valid"]}})],
                "paragraph" | "heading" => b["content"].as_array().cloned().unwrap_or_default(),
                _ => match plain_of(&b) {
                    t if t.is_empty() => continue,
                    t => vec![json!({"type": "text", "text": t})],
                },
            };
            if !inline.is_empty() {
                inline.push(json!({"type": "hardBreak"}));
            }
            inline.extend(part);
        }
        trim(&mut inline);
        inline
    }

    /// LaTeX as plain text, for places that hold nothing else.
    pub(super) fn plain(&mut self, raw: &str) -> String {
        let inline = self.inline(raw);
        let mut s = String::new();
        for n in &inline {
            match n["type"].as_str().unwrap_or("") {
                "text" => {
                    let t = n["text"].as_str().unwrap_or("");
                    let raised = n["marks"]
                        .as_array()
                        .is_some_and(|m| m.iter().any(|m| m["type"] == "superscript"));
                    s.push_str(&if raised {
                        superscript(t)
                    } else {
                        t.to_string()
                    });
                }
                "hardBreak" => s.push(' '),
                "citation" => {
                    let names: Vec<String> = n["attrs"]["keys"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(Value::as_str)
                        .map(|k| self.cited_as(k))
                        .collect();
                    self.report.plain_citations += 1;
                    s.push_str(&format!("({})", names.join("; ")));
                }
                "crossRef" => s.push_str(n["attrs"]["target"].as_str().unwrap_or("")),
                "mathInline" => {
                    let t = n["_tex"].as_str().or(n["attrs"]["math"].as_str());
                    s.push_str(t.unwrap_or(""));
                }
                _ => {}
            }
        }
        s.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    /// Reads one more argument as text in the same paragraph.
    fn go_on(&mut self, cur: &mut Cur, out: &mut Out, marks: &Marks) {
        let raw = cur.arg();
        self.flow(&mut Cur::new(&raw), out, marks);
    }

    pub(super) fn command(&mut self, name: &str, cur: &mut Cur, out: &mut Out, marks: &mut Marks) {
        // The author's own commands come first.
        let bare = name.trim_end_matches('*');
        if let Some(m) = self.macros.commands.get(bare) {
            if self.budget > 0 && cur.len() < 40_000_000 {
                self.budget -= 1;
                if name != bare {
                    cur.push("*");
                }
                let t = m.expand(cur);
                cur.push(&t);
            }
            return;
        }
        if self.define(name, cur) || self.metadata(name, cur) {
            return;
        }
        match name {
            "\\" | "newline" => {
                cur.eat("*");
                if cur.peek() == Some('[') {
                    cur.opt();
                }
                if !out.inline.is_empty() {
                    out.inline.push(json!({"type": "hardBreak"}));
                }
                cur.skip_space();
                return;
            }
            "(" => {
                let raw = cur.until("\\)");
                return self.inline_equation(&raw, out, marks);
            }
            "[" => {
                let raw = cur.until("\\]");
                return self.equation(&raw, "displaymath", out);
            }
            "'" | "`" | "^" | "\"" | "~" | "=" | "." | "c" | "v" | "u" | "H" | "r" | "k" | "d"
                if cur
                    .peek()
                    .is_some_and(|c| c.is_alphabetic() || matches!(c, '{' | '\\')) =>
            {
                let l = cur.arg();
                let l = text::accent(name, &l).unwrap_or(l);
                out.text(&l, marks);
                return;
            }
            _ => {}
        }
        if let Some(s) = text::sign(name) {
            cur.eat("{}");
            out.text(s, marks);
            return;
        }
        match name {
            "begin" => {
                let env = cur.group().unwrap_or_default().trim().to_string();
                self.environment(&env, cur, out, marks);
            }
            "end" => {
                cur.group();
            }
            "par" => out.end_paragraph(),

            // Headings
            "part" | "part*" | "chapter" | "chapter*" | "addchap" | "addchap*" | "section"
            | "section*" | "addsec" | "addsec*" | "subsection" | "subsection*"
            | "subsubsection" | "subsubsection*" | "frametitle" => {
                cur.opt();
                let raw = cur.arg();
                self.new_heading(name, &raw, out);
            }
            "paragraph" | "paragraph*" | "subparagraph" | "subparagraph*" => {
                // These run on into the text, as in LaTeX.
                cur.opt();
                let raw = cur.arg();
                out.end_paragraph();
                out.inline = self.inline_with(&raw, &Marks::bold());
                out.text(" ", &Marks::default());
                cur.skip_all_space();
            }
            "appendix" | "appendices" => {
                out.block(json!({"type": "partStart",
                    "attrs": {"kind": "appendix", "title": "", "newPage": false}}));
            }
            "maketitle" | "IEEEmaketitle" => {
                self.made_title = true;
                out.end_paragraph();
            }
            "tableofcontents" => {
                let depth = self.toc_depth.unwrap_or(3);
                out.block(json!({"type": "tableOfContents", "attrs": {"depth": depth}}));
            }
            "listoffigures" => out.block(json!({"type": "listOfFigures"})),
            "listoftables" => out.block(json!({"type": "listOfTables"})),
            "newpage" | "clearpage" | "cleardoublepage" | "pagebreak" => {
                cur.opt();
                out.end_paragraph();
                if out.blocks.last().is_some_and(|b| b["type"] != "pageBreak") {
                    out.blocks.push(json!({"type": "pageBreak"}));
                }
            }
            "bibliography" | "printbibliography" => {
                cur.opt();
                if name == "bibliography" {
                    cur.group();
                }
                out.end_paragraph();
                if !out.blocks.iter().any(|b| b["type"] == "bibliography") {
                    out.blocks.push(json!({"type": "bibliography"}));
                }
            }

            // Formatting
            "textbf" | "strong" | "textit" | "emph" | "textsl" | "underline" | "uline" | "ul"
            | "sout" | "st" | "texttt" | "path" | "code" | "textsubscript" | "textsuperscript"
            | "tnote" | "hl" | "textsc" | "MakeUppercase" | "MakeTextUppercase" => {
                let mut m = marks.clone();
                match name {
                    "textbf" | "strong" => m.bold = true,
                    // Emphasis inside italics is upright.
                    "emph" => m.italic = !m.italic,
                    "textit" | "textsl" => m.italic = true,
                    "underline" | "uline" | "ul" => m.underline = true,
                    "sout" | "st" => m.strike = true,
                    "texttt" | "path" | "code" => m.code = true,
                    "textsubscript" => m.sub = true,
                    "textsuperscript" | "tnote" => m.sup = true,
                    "hl" => m.highlight = Some(0xFFF59D),
                    _ => {}
                }
                self.go_on(cur, out, &m);
            }
            "bfseries" | "bf" => marks.bold = true,
            "itshape" | "it" | "sl" | "slshape" => marks.italic = true,
            "em" => marks.italic = !marks.italic,
            "ttfamily" | "tt" => marks.code = true,
            "normalfont" | "rm" => {
                marks.bold = false;
                marks.italic = false;
            }
            "sf" | "sc" | "scshape" => {}
            "centering" | "center" => out.align = Some("center"),
            "raggedleft" => out.align = Some("right"),
            "raggedright" => out.align = None,
            "centerline" => {
                let raw = cur.arg();
                self.aligned(&raw, Some("center"), out, marks);
            }
            "textcolor" | "color" => {
                let model = cur.opt();
                let c = cur.arg();
                let value = match model {
                    Some(m) => look::define_color(&m, &c),
                    None => look::color(&c, &self.colors),
                }
                .filter(|v| *v != 0);
                if name == "color" {
                    marks.color = value;
                } else {
                    let color = value.or(marks.color);
                    self.go_on(
                        cur,
                        out,
                        &Marks {
                            color,
                            ..marks.clone()
                        },
                    );
                }
            }
            "colorbox" | "fcolorbox" => {
                cur.opt();
                let mut c = cur.arg();
                if name == "fcolorbox" {
                    c = cur.arg();
                }
                let highlight = look::color(&c, &self.colors).filter(|v| *v != 0xFFFFFF);
                self.go_on(
                    cur,
                    out,
                    &Marks {
                        highlight,
                        ..marks.clone()
                    },
                );
            }
            "tiny" | "scriptsize" | "footnotesize" | "small" | "large" | "Large" | "LARGE"
            | "huge" | "Huge" | "normalsize" => {
                if self.in_title_page {
                    marks.size =
                        look::named_size(name, self.font_size).filter(|_| name != "normalsize");
                }
            }
            "fontsize" => {
                let n = cur.arg();
                cur.arg();
                if self.in_title_page {
                    marks.size = n.trim().trim_end_matches("pt").trim().parse().ok();
                }
            }

            // Boxes: their text goes on as it is.
            "parbox" | "raisebox" | "scalebox" | "resizebox" | "resizebox*" | "rotatebox"
            | "adjustbox" | "makebox" | "framebox" | "fbox" | "foreignlanguage" | "textls" => {
                let skip = match name {
                    "resizebox" | "resizebox*" => 2,
                    "makebox" | "framebox" | "fbox" | "textls" => 0,
                    _ => 1,
                };
                while cur.opt().is_some() {}
                for _ in 0..skip {
                    cur.arg();
                    while cur.opt().is_some() {}
                }
                self.go_on(cur, out, marks);
            }
            "enquote" | "enquote*" => {
                out.text("“", marks);
                self.go_on(cur, out, marks);
                out.text("”", marks);
            }
            "texorpdfstring" => {
                self.go_on(cur, out, marks);
                cur.arg();
            }
            "IEEEPARstart" | "lettrine" | "dropcap" => {
                cur.opt();
                self.go_on(cur, out, marks);
                self.go_on(cur, out, marks);
            }
            "verb" | "verb*" | "lstinline" | "mintinline" => {
                cur.opt();
                if name == "mintinline" {
                    cur.group();
                }
                let code = match cur.peek() {
                    Some('{') => cur.group().unwrap_or_default(),
                    Some(c) => {
                        cur.bump();
                        cur.until(&c.to_string())
                    }
                    None => String::new(),
                };
                let m = Marks {
                    code: true,
                    ..Default::default()
                };
                out.text(&code, &m);
            }

            // Links
            "url" | "nolinkurl" | "doi" => {
                let raw = address(&cur.arg());
                let href = if name == "doi" && !raw.starts_with("http") {
                    format!("https://doi.org/{raw}")
                } else {
                    raw.clone()
                };
                let m = Marks {
                    link: safe_link(&href),
                    ..marks.clone()
                };
                out.text(&raw, &m);
            }
            "href" => {
                cur.opt();
                let link = safe_link(&address(&cur.arg()));
                self.go_on(
                    cur,
                    out,
                    &Marks {
                        link,
                        ..marks.clone()
                    },
                );
            }
            "hyperlink" | "hypertarget" | "hyperref" => {
                if cur.opt().is_none() {
                    cur.arg();
                }
                self.go_on(cur, out, marks);
            }

            // Notes
            "footnote" | "footnotetext" | "thanks" | "marginpar" | "marginnote" | "sidenote"
            | "endnote" => {
                cur.opt();
                let raw = cur.arg();
                let t = self.plain(&raw);
                if t.is_empty() {
                    return;
                }
                let note = json!({"type": "footnote", "attrs": {"text": t}});
                // `\footnotetext` after a table belongs to what came before.
                if name == "footnotetext"
                    && out.inline.is_empty()
                    && let Some(last) = out.blocks.last_mut()
                    && last["type"] == "paragraph"
                    && let Some(c) = last["content"].as_array_mut()
                {
                    c.push(note);
                } else {
                    out.inline.push(note);
                }
            }

            "label" => {
                let l = cur.arg();
                if let Some(h) = &self.heading {
                    let t = Target::Node(h.clone());
                    self.labels.entry(l.trim().to_string()).or_insert(t);
                }
            }
            // Scrift has no references to page numbers; for those the thing
            // itself is referred to.
            "ref" | "ref*" | "autoref" | "autoref*" | "cref" | "cref*" | "Cref" | "Cref*"
            | "eqref" | "vref" | "Vref" | "nameref" | "subref" | "labelcref" | "Ref" | "zcref"
            | "pageref" | "vpageref" => {
                cur.opt();
                let list = cur.arg();
                let all: Vec<&str> = list
                    .split(',')
                    .map(str::trim)
                    .filter(|l| !l.is_empty())
                    .collect();
                for (i, l) in all.iter().enumerate() {
                    if i > 0 {
                        let last = i + 1 == all.len();
                        out.text(if last { " and " } else { ", " }, marks);
                    }
                    out.inline.push(pending_ref(l));
                }
            }
            "crefrange" | "Crefrange" => {
                let (a, b) = (cur.arg(), cur.arg());
                out.inline.push(pending_ref(a.trim()));
                out.text(" to ", marks);
                out.inline.push(pending_ref(b.trim()));
            }

            "includegraphics" | "includegraphics*" | "includesvg" | "epsfbox" => {
                let opts = cur.opt().unwrap_or_default();
                let file = cur.arg();
                let node = self.picture_node(&file, &opts, vec![], None);
                out.block(node);
            }
            "caption" | "caption*" | "captionof" => {
                // Outside a figure or table: ordinary centred text.
                if name == "captionof" {
                    cur.arg();
                }
                cur.opt();
                let raw = cur.arg();
                self.aligned(&raw, Some("center"), out, marks);
            }
            "rule" => {
                cur.opt();
                let w = cur.arg();
                cur.arg();
                if w.contains("width") && !w.trim().starts_with("0.") {
                    out.block(json!({"type": "horizontalRule"}));
                }
            }
            "hrule" | "hrulefill" => out.block(json!({"type": "horizontalRule"})),

            // Numbers with units
            "num" | "ang" | "si" | "unit" | "SI" | "qty" | "numrange" | "SIrange" | "qtyrange" => {
                cur.opt();
                let a = cur.arg();
                let t = match name {
                    "num" => number(&a),
                    "ang" => format!("{}°", number(&a)),
                    "si" | "unit" => units(&a),
                    "numrange" => format!("{}–{}", number(&a), number(&cur.arg())),
                    _ => {
                        let mut n = number(&a);
                        if name.ends_with("range") {
                            n = format!("{n}–{}", number(&cur.arg()));
                        }
                        let u = units(&cur.arg());
                        let gap = if matches!(u.as_str(), "°" | "%") {
                            ""
                        } else {
                            "\u{a0}"
                        };
                        format!("{n}{gap}{u}")
                    }
                };
                out.text(&t, marks);
            }
            "ce" | "cf" => {
                let raw = cur.arg();
                chemistry(&raw, out, marks);
            }

            // Abbreviations
            "ac" | "Ac" | "acp" | "Acp" | "acl" | "aclp" | "acs" | "acsp" | "acf" | "acfp"
            | "gls" | "Gls" | "glspl" | "Glspl" | "acrshort" | "acrlong" | "acrfull"
            | "acrshortpl" | "acrlongpl" | "acrfullpl" | "glsentryshort" | "glsentrylong"
            | "glsentrytext" | "glsxtrshort" => {
                cur.opt();
                let key = cur.arg();
                let t = self.acronym(name, &key);
                out.text(&t, marks);
            }

            "tikz" => {
                // `\tikz \draw …;` or `\tikz{…}`
                cur.opt();
                let code = cur.group().unwrap_or_else(|| cur.until(";"));
                self.code("drawing", &format!("\\tikz{{{code}}}"), out);
            }
            "abstract" => {
                let raw = cur.arg();
                self.abstract_text(&raw, out);
            }
            _ if name.to_lowercase().contains("cite")
                && !matches!(name, "nocite" | "nocite*" | "bstctlcite") =>
            {
                self.cite(name, cur, out, marks);
            }
            _ => self.other_command(name, cur),
        }
    }

    /// What has nothing to bring along, and what Scrift doesn't know: there
    /// the words are kept and the command is reported.
    fn other_command(&mut self, name: &str, cur: &mut Cur) {
        let bare = name.trim_end_matches('*');
        if let Some(spec) = ignored(name).or_else(|| ignored(bare)) {
            for c in spec.chars() {
                match c {
                    'o' => {
                        cur.opt();
                    }
                    'd' => skip_length(cur),
                    _ => {
                        if name == "cmidrule" {
                            cur.delimited('(', ')');
                        }
                        cur.arg();
                    }
                }
            }
            return;
        }
        while cur.opt().is_some() {}
        if !PLAIN_TEXT.contains(&bare) && !name.contains('@') && bare.len() > 1 {
            *self.report.commands.entry(bare.to_string()).or_default() += 1;
        }
    }

    fn acronym(&mut self, name: &str, key: &str) -> String {
        let plural = name.ends_with("pl") || (name.starts_with(['a', 'A']) && name.ends_with('p'));
        let s = if plural { "s" } else { "" };
        let Some((short, long)) = self.acronyms.get(key) else {
            return format!("{key}{s}");
        };
        let short = format!("{short}{s}");
        let long = if long.is_empty() {
            short.clone()
        } else {
            format!("{long}{s}")
        };
        let full = format!("{long} ({short})");
        let t = match name.trim_end_matches("pl") {
            "acl" | "aclp" | "acrlong" | "glsentrylong" => long,
            "acf" | "acfp" | "acrfull" => full,
            // Written out the first time it is used.
            "ac" | "Ac" | "acp" | "Acp" | "gls" | "Gls"
                if long != short && self.used_acronyms.insert(key.to_string()) =>
            {
                full
            }
            _ => short,
        };
        if name.starts_with(['G', 'A']) {
            capital(&t)
        } else {
            t
        }
    }

    /// Text set to one side or in the middle.
    pub(super) fn aligned(
        &mut self,
        raw: &str,
        align: Option<&'static str>,
        out: &mut Out,
        marks: &Marks,
    ) {
        out.end_paragraph();
        let before = std::mem::replace(&mut out.align, align);
        self.flow(&mut Cur::new(raw), out, marks);
        out.end_paragraph();
        out.align = before;
    }

    pub(super) fn new_heading(&mut self, name: &str, raw: &str, out: &mut Out) {
        let base = u8::from(self.chapters);
        let level = match name.trim_end_matches('*') {
            "part" => {
                self.report.parts = true;
                1
            }
            "chapter" | "addchap" => 1,
            "section" | "addsec" => 1 + base,
            "subsection" => 2 + base,
            "frametitle" => 2,
            _ => 3 + base,
        };
        // A label may stand inside the heading.
        let (raw, labels) = take_labels(raw);
        let content = self.inline(&raw);
        if content.is_empty() {
            return;
        }
        let title: String = content.iter().map(plain_of).collect();
        let id = self.new_label("sec", &title);
        self.report.headings += 1;
        if name.ends_with('*') || name.starts_with("add") {
            self.report.starred += 1;
        } else if level == 1 {
            self.section += 1;
            // Theorems numbered within sections start again.
            for (env, t) in &self.theorems {
                if t.within {
                    self.counters.remove(env);
                }
            }
        }
        for l in labels {
            self.labels.insert(l, Target::Node(id.clone()));
        }
        self.heading = Some(id.clone());
        out.block(json!({"type": "heading",
            "attrs": {"level": level, "label": id}, "content": content}));
    }

    // ---- Equations ----

    /// LaTeX math as Typst's, and whether Typst can read it.
    fn math(&mut self, raw: &str, display: bool) -> (String, bool) {
        self.report.equations += 1;
        let tex = self.macros.unfold(raw);
        let (math, ok) = match latex_math::to_typst(tex.trim()) {
            Ok(c) => {
                let ok = !c.math.trim().is_empty() && (self.check_math)(&c.math, display);
                self.report.math_commands.extend(c.unknown);
                (c.math, ok)
            }
            Err(_) => (tex.trim().to_string(), false),
        };
        if !ok {
            self.report.bad_equations += 1;
        }
        (math, ok)
    }

    pub(super) fn inline_equation(&mut self, raw: &str, out: &mut Out, marks: &Marks) {
        let t = raw.trim();
        if t.is_empty() {
            return;
        }
        // `m$^2$` and `$^{1,2}$` are raised text, not equations.
        if let Some(s) = t.strip_prefix(['^', '_']) {
            let mut s = s.replace(['{', '}'], "");
            for (from, to) in [
                ("\\circ", "°"),
                ("\\dagger", "†"),
                ("\\ddagger", "‡"),
                ("\\ast", "*"),
                ("\\textrm", ""),
                ("\\text", ""),
                ("\\mathrm", ""),
                ("\\rm", ""),
            ] {
                s = s.replace(from, to);
            }
            let s = s.trim();
            if s == "°" {
                out.text(s, marks);
                return;
            }
            if !s.is_empty() && !s.contains(['\\', '^', '_']) {
                let m = Marks {
                    sup: t.starts_with('^'),
                    sub: t.starts_with('_'),
                    ..marks.clone()
                };
                out.text(&s.replace('-', "−"), &m);
                return;
            }
        }
        let (math, valid) = self.math(t, false);
        out.inline.push(
            json!({"type": "mathInline", "attrs": {"math": math, "valid": valid}, "_tex": t}),
        );
    }

    /// An equation on its own line.
    pub(super) fn equation(&mut self, raw: &str, env: &str, out: &mut Out) {
        let (raw, labels) = take_labels(raw);
        // The last row's `\\` would leave an empty line.
        let mut body = raw.trim();
        while let Some(b) = body.strip_suffix("\\\\") {
            body = b.trim_end();
        }
        if body.is_empty() {
            return;
        }
        let bare = env.trim_end_matches('*');
        let rows = if matches!(
            bare,
            "align" | "gather" | "eqnarray" | "flalign" | "alignat" | "xalignat" | "IEEEeqnarray"
        ) {
            split_top(body, &["\\\\"]).len()
        } else {
            1
        };
        let silent = body.matches("\\nonumber").count() + body.matches("\\notag").count();
        let starred = env.ends_with('*') || matches!(bare, "displaymath" | "math");
        let numbered = (!starred && rows > silent) || body.contains("\\tag");
        if numbered && rows > silent + 1 {
            self.report.grouped_equations = true;
        }
        // Rows and `&` mean something only inside their environment.
        let tex = match bare {
            "displaymath" | "equation" | "math" | "dmath" => body.to_string(),
            "eqnarray" | "IEEEeqnarray" => {
                format!("\\begin{{align}}{}\\end{{align}}", eqnarray(body))
            }
            "gather" | "multline" | "dgroup" => format!("\\begin{{gather}}{body}\\end{{gather}}"),
            _ => format!("\\begin{{align}}{body}\\end{{align}}"),
        };
        let (math, valid) = self.math(&tex, true);
        let id = self.label_for("eq", &labels);
        out.block(json!({"type": "mathBlock", "attrs": {
            "math": math, "valid": valid, "numbered": numbered, "label": id}}));
    }
}

/// A cross-reference whose target is looked up when all of the text is read.
fn pending_ref(label: &str) -> Value {
    json!({"type": "crossRef", "attrs": {"target": label}, "_tex": true})
}
