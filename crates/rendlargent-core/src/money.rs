//! Montants : toujours des centimes entiers (`i64`), jamais de nombres à virgule.

/// Plus grand montant accepté pour une opération (100 millions d'euros) :
/// protège contre une faute de frappe et contre tout dépassement.
pub const MAX: i64 = 10_000_000_000;

/// Lit un montant tapé à la main : « 12 », « 12,5 », « 1 234,56 € », « 1234.56 »,
/// « 1.234,56 ». Refuse ce qui est ambigu plutôt que de deviner.
pub fn parse(text: &str) -> Result<i64, String> {
    let s: String = text
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '€' && *c != '\'')
        .collect();
    if s.is_empty() {
        return Err("Indiquez un montant.".into());
    }
    if s.starts_with('-') || s.starts_with('−') {
        return Err("Le montant ne peut pas être négatif.".into());
    }
    if !s
        .chars()
        .all(|c| c.is_ascii_digit() || c == ',' || c == '.')
    {
        return Err("Montant illisible. Exemple : 1 234,56".into());
    }
    let (whole, cents) = match (s.matches(',').count(), s.matches('.').count()) {
        (0, 0) => (s.clone(), String::new()),
        (1, 0) => split(&s, ','),
        (0, 1) => split(&s, '.'),
        // « 1.234,56 » : le point sépare les milliers.
        (1, _) => {
            let (w, c) = split(&s, ',');
            if c.contains('.') || !groups_of_three(&w) {
                return Err("Montant illisible. Exemple : 1 234,56".into());
            }
            (w.replace('.', ""), c)
        }
        _ => return Err("Montant illisible. Exemple : 1 234,56".into()),
    };
    if whole.is_empty() && cents.is_empty() {
        return Err("Montant illisible. Exemple : 1 234,56".into());
    }
    if cents.len() > 2 {
        return Err("Deux chiffres au plus après la virgule.".into());
    }
    let too_big = || "Ce montant est trop élevé.".to_string();
    let w: i64 = if whole.is_empty() {
        0
    } else {
        whole.parse().map_err(|_| too_big())?
    };
    let c: i64 = match cents.len() {
        0 => 0,
        1 => cents.parse::<i64>().unwrap_or(0) * 10,
        _ => cents.parse().unwrap_or(0),
    };
    let total = w
        .checked_mul(100)
        .and_then(|v| v.checked_add(c))
        .ok_or_else(too_big)?;
    if total > MAX {
        return Err(too_big());
    }
    Ok(total)
}

fn split(s: &str, sep: char) -> (String, String) {
    let (a, b) = s.split_once(sep).unwrap_or((s, ""));
    (a.to_string(), b.to_string())
}

fn groups_of_three(s: &str) -> bool {
    let mut parts = s.split('.');
    let first = parts.next().unwrap_or("");
    (1..=3).contains(&first.len()) && parts.all(|p| p.len() == 3)
}

/// « 1234,56 » : écriture simple, pour les exports.
pub fn plain(cents: i64) -> String {
    let sign = if cents < 0 { "-" } else { "" };
    let a = cents.unsigned_abs();
    format!("{sign}{},{:02}", a / 100, a % 100)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lit_les_ecritures_courantes() {
        for (t, v) in [
            ("12", 1200),
            ("12,5", 1250),
            ("12,05", 1205),
            ("12.05", 1205),
            ("1 234,56 €", 123456),
            ("1\u{202f}234,56\u{a0}€", 123456),
            ("1.234,56", 123456),
            ("1.234.567,8", 123456780),
            (",5", 50),
            ("0", 0),
            ("12,", 1200),
        ] {
            assert_eq!(parse(t), Ok(v), "{t}");
        }
    }

    #[test]
    fn refuse_ce_qui_est_faux_ou_ambigu() {
        for t in [
            "",
            " ",
            "abc",
            "-5",
            "1,2,3",
            "1.234",
            "12,345",
            "1,234.56",
            "1.23,45",
            ",",
            "12e3",
            "99999999999999999999",
            "100000001",
        ] {
            assert!(parse(t).is_err(), "{t} aurait dû être refusé");
        }
    }

    #[test]
    fn ecrit_les_centimes() {
        assert_eq!(plain(123456), "1234,56");
        assert_eq!(plain(-5), "-0,05");
    }
}
