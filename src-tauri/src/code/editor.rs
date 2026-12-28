//! The text being written: where the caret is, what is selected, undo, and what Python looks
//! like in colours. No drawing here (`native_hub/pages/code.rs` does that).

const TAB: usize = 4;
const UNDOS: usize = 100;

#[derive(Default)]
pub struct Editor {
    pub text: String,
    /// Where you write, and where the selection began (both in bytes).
    pub caret: usize,
    pub anchor: usize,
    undo: Vec<(String, usize)>,
    redo: Vec<(String, usize)>,
    /// The last change was one more letter of the same word: undone together.
    typing: bool,
    /// The column to come back to when going up and down past short lines.
    column: Option<usize>,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Go {
    Left,
    Right,
    WordLeft,
    WordRight,
    Up,
    Down,
    Home,
    End,
    Top,
    Bottom,
    PageUp,
    PageDown,
}

/// Line ends as Python likes them, and no tabs or odd spaces from web pages.
fn clean(s: &str) -> String {
    s.replace("\r\n", "\n").replace('\r', "\n").replace('\t', "    ").replace('\u{a0}', " ").chars().filter(|c| *c == '\n' || !c.is_control()).collect()
}

impl Editor {
    pub fn new(text: &str) -> Self {
        let text = clean(text);
        let caret = text.len();
        Self { text, caret, anchor: caret, ..Default::default() }
    }

    pub fn selection(&self) -> (usize, usize) {
        (self.caret.min(self.anchor), self.caret.max(self.anchor))
    }

    pub fn selected(&self) -> &str {
        let (a, b) = self.selection();
        &self.text[a..b]
    }

    /// Where a line starts.
    pub fn start_of(&self, line: usize) -> usize {
        if line == 0 {
            return 0;
        }
        self.text.match_indices('\n').nth(line - 1).map_or(self.text.len(), |(i, _)| i + 1)
    }

    pub fn end_of(&self, line: usize) -> usize {
        let s = self.start_of(line);
        self.text[s..].find('\n').map_or(self.text.len(), |i| s + i)
    }

    pub fn lines(&self) -> usize {
        self.text.matches('\n').count() + 1
    }

    /// Line and column (in letters) of a place in the text.
    pub fn place(&self, at: usize) -> (usize, usize) {
        let before = &self.text[..at];
        let start = before.rfind('\n').map_or(0, |i| i + 1);
        (before.matches('\n').count(), before[start..].chars().count())
    }

    /// The place of a line and column (the nearest there is).
    pub fn at(&self, line: usize, column: usize) -> usize {
        let line = line.min(self.lines() - 1);
        let (s, e) = (self.start_of(line), self.end_of(line));
        self.text[s..e].char_indices().nth(column).map_or(e, |(i, _)| s + i)
    }

    fn before(&self, at: usize) -> usize {
        self.text[..at].char_indices().next_back().map_or(0, |(i, _)| i)
    }

    fn after(&self, at: usize) -> usize {
        self.text[at..].chars().next().map_or(at, |c| at + c.len_utf8())
    }

    pub fn put_caret(&mut self, at: usize, keep: bool) {
        self.caret = at;
        if !keep {
            self.anchor = at;
        }
        self.typing = false;
        self.column = None;
    }

    pub fn go(&mut self, to: Go, keep: bool, page: usize) {
        let (a, b) = self.selection();
        let (line, col) = self.place(self.caret);
        let word = |c: char| c.is_alphanumeric() || c == '_';
        let up_down = |e: &Self, line: usize| (e.at(line, e.column.unwrap_or(col)), Some(e.column.unwrap_or(col)));
        let last = self.lines() - 1;
        let (at, column) = match to {
            Go::Left if a != b && !keep => (a, None),
            Go::Right if a != b && !keep => (b, None),
            Go::Left => (self.before(self.caret), None),
            Go::Right => (self.after(self.caret), None),
            Go::WordLeft => {
                let t = self.text[..self.caret].trim_end_matches(|c| !word(c));
                (t.trim_end_matches(word).len(), None)
            }
            Go::WordRight => {
                // over the word (or the signs), and the space after it
                let t = &self.text[self.caret..];
                let on = t.starts_with(word);
                let t = t.trim_start_matches(|c: char| !c.is_whitespace() && word(c) == on);
                (self.text.len() - t.trim_start().len(), None)
            }
            Go::Up if line == 0 => (0, None),
            Go::Down if line == last => (self.text.len(), None),
            Go::Up => up_down(self, line - 1),
            Go::Down => up_down(self, line + 1),
            Go::PageUp => up_down(self, line.saturating_sub(page)),
            Go::PageDown => up_down(self, (line + page).min(last)),
            Go::Home => {
                // first to the first word, then to the edge
                let s = self.start_of(line);
                let first = s + self.text[s..self.end_of(line)].len() - self.text[s..self.end_of(line)].trim_start().len();
                (if self.caret == first { s } else { first }, None)
            }
            Go::End => (self.end_of(line), None),
            Go::Top => (0, None),
            Go::Bottom => (self.text.len(), None),
        };
        self.put_caret(at, keep);
        self.column = column;
    }

