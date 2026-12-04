//! Plan 111 point I7 (PRD FR-17.10, FR-17.12, FR-12.33): a trip that closes with the sale of its
//! last goods is said once in a partner's statement. When one sale line of that day carries exactly
//! the figures of the closing note, the note is left out and that line is marked `closed = "yes"`.
//! With two or more sales that day the note stays: it is the trip total. No amount and no running
//! total moves.
//!
//! The figures are those of E2E-34, E2E-34b and E2E-41, which are unchanged.

use mandi_reports::reports::{ArgValue, Cell, ReportFilters, ReportId, statement_page};
use mandi_services::core::error::ErrorValue;
use mandi_services::core::statement::{
    PartnerStatement, PartnersStatementDayInput, PartnersStatementInput,
    PartnersStatementMonthInput, StatementDetail, StatementLine,
};
use mandi_services::core::trips::{OtherSaleInput, TripEntryCancelInput};

use super::*;

fn statement_of(w: &support::World, partner_id: i64) -> PartnerStatement {
    partners::statement(
        &w.env.ctx,
        &PartnersStatementInput {
            group_by_month: false,
            sort: None,
            partner_id,
            from: None,
            to: None,
            offset: 0,
            limit: 0,
        },
    )
    .unwrap()
}

/// The `closed` word of a trip sale line.
fn closed_word(line: &StatementLine) -> &str {
    match line.values.get("closed") {
        Some(ErrorValue::Text(word)) => word,
        other => panic!("a trip sale line has no closed word: {other:?}"),
    }
}

/// The `closed` words of the trip sale lines, in the order of the statement.
fn closed_words(st: &PartnerStatement) -> Vec<&str> {
    st.lines
        .iter()
        .filter(|l| l.detail == StatementDetail::TripCredit)
        .map(closed_word)
        .collect()
}

fn notes_closed(st: &PartnerStatement) -> usize {
    st.lines
        .iter()
        .filter(|l| l.detail == StatementDetail::TripClosed)
        .count()
}

/// The figures of a line in rupees (paisa values divided by 100).
fn rupees(line: &StatementLine, name: &str) -> i64 {
    match line.values.get(name) {
        Some(ErrorValue::Number(n)) => *n / 100,
        other => panic!("{name}: {other:?}"),
    }
}

/// E2E-41: الف 50% from the shop, ب 50% from his pocket. 80 پیٹی at 1,200 and 4,000 for the truck,
/// all sold by one own lot at 1,400 on 10-10-26. The trip closes with that sale.
fn trip_of_e2e_41(w: &support::World) -> BikriSaved {
    let item = orange(w);
    let [a, b, c] = w.partners;
    let trip = new_trip(w, vec![shop(a, "50"), pocket(b, "50"), shop(c, "0")]);
    let purchase = buy(w, trip, item, "80", "1,200", "");
    trips::cost_save(
        &w.env.ctx,
        &w.owner,
        &TripCostInput {
            trip_id: Some(trip),
            date: "10-10-2026".into(),
            amount: "4,000".into(),
            reason: "truck".into(),
            parts: Vec::new(),
            confirm_cash_below_zero: false,
        },
    )
    .unwrap();
    let draft = support::draft(vec![support::with_sales(
        own_lot(w, "own-1", purchase, "80"),
        vec![support::sale("s-1", w.arshad, "80", "1,400")],
    )]);
    save_ok(w, &draft, false)
}

