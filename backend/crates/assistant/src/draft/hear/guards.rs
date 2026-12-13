//! Words that make a message no write now (plan 114 18.5, the break run): it says something was NOT
//! done or must not be done, it asks "how much", or it takes back a number it just said.
//! Pure, like `hear`: it reads words, never the books.
//!
//! Example: "bijli ka bill abhi nahi diya, 3000 baaki hai" is not a bill paid; "naya khata mat
//! kholna" is not a new account; "haroon ne kitne diye 5000?" is a question; in "haroon se 3000
//! nahi 4000 wasooli" the 3000 is taken back and the entry is 4000.

use std::collections::HashSet;

use mandi_services::domain::figures::{self, NumberUnit};

use super::{
    MoneyWay, Token, advance_words, buyer_words, by_words, came_words, capital_words,
    expense_words, gave_words, has_digit, out_of_words, payment_words, receipt_words, return_words,
    seller_words, set, to_words, tokens, took_words, unit_words, we_words, western_digits,
    withdrew_words,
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
            // "mat" forbids whatever follows it.
            || (forbid_words().contains(&t.key)
                && !toks.get(next).is_some_and(|n| cut_words().contains(&n.key)))
            // "akram ne 5000 diye nahi abhi tak": the verb stands first and no number follows.
            || (no
                && at.checked_sub(1).is_some_and(verb)
                && !number_after(next)
                // "banao, nahi nahi seller banao" says it again: it is a correction.
                && !(next..toks.len()).any(verb))
            || (leave_words().contains(&t.key)
                && toks.get(next).is_some_and(|n| leave_with().contains(&n.key)))
    })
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
