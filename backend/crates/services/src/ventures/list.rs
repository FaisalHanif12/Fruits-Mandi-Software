//! Gardens and market trips on one list (plan 111 I2 and I8, PRD FR-9.1, 12.10, 12.11, FR-19.11):
//! each one's profit or loss and the commission on its goods, newest first, one page at a time, with
//! the count, the totals and the month headings over the whole filter.
//!
//! Read only. No figure is worked out here: a garden's come from `gardens::results_of` and a trip's
//! from `trips::results_of`, the same functions as their own screens (Code Standards B5, G6). This
//! only adds them up, with checked maths (Code Standards B31, money agent Section 9). The result is
//! signed, so a loss lowers a total.
//!
//! Example (PRD E2E-40 and E2E-41 in one book): the garden شاہ پور باغ made a profit of 11,400 and
//! the trip a profit of 5,280. The gardens' total is 11,400, the trips' 5,280, both together 16,680.

use mandi_db::ventures::{self as repo, ListedVenture};
use mandi_domain::core::codes::{CodeType, number_code};
use mandi_domain::core::error::{ErrorCode, ErrorValue, FieldError};
use mandi_domain::core::money::Paisa;
use mandi_domain::core::text;
use mandi_domain::core::ventures::{
    VentureKind, VentureKindFilter, VentureListRow, VentureStatus, VentureStatusFilter,
    VenturesList, VenturesListInput, VenturesListTotals,
};

use super::VentureFigures;
use crate::context::Context;
use crate::day;
use crate::error::{ServiceError, money_error};
use crate::page::{self, MonthAcc};
use crate::{gardens, trips};

/// Rows on a page when the screen sends 0 (plan 111 I2).
const DEFAULT_ROWS: u32 = 30;
/// The most rows one page may ask for.
const MAX_ROWS: u32 = 100;

fn data(message: &str) -> ServiceError {
    ServiceError::Data(message.to_owned())
}

/// The page size: 30 when the screen sends 0, `ERR_OUT_OF_RANGE` on `limit` above 100.
fn page_size(limit: u32) -> Result<u32, FieldError> {
    match limit {
        0 => Ok(DEFAULT_ROWS),
        n if n <= MAX_ROWS => Ok(n),
        _ => Err(FieldError::new(ErrorCode::ErrOutOfRange, "limit")
            .with("max", ErrorValue::Number(i64::from(MAX_ROWS)))),
    }
}

/// The typed text as the search keys read it (PRD FR-7.40, NFR-URD-18): the Urdu key joins
/// look-alike letters, the English key ignores capitals.
struct Search {
    typed: String,
    ur: String,
    en: String,
}

impl Search {
    /// `None` when nothing is typed.
    fn of(input: Option<&String>) -> Option<Search> {
        let typed = input.map(|t| t.trim()).filter(|t| !t.is_empty())?;
        Some(Search {
            typed: typed.to_owned(),
            ur: text::search_ur(typed),
            en: text::search_en(typed),
        })
    }

    /// True when the text is in the code, the name in either script or the market.
    fn matches(&self, venture: &ListedVenture, code: &str) -> bool {
        // An empty key (a text of only marks) would be found in everything, so it finds nothing.
        let found = |haystack: &str, key: &str| !key.is_empty() && haystack.contains(key);
        code.contains(&self.typed)
            || found(&venture.search_ur, &self.ur)
            || found(&venture.search_en, &self.en)
            || venture.market.as_deref().is_some_and(|market| {
                found(&text::search_ur(market), &self.ur)
                    || found(&text::search_en(market), &self.en)
            })
    }
}

/// One venture of the filter before its figures are read.
struct Found {
    rec: ListedVenture,
    kind: VentureKind,
    code: String,
}

fn found_of(rec: ListedVenture) -> Result<Found, ServiceError> {
    let kind =
        VentureKind::parse(&rec.kind).ok_or_else(|| data("a venture is not a garden or a trip"))?;
    let code_type = match kind {
        VentureKind::Garden => CodeType::Garden,
        VentureKind::Trip => CodeType::Trip,
    };
    let code = number_code(code_type, rec.number);
    Ok(Found { rec, kind, code })
}

fn add(sum: Paisa, value: Paisa) -> Result<Paisa, ServiceError> {
    sum.checked_add(value).map_err(money_error)
}

