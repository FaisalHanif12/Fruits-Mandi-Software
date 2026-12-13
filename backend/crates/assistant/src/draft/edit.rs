//! Edits through the panel (PRD FR-7.95 to FR-7.100, plan 113 T6, Sections 4.2, 17 and 24).
//!
//! The app finds the saved entry, loads it into the boxes of its own entry card with the saved text
//! beside each (`old`), and puts in what the Owner said. It saves nothing: the panel loads the
//! record again and sends the screen's own edit command with origin assistant, a reason and the
//! sign. Reason and sign are never boxes of the draft, so no part of the assistant sees them.
//!
//! What the screen refuses is refused here, with the screen's own code: a changed date, a closed
//! month, goods that moved on, a rule that saved lines used.
//!
//! Money: no maths. A saved amount is the digits the screen's own open-for-edit read gives, and a
//! new one is the Owner's own number.
//!
//! Example (E2E-76): "wasooli 1 ki raqam 9000" opens وصولی 1 with the amount `9000`, old `10000`.

use mandi_services::core::dates::BusinessDate;
use mandi_services::core::edit::{EntryFlags, LockedReason};
use mandi_services::core::error::{ErrorCode, ErrorValue, FieldError};
use mandi_services::core::expenses::{PersonalExpenseInput, ShopExpenseInput};
use mandi_services::core::fruit::{FruitGetInput, FruitSource};
use mandi_services::core::lent::LentReturnMode;
use mandi_services::core::masters::{MasterKind, MasterRow, format_kg};
use mandi_services::core::money::Paisa;
use mandi_services::core::rules::RulesFilter;
use mandi_services::core::search::SearchScope;
use mandi_services::core::vouchers::{PayableKhatasInput, VoucherEntry, VoucherGetInput};
use mandi_services::{ServiceError, accounts, fruit, masters, partner_code, rules, vouchers};
use serde::Serialize;
use ts_rs::TS;

use super::engine::{self, Found};
use super::find::{self, DraftEntryRef, Entries, EntryQuery, MAX_MATCHES};
use super::hear::{Day, EditRequest, Said, Target};
use super::state::CardState;
use super::{DraftAction, DraftMode, DraftOutcome, FieldSource, edit_ventures, phase_b, resolve};
use crate::answer::{AnswerName, EntryRoute};
use crate::ask::{AskOutcome, AskedRole};
use crate::conversation::Wait;
use crate::run::{Finished, Run};

/// What an edit card says about the entry it changes.
///
/// Example: `{ entry: وصولی 1, version: 1, needs_reopen: false }`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct DraftEdit {
    /// The saved entry. Null while the Owner is asked "کون سا؟".
    pub entry: Option<DraftEntryRef>,
    /// Its version when the card was made. The edit command sends it back, so an entry changed
    /// meanwhile is refused.
    #[ts(type = "number")]
    pub version: i64,
    /// Its day is closed: the save opens the day first, as the screen does.
    pub needs_reopen: bool,
    /// A سرمایہ edit asks the partner code on the card, even while the section is open
    /// (PRD FR-7.95). The code goes only to the save (`origin.code`), never into a field.
    pub needs_partner_code: bool,
}

/// Why no edit card is made.
///
/// Example: a بکری-bound entry gives `ERR_EDIT_NOT_ALLOWED` with the rule `goods_moved`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct EditRefusal {
    /// The screen's own code. `ERR_NOT_FOUND` is "ایسا کوئی اندراج نہیں ملا".
    pub error: FieldError,
    /// The entry that was found, for "کھولیں".
    pub entry: Option<DraftEntryRef>,
}

/// What an edit card remembers. Never stored (rule W13).
#[derive(Debug, Clone)]
pub struct EditState {
    /// What the card shows.
    pub shown: DraftEdit,
    /// The audit word of the record (`voucher`, `account` ...). `None` while asking which.
    pub entity: Option<&'static str>,
    /// The entries offered while the Owner is asked "کون سا؟".
    pub choices: Vec<DraftEntryRef>,
    /// What he said must change, kept until he has chosen.
    pub said: Said,
}

/// A saved record read into the boxes of its card.
#[derive(Debug, Clone)]
pub(super) struct Loaded {
    /// The entry, with the action of the card it opens.
    pub entry: DraftEntryRef,
    /// The audit word of the record.
    pub entity: &'static str,
    /// Its version.
    pub version: i64,
    /// Its day is closed.
    pub needs_reopen: bool,
    /// The saved boxes: key and text. A box of the card that is not named here is empty.
    pub boxes: Vec<(String, String)>,
    /// Boxes of the entry card that its edit does not have (`kind` and `code` are always left out).
    pub dropped: &'static [&'static str],
}

/// What loading a record gave.
#[derive(Debug, Clone)]
pub(super) enum Loading {
    /// It can be edited.
    Ready(Box<Loaded>),
    /// The screen would refuse it.
    Refused(FieldError),
}

// ---- the replies -------------------------------------------------------------------------------

fn local(outcome: AskOutcome) -> Finished {
    let mut finished = Finished::plain(outcome);
    finished.finish_reason = Some("local".to_owned());
    finished
}

/// A refusal in the screen's own words, with the entry to open.
pub(super) fn refused(error: FieldError, entry: Option<DraftEntryRef>) -> Finished {
    let mut finished = local(AskOutcome::ChangeRefused);
    finished.entry_route = entry.as_ref().map(|e| EntryRoute {
        screen: phase_b::route_of(e.action),
        party: None,
        start: None,
    });
    finished.edit_refusal = Some(EditRefusal { error, entry });
    finished
}

/// "ایسا کوئی اندراج نہیں ملا".
pub(super) fn no_such_entry() -> Finished {
    let mut finished = local(AskOutcome::NotFound);
    finished.asked_role = Some(AskedRole::Any);
    finished.edit_refusal = Some(EditRefusal {
        error: FieldError::new(ErrorCode::ErrNotFound, "id"),
        entry: None,
    });
    finished
}

