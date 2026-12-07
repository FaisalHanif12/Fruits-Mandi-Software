//! What the cards of Phase B do beyond Phase A (plan 113 T4): filling a card from the words of a
//! request, the lines of a جنرل, a پھل from its words, the rule combinations, the code each list
//! suggests, and where a name that is not in the books is added.
//!
//! The rules are the same as Phase A: an amount or a number is only one the Owner typed (W7), a record
//! only one exact match of the search (W8), and nothing is saved here (W1).
//!
//! Example: "city add karo lahore" fills a city card with the names لاہور and Lahore and the next
//! free code; "journal entry: akram 5000 banam, cash 5000 jama" fills the first two lines.

use mandi_services::core::masters::MasterKind;
use mandi_services::core::money::Paisa;
use mandi_services::core::rules::{
    ChargeMethod, ChargeSide, ChargeType, charge_allowed, method_allowed,
};
use mandi_services::core::search::SearchScope;
use mandi_services::core::vouchers::{OpenBillsInput, OpenPayablesInput};
use mandi_services::{ServiceError, masters, vouchers};

use super::engine::{Found, Read, apply_choice, find_account, find_partner, put_found, set_name};
use super::hear::{GeneralLine, Request};
use super::keys;
use super::phase_c;
use super::resolve;
use super::state::CardState;
use super::{DraftAction, FieldSource};
use crate::answer::EntryScreen;
use crate::run::Run;

/// The kind of list a master action adds to.
#[must_use]
pub(super) fn master_kind(action: DraftAction) -> Option<MasterKind> {
    Some(match action {
        DraftAction::Item => MasterKind::Item,
        DraftAction::Packing => MasterKind::Packing,
        DraftAction::City => MasterKind::City,
        DraftAction::Store => MasterKind::Store,
        DraftAction::ExpenseHead => MasterKind::ExpenseHead,
        DraftAction::Adda => MasterKind::Adda,
        DraftAction::Marka => MasterKind::Marka,
        DraftAction::Narration => MasterKind::Narration,
        DraftAction::Staff => MasterKind::Staff,
        _ => return None,
    })
}

/// The next free code a new list entry starts with (PRD FR-10.3). Empty for a kind with no code.
pub(super) fn next_code_for(run: &Run<'_>, action: DraftAction) -> Option<String> {
    let kind = master_kind(action)?;
    masters::next_code(&run.snap, kind)
        .ok()
        .filter(|code| !code.is_empty())
}

/// The card that adds the record a voucher waits for (PRD FR-7.94 X1): a new account for a وصولی,
/// ادائیگی or پیشگی, a new person of ادھار رقم for a loan, a new الگ کھاتہ, a new آڑھتی دکان for a پھل.
#[must_use]
pub(super) fn creator_of(voucher: DraftAction) -> Option<DraftAction> {
    match voucher {
        DraftAction::Receipt | DraftAction::Payment | DraftAction::Advance => {
            Some(DraftAction::Account)
        }
        DraftAction::MoneyLent | DraftAction::MoneyLentReturn => Some(DraftAction::MoneyLentPerson),
        DraftAction::KhataOut | DraftAction::KhataIn => Some(DraftAction::Khata),
        DraftAction::Fruit => Some(DraftAction::AgentShop),
        _ => None,
    }
}

/// The box of a voucher that holds the record which may be missing from the books.
#[must_use]
pub(super) fn party_key(action: DraftAction) -> &'static str {
    match action {
        DraftAction::MoneyLent | DraftAction::MoneyLentReturn => "person",
        DraftAction::KhataOut | DraftAction::KhataIn => "khata",
        DraftAction::Fruit => "agent",
        DraftAction::PayableKhataPayment => "khata",
        _ => "party",
    }
}

/// The screen the Owner is sent to when a name is not in the books (the reply `not_found`).
#[must_use]
pub(super) fn route_of(action: DraftAction) -> EntryScreen {
    match creator_of(action) {
        Some(DraftAction::MoneyLentPerson) => EntryScreen::UdharRaqam,
        Some(DraftAction::Khata) => EntryScreen::AlagKhata,
        Some(DraftAction::AgentShop) => EntryScreen::Phal,
        _ => EntryScreen::Account,
    }
}

/// True when the side and the charge of a rule card are allowed together, and the method with them
/// (PRD 11.2). A box that is not filled yet allows anything.
#[must_use]
pub(super) fn rule_combo_ok(card: &CardState) -> bool {
    let side = ChargeSide::parse(card.text("side"));
    let charge = ChargeType::parse(card.text("charge"));
    let method = ChargeMethod::parse(card.text("method"));
    if (!card.text("side").is_empty() && side.is_none())
        || (!card.text("charge").is_empty() && charge.is_none())
        || (!card.text("method").is_empty() && method.is_none())
    {
        return false;
    }
    match (side, charge, method) {
        (Some(s), Some(c), Some(m)) => method_allowed(s, c, m),
        (Some(s), Some(c), None) => charge_allowed(s, c),
        _ => true,
    }
}

