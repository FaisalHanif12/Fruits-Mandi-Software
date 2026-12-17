//! Words that make a message no write now (plan 114 18.5, the break run): it says something was NOT
//! done or must not be done, it asks "how much", or it takes back a number it just said.
//! Pure, like `hear`: it reads words, never the books.
//!
//! Example: "bijli ka bill abhi nahi diya, 3000 baaki hai" is not a bill paid; "naya khata mat
//! kholna" is not a new account; "haroon ne kitne diye 5000?" is a question; in "haroon se 3000
//! nahi 4000 wasooli" the 3000 is taken back and the entry is 4000.

use std::collections::HashSet;

use mandi_services::core::error::ErrorCode;
use mandi_services::domain::figures::{self, NumberUnit};

use crate::answer::EntryScreen;

use super::{
    AmountButton, MoneyWay, Token, advance_words, bill_words, buyer_words, by_words, came_words,
    capital_words, expense_words, gave_words, has_digit, out_of_words, payment_words,
    receipt_words, return_words, seller_words, set, to_words, tokens, took_words, unit_words,
    we_words, western_digits, withdrew_words,
};

macro_rules! guard_words {
    ($name:ident, [$($w:expr),* $(,)?]) => {
        fn $name() -> &'static HashSet<String> {
            static CELL: std::sync::OnceLock<HashSet<String>> = std::sync::OnceLock::new();
            CELL.get_or_init(|| set(&[$($w),*]))
        }
    };
}

// "nai" is left out: it is "new" as often as it is "no".
guard_words!(
    no_words,
    [
        "nahi", "nahin", "nhi", "nahee", "na", "mat", "نہیں", "نہی", "نہ", "مت"
    ]
);
// "mat" forbids whatever follows: "akram ko 5000 mat do".
guard_words!(forbid_words, ["mat", "مت"]);
// "pichle baqaye se mat kaat" forbids the cut, not the entry.
guard_words!(
    cut_words,
    [
        "kaat", "kaato", "kato", "kat", "katna", "kaatna", "minha", "کاٹ", "کاٹو", "منہا"
    ]
);
// The scale words: "nahi do hazar" is "no, 2000", and "do" there is no verb.
guard_words!(
    scale_words,
    [
        "hazar", "hazaar", "lakh", "lac", "sau", "crore", "karor", "ہزار", "لاکھ", "سو", "کروڑ"
    ]
);
// A word that sits between the "no" and its verb: "abhi nahi diya" has it before, "nahi to diya" in.
guard_words!(
    soft_words,
    ["to", "hi", "abhi", "ab", "bhi", "tak", "تو", "ہی"]
);
// The verbs of an entry. "do" is left out: it is also "two".
guard_words!(
    act_words,
    [
        "diya",
        "diye",
        "di",
        "dia",
        "die",
        "liya",
        "liye",
        "li",
        "lia",
        "lie",
        "hua",
        "hui",
        "hue",
        "kiya",
        "kiye",
        "ki",
        "kia",
        "kie",
        "kholna",
        "kholo",
        "khol",
        "banana",
        "banao",
        "bana",
        "karna",
        "karo",
        "kar",
        "karna",
        "likhna",
        "likho",
        "likh",
        "dena",
        "denge",
        "dega",
        "degi",
        "lena",
        "lenge",
        "lega",
        "legi",
        "bhejna",
        "bheja",
        "bheji",
        "bhejo",
        "aya",
        "aaya",
        "aye",
        "aaye",
        "mila",
        "mile",
        "gaya",
        "gayi",
        "gaye",
        "ada",
        "جمع",
        "دیا",
        "دیے",
        "لیا",
        "لیے",
        "ہوا",
        "ہوئی",
        "کیا",
        "کیے",
        "کھولنا",
        "کھولو",
        "بنانا",
        "بناؤ",
        "کرنا",
        "کرو",
        "لکھو"
    ]
);
guard_words!(
    leave_words,
    ["rehne", "rahne", "chhor", "chor", "رہنے", "چھوڑ"]
);
// Another person named by a pronoun: "akram ne usko 5000 diye" has two people.
guard_words!(
    object_words,
    [
        "usko",
        "unko",
        "isko",
        "inko",
        "unhe",
        "inhe",
        "use",
        "اسے",
        "انہیں"
    ]
);
guard_words!(leave_with, ["do", "dein", "den", "دو", "دیں"]);
guard_words!(
    how_much_words,
    ["kitna", "kitni", "kitne", "kitna", "کتنا", "کتنی", "کتنے"]
);

/// True when his words say it was not done, or must not be done: "bijli ka bill abhi nahi diya",
/// "naya khata mat kholna", "rehne do". "3000 nahi 4000" is a correction, not this: no verb follows
/// the "nahi".
#[must_use]
pub fn says_not_done(input: &str) -> bool {
    let toks = tokens(&western_digits(input));
    // "do" is a verb ("nahi do") and a number ("nahi do hazar"): it is a verb only without a scale
    // word after it.
    let verb = |at: usize| {
        toks.get(at).is_some_and(|t| {
            act_words().contains(&t.key)
                || (leave_with().contains(&t.key)
                    && !toks
                        .get(at.saturating_add(1))
                        .is_some_and(|n| scale_words().contains(&n.key)))
        })
    };
    let number_after = |at: usize| {
        toks.iter()
            .skip(at)
            .any(|t| t.raw.chars().any(|c| c.is_ascii_digit()))
    };
    toks.iter().enumerate().any(|(at, t)| {
        let next = at.saturating_add(1);
        let after = at.saturating_add(2);
        let soft_next = toks
            .get(next)
            .is_some_and(|n| soft_words().contains(&n.key));
        let no = no_words().contains(&t.key);
        (no && (verb(next) || (soft_next && verb(after))))
            || (matches!(t.key.as_str(), "nai" | "ni")
                && toks.get(next).is_some_and(|n| past_verbs().contains(&n.key)))
            // "mat" forbids whatever follows it.
            || (forbid_words().contains(&t.key)
                && !toks.get(next).is_some_and(|n| cut_words().contains(&n.key)))
            // "akram ne 5000 diye nahi abhi tak": the verb stands first and no number follows.
            // "diye na?" is no denial: it asks "they paid, did they not?".
            || (no
                && !matches!(t.key.as_str(), "na" | "نہ")
                && at.checked_sub(1).is_some_and(verb)
                && !number_after(next)
                // "banao, nahi nahi seller banao" says it again: it is a correction.
                && !(next..toks.len()).any(verb))
            || (leave_words().contains(&t.key)
                && toks.get(next).is_some_and(|n| leave_with().contains(&n.key)))
    }) || denies_after_the_verb(input)
        || says_a_plan(input)
}

// A plan or a promise: it has not happened yet. A list of words is safe here: it can only stop a
// card, never make one. A lone "گا", "گی" or "گے" is the Urdu future ("دے گا", "ہو گی").
guard_words!(
    plan_words,
    [
        "hogi",
        "hoga",
        "honge",
        "hongi",
        "dega",
        "degi",
        "denge",
        "dengi",
        "dedega",
        "dedegi",
        "dedenge",
        "dunga",
        "dungi",
        "karega",
        "karegi",
        "karenge",
        "kardega",
        "kardegi",
        "kardenge",
        "karunga",
        "karungi",
        "bhejega",
        "bhejegi",
        "bhejenge",
        "aayega",
        "aayegi",
        "aayenge",
        "ayega",
        "ayegi",
        "ayenge",
        "lega",
        "legi",
        "lenge",
        "wada",
        "waada",
        "vada",
        "promise",
        "pending",
        "later",
        "ga",
        "gi",
        "ge",
        "ہوگی",
        "ہوگا",
        "ہونگے",
        "ہونگی",
        "دیگا",
        "دیگی",
        "دینگے",
        "کریگا",
        "کریگی",
        "کرینگے",
        "وعدہ",
        "پینڈنگ",
        "گا",
        "گی",
        "گے"
    ]
);
// A plan word that also names a promise or a wait: if a verb of paying follows, it was kept.
guard_words!(
    promise_words,
    [
        "wada",
        "waada",
        "vada",
        "promise",
        "pending",
        "وعدہ",
        "پینڈنگ"
    ]
);
guard_words!(made_words, ["kiya", "kia", "kiye", "kar", "کیا", "کر"]);
// "2 din baad mein": a number of days or months is no sum of money.
guard_words!(
    time_words,
    [
        "din",
        "dino",
        "roz",
        "mahine",
        "mahina",
        "saal",
        "hafte",
        "hafta",
        "ghante",
        "minute",
        "baje",
        "tareekh",
        "دن",
        "روز",
        "مہینے",
        "مہینہ",
        "سال",
        "ہفتے",
        "ہفتہ"
    ]
);
guard_words!(
    question_asked_words,
    ["kya", "kab", "kaun", "kon", "kis", "کب", "کون", "کس"]
);

// Verbs of giving and taking that stand beside a number as an order or as a thing done.
guard_words!(order_words, ["le", "lo", "de", "دے", "لو", "لے"]);

/// True when the verb at `at` pays or takes: a verb of a thing done, an order, or "liye" as "took"
/// ("5000 liye"), not as "for" ("ghar ke liye").
fn is_paying_verb(toks: &[Token], at: usize) -> bool {
    let Some(t) = toks.get(at) else {
        return false;
    };
    let next_is_scale = toks
        .get(at.saturating_add(1))
        .is_some_and(|n| scale_words().contains(&n.key));
    let after_for = at
        .checked_sub(1)
        .and_then(|b| toks.get(b))
        .is_some_and(|p| matches!(p.key.as_str(), "ke" | "ki" | "ko" | "کے" | "کی" | "کو"));
    done_words().contains(&t.key)
        || order_words().contains(&t.key)
        || (leave_with().contains(&t.key) && !next_is_scale)
        || (t.key == "liye" && !after_for)
}

