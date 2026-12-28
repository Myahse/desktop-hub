//! What went wrong, in words a beginner understands: what Python means, and where to look.

use super::editor::{colours, without_note, Kind, KNOWN};
use super::lessons::Step;
use super::run::{End, Oops, Verdict};

/// How many letters have to change to make one word of the other.
fn far(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut old = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let next = (old + (ca != *cb) as usize).min(row[j] + 1).min(row[j + 1] + 1);
            old = std::mem::replace(&mut row[j + 1], next);
        }
    }
    row[b.len()]
}

/// The name you probably meant.
fn near(name: &str, code: &str) -> Option<String> {
    let mine = code.lines().flat_map(colours).filter(|(k, _)| matches!(k, Kind::Plain | Kind::Made)).flat_map(|(_, w)| w.split(|c: char| !c.is_alphanumeric() && c != '_')).filter(|w| w.chars().next().is_some_and(|c| c.is_alphabetic()));
    let all = mine.chain(KNOWN.iter().copied()).chain(["True", "False", "None"]);
    all.filter(|w| *w != name)
        .map(|w| (if w.eq_ignore_ascii_case(name) { 0 } else { far(w, name) }, w))
        .filter(|(d, w)| *d <= if w.len() <= 4 { 1 } else { 2 } && name.len() > 1)
        .min_by_key(|x| x.0)
        .map(|x| x.1.to_string())
}

fn between(s: &str) -> &str {
    s.split('\'').nth(1).unwrap_or("")
}

