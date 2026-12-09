//! Plan 113 T1 and T2 (PRD FR-7.94, FR-7.95, plan Sections 3 and 17, rules W5, W6, W12, W13): a save
//! that came from the question panel
//!
//! - needs its draft (`assistant_drafts`) open, and uses it up in the SAME transaction, so a second
//!   press saves nothing (W13);
//! - is marked in every audit row with `origin: "assistant"` and its draft id (W12);
//! - for a draft of an edit needs the reason and the Owner's sign on any day, and for a سرمایہ edit the
//!   partner unlock (W5, W6).
//!
//! A save with no origin (every screen and every earlier test) writes the same rows as before. The
//! refusal of a cancel or a بکری command is tested through the real commands in
//! `app/tests/origin_ipc.rs`.
#![cfg(test)]

mod common;
mod reports_world;
#[allow(dead_code)]
#[path = "bikri_preview/support.rs"]
mod support;

use mandi_services::core::error::ErrorCode;
use mandi_services::core::expenses::ShopExpenseInput;
use mandi_services::core::origin::Origin;
use mandi_services::core::partner_code::PartnerCodeSetInput;
use mandi_services::core::vouchers::{ReceiptsInput, VoucherEditInput, VoucherEntry};
use mandi_services::db::assistant_drafts::{self, NewDraft};
use mandi_services::{ServiceError, origin, partner_code, vouchers};
use reports_world::*;
use serde_json::Value;

use common::OWNER_PASSWORD;

fn panel(draft: &str) -> Option<Origin> {
    Some(Origin::Assistant {
        draft_id: draft.into(),
        reason: None,
        sign: None,
        code: None,
    })
}

/// The origin of an edit card: its reason and sign typed in the card.
fn edit_panel(draft: &str, reason: Option<&str>, sign: Option<&str>) -> Option<Origin> {
    Some(Origin::Assistant {
        draft_id: draft.into(),
        reason: reason.map(Into::into),
        sign: sign.map(Into::into),
        code: None,
    })
}

/// Opens a card: the row the assistant writes when it opens an entry card.
fn open_draft(
    w: &support::World,
    draft_id: &str,
    action: &str,
    mode: &str,
    target: Option<(&str, i64)>,
) {
    let now = w.env.ctx.now_text();
    w.env
        .ctx
        .db()
        .write(|tx| {
            assistant_drafts::insert(
                tx,
                &NewDraft {
                    draft_id,
                    conversation_id: "c-1",
                    action,
                    mode,
                    entity: target.map(|t| t.0),
                    entity_id: target.map(|t| t.1),
                    created_by: Some(w.owner.user_id),
                },
                &now,
            )
            .map_err(mandi_services::db::DbError::from)
        })
        .unwrap();
}

fn draft(w: &support::World, draft_id: &str) -> assistant_drafts::DraftRow {
    w.env
        .ctx
        .db()
        .read(|conn| assistant_drafts::get(conn, draft_id).map_err(ServiceError::from))
        .unwrap()
        .unwrap()
}

fn codes(error: &ServiceError) -> Vec<(ErrorCode, Option<String>)> {
    match error {
        ServiceError::Rejected(items) => items.iter().map(|r| (r.code, r.field.clone())).collect(),
        other => panic!("not a rejection: {other:?}"),
    }
}

/// The id of the newest audit row.
fn last_audit_id(w: &support::World) -> i64 {
    common::raw(&w.dir)
        .query_row("SELECT COALESCE(MAX(id), 0) FROM audit_log", [], |r| {
            r.get(0)
        })
        .unwrap()
}

/// The action and new value of every audit row written after `id`, as JSON (null for no value).
fn rows_after(w: &support::World, id: i64) -> Vec<(String, Value)> {
    let conn = common::raw(&w.dir);
    let mut statement = conn
        .prepare("SELECT action, new_json FROM audit_log WHERE id > ?1 ORDER BY id")
        .unwrap();
    statement
        .query_map([id], |r| {
            let text: Option<String> = r.get(1)?;
            Ok((
                r.get::<_, String>(0)?,
                text.map_or(Value::Null, |t| serde_json::from_str(&t).unwrap()),
            ))
        })
        .unwrap()
        .map(Result::unwrap)
        .collect()
}

fn voucher_count(w: &support::World) -> i64 {
    common::raw(&w.dir)
        .query_row("SELECT COUNT(*) FROM vouchers", [], |r| r.get(0))
        .unwrap()
}