/// True when the plan word at `at` speaks about a number: the nearest number before it has no verb
/// of paying between it and the word. "3000 kal dega" and "3000 wasooli, kal hogi" do. "5000 liye,
/// agle mahine wapas karega" does not: the 5000 was taken, and the plan is of returning it. Verbs
/// that touch the plan word are part of it ("3000 jama kar dega"). A number of days is no sum.
fn plan_speaks_of_a_number(toks: &[Token], at: usize) -> bool {
    let mut touching = true;
    for back in (0..at).rev() {
        let Some(t) = toks.get(back) else {
            return false;
        };
        let of_time = toks
            .get(back.saturating_add(1))
            .is_some_and(|n| time_words().contains(&n.key));
        if (has_digit(&t.raw) || scale_words().contains(&t.key)) && !of_time {
            return true;
        }
        if is_paying_verb(toks, back) {
            if touching {
                continue;
            }
            return false;
        }
        touching = false;
    }
    false
}

/// The place of the first plan in these words, or `None`: a plan word that speaks about a number,
/// and, when `later_too`, "baad mein" after a number ("3000 baad mein").
fn plan_in(toks: &[Token], later_too: bool) -> Option<usize> {
    (0..toks.len()).find(|&at| {
        let Some(t) = toks.get(at) else {
            return false;
        };
        let later = later_too
            && matches!(t.key.as_str(), "baad" | "بعد")
            && toks
                .get(at.saturating_add(1))
                .is_some_and(|n| matches!(n.key.as_str(), "mein" | "main" | "me" | "میں"));
        // "ka wada poora kiya" and "pending bill de diya": a verb of paying follows, so it was kept.
        // "ka wada kiya" made the promise.
        let kept = promise_words().contains(&t.key)
            && !toks
                .get(at.saturating_add(1))
                .is_some_and(|n| made_words().contains(&n.key))
            && (at.saturating_add(1)..toks.len()).any(|k| is_paying_verb(toks, k));
        (plan_words().contains(&t.key) || later) && !kept && plan_speaks_of_a_number(toks, at)
    })
}

/// True when he says something will happen later about a number: "arshad ki 3000 wasooli kal
/// hogi", "arshad 3000 kal dega", "3000 baad mein". A plan beside a thing done is none ("5000 liye,
/// agle mahine wapas karega"), "akram kitna dega?" asks and "likh dena" is an order.
fn says_a_plan(input: &str) -> bool {
    let western = western_digits(input);
    if western.contains('?') || western.contains('\u{061f}') {
        return false;
    }
    let toks = tokens(&western);
    if toks
        .iter()
        .any(|t| how_much_words().contains(&t.key) || question_asked_words().contains(&t.key))
    {
        return false;
    }
    // A plan word may come after the part of its number ("3000 wasooli, kal hogi"); "baad mein"
    // is read in a part ("baqi baad mein dekhenge" is chatter beside a list).
    plan_in(&toks, false).is_some()
        || parts_said(&western)
            .iter()
            .any(|part| plan_in(&tokens(part), true).is_some())
}

/// "arshad ne 3000 diye nahi, akram ne 5000 diye": a "no" right after the verb of a thing done says
/// the same as one before it, whatever another part says. "diye nahi 4000", "diye nahi, 4000 diye"
/// and "diye nahi balkay 4000" correct the amount instead, and "banao nahi nahi seller banao" the
/// words.
fn denies_after_the_verb(input: &str) -> bool {
    if !taken_back(input).is_empty() {
        return false;
    }
    let parts: Vec<Vec<Token>> = parts_said(&western_digits(input))
        .iter()
        .map(|part| tokens(part))
        .collect();
    let all: Vec<&Token> = parts.iter().flatten().collect();
    let figure = |t: &Token| t.raw.chars().any(|c| c.is_ascii_digit());
    let mut start = 0usize;
    for part in &parts {
        let verb = |t: &Token| done_words().contains(&t.key);
        for (at, t) in part.iter().enumerate() {
            let before = part.iter().take(at).rev();
            let after_verb = before
                .clone()
                .find(|b| !soft_words().contains(&b.key))
                .is_some_and(verb);
            if !(after_verb && after_no_words().contains(&t.key)) {
                continue;
            }
            let mut rest = all
                .iter()
                .skip(start.saturating_add(at).saturating_add(1))
                .filter(|n| !soft_words().contains(&n.key));
            let next = rest.next();
            let scaled = rest.next().is_some_and(|n| scale_words().contains(&n.key));
            let corrects = next.is_some_and(|n| {
                figure(n)
                    || scaled
                    || scale_words().contains(&n.key)
                    || no_words().contains(&n.key)
                    || rather_words().contains(&n.key)
            });
            if !corrects
                && (!part.iter().skip(at.saturating_add(1)).any(verb)
                    || part.iter().take(at).any(figure))
            {
                return true;
            }
        }
        start = start.saturating_add(part.len());
    }
    false
}

/// True when he forbids the cut: "pichle baqaye se mat kaat", "baqaye se nahi kaatna". The entry is
/// still written, but the balance is not cut.
#[must_use]
pub fn forbids_the_cut(input: &str) -> bool {
    let toks = tokens(input);
    toks.iter().enumerate().any(|(at, t)| {
        no_words().contains(&t.key)
            && (1..=2).any(|n| {
                toks.get(at.saturating_add(n))
                    .is_some_and(|c| cut_words().contains(&c.key))
            })
    })
}

guard_words!(
    fruit_pack_words,
    [
        "peti",
        "petiyan",
        "petian",
        "kilo",
        "kg",
        "maan",
        "dabba",
        "crate",
        "پیٹی",
        "پیٹیاں",
        "کلو"
    ]
);
guard_words!(fruit_rate_words, ["rate", "reit", "bhao", "ریٹ", "بھاؤ"]);
// Words of another deal: a sale, a purchase, a garden, a trip, a receipt.
guard_words!(
    other_deal_words,
    [
        "becha",
        "bech",
        "beche",
        "bechi",
        "bika",
        "bike",
        "bikri",
        "kharid",
        "kharide",
        "kharida",
        "bagh",
        "safar",
        "trip",
        "wasooli",
        "بیچا",
        "بیچے",
        "بکری",
        "خرید",
        "خریدے",
        "باغ",
        "سفر",
        "وصولی"
    ]
);

/// True when the words are of fruit a person took, not a deal: a count of boxes or kilos and a
/// rate, with no word of a sale, a purchase, a garden or a trip ("usman ke liye 2 peti aam
/// 1500 rate"). With a partner's name it is fruit taken (PRD FR-12.11), never a sale.
#[must_use]
pub fn says_fruit_taken(input: &str) -> bool {
    let toks = tokens(input);
    let any = |set: &std::collections::HashSet<String>| toks.iter().any(|t| set.contains(&t.key));
    any(fruit_pack_words()) && any(fruit_rate_words()) && !any(other_deal_words())
}

/// True when the word is "hazar" or its spellings.
#[must_use]
pub(super) fn is_hazar_word(key: &str) -> bool {
    hazar_words().contains(key)
}

/// True when the message asks "how much" ("haroon ne kitne diye 5000?"): it is a question, even
/// when it holds a number and a word of money.
#[must_use]
pub fn asks_how_much(input: &str) -> bool {
    tokens(input)
        .iter()
        .any(|t| how_much_words().contains(&t.key))
}

// Words that take back the number before them: "3000 nahi 4000", "3000 nahi balki 4000".
guard_words!(
    take_back_words,
    [
        "nahi", "nahin", "nhi", "nahee", "balki", "bulki", "matlab", "yani", "sorry", "galat",
        "ghalat", "نہیں", "نہی", "بلکہ", "مطلب", "یعنی", "غلط"
    ]
);
// Words that may stand between the "nahi" and the new number: "nahi ruko 4000", "nahi nahi 4000".
guard_words!(
    take_back_filler,
    [
        "ruko", "ruk", "wait", "oh", "arre", "are", "nahi", "nahin", "balki", "رکو"
    ]
);

/// The numbers of `question_numbers` (by place, from 0) that he took back with the next number:
/// "mani ko peshgi 3000, nahi ruko 4000" takes back number 0. Only an amount before a "nahi" and an
/// amount after it count; the amount after is the one that stays.
#[must_use]
pub fn taken_back(input: &str) -> Vec<usize> {
    let toks = tokens(&western_digits(input));
    // The place of each number among the numbers, in the order the number reader finds them.
    let numbers = figures::question_numbers(&western_digits(input));
    let money: Vec<usize> = numbers
        .iter()
        .enumerate()
        .filter(|(_, n)| matches!(n.unit, NumberUnit::Plain | NumberUnit::Amount))
        .map(|(place, _)| place)
        .collect();
    if money.len() < 2 {
        return Vec::new();
    }
    // Which word of the message is each number? Counted in the same order: a word with a digit is a
    // number, and a spoken number is not looked for here (the model keeps it).
    let at_digits: Vec<usize> = toks
        .iter()
        .enumerate()
        .filter(|(_, t)| t.raw.chars().any(|c| c.is_ascii_digit()))
        .map(|(at, _)| at)
        .collect();
    if at_digits.len() != numbers.len() {
        return Vec::new();
    }
    let mut back = Vec::new();
    for (pair, window) in at_digits.windows(2).enumerate() {
        let (Some(&first), Some(&second)) = (window.first(), window.get(1)) else {
            continue;
        };
        let between: Vec<&Token> = toks
            .iter()
            .skip(first.saturating_add(1))
            .take(second.saturating_sub(first).saturating_sub(1))
            .collect();
        let takes_back = between
            .first()
            .is_some_and(|t| take_back_words().contains(&t.key))
            && between
                .iter()
                .skip(1)
                .all(|t| take_back_filler().contains(&t.key));
        if takes_back && money.contains(&pair) && money.contains(&pair.saturating_add(1)) {
            back.push(pair);
        }
    }
    back
}

