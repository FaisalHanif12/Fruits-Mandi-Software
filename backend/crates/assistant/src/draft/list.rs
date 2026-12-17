//! The list card (PRD FR-7.101, plan 113 Section 5.3): one message with several entries makes one card
//! with a row for each, up to [`MAX_LIST_ROWS`]. Every row is a card of its own, with its own draft id,
//! its own checks and its own save, so one row saved can never save another (rules W10, W13).
//!
//! What the list adds:
//!
//! - **Opening.** The app's own reader splits "aaj ki wasooliyan: akram 5000, arshad 3000" at the commas
//!   and reads each part as a message of its own; a part with no kind word takes the kind of the header.
//!   The model's `prepare_entry` gives its rows in one call. A message that cannot be split cleanly
//!   drafts nothing and gives the lines it could not read (`unread`).
//! - **A row with a problem** shows it on that row only: a name two records have asks "کون سا؟", a name
//!   no record has is `not_found`, a missing box asks. The other rows wait; nothing is asked twice.
//! - **Corrections by chat** name the row: "teesri wali 3500", "arshad wali 3500", "arshad ki jagah
//!   arshad K". A correction that names no single row changes nothing.
//! - **Totals** (count, money in, money out, cash after) come from `services::assistant_list`; this file
//!   adds no money.
//! - **The save is the screen's.** The screen runs its own preview and its own save command for each
//!   row, in order, with that row's draft in `origin`, and stops at the first refusal; then it asks for
//!   the list again (`assistant_list_refresh`). A saved row shows as `saved`.
//!
//! Example (E2E-82): "aaj ki wasooliyan: akram 1000, arshad 2000, faraz 500" gives three rows: akram and
//! arshad `ready`, faraz `not_found`; totals count 2, in 3,000, cash after 61,484.

use std::collections::BTreeSet;
use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};
use std::time::Instant;

use mandi_services::assistant_list::{self, RowMoney};
use mandi_services::core::error::{ErrorCode, ErrorValue, FieldError};
use mandi_services::core::masters::{MasterKind, MasterRow};
use mandi_services::domain::figures::NumberUnit;
use mandi_services::{ServiceError, accounts, assistant_drafts, masters};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::engine;
use super::hear::{self, Correction, Intent, Request};
use super::state::{CardState, TwoWay};
use super::{
    AssistantDraftAnswerInput, DraftAction, DraftCard, DraftChoice, DraftOutcome, DraftQuestion,
    FieldSource,
};
use crate::answer::AnswerName;
use crate::ask::{AskOutcome, AskReply};
use crate::conversation::{Conversation, Turn};
use crate::limits::MAX_LIST_ROWS;
use crate::run::{Deps, Finished, Run, Source};
use crate::runtime::Runtime;

/// The entries a list may hold: the vouchers with a party, a head, a partner, a person or a khata and
/// an amount (plan 113 Section 5.3). Not سرمایہ (its code comes first), not a جنرل, پھل, a record of the
/// انڈکس, a garden or a trip.
pub const ROW_ACTIONS: [DraftAction; 12] = [
    DraftAction::Receipt,
    DraftAction::Payment,
    DraftAction::Advance,
    DraftAction::ShopExpense,
    DraftAction::PersonalExpense,
    DraftAction::PersonalReturn,
    DraftAction::PayableKhataPayment,
    DraftAction::MoneyLent,
    DraftAction::MoneyLentReturn,
    DraftAction::KhataOut,
    DraftAction::KhataIn,
    // A row whose type neither his words nor the books say asks for it (plan 114 18.1).
    DraftAction::Entry,
];

pub(super) fn is_row_action(action: DraftAction) -> bool {
    ROW_ACTIONS.contains(&action)
}

// ---- what the panel gets ---------------------------------------------------------------------

/// Where a row stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ListRowState {
    /// Every compulsory box is filled: the screen can run its preview and save.
    Ready,
    /// A box is missing, or a name needs "کون سا؟"; `card.question` says which.
    Asks,
    /// The name of the party is in no account: nothing is drafted on it (rule W9).
    NotFound,
    /// The screen saved it.
    Saved,
}

/// The entry a saved row made.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct ListSaved {
    /// The audit word of the record (`voucher` ...).
    pub entity: String,
    /// Its id in its own table.
    #[ts(type = "number")]
    pub id: i64,
}

/// One row of a list card.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct DraftListRow {
    /// Its place in the order written, from 1. It never changes while the list is open.
    pub number: u32,
    /// The row's own card: draft id, boxes, what is missing, the question, the books' warnings.
    pub card: DraftCard,
    /// The party, head, partner, person or khata the row is about, with its code. Null until chosen.
    pub name: Option<AnswerName>,
    /// The amount in paisa (always whole rupees), if the box holds one the screen can read.
    #[ts(type = "Paisa | null")]
    pub amount: Option<i64>,
    /// Where the row stands.
    pub state: ListRowState,
    /// For a `not_found` row: the words that matched no account.
    pub unknown_name: Option<String>,
    /// For a `saved` row: what it made.
    pub saved: Option<ListSaved>,
}

/// What the rows still to save come to. They are the rows that are `ready`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
pub struct DraftListTotals {
    /// How many rows are counted.
    pub count: u32,
    /// What comes into روکڑ, in paisa.
    #[ts(type = "Paisa")]
    pub money_in: i64,
    /// What leaves روکڑ, in paisa.
    #[ts(type = "Paisa")]
    pub money_out: i64,
    /// Cash in hand after every counted row, in paisa.
    #[ts(type = "Paisa")]
    pub cash_after: i64,
}

/// The list card: the answer kind `draft` with `list` filled and `draft` null.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct DraftList {
    /// The id of the list. A reply to a correction or an answer names the same one.
    pub list_id: String,
    /// The rows in the order written. Empty when nothing was drafted (`unread` or `too_many`).
    pub rows: Vec<DraftListRow>,
    /// The totals of the rows that are `ready`.
    pub totals: DraftListTotals,
    /// Lines of the message that could not be read. Nothing is drafted until the Owner makes them
    /// clear (PRD FR-7.101).
    pub unread: Vec<String>,
    /// More than 50 entries were asked: the first 50 are drafted and the rest is not. The panel
    /// says so ("send the rest in the next message", plan 114 L5).
    pub too_many: bool,
}

/// The list again (`assistant_list_refresh`): after the screen saved rows, or removed one.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, TS)]
pub struct AssistantListRefreshInput {
    /// The conversation of the panel.
    pub conversation_id: String,
    /// The list.
    pub list_id: String,
}

// ---- what the app keeps ----------------------------------------------------------------------

/// A row in memory. Its card is `None` only while a typed answer is being read.
#[derive(Debug, Clone)]
pub struct RowState {
    /// Its place in the order written, from 1. It never changes while the list is open.
    pub number: u32,
    /// The draft of the row.
    pub draft_id: String,
    /// The card.
    pub card: Option<CardState>,
    /// The words that matched no account, for a `not_found` row.
    pub unknown: Option<String>,
}

/// An open list in memory. The database keeps only the draft rows (rule W13: no amount is stored).
#[derive(Debug, Clone)]
pub struct ListState {
    /// The id of the list.
    pub list_id: String,
    /// The conversation it belongs to.
    pub conversation_id: String,
    /// When it was opened: the oldest list of a conversation is the one on screen.
    pub opened: Instant,
    /// The rows in the order written.
    pub rows: Vec<RowState>,
    /// More than 50 entries were asked and only the first 50 were drafted.
    pub too_many: bool,
    /// The parts of the message the app could not read: shown beside the rows (plan 114 L6).
    pub unread: Vec<String>,
    /// A typed answer two lines could take, while the app asks which (plan 114 L8).
    pub which_line: Option<WhichLine>,
}

/// An answer that waits for its line: nothing is filled until he says which.
#[derive(Debug, Clone)]
pub struct WhichLine {
    /// His words.
    text: String,
    /// The lines that could take them: the line's number and the box it asks.
    lines: Vec<(u32, String)>,
}

/// The key of the question "which line?" (no box of a card).
const LINE_KEY: &str = "line";

/// The lists in memory, by list id. The runtime holds one (`Runtime::lists`).
#[derive(Debug, Default)]
pub struct Lists(Mutex<HashMap<String, ListState>>);

impl Lists {
    fn all(&self) -> std::sync::MutexGuard<'_, HashMap<String, ListState>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Runtime {
    fn put_list(&self, list: ListState) {
        self.lists.all().insert(list.list_id.clone(), list);
    }

    fn take_list(&self, list_id: &str) -> Option<ListState> {
        self.lists.all().remove(list_id)
    }

    /// The open lists of a conversation, the oldest first.
    fn lists_of(&self, conversation_id: &str) -> Vec<ListState> {
        let mut lists: Vec<ListState> = self
            .lists
            .all()
            .values()
            .filter(|list| list.conversation_id == conversation_id)
            .cloned()
            .collect();
        lists.sort_by_key(|list| list.opened);
        lists
    }

    /// The list that holds a draft, if any.
    pub(super) fn list_with(&self, conversation_id: &str, draft_id: &str) -> Option<ListState> {
        self.lists_of(conversation_id)
            .into_iter()
            .find(|list| list.rows.iter().any(|row| row.draft_id == draft_id))
    }
}