/// The balance of an account in paisa, debit minus credit.
fn balance(w: &support::World, account_id: i64) -> i64 {
    common::raw(&w.dir)
        .query_row(
            "SELECT COALESCE(SUM(dr_paisa) - SUM(cr_paisa), 0) FROM journal_lines WHERE account_id = ?1",
            [account_id],
            |r| r.get(0),
        )
        .unwrap()
}

/// Cash in hand in paisa (account 01010001).
fn cash(w: &support::World) -> i64 {
    let id: i64 = common::raw(&w.dir)
        .query_row("SELECT id FROM accounts WHERE code = '01010001'", [], |r| {
            r.get(0)
        })
        .unwrap();
    balance(w, id)
}

fn shop_expense(w: &support::World, amount: &str) -> ShopExpenseInput {
    let head: i64 = common::raw(&w.dir)
        .query_row(
            "SELECT id FROM expense_heads ORDER BY id LIMIT 1",
            [],
            |r| r.get(0),
        )
        .unwrap();
    ShopExpenseInput {
        date: "10-10-2026".into(),
        expense_head_id: Some(head),
        amount: amount.into(),
        paid_to: None,
        narration: None,
        confirm_cash_below_zero: false,
    }
}

#[test]
fn a_save_from_the_panel_marks_every_audit_row_and_uses_up_its_draft() {
    let w = full_day();

    // A receipt, a payment and a shop expense, each with its own draft.
    open_draft(&w, "d-7", "receipt", "new", None);
    let before = last_audit_id(&w);
    let saved = {
        let _scope = origin::enter(&w.env.ctx, panel("d-7")).unwrap();
        vouchers::save_receipt(&w.env.ctx, &w.owner, &receipt(w.akram, "100")).unwrap()
    };
    let rows = rows_after(&w, before);
    assert!(!rows.is_empty(), "the save wrote no audit row");
    for (action, value) in &rows {
        assert_eq!(value["origin"], "assistant", "{action}: {value}");
        assert_eq!(value["draft_id"], "d-7", "{action}: {value}");
        assert!(value.get("sign_given").is_none(), "{action}: {value}");
    }
    // The draft is saved in the same save, with the voucher it made.
    let row = draft(&w, "d-7");
    assert_eq!(row.outcome, "saved");
    assert_eq!(row.entity.as_deref(), Some("voucher"));
    assert_eq!(row.entity_id, Some(saved.voucher_id));
    assert!(row.saved_at.is_some());

    open_draft(&w, "d-8", "payment", "new", None);
    let before = last_audit_id(&w);
    {
        let _scope = origin::enter(&w.env.ctx, panel("d-8")).unwrap();
        vouchers::save_payment(&w.env.ctx, &w.owner, &payment(w.karim, "100")).unwrap();
    }
    let rows = rows_after(&w, before);
    assert!(!rows.is_empty());
    assert!(rows.iter().all(|(_, v)| v["draft_id"] == "d-8"), "{rows:?}");
    assert_eq!(draft(&w, "d-8").outcome, "saved");

    open_draft(&w, "d-9", "shop_expense", "new", None);
    let before = last_audit_id(&w);
    {
        let _scope = origin::enter(&w.env.ctx, panel("d-9")).unwrap();
        vouchers::save_shop_expense(&w.env.ctx, &w.owner, &shop_expense(&w, "500")).unwrap();
    }
    let rows = rows_after(&w, before);
    assert!(!rows.is_empty());
    assert!(
        rows.iter()
            .all(|(_, v)| v["origin"] == "assistant" && v["draft_id"] == "d-9"),
        "{rows:?}"
    );
    assert_eq!(draft(&w, "d-9").outcome, "saved");
}

#[test]
fn a_save_with_no_origin_or_the_screen_writes_the_rows_it_always_did() {
    let w = full_day();
    for scope in [None, Some(Origin::Screen)] {
        let before = last_audit_id(&w);
        {
            let _scope = origin::enter(&w.env.ctx, scope).unwrap();
            vouchers::save_receipt(&w.env.ctx, &w.owner, &receipt(w.akram, "100")).unwrap();
        }
        let rows = rows_after(&w, before);
        assert!(!rows.is_empty());
        for (action, value) in rows {
            assert!(
                value.get("origin").is_none() && value.get("draft_id").is_none(),
                "{action}: {value}"
            );
        }
    }
    // The scope ends with the save: a later save with no scope is not marked either.
    let before = last_audit_id(&w);
    vouchers::save_receipt(&w.env.ctx, &w.owner, &receipt(w.akram, "100")).unwrap();
    assert!(
        rows_after(&w, before)
            .iter()
            .all(|(_, v)| v.get("origin").is_none())
    );
}

