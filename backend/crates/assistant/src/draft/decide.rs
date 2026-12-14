//! The decision table of plan 114 Section 18.1 B (PRD FR-7.94): the app picks the entry, not the
//! model. Who the name is comes from the books; the direction and any word he named come from the
//! frame. One answer is a card, two are the one question of the type, none is a stop.

use mandi_services::ServiceError;
use mandi_services::accounts;
use mandi_services::core::accounts::AccountType;
use mandi_services::core::error::{ErrorCode, FieldError};
use mandi_services::core::search::SearchScope;

use mandi_services::domain::figures;

use super::engine::{self, Found};
use super::frame::{Direction, Frame, Kind, Role, Step};
use super::state::CardState;
use super::{DraftAction, FieldSource, hear, resolve};
use crate::answer::{AnswerOption, EntryScreen};
use crate::run::Run;

/// What the app does with a frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Decision {
    /// The card of an action. [`DraftAction::Entry`] is the card that asks the type.
    Entry(DraftAction),
    /// No card, and the reason.
    Stop(FieldError),
    /// The chat cannot make it: the full form of this screen does (`ERR_ASSISTANT_FORM_ONLY`).
    FormOnly(EntryScreen),
}

/// Who the name is, by the books.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Who {
    /// No name was given.
    Nobody,
    /// A name in no list.
    Unknown,
    Buyer,
    Seller,
    /// A buyer and a seller carry the name.
    Both,
    /// An ادھار رقم person.
    Lent,
    /// An الگ کھاتہ.
    Khata,
    Partner,
    /// An expense head.
    Head,
    /// A payable khata: کرایہ, مزدوری, منشیانہ.
    Payable,
}

/// The types offered when the books do not say who the name is.
pub(super) const ANY_TYPES: &[&str] = &["receipt", "payment", "advance"];

