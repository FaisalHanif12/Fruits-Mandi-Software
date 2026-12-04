//! The tool `analytics`: a view A to K over a period, with the filters of the analytics screen
//! (PRD FR-7.87, FR-18, Code Standards Q3).
//!
//! It calls `mandi_reports::analytics::run`, the function of the screen. A filter the view does not
//! have is an error. With `compare` each row also carries `earlier` (the figure of the compared
//! period) and `difference` (its size and direction, so the app writes زیادہ or کم), and the result
//! has `compare` with the compared dates and the totals. A monthly series is also given as
//! `series` (the first measure, one value for each month), so the model may show it as a chart.
//!
//! The first column of a table, which names the row, is called `name`; the quantity is `nag`. Those
//! are the words of the prompt (D6-system-prompt Section 5.2); the engine's own keys are used for
//! every other column.
//!
//! Example (worked day): view A for October, rows `i40` (کیلا) and `i41` (سیب), `totals.total_comm`
//! 5,448.

use chrono::{Datelike, NaiveDate};
use mandi_reports::analytics::{
    AnalyticsChartKind, AnalyticsChartPoint, AnalyticsColumn, AnalyticsCompare,
    AnalyticsFilterKind, AnalyticsFilters, AnalyticsGoods, AnalyticsGroupBy, AnalyticsKey,
    AnalyticsPage, AnalyticsRunInput, AnalyticsSide, AnalyticsView, catalog, compare_window,
    run as engine_run,
};
use mandi_reports::reports::{Cell, Column, PartyFilter, Row};
use mandi_services::core::accounts::AccountType;
use mandi_services::core::money::Paisa;
use mandi_services::core::paging::{SortDirection, SortInput};
use serde::Deserialize;
use serde_json::Value as Json;

use super::cells::{cell_node, compare_cells, is_left_out};
use super::records::{CHUKTA_ALL, chukta_account, named, require_type};
use super::report::{DEFAULT_ROWS, MAX_ROWS, OrderWord, SortKey, reports_stop};
use super::teach::{column_words, views_with};
use super::{Draft, Env, PartnerRule, State, Stop, ToolError, date_arg, input, view_rule};
use crate::answer::{
    AnswerChart, AnswerMonth, AnswerRow, AnswerSource, AnswerTable, ChartSeries, ChartSeriesKind,
};
use crate::results::{Node, Shown, Val};
use crate::source::{AnswerRecord, SourceAnalyticsFilters, SourceParty};

/// The most rows read to sort by two keys in memory (the engine's largest page).
const SORT_PAGE: i64 = 1_000;
/// The measure of a comparison: the figure each view compares.
const COMPARED_FIGURE: &str = "total_comm";
/// The compared figure of view C (by buyer).
const COMPARED_FIGURE_BUYER: &str = "purchase_value";

/// The input of `analytics` (D6-system-prompt Section 3).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Input {
    /// `A` to `K`.
    pub view: String,
    /// A period result (`r2.from`) or `YYYY-MM-DD`.
    pub from: Option<String>,
    /// The last day.
    pub to: Option<String>,
    /// A period word instead of `from` and `to` (`this_month`, `month:9`, `last_days:10`), worked
    /// out by the app with the rules of the tool `period` (PRD FR-7.87 v1.60).
    #[serde(default)]
    pub period: Option<String>,
    /// `day`, `month` or `year`.
    pub group_by: Option<String>,
    /// An item.
    pub item: Option<String>,
    /// `fruit` or `vegetable`: all the items of the group, never with `item` (views A, B, C, D, G and H).
    #[serde(default)]
    pub item_group: Option<String>,
    /// `first`, `second` or `third`: only the sale lines of that quality (view A).
    #[serde(default)]
    pub grade: Option<String>,
    /// A seller.
    pub seller: Option<String>,
    /// A buyer.
    pub buyer: Option<String>,
    /// A city.
    pub city: Option<String>,
    /// An اڈا.
    pub adda: Option<String>,
    /// A garden.
    pub garden: Option<String>,
    /// A trip.
    pub trip: Option<String>,
    /// `all`, `consigned`, `trip` or `garden`.
    pub goods: Option<String>,
    /// A partner.
    pub partner: Option<String>,
    /// `both`, `seller` or `buyer`.
    pub side: Option<String>,
    /// `previous` or `last_year`.
    pub compare: Option<String>,
    /// Up to 2 sort keys.
    pub sort: Option<Vec<SortKey>>,
    /// How many rows.
    pub rows: Option<i64>,
    /// One expense head (a key from `find` role `expense_head`), view M only: its row alone. The app's own read of a
    /// question about one head sets it; the model's schema does not have it (plan 82, live check Y03).
    #[serde(default)]
    pub head: Option<String>,
    /// What view H ranks by (`buyer_total`, `laga` ...), when not the total commission. The app's own read of a
    /// ranking by a named measure sets it (plan 107); the model's schema does not have it.
    #[serde(default)]
    pub measure: Option<String>,
    /// One list of view H alone: `sellers` or `buyers`. The app's own ranking read sets it (plan 107), so no
    /// row of another list can be taken for the one asked; the model's schema does not have it.
    #[serde(default)]
    pub section: Option<String>,
    /// The part of view M: `partner`, a partner's own kharch, which is open without the partner
    /// code (PRD FR-17.11 v1.61). The app's own read sets it; the model's schema does not have it.
    #[serde(default)]
    pub expense_part: Option<String>,
    /// View G by day only: keep the days that had a sale, newest first, so `count` is the number of
    /// days with a sale. The app's own read of "kitne din ki bikri" sets it (plan 108); the
    /// model's schema does not have it.
    #[serde(default)]
    pub sale_days: Option<bool>,
}

fn bad(code: &str, field: &str, detail: &str) -> ToolError {
    ToolError::new(code, field, detail)
}

fn takes_or(
    takes: &[AnalyticsFilterKind],
    kind: AnalyticsFilterKind,
    field: &str,
) -> Result<(), ToolError> {
    if takes.contains(&kind) {
        Ok(())
    } else {
        Err(bad(
            "ERR_OUT_OF_RANGE",
            field,
            "this view does not have that filter; the views that do are listed",
        )
        .allowed(views_with(kind)))
    }
}

struct Built {
    filters: AnalyticsFilters,
    source: SourceAnalyticsFilters,
    compare: AnalyticsCompare,
    /// What the tool did that the model did not ask for, in words (plan 52 item 2). It is given
    /// back as `note` so the model can say so.
    notes: Vec<String>,
}

