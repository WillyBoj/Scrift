//! LaTeX equations in and out: what is pasted or built in the visual
//! equation editor (which speaks LaTeX) becomes Typst math, and Typst math
//! becomes LaTeX so an equation can be opened in the visual editor again.
//!
//! LaTeX is only read, never run: macros are not expanded and nothing is
//! loaded. A command Scrift doesn't know is kept as a word and reported.

use serde::Serialize;
use typst::syntax::ast::{self, Arg, AstNode, Expr, MathTextKind};
use typst::syntax::parse_math;

/// An equation read from LaTeX.
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct Converted {
    /// Typst math.
    pub math: String,
    /// Commands that are not known (`\foo`), each once. They are shown as
    /// words in the equation.
    pub unknown: Vec<String>,
}

/// Longest equation read, in characters.
const MAX_LENGTH: usize = 20_000;
/// Deepest nesting of groups.
const MAX_DEPTH: usize = 80;

/// Symbols: LaTeX command, Typst name. Where several commands give the same
/// symbol, the first is used on the way back.
const SYMBOLS: &[(&str, &str)] = &[
    // Greek
    ("alpha", "alpha"),
    ("beta", "beta"),
    ("gamma", "gamma"),
    ("delta", "delta"),
    ("varepsilon", "epsilon"),
    ("epsilon", "epsilon.alt"),
    ("zeta", "zeta"),
    ("eta", "eta"),
    ("theta", "theta"),
    ("vartheta", "theta.alt"),
    ("iota", "iota"),
    ("kappa", "kappa"),
    ("lambda", "lambda"),
    ("mu", "mu"),
    ("nu", "nu"),
    ("xi", "xi"),
    ("pi", "pi"),
    ("varpi", "pi.alt"),
    ("rho", "rho"),
    ("varrho", "rho.alt"),
    ("sigma", "sigma"),
    ("varsigma", "sigma.alt"),
    ("tau", "tau"),
    ("upsilon", "upsilon"),
    ("varphi", "phi"),
    ("phi", "phi.alt"),
    ("chi", "chi"),
    ("psi", "psi"),
    ("omega", "omega"),
    ("Gamma", "Gamma"),
    ("Delta", "Delta"),
    ("Theta", "Theta"),
    ("Lambda", "Lambda"),
    ("Xi", "Xi"),
    ("Pi", "Pi"),
    ("Sigma", "Sigma"),
    ("Upsilon", "Upsilon"),
    ("Phi", "Phi"),
    ("Psi", "Psi"),
    ("Omega", "Omega"),
    // Sums and the like
    ("sum", "sum"),
    ("prod", "product"),
    ("coprod", "product.co"),
    ("int", "integral"),
    ("iint", "integral.double"),
    ("iiint", "integral.triple"),
    ("oint", "integral.cont"),
    ("bigcup", "union.big"),
    ("bigcap", "inter.big"),
    ("bigoplus", "plus.o.big"),
    ("bigotimes", "times.o.big"),
    ("bigvee", "or.big"),
    ("bigwedge", "and.big"),
    // Relations
    ("leq", "<="),
    ("le", "<="),
    ("geq", ">="),
    ("ge", ">="),
    ("leqslant", "lt.eq.slant"),
    ("geqslant", "gt.eq.slant"),
    ("neq", "!="),
    ("ne", "!="),
    ("ll", "<<"),
    ("gg", ">>"),
    ("lt", "<"),
    ("gt", ">"),
    ("approx", "approx"),
    ("sim", "tilde.op"),
    ("simeq", "tilde.eq"),
    ("cong", "tilde.equiv"),
    ("equiv", "equiv"),
    ("propto", "prop"),
    ("coloneqq", ":="),
    ("in", "in"),
    ("notin", "in.not"),
    ("ni", "in.rev"),
    ("subset", "subset"),
    ("subseteq", "subset.eq"),
    ("supset", "supset"),
    ("supseteq", "supset.eq"),
    ("mid", "divides"),
    ("parallel", "parallel"),
    ("perp", "perp"),
    ("models", "models"),
    ("vdash", "tack.r"),
    ("prec", "prec"),
    ("succ", "succ"),
    // Operations
    ("pm", "plus.minus"),
    ("mp", "minus.plus"),
    ("times", "times"),
    ("div", "div"),
    ("cdot", "dot.op"),
    ("ast", "ast.op"),
    ("star", "star.op"),
    ("circ", "compose"),
    ("bullet", "bullet.op"),
    ("oplus", "plus.o"),
    ("ominus", "minus.o"),
    ("otimes", "times.o"),
    ("odot", "dot.o"),
    ("cup", "union"),
    ("cap", "inter"),
    ("setminus", "without"),
    ("land", "and"),
    ("wedge", "and"),
    ("lor", "or"),
    ("vee", "or"),
    ("neg", "not"),
    ("lnot", "not"),
    // Arrows
    ("to", "->"),
    ("rightarrow", "->"),
    ("leftarrow", "<-"),
    ("gets", "<-"),
    ("leftrightarrow", "<->"),
    ("Rightarrow", "=>"),
    ("implies", "==>"),
    ("Leftarrow", "arrow.l.double"),
    ("Leftrightarrow", "<=>"),
    ("iff", "<==>"),
    ("mapsto", "|->"),
    ("longrightarrow", "-->"),
    ("longleftarrow", "<--"),
    ("uparrow", "arrow.t"),
    ("downarrow", "arrow.b"),
    ("rightharpoonup", "harpoon.rt"),
    ("rightleftharpoons", "harpoons.rtlb"),
    // Others
    ("infty", "infinity"),
    ("partial", "partial"),
    ("nabla", "nabla"),
    ("forall", "forall"),
    ("exists", "exists"),
    ("nexists", "exists.not"),
    ("emptyset", "emptyset"),
    ("varnothing", "emptyset"),
    ("ell", "ell"),
    ("hbar", "planck"),
    ("Re", "Re"),
    ("Im", "Im"),
    ("aleph", "aleph"),
    ("angle", "angle"),
    ("top", "top"),
    ("bot", "bot"),
    ("therefore", "therefore"),
    ("because", "because"),
    ("dagger", "dagger"),
    ("prime", "prime"),
    ("ldots", "dots"),
    ("dots", "dots"),
    ("cdots", "dots.c"),
    ("vdots", "dots.v"),
    ("ddots", "dots.down"),
    ("checkmark", "checkmark"),
    ("differentialD", "dif"),
    // Spaces
    ("quad", "quad"),
    ("qquad", "wide"),
    ("thinspace", "thin"),
    // Named functions
    ("sin", "sin"),
    ("cos", "cos"),
    ("tan", "tan"),
    ("cot", "cot"),
    ("sec", "sec"),
    ("csc", "csc"),
    ("arcsin", "arcsin"),
    ("arccos", "arccos"),
    ("arctan", "arctan"),
    ("sinh", "sinh"),
    ("cosh", "cosh"),
    ("tanh", "tanh"),
    ("coth", "coth"),
    ("log", "log"),
    ("ln", "ln"),
    ("lg", "lg"),
    ("exp", "exp"),
    ("max", "max"),
    ("min", "min"),
    ("sup", "sup"),
    ("inf", "inf"),
    ("lim", "lim"),
    ("limsup", "limsup"),
    ("liminf", "liminf"),
    ("det", "det"),
    ("dim", "dim"),
    ("ker", "ker"),
    ("gcd", "gcd"),
    ("arg", "arg"),
    ("deg", "deg"),
    ("hom", "hom"),
    ("Pr", "Pr"),
    // Brackets
    ("langle", "chevron.l"),
    ("rangle", "chevron.r"),
    ("lfloor", "floor.l"),
    ("rfloor", "floor.r"),
    ("lceil", "ceil.l"),
    ("rceil", "ceil.r"),
    ("vert", "bar.v"),
    ("lvert", "bar.v"),
    ("rvert", "bar.v"),
    ("Vert", "bar.v.double"),
    ("lVert", "bar.v.double"),
    ("rVert", "bar.v.double"),
    ("lbrace", "brace.l"),
    ("rbrace", "brace.r"),
    ("lbrack", "bracket.l"),
    ("rbrack", "bracket.r"),
];