/// An error, explained. One or two sentences; the line is said apart.
pub fn error(o: &Oops, code: &str) -> String {
    let line = o.line.and_then(|n| code.lines().nth(n.saturating_sub(1))).unwrap_or("").trim();
    let m = o.msg.as_str();
    let has = |w: &str| m.contains(w);
    match o.kind.as_str() {
        "SyntaxError" if has("unterminated string") || has("EOL while scanning") => "Some words open with a quote that never closes. Put the missing quote at the end of the words.".into(),
        "SyntaxError" if has("unterminated triple") => "Three quotes open a long text, and three quotes have to close it.".into(),
        "SyntaxError" if has("was never closed") => format!("The bracket {} is opened but never closed. Look where its partner belongs.", between(m)),
        "SyntaxError" if has("unmatched") => format!("There is a {} too many, or its opening partner is missing.", between(m)),
        "SyntaxError" if has("does not match") => "Two brackets don't belong together: one kind opens, another kind closes.".into(),
        "SyntaxError" if has("expected ':'") => "A colon : is missing at the end of this line. if, else, for, while and def all need one.".into(),
        "SyntaxError" if has("Missing parentheses") => "print needs round brackets around what it shows: print(\"...\")".into(),
        "SyntaxError" if has("instead of '='") || has("cannot assign to") && ["if", "elif", "while"].iter().any(|w| line.starts_with(w)) => "One = puts something in a box. To ask whether two things are the same, write two: ==".into(),
        "SyntaxError" if has("cannot assign to") => "On the left of = there must be the name of a box, and only that. What goes into it stands on the right.".into(),
        "SyntaxError" if has("forgot a comma") => "Two things stand next to each other with nothing between them. A comma is missing, or a quote around your words.".into(),
        "SyntaxError" if has("invalid character") => format!("Python doesn't know the sign {}. It often comes from copying out of a document: type it again yourself.", between(m)),
        "SyntaxError" if has("unexpected EOF") => "The program stops in the middle of something. Usually a closing bracket is missing.".into(),
        "SyntaxError" if has("'return' outside") => "return only works inside a function. Push the line to the right, under its def.".into(),
        "SyntaxError" if has("outside loop") => "break and continue only work inside a for or a while.".into(),
        "SyntaxError" if has("f-string") => "Something is wrong in the hole of your f\"...\". Between { and } there must be a name or a small sum.".into(),
        "SyntaxError" if has("decimal literal") || has("leading zeros") => "A number is written in a way Python can't read. A name can't start with a digit, and a number can't start with 0.".into(),
        "SyntaxError" if ["if", "elif", "else", "for", "while", "def"].iter().any(|w| line.split([' ', '(']).next() == Some(*w)) && !super::editor::without_note(line).trim_end().ends_with(':') => "A colon : is missing at the end of this line.".into(),
        "SyntaxError" if line.split_whitespace().next().is_some_and(|w| matches!(w, "else:" | "elif" | "else")) => "This else or elif doesn't find its if. It has to stand exactly under it, just as far from the left.".into(),
        "SyntaxError" => "Python can't read this line. Look for a missing quote, bracket, comma or colon, here or at the end of the line above.".into(),
        "IndentationError" if has("expected an indented block") => "After a line that ends with a colon, the next one has to be pushed to the right, by four spaces. The Tab key does that.".into(),
        "IndentationError" if has("unexpected indent") => "This line is pushed to the right, but nothing above it asks for that. Take away the spaces in front.".into(),
        "IndentationError" | "TabError" => "This line isn't as far from the left as the lines it belongs to. Lines of the same group must start exactly under each other.".into(),
        "UnboundLocalError" => format!("Inside a function you use {} before putting something in it. Give it a start value in the function, or hand it over between the brackets.", between(m)),
        "NameError" => {
            let n = between(m);
            match near(n, code) {
                Some(w) if w.eq_ignore_ascii_case(n) => format!("Capitals count: write {w}, not {n}."),
                Some(w) => format!("Python doesn't know {n}. Did you mean {w}?"),
                None => format!("Python doesn't know {n}. If it is a word to show, it needs quotes. If it is a box, put something in it first, on a line above."),
            }
        }
        "TypeError" if has("can only concatenate str") || has("unsupported operand") && has("'str'") => "You are mixing words and a number. Turn the words into a number with int( ), or the number into words with str( ). In a print, a comma works too.".into(),
        "TypeError" if has("not supported between") => "Words and numbers can't be compared. What input gives you is words: put int( ) around it.".into(),
        "TypeError" if has("not all arguments converted") => "The % sign works on numbers, and here it got words. What input gives you is words: put int( ) around it.".into(),
        "TypeError" if has("NoneType") => "Something here is empty (None). Often a function that uses print where it should use return.".into(),
        "TypeError" if has("missing") && has("argument") => "This function needs more between its brackets than you gave it.".into(),
        "TypeError" if has("positional argument") => "You gave this function more than it takes. Compare its brackets with those in its def line.".into(),
        "TypeError" if has("not callable") => "You use round brackets after something that isn't an order. Did you give a box the name of an order, like print or list? Or is a * or a comma missing?".into(),
        "TypeError" if has("indices must be") => "Between square brackets, a list wants a whole number.".into(),
        "TypeError" if has("not iterable") => "for needs something to walk through: a list, a word, or range(...) for a number.".into(),
        "TypeError" if has("not subscriptable") => "Square brackets only work on lists, words and dictionaries. This is something else.".into(),
        "ValueError" if has("invalid literal for int") || has("could not convert string") => {
            let got = m.rsplit(": ").next().unwrap_or("").trim_matches('\'');
            if got.trim().is_empty() { "It should become a number, but nothing was typed.".into() } else { format!("\"{got}\" can't be turned into a number.") }
        }
        "ValueError" if has("unpack") => "The names on the left and the things on the right aren't equally many.".into(),
        "ZeroDivisionError" => "Dividing by zero can't be done. Check what is in the box you divide by.".into(),
        "IndexError" => "The list isn't that long. Counting starts at 0, so the last one is number len(...) - 1.".into(),
        "KeyError" => format!("{m} isn't in the dictionary. Ask first with: if ... in ..."),
        "AttributeError" => format!("What stands before the dot doesn't have {}. Check the spelling, and what is really in that box.", m.rsplit('\'').nth(1).unwrap_or("that")),
        "ModuleNotFoundError" => format!("Python can't find {}. Check the spelling. Extra packages aren't used here, only what comes with Python.", between(m)),
        "RecursionError" => "The function calls itself again and again and never stops. It needs a case where it answers without calling itself.".into(),
        "MemoryError" => "It wanted more memory than it may use here. Something grows without end.".into(),
        "EOFError" => "It asked for something once more, but there was nothing left to type. Does input stand inside a loop that goes on too long?".into(),
        _ => format!("{}: {m}", o.kind),
    }
}

