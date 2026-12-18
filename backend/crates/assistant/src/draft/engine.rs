//! The engine of the entry cards (PRD FR-7.94, FR-7.98, FR-7.100, FR-7.102, plan 113 T2, Phase A):
//! it turns a clear write request into a card with NO model call, asks only for what is missing,
//! reads the Owner's answers and corrections, and puts the warnings of the books on the card.
//!
//! The rules it keeps (plan 113 Section 3):
//! - W7 an amount comes only from a number in the Owner's own words, read by
//!   `domain::figures::question_numbers`, and only when there is exactly one; never from the model;
//! - W8 a party, partner or head is one record of the smart search: one match is used, two to five
//!   are asked ("کون سا؟"), none says so, and nothing is drafted on a voucher whose party is not
//!   there (W9);
//! - W11 the sign and the partner code are never in a card, a log or a request; a question that holds
//!   one is refused before anything else (`assistant_secret`);
//! - W13 one draft row for each card; it is saved once, by the save, in its own transaction;
//! - W15 a message that gives every compulsory box opens a ready card and asks nothing;
//! - W17 a correction changes the card in place.
//!
//! Money is not worked out here. The effect of a card (balances, cash, the split) comes from the
//! screen's own preview, which the card calls with its boxes (rule W10).
//!
//! Example (E2E-71, after Events 1 to 5): "akram se 5000 wasooli" gives a ready card with
//! `party = a20`, `amount = 5000`, and the warning that 5,000 is above what he owes. Not counted.

use std::time::Instant;

use mandi_services::assistant_checks::{self, WarningsInput};
use mandi_services::core::accounts::AccountType;
use mandi_services::core::error::{ErrorCode, ErrorValue, FieldError};
use mandi_services::core::fruit::FruitLotsInput;
use mandi_services::core::money::{Paisa, parse_rupees};
use mandi_services::core::search::SearchScope;
use mandi_services::core::text;
use mandi_services::core::translit::{Direction, Kind};
use mandi_services::domain::figures::NumberUnit;
use mandi_services::{
    Rejection, ServiceError, accounts, assistant_drafts, assistant_secret, figures, partners,
    search, translit,
};
use serde_json::json;

use crate::answer::EntryScreen;

use super::close;
use super::decide;
use super::edit;
use super::edit_ventures;
use super::find;
use super::frame::Direction as MoneyDirection;
use super::hear::{
    self, AccountKind, Correction, ExpenseKind, Intent, MoneyWay, OpeningSide, Request,
};
use super::keys::FieldKind;
use super::list;
use super::phase_b;
use super::phase_c;
use super::resolve;
use super::state::{
    CardState, EITHER_EDIT, EITHER_KEY, EITHER_NEW, PendingVoucher, TRIP_PURCHASE, TRIP_TYPE_KEY,
    TwoWay,
};
use super::stops;
use super::{
    AssistantDraftAnswerInput, AssistantDraftCloseInput, AssistantDraftStartInput, DraftAction,
    DraftCard, DraftClosed, DraftField, DraftMode, DraftOutcome, FieldSource, QueuedEntry,
};
use crate::answer::{AnswerName, AnswerOption, OptionRole};
use crate::ask::{AskOutcome, AskReply};
use crate::conversation::{Conversation, Turn, Wait};
use crate::fill;
use crate::results::Node;
use crate::run::{Deps, Finished, Run, Source};
use crate::tools::{self, State};

/// The most characters of a typed answer (the same limit as a question).
const MAX_ANSWER_CHARS: usize = 500;
/// The most words of a chat message that is read as the answer to the card's question.
const MAX_ANSWER_WORDS: usize = 6;
/// The most buttons of a "کون سا؟" on a card.
const MAX_BUTTONS: usize = 5;

/// What a name or a typed answer found.
pub(super) enum Found {
    /// One record: its key (`a20`).
    One(String),
    /// Two to five records: the Owner is asked.
    Many(Vec<AnswerOption>),
    /// More than five records: the Owner is asked for a little more of the name (plan 114 S8).
    TooMany(Vec<AnswerOption>),
    /// No record.
    Nothing,
}

/// What reading an answer into a box did.
pub(super) enum Read {
    /// The box has its text now.
    Filled,
    /// Several records fit: the card asks which.
    Asked,
    /// No record fits.
    NotFound,
    /// The words say nothing the box can take.
    Unreadable,
}

fn reject_field(code: ErrorCode, field: &str) -> ServiceError {
    ServiceError::reject_field(code, field)
}

// ---- the number and the words -------------------------------------------------------------

/// The numbers a message holds that could be the amount, as whole rupees in text, when there are two
/// to five and none is more likely than the others (plan 114 S5).
fn candidate_amounts(input: &str) -> Vec<String> {
    // A minus is never an amount: the line asks it alone and offers no button (plan 114 S4).
    if says_negative(input) {
        return Vec::new();
    }
    let mut found: Vec<String> = Vec::new();
    for n in figures::question_numbers(input)
        .into_iter()
        .filter(|n| matches!(n.unit, NumberUnit::Plain | NumberUnit::Amount))
    {
        let text = n.number.to_string();
        if mandi_services::assistant_list::amount_of(&text).is_some() && !found.contains(&text) {
            found.push(text);
        }
    }
    if (2..=5).contains(&found.len()) {
        found
    } else {
        Vec::new()
    }
}

/// The amount in the Owner's words: exactly one plain or lakh-hazar-crore number, as whole rupees
/// in text (rule W7). Two numbers are no amount: the app does not guess which.
pub(super) fn amount_of(input: &str) -> Option<String> {
    // "-5000" is no amount; the minus is never read by the number reader, so it is looked for here.
    if says_negative(input) {
        return None;
    }
    let mut found = figures::question_numbers(input)
        .into_iter()
        .filter(|n| matches!(n.unit, NumberUnit::Plain | NumberUnit::Amount));
    let first = found.next()?;
    let text = first.number.to_string();
    // Zero and an amount the screen refuses as too large are not read: the line asks (plan 114 S4).
    (found.next().is_none() && mandi_services::assistant_list::amount_of(&text).is_some())
        .then_some(text)
}

/// What a money box takes beside its one number, and no more: the words of money and of numbers,
/// the box's own name ("kiraya 4500" for the freight), and the polite or done words ("4500 kar
/// do", "4500 rupay likho"). Any other word means the figure may be one of something ("50 fi
/// peti", "150 per peti", "2 trolley"), and a price for one is never the whole amount.
const CURRENCY_WORDS: [&str; 17] = [
    "rupay",
    "rupaye",
    "rupee",
    "rupees",
    "rupiya",
    "rupiye",
    "rupya",
    "rupaiye",
    "rupe",
    "rs",
    "pkr",
    "₹",
    "روپے",
    "روپیہ",
    "روپیے",
    "روپئے",
    "ر",
];
const SCALE_WORDS: [&str; 21] = [
    "hazar",
    "hazaar",
    "hazaro",
    "hajar",
    "lakh",
    "lakhs",
    "lac",
    "lacs",
    "crore",
    "crores",
    "karor",
    "karore",
    "sau",
    "hundred",
    "thousand",
    "thousands",
    "k",
    "ہزار",
    "لاکھ",
    "کروڑ",
    "سو",
];
const DONE_WORDS: [&str; 30] = [
    "diye", "diya", "dia", "kiye", "kiya", "kia", "liye", "liya", "ada", "gaya", "gaye", "hua",
    "hue", "bas", "only", "ji", "jee", "hai", "hain", "tha", "thi", "the", "hoga", "hogi",
    "please", "plz", "zara", "mila", "mile", "aaye",
];
/// Filler words that say "of" or "per": "150 per peti", "150 ek peti ka". They are not polite words.
const PER_WORDS: [&str; 24] = [
    "per", "pe", "par", "پر", "har", "ek", "aik", "ایک", "a", "an", "fi", "for", "of", "from",
    "to", "ka", "ki", "ke", "ko", "se", "ne", "mein", "mai", "me",
];

/// The words that name a money box itself, beside its key: the freight is also "kiraya".
fn own_words(key: &str) -> Vec<String> {
    let mut own: Vec<String> = ["amount", "raqam", "rakam", "رقم"]
        .iter()
        .map(|w| (*w).to_owned())
        .collect();
    let named = |own: &mut Vec<String>, words: &[&str]| {
        own.extend(words.iter().map(|w| (*w).to_owned()));
    };
    if key == "freight" || key.ends_with("_freight") {
        named(
            &mut own,
            &["kiraya", "kiraye", "kiray", "bhara", "bhada", "کرایہ"],
        );
    } else if key.ends_with("_labour") {
        named(
            &mut own,
            &["mazdoori", "mazdori", "majdoori", "labor", "مزدوری"],
        );
    } else if key.ends_with("_other_cost") {
        named(
            &mut own,
            &["kharcha", "kharch", "kharche", "cost", "other", "خرچہ"],
        );
    } else if key.ends_with("rate") {
        named(
            &mut own,
            &["bhao", "bhav", "qeemat", "qimat", "price", "ریٹ", "بھاؤ"],
        );
    } else {
        named(&mut own, &["total", "kul", "کل"]);
    }
    // The key itself, without the line number: "labour", "rate", "rent", "salary".
    let bare = key
        .strip_prefix('l')
        .and_then(|rest| rest.split_once('_'))
        .filter(|(n, _)| n.chars().all(|c| c.is_ascii_digit()))
        .map_or(key, |(_, rest)| rest);
    own.extend(bare.split('_').map(str::to_owned));
    own
}

/// True when one word of a money answer is only a number, a word of money or of numbers, the box's
/// own name, or a polite or done word. A number may carry a sign of money ("4500/-", "rs.4500",
/// "20k", "2lakh").
fn is_plain_word(raw: &str, own: &[String]) -> bool {
    let word = raw
        .trim_matches(|c: char| {
            matches!(
                c,
                '.' | ',' | ';' | ':' | '!' | '?' | '(' | ')' | '"' | '\'' | '،' | '۔'
            )
        })
        .to_lowercase();
    if word.is_empty() {
        return true;
    }
    let listed = |word: &str| {
        CURRENCY_WORDS.contains(&word)
            || SCALE_WORDS.contains(&word)
            || DONE_WORDS.contains(&word)
            || own.iter().any(|o| o == word)
            || (hear::says_nothing(word) && !PER_WORDS.contains(&word))
    };
    if listed(&word) {
        return true;
    }
    // A currency sign in front: "rs.4500", "₹4500".
    let digits = ["rs.", "rs", "pkr", "₹"]
        .iter()
        .find_map(|sign| word.strip_prefix(sign))
        .filter(|rest| rest.starts_with(|c: char| c.is_numeric()))
        .unwrap_or(&word);
    let end = digits
        .find(|c: char| !(c.is_numeric() || c == ',' || c == '.'))
        .unwrap_or(digits.len());
    let (number, tail) = digits.split_at(end);
    number.chars().any(char::is_numeric)
        && (tail.is_empty()
            || matches!(tail, "/-" | "/=" | "-/")
            || CURRENCY_WORDS.contains(&tail)
            || SCALE_WORDS.contains(&tail))
}

/// The amount a money box takes from a typed answer: one plain amount (see [`amount_of`]) with no
/// other word than the ones a box lets pass ([`is_plain_word`]). "kiraya 50 fi peti" is no amount:
/// the box asks the whole amount again.
fn plain_amount(key: &str, typed: &str) -> Option<String> {
    let amount = amount_of(typed)?;
    let own = own_words(key);
    mandi_services::domain::figures::spell_numbers(typed)
        .split_whitespace()
        .all(|word| is_plain_word(word, &own))
        .then_some(amount)
}

/// True when a minus stands right before a number ("-5000", "- 5000", "−5000"), not inside a range or
/// a date ("10-20", "05-10-2026").
pub(super) fn says_negative(input: &str) -> bool {
    let chars: Vec<char> = input.chars().collect();
    chars.iter().enumerate().any(|(at, c)| {
        if !matches!(c, '-' | '\u{2212}' | '\u{2013}') {
            return false;
        }
        let before = at.checked_sub(1).and_then(|i| chars.get(i));
        let touches = chars
            .get(at.saturating_add(1))
            .is_some_and(char::is_ascii_digit);
        // "-5000" and a minus at the very start are a negative amount. "akram - 5000" is a dash
        // between a name and its amount, and "10 -15 tareekh" is a range of days.
        let at_start = before.is_none();
        let after_number = chars
            .iter()
            .take(at)
            .rev()
            .find(|c| !c.is_whitespace())
            .is_some_and(char::is_ascii_digit);
        let day_after = chars
            .iter()
            .skip(at.saturating_add(1))
            .take_while(|c| c.is_ascii_digit())
            .collect::<String>()
            .parse::<u32>()
            .is_ok_and(|day| day <= 31);
        let range = after_number && day_after;
        let spaced = !range && before.is_some_and(|b| b.is_whitespace() || *b == '(');
        (touches && (at_start || spaced))
            || (at_start
                && chars
                    .iter()
                    .skip(at.saturating_add(1))
                    .find(|c| !c.is_whitespace())
                    .is_some_and(char::is_ascii_digit))
    })
}

pub(super) fn title_case(input: &str) -> String {
    input
        .split_whitespace()
        .map(|word| {
            let mut chars = word.chars();
            chars.next().map_or_else(String::new, |first| {
                first
                    .to_uppercase()
                    .chain(chars.flat_map(char::to_lowercase))
                    .collect()
            })
        })
        .collect::<Vec<_>>()
        .join(" ")
}

pub(super) fn has_urdu(input: &str) -> bool {
    input.chars().any(text::is_urdu_letter)
}

pub(super) fn top_translit(run: &Run<'_>, input: &str, direction: Direction) -> Option<String> {
    translit::suggest_for(&run.snap, input, direction, Some(Kind::Name), None)
        .ok()?
        .into_iter()
        .map(|s| s.text)
        .find(|t| !t.trim().is_empty())
}

/// The two names of a new account from one typed name: the script typed decides which box it is,
/// and the other script is filled by the app (PRD FR-7.24), unless the Owner typed it himself.
pub(super) fn set_name(run: &Run<'_>, card: &mut CardState, typed: &str) {
    let typed = typed.trim();
    if typed.is_empty() {
        return;
    }
    // A narration has `text_ur` and `text_en`; every other card has `name_ur` and `name_en`.
    let (key_ur, key_en) = if card.has("text_ur") {
        ("text_ur", "text_en")
    } else {
        ("name_ur", "name_en")
    };
    let (own, other, direction) = if has_urdu(typed) {
        (key_ur, key_en, Direction::ToEnglish)
    } else {
        (key_en, key_ur, Direction::ToUrdu)
    };
    let value = if own == key_en {
        title_case(typed)
    } else {
        typed.to_owned()
    };
    card.set(own, &value, FieldSource::Question);
    let other_is_app_made = card
        .fields
        .iter()
        .find(|f| f.key == other)
        .is_none_or(|f| f.text.trim().is_empty() || f.source == FieldSource::AppDefault);
    if other_is_app_made && let Some(made) = top_translit(run, typed, direction) {
        let made = if other == key_en {
            title_case(&made)
        } else {
            made
        };
        card.set(other, &made, FieldSource::AppDefault);
    }
}

// ---- finding the records --------------------------------------------------------------------

pub(super) fn answer_name(ur: &str, en: &str, code: Option<&str>) -> AnswerName {
    AnswerName {
        name_ur: ur.to_owned(),
        name_en: en.to_owned(),
        tag: None,
        code: code.map(str::to_owned),
    }
}

pub(super) fn plain_option(key: String, name: AnswerName) -> AnswerOption {
    // A partner is known by his key; an account is given its role by who builds the option.
    let role = OptionRole::of_match(&key, None);
    AnswerOption {
        key,
        name,
        city: None,
        balance: None,
        checked: false,
        dead: false,
        date: None,
        qty: None,
        role,
    }
}

pub(super) fn found_of(mut options: Vec<AnswerOption>) -> Found {
    options.truncate(MAX_BUTTONS);
    match options.len() {
        0 => Found::Nothing,
        1 => options
            .pop()
            .map_or(Found::Nothing, |only| Found::One(only.key)),
        _ => Found::Many(options),
    }
}

