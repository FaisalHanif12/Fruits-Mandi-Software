//! What the app understands of an edit request without the model (PRD FR-7.95, plan 113 Sections
//! 4.2, 5.1 and 24). Pure: it reads words, never the books.
//!
//! Words are an edit only when they point at something that is already saved: the entry's number
//! ("wasooli 14 ki raqam 9000"), "... wali ..." ("akram ki aaj wali wasooli 9000 kar do"), "... ki
//! raqam ..." or an edit word. A cancel or a delete is never an edit (rule W1), and a question is
//! never one.
//!
//! No number is ever made up: the new value is the one number left after the words that name the
//! entry are set aside. Two left, or a decimal, is no value, and the card keeps the saved one
//! (rule W7).
//!
//! Example: "akram ki 10000 wali wasooli 9000 kar do" is a وصولی, saved amount 10000, party words
//! `akram`, new value `9000`.

use std::collections::HashSet;
use std::sync::OnceLock;

use mandi_services::domain::figures::{self, NumberUnit};

use super::{
    Token, advance_words, any, capital_words, command_words, expense_words, filler_words,
    has_digit, is_code, is_date_like, is_phone, number_end, out_words, partner_words,
    payment_words, percent_text, receipt_words, return_words, set, shop_words, tokens,
    trailing_command, unit_words, western_digits,
};
use crate::draft::DraftAction;

/// The day the words give for the entry they mean.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Day {
    /// "aaj".
    Today,
    /// "kal": in an edit it is yesterday.
    Yesterday,
    /// A typed date. Without a year it is a date of this year.
    On {
        /// The day of the month.
        day: u32,
        /// The month.
        month: u32,
        /// The year, when typed.
        year: Option<i32>,
    },
}

/// What the words say must change.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Said {
    /// The new amount (or the new value of a rule), as the digits of the Owner's one number.
    pub value: Option<String>,
    /// The value was said as a percent, so a rule's method becomes percent too.
    pub percent: bool,
    /// Named boxes: the key of the box and the words for it.
    pub boxes: Vec<(&'static str, String)>,
    /// The words ask for another date. Dates never change (PRD FR-7.96).
    pub date_change: bool,
}

/// What kind of saved thing the words mean.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// A voucher or a پھل entry, of one of these kinds.
    Entries(Vec<DraftAction>),
    /// A record of the انڈکس that is an account.
    Account,
    /// A record of one list.
    List(DraftAction),
    /// A commission rule.
    Rule,
}

/// A clear edit request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditRequest {
    /// What it means.
    pub target: Target,
    /// The entry's number in its series.
    pub number: Option<i64>,
    /// The entry's day.
    pub day: Option<Day>,
    /// The amount the entry has now ("10000 wali").
    pub old_amount: Option<i64>,
    /// The words of the party, head, partner or record.
    pub words: Vec<String>,
    /// What must change.
    pub said: Said,
}

