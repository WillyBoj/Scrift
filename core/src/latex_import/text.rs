//! Reading LaTeX source: a place in the text to read commands and their
//! arguments from, the author's own commands, and accented letters.

use std::collections::HashMap;

/// Text being read. Kept in reverse, so that what a command stands for can
/// be put back in front cheaply.
pub struct Cur {
    rev: Vec<char>,
}

impl Cur {
    pub fn new(text: &str) -> Cur {
        Cur {
            rev: text.chars().rev().collect(),
        }
    }

    pub fn peek(&self) -> Option<char> {
        self.rev.last().copied()
    }

    pub fn at(&self, n: usize) -> Option<char> {
        self.rev.len().checked_sub(n + 1).map(|i| self.rev[i])
    }

    pub fn bump(&mut self) -> Option<char> {
        self.rev.pop()
    }

    pub fn len(&self) -> usize {
        self.rev.len()
    }

    pub fn starts_with(&self, s: &str) -> bool {
        s.chars().enumerate().all(|(i, c)| self.at(i) == Some(c))
    }

    /// Steps over `s` if it is next.
    pub fn eat(&mut self, s: &str) -> bool {
        let found = self.starts_with(s);
        if found {
            self.rev.truncate(self.rev.len() - s.chars().count());
        }
        found
    }

    /// Puts text back in front.
    pub fn push(&mut self, text: &str) {
        self.rev.extend(text.chars().rev());
    }

    /// Steps over spaces and at most one line end (as TeX does).
    pub fn skip_space(&mut self) {
        let mut line = false;
        while let Some(c) = self.peek() {
            if c == '\n' {
                if line {
                    // A blank line: it stays, as it ends a paragraph.
                    self.rev.push('\n');
                    return;
                }
                line = true;
            } else if !c.is_whitespace() || c == '\u{a0}' {
                return;
            }
            self.bump();
        }
    }

    /// Steps over all white space, blank lines too.
    pub fn skip_all_space(&mut self) {
        while self.peek().is_some_and(char::is_whitespace) {
            self.bump();
        }
    }

    /// The name of the command at the backslash that is next: letters, or
    /// one other character. The spaces after a word are stepped over.
    pub fn command(&mut self) -> String {
        self.bump();
        let mut name = String::new();
        while let Some(c) = self.peek() {
            if c.is_ascii_alphabetic() || (c == '@' && !name.is_empty()) {
                name.push(c);
                self.bump();
            } else {
                break;
            }
        }
        if name.is_empty() {
            return self.bump().map(String::from).unwrap_or_default();
        }
        if self.peek() == Some('*') {
            self.bump();
            name.push('*');
        }
        self.skip_space();
        name
    }

