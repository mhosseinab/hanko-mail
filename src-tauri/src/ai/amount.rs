//! Amounts of money as mail writes them, read exactly: whole numbers of the smallest part, never
//! floating point. What can be read two ways without a rule for it is not read at all.

use std::sync::LazyLock;

use regex::Regex;

const MOST_DIGITS: usize = 30;

/// The codes of ISO 4217 in use.
const CODES: &str = "AED AFN ALL AMD ANG AOA ARS AUD AWG AZN BAM BBD BDT BGN BHD BIF BMD BND BOB BRL BSD BTN BWP BYN BZD CAD CDF CHF CLP CNY COP CRC CUP CVE CZK DJF DKK DOP DZD EGP ERN ETB EUR FJD FKP GBP GEL GHS GIP GMD GNF GTQ GYD HKD HNL HTG HUF IDR ILS INR IQD IRR ISK JMD JOD JPY KES KGS KHR KMF KPW KRW KWD KYD KZT LAK LBP LKR LRD LSL LYD MAD MDL MGA MKD MMK MNT MOP MRU MUR MVR MWK MXN MYR MZN NAD NGN NIO NOK NPR NZD OMR PAB PEN PGK PHP PKR PLN PYG QAR RON RSD RUB RWF SAR SBD SCR SDG SEK SGD SHP SLE SOS SRD SSP STN SYP SZL THB TJS TMT TND TOP TRY TTD TWD TZS UAH UGX USD UYU UZS VES VND VUV WST XAF XCD XOF XPF YER ZAR ZMW ZWG";
/// Codes that are English words as well: they count only beside a number.
const WORDS_TOO: [&str; 10] = ["ALL", "BAM", "COP", "CUP", "GEL", "MAD", "MOP", "PEN", "TOP", "TRY"];
/// A "$" alone may be any of these.
const DOLLARS: [&str; 6] = ["USD", "CAD", "AUD", "NZD", "SGD", "HKD"];
/// Other ways to name a currency, in lower case. "kr" and "¥" are missing: each means several.
const NAMES: [(&str, &str); 40] = [
    ("€", "EUR"), ("euro", "EUR"), ("euros", "EUR"), ("ευρώ", "EUR"), ("евро", "EUR"), ("£", "GBP"), ("pound", "GBP"), ("pounds", "GBP"),
    ("$", "$"), ("dollar", "$"), ("dollars", "$"), ("us$", "USD"), ("ca$", "CAD"), ("c$", "CAD"), ("a$", "AUD"), ("au$", "AUD"), ("nz$", "NZD"), ("s$", "SGD"), ("hk$", "HKD"), ("r$", "BRL"),
    ("fr", "CHF"), ("sfr", "CHF"), ("franc", "CHF"), ("francs", "CHF"), ("franken", "CHF"), ("yen", "JPY"),
    ("zł", "PLN"), ("₹", "INR"), ("kč", "CZK"), ("₺", "TRY"), ("₽", "RUB"), ("₴", "UAH"), ("₩", "KRW"), ("₪", "ILS"),
    ("chf", "CHF"), ("eur", "EUR"), ("usd", "USD"), ("gbp", "GBP"), ("рубль", "RUB"), ("рублей", "RUB"),
];
/// These name a currency, but not which.
const UNCLEAR: [&str; 3] = ["kr", "¥", "円"];

/// A decimal number: `units` divided by ten to the power of `scale`.
#[derive(Debug, Clone, Copy)]
pub(super) struct Decimal {
    units: i128,
    scale: u32,
}

impl Decimal {
    /// `whole` and `part` are digits only. None when there are too many to hold.
    fn new(negative: bool, whole: &str, part: &str) -> Option<Decimal> {
        let digits = format!("{whole}{part}");
        if digits.is_empty() || digits.len() > MOST_DIGITS {
            return None;
        }
        let units: i128 = digits.parse().ok()?;
        Some(Decimal { units: if negative { -units } else { units }, scale: part.len() as u32 })
    }

    fn at_scale(self, scale: u32) -> Option<i128> {
        self.units.checked_mul(10i128.checked_pow(scale - self.scale)?)
    }

    /// The sum. None when it is too large to hold.
    pub(super) fn plus(self, other: Decimal) -> Option<Decimal> {
        let scale = self.scale.max(other.scale);
        Some(Decimal { units: self.at_scale(scale)?.checked_add(other.at_scale(scale)?)?, scale })
    }