words!(
    edit_words,
    [
        "edit",
        "badal",
        "badlo",
        "badlein",
        "tabdeel",
        "change",
        "theek",
        "thik",
        "durust",
        "sahi",
        "correct",
        "update",
        "tarmeem",
        "تبدیل",
        "بدلو",
        "بدل",
        "بدلیں",
        "درست",
        "ٹھیک",
        "ترمیم",
        "صحیح"
    ]
);
words!(
    cancel_words,
    [
        "cancel",
        "delete",
        "mita",
        "mitao",
        "hatao",
        "hata",
        "undo",
        "khatam",
        "منسوخ",
        "ختم",
        "حذف",
        "مٹاؤ",
        "ہٹاؤ"
    ]
);
words!(
    ask_words,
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
        "کتنا",
        "کتنی",
        "کتنے",
        "کب",
        "کیا",
        "کون",
        "کس",
        "کیوں",
        "کیسے",
        "بتاؤ",
        "دکھاؤ"
    ]
);
words!(
    new_words,
    [
        "naya",
        "nayi",
        "naye",
        "new",
        "add",
        "banao",
        "نیا",
        "نئی",
        "نئے",
        "بناؤ",
        "بنائیں"
    ]
);
// "bijli wala kharcha 3500 likho" writes a new one.
words!(
    write_words,
    [
        "likho",
        "likh",
        "likhein",
        "darj",
        "dalo",
        "daalo",
        "lagao",
        "لکھو",
        "لکھیں",
        "درج"
    ]
);
words!(
    wali_words,
    ["wali", "waali", "wala", "wale", "والی", "والا", "والے"]
);
words!(number_words, ["number", "nambar", "numbar", "num", "نمبر"]);
words!(
    link_words,
    [
        "ki", "ka", "ke", "ko", "mein", "mai", "me", "کی", "کا", "کے", "کو", "میں"
    ]
);
words!(possessives, ["ki", "ka", "ke", "کی", "کا", "کے"]);
words!(today_words, ["aaj", "today", "آج"]);
words!(yesterday_words, ["kal", "yesterday", "کل"]);
words!(
    date_labels,
    ["tarikh", "tareekh", "tareeq", "date", "تاریخ"]
);
words!(
    instead_words,
    [
        "jagah",
        "jaga",
        "bajaye",
        "bjaye",
        "nahi",
        "nahin",
        "بجائے",
        "جگہ",
        "نہیں"
    ]
);
// Words of the sentence that name nothing.
words!(
    sentence_words,
    [
        "wo",
        "woh",
        "jo",
        "usko",
        "isko",
        "uski",
        "iski",
        "uska",
        "iska",
        "karni",
        "karna",
        "karein",
        "karain",
        "thi",
        "tha",
        "thay",
        "hui",
        "hua",
        "huwa",
        "gayi",
        "gaya",
        "gai",
        "likhi",
        "likha",
        "sirf",
        "bas",
        "ho",
        "hoga",
        "hogi",
        "honi",
        "chahiye",
        "chahye",
        "entry",
        "andraj",
        "voucher",
        "ghalat",
        "galat",
        "غلط",
        "وہ",
        "جو",
        "تھی",
        "تھا",
        "ہو",
        "گئی",
        "گیا",
        "اندراج",
        "کرنی",
        "کرنا",
        "چاہیے"
    ]
);
words!(amount_names, ["raqam", "rakam", "amount", "رقم"]);
words!(
    general_kind,
    [
        "journal", "jarnal", "jaizal", "jernal", "general", "جنرل", "جرنل"
    ]
);
words!(
    lent_kind,
    ["udhar", "udhaar", "qarz", "qarza", "loan", "ادھار", "قرض"]
);
words!(fruit_kind, ["phal", "fruit", "پھل"]);
words!(alag_kind, ["alag", "الگ"]);
words!(
    khata_noun,
    [
        "khata",
        "khaata",
        "khatay",
        "account",
        "ledger",
        "کھاتہ",
        "کھاتا",
        "کھاتے"
    ]
);
words!(
    rule_kind,
    ["rule", "rules", "usool", "usul", "qaida", "اصول", "قاعدہ"]
);
words!(
    charge_names,
    [
        "commission",
        "kamishan",
        "comission",
        "laga",
        "mazdoori",
        "munshiana",
        "کمیشن",
        "لاگا",
        "مزدوری",
        "منشیانہ"
    ]
);
words!(item_noun, ["item", "jins", "جنس", "آئٹم"]);
words!(packing_noun, ["packing", "پیکنگ"]);
words!(city_noun, ["city", "shehar", "shahar", "شہر"]);
words!(store_noun, ["store", "godam", "گودام", "سٹور"]);
words!(head_noun, ["head", "mad", "مد", "ہیڈ"]);
words!(adda_noun, ["adda", "اڈا", "اڈہ"]);
words!(marka_noun, ["marka", "مارکہ"]);
words!(staff_noun, ["staff", "mulazim", "ملازم", "عملہ"]);
words!(narration_noun, ["ibarat", "عبارت"]);