/// An account of a seller or a buyer, by the same smart search as the pickers and the model's
/// `find` (PRD FR-7.40). A partner or a walk-in buyer that the search also returns is not an
/// account of a voucher and is left out.
pub(super) fn find_account(run: &Run<'_>, words: &str) -> Result<Found, ServiceError> {
    find_role(run, words, "any_party")
}

/// The side a voucher's party is on (plan 114 Section 14, PRD FR-7.94): a وصولی comes from a buyer
/// and an ادائیگی goes to a seller. A پیشگی, an entry whose type is asked and the rest take either.
fn side_of(action: DraftAction) -> Option<(AccountType, &'static str)> {
    match action {
        DraftAction::Receipt => Some((AccountType::Buyer, "buyer")),
        DraftAction::Payment => Some((AccountType::Seller, "seller")),
        _ => None,
    }
}

/// True when the account of a key (`a20`) is on the side.
fn is_side(run: &Run<'_>, key: &str, side: AccountType) -> bool {
    key.strip_prefix('a')
        .and_then(|id| id.parse::<i64>().ok())
        .and_then(|id| accounts::get(&run.snap, id).ok())
        .is_some_and(|row| row.account_type == side)
}

/// True when every typed word is a whole word of the account's name.
fn named_exactly(option: &AnswerOption, typed: &[String]) -> bool {
    let mut own = name_words(&option.name.name_ur);
    own.extend(name_words(&option.name.name_en));
    !typed.is_empty() && typed.iter().all(|word| own.contains(word))
}

/// True when the typed words are the whole of an account's name, in Urdu or in English.
pub(super) fn whole_name(option: &AnswerOption, typed: &[String]) -> bool {
    [&option.name.name_ur, &option.name.name_en]
        .into_iter()
        .any(|name| name_words(name) == typed)
}

/// What a card of an action may take for a typed name.
pub(super) enum Party {
    /// What the search of the card's own side found.
    Own(Found),
    /// The name is an account of the other side: nothing is filled. Beside it are the records of the
    /// card's side that carry the name inside a longer one.
    OtherSide(Vec<AnswerOption>),
}

/// True when a voucher of this action takes the account: وصولی a buyer's and ادائیگی a seller's
/// (plan 114 R1 to R5), پیشگی either of them, as a buyer's is cash lent to him (PRD FR-15.11). The
/// save refuses any other for a پیشگی, so no other is offered, filled or picked.
pub(super) fn takes(run: &Run<'_>, action: DraftAction, key: &str) -> bool {
    match side_of(action) {
        Some((side, _)) => is_side(run, key, side),
        None => {
            action != DraftAction::Advance
                || is_side(run, key, AccountType::Buyer)
                || is_side(run, key, AccountType::Seller)
        }
    }
}

/// As [`takes`], for the card as it stands: a پیشگی drops a person only when his own words named the
/// kind. A kind from a loose word ("jama", "add") takes every name, so the card can ask which one.
pub(super) fn takes_card(run: &Run<'_>, card: &CardState, key: &str) -> bool {
    match side_of(card.action) {
        Some((side, _)) => is_side(run, key, side),
        None => {
            card.action != DraftAction::Advance || !card.kind_named || takes(run, card.action, key)
        }
    }
}

/// A پیشگی whose kind his own words named takes only the people its save accepts. The name was
/// looked for among everyone first, so that a loose word never drops anyone; here the others are
/// taken off. A name left with none is "not found", with one is that one, with more still asked.
/// Returns how the box reads now, or `None` when nothing changed.
pub(super) fn narrow_to_takers(run: &Run<'_>, card: &mut CardState, words: &str) -> Option<Read> {
    card.kind_named = true;
    if card.action != DraftAction::Advance {
        return None;
    }
    let filled = card.text("party").to_owned();
    if !filled.is_empty() && !takes(run, card.action, &filled) {
        mark_not_found(run, card, "party", words);
        return Some(Read::Asked);
    }
    let (key, options) = card.offered.clone()?;
    if key != "party" {
        return None;
    }
    let kept: Vec<AnswerOption> = options
        .iter()
        .filter(|o| takes(run, card.action, &o.key))
        .cloned()
        .collect();
    if kept.len() == options.len() {
        return None;
    }
    // Close names after "not found" are only suggestions: never picked alone.
    if card.not_found.is_some() {
        card.offered = (!kept.is_empty()).then_some((key, kept));
        return Some(Read::Asked);
    }
    match kept.as_slice() {
        [] => {
            mark_not_found(run, card, "party", words);
            Some(Read::Asked)
        }
        [one] => {
            let record = one.key.clone();
            Some(put_found(
                card,
                "party",
                Found::One(record),
                FieldSource::Question,
            ))
        }
        _ => {
            card.offered = Some((key, kept));
            Some(Read::Asked)
        }
    }
}

/// The party of a card of `action`, looked for on its own side only (plan 114 R1 to R5). It is the
/// other side's name when the name is only an account there, or when only an account there has the
/// whole of it and this side only a longer one. A name that whole on both sides takes this side.
pub(super) fn find_party(
    run: &Run<'_>,
    action: DraftAction,
    words: &str,
) -> Result<Party, ServiceError> {
    let Some((side, role)) = side_of(action) else {
        let (mut options, more) = search_role(run, words, "any_party");
        options.retain(|o| !is_app_account(run, o));
        let mut found = found_in(options, more);
        // The card that asks the type holds any account of the name: his type gives its box.
        if action == DraftAction::Entry {
            for role in ["money_lent", "separate_khata"] {
                if matches!(found, Found::Nothing) {
                    found = find_role(run, words, role)?;
                }
            }
        }
        return Ok(Party::Own(found));
    };
    let (mut all, more) = search_role(run, words, "any_party");
    all.retain(|o| !is_app_account(run, o));
    let (mut own, other): (Vec<_>, Vec<_>) =
        all.into_iter().partition(|o| is_side(run, &o.key, side));
    let mut own_more = false;
    if more {
        // Five of more were shown: this side is searched by itself.
        (own, own_more) = search_role(run, words, role);
    }
    if own.is_empty() {
        return Ok(if other.is_empty() {
            Party::Own(Found::Nothing)
        } else {
            Party::OtherSide(own)
        });
    }
    let typed = name_words(words);
    let only_there = |is: fn(&AnswerOption, &[String]) -> bool| {
        other.iter().any(|o| is(o, &typed)) && !own.iter().any(|o| is(o, &typed))
    };
    if only_there(whole_name) || only_there(named_exactly) {
        return Ok(Party::OtherSide(own));
    }
    Ok(Party::Own(found_in(own, own_more)))
}

/// The name is an account of the other side: the box stays empty and the card says so. The buttons are
/// this side's longer names and close names (and, for an ادائیگی, the پیشگی).
fn mark_wrong_side(
    run: &Run<'_>,
    card: &mut CardState,
    key: &str,
    words: &str,
    longer: Vec<AnswerOption>,
) {
    card.set(key, "", FieldSource::Card);
    card.not_found = None;
    card.narrow = None;
    card.wrong_side = Some((key.to_owned(), words.to_owned()));
    let mut buttons = longer;
    if let Some((side, _)) = side_of(card.action) {
        for name in close::names(run, words) {
            if is_side(run, &name.key, side) && !buttons.iter().any(|o| o.key == name.key) {
                buttons.push(name);
            }
        }
    }
    // A seller who is also a partner: the partner's button makes his entry, the money that came in
    // is his capital, the money that went out is his own (BK-W04).
    if matches!(card.action, DraftAction::Receipt | DraftAction::Payment)
        && let Found::One(partner) = find_partner(run, words)
        && let Some(option) = partner_options(run).into_iter().find(|o| o.key == partner)
    {
        card.partner_action = Some(if card.action == DraftAction::Receipt {
            DraftAction::CapitalIn
        } else {
            DraftAction::PersonalExpense
        });
        buttons.truncate(MAX_BUTTONS.saturating_sub(1));
        buttons.push(option);
    }
    buttons.truncate(MAX_BUTTONS);
    card.offered = (!buttons.is_empty()).then(|| (key.to_owned(), buttons));
}

/// More than five accounts fit: the Owner is asked for a little more of the name (plan 114 S8).
fn found_in(options: Vec<AnswerOption>, more: bool) -> Found {
    if more {
        Found::TooMany(options)
    } else {
        found_of(options)
    }
}

pub(super) fn find_role(run: &Run<'_>, words: &str, role: &str) -> Result<Found, ServiceError> {
    let (options, more) = search_role(run, words, role);
    let found = found_in(options, more);
    match resolve::short_name(words) {
        Some(short) if matches!(found, Found::Nothing) => {
            let (options, more) = search_role(run, &short, role);
            Ok(found_in(options, more))
        }
        _ => Ok(found),
    }
}

/// The accounts of a role that fit the words, at most five, and true when more fit. Only an account
/// whose name has each typed word whole is taken: a name that only sounds like one ("haron" for
/// Haroon) is never picked for him, the close names are asked instead (plan 114 18.6, Umar).
pub(super) fn search_role(run: &Run<'_>, words: &str, role: &str) -> (Vec<AnswerOption>, bool) {
    let first = search_whole(run, words, role);
    let mut found = match resolve::short_name(words) {
        Some(short) if first.0.is_empty() => search_whole(run, &short, role),
        _ => first,
    };
    // A side of a voucher. The whole search ("any_party") still finds them, so that a change of
    // one is refused with its reason.
    if matches!(role, "buyer" | "seller") {
        found.0.retain(|o| !is_app_account(run, o));
    }
    found
}

/// The app's own accounts among the buyers and sellers: the system ones (نقدی منڈی, اپنا مال) and
/// every چکتا کھاتہ. The save refuses them, so they are never offered: a choice the save refuses is
/// no choice. Judged by what the account is, never by its code, which a migration may change.
pub(super) fn is_app_account(run: &Run<'_>, option: &AnswerOption) -> bool {
    option
        .key
        .get(1..)
        .and_then(|id| id.parse().ok())
        .and_then(|id| accounts::get(&run.snap, id).ok())
        .is_some_and(|account| {
            account.is_chukta_khata
                || (account.is_system
                    && matches!(
                        account.account_type,
                        AccountType::Buyer | AccountType::Seller
                    ))
        })
}

/// True when each typed word is a whole word of the account's name, in Urdu or in English.
fn has_typed_words(option: &AnswerOption, typed: &[String]) -> bool {
    let mut own = name_words(&option.name.name_en);
    own.extend(name_words(&option.name.name_ur));
    // A code or a tag he typed is whole too ("0021", "akram f").
    for extra in [&option.name.code, &option.name.tag].into_iter().flatten() {
        own.extend(name_words(extra));
    }
    !typed.is_empty() && typed.iter().all(|word| own.contains(word))
}

fn search_whole(run: &Run<'_>, words: &str, role: &str) -> (Vec<AnswerOption>, bool) {
    let typed = name_words(words);
    let numbers = figures::question_numbers("");
    let env = run.env(&numbers, words);
    let drafted = tools::find::run(
        &env,
        &State::default(),
        &json!({"text": words, "role": role}),
    );
    let Ok(drafted) = drafted else {
        return (Vec::new(), false);
    };
    let Some(Node::List(matches)) = drafted.node.get(&["matches"]) else {
        return (Vec::new(), false);
    };
    let mut options: Vec<AnswerOption> = fill::options_of_matches(matches)
        .into_iter()
        .filter(|o| o.key.starts_with('a') && has_typed_words(o, &typed))
        .collect();
    // The search shows five and says there are more.
    let shown_more = matches!(drafted.node.get(&["more"]), Some(Node::Bool(true)));
    let more = options.len() > MAX_BUTTONS || (shown_more && options.len() >= MAX_BUTTONS);
    options.truncate(MAX_BUTTONS);
    (options, more)
}

/// The words of a name in one spelling.
pub(super) fn name_words(input: &str) -> Vec<String> {
    text::search_ur(&text::search_en(input))
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_owned)
        .collect()
}

/// The active partners as buttons.
pub(super) fn partner_options(run: &Run<'_>) -> Vec<AnswerOption> {
    partners::list(&run.snap)
        .unwrap_or_default()
        .into_iter()
        .filter(|p| p.is_active)
        .map(|p| {
            plain_option(
                format!("s{}", p.id),
                answer_name(&p.name_ur, &p.name_en, None),
            )
        })
        .collect()
}

/// A partner by his name, in either script: a name that is a word of his name, or that starts one.
/// The names of the partners are open without the code (PRD FR-17.11).
pub(super) fn find_partner(run: &Run<'_>, words: &str) -> Found {
    let typed = name_words(words);
    if typed.is_empty() {
        return Found::Nothing;
    }
    let all = partner_options(run);
    let hit = |option: &AnswerOption, exact: bool| {
        let mut own = name_words(&option.name.name_ur);
        own.extend(name_words(&option.name.name_en));
        typed.iter().all(|t| {
            own.iter().any(|w| {
                if exact {
                    w == t
                } else {
                    w.starts_with(t.as_str())
                }
            })
        })
    };
    let exact: Vec<AnswerOption> = all.iter().filter(|o| hit(o, true)).cloned().collect();
    if !exact.is_empty() {
        return found_of(exact);
    }
    // Words of the sentence stand beside his name ("bachon ki fees", "ne wapas kiya"): the partner
    // is the one that a word names exactly and alone ("partner" is in every name, so it names none).
    let mut named: Vec<AnswerOption> = Vec::new();
    for word in &typed {
        let owners: Vec<&AnswerOption> = all
            .iter()
            .filter(|option| {
                let mut own = name_words(&option.name.name_ur);
                own.extend(name_words(&option.name.name_en));
                own.contains(word)
            })
            .collect();
        if let [only] = owners.as_slice()
            && !named.contains(only)
        {
            named.push((*only).clone());
        }
    }
    if named.len() == 1 {
        return found_of(named);
    }
    Found::Nothing
}

/// The heads that fit one word of what he typed, at most five: the buttons of "no such head".
fn close_heads(run: &Run<'_>, words: &str) -> Vec<AnswerOption> {
    let mut out: Vec<AnswerOption> = Vec::new();
    for word in words.split_whitespace().filter(|w| w.chars().count() > 1) {
        let options = match resolve::find_in_scope(run, SearchScope::ExpenseHead, 'h', word) {
            Ok(Found::One(key)) => vec![plain_option(key.clone(), head_name(run, &key))],
            Ok(Found::Many(options) | Found::TooMany(options)) => options,
            _ => Vec::new(),
        };
        for option in options {
            if !out.iter().any(|o| o.key == option.key) {
                out.push(option);
            }
        }
    }
    out.truncate(MAX_BUTTONS);
    out
}

/// The head the model named in another script ("بجلی" for "bijli ka bill"): it is taken only when a
/// word of the Owner's own message finds the very same head. Two roads to one head, never a guess
/// (RU-E25). `None` when the model's word finds no one head, or no word of the message finds it.
pub(super) fn head_named_in(run: &Run<'_>, text: &str, model_word: &str) -> Option<String> {
    let Ok(Found::One(wanted)) = find_head(run, model_word.trim()) else {
        return None;
    };
    text.split_whitespace()
        .map(|word| word.trim_matches(|c: char| !c.is_alphanumeric()))
        .filter(|word| word.chars().count() >= 3 && !word.chars().any(|c| c.is_ascii_digit()))
        .any(|word| matches!(find_head(run, word), Ok(Found::One(key)) if key == wanted))
        .then_some(wanted)
}

/// The one expense head whose whole name stands in his message ("kar aya mein likho"). `None` when
/// none or more than one does.
pub(super) fn head_in_words(run: &Run<'_>, text: &str) -> Option<String> {
    let words: Vec<&str> = text
        .split_whitespace()
        .map(|word| word.trim_matches(|c: char| !c.is_alphanumeric()))
        .filter(|word| !word.is_empty() && !word.chars().any(|c| c.is_ascii_digit()))
        .collect();
    let mut found: Vec<String> = Vec::new();
    for len in (1..=3_usize).rev() {
        for run_of in words.windows(len) {
            let name = run_of.join(" ");
            let typed = name_words(&name);
            let Ok(Found::One(key)) = find_head(run, &name) else {
                continue;
            };
            let head = head_name(run, &key);
            let whole = [&head.name_ur, &head.name_en]
                .into_iter()
                .any(|own| name_words(own) == typed);
            if whole && !found.contains(&key) {
                found.push(key);
            }
        }
    }
    match found.as_slice() {
        [only] => Some(only.clone()),
        _ => None,
    }
}

