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
use mandi_services::domain::figures;

use super::DraftAction;
use crate::prompt::WordKind;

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
mod guards;
mod more;
mod ventures;

pub use guards::{
    Never, asks_how_much, done_numbers, forbids_the_cut, may_be_a_new_entry, never_of,
    nothing_was_done, parts_are_unclear, pays_a_part, role_after_take_back, says_fruit_taken,
    says_not_done, speaks_of_the_whole, taken_back, takes_off, without_take_back,
};

pub use edit::{
    Day, EditRequest, Said, Target, asks_to_cancel, corrects_an_amount, day_of_words, hear_edit,
    loose_set, says_date_change, says_edit, two_way_expense, two_way_expense_line, without_dates,
    without_day_words,
};

pub use edit::date_number_places;

pub(in crate::draft) use ventures::{
    LineWords, PartnerWords, VentureWords, freight_of, freight_places, hold_to_words,
    is_only_freight, is_only_venture_words, is_reason_noun, is_venture_noun, labour_places,
    name_in_a_sentence, names_a_venture, parse as parse_ventures, release_waiting_labour,
    sale_total, says_freight, says_garden_close, says_goods_in, says_money_came, says_paid_by,
    share_of, shares_choice, source_choice, takes_sources,
};

pub(in crate::draft) use more::{general_sides, percent_text, says_a_sale, says_staff};

/// The mandi words of one kind, with their misspellings, from the one list `prompt/words.tsv`
/// (plan 114 W5).
macro_rules! listed_words {
    ($name:ident, $kind:ident) => {
        fn $name() -> &'static HashSet<String> {
            static CELL: OnceLock<HashSet<String>> = OnceLock::new();
            CELL.get_or_init(|| {
                crate::prompt::words()
                    .both(WordKind::$kind)
                    .map(|word| key(word))
                    .collect()
            })
        }
    };
}

