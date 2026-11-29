//! The goods left to sell (باقی مال, PRD 12.8, FR-12.14 to FR-12.16, plan 16): the list, the
//! write-off of spoiled or returned goods, and the undo of a write-off.
//!
//! A write-off is a stock move only: no journal entry for consigned goods (PRD FR-12.16). It needs
//! a reason. It is dated today, which must be an open day, and so must the day of a write-off that
//! is undone (the undo is the opposite move, on the same day as the first, like any reversal).
//! Nothing is deleted: an undo adds an opposite move that names the one it reverses.
//!
//! Example: 5 نگ of کیلا are spoiled: the write-off takes 5 off the lot (received 50, sold 45,
//! written off 5, balance 0) and the lot leaves the list; its undo puts the 5 back.

use mandi_db::bikri::edit::{self as edit_repo, NewMove, StockFilter};
use mandi_domain::core::auth::Language;
use mandi_domain::core::bikri::{
    GardenStockRow, OwnStockRow, StockList, StockListInput, StockRow, WriteOffDone, WriteOffInput,
    WriteOffRow, WriteOffUndoInput, WriteOffUndone,
};
use mandi_domain::core::dates::BusinessDate;
use mandi_domain::core::error::{ErrorCode, ErrorValue, FieldError};
use mandi_domain::core::paging::SortDirection;
use mandi_domain::core::validate::{self, FieldErrors};
use serde_json::json;

use super::read::optional_date;
use super::shared::data;
use crate::audit::Event;
use crate::auth::Actor;
use crate::context::Context;
use crate::day;
use crate::error::{Rejection, ServiceError};