    pub(super) fn same(self, other: Decimal) -> bool {
        let scale = self.scale.max(other.scale);
        self.at_scale(scale).is_some_and(|units| Some(units) == other.at_scale(scale))
    }

    /// With a point, at least two decimals and nothing between the thousands.
    pub(super) fn text(self) -> String {
        let scale = self.scale.max(2) as usize;
        let mut digits = self.units.unsigned_abs().to_string();
        digits.push_str(&"0".repeat(scale - self.scale as usize));
        let digits = format!("{digits:0>width$}", width = scale + 1);
        let (whole, part) = digits.split_at(digits.len() - scale);
        format!("{}{whole}.{part}", if self.units < 0 { "-" } else { "" })
    }
}

/// An amount that stands alone, with or without its currency: "CHF 1'234.50", "99.-".
pub(super) fn read_amount(text: &str) -> Option<Decimal> {
    let text = evened(text);
    let mut found = amounts(&text).into_iter();
    let (start, end, amount) = found.next()?;
    let rest = format!("{} {}", &text[..start], &text[end..]).trim().to_lowercase();
    let rest = rest.strip_suffix('.').unwrap_or(&rest);
    // The sign of "-€50" was read with the amount.
    let rest = if amount.units < 0 { rest.trim_start_matches('-') } else { rest };
    let known = rest.is_empty()
        || currency_code(rest).is_some()
        || UNCLEAR.contains(&rest)
        || NAMES.iter().any(|(name, _)| *name == rest);
    (known && found.next().is_none()).then_some(amount)
}

/// A number written with a point for the decimals and nothing else, as JSON does.
pub(super) fn read_plain(text: &str) -> Option<Decimal> {
    let digits = text.strip_prefix('-').unwrap_or(text);
    let (whole, part) = digits.split_once('.').unwrap_or((digits, ""));
    let all_digits = whole.bytes().chain(part.bytes()).all(|b| b.is_ascii_digit());
    if !all_digits {
        return None;
    }
    Decimal::new(text.starts_with('-'), whole, part)
}

/// Every amount in a text. Dates, times, parts of numbers and codes such as "HP-1113" are none.
pub(super) fn amounts_in(text: &str) -> Vec<Decimal> {
    amounts(&evened(text)).into_iter().map(|(_, _, amount)| amount).collect()
}

/// A three-letter code in any case, as ISO 4217 lists it.
pub(super) fn currency_code(text: &str) -> Option<&'static str> {
    CODES.split(' ').find(|code| code.eq_ignore_ascii_case(text.trim()))
}

/// The currencies a text names, each once. "$" stands for any dollar.
pub(super) fn currencies_in(text: &str) -> Vec<&'static str> {
    static NAMED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?:\b(?:US|CA|AU|NZ|HK|[ACRS]))?\$|[€£₹₺₽₴₩₪]|\p{L}+").unwrap());
    let text = evened(text);
    let mut found = Vec::new();
    for word in NAMED.find_iter(&text) {
        let before = text[..word.start()].trim_end_matches([' ', '-']);
        let after = text[word.end()..].trim_start_matches(['.', ' ', '-']);
        let beside = before.ends_with(|c: char| c.is_ascii_digit() || c == '.') || after.starts_with(|c: char| c.is_ascii_digit());
        let part = text[..word.start()].ends_with('_') || text[word.end()..].starts_with('_');
        let word = word.as_str();
        let code = currency_code(word).filter(|code| word == *code && (beside || !WORDS_TOO.contains(code)));
        let lower = word.to_lowercase();
        let short = lower.len() <= 3 && lower.bytes().all(|b| b.is_ascii_alphabetic());
        let named = NAMES.iter().find(|(name, _)| *name == lower).filter(|_| beside || !short).map(|(_, code)| *code);
        if let Some(code) = code.or(named).filter(|code| !part && !found.contains(code)) {
            found.push(code);
        }
    }
    found
}

/// Whether what a text names (`currencies_in`) is this currency.
pub(super) fn is_currency(code: &str, named: &str) -> bool {
    code == named || named == "$" && DOLLARS.contains(&code)
}

/// Text with one kind of space, dash and apostrophe.
fn evened(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            '’' | '‘' | '´' | '`' => '\'',
            '‐'..='―' | '−' => '-',
            c if c.is_whitespace() => ' ',
            c => c,
        })
        .collect()
}

