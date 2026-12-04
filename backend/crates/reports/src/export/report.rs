//! A report as a sheet (PRD FR-19.3, FR-19.5, FR-19.10, FR-19.13): the same page the screen
//! shows with every row, its filters above the table, its totals row from the backend.
//!
//! Nothing is worked out here: every amount is a stored or engine value, and the totals row is
//! the engine's `totals`, never a sum of the rows (Code Standards B20, B31).

use crate::error::ReportsError;
use crate::reports::ids;
use crate::reports::print_data::filter_facts;
use crate::reports::{Cell, ReportPage, RowKind, SlipEntry};

use super::cells::{CellContext, shape_of};
use super::model::{ExportColumn, ExportRow, ExportSheet, ExportTable, XCell};

/// What a sheet header needs besides the page.
pub(crate) struct Header {
    /// The firm line.
    pub(crate) firm: String,
    /// The time of the export, in Pakistan time, as text.
    pub(crate) printed_at: String,
    /// True for Urdu.
    pub(crate) right_to_left: bool,
}

/// One entry of a day slip: its word with its number ("پیشگی 4") and its amount.
fn entry_line(entry: &SlipEntry, ctx: &CellContext<'_>) -> Result<(String, XCell), ReportsError> {
    let name = match ctx.cell(&Cell::Doc {
        type_id: entry.type_id.clone(),
        number: entry.number,
    })? {
        XCell::Text(name) => name,
        _ => ctx.l10n.text(&entry.type_id),
    };
    Ok((name, ctx.cell(&entry.cell)?))
}

/// The lines above the table, as the day slip draws them (plan 112): no sale line on a day with
/// no sale, each other entry under its own name instead of "other entries", and what makes up
/// "paid today" under that line. Every other report has its lines as they are.
fn summary_lines(
    page: &ReportPage,
    ctx: &CellContext<'_>,
) -> Result<Vec<(String, XCell)>, ReportsError> {
    let mut out = Vec::with_capacity(page.summary.len());
    for line in &page.summary {
        if line.quiet {
            continue;
        }
        let named_instead = line.label_id == ids::R35_OTHER && !line.entries.is_empty();
        if !named_instead {
            out.push((ctx.l10n.text(&line.label_id), ctx.cell(&line.cell)?));
        }
        for entry in &line.entries {
            out.push(entry_line(entry, ctx)?);
        }
    }
    Ok(out)
}

/// The sheet of a report page that holds every row.
pub(crate) fn sheet(
    page: &ReportPage,
    ctx: &CellContext<'_>,
    header: &Header,
) -> Result<ExportSheet, ReportsError> {
    let l10n = ctx.l10n;
    let mut facts: Vec<(String, String)> = filter_facts(ctx.fmt, page.id, &page.filters)?
        .into_iter()
        .map(|fact| (l10n.text(&fact.label_id), fact.value))
        .collect();
    facts.push((
        l10n.text("report-print-row-count"),
        ctx.fmt.style.count(page.total_count),
    ));
    facts.push((l10n.text("print-printed-at"), header.printed_at.clone()));

    let summary = summary_lines(page, ctx)?;
    let mut rows = Vec::with_capacity(page.rows.len());
    for row in &page.rows {
        rows.push(ExportRow {
            cells: ctx.cells(&row.cells)?,
            bold: row.kind != RowKind::Normal,
        });
    }
    let title = l10n.text(&page.title_id);
    // The tables under the main one (R34, plan 42): each with its heading, its day and its totals.
    let mut tables = Vec::with_capacity(page.tables.len());
    for table in &page.tables {
        let mut table_rows = Vec::with_capacity(table.rows.len());
        for row in &table.rows {
            table_rows.push(ExportRow {
                cells: ctx.cells(&row.cells)?,
                bold: row.kind != RowKind::Normal,
            });
        }
        tables.push(ExportTable {
            title: format!(
                "{} {}",
                l10n.text(&table.title_id),
                ctx.fmt.style.date(&table.day)?
            ),
            columns: table
                .columns
                .iter()
                .map(|c| ExportColumn {
                    title: l10n.text(&c.title_id),
                    shape: shape_of(c.kind),
                })
                .collect(),
            rows: table_rows,
            totals_label: l10n.text(&table.totals_label_id),
            totals: ctx.cells(&table.totals)?,
        });
    }
    Ok(ExportSheet {
        name: title.clone(),
        right_to_left: header.right_to_left,
        firm: header.firm.clone(),
        title,
        facts,
        summary,
        columns: page
            .columns
            .iter()
            .map(|c| ExportColumn {
                title: l10n.text(&c.title_id),
                shape: shape_of(c.kind),
            })
            .collect(),
        rows,
        totals_label: l10n.text(&page.totals_label_id),
        totals: ctx.cells(&page.totals)?,
        tables,
        debit_word: l10n.text("report-side-dr"),
        credit_word: l10n.text("report-side-cr"),
    })
}