fn build_filters(
    env: &Env<'_>,
    state: &State,
    parsed: &Input,
    takes: &[AnalyticsFilterKind],
) -> Result<Built, ToolError> {
    use AnalyticsFilterKind as K;
    let mut filters = AnalyticsFilters::default();
    let mut source = SourceAnalyticsFilters::default();
    let date = |field: &str, text: &Option<String>| -> Result<Option<String>, ToolError> {
        // A period field with no date (the `from` of `up_to_now`) leaves the date open.
        Ok(text
            .as_deref()
            .map(|t| date_arg(env, state, t, field))
            .transpose()?
            .flatten())
    };
    if let Some(from) = date("from", &parsed.from)? {
        takes_or(takes, K::Period, "from")?;
        filters.from = from.clone();
        source.from = from;
    }
    if let Some(to) = date("to", &parsed.to)? {
        takes_or(takes, K::Period, "to")?;
        filters.to = to.clone();
        source.to = to;
    }
    if let Some(word) = &parsed.group_by {
        takes_or(takes, K::GroupBy, "group_by")?;
        let group = match word.as_str() {
            "day" => AnalyticsGroupBy::Day,
            "month" => AnalyticsGroupBy::Month,
            "year" => AnalyticsGroupBy::Year,
            _ => return Err(bad("ERR_OUT_OF_RANGE", "group_by", "day, month or year")),
        };
        filters.group_by = Some(group);
        source.group_by = Some(group);
    }
    let one = |field: &str,
               text: &Option<String>,
               prefix: &str|
     -> Result<Option<(i64, AnswerRecord)>, ToolError> {
        text.as_deref()
            .map(|t| named(env, state, t, field, &[prefix]))
            .transpose()
    };
    if let Some((id, record)) = one("item", &parsed.item, "i")? {
        takes_or(takes, K::Item, "item")?;
        filters.item_id = Some(id);
        source.item = Some(record);
    }
    if let Some(word) = &parsed.item_group {
        takes_or(takes, K::ItemGroup, "item_group")?;
        let group = super::report_extra::parse_group(word, filters.item_id.is_some())?;
        filters.item_group = Some(group);
        source.item_group = Some(group);
    }
    if let Some(word) = &parsed.grade {
        takes_or(takes, K::Grade, "grade")?;
        let grade = super::report_extra::parse_grade(word)?;
        filters.grade = Some(grade);
        source.grade = Some(grade);
    }
    if let Some((id, record)) = one("seller", &parsed.seller, "a")? {
        takes_or(takes, K::Seller, "seller")?;
        require_type(env, id, "seller", AccountType::Seller)?;
        filters.seller_id = Some(id);
        source.seller = Some(record);
    }
    if parsed.buyer.as_deref() == Some(CHUKTA_ALL) {
        // Every walk-in buyer together: the account چکتا کھاتہ, no person (D8 H3). The same filter the
        // analytics screen takes, so the figures are the screen's.
        takes_or(takes, K::Buyer, "buyer")?;
        let (id, record) = chukta_account(env)?;
        filters.buyer = Some(PartyFilter {
            account_id: id,
            person_key: None,
        });
        source.buyer = Some(SourceParty {
            record,
            person_key: None,
        });
    } else if let Some((id, record)) = one("buyer", &parsed.buyer, "a")? {
        takes_or(takes, K::Buyer, "buyer")?;
        require_type(env, id, "buyer", AccountType::Buyer)?;
        filters.buyer = Some(PartyFilter {
            account_id: id,
            person_key: None,
        });
        source.buyer = Some(SourceParty {
            record,
            person_key: None,
        });
    }
    if let Some((id, record)) = one("city", &parsed.city, "ct")? {
        takes_or(takes, K::City, "city")?;
        filters.city_id = Some(id);
        source.city = Some(record);
    }
    if let Some((id, record)) = one("adda", &parsed.adda, "ad")? {
        takes_or(takes, K::Adda, "adda")?;
        filters.adda_id = Some(id);
        source.adda = Some(record);
    }
    if let Some((id, record)) = one("garden", &parsed.garden, "g")? {
        takes_or(takes, K::Garden, "garden")?;
        filters.garden_id = Some(id);
        source.garden = Some(record);
    }
    if let Some((id, record)) = one("trip", &parsed.trip, "t")? {
        takes_or(takes, K::Trip, "trip")?;
        filters.trip_id = Some(id);
        source.trip = Some(record);
    }
    if let Some((id, record)) = one("partner", &parsed.partner, "s")? {
        takes_or(takes, K::Partner, "partner")?;
        filters.partner_id = Some(id);
        source.partner = Some(record);
    }
    if let Some(word) = &parsed.goods {
        let goods = match word.as_str() {
            "all" => AnalyticsGoods::All,
            "consigned" => AnalyticsGoods::Consigned,
            "trip" => AnalyticsGoods::Trip,
            "garden" => AnalyticsGoods::Garden,
            _ => {
                return Err(bad(
                    "ERR_OUT_OF_RANGE",
                    "goods",
                    "all, consigned, trip or garden",
                ));
            }
        };
        // "all" is the default every view accepts.
        if goods != AnalyticsGoods::All {
            takes_or(takes, K::Goods, "goods")?;
        }
        filters.goods = goods;
        source.goods = goods;
    }
    if let Some(word) = &parsed.side {
        let side = match word.as_str() {
            "both" => AnalyticsSide::Both,
            "seller" => AnalyticsSide::Seller,
            "buyer" => AnalyticsSide::Buyer,
            _ => return Err(bad("ERR_OUT_OF_RANGE", "side", "both, seller or buyer")),
        };
        if side != AnalyticsSide::Both {
            takes_or(takes, K::Side, "side")?;
        }
        filters.side = side;
        source.side = side;
    }
    if let Some(word) = &parsed.expense_part {
        takes_or(takes, K::ExpensePart, "expense_part")?;
        let part = serde_json::from_value(Json::String(word.clone()))
            .map_err(|_| bad("ERR_OUT_OF_RANGE", "expense_part", "shop or partner"))?;
        filters.expense_part = Some(part);
    }
    if let Some(word) = &parsed.measure {
        if parsed.view != "H" {
            return Err(bad(
                "ERR_OUT_OF_RANGE",
                "measure",
                "a measure is read in view H only",
            ));
        }
        let measure = serde_json::from_value(Json::String(word.clone()))
            .map_err(|_| bad("ERR_OUT_OF_RANGE", "measure", "a measure of view H"))?;
        filters.measure = Some(measure);
    }
    let mut compare = AnalyticsCompare::Off;
    let mut notes: Vec<String> = Vec::new();
    // A follow-up that names no period is about the period of the question before.
    if parsed.from.is_none()
        && parsed.to.is_none()
        && parsed.compare.is_none()
        && takes.contains(&K::Period)
        && let Some((from, to)) = super::scope::follow_up_span(env, state)
    {
        notes.push(super::scope::follow_up_note(&from, &to));
        filters.from = from.clone();
        source.from = from;
        filters.to = to.clone();
        source.to = to;
    }
    if let Some(word) = &parsed.compare {
        'compare: {
            compare = match word.as_str() {
                "previous" => AnalyticsCompare::Previous,
                "last_year" => AnalyticsCompare::LastYear,
                _ => return Err(bad("ERR_OUT_OF_RANGE", "compare", "previous or last_year")),
            };
            // A view that has no comparison (view G, the trend, is one): the model added `compare` to a
            // period it wanted read whole ("pichle saal se is mahine tak"). The figures it asked for do
            // not change without it, so it is left out and the model is told, instead of an error that
            // costs a whole call (plan 82, live check D14 and D32).
            if !takes.contains(&K::Compare) {
                notes.push(format!(
                    "this view has no comparison, so compare was left out; the figures are for the \
                 dates given. The views that compare are {}. {HOW_TO_COMPARE_ANYWAY}",
                    views_with(K::Compare).join(", ")
                ));
                compare = AnalyticsCompare::Off;
                break 'compare;
            }
            // A comparison with no dates at all means this month so far against the same number of
            // days before it, or this year so far against the same dates a year earlier when the
            // question is about years (plan 52 item 2). The dates used are in the note.
            if parsed.from.is_none() && parsed.to.is_none() {
                takes_or(takes, K::Period, "from")?;
                let by_year = compare == AnalyticsCompare::LastYear
                    || parsed.group_by.as_deref() == Some("year");
                if let Some((from, to)) = default_window(env, by_year) {
                    notes.push(if by_year {
                    format!(
                        "no dates were given, so this year so far ({from} to {to}) is compared \
                         with the same dates one year earlier"
                    )
                } else {
                    format!(
                        "no dates were given, so this month so far ({from} to {to}) is compared \
                         with the period just before it (its dates are in `compare`)"
                    )
                });
                    compare = if by_year {
                        AnalyticsCompare::LastYear
                    } else {
                        AnalyticsCompare::Previous
                    };
                    filters.from = from.clone();
                    filters.to = to.clone();
                    source.from = from;
                    source.to = to;
                }
            }
            // A comparison needs a closed period (PRD 18.1): the earlier period is as long as this one.
            if filters.from.is_empty() || filters.to.is_empty() {
                let missing = if filters.from.is_empty() {
                    "from"
                } else {
                    "to"
                };
                return Err(bad(
                    "ERR_REQUIRED",
                    missing,
                    "compare needs a period with both dates, such as this_year, last_month or \
                 last_n_months. Use a closed period, or leave compare out",
                ));
            }
            // An earlier period that lies wholly before the books has nothing in it: the comparison
            // is left out and the note says so, rather than showing every figure as new. One that
            // starts before the books is only partly covered, so the note says that too (money review,
            // plan 52 item 2).
            let first_day =
                super::period::books_start(env).map(|d| d.format("%Y-%m-%d").to_string());
            let window = compare_window(compare, &filters.from, &filters.to);
            match (window, first_day) {
                (Some((_, earlier_to)), Some(first)) if earlier_to < first => {
                    notes.push(format!(
                    "the books start on {first}, so there is no earlier period to compare with; \
                     the comparison was left out. {HOW_TO_COMPARE_ANYWAY}"
                ));
                    compare = AnalyticsCompare::Off;
                }
                (Some((earlier_from, earlier_to)), Some(first)) if earlier_from < first => {
                    notes.push(format!(
                        "the books start on {first}, so the earlier period ({earlier_from} to \
                     {earlier_to}) is only partly covered and is not like for like. \
                     {HOW_TO_COMPARE_ANYWAY}"
                    ));
                    filters.compare = compare;
                    source.compare = compare;
                }
                _ => {
                    filters.compare = compare;
                    source.compare = compare;
                }
            }
        }
    }
    Ok(Built {
        filters,
        source,
        compare,
        notes,
    })
}

