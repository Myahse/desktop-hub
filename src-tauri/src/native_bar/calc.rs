//! The search field's calculator (same rules as src/shell/dock/bar/calc.ts):
//! + − × ÷ % ^ and parentheses, "," or "." as the decimal mark. A small parser,
//! never eval. None when the text is not a sum (a plain number or a word is not).

pub fn calculate(input: &str) -> Option<String> {
    let text: String = input
        .chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| match c {
            '×' => '*',
            '÷' => '/',
            ',' => '.',
            c => c,
        })
        .collect();
    if text.is_empty() || !text.chars().all(|c| c.is_ascii_digit() || ".+-*/%^()".contains(c)) {
        return None;
    }
    if !text.chars().any(|c| c.is_ascii_digit()) {
        return None;
    }
    let body = text.strip_prefix('-').unwrap_or(&text);
    if !body.chars().any(|c| "+-*/%^".contains(c)) {
        return None;
    }
    let mut p = Parser { s: text.as_bytes(), pos: 0 };
    let value = p.sum()?;
    if p.pos != p.s.len() || !value.is_finite() {
        return None;
    }
    let rounded = (value * 1e10).round() / 1e10;
    let mut out = format!("{rounded}");
    if out.contains('.') {
        out = out.trim_end_matches('0').trim_end_matches('.').to_string();
    }
    Some(out)
}

struct Parser<'a> {
    s: &'a [u8],
    pos: usize,
}

impl Parser<'_> {
    fn peek(&self) -> Option<u8> {
        self.s.get(self.pos).copied()
    }

    fn eat(&mut self, c: u8) -> bool {
        if self.peek() == Some(c) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn number(&mut self) -> Option<f64> {
        let start = self.pos;
        while matches!(self.peek(), Some(b'0'..=b'9') | Some(b'.')) {
            self.pos += 1;
        }
        std::str::from_utf8(&self.s[start..self.pos]).ok()?.parse().ok()
    }

    fn atom(&mut self) -> Option<f64> {
        if self.eat(b'-') {
            return Some(-self.atom()?);
        }
        if self.eat(b'+') {
            return self.atom();
        }
        if self.eat(b'(') {
            let v = self.sum()?;
            return if self.eat(b')') { Some(v) } else { None };
        }
        let v = self.number()?;
        // "50%" alone means 0.5.
        if self.peek() == Some(b'%') && !matches!(self.s.get(self.pos + 1), Some(b'0'..=b'9') | Some(b'(')) {
            self.pos += 1;
            return Some(v / 100.0);
        }
        Some(v)
    }

    fn power(&mut self) -> Option<f64> {
        let base = self.atom()?;
        if self.eat(b'^') {
            return Some(base.powf(self.power()?));
        }
        Some(base)
    }

    fn product(&mut self) -> Option<f64> {
        let mut v = self.power()?;
        loop {
            if self.eat(b'*') {
                v *= self.power()?;
            } else if self.eat(b'/') {
                v /= self.power()?;
            } else if self.eat(b'%') {
                v %= self.power()?;
            } else {
                return Some(v);
            }
        }
    }

    fn sum(&mut self) -> Option<f64> {
        let mut v = self.product()?;
        loop {
            if self.eat(b'+') {
                v += self.product()?;
            } else if self.eat(b'-') {
                v -= self.product()?;
            } else {
                return Some(v);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::calculate;

    #[test]
    fn sums() {
        assert_eq!(calculate("12*4").as_deref(), Some("48"));
        assert_eq!(calculate("1,5 + 2").as_deref(), Some("3.5"));
        assert_eq!(calculate("2^10").as_deref(), Some("1024"));
        assert_eq!(calculate("(1+2)*3").as_deref(), Some("9"));
        assert_eq!(calculate("200*15%").as_deref(), Some("30"));
        assert_eq!(calculate("10/4").as_deref(), Some("2.5"));
    }

    #[test]
    fn not_sums() {
        assert_eq!(calculate("42"), None);
        assert_eq!(calculate("-42"), None);
        assert_eq!(calculate("chrome"), None);
        assert_eq!(calculate("1+"), None);
    }
}
