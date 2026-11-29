//! The Day group of the settings (plan 22 early, PRD Section 21, FR-20.3, FR-21.1): the closing
//! time shared with the backup settings, and the auto day close switch that is only stored.
#![cfg(test)]

#[path = "../../services/tests/common/mod.rs"]
mod common;
mod harness;
#[allow(dead_code)]
#[path = "../../services/tests/bikri_preview/support.rs"]
mod support;

use harness::*;
use mandi_backup::day_settings::{DaySettings, load, save};
use mandi_backup::error::BackupCode;
use mandi_backup::settings;

fn count_audit(rig: &Rig, entity: &str) -> i64 {
    raw(rig)
        .query_row(
            "SELECT COUNT(*) FROM audit_log WHERE entity = ?1",
            [entity],
            |r| r.get(0),
        )
        .unwrap()
}

#[test]
fn the_day_group_starts_at_nine_pm_with_auto_close_off() {
    let rig = small_world();
    let day = rig.w.env.ctx.db().read(load).unwrap();
    assert_eq!(
        day,
        DaySettings {
            opening_time: "05:00".to_owned(),
            closing_time: "21:00".into(),
            auto_day_close: false
        }
    );
}

#[test]
fn the_closing_time_is_the_backup_closing_time_and_a_change_is_audited_once() {
    let rig = small_world();
    let db = rig.w.env.ctx.db();
    let user = Some(rig.w.owner.user_id);
    let saved = save(
        db,
        user,
        &DaySettings {
            opening_time: "05:00".to_owned(),
            closing_time: "22:30".into(),
            auto_day_close: true,
        },
    )
    .unwrap();
    assert_eq!(saved.closing_time, "22:30");
    // One source: the backup settings hold the same time, and nothing else of them changed.
    let backup = db.read(settings::load).unwrap();
    assert_eq!(backup.closing_time, "22:30");
    assert_eq!(backup.cloud_prefix, "mandi");
    assert_eq!(db.read(load).unwrap().closing_time, "22:30");
    assert!(db.read(load).unwrap().auto_day_close);
    // The time went to the backup row's audit entry, the switch to its own.
    assert_eq!(count_audit(&rig, "backup_settings"), 1);
    assert_eq!(count_audit(&rig, "day_settings"), 1);
    let (old, new): (String, String) = raw(&rig)
        .query_row(
            "SELECT old_json, new_json FROM audit_log WHERE entity = 'day_settings'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(old, r#"{"auto_day_close":false}"#);
    assert_eq!(new, r#"{"auto_day_close":true}"#);
    // The same values again write nothing.
    save(
        db,
        user,
        &DaySettings {
            opening_time: "05:00".to_owned(),
            closing_time: "22:30".into(),
            auto_day_close: true,
        },
    )
    .unwrap();
    assert_eq!(count_audit(&rig, "backup_settings"), 1);
    assert_eq!(count_audit(&rig, "day_settings"), 1);
    // Only the switch: one more day_settings row, no backup row.
    save(
        db,
        user,
        &DaySettings {
            opening_time: "05:00".to_owned(),
            closing_time: "22:30".into(),
            auto_day_close: false,
        },
    )
    .unwrap();
    assert_eq!(count_audit(&rig, "backup_settings"), 1);
    assert_eq!(count_audit(&rig, "day_settings"), 2);
    // The audit chain is whole.
    mandi_services::db::audit::verify_audit_chain(&raw(&rig), &common::audit_key()).unwrap();
}

#[test]
fn a_bad_closing_time_is_refused_with_its_bounds_and_nothing_is_written() {
    let rig = small_world();
    let db = rig.w.env.ctx.db();
    for bad in ["25:00", "9:00", "", "12:60", "ab:cd"] {
        let error = save(
            db,
            None,
            &DaySettings {
                opening_time: "05:00".to_owned(),
                closing_time: bad.into(),
                auto_day_close: true,
            },
        )
        .unwrap_err();
        let items = error.all();
        assert_eq!(items.len(), 1, "{bad}");
        assert_eq!(items[0].code, BackupCode::ErrOutOfRange);
        assert_eq!(items[0].field.as_deref(), Some("closing_time"));
        assert!(items[0].values.contains_key("min") && items[0].values.contains_key("max"));
    }
    let day = db.read(load).unwrap();
    assert_eq!(day.closing_time, "21:00");
    assert!(!day.auto_day_close, "a refused save changes nothing");
    assert_eq!(count_audit(&rig, "day_settings"), 0);
}

/// Plan 102 (PRD FR-21.5): the opening time is stored and audited, and must be before the closing
/// time, from the Day group and from the backup screen alike.
#[test]
fn the_opening_time_stays_before_the_closing_time_on_both_screens() {
    let rig = small_world();
    let db = rig.w.env.ctx.db();
    let user = Some(rig.w.owner.user_id);
    let day = |opening: &str, closing: &str| DaySettings {
        opening_time: opening.to_owned(),
        closing_time: closing.to_owned(),
        auto_day_close: false,
    };
    for (opening, closing) in [("21:00", "21:00"), ("22:00", "21:00")] {
        let error = save(db, user, &day(opening, closing)).unwrap_err();
        let items = error.all();
        assert_eq!(items[0].code, BackupCode::ErrOutOfRange);
        assert_eq!(items[0].field.as_deref(), Some("opening_time"));
        let text = |key: &str| format!("{:?}", items[0].values.get(key));
        assert!(text("max").contains("20:59"), "{:?}", items[0].values);
    }
    let error = save(db, user, &day("5:00", "21:00")).unwrap_err();
    assert_eq!(error.all()[0].field.as_deref(), Some("opening_time"));
    assert_eq!(count_audit(&rig, "day_settings"), 0);

    save(db, user, &day("06:00", "21:00")).unwrap();
    assert_eq!(db.read(load).unwrap().opening_time, "06:00");
    assert_eq!(count_audit(&rig, "day_settings"), 1);

    // The backup screen cannot set the closing time at or before the opening time.
    let mut backup = db.read(settings::load).unwrap();
    backup.closing_time = "06:00".into();
    let error = settings::save(db, user, &backup).unwrap_err();
    let items = error.all();
    assert_eq!(items[0].field.as_deref(), Some("closing_time"));
    assert!(format!("{:?}", items[0].values.get("min")).contains("06:01"));
    assert_eq!(db.read(load).unwrap().closing_time, "21:00");
}
