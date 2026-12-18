//! The cards of باغات and مارکیٹ سفر (plan 113 T5, PRD FR-7.94, FR-12.29 to FR-12.41): filling a
//! card from the words, choosing the garden, the trip and the line of goods, the partners' rows,
//! and the boxes the books make compulsory.
//!
//! The rules of the other cards hold here too: an amount or a quantity is only one the Owner typed
//! (W7), a garden, a trip or an item only one exact match (W8), and nothing is saved here (W1).
//! One open garden or trip is chosen by itself; two or more are asked ("کون سا باغ؟"). A name that
//! matches none is never replaced by the only open one: the card asks.
//!
//! Money is not worked out here. Each partner's part, the cash after and the closing split come from
//! the screen's own preview, which the card calls with its boxes (W10).
//!
//! Example (E2E-81): "نیا باغ شاہ پور 50000 کا" opens a new garden card with the name, the rent
//! 50000 and the question عام حصے or اپنے حصے; "الف 60 دکان سے، ب 40 اپنی جیب سے" then fills the
//! partners' rows, and ج is 0.

use mandi_services::core::arrivals::{ArrivalStateFilter, ArrivalStatus, ArrivalsListInput};
use mandi_services::core::error::{ErrorCode, ErrorValue, FieldError};
use mandi_services::core::gardens::GardensListInput;
use mandi_services::core::masters::{MasterKind, MasterRow};
use mandi_services::core::purchases::{PurchaseStateFilter, PurchaseStatus, PurchasesListInput};
use mandi_services::core::search::SearchScope;
use mandi_services::core::trips::TripsListInput;
use mandi_services::core::validate;
use mandi_services::core::ventures::{MoneySource, VenturePartnerRow, VentureStatus};
use mandi_services::{ServiceError, gardens, masters, purchases, trips};

use super::engine::{
    Found, Read, answer_name, apply_choice, find_partner, found_of, has_urdu, name_words,
    plain_option, put_found, set_name,
};
use super::hear::{self, Intent, LineWords, PartnerWords, Request, VentureWords};
use super::keys::{self, FieldKind, FieldSpec};
use super::resolve;
use super::state::CardState;
use super::{DraftAction, DraftField, FieldSource};
use crate::answer::AnswerOption;
use crate::run::Run;

/// The most lines of a خریداری or of مال آیا card [A].
pub const VENTURE_MAX_LINES: usize = 10;
/// The most rows asked of a list of gardens, trips or goods.
const LIST_ROWS: u32 = 100;

/// True for a card of باغات or مارکیٹ سفر.
#[must_use]
pub(super) fn is_venture(action: DraftAction) -> bool {
    matches!(
        action,
        DraftAction::GardenNew
            | DraftAction::GardenInstallment
            | DraftAction::GardenCost
            | DraftAction::GardenOtherSale
            | DraftAction::GardenArrival
            | DraftAction::GardenClose
            | DraftAction::TripNew
            | DraftAction::TripPurchase
            | DraftAction::TripCost
            | DraftAction::TripOtherSale
            | DraftAction::TripWriteOff
    )
}

pub(super) fn is_new(action: DraftAction) -> bool {
    matches!(action, DraftAction::GardenNew | DraftAction::TripNew)
}

/// The box that holds the garden or the trip of an entry card, if it has one.
#[must_use]
pub(super) fn venture_box(action: DraftAction) -> Option<&'static str> {
    match action {
        DraftAction::GardenInstallment
        | DraftAction::GardenCost
        | DraftAction::GardenOtherSale
        | DraftAction::GardenArrival
        | DraftAction::GardenClose => Some("garden"),
        DraftAction::TripPurchase | DraftAction::TripCost | DraftAction::TripOtherSale => {
            Some("trip")
        }
        _ => None,
    }
}

/// The box that holds the line of goods, if the card has one.
fn goods_box(action: DraftAction) -> Option<&'static str> {
    match action {
        DraftAction::GardenOtherSale => Some("arrival"),
        DraftAction::TripOtherSale | DraftAction::TripWriteOff => Some("purchase"),
        _ => None,
    }
}

/// The id in a record box (`g7` is 7).
fn id_in(card: &CardState, key: &str) -> Option<i64> {
    card.text(key).get(1..)?.parse().ok()
}

/// The garden or the trip the card names, for the warnings of the books.
#[must_use]
pub(super) fn venture_id(card: &CardState) -> Option<i64> {
    id_in(card, venture_box(card.action)?)
}

// ---- the gardens, the trips and the goods ------------------------------------------------------

/// A garden or trip.
pub(super) struct Venture {
    pub(super) id: i64,
    pub(super) number: i64,
    pub(super) date: String,
    pub(super) open: bool,
    pub(super) name_ur: String,
    pub(super) name_en: String,
    pub(super) code: String,
    market: String,
    partners: Vec<VenturePartnerRow>,
}

pub(super) fn open_ventures(run: &Run<'_>, garden: bool) -> Result<Vec<Venture>, ServiceError> {
    ventures(run, garden, Some(VentureStatus::Open))
}

