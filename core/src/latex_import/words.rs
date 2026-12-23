//! Small pieces of LaTeX as text: splitting at commands, numbers with
//! units, chemistry, links and widths.

use super::look;
use super::text::Cur;
use super::{Marks, Out};

pub const SUPERSCRIPTS: &str = "⁰¹²³⁴⁵⁶⁷⁸⁹ᵃᵇᶜᵈᵉᶠᵍ";

/// Raised letters as signs of their own, for places without formatting.
pub fn superscript(s: &str) -> String {
    let short = s.chars().count() < 6;
    // "nd" cannot be raised as a whole, and half of it would look wrong.
    if !s
        .chars()
        .all(|c| !c.is_alphabetic() || matches!(c, 'a'..='g') && short)
    {
        return s.to_string();
    }
    let nth = |i: usize| SUPERSCRIPTS.chars().nth(i).unwrap_or(' ');
    s.chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| match c {
            '0'..='9' => nth(c as usize - '0' as usize),
            'a'..='g' => nth(10 + c as usize - 'a' as usize),
            c => c,
        })
        .collect()
}

pub fn tex_name(c: &str) -> String {
    format!("\\{}", c.trim_start_matches('\\'))
}

/// What is left to read, as text.
pub fn rest(cur: &mut Cur) -> String {
    std::iter::from_fn(|| cur.bump()).collect()
}

/// Takes `\label{…}` out of the text and gives the names.
pub fn take_labels(raw: &str) -> (String, Vec<String>) {
    let mut out = String::new();
    let mut labels = vec![];
    let mut rest = raw;
    while let Some(i) = rest.find("\\label") {
        out.push_str(&rest[..i]);
        let after = &rest[i + 6..];
        match after
            .trim_start()
            .strip_prefix('{')
            .and_then(|t| t.split_once('}'))
        {
            Some((l, r)) => {
                labels.push(l.trim().to_string());
                rest = r;
            }
            None => {
                out.push_str("\\label");
                rest = after;
            }
        }
    }
    out.push_str(rest);
    (out, labels)
}

/// Splits at any of `at`, but not inside braces or environments.
pub fn split_top(s: &str, at: &[&str]) -> Vec<String> {
    let letter = |c: char| c.is_ascii_alphabetic();
    let mut out = vec![String::new()];
    let mut depth = 0i32;
    let mut rest = s;
    while let Some(c) = rest.chars().next() {
        if depth == 0
            && let Some(sep) = at.iter().find(|a| {
                rest.starts_with(**a)
                    && (!a.ends_with(letter) || !rest[a.len()..].starts_with(letter))
            })
        {
            out.push(String::new());
            rest = &rest[sep.len()..];
            if *sep == "\\\\" {
                // `\\*` and `\\[2pt]`
                rest = rest.strip_prefix('*').unwrap_or(rest);
                if let Some(r) = rest.trim_start_matches([' ', '\t']).strip_prefix('[')
                    && let Some((inner, r)) = r.split_once(']')
                    && look::length_cm(inner).is_some()
                {
                    rest = r;
                }
            }
            continue;
        }
        let mut n = c.len_utf8();
        match c {
            '\\' if rest.starts_with("\\begin{") => {
                depth += 1;
                n = 6;
            }
            '\\' if rest.starts_with("\\end{") => {
                depth -= 1;
                n = 4;
            }
            '\\' => n += rest[1..].chars().next().map(char::len_utf8).unwrap_or(0),
            '{' => depth += 1,
            '}' => depth -= 1,
            _ => {}
        }
        if let Some(last) = out.last_mut() {
            last.push_str(&rest[..n]);
        }
        rest = &rest[n..];
    }
    out
}

/// The rest of a `$…$`, up to its closing `$` (not one in `\text{$x$}`).
pub fn inline_math(cur: &mut Cur) -> String {
    let mut out = String::new();
    let mut depth = 0i32;
    while let Some(c) = cur.bump() {
        match c {
            '\\' => {
                out.push(c);
                out.extend(cur.bump());
                continue;
            }
            '{' => depth += 1,
            '}' => depth -= 1,
            '$' if depth <= 0 => break,
            // A `$` that never closes must not swallow the document.
            '\n' if cur.peek() == Some('\n') => break,
            _ => {}
        }
        out.push(c);
    }
    out
}