/// Ends every open list of a conversation: the panel started a new question, or the Owner logged out
/// or the app locked (state S14). Their draft rows end as expired.
pub fn expire_conversation(
    ctx: &mandi_services::Context,
    runtime: &Runtime,
    conversation_id: &str,
) {
    for list in runtime.lists_of(conversation_id) {
        runtime.take_list(&list.list_id);
        for row in &list.rows {
            runtime.take_card(&row.draft_id);
            let _ = assistant_drafts::close(ctx, &row.draft_id, DraftOutcome::Expired.word());
        }
    }
}

// ---- the names and the amounts of a row ------------------------------------------------------

/// The box of a row's action that holds the party, head, partner, person or khata.
pub(super) fn named_box(action: DraftAction) -> &'static str {
    match action {
        DraftAction::ShopExpense => "head",
        DraftAction::PersonalExpense | DraftAction::PersonalReturn => "partner",
        DraftAction::PayableKhataPayment | DraftAction::KhataOut | DraftAction::KhataIn => "khata",
        DraftAction::MoneyLent | DraftAction::MoneyLentReturn => "person",
        _ => "party",
    }
}

/// The name of the record in the row's named box.
pub(super) fn name_of(run: &Run<'_>, card: &CardState) -> Option<AnswerName> {
    let text = card.text(named_box(card.action));
    let id: i64 = text.get(1..)?.parse().ok()?;
    match text.get(..1)? {
        "a" => {
            let account = accounts::get(&run.snap, id).ok()?;
            Some(engine::answer_name(
                &account.name_ur,
                &account.name_en,
                Some(&account.code),
            ))
        }
        "s" => engine::partner_options(run)
            .into_iter()
            .find(|option| option.key == text)
            .map(|option| option.name),
        "h" => masters::list(&run.snap, MasterKind::ExpenseHead, false)
            .ok()?
            .into_iter()
            .find_map(|row| match row {
                MasterRow::ExpenseHead(head) if head.id == id => {
                    Some(engine::answer_name(&head.name_ur, &head.name_en, None))
                }
                _ => None,
            }),
        _ => None,
    }
}

// ---- the list as the panel sees it -----------------------------------------------------------

/// Drops the rows that ended (left, expired, or too old) and gives the list as the panel sees it.
fn shown(run: &Run<'_>, list: &mut ListState) -> Result<DraftList, ServiceError> {
    let mut rows = Vec::new();
    let mut kept = Vec::new();
    let mut count_rows = Vec::new();
    // The lines not saved yet: their kind, party and amount, to warn of a line said twice (L4).
    let mut said: Vec<(DraftAction, String, i64, u32)> = Vec::new();
    for state in &list.rows {
        let draft = assistant_drafts::get(run.d.ctx, &state.draft_id)?;
        let saved = draft.as_ref().is_some_and(|row| row.outcome == "saved");
        let open = draft.as_ref().is_some_and(|row| row.outcome == "open");
        let Some(card) = &state.card else {
            continue;
        };
        if !(saved || open) {
            continue;
        }
        if open && card.is_stale() {
            engine::end(run, &state.draft_id, DraftOutcome::Expired);
            continue;
        }
        let number = state.number;
        let mut shown = engine::shown_card(run, card);
        // A line of the same kind, party and amount as an earlier one of this list is warned: it may
        // be one entry said twice. A saved line has the "already today" warning of the books.
        let party = card.text(named_box(card.action));
        if let (false, false, Some(amount)) = (
            saved,
            party.is_empty(),
            assistant_list::amount_of(card.text("amount")),
        ) {
            let paisa = amount.as_paisa();
            if let Some((.., row)) = said.iter().find(|(action, who, sum, _)| {
                *action == card.action && who == party && *sum == paisa
            }) {
                shown.warnings.get_or_insert_with(Vec::new).push(
                    FieldError::new(ErrorCode::ErrSameEntryInList, "amount")
                        .with("row", ErrorValue::Number(i64::from(*row))),
                );
            }
            said.push((card.action, party.to_owned(), paisa, number));
        }
        let row_state = if saved {
            ListRowState::Saved
        } else if state.unknown.is_some() || card.not_found.is_some() {
            ListRowState::NotFound
        } else if shown.missing.is_empty() {
            ListRowState::Ready
        } else {
            ListRowState::Asks
        };
        if row_state == ListRowState::Ready {
            count_rows.push((
                card.action,
                card.text("amount").to_owned(),
                card.text("mode").to_owned(),
            ));
        }
        rows.push(DraftListRow {
            number,
            card: shown,
            name: name_of(run, card),
            amount: assistant_list::amount_of(card.text("amount")).map(|a| a.as_paisa()),
            state: row_state,
            unknown_name: state.unknown.clone().filter(|_| !saved),
            saved: draft.filter(|_| saved).and_then(|row| {
                Some(ListSaved {
                    entity: row.entity?,
                    id: row.entity_id?,
                })
            }),
        });
        kept.push(state.clone());
    }
    list.rows = kept;
    ask_which_line(list, &mut rows);
    let money: Vec<RowMoney<'_>> = count_rows
        .iter()
        .map(|(action, amount, mode)| RowMoney {
            action: action.word(),
            amount,
            mode: (!mode.is_empty()).then_some(mode.as_str()),
        })
        .collect();
    let totals = assistant_list::totals(run.d.ctx, &money)?;
    Ok(DraftList {
        list_id: list.list_id.clone(),
        rows,
        totals: DraftListTotals {
            count: totals.count,
            money_in: totals.money_in.as_paisa(),
            money_out: totals.money_out.as_paisa(),
            cash_after: totals.cash_after.as_paisa(),
        },
        unread: list.unread.clone(),
        too_many: list.too_many,
    })
}

/// Puts "which line?" on the first of the lines that wait for it, with a button for each (its
/// number and name). The question goes once one of them no longer asks that box.
fn ask_which_line(list: &mut ListState, rows: &mut [DraftListRow]) {
    let Some(pending) = &list.which_line else {
        return;
    };
    let asking: Vec<&DraftListRow> = pending
        .lines
        .iter()
        .filter_map(|(number, key)| {
            rows.iter().find(|row| {
                row.number == *number
                    && row.state != ListRowState::Saved
                    && row.card.missing.first() == Some(key)
            })
        })
        .collect();
    if asking.len() < pending.lines.len() {
        list.which_line = None;
        return;
    }
    let question = DraftQuestion {
        key: LINE_KEY.to_owned(),
        ask: "assistant-ask-which-line".to_owned(),
        typed: Some(pending.text.clone()),
        choices: asking
            .iter()
            .map(|row| DraftChoice {
                value: row.number.to_string(),
                option: row
                    .name
                    .clone()
                    .map(|name| engine::plain_option(row.number.to_string(), name)),
                entry: None,
            })
            .collect(),
    };
    let Some(first) = pending.lines.first().map(|(number, _)| *number) else {
        return;
    };
    if let Some(row) = rows.iter_mut().find(|row| row.number == first) {
        row.card.question = Some(question.clone());
        row.card.questions = vec![question];
    }
}

/// Gives the waiting words to the line he named. `None` when that line is none of those that wait.
fn give_to_line(
    run: &Run<'_>,
    list: &mut ListState,
    pending: &WhichLine,
    number: u32,
) -> Result<Option<Finished>, ServiceError> {
    let Some((_, key)) = pending.lines.iter().find(|(line, _)| *line == number) else {
        return Ok(None);
    };
    let Some(row) = list.rows.iter_mut().find(|row| row.number == number) else {
        return Ok(None);
    };
    let open = assistant_drafts::get(run.d.ctx, &row.draft_id)?
        .is_some_and(|draft| draft.outcome == "open");
    let asks = |card: &CardState| open && card.missing().first() == Some(key);
    let Some(mut card) = row.card.take_if(|card| asks(card)) else {
        return Ok(None);
    };
    let read = engine::read_into(run, &mut card, key, &pending.text);
    row.card = Some(card);
    if matches!(read?, engine::Read::Filled | engine::Read::Asked) {
        row.unknown = None;
    }
    let finished = reply_of(shown(run, list)?);
    run.d.runtime.put_list(list.clone());
    Ok(Some(finished))
}

/// The button of "which line?" was pressed.
fn answer_line(
    d: &Deps<'_>,
    mut list: ListState,
    input: &AssistantDraftAnswerInput,
) -> Result<AskReply, ServiceError> {
    let run = Run::new(d)?;
    let number = input
        .choice
        .as_deref()
        .and_then(|choice| choice.parse::<u32>().ok());
    let finished = match (list.which_line.take(), number) {
        (Some(pending), Some(number)) => give_to_line(&run, &mut list, &pending, number)?,
        _ => None,
    };
    let Some(finished) = finished else {
        return Err(ServiceError::reject_field(
            ErrorCode::ErrOutOfRange,
            "choice",
        ));
    };
    let (_, conv) = engine::conversation_of(d, Some(&input.conversation_id))?;
    let turn = Turn {
        question: format!("card:{LINE_KEY}"),
        ..Turn::default()
    };
    run.conclude(conv, turn, finished, Source::Continue, None)
}

/// A reply that carries a list.
fn reply_of(list: DraftList) -> Finished {
    let mut finished = Finished::plain(AskOutcome::Draft);
    finished.list = Some(list);
    finished.finish_reason = Some("local".to_owned());
    finished
}

/// The list on screen of a conversation: its oldest open list.
fn on_screen(run: &Run<'_>, conversation_id: &str) -> Option<ListState> {
    run.d.runtime.lists_of(conversation_id).into_iter().next()
}