/// The gardens or the market trips with this status; `None` is every one (an edit may name a closed
/// one, and is then told why it cannot change).
pub(super) fn ventures(
    run: &Run<'_>,
    garden: bool,
    status: Option<VentureStatus>,
) -> Result<Vec<Venture>, ServiceError> {
    if garden {
        let list = gardens::list(
            &run.snap,
            &GardensListInput {
                status,
                limit: LIST_ROWS,
                ..GardensListInput::default()
            },
        )?;
        Ok(list
            .rows
            .into_iter()
            .map(|g| Venture {
                id: g.id,
                number: g.number,
                date: g.entry_date,
                open: g.status == VentureStatus::Open,
                name_ur: g.name_ur,
                name_en: g.name_en,
                code: g.code,
                market: String::new(),
                partners: g.partners,
            })
            .collect())
    } else {
        let list = trips::list(
            &run.snap,
            &TripsListInput {
                status,
                limit: LIST_ROWS,
                ..TripsListInput::default()
            },
        )?;
        Ok(list
            .rows
            .into_iter()
            .map(|t| Venture {
                id: t.id,
                number: t.number,
                date: t.entry_date,
                open: t.status == VentureStatus::Open,
                name_ur: t.name_ur,
                name_en: t.name_en,
                code: t.code,
                market: t.market.unwrap_or_default(),
                partners: t.partners,
            })
            .collect())
    }
}

fn venture_option(garden: bool, venture: &Venture) -> AnswerOption {
    let prefix = if garden { 'g' } else { 'r' };
    plain_option(
        format!("{prefix}{}", venture.id),
        answer_name(&venture.name_ur, &venture.name_en, Some(&venture.code)),
    )
}

/// The words of a venture's names, its market and its code, with each name also written in one
/// piece ("shahpur" for "Shah Pur").
fn own_words(venture: &Venture) -> Vec<String> {
    let mut own: Vec<String> = Vec::new();
    for name in [&venture.name_ur, &venture.name_en, &venture.market] {
        let words: Vec<String> = name_words(name)
            .into_iter()
            .filter(|w| !hear::is_venture_noun(w))
            .collect();
        if words.len() > 1 {
            own.push(words.concat());
        }
        own.extend(words);
    }
    // "pump wale bagh" is the garden "Pump Wala Bagh": wala, wale, wali and walay are one word.
    const WALA: [&str; 7] = ["wala", "wale", "wali", "walay", "والا", "والے", "والی"];
    if own.iter().any(|w| WALA.contains(&w.as_str())) {
        own.extend(WALA.map(str::to_owned));
    }
    own.push(venture.code.clone());
    own
}

/// True when a typed word is the start of one of the venture's words.
pub(super) fn names_it(venture: &Venture, word: &str) -> bool {
    own_words(venture).iter().any(|w| w.starts_with(word))
}

/// The words typed that name some venture of the list, and the others.
pub(super) fn split_names(all: &[Venture], names: &[String]) -> (Vec<String>, Vec<String>) {
    let mut said = Vec::new();
    let mut rest = Vec::new();
    for name in names {
        let words = name_words(name);
        let some = !words.is_empty() && all.iter().any(|v| words.iter().all(|w| names_it(v, w)));
        if some {
            said.extend(words);
        } else {
            rest.push(name.clone());
        }
    }
    (said, rest)
}

/// A line of goods a sale in another shop or a write-off can take from.
struct Goods {
    key: String,
    item_ur: String,
    item_en: String,
    date: String,
    left: i64,
    shop: Option<String>,
}

/// The lines of goods of the card: for a sale in another shop only those with goods left for another
/// shop (PRD FR-12.41), for a write-off every trip purchase with goods left.
fn goods(run: &Run<'_>, card: &CardState) -> Result<Vec<Goods>, ServiceError> {
    match card.action {
        DraftAction::GardenOtherSale => {
            let Some(garden) = id_in(card, "garden") else {
                return Ok(Vec::new());
            };
            let list = gardens::arrivals::list(
                &run.snap,
                &ArrivalsListInput {
                    garden_id: Some(garden),
                    state: Some(ArrivalStateFilter::InStock),
                    limit: LIST_ROWS,
                    ..ArrivalsListInput::default()
                },
            )?;
            Ok(list
                .rows
                .into_iter()
                .filter(|a| a.status == ArrivalStatus::Saved && a.qty_other_left > 0)
                .map(|a| Goods {
                    key: format!("v{}", a.id),
                    item_ur: a.item.name_ur,
                    item_en: a.item.name_en,
                    date: a.entry_date,
                    left: a.qty_other_left,
                    shop: a.shop_name,
                })
                .collect())
        }
        DraftAction::TripOtherSale | DraftAction::TripWriteOff => {
            let write_off = card.action == DraftAction::TripWriteOff;
            let trip = id_in(card, "trip");
            if !write_off && trip.is_none() {
                return Ok(Vec::new());
            }
            let list = purchases::list(
                &run.snap,
                &PurchasesListInput {
                    trip_id: trip,
                    state: Some(PurchaseStateFilter::InStock),
                    limit: LIST_ROWS,
                    ..PurchasesListInput::default()
                },
            )?;
            Ok(list
                .rows
                .into_iter()
                .filter(|p| p.status == PurchaseStatus::Saved)
                .filter_map(|p| {
                    let left = if write_off {
                        p.qty_left
                    } else {
                        p.qty_other_left
                    };
                    (left > 0).then(|| Goods {
                        key: format!("u{}", p.id),
                        item_ur: p.item.name_ur,
                        item_en: p.item.name_en,
                        date: p.entry_date,
                        left,
                        shop: p.shop_name,
                    })
                })
                .collect())
        }
        _ => Ok(Vec::new()),
    }
}

fn goods_option(goods: &Goods) -> AnswerOption {
    let mut option = plain_option(
        goods.key.clone(),
        answer_name(&goods.item_ur, &goods.item_en, None),
    );
    option.date = Some(goods.date.clone());
    option.qty = Some(goods.left);
    option
}

