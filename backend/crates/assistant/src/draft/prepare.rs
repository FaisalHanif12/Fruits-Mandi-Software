//! The model's `prepare_entry` (plan 114 Section 18, PRD FR-7.94, FR-7.101, Code Standards Q2, Q12,
//! M14).
//!
//! The model fills one small frame for each entry: who, the amount, which way the money went, and
//! only what the Owner said besides (`frame`). It does not pick the entry: the app does, from the
//! books (`decide`). It writes nothing. No value of the model's is taken on trust:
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
//! Example: for "bhai akram wale se 5000 aaye hain" the model calls `{"entries": [{"who": "akram",
//! "amount": "q.n1", "direction": "took", ...}]}`, and the app opens a وصولی for a buyer.

use mandi_services::core::error::{ErrorCode, ErrorValue, FieldError};
use mandi_services::core::money::parse_weight;
use mandi_services::domain::figures::{NumberUnit, QuestionNumber};
use mandi_services::{ServiceError, accounts, figures};
use serde_json::{Value, json};

use super::decide::{self, Decision};
use super::engine::{self, Found, Read};
use super::frame::{self, Direction, Frame, Kind, Step};
use super::keys::{self, FieldKind, FieldSpec};
use super::state::CardState;
use super::{
    DraftAction, DraftEntryRef, DraftField, DraftMode, EditRefusal, FieldSource, edit, find, hear,
    list, phase_b, resolve,
};
use crate::answer::{EntryRoute, EntryScreen};
use crate::conversation::Conversation;
use crate::run::{Finished, Run};
use crate::tools::{self, Env, State, Stop, ToolError};

/// The name of the tool.
pub const TOOL: &str = "prepare_entry";

/// The field that names the saved entry or record an edit is for.
const ENTRY: &str = "entry";

/// The word that asks for the screen's own helper amount.
const BUTTON: &str = "pura";

/// One box the frame fills.
struct Given {
    key: String,
    value: String,
}

/// One entry of a call, as the model heard it.
struct Row {
    frame: Frame,
    /// The card the app picked for a new entry (plan 114 18.1 B). `None` for a change, which takes
    /// the kind of what it changes.
    new: Option<DraftAction>,
}

fn given_of(env: &Env<'_>, frame: &Frame, action: DraftAction) -> Vec<Given> {
    frame::boxes(env, frame, action)
        .into_iter()
        .map(|(key, value)| Given { key, value })
        .collect()
}

/// True when the app itself reads the message as a write, in any tense ("ehsan ko kal 5000 diye
/// thay" is a write too): an amount with a name, or a word that asks to write. A question is never
/// one. The model's first call for such a message is forced to `prepare_entry`.
pub(crate) fn is_a_write(text: &str) -> bool {
    !hear::asks_for_real(text)
        && !hear::says_not_done(text)
        && (super::engine::is_for_model(text)
            || super::decide::adds_to_a_khata(text)
            || hear::tells_money_with_amount(text)
            || hear::tells_a_short_write(text)
            // "ans ka pura baqaya wasool ho gaya": no number, but a whole balance received.
            || (hear::button_of(text).is_some()
                && (hear::says_receipt(text)
                    || hear::says_payment(text)
                    || hear::says_advance(text))))
}