/// The lots with goods left (PRD FR-12.14): date received, بکری number, seller, item, packing,
/// received, sold, written off, balance and days waiting. Only saved (not cancelled) بکری. Read
/// only.
///
/// # Errors
/// The date codes on `date`, `from` and `to`.
pub fn list(ctx: &Context, input: &StockListInput) -> Result<StockList, ServiceError> {
    let (_, today) = day::window(ctx)?;
    let mut errors = FieldErrors::default();
    let date = optional_date(&mut errors, "date", input.date.as_ref(), today);
    let from = optional_date(&mut errors, "from", input.from.as_ref(), today);
    let to = optional_date(&mut errors, "to", input.to.as_ref(), today);
    errors.finish()?;
    // The sort is checked first: an unknown column is refused (plan 38 R4).
    if let Some(sort) = &input.sort {
        sort.check(&SORT_COLUMNS)
            .map_err(|e| ServiceError::reject_field(e.code, &e.field))?;
    }
    let search = input
        .search
        .as_deref()
        .map(str::trim)
        .filter(|t| !t.is_empty());
    let (from, to) = match date {
        Some(day) => (Some(day.clone()), Some(day)),
        None => (from, to),
    };
    let own_filter = mandi_db::purchases::ListFilter {
        hide_cancelled: false,
        order_by: None,
        search: None,
        trip_id: None,
        from: from.clone(),
        to: to.clone(),
        item_id: input.item_id,
        state: None,
    };
    let filter = StockFilter {
        from,
        to,
        seller_id: input.seller_id,
        item_id: input.item_id,
        lot_id: input.lot_id,
        include_written_off: input.include_written_off,
    };
    ctx.db.read(|conn| {
        let lots = edit_repo::stock_lots(conn, &filter)?;
        let ids: Vec<i64> = lots.iter().map(|l| l.lot_id).collect();
        let write_offs = edit_repo::write_offs_of_lots(conn, &ids)?;
        let mut rows = Vec::with_capacity(lots.len());
        for lot in lots {
            let balance = lot
                .qty_received
                .checked_sub(lot.qty_sold)
                .and_then(|v| v.checked_sub(lot.qty_written_off))
                .and_then(|v| v.checked_sub(lot.qty_taken))
                .ok_or_else(|| data("the quantity of a lot does not fit"))?;
            let days_waiting = BusinessDate::parse_iso(&lot.received_date)
                .map_or(0, |received| today.days_after(received).max(0));
            rows.push(StockRow {
                lot_id: lot.lot_id,
                lot_no: lot.lot_no,
                lot_counter: lot.lot_counter,
                bikri_id: lot.bikri_id,
                bikri_number: lot.bikri_number,
                received_date: lot.received_date,
                seller: lot.seller,
                item: lot.item,
                packing: lot.packing,
                qty_received: lot.qty_received,
                qty_sold: lot.qty_sold,
                qty_written_off: lot.qty_written_off,
                qty_taken: lot.qty_taken,
                balance,
                days_waiting,
                adjust_advance: lot.adjust_advance,
                write_offs: write_offs
                    .iter()
                    .filter(|w| w.lot_id == lot.lot_id)
                    .map(|w| WriteOffRow {
                        move_id: w.move_id,
                        move_date: w.move_date.clone(),
                        qty: w.qty,
                        reason: w.reason.clone(),
                    })
                    .collect(),
            });
        }
        // The trip goods with stock left, marked اپنا مال with their trip (PRD FR-12.25). A seller
        // filter leaves them out unless it is the اپنا مال account.
        let own_account = mandi_db::accounts::id_by_code(conn, super::shared::OWN_GOODS_CODE)?;
        // One lot asked for: the trip goods are not lots, so none of them is listed.
        let own_rows = if input.lot_id.is_some() {
            Vec::new()
        } else if input.seller_id.is_none() || input.seller_id == own_account {
            crate::purchases::stock_rows(conn, &own_filter, today)?
        } else {
            Vec::new()
        };
        // The garden arrivals with goods left (PRD FR-12.40). A seller filter keeps the arrivals
        // whose garden account is that seller; a single lot asked for lists none.
        let garden_rows = if input.lot_id.is_some() {
            Vec::new()
        } else {
            crate::gardens::arrivals::stock_rows(
                conn,
                own_filter.from.as_deref(),
                own_filter.to.as_deref(),
                input.item_id,
                input.seller_id,
                today,
            )?
        };
        let mut own_rows = own_rows;
        let mut garden_rows = garden_rows;
        // A search keeps the rows it names, and a sort reorders each kind of row, before any
        // total is added: the totals are over what the search leaves (plan 38 R4).
        if let Some(text) = search {
            rows.retain(|r| lot_matches(r, text));
            own_rows.retain(|r| own_matches(r, text));
            garden_rows.retain(|r| garden_matches(r, text));
        }
        if let Some(sort) = &input.sort {
            sort_lots(&mut rows, &sort.column, sort.direction, sort.language);
            sort_own(&mut own_rows, &sort.column, sort.direction, sort.language);
            sort_gardens(
                &mut garden_rows,
                &sort.column,
                sort.direction,
                sort.language,
            );
        }
        let mut balance_total = 0_i64;
        for row in &rows {
            balance_total = balance_total
                .checked_add(row.balance)
                .ok_or_else(|| data("the quantity of the stock does not fit"))?;
        }
        let mut own_balance_total = 0_i64;
        let mut own_cost_left = mandi_domain::core::money::Paisa::ZERO;
        for row in &own_rows {
            own_balance_total = own_balance_total
                .checked_add(row.balance)
                .ok_or_else(|| data("the quantity of the stock does not fit"))?;
            own_cost_left = own_cost_left
                .checked_add(row.cost_left_paisa)
                .map_err(crate::error::money_error)?;
        }
        let mut garden_balance_total = 0_i64;
        for row in &garden_rows {
            garden_balance_total = garden_balance_total
                .checked_add(row.balance)
                .ok_or_else(|| data("the quantity of the stock does not fit"))?;
        }
        // One page over the lots first, then the trip goods, then the garden arrivals; the totals
        // above are over every matching row, never the page (PRD FR-19.11, B31).
        let lots = i64::try_from(rows.len()).map_err(|_| data("too many rows"))?;
        let own = i64::try_from(own_rows.len()).map_err(|_| data("too many rows"))?;
        let garden = i64::try_from(garden_rows.len()).map_err(|_| data("too many rows"))?;
        let total_count = lots
            .checked_add(own)
            .and_then(|v| v.checked_add(garden))
            .ok_or_else(|| data("too many rows"))?;
        let (rows, own_rows, garden_rows) =
            crate::page::slice_three(rows, own_rows, garden_rows, input.offset, input.limit);
        Ok(StockList {
            total_count,
            rows,
            balance_total,
            own_rows,
            own_balance_total,
            own_cost_left_paisa: own_cost_left,
            garden_rows,
            garden_balance_total,
        })
    })
}