/// The partner code is asked first; the request is kept and read again after it (PRD FR-7.82).
fn locked(action: DraftAction, typed: &str) -> Finished {
    let mut finished = local(AskOutcome::Locked);
    finished.locked = true;
    finished.wait = Some(Wait::Draft {
        action,
        text: Some(typed.to_owned()),
    });
    finished
}

fn is_capital(action: DraftAction) -> bool {
    matches!(action, DraftAction::CapitalIn | DraftAction::CapitalOut)
}

/// `ERR_EDIT_NOT_ALLOWED` with the rule that forbids it.
pub(super) fn not_allowed(rule: &str) -> FieldError {
    FieldError::new(ErrorCode::ErrEditNotAllowed, "id")
        .with("rule", ErrorValue::Text(rule.to_owned()))
}

/// Why the screen would not edit this entry, from the flags its lists show. `None` when it can.
pub(super) fn lock_of(flags: &EntryFlags, cancelled: ErrorCode) -> Option<FieldError> {
    if flags.can_edit {
        return None;
    }
    Some(match flags.locked_reason {
        Some(LockedReason::Cancelled) => FieldError::new(cancelled, "id"),
        Some(LockedReason::MonthClosed) => FieldError::new(ErrorCode::ErrMonthClosed, "date"),
        Some(LockedReason::GardenClosed) => FieldError::new(ErrorCode::ErrGardenClosed, "id"),
        Some(LockedReason::ReturnsStand) => FieldError::new(ErrorCode::ErrReturnExceedsOpen, "id"),
        Some(LockedReason::GoodsMoved) => not_allowed("goods_moved"),
        Some(LockedReason::LotSellerLocked) => not_allowed("lot_seller_locked"),
        None => not_allowed("locked"),
    })
}

/// A rejection of a read as a refusal; every other error stays an error.
fn rejected(error: ServiceError) -> Result<Loading, ServiceError> {
    match error {
        ServiceError::Rejected(list) => match list.into_iter().next() {
            Some(first) => {
                let mut error = FieldError::new(first.code, first.field.as_deref().unwrap_or("id"));
                error.values = first.values;
                Ok(Loading::Refused(error))
            }
            None => Err(ServiceError::Data("an empty rejection".to_owned())),
        },
        other => Err(other),
    }
}

// ---- loading a saved record ----------------------------------------------------------------------

fn record(prefix: &str, id: Option<i64>) -> String {
    id.map_or_else(String::new, |id| format!("{prefix}{id}"))
}

fn flag(on: bool) -> String {
    on.to_string()
}

/// `DD-MM-YYYY` of an open-for-edit read as the card holds a date, `YYYY-MM-DD`.
fn iso(typed: &str) -> String {
    let mut parts = typed.split('-');
    match (parts.next(), parts.next(), parts.next()) {
        (Some(day), Some(month), Some(year)) if year.len() == 4 => format!("{year}-{month}-{day}"),
        _ => typed.to_owned(),
    }
}

fn rupees(amount: Paisa) -> String {
    amount.rupees().to_string()
}

/// A money box that may be empty: 0 stays empty, never "0".
fn rupees_or_empty(amount: Paisa) -> String {
    if amount == Paisa::ZERO {
        String::new()
    } else {
        rupees(amount)
    }
}

fn boxes<const N: usize>(list: [(&str, String); N]) -> Vec<(String, String)> {
    list.into_iter()
        .map(|(key, text)| (key.to_owned(), text))
        .collect()
}

fn is_payable_khata(run: &Run<'_>, account_id: i64) -> Result<bool, ServiceError> {
    Ok(
        vouchers::payable_khatas(&run.snap, &PayableKhatasInput::default())?
            .rows
            .iter()
            .any(|row| row.account_id == account_id),
    )
}

/// A جنرل card has this many lines; a longer one is edited on its screen.
const CARD_LINES: usize = 10;

