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
use mandi_services::core::error::{ErrorCode, FieldError};
use mandi_services::core::search::SearchScope;
use mandi_services::core::text;
use mandi_services::core::translit::{Direction, Kind};
use mandi_services::domain::figures::NumberUnit;
use mandi_services::{
    ServiceError, accounts, assistant_drafts, assistant_secret, figures, partners, search, translit,
};
use serde_json::json;

use super::edit;
use super::edit_ventures;
use super::find;
use super::hear::{self, AccountKind, Correction, ExpenseKind, Intent, OpeningSide, Request};
use super::keys::FieldKind;
use super::phase_b;
use super::phase_c;
use super::resolve;
use super::state::{CardState, PendingVoucher};
use super::{
    AssistantDraftAnswerInput, AssistantDraftCloseInput, AssistantDraftStartInput, DraftAction,
    DraftClosed, DraftMode, DraftOutcome, FieldSource,
};
use crate::answer::{AnswerName, AnswerOption};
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

/// The amount in the Owner's words: exactly one plain or lakh-hazar-crore number, as whole rupees
/// in text (rule W7). Two numbers are no amount: the app does not guess which.
pub(super) fn amount_of(input: &str) -> Option<String> {
    let mut found = figures::question_numbers(input)
        .into_iter()
        .filter(|n| matches!(n.unit, NumberUnit::Plain | NumberUnit::Amount));
    let first = found.next()?;
    found.next().is_none().then(|| first.number.to_string())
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
    AnswerOption {
        key,
        name,
        city: None,
        balance: None,
        checked: false,
        dead: false,
        date: None,
        qty: None,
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
    let numbers = figures::question_numbers("");
    let env = run.env(&numbers, words);
    let drafted = tools::find::run(
        &env,
        &State::default(),
        &json!({"text": words, "role": "any_party"}),
    );
    let Ok(drafted) = drafted else {
        return Ok(Found::Nothing);
    };
    let Some(Node::List(matches)) = drafted.node.get(&["matches"]) else {
        return Ok(Found::Nothing);
    };
    let options: Vec<AnswerOption> = fill::options_of_matches(matches)
        .into_iter()
        .filter(|o| o.key.starts_with('a'))
        .collect();
    Ok(found_of(options))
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
    let prefix: Vec<AnswerOption> = all.iter().filter(|o| hit(o, false)).cloned().collect();
    if !prefix.is_empty() {
        return found_of(prefix);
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
    let allowed = card
        .spec(key)
        .is_some_and(|spec| spec.choices.contains(&value));
    if !allowed {
        return false;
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
        FieldKind::Money => Ok(match amount_of(typed) {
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
            let found = match spec.kind {
                FieldKind::Account => find_account(run, &words)?,
                FieldKind::Partner => find_partner(run, &words),
                FieldKind::ExpenseHead => find_head(run, &words)?,
                FieldKind::Staff => find_collector(run, &words)?,
                other => resolve::find_for(run, other, &words)?.unwrap_or(Found::Nothing),
            };
            let read = put_found(card, key, found, FieldSource::Question);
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
            if key == "name_ur" || key == "name_en" {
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
    let Some(spec) = card.spec(key) else {
        return Ok(false);
    };
    if spec.kind == FieldKind::Choice {
        return Ok(apply_choice(run, card, key, value));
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
    if !(offered || partner_button || by_picker) {
        return Ok(false);
    }
    let before = card.text(key).to_owned();
    card.set(key, value, FieldSource::Card);
    card.offered = None;
    phase_b::after_record(run, card, key)?;
    drop_button_amount(card, key, &before);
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

/// The reply that shows the card.
pub(super) fn show(run: &Run<'_>, card: &CardState) -> Finished {
    let partners = partner_options(run);
    let mut finished = Finished::plain(AskOutcome::Draft);
    finished.draft =
        Some(card.to_card(warnings_of(run, card), &partners, &khata_options(run, card)));
    finished.finish_reason = Some("local".to_owned());
    finished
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
    });
    finished.draft = card.map(|c| {
        c.to_card(
            warnings_of(run, c),
            &partner_options(run),
            &khata_options(run, c),
        )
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
    if card.action != before {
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
                match put_found(
                    card,
                    "party",
                    find_account(run, &words)?,
                    FieldSource::Question,
                ) {
                    Read::NotFound => unknown = Some(words.clone()),
                    Read::Filled | Read::Asked | Read::Unreadable => {}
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
    }
    // The day the Owner said. A date that is no day of the calendar leaves the box for him.
    if let Some(day) = request.day
        && card.has("date")
    {
        match edit::date_of(run, day) {
            Some(date) => card.set("date", &date.to_iso(), FieldSource::Question),
            None => card.set("date", "", FieldSource::Card),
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
    open_with(
        run,
        conversation_id,
        action,
        no_name,
        |card| match request {
            Some(request) => fill_request(run, card, request),
            None => Ok(None),
        },
    )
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
    Ok((card, unknown))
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
    let (mut card, unknown) = build_card(run, conversation_id, action, fill)?;
    if let Some(party_text) = unknown {
        // Nothing is drafted for a name that is not there. What else the Owner said (the amount) is
        // kept in memory, so the voucher can come back once the account is made (PRD FR-7.94).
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
    // A correction of a row of the list on screen ("arshad wali wasooli 3500 kar do") is read before
    // the editor of saved entries takes the words.
    if let Some(finished) = super::list::try_correct(run, conv, text)? {
        return Ok(Some(finished));
    }
    let edited = match edit_ventures::try_open(run, &conv.id, text)? {
        Some(finished) => Some(finished),
        None => match hear::hear_edit(text) {
            Some(request) => {
                let finished = edit::open(run, &conv.id, &request, text)?;
                // The model reads it, never the reader of new entries: that would add a second one.
                if finished.outcome == AskOutcome::NotFound && read_too_much(run, &request.words)? {
                    if let Some(card) = live {
                        run.d.runtime.put_card(card);
                    }
                    *for_model = true;
                    return Ok(None);
                }
                Some(finished)
            }
            None => None,
        },
    };
    // A new card never closes the one on screen: the panel asks the Owner which to keep (plan 113
    // Section 6), and a refusal changes nothing.
    if let Some(finished) = edited {
        return Ok(Some(finished));
    }
    // Several entries in one message, or a correction or an answer to a row of an open list (plan 113
    // Section 5.3).
    if let Some(finished) = super::list::try_ask(run, conv, text)? {
        return Ok(Some(finished));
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
        if hear::says_edit(text) {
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
        // "akram ne qist 5000 di" names no garden: it is no garden card, and the open card stays.
        if !phase_c::fits_the_books(run, &request)? {
            if let Some(card) = live {
                run.d.runtime.put_card(card);
            }
            return Ok(None);
        }
        let action = action_of(request.intent);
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
        if finished.outcome == AskOutcome::NotFound && read_too_much(run, &request.words)? {
            run.d.runtime.take_pending(&conv.id);
            *for_model = true;
            return Ok(None);
        }
        return Ok(Some(finished));
    }
    let Some(mut card) = live else {
        return Ok(None);
    };
    let before = card.action;
    let outcome = answer_in_chat(run, &mut card, text)?;
    let Some(read) = outcome else {
        run.d.runtime.put_card(card);
        return Ok(None);
    };
    sync_action(run, &card, before);
    run.d.runtime.put_card(card.clone());
    Ok(Some(match read {
        Read::NotFound => not_found(card.action, Some(&card), run),
        _ => show(run, &card),
    }))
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

/// A chat message while a card is open: a correction (W17), or the answer to the first missing
/// box. `None` when it is neither (it goes on to the other paths and the card stays as it was).
fn answer_in_chat(
    run: &Run<'_>,
    card: &mut CardState,
    text: &str,
) -> Result<Option<Read>, ServiceError> {
    if let Some(correction) = hear::hear_correction(text) {
        return correct(run, card, correction);
    }
    // The shares of a new garden or trip are said in one line, longer than a short answer.
    if let Some(read) = phase_c::chat(run, card, text) {
        return Ok(Some(read));
    }
    if hear::reads_like_a_question(text) || text.split_whitespace().count() > MAX_ANSWER_WORDS {
        return Ok(None);
    }
    let Some(key) = card.missing().into_iter().next() else {
        return Ok(None);
    };
    match read_into(run, card, &key, text)? {
        Read::Unreadable => Ok(None),
        other => Ok(Some(other)),
    }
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
    // The account that a voucher waited for is saved: the voucher card comes back with it.
    let finished = match saved_account_for(&run, &id, input.action)? {
        Some((pending, account_id)) => resume_voucher(&run, &id, &pending, account_id)?,
        None => open_card(&run, &id, input.action, None, None)?,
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
    let before = card.action;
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
        d.runtime.put_card(card);
        let field = if chosen.is_some() { "choice" } else { "text" };
        let code = if chosen.is_some() {
            ErrorCode::ErrOutOfRange
        } else {
            ErrorCode::ErrFormatInvalid
        };
        return Err(reject_field(code, field));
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
    super::list::expire_conversation(ctx, runtime, conversation_id);
    for card in runtime.cards_of_conversation(conversation_id) {
        runtime.take_card(&card.draft_id);
        let _ = assistant_drafts::close(ctx, &card.draft_id, DraftOutcome::Expired.word());
    }
}