    /// A `{…}` group, without its braces, if one is next.
    pub fn group(&mut self) -> Option<String> {
        let mut n = 0;
        while self.at(n).is_some_and(char::is_whitespace) {
            n += 1;
        }
        if self.at(n) != Some('{') {
            return None;
        }
        for _ in 0..=n {
            self.bump();
        }
        let mut depth = 1;
        let mut out = String::new();
        while let Some(c) = self.bump() {
            match c {
                '\\' => {
                    out.push(c);
                    if let Some(x) = self.bump() {
                        out.push(x);
                    }
                    continue;
                }
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        return Some(out);
                    }
                }
                _ => {}
            }
            out.push(c);
        }
        Some(out)
    }

    /// An argument: a group, or the next letter or command.
    pub fn arg(&mut self) -> String {
        if let Some(g) = self.group() {
            return g;
        }
        self.skip_space();
        match self.peek() {
            Some('\\') => {
                let mut s = String::from("\\");
                s.push_str(&self.command());
                s
            }
            Some('}') | None => String::new(),
            Some(c) => {
                self.bump();
                c.to_string()
            }
        }
    }

    /// An option in square brackets, if one is next.
    pub fn opt(&mut self) -> Option<String> {
        self.delimited('[', ']')
    }

    pub fn delimited(&mut self, open: char, close: char) -> Option<String> {
        let mut n = 0;
        let mut lines = 0;
        while let Some(c) = self.at(n).filter(|c| c.is_whitespace()) {
            lines += usize::from(c == '\n');
            n += 1;
        }
        if self.at(n) != Some(open) || lines > 1 {
            return None;
        }
        // The end, outside any braces; without one it is ordinary text.
        let mut depth = 0i32;
        let mut inner = 0i32;
        let mut i = n + 1;
        loop {
            match self.at(i)? {
                '\\' => i += 1,
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth < 0 {
                        return None;
                    }
                }
                c if c == open && depth == 0 => inner += 1,
                c if c == close && depth == 0 => {
                    if inner == 0 {
                        break;
                    }
                    inner -= 1;
                }
                _ => {}
            }
            i += 1;
        }
        let start = self.rev.len() - i;
        let out = self.rev[start..self.rev.len() - n - 1]
            .iter()
            .rev()
            .collect();
        self.rev.truncate(start - 1);
        Some(out)
    }

    /// Everything up to `end`, which is stepped over; all the rest if it
    /// never comes.
    pub fn until(&mut self, end: &str) -> String {
        let mut out = String::new();
        while self.peek().is_some() {
            if self.eat(end) {
                return out;
            }
            out.extend(self.bump());
        }
        out
    }

    /// The text of the environment `name`, whose `\begin` was just read, up
    /// to its own `\end`. The author's commands that hold an `\end` (such
    /// as `\ee`) are looked into.
    pub fn environment(&mut self, name: &str, macros: &Macros) -> String {
        let begin = format!("\\begin{{{name}}}");
        let end = format!("\\end{{{name}}}");
        let mut depth = 0;
        let mut out = String::new();
        let mut budget = 10_000;
        while let Some(c) = self.peek() {
            if c != '\\' {
                out.push(c);
                self.bump();
                continue;
            }
            if self.eat(&end) {
                if depth == 0 {
                    return out;
                }
                depth -= 1;
                out.push_str(&end);
                continue;
            }
            if self.eat(&begin) {
                depth += 1;
                out.push_str(&begin);
                continue;
            }
            // Spaces are kept, as the text is read again later.
            let word: String = (1..)
                .map_while(|i| self.at(i).filter(char::is_ascii_alphabetic))
                .collect();
            if budget > 0
                && let Some(m) = macros.commands.get(&word)
                && (m.body.contains("\\end{") || m.body.contains("\\begin{"))
            {
                budget -= 1;
                self.command();
                let text = m.expand(self);
                self.push(&text);
                continue;
            }
            for _ in 0..(1 + word.len().max(1)) {
                out.extend(self.bump());
            }
        }
        out
    }
}

/// One of the author's own commands (`\newcommand`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Macro {
    pub args: usize,
    /// What the first argument is when it is left out.
    pub default: Option<String>,
    pub body: String,
}

impl Macro {
    /// Reads the arguments and gives the text the command stands for.
    pub fn expand(&self, cur: &mut Cur) -> String {
        let mut args = vec![];
        if let Some(d) = &self.default {
            args.push(cur.opt().unwrap_or_else(|| d.clone()));
        }
        while args.len() < self.args {
            args.push(cur.arg());
        }
        fill(&self.body, &args)
    }
}

/// Puts arguments in the places `#1`, `#2`, ….
pub fn fill(body: &str, args: &[String]) -> String {
    let mut out = String::with_capacity(body.len());
    let mut it = body.chars().peekable();
    while let Some(c) = it.next() {
        if c != '#' {
            out.push(c);
            continue;
        }
        match it.peek().and_then(|d| d.to_digit(10)) {
            Some(n) if n > 0 => {
                it.next();
                if let Some(a) = args.get(n as usize - 1) {
                    out.push_str(a);
                }
            }
            _ => {
                if it.peek() == Some(&'#') {
                    it.next();
                }
                out.push('#');
            }
        }
    }
    // `\R` followed by a letter must stay a command of its own.
    if ends_in_command(&out) {
        out.push(' ');
    }
    out
}

fn ends_in_command(s: &str) -> bool {
    let word = s.trim_end_matches(|c: char| c.is_ascii_alphabetic());
    word.len() < s.len() && word.ends_with('\\') && !word.ends_with("\\\\")
}

/// The author's own commands and environments.
#[derive(Default)]
pub struct Macros {
    pub commands: HashMap<String, Macro>,
    /// Begin (with its arguments) and end.
    pub environments: HashMap<String, (Macro, String)>,
}

/// The most text the author's commands may unfold to in one go: a few
/// commands that double each other could otherwise fill the memory.
pub const MAX_EXPANSION: usize = 200_000;