#[test]
fn a_draft_saves_once_whatever_is_pressed_or_repeated() {
    // PRD FR-7.94, plan 113 rule W13 and E2E-79: the save pressed twice saves once.
    let w = full_day();
    open_draft(&w, "d-1", "receipt", "new", None);
    let before = voucher_count(&w);
    let cash_before = cash(&w);
    {
        let _scope = origin::enter(&w.env.ctx, panel("d-1")).unwrap();
        vouchers::save_receipt(&w.env.ctx, &w.owner, &receipt(w.akram, "500")).unwrap();
    }
    assert_eq!(voucher_count(&w), before + 1);
    assert_eq!(cash(&w), cash_before + 50_000);

    // The second press, a repeated message or a crash and retry: refused before anything is written.
    let audit = last_audit_id(&w);
    let error = origin::enter(&w.env.ctx, panel("d-1")).unwrap_err();
    assert_eq!(
        codes(&error),
        vec![(
            ErrorCode::ErrDraftAlreadySaved,
            Some("origin.draft_id".to_owned())
        )]
    );
    assert_eq!(voucher_count(&w), before + 1);
    assert_eq!(last_audit_id(&w), audit);

    // A card that was left, expired or failed cannot save either, and a draft no card opened is
    // refused too.
    for (id, outcome) in [("d-l", "left"), ("d-e", "expired"), ("d-f", "failed")] {
        open_draft(&w, id, "receipt", "new", None);
        let now = w.env.ctx.now_text();
        w.env
            .ctx
            .db()
            .write(|tx| {
                assistant_drafts::close(tx, id, outcome, &now, None)
                    .map_err(mandi_services::db::DbError::from)
            })
            .unwrap();
        let error = origin::enter(&w.env.ctx, panel(id)).unwrap_err();
        assert!(error.has_code(ErrorCode::ErrDraftNotOpen), "{outcome}");
    }
    let error = origin::enter(&w.env.ctx, panel("d-none")).unwrap_err();
    assert!(error.has_code(ErrorCode::ErrDraftNotFound));
    assert_eq!(voucher_count(&w), before + 1);
}

#[test]
fn a_save_that_fails_leaves_its_draft_open_so_the_card_can_try_again() {
    let w = full_day();
    open_draft(&w, "d-2", "receipt", "new", None);
    let before = voucher_count(&w);
    {
        let _scope = origin::enter(&w.env.ctx, panel("d-2")).unwrap();
        let error =
            vouchers::save_receipt(&w.env.ctx, &w.owner, &receipt(w.akram, "abc")).unwrap_err();
        assert!(error.has_code(ErrorCode::ErrNotANumber), "{error:?}");
    }
    assert_eq!(voucher_count(&w), before);
    assert_eq!(draft(&w, "d-2").outcome, "open");
    // The corrected card saves.
    {
        let _scope = origin::enter(&w.env.ctx, panel("d-2")).unwrap();
        vouchers::save_receipt(&w.env.ctx, &w.owner, &receipt(w.akram, "100")).unwrap();
    }
    assert_eq!(draft(&w, "d-2").outcome, "saved");
    assert_eq!(voucher_count(&w), before + 1);
}

#[test]
fn a_list_of_rows_is_one_save_of_one_draft() {
    let w = full_day();
    open_draft(&w, "d-3", "receipt", "new", None);
    let before = voucher_count(&w);
    {
        let _scope = origin::enter(&w.env.ctx, panel("d-3")).unwrap();
        let saved = vouchers::save_receipts_batch(
            &w.env.ctx,
            &w.owner,
            &ReceiptsInput {
                rows: vec![receipt(w.akram, "100"), receipt(w.arshad, "200")],
            },
        )
        .unwrap();
        assert_eq!(saved.rows.len(), 2);
    }
    assert_eq!(voucher_count(&w), before + 2);
    assert_eq!(draft(&w, "d-3").outcome, "saved");
}

