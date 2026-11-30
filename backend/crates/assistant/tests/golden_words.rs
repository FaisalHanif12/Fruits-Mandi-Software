//! The Owner's words, one golden row each (plan 107 section 2c point 1, Umar 30-11-2026): the
//! measure, the role and the ranking a word means, in Roman Urdu, Urdu letters and English. The
//! words live in one place, the cue table of the understanding (and, for a seller's two commission
//! figures, `understand::commission_words`, whose own tests walk every word of every row). These
//! rows pin what that table must keep meaning, through the whole understanding of a question.
//! The words of a period are pinned in `understand_reads` and `golden_routes` (PRD FR-7.77).
#![cfg(test)]

#[path = "../../services/tests/common/mod.rs"]
mod common;
#[path = "support/worked.rs"]
mod worked;
#[allow(dead_code)]
#[path = "../../services/tests/bikri_preview/support.rs"]
mod world;
#[allow(dead_code)]
#[path = "robustness_year/mod.rs"]
mod year;

use mandi_assistant::understand::{
    FigureKind, Outcome, PartyRole, Rank, Reader, SaleMeasure, Understanding, understand,
};
use mandi_services::core::auth::Language;
use mandi_services::core::dates::BusinessDate;

/// What a row's words must mean.
#[derive(Debug, Clone, Copy)]
enum Means {
    Figure(FigureKind),
    /// The bill of a buyer: his total with commission and Laga.
    Bill,
    /// The role of the party the question is about.
    Role(PartyRole),
    /// A ranking from the top or the lowest.
    Ranked(Rank),
}

/// Each row: the words, and the question that carries them.
#[rustfmt::skip]
const ROWS: &[(Means, &[&str])] = &[
    // خام بکری: what was sold.
    (Means::Figure(FigureKind::Sale), &[
        "is mahine ki bikri", "is mahine ki sale", "اس مہینے کی بکری",
        "rahim ne is mahine kitni bikri karwai", "rahim ne is mahine kitna maal becha",
    ]),
    // What a buyer bought.
    (Means::Figure(FigureKind::Purchases), &[
        "akram ne is mahine kitna khareeda", "akram ki is mahine ki kharidari",
        "اکرم نے اس مہینے کتنا خریدا", "how much did akram buy this month",
    ]),
    // The buyers' bills: their totals with commission and Laga. One buyer's "akram ka bill" may
    // also mean his printed bill, so the app leaves it to the model.
    (Means::Bill, &[
        "is mahine ke bill kitne ke bane", "is mahine ka total bill",
        "akram ka total bill is mahine", "اس مہینے کا بل کتنا بنا",
    ]),
    // A party's balance: what is owed to the shop, and what the shop owes him. The answer shows its
    // side (PRD E2E-47: "karim ko kitne paise dene hain" is his balance, 10,160 جمع).
    (Means::Figure(FigureKind::Balance), &[
        "akram ka bakaya", "akram ke zimme kitna hai", "akram se kitna lena hai",
        "اکرم کا بقایا", "اکرم سے کتنا لینا ہے", "rahim ko kitna dena hai",
        "رحیم کو کتنا دینا ہے",
    ]),
    // The payable the shop still has to pay.
    (Means::Figure(FigureKind::Payable), &["rahim ki adaigi kitni baqi hai"]),
    (Means::Figure(FigureKind::Commission), &[
        "is mahine ka commission", "is mahine ka kamishan", "اس مہینے کا کمیشن",
    ]),
    (Means::Role(PartyRole::Seller), &[
        "kis beopari ka commission sab se zyada", "kis byopari ka commission sab se zyada",
        "kis zamindar ka commission sab se zyada", "kis seller ka commission sab se zyada",
        "کس بیوپاری کا کمیشن سب سے زیادہ", "کس زمیندار کا کمیشن سب سے زیادہ",
    ]),
    (Means::Role(PartyRole::Buyer), &[
        "kis gahak ka commission sab se zyada", "kis gahaq ka commission sab se zyada",
        "kis kharidar ka commission sab se zyada", "kis buyer ka commission sab se zyada",
        "کس گاہک کا کمیشن سب سے زیادہ", "کس خریدار کا کمیشن سب سے زیادہ",
    ]),
    (Means::Ranked(Rank::Most), &[
        "sab se zyada commission kis beopari ka", "sabse ziyada commission kis beopari ka",
        "sab se ziada commission kis beopari ka", "top beopari commission",
        "سب سے زیادہ کمیشن کس بیوپاری کا",
    ]),
    (Means::Ranked(Rank::Least), &[
        "sab se kam commission kis beopari ka", "sabse kam commission kis beopari ka",
        "lowest commission beopari", "سب سے کم کمیشن کس بیوپاری کا",
    ]),
];

fn means_it(u: &Understanding, means: Means) -> bool {
    match means {
        Means::Figure(kind) => u.figures.value.contains(&kind),
        Means::Bill => u.sale_measure == Some(SaleMeasure::Bills),
        Means::Role(role) => match role {
            PartyRole::Seller => u.seller_word && !u.buyer_word,
            PartyRole::Buyer => u.buyer_word && !u.seller_word,
            _ => false,
        },
        Means::Ranked(rank) => u.list.and_then(|l| l.rank) == Some(rank),
    }
}

#[test]
fn every_row_of_the_owners_words_keeps_its_meaning() {
    let w = worked::worked_day();
    worked::events_1_to_5(&w);
    let reader = Reader {
        ctx: &w.env.ctx,
        actor: &w.owner,
        language: Language::Ur,
        today: BusinessDate::parse_iso("2026-10-10").unwrap(),
        partner_locked: false,
    };
    let mut wrong = Vec::new();
    for (means, questions) in ROWS {
        for question in *questions {
            let u = understand(&reader, question);
            if !means_it(&u, *means) {
                wrong.push(format!(
                    "{question}: not {means:?} (figures {:?}, measure {:?}, rank {:?}, \
                     seller {}, buyer {})",
                    u.figures.value,
                    u.sale_measure,
                    u.list.and_then(|l| l.rank),
                    u.seller_word,
                    u.buyer_word
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn a_trip_typed_by_its_own_code_is_that_trip() {
    // "trip 0070" was read as the number 70 and answered "no such trip" (live gate, 30-11-2026).
    let y = year::seed::build();
    let reader = Reader {
        ctx: &y.w.env.ctx,
        actor: &y.w.owner,
        language: Language::Ur,
        today: BusinessDate::parse_iso("2026-11-05").unwrap(),
        partner_locked: false,
    };
    for question in ["trip 0070 ki laagat kitni hai", "safar 0070 ka hisab"] {
        let u = understand(&reader, question);
        let found = u.parties.iter().find_map(|p| match &p.outcome {
            Outcome::Found(hit) if hit.role == PartyRole::Trip => Some(hit.code.clone()),
            _ => None,
        });
        assert_eq!(
            found.as_deref(),
            Some("0070"),
            "{question}: {:?}",
            u.parties
        );
    }
}