/// Other Typst names for the same symbols, only for the way back.
const TYPST_ALIASES: &[(&str, &str)] = &[
    ("oo", "\\infty"),
    ("arrow.r", "\\rightarrow"),
    ("arrow.l", "\\leftarrow"),
    ("arrow", "\\rightarrow"),
    ("arrow.r.double", "\\Rightarrow"),
    ("arrow.l.r", "\\leftrightarrow"),
    ("lt.eq", "\\leq"),
    ("gt.eq", "\\geq"),
    ("eq.not", "\\neq"),
    ("lt", "<"),
    ("gt", ">"),
    ("eq", "="),
    ("plus", "+"),
    ("minus", "-"),
    ("dot", "\\cdot"),
    ("dot.c", "\\cdot"),
    ("dots.h", "\\ldots"),
    ("dots.h.c", "\\cdots"),
    ("...", "\\ldots"),
    ("-", "-"),
    ("*", "*"),
    ("tilde", "\\sim"),
    ("tilde.basic", "\\sim"),
    ("nothing", "\\emptyset"),
    ("union.sq", "\\sqcup"),
    ("degree", "^\\circ"),
    ("bar.v", "\\vert"),
    ("paren.l", "("),
    ("paren.r", ")"),
    ("med", "\\:"),
    ("thick", "\\;"),
    ("space", "\\ "),
    ("square.stroked", "\\placeholder{}"),
    ("asymp", "\\asymp"),
    ("RR", "\\mathbb{R}"),
    ("NN", "\\mathbb{N}"),
    ("ZZ", "\\mathbb{Z}"),
    ("QQ", "\\mathbb{Q}"),
    ("CC", "\\mathbb{C}"),
    ("EE", "\\mathbb{E}"),
    ("PP", "\\mathbb{P}"),
];

/// Commands with one argument that are one function in Typst.
const FUNCTIONS: &[(&str, &str)] = &[
    ("hat", "hat"),
    ("widehat", "hat"),
    ("bar", "macron"),
    ("overline", "overline"),
    ("underline", "underline"),
    ("vec", "arrow"),
    ("overrightarrow", "arrow"),
    ("tilde", "tilde"),
    ("widetilde", "tilde"),
    ("dot", "dot"),
    ("ddot", "dot.double"),
    ("check", "caron"),
    ("breve", "breve"),
    ("acute", "acute"),
    ("grave", "grave"),
    ("mathring", "circle"),
    ("boldsymbol", "bold"),
    ("bm", "bold"),
    ("mathbb", "bb"),
    ("mathcal", "cal"),
    ("mathfrak", "frak"),
    ("mathsf", "sans"),
    ("mathtt", "mono"),
    ("mathit", "italic"),
    ("mathscr", "scr"),
    ("cancel", "cancel"),
    ("overbrace", "overbrace"),
    ("underbrace", "underbrace"),
];

/// Commands that only say how something should look, which Typst decides.
const IGNORED: &[&str] = &[
    "displaystyle",
    "textstyle",
    "scriptstyle",
    "limits",
    "nolimits",
    "nonumber",
    "notag",
    "hline",
    "big",
    "Big",
    "bigg",
    "Bigg",
    "bigl",
    "Bigl",
    "biggl",
    "Biggl",
    "bigr",
    "Bigr",
    "biggr",
    "Biggr",
    "bigm",
    "Bigm",
    "centering",
    "mathstrut",
    "strut",
    "allowbreak",
];

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    /// Finished Typst math, set apart from its neighbours.
    Atom(String),
    /// Goes right after what comes before: `_1`, `^(a b)`, `'`.
    Script(String),
    Open(char),
    Close(char),
    /// `,` `;` `:` — they separate arguments inside a function call.
    Punct(char),
    Align,
    Newline,
}

/// What ends the part being read.
#[derive(Clone, Copy, PartialEq)]
enum Stop {
    End,
    Brace,
    Bracket,
    Right,
    Env,
}

struct Reader {
    chars: Vec<char>,
    at: usize,
    depth: usize,
    unknown: Vec<String>,
}

/// Reads a LaTeX equation, with or without the `$` or `equation` around it.
pub fn to_typst(latex: &str) -> Result<Converted, String> {
    if latex.chars().count() > MAX_LENGTH {
        return Err("This is too long for one equation.".into());
    }
    let mut r = Reader {
        chars: latex.chars().collect(),
        at: 0,
        depth: 0,
        unknown: vec![],
    };
    let toks = r.read(Stop::End)?;
    Ok(Converted {
        math: render(&toks, false),
        unknown: r.unknown,
    })
}

