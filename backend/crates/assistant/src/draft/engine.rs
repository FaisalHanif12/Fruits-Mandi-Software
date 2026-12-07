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

use super::hear::{self, AccountKind, Correction, ExpenseKind, Intent, OpeningSide, Request};
use super::keys::FieldKind;
use super::state::{CardState, PendingVoucher};
use super::{
    AssistantDraftAnswerInput, AssistantDraftCloseInput, AssistantDraftStartInput, DraftAction,
    DraftClosed, DraftOutcome, FieldSource,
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
enum Found {
    /// One record: its key (`a20`).
    One(String),
    /// Two to five records: the Owner is asked.
    Many(Vec<AnswerOption>),
    /// No record.
    Nothing,
}

/// What reading an answer into a box did.
enum Read {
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
fn amount_of(input: &str) -> Option<String> {
    let mut found = figures::question_numbers(input)
        .into_iter()
        .filter(|n| matches!(n.unit, NumberUnit::Plain | NumberUnit::Amount));
    let first = found.next()?;
    found.next().is_none().then(|| first.number.to_string())
}

fn title_case(input: &str) -> String {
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

fn has_urdu(input: &str) -> bool {
    input.chars().any(text::is_urdu_letter)
}

fn top_translit(run: &Run<'_>, input: &str, direction: Direction) -> Option<String> {
    translit::suggest_for(&run.snap, input, direction, Some(Kind::Name), None)
        .ok()?
        .into_iter()
        .map(|s| s.text)
        .find(|t| !t.trim().is_empty())
}

/// The two names of a new account from one typed name: the script typed decides which box it is,
/// and the other script is filled by the app (PRD FR-7.24), unless the Owner typed it himself.
fn set_name(run: &Run<'_>, card: &mut CardState, typed: &str) {
    let typed = typed.trim();
    if typed.is_empty() {
        return;
    }
    let (own, other, direction) = if has_urdu(typed) {
        ("name_ur", "name_en", Direction::ToEnglish)
    } else {
        ("name_en", "name_ur", Direction::ToUrdu)
    };
    let value = if own == "name_en" {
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
        let made = if other == "name_en" {
            title_case(&made)
        } else {
            made
        };
        card.set(other, &made, FieldSource::AppDefault);
    }
}

// ---- finding the records --------------------------------------------------------------------

fn answer_name(ur: &str, en: &str, code: Option<&str>) -> AnswerName {
    AnswerName {
        name_ur: ur.to_owned(),
        name_en: en.to_owned(),
        tag: None,
        code: code.map(str::to_owned),
    }
}

fn plain_option(key: String, name: AnswerName) -> AnswerOption {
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

fn found_of(mut options: Vec<AnswerOption>) -> Found {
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
fn find_account(run: &Run<'_>, words: &str) -> Result<Found, ServiceError> {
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
fn name_words(input: &str) -> Vec<String> {
    text::search_ur(&text::search_en(input))
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_owned)
        .collect()
}

/// The active partners as buttons.
fn partner_options(run: &Run<'_>) -> Vec<AnswerOption> {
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
fn find_partner(run: &Run<'_>, words: &str) -> Found {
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
    found_of(all.into_iter().filter(|o| hit(o, false)).collect())
}

/// An expense head by its name. Raw hits first; a word in English letters that finds nothing is
/// tried as its Urdu spelling, by the same word list as the typing help.
fn find_head(run: &Run<'_>, words: &str) -> Result<Found, ServiceError> {
    let query = words.trim();
    if query.is_empty() {
        return Ok(Found::Nothing);
    }
    let mut hits = search::search(&run.snap, run.d.actor, SearchScope::ExpenseHead, query, 20)?;
    if hits.is_empty() && query.chars().any(|c| c.is_ascii_alphabetic()) && !has_urdu(query) {
        let suggestions =
            translit::suggest(&run.snap, query, Direction::ToUrdu).unwrap_or_default();
        for suggestion in suggestions {
            let wanted = text::search_ur(&suggestion.text);
            let again = search::search(
                &run.snap,
                run.d.actor,
                SearchScope::ExpenseHead,
                &suggestion.text,
                20,
            )?;
            let again: Vec<_> = again
                .into_iter()
                .filter(|h| text::search_ur(&h.name_ur).contains(&wanted))
                .collect();
            if !again.is_empty() {
                hits = again;
                break;
            }
        }
    }
    // The name typed IS one head's name: the heads that only look like it stay out.
    let typed_en = text::search_en(query);
    let typed_ur = text::search_ur(query);
    let same: Vec<_> = hits
        .iter()
        .filter(|h| {
            text::search_en(&h.name_en) == typed_en || text::search_ur(&h.name_ur) == typed_ur
        })
        .cloned()
        .collect();
    if hits.len() > 1 && same.len() == 1 {
        hits = same;
    }
    let options = hits
        .into_iter()
        .map(|h| {
            plain_option(
                format!("h{}", h.id),
                answer_name(&h.name_ur, &h.name_en, Some(&h.code)),
            )
        })
        .collect();
    Ok(found_of(options))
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

fn put_found(card: &mut CardState, key: &str, found: Found, source: FieldSource) -> Read {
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
        _ => None,
    }
}

fn is_expense(action: DraftAction) -> bool {
    matches!(
        action,
        DraftAction::ShopExpense | DraftAction::PersonalExpense | DraftAction::PersonalReturn
    )
}

/// The Owner chose a fixed word of a choice box (a button, or words that say it).
fn apply_choice(run: &Run<'_>, card: &mut CardState, key: &str, value: &str) -> bool {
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
    card.set(key, value, FieldSource::Card);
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
        _ => return false,
    };
    let mut chars = key.chars();
    chars.next() == Some(prefix) && !chars.as_str().is_empty() && chars.all(|c| c.is_ascii_digit())
}

/// Reads typed words into a box (rule W7, W8). The number in the same words ("bijli 3000") fills
/// the amount when the box is a record and the amount is still empty.
fn read_into(
    run: &Run<'_>,
    card: &mut CardState,
    key: &str,
    typed: &str,
) -> Result<Read, ServiceError> {
    let Some(spec) = card.spec(key) else {
        return Ok(Read::Unreadable);
    };
    let typed = typed.trim();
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
        FieldKind::Money => Ok(match amount_of(typed) {
            Some(amount) => {
                card.set(key, &amount, FieldSource::Question);
                Read::Filled
            }
            None => Read::Unreadable,
        }),
        FieldKind::Account | FieldKind::Partner | FieldKind::ExpenseHead | FieldKind::Staff => {
            let words = hear::strip_numbers(typed);
            if words.is_empty() {
                return Ok(Read::Unreadable);
            }
            if card.has("amount")
                && card.text("amount").is_empty()
                && let Some(amount) = amount_of(typed)
            {
                card.set("amount", &amount, FieldSource::Question);
            }
            let found = match spec.kind {
                FieldKind::Account => find_account(run, &words)?,
                FieldKind::Partner => find_partner(run, &words),
                FieldKind::ExpenseHead => find_head(run, &words)?,
                _ => find_collector(run, &words)?,
            };
            Ok(put_found(card, key, found, FieldSource::Question))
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
        FieldKind::City | FieldKind::Adda | FieldKind::Marka => Ok(Read::Unreadable),
    }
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
            FieldKind::Account => value
                .get(1..)
                .and_then(|id| id.parse::<i64>().ok())
                .is_some_and(|id| accounts::get(&run.snap, id).is_ok()),
            FieldKind::Partner => partner_button,
            _ => true,
        };
    if !(offered || partner_button || by_picker) {
        return Ok(false);
    }
    card.set(key, value, FieldSource::Card);
    card.offered = None;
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
    let input = WarningsInput {
        action: card.action.word().to_owned(),
        date: date_for_checks(card, &run.today_iso),
        account_id: id_of(card, "party"),
        expense_head_id: id_of(card, "head"),
        partner_id: id_of(card, "partner"),
        exclude_voucher_id: None,
        amount: optional(card.text("amount")),
        name_ur: optional(card.text("name_ur")),
        name_en: optional(card.text("name_en")),
        phone: optional(card.text("phone1")),
        tag: optional(card.text("tag")),
    };
    assistant_checks::warnings(&run.snap, &input).unwrap_or_default()
}

/// The reply that shows the card.
fn show(run: &Run<'_>, card: &CardState) -> Finished {
    let partners = partner_options(run);
    let mut finished = Finished::plain(AskOutcome::Draft);
    finished.draft = Some(card.to_card(warnings_of(run, card), &partners));
    finished.finish_reason = Some("local".to_owned());
    finished
}

/// "یہ نام کھاتوں میں نہیں" with no card: nothing is drafted on a name that is not there (W9, E104).
fn not_found(card: Option<&CardState>, run: &Run<'_>) -> Finished {
    let mut finished = Finished::plain(AskOutcome::NotFound);
    finished.asked_role = Some(crate::ask::AskedRole::Any);
    finished.entry_route = Some(crate::answer::EntryRoute {
        screen: crate::answer::EntryScreen::Account,
        party: None,
    });
    finished.draft = card.map(|c| c.to_card(warnings_of(run, c), &partner_options(run)));
    finished.finish_reason = Some("local".to_owned());
    finished
}

fn fresh_id(run: &Run<'_>) -> String {
    run.d.runtime.new_draft_id(run.d.ctx)
}

/// Opens the draft row and keeps the card. A card that cannot get its row is not kept.
fn register(run: &Run<'_>, card: CardState) -> Result<CardState, ServiceError> {
    assistant_drafts::open(
        run.d.ctx,
        &assistant_drafts::OpenDraft {
            draft_id: &card.draft_id,
            conversation_id: &card.conversation_id,
            action: card.action.word(),
            mode: "new",
            entity: None,
            entity_id: None,
        },
    )?;
    run.d.runtime.put_card(card.clone());
    Ok(card)
}

/// Ends a draft that was left or timed out.
fn end(run: &Run<'_>, draft_id: &str, outcome: DraftOutcome) {
    run.d.runtime.take_card(draft_id);
    // A draft that already ended (saved, or closed by the panel) stays as it is.
    let _ = assistant_drafts::close(run.d.ctx, draft_id, outcome.word());
}

/// The conversation's open card, or `None`. A card untouched for 30 minutes is ended as expired
/// (state S14).
fn live_card(run: &Run<'_>, conversation_id: &str) -> Option<CardState> {
    let card = run.d.runtime.card_of_conversation(conversation_id)?;
    if card.is_stale() {
        end(run, &card.draft_id, DraftOutcome::Expired);
        return None;
    }
    // The row is the truth: a draft that ended by a logout, a lock, a save or a close is no card.
    let open = assistant_drafts::get(run.d.ctx, &card.draft_id)
        .ok()
        .flatten()
        .is_some_and(|row| row.outcome == "open");
    if !open {
        run.d.runtime.take_card(&card.draft_id);
        return None;
    }
    Some(card)
}

/// Keeps the action of the row in step with the card after a `kind` answer.
fn sync_action(run: &Run<'_>, card: &CardState, before: DraftAction) {
    if card.action != before {
        let _ = assistant_drafts::set_action(run.d.ctx, &card.draft_id, card.action.word());
    }
}

// ---- a new request ---------------------------------------------------------------------------

fn action_of(intent: Intent) -> DraftAction {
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
    }
}

/// Fills a new card from the words of the request. Gives the name when a voucher's party is not in
/// the books: nothing is drafted for him (W9), but the rest of what the Owner said is read, so it can
/// be kept for the new account (PRD FR-7.94). A head, partner or name that is not found leaves its
/// box empty for the card to ask.
fn fill_request(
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
                    put_found(card, "head", found, FieldSource::Question);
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
    Ok(unknown)
}

/// What the Owner said in his own words, except the party: kept while his new account is made.
fn kept_fields(card: &CardState) -> Vec<(String, String, FieldSource)> {
    card.fields
        .iter()
        .filter(|f| f.source == FieldSource::Question && !f.text.is_empty() && f.key != "party")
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
    let mut card = CardState::new(
        &fresh_id(run),
        conversation_id,
        action,
        &run.today_iso,
        None,
    );
    let unknown = match request {
        Some(request) => fill_request(run, &mut card, request)?,
        None => None,
    };
    if let Some(party_text) = unknown {
        // Nothing is drafted for a name that is not there. What else the Owner said (the amount) is
        // kept in memory, so the voucher can come back once the account is made (PRD FR-7.94).
        run.d.runtime.put_pending(
            conversation_id,
            PendingVoucher {
                action,
                fields: kept_fields(&card),
                party_text,
                account_draft: None,
                touched: Instant::now(),
            },
        );
        return Ok(not_found(None, run));
    }
    // A new account opened with no name of its own after such a voucher starts from that name and
    // remembers which voucher comes back. Any other new card ends the wait.
    let waiting = if action == DraftAction::Account && request.is_none_or(|r| r.words.is_empty()) {
        run.d
            .runtime
            .pending_of(conversation_id)
            .filter(|p| p.account_draft.is_none())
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
    card.set("party", &format!("a{account_id}"), FieldSource::Card);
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
pub(crate) fn try_ask(
    run: &Run<'_>,
    conv: &Conversation,
    text: &str,
) -> Result<Option<Finished>, ServiceError> {
    let live = live_card(run, &conv.id);
    if let Some(request) = hear::hear(text) {
        // A new request replaces the card that is open: it is left, nothing is saved (Phase A).
        if let Some(old) = &live {
            end(run, &old.draft_id, DraftOutcome::Left);
        }
        let action = action_of(request.intent);
        return open_card(run, &conv.id, action, Some(&request), Some(text)).map(Some);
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
        Read::NotFound => not_found(Some(&card), run),
        _ => show(run, &card),
    }))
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
    let records: Vec<&str> = ["party", "partner", "head"]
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
                return Ok(match amount_of(&joined) {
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

fn conversation_of(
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
    if let Some(old) = live_card(&run, &id) {
        end(&run, &old.draft_id, DraftOutcome::Left);
    }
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
    let request = typed.and_then(hear::hear);
    if let Some(old) = live_card(run, &conv.id) {
        end(run, &old.draft_id, DraftOutcome::Left);
    }
    let finished = open_card(run, &conv.id, action, request.as_ref(), typed)?;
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
        Read::NotFound => not_found(Some(&card), &run),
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
    if let Some(card) = runtime.card_of_conversation(conversation_id) {
        runtime.take_card(&card.draft_id);
        let _ = assistant_drafts::close(ctx, &card.draft_id, DraftOutcome::Expired.word());
    }
}