// A helper verb before the main one: "4000 le liye", "5000 de diye".
guard_words!(
    helper_words,
    ["le", "de", "lay", "kar", "karwa", "لے", "دے"]
);
// A word of the kind of entry, which may stand between the amount and its verb: "1 lakh sarmaya
// diye", "5000 udhar wapis kiye".
guard_words!(
    kind_between,
    [
        "udhar",
        "qarz",
        "karz",
        "zaati",
        "zati",
        "personal",
        "khata",
        "khate",
        "alag",
        "ادھار",
        "قرض",
        "ذاتی",
        "کھاتہ",
        "کھاتے",
        "الگ",
        "peshgi",
        "پیشگی"
    ]
);
// "ada kiye", "jama karwaye": money paid in or out, by the one who paid.
guard_words!(paid_words, ["ada", "ادا"]);
// "jama" is "put in": "akram ne 5000 jama karwaye" is money in, and "akram ko 5000 jama kar do" is
// a credit to him, which the reader does not call out.
// "diye the": the verb is of the past before the past ("had given").
guard_words!(
    had_words,
    ["the", "thi", "thay", "thy", "تھے", "تھی", "تھا"]
);
// "aa gaye": it came.
guard_words!(come_stem_words, ["aa", "a", "mil", "آ", "مل"]);
guard_words!(hazar_words, ["hazar", "hazaar", "thousand", "ہزار"]);
guard_words!(
    went_words,
    ["gaye", "gayi", "gaya", "gae", "گئے", "گئی", "گیا"]
);
guard_words!(jama_words, ["jama", "جمع"]);
guard_words!(
    did_words,
    ["kiye", "kia", "kiya", "kie", "karwaye", "کیے", "کیا"]
);
// Where the money came from or went to, which is the shop and not another person: "usman ne galle
// se 4000 liye" is the shop, "ali ko ghar se 5000 diye" is the house.
guard_words!(
    shop_words,
    [
        "dukan", "galla", "galle", "gale", "cash", "hum", "ham", "mujh", "ghar", "gharelu",
        "hamare", "mere", "apne", "دکان", "گلہ", "ہم", "گھر"
    ]
);

/// Which way an amount went, only where the words leave no doubt: the amount stands after "ko", "ne"
/// or "se" and before its verb. "akram ko 5000 diye" is out; "akram ne 5000 diye", "akram se 5000
/// aaye" and "akram ne 5000 ada kiye" are in; "usman ne 4000 liye" and "usman ne 4000 nikale" are out
/// (he took it from the shop); "saeed ne 5000 udhar wapis kiye" is in. A word of the kind of entry,
/// a helper verb ("le liye") and a unit word are skipped. Two people in one message, or a verb the
/// reader does not know, say nothing.
pub(super) fn money_way_of(input: &str) -> Option<MoneyWay> {
    let toks = tokens(&western_digits(input));
    let returned = toks.iter().any(|t| return_words().contains(&t.key));
    let at = toks.iter().position(|t| has_digit(&t.raw))?;
    // The verb: the first word after the amount that is no unit, kind, helper or return word, and
    // no hundreds of the amount itself ("25 hazar 500 diye").
    let verb_at = (at.saturating_add(1)..toks.len()).find(|&i| {
        let Some(t) = toks.get(i) else {
            return false;
        };
        let hundreds = has_digit(&t.raw)
            && i.checked_sub(1)
                .and_then(|b| toks.get(b))
                .is_some_and(|b| hazar_words().contains(&b.key));
        !(hundreds
            || unit_words().contains(&t.key)
            || helper_words().contains(&t.key)
            || kind_between().contains(&t.key)
            || capital_words().contains(&t.key)
            || advance_words().contains(&t.key)
            || receipt_words().contains(&t.key)
            || payment_words().contains(&t.key)
            || expense_words().contains(&t.key)
            || return_words().contains(&t.key))
    })?;
    let verb = toks.get(verb_at)?;
    // "rahim ko 5000 diye the wo wapas aa gaye": it was given ("the" is "had"), and it came back.
    // The words say "wapas" right before the coming, with no "nahi" before it. The way is the
    // return, once the people of the message are known to be one (below).
    let later = toks.get(verb_at.saturating_add(1)..).unwrap_or_default();
    let came_back = later.first().is_some_and(|t| had_words().contains(&t.key))
        && later.iter().enumerate().any(|(i, t)| {
            let next = later.get(i.saturating_add(1));
            let after = later.get(i.saturating_add(2));
            return_words().contains(&t.key)
                && !later.iter().take(i).any(|w| no_words().contains(&w.key))
                && (next.is_some_and(|n| came_words().contains(&n.key))
                    || (next.is_some_and(|n| come_stem_words().contains(&n.key))
                        && after.is_some_and(|n| went_words().contains(&n.key))))
        });
    // The particle before the amount, the nearest one, with the shop's own "se" passed over.
    let mut found: Option<(&Token, bool, usize)> = None;
    for back in (0..at).rev() {
        let (Some(t), before) = (
            toks.get(back),
            back.checked_sub(1).and_then(|i| toks.get(i)),
        ) else {
            continue;
        };
        if has_digit(&t.raw) {
            break;
        }
        let after_shop = before.is_some_and(|b| shop_words().contains(&b.key));
        if by_words().contains(&t.key) {
            found = Some((t, before.is_some_and(|b| we_words().contains(&b.key)), back));
            break;
        }
        if to_words().contains(&t.key) || (out_of_words().contains(&t.key) && !after_shop) {
            found = Some((t, false, back));
            break;
        }
    }
    let (particle, by_us, particle_at) = found?;
    // Another person in the message makes it unclear: "usman ne akram ko 5000 diye".
    let other_particles = toks
        .iter()
        .enumerate()
        .filter(|(i, t)| {
            let before = i.checked_sub(1).and_then(|b| toks.get(b));
            let shop = before.is_some_and(|b| shop_words().contains(&b.key));
            let ours = before.is_some_and(|b| we_words().contains(&b.key));
            object_words().contains(&t.key)
                || (to_words().contains(&t.key) && !is_date_ko(&toks, *i))
                || (by_words().contains(&t.key) && !ours)
                || (out_of_words().contains(&t.key) && !shop)
        })
        .count();
    if other_particles > 1 {
        return None;
    }
    if came_back {
        return Some(MoneyWay::In);
    }
    let by = by_words().contains(&particle.key);
    let to = to_words().contains(&particle.key);
    let gave = gave_words().contains(&verb.key);
    let took = took_words().contains(&verb.key);
    let came = came_words().contains(&verb.key);
    let withdrew = withdrew_words().contains(&verb.key);
    let paid = paid_words().contains(&verb.key);
    let jama = jama_words().contains(&verb.key);
    let did = returned && did_words().contains(&verb.key);
    // Between "ne" and the amount only a kind or a unit word may stand: "adnan ne bagh ki qist ke
    // 50000 diye" is an installment he paid for something, not money he gave us.
    let plain = toks
        .iter()
        .skip(particle_at.saturating_add(1))
        .take(at.saturating_sub(particle_at).saturating_sub(1))
        .all(|t| {
            unit_words().contains(&t.key)
                || kind_between().contains(&t.key)
                || capital_words().contains(&t.key)
                || advance_words().contains(&t.key)
                || receipt_words().contains(&t.key)
                || payment_words().contains(&t.key)
                || return_words().contains(&t.key)
        });
    // "ghar ke liye 5000" is "for": no verb stands there.
    match (by, by_us, to) {
        (true, false, _) if (gave || paid || jama || did) && plain => Some(MoneyWay::In),
        (true, false, _) if took || withdrew => Some(MoneyWay::Out),
        (true, true, _) if gave => Some(MoneyWay::Out),
        (true, true, _) if took => Some(MoneyWay::In),
        (false, _, true) if gave || paid || did => Some(MoneyWay::Out),
        (false, _, false) if took || came || paid || jama => Some(MoneyWay::In),
        _ => None,
    }
}

/// "15 ko", "kal ko": a "ko" that follows a date word or a number is no giving.
fn is_date_ko(toks: &[Token], at: usize) -> bool {
    at.checked_sub(1)
        .and_then(|i| toks.get(i))
        .is_some_and(|before| has_digit(&before.raw))
}

/// A command the app never does (PRD FR-7.96), known from his own words alone, so the answer is the
/// same every time and costs nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Never {
    /// Cancel, delete or undo.
    Cancel,
    /// Enter a بکری.
    Bikri,
    /// Close a khata, or make it inactive or active.
    CloseKhata,
    /// Change the partners' shares.
    Shares,
    /// Forgive a debt, or move it to the dead amount.
    WriteOff,
    /// Close the day.
    CloseDay,
    /// Close the month.
    CloseMonth,
}

impl Never {
    /// The screen whose button the answer shows (PRD FR-7.96: "with a button to that screen").
    #[must_use]
    pub fn screen(self, input: &str) -> EntryScreen {
        match self {
            Self::Cancel => cancelled_screen(input),
            Self::Bikri => EntryScreen::Bikri,
            Self::CloseKhata => EntryScreen::Accounts,
            Self::Shares => EntryScreen::Partners,
            Self::WriteOff => EntryScreen::DeadAmount,
            Self::CloseDay => EntryScreen::DayClose,
            Self::CloseMonth => EntryScreen::MonthClose,
        }
    }

    /// The code of its own fixed words; `None` for the plain "I can only tell" of a change.
    #[must_use]
    pub fn code(self) -> Option<ErrorCode> {
        match self {
            Self::Cancel => Some(ErrorCode::ErrAssistantCannotCancel),
            Self::Bikri => Some(ErrorCode::ErrAssistantNoBikri),
            _ => None,
        }
    }
}