/// The name of a head by its key (`h3`).
fn head_name(run: &Run<'_>, key: &str) -> AnswerName {
    let row = key
        .strip_prefix('h')
        .and_then(|id| id.parse::<i64>().ok())
        .and_then(|id| {
            mandi_services::masters::expense_heads(&run.snap)
                .ok()
                .and_then(|list| list.rows.into_iter().find(|r| r.id == id))
        });
    match row {
        Some(r) => answer_name(&r.head.name_ur, &r.head.name_en, None),
        None => answer_name("", "", None),
    }
}

/// An expense head by its name (PRD FR-7.69): raw hits first, then the Urdu spelling of a word typed
/// in English letters.
pub(super) fn find_head(run: &Run<'_>, words: &str) -> Result<Found, ServiceError> {
    resolve::find_in_scope(run, SearchScope::ExpenseHead, 'h', words)
}

/// A staff member who collects, by name.
fn find_collector(run: &Run<'_>, words: &str) -> Result<Found, ServiceError> {
    let hits = search::search(
        &run.snap,
        run.d.actor,
        SearchScope::Collector,
        words.trim(),
        20,
    )?;
    let options = hits
        .into_iter()
        .map(|h| {
            plain_option(
                format!("t{}", h.id),
                answer_name(&h.name_ur, &h.name_en, Some(&h.code)),
            )
        })
        .collect();
    Ok(found_of(options))
}

// ---- reading into the boxes ------------------------------------------------------------------

pub(super) fn put_found(
    card: &mut CardState,
    key: &str,
    found: Found,
    source: FieldSource,
) -> Read {
    // A new answer for the box ends the question about the old words.
    card.not_found = None;
    card.narrow = None;
    card.which = None;
    card.wrong_side = None;
    match found {
        Found::One(record) => {
            card.set(key, &record, source);
            card.offered = None;
            Read::Filled
        }
        Found::Many(options) => {
            card.set(key, "", FieldSource::Card);
            card.offered = Some((key.to_owned(), options));
            Read::Asked
        }
        Found::TooMany(_) => {
            card.set(key, "", FieldSource::Card);
            card.offered = None;
            card.narrow = Some((key.to_owned(), String::new()));
            Read::Asked
        }
        Found::Nothing => Read::NotFound,
    }
}

/// The action a `kind` answer makes of a shared card (the خرچہ types).
fn expense_action(word: &str) -> Option<DraftAction> {
    match word {
        "shop" => Some(DraftAction::ShopExpense),
        "partner" => Some(DraftAction::PersonalExpense),
        "partner_return" => Some(DraftAction::PersonalReturn),
        "payable_khata" => Some(DraftAction::PayableKhataPayment),
        _ => None,
    }
}

/// The action a `kind` answer makes of a new-account card (PRD FR-7.67): a seller or a buyer is the
/// account card, the other two are the cards of a person of ادھار رقم and of a الگ کھاتہ.
fn account_action(word: &str) -> Option<DraftAction> {
    match word {
        "seller" | "buyer" => Some(DraftAction::Account),
        "money_lent_person" => Some(DraftAction::MoneyLentPerson),
        "khata" => Some(DraftAction::Khata),
        _ => None,
    }
}

fn is_account_card(action: DraftAction) -> bool {
    matches!(
        action,
        DraftAction::Account | DraftAction::MoneyLentPerson | DraftAction::Khata
    )
}

fn is_expense(action: DraftAction) -> bool {
    matches!(
        action,
        DraftAction::ShopExpense
            | DraftAction::PersonalExpense
            | DraftAction::PersonalReturn
            | DraftAction::PayableKhataPayment
    )
}

/// The Owner chose a fixed word of a choice box (a button, or words that say it).
pub(super) fn apply_choice(run: &Run<'_>, card: &mut CardState, key: &str, value: &str) -> bool {
    // ادھار رقم is no button of the type, but his own words for it still open its card (W6).
    let allowed = card
        .spec(key)
        .is_some_and(|spec| spec.choices.contains(&value))
        || (key == "kind" && value == "money_lent_person" && is_account_card(card.action));
    if !allowed || card.drops_the_opening(key, value) {
        return false;
    }
    // An entry whose type is asked becomes the card of that type, keeping the party, the amount and
    // the day (plan 114 S11, S12).
    if key == "type" && card.action == DraftAction::Entry {
        // Only a type that fits who the name is. وصولی and ادائیگی of a buyer or a seller stay
        // open: the wrong one of the two says why (plan 114 R3, R4).
        let fits = decide::types_for(run, card.text("party"));
        let sided = matches!(value, "receipt" | "payment") && fits.contains(&"advance");
        if !(fits.contains(&value) || sided) {
            return false;
        }
        let action = match value {
            "receipt" => DraftAction::Receipt,
            "payment" => DraftAction::Payment,
            "advance" => DraftAction::Advance,
            "money_lent" => DraftAction::MoneyLent,
            "money_lent_return" => DraftAction::MoneyLentReturn,
            "khata_out" => DraftAction::KhataOut,
            "khata_in" => DraftAction::KhataIn,
            "capital_in" => DraftAction::CapitalIn,
            "personal_expense" => DraftAction::PersonalExpense,
            _ => return false,
        };
        let old_party = card.text("party").to_owned();
        card.switch_action(action, &run.today_iso);
        // A partner's name is in the party box of the question card: the entry keeps it in his own.
        if old_party.starts_with('s') && card.has("partner") {
            card.set("partner", &old_party, FieldSource::Question);
            let _ = phase_b::after_record(run, card, "partner");
        }
        // The type he picked may not take the side of the name he typed (plan 114 R3, R4).
        let party = card.text("party").to_owned();
        if !party.is_empty() && !takes(run, action, &party) {
            let words = card.party_words.clone().unwrap_or_default();
            mark_wrong_side(run, card, "party", &words, Vec::new());
        }
        return true;
    }
    if key == "kind" && is_expense(card.action) {
        let Some(action) = expense_action(value) else {
            return false;
        };
        if action != card.action {
            card.switch_action(action, &run.today_iso);
        }
    }
    if key == "kind" && is_account_card(card.action) {
        let Some(action) = account_action(value) else {
            return false;
        };
        if action != card.action {
            card.switch_action(action, &run.today_iso);
        }
    }
    // A rule's side, charge and method must be allowed together (PRD 11.2): a word that is not is
    // refused, so the card asks again.
    if matches!(key, "side" | "charge" | "method") && card.action == DraftAction::CommissionRule {
        let before = card.text(key).to_owned();
        card.set(key, value, FieldSource::Card);
        if !phase_b::rule_combo_ok(card) {
            card.set(key, &before, FieldSource::Card);
            return false;
        }
        return true;
    }
    card.set(key, value, FieldSource::Card);
    if phase_c::is_venture(card.action) {
        phase_c::after_choice(run, card, key, value);
    }
    // Returned by salary: the salary head starts as the head named salary (PRD 16.5), shown.
    if key == "mode"
        && value == "salary"
        && card.text("salary_head").is_empty()
        && let Ok(Found::One(head)) = find_head(run, "salary")
    {
        card.set("salary_head", &head, FieldSource::AppDefault);
    }
    if key == "kind" && card.action == DraftAction::Account {
        let account_type = if value == "buyer" {
            AccountType::Buyer
        } else {
            AccountType::Seller
        };
        if let Ok(code) = accounts::next_code(&run.snap, account_type, None) {
            card.set("code", &code, FieldSource::AppDefault);
        }
    }
    true
}

/// The kinds of box that hold an account (`a<id>`).
fn is_account_kind(kind: FieldKind) -> bool {
    matches!(
        kind,
        FieldKind::Account
            | FieldKind::LentPerson
            | FieldKind::Khata
            | FieldKind::PayableKhata
            | FieldKind::Agent
            | FieldKind::AnyAccount
    )
}

/// A key typed or chosen for a record box: its prefix and a number.
fn record_key_ok(kind: FieldKind, key: &str) -> bool {
    let prefix = match kind {
        FieldKind::Account => 'a',
        FieldKind::Partner => 's',
        FieldKind::ExpenseHead => 'h',
        FieldKind::Staff => 't',
        FieldKind::City => 'c',
        FieldKind::Adda => 'd',
        FieldKind::Marka => 'm',
        FieldKind::Item => 'i',
        FieldKind::Packing => 'p',
        FieldKind::Lot => 'l',
        FieldKind::Garden => 'g',
        FieldKind::Trip => 'r',
        FieldKind::GardenGoods => 'v',
        FieldKind::TripGoods => 'u',
        k if is_account_kind(k) => 'a',
        _ => return false,
    };
    let mut chars = key.chars();
    chars.next() == Some(prefix) && !chars.as_str().is_empty() && chars.all(|c| c.is_ascii_digit())
}

/// Reads typed words into a box (rule W7, W8). The number in the same words ("bijli 3000") fills
/// the amount when the box is a record and the amount is still empty.
pub(super) fn read_into(
    run: &Run<'_>,
    card: &mut CardState,
    key: &str,
    typed: &str,
) -> Result<Read, ServiceError> {
    if key == stops::CHECK_KEY {
        return Ok(if stops::answer_check(card, typed) {
            Read::Filled
        } else {
            Read::Unreadable
        });
    }
    let Some(spec) = card.spec(key) else {
        return Ok(Read::Unreadable);
    };
    let typed = typed.trim();
    if let Some(read) = phase_c::read_into(run, card, spec, typed)? {
        return Ok(read);
    }
    match spec.kind {
        FieldKind::Choice => {
            let Some(word) = hear::choice_of(key, typed) else {
                return Ok(Read::Unreadable);
            };
            Ok(if apply_choice(run, card, key, word) {
                Read::Filled
            } else {
                Read::Unreadable
            })
        }
        // The helper figure counts the saved entry itself, so an edit takes a typed amount only.
        FieldKind::Money
            if key == "amount"
                && card.mode == DraftMode::New
                && hear::button_of(typed).is_some() =>
        {
            // "pura bakaya" / "purana bill": the screen's own helper gives the figure (PRD FR-7.58).
            let oldest = hear::button_of(typed) == Some(hear::AmountButton::Oldest);
            phase_b::fill_button_amount(run, card, oldest)?;
            Ok(if card.text("amount").is_empty() {
                Read::Unreadable
            } else {
                Read::Filled
            })
        }
        // The whole balance said in no sure form ("pura baqaya minus 500", "aadha baqaya"): no
        // figure is taken from it, not even the 500. The box keeps his words and asks the amount.
        FieldKind::Money
            if key == "amount"
                && hear::speaks_of_the_whole(typed)
                && hear::button_of(typed).is_none() =>
        {
            Ok(Read::Unreadable)
        }
        // A cost of a line (freight, labour, other cost) is optional: a typed 0 is "no cost" and fills
        // the box, so that it is asked no more. Every other money box needs more than 0.
        FieldKind::Money
            if is_line_cost(key)
                && matches!(parse_rupees(typed), Ok(zero) if zero == Paisa::ZERO) =>
        {
            card.set(key, "0", FieldSource::Question);
            Ok(Read::Filled)
        }
        FieldKind::Money => Ok(match plain_amount(key, typed) {
            Some(amount) => {
                card.set(key, &amount, FieldSource::Question);
                Read::Filled
            }
            None => Read::Unreadable,
        }),
        FieldKind::Number => Ok(match number_text(card, key, typed) {
            Some(number) => {
                card.set(key, &number, FieldSource::Question);
                Read::Filled
            }
            None => Read::Unreadable,
        }),
        FieldKind::Account
        | FieldKind::Partner
        | FieldKind::ExpenseHead
        | FieldKind::Staff
        | FieldKind::LentPerson
        | FieldKind::Khata
        | FieldKind::PayableKhata
        | FieldKind::Agent
        | FieldKind::AnyAccount
        | FieldKind::Item
        | FieldKind::Packing
        | FieldKind::Lot
        | FieldKind::City
        | FieldKind::Adda
        | FieldKind::Marka
        | FieldKind::Garden
        | FieldKind::Trip
        | FieldKind::GardenGoods
        | FieldKind::TripGoods => {
            // A lot's name has its counter in it ("aam-2"): its digits are part of the name.
            let words = if spec.kind == FieldKind::Lot {
                typed.to_owned()
            } else {
                hear::strip_numbers(typed)
            };
            if words.is_empty() {
                return Ok(Read::Unreadable);
            }
            let before = card.text(key).to_owned();
            let mut other_side = None;
            let found = match spec.kind {
                FieldKind::Account => match find_party(run, card.action, &words)? {
                    Party::Own(found) => found,
                    Party::OtherSide(longer) => {
                        other_side = Some(longer);
                        Found::Nothing
                    }
                },
                FieldKind::Partner => find_partner(run, &words),
                FieldKind::ExpenseHead => find_head(run, &words)?,
                FieldKind::Staff => find_collector(run, &words)?,
                other => resolve::find_for(run, other, &words)?.unwrap_or(Found::Nothing),
            };
            let mut read = put_found(card, key, found, FieldSource::Question);
            if let Some((_, narrow)) = card.narrow.as_mut().filter(|(k, _)| k == key)
                && narrow.is_empty()
            {
                narrow.clone_from(&words);
            }
            if let Some(longer) = other_side {
                mark_wrong_side(run, card, key, &words, longer);
                read = Read::Asked;
            }
            if spec.kind == FieldKind::Account && matches!(read, Read::Asked) {
                card.which = Some((key.to_owned(), words.clone()));
            }
            if spec.kind == FieldKind::Account
                && key == "party"
                && card.kind_named
                && let Some(narrowed) = narrow_to_takers(run, card, &words)
            {
                read = narrowed;
            }
            // A name that is in no account: the close names are offered (plan 114 C3), never a new
            // account.
            if matches!(read, Read::NotFound)
                && spec.kind == FieldKind::Account
                && is_voucher(card.action)
            {
                mark_not_found(run, card, key, &words);
                read = Read::Asked;
            }
            phase_b::after_record(run, card, key)?;
            drop_button_amount(card, key, &before);
            if card.has("amount")
                && card.text("amount").is_empty()
                && let Some(amount) = amount_beside(typed)
            {
                card.set("amount", &amount, FieldSource::Question);
            }
            Ok(read)
        }
        FieldKind::Text => {
            if typed.is_empty() {
                return Ok(Read::Unreadable);
            }
            if typed.chars().count() > MAX_ANSWER_CHARS {
                return Err(reject_field(ErrorCode::ErrTextTooLong, "text"));
            }
            // One typed name or narration fills both spellings.
            if matches!(key, "name_ur" | "name_en" | "text_ur" | "text_en") {
                set_name(run, card, typed);
            } else {
                card.set(key, typed, FieldSource::Question);
            }
            Ok(Read::Filled)
        }
        FieldKind::Date => {
            let ok = typed.len() == 10
                && typed.split('-').count() == 3
                && typed.chars().all(|c| c.is_ascii_digit() || c == '-');
            if ok {
                card.set(key, typed, FieldSource::Card);
            }
            Ok(if ok { Read::Filled } else { Read::Unreadable })
        }
        FieldKind::Flag => Ok(match typed {
            "true" | "false" => {
                card.set(key, typed, FieldSource::Card);
                Read::Filled
            }
            _ => Read::Unreadable,
        }),
    }
}

/// A voucher of a party: the card keeps a name that is in no account and asks close names (plan 114
/// C3). The other cards that hold a name (a lent person, a shop, a khata) offer their new-record card.
pub(super) fn is_voucher(action: DraftAction) -> bool {
    matches!(
        action,
        DraftAction::Receipt | DraftAction::Payment | DraftAction::Advance | DraftAction::Entry
    )
}