/// The words that name a box, and the box.
fn box_of_label(word: &str) -> Option<&'static str> {
    static LABELS: OnceLock<Vec<(&'static str, HashSet<String>)>> = OnceLock::new();
    LABELS
        .get_or_init(|| {
            vec![
                (
                    "narration",
                    set(&["tafseel", "tafsil", "narration", "detail", "تفصیل"]),
                ),
                ("reason", set(&["wajah", "wajh", "reason", "وجہ"])),
                ("phone1", set(&["phone", "fon", "mobile", "فون", "موبائل"])),
                ("address", set(&["pata", "address", "پتہ", "پتا"])),
                ("credit_limit", set(&["limit", "had", "حد", "لمٹ"])),
                ("note", set(&["note", "نوٹ"])),
                ("tag", set(&["tag", "lahqa", "ٹیگ", "لاحقہ"])),
                ("rate", set(&["rate", "bhao", "bhaao", "ریٹ", "بھاؤ"])),
                (
                    "qty",
                    set(&["tadad", "qty", "quantity", "nag", "تعداد", "نگ"]),
                ),
                ("weight", set(&["wazan", "weight", "وزن"])),
                ("deduction", set(&["katoti", "deduction", "کٹوتی"])),
            ]
        })
        .iter()
        .find(|(_, words)| words.contains(word))
        .map(|(key, _)| *key)
}

/// A box of a number: its words are one number.
fn is_number_box(key: &str) -> bool {
    matches!(
        key,
        "credit_limit" | "rate" | "qty" | "weight" | "deduction"
    )
}

fn type_words() -> [&'static HashSet<String>; 8] {
    [
        receipt_words(),
        payment_words(),
        advance_words(),
        expense_words(),
        capital_words(),
        general_kind(),
        lent_kind(),
        fruit_kind(),
    ]
}

fn is_type_word(word: &str) -> bool {
    type_words().iter().any(|set| set.contains(word))
}

/// The kinds of entry the words name, or `None` for no kind or two of them.
fn kinds_of(toks: &[Token]) -> Option<Vec<DraftAction>> {
    let back = any(return_words(), toks);
    let mut found: Vec<Vec<DraftAction>> = Vec::new();
    if any(receipt_words(), toks) {
        found.push(vec![DraftAction::Receipt]);
    }
    if any(payment_words(), toks) {
        found.push(vec![DraftAction::Payment]);
    }
    if any(advance_words(), toks) {
        found.push(vec![DraftAction::Advance]);
    }
    if any(expense_words(), toks) {
        found.push(if any(partner_words(), toks) {
            vec![if back {
                DraftAction::PersonalReturn
            } else {
                DraftAction::PersonalExpense
            }]
        } else if any(shop_words(), toks) {
            vec![DraftAction::ShopExpense]
        } else {
            vec![DraftAction::ShopExpense, DraftAction::PersonalExpense]
        });
    }
    if any(capital_words(), toks) {
        found.push(if any(out_words(), toks) {
            vec![DraftAction::CapitalOut]
        } else {
            vec![DraftAction::CapitalIn, DraftAction::CapitalOut]
        });
    }
    if any(general_kind(), toks) {
        found.push(vec![DraftAction::General]);
    }
    if any(lent_kind(), toks) {
        found.push(vec![if back {
            DraftAction::MoneyLentReturn
        } else {
            DraftAction::MoneyLent
        }]);
    }
    if any(fruit_kind(), toks) {
        found.push(vec![DraftAction::Fruit]);
    }
    if any(alag_kind(), toks) && any(khata_noun(), toks) {
        found.push(vec![DraftAction::KhataOut, DraftAction::KhataIn]);
    }
    if found.len() == 1 { found.pop() } else { None }
}

fn list_of(toks: &[Token]) -> Option<DraftAction> {
    [
        (item_noun(), DraftAction::Item),
        (packing_noun(), DraftAction::Packing),
        (city_noun(), DraftAction::City),
        (store_noun(), DraftAction::Store),
        (head_noun(), DraftAction::ExpenseHead),
        (adda_noun(), DraftAction::Adda),
        (marka_noun(), DraftAction::Marka),
        (staff_noun(), DraftAction::Staff),
        (narration_noun(), DraftAction::Narration),
    ]
    .into_iter()
    .find(|(set, _)| any(set, toks))
    .map(|(_, action)| action)
}

fn at(toks: &[Token], index: usize) -> Option<&Token> {
    toks.get(index)
}

fn is_in(toks: &[Token], index: usize, set: &HashSet<String>) -> bool {
    toks.get(index).is_some_and(|t| set.contains(&t.key))
}