/// How a run ended, when it didn't end well.
pub fn end(e: &End, code: &str) -> Option<String> {
    Some(match e {
        End::Done => return None,
        End::Error(o) => error(o, code),
        End::Slow => "It ran for ten seconds without coming to an end, so I stopped it. Probably a while whose question stays true: does something change inside it?".into(),
        End::Much => "It writes and writes, so I stopped it. Probably a loop that never ends: does something change inside it?".into(),
        End::Stopped => "Stopped.".into(),
        End::Gone => "Python didn't answer. Try once more.".into(),
    })
}

/// The first line that isn't as it should be.
fn differs(got: &str, want: &str) -> String {
    let (g, w): (Vec<&str>, Vec<&str>) = (got.trim_end().lines().map(str::trim_end).collect(), want.trim_end().lines().map(str::trim_end).collect());
    let i = g.iter().zip(&w).take_while(|(a, b)| a == b).count();
    let nth = if w.len() > 1 { format!("Line {} of", i + 1) } else { String::new() };
    let head = |s: &str| if nth.is_empty() { format!("The result {s}") } else { format!("{nth} the result {s}") };
    match (g.get(i), w.get(i)) {
        (None, _) if g.is_empty() => "Nothing is shown yet. Is there a print, or a return, that Python reaches?".into(),
        (Some(a), Some(b)) if a.to_lowercase() == b.to_lowercase() => format!("{}: {b}\nLook at the capitals.", head("should be")),
        (Some(a), Some(b)) if a.split_whitespace().collect::<String>() == b.split_whitespace().collect::<String>() => format!("{}: {b}\nLook at the spaces.", head("should be")),
        (Some(a), Some(b)) => format!("{}: {b}\nYours says: {}", head("should be"), if a.is_empty() { "(an empty line)" } else { a }),
        (None, Some(b)) => format!("Something is missing at the end. The next line should be: {b}"),
        (Some(a), None) => format!("There is something too many. This shouldn't be there: {a}"),
        (None, None) => "It is almost right.".into(),
    }
}

/// What to say after a look at the step. None: it is done.
pub fn verdict(v: &Verdict, code: &str) -> Option<String> {
    let when = |typed: &str| if typed.is_empty() { String::new() } else { format!("I also tried it by typing {}. ", typed.lines().collect::<Vec<_>>().join(", then ")) };
    Some(match v {
        Verdict::Right => return None,
        Verdict::Missing(w) => format!("The result is right! But this step is about {}. Try it once more with that.", w.trim_end_matches('(')),
        Verdict::Other { want, .. } if want.is_empty() => "Show at least two lines about yourself.".into(),
        Verdict::Other { typed, got, want } => format!("{}{}", when(typed), differs(got, want)),
        Verdict::Broke { typed, end: e } => format!("{}{}", when(typed), end(e, code).unwrap_or_default()),
        Verdict::Unknown => "I couldn't check it just now. Press Run again.".into(),
    })
}

// —— Momo looks at the program ——

/// The boxes something is put in.
fn boxes(code: &str) -> Vec<&str> {
    code.lines().filter_map(|l| l.trim().split_once('=')).filter(|(_, r)| !r.starts_with('=')).map(|(n, _)| n.trim_end_matches(|c: char| "+-*/% ".contains(c))).filter(|n| !n.is_empty() && n.chars().all(|c| c.is_alphanumeric() || c == '_')).collect()
}

fn deep(l: &str) -> usize {
    l.len() - l.trim_start().len()
}

/// The last number of a range(...) in the line, when it is written out.
fn stops(l: &str) -> Option<i64> {
    let inside = l.split_once("range(")?.1.split_once(')')?.0;
    let mut parts = inside.split(',').map(str::trim);
    let (a, b, more) = (parts.next(), parts.next(), parts.next());
    if more.is_some() { None } else { b.or(a)?.parse().ok() }
}