/// Puts the fixed words the request gave into their boxes, each through the same check as a button.
/// A word the card does not take, or one that is not allowed (a rule's charge for the other side),
/// is left out, and the card asks for it.
pub(super) fn apply_extras(run: &Run<'_>, card: &mut CardState, request: &Request) {
    // The side and the charge first, so the method is checked against them.
    let order = [
        "side",
        "charge",
        "method",
        "item_group",
        "job",
        "person_type",
        "link",
        "mode",
        "for",
        "source",
    ];
    for key in order {
        for (extra, text) in &request.extras {
            // The word was the Owner's own, so the box says so (it is kept if the card waits).
            if *extra == key && card.has(key) && apply_choice(run, card, key, text) {
                card.set(key, text, FieldSource::Question);
            }
        }
    }
    for (extra, text) in &request.extras {
        if matches!(*extra, "qty" | "rate" | "value") && card.has(extra) {
            card.set(extra, text, FieldSource::Question);
        }
    }
    // A percent typed for a rule is the percent method (PRD 11.2); the words already said so.
}

/// A request of Phase B fills its card. Gives the words of a record the books do not have, for a
/// voucher that needs one, so the engine can keep what was said and offer to make it (X1).
///
/// # Errors
/// A database error of a search.
pub(super) fn fill_direct(
    run: &Run<'_>,
    card: &mut CardState,
    request: &Request,
) -> Result<Option<String>, ServiceError> {
    let words = request.words.join(" ");
    let mut unknown: Option<String> = None;
    match card.action {
        DraftAction::Item
        | DraftAction::Packing
        | DraftAction::City
        | DraftAction::Store
        | DraftAction::ExpenseHead
        | DraftAction::Adda
        | DraftAction::Narration
        | DraftAction::Staff
        | DraftAction::MoneyLentPerson
        | DraftAction::Khata
        | DraftAction::AgentShop => {
            // The kind box of the new-account cards: the request already says it.
            match card.action {
                DraftAction::MoneyLentPerson => {
                    card.set("kind", "money_lent_person", FieldSource::Question);
                }
                DraftAction::Khata => {
                    card.set("kind", "khata", FieldSource::Question);
                }
                _ => {}
            }
            if !words.is_empty() {
                set_name(run, card, &words);
            }
            if let Some(phone) = &request.phone {
                let key = if card.has("phone") { "phone" } else { "phone1" };
                card.set(key, phone, FieldSource::Question);
            }
            apply_extras(run, card, request);
        }
        DraftAction::Marka => {
            if !words.is_empty() {
                card.set("mark_text", &words, FieldSource::Question);
            }
        }
        DraftAction::MoneyLent | DraftAction::MoneyLentReturn => {
            apply_extras(run, card, request);
            if !words.is_empty()
                && let Read::NotFound = put_found(
                    card,
                    "person",
                    resolve::find_lent_person(run, &words)?,
                    FieldSource::Question,
                )
            {
                unknown = Some(words);
            }
        }
        DraftAction::KhataOut | DraftAction::KhataIn => {
            if !words.is_empty()
                && let Read::NotFound = put_found(
                    card,
                    "khata",
                    resolve::find_khata(run, &words)?,
                    FieldSource::Question,
                )
            {
                unknown = Some(words);
            }
        }
        DraftAction::PayableKhataPayment => {
            card.set("kind", "payable_khata", FieldSource::Question);
            if !words.is_empty() {
                put_found(
                    card,
                    "khata",
                    resolve::find_payable_khata(run, &words)?,
                    FieldSource::Question,
                );
            }
        }
        DraftAction::General => fill_general(run, card, &request.lines)?,
        DraftAction::Fruit => unknown = fill_fruit(run, card, request)?,
        DraftAction::CommissionRule => fill_rule(run, card, request)?,
        _ => {}
    }
    Ok(unknown)
}

/// The lines of a جنرل the words gave: the account, the side and the amount of each, up to the
/// ten the card has. An account with two to five matches is asked about; none is left empty.
fn fill_general(
    run: &Run<'_>,
    card: &mut CardState,
    lines: &[GeneralLine],
) -> Result<(), ServiceError> {
    for (index, line) in lines.iter().take(keys::GENERAL_MAX_LINES).enumerate() {
        let n = index.saturating_add(1);
        let account = format!("l{n}_account");
        if !line.account_words.is_empty() && card.offered.is_none() {
            put_found(
                card,
                &account,
                resolve::find_any_account(run, &line.account_words)?,
                FieldSource::Question,
            );
        }
        if let Some(side) = line.side {
            card.set(&format!("l{n}_side"), side, FieldSource::Question);
        }
        if let Some(amount) = &line.amount {
            card.set(&format!("l{n}_amount"), amount, FieldSource::Question);
        }
    }
    Ok(())
}

