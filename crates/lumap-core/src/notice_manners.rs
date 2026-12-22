//! What each app's notifications may put on the wall, and what never goes there.
//!
//! A person picks one of three for each app ([`Shows`]); an app nobody picked for shows its name
//! only. A login code is never drawn, whatever was picked: [`holds_code`] looks for one in the
//! title and the words together, in the languages listed here, and takes a number that can hardly
//! be anything else for one in any language. When it is unsure it says yes: the cost is a name
//! without its words, and the other mistake is a code on the wall.

use serde::{Deserialize, Deserializer, Serialize};

/// What an app's notifications may put on the wall.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Shows {
    /// Its name, its title, its words and its picture.
    Words,
    /// Its name, and nothing that was written.
    #[default]
    Name,
    /// Nothing at all, not even its name.
    Hidden,
}

impl Shows {
    /// Every choice, the most shown first.
    pub const ALL: [Self; 3] = [Self::Words, Self::Name, Self::Hidden];

    /// The words the choice is made by.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Words => "Words",
            Self::Name => "Just the name",
            Self::Hidden => "Not on the wall",
        }
    }

    /// The stricter of the two.
    #[must_use]
    pub const fn at_most(self, most: Self) -> Self {
        match (self, most) {
            (Self::Hidden, _) | (_, Self::Hidden) => Self::Hidden,
            (Self::Name, _) | (_, Self::Name) => Self::Name,
            _ => Self::Words,
        }
    }

    /// True when `self` shows less than `than`.
    #[must_use]
    pub fn is_less(self, than: Self) -> bool {
        self != than && self.at_most(than) == self
    }
}

/// A choice this lumap does not know (a newer one wrote it) is taken as the strictest, so the
/// rest of the file still counts and nothing is shown by mistake.
impl<'de> Deserialize<'de> for Shows {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Ok(match String::deserialize(d)?.as_str() {
            "words" => Self::Words,
            "name" => Self::Name,
            _ => Self::Hidden,
        })
    }
}

/// Endings a program puts after its name that do not make it another app.
const ENDINGS: [&str; 7] = [
    "forwindows",
    "desktop",
    "canary",
    "beta",
    "preview",
    "uwp",
    "pwa",
];

/// Names one app is known by that no ending explains.
const ALSO: [(&str, &str); 8] = [
    ("msteams", "teams"),
    ("microsoftteams", "teams"),
    ("olk", "outlook"),
    ("microsoftoutlook", "outlook"),
    ("msedge", "edge"),
    ("microsoftedge", "edge"),
    ("googlechrome", "chrome"),
    ("facebookmessenger", "messenger"),
];

/// What the app `name` is kept under, so that one app under two names is one entry:
/// `WhatsAppDesktop`, `WhatsApp` and `whatsapp beta` are all `whatsapp`. Empty for a name with
/// nothing in it.
#[must_use]
pub fn app_key(name: &str) -> String {
    let plain = fold(name);
    let mut key: String = plain.chars().filter(|c| c.is_alphanumeric()).collect();
    if key.is_empty() {
        return plain.trim().to_string();
    }
    let trimmed = plain.trim();
    if trimmed.ends_with(" app") && key.len() > 5 {
        key.truncate(key.len() - 3);
    }
    while let Some(shorter) = ENDINGS
        .iter()
        .find_map(|end| key.strip_suffix(*end))
        .filter(|left| left.chars().count() >= 3)
    {
        key = shorter.to_string();
    }
    ALSO.iter()
        .find(|(also, _)| *also == key)
        .map_or(key, |(_, name)| (*name).to_string())
}

/// Parts of a word that say a code is near, in Latin letters without their accents: enough
/// anywhere in a word (`Sicherheitscode`, `toegangscode`).
const CODE_ANYWHERE: &[&str] = &[
    "code",
    "codig",
    "codic",
    "kode",
    "kood",
    "passw",
    "kennwort",
    "contrasen",
    "wachtwoord",
    "losenord",
    "passord",
    "salasana",
    "jelszo",
    "parola",
    "parool",
    "verif",
    "authent",
    "autentic",
    "autentif",
    "dogrula",
    "bestatig",
    "lozink",
    "heslo",
    "haslo",
    "sifre",
    "vahvist",
    "tunnusluk",
    // Swedish: engangskod, sakerhetskod, inloggningskod.
    "skod",
];