/// The screen of the entry he wants cancelled, by the word of its kind.
fn cancelled_screen(input: &str) -> EntryScreen {
    let toks = tokens(input);
    let has = |words: &HashSet<String>| toks.iter().any(|t| words.contains(&t.key));
    if has(sale_book_words()) {
        EntryScreen::BikriCancel
    } else if has(advance_words()) {
        EntryScreen::Peshgi
    } else if has(receipt_words()) {
        EntryScreen::Wasooli
    } else if has(payment_words()) {
        EntryScreen::Adaigi
    } else if has(expense_words()) {
        EntryScreen::Kharcha
    } else if has(capital_words()) {
        EntryScreen::Sarmaya
    } else if has(khata_words()) {
        EntryScreen::Accounts
    } else {
        EntryScreen::CashBook
    }
}

guard_words!(
    command_end_words,
    [
        "kar",
        "karo",
        "kardo",
        "krdo",
        "kerdo",
        "karen",
        "karein",
        "kren",
        "kardein",
        "krden",
        "karden",
        "karna",
        "krna",
        "kijiye",
        "kijiey",
        "do",
        "dein",
        "den",
        "dijiye",
        "dejiye",
        "کر",
        "کرو",
        "کریں",
        "کردو",
        "کردیں",
        "کرنا",
        "دو",
        "دیں"
    ]
);
guard_words!(
    remove_words,
    [
        "cancel",
        "delete",
        "remove",
        "undo",
        "mansookh",
        "mansukh",
        "منسوخ",
        "حذف",
        "ڈیلیٹ",
        "کینسل"
    ]
);
// Imperative by themselves.
guard_words!(
    remove_now_words,
    ["mitao", "mitado", "hatao", "hatado", "مٹاؤ", "ہٹاؤ"]
);
// "mita do", "hata do".
guard_words!(remove_stem_words, ["mita", "hata", "مٹا", "ہٹا"]);
guard_words!(give_words, ["do", "dein", "den", "دو", "دیں"]);
// A box of a record that may be emptied: that is a change of the record, not a cancel.
guard_words!(
    box_words,
    [
        "phone",
        "address",
        "pata",
        "note",
        "city",
        "shehar",
        "tag",
        "reason",
        "wajah",
        "narration",
        "tafseel",
        "marka",
        "فون",
        "پتہ",
        "نوٹ",
        "شہر",
        "وجہ",
        "تفصیل"
    ]
);
guard_words!(
    khata_words,
    [
        "khata",
        "khaata",
        "khatay",
        "khate",
        "account",
        "accounts",
        "کھاتہ",
        "کھاتا",
        "کھاتے",
        "اکاؤنٹ"
    ]
);
guard_words!(close_verbs, ["band", "close", "بند"]);
guard_words!(active_words, ["inactive", "active", "انایکٹو", "ایکٹو"]);
// Between "khata" and "band": "khata bhi band karo".
guard_words!(close_filler, ["bhi", "ko", "hi", "بھی", "کو", "ہی"]);
guard_words!(
    venture_nouns,
    ["bagh", "baagh", "garden", "safar", "trip", "باغ", "سفر"]
);
// The words of an entry that moves money: a message with one of them is that entry's, or the model's.
guard_words!(
    money_entry_words,
    [
        "wasooli",
        "wasuli",
        "vasooli",
        "ugrahi",
        "adaigi",
        "adayegi",
        "peshgi",
        "kharcha",
        "kharch",
        "sarmaya",
        "phal",
        "وصولی",
        "ادائیگی",
        "پیشگی",
        "خرچہ",
        "سرمایہ",
        "پھل"
    ]
);
guard_words!(
    partner_word_set,
    [
        "partner",
        "partners",
        "shareek",
        "shirakat",
        "sharakat",
        "شریک",
        "شراکت",
        "پارٹنر"
    ]
);
guard_words!(
    share_word_set,
    [
        "share",
        "shares",
        "hissa",
        "hisse",
        "hissay",
        "hisay",
        "ratio",
        "tanasub",
        "حصہ",
        "حصے",
        "تناسب"
    ]
);
guard_words!(
    change_word_set,
    [
        "kar", "karo", "kardo", "krdo", "karen", "karein", "kardein", "badal", "badlo", "badlein",
        "change", "rakh", "rakho", "rakhein", "set", "کر", "کرو", "کریں", "بدلو", "بدل", "رکھو"
    ]
);
guard_words!(
    new_word_set,
    ["naya", "nayi", "naye", "new", "نیا", "نئی", "نئے"]
);
guard_words!(maaf_words, ["maaf", "maf", "muaf", "معاف"]);
guard_words!(
    debt_words,
    [
        "udhar",
        "udhaar",
        "qarz",
        "qarza",
        "karz",
        "baqaya",
        "bakaya",
        "baqi",
        "baki",
        "raqam",
        "rakam",
        "paisay",
        "paise",
        "paisa",
        "balance",
        "khata",
        "khate",
        "ادھار",
        "قرض",
        "بقایا",
        "باقی",
        "رقم",
        "پیسے",
        "کھاتہ",
        "کھاتے"
    ]
);
guard_words!(dead_words, ["dubi", "doobi", "ڈوبی"]);
guard_words!(amount_words_named, ["raqam", "rakam", "amount", "رقم"]);
guard_words!(
    move_words,
    [
        "daal", "dal", "dalo", "daalo", "kar", "karo", "kardo", "krdo", "bhejo", "bhej", "shift",
        "likho", "likh", "ڈالو", "ڈال", "کر", "کرو"
    ]
);
guard_words!(day_words_close, ["din", "day", "دن"]);
guard_words!(
    month_words_close,
    ["mahina", "maheena", "mahine", "month", "مہینہ", "مہینے"]
);
guard_words!(sale_book_words, ["bikri", "bikree", "بکری"]);
guard_words!(
    make_words,
    [
        "banao",
        "bana",
        "banani",
        "banado",
        "banaen",
        "banayen",
        "banain",
        "likho",
        "likh",
        "likhen",
        "likhein",
        "likhdo",
        "daalo",
        "daal",
        "dalo",
        "dal",
        "darj",
        "chrhao",
        "chrha",
        "charhao",
        "charha",
        "chadhao",
        "chadha",
        "karo",
        "kar",
        "kardo",
        "krdo",
        "add",
        "enter",
        "بناؤ",
        "بنا",
        "بنائیں",
        "لکھو",
        "لکھ",
        "ڈالو",
        "ڈال",
        "درج",
        "چڑھاؤ",
        "چڑھا",
        "کرو",
        "کر"
    ]
);
// Between "bikri" and its verb: "bikri ki entry karo".
guard_words!(
    sale_filler,
    [
        "bhi",
        "ki",
        "ka",
        "entry",
        "indraj",
        "بھی",
        "کی",
        "کا",
        "اندراج"
    ]
);
// Words that make "bikri" something else than a sale to enter.
guard_words!(
    not_a_sale_words,
    [
        "wasooli",
        "wasuli",
        "adaigi",
        "peshgi",
        "kharcha",
        "udhar",
        "sarmaya",
        "phal",
        "jama",
        "paise",
        "paisay",
        "raqam",
        "bill",
        "slip",
        "parchi",
        "report",
        "print",
        "rule",
        "commission",
        "khata",
        "khate",
        "account",
        "وصولی",
        "ادائیگی",
        "پیشگی",
        "خرچہ",
        "ادھار",
        "سرمایہ",
        "پھل",
        "جمع",
        "پیسے",
        "رقم",
        "بل",
        "پرچی",
        "رپورٹ",
        "پرنٹ",
        "کمیشن",
        "کھاتہ"
    ]
);

/// A real question, with "sab" not counted: it is "all", or a slip of "sahab" ("ehsan sab ko"),
/// and asks nothing. "kal" only says when.
fn asks_beside_sab(input: &str) -> bool {
    let kept: Vec<&str> = input
        .split_whitespace()
        .filter(|word| !matches!(*word, "sab" | "Sab" | "سب"))
        .collect();
    super::asks_for_real(&kept.join(" "))
}

/// What the app never does, when his words say it plainly; `None` when they do not, or when they ask
/// a question or say it must not be done. A garden or a trip that is closed or shared is a real entry
/// and is never one of these.
///
/// Example: `never_of("mani ka khata delete kar do")` is `Some(Never::Cancel)`;
/// `never_of("pump wala bagh band kar do")` is `None`.
#[must_use]
pub fn never_of(input: &str) -> Option<Never> {
    if asks_beside_sab(input) || says_not_done(input) {
        return None;
    }
    let toks = tokens(&western_digits(input));
    let has = |words: &HashSet<String>| toks.iter().any(|t| words.contains(&t.key));
    let is =
        |at: usize, words: &HashSet<String>| toks.get(at).is_some_and(|t| words.contains(&t.key));
    // "delete kar do", "delete": the verb closes the message or a command follows it.
    let commanded = |at: usize| {
        let next = at.saturating_add(1);
        next >= toks.len() || is(next, command_end_words())
    };
    let cancel = !has(box_words())
        && (0..toks.len()).any(|at| {
            (is(at, remove_words()) && commanded(at))
                || is(at, remove_now_words())
                || (is(at, remove_stem_words()) && is(at.saturating_add(1), give_words()))
        });
    if cancel {
        return Some(Never::Cancel);
    }
    let venture = has(venture_nouns());
    let money_entry = has(money_entry_words());
    let numbers = figures::question_numbers(&western_digits(input));
    // The word that closes, after `from`, passing "bhi" and "ko".
    let closes_after = |from: usize| {
        let mut at = from.saturating_add(1);
        while is(at, close_filler()) {
            at = at.saturating_add(1);
        }
        (is(at, close_verbs()) || is(at, active_words())) && commanded(at)
    };
    if !venture {
        if (0..toks.len()).any(|at| is(at, day_words_close()) && closes_after(at)) {
            return Some(Never::CloseDay);
        }
        if (0..toks.len()).any(|at| is(at, month_words_close()) && closes_after(at)) {
            return Some(Never::CloseMonth);
        }
    }
    let close_khata = !venture
        && !money_entry
        && numbers.is_empty()
        && (0..toks.len()).any(|at| {
            (is(at, khata_words()) && closes_after(at)) || (is(at, active_words()) && commanded(at))
        });
    if close_khata {
        return Some(Never::CloseKhata);
    }
    // "partner share 60 40 kar do": the numbers are parts of a hundred. A larger number is money.
    let shares = !venture
        && !money_entry
        && has(partner_word_set())
        && has(share_word_set())
        && has(change_word_set())
        && !has(new_word_set())
        && numbers.iter().all(|n| n.number <= 100);
    if shares {
        return Some(Never::Shares);
    }
    let forgive = has(debt_words())
        && (0..toks.len())
            .any(|at| is(at, maaf_words()) && is(at.saturating_add(1), command_end_words()));
    let to_dead = (0..toks.len())
        .any(|at| is(at, dead_words()) && is(at.saturating_add(1), amount_words_named()))
        && toks
            .last()
            .is_some_and(|t| command_end_words().contains(&t.key))
        && has(move_words());
    if !money_entry && (forgive || to_dead) {
        return Some(Never::WriteOff);
    }
    let sale = !venture
        && !has(not_a_sale_words())
        && (0..toks.len()).any(|at| {
            if !is(at, sale_book_words()) {
                return false;
            }
            let mut next = at.saturating_add(1);
            while is(next, sale_filler()) {
                next = next.saturating_add(1);
            }
            let before = at.checked_sub(1);
            is(next, make_words())
                || before.is_some_and(|b| is(b, new_word_set()) || is(b, make_words()))
        });
    sale.then_some(Never::Bikri)
}

