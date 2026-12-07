//! Plan 113 T2 and T4 (PRD FR-7.99, plan Section 9 X3, X5, X6, X8, X10, X12, X15, A102, E2E-79,
//! E2E-80): the warnings of an entry card that need the books. They only warn: nothing is saved
//! here.
#![cfg(test)]

mod common;
mod reports_world;
#[allow(dead_code)]
#[path = "bikri_preview/support.rs"]
mod support;

use common::set_today;
use mandi_services::assistant_checks::{WarningsInput, warnings};
use mandi_services::core::accounts::AccountType;
use mandi_services::core::error::{ErrorCode, ErrorValue, FieldError};
use mandi_services::core::expenses::ShopExpenseInput;
use mandi_services::core::lent::{LentPersonCreateInput, MoneyLentInput};
use mandi_services::core::masters::{ExpenseHeadInput, MasterInput};
use mandi_services::core::partners::{PartnersSetSharesInput, ShareInput};
use mandi_services::core::vouchers::AdvanceInput;
use mandi_services::{ServiceError, lent, masters, partners, vouchers};
use reports_world::*;

fn number(error: &FieldError, key: &str) -> i64 {
    match error.values.get(key) {
        Some(ErrorValue::Number(n)) => *n,
        other => panic!("{key} is {other:?}"),
    }
}

fn text(error: &FieldError, key: &str) -> String {
    match error.values.get(key) {
        Some(ErrorValue::Text(t)) => t.clone(),
        other => panic!("{key} is {other:?}"),
    }
}

fn codes(found: &[FieldError]) -> Vec<ErrorCode> {
    found.iter().map(|e| e.code).collect()
}

fn card(action: &str) -> WarningsInput {
    WarningsInput {
        action: action.into(),
        ..WarningsInput::default()
    }
}

fn receipt_card(account: i64, amount: &str) -> WarningsInput {
    WarningsInput {
        account_id: Some(account),
        amount: Some(amount.into()),
        ..card("receipt")
    }
}

/// The electricity head, made like the worked day does (a spelling made by rules is confirmed).
fn expense_head(w: &support::World) -> i64 {
    let mut words: Vec<String> = Vec::new();
    loop {
        let input = ExpenseHeadInput {
            id: None,
            version: None,
            code: String::new(),
            name_ur: "بجلی".into(),
            name_en: "Electricity".into(),
            confirmed_rules_words: words.clone(),
        };
        match masters::save(&w.env.ctx, &w.owner, &MasterInput::ExpenseHead(input)) {
            Ok(_) => break,
            Err(ServiceError::Rejected(items))
                if items
                    .iter()
                    .all(|i| i.code == ErrorCode::ErrSpellingUnconfirmed) =>
            {
                for item in items {
                    if let Some(ErrorValue::Text(t)) = item.values.get("words") {
                        words.extend(t.split(' ').map(str::to_owned));
                    }
                }
            }
            Err(other) => panic!("{other:?}"),
        }
    }
    common::raw(&w.dir)
        .query_row(
            "SELECT id FROM expense_heads ORDER BY id LIMIT 1",
            [],
            |r| r.get(0),
        )
        .unwrap()
}

/// A world with the shares set from 01-08-2026 and the electricity head. Today is 01-08-2026.
fn history_world() -> (support::World, i64) {
    let w = support::world_with(50_000, false);
    set_today(&w.env, 2026, 8, 1);
    let ids: Vec<i64> = {
        let conn = common::raw(&w.dir);
        let mut statement = conn.prepare("SELECT id FROM partners ORDER BY id").unwrap();
        statement
            .query_map([], |r| r.get(0))
            .unwrap()
            .map(Result::unwrap)
            .collect()
    };
    partners::set_shares(
        &w.env.ctx,
        &w.owner,
        &PartnersSetSharesInput {
            effective_from: "01-08-2026".into(),
            shares: ids
                .iter()
                .zip(["40", "30", "30"])
                .map(|(&partner_id, share)| ShareInput {
                    partner_id,
                    share: share.into(),
                })
                .collect(),
        },
    )
    .unwrap();
    let head = expense_head(&w);
    (w, head)
}