/// The same, only where a word starts.
const CODE_STARTS: &[&str] = &[
    "cod",
    "kod",
    "login",
    "logon",
    "signin",
    "confirm",
    "conferm",
    "potvrd",
    "potwierd",
    "gesl",
    "senha",
    "sandi",
    "token",
    "geheimzahl",
    "overen",
    "autoris",
    "authoris",
];

/// Whole words that say so.
const CODE_WORDS: &[&str] = &[
    "otp",
    "totp",
    "2fa",
    "mfa",
    "tfa",
    "pin",
    "tan",
    "mtan",
    "puk",
    "tac",
    "xac",
    "clave",
    "claves",
    "contrasena",
    "mdp",
    "2sv",
];

/// Several words that say so.
const CODE_PHRASES: &[&str] = &[
    "log in",
    "sign in",
    "sign-in",
    "log-in",
    "mot de passe",
    "usage unique",
    "un solo uso",
    "two-factor",
    "two factor",
    "do not share",
    "don't share",
    "ne partagez",
    "no comparta",
];

/// Parts of words in other scripts: Cyrillic, Greek, Arabic, Hebrew, the scripts of India, then
/// Chinese, Japanese, Korean, Thai, Armenian and Georgian.
const CODE_SCRIPTS: &[&str] = &[
    "код",
    "парол",
    "подтвер",
    "підтвер",
    "потвър",
    "потврд",
    "лозинк",
    "κωδικ",
    "επαληθευ",
    "επιβεβαι",
    "رمز",
    "كود",
    "کد",
    "کوڈ",
    "التحقق",
    "تایید",
    "קוד",
    "סיסמ",
    "אימות",
    "कोड",
    "ओटीपी",
    "पासवर्ड",
    "सत्यापन",
    "কোড",
    "ওটিপি",
    "குறியீடு",
    "కోడ్",
    "码",
    "碼",
    "口令",
    "密",
    "コード",
    "認証",
    "確認",
    "暗証",
    "パスワード",
    "番号",
    "코드",
    "인증",
    "암호",
    "번호",
    "รหัส",
    "կոդ",
    "კოდი",
];

/// The digits as words, folded: English, Spanish, French, German, Italian, Portuguese, Dutch.
const DIGIT_WORDS: &[&str] = &[
    "zero", "oh", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "cero",
    "uno", "dos", "tres", "cuatro", "cinco", "seis", "siete", "ocho", "nueve", "un", "une", "deux",
    "trois", "quatre", "cinq", "sept", "huit", "neuf", "null", "eins", "zwei", "drei", "vier",
    "funf", "sechs", "sieben", "acht", "neun", "due", "tre", "quattro", "cinque", "sei", "sette",
    "otto", "nove", "um", "dois", "quatro", "sete", "oito", "nul", "een", "twee", "drie", "vijf",
    "zes", "zeven", "negen",
];

/// What stands between a word that says a code is near and the code: "the code is XKQZPR".
const LINKS: &[&str] = &[
    "is", "ist", "lautet", "es", "est", "e", "ar", "er", "to", "jest",
];

/// The fewest digits a code has beside a word that says one is near.
const FEWEST: usize = 4;
/// The fewest digits taken for a part of a code after its app has spoken of one.
const HALF: usize = 3;
/// The most digits a line that is nothing but a code has.
const MOST: usize = 8;

/// Whether a notification's `title` and `body` hold a login code or something that looks like
/// one. The two are read together: the word may be in one and the digits in the other.
#[must_use]
pub fn holds_code(title: &str, body: &str) -> bool {
    let lines: Vec<String> = [title, body]
        .iter()
        .flat_map(|t| t.split(['\n', '\r', '\u{2028}', '\u{2029}']))
        .map(plain)
        .collect();
    let alone = |l: &String| is_bare_code(l) || has_lone_code(l) || has_spelled_code(l);
    if lines.iter().any(alone) {
        return true;
    }
    let all = lines.join("\n");
    says_code(&fold(&all))
        && (digit_runs(&all).iter().any(|run| length(run) >= FEWEST) || has_letter_code(&all))
}