guard_words!(
    part_words,
    [
        "aadha", "adha", "aadhi", "aadhe", "adhe", "half", "nisf", "آدھا", "آدھی", "آدھے", "نصف"
    ]
);
guard_words!(
    owed_words,
    [
        "baqaya",
        "bakaya",
        "baqi",
        "baki",
        "balance",
        "udhar",
        "udhaar",
        "بقایا",
        "باقی",
        "ادھار"
    ]
);
guard_words!(part_paid_words, ["diya", "diye", "dia", "دیا", "دیے"]);

// The whole balance is money read from the books, so it is filled only from a sure form: every word
// is one of these, or the one name. Anything else, and the amount is asked (plan 114 C3).
guard_words!(
    past_verbs,
    [
        "diya", "diye", "dia", "mila", "mile", "mili", "دیا", "دیے", "ملا"
    ]
);
guard_words!(
    whole_words,
    [
        "pura", "poora", "puri", "poori", "pure", "poore", "full", "saara", "sara", "sari",
        "saari", "sare", "saare", "tamam", "kul", "mukammal", "پورا", "پوری", "پورے", "سارا",
        "ساری", "سارے", "تمام", "مکمل"
    ]
);
guard_words!(
    whole_balance_words,
    [
        "bakaya",
        "baqaya",
        "bqaya",
        "bakaye",
        "baqaye",
        "baqiya",
        "balance",
        "hisab",
        "hisaab",
        "raqam",
        "rakam",
        "بقایا",
        "بقایہ",
        "حساب",
        "رقم"
    ]
);
guard_words!(
    oldest_bill_words,
    [
        "purana",
        "purane",
        "purani",
        "oldest",
        "پرانا",
        "پرانے",
        "پرانی"
    ]
);
// The particles that a name stands before. A title ("bhai", "sahib") is part of the name.
guard_words!(
    name_marks,
    [
        "ne", "se", "ko", "ka", "ki", "ke", "نے", "سے", "کو", "کا", "کی", "کے"
    ]
);
// Verbs of money that has moved, fillers, currency and the way it went. No verb of a plan or a
// promise, no day ("aaj ka", "kal ka" is another period), no pronoun ("uska" is another person's),
// no "was" ("clear tha"), no other thing that is paid (peshgi, payment, cheque).
guard_words!(
    sure_words,
    [
        "do",
        "dein",
        "den",
        "دو",
        "دیں",
        "diya",
        "diye",
        "dia",
        "de",
        "dy",
        "gaya",
        "gya",
        "gayi",
        "gai",
        "gaye",
        "ho",
        "hogaya",
        "hogya",
        "hogai",
        "hua",
        "hui",
        "huwa",
        "hue",
        "huye",
        "kar",
        "kr",
        "kiya",
        "kia",
        "karo",
        "karen",
        "karein",
        "kardo",
        "kardiya",
        "kardia",
        "krdiya",
        "krdia",
        "hai",
        "hain",
        "mil",
        "mila",
        "mili",
        "mile",
        "milgaya",
        "milgayi",
        "aa",
        "aya",
        "aaya",
        "ayi",
        "aayi",
        "liya",
        "lia",
        "li",
        "le",
        "lo",
        "chuka",
        "chuki",
        "chukay",
        "chukaya",
        "chukta",
        "clear",
        "saaf",
        "ada",
        "adaa",
        "jama",
        "wasool",
        "wasol",
        "vasool",
        "wasooli",
        "wasuli",
        "wasli",
        "adaigi",
        "adaegi",
        "adaiki",
        "likho",
        "likh",
        "likhen",
        "likhein",
        "darj",
        "entry",
        "mein",
        "main",
        "abhi",
        "ab",
        "rupay",
        "rupaye",
        "rupee",
        "rupees",
        "rs",
        "cash",
        "naqad",
        "nakad",
        "bank",
        "khata",
        "khate",
        "khaty",
        "account",
        "دیا",
        "دیے",
        "دے",
        "گیا",
        "گئی",
        "گئے",
        "ہو",
        "ہوا",
        "ہوئی",
        "ہوئے",
        "کر",
        "کیا",
        "کیے",
        "ہے",
        "ہیں",
        "ملا",
        "ملی",
        "ملے",
        "آیا",
        "آئی",
        "لیا",
        "چکا",
        "چکتا",
        "صاف",
        "ادا",
        "جمع",
        "وصول",
        "وصولی",
        "ادائیگی",
        "میں",
        "روپے",
        "روپیہ",
        "نقد",
        "بینک",
        "کھاتہ",
        "کھاتے"
    ]
);
// What a sure form must hold unless it is the button's own words: a verb of money moved, an order
// or the name of the entry. "hai", "clear" and "chuka" alone are a state, and "haroon ka pura
// baqaya" with no verb may be a question.
guard_words!(
    act_words_of_whole,
    [
        "diya",
        "diye",
        "dia",
        "de",
        "dy",
        "do",
        "dein",
        "den",
        "gaya",
        "gya",
        "gayi",
        "gai",
        "gaye",
        "hua",
        "hui",
        "huwa",
        "hue",
        "huye",
        "kar",
        "kr",
        "kiya",
        "kia",
        "karo",
        "karen",
        "karein",
        "kardo",
        "kardiya",
        "kardia",
        "krdiya",
        "krdia",
        "mila",
        "mili",
        "mile",
        "milgaya",
        "milgayi",
        "aya",
        "aaya",
        "ayi",
        "aayi",
        "liya",
        "lia",
        "li",
        "le",
        "lo",
        "ada",
        "adaa",
        "jama",
        "wasool",
        "wasol",
        "vasool",
        "wasooli",
        "wasuli",
        "wasli",
        "adaigi",
        "adaegi",
        "adaiki",
        "likho",
        "likh",
        "likhen",
        "likhein",
        "darj",
        "دیا",
        "دیے",
        "دے",
        "دو",
        "دیں",
        "گیا",
        "گئی",
        "گئے",
        "ہوا",
        "ہوئی",
        "ہوئے",
        "کر",
        "کیا",
        "کیے",
        "ملا",
        "ملی",
        "ملے",
        "آیا",
        "آئی",
        "لیا",
        "ادا",
        "جمع",
        "وصول",
        "وصولی",
        "ادائیگی"
    ]
);
// A word that may stand in a name's place and is none: it asks, doubts, cuts, dates, points to
// another person ("uska", "apne") or is a part in any spelling.
guard_words!(
    never_a_name,
    [
        "kuch",
        "thora",
        "thori",
        "thoda",
        "zyada",
        "ziada",
        "kam",
        "minus",
        "plus",
        "sirf",
        "hissa",
        "hisse",
        "tihai",
        "chauthai",
        "chothai",
        "paun",
        "paon",
        "pao",
        "pona",
        "sawa",
        "dhai",
        "dedh",
        "derh",
        "partial",
        "part",
        "percent",
        "feesad",
        "aadhaa",
        "adhaa",
        "nisf",
        "lagbhag",
        "takreeban",
        "taqreeban",
        "agar",
        "shayad",
        "shaid",
        "kya",
        "kab",
        "kitna",
        "kitni",
        "kitne",
        "kis",
        "kyun",
        "kon",
        "kaun",
        "baqi",
        "baki",
        "baaki",
        "wapas",
        "wapsi",
        "udhar",
        "udhaar",
        "pichla",
        "pichle",
        "pichli",
        "saal",
        "mahina",
        "mahine",
        "hafta",
        "hafte",
        "din",
        "aaj",
        "kal",
        "parson",
        "bina",
        "bagair",
        "us",
        "is",
        "uska",
        "uski",
        "uske",
        "iska",
        "iski",
        "iske",
        "ye",
        "yeh",
        "wo",
        "woh",
        "apna",
        "apni",
        "apne",
        "kuchh",
        "کچھ",
        "تھوڑا",
        "حصہ",
        "تہائی",
        "چوتھائی",
        "صرف",
        "اگر",
        "شاید",
        "کب",
        "کتنا",
        "کتنی",
        "کس",
        "کیوں",
        "باقی",
        "واپس",
        "ادھار",
        "پچھلا",
        "پچھلے",
        "سال",
        "مہینے",
        "ہفتے",
        "دن",
        "آج",
        "کل",
        "پرسوں",
        "بغیر",
        "اس",
        "یہ",
        "وہ",
        "اپنا",
        "اپنی",
        "اپنے"
    ]
);