/// The goods whose item every word names.
fn goods_named<'a>(all: &'a [Goods], words: &[String]) -> Vec<&'a Goods> {
    let typed: Vec<String> = words.iter().flat_map(|w| name_words(w)).collect();
    all.iter()
        .filter(|g| {
            let mut own = name_words(&g.item_ur);
            own.extend(name_words(&g.item_en));
            !typed.is_empty()
                && typed
                    .iter()
                    .all(|t| own.iter().any(|w| w.starts_with(t.as_str())))
        })
        .collect()
}

/// True when the card has a line of goods it can sell or write off.
pub(super) fn has_goods(run: &Run<'_>, card: &CardState) -> Result<bool, ServiceError> {
    Ok(!goods(run, card)?.is_empty())
}

/// The open gardens that have goods left for another shop, as buttons.
pub(super) fn gardens_with_goods(
    run: &Run<'_>,
    card: &CardState,
) -> Result<Vec<AnswerOption>, ServiceError> {
    let mut found = Vec::new();
    for venture in open_ventures(run, true)? {
        let option = venture_option(true, &venture);
        let mut probe = card.clone();
        probe.set("garden", &option.key, FieldSource::Card);
        if has_goods(run, &probe)? && found.len() < 5 {
            found.push(option);
        }
    }
    Ok(found)
}

/// A garden with goods that came: its sale in another shop names the line (PRD FR-12.41).
fn has_arrivals(run: &Run<'_>, garden: i64) -> Result<bool, ServiceError> {
    let list = gardens::arrivals::list(
        &run.snap,
        &ArrivalsListInput {
            garden_id: Some(garden),
            limit: 1,
            ..ArrivalsListInput::default()
        },
    )?;
    Ok(list.total_count > 0)
}

// ---- the partners' rows ------------------------------------------------------------------------

/// The number and the part of a partners' row key: `p3_share` is `(3, "share")`.
fn partner_box(key: &str) -> Option<(usize, &str)> {
    let (row, part) = key.strip_prefix('p')?.split_once('_')?;
    let number = row.parse().ok()?;
    matches!(part, "partner" | "share" | "source").then_some((number, part))
}

fn source_word(source: MoneySource) -> &'static str {
    match source {
        MoneySource::Shop => "shop",
        MoneySource::Pocket => "pocket",
    }
}

/// Puts one row for each partner on the card, with who he is and where his part comes from. The
/// card has no row beyond them. The shares of a new garden or trip start empty.
fn set_rows(card: &mut CardState, partners: &[&VenturePartnerRow]) {
    card.fields.retain(|f| partner_box(&f.key).is_none());
    for spec in keys::fields_of(card.action) {
        let Some((number, part)) = partner_box(spec.key) else {
            continue;
        };
        let Some(row) = number.checked_sub(1).and_then(|i| partners.get(i)) else {
            continue;
        };
        let (text, source) = match part {
            "partner" => (format!("s{}", row.partner.id), FieldSource::AppDefault),
            "source" => (source_word(row.source).to_owned(), FieldSource::AppDefault),
            _ => (String::new(), FieldSource::Card),
        };
        card.fields.push(DraftField {
            key: spec.key.to_owned(),
            text,
            source,
            required: spec.required,
            old: None,
        });
    }
}

/// The partners a new garden or trip starts with: the firm's shares for a garden, the last trip's
/// for a trip (PRD FR-12.29).
fn default_partners(
    run: &Run<'_>,
    action: DraftAction,
) -> Result<Vec<VenturePartnerRow>, ServiceError> {
    Ok(if action == DraftAction::GardenNew {
        gardens::defaults(&run.snap)?.partners
    } else {
        trips::defaults(&run.snap)?.partners
    })
}

/// The row of the card that holds a partner (`s4`).
fn row_of(card: &CardState, partner: &str) -> Option<usize> {
    card.fields.iter().find_map(|f| {
        let (number, part) = partner_box(&f.key)?;
        (part == "partner" && f.text == partner).then_some(number)
    })
}

/// "عام حصے" fills every partner's share and source; "اپنے حصے" empties the shares for the Owner to
/// give (PRD FR-12.29). The app never makes a share up for him.
fn apply_shares(run: &Run<'_>, card: &mut CardState, value: &str) -> Result<(), ServiceError> {
    for row in default_partners(run, card.action)? {
        let Some(number) = row_of(card, &format!("s{}", row.partner.id)) else {
            continue;
        };
        let share = format!("p{number}_share");
        if value == "default" {
            card.set(
                &share,
                &hear::percent_text(row.share_bps),
                FieldSource::AppDefault,
            );
        } else {
            card.set(&share, "", FieldSource::Card);
        }
    }
    Ok(())
}

/// "aadha aadha" with no partner named: the firm's two partners, 50 and 50, when it has only two
/// (PRD FR-12.29). With more than two, nothing is made up: the card asks.
fn halves_of(
    run: &Run<'_>,
    card: &CardState,
    said: &VentureWords,
) -> Result<Vec<PartnerWords>, ServiceError> {
    if !said.halves || !said.partners.is_empty() {
        return Ok(Vec::new());
    }
    let firm = default_partners(run, card.action)?;
    Ok(match firm.as_slice() {
        [a, b] => [a, b]
            .into_iter()
            .map(|row| PartnerWords {
                key: format!("s{}", row.partner.id),
                share: Some("50".to_owned()),
                source: None,
            })
            .collect(),
        _ => Vec::new(),
    })
}