/// A reason is required (PRD FR-12.16).
fn required_reason(text: &str) -> Result<String, FieldError> {
    let reason = validate::free_text("reason", text)?;
    if reason.is_empty() {
        return Err(FieldError::new(ErrorCode::ErrReasonRequired, "reason"));
    }
    Ok(reason)
}

/// The day of a stock move must be an open day (PRD FR-6.6).
fn check_open(ctx: &Context, date: BusinessDate, field: &str) -> Result<(), ServiceError> {
    let (closed_up_to, today) = day::window(ctx)?;
    match closed_up_to {
        Some(closed) if date <= closed => {
            Err(day::closed_rejection_at(closed, closed_up_to, today, field))
        }
        _ => Ok(()),
    }
}

/// Writes off goods left in a lot (PRD FR-12.16).
///
/// # Errors
/// `ERR_LOT_NOT_FOUND` and `ERR_BIKRI_CANCELLED` on `lot_id`; the quantity codes on `qty`;
/// `ERR_WRITE_OFF_EXCEEDS_BALANCE` on `qty` (value `available`); `ERR_REASON_REQUIRED` on
/// `reason`; `ERR_DATE_CLOSED` on `date`. Nothing is written when any of them is returned.
pub fn write_off(
    ctx: &Context,
    actor: &Actor,
    input: &WriteOffInput,
) -> Result<WriteOffDone, ServiceError> {
    let (_, today) = day::window(ctx)?;
    let mut errors = FieldErrors::default();
    let qty = errors.take(validate::qty("qty", &input.qty));
    let reason = errors.take(required_reason(&input.reason));
    errors.finish()?;
    let (Some(qty), Some(reason)) = (qty, reason) else {
        return Err(ServiceError::reject_field(
            ErrorCode::ErrReasonRequired,
            "reason",
        ));
    };
    check_open(ctx, today, "date")?;
    let now = ctx.now_text();
    ctx.db.write(|tx| {
        crate::hours::gate(ctx, tx)?;
        let state = edit_repo::lot_state(tx, input.lot_id)?
            .ok_or_else(|| ServiceError::reject_field(ErrorCode::ErrLotNotFound, "lot_id"))?;
        if state.bikri_status != "saved" {
            return Err(ServiceError::reject_field(
                ErrorCode::ErrBikriCancelled,
                "lot_id",
            ));
        }
        let available = state
            .qty_received
            .checked_sub(state.qty_sold)
            .and_then(|v| v.checked_sub(state.qty_written_off))
            .and_then(|v| v.checked_sub(state.qty_taken))
            .ok_or_else(|| data("the quantity of a lot does not fit"))?;
        if qty.get() > available {
            return Err(ServiceError::Rejected(vec![Rejection {
                code: ErrorCode::ErrWriteOffExceedsBalance,
                field: Some("qty".to_owned()),
                values: std::collections::BTreeMap::from([(
                    "available".to_owned(),
                    ErrorValue::Number(available),
                )]),
            }]));
        }
        let user = actor.user_id;
        let move_id = edit_repo::insert_move(
            tx,
            &NewMove {
                arrival_id: None,
                lot_id: Some(state.id),
                purchase_id: None,
                cost_paisa: 0,
                entry_id: None,
                move_date: &today.to_iso(),
                kind: "written_off",
                qty: qty
                    .get()
                    .checked_neg()
                    .ok_or_else(|| data("the quantity does not fit"))?,
                reason: Some(&reason),
                reverses_move_id: None,
            },
            user,
            &now,
        )?;
        edit_repo::add_written_off(tx, state.id, qty.get(), user, &now)?;
        ctx.db.auditor().write(
            tx,
            &Event::new(Some(user), "write_off", "bikri_lot")
                .entity_id(state.id)
                .new_value(json!({
                    "bikri_number": state.bikri_number,
                    "lot_no": state.lot_no,
                    "move_id": move_id,
                    "qty": qty.get(),
                    "date": today.to_iso(),
                }))
                .reason(&reason)
                .into_entry(),
        )?;
        let written_off = state
            .qty_written_off
            .checked_add(qty.get())
            .ok_or_else(|| data("the quantity of a lot does not fit"))?;
        Ok(WriteOffDone {
            lot_id: state.id,
            move_id,
            qty: qty.get(),
            qty_written_off: written_off,
            balance: available
                .checked_sub(qty.get())
                .ok_or_else(|| data("the quantity of a lot does not fit"))?,
        })
    })
}