/// A word with a digit that is not a phone, a code or a date: a number, perhaps with its unit
/// stuck to it.
fn is_amount_token(t: &Token) -> bool {
    has_digit(&t.raw) && !is_phone(&t.raw) && !is_code(&t.raw) && !is_date_like(&t.raw)
}

/// Where the number at `from` ends, with its unit words.
fn end_of_number(toks: &[Token], from: usize) -> usize {
    number_end(
        |i| is_in(toks, i, unit_words()),
        |i| at(toks, i).is_some_and(is_amount_token),
        from,
    )
}

fn joined(toks: &[Token], from: usize, to: usize) -> String {
    toks.iter()
        .skip(from)
        .take(to.saturating_sub(from))
        .map(|t| t.raw.as_str())
        .collect::<Vec<_>>()
        .join(" ")
}

/// The one plain number of a text, as the number reader reads it.
fn one_number(text: &str) -> Option<i64> {
    let mut found = figures::question_numbers(text)
        .into_iter()
        .filter(|n| matches!(n.unit, NumberUnit::Plain | NumberUnit::Amount));
    let first = found.next()?;
    found.next().is_none().then_some(first.number)
}

fn date_of(raw: &str) -> Option<Day> {
    let mut parts = raw.split(['-', '/']);
    let day = parts.next()?.parse().ok()?;
    let month = parts.next()?.parse().ok()?;
    let year = match parts.next() {
        Some(year) => {
            let year: i32 = year.parse().ok()?;
            Some(if year < 100 {
                year.checked_add(2000)?
            } else {
                year
            })
        }
        None => None,
    };
    Some(Day::On { day, month, year })
}

/// No decimal at all, or one that is exactly the number that was read ("2.5" of "2.5 percent").
fn is_the_only_decimal(decimals: &[&str], read: &str) -> bool {
    match decimals {
        [] => true,
        [one] => read
            .strip_prefix(one)
            .is_some_and(|after| !after.starts_with(|c: char| c.is_ascii_digit() || c == '.')),
        _ => false,
    }
}

/// "ki jagah", "jagah", "nahi" at `at_word`: the number before it is the one to be replaced.
fn is_instead(toks: &[Token], at_word: usize) -> bool {
    is_in(toks, at_word, instead_words())
        || ((is_in(toks, at_word, possessives()) || is_in(toks, at_word, link_words()))
            && is_in(toks, at_word.saturating_add(1), instead_words()))
}

/// The words without their dates, so a day's digits are never read as an amount or a number.
#[must_use]
pub fn without_dates(input: &str) -> String {
    let western = western_digits(input);
    western
        .split_whitespace()
        .filter(|word| !is_date_like(word.trim_end_matches(['.', ',', '۔'])))
        .collect::<Vec<_>>()
        .join(" ")
}

/// True when the words ask for another date: "tarikh ... kar do", never "tarikh X wali".
#[must_use]
pub fn says_date_change(input: &str) -> bool {
    date_change(&tokens(&western_digits(input)))
}

fn date_change(toks: &[Token]) -> bool {
    toks.iter().enumerate().any(|(i, t)| {
        if !date_labels().contains(&t.key) {
            return false;
        }
        let near = i.saturating_add(1)..i.saturating_add(5);
        let names_entry = near.clone().any(|j| is_in(toks, j, wali_words()));
        let has_value = near.clone().any(|j| {
            at(toks, j).is_some_and(|t| has_digit(&t.raw) || edit_words().contains(&t.key))
        });
        let asks = any(edit_words(), toks) || any(command_words(), toks);
        !names_entry && has_value && asks
    })
}