/// A while that has nothing in it to end it: its question, and the box in it.
fn endless(code: &str) -> Option<(String, String)> {
    let lines: Vec<&str> = code.lines().map(without_note).collect();
    for (i, l) in lines.iter().enumerate() {
        let Some(ask) = l.trim().strip_prefix("while ").and_then(|q| q.trim_end().strip_suffix(':')) else { continue };
        let body: Vec<&str> = lines[i + 1..].iter().copied().take_while(|b| b.trim().is_empty() || deep(b) > deep(l)).collect();
        if body.iter().any(|b| matches!(b.trim().split([' ', '(']).next(), Some("break" | "return" | "exit"))) {
            continue;
        }
        let all = body.join("\n");
        let set = boxes(&all);
        let names: Vec<&str> = colours(ask).into_iter().filter(|x| x.0 == Kind::Plain).flat_map(|x| x.1.split(|c: char| !c.is_alphanumeric() && c != '_')).filter(|n| n.chars().next().is_some_and(char::is_alphabetic)).collect();
        // (a list can shrink or grow without an =)
        if let Some(n) = names.first() {
            if !names.iter().any(|n| set.contains(n) || all.contains(&format!("{n}."))) {
                return Some((ask.trim().into(), n.to_string()));
            }
        }
    }
    None
}

/// Lines that run, but never do what their writer meant.
fn traps(code: &str) -> Option<String> {
    for l in code.lines().map(without_note) {
        let l = l.trim();
        // if a == "x" or "y":
        if let Some(ask) = ["if ", "elif ", "while "].iter().find_map(|w| l.strip_prefix(w)).filter(|a| a.contains("==")) {
            if let Some(w) = ask.split(" or ").skip(1).map(|p| p.trim().trim_end_matches(':').trim()).find(|p| p.len() > 1 && p.starts_with(['"', '\'']) && p.ends_with(['"', '\'']) && !p.contains("==") && !p.contains(" in ")) {
                return Some(format!("or {w} alone is always true for Python. Say the whole question again after or: the box, == and {w}."));
            }
        }
        // names = names.append("x")
        if let Some((n, r)) = l.split_once('=').map(|(a, b)| (a.trim(), b.trim())) {
            for f in ["append", "sort", "remove", "reverse", "insert"] {
                if !n.is_empty() && r.starts_with(&format!("{n}.{f}(")) {
                    return Some(format!("{f} changes the list itself and gives nothing back. So {n} becomes None. Write only: {r}"));
                }
            }
        }
        // word.upper() on a line of its own
        for f in ["upper", "lower", "strip", "replace", "title", "capitalize"] {
            let whole = |s: &str| s.split_once('.').is_some_and(|(n, r)| !n.is_empty() && n.chars().all(|c| c.is_alphanumeric() || c == '_') && r.starts_with(&format!("{f}(")) && r.ends_with(')') && r.matches('(').count() == 1);
            if whole(l) {
                let n = l.split('.').next().unwrap_or("");
                return Some(format!("{f}() doesn't change {n}, it gives you a new word. Here nobody keeps it. Put it in the box: {n} = {l}"));
            }
        }
    }
    None
}