#[test]
fn a_trip_closed_by_its_only_sale_shows_one_line_marked_closed() {
    let w = worked_day();
    trip_of_e2e_41(&w);
    let [a, b, _] = w.partners;
    for (partner, index, part) in [(a, 0, 2_640), (b, 1, 2_640)] {
        let st = statement_of(&w, partner);
        assert_eq!(notes_closed(&st), 0, "the closing note says nothing new");
        assert_eq!(closed_words(&st), vec!["yes"]);
        let sale = st
            .lines
            .iter()
            .find(|l| l.detail == StatementDetail::TripCredit)
            .unwrap();
        assert_eq!(sale.amount_paisa.map(|p| p.rupees()), Some(52_640));
        assert_eq!(
            (
                rupees(sale, "sales_paisa"),
                rupees(sale, "cost_paisa"),
                rupees(sale, "result_paisa"),
                rupees(sale, "part_paisa"),
            ),
            (105_280, 100_000, 5_280, part)
        );
        // The running total still ends at his total (E2E-41: 2,272 and 52,364).
        assert_eq!(st.closing_total_paisa.rupees(), partner_total(&w, index));
        assert_eq!(
            st.lines.last().map(|l| l.running_paisa),
            Some(st.closing_total_paisa)
        );
        assert_eq!(usize::try_from(st.total_count).unwrap(), st.lines.len());
    }
    // الف: -6,000 advance, -48,000 and -2,000 from the shop, +5,632 commission, +52,640 sale.
    let st = statement_of(&w, a);
    let amounts: Vec<Option<i64>> = st
        .lines
        .iter()
        .map(|l| l.amount_paisa.map(|p| p.rupees()))
        .collect();
    assert_eq!(
        amounts,
        vec![
            Some(-6_000),
            Some(-48_000),
            Some(-2_000),
            Some(5_632),
            Some(52_640)
        ]
    );
    assert_eq!(st.closing_total_paisa.rupees(), 2_272);

    // The day card shows the same lines, and the month page has no note on that day.
    let day = partners::statement_day(
        &w.env.ctx,
        &PartnersStatementDayInput {
            partner_id: a,
            date: "2026-10-10".into(),
        },
    )
    .unwrap();
    assert!(
        day.lines
            .iter()
            .all(|l| l.detail != StatementDetail::TripClosed)
    );
    let marked: Vec<&str> = day
        .lines
        .iter()
        .filter(|l| l.detail == StatementDetail::TripCredit)
        .map(closed_word)
        .collect();
    assert_eq!(marked, vec!["yes"]);
    assert_eq!(day.after_total_paisa.rupees(), 2_272);
    let month = partners::statement_month(
        &w.env.ctx,
        &PartnersStatementMonthInput {
            partner_id: a,
            month: Some("2026-10".into()),
        },
    )
    .unwrap();
    assert_eq!(month.days.len(), 1);
    assert!(!month.days[0].has_notes);
    // Day net: -48,000 - 2,000 + 5,632 + 52,640 = 8,272; opening of October -6,000.
    assert_eq!(month.days[0].columns.net_paisa.rupees(), 8_272);
    assert_eq!(month.closing_total_paisa.rupees(), 2_272);

    // R31 (screen, print and Excel) gets the same line, with the word the message selects on.
    let request = mandi_reports::reports::statement_request(
        w.env.ctx.db(),
        &ReportFilters {
            partner_id: Some(a),
            ..ReportFilters::default()
        },
    )
    .unwrap();
    let page = statement_page(&request, &st, 0, 0).unwrap();
    assert_eq!(page.id, ReportId::R31);
    let words: Vec<(String, String)> = page
        .rows
        .iter()
        .filter_map(|row| match row.cells.get(2) {
            Some(Cell::Message { id, args }) => args.iter().find_map(|arg| match &arg.value {
                ArgValue::Text { text } if arg.name == "closed" => Some((id.clone(), text.clone())),
                _ => None,
            }),
            _ => None,
        })
        .collect();
    assert_eq!(
        words,
        vec![(
            "partners-statement-detail-trip-credit".to_owned(),
            "yes".to_owned()
        )]
    );
}