/// True when a list is open in the conversation.
pub(crate) fn is_open(run: &Run<'_>, conversation_id: &str) -> bool {
    on_screen(run, conversation_id).is_some()
}

/// A list holds the one on screen and at most one that waits (plan 113 Section 6): a newer list takes
/// the place of the one that waited. `keep` is the list of the reply being sent.
fn keep_one_waiting(run: &Run<'_>, conversation_id: &str, keep: &str) {
    let lists = run.d.runtime.lists_of(conversation_id);
    for list in lists.iter().skip(1).filter(|list| list.list_id != keep) {
        run.d.runtime.take_list(&list.list_id);
        for row in &list.rows {
            engine::end(run, &row.draft_id, DraftOutcome::Left);
        }
    }
}

/// One new row, ready to be kept: its card and the name that matched no account, if any.
pub(super) type Built = (CardState, Option<String>);

/// The words of a name, to find the part of a message that names a party.
fn name_words_of(name: &AnswerName) -> Vec<String> {
    engine::name_words(&name.name_ur)
        .into_iter()
        .chain(engine::name_words(&name.name_en))
        .collect()
}

/// The lines of a message: its parts, after the header of a list ("aaj ki 3 wasooliyan:").
pub(super) fn lines_of(question: &str) -> Vec<String> {
    match question.split_once(':') {
        Some((_, body)) if parts_of(body).len() > 1 => parts_of(body),
        _ => parts_of(question),
    }
}

/// The amounts of money a line says: no phone, code or day, no count of days, and no "5-6" or
/// "1/2", which is never an amount.
fn amounts_of(line: &str) -> Vec<i64> {
    let digits = |s: &str| !s.is_empty() && s.chars().all(char::is_numeric);
    let words: Vec<&str> = line
        .split_whitespace()
        .filter(|word| {
            !word
                .trim_end_matches(['.', ',', '۔', '،'])
                .split_once(['-', '/'])
                .is_some_and(|(a, b)| digits(a) && digits(b))
        })
        .collect();
    // "3000 nahi 4000": the number taken back is no amount of the line (G4).
    let cleaned = hear::money_words(&words.join(" "));
    let back = hear::taken_back(&cleaned);
    mandi_services::figures::question_numbers(&cleaned)
        .into_iter()
        .enumerate()
        .filter(|(at, _)| !back.contains(at))
        .map(|(_, n)| n)
        .filter(|n| matches!(n.unit, NumberUnit::Plain | NumberUnit::Amount))
        .map(|n| n.number)
        .collect()
}

/// How many lines of the message say an amount of money.
pub(super) fn lines_with_amounts(question: &str) -> usize {
    lines_of(question)
        .iter()
        .filter(|line| !amounts_of(line).is_empty())
        .count()
}

/// The words that name a row's party: those of its record with its code, and those the Owner typed
/// for it ("arshd" for ارشد, or a name not in the books).
struct Named {
    record: Vec<String>,
    code: Option<String>,
    typed: Vec<String>,
}

fn named_by(run: &Run<'_>, card: &CardState) -> Named {
    let record = name_of(run, card);
    let typed = card
        .not_found
        .as_ref()
        .map(|(_, words)| words.as_str())
        .or(card.party_words.as_deref())
        .map(engine::name_words)
        .unwrap_or_default();
    Named {
        code: record.as_ref().and_then(|name| name.code.clone()),
        record: record.map(|name| name_words_of(&name)).unwrap_or_default(),
        typed: typed
            .into_iter()
            .filter(|word| !hear::says_nothing(word))
            .collect(),
    }
}

/// True when one of the words of `text` is one of `own`, or the start of one.
fn says_a_name(text: &str, own: &[String], code: Option<&str>) -> bool {
    engine::name_words(text).iter().any(|w| {
        own.iter()
            .any(|o| o == w || (w.chars().count() >= 3 && o.starts_with(w.as_str())))
            || code == Some(w.as_str())
    })
}

/// The lines that name the row's party: by its record, else by the words typed for it.
fn naming_lines(named: &Named, lines: &[String]) -> Vec<usize> {
    let by = |own: &[String], code: Option<&str>| -> Vec<usize> {
        lines
            .iter()
            .enumerate()
            .filter(|(_, line)| says_a_name(line, own, code))
            .map(|(at, _)| at)
            .collect()
    };
    let found = by(&named.record, named.code.as_deref());
    if found.is_empty() {
        by(&named.typed, None)
    } else {
        found
    }
}

/// A message with no comma or "aur" between its entries ("akram se 5000 arshad se 3000"), cut
/// before each row's name. Only the order "a name, then its one amount" is taken: any other gives
/// `None`.
fn cut_at_names(named: &[Named], question: &str) -> Option<Vec<String>> {
    let mut cuts: Vec<Vec<&str>> = vec![Vec::new()];
    let mut was_name = false;
    for word in question.split_whitespace() {
        let is_name = named.iter().any(|n| {
            says_a_name(word, &n.record, n.code.as_deref()) || says_a_name(word, &n.typed, None)
        });
        if is_name && !was_name {
            cuts.push(Vec::new());
        }
        cuts.last_mut()?.push(word);
        was_name = is_name;
    }
    let lines: Vec<String> = cuts.iter().map(|words| words.join(" ")).collect();
    let (before, after) = lines.split_first()?;
    (amounts_of(before).is_empty()
        && after.len() > 1
        && after.iter().all(|line| amounts_of(line).len() == 1))
    .then(|| after.to_vec())
}

/// For the model's rows. A row is paired with the line that names its party, and a line with one row
/// at most. A row keeps its amount only when it is the one amount of that line, or the line says the
/// button the row used; else it asks (rule W7). Returns the lines with an amount that no row was
/// paired with: they are given back, never dropped (plan 114 L6). A message of one line is not
/// checked here.
fn agree_with_parts(run: &Run<'_>, question: &str, built: &mut [Built]) -> Vec<String> {
    // "haroon mani aur noman se 5000 5000 5000": one amount for each row, all the same, so whose it
    // is changes nothing.
    let amounts = amounts_of(question);
    let alike = built.len() > 1
        && amounts.len() == built.len()
        && amounts.windows(2).all(|w| w.first() == w.get(1));
    let alike = alike
        && built.iter().all(|(card, _)| {
            assistant_list::amount_of(card.text("amount")).map(|a| a.rupees())
                == amounts.first().copied()
        });
    let named: Vec<Named> = built.iter().map(|(card, _)| named_by(run, card)).collect();
    let mut lines = lines_of(question);
    if lines.len() < 2 {
        if built.len() < 2 {
            return Vec::new();
        }
        // Several rows of one line: whose number is whose must be plain, or every row asks.
        if let Some(cut) = cut_at_names(&named, question) {
            lines = cut;
        } else if let Some(parts) = parts_with_one_amount(question, built.len()) {
            // "haroon se 3000 wasooli aur eshan ko 6000 adaigi aur bijle bill 700": a joiner word
            // between the parts, one amount in each, as many parts as rows (batch 3, BK-M05).
            lines = parts;
        } else {
            if !alike {
                for (card, _) in built
                    .iter_mut()
                    .filter(|(card, _)| !card.text("amount").is_empty())
                {
                    card.set("amount", "", FieldSource::Card);
                }
            }
            return Vec::new();
        }
    }
    let naming: Vec<Vec<usize>> = named
        .iter()
        .map(|named| naming_lines(named, &lines))
        .collect();
    let mut taken = BTreeSet::new();
    // A row that one line names takes it first, before a party named twice.
    let own: Vec<Option<usize>> = naming
        .iter()
        .map(|named| match named.as_slice() {
            [only] if taken.insert(*only) => Some(*only),
            _ => None,
        })
        .collect();
    for (((card, _), named), own) in built.iter_mut().zip(&naming).zip(own) {
        let amount = card.text("amount").to_owned();
        let said = assistant_list::amount_of(&amount).map(|a| a.rupees());
        let by_button = card
            .fields
            .iter()
            .any(|f| f.key == "amount" && f.source == FieldSource::Button);
        // A party two lines name: his row stands for one of them, the one with his number if any.
        let line_at = own.or_else(|| {
            let free = |at: &&usize| !taken.contains(*at);
            let with_it = named.iter().filter(free).find(|at| {
                lines
                    .get(**at)
                    .is_some_and(|line| said.is_some_and(|n| amounts_of(line).contains(&n)))
            });
            let pick = with_it.or_else(|| named.iter().find(free)).copied();
            // A row whose name is in no line (a name the books do not hold, or a misspelling): the
            // one free line that holds exactly his amount is his.
            let pick = pick.or_else(|| {
                let mut same = (0..lines.len()).filter(|at| {
                    !taken.contains(at)
                        && lines.get(*at).is_some_and(|line| {
                            matches!(amounts_of(line).as_slice(), [one] if Some(*one) == said)
                        })
                });
                match (said, same.next(), same.next()) {
                    (Some(_), Some(only), None) => Some(only),
                    _ => None,
                }
            });
            if let Some(at) = pick {
                taken.insert(at);
            }
            pick
        });
        let line = line_at.and_then(|at| lines.get(at));
        let fits = line.is_some_and(|line| {
            if by_button {
                hear::button_of(line).is_some()
            } else {
                // "akram 12 peti 5000": which number is the money is his to say. A line that speaks of
                // the whole balance in no sure form ("akram pura baqaya minus 500") gives no amount.
                !(hear::speaks_of_the_whole(line) && hear::button_of(line).is_none())
                    && matches!(amounts_of(line).as_slice(), [one] if Some(*one) == said)
            }
        });
        if !amount.is_empty() && !fits && !alike {
            card.set("amount", "", FieldSource::Card);
        }
    }
    lines
        .into_iter()
        .enumerate()
        .filter(|(at, line)| !taken.contains(at) && !amounts_of(line).is_empty())
        .map(|(_, line)| line)
        .collect()
}