/// The types the card that asks the type offers: those that fit the account it holds.
pub(super) fn types_for(run: &Run<'_>, party: &str) -> &'static [&'static str] {
    if party.starts_with('s') {
        return &["capital_in", "personal_expense"];
    }
    match account_type(run, party) {
        Some(AccountType::Buyer) => &["receipt", "advance"],
        Some(AccountType::Seller) => &["payment", "advance"],
        Some(AccountType::MoneyLent) => &["money_lent", "money_lent_return"],
        Some(AccountType::Other) => &["khata_out", "khata_in"],
        None => ANY_TYPES,
    }
}

/// The words that name a جنرل اندراج. Without one the app never makes it (plan 114 18.1 C).
const GENERAL_WORDS: [&str; 7] = [
    "jornal", "journal", "jurnal", "general", "genral", "جنرل", "جرنل",
];

/// The entry of one frame of a new entry.
///
/// # Errors
/// A database error of a search.
pub(super) fn decide(
    run: &Run<'_>,
    question: &str,
    frame: &Frame,
) -> Result<Decision, ServiceError> {
    if let Some(action) = named_record(frame, question) {
        return Ok(Decision::Entry(action));
    }
    if let Some(decision) = venture(frame) {
        return Ok(decision);
    }
    // "ghar ke liye", "zaati": a partner's own money, whatever the name also matches.
    // "usman ne zaati wale 2000 wapis diye": the model called it a loan, the words say it is his own.
    let personal = matches!(frame.kind, Kind::Unnamed | Kind::Kharcha | Kind::Udhar)
        && says(question, &PERSONAL);
    if personal && !matches!(engine::find_partner(run, frame.who.trim()), Found::Nothing) {
        return Ok(Decision::Entry(own_money(question, frame.direction)));
    }
    let who = who_is(run, frame.who.trim(), frame.role, prefer_of(frame))?;
    if personal && matches!(who, Who::Nobody | Who::Unknown) {
        return Ok(Decision::Entry(own_money(question, frame.direction)));
    }
    // A staff member is no person of ادھار رقم: he is told so, no card (plan 114 17.6).
    if frame.kind == Kind::Udhar
        && matches!(who, Who::Unknown)
        && is_staff(run, frame.who.trim())
        && super::close::lent(run, frame.who.trim()).is_empty()
    {
        return Ok(Decision::Stop(FieldError::new(
            ErrorCode::ErrAssistantStaffNotLent,
            "person",
        )));
    }
    // A named kind whose record the name is not, but the name is another record: the name wins,
    // never "not found" ("haroon ke khate main 50k add krdo", Haroon being a buyer).
    let kind = if fits(frame.kind, who) {
        frame.kind
    } else {
        Kind::Unnamed
    };
    // A khata or a partner's money: his words say the way ("nikale" is out, "dala" is in) and win
    // over the model's, which said "took" for "ans ke alag khate se 3000 nikale" (BK-A01).
    let said = if matches!(frame.kind, Kind::AlagKhata | Kind::Sarmaya) {
        match way_of(question) {
            Direction::None => frame.direction,
            from_words => from_words,
        }
    } else {
        frame.direction
    };
    // "khate main jama" is "add": a پیشگی of a buyer or a seller (Umar, plan 114 18.5).
    let direction = if matches!(who, Who::Buyer | Who::Seller | Who::Both)
        && matches!(kind, Kind::Unnamed | Kind::Peshgi)
        && says(question, &KHATE)
        && says(question, &ADD)
    {
        Direction::Add
    } else {
        said
    };
    // "wapis" with no way written for a kind that has a default way: asked, never picked.
    if direction == Direction::None
        && matches!(
            kind,
            Kind::Peshgi | Kind::Udhar | Kind::Sarmaya | Kind::AlagKhata
        )
        && says(question, &RETURNED)
    {
        return Ok(Decision::Entry(DraftAction::Entry));
    }
    let decision = money(who, kind, direction).map_or_else(not_ready, Decision::Entry);
    // "baqaye mein se kat jaye" on a buyer's پیشگی: the cut is a seller's tick only (the preview and
    // the save refuse it for a buyer, who is always cut first). Never a ready card with his words
    // ignored: he is told why (BK-V04).
    if matches!(decision, Decision::Entry(DraftAction::Advance))
        && matches!(who, Who::Buyer)
        && cuts_the_balance(question)
        && !hear::forbids_the_cut(question)
    {
        return Ok(Decision::Stop(FieldError::new(
            ErrorCode::ErrAssistantCutSellerOnly,
            "take_off_balance",
        )));
    }
    Ok(decision)
}

/// A staff member carries the name.
pub(super) fn is_staff(run: &Run<'_>, name: &str) -> bool {
    mandi_services::search::search(&run.snap, run.d.actor, SearchScope::Staff, name, 5)
        .is_ok_and(|hits| !hits.is_empty())
}

/// The kind he named says which record the name is.
fn prefer_of(frame: &Frame) -> Option<Who> {
    match (frame.kind, frame.role) {
        (Kind::Sarmaya, _) => Some(Who::Partner),
        (Kind::AlagKhata, _) | (_, Some(Role::Khata)) => Some(Who::Khata),
        (Kind::Udhar, _) => Some(Who::Lent),
        _ => None,
    }
}

/// The way the money went, from his words: in for "aaye", "dala"; out for "nikale", "diye".
fn way_of(question: &str) -> Direction {
    // "diye" depends on the word beside it: "usman ne 50000 diye" is money in, "usman ko 50000 diye"
    // and "khate se 3000 diye" are money out. "nikale" is out whoever says it.
    let out_word = says(question, &TOOK_OUT);
    let given = says(question, &GIVEN);
    let ne = says(question, &NE);
    let ko_se = says(question, &KO_SE);
    // "ne" with "ko" or "se" in one message says nothing: the model's way stays.
    let came =
        says(question, &CAME) || says(question, &PUT_IN) || (given && ne && !ko_se && !out_word);
    let went = out_word || (given && !ne && ko_se);
    match (came, went) {
        (true, false) => Direction::Took,
        (false, true) => Direction::Gave,
        _ => Direction::None,
    }
}

/// "ek alag khata banao": the words that make a new record.
const MAKE: [&str; 15] = [
    "banao",
    "bana",
    "banana",
    "bnao",
    "naya",
    "nayi",
    "naye",
    "kholo",
    "khol",
    "kholna",
    "بنائیں",
    "بناؤ",
    "بنا",
    "نیا",
    "کھولیں",
];
const PUT_IN: [&str; 8] = [
    "dala",
    "dale",
    "dali",
    "lagaya",
    "lagaye",
    "ڈالا",
    "ڈالے",
    "لگایا",
];
/// "nikale": money taken out, whoever says it.
const TOOK_OUT: [&str; 9] = [
    "nikale",
    "nikala",
    "nikali",
    "nikaale",
    "nikaala",
    "nikaal",
    "nikal",
    "nikalo",
    "نکالے",
];
/// "diye": out for "X ko diye" or "khate se diye", in for "X ne diye".
const GIVEN: [&str; 4] = ["diye", "diya", "dia", "دیے"];
const NE: [&str; 2] = ["ne", "نے"];
const KO_SE: [&str; 4] = ["ko", "se", "کو", "سے"];
/// "pichle baqaye mein se kat jaye": the words of a cut from the old balance.
const BALANCE: [&str; 8] = [
    "baqaya",
    "baqaye",
    "baqiya",
    "hisab",
    "balance",
    "بقایا",
    "بقایے",
    "حساب",
];
const CUT: [&str; 10] = [
    "kat", "kaat", "kata", "katao", "kato", "katoti", "minha", "کٹ", "کاٹ", "منہا",
];

/// True when the words cut the money from the old balance.
fn cuts_the_balance(text: &str) -> bool {
    says(text, &BALANCE) && says(text, &CUT)
}

const KHATE: [&str; 5] = ["khate", "khata", "khatay", "کھاتے", "کھاتہ"];
const ADD: [&str; 4] = ["add", "jama", "ایڈ", "جمع"];

/// True when the named kind takes the kind of record the name is.
fn fits(kind: Kind, who: Who) -> bool {
    let unseen = matches!(who, Who::Nobody | Who::Unknown);
    match kind {
        Kind::AlagKhata => unseen || who == Who::Khata,
        Kind::Udhar => unseen || who == Who::Lent,
        Kind::Sarmaya => unseen || who == Who::Partner,
        _ => true,
    }
}

const PERSONAL: [&str; 8] = [
    "zaati",
    "zati",
    "personal",
    "ghar",
    "gharelu",
    "ذاتی",
    "گھر",
    "گھریلو",
];
const RETURNED: [&str; 5] = ["wapas", "wapsi", "wapis", "واپس", "واپسی"];
const CAME: [&str; 15] = [
    "aaye", "aya", "aye", "mile", "mila", "jama", "laya", "laye", "layi", "آئے", "آیا", "ملے",
    "جمع", "لایا", "لائے",
];
const LATER: [&str; 12] = [
    "karega", "karegi", "karenge", "dega", "degi", "denge", "ga", "gi", "ge", "گا", "گی", "گے",
];

fn says(question: &str, listed: &[&str]) -> bool {
    let words = engine::name_words(question);
    listed
        .iter()
        .flat_map(|word| engine::name_words(word))
        .any(|word| words.contains(&word))
}

/// ذاتی خرچہ, or its return when the money came back: "ghar se 50000 aaye" never pays out.
fn own_money(question: &str, direction: Direction) -> DraftAction {
    // "wapas karega" is a promise: nothing has come back yet.
    let promise = says(question, &LATER);
    let back = says(question, &RETURNED) && !promise;
    if back
        || (direction == Direction::Took && !promise)
        || (direction == Direction::None && says(question, &CAME))
    {
        DraftAction::PersonalReturn
    } else if direction == Direction::None && !hear::says_expense(question) {
        // Money of the home with no way written: the type is asked, never a way picked. A word of
        // an expense ("zaati kharcha 3000") is the way: it is spent.
        DraftAction::Entry
    } else {
        DraftAction::PersonalExpense
    }
}

/// No entry fits: money coming back on an expense head has no card, only its full form.
fn not_ready() -> Decision {
    Decision::FormOnly(EntryScreen::Kharcha)
}

/// What he named that is no money to or from a name: a new record, پھل, or جنرل.
fn named_record(frame: &Frame, question: &str) -> Option<DraftAction> {
    Some(match frame.kind {
        Kind::Account if frame.role == Some(Role::Khata) => DraftAction::Khata,
        Kind::Account => DraftAction::Account,
        Kind::AlagKhata if frame.step == Step::New || says(question, &MAKE) => DraftAction::Khata,
        Kind::UdharPerson => DraftAction::MoneyLentPerson,
        Kind::Item => DraftAction::Item,
        Kind::Packing => DraftAction::Packing,
        Kind::City => DraftAction::City,
        Kind::Store => DraftAction::Store,
        Kind::ExpenseHead => DraftAction::ExpenseHead,
        Kind::Adda => DraftAction::Adda,
        Kind::Marka => DraftAction::Marka,
        Kind::Narration => DraftAction::Narration,
        Kind::Staff => DraftAction::Staff,
        Kind::CommissionRule => DraftAction::CommissionRule,
        Kind::AgentShop => DraftAction::AgentShop,
        Kind::Phal => DraftAction::Fruit,
        Kind::Jornal if named(question, &GENERAL_WORDS) => DraftAction::General,
        _ => return None,
    })
}

/// The entry of a garden or a trip, by its step. With no step, money that came in is a sale, and
/// money paid out is the usual payment: the قسط of a garden, the خرچ of a trip.
fn venture(frame: &Frame) -> Option<Decision> {
    let garden = match frame.kind {
        Kind::Bagh => true,
        Kind::Safar => false,
        _ => return None,
    };
    let took = frame.direction == Direction::Took;
    // Money that came in is no qist, cost or purchase (money out): his words win over the step.
    let step = if took && matches!(frame.step, Step::Qist | Step::Cost | Step::Purchase) {
        Step::None
    } else {
        frame.step
    };
    let action = match (garden, step) {
        (true, Step::New) => DraftAction::GardenNew,
        (false, Step::New) => DraftAction::TripNew,
        (true, Step::Qist) => DraftAction::GardenInstallment,
        (true, Step::Cost) => DraftAction::GardenCost,
        (false, Step::Qist | Step::Cost) => DraftAction::TripCost,
        (true, Step::Sale) => DraftAction::GardenOtherSale,
        (false, Step::Sale) => DraftAction::TripOtherSale,
        (true, Step::Arrival | Step::Purchase) => DraftAction::GardenArrival,
        (false, Step::Arrival | Step::Purchase) => DraftAction::TripPurchase,
        (false, Step::WriteOff) => DraftAction::TripWriteOff,
        (true, Step::Close) => DraftAction::GardenClose,
        // A garden writes nothing off and a trip has no closing here.
        (true, Step::WriteOff) => return Some(Decision::FormOnly(EntryScreen::Gardens)),
        (false, Step::Close) => return Some(Decision::FormOnly(EntryScreen::MarketTrips)),
        (true, Step::None) if took => DraftAction::GardenOtherSale,
        (true, Step::None) => DraftAction::GardenInstallment,
        (false, Step::None) if took => DraftAction::TripOtherSale,
        (false, Step::None) => DraftAction::TripCost,
    };
    Some(Decision::Entry(action))
}

/// The table: the word he named first, then who the name is and which way the money went.
fn money(who: Who, kind: Kind, direction: Direction) -> Option<DraftAction> {
    let took = direction == Direction::Took;
    let said = direction != Direction::None;
    // Money that came in never opens a card that pays out.
    if took && matches!(who, Who::Head | Who::Payable) {
        return None;
    }
    Some(match (kind, who) {
        (_, Who::Payable) => DraftAction::PayableKhataPayment,
        // A پیشگی that came back is money received.
        (Kind::Peshgi, Who::Lent) if took => DraftAction::MoneyLentReturn,
        (Kind::Peshgi, Who::Khata) if took => DraftAction::KhataIn,
        (Kind::Peshgi, _) if took => DraftAction::Receipt,
        (Kind::Peshgi, _) => DraftAction::Advance,
        (Kind::Kharcha, Who::Khata) if took => DraftAction::KhataIn,
        (Kind::Kharcha, Who::Khata) => DraftAction::KhataOut,
        // A seller's or a buyer's name is never dropped for a partner's box: the type is asked.
        (Kind::Kharcha, Who::Buyer | Who::Seller | Who::Both) if took => DraftAction::Entry,
        (Kind::Kharcha, _) if took => DraftAction::PersonalReturn,
        (Kind::Kharcha, Who::Partner) => DraftAction::PersonalExpense,
        (Kind::Kharcha, _) => DraftAction::ShopExpense,
        (Kind::Udhar, _) if took => DraftAction::MoneyLentReturn,
        (Kind::Udhar, _) => DraftAction::MoneyLent,
        (Kind::AlagKhata, Who::Khata) if !said => DraftAction::Entry,
        // "add" to a khata is money in, as for a buyer's خاتہ: it comes into the khata.
        (Kind::AlagKhata, _) if took || direction == Direction::Add => DraftAction::KhataIn,
        (Kind::AlagKhata, _) => DraftAction::KhataOut,
        (Kind::Sarmaya, _) if direction == Direction::Gave => DraftAction::CapitalOut,
        (Kind::Sarmaya, _) => DraftAction::CapitalIn,
        (Kind::Wasooli, Who::Lent) => DraftAction::MoneyLentReturn,
        (Kind::Wasooli, Who::Khata) => DraftAction::KhataIn,
        (Kind::Wasooli, _) => DraftAction::Receipt,
        (Kind::Adaigi, Who::Lent) => DraftAction::MoneyLent,
        (Kind::Adaigi, Who::Khata) => DraftAction::KhataOut,
        (Kind::Adaigi, _) => DraftAction::Payment,
        // No word for the entry: who he is decides.
        (_, Who::Head) => DraftAction::ShopExpense,
        (_, Who::Partner) if took => DraftAction::CapitalIn,
        // A partner with no way written never opens a card unasked: "capital put in, or money
        // taken?" is the one question (plan 114, lead 12-12-2026).
        (_, Who::Partner) if said => DraftAction::PersonalExpense,
        (_, Who::Partner) => DraftAction::Entry,
        (_, Who::Lent) if took => DraftAction::MoneyLentReturn,
        (_, Who::Lent) if said => DraftAction::MoneyLent,
        (_, Who::Khata) if took => DraftAction::KhataIn,
        (_, Who::Khata) if said => DraftAction::KhataOut,
        (_, Who::Lent | Who::Khata) => DraftAction::Entry,
        // A seller's money coming in is a وصولی the card refuses with the reason (Section 14).
        (_, Who::Buyer | Who::Seller | Who::Both | Who::Unknown | Who::Nobody) => {
            match (direction, who) {
                (Direction::Took, _) => DraftAction::Receipt,
                // "us ke khate main add karo" is a پیشگی, for either (Umar, 11-12-2026).
                (Direction::Add, _) | (Direction::Gave, Who::Buyer) => DraftAction::Advance,
                (Direction::Gave, Who::Seller) => DraftAction::Payment,
                (Direction::Gave | Direction::None, _) => DraftAction::Entry,
            }
        }
    })
}

/// The words by which he speaks of an opening balance.
const OPENING_WORDS: [&str; 16] = [
    "initial",
    "opening",
    "baqaya",
    "bakaya",
    "baqia",
    "baqi",
    "balance",
    "purana",
    "pehla",
    "pehle",
    "ابتدائی",
    "بقایا",
    "باقی",
    "پرانا",
    "پہلا",
    "پہلے",
];

/// True when the words speak of an opening balance, by name or by who owes whom.
pub(super) fn mentions_opening(question: &str) -> bool {
    named(question, &OPENING_WORDS) || hear::opening_side_of(question).is_some()
}

/// The opening balance is optional, so it is asked only when he spoke of one (plan 114 18.4):
/// otherwise a new کھاتہ starts with none, shown on the card and his to change.
pub(super) fn default_opening(card: &mut CardState) {
    if card.action == DraftAction::Account
        && card.text("opening_side").is_empty()
        && card.text("opening_amount").is_empty()
        && !card.needs.iter().any(|key| key == "opening_side")
    {
        card.set("opening_side", "none", FieldSource::AppDefault);
    }
}

/// What the boxes of a frame's card still need from the words and the books, once they are filled:
/// the opening balance he spoke of, and "which one" for a name that is both an account and a
/// partner (plan 114 18.4).
pub(super) fn after_fill(run: &Run<'_>, card: &mut CardState, question: &str, frame: &Frame) {
    if card.action == DraftAction::Account && mentions_opening(question) {
        card.needs.push("opening_side".to_owned());
    }
    // A word he named for the entry already says which of the two he means.
    if frame.kind == Kind::Unnamed {
        which_one(run, card, frame.who.trim(), frame.direction);
    }
    // A partner named with no way the money went: his name and the amount are filled, and the one
    // question is "capital put in, or money taken?" (lead 12-12-2026). Nothing is drafted unasked.
    if card.action == DraftAction::Entry
        && card.which.is_none()
        && frame.direction == Direction::None
        && let Ok(Who::Partner) = who_is(run, frame.who.trim(), frame.role, prefer_of(frame))
        && let Found::One(key) = engine::find_partner(run, frame.who.trim())
    {
        card.set("party", &key, FieldSource::Question);
        card.not_found = None;
        card.offered = None;
        card.narrow = None;
    }
    // "ans alag khata 5000": the kind he named picks his khata, and only the type is asked (A06).
    if card.action == DraftAction::Entry
        && frame.direction == Direction::None
        && matches!(prefer_of(frame), Some(Who::Khata | Who::Lent))
    {
        let name = frame.who.trim();
        let (who, role) = if prefer_of(frame) == Some(Who::Khata) {
            (Who::Khata, "separate_khata")
        } else {
            (Who::Lent, "money_lent")
        };
        if let Ok(found) = who_is(run, name, frame.role, prefer_of(frame))
            && found == who
            && let Ok(Found::One(key)) = engine::find_role(run, name, role)
        {
            card.set("party", &key, FieldSource::Question);
            card.which = None;
            card.not_found = None;
            card.offered = None;
            card.narrow = None;
        }
    }
    // "baqaye mein se kat jaye": the cut is the tick, and the words are no reason (plan 114 18.3).
    // The tick is for a seller's advance only: a buyer's advance always takes off what the shop owes
    // him first, so nothing is ticked for him (the preview refuses it, BK-V04).
    if card.action == DraftAction::Advance
        && card.has("take_off_balance")
        && cuts_the_balance(question)
        && !hear::forbids_the_cut(question)
    {
        if account_type(run, card.text("party")) == Some(AccountType::Seller) {
            card.set("take_off_balance", "true", FieldSource::Question);
        }
        if cuts_the_balance(card.text("reason")) {
            card.set("reason", "", FieldSource::Card);
        }
    }
    // Money back by salary: the salary head starts as the head named salary, whichever road set
    // the way (RU-L08).
    if card.has("salary_head")
        && card.text("mode") == "salary"
        && card.text("salary_head").is_empty()
        && let Ok(Found::One(head)) = engine::find_head(run, "salary")
    {
        card.set("salary_head", &head, FieldSource::AppDefault);
    }
    // The model wrote the head in another script ("بجلی" for "bijli"): the head the message itself
    // names is the one (RU-E25).
    if card.has("head")
        && card.text("head").is_empty()
        && card.not_found.is_none()
        && let Some((_, model_word)) = frame.words.iter().find(|(key, _)| key == "head")
        && let Some(key) = engine::head_named_in(run, question, model_word)
    {
        card.set("head", &key, FieldSource::Question);
    }
    // An expense head that is not in the books: the close heads are offered, never an empty box.
    let who = frame.who.trim();
    if card.has("head")
        && card.text("head").is_empty()
        && !who.is_empty()
        && card.not_found.is_none()
        && !frame.words.iter().any(|(key, _)| key == "head")
    {
        engine::mark_not_found(run, card, "head", who);
    }
    // "kashif ne 1 lakh sarmaya dala": a name that is no partner is said so, never an empty box.
    let who = frame.who.trim();
    if card.has("partner")
        && card.text("partner").is_empty()
        && !who.is_empty()
        && card.not_found.is_none()
        && !frame.words.iter().any(|(key, _)| key == "partner")
    {
        engine::mark_not_found(run, card, "partner", who);
    }
}

/// "ehsaan ke khate mein 4000 jama": money put into a khata, with its amount, and no question. It is
/// a write whatever name stands in it (BK-Y10).
pub(super) fn adds_to_a_khata(text: &str) -> bool {
    says(text, &KHATE)
        && (says(text, &ADD) || says(text, &PUT_IN))
        && !figures::question_numbers(text).is_empty()
        && !hear::asks_a_question(text)
}

/// The entry a line the app reads alone means: who the name is and which way the money went. It
/// asks the type when that does not settle it.
pub(super) fn local(
    run: &Run<'_>,
    name: &str,
    direction: Direction,
) -> Result<DraftAction, ServiceError> {
    // With no way the money went, the type is asked: a line read alone never pays out unsaid.
    if direction == Direction::None {
        return Ok(DraftAction::Entry);
    }
    let who = who_is(run, name, None, None)?;
    Ok(money(who, Kind::Unnamed, direction).unwrap_or(DraftAction::Entry))
}

/// The seller or buyer and the partner who both carry exactly this name.
fn two_things(run: &Run<'_>, name: &str) -> Option<Vec<AnswerOption>> {
    if name.is_empty() {
        return None;
    }
    let (mut options, exact) = accounts_of(run, name, "any_party");
    let typed = engine::name_words(name);
    let mut partners = engine::partner_options(run);
    partners.retain(|o| engine::whole_name(o, &typed));
    if !exact || partners.is_empty() {
        return None;
    }
    options.append(&mut partners);
    Some(options)
}

/// "Which adnan?": the card of the type question asks it with both as buttons (plan 114 18.4).
pub(super) fn which_one(run: &Run<'_>, card: &mut CardState, name: &str, direction: Direction) {
    if !card.has("party") {
        return;
    }
    let Some(options) = two_things(run, name) else {
        return;
    };
    card.set("party", "", FieldSource::Card);
    card.not_found = None;
    card.offered = Some(("party".to_owned(), options));
    card.which = Some(("party".to_owned(), name.to_owned()));
    card.partner_action = Some(if direction == Direction::Took {
        DraftAction::CapitalIn
    } else {
        DraftAction::PersonalExpense
    });
}

/// True when one of the words of the message is one of the listed words.
fn named(question: &str, listed: &[&str]) -> bool {
    let listed: Vec<String> = listed.iter().flat_map(|w| engine::name_words(w)).collect();
    engine::name_words(question)
        .iter()
        .any(|word| listed.contains(word))
}

/// The accounts of one role that fit the name, and whether one carries exactly that name.
fn accounts_of(run: &Run<'_>, name: &str, role: &str) -> (Vec<AnswerOption>, bool) {
    let (mut options, _) = engine::search_role(run, name, role);
    let typed = engine::name_words(name);
    let exact = options.iter().any(|o| engine::whole_name(o, &typed));
    if exact {
        options.retain(|o| engine::whole_name(o, &typed));
    }
    (options, exact)
}

/// Who the name is. A list that holds the whole name wins over one that only holds a part of it;
/// between equals a seller or a buyer comes first.
fn who_is(
    run: &Run<'_>,
    name: &str,
    role: Option<Role>,
    prefer: Option<Who>,
) -> Result<Who, ServiceError> {
    if name.is_empty() {
        return Ok(Who::Nobody);
    }
    let mut found: Vec<(Who, bool)> = Vec::new();

    let (parties, exact) = accounts_of(run, name, "any_party");
    let is = |wanted: AccountType| {
        parties
            .iter()
            .any(|o| account_type(run, &o.key).is_some_and(|account_type| account_type == wanted))
    };
    match (is(AccountType::Buyer), is(AccountType::Seller)) {
        (true, true) => found.push((Who::Both, exact)),
        (true, false) => found.push((Who::Buyer, exact)),
        (false, true) => found.push((Who::Seller, exact)),
        (false, false) => {}
    }
    if !matches!(resolve::find_payable_khata(run, name)?, Found::Nothing) {
        found.push((Who::Payable, true));
    }
    for (who, role) in [(Who::Lent, "money_lent"), (Who::Khata, "separate_khata")] {
        let (accounts, exact) = accounts_of(run, name, role);
        if !accounts.is_empty() {
            found.push((who, exact));
        }
    }
    if !matches!(engine::find_partner(run, name), Found::Nothing) {
        let typed = engine::name_words(name);
        let exact = engine::partner_options(run)
            .iter()
            .any(|o| engine::whole_name(o, &typed));
        found.push((Who::Partner, exact));
    }
    if !matches!(
        resolve::find_in_scope(run, SearchScope::ExpenseHead, 'h', name)?,
        Found::Nothing
    ) {
        found.push((Who::Head, false));
    }

    // The kind he named picks the record of that kind: "ans ke alag khate" is the khata of Ans, not
    // the buyer; "adnan ne sarmaya" is the partner, not the seller (plan 114 18.1).
    if let Some(wanted) = prefer
        && found.iter().any(|(who, _)| *who == wanted)
    {
        return Ok(wanted);
    }
    let best = found
        .iter()
        .find(|(_, exact)| *exact)
        .or_else(|| found.first());
    // A name in no list is what he called it, when he did.
    Ok(best.map_or(
        match role {
            Some(Role::Buyer) => Who::Buyer,
            Some(Role::Seller) => Who::Seller,
            Some(Role::Khata) => Who::Khata,
            None => Who::Unknown,
        },
        |(who, _)| *who,
    ))
}

fn account_type(run: &Run<'_>, key: &str) -> Option<AccountType> {
    let id = key.strip_prefix('a')?.parse::<i64>().ok()?;
    accounts::get(&run.snap, id)
        .ok()
        .map(|row| row.account_type)
}

#[cfg(test)]
mod tests {
    use super::{Who, money, own_money};
    use crate::draft::DraftAction;
    use crate::draft::frame::{Direction, Kind};

    use Direction::{Add, Gave, None as NoWay, Took};

    #[test]
    fn the_table_of_plan_114_section_18() {
        for (who, direction, action) in [
            (Who::Buyer, Took, DraftAction::Receipt),
            (Who::Seller, Gave, DraftAction::Payment),
            (Who::Buyer, Add, DraftAction::Advance),
            (Who::Seller, Add, DraftAction::Advance),
            (Who::Buyer, Gave, DraftAction::Advance),
            // The wrong side: the وصولی card refuses a seller with the reason.
            (Who::Seller, Took, DraftAction::Receipt),
            (Who::Buyer, NoWay, DraftAction::Entry),
            (Who::Seller, NoWay, DraftAction::Entry),
            (Who::Both, Gave, DraftAction::Entry),
            (Who::Both, Add, DraftAction::Advance),
            (Who::Unknown, Add, DraftAction::Advance),
        ] {
            assert_eq!(
                money(who, Kind::Unnamed, direction),
                Some(action),
                "{who:?} {direction:?}"
            );
        }
        for who in [Who::Buyer, Who::Seller] {
            assert_eq!(money(who, Kind::Peshgi, NoWay), Some(DraftAction::Advance));
            assert_eq!(money(who, Kind::Peshgi, Took), Some(DraftAction::Receipt));
        }
    }

    #[test]
    fn money_from_home_comes_in_and_a_promise_to_return_does_not() {
        for (said, way, action) in [
            ("ghar se 50000 aaye", Took, DraftAction::PersonalReturn),
            ("ghar ke 500 wapas kiye", Took, DraftAction::PersonalReturn),
            (
                "ali ne ghar ke liye 5000 liye",
                Gave,
                DraftAction::PersonalExpense,
            ),
            (
                "ali ne ghar ke liye 5000 liye, wapas karega",
                Took,
                DraftAction::PersonalExpense,
            ),
        ] {
            assert_eq!(own_money(said, way), action, "{said}");
        }
        assert_eq!(
            money(Who::Buyer, Kind::Kharcha, Took),
            Some(DraftAction::Entry)
        );
    }

    #[test]
    fn money_that_came_in_never_pays_out() {
        for kind in [Kind::Unnamed, Kind::Kharcha, Kind::Peshgi] {
            assert_eq!(money(Who::Head, kind, Took), None, "{kind:?}");
        }
        assert_eq!(
            money(Who::Khata, Kind::Kharcha, Took),
            Some(DraftAction::KhataIn)
        );
    }

    #[test]
    fn general_is_never_picked_from_a_name_and_a_direction() {
        let everyone = [
            Who::Nobody,
            Who::Unknown,
            Who::Buyer,
            Who::Seller,
            Who::Both,
            Who::Lent,
            Who::Khata,
            Who::Partner,
            Who::Head,
        ];
        let kinds = [Kind::Unnamed, Kind::Jornal, Kind::Wasooli, Kind::Adaigi];
        for who in everyone {
            for kind in kinds {
                for direction in [Took, Gave, Add, NoWay] {
                    assert_ne!(money(who, kind, direction), Some(DraftAction::General));
                }
            }
        }
    }
}