#[test]
fn a_trip_closed_later_by_a_write_off_keeps_its_note() {
    // E2E-34 then E2E-34b: 15 sold on 10-10-26, the last 5 written off on 11-10-26.
    let w = worked_day();
    let s = sale_34(&w);
    let a = w.partners[0];
    set_today(&w.env, 2026, 10, 11);
    write_off(&w, s.purchase, "5");
    let st = statement_of(&w, a);
    assert_eq!(notes_closed(&st), 1);
    assert_eq!(closed_words(&st), vec!["no"]);
    assert_eq!(st.closing_total_paisa.rupees(), -6_296);
}

#[test]
fn a_trip_sold_and_written_off_on_one_day_keeps_its_note() {
    // The sale carries cost 7,800; the trip's cost is 10,400. The figures differ, so both stay.
    let w = worked_day();
    let s = sale_34(&w);
    let a = w.partners[0];
    write_off(&w, s.purchase, "5");
    let st = statement_of(&w, a);
    assert_eq!(notes_closed(&st), 1);
    assert_eq!(closed_words(&st), vec!["no"]);
    assert_eq!(st.closing_total_paisa.rupees(), -6_296);
}

/// A trip of 40 / 30 / 30 whose 20 نگ (cost 10,400) are all set aside for another shop.
fn trip_for_another_shop(w: &support::World) -> (i64, i64) {
    let item = orange(w);
    let trip = trip_of_three(w);
    let mut input = purchase_input(w, trip, item, "20", "500", "400");
    input.other_qty = Some("20".into());
    // A world that has already spent its cash goes below 0 here: the Owner confirms (FR-6.7).
    input.confirm_cash_below_zero = true;
    let purchase = purchases::save(&w.env.ctx, &w.owner, &input).unwrap().id;
    (trip, purchase)
}

fn other_sale(w: &support::World, trip: i64, purchase: i64, date: &str, qty: &str, money: &str) {
    trips::other_sale_save(
        &w.env.ctx,
        &w.owner,
        &OtherSaleInput {
            trip_id: Some(trip),
            date: date.into(),
            shop: None,
            purchase_id: Some(purchase),
            qty: qty.into(),
            amount: money.into(),
            note: None,
        },
    )
    .unwrap();
}

#[test]
fn two_sales_of_one_day_keep_the_note_as_the_trip_total() {
    // 15 for 9,000 and 5 for 2,000: money 11,000, cost 10,400, result 600, الف 240.
    let w = worked_day();
    let (trip, purchase) = trip_for_another_shop(&w);
    other_sale(&w, trip, purchase, "10-10-2026", "15", "9,000");
    other_sale(&w, trip, purchase, "10-10-2026", "5", "2,000");
    let a = w.partners[0];
    let st = statement_of(&w, a);
    assert_eq!(notes_closed(&st), 1);
    assert_eq!(closed_words(&st), vec!["no", "no"]);
    // -6,000 - 4,160 + 3,600 + 800 = -5,760.
    assert_eq!(st.closing_total_paisa.rupees(), -5_760);
}

#[test]
fn a_trip_sold_over_two_days_keeps_its_note() {
    let w = worked_day();
    let (trip, purchase) = trip_for_another_shop(&w);
    other_sale(&w, trip, purchase, "10-10-2026", "15", "9,000");
    set_today(&w.env, 2026, 10, 11);
    other_sale(&w, trip, purchase, "11-10-2026", "5", "2,000");
    let st = statement_of(&w, w.partners[0]);
    assert_eq!(notes_closed(&st), 1);
    assert_eq!(closed_words(&st), vec!["no", "no"]);
    assert_eq!(st.closing_total_paisa.rupees(), -5_760);
}

#[test]
fn an_edit_of_the_closing_sale_marks_the_new_line_only() {
    let w = worked_day();
    let saved = trip_of_e2e_41(&w);
    let opened = open(&w, saved.bikri_id, saved.entry_id);
    let mut draft = opened.draft.clone();
    draft.lots[0].sales[0].seller_rate = "1,500".into();
    draft.lots[0].sales[0].buyer_rate = None;
    edit(&w, &opened, draft);
    let a = w.partners[0];
    let st = statement_of(&w, a);
    assert_eq!(notes_closed(&st), 0);
    // The old sale, its reversal and the new sale: only the new one closed the trip.
    assert_eq!(closed_words(&st), vec!["no", "no", "yes"]);
    assert_eq!(st.closing_total_paisa.rupees(), partner_total(&w, 0));
}

