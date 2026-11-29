//! The blocks of a page: each entry with its lines, the names it is about, its lot names and its
//! edit mark (PRD FR-19.18, FR-7.71, FR-12.45, plan 103). Only the entries of the page are read.
//!
//! Names come from the lines of the entry, as in the روکڑ بک, so an old version of an edited
//! entry names its own parties. The block's totals are checked sums of its lines, held to the
//! sums the day's totals were made from.

use std::collections::{HashMap, HashSet};

use mandi_core::accounts::RecordRef;
use mandi_core::bikri::LotName;
use mandi_core::cashbook::{CashRefs, CashRowStatus};
use mandi_core::codes::{CodeType, number_code};
use mandi_core::edit::{EditEntity, EditStamp};
use mandi_core::money::Paisa;
use mandi_db::cashbook::{EntryLine, Named};
use mandi_db::rusqlite::Connection;

use super::model::{RoznamchaEntry, RoznamchaKind, RoznamchaLine};
use super::read::{self, DayEntry, Venture};
use super::rules::{Classified, status_of};
use crate::error::ReportsError;
use crate::reports::common::source_of;

/// The controls whose lines are the partners' side of linked money (PRD FR-16.6, FR-16.13): never
/// the party of a block.
const LINKED_CONTROLS: [&str; 2] = ["0605", "0307"];

/// What the blocks of one page are made from.
struct PageReads {
    cash: i64,
    lines: HashMap<i64, Vec<EntryLine>>,
    narrations: HashMap<(i64, i64), String>,
    ventures: HashMap<i64, Venture>,
    /// Each partner by his gardens, trips and fruit account (0604).
    venture_accounts: HashMap<i64, RecordRef>,
    lots: HashMap<i64, Vec<LotName>>,
    edits: HashMap<i64, EditStamp>,
}

/// The posting whose lots a بکری block names: its own, or the one it reverses. None for a block
/// that names no lots: not a sale posting, or an old version of an edited بکری (its lots now may
/// be named differently).
fn lot_posting(item: &Classified) -> Option<(i64, i64)> {
    let entry = &item.entry;
    if !matches!(item.kind, RoznamchaKind::Bikri | RoznamchaKind::BikriLater) {
        return None;
    }
    let live = status_of(entry) == CashRowStatus::Live;
    (live || entry.cancelled).then(|| (entry.reverses.unwrap_or(entry.id), entry.source_id))
}

/// The audit entity of the record behind an entry, if its edits are kept there. An account's
/// audit rows also hold changes of its name or phone, so an opening is read from the journal.
fn audit_entity(entry: &DayEntry) -> Option<EditEntity> {
    match entry.source_type.as_str() {
        "bikri" => Some(EditEntity::Bikri),
        "voucher" => Some(EditEntity::Voucher),
        "purchase" => Some(EditEntity::Purchase),
        "fruit" => Some(EditEntity::FruitTake),
        "venture" => match (
            entry.venture_kind.as_deref(),
            entry.venture_entry_kind.as_deref(),
        ) {
            (Some("trip"), Some("cost")) => Some(EditEntity::TripCost),
            (Some("trip"), Some("other_sale")) => Some(EditEntity::TripOtherSale),
            (Some("garden"), Some("installment" | "cost" | "other_sale" | "refund")) => {
                Some(EditEntity::GardenEntry)
            }
            _ => None,
        },
        _ => None,
    }
}

/// How many older versions a live entry replaced; 0 when it was not edited. A بکری can have many
/// postings, so its edit is told by the order key an edit copies (migration 0005); any other
/// record has one posting at a time, so an older reversed posting is an older version. A month
/// closed again after a reversal is not an edit.
fn older_versions(entry: &DayEntry, reversed: &HashMap<(String, i64), HashSet<i64>>) -> i64 {
    if entry.source_type == "month_close" {
        return 0;
    }
    let older = reversed
        .get(&(entry.source_type.clone(), entry.source_id))
        .map_or(0, |ids| ids.iter().filter(|id| **id < entry.id).count());
    if entry.source_type == "bikri" {
        // Only an edit gives a new posting an order key.
        return if entry.order_key.is_some() {
            i64::try_from(older.max(1)).unwrap_or(i64::MAX)
        } else {
            0
        };
    }
    i64::try_from(older).unwrap_or(i64::MAX)
}

/// A stored UTC time with its Pakistan date and time beside it (also how the print and the Excel
/// sheet write the time of a save).
pub(super) fn stamp_of(
    at: &str,
    by: Option<String>,
    count: i64,
    reason: Option<String>,
) -> Result<EditStamp, ReportsError> {
    EditStamp::from_utc(at, by.unwrap_or_default(), count, reason)
        .ok_or_else(|| ReportsError::Data(format!("a stored time is not a time: {at}")))
}