/// No shares said: a new garden or trip takes the default shares (the last trip's, or the firm's),
/// filled and shown on the card, with no question (PRD FR-12.29, FR-7.98). The Owner changes them
/// if he wants.
///
/// # Errors
/// A database error of the read of the defaults.
pub(super) fn take_default_shares(run: &Run<'_>, card: &mut CardState) -> Result<(), ServiceError> {
    if is_new(card.action) && card.text("shares").is_empty() {
        card.set("shares", "default", FieldSource::AppDefault);
        apply_shares(run, card, "default")?;
    }
    Ok(())
}

/// Keeps the sources the words gave for partners; a later word for the same partner replaces it.
fn remember_sources(card: &mut CardState, said: &[PartnerWords]) {
    for partner in said {
        if let Some(source) = partner.source {
            card.sources.retain(|(key, _)| *key != partner.key);
            card.sources.push((partner.key.clone(), source));
        }
    }
}

/// Puts the remembered sources on the rows of their partners (PRD FR-12.31).
fn apply_sources(card: &mut CardState) {
    for (partner, source) in card.sources.clone() {
        if let Some(number) = row_of(card, &partner) {
            card.set(&format!("p{number}_source"), source, FieldSource::Question);
        }
    }
}

/// The shares the Owner's words give. Once they come to 100%, a partner he did not name is not in
/// it: 0% (PRD FR-12.29), shown and changeable.
fn apply_partner_words(card: &mut CardState, said: &[PartnerWords]) {
    if said.iter().any(|p| p.share.is_some()) && card.text("shares") != "custom" {
        card.set("shares", "custom", FieldSource::Question);
        let rows: Vec<String> = card
            .fields
            .iter()
            .filter(|f| partner_box(&f.key).is_some_and(|(_, part)| part == "share"))
            .map(|f| f.key.clone())
            .collect();
        for key in rows {
            card.set(&key, "", FieldSource::Card);
        }
    }
    for partner in said {
        let Some(number) = row_of(card, &partner.key) else {
            continue;
        };
        if let Some(share) = &partner.share {
            card.set(&format!("p{number}_share"), share, FieldSource::Question);
        }
        if let Some(source) = partner.source {
            card.set(&format!("p{number}_source"), source, FieldSource::Question);
        }
    }
    let total = card
        .fields
        .iter()
        .filter(|f| partner_box(&f.key).is_some_and(|(_, part)| part == "share"))
        .filter_map(|f| validate::percent("share", &f.text).ok())
        .try_fold(0_i32, |sum, bps| sum.checked_add(bps.get()));
    if card.text("shares") == "custom" && total == Some(10_000) {
        let empty: Vec<String> = card
            .fields
            .iter()
            .filter(|f| partner_box(&f.key).is_some_and(|(_, part)| part == "share"))
            .filter(|f| f.text.is_empty())
            .map(|f| f.key.clone())
            .collect();
        for key in empty {
            card.set(&key, "0", FieldSource::AppDefault);
        }
    }
}

// ---- keeping the card in step ------------------------------------------------------------------

/// After the garden or the trip is chosen: the rows of its partners with their own sources, and no
/// line of goods or shop of another one.
fn on_venture(run: &Run<'_>, card: &mut CardState) -> Result<(), ServiceError> {
    let Some(key) = venture_box(card.action) else {
        return Ok(());
    };
    let chosen = id_in(card, key);
    let all = open_ventures(run, key == "garden")?;
    let partners: Vec<&VenturePartnerRow> = all
        .iter()
        .find(|v| Some(v.id) == chosen)
        .map(|v| v.partners.iter().filter(|p| p.share_bps > 0).collect())
        .unwrap_or_default();
    set_rows(card, &partners);
    apply_sources(card);
    if let Some(line) = goods_box(card.action) {
        let fits = goods(run, card)?.iter().any(|g| g.key == card.text(line));
        if !fits && !card.text(line).is_empty() {
            card.set(line, "", FieldSource::Card);
        }
    }
    Ok(())
}

/// What follows from the boxes: the boxes the books make compulsory, the only line of goods and its
/// shop, and the packing of an item.
fn refresh(run: &Run<'_>, card: &mut CardState) -> Result<(), ServiceError> {
    // A freight he said but the app could not read stays asked: the mark ends only when a figure
    // (0 for no freight) is in the box (`hold_to_words`). So does a labour he said that no box
    // holds: it is asked while its box is empty and never dropped.
    card.needs.retain(|key| {
        key == "freight" || key.ends_with("_freight") || key == "labour" || key.ends_with("_labour")
    });
    match card.action {
        DraftAction::GardenArrival | DraftAction::TripPurchase => {
            let items = masters::list(&run.snap, MasterKind::Item, false)?;
            for n in 1..=VENTURE_MAX_LINES {
                let Some(id) = id_in(card, &format!("l{n}_item")) else {
                    continue;
                };
                let Some(item) = items.iter().find_map(|row| match row {
                    MasterRow::Item(item) if item.id == id => Some(item),
                    _ => None,
                }) else {
                    continue;
                };
                let packing = format!("l{n}_packing");
                if card.text(&packing).is_empty()
                    && let Some(default) = item.default_packing_id
                {
                    card.set(&packing, &format!("p{default}"), FieldSource::AppDefault);
                }
                if item.sold_by == "weight" {
                    card.needs.push(format!("l{n}_weight"));
                }
            }
        }
        DraftAction::GardenOtherSale => {
            if let Some(garden) = id_in(card, "garden")
                && has_arrivals(run, garden)?
            {
                card.needs.push("arrival".to_owned());
            }
        }
        _ => {}
    }
    let Some(line) = goods_box(card.action) else {
        return Ok(());
    };
    let all = goods(run, card)?;
    if card.text(line).is_empty()
        && card.offered.is_none()
        && let [only] = all.as_slice()
    {
        card.set(line, &only.key, FieldSource::AppDefault);
    }
    // The shop typed on the line fills the shop box (PRD FR-12.41), unless the Owner typed one.
    if card.has("shop")
        && let Some(chosen) = all.iter().find(|g| g.key == card.text(line))
    {
        let own = card
            .fields
            .iter()
            .any(|f| f.key == "shop" && !f.text.is_empty() && f.source != FieldSource::AppDefault);
        if !own {
            card.set(
                "shop",
                chosen.shop.as_deref().unwrap_or_default(),
                FieldSource::AppDefault,
            );
        }
    }
    Ok(())
}