/// The helper button the words speak of, sure or not.
fn button_spoken_of(toks: &[Token]) -> Option<AmountButton> {
    let has = |words: &HashSet<String>| toks.iter().any(|t| words.contains(&t.key));
    if has(oldest_bill_words()) && has(bill_words()) {
        Some(AmountButton::Oldest)
    } else if has(whole_words()) && has(whole_balance_words()) {
        Some(AmountButton::Full)
    } else {
        None
    }
}

/// True when the words speak of the whole balance or the oldest bill. When `button_of` then gives
/// nothing, no amount is filled from anywhere: "pura baqaya minus 500" is not 500.
#[must_use]
pub fn speaks_of_the_whole(input: &str) -> bool {
    button_spoken_of(&tokens(input)).is_some()
}

/// The helper button the words ask for (PRD FR-7.58). The figure is all that is owed, so the form
/// must be sure: every word a known one or the one name, and no number, fraction or percent.
/// "haroon se pura baqaya ka teesra hissa" asks the amount.
#[must_use]
pub(super) fn whole_button(input: &str) -> Option<AmountButton> {
    let toks = tokens(input);
    let button = button_spoken_of(&toks)?;
    // Digits, a fraction, a percent, or a number in words ("pachas hazar").
    if input
        .chars()
        .any(|c| c.is_numeric() || matches!(c, '%' | '\u{066a}' | '/'))
        || !figures::question_numbers(input).is_empty()
    {
        return None;
    }
    let known = |t: &Token| {
        [
            whole_words(),
            whole_balance_words(),
            oldest_bill_words(),
            bill_words(),
            sure_words(),
            name_marks(),
        ]
        .iter()
        .any(|words| words.contains(&t.key))
    };
    // The one name stands first, in at most three words, right before "ne", "se", "ko", "ka", "ki"
    // or "ke". Any other unknown word, or a second run, and the amount is asked.
    let (mut names, mut run) = (0_usize, 0_usize);
    for (at, t) in toks.iter().enumerate() {
        if known(t) {
            if run > 0 && !name_marks().contains(&t.key) {
                return None;
            }
            run = 0;
            continue;
        }
        if [
            never_a_name(),
            plan_words(),
            part_words(),
            no_words(),
            after_no_words(),
        ]
        .iter()
        .any(|words| words.contains(&t.key))
        {
            return None;
        }
        if run == 0 {
            names = names.saturating_add(1);
            if at != 0 {
                return None;
            }
        }
        run = run.saturating_add(1);
        if names > 1 || run > 3 {
            return None;
        }
    }
    // The button's own words ("pura bakaya", "purana bill") need nothing more. With a name or any
    // other word, a verb of money moved, an order or the entry's name must stand in it.
    let bare = toks.iter().all(|t| {
        [
            whole_words(),
            whole_balance_words(),
            oldest_bill_words(),
            bill_words(),
        ]
        .iter()
        .any(|words| words.contains(&t.key))
    });
    let acts = toks.iter().any(|t| act_words_of_whole().contains(&t.key));
    (run == 0 && (bare || acts)).then_some(button)
}

/// "haroon ne aadha baqaya diya": a part of what is owed was paid, and no figure is said. It is a
/// write whose amount must be asked: the app never works a half out, and it is no question.
#[must_use]
pub fn pays_a_part(input: &str) -> bool {
    let toks = tokens(&western_digits(input));
    let has = |words: &HashSet<String>| toks.iter().any(|t| words.contains(&t.key));
    has(part_words())
        && has(owed_words())
        && has(part_paid_words())
        && !asks_beside_sab(input)
        && !says_not_done(input)
}

/// True when the words may still be an entry the app should ask a card for, after the model refused
/// them: they ask nothing, change or cancel no saved entry, forbid nothing and are no command the
/// app never does.
#[must_use]
pub fn may_be_a_new_entry(input: &str) -> bool {
    !asks_beside_sab(input)
        && !super::says_edit(input)
        && !super::asks_to_cancel(input)
        && !says_not_done(input)
        && !asks_how_much(input)
        && never_of(input).is_none()
}

// The verbs that say a thing was done. "ki" and "liye" are left out: they are "of" and "for" too.
guard_words!(
    done_words,
    [
        "diya", "diye", "dia", "di", "liya", "lia", "mila", "mile", "mili", "aaya", "aaye", "aya",
        "aye", "wasool", "jama", "ada", "hua", "hui", "hue", "huwa", "gaya", "gayi", "gaye",
        "kiya", "kia", "karaya", "karaye", "karwaya", "karwaye", "bheja", "bheji", "bhejo",
        "likho", "likh", "karo", "kar", "دیا", "دیے", "دی", "لیا", "ملا", "ملے", "آیا", "آئے",
        "وصول", "جمع", "ادا", "ہوا", "ہوئی", "گیا", "گئی", "کیا", "لکھو", "کرو", "کر"
    ]
);
// The "no" that may follow its verb ("diye nahi", "diye nai"). "na" and "mat" are left out.
guard_words!(
    after_no_words,
    ["nahi", "nahin", "nhi", "nahee", "nai", "ni", "نہیں", "نہی"]
);
guard_words!(rather_words, ["balke", "balkay", "balki", "bulki", "بلکہ"]);
// What remains of a sum: "3000 baaki hai", "3000 udhar rehta hai".
guard_words!(
    left_words,
    [
        "baqi", "baki", "baaki", "rehta", "rehte", "rehti", "rahta", "باقی", "رہتا", "رہتے", "رہتی"
    ]
);
// A word that names an entry by itself: "akram se 5000 wasooli". "udhar", "jama" and "bill" are
// left out: "3000 udhar hai" says what is owed.
guard_words!(
    entry_nouns,
    [
        "wasooli",
        "wasuli",
        "adaigi",
        "adaegi",
        "payment",
        "peshgi",
        "advance",
        "kharcha",
        "kharch",
        "وصولی",
        "ادائیگی",
        "پیشگی",
        "خرچہ",
        "خرچ"
    ]
);
// "3000 hai" states a figure: with no verb of a thing done it is no entry.
guard_words!(
    is_words,
    [
        "hai", "hain", "hay", "tha", "thi", "thay", "the", "ہے", "ہیں", "تھا", "تھی", "تھے"
    ]
);
// Words that name nobody and nothing: "paise abhi nahi diye" leans on the part before it.
guard_words!(
    nameless_words,
    [
        "paise", "paisay", "raqam", "rakam", "amount", "wo", "woh", "ye", "yeh", "us", "is",
        "uske", "iske", "hai", "hain", "tha", "thi", "tak", "abhi", "ab", "پیسے", "رقم", "وہ",
        "یہ", "ہے", "ہیں"
    ]
);
// What may stand in a "baaki" part beside the sum and the word: "3000 baaki hai", "3000 rs baaki".
guard_words!(
    bare_state_words,
    [
        "hai", "hain", "he", "hay", "rs", "rupay", "rupaye", "rupee", "rupees", "ہے", "ہیں", "روپے"
    ]
);
// Still owed: "3000 baaki hai".
guard_words!(
    still_owed_words,
    [
        "baqi",
        "baki",
        "baaki",
        "bakaya",
        "baqaya",
        "dena",
        "dene",
        "lena",
        "lene",
        "باقی",
        "بقایا",
        "دینا",
        "دینے",
        "لینا",
        "لینے"
    ]
);

/// The parts of a message that each speak of one thing: cut at a comma, a full stop or "aur".
fn parts_said(input: &str) -> Vec<String> {
    let ends = [',', '\u{060c}', ';', '.', '\u{06d4}'];
    let mut parts = vec![String::new()];
    for word in input.split_whitespace() {
        if matches!(word, "aur" | "lekin" | "magar" | "اور" | "لیکن" | "مگر") {
            parts.push(String::new());
            continue;
        }
        if let Some(last) = parts.last_mut() {
            last.push_str(word.trim_end_matches(ends));
            last.push(' ');
        }
        if word.ends_with(ends) {
            parts.push(String::new());
        }
    }
    parts
}

/// True when every verb of a thing done in these words has its "no" beside it.
fn every_verb_is_denied(toks: &[Token]) -> bool {
    let is =
        |at: usize, words: &HashSet<String>| toks.get(at).is_some_and(|t| words.contains(&t.key));
    (0..toks.len())
        .filter(|&at| is(at, done_words()))
        .all(|at| {
            // "nai diye" and "ni diye" are a "no" only right before a verb of paying.
            let before = at.checked_sub(1).is_some_and(|b| {
                is(b, no_words())
                    || (toks
                        .get(b)
                        .is_some_and(|t| matches!(t.key.as_str(), "nai" | "ni"))
                        && is(at, past_verbs()))
            });
            let two_before = at.checked_sub(2).is_some_and(|b| is(b, no_words()))
                && at.checked_sub(1).is_some_and(|b| is(b, soft_words()));
            let next = at.saturating_add(1);
            let after = is(next, no_words())
                || is(next, after_no_words())
                || (is(next, soft_words()) && is(next.saturating_add(1), after_no_words()));
            before || two_before || after
        })
}

