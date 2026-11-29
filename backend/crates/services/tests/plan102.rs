//! Plan 102 (PRD FR-21.5, v1.62, Umar 29-11-2026): shop hours 05:00 to 21:00. Outside them a save
//! needs a reason and the Owner's sign, for that one save. The times are the plan's Section 4.
#![cfg(test)]

mod common;
mod reports_world;
#[allow(dead_code)]
#[path = "bikri_preview/support.rs"]
mod support;

use chrono::{Duration, TimeZone, Utc};
use mandi_services::core::cancel::VoucherCancelRequest;
use mandi_services::core::error::{ErrorCode, ErrorValue};
use mandi_services::core::hours::AfterHoursPass;
use mandi_services::core::partner_code::PartnerCodeSetInput;
use mandi_services::core::vouchers::{DayCloseInput, VoucherEditInput, VoucherEntry, VoucherSaved};
use mandi_services::{ServiceError, cancel_guard, day, hours, partner_code, vouchers};
use reports_world::*;
use serde::de::DeserializeOwned;
use serde_json::json;

use common::OWNER_PASSWORD;

const REASON: &str = "دیر سے وصولی";

fn typed<T: DeserializeOwned>(value: serde_json::Value) -> T {
    serde_json::from_value(value).unwrap()
}

/// Sets the clock to a shop time (Pakistan, UTC+5) of October 2026.
fn shop_time(w: &support::World, day: u32, hour: u32, minute: u32) {
    let shop = Utc
        .with_ymd_and_hms(2026, 10, day, hour, minute, 0)
        .single()
        .unwrap();
    w.env.clock.set(shop - Duration::hours(5));
}

fn pass(reason: &str, sign: &str) -> AfterHoursPass {
    AfterHoursPass {
        reason: reason.into(),
        sign: sign.into(),
    }
}

fn rejections(error: &ServiceError) -> Vec<(ErrorCode, Option<String>)> {
    match error {
        ServiceError::Rejected(items) => items.iter().map(|r| (r.code, r.field.clone())).collect(),
        other => panic!("not a rejection: {other:?}"),
    }
}

fn outside() -> Vec<(ErrorCode, Option<String>)> {
    vec![(ErrorCode::ErrOutsideHours, Some("after_hours".to_owned()))]
}

/// The date text of a shop day.
fn date(day: u32) -> String {
    format!("{day:02}-10-2026")
}

fn receipt_on(w: &support::World, day: u32) -> Result<VoucherSaved, ServiceError> {
    let mut input = receipt(w.akram, "100");
    input.date = date(day);
    vouchers::save_receipt(&w.env.ctx, &w.owner, &input)
}

fn entries(w: &support::World) -> i64 {
    common::raw(&w.dir)
        .query_row("SELECT COUNT(*) FROM journal_entries", [], |r| r.get(0))
        .unwrap()
}

fn late_saves(w: &support::World) -> i64 {
    common::audit_count(&w.dir, "after_hours_save")
}

/// The reason and new values of the last late save, and the text of every audit row.
fn last_late_save(w: &support::World) -> (String, String) {
    common::raw(&w.dir)
        .query_row(
            "SELECT reason, new_json FROM audit_log WHERE action = 'after_hours_save'
             ORDER BY id DESC LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap()
}

fn rows_naming(w: &support::World, text: &str) -> i64 {
    common::raw(&w.dir)
        .query_row(
            "SELECT COUNT(*) FROM audit_log WHERE instr(COALESCE(old_json, '') || COALESCE(new_json, '')
                 || COALESCE(reason, ''), ?1) > 0",
            [text],
            |r| r.get(0),
        )
        .unwrap()
}