/// Electricity of 3,000 saved on the 5th of August, September and October 2026. Today is
/// 10-10-2026.
fn electricity_world() -> (support::World, i64) {
    let (w, head) = history_world();
    for (month, day) in [(8, 5), (9, 5), (10, 5)] {
        set_today(&w.env, 2026, month, day);
        save_expense(&w, head, "3,000", &format!("{day:02}-{month:02}-2026"));
    }
    set_today(&w.env, 2026, 10, 10);
    (w, head)
}

fn save_expense(w: &support::World, head: i64, amount: &str, date: &str) {
    vouchers::save_shop_expense(
        &w.env.ctx,
        &w.owner,
        &ShopExpenseInput {
            date: date.into(),
            expense_head_id: Some(head),
            amount: amount.into(),
            paid_to: None,
            narration: None,
            confirm_cash_below_zero: false,
        },
    )
    .unwrap();
}

fn expense_card(head: i64, amount: &str) -> WarningsInput {
    WarningsInput {
        expense_head_id: Some(head),
        amount: Some(amount.into()),
        ..card("shop_expense")
    }
}

#[test]
fn e2e_80_ten_times_the_largest_of_three_earlier_entries_warns() {
    // Electricity at 3,000 in August, September and October; then 30,000.
    let (w, head) = electricity_world();
    let found = warnings(&w.env.ctx, &expense_card(head, "30,000")).unwrap();
    assert_eq!(codes(&found), vec![ErrorCode::ErrAmountFarAboveUsual]);
    assert_eq!(found[0].field, "amount");
    assert_eq!(number(&found[0], "usual_paisa"), 300_000); // 3,000
    assert_eq!(number(&found[0], "count"), 3);
    // More still warns; one rupee hundred below ten times does not; a usual bill does not.
    assert_eq!(
        codes(&warnings(&w.env.ctx, &expense_card(head, "300,000")).unwrap()),
        vec![ErrorCode::ErrAmountFarAboveUsual]
    );
    for amount in ["29,999", "29,900", "3,000", "100"] {
        let found = warnings(&w.env.ctx, &expense_card(head, amount)).unwrap();
        assert!(
            !codes(&found).contains(&ErrorCode::ErrAmountFarAboveUsual),
            "{amount}: {found:?}"
        );
    }
    // The same amount typed for another head, or with no head yet, has no history.
    assert!(
        warnings(&w.env.ctx, &card("shop_expense"))
            .unwrap()
            .is_empty()
    );
    // An amount that is not a number, or is 0, is the preview's error, not a warning.
    for bad in ["abc", "0", "", "30,000.50"] {
        assert!(
            warnings(&w.env.ctx, &expense_card(head, bad))
                .unwrap()
                .is_empty(),
            "{bad}"
        );
    }
}

#[test]
fn two_earlier_entries_are_not_enough_and_old_ones_are_not_counted() {
    let (w, head) = history_world();
    // One big bill more than a year back, then two usual ones in the last year.
    for (date, amount) in [
        ((2026, 8, 5), "9,000"),
        ((2027, 9, 5), "3,000"),
        ((2027, 10, 5), "3,000"),
    ] {
        set_today(&w.env, date.0, date.1, date.2);
        save_expense(
            &w,
            head,
            amount,
            &format!("{:02}-{:02}-{}", date.2, date.1, date.0),
        );
    }
    // Today 10-10-2027: three entries exist, but only two are in the last 12 months, so nothing is
    // usual yet.
    set_today(&w.env, 2027, 10, 10);
    assert!(
        warnings(&w.env.ctx, &expense_card(head, "90,000"))
            .unwrap()
            .is_empty()
    );
    // A third usual bill in the last year makes 3,000 the usual; the old 9,000 does not count.
    set_today(&w.env, 2027, 10, 8);
    save_expense(&w, head, "3,000", "08-10-2027");
    set_today(&w.env, 2027, 10, 10);
    let found = warnings(&w.env.ctx, &expense_card(head, "30,000")).unwrap();
    assert_eq!(codes(&found), vec![ErrorCode::ErrAmountFarAboveUsual]);
    assert_eq!(number(&found[0], "usual_paisa"), 300_000);
    assert_eq!(number(&found[0], "count"), 3);
}

