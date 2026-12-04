//! What the partner code asks of a report or an analytics view (PRD FR-17.11, NFR-SEC-14, plan 44).
//!
//! The app asks before it runs, prints or exports a report or a view. The answer says whether the
//! request is refused while the partner section is locked (`ERR_PARTNER_LOCKED`), or runs with the
//! partner parts left out, or needs nothing. Run, print and Excel export all go through the same
//! two functions, so a request cannot get round the lock by the way it is asked.
//!
//! | Report or view | While locked |
//! |---|---|
//! | R30, R31, view F, view K | refused |
//! | R33, R36, R37, views G, I, J with a partner picked | refused |
//! | R33 by partner, R36 by partner | refused |
//! | R37 without a partner | runs with the fruit for the shop's guests only (rows and totals) |
//! | R34 | runs, the partner shares and capital are left out; money taken and returned stays |
//! | views I and J | run, the columns of each partner are left out |
//! | R29, view M | open: their only partner part is ذاتی خرچہ and its واپسی |
//!
//! A partner's own kharch (ذاتی خرچہ and its واپسی) is not behind the code (PRD FR-17.11
//! v1.61, plans 100 and 108). Example: R29 for October shows the shop expenses by head and
//! الف's 2,000 taken while locked, also with الف picked.

use crate::analytics::{AnalyticsFilters, AnalyticsView};
use crate::reports::{GardenView, ReportFilters, ReportId, TripView};

/// What a request needs from the partner code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartnerNeed {
    /// Nothing: it shows no partner figure.
    None,
    /// It runs with the partner parts left out while the section is locked.
    HideParts,
    /// It is refused while the section is locked.
    Refuse,
}

/// What a report request needs.
#[must_use]
pub fn report_need(id: ReportId, filters: &ReportFilters) -> PartnerNeed {
    let partner_picked = filters.partner_id.is_some();
    match id {
        ReportId::R30 | ReportId::R31 => PartnerNeed::Refuse,
        ReportId::R34 => PartnerNeed::HideParts,
        ReportId::R33 if partner_picked || filters.trip_view == Some(TripView::Partner) => {
            PartnerNeed::Refuse
        }
        ReportId::R36 if partner_picked || filters.garden_view == Some(GardenView::Partner) => {
            PartnerNeed::Refuse
        }
        ReportId::R37 if partner_picked => PartnerNeed::Refuse,
        // The register of everyone lists each entry's partner and his amount: while locked it runs
        // with the guests' fruit only (its rows and its totals), no partner's.
        ReportId::R37 if filters.guests_only != Some(true) => PartnerNeed::HideParts,
        _ => PartnerNeed::None,
    }
}

/// What an analytics request needs.
#[must_use]
pub fn analytics_need(view: AnalyticsView, filters: &AnalyticsFilters) -> PartnerNeed {
    match view {
        AnalyticsView::F | AnalyticsView::K => PartnerNeed::Refuse,
        // View M, both parts: each partner's own kharch (ذاتی خرچہ) is not behind the code
        // (PRD FR-17.11 v1.61, plan 100 E).
        AnalyticsView::M => PartnerNeed::None,
        _ if filters.partner_id.is_some() => PartnerNeed::Refuse,
        AnalyticsView::I | AnalyticsView::J => PartnerNeed::HideParts,
        _ => PartnerNeed::None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analytics::AnalyticsExpensePart;

    #[test]
    fn the_partner_reports_and_views_are_refused_and_the_mixed_ones_hide_their_parts() {
        let plain = ReportFilters::default();
        assert_eq!(report_need(ReportId::R30, &plain), PartnerNeed::Refuse);
        assert_eq!(report_need(ReportId::R31, &plain), PartnerNeed::Refuse);
        assert_eq!(report_need(ReportId::R34, &plain), PartnerNeed::HideParts);
        assert_eq!(report_need(ReportId::R37, &plain), PartnerNeed::HideParts);
        let guests = ReportFilters {
            guests_only: Some(true),
            ..ReportFilters::default()
        };
        assert_eq!(report_need(ReportId::R37, &guests), PartnerNeed::None);
        assert_eq!(report_need(ReportId::R33, &plain), PartnerNeed::None);
        assert_eq!(report_need(ReportId::R2, &plain), PartnerNeed::None);
        let by_partner = ReportFilters {
            partner_id: Some(1),
            ..ReportFilters::default()
        };
        for id in [ReportId::R33, ReportId::R36, ReportId::R37] {
            assert_eq!(report_need(id, &by_partner), PartnerNeed::Refuse, "{id:?}");
        }
        let trips = ReportFilters {
            trip_view: Some(TripView::Partner),
            ..ReportFilters::default()
        };
        assert_eq!(report_need(ReportId::R33, &trips), PartnerNeed::Refuse);
        let gardens = ReportFilters {
            garden_view: Some(GardenView::Partner),
            ..ReportFilters::default()
        };
        assert_eq!(report_need(ReportId::R36, &gardens), PartnerNeed::Refuse);

        let filters = AnalyticsFilters::default();
        assert_eq!(
            analytics_need(AnalyticsView::F, &filters),
            PartnerNeed::Refuse
        );
        assert_eq!(
            analytics_need(AnalyticsView::K, &filters),
            PartnerNeed::Refuse
        );
        assert_eq!(
            analytics_need(AnalyticsView::I, &filters),
            PartnerNeed::HideParts
        );
        assert_eq!(
            analytics_need(AnalyticsView::J, &filters),
            PartnerNeed::HideParts
        );
        assert_eq!(
            analytics_need(AnalyticsView::A, &filters),
            PartnerNeed::None
        );
        let picked = AnalyticsFilters {
            partner_id: Some(1),
            ..AnalyticsFilters::default()
        };
        assert_eq!(
            analytics_need(AnalyticsView::G, &picked),
            PartnerNeed::Refuse
        );
    }

    #[test]
    fn r29_needs_no_partner_code_with_or_without_a_partner_picked() {
        // PRD FR-17.11 v1.61, plan 108: R29's only partner part is each partner's own kharch.
        for partner_id in [None, Some(1)] {
            let filters = ReportFilters {
                partner_id,
                ..ReportFilters::default()
            };
            assert_eq!(report_need(ReportId::R29, &filters), PartnerNeed::None);
        }
    }

    #[test]
    fn view_m_needs_no_partner_code_even_for_the_partner_part_or_one_partner() {
        // PRD FR-17.11 v1.61: a partner's own kharch is open.
        for part in [
            None,
            Some(AnalyticsExpensePart::Shop),
            Some(AnalyticsExpensePart::Partner),
        ] {
            for partner_id in [None, Some(1)] {
                let filters = AnalyticsFilters {
                    expense_part: part,
                    partner_id,
                    ..AnalyticsFilters::default()
                };
                assert_eq!(
                    analytics_need(AnalyticsView::M, &filters),
                    PartnerNeed::None
                );
            }
        }
    }
}