/// Before a new card is shown: the partners of a new garden or trip, the only open garden or trip
/// (two or more are buttons), and everything that follows.
///
/// # Errors
/// A database error of a list.
pub(super) fn prepare(run: &Run<'_>, card: &mut CardState) -> Result<(), ServiceError> {
    if !is_venture(card.action) {
        return Ok(());
    }
    if is_new(card.action) {
        if card.text("p1_partner").is_empty() {
            let partners = default_partners(run, card.action)?;
            set_rows(card, &partners.iter().collect::<Vec<_>>());
        }
    } else if let Some(key) = venture_box(card.action) {
        let garden = key == "garden";
        // A name he gave that matched none is "not found": the only open one is never taken for it.
        let named_none = card.not_found.as_ref().is_some_and(|(k, _)| k == key);
        if card.text(key).is_empty() && card.offered.is_none() && !named_none {
            let all = open_ventures(run, garden)?;
            let options = all.iter().map(|v| venture_option(garden, v)).collect();
            put_found(card, key, found_of(options), FieldSource::AppDefault);
        }
        if card.text("p1_partner").is_empty() {
            on_venture(run, card)?;
        }
    }
    refresh(run, card)
}

/// After a record box got its text.
///
/// # Errors
/// A database error of a list.
pub(super) fn after_record(
    run: &Run<'_>,
    card: &mut CardState,
    key: &str,
) -> Result<(), ServiceError> {
    if venture_box(card.action) == Some(key) {
        on_venture(run, card)?;
    }
    refresh(run, card)
}

/// After a fixed word of a choice box was chosen.
pub(super) fn after_choice(run: &Run<'_>, card: &mut CardState, key: &str, value: &str) {
    if key == "shares" {
        // A read that fails leaves the shares as they are: the preview says they are not 100%.
        let _ = apply_shares(run, card, value);
    }
}

/// The buttons of the box the card asks about: the open gardens or trips, or the lines of goods.
pub(super) fn options_of(run: &Run<'_>, card: &CardState) -> Vec<AnswerOption> {
    let Some(first) = card.missing().into_iter().next() else {
        return Vec::new();
    };
    let mut options: Vec<AnswerOption> = if venture_box(card.action) == Some(first.as_str()) {
        let garden = first == "garden";
        open_ventures(run, garden)
            .unwrap_or_default()
            .iter()
            .map(|v| venture_option(garden, v))
            .collect()
    } else if goods_box(card.action) == Some(first.as_str()) {
        goods(run, card)
            .unwrap_or_default()
            .iter()
            .map(goods_option)
            .collect()
    } else {
        Vec::new()
    };
    options.truncate(5);
    options
}

/// What the card says when there is nothing to choose: no open garden or trip, or no goods the entry
/// could take.
pub(super) fn warnings(run: &Run<'_>, card: &CardState) -> Vec<FieldError> {
    let mut out = Vec::new();
    if let Some(key) = venture_box(card.action)
        && card.text(key).is_empty()
        && open_ventures(run, key == "garden").is_ok_and(|all| all.is_empty())
    {
        out.push(FieldError::new(ErrorCode::ErrNotFound, key));
    }
    let Some(line) = goods_box(card.action) else {
        return out;
    };
    if card.text(line).is_empty() && goods(run, card).is_ok_and(|all| all.is_empty()) {
        if card.action == DraftAction::TripWriteOff {
            out.push(FieldError::new(ErrorCode::ErrNotFound, line));
        } else if venture_id(card).is_some()
            && card.spec(line).is_some_and(|spec| card.required_now(spec))
        {
            out.push(
                FieldError::new(ErrorCode::ErrQtyExceedsOtherShop, "qty")
                    .with("remaining", ErrorValue::Number(0)),
            );
        }
    }
    out
}

// ---- reading an answer -------------------------------------------------------------------------