#[test]
fn e2e_79_the_same_receipt_asked_again_shows_the_warning_of_the_saved_one() {
    let w = full_day();
    // The worked day saved a وصولی of 10,000 from اکرم today (وصولی 1).
    let found = warnings(&w.env.ctx, &receipt_card(w.akram, "10,000")).unwrap();
    let same: Vec<_> = found
        .iter()
        .filter(|e| e.code == ErrorCode::ErrSameEntryToday)
        .collect();
    assert_eq!(same.len(), 1, "{found:?}");
    assert_eq!(number(same[0], "number"), 1);
    let time = text(same[0], "time");
    assert!(
        time.len() == 5 && time.as_bytes().get(2) == Some(&b':'),
        "{time}"
    );
    // Another amount, another party and another type are not the same entry.
    let other = |input: &WarningsInput| {
        codes(&warnings(&w.env.ctx, input).unwrap()).contains(&ErrorCode::ErrSameEntryToday)
    };
    assert!(!other(&receipt_card(w.akram, "9,000")));
    assert!(!other(&receipt_card(w.arshad, "10,000")));
    assert!(!other(&WarningsInput {
        account_id: Some(w.akram),
        amount: Some("10,000".into()),
        ..card("payment")
    }));
    // A voucher saved on an earlier shop day is not "today".
    set_today(&w.env, 2026, 10, 11);
    assert!(!other(&receipt_card(w.akram, "10,000")));
}

#[test]
fn a_date_that_is_not_today_warns() {
    let w = full_day();
    let mut input = receipt_card(w.akram, "100");
    // Empty, today and a shortcut for today give nothing.
    for date in [None, Some(""), Some("10-10-2026")] {
        input.date = date.map(Into::into);
        assert!(
            !codes(&warnings(&w.env.ctx, &input).unwrap()).contains(&ErrorCode::ErrDateNotToday),
            "{date:?}"
        );
    }
    input.date = Some("05-10-2026".into());
    let found = warnings(&w.env.ctx, &input).unwrap();
    assert_eq!(found[0].code, ErrorCode::ErrDateNotToday);
    assert_eq!(found[0].field, "date");
    assert_eq!(text(&found[0], "date"), "05-10-2026");
    // A date that does not read is the preview's error.
    input.date = Some("31-31-2026".into());
    assert!(warnings(&w.env.ctx, &input).unwrap().is_empty());
}

#[test]
fn a_receipt_above_what_the_buyer_owes_warns_with_the_extra() {
    // E2E-71: اکرم owes 2,880; 5,000 is 2,120 over.
    let w = full_day();
    let found = warnings(&w.env.ctx, &receipt_card(w.akram, "5,000")).unwrap();
    let above: Vec<_> = found
        .iter()
        .filter(|e| e.code == ErrorCode::ErrReceiptAboveDues)
        .collect();
    assert_eq!(above.len(), 1, "{found:?}");
    assert_eq!(number(above[0], "dues_paisa"), 288_000);
    assert_eq!(number(above[0], "extra_paisa"), 212_000);
    // Exactly what he owes, or less, does not warn.
    for amount in ["2,880", "100"] {
        let found = warnings(&w.env.ctx, &receipt_card(w.akram, amount)).unwrap();
        assert!(
            !codes(&found).contains(&ErrorCode::ErrReceiptAboveDues),
            "{amount}"
        );
    }
    // A buyer who owes nothing: all of it is extra.
    let nobody = support::add_account(
        &w.env,
        &w.owner,
        AccountType::Buyer,
        "طارق محمود",
        "Tariq Mehmood",
        true,
        "",
    );
    let found = warnings(&w.env.ctx, &receipt_card(nobody, "500")).unwrap();
    let above = found
        .iter()
        .find(|e| e.code == ErrorCode::ErrReceiptAboveDues)
        .unwrap();
    assert_eq!(
        (number(above, "dues_paisa"), number(above, "extra_paisa")),
        (0, 50_000)
    );
    // A seller returning an advance has his own refusal in the preview, not this warning.
    let found = warnings(&w.env.ctx, &receipt_card(w.rahim, "500")).unwrap();
    assert!(!codes(&found).contains(&ErrorCode::ErrReceiptAboveDues));
}