impl Reader {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.at).copied()
    }

    fn skip_space(&mut self) {
        while let Some(c) = self.peek() {
            if c == '%' {
                while self.peek().is_some_and(|c| c != '\n') {
                    self.at += 1;
                }
            } else if c.is_whitespace() {
                self.at += 1;
            } else {
                break;
            }
        }
    }

    fn read(&mut self, stop: Stop) -> Result<Vec<Tok>, String> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err("This equation is nested too deeply.".into());
        }
        let mut out = vec![];
        let mut brackets = 0;
        loop {
            self.skip_space();
            let Some(c) = self.peek() else {
                match stop {
                    Stop::Brace => return Err("A { is opened but not closed.".into()),
                    Stop::Right => return Err("There is a \\left without a \\right.".into()),
                    Stop::Env => return Err("There is a \\begin without an \\end.".into()),
                    _ => break,
                }
            };
            self.at += 1;
            match c {
                '}' if stop == Stop::Brace => break,
                '}' => return Err("There is a } without a {.".into()),
                ']' if stop == Stop::Bracket && brackets == 0 => break,
                '{' => out.extend(self.read(Stop::Brace)?),
                '\\' => {
                    let name = self.command_name();
                    match name.as_str() {
                        "right" if stop == Stop::Right => break,
                        "right" => return Err("There is a \\right without a \\left.".into()),
                        "end" if stop == Stop::Env => {
                            self.raw_arg();
                            break;
                        }
                        "end" => return Err("There is an \\end without a \\begin.".into()),
                        _ => self.command(&name, &mut out)?,
                    }
                }
                '^' | '_' => {
                    let script = self.script(c)?;
                    push_script(&mut out, script);
                }
                '\'' => push_script(&mut out, "'".into()),
                '0'..='9' => {
                    self.at -= 1;
                    out.push(Tok::Atom(self.number()));
                }
                '(' | '[' => {
                    brackets += usize::from(c == '[');
                    out.push(Tok::Open(c));
                }
                ')' | ']' => {
                    brackets = brackets.saturating_sub(usize::from(c == ']'));
                    out.push(Tok::Close(c));
                }
                ',' | ';' | ':' => out.push(Tok::Punct(c)),
                '&' => out.push(Tok::Align),
                '$' => {}
                '~' => out.push(Tok::Atom("space".into())),
                '/' | '"' | '#' | '@' | '`' => out.push(Tok::Atom(format!("\\{c}"))),
                c => out.push(Tok::Atom(c.to_string())),
            }
        }
        self.depth -= 1;
        Ok(out)
    }

    /// The name after a backslash: letters, or one other character.
    fn command_name(&mut self) -> String {
        let start = self.at;
        while self.peek().is_some_and(|c| c.is_ascii_alphabetic()) {
            self.at += 1;
        }
        if self.at == start && self.at < self.chars.len() {
            self.at += 1;
        }
        self.chars[start..self.at].iter().collect()
    }

    fn number(&mut self) -> String {
        let start = self.at;
        while let Some(c) = self.peek() {
            let point = c == '.'
                && self
                    .chars
                    .get(self.at + 1)
                    .is_some_and(|c| c.is_ascii_digit());
            if !c.is_ascii_digit() && !point {
                break;
            }
            self.at += 1;
        }
        self.chars[start..self.at].iter().collect()
    }

    /// The argument of a command or script: a group, a command or one
    /// character.
    fn arg(&mut self) -> Result<Vec<Tok>, String> {
        self.skip_space();
        let Some(c) = self.peek() else {
            return Ok(vec![]);
        };
        match c {
            // Nothing there: the group around it ends.
            '}' | '&' => Ok(vec![]),
            '{' => {
                self.at += 1;
                self.read(Stop::Brace)
            }
            '\\' => {
                self.at += 1;
                let name = self.command_name();
                if matches!(name.as_str(), "right" | "end") {
                    return Err(format!("Something is missing before \\{name}."));
                }
                self.depth += 1;
                if self.depth > MAX_DEPTH {
                    return Err("This equation is nested too deeply.".into());
                }
                let mut out = vec![];
                self.command(&name, &mut out)?;
                self.depth -= 1;
                Ok(out)
            }
            c => {
                self.at += 1;
                Ok(vec![match c {
                    '(' | '[' => Tok::Open(c),
                    ')' | ']' => Tok::Close(c),
                    ',' | ';' | ':' => Tok::Punct(c),
                    '/' | '"' | '#' | '$' | '@' | '`' => Tok::Atom(format!("\\{c}")),
                    c => Tok::Atom(c.to_string()),
                }])
            }
        }
    }

    fn arg_code(&mut self) -> Result<String, String> {
        let toks = self.arg()?;
        Ok(argument(&toks))
    }

    /// `[...]` after a command, if there is one.
    fn optional(&mut self) -> Result<Option<Vec<Tok>>, String> {
        self.skip_space();
        if self.peek() != Some('[') {
            return Ok(None);
        }
        self.at += 1;
        self.read(Stop::Bracket).map(Some)
    }

    /// The characters of `{...}`, as they are.
    fn raw_arg(&mut self) -> String {
        self.skip_space();
        if self.peek() != Some('{') {
            return String::new();
        }
        self.at += 1;
        let start = self.at;
        let mut depth = 1;
        while let Some(c) = self.peek() {
            match c {
                '\\' => self.at += 1,
                '{' => depth += 1,
                '}' => depth -= 1,
                _ => {}
            }
            if depth == 0 {
                break;
            }
            self.at += 1;
        }
        let end = self.at.min(self.chars.len());
        self.at = (end + 1).min(self.chars.len());
        self.chars[start..end].iter().collect()
    }

    fn script(&mut self, sign: char) -> Result<String, String> {
        let toks = self.arg()?;
        let code = render(&toks, false);
        let simple =
            matches!(toks.as_slice(), [Tok::Atom(_)]) && code.chars().all(|c| c.is_alphanumeric());
        Ok(if code.is_empty() {
            format!("{sign}\"\"")
        } else if simple {
            format!("{sign}{code}")
        } else {
            format!("{sign}({code})")
        })
    }

    fn command(&mut self, name: &str, out: &mut Vec<Tok>) -> Result<(), String> {
        let atom = |out: &mut Vec<Tok>, s: &str| out.push(Tok::Atom(s.to_string()));
        if let Some((_, typst)) = SYMBOLS.iter().find(|(l, _)| *l == name) {
            atom(out, typst);
            return Ok(());
        }
        if IGNORED.contains(&name) {
            return Ok(());
        }
        if let Some((_, f)) = FUNCTIONS.iter().find(|(l, _)| *l == name) {
            let body = self.arg_code()?;
            let mut code = format!("{f}({body}");
            // \underbrace{x}_{text}: the note under it.
            let sign = match name {
                "underbrace" => Some('_'),
                "overbrace" => Some('^'),
                _ => None,
            };
            self.skip_space();
            if sign.is_some() && self.peek() == sign {
                self.at += 1;
                code.push_str(&format!(", {}", self.arg_code()?));
            }
            code.push(')');
            out.push(Tok::Atom(code));
            return Ok(());
        }
        match name {
            "," => atom(out, "thin"),
            ":" | ">" => atom(out, "med"),
            ";" => atom(out, "thick"),
            "!" => atom(out, "#h(-0.167em)"),
            " " | "\n" | "space" => atom(out, "space"),
            "\\" | "cr" | "newline" => {
                if self.peek() == Some('*') {
                    self.at += 1;
                }
                // \\[2pt]: extra space, only when the bracket follows at once.
                if self.peek() == Some('[') {
                    self.optional()?;
                }
                out.push(Tok::Newline);
            }
            "{" => out.push(Tok::Open('{')),
            "}" => out.push(Tok::Close('}')),
            "|" => atom(out, "bar.v.double"),
            // \( \) \[ \]: around the equation.
            "(" | ")" | "[" | "]" | "" => {}
            "%" => atom(out, "%"),
            "$" | "#" | "&" | "_" => out.push(Tok::Atom(format!("\\{name}"))),
            "placeholder" => {
                self.optional()?;
                self.raw_arg();
                atom(out, "square.stroked");
            }
            "exponentialE" => atom(out, "upright(e)"),
            "imaginaryI" => atom(out, "upright(i)"),
            "imaginaryJ" => atom(out, "upright(j)"),
            "frac" | "dfrac" | "cfrac" | "tfrac" | "sfrac" | "nicefrac" => {
                let (a, b) = (self.arg_code()?, self.arg_code()?);
                let code = format!("frac({a}, {b})");
                out.push(Tok::Atom(if name == "tfrac" {
                    format!("inline({code})")
                } else {
                    code
                }));
            }
            "binom" | "dbinom" | "tbinom" => {
                let (a, b) = (self.arg_code()?, self.arg_code()?);
                out.push(Tok::Atom(format!("binom({a}, {b})")));
            }
            "sqrt" => {
                let index = self.optional()?;
                let body = self.arg_code()?;
                out.push(Tok::Atom(match index {
                    Some(n) if !n.is_empty() => format!("root({}, {body})", argument(&n)),
                    _ => format!("sqrt({body})"),
                }));
            }
            "overset" | "stackrel" | "underset" => {
                let over = self.arg()?;
                let base = self.arg_code()?;
                let sign = if name == "underset" { '_' } else { '^' };
                out.push(Tok::Atom(format!("limits({base})")));
                out.push(Tok::Script(format!("{sign}({})", render(&over, false))));
            }
            "xrightarrow" | "xleftarrow" => {
                let under = self.optional()?;
                let over = self.arg()?;
                let arrow = if name == "xrightarrow" { "-->" } else { "<--" };
                out.push(Tok::Atom(format!("limits({arrow})")));
                if let Some(u) = under {
                    out.push(Tok::Script(format!("_({})", render(&u, false))));
                }
                out.push(Tok::Script(format!("^({})", render(&over, false))));
            }
            "mathbf" | "textbf" => {
                let body = self.arg_code()?;
                out.push(Tok::Atom(format!("upright(bold({body}))")));
            }
            "text" | "textrm" | "textnormal" | "textit" | "textsf" | "mbox" | "hbox" => {
                let raw = self.raw_arg();
                self.text(&raw, out)?;
            }
            "mathrm" | "operatorname" | "mathop" => {
                let star = self.peek() == Some('*');
                self.at += usize::from(star);
                self.skip_space();
                let before = self.at;
                let raw = plain_name(&self.raw_arg());
                match raw {
                    Some(w) if name == "operatorname" => out.push(Tok::Atom(if star {
                        format!("op({}, limits: #true)", quoted(&w))
                    } else {
                        format!("op({})", quoted(&w))
                    })),
                    Some(w) if w.chars().count() > 1 => out.push(Tok::Atom(quoted(&w))),
                    _ => {
                        self.at = before;
                        let body = self.arg_code()?;
                        let f = if name == "mathop" {
                            "limits"
                        } else {
                            "upright"
                        };
                        out.push(Tok::Atom(format!("{f}({body})")));
                    }
                }
            }
            "mathbin" | "mathrel" | "mathord" | "mathopen" | "mathclose" | "mathpunct"
            | "mathinner" | "substack" | "boxed" | "ensuremath" => {
                out.extend(self.arg()?);
            }
            // References and numbers are set in the dialog, not here.
            "label" | "tag" | "ref" | "eqref" | "color" | "vspace" | "hspace" => {
                if self.peek() == Some('*') {
                    self.at += 1;
                }
                self.raw_arg();
            }
            "phantom" | "vphantom" | "hphantom" => {
                self.arg()?;
            }
            "not" => {
                let what = self.arg_code()?;
                atom(
                    out,
                    match what.as_str() {
                        "=" => "!=",
                        "in" => "in.not",
                        "subset" => "subset.not",
                        "subset.eq" => "subset.eq.not",
                        "equiv" => "equiv.not",
                        "exists" => "exists.not",
                        "tilde.op" => "tilde.not",
                        "approx" => "approx.not",
                        "divides" => "divides.not",
                        "parallel" => "parallel.not",
                        "<" => "lt.not",
                        ">" => "gt.not",
                        _ => {
                            out.push(Tok::Atom(format!("cancel({what})")));
                            return Ok(());
                        }
                    },
                );
            }
            "left" => self.left_right(out)?,
            "middle" => {
                let d = self.delimiter()?;
                if let Some(d) = d {
                    out.push(Tok::Atom(format!("mid({})", named(d))));
                }
            }
            "begin" => self.environment(out)?,
            _ => {
                let shown = format!("\\{name}");
                if !self.unknown.contains(&shown) {
                    self.unknown.push(shown);
                }
                if name.chars().all(|c| c.is_ascii_alphabetic()) {
                    out.push(Tok::Atom(quoted(name)));
                }
            }
        }
        Ok(())
    }

    /// Words in an equation, which may have equations in them again.
    fn text(&mut self, raw: &str, out: &mut Vec<Tok>) -> Result<(), String> {
        for (i, part) in raw.split('$').enumerate() {
            if part.is_empty() {
                continue;
            }
            if i % 2 == 1 {
                let mut inner = Reader {
                    chars: part.chars().collect(),
                    at: 0,
                    depth: self.depth,
                    unknown: vec![],
                };
                out.extend(inner.read(Stop::End)?);
                self.unknown.append(&mut inner.unknown);
            } else {
                let words = part
                    .replace("\\ ", " ")
                    .replace(['~', '\n'], " ")
                    .replace(['\\', '{', '}'], "");
                out.push(Tok::Atom(quoted(&words)));
            }
        }
        Ok(())
    }

    /// A bracket after `\left`, `\right` or `\middle`; None for `.`.
    fn delimiter(&mut self) -> Result<Option<Delim>, String> {
        self.skip_space();
        let Some(c) = self.peek() else {
            return Err("A bracket is missing at the end.".into());
        };
        self.at += 1;
        Ok(Some(match c {
            '.' => return Ok(None),
            '(' | '[' => Delim::Open(c),
            ')' | ']' => Delim::Close(c),
            '|' => Delim::Named("bar.v"),
            '/' => Delim::Named("\\/"),
            '<' => Delim::Named("chevron.l"),
            '>' => Delim::Named("chevron.r"),
            '\\' => match self.command_name().as_str() {
                "{" | "lbrace" => Delim::Open('{'),
                "}" | "rbrace" => Delim::Close('}'),
                "|" => Delim::Named("bar.v.double"),
                name => match SYMBOLS.iter().find(|(l, _)| *l == name) {
                    Some((_, t)) => Delim::Named(t),
                    None => return Err(format!("\\{name} is not a bracket.")),
                },
            },
            c => return Err(format!("{c} is not a bracket.")),
        }))
    }

    fn left_right(&mut self, out: &mut Vec<Tok>) -> Result<(), String> {
        let left = self.delimiter()?;
        let body = self.read(Stop::Right)?;
        let right = self.delimiter()?;
        match (left, right) {
            // Typst makes a matching pair grow by itself.
            (Some(Delim::Open(a)), Some(Delim::Close(b))) if closing(a) == b => {
                out.push(Tok::Atom(format!("{a}{}{b}", render(&body, false))));
            }
            (Some(Delim::Named(a)), Some(Delim::Named(b)))
                if pair_function(a, b).is_some() && !body.is_empty() =>
            {
                let f = pair_function(a, b).unwrap_or_default();
                out.push(Tok::Atom(format!("{f}({})", argument(&body))));
            }
            (a, b) => {
                let parts = [
                    a.map(named).unwrap_or_default().to_string(),
                    render(&body, true),
                    b.map(named).unwrap_or_default().to_string(),
                ];
                let parts: Vec<_> = parts.into_iter().filter(|p| !p.is_empty()).collect();
                out.push(Tok::Atom(format!("lr({})", parts.join(" "))));
            }
        }
        Ok(())
    }

    fn environment(&mut self, out: &mut Vec<Tok>) -> Result<(), String> {
        let name = self.raw_arg();
        let kind = name.trim().trim_end_matches('*');
        if matches!(kind, "array" | "alignat" | "alignedat") {
            self.optional()?;
            self.raw_arg();
        }
        let toks = self.read(Stop::Env)?;
        let mut rows: Vec<&[Tok]> = toks.split(|t| *t == Tok::Newline).collect();
        if rows.last().is_some_and(|r| r.is_empty()) {
            rows.pop();
        }
        let delim = match kind {
            "matrix" | "smallmatrix" | "array" => "delim: #none, ",
            "pmatrix" => "",
            "bmatrix" => "delim: \"[\", ",
            "Bmatrix" => "delim: \"{\", ",
            "vmatrix" => "delim: \"|\", ",
            "Vmatrix" => "delim: \"||\", ",
            "cases" | "dcases" | "rcases" => {
                let rows: Vec<String> = rows.iter().map(|r| argument(r)).collect();
                let reverse = if kind == "rcases" {
                    "reverse: #true, "
                } else {
                    ""
                };
                out.push(Tok::Atom(format!("cases({reverse}{})", rows.join(", "))));
                return Ok(());
            }
            // align, gather, split, equation ...: lines, lined up at &.
            _ => {
                for (i, row) in rows.iter().enumerate() {
                    if i > 0 {
                        out.push(Tok::Newline);
                    }
                    out.extend(row.iter().cloned());
                }
                return Ok(());
            }
        };
        let rows: Vec<String> = rows
            .iter()
            .map(|r| {
                r.split(|t| *t == Tok::Align)
                    .map(argument)
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .collect();
        out.push(Tok::Atom(format!("mat({delim}{})", rows.join("; "))));
        Ok(())
    }
}

#[derive(Clone, Copy)]
enum Delim {
    Open(char),
    Close(char),
    Named(&'static str),
}

fn named(d: Delim) -> &'static str {
    match d {
        Delim::Open(c) | Delim::Close(c) => bracket_name(c),
        Delim::Named(n) => n,
    }
}

fn bracket_name(c: char) -> &'static str {
    match c {
        '(' => "paren.l",
        ')' => "paren.r",
        '[' => "bracket.l",
        ']' => "bracket.r",
        '{' => "brace.l",
        _ => "brace.r",
    }
}