#[test]
fn a_cancelled_closing_sale_leaves_no_mark_and_no_note() {
    let w = worked_day();
    let saved = trip_of_e2e_41(&w);
    cancel_bikri(&w, saved.bikri_id);
    let st = statement_of(&w, w.partners[0]);
    assert_eq!(notes_closed(&st), 0);
    assert_eq!(closed_words(&st), vec!["no", "no"]);
    assert_eq!(st.closing_total_paisa.rupees(), partner_total(&w, 0));
}

#[test]
fn a_page_cut_after_the_folded_day_counts_the_lines_left() {
    let w = worked_day();
    trip_of_e2e_41(&w);
    let page = partners::statement(
        &w.env.ctx,
        &PartnersStatementInput {
            group_by_month: false,
            sort: None,
            partner_id: w.partners[0],
            from: None,
            to: None,
            offset: 4,
            limit: 2,
        },
    )
    .unwrap();
    // Five lines, not six: the note is gone, and the last page holds the closing sale alone.
    assert_eq!(page.total_count, 5);
    assert_eq!(closed_words(&page), vec!["yes"]);
    assert_eq!(page.closing_total_paisa.rupees(), 2_272);
}

#[test]
fn a_rupee_of_rounding_between_his_part_and_his_net_keeps_the_note() {
    // 40 / 30 / 30. A purchase of 5,005 and a truck of 5,005 are split each on its own: his money in
    // is 4,006 / 3,002 / 3,002. One sale of 11,000 carries the cost 10,010, split once as
    // 4,004 / 3,003 / 3,003. His part of the result (396 / 297 / 297) is not his net
    // (394 / 298 / 298), so each keeps both lines.
    let w = worked_day();
    let item = orange(&w);
    let trip = trip_of_three(&w);
    let mut input = purchase_input(&w, trip, item, "1", "5,005", "");
    input.other_qty = Some("1".into());
    let purchase = purchases::save(&w.env.ctx, &w.owner, &input).unwrap().id;
    trips::cost_save(
        &w.env.ctx,
        &w.owner,
        &TripCostInput {
            trip_id: Some(trip),
            date: "10-10-2026".into(),
            amount: "5,005".into(),
            reason: "truck".into(),
            parts: Vec::new(),
            confirm_cash_below_zero: false,
        },
    )
    .unwrap();
    other_sale(&w, trip, purchase, "10-10-2026", "1", "11,000");
    for (index, part, net) in [(0, 396, 394), (1, 297, 298), (2, 297, 298)] {
        let st = statement_of(&w, w.partners[index]);
        assert_eq!(notes_closed(&st), 1, "partner {index}");
        assert_eq!(closed_words(&st), vec!["no"]);
        let sale = st
            .lines
            .iter()
            .find(|l| l.detail == StatementDetail::TripCredit)
            .unwrap();
        let note = st
            .lines
            .iter()
            .find(|l| l.detail == StatementDetail::TripClosed)
            .unwrap();
        assert_eq!(rupees(sale, "part_paisa"), part);
        assert_eq!(rupees(note, "net_paisa"), net);
    }
}