/// This month so far, or this year so far (the first day to today), as ISO dates.
fn default_window(env: &Env<'_>, by_year: bool) -> Option<(String, String)> {
    let today = NaiveDate::parse_from_str(&env.today.to_iso(), "%Y-%m-%d").ok()?;
    let from = if by_year {
        NaiveDate::from_ymd_opt(today.year(), 1, 1)?
    } else {
        today.with_day(1)?
    };
    Some((
        from.format("%Y-%m-%d").to_string(),
        today.format("%Y-%m-%d").to_string(),
    ))
}

/// The columns of a view as the plain columns of a table (the heading and the drill are not
/// needed here).
fn plain_columns(columns: &[AnalyticsColumn]) -> Vec<Column> {
    columns
        .iter()
        .map(|c| Column {
            key: c.key.clone(),
            title_id: c.title_id.clone(),
            kind: c.kind,
        })
        .collect()
}

fn shown_key(index: usize, column: &Column) -> String {
    super::cells::shown_key(index, column, true)
}

/// The figure the engine compares in a view: the buyer's purchase value in view C, the total
/// commission in every other.
fn compared_figure(view: AnalyticsView) -> &'static str {
    if view == AnalyticsView::C {
        COMPARED_FIGURE_BUYER
    } else {
        COMPARED_FIGURE
    }
}

/// The engine's key for a key the model uses.
fn engine_key(
    view: AnalyticsView,
    columns: &[Column],
    shown: &str,
    field: &str,
) -> Result<String, ToolError> {
    // The comparison columns are read as `difference.<figure>` and `earlier.<figure>`, and only of
    // the figure the engine compares: `difference.gross` is not the commission change (money
    // review, analytics note b).
    let compared = |figure: &str| figure == compared_figure(view);
    let wanted = shown
        .strip_prefix("difference.")
        .filter(|figure| compared(figure))
        .map(|_| "change")
        .or_else(|| {
            shown
                .strip_prefix("earlier.")
                .filter(|figure| compared(figure))
                .map(|_| "compare")
        });
    if let Some(wanted) = wanted
        && columns.iter().any(|c| c.key == wanted)
    {
        return Ok(wanted.to_owned());
    }
    columns
        .iter()
        .enumerate()
        .find(|(i, c)| shown_key(*i, c) == shown && !is_left_out(c))
        .map(|(_, c)| c.key.clone())
        .ok_or_else(|| {
            bad(
                "ERR_OUT_OF_RANGE",
                field,
                "no such column in this view; use one of the listed words",
            )
            .allowed(column_words(columns, true, Some(compared_figure(view))))
        })
}

/// The key of a row: its record, else its month or day, else its place.
fn key_of(key: &Option<AnalyticsKey>, row: &Row, place: usize, used: &mut Vec<String>) -> String {
    let from_record = key.as_ref().and_then(|k| {
        k.item_id
            .map(|id| format!("i{id}"))
            .or_else(|| k.seller_id.map(|id| format!("a{id}")))
            .or_else(|| k.buyer_id.map(|id| format!("a{id}")))
            .or_else(|| k.partner_id.map(|id| format!("s{id}")))
            .or_else(|| k.guests.filter(|g| *g).map(|_| "guests".to_owned()))
    });
    let from_cells = || {
        row.cells.iter().find_map(|cell| match cell {
            Cell::Month { year, month } => Some(format!("m{year}{month:02}")),
            Cell::Party { party } => Some(format!("a{}", party.account_id)),
            Cell::Date { iso } => Some(format!("d{}", iso.replace('-', ""))),
            _ => None,
        })
    };
    let base = from_record
        .or_else(from_cells)
        .unwrap_or_else(|| format!("x{}", place.saturating_add(1)));
    let base = if row.kind == mandi_reports::reports::RowKind::Normal {
        base
    } else {
        format!("h{}", place.saturating_add(1))
    };
    let mut candidate = base.clone();
    let mut copy: usize = 1;
    while used.contains(&candidate) {
        copy = copy.saturating_add(1);
        candidate = format!("{base}_{copy}");
    }
    used.push(candidate.clone());
    candidate
}

