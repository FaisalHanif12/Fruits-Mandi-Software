//! The finders of the records of Phase B (plan 113 T4): the person of ادھار رقم, the الگ کھاتہ, the
//! payable khata, the آڑھتی دکان, any account of a جنرل line, an item, a packing, a city, an اڈا, a
//! مارکہ and a lot. Each one uses the smart search of the pickers (PRD FR-7.40) or the read the
//! screen's own box uses, so the card can never offer a record the screen would not (rule W8).
//!
//! Every finder gives [`Found`]: one record (used), two to five (the Owner is asked) or none.
//!
//! Example: "kiraya" finds the payable khata کرایہ کھاتہ (`a<id>`); "malta" finds the item مالٹا
//! (`i<id>`).

use mandi_services::core::accounts::{
    AccountHit, AccountScope, AccountType, HitKind, SearchAccountsInput,
};
use mandi_services::core::fruit::FruitLotsInput;
use mandi_services::core::search::SearchScope;
use mandi_services::core::text;
use mandi_services::core::translit::Direction;
use mandi_services::core::vouchers::PayableKhatasInput;
use mandi_services::{ServiceError, fruit, search, translit, vouchers};
use serde_json::json;

use super::engine::{Found, answer_name, found_of, has_urdu, plain_option};
use super::keys::FieldKind;
use crate::answer::{AnswerOption, OptionRole};
use crate::fill;
use crate::results::Node;
use crate::run::Run;
use crate::tools::{self, State};

/// The most hits asked of a search before the Owner is shown at most five.
const ASK: u32 = 20;

/// The Roman words of the payable khatas and the English word their names carry (the glossary:
/// کرایہ is Freight, مزدوری is Labour, منشیانہ is Munshiana, کرایہ سٹور is Store Rent).
const PAYABLE_ALIASES: [(&str, &str); 5] = [
    ("kiraya", "freight"),
    ("kira", "freight"),
    ("mazdoori", "labour"),
    ("mazduri", "labour"),
    ("munshiana", "munshiana"),
];

/// A record of the accounts by the model's own `find` tool (the same search, the same exact-name
/// rule), with the role it understands. Only account keys (`a...`) are kept.
pub(super) fn find_account_by_role(
    run: &Run<'_>,
    words: &str,
    role: &str,
) -> Result<Found, ServiceError> {
    let numbers = mandi_services::figures::question_numbers("");
    let env = run.env(&numbers, words);
    let drafted = tools::find::run(
        &env,
        &State::default(),
        &json!({"text": words, "role": role}),
    );
    let Ok(drafted) = drafted else {
        return Ok(Found::Nothing);
    };
    let Some(Node::List(matches)) = drafted.node.get(&["matches"]) else {
        return Ok(Found::Nothing);
    };
    let options: Vec<AnswerOption> = fill::options_of_matches(matches)
        .into_iter()
        .filter(|o| o.key.starts_with('a'))
        .collect();
    Ok(found_of(options))
}

fn account_option(hit: &AccountHit) -> AnswerOption {
    let mut name = answer_name(&hit.name_ur, &hit.name_en, Some(&hit.code));
    name.tag.clone_from(&hit.tag);
    let mut option = plain_option(format!("a{}", hit.id), name);
    option.role = Some(OptionRole::of_account(hit.account_type));
    option
}

/// The accounts of a scope of the account search that `keep` accepts. A name typed whole that is
/// exactly one account's name wins over the ones that only look like it.
fn find_in_account_scope(
    run: &Run<'_>,
    scope: AccountScope,
    words: &str,
    keep: impl Fn(&AccountHit) -> bool,
) -> Result<Found, ServiceError> {
    let hits = search::search_accounts(
        &run.snap,
        run.d.actor,
        &SearchAccountsInput {
            scope,
            control_id: None,
            text: words.trim().to_owned(),
            limit: ASK,
            offset: 0,
            include_dead: Some(true),
            with_chukta: None,
        },
    )?;
    let mut hits: Vec<AccountHit> = hits
        .into_iter()
        .filter(|h| h.kind != HitKind::Chukta && keep(h))
        .collect();
    let (typed_en, typed_ur) = (text::search_en(words), text::search_ur(words));
    let same: Vec<AccountHit> = hits
        .iter()
        .filter(|h| {
            text::search_en(&h.name_en) == typed_en || text::search_ur(&h.name_ur) == typed_ur
        })
        .cloned()
        .collect();
    if hits.len() > 1 && same.len() == 1 {
        hits = same;
    }
    Ok(found_of(hits.iter().map(account_option).collect()))
}