/// Undoes a write-off (PRD FR-12.16): the opposite stock move, on the same day as the write-off,
/// which must still be open.
///
/// # Errors
/// `ERR_NOT_FOUND` on `move_id` (not a write-off, or already undone); `ERR_BIKRI_CANCELLED` on
/// `move_id`; `ERR_REASON_REQUIRED` on `reason`; `ERR_DATE_CLOSED` on `move_id`.
pub fn write_off_undo(
    ctx: &Context,
    actor: &Actor,
    input: &WriteOffUndoInput,
) -> Result<WriteOffUndone, ServiceError> {
    let reason = required_reason(&input.reason)?;
    let now = ctx.now_text();
    ctx.db.write(|tx| {
        crate::hours::gate(ctx, tx)?;
        let write_off = edit_repo::write_off(tx, input.move_id)?
            .ok_or_else(|| ServiceError::reject_field(ErrorCode::ErrNotFound, "move_id"))?;
        let state = edit_repo::lot_state(tx, write_off.lot_id)?
            .ok_or_else(|| data("the lot of a write-off is missing"))?;
        if state.bikri_status != "saved" {
            return Err(ServiceError::reject_field(
                ErrorCode::ErrBikriCancelled,
                "move_id",
            ));
        }
        let date = BusinessDate::parse_iso(&write_off.move_date)
            .ok_or_else(|| data("the date of a stock move is not a date"))?;
        check_open(ctx, date, "move_id")?;
        let user = actor.user_id;
        let reversal_move_id = edit_repo::insert_move(
            tx,
            &NewMove {
                arrival_id: None,
                lot_id: Some(state.id),
                purchase_id: None,
                cost_paisa: 0,
                entry_id: None,
                move_date: &write_off.move_date,
                kind: "reversal",
                qty: write_off.qty,
                reason: Some(&reason),
                reverses_move_id: Some(write_off.move_id),
            },
            user,
            &now,
        )?;
        let put_back = write_off
            .qty
            .checked_neg()
            .ok_or_else(|| data("the quantity of a write-off does not fit"))?;
        edit_repo::add_written_off(tx, state.id, put_back, user, &now)?;
        ctx.db.auditor().write(
            tx,
            &Event::new(Some(user), "write_off_undo", "bikri_lot")
                .entity_id(state.id)
                .new_value(json!({
                    "bikri_number": state.bikri_number,
                    "lot_no": state.lot_no,
                    "move_id": write_off.move_id,
                    "reversal_move_id": reversal_move_id,
                    "qty": write_off.qty,
                }))
                .reason(&reason)
                .into_entry(),
        )?;
        let written_off = state
            .qty_written_off
            .checked_sub(write_off.qty)
            .ok_or_else(|| data("the quantity of a lot does not fit"))?;
        let balance = state
            .qty_received
            .checked_sub(state.qty_sold)
            .and_then(|v| v.checked_sub(written_off))
            .and_then(|v| v.checked_sub(state.qty_taken))
            .ok_or_else(|| data("the quantity of a lot does not fit"))?;
        Ok(WriteOffUndone {
            lot_id: state.id,
            reversal_move_id,
            qty_written_off: written_off,
            balance,
        })
    })
}

/// The goods a new بکری opens with (PRD FR-12.39, FR-12.40): the purchases of open trips and the
/// arrivals of open gardens with goods left and a day to sell on or before the day of the new بکری,
/// in one list, oldest day to sell first, then number (a trip purchase before a garden arrival of
/// the same number). At most 100 rows. Read only.
///
/// Nothing is reserved: a second new بکری open at the same time sees the same rows, and the save
/// of the second is refused when the goods are gone (`ERR_QTY_EXCEEDS_LOT`), because the save reads
/// what is left inside its own transaction.
///
/// # Errors
/// The date codes on `date`.
pub fn ready_goods(
    ctx: &Context,
    input: &mandi_domain::core::bikri::ReadyGoodsInput,
) -> Result<mandi_domain::core::bikri::ReadyGoods, ServiceError> {
    use mandi_domain::core::bikri::ReadyGoods;
    let (_, today) = day::window(ctx)?;
    let date = if input.date.trim().is_empty() {
        today
    } else {
        validate::date("date", &input.date, today)?
    };
    let date_iso = date.to_iso();
    let limit = 100_i64;
    ctx.db.read(|conn| {
        let mut rows = trip_ready_rows(&mandi_db::purchases::ready_by(conn, &date_iso, limit)?)?;
        rows.extend(garden_ready_rows(&mandi_db::arrivals::ready_by(
            conn, &date_iso, limit,
        )?)?);
        sort_ready(&mut rows);
        let total_count = i64::try_from(rows.len()).unwrap_or(i64::MAX);
        Ok(ReadyGoods { rows, total_count })
    })
}

