//! `find_entry` (PRD FR-7.87, FR-7.95, plan 113 Section 11): the saved entry that an edit, or a
//! question about it, names. Read only.
//!
//! The app's own understanding and the model's tool both come here. An amount is only ever a
//! number the Owner wrote: the tool takes a `q.n` reference for it, never a number of the model's
//! own (rule W7). A cancelled entry is never found.
//!
//! Example (E2E-76, after Events 1 to 5): `type: receipt, party: اکرم, date: today` finds one entry,
//! وصولی 1 of `10000`.

use mandi_services::ServiceError;
use mandi_services::assistant_entries::{self, EntryFilter, FoundEntry};
use mandi_services::core::dates::BusinessDate;
use mandi_services::core::vouchers::VoucherType;
use mandi_services::domain::figures::{self, NumberUnit, QuestionNumber};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use ts_rs::TS;

use super::{DraftAction, hear};
use crate::answer::AnswerName;
use crate::results::{Money, NameVal, Node, Val};
use crate::tools::{self, Draft, Env, State, Stop, ToolError};

/// The most entries offered as buttons.
pub const MAX_MATCHES: usize = 5;

/// The name of the model's tool.
pub const TOOL: &str = "find_entry";

/// One saved entry (or record) an edit can name: what a "کون سا؟" button shows, and what "کھولیں"
/// opens.
///
/// Example: وصولی 1 is `{ key: "vo1", action: "receipt", id: 1, number: 1, date: "2026-10-10",
/// name: اکرم, amount: "10000" }`. A commission rule has no number, date or amount.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct DraftEntryRef {
    /// The key a button sends back: a prefix and the id. `vo` a voucher, `fr` a پھل entry, and the
    /// record prefixes of a card box (`a` account, `i` item ...).
    pub key: String,
    /// What kind of entry it is: the card it opens.
    pub action: DraftAction,
    /// The id in its own table.
    #[ts(type = "number")]
    pub id: i64,
    /// Its number in its series, if it has one.
    #[ts(type = "number | null")]
    pub number: Option<i64>,
    /// Its day, `YYYY-MM-DD`, if it has one.
    pub date: Option<String>,
    /// The party, partner, head or record it is about. Null for a جنرل.
    pub name: Option<AnswerName>,
    /// Its amount as the digits of whole rupees, if it has one.
    pub amount: Option<String>,
}

/// What to look for. Every part left empty is not looked at.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EntryQuery {
    /// The kinds of entry. Empty is every voucher type and پھل. Actions that are no voucher and no
    /// پھل are ignored.
    pub actions: Vec<DraftAction>,
    /// The number in its series.
    pub number: Option<i64>,
    /// The account.
    pub account_id: Option<i64>,
    /// The partner.
    pub partner_id: Option<i64>,
    /// The head of a دکان خرچہ.
    pub expense_head_id: Option<i64>,
    /// The day of the entry.
    pub date: Option<BusinessDate>,
    /// The amount in whole rupees, as the Owner typed it.
    pub rupees: Option<i64>,
}

/// What a search gave.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entries {
    /// Only سرمایہ was asked for and the partner section is locked (PRD FR-7.82).
    Locked,
    /// The entries that fit, newest first, at most [`MAX_MATCHES`]. Empty when none fits.
    Found(Vec<(DraftEntryRef, Option<FoundEntry>)>),
}

/// The actions that name a voucher type, with it.
const VOUCHER_ACTIONS: [(DraftAction, VoucherType); 13] = [
    (DraftAction::Receipt, VoucherType::Receipt),
    (DraftAction::Payment, VoucherType::Payment),
    (DraftAction::Advance, VoucherType::Advance),
    (DraftAction::ShopExpense, VoucherType::ShopExpense),
    (DraftAction::PersonalExpense, VoucherType::PersonalExpense),
    (DraftAction::PersonalReturn, VoucherType::PersonalReturn),
    (DraftAction::MoneyLent, VoucherType::MoneyLent),
    (DraftAction::MoneyLentReturn, VoucherType::MoneyLentReturn),
    (DraftAction::General, VoucherType::General),
    (DraftAction::CapitalIn, VoucherType::CapitalIn),
    (DraftAction::CapitalOut, VoucherType::CapitalOut),
    (DraftAction::KhataOut, VoucherType::KhataOut),
    (DraftAction::KhataIn, VoucherType::KhataIn),
];

/// The voucher type an action is saved as. A payable khata is paid by an ادائیگی (FR-16.15).
#[must_use]
pub fn voucher_type_of(action: DraftAction) -> Option<VoucherType> {
    if action == DraftAction::PayableKhataPayment {
        return Some(VoucherType::Payment);
    }
    VOUCHER_ACTIONS
        .iter()
        .find(|(a, _)| *a == action)
        .map(|(_, t)| *t)
}