/// A person of ادھار رقم.
pub(super) fn find_lent_person(run: &Run<'_>, words: &str) -> Result<Found, ServiceError> {
    // Whole words only, as for a buyer: "saaeed" is never picked for Saeed alone (BK-Y08).
    super::engine::find_role(run, words, "money_lent")
}

/// A الگ کھاتہ.
pub(super) fn find_khata(run: &Run<'_>, words: &str) -> Result<Found, ServiceError> {
    find_account_by_role(run, words, "separate_khata")
}

/// An آڑھتی دکان, another agent's shop (PRD FR-16.11).
pub(super) fn find_agent(run: &Run<'_>, words: &str) -> Result<Found, ServiceError> {
    find_in_account_scope(run, AccountScope::AgentShop, words, |_| true)
}

/// Any account of the chart, for a جنرل line (PRD 16.4).
pub(super) fn find_any_account(run: &Run<'_>, words: &str) -> Result<Found, ServiceError> {
    find_in_account_scope(run, AccountScope::Any, words, |h| {
        h.account_type != AccountType::Other || h.kind != HitKind::Chukta
    })
}

/// A payable khata (PRD FR-16.15): کرایہ, مزدوری, منشیانہ, کرایہ سٹور. The Roman word of the glossary
/// is tried as its English name when the typed word itself finds nothing.
pub(super) fn find_payable_khata(run: &Run<'_>, words: &str) -> Result<Found, ServiceError> {
    let found = find_payable_khata_once(run, words)?;
    match without_decor(words) {
        Some(short) if matches!(found, Found::Nothing) => find_payable_khata_once(run, &short),
        _ => Ok(found),
    }
}

fn find_payable_khata_once(run: &Run<'_>, words: &str) -> Result<Found, ServiceError> {
    let query = words.trim();
    let read = |text: &str| -> Result<Vec<AnswerOption>, ServiceError> {
        let found = vouchers::payable_khatas(
            &run.snap,
            &PayableKhatasInput {
                text: text.to_owned(),
            },
        )?;
        Ok(found
            .rows
            .into_iter()
            .map(|k| {
                let mut option = plain_option(
                    format!("a{}", k.account_id),
                    answer_name(&k.name_ur, &k.name_en, Some(&k.code)),
                );
                option.role = Some(OptionRole::Khata);
                option
            })
            .collect())
    };
    let mut options = if query.is_empty() {
        Vec::new()
    } else {
        read(query)?
    };
    if options.is_empty() && !query.is_empty() {
        let lower = text::search_en(query);
        let mut wanted: Vec<&str> = PAYABLE_ALIASES
            .iter()
            .filter(|(roman, _)| lower.split_whitespace().any(|w| w == *roman))
            .map(|(_, english)| *english)
            .collect();
        // "store kiraya" is the store rent, not the freight.
        if lower.split_whitespace().any(|w| w == "store") {
            wanted = vec!["store rent"];
        }
        for english in wanted {
            options = read(english)?;
            if !options.is_empty() {
                break;
            }
        }
    }
    if options.is_empty() && !query.is_empty() && !has_urdu(query) {
        for suggestion in translit::suggest(&run.snap, query, Direction::ToUrdu).unwrap_or_default()
        {
            options = read(&suggestion.text)?;
            if !options.is_empty() {
                break;
            }
        }
    }
    Ok(found_of(options))
}

/// Every payable khata as a button, for the question "which khata?" of a payment card (PRD FR-16.15).
pub(super) fn payable_khata_options(run: &Run<'_>) -> Vec<AnswerOption> {
    vouchers::payable_khatas(&run.snap, &PayableKhatasInput::default())
        .map(|found| {
            found
                .rows
                .into_iter()
                .map(|k| {
                    let mut option = plain_option(
                        format!("a{}", k.account_id),
                        answer_name(&k.name_ur, &k.name_en, Some(&k.code)),
                    );
                    option.role = Some(OptionRole::Khata);
                    option
                })
                .collect()
        })
        .unwrap_or_default()
}