fn load_voucher(run: &Run<'_>, entry: &DraftEntryRef) -> Result<Loading, ServiceError> {
    let editable = match vouchers::open_for_edit(&run.snap, &VoucherGetInput { id: entry.id }) {
        Ok(editable) => editable,
        Err(error) => return rejected(error),
    };
    if let Some(error) = lock_of(&editable.row.flags, ErrorCode::ErrVoucherCancelled) {
        return Ok(Loading::Refused(error));
    }
    let mut dropped: &'static [&'static str] = &[];
    let (action, saved) = match &editable.entry {
        VoucherEntry::Receipt(p) => (
            DraftAction::Receipt,
            boxes([
                ("party", record("a", Some(p.account_id))),
                ("amount", p.amount.clone()),
                ("date", iso(&p.date)),
                ("collector", record("t", p.collector_staff_id)),
                ("narration", p.narration.clone()),
            ]),
        ),
        VoucherEntry::Payment(p) if is_payable_khata(run, p.account_id)? => (
            DraftAction::PayableKhataPayment,
            boxes([
                ("khata", record("a", Some(p.account_id))),
                ("amount", p.amount.clone()),
                ("date", iso(&p.date)),
                ("narration", p.narration.clone()),
            ]),
        ),
        VoucherEntry::Payment(p) => (
            DraftAction::Payment,
            boxes([
                ("party", record("a", Some(p.account_id))),
                ("amount", p.amount.clone()),
                ("date", iso(&p.date)),
                ("reason", p.reason.clone()),
                ("narration", p.narration.clone()),
            ]),
        ),
        VoucherEntry::Advance(p) => {
            // A saved پیشگی is a seller's: it has no reason of its own (PRD FR-15.11).
            dropped = &["reason"];
            (
                DraftAction::Advance,
                boxes([
                    ("party", record("a", Some(p.seller_account_id))),
                    ("amount", p.amount.clone()),
                    ("date", iso(&p.date)),
                    ("expected_goods", p.expected_goods.clone()),
                    ("take_off_balance", flag(p.take_off_balance)),
                    ("narration", p.narration.clone()),
                ]),
            )
        }
        VoucherEntry::ShopExpense(p) => (DraftAction::ShopExpense, shop_boxes(p)),
        VoucherEntry::PersonalExpense(p) => (DraftAction::PersonalExpense, personal_boxes(p)),
        VoucherEntry::PersonalReturn(p) => (
            DraftAction::PersonalReturn,
            boxes([
                ("partner", record("s", p.partner_id)),
                ("amount", p.amount.clone()),
                ("date", iso(&p.date)),
                ("narration", p.narration.clone().unwrap_or_default()),
            ]),
        ),
        VoucherEntry::CapitalIn(p) | VoucherEntry::CapitalOut(p) => (
            if matches!(editable.entry, VoucherEntry::CapitalIn(_)) {
                DraftAction::CapitalIn
            } else {
                DraftAction::CapitalOut
            },
            boxes([
                ("partner", record("s", p.partner_id)),
                ("amount", p.amount.clone()),
                ("date", iso(&p.date)),
                ("narration", p.narration.clone().unwrap_or_default()),
            ]),
        ),
        VoucherEntry::MoneyLent(p) => (
            DraftAction::MoneyLent,
            boxes([
                ("person", record("a", p.person_account_id)),
                ("amount", p.amount.clone()),
                ("reason", p.reason.clone()),
                ("date", iso(&p.date)),
                (
                    "return_by",
                    p.return_by.as_deref().map(iso).unwrap_or_default(),
                ),
                ("narration", p.narration.clone().unwrap_or_default()),
            ]),
        ),
        VoucherEntry::MoneyLentReturn(p) => (
            DraftAction::MoneyLentReturn,
            boxes([
                ("person", record("a", p.person_account_id)),
                ("amount", p.amount.clone()),
                ("salary_head", record("h", p.salary_head_id)),
                (
                    "mode",
                    match p.mode {
                        LentReturnMode::Cash => "cash".to_owned(),
                        LentReturnMode::Salary => "salary".to_owned(),
                    },
                ),
                ("date", iso(&p.date)),
                ("narration", p.narration.clone().unwrap_or_default()),
            ]),
        ),
        VoucherEntry::KhataOut(p) => (
            DraftAction::KhataOut,
            boxes([
                ("khata", record("a", p.khata_account_id)),
                ("amount", p.amount.clone()),
                ("reason", p.reason.clone()),
                ("date", iso(&p.date)),
                ("narration", p.narration.clone().unwrap_or_default()),
            ]),
        ),
        VoucherEntry::KhataIn(p) => (
            DraftAction::KhataIn,
            boxes([
                ("khata", record("a", p.khata_account_id)),
                ("amount", p.amount.clone()),
                ("reason", p.reason.clone()),
                ("date", iso(&p.date)),
                ("narration", p.narration.clone().unwrap_or_default()),
            ]),
        ),
        VoucherEntry::General(p) => {
            if p.lines.len() > CARD_LINES {
                return Ok(Loading::Refused(not_allowed("open_on_screen")));
            }
            let mut saved = boxes([
                ("date", iso(&p.date)),
                ("narration", p.narration.clone().unwrap_or_default()),
            ]);
            for (n, line) in (1_usize..).zip(&p.lines) {
                let (side, amount) = if line.dr.trim().is_empty() {
                    ("cr", &line.cr)
                } else {
                    ("dr", &line.dr)
                };
                saved.push((format!("l{n}_account"), record("a", line.account_id)));
                saved.push((format!("l{n}_side"), side.to_owned()));
                saved.push((format!("l{n}_amount"), amount.clone()));
                saved.push((
                    format!("l{n}_narration"),
                    line.narration.clone().unwrap_or_default(),
                ));
            }
            (DraftAction::General, saved)
        }
    };
    Ok(Loading::Ready(Box::new(Loaded {
        entry: DraftEntryRef {
            action,
            ..entry.clone()
        },
        entity: "voucher",
        version: editable.row.version,
        needs_reopen: editable.row.flags.needs_reopen,
        boxes: saved,
        dropped,
    })))
}

fn shop_boxes(p: &ShopExpenseInput) -> Vec<(String, String)> {
    boxes([
        ("head", record("h", p.expense_head_id)),
        ("amount", p.amount.clone()),
        ("date", iso(&p.date)),
        ("paid_to", p.paid_to.clone().unwrap_or_default()),
        ("narration", p.narration.clone().unwrap_or_default()),
    ])
}

fn personal_boxes(p: &PersonalExpenseInput) -> Vec<(String, String)> {
    boxes([
        ("partner", record("s", p.partner_id)),
        ("amount", p.amount.clone()),
        ("reason", p.reason.clone()),
        ("date", iso(&p.date)),
        (
            "return_by",
            p.return_by.as_deref().map(iso).unwrap_or_default(),
        ),
        ("taken_by", p.taken_by.clone().unwrap_or_default()),
        ("narration", p.narration.clone().unwrap_or_default()),
    ])
}

fn load_fruit(run: &Run<'_>, entry: &DraftEntryRef) -> Result<Loading, ServiceError> {
    let row = match fruit::get(&run.snap, &FruitGetInput { id: entry.id }) {
        Ok(row) => row,
        Err(error) => return rejected(error),
    };
    if let Some(error) = lock_of(&row.flags, ErrorCode::ErrFruitCancelled) {
        return Ok(Loading::Refused(error));
    }
    let other_shop = row.source == FruitSource::OtherShop;
    let saved = boxes([
        (
            "for",
            if row.partner.is_some() {
                "partner".to_owned()
            } else {
                "guests".to_owned()
            },
        ),
        ("partner", record("s", row.partner.as_ref().map(|p| p.id))),
        ("source", row.source.as_str().to_owned()),
        ("lot", record("l", row.lot.as_ref().map(|l| l.lot_id))),
        (
            "agent",
            record("a", other_shop.then_some(row.credit_account.id)),
        ),
        ("item", record("i", Some(row.item.id))),
        ("packing", record("p", Some(row.packing.id))),
        ("qty", row.qty.to_string()),
        ("rate", rupees(row.rate_paisa)),
        ("date", row.entry_date.clone()),
        (
            "weight",
            row.weight_grams.and_then(format_kg).unwrap_or_default(),
        ),
        ("deduction", rupees_or_empty(row.deduction_paisa)),
        ("note", row.note.clone().unwrap_or_default()),
    ]);
    Ok(Loading::Ready(Box::new(Loaded {
        entry: entry.clone(),
        entity: "fruit_take",
        version: row.version,
        needs_reopen: row.flags.needs_reopen,
        boxes: saved,
        dropped: &[],
    })))
}

