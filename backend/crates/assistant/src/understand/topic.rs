//! Whether a question says anything about the books or the app (plan 108, Umar 30-11-2026: strong
//! guardrails). A question with words from outside the app (the weather, a game, news, a recipe)
//! and no such word is refused by the app with the fixed words, before any model call; and a
//! model answer that reads nothing of the books is never shown for a question with no such word.
//!
//! Example: "mosam kaisa hai" has none; "aaj mosam kharab hai, bikri kitni hui" has "bikri".

use super::lexicon::{Cue, key};
use super::scan::Scan;

/// The word groups of the lexicon that are about the books or the app: parties, sales, money,
/// stock, reports, screens and changes to an entry. The others (how, what, show, advice words,
/// the outside words) say nothing about either.
// Not the screen-name and ask-name groups: they mark single small words ("aaj", "ki").
const BOOKS_CUES: &[Cue] = &[
    Cue::Print,
    Cue::PrintObject,
    Cue::PrintVerb,
    Cue::WriteStrong,
    Cue::RoleBuyer,
    Cue::RoleSeller,
    Cue::RolePartner,
    Cue::RoleGarden,
    Cue::RoleTrip,
    Cue::RoleStaff,
    Cue::RoleKhata,
    Cue::Guests,
    Cue::RoleItem,
    Cue::ManyBuyers,
    Cue::ManySellers,
    Cue::ManyItems,
    Cue::Sold,
    Cue::Deducted,
    Cue::PayCredit,
    Cue::PayCash,
    Cue::PaidSpot,
    Cue::PaidVerb,
    Cue::LeftOn,
    Cue::Bought,
    Cue::Balance,
    Cue::Pending,
    Cue::Sale,
    Cue::SalePlural,
    Cue::Commission,
    Cue::Laga,
    Cue::HeadsWise,
    Cue::Dues,
    Cue::Collection,
    Cue::Received,
    Cue::Payable,
    Cue::Advance,
    Cue::Stock,
    Cue::Goods,
    Cue::Unit,
    Cue::Money,
    Cue::Chukta,
    Cue::Cash,
    Cue::Capital,
    Cue::PartnerTotal,
    Cue::PartnerShare,
    Cue::Profit,
    Cue::Expense,
    Cue::FruitTaken,
    Cue::FruitWord,
    Cue::VegetableWord,
    Cue::MoneyLent,
    Cue::DeadAmount,
    Cue::Rate,
    Cue::DaySummary,
    Cue::DayBook,
    Cue::TrialBalance,
    Cue::ByCity,
    Cue::Ledger,
    Cue::Statement,
    Cue::PartnerTaken,
    Cue::ReportName,
    Cue::Journal,
    Cue::TruckNo,
];

/// Words about the app and the shop that no group holds.
const APP_WORDS: &[&str] = &[
    "app",
    "software",
    "screen",
    "button",
    "shortcut",
    "backup",
    "restore",
    "password",
    "login",
    "setting",
    "settings",
    "urdu",
    "english",
    "language",
    "dashboard",
    "khata",
    "khaata",
    "hisab",
    "hisaab",
    "dukan",
    "dukaan",
    "shop",
    "mandi",
    "arhti",
    "paisa",
    "paise",
    "raqam",
    "rakam",
    "rupay",
    "rupaye",
    "rupees",
    "entry",
    "udhar",
    "udhaar",
    "gahak",
    "beopari",
    "ایپ",
    "سکرین",
    "بٹن",
    "پاسورڈ",
    "کھاتہ",
    "کھاتے",
    "حساب",
    "دکان",
    "منڈی",
    "رقم",
    "پیسے",
    "روپے",
    "اندراج",
    "گاہک",
    "بیوپاری",
    "ادھار",
];

/// "How many days": with a sale word, the days that had a sale are counted (plan 108).
const HOW_MANY_DAYS: &[&str] = &[
    "kitne din",
    "kitne dino",
    "kitne dinon",
    "kitny din",
    "kitnay din",
    "kitne days",
    "how many days",
    "number of days",
    "کتنے دن",
    "کتنے دنوں",
];

/// True for "kitne din ki bikri": how many days had a sale.
pub(super) fn sale_days_asked(scan: &Scan) -> bool {
    scan.hits
        .iter()
        .any(|h| matches!(h.cue, Cue::Sale | Cue::SalePlural))
        && HOW_MANY_DAYS.iter().any(|phrase| {
            let words: Vec<String> = phrase.split(' ').map(key).collect();
            super::what::find_run(&scan.words, &words).is_some()
        })
}

/// True when a word of the books or the app is in the question.
pub(super) fn about_the_books(scan: &Scan) -> bool {
    scan.hits
        .iter()
        .any(|h| !h.fuzzy && BOOKS_CUES.contains(&h.cue))
        || scan
            .words
            .iter()
            .any(|w| APP_WORDS.iter().any(|a| key(a) == *w))
}
