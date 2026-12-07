//! What the app understands of a write request without the model (plan 113 Section 5.1 step 1,
//! PRD FR-7.94, FR-7.98, FR-7.102). Pure: it reads words, it never reads the books and it never
//! picks a record or an amount. The engine does that, with the same search and the same number
//! reader as every other question (rule W7, W8, Code Standards Q12).
//!
//! A request is clear only when it has ONE kind of entry in its words and either a number or a
//! command word ("add", "karo", "likho", "banao"). Anything that reads like a question, a report, an
//! edit ("akram ki aaj wali wasooli 9000 kar do") or a cancel is left to the other paths: a wrong
//! card is worse than a question.
//!
//! Phase A kinds: وصولی, ادائیگی, پیشگی, خرچہ (its type may be unsaid), سرمایہ (in or out) and a new
//! seller or buyer.
//!
//! Example: "akram se 5000 wasooli" is a receipt with the words `akram`; "kharcha add karo" is an
//! expense with no type said; "wasooli kitni hui" is no request.

use std::collections::HashSet;
use std::sync::OnceLock;

use mandi_services::core::text;

/// The type of a خرچہ, when the words say it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExpenseKind {
    /// دکان خرچہ.
    Shop,
    /// ذاتی خرچہ of a partner.
    Partner,
    /// ذاتی خرچہ واپسی.
    PartnerReturn,
}

/// The kind of a new account, when the words say it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountKind {
    /// بیوپاری.
    Seller,
    /// گاہک.
    Buyer,
}

/// What kind of entry the words ask for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Intent {
    /// وصولی.
    Receipt,
    /// ادائیگی.
    Payment,
    /// پیشگی.
    Advance,
    /// خرچہ, with its type if the words say it.
    Expense(Option<ExpenseKind>),
    /// سرمایہ: `out` is true for money taken back.
    Capital {
        /// True for سرمایہ واپسی.
        out: bool,
    },
    /// A new seller or buyer.
    Account(Option<AccountKind>),
}

/// A clear write request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    /// What it asks for.
    pub intent: Intent,
    /// The words left once the kind, command, filler, number and unit words are taken out, in the
    /// order and spelling typed. The party, head, partner or name.
    pub words: Vec<String>,
    /// The text without phone numbers and codes, for the number reader (a phone is two numbers to
    /// it).
    pub numbers_text: String,
    /// A Pakistani phone number found in the words, digits as typed.
    pub phone: Option<String>,
    /// For a new account: the side of an opening balance the words say.
    pub opening_side: Option<OpeningSide>,
}

/// The side of an opening balance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpeningSide {
    /// بنام: he owes the shop.
    Dr,
    /// جمع: the shop owes him.
    Cr,
}

/// A correction of the card that is open (rule W17).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Correction {
    /// "nahi arshad se", "akram nahi arshad", "naam ghalat hai, arshad likho": the box that holds a
    /// record gets these words. Or, when the words are only a number, the amount.
    Value(Vec<String>),
    /// "raqam 6000 karo", "reason bijli ka bill likho": a named box.
    Labeled {
        /// The key of the box.
        key: &'static str,
        /// The words after the label.
        text: String,
    },
}

fn key(word: &str) -> String {
    text::search_ur(&text::search_en(word))
}

fn set(words: &[&str]) -> HashSet<String> {
    words.iter().map(|w| key(w)).collect()
}

macro_rules! words {
    ($name:ident, [$($w:expr),* $(,)?]) => {
        fn $name() -> &'static HashSet<String> {
            static CELL: OnceLock<HashSet<String>> = OnceLock::new();
            CELL.get_or_init(|| set(&[$($w),*]))
        }
    };
}

