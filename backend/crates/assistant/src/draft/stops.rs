//! The stops of flow F2 (plan 114 17.6). An amount the books never take (a minus, paisa, zero),
//! one above the Owner's limit, or a day after today or already closed ends with the exact reason
//! and no card. An amount more than ten
//! times the largest entry the party ever had asks once, "کیا یہ رقم درست ہے؟", before the card
//! is ready.
//!
//! Example, with the limit at 1 crore: "akram se -500" and "akram se 500.50" stop with their reason
//! and no model call. "akram se 2 crore" gives no card. With Akram's largest entry at 5,000,
//! "akram se 60000" gives the card with the one question.

use mandi_services::assistant_checks::{self, CheckedParty};
use mandi_services::assistant_list;
use mandi_services::core::dates::{self, BusinessDate};
use mandi_services::core::error::{ErrorCode, FieldError};
use mandi_services::core::money::{MAX_RUPEES, Paisa};
use mandi_services::core::validate;
use mandi_services::day;
use mandi_services::domain::figures::{self, NumberUnit};

use super::keys::FieldKind;
use super::state::CardState;
use super::{DraftAction, DraftChoice, DraftMode, DraftQuestion, FieldSource};
use super::{engine, hear, phase_c};
use crate::answer::{EntryRoute, EntryScreen};
use crate::run::Run;

/// 100% in basis points.
const WHOLE: i64 = 10_000;

/// The key of the one "is this amount right?" question. It is no box of the card.
pub(super) const CHECK_KEY: &str = "amount_check";
const YES: &str = "yes";
const NO: &str = "no";

const YES_WORDS: [&str; 12] = [
    "yes", "haan", "han", "hn", "ji", "jee", "sahi", "theek", "thik", "ہاں", "جی", "درست",
];
const NO_WORDS: [&str; 6] = ["no", "nahi", "nahin", "galat", "نہیں", "غلط"];
const WEIGHT_WORDS: [&str; 6] = ["kg", "kilo", "mun", "maund", "کلو", "من"];
const DAY_WORDS: [&str; 7] = ["ko", "ka", "tareekh", "tarikh", "کو", "کا", "تاریخ"];
const SCALE_WORDS: [&str; 10] = [
    "lakh", "lac", "crore", "karor", "hazar", "hazaar", "k", "لاکھ", "کروڑ", "ہزار",
];

/// Why no entry can be made from the amount in this message, or `None`. Only a message that may make
/// an entry is stopped: a question keeps its numbers.
pub(super) fn bad_amount(input: &str) -> Option<ErrorCode> {
    // "akram se 500.50" has no entry word: a name and an amount are an entry all the same.
    let entry = hear::may_write(input)
        || hear::hear(input).is_some()
        || hear::hear_untyped(input).is_some();
    if !entry || input.contains('?') || input.contains('؟') {
        return None;
    }
    if engine::says_negative(input) {
        return Some(ErrorCode::ErrNegativeNotAllowed);
    }
    if says_paisa(input) {
        return Some(ErrorCode::ErrDecimalsNotAllowed);
    }
    if changes_to_zero(input) {
        return Some(ErrorCode::ErrMustBeMoreThanZero);
    }
    let amounts: Vec<i64> = figures::question_numbers(&hear::money_words(input))
        .into_iter()
        .filter(|n| matches!(n.unit, NumberUnit::Plain | NumberUnit::Amount))
        .map(|n| n.number)
        .collect();
    if amounts.iter().any(|n| *n > MAX_RUPEES) {
        return Some(ErrorCode::ErrAmountTooLarge);
    }
    // A zero stops only a message that reads as an entry: "0 balance wale" is no amount.
    let reads_as_entry = hear::hear(input).is_some()
        || (engine::is_for_model(input) && !hear::sets_a_balance(input));
    (reads_as_entry && !amounts.is_empty() && amounts.iter().all(|n| *n == 0))
        .then_some(ErrorCode::ErrMustBeMoreThanZero)
}