/// A name that is in no record: the box stays empty and the card asks "not found" with the words the
/// Owner typed. A party gets the close names as buttons (plan 114 C3).
pub(super) fn mark_not_found(run: &Run<'_>, card: &mut CardState, key: &str, words: &str) {
    card.set(key, "", FieldSource::Card);
    card.not_found = Some((key.to_owned(), words.to_owned()));
    card.narrow = None;
    let mut close = match key {
        "party" | "person"
            if matches!(
                card.action,
                DraftAction::MoneyLent | DraftAction::MoneyLentReturn
            ) =>
        {
            close::lent(run, words)
        }
        "party" => close::names(run, words),
        "partner" => close::partners(run, words),
        "head" => close_heads(run, words),
        _ => Vec::new(),
    };
    // Close names come from the voucher's own side only (plan 114 R5).
    if key == "party" {
        close.retain(|o| takes_card(run, card, &o.key));
    }
    card.offered = (!close.is_empty()).then(|| (key.to_owned(), close));
}

/// A helper button's figure belongs to the party it was read for: another party takes it away, and
/// the card asks (rule W7).
fn drop_button_amount(card: &mut CardState, key: &str, before: &str) {
    if key == "party"
        && card.text(key) != before
        && card
            .fields
            .iter()
            .any(|f| f.key == "amount" && f.source == FieldSource::Button)
    {
        card.set("amount", "", FieldSource::Card);
    }
}

/// The amount said beside a name ("arshad 5000"). A code ("0020") or a phone is no amount.
fn amount_beside(typed: &str) -> Option<String> {
    let rest: Vec<&str> = typed
        .split_whitespace()
        .filter(|w| !hear::is_code(w) && !hear::is_phone(w))
        .collect();
    amount_of(&rest.join(" "))
}

/// The number a typed answer holds, as text: exactly one number (rule W7). A rule's value may be a
/// percent ("6%", "2.5 percent"): it is then the percent method too, when none is chosen.
fn number_text(card: &mut CardState, key: &str, typed: &str) -> Option<String> {
    let mut found = figures::question_numbers(typed).into_iter();
    let first = found.next()?;
    if found.next().is_some() {
        return None;
    }
    if key == "value"
        && let (NumberUnit::Percent, Some(bps)) = (first.unit, first.bps)
    {
        // Also over a method already chosen: "6%" is never saved as 6 rupees on each نگ.
        if card.has("method") {
            card.set("method", "percent", FieldSource::Question);
        }
        return Some(hear::percent_text(bps));
    }
    matches!(first.unit, NumberUnit::Plain | NumberUnit::Amount).then(|| first.number.to_string())
}

/// A button: a fixed word of a choice box, or a record of the buttons offered, or a record key of
/// the right kind typed by the card's own picker.
fn apply_pick(
    run: &Run<'_>,
    card: &mut CardState,
    key: &str,
    value: &str,
) -> Result<bool, ServiceError> {
    if key == stops::CHECK_KEY {
        return Ok(stops::answer_check(card, value));
    }
    let Some(spec) = card.spec(key) else {
        return Ok(false);
    };
    if spec.kind == FieldKind::Choice {
        return Ok(apply_choice(run, card, key, value));
    }
    // A name that was both an account and a partner: the partner's button makes his entry.
    if let Some(action) = card.partner_action
        && key == "party"
        && partner_options(run).iter().any(|o| o.key == value)
    {
        card.switch_action(action, &run.today_iso);
        card.set("partner", value, FieldSource::Card);
        card.offered = None;
        card.which = None;
        card.partner_action = None;
        phase_b::after_record(run, card, "partner")?;
        return Ok(true);
    }
    // "پیشگی بنائیں": money to a buyer is a پیشگی (cash lent, PRD FR-15.11), the amount kept.
    if key == "party"
        && value == "advance"
        && matches!(card.action, DraftAction::Payment | DraftAction::Receipt)
        && card.wrong_side.is_some()
        && card.edit.is_none()
    {
        let words = card.wrong_side.take().map(|(_, words)| words);
        // Money to a buyer is his پیشگی; money a seller sent is his پیشگی too (BK-W04).
        let role = if card.action == DraftAction::Payment {
            "buyer"
        } else {
            "seller"
        };
        card.switch_action(DraftAction::Advance, &run.today_iso);
        // The پیشگی is of the one he named: only that side is looked at.
        if let Some(words) = words {
            let found = find_role(run, &words, role)?;
            if matches!(
                put_found(card, "party", found, FieldSource::Question),
                Read::Asked
            ) {
                card.which = Some(("party".to_owned(), words.clone()));
                if let Some((_, narrow)) = card.narrow.as_mut().filter(|(_, n)| n.is_empty()) {
                    narrow.clone_from(&words);
                }
            }
            phase_b::after_record(run, card, "party")?;
        }
        return Ok(true);
    }
    // "Which one is the amount?": one of the numbers he wrote (plan 114 S5).
    if key == "amount" && card.amounts.iter().any(|number| number == value) {
        card.set("amount", value, FieldSource::Card);
        card.amounts.clear();
        return Ok(true);
    }
    let offered = card
        .offered
        .as_ref()
        .is_some_and(|(k, options)| k == key && options.iter().any(|o| o.key == value));
    let partner_button =
        spec.kind == FieldKind::Partner && partner_options(run).iter().any(|o| o.key == value);
    let by_picker = record_key_ok(spec.kind, value)
        && match spec.kind {
            kind if is_account_kind(kind) => value
                .get(1..)
                .and_then(|id| id.parse::<i64>().ok())
                .is_some_and(|id| accounts::get(&run.snap, id).is_ok()),
            FieldKind::Partner => partner_button,
            _ => true,
        };
    // A button or a picked account is on the voucher's own side (plan 114 R3 to R5).
    let on_side = key != "party" || takes_card(run, card, value);
    if !((offered || partner_button || by_picker) && on_side) {
        return Ok(false);
    }
    let before = card.text(key).to_owned();
    card.set(key, value, FieldSource::Card);
    card.offered = None;
    card.not_found = None;
    card.narrow = None;
    card.wrong_side = None;
    phase_b::after_record(run, card, key)?;
    drop_button_amount(card, key, &before);
    // A name that was two people under a loose word ("jama", "add"): the one he picked sets the
    // kind. A پیشگی takes a seller or a buyer; any other (an الگ کھاتہ, an ادھار رقم person) turns
    // the card into the one that asks its type, with the party and the amount kept.
    if key == "party"
        && card.action == DraftAction::Advance
        && !card.kind_named
        && card.edit.is_none()
        && !takes(run, DraftAction::Advance, value)
    {
        card.switch_action(DraftAction::Entry, &run.today_iso);
        card.set("party", value, FieldSource::Card);
    }
    Ok(true)
}

// ---- the card --------------------------------------------------------------------------------

/// The date of the card in the form the checks read, `DD-MM-YYYY`. Empty for today.
fn date_for_checks(card: &CardState, today: &str) -> Option<String> {
    let iso = card.text("date");
    if iso.is_empty() || iso == today {
        return None;
    }
    let mut parts = iso.split('-');
    let (year, month, day) = (parts.next()?, parts.next()?, parts.next()?);
    Some(format!("{day}-{month}-{year}"))
}

fn id_of(card: &CardState, key: &str) -> Option<i64> {
    card.text(key).get(1..)?.parse().ok()
}

fn optional(text: &str) -> Option<String> {
    (!text.trim().is_empty()).then(|| text.trim().to_owned())
}

/// The warnings of the books for the card, as the checks give them; a failed read gives none
/// (the preview still shows the errors).
fn warnings_of(run: &Run<'_>, card: &CardState) -> Vec<FieldError> {
    let edit = card.mode == DraftMode::Edit;
    // An edit of a record of the انڈکس is checked by its own screen: the checks here would find
    // the record itself. An edit that has no entry yet has nothing to check.
    let venture = phase_c::is_venture(card.action);
    if edit
        && (card.entity_id.is_none() || (find::voucher_type_of(card.action).is_none() && !venture))
    {
        return Vec::new();
    }
    let input = WarningsInput {
        action: card.action.word().to_owned(),
        // The date of a saved entry cannot change, so it is no warning.
        date: (!edit)
            .then(|| date_for_checks(card, &run.today_iso))
            .flatten(),
        account_id: id_of(card, "party")
            .or_else(|| id_of(card, "person"))
            .or_else(|| id_of(card, "khata")),
        expense_head_id: id_of(card, "head"),
        partner_id: id_of(card, "partner"),
        exclude_voucher_id: card.entity_id.filter(|_| edit && !venture),
        exclude_venture_entry_id: card.entity_id.filter(|_| edit && venture),
        amount: optional(card.text("amount")),
        name_ur: optional(card.text("name_ur")),
        name_en: optional(card.text("name_en")),
        phone: optional(card.text("phone1")),
        tag: optional(card.text("tag")),
        side: optional(card.text("side")),
        charge: optional(card.text("charge")),
        item_id: id_of(card, "item"),
        venture_id: phase_c::venture_id(card),
        item_group: optional(card.text("group")),
        from_date: optional(card.text("from_date")),
        to_date: optional(card.text("to_date")),
    };
    let mut warnings = assistant_checks::warnings(&run.snap, &input).unwrap_or_default();
    if phase_c::is_venture(card.action) {
        warnings.extend(phase_c::warnings(run, card));
    }
    warnings
}

/// The records offered as buttons for the card that asks for one: the payable khatas, or the open
/// gardens, trips and lines of goods.
fn khata_options(run: &Run<'_>, card: &CardState) -> Vec<AnswerOption> {
    if phase_c::is_venture(card.action) {
        phase_c::options_of(run, card)
    } else if card.action == DraftAction::PayableKhataPayment {
        resolve::payable_khata_options(run)
    } else {
        Vec::new()
    }
}

/// The reply that shows the card. An amount above the Owner's limit, or a day after today or
/// closed, is no card (plan 114 17.6).
pub(super) fn show(run: &Run<'_>, card: &CardState) -> Finished {
    // A line of a list never leaves it by itself: it stays, not ready, with the reason (below).
    let listed = is_listed(run, card);
    if let Some(error) = stops::over_limit(run, card).filter(|_| !listed) {
        end(run, &card.draft_id, DraftOutcome::Left);
        let mut stopped = edit::refused(error, None);
        stopped.entry_route = Some(crate::answer::EntryRoute {
            screen: phase_b::route_of(card.action),
            party: None,
            start: None,
        });
        return stopped;
    }
    if let Some(error) = stops::bad_date(run, card).filter(|_| !listed) {
        end(run, &card.draft_id, DraftOutcome::Left);
        return edit::refused(error, None);
    }
    if let Some((error, route)) = stops::venture_stop(run, card)
        .or_else(|| nothing_to_sell(run, card))
        .filter(|_| !listed)
    {
        end(run, &card.draft_id, DraftOutcome::Left);
        let mut stopped = edit::refused(error, None);
        stopped.entry_route = Some(route);
        return stopped;
    }
    let mut finished = Finished::plain(AskOutcome::Draft);
    finished.draft = Some(shown_card(run, card));
    finished.finish_reason = Some("local".to_owned());
    finished
}

/// A garden's sale in another shop from a garden with no goods left for one.
fn sells_nothing(run: &Run<'_>, card: &CardState) -> bool {
    card.mode == DraftMode::New
        && card.action == DraftAction::GardenOtherSale
        && card.text("arrival").is_empty()
        && card.needs.iter().any(|key| key == "arrival")
        && !phase_c::has_goods(run, card).unwrap_or(true)
}

/// Such a sale with no garden left to sell from: the card could never be saved, so it is refused
/// with the reason, as a garden entry with no open garden is.
fn nothing_to_sell(
    run: &Run<'_>,
    card: &CardState,
) -> Option<(FieldError, crate::answer::EntryRoute)> {
    if !sells_nothing(run, card) || !phase_c::gardens_with_goods(run, card).ok()?.is_empty() {
        return None;
    }
    Some((
        no_stock_error("arrival", "garden"),
        crate::answer::EntryRoute {
            screen: EntryScreen::Gardens,
            party: None,
            start: None,
        },
    ))
}

/// "Nothing left to sell", with where (`shop` or `garden`) for the words of the panel.
fn no_stock_error(field: &str, place: &str) -> FieldError {
    FieldError::new(ErrorCode::ErrNothingToSell, field)
        .with("where", ErrorValue::Text(place.to_owned()))
}

/// What the card cannot take for lack of stock, so that no box is drawn without a right answer: our
/// shop with no lot, or a garden with nothing left while another garden has goods. `card` is the
/// copy that is drawn; the card in memory is not changed.
fn without_stock(run: &Run<'_>, card: &mut CardState) -> Option<FieldError> {
    if card.mode != DraftMode::New {
        return None;
    }
    if card.action == DraftAction::Fruit && card.text("source") != "other_shop" {
        let lots = mandi_services::fruit::lots(
            &run.snap,
            &FruitLotsInput {
                search: None,
                offset: 0,
                limit: 25,
            },
        )
        .ok()?;
        if lots.total_count > 0 {
            return None;
        }
        card.set("source", "", FieldSource::Card);
        return Some(no_stock_error("source", "shop"));
    }
    if sells_nothing(run, card) {
        let gardens = phase_c::gardens_with_goods(run, card).ok()?;
        if gardens.is_empty() {
            return None;
        }
        card.set("garden", "", FieldSource::Card);
        card.needs.retain(|key| key != "arrival");
        card.offered = Some(("garden".to_owned(), gardens));
        return Some(no_stock_error("garden", "garden"));
    }
    None
}

/// The entry that waits for this card's new record, when it holds an amount: the panel shows it, so
/// no amount he said is out of sight.
fn waiting_entry(run: &Run<'_>, card: &CardState) -> Option<Vec<QueuedEntry>> {
    let pending = run
        .d
        .runtime
        .pending_of(&card.conversation_id)
        .filter(|p| p.account_draft.as_deref() == Some(card.draft_id.as_str()))?;
    let fields: Vec<DraftField> = pending
        .fields
        .into_iter()
        .filter(|(_, text, _)| !text.is_empty())
        .map(|(key, text, source)| DraftField {
            key,
            text,
            source,
            required: true,
            old: None,
        })
        .collect();
    fields.iter().any(|f| f.key.contains("amount")).then(|| {
        vec![QueuedEntry {
            action: pending.action,
            fields,
        }]
    })
}

/// The card as drawn, with the stops of flow F2 on it: a line of a list above the limit stays, not
/// ready, with the reason beside it, and an amount far above the party's largest asks once.
pub(super) fn shown_card(run: &Run<'_>, card: &CardState) -> DraftCard {
    // The one question of the type offers what fits who the name is (plan 114 18.1).
    let mut narrowed = card.clone();
    let no_stock = without_stock(run, &mut narrowed);
    narrowed.types = decide::types_for(run, card.text("party"));
    let card = &narrowed;
    let partners = partner_options(run);
    let mut shown = card.to_card(warnings_of(run, card), &partners, &khata_options(run, card));
    // The numbers of his message the model lost (plan 114 point 25) stay a note until a box holds them.
    let left_out = super::prepare::left_out_warnings(card);
    if !left_out.is_empty() {
        shown.warnings.get_or_insert_with(Vec::new).extend(left_out);
    }
    shown.name = list::name_of(run, card);
    shown.queued = Some(run.d.runtime.queued_entries(&card.conversation_id))
        .filter(|q| !q.is_empty())
        .or_else(|| waiting_entry(run, card));
    if let Some(error) = no_stock {
        // Our shop is not offered while it has nothing.
        if error.field == "source" {
            for question in shown.questions.iter_mut().chain(shown.question.as_mut()) {
                if question.key == "source" {
                    question.choices.retain(|choice| choice.value != "shop");
                }
            }
        }
        shown.warnings.get_or_insert_with(Vec::new).push(error);
    }
    let stop = stops::over_limit(run, card)
        .or_else(|| stops::bad_date(run, card))
        .or_else(|| stops::venture_stop(run, card).map(|(error, _)| error));
    if let Some(error) = stop {
        if !shown.missing.contains(&error.field) {
            shown.missing.insert(0, error.field.clone());
            shown
                .questions
                .insert(0, stops::again_question(&error.field));
            shown.question = shown.questions.first().cloned();
        }
        shown.warnings.get_or_insert_with(Vec::new).push(error);
    } else if stops::asks_if_right(run, card) {
        shown.missing.insert(0, stops::CHECK_KEY.to_owned());
        shown.questions.insert(0, stops::check_question());
        shown.question = shown.questions.first().cloned();
    }
    shown
}