/// A trip purchase as a ready row: the goods left for our shop (PRD FR-12.39, FR-12.41).
fn trip_ready_rows(
    recs: &[mandi_db::purchases::PurchaseRec],
) -> Result<Vec<mandi_domain::core::bikri::ReadyGoodsRow>, ServiceError> {
    use mandi_domain::core::bikri::ReadyGoodsRow;
    use mandi_domain::core::ventures::{TripRef, VentureKind};
    let mut rows = Vec::with_capacity(recs.len());
    for rec in recs {
        rows.push(ReadyGoodsRow {
            kind: VentureKind::Trip,
            id: rec.id,
            number: rec.number,
            sell_date: rec.sell_date.clone(),
            entry_date: rec.entry_date.clone(),
            item: rec.item.clone(),
            packing: rec.packing.clone(),
            qty: rec.qty,
            qty_left: mandi_domain::core::split::StockParts::of(
                rec.qty,
                rec.other_qty,
                rec.qty_sold,
                rec.qty_sold_other,
                rec.qty_written_off,
            )
            .ok_or_else(|| data("the split of a purchase does not fit"))?
            .our_left,
            weight_grams: rec.weight_grams,
            trip: Some(TripRef {
                id: rec.trip_id,
                number: rec.trip_number,
                code: mandi_domain::core::codes::number_code(
                    mandi_domain::core::codes::CodeType::Trip,
                    rec.trip_number,
                ),
                name_ur: rec.trip_name_ur.clone(),
                name_en: rec.trip_name_en.clone(),
            }),
            garden: None,
        });
    }
    Ok(rows)
}

/// A garden arrival as a ready row: the goods left for our shop (PRD FR-12.40, FR-12.41).
fn garden_ready_rows(
    recs: &[mandi_db::arrivals::ArrivalRec],
) -> Result<Vec<mandi_domain::core::bikri::ReadyGoodsRow>, ServiceError> {
    use mandi_domain::core::bikri::ReadyGoodsRow;
    use mandi_domain::core::ventures::VentureKind;
    let mut rows = Vec::with_capacity(recs.len());
    for rec in recs {
        rows.push(ReadyGoodsRow {
            kind: VentureKind::Garden,
            id: rec.id,
            number: rec.number,
            sell_date: rec.sell_date.clone(),
            entry_date: rec.entry_date.clone(),
            item: rec.item.clone(),
            packing: rec.packing.clone(),
            qty: rec.qty,
            qty_left: crate::gardens::arrivals::parts_of(rec)?.our_left,
            weight_grams: rec.weight_grams,
            trip: None,
            garden: Some(crate::gardens::arrivals::garden_ref(rec)),
        });
    }
    Ok(rows)
}

/// Oldest day to sell first, then number; a trip purchase before a garden arrival.
fn sort_ready(rows: &mut Vec<mandi_domain::core::bikri::ReadyGoodsRow>) {
    use mandi_domain::core::ventures::VentureKind;
    rows.sort_by(|a, b| {
        (&a.sell_date, a.number, a.kind != VentureKind::Trip).cmp(&(
            &b.sell_date,
            b.number,
            b.kind != VentureKind::Trip,
        ))
    });
    rows.truncate(100);
}

