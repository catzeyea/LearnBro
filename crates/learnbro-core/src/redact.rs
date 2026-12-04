//! Schwärzt Geheimnisse in Texten (Fehlermeldungen, Dumps).
//!
//! Zweite Verteidigungslinie: Tokens sollen gar nicht erst in Texte geraten.
//! Falls doch (z.B. eine URL in einer Fehlermeldung), werden die Werte von
//! `token=`, `wstoken=`, `privatetoken=` und `password=` durch `***` ersetzt.

const KEYS: &[&str] = &["wstoken=", "privatetoken=", "token=", "password="];

/// Ersetzt die Werte bekannter Geheimnis-Parameter durch `***`.
pub fn redact(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    'outer: while !rest.is_empty() {
        for key in KEYS {
            if let Some(stripped) = strip_prefix_ci(rest, key) {
                // nur am Wortanfang (nach ?, &, Leerzeichen, Anfang, Anführungszeichen)
                let prev = out.chars().last();
                if prev.is_none_or(|c| matches!(c, '?' | '&' | ' ' | '"' | '\'' | '(' | '\n')) {
                    out.push_str(&rest[..key.len()]);
                    out.push_str("***");
                    let end = stripped
                        .find(['&', ' ', '"', '\'', ')', '\n', '#'])
                        .unwrap_or(stripped.len());
                    rest = &stripped[end..];
                    continue 'outer;
                }
            }
        }
        let ch = rest.chars().next().unwrap_or_default();
        out.push(ch);
        rest = &rest[ch.len_utf8()..];
    }
    out
}

fn strip_prefix_ci<'a>(s: &'a str, prefix: &str) -> Option<&'a str> {
    if s.len() >= prefix.len()
        && s.is_char_boundary(prefix.len())
        && s[..prefix.len()].eq_ignore_ascii_case(prefix)
    {
        Some(&s[prefix.len()..])
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_tokens_in_urls() {
        let s = "https://m.example/pluginfile.php/1/a.pdf?forcedownload=1&token=abc123def";
        assert_eq!(
            redact(s),
            "https://m.example/pluginfile.php/1/a.pdf?forcedownload=1&token=***"
        );
        assert_eq!(
            redact("x?wstoken=geheim&wsfunction=f"),
            "x?wstoken=***&wsfunction=f"
        );
    }

    #[test]
    fn redacts_password_and_keeps_rest() {
        assert_eq!(
            redact("username=alek&password=pw!&service=x"),
            "username=alek&password=***&service=x"
        );
    }

    #[test]
    fn leaves_normal_text_alone() {
        let s = "Kein Geheimnis hier – Umlaute äöü, mytoken ist ein Wort";
        assert_eq!(redact(s), s);
    }
}