/// "یہ نام کھاتوں میں نہیں" with no card: nothing is drafted on a name that is not there (W9, E104).
/// The route says which screen makes the missing record: an account, a person of ادھار رقم, a
/// الگ کھاتہ or an آڑھتی دکان.
fn not_found(action: DraftAction, card: Option<&CardState>, run: &Run<'_>) -> Finished {
    let mut finished = Finished::plain(AskOutcome::NotFound);
    finished.asked_role = Some(crate::ask::AskedRole::Any);
    finished.entry_route = Some(crate::answer::EntryRoute {
        screen: phase_b::route_of(action),
        party: None,
        start: None,
    });
    finished.draft = card.map(|c| {
        let mut shown = c.to_card(
            warnings_of(run, c),
            &partner_options(run),
            &khata_options(run, c),
        );
        shown.name = list::name_of(run, c);
        shown
    });
    finished.finish_reason = Some("local".to_owned());
    finished
}

pub(super) fn fresh_id(run: &Run<'_>) -> String {
    run.d.runtime.new_draft_id(run.d.ctx)
}

/// Opens the draft row and keeps the card. A card that cannot get its row is not kept.
pub(super) fn register(run: &Run<'_>, card: CardState) -> Result<CardState, ServiceError> {
    assistant_drafts::open(
        run.d.ctx,
        &assistant_drafts::OpenDraft {
            draft_id: &card.draft_id,
            conversation_id: &card.conversation_id,
            action: card.action.word(),
            mode: card.mode.word(),
            entity: card.edit.as_ref().and_then(|e| e.entity),
            entity_id: card.entity_id,
        },
    )?;
    run.d.runtime.put_card(card.clone());
    Ok(card)
}

/// Ends a draft that was left or timed out.
pub(super) fn end(run: &Run<'_>, draft_id: &str, outcome: DraftOutcome) {
    run.d.runtime.take_card(draft_id);
    // A draft that already ended (saved, or closed by the panel) stays as it is.
    let _ = assistant_drafts::close(run.d.ctx, draft_id, outcome.word());
}

/// The conversation's open card, or `None`. A card untouched for 30 minutes is ended as expired
/// (state S14).
pub(super) fn live_card(run: &Run<'_>, conversation_id: &str) -> Option<CardState> {
    loop {
        let card = run.d.runtime.card_of_conversation(conversation_id)?;
        if card.is_stale() {
            end(run, &card.draft_id, DraftOutcome::Expired);
            continue;
        }
        // The row is the truth: a draft that ended by a logout, a lock, a save or a close is no card.
        let open = assistant_drafts::get(run.d.ctx, &card.draft_id)
            .ok()
            .flatten()
            .is_some_and(|row| row.outcome == "open");
        if open {
            return Some(card);
        }
        run.d.runtime.take_card(&card.draft_id);
    }
}

/// A conversation holds the card on screen and at most one that waits for "leave the first one?"
/// (plan 113 Section 6): a newer request takes the place of the one that waited. `shown` is the
/// card of the reply being sent.
pub(crate) fn keep_one_waiting(run: &Run<'_>, conversation_id: &str, shown: &str) {
    let cards = run.d.runtime.cards_of_conversation(conversation_id);
    if cards.first().is_none_or(|first| first.draft_id == shown) {
        return;
    }
    for card in cards.iter().skip(1).filter(|card| card.draft_id != shown) {
        end(run, &card.draft_id, DraftOutcome::Left);
    }
}

/// Keeps the action of the row in step with the card after a `kind` answer.
fn sync_action(run: &Run<'_>, card: &CardState, before: DraftAction) {
    // A card that asks "new or change?" keeps its word until he says, so it stays unsaveable.
    if card.action != before && card.either.is_none() {
        let _ = assistant_drafts::set_action(run.d.ctx, &card.draft_id, card.action.word());
    }
}

// ---- a new request ---------------------------------------------------------------------------

pub(super) fn action_of(intent: Intent) -> DraftAction {
    match intent {
        Intent::Receipt => DraftAction::Receipt,
        Intent::Payment => DraftAction::Payment,
        Intent::Advance => DraftAction::Advance,
        Intent::Expense(Some(ExpenseKind::Partner)) => DraftAction::PersonalExpense,
        Intent::Expense(Some(ExpenseKind::PartnerReturn)) => DraftAction::PersonalReturn,
        Intent::Expense(_) => DraftAction::ShopExpense,
        Intent::Capital { out: false } => DraftAction::CapitalIn,
        Intent::Capital { out: true } => DraftAction::CapitalOut,
        Intent::Account(_) => DraftAction::Account,
        Intent::Direct(action) => action,
    }
}

/// Fills a new card from the words of the request. Gives the name when a voucher's party is not in
/// the books: nothing is drafted for him (W9), but the rest of what the Owner said is read, so it can
/// be kept for the new account (PRD FR-7.94). A head, partner or name that is not found leaves its
/// box empty for the card to ask.
pub(super) fn fill_request(
    run: &Run<'_>,
    card: &mut CardState,
    request: &Request,
) -> Result<Option<String>, ServiceError> {
    let words = request.words.join(" ");
    let mut unknown: Option<String> = None;
    match request.intent {
        Intent::Receipt | Intent::Payment | Intent::Advance => {
            if !words.is_empty() {
                card.party_words = Some(words.clone());
                match find_party(run, card.action, &words)? {
                    Party::Own(found) => {
                        match put_found(card, "party", found, FieldSource::Question) {
                            Read::NotFound => unknown = Some(words.clone()),
                            Read::Asked => card.which = Some(("party".to_owned(), words.clone())),
                            Read::Filled | Read::Unreadable => {}
                        }
                    }
                    Party::OtherSide(longer) => {
                        mark_wrong_side(run, card, "party", &words, longer);
                    }
                }
                // The words of this reader name the kind (the peshgi word): only the people a
                // پیشگی takes stay.
                if request.intent == Intent::Advance {
                    narrow_to_takers(run, card, &words);
                }
            }
            // "pura bakaya" / "purana bill": the helper button of the screen, asked for in words.
            if let Some((_, which)) = request.extras.iter().find(|(k, _)| *k == "amount_button") {
                phase_b::fill_button_amount(run, card, which == "oldest")?;
            }
        }
        Intent::Expense(kind) => {
            let word = match kind {
                Some(ExpenseKind::Shop) => Some("shop"),
                Some(ExpenseKind::Partner) => Some("partner"),
                Some(ExpenseKind::PartnerReturn) => Some("partner_return"),
                None => None,
            };
            if let Some(word) = word {
                card.set("kind", word, FieldSource::Question);
            }
            if !words.is_empty() {
                if card.action == DraftAction::ShopExpense {
                    let found = find_head(run, &words)?;
                    let read = put_found(card, "head", found, FieldSource::Question);
                    // Only the shop's خرچہ has a head (a partner's personal one has a reason), so a
                    // head named in the words settles the kind: it is not asked (plan 113 W15).
                    if kind.is_none() && matches!(read, Read::Filled) {
                        card.set("kind", "shop", FieldSource::AppDefault);
                    }
                } else {
                    put_found(
                        card,
                        "partner",
                        find_partner(run, &words),
                        FieldSource::Question,
                    );
                }
            }
        }
        Intent::Capital { .. } => {
            if !words.is_empty() {
                put_found(
                    card,
                    "partner",
                    find_partner(run, &words),
                    FieldSource::Question,
                );
            }
        }
        Intent::Direct(action) if phase_c::is_venture(action) => {
            phase_c::fill(run, card, request)?;
        }
        Intent::Direct(_) => {
            unknown = phase_b::fill_direct(run, card, request)?;
        }
        Intent::Account(kind) => {
            if let Some(kind) = kind {
                let word = match kind {
                    AccountKind::Buyer => "buyer",
                    AccountKind::Seller => "seller",
                };
                apply_choice(run, card, "kind", word);
                card.set("kind", word, FieldSource::Question);
            }
            if !words.is_empty() {
                set_name(run, card, &words);
            }
            if let Some(phone) = &request.phone {
                card.set("phone1", phone, FieldSource::Question);
            }
            match request.opening_side {
                Some(OpeningSide::Dr) => {
                    card.set("opening_side", "dr", FieldSource::Question);
                }
                Some(OpeningSide::Cr) => {
                    card.set("opening_side", "cr", FieldSource::Question);
                }
                None => {}
            }
        }
    }
    if let Some(amount) = amount_of(&request.numbers_text) {
        let key = if matches!(request.intent, Intent::Account(_)) {
            "opening_amount"
        } else {
            "amount"
        };
        card.set(key, &amount, FieldSource::Question);
    } else if card.has("amount") && !matches!(request.intent, Intent::Account(_)) {
        // Two or more numbers and none said to be the amount ("akram 5000 3000 wasooli"): the card
        // asks which one, with each number as a button. Never guessed (plan 114 S5).
        card.amounts = candidate_amounts(&request.numbers_text);
    }
    // A name typed for a box that matched more than five records: the card asks for more of it.
    if let Some((key, words)) = card.narrow.as_mut()
        && words.is_empty()
    {
        let _ = key;
        words.clone_from(&request.words.join(" "));
    }
    // The day the Owner said. A date that is no day of the calendar leaves the box for him.
    if let Some(day) = request.day
        && card.has("date")
    {
        match edit::date_of(run, day) {
            Some(date) => card.set("date", &date.to_iso(), FieldSource::Question),
            None => {
                // A day that is no day of the calendar: the card asks "کس تاریخ کی؟" (plan 114 S13).
                if !card.needs.iter().any(|key| key == "date") {
                    card.needs.push("date".to_owned());
                }
                card.set("date", "", FieldSource::Card)
            }
        };
    }
    Ok(unknown)
}

/// What the Owner said in his own words, except the party: kept while his new account is made.
fn kept_fields(card: &CardState, party_key: &str) -> Vec<(String, String, FieldSource)> {
    card.fields
        .iter()
        .filter(|f| f.source == FieldSource::Question && !f.text.is_empty() && f.key != party_key)
        .map(|f| (f.key.clone(), f.text.clone(), f.source))
        .collect()
}

/// Opens a card for an action: a clear request fills it, a write chip leaves it empty. For the
/// partner capital the code box comes first while the section is locked (PRD FR-7.82, W6).
fn open_card(
    run: &Run<'_>,
    conversation_id: &str,
    action: DraftAction,
    request: Option<&Request>,
    typed: Option<&str>,
) -> Result<Finished, ServiceError> {
    if matches!(action, DraftAction::CapitalIn | DraftAction::CapitalOut) && run.partner_locked {
        let mut finished = Finished::plain(AskOutcome::Locked);
        finished.locked = true;
        finished.wait = Some(Wait::Draft {
            action,
            text: typed.map(str::to_owned),
        });
        finished.finish_reason = Some("local".to_owned());
        return Ok(finished);
    }
    let no_name = request.is_none_or(|r| r.words.is_empty());
    open_with(run, conversation_id, action, no_name, |card| {
        let unknown = match request {
            Some(request) => fill_request(run, card, request)?,
            None => None,
        };
        if card.action == DraftAction::Account && typed.is_some_and(decide::mentions_opening) {
            card.needs.push("opening_side".to_owned());
        }
        // A line with no word for the kind, like one whose type is asked, asks "which one" of a
        // name that is two things.
        let open_kind = card.action == DraftAction::Entry
            || typed.is_some_and(|t| hear::hear_untyped(t).is_some());
        if open_kind && let Some(request) = request {
            let way = typed.map_or(MoneyDirection::None, direction_of);
            decide::which_one(
                run,
                card,
                &request.words.join(" "),
                way,
                typed.unwrap_or_default(),
            );
        }
        Ok(unknown)
    })
}

/// A new card of an action, filled by `fill`, which returns a name that is not in the books. Nothing
/// is kept and nothing is shown: a row of a list card is built this way (plan 113 Section 5.3).
pub(super) fn build_card(
    run: &Run<'_>,
    conversation_id: &str,
    action: DraftAction,
    fill: impl FnOnce(&mut CardState) -> Result<Option<String>, ServiceError>,
) -> Result<(CardState, Option<String>), ServiceError> {
    let code = phase_b::next_code_for(run, action);
    let mut card = CardState::new(
        &fresh_id(run),
        conversation_id,
        action,
        &run.today_iso,
        code.as_deref(),
    );
    // A card of a person of ادھار رقم or of a الگ کھاتہ is already that kind (the box stays, so the
    // Owner can still change it, PRD FR-7.67).
    match action {
        DraftAction::MoneyLentPerson => {
            card.set("kind", "money_lent_person", FieldSource::AppDefault);
        }
        DraftAction::Khata => {
            card.set("kind", "khata", FieldSource::AppDefault);
        }
        _ => {}
    }
    let unknown = fill(&mut card)?;
    // A voucher on a name that is in no account leaves the box empty, and the card asks "not found"
    // with the close names (plan 114 C3). Nothing is made for it: no new account, no route.
    if let Some(words) = &unknown
        && is_voucher(action)
    {
        mark_not_found(run, &mut card, phase_b::party_key(action), words);
    }
    Ok((card, unknown))
}

/// The card of the new ادھار رقم person a loan waits for: it takes the name he gave, and the loan
/// comes back with his amount once the person is saved (PRD FR-7.94).
fn open_new_person(run: &Run<'_>, conversation_id: &str) -> Result<Finished, ServiceError> {
    open_with(
        run,
        conversation_id,
        DraftAction::MoneyLentPerson,
        true,
        |_| Ok(None),
    )
}

/// A new card of an action, filled by `fill`, which returns a name that is not in the books.
/// `no_name` is true when the words give no name of their own, so a new account can take the name
/// a voucher was waiting for.
pub(super) fn open_with(
    run: &Run<'_>,
    conversation_id: &str,
    action: DraftAction,
    no_name: bool,
    fill: impl FnOnce(&mut CardState) -> Result<Option<String>, ServiceError>,
) -> Result<Finished, ServiceError> {
    // A name that is in no account keeps its card: the amount and the rest the Owner said stay, the
    // box asks "not found" with the close names (plan 114 C3, U4). No new account is offered.
    let (mut card, unknown) = build_card(run, conversation_id, action, fill)?;
    // "naya banda ... udhar lena hai 5000": the new person first, then the loan, whoever has the name
    // already (plan 114 Section 21). A staff member is refused below.
    if action == DraftAction::MoneyLent
        && let Some(name) = card.creates_person.take()
        && (!decide::is_staff(run, &name)
            || !matches!(resolve::find_lent_person(run, &name)?, Found::Nothing))
    {
        run.d.runtime.put_pending(
            conversation_id,
            PendingVoucher {
                action,
                fields: kept_fields(&card, phase_b::party_key(action)),
                party_key: phase_b::party_key(action).to_owned(),
                party_text: name,
                account_draft: None,
                touched: Instant::now(),
            },
        );
        return open_new_person(run, conversation_id);
    }
    if let Some(party_text) = unknown {
        // A staff member is no person of ادھار رقم: no card, and the reason (plan 114 17.6).
        if matches!(
            action,
            DraftAction::MoneyLent | DraftAction::MoneyLentReturn
        ) && decide::is_staff(run, &party_text)
            && close::lent(run, &party_text).is_empty()
        {
            let error = FieldError::new(ErrorCode::ErrAssistantStaffNotLent, "person");
            return Ok(edit::refused(error, None));
        }
        // Words that name nobody as a whole but one of them does ("rahim bhai pakra di"): the app
        // read more than a name, so the model reads the message. The caller sees "not found".
        let each: Vec<String> = party_text.split_whitespace().map(str::to_owned).collect();
        let too_much = is_voucher(action) && read_too_much(run, &each)?;
        // A misspelt person of ادھار رقم keeps his card: the close persons are asked "کیا مطلب X؟",
        // closest first, never picked alone (BK-Y08).
        let close_lent = matches!(
            action,
            DraftAction::MoneyLent | DraftAction::MoneyLentReturn
        ) && !close::lent(run, &party_text).is_empty();
        // A misspelt name of a voucher ("abdul rahman" for "Abdul Rehman") is asked the same way: the
        // close names of the voucher's own side, even when a word of it is a record by itself.
        let near_name = is_voucher(action)
            && close::names(run, &party_text)
                .iter()
                .any(|option| takes_card(run, &card, &option.key));
        if close_lent || near_name {
            mark_not_found(run, &mut card, phase_b::party_key(action), &party_text);
        } else if too_much || !is_voucher(action) {
            // Nothing is drafted for it. What else the Owner said (the amount) is kept in memory, so
            // the record can come back once the new person, shop or khata is made (PRD FR-7.94).
            run.d.runtime.put_pending(
                conversation_id,
                PendingVoucher {
                    action,
                    fields: kept_fields(&card, phase_b::party_key(action)),
                    party_key: phase_b::party_key(action).to_owned(),
                    party_text,
                    account_draft: None,
                    touched: Instant::now(),
                },
            );
            return Ok(not_found(action, None, run));
        }
    }
    // A new account opened with no name of its own after such a voucher starts from that name and
    // remembers which voucher comes back. Any other new card ends the wait.
    let waiting = if matches!(
        action,
        DraftAction::Account
            | DraftAction::MoneyLentPerson
            | DraftAction::Khata
            | DraftAction::AgentShop
    ) && no_name
    {
        run.d
            .runtime
            .pending_of(conversation_id)
            .filter(|p| p.account_draft.is_none() && phase_b::creator_of(p.action) == Some(action))
    } else {
        run.d.runtime.take_pending(conversation_id);
        None
    };
    if let Some(p) = &waiting {
        if card.text("name_ur").is_empty() && card.text("name_en").is_empty() {
            set_name(run, &mut card, &p.party_text);
        }
        card.then = Some(p.action);
    }
    phase_c::prepare(run, &mut card)?;
    decide::default_opening(&mut card);
    let card = register(run, card)?;
    if let Some(mut p) = waiting {
        p.account_draft = Some(card.draft_id.clone());
        p.touched = Instant::now();
        run.d.runtime.put_pending(conversation_id, p);
    }
    Ok(show(run, &card))
}