#[test]
fn two_own_lots_of_one_bikri_keep_the_note_as_the_trip_total() {
    // Lot 1: 20 at cost 10,400 sold at 600. Lot 2: 10 at cost 6,000 sold at 700.
    let w = worked_day();
    let item = orange(&w);
    let trip = trip_of_three(&w);
    let first = buy(&w, trip, item, "20", "500", "400");
    let second = buy(&w, trip, item, "10", "600", "");
    let draft = support::draft(vec![
        support::with_sales(
            own_lot(&w, "own-1", first, "20"),
            vec![support::sale("s-1", w.akram, "20", "600")],
        ),
        support::with_sales(
            own_lot(&w, "own-2", second, "10"),
            vec![support::sale("s-2", w.arshad, "10", "700")],
        ),
    ]);
    save_ok(&w, &draft, false);
    let st = statement_of(&w, w.partners[0]);
    assert_eq!(notes_closed(&st), 1);
    assert_eq!(closed_words(&st), vec!["no", "no"]);
    assert_eq!(st.closing_total_paisa.rupees(), partner_total(&w, 0));
}

#[test]
fn a_cancelled_sale_in_another_shop_on_the_closing_day_nets_out() {
    let w = worked_day();
    let (trip, purchase) = trip_for_another_shop(&w);
    let wrong = trips::other_sale_save(
        &w.env.ctx,
        &w.owner,
        &OtherSaleInput {
            trip_id: Some(trip),
            date: "10-10-2026".into(),
            shop: None,
            purchase_id: Some(purchase),
            qty: "15".into(),
            amount: "900".into(),
            note: None,
        },
    )
    .unwrap();
    trips::other_sale_cancel(
        &w.env.ctx,
        &w.owner,
        &TripEntryCancelInput {
            id: wrong.id,
            version: wrong.version,
            reason: "غلط اندراج".into(),
            confirm_cash_below_zero: false,
        },
    )
    .unwrap();
    other_sale(&w, trip, purchase, "10-10-2026", "20", "11,000");
    let st = statement_of(&w, w.partners[0]);
    assert_eq!(notes_closed(&st), 0);
    assert_eq!(closed_words(&st).last(), Some(&"yes"));
    assert_eq!(closed_words(&st).iter().filter(|w| **w == "yes").count(), 1);
    assert_eq!(st.closing_total_paisa.rupees(), -5_760);
}

/// The grouped read behind the closing notes gives the figures of the one-trip reads it replaced,
/// over a trip with a pocket partner and a truck, a trip sold in another shop with a cancelled sale,
/// and an edited own lot.
#[test]
fn the_grouped_partner_money_of_the_notes_equals_the_one_trip_reads() {
    let w = worked_day();
    let saved = trip_of_e2e_41(&w);
    let opened = open(&w, saved.bikri_id, saved.entry_id);
    let mut draft = opened.draft.clone();
    draft.lots[0].sales[0].seller_rate = "1,500".into();
    draft.lots[0].sales[0].buyer_rate = None;
    edit(&w, &opened, draft);
    let (trip, purchase) = trip_for_another_shop(&w);
    other_sale(&w, trip, purchase, "10-10-2026", "15", "9,000");
    other_sale(&w, trip, purchase, "10-10-2026", "5", "2,000");
    let conn = raw(&w.dir);
    let ids: Vec<i64> = conn
        .prepare("SELECT id FROM ventures WHERE kind = 'trip' ORDER BY id")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    assert_eq!(ids.len(), 2);
    for partner in w.partners {
        let grouped = mandi_db::statement::partner_trip_money(&conn, partner, &ids).unwrap();
        for id in &ids {
            let one = mandi_db::ventures::partner_money(&conn, *id)
                .unwrap()
                .get(&partner)
                .copied()
                .unwrap_or_default();
            let lots = mandi_db::ventures::lot_credits_by_partner(&conn, *id)
                .unwrap()
                .get(&partner)
                .copied()
                .unwrap_or(0);
            let many = grouped.get(id).copied().unwrap_or_default();
            assert_eq!(
                (
                    many.in_shop_paisa,
                    many.in_pocket_paisa,
                    many.back_other_paisa,
                    many.back_lots_paisa
                ),
                (
                    one.in_shop_paisa,
                    one.in_pocket_paisa,
                    one.back_other_paisa,
                    lots
                ),
                "partner {partner}, trip {id}"
            );
        }
    }
}