/// The message cut at the joiner words ("aur", "اور", "and"), when it has as many parts as there are
/// rows and each part holds exactly one amount.
fn parts_with_one_amount(question: &str, rows: usize) -> Option<Vec<String>> {
    let mut parts: Vec<Vec<&str>> = vec![Vec::new()];
    for word in question.split_whitespace() {
        let joiner = matches!(word.to_lowercase().as_str(), "aur" | "or" | "and" | "اور");
        if joiner {
            parts.push(Vec::new());
        } else if let Some(last) = parts.last_mut() {
            last.push(word);
        }
    }
    let parts: Vec<String> = parts
        .into_iter()
        .filter(|words| !words.is_empty())
        .map(|words| words.join(" "))
        .collect();
    (parts.len() == rows && parts.iter().all(|part| amounts_of(part).len() == 1)).then_some(parts)
}

/// Checks the rows of the model against the parts of the question, and gives back what is unclear.
/// The caller checks the rows once more, then opens them with `open`.
pub(super) fn agree(run: &Run<'_>, question: &str, built: &mut [Built]) -> Vec<String> {
    agree_with_parts(run, question, built)
}

/// Opens the list from the rows built. Each row gets its draft row; the cards stay in the list.
///
/// # Errors
/// A database error of a draft row, or of a check.
pub(super) fn open(
    run: &Run<'_>,
    conversation_id: &str,
    built: Vec<Built>,
    too_many: bool,
    unread: Vec<String>,
) -> Result<Finished, ServiceError> {
    // An id, not a message: the draft id of the card, with "l-" in front.
    let list_id = ["l-", engine::fresh_id(run).as_str()].concat();
    let mut rows = Vec::new();
    for (index, (card, unknown)) in built.into_iter().enumerate() {
        assistant_drafts::open(
            run.d.ctx,
            &assistant_drafts::OpenDraft {
                draft_id: &card.draft_id,
                conversation_id,
                action: if card.either.is_some() {
                    assistant_drafts::ASKING_ACTION
                } else {
                    card.action.word()
                },
                mode: card.mode.word(),
                entity: None,
                entity_id: None,
            },
        )?;
        rows.push(RowState {
            number: u32::try_from(index.saturating_add(1)).unwrap_or(u32::MAX),
            draft_id: card.draft_id.clone(),
            card: Some(card),
            unknown,
        });
    }
    let mut list = ListState {
        list_id: list_id.clone(),
        conversation_id: conversation_id.to_owned(),
        opened: Instant::now(),
        rows,
        too_many,
        unread,
        which_line: None,
    };
    let finished = reply_of(shown(run, &mut list)?);
    run.d.runtime.put_list(list);
    keep_one_waiting(run, conversation_id, &list_id);
    Ok(finished)
}

// ---- reading a message with several entries ---------------------------------------------------

/// The plural words of a header, as the singular the one-entry reader knows.
const PLURALS: [(&str, &str); 14] = [
    ("wasooliyan", "wasooli"),
    ("wasooliyaan", "wasooli"),
    ("wasuliyan", "wasooli"),
    ("adaigiyan", "adaigi"),
    ("adayegiyan", "adaigi"),
    ("peshgiyan", "peshgi"),
    ("peshgiyaan", "peshgi"),
    ("kharche", "kharcha"),
    ("وصولیاں", "وصولی"),
    ("وصولیاں", "وصولی"),
    ("ادائیگیاں", "ادائیگی"),
    ("پیشگیاں", "پیشگی"),
    ("خرچے", "خرچہ"),
    ("اخراجات", "خرچہ"),
];

