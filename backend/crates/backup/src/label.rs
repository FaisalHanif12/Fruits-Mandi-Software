//! The label of a copy (PRD FR-20.3 v1.62, plan 104): which shop day it is, which install and
//! restore made it and how far its books go, with the chain hashes of its newest rows. A copy
//! replaces another only when its books hold those rows of the other with the same hashes, so it
//! holds everything the other holds ([`may_replace`], plan 104 rule 1 and Section 15).

use chrono::{DateTime, Duration, NaiveDate, Utc};
use serde::{Deserialize, Serialize};

use crate::model::Manifest;

/// Pakistan time is UTC+5 (Code Standards G9), whatever zone the computer is set to.
const PAKISTAN_MINUTES: i64 = 5 * 60;

/// The shop day of a moment: its date in Pakistan time, where a moment before the opening time
/// belongs to the previous day (PRD FR-20.3 v1.62). Example: with opening 05:00, 20:08 UTC on
/// 28-11 is 01:08 on 29-11 in Pakistan, so the shop day is 28-11.
#[must_use]
pub fn shop_day_of(at: DateTime<Utc>, opening_minutes: u32) -> NaiveDate {
    (at + Duration::minutes(PAKISTAN_MINUTES - i64::from(opening_minutes))).date_naive()
}

/// The newest journal entry and audit row of a copy's books.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HighWater {
    /// The newest journal entry, 0 when none.
    pub journal_id: i64,
    /// The newest audit row, 0 when none.
    pub audit_id: i64,
    /// When that audit row was written (UTC).
    pub at: Option<String>,
    /// The chain hash of that journal entry; it commits to every entry before it.
    #[serde(default)]
    pub journal_hash: Option<String>,
    /// The chain hash of that audit row.
    #[serde(default)]
    pub audit_hash: Option<String>,
}

/// What a copy's `.json` says about its books. It holds no money and no name (NFR-BAK-6).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CopyLabel {
    /// The shop day of the newest data change inside the copy, `YYYY-MM-DD`.
    pub shop_day: String,
    /// Which shop it belongs to (plan 105 Section 4.1). Kept next to the backups, not in the
    /// data; a restore takes it over.
    pub install_id: String,
    /// Which computer made it. Empty on a label from before plan 105, where `install_id` said
    /// that too.
    #[serde(default)]
    pub computer_id: String,
    /// How many restores the books have been through.
    pub restore_generation: i64,
    /// How far the books go.
    pub high_water: HighWater,
    /// The newest audit row that changed the books.
    pub data_mark: i64,
    /// When that change was made (UTC).
    pub data_at: Option<String>,
    /// The shop day of the latest saved time of any change inside the copy.
    #[serde(default)]
    pub latest_change_day: Option<String>,
}

/// How far the books of a copy go: the restore generation, then the newest audit row, then the
/// newest journal entry.
pub type Reach = (i64, i64, i64);

impl CopyLabel {
    /// How far the books of the copy go, to order copies: the restore generation, then the newest
    /// audit row, then the newest journal entry. It does not depend on the clock.
    #[must_use]
    pub fn reach(&self) -> Reach {
        (
            self.restore_generation,
            self.high_water.audit_id,
            self.high_water.journal_id,
        )
    }
}

impl CopyLabel {
    /// The computer that made the copy.
    #[must_use]
    pub fn computer(&self) -> &str {
        if self.computer_id.is_empty() {
            &self.install_id
        } else {
            &self.computer_id
        }
    }

    /// True when the copy holds a change saved after its own day (the clock showed a later time).
    fn holds_a_later_change(&self) -> bool {
        self.latest_change_day
            .as_deref()
            .is_some_and(|day| day > self.shop_day.as_str())
    }
}

/// True when the copy `new` may replace the copy `old` of the same shop day: `new_holds` says
/// that the books of `new` contain `old`'s newest journal entry and audit row with the same chain
/// hashes, so they hold everything `old` holds (plan 104 Section 15). A newer restore alone never
/// replaces. A copy from a newer restore is never replaced by one from an older restore. A copy
/// with no change saved after its day is never replaced by one that holds such a change (plan 104
/// Section 15.3): it is the day's own record. A copy of one shop never replaces a copy of another
/// (plan 105 Section 4.2). A label from before plan 104 is replaced by a copy made later.
/// Anything else keeps both.
#[must_use]
pub fn may_replace(old: &Manifest, new: &Manifest, new_holds: &dyn Fn(&CopyLabel) -> bool) -> bool {
    match (&old.label, &new.label) {
        (None, _) => new.created_at >= old.created_at,
        (Some(_), None) => false,
        (Some(o), Some(n)) => {
            o.install_id == n.install_id
                && o.restore_generation <= n.restore_generation
                && o.high_water.journal_id <= n.high_water.journal_id
                && o.high_water.audit_id <= n.high_water.audit_id
                && (o.holds_a_later_change() || !n.holds_a_later_change())
                && new_holds(o)
        }
    }
}

