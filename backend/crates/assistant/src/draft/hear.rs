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

use super::DraftAction;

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
    /// Any other action of Phase B (plan 113 T4), found by `more::hear_more`: the rest of روکڑ and
    /// the انڈکس.
    Direct(DraftAction),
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
    /// What the words of a Phase B request say about other boxes: the key of the box and its text
    /// (a fixed word of a choice, or a number as the Owner typed it).
    pub extras: Vec<(&'static str, String)>,
    /// The lines of a جنرل the words give, in order.
    pub lines: Vec<GeneralLine>,
    /// The day the words say and the app can read ("kal", "5 October"). `None` for no day.
    pub day: Option<Day>,
}

/// One line of a جنرل as the words give it: any part may be missing.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GeneralLine {
    /// The words of the account.
    pub account_words: String,
    /// `dr` or `cr`.
    pub side: Option<&'static str>,
    /// The amount as typed.
    pub amount: Option<String>,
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

pub(super) fn key(word: &str) -> String {
    text::search_ur(&text::search_en(word))
}

pub(super) fn set(words: &[&str]) -> HashSet<String> {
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

mod edit;
mod more;
mod ventures;

pub use edit::{
    Day, EditRequest, Said, Target, asks_to_cancel, day_of_words, hear_edit, says_date_change,
    says_edit, without_dates, without_day_words,
};

pub(in crate::draft) use ventures::{
    LineWords, PartnerWords, VentureWords, is_reason_noun, is_venture_noun, names_a_venture,
    parse as parse_ventures, says_money_came, says_paid_by, share_of, shares_choice, source_choice,
    takes_sources,
};

pub(in crate::draft) use more::{general_sides, percent_text};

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
        "adaygi",
        "adagi",
        "ادائیگی",
        "payment"
    ]
);
words!(
    advance_words,
    [
        "peshgi",
        "pishgi",
        "pashgi",
        "peshagi",
        "paishgi",
        "pesgi",
        "پیشگی",
        "advance"
    ]
);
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
        "khol",
        "kholo",
        "kholein",
        "کھول",
        "کھولو",
        "کھولیں",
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
        "lene", "dene", "لینے", "دینے", "se", "ka", "ki", "ke", "ko", "ne", "mein", "mai", "me",
        "per", "par", "pe", "ek", "aik", "hai", "hain", "the", "a", "an", "to", "for", "of",
        "from", "please", "plz", "zara", "jee", "ji", "aaj", "today", "naam", "name", "wala",
        "wali", "ya", "aur", "and", "ab", "bhi", "liye", "liay", "lie", "لیے", "ye", "yeh", "is",
        "us", "my", "mera", "meri", "hamari", "hamara", "کا", "کی", "کے", "کو", "سے", "نے", "میں",
        "پر", "ایک", "ہے", "ہیں", "ذرا", "آج", "نام", "اور", "بھی", "یہ"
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
// Words that say a thing happened. They are in `read_words` for the questions of the reader of
// answers, and are no question alone.
words!(
    happened_words,
    [
        "hui", "hue", "hua", "hoi", "hoe", "gaya", "gayi", "ہوئی", "ہوئے", "ہوا", "گیا", "گئی"
    ]
);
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
// "dena" is never بنام: "5000 dena" means we owe it (جمع), or it is only the end of a command.
words!(
    debit_words,
    ["banam", "bnam", "debit", "dr", "بنام", "lena"]
);
// The side of a جنرل line is only the book word: "ko dena" and "se lena" are asked.
words!(line_debit_words, ["banam", "bnam", "debit", "dr", "بنام"]);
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
// The screen's two helper buttons of a وصولی and an ادائیگی, said in words (PRD FR-7.58, FR-7.59):
// "pura bakaya" (the whole balance) and "purana bill" (the oldest bill).
words!(
    full_words,
    [
        "pura", "poora", "puri", "poori", "full", "saara", "sara", "پورا", "پوری"
    ]
);
words!(
    balance_words,
    [
        "bakaya",
        "baqaya",
        "bqaya",
        "bakaye",
        "balance",
        "hisab",
        "hisaab",
        "بقایا",
        "حساب"
    ]
);
words!(
    oldest_words,
    [
        "purana",
        "purane",
        "purani",
        "oldest",
        "پرانا",
        "پرانے",
        "پرانی"
    ]
);
words!(bill_words, ["bill", "bil", "بل"]);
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
#[derive(Clone)]
pub(super) struct Token {
    pub(super) raw: String,
    pub(super) key: String,
}

