//! Kleiner Rechner, um Rechenaufgaben per Code nachzurechnen.
//!
//! Erlaubt: Zahlen (Dezimalpunkt oder -komma), `+ - * / ^`, Klammern,
//! Vorzeichen-Minus. Auch `×`, `·`, `÷` und `:` werden verstanden.
//! Keine Variablen, keine Funktionen – das Modell soll den Rechenweg mit
//! den Zahlen aus der Aufgabe hinschreiben.

/// Rechnet einen Ausdruck aus. Fehlertext ist für Menschen gedacht.
pub fn eval(expr: &str) -> Result<f64, String> {
    let tokens = tokenize(expr)?;
    if tokens.is_empty() {
        return Err("leerer Ausdruck".into());
    }
    let mut p = P { t: &tokens, i: 0 };
    let v = p.expr()?;
    if p.i != tokens.len() {
        return Err("unerwartetes Zeichen nach dem Ausdruck".into());
    }
    if !v.is_finite() {
        return Err("Ergebnis ist keine endliche Zahl".into());
    }
    Ok(v)
}

/// Stimmen berechneter und angegebener Wert überein? Toleranz für
/// Rundung: 0,01 absolut oder 0,1 % relativ.
pub fn matches(computed: f64, stated: f64) -> bool {
    let d = (computed - stated).abs();
    d <= 0.01 || d <= computed.abs() * 0.001
}

/// Zahl auf Deutsch, höchstens 4 Nachkommastellen, ohne Nullen am Ende.
pub fn format_de(v: f64) -> String {
    let s = format!("{v:.4}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    let s = if s == "-0" { "0" } else { s };
    s.replace('.', ",")
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Tok {
    Num(f64),
    Op(char),
    Open,
    Close,
}

fn tokenize(s: &str) -> Result<Vec<Tok>, String> {
    let mut out = Vec::new();
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        match c {
            ' ' | '\t' | '\u{a0}' => i += 1,
            '0'..='9' | '.' | ',' => {
                let start = i;
                while i < chars.len() && matches!(chars[i], '0'..='9' | '.' | ',') {
                    i += 1;
                }
                let lit: String = chars[start..i].iter().collect();
                let norm = lit.replace(',', ".");
                let v: f64 = norm
                    .parse()
                    .map_err(|_| format!("„{lit}“ ist keine Zahl"))?;
                out.push(Tok::Num(v));
            }
            '+' | '-' | '*' | '/' | '^' => {
                out.push(Tok::Op(c));
                i += 1;
            }
            '−' => {
                out.push(Tok::Op('-'));
                i += 1;
            }
            '×' | '·' => {
                out.push(Tok::Op('*'));
                i += 1;
            }
            '÷' | ':' => {
                out.push(Tok::Op('/'));
                i += 1;
            }
            '(' => {
                out.push(Tok::Open);
                i += 1;
            }
            ')' => {
                out.push(Tok::Close);
                i += 1;
            }
            other => return Err(format!("Zeichen „{other}“ ist nicht erlaubt")),
        }
    }
    Ok(out)
}

struct P<'a> {
    t: &'a [Tok],
    i: usize,
}

impl P<'_> {
    fn peek(&self) -> Option<Tok> {
        self.t.get(self.i).copied()
    }

    // expr = term (('+' | '-') term)*
    fn expr(&mut self) -> Result<f64, String> {
        let mut v = self.term()?;
        while let Some(Tok::Op(op @ ('+' | '-'))) = self.peek() {
            self.i += 1;
            let r = self.term()?;
            v = if op == '+' { v + r } else { v - r };
        }
        Ok(v)
    }

    // term = factor (('*' | '/') factor)*
    fn term(&mut self) -> Result<f64, String> {
        let mut v = self.factor()?;
        while let Some(Tok::Op(op @ ('*' | '/'))) = self.peek() {
            self.i += 1;
            let r = self.factor()?;
            if op == '*' {
                v *= r;
            } else {
                if r == 0.0 {
                    return Err("Division durch 0".into());
                }
                v /= r;
            }
        }
        Ok(v)
    }

    // factor = '-' factor | '+' factor | power   (also -2^2 = -(2^2))
    fn factor(&mut self) -> Result<f64, String> {
        match self.peek() {
            Some(Tok::Op('-')) => {
                self.i += 1;
                Ok(-self.factor()?)
            }
            Some(Tok::Op('+')) => {
                self.i += 1;
                self.factor()
            }
            _ => self.power(),
        }
    }

    // power = primary ('^' factor)?   (rechtsassoziativ)
    fn power(&mut self) -> Result<f64, String> {
        let base = self.primary()?;
        if let Some(Tok::Op('^')) = self.peek() {
            self.i += 1;
            let exp = self.factor()?;
            return Ok(base.powf(exp));
        }
        Ok(base)
    }

    fn primary(&mut self) -> Result<f64, String> {
        match self.peek() {
            Some(Tok::Num(v)) => {
                self.i += 1;
                Ok(v)
            }
            Some(Tok::Open) => {
                self.i += 1;
                let v = self.expr()?;
                if self.peek() != Some(Tok::Close) {
                    return Err("schließende Klammer fehlt".into());
                }
                self.i += 1;
                Ok(v)
            }
            _ => Err("Zahl oder Klammer erwartet".into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evaluates_with_precedence() {
        assert_eq!(eval("2 + 3 * 4").unwrap(), 14.0);
        assert_eq!(eval("(2 + 3) * 4").unwrap(), 20.0);
        assert_eq!(eval("2 ^ 3 ^ 2").unwrap(), 512.0);
        assert_eq!(eval("-2 ^ 2").unwrap(), -4.0);
        assert_eq!(eval("2 ^ -1").unwrap(), 0.5);
        assert_eq!(eval("10 - 4 - 3").unwrap(), 3.0);
        assert_eq!(eval("100 / 4 / 5").unwrap(), 5.0);
        assert_eq!(eval("2400 * 0,19").unwrap(), 456.0);
        assert_eq!(eval("3 × 4 ÷ 2 · 5").unwrap(), 30.0);
        assert_eq!(eval("8 : 2").unwrap(), 4.0);
    }

    #[test]
    fn rejects_garbage() {
        assert!(eval("").is_err());
        assert!(eval("2 +").is_err());
        assert!(eval("(1 + 2").is_err());
        assert!(eval("1 / 0").is_err());
        assert!(eval("x * 2").is_err());
        assert!(eval("1.234,5").is_err());
        assert!(eval("2 3").is_err());
        assert!(eval("sqrt(4)").is_err());
    }

    #[test]
    fn tolerance_and_format() {
        assert!(matches(33.3333, 33.33));
        assert!(matches(456.0, 456.0));
        assert!(!matches(456.0, 465.0));
        assert!(matches(100_000.0, 100_050.0));
        assert_eq!(format_de(456.0), "456");
        assert_eq!(format_de(33.333_333), "33,3333");
        assert_eq!(format_de(0.5), "0,5");
        assert_eq!(format_de(-0.00001), "0");
    }
}