/// The words that are left to name the party, the head, the partner or the record.
fn name_words(toks: &[Token], used: &[bool]) -> Vec<String> {
    toks.iter()
        .enumerate()
        .filter(|(i, _)| !used.get(*i).copied().unwrap_or(false))
        .map(|(_, t)| t)
        .filter(|t| {
            let k = &t.key;
            !(has_digit(&t.raw)
                || is_type_word(k)
                || edit_words().contains(k)
                || command_words().contains(k)
                || trailing_command().contains(k)
                || filler_words().contains(k)
                || link_words().contains(k)
                || wali_words().contains(k)
                || number_words().contains(k)
                || unit_words().contains(k)
                || today_words().contains(k)
                || yesterday_words().contains(k)
                || date_labels().contains(k)
                || instead_words().contains(k)
                || sentence_words().contains(k)
                || amount_names().contains(k)
                || shop_words().contains(k)
                || partner_words().contains(k)
                || return_words().contains(k)
                || out_words().contains(k)
                || khata_noun().contains(k)
                || alag_kind().contains(k)
                || rule_kind().contains(k)
                || box_of_label(k).is_some())
        })
        .map(|t| t.raw.clone())
        .collect()
}

/// The named boxes the words fill: "tafseel bijli ka bill likho", "phone 0300-1234567 kar do". The
/// tokens they use are marked, so their words and numbers are not read again.
fn labelled(toks: &[Token], used: &mut [bool]) -> Vec<(&'static str, String)> {
    let mut found = Vec::new();
    let mark = |used: &mut [bool], from: usize, to: usize| {
        for slot in used.iter_mut().take(to).skip(from) {
            *slot = true;
        }
    };
    for (i, t) in toks.iter().enumerate() {
        let Some(key) = box_of_label(&t.key) else {
            continue;
        };
        if used.get(i).copied().unwrap_or(false) {
            continue;
        }
        let mut from = i.saturating_add(1);
        if is_in(toks, from, link_words()) {
            from = from.saturating_add(1);
        }
        if key == "phone1" {
            if let Some(j) =
                (from..toks.len()).find(|j| at(toks, *j).is_some_and(|t| is_phone(&t.raw)))
            {
                found.push((key, joined(toks, j, j.saturating_add(1))));
                mark(used, j, j.saturating_add(1));
            }
        } else if is_number_box(key) {
            if at(toks, from).is_some_and(is_amount_token) {
                let to = end_of_number(toks, from);
                found.push((key, joined(toks, from, to)));
                mark(used, from, to);
            }
        } else {
            // Words: everything after the label, without the closing command.
            let mut to = toks.len();
            while to > from
                && at(toks, to.saturating_sub(1)).is_some_and(|t| {
                    trailing_command().contains(&t.key)
                        || command_words().contains(&t.key)
                        || edit_words().contains(&t.key)
                })
            {
                to = to.saturating_sub(1);
            }
            if to > from {
                found.push((key, joined(toks, from, to)));
                mark(used, from, to);
            }
        }
        mark(used, i, i.saturating_add(1));
    }
    found
}