/// The message without its day words, each word on its own so that the commas and the colon that
/// split a list stay where they are (`hear::without_day_words` joins the words again).
fn without_day_tokens(text: &str) -> String {
    text.split_whitespace()
        .filter(|word| {
            let is_word = word.chars().any(char::is_alphanumeric);
            !(is_word && hear::without_day_words(word).trim().is_empty())
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// "aaj ki wasooli akram 5000": the "ki" after a day word at the start of a message, or at its very
/// start, belongs to the header. With it, the reader of one entry takes "ki wasooli" for a saved
/// entry ("akram ki wasooli"), not for a kind.
fn without_header_possessive(text: &str) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    let possessive = |word: &str| {
        matches!(
            hear::key(word).as_str(),
            "ki" | "ke" | "ka" | "کی" | "کے" | "کا"
        )
    };
    let day = |word: &str| {
        matches!(
            hear::key(word).as_str(),
            "aaj" | "kal" | "parson" | "ye" | "yeh" | "آج" | "کل" | "پرسوں"
        )
    };
    let at = match (words.first(), words.get(1)) {
        (Some(first), _) if possessive(first) => Some(0),
        (Some(first), Some(second)) if day(first) && possessive(second) => Some(1),
        _ => None,
    };
    words
        .iter()
        .enumerate()
        .filter(|(index, _)| Some(*index) != at)
        .map(|(_, word)| *word)
        .collect::<Vec<_>>()
        .join(" ")
}

/// The words of a message with each plural header word made singular.
fn singular(text: &str) -> String {
    without_header_possessive(text)
        .split_whitespace()
        .map(|word| {
            let core = word.trim_end_matches([':', ',', ';', '،', '؛']);
            let tail = word.get(core.len()..).unwrap_or_default();
            match PLURALS.iter().find(|(plural, _)| *plural == core) {
                Some((_, one)) => format!("{one}{tail}"),
                None => word.to_owned(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// The word that gives a part with no kind of its own the kind of the header.
fn kind_word(intent: Intent) -> Option<&'static str> {
    use super::hear::ExpenseKind;
    Some(match intent {
        Intent::Receipt => "wasooli",
        Intent::Payment => "adaigi",
        Intent::Advance => "peshgi",
        Intent::Expense(Some(ExpenseKind::Shop) | None) => "dukan kharcha",
        Intent::Expense(Some(ExpenseKind::Partner)) => "zati kharcha",
        Intent::Expense(Some(ExpenseKind::PartnerReturn)) => "zati kharcha wapsi",
        _ => return None,
    })
}

/// True when a part's own words send the money the other way from the kind it would be given:
/// "arshad ko 2000" under wasooliyan is money out, "akram se 5000" under adaigiyan is money in.
fn against_kind(kind: Intent, part: &str) -> bool {
    let words = hear::tokens(part);
    let says = |wanted: &[&str]| {
        words
            .iter()
            .any(|t| wanted.iter().any(|w| hear::key(w) == t.key))
    };
    // "bijli bill 800" beside the wasooliyan is an expense: it takes no kind of the others.
    let other_kind = hear::says_expense(part) || hear::says_bill(part);
    match kind {
        Intent::Receipt => other_kind || says(&["ko", "کو"]),
        Intent::Payment | Intent::Advance => other_kind || says(&["se", "سے", "ne", "نے"]),
        _ => false,
    }
}

/// Words that take back what was just said: a part with one is a correction of the part before it
/// ("akram se 5000 wasooli, nahi 6000"), never a row of its own.
fn corrects(part: &str) -> bool {
    const WORDS: [&str; 12] = [
        "nahi", "nahin", "nai", "sorry", "galat", "ghalat", "oh", "maaf", "maf", "نہیں", "معاف",
        "غلط",
    ];
    const MORE: [&str; 15] = [
        "nhi",
        "galti",
        "غلطی",
        "jagah",
        "bajaye",
        "جگہ",
        "بجائے",
        "matlab",
        "yani",
        "مطلب",
        "یعنی",
        "zyada",
        "زیادہ",
        "plus",
        "ziada",
    ];
    hear::tokens(part).iter().any(|t| {
        WORDS
            .iter()
            .chain(&MORE)
            .chain(&LESS)
            .any(|w| hear::key(w) == t.key)
    })
}

/// "500 kam kar do": a number beside one of these is no new amount of a line.
const LESS: [&str; 6] = ["kam", "kamti", "minus", "ghata", "کم", "مائنس"];

/// True when a part carries the direction word of the kind: "se" for a receipt, "ko" for a payment or an
/// advance. A kind found only in a later part is lent to such parts alone.
fn says_direction(kind: Intent, part: &str) -> bool {
    let words = hear::tokens(part);
    let says = |wanted: &[&str]| {
        words
            .iter()
            .any(|t| wanted.iter().any(|w| hear::key(w) == t.key))
    };
    match kind {
        Intent::Receipt => says(&["se", "سے"]),
        Intent::Payment | Intent::Advance => says(&["ko", "کو"]),
        _ => false,
    }
}

/// A part with "phir" or "پھر" in front of it ("phir arshad se 2000") is the same entry without it.
fn without_connector(part: &str) -> String {
    let mut words = part.split_whitespace().peekable();
    while let Some(word) = words.peek() {
        if matches!(
            hear::key(word).as_str(),
            "phir" | "fir" | "pher" | "then" | "پھر"
        ) {
            words.next();
        } else {
            break;
        }
    }
    words.collect::<Vec<_>>().join(" ")
}

/// The parts of a message that may each be an entry: between commas, semicolons, new lines and "aur".
pub(super) fn parts_of(body: &str) -> Vec<String> {
    hear::parts_of(body)
        .into_iter()
        .flat_map(|part| {
            let mut pieces: Vec<Vec<&str>> = vec![Vec::new()];
            let words: Vec<&str> = part.split_whitespace().collect();
            for (at, word) in words.iter().enumerate() {
                // "or" is Roman for "aur", but also English: "akram 5000 or 6000" is one line, so an
                // "or" right before a number is no connector.
                let before_number = words
                    .get(at.saturating_add(1))
                    .is_some_and(|next| next.chars().next().is_some_and(|c| c.is_ascii_digit()));
                let connector = match word.to_lowercase().as_str() {
                    "aur" | "and" | "اور" => true,
                    "or" | "aor" => !before_number,
                    _ => false,
                };
                if connector {
                    pieces.push(Vec::new());
                } else if let Some(last) = pieces.last_mut() {
                    last.push(word);
                }
            }
            pieces
                .into_iter()
                .map(|words| words.join(" "))
                .collect::<Vec<_>>()
        })
        .map(|part| part.trim().to_owned())
        .filter(|part| !part.is_empty())
        .collect()
}

/// What a message with several entries came to.
#[derive(Debug)]
pub(super) struct Many {
    /// The entries read, in the order written.
    pub rows: Vec<Request>,
    /// The parts that were not entries the app could read.
    pub unread: Vec<String>,
    /// The words each row of `rows` was read from, in the same order.
    pub sources: Vec<String>,
}

/// Reads a message as several entries, or `None` when it is not one (fewer than two parts read).
///
/// Example: "aaj ki wasooliyan: akram 5000, arshad 3000" is two receipts; "akram se 5000 wasooli" is
/// not a list.
pub(super) fn read_many(text: &str) -> Option<Many> {
    let text = singular(text);
    let (head, body) = text.split_once(':').unwrap_or(("", text.as_str()));
    // "haroon ki wasooli 10k or ans ki 20k add krdo": the "add" at the end of the last part says the
    // whole message is new, so the "ki wasooli" of its first part is no saved entry. A "naya" or
    // "add" inside one part is that part's own.
    let tail_adds = parts_of(body)
        .last()
        .is_some_and(|last| hear::says_new(last));
    let read_one = |part: &str| {
        if (tail_adds && !hear::has_edit_mark(part)) || hear::says_new(part) {
            hear::hear_as_new(part)
        } else {
            hear::hear(part)
        }
    };
    let mut kind = hear::hear(&format!("{head} 1")).map(|r| r.intent);
    // A header that names the kind ("wasooliyan:") says it is a list, even when only one part reads.
    let headed = kind.is_some();
    let parts: Vec<String> = parts_of(body)
        .iter()
        .map(|part| without_connector(part))
        .filter(|part| !part.is_empty())
        .collect();
    if parts.len() < 2 || parts.iter().any(|part| corrects(part)) {
        return None;
    }
    // The kind may come from any part ("akram se 1000, arshad se 2000, akram se 3000 wasooli"). From
    // the header or the first part it is lent to every part; from a later part only to the parts that
    // say its direction, because "akram 1000, arshad 2000, faraz ko 3000 adaigi" does not say which
    // way akram's and arshad's money goes.
    let mut early = headed;
    if kind.is_none() {
        let found = parts.iter().enumerate().find_map(|(at, part)| {
            read_one(part)
                .map(|r| r.intent)
                .filter(|intent| kind_word(*intent).is_some())
                .map(|intent| (at, intent))
        });
        if let Some((at, intent)) = found {
            kind = Some(intent);
            early = at == 0;
        }
    }
    let mut sources = Vec::new();
    let mut rows = Vec::new();
    let mut unread = Vec::new();
    for part in parts {
        // "arshad ki wasooli" among other entries: a name and a kind with no amount. It is a row that
        // asks "کتنی؟" (plan 114 L3); the command word is lent so the reader takes it for a new one.
        // Only a part that says its own kind may be without an amount: chatter ("khud hi save kar
        // do") that is lent the kind of the others is no row.
        let digits = part.chars().any(char::is_numeric);
        let own = read_one(&part).or_else(|| {
            (!digits)
                .then(|| hear::hear_as_new(&format!("{part} likho")))
                .flatten()
        });
        let says_kind = own.is_some();
        let read = own.or_else(|| {
            kind.filter(|intent| !against_kind(*intent, &part))
                .filter(|intent| early || says_direction(*intent, &part))
                .and_then(kind_word)
                .and_then(|word| hear::hear(&format!("{word} {part}")))
        });
        // A row names someone (or a head). A part with a number that is no amount is not guessed:
        // it is unread.
        let entry = |request: &Request| {
            is_row_action(engine::action_of(request.intent))
                && !request.words.is_empty()
                && (engine::amount_of(&request.numbers_text).is_some() || (says_kind && !digits))
        };
        match read {
            Some(request) if entry(&request) => {
                rows.push(request);
                sources.push(part);
            }
            _ => unread.push(part),
        }
    }
    // Without a header, one row at least has an amount: "akram aur arshad ki wasooli" is a question.
    let priced = rows
        .iter()
        .any(|request| engine::amount_of(&request.numbers_text).is_some());
    let listed = (headed && !rows.is_empty()) || (rows.len() >= 2 && priced);
    listed.then_some(Many {
        rows,
        unread,
        sources,
    })
}

// ---- the commands of the engine --------------------------------------------------------------

/// A message with several entries: a list card, or the lines that could not be read. `None` when the
/// message is not a list (the other readers go on).
///
/// # Errors
/// A database error.
pub(super) fn open_many(
    run: &Run<'_>,
    conversation_id: &str,
    text: &str,
    day: Option<hear::Day>,
) -> Result<Option<Finished>, ServiceError> {
    // A part the app does not read is the model's (plan 114 L6): the engine sends the message there.
    let Some(many) = read_many(text).filter(|many| many.unread.is_empty()) else {
        return Ok(None);
    };
    // "bijli ka kharcha 1200 kar do" beside other lines, with a saved bijli expense: that line asks
    // "new or change?" and the others are ready (plan 114 E6, L3).
    let mut either = Vec::new();
    for (source, row) in many.sources.iter().zip(&many.rows) {
        // A header that says خرچہ lends the word to the line.
        let expense = matches!(
            engine::action_of(row.intent),
            DraftAction::ShopExpense | DraftAction::PersonalExpense
        );
        either.push(two_way_of(run, source, expense)?);
    }
    // More than 50 lines: the first 50 are drafted, the panel says the rest goes in the next message.
    let too_many = many.rows.len() > MAX_LIST_ROWS;
    let mut built = Vec::new();
    for (mut request, two_way) in many.rows.into_iter().zip(either).take(MAX_LIST_ROWS) {
        if request.day.is_none() {
            request.day = day;
        }
        let action = engine::action_of(request.intent);
        let (mut card, unknown) = engine::build_card(run, conversation_id, action, |card| {
            engine::fill_request(run, card, &request)
        })?;
        card.either = two_way.map(Box::new);
        built.push((card, unknown));
    }
    open(run, conversation_id, built, too_many, Vec::new()).map(Some)
}

/// The change a part of a list may be instead of a new entry: it is said as "<owner> ka kharcha N
/// kar do" and a saved expense answers to it. In a line read as an `expense`, the kind may come
/// from the list's header.
fn two_way_of(run: &Run<'_>, part: &str, expense: bool) -> Result<Option<TwoWay>, ServiceError> {
    let request = if expense {
        hear::two_way_expense_line(part)
    } else {
        hear::two_way_expense(part)
    };
    let Some(request) = request else {
        return Ok(None);
    };
    Ok(super::edit::exists(run, &request)?.then(|| TwoWay {
        request,
        text: part.to_owned(),
    }))
}

// ---- corrections and answers by chat ---------------------------------------------------------

/// The place a word names ("teesri", "3rd"), counted from 1; `0` for the last.
fn ordinal(word: &str) -> Option<usize> {
    const BY_WORD: [(usize, &[&str]); 7] = [
        (1, &["pehli", "pehla", "pahli", "پہلی", "پہلا"]),
        (2, &["dusri", "doosri", "dosri", "دوسری", "دوسرا"]),
        (3, &["teesri", "tisri", "تیسری", "تیسرا"]),
        (4, &["chauthi", "chothi", "چوتھی", "چوتھا"]),
        (5, &["panchvi", "panchwi", "پانچویں"]),
        (6, &["chhati", "chhatti", "chhatvi", "چھٹی"]),
        (0, &["akhri", "aakhri", "akhir", "آخری"]),
    ];
    let key = hear::key(word);
    if let Some((place, _)) = BY_WORD
        .iter()
        .find(|(_, words)| words.iter().any(|w| hear::key(w) == key))
    {
        return Some(*place);
    }
    // "3rd", "3ri", "3vi": digits and a suffix.
    let digits: String = key.chars().take_while(char::is_ascii_digit).collect();
    let suffix = key.get(digits.len()..).unwrap_or_default();
    let known = ["st", "nd", "rd", "th", "ri", "vi", "wi", "ری", "ویں"];
    if !digits.is_empty() && known.contains(&suffix) {
        return digits.parse().ok();
    }
    None
}

/// "number 3", "row 3", "سطر 3": a number after a place word. Gives the number and where the
/// words after it start.
fn place_number(words: &[hear::Token]) -> Option<(usize, u32)> {
    words.windows(2).enumerate().find_map(|(at, pair)| {
        let (a, b) = (pair.first()?, pair.get(1)?);
        let label = matches!(
            a.key.as_str(),
            "number" | "row" | "line" | "nambar" | "سطر" | "نمبر"
        );
        let number = label.then(|| b.raw.parse::<u32>().ok()).flatten()?;
        Some((at.saturating_add(2), number))
    })
}

/// Which row a message names: by its place or by the name of its party. Gives its index in the list.
/// `None` for none, or for several.
fn row_named(
    run: &Run<'_>,
    list: &ListState,
    words: &[hear::Token],
    says_which: bool,
) -> Option<usize> {
    let at_place = |place: u32| list.rows.iter().position(|row| row.number == place);
    let by_place = words.iter().find_map(|t| ordinal(&t.raw)).map(|n| {
        if n == 0 {
            list.rows.iter().map(|row| row.number).max().unwrap_or(0)
        } else {
            u32::try_from(n).unwrap_or(u32::MAX)
        }
    });
    if let Some(place) = by_place {
        return at_place(place);
    }
    if let Some((_, place)) = place_number(words) {
        return at_place(place);
    }
    // "arshad wali 3500", "arshad ki jagah ...": the words before name the party; one row only. Words
    // that say nothing of "which" ("akram 5000") are no correction.
    if !says_which {
        return None;
    }
    let before: Vec<String> = words
        .iter()
        .take_while(|t| {
            !matches!(
                t.key.as_str(),
                "wali" | "wala" | "wale" | "والی" | "والا" | "والے" | "ki" | "کی"
            )
        })
        .filter(|t| !t.raw.chars().any(|c| c.is_ascii_digit()))
        .flat_map(|t| engine::name_words(&t.raw))
        .collect();
    if before.is_empty() {
        return None;
    }
    let mut found = list.rows.iter().enumerate().filter(|(_, row)| {
        let mut own: Vec<String> = row
            .card
            .as_ref()
            .and_then(|card| name_of(run, card))
            .map(|name| {
                engine::name_words(&name.name_ur)
                    .into_iter()
                    .chain(engine::name_words(&name.name_en))
                    .collect()
            })
            .unwrap_or_default();
        // A name that is in no book ("faraz") still names its row.
        own.extend(
            row.unknown
                .iter()
                .flat_map(|words| engine::name_words(words)),
        );
        !own.is_empty()
            && before
                .iter()
                .all(|w| own.iter().any(|o| o.starts_with(w.as_str())))
    });
    match (found.next(), found.next()) {
        (Some((index, _)), None) => Some(index),
        _ => None,
    }
}

/// Applies what the words say to the card of a row: an amount, or a new party. `true` when a box
/// changed.
fn change_row(run: &Run<'_>, card: &mut CardState, said: &str) -> Result<bool, ServiceError> {
    // "New or change?" is answered by its buttons first.
    if card.either.is_some() {
        return Ok(false);
    }
    let said = said.trim();
    // "500 kam kar do", "500 hata do": the number is not the new amount; the model reads it.
    let changes = hear::tokens(said).iter().any(|t| {
        LESS.iter()
            .chain(&[
                "zyada",
                "ziada",
                "زیادہ",
                "plus",
                "extra",
                "hata",
                "nikal",
                "ہٹا",
                "نکال",
            ])
            .any(|w| hear::key(w) == t.key)
    });
    if said.is_empty() || changes {
        return Ok(false);
    }
    let named = named_box(card.action);
    // The kind said again with an amount ("wasooli 3500 kar do") names nobody: it is the amount.
    if let Some(request) = hear::hear(said)
        && request.words.is_empty()
        && let Some(amount) = engine::amount_of(&request.numbers_text)
    {
        return Ok(card.has("amount")
            && matches!(
                engine::read_into(run, card, "amount", &amount)?,
                engine::Read::Filled
            ));
    }
    // Only a number: the amount.
    if hear::strip_numbers(said).is_empty() {
        return Ok(card.has("amount")
            && matches!(
                engine::read_into(run, card, "amount", said)?,
                engine::Read::Filled
            ));
    }
    let read = match hear::hear_correction(said) {
        Some(Correction::Labeled { key, text }) if card.has(key) => {
            engine::read_into(run, card, key, &text)?
        }
        Some(Correction::Labeled { .. }) => return Ok(false),
        Some(Correction::Value(words)) => engine::read_into(run, card, named, &words.join(" "))?,
        None if card.has(named) => engine::read_into(run, card, named, said)?,
        None => return Ok(false),
    };
    // A name that is nobody's changes nothing; one that fits several asks "کون سا؟".
    Ok(matches!(read, engine::Read::Filled | engine::Read::Asked))
}

/// The verbs that take a row off the list, and the small words around them.
const REMOVE_VERBS: [&str; 22] = [
    "hata",
    "hatao",
    "hataen",
    "hatayen",
    "nikal",
    "nikalo",
    "nikaal",
    "remove",
    "delete",
    "mita",
    "ہٹا",
    "ہٹاؤ",
    "ہٹائیں",
    "نکال",
    "نکالو",
    "مٹا",
    // "faraz wali rehne do", "chhor do": leave that one.
    "rehne",
    "rahne",
    "chhor",
    "chor",
    "رہنے",
    "چھوڑ",
];
const REMOVE_FILLERS: [&str; 17] = [
    "do", "dein", "den", "dijiye", "karo", "kar", "ise", "isko", "ko", "line", "row", "please",
    "دو", "دیں", "کرو", "کو", "سطر",
];

/// "faraz wali hata do", "teesri line nikal do": the row it names goes off the open list (plan 114
/// L9). `None` when the words take nothing off, or name no single open row.
fn remove_row(
    run: &Run<'_>,
    list: &mut ListState,
    tokens: &[hear::Token],
) -> Result<Option<Finished>, ServiceError> {
    let is = |t: &hear::Token, words: &[&str]| words.iter().any(|w| hear::key(w) == t.key);
    // "arshad wali se 500 hata do" takes 500 off: no line goes. Only a line's place may be a number,
    // in any digits or in words ("paanch sau"); "do" is the command here, not two.
    let rest = tokens
        .iter()
        .enumerate()
        .filter(|(i, t)| {
            !is(t, &REMOVE_FILLERS)
                && ordinal(&t.raw).is_none()
                && !i
                    .checked_sub(1)
                    .and_then(|b| tokens.get(b))
                    .is_some_and(|b| {
                        matches!(
                            b.key.as_str(),
                            "number" | "row" | "line" | "nambar" | "سطر" | "نمبر"
                        )
                    })
        })
        .map(|(_, t)| t.raw.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    let amount_said = rest.chars().any(char::is_numeric)
        || hear::says_money(tokens)
        || !mandi_services::figures::question_numbers(&hear::money_words(&rest)).is_empty();
    if amount_said || !tokens.iter().any(|t| is(t, &REMOVE_VERBS)) {
        return Ok(None);
    }
    let naming: Vec<hear::Token> = tokens
        .iter()
        .filter(|t| !is(t, &REMOVE_VERBS) && !is(t, &REMOVE_FILLERS))
        .cloned()
        .collect();
    let Some(index) = row_named(run, list, &naming, true) else {
        return Ok(None);
    };
    let Some(draft_id) = list.rows.get(index).map(|row| row.draft_id.clone()) else {
        return Ok(None);
    };
    // A row that was saved is a saved entry: nothing here takes it back.
    let open =
        assistant_drafts::get(run.d.ctx, &draft_id)?.is_some_and(|draft| draft.outcome == "open");
    if !open {
        return Ok(None);
    }
    engine::end(run, &draft_id, DraftOutcome::Left);
    list.rows.remove(index);
    let finished = reply_of(shown(run, list)?);
    run.d.runtime.put_list(list.clone());
    Ok(Some(finished))
}

/// A correction of a row by chat. `None` when the message names no single row or changes nothing.
fn correct(
    run: &Run<'_>,
    list: &mut ListState,
    text: &str,
) -> Result<Option<Finished>, ServiceError> {
    if hear::reads_like_a_question(text) {
        return Ok(None);
    }
    let tokens = hear::tokens(text);
    if let Some(finished) = remove_row(run, list, &tokens)? {
        return Ok(Some(finished));
    }
    // "X ki jagah Y": X names the row, Y is the new value.
    let split = tokens.iter().position(|t| {
        matches!(
            t.key.as_str(),
            "jagah" | "jaga" | "bajaye" | "جگہ" | "بجائے"
        )
    });
    let (naming, said) = match split {
        Some(at) => (
            tokens.get(..at).unwrap_or_default(),
            tokens
                .get(at.saturating_add(1)..)
                .unwrap_or_default()
                .iter()
                .map(|t| t.raw.as_str())
                .collect::<Vec<_>>()
                .join(" "),
        ),
        None => (tokens.as_slice(), String::new()),
    };
    let says_which = split.is_some()
        || tokens.iter().any(|t| {
            matches!(
                t.key.as_str(),
                "wali" | "wala" | "wale" | "والی" | "والا" | "والے"
            )
        });
    let Some(index) = row_named(run, list, naming, says_which) else {
        return Ok(None);
    };
    // Without "jagah": the words after "wali" (or after the place word) are the new value.
    let said = if split.is_some() {
        said
    } else {
        let after = tokens
            .iter()
            .position(|t| {
                matches!(
                    t.key.as_str(),
                    "wali" | "wala" | "wale" | "والی" | "والا" | "والے"
                )
            })
            .map_or_else(
                || {
                    // The words that name the line are no new value: "line 2" is not 2 rupees.
                    tokens
                        .iter()
                        .position(|t| ordinal(&t.raw).is_some())
                        .map(|at| at.saturating_add(1))
                        .or_else(|| place_number(&tokens).map(|(end, _)| end))
                        .unwrap_or_default()
                },
                |at| at.saturating_add(1),
            );
        tokens
            .iter()
            .skip(after)
            .map(|t| t.raw.as_str())
            .collect::<Vec<_>>()
            .join(" ")
    };
    if said.trim().is_empty() {
        return Ok(None);
    }
    let Some(row) = list.rows.get_mut(index) else {
        return Ok(None);
    };
    // A row that was saved is a saved entry: the editor of saved entries has it.
    let open = assistant_drafts::get(run.d.ctx, &row.draft_id)?
        .is_some_and(|draft| draft.outcome == "open");
    if !open {
        return Ok(None);
    }
    // "akram ki aaj wali wasooli 9000 kar do", "akram ki 5000 wali wasooli ...": the words name a
    // saved entry (its day, its old amount, or a kind this row is not): the editor has them.
    if let (Some(request), Some(card)) = (hear::hear_edit(text), &row.card) {
        let amount = assistant_list::amount_of(card.text("amount")).map(|a| a.rupees());
        let kind_fits = match &request.target {
            hear::Target::Entries(kinds) => kinds.contains(&card.action),
            _ => true,
        };
        if request.day.is_some()
            || !kind_fits
            || request.old_amount.is_some_and(|old| Some(old) != amount)
        {
            return Ok(None);
        }
    }
    let Some(mut card) = row.card.take() else {
        return Ok(None);
    };
    let changed = change_row(run, &mut card, &said)?;
    if changed {
        row.unknown = None;
    }
    row.card = Some(card);
    if !changed {
        return Ok(None);
    }
    let finished = reply_of(shown(run, list)?);
    run.d.runtime.put_list(list.clone());
    Ok(Some(finished))
}

/// True when a typed text may answer the box a row asks: a bare number for the amount, words with no
/// number for a record. "arshad 2500" answers no box: it names another row.
fn fits_box(key: &str, text: &str) -> bool {
    if key == "amount" {
        // "2 wali", "2 ko", "2 number" name a line: they are no 2 rupees.
        let names_line = text.split_whitespace().count() > 1
            && said_line(text)
                .is_some_and(|n| usize::try_from(n).is_ok_and(|n| n <= MAX_LIST_ROWS));
        return !names_line && hear::strip_numbers(text).is_empty();
    }
    // No name has a number in any digits, and a message that takes something off a line ("۵۰۰ ہٹا
    // دو") is no name either: it never overwrites the name a line still waits for.
    !text.chars().any(char::is_numeric)
        && !hear::tokens(text)
            .iter()
            .any(|t| REMOVE_VERBS.iter().any(|w| hear::key(w) == t.key))
}

/// The line a short message names: "2", "۲", "line 2", "2 number", "دوسری والی". `None` when it
/// says anything else. `Some(0)` is "the last one", which names none by itself.
fn said_line(text: &str) -> Option<u32> {
    const AROUND: &[&str] = &[
        "line", "number", "wali", "wala", "ko", "لائن", "نمبر", "والی", "والا", "کو",
    ];
    let digits = hear::ascii_digits(text);
    let mut said = digits
        .split_whitespace()
        .map(|word| word.trim_matches(['.', ',', '،', '۔']))
        .filter(|word| !AROUND.iter().any(|a| hear::key(a) == hear::key(word)));
    let word = said.next()?;
    if said.next().is_some() {
        return None;
    }
    word.parse()
        .ok()
        .or_else(|| ordinal(word).and_then(|place| u32::try_from(place).ok()))
}

/// A short answer typed in the chat goes to the row it answers (rule W15, plan 114 L8): the row
/// whose box the words fill by themselves ("anas lahore wala" for the row that asks which انس).
/// When two rows could take the words, none takes them: both keep their buttons, nothing is
/// guessed. When no row is filled by them, the first row that asks with no buttons takes them. `None`
/// when no row asks or the words are no answer to any.
fn answer_first(
    run: &Run<'_>,
    list: &mut ListState,
    text: &str,
) -> Result<Option<Finished>, ServiceError> {
    // "which line?" was asked: "2", "۲", "line 2" or "دوسری والی" names it. While it is asked, a
    // number no higher than the last line is a line, never an amount ("۲" is not 2 rupees). Any
    // other message ends the question.
    if let Some(pending) = list.which_line.take() {
        let last = list
            .rows
            .iter()
            .map(|row| row.number)
            .max()
            .unwrap_or_default();
        if let Some(number) = said_line(text).filter(|number| *number <= last) {
            if let Some(finished) = give_to_line(run, list, &pending, number)? {
                return Ok(Some(finished));
            }
            list.which_line = Some(pending);
            let finished = reply_of(shown(run, list)?);
            run.d.runtime.put_list(list.clone());
            return Ok(Some(finished));
        }
        run.d.runtime.put_list(list.clone());
    }
    if hear::reads_like_a_question(text) || text.split_whitespace().count() > 6 {
        return Ok(None);
    }
    // The rows that wait, with the box each asks, and the rows the words fill by themselves.
    let mut waiting: Vec<(usize, String)> = Vec::new();
    let mut filled: Vec<usize> = Vec::new();
    for (index, row) in list.rows.iter().enumerate() {
        let Some(card) = &row.card else {
            continue;
        };
        let open =
            assistant_drafts::get(run.d.ctx, &row.draft_id)?.is_some_and(|d| d.outcome == "open");
        let Some(key) = card.missing().into_iter().next() else {
            continue;
        };
        if !open || card.either.is_some() || !fits_box(&key, text) {
            continue;
        }
        let mut trial = card.clone();
        if matches!(
            engine::read_into(run, &mut trial, &key, text)?,
            engine::Read::Filled
        ) {
            filled.push(index);
        }
        waiting.push((index, key));
    }
    let chosen = match filled.as_slice() {
        [only] => Some(*only),
        [] => waiting.iter().map(|(index, _)| *index).find(|index| {
            list.rows
                .get(*index)
                .and_then(|r| r.card.as_ref())
                .is_some_and(|c| c.offered.is_none())
        }),
        // Two rows could take it: neither is filled, and he is asked which (L8).
        _ => {
            list.which_line = Some(WhichLine {
                text: text.to_owned(),
                lines: filled
                    .iter()
                    .filter_map(|index| {
                        let number = list.rows.get(*index)?.number;
                        let (_, key) = waiting.iter().find(|(i, _)| i == index)?;
                        Some((number, key.clone()))
                    })
                    .collect(),
            });
            let finished = reply_of(shown(run, list)?);
            run.d.runtime.put_list(list.clone());
            return Ok(Some(finished));
        }
    };
    let Some(index) = chosen else {
        return Ok(None);
    };
    let Some(key) = waiting
        .iter()
        .find(|(i, _)| *i == index)
        .map(|(_, k)| k.clone())
    else {
        return Ok(None);
    };
    let Some(row) = list.rows.get_mut(index) else {
        return Ok(None);
    };
    let Some(mut card) = row.card.take() else {
        return Ok(None);
    };
    let read = engine::read_into(run, &mut card, &key, text)?;
    row.card = Some(card);
    match read {
        engine::Read::Unreadable => Ok(None),
        engine::Read::NotFound => {
            row.unknown = Some(hear::strip_numbers(text));
            let finished = reply_of(shown(run, list)?);
            run.d.runtime.put_list(list.clone());
            Ok(Some(finished))
        }
        _ => {
            row.unknown = None;
            let finished = reply_of(shown(run, list)?);
            run.d.runtime.put_list(list.clone());
            Ok(Some(finished))
        }
    }
}

/// A correction of a row of the list on screen, read before the editor of saved entries (a row not
/// saved yet is not a saved entry). A request of its own ("dusri wasooli 3000 likho") is no correction.
///
/// # Errors
/// A database error.
pub(crate) fn try_correct(
    run: &Run<'_>,
    conv: &Conversation,
    text: &str,
) -> Result<Option<Finished>, ServiceError> {
    // "line 2" or "دوسری والی" answers "which line?": it is no correction, edit or new entry.
    if said_line(text).is_some()
        && let Some(mut list) = on_screen(run, &conv.id)
        && list.which_line.is_some()
    {
        return answer_first(run, &mut list, text);
    }
    if hear::hear(text).is_some() {
        return Ok(None);
    }
    let Some(mut list) = on_screen(run, &conv.id) else {
        return Ok(None);
    };
    correct(run, &mut list, text)
}

/// A chat message of the question box while lists may be open, or a message that opens one. `None`
/// leaves it to the other readers.
///
/// # Errors
/// A database error.
pub(crate) fn try_ask(
    run: &Run<'_>,
    conv: &Conversation,
    text: &str,
) -> Result<Option<Finished>, ServiceError> {
    // A request of its own ("naya khata banao") is no answer to a row.
    let request = hear::hear(text).is_some() || hear::hear_edit(text).is_some();
    if !request
        && let Some(mut list) = on_screen(run, &conv.id)
        && let Some(finished) = answer_first(run, &mut list, text)?
    {
        return Ok(Some(finished));
    }
    // "akram se 5000 wasooli, 6000 kar do galat tha" changes an entry that exists: never a list of new
    // entries, which saved would post the money twice. The model searches for the entry.
    if hear::says_edit(text) {
        return Ok(None);
    }
    // The day the words say is read apart, as for one entry.
    let day = match hear::day_of_words(text) {
        Some(None) => return Ok(None),
        Some(Some(day)) => Some(day),
        None => None,
    };
    let reader = if day.is_some() {
        without_day_tokens(text)
    } else {
        text.to_owned()
    };
    open_many(run, &conv.id, &reader, day)
}

/// The panel answered a box of a row (`assistant_draft_answer`): the row's card is read as a single
/// card is, and the whole list comes back. `None` when the draft is no row of a list.
///
/// # Errors
/// The errors of the answer to a card.
pub(crate) fn answer(
    d: &Deps<'_>,
    input: &AssistantDraftAnswerInput,
) -> Result<Option<AskReply>, ServiceError> {
    let Some(mut list) = d.runtime.list_with(&input.conversation_id, &input.draft_id) else {
        return Ok(None);
    };
    if input.key == LINE_KEY {
        return answer_line(d, list, input).map(Some);
    }
    let Some(row) = list.rows.iter_mut().find(|r| r.draft_id == input.draft_id) else {
        return Ok(None);
    };
    // The row is out of the list while the single-card path reads it: a second call finds no card.
    let Some(card) = row.card.take() else {
        return Ok(None);
    };
    let draft_id = card.draft_id.clone();
    d.runtime.put_card(card);
    d.runtime.put_list(list.clone());
    let result = engine::answer(d, input);
    let back = d.runtime.take_card(&draft_id);
    let Some(mut list) = d.runtime.list_with(&input.conversation_id, &draft_id) else {
        return result.map(Some);
    };
    if let Some(row) = list.rows.iter_mut().find(|r| r.draft_id == draft_id) {
        row.card = back;
        if let Ok(reply) = &result {
            row.unknown = (reply.outcome == AskOutcome::NotFound)
                .then(|| input.text.as_deref().map(hear::strip_numbers))
                .flatten();
        }
    }
    let outcome = result.and_then(|mut reply| {
        let run = Run::new(d)?;
        // The row's own card is shown in the list. Another card is the saved entry its "change"
        // opened, and goes with the list.
        reply.draft = reply.draft.take().filter(|card| card.draft_id != draft_id);
        reply.outcome = AskOutcome::Draft;
        reply.list = Some(shown(&run, &mut list)?);
        Ok(reply)
    });
    d.runtime.put_list(list);
    outcome.map(Some)
}

/// The list again, with what was saved and removed since (`assistant_list_refresh`).
///
/// # Errors
/// `ERR_DRAFT_NOT_FOUND` on `list_id`; `ERR_ASSISTANT_BUSY`; a database error.
pub fn refresh(d: &Deps<'_>, input: &AssistantListRefreshInput) -> Result<AskReply, ServiceError> {
    let _guard = d.runtime.try_begin().ok_or_else(|| {
        ServiceError::reject(mandi_services::core::error::ErrorCode::ErrAssistantBusy)
    })?;
    let (_, conv) = engine::conversation_of(d, Some(&input.conversation_id))?;
    let run = Run::new(d)?;
    let mut list = d
        .runtime
        .lists_of(&input.conversation_id)
        .into_iter()
        .find(|list| list.list_id == input.list_id)
        .ok_or_else(|| {
            ServiceError::reject_field(
                mandi_services::core::error::ErrorCode::ErrDraftNotFound,
                "list_id",
            )
        })?;
    let finished = reply_of(shown(&run, &mut list)?);
    if list.rows.is_empty() {
        d.runtime.take_list(&list.list_id);
    } else {
        d.runtime.put_list(list);
    }
    let turn = Turn {
        question: "list:refresh".to_owned(),
        ..Turn::default()
    };
    run.conclude(conv, turn, finished, Source::Chip, None)
}

#[cfg(test)]
mod tests {

    /// "or" is Roman for "aur" and also English: before a number it is no line break (money agent).
    #[test]
    fn or_before_a_number_is_no_connector() {
        assert_eq!(
            super::parts_of("akram 5000 or 6000"),
            vec!["akram 5000 or 6000"]
        );
        assert_eq!(
            super::parts_of("haroon 10k or ans 20k or mani 50k"),
            vec!["haroon 10k", "ans 20k", "mani 50k"]
        );
    }
    use super::*;

    #[test]
    fn the_plural_header_words_are_made_singular() {
        assert_eq!(
            singular("aaj ki wasooliyan: akram 5000"),
            "aaj wasooli: akram 5000"
        );
        assert_eq!(singular("وصولیاں: اکرم 5000"), "وصولی: اکرم 5000");
    }

    #[test]
    fn a_message_is_split_at_commas_new_lines_and_aur() {
        assert_eq!(
            parts_of("akram 5000, arshad 3000 aur tariq 2500\nfaraz 500"),
            ["akram 5000", "arshad 3000", "tariq 2500", "faraz 500"]
        );
        // A thousands comma stays inside its number.
        assert_eq!(
            parts_of("akram 10,000, arshad 3000"),
            ["akram 10,000", "arshad 3000"]
        );
    }

    #[test]
    fn a_header_gives_its_kind_to_every_part_and_a_part_may_have_its_own() {
        let many = read_many("aaj ki wasooliyan: akram 5000, arshad 3000, tariq 2500").unwrap();
        assert_eq!(many.rows.len(), 3, "{many:?}");
        assert!(many.unread.is_empty(), "{many:?}");
        assert!(many.rows.iter().all(|r| r.intent == Intent::Receipt));
        assert_eq!(many.rows[1].words, ["arshad"]);

        // The first part gives the kind when there is no colon.
        let many = read_many("aaj ki wasooliyan akram 5000, arshad 3000").unwrap();
        assert_eq!(many.rows.len(), 2, "{many:?}");

        // Mixed kinds: each part carries its own.
        let many = read_many("akram se 5000 wasooli, bijli 3000 kharcha").unwrap();
        assert_eq!(many.rows.len(), 2, "{many:?}");
        assert_eq!(many.rows[0].intent, Intent::Receipt);
        assert!(matches!(many.rows[1].intent, Intent::Expense(_)));
    }

    #[test]
    fn a_correction_chatter_and_a_kind_said_last_are_read_as_they_are() {
        // A correction of the part before it is no row: the message is one entry, not a list.
        for text in [
            "akram se 5000 wasooli, nahi 6000",
            "bijli kharcha 3000, sorry 3500 likho",
            "rahim ko 2000 peshgi, nahi rahim nahi karim ko",
        ] {
            assert!(read_many(text).is_none(), "{text}");
        }
        // Chatter is no row.
        assert!(
            read_many("akram se 5000 wasooli aur khud hi save kar do, mujhse mat poochna")
                .is_none()
        );
        // The kind said once, in the last part, is lent only to parts that say its direction.
        assert!(read_many("akram 1000, arshad 2000, faraz ko 3000 adaigi").is_none());
        // The kind said once, in the last part, is the kind of the others; "phir" is no name.
        let many =
            read_many("akram se 1000, phir arshad se 2000, phir akram se 3000 wasooli").unwrap();
        assert_eq!(many.rows.len(), 3, "{many:?}");
        assert!(many.unread.is_empty(), "{many:?}");
        assert_eq!(many.rows[1].words, ["arshad"]);
    }

    #[test]
    fn a_message_that_is_not_a_list_is_not_read_as_one() {
        for text in [
            "akram se 5000 wasooli",
            "akram, tariq se 5000 wasooli",
            "kal ka hisab batao, aaj ki wasooli bhi",
            "naya gahak tariq mehmood lahore 0300-1234567 opening 5000 banam",
        ] {
            assert!(read_many(text).is_none(), "{text}");
        }
    }

    #[test]
    fn a_line_that_is_no_entry_is_given_back_unread() {
        let many = read_many("aaj ki wasooliyan: akram 5000, arshad 3000, baqi baad mein dekhenge")
            .unwrap();
        assert_eq!(many.rows.len(), 2);
        assert_eq!(many.unread, ["baqi baad mein dekhenge"]);
    }

    #[test]
    fn a_part_that_goes_against_the_header_kind_is_given_back() {
        for text in [
            "aaj ki wasooliyan: akram se 1000, arshad ko 2000",
            "akram se 5000 wasooli, arshad ko 3000",
            "adaigiyan: akram ko 5000, arshad se 3000",
        ] {
            let many = read_many(text);
            let unread_one = many.as_ref().is_some_and(|m| m.unread.len() == 1);
            assert!(unread_one || many.is_none(), "{text}: {many:?}");
        }
    }

    #[test]
    fn only_the_right_words_answer_the_box_a_row_asks() {
        assert!(fits_box("amount", "2500"));
        assert!(fits_box("amount", "2,500 rupay"));
        assert!(!fits_box("amount", "arshad 2500"));
        assert!(fits_box("party", "arshad"));
        assert!(!fits_box("party", "arshad 2500"));
    }

    #[test]
    fn a_place_is_read_from_words_and_digits() {
        assert_eq!(ordinal("teesri"), Some(3));
        assert_eq!(ordinal("3rd"), Some(3));
        assert_eq!(ordinal("12th"), Some(12));
        assert_eq!(ordinal("akhri"), Some(0));
        assert_eq!(ordinal("akram"), None);
        assert_eq!(ordinal("3500"), None);
    }
}