/// How many rows each of the three load buttons of the بکری screen would list (plan 78 C1, PRD
/// FR-12.39, FR-12.40 as changed in v1.43): the lots with goods left (باقی مال), the purchases of open
/// trips and the arrivals of open gardens with goods left for our shop, on any day to sell. The
/// screen shows a button only when its count is above 0. Read only; one cheap query for each.
///
/// # Errors
/// `ServiceError::Db`.
pub fn goods_sources(
    ctx: &Context,
) -> Result<mandi_domain::core::bikri::GoodsSources, ServiceError> {
    ctx.db.read(|conn| {
        Ok(mandi_domain::core::bikri::GoodsSources {
            stock_lots: edit_repo::stock_lot_count(conn)?,
            trip_rows: mandi_db::purchases::goods_count(conn)?,
            garden_rows: mandi_db::arrivals::goods_count(conn)?,
        })
    })
}

/// The rows of one of the two cards that load goods by hand (plan 78 C1): the purchases of open trips
/// (`trip`) or the arrivals of open gardens (`garden`) with goods left for our shop, on ANY day to sell
/// (the day to sell stays in the row as information), oldest day to sell first, then number. One page
/// at a time with the count of the whole card (PRD FR-19.11, Code Standards B31; plan 80 R2-5): every
/// row can be reached, and the count and the page are of the same moment. Nothing is reserved, as for
/// [`ready_goods`]: the save refuses more than is left.
///
/// # Errors
/// `ServiceError::Db`.
pub fn goods_to_load(
    ctx: &Context,
    input: &mandi_domain::core::bikri::GoodsToLoadInput,
) -> Result<mandi_domain::core::bikri::ReadyGoods, ServiceError> {
    use mandi_domain::core::bikri::ReadyGoods;
    use mandi_domain::core::ventures::VentureKind;
    let limit = crate::page::limit_of(input.limit);
    let offset = usize::try_from(input.offset).unwrap_or(usize::MAX);
    let wanted = limit.saturating_add(i64::from(input.offset));
    ctx.db.read_snapshot(|conn| {
        // The database order (day to sell, then number) is the order of the card for one kind, so
        // the page is cut from it: the first `offset + limit` rows are read, the first `offset` skipped.
        let (total_count, rows) = match input.kind {
            VentureKind::Trip => {
                let recs = mandi_db::purchases::ready_all(conn, wanted)?;
                let page: Vec<_> = recs.into_iter().skip(offset).collect();
                (
                    mandi_db::purchases::goods_count(conn)?,
                    trip_ready_rows(&page)?,
                )
            }
            VentureKind::Garden => {
                let recs = mandi_db::arrivals::ready_all(conn, wanted)?;
                let page: Vec<_> = recs.into_iter().skip(offset).collect();
                (
                    mandi_db::arrivals::goods_count(conn)?,
                    garden_ready_rows(&page)?,
                )
            }
        };
        Ok(ReadyGoods { rows, total_count })
    })
}

/// The columns the stock list can be sorted by: the names of the fields of the rows.
const SORT_COLUMNS: [&str; 10] = [
    "received_date",
    "number",
    "seller",
    "item",
    "packing",
    "qty_received",
    "qty_sold",
    "qty_written_off",
    "balance",
    "days_waiting",
];

/// True if the text is in a name or code (either script) or equals the number.
fn named(text: &str, code: &str, name_ur: &str, name_en: &str) -> bool {
    use mandi_domain::core::text;
    let ur = text::search_ur(text);
    let en = text::search_en(text);
    code.to_lowercase().contains(&text.to_lowercase())
        || (!ur.is_empty() && text::search_ur(name_ur).contains(&ur))
        || (!en.is_empty() && text::search_en(name_en).contains(&en))
}

fn lot_matches(row: &StockRow, text: &str) -> bool {
    named(
        text,
        &row.seller.code,
        &row.seller.name_ur,
        &row.seller.name_en,
    ) || named(text, &row.item.code, &row.item.name_ur, &row.item.name_en)
        || text.parse::<i64>().is_ok_and(|n| n == row.bikri_number)
}

fn own_matches(row: &OwnStockRow, text: &str) -> bool {
    named(text, &row.item.code, &row.item.name_ur, &row.item.name_en)
        || named(text, &row.trip.code, &row.trip.name_ur, &row.trip.name_en)
        || row
            .supplier
            .as_deref()
            .is_some_and(|s| s.to_lowercase().contains(&text.to_lowercase()))
        || row
            .shop_name
            .as_deref()
            .is_some_and(|s| s.to_lowercase().contains(&text.to_lowercase()))
        || text.parse::<i64>().is_ok_and(|n| n == row.number)
}

