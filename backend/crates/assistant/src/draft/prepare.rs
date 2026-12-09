//! The model's `prepare_entry` (plan 113 Section 17, PRD FR-7.94, FR-7.101, Code Standards Q2, Q12,
//! M14).
//!
//! The app's own reader opens a card for a clear request. A request it does not catch goes to the
//! model, and the model answers with this call: which entries, and which of the Owner's words go in
//! which box. It writes nothing. No value of the model's is taken on trust:
//!
//! - a money or count box takes only a number of the question, named `q.n1`, or the screen's helper
//!   button when the Owner asked for it in words;
//! - a name or a text box takes the Owner's own typing, found by the words the model gave;
//! - a choice is taken only when the Owner's words say the same, and a yes or no box is never set;
//! - the day is read from the Owner's words;
//! - a cancel or a delete is never prepared, and money that the words send one way is not entered
//!   the other way.
//!
//! A value that fails is left out and the card asks for it. The card, its checks and its save are
//! the same as for a request the app read itself.
//!
//! Example: for "bhai akram wale se 5000 aaye hain" the model calls `{"entries": [{"action":
//! "receipt", "fields": [{"key": "party", "value": "akram"}, {"key": "amount", "value": "q.n1"}]}]}`.

use mandi_services::core::error::{ErrorCode, FieldError};
use mandi_services::core::money::parse_weight;
use mandi_services::domain::figures::{NumberUnit, QuestionNumber};
use mandi_services::{ServiceError, figures};
use serde::Deserialize;
use serde_json::{Value, json};

use super::engine::{self, Read};
use super::keys::{self, FieldKind, FieldSpec};
use super::state::CardState;
use super::{
    DraftAction, DraftEntryRef, EditRefusal, FieldSource, edit, find, hear, list, phase_b,
};
use crate::answer::{EntryRoute, EntryScreen};
use crate::conversation::Conversation;
use crate::limits::MAX_LIST_ROWS;
use crate::run::{Finished, Run};
use crate::tools::{self, Env, State, Stop, ToolError};

/// The name of the tool.
pub const TOOL: &str = "prepare_entry";

/// The field that names the saved entry or record an edit is for.
const ENTRY: &str = "entry";