fn load_account(run: &Run<'_>, entry: &DraftEntryRef) -> Result<Loading, ServiceError> {
    let row = match accounts::get(&run.snap, entry.id) {
        Ok(row) => row,
        Err(error) => return rejected(error),
    };
    if row.is_system {
        return Ok(Loading::Refused(not_allowed("system_account")));
    }
    let names = [
        ("name_ur".to_owned(), row.name_ur.clone()),
        ("name_en".to_owned(), row.name_en.clone()),
    ];
    let mut saved = names.to_vec();
    let mut dropped: &'static [&'static str] = &[];
    match entry.action {
        DraftAction::MoneyLentPerson => {
            dropped = &["person_type", "link_partner", "link", "staff"];
            saved.push(("phone".to_owned(), row.phone1.clone()));
        }
        DraftAction::AgentShop => saved.push(("phone".to_owned(), row.phone1.clone())),
        DraftAction::Khata => {
            dropped = &["link_partner", "link"];
            saved.push(("note".to_owned(), row.note.clone()));
        }
        _ => {
            let (side, opening) = if row.opening_dr_paisa > Paisa::ZERO {
                ("dr", rupees(row.opening_dr_paisa))
            } else if row.opening_cr_paisa > Paisa::ZERO {
                ("cr", rupees(row.opening_cr_paisa))
            } else {
                ("none", String::new())
            };
            dropped = if !row.can_take_opening {
                &[
                    "opening_side",
                    "opening_amount",
                    "opening_date",
                    "opening_is_advance",
                ]
            } else if side == "none" {
                &[]
            } else {
                // An opening already posted keeps its date.
                &["opening_date"]
            };
            let more = boxes([
                ("opening_side", side.to_owned()),
                ("opening_amount", opening),
                ("opening_date", run.today_iso.clone()),
                ("tag", row.tag.clone().unwrap_or_default()),
                ("father_or_firm_ur", row.father_or_firm_ur.clone()),
                ("father_or_firm_en", row.father_or_firm_en.clone()),
                ("city", record("c", row.city.as_ref().map(|r| r.id))),
                ("adda", record("d", row.adda.as_ref().map(|r| r.id))),
                ("phone1", row.phone1.clone()),
                ("phone2", row.phone2.clone()),
                ("address", row.address.clone()),
                (
                    "linked_account",
                    record("a", row.linked_account.as_ref().map(|r| r.id)),
                ),
                ("opening_is_advance", flag(row.opening_is_advance)),
                ("credit_allowed", flag(row.credit_allowed)),
                (
                    "credit_limit",
                    row.credit_limit_paisa.map(rupees).unwrap_or_default(),
                ),
                (
                    "default_marka",
                    record("m", row.default_marka.as_ref().map(|r| r.id)),
                ),
                (
                    "collector",
                    record("t", row.collector.as_ref().map(|r| r.id)),
                ),
                ("note", row.note.clone()),
            ]);
            saved.extend(more);
        }
    }
    Ok(Loading::Ready(Box::new(Loaded {
        entry: entry.clone(),
        entity: "account",
        version: row.version,
        needs_reopen: false,
        boxes: saved,
        dropped,
    })))
}

fn list_kind(action: DraftAction) -> Option<MasterKind> {
    Some(match action {
        DraftAction::Item => MasterKind::Item,
        DraftAction::Packing => MasterKind::Packing,
        DraftAction::City => MasterKind::City,
        DraftAction::Store => MasterKind::Store,
        DraftAction::ExpenseHead => MasterKind::ExpenseHead,
        DraftAction::Adda => MasterKind::Adda,
        DraftAction::Marka => MasterKind::Marka,
        DraftAction::Staff => MasterKind::Staff,
        DraftAction::Narration => MasterKind::Narration,
        _ => return None,
    })
}

/// The prefix of a list record's key, as the card boxes use it.
fn prefix_of(action: DraftAction) -> &'static str {
    match action {
        DraftAction::Item => "i",
        DraftAction::Packing => "p",
        DraftAction::City => "c",
        DraftAction::Store => "st",
        DraftAction::ExpenseHead => "h",
        DraftAction::Adda => "d",
        DraftAction::Marka => "m",
        DraftAction::Staff => "t",
        DraftAction::Narration => "n",
        DraftAction::CommissionRule => "ru",
        _ => "a",
    }
}

/// The two names of a list record.
fn names_of_row(row: &MasterRow) -> (&str, &str) {
    match row {
        MasterRow::City(r) => (&r.name_ur, &r.name_en),
        MasterRow::Item(r) => (&r.name_ur, &r.name_en),
        MasterRow::Packing(r) => (&r.name_ur, &r.name_en),
        MasterRow::Adda(r) => (&r.name_ur, &r.name_en),
        MasterRow::Marka(r) => (&r.mark_text, &r.mark_text),
        MasterRow::Store(r) => (&r.name_ur, &r.name_en),
        MasterRow::Narration(r) => (&r.text_ur, &r.text_en),
        MasterRow::ExpenseHead(r) => (&r.name_ur, &r.name_en),
        MasterRow::Staff(r) => (&r.name_ur, &r.name_en),
    }
}