/// True for a number of paisa: "50.50", "1,500.75". Not "1.5 lakh", not a percent, not a weight
/// and not a date ("10.10", "10.10.2026").
fn says_paisa(input: &str) -> bool {
    let words: Vec<&str> = input.split_whitespace().collect();
    let numbers = words
        .iter()
        .filter(|w| w.chars().any(|c| c.is_ascii_digit()))
        .count();
    words.iter().enumerate().any(|(at, word)| {
        let word = word.trim_end_matches(['.', ',', '۔', '،']);
        let Some((whole, part)) = word.split_once(['.', '٫']) else {
            return false;
        };
        // "10.10" is a day and its month when a day word follows it or the amount is another
        // number.
        let day_word = words
            .get(at.saturating_add(1))
            .is_some_and(|next| DAY_WORDS.contains(&next.to_lowercase().as_str()));
        let day_month = whole.parse::<u32>().is_ok_and(|day| day <= 31)
            && part
                .parse::<u32>()
                .is_ok_and(|month| (1..=12).contains(&month))
            && (day_word || numbers > 1);
        let scaled = words.get(at.saturating_add(1)).is_some_and(|next| {
            let next = next.to_lowercase();
            SCALE_WORDS.contains(&next.as_str()) || WEIGHT_WORDS.contains(&next.as_str())
        });
        !day_month
            && whole.starts_with(|c: char| c.is_ascii_digit())
            && whole.chars().all(|c| c.is_ascii_digit() || c == ',')
            && (1..=2).contains(&part.len())
            && part.chars().all(|c| c.is_ascii_digit())
            && part.chars().any(|c| c != '0')
            && !scaled
    })
}

/// The reason a card is above the Owner's limit: a money box, or the debits of a جنرل entry
/// together. A limit that cannot be read stops nothing here: the save checks it again.
pub(super) fn over_limit(run: &Run<'_>, card: &CardState) -> Option<FieldError> {
    let limit = mandi_services::assistant::config(&run.snap)
        .ok()?
        .entry_limit;
    let money = |key: &str| assistant_list::amount_of(card.text(key));
    let above = |amount: Paisa| amount > limit;
    let boxes = card
        .fields
        .iter()
        .filter(|f| {
            card.spec(&f.key)
                .is_some_and(|s| s.kind == FieldKind::Money)
        })
        .find_map(|f| {
            money(&f.key)
                .filter(|amount| above(*amount))
                .map(|amount| (f.key.clone(), amount))
        });
    // A جنرل entry is its debits together.
    let total = || -> Option<(String, Paisa)> {
        if card.action != DraftAction::General {
            return None;
        }
        let mut sum = Paisa::ZERO;
        let mut first = None;
        for field in &card.fields {
            let Some(line) = field.key.strip_suffix("_amount") else {
                continue;
            };
            if card.text(&format!("{line}_side")) != "dr" {
                continue;
            }
            if let Some(amount) = money(&field.key) {
                // Fifty lines of at most MAX_RUPEES each always fit.
                sum = sum.checked_add(amount).ok()?;
                first.get_or_insert_with(|| field.key.clone());
            }
        }
        first.filter(|_| above(sum)).map(|key| (key, sum))
    };
    let (key, amount) = boxes.or_else(total)?;
    Some(mandi_services::assistant::above_limit(&key, amount, limit))
}

/// A new entry dated after today or in a closed day (PRD FR-6.6, plan 114 17.6).
pub(super) fn bad_date(run: &Run<'_>, card: &CardState) -> Option<FieldError> {
    if card.mode != DraftMode::New {
        return None;
    }
    let date = BusinessDate::parse_iso(card.text("date"))?;
    let (closed, today) = day::window(&run.snap).ok()?;
    validate::posting_date("date", &dates::format_ddmmyyyy(date), closed, today).err()
}

/// A new card of a trip or a garden with none open, or of a new one whose shares in his words
/// cannot make 100%: no card, with the screen that puts it right (plan 114 17.6).
pub(super) fn venture_stop(run: &Run<'_>, card: &CardState) -> Option<(FieldError, EntryRoute)> {
    if card.mode != DraftMode::New || !phase_c::is_venture(card.action) {
        return None;
    }
    let garden = matches!(
        card.action,
        DraftAction::GardenNew
            | DraftAction::GardenInstallment
            | DraftAction::GardenCost
            | DraftAction::GardenOtherSale
            | DraftAction::GardenArrival
            | DraftAction::GardenClose
    );
    let route = |start| EntryRoute {
        screen: if garden {
            EntryScreen::Gardens
        } else {
            EntryScreen::MarketTrips
        },
        party: None,
        start,
    };
    if phase_c::is_new(card.action) {
        return shares_over(card).map(|error| (error, route(None)));
    }
    let key = phase_c::venture_box(card.action)?;
    if !card.text(key).is_empty()
        || !phase_c::open_ventures(run, garden).is_ok_and(|open| open.is_empty())
    {
        return None;
    }
    let (code, new) = if garden {
        (ErrorCode::ErrAssistantNoOpenGarden, DraftAction::GardenNew)
    } else {
        (ErrorCode::ErrAssistantNoOpenTrip, DraftAction::TripNew)
    };
    Some((FieldError::new(code, key), route(Some(new))))
}