/// The word that asks for the screen's own helper amount.
const BUTTON: &str = "pura";

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    entries: Vec<Asked>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Asked {
    action: String,
    fields: Vec<Given>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Given {
    key: String,
    value: String,
}

/// One entry of a call, its action and boxes known.
struct Row {
    action: DraftAction,
    /// The saved entry or record it changes, if it is a change.
    entry: Option<String>,
    given: Vec<Given>,
}

/// What came of a call.
pub(crate) enum Prepared {
    /// The question ends with this: a card, a "which one" card, or fixed words.
    Card(Box<Finished>),
    /// The call was not understood: the model hears why and may call again.
    Wrong(Box<ToolError>),
    /// سرمایہ while the partner section is locked: the call waits for the code.
    Locked,
}

impl From<ServiceError> for Prepared {
    fn from(error: ServiceError) -> Self {
        match tools::service_stop(error) {
            Stop::Locked => Prepared::Locked,
            Stop::Error(error) => Prepared::Wrong(Box::new(error)),
        }
    }
}

/// What the question log keeps of a call: the entries asked for and the boxes named, never what
/// was in them.
pub(crate) fn log_line(args: &Value, error: Option<&str>) -> Value {
    let keys = |row: &Value| -> Vec<Value> {
        row["fields"]
            .as_array()
            .map(|fields| fields.iter().map(|f| f["key"].clone()).collect())
            .unwrap_or_default()
    };
    let entries: Vec<Value> = args["entries"]
        .as_array()
        .map(|rows| {
            rows.iter()
                .map(|row| json!({"action": row["action"], "keys": keys(row)}))
                .collect()
        })
        .unwrap_or_default();
    let mut line = json!({"tool": TOOL, "input": {"entries": entries}});
    if let (Some(code), Some(object)) = (error, line.as_object_mut()) {
        object.insert("error".to_owned(), json!(code));
    }
    line
}

/// True for a screen whose entries can be asked for in the panel (plan 113 Sections 4.1 and 4.2).
pub(crate) fn can_prepare(screen: EntryScreen) -> bool {
    use EntryScreen as S;
    matches!(
        screen,
        S::Wasooli
            | S::Adaigi
            | S::Peshgi
            | S::Kharcha
            | S::UdharRaqam
            | S::AlagKhata
            | S::Sarmaya
            | S::Phal
            | S::General
            | S::Account
            | S::Accounts
            | S::Masters
            | S::CommissionRules
            | S::CashBook
            | S::Gardens
            | S::MarketTrips
            | S::GardenInstallment
            | S::GardenCost
            | S::GardenSale
            | S::GardenClose
            | S::TripPurchase
            | S::TripCost
            | S::TripSale
    )
}

/// The fixed words of a cancel, a delete or a بکری (PRD FR-7.96), when the request is one.
pub(crate) fn never(question: &str, route: Option<&EntryRoute>) -> Option<EditRefusal> {
    use EntryScreen as S;
    let code = match route.map(|r| r.screen) {
        // "bagh khatam karo" closes a garden: that has a card.
        Some(S::GardenClose) => return None,
        Some(S::BikriCancel) => ErrorCode::ErrAssistantCannotCancel,
        _ if hear::asks_to_cancel(question) => ErrorCode::ErrAssistantCannotCancel,
        Some(S::Bikri | S::BikriLaterSale | S::BikriEdit | S::ChuktaKhata) => {
            ErrorCode::ErrAssistantNoBikri
        }
        _ => return None,
    };
    Some(EditRefusal {
        error: FieldError::new(code, "action"),
        entry: None,
    })
}

fn wrong(field: &str, detail: &str, allowed: Vec<String>) -> Prepared {
    Prepared::Wrong(Box::new(
        ToolError::new("ERR_FORMAT_INVALID", field, detail).allowed(allowed),
    ))
}

/// The Owner's messages of this conversation, the oldest first. Names and texts must be among them.
fn owners_messages<'a>(conv: &'a Conversation, question: &'a str) -> Vec<&'a str> {
    conv.turns
        .iter()
        .map(|turn| turn.question.as_str())
        .chain(std::iter::once(question))
        .collect()
}

fn quoted(messages: &[&str], wanted: &str) -> Option<String> {
    messages
        .iter()
        .rev()
        .find_map(|message| hear::quoted(message, wanted))
}

/// A number of the question, named `q.n1`, that is money or a count: never a date, a phone or a
/// code, and never a number the model typed.
fn owners_number(env: &Env<'_>, path: &str) -> Option<QuestionNumber> {
    let number = find::owners_number(env, path)?;
    figures::question_numbers(&hear::money_words(env.question))
        .iter()
        .any(|q| q.number == number.number && q.unit == number.unit)
        .then_some(number)
}

/// True when the Owner's words plainly send the money the other way from `action`.
fn against_his_words(action: DraftAction, question: &str) -> bool {
    use DraftAction as A;
    match hear::money_way(question) {
        Some(hear::MoneyWay::Out) => action == A::Receipt,
        Some(hear::MoneyWay::In) => matches!(action, A::Payment | A::Advance),
        None => false,
    }
}

/// The choice the Owner's own words make for a box, if they make one.
fn said_choice(key: &str, question: &str) -> Option<&'static str> {
    // The side of a جنرل line is the one his words say for the same line, in the order he said the
    // lines ("akram dr 1000, arshad cr 1000"). A line with no side word in it is his to pick.
    if let Some(line) = key
        .strip_prefix('l')
        .and_then(|rest| rest.strip_suffix("_side"))
        .and_then(|n| n.parse::<usize>().ok())
    {
        return hear::general_sides(question)
            .get(line.checked_sub(1)?)
            .copied()
            .flatten();
    }
    if key == "opening_side" {
        return hear::opening_side_of(question);
    }
    hear::choice_of(key, question)
}