/// `a &=& b` as `a &= b`, which is how align writes it.
pub fn eqnarray(body: &str) -> String {
    split_top(body, &["\\\\"])
        .iter()
        .map(|row| match split_top(row, &["&"]).as_slice() {
            [a, b, rest @ ..] => format!("{a}&{b}{}", rest.join("")),
            _ => row.clone(),
        })
        .collect::<Vec<_>>()
        .join("\\\\")
}

/// "see Figure~" as "see ": Scrift writes the kind of thing itself.
pub fn without_kind(t: &str) -> &str {
    const KINDS: &[&str] = &[
        "figure",
        "figures",
        "fig",
        "figs",
        "table",
        "tables",
        "tab",
        "section",
        "sections",
        "sec",
        "secs",
        "sect",
        "chapter",
        "chapters",
        "chap",
        "equation",
        "equations",
        "eq",
        "eqs",
        "eqn",
        "eqns",
        "appendix",
        "§",
        "figur",
        "figurer",
        "figurerne",
        "tabel",
        "tabeller",
        "afsnit",
        "kapitel",
        "ligning",
        "ligningerne",
        "bilag",
    ];
    let end = t.trim_end_matches([' ', '\u{a0}', '\u{2009}']);
    let start = end
        .char_indices()
        .rev()
        .find(|(_, c)| c.is_whitespace() || matches!(c, '(' | '[' | '“' | '\u{a0}'))
        .map(|(i, c)| i + c.len_utf8())
        .unwrap_or(0);
    let word = end[start..].trim_end_matches('.').to_lowercase();
    if KINDS.contains(&word.as_str()) {
        &t[..start]
    } else {
        t
    }
}

/// Only web and mail addresses become links.
pub fn safe_link(href: &str) -> Option<String> {
    let h = href.trim();
    let low = h.to_ascii_lowercase();
    if ["http://", "https://", "mailto:"]
        .iter()
        .any(|p| low.starts_with(p))
    {
        Some(h.to_string())
    } else if low.starts_with("www.") {
        Some(format!("https://{h}"))
    } else {
        None
    }
}

/// An address as typed in `\url`, without LaTeX's escapes.
pub fn address(raw: &str) -> String {
    raw.trim()
        .replace("\\%", "%")
        .replace("\\_", "_")
        .replace("\\#", "#")
        .replace("\\&", "&")
        .replace("\\~", "~")
}

/// Steps over `=2pt` after a length.
pub fn skip_length(cur: &mut Cur) {
    cur.skip_space();
    cur.eat("=");
    cur.skip_space();
    while cur
        .peek()
        .is_some_and(|c| c.is_ascii_digit() || matches!(c, '.' | '-' | '+'))
    {
        cur.bump();
    }
    for u in ["pt", "cm", "mm", "in", "em", "ex", "bp", "pc", "sp"] {
        if cur.eat(u) {
            return;
        }
    }
    if cur.peek() == Some('\\') {
        cur.command();
    }
}

/// A picture's width as a share of the text width.
pub fn width_share(opts: &str) -> Option<f64> {
    for (k, v) in look::options(opts) {
        match k.as_str() {
            "width" => {
                let v: String = v.split_whitespace().collect();
                if let Some(i) = v.find('\\') {
                    let word: String = v[i + 1..]
                        .chars()
                        .take_while(|c| c.is_ascii_alphabetic())
                        .collect();
                    if word.ends_with("width") || word == "hsize" {
                        return if i == 0 {
                            Some(1.0)
                        } else {
                            v[..i].parse().ok()
                        };
                    }
                }
                return look::length_cm(&v).map(|cm| cm / 16.0);
            }
            "scale" => return v.parse::<f64>().ok().filter(|s| *s < 1.0),
            _ => {}
        }
    }
    None
}