fn load_list(
    run: &Run<'_>,
    entry: &DraftEntryRef,
    kind: MasterKind,
) -> Result<Loading, ServiceError> {
    let Some(row) = masters::list(&run.snap, kind, true)?
        .into_iter()
        .find(|row| row.id() == entry.id)
    else {
        return Ok(Loading::Refused(FieldError::new(
            ErrorCode::ErrNotFound,
            "id",
        )));
    };
    let named =
        |ur: &str, en: &str| boxes([("name_ur", ur.to_owned()), ("name_en", en.to_owned())]);
    let saved = match &row {
        MasterRow::City(r) => named(&r.name_ur, &r.name_en),
        MasterRow::Store(r) => named(&r.name_ur, &r.name_en),
        MasterRow::ExpenseHead(r) => named(&r.name_ur, &r.name_en),
        MasterRow::Item(r) => {
            let mut saved = named(&r.name_ur, &r.name_en);
            saved.extend(boxes([
                ("item_group", r.item_group.clone()),
                ("default_packing", record("p", r.default_packing_id)),
                ("sold_by", r.sold_by.clone()),
            ]));
            saved
        }
        MasterRow::Packing(r) => {
            let mut saved = named(&r.name_ur, &r.name_en);
            saved.push((
                "approx_kg".to_owned(),
                r.approx_kg.clone().unwrap_or_default(),
            ));
            saved
        }
        MasterRow::Adda(r) => {
            let mut saved = named(&r.name_ur, &r.name_en);
            saved.push(("city".to_owned(), record("c", r.city_id)));
            saved
        }
        MasterRow::Marka(r) => boxes([
            ("mark_text", r.mark_text.clone()),
            ("owner", record("a", r.owner_account_id)),
        ]),
        MasterRow::Narration(r) => boxes([
            ("text_ur", r.text_ur.clone()),
            ("text_en", r.text_en.clone()),
            ("used_in", r.used_in.join(",")),
        ]),
        MasterRow::Staff(r) => {
            let mut saved = named(&r.name_ur, &r.name_en);
            saved.extend(boxes([
                ("job", r.job.clone()),
                ("phone", r.phone.clone().unwrap_or_default()),
            ]));
            saved
        }
    };
    Ok(Loading::Ready(Box::new(Loaded {
        entry: entry.clone(),
        entity: kind.as_str(),
        version: row.version(),
        needs_reopen: false,
        boxes: saved,
        dropped: &[],
    })))
}

fn load_rule(run: &Run<'_>, entry: &DraftEntryRef) -> Result<Loading, ServiceError> {
    let row = match rules::get(&run.snap, entry.id) {
        Ok(row) => row,
        Err(error) => return rejected(error),
    };
    if row.is_default {
        return Ok(Loading::Refused(not_allowed("default_rule")));
    }
    if row.used {
        // PRD FR-7.70: a rule that saved lines used is not changed; a newer rule replaces it.
        let lines = mandi_services::assistant_entries::lines_using_rule(&run.snap, entry.id)?;
        return Ok(Loading::Refused(
            FieldError::new(ErrorCode::ErrRuleUsed, "id")
                .with("saved_lines", ErrorValue::Number(lines)),
        ));
    }
    let saved = boxes([
        ("side", row.side.as_str().to_owned()),
        ("charge", row.charge_type.as_str().to_owned()),
        ("method", row.method.as_str().to_owned()),
        ("value", row.value_text.clone()),
        ("from_date", row.from_date.clone()),
        ("party", record("a", row.account.as_ref().map(|r| r.id))),
        ("item", record("i", row.item.as_ref().map(|r| r.id))),
        (
            "group",
            row.item_group
                .map(|g| g.as_str().to_owned())
                .unwrap_or_default(),
        ),
        ("to_date", row.to_date.clone().unwrap_or_default()),
        ("note", row.note.clone()),
    ]);
    Ok(Loading::Ready(Box::new(Loaded {
        entry: entry.clone(),
        entity: "charge_rule",
        version: row.version,
        needs_reopen: false,
        boxes: saved,
        dropped: &[],
    })))
}

fn load(run: &Run<'_>, entry: &DraftEntryRef, said: &Said) -> Result<Loading, ServiceError> {
    if edit_ventures::handles(entry.action) {
        return edit_ventures::load(run, entry, said);
    }
    if let Some(kind) = list_kind(entry.action) {
        return load_list(run, entry, kind);
    }
    match entry.action {
        DraftAction::Fruit => load_fruit(run, entry),
        DraftAction::Account
        | DraftAction::MoneyLentPerson
        | DraftAction::Khata
        | DraftAction::AgentShop => load_account(run, entry),
        DraftAction::CommissionRule => load_rule(run, entry),
        _ => load_voucher(run, entry),
    }
}

// ---- the card ----------------------------------------------------------------------------------

/// Puts what the Owner said into the loaded boxes. The value is already the digits of his own
/// number; a named box reads his words as it reads an answer.
fn apply_said(run: &Run<'_>, card: &mut CardState, said: &Said) -> Result<(), ServiceError> {
    if let Some(value) = &said.value
        && let Some(key) = ["amount", "value"].into_iter().find(|k| card.has(k))
    {
        card.set(key, value, FieldSource::Question);
        // "6%" on a per نگ rule must not be saved as 6 rupees: the method changes with it.
        if said.percent && key == "value" && card.has("method") {
            card.set("method", "percent", FieldSource::Question);
        }
    }
    for (label, text) in &said.boxes {
        let key = match *label {
            "narration" if !card.has("narration") => "note",
            "phone1" if !card.has("phone1") => "phone",
            other => other,
        };
        if card.has(key) {
            engine::read_into(run, card, key, text)?;
        }
    }
    Ok(())
}

/// The edit card of a loaded record, with what the Owner said put in.
pub(super) fn open_loaded(
    run: &Run<'_>,
    conversation_id: &str,
    loaded: Loaded,
    said: &Said,
) -> Result<Finished, ServiceError> {
    let mut card = CardState::new(
        &engine::fresh_id(run),
        conversation_id,
        loaded.entry.action,
        &run.today_iso,
        None,
    );
    card.mode = DraftMode::Edit;
    card.entity_id = Some(loaded.entry.id);
    card.fields.retain(|f| {
        f.key != "kind" && f.key != "code" && !loaded.dropped.contains(&f.key.as_str())
    });
    for field in &mut card.fields {
        let saved = loaded
            .boxes
            .iter()
            .find(|(key, _)| *key == field.key)
            .map(|(_, text)| text.clone())
            .unwrap_or_default();
        field.old = Some(saved.clone());
        field.text = saved;
        field.source = FieldSource::Saved;
    }
    // With no partner code set there is nothing to ask.
    let needs_partner_code =
        is_capital(loaded.entry.action) && partner_code::status(&run.snap)?.is_set;
    card.edit = Some(Box::new(EditState {
        shown: DraftEdit {
            entry: Some(loaded.entry),
            version: loaded.version,
            needs_reopen: loaded.needs_reopen,
            needs_partner_code,
        },
        entity: Some(loaded.entity),
        choices: Vec::new(),
        said: said.clone(),
    }));
    apply_said(run, &mut card, said)?;
    let card = engine::register(run, card)?;
    Ok(engine::show(run, &card))
}