/// What he sees in the program itself. Only what can be told for sure.
pub fn look(code: &str, step: Option<&Step>, v: Option<&Verdict>) -> Option<String> {
    if let Some((ask, n)) = endless(code) {
        return Some(format!("Look at your while. It goes on as long as {ask}, but nothing inside it ever changes {n}. So it never ends."));
    }
    let mine = boxes(code);
    for l in code.lines() {
        for (_, w) in colours(l).into_iter().filter(|(k, w)| *k == Kind::Words && w.starts_with(['"', '\''])) {
            let hole = w.split_once('{').and_then(|x| x.1.split_once('}')).map(|x| x.0);
            if let Some(h) = hole.filter(|h| mine.contains(h)) {
                return Some(format!("There is a hole {{{h}}} in your words, but Python only fills holes when an f stands right before the quotes."));
            }
        }
    }
    if let Some(t) = traps(code) {
        return Some(t);
    }
    let Some(Verdict::Other { typed, got, want }) = v else { return None };
    let (g, w) = (got.trim(), want.trim());
    if g.lines().any(|l| l.trim() == "None") && !w.contains("None") {
        return Some("The result says None. That means your function gave nothing back: it needs a return. print only shows, it doesn't give back.".into());
    }
    if !typed.is_empty() && !typed.contains('\n') && g == typed.repeat(2) && g != w {
        return Some(format!("{g} is {typed} written two times. For Python, what you type is a word, not a number. int( ) around the input changes that."));
    }
    if let Some(s) = step {
        let ends: Vec<i64> = s.answer.lines().filter_map(stops).collect();
        if let Some(n) = code.lines().filter_map(stops).find(|n| !ends.contains(n) && ends.contains(&(n + 1))) {
            return Some(format!("range stops one before its end. Yours is told {n}, so the last number it gives is {}.", n - 1));
        }
    }
    if w.lines().count() == 1 && g.lines().count() > 1 && g.lines().next_back().map(str::trim) == Some(w) && code.lines().any(|l| deep(l) > 0 && l.trim().starts_with("print")) {
        return Some("The last line is right, but the others are too many. Your print stands inside the loop, so it shows something every turn. At the left edge, it waits until the loop is over.".into());
    }
    for l in code.lines().filter(|l| l.trim().starts_with("print")) {
        for (_, q) in colours(l).into_iter().filter(|x| x.0 == Kind::Words) {
            let q = q.trim_matches(['"', '\'']);
            if mine.contains(&q) && g.contains(q) {
                return Some(format!("You show the word {q}, not what is in the box {q}. The name of a box has no quotes around it."));
            }
        }
    }
    None
}