/// A typed answer to a box of a garden or trip card that the other cards do not have: the garden,
/// the trip, a line of goods, a share or a source. `None` for any other box.
///
/// # Errors
/// A database error of a list.
pub(super) fn read_into(
    run: &Run<'_>,
    card: &mut CardState,
    spec: &FieldSpec,
    typed: &str,
) -> Result<Option<Read>, ServiceError> {
    if !is_venture(card.action) {
        return Ok(None);
    }
    let key = spec.key;
    let words: Vec<String> = name_words(&hear::strip_numbers(typed))
        .into_iter()
        .filter(|w| !hear::is_venture_noun(w))
        .collect();
    match spec.kind {
        FieldKind::Garden | FieldKind::Trip => {
            let garden = spec.kind == FieldKind::Garden;
            let all = open_ventures(run, garden)?;
            // A code is digits, which `strip_numbers` takes out: it is read as typed.
            let by_code = all.iter().find(|v| v.code == typed.trim());
            let options: Vec<AnswerOption> = match by_code {
                Some(v) => vec![venture_option(garden, v)],
                None => all
                    .iter()
                    .filter(|v| !words.is_empty() && words.iter().all(|w| names_it(v, w)))
                    .map(|v| venture_option(garden, v))
                    .collect(),
            };
            Ok(Some(take(run, card, key, options)?))
        }
        FieldKind::GardenGoods | FieldKind::TripGoods => {
            let all = goods(run, card)?;
            let options = goods_named(&all, &words)
                .into_iter()
                .map(goods_option)
                .collect();
            Ok(Some(take(run, card, key, options)?))
        }
        _ if key == "shares" => Ok(Some(match hear::shares_choice(typed) {
            Some(word) if apply_choice(run, card, key, word) => Read::Filled,
            _ => Read::Unreadable,
        })),
        _ => match partner_box(key) {
            Some((_, "share")) => {
                let share = hear::share_of(typed);
                Ok(Some(match share {
                    Some(share) => {
                        card.set(key, &share, FieldSource::Question);
                        Read::Filled
                    }
                    None => Read::Unreadable,
                }))
            }
            Some((_, "source")) => Ok(Some(match hear::source_choice(typed) {
                Some(word) => {
                    card.set(key, word, FieldSource::Question);
                    Read::Filled
                }
                None => Read::Unreadable,
            })),
            _ => Ok(None),
        },
    }
}

/// The records a typed answer found for a garden, trip or goods box. None at all is no answer to
/// the card (it is not "this name is not in the accounts").
fn take(
    run: &Run<'_>,
    card: &mut CardState,
    key: &str,
    options: Vec<AnswerOption>,
) -> Result<Read, ServiceError> {
    if options.is_empty() {
        return Ok(Read::Unreadable);
    }
    let read = put_found(card, key, found_of(options), FieldSource::Question);
    if matches!(read, Read::Filled) {
        after_record(run, card, key)?;
    }
    Ok(read)
}

fn partner_of<'a>(run: &'a Run<'_>) -> impl Fn(&str) -> Option<String> + 'a {
    |word: &str| match find_partner(run, word) {
        Found::One(key) => Some(key),
        _ => None,
    }
}

/// A chat message on an open card that names partners with their shares or sources ("الف 60 دکان
/// سے، ب 40 اپنی جیب سے" on a new garden, "ب جیب سے" on a قسط). `None` when it names none.
pub(super) fn chat(run: &Run<'_>, card: &mut CardState, text: &str) -> Option<Read> {
    if !(is_new(card.action) || hear::takes_sources(card.action))
        || hear::reads_like_a_question(text)
    {
        return None;
    }
    let said = hear::parse_ventures(text, card.action, &partner_of(run));
    // "aadha aadha" typed on an open card, with no partner named, is the firm's two.
    let halves = if is_new(card.action) {
        halves_of(run, card, &said).ok()?
    } else {
        Vec::new()
    };
    if said.partners.is_empty() && halves.is_empty() {
        return None;
    }
    if is_new(card.action) {
        if halves.is_empty() {
            apply_partner_words(card, &said.partners);
        } else {
            apply_partner_words(card, &halves);
        }
    } else {
        remember_sources(card, &said.partners);
        apply_sources(card);
    }
    Some(Read::Filled)
}

/// A new garden is called "<name> باغ" when the words do not say باغ already.
pub(super) fn garden_name(name: &str) -> String {
    if name_words(name).iter().any(|w| hear::is_venture_noun(w)) {
        return name.to_owned();
    }
    let noun = if has_urdu(name) { "باغ" } else { "bagh" };
    format!("{name} {noun}")
}

/// Plan 114 W1 and W2 for the cards of باغات and مارکیٹ سفر: the app's own reader takes the message
/// only when its names are open gardens or trips and its items are items of the books. A new garden's
/// or trip's name is never made from the words left over.
pub(super) fn explains(run: &Run<'_>, request: &Request) -> Result<bool, ServiceError> {
    let Intent::Direct(action) = request.intent else {
        return Ok(true);
    };
    let said = hear::parse_ventures(typed_of(request), action, &partner_of(run));
    if matches!(action, DraftAction::GardenNew | DraftAction::TripNew) {
        return Ok(said.names.is_empty());
    }
    // The words of the open gardens and trips, whole and in one piece ("shahpur"), and their codes.
    let mut own: Vec<String> = Vec::new();
    for venture in open_ventures(run, true)?
        .iter()
        .chain(open_ventures(run, false)?.iter())
    {
        for name in [&venture.name_ur, &venture.name_en] {
            let words: Vec<String> = name_words(name)
                .into_iter()
                .filter(|w| !hear::is_venture_noun(w))
                .collect();
            own.push(words.concat());
            own.extend(words);
        }
        own.push(venture.code.clone());
    }
    // The words of the lines of a خریداری or of مال آیا are items.
    let uses_lines = matches!(
        action,
        DraftAction::TripPurchase | DraftAction::GardenArrival
    );
    let items: Vec<&String> = said
        .lines
        .iter()
        .filter(|_| uses_lines)
        .flat_map(|line| &line.names)
        .filter(|word| !hear::says_nothing(word))
        .collect();
    let of_items: Vec<String> = items.iter().flat_map(|name| name_words(name)).collect();
    let placed = |word: &String| own.contains(word) || of_items.contains(word);
    if said
        .names
        .iter()
        .any(|name| !hear::says_nothing(name) && !name_words(name).iter().all(&placed))
    {
        return Ok(false);
    }
    for word in items {
        if matches!(
            resolve::find_in_scope(run, SearchScope::Item, 'i', word)?,
            Found::Nothing
        ) {
            return Ok(false);
        }
    }
    Ok(true)
}