/// The compared period as the model reads it: its dates and, when it is exactly one month, the
/// month.
fn compare_node(
    page: &AnalyticsPage,
    totals_earlier: Option<Node>,
    totals_diff: Option<Node>,
    figure: &str,
) -> Node {
    // The compared dates are the engine's own, the ones its `earlier` figures were worked out
    // for: never a second calculation of the same window (money review, plan 51 B2).
    let (Some(from), Some(to)) = (&page.filters.compare_from, &page.filters.compare_to) else {
        return Node::Null;
    };
    let parse = |text: &str| NaiveDate::parse_from_str(text, "%Y-%m-%d").ok();
    let (Some(cf), Some(ct)) = (parse(from), parse(to)) else {
        return Node::Null;
    };
    let mut fields = vec![
        (
            "from",
            Node::Val(Val::Date(cf.format("%Y-%m-%d").to_string())),
        ),
        (
            "to",
            Node::Val(Val::Date(ct.format("%Y-%m-%d").to_string())),
        ),
    ];
    let one_month = cf.day() == 1
        && ct.month() == cf.month()
        && ct.year() == cf.year()
        && ct.succ_opt().is_some_and(|next| next.day() == 1);
    if one_month {
        fields.push((
            "month",
            Node::Val(Val::Month {
                year: cf.year(),
                month: cf.month(),
            }),
        ));
    }
    if let Some(node) = totals_earlier {
        fields.push(("totals", Node::obj(vec![(figure, node)])));
    }
    if let Some(node) = totals_diff {
        fields.push(("difference", Node::obj(vec![(figure, node)])));
    }
    Node::obj(fields)
}

/// The first measure of a monthly trend chart, as a series of months.
fn series_of(page: &AnalyticsPage) -> Option<(Node, AnswerChart)> {
    let chart = page
        .charts
        .iter()
        .find(|c| c.kind == AnalyticsChartKind::Trend)?;
    let series = chart.series.first()?;
    let mut months = Vec::new();
    let mut values = Vec::new();
    let mut nodes = Vec::new();
    for point in &chart.points {
        let Cell::Month { year, month } = &point.label else {
            return None;
        };
        let value = point.values.first()?.clone();
        nodes.push(Node::obj(vec![
            ("key", Node::Str(format!("m{year}{month:02}"))),
            (
                "month",
                Node::Val(Val::Month {
                    year: i32::try_from(*year).ok()?,
                    month: u32::try_from(*month).ok()?,
                }),
            ),
        ]));
        months.push(AnswerMonth {
            year: *year,
            month: *month,
        });
        values.push(value);
    }
    if months.is_empty() {
        return None;
    }
    let measure_id = page
        .columns
        .iter()
        .find(|c| c.key == series.key)
        .map(|c| c.title_id.clone())?;
    Some((
        Node::List(nodes),
        AnswerChart {
            result_id: String::new(),
            measure_id,
            months,
            series: vec![ChartSeries {
                kind: ChartSeriesKind::Actual,
                values,
            }],
            is_estimate: false,
        },
    ))
}

/// The sort asked of the engine: one key, in the engine's own column name.
fn engine_sort(
    env: &Env<'_>,
    view: AnalyticsView,
    columns: &[Column],
    key: &SortKey,
) -> Result<SortInput, ToolError> {
    Ok(SortInput {
        column: engine_key(view, columns, &key.column, "sort.column")?,
        direction: match key.order {
            OrderWord::Asc => SortDirection::Asc,
            OrderWord::Desc => SortDirection::Desc,
        },
        language: Some(env.language),
    })
}

fn read(
    env: &Env<'_>,
    view: AnalyticsView,
    filters: &AnalyticsFilters,
    limit: i64,
    sort: Option<SortInput>,
) -> Result<AnalyticsPage, Stop> {
    read_from(env, view, filters, 0, limit, sort)
}

/// [`read`] from the row `offset`.
fn read_from(
    env: &Env<'_>,
    view: AnalyticsView,
    filters: &AnalyticsFilters,
    offset: i64,
    limit: i64,
    sort: Option<SortInput>,
) -> Result<AnalyticsPage, Stop> {
    engine_run(
        env.ctx.db(),
        &AnalyticsRunInput {
            view,
            filters: filters.clone(),
            offset,
            limit,
            sort,
        },
    )
    .map_err(reports_stop)
}

/// Sorts the rows of one page by up to two keys: the second key first, then the first, each a
/// stable sort (a difference sorts by its signed value, so "down" is below zero).
fn sort_in_memory(
    env: &Env<'_>,
    view: AnalyticsView,
    page: &AnalyticsPage,
    keys: &[SortKey],
) -> Result<Vec<mandi_reports::analytics::AnalyticsRow>, ToolError> {
    let ur = matches!(env.language, mandi_services::core::auth::Language::Ur);
    let mut spec = Vec::new();
    for key in keys {
        let real = engine_key(
            view,
            &plain_columns(&page.columns),
            &key.column,
            "sort.column",
        )?;
        let index = page
            .columns
            .iter()
            .position(|c| c.key == real)
            .ok_or_else(|| bad("ERR_OUT_OF_RANGE", "sort.column", "no such column"))?;
        // A balance column that holds both sides (a buyer who owes and a buyer who is owed) is
        // ranked by size here, which would put a credit among the biggest dues (money review).
        if super::cells::mixed_sides(page.rows.iter().filter_map(|r| r.cells.get(index))) {
            return Err(bad(
                "ERR_OUT_OF_RANGE",
                "sort.column",
                "this column holds both sides; sort on another column",
            ));
        }
        spec.push((index, key.order));
    }
    let mut rows = page.rows.clone();
    for (index, order) in spec.iter().rev() {
        rows.sort_by(|a, b| {
            let ordering = match (a.cells.get(*index), b.cells.get(*index)) {
                (Some(l), Some(r)) => compare_cells(l, r, ur),
                _ => std::cmp::Ordering::Equal,
            };
            match order {
                OrderWord::Asc => ordering,
                OrderWord::Desc => ordering.reverse(),
            }
        });
    }
    Ok(rows)
}

const REASONS_NOTE: &str = "reasons and notes are never given to you; the خرچہ screen shows them. \
                            If asked why, say you cannot see the reason, never that none was \
                            written";

const SALE_DAYS_NOTE: &str = "only the days with a sale, newest first: `count` is how many days \
                              had a sale. Answer how many with `count`, then the newest dates (up \
                              to 20)";

const BUYER_SIDE_NOTE: &str = "`gross` here is the SELLERS' amount of the goods this buyer \
                               bought. What he bought is view C `purchase_value` (or R2 `value`); \
                               read one of them and cite it";