#[test]
fn cash_lent_to_a_buyer_above_his_credit_limit_warns() {
    let w = full_day();
    // اکرم owes 2,880; his limit is 5,000.
    common::raw(&w.dir)
        .execute(
            "UPDATE accounts SET credit_limit_paisa = 500000 WHERE id = ?1",
            [w.akram],
        )
        .unwrap();
    let lent = |action: &str, amount: &str| WarningsInput {
        account_id: Some(w.akram),
        amount: Some(amount.into()),
        ..card(action)
    };
    for action in ["payment", "advance"] {
        let found = warnings(&w.env.ctx, &lent(action, "2,500")).unwrap();
        let over = found
            .iter()
            .find(|e| e.code == ErrorCode::ErrCreditLimitExceeded)
            .unwrap_or_else(|| panic!("{action}: {found:?}"));
        assert_eq!(number(over, "limit_paisa"), 500_000);
        assert_eq!(number(over, "would_owe_paisa"), 538_000); // 2,880 + 2,500
        // Up to the limit: 2,880 + 2,120 = 5,000 is not above it.
        let found = warnings(&w.env.ctx, &lent(action, "2,120")).unwrap();
        assert!(
            !codes(&found).contains(&ErrorCode::ErrCreditLimitExceeded),
            "{action}"
        );
    }
    // A seller has no credit limit rule; a buyer with no limit never warns.
    let found = warnings(
        &w.env.ctx,
        &WarningsInput {
            account_id: Some(w.rahim),
            amount: Some("50,000".into()),
            ..card("payment")
        },
    )
    .unwrap();
    assert!(!codes(&found).contains(&ErrorCode::ErrCreditLimitExceeded));
    let found = warnings(
        &w.env.ctx,
        &WarningsInput {
            account_id: Some(w.arshad),
            amount: Some("50,000".into()),
            ..card("payment")
        },
    )
    .unwrap();
    assert!(!codes(&found).contains(&ErrorCode::ErrCreditLimitExceeded));
}

#[test]
fn a_new_account_with_a_like_name_lists_the_look_alikes() {
    let w = full_day();
    let account = |ur: &str, en: &str, phone: &str| WarningsInput {
        name_ur: Some(ur.into()),
        name_en: Some(en.into()),
        phone: Some(phone.into()),
        ..card("account")
    };
    let found = warnings(&w.env.ctx, &account("اکرم ٹول ٹیکس", "Akram Toll Tax", "")).unwrap();
    assert!(!found.is_empty());
    assert!(found.len() <= 3);
    assert!(found.iter().all(|e| e.code == ErrorCode::ErrSimilarName));
    let first = &found[0];
    assert_eq!(first.field, "name_ur");
    assert_eq!(number(first, "account_id"), w.akram);
    assert_eq!(text(first, "code"), "0020");
    assert_eq!(number(first, "is_duplicate"), 1);
    // A name that is nothing like an account, and nothing typed yet, give none.
    assert!(
        warnings(&w.env.ctx, &account("زبیر", "Zubair", ""))
            .unwrap()
            .is_empty()
    );
    assert!(warnings(&w.env.ctx, &card("account")).unwrap().is_empty());
}

#[test]
fn an_action_the_service_does_not_know_is_refused() {
    let w = full_day();
    for action in ["", "bikri", "cancel", "Receipt"] {
        let error = warnings(&w.env.ctx, &card(action)).unwrap_err();
        assert!(error.has_code(ErrorCode::ErrFormatInvalid), "{action}");
    }
}