/// Whether a notification speaks of a code, with one in it or not: the code may come in the
/// next one from the same app.
#[must_use]
pub fn speaks_of_code(title: &str, body: &str) -> bool {
    says_code(&fold(&format!("{title}\n{body}")))
}

/// Whether a notification may hold a code, or half of one, once its app has spoken of a code.
#[must_use]
pub fn may_be_code(title: &str, body: &str) -> bool {
    let all = plain(&format!("{title}\n{body}"));
    digit_runs(&all).iter().any(|run| length(run) >= HALF) || has_letter_code(&all)
}

/// `text` with every digit, and every word of letters and digits mixed, struck out: for a safety
/// alert that must come and happens to hold a code. Its plain words stay, and capitals too
/// ("Code ORANGE"), but for a word of them right after "code:" or "code is".
#[must_use]
pub fn without_codes(text: &str) -> String {
    let shouted = !text.chars().any(char::is_lowercase);
    // The word before says a code is near; and the next word is that code.
    let (mut near, mut due) = (false, false);
    text.split_inclusive(char::is_whitespace)
        .map(|word| {
            let clean = plain(word);
            let mixed = clean.chars().any(char::is_numeric);
            let strike = (mixed || (due && !shouted)) && is_letter_code(&clean);
            let said = fold(&clean);
            let said = said.trim();
            let says = says_code(said);
            let link = LINKS.contains(&said.trim_matches(|c: char| !c.is_alphanumeric()));
            let mark = said.chars().all(|c| !c.is_alphanumeric());
            due = (said.ends_with([':', '=']) && (says || (near && mark))) || (near && link);
            near = says && !said.ends_with(['.', '!', '?']);
            word.chars()
                .map(|c| match c {
                    c if c.is_numeric() || (strike && c.is_alphanumeric()) => '*',
                    c => c,
                })
                .collect::<String>()
        })
        .collect()
}

/// `text` without the characters nobody sees, and with wide letters as plain ones, so a code cut
/// up with them is still one.
fn plain(text: &str) -> String {
    text.chars()
        .filter(|c| !is_unseen(*c))
        .map(|c| match c {
            '\u{ff01}'..='\u{ff5e}' => char::from_u32(u32::from(c) - 0xfee0).unwrap_or(c),
            '\u{3000}' => ' ',
            c => c,
        })
        .collect()
}

/// Marks that join, hide or decorate and are no letter: a word is the same without them.
fn is_unseen(c: char) -> bool {
    matches!(
        c,
        '\u{ad}'
            | '\u{300}'..='\u{36f}'
            | '\u{591}'..='\u{5c7}'
            | '\u{640}'
            | '\u{64b}'..='\u{65f}'
            | '\u{180e}'
            | '\u{200b}'..='\u{200f}'
            | '\u{202a}'..='\u{202e}'
            | '\u{2060}'..='\u{2069}'
            | '\u{20e3}'
            | '\u{fe00}'..='\u{fe0f}'
            | '\u{feff}'
    )
}

/// `text` in small letters without accents, as the words here are written.
fn fold(text: &str) -> String {
    plain(&plain(text).to_lowercase())
        .chars()
        .map(|c| match c {
            'à'..='å' | 'ā' | 'ă' | 'ą' | 'ạ' | 'ả' | 'ấ'..='ặ' => 'a',
            'ç' | 'ć' | 'č' => 'c',
            'ď' | 'đ' => 'd',
            'è'..='ë' | 'ē' | 'ė' | 'ę' | 'ě' => 'e',
            'ğ' | 'ģ' => 'g',
            'ì'..='ï' | 'ī' | 'į' | 'ı' => 'i',
            'ł' | 'ľ' | 'ļ' => 'l',
            'ñ' | 'ń' | 'ň' | 'ņ' => 'n',
            'ò'..='ö' | 'ø' | 'ō' | 'ő' => 'o',
            'ŕ' | 'ř' => 'r',
            'ś' | 'ş' | 'š' | 'ș' => 's',
            'ţ' | 'ť' | 'ț' => 't',
            'ù'..='ü' | 'ū' | 'ů' | 'ű' | 'ų' => 'u',
            'ý' | 'ÿ' => 'y',
            'ź' | 'ż' | 'ž' => 'z',
            '\u{2019}' | '\u{2018}' => '\'',
            '\u{2010}'..='\u{2015}' => '-',
            c if c != '\n' && c.is_whitespace() => ' ',
            c => c,
        })
        .collect()
}