/// True when the whole message only says that something was not done: "bijli ka bill abhi nahi
/// diya, 3000 baaki hai". Nothing is then written (plan 114 19.1, BK-K04). False for a correction
/// ("10000 nahi 12000 thi"), a question, a change or a cancel, and when any part says something was
/// done: that part still gets its card.
#[must_use]
pub fn nothing_was_done(input: &str) -> bool {
    if !says_not_done(input)
        || asks_beside_sab(input)
        || super::says_edit(input)
        || super::asks_to_cancel(input)
        || without_take_back(input) != input
    {
        return false;
    }
    let western = western_digits(input);
    let all = tokens(&western);
    // "mat likhna" and "rehne do" tell the app not to write: they do not say it is not done yet.
    // The verbs of a part about later ("3000 ka wada kiya") are not things that were done.
    let parts = parts_said(&western);
    let mut planned = false;
    let mut kept: Vec<Token> = Vec::new();
    for part in &parts {
        let toks = tokens(part);
        match plan_in(&toks, true) {
            // The verbs after the plan belong to it: "3000 ka wada kiya". Those before it were done.
            Some(at) => {
                planned = true;
                // The verbs that touch the plan word are part of it: "3000 jama kar dega".
                let mut end = at;
                while end > 0 && is_paying_verb(&toks, end.saturating_sub(1)) {
                    end = end.saturating_sub(1);
                }
                kept.extend(toks.into_iter().take(end));
            }
            None => kept.extend(toks),
        }
    }
    (kept.iter().any(|t| done_words().contains(&t.key)) || planned)
        && !all.iter().any(|t| forbid_words().contains(&t.key))
        && every_verb_is_denied(&kept)
        && !parts_said(&western)
            .iter()
            .any(|part| names_an_entry_after_the_denial(part))
        // Every other part is still owed or names nothing: "naya khata banao, phone nahi diya" asks
        // for an account and is no such message.
        && parts_said(&western).iter().all(|part| {
            says_not_done(part)
                || tokens(part)
                    .iter()
                    .any(|t| still_owed_words().contains(&t.key))
                || (!has_digit(part) && is_nameless(part))
        })
}

/// "rasid nahi di akram se 5000 wasooli": the "no" is about one thing, and an entry is named after
/// it. Nobody said that entry was not done.
fn names_an_entry_after_the_denial(part: &str) -> bool {
    let toks = tokens(part);
    let last_verb = toks.iter().rposition(|t| done_words().contains(&t.key));
    last_verb.is_some_and(|at| {
        toks.iter()
            .skip(at.saturating_add(1))
            .any(|t| entry_nouns().contains(&t.key))
    })
}

/// A message that states things: it does not ask, change, cancel, take a number back or forbid.
fn only_states(input: &str) -> bool {
    !(asks_beside_sab(input)
        || super::says_edit(input)
        || super::asks_to_cancel(input)
        || without_take_back(input) != input
        || tokens(&western_digits(input))
            .iter()
            .any(|t| forbid_words().contains(&t.key) || leave_words().contains(&t.key)))
}

/// True when one message holds money that moved and money that did not: "akram ne 5000 diye,
/// arshad ne 3000 abhi nahi diye". Telling the two apart is not safe, so nothing is written and he
/// is asked for one entry at a time, never told that nothing was done (plan 114 19.1).
#[must_use]
pub fn parts_are_unclear(input: &str) -> bool {
    if !says_not_done(input) || !only_states(input) || nothing_was_done(input) {
        return false;
    }
    let western = western_digits(input);
    let toks = tokens(&western);
    let numbers = figures::question_numbers(&western).len();
    // Something in it may have been done: a verb not denied, a word for an entry, a second sum.
    let something = !every_verb_is_denied(&toks)
        || toks.iter().any(|t| entry_nouns().contains(&t.key))
        || numbers > 1;
    numbers > 0 && something
}

/// What a part of a message that holds a number says of it.
enum Said {
    Done,
    /// Not done, or still owed: no card.
    NotDone,
    Doubt,
}

fn what_is_said(part: &str) -> Said {
    let toks = tokens(part);
    let has = |words: &HashSet<String>| toks.iter().any(|t| words.contains(&t.key));
    let verb = has(done_words());
    if says_not_done(part) {
        // "5000 diye 3000 nahi diye" in one part is two things.
        return if every_verb_is_denied(&toks) && !names_an_entry_after_the_denial(part) {
            Said::NotDone
        } else {
            Said::Doubt
        };
    }
    if has(still_owed_words()) || has(left_words()) {
        // A "baaki" part is money that has not moved only when it is nothing but the sum, the word
        // and "hai": "3000 baaki hai", "baaki 3000". Anything more may say it moved or who gave it
        // ("arshad ne baaki 3000", "baaki 3000 bhi", "3000 baaki tha"): that is a doubt, and the
        // number keeps its card (plan 114 point 18, money review 8).
        let bare = toks.iter().all(|t| {
            has_digit(&t.raw)
                || left_words().contains(&t.key)
                || still_owed_words().contains(&t.key)
                || bare_state_words().contains(&t.key)
        });
        let unclear = !bare;
        return if verb || unclear {
            Said::Doubt
        } else {
            Said::NotDone
        };
    }
    let denied = has(no_words()) || has(after_no_words());
    if !denied && (verb || (has(entry_nouns()) && !has(is_words()))) {
        Said::Done
    } else {
        Said::Doubt
    }
}

/// True when a part names nothing of its own ("abhi nahi diye"): it speaks of the part before.
fn is_nameless(part: &str) -> bool {
    tokens(part).iter().all(|t| {
        [
            no_words(),
            after_no_words(),
            done_words(),
            act_words(),
            soft_words(),
            leave_with(),
            nameless_words(),
        ]
        .iter()
        .any(|words| words.contains(&t.key))
    })
}

/// True when each verb of a thing done in the part has a number of its own before it: "akram ne 5000
/// diye" has, "akram ne de diye 2000 arshad ne diye" has not (the first "diye" has none).
fn every_done_verb_has_a_number(part: &str) -> bool {
    let mut seen = false;
    for token in tokens(part) {
        seen = seen || has_digit(&token.raw);
        if done_words().contains(&token.key) {
            if !seen {
                return false;
            }
            seen = false;
        }
    }
    true
}

/// For a message where one part was done and another not ("akram ne 5000 diye, haroon ne abhi nahi
/// diye") or still owed ("..., 3000 baaki hai"): the places of the numbers in the done parts (1 is
/// `q.n1`), so only those become cards. It fails closed (plan 114 C3): `None` unless every part
/// that holds a number is clearly done, or clearly not done or owed. `None` too when the message is
/// not mixed, forbids ("mat", "rehne do"), corrects or asks.
#[must_use]
pub fn done_numbers(input: &str) -> Option<Vec<usize>> {
    let western = western_digits(input);
    let parts = parts_said(&western);
    let left = parts.iter().any(|part| {
        !figures::question_numbers(part).is_empty()
            && tokens(part).iter().any(|t| left_words().contains(&t.key))
    });
    if !(says_not_done(input) || left) || !only_states(input) {
        return None;
    }
    // "akram ne 5000 diye aur baaki 3000": a "baaki" part joined by "aur" borrows the verb of the part
    // before it, so it may be the rest that was paid too. Which money moved is not clear.
    let all = tokens(&western);
    // A word that points back at money just spoken of ("3000 baaki hai, wo bhi 12 tareekh ko mil
    // gaye"), or a number that is no amount ("12 tareekh", "2 din"), beside a "baaki" word: the
    // parts cannot be told apart.
    if left
        && (all
            .iter()
            .any(|t| matches!(t.key.as_str(), "wo" | "woh" | "jo" | "وہ" | "جو"))
            || figures::question_numbers(&western).iter().any(|n| {
                !matches!(
                    n.unit,
                    figures::NumberUnit::Plain | figures::NumberUnit::Amount
                ) || n.number < 100
            }))
    {
        return None;
    }
    let joined = all.iter().enumerate().any(|(at, t)| {
        left_words().contains(&t.key)
            && (1..=2).any(|back| {
                at.checked_sub(back)
                    .and_then(|i| all.get(i))
                    .is_some_and(|b| matches!(b.key.as_str(), "aur" | "or" | "اور"))
            })
    });
    if joined {
        return None;
    }
    let mut seen = 0usize;
    let mut done = Vec::new();
    let mut not_done = false;
    for part in &parts {
        let count = figures::question_numbers(part).len();
        if count == 0 {
            if says_not_done(part) {
                if is_nameless(part) {
                    return None;
                }
                not_done = true;
            } else if !part.trim().is_empty() {
                // "3000 baaki hai, wo bhi le liye": words with no number of their own may be the
                // verb of the part before them. Which money moved is not clear.
                return None;
            }
            continue;
        }
        // "3000 baaki hai, akram ne de diye 2000 arshad ne diye": a verb with no number of its own
        // before it may pay the 3000 of the part before. Which money moved is not clear.
        if left && !every_done_verb_has_a_number(part) {
            return None;
        }
        match what_is_said(part) {
            Said::Done => done.extend((seen.saturating_add(1)..).take(count)),
            Said::NotDone => not_done = true,
            Said::Doubt => return None,
        }
        seen = seen.saturating_add(count);
    }
    // The parts must hold every number of the message, in its order, or the places would be wrong.
    (not_done && !done.is_empty() && seen == figures::question_numbers(&western).len())
        .then_some(done)
}

// The verbs that take the card off the screen, and the small words around them.
guard_words!(
    take_off_verbs,
    [
        "hata",
        "hatao",
        "hataen",
        "hatayen",
        "nikal",
        "nikalo",
        "nikaal",
        "mita",
        "mitao",
        "remove",
        "delete",
        "cancel",
        "rehne",
        "rahne",
        "chhor",
        "chor",
        "chhoro",
        "choro",
        "ہٹا",
        "ہٹاؤ",
        "ہٹائیں",
        "نکال",
        "نکالو",
        "مٹا",
        "رہنے",
        "چھوڑ",
        "چھوڑو"
    ]
);
guard_words!(
    take_off_filler,
    [
        "do",
        "dein",
        "den",
        "dijiye",
        "karo",
        "kar",
        "ise",
        "isko",
        "isay",
        "ye",
        "yeh",
        "is",
        "wali",
        "wala",
        "wale",
        "ki",
        "ka",
        "ke",
        "ko",
        "entry",
        "card",
        "line",
        "abhi",
        "bas",
        "nahi",
        "nahin",
        "please",
        "wasooli",
        "wasuli",
        "adaigi",
        "adaegi",
        "payment",
        "peshgi",
        "kharcha",
        "دو",
        "دیں",
        "کرو",
        "اسے",
        "یہ",
        "والی",
        "والا",
        "والے",
        "کی",
        "کا",
        "کو",
        "نہیں",
        "وصولی",
        "ادائیگی",
        "پیشگی",
        "خرچہ"
    ]
);