words!(
    receipt_words,
    [
        "wasooli",
        "wasuli",
        "wasoli",
        "wusooli",
        "wasooly",
        "wasool",
        "وصولی",
        "receipt",
        "recovery"
    ]
);
words!(
    payment_words,
    [
        "adaigi",
        "adayegi",
        "adaegi",
        "adayigi",
        "ادائیگی",
        "payment"
    ]
);
words!(advance_words, ["peshgi", "pishgi", "پیشگی", "advance"]);
words!(
    expense_words,
    [
        "kharcha", "kharch", "kharche", "kharchah", "خرچہ", "خرچ", "expense"
    ]
);
words!(
    capital_words,
    [
        "capital",
        "sarmaya",
        "sarmayah",
        "sarmaye",
        "سرمایہ",
        "investment",
        "invest"
    ]
);
words!(
    account_nouns,
    [
        "khata",
        "khatay",
        "khaata",
        "account",
        "ledger",
        "کھاتہ",
        "کھاتا"
    ]
);
words!(
    buyer_words,
    [
        "gahak",
        "gahik",
        "customer",
        "buyer",
        "khareedar",
        "khuridar",
        "گاہک",
        "خریدار"
    ]
);
words!(
    seller_words,
    [
        "bepari",
        "beopari",
        "byopari",
        "seller",
        "zamindar",
        "bezgar",
        "بیوپاری",
        "زمیندار"
    ]
);
words!(
    command_words,
    [
        "add",
        "karo",
        "kar",
        "do",
        "likh",
        "likho",
        "likhna",
        "darj",
        "enter",
        "banao",
        "bana",
        "banain",
        "naya",
        "nayi",
        "naye",
        "new",
        "create",
        "dalo",
        "daalo",
        "lagao",
        "dein",
        "den",
        "کریں",
        "کرو",
        "لکھیں",
        "لکھو",
        "درج",
        "بنائیں",
        "بناؤ",
        "نیا",
        "نئی",
        "نئے",
        "شامل",
        "دو",
        "دیں"
    ]
);
words!(
    filler_words,
    [
        "se", "ka", "ki", "ke", "ko", "ne", "mein", "mai", "me", "per", "par", "pe", "ek", "aik",
        "hai", "hain", "the", "a", "an", "to", "for", "of", "from", "please", "plz", "zara", "jee",
        "ji", "aaj", "today", "naam", "name", "wala", "wali", "ya", "aur", "and", "ab", "bhi",
        "ye", "yeh", "is", "us", "my", "mera", "meri", "hamari", "hamara", "کا", "کی", "کے", "کو",
        "سے", "نے", "میں", "پر", "ایک", "ہے", "ہیں", "ذرا", "آج", "نام", "اور", "بھی", "یہ"
    ]
);
// A word that makes the text a question, a report or something other than a new entry.
words!(
    read_words,
    [
        "kitna",
        "kitni",
        "kitne",
        "kab",
        "kya",
        "kon",
        "kaun",
        "kis",
        "kisne",
        "kyun",
        "kese",
        "kaise",
        "how",
        "what",
        "when",
        "which",
        "who",
        "why",
        "total",
        "kul",
        "sab",
        "saari",
        "saray",
        "report",
        "list",
        "dikhao",
        "dikha",
        "dikhaen",
        "batao",
        "bataen",
        "bataye",
        "show",
        "tell",
        "zyada",
        "ziada",
        "kam",
        "hui",
        "hue",
        "hua",
        "hoi",
        "hoe",
        "gaya",
        "gayi",
        "kal",
        "ہوئی",
        "ہوئے",
        "ہوا",
        "گیا",
        "گئی",
        "کتنا",
        "کتنی",
        "کتنے",
        "کب",
        "کیا",
        "کون",
        "کس",
        "کیوں",
        "کیسے",
        "کل",
        "سب",
        "زیادہ",
        "کم"
    ]
);
// A word of a cancel, a delete or an edit of an entry that already exists (the assistant never
// cancels, rule W1; edits are another card).
words!(
    change_words,
    [
        "cancel",
        "delete",
        "mita",
        "mitao",
        "hatao",
        "hata",
        "undo",
        "edit",
        "badal",
        "badlo",
        "tabdeel",
        "change",
        "theek",
        "durust",
        "sahi",
        "correct",
        "update",
        "wali",
        "waali",
        "wala",
        "wale",
        "منسوخ",
        "ختم",
        "حذف",
        "تبدیل",
        "بدلو",
        "والی",
        "والا",
        "والے"
    ]
);
words!(
    possessive_words,
    ["ki", "ka", "ke", "کی", "کا", "کے", "wali", "والی"]
);
words!(
    unit_words,
    [
        "rupay",
        "rupee",
        "rupees",
        "rupaye",
        "rs",
        "pkr",
        "lakh",
        "lac",
        "lakhs",
        "hazar",
        "hazaar",
        "hazaro",
        "crore",
        "karor",
        "k",
        "thousand",
        "روپے",
        "روپیہ",
        "لاکھ",
        "ہزار",
        "کروڑ"
    ]
);
words!(
    debit_words,
    ["banam", "bnam", "debit", "dr", "بنام", "dena", "lena"]
);
words!(credit_words, ["jama", "jmaa", "credit", "cr", "جمع"]);
words!(shop_words, ["dukan", "dukaan", "shop", "دکان", "dukan ka"]);
words!(
    partner_words,
    [
        "zati",
        "zaati",
        "personal",
        "ذاتی",
        "partner",
        "shirakat",
        "شراکت"
    ]
);
words!(
    return_words,
    ["wapsi", "wapas", "wapis", "return", "واپسی", "واپس"]
);
words!(
    out_words,
    [
        "wapas",
        "wapsi",
        "wapis",
        "nikalo",
        "nikal",
        "nikalna",
        "withdraw",
        "withdrawal",
        "takeback",
        "واپس",
        "واپسی",
        "نکالو"
    ]
);
words!(
    negation_words,
    [
        "nahi", "nahin", "nai", "no", "not", "ghalat", "galat", "نہیں", "غلط"
    ]
);
words!(
    amount_labels,
    ["raqam", "amount", "rupay", "rupaye", "رقم", "rakam"]
);
words!(reason_labels, ["wajah", "wajh", "reason", "وجہ"]);
words!(
    narration_labels,
    ["tafseel", "tafsil", "narration", "detail", "تفصیل"]
);
words!(
    trailing_command,
    [
        "likho",
        "likh",
        "do",
        "karo",
        "kar",
        "dein",
        "den",
        "کریں",
        "کرو",
        "لکھیں",
        "لکھو",
        "دو",
        "دیں",
        "hai",
        "ہے"
    ]
);