pub fn picture_width(opts: &str) -> &'static str {
    match width_share(opts) {
        Some(s) if s <= 0.41 => "33%",
        Some(s) if s <= 0.62 => "50%",
        Some(s) if s <= 0.85 => "75%",
        _ => "100%",
    }
}

/// Scrift's numbering for enumitem's `label=(\alph*)` or enumerate's `[(a)]`.
pub fn list_style(opts: &str) -> Option<&'static str> {
    let opts: String = opts.split_whitespace().collect();
    let label = match opts.split_once("label=") {
        Some((_, l)) => l.split(',').next().unwrap_or(l),
        None if opts.contains('=') => return None,
        None => &opts,
    };
    let round = label.contains(')');
    let core = label.trim_matches(['(', ')', '.', '{', '}']);
    if label.contains("\\alph") || core == "a" {
        Some(if round { "a)" } else { "a." })
    } else if label.contains("\\roman") || core == "i" {
        Some("i.")
    } else if label.contains("\\Alph") || core == "A" {
        Some("A.")
    } else if label.contains("\\Roman") || core == "I" {
        Some("I.")
    } else if round && (label.contains("\\arabic") || core == "1") {
        Some("1)")
    } else {
        None
    }
}

/// siunitx numbers: `1.2e3`, `5 +- 0.1`.
pub fn number(s: &str) -> String {
    let s: String = s.split_whitespace().collect();
    let s = s.replace("\\pm", "±").replace("+-", "±").replace('-', "−");
    match s.split_once(['e', 'E']) {
        Some((a, b)) if !b.is_empty() && !b.contains(|c: char| c.is_alphabetic()) => {
            let raised = superscript(b).replace('−', "⁻");
            if a.is_empty() {
                format!("10{raised}")
            } else {
                format!("{a} × 10{raised}")
            }
        }
        _ => s,
    }
}

/// siunitx units: `\kilo\metre\per\second\squared` or `kg.m^2`.
pub fn units(s: &str) -> String {
    let mut out = String::new();
    let mut prefix = String::new();
    let mut power = "";
    let mut per = false;
    let mut cur = Cur::new(s);
    while let Some(c) = cur.peek() {
        if c != '\\' {
            cur.bump();
            match c {
                '.' | '~' => out.push(' '),
                '^' => out.push_str(&superscript(&cur.arg()).replace('-', "⁻")),
                '{' | '}' => {}
                c => out.push(c),
            }
            continue;
        }
        let name = cur.command();
        let u = match name.as_str() {
            "kilo" | "mega" | "giga" | "tera" | "hecto" | "deca" | "deci" | "centi" | "milli"
            | "micro" | "nano" | "pico" | "femto" => {
                prefix.push_str(match name.as_str() {
                    "kilo" => "k",
                    "mega" => "M",
                    "giga" => "G",
                    "tera" => "T",
                    "hecto" => "h",
                    "deca" => "da",
                    "deci" => "d",
                    "centi" => "c",
                    "milli" => "m",
                    "micro" => "µ",
                    "nano" => "n",
                    "pico" => "p",
                    _ => "f",
                });
                continue;
            }
            "per" => {
                per = true;
                continue;
            }
            "square" => {
                power = "²";
                continue;
            }
            "cubic" => {
                power = "³";
                continue;
            }
            "squared" => {
                out.push('²');
                continue;
            }
            "cubed" => {
                out.push('³');
                continue;
            }
            "metre" | "meter" => "m",
            "gram" => "g",
            "kilogram" => "kg",
            "second" => "s",
            "minute" => "min",
            "hour" => "h",
            "day" => "d",
            "year" => "yr",
            "ampere" => "A",
            "kelvin" => "K",
            "mole" => "mol",
            "candela" => "cd",
            "litre" | "liter" => "L",
            "hertz" => "Hz",
            "newton" => "N",
            "pascal" => "Pa",
            "joule" => "J",
            "watt" => "W",
            "volt" => "V",
            "ohm" => "Ω",
            "tesla" => "T",
            "electronvolt" => "eV",
            "byte" => "B",
            "percent" => "%",
            "degree" => "°",
            "celsius" | "degreeCelsius" => "°C",
            "molar" => "M",
            "um" => "µm",
            // `\kg`, `\mm`, `\percent` and the like say what they are.
            n => n,
        };
        if per {
            out.push_str(if out.is_empty() { "1/" } else { "/" });
        } else if !out.is_empty() {
            out.push(' ');
        }
        per = false;
        out.push_str(&std::mem::take(&mut prefix));
        out.push_str(u);
        out.push_str(std::mem::take(&mut power));
    }
    out.trim().to_string()
}