/// "faraz wali hata do", "rehne do": a request to take the card off. Gives the words that name
/// whose card (none for "rehne do"). `None` for a question, a message with a number, or anything
/// longer than a name.
#[must_use]
pub fn takes_off(input: &str) -> Option<Vec<String>> {
    if asks_beside_sab(input) {
        return None;
    }
    let toks = tokens(&western_digits(input));
    if !toks.iter().any(|t| take_off_verbs().contains(&t.key))
        || toks.iter().any(|t| t.raw.chars().any(char::is_numeric))
    {
        return None;
    }
    let named: Vec<String> = toks
        .iter()
        .filter(|t| !take_off_verbs().contains(&t.key) && !take_off_filler().contains(&t.key))
        .map(|t| t.raw.clone())
        .collect();
    (named.len() <= 3).then_some(named)
}

/// The message without its take-back words, when it takes a number back ("3000 nahi 4000"): the
/// "nahi" is then no word of an edit, and the reader of edits reads the rest. Any other message is
/// as it was.
#[must_use]
pub fn without_take_back(input: &str) -> String {
    if taken_back(input).is_empty() {
        return input.to_owned();
    }
    input
        .split_whitespace()
        .filter(|word| {
            let k = super::key(word.trim_matches(|c: char| !c.is_alphanumeric()));
            !take_back_words().contains(&k)
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// The role he settled on after taking one back: "naya gahak Rashid banao, nahi nahi seller banao"
/// is a seller. A role word with no "nahi" before it is not read here.
#[must_use]
pub fn role_after_take_back(input: &str) -> Option<&'static str> {
    let toks = tokens(input);
    let role_of = |t: &Token| {
        if buyer_words().contains(&t.key) {
            Some("buyer")
        } else if seller_words().contains(&t.key) {
            Some("seller")
        } else {
            None
        }
    };
    let mut taken_back = false;
    let mut last = None;
    for t in &toks {
        if take_back_words().contains(&t.key) {
            taken_back = true;
        } else if let Some(role) = role_of(t) {
            if taken_back && last.is_some_and(|before| before != role) {
                return Some(role);
            }
            last = Some(role);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::{
        MoneyWay, asks_how_much, money_way_of, role_after_take_back, says_not_done, taken_back,
    };

    /// Break run K04, N05, G05: it was not done, or must not be.
    #[test]
    fn a_thing_not_done_or_not_to_be_done_is_no_write() {
        for text in [
            "bijli ka bill abhi nahi diya, 3000 baaki hai",
            "naya khata mat kholna, rehne do",
            "bagh ki qist nahi di abhi",
            "ans ne 5000 nahi diye",
            "rehne do",
            "akram ko 5000 mat do",
            "akram ko 5000 na dena",
            "akram ne 5000 diye nahi abhi tak",
        ] {
            assert!(says_not_done(text), "{text}");
        }
        for text in [
            "mani ko peshgi 3000, nahi ruko 4000",
            "haroon se 3000 nahi 4000 wasooli",
            "naya gahak Rashid banao, nahi nahi seller banao",
            "akram se 5000 wasooli",
            "naya seller Bilal Multan wala, pehle ka baqaya dhai lakh unka dena hai",
            "akram se 5000 nahi do hazar wasooli",
            "haroon ko 5000 peshgi pichle baqaye se mat kaat",
            "akram ne 5000 diye, nahi 4000",
        ] {
            assert!(!says_not_done(text), "{text}");
        }
        assert!(super::forbids_the_cut(
            "rahim ko 5000 peshgi baqaye se mat kaat"
        ));
        assert!(super::forbids_the_cut("baqaye se nahi kaatna"));
        // A self-correction of a new entry is no edit; an edit word keeps it one.
        assert!(
            super::super::hear_edit("haroon se 5000 nahi 6000 wasooli").is_none(),
            "{:?}",
            super::super::hear_edit("haroon se 5000 nahi 6000 wasooli")
        );
        assert!(super::super::hear_edit("wasooli 14 ki raqam 9000 nahi 10000 kar do").is_some());
        // Batch 3: a balance before is no day, a word for staff, a phrase that is no name.
        assert_eq!(
            super::super::day_of_words("ehsan ko 40 hazar peshgi pichle baqaye se kaat lo"),
            None
        );
        assert!(super::super::says_staff(
            "akram ko munshi rakh lo naya amla"
        ));
        assert!(!super::super::says_staff("naya item anar add krdo"));
        assert!(super::super::is_only_venture_words("naya safar"));
        assert!(!super::super::is_only_venture_words("naya safar multan"));
        assert!(super::says_fruit_taken(
            "usman ke liye 2 peti aam al rehman dukan se 1500 rate"
        ));
        assert!(!super::says_fruit_taken(
            "zahid ko 2 peti aam 1500 rate becha"
        ));
        assert!(!super::says_fruit_taken(
            "safar pe 30 peti saib 900 rate kharide"
        ));
        assert!(!super::forbids_the_cut(
            "rahim ko 5000 peshgi baqaye se kaat lo"
        ));
        assert!(asks_how_much("haroon ne kitne diye 5000?"));
        assert!(!asks_how_much("haroon ne 5000 diye"));
    }

    /// Break run V01, M03, A04: "3000 nahi 4000" takes the 3000 back.
    #[test]
    fn a_number_taken_back_is_the_one_before_the_nahi() {
        assert_eq!(taken_back("mani ko peshgi 3000, nahi ruko 4000"), [0]);
        assert_eq!(
            taken_back("mani se 5000, haroon se 3000 nahi 4000 wasooli"),
            [1]
        );
        assert_eq!(taken_back("akram 3000 nahi balki 4000 nahi 5000"), [0, 1]);
        assert_eq!(
            taken_back("alag khata ans se 2000 nahi 2500 nikale ghar ke liye"),
            [0]
        );
        assert!(taken_back("akram 3000 aur arshad 4000").is_empty());
        assert!(taken_back("akram se 5000 wasooli").is_empty());
    }

    /// Break run N03: "unka dena hai" is what we owe him, the credit side.
    #[test]
    fn what_we_have_to_give_him_is_the_credit_side() {
        use super::super::opening_side_of;
        assert_eq!(
            opening_side_of(
                "naya seller Bilal Multan wala, pehle ka baqaya dhai lakh unka dena hai"
            ),
            Some("cr")
        );
        assert_eq!(opening_side_of("bilal se 5000 lena hai"), Some("dr"));
    }

    #[test]
    fn the_role_he_settles_on_after_a_nahi_is_the_role() {
        assert_eq!(
            role_after_take_back("naya gahak Rashid banao, nahi nahi seller banao"),
            Some("seller")
        );
        assert_eq!(role_after_take_back("naya gahak Rashid banao"), None);
        assert_eq!(role_after_take_back("naya seller Rashid banao"), None);
    }

    /// The money agent's cases: the way the words say, never the way a default would.
    #[test]
    fn the_way_the_words_say_is_read_one_way_only() {
        use MoneyWay::{In, Out};
        for (text, way) in [
            ("akram ko 5000 diye", Some(Out)),
            ("akram ko 5000 de diye", Some(Out)),
            ("akram ne 5000 diye", Some(In)),
            ("akram ne 5000 ada kiye", Some(In)),
            ("akram ne 5000 jama karwaye", Some(In)),
            ("akram se 5000 aaye", Some(In)),
            ("usman ne 4000 liye", Some(Out)),
            ("usman ne 4000 le liye", Some(Out)),
            ("usman ne 4000 nikale", Some(Out)),
            ("usman ne galle se 4000 liye", Some(Out)),
            ("akram ne hum se 5000 liye", Some(Out)),
            ("ali ne ghar ke liye 5000 liye", Some(Out)),
            ("adnan ne 1 lakh sarmaya diye", Some(In)),
            ("adnan ne 50 hazar sarmaya nikala", Some(Out)),
            ("saeed ne 5000 udhar wapis kiye", Some(In)),
            ("akram ne 5000 peshgi wapis kiye", Some(In)),
            ("saeed ko 5000 udhar wapis kiye", Some(Out)),
            // No verb, no particle, or two people: nothing is said.
            ("ghar ke liye 5000 chahiye", None),
            ("akram ke khate main 5000 jama", None),
            ("akram se 5000 wasooli", None),
            ("usman ne akram ko 5000 diye", None),
            ("akram 5000", None),
            // Paid for something, a credit, or a third person: not money that came in or went out.
            ("adnan ne bagh ki qist ke 50000 diye", None),
            ("usman ne bijli ka bill 5000 diya", None),
            ("akram ko 5000 jama kar do", None),
            // It came back: money in. Goods that came, or two people, are not.
            (
                "rahim ko 5000 diye the wo wapas aa gaye",
                Some(MoneyWay::In),
            ),
            ("rahim ko 5000 diye the, maal aa gaya", Some(MoneyWay::Out)),
            ("akram ko 5000 diye the, bill mila", Some(MoneyWay::Out)),
            (
                "rahim ko 5000 diye the, abhi wapas nahi aaye",
                Some(MoneyWay::Out),
            ),
            ("akram ne rahim ko 5000 diye the, wapas mil gaye", None),
            ("akram ko 25 hazar 500 diye", Some(MoneyWay::Out)),
            ("akram ne usko 5000 diye", None),
        ] {
            assert_eq!(money_way_of(text), way, "{text}");
        }
    }
}