/// Whether the folded `text` has a word that says a code is near.
fn says_code(text: &str) -> bool {
    let words = || {
        text.split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
    };
    CODE_ANYWHERE.iter().any(|part| text.contains(part))
        || CODE_SCRIPTS.iter().any(|part| text.contains(part))
        || CODE_PHRASES.iter().any(|part| text.contains(part))
        || words().any(|w| CODE_WORDS.contains(&w) || CODE_STARTS.iter().any(|s| w.starts_with(s)))
}

/// What may stand between two digits of one code.
fn joins(c: char) -> bool {
    c != '\n'
        && (c.is_whitespace()
            || matches!(
                c,
                '-' | '\u{2010}'..='\u{2015}' | '\u{2212}' | '.' | '_' | '·' | '•' | '/' | ','
            ))
}

/// The runs of digits in `text`, each as the lengths of its groups: `482 913` is `[3, 3]`. Up to
/// three joining marks keep a run together (`4 - 8`).
fn digit_runs(text: &str) -> Vec<Vec<usize>> {
    let mut runs: Vec<Vec<usize>> = Vec::new();
    // Joining marks since the last digit; `None` once something else ended the run.
    let mut gap: Option<usize> = None;
    for c in text.chars() {
        if is_digit(c) {
            match (gap, runs.last_mut()) {
                (Some(0), Some(run)) => {
                    if let Some(group) = run.last_mut() {
                        *group += 1;
                    }
                }
                (Some(_), Some(run)) => run.push(1),
                _ => runs.push(vec![1]),
            }
            gap = Some(0);
        } else {
            gap = gap.filter(|n| *n < 3 && joins(c)).map(|n| n + 1);
        }
    }
    runs
}

/// A digit in any script, the Chinese and Japanese ones among them.
fn is_digit(c: char) -> bool {
    c.is_numeric() || "零一二三四五六七八九".contains(c)
}

fn length(run: &[usize]) -> usize {
    run.iter().sum()
}

/// A line that is nothing but a code: `4821`, `482-913`, `G-482913`.
fn is_bare_code(line: &str) -> bool {
    let line = line.trim_matches(|c: char| c.is_whitespace() || c.is_ascii_punctuation());
    let digits = line
        .split_once('-')
        .filter(|(head, _)| {
            (1..=3).contains(&head.len()) && head.chars().all(|c| c.is_ascii_uppercase())
        })
        .map_or(line, |(_, digits)| digits);
    let runs = digit_runs(digits);
    runs.len() == 1
        && digits.chars().all(|c| is_digit(c) || joins(c))
        && (FEWEST..=MOST).contains(&length(&runs[0]))
}

/// A number that is a code in any language: six digits by themselves, two groups of three, or
/// four to eight digits read out one by one. Not an amount of money, and not part of a longer
/// number.
fn has_lone_code(line: &str) -> bool {
    let money = line.chars().any(|c| "€$£¥₹₽₩%+".contains(c));
    !money
        && digit_runs(line).iter().any(|run| {
            matches!(run.as_slice(), [6] | [3, 3])
                || ((FEWEST..=MOST).contains(&run.len()) && run.iter().all(|n| *n == 1))
        })
}

/// A code read out in words: four digits or more in a row, some of them written out ("four eight
/// two one", "4 eight 2 one").
fn has_spelled_code(line: &str) -> bool {
    let folded = fold(line);
    let mut run = 0;
    folded
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .any(|w| {
            let one = w.chars().count() == 1 && w.chars().all(is_digit);
            run = if one || DIGIT_WORDS.contains(&w) {
                run + 1
            } else {
                0
            };
            run >= FEWEST
        })
}

/// Whether a word of `text` may be a code with letters in it, beside a word that says so.
fn has_letter_code(text: &str) -> bool {
    // Words shouted from end to end are not a line of codes.
    let shouted = !text.chars().any(char::is_lowercase);
    text.split_whitespace()
        .any(|word| is_letter_code(word) && (!shouted || word.chars().any(char::is_numeric)))
}

