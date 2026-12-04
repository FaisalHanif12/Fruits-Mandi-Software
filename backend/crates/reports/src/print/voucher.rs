//! The slip of a voucher (plan 15, PRD FR-15.2; every kind from plan 112) on one page, with the
//! party, the amount and the amount in words. There is no line about how the money moved: all
//! money is روکڑ (PRD 15.1, v1.6).
//!
//! The party is the voucher's account (a buyer, a seller, an expense head, a person, a khata). A
//! ذاتی خرچہ and its واپسی name the partner. A جنرل entry has no one party: its slip lists its
//! journal lines. A سرمایہ voucher has no slip here: it belongs to the partner section.
//!
//! The same generic [`PrintData`] as the بکری documents: the template lays out what it receives.
//! Every number is a stored value of the voucher. Titles and labels are Fluent message IDs; the
//! only sentence built here is the amount in words (PRD FR-19.7).

use chrono::{DateTime, Utc};
use mandi_core::accounts::{BUYER_CONTROL, short_code_of};
use mandi_core::auth::Language;
use mandi_core::english_words::english_words;
use mandi_core::error::{ErrorCode, FieldError};
use mandi_core::money::{Grouping, Paisa};
use mandi_core::printing::{PrintDoc, PrintSetup};
use mandi_core::urdu_words::urdu_words;
use mandi_core::vouchers::{VoucherEnteredAs, VoucherRow, VoucherType};
use mandi_db::Db;
use mandi_db::accounts as account_repo;
use mandi_db::rusqlite::Connection;
use mandi_db::vouchers as voucher_repo;

use super::format::NumberStyle;
use super::header::{footer, header, pick};
use super::ids::*;
use super::load::{FirmNames, last_edit_day, load_firm, load_grouping, load_setup};
use super::{
    AmountRole, PrintAmount, PrintData, PrintFact, PrintJournalLine, PrintPage, PrintParty,
    PrintWords, TextDir, VoucherPrintDataInput,
};
use crate::error::ReportsError;

/// Reads the voucher and the settings, and builds its slip.
///
/// # Errors
/// `ReportsError::NotFound` if the voucher does not exist; a database or data error otherwise.
pub fn voucher_print_data(
    db: &Db,
    input: &VoucherPrintDataInput,
) -> Result<PrintData, ReportsError> {
    let (loaded, revised) = db.read(|conn| {
        let row = voucher_repo::get(conn, input.voucher_id)?.ok_or(ReportsError::NotFound)?;
        let revised = last_edit_day(conn, "voucher", input.voucher_id)?;
        let extra = voucher_repo::extras(conn, input.voucher_id)?;
        let partner = match extra.partner_id {
            Some(id) => mandi_db::partners::get(conn, id)?.map(|p| (p.name_ur, p.name_en)),
            None => None,
        };
        let journal = match (row.voucher_type, row.entry_id) {
            (VoucherType::General, Some(entry)) => journal_of(conn, entry)?,
            _ => Vec::new(),
        };
        let loaded = Loaded {
            partner,
            taken_by: extra.taken_by,
            return_by: extra.return_by_date,
            journal,
            party_kind: party_kind(conn, &row)?,
            collector: match row.collector_staff_id {
                Some(id) => voucher_repo::staff_names(conn, id)?,
                None => None,
            },
            row,
            firm: load_firm(conn)?,
            grouping: load_grouping(conn)?,
            setup: load_setup(conn)?,
        };
        Ok::<_, ReportsError>((loaded, revised))
    })?;
    let style = NumberStyle::new(loaded.grouping);
    let mut data = build_slip(&loaded, input.language, db.clock().now_utc())?;
    data.revised_on = revised.map(|day| style.date(&day)).transpose()?;
    Ok(data)
}