/// False for words that say "qist" about someone who is no garden ("akram ne qist 5000 di" is not
/// a garden's قسط): no card is opened for them, so money coming in is never taken for money paid.
///
/// # Errors
/// A database error of the gardens list.
pub(super) fn fits_the_books(run: &Run<'_>, request: &Request) -> Result<bool, ServiceError> {
    if !matches!(
        request.intent,
        Intent::Direct(DraftAction::GardenInstallment)
    ) {
        return Ok(true);
    }
    let typed = typed_of(request);
    // "qist 5000 mili" is money received: never a garden's قسط, which pays money out.
    if hear::says_money_came(typed) {
        return Ok(false);
    }
    if hear::names_a_venture(typed) {
        return Ok(true);
    }
    let said = hear::parse_ventures(typed, DraftAction::GardenInstallment, &partner_of(run));
    if said.names.is_empty() {
        return Ok(true);
    }
    // Without the word باغ the garden's whole name must be said: "shah" alone is a man, not the
    // garden Shah Pur. And "shah pur wale ne" is a payer.
    let all = open_ventures(run, true)?;
    let said_words: Vec<String> = said.names.iter().flat_map(|n| name_words(n)).collect();
    let payer = said.names.iter().any(|name| {
        let of_a_garden = name_words(name)
            .iter()
            .all(|w| all.iter().any(|v| own_words(v).contains(w)));
        of_a_garden && hear::says_paid_by(typed, name)
    });
    Ok(!payer && all.iter().any(|v| says_whole_name(v, &said_words)))
}

/// True when the words hold one of the garden's names whole (every word, or written in one piece),
/// or its code.
fn says_whole_name(venture: &Venture, said: &[String]) -> bool {
    said.contains(&venture.code)
        || [&venture.name_ur, &venture.name_en]
            .into_iter()
            .any(|name| {
                let words: Vec<String> = name_words(name)
                    .into_iter()
                    .filter(|w| !hear::is_venture_noun(w))
                    .collect();
                !words.is_empty()
                    && (words.iter().all(|w| said.contains(w)) || said.contains(&words.concat()))
            })
}

/// The message of a garden or trip request as typed.
fn typed_of(request: &Request) -> &str {
    request
        .extras
        .iter()
        .find(|(key, _)| *key == "typed")
        .map_or("", |(_, text)| text.as_str())
}

// ---- a new request -----------------------------------------------------------------------------

/// The one money number of the words, if there is exactly one: two numbers are no amount (W7).
fn one_money(said: &VentureWords) -> Option<&str> {
    match said.money.as_slice() {
        [one] => Some(one.as_str()),
        _ => None,
    }
}

fn say(card: &mut CardState, key: &str, text: Option<&str>) {
    if let Some(text) = text.filter(|t| !t.is_empty()) {
        card.set(key, text, FieldSource::Question);
    }
}

/// The garden or the trip the words name. Words that name none never let the only open one be
/// chosen by itself: the card asks. Gives the words that are not its name.
fn choose_venture(
    run: &Run<'_>,
    card: &mut CardState,
    names: &[String],
    rest_is_a_name: bool,
) -> Result<Vec<String>, ServiceError> {
    let Some(key) = venture_box(card.action) else {
        return Ok(names.to_vec());
    };
    let garden = key == "garden";
    let all = open_ventures(run, garden)?;
    let (said, rest) = split_names(&all, names);
    let candidates: Vec<&Venture> = all
        .iter()
        .filter(|v| !said.is_empty() && said.iter().all(|w| names_it(v, w)))
        .collect();
    if candidates.is_empty() {
        let unknown = !said.is_empty() || (rest_is_a_name && !rest.is_empty());
        if unknown && !all.is_empty() {
            let options: Vec<AnswerOption> = all
                .iter()
                .take(5)
                .map(|v| venture_option(garden, v))
                .collect();
            card.offered = Some((key.to_owned(), options));
        }
    } else {
        let options = candidates
            .iter()
            .map(|v| venture_option(garden, v))
            .collect();
        put_found(card, key, found_of(options), FieldSource::Question);
        on_venture(run, card)?;
    }
    Ok(rest)
}

/// A name the Owner gave that is no open garden or trip: the box is left empty and asks. The only
/// open one is never taken for it (plan 114 W8). "باغ" alone is no name.
pub(super) fn unknown_venture(
    run: &Run<'_>,
    card: &mut CardState,
    key: &str,
    typed: &str,
) -> Result<(), ServiceError> {
    let names_one = name_words(&hear::strip_numbers(typed))
        .iter()
        .any(|w| !hear::is_venture_noun(w));
    if venture_box(card.action) != Some(key) || !names_one {
        return Ok(());
    }
    let garden = key == "garden";
    // Only a name close to what he typed is offered: an unrelated open one ("Pump" for "shah pur")
    // is no help and may be taken by mistake (plan 114 G15).
    let typed_words: Vec<String> = name_words(&hear::strip_numbers(typed))
        .into_iter()
        .filter(|w| !hear::is_venture_noun(w))
        .collect();
    let options: Vec<AnswerOption> = open_ventures(run, garden)?
        .iter()
        .filter(|v| super::close::gap(&typed_words, &own_words(v)).is_some())
        .take(5)
        .map(|v| venture_option(garden, v))
        .collect();
    card.set(key, "", FieldSource::Card);
    card.not_found = Some((key.to_owned(), hear::strip_numbers(typed)));
    card.offered = (!options.is_empty()).then(|| (key.to_owned(), options));
    on_venture(run, card)
}