/// The tool.
pub fn run(env: &Env<'_>, state: &State, args: &Json) -> Result<Draft, Stop> {
    let mut parsed: Input = input(args)?;
    let view: AnalyticsView = serde_json::from_value(Json::String(parsed.view.clone()))
        .map_err(|_| bad("ERR_OUT_OF_RANGE", "view", "A to K"))?;
    // View M (the shop's expenses by head, with a column for each day, month or year) is read by the app's own
    // reads before the model answers (plan 82, Y03); the model's instructions still name A to K.
    let mut entry = catalog()
        .into_iter()
        .chain(
            mandi_reports::analytics::screen_catalog()
                .into_iter()
                .filter(|e| e.id == AnalyticsView::M),
        )
        .find(|e| e.id == view)
        .ok_or_else(|| bad("ERR_OUT_OF_RANGE", "view", "A to K, M"))?;
    // Views A, B, C and E group their rows by day, month or year as the screens do (PRD FR-18.9, plan 82, D6
    // v1.14): one set of rows for each bucket, each row with its period, and the totals over the whole period.
    if matches!(
        view,
        AnalyticsView::A | AnalyticsView::B | AnalyticsView::C | AnalyticsView::E
    ) && !entry.filters.contains(&AnalyticsFilterKind::GroupBy)
    {
        entry.filters.push(AnalyticsFilterKind::GroupBy);
    }
    let rows_wanted = parsed.rows.unwrap_or(DEFAULT_ROWS);
    if !(1..=MAX_ROWS).contains(&rows_wanted) {
        return Err(bad("ERR_OUT_OF_RANGE", "rows", "1 to 100").into());
    }
    let dated = fill_dates(env, state, &mut parsed, &entry.filters)?;
    let mut keys = parsed.sort.clone().unwrap_or_default();
    // The trend by day in no asked order comes newest first (plan 108; PRD A82).
    if keys.is_empty()
        && view == AnalyticsView::G
        && parsed.group_by.as_deref() == Some("day")
        && parsed.sale_days != Some(true)
    {
        keys.push(SortKey {
            column: "period".to_owned(),
            order: OrderWord::Desc,
        });
    }
    if keys.len() > 2 {
        return Err(bad("ERR_OUT_OF_RANGE", "sort", "up to 2 keys").into());
    }
    let mut built = build_filters(env, state, &parsed, &entry.filters)?;
    // A comparison with no dates is given the days of `default_window` by `build_filters`.
    let window_filled =
        parsed.from.is_none() && parsed.to.is_none() && !built.filters.from.is_empty();
    let mut hidden_parts = false;
    let rule = view_rule(view, &built.filters);
    let partner_data = rule != PartnerRule::Free && !env.partner_locked;
    match rule {
        PartnerRule::Pause if env.partner_locked => return Err(Stop::Locked),
        PartnerRule::HideParts if env.partner_locked => {
            built.filters.hide_partners = true;
            hidden_parts = true;
        }
        _ => {}
    }
    let (page, rows) = if keys.is_empty() {
        let page = read(env, view, &built.filters, rows_wanted, None)?;
        let rows = page.rows.clone();
        (page, rows)
    } else {
        // The columns are known from a first read of up to one page of rows.
        let first = read(env, view, &built.filters, SORT_PAGE, None)?;
        // A sort word the view has no column for is left out, and the note says so (plan 52 item
        // 2). The rows then come in the view's own order, so the tool gives every row (up to 100)
        // and never a cut that looks like a top list; a longer table still needs a real column.
        let columns = plain_columns(&first.columns);
        let (known, dropped): (Vec<SortKey>, Vec<SortKey>) = keys
            .iter()
            .cloned()
            .partition(|k| engine_key(view, &columns, &k.column, "sort.column").is_ok());
        if let Some(first_dropped) = dropped.first() {
            if known.is_empty() && first.total_count > MAX_ROWS {
                return Err(
                    engine_key(view, &columns, &first_dropped.column, "sort.column")
                        .err()
                        .unwrap_or_else(|| bad("ERR_OUT_OF_RANGE", "sort.column", "no such column"))
                        .into(),
                );
            }
            let words: Vec<&str> = dropped.iter().map(|k| k.column.as_str()).collect();
            built.notes.push(format!(
                "the sort word {} is not a column of this view, so it was left out{}; the sort \
                 words of this view are {}",
                words.join(", "),
                if known.is_empty() {
                    ", every row is given in the view's own order"
                } else {
                    ""
                },
                column_words(&columns, true, Some(compared_figure(view))).join(", ")
            ));
        }
        if known.is_empty() && !dropped.is_empty() {
            let take = usize::try_from(MAX_ROWS).unwrap_or(0);
            let rows = first.rows.iter().take(take).cloned().collect();
            (first, rows)
        } else {
            let keys = known;
            let flat = first
                .rows
                .iter()
                .all(|r| r.kind == mandi_reports::reports::RowKind::Normal);
            if first.total_count <= SORT_PAGE && flat {
                let sorted = sort_in_memory(env, view, &first, &keys)?;
                let take = usize::try_from(rows_wanted).unwrap_or(0);
                let rows = sorted.into_iter().take(take).collect();
                (first, rows)
            } else if let [key] = keys.as_slice() {
                let sort = engine_sort(env, view, &plain_columns(&first.columns), key)?;
                let page = read(env, view, &built.filters, rows_wanted, Some(sort))?;
                let rows = page.rows.clone();
                (page, rows)
            } else {
                return Err(bad(
                    "ERR_OUT_OF_RANGE",
                    "sort",
                    "two sort keys need a table of at most 1,000 rows",
                )
                .into());
            }
        }
    };
    let (page, rows) = match &parsed.head {
        Some(head) => one_head(env, state, view, page, rows, head)?,
        None => (page, rows),
    };
    let (page, rows) = match &parsed.section {
        Some(section) => one_section(view, page, rows, section)?,
        None => (page, rows),
    };
    let (page, rows) = if parsed.sale_days == Some(true) {
        sale_days_only(env, view, &built.filters, page, rows_wanted)?
    } else {
        (page, rows)
    };
    // The input the guards read holds the days that were read.
    let mut stored = args.clone();
    if (dated.filled || window_filled)
        && let Some(map) = stored.as_object_mut()
    {
        let day = |d: &str| {
            if d.is_empty() {
                Json::Null
            } else {
                Json::String(d.to_owned())
            }
        };
        map.insert("from".to_owned(), day(&built.filters.from));
        map.insert("to".to_owned(), day(&built.filters.to));
    }
    built.notes.extend(dated.note);
    let mut draft = assemble(env, &stored, view, &built, &page, &rows, hidden_parts);
    draft.partner_data = partner_data;
    super::report::add_dated(&mut draft.node, dated.period, None);
    // Reasons are never sent (FR-7.83), which is not the same as none written (live gate,
    // 30-11-2026: "the reason is not recorded in the books", where a reason is required).
    if view == AnalyticsView::M {
        super::typed::add_note(&mut draft.node, REASONS_NOTE);
    }
    if parsed.sale_days == Some(true) {
        super::typed::add_note(&mut draft.node, SALE_DAYS_NOTE);
    }
    if page.total_count > i64::try_from(crate::lists::MAX_LISTED).unwrap_or(i64::MAX) {
        super::typed::add_note(&mut draft.node, crate::lists::LIST_NOTE);
    }
    if view == AnalyticsView::A && parsed.buyer.is_some() {
        super::typed::add_note(&mut draft.node, BUYER_SIDE_NOTE);
    }
    Ok(draft)
}