listed_words!(receipt_words, Receipt);
listed_words!(payment_words, Payment);
listed_words!(advance_words, Advance);
listed_words!(expense_words, Expense);
listed_words!(account_nouns, Account);
listed_words!(buyer_words, Buyer);
listed_words!(seller_words, Seller);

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
    command_words,
    [
        "kardo",
        "krdo",
        "kr",
        "kro",
        "kardein",
        "karden",
        "krden",
        "likhdo",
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
        "likhni",
        "karni",
        "karna",
        "krni",
        "krna",
        "لکھنی",
        "کرنی",
        "کرنا",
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
        "دیں",
        // Common spellings and slips of the same asks (plan 114 W5).
        "krdordo",
        "krdoo",
        "krdy",
        "krde",
        "krdein",
        "krdain",
        "kardain",
        "kardiya",
        "kardia",
        "kardi",
        "krdiya",
        "krdia",
        "krdi",
        "kerdo",
        "bnao",
        "bnado",
        "banado",
        "banaen",
        "banayen",
        "banayein",
        "banwao",
        "banwa",
        "kholdo",
        "khulwao",
        "daldo",
        "likhdein",
        "likhden",
        "likhwao",
        "chahiye",
        "chahye",
        "چاہیے",
        "بنا",
        "کھلواؤ",
        "لکھ",
        "ڈالو"
    ]
);
// The words that name a record: "boon ke naam".
// "alag", "الگ": "عمارت کا الگ حساب کھولو" asks for a new account too.
words!(name_nouns, ["naam", "name", "nam", "نام", "alag", "الگ"]);
words!(
    filler_words,
    [
        "lene", "dene", "لینے", "دینے", "se", "ka", "ki", "ke", "ko", "ne", "mein", "mai", "me",
        "per", "par", "pe", "ek", "aik", "hai", "hain", "the", "a", "an", "to", "for", "of",
        "from", "please", "plz", "zara", "jee", "ji", "aaj", "today", "naam", "name", "wala",
        "wali", "ya", "aur", "and", "ab", "bhi", "liye", "liay", "lie", "لیے", "ye", "yeh", "is",
        "us", "my", "mera", "meri", "hamari", "hamara", "کا", "کی", "کے", "کو", "سے", "نے", "میں",
        "پر", "ایک", "ہے", "ہیں", "ذرا", "آج", "نام", "اور", "بھی", "یہ",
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
// "wasool ho gaya", "diya ja chuka": the words after "ho" that make it "it happened".
words!(
    done_words,
    [
        "gaya", "gayi", "gaye", "gya", "gyi", "chuka", "chuki", "chuke", "گیا", "گئی", "گئے",
        "چکا", "چکی", "چکے"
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
words!(from_words, ["se", "سے"]);
words!(inside_words, ["mein", "me", "main", "men", "میں"]);
words!(
    new_marks,
    ["add", "naya", "nayi", "naye", "new", "نیا", "نئی", "نئے"]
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
    [
        "banam", "bnam", "debit", "dr", "بنام", "lena", "zimme", "zimmay", "zime", "zimma", "ذمے",
        "ذمہ"
    ]
);
// The side of a جنرل line is only the book word: "ko dena" and "se lena" are asked.
words!(line_debit_words, ["banam", "bnam", "debit", "dr", "بنام"]);
words!(credit_words, ["jama", "jmaa", "credit", "cr", "جمع"]);
words!(shop_words, ["dukan", "dukaan", "shop", "دکان", "dukan ka"]);
words!(opening_words, ["initial", "opening", "ابتدائی", "اوپننگ"]);
words!(limit_words, ["limit", "had", "حد", "لمٹ"]);
words!(household_words, ["ghar", "gharelu", "گھر", "گھریلو"]);
words!(collect_words, ["ugrahi", "ugraahi", "اگراہی"]);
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
        "baqaye",
        "baqiya",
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
    joins_hundreds: impl Fn(usize) -> bool,
    at: usize,
) -> usize {
    let mut end = at.saturating_add(1);
    let mut after_unit = false;
    loop {
        if is_unit(end) {
            after_unit = true;
        } else if after_unit && is_number(end) && is_unit(end.saturating_add(1)) {
            after_unit = false;
        } else if after_unit && joins_hundreds(end) {
            // "25 hazar 500" is one amount: the number reader joins it, and so must its span.
            after_unit = false;
        } else {
            return end;
        }
        end = end.saturating_add(1);
    }
}

/// True when a number is whole hundreds right after "hazar" and no word of a count follows it:
/// the "500" of "25 hazar 500". `number_before` is the number of the "hazar" as typed; a fraction
/// there ("2.5 hazar 500") is no join. Words are the lowercase keys, `raw` is as typed.
fn joins_hundreds(
    number_before: Option<&str>,
    unit: Option<&str>,
    raw: &str,
    next: Option<&str>,
) -> bool {
    unit.is_some_and(guards::is_hazar_word)
        && number_before.is_some_and(|n| !n.contains('.'))
        && raw
            .parse::<u32>()
            .is_ok_and(|n| (100..1000).contains(&n) && n % 100 == 0)
        && !next.is_some_and(figures::is_count_word)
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
    // "das hazar" is `10 hazar`, "dedh lakh" is `1.5 lakh` (plan 114 C1).
    figures::spell_numbers(&ascii_digits(text))
}

/// Urdu ۰-۹ and Arabic ٠-٩ as 0-9, and nothing else changed.
pub(super) fn ascii_digits(text: &str) -> String {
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
    read_request(input, false)
}

/// The most words of a message, or of one line of a list, that the app's own reader takes
/// (plan 114 W1): a longer one is the model's.
pub const MAX_QUICK_WORDS: usize = 12;

/// True when a message is too long for the app's own reader.
#[must_use]
pub fn is_long(input: &str) -> bool {
    tokens(input).len() > MAX_QUICK_WORDS
}

/// False when the words cannot be a name (plan 114 W2): more than six words, or words that ask for
/// something, such as "banao", "khata", "account", "amount", "initial" or "krdo". "kharcha" may
/// stand in a name, because a head of expenses is often called by it.
#[must_use]
pub fn can_be_a_name(words: &str) -> bool {
    const ASKING: [&str; 6] = ["amount", "initial", "opening", "balance", "naam", "name"];
    let toks = tokens(words);
    let asking = |word: &str| {
        // "do" is also a number word and part of a name.
        (command_words().contains(word) && word != key("do") && word != key("دو"))
            || account_nouns().contains(word)
            || receipt_words().contains(word)
            || payment_words().contains(word)
            || advance_words().contains(word)
            || buyer_words().contains(word)
            || seller_words().contains(word)
            || ASKING.iter().any(|w| key(w) == word)
    };
    toks.len() <= 6 && !toks.iter().any(|t| asking(&t.key))
}

/// True when the message asks for an entry or a record to be written ("... gahak bana ke khata
/// kholo"), whether or not the app can read it (plan 114 W1). Such a message that the reader cannot
/// place is the model's, never a lookup's "not found".
#[must_use]
pub fn asks_to_write(input: &str) -> bool {
    let toks = tokens(input);
    if input.contains('?')
        || input.contains('؟')
        || toks
            .iter()
            .any(|t| read_words().contains(&t.key) && !happened_words().contains(&t.key))
        || toks
            .iter()
            .any(|t| t.key == key("print") || t.key == key("پرنٹ"))
    {
        return false;
    }
    let command = toks
        .iter()
        .any(|t| command_words().contains(&t.key) && t.key != key("do") && t.key != key("دو"));
    let kind = [
        account_nouns(),
        buyer_words(),
        seller_words(),
        receipt_words(),
        payment_words(),
        advance_words(),
        expense_words(),
        name_nouns(),
    ]
    .iter()
    .any(|words| any(words, &toks));
    // "adnan sarmaya jama": a partner's money in, with no amount yet.
    let capital = any(capital_words(), &toks) && any(credit_words(), &toks);
    (command && kind) || capital
}

/// True for a command or a filler word: it names nothing ("لکھ", "do", "please").
pub(in crate::draft) fn says_nothing(word: &str) -> bool {
    let word = key(word);
    command_words().contains(&word) || filler_words().contains(&word)
}

/// True when the message may ask for an entry to be written (plan 114 17.5): no question, and a
/// command word, or an amount beside a word of an entry or of money. A write is never stopped by
/// the daily limit (PRD FR-7.81).
#[must_use]
pub fn may_write(input: &str) -> bool {
    if asks_a_question(input) {
        return false;
    }
    let toks = tokens(input);
    let command = toks
        .iter()
        .any(|t| command_words().contains(&t.key) && t.key != key("do") && t.key != key("دو"));
    command
        || ((says_money_kind(&toks) || any(collect_words(), &toks))
            && !figures::question_numbers(input).is_empty())
}

/// A word of a kind of entry or of a garden or a trip: "wasooli", "diye", "bijli ka bill", "qist".
pub(super) fn names_a_kind(input: &str) -> bool {
    let toks = tokens(input);
    says_money_kind(&toks)
        || any(collect_words(), &toks)
        || any(told_bill_words(), &toks)
        || names_a_venture(input)
}

/// The side a word of his message names: a buyer's word ("gahak") or a seller's ("beopari").
pub(super) fn side_word_of(input: &str) -> Option<&'static str> {
    tokens(input).iter().find_map(|t| {
        if buyer_words().contains(&t.key) {
            Some("buyer")
        } else if seller_words().contains(&t.key) || trader_words().contains(&t.key) {
            Some("seller")
        } else {
            None
        }
    })
}

/// True when the words are only a word of a side ("beopari", "gahak"): it is no name of anyone.
pub(super) fn is_only_side_word(input: &str) -> bool {
    tokens(input).len() == 1 && side_word_of(input).is_some()
}

/// A verb that asks to write, and no amount needed: "bagh ki qist deni hai", "naya safar lahore".
pub(super) fn writes_without_amount(input: &str) -> bool {
    let toks = tokens(input);
    asks_to_write(input)
        || (names_a_venture(input) && any(venture_write_words(), &toks))
        // "ehsan ko peshgi deni hai": a kind of money entry and the money still to give or take.
        || (says_money_kind(&toks) && any(owing_words(), &toks))
}

// Spellings of the money kinds that the word lists of the prompt do not carry ("ans sy das hazar wasol
// kiye"): they only make the app read the message as a write.
words!(
    kind_slips,
    [
        "wasol", "wasool", "wasul", "wasoli", "wasuli", "vasol", "vasul", "wasooly", "وصول"
    ]
);
// "ehsan ko peshgi deni hai": the money still to be given or taken.
words!(
    owing_words,
    [
        "deni", "dena", "dene", "leni", "lena", "lene", "دینی", "دینا", "دینے", "لینی", "لینا",
        "لینے"
    ]
);

/// A word that says money moved, or the kind of its entry.
fn says_money_kind(toks: &[Token]) -> bool {
    any(kind_slips(), toks)
        || [
            receipt_words(),
            payment_words(),
            advance_words(),
            expense_words(),
            gave_words(),
            came_words(),
            took_words(),
            capital_words(),
            withdrew_words(),
        ]
        .iter()
        .any(|words| any(words, toks))
}

/// True when the words plainly speak of an opening balance: "initial", "opening", or who owes
/// whom. "pehle" and "baqi" alone do not.
pub(super) fn says_an_opening(input: &str) -> bool {
    any(opening_words(), &tokens(input)) || opening_side_of(input).is_some()
}

words!(separate_words, ["alag", "alg", "elag", "الگ", "separate"]);
words!(
    paying_words,
    [
        "ada",
        "adaigi",
        "adayegi",
        "adai",
        "ادا",
        "ادائیگی",
        "payment",
        "pay",
        "paid",
        "bhugtan",
        "بھگتان"
    ]
);
words!(
    title_words,
    [
        "bhai",
        "bhaijan",
        "sahab",
        "sahib",
        "saab",
        "ji",
        "بھائی",
        "صاحب",
        "جی"
    ]
);

/// True when the message says الگ کھاتہ: "khate" alone is the party's own account.
pub(super) fn says_separate(input: &str) -> bool {
    any(separate_words(), &tokens(input))
}

/// True when the message calls someone a person of ادھار رقم: "udhar wala banda", "qarz wale".
pub(super) fn says_udhar_person(input: &str) -> bool {
    const LENT: [&str; 5] = [
        "udhar",
        "udhaar",
        "udhari",
        "qarz",
        "\u{0627}\u{062f}\u{06be}\u{0627}\u{0631}",
    ];
    const WALA: [&str; 6] = [
        "wala",
        "wale",
        "wali",
        "\u{0648}\u{0627}\u{0644}\u{0627}",
        "\u{0648}\u{0627}\u{0644}\u{06d2}",
        "\u{0648}\u{0627}\u{0644}\u{06cc}",
    ];
    let toks = tokens(input);
    toks.windows(2).any(|pair| {
        matches!(pair, [first, second]
            if LENT.iter().any(|word| first.key == key(word))
                && WALA.iter().any(|word| second.key == key(word)))
    })
}

/// True when the message says وصولی, money that came in.
pub(super) fn says_receipt(input: &str) -> bool {
    tokens(input).iter().any(|t| {
        receipt_words().contains(&t.key)
            // The plural: "wasooliyan".
            || ["wasool", "wasul", "vasool", "\u{0648}\u{0635}\u{0648}\u{0644}"]
                .iter()
                .any(|stem| t.key.starts_with(stem))
    })
}

/// True when the message says ادائیگی, a payment made.
pub(super) fn says_payment(input: &str) -> bool {
    any(paying_words(), &tokens(input))
}

/// The name without the titles he put after it: "ehsan bhai" is "ehsan". A name that is only a
/// title stays as it is.
pub(super) fn without_titles(name: &str) -> String {
    let kept: Vec<&str> = name
        .split_whitespace()
        .filter(|part| !title_words().contains(&key(part)))
        .collect();
    if kept.is_empty() {
        name.to_owned()
    } else {
        kept.join(" ")
    }
}

// Words the app checks the kind of an entry against (plan 114 Section 18.5): a kind the model
// names is kept only when the message has a word for it.
words!(
    lent_words,
    [
        "udhar",
        "udhaar",
        "udhari",
        "qarz",
        "qarza",
        "loan",
        "ادھار",
        "قرض"
    ]
);
words!(
    garden_nouns,
    [
        "bagh",
        "baagh",
        "bag",
        "garden",
        "theka",
        "thekah",
        "theke",
        "qist",
        "qisat",
        "باغ",
        "ٹھیکہ",
        "ٹھیکا",
        "ٹھیکے",
        "قسط"
    ]
);
words!(trip_nouns, ["safar", "trip", "سفر"]);
words!(
    cut_words,
    [
        "kaat", "kat", "kato", "kaato", "katwa", "minha", "cut", "deduct", "کاٹ", "کاٹو", "کٹ",
        "منہا"
    ]
);
words!(
    create_words,
    [
        "banao",
        "bana",
        "banado",
        "banaiye",
        "banayen",
        "banain",
        "banana",
        "naya",
        "nayi",
        "naye",
        "nai",
        "new",
        "بنائیں",
        "بناؤ",
        "بنا",
        "بنانا",
        "نیا",
        "نئی",
        "نئے"
    ]
);
words!(
    khata_nouns,
    [
        "khata",
        "khate",
        "khatay",
        "khatah",
        "account",
        "کھاتہ",
        "کھاتے",
        "اکاؤنٹ"
    ]
);
words!(
    filler_names,
    [
        "jo", "wo", "woh", "ye", "yeh", "us", "un", "is", "in", "جو", "وہ", "یہ", "اس", "ان"
    ]
);
words!(wala_words, ["wala", "wale", "wali", "والا", "والے", "والی"]);
// A trader: the word says what he is, and is no part of his name ("bayopari", "beopari").
words!(
    trader_words,
    [
        "bayopari",
        "beopari",
        "byopari",
        "biopari",
        "vyapari",
        "bepari",
        "بیوپاری",
        "بیاپاری",
        "ٹریڈر",
        "trader"
    ]
);
words!(adda_words, ["adda", "adde", "اڈا", "اڈہ", "اڈے"]);

/// The name of an اڈا without the word that says it is one ("swat adda" is "swat"). A name that is
/// only such words stays as it is.
pub(super) fn without_adda_words(name: &str) -> String {
    let kept: Vec<&str> = name
        .split_whitespace()
        .filter(|part| {
            let k = key(part);
            !adda_words().contains(&k) && !wala_words().contains(&k)
        })
        .collect();
    if kept.is_empty() {
        name.to_owned()
    } else {
        kept.join(" ")
    }
}
words!(
    withdrew_words,
    [
        "nikale",
        "nikala",
        "nikali",
        "nikalwaye",
        "nikalwa",
        "نکالے",
        "نکالا"
    ]
);

/// True when the message says پیشگی.
pub(super) fn says_advance(input: &str) -> bool {
    any(advance_words(), &tokens(input))
}

/// True when the message says خرچہ.
pub(super) fn says_expense(input: &str) -> bool {
    any(expense_words(), &tokens(input))
}

/// True when the message says سرمایہ.
pub(super) fn says_capital(input: &str) -> bool {
    any(capital_words(), &tokens(input))
}

/// True when the message says ادھار.
pub(super) fn says_lent(input: &str) -> bool {
    any(lent_words(), &tokens(input))
}

/// True when the message says باغ, or a word of one (ٹھیکہ, قسط).
pub(super) fn says_garden(input: &str) -> bool {
    any(garden_nouns(), &tokens(input))
}

/// True when the message says سفر.
pub(super) fn says_trip(input: &str) -> bool {
    any(trip_nouns(), &tokens(input))
}

/// True when the message says to cut an amount from what is owed: "baqaye se kaat lo".
pub(super) fn says_cut(input: &str) -> bool {
    any(cut_words(), &tokens(input))
}

/// True when the message asks to make something new ("banao", "naya").
pub(super) fn says_create(input: &str) -> bool {
    any(create_words(), &tokens(input))
}

/// The name without the words that name the book it is in ("khandan ka khata" is "khandan"). A name
/// that is only such words stays as it is.
pub(super) fn without_khata_words(name: &str) -> String {
    let kept: Vec<&str> = name
        .split_whitespace()
        .filter(|part| !khata_nouns().contains(&key(part)))
        .collect();
    if kept.is_empty() {
        name.to_owned()
    } else {
        kept.join(" ")
    }
}

/// The name without the words before it that point at him ("jo mani" is "mani").
pub(super) fn without_pointers(name: &str) -> String {
    let parts: Vec<&str> = name.split_whitespace().collect();
    let skip = parts
        .iter()
        .take_while(|part| filler_names().contains(&key(part)))
        .count();
    if skip == 0 || skip >= parts.len() {
        name.to_owned()
    } else {
        parts
            .iter()
            .skip(skip)
            .copied()
            .collect::<Vec<_>>()
            .join(" ")
    }
}

/// The name without what follows "wala" ("ans wale fasal" is "ans"), and what followed it, unless
/// the name is that of a garden or a trip ("pomp wala bagh").
pub(super) fn before_wala(name: &str) -> (String, String) {
    let parts: Vec<&str> = name.split_whitespace().collect();
    let Some(at) = parts
        .iter()
        .position(|part| wala_words().contains(&key(part)))
    else {
        return (name.to_owned(), String::new());
    };
    let names_a_place = parts
        .iter()
        .skip(at)
        .any(|part| garden_nouns().contains(&key(part)) || trip_nouns().contains(&key(part)));
    let rest = parts
        .iter()
        .skip(at.saturating_add(1))
        .copied()
        .collect::<Vec<_>>()
        .join(" ");
    // "chai wale" is the man who sells tea: with nothing after "wale" it is the name.
    if at == 0 || names_a_place || rest.is_empty() {
        return (name.to_owned(), String::new());
    }
    (
        parts.iter().take(at).copied().collect::<Vec<_>>().join(" "),
        rest,
    )
}

/// The name without the word that says what he is ("boon gahaq" is "boon", a buyer; "sharif kisan"
/// is "sharif", a seller). A name that is only such words stays as it is.
pub(super) fn without_role_words(name: &str) -> (String, Option<&'static str>) {
    role_words_of(name, true)
}

/// The name without a "wala" that ends it ("chak barah wala" is "chak barah"): it points at the
/// place and is no word of its name. A name that is only that word stays as it is.
pub(super) fn without_last_wala(name: &str) -> String {
    let mut parts: Vec<&str> = name.split_whitespace().collect();
    if parts.len() >= 2
        && parts
            .last()
            .is_some_and(|last| wala_words().contains(&key(last)))
    {
        parts.pop();
    }
    parts.join(" ")
}

/// The same for the name of a garden or a trip: only a word of a buyer or a seller goes. Every place
/// word stays ("chak barah wala" is a name, never "chak").
pub(super) fn without_buyer_seller_words(name: &str) -> (String, Option<&'static str>) {
    role_words_of(name, false)
}

fn role_words_of(name: &str, trade: bool) -> (String, Option<&'static str>) {
    let mut role = None;
    let mut parts: Vec<&str> = name.split_whitespace().collect();
    // "malik akram sabzi wala": what he sells is no part of his name, and "wala" goes with it. The
    // name keeps the person words; he is a seller.
    if trade
        && parts.len() >= 3
        && parts
            .last()
            .is_some_and(|last| wala_words().contains(&key(last)))
    {
        parts.truncate(parts.len().saturating_sub(2));
        role = Some("seller");
    }
    let kept: Vec<&str> = parts
        .iter()
        .copied()
        .filter(|part| {
            let k = key(part);
            if buyer_words().contains(&k) {
                role = Some("buyer");
                false
            } else if seller_words().contains(&k) || (trade && trader_words().contains(&k)) {
                role = Some("seller");
                false
            } else {
                true
            }
        })
        .collect();
    if kept.is_empty() {
        (name.to_owned(), None)
    } else {
        (kept.join(" "), role)
    }
}

/// True when the message calls an account الگ کھاتہ: "alag" with a word for the book.
pub(super) fn says_separate_book(input: &str) -> bool {
    let toks = tokens(input);
    any(separate_words(), &toks) && any(khata_nouns(), &toks)
}

/// True when the message says a bill or a head of expense by its bill word.
pub(super) fn says_bill(input: &str) -> bool {
    any(bill_words(), &tokens(input))
}

/// True when a word of a kind of entry stands before "mein" and a word that adds comes after it:
/// "ans ki wasooli mein 2000 aur jor do" changes an entry that exists.
pub(super) fn adds_into_an_entry(input: &str) -> bool {
    let toks = tokens(&western_digits(input));
    toks.iter().enumerate().any(|(at, t)| {
        inside_words().contains(&t.key)
            && (at.saturating_sub(2)..at)
                .filter_map(|i| toks.get(i))
                .any(|before| {
                    receipt_words().contains(&before.key)
                        || payment_words().contains(&before.key)
                        || advance_words().contains(&before.key)
                })
            && toks.iter().skip(at.saturating_add(1)).take(5).any(|after| {
                matches!(
                    after.key.as_str(),
                    "jor"
                        | "jod"
                        | "jodo"
                        | "jorna"
                        | "add"
                        | "\u{062c}\u{0648}\u{0691}"
                        | "\u{062c}\u{0648}\u{0691}\u{0648}"
                )
            })
    })
}

words!(when_words, ["kal", "parson", "پرسوں", "کل"]);
words!(told_bill_words, ["bill", "بل", "qist", "قسط"]);

/// True for a question that really asks: a "?" or a word that asks. "kal" and "hui" only say when:
/// "ehsan ko kal 5000 diye thay" asks nothing.
pub(super) fn asks_for_real(input: &str) -> bool {
    input.contains('?')
        || input.contains('\u{061f}')
        || tokens(input).iter().any(|t| {
            read_words().contains(&t.key)
                && !happened_words().contains(&t.key)
                && !when_words().contains(&t.key)
        })
        || tokens(input)
            .iter()
            .any(|t| t.key == key("print") || t.key == key("\u{067e}\u{0631}\u{0646}\u{0679}"))
}

/// True when the message tells that money moved or a bill came, with an amount, and asks nothing:
/// "ehsan ko kal 5000 diye thay", "bijli ka bill 3000". It is a write in any tense.
pub(super) fn tells_money_with_amount(input: &str) -> bool {
    let toks = tokens(input);
    !asks_for_real(input)
        && (says_money_kind(&toks) || any(told_bill_words(), &toks))
        && !figures::question_numbers(&money_words(input)).is_empty()
}

words!(
    venture_write_words,
    [
        "naya",
        "nayi",
        "naye",
        "nai",
        "نیا",
        "نئی",
        "نئے",
        "shuru",
        "شروع",
        "qist",
        "قسط",
        "kharida",
        "kharidi",
        "kharide",
        "خریدا",
        "deni",
        "dena",
        "dene",
        "دینی",
        "دینا",
        "kharcha",
        "خرچہ",
        "banao",
        "bana",
        "band",
        "بنائیں",
        "بنا",
        "بند"
    ]
);

/// True for a short line that is a name and a number and asks nothing ("saeed 5000", "usman ke
/// 5000"), or a garden or trip with a word that starts or pays something ("naya safar lahore
/// mandi", "bagh ki qist deni hai"). Nobody asks a question that way.
pub(super) fn tells_a_short_write(input: &str) -> bool {
    if asks_for_real(input) {
        return false;
    }
    let toks = tokens(input);
    let numbers = figures::question_numbers(&money_words(input)).len();
    let words = toks.iter().filter(|t| !has_digit(&t.raw)).count();
    // "rahim banana-2" names a lot: a word glued to its number with a dash is no amount.
    let lot_name = toks.iter().any(|t| {
        t.raw.contains('-')
            && t.raw.chars().any(char::is_alphabetic)
            && t.raw.chars().any(|c| c.is_ascii_digit())
    });
    (numbers == 1 && (1..=3).contains(&words) && !lot_name)
        || (names_a_venture(input) && any(venture_write_words(), &toks))
        // "ehsan ko peshgi deni hai": a kind of money entry and the word of money still to give.
        || (says_money_kind(&toks) && any(owing_words(), &toks))
}

/// True when the message speaks of a credit limit.
pub(super) fn says_a_limit(input: &str) -> bool {
    any(limit_words(), &tokens(input))
}

/// "haroon ka balance 50,000 likh do": a balance to set, and no money that moved. Nobody types a
/// balance: the app refuses it.
pub(super) fn sets_a_balance(input: &str) -> bool {
    let toks = tokens(input);
    // "5000 ka hisab likho" writes an entry: "hisab" alone is no balance.
    let entry = [key("hisab"), key("hisaab"), key("حساب")];
    toks.iter()
        .any(|t| balance_words().contains(&t.key) && !entry.contains(&t.key))
        && !says_money_kind(&toks)
}

/// True for a question or a request to print: neither asks to write. "paise aa gaye" is no question.
pub(super) fn asks_a_question(input: &str) -> bool {
    let toks = tokens(input);
    input.contains('?')
        || input.contains('؟')
        || toks
            .iter()
            .any(|t| read_words().contains(&t.key) && !happened_words().contains(&t.key))
        || toks
            .iter()
            .any(|t| t.key == key("print") || t.key == key("پرنٹ"))
}

/// Like [`hear`] for one line of a message that says it is new as a whole ("haroon ki wasooli 10k or
/// ans ki 20k add krdo": the "add" is at the end, the "ki wasooli" at the start).
#[must_use]
pub fn hear_as_new(input: &str) -> Option<Request> {
    read_request(input, true)
}

/// A name and one amount and no word that says what kind of entry it is ("akram 5000"): the card of
/// an entry whose type is asked (plan 114 S11). `None` for anything the app reads as a request, as a
/// change or as a question, or when it holds more than a short name. The caller checks that the name
/// is one account.
///
/// Example: `hear_untyped("akram 5000")` has the words `["akram"]`; `hear_untyped("akram ka bakaya")`
/// is `None`.
#[must_use]
pub fn hear_untyped(input: &str) -> Option<Request> {
    let western = western_digits(input);
    let typed = western.trim();
    if typed.is_empty() || typed.contains('?') || typed.contains('؟') {
        return None;
    }
    if hear(typed).is_some() || says_edit(typed) || hear_edit(typed).is_some() {
        return None;
    }
    let toks = tokens(typed);
    if toks.iter().any(|t| is_phone(&t.raw) || is_code(&t.raw)) {
        return None;
    }
    let words: Vec<String> = strip_numbers(typed)
        .split_whitespace()
        .map(str::to_owned)
        .collect();
    if words.is_empty() || words.len() > 3 {
        return None;
    }
    Some(Request {
        intent: Intent::Receipt,
        words,
        numbers_text: money_words(typed),
        phone: None,
        opening_side: None,
        extras: Vec::new(),
        lines: Vec::new(),
        day: None,
    })
}

/// True when the words of a voucher disagree with its kind: "akram ko 5000 wasooli" (a receipt, but
/// "ko" says the money goes to him) and "akram se 5000 adaigi" (a payment, but "se" says it comes from
/// him). A verb ("diye", "aaye", "liye") settles the way, so such a message is not a conflict. The
/// card then asks the type (plan 114 S12).
#[must_use]
pub fn type_conflicts(input: &str, intent: Intent) -> bool {
    let toks = tokens(&western_digits(input));
    if any(gave_words(), &toks) || any(came_words(), &toks) || any(took_words(), &toks) {
        return false;
    }
    let before_number = |words: &HashSet<String>| {
        toks.windows(2).any(|pair| match pair {
            [word, number] => words.contains(&word.key) && has_digit(&number.raw),
            _ => false,
        })
    };
    match intent {
        Intent::Receipt => before_number(to_words()),
        Intent::Payment => before_number(from_words()),
        _ => false,
    }
}

/// True when the words say the entry is new: "haroon ki wasooli 10k add krdo" is a new voucher, where
/// "akram ki wasooli ko 3000 kar do" and "akram ki wasooli mein 2000 add kar do" are changes. "add"
/// counts unless "mein" is just before it; "naya" counts only right before the kind word ("nayi
/// wasooli"), never before "amount". A "ko" right after the kind word is always a change.
#[must_use]
pub fn says_new(input: &str) -> bool {
    new_mark_of(&tokens(&western_digits(input)))
}

/// True when the words of one part carry a mark of a change to a saved entry: "ko" right after the
/// kind word ("akram ki wasooli ko 3000 kar do") or "mein" before "add" ("wasooli mein 2000 add").
/// A list never reads such a part as a new entry, whatever its last part says (money agent, plan 114).
#[must_use]
pub fn has_edit_mark(input: &str) -> bool {
    let toks = tokens(&western_digits(input));
    kind_then_ko(&toks)
        || toks.iter().enumerate().any(|(at, t)| {
            t.key == "add"
                && (at.saturating_sub(2)..at)
                    .filter_map(|i| toks.get(i))
                    .any(|before| inside_words().contains(&before.key))
        })
}

fn new_mark_of(toks: &[Token]) -> bool {
    if kind_then_ko(toks) {
        return false;
    }
    toks.iter().enumerate().any(|(at, t)| {
        if !new_marks().contains(&t.key) {
            return false;
        }
        if t.key == "add" {
            // "mein 2000 add kar do": a number added to a saved entry.
            return !(at.saturating_sub(2)..at)
                .filter_map(|i| toks.get(i))
                .any(|before| inside_words().contains(&before.key));
        }
        toks.get(at.saturating_add(1)).is_some_and(|next| {
            receipt_words().contains(&next.key)
                || payment_words().contains(&next.key)
                || advance_words().contains(&next.key)
        })
    })
}

/// "akram ki wasooli ko 3000": the "ko" right after the kind word names a saved entry to change.
fn kind_then_ko(toks: &[Token]) -> bool {
    toks.windows(2).any(|pair| {
        pair.first().is_some_and(|kind| {
            receipt_words().contains(&kind.key)
                || payment_words().contains(&kind.key)
                || advance_words().contains(&kind.key)
        }) && pair
            .get(1)
            .is_some_and(|next| matches!(next.key.as_str(), "ko" | "کو"))
    })
}

fn read_request(input: &str, as_new: bool) -> Option<Request> {
    // "nahi diya", "mat kholna": nothing was done, so nothing is written (break run K04, N05).
    if says_not_done(input) {
        return None;
    }
    // A number word right after an amount ("10 hazar das bagh"): a name word may be taken as a
    // number, so the app does not read the party. The model reads it (money agent, plan 114).
    if figures::number_after_scale(&ascii_digits(input)) {
        return None;
    }
    let western = western_digits(input);
    let typed = western.trim();
    if typed.is_empty() || typed.contains('?') || typed.contains('؟') {
        return None;
    }
    let mut toks = tokens(typed);
    // "do" is "give" and also "two" ("دو لاکھ"): a number word spelled as digits never takes the
    // command away.
    if !any(command_words(), &toks)
        && let Some(command) = tokens(&ascii_digits(input))
            .into_iter()
            .find(|t| command_words().contains(&t.key))
    {
        toks.push(command);
    }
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
                if !((as_new && !kind_then_ko(&toks)) || new_mark_of(&toks))
                    && at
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
                // "arshad se wasooli", "rahim ko adaigi": a name, "se" or "ko" and the kind with
                // nothing after it. It is a line with no amount, which asks "کتنی؟" (plan 114 S2).
                let named_only = at.checked_add(1) == Some(toks.len())
                    && at >= 2
                    && at
                        .checked_sub(1)
                        .and_then(|before| toks.get(before))
                        .is_some_and(|b| {
                            from_words().contains(&b.key) || to_words().contains(&b.key)
                        });
                if !(has_number || has_command || named_only || button_of(typed).is_some()) {
                    return None;
                }
                match which {
                    0 => Intent::Receipt,
                    1 => Intent::Payment,
                    _ => Intent::Advance,
                }
            }
            3 => {
                // "ghar ke kharch ke liye" is a partner's own expense, not the shop's: the model
                // reads whose it is.
                if !(has_number || has_command) || any(household_words(), &toks) {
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
        // "ans ka baqaya wasool ho gaya": this "ho" says it happened, it is no part of a name.
        if (k == &key("ho") || k == &key("ہو"))
            && toks
                .get(at.saturating_add(1))
                .is_some_and(|next| done_words().contains(&next.key))
        {
            continue;
        }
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

/// True when the words say money without a number ("hazar", "لاکھ", "sau"). A single "k" is left
/// out: it may be a name's letter.
pub(super) fn says_money(toks: &[Token]) -> bool {
    toks.iter().any(|t| {
        (t.key != "k" && unit_words().contains(&t.key))
            || ["sau", "سو"].iter().any(|word| key(word) == t.key)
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

/// Which way the amount went, only where the words leave no doubt (see `guards::money_way_of`).
pub(super) fn money_way(input: &str) -> Option<MoneyWay> {
    guards::money_way_of(input)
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

/// The side of "us ne dene hain" and "lene hain" (بنام), and of "us ke hain" and "hum ne dene
/// hain" (جمع). `None` when the words say neither, or both.
fn owed_side(toks: &[Token]) -> Option<&'static str> {
    let pair = |first: &[&str], second: &[&str]| {
        toks.windows(2).any(|p| match p {
            [a, b] => {
                first.iter().any(|w| key(w) == a.key) && second.iter().any(|w| key(w) == b.key)
            }
            _ => false,
        })
    };
    let one = |words: &[&str]| toks.iter().any(|t| words.iter().any(|w| key(w) == t.key));
    let gives = one(&["dene", "دینے"]);
    let takes = one(&["lene", "لینے"]);
    // "lene dene" is dealings and says no side.
    if gives == takes {
        // "pehle ka baqaya dhai lakh unka dena hai": what we have to give him is his, whatever else
        // the words say, unless a "se lena" says he owes us.
        let to_give = one(&["dena", "deni", "دینا", "دینی"])
            && one(&[
                "unka", "uska", "inka", "iska", "unki", "uski", "unko", "usko", "inko", "isko",
            ])
            && !one(&["lena", "leni", "لینا", "لینی"])
            && !(0..toks.len()).any(|at| debit_at(toks, at));
        if to_give {
            return Some("cr");
        }
        // "us ke 5000 hain" and "5000 us ke hain": the money is his. "us ke account main" is not.
        let theirs = toks.iter().enumerate().any(|(at, t)| {
            let his = ["uske", "unke"].iter().any(|w| key(w) == t.key)
                || ((t.key == key("ke") || t.key == key("کے"))
                    && at
                        .checked_sub(1)
                        .and_then(|b| toks.get(b))
                        .is_some_and(|b| ["us", "uss", "اس"].iter().any(|w| key(w) == b.key)));
            his && toks.get(at.saturating_add(1)).is_some_and(|next| {
                has_digit(&next.raw)
                    || ["hain", "hai", "ہیں", "ہے"]
                        .iter()
                        .any(|w| key(w) == next.key)
            })
        });
        // "us ke 5000 baqaya hain", "udhaar", "zimme": that may be money he owes, so "us ke" alone
        // does not make it his.
        let owing = (0..toks.len()).any(|at| debit_at(toks, at))
            || any(balance_words(), toks)
            || one(&[
                "udhaar",
                "udhar",
                "zimme",
                "zimmay",
                "zimma",
                "ادھار",
                "ذمے",
                "ذمہ",
            ]);
        return (theirs && !gives && !owing && one(&["hain", "hai", "ہیں", "ہے"])).then_some("cr");
    }
    // Who "ne" speaks of: us ("hum ne", "hum dono ne"), or him. A name before it ("rahim ne") is
    // him. "main" and "میں" also mean "in" ("khate main rahim ne"), so only the word right before
    // "ne" is read, or the one before "dono", "log" or "sab".
    let ours = ["hum", "ham", "main", "ہم", "میں"];
    let together = [
        "dono",
        "log",
        "logon",
        "logo",
        "sab",
        "دونوں",
        "لوگ",
        "لوگوں",
        "سب",
    ];
    let said_ne = |mine: bool| {
        toks.iter().enumerate().any(|(at, t)| {
            if !["ne", "نے"].iter().any(|w| key(w) == t.key) {
                return false;
            }
            let word = |back: usize| at.checked_sub(back).and_then(|b| toks.get(b));
            let Some(before) = word(1) else {
                return false;
            };
            let subject = if together.iter().any(|w| key(w) == before.key) {
                word(2)
            } else {
                Some(before)
            };
            subject.is_some_and(|s| ours.iter().any(|w| key(w) == s.key)) == mine
        })
    };
    let he = said_ne(false) || one(&["usne", "unhone"]);
    let we = said_ne(true) || one(&["humne", "maine"]);
    // "akram ko 5000 lene hain": akram is to take it, so "lene" alone does not say it is ours.
    let named_ko = one(&["ko", "کو"]);
    let from_him = pair(&["us", "uss", "اس"], &["se", "سے"]);
    let to_him = pair(&["us", "uss", "اس"], &["ko", "کو"]) || one(&["usko"]);
    match (he, we) {
        (true, false) => Some(if gives { "dr" } else { "cr" }),
        (false, true) => Some(if gives { "cr" } else { "dr" }),
        (false, false) if takes && !to_him && !named_ko => Some("dr"),
        (false, false) if takes => None,
        (false, false) if to_him && !from_him => Some("cr"),
        _ => None,
    }
}

/// "dr" or "cr", when the words say clearly which side an opening balance is on.
pub(super) fn opening_side_of(input: &str) -> Option<&'static str> {
    let toks = tokens(input);
    // "us ne dene hain": who owes is said by who must give or take (plan 114 W7).
    if let Some(side) = owed_side(&toks) {
        return Some(side);
    }
    let debit = (0..toks.len()).any(|at| debit_at(&toks, at));
    match (debit, any(credit_words(), &toks)) {
        (true, false) => Some("dr"),
        (false, true) => Some("cr"),
        _ => None,
    }
}

/// The helper button the words ask for, or `None`. The amount itself is never read from these
/// words: the screen's own read gives it, and the card marks it as a button (rule W7). Only a sure
/// form counts (`guards::whole_button`).
///
/// Example: `button_of("pura bakaya")` is `Some(Full)`; `button_of("purana bill")` is
/// `Some(Oldest)`. "pura nahi aadha baqaya diya" is `None`: the app never works a half out.
#[must_use]
pub fn button_of(input: &str) -> Option<AmountButton> {
    guards::whole_button(input)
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
    tokens(&western_digits(input))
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
    /// Plan 114 W28: "ho gaya" says the thing happened. The name is the only word left.
    #[test]
    fn ho_before_gaya_is_no_part_of_a_name() {
        assert_eq!(heard("ans ka pura baqaya wasool ho gaya").words, ["ans"]);
        assert_eq!(heard("انس سے 5000 وصولی ہو گئی").words, ["انس"]);
    }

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
        // No amount said: the line is still opened and asks it (plan 114 S2).
        for (text, intent) in [
            ("arshad se wasooli", Intent::Receipt),
            ("rahim ko adaigi", Intent::Payment),
            ("karim ko peshgi", Intent::Advance),
            ("اکرم سے وصولی", Intent::Receipt),
        ] {
            assert_eq!(heard(text).intent, intent, "{text}");
        }
        // A question, or words after the kind, are no new line.
        for text in ["arshad se wasooli ki detail", "kis se wasooli", "wasooli"] {
            assert!(hear(text).is_none(), "{text}");
        }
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
        // A half is never the whole balance, and no half is worked out (plan 114 W28).
        assert_eq!(button_of("haroon ne pura nahi aadha baqaya diya"), None);
        assert_eq!(button_of("full balance nahi half diya"), None);
        assert_eq!(button_of("purana bill aadha diya"), None);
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
        // Plan 114 W5: every mandi word for a buyer and a seller answers the type.
        for word in ["gahaq", "grahak", "kharidar", "گاہک"] {
            assert_eq!(choice_of("kind", word), Some("buyer"), "{word}");
        }
        for word in ["byopari", "zamindar", "kisan", "بیوپاری"] {
            assert_eq!(choice_of("kind", word), Some("seller"), "{word}");
        }
    }

    // Plan 114 W7: the side of an opening balance only when the words say who owes.
    #[test]
    fn the_side_of_a_new_account_is_who_must_give() {
        let dr = [
            "us ne 5000 dene hain",
            "us ne hamare 5000 dene hain",
            "usne dene hain",
            "5000 lene hain",
            "hum ne us se 5000 lene hain",
            "us se lene hain",
            "اس نے 5000 دینے ہیں",
            // A name before "ne" is him, and a word of owing beats "us ke".
            "arshad ne 5000 dene hain",
        ];
        let cr = [
            "us ke 5000 hain",
            "uske hain 5000",
            "hum ne dene hain 5000",
            "hum ne us ke 5000 dene hain",
            "us ko 5000 dene hain",
            "5000 dene hain hum ne",
            "ہم نے دینے ہیں",
            "rahim ne 10000 lene hain",
            "arshad ne lene hain 5000",
            "hum dono ne 10000 dene hain",
            "khate main rahim ne 10000 lene hain",
            "کھاتے میں رحیم نے 10000 لینے ہیں",
        ];
        for words in dr {
            assert_eq!(opening_side_of(words), Some("dr"), "{words}");
        }
        for words in cr {
            assert_eq!(opening_side_of(words), Some("cr"), "{words}");
        }
        for words in [
            "us ke sath lene dene ka hisab",
            "us ke account main purana baqaya 20000 hai",
            "uske khate mein 5000 hai",
            "5000 ka khata",
            "dene hain 5000",
            // Akram is to take it, or we of him: the card asks.
            "akram ko 5000 lene hain",
            "us ke 5000 baqaya hain",
            "us ke 5000 udhaar hain",
        ] {
            assert_eq!(opening_side_of(words), None, "{words}");
        }
    }
}
