//! Numbers as people type them into the fields.

/// `text` with full-width digits and signs as plain ones, and without the spaces and apostrophes that
/// part a number's thousands.
pub fn plain(text: &str) -> String {
    text.trim()
        .chars()
        .filter_map(|c| match c {
            '\u{ff01}'..='\u{ff5e}' => char::from_u32(u32::from(c) - 0xfee0),
            '\u{3002}' => Some('.'),
            '\u{3001}' => Some(','),
            '\u{2212}' | '\u{2012}' | '\u{2013}' => Some('-'),
            '\'' | '\u{2019}' => None,
            c if c.is_whitespace() => None,
            c => Some(c),
        })
        .collect()
}

/// The number typed, whichever sign its thousands and its decimals are parted by:
/// - a point and a comma both: the last of them is the decimal sign ("1,200.5", "1.200,5");
/// - commas alone part thousands where every one has three digits after it and one to three, not a
///   lone 0, are before the first ("1,200" is 1200, "0,125" an eighth); else a single one is the decimal
///   sign ("1,5");
/// - a single point is the decimal sign ("1.200" is 1.2); several part thousands.
///
/// None for anything else.
pub fn number(text: &str) -> Option<f64> {
    let t = plain(text);
    let (points, commas) = (t.matches('.').count(), t.matches(',').count());
    let t = match (points, commas) {
        (_, 0) if points < 2 => t,
        (0, _) if in_thousands(&t, ',') => t.replace(',', ""),
        (0, 1) => t.replace(',', "."),
        (_, 0) if in_thousands(&t, '.') => t.replace('.', ""),
        (0, _) | (_, 0) => return None,
        _ => {
            let at = t.rfind(['.', ','])?;
            let (whole, rest) = t.split_at(at);
            let decimal = rest.chars().next()?;
            let thousands = if decimal == '.' { ',' } else { '.' };
            if !in_thousands(whole, thousands) {
                return None;
            }
            format!("{}{}", whole.replace(thousands, ""), rest.replace(decimal, "."))
        }
    };
    t.parse::<f64>().ok().filter(|v| v.is_finite())
}

/// [`number`], its unit typed along or not.
pub fn number_in(text: &str, unit: &str) -> Option<f64> {
    number(plain(text).trim_end_matches(unit))
}

/// Whether `t`'s whole part is parted by `sign` as thousands are.
fn in_thousands(t: &str, sign: char) -> bool {
    let mut parts = t.trim_start_matches(['+', '-']).split(sign);
    let digits = |p: &str| p.bytes().all(|b| b.is_ascii_digit());
    let first = parts.next().unwrap_or("");
    (1..=3).contains(&first.len())
        && digits(first)
        && !first.starts_with('0')
        && parts.all(|p| p.len() == 3 && digits(p))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_read_as_people_type_them() {
        for (text, is) in [
            ("1200", 1200.0),
            ("1,200", 1200.0),
            ("1,234,567", 1_234_567.0),
            ("-1,200", -1200.0),
            ("1,5", 1.5),
            ("12,25", 12.25),
            ("0,125", 0.125),
            ("1,2345", 1.2345),
            ("1234,567", 1234.567),
            (",5", 0.5),
            ("1.5", 1.5),
            ("1.200", 1.2),
            ("1.234.567", 1_234_567.0),
            ("1,200.5", 1200.5),
            ("1.200,5", 1200.5),
            ("1 200", 1200.0),
            ("1\u{a0}200,5", 1200.5),
            ("1'200", 1200.0),
            (" 12 ", 12.0),
            ("１２００", 1200.0),
            ("１，２００", 1200.0),
            ("１．５", 1.5),
            ("－３", -3.0),
            ("\u{2212}3", -3.0),
        ] {
            assert_eq!(number(text), Some(is), "{text:?}");
        }
        for text in ["", "-", "px", "1,2,3", "1,20,300", "1.2.3", "1,200,5.0", "1.5,200.5", "inf", "nan"] {
            assert_eq!(number(text), None, "{text:?}");
        }
        assert_eq!(
            (number_in("50 %", "%"), number_in("５０％", "%"), number_in("350 dpi", "dpi")),
            (Some(50.0), Some(50.0), Some(350.0))
        );
    }
}