/// What [`fill_dates`] filled in.
struct Dated {
    /// The node of the period, so the answer can cite its dates.
    period: Option<Node>,
    /// True when the dates of the input were filled by the app.
    filled: bool,
    note: Option<String>,
}

/// Fills the dates of a view before its filters are read (PRD FR-7.87 v1.60, plan 99 A1): the
/// `period` word, and the missing end of a comparison that has one date only, which used to be
/// refused with `ERR_REQUIRED` and cost a round. A view with no dates reads all the books.
///
/// Example (today 10-10-26): `{view:"A", compare:"previous", from:"01-10-2026", to:null}` reads
/// 01-10-26 to 10-10-26 with the note "to was not given".
fn fill_dates(
    env: &Env<'_>,
    state: &State,
    parsed: &mut Input,
    takes: &[AnalyticsFilterKind],
) -> Result<Dated, ToolError> {
    let mut out = Dated {
        period: None,
        filled: false,
        note: None,
    };
    let word = parsed.period.take().filter(|w| !w.trim().is_empty());
    if word.is_some() && (parsed.from.is_some() || parsed.to.is_some()) {
        return Err(bad(
            "ERR_FORMAT_INVALID",
            "period",
            "give period, or from and to, not both",
        ));
    }
    let takes_period = takes.contains(&AnalyticsFilterKind::Period);
    if let Some(word) = word {
        if !takes_period {
            return Err(bad(
                "ERR_OUT_OF_RANGE",
                "period",
                "this view does not have that filter; the views that do are listed",
            )
            .allowed(views_with(AnalyticsFilterKind::Period)));
        }
        let resolved = super::period::resolve_word(env, &word)?;
        parsed.from.clone_from(&resolved.from);
        parsed.to = Some(resolved.to);
        out.period = Some(resolved.node);
        out.filled = true;
        return Ok(out);
    }
    if parsed.compare.is_some() && takes_period && parsed.from.is_some() != parsed.to.is_some() {
        if let Some(to) = parsed.to.as_deref() {
            if let Some(day) = date_arg(env, state, to, "to")?
                && let Some(year) = day.get(..4)
            {
                parsed.from = Some(format!("{year}-01-01"));
                out.note = Some(format!(
                    "from was not given, so the year of to is read from its first day \
                     ({year}-01-01)"
                ));
                out.filled = true;
            }
        } else {
            parsed.to = Some(env.today.to_iso());
            out.note = Some("to was not given, so today is used".to_owned());
            out.filled = true;
        }
    }
    Ok(out)
}

/// View G by day with only the days that had a sale, newest first: `count` is how many there are.
/// The totals stay the engine's, over the whole filter. Nothing is added up: a day is kept when
/// its خام بکری is not zero.
fn sale_days_only(
    env: &Env<'_>,
    view: AnalyticsView,
    filters: &AnalyticsFilters,
    mut page: AnalyticsPage,
    rows_wanted: i64,
) -> Result<(AnalyticsPage, Vec<mandi_reports::analytics::AnalyticsRow>), Stop> {
    if view != AnalyticsView::G || filters.group_by != Some(AnalyticsGroupBy::Day) {
        return Err(bad(
            "ERR_OUT_OF_RANGE",
            "sale_days",
            "view G grouped by day only",
        )
        .into());
    }
    let mut kept = Vec::new();
    let mut offset = 0_i64;
    // Every period, a page of the engine's largest size at a time (years of days).
    while offset < page.total_count {
        let every = read_from(env, view, filters, offset, SORT_PAGE, None)?;
        let gross = every
            .columns
            .iter()
            .position(|c| c.key == "gross")
            .ok_or_else(|| bad("ERR_OUT_OF_RANGE", "sale_days", "the view has no gross"))?;
        kept.extend(every.rows.into_iter().filter(|row| {
            matches!(row.cells.get(gross), Some(Cell::Money { paisa }) if *paisa != Paisa::ZERO)
        }));
        offset = offset.saturating_add(SORT_PAGE);
    }
    // The engine lists the periods oldest first.
    kept.reverse();
    page.total_count = i64::try_from(kept.len()).unwrap_or(i64::MAX);
    kept.truncate(usize::try_from(rows_wanted).unwrap_or(0));
    Ok((page, kept))
}

/// View M for one expense head: its row, and its figures as the totals (one row, so its cells are the totals).
fn one_head(
    env: &Env<'_>,
    state: &State,
    view: AnalyticsView,
    mut page: AnalyticsPage,
    rows: Vec<mandi_reports::analytics::AnalyticsRow>,
    head: &str,
) -> Result<(AnalyticsPage, Vec<mandi_reports::analytics::AnalyticsRow>), ToolError> {
    if view != AnalyticsView::M {
        return Err(bad(
            "ERR_OUT_OF_RANGE",
            "head",
            "a head is read in view M only",
        ));
    }
    let found = super::record(env, state, head, "head")?;
    if found.prefix != "eh" {
        return Err(bad(
            "ERR_FORMAT_INVALID",
            "head",
            "this key is another kind of record",
        ));
    }
    let account = super::report::head_account_of(env, found.id)?;
    let kept: Vec<_> = rows
        .into_iter()
        .filter(|row| row.key.as_ref().and_then(|k| k.head_id) == Some(account))
        .collect();
    if let [only] = kept.as_slice() {
        page.totals = only.cells.clone();
    }
    page.total_count = i64::try_from(kept.len()).unwrap_or(i64::MAX);
    Ok((page, kept))
}

/// One list of view H alone (plan 107): the sellers' or the buyers' rows, without the headings and
/// the other lists. The totals stay the engine's, over the whole filter.
fn one_section(
    view: AnalyticsView,
    mut page: AnalyticsPage,
    rows: Vec<mandi_reports::analytics::AnalyticsRow>,
    section: &str,
) -> Result<(AnalyticsPage, Vec<mandi_reports::analytics::AnalyticsRow>), ToolError> {
    if view != AnalyticsView::H || !matches!(section, "sellers" | "buyers") {
        return Err(bad(
            "ERR_OUT_OF_RANGE",
            "section",
            "view H: sellers or buyers",
        ));
    }
    let wanted = |key: &AnalyticsKey| match section {
        "sellers" => key.seller_id.is_some(),
        _ => key.buyer_id.is_some(),
    };
    let kept: Vec<_> = rows
        .into_iter()
        .filter(|row| row.key.as_ref().is_some_and(wanted))
        .collect();
    page.total_count = i64::try_from(kept.len()).unwrap_or(i64::MAX);
    Ok((page, kept))
}