    pub fn all(&mut self) {
        self.anchor = 0;
        self.caret = self.text.len();
        self.typing = false;
    }

    /// The word there (a double click).
    pub fn word_at(&mut self, at: usize) {
        let word = |c: char| c.is_alphanumeric() || c == '_';
        self.anchor = self.text[..at].trim_end_matches(word).len();
        self.caret = self.text.len() - self.text[at..].trim_start_matches(word).len();
        self.typing = false;
    }

    fn remember(&mut self, typing: bool) {
        if !(typing && self.typing) {
            self.undo.push((self.text.clone(), self.caret));
            let extra = self.undo.len().saturating_sub(UNDOS);
            self.undo.drain(..extra);
        }
        self.redo.clear();
        self.typing = typing;
        self.column = None;
    }

    fn swap(&mut self, a: usize, b: usize, with: &str) {
        self.text.replace_range(a..b, with);
        self.caret = a + with.len();
        self.anchor = self.caret;
    }

    pub fn undo(&mut self) -> bool {
        let Some((t, c)) = self.undo.pop() else { return false };
        self.redo.push((std::mem::replace(&mut self.text, t), self.caret));
        self.put_caret(c, false);
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some((t, c)) = self.redo.pop() else { return false };
        self.undo.push((std::mem::replace(&mut self.text, t), self.caret));
        self.put_caret(c, false);
        true
    }

    /// Everything anew ("Start over"), which can be undone too.
    pub fn replace_all(&mut self, with: &str) {
        self.remember(false);
        self.swap(0, self.text.len(), &clean(with));
    }

    pub fn paste(&mut self, s: &str) {
        self.remember(false);
        let (a, b) = self.selection();
        self.swap(a, b, &clean(s));
    }

    /// One letter typed. Brackets and quotes come in twos, and typing the second one steps over it.
    pub fn letter(&mut self, c: char) {
        let (a, b) = self.selection();
        let next = self.text[b..].chars().next();
        let prev = self.text[..a].chars().next_back();
        let free = next.is_none_or(|n| n.is_whitespace() || matches!(n, ')' | ']' | '}' | ',' | ':'));
        if a == b && next == Some(c) && matches!(c, ')' | ']' | '}' | '"' | '\'') {
            self.caret += 1;
            self.anchor = self.caret;
            return;
        }
        self.remember(c.is_alphanumeric() || c == '_');
        let quote_ok = prev.is_none_or(|p| !p.is_alphanumeric() && p != c || p == 'f' || p == 'F') && !self.in_words(a);
        let pair = match c {
            '(' => Some(')'),
            '[' => Some(']'),
            '{' => Some('}'),
            '"' | '\'' if quote_ok || a != b => Some(c),
            _ => None,
        };
        match pair {
            // around what is selected
            Some(p) if a != b => {
                let inside = format!("{c}{}{p}", &self.text[a..b]);
                self.swap(a, b, &inside);
            }
            Some(p) if free => {
                self.swap(a, b, &format!("{c}{p}"));
                self.caret -= p.len_utf8();
                self.anchor = self.caret;
            }
            _ => {
                self.swap(a, b, c.encode_utf8(&mut [0; 4]));
            }
        }
    }

    /// Between quotes, or in a note.
    fn in_words(&self, at: usize) -> bool {
        let s = self.text[..at].rfind('\n').map_or(0, |i| i + 1);
        let mut end = 0;
        for (kind, w) in colours(&self.text[s..at]) {
            end += w.len();
            if end == at - s && (kind == Kind::Note || kind == Kind::Words && !closed(w)) {
                return true;
            }
        }
        false
    }

    /// Enter: the new line starts under the one before, and further in after a colon.
    pub fn enter(&mut self) {
        self.remember(false);
        let (a, b) = self.selection();
        let s = self.text[..a].rfind('\n').map_or(0, |i| i + 1);
        let line = &self.text[s..a];
        let mut deep = line.len() - line.trim_start_matches(' ').len();
        let said = without_note(line).trim();
        if said.ends_with(':') {
            deep += TAB;
        } else if said == "break" || said == "continue" || said == "pass" || said == "return" || said.starts_with("return ") {
            deep = deep.saturating_sub(TAB);
        }
        self.swap(a, b, &format!("\n{}", " ".repeat(deep)));
    }

