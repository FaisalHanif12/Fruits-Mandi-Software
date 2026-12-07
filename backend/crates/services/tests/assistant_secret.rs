//! Plan 113 (PRD v1.70 FR-7.100, Code Standards Q13, E2E-78): a question that holds the Owner's sign or
//! the partner code is refused before it is sent or logged.
//!
//! The sign (default "adnan") is a secret only beside a sign word or right after an edit request; the
//! 4-digit partner code is a secret wherever a standalone 4-digit number equals it.
#![cfg(test)]

mod common;
mod reports_world;
#[allow(dead_code)]
#[path = "bikri_preview/support.rs"]
mod support;

use mandi_services::assistant_secret::question_holds_secret;
use mandi_services::core::partner_code::PartnerCodeSetInput;
use mandi_services::partner_code;
use reports_world::*;

fn holds(w: &support::World, text: &str) -> bool {
    question_holds_secret(&w.env.ctx, text).unwrap()
}

#[test]
fn the_sign_word_is_refused_only_beside_a_sign_word_or_after_an_edit_request() {
    let w = worked_day();
    for refused in [
        "dastakhat adnan",
        "sign: adnan",
        "وصولی 1 کی رقم 9000 کر دو، دستخط adnan",
        "wasooli 1 edit karo adnan",
        "badal do, sign adnan",
        "mera dastakhat adnan hai",
        "sign is عدنان",
    ] {
        assert!(holds(&w, refused), "{refused}");
    }
    for fine in [
        "adnan ka bakaya",
        "Adnan ka bakaya kitna hai",
        "adnan se 5000 wasooli",
        "عدنان کا بقایا",
        "akram ka bakaya",
    ] {
        assert!(!holds(&w, fine), "{fine}");
    }
}

#[test]
fn a_changed_sign_is_looked_for_the_same_way() {
    let w = worked_day();
    mandi_services::owner_sign::set_owner_sign(
        &w.env.ctx,
        &w.owner,
        &mandi_services::Secret::new(common::OWNER_PASSWORD.to_owned()),
        "adnan",
        "tareen",
    )
    .unwrap();
    assert!(holds(&w, "sign tareen"));
    assert!(!holds(&w, "tareen ka bakaya"));
    // The old default no longer matters.
    assert!(!holds(&w, "sign adnan"));
}

#[test]
fn the_partner_code_is_refused_wherever_it_stands_alone() {
    let w = worked_day();
    // No code set: nothing to leak, and a 4-digit number is just a number.
    assert!(!holds(&w, "4826"));
    partner_code::set(
        &w.env.ctx,
        &w.owner,
        &PartnerCodeSetInput {
            password: common::OWNER_PASSWORD.to_owned(),
            code: "4826".to_owned(),
            code_again: "4826".to_owned(),
        },
    )
    .unwrap();
    for refused in ["4826", "code 4826", "4826 peti", "akram ka ٤٨٢٦ bakaya"] {
        assert!(holds(&w, refused), "{refused}");
    }
    for fine in [
        "4825",
        "akram se 5000 wasooli",
        "48260 peti",
        "482",
        "adnan ka bakaya",
    ] {
        assert!(!holds(&w, fine), "{fine}");
    }
}