/// The row as a node: its cells by column key, and with a comparison its `earlier` and
/// `difference`.
fn row_fields(
    env: &Env<'_>,
    columns: &[Column],
    cells: &[Cell],
    compare_at: Option<(usize, usize)>,
    figure: &str,
) -> Vec<(String, Node)> {
    let mut fields: Vec<(String, Node)> = Vec::new();
    for (i, column) in columns.iter().enumerate() {
        let is_compare = compare_at.is_some_and(|(a, b)| i == a || i == b);
        if is_left_out(column) || is_compare {
            continue;
        }
        if let Some(cell) = cells.get(i) {
            fields.push((shown_key(i, column), cell_node(env, cell, false)));
        }
    }
    if let Some((earlier, change)) = compare_at {
        if let Some(cell) = cells.get(earlier) {
            fields.push((
                "earlier".to_owned(),
                Node::obj(vec![(figure, cell_node(env, cell, false))]),
            ));
        }
        if let Some(cell) = cells.get(change) {
            fields.push((
                "difference".to_owned(),
                Node::obj(vec![(figure, cell_node(env, cell, true))]),
            ));
        }
    }
    fields
}

/// What the model does when a comparison is left out or only partly covered: it still answers how
/// much more or less one period is than another by reading the other period on its own and giving
/// the difference, with the books' start said (Q129 and Q130 of the live run 2 answered "not
/// available" and showed two separate totals).
const HOW_TO_COMPARE_ANYWAY: &str = "The Owner can still be answered: read the other period on its \
    own dates (for the whole of last year, period last_year), give the difference with calculate \
    (difference, or change_percent) of the two totals, and say that the books start later";

/// True when the filters narrow the books to some items, parties, places or goods (the period,
/// the side and the grouping do not narrow).
fn is_narrowed(filters: &AnalyticsFilters) -> bool {
    filters.item_id.is_some()
        || filters.grade.is_some()
        || filters.item_group.is_some()
        || filters.seller_id.is_some()
        || filters.buyer.is_some()
        || filters.city_id.is_some()
        || filters.adda_id.is_some()
        || filters.trip_id.is_some()
        || filters.garden_id.is_some()
        || filters.goods != AnalyticsGoods::All
}

/// The column of view A that is each row's share of the table's commission.
const SHARE_COLUMN: &str = "share";

/// View F's net change: profit plus gardens, trips and fruit, without the money the partner took.
/// For a question about his خالص (PRD C20, which takes it off) it is left out with this note, so it
/// can never be shown as the خالص (live check NFR-AI-2, Q055: 996 shown for −1,004). R30 holds the
/// خالص in `net`.
const NET_CHANGE_COLUMN: &str = "net_change";
const NET_CHANGE_NOTE: &str = "net_change is left out: it does not take off the money a partner \
     took, so it is not his khaalis; read R30 and cite its `net`";

/// True when the question asks for a خالص.
fn asks_khaalis(question: &str) -> bool {
    use mandi_services::core::text;
    let words = text::search_ur(&text::search_en(question));
    ["khalis", "khalees", "khaalis", "khaalas", "خالص"]
        .iter()
        .any(|k| {
            let k = text::search_ur(&text::search_en(k));
            words.split_whitespace().any(|w| w.starts_with(&k))
        })
}

/// True when the share of view A would be trivial: the filters left one row, so its share of the
/// table is 100% whatever the books hold. The model reads it as "the share of all commission"
/// (Q029 of the live run of 03-11-2026), so the figure is not given.
fn share_is_trivial(view: AnalyticsView, built: &Built, page: &AnalyticsPage) -> bool {
    view == AnalyticsView::A && is_narrowed(&built.filters) && page.total_count <= 1
}

/// What the share column is when it is not left out: with a narrowing filter it is the share of
/// the filtered table, not of all commission. A view with a share column and a narrowing filter
/// carries this note; views A and H have one.
const NARROWED_SHARE_NOTE: &str = "the share column is each row's share of THIS filtered table, \
    not of all commission; for an item's or a group's share of all commission read view A without \
    the item or group filter, for a seller's or a buyer's read view H without that filter, and take the row's share";

/// What is said when the only row would have a share of 100%: where the real share is.
const TRIVIAL_SHARE_NOTE: &str = "the share column is left out: with these filters the table has \
    one row, so its share would be 100% of the filtered table. For an item's or a group's share of \
    ALL commission read view A without the item or group filter; for a seller's or a buyer's share read view H \
    without that filter; then take the share of its row";

fn assemble(
    env: &Env<'_>,
    args: &Json,
    view: AnalyticsView,
    built: &Built,
    page: &AnalyticsPage,
    rows: &[mandi_reports::analytics::AnalyticsRow],
    hidden_parts: bool,
) -> Draft {
    let no_share = share_is_trivial(view, built, page);
    let no_net = view == AnalyticsView::F && asks_khaalis(env.question);
    let hidden =
        |key: &str| (no_share && key == SHARE_COLUMN) || (no_net && key == NET_CHANGE_COLUMN);
    let mut notes = built.notes.clone();
    if no_net {
        notes.push(NET_CHANGE_NOTE.to_owned());
    }
    if no_share {
        notes.push(TRIVIAL_SHARE_NOTE.to_owned());
    } else if matches!(view, AnalyticsView::A | AnalyticsView::H) && is_narrowed(&built.filters) {
        notes.push(NARROWED_SHARE_NOTE.to_owned());
    }
    let compare_at = if built.compare == AnalyticsCompare::Off {
        None
    } else {
        let at = |key: &str| page.columns.iter().position(|c| c.key == key);
        at("compare").zip(at("change"))
    };
    let figure = compared_figure(view);
    let columns = plain_columns(&page.columns);
    let column_keys: Vec<Node> = columns
        .iter()
        .enumerate()
        .filter(|(i, c)| !is_left_out(c) && !compare_at.is_some_and(|(a, b)| *i == a || *i == b))
        .map(|(i, c)| Node::Str(shown_key(i, c)))
        .filter(|n| !matches!(n, Node::Str(k) if hidden(k)))
        .collect();
    let mut used = Vec::new();
    let keyed: Vec<(String, Node)> = rows
        .iter()
        .enumerate()
        .map(|(place, row)| {
            let key = key_of(
                &row.key,
                &Row {
                    cells: row.cells.clone(),
                    source: None,
                    kind: row.kind,
                },
                place,
                &mut used,
            );
            let mut fields = row_fields(env, &columns, &row.cells, compare_at, figure);
            fields.retain(|(k, _)| !hidden(k));
            (key, Node::Obj(fields))
        })
        .collect();
    let totals_fields = row_fields(env, &columns, &page.totals, None, figure);
    let totals: Vec<(String, Node)> = totals_fields
        .into_iter()
        .filter(|(_, node)| !matches!(node, Node::Null))
        .filter(|(k, _)| !hidden(k))
        .collect();
    let compare = compare_at.map_or(Node::Null, |(earlier, change)| {
        compare_node(
            page,
            page.totals.get(earlier).map(|c| cell_node(env, c, false)),
            page.totals.get(change).map(|c| cell_node(env, c, true)),
            figure,
        )
    });
    // View F's chart ranks by the net change: with it left out, the series goes too.
    let chart = series_of(page).filter(|_| !no_net);
    let mut echo = Vec::new();
    for (name, value) in [
        ("from", page.filters.from.clone()),
        ("to", page.filters.to.clone()),
    ] {
        if let Some(value) = value {
            echo.push((name, Node::Str(value)));
        }
    }
    // A read for a group says so, so a zero for a group with no sales is not taken for the whole.
    if let Some(group) = page.filters.item_group {
        echo.push(("item_group", Node::Str(group.as_str().to_owned())));
    }
    // So the model can see the figure is for one quality, not for the whole item.
    if let Some(grade) = page.filters.grade {
        echo.push(("grade", Node::Str(grade.as_str().to_owned())));
    }
    // The picked parties, by the keys the model sent: a view with no column for them (view A of
    // one seller) was otherwise taken as unfiltered and doubted (plan 99, logged question).
    for (name, id) in [
        ("seller", built.source.seller.as_ref().map(|r| r.id)),
        ("buyer", built.source.buyer.as_ref().map(|p| p.record.id)),
    ] {
        if let Some(id) = id {
            echo.push((name, Node::Str(format!("a{id}"))));
        }
    }
    let series = chart
        .as_ref()
        .map_or(Node::Null, |(_, c)| series_node(page, c));
    let mut fields = vec![
        ("source", Node::Str(view.code().to_owned())),
        (
            "title",
            Node::Str(env.words.text(env.language, &page.title_id)),
        ),
        ("filters", Node::obj(echo)),
        ("columns", Node::List(column_keys)),
        ("rows", Node::Keyed(keyed)),
        ("count", Node::Val(Val::Count(page.total_count))),
        ("rows_cut", Node::Bool(false)),
        ("totals", Node::Obj(totals)),
        ("compare", compare),
        ("series", series),
    ];
    // The month with the most and the month with the least, for "kis mahine mein sab se zyada".
    if !no_net && let Some((peak, lowest)) = series_extremes(page) {
        fields.push(("peak", peak));
        fields.push(("lowest", lowest));
        notes.push(
            "peak and lowest are among the months that have activity: a month with none is not \
             in the series"
                .to_owned(),
        );
    }
    // What the tool did that was not asked for (plan 52 item 2).
    if !notes.is_empty() {
        fields.push(("note", Node::Str(notes.join("; "))));
    }
    let node = Node::obj(fields);
    let mut draft = Draft::new("analytics", args.clone(), node);
    let table = AnswerTable {
        result_id: String::new(),
        title_id: page.title_id.clone(),
        columns: columns.clone(),
        rows: rows
            .iter()
            .map(|row| AnswerRow {
                row: Row {
                    cells: row.cells.clone(),
                    source: None,
                    kind: row.kind,
                },
                analytics_key: row.key.clone(),
            })
            .collect(),
        count: page.total_count,
        totals_label_id: page.totals_label_id.clone(),
        totals: page.totals.clone(),
    };
    draft.shown = Some(match chart {
        Some((_, chart)) => Shown::TableChart(table, Box::new(chart)),
        None => Shown::Table(table),
    });
    draft.source = Some(AnswerSource::Analytics {
        result_id: String::new(),
        label_id: page.title_id.clone(),
        view,
        filters: built.source.clone(),
    });
    draft.partner_parts_locked = hidden_parts;
    draft
}