#[cfg(test)]
mod tests {
    use chrono::TimeZone;

    use super::*;
    use crate::model::{BackupKind, MANIFEST_FORMAT};

    fn at(day: u32, hour: u32, minute: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 11, day, hour, minute, 0)
            .unwrap()
    }

    fn day(d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 11, d).unwrap()
    }

    #[test]
    fn a_moment_before_the_opening_belongs_to_the_day_before() {
        // 20:30 UTC is 01:30 the next morning in Pakistan: still the shop day of the evening.
        assert_eq!(shop_day_of(at(28, 20, 30), 5 * 60), day(28));
        // 20:08 UTC on 28-11 is 01:08 on 29-11 (plan 104's copy): shop day 28-11.
        assert_eq!(shop_day_of(at(28, 20, 8), 5 * 60), day(28));
        // 00:00 UTC is 05:00 in Pakistan: the new day opens.
        assert_eq!(shop_day_of(at(29, 0, 0), 5 * 60), day(29));
        assert_eq!(shop_day_of(at(28, 23, 59), 5 * 60), day(28));
        // An opening of midnight gives the Pakistan date.
        assert_eq!(shop_day_of(at(28, 20, 30), 0), day(29));
    }

    fn manifest(created: &str, label: Option<(i64, i64, i64)>) -> Manifest {
        Manifest {
            format: MANIFEST_FORMAT,
            kind: BackupKind::Cloud,
            created_at: created.to_owned(),
            app_version: "test".into(),
            schema_version: 1,
            encrypted: true,
            file: "mandi-x.mbk".into(),
            size_bytes: 1,
            file_blake3: "ab".into(),
            integrity_ok: true,
            inner: None,
            label: label.map(|(generation, journal, audit)| CopyLabel {
                shop_day: "2026-11-28".into(),
                install_id: "a".into(),
                computer_id: "a".into(),
                restore_generation: generation,
                high_water: HighWater {
                    journal_id: journal,
                    audit_id: audit,
                    at: None,
                    journal_hash: None,
                    audit_hash: None,
                },
                data_mark: audit,
                data_at: None,
                latest_change_day: None,
            }),
        }
    }

    #[test]
    fn a_copy_replaces_only_what_its_books_hold() {
        let holds_all = |_: &CopyLabel| true;
        let holds_none = |_: &CopyLabel| false;
        let old = manifest("2026-11-28T16:00:00Z", Some((0, 10, 20)));
        let later = manifest("2026-11-28T17:00:00Z", Some((0, 11, 21)));
        assert!(may_replace(&old, &later, &holds_all));
        // Further on by its numbers, but the books do not hold the old rows: another lineage.
        assert!(!may_replace(&old, &later, &holds_none));
        // A newer restore alone is not enough.
        let restored = manifest("2026-11-28T17:00:00Z", Some((1, 1, 1)));
        assert!(!may_replace(&old, &restored, &holds_all));
        // A copy from a newer restore is never replaced by one from before it.
        let newer = manifest("2026-11-28T16:00:00Z", Some((1, 10, 20)));
        assert!(!may_replace(&newer, &later, &holds_all));
        // Books that go less far never replace, whatever the clock says.
        let behind = manifest("2026-11-29T17:00:00Z", Some((0, 9, 25)));
        assert!(!may_replace(&old, &behind, &holds_all));
        // A change saved after the day: the copy without it is the day's own record.
        let mut ahead = later.clone();
        ahead.label.as_mut().unwrap().latest_change_day = Some("2027-10-10".into());
        assert!(!may_replace(&old, &ahead, &holds_all));
        let mut old_ahead = old.clone();
        old_ahead.label.as_mut().unwrap().latest_change_day = Some("2027-10-10".into());
        assert!(may_replace(&old_ahead, &ahead, &holds_all));
        // Another shop's copy is never replaced, whatever the books hold.
        let mut other_shop = later.clone();
        other_shop.label.as_mut().unwrap().install_id = "b".into();
        assert!(!may_replace(&old, &other_shop, &holds_all));
        // A label from before plan 104 goes to a later copy only.
        let unlabelled = manifest("2026-11-28T16:00:00Z", None);
        assert!(may_replace(&unlabelled, &later, &holds_none));
        assert!(!may_replace(
            &manifest("2026-11-28T18:00:00Z", None),
            &later,
            &holds_all
        ));
        assert!(!may_replace(&old, &unlabelled, &holds_all));
    }
}