fn is_any_digit(c: char) -> bool {
    c.is_ascii_digit()
        || ('\u{0660}'..='\u{0669}').contains(&c)
        || ('\u{06F0}'..='\u{06F9}').contains(&c)
}

/// True when a comma between `before` and `after` is the thousands comma of one number: one to
/// three digits before it, and three after it, or two with another comma next (3,00,000).
/// "1200,40" and "12,15" are two numbers.
fn is_thousands_comma(before: &str, after: &str) -> bool {
    let first = before
        .chars()
        .rev()
        .take_while(|c| is_any_digit(*c))
        .count();
    let group = after.chars().take_while(|c| is_any_digit(*c)).count();
    (1..=3).contains(&first)
        && (group == 3 || (group == 2 && after.chars().nth(group) == Some(',')))
}

/// The parts of a text between its commas, semicolons and new lines. The thousands comma of a
/// number ("10,000") never ends a part.
pub(super) fn parts_of(text: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut start = 0_usize;
    for (at, c) in text.char_indices() {
        let next = at.saturating_add(c.len_utf8());
        let ends = match c {
            ';' | '؛' | '\n' => true,
            ',' | '،' => !is_thousands_comma(
                text.get(..at).unwrap_or_default(),
                text.get(next..).unwrap_or_default(),
            ),
            _ => false,
        };
        if ends {
            parts.push(text.get(start..at).unwrap_or_default());
            start = next;
        }
    }
    parts.push(text.get(start..).unwrap_or_default());
    parts
}

/// Where the number that starts at the word `at` ends, with the unit words after it ("5 hazar",
/// "3 lakh 50 hazar"). `is_unit` and `is_number` say what stands at a place; past the end both are
/// false.
fn number_end(
    is_unit: impl Fn(usize) -> bool,
    is_number: impl Fn(usize) -> bool,
    at: usize,
) -> usize {
    let mut end = at.saturating_add(1);
    let mut after_unit = false;
    loop {
        if is_unit(end) {
            after_unit = true;
        } else if after_unit && is_number(end) && is_unit(end.saturating_add(1)) {
            after_unit = false;
        } else {
            return end;
        }
        end = end.saturating_add(1);
    }
}

/// "2nd", "3ری": the place of a thing, not a count of rupees.
fn is_ordinal(raw: &str) -> bool {
    let rest = raw.trim_start_matches(|c: char| c.is_ascii_digit());
    rest.len() < raw.len()
        && matches!(
            rest,
            "st" | "nd" | "rd" | "th" | "ri" | "ra" | "ری" | "را" | "تھی" | "واں" | "ویں"
        )
}

/// "12-10", "12/10/2026": a date. "5000/-" is money.
fn is_date_like(raw: &str) -> bool {
    let parts: Vec<&str> = raw.split(['-', '/']).collect();
    (2..=3).contains(&parts.len())
        && parts.first().is_some_and(|p| p.len() <= 2)
        && parts
            .iter()
            .all(|p| !p.is_empty() && p.len() <= 4 && p.bytes().all(|b| b.is_ascii_digit()))
}

pub(super) fn tokens(text: &str) -> Vec<Token> {
    parts_of(text)
        .into_iter()
        .flat_map(|part| part.split(|c: char| c.is_whitespace() || c == ':'))
        .map(|w| w.trim_matches(|c: char| matches!(c, '.' | '!' | '"' | '\'' | '(' | ')')))
        .filter(|w| !w.is_empty())
        .map(|w| Token {
            raw: w.to_owned(),
            key: key(w),
        })
        .collect()
}