/// One entry was found: its card, or why the screen would refuse it.
pub(super) fn open_entry(
    run: &Run<'_>,
    conversation_id: &str,
    entry: &DraftEntryRef,
    said: &Said,
) -> Result<Finished, ServiceError> {
    if said.date_change {
        return Ok(refused(
            FieldError::new(ErrorCode::ErrEditDateFixed, "date"),
            Some(entry.clone()),
        ));
    }
    match load(run, entry, said)? {
        Loading::Ready(loaded) => open_loaded(run, conversation_id, *loaded, said),
        Loading::Refused(error) => Ok(refused(error, Some(entry.clone()))),
    }
}

/// The entry this conversation just saved, when it is one of those found: "wo 10k nahi 9k thi" said
/// right after a save means that one, never "which?" (RU-E27). Only a voucher, and only when the
/// Owner named no other entry by its number or its day.
pub(super) fn just_saved(
    run: &Run<'_>,
    conversation_id: &str,
    found: &[DraftEntryRef],
) -> Result<Option<DraftEntryRef>, ServiceError> {
    let Some((entity, id)) =
        mandi_services::assistant_drafts::last_saved(run.d.ctx, conversation_id)?
    else {
        return Ok(None);
    };
    Ok((entity == "voucher")
        .then(|| {
            found
                .iter()
                .find(|entry| entry.key.starts_with("vo") && entry.id == id)
                .cloned()
        })
        .flatten())
}

/// "wo 10k nahi 9k thi" said right after a save, with no name and no kind: the entry this conversation
/// just saved, when its amount is the first number, set to the second (RU-E27). The app reads it
/// itself, so no model is asked. `None` for any other words, or when no such entry was just saved.
pub(super) fn corrects_last_save(
    run: &Run<'_>,
    conversation_id: &str,
    text: &str,
) -> Result<Option<Finished>, ServiceError> {
    if !super::hear::corrects_an_amount(text) {
        return Ok(None);
    }
    let numbers = mandi_services::figures::question_numbers(text);
    let [old, new] = numbers.as_slice() else {
        return Ok(None);
    };
    let money = |unit| {
        matches!(
            unit,
            mandi_services::domain::figures::NumberUnit::Plain
                | mandi_services::domain::figures::NumberUnit::Amount
        )
    };
    if !money(old.unit) || !money(new.unit) {
        return Ok(None);
    }
    let request = EditRequest {
        target: Target::Entries(Vec::new()),
        number: None,
        day: None,
        old_amount: Some(old.number),
        words: Vec::new(),
        said: Said::default(),
    };
    let found = saved_entries(run, &[], &request)?;
    let Some(one) = just_saved(run, conversation_id, &found)? else {
        return Ok(None);
    };
    let said = Said {
        value: Some(new.number.to_string()),
        ..Said::default()
    };
    Ok(Some(open_entry(run, conversation_id, &one, &said)?))
}

/// "کون سا؟": two to five entries fit. The draft names none until one is chosen.
pub(super) fn which_one(
    run: &Run<'_>,
    conversation_id: &str,
    choices: Vec<DraftEntryRef>,
    said: &Said,
) -> Result<Finished, ServiceError> {
    let Some(action) = choices.first().map(|c| c.action) else {
        return Ok(no_such_entry());
    };
    let mut card = CardState::new(
        &engine::fresh_id(run),
        conversation_id,
        action,
        &run.today_iso,
        None,
    );
    card.mode = DraftMode::Edit;
    card.fields = Vec::new();
    card.edit = Some(Box::new(EditState {
        shown: DraftEdit {
            entry: None,
            version: 0,
            needs_reopen: false,
            needs_partner_code: false,
        },
        entity: None,
        choices,
        said: said.clone(),
    }));
    let card = engine::register(run, card)?;
    Ok(engine::show(run, &card))
}

/// None, one or several.
fn offer(
    run: &Run<'_>,
    conversation_id: &str,
    mut found: Vec<DraftEntryRef>,
    said: &Said,
) -> Result<Finished, ServiceError> {
    found.truncate(MAX_MATCHES);
    match found.as_slice() {
        [] => Ok(no_such_entry()),
        [one] => open_entry(run, conversation_id, one, said),
        _ => which_one(run, conversation_id, found, said),
    }
}

/// A button of "کون سا؟": the which-one draft ends and the entry's own card opens. `None` when the
/// value is none of the buttons.
pub(super) fn pick(
    run: &Run<'_>,
    card: &CardState,
    value: &str,
) -> Result<Option<Finished>, ServiceError> {
    let Some(edit) = &card.edit else {
        return Ok(None);
    };
    let Some(entry) = edit.choices.iter().find(|c| c.key == value) else {
        return Ok(None);
    };
    engine::end(run, &card.draft_id, DraftOutcome::Left);
    open_entry(run, &card.conversation_id, entry, &edit.said).map(Some)
}

// ---- finding what the words mean -----------------------------------------------------------------

pub(super) fn date_of(run: &Run<'_>, day: Day) -> Option<BusinessDate> {
    match day {
        Day::Today => Some(run.today),
        Day::Yesterday => run.today.previous_day(),
        Day::On { day, month, year } => {
            let year = match year {
                Some(year) => year,
                None => run.today_iso.get(..4)?.parse().ok()?,
            };
            BusinessDate::parse_iso(&format!("{year:04}-{month:02}-{day:02}"))
        }
    }
}

/// The records a name may mean, for the kinds of entry asked: account, partner and head ids.
#[derive(Debug, Default)]
struct Named {
    accounts: Vec<i64>,
    partners: Vec<i64>,
    heads: Vec<i64>,
}

impl Named {
    fn is_empty(&self) -> bool {
        self.accounts.is_empty() && self.partners.is_empty() && self.heads.is_empty()
    }

