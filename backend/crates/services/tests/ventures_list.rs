//! Gardens and market trips on one list (plan 111 I2 and I8, PRD FR-9.1, 12.10, 12.11, FR-19.11):
//! the rows equal what each garden's and trip's own screen shows, the filters, the 30-row pages and
//! the totals over the whole filter.
//!
//! The figures are the worked ones of PRD E2E-34 (a trip: result 660 on the 15 sold, commission
//! 1,200) and E2E-40 (the garden شاہ پور باغ: profit 11,400 after closing, commission 8,000). A
//! second garden that has only paid 7,000 is a loss of 7,000 so far.
#![cfg(test)]

mod common;
mod reports_world;
#[allow(dead_code)]
#[path = "bikri_preview/support.rs"]
mod support;

use common::set_today;
use mandi_services::core::error::ErrorCode;
use mandi_services::core::gardens::{GardenGetInput, GardenInput};
use mandi_services::core::trips::{TripGetInput, TripInput};
use mandi_services::core::ventures::{
    MoneySource, VentureKind, VentureKindFilter, VentureListRow, VenturePartnerInput,
    VentureStatus, VentureStatusFilter, VenturesList, VenturesListInput,
};
use mandi_services::{ServiceError, gardens, trips, ventures};
use reports_world::*;
use support::{World, world_with};

fn list(w: &World, input: &VenturesListInput) -> VenturesList {
    ventures::list(&w.env.ctx, input).unwrap()
}

fn all(w: &World) -> VenturesList {
    list(w, &VenturesListInput::default())
}

fn paisa(rupees: i64) -> i64 {
    rupees * 100
}

/// `(gardens, trips, both, commission)` of the totals, in rupees.
fn totals(page: &VenturesList) -> (i64, i64, i64, i64) {
    let t = &page.totals;
    (
        t.gardens_result_paisa.rupees(),
        t.trips_result_paisa.rupees(),
        t.all_result_paisa.rupees(),
        t.commission_paisa.rupees(),
    )
}

/// Every row says what its own screen says.
fn assert_rows_match_their_screens(w: &World, rows: &[VentureListRow]) {
    for row in rows {
        match row.kind {
            VentureKind::Garden => {
                let screen = gardens::get(
                    &w.env.ctx,
                    &GardenGetInput {
                        id: row.id,
                        history_offset: 0,
                        history_limit: 0,
                    },
                )
                .unwrap()
                .row;
                assert_eq!(row.code, screen.code);
                assert_eq!(row.name_ur, screen.name_ur);
                assert_eq!(row.name_en, screen.name_en);
                assert_eq!(row.market, None);
                assert_eq!(row.entry_date, screen.entry_date);
                assert_eq!(row.status, screen.status);
                assert_eq!(row.result_paisa, screen.balance_paisa, "{}", row.code);
                assert_eq!(
                    row.commission_paisa, screen.commission_paisa,
                    "{}",
                    row.code
                );
            }
            VentureKind::Trip => {
                let screen = trips::get(
                    &w.env.ctx,
                    &TripGetInput {
                        id: row.id,
                        entries_offset: 0,
                        entries_limit: 0,
                    },
                )
                .unwrap()
                .row;
                assert_eq!(row.code, screen.code);
                assert_eq!(row.name_ur, screen.name_ur);
                assert_eq!(row.name_en, screen.name_en);
                assert_eq!(row.market, screen.market);
                assert_eq!(row.entry_date, screen.entry_date);
                assert_eq!(row.status, screen.status);
                assert_eq!(row.result_paisa, screen.result_paisa, "{}", row.code);
                assert_eq!(
                    row.commission_paisa, screen.commission_paisa,
                    "{}",
                    row.code
                );
            }
        }
    }
}