/// A پھل from its words: who takes it (a partner by name, or guests), the item and the packing by
/// name, the lot or the other shop. The quantity and the rate are only the numbers the words
/// labelled; the rate is never filled from anywhere else (PRD FR-16.7, W7). Gives the name of an
/// other shop that is not in the books.
fn fill_fruit(
    run: &Run<'_>,
    card: &mut CardState,
    request: &Request,
) -> Result<Option<String>, ServiceError> {
    apply_extras(run, card, request);
    let mut rest: Vec<&str> = Vec::new();
    for word in &request.words {
        if card.text("for") != "guests"
            && card.text("partner").is_empty()
            && let Found::One(key) = find_partner(run, word)
        {
            card.set("partner", &key, FieldSource::Question);
            card.set("for", "partner", FieldSource::Question);
            continue;
        }
        if card.text("item").is_empty()
            && let Found::One(key) = resolve::find_in_scope(run, SearchScope::Item, 'i', word)?
        {
            card.set("item", &key, FieldSource::Question);
            continue;
        }
        if card.text("packing").is_empty()
            && let Found::One(key) = resolve::find_in_scope(run, SearchScope::Packing, 'p', word)?
        {
            card.set("packing", &key, FieldSource::Question);
            continue;
        }
        rest.push(word);
    }
    let name = rest.join(" ");
    if name.is_empty() {
        return Ok(None);
    }
    match card.text("source") {
        "shop" => {
            let found = resolve::find_lot(run, &name)?;
            put_found(card, "lot", found, FieldSource::Question);
            after_record(run, card, "lot")?;
            Ok(None)
        }
        "other_shop" => {
            let read = put_found(
                card,
                "agent",
                resolve::find_agent(run, &name)?,
                FieldSource::Question,
            );
            Ok(matches!(read, Read::NotFound).then_some(name))
        }
        _ => Ok(None),
    }
}

/// A commission rule from its words: the side, charge, method and value (as typed), and the party and
/// the item by name for the optional boxes.
fn fill_rule(run: &Run<'_>, card: &mut CardState, request: &Request) -> Result<(), ServiceError> {
    apply_extras(run, card, request);
    for word in &request.words {
        if card.text("item").is_empty()
            && let Found::One(key) = resolve::find_in_scope(run, SearchScope::Item, 'i', word)?
        {
            card.set("item", &key, FieldSource::Question);
            continue;
        }
        if card.text("party").is_empty()
            && let Found::One(key) = find_account(run, word)?
        {
            card.set("party", &key, FieldSource::Question);
        }
    }
    Ok(())
}

/// After a record box got its text: a lot gives the item and the packing of a پھل card (PRD
/// FR-16.11), shown and changeable. Other boxes need nothing.
///
/// # Errors
/// A database error of the lot read.
pub(super) fn after_record(
    run: &Run<'_>,
    card: &mut CardState,
    key: &str,
) -> Result<(), ServiceError> {
    if phase_c::is_venture(card.action) {
        return phase_c::after_record(run, card, key);
    }
    if key != "lot" || card.action != DraftAction::Fruit {
        return Ok(());
    }
    let Some(lot_id) = card
        .text("lot")
        .get(1..)
        .and_then(|id| id.parse::<i64>().ok())
    else {
        return Ok(());
    };
    if let Some((item, packing)) = resolve::lot_item_and_packing(run, lot_id)? {
        card.set("item", &item, FieldSource::AppDefault);
        card.set("packing", &packing, FieldSource::AppDefault);
    }
    Ok(())
}

/// The amount of a helper button of the voucher screen (PRD FR-7.58, FR-7.59), asked for in words:
/// a buyer's whole open balance or his oldest open bill (وصولی), or what is payable to a seller
/// (ادائیگی, which has no oldest-bill button). The screen's own read gives the figure; it is marked
/// as a button and checked again on save (rule W7, CLAUDE.md 11). Nothing is filled when the party
/// is not chosen, is not of the right kind, or owes nothing.
///
/// # Errors
/// None: a read that fails leaves the amount empty and the card asks for it.
pub(super) fn fill_button_amount(
    run: &Run<'_>,
    card: &mut CardState,
    oldest: bool,
) -> Result<(), ServiceError> {
    let Some(id) = card
        .text("party")
        .get(1..)
        .and_then(|id| id.parse::<i64>().ok())
    else {
        return Ok(());
    };
    let found: Option<Paisa> = match card.action {
        DraftAction::Receipt => vouchers::open_bills(&run.snap, &OpenBillsInput { account_id: id })
            .ok()
            .and_then(|b| {
                if oldest {
                    b.bills.first().map(|bill| bill.open_paisa)
                } else {
                    Some(b.open_paisa)
                }
            }),
        // The ادائیگی screen has the button "پورا بقایا" only.
        DraftAction::Payment if !oldest => vouchers::open_payables(
            &run.snap,
            &OpenPayablesInput {
                seller_id: id,
                include_settled: false,
            },
        )
        .ok()
        .map(|p| p.net_payable_paisa),
        _ => None,
    };
    if let Some(amount) = found
        && amount > Paisa::ZERO
    {
        card.set("amount", &amount.rupees().to_string(), FieldSource::Button);
    }
    Ok(())
}