/// The amounts of an evened text, and where each stands with its sign and the dash of "99.-".
fn amounts(text: &str) -> Vec<(usize, usize, Decimal)> {
    static NUMBER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[0-9]+(?:[.,' ][0-9]+)*").unwrap());
    let mut found = Vec::new();
    for number in NUMBER.find_iter(text) {
        match amount_at(text, number.start(), number.end()) {
            Some(amount) => found.push(amount),
            // "31 3000" is two numbers, not one.
            None if number.as_str().contains(' ') => {
                let mut start = number.start();
                for part in number.as_str().split(' ') {
                    found.extend(amount_at(text, start, start + part.len()));
                    start += part.len() + 1;
                }
            }
            None => {}
        }
    }
    found
}

fn amount_at(text: &str, start: usize, end: usize) -> Option<(usize, usize, Decimal)> {
    let (whole, part) = whole_and_part(&text[start..end])?;
    let (before, after) = (&text[..start], &text[end..]);
    let (dash, after) = [".--", ".-", ",--", ",-"]
        .iter()
        .find_map(|dash| after.strip_prefix(dash).filter(|_| part.is_empty()).map(|rest| (dash.len(), rest)))
        .unwrap_or((0, after));
    if !ends_here(after, !part.is_empty()) || !starts_here(before) {
        return None;
    }
    let minus = minus_before(before);
    let start = if before.ends_with('-') { start - 1 } else { start };
    Some((start, end + dash, Decimal::new(minus, &whole, &part)?))
}

/// Whether what follows leaves the number an amount of its own.
fn ends_here(after: &str, decimals: bool) -> bool {
    let mut next = after.chars();
    let (first, second) = (next.next().unwrap_or(' '), next.next().unwrap_or(' '));
    let word: String = after.chars().take_while(|c| c.is_alphabetic()).collect();
    !(matches!(first, '_' | '%')
        || after.trim_start().starts_with('%')
        || first == '/' && !second.is_alphabetic()
        || first == ':' && second.is_ascii_digit()
        || first == '-' && (decimals || second.is_alphanumeric())
        || !word.is_empty() && !names_currency(&word))
}

/// Whether what comes before leaves the number an amount of its own.
fn starts_here(before: &str) -> bool {
    let mut back = before.chars().rev();
    let (first, second) = (back.next().unwrap_or(' '), back.next().unwrap_or(' '));
    let start = before.trim_end_matches(char::is_alphabetic).len();
    let word = &before[start..];
    !(matches!(first, '_' | '/' | '#')
        || matches!(first, ':' | '.' | ',') && second.is_ascii_digit()
        || first == '-' && second.is_alphanumeric()
        || !word.is_empty() && !names_currency(word))
}

fn names_currency(word: &str) -> bool {
    let lower = word.to_lowercase();
    currency_code(word).is_some_and(|code| code == word) || UNCLEAR.contains(&lower.as_str()) || NAMES.iter().any(|(name, _)| *name == lower)
}

/// "-50", "-€50" and "-CHF 50" are below zero; "Fee - 50" and "HP-1113" are not.
fn minus_before(before: &str) -> bool {
    static MINUS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?:^|[^\p{L}\p{N}])-(?:([\p{L}$€£₹₺₽₴₩₪¥]+)\.? ?)?$").unwrap());
    MINUS.captures(before).is_some_and(|found| found.get(1).is_none_or(|name| names_currency(name.as_str())))
}

/// Split a number at its decimal mark, without the marks between the thousands.
fn whole_and_part(number: &str) -> Option<(String, String)> {
    let last = number.rfind(['.', ',']);
    let decimal = last.filter(|&at| {
        let (whole, part) = (&number[..at], &number[at + 1..]);
        let mark = &number[at..at + 1];
        let thousands = part.len() == 3 && whole.len() <= 3 && !whole.starts_with('0');
        !whole.contains(mark) && !part.contains(['\'', ' ']) && (whole.contains(['.', ',', '\'', ' ']) || !thousands)
    });
    let (whole, part) = decimal.map_or((number, ""), |at| (&number[..at], &number[at + 1..]));
    let Some(mark) = whole.find(['.', ',', '\'', ' ']).map(|at| &whole[at..at + 1]) else {
        return Some((whole.to_string(), part.to_string()));
    };
    let groups: Vec<&str> = whole.split(mark).collect();
    let grouped = (1..=3).contains(&groups[0].len())
        && groups[1..].iter().all(|group| group.len() == 3)
        && groups.iter().all(|group| group.bytes().all(|b| b.is_ascii_digit()));
    grouped.then(|| (groups.concat(), part.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Option<String> {
        read_amount(text).map(Decimal::text)
    }

    #[test]
    fn amounts_are_read_as_mail_writes_them() {
        for (text, amount) in [
            ("45", "45.00"), ("1,234.50", "1234.50"), ("1.234,50", "1234.50"), ("1'234.50", "1234.50"), ("1’234.50", "1234.50"),
            ("1 234,5", "1234.50"), ("1\u{a0}234\u{a0}567", "1234567.00"), ("CHF 99.-", "99.00"), ("99.– Fr.", "99.00"), ("1,234", "1234.00"),
            ("12.500", "12500.00"), ("0.125", "0.125"), ("0,5", "0.50"), ("1.234.567", "1234567.00"), ("€ 12", "12.00"),
            ("$1,000.00", "1000.00"), ("-50", "-50.00"), ("−€50.00", "-50.00"), ("50 EUR", "50.00"), ("80 ευρώ", "80.00"), ("12.3456", "12.3456"),
            ("1,23,456.00", ""), ("100-200", ""), ("5k", ""), ("about 5", ""), ("(50)", ""), ("", ""), ("CHF", ""), ("1.2.3", ""), ("1 23", ""),
            ("12345678901234567890123456789012", ""), ("31.12.2026", ""), ("1e5", ""), ("10%", ""),
        ] {
            assert_eq!(read(text).unwrap_or_default(), amount, "{text}");
        }
    }

    #[test]
    fn amounts_are_added_up_exactly() {
        let sum = |list: &[&str]| list.iter().map(|text| read_amount(text).unwrap()).reduce(|a, b| a.plus(b).unwrap()).unwrap().text();
        assert_eq!(sum(&["0.1", "0.2"]), "0.30");
        assert_eq!(sum(&["1,234.50", "-34.5050", "99999999999999.99"]), "100000000001199.9850");
        assert!(read_amount("1.5").unwrap().same(read_amount("1.50").unwrap()));
        assert!(!read_amount("5").unwrap().same(read_amount("-5").unwrap()));
        // Too large to hold is no sum, not a wrong one.
        let most = Decimal { units: i128::MAX, scale: 0 };
        assert!(most.plus(most).is_none());
    }

    #[test]
    fn only_whole_amounts_in_a_text_count() {
        for (text, amounts) in [
            ("The total is CHF 1'234.50, due 31.12.2026.", "1234.50"),
            ("Invoice HP-1113: EUR1,420.00 at 10:30 (8 %)", "1420.00"),
            ("Pay 100 or 45.00 EUR.", "100.00 45.00"),
            ("On 31 3000 francs", "31.00 3000.00"),
            ("From 100-200, room 12b, 3/4, 2026-12-25, a_5", ""),
            ("Credit: -50.00 and -$20", "-50.00 -20.00"),
            ("Total 99.-", "99.00"),
            ("Credit 50.00-", ""),
        ] {
            let found: Vec<String> = amounts_in(text).into_iter().map(Decimal::text).collect();
            assert_eq!(found.join(" "), amounts, "{text}");
        }
    }

    #[test]
    fn currencies_are_named_by_code_sign_or_word() {
        for (text, named) in [
            ("CHF 5", "CHF"), ("5 Euro, or €6", "EUR"), ("£5 and 5 USD", "GBP USD"), ("$5", "$"), ("US$5", "USD"), ("CA$5", "CAD"), ("EUR100", "EUR"), ("45 francs", "CHF"), ("Fr. 5", "CHF"),
            ("80 ευρώ", "EUR"), ("12 zł", "PLN"), ("ALL of it, TRY it, chf", ""), ("5 kr", ""), ("CHFX", ""), ("[NAME_1]", ""),
        ] {
            let mut found = currencies_in(text);
            found.sort_unstable();
            assert_eq!(found.join(" "), named, "{text}");
        }
        assert!(is_currency("USD", "$") && is_currency("CAD", "$") && is_currency("CHF", "CHF"));
        assert!(!is_currency("EUR", "$") && !is_currency("EUR", "CHF"));
    }
}