/// The voucher card comes back after its new account was saved: the account in `party`, and the
/// amount and the rest the Owner said kept (PRD FR-7.94).
fn resume_voucher(
    run: &Run<'_>,
    conversation_id: &str,
    pending: &PendingVoucher,
    account_id: i64,
) -> Result<Finished, ServiceError> {
    let mut card = CardState::new(
        &fresh_id(run),
        conversation_id,
        pending.action,
        &run.today_iso,
        None,
    );
    for (key, text, source) in &pending.fields {
        card.set(key, text, *source);
    }
    card.set(
        &pending.party_key,
        &format!("a{account_id}"),
        FieldSource::Card,
    );
    run.d.runtime.take_pending(conversation_id);
    let card = register(run, card)?;
    Ok(show(run, &card))
}

/// The pending voucher of a conversation whose new account was saved: the voucher and the new
/// account's id. A wait whose account card was left or timed out is dropped.
fn saved_account_for(
    run: &Run<'_>,
    conversation_id: &str,
    action: DraftAction,
) -> Result<Option<(PendingVoucher, i64)>, ServiceError> {
    let Some(pending) = run.d.runtime.pending_of(conversation_id) else {
        return Ok(None);
    };
    if pending.action != action {
        return Ok(None);
    }
    let Some(account_draft) = &pending.account_draft else {
        return Ok(None);
    };
    match assistant_drafts::get(run.d.ctx, account_draft)? {
        Some(row) if row.outcome == "saved" => Ok(match (&row.entity, row.entity_id) {
            (Some(entity), Some(id)) if entity.starts_with("account") => Some((pending, id)),
            _ => None,
        }),
        Some(row) if row.outcome != "open" => {
            run.d.runtime.take_pending(conversation_id);
            Ok(None)
        }
        _ => Ok(None),
    }
}

/// A clear request from the question box, with no model call. `None` when the words are no
/// request, or when the open card takes them as an answer or a correction.
///
/// # Errors
/// `ServiceError::Db` when the draft row cannot be written.
///
/// `for_model` is set when the message is a write the app cannot read well: then the model reads
/// it, and no other shortcut of the app answers it.
pub(crate) fn try_ask(
    run: &Run<'_>,
    conv: &Conversation,
    text: &str,
    for_model: &mut bool,
) -> Result<Option<Finished>, ServiceError> {
    // A minus, paisa or zero ends here with its reason: nothing is read and no model is asked
    // (plan 114 17.6).
    if let Some(code) = stops::bad_amount(text) {
        return Ok(Some(edit::refused(FieldError::new(code, "amount"), None)));
    }
    let live = live_card(run, &conv.id);
    // A saved entry is named: its edit card, before the words are read as a new one.
    if live.as_ref().is_some_and(|c| c.mode == DraftMode::Edit)
        && hear::says_date_change(text)
        && hear::hear_edit(text).is_none()
        && !edit_ventures::changes_another_date(text)
    {
        let entry = live
            .as_ref()
            .and_then(|c| c.edit.as_ref())
            .and_then(|e| e.shown.entry.clone());
        if let Some(card) = live {
            run.d.runtime.put_card(card);
        }
        let error = FieldError::new(ErrorCode::ErrEditDateFixed, "date");
        return Ok(Some(edit::refused(error, entry)));
    }
    // "wo 10k nahi 9k thi" right after a save: the entry just saved, set to the new amount (RU-E27).
    if let Some(finished) = edit::corrects_last_save(run, &conv.id, text)? {
        return Ok(Some(finished));
    }
    // A correction of a row of the list on screen ("arshad wali wasooli 3500 kar do") is read before
    // the editor of saved entries takes the words.
    if let Some(finished) = super::list::try_correct(run, conv, text)? {
        return Ok(Some(finished));
    }
    // "bijli ka kharcha 1200 kar do": kept while the new line asks "new or change?".
    let mut either: Option<TwoWay> = None;
    let edited = match edit_ventures::try_open(run, &conv.id, text)? {
        Some(finished) => Some(finished),
        None => match hear::hear_edit(text) {
            Some(request) => {
                let finished = edit::open(run, &conv.id, &request, text)?;
                // "ehsan ki payment 1 lakh kar do" with nothing saved of his is a new line, which the
                // reader below takes; with one saved it is that one changed (lead, 13-12-2026).
                let new_line =
                    finished.outcome == AskOutcome::NotFound && hear::loose_set(text).is_some();
                // The model reads it, never the reader of new entries: that would add a second one.
                // A new line beside a correction ("akram 4000 wasooli, 4000 ko 4500 kar do") is the
                // model's too.
                if finished.outcome == AskOutcome::NotFound
                    && !new_line
                    && (super::list::lines_with_amounts(text) > 1
                        || (!request.words.is_empty()
                            && !is_record(run, &request.words.join(" "))?))
                {
                    if let Some(card) = live {
                        run.d.runtime.put_card(card);
                    }
                    *for_model = true;
                    return Ok(None);
                }
                (!new_line).then_some(finished)
            }
            None => {
                // "bijli ka kharcha 1200 kar do": with a saved bijli expense it names, it is a new
                // one or that one set to 1200. It is never silently either: the new line asks which
                // (plan 114 E6). With none saved it is simply a new line.
                if let Some(request) = hear::two_way_expense(text)
                    && edit::exists(run, &request)?
                {
                    either = Some(TwoWay {
                        request,
                        text: text.to_owned(),
                    });
                }
                None
            }
        },
    };
    // A new card never closes the one on screen: the panel asks the Owner which to keep (plan 113
    // Section 6), and a refusal changes nothing.
    if let Some(finished) = edited {
        return Ok(Some(finished));
    }
    // Several entries in one message, or a correction or an answer to a row of an open list (plan 113
    // Section 5.3).
    // W1: a list is the app's only when it explains every part of it. A part it does not read is the
    // model's (plan 114 L6).
    if let Some(many) = super::list::read_many(text) {
        let mut all = many.unread.is_empty();
        for (row, said) in many.rows.iter().zip(&many.sources) {
            all = all && explains(run, row, said)?;
        }
        if !all {
            if let Some(card) = live {
                run.d.runtime.put_card(card);
            }
            *for_model = true;
            return Ok(None);
        }
    }
    if let Some(finished) = super::list::try_ask(run, conv, text)? {
        return Ok(Some(finished));
    }
    // "naya banda add kro jis ne udhar lena hai": a new person and then the loan. The model reads
    // the name.
    if decide::new_borrower(text) {
        if let Some(card) = live {
            run.d.runtime.put_card(card);
        }
        *for_model = true;
        return Ok(None);
    }
    // The day the words say is read apart from the rest: its words are no name and no amount.
    let said_day = hear::day_of_words(text);
    let reader_text = match said_day {
        Some(_) => hear::without_day_words(text),
        None => text.to_owned(),
    };
    if let Some(mut request) = hear::hear(&reader_text) {
        // "galat tha", "badal do": a change to an entry that exists is never a new entry card, which
        // saved would post the money twice. The app did not find the entry, so the model searches.
        if hear::says_edit(text) && hear::loose_set(text).is_none() {
            if let Some(card) = live {
                run.d.runtime.put_card(card);
            }
            *for_model = true;
            return Ok(None);
        }
        match said_day {
            // A day the app cannot read ("parson", two dates): the model reads the message, and the
            // day box is left for the Owner (a wrong day is never filled in for him).
            Some(None) => {
                if let Some(card) = live {
                    run.d.runtime.put_card(card);
                }
                *for_model = true;
                return Ok(None);
            }
            Some(Some(day)) => request.day = Some(day),
            None => {}
        }
        if !explains(run, &request, text)? {
            if let Some(card) = live {
                run.d.runtime.put_card(card);
            }
            *for_model = true;
            return Ok(None);
        }
        // "akram ne qist 5000 di" names no garden: it is no garden card, and the open card stays.
        if !phase_c::fits_the_books(run, &request)? {
            if let Some(card) = live {
                run.d.runtime.put_card(card);
            }
            *for_model = true;
            return Ok(None);
        }
        // "mahi se 3000 wasooli", Mahi being a person of ادھار رقم or an الگ کھاتہ and no buyer: the
        // entry of his own record, never a وصولی with his name "not found".
        if let Some(own) = record_of_another_kind(run, &request)? {
            request.intent = Intent::Direct(own);
        }
        // "akram ko 5000 wasooli": the words disagree with the kind, so the card asks the type.
        let action = if hear::type_conflicts(text, request.intent) {
            DraftAction::Entry
        } else {
            action_of(request.intent)
        };
        let finished = open_card(run, &conv.id, action, Some(&request), Some(text))?;
        // A partner's personal خرچہ has a reason ("bachon ki fees"): words beside his name that are
        // no name are that reason, which the model reads from the message, never guessed here.
        if matches!(request.intent, Intent::Expense(Some(ExpenseKind::Partner)))
            && words_beside_partner(run, &request.words)
        {
            run.d.runtime.take_pending(&conv.id);
            *for_model = true;
            return Ok(None);
        }
        // Never ask what the message gave (plan 114 18): an amount the reader could not place is the
        // model's to read. "Which amount?" with his numbers as buttons is a question of its own.
        if finished.draft.as_ref().is_some_and(asks_a_bare_amount)
            && !figures::question_numbers(&hear::money_words(text)).is_empty()
        {
            run.d.runtime.take_pending(&conv.id);
            *for_model = true;
            return Ok(None);
        }
        if finished.outcome == AskOutcome::NotFound && read_too_much(run, &request.words)? {
            run.d.runtime.take_pending(&conv.id);
            *for_model = true;
            return Ok(None);
        }
        if let Some(two_way) = either
            && let Some(draft) = &finished.draft
            && let Some(mut card) = run.d.runtime.take_card(&draft.draft_id)
        {
            card.either = Some(Box::new(two_way));
            assistant_drafts::set_action(
                run.d.ctx,
                &card.draft_id,
                assistant_drafts::ASKING_ACTION,
            )?;
            run.d.runtime.put_card(card.clone());
            return Ok(Some(show(run, &card)));
        }
        return Ok(Some(finished));
    }
    let Some(mut card) = live else {
        let finished = untyped_entry(run, conv, text)?;
        // A write the reader could not place is the model's, never a lookup's (W1).
        *for_model = finished.is_none() && is_for_model(text);
        return Ok(finished);
    };
    let before = card.action;
    let was = card.clone();
    // The chat answers the card as it is drawn: with no stock another box is asked, and a word for
    // what has none is read and refused with its reason again.
    without_stock(run, &mut card);
    let outcome = answer_in_chat(run, &mut card, text)?;
    let Some(read) = outcome else {
        run.d.runtime.put_card(was);
        *for_model = is_for_model(text);
        return Ok(None);
    };
    // An answer over the limit of one entry: said so, and the card stays as it was.
    if matches!(read, Read::Filled)
        && let Some(error) = newly_over(run, &was, &card, None)
    {
        run.d.runtime.put_card(was);
        return Ok(Some(edit::refused(error, None)));
    }
    sync_action(run, &card, before);
    run.d.runtime.put_card(card.clone());
    Ok(Some(match read {
        Read::NotFound => not_found(card.action, Some(&card), run),
        _ => show(run, &card),
    }))
}

/// The refusal of an answer that takes a card over the limit of one entry. A card that was over
/// already is judged only on the box just answered.
fn newly_over(
    run: &Run<'_>,
    was: &CardState,
    card: &CardState,
    key: Option<&str>,
) -> Option<FieldError> {
    let error = stops::over_limit(run, card)?;
    (key == Some(error.field.as_str()) || stops::over_limit(run, was).is_none()).then_some(error)
}

/// True for the card of one line of a list.
fn is_listed(run: &Run<'_>, card: &CardState) -> bool {
    run.d
        .runtime
        .list_with(&card.conversation_id, &card.draft_id)
        .is_some()
}

/// True for words that ask to write: a command to make a record, or a message with an amount that
/// is no question ("bijli ka kharcah 3500 likho"). The app answers neither by itself (plan 114
/// 17.5).
pub(super) fn is_for_model(text: &str) -> bool {
    let an_amount = || !figures::question_numbers(&hear::money_words(text)).is_empty();
    // "faislabad safar diesel 7000": a trip or a garden and an amount, and no question.
    let of_a_venture = || hear::names_a_venture(text) && !hear::asks_a_question(text);
    // A balance to set is the app's own refusal.
    hear::asks_to_write(text)
        || ((hear::may_write(text) || of_a_venture()) && an_amount() && !hear::sets_a_balance(text))
        || (names_an_entry(text, an_amount()) && !hear::sets_a_balance(text))
}

/// "ans ki wasooli", "انس کی وصولی", "bijli ka bill": a record of the books and the kind of an entry,
/// and nothing else. It is a write that asks its amount, never a read (RU-W47, RU-K27).
pub(crate) fn is_a_bare_entry(run: &Run<'_>, text: &str) -> bool {
    bare_entry(run, text).is_some()
}

/// The name he typed and the word of the kind of a bare entry (see [`is_a_bare_entry`]): `("bijli",
/// "bill")` for "bijli ka bill". When the model gives no frame for it, the app reads these (RU-K27).
pub(super) fn bare_entry(run: &Run<'_>, text: &str) -> Option<(String, String)> {
    const CONNECTORS: [&str; 6] = ["ki", "ka", "ke", "کی", "کا", "کے"];
    const KINDS: [&str; 14] = [
        "wasooli",
        "wasuli",
        "vasooli",
        "ugrahi",
        "adaigi",
        "adayegi",
        "peshgi",
        "kharcha",
        "bill",
        "bil",
        "وصولی",
        "ادائیگی",
        "پیشگی",
        "خرچہ",
    ];
    if hear::asks_a_question(text)
        || hear::reads_like_a_question(text)
        || !figures::question_numbers(text).is_empty()
    {
        return None;
    }
    let words = name_words(text);
    let listed = |list: &[&str], word: &String| list.iter().any(|w| name_words(w).contains(word));
    let [name @ .., connector, kind] = words.as_slice() else {
        return None;
    };
    if name.is_empty() || name.len() > 3 || !listed(&CONNECTORS, connector) || !listed(&KINDS, kind)
    {
        return None;
    }
    if !is_record(run, &name.join(" ")).unwrap_or(false) {
        return None;
    }
    // The words as he typed them, when each is one word of the message.
    let typed: Vec<&str> = text
        .split_whitespace()
        .map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()))
        .filter(|w| !w.is_empty())
        .collect();
    (typed.len() == words.len()).then(|| {
        let at = typed.len().saturating_sub(2);
        (
            typed.iter().take(at).copied().collect::<Vec<_>>().join(" "),
            typed.last().copied().unwrap_or_default().to_owned(),
        )
    })
}

