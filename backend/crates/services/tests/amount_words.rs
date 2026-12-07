//! Plan 113 (PRD FR-7.97, FR-19.7): the amount in words of a typed amount, for the amount boxes of
//! the entry card. The words are the print words of the PRD examples; text that is not an amount
//! gives none. Read only: no table changes.
#![cfg(test)]

mod common;
mod reports_world;
#[allow(dead_code)]
#[path = "bikri_preview/support.rs"]
mod support;

use mandi_services::core::auth::Language;
use mandi_services::core::money::Grouping;
use mandi_services::{assist::amount_words::amount_words, settings_ext};
use reports_world::*;

fn words(w: &support::World, text: &str, language: Language) -> Option<String> {
    amount_words(&w.env.ctx, text, language).unwrap()
}

#[test]
fn the_prd_examples_are_said_in_both_languages() {
    let w = worked_day();
    // PRD FR-19.7 and NFR-URD-15: 19,316.
    assert_eq!(
        words(&w, "19,316", Language::Ur).as_deref(),
        Some("انیس ہزار تین سو سولہ روپے")
    );
    assert_eq!(
        words(&w, "19316", Language::En).as_deref(),
        Some("Nineteen thousand three hundred sixteen rupees only")
    );
    // One lakh, and a simple sum (PRD FR-7.48): 20+25 is 45.
    assert_eq!(
        words(&w, "1,00,000", Language::Ur).as_deref(),
        Some("ایک لاکھ روپے")
    );
    assert_eq!(
        words(&w, " 20+25 ", Language::En).as_deref(),
        Some("Forty-five rupees only")
    );
}

#[test]
fn english_follows_the_saved_grouping() {
    let w = worked_day();
    assert_eq!(
        words(&w, "1316040", Language::En).as_deref(),
        Some("One million three hundred sixteen thousand forty rupees only")
    );
    settings_ext::set_number_grouping(&w.env.ctx, &w.owner, Grouping::Lakh).unwrap();
    assert_eq!(
        words(&w, "1316040", Language::En).as_deref(),
        Some("Thirteen lakh sixteen thousand forty rupees only")
    );
    // Urdu always says لاکھ, whatever the setting.
    assert!(words(&w, "1316040", Language::Ur).unwrap().contains("لاکھ"));
}

#[test]
fn text_that_is_not_a_whole_rupee_amount_gives_no_words() {
    let w = worked_day();
    for text in [
        "",
        "   ",
        "abc",
        "1,200.50",
        "-5",
        "5-10",
        "20+",
        // Above the largest allowed amount, 10,00,00,00,000.
        "10000000001",
    ] {
        for language in [Language::Ur, Language::En] {
            assert_eq!(words(&w, text, language), None, "{text:?} {language:?}");
        }
    }
    // The largest allowed amount still has words.
    assert!(words(&w, "10,00,00,00,000", Language::Ur).is_some());
    assert!(words(&w, "10,00,00,00,000", Language::En).is_some());
}