#[test]
fn the_window_is_twelve_months_back_to_the_same_day_and_includes_it() {
    let (w, head) = history_world();
    // 09-10-2026 is one day outside the window of today 10-10-2027, 10-10-2026 is its first day.
    for (date, amount) in [
        ((2026, 10, 9), "9,000"),
        ((2026, 10, 10), "3,000"),
        ((2027, 9, 5), "3,000"),
        ((2027, 10, 5), "3,000"),
    ] {
        set_today(&w.env, date.0, date.1, date.2);
        save_expense(
            &w,
            head,
            amount,
            &format!("{:02}-{:02}-{}", date.2, date.1, date.0),
        );
    }
    set_today(&w.env, 2027, 10, 10);
    let found = warnings(&w.env.ctx, &expense_card(head, "30,000")).unwrap();
    assert_eq!(codes(&found), vec![ErrorCode::ErrAmountFarAboveUsual]);
    // Three entries inside; the 9,000 of the day before the window is not the largest.
    assert_eq!(number(&found[0], "count"), 3);
    assert_eq!(number(&found[0], "usual_paisa"), 300_000);
}

#[test]
fn an_edit_never_counts_itself() {
    // Electricity 3,000 three times. Editing the third to 30,000: only two other entries exist, so
    // nothing is usual yet and nothing warns; a new card for 30,000 still warns.
    let (w, head) = electricity_world();
    let last: i64 = common::raw(&w.dir)
        .query_row(
            "SELECT id FROM vouchers WHERE type = 'shop_expense' ORDER BY id DESC LIMIT 1",
            [],
            |r| r.get(0),
        )
        .unwrap();
    let mut edit = expense_card(head, "30,000");
    edit.exclude_voucher_id = Some(last);
    assert!(warnings(&w.env.ctx, &edit).unwrap().is_empty());
    assert_eq!(
        codes(&warnings(&w.env.ctx, &expense_card(head, "30,000")).unwrap()),
        vec![ErrorCode::ErrAmountFarAboveUsual]
    );
    // The same for "already saved today": the worked day's وصولی 1 is not its own duplicate.
    let w = full_day();
    let receipt: i64 = common::raw(&w.dir)
        .query_row(
            "SELECT id FROM vouchers WHERE type = 'receipt' ORDER BY id LIMIT 1",
            [],
            |r| r.get(0),
        )
        .unwrap();
    let mut edit = receipt_card(w.akram, "10,000");
    edit.exclude_voucher_id = Some(receipt);
    assert!(!codes(&warnings(&w.env.ctx, &edit).unwrap()).contains(&ErrorCode::ErrSameEntryToday));
}

fn save_advance(w: &support::World, account: i64, amount: &str) {
    vouchers::save_advance(
        &w.env.ctx,
        &w.owner,
        &AdvanceInput {
            take_off_balance: false,
            confirm_cash_below_zero: false,
            date: "10-10-2026".into(),
            seller_account_id: account,
            amount: amount.into(),
            removed: Default::default(),
            expected_goods: String::new(),
            narration: String::new(),
            reason: Some("نقد ادھار".into()),
        },
    )
    .unwrap();
}

#[test]
fn a_buyers_advance_is_found_as_the_payment_it_is_saved_as() {
    // PRD FR-15.11 (v1.51): a پیشگی to a buyer is saved as a payment. Asking for the same پیشگی
    // again shows the warning, whether the card says advance or payment.
    let w = full_day();
    save_advance(&w, w.akram, "3,000");
    let again = |action: &str, account: i64, amount: &str| {
        let input = WarningsInput {
            account_id: Some(account),
            amount: Some(amount.into()),
            ..card(action)
        };
        codes(&warnings(&w.env.ctx, &input).unwrap()).contains(&ErrorCode::ErrSameEntryToday)
    };
    assert!(again("advance", w.akram, "3,000"));
    assert!(again("payment", w.akram, "3,000"));
    assert!(!again("advance", w.akram, "3,100"));
    // A seller's پیشگی stays an advance: it is not a payment to him.
    save_advance(&w, w.rahim, "2,000");
    assert!(again("advance", w.rahim, "2,000"));
    assert!(!again("payment", w.rahim, "2,000"));
}