/// The edit the words ask for, or `None` when they are no clear edit.
///
/// Example: `hear_edit("wasooli 14 ki raqam 9000")` is entry 14 with the value `9000`;
/// `hear_edit("akram se 5000 wasooli")` is `None` (a new entry).
#[must_use]
pub fn hear_edit(input: &str) -> Option<EditRequest> {
    let western = western_digits(input);
    let typed = western.trim();
    if typed.is_empty() || typed.contains('?') || typed.contains('؟') {
        return None;
    }
    let toks = tokens(typed);
    if toks.is_empty()
        || any(cancel_words(), &toks)
        || any(ask_words(), &toks)
        || any(new_words(), &toks)
    {
        return None;
    }
    let mut used = vec![false; toks.len()];
    let edit_word = any(edit_words(), &toks);
    let kinds = kinds_of(&toks);
    // The place of the type word: what stands before "wali" and after the number depend on it.
    let type_at = toks.iter().position(|t| is_type_word(&t.key));
    let target = match kinds {
        Some(kinds) => Target::Entries(kinds),
        None if any(rule_kind(), &toks) && edit_word => Target::Rule,
        None if edit_word && list_of(&toks).is_some() => Target::List(list_of(&toks)?),
        None => {
            let labelled_account = toks.iter().any(|t| {
                matches!(
                    box_of_label(&t.key),
                    Some("phone1" | "address" | "credit_limit" | "note" | "tag")
                )
            }) && any(possessives(), &toks)
                && any(command_words(), &toks);
            if !((edit_word && any(khata_noun(), &toks)) || labelled_account) {
                return None;
            }
            Target::Account
        }
    };
    if matches!(target, Target::Rule) {
        // A charge's name is not a party.
        for (i, t) in toks.iter().enumerate() {
            if charge_names().contains(&t.key)
                && let Some(slot) = used.get_mut(i)
            {
                *slot = true;
            }
        }
    }
    if let Target::List(_) = target {
        for (i, t) in toks.iter().enumerate() {
            let is_noun = [
                item_noun(),
                packing_noun(),
                city_noun(),
                store_noun(),
                head_noun(),
                adda_noun(),
                marka_noun(),
                staff_noun(),
                narration_noun(),
            ]
            .iter()
            .any(|set| set.contains(&t.key));
            if is_noun && let Some(slot) = used.get_mut(i) {
                *slot = true;
            }
        }
    }

    // The entry's number: "wasooli 14 ki ...", "wasooli number 14", "14 number wasooli".
    let mut number = None;
    let mut number_said = false;
    for (i, t) in toks.iter().enumerate() {
        if !(is_amount_token(t) && t.raw.chars().all(|c| c.is_ascii_digit())) {
            continue;
        }
        let before = i.checked_sub(1);
        let by_word = before.is_some_and(|b| is_in(&toks, b, number_words()))
            || is_in(&toks, i.saturating_add(1), number_words());
        let after_type = before.is_some_and(|b| Some(b) == type_at)
            && !is_instead(&toks, i.saturating_add(1))
            && (is_in(&toks, i.saturating_add(1), link_words())
                || is_in(&toks, i.saturating_add(1), wali_words()));
        // "wasooli 5000 ki" alone could be a new one: something else must be said too.
        let more = edit_word
            || toks.iter().enumerate().any(|(j, o)| {
                j != i
                    && (is_amount_token(o)
                        || is_date_like(&o.raw)
                        || box_of_label(&o.key).is_some())
            })
            || any(amount_names(), &toks)
            || any(date_labels(), &toks);
        if (by_word || (after_type && more)) && number.is_none() {
            number = t.raw.parse().ok();
            number_said = number.is_some();
            if let Some(slot) = used.get_mut(i) {
                *slot = true;
            }
        }
    }

    // "... wali wasooli": the wali stands before the kind, and not after "dukan" or "zati".
    let wali = toks.iter().enumerate().any(|(i, t)| {
        wali_words().contains(&t.key)
            && type_at.is_some_and(|k| i < k)
            && i.checked_sub(1).is_some_and(|b| {
                !(is_in(&toks, b, shop_words()) || is_in(&toks, b, partner_words()))
            })
    }) && (edit_word || !any(write_words(), &toks));
    // "... ki raqam 9000": the amount of one that exists.
    let of_entry = toks.iter().enumerate().any(|(i, t)| {
        (amount_names().contains(&t.key)
            || matches!(
                box_of_label(&t.key),
                Some("narration" | "reason" | "rate" | "qty")
            ))
            && i.checked_sub(1)
                .is_some_and(|b| is_in(&toks, b, possessives()))
            && i.checked_sub(2).is_some_and(|b| {
                at(&toks, b).is_some_and(|t| is_type_word(&t.key) || has_digit(&t.raw))
            })
    });
    // "10000 ki jagah 9000" also changes an entry that exists.
    let replaces = toks.iter().enumerate().any(|(i, t)| {
        is_amount_token(t)
            && is_instead(&toks, end_of_number(&toks, i))
            && toks
                .iter()
                .enumerate()
                .any(|(j, o)| j != i && is_amount_token(o))
    });
    let known = number_said || of_entry || edit_word || replaces;
    if matches!(target, Target::Entries(_)) && !(known || wali) {
        return None;
    }
    // "aaj wali wasooli" alone asks for nothing to change: it is not an edit.
    let wali_only = !known;

    let mut day = None;
    let mut old_amount = None;
    for (i, t) in toks.iter().enumerate() {
        if today_words().contains(&t.key) {
            day = Some(Day::Today);
        } else if yesterday_words().contains(&t.key) {
            day = Some(Day::Yesterday);
        } else if is_date_like(&t.raw) {
            day = date_of(&t.raw);
        }
        if used.get(i).copied().unwrap_or(false) || !is_amount_token(t) {
            continue;
        }
        let to = end_of_number(&toks, i);
        // "10000 wali", "10000 ki jagah", "10000 nahi": the amount it has now.
        let is_old = is_in(&toks, to, wali_words()) || is_instead(&toks, to);
        if is_old && old_amount.is_none() {
            old_amount = one_number(&joined(&toks, i, to));
            for slot in used.iter_mut().take(to).skip(i) {
                *slot = true;
            }
        }
    }

    let date_change = date_change(&toks);
    if date_change {
        // The date typed is the new one asked for, not the day of the entry.
        day = None;
    }
    let boxes = labelled(&toks, &mut used);

    // What is left over is the new value: one number, never a guess.
    let rest: Vec<&Token> = toks
        .iter()
        .enumerate()
        .filter(|(i, t)| {
            !used.get(*i).copied().unwrap_or(false)
                && !is_date_like(&t.raw)
                && !is_phone(&t.raw)
                && !is_code(&t.raw)
        })
        .map(|(_, t)| t)
        .collect();
    let rest_text = rest
        .iter()
        .map(|t| t.raw.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    let decimals: Vec<&str> = rest
        .iter()
        .map(|t| t.raw.trim_end_matches(['.', '%']))
        .filter(|raw| has_digit(raw) && raw.contains('.'))
        .collect();
    let mut percent = false;
    let value = if date_change {
        None
    } else if matches!(target, Target::Rule) {
        let mut found = figures::question_numbers(&rest_text).into_iter();
        match (found.next(), found.next()) {
            // A decimal must be the percent itself, and the only one: "7 se 6.5" never becomes 7,
            // and "12.5% se 2.5" never becomes 12.5.
            (Some(n), None) if is_the_only_decimal(&decimals, &n.text) => match n.unit {
                NumberUnit::Percent => {
                    let text = n.bps.map(percent_text);
                    percent = text.is_some();
                    text
                }
                NumberUnit::Plain | NumberUnit::Amount if decimals.is_empty() => {
                    Some(n.number.to_string())
                }
                _ => None,
            },
            _ => None,
        }
    } else if !decimals.is_empty() {
        // "9000.50" is not read: no value rather than the wrong one.
        None
    } else {
        one_number(&rest_text).map(|n| n.to_string())
    };

    if matches!(target, Target::Entries(_))
        && wali_only
        && value.is_none()
        && boxes.is_empty()
        && !date_change
    {
        return None;
    }

    Some(EditRequest {
        target,
        number,
        day,
        old_amount,
        words: name_words(&toks, &used),
        said: Said {
            value,
            percent,
            boxes,
            date_change,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entries(request: &EditRequest) -> &[DraftAction] {
        match &request.target {
            Target::Entries(kinds) => kinds,
            other => panic!("not an entry: {other:?}"),
        }
    }

    #[test]
    fn the_number_the_old_amount_and_the_new_one_are_told_apart() {
        let r = hear_edit("wasooli 14 ki raqam 9000").unwrap();
        assert_eq!(entries(&r), [DraftAction::Receipt]);
        assert_eq!(
            (r.number, r.said.value.as_deref()),
            (Some(14), Some("9000"))
        );
        assert!(r.words.is_empty(), "{:?}", r.words);

        let r = hear_edit("akram ki aaj wali wasooli 9000 kar do").unwrap();
        assert_eq!(r.day, Some(Day::Today));
        assert_eq!((r.number, r.said.value.as_deref()), (None, Some("9000")));
        assert_eq!(r.words, ["akram"]);

        let r = hear_edit("bijli wala kharcha 3500").unwrap();
        assert_eq!(
            entries(&r),
            [DraftAction::ShopExpense, DraftAction::PersonalExpense]
        );
        assert_eq!(r.words, ["bijli"]);
        assert_eq!(r.said.value.as_deref(), Some("3500"));

        let r = hear_edit("akram ki 10000 wali wasooli 9000 kar do").unwrap();
        assert_eq!(
            (r.old_amount, r.said.value.as_deref()),
            (Some(10_000), Some("9000"))
        );

        let r = hear_edit("10-10-2026 wali wasooli 9000").unwrap();
        assert_eq!(
            r.day,
            Some(Day::On {
                day: 10,
                month: 10,
                year: Some(2026)
            })
        );
        assert_eq!(r.said.value.as_deref(), Some("9000"));
    }

    #[test]
    fn new_entries_questions_and_cancels_are_not_edits() {
        for text in [
            "akram se 5000 wasooli",
            "wasooli 5000 ki likho akram se",
            "wasooli 14 9000 10000",
            "bijli wala kharcha 3500 likho",
            "dukan wala kharcha 500",
            "naya udhar wala banao",
            "aaj wali wasooli kitni hui",
            "wasooli 14 cancel karo",
            "kharcha add karo",
            "akram ka khata",
            "aaj wali wasooli",
        ] {
            assert_eq!(hear_edit(text), None, "{text}");
        }
    }

    #[test]
    fn a_decimal_or_two_numbers_give_no_value() {
        let r = hear_edit("wasooli 14 ki raqam 9000.50 kar do").unwrap();
        assert_eq!(r.said.value, None);
        let r = hear_edit("wasooli 14 mein 9000 8000 kar do").unwrap();
        assert_eq!((r.number, r.said.value), (Some(14), None));
    }

    #[test]
    fn dates_never_change_and_a_label_fills_its_box() {
        assert!(
            hear_edit("wasooli 14 ki tarikh 9-10 kar do")
                .unwrap()
                .said
                .date_change
        );
        let r = hear_edit("wasooli 14 ki tafseel mandi wala bill likho").unwrap();
        assert_eq!(r.said.boxes, [("narration", "mandi wala bill".to_owned())]);
        let r = hear_edit("akram ka phone 0300-1234567 kar do").unwrap();
        assert_eq!(r.target, Target::Account);
        assert_eq!(r.said.boxes, [("phone1", "0300-1234567".to_owned())]);
        assert_eq!(r.words, ["akram"]);
    }

    #[test]
    fn the_words_of_a_rule() {
        let r = hear_edit("commission ka rule badlo 2.5% kar do").unwrap();
        assert_eq!(r.target, Target::Rule);
        assert_eq!(r.said.value.as_deref(), Some("2.5"));
    }

    #[test]
    fn the_amount_to_be_replaced_is_never_the_entry_number() {
        for (said, old, new) in [
            ("wasooli 500 ki jagah 450 kar do", 500, "450"),
            (
                "akram ki wasooli 10000 ki jagah 9000 kar do",
                10_000,
                "9000",
            ),
            ("wasooli 500 ki jagah 450", 500, "450"),
        ] {
            let request = hear_edit(said).expect(said);
            assert_eq!(request.number, None, "{said}");
            assert_eq!(request.old_amount, Some(old), "{said}");
            assert_eq!(request.said.value.as_deref(), Some(new), "{said}");
        }
    }

    #[test]
    fn a_rule_percent_keeps_its_unit_and_a_decimal_is_never_swapped() {
        let request = hear_edit("mazdoori ka rule badlo 6% kar do").expect("a rule edit");
        assert_eq!(request.said.value.as_deref(), Some("6"));
        assert!(request.said.percent);
        let request = hear_edit("commission ka rule badlo 7 se 6.5 kar do").expect("a rule edit");
        assert_eq!(request.said.value, None);
        for said in [
            "commission ka rule badlo 12.5% se 2.5 kar do",
            "commission ka rule badlo 6% se 2.5 kar do",
        ] {
            let request = hear_edit(said).expect(said);
            assert_eq!(request.said.value, None, "{said}");
        }
        let request = hear_edit("commission ka rule badlo 2.5 percent kar do").expect("a rule");
        assert_eq!(request.said.value.as_deref(), Some("2.5"));
        let request = hear_edit("commission ka rule badlo 2.5% kar do").expect("a rule edit");
        assert_eq!(request.said.value.as_deref(), Some("2.5"));
        assert!(request.said.percent);
    }

    #[test]
    fn a_date_leaves_no_numbers_behind() {
        assert_eq!(
            without_dates("10-10-2026 wali wasooli 9000"),
            "wali wasooli 9000"
        );
    }
}