/// One month of the trend: its key, the month, and for each series of the chart its value and the
/// number to compare months by.
struct TrendMonth {
    key: String,
    month: Node,
    values: Vec<Node>,
    sizes: Vec<i64>,
}

fn trend_month(point: &AnalyticsChartPoint, series: usize) -> Option<TrendMonth> {
    let Cell::Month { year, month } = &point.label else {
        return None;
    };
    let mut values = Vec::new();
    let mut sizes = Vec::new();
    for at in 0..series {
        let (value, size) = match point.values.get(at)? {
            Cell::Money { paisa } => (
                Node::Val(Val::Money(crate::results::Money::plain(*paisa))),
                paisa.as_paisa(),
            ),
            Cell::Number { value } => (Node::Val(Val::Count(*value)), *value),
            _ => (Node::Null, i64::MIN),
        };
        values.push(value);
        sizes.push(size);
    }
    Some(TrendMonth {
        key: format!("m{year}{month:02}"),
        month: Node::Val(Val::Month {
            year: i32::try_from(*year).ok()?,
            month: u32::try_from(*month).ok()?,
        }),
        values,
        sizes,
    })
}

/// The months of the trend with their series named by the column they come from (`gross`,
/// `commission`, `profit` ...). Only months with activity are in it.
fn trend_months(
    trend: &mandi_reports::analytics::AnalyticsChart,
) -> (Vec<String>, Vec<TrendMonth>) {
    let names: Vec<String> = trend.series.iter().map(|s| s.key.clone()).collect();
    let months = trend
        .points
        .iter()
        .filter_map(|point| trend_month(point, names.len()))
        .collect();
    (names, months)
}

/// The series node: one entry for each month, from the same trend chart the table draws, keyed by
/// month (`series.m202606.commission`, `series.m202606.month`). A chart with ONE series (view D)
/// also names its value `value`; with several (view G) there is no bare `value`, so a figure is
/// never taken for the wrong one (view G's first series is the gross, not the commission).
fn series_node(page: &AnalyticsPage, chart: &AnswerChart) -> Node {
    let Some(trend) = page
        .charts
        .iter()
        .find(|c| c.kind == AnalyticsChartKind::Trend)
    else {
        return Node::Null;
    };
    let _ = chart;
    let (names, months) = trend_months(trend);
    Node::Keyed(
        months
            .into_iter()
            .map(|m| {
                let mut fields = vec![("month".to_owned(), m.month)];
                for (name, value) in names.iter().zip(m.values) {
                    if names.len() == 1 {
                        fields.push(("value".to_owned(), value.clone()));
                    }
                    fields.push((name.clone(), value));
                }
                (m.key, Node::Obj(fields))
            })
            .collect(),
    )
}

/// The month with the most and the month with the least in each series of the trend, as `peak` and
/// `lowest` (the first of equal months), among the months that have activity. One series (view D):
/// `peak.month`, `peak.value`. Several (view G): `peak.commission.month`, `peak.commission.value` ...
/// one object for each series. The month and its value are the series' own; the app only picks.
/// `None` for fewer than two months, where "most" and "least" mean nothing.
fn series_extremes(page: &AnalyticsPage) -> Option<(Node, Node)> {
    let trend = page
        .charts
        .iter()
        .find(|c| c.kind == AnalyticsChartKind::Trend)?;
    let (names, months) = trend_months(trend);
    if months.len() < 2 || names.is_empty() {
        return None;
    }
    let pick = |at: usize, most: bool| -> Option<Node> {
        let mut best = months.first()?;
        for m in &months {
            let (now, was) = (m.sizes.get(at)?, best.sizes.get(at)?);
            if (most && now > was) || (!most && now < was) {
                best = m;
            }
        }
        Some(Node::obj(vec![
            ("key", Node::Str(best.key.clone())),
            ("month", best.month.clone()),
            ("value", best.values.get(at)?.clone()),
        ]))
    };
    let side = |most: bool| -> Option<Node> {
        if names.len() == 1 {
            return pick(0, most);
        }
        let mut per_series = Vec::new();
        for (at, name) in names.iter().enumerate() {
            per_series.push((name.clone(), pick(at, most)?));
        }
        Some(Node::Obj(per_series))
    };
    Some((side(true)?, side(false)?))
}