/// A word of the text with its key.
struct Token {
    raw: String,
    key: String,
}

fn tokens(text: &str) -> Vec<Token> {
    text.split(|c: char| c.is_whitespace() || matches!(c, ',' | ';' | ':' | '،' | '؛'))
        .map(|w| w.trim_matches(|c: char| matches!(c, '.' | '!' | '"' | '\'' | '(' | ')')))
        .filter(|w| !w.is_empty())
        .map(|w| Token {
            raw: w.to_owned(),
            key: key(w),
        })
        .collect()
}

fn is_digits(word: &str) -> bool {
    !word.is_empty()
        && word.chars().all(|c| {
            c.is_ascii_digit() || ('\u{0660}'..='\u{0669}').contains(&c) || c == '\u{066C}'
        })
}

fn has_digit(word: &str) -> bool {
    word.chars()
        .any(|c| c.is_ascii_digit() || ('\u{0660}'..='\u{0669}').contains(&c))
}

/// A phone as typed: digits and dashes, at least 10 digits, starting with 03 (PRD 4.2).
fn is_phone(word: &str) -> bool {
    let digits: String = word.chars().filter(char::is_ascii_digit).collect();
    digits.len() >= 10
        && digits.starts_with("03")
        && word.chars().all(|c| c.is_ascii_digit() || c == '-')
}

/// A code typed whole: digits starting with a zero, three or more of them (0020).
fn is_code(word: &str) -> bool {
    word.len() >= 3 && word.starts_with('0') && word.chars().all(|c| c.is_ascii_digit())
}

fn any(words: &HashSet<String>, tokens: &[Token]) -> bool {
    tokens.iter().any(|t| words.contains(&t.key))
}