#[test]
fn the_books_take_saves_from_five_to_nine_and_a_late_one_needs_the_pass() {
    // Plan 102 Section 4.
    let w = full_day();
    shop_time(&w, 10, 20, 59);
    receipt_on(&w, 10).unwrap();
    assert_eq!(late_saves(&w), 0);

    shop_time(&w, 10, 21, 0);
    let before = entries(&w);
    let error = receipt_on(&w, 10).unwrap_err();
    assert_eq!(rejections(&error), outside());
    let ServiceError::Rejected(items) = &error else {
        panic!("{error:?}");
    };
    assert_eq!(
        items[0].values.get("opening"),
        Some(&ErrorValue::Text("05:00".into()))
    );
    assert_eq!(
        items[0].values.get("closing"),
        Some(&ErrorValue::Text("21:00".into()))
    );
    assert_eq!(entries(&w), before);

    {
        let _pass = hours::enter(&w.env.ctx, Some(pass(REASON, "adnan"))).unwrap();
        receipt_on(&w, 10).unwrap();
    }
    assert_eq!(late_saves(&w), 1);
    assert_eq!(
        last_late_save(&w),
        (REASON.to_owned(), r#"{"time":"21:00"}"#.to_owned())
    );
    // The sign is never kept.
    assert_eq!(rows_naming(&w, "adnan"), 0);
    // The pass covered that one save only: the next late save asks again.
    assert_eq!(rejections(&receipt_on(&w, 10).unwrap_err()), outside());

    // 00:30 and 01:00 on the new date are closed too; 04:59 is; 05:00 is open.
    for (hour, minute) in [(0, 30), (1, 0), (4, 59)] {
        shop_time(&w, 11, hour, minute);
        assert_eq!(rejections(&receipt_on(&w, 11).unwrap_err()), outside());
    }
    shop_time(&w, 11, 5, 0);
    receipt_on(&w, 11).unwrap();
    assert_eq!(late_saves(&w), 1);
}

#[test]
fn a_wrong_or_missing_sign_saves_nothing_and_is_audited_without_the_text() {
    let w = full_day();
    shop_time(&w, 10, 22, 0);
    let before = entries(&w);
    let error = hours::enter(&w.env.ctx, Some(pass(REASON, "munshi"))).unwrap_err();
    assert_eq!(
        rejections(&error),
        vec![(ErrorCode::ErrSignWrong, Some("after_hours.sign".into()))]
    );
    assert_eq!(common::audit_count(&w.dir, "after_hours_sign_wrong"), 1);
    assert_eq!(rows_naming(&w, "munshi"), 0);
    assert_eq!(rejections(&receipt_on(&w, 10).unwrap_err()), outside());
    assert_eq!(entries(&w), before);

    let error = hours::enter(&w.env.ctx, Some(pass(" ", ""))).unwrap_err();
    assert_eq!(
        rejections(&error),
        vec![
            (
                ErrorCode::ErrReasonRequired,
                Some("after_hours.reason".into())
            ),
            (ErrorCode::ErrSignRequired, Some("after_hours.sign".into())),
        ]
    );

    // Inside the hours a pass is not read, and nothing is audited for it.
    shop_time(&w, 10, 14, 0);
    let _pass = hours::enter(&w.env.ctx, Some(pass(REASON, "munshi"))).unwrap();
    receipt_on(&w, 10).unwrap();
    assert_eq!(late_saves(&w), 0);
    assert_eq!(common::audit_count(&w.dir, "after_hours_sign_wrong"), 1);
}

#[test]
fn every_kind_of_save_asks_inside_its_own_transaction() {
    // Services called with no pass at 22:00 are refused and write nothing: the guard is in each
    // save, not only at the command.
    let w = full_day();
    let freight = support::id_of(&w.env, "02010002");
    shop_time(&w, 10, 22, 0);
    let before = entries(&w);
    let refused = |result: Result<(), ServiceError>, what: &str| {
        let error = result.expect_err(what);
        assert_eq!(
            rejections(&error)[0].0,
            ErrorCode::ErrOutsideHours,
            "{what}"
        );
    };
    let mut draft = support::draft(vec![support::with_sales(
        support::bare_lot(&w, "lot-1", w.rahim, w.banana, "10"),
        vec![support::sale("line-1", w.akram, "10", "100")],
    )]);
    draft.header.entry_date = date(10);
    refused(
        mandi_services::bikri::save(&w.env.ctx, &w.owner, &typed_save(draft)).map(drop),
        "bikri",
    );
    refused(receipt_on(&w, 10).map(drop), "receipt");
    refused(
        vouchers::save_payment(&w.env.ctx, &w.owner, &payment(freight, "100")).map(drop),
        "payment",
    );
    refused(
        vouchers::save_advance(
            &w.env.ctx,
            &w.owner,
            &typed(
                json!({ "date": date(10), "seller_account_id": w.rahim, "amount": "100",
                "expected_goods": "", "narration": "", "confirm_cash_below_zero": false }),
            ),
        )
        .map(drop),
        "advance",
    );
    let head: i64 = common::raw(&w.dir)
        .query_row("SELECT MIN(id) FROM expense_heads", [], |r| r.get(0))
        .unwrap();
    refused(
        vouchers::save_shop_expense(
            &w.env.ctx,
            &w.owner,
            &typed(
                json!({ "date": date(10), "expense_head_id": head, "amount": "100",
                "paid_to": null, "narration": null, "confirm_cash_below_zero": false }),
            ),
        )
        .map(drop),
        "shop expense",
    );
    refused(
        vouchers::general_save(
            &w.env.ctx,
            &w.owner,
            &typed(json!({ "date": date(10), "narration": null, "lines": [
                { "account_id": w.akram, "dr": "100", "cr": "", "narration": null },
                { "account_id": w.rahim, "dr": "", "cr": "100", "narration": null }
            ], "confirm_cash_below_zero": false })),
        )
        .map(drop),
        "journal",
    );
    assert_eq!(entries(&w), before);
    assert_eq!(late_saves(&w), 0);
}

fn typed_save(
    draft: mandi_services::core::bikri::BikriDraft,
) -> mandi_services::core::bikri::BikriSaveInput {
    mandi_services::core::bikri::BikriSaveInput {
        draft,
        confirm_cash_below_zero: false,
    }
}

#[test]
fn the_box_of_an_edit_or_a_cancel_is_the_pass_so_it_is_asked_once() {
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
    let saved = receipt_on(&w, 10).unwrap();
    shop_time(&w, 10, 22, 0);

    // The edit's reason and sign (PRD FR-15.3) count.
    let version = vouchers::get(&w.env.ctx, saved.voucher_id).unwrap().version;
    let mut entry = receipt(w.akram, "200");
    entry.date = date(10);
    vouchers::edit(
        &w.env.ctx,
        &w.owner,
        &VoucherEditInput {
            id: saved.voucher_id,
            version,
            entry: VoucherEntry::Receipt(entry),
            reason: "غلط رقم".into(),
            sign: "adnan".into(),
            confirm_cash_below_zero: false,
        },
    )
    .unwrap();
    assert_eq!(late_saves(&w), 1);
    assert_eq!(last_late_save(&w).0, "غلط رقم");

    // A cancel's box (PRD FR-7.93) counts too, and the next save still asks.
    let version = vouchers::get(&w.env.ctx, saved.voucher_id).unwrap().version;
    let request: VoucherCancelRequest = typed(json!({
        "id": saved.voucher_id, "version": version, "reason": "دوبارہ",
        "partner_code": "4826", "sign": "adnan"
    }));
    cancel_guard::cancel_voucher(&w.env.ctx, &w.owner, &request).unwrap();
    assert_eq!(late_saves(&w), 2);
    assert_eq!(last_late_save(&w).0, "دوبارہ");
    assert_eq!(rejections(&receipt_on(&w, 10).unwrap_err()), outside());
}

#[test]
fn the_one_box_of_a_reopen_and_fix_opened_late_covers_one_save() {
    // PRD FR-21.4 and FR-21.5: after the automatic close at 21:00 the one box asks once for both.
    let w = full_day();
    day::close(&w.env.ctx, &w.owner, &DayCloseInput { up_to: date(10) }).unwrap();
    shop_time(&w, 10, 22, 0);
    let fix = day::fix_open(
        &w.env.ctx,
        &w.owner,
        &typed(json!({ "date": date(10), "reason": "رہ گئی وصولی", "sign": "adnan" })),
    )
    .unwrap();
    receipt_on(&w, 10).unwrap();
    assert_eq!(late_saves(&w), 1);
    assert_eq!(last_late_save(&w).0, "رہ گئی وصولی");
    assert_eq!(rejections(&receipt_on(&w, 10).unwrap_err()), outside());
    day::fix_close(&w.env.ctx, &w.owner, &typed(json!({ "token": fix.token }))).unwrap();

    // A box asked inside the hours does not cover a save after them.
    shop_time(&w, 11, 14, 0);
    day::fix_open(
        &w.env.ctx,
        &w.owner,
        &typed(json!({ "date": date(10), "reason": "غلطی", "sign": "adnan" })),
    )
    .unwrap();
    shop_time(&w, 11, 21, 30);
    assert_eq!(rejections(&receipt_on(&w, 10).unwrap_err()), outside());
}

#[test]
fn a_batch_under_a_late_fix_saves_every_row_with_one_box() {
    let w = full_day();
    day::close(&w.env.ctx, &w.owner, &DayCloseInput { up_to: date(10) }).unwrap();
    shop_time(&w, 10, 22, 0);
    day::fix_open(
        &w.env.ctx,
        &w.owner,
        &typed(json!({ "date": date(10), "reason": "اگراہی", "sign": "adnan" })),
    )
    .unwrap();
    let row = |account: i64| {
        let mut input = receipt(account, "100");
        input.date = date(10);
        input
    };
    let saved = vouchers::save_receipts_batch(
        &w.env.ctx,
        &w.owner,
        &mandi_services::core::vouchers::ReceiptsInput {
            rows: vec![row(w.akram), row(w.arshad)],
        },
    )
    .unwrap();
    assert!(saved.rows.iter().all(|r| r.errors.is_empty()), "{saved:?}");
    assert_eq!(late_saves(&w), 2);
    assert_eq!(rejections(&receipt_on(&w, 10).unwrap_err()), outside());
}

#[test]
fn undo_accounts_and_the_close_do_not_ask() {
    let w = full_day();
    shop_time(&w, 10, 20, 59);
    let mut draft = support::draft(vec![support::with_sales(
        support::bare_lot(&w, "lot-1", w.rahim, w.banana, "10"),
        vec![support::sale("line-1", w.akram, "10", "100")],
    )]);
    draft.header.entry_date = date(10);
    let saved = save(&w, &draft);
    // 61 s later it is 21:00; the 10-second undo has passed too, so the screen's confirm window is
    // not used: the undo itself is not gated.
    shop_time(&w, 10, 21, 0);
    mandi_services::bikri::undo(
        &w.env.ctx,
        &w.owner,
        &typed(json!({ "id": saved.bikri_id, "confirm_cash_below_zero": false })),
    )
    .unwrap();
    shop_time(&w, 10, 23, 0);
    support::add_account(
        &w.env,
        &w.owner,
        mandi_services::core::accounts::AccountType::Buyer,
        "طارق",
        "Tariq",
        true,
        "",
    );
    day::close(&w.env.ctx, &w.owner, &DayCloseInput { up_to: date(10) }).unwrap();
    assert_eq!(late_saves(&w), 0);
}

#[test]
fn the_day_status_follows_the_stored_times_in_shop_time() {
    let w = full_day();
    shop_time(&w, 10, 21, 0);
    let now = hours::shop_hours(&w.env.ctx).unwrap();
    assert_eq!(
        (
            now.opening_time.as_str(),
            now.closing_time.as_str(),
            now.outside_now
        ),
        ("05:00", "21:00", true)
    );
    // The stored times win (PRD Section 21): 06:00 to 22:00.
    common::raw(&w.dir)
        .execute(
            "INSERT INTO settings (key, value_json) VALUES ('opening_time', '\"06:00\"'),
                 ('backup', '{\"closing_time\":\"22:00\"}')",
            [],
        )
        .unwrap();
    assert!(!hours::shop_hours(&w.env.ctx).unwrap().outside_now);
    receipt_on(&w, 10).unwrap();
    shop_time(&w, 11, 5, 30);
    assert_eq!(rejections(&receipt_on(&w, 11).unwrap_err()), outside());
}

// ---- Every save of an entry calls the guard -------------------------------------------------------

/// Writes in the entry modules that are not a save of an entry, and why.
const NOT_ENTRY_SAVES: [(&str, &str); 7] = [
    ("vouchers/edit.rs", "check_edit_sign"), // the audit entry of a wrong sign
    ("gardens/header_edit.rs", "rent_sign"), // the audit entry of a wrong sign
    ("bikri/cancel.rs", "undo"),             // the 10-second undo (PRD FR-7.47)
    ("bikri/mixed.rs", "undo"),              // the 10-second undo
    ("gardens/arrivals.rs", "set_sell_date"), // the date to sell posts nothing
    ("purchases/mod.rs", "set_sell_date"),   // the date to sell posts nothing
    ("edit/rehearse.rs", "rehearse"),        // a preview, rolled back
];

fn rust_files(folder: &std::path::Path, found: &mut Vec<std::path::PathBuf>) {
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            rust_files(&path, found);
        } else if path.extension().is_some_and(|e| e == "rs") {
            found.push(path);
        }
    }
}