/// The edit mark of each live entry of the page that replaced an older version (PRD FR-7.71):
/// the time, user, count and reason of the last edit, from the audit log. Without an audit edit
/// (an opening), the time and user of the new posting.
fn edit_marks(
    conn: &Connection,
    page: &[&Classified],
) -> Result<HashMap<i64, EditStamp>, ReportsError> {
    let live: Vec<&DayEntry> = page
        .iter()
        .map(|c| &c.entry)
        .filter(|e| status_of(e) == CashRowStatus::Live)
        .collect();
    let mut by_source: HashMap<&str, Vec<i64>> = HashMap::new();
    for entry in &live {
        by_source
            .entry(entry.source_type.as_str())
            .or_default()
            .push(entry.source_id);
    }
    let mut reversed: HashMap<(String, i64), HashSet<i64>> = HashMap::new();
    for (source_type, mut ids) in by_source {
        ids.sort_unstable();
        ids.dedup();
        for (source_id, versions) in read::reversed_versions(conn, source_type, &ids)? {
            reversed.insert((source_type.to_owned(), source_id), versions);
        }
    }
    let edited: Vec<(&DayEntry, i64)> = live
        .into_iter()
        .map(|e| (e, older_versions(e, &reversed)))
        .filter(|(_, older)| *older > 0)
        .collect();

    let mut ids_by_entity: HashMap<&str, Vec<i64>> = HashMap::new();
    for (entry, _) in &edited {
        if let Some(entity) = audit_entity(entry) {
            ids_by_entity
                .entry(entity.audit_entity())
                .or_default()
                .push(entry.source_id);
        }
    }
    let mut stamps = HashMap::new();
    for (entity, mut ids) in ids_by_entity {
        ids.sort_unstable();
        ids.dedup();
        for (id, last) in mandi_db::edit_stamps::last_edits(conn, entity, &ids)? {
            stamps.insert((entity, id), last);
        }
    }
    let users: Vec<i64> = edited.iter().filter_map(|(e, _)| e.saved_by).collect();
    let names = read::user_names(conn, &users)?;

    let mut out = HashMap::new();
    for (entry, older) in edited {
        let stamp = audit_entity(entry)
            .and_then(|entity| stamps.get(&(entity.audit_entity(), entry.source_id)));
        let mark = match stamp {
            Some(last) => stamp_of(&last.at, last.by.clone(), last.count, last.reason.clone())?,
            None => stamp_of(
                &entry.saved_at,
                entry.saved_by.and_then(|id| names.get(&id).cloned()),
                older,
                None,
            )?,
        };
        out.insert(entry.id, mark);
    }
    Ok(out)
}

fn record(named: &Named) -> RecordRef {
    RecordRef {
        id: named.id,
        code: named.code.clone(),
        name_ur: named.name_ur.clone(),
        name_en: named.name_en.clone(),
        tag: named.tag.clone(),
    }
}

/// Who a block is about, from its source and its lines (see [`CashRefs`]).
fn refs_of(item: &Classified, lines: &[EntryLine], reads: &PageReads) -> CashRefs {
    use RoznamchaKind as K;
    let entry = &item.entry;
    let mut refs = CashRefs::default();
    if let Some(venture) = entry.venture_id.and_then(|id| reads.ventures.get(&id)) {
        let (code_type, slot) = if venture.kind == "garden" {
            (CodeType::Garden, &mut refs.garden)
        } else {
            (CodeType::Trip, &mut refs.trip)
        };
        *slot = Some(RecordRef {
            id: venture.id,
            code: number_code(code_type, venture.number),
            name_ur: venture.name_ur.clone(),
            name_en: venture.name_en.clone(),
            tag: None,
        });
        return refs;
    }
    // The other side of the money: not the cash account, not the mirror lines of linked money.
    let others = || {
        lines.iter().filter(|l| {
            l.account.id != reads.cash && !LINKED_CONTROLS.contains(&l.control_code.as_str())
        })
    };
    match item.kind {
        // The lot names say whose goods they are.
        K::Bikri | K::BikriLater | K::MonthClose => {}
        K::ShopExpense => {
            refs.expense_head = lines
                .iter()
                .find_map(|l| l.expense_head.as_ref().map(record));
        }
        K::PersonalExpense | K::PersonalReturn | K::CapitalIn | K::CapitalOut => {
            refs.partner = lines.iter().find_map(|l| l.partner.as_ref().map(record));
        }
        K::MoneyLentReturn => {
            // A return from salary also names the salary head.
            refs.expense_head = lines
                .iter()
                .find_map(|l| l.expense_head.as_ref().map(record));
            refs.set_parties(
                others()
                    .filter(|l| l.expense_head.is_none())
                    .map(|l| record(&l.account)),
            );
        }
        K::Fruit => {
            let partners: Vec<&RecordRef> = lines
                .iter()
                .filter_map(|l| reads.venture_accounts.get(&l.account.id))
                .collect();
            if let [one] = partners.as_slice() {
                refs.partner = Some((*one).clone());
            }
            refs.set_parties(
                others()
                    .filter(|l| !reads.venture_accounts.contains_key(&l.account.id))
                    .map(|l| record(&l.account)),
            );
        }
        K::Opening => {
            // An opening is its account's, whatever stands on the other side.
            let own = || lines.iter().filter(|l| l.account.id == entry.source_id);
            match own().find_map(|l| l.partner.as_ref()) {
                Some(partner) => refs.partner = Some(record(partner)),
                None => refs.set_parties(own().map(|l| record(&l.account))),
            }
        }
        _ => refs.set_parties(others().map(|l| record(&l.account))),
    }
    refs
}