impl Macros {
    /// Reads a definition whose command (`newcommand`, `def`, …) was just
    /// read. Returns false if `name` does not define anything.
    pub fn define(&mut self, name: &str, cur: &mut Cur) -> bool {
        match name.trim_end_matches('*') {
            "newcommand" | "renewcommand" | "providecommand" | "DeclareRobustCommand" => {
                let cmd = cur.arg();
                let args = cur.opt().and_then(|n| n.trim().parse().ok()).unwrap_or(0);
                let default = cur.opt();
                let body = cur.group().unwrap_or_default();
                self.add(
                    &cmd,
                    Macro {
                        args,
                        default,
                        body,
                    },
                );
            }
            "NewDocumentCommand" | "RenewDocumentCommand" | "ProvideDocumentCommand" => {
                let cmd = cur.arg();
                let spec = cur.arg();
                let body = cur.group().unwrap_or_default();
                // Only plain arguments, with at most a first optional one.
                let spec: String = spec.chars().filter(|c| !c.is_whitespace()).collect();
                let (default, rest) = match spec.strip_prefix("O{") {
                    Some(r) => match r.split_once('}') {
                        Some((d, r)) => (Some(d.to_string()), r.to_string()),
                        None => return true,
                    },
                    None => match spec.strip_prefix('o') {
                        Some(r) => (Some(String::new()), r.to_string()),
                        None => (None, spec),
                    },
                };
                if rest.chars().all(|c| c == 'm') {
                    let args = rest.len() + usize::from(default.is_some());
                    self.add(
                        &cmd,
                        Macro {
                            args,
                            default,
                            body,
                        },
                    );
                }
            }
            "DeclareMathOperator" => {
                let cmd = cur.arg();
                let body = cur.group().unwrap_or_default();
                let star = if name.ends_with('*') { "*" } else { "" };
                self.add(
                    &cmd,
                    Macro {
                        body: format!("\\operatorname{star}{{{body}}}"),
                        ..Default::default()
                    },
                );
            }
            "def" | "gdef" | "edef" | "xdef" => {
                let cmd = cur.arg();
                let mut pattern = String::new();
                while let Some(c) = cur.peek().filter(|c| *c != '{') {
                    pattern.push(c);
                    cur.bump();
                }
                let body = cur.group().unwrap_or_default();
                // `\def\x#1#2{…}`; TeX's fancier patterns are left alone.
                let args = pattern.matches('#').count();
                let plain: String = (1..=args).map(|i| format!("#{i}")).collect();
                if pattern.trim() == plain {
                    self.add(
                        &cmd,
                        Macro {
                            args,
                            default: None,
                            body,
                        },
                    );
                }
            }
            "let" => {
                let cmd = cur.arg();
                cur.skip_space();
                cur.eat("=");
                let to = cur.arg();
                if to.starts_with('\\') && to != cmd {
                    let same = self.commands.get(&to[1..]).cloned();
                    self.add(
                        &cmd,
                        same.unwrap_or(Macro {
                            body: to,
                            ..Default::default()
                        }),
                    );
                }
            }
            "newenvironment" | "renewenvironment" => {
                let env = cur.arg();
                let args = cur.opt().and_then(|n| n.trim().parse().ok()).unwrap_or(0);
                let default = cur.opt();
                let begin = cur.group().unwrap_or_default();
                let end = cur.group().unwrap_or_default();
                if !begin.contains('@') && !end.contains('@') {
                    self.environments.insert(
                        env.trim().to_string(),
                        (
                            Macro {
                                args,
                                default,
                                body: begin,
                            },
                            end,
                        ),
                    );
                }
            }
            _ => return false,
        }
        true
    }

    fn add(&mut self, cmd: &str, m: Macro) {
        let name = cmd.trim().trim_start_matches('\\').trim();
        // Definitions made of TeX's inner workings mean nothing here, and a
        // command that calls itself would never end.
        if name.is_empty()
            || m.args > 9
            || m.body.contains('@')
            || mentions(&m.body, name)
            || ["\\if", "\\csname", "\\expandafter", "\\futurelet"]
                .iter()
                .any(|w| m.body.contains(w))
        {
            return;
        }
        self.commands.insert(name.to_string(), m);
    }

    /// `text` with the author's commands unfolded (for equations).
    pub fn unfold(&self, text: &str) -> String {
        if self.commands.is_empty() || !text.contains('\\') {
            return text.to_string();
        }
        let mut cur = Cur::new(text);
        let mut out = String::new();
        let mut budget = 20_000;
        while let Some(c) = cur.peek() {
            if c != '\\' {
                out.push(c);
                cur.bump();
                continue;
            }
            let word: String = (1..)
                .map_while(|i| cur.at(i).filter(char::is_ascii_alphabetic))
                .collect();
            if budget > 0
                && cur.len() < MAX_EXPANSION
                && let Some(m) = self.commands.get(&word)
            {
                budget -= 1;
                for _ in 0..=word.len() {
                    cur.bump();
                }
                let t = m.expand(&mut cur);
                cur.push(&t);
                continue;
            }
            for _ in 0..(1 + word.len().max(1)) {
                out.extend(cur.bump());
            }
        }
        out
    }
}