/// True when the text is a clear request to make one new entry. See the module words.
///
/// Example: `hear("akram se 5000 wasooli")` is a receipt whose words are `["akram"]`.
#[must_use]
pub fn hear(input: &str) -> Option<Request> {
    let typed = input.trim();
    if typed.is_empty() || typed.contains('?') || typed.contains('؟') {
        return None;
    }
    let toks = tokens(typed);
    if toks.is_empty() || any(read_words(), &toks) || any(change_words(), &toks) {
        return None;
    }
    // One kind of entry, or none: two ("wasooli, bijli kharcha") would be a list card.
    let kinds: Vec<usize> = [
        receipt_words(),
        payment_words(),
        advance_words(),
        expense_words(),
        capital_words(),
    ]
    .iter()
    .enumerate()
    .filter(|(_, set)| any(set, &toks))
    .map(|(i, _)| i)
    .collect();
    let new_word = toks
        .iter()
        .any(|t| t.key == key("naya") || t.key == key("new") || t.key == key("add"));
    let account_asked = any(account_nouns(), &toks)
        || (new_word && (any(buyer_words(), &toks) || any(seller_words(), &toks)));
    if kinds.len() > 1 || (!kinds.is_empty() && account_asked) {
        return None;
    }
    let has_command = any(command_words(), &toks);
    // "5 hazar" and "2 lakh" hold a digit too; number words ("دو لاکھ") are not read by the number
    // reader, so they are no number here.
    let has_number = toks
        .iter()
        .any(|t| has_digit(&t.raw) && !is_phone(&t.raw) && !is_code(&t.raw));
    let intent = if let Some(&which) = kinds.first() {
        match which {
            0..=2 => {
                // A possessive before the word names an entry that exists ("akram ki wasooli").
                let at = toks.iter().position(|t| {
                    receipt_words().contains(&t.key)
                        || payment_words().contains(&t.key)
                        || advance_words().contains(&t.key)
                })?;
                if at
                    .checked_sub(1)
                    .and_then(|before| toks.get(before))
                    .is_some_and(|before| possessive_words().contains(&before.key))
                {
                    return None;
                }
                if !(has_number || has_command) {
                    return None;
                }
                match which {
                    0 => Intent::Receipt,
                    1 => Intent::Payment,
                    _ => Intent::Advance,
                }
            }
            3 => {
                if !(has_number || has_command) {
                    return None;
                }
                let kind = if any(return_words(), &toks) && any(partner_words(), &toks) {
                    Some(ExpenseKind::PartnerReturn)
                } else if any(partner_words(), &toks) {
                    Some(ExpenseKind::Partner)
                } else if any(shop_words(), &toks) {
                    Some(ExpenseKind::Shop)
                } else {
                    None
                };
                Intent::Expense(kind)
            }
            _ => {
                if !has_command && !any(out_words(), &toks) {
                    return None;
                }
                Intent::Capital {
                    out: any(out_words(), &toks),
                }
            }
        }
    } else if account_asked && has_command {
        let kind = if any(buyer_words(), &toks) {
            Some(AccountKind::Buyer)
        } else if any(seller_words(), &toks) {
            Some(AccountKind::Seller)
        } else {
            None
        };
        Intent::Account(kind)
    } else {
        return None;
    };
    let mut phone: Option<String> = None;
    let mut opening_side: Option<OpeningSide> = None;
    let mut words: Vec<String> = Vec::new();
    for t in &toks {
        if is_phone(&t.raw) {
            if phone.is_none() {
                phone = Some(t.raw.clone());
            }
            continue;
        }
        if is_code(&t.raw) {
            words.push(t.raw.clone());
            continue;
        }
        if has_digit(&t.raw) || is_digits(&t.raw) {
            continue;
        }
        let k = &t.key;
        if matches!(intent, Intent::Account(_)) {
            if debit_words().contains(k) {
                opening_side = Some(OpeningSide::Dr);
                continue;
            }
            if credit_words().contains(k) {
                opening_side = Some(OpeningSide::Cr);
                continue;
            }
            if k == &key("opening") || k == &key("ابتدائی") || k == &key("bakaya") {
                continue;
            }
        }
        let is_kind_word = receipt_words().contains(k)
            || payment_words().contains(k)
            || advance_words().contains(k)
            || expense_words().contains(k)
            || capital_words().contains(k)
            || account_nouns().contains(k)
            || buyer_words().contains(k)
            || seller_words().contains(k)
            || shop_words().contains(k)
            || partner_words().contains(k)
            || return_words().contains(k)
            || out_words().contains(k)
            || command_words().contains(k)
            || filler_words().contains(k)
            || unit_words().contains(k);
        if is_kind_word {
            continue;
        }
        words.push(t.raw.clone());
    }
    let numbers_text = typed
        .split_whitespace()
        .filter(|w| !is_phone(w) && !is_code(w))
        .collect::<Vec<_>>()
        .join(" ");
    Some(Request {
        intent,
        words,
        numbers_text,
        phone,
        opening_side,
    })
}