/// True for words that name an entry with an amount or a word of doing, and ask nothing: "wasooli
/// likhni hai", "6000 ugrahi", "adnan sarmaya jama". The app answers no such message as a read.
fn names_an_entry(text: &str, an_amount: bool) -> bool {
    const ENTRIES: [&str; 19] = [
        "ada",
        "ادا",
        "wasooli",
        "wasuli",
        "vasooli",
        "ugrahi",
        "adaigi",
        "adayegi",
        "peshgi",
        "sarmaya",
        "kharcha",
        "udhar",
        "وصولی",
        "اگراہی",
        "ادائیگی",
        "پیشگی",
        "سرمایہ",
        "خرچہ",
        "ادھار",
    ];
    const DOING: [&str; 21] = [
        "likhni",
        "likhna",
        "likho",
        "likhdo",
        "karni",
        "karna",
        "karo",
        "krni",
        "krna",
        "jama",
        "dalni",
        "dalna",
        "add",
        "لکھنی",
        "لکھنا",
        "لکھو",
        "کرنی",
        "کرنا",
        "کرو",
        "جمع",
        "ڈالنی",
    ];
    if hear::asks_a_question(text) {
        return false;
    }
    let words = name_words(text);
    let has = |listed: &[&str]| {
        listed
            .iter()
            .flat_map(|word| name_words(word))
            .any(|word| words.contains(&word))
    };
    // "peshgi" alone is a wish to write one, not a question.
    has(&ENTRIES) && (an_amount || has(&DOING) || words.len() == 1)
}

/// True when the words are a record of the books.
/// The words of the text that name an account of the books, whole words of its name ("ans 5000"
/// names Ans), the longest run of up to three words first. A name that only sounds like a word of the
/// message ("share") is none. `None` when no run of words is an account.
pub(super) fn record_in(run: &Run<'_>, text: &str) -> Option<String> {
    let words: Vec<&str> = text
        .split_whitespace()
        .filter(|w| !w.chars().any(|c| c.is_ascii_digit()))
        .collect();
    for len in (1..=3_usize).rev() {
        for start in 0..words.len() {
            let Some(run_of) = words.get(start..start.saturating_add(len)) else {
                continue;
            };
            let name = run_of.join(" ");
            let typed = name_words(&name);
            if typed.len() != len || typed.iter().any(|w| w.chars().count() < 2) {
                continue;
            }
            let named = match find_account(run, &name) {
                Ok(Found::One(key)) => key
                    .strip_prefix('a')
                    .and_then(|id| id.parse::<i64>().ok())
                    .and_then(|id| accounts::get(&run.snap, id).ok())
                    .is_some_and(|row| {
                        let mut own = name_words(&row.name_ur);
                        own.extend(name_words(&row.name_en));
                        typed.iter().all(|word| own.contains(word))
                    }),
                Ok(Found::Many(options)) => options.iter().any(|o| named_exactly(o, &typed)),
                _ => false,
            };
            if named {
                return Some(name);
            }
        }
    }
    None
}

pub(super) fn is_record(run: &Run<'_>, words: &str) -> Result<bool, ServiceError> {
    Ok(!matches!(find_account(run, words)?, Found::Nothing)
        || !matches!(find_partner(run, words), Found::Nothing)
        || !matches!(find_head(run, words)?, Found::Nothing)
        || !matches!(resolve::find_lent_person(run, words)?, Found::Nothing)
        || !matches!(resolve::find_khata(run, words)?, Found::Nothing)
        || !matches!(resolve::find_payable_khata(run, words)?, Found::Nothing)
        || !matches!(find_collector(run, words)?, Found::Nothing)
        || !matches!(
            resolve::find_in_scope(run, SearchScope::Item, 'i', words)?,
            Found::Nothing
        ))
}

/// True for an action whose name words are the name of a record that is not there yet.
fn names_a_new_record(action: DraftAction) -> bool {
    use DraftAction as A;
    matches!(
        action,
        A::Account
            | A::MoneyLentPerson
            | A::Khata
            | A::Item
            | A::Packing
            | A::City
            | A::Store
            | A::ExpenseHead
            | A::Adda
            | A::Marka
            | A::Narration
            | A::Staff
            | A::AgentShop
    )
}

/// Plan 114 W1 and W2: the app's own reader takes a message, or one line of a list, only when it
/// explains every word of it. The words left after the kind, command, number and filler words must be
/// records of the books; the name of a new record is never made from them; a long message is the
/// model's.
fn explains(run: &Run<'_>, request: &Request, said: &str) -> Result<bool, ServiceError> {
    if hear::is_long(said) {
        return Ok(false);
    }
    if let Intent::Direct(action) = request.intent
        && phase_c::is_venture(action)
    {
        return phase_c::explains(run, request);
    }
    if request.words.is_empty() {
        return Ok(true);
    }
    let joined = request.words.join(" ");
    Ok(match request.intent {
        // The card may take a khata or a head for money paid, so any record of the books.
        Intent::Receipt | Intent::Payment | Intent::Advance => is_record(run, &joined)?,
        // A new کھاتہ's name is read by the model, never from the words left over.
        Intent::Account(_) => false,
        Intent::Direct(action) if names_a_new_record(action) => false,
        _ => {
            let mut every = true;
            for word in &request.words {
                every = every && is_record(run, word)?;
            }
            every || is_record(run, &joined)?
        }
    })
}

/// The entry of a person of ادھار رقم or of an الگ کھاتہ that a وصولی or an ادائیگی names: the name is
/// no buyer and no seller, and the money's way settles which entry it is.
fn record_of_another_kind(
    run: &Run<'_>,
    request: &Request,
) -> Result<Option<DraftAction>, ServiceError> {
    let direction = match request.intent {
        Intent::Receipt => MoneyDirection::Took,
        Intent::Payment => MoneyDirection::Gave,
        _ => return Ok(None),
    };
    let words = request.words.join(" ");
    if words.is_empty() || !matches!(find_account(run, &words)?, Found::Nothing) {
        return Ok(None);
    }
    Ok(match decide::local(run, &words, direction)? {
        own @ (DraftAction::MoneyLentReturn
        | DraftAction::MoneyLent
        | DraftAction::KhataIn
        | DraftAction::KhataOut) => Some(own),
        _ => None,
    })
}

/// "akram 5000": a name that is one account and one amount, and no word for the kind. The card asks
/// the type (plan 114 S11). Anything else is for the model.
fn untyped_entry(
    run: &Run<'_>,
    conv: &Conversation,
    text: &str,
) -> Result<Option<Finished>, ServiceError> {
    let Some(mut request) = hear::hear_untyped(text) else {
        return Ok(None);
    };
    if amount_of(&request.numbers_text).is_none() {
        return Ok(None);
    }
    // "usman ke 5000": the word of possession is no part of the name.
    request.words.retain(|word| !is_possessive(word));
    let name = request.words.join(" ");
    if name.is_empty() {
        return Ok(None);
    }
    let way = direction_of(text);
    match find_account(run, &name)? {
        Found::One(_) => {
            let action = decide::local(run, &name, way)?;
            return open_card(run, &conv.id, action, Some(&request), Some(text)).map(Some);
        }
        // Several accounts carry the name: it is the model's message, none is picked here.
        Found::Many(_) | Found::TooMany(_) => return Ok(None),
        Found::Nothing => {}
    }
    // A partner, a person of ادھار رقم or an الگ کھاتہ with one amount and no word for the kind: he
    // is in the books, so only the type is asked and no model is called (plan 114 S15, L15). With
    // a way the money went, the model reads the message.
    if way != MoneyDirection::None {
        return Ok(None);
    }
    let Some(key) = other_record(run, &name)? else {
        return Ok(None);
    };
    open_with(run, &conv.id, DraftAction::Entry, false, |card| {
        card.set("party", &key, FieldSource::Question);
        card.party_words = Some(name.clone());
        if let Some(amount) = amount_of(&request.numbers_text) {
            card.set("amount", &amount, FieldSource::Question);
        }
        Ok(None)
    })
    .map(Some)
}

/// "ka", "ki", "ke": the words that join a name to what follows.
fn is_possessive(word: &str) -> bool {
    matches!(
        word.to_lowercase().as_str(),
        "ka" | "ki" | "ke" | "کا" | "کی" | "کے"
    )
}

/// The one record of the books, outside the buyers and sellers, that carries the whole name: a
/// partner, a person of ادھار رقم or an الگ کھاتہ. `None` when none or more than one does, and for a
/// name that only sounds like one.
fn other_record(run: &Run<'_>, name: &str) -> Result<Option<String>, ServiceError> {
    let typed = name_words(name);
    let mut found: Vec<String> = partner_options(run)
        .into_iter()
        .filter(|option| named_exactly(option, &typed))
        .map(|option| option.key)
        .collect();
    for role in ["money_lent", "separate_khata"] {
        if let Found::One(key) = find_role(run, name, role)? {
            found.push(key);
        }
    }
    let [only] = found.as_slice() else {
        return Ok(None);
    };
    Ok(Some(only.clone()))
}

/// The card asks the amount and offers none to press.
fn asks_a_bare_amount(card: &DraftCard) -> bool {
    card.missing.iter().any(|k| k == "amount")
        && !card
            .questions
            .iter()
            .any(|q| q.key == "amount" && !q.choices.is_empty())
}

/// Which way the money went, only where the words leave no doubt.
fn direction_of(text: &str) -> MoneyDirection {
    match hear::money_way(&text.replace("/-", " ")) {
        Some(MoneyWay::In) => MoneyDirection::Took,
        Some(MoneyWay::Out) => MoneyDirection::Gave,
        None if they_took(text) => MoneyDirection::Gave,
        None => MoneyDirection::None,
    }
}

/// "adnan ne 5000 liye": the other person took it, so it went out. "se", "ko", "hum ne" or money
/// that came back leave it open.
fn they_took(text: &str) -> bool {
    const BY: [&str; 2] = ["ne", "نے"];
    const TOOK: [&str; 5] = ["liye", "liya", "lia", "لیے", "لیا"];
    const OTHER: [&str; 15] = [
        "se",
        "سے",
        "ko",
        "کو",
        "hum",
        "ham",
        "main",
        "mein",
        "ہم",
        "میں",
        "wapas",
        "wapsi",
        "wapis",
        "واپس",
        "واپسی",
    ];
    let words = name_words(text);
    let has = |listed: &[&str]| {
        listed
            .iter()
            .flat_map(|word| name_words(word))
            .any(|word| words.contains(&word))
    };
    has(&BY) && has(&TOOK) && !has(&OTHER)
}

/// "ye peshgi hai": nothing but the type of the open money card, which it then is, with its name
/// and its amount.
fn retyped(run: &Run<'_>, card: &mut CardState, text: &str) -> bool {
    const FILLER: [&str; 13] = [
        "ye", "yeh", "yah", "wo", "woh", "hai", "he", "tha", "یہ", "وہ", "ہے", "تھا", "تھی",
    ];
    const NO: [&str; 4] = ["nahi", "nahin", "ni", "نہیں"];
    let money_card = matches!(
        card.action,
        DraftAction::Receipt | DraftAction::Payment | DraftAction::Advance | DraftAction::Entry
    );
    if card.mode != DraftMode::New || !money_card {
        return false;
    }
    let listed = |words: &[&str], word: &String| words.iter().any(|w| name_words(w).contains(word));
    let words: Vec<String> = name_words(text)
        .into_iter()
        .enumerate()
        .filter(|(at, w)| !(listed(&FILLER, w) || *at == 0 && listed(&NO, w)))
        .map(|(_, w)| w)
        .collect();
    let [word] = words.as_slice() else {
        return false;
    };
    let action = if listed(&["peshgi", "advance", "پیشگی"], word) {
        DraftAction::Advance
    } else if listed(&["wasooli", "wasuli", "vasooli", "ugrahi", "وصولی"], word) {
        DraftAction::Receipt
    } else if listed(&["adaigi", "adayegi", "ادائیگی"], word) {
        DraftAction::Payment
    } else {
        return false;
    };
    if action == card.action {
        return true;
    }
    let party = card.text("party").to_owned();
    card.switch_action(action, &run.today_iso);
    if !party.is_empty() {
        card.set("party", &party, FieldSource::Card);
        if !takes(run, action, &party) {
            let words = card.party_words.clone().unwrap_or_default();
            mark_wrong_side(run, card, "party", &words, Vec::new());
        }
    }
    true
}

/// True when words stand beside the partner's name that name no partner and are no plain verb of
/// the sentence ("kiya", "jama"): they are a reason, a thing the app cannot place.
fn words_beside_partner(run: &Run<'_>, words: &[String]) -> bool {
    const VERBS: [&str; 14] = [
        "kiya", "kia", "kiye", "diya", "dia", "liya", "lia", "jama", "karwaya", "karaya", "کیا",
        "دیا", "لیا", "جمع",
    ];
    let own: Vec<String> = partner_options(run)
        .iter()
        .flat_map(|option| {
            let mut own = name_words(&option.name.name_ur);
            own.extend(name_words(&option.name.name_en));
            own
        })
        .collect();
    words
        .iter()
        .flat_map(|w| name_words(w))
        .any(|w| !own.contains(&w) && !VERBS.contains(&w.as_str()) && w != "کروایا")
}

/// True when the words named nobody as a whole but one of them does: the app read more than a name
/// ("rahim bhai pakra di"), so the model reads the message instead of the app saying that nobody
/// has that name.
fn read_too_much(run: &Run<'_>, words: &[String]) -> Result<bool, ServiceError> {
    if words.len() < 2 {
        return Ok(false);
    }
    for word in words {
        if !matches!(find_account(run, word)?, Found::Nothing)
            || !matches!(find_partner(run, word), Found::Nothing)
            || !matches!(resolve::find_lent_person(run, word)?, Found::Nothing)
            || !matches!(resolve::find_khata(run, word)?, Found::Nothing)
        {
            return Ok(true);
        }
    }
    Ok(false)
}

/// True when the words say sorry: the number beside them is the right one.
fn says_sorry(text: &str) -> bool {
    const SORRY: [&str; 12] = [
        "sorry",
        "sory",
        "maaf",
        "maf",
        "oops",
        "galti",
        "ghalti",
        "معذرت",
        "معافی",
        "غلطی",
        "سوری",
        "معاف",
    ];
    let words = name_words(text);
    SORRY
        .iter()
        .flat_map(|word| name_words(word))
        .any(|word| words.contains(&word))
}

/// A chat message while a card is open: a correction (W17), or the answer to the first missing
/// box. `None` when it is neither (it goes on to the other paths and the card stays as it was).
fn answer_in_chat(
    run: &Run<'_>,
    card: &mut CardState,
    text: &str,
) -> Result<Option<Read>, ServiceError> {
    // "New or change?" is answered by its buttons: a message never fills a box under it.
    if card.either.is_some() {
        return Ok(None);
    }
    if retyped(run, card, text) {
        return Ok(Some(Read::Filled));
    }
    if let Some(correction) = hear::hear_correction(text) {
        return correct(run, card, correction);
    }
    // "sorry 3500 tha": an apology and one number is the amount he meant (RU-E25). The old amount
    // never stays under it.
    if card.has("amount")
        && says_sorry(text)
        && let Some(amount) = number_text(card, "amount", text)
    {
        card.set("amount", &amount, FieldSource::Question);
        return Ok(Some(Read::Filled));
    }
    // The shares of a new garden or trip are said in one line, longer than a short answer.
    if let Some(read) = phase_c::chat(run, card, text) {
        return Ok(Some(read));
    }
    if hear::reads_like_a_question(text) || text.split_whitespace().count() > MAX_ANSWER_WORDS {
        return Ok(None);
    }
    // "haan" or "nahi" to "is this amount right?".
    if stops::asks_if_right(run, card) && stops::answer_check(card, text) {
        return Ok(Some(Read::Filled));
    }
    let Some(key) = card.missing().into_iter().next() else {
        return Ok(None);
    };
    match read_into(run, card, &key, text)? {
        Read::Unreadable => Ok(None),
        other => Ok(Some(other)),
    }
}