/// A record of a list by its name: raw hits first; a word in English letters that finds nothing is
/// tried as its Urdu spelling, by the same word list as the typing help. A name typed whole that is
/// exactly one record's name wins over the ones that only look like it.
pub(super) fn find_in_scope(
    run: &Run<'_>,
    scope: SearchScope,
    prefix: char,
    words: &str,
) -> Result<Found, ServiceError> {
    let found = find_in_scope_once(run, scope, prefix, words)?;
    match without_decor(words) {
        Some(short) if matches!(found, Found::Nothing) => {
            find_in_scope_once(run, scope, prefix, &short)
        }
        _ => Ok(found),
    }
}

/// Words that only decorate a name: "bijli bill", "freight wale", "adnan beopari", "ehsan bhai".
/// They are dropped only when the whole words find nothing.
const DECOR: [&str; 27] = [
    "name",
    "naam",
    "نام",
    "bill",
    "bil",
    "بل",
    "wala",
    "wale",
    "wali",
    "walon",
    "walay",
    "والا",
    "والے",
    "والی",
    "والوں",
    "beopari",
    "byopari",
    "بیوپاری",
    "gahak",
    "gahaq",
    "گاہک",
    "sahab",
    "sahib",
    "صاحب",
    "bhai",
    "بھائی",
    "khata",
];

/// The words without their decoration, when some was there and some name is left.
pub(super) fn without_decor(words: &str) -> Option<String> {
    let all: Vec<&str> = words.split_whitespace().collect();
    let kept: Vec<&str> = all
        .iter()
        .copied()
        .filter(|w| !DECOR.contains(&w.to_lowercase().as_str()))
        .collect();
    (!kept.is_empty() && kept.len() < all.len()).then(|| kept.join(" "))
}

/// The words that mark a phrase which only points at a person: "jo mani aya tha".
const POINTERS: [&str; 10] = [
    "jo", "wo", "woh", "tha", "thi", "thay", "جو", "وہ", "تھا", "تھی",
];

/// The verbs of such a phrase. "Kar Aya" is a name, so they go only beside a pointer.
const PHRASE_VERBS: [&str; 10] = [
    "aya", "aaya", "aye", "aaye", "ayi", "hai", "آیا", "آئے", "ye", "یہ",
];

/// "usman name ki": the words that join a name to what follows.
const POSSESSIVE: [&str; 6] = ["ka", "ki", "ke", "کا", "کی", "کے"];

/// The name of a person without the words around it: the phrase that points at him, then the
/// decoration. For an account or a partner only, never for a head or a payable khata. `None` when
/// nothing goes (plan 114 W27).
pub(super) fn short_name(words: &str) -> Option<String> {
    let all: Vec<&str> = words.split_whitespace().collect();
    let listed = |list: &[&str], word: &str| list.contains(&word.to_lowercase().as_str());
    let pointed = all.iter().any(|word| listed(&POINTERS, word));
    let kept: Vec<&str> = all
        .iter()
        .copied()
        .filter(|word| !listed(&POSSESSIVE, word))
        .filter(|word| !pointed || (!listed(&POINTERS, word) && !listed(&PHRASE_VERBS, word)))
        .collect();
    if kept.is_empty() {
        return None;
    }
    let joined = kept.join(" ");
    without_decor(&joined).or_else(|| (kept.len() < all.len()).then_some(joined))
}