/// A correction of the open card, or `None` (rule W17). Questions and requests are not corrections.
///
/// Example: `hear_correction("nahi arshad se")` is `Value(["arshad"])`;
/// `hear_correction("raqam 6000 karo")` is `Labeled { key: "amount", text: "6000" }`.
#[must_use]
pub fn hear_correction(input: &str) -> Option<Correction> {
    let typed = input.trim();
    if typed.is_empty() || typed.contains('?') || typed.contains('؟') {
        return None;
    }
    let toks = tokens(typed);
    if toks.is_empty() || any(read_words(), &toks) {
        return None;
    }
    let first = toks.first()?;
    let labeled = |labels: &HashSet<String>, key: &'static str| -> Option<Correction> {
        if !labels.contains(&first.key) {
            return None;
        }
        let rest: Vec<&Token> = toks.iter().skip(1).collect();
        let end = rest
            .iter()
            .rposition(|t| !trailing_command().contains(&t.key))
            .map_or(0, |at| at.saturating_add(1));
        let text = rest
            .iter()
            .take(end)
            .map(|t| t.raw.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        (!text.is_empty()).then_some(Correction::Labeled { key, text })
    };
    if let Some(found) = labeled(amount_labels(), "amount")
        .or_else(|| labeled(reason_labels(), "reason"))
        .or_else(|| labeled(narration_labels(), "narration"))
    {
        return Some(found);
    }
    // "akram nahi arshad": what follows the last negation is the new value.
    let last_no = toks
        .iter()
        .rposition(|t| negation_words().contains(&t.key))?;
    let words: Vec<String> = toks
        .iter()
        .skip(last_no.saturating_add(1))
        .filter(|t| {
            !filler_words().contains(&t.key)
                && !command_words().contains(&t.key)
                && !trailing_command().contains(&t.key)
                && !unit_words().contains(&t.key)
        })
        .map(|t| t.raw.clone())
        .collect();
    (!words.is_empty()).then_some(Correction::Value(words))
}

/// The words of a typed answer without its numbers, their unit words, the filler words and the
/// command words: "bijli ka 3000" is "bijli". The number is read by the number reader, the rest is
/// a name to find.
#[must_use]
pub fn strip_numbers(input: &str) -> String {
    tokens(input)
        .into_iter()
        .filter(|t| {
            !has_digit(&t.raw)
                && !unit_words().contains(&t.key)
                && !filler_words().contains(&t.key)
                && !command_words().contains(&t.key)
        })
        .map(|t| t.raw)
        .collect::<Vec<_>>()
        .join(" ")
}

/// True when the text reads like a question or a report, so it is never taken as an answer to a
/// card's question.
#[must_use]
pub fn reads_like_a_question(input: &str) -> bool {
    let toks = tokens(input);
    input.contains('?') || input.contains('؟') || any(read_words(), &toks)
}