/// The optional cost boxes of a line of goods: freight, labour and other cost.
fn is_line_cost(key: &str) -> bool {
    key == "freight"
        || key.starts_with('l')
            && ["_freight", "_labour", "_other_cost"]
                .iter()
                .any(|end| key.ends_with(end))
}

/// The box a correction without a label changes: the record the card already holds (the party, the
/// partner or the head), or its first record box.
fn record_box(card: &CardState) -> Option<String> {
    let records: Vec<&str> = [
        "party", "person", "khata", "partner", "head", "agent", "garden", "trip",
    ]
    .into_iter()
    .filter(|k| card.has(k))
    .collect();
    records
        .iter()
        .find(|k| !card.text(k).is_empty())
        .or_else(|| records.first())
        .map(|k| (*k).to_owned())
}

fn correct(
    run: &Run<'_>,
    card: &mut CardState,
    correction: Correction,
) -> Result<Option<Read>, ServiceError> {
    match correction {
        Correction::Labeled { key, text } => {
            if !card.has(key) {
                return Ok(None);
            }
            Ok(Some(read_into(run, card, key, &text)?).filter(|r| !matches!(r, Read::Unreadable)))
        }
        Correction::Value(words) => {
            let joined = words.join(" ");
            // Only a number: the amount.
            if hear::strip_numbers(&joined).is_empty() {
                return Ok(match amount_beside(&joined) {
                    Some(amount) if card.has("amount") => {
                        card.set("amount", &amount, FieldSource::Question);
                        Some(Read::Filled)
                    }
                    _ => None,
                });
            }
            let Some(key) = record_box(card) else {
                return Ok(None);
            };
            Ok(Some(read_into(run, card, &key, &joined)?)
                .filter(|r| !matches!(r, Read::Unreadable)))
        }
    }
}

// ---- the commands -----------------------------------------------------------------------------

pub(super) fn conversation_of(
    d: &Deps<'_>,
    given: Option<&str>,
) -> Result<(String, Conversation), ServiceError> {
    let given = crate::conversation::checked_conversation_id(given)?;
    let id = given.map_or_else(|| d.runtime.new_conversation_id(d.ctx), str::to_owned);
    let conv = d
        .runtime
        .take(&id)
        .unwrap_or_else(|| Conversation::new(&id));
    Ok((id, conv))
}

/// A write chip (`assistant_draft_start`): an empty card of the action, no model, no count, no
/// internet. An action of a later phase is `ERR_NOT_IMPLEMENTED`.
///
/// # Errors
/// `ERR_NOT_IMPLEMENTED` on `action`; `ERR_FORMAT_INVALID` on `conversation_id`;
/// `ERR_ASSISTANT_BUSY`; `ServiceError::Db`.
pub fn start(d: &Deps<'_>, input: &AssistantDraftStartInput) -> Result<AskReply, ServiceError> {
    if super::keys::spec_of(input.action).is_none() {
        return Err(ServiceError::reject_field(
            ErrorCode::ErrNotImplemented,
            "action",
        ));
    }
    let _guard = d
        .runtime
        .try_begin()
        .ok_or_else(|| ServiceError::reject(ErrorCode::ErrAssistantBusy))?;
    let (id, conv) = conversation_of(d, input.conversation_id.as_deref())?;
    let run = Run::new(d)?;
    let turn = Turn {
        question: format!("write:{}", input.action.word()),
        ..Turn::default()
    };
    // The next entry of a message that held several: its card was made with the message, and comes
    // back now that the one before it is saved.
    let finished = if let Some(mut card) = run.d.runtime.take_queued(&id, input.action) {
        card.then = run.d.runtime.queued_action(&id);
        let card = register(&run, card)?;
        show(&run, &card)
    } else {
        // The account that a voucher waited for is saved: the voucher card comes back with it.
        match saved_account_for(&run, &id, input.action)? {
            Some((pending, account_id)) => resume_voucher(&run, &id, &pending, account_id)?,
            None => open_card(&run, &id, input.action, None, None)?,
        }
    };
    run.conclude(conv, turn, finished, Source::Chip, None)
}

/// The partner code was given after a locked write request: the card opens now, as the request
/// asked, with no new count.
///
/// # Errors
/// `ERR_PARTNER_LOCKED` while the section is still locked; `ServiceError::Db`.
pub(crate) fn continue_after_code(
    run: &Run<'_>,
    conv: Conversation,
    turn: Turn,
    action: DraftAction,
    typed: Option<&str>,
    parent: i64,
) -> Result<AskReply, ServiceError> {
    if run.partner_locked {
        return Err(ServiceError::reject(ErrorCode::ErrPartnerLocked));
    }
    let finished = match typed.and_then(|t| hear::hear_edit(t).map(|r| (r, t))) {
        Some((request, text)) => edit::open(run, &conv.id, &request, text)?,
        None => {
            let request = typed.and_then(hear::hear);
            open_card(run, &conv.id, action, request.as_ref(), typed)?
        }
    };
    run.conclude(conv, turn, finished, Source::Continue, Some(parent))
}

/// An answer to the card (`assistant_draft_answer`): a typed answer or a button for any box. The
/// app reads it; no model call, not counted. The card comes back with the box filled and the next
/// question.
///
/// # Errors
/// `ERR_REQUIRED` / `ERR_TEXT_TOO_LONG` on `text`; `ERR_SECRET_IN_QUESTION` on `text`;
/// `ERR_DRAFT_NOT_FOUND` / `ERR_DRAFT_NOT_OPEN` on `draft_id`; `ERR_OUT_OF_RANGE` on `choice` or
/// `key`; `ERR_FORMAT_INVALID` on `text` for words the box cannot take.
pub fn answer(d: &Deps<'_>, input: &AssistantDraftAnswerInput) -> Result<AskReply, ServiceError> {
    // A row of a list card is read as one card is, and the whole list comes back (plan 113 Section 5.3).
    if let Some(reply) = super::list::answer(d, input)? {
        return Ok(reply);
    }
    let typed = input
        .text
        .as_deref()
        .map(str::trim)
        .filter(|t| !t.is_empty());
    let chosen = input
        .choice
        .as_deref()
        .map(str::trim)
        .filter(|c| !c.is_empty());
    if typed.is_none() && chosen.is_none() {
        return Err(reject_field(ErrorCode::ErrRequired, "text"));
    }
    if let Some(text) = typed {
        if text.chars().count() > MAX_ANSWER_CHARS {
            return Err(reject_field(ErrorCode::ErrTextTooLong, "text"));
        }
        // The sign and the code never go through a box that reaches the log (rule W11).
        if assistant_secret::question_holds_secret(d.ctx, text)? {
            return Err(reject_field(ErrorCode::ErrSecretInQuestion, "text"));
        }
    }
    let _guard = d
        .runtime
        .try_begin()
        .ok_or_else(|| ServiceError::reject(ErrorCode::ErrAssistantBusy))?;
    let run = Run::new(d)?;
    let mut card = take_open_card(&run, &input.conversation_id, &input.draft_id)?;
    // PRD FR-7.96: the date of a saved entry never changes.
    if card.mode == DraftMode::Edit && input.key == "date" {
        d.runtime.put_card(card);
        return Err(reject_field(ErrorCode::ErrEditDateFixed, "date"));
    }
    // "کون سا؟" about saved entries: the button opens that entry's card.
    if card.edit.as_ref().is_some_and(|e| !e.choices.is_empty()) {
        let picked = match chosen.filter(|_| input.key == "entry") {
            Some(value) => edit::pick(&run, &card, value)?,
            None => None,
        };
        let Some(finished) = picked else {
            d.runtime.put_card(card);
            return Err(reject_field(ErrorCode::ErrOutOfRange, "choice"));
        };
        let (_, conv) = conversation_of(d, Some(&input.conversation_id))?;
        let turn = Turn {
            question: format!("card:{}", input.key),
            ..Turn::default()
        };
        return run.conclude(conv, turn, finished, Source::Continue, None);
    }
    // "خریداری، بکری یا نقصان؟" (RU-T21): the card of the type he picks takes the place of this one.
    if !card.alternates.is_empty() {
        let picked = chosen.filter(|value| {
            input.key == TRIP_TYPE_KEY
                && (*value == TRIP_PURCHASE || card.alternates.iter().any(|(own, _)| own == value))
        });
        let Some(value) = picked else {
            d.runtime.put_card(card);
            return Err(reject_field(ErrorCode::ErrOutOfRange, "choice"));
        };
        let mut alternates = std::mem::take(&mut card.alternates);
        if let Some(at) = alternates.iter().position(|(own, _)| *own == value) {
            let (_, mut other) = alternates.swap_remove(at);
            other.draft_id.clone_from(&card.draft_id);
            other.opened = card.opened;
            other.left_out = std::mem::take(&mut card.left_out);
            other.excused = std::mem::take(&mut card.excused);
            card = other;
        }
        let named = assistant_drafts::set_action(d.ctx, &card.draft_id, card.action.word());
        d.runtime.put_card(card.clone());
        named?;
        let finished = show(&run, &card);
        let (_, conv) = conversation_of(d, Some(&input.conversation_id))?;
        let turn = Turn {
            question: format!("card:{}", input.key),
            ..Turn::default()
        };
        return run.conclude(conv, turn, finished, Source::Continue, None);
    }
    // "A new expense, or change the saved one?" (plan 114 E6): the card waits for one of the two.
    if card.either.is_some() {
        let picked = chosen.filter(|value| {
            input.key == EITHER_KEY && (*value == EITHER_NEW || *value == EITHER_EDIT)
        });
        let Some(value) = picked else {
            d.runtime.put_card(card);
            return Err(reject_field(ErrorCode::ErrOutOfRange, "choice"));
        };
        let two_way = card.either.take();
        let finished = match two_way {
            Some(two_way) if value == EITHER_EDIT => {
                let opened =
                    edit::open(&run, &card.conversation_id, &two_way.request, &two_way.text);
                match opened {
                    Ok(opened) if opened.draft.is_some() => {
                        end(&run, &card.draft_id, DraftOutcome::Left);
                        opened
                    }
                    // The saved entry cannot be changed (locked, or gone since the question): the
                    // line stays and asks again, with the reason beside it (plan 114 E7).
                    Ok(mut refused) => {
                        card.either = Some(two_way);
                        d.runtime.put_card(card.clone());
                        let mut asking = show(&run, &card);
                        asking.edit_refusal = refused.edit_refusal.take();
                        asking.entry_route = refused.entry_route.take();
                        asking
                    }
                    Err(error) => {
                        card.either = Some(two_way);
                        d.runtime.put_card(card);
                        return Err(error);
                    }
                }
            }
            _ => {
                // The row says what it is again, so the new expense can be saved.
                let named = assistant_drafts::set_action(d.ctx, &card.draft_id, card.action.word());
                d.runtime.put_card(card.clone());
                named?;
                show(&run, &card)
            }
        };
        let (_, conv) = conversation_of(d, Some(&input.conversation_id))?;
        let turn = Turn {
            question: format!("card:{}", input.key),
            ..Turn::default()
        };
        return run.conclude(conv, turn, finished, Source::Continue, None);
    }
    let before = card.action;
    let was = card.clone();
    let result = match (typed, chosen) {
        (_, Some(value)) => apply_pick(&run, &mut card, &input.key, value)
            .map(|ok| if ok { Read::Filled } else { Read::Unreadable }),
        (Some(text), None) => read_into(&run, &mut card, &input.key, text),
        (None, None) => Ok(Read::Unreadable),
    };
    let read = match result {
        Ok(read) => read,
        Err(error) => {
            d.runtime.put_card(card);
            return Err(error);
        }
    };
    if matches!(read, Read::Unreadable) {
        d.runtime.put_card(card.clone());
        let field = if chosen.is_some() { "choice" } else { "text" };
        let money = card
            .spec(&input.key)
            .is_some_and(|spec| spec.kind == FieldKind::Money);
        let code = match typed {
            _ if chosen.is_some() => ErrorCode::ErrOutOfRange,
            // 0, -5, 10.5 or words in an amount box: the reason the screen would give.
            Some(text) if money => match parse_rupees(text) {
                Err(code) => code,
                Ok(Paisa::ZERO) => ErrorCode::ErrMustBeMoreThanZero,
                Ok(_) => ErrorCode::ErrFormatInvalid,
            },
            _ => ErrorCode::ErrFormatInvalid,
        };
        return Err(reject_field(code, field));
    }
    // Over the limit of one entry: refused under the box as 0 and -5 are, and the card stays
    // (PRD E109). Save never sees the refused amount.
    if matches!(read, Read::Filled)
        && let Some(error) = newly_over(&run, &was, &card, Some(&input.key))
    {
        d.runtime.put_card(was);
        let mut refused = Rejection::from(error);
        refused.field = Some(if chosen.is_some() { "choice" } else { "text" }.to_owned());
        return Err(ServiceError::Rejected(vec![refused]));
    }
    sync_action(&run, &card, before);
    d.runtime.put_card(card.clone());
    let finished = match read {
        Read::NotFound => not_found(card.action, Some(&card), &run),
        _ => show(&run, &card),
    };
    let (conv_id, conv) = conversation_of(d, Some(&input.conversation_id))?;
    let _ = conv_id;
    let turn = Turn {
        question: typed.map_or_else(|| format!("card:{}", input.key), str::to_owned),
        ..Turn::default()
    };
    run.conclude(conv, turn, finished, Source::Continue, None)
}

/// The open card of a draft id in this conversation, taken out of memory to work on it. A card
/// that is gone (the app restarted) or stale ends its draft as expired.
fn take_open_card(
    run: &Run<'_>,
    conversation_id: &str,
    draft_id: &str,
) -> Result<CardState, ServiceError> {
    let refuse = |code| reject_field(code, "draft_id");
    let row = assistant_drafts::get(run.d.ctx, draft_id)?;
    match row {
        None => return Err(refuse(ErrorCode::ErrDraftNotFound)),
        Some(row) if row.conversation_id != conversation_id => {
            return Err(refuse(ErrorCode::ErrDraftNotFound));
        }
        Some(row) if row.outcome == "saved" => return Err(refuse(ErrorCode::ErrDraftAlreadySaved)),
        Some(row) if row.outcome != "open" => return Err(refuse(ErrorCode::ErrDraftNotOpen)),
        Some(_) => {}
    }
    match run.d.runtime.take_card(draft_id) {
        Some(card) if !card.is_stale() => Ok(card),
        Some(_) | None => {
            end(run, draft_id, DraftOutcome::Expired);
            Err(refuse(ErrorCode::ErrDraftNotOpen))
        }
    }
}

/// The end of a draft (`assistant_draft_close`): "رہنے دیں", or a card that timed out.
///
/// # Errors
/// `ERR_DRAFT_NOT_FOUND` / `ERR_DRAFT_NOT_OPEN` on `draft_id`.
pub fn close(
    ctx: &mandi_services::Context,
    runtime: &crate::runtime::Runtime,
    input: &AssistantDraftCloseInput,
) -> Result<DraftClosed, ServiceError> {
    let outcome: DraftOutcome = input.outcome.into();
    assistant_drafts::close(ctx, &input.draft_id, outcome.word())?;
    runtime.take_card(&input.draft_id);
    Ok(DraftClosed {
        draft_id: input.draft_id.clone(),
        outcome,
    })
}

/// Ends the open card of a conversation as expired: the panel started a new question, the Owner
/// logged out or the app locked (plan 113 state S14). Nothing is saved; a card that is not there
/// changes nothing.
pub fn expire_conversation(
    ctx: &mandi_services::Context,
    runtime: &crate::runtime::Runtime,
    conversation_id: &str,
) {
    runtime.take_pending(conversation_id);
    runtime.take_queue(conversation_id);
    super::list::expire_conversation(ctx, runtime, conversation_id);
    for card in runtime.cards_of_conversation(conversation_id) {
        runtime.take_card(&card.draft_id);
        let _ = assistant_drafts::close(ctx, &card.draft_id, DraftOutcome::Expired.word());
    }
}