/// The name of the function a position is in: the last `fn name` before it.
fn function_at(text: &str, at: usize) -> String {
    let head = &text[..at];
    let start = head.rfind("\nfn ").into_iter().chain(head.rfind(" fn "));
    let from = start.max().unwrap_or(0);
    head[from..]
        .split_once("fn ")
        .map_or("", |(_, rest)| rest)
        .chars()
        .take_while(|c| c.is_alphanumeric() || *c == '_')
        .collect()
}

#[test]
fn every_save_in_the_entry_modules_calls_the_guard() {
    // A new write in these modules calls `hours::gate` first, or is listed above with the reason.
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    for module in [
        "vouchers",
        "bikri",
        "gardens",
        "trips",
        "purchases",
        "fruit",
        "edit",
    ] {
        rust_files(&src.join(module), &mut files);
    }
    files.push(src.join("month.rs"));
    let (mut guarded, mut listed) = (0, Vec::new());
    for path in files {
        let text = std::fs::read_to_string(&path).unwrap();
        let name = path
            .strip_prefix(&src)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        for (at, _) in text.match_indices(".write(") {
            if !text[..at].trim_end().ends_with("db") {
                continue;
            }
            let body: String = text[at..].chars().take(200).collect();
            if body.contains("crate::hours::gate(ctx,") {
                guarded += 1;
                continue;
            }
            let function = function_at(&text, at);
            assert!(
                NOT_ENTRY_SAVES
                    .iter()
                    .any(|(f, n)| *f == name && *n == function),
                "{name}: {function} writes without the shop hours guard"
            );
            listed.push((name.clone(), function));
        }
    }
    assert!(guarded >= 45, "only {guarded} guarded saves");
    assert_eq!(listed.len(), NOT_ENTRY_SAVES.len(), "{listed:?}");
}