pub(super) fn is_digits(word: &str) -> bool {
    !word.is_empty()
        && word.chars().all(|c| {
            c.is_ascii_digit() || ('\u{0660}'..='\u{0669}').contains(&c) || c == '\u{066C}'
        })
}

pub(super) fn has_digit(word: &str) -> bool {
    word.chars()
        .any(|c| c.is_ascii_digit() || ('\u{0660}'..='\u{0669}').contains(&c))
}

/// Urdu ۰-۹ and Arabic ٠-٩ as 0-9, so a number typed on an Urdu keyboard is read as one.
fn western_digits(text: &str) -> String {
    const URDU: &str = "۰۱۲۳۴۵۶۷۸۹";
    const ARABIC: &str = "٠١٢٣٤٥٦٧٨٩";
    text.chars()
        .map(|c| {
            URDU.chars()
                .position(|d| d == c)
                .or_else(|| ARABIC.chars().position(|d| d == c))
                .and_then(|i| "0123456789".chars().nth(i))
                .unwrap_or(c)
        })
        .collect()
}

/// A phone as typed: digits and dashes, at least 10 digits, starting with 03 (PRD 4.2).
pub(super) fn is_phone(word: &str) -> bool {
    let digits: String = word.chars().filter(char::is_ascii_digit).collect();
    digits.len() >= 10
        && digits.starts_with("03")
        && word.chars().all(|c| c.is_ascii_digit() || c == '-')
}

/// A code typed whole: digits starting with a zero, three or more of them (0020).
pub(super) fn is_code(word: &str) -> bool {
    word.len() >= 3 && word.starts_with('0') && word.chars().all(|c| c.is_ascii_digit())
}

pub(super) fn any(words: &HashSet<String>, tokens: &[Token]) -> bool {
    tokens.iter().any(|t| words.contains(&t.key))
}

/// True when the text is a clear request to make one new entry. See the module words.
///
/// Example: `hear("akram se 5000 wasooli")` is a receipt whose words are `["akram"]`.
#[must_use]
pub fn hear(input: &str) -> Option<Request> {
    let western = western_digits(input);
    let typed = western.trim();
    if typed.is_empty() || typed.contains('?') || typed.contains('؟') {
        return None;
    }
    let toks = tokens(typed);
    // "wala" is a word of an edit ("akram ki wali wasooli"), but "ادھار رقم والا" is a new person.
    // "hui", "gayi" say that a thing happened ("wasooli hui", "maal kharab ho gayi"): that is a
    // statement to write down (FR-7.94), not a question. A question has its own word or a mark.
    let asks = toks
        .iter()
        .any(|t| read_words().contains(&t.key) && !happened_words().contains(&t.key));
    if toks.is_empty() || asks || (any(change_words(), &toks) && !more::is_new_lent_person(&toks)) {
        return None;
    }
    // باغات and مارکیٹ سفر (Phase C) name their garden or trip, so they are tried before all.
    if let Some(found) = ventures::hear_ventures(typed, &toks) {
        return Some(found);
    }
    // The requests of Phase B have words of their own and are tried first.
    if let Some(found) = more::hear_more(typed, &toks) {
        return Some(found);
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
                // "10000 ki wasooli likho" and "100 ki adaigi" are new vouchers: the amount stands
                // before the possessive. Only a name before it ("akram ki wasooli") is an entry.
                if at
                    .checked_sub(1)
                    .and_then(|before| toks.get(before))
                    .is_some_and(|before| possessive_words().contains(&before.key))
                    && !at
                        .checked_sub(2)
                        .and_then(|number| toks.get(number))
                        .is_some_and(|number| has_digit(&number.raw))
                {
                    return None;
                }
                if !(has_number || has_command || button_of(typed).is_some()) {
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
    let button = button_of(typed).filter(|_| matches!(intent, Intent::Receipt | Intent::Payment));
    let mut phone: Option<String> = None;
    let mut opening_side: Option<OpeningSide> = None;
    let mut words: Vec<String> = Vec::new();
    for (at, t) in toks.iter().enumerate() {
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
                if debit_at(&toks, at) {
                    opening_side = Some(OpeningSide::Dr);
                }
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
        // "partner A": the letter is his name, not the English article.
        let letter = at
            .checked_sub(1)
            .and_then(|b| toks.get(b))
            .is_some_and(|before| partner_words().contains(&before.key))
            && t.raw.eq_ignore_ascii_case("a");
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
            || (filler_words().contains(k) && !letter)
            || happened_words().contains(k)
            || unit_words().contains(k)
            || (button.is_some()
                && (full_words().contains(k)
                    || balance_words().contains(k)
                    || oldest_words().contains(k)
                    || bill_words().contains(k)));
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
        extras: button
            .map(|b| {
                vec![(
                    "amount_button",
                    match b {
                        AmountButton::Full => "full",
                        AmountButton::Oldest => "oldest",
                    }
                    .to_owned(),
                )]
            })
            .unwrap_or_default(),
        lines: Vec::new(),
        day: None,
    })
}

/// Which helper button of the voucher screen the words ask for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AmountButton {
    /// "پورا بقایا": the whole open balance (PRD FR-7.58).
    Full,
    /// "پرانا بل": the oldest open bill.
    Oldest,
}