/// Whether `body` uses the command `name`.
fn mentions(body: &str, name: &str) -> bool {
    let cmd = format!("\\{name}");
    body.match_indices(&cmd).any(|(i, _)| {
        !name.chars().all(|c| c.is_ascii_alphabetic())
            || !body[i + cmd.len()..].starts_with(|c: char| c.is_ascii_alphabetic())
    })
}

/// The letter an accent command makes: `\'e` is é.
pub fn accent(cmd: &str, letter: &str) -> Option<String> {
    let base = match letter.trim() {
        "\\i" | "\\i " => "i",
        "\\j" | "\\j " => "j",
        l => l,
    };
    let mut chars = base.chars();
    let c = chars.next()?;
    let (from, to) = match cmd {
        "'" => ("aeiouyAEIOUYcCnNsSzZlLrRgG", "áéíóúýÁÉÍÓÚÝćĆńŃśŚźŹĺĹŕŔǵǴ"),
        "`" => ("aeiouAEIOU", "àèìòùÀÈÌÒÙ"),
        "^" => ("aeiouAEIOUcCgGhHjJsSwWyY", "âêîôûÂÊÎÔÛĉĈĝĜĥĤĵĴŝŜŵŴŷŶ"),
        "\"" => ("aeiouyAEIOUY", "äëïöüÿÄËÏÖÜŸ"),
        "~" => ("anoANOiIuU", "ãñõÃÑÕĩĨũŨ"),
        "=" => ("aeiouAEIOU", "āēīōūĀĒĪŌŪ"),
        "." => ("zZcCeEgGI", "żŻċĊėĖġĠİ"),
        "c" => ("cCsStTgGkKlLnNrReE", "çÇşŞţŢģĢķĶļĻņŅŗŖȩȨ"),
        "v" => ("cCsSzZrReEnNdDtTlLgG", "čČšŠžŽřŘěĚňŇďĎťŤľĽǧǦ"),
        "u" => ("aAgGuUeEiIoO", "ăĂğĞŭŬĕĔĭĬŏŎ"),
        "H" => ("oOuU", "őŐűŰ"),
        "r" => ("aAuU", "åÅůŮ"),
        "k" => ("aAeEiIuU", "ąĄęĘįĮųŲ"),
        "d" => ("aAeEiIoOuUsStThHnN", "ạẠẹẸịỊọỌụỤṣṢṭṬḥḤṇṆ"),
        _ => return None,
    };
    let made = from
        .chars()
        .position(|x| x == c)
        .and_then(|i| to.chars().nth(i));
    let rest: String = chars.collect();
    Some(match made {
        Some(m) => format!("{m}{rest}"),
        None => base.to_string(),
    })
}