/// mhchem: `H2O`, `SO4^2-`, `A -> B`.
pub fn chemistry(raw: &str, out: &mut Out, marks: &Marks) {
    let sub = Marks {
        sub: true,
        ..marks.clone()
    };
    let sup = Marks {
        sup: true,
        ..marks.clone()
    };
    let raw = raw
        .replace("<=>", "⇌")
        .replace("<->", "↔")
        .replace("->", "→");
    let mut cur = Cur::new(&raw);
    let mut before = ' ';
    while let Some(c) = cur.peek() {
        match c {
            '^' | '_' => {
                cur.bump();
                let t = cur.group().unwrap_or_else(|| {
                    let mut t = String::new();
                    while let Some(c) = cur
                        .peek()
                        .filter(|c| c.is_ascii_digit() || matches!(c, '+' | '-'))
                    {
                        t.push(c);
                        cur.bump();
                    }
                    t
                });
                out.text(&t.replace('-', "−"), if c == '^' { &sup } else { &sub });
                before = '^';
            }
            '0'..='9' if before.is_alphabetic() || matches!(before, ')' | ']') => {
                let mut t = String::new();
                while let Some(d) = cur.peek().filter(char::is_ascii_digit) {
                    t.push(d);
                    cur.bump();
                }
                out.text(&t, &sub);
                before = '_';
            }
            // A charge at the end of a formula: `Na+`, `Cl-`.
            '+' | '-'
                if (before.is_alphabetic() || matches!(before, '_' | ')'))
                    && cur.at(1).is_none_or(char::is_whitespace) =>
            {
                cur.bump();
                out.text(if c == '-' { "−" } else { "+" }, &sup);
                before = '^';
            }
            '{' | '}' | '$' | '\\' => {
                cur.bump();
            }
            c => {
                cur.bump();
                out.text(&c.to_string(), marks);
                before = c;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splitting_leaves_groups_and_environments_whole() {
        assert_eq!(
            split_top("a & {b & c} \\& \\begin{x} & \\end{x} & d", &["&"]).len(),
            3
        );
        assert_eq!(
            split_top("a\\\\[2pt] b\\\\*c \\\\ [x]", &["\\\\"]),
            ["a", " b", "c ", " [x]"]
        );
        assert_eq!(split_top("\\item a \\itemize b", &["\\item"]).len(), 2);
    }

    #[test]
    fn units_and_numbers() {
        assert_eq!(units("\\kilo\\metre\\per\\second\\squared"), "km/s²");
        assert_eq!(units("kg.m^{-2}"), "kg m⁻²");
        assert_eq!(units("\\square\\metre"), "m²");
        assert_eq!(number("1.5e-3"), "1.5 × 10⁻³");
        assert_eq!(number("5 +- 1"), "5±1");
    }

    #[test]
    fn the_kind_before_a_number_goes() {
        assert_eq!(without_kind("see Figure\u{a0}"), "see ");
        assert_eq!(without_kind("(Fig. "), "(");
        assert_eq!(without_kind("as in "), "as in ");
        assert_eq!(without_kind("Tabel "), "");
    }

    #[test]
    fn widths() {
        assert_eq!(picture_width("width=0.5\\textwidth"), "50%");
        assert_eq!(picture_width("width=\\linewidth, trim=1 2"), "100%");
        assert_eq!(picture_width("scale=0.3"), "33%");
        assert_eq!(picture_width("width=12cm"), "75%");
        assert_eq!(picture_width(""), "100%");
    }
}