/// The Owner's own typing for `wanted`, when its words stand together in `said` (compared by their
/// search keys). A box takes this, never the model's spelling (Code Standards Q12).
///
/// Example: `quoted("Akram se 5000 aaye", "akram")` is `Some("Akram")`; "arshad" is `None`.
pub(super) fn quoted(said: &str, wanted: &str) -> Option<String> {
    let wanted = tokens(&western_digits(wanted));
    if wanted.is_empty() {
        return None;
    }
    let said = tokens(&western_digits(said));
    said.windows(wanted.len())
        .find(|window| window.iter().zip(&wanted).all(|(s, w)| s.key == w.key))
        .map(|window| {
            window
                .iter()
                .map(|t| t.raw.as_str())
                .collect::<Vec<_>>()
                .join(" ")
        })
}

/// The words without their days, phones and codes, so none of their digits is read as money.
pub(super) fn money_words(input: &str) -> String {
    let cleaned = without_day_words(input);
    let words: Vec<&str> = cleaned.split_whitespace().collect();
    let mut keep = vec![true; words.len()];
    for (at, raw) in words.iter().enumerate() {
        let word = raw.trim_end_matches(['.', ',', '۔']);
        if is_phone(word) || is_code(word) {
            if let Some(slot) = keep.get_mut(at) {
                *slot = false;
            }
            // A phone typed in two parts ("0300 1234567"): the rest of it is no amount either.
            let prefix = word.len() == 4 && word.starts_with("03");
            let next = at.saturating_add(1);
            if prefix
                && words.get(next).is_some_and(|rest| {
                    (6..=8).contains(&rest.len()) && rest.chars().all(|c| c.is_ascii_digit())
                })
                && let Some(slot) = keep.get_mut(next)
            {
                *slot = false;
            }
        }
        // "5 ko", "2 tareekh": a day of the month said without its month is no amount.
        let next = words.get(at.saturating_add(1)).map(|w| key(w));
        let small = word.len() <= 2 && word.chars().all(|c| c.is_ascii_digit());
        if small
            && next.is_some_and(|n| ko_day_words().contains(&n))
            && let Some(slot) = keep.get_mut(at)
        {
            *slot = false;
        }
    }
    words
        .iter()
        .zip(keep)
        .filter(|(_, keep)| *keep)
        .map(|(word, _)| *word)
        .collect::<Vec<_>>()
        .join(" ")
}

// A small number before one of these is a day of the month ("5 ko", "2 tareekh").
words!(
    ko_day_words,
    ["ko", "tareekh", "tarikh", "taareekh", "date", "کو", "تاریخ"]
);