#[test]
fn a_scope_that_only_marks_does_not_use_up_the_draft() {
    // The reopen-and-fix of a closed day (PRD FR-21.4) runs before the save of the card.
    let w = full_day();
    open_draft(&w, "d-4", "receipt", "new", None);
    let before = last_audit_id(&w);
    {
        let _scope = origin::enter_marked(panel("d-4")).unwrap();
        vouchers::save_receipt(&w.env.ctx, &w.owner, &receipt(w.akram, "100")).unwrap();
    }
    assert_eq!(draft(&w, "d-4").outcome, "open");
    assert!(
        rows_after(&w, before)
            .iter()
            .all(|(_, v)| v["draft_id"] == "d-4")
    );
}

#[test]
fn a_bad_draft_number_is_refused_before_anything_is_written() {
    let w = full_day();
    let before = last_audit_id(&w);
    for bad in ["", "d 7", &"x".repeat(65)] {
        let error = origin::enter(&w.env.ctx, panel(bad)).unwrap_err();
        assert!(
            error.has_code(ErrorCode::ErrRequired) || error.has_code(ErrorCode::ErrFormatInvalid),
            "{bad}: {error:?}"
        );
    }
    assert_eq!(last_audit_id(&w), before);
    // After the refusals the thread is back to the screen.
    assert_eq!(origin::current(), Origin::Screen);
    vouchers::save_receipt(&w.env.ctx, &w.owner, &receipt(w.akram, "100")).unwrap();
    assert!(
        rows_after(&w, before)
            .iter()
            .all(|(_, v)| v.get("origin").is_none())
    );
}