    /// Backspace: one letter (a word with Ctrl), or back one step at the start of a line.
    pub fn back(&mut self, word: bool) -> bool {
        let (mut a, mut b) = self.selection();
        if a == b {
            if a == 0 {
                return false;
            }
            let s = self.text[..a].rfind('\n').map_or(0, |i| i + 1);
            let lead = &self.text[s..a];
            a = if word {
                self.go(Go::WordLeft, true, 0);
                self.caret.max(s.min(a - 1))
            } else if !lead.is_empty() && lead.bytes().all(|c| c == b' ') {
                a - ((lead.len() - 1) % TAB + 1)
            } else {
                self.before(a)
            };
            // an empty pair goes together
            let two = (&self.text[a..b], self.text[b..].chars().next());
            if matches!(two, ("(", Some(')')) | ("[", Some(']')) | ("{", Some('}')) | ("\"", Some('"')) | ("'", Some('\''))) {
                b += 1;
            }
            self.caret = b;
        }
        self.remember(false);
        self.swap(a, b, "");
        true
    }

    pub fn delete(&mut self, word: bool) -> bool {
        let (a, mut b) = self.selection();
        if a == b {
            if b == self.text.len() {
                return false;
            }
            b = self.after(b);
            if word {
                let keep = self.caret;
                self.go(Go::WordRight, true, 0);
                b = self.caret;
                self.caret = keep;
            }
        }
        self.remember(false);
        self.swap(a, b, "");
        true
    }

    /// Tab: to the next step, or all the selected lines one step in (`out`: one step back).
    pub fn tab(&mut self, out: bool) {
        let (a, b) = self.selection();
        let (first, col) = self.place(a);
        let last = self.place(b).0;
        self.remember(false);
        if first == last && !out {
            return self.swap(a, b, &" ".repeat(TAB - col % TAB));
        }
        for l in first..=last {
            let s = self.start_of(l);
            if out {
                let n = self.text[s..].bytes().take_while(|c| *c == b' ').count().min(TAB);
                self.text.replace_range(s..s + n, "");
            } else if self.end_of(l) > s {
                self.text.insert_str(s, &" ".repeat(TAB));
            }
        }
        if first == last {
            let s = self.start_of(first);
            let e = self.end_of(first);
            self.caret = self.caret.min(self.text.len());
            while !self.text.is_char_boundary(self.caret) {
                self.caret -= 1;
            }
            self.caret = self.caret.clamp(s, e);
            self.anchor = self.caret;
        } else {
            self.anchor = self.start_of(first);
            self.caret = self.end_of(last);
        }
    }

    /// Takes the selection out (or the whole line when nothing is selected) to be copied.
    pub fn cut(&mut self) -> String {
        if self.anchor == self.caret {
            let l = self.place(self.caret).0;
            self.anchor = self.start_of(l);
            self.caret = (self.end_of(l) + 1).min(self.text.len());
        }
        let s = self.selected().to_string();
        self.remember(false);
        let (a, b) = self.selection();
        self.swap(a, b, "");
        s
    }
}

// —— What each piece of a line is ——

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Plain,
    Order,
    Known,
    Words,
    Number,
    Note,
    Made,
}

const ORDERS: &[&str] = &["and", "as", "assert", "async", "await", "break", "class", "continue", "def", "del", "elif", "else", "except", "finally", "for", "from", "global", "if", "import", "in", "is", "lambda", "nonlocal", "not", "or", "pass", "raise", "return", "try", "while", "with", "yield", "True", "False", "None"];
pub const KNOWN: &[&str] = &["print", "input", "int", "float", "str", "len", "range", "list", "dict", "set", "tuple", "bool", "sum", "max", "min", "abs", "round", "sorted", "reversed", "enumerate", "zip", "map", "filter", "open", "type", "isinstance", "any", "all", "ord", "chr"];

/// How long the quoted words at the start of `s` are (a line at a time).
fn quoted(s: &str) -> usize {
    let q = s.chars().next().unwrap_or('"');
    let mut skip = false;
    for (i, c) in s.char_indices().skip(1) {
        if skip {
            skip = false;
        } else if c == '\\' {
            skip = true;
        } else if c == q {
            return i + c.len_utf8();
        }
    }
    s.len()
}

fn closed(w: &str) -> bool {
    let w = w.trim_start_matches(|c: char| c.is_alphabetic());
    w.len() >= 2 && quoted(w) == w.len() && w.ends_with(w.chars().next().unwrap_or('"')) && !w.ends_with("\\\"")
}

