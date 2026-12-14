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

use mandi_services::core::error::{ErrorCode, FieldError};
use mandi_services::core::money::parse_weight;
use mandi_services::domain::figures::{NumberUnit, QuestionNumber};
use mandi_services::{ServiceError, figures};
use serde_json::{Value, json};

use super::decide::{self, Decision};
use super::engine::{self, Found, Read};
use super::frame::{self, Direction, Frame, Kind, Step};
use super::keys::{self, FieldKind, FieldSpec};
use super::state::CardState;
use super::{
    DraftAction, DraftEntryRef, EditRefusal, FieldSource, edit, find, hear, list, phase_b, resolve,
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
    if key != "item" || value.is_empty() {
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
                let said = match quoted(messages, value) {
                    Some(words) => Some(words),
                    None => match word_for_same_record(run, card, key, value, messages)? {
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
    // Every amount he said is in a box, or the card is not made (G1).
    if then.is_none()
        && let Some(draft) = &finished.draft
        && !asks_a_number(
            draft
                .fields
                .iter()
                .map(|f| (f.key.as_str(), f.text.as_str())),
        )
        && let Some(lost) = unaccounted(
            env.numbers,
            &hear::taken_back(env.question),
            draft.fields.iter().map(|f| f.text.as_str()),
        )
    {
        run.d.runtime.take_card(&draft.draft_id);
        return Ok(lost_amount(&lost));
    }
    Ok(Prepared::Card(Box::new(finished)))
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

/// The first amount of his message that is in no box of the cards (G1): a second entry that was
/// lost, a freight that has no box. Small numbers (a count, a day) and months, days, years and
/// percents are not looked for here.
/// True when a box that takes a number is empty: the card asks for it, so nothing is lost.
fn asks_a_number<'a>(mut boxes: impl Iterator<Item = (&'a str, &'a str)>) -> bool {
    boxes.any(|(key, text)| {
        text.is_empty()
            && (key.contains("amount")
                || matches!(
                    key,
                    "rate" | "qty" | "weight" | "value" | "freight" | "paid_now"
                ))
    })
}

fn unaccounted<'a>(
    numbers: &[QuestionNumber],
    back: &[usize],
    texts: impl Iterator<Item = &'a str>,
) -> Option<QuestionNumber> {
    // Each number of the boxes pays for one number of the message: "5000 5000" is two amounts.
    let mut runs: Vec<String> = texts.flat_map(digit_runs).collect();
    let take = |runs: &mut Vec<String>, wanted: &str| {
        runs.iter()
            .position(|run| run == wanted)
            .map(|at| runs.remove(at))
            .is_some()
    };
    for (at, q) in numbers.iter().enumerate() {
        if back.contains(&at)
            || !matches!(q.unit, NumberUnit::Plain | NumberUnit::Amount)
            || q.number < 100
        {
            continue;
        }
        if take(&mut runs, &q.number.to_string()) {
            continue;
        }
        let parts = digit_runs(&q.text);
        if !parts.is_empty() && parts.iter().all(|part| runs.contains(part)) {
            for part in &parts {
                take(&mut runs, part);
            }
            continue;
        }
        return Some(q.clone());
    }
    None
}

fn lost_amount(number: &QuestionNumber) -> Prepared {
    wrong(
        "entries",
        &format!(
            "the amount {} of his message is in no box of the entry: give it in its box, or give \
             one entry for each amount",
            number.text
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
        if frame.who.is_empty()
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
        if frame.entry.is_empty()
            && frame.who.is_empty()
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
            match (engine::record_in(run, env.question), amounts) {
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
        let new = if frame.entry.is_empty() {
            if frame.who.is_empty() {
                name_from_words(run, &mut frame)?;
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
            head_not_found(run, card, frame);
            Ok(unknown)
        })?);
    }
    // The rows are made to agree with the lines of the message first: a number is lost only when
    // no row holds it after that.
    let unread = list::agree(run, env.question, &mut built);
    let asks = built.iter().any(|(card, _)| {
        asks_a_number(
            card.fields
                .iter()
                .map(|f| (f.key.as_str(), f.text.as_str())),
        )
    });
    if !asks
        && let Some(lost) = unaccounted(
            env.numbers,
            &hear::taken_back(env.question),
            // A line given back to the owner is not lost: the owner sees it.
            built
                .iter()
                .flat_map(|(card, _)| card.fields.iter().map(|f| f.text.as_str()))
                .chain(unread.iter().map(String::as_str)),
        )
    {
        return Ok(lost_amount(&lost));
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
    let Prepared::Card(finished) = first else {
        return Ok(first);
    };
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
    let asks = std::iter::once(&draft.fields)
        .chain(rest.iter().map(|card| &card.fields))
        .any(|fields| asks_a_number(fields.iter().map(|f| (f.key.as_str(), f.text.as_str()))));
    if !asks
        && let Some(lost) = unaccounted(
            env.numbers,
            &hear::taken_back(env.question),
            draft
                .fields
                .iter()
                .chain(rest.iter().flat_map(|card| card.fields.iter()))
                .map(|f| f.text.as_str()),
        )
    {
        run.d.runtime.take_card(&draft.draft_id);
        return Ok(lost_amount(&lost));
    }
    run.d.runtime.put_queue(&conv.id, rest);
    // The card on screen shows the entries that wait behind it (a later `shown_card` does the same).
    let mut finished = finished;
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
    let rows = match rows_of(run, env, args) {
        Ok(rows) => rows,
        Err(prepared) => return Ok(prepared),
    };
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