/// The trip of E2E-34 (made 10-10-26, still open), the garden of E2E-40 (made 10-10-26, closed on
/// 13-10-26) and a second garden made on 13-10-26 with 7,000 paid and nothing sold.
fn mixed_world() -> (World, i64, i64, i64) {
    let (w, trip, _, _) = trip_34_world();
    let first = garden_made(&w);
    set_today(&w.env, 2026, 10, 11);
    garden_pay(&w, first.id, false, "11-10-2026", "20,000", "installment");
    garden_pay(&w, first.id, true, "11-10-2026", "5,000", "labour");
    set_today(&w.env, 2026, 10, 12);
    garden_lot_sale(&w, first.account.id, "12-10-2026", "100", w.arshad, "600");
    garden_other_sale(&w, first.id, "12-10-2026", "20", "10,000");
    set_today(&w.env, 2026, 10, 13);
    garden_close(&w, first.id, "13-10-2026");
    let second = gardens::create(&w.env.ctx, &w.owner, &new_garden(&w, "13-10-2026", "7,000"))
        .unwrap()
        .row;
    (w, trip, first.id, second.id)
}

/// A new garden of الف and ب (50 / 50, from the shop) with `paid_now`, empty for none.
fn new_garden(w: &World, date: &str, paid_now: &str) -> GardenInput {
    let [a, b, _] = w.partners;
    let shop = |partner_id: i64| VenturePartnerInput {
        partner_id,
        share: "50".into(),
        source: MoneySource::Shop,
    };
    GardenInput {
        name_ur: "نیا باغ".into(),
        name_en: "Naya Garden".into(),
        confirmed_rules_words: vec!["نیا".into(), "باغ".into(), "Naya".into(), "Garden".into()],
        date: date.into(),
        item_id: None,
        item_ids: Vec::new(),
        rent: "900,000".into(),
        season_end: None,
        note: None,
        partners: vec![shop(a), shop(b)],
        paid_now: Some(paid_now.into()).filter(|p: &String| !p.is_empty()),
        paid_now_reason: None,
        parts: Vec::new(),
        confirm_cash_below_zero: true,
    }
}

#[test]
fn gardens_and_trips_are_listed_together_with_the_figures_of_their_screens() {
    let (w, trip, first, second) = mixed_world();
    let page = all(&w);
    // Newest day first, then the newest made.
    let ids: Vec<(VentureKind, i64)> = page.rows.iter().map(|r| (r.kind, r.id)).collect();
    assert_eq!(
        ids,
        vec![
            (VentureKind::Garden, second),
            (VentureKind::Garden, first),
            (VentureKind::Trip, trip),
        ]
    );
    let figures: Vec<(&str, VentureStatus, i64, i64)> = page
        .rows
        .iter()
        .map(|r| {
            (
                r.code.as_str(),
                r.status,
                r.result_paisa.as_paisa(),
                r.commission_paisa.as_paisa(),
            )
        })
        .collect();
    assert_eq!(
        figures,
        vec![
            ("0081", VentureStatus::Open, paisa(-7_000), 0),
            ("0080", VentureStatus::Closed, paisa(11_400), paisa(8_000)),
            ("0070", VentureStatus::Open, paisa(660), paisa(1_200)),
        ]
    );
    assert_eq!(page.rows[2].market.as_deref(), Some("Lahore"));
    assert_eq!((page.total_rows, page.page_count, page.page), (3, 1, 1));
    // 11,400 - 7,000 = 4,400; the trip 660; together 5,060; commission 8,000 + 1,200.
    assert_eq!(totals(&page), (4_400, 660, 5_060, 9_200));
    assert_rows_match_their_screens(&w, &page.rows);

    // The month headings are over the whole filter.
    assert_eq!(page.months.len(), 1);
    assert_eq!(page.months[0].month, "2026-10");
    assert_eq!(page.months[0].count, 3);
    let month: Vec<(&str, bool, i64)> = page.months[0]
        .figures
        .iter()
        .map(|f| (f.key.as_str(), f.is_money, f.value))
        .collect();
    assert_eq!(
        month,
        vec![
            ("result_paisa", true, paisa(5_060)),
            ("commission_paisa", true, paisa(9_200)),
        ]
    );

    // The old lists and the combined list add up to the same.
    let gardens_list = gardens::list(&w.env.ctx, &Default::default()).unwrap();
    assert_eq!(
        gardens_list.totals.balance_paisa,
        page.totals.gardens_result_paisa
    );
    let trips_list = trips::list(&w.env.ctx, &Default::default()).unwrap();
    assert_eq!(
        trips_list.totals.result_paisa,
        page.totals.trips_result_paisa
    );
    assert_eq!(
        gardens_list.totals.commission_paisa.as_paisa()
            + trips_list.totals.commission_paisa.as_paisa(),
        page.totals.commission_paisa.as_paisa()
    );
}