/// The words of a text box. A box of a weight, a code or a phone takes only that: never a date,
/// and a code never an amount.
fn typed_text(env: &Env<'_>, messages: &[&str], key: &str, value: &str) -> Option<String> {
    match key {
        "weight" | "approx_kg" => {
            let text = match owners_number(env, value) {
                Some(number) => number.text,
                None => hear::quoted(&hear::money_words(env.question), value)?,
            };
            parse_weight(&text).is_ok().then_some(text)
        }
        "code" => quoted(messages, value).filter(|words| hear::is_code(words)),
        "phone" | "phone1" | "phone2" => {
            quoted(messages, value).filter(|words| hear::is_phone(&words.replace(' ', "")))
        }
        _ => quoted(messages, value),
    }
}

/// True for a box that is filled by the name of a record.
fn is_record(kind: FieldKind) -> bool {
    !matches!(
        kind,
        FieldKind::Text
            | FieldKind::Money
            | FieldKind::Number
            | FieldKind::Date
            | FieldKind::Choice
            | FieldKind::Flag
    )
}

/// Fills a record box by its name. A number beside the name is never taken as the amount: the
/// amount comes only through `q.n`.
fn read_record(
    run: &Run<'_>,
    card: &mut CardState,
    key: &str,
    words: &str,
) -> Result<Read, ServiceError> {
    let empty = card.has("amount") && card.text("amount").is_empty();
    let read = engine::read_into(run, card, key, words)?;
    let beside = card
        .fields
        .iter()
        .any(|f| f.key == "amount" && !f.text.is_empty() && f.source == FieldSource::Question);
    if empty && beside {
        card.set("amount", "", FieldSource::Card);
    }
    Ok(read)
}

/// True when a message names a day that is not today, or one the app cannot read.
fn other_day(run: &Run<'_>, message: &str) -> bool {
    !message.contains(['?', '؟'])
        && hear::day_of_words(message).is_some_and(|day| {
            day.and_then(|day| edit::date_of(run, day))
                .is_none_or(|date| date.to_iso() != run.today_iso)
        })
}

/// The kind box of the shared خرچہ card says what the action already says.
fn expense_kind(action: DraftAction) -> Option<&'static str> {
    match action {
        DraftAction::ShopExpense => Some("shop"),
        DraftAction::PersonalExpense => Some("partner"),
        DraftAction::PersonalReturn => Some("partner_return"),
        DraftAction::PayableKhataPayment => Some("payable_khata"),
        _ => None,
    }
}

/// The order the boxes are filled in: choices change which boxes count, a record fills others, and
/// an amount button reads the record.
fn rank(kind: FieldKind) -> u8 {
    match kind {
        FieldKind::Choice | FieldKind::Flag => 0,
        FieldKind::Text | FieldKind::Date => 2,
        FieldKind::Money | FieldKind::Number => 3,
        _ => 1,
    }
}

/// Marks a box as filled from the Owner's words.
fn from_words(card: &mut CardState, key: &str) {
    let text = card.text(key).to_owned();
    card.set(key, &text, FieldSource::Question);
}

/// A date the Owner typed, as `YYYY-MM-DD`.
fn typed_date(run: &Run<'_>, messages: &[&str], value: &str) -> Option<String> {
    let words = quoted(messages, value)?;
    let day = hear::day_of_words(&words)??;
    edit::date_of(run, day).map(|date| date.to_iso())
}