/// Money lent three times today, then a card far above it (X5) and one the same as a saved one (X6):
/// the new types of the cash book read their own history by their own voucher type.
#[test]
fn x5_and_x6_also_read_the_types_of_the_rest_of_the_cash_book() {
    let w = full_day();
    let person = lent::person_create(
        &w.env.ctx,
        &w.owner,
        &LentPersonCreateInput {
            name_ur: "اسلم".into(),
            name_en: "Aslam".into(),
            phone: None,
            staff_id: None,
            confirmed_rules_words: vec!["اسلم".into(), "Aslam".into()],
        },
    )
    .unwrap()
    .account
    .id;
    for amount in ["1000", "1100", "1200"] {
        vouchers::save_money_lent(
            &w.env.ctx,
            &w.owner,
            &MoneyLentInput {
                date: "10-10-2026".into(),
                person_account_id: Some(person),
                amount: amount.into(),
                reason: "gharelu zarurat".into(),
                return_by: None,
                narration: None,
                confirm_cash_below_zero: false,
            },
        )
        .unwrap();
    }
    let lent_card = |amount: &str| WarningsInput {
        action: "money_lent".into(),
        account_id: Some(person),
        amount: Some(amount.into()),
        ..WarningsInput::default()
    };
    // 12,000 is ten times the largest of the three (1,200).
    let found = warnings(&w.env.ctx, &lent_card("12,000")).unwrap();
    assert_eq!(
        codes(&found),
        vec![ErrorCode::ErrAmountFarAboveUsual],
        "{found:?}"
    );
    assert_eq!(number(&found[0], "usual_paisa"), 120_000);
    assert_eq!(number(&found[0], "count"), 3);
    // 1,100 was saved today: the same loan again is a warning of the saved one.
    let found = warnings(&w.env.ctx, &lent_card("1,100")).unwrap();
    assert_eq!(
        codes(&found),
        vec![ErrorCode::ErrSameEntryToday],
        "{found:?}"
    );
    // The returns are another type: they do not see the loans.
    let back = WarningsInput {
        action: "money_lent_return".into(),
        account_id: Some(person),
        amount: Some("12,000".into()),
        ..WarningsInput::default()
    };
    assert!(warnings(&w.env.ctx, &back).unwrap().is_empty());
    // The other new types are known (no refusal) and have no history here.
    for action in [
        "payable_khata_payment",
        "khata_out",
        "khata_in",
        "commission_rule",
    ] {
        assert!(warnings(&w.env.ctx, &card(action)).is_ok(), "{action}");
    }
}

/// X15 (PRD FR-11.5): a commission rule card warns when an active rule with the same scope meets its
/// dates. It never blocks, and a card that is not a whole rule yet gets nothing.
#[test]
fn x15_a_rule_card_warns_of_the_active_rules_that_meet_its_dates() {
    let w = full_day();
    let rule = |side: &str, charge: &str, party: Option<i64>, from: &str| WarningsInput {
        action: "commission_rule".into(),
        side: Some(side.into()),
        charge: Some(charge.into()),
        account_id: party,
        from_date: Some(from.into()),
        ..WarningsInput::default()
    };
    // The global default of the buyer's commission covers every date: the new rule meets it.
    let found = warnings(&w.env.ctx, &rule("buyer", "commission", None, "2026-10-10")).unwrap();
    assert_eq!(codes(&found), vec![ErrorCode::ErrRuleOverlap], "{found:?}");
    assert_eq!(found[0].field, "from_date");
    assert!(number(&found[0], "count") >= 1);
    assert!(number(&found[0], "rule_id") > 0);
    assert_eq!(text(&found[0], "from_date").len(), 10);
    // A rule for one buyer has no rule of its own to meet.
    let found = warnings(
        &w.env.ctx,
        &rule("buyer", "commission", Some(w.akram), "2026-10-10"),
    )
    .unwrap();
    assert!(found.is_empty(), "{found:?}");
    // Not a whole rule yet (no side, a word that is no side, a date that does not read): nothing.
    for incomplete in [
        WarningsInput {
            action: "commission_rule".into(),
            ..WarningsInput::default()
        },
        rule("", "commission", None, "2026-10-10"),
        rule("neither", "commission", None, "2026-10-10"),
        rule("buyer", "commission", None, "not a date"),
    ] {
        assert!(warnings(&w.env.ctx, &incomplete).unwrap().is_empty());
    }
}