/// The action of a voucher type.
#[must_use]
pub fn action_of_type(voucher_type: VoucherType) -> Option<DraftAction> {
    VOUCHER_ACTIONS
        .iter()
        .find(|(_, t)| *t == voucher_type)
        .map(|(a, _)| *a)
}

fn is_capital(action: DraftAction) -> bool {
    matches!(action, DraftAction::CapitalIn | DraftAction::CapitalOut)
}

fn entry_ref(prefix: &str, action: DraftAction, found: &FoundEntry) -> DraftEntryRef {
    let name = (!found.name_ur.is_empty() || !found.name_en.is_empty()).then(|| AnswerName {
        name_ur: found.name_ur.clone(),
        name_en: found.name_en.clone(),
        tag: found.tag.clone(),
        code: found.code.clone(),
    });
    DraftEntryRef {
        key: format!("{prefix}{}", found.id),
        action,
        id: found.id,
        number: Some(found.number),
        date: Some(found.date.clone()),
        name,
        amount: Some(found.amount.clone()),
    }
}

/// The entries that fit, newest first. سرمایہ entries are never given while the partner section is
/// locked.
///
/// # Errors
/// `ServiceError::Db`, `ServiceError::Data`.
pub fn find(
    ctx: &mandi_services::Context,
    query: &EntryQuery,
    partner_locked: bool,
) -> Result<Entries, ServiceError> {
    let any = query.actions.is_empty();
    if partner_locked && !any && query.actions.iter().all(|a| is_capital(*a)) {
        return Ok(Entries::Locked);
    }
    let mut types: Vec<VoucherType> = if any {
        VOUCHER_ACTIONS.iter().map(|(_, t)| *t).collect()
    } else {
        query
            .actions
            .iter()
            .filter_map(|a| voucher_type_of(*a))
            .collect()
    };
    if partner_locked {
        types.retain(|t| !matches!(t, VoucherType::CapitalIn | VoucherType::CapitalOut));
    }
    types.dedup();
    let mut filter = EntryFilter {
        with_buyer_advance: types.contains(&VoucherType::Advance),
        types,
        number: query.number,
        account_id: query.account_id,
        partner_id: query.partner_id,
        expense_head_id: query.expense_head_id,
        date: query.date,
        rupees: query.rupees,
    };
    let limit = u32::try_from(MAX_MATCHES).unwrap_or(u32::MAX);
    let mut found: Vec<(DraftEntryRef, Option<FoundEntry>)> = Vec::new();
    // An empty list of types means every type to the query, so it is only asked with some.
    if !filter.types.is_empty() {
        for row in assistant_entries::vouchers(ctx, &filter, limit)? {
            if let Some(action) = row.voucher_type.and_then(action_of_type) {
                found.push((entry_ref("vo", action, &row), Some(row)));
            }
        }
    }
    if (any || query.actions.contains(&DraftAction::Fruit)) && query.expense_head_id.is_none() {
        filter.types = Vec::new();
        for row in assistant_entries::fruit(ctx, &filter, limit)? {
            found.push((entry_ref("fr", DraftAction::Fruit, &row), Some(row)));
        }
    }
    found.sort_by(|a, b| b.0.date.cmp(&a.0.date).then(b.0.id.cmp(&a.0.id)));
    found.truncate(MAX_MATCHES);
    Ok(Entries::Found(found))
}

// ---- the model's tool ------------------------------------------------------------------------

/// The input of the tool. Every part may be null.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct ToolInput {
    /// The word of the kind of entry (`receipt`, `shop_expense`, `fruit` ...).
    #[serde(default, rename = "type")]
    entry_type: Option<String>,
    /// The entry's number: a number of the question (`q.n1`), or that number itself.
    #[serde(default)]
    number: Option<Value>,
    /// A record a `find` result showed (`r1.matches.0` or `a20`).
    #[serde(default)]
    party_ref: Option<String>,
    /// `YYYY-MM-DD` or the date of a `period` result.
    #[serde(default)]
    date: Option<String>,
    /// The amount: a number of the question (`q.n1`) and nothing else.
    #[serde(default)]
    amount_ref: Option<String>,
}

/// The words `type` may hold.
fn type_words() -> Vec<String> {
    VOUCHER_ACTIONS
        .iter()
        .map(|(a, _)| *a)
        .chain([DraftAction::Fruit])
        .map(|a| a.word().to_owned())
        .collect()
}

pub(super) fn owners_number(env: &Env<'_>, path: &str) -> Option<QuestionNumber> {
    let n: usize = path.strip_prefix("q.n")?.parse().ok()?;
    env.numbers.get(n.checked_sub(1)?).cloned()
}

fn unknown_number(env: &Env<'_>, field: &str) -> ToolError {
    ToolError::new(
        "ERR_UNKNOWN_REFERENCE",
        field,
        "only a number the Owner wrote in this question, named as q.n1",
    )
    .allowed((1..=env.numbers.len()).map(|n| format!("q.n{n}")).collect())
}

