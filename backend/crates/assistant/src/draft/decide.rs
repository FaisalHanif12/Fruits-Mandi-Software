//! The decision table of plan 114 Section 18.1 B (PRD FR-7.94): the app picks the entry, not the
//! model. Who the name is comes from the books; the direction and any word he named come from the
//! frame. One answer is a card, two are the one question of the type, none is a stop.

use mandi_services::ServiceError;
use mandi_services::accounts;
use mandi_services::core::accounts::AccountType;
use mandi_services::core::error::{ErrorCode, FieldError};
use mandi_services::core::search::SearchScope;

use mandi_services::domain::figures::{self, NumberUnit};

use super::engine::{self, Found, Read};
use super::frame::{Direction, Frame, Kind, Role, Step};
use super::state::CardState;
use super::{DraftAction, FieldSource, hear, list, resolve};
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
    // "naya gahak ali ka khata bana do us mein 50k add kar do" is a new account, whatever kind the
    // model gave it: never پیشگی, never ادھار رقم (plan 114 Section 21).
    if frame.step == Step::None
        && matches!(
            frame.kind,
            Kind::Unnamed
                | Kind::Peshgi
                | Kind::Udhar
                | Kind::UdharPerson
                | Kind::Wasooli
                | Kind::Adaigi
        )
        && makes_an_account(question)
    {
        return Ok(Decision::Entry(DraftAction::Account));
    }
    if let Some(action) = named_record(frame, question) {
        // "ali naam ka naya banda ... udhar lena hai 5000": a new person of ادھار رقم has no amount
        // box, so this is the money lent to him. He is not in the books, so the card says so, keeps
        // the amount and adds him (plan 114 Section 21). Money coming in, or a word of an old
        // balance or of a return, is never read as money lent.
        // "naya banda add kro jis ne udhar lena hai": a new man who borrows, whatever side the model
        // guessed. With a word of a side ("gahak") he is an account.
        let borrower = action == DraftAction::MoneyLentPerson
            || (action == DraftAction::Account && new_borrower(question));
        if borrower
            && !frame.amount.is_empty()
            && frame.direction != Direction::Took
            && !mentions_opening(question)
            && !says(question, &RETURNED)
            && !says(question, &FROM)
            && !says(question, &OLD_OR_BACK)
        {
            return Ok(Decision::Entry(DraftAction::MoneyLent));
        }
        return Ok(Decision::Entry(action));
    }
    if let Some(decision) = venture(frame) {
        return Ok(decision);
    }
    // A role is said of a new account only. "ek buyer shahid islamabad wala add kar dena": with no
    // money, no way and a name that is no record, he asks for the account (plan 114 N29).
    if frame.kind == Kind::Unnamed
        && frame.step == Step::None
        && matches!(frame.role, Some(Role::Buyer | Role::Seller))
        && frame.amount.is_empty()
        && frame.direction == Direction::None
        && !frame.who.trim().is_empty()
        && (hear::says_create(question) || says(question, &ADD))
        && !engine::is_record(run, frame.who.trim())?
    {
        return Ok(Decision::Entry(DraftAction::Account));
    }
    // "ghar ke liye", "zaati": a partner's own money, whatever the name also matches.
    // "usman ne zaati wale 2000 wapis diye": the model called it a loan, the words say it is his own.
    let personal = matches!(frame.kind, Kind::Unnamed | Kind::Kharcha | Kind::Udhar)
        && says(question, &PERSONAL);
    if personal && !matches!(engine::find_partner(run, frame.who.trim()), Found::Nothing) {
        return Ok(Decision::Entry(own_money(question, frame.direction)));
    }
    // "usman wale ki capital add krdo": the capital he said, when the model left the kind out. It is a
    // partner's (plan 114 Section 21).
    let capital_said = frame.kind == Kind::Unnamed && says(question, &CAPITAL);
    let prefer = prefer_of(frame).or(capital_said.then_some(Who::Partner));
    let who = who_is(run, frame.who.trim(), frame.role, prefer)?;
    if personal && matches!(who, Who::Nobody | Who::Unknown) {
        return Ok(Decision::Entry(own_money(question, frame.direction)));
    }
    // "saeed ko udhar 2000": the kind he said on the line of this entry, when the model left it out
    // (plan 114 M13, BK-L05).
    let lent_said = frame.kind == Kind::Unnamed
        && frame.direction != Direction::Took
        && says_lent_on_its_line(question, frame.who.trim());
    // A staff member is no person of ادھار رقم: he is told so, no card (plan 114 17.6).
    if (frame.kind == Kind::Udhar || lent_said)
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
    let kind = if lent_said && who == Who::Lent {
        Kind::Udhar
    } else if capital_said && who == Who::Partner {
        Kind::Sarmaya
    } else if fits(frame.kind, who) {
        frame.kind
    } else {
        Kind::Unnamed
    };
    // A khata or a partner's money: his words say the way ("nikale" is out, "dala" is in) and win
    // over the model's, which said "took" for "ans ke alag khate se 3000 nikale" (BK-A01).
    let said = if matches!(kind, Kind::AlagKhata | Kind::Sarmaya) {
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
        // ادائیگی is to a seller only: a name that is only a head of expense is a دکان خرچہ (PRD
        // FR-7.94).
        (Kind::Adaigi, Who::Head) => DraftAction::ShopExpense,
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

/// True when the words ask to make a new khata: a word of making with "khata", and no word of an
/// entry beside it (پیشگی, ادھار, الگ).
fn makes_an_account(question: &str) -> bool {
    const BOOK: [&str; 7] = [
        "khata",
        "khatta",
        "account",
        "کھاتہ",
        "کھاتا",
        "اکاؤنٹ",
        "کھاتہ",
    ];
    const MAKING: [&str; 14] = [
        "bana",
        "banao",
        "bnao",
        "banado",
        "banayen",
        "banain",
        "kholo",
        "kholen",
        "naya",
        "بنا",
        "بناؤ",
        "بنائیں",
        "کھولیں",
        "نیا",
    ];
    const ENTRY: [&str; 12] = [
        "peshgi",
        "advance",
        "udhar",
        "udhaar",
        "alag",
        "wasooli",
        "adaigi",
        "پیشگی",
        "ادھار",
        "الگ",
        "وصولی",
        "ادائیگی",
    ];
    one_entry(question)
        && says(question, &BOOK)
        && says(question, &MAKING)
        && !says(question, &ENTRY)
}

/// True when he asks to add a new man who borrows, with no word of a side.
pub(super) fn new_borrower(question: &str) -> bool {
    hear::says_create(question)
        && hear::says_lent(question)
        && says(question, &NEW_MAN)
        && !question
            .split_whitespace()
            .any(|word| hear::side_word_of(word).is_some())
}

/// A partner's capital, said by name.
const CAPITAL: [&str; 3] = ["capital", "sarmaya", "سرمایہ"];

/// The words for a man, with no side: "naya banda".
const NEW_MAN: [&str; 6] = ["banda", "aadmi", "shakhs", "بندہ", "آدمی", "شخص"];

/// Words of an old balance, of the past or of a return: an amount beside them is no new loan.
const OLD_OR_BACK: [&str; 26] = [
    "baki",
    "baaki",
    "baqi",
    "bakaya",
    "bakaye",
    "pichle",
    "pichla",
    "taraf",
    "tha",
    "thi",
    "thay",
    "the",
    "return",
    "lauta",
    "lautaya",
    "chuka",
    "chukaya",
    "باقی",
    "بقایا",
    "پچھلے",
    "طرف",
    "تھا",
    "تھی",
    "تھے",
    "لوٹا",
    "چکا",
];

/// "us se udhar lena hai": money owed to the shop already, never a new loan.
const FROM: [&str; 2] = ["se", "سے"];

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
        which_one(run, card, frame.who.trim(), frame.direction, question);
    }
    // His own word for the kind ("peshgi") takes off the people the save would refuse; a loose word
    // ("jama", "add") takes nobody off: the card asks which one and the choice sets the kind.
    if frame.kind == Kind::Peshgi {
        let words = card.party_words.clone().unwrap_or_default();
        engine::narrow_to_takers(run, card, &words);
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
    let name = frame.who.trim();
    card.creates_person =
        (card.action == DraftAction::MoneyLent && new_borrower(question) && !name.is_empty())
            .then(|| name.to_owned());
    if card.action == DraftAction::Account && sides_disagree(question) {
        card.sides_disagree = true;
        card.set("opening_side", "", FieldSource::Card);
        card.needs.push("opening_side".to_owned());
    }
    // The words of the whole message are read for one entry only: in a list they are a neighbour's.
    let alone = one_entry(question);
    if alone && card.has("head") && card.text("head").is_empty() {
        // "kar aya mein likho": the head he names in his message, whatever words the model put in the
        // box (plan 114 K33).
        if let Some(key) = engine::head_in_words(run, question) {
            card.set("head", &key, FieldSource::Question);
            clear_asks(card);
        }
    }
    // "usman wale ki capital" with no name from the model: the one partner his words name.
    if alone
        && frame.who.trim().is_empty()
        && card.has("partner")
        && card.text("partner").is_empty()
        && let Found::One(key) = engine::find_partner(run, question)
    {
        card.set("partner", &key, FieldSource::Question);
        clear_asks(card);
    }
    if alone && frame.who.trim().is_empty() && card.has("person") && card.text("person").is_empty()
    {
        lent_from_the_words(run, card, question);
    }
    if alone && card.action == DraftAction::Account {
        city_from_the_words(run, card, question);
    }
    if alone && card.action == DraftAction::Khata {
        name_from_the_words(run, card, question, frame);
    }
    if alone && card.action == DraftAction::PayableKhataPayment {
        payable_from_the_words(run, card, question, frame);
    }
    if card.action == DraftAction::Fruit {
        fruit_from_the_words(run, card, question, frame);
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

/// True when his words give a new account's amount both sides ("us ne dene hain ... hum ne dene
/// hain", "jama banam"): neither is picked (PRD FR-7.98).
fn sides_disagree(question: &str) -> bool {
    let words = engine::name_words(question).join(" ");
    let said = |phrases: &[&str]| {
        phrases
            .iter()
            .any(|phrase| words.contains(&engine::name_words(phrase).join(" ")))
    };
    let hum = said(&["hum ne dene", "ham ne dene", "humne dene", "ہم نے دینے"]);
    let us = said(&["us ne dene", "uss ne dene", "usne dene", "اس نے دینے"]);
    (hum && us) || (says(question, &["banam", "بنام"]) && says(question, &["jama", "جمع"]))
}

/// True when the message holds one entry: one line, one amount of money at most, and no word that
/// joins two ("bijli 500 aur chai 200").
fn one_entry(question: &str) -> bool {
    const JOINS: [&str; 4] = ["aur", "or", "اور", "nez"];
    let amounts = figures::question_numbers(&hear::money_words(question))
        .into_iter()
        .filter(|n| matches!(n.unit, NumberUnit::Plain | NumberUnit::Amount))
        .count();
    amounts < 2 && !says(question, &JOINS) && list::lines_of(question).len() < 2
}

/// The words the card asked about are answered.
fn clear_asks(card: &mut CardState) {
    card.not_found = None;
    card.offered = None;
    card.narrow = None;
}

/// True when the line of his message that names this entry says the money was lent, and says no
/// money back and no cut.
fn says_lent_on_its_line(question: &str, name: &str) -> bool {
    let typed = engine::name_words(name);
    if typed.is_empty() {
        return false;
    }
    let lines = list::lines_of(question);
    let line = if lines.len() < 2 {
        Some(question)
    } else {
        lines.iter().map(String::as_str).find(|line| {
            let words = engine::name_words(line);
            typed.iter().all(|word| words.contains(word))
        })
    };
    line.is_some_and(|line| {
        hear::says_lent(line) && !says(line, &RETURNED) && !hear::says_cut(line)
    })
}

/// True when a word of a side ("beopari", "gahak") stands beside the name in his message, in the
/// same part of it.
fn side_word_beside(question: &str, name: &str) -> bool {
    let typed = engine::name_words(name);
    hear::parts_of(question).into_iter().any(|part| {
        let words: Vec<&str> = part.split_whitespace().collect();
        words.iter().enumerate().any(|(at, word)| {
            let own = engine::name_words(word);
            !own.is_empty()
                && own.iter().all(|w| typed.contains(w))
                && [at.checked_sub(1), at.checked_add(1)]
                    .into_iter()
                    .flatten()
                    .filter_map(|beside| words.get(beside))
                    .any(|beside| hear::side_word_of(beside).is_some())
        })
    })
}

/// "shahid islamabad wala": a city of the books before "wala" is where he is from. It goes to the
/// city box and the name keeps the rest (plan 114 N29).
fn city_from_the_words(run: &Run<'_>, card: &mut CardState, question: &str) {
    if !card.has("city") || !card.text("city").is_empty() {
        return;
    }
    let words: Vec<&str> = question
        .split_whitespace()
        .map(|word| word.trim_matches(|c: char| !c.is_alphanumeric()))
        .collect();
    let found = words.windows(2).find_map(|pair| {
        let [city, wala] = pair else {
            return None;
        };
        if !WALA.contains(&wala.to_lowercase().as_str()) {
            return None;
        }
        let mut probe = card.clone();
        matches!(
            engine::read_into(run, &mut probe, "city", city),
            Ok(Read::Filled)
        )
        .then(|| (probe.text("city").to_owned(), engine::name_words(city)))
    });
    let Some((key, city)) = found else {
        return;
    };
    card.set("city", &key, FieldSource::Question);
    // The city's own word, if the model left it in the name, goes out of it.
    let name = if card.text("name_en").is_empty() {
        card.text("name_ur")
    } else {
        card.text("name_en")
    };
    let rest: Vec<&str> = name
        .split_whitespace()
        .filter(|word| {
            !WALA.contains(&word.to_lowercase().as_str())
                && !engine::name_words(word).iter().any(|w| city.contains(w))
        })
        .collect();
    if rest.len() == name.split_whitespace().count() || rest.is_empty() {
        return;
    }
    let rest = rest.join(" ");
    card.set("name_ur", "", FieldSource::Card);
    card.set("name_en", "", FieldSource::Card);
    engine::set_name(run, card, &rest);
}

/// The words that stand between a place and a person: "islamabad wala".
const WALA: [&str; 6] = ["wala", "wale", "wali", "والا", "والے", "والی"];

/// The words of a command to make a khata: what is left of the message beside them is its name.
const KHATA_COMMAND: [&str; 36] = [
    "alag",
    "khata",
    "khatta",
    "khate",
    "account",
    "banao",
    "bana",
    "banado",
    "banayen",
    "banain",
    "banaiye",
    "kholo",
    "khol",
    "add",
    "karo",
    "kar",
    "karna",
    "do",
    "den",
    "dein",
    "dena",
    "naya",
    "nayi",
    "ek",
    "ka",
    "ke",
    "ki",
    "الگ",
    "کھاتہ",
    "کھاتے",
    "بنائیں",
    "بناؤ",
    "بنا",
    "نیا",
    "ایک",
    "کا",
];

/// "خاندانی کھاتہ الگ بنائیں" and the model gave no name: the one or two words left of the command
/// are the name (plan 114 N10, N11).
fn name_from_the_words(run: &Run<'_>, card: &mut CardState, question: &str, frame: &Frame) {
    if !frame.who.is_empty() || !card.text("name_ur").is_empty() || !card.text("name_en").is_empty()
    {
        return;
    }
    let left: Vec<&str> = question
        .split_whitespace()
        .map(|word| word.trim_matches(|c: char| !c.is_alphanumeric()))
        .filter(|word| !word.is_empty() && !KHATA_COMMAND.contains(&word.to_lowercase().as_str()))
        .collect();
    if (1..=2).contains(&left.len()) && !left.iter().any(|w| w.chars().any(|c| c.is_ascii_digit()))
    {
        engine::set_name(run, card, &left.join(" "));
    }
}

/// "saeed wale ka udhar" with no name from the model: the one person of ادھار رقم a whole word of
/// his message names. With two, the box stays open.
fn lent_from_the_words(run: &Run<'_>, card: &mut CardState, question: &str) {
    let mut named: Vec<String> = Vec::new();
    for word in engine::name_words(question) {
        if let Ok(Found::One(key)) = resolve::find_lent_person(run, &word)
            && !named.contains(&key)
        {
            named.push(key);
        }
    }
    if let [only] = named.as_slice() {
        card.set("person", only, FieldSource::Question);
        clear_asks(card);
    }
}

/// "munshiana 900 ada kar do": the payable khata the model's name or a word of the message is.
fn payable_from_the_words(run: &Run<'_>, card: &mut CardState, question: &str, frame: &Frame) {
    if !card.has("khata") || !card.text("khata").is_empty() {
        return;
    }
    for words in std::iter::once(frame.who.trim()).chain(question.split_whitespace()) {
        if let Ok(Found::One(key)) = resolve::find_payable_khata(run, words) {
            card.set("khata", &key, FieldSource::Question);
            clear_asks(card);
            return;
        }
    }
}

/// The words the model used for the shop fruit came from, when they are not one of the choices.
const SHOP_KEYS: [&str; 5] = ["source", "shop", "dukan", "shop_name", "agent"];

/// The words for a shop.
const SHOP_NOUNS: [&str; 5] = ["dukan", "dukaan", "shop", "store", "دکان"];

/// True when a word of a shop stands right after these words in his message.
fn followed_by_a_shop(question: &str, words: &str) -> bool {
    let typed = engine::name_words(words);
    let said = engine::name_words(question);
    !typed.is_empty()
        && said.windows(typed.len().saturating_add(1)).any(|run_of| {
            run_of.starts_with(&typed) && run_of.last().is_some_and(|next| says(next, &SHOP_NOUNS))
        })
}

/// Words that name the shop itself and no other one.
const OWN_SHOP: [&str; 9] = [
    "hamari",
    "apni",
    "apna",
    "hamara",
    "shop",
    "dukan",
    "دکان",
    "اپنی",
    "ہماری",
];

/// "al rehman dukan se": another shop, whose name is looked up, so that "not found" says so, never an
/// empty box (plan 114 S08). The first line's item and the partner it is for come with it.
fn fruit_from_the_words(run: &Run<'_>, card: &mut CardState, question: &str, frame: &Frame) {
    let said = |key: &str| {
        frame
            .words
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, value)| value.as_str())
    };
    if card.text("item").is_empty()
        && let Some(item) = said("l1_item")
    {
        let _ = engine::read_into(run, card, "item", item);
    }
    if !card.text("partner").is_empty() && card.text("for").is_empty() {
        card.set("for", "partner", FieldSource::Question);
    }
    let Some((key, shop)) = SHOP_KEYS
        .iter()
        .find_map(|key| said(key).map(|shop| (*key, shop)))
    else {
        return;
    };
    // "ghar bhej di" is no shop (RU-S06): a shop is named by the box it came in, or by a word of a
    // shop in or after it.
    let other = engine::name_words(shop)
        .iter()
        .any(|word| !says(word, &OWN_SHOP))
        && (key != "source" || says(shop, &SHOP_NOUNS) || followed_by_a_shop(question, shop));
    if !other || !card.text("agent").is_empty() {
        return;
    }
    card.set("source", "other_shop", FieldSource::Question);
    if !matches!(
        engine::read_into(run, card, "agent", shop),
        Ok(Read::Filled)
    ) {
        engine::mark_not_found(run, card, "agent", shop);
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
pub(super) fn which_one(
    run: &Run<'_>,
    card: &mut CardState,
    name: &str,
    direction: Direction,
    question: &str,
) {
    // "adnan beopari": the word of his side says which of the two he means (plan 114 M16).
    if !card.has("party") || side_word_beside(question, name) {
        return;
    }
    let Some(mut options) = two_things(run, name) else {
        return;
    };
    // A partner's button stays: it makes his own entry. An account stays when a پیشگی takes it, or
    // when his own words did not name the kind (a loose word never drops a person).
    if card.action == DraftAction::Advance {
        options.retain(|o| !o.key.starts_with('a') || engine::takes_card(run, card, &o.key));
    }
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
    // "jo mani aya tha": the whole name is the one without the words around it (plan 114 W27).
    let typed = engine::name_words(name);
    let short = resolve::short_name(name).map(|s| engine::name_words(&s));
    let named = |option: &AnswerOption| {
        engine::whole_name(option, &typed)
            || short
                .as_ref()
                .is_some_and(|short| engine::whole_name(option, short))
    };
    let exact = options.iter().any(named);
    if exact {
        options.retain(named);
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