fn garden_matches(row: &GardenStockRow, text: &str) -> bool {
    named(text, &row.item.code, &row.item.name_ur, &row.item.name_en)
        || named(
            text,
            &row.garden.code,
            &row.garden.name_ur,
            &row.garden.name_en,
        )
        || row
            .shop_name
            .as_deref()
            .is_some_and(|s| s.to_lowercase().contains(&text.to_lowercase()))
        || text.parse::<i64>().is_ok_and(|n| n == row.number)
}

/// Orders two names in the script asked for: Urdu alphabetical order or English.
fn name_order(language: Option<Language>, a: (&str, &str), b: (&str, &str)) -> std::cmp::Ordering {
    if language == Some(Language::Ur) {
        crate::page::urdu_compare(a.0, b.0)
    } else {
        a.1.to_lowercase().cmp(&b.1.to_lowercase())
    }
}

/// Sorts the lots by a column (checked by [`SORT_COLUMNS`]). A stable sort.
fn sort_lots(
    rows: &mut [StockRow],
    column: &str,
    direction: SortDirection,
    language: Option<Language>,
) {
    rows.sort_by(|a, b| {
        let ordering = match column {
            "received_date" => a.received_date.cmp(&b.received_date),
            "number" => a.bikri_number.cmp(&b.bikri_number),
            "seller" => name_order(
                language,
                (&a.seller.name_ur, &a.seller.name_en),
                (&b.seller.name_ur, &b.seller.name_en),
            ),
            "item" => a.item.code.cmp(&b.item.code),
            "packing" => a.packing.code.cmp(&b.packing.code),
            "qty_received" => a.qty_received.cmp(&b.qty_received),
            "qty_sold" => a.qty_sold.cmp(&b.qty_sold),
            "qty_written_off" => a.qty_written_off.cmp(&b.qty_written_off),
            "balance" => a.balance.cmp(&b.balance),
            _ => a.days_waiting.cmp(&b.days_waiting),
        };
        direction.apply(ordering)
    });
}

/// Sorts the trip goods by a column. A stable sort.
fn sort_own(
    rows: &mut [OwnStockRow],
    column: &str,
    direction: SortDirection,
    language: Option<Language>,
) {
    rows.sort_by(|a, b| {
        let ordering = match column {
            "received_date" => a.received_date.cmp(&b.received_date),
            "number" => a.number.cmp(&b.number),
            // The supplier is typed in one script, so it sorts as typed.
            "seller" => {
                let _ = language;
                a.supplier
                    .as_deref()
                    .map(str::to_lowercase)
                    .cmp(&b.supplier.as_deref().map(str::to_lowercase))
            }
            "item" => a.item.code.cmp(&b.item.code),
            "packing" => a.packing.code.cmp(&b.packing.code),
            "qty_received" => a.qty_bought.cmp(&b.qty_bought),
            "qty_sold" => a.qty_sold.cmp(&b.qty_sold),
            "qty_written_off" => a.qty_written_off.cmp(&b.qty_written_off),
            "balance" => a.balance.cmp(&b.balance),
            _ => a.days_waiting.cmp(&b.days_waiting),
        };
        direction.apply(ordering)
    });
}

/// Sorts the garden arrivals by a column. A stable sort.
fn sort_gardens(
    rows: &mut [GardenStockRow],
    column: &str,
    direction: SortDirection,
    language: Option<Language>,
) {
    rows.sort_by(|a, b| {
        let ordering = match column {
            "received_date" => a.received_date.cmp(&b.received_date),
            "number" => a.number.cmp(&b.number),
            "seller" => name_order(
                language,
                (&a.garden.name_ur, &a.garden.name_en),
                (&b.garden.name_ur, &b.garden.name_en),
            ),
            "item" => a.item.code.cmp(&b.item.code),
            "packing" => a.packing.code.cmp(&b.packing.code),
            "qty_received" => a.qty_arrived.cmp(&b.qty_arrived),
            "qty_sold" => a.qty_sold.cmp(&b.qty_sold),
            "qty_written_off" => a.qty_written_off.cmp(&b.qty_written_off),
            "balance" => a.balance.cmp(&b.balance),
            _ => a.days_waiting.cmp(&b.days_waiting),
        };
        direction.apply(ordering)
    });
}