/// False for a number that only stands inside a date ("10-10-2026"): it is no amount and no entry
/// number.
fn said_apart_from_dates(env: &Env<'_>, wanted: &QuestionNumber) -> bool {
    figures::question_numbers(&hear::without_dates(env.question))
        .iter()
        .any(|q| q.number == wanted.number && q.unit == wanted.unit)
}

/// The query a tool input asks for, every part checked.
fn query_of(env: &Env<'_>, state: &State, input: &ToolInput) -> Result<EntryQuery, ToolError> {
    let mut query = EntryQuery::default();
    if let Some(word) = input.entry_type.as_deref() {
        let action = DraftAction::ALL
            .into_iter()
            .find(|a| a.word() == word)
            .filter(|a| voucher_type_of(*a).is_some() || *a == DraftAction::Fruit)
            .ok_or_else(|| {
                ToolError::new("ERR_FORMAT_INVALID", "type", "not a kind of entry")
                    .allowed(type_words())
            })?;
        query.actions.push(action);
    }
    if let Some(number) = &input.number {
        let found = match number {
            Value::String(path) => owners_number(env, path),
            Value::Number(n) => n
                .as_i64()
                .and_then(|n| env.numbers.iter().find(|q| q.number == n).cloned()),
            _ => None,
        };
        let found = found
            .filter(|q| q.unit == NumberUnit::Plain && said_apart_from_dates(env, q))
            .ok_or_else(|| unknown_number(env, "number"))?;
        query.number = Some(found.number);
    }
    if let Some(path) = input.amount_ref.as_deref() {
        let found = owners_number(env, path)
            .filter(|q| matches!(q.unit, NumberUnit::Plain | NumberUnit::Amount))
            .filter(|q| said_apart_from_dates(env, q))
            .ok_or_else(|| unknown_number(env, "amount_ref"))?;
        query.rupees = Some(found.number);
    }
    if let Some(text) = input.party_ref.as_deref() {
        let record = tools::record(env, state, text, "party_ref")?;
        match record.prefix.as_str() {
            "a" => query.account_id = Some(record.id),
            "s" => query.partner_id = Some(record.id),
            "h" => query.expense_head_id = Some(record.id),
            _ => {
                return Err(ToolError::new(
                    "ERR_UNKNOWN_REFERENCE",
                    "party_ref",
                    "an account, a partner or an expense head",
                ));
            }
        }
    }
    if let Some(text) = input.date.as_deref() {
        query.date =
            tools::date_arg(env, state, text, "date")?.and_then(|d| BusinessDate::parse_iso(&d));
    }
    Ok(query)
}

fn node_of(entry: &DraftEntryRef, found: Option<&FoundEntry>) -> Node {
    let mut fields = vec![
        ("key", Node::Str(entry.key.clone())),
        ("type", Node::Str(entry.action.word().to_owned())),
    ];
    if let Some(number) = entry.number {
        fields.push(("number", Node::Val(Val::Count(number))));
    }
    if let Some(date) = &entry.date {
        fields.push(("date", Node::Val(Val::Date(date.clone()))));
    }
    if let Some(name) = &entry.name {
        fields.push((
            "name",
            Node::Val(Val::Name(NameVal {
                name_ur: name.name_ur.clone(),
                name_en: name.name_en.clone(),
                tag: name.tag.clone(),
                code: name.code.clone(),
            })),
        ));
    }
    if let Some(found) = found {
        fields.push((
            "amount",
            Node::Val(Val::Money(Money::plain(found.amount_paisa))),
        ));
    }
    Node::obj(fields)
}

/// The search of a `find_entry` input: run by the tool, and again by `prepare_entry` for an edit.
pub(super) fn again(env: &Env<'_>, state: &State, args: &Value) -> Result<Entries, Stop> {
    let input: ToolInput = tools::input(args)?;
    let query = query_of(env, state, &input)?;
    find(env.ctx, &query, env.partner_locked).map_err(tools::service_stop)
}

/// The tool `find_entry`: read only. Its result holds each entry's amount as a figure the answer
/// may cite, never as text the model could change.
///
/// # Errors
/// [`Stop::Error`] for an input that is not allowed; [`Stop::Locked`] for سرمایہ while locked.
pub fn tool(env: &Env<'_>, state: &State, args: &Value) -> Result<Draft, Stop> {
    let found = match again(env, state, args)? {
        Entries::Locked => return Err(Stop::Locked),
        Entries::Found(found) => found,
    };
    let matches: Vec<Node> = found
        .iter()
        .map(|(entry, row)| node_of(entry, row.as_ref()))
        .collect();
    let count = i64::try_from(matches.len()).unwrap_or_default();
    let node = Node::obj(vec![
        ("found", Node::Val(Val::Count(count))),
        ("matches", Node::List(matches)),
    ]);
    let mut draft = Draft::new(TOOL, json!(args), node);
    draft.partner_data = found.iter().any(|(entry, _)| is_capital(entry.action));
    Ok(draft)
}