fn find_in_scope_once(
    run: &Run<'_>,
    scope: SearchScope,
    prefix: char,
    words: &str,
) -> Result<Found, ServiceError> {
    let query = words.trim();
    if query.is_empty() {
        return Ok(Found::Nothing);
    }
    let mut hits = search::search(&run.snap, run.d.actor, scope, query, ASK)?;
    // A roman word that is no whole word of any name found ("aam" finds "Amrood" by its sound) is
    // tried as its Urdu spelling too: "آم" is Mango, and no part of "امرود" (RU-G05).
    let typed = super::engine::name_words(query);
    let holds = |h: &mandi_services::core::search::SearchHit| {
        let mut own = super::engine::name_words(&h.name_en);
        own.extend(super::engine::name_words(&h.name_ur));
        own.extend(super::engine::name_words(&h.code));
        !typed.is_empty() && typed.iter().all(|word| own.contains(word))
    };
    if !hits.iter().any(holds) && query.chars().any(|c| c.is_ascii_alphabetic()) && !has_urdu(query)
    {
        let suggestions =
            translit::suggest(&run.snap, query, Direction::ToUrdu).unwrap_or_default();
        for suggestion in suggestions {
            let wanted = text::search_ur(&suggestion.text);
            let again = search::search(&run.snap, run.d.actor, scope, &suggestion.text, ASK)?;
            let again: Vec<_> = again
                .into_iter()
                // Each word of the spelling is a whole word of the name: "آم" is no part of "امرود".
                .filter(|h| {
                    let own = text::search_ur(&h.name_ur);
                    let own: Vec<&str> = own.split_whitespace().collect();
                    wanted.split_whitespace().all(|w| own.contains(&w))
                })
                .collect();
            if !again.is_empty() {
                hits = again;
                break;
            }
        }
    }
    let (typed_en, typed_ur) = (text::search_en(query), text::search_ur(query));
    let same: Vec<_> = hits
        .iter()
        .filter(|h| {
            text::search_en(&h.name_en) == typed_en || text::search_ur(&h.name_ur) == typed_ur
        })
        .cloned()
        .collect();
    if hits.len() > 1 && same.len() == 1 {
        hits = same;
    }
    Ok(found_of(
        hits.into_iter()
            .map(|h| {
                plain_option(
                    format!("{prefix}{}", h.id),
                    answer_name(&h.name_ur, &h.name_en, Some(&h.code)),
                )
            })
            .collect(),
    ))
}

/// A lot with goods left, by its name, "ehsan aam-2" or "ehsan ke aam" (PRD FR-12.45, FR-16.11).
pub(super) fn find_lot(run: &Run<'_>, words: &str) -> Result<Found, ServiceError> {
    let lots = fruit::lots(
        &run.snap,
        &FruitLotsInput {
            search: Some(words.trim().to_owned()),
            offset: 0,
            limit: 6,
        },
    )?;
    let options = lots
        .rows
        .into_iter()
        .map(|lot| {
            let mut option = plain_option(
                format!("l{}", lot.lot_id),
                answer_name(
                    &format!(
                        "{}، {}-{}",
                        lot.seller.name_ur, lot.item.name_ur, lot.lot_counter
                    ),
                    &format!(
                        "{}, {}-{}",
                        lot.seller.name_en, lot.item.name_en, lot.lot_counter
                    ),
                    None,
                ),
            );
            option.date = Some(lot.received_date.clone());
            option.qty = Some(lot.balance);
            option
        })
        .collect();
    Ok(found_of(options))
}

/// The item and the packing of a lot, to fill the boxes of a پھل card when the lot is chosen (PRD
/// FR-16.11: the item and packing come from the lot). `None` when the lot is not found.
pub(super) fn lot_item_and_packing(
    run: &Run<'_>,
    lot_id: i64,
) -> Result<Option<(String, String)>, ServiceError> {
    let lots = fruit::lots(
        &run.snap,
        &FruitLotsInput {
            search: None,
            offset: 0,
            limit: 100,
        },
    )?;
    Ok(lots
        .rows
        .into_iter()
        .find(|lot| lot.lot_id == lot_id)
        .map(|lot| (format!("i{}", lot.item.id), format!("p{}", lot.packing.id))))
}

/// The finder of a record box of a kind. `None` for a kind that is no record (a name, a number).
pub(super) fn find_for(
    run: &Run<'_>,
    kind: FieldKind,
    words: &str,
) -> Result<Option<Found>, ServiceError> {
    Ok(Some(match kind {
        FieldKind::LentPerson => find_lent_person(run, words)?,
        FieldKind::Khata => find_khata(run, words)?,
        FieldKind::PayableKhata => find_payable_khata(run, words)?,
        FieldKind::Agent => find_agent(run, words)?,
        FieldKind::AnyAccount => find_any_account(run, words)?,
        FieldKind::Item => find_in_scope(run, SearchScope::Item, 'i', words)?,
        FieldKind::Packing => find_in_scope(run, SearchScope::Packing, 'p', words)?,
        FieldKind::City => find_in_scope(run, SearchScope::City, 'c', words)?,
        FieldKind::Adda => find_in_scope(run, SearchScope::Adda, 'd', words)?,
        FieldKind::Marka => find_in_scope(run, SearchScope::Marka, 'm', words)?,
        FieldKind::Lot => find_lot(run, words)?,
        _ => return Ok(None),
    }))
}