/// The day of the entry, read from the question. A day the app cannot read leaves the box empty, so
/// the Owner gives it: a wrong day is never filled in for him.
fn day_into(
    run: &Run<'_>,
    env: &Env<'_>,
    card: &mut CardState,
    models: Option<&str>,
    before: Option<&str>,
) {
    let date = match hear::day_of_words(env.question) {
        Some(day) => day.and_then(|day| edit::date_of(run, day)),
        // The model saw a day the app's words do not have ("5 October").
        None if models.is_some_and(|v| !v.is_empty() && v != run.today_iso && v != "today") => None,
        // The message before named another day, and this one may be the rest of it.
        None if before.is_some_and(|message| other_day(run, message)) => None,
        None => return,
    };
    match date {
        Some(date) => card.set("date", &date.to_iso(), FieldSource::Question),
        None => card.set("date", "", FieldSource::Card),
    };
}

/// Puts the model's choice of words into a new card. Returns the name that is not in the books, as
/// the app's own reader does, so the voucher can come back once the account is made.
fn fill(
    run: &Run<'_>,
    env: &Env<'_>,
    messages: &[&str],
    card: &mut CardState,
    given: &[Given],
    before: Option<&str>,
) -> Result<Option<String>, ServiceError> {
    if let Some(word) = expense_kind(card.action)
        && card.has("kind")
    {
        card.set("kind", word, FieldSource::Question);
    }
    if card.has("opening_side")
        && let Some(side) = hear::opening_side_of(env.question)
    {
        card.set("opening_side", side, FieldSource::Question);
    }
    let mut boxes: Vec<(&'static FieldSpec, &str)> = given
        .iter()
        .filter_map(|g| card.spec(&g.key).map(|spec| (spec, g.value.trim())))
        .collect();
    boxes.sort_by_key(|(spec, _)| rank(spec.kind));
    let mut unknown = None;
    let mut models_day = None;
    for (spec, value) in boxes {
        let key = spec.key;
        match spec.kind {
            FieldKind::Choice => {
                let decided =
                    key == "opening_side" || (key == "kind" && expense_kind(card.action).is_some());
                if !decided
                    && said_choice(key, env.question) == Some(value)
                    && engine::apply_choice(run, card, key, value)
                {
                    from_words(card, key);
                }
            }
            // A yes or no that changes the books (take it off the balance) stays his to tick.
            FieldKind::Flag => {}
            FieldKind::Money | FieldKind::Number => {
                let button = hear::button_of(env.question);
                if key == "amount" && value == BUTTON && button.is_some() {
                    let oldest = button == Some(hear::AmountButton::Oldest);
                    phase_b::fill_button_amount(run, card, oldest)?;
                } else if let Some(number) = owners_number(env, value)
                    // "3 din pehle" and "2 saal" are no amount and no count of a box. Only the value
                    // of a rule takes a percent ("6%").
                    .filter(|q| {
                        matches!(q.unit, NumberUnit::Plain | NumberUnit::Amount)
                            || (q.unit == NumberUnit::Percent && key == "value")
                    })
                {
                    engine::read_into(run, card, key, &number.text)?;
                }
            }
            FieldKind::Date if key == "date" => models_day = Some(value),
            FieldKind::Date => {
                match typed_date(run, messages, value) {
                    Some(date) => card.set(key, &date, FieldSource::Question),
                    None => card.set(key, "", FieldSource::Card),
                };
            }
            FieldKind::Text => {
                if let Some(words) = typed_text(env, messages, key, value) {
                    engine::read_into(run, card, key, &words)?;
                }
            }
            _ => {
                if let Some(words) = quoted(messages, value) {
                    match read_record(run, card, key, &words)? {
                        Read::Filled => from_words(card, key),
                        Read::NotFound if key == phase_b::party_key(card.action) => {
                            unknown = Some(hear::strip_numbers(&words));
                        }
                        Read::NotFound | Read::Asked | Read::Unreadable => {}
                    }
                }
            }
        }
    }
    if card.has("date") {
        day_into(run, env, card, models_day, before);
    }
    Ok(unknown)
}

/// What the call says must change in a saved entry, from the Owner's words only.
fn said_of(
    run: &Run<'_>,
    env: &Env<'_>,
    messages: &[&str],
    action: DraftAction,
    given: &[Given],
    named: &[i64],
) -> hear::Said {
    let mut said = hear::Said {
        date_change: hear::says_date_change(env.question),
        ..hear::Said::default()
    };
    for g in given {
        let Some(spec) = keys::fields_of(action).iter().find(|s| s.key == g.key) else {
            continue;
        };
        let value = g.value.trim();
        match spec.kind {
            FieldKind::Money | FieldKind::Number => {
                let Some(number) = owners_number(env, value) else {
                    continue;
                };
                // The number or amount that names the entry is not its new value.
                if number.unit != NumberUnit::Percent && named.contains(&number.number) {
                    continue;
                }
                if !matches!(spec.key, "amount" | "value") {
                    said.boxes.push((spec.key, number.text));
                    continue;
                }
                match (number.unit, number.bps) {
                    (NumberUnit::Percent, Some(bps)) if spec.key == "value" => {
                        said.value = Some(hear::percent_text(bps));
                        said.percent = true;
                    }
                    (NumberUnit::Plain | NumberUnit::Amount, _) => {
                        said.value = Some(number.number.to_string());
                    }
                    _ => {}
                }
            }
            // The date of a saved entry never changes (PRD FR-7.96): asking for it is refused.
            FieldKind::Date if spec.key == "date" => said.date_change = true,
            FieldKind::Date => {
                if let Some(date) = typed_date(run, messages, value) {
                    said.boxes.push((spec.key, date));
                }
            }
            FieldKind::Choice => {
                if said_choice(spec.key, env.question) == Some(value) {
                    said.boxes.push((spec.key, value.to_owned()));
                }
            }
            // A yes or no that changes the books stays his to tick, on a saved entry too.
            FieldKind::Flag => {}
            kind => {
                if let Some(mut words) = typed_text(env, messages, spec.key, value) {
                    if is_record(kind) && kind != FieldKind::Lot {
                        words = hear::strip_numbers(&words);
                    }
                    said.boxes.push((spec.key, words));
                }
            }
        }
    }
    said
}

/// Which kind of record of the انڈکس an action names, for an edit found by its name.
fn record_target(action: DraftAction) -> Option<hear::Target> {
    use DraftAction as A;
    Some(match action {
        A::Account | A::MoneyLentPerson | A::Khata | A::AgentShop => hear::Target::Account,
        A::Item
        | A::Packing
        | A::City
        | A::Store
        | A::ExpenseHead
        | A::Adda
        | A::Marka
        | A::Narration
        | A::Staff => hear::Target::List(action),
        A::CommissionRule => hear::Target::Rule,
        _ => return None,
    })
}

/// An edit: of an entry `find_entry` returned, or of an انڈکس record named by the Owner. The app
/// opens only a single match; several are asked of the Owner, never picked by the model.
fn change(
    run: &Run<'_>,
    env: &Env<'_>,
    state: &State,
    conv: &Conversation,
    action: DraftAction,
    entry: &str,
    given: &[Given],
) -> Result<Prepared, ServiceError> {
    let messages = owners_messages(conv, env.question);
    // Only a search of this question: its `q.n` numbers are the ones the Owner wrote now.
    let searched = state
        .find(entry)
        .filter(|r| r.tool == find::TOOL && r.turn == state.turn);
    // The numbers that name the entry: those of the search, and those the app's own reader takes
    // for its number or its amount now.
    let mut named: Vec<i64> = Vec::new();
    for key in ["number", "amount_ref"] {
        match searched.and_then(|r| r.input.get(key)) {
            Some(Value::String(path)) => {
                named.extend(find::owners_number(env, path).map(|q| q.number));
            }
            Some(Value::Number(n)) => named.extend(n.as_i64()),
            _ => {}
        }
    }
    if let Some(request) = hear::hear_edit(env.question) {
        named.extend(request.number);
        named.extend(request.old_amount);
    }
    let said = said_of(run, env, &messages, action, given, &named);
    let finished = if let Some(result) = searched {
        let found = match find::again(env, state, &result.input) {
            Ok(find::Entries::Found(found)) => found,
            Ok(find::Entries::Locked) => return Ok(Prepared::Locked),
            Err(_) => return Ok(wrong(ENTRY, "call find_entry again", Vec::new())),
        };
        let mut refs: Vec<DraftEntryRef> = found.into_iter().map(|(entry, _)| entry).collect();
        let other = refs.first().map(|r| r.action);
        refs.retain(|r| r.action == action);
        if let (true, Some(other)) = (refs.is_empty(), other) {
            return Ok(wrong(
                "action",
                "the entry found is of another kind: call again with this action",
                vec![other.word().to_owned()],
            ));
        }
        // A search by kind or day alone names no entry of his: he is asked, even for one match.
        let named_by_him = ["number", "amount_ref", "party_ref"]
            .iter()
            .any(|key| result.input.get(*key).is_some_and(|v| !v.is_null()));
        match refs.as_slice() {
            [] => edit::no_such_entry(),
            [one] if named_by_him => edit::open_entry(run, &conv.id, one, &said)?,
            _ => edit::which_one(run, &conv.id, refs, &said)?,
        }
    } else if let Some(target) = record_target(action) {
        let words = quoted(&messages, entry).unwrap_or_default();
        let request = hear::EditRequest {
            target,
            number: None,
            day: None,
            old_amount: None,
            words: words.split_whitespace().map(str::to_owned).collect(),
            said,
        };
        edit::open(run, &conv.id, &request, env.question)?
    } else {
        return Ok(wrong(
            ENTRY,
            "call find_entry first, then give the id of its result, such as r1",
            Vec::new(),
        ));
    };
    Ok(Prepared::Card(Box::new(finished)))
}

fn new_entry(
    run: &Run<'_>,
    env: &Env<'_>,
    conv: &Conversation,
    action: DraftAction,
    given: &[Given],
) -> Result<Prepared, ServiceError> {
    let messages = owners_messages(conv, env.question);
    let no_name = !given
        .iter()
        .any(|g| matches!(g.key.as_str(), "name_ur" | "name_en"));
    let before = conv.turns.last().map(|turn| turn.question.as_str());
    let finished = engine::open_with(run, &conv.id, action, no_name, |card| {
        fill(run, env, &messages, card, given, before)
    })?;
    Ok(Prepared::Card(Box::new(finished)))
}

/// The entries of a call, or what is wrong with it.
fn rows_of(args: &Value) -> Result<Vec<Row>, Prepared> {
    let Ok(input) = Input::deserialize(args) else {
        return Err(wrong(
            "entries",
            "a list of entries, each an action and a list of fields with a key and a value",
            Vec::new(),
        ));
    };
    if input.entries.is_empty() || input.entries.len() > MAX_LIST_ROWS {
        return Err(wrong("entries", "1 to 30 entries", Vec::new()));
    }
    let mut rows = Vec::new();
    for asked in input.entries {
        let Some(action) = DraftAction::ALL
            .into_iter()
            .find(|a| a.word() == asked.action)
        else {
            let words = DraftAction::ALL.into_iter().map(|a| a.word().to_owned());
            return Err(wrong("action", "not a kind of entry", words.collect()));
        };
        let (entry, given): (Vec<Given>, Vec<Given>) =
            asked.fields.into_iter().partition(|g| g.key == ENTRY);
        let known = keys::fields_of(action);
        if given.iter().any(|g| known.iter().all(|s| s.key != g.key)) {
            let words = known
                .iter()
                .map(|s| s.key.to_owned())
                .chain([ENTRY.to_owned()]);
            return Err(wrong("key", "not a box of this entry", words.collect()));
        }
        rows.push(Row {
            action,
            entry: entry.first().map(|g| g.value.trim().to_owned()),
            given,
        });
    }
    Ok(rows)
}

/// Several entries of one message (PRD FR-7.101): one list card, a row for each entry. Each row's
/// boxes go through the same checks as one card (`fill`), and its card is its own.
fn several(
    run: &Run<'_>,
    env: &Env<'_>,
    conv: &Conversation,
    rows: &[Row],
) -> Result<Prepared, ServiceError> {
    // Only the vouchers with a party and an amount can be rows (plan 113 Section 5.3).
    if rows.iter().any(|row| !list::is_row_action(row.action)) {
        let allowed = list::ROW_ACTIONS.iter().map(|a| a.word().to_owned());
        return Ok(wrong(
            "action",
            "a list holds only these entries",
            allowed.collect(),
        ));
    }
    if rows
        .iter()
        .any(|row| against_his_words(row.action, env.question))
    {
        return Ok(wrong(
            "action",
            "the Owner's words say this money went the other way: read them again",
            Vec::new(),
        ));
    }
    let messages = owners_messages(conv, env.question);
    let before = conv.turns.last().map(|turn| turn.question.as_str());
    let mut built = Vec::new();
    for row in rows {
        built.push(engine::build_card(run, &conv.id, row.action, |card| {
            fill(run, env, &messages, card, &row.given, before)
        })?);
    }
    Ok(Prepared::Card(Box::new(list::open_model(
        run,
        &conv.id,
        env.question,
        built,
    )?)))
}

/// Runs one call of `prepare_entry`.
///
/// # Errors
/// Any [`ServiceError`] of reading the books or of opening the card.
pub(crate) fn call(
    run: &Run<'_>,
    env: &Env<'_>,
    state: &State,
    conv: &Conversation,
    args: &Value,
) -> Result<Prepared, ServiceError> {
    let rows = match rows_of(args) {
        Ok(rows) => rows,
        Err(prepared) => return Ok(prepared),
    };
    let Some(first) = rows.first() else {
        return Ok(wrong("entries", "1 to 30 entries", Vec::new()));
    };
    // A cancel or a delete is never prepared, whatever the model calls (PRD FR-7.96). Closing a
    // garden has a card of its own.
    if rows
        .iter()
        .any(|row| row.action != DraftAction::GardenClose)
        && let Some(refusal) = never(env.question, None)
    {
        let mut finished = edit::refused(refusal.error, None);
        finished.finish_reason = Some("tool_calls".to_owned());
        return Ok(Prepared::Card(Box::new(finished)));
    }
    let capital = rows
        .iter()
        .any(|row| matches!(row.action, DraftAction::CapitalIn | DraftAction::CapitalOut));
    if capital && env.partner_locked {
        return Ok(Prepared::Locked);
    }
    // "galat tha", "badal do": the Owner asks to change an entry that exists. A new entry card for it,
    // saved, would post the money twice, so the model must find the entry first.
    // Also the words with no "edit" in them: "akram ki wasooli ko 3000 kar do", "10000 wali wasooli",
    // "wasooli number 1 ko 3000 kar do" (the reader of edits knows their shape).
    if (hear::says_edit(env.question) || hear::hear_edit(env.question).is_some())
        && rows
            .iter()
            .any(|row| row.entry.is_none() && row.action != DraftAction::GardenClose)
    {
        return Ok(wrong(
            ENTRY,
            "the Owner asks to change an entry that exists: find it with find_entry, then give it here",
            Vec::new(),
        ));
    }
    let mut prepared = if rows.len() > 1 {
        if rows.iter().any(|row| row.entry.is_some()) {
            return Ok(wrong(
                ENTRY,
                "a change to a saved entry goes alone",
                Vec::new(),
            ));
        }
        several(run, env, conv, &rows)?
    } else if let Some(entry) = &first.entry {
        change(run, env, state, conv, first.action, entry, &first.given)?
    } else if against_his_words(first.action, env.question) {
        return Ok(wrong(
            "action",
            "the Owner's words say this money went the other way: read them again",
            Vec::new(),
        ));
    } else {
        new_entry(run, env, conv, first.action, &first.given)?
    };
    if let Prepared::Card(finished) = &mut prepared {
        finished.finish_reason = Some("tool_calls".to_owned());
    }
    Ok(prepared)
}