/// The kind of a خرچہ or of a new account named by a typed answer, as the fixed word of the
/// question's choices. `None` when the words say nothing clear.
///
/// Example: `choice_of("kind", "dukan ka")` is `Some("shop")`.
#[must_use]
pub fn choice_of(question_key: &str, input: &str) -> Option<&'static str> {
    let toks = tokens(input);
    if toks.is_empty() {
        return None;
    }
    match question_key {
        "kind" => {
            if any(buyer_words(), &toks) {
                Some("buyer")
            } else if any(seller_words(), &toks) {
                Some("seller")
            } else if any(return_words(), &toks) {
                Some("partner_return")
            } else if any(partner_words(), &toks) {
                Some("partner")
            } else if any(shop_words(), &toks) {
                Some("shop")
            } else {
                None
            }
        }
        "opening_side" => {
            if any(debit_words(), &toks) {
                Some("dr")
            } else if any(credit_words(), &toks) {
                Some("cr")
            } else if any(negation_words(), &toks)
                || toks
                    .iter()
                    .any(|t| t.key == key("koi") || t.key == key("none") || t.key == key("کوئی"))
            {
                Some("none")
            } else {
                None
            }
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn heard(text: &str) -> Request {
        hear(text).unwrap_or_else(|| panic!("{text:?} should be a request"))
    }

    #[test]
    fn a_receipt_with_a_party_and_an_amount() {
        for text in [
            "akram se 5000 wasooli",
            "wasooli akram 5000",
            "akram se 5 hazar wasooli likh do",
            "اکرم سے 5000 وصولی",
        ] {
            let r = heard(text);
            assert_eq!(r.intent, Intent::Receipt, "{text}");
            assert_eq!(r.words.len(), 1, "{text}: {:?}", r.words);
        }
        assert_eq!(heard("akram se 5000 wasooli").words, vec!["akram"]);
        // A code typed whole is the party, never an amount.
        let r = heard("0020 se 5000 wasooli");
        assert_eq!(r.words, vec!["0020"]);
        assert_eq!(r.numbers_text, "se 5000 wasooli");
    }

    #[test]
    fn the_other_vouchers() {
        assert_eq!(heard("rahim ko 4000 adaigi").intent, Intent::Payment);
        assert_eq!(heard("rahim ko 4000 peshgi do").intent, Intent::Advance);
        assert_eq!(
            heard("kharcha add karo").intent,
            Intent::Expense(None),
            "no type said"
        );
        assert_eq!(heard("kharcha add karo").words, Vec::<String>::new());
        let r = heard("bijli ka kharcha 3000");
        assert_eq!(r.intent, Intent::Expense(None));
        assert_eq!(r.words, vec!["bijli"]);
        assert_eq!(
            heard("dukan ka kharcha bijli 3000").intent,
            Intent::Expense(Some(ExpenseKind::Shop))
        );
        assert_eq!(
            heard("zati kharcha wapsi 2000").intent,
            Intent::Expense(Some(ExpenseKind::PartnerReturn))
        );
    }

    #[test]
    fn capital_in_and_out() {
        assert_eq!(
            heard("capital add karo").intent,
            Intent::Capital { out: false }
        );
        assert_eq!(
            heard("capital wapas karo").intent,
            Intent::Capital { out: true }
        );
        assert!(hear("capital").is_none());
        assert!(hear("capital kitna hai").is_none());
    }

    #[test]
    fn a_new_account() {
        for text in ["add the ledger", "khata banao", "naya account"] {
            assert_eq!(heard(text).intent, Intent::Account(None), "{text}");
        }
        let r = heard("naya gahak tariq mehmood 0300-1234567 opening 5000 banam");
        assert_eq!(r.intent, Intent::Account(Some(AccountKind::Buyer)));
        assert_eq!(r.words, vec!["tariq", "mehmood"]);
        assert_eq!(r.phone.as_deref(), Some("0300-1234567"));
        assert_eq!(r.opening_side, Some(OpeningSide::Dr));
        assert!(!r.numbers_text.contains("0300"));
        // Reading a ledger is not making one.
        assert!(hear("akram ka khata dikhao").is_none());
        assert!(hear("akram ka khata").is_none());
    }

    #[test]
    fn questions_edits_and_cancels_are_no_requests() {
        for text in [
            "akram ka wasooli kitni hui?",
            "aaj ki wasooli kitni hui",
            "akram ki wasooli cancel kar do",
            "akram ki aaj wali wasooli 9000 kar do",
            "akram ki wasooli 9000 kar do",
            "kharcha kitna hua",
            "wasooli",
            "akram se 5000 wasooli aur bijli 3000 kharcha",
            "5000",
            "bijli 3000",
        ] {
            assert!(hear(text).is_none(), "{text:?}");
        }
    }

    #[test]
    fn corrections() {
        assert_eq!(
            hear_correction("nahi arshad se"),
            Some(Correction::Value(vec!["arshad".into()]))
        );
        assert_eq!(
            hear_correction("akram nahi arshad"),
            Some(Correction::Value(vec!["arshad".into()]))
        );
        assert_eq!(
            hear_correction("naam ghalat hai, arshad likho"),
            Some(Correction::Value(vec!["arshad".into()]))
        );
        assert_eq!(
            hear_correction("nahi 6000"),
            Some(Correction::Value(vec!["6000".into()]))
        );
        assert_eq!(
            hear_correction("raqam 6000 karo"),
            Some(Correction::Labeled {
                key: "amount",
                text: "6000".into()
            })
        );
        assert_eq!(
            hear_correction("reason bijli ka bill likho"),
            Some(Correction::Labeled {
                key: "reason",
                text: "bijli ka bill".into()
            })
        );
        assert_eq!(hear_correction("akram ka bakaya kitna hai"), None);
        assert_eq!(hear_correction("nahi"), None);
        assert_eq!(hear_correction("shukriya"), None);
    }

    #[test]
    fn choices_by_words() {
        assert_eq!(choice_of("kind", "dukan ka"), Some("shop"));
        assert_eq!(choice_of("kind", "zati"), Some("partner"));
        assert_eq!(choice_of("kind", "zati wapsi"), Some("partner_return"));
        assert_eq!(choice_of("kind", "gahak"), Some("buyer"));
        assert_eq!(choice_of("kind", "bepari"), Some("seller"));
        assert_eq!(choice_of("kind", "bijli"), None);
        assert_eq!(choice_of("opening_side", "banam"), Some("dr"));
        assert_eq!(choice_of("opening_side", "jama"), Some("cr"));
        assert_eq!(choice_of("opening_side", "koi nahi"), Some("none"));
        assert_eq!(choice_of("head", "bijli"), None);
    }
}