    fn take(&mut self, found: Found) {
        let keys: Vec<String> = match found {
            Found::One(key) => vec![key],
            Found::Many(options) | Found::TooMany(options) => {
                options.into_iter().map(|o| o.key).collect()
            }
            Found::Nothing => Vec::new(),
        };
        for key in keys {
            let list = match key.get(..1) {
                Some("a") => &mut self.accounts,
                Some("s") => &mut self.partners,
                Some("h") => &mut self.heads,
                _ => continue,
            };
            if let Some(id) = key.get(1..).and_then(|id| id.parse().ok())
                && !list.contains(&id)
            {
                list.push(id);
            }
        }
    }
}

fn named(run: &Run<'_>, kinds: &[DraftAction], words: &str) -> Result<Named, ServiceError> {
    let mut named = Named::default();
    if words.is_empty() {
        return Ok(named);
    }
    for kind in kinds {
        match kind {
            DraftAction::Receipt | DraftAction::Advance => {
                named.take(engine::find_account(run, words)?);
            }
            DraftAction::Payment => {
                named.take(engine::find_account(run, words)?);
                named.take(resolve::find_payable_khata(run, words)?);
            }
            DraftAction::ShopExpense => named.take(engine::find_head(run, words)?),
            DraftAction::PersonalExpense
            | DraftAction::PersonalReturn
            | DraftAction::CapitalIn
            | DraftAction::CapitalOut => named.take(engine::find_partner(run, words)),
            DraftAction::Fruit => {
                named.take(engine::find_partner(run, words));
                named.take(resolve::find_agent(run, words)?);
            }
            DraftAction::MoneyLent | DraftAction::MoneyLentReturn => {
                named.take(resolve::find_lent_person(run, words)?);
            }
            DraftAction::KhataOut | DraftAction::KhataIn => {
                named.take(resolve::find_khata(run, words)?);
            }
            _ => {}
        }
    }
    Ok(named)
}

fn open_entries(
    run: &Run<'_>,
    conversation_id: &str,
    kinds: &[DraftAction],
    request: &EditRequest,
    typed: &str,
) -> Result<Finished, ServiceError> {
    if run.partner_locked
        && let Some(first) = kinds.first()
        && kinds.iter().all(|k| is_capital(*k))
    {
        return Ok(locked(*first, typed));
    }
    let found = saved_entries(run, kinds, request)?;
    offer(run, conversation_id, found, &request.said)
}

/// True when the request names a saved entry that is there: the same lookup an edit makes.
pub(super) fn exists(run: &Run<'_>, request: &EditRequest) -> Result<bool, ServiceError> {
    let Target::Entries(kinds) = &request.target else {
        return Ok(false);
    };
    Ok(!saved_entries(run, kinds, request)?.is_empty())
}

/// The saved entries of these kinds that the words name, newest first.
fn saved_entries(
    run: &Run<'_>,
    kinds: &[DraftAction],
    request: &EditRequest,
) -> Result<Vec<DraftEntryRef>, ServiceError> {
    // A جنرل has no party of its own.
    let words = if kinds == [DraftAction::General] {
        String::new()
    } else {
        request.words.join(" ")
    };
    let named = named(run, kinds, &words)?;
    // A name that is in no book, with no number to go by, finds nothing: never someone else's.
    if !words.is_empty() && named.is_empty() && request.number.is_none() {
        return Ok(Vec::new());
    }
    let date = request.day.and_then(|day| date_of(run, day));
    if request.day.is_some() && date.is_none() {
        return Ok(Vec::new());
    }
    let base = EntryQuery {
        actions: kinds.to_vec(),
        number: request.number,
        date,
        rupees: request.old_amount,
        ..EntryQuery::default()
    };
    let mut queries: Vec<EntryQuery> = Vec::new();
    queries.extend(named.accounts.iter().map(|id| EntryQuery {
        account_id: Some(*id),
        ..base.clone()
    }));
    queries.extend(named.partners.iter().map(|id| EntryQuery {
        partner_id: Some(*id),
        ..base.clone()
    }));
    queries.extend(named.heads.iter().map(|id| EntryQuery {
        expense_head_id: Some(*id),
        ..base.clone()
    }));
    if queries.is_empty() {
        queries.push(base);
    }
    let mut found: Vec<DraftEntryRef> = Vec::new();
    for query in &queries {
        if let Entries::Found(rows) = find::find(&run.snap, query, run.partner_locked)? {
            for (entry, _) in rows {
                if !found.iter().any(|f| f.key == entry.key) {
                    found.push(entry);
                }
            }
        }
    }
    found.sort_by(|a, b| b.date.cmp(&a.date).then(b.id.cmp(&a.id)));
    Ok(found)
}

fn record_ref(action: DraftAction, id: i64, name: Option<AnswerName>) -> DraftEntryRef {
    DraftEntryRef {
        key: format!("{}{id}", prefix_of(action)),
        action,
        id,
        number: None,
        date: None,
        name,
        amount: None,
    }
}

fn open_account(
    run: &Run<'_>,
    conversation_id: &str,
    request: &EditRequest,
) -> Result<Finished, ServiceError> {
    let words = request.words.join(" ");
    if words.is_empty() {
        return Ok(no_such_entry());
    }
    let mut found: Vec<DraftEntryRef> = Vec::new();
    let searches = [
        (DraftAction::Account, engine::find_account(run, &words)?),
        (
            DraftAction::MoneyLentPerson,
            resolve::find_lent_person(run, &words)?,
        ),
        (DraftAction::Khata, resolve::find_khata(run, &words)?),
        (DraftAction::AgentShop, resolve::find_agent(run, &words)?),
    ];
    for (action, hit) in searches {
        let keys: Vec<(String, Option<AnswerName>)> = match hit {
            Found::One(key) => vec![(key, None)],
            Found::Many(options) | Found::TooMany(options) => {
                options.into_iter().map(|o| (o.key, Some(o.name))).collect()
            }
            Found::Nothing => Vec::new(),
        };
        for (key, name) in keys {
            let Some(id) = key.strip_prefix('a').and_then(|id| id.parse::<i64>().ok()) else {
                continue;
            };
            if found.iter().any(|f| f.id == id) {
                continue;
            }
            let name = match name {
                Some(name) => Some(name),
                None => accounts::get(&run.snap, id)
                    .ok()
                    .map(|a| engine::answer_name(&a.name_ur, &a.name_en, Some(&a.code))),
            };
            found.push(record_ref(action, id, name));
        }
    }
    offer(run, conversation_id, found, &request.said)
}