#[test]
fn the_filters_narrow_the_rows_and_the_totals_together() {
    let (w, trip, first, second) = mixed_world();
    let ids = |input: &VenturesListInput| -> Vec<i64> {
        let page = list(&w, input);
        assert_eq!(page.total_rows as usize, page.rows.len());
        page.rows.iter().map(|r| r.id).collect()
    };
    let kind = |kind| VenturesListInput {
        kind,
        ..Default::default()
    };
    let gardens_only = list(&w, &kind(VentureKindFilter::Garden));
    assert_eq!(totals(&gardens_only), (4_400, 0, 4_400, 8_000));
    assert_eq!(ids(&kind(VentureKindFilter::Garden)), vec![second, first]);
    let trips_only = list(&w, &kind(VentureKindFilter::Trip));
    assert_eq!(totals(&trips_only), (0, 660, 660, 1_200));
    assert_eq!(ids(&kind(VentureKindFilter::Trip)), vec![trip]);

    let status = |status| VenturesListInput {
        status,
        ..Default::default()
    };
    assert_eq!(ids(&status(VentureStatusFilter::Closed)), vec![first]);
    assert_eq!(ids(&status(VentureStatusFilter::Open)), vec![second, trip]);
    assert_eq!(
        totals(&list(&w, &status(VentureStatusFilter::Open))),
        (-7_000, 660, -6_340, 1_200)
    );

    // Code, name in either script and market; capitals and look-alike letters do not matter.
    let text = |text: &str| VenturesListInput {
        text: Some(text.to_owned()),
        ..Default::default()
    };
    assert_eq!(ids(&text("0080")), vec![first]);
    assert_eq!(ids(&text("007")), vec![trip]);
    assert_eq!(ids(&text("  shahpur ")), vec![first]);
    assert_eq!(ids(&text("شاہ پور")), vec![first]);
    // Arabic heh typed for the Urdu one.
    assert_eq!(ids(&text("شاه")), vec![first]);
    assert_eq!(ids(&text("LAHORE")), vec![trip]);
    assert_eq!(ids(&text("باغ")), vec![second, first]);
    assert_eq!(ids(&text("nobody")), Vec::<i64>::new());
    assert_eq!(ids(&text("   ")), vec![second, first, trip]);
    let none = list(&w, &text("nobody"));
    assert_eq!((none.total_rows, none.page_count), (0, 0));
    assert_eq!(totals(&none), (0, 0, 0, 0));
    assert!(none.months.is_empty());

    let dates = |from: &str, to: &str| VenturesListInput {
        from: Some(from.to_owned()),
        to: Some(to.to_owned()),
        ..Default::default()
    };
    assert_eq!(ids(&dates("13-10-2026", "")), vec![second]);
    assert_eq!(ids(&dates("", "10-10-2026")), vec![first, trip]);
    assert_eq!(ids(&dates("11-10-2026", "12-10-2026")), Vec::<i64>::new());

    // The filters combine.
    let both = VenturesListInput {
        kind: VentureKindFilter::Garden,
        status: VentureStatusFilter::Open,
        text: Some("naya".into()),
        from: Some("13-10-2026".into()),
        ..Default::default()
    };
    assert_eq!(ids(&both), vec![second]);
}

fn refused(w: &World, input: &VenturesListInput) -> Vec<(ErrorCode, Option<String>)> {
    match ventures::list(&w.env.ctx, input).unwrap_err() {
        ServiceError::Rejected(items) => items.into_iter().map(|i| (i.code, i.field)).collect(),
        other => panic!("not a rejection: {other:?}"),
    }
}