/// True when a word beside "باغ" or "سفر" is no item: it names a garden or a trip, so one that
/// matches none must not be replaced by the only open one.
fn names_another(run: &Run<'_>, said: &VentureWords) -> Result<bool, ServiceError> {
    for word in &said.beside_noun {
        if matches!(
            resolve::find_in_scope(run, SearchScope::Item, 'i', word)?,
            Found::Nothing
        ) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// The item and the other boxes of each line of a خریداری or of مال آیا.
fn fill_lines(
    run: &Run<'_>,
    card: &mut CardState,
    lines: &[LineWords],
) -> Result<(), ServiceError> {
    for (index, line) in lines.iter().take(VENTURE_MAX_LINES).enumerate() {
        let n = index.saturating_add(1);
        for word in &line.names {
            let item = format!("l{n}_item");
            if !card.text(&item).is_empty() {
                break;
            }
            match resolve::find_in_scope(run, SearchScope::Item, 'i', word)? {
                // Not `put_found`: that drops the buttons of a garden or trip still to be asked,
                // and the only open one would then be taken for a name that matched none.
                Found::One(record) => {
                    card.set(&item, &record, FieldSource::Question);
                }
                found @ Found::Many(_) if card.offered.is_none() => {
                    put_found(card, &item, found, FieldSource::Question);
                }
                _ => {}
            }
        }
        if let Some(packing) = &line.packing
            && let Found::One(key) =
                resolve::find_in_scope(run, SearchScope::Packing, 'p', packing)?
        {
            card.set(&format!("l{n}_packing"), &key, FieldSource::Question);
        }
        for (part, value) in [
            ("qty", &line.qty),
            ("rate", &line.rate),
            ("weight", &line.weight),
            ("freight", &line.freight),
            ("labour", &line.labour),
        ] {
            say(card, &format!("l{n}_{part}"), value.as_deref());
        }
    }
    Ok(())
}

/// A request for a garden or a trip fills its card with what the words say.
///
/// # Errors
/// A database error of a search or a list.
pub(super) fn fill(
    run: &Run<'_>,
    card: &mut CardState,
    request: &Request,
) -> Result<(), ServiceError> {
    let said = hear::parse_ventures(typed_of(request), card.action, &partner_of(run));
    if hear::takes_sources(card.action) {
        remember_sources(card, &said.partners);
    }
    match card.action {
        DraftAction::GardenNew => {
            prepare(run, card)?;
            if !said.names.is_empty() {
                set_name(run, card, &garden_name(&said.names.join(" ")));
            }
            say(
                card,
                "rent",
                said.rent.as_deref().or_else(|| one_money(&said)),
            );
            say(card, "paid_now", said.paid_now.as_deref());
        }
        DraftAction::TripNew => {
            prepare(run, card)?;
            say(card, "market", Some(&said.names.join(" ")));
        }
        DraftAction::GardenInstallment | DraftAction::GardenCost | DraftAction::TripCost => {
            choose_venture(run, card, &said.names, true)?;
            say(card, "amount", one_money(&said));
            say(card, "reason", Some(&said.reason.join(" ")));
        }
        DraftAction::GardenClose => {
            choose_venture(run, card, &said.names, true)?;
        }
        DraftAction::GardenOtherSale | DraftAction::TripOtherSale => {
            let another = names_another(run, &said)?;
            let rest = choose_venture(run, card, &said.names, another)?;
            say(card, "qty", said.qty.as_deref());
            say(card, "amount", one_money(&said));
            prepare(run, card)?;
            choose_goods(run, card, &rest)?;
        }
        DraftAction::TripWriteOff => {
            // "5 nag kharab" and "5 kharab": the pieces. A sum of money is never read as them.
            say(card, "qty", said.qty.as_deref());
            say(card, "reason", Some(&said.reason.join(" ")));
            choose_goods(run, card, &said.names)?;
        }
        DraftAction::GardenArrival | DraftAction::TripPurchase => {
            let another = names_another(run, &said)?;
            let rest = choose_venture(run, card, &said.names, another)?;
            let mut lines = said.lines.clone();
            // "bagh se aam aaya": an item with no number still starts the first line.
            if lines.is_empty() && !rest.is_empty() {
                lines.push(LineWords::named(rest));
            }
            fill_lines(run, card, &lines)?;
        }
        _ => {}
    }
    if is_new(card.action) {
        let halves = halves_of(run, card, &said)?;
        if !halves.is_empty() {
            apply_partner_words(card, &halves);
        } else if said.partners.is_empty() {
            if let Some(word) = said.shares {
                apply_choice(run, card, "shares", word);
                card.set("shares", word, FieldSource::Question);
            }
        } else {
            apply_partner_words(card, &said.partners);
        }
        take_default_shares(run, card)?;
    }
    // Freight and the total of a sale stay only when he said them in a sure form.
    hear::hold_to_words(card, typed_of(request));
    Ok(())
}

/// The line of goods the words name by its item.
fn choose_goods(run: &Run<'_>, card: &mut CardState, words: &[String]) -> Result<(), ServiceError> {
    let Some(key) = goods_box(card.action) else {
        return Ok(());
    };
    let all = goods(run, card)?;
    let named = goods_named(&all, words);
    if !named.is_empty() {
        let options = named.into_iter().map(goods_option).collect();
        put_found(card, key, found_of(options), FieldSource::Question);
        refresh(run, card)?;
    }
    Ok(())
}