fn open_list(
    run: &Run<'_>,
    conversation_id: &str,
    action: DraftAction,
    request: &EditRequest,
) -> Result<Finished, ServiceError> {
    let Some(kind) = list_kind(action) else {
        return Ok(no_such_entry());
    };
    let wanted = engine::name_words(&request.words.join(" "));
    if wanted.is_empty() {
        return Ok(no_such_entry());
    }
    let found: Vec<DraftEntryRef> = masters::list(&run.snap, kind, true)?
        .into_iter()
        .filter(|row| {
            let (ur, en) = names_of_row(row);
            let mut own = engine::name_words(ur);
            own.extend(engine::name_words(en));
            wanted
                .iter()
                .all(|w| own.iter().any(|o| o.starts_with(w.as_str())))
        })
        .map(|row| {
            let (ur, en) = names_of_row(&row);
            record_ref(action, row.id(), Some(engine::answer_name(ur, en, None)))
        })
        .collect();
    // "kela item ...": a name in English letters is also tried as its Urdu spelling, as a new
    // entry's record is found.
    let found = if found.is_empty() {
        by_spelling(run, action, &request.words.join(" "))?
    } else {
        found
    };
    offer(run, conversation_id, found, &request.said)
}

/// The one item a word in English letters names by its Urdu spelling ("kele" for کیلا: the last
/// vowel of the word is the ending of the oblique form, so the other endings are tried).
fn item_by_spelling(run: &Run<'_>, word: &str) -> Result<Option<i64>, ServiceError> {
    if !word.chars().any(|c| c.is_ascii_alphabetic()) {
        return Ok(None);
    }
    let mut queries = vec![word.to_owned()];
    if let Some(stem) = word
        .strip_suffix(['e', 'a', 'i'])
        .filter(|w| w.chars().count() >= 3)
    {
        queries.extend(['a', 'e', 'i'].map(|ending| format!("{stem}{ending}")));
    }
    for query in queries {
        if let Found::One(key) = resolve::find_in_scope(run, SearchScope::Item, 'i', &query)? {
            return Ok(key.get(1..).and_then(|id| id.parse().ok()));
        }
    }
    Ok(None)
}

/// The records of a list that a name in English letters fits through the typing help's word list.
fn by_spelling(
    run: &Run<'_>,
    action: DraftAction,
    words: &str,
) -> Result<Vec<DraftEntryRef>, ServiceError> {
    let scope = match action {
        DraftAction::Item => SearchScope::Item,
        DraftAction::Packing => SearchScope::Packing,
        DraftAction::City => SearchScope::City,
        DraftAction::Adda => SearchScope::Adda,
        DraftAction::Marka => SearchScope::Marka,
        DraftAction::ExpenseHead => SearchScope::ExpenseHead,
        _ => return Ok(Vec::new()),
    };
    let prefix = prefix_of(action).chars().next().unwrap_or('i');
    let options = match resolve::find_in_scope(run, scope, prefix, words)? {
        Found::One(key) => vec![(key, None)],
        Found::Many(options) | Found::TooMany(options) => {
            options.into_iter().map(|o| (o.key, Some(o.name))).collect()
        }
        Found::Nothing => Vec::new(),
    };
    Ok(options
        .into_iter()
        .filter_map(|(key, name)| {
            let id: i64 = key.get(1..)?.parse().ok()?;
            Some(record_ref(action, id, name))
        })
        .collect())
}

fn open_rule(
    run: &Run<'_>,
    conversation_id: &str,
    request: &EditRequest,
) -> Result<Finished, ServiceError> {
    let wanted = engine::name_words(&request.words.join(" "));
    // "rahim ke kele ka rule": a word in English letters may name the item by its Urdu spelling.
    let mut items: Vec<(String, Option<i64>)> = Vec::new();
    for word in &wanted {
        items.push((word.clone(), item_by_spelling(run, word)?));
    }
    let found: Vec<DraftEntryRef> = rules::list(
        &run.snap,
        &RulesFilter {
            side: None,
            charge_type: None,
            account_id: None,
            item_id: None,
            include_inactive: false,
        },
    )?
    .into_iter()
    .filter(|row| !row.is_default)
    .filter(|row| {
        let mut own: Vec<String> = Vec::new();
        for record in [&row.account, &row.item].into_iter().flatten() {
            own.extend(engine::name_words(&record.name_ur));
            own.extend(engine::name_words(&record.name_en));
        }
        items.iter().all(|(w, item)| {
            own.iter().any(|o| o.starts_with(w.as_str()))
                || item.is_some_and(|id| row.item.as_ref().is_some_and(|r| r.id == id))
        })
    })
    .map(|row| {
        let name = row
            .account
            .as_ref()
            .or(row.item.as_ref())
            .map(|r| engine::answer_name(&r.name_ur, &r.name_en, None));
        DraftEntryRef {
            amount: Some(row.value_text.clone()),
            date: Some(row.from_date.clone()),
            ..record_ref(DraftAction::CommissionRule, row.id, name)
        }
    })
    .collect();
    offer(run, conversation_id, found, &request.said)
}

/// The edit a clear request asks for (plan 113 Section 5.1 step 1): no model call.
pub(super) fn open(
    run: &Run<'_>,
    conversation_id: &str,
    request: &EditRequest,
    typed: &str,
) -> Result<Finished, ServiceError> {
    match &request.target {
        Target::Entries(kinds) => open_entries(run, conversation_id, kinds, request, typed),
        Target::Account => open_account(run, conversation_id, request),
        Target::List(action) => open_list(run, conversation_id, *action, request),
        Target::Rule => open_rule(run, conversation_id, request),
    }
}