words!(
    gave_words,
    [
        "diye", "diya", "dia", "dye", "di", "دیے", "دیا", "دی", "دئیے", "دیئے"
    ]
);
words!(
    came_words,
    [
        "aaye", "aaya", "aya", "aye", "aayi", "ayi", "mile", "mila", "mili", "آئے", "آیا", "آئی",
        "ملے", "ملا", "ملی"
    ]
);
words!(took_words, ["liye", "liya", "lia", "لیے", "لیا"]);
words!(to_words, ["ko", "کو"]);
words!(by_words, ["ne", "نے"]);
words!(out_of_words, ["se", "سے"]);
words!(we_words, ["hum", "ham", "main", "mein", "mai", "ہم", "میں"]);

/// Which way an amount went.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum MoneyWay {
    Out,
    In,
}

/// Which way the amount went, only where the words leave no doubt: the amount stands between "ko",
/// "ne" or "se" and its verb. "akram ko 5000 diye" is out; "akram ne 5000 diye" and "akram se 5000
/// aaye" are in. Anything else, and money that came back, says nothing.
pub(super) fn money_way(input: &str) -> Option<MoneyWay> {
    let toks = tokens(&western_digits(input));
    if any(return_words(), &toks) {
        return None;
    }
    // "akram ne" is another person; "ہم نے" is the shop itself.
    let by_another = toks.windows(2).any(|pair| match pair {
        [before, word] => by_words().contains(&word.key) && !we_words().contains(&before.key),
        _ => false,
    });
    let has = |words| any(words, &toks);
    toks.iter()
        .enumerate()
        .filter(|(_, t)| has_digit(&t.raw))
        .find_map(|(at, _)| {
            let before = at.checked_sub(1).and_then(|i| toks.get(i))?;
            let verb = toks
                .iter()
                .skip(at.saturating_add(1))
                .find(|t| !unit_words().contains(&t.key))?;
            let gave = gave_words().contains(&verb.key);
            let received = came_words().contains(&verb.key) || took_words().contains(&verb.key);
            if gave && to_words().contains(&before.key) && !by_another {
                Some(MoneyWay::Out)
            } else if (gave && by_words().contains(&before.key) && by_another && !has(to_words()))
                || (received
                    && out_of_words().contains(&before.key)
                    && !has(by_words())
                    && !has(to_words()))
            {
                Some(MoneyWay::In)
            } else {
                None
            }
        })
}

// "usko 5000 lena hai" is money he is to get.
words!(whom_words, ["usko", "unko", "isko", "usay", "use", "اسے"]);

/// True when the word at `at` puts an opening balance on the بنام side. "lena" does so only as
/// "us se lena": "usko 5000 lena hai" is what we owe him.
fn debit_at(toks: &[Token], at: usize) -> bool {
    toks.get(at).is_some_and(|word| {
        debit_words().contains(&word.key)
            && (word.key != key("lena")
                || (toks
                    .iter()
                    .take(at)
                    .any(|t| out_of_words().contains(&t.key))
                    && !toks
                        .iter()
                        .any(|t| to_words().contains(&t.key) || whom_words().contains(&t.key))))
    })
}

/// "dr" or "cr", when the words say clearly which side an opening balance is on.
pub(super) fn opening_side_of(input: &str) -> Option<&'static str> {
    let toks = tokens(input);
    let debit = (0..toks.len()).any(|at| debit_at(&toks, at));
    match (debit, any(credit_words(), &toks)) {
        (true, false) => Some("dr"),
        (false, true) => Some("cr"),
        _ => None,
    }
}

/// The helper button the words ask for, or `None`. The amount itself is never read from these
/// words: the screen's own read gives it, and the card marks it as a button (rule W7).
///
/// Example: `button_of("pura bakaya")` is `Some(Full)`; `button_of("purana bill")` is
/// `Some(Oldest)`.
#[must_use]
pub fn button_of(input: &str) -> Option<AmountButton> {
    let toks = tokens(input);
    if any(oldest_words(), &toks) && any(bill_words(), &toks) {
        Some(AmountButton::Oldest)
    } else if any(full_words(), &toks) && any(balance_words(), &toks) {
        Some(AmountButton::Full)
    } else {
        None
    }
}