/// The receipt of the worked day (وصولی 1, 10,000) as (id, version).
fn first_receipt(w: &support::World) -> (i64, i64) {
    common::raw(&w.dir)
        .query_row(
            "SELECT id, version FROM vouchers WHERE type = 'receipt' ORDER BY id LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap()
}

fn edit_to(
    w: &support::World,
    id: i64,
    version: i64,
    amount: &str,
    sign: &str,
) -> VoucherEditInput {
    let mut entry = receipt(w.akram, amount);
    entry.date = "10-10-2026".into();
    VoucherEditInput {
        id,
        version,
        entry: VoucherEntry::Receipt(entry),
        reason: "رقم غلط تھی".into(),
        sign: sign.into(),
        confirm_cash_below_zero: false,
    }
}

#[test]
fn an_edit_from_the_panel_needs_the_reason_and_the_sign_on_any_day() {
    // Plan 113 E2E-76: وصولی 1 from 10,000 to 9,000. The day is open and it is today's entry: the
    // panel asks the reason and the sign all the same (rule W5).
    let w = full_day();
    let (id, version) = first_receipt(&w);
    open_draft(&w, "d-e1", "receipt", "edit", Some(("voucher", id)));
    let (akram_before, cash_before) = (balance(&w, w.akram), cash(&w));
    assert_eq!(akram_before, 288_000); // 2,880 بنام
    assert_eq!(cash_before, 5_848_400);

    // Nothing typed: both are asked, together.
    let error = origin::enter(&w.env.ctx, edit_panel("d-e1", None, None)).unwrap_err();
    assert_eq!(
        codes(&error),
        vec![
            (ErrorCode::ErrReasonRequired, Some("reason".to_owned())),
            (ErrorCode::ErrSignRequired, Some("sign".to_owned())),
        ]
    );

    // A wrong sign: refused, the draft stays open, one audit row, never the sign.
    let before = last_audit_id(&w);
    let error = origin::enter(
        &w.env.ctx,
        edit_panel("d-e1", Some("رقم غلط تھی"), Some("munshi")),
    )
    .unwrap_err();
    assert_eq!(
        codes(&error),
        vec![(ErrorCode::ErrSignWrong, Some("sign".to_owned()))]
    );
    let rows = rows_after(&w, before);
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(rows[0].0, "assistant_edit_sign_wrong");
    assert_eq!(rows[0].1["draft_id"], "d-e1");
    assert!(!rows[0].1.to_string().contains("munshi"));
    assert_eq!(draft(&w, "d-e1").outcome, "open");
    assert_eq!(
        (balance(&w, w.akram), cash(&w)),
        (akram_before, cash_before)
    );

    // The right sign: the edit saves, marked, with the proof noted and no sign in the audit log.
    let before = last_audit_id(&w);
    {
        let _scope = origin::enter(
            &w.env.ctx,
            edit_panel("d-e1", Some("رقم غلط تھی"), Some("adnan")),
        )
        .unwrap();
        vouchers::edit(
            &w.env.ctx,
            &w.owner,
            &edit_to(&w, id, version, "9,000", "adnan"),
        )
        .unwrap();
    }
    assert_eq!(balance(&w, w.akram), 388_000); // 3,880 بنام
    assert_eq!(cash(&w), 5_748_400); // 57,484
    let rows = rows_after(&w, before);
    assert!(!rows.is_empty());
    for (action, value) in &rows {
        assert_eq!(value["origin"], "assistant", "{action}: {value}");
        assert_eq!(value["draft_id"], "d-e1", "{action}: {value}");
        assert_eq!(value["sign_given"], true, "{action}: {value}");
        assert!(!value.to_string().contains("adnan"), "{action}: {value}");
    }
    let saved = draft(&w, "d-e1");
    assert_eq!(saved.outcome, "saved");
    // An edit keeps the entry it was opened for.
    assert_eq!(
        (saved.entity.as_deref(), saved.entity_id),
        (Some("voucher"), Some(id))
    );
}

#[test]
fn a_capital_edit_from_the_panel_needs_the_partner_unlock_first() {
    // Plan 113 rule W6 (PRD FR-17.11, Code Standards S8).
    let w = full_day();
    partner_code::set(
        &w.env.ctx,
        &w.owner,
        &PartnerCodeSetInput {
            password: OWNER_PASSWORD.into(),
            code: "4826".into(),
            code_again: "4826".into(),
        },
    )
    .unwrap();
    partner_code::lock(&w.env.ctx).unwrap();
    open_draft(&w, "d-c1", "capital_in", "edit", Some(("voucher", 1)));
    // Locked: the code is asked before the sign, even with a right sign typed.
    let error = origin::enter(
        &w.env.ctx,
        edit_panel("d-c1", Some("رقم غلط"), Some("adnan")),
    )
    .unwrap_err();
    assert_eq!(codes(&error), vec![(ErrorCode::ErrPartnerLocked, None)]);
    // A receipt edit has no such rule.
    open_draft(&w, "d-c2", "receipt", "edit", Some(("voucher", 1)));
    assert!(
        origin::enter(
            &w.env.ctx,
            edit_panel("d-c2", Some("رقم غلط"), Some("adnan"))
        )
        .is_ok()
    );
}

#[test]
fn the_cancel_and_bikri_refusals_follow_the_origin_in_scope() {
    // The two helpers the commands call after `enter_marked`.
    assert!(origin::refuse_cancel().is_ok());
    assert!(origin::refuse_bikri().is_ok());
    let _scope = origin::enter_marked(panel("d-1")).unwrap();
    assert!(
        origin::refuse_cancel()
            .unwrap_err()
            .has_code(ErrorCode::ErrAssistantCannotCancel)
    );
    assert!(
        origin::refuse_bikri()
            .unwrap_err()
            .has_code(ErrorCode::ErrAssistantNoBikri)
    );
}

#[test]
fn the_draft_table_changes_once_and_never_deletes() {
    let w = full_day();
    open_draft(&w, "d-t", "receipt", "new", None);
    let conn = common::raw(&w.dir);
    // A final draft never changes again, and a row is never deleted or replaced.
    let now = w.env.ctx.now_text();
    w.env
        .ctx
        .db()
        .write(|tx| {
            assistant_drafts::close(tx, "d-t", "left", &now, None)
                .map_err(mandi_services::db::DbError::from)
        })
        .unwrap();
    assert!(
        conn.execute(
            "UPDATE assistant_drafts SET outcome = 'open' WHERE draft_id = 'd-t'",
            []
        )
        .is_err()
    );
    assert!(
        conn.execute("DELETE FROM assistant_drafts WHERE draft_id = 'd-t'", [])
            .is_err()
    );
    let again = w.env.ctx.db().write(|tx| {
        assistant_drafts::insert(
            tx,
            &NewDraft {
                draft_id: "d-t",
                conversation_id: "c-1",
                action: "receipt",
                mode: "new",
                entity: None,
                entity_id: None,
                created_by: None,
            },
            &now,
        )
        .map_err(mandi_services::db::DbError::from)
    });
    assert!(again.is_err());
}