/// One page of gardens and market trips with the count, the totals and the months over the whole
/// filter (PRD FR-19.11). Newest day first, then the newest made. Read only.
///
/// Example: 31 ventures with `limit` 0 give 2 pages: page 1 holds 30 rows and page 2 holds 1, and
/// both carry the same `total_rows` 31 and the same totals.
///
/// # Errors
/// The date codes on `from` and `to`; `ERR_OUT_OF_RANGE` on `limit`; `ERR_OVERFLOW`;
/// `ServiceError::Db` or `ServiceError::Data`.
pub fn list(ctx: &Context, input: &VenturesListInput) -> Result<VenturesList, ServiceError> {
    let (_, today) = day::window(ctx)?;
    let (from, to) = page::date_range(input.from.as_ref(), input.to.as_ref(), today)?;
    // The screen sends its own page size, so it is checked on its own.
    let limit = page_size(input.limit)?;
    let kind = match input.kind {
        VentureKindFilter::All => None,
        VentureKindFilter::Garden => Some(VentureKind::Garden.as_str()),
        VentureKindFilter::Trip => Some(VentureKind::Trip.as_str()),
    };
    let status = match input.status {
        VentureStatusFilter::All => None,
        VentureStatusFilter::Open => Some(VentureStatus::Open.as_str()),
        VentureStatusFilter::Closed => Some(VentureStatus::Closed.as_str()),
    };
    let search = Search::of(input.text.as_ref());
    let number = input.page.max(1);

    ctx.db.read(|conn| {
        // The gardens and trips of a firm are few (one or two a month), so the whole filter is read
        // and the page is cut after: the totals need every one of them (Code Standards B31).
        let mut all = Vec::new();
        for rec in repo::combined(conn, kind, status, from.as_deref(), to.as_deref())? {
            let found = found_of(rec)?;
            if search
                .as_ref()
                .is_none_or(|s| s.matches(&found.rec, &found.code))
            {
                all.push(found);
            }
        }
        let ids_of = |wanted: VentureKind| -> Vec<i64> {
            all.iter()
                .filter(|f| f.kind == wanted)
                .map(|f| f.rec.id)
                .collect()
        };
        let mut figures = gardens::results_of(conn, &ids_of(VentureKind::Garden))?;
        figures.extend(trips::results_of(conn, &ids_of(VentureKind::Trip))?);

        let mut totals = VenturesListTotals {
            gardens_result_paisa: Paisa::ZERO,
            trips_result_paisa: Paisa::ZERO,
            all_result_paisa: Paisa::ZERO,
            commission_paisa: Paisa::ZERO,
        };
        let mut months = MonthAcc::new(2);
        let mut rows = Vec::new();
        let skip = u64::from(number.saturating_sub(1)).saturating_mul(u64::from(limit));
        let end = skip.saturating_add(u64::from(limit));
        for (position, found) in (0_u64..).zip(&all) {
            let VentureFigures { result, commission } = figures
                .get(&found.rec.id)
                .copied()
                .ok_or_else(|| data("a venture has no figures"))?;
            match found.kind {
                VentureKind::Garden => {
                    totals.gardens_result_paisa = add(totals.gardens_result_paisa, result)?;
                }
                VentureKind::Trip => {
                    totals.trips_result_paisa = add(totals.trips_result_paisa, result)?;
                }
            }
            totals.all_result_paisa = add(totals.all_result_paisa, result)?;
            totals.commission_paisa = add(totals.commission_paisa, commission)?;
            months.add(
                &found.rec.entry_date,
                &[result.as_paisa(), commission.as_paisa()],
            )?;
            if position >= skip && position < end {
                rows.push(VentureListRow {
                    kind: found.kind,
                    id: found.rec.id,
                    code: found.code.clone(),
                    name_ur: found.rec.name_ur.clone(),
                    name_en: found.rec.name_en.clone(),
                    market: found.rec.market.clone(),
                    entry_date: found.rec.entry_date.clone(),
                    status: VentureStatus::parse(&found.rec.status)
                        .ok_or_else(|| data("a venture is not open or closed"))?,
                    result_paisa: result,
                    commission_paisa: commission,
                });
            }
        }
        let total_rows =
            u32::try_from(all.len()).map_err(|_| data("the number of ventures does not fit"))?;
        Ok(VenturesList {
            rows,
            total_rows,
            page_count: total_rows.div_ceil(limit),
            page: number,
            totals,
            months: months.finish(&[("result_paisa", true), ("commission_paisa", true)], true),
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_is_30_rows_and_at_most_100() {
        assert_eq!(page_size(0).unwrap(), 30);
        assert_eq!(page_size(1).unwrap(), 1);
        assert_eq!(page_size(100).unwrap(), 100);
        let wrong = page_size(101).unwrap_err();
        assert_eq!(wrong.code, ErrorCode::ErrOutOfRange);
        assert_eq!(wrong.field.as_deref(), Some("limit"));
    }
}