/// The shares he said are over 100% together, or they are all there are and are not 100%. A share
/// the app filled in is not judged here: the save checks it.
fn shares_over(card: &CardState) -> Option<FieldError> {
    let shares: Vec<_> = card
        .fields
        .iter()
        .filter(|f| f.key.ends_with("_share") && !f.text.trim().is_empty())
        .collect();
    let said: i64 = shares
        .iter()
        .filter(|f| f.source == FieldSource::Question)
        .filter_map(|f| validate::percent(&f.key, &f.text).ok())
        .map(|bps| i64::from(bps.get()))
        .sum();
    let only_said = !shares.is_empty()
        && shares.iter().all(|f| f.source == FieldSource::Question)
        && card.fields.iter().all(|f| {
            let Some(line) = f.key.strip_suffix("_partner") else {
                return true;
            };
            f.text.is_empty() || !card.text(&format!("{line}_share")).is_empty()
        });
    (said > WHOLE || (only_said && said != WHOLE))
        .then(|| FieldError::new(ErrorCode::ErrSharesNot100, "p1_share"))
}

/// "wasooli 0 kar do": an entry changed to nothing.
fn changes_to_zero(input: &str) -> bool {
    let words: Vec<String> = input.split_whitespace().map(str::to_lowercase).collect();
    words.windows(2).any(|pair| match pair {
        [zero, then] => {
            ["0", "۰", "zero", "صفر"].contains(&zero.as_str())
                && ["kar", "kr", "karo", "kardo", "krdo", "کر", "کردو", "کرو"]
                    .contains(&then.as_str())
        }
        _ => false,
    })
}

/// True when the card must ask "is this amount right?": a new entry, its amount more than ten times
/// the largest the party ever had, and not yet said to be right.
pub(super) fn asks_if_right(run: &Run<'_>, card: &CardState) -> bool {
    if card.mode != DraftMode::New || card.either.is_some() {
        return false;
    }
    let text = card.text("amount");
    if card.amount_checked.as_deref() == Some(text) {
        return false;
    }
    let Some(amount) = assistant_list::amount_of(text) else {
        return false;
    };
    let id = |key: &str| card.text(key).get(1..)?.parse::<i64>().ok();
    let party = ["party", "person", "khata"]
        .iter()
        .find_map(|key| id(key))
        .map(CheckedParty::Account)
        .or_else(|| id("partner").map(CheckedParty::Partner))
        .or_else(|| id("head").map(CheckedParty::Head));
    party.is_some_and(|party| {
        assistant_checks::asks_if_right(&run.snap, party, amount).unwrap_or(false)
    })
}

/// The one question, with its two buttons.
pub(super) fn check_question() -> DraftQuestion {
    DraftQuestion {
        key: CHECK_KEY.to_owned(),
        choices: [YES, NO]
            .iter()
            .map(|value| DraftChoice {
                value: (*value).to_owned(),
                option: None,
                entry: None,
            })
            .collect(),
        ask: "assistant-ask-amount-check".to_owned(),
        typed: None,
    }
}

/// The question under a line of a list that is stopped: the amount, or the day, again.
pub(super) fn again_question(key: &str) -> DraftQuestion {
    DraftQuestion {
        key: key.to_owned(),
        choices: Vec::new(),
        ask: if key == "date" {
            "assistant-ask-date"
        } else {
            "assistant-ask-amount"
        }
        .to_owned(),
        typed: None,
    }
}

/// His answer to the question: yes keeps the amount, no empties it so it is asked again. False for
/// words that are neither.
pub(super) fn answer_check(card: &mut CardState, said: &str) -> bool {
    let said = said.trim().trim_end_matches(['.', '۔', '!']).to_lowercase();
    let mut words = said.split_whitespace();
    let Some(first) = words.next() else {
        return false;
    };
    // "ji nahi" is no: a no word anywhere in a short answer wins over a yes word.
    let all: Vec<&str> = std::iter::once(first).chain(words).collect();
    if all.len() > 3 {
        return false;
    }
    if all.iter().any(|w| NO_WORDS.contains(w)) {
        card.set("amount", "", super::FieldSource::Question);
        card.amount_checked = None;
        return true;
    }
    if all.iter().any(|w| YES_WORDS.contains(w)) {
        card.amount_checked = Some(card.text("amount").to_owned());
        return true;
    }
    false
}