/// A write clear enough to force the model's first call to `prepare_entry` (plan 114 18.5): a record
/// of the books or a word of a kind of entry is in the words, and with it an amount or a verb that
/// writes. "asdkj qwe 123", "partner share 60 40 kar do" and "ans ka khata band kar do" are not: the
/// model answers them in words, and a call it makes with nothing in it is refused.
pub(crate) fn is_a_clear_write(run: &Run<'_>, text: &str) -> bool {
    if !is_a_write(text) {
        return false;
    }
    let amount = !figures::question_numbers(&hear::money_words(text)).is_empty();
    let kind = hear::names_a_kind(text);
    (kind && (amount || hear::writes_without_amount(text)))
        || (amount && engine::record_in(run, text).is_some())
        || decide::adds_to_a_khata(text)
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

/// What the question log keeps of a call: its fixed words and the names of what was given, never
/// what was in them.
pub(crate) fn log_line(args: &Value, error: Option<&str>) -> Value {
    let mut line = json!({"tool": TOOL, "input": {"entries": frame::log_of(args)}});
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

/// The model wrote an item in another script ("کیلا" for "kela"): it is taken only when a word of the
/// Owner's own message finds the very same record. Two roads to one record, never a guess (RU-S07).
fn word_for_same_record(
    run: &Run<'_>,
    card: &CardState,
    key: &str,
    value: &str,
    messages: &[&str],
) -> Result<Option<String>, ServiceError> {
    let line_item = key
        .strip_prefix('l')
        .and_then(|rest| rest.strip_suffix("_item"))
        .is_some_and(|line| line.parse::<u8>().is_ok());
    if !(key == "item" || line_item) || value.is_empty() {
        return Ok(None);
    }
    let mut probe = card.clone();
    if !matches!(
        engine::read_into(run, &mut probe, key, value)?,
        Read::Filled
    ) {
        return Ok(None);
    }
    let wanted = probe.text(key).to_owned();
    for message in messages {
        for word in message.split_whitespace() {
            let word = word.trim_matches(|c: char| !c.is_alphanumeric());
            if word.chars().count() < 3 || word.chars().any(|c| c.is_ascii_digit()) {
                continue;
            }
            let mut other = card.clone();
            if matches!(engine::read_into(run, &mut other, key, word)?, Read::Filled)
                && other.text(key) == wanted
            {
                return Ok(Some(word.to_owned()));
            }
        }
    }
    Ok(None)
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
    } // "gahak banao, nahi nahi seller banao": what he settled on is the kind of the new account.
    if key == "kind"
        && let Some(role) = hear::role_after_take_back(question)
    {
        return Some(role);
    }
    hear::choice_of(key, question)
}

/// A name the model returned in the other script ("usman" came back as "عثمان", plan 114 S02,
/// PRD FR-7.94): his own word for the same record. Both sides must be exact. The model's name is a
/// whole name of one record, and his word is a whole word of that record's name in the other script.
/// A near name is never taken: the card asks.
fn in_his_script(
    run: &Run<'_>,
    card: &CardState,
    key: &str,
    value: &str,
    messages: &[&str],
) -> Result<Option<String>, ServiceError> {
    let mut probe = card.clone();
    if !matches!(
        engine::read_into(run, &mut probe, key, value)?,
        Read::Filled
    ) {
        return Ok(None);
    }
    let wanted = probe.text(key).to_owned();
    let names = names_of(run, &wanted);
    let whole = |text: &str| {
        let typed = engine::name_words(text);
        !typed.is_empty()
            && names
                .iter()
                .any(|own| typed.iter().all(|word| own.contains(word)))
    };
    if !whole(value) {
        return Ok(None);
    }
    for message in messages {
        let words: Vec<&str> = message
            .split_whitespace()
            .map(|word| word.trim_matches(|c: char| !c.is_alphanumeric()))
            .collect();
        for len in (1..=3_usize).rev() {
            for part in words.windows(len) {
                let said = part.join(" ");
                if said.is_ascii() == value.is_ascii()
                    || part.iter().any(|w| w.chars().count() < 2)
                    || said.chars().any(|c| c.is_ascii_digit())
                    || !whole(&said)
                {
                    continue;
                }
                let mut other = card.clone();
                if matches!(
                    engine::read_into(run, &mut other, key, &said)?,
                    Read::Filled
                ) && other.text(key) == wanted
                {
                    return Ok(Some(said));
                }
            }
        }
    }
    Ok(None)
}

/// The words of the two names of an account (`a20`) or of a partner (`s2`), none for another key.
fn names_of(run: &Run<'_>, key: &str) -> Vec<Vec<String>> {
    let pair = if let Some(id) = key.strip_prefix('a').and_then(|id| id.parse::<i64>().ok()) {
        accounts::get(&run.snap, id)
            .ok()
            .map(|row| (row.name_ur, row.name_en))
    } else {
        engine::partner_options(run)
            .into_iter()
            .find(|option| option.key == key)
            .map(|option| (option.name.name_ur, option.name.name_en))
    };
    pair.map(|(ur, en)| vec![engine::name_words(&ur), engine::name_words(&en)])
        .unwrap_or_default()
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
        // The prompt says "q.n1 for a number": a phone he typed is the one phone of the message.
        "phone" | "phone1" | "phone2" => quoted(messages, value)
            .or_else(|| {
                let phones: Vec<String> = hear::tokens(env.question)
                    .into_iter()
                    .filter(|t| hear::is_phone(&t.raw))
                    .map(|t| t.raw)
                    .collect();
                (value.starts_with("q.n") && phones.len() == 1)
                    .then(|| phones.into_iter().next())
                    .flatten()
            })
            .filter(|words| hear::is_phone(&words.replace(' ', ""))),
        // A name is a name, never a sentence or a part of one that asks for something (W2).
        "name_ur" | "name_en" => quoted(messages, value).filter(|words| hear::can_be_a_name(words)),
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

/// The words of a story that are no day of an entry: "baqi kal" (the rest tomorrow) and "pehle ...
/// phir ..." (first, then). "pehle" alone is "before", an old day the app does not read.
fn without_the_rest_of_the_day(question: &str) -> String {
    let plain = |word: &str| -> String {
        word.trim_matches(|c: char| !c.is_alphanumeric())
            .to_lowercase()
    };
    let words: Vec<&str> = question.split_whitespace().collect();
    let then = words
        .iter()
        .any(|w| matches!(plain(w).as_str(), "phir" | "fir" | "baad" | "پھر" | "بعد"));
    let mut kept: Vec<&str> = Vec::new();
    let mut at = 0;
    while let Some(word) = words.get(at) {
        let rest = matches!(
            plain(word).as_str(),
            "baqi" | "baaqi" | "baki" | "باقی" | "بقیہ"
        );
        let day = words
            .get(at.saturating_add(1))
            .is_some_and(|next| matches!(plain(next).as_str(), "kal" | "parson" | "کل" | "پرسوں"));
        if rest && day {
            at = at.saturating_add(2);
        } else if then && matches!(plain(word).as_str(), "pehle" | "pehlay" | "پہلے") {
            at = at.saturating_add(1);
        } else {
            kept.push(word);
            at = at.saturating_add(1);
        }
    }
    kept.join(" ")
}

/// The day of the entry, read from the question. A day the app cannot read leaves the box empty, so
/// the Owner gives it: a wrong day is never filled in for him.
/// "parson" is two days back or two days ahead: with a word of the past (thi, hui, kiya) it is back.
fn parson_in_the_past(question: &str) -> bool {
    const PAST: [&str; 16] = [
        "thi", "tha", "the", "hui", "hua", "hue", "kiya", "kiye", "diya", "diye", "liya", "gaya",
        "gayi", "تھی", "تھا", "ہوئی",
    ];
    const FUTURE: [&str; 8] = ["ga", "gi", "ge", "گا", "گی", "گے", "karunga", "dunga"];
    let words = super::engine::name_words(question);
    let has = |list: &[&str]| {
        list.iter()
            .flat_map(|w| super::engine::name_words(w))
            .any(|w| words.contains(&w))
    };
    let parson = has(&["parson", "parso", "پرسوں"]);
    parson && has(&PAST) && !has(&FUTURE)
}

fn day_into(
    run: &Run<'_>,
    env: &Env<'_>,
    card: &mut CardState,
    models: Option<&str>,
    before: Option<&str>,
) {
    let date = match hear::day_of_words(&without_the_rest_of_the_day(env.question)) {
        // "parson ... hui thi": said in the past, it is the day before yesterday (RU-W39).
        Some(None) if parson_in_the_past(env.question) => {
            run.today.previous_day().and_then(|day| day.previous_day())
        }
        Some(day) => day.and_then(|day| edit::date_of(run, day)),
        // The model saw a day the app's words do not have ("5 October").
        None if models.is_some_and(|v| !v.is_empty() && v != run.today_iso && v != "today") => None,
        // The message before named another day, and this one may be the rest of it.
        None if before.is_some_and(|message| other_day(run, message)) => None,
        None => return,
    };
    match date {
        Some(date) => card.set("date", &date.to_iso(), FieldSource::Question),
        None => {
            // The day cannot be read: the card asks "کس تاریخ کی؟" (plan 114 S13).
            if !card.needs.iter().any(|key| key == "date") {
                card.needs.push("date".to_owned());
            }
            card.set("date", "", FieldSource::Card)
        }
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
    // A garden or a trip the Owner named that matched none.
    let mut no_venture = None;
    for (spec, value) in boxes {
        let key = spec.key;
        match spec.kind {
            FieldKind::Choice => {
                let decided =
                    key == "opening_side" || (key == "kind" && expense_kind(card.action).is_some());
                // His words win over the model's value: the model said "cash", he said "tankhwah se".
                if !decided
                    && let Some(word) = said_choice(key, env.question)
                    && engine::apply_choice(run, card, key, word)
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
                if let Some(mut words) = typed_text(env, messages, key, value) {
                    // A new garden is named as the app's own reader names it.
                    if card.action == DraftAction::GardenNew && matches!(key, "name_ur" | "name_en")
                    {
                        words = super::phase_c::garden_name(&words);
                    }
                    engine::read_into(run, card, key, &words)?;
                }
            }
            _ => {
                // "freight wala" for his "freight wale": without the words around a name, the rest
                // is still his own (RU-K08).
                let typed = quoted(messages, value).or_else(|| {
                    resolve::without_decor(value).and_then(|short| quoted(messages, &short))
                });
                let said = match typed {
                    Some(words) => Some(words),
                    None => match match word_for_same_record(run, card, key, value, messages)? {
                        Some(words) => Some(words),
                        None => in_his_script(run, card, key, value, messages)?,
                    } {
                        Some(words) => Some(words),
                        // The model wrote the Owner's word in Urdu letters ("ایشن" for "eshan"): his
                        // own spelling is read, and asked with the close names when it is no record.
                        None if key == phase_b::party_key(card.action)
                            && engine::is_voucher(card.action)
                            && let Some(own) = super::close::own_word_for(run, value, messages) =>
                        {
                            Some(own)
                        }
                        // A party the model wrote in another script ("اشان" for "eshan") is never
                        // read as a record. When it is close to some, the card asks which he meant
                        // and offers those names (BK-M05).
                        None if key == phase_b::party_key(card.action)
                            && engine::is_voucher(card.action) =>
                        {
                            if unknown.is_none() && !super::close::names(run, value).is_empty() {
                                unknown = Some(hear::strip_numbers(value));
                            }
                            None
                        }
                        None => None,
                    },
                };
                if let Some(words) = said.filter(|w| !hear::is_only_side_word(w)) {
                    if key == list::named_box(card.action) {
                        card.party_words = Some(hear::strip_numbers(&words));
                    }
                    match read_record(run, card, key, &words)? {
                        Read::Filled => from_words(card, key),
                        Read::NotFound if key == phase_b::party_key(card.action) => {
                            unknown = Some(hear::strip_numbers(&words));
                        }
                        // A garden or a trip that matched none is "unreadable" to its own reader.
                        Read::NotFound | Read::Unreadable => no_venture = Some((key, words)),
                        Read::Asked => {}
                    }
                }
            }
        }
    }
    // A choice his words make that the model left out ("akram ko munshi rakh lo": the job).
    let open: Vec<&'static str> = card
        .fields
        .iter()
        // A box the app filled with its default may be changed by his words ("tankhwah se": salary).
        .filter(|f| f.text.is_empty() || f.source == FieldSource::AppDefault)
        .filter_map(|f| card.spec(&f.key))
        .filter(|spec| spec.kind == FieldKind::Choice)
        .map(|spec| spec.key)
        .filter(|key| !given.iter().any(|g| g.key == *key))
        .filter(|key| !matches!(*key, "opening_side" | "kind" | "source"))
        .collect();
    for key in open {
        if let Some(word) = said_choice(key, env.question)
            && card.text(key) != word
            && engine::apply_choice(run, card, key, word)
        {
            from_words(card, key);
        }
    }
    // Last, since a box read after it would drop its buttons and take the only open one.
    if let Some((key, words)) = no_venture {
        super::phase_c::unknown_venture(run, card, key, &words)?;
    }
    if card.has("date") {
        day_into(run, env, card, models_day, before);
    }
    // A voucher's party in no account was marked "not found" as it was read: the Owner's words for
    // it stay on the row (plan 114 C3).
    if unknown.is_none()
        && let Some((key, words)) = &card.not_found
        && key.as_str() == phase_b::party_key(card.action)
    {
        unknown = Some(hear::strip_numbers(words));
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
                // As on a new card: "3 din" and "2 saal" are no new value of any box.
                let Some(number) = owners_number(env, value).filter(|q| {
                    matches!(q.unit, NumberUnit::Plain | NumberUnit::Amount)
                        || (q.unit == NumberUnit::Percent && spec.key == "value")
                }) else {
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

/// The record of the انڈکس a change by name is of: the kind he named, or a khata, which is what is
/// changed when no kind is said and no amount is given.
fn record_of(
    run: &Run<'_>,
    env: &Env<'_>,
    frame: &Frame,
) -> Result<Option<(DraftAction, hear::Target)>, ServiceError> {
    let action = match frame.kind {
        Kind::Unnamed if frame.amount.is_empty() => DraftAction::Account,
        Kind::Account => DraftAction::Account,
        _ => match decide::decide(run, env.question, frame)? {
            Decision::Entry(action) => action,
            Decision::Stop(_) | Decision::FormOnly(_) => return Ok(None),
        },
    };
    Ok(record_target(action).map(|target| (action, target)))
}

/// True when the search names an entry by its number or its day.
fn names_a_day_or_number(input: &Value) -> bool {
    ["number", "date"]
        .iter()
        .any(|key| input.get(*key).is_some_and(|v| !v.is_null() && v != ""))
}

/// An edit: of an entry `find_entry` returned, or of an انڈکس record named by the Owner. The app
/// opens only a single match; several are asked of the Owner, never picked by the model.
fn change(
    run: &Run<'_>,
    env: &Env<'_>,
    state: &State,
    conv: &Conversation,
    frame: &Frame,
) -> Result<Prepared, ServiceError> {
    let messages = owners_messages(conv, env.question);
    let entry = frame.entry.as_str();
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
    let said = |action| {
        let given = given_of(env, frame, action);
        said_of(run, env, &messages, action, &given, &named)
    };
    let finished = if let Some(result) = searched {
        let found = match find::again(env, state, &result.input) {
            Ok(find::Entries::Found(found)) => found,
            Ok(find::Entries::Locked) => return Ok(Prepared::Locked),
            Err(_) => return Ok(wrong(ENTRY, "call find_entry again", Vec::new())),
        };
        let mut refs: Vec<DraftEntryRef> = found.into_iter().map(|(entry, _)| entry).collect();
        // The kind he named narrows what the search found, when one of the entries is of it.
        if frame.kind != Kind::Unnamed
            && let Decision::Entry(kind) = decide::decide(run, env.question, frame)?
            && refs.iter().any(|r| r.action == kind)
        {
            refs.retain(|r| r.action == kind);
        }
        // A search by kind or day alone names no entry of his: he is asked, even for one match.
        let named_by_him = ["number", "amount_ref", "party_ref"]
            .iter()
            .any(|key| result.input.get(*key).is_some_and(|v| !v.is_null()));
        match refs.first().map(|r| r.action) {
            None => edit::no_such_entry(),
            Some(action) => match refs.as_slice() {
                [one] if named_by_him => edit::open_entry(run, &conv.id, one, &said(action))?,
                // The entry just saved in this conversation is the one meant, unless he named
                // another by its number or its day (RU-E27).
                _ => match edit::just_saved(run, &conv.id, &refs)?
                    .filter(|_| !names_a_day_or_number(&result.input))
                {
                    Some(one) => edit::open_entry(run, &conv.id, &one, &said(action))?,
                    None => edit::which_one(run, &conv.id, refs, &said(action))?,
                },
            },
        }
    } else if let Some((action, target)) = record_of(run, env, frame)? {
        let words = quoted(&messages, entry).unwrap_or_default();
        let request = hear::EditRequest {
            target,
            number: None,
            day: None,
            old_amount: None,
            words: words.split_whitespace().map(str::to_owned).collect(),
            said: said(action),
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

/// "wo 10k nahi 9k thi" said right after a save, with no name and no kind: the entry this
/// conversation just saved is the one he corrects, to the amount he says now (RU-E27). The model may
/// skip `find_entry`, so the app finds it by the first amount.
fn corrects_the_last_save(
    run: &Run<'_>,
    env: &Env<'_>,
    state: &State,
    conv: &Conversation,
    rows: &[Row],
) -> Result<Option<Prepared>, ServiceError> {
    let [row] = rows else {
        return Ok(None);
    };
    let [old, _new] = env.numbers else {
        return Ok(None);
    };
    if row.new.is_none()
        || !row.frame.who.is_empty()
        || row.frame.kind != Kind::Unnamed
        || !hear::corrects_an_amount(env.question)
        || !matches!(old.unit, NumberUnit::Plain | NumberUnit::Amount)
    {
        return Ok(None);
    }
    let Ok(find::Entries::Found(found)) = find::again(env, state, &json!({"amount_ref": "q.n1"}))
    else {
        return Ok(None);
    };
    let refs: Vec<DraftEntryRef> = found.into_iter().map(|(entry, _)| entry).collect();
    let Some(one) = edit::just_saved(run, &conv.id, &refs)? else {
        return Ok(None);
    };
    let messages = owners_messages(conv, env.question);
    let given = given_of(env, &row.frame, one.action);
    let said = said_of(run, env, &messages, one.action, &given, &[old.number]);
    let finished = edit::open_entry(run, &conv.id, &one, &said)?;
    Ok(Some(Prepared::Card(Box::new(finished))))
}

fn new_entry(
    run: &Run<'_>,
    env: &Env<'_>,
    conv: &Conversation,
    action: DraftAction,
    frame: &Frame,
) -> Result<Prepared, ServiceError> {
    new_entry_with(run, env, conv, action, frame, None)
}

/// A new card. `then` is the action of the next entry of the same message, when it holds several:
/// the card carries it, and the next card comes back once this one is saved. With a `then` the
/// message's other amounts are in the other cards, so the check of the amounts is done by the caller.
fn new_entry_with(
    run: &Run<'_>,
    env: &Env<'_>,
    conv: &Conversation,
    action: DraftAction,
    frame: &Frame,
    then: Option<DraftAction>,
) -> Result<Prepared, ServiceError> {
    let messages = owners_messages(conv, env.question);
    // Goods of a trip with no word for what happened to them: the card of the purchase is made and
    // the other two types are kept beside it, so the one question is the type (RU-T21).
    let goods_only = action == DraftAction::TripCost
        && frame.kind == Kind::Safar
        && frame.step == Step::None
        && frame.direction == Direction::None
        && frame.amount.is_empty()
        && frame.words.iter().any(|(key, _)| key == "qty");
    let action = if goods_only {
        DraftAction::TripPurchase
    } else {
        action
    };
    let given = given_of(env, frame, action);
    let no_name = !given
        .iter()
        .any(|g| matches!(g.key.as_str(), "name_ur" | "name_en"));
    let before = conv.turns.last().map(|turn| turn.question.as_str());
    let finished = engine::open_with(run, &conv.id, action, no_name, |card| {
        let unknown = fill(run, env, &messages, card, &given, before)?;
        // The partners and shares he named ("adnan 60 usman 40") are read by the app's own reader.
        if matches!(action, DraftAction::GardenNew | DraftAction::TripNew) {
            // The rows of the partners are made first, so the words find their rows.
            super::phase_c::prepare(run, card)?;
            let _ = super::phase_c::chat(run, card, env.question);
            super::phase_c::take_default_shares(run, card)?;
        }
        decide::after_fill(run, card, env.question, frame);
        hold_to_his_words(card, env);
        head_not_found(run, card, frame);
        if then.is_some() {
            card.then = then;
        }
        if goods_only {
            for (value, other) in [
                ("trip_sale", DraftAction::TripOtherSale),
                ("trip_write_off", DraftAction::TripWriteOff),
            ] {
                let given = given_of(env, frame, other);
                let (built, _) = engine::build_card(run, &conv.id, other, |made| {
                    let unknown = fill(run, env, &messages, made, &given, before)?;
                    decide::after_fill(run, made, env.question, frame);
                    hold_to_his_words(made, env);
                    Ok(unknown)
                })?;
                card.alternates.push((value, built));
            }
        }
        // "pura baqaya wasool ho gaya": the helper button the words ask for fills the amount, the
        // same way as on the screen (rule W7). It is read from the books, never typed by the model.
        if let Some(button) = hear::button_of(env.question)
            && matches!(
                action,
                DraftAction::Receipt | DraftAction::Payment | DraftAction::Advance
            )
            && card.text("amount").is_empty()
        {
            phase_b::fill_button_amount(run, card, button == hear::AmountButton::Oldest)?;
        }
        // A partner named with no way the money went holds his key in the party box: he is no name
        // that is missing from the books.
        Ok(unknown.filter(|_| !card.text("party").starts_with('s')))
    })?;
    // A card with an entry waiting behind it ("naya banda ... udhar lena hai 5000": the person now,
    // the loan next) holds that entry's numbers in the waiting boxes (plan 114 Section 21).
    let waiting: Vec<String> = finished
        .draft
        .as_ref()
        .filter(|draft| draft.then.is_some())
        .and_then(|_| run.d.runtime.pending_of(&conv.id))
        .map(|pending| {
            pending
                .fields
                .into_iter()
                .map(|(_, text, _)| text)
                .collect()
        })
        .unwrap_or_default();
    // Every amount he said is in a box, or the model is told once and the same number lost again
    // goes on the card as a note (G1, plan 114 point 25).
    let mut finished = finished;
    if then.is_none()
        && let Some(draft) = &finished.draft
    {
        let asked = asking_boxes(
            draft
                .fields
                .iter()
                .map(|f| (f.key.as_str(), f.text.as_str())),
        );
        let lost = unaccounted(
            env.numbers,
            &owes_no_box(env.question, env.numbers.len())
                .into_iter()
                .chain(asked_freight_places(env.question, &draft.missing))
                .chain(stated_total(env, frame, &draft.fields))
                .collect::<Vec<_>>(),
            &measured_places(
                env.question,
                env.numbers,
                std::iter::once(draft.fields.as_slice()),
            ),
            number_texts(draft.action, &draft.fields).chain(waiting.iter().map(String::as_str)),
        );
        let (lost, excused) = split_asked(lost, asked);
        let draft_id = draft.draft_id.clone();
        if !excused.is_empty() && !excuse_lost(run, &mut finished, notes_of(env.question, &excused))
        {
            run.d.runtime.take_card(&draft_id);
            return Ok(lost_amount(
                &excused.iter().map(|(_, n)| n).collect::<Vec<_>>(),
            ));
        }
        if !lost.is_empty() {
            let numbers: Vec<QuestionNumber> = lost.iter().map(|(_, n)| n.clone()).collect();
            match settle_lost(run, env, lost) {
                Err(refusal) => {
                    run.d.runtime.take_card(&draft_id);
                    return Ok(refusal);
                }
                Ok(notes) => {
                    if !note_lost(run, &mut finished, notes) {
                        // No card to carry the note: the card is not shown without it.
                        run.d.runtime.take_card(&draft_id);
                        return Ok(lost_amount(&numbers.iter().collect::<Vec<_>>()));
                    }
                }
            }
        }
    }
    Ok(Prepared::Card(Box::new(finished)))
}

/// `hear::hold_to_words`, then one box for one number: a freight or labour he said once is held or
/// asked by ONE box of the card. The same number in the box of a second line is dropped, and when
/// more boxes of a cost ask than he said numbers for it, none asks: the number is told to the model
/// and put on the note. Else he could type it in two lines and pay it twice (lead's order, "one card
/// asking two lines for one number").
fn hold_to_his_words(card: &mut CardState, env: &Env<'_>) {
    hear::hold_to_words(card, env.question);
    if card.mode != DraftMode::New
        || !matches!(
            card.action,
            DraftAction::TripPurchase | DraftAction::GardenArrival
        )
    {
        return;
    }
    for word in ["freight", "labour"] {
        let is_word = |key: &str| key == word || key.ends_with(&format!("_{word}"));
        let said: Vec<i64> = if word == "labour" {
            hear::labour_places(env.question)
        } else {
            hear::freight_places(env.question)
        }
        .into_iter()
        .filter_map(|place| env.numbers.get(place))
        .map(|n| n.number)
        .filter(|number| word != "labour" || *number >= 100)
        .collect();
        // What he said that no box holds yet. A second box that holds a number already held is
        // emptied: one number, one box.
        let mut room = said.clone();
        let mut matched = false;
        let keys: Vec<String> = card
            .fields
            .iter()
            .map(|f| f.key.clone())
            .filter(|key| is_word(key))
            .collect();
        for key in &keys {
            let Ok(value) = card.text(key).replace(',', "").trim().parse::<i64>() else {
                continue;
            };
            if let Some(at) = room.iter().position(|v| *v == value) {
                room.swap_remove(at);
                matched = true;
            } else if said.contains(&value) {
                card.set(key, "", FieldSource::Card);
            }
        }
        // A freight he said that the app could not read stays asked once; a number held by a box
        // needs no more asking.
        let allowed = if word == "freight" {
            if room.is_empty() && matched {
                0
            } else {
                room.len().max(1)
            }
        } else {
            room.len()
        };
        let asked = card.needs.iter().filter(|key| is_word(key)).count();
        if asked > allowed {
            card.needs.retain(|key| !is_word(key));
        }
    }
}

/// The digits of a text, each run on its own: "2026-12-15" is 2026, 12 and 15; "1,500" is 1500.
fn digit_runs(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut runs = Vec::new();
    let mut run = String::new();
    for (at, c) in chars.iter().enumerate() {
        let comma_inside = *c == ','
            && !run.is_empty()
            && chars
                .get(at.saturating_add(1))
                .is_some_and(char::is_ascii_digit);
        if c.is_ascii_digit() {
            run.push(*c);
        } else if !comma_inside && !run.is_empty() {
            runs.push(std::mem::take(&mut run));
        }
    }
    if !run.is_empty() {
        runs.push(run);
    }
    runs
}

/// Numbers of his message that are in no box: the place from 0 and the number.
type Lost = Vec<(usize, QuestionNumber)>;

/// How many boxes of the cards ask a number: an empty box that takes a number, so the Owner types
/// it on the card. Three boxes are optional and say nothing about a number he gave: the opening
/// amount of a new account (empty beside "limit 50000"), the weight of a fruit taken and the paid
/// now of a new garden. An amount left out beside an empty one of them would be nowhere (plan 114
/// point 21).
fn asking_boxes<'a>(boxes: impl Iterator<Item = (&'a str, &'a str)>) -> usize {
    let boxes: Vec<(&str, &str)> = boxes.collect();
    boxes
        .iter()
        .filter(|(key, text)| text.is_empty() && is_number_box(key) && line_is_in_use(&boxes, key))
        .count()
}

/// A box that takes a number of his message and says something about it when it is empty. The
/// opening amount of a new account does not: it stays empty beside "limit 50000".
fn is_number_box(key: &str) -> bool {
    (key.contains("amount") && key != "opening_amount")
        || matches!(key, "rate" | "qty" | "value" | "freight")
}

/// The numbers of his message that are in no box, split in two once the boxes that ask have taken
/// theirs: (lost, excused). Each asking box takes ONE number: he will type it there. So `asked` lost
/// numbers or fewer are excused: the card asks, and the number is looked at again when he has
/// answered (`left_out_warnings`). More than that, and none can be told from the others: all are
/// lost, so all are told to the model and then put on the note. An asking box never switches the
/// check off (plan 114 point 25, money review).
fn split_asked(lost: Lost, asked: usize) -> (Lost, Lost) {
    if lost.len() <= asked {
        (Vec::new(), lost)
    } else {
        (lost, Vec::new())
    }
}

/// Gives each excused number to the card whose asking box will take it: the first card that asks a
/// number and has none yet, in the order of the cards. So the note stands where he answers, and it
/// clears there. A number that finds no room goes to the first card (it is never dropped).
fn share_excused(asking: &[usize], notes: Vec<(String, String)>) -> Vec<Vec<(String, String)>> {
    let mut shares: Vec<Vec<(String, String)>> = asking.iter().map(|_| Vec::new()).collect();
    for note in notes {
        let at = asking
            .iter()
            .zip(&shares)
            .position(|(room, share)| share.len() < *room)
            .unwrap_or(0);
        if let Some(share) = shares.get_mut(at) {
            share.push(note);
        }
    }
    shares
}

/// The places (from 0) of the numbers inside the lines given back to him, found by where each line
/// stands in his message, never by its digits alone: "2000 mazdoori" given back holds one 2000, not
/// every 2000 he said (money review, R3). A line that is not in his message at all (the app
/// rewrote it) is looked for by its numbers as whole numbers. A line that stands there and whose
/// numbers are not the ones at that place gives nothing: the numbers stay checked.
fn given_back_places(question: &str, lines: &[String], numbers: &[QuestionNumber]) -> Vec<usize> {
    let pieces = pieces_of(question);
    let mut taken = vec![false; pieces.len()];
    let mut places = Vec::new();
    for line in lines {
        if line.trim().is_empty() {
            continue;
        }
        // The line given back is a part of his words, made by the same cuts as the list makes its
        // lines. The part that is the same text is it: a text that only stands inside another part
        // is not (money recheck, risk 4 and 2-2).
        let part = pieces.iter().enumerate().find(|(at, (text, _))| {
            taken.get(*at) == Some(&false) && text.to_lowercase() == line.to_lowercase()
        });
        let from = if let Some((at, (_, start))) = part {
            if let Some(slot) = taken.get_mut(at) {
                *slot = true;
            }
            Some(*start)
        } else {
            // A line the list cut some other way (before each name, with no mark between): where
            // its text stands, when it stands in one place only.
            let hay = question.to_lowercase();
            let needle = line.to_lowercase();
            let same_length = hay.len() == question.len();
            let found: Vec<usize> = hay
                .match_indices(needle.as_str())
                .map(|(at, _)| at)
                .collect();
            match found.as_slice() {
                [one] if same_length => Some(*one),
                [] => {
                    // Not in his words as written (other spacing): by whole number.
                    places.extend(
                        numbers
                            .iter()
                            .enumerate()
                            .filter(|(_, q)| holds_whole(line, &q.text))
                            .map(|(place, _)| place),
                    );
                    None
                }
                _ => None,
            }
        };
        let Some(start) = from else {
            continue;
        };
        let first = question
            .get(..start)
            .map_or(0, |before| figures::question_numbers(before).len());
        let inside = figures::question_numbers(line);
        let same = inside.iter().enumerate().all(|(k, q)| {
            numbers
                .get(first.saturating_add(k))
                .is_some_and(|n| n.number == q.number)
        });
        if same {
            places.extend((0..inside.len()).map(|k| first.saturating_add(k)));
        }
    }
    places
}

/// The parts of his message as the list reads them (`list::lines_of`, the same cuts): each part with
/// its words joined by single spaces, and the place in his message where it starts. A header with a
/// colon ("aaj ki 3 wasooliyan:") is left out when the rest holds more than one part. A test keeps
/// this equal to `list::lines_of`.
fn pieces_of(question: &str) -> Vec<(String, usize)> {
    let start_of = |part: &str| {
        part.as_ptr()
            .addr()
            .saturating_sub(question.as_ptr().addr())
    };
    let cut = |text: &str| -> Vec<(String, usize)> {
        let mut out = Vec::new();
        for part in hear::parts_of(text) {
            let words: Vec<&str> = part.split_whitespace().collect();
            let mut piece: Vec<&str> = Vec::new();
            let mut flush = |piece: &mut Vec<&str>| {
                if let Some(first) = piece.first() {
                    out.push((piece.join(" "), start_of(first)));
                }
                piece.clear();
            };
            for (at, word) in words.iter().enumerate() {
                let before_number = words
                    .get(at.saturating_add(1))
                    .is_some_and(|next| next.chars().next().is_some_and(|c| c.is_ascii_digit()));
                let connector = match word.to_lowercase().as_str() {
                    "aur" | "and" | "اور" => true,
                    "or" | "aor" => !before_number,
                    _ => false,
                };
                if connector {
                    flush(&mut piece);
                } else {
                    piece.push(word);
                }
            }
            flush(&mut piece);
        }
        out
    };
    match question.split_once(':') {
        Some((_, body)) if cut(body).len() > 1 => cut(body),
        _ => cut(question),
    }
}

/// The note of each number: its digits and the part of his message that holds it.
fn notes_of(question: &str, numbers: &[(usize, QuestionNumber)]) -> Vec<(String, String)> {
    numbers
        .iter()
        .map(|(at, number)| (number.number.to_string(), line_of(question, *at, number)))
        .collect()
}

/// A general entry has ten lines. The first two always ask their amount. A later line (3 to 10)
/// asks it only once another box of that line is filled: an empty amount of a line he never began
/// says nothing about a number of his message (plan 114 point 25, money review).
fn line_is_in_use(boxes: &[(&str, &str)], key: &str) -> bool {
    let line = |key: &str| {
        key.strip_prefix('l')
            .and_then(|rest| rest.split_once('_'))
            .filter(|(number, _)| number.bytes().all(|b| b.is_ascii_digit()))
            .map(|(number, rest)| (number.to_owned(), rest.to_owned()))
    };
    match line(key) {
        Some((number, _)) if matches!(number.parse::<u8>(), Ok(3..=10)) => {
            boxes.iter().any(|(other, text)| {
                !text.is_empty()
                    && line(other).is_some_and(|(n, rest)| n == number && rest != "amount")
            })
        }
        _ => true,
    }
}

/// True when he speaks of a whole balance in a form that is no sure "all of it".
fn part_of_the_whole(question: &str) -> bool {
    hear::speaks_of_the_whole(question) && hear::button_of(question).is_none()
}

/// The places (from 0) of the numbers that stand in a part of the message that speaks of a whole
/// balance in no sure form: "akram pura bakaya minus 500, arshad 2000 ki wasooli" holds the 500
/// (place 0) and not the 2000. Such a number is never an amount.
fn places_in_a_part_of_the_whole(question: &str) -> Vec<usize> {
    let mut places = Vec::new();
    let mut seen = 0usize;
    for part in hear::parts_of(question) {
        let count = figures::question_numbers(part).len();
        if part_of_the_whole(part) {
            places.extend(seen..seen.saturating_add(count));
        }
        seen = seen.saturating_add(count);
    }
    places
}

// The word of money that is still owed, and the small words that may end its part.
const LEFT_WORDS: [&str; 4] = ["baqi", "baki", "baaki", "باقی"];
const STATES: [&str; 6] = ["hai", "hain", "he", "hay", "ہے", "ہیں"];
// What follows a name ("akram ne ...").
const NAME_MARKS: [&str; 6] = ["ne", "se", "ko", "نے", "سے", "کو"];
// Words that point back at money just spoken of, or add to it: "aur", "bhi", "wo", "jo".
const WEAK_WORDS: [&str; 14] = [
    "aur", "or", "bhi", "phir", "wo", "woh", "jo", "ye", "yeh", "اور", "بھی", "پھر", "وہ", "جو",
];
// The verbs that say the other money moved.
const MOVED: [&str; 12] = [
    "diye", "diya", "dia", "liye", "liya", "lia", "mile", "mila", "mili", "دیے", "دیا", "لیے",
];

/// The numbers (1 is `q.n1`) that a "baaki" word speaks about as money still owed, when the same
/// message says other money moved: "akram ne 5000 diye 3000 baaki hai", "3000 baaki hai, akram ne
/// 5000 diye", "akram ne 5000 diye baaki 3000". The owed number is no entry and needs no box.
///
/// It fails closed (plan 114 point 18, money reviews 7 and 8). Nothing is left out when there is any
/// doubt, and the number then keeps its card or its question. Only money numbers count (a plain or
/// lakh-style amount of 100 or more): "12 tareekh" and "2 din" are no number of an entry. The phrase
/// is the number and the word beside it, with "hai" or "hain" after it. It is owed only when all of
/// this holds:
/// - Before it, in its part, there is nothing, or a clause that starts after the last name mark,
///   holds a money number of its own and ends in the verb of that number ("akram ne 5000 diye"),
///   with no "aur", "bhi", "wo" or "jo" in the part before the phrase. A name before it ("arshad
///   ne baaki 3000"), a verb of a clause with no number ("arshad ne de diye baaki 3000") or "bhi
///   baaki 3000" says the 3000 moved.
/// - After it, in its part, there is nothing, or (when the phrase starts the message) a clause with
///   a name and a money number of its own ("3000 baaki hai akram ne 5000 diye").
/// - Every part after its part holds a money number of its own. A part with none is the end of the
///   sentence ("..., 3000 baaki hai, wo bhi le liye"): the 3000 was paid.
/// - When it starts its part, the part before it holds a money number too.
fn owed_numbers(question: &str) -> Vec<usize> {
    let text = hear::ascii_digits(question);
    let numbers = figures::question_numbers(&text);
    let places = numbers.len();
    let money: Vec<bool> = numbers
        .iter()
        .map(|q| matches!(q.unit, NumberUnit::Plain | NumberUnit::Amount) && q.number >= 100)
        .collect();
    let parts: Vec<Vec<hear::Token>> = hear::parts_of(&text)
        .into_iter()
        .map(hear::tokens)
        .filter(|tokens| !tokens.is_empty())
        .collect();
    // For every token of every part: the place (from 0) of the number it is, if it is one.
    let mut next = 0_usize;
    let mut ids: Vec<Vec<Option<usize>>> = Vec::new();
    for tokens in &parts {
        let mut row = Vec::new();
        for token in tokens {
            if hear::has_digit(&token.raw) {
                row.push(Some(next));
                next = next.saturating_add(1);
            } else {
                row.push(None);
            }
        }
        ids.push(row);
    }
    let money_count = money.iter().filter(|m| **m).count();
    // Every number of the message is a number written in digits: the places are then the digits.
    if places < 2 || next != places || money_count < 2 {
        return Vec::new();
    }
    let is_money = |part: usize, at: usize| {
        ids.get(part)
            .and_then(|row| row.get(at))
            .copied()
            .flatten()
            .is_some_and(|place| money.get(place).copied().unwrap_or(false))
    };
    let holds_money = |part: usize, from: usize, to: usize| (from..to).any(|at| is_money(part, at));
    let says = |token: Option<&hear::Token>, words: &[&str]| {
        token.is_some_and(|t| words.contains(&t.key.as_str()))
    };
    let mut owed = Vec::new();
    for (at_part, tokens) in parts.iter().enumerate() {
        for (at, token) in tokens.iter().enumerate() {
            if !LEFT_WORDS.contains(&token.key.as_str()) {
                continue;
            }
            let beside_before = at.checked_sub(1).is_some_and(|i| is_money(at_part, i));
            let beside_after = is_money(at_part, at.saturating_add(1));
            // The number the word stands beside, and where the phrase starts and ends.
            let (number, start, end) = match (beside_before, beside_after) {
                (true, false) => (
                    at.saturating_sub(1),
                    at.saturating_sub(1),
                    at.saturating_add(1),
                ),
                (false, true) => (at.saturating_add(1), at, at.saturating_add(2)),
                _ => continue,
            };
            let end = if says(tokens.get(end), &STATES) {
                end.saturating_add(1)
            } else {
                end
            };
            let head = tokens.get(..start).unwrap_or_default();
            let head_ok = if head.is_empty() {
                // The phrase starts its part: the part before it, if any, holds a money number.
                at_part == 0
                    || at_part
                        .checked_sub(1)
                        .and_then(|i| parts.get(i).map(|before| (i, before.len())))
                        .is_some_and(|(i, len)| holds_money(i, 0, len))
            } else {
                // "akram ne 5000 diye 3000 baaki": his own number, then its verb, then the phrase.
                let clause = head
                    .iter()
                    .rposition(|t| NAME_MARKS.contains(&t.key.as_str()))
                    .map_or(0, |mark| mark.saturating_add(1));
                holds_money(at_part, clause, start)
                    && says(head.last(), &MOVED)
                    && !head.iter().any(|t| WEAK_WORDS.contains(&t.key.as_str()))
            };
            let tail_ok = end >= tokens.len() || {
                // "3000 baaki hai akram ne 5000 diye": the phrase starts the message, and a clause of
                // another name with its own money number follows, with no verb before that number.
                let first = (end..tokens.len()).find(|i| is_money(at_part, *i));
                head.is_empty()
                    && at_part == 0
                    && first.is_some_and(|first| {
                        let before = tokens.get(end..first).unwrap_or_default();
                        before.iter().any(|t| NAME_MARKS.contains(&t.key.as_str()))
                            && !before.iter().any(|t| {
                                WEAK_WORDS.contains(&t.key.as_str())
                                    || MOVED.contains(&t.key.as_str())
                            })
                    })
            };
            // Every part after it is a payment of its own: it holds a money number, every verb of money
            // moved in it has a number of its own before it, and nothing in it points back ("wo bhi",
            // "bhi de diye"). "3000 baaki hai, akram ne de diye aur arshad ne 2000" says the 3000 was
            // paid by akram: the 2000 is not his.
            let later_ok = parts
                .iter()
                .enumerate()
                .skip(at_part.saturating_add(1))
                .all(|(i, part)| {
                    let mut has_number = false;
                    let mut every_verb_has_one = true;
                    for (at, token) in part.iter().enumerate() {
                        has_number = has_number || is_money(i, at);
                        if MOVED.contains(&token.key.as_str()) {
                            every_verb_has_one = every_verb_has_one && has_number;
                            has_number = false;
                        }
                    }
                    holds_money(i, 0, part.len())
                        && every_verb_has_one
                        && !part.iter().any(|t| WEAK_WORDS.contains(&t.key.as_str()))
                });
            if !(head_ok && tail_ok && later_ok) {
                continue;
            }
            if let Some(Some(place)) = ids.get(at_part).and_then(|row| row.get(number)) {
                owed.push(place.saturating_add(1));
            }
        }
    }
    // Other money moved, said in words that are no part of the owed phrase.
    let moved = parts
        .iter()
        .flatten()
        .any(|t| MOVED.contains(&t.key.as_str()));
    if moved && owed.len() < places {
        owed
    } else {
        Vec::new()
    }
}

// Verbs that say money moved, said after a "baaki" word: "baaki 3000 bhi de diye", "5000 baaki thay
// wo mil gaye".
const PAID_AFTER: &[&str] = &[
    "diye",
    "diya",
    "dia",
    "de",
    "liye",
    "liya",
    "lia",
    "le",
    "mil",
    "mile",
    "mila",
    "mili",
    "gaye",
    "gaya",
    "gayi",
    "aaya",
    "aaye",
    "aya",
    "aye",
    "aa",
    "wasool",
    "wasooli",
    "wasuli",
    "ada",
    "jama",
    "hua",
    "hui",
    "hue",
    "kiya",
    "kia",
    "kiye",
    "bheje",
    "bheja",
    "likh",
    "دیے",
    "دیا",
    "لیے",
    "لیا",
    "ملے",
    "ملا",
    "گئے",
    "گیا",
    "وصول",
    "وصولی",
];

/// The numbers (1 is `q.n1`) that stand beside a "baaki" word with no verb of money moved after it
/// in their part: "akram ne 5000 diye aur 3000 baaki hai", "3000 abhi baaki hai". They say what is
/// left, not what was paid. When `owed_numbers` is not sure enough to leave such a number out, no
/// card may fill it in as money received: the amount box asks (money review 8, E1 and E2).
fn stated_numbers(question: &str) -> Vec<usize> {
    let text = hear::ascii_digits(question);
    let numbers = figures::question_numbers(&text);
    let money: Vec<bool> = numbers
        .iter()
        .map(|q| matches!(q.unit, NumberUnit::Plain | NumberUnit::Amount) && q.number >= 100)
        .collect();
    let mut next = 0_usize;
    let mut stated = Vec::new();
    for tokens in hear::parts_of(&text).into_iter().map(hear::tokens) {
        // The place of every digit token of this part.
        let mut ids: Vec<Option<usize>> = Vec::new();
        for token in &tokens {
            if hear::has_digit(&token.raw) {
                ids.push(Some(next));
                next = next.saturating_add(1);
            } else {
                ids.push(None);
            }
        }
        let place = |at: usize| {
            ids.get(at)
                .copied()
                .flatten()
                .filter(|p| money.get(*p).copied().unwrap_or(false))
        };
        for (at, token) in tokens.iter().enumerate() {
            if !LEFT_WORDS.contains(&token.key.as_str()) {
                continue;
            }
            // A name that did it, in the clause of the phrase ("arshad ne baaki 3000"), says it was
            // paid. The clause starts after the last verb of money moved before the word.
            let clause = tokens
                .iter()
                .take(at)
                .rposition(|t| PAID_AFTER.contains(&t.key.as_str()))
                .map_or(0, |verb| verb.saturating_add(1));
            if tokens
                .iter()
                .take(at)
                .skip(clause)
                .any(|t| NAME_MARKS.contains(&t.key.as_str()))
            {
                continue;
            }
            // A verb of money moved after the word: "baaki 3000 bhi diye" is a payment.
            if tokens
                .iter()
                .skip(at)
                .any(|t| PAID_AFTER.contains(&t.key.as_str()))
            {
                continue;
            }
            let before = at.checked_sub(1).and_then(place).or_else(|| {
                let filler = at
                    .checked_sub(1)
                    .and_then(|i| tokens.get(i))
                    .is_some_and(|t| matches!(t.key.as_str(), "abhi" | "ab" | "bhi" | "اب"));
                at.checked_sub(2).filter(|_| filler).and_then(place)
            });
            let after = place(at.saturating_add(1));
            if let Some(found) = before.xor(after) {
                stated.push(found.saturating_add(1));
            }
        }
    }
    stated
}

/// A freight that `hold_to_words` cleared and now asks is no amount lost, but only the freight's own
/// number is excused (plan 114 X2): "kiraya 50 fi peti, mazdoori 600" excuses the 50, never the 600.
/// The places (from 0) are those of the numbers his words give to the freight (`hear::freight_places`).
fn asked_freight_places(question: &str, missing: &[String]) -> Vec<usize> {
    // Each box that is asked takes ONE number of his. When his words give no more numbers to the
    // word than there are boxes asked for it, those numbers are no amount lost: he is asked. When
    // they give more ("mazdoori 600, mazdoori 400" with one labour box asked), none can be told from
    // the others: none is excused, all are told to the model and then put on the note, so the
    // number he does not type is still on the card after his answer (money recheck, risk 1).
    let asked = |word: &str| {
        missing
            .iter()
            .filter(|key| key.as_str() == word || key.ends_with(&format!("_{word}")))
            .count()
    };
    let mut places = Vec::new();
    for (word, said) in [
        ("freight", hear::freight_places(question)),
        ("labour", hear::labour_places(question)),
    ] {
        if said.len() <= asked(word) {
            places.extend(said);
        }
    }
    places
}

/// The place (from 0) of a total he said that the card has no box for: a fruit taken with its
/// quantity and its rate ("5 peti kinu 400 rate se ghar le gaye, kul 2000"). The model gave it as
/// the amount. It is no amount lost only when all of this holds: his words call it a total (kul,
/// total), no word of the row holds that place, the card has no weight (a weight changes what the
/// value is worked from), and it is the quantity times the rate, to the rupee. A total that does not
/// tie, or ties by chance beside no total word, is not excused (plan 114 point 21).
fn stated_total(env: &Env<'_>, frame: &Frame, fields: &[DraftField]) -> Vec<usize> {
    let said = frame.amount.as_str();
    if fields
        .iter()
        .any(|f| f.key == "weight" && !f.text.is_empty())
        || frame.words.iter().any(|(_, value)| value == said)
    {
        return Vec::new();
    }
    let whole = |key: &str| {
        fields
            .iter()
            .find(|f| f.key == key)
            .and_then(|f| f.text.parse::<i64>().ok())
    };
    let (Some(qty), Some(rate)) = (whole("qty"), whole("rate")) else {
        return Vec::new();
    };
    let Some(total) = qty.checked_mul(rate) else {
        return Vec::new();
    };
    let Some(at) = said
        .strip_prefix("q.n")
        .and_then(|k| k.parse::<usize>().ok())
        .and_then(|k| k.checked_sub(1))
    else {
        return Vec::new();
    };
    let Some(number) = env.numbers.get(at).filter(|n| n.number == total) else {
        return Vec::new();
    };
    if says_total(&line_of(env.question, at, number)) {
        vec![at]
    } else {
        Vec::new()
    }
}

/// True when the words call a number a total: "kul 2000", "total 2000", "ٹوٹل", "کل".
fn says_total(part: &str) -> bool {
    part.split(|c: char| !c.is_alphanumeric()).any(|word| {
        matches!(
            word.to_lowercase().as_str(),
            "kul" | "total" | "tootal" | "ٹوٹل" | "کل"
        )
    })
}

/// True when an amount box ("q.n2") points at one of these places (1 is `q.n1`).
fn is_one_of(amount: &str, places: &[usize]) -> bool {
    amount
        .strip_prefix("q.n")
        .and_then(|k| k.parse::<usize>().ok())
        .is_some_and(|k| places.contains(&k))
}

/// The places (from 0) of the numbers that owe no box: those taken back, those of a part still
/// owed, and every number of a message that says something was not done, which makes no new card
/// (plan 114 C3).
fn owes_no_box(question: &str, numbers: usize) -> Vec<usize> {
    if hear::says_not_done(question) {
        return (0..numbers).collect();
    }
    let mut places = hear::taken_back(question);
    places.extend(places_in_a_part_of_the_whole(question));
    // The day, the month and the year of a date he said are no amounts; a "2026" he said beside no
    // date stays one (money review, S1).
    let said = figures::question_numbers(question);
    if said.len() == numbers {
        places.extend(hear::date_number_places(question, &said));
        places.extend(phone_places(question, &said));
    }
    places.extend(owed_numbers(question).iter().map(|k| k.saturating_sub(1)));
    if let Some(done) = hear::done_numbers(question) {
        places.extend((0..numbers).filter(|at| !done.contains(&at.saturating_add(1))));
    }
    places
}

/// The places (from 0) of the numbers of a phone he said: "03001234567" in one piece, or "0300
/// 1234567" and "0300-1234567" in two. A phone is no amount. Only these shapes count: a number that
/// starts with a zero and is the start of a Pakistani phone, so an amount is never taken for one.
fn phone_places(question: &str, said: &[QuestionNumber]) -> Vec<usize> {
    // The words and the numbers as the reader saw them: Urdu digits are the same digits.
    let question = hear::ascii_digits(question);
    let texts: Vec<String> = said.iter().map(|q| hear::ascii_digits(&q.text)).collect();
    let digits = |text: &str| text.bytes().all(|b| b.is_ascii_digit());
    let mut places = Vec::new();
    for (at, text) in texts.iter().enumerate() {
        if !text.starts_with('0') || !digits(text) {
            continue;
        }
        if text.len() >= 10 {
            places.push(at);
            continue;
        }
        if let Some(next) = texts.get(at.saturating_add(1))
            && (3..=4).contains(&text.len())
            && (7..=8).contains(&next.len())
            && digits(next)
            && [" ", "-"]
                .iter()
                .any(|sep| question.contains(&format!("{text}{sep}{next}")))
        {
            places.push(at);
            places.push(at.saturating_add(1));
        }
    }
    places
}

// The words after a number that say what it counts: a weight, or a count of packs.
const WEIGHT_WORDS: [&str; 9] = [
    "kilo", "kilos", "kg", "kgs", "kilogram", "man", "maan", "کلو", "من",
];
const PACK_WORDS: [&str; 14] = [
    "peti",
    "petiyan",
    "petian",
    "crate",
    "tokri",
    "bori",
    "dabba",
    "nag",
    "پیٹی",
    "پیٹیاں",
    "کریٹ",
    "ٹوکری",
    "بوری",
    "نگ",
];
// A weight that describes a pack ("10 kilo wali peti", "10 kilo ki peti") is the pack's name, not a
// weight he gave: it is never looked for in the weight box (money review, 2). "wali" names a pack
// by itself; "ki", "ka" and "ke" only when a pack word follows ("50 kilo ka maal" is a weight).
const PACK_LINKS: [&str; 6] = ["wali", "wala", "wale", "والی", "والا", "والے"];
const OF_LINKS: [&str; 6] = ["ki", "ka", "ke", "کی", "کا", "کے"];
// The words of a cost. A number under 100 beside one is a cost too ("mazdoori 80", "80 mazdoori"),
// looked for when the card has a box for that cost. The same words as `hear::labour_words` and
// `hear::freight_words`.
const LABOUR_WORDS: [&str; 6] = [
    "mazdoori",
    "mazduri",
    "mazdori",
    "labour",
    "labor",
    "مزدوری",
];
const FREIGHT_WORDS: [&str; 5] = ["kiraya", "kiraye", "freight", "کرایہ", "کرائے"];
// Words that link a count word to the amount after it ("5 admi ka 600").
const COUNT_LINKS: &[&str] = &[
    "ka", "ki", "ke", "ko", "se", "ne", "کا", "کی", "کے", "کو", "سے", "نے",
];
// What can be glued after a number and is no word of its own: "80/-", "80rs".
const CURRENCY_TAILS: &[&str] = &[
    "/-",
    "/=",
    "-/",
    "rs",
    "rupay",
    "rupaye",
    "rupee",
    "rupees",
    "روپے",
    "روپیہ",
];
// A word that counts men, days or vehicles. A small number right before one of them, after a cost
// word, is that count and no cost ("mazdoori 5 admi 600", "kiraya 2 trolley 1500"). A word missing
// here costs one note, never a lost number.
const COUNT_WORDS: &[&str] = &[
    "admi",
    "aadmi",
    "bande",
    "banday",
    "bandon",
    "log",
    "logon",
    "mazdoor",
    "mazdooron",
    "din",
    "dino",
    "roz",
    "trolley",
    "trolly",
    "gari",
    "gaari",
    "gadi",
    "truck",
    "tractor",
    "dafa",
    "baar",
    "martaba",
    "ghanta",
    "ghante",
    "آدمی",
    "بندے",
    "لوگ",
    "مزدور",
    "مزدوروں",
    "دن",
    "ٹرالی",
    "گاڑی",
    "ٹرک",
    "بار",
];

/// The places (from 0) of the numbers under 100 that are checked like any other amount: a number
/// with a word of weight after it ("50 kilo") when a card has a weight box, a number with a word of
/// packs after it ("5 peti") when a card has a qty box, and a percent when a card has a rule value.
/// A day, a count of people, "2 qistein", months and years are never here, and a message whose
/// numbers cannot be told apart by their words gives none (it is then checked as before).
fn measured_places<'a>(
    question: &str,
    numbers: &[QuestionNumber],
    cards: impl Iterator<Item = &'a [DraftField]>,
) -> Vec<usize> {
    let (mut weight, mut packs, mut percent) = (false, false, false);
    let (mut labour, mut freight) = (false, false);
    for field in cards.flatten() {
        weight |=
            matches!(field.key.as_str(), "weight" | "approx_kg") || field.key.ends_with("_weight");
        packs |= field.key == "qty" || field.key.ends_with("_qty");
        percent |= field.key == "value";
        labour |= field.key == "labour" || field.key.ends_with("_labour");
        freight |= field.key == "freight" || field.key.ends_with("_freight");
    }
    if !(weight || packs || percent || labour || freight) {
        return Vec::new();
    }
    let labour_words = hear::set(&LABOUR_WORDS);
    let freight_words = hear::set(&FREIGHT_WORDS);
    let count_words = hear::set(COUNT_WORDS);
    let count_links = hear::set(COUNT_LINKS);
    let weights = hear::set(&WEIGHT_WORDS);
    let pack_words = hear::set(&PACK_WORDS);
    let links = hear::set(&PACK_LINKS);
    let of_links = hear::set(&OF_LINKS);
    let said = hear::ascii_digits(question);
    let toks = hear::tokens(&said);
    // The part of his words (cut at commas, semicolons and new lines) each word is in. When the
    // count does not agree with the words, no part is known and no count word is trusted.
    let mut part_of: Vec<usize> = Vec::with_capacity(toks.len());
    for (id, part) in hear::parts_of(&said).into_iter().enumerate() {
        part_of.extend(hear::tokens(part).iter().map(|_| id));
    }
    if part_of.len() != toks.len() {
        part_of.clear();
    }
    // The first place of each word, and none of the numbers may be left over or missing.
    let mut first = Vec::with_capacity(toks.len());
    let mut seen = 0usize;
    for token in &toks {
        first.push(seen);
        seen = seen.saturating_add(figures::question_numbers(&token.raw).len());
    }
    if seen != numbers.len() {
        return Vec::new();
    }
    let mut places = Vec::new();
    for (at, token) in toks.iter().enumerate() {
        let Some(&place) = first.get(at) else {
            continue;
        };
        let single =
            first.get(at.saturating_add(1)).map_or(seen, |next| *next) == place.saturating_add(1);
        let Some(q) = numbers.get(place).filter(|q| single && q.number >= 1) else {
            continue;
        };
        // The word may stand after the number or be glued to it ("50kilo").
        let glued = token
            .raw
            .trim_start_matches(|c: char| c.is_ascii_digit() || c == ',' || c == '.');
        // A currency sign glued to the number is no word (money recheck 3, R4).
        let glued = if CURRENCY_TAILS.contains(&glued.to_lowercase().as_str()) {
            ""
        } else {
            glued
        };
        // The word of the number, and the two words after it.
        let skip = usize::from(glued.is_empty());
        let key_at = |n: usize| toks.get(at.saturating_add(n)).map(|t| t.key.clone());
        let word = if glued.is_empty() {
            key_at(1)
        } else {
            Some(hear::key(glued))
        };
        let after = key_at(skip.saturating_add(1));
        let then = key_at(skip.saturating_add(2));
        let names_a_pack = after
            .as_ref()
            .is_some_and(|w| links.contains(w) || pack_words.contains(w))
            || after.as_ref().is_some_and(|w| of_links.contains(w))
                && then.as_ref().is_some_and(|w| pack_words.contains(w));
        // A cost word right before or right after the number: "mazdoori 80", "80 mazdoori".
        let before = at
            .checked_sub(1)
            .and_then(|n| toks.get(n))
            .map(|t| t.key.clone());
        let is_cost = |w: &Option<String>| {
            w.as_ref().is_some_and(|w| {
                (labour && labour_words.contains(w)) || (freight && freight_words.contains(w))
            })
        };
        // A word of men, days or vehicles after the number is a count only when an amount (100 or
        // more) follows it in the same part: "mazdoori 5 admi 600". With none, the number is the
        // cost itself ("mazdoori 80 mazdoor ko di").
        // The amount stands right after the count word, with one link word between at most, in the
        // same part (money recheck 3, R3).
        let amount_at = |j: usize| {
            let own = first.get(j).copied().unwrap_or(seen);
            let next = first.get(j.saturating_add(1)).copied().unwrap_or(seen);
            next > own && numbers.get(own).is_some_and(|q| q.number >= 100)
        };
        let in_part = |j: usize| part_of.get(j).is_some() && part_of.get(j) == part_of.get(at);
        let first_after = at.saturating_add(2);
        let amount_follows = in_part(first_after)
            && (amount_at(first_after)
                || (toks
                    .get(first_after)
                    .is_some_and(|t| count_links.contains(&t.key))
                    && in_part(first_after.saturating_add(1))
                    && amount_at(first_after.saturating_add(1))));
        let counts_things =
            word.as_ref().is_some_and(|w| count_words.contains(w)) && amount_follows;
        let costs = q.number < 100
            && glued.is_empty()
            && (is_cost(&word) || (is_cost(&before) && !counts_things));
        let counts = match q.unit {
            NumberUnit::Plain => {
                costs
                    || word.as_ref().is_some_and(|w| {
                        (weight && weights.contains(w) && !names_a_pack)
                            || (packs && pack_words.contains(w))
                    })
            }
            NumberUnit::Percent => percent,
            _ => false,
        };
        if counts {
            places.push(place);
        }
    }
    places
}

/// Every number of his message (its place from 0, and the number) that is in no box and owes none.
/// A number under 100 is looked for only at the places in `also` (see `measured_places`).
fn unaccounted<'a>(
    numbers: &[QuestionNumber],
    back: &[usize],
    also: &[usize],
    texts: impl Iterator<Item = &'a str>,
) -> Lost {
    // Each number of the boxes pays for one number of the message: "5000 5000" is two amounts.
    let mut runs: Vec<String> = texts.flat_map(digit_runs).collect();
    let take = |runs: &mut Vec<String>, wanted: &str| {
        runs.iter()
            .position(|run| same_number(run, wanted))
            .map(|at| runs.remove(at))
            .is_some()
    };
    let mut lost = Vec::new();
    for (at, q) in numbers.iter().enumerate() {
        let checked = also.contains(&at);
        if back.contains(&at)
            || (!checked
                && (!matches!(q.unit, NumberUnit::Plain | NumberUnit::Amount) || q.number < 100))
        {
            continue;
        }
        if take(&mut runs, &q.number.to_string()) {
            continue;
        }
        // A number written in groups ("2 50 000") is the same digits; "30 hazar" is 30000, not a 30.
        let parts = digit_runs(&q.text);
        if !parts.is_empty()
            && same_number(&parts.concat(), &q.number.to_string())
            && parts
                .iter()
                .all(|part| runs.iter().any(|run| same_number(run, part)))
        {
            for part in &parts {
                take(&mut runs, part);
            }
            continue;
        }
        lost.push((at, q.clone()));
    }
    lost
}

/// What G1 does with the numbers of his message that are in no box (plan 114 point 25). The first
/// time the model is told and the card is not made. The same number lost again is no more asked: it
/// comes back as a note, the digits and the part of his message that holds it, so the card is made
/// after two calls at most.
fn settle_lost(
    run: &Run<'_>,
    env: &Env<'_>,
    lost: Vec<(usize, QuestionNumber)>,
) -> Result<Vec<(String, String)>, Prepared> {
    let fresh: Vec<&QuestionNumber> = lost
        .iter()
        .map(|(_, number)| number)
        .filter(|number| !run.was_told_lost(&number.number.to_string()))
        .collect();
    if !fresh.is_empty() {
        for number in &fresh {
            run.tell_lost(&number.number.to_string());
        }
        return Err(lost_amount(&fresh));
    }
    Ok(notes_of(env.question, &lost))
}

/// The part of his message (between commas and new lines) that holds the number at this place, as
/// he typed it. A part longer than 100 letters gives the number only.
fn line_of(question: &str, place: usize, number: &QuestionNumber) -> String {
    let mut seen = 0usize;
    for part in hear::parts_of(question) {
        let count = figures::question_numbers(part).len();
        if place >= seen && place < seen.saturating_add(count) {
            let line = part.trim();
            if !line.is_empty() && line.chars().count() <= 100 {
                return line.to_owned();
            }
            break;
        }
        seen = seen.saturating_add(count);
    }
    number.text.clone()
}

/// True when two digit runs are the same number: "0150" and "150", "03001234567" and its phone.
fn same_number(a: &str, b: &str) -> bool {
    a.trim_start_matches('0') == b.trim_start_matches('0')
}

/// The text boxes that hold a number he said: a fruit weight, a packing's kilos, a phone, a code, the
/// text of a marka. (A note, a name, a reason and a tag do not: a number parked there is no box.)
const NUMBER_IN_TEXT: [&str; 7] = [
    "weight",
    "approx_kg",
    "phone",
    "phone1",
    "phone2",
    "code",
    "mark_text",
];

/// True when a line holds the number as typed, whole: "500" is not in "1500" or "5000".
fn holds_whole(line: &str, text: &str) -> bool {
    let (line, text) = (line.to_lowercase(), text.to_lowercase());
    !text.is_empty()
        && line.match_indices(text.as_str()).any(|(at, found)| {
            let before = line.get(..at).and_then(|s| s.chars().next_back());
            let after = line
                .get(at.saturating_add(found.len())..)
                .and_then(|s| s.chars().next());
            !before.is_some_and(|c| c.is_ascii_digit())
                && !after.is_some_and(|c| c.is_ascii_digit())
        })
}

/// The numbers of a card that he said or that the model took from his words: never the ones the app
/// put in from the books (the balance of a button). Only these can be the number of another entry
/// of his message (money recheck 2, loss 3).
fn said_number_texts(action: DraftAction, fields: &[DraftField]) -> Vec<String> {
    let said: Vec<DraftField> = fields
        .iter()
        .filter(|f| f.source != FieldSource::Button)
        .cloned()
        .collect();
    number_texts(action, &said).map(str::to_owned).collect()
}

/// The texts of the boxes that can hold a number he said: a money box or a number box, a weight, a
/// phone or a code, that the app did not fill by itself. A date never counts here: the numbers of a
/// date he said are set aside by their place (`owes_no_box`). A default share, a note, a name and a
/// record key never count for a number of his message either (money review, S1, S4 and N1).
fn number_texts<'a>(
    action: DraftAction,
    fields: &'a [DraftField],
) -> impl Iterator<Item = &'a str> + 'a {
    let specs = keys::fields_of(action);
    fields
        .iter()
        .filter(move |f| {
            f.source != FieldSource::AppDefault
                && specs.iter().any(|s| {
                    s.key == f.key
                        && (matches!(s.kind, FieldKind::Money | FieldKind::Number)
                            || NUMBER_IN_TEXT.contains(&s.key)
                            || s.key.ends_with("_weight"))
                })
        })
        .map(|f| f.text.as_str())
}

/// The notes with the count of boxes of the card that hold each number's digits now: a number of
/// the same value may stand in a box already ("900 rate, 900 kiraya"), and only a new box counts.
fn left_out_of(
    notes: Vec<(String, String)>,
    action: DraftAction,
    fields: &[DraftField],
) -> Vec<(String, String, usize)> {
    notes
        .into_iter()
        .map(|(digits, line)| {
            let had = boxes_holding(action, fields, &digits);
            (digits, line, had)
        })
        .collect()
}

/// How many boxes hold these digits as a whole number.
fn boxes_holding(action: DraftAction, fields: &[DraftField], digits: &str) -> usize {
    number_texts(action, fields)
        .flat_map(digit_runs)
        .filter(|run| same_number(run, digits))
        .count()
}

/// Puts the notes on the card on screen: kept on the card, so a later read shows them until the
/// number stands in a box.
/// False when the card is not there to carry them: the card is then not shown without them.
fn note_lost(run: &Run<'_>, finished: &mut Finished, notes: Vec<(String, String)>) -> bool {
    mark_card(run, finished, |card| {
        card.left_out = left_out_of(notes, card.action, &card.fields);
    })
}

/// The numbers a card excused while a box of it asks a number: they wait on the card (`excused`).
fn excuse_lost(run: &Run<'_>, finished: &mut Finished, notes: Vec<(String, String)>) -> bool {
    mark_card(run, finished, |card| {
        card.excused = left_out_of(notes, card.action, &card.fields);
    })
}

/// Changes the card that is on screen in the run's memory and draws it again.
fn mark_card(run: &Run<'_>, finished: &mut Finished, change: impl FnOnce(&mut CardState)) -> bool {
    let Some(shown) = finished.draft.as_ref() else {
        return false;
    };
    let Some(mut card) = run.d.runtime.take_card(&shown.draft_id) else {
        return false;
    };
    change(&mut card);
    run.d.runtime.put_card(card.clone());
    finished.draft = Some(engine::shown_card(run, &card));
    true
}

/// The note of a card: one warning that holds the part of his message of each number that stands in
/// no box now (two parts are joined with "; "). The screen shows one note for a code, so all the
/// parts go in one. There is none when every number stands in a box.
pub(super) fn left_out_warnings(card: &CardState) -> Vec<FieldError> {
    let mut lines: Vec<&str> = Vec::new();
    // How many notes of the same digits came before this one: two numbers of one value ("5000
    // kiraya, 5000 mazdoori") are two notes, and a box typed clears one of them, not both.
    let mut before: Vec<(&str, usize)> = Vec::new();
    // The numbers the card excused while it asked a number count once no compulsory box asks one.
    let asking = card.missing().iter().any(|key| is_number_box(key));
    let waiting = card.excused.iter().filter(|_| !asking);
    for (digits, line, had) in card.left_out.iter().chain(waiting) {
        let earlier = match before.iter_mut().find(|(seen, _)| *seen == digits.as_str()) {
            Some((_, count)) => std::mem::replace(count, count.saturating_add(1)),
            None => {
                before.push((digits.as_str(), 1));
                0
            }
        };
        // The number is in a box now when more boxes hold its digits than did at the note.
        let typed = boxes_holding(card.action, &card.fields, digits) > had.saturating_add(earlier);
        if !typed && !lines.contains(&line.as_str()) {
            lines.push(line);
        }
    }
    if lines.is_empty() {
        return Vec::new();
    }
    vec![
        FieldError::new(ErrorCode::ErrAssistantNumberLeftOut, "card")
            .with("line", ErrorValue::Text(lines.join("; "))),
    ]
}

fn lost_amount(numbers: &[&QuestionNumber]) -> Prepared {
    let texts: Vec<&str> = numbers.iter().map(|number| number.text.as_str()).collect();
    let (which, are) = if texts.len() == 1 {
        ("the amount", "is")
    } else {
        ("the amounts", "are")
    };
    wrong(
        "entries",
        &format!(
            "{which} {} of his message {are} in no box of the entry: give it in its box, give one \
             entry for each amount, or leave it out when it is no amount of his (a count or a \
             thing)",
            texts.join(", ")
        ),
        Vec::new(),
    )
}

/// An expense head he named that is in no list: the close heads are offered, never an empty box.
/// An item he named that is in no list is the same: it is told "not found", never guessed.
fn head_not_found(run: &Run<'_>, card: &mut CardState, frame: &Frame) {
    for key in ["l1_item", "item"] {
        if card.has(key)
            && card.text(key).is_empty()
            && card.not_found.is_none()
            && card.offered.is_none()
            && let Some((_, name)) = frame.words.iter().find(|(k, _)| k == "item")
            && hear::can_be_a_name(name)
        {
            engine::mark_not_found(run, card, key, name);
            break;
        }
    }
    if card.has("head")
        && card.text("head").is_empty()
        && card.not_found.is_none()
        && let Some((_, name)) = frame.words.iter().find(|(key, _)| key == "head")
    {
        engine::mark_not_found(run, card, "head", name);
    }
}

/// The chat cannot make this entry: the reason, and the screen of its full form.
fn form_only(screen: EntryScreen) -> Prepared {
    let mut finished = edit::refused(
        FieldError::new(ErrorCode::ErrAssistantFormOnly, "type"),
        None,
    );
    finished.entry_route = Some(EntryRoute {
        screen,
        party: None,
        start: None,
    });
    finished.finish_reason = Some("tool_calls".to_owned());
    Prepared::Card(Box::new(finished))
}

/// A call that ends with fixed words: why nothing is drafted.
fn stopped(error: FieldError) -> Prepared {
    let mut finished = edit::refused(error, None);
    finished.finish_reason = Some("tool_calls".to_owned());
    Prepared::Card(Box::new(finished))
}

/// The entries of a call, each new one with the card the app picks for it from the books.
fn rows_of(run: &Run<'_>, env: &Env<'_>, args: &Value) -> Result<Vec<Row>, Prepared> {
    let Some(frames) = frame::frames_of(args, env.question) else {
        return Err(wrong("entries", "1 to 50 entries", Vec::new()));
    };
    let mut rows = Vec::with_capacity(frames.len());
    // A name is read from the whole message only for a message of one entry. In a list the name
    // found there may be a neighbour's, so a row with no name asks (plan 114 M15).
    let one = frames.len() == 1;
    for mut frame in frames {
        // A name and nothing else, with no word of a kind and no amount ("ans ka khata band kar do"):
        // it asks for nothing the chat can write, so it is no card that waits for a type.
        if !frame.who.is_empty()
            && frame.entry.is_empty()
            && frame.amount.is_empty()
            && frame.kind == Kind::Unnamed
            && frame.step == Step::None
            && frame.direction == Direction::None
            && frame.words.is_empty()
            && !hear::names_a_kind(env.question)
        {
            return Err(wrong(
                "entries",
                "a name alone is no entry: no kind and no amount. Answer the Owner in words",
                Vec::new(),
            ));
        }
        // The model left out the name ("ans alag khate se paise diye zameen ke"): a record of his
        // words is the name of a money entry.
        if one
            && frame.who.is_empty()
            && frame.entry.is_empty()
            && frame.step == Step::None
            && matches!(
                frame.kind,
                Kind::AlagKhata | Kind::Wasooli | Kind::Adaigi | Kind::Peshgi
            )
            && let Some(name) = engine::record_in(run, env.question)
        {
            frame.who = name;
        }
        // The model gave no name and no kind for "bijli ka bill" or "ans ki wasooli": the app reads the
        // two from his words. His name must be a record of the books, and the kind his own word
        // (RU-K27).
        // The model may also send the whole phrase as the name ("بجلی کا بل"): a phrase that is no
        // record of the books is read the same way.
        if one
            && frame.entry.is_empty()
            && (frame.who.is_empty()
                || (frame.who.split_whitespace().count() > 1
                    && !engine::is_record(run, &frame.who)?))
            && frame.kind == Kind::Unnamed
            && frame.step == Step::None
            && frame.direction == Direction::None
            && frame.words.is_empty()
            && let Some((name, word)) = engine::bare_entry(run, env.question)
            && let Some((kind, direction)) = kind_of_word(&word)
        {
            frame.who = name;
            frame.kind = kind;
            frame.direction = direction;
        }
        // A frame with nothing in it, alone: the app reads a record and the one amount of his words,
        // or the call is refused. It is never a card that waits for a type, a party and an amount.
        if frame.is_blank() {
            let amounts = single_amount(env);
            let name = engine::record_in(run, env.question).filter(|_| one);
            match (name, amounts) {
                (Some(name), Some(number)) => {
                    frame.who = name;
                    frame.amount = number;
                }
                _ => {
                    return Err(wrong(
                        "entries",
                        "the entry has nothing in it: no name, no kind and no amount. Answer the \
                         Owner in words, or ask what he wants to write",
                        Vec::new(),
                    ));
                }
            }
        }
        // Fruit a partner took ("usman ke liye 2 peti aam al rehman dukan se 1500 rate") is fruit
        // taken, never a sale and never a change of a saved entry, whatever the model said.
        if !frame.who.is_empty()
            && hear::says_fruit_taken(env.question)
            && !hear::says_edit(env.question)
            && !matches!(engine::find_partner(run, &frame.who), Found::Nothing)
        {
            frame.entry.clear();
            frame.kind = Kind::Phal;
            frame.step = frame::Step::None;
        }
        if one
            && let Some(number) =
                the_amount_left_out(env, &frame).or_else(|| the_amount_in_a_word(env, &frame))
        {
            frame.amount = number;
        }
        // "pura baqaya ka teesra hissa", "pura baqaya minus 500": the app works out no part and no
        // sum of a balance, so the card asks the amount, whoever named one.
        let in_a_whole = frame
            .amount
            .strip_prefix("q.n")
            .and_then(|k| k.parse::<usize>().ok())
            .and_then(|k| k.checked_sub(1))
            .is_some_and(|place| places_in_a_part_of_the_whole(env.question).contains(&place));
        if frame.entry.is_empty() && ((one && part_of_the_whole(env.question)) || in_a_whole) {
            frame.amount.clear();
            frame.words.retain(|(key, _)| key != "amount");
        }
        let new = if frame.entry.is_empty() {
            // A garden or a trip entry names no کھاتہ: "kiraya" there is the freight (BK-T01).
            if frame.who.is_empty()
                && frame.step == Step::None
                && !matches!(frame.kind, Kind::Bagh | Kind::Safar)
            {
                name_from_words(run, &mut frame)?;
            }
            // A kind from his words does not make a head of expense or a partner a party ("usman se
            // wasooli", "bijli ki adaigi"): who he is decides.
            if frame.typed
                && matches!(frame.kind, Kind::Wasooli | Kind::Adaigi)
                && (matches!(engine::find_head(run, &frame.who), Ok(Found::One(_)))
                    || !matches!(engine::find_partner(run, &frame.who), Found::Nothing))
            {
                frame.kind = Kind::Unnamed;
            }
            // Nor is "peshgi" for a person of ادھار رقم or an الگ کھاتہ an advance: that is for a
            // buyer or a seller only.
            if frame.typed && frame.kind == Kind::Peshgi && is_lent_or_khata_only(run, &frame.who)?
            {
                frame.kind = Kind::Unnamed;
            }
            // The kind he named picks the record of that kind inside `decide` (`prefer_of`).
            // "bikri banao haroon 20 peti kela 900": a sale is made on its screen, never in the chat.
            if matches!(frame.kind, Kind::Unnamed | Kind::Phal)
                && frame.step == Step::None
                && hear::says_a_sale(env.question)
                && !hear::names_a_venture(env.question)
            {
                return Err(form_only(EntryScreen::Bikri));
            }
            match decide::decide(run, env.question, &frame)? {
                // He named the kind but no name ("beopari ko 20k diye", "bijli ka bill"): the card of
                // that kind asks the name, never a card that asks the type.
                Decision::Entry(DraftAction::Entry) if frame.who.is_empty() => {
                    Some(kind_card(&frame, env.question).unwrap_or(DraftAction::Entry))
                }
                Decision::Entry(action) => Some(action),
                Decision::Stop(error) => return Err(stopped(error)),
                Decision::FormOnly(screen) => return Err(form_only(screen)),
            }
        } else {
            None
        };
        // Fruit a partner took names the partner, never a shop that bought it.
        if new == Some(DraftAction::Fruit)
            && !frame.who.is_empty()
            && !frame.words.iter().any(|(key, _)| key == "partner")
            && !matches!(engine::find_partner(run, &frame.who), Found::Nothing)
        {
            let name = std::mem::take(&mut frame.who);
            frame.words.push(("partner".to_owned(), name));
        }
        rows.push(Row { frame, new });
    }
    Ok(rows)
}

/// True when the name is a person of ادھار رقم or an الگ کھاتہ and no buyer or seller.
fn is_lent_or_khata_only(run: &Run<'_>, name: &str) -> Result<bool, ServiceError> {
    if name.is_empty() {
        return Ok(false);
    }
    let found = |role: &str| -> Result<bool, ServiceError> {
        Ok(!matches!(
            resolve::find_account_by_role(run, name, role)?,
            Found::Nothing
        ))
    };
    Ok((found("money_lent")? || found("separate_khata")?) && !found("buyer")? && !found("seller")?)
}

/// The card of the kind he named when he gave no name: the card then asks the name. A side word and
/// the way the money went name the kind too ("beopari ko 20k diye" is paid to a seller).
fn kind_card(frame: &Frame, question: &str) -> Option<DraftAction> {
    match frame.kind {
        Kind::Wasooli => Some(DraftAction::Receipt),
        Kind::Adaigi => Some(DraftAction::Payment),
        Kind::Peshgi => Some(DraftAction::Advance),
        Kind::Kharcha if frame.words.iter().any(|(key, _)| key == "head") => {
            Some(DraftAction::ShopExpense)
        }
        Kind::Unnamed => match (hear::side_word_of(question), frame.direction) {
            (Some("seller"), Direction::Gave) => Some(DraftAction::Payment),
            (Some("buyer"), Direction::Took) => Some(DraftAction::Receipt),
            _ => None,
        },
        _ => None,
    }
}

/// The one amount of his words, as the frame names it (`q.n1`), when there is exactly one.
fn single_amount(env: &Env<'_>) -> Option<String> {
    let mut amounts = env.numbers.iter().enumerate().filter(|(_, n)| {
        matches!(n.unit, NumberUnit::Plain | NumberUnit::Amount) && n.number >= 100
    });
    let (at, _) = amounts.next()?;
    amounts
        .next()
        .is_none()
        .then(|| format!("q.n{}", at.saturating_add(1)))
}

/// The amount the model left out of a money entry, when his message is a write with exactly one
/// number ("munshiana 900 ada kar do", plan 114 RU-K11). With a second number, a quantity, a
/// whole-balance word or a number taken back it is `None`: the card asks.
fn the_amount_left_out(env: &Env<'_>, frame: &Frame) -> Option<String> {
    let money = matches!(
        frame.kind,
        Kind::Wasooli | Kind::Adaigi | Kind::Peshgi | Kind::Kharcha
    ) || (frame.kind == Kind::Unnamed
        && frame
            .words
            .iter()
            .any(|(key, _)| key == "head" || key == "khata"));
    let left_out = frame.amount.is_empty()
        && frame.entry.is_empty()
        && frame.step == Step::None
        && money
        && !frame
            .words
            .iter()
            .any(|(_, value)| value.starts_with("q.n"))
        && env.numbers.len() == 1
        && hear::button_of(env.question).is_none()
        && hear::taken_back(env.question).is_empty()
        && writes_the_number(env.question);
    left_out.then(|| single_amount(env)).flatten()
}

/// True when the message, or the part of it that holds the number, is a write. "ans ka baqaya batao
/// aur 5000 wasooli likh do" asks and writes: the part with the 5000 writes (plan 114 BK-M06). Words
/// that say it has not happened are never a write.
fn writes_the_number(question: &str) -> bool {
    let writes = |part: &str| !figures::question_numbers(part).is_empty() && is_a_write(part);
    !hear::says_not_done(question)
        && (is_a_write(question)
            || hear::parts_of(question).into_iter().any(|part| {
                let words: Vec<&str> = part.split_whitespace().collect();
                words
                    .split(|word| matches!(*word, "aur" | "or" | "phir" | "اور" | "پھر"))
                    .any(|clause| writes(&clause.join(" ")))
            }))
}

/// The opening balance of a new account that the model put in a word of goods ("sajid ka khata
/// banao 20k" sent as an item, plan 114 RU-N13). Only the one number of his message, and only when
/// the model itself picked it up.
fn the_amount_in_a_word(env: &Env<'_>, frame: &Frame) -> Option<String> {
    const KEYS: [&str; 7] = [
        "l1_item",
        "item",
        "amount",
        "balance",
        "baqaya",
        "value",
        "l1_amount",
    ];
    let new_account = matches!(
        frame.kind,
        Kind::Account | Kind::UdharPerson | Kind::AlagKhata
    );
    let number = single_amount(env)?;
    let picked = frame
        .words
        .iter()
        .any(|(key, value)| KEYS.contains(&key.as_str()) && *value == number);
    (frame.amount.is_empty()
        && frame.entry.is_empty()
        && new_account
        && env.numbers.len() == 1
        && picked)
        .then_some(number)
}

/// The kind of entry and the way the money went, from the word that ends a bare entry ("ans ki
/// wasooli"). A peshgi has no way said, so the card asks it.
fn kind_of_word(word: &str) -> Option<(Kind, Direction)> {
    Some(match word.to_lowercase().as_str() {
        "wasooli" | "wasuli" | "vasooli" | "ugrahi" | "\u{648}\u{635}\u{648}\u{644}\u{6cc}" => {
            (Kind::Wasooli, Direction::Took)
        }
        "adaigi" | "adayegi" | "\u{627}\u{62f}\u{627}\u{626}\u{6cc}\u{6af}\u{6cc}" => {
            (Kind::Adaigi, Direction::Gave)
        }
        "peshgi" | "\u{67e}\u{6cc}\u{634}\u{6af}\u{6cc}" => (Kind::Peshgi, Direction::None),
        "kharcha" | "bill" | "bil" | "\u{62e}\u{631}\u{686}\u{6c1}" => {
            (Kind::Kharcha, Direction::None)
        }
        _ => return None,
    })
}

/// "munshiana 900 ada kar do": the model put the name of a payable کھاتہ in the reason. A word of
/// the frame that names one is the name.
fn name_from_words(run: &Run<'_>, frame: &mut Frame) -> Result<(), ServiceError> {
    for key in ["reason", "head", "party", "paid_to"] {
        let Some(at) = frame.words.iter().position(|(k, _)| k == key) else {
            continue;
        };
        let value = frame
            .words
            .get(at)
            .map(|(_, v)| v.clone())
            .unwrap_or_default();
        if !matches!(resolve::find_payable_khata(run, &value)?, Found::Nothing) {
            frame.who = value;
            frame.words.remove(at);
            break;
        }
    }
    Ok(())
}

/// Several entries of one message (PRD FR-7.101): one list card, a row for each entry. Each row's
/// boxes go through the same checks as one card (`fill`), and its card is its own.
fn several(
    run: &Run<'_>,
    env: &Env<'_>,
    conv: &Conversation,
    rows: &[(DraftAction, &Frame)],
) -> Result<Prepared, ServiceError> {
    // Only the vouchers with a party and an amount can be rows (plan 113 Section 5.3). The other
    // entries (a garden's, a trip's) come one card at a time: nothing is dropped.
    if rows.iter().any(|(action, _)| !list::is_row_action(*action)) {
        return one_after_another(run, env, conv, rows);
    }
    if rows
        .iter()
        .any(|(action, _)| against_his_words(*action, env.question))
    {
        return Ok(other_way());
    }
    let messages = owners_messages(conv, env.question);
    let before = conv.turns.last().map(|turn| turn.question.as_str());
    let mut built = Vec::new();
    for (action, frame) in rows {
        let given = given_of(env, frame, *action);
        built.push(engine::build_card(run, &conv.id, *action, |card| {
            let unknown = fill(run, env, &messages, card, &given, before)?;
            decide::after_fill(run, card, env.question, frame);
            hold_to_his_words(card, env);
            head_not_found(run, card, frame);
            Ok(unknown)
        })?);
    }
    // The rows are made to agree with the lines of the message first: a number is lost only when
    // no row holds it after that.
    let unread = list::agree(run, env.question, &mut built);
    let asking: Vec<usize> = built
        .iter()
        .map(|(card, _)| {
            asking_boxes(
                card.fields
                    .iter()
                    .map(|f| (f.key.as_str(), f.text.as_str())),
            )
        })
        .collect();
    // A line given back to the owner holds its numbers for him to see: they are not lost.
    let given_back = given_back_places(env.question, &unread, env.numbers);
    let lost = unaccounted(
        env.numbers,
        &owes_no_box(env.question, env.numbers.len())
            .into_iter()
            .chain(given_back)
            .collect::<Vec<_>>(),
        &measured_places(
            env.question,
            env.numbers,
            built.iter().map(|(card, _)| card.fields.as_slice()),
        ),
        built
            .iter()
            .flat_map(|(card, _)| number_texts(card.action, &card.fields)),
    );
    let (lost, excused) = split_asked(lost, asking.iter().sum());
    // What a row asks stands on that row: he answers it there, and the note clears there.
    let shares = share_excused(&asking, notes_of(env.question, &excused));
    for ((card, _), share) in built.iter_mut().zip(shares) {
        if !share.is_empty() {
            card.excused = left_out_of(share, card.action, &card.fields);
        }
    }
    if !lost.is_empty() {
        match settle_lost(run, env, lost) {
            Err(refusal) => return Ok(refusal),
            // The note stands on the first row: no row is known to hold the number.
            Ok(notes) => {
                if let Some((card, _)) = built.first_mut() {
                    card.left_out = left_out_of(notes, card.action, &card.fields);
                }
            }
        }
    }
    Ok(Prepared::Card(Box::new(list::open(
        run, &conv.id, built, false, unread,
    )?)))
}

/// Several entries that are not all list rows ("pump wale bagh se 30 peti aam aaye, aur 5 hazar qist
/// bhi di"): the first card is on screen, and each next one comes back when the one before is saved
/// (`card.then`, `assistant_draft_start`). Every entry has its card made now, from the same words
/// and the same checks, so nothing is lost (RU-G01, BK-G04).
fn one_after_another(
    run: &Run<'_>,
    env: &Env<'_>,
    conv: &Conversation,
    rows: &[(DraftAction, &Frame)],
) -> Result<Prepared, ServiceError> {
    if rows
        .iter()
        .any(|(action, _)| against_his_words(*action, env.question))
    {
        return Ok(other_way());
    }
    let messages = owners_messages(conv, env.question);
    let before = conv.turns.last().map(|turn| turn.question.as_str());
    let mut rest = Vec::new();
    for (action, frame) in rows.iter().skip(1) {
        let given = given_of(env, frame, *action);
        let (card, _) = engine::build_card(run, &conv.id, *action, |card| {
            let unknown = fill(run, env, &messages, card, &given, before)?;
            decide::after_fill(run, card, env.question, frame);
            hold_to_his_words(card, env);
            head_not_found(run, card, frame);
            Ok(unknown)
        })?;
        rest.push(card);
    }
    let Some((action, frame)) = rows.first() else {
        return Ok(wrong("entries", "1 to 50 entries", Vec::new()));
    };
    let then = rest.first().map(|card| card.action);
    let first = new_entry_with(run, env, conv, *action, frame, then)?;
    let Prepared::Card(mut finished) = first else {
        return Ok(first);
    };
    // A labour that waits as an entry of its own ("mazdoori 600" as a cost behind the purchase) is
    // that entry's: the purchase does not ask its labour box for the same number (one number, one
    // use).
    let waiting: Vec<String> = rest
        .iter()
        .flat_map(|card| said_number_texts(card.action, &card.fields))
        .collect();
    if !waiting.is_empty() {
        mark_card(run, &mut finished, |card| {
            hear::release_waiting_labour(card, env.question, &waiting);
        });
    }
    let Some(on_screen) = finished
        .draft
        .as_ref()
        .map(|draft| said_number_texts(draft.action, &draft.fields))
    else {
        return Ok(Prepared::Card(finished));
    };
    // The same for a purchase that waits behind the card on screen: a labour that the card before
    // it or another waiting entry holds is theirs ("safar ki mazdoori 600 di, aur 30 peti saib 900
    // rate kharide"), and the purchase does not ask it again (money recheck, risk 3). Only numbers
    // he said count, never a balance the app put in from a button (money recheck 2, loss 3).
    for at in 0..rest.len() {
        let others: Vec<String> = on_screen
            .iter()
            .cloned()
            .chain(
                rest.iter()
                    .enumerate()
                    .filter(|(other, _)| *other != at)
                    .flat_map(|(_, card)| said_number_texts(card.action, &card.fields)),
            )
            .collect();
        if let Some(card) = rest.get_mut(at)
            && !others.is_empty()
        {
            hear::release_waiting_labour(card, env.question, &others);
        }
    }
    // One labour or freight number is asked on ONE card at most. When more cards ask the word than
    // he said numbers for it, no card is known to own the number: none asks, and the number is told
    // to the model and put on the note (G1). Else it could be typed on two cards and paid twice
    // (money recheck 2, risk 4: "mazdoori 600" or "kiraya 1500" with two purchases).
    for word in ["labour", "freight"] {
        let is_word = |key: &String| key == word || key.ends_with(&format!("_{word}"));
        // The numbers he said for the word that no box of any card holds yet. Only labour numbers of
        // 100 or more are ever asked, so a count ("2 din ki mazdoori 1200") is no second labour
        // (money recheck 3, R1 and R2).
        let mut held: Vec<i64> = finished
            .draft
            .iter()
            .flat_map(|draft| draft.fields.iter())
            .chain(rest.iter().flat_map(|card| card.fields.iter()))
            .filter(|f| is_word(&f.key))
            .filter_map(|f| f.text.replace(',', "").trim().parse::<i64>().ok())
            .collect();
        let places = if word == "labour" {
            hear::labour_places(env.question)
        } else {
            hear::freight_places(env.question)
        };
        let mut said = 0usize;
        for place in places {
            let Some(number) = env.numbers.get(place).map(|n| n.number) else {
                continue;
            };
            if word == "labour" && number < 100 {
                continue;
            }
            if let Some(at) = held.iter().position(|value| *value == number) {
                held.swap_remove(at);
            } else {
                said = said.saturating_add(1);
            }
        }
        let asking = usize::from(
            finished
                .draft
                .as_ref()
                .is_some_and(|draft| draft.missing.iter().any(is_word)),
        )
        .saturating_add(
            rest.iter()
                .filter(|card| card.missing().iter().any(is_word))
                .count(),
        );
        if asking > said {
            let is_key = |key: &String| key == word || key.ends_with(&format!("_{word}"));
            mark_card(run, &mut finished, |card| {
                card.needs.retain(|key| !is_key(key))
            });
            for card in &mut rest {
                card.needs.retain(|key| !is_key(key));
            }
        }
    }
    let Some(draft) = &finished.draft else {
        return Ok(Prepared::Card(finished));
    };
    // He names the garden or the trip once ("shahpur bagh pe spray ka 4500 aur mazdoori ka 2500"):
    // the entries that wait take the one of the first card, never an empty box.
    for card in &mut rest {
        for key in ["garden", "trip"] {
            if card.has(key)
                && card.text(key).is_empty()
                && let Some(named) = draft
                    .fields
                    .iter()
                    .find(|f| f.key == key && !f.text.is_empty())
            {
                card.set(key, &named.text, named.source);
            }
        }
    }
    // Every amount he said is in a box of one of the cards, or none is made (G1).
    let asking: Vec<usize> = std::iter::once(&draft.fields)
        .chain(rest.iter().map(|card| &card.fields))
        .map(|fields| asking_boxes(fields.iter().map(|f| (f.key.as_str(), f.text.as_str()))))
        .collect();
    let totals: Vec<usize> = std::iter::once(stated_total(env, frame, &draft.fields))
        .chain(
            rows.iter()
                .skip(1)
                .zip(&rest)
                .map(|((_, said), card)| stated_total(env, said, &card.fields)),
        )
        .flatten()
        .collect();
    // The freight and the labour that a card of the message asks are no amount lost (as for one card).
    let asked_keys: Vec<String> = draft
        .missing
        .iter()
        .cloned()
        .chain(rest.iter().flat_map(CardState::missing))
        .collect();
    let mut notes = Vec::new();
    let mut told: Vec<QuestionNumber> = Vec::new();
    let lost = unaccounted(
        env.numbers,
        &owes_no_box(env.question, env.numbers.len())
            .into_iter()
            .chain(totals)
            .chain(asked_freight_places(env.question, &asked_keys))
            .collect::<Vec<_>>(),
        &measured_places(
            env.question,
            env.numbers,
            std::iter::once(draft.fields.as_slice())
                .chain(rest.iter().map(|card| card.fields.as_slice())),
        ),
        number_texts(draft.action, &draft.fields).chain(
            rest.iter()
                .flat_map(|card| number_texts(card.action, &card.fields)),
        ),
    );
    let (lost, excused) = split_asked(lost, asking.iter().sum());
    let draft_id = draft.draft_id.clone();
    // What a card asks stands on that card: the one on screen now, or the one that waits.
    let mut shares = share_excused(&asking, notes_of(env.question, &excused)).into_iter();
    let first_share = shares.next().unwrap_or_default();
    for (card, share) in rest.iter_mut().zip(shares) {
        if !share.is_empty() {
            card.excused = left_out_of(share, card.action, &card.fields);
        }
    }
    if !first_share.is_empty() && !excuse_lost(run, &mut finished, first_share) {
        run.d.runtime.take_card(&draft_id);
        return Ok(lost_amount(
            &excused.iter().map(|(_, n)| n).collect::<Vec<_>>(),
        ));
    }
    if !lost.is_empty() {
        told = lost.iter().map(|(_, n)| n.clone()).collect();
        match settle_lost(run, env, lost) {
            Err(refusal) => {
                run.d.runtime.take_card(&draft_id);
                return Ok(refusal);
            }
            Ok(found) => notes = found,
        }
    }
    if !notes.is_empty() && !note_lost(run, &mut finished, notes) {
        run.d.runtime.take_card(&draft_id);
        return Ok(lost_amount(&told.iter().collect::<Vec<_>>()));
    }
    run.d.runtime.put_queue(&conv.id, rest);
    // The card on screen shows the entries that wait behind it (a later `shown_card` does the same).
    if let Some(shown) = finished.draft.as_mut() {
        shown.queued = Some(run.d.runtime.queued_entries(&conv.id)).filter(|q| !q.is_empty());
    }
    Ok(Prepared::Card(finished))
}

fn other_way() -> Prepared {
    wrong(
        "direction",
        "the Owner's words say this money went the other way: read them again",
        Vec::new(),
    )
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
    let mut rows = match rows_of(run, env, args) {
        Ok(rows) => rows,
        Err(prepared) => return Ok(prepared),
    };
    // "3000 baaki hai": a part still owed is no entry. Its row is dropped, the done parts keep
    // theirs, and with none left there is no card.
    let owed = owed_numbers(env.question);
    if !owed.is_empty() {
        rows.retain(|row| row.new.is_none() || !is_one_of(&row.frame.amount, &owed));
        if rows.is_empty() {
            return Ok(wrong(
                ENTRY,
                "only the entries that were done; leave out the rest",
                Vec::new(),
            ));
        }
    }
    if let Some(done) = hear::done_numbers(env.question) {
        rows.retain(|row| row.new.is_none() || is_one_of(&row.frame.amount, &done));
        if rows.is_empty() {
            return Ok(wrong(
                ENTRY,
                "only the entries that were done; leave out the rest",
                Vec::new(),
            ));
        }
    }
    // A number that says what is left is never filled in as money that moved: the box asks.
    let stated = stated_numbers(env.question);
    if !stated.is_empty() {
        for row in &mut rows {
            if row.new.is_some() && is_one_of(&row.frame.amount, &stated) {
                row.frame.amount = String::new();
            }
        }
    }
    let Some(first) = rows.first() else {
        return Ok(wrong("entries", "1 to 50 entries", Vec::new()));
    };
    // A cancel or a delete is never prepared, whatever the model calls (PRD FR-7.96). Closing a
    // garden has a card of its own.
    if rows
        .iter()
        .any(|row| row.new != Some(DraftAction::GardenClose))
        && let Some(refusal) = never(env.question, None)
    {
        return Ok(stopped(refusal.error));
    }
    // "nahi diya", "mat kholna", "kitne ... 5000?": nothing was done now, or he asks. No entry (G3).
    if rows.iter().any(|row| row.new.is_some())
        && (hear::says_not_done(env.question) || hear::asks_how_much(env.question))
    {
        return Ok(wrong(
            ENTRY,
            "the Owner says this was not done, must not be done, or asks how much: it is no entry. \
             Do not call prepare_entry again for it; answer him in words",
            Vec::new(),
        ));
    }
    let capital = rows.iter().any(|row| {
        matches!(
            row.new,
            Some(DraftAction::CapitalIn | DraftAction::CapitalOut)
        )
    });
    if capital && env.partner_locked {
        return Ok(Prepared::Locked);
    }
    if let Some(corrected) = corrects_the_last_save(run, env, state, conv, &rows)? {
        return Ok(corrected);
    }
    // "galat tha", "badal do": the Owner asks to change an entry that exists. A new entry card for it,
    // saved, would post the money twice, so the model must find the entry first.
    // Also the words with no "edit" in them: "akram ki wasooli ko 3000 kar do", "10000 wali wasooli",
    // "wasooli number 1 ko 3000 kar do" (the reader of edits knows their shape).
    let said = hear::without_take_back(env.question);
    // A garden's or a trip's cost ("bagh par spray ka kharcha 3000") has the shape of an edit of a
    // خرچہ: only a word of an edit makes it one.
    let venture_rows = rows
        .iter()
        .all(|row| row.new.is_some_and(super::phase_c::is_venture));
    // A loose "ehsan ki payment 1 lakh kar do" reaches here only when nothing of his was saved: it is
    // a new line (lead, 13-12-2026).
    if (hear::says_edit(&said) || (!venture_rows && hear::hear_edit(&said).is_some()))
        && hear::loose_set(&said).is_none()
        && rows
            .iter()
            .any(|row| row.new.is_some_and(|new| new != DraftAction::GardenClose))
    {
        return Ok(wrong(
            ENTRY,
            "the Owner asks to change an entry that exists: find it with find_entry, then give it here",
            Vec::new(),
        ));
    }
    // One entry for a message of two lines with amounts is a list too, so the other line is asked.
    let list_it = rows.len() > 1
        || (first.new.is_some_and(list::is_row_action)
            && list::lines_with_amounts(env.question)
                .saturating_sub(hear::taken_back(env.question).len())
                > 1);
    let mut prepared = if list_it {
        let new: Option<Vec<(DraftAction, &Frame)>> = rows
            .iter()
            .map(|row| row.new.map(|action| (action, &row.frame)))
            .collect();
        let Some(new) = new else {
            return Ok(wrong(
                ENTRY,
                "a change to a saved entry goes alone",
                Vec::new(),
            ));
        };
        several(run, env, conv, &new)?
    } else if let Some(action) = first.new {
        if against_his_words(action, env.question) {
            return Ok(other_way());
        }
        new_entry(run, env, conv, action, &first.frame)?
    } else {
        change(run, env, state, conv, &first.frame)?
    };
    if let Prepared::Card(finished) = &mut prepared {
        finished.finish_reason = Some("tool_calls".to_owned());
    }
    Ok(prepared)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(text: &str) -> Vec<QuestionNumber> {
        figures::question_numbers(text)
    }

    /// "30 hazar" is 30,000. A box that holds a 30 (a share, a month of a date) does not pay for it.
    #[test]
    fn a_scaled_amount_is_not_paid_by_the_digits_of_its_words() {
        let numbers = said("abhi 30 hazar diye");
        assert_eq!(numbers.len(), 1, "{numbers:?}");
        assert_eq!(
            unaccounted(&numbers, &[], &[], ["30", "40", "12"].into_iter()).len(),
            1
        );
        assert!(unaccounted(&numbers, &[], &[], ["30000"].into_iter()).is_empty());
    }

    /// A box that holds the same number is the number, with a leading zero or not: a code "0150",
    /// a phone "03001234567".
    #[test]
    fn a_leading_zero_does_not_hide_the_same_number() {
        let numbers = said("code 150 hai");
        assert!(unaccounted(&numbers, &[], &[], ["0150"].into_iter()).is_empty());
        let numbers = said("phone 3001234567 hai");
        assert!(unaccounted(&numbers, &[], &[], ["03001234567"].into_iter()).is_empty());
        let numbers = said("limit 5000 hai");
        assert_eq!(
            unaccounted(&numbers, &[], &[], ["0150"].into_iter()).len(),
            1
        );
        assert!(same_number("0150", "150"));
        assert!(!same_number("150", "1500"));
    }

    /// Each number of the boxes pays for one number of the message.
    #[test]
    fn one_box_pays_for_one_number_only() {
        let numbers = said("rate 900, kiraya 900");
        assert_eq!(numbers.len(), 2, "{numbers:?}");
        assert_eq!(
            unaccounted(&numbers, &[], &[], ["900"].into_iter()).len(),
            1
        );
        assert!(unaccounted(&numbers, &[], &[], ["900", "900"].into_iter()).is_empty());
    }

    fn boxes(pairs: &[(&str, &str)]) -> Vec<DraftField> {
        pairs
            .iter()
            .map(|(key, text)| DraftField {
                key: (*key).to_owned(),
                text: (*text).to_owned(),
                source: FieldSource::Question,
                required: false,
                old: None,
            })
            .collect()
    }

    /// The places of a message that no box has to hold, and the numbers it still owes, for the
    /// texts of the boxes given.
    fn owed(question: &str, texts: &[&str]) -> (Vec<usize>, Vec<i64>) {
        let numbers = said(question);
        let owes = owes_no_box(question, numbers.len());
        let lost = unaccounted(&numbers, &owes, &[], texts.iter().copied());
        (owes, lost.into_iter().map(|(_, q)| q.number).collect())
    }

    /// The numbers of a date are set aside by their place: the same digits elsewhere in the message
    /// are still his amounts (money review, S1).
    #[test]
    fn a_date_sets_aside_its_own_places_and_no_other() {
        // The year of the date is no amount, the 2026 after it is.
        let (owes, lost) = owed("05-10-2026 ko akram se 2026 aaye", &["2026"]);
        assert_eq!(owes, [0, 1, 2]);
        assert!(lost.is_empty(), "{lost:?}");
        let (_, lost) = owed("05-10-2026 ko akram se 2026 aaye", &[]);
        assert_eq!(lost, [2026]);
        // Lost at the place after the date: the amount at place 3 is paid, place 4 is not.
        let (owes, lost) = owed("05-10-2026 ko akram se 5000 aaye 2026 mazdoori", &["5000"]);
        assert_eq!(owes, [0, 1, 2]);
        assert_eq!(lost, [2026]);
        // "12 hazar" is not paid by the month 12 of its date.
        let (owes, lost) = owed("12-12-2026 ko akram ko 5000 aur 12 hazar diye", &["5000"]);
        assert_eq!(owes, [0, 1, 2]);
        assert_eq!(lost, [12000]);
        // A year-like amount beside a month word with no day is an amount of his.
        let (owes, lost) = owed("akram se 5000 aaye aur nov 2050 bijli bill diya", &["5000"]);
        assert!(owes.is_empty(), "{owes:?}");
        assert_eq!(lost, [2050]);
        // A comma between amounts does not move the date.
        let (owes, lost) = owed(
            "akram ko 25 hazar, 500 kiraya diya 5 oct 2025 ko",
            &["25000", "500"],
        );
        assert_eq!(owes, [2, 3]);
        assert!(lost.is_empty(), "{lost:?}");
    }

    #[test]
    fn a_line_given_back_is_found_where_it_stands_as_a_whole_line() {
        let places = |question: &str, lines: &[&str]| {
            let numbers = figures::question_numbers(question);
            let lines: Vec<String> = lines.iter().map(|l| (*l).to_owned()).collect();
            given_back_places(question, &lines, &numbers)
        };
        // The line stands twice: inside the first line and alone at the end. The one alone is it.
        let said = "akram se 5000 aaye 2000 mazdoori kaat ke, arshad ko 3000 diye, 2000 mazdoori";
        assert_eq!(places(said, &["2000 mazdoori"]), [3]);
        // After a joiner, a semicolon, a new line: also a whole line.
        let said = "akram se 5000 aaye 2000 mazdoori kaat ke aur 2000 mazdoori";
        assert_eq!(places(said, &["2000 mazdoori"]), [2]);
        assert_eq!(
            places("akram 5000 2000 kiraya; 2000 kiraya", &["2000 kiraya"]),
            [2]
        );
        assert_eq!(
            places("akram 5000 2000 kiraya\n2000 kiraya", &["2000 kiraya"]),
            [2]
        );
        // "or" before a digit is no joiner (it is part of the line), and a thousands comma is no cut
        // (money recheck 2, loss 2).
        let said = "akram se 5000 aaye or 2000 mazdoori, arshad ko 3000 diye, 2000 mazdoori";
        assert_eq!(places(said, &["2000 mazdoori"]), [3]);
        assert_eq!(
            places("akram 5,000 2000 kiraya, 2000 kiraya", &["2000 kiraya"]),
            [2]
        );
        assert_eq!(
            places(
                "aaj ki wasooliyan: akram 5000 2000 kiraya, 2000 kiraya",
                &["2000 kiraya"]
            ),
            [2]
        );
        // The parts made here are the lines the list reads (`list::lines_of`).
        for said in [
            "akram se 5000 aaye or 2000 mazdoori, arshad ko 3000 diye, 2000 mazdoori",
            "akram 5,000 2000 kiraya aur arshad 3000;\nbilal 1500 or 2000 bhi",
            "aaj ki 3 wasooliyan: akram 5000, arshad 3000 aur bilal 100",
            "akram 5000 aor arshad 3000 and bilal 100",
            "اکرم 5000 اور ارشد 3000، بلال 100",
            "akram 5000 or 3000 arshad, 2000 aur",
        ] {
            let made: Vec<String> = pieces_of(said).into_iter().map(|(text, _)| text).collect();
            assert_eq!(made, super::list::lines_of(said), "{said}");
        }
        // One place only (the line is its whole message part): found as before.
        assert_eq!(places("akram 5000, 2000 kiraya", &["2000 kiraya"]), [1]);
        // Double spaces in his words: the line is still found by where it stands.
        assert_eq!(
            places(
                "akram 5000 2000 kiraya kaat ke,   2000  kiraya",
                &["2000 kiraya"]
            ),
            [2]
        );
        // Twice, no whole line among them (cut by names): ambiguous, nothing is given back.
        assert!(places("akram 2000 kiraya arshad 2000 kiraya hai", &["2000 kiraya"]).is_empty());
    }

    #[test]
    fn a_number_from_a_button_is_no_waiting_number() {
        let mut fields = boxes(&[("amount", "600")]);
        assert_eq!(said_number_texts(DraftAction::Payment, &fields), ["600"]);
        for field in &mut fields {
            field.source = FieldSource::Button;
        }
        // The balance the screen button gives is the books' number, never one he said.
        assert!(said_number_texts(DraftAction::Payment, &fields).is_empty());
    }

    #[test]
    fn a_line_holds_a_number_only_whole() {
        assert!(holds_whole("10 hazar mazdoori", "10 hazar"));
        assert!(holds_whole("10 Hazar mazdoori", "10 hazar"));
        assert!(holds_whole("arshad 1500 bijli bill", "1500"));
        assert!(!holds_whole("arshad 1500 bijli bill", "500"));
        assert!(!holds_whole("arshad 25000 bijli bill", "5000"));
        assert!(holds_whole("5000", "5000"));
        assert!(!holds_whole("akram", ""));
    }

    /// A later line of a general entry asks its amount only once the line is begun.
    #[test]
    fn a_general_line_asks_only_when_it_is_begun() {
        let ask = |pairs: &[(&str, &str)]| asking_boxes(pairs.iter().copied()) > 0;
        assert!(ask(&[("l1_amount", "")]));
        assert!(ask(&[("l2_amount", "")]));
        assert!(!ask(&[
            ("l3_amount", ""),
            ("l3_account", ""),
            ("l3_side", "")
        ]));
        assert!(ask(&[("l3_amount", ""), ("l3_account", "a21")]));
        assert!(ask(&[("l10_amount", ""), ("l10_narration", "x")]));
        assert!(!ask(&[("l10_amount", ""), ("l9_account", "a21")]));
        assert!(!ask(&[("l3_amount", "5"), ("amount", "5000")]));
        assert!(ask(&[("amount", "")]));
        assert!(!ask(&[("opening_amount", "")]));
        assert!(ask(&[("rate", "")]));
    }

    /// Numbers under 100 are looked for only beside a word of weight or packs, only when a card has
    /// the box, and never when the numbers of the words do not add up.
    #[test]
    fn small_numbers_are_measured_only_where_the_words_are_sure() {
        let fruit = boxes(&[("qty", ""), ("weight", ""), ("rate", "")]);
        let places = |question: &str, fields: &[DraftField]| {
            measured_places(question, &said(question), std::iter::once(fields))
        };
        assert_eq!(places("5 peti saib 900 rate wazan 50 kilo", &fruit), [0, 2]);
        assert_eq!(places("wazan 50kg", &fruit), [0]);
        // A weight that names a pack is no weight.
        assert!(places("2 peti aam 10 kilo wali, 1500 rate", &fruit).len() == 1);
        assert_eq!(places("2 peti aam 10 kilo wali, 1500 rate", &fruit), [0]);
        assert_eq!(places("2 peti aam 10 kilo ki peti 1500 rate", &fruit), [0]);
        // "ki", "ka" and "ke" name a pack only when a pack word follows: "50 kilo ka maal" is a weight.
        assert_eq!(places("wazan 50 kilo ka maal", &fruit), [0]);
        assert_eq!(places("2 peti aam 10 kilo ke peti 1500 rate", &fruit), [0]);
        // Days, people and counts of other things are never looked for.
        assert!(places("15 tarikh ko 5 admi 10 din baad 2 qistein", &fruit).is_empty());
        // No box for it: no place.
        let receipt = boxes(&[("party", ""), ("amount", "")]);
        assert!(places("50 kilo aam 5 peti", &receipt).is_empty());
        // The numbers of the words do not add up to the numbers of the message: nothing is given.
        assert!(places("3 lakh 50 hazar ka maal 5 peti", &fruit).is_empty());
        assert!(places("1,5 lakh ka maal 5 peti", &fruit).is_empty());
        // A spelled number is no digit word: the count does not add up, so nothing is given.
        assert!(places("das hazar ka maal 5 peti", &fruit).is_empty());
        // A small cost beside its cost word is checked when the card has a box for that cost
        // (money review, R4): "mazdoori 80", "80 mazdoori", "kiraya 50 fi peti".
        let trip = boxes(&[("l1_labour", ""), ("l1_freight", "")]);
        assert_eq!(places("safar pe saib kharide mazdoori 80", &trip), [0]);
        assert_eq!(places("saib kharide 80 mazdoori", &trip), [0]);
        assert_eq!(places("saib kharide kiraya 50 fi peti", &trip), [0]);
        assert_eq!(places("kiraya 1500 mazdoori 80", &trip), [1]);
        assert_eq!(places("15 tarikh ko 5 admi mazdoori 80", &trip), [2]);
        // No box for the cost: no place. A day or a count with no cost word: none.
        assert!(places("saib kharide mazdoori 80", &fruit).is_empty());
        // A count of men, days or vehicles beside the cost word is no cost.
        assert!(places("kiraya 2 trolley 1500", &trip).is_empty());
        assert!(places("mazdoori 5 admi 600", &trip).is_empty());
        assert!(places("labour 3 bande 900", &trip).is_empty());
        assert!(places("3 din ki mazdoori 900", &trip).is_empty());
        // A cost word first and a count word after: a count only when an amount follows in the same
        // part ("mazdoori 5 admi 600"). "mazdoori 80 mazdoor ko di" is the labour itself (money
        // recheck 2, loss 1).
        assert_eq!(places("mazdoori 80 mazdoor ko di", &trip), [0]);
        assert_eq!(places("mazdoori 70 bande ko di", &trip), [0]);
        assert_eq!(places("mazdoori 50 log ko", &trip), [0]);
        assert_eq!(places("مزدوری 80 مزدور کو دی", &trip), [0]);
        assert_eq!(places("mazdoori 80 mazdoor ko di, kiraya 1500", &trip), [0]);
        assert!(places("mazdoori 5 admi, kiraya 1500", &trip).len() == 1);
        // The amount must stand right after the count word (one link word between at most), so a
        // later amount of another entry never turns a real small cost into a count (recheck 3, R3).
        assert_eq!(
            places(
                "safar pe mazdoori 80 mazdoor ko di aur 30 peti saib 900 rate",
                &trip
            ),
            [0]
        );
        assert_eq!(places("mazdoori 5 admi ka 600 rupay", &trip).len(), 0);
        // A currency sign glued to the number is no word: "80/-", "80rs" (recheck 3, R4).
        assert_eq!(places("mazdoori 80/-", &trip), [0]);
        assert_eq!(places("mazdoori 80rs", &trip), [0]);
        assert_eq!(places("kiraya 50rs", &trip), [0]);
        assert_eq!(places("80/- mazdoori", &trip), [0]);
        // The cost number stays checked when the word after it is not a count.
        assert_eq!(places("mazdoori 80 rupay", &trip), [0]);
        assert_eq!(places("mazdoori 80 di", &trip), [0]);
        assert!(places("15 tarikh ko 5 admi 10 din baad", &trip).is_empty());
        // A percent only with a rule value box.
        let rule = boxes(&[("value", "")]);
        assert_eq!(places("commission 5% rakhna hai", &rule), [0]);
        assert!(places("commission 5% rakhna hai", &fruit).is_empty());
    }

    /// A phone he said is no amount: it owes no box, whole or in two parts. An amount never does.
    #[test]
    fn a_phone_he_said_owes_no_box() {
        let owes = |question: &str| owes_no_box(question, said(question).len());
        assert_eq!(
            owes("akram ka number 0300 1234567 hai uski wasooli"),
            [0, 1]
        );
        assert_eq!(owes("kal akram 0300-1234567 ne paise diye"), [0, 1]);
        assert_eq!(owes("akram ka number 03001234567 hai"), [0]);
        assert_eq!(owes("akram se 5000 aaye 0300-1234567 number hai"), [1, 2]);
        // An amount, a code or a year is not a phone.
        assert!(owes("akram se 5000 aaye").is_empty());
        assert!(owes("akram se 0300 aaye 1234567 ka maal").is_empty());
        assert!(owes("akram se 300 1234567 aaye").is_empty());
        assert!(owes("akram se 05000 aaye").is_empty());
        // A leading-zero code followed by a lakh amount (6 digits) is no phone.
        assert!(owes("akram code 0150 250000 wasool").is_empty());
        // Urdu digits are the same digits.
        assert_eq!(owes("akram ka number ۰۳۰۰ ۱۲۳۴۵۶۷ hai"), [0, 1]);
    }
}