fn non_empty(text: Option<&str>) -> Option<String> {
    text.map(str::trim)
        .filter(|t| !t.is_empty())
        .map(str::to_owned)
}

fn block_of(item: &Classified, reads: &mut PageReads) -> Result<RoznamchaEntry, ReportsError> {
    let entry = &item.entry;
    let lines = reads.lines.remove(&entry.id).unwrap_or_default();
    let refs = refs_of(item, &lines, reads);
    let (mut dr, mut cr) = (Paisa::ZERO, Paisa::ZERO);
    let mut shown = Vec::with_capacity(lines.len());
    for line in &lines {
        let line_dr = Paisa::try_from_paisa(line.dr_paisa)?;
        let line_cr = Paisa::try_from_paisa(line.cr_paisa)?;
        dr = dr.checked_add(line_dr)?;
        cr = cr.checked_add(line_cr)?;
        shown.push(RoznamchaLine {
            line_no: line.line_no,
            account: record(&line.account),
            narration: reads.narrations.remove(&(entry.id, line.line_no)),
            dr_paisa: line_dr,
            cr_paisa: line_cr,
        });
    }
    if dr.as_paisa() != entry.dr_paisa || cr.as_paisa() != entry.cr_paisa {
        return Err(ReportsError::Data(format!(
            "the lines of entry {} do not add up to its sums",
            entry.id
        )));
    }
    let lots = lot_posting(item)
        .and_then(|(posting, _)| reads.lots.get(&posting).cloned())
        .unwrap_or_default();
    Ok(RoznamchaEntry {
        entry_id: entry.id,
        entry_type: item.kind.entry_type(),
        kind: item.kind,
        number: entry.number,
        saved_at: entry.saved_at.clone(),
        status: status_of(entry),
        is_cancelled: entry.cancelled,
        edited: reads.edits.remove(&entry.id),
        refs,
        lots,
        narration: non_empty(entry.narration.as_deref())
            .or_else(|| non_empty(entry.voucher_reason.as_deref())),
        source: source_of(
            &entry.source_type,
            entry.source_id,
            entry.id,
            (entry.venture_kind.as_deref(), entry.venture_id),
        ),
        lines: shown,
        dr_total_paisa: dr,
        cr_total_paisa: cr,
    })
}

/// The blocks of these entries, in their order.
///
/// # Errors
/// A database error; `ReportsError::Money` for a stored amount that is not whole rupees;
/// `ReportsError::Data` if a block's lines do not add up to its sums (a bug signal).
pub(super) fn blocks(
    conn: &Connection,
    cash: i64,
    page: &[&Classified],
) -> Result<Vec<RoznamchaEntry>, ReportsError> {
    let ids: Vec<i64> = page.iter().map(|c| c.entry.id).collect();
    let mut venture_ids: Vec<i64> = page.iter().filter_map(|c| c.entry.venture_id).collect();
    venture_ids.sort_unstable();
    venture_ids.dedup();
    let mut postings: Vec<(i64, i64)> = page.iter().filter_map(|c| lot_posting(c)).collect();
    postings.sort_unstable();
    postings.dedup();
    let venture_accounts = if page.iter().any(|c| c.kind == RoznamchaKind::Fruit) {
        read::partners_by_venture_account(conn)?
    } else {
        HashMap::new()
    };
    let mut reads = PageReads {
        cash,
        lines: mandi_db::cashbook::entry_lines(conn, &ids)?,
        narrations: read::line_narrations(conn, &ids)?,
        ventures: read::ventures(conn, &venture_ids)?,
        venture_accounts,
        lots: read::lot_names(conn, &postings)?,
        edits: edit_marks(conn, page)?,
    };
    page.iter().map(|item| block_of(item, &mut reads)).collect()
}