#[test]
fn a_wrong_date_or_page_size_is_refused_at_its_field() {
    let w = world_with(0, true);
    let wrong_date = VenturesListInput {
        from: Some("31-02-2026".into()),
        ..Default::default()
    };
    let errors = refused(&w, &wrong_date);
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].1.as_deref(), Some("from"));
    let too_big = VenturesListInput {
        limit: 101,
        ..Default::default()
    };
    assert_eq!(
        refused(&w, &too_big),
        vec![(ErrorCode::ErrOutOfRange, Some("limit".into()))]
    );
}

#[test]
fn thirty_one_ventures_make_two_pages_with_the_totals_over_all_of_them() {
    let w = world_with(500_000, true);
    let [a, b, _] = w.partners;
    // 16 trips and 15 gardens, made in turn. Garden number n (1 to 15) has paid n x 100, so its
    // result is -n x 100: together -(1 + 2 + ... + 15) x 100 = -12,000.
    for n in 1..=16_i64 {
        let shop = |partner_id: i64| VenturePartnerInput {
            partner_id,
            share: "50".into(),
            source: MoneySource::Shop,
        };
        trips::create(
            &w.env.ctx,
            &w.owner,
            &TripInput {
                date: "10-10-2026".into(),
                market: Some(format!("Market {n}")),
                sent_person: None,
                note: None,
                partners: vec![shop(a), shop(b)],
            },
        )
        .unwrap();
        if n <= 15 {
            let paid = (n * 100).to_string();
            gardens::create(&w.env.ctx, &w.owner, &new_garden(&w, "10-10-2026", &paid)).unwrap();
        }
    }

    let first = all(&w);
    assert_eq!(first.rows.len(), 30);
    assert_eq!((first.total_rows, first.page_count, first.page), (31, 2, 1));
    assert_eq!(totals(&first), (-12_000, 0, -12_000, 0));
    let second = list(
        &w,
        &VenturesListInput {
            page: 2,
            ..Default::default()
        },
    );
    assert_eq!(second.rows.len(), 1);
    assert_eq!(
        (second.total_rows, second.page_count, second.page),
        (31, 2, 2)
    );
    assert_eq!(second.totals, first.totals);
    assert_eq!(second.months, first.months);
    assert_eq!(first.months[0].count, 31);

    // The totals are the sum over every row of every page, and every venture comes once.
    let rows: Vec<&VentureListRow> = first.rows.iter().chain(&second.rows).collect();
    let sum: i64 = rows.iter().map(|r| r.result_paisa.as_paisa()).sum();
    assert_eq!(sum, first.totals.all_result_paisa.as_paisa());
    let mut seen: Vec<(i64,)> = rows.iter().map(|r| (r.id,)).collect();
    seen.sort_unstable();
    seen.dedup();
    assert_eq!(seen.len(), 31);
    // Same day: the newest made comes first.
    assert!(rows.windows(2).all(|pair| pair[0].id > pair[1].id));
    assert_rows_match_their_screens(&w, &first.rows);
    assert_rows_match_their_screens(&w, &second.rows);

    // Another page size, page 0 as page 1, and a page past the end.
    let sized = |page: u32, limit: u32| {
        list(
            &w,
            &VenturesListInput {
                page,
                limit,
                ..Default::default()
            },
        )
    };
    assert_eq!((sized(1, 10).rows.len(), sized(1, 10).page_count), (10, 4));
    assert_eq!(sized(4, 10).rows.len(), 1);
    assert_eq!(sized(0, 0).rows, first.rows);
    assert!(sized(3, 0).rows.is_empty());
    assert_eq!(sized(3, 0).totals, first.totals);
    assert_eq!(sized(1, 100).rows.len(), 31);

    // The old lists give the same 30-row pages (I8): offset and limit, count and whole totals.
    let page = gardens::list(
        &w.env.ctx,
        &mandi_services::core::gardens::GardensListInput {
            limit: 30,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!((page.rows.len(), page.total_count), (15, 15));
    assert_eq!(page.totals.balance_paisa.rupees(), -12_000);
    let page = trips::list(
        &w.env.ctx,
        &mandi_services::core::trips::TripsListInput {
            offset: 10,
            limit: 10,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!((page.rows.len(), page.total_count), (6, 16));
}