/// A correction of the open card, or `None` (rule W17). Questions and requests are not corrections.
///
/// Example: `hear_correction("nahi arshad se")` is `Value(["arshad"])`;
/// `hear_correction("raqam 6000 karo")` is `Labeled { key: "amount", text: "6000" }`.
#[must_use]
pub fn hear_correction(input: &str) -> Option<Correction> {
    let western = western_digits(input);
    let typed = western.trim();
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
            // "alag", "udhar" and a payable khata word say the kind of a new khata, a new person of
            // ادھار رقم and a payment of a payable khata.
            if let Some(word) = more::choice_of_more("kind", &toks)
                && !any(buyer_words(), &toks)
                && !any(seller_words(), &toks)
            {
                Some(word)
            } else if any(buyer_words(), &toks) {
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
        other => more::choice_of_more(other, &toks),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn heard(text: &str) -> Request {
        hear(text).unwrap_or_else(|| panic!("{text:?} should be a request"))
    }

    /// FR-7.94, WS28, WT07: "hui" and "gayi" say that a thing happened. That is a statement to write
    /// down, and a question still has its own word or its mark.
    #[test]
    fn a_thing_that_happened_is_a_statement_and_no_question() {
        let receipt = heard("akram se 2000 wasooli hui");
        assert!(matches!(receipt.intent, Intent::Receipt), "{receipt:?}");
        assert_eq!(receipt.words, vec!["akram"], "{receipt:?}");
        let spoilt = heard("faisalabad safar ki 2 peti mosambi kharab ho gayi, write off karo");
        assert!(
            matches!(spoilt.intent, Intent::Direct(DraftAction::TripWriteOff)),
            "{spoilt:?}"
        );
        for question in [
            "kitni wasooli hui",
            "akram se 2000 wasooli hui?",
            "kya akram se 2000 wasooli hui",
            "akram ki wasooli kab hui",
        ] {
            assert!(hear(question).is_none(), "{question}");
        }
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
    fn choices_of_phase_b_by_words() {
        assert_eq!(choice_of("person_type", "staff hai"), Some("staff"));
        assert_eq!(
            choice_of("person_type", "bagh ka malik"),
            Some("garden_owner")
        );
        assert_eq!(choice_of("link", "dukan ki taraf se"), Some("shop"));
        assert_eq!(choice_of("item_group", "sabzi"), Some("vegetable"));
        assert_eq!(choice_of("job", "mazdoor"), Some("labour"));
        assert_eq!(choice_of("mode", "tankhwah se"), Some("salary"));
        assert_eq!(choice_of("source", "dusri dukan"), Some("other_shop"));
        assert_eq!(choice_of("side", "gahak ki"), Some("buyer"));
        assert_eq!(choice_of("charge", "mazdoori"), Some("labour"));
        assert_eq!(choice_of("method", "5 %"), Some("percent"));
        assert_eq!(choice_of("l3_side", "jama"), Some("cr"));
        // The kind of a new account or an expense, by the words of Phase B.
        assert_eq!(choice_of("kind", "alag khata"), Some("khata"));
        assert_eq!(choice_of("kind", "udhar wala"), Some("money_lent_person"));
        assert_eq!(choice_of("kind", "adaigi"), Some("payable_khata"));
        // The words that were already there still work.
        assert_eq!(choice_of("kind", "gahak"), Some("buyer"));
        assert_eq!(choice_of("kind", "dukan ka"), Some("shop"));
        assert_eq!(choice_of("job", "kuch aur"), None);
    }

    #[test]
    fn the_helper_buttons_are_asked_for_in_words() {
        assert_eq!(button_of("pura bakaya"), Some(AmountButton::Full));
        assert_eq!(button_of("purana bill"), Some(AmountButton::Oldest));
        assert_eq!(button_of("akram ka bakaya"), None);
        let r = hear("akram se pura bakaya wasooli").unwrap();
        assert_eq!(r.intent, Intent::Receipt);
        assert_eq!(r.words, ["akram"]);
        assert_eq!(r.extras, [("amount_button", "full".to_owned())]);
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