/// Commands that stand for a letter or a sign in running text.
pub fn sign(name: &str) -> Option<&'static str> {
    Some(match name {
        "ae" => "æ",
        "AE" => "Æ",
        "oe" => "œ",
        "OE" => "Œ",
        "o" => "ø",
        "O" => "Ø",
        "aa" => "å",
        "AA" => "Å",
        "ss" => "ß",
        "l" => "ł",
        "L" => "Ł",
        "i" => "ı",
        "j" => "ȷ",
        "dh" => "ð",
        "DH" => "Ð",
        "th" => "þ",
        "TH" => "Þ",
        "dj" => "đ",
        "DJ" => "Đ",
        "%" => "%",
        "&" => "&",
        "#" => "#",
        "$" | "textdollar" => "$",
        "_" | "textunderscore" => "_",
        "{" | "textbraceleft" | "lbrace" => "{",
        "}" | "textbraceright" | "rbrace" => "}",
        " " | "\n" | "\t" | "space" => " ",
        "," | "thinspace" | "/" => "\u{2009}",
        ";" | ":" | "enspace" => " ",
        "quad" | "qquad" | "enskip" => "\u{2003}",
        "S" | "textsection" => "§",
        "P" | "textparagraph" => "¶",
        "dag" | "textdagger" => "†",
        "ddag" | "textdaggerdbl" => "‡",
        "copyright" | "textcopyright" => "©",
        "textregistered" | "textcircledR" => "®",
        "texttrademark" => "™",
        "pounds" | "textsterling" => "£",
        "euro" | "texteuro" | "EUR" => "€",
        "textyen" => "¥",
        "textcent" => "¢",
        "dots" | "ldots" | "textellipsis" => "…",
        "textbackslash" => "\\",
        "textasciitilde" => "~",
        "textasciicircum" => "^",
        "textbar" => "|",
        "textless" => "<",
        "textgreater" => ">",
        "textendash" => "–",
        "textemdash" => "—",
        "textquoteleft" | "lq" => "‘",
        "textquoteright" | "rq" => "’",
        "textquotesingle" => "'",
        "textquotedblleft" => "“",
        "textquotedblright" => "”",
        "textquotedbl" => "\"",
        "guillemotleft" | "guillemetleft" | "og" => "«",
        "guillemotright" | "guillemetright" | "fg" => "»",
        "quotedblbase" => "„",
        "textdegree" | "degree" | "degreeCelsius" => {
            if name == "degreeCelsius" {
                "°C"
            } else {
                "°"
            }
        }
        "textmu" | "micro" => "µ",
        "textpm" => "±",
        "texttimes" => "×",
        "textperiodcentered" | "textcdot" => "·",
        "textbullet" => "•",
        "textasteriskcentered" => "∗",
        "textonehalf" => "½",
        "textonequarter" => "¼",
        "textthreequarters" => "¾",
        "textsuperscript2" => "²",
        "textordmasculine" => "º",
        "textordfeminine" => "ª",
        "textexclamdown" => "¡",
        "textquestiondown" => "¿",
        "checkmark" | "cmark" => "✓",
        "xmark" => "✗",
        "TeX" => "TeX",
        "LaTeX" => "LaTeX",
        "LaTeXe" => "LaTeX2e",
        "BibTeX" => "BibTeX",
        "eg" => "e.g.",
        "ie" => "i.e.",
        "etal" => "et al.",
        "textrightarrow" => "→",
        "textleftarrow" => "←",
        "slash" => "/",
        "-" | "@" | "*" | "\"" | "allowbreak" | "newblock" => "",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn own_commands_unfold() {
        let mut m = Macros::default();
        let mut c = Cur::new(
            "\\newcommand{\\R}{\\mathbb{R}}\\newcommand\\norm[2][2]{\\|#2\\|_{#1}}\\def\\x#1{<#1>}\\DeclareMathOperator*{\\argmax}{arg\\,max}\\newcommand{\\loop}{\\loop}",
        );
        while c.peek().is_some() {
            let name = c.command();
            assert!(m.define(&name, &mut c), "{name}");
        }
        assert_eq!(m.unfold("\\R x"), "\\mathbb{R} x");
        assert_eq!(m.unfold("\\norm{a}+\\norm[1]b"), "\\|a\\|_{2}+\\|b\\|_{1}");
        assert_eq!(m.unfold("\\x{\\x y}"), "<<y>>");
        assert!(
            m.unfold("\\argmax_x")
                .starts_with("\\operatorname*{arg\\,max}")
        );
        assert_eq!(m.unfold("\\loop"), "\\loop");
    }

    #[test]
    fn a_command_bomb_stops() {
        let mut m = Macros::default();
        let mut c = Cur::new("");
        for i in 0..20u8 {
            let (a, b) = ((b'a' + i) as char, (b'a' + i + 1) as char);
            c.push(&format!(
                "\\newcommand{{\\z{a}}}{{\\z{b}\\z{b}\\z{b}\\z{b}}}"
            ));
            let name = c.command();
            m.define(&name, &mut c);
        }
        assert!(m.unfold("\\za").len() < 50 * MAX_EXPANSION);
    }

    #[test]
    fn environments_end_where_their_own_end_is() {
        let mut m = Macros::default();
        let mut c = Cur::new("\\newcommand{\\ee}{\\end{equation}}");
        let n = c.command();
        m.define(&n, &mut c);
        let mut c = Cur::new("a \\begin{it}b\\end{it} c\\end{it} rest");
        assert_eq!(c.environment("it", &m), "a \\begin{it}b\\end{it} c");
        let mut c = Cur::new("x=1\\ee rest");
        assert_eq!(c.environment("equation", &m), "x=1");
    }

    #[test]
    fn options_and_groups() {
        let mut c = Cur::new("[a{]}b] {c\\}d}e");
        assert_eq!(c.opt().as_deref(), Some("a{]}b"));
        assert_eq!(c.group().as_deref(), Some("c\\}d"));
        assert_eq!(c.arg(), "e");
        assert_eq!(Cur::new("[never closed").opt(), None);
    }

    #[test]
    fn accents() {
        assert_eq!(accent("'", "e").as_deref(), Some("é"));
        assert_eq!(accent("\"", "\\i").as_deref(), Some("ï"));
        assert_eq!(accent("r", "a").as_deref(), Some("å"));
        assert_eq!(accent("c", "c").as_deref(), Some("ç"));
    }
}