/// What Momo says when you ask him: what he sees, what went wrong, then the hints one by one.
pub fn momo(code: &str, step: Option<&Step>, note: Option<(bool, &str)>, v: Option<&Verdict>, asked: usize) -> String {
    if let Some((true, _)) = note {
        return match step {
            Some(_) => "It works! Before you go on, change one little thing and guess what happens. Then run it and see if you were right.".into(),
            None => "It works! Now change one thing and see what it does.".into(),
        };
    }
    let mut all: Vec<String> = look(code, step, v).into_iter().collect();
    if let (Some((_, n)), true) = (note, all.is_empty()) {
        all.push(format!("Read this slowly: {}", n.replace('\n', " ")));
    }
    match step {
        Some(s) => {
            if all.is_empty() && code.trim() == s.start.trim() {
                all.push("Look at the example first, and say in your own words what each line does. Then try. A wrong try breaks nothing.".into());
            }
            all.extend(s.hints.iter().map(|h| h.to_string()));
        }
        None if all.is_empty() => all.push("I see nothing strange. Press Run, then we look at what it says.".into()),
        None => {}
    }
    all.swap_remove(asked % all.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn say(kind: &str, msg: &str, code: &str, line: usize) -> String {
        error(&Oops { kind: kind.into(), msg: msg.into(), line: Some(line) }, code)
    }

    #[test]
    fn plain_words() {
        assert!(say("NameError", "name 'pritn' is not defined", "pritn(1)", 1).contains("Did you mean print"));
        assert!(say("NameError", "name 'Print' is not defined", "Print(1)", 1).contains("Capitals count"));
        assert!(say("NameError", "name 'Hello' is not defined", "print(Hello)", 1).contains("quotes"));
        assert!(say("NameError", "name 'scroe' is not defined", "score = 1\nprint(scroe)", 2).contains("score"));
        assert!(say("SyntaxError", "invalid syntax", "if a > 1  # x", 1).contains("colon"));
        assert!(say("ValueError", "invalid literal for int() with base 10: 'abc'", "", 1).starts_with("\"abc\""));
        assert_eq!(say("WeirdError", "boo", "", 1), "WeirdError: boo");
    }

    #[test]
    fn momo_sees_it() {
        let step = |id: &str| crate::code::lessons::all().find(|x| x.1.id == id).unwrap().1;
        let other = |typed: &'static str, got: &str, want: &str| Verdict::Other { typed, got: got.into(), want: want.into() };
        let see = |code: &str, id: &str, v: Verdict| look(code, Some(step(id)), Some(&v)).unwrap_or_default();
        assert!(see("pet = \"Momo\"\nprint(\"{pet} has\")", "fstring", other("", "{pet} has", "Momo has 4 paws")).contains("an f stands"));
        assert!(look("n = 5\nwhile n > 0:\n    print(n)\nprint(1)", None, None).unwrap().contains("changes n"));
        assert!(look("n = 5\nwhile n > 0:\n    print(n)\n    n -= 1", None, None).is_none());
        assert!(look("while True:\n    if input() == \"x\":\n        break", None, None).is_none());
        assert!(see("total = 0\nfor n in range(1, 100):\n    total = total + n\nprint(total)", "sum", other("", "4950", "5050")).contains("is 99"));
        assert!(see("total = 0\nfor n in range(1, 101):\n    total = total + n\n    print(total)", "sum", other("", "1\n3\n5050", "5050")).contains("inside the loop"));
        assert!(see("n = input()\nprint(n * 2)", "int", other("7", "77", "14")).contains("two times"));
        assert!(see("city = \"Paris\"\nprint(\"I live in\", \"city\")", "variable", other("", "I live in city", "I live in Paris")).contains("no quotes"));
        assert!(see("def area(w, h):\n    print(w * h)", "return", other("", "12\nNone", "12")).contains("return"));
        // he never says something of a right answer
        for (_, s) in crate::code::lessons::all() {
            assert_eq!(look(s.answer, Some(s), None), None, "{}", s.id);
        }
        // and there is always something to say
        for i in 0..6 {
            assert!(!momo(step("sum").start, Some(step("sum")), None, None, i).is_empty() && !momo("", None, None, None, i).is_empty());
        }
    }

    #[test]
    fn says_what_differs() {
        assert!(differs("hello, world!", "Hello, world!").contains("capitals"));
        assert!(differs("1\n2\n", "1\n3\n").starts_with("Line 2"));
        assert!(differs("", "x").contains("Nothing"));
        assert!(differs("1\n2\n3", "1\n2").contains("too many"));
        assert!(differs("1", "1\n2").contains("missing"));
    }

    #[test]
    fn momo_knows_the_traps() {
        for (code, word) in [
            ("if a == \"x\" or \"y\":\n    pass", "always true"),
            ("names = names.append(\"x\")", "gives nothing back"),
            ("word.upper()", "word = word.upper()"),
        ] {
            assert!(traps(code).unwrap_or_default().contains(word), "{code}");
        }
        for fine in ["if a == \"x\" or a == \"y\":", "if a == 1 or \"x\" in b:", "names.append(\"x\")", "word = word.upper()", "print(word.upper())", "new = names.copy()"] {
            assert_eq!(traps(fine), None, "{fine}");
        }
    }

    /// The messages of the Python that is here are known.
    #[test]
    fn knows_real_messages() {
        let Some(py) = crate::code::run::find() else { return };
        for (code, word) in [
            ("print(\"I found it)", "quote"),
            ("print(1", "bracket"),
            ("if 1 == 1\n    print(1)", "colon"),
            ("a = 1\nif a = 1:\n    pass", "two"),
            ("for i in range(3):\nprint(i)", "Tab"),
            ("  print(1)", "spaces in front"),
            ("print \"a\"", "round brackets"),
            ("print(\"a\" + 1)", "mixing"),
            ("print(input() > 3)", "compared"),
            ("print(input() % 2)", "int( )"),
            ("a = [1]\nprint(a[3])", "that long"),
            ("print({}['x'])", "dictionary"),
            ("int('a')", "number"),
            ("def f(a):\n    pass\nf()", "needs more"),
            ("for i in 5:\n    pass", "walk through"),
            ("print(1/0)", "zero"),
            ("import numpyy", "find numpyy"),
            ("def f():\n    return f()\nf()", "itself"),
        ] {
            let mut l = crate::code::run::Live::start(&py, code, "", false, || {}).unwrap();
            let s = loop {
                let s = l.seen();
                if s.asks {
                    l.answer("7");
                }
                if let Some(e) = s.end {
                    break end(&e, code).unwrap_or_default();
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            };
            assert!(s.contains(word), "{code:?}: {s}");
        }
    }
}