fn closing(open: char) -> char {
    match open {
        '(' => ')',
        '[' => ']',
        _ => '}',
    }
}

fn pair_function(a: &str, b: &str) -> Option<&'static str> {
    match (a, b) {
        ("bar.v", "bar.v") => Some("abs"),
        ("bar.v.double", "bar.v.double") => Some("norm"),
        ("floor.l", "floor.r") => Some("floor"),
        ("ceil.l", "ceil.r") => Some("ceil"),
        _ => None,
    }
}

/// Puts a script on what comes before; at the start of a part, on nothing.
fn push_script(out: &mut Vec<Tok>, script: String) {
    if !matches!(
        out.last(),
        Some(Tok::Atom(_) | Tok::Script(_) | Tok::Close(_))
    ) {
        out.push(Tok::Atom("\"\"".into()));
    }
    out.push(Tok::Script(script));
}

/// The words of `\mathrm{...}` if there is nothing but words in it.
fn plain_name(raw: &str) -> Option<String> {
    let w = raw
        .replace("\\,", " ")
        .replace("\\ ", " ")
        .replace("\\!", "");
    let w = w.trim();
    (!w.is_empty()
        && w.chars()
            .all(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '.')))
    .then(|| w.to_string())
}

fn quoted(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

/// An argument of a Typst function; never empty.
fn argument(toks: &[Tok]) -> String {
    let s = render(toks, true);
    if s.is_empty() { "\"\"".into() } else { s }
}

/// Typst code for the tokens. In an argument (`in_call`) commas and colons
/// outside brackets are escaped, or they would separate arguments.
fn render(toks: &[Tok], in_call: bool) -> String {
    // Brackets without a partner are written by name, so they can't pair up
    // with something else or end a function call.
    let mut paired = vec![false; toks.len()];
    let mut open: Vec<(usize, char)> = vec![];
    for (i, t) in toks.iter().enumerate() {
        match t {
            Tok::Open(c) => open.push((i, *c)),
            Tok::Close(c) if open.last().is_some_and(|(_, o)| closing(*o) == *c) => {
                if let Some((o, _)) = open.pop() {
                    paired[o] = true;
                    paired[i] = true;
                }
            }
            _ => {}
        }
    }
    let mut out = String::new();
    let mut depth = 0;
    // No space before the next piece.
    let mut glue = true;
    for (i, t) in toks.iter().enumerate() {
        let piece = match t {
            Tok::Script(s) => {
                out.push_str(s);
                glue = false;
                continue;
            }
            Tok::Close(c) if paired[i] => {
                depth -= 1;
                out.push(*c);
                glue = false;
                continue;
            }
            Tok::Punct(c) => {
                if in_call && depth == 0 {
                    out.push('\\');
                }
                out.push(*c);
                glue = false;
                continue;
            }
            Tok::Atom(s) => s.as_str(),
            Tok::Open(c) if paired[i] => {
                depth += 1;
                if !glue {
                    out.push(' ');
                }
                out.push(*c);
                glue = true;
                continue;
            }
            Tok::Open(c) | Tok::Close(c) => bracket_name(*c),
            Tok::Align => "&",
            Tok::Newline => "\\",
        };
        if !glue {
            out.push(' ');
        }
        out.push_str(piece);
        // A sign at the start belongs to what follows: (-1), not (- 1).
        glue = piece == "-"
            && glue
            && !matches!(toks.get(i + 1), Some(Tok::Atom(a)) if a.starts_with(['-', '>']));
    }
    let out = out.trim();
    // A line break at the very end would escape what comes after it.
    out.strip_suffix(" \\").unwrap_or(out).to_string()
}

// ---- Typst math to LaTeX, for the visual editor ----

/// The equation as LaTeX, or None if it has something the visual editor
/// can't show; it is then edited as code.
pub fn from_typst(math: &str) -> Option<String> {
    if math.chars().count() > MAX_LENGTH {
        return None;
    }
    // Nesting is limited, as the tree is walked recursively.
    let mut depth = 0usize;
    for c in math.chars() {
        match c {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth = depth.saturating_sub(1),
            _ => {}
        }
        if depth > MAX_DEPTH {
            return None;
        }
    }
    let root = parse_math(math);
    if !root.errors_and_warnings().0.is_empty() {
        return None;
    }
    let math = root.cast::<ast::Math>()?;
    let aligned = math
        .exprs()
        .any(|e| matches!(e, Expr::MathAlignPoint(_) | Expr::Linebreak(_)));
    let body = sequence(math)?;
    Some(if aligned {
        format!("\\begin{{aligned}}{body}\\end{{aligned}}")
    } else {
        body
    })
}

fn sequence(math: ast::Math) -> Option<String> {
    let exprs: Vec<Expr> = math.exprs().collect();
    // A grouped part like (a b) in a_(a b) comes without its brackets.
    let inner = if math.was_deparenthesized() && exprs.len() >= 2 {
        &exprs[1..exprs.len() - 1]
    } else {
        &exprs[..]
    };
    all(inner)
}

fn all(exprs: &[Expr]) -> Option<String> {
    let mut out = String::new();
    for e in exprs {
        join(&mut out, &latex(*e)?);
    }
    Some(out)
}

/// Appends with a space only where the last command would run into it.
fn join(out: &mut String, next: &str) {
    let command = out
        .rsplit_once('\\')
        .is_some_and(|(_, w)| !w.is_empty() && w.chars().all(|c| c.is_ascii_alphabetic()));
    if command && next.starts_with(|c: char| c.is_ascii_alphabetic()) {
        out.push(' ');
    }
    out.push_str(next);
}

fn symbol(name: &str) -> Option<String> {
    if let Some((l, _)) = SYMBOLS.iter().find(|(_, t)| *t == name) {
        // "<" and ">" are themselves.
        return Some(if matches!(name, "<" | ">") {
            name.to_string()
        } else {
            format!("\\{l}")
        });
    }
    TYPST_ALIASES
        .iter()
        .find(|(t, _)| *t == name)
        .map(|(_, l)| l.to_string())
}

fn character(c: char) -> String {
    match c {
        '{' | '}' | '$' | '#' | '%' | '&' | '_' => format!("\\{c}"),
        '\\' => "\\backslash ".into(),
        c => c.to_string(),
    }
}

fn source(e: Expr) -> String {
    e.to_untyped().full_text().to_string()
}

fn latex(e: Expr) -> Option<String> {
    Some(match e {
        Expr::Space(_) => String::new(),
        Expr::Math(m) => sequence(m)?,
        Expr::MathText(t) => match t.get() {
            MathTextKind::Number(n) => n.to_string(),
            MathTextKind::Grapheme(g) => g.chars().map(character).collect(),
        },
        Expr::MathIdent(i) => symbol(i.as_str())?,
        Expr::MathFieldAccess(_) => symbol(&source(e))?,
        Expr::MathShorthand(_) => symbol(&source(e))?,
        Expr::MathAlignPoint(_) => "&".into(),
        Expr::Linebreak(_) => "\\\\".into(),
        Expr::Escape(c) => character(c.get()),
        Expr::Str(s) => words(&s.get()),
        Expr::MathDelimited(d) => {
            let exprs: Vec<Expr> = d.body().exprs().collect();
            let (open, close) = (latex(d.open())?, latex(d.close())?);
            let inner = all(&exprs)?;
            let mut out = format!("\\left{open}");
            join(&mut out, &inner);
            out.push_str("\\right");
            out.push_str(&close);
            out
        }
        Expr::MathAttach(a) => attach(a)?,
        Expr::MathPrimes(p) => "'".repeat(p.count()),
        Expr::MathFrac(f) => format!("\\frac{{{}}}{{{}}}", latex(f.num())?, latex(f.denom())?),
        Expr::MathRoot(r) => match r.index() {
            Some(n) => format!("\\sqrt[{n}]{{{}}}", latex(r.radicand())?),
            None => format!("\\sqrt{{{}}}", latex(r.radicand())?),
        },
        Expr::MathCall(c) => call(c)?,
        // The narrow space back that `to_typst` writes.
        Expr::FuncCall(_) if source(e) == "h(-0.167em)" => "\\!".into(),
        _ => return None,
    })
}

fn words(s: &str) -> String {
    let safe: String = s
        .chars()
        .map(|c| match c {
            '{' | '}' | '$' | '#' | '%' | '&' | '_' => format!("\\{c}"),
            '\\' => String::new(),
            c => c.to_string(),
        })
        .collect();
    if safe.is_empty() {
        "{}".into()
    } else {
        format!("\\text{{{safe}}}")
    }
}

fn attach(a: ast::MathAttach) -> Option<String> {
    let (top, bottom) = (a.top(), a.bottom());
    if let Expr::MathCall(c) = a.base()
        && source_of(c.callee()) == "limits"
        && a.primes().is_none()
    {
        let mut out = only_argument(c)?;
        if let Some(b) = bottom {
            out = format!("\\underset{{{}}}{{{out}}}", latex(b)?);
        }
        if let Some(t) = top {
            out = format!("\\overset{{{}}}{{{out}}}", latex(t)?);
        }
        return Some(out);
    }
    let mut out = latex(a.base())?;
    if let Some(p) = a.primes() {
        out.push_str(&"'".repeat(p.count()));
    }
    if let Some(b) = bottom {
        out.push_str(&format!("_{{{}}}", latex(b)?));
    }
    if let Some(t) = top {
        let t = latex(t)?;
        out.push_str(&format!("^{{{}}}", t.trim_start_matches('^')));
    }
    Some(out)
}

fn source_of(a: ast::MathAccess) -> String {
    a.to_untyped().full_text().to_string()
}

fn only_argument(c: ast::MathCall) -> Option<String> {
    let mut args = c.args().arg_items();
    let Arg::Pos(e) = args.next()?.arg else {
        return None;
    };
    args.next().is_none().then(|| latex(e))?
}

fn call(c: ast::MathCall) -> Option<String> {
    let name = source_of(c.callee());
    // Rows of positional arguments, and the named ones.
    let mut rows: Vec<Vec<Expr>> = vec![vec![]];
    let mut options: Vec<(String, String)> = vec![];
    for item in c.args().arg_items() {
        match item.arg {
            Arg::Pos(e) => rows.last_mut()?.push(e),
            Arg::Named(n) => options.push((
                n.name().as_str().to_string(),
                source(n.expr()).trim_start_matches('#').to_string(),
            )),
            Arg::Spread(_) => return None,
        }
        if item.ends_in_semicolon {
            rows.push(vec![]);
        }
    }
    if rows.last().is_some_and(Vec::is_empty) && rows.len() > 1 {
        rows.pop();
    }
    let option = |key: &str| {
        options
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    };
    let row = |r: &[Expr], sep: &str| -> Option<String> {
        Some(
            r.iter()
                .map(|e| latex(*e))
                .collect::<Option<Vec<_>>>()?
                .join(sep),
        )
    };
    if name == "mat" {
        if options.iter().any(|(k, _)| k != "delim") {
            return None;
        }
        let env = match option("delim") {
            None | Some("\"(\"") => "pmatrix",
            Some("none") => "matrix",
            Some("\"[\"") => "bmatrix",
            Some("\"{\"") => "Bmatrix",
            Some("\"|\"") => "vmatrix",
            Some("\"||\"") => "Vmatrix",
            _ => return None,
        };
        let body: Option<Vec<String>> = rows.iter().map(|r| row(r, " & ")).collect();
        return Some(format!(
            "\\begin{{{env}}}{}\\end{{{env}}}",
            body?.join(" \\\\ ")
        ));
    }
    if rows.len() > 1 {
        return None;
    }
    let args = &rows[0];
    let codes: Vec<String> = args.iter().map(|e| latex(*e)).collect::<Option<_>>()?;
    if name == "op" {
        let [Expr::MathText(_) | Expr::Str(_) | Expr::Math(_)] = args.as_slice() else {
            return None;
        };
        let word = codes[0].strip_prefix("\\text{")?.strip_suffix('}')?;
        let star = match option("limits") {
            None | Some("false") => "",
            Some("true") => "*",
            _ => return None,
        };
        return Some(format!(
            "\\operatorname{star}{{{}}}",
            word.replace(' ', "\\,")
        ));
    }
    if !options.is_empty() {
        return None;
    }
    Some(match (name.as_str(), codes.as_slice()) {
        ("vec", _) => format!("\\begin{{pmatrix}}{}\\end{{pmatrix}}", codes.join(" \\\\ ")),
        ("cases", _) => format!("\\begin{{cases}}{}\\end{{cases}}", codes.join(" \\\\ ")),
        ("frac", [a, b]) => format!("\\frac{{{a}}}{{{b}}}"),
        ("binom", [a, b]) => format!("\\binom{{{a}}}{{{b}}}"),
        ("sqrt", [a]) => format!("\\sqrt{{{a}}}"),
        ("root", [n, a]) => format!("\\sqrt[{n}]{{{a}}}"),
        ("abs", [a]) => format!("\\left|{a}\\right|"),
        ("norm", [a]) => format!("\\left\\Vert {a}\\right\\Vert "),
        ("floor", [a]) => format!("\\left\\lfloor {a}\\right\\rfloor "),
        ("ceil", [a]) => format!("\\left\\lceil {a}\\right\\rceil "),
        ("inline", [a]) if a.starts_with("\\frac") => a.replacen("\\frac", "\\tfrac", 1),
        ("upright", [a]) if a.starts_with("\\boldsymbol{") => {
            a.replacen("\\boldsymbol", "\\mathbf", 1)
        }
        ("upright", [a]) => format!("\\mathrm{{{a}}}"),
        ("overbrace", [a, b]) => format!("\\overbrace{{{a}}}^{{{b}}}"),
        ("underbrace", [a, b]) => format!("\\underbrace{{{a}}}_{{{b}}}"),
        ("mid", [a]) => format!("\\middle{a}"),
        ("lr", [_]) => one_sided(args[0])?,
        (f, [a]) if FUNCTIONS.iter().any(|(_, t)| *t == f) => {
            let (l, _) = FUNCTIONS.iter().find(|(_, t)| *t == f)?;
            // \hat, not \widehat, is first; bold is \boldsymbol.
            format!("\\{l}{{{a}}}")
        }
        // A symbol or a named function before brackets: beta(x), sin(x).
        (f, _) => format!("{}\\left({}\\right)", symbol(f)?, codes.join(",")),
    })
}

/// `lr(...)` with brackets of its own: `\left\{ ... \right.`
fn one_sided(e: Expr) -> Option<String> {
    let exprs: Vec<Expr> = match e {
        Expr::Math(m) => m.exprs().filter(|e| !matches!(e, Expr::Space(_))).collect(),
        // lr((a + b)): the brackets grow by themselves.
        Expr::MathDelimited(_) => return latex(e),
        _ => return None,
    };
    let bracket = |e: &Expr| {
        let name = source(*e);
        let known = [
            "paren.", "bracket.", "brace.", "chevron.", "floor.", "ceil.", "bar.v",
        ];
        known
            .iter()
            .any(|k| name.starts_with(k))
            .then(|| match name.as_str() {
                "brace.l" => Some("\\{".to_string()),
                "brace.r" => Some("\\}".to_string()),
                "bracket.l" => Some("[".to_string()),
                "bracket.r" => Some("]".to_string()),
                n => symbol(n),
            })
            .flatten()
    };
    let left = exprs.first().and_then(bracket);
    let right = exprs.last().filter(|_| exprs.len() > 1).and_then(bracket);
    if left.is_none() && right.is_none() {
        return None;
    }
    let inner = &exprs[usize::from(left.is_some())..exprs.len() - usize::from(right.is_some())];
    let mut out = format!("\\left{}", left.unwrap_or_else(|| ".".into()));
    join(&mut out, &all(inner)?);
    out.push_str("\\right");
    out.push_str(&right.unwrap_or_else(|| ".".into()));
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Engine;

    fn typst(latex: &str) -> String {
        let c = to_typst(latex).unwrap_or_else(|e| panic!("{latex}: {e}"));
        assert_eq!(c.unknown, Vec::<String>::new(), "{latex}");
        c.math
    }

    #[test]
    fn latex_becomes_typst() {
        for (latex, want) in [
            ("y = \\beta_0 + \\beta_1 x", "y = beta_0 + beta_1 x"),
            ("$$\\frac{a}{b}$$", "frac(a, b)"),
            ("\\frac12 x^10", "frac(1, 2) x^1 0"),
            ("\\frac{f(a,b)}{a,b}", "frac(f (a, b), a\\, b)"),
            ("\\sqrt[3]{x+1}", "root(3, x + 1)"),
            ("\\sum_{i=1}^{n} x_i^2", "sum_(i = 1)^n x_i^2"),
            ("e^{-\\lambda t}", "e^(-lambda t)"),
            ("a/b", "a \\/ b"),
            ("0.05 \\leq p", "0.05 <= p"),
            ("[0,1)", "bracket.l 0, 1 paren.r"),
            ("\\left[0,1\\right)", "lr(bracket.l 0\\, 1 paren.r)"),
            ("\\left(\\frac{a}{b}\\right)^2", "(frac(a, b))^2"),
            ("\\left|x\\right|", "abs(x)"),
            ("\\text{if } x > 0", "\"if \" x > 0"),
            ("\\mathrm{Var}(X)", "\"Var\" (X)"),
            (
                "\\operatorname*{arg\\,max}_x",
                "op(\"arg max\", limits: #true)_x",
            ),
            ("\\hat{\\theta}'", "hat(theta)'"),
            ("\\mathbf{X}^\\top", "upright(bold(X))^top"),
            (
                "\\begin{pmatrix} 1 & 0 \\\\ 0 & 1 \\end{pmatrix}",
                "mat(1, 0; 0, 1)",
            ),
            (
                "\\begin{bmatrix} a \\\\ b \\\\ \\end{bmatrix}",
                "mat(delim: \"[\", a; b)",
            ),
            (
                "f(x)=\\begin{cases} 1 & \\text{if } x>0 \\\\ 0 & \\text{else} \\end{cases}",
                "f (x) = cases(1 & \"if \" x > 0, 0 & \"else\")",
            ),
            (
                "\\begin{align} a &= b \\label{eq:1} \\\\ &= c \\end{align}",
                "a & = b \\ & = c",
            ),
            (
                "\\underbrace{a+b}_{\\text{sum}}",
                "underbrace(a + b, \"sum\")",
            ),
            ("\\overset{d}{=}", "limits(=)^(d)"),
            ("{}^{14}C", "\"\"^14 C"),
            ("% note\nx", "x"),
        ] {
            assert_eq!(typst(latex), want, "{latex}");
        }
    }

    #[test]
    fn unknown_commands_are_kept_as_words_and_reported() {
        let c = to_typst("\\foo x + \\foo").unwrap();
        assert_eq!(c.math, "\"foo\" x + \"foo\"");
        assert_eq!(c.unknown, ["\\foo"]);
    }

    #[test]
    fn broken_latex_is_an_error_not_a_crash() {
        for bad in [
            "\\frac{a",
            "a}",
            "\\left( x",
            "x \\right)",
            "\\begin{matrix} a",
            "\\end{matrix}",
            "\\left",
            "\\left x",
            "x_\\right",
        ] {
            assert!(to_typst(bad).is_err(), "{bad}");
        }
        for odd in [
            "\\", "^", "_", "\\frac", "\\sqrt[", "x^", "\\text", "\\text{a", "'", "&", "\\\\",
        ] {
            let _ = to_typst(odd);
        }
        assert!(to_typst(&"{".repeat(5000)).is_err());
        assert!(to_typst(&"\\sqrt".repeat(3000)).is_err());
        assert_eq!(from_typst(&"(".repeat(5000)), None);
    }

    /// Everything the reader can write must be something Typst can set, in
    /// names that are not on their way out.
    #[test]
    fn every_symbol_and_function_typesets() {
        let mut engine = Engine::new(std::env::temp_dir());
        let mut check = |math: &str| {
            let source = format!("$ {} $", crate::convert::math_source(math));
            match engine.compile(&source) {
                Ok(c) => assert!(c.warnings.is_empty(), "{math}: {:?}", c.warnings),
                Err(e) => panic!("{math}: {e:?}"),
            }
        };
        for (l, _) in SYMBOLS {
            check(&typst(&format!("a \\{l} b")));
        }
        for (l, _) in FUNCTIONS {
            check(&typst(&format!("\\{l}{{x}}")));
        }
        for (t, _) in TYPST_ALIASES {
            check(&format!("a {t} b"));
        }
        for l in SAMPLES {
            check(&typst(l));
        }
        for n in [
            "=",
            "\\in",
            "\\subset",
            "\\subseteq",
            "\\equiv",
            "\\exists",
            "\\sim",
            "\\approx",
            "\\mid",
            "\\parallel",
            "<",
            ">",
            "\\to",
        ] {
            check(&typst(&format!("a \\not{n} b")));
        }
    }

    const SAMPLES: &[&str] = &[
        "h(t \\mid X) = h_0(t) \\exp\\left(\\beta_1 X_1 + \\cdots + \\beta_p X_p\\right)",
        "\\hat{\\beta} = (X^\\top X)^{-1} X^\\top y",
        "\\int_{-\\infty}^{\\infty} e^{-x^2} \\, dx = \\sqrt{\\pi}",
        "f(x) = \\frac{1}{\\sigma\\sqrt{2\\pi}} e^{-\\frac{(x-\\mu)^2}{2\\sigma^2}}",
        "\\left\\{ x \\in \\mathbb{R} : x > 0 \\right\\}",
        "\\left\\{ \\begin{array}{ll} a & b \\\\ c & d \\end{array} \\right.",
        "\\lim_{n \\to \\infty} \\left(1 + \\frac{1}{n}\\right)^n = e",
        "\\begin{vmatrix} a & b \\\\ c & d \\end{vmatrix} = ad - bc",
        "\\begin{aligned} a &= b, \\\\ c &= d; e:f \\end{aligned}",
        "P(A \\mid B) = \\frac{P(B \\mid A) P(A)}{P(B)}",
        "\\overline{X}_{n} \\xrightarrow{d} \\binom{n}{k} \\tfrac{1}{2}",
        "Y \\perp\\!\\!\\!\\perp A \\mid L",
        "\\left\\lfloor x \\right\\rfloor + \\left\\| v \\right\\| + \\left\\langle a, b \\right\\rangle",
        "[0, 1) \\cup (2, 3] \\quad 37^\\circ \\% \\#",
        "\\sqrt[n]{a, b} \\placeholder{} \\frac{\\placeholder{}}{}",
        "\\left( a \\middle| b \\right) x_{i,j} \\mathrm{d}x",
    ];

    /// LaTeX → Typst → LaTeX → Typst gives the same equation, so opening one
    /// in the visual editor changes nothing.
    #[test]
    fn there_and_back() {
        for l in SAMPLES {
            let first = to_typst(l).unwrap().math;
            let back = from_typst(&first).unwrap_or_else(|| panic!("no LaTeX for {first}"));
            assert_eq!(to_typst(&back).unwrap().math, first, "{l} → {back}");
        }
        for (l, _) in SYMBOLS {
            let first = typst(&format!("a \\{l} b"));
            let back = from_typst(&first).unwrap_or_else(|| panic!("no LaTeX for {first}"));
            assert_eq!(typst(&back), first, "{l}");
        }
    }

    #[test]
    fn equations_typed_as_typst_open_in_the_visual_editor() {
        for (math, want) in [
            (
                "y = beta_0 + beta_1 x + epsilon",
                "y=\\beta_{0}+\\beta_{1}x+\\varepsilon",
            ),
            ("(a)/(b)", "\\frac{a}{b}"),
            ("lr(( x ))", "\\left(x\\right)"),
            ("sum_(i=1)^n x_i", "\\sum_{i=1}^{n}x_{i}"),
            ("sin(x)", "\\sin\\left(x\\right)"),
            ("chi^2", "\\chi^{2}"),
            (
                "cases(1 \"if\" x > 0, 0 \"otherwise\")",
                "\\begin{cases}1\\text{if}x>0 \\\\ 0\\text{otherwise}\\end{cases}",
            ),
        ] {
            assert_eq!(from_typst(math).as_deref(), Some(want), "{math}");
        }
        // Code the visual editor has no picture of stays code.
        for math in [
            "#rect()",
            "accent(a, arrow)",
            "mat(a, b; gap: #1em)",
            "nosuchthing",
        ] {
            assert_eq!(from_typst(math), None, "{math}");
        }
    }
}
