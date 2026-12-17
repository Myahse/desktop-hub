/**
 * The search field's calculator: + − × ÷ % ^ and parentheses, with "," or "." as
 * the decimal mark. A small parser, never eval. Returns null when the text is not
 * a sum (a plain number or a word is not).
 */
export function calculate(input: string): string | null {
  const text = input.replace(/\s+/g, "").replace(/×/g, "*").replace(/÷/g, "/").replace(/,/g, ".");
  if (!/^[\d.+\-*/%^()]+$/.test(text) || !/\d/.test(text) || !/[+\-*/%^]/.test(text.replace(/^-/, ""))) {
    return null;
  }
  let pos = 0;

  const peek = () => text[pos];
  const eat = (ch: string) => {
    if (text[pos] === ch) {
      pos += 1;
      return true;
    }
    return false;
  };

  function number(): number {
    const start = pos;
    while (pos < text.length && /[\d.]/.test(text[pos])) pos += 1;
    const value = Number(text.slice(start, pos));
    if (start === pos || Number.isNaN(value)) throw new Error("number");
    return value;
  }

  function atom(): number {
    if (eat("-")) return -atom();
    if (eat("+")) return atom();
    if (eat("(")) {
      const value = sum();
      if (!eat(")")) throw new Error("paren");
      return value;
    }
    const value = number();
    // "50%" alone means 0.5.
    if (peek() === "%" && !/[\d(]/.test(text[pos + 1] ?? "")) {
      pos += 1;
      return value / 100;
    }
    return value;
  }

  function power(): number {
    const base = atom();
    if (eat("^")) return base ** power();
    return base;
  }

  function product(): number {
    let value = power();
    for (;;) {
      if (eat("*")) value *= power();
      else if (eat("/")) value /= power();
      else if (eat("%")) value %= power();
      else return value;
    }
  }

  function sum(): number {
    let value = product();
    for (;;) {
      if (eat("+")) value += product();
      else if (eat("-")) value -= product();
      else return value;
    }
  }

  try {
    const value = sum();
    if (pos !== text.length || !Number.isFinite(value)) return null;
    const rounded = Math.round(value * 1e10) / 1e10;
    return rounded.toLocaleString(undefined, { maximumFractionDigits: 10, useGrouping: false });
  } catch {
    return null;
  }
}