/// What the slip is about, besides the voucher itself.
struct Loaded {
    row: VoucherRow,
    /// `buyer`, `seller` or `other`.
    party_kind: PartyKind,
    collector: Option<(String, String)>,
    /// The partner of a ذاتی خرچہ or its واپسی: his names.
    partner: Option<(String, String)>,
    /// Who took the cash of a ذاتی خرچہ, if not the partner.
    taken_by: Option<String>,
    /// The return-by day of money taken or lent, `YYYY-MM-DD`.
    return_by: Option<String>,
    /// The lines of a جنرل entry.
    journal: Vec<JournalRow>,
    firm: FirmNames,
    grouping: Grouping,
    setup: PrintSetup,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PartyKind {
    Buyer,
    Seller,
    Other,
}

fn party_kind(conn: &Connection, row: &VoucherRow) -> Result<PartyKind, ReportsError> {
    let Some(account) = &row.account else {
        return Ok(PartyKind::Other);
    };
    let facts = account_repo::facts(conn, account.id)?
        .ok_or_else(|| ReportsError::Data("a voucher names no account".to_owned()))?;
    let kind = match facts.control_code.as_str() {
        BUYER_CONTROL => PartyKind::Buyer,
        mandi_core::accounts::SELLER_CONTROL => PartyKind::Seller,
        _ => PartyKind::Other,
    };
    Ok(kind)
}

/// One stored line of a جنرل entry.
struct JournalRow {
    code: String,
    name_ur: String,
    name_en: String,
    tag: Option<String>,
    dr: i64,
    cr: i64,
    note: Option<String>,
}

/// The lines of a جنرل voucher's entry. A cancelled voucher's last posting is its reversal, so
/// the lines are read from the entry it takes back: the slip shows what was entered.
fn journal_of(conn: &Connection, entry: i64) -> Result<Vec<JournalRow>, ReportsError> {
    let mut statement = conn.prepare(
        "SELECT a.code, a.name_ur, a.name_en, a.tag, l.dr_paisa, l.cr_paisa,
                NULLIF(TRIM(l.narration), '')
         FROM journal_lines l
         JOIN accounts a ON a.id = l.account_id
         WHERE l.entry_id = (SELECT COALESCE(e.reverses_entry_id, e.id)
                             FROM journal_entries e WHERE e.id = ?1)
         ORDER BY l.line_no",
    )?;
    let rows = statement
        .query_map([entry], |r| {
            Ok(JournalRow {
                code: r.get(0)?,
                name_ur: r.get(1)?,
                name_en: r.get(2)?,
                tag: r.get(3)?,
                dr: r.get(4)?,
                cr: r.get(5)?,
                note: r.get(6)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

/// The amount of one side of a journal line as printed; nothing for the empty side.
fn side(style: &NumberStyle, stored: i64) -> Result<Option<String>, ReportsError> {
    if stored == 0 {
        return Ok(None);
    }
    Ok(Some(style.money(Paisa::try_from_paisa(stored)?)?))
}

/// The title of the slip and the words of its amount. Out of cash is "paid", into cash is
/// "received".
fn titles(kind: VoucherType) -> Result<(&'static str, &'static str), ReportsError> {
    Ok(match kind {
        VoucherType::Receipt => (TITLE_RECEIPT_SLIP, SLIP_AMOUNT_RECEIVED),
        VoucherType::Payment => (TITLE_PAYMENT_SLIP, SLIP_AMOUNT_PAID),
        VoucherType::Advance => (TITLE_ADVANCE_SLIP, SLIP_AMOUNT_ADVANCE),
        VoucherType::ShopExpense => (TITLE_SHOP_EXPENSE_SLIP, SLIP_AMOUNT_PAID),
        VoucherType::PersonalExpense => (TITLE_PERSONAL_EXPENSE_SLIP, SLIP_AMOUNT_PAID),
        VoucherType::PersonalReturn => (TITLE_PERSONAL_RETURN_SLIP, SLIP_AMOUNT_RECEIVED),
        VoucherType::MoneyLent => (TITLE_MONEY_LENT_SLIP, SLIP_AMOUNT_PAID),
        // It may be a deduction from salary, which moves no cash (PRD FR-16.4).
        VoucherType::MoneyLentReturn => (TITLE_MONEY_LENT_RETURN_SLIP, SLIP_AMOUNT_RETURNED),
        VoucherType::KhataOut => (TITLE_KHATA_OUT_SLIP, SLIP_AMOUNT_PAID),
        VoucherType::KhataIn => (TITLE_KHATA_IN_SLIP, SLIP_AMOUNT_RECEIVED),
        VoucherType::General => (TITLE_GENERAL_SLIP, SLIP_AMOUNT_GENERAL),
        // سرمایہ is in the partner section, behind its code: it is refused with a code at the
        // field, not reported as an internal error.
        VoucherType::CapitalIn | VoucherType::CapitalOut => return Err(no_slip()),
    })
}

fn no_slip() -> ReportsError {
    ReportsError::Rejected(vec![FieldError::new(
        ErrorCode::ErrOutOfRange,
        "voucher_id",
    )])
}

/// Who the slip is for: the partner of a ذاتی خرچہ or واپسی, nobody for a جنرل entry (its lines
/// name their accounts), else the voucher's account.
fn party_of(loaded: &Loaded, language: Language) -> Result<PrintParty, ReportsError> {
    let nameless = |role: &str, name: String| PrintParty {
        role_id: role.to_owned(),
        code: None,
        short_code: None,
        name,
        tag: None,
        phone: None,
    };
    match loaded.row.voucher_type {
        VoucherType::PersonalExpense | VoucherType::PersonalReturn => {
            let (name_ur, name_en) = loaded.partner.as_ref().ok_or_else(|| {
                ReportsError::Data("a partner's voucher names no partner".to_owned())
            })?;
            Ok(nameless(PARTY_PARTNER, pick(language, name_ur, name_en)))
        }
        VoucherType::General => Ok(nameless(PARTY_ACCOUNT, String::new())),
        _ => {
            let account = loaded.row.account.as_ref().ok_or_else(no_slip)?;
            Ok(PrintParty {
                role_id: match loaded.party_kind {
                    PartyKind::Buyer => PARTY_BUYER,
                    PartyKind::Seller => PARTY_SELLER,
                    PartyKind::Other => PARTY_ACCOUNT,
                }
                .to_owned(),
                code: Some(account.code.clone()),
                short_code: short_code_of(&account.code),
                name: pick(language, &account.name_ur, &account.name_en),
                tag: account.tag.clone(),
                phone: None,
            })
        }
    }
}

fn build_slip(
    loaded: &Loaded,
    language: Language,
    now_utc: DateTime<Utc>,
) -> Result<PrintData, ReportsError> {
    let row = &loaded.row;
    let style = NumberStyle::new(loaded.grouping);
    // A پیشگی typed for a buyer is saved as cash lent and keeps the word پیشگی on its slip (PRD
    // FR-15.11 v1.60).
    let shown_as = match row.entered_as {
        Some(VoucherEnteredAs::Advance) => VoucherType::Advance,
        None => row.voucher_type,
    };
    let (title_id, amount_label) = titles(shown_as)?;
    let party = party_of(loaded, language)?;

    let mut facts = vec![
        PrintFact {
            label_id: FACT_VOUCHER_NUMBER.to_owned(),
            value: style.count(row.number),
        },
        PrintFact {
            label_id: FACT_DATE.to_owned(),
            value: style.date(&row.entry_date)?,
        },
    ];
    if !row.reason.is_empty() {
        // A دکان خرچہ keeps "paid to" where other vouchers keep their reason (PRD 16.2).
        let label = if row.voucher_type == VoucherType::ShopExpense {
            FACT_PAID_TO
        } else {
            FACT_REASON
        };
        facts.push(PrintFact {
            label_id: label.to_owned(),
            value: row.reason.clone(),
        });
    }
    if let Some(taken_by) = &loaded.taken_by {
        facts.push(PrintFact {
            label_id: FACT_TAKEN_BY.to_owned(),
            value: taken_by.clone(),
        });
    }
    if let Some(day) = &loaded.return_by {
        facts.push(PrintFact {
            label_id: FACT_RETURN_BY.to_owned(),
            value: style.date(day)?,
        });
    }
    if let Some((name_ur, name_en)) = &loaded.collector {
        facts.push(PrintFact {
            label_id: FACT_COLLECTOR.to_owned(),
            value: pick(language, name_ur, name_en),
        });
    }
    if !row.narration.is_empty() {
        facts.push(PrintFact {
            label_id: FACT_NARRATION.to_owned(),
            value: row.narration.clone(),
        });
    }

    // PRD FR-15.2: the amount, and the amount in words.
    let words = match language {
        Language::Ur => urdu_words(row.amount_paisa)?,
        Language::En => english_words(row.amount_paisa, loaded.grouping)?,
    };
    let journal = loaded
        .journal
        .iter()
        .map(|line| {
            Ok(PrintJournalLine {
                code: line.code.clone(),
                name: pick(language, &line.name_ur, &line.name_en),
                tag: line.tag.clone(),
                debit: side(&style, line.dr)?,
                credit: side(&style, line.cr)?,
                note: line.note.clone(),
            })
        })
        .collect::<Result<Vec<_>, ReportsError>>()?;
    let page = PrintPage {
        journal,
        serial: style.count(1),
        party,
        lines: Vec::new(),
        amounts: vec![PrintAmount {
            label_id: amount_label.to_owned(),
            amount: style.money(row.amount_paisa)?,
            role: AmountRole::Total,
        }],
        // All money is روکڑ (PRD 15.1, v1.6): a slip has no line about how it was paid, and an
        // old bank or cheque row prints the same way.
        payment_id: None,
        words: Some(PrintWords {
            label_id: IN_WORDS.to_owned(),
            text: words,
        }),
    };
    Ok(PrintData {
        doc: PrintDoc::ReceiptSlip,
        language,
        dir: TextDir::of(language),
        paper: loaded.setup.paper_of(PrintDoc::ReceiptSlip),
        header: header(language, &loaded.firm, title_id, facts),
        footer: footer(style.printed_at(now_utc)),
        number: style.count(row.number),
        cancelled: row.status == "cancelled",
        // Filled by `voucher_print_data`, which reads the edit history.
        revised_on: None,
        pages: vec![page],
    })
}