/// One line cut into its pieces (put together again, they are the line).
pub fn colours(line: &str) -> Vec<(Kind, &str)> {
    let mut out: Vec<(Kind, &str)> = Vec::new();
    let mut i = 0;
    let mut made = false;
    while i < line.len() {
        let rest = &line[i..];
        let c = rest.chars().next().unwrap_or(' ');
        let (kind, n) = if c == '#' {
            (Kind::Note, rest.len())
        } else if c == '"' || c == '\'' {
            (Kind::Words, quoted(rest))
        } else if c.is_alphabetic() || c == '_' {
            let n = rest.find(|c: char| !c.is_alphanumeric() && c != '_').unwrap_or(rest.len());
            let w = &rest[..n];
            if matches!(w, "f" | "F" | "r" | "R" | "b") && rest[n..].starts_with(['"', '\'']) {
                (Kind::Words, n + quoted(&rest[n..]))
            } else if std::mem::take(&mut made) {
                (Kind::Made, n)
            } else if ORDERS.contains(&w) {
                made = w == "def" || w == "class";
                (Kind::Order, n)
            } else if KNOWN.contains(&w) && !line[..i].ends_with('.') {
                (Kind::Known, n)
            } else {
                (Kind::Plain, n)
            }
        } else if c.is_ascii_digit() {
            (Kind::Number, rest.find(|c: char| !c.is_ascii_alphanumeric() && c != '.' && c != '_').unwrap_or(rest.len()))
        } else {
            (Kind::Plain, c.len_utf8())
        };
        match out.last_mut() {
            Some((k, w)) if *k == Kind::Plain && kind == Kind::Plain => *w = &line[i - w.len()..i + n],
            _ => out.push((kind, &rest[..n])),
        }
        i += n;
    }
    out
}

/// The line without the note at its end.
pub fn without_note(line: &str) -> &str {
    let mut n = 0;
    for (k, w) in colours(line) {
        if k == Kind::Note {
            break;
        }
        n += w.len();
    }
    &line[..n]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(e: &mut Editor, s: &str) {
        for c in s.chars() {
            if c == '\n' { e.enter() } else { e.letter(c) }
        }
    }

    #[test]
    fn writes_python_for_you() {
        let mut e = Editor::new("");
        write(&mut e, "for i in range(3):\nprint(f\"hé {i}\")\nx");
        assert_eq!(e.text, "for i in range(3):\n    print(f\"hé {i}\")\n    x");
        e.back(false);
        e.back(false);
        write(&mut e, "done = \"it's\"");
        assert!(e.text.ends_with("\ndone = \"it's\""), "{}", e.text);
        assert_eq!(e.place(e.caret), (2, 13));
    }

    #[test]
    fn undo_and_blocks() {
        let mut e = Editor::new("a\nb\n\nc");
        e.all();
        e.tab(false);
        assert_eq!(e.text, "    a\n    b\n\n    c");
        e.tab(true);
        assert_eq!(e.text, "a\nb\n\nc");
        assert!(e.undo() && e.undo());
        assert_eq!(e.text, "a\nb\n\nc");
        assert!(e.redo());
        assert_eq!(e.text, "    a\n    b\n\n    c");
        write(&mut e, "word");
        e.undo();
        assert!(!e.text.contains("w"));
        let mut e = Editor::new("héé + 1");
        e.back(true);
        assert_eq!(e.text, "héé + ");
        e.go(Go::Home, false, 0);
        e.delete(true);
        assert_eq!(e.text, "+ ");
        let mut e = Editor::new("é  x");
        e.go(Go::Home, false, 0);
        e.tab(true);
        assert_eq!(e.text, "é  x");
    }

    #[test]
    fn up_and_down_keep_the_column() {
        let mut e = Editor::new("abcdef\nx\nabcdef");
        e.go(Go::Up, false, 1);
        assert_eq!(e.place(e.caret), (1, 1));
        e.go(Go::Up, false, 1);
        assert_eq!(e.place(e.caret), (0, 6));
    }

    #[test]
    fn knows_the_pieces() {
        let line = "def go(n): return \"a # b\" + str(3.5)  # note";
        let c = colours(line);
        assert_eq!(c.iter().map(|x| x.1).collect::<String>(), line);
        for (k, w) in [(Kind::Order, "def"), (Kind::Made, "go"), (Kind::Words, "\"a # b\""), (Kind::Known, "str"), (Kind::Number, "3.5"), (Kind::Note, "# note")] {
            assert!(c.contains(&(k, w)), "{w}: {c:?}");
        }
        assert_eq!(without_note("x = 1 # y"), "x = 1 ");
    }
}