/// `7KQ2MX`, `AB12-CD34` or `XKQZPR`: letters and digits mixed, or capitals alone that are no
/// word that says a code is near.
fn is_letter_code(word: &str) -> bool {
    let word = word.trim_matches(|c: char| !c.is_alphanumeric());
    if !word.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return false;
    }
    let letters: String = word.chars().filter(char::is_ascii_alphanumeric).collect();
    let digits = letters.chars().any(|c| c.is_ascii_digit());
    let mixed = digits && letters.chars().any(|c| c.is_ascii_alphabetic());
    let capitals = letters.len() >= 5 && letters.chars().all(|c| c.is_ascii_uppercase());
    // A mixed one may begin like a word that says so: KODX7Q.
    (4..=16).contains(&letters.len()) && (mixed || (capitals && !says_code(&fold(word))))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_login_code_is_found_in_many_languages_and_ways_of_writing_it() {
        for (title, body) in [
            ("Bank", "Your code is 4821"),
            ("Your verification code", "482913"),
            ("482913", "is your login code"),
            ("Code: 4821", ""),
            ("Shop", "Your one-time password: 482 913"),
            ("Shop", "code 4-8-2-9"),
            ("Shop", "code 4\u{a0}8\u{a0}2\u{a0}9"),
            ("Shop", "code 48\u{200b}21"),
            ("Shop", "code \u{ff14}\u{ff18}\u{ff12}\u{ff11}"),
            (
                "Shop",
                "code 4\u{fe0f}\u{20e3}8\u{fe0f}\u{20e3}2\u{fe0f}\u{20e3}1\u{fe0f}\u{20e3}",
            ),
            ("Shop", "Use 48213 to sign in"),
            ("Shop", "Your PIN is 0042"),
            ("Shop", "OTP 77120. Never tell anyone"),
            ("Shop", "Your code is 7KQ2MX"),
            ("Shop", "Your code is XKQ-ZPR"),
            ("Google", "G-482913 is your code"),
            ("Banque", "Votre code de vérification : 4821"),
            ("Banque", "Mot de passe : 48213"),
            ("Banco", "Tu código es 4821"),
            ("Banco", "Su clave es 48 21"),
            ("Banco", "O seu código é 4821"),
            ("Bank", "Ihr Sicherheitscode lautet 4821"),
            ("Bank", "TAN 48213"),
            ("Bank", "Bestätigen Sie mit 48213: Einmalkennwort"),
            ("Banca", "Il tuo codice è 4821"),
            ("Bank", "Je toegangscode is 4821"),
            ("Bank", "Twój kod to 4821"),
            ("Banka", "Doğrulama şifreniz 4821"),
            ("Bank", "Din kod är 4821"),
            ("Bank", "Váš kód: 4821"),
            ("Bank", "Mã xác nhận: 4821"),
            ("Банк", "Ваш код: 4821"),
            ("Банк", "Пароль 48213"),
            ("Τράπεζα", "Ο κωδικός σας είναι 4821"),
            ("بنك", "رمز التحقق ٤٨٢١"),
            ("בנק", "הקוד שלך הוא 4821"),
            ("बैंक", "आपका कोड ४८२१ है"),
            ("银行", "您的验证码是4821"),
            ("銀行", "認証コードは4821です"),
            ("은행", "인증번호 4821"),
            ("ธนาคาร", "รหัส 4821"),
            // No word this lumap knows: the number alone is enough.
            ("Pankki", "482913"),
            ("Pankki", "482 913 xyz"),
            ("Pankki", "xyz 482913 xyz"),
            ("Pankki", "4 8 2 1"),
            ("4821", ""),
            // Written out, or in digits of another script.
            ("Shop", "It is four eight two one"),
            ("Shop", "4 eight 2 one"),
            ("Tienda", "cuatro, ocho, dos, uno"),
            ("Laden", "vier acht zwei fünf"),
            ("银行", "您的验证码是四八二一"),
            // One word of two in Swedish, and a code that begins like the word for one.
            ("Banken", "Din engångskod är 4821"),
            ("Shop", "Your code is KODX7Q"),
        ] {
            assert!(holds_code(title, body), "{title} / {body}");
        }
    }

    #[test]
    fn an_ordinary_message_is_not_taken_for_a_code() {
        for (title, body) in [
            ("Dinner", "Table for 4 at 19:30"),
            ("Ana", "See you at 8, bring 2 bottles"),
            ("Shop", "Your parcel comes on 12 May"),
            ("Score", "3 - 2 in the 88th minute"),
            ("Bank", "You paid €1,250.00"),
            ("Ben", "My new number is +44 7700 900123"),
            ("Mum", "Your code is on the fridge"),
            ("Chat", "NASA launched it in 2026"),
            ("Doorbell", "Front door"),
            ("Ana", "One or two of us, maybe three"),
            ("", ""),
        ] {
            assert!(!holds_code(title, body), "{title} / {body}");
        }
    }

    #[test]
    fn a_safety_alert_keeps_its_words_without_the_code() {
        let said = without_codes("Smoke in the kitchen. Alarm code 48 21, or 7KQ2MX");
        assert!(said.starts_with("Smoke in the kitchen. Alarm code ** **, or ******"));
        assert!(!holds_code(&said, ""), "{said}");
        assert_eq!(without_codes("SMOKE: code 4821"), "SMOKE: code ****");
    }

    #[test]
    fn a_safety_alert_loses_a_code_of_letters_and_keeps_its_capitals() {
        for (said, shown) in [
            ("Smoke! Panel code: XKQZPR", "Smoke! Panel code: ******"),
            ("Le code : XKQZPR", "Le code : ******"),
            ("The code is XKQZPR. SMOKE", "The code is ******. SMOKE"),
            (
                "Code ORANGE: SMOKE in the hall",
                "Code ORANGE: SMOKE in the hall",
            ),
            (
                "Enter your code. SMOKE inside",
                "Enter your code. SMOKE inside",
            ),
            ("SMOKE, CODE: LEAVE NOW", "SMOKE, CODE: LEAVE NOW"),
        ] {
            assert_eq!(without_codes(said), shown);
        }
    }

    #[test]
    fn a_code_may_come_after_the_words_that_speak_of_it() {
        assert!(speaks_of_code("Bank", "Your code is on its way"));
        assert!(!speaks_of_code("Ana", "See you at eight"));
        assert!(may_be_code("Bank", "Use 48213 for Sam"));
        assert!(may_be_code("Bank", "first half: 482"));
        assert!(!may_be_code("Ana", "See you at 19:30"));
    }

    #[test]
    fn one_app_under_two_names_is_one_entry() {
        for (a, b) in [
            ("WhatsApp", "WhatsAppDesktop"),
            ("WhatsApp", "whatsapp beta"),
            ("Teams", "MSTeams"),
            ("Teams", "Microsoft Teams"),
            ("Outlook", "OutlookForWindows"),
            ("Signal", "Signal Desktop"),
            ("Discord", " DISCORD App "),
            ("Pokémon", "Poke\u{301}mon"),
        ] {
            assert_eq!(app_key(a), app_key(b), "{a} / {b}");
        }
        assert_ne!(app_key("Signal"), app_key("Discord"));
        assert_eq!(app_key("Beta"), "beta", "a whole name is never taken away");
        assert_eq!(app_key("微信"), "微信");
        assert_eq!(app_key("🔔"), "🔔");
        assert_eq!(app_key("  "), "");
    }

    #[test]
    fn a_choice_reads_back_and_one_not_known_shows_nothing() {
        #[derive(Serialize, Deserialize)]
        struct Kept {
            shows: Shows,
        }
        for shows in Shows::ALL {
            let text = toml::to_string(&Kept { shows }).unwrap();
            assert_eq!(toml::from_str::<Kept>(&text).unwrap().shows, shows);
        }
        let later: Kept = toml::from_str("shows = \"a glimpse\"").unwrap();
        assert_eq!(later.shows, Shows::Hidden);
        assert_eq!(Shows::default(), Shows::Name);
    }

    #[test]
    fn the_stricter_of_two_choices_wins() {
        assert_eq!(Shows::Words.at_most(Shows::Name), Shows::Name);
        assert_eq!(Shows::Name.at_most(Shows::Words), Shows::Name);
        assert_eq!(Shows::Hidden.at_most(Shows::Name), Shows::Hidden);
        assert!(Shows::Name.is_less(Shows::Words) && !Shows::Name.is_less(Shows::Name));
        assert!(!Shows::Words.is_less(Shows::Hidden));
    }
}
