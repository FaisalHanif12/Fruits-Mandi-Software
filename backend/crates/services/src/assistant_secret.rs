//! A question that holds the Owner's sign or the partner code (PRD FR-7.100, plan 113 rule W11,
//! Code Standards Q13, E2E-78). The question box goes to the model and into the question log, so a
//! secret typed there must never get that far: the panel's words are "دستخط یا کوڈ سوال میں نہ
//! لکھیں، کارڈ کے خانے میں لکھیں۔".
//!
//! The check reads the words only. It never counts a wrong try, never writes an audit row and never
//! returns the secret.
//!
//! **The sign** (Umar, 07-12-2026, PRD v1.70 FR-7.100) is refused only when its word stands beside a
//! sign word (dastakhat, dastkhat, sign, signature, دستخط) or right after an edit request in the same
//! message. Otherwise it is a normal word: a buyer named Adnan is asked about as any other.
//! **The 4-digit partner code** is refused wherever a standalone 4-digit number (English, Urdu or
//! Arabic-Indic digits) equals it, whatever follows the number: "4826 peti" is refused too.
//!
//! Example: "dastakhat adnan" and "edit karo adnan" are refused; "adnan ka bakaya" is not;
//! "akram se 5000 wasooli" holds the code only when the code is 5000.

use mandi_db::rusqlite::Connection;
use mandi_domain::core::text;

use crate::context::Context;
use crate::error::ServiceError;
use crate::owner_sign;
use crate::partner_code;
use crate::secret::Secret;

/// The most 4-digit numbers of one question that are checked against the hash (the hash is slow on
/// purpose).
const MAX_CODE_CANDIDATES: usize = 6;

/// The words of a text in one spelling: lower case Latin, and one Urdu letter for each look-alike.
fn words_of(typed: &str) -> Vec<String> {
    text::search_ur(&text::search_en(typed))
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_owned)
        .collect()
}

/// A word that says the next or the last word is the sign.
const SIGN_WORDS: [&str; 6] = [
    "dastakhat",
    "dastakhet",
    "dastkhat",
    "sign",
    "signature",
    "دستخط",
];

/// A word of a request to change an entry.
const EDIT_WORDS: [&str; 10] = [
    "edit",
    "badal",
    "badlo",
    "badlen",
    "tabdeel",
    "tabdili",
    "change",
    "ترمیم",
    "تبدیل",
    "بدلو",
];

/// The little words between an edit word and what it is about ("edit karo adnan").
const COMMAND_WORDS: [&str; 12] = [
    "karo", "kar", "do", "dein", "den", "kijiye", "karen", "کرو", "کر", "دو", "دیں", "کریں",
];

/// The little linking words between a sign word and the sign ("sign is adnan", "mera dastakhat adnan hai").
const LINK_WORDS: [&str; 12] = [
    "is", "hai", "he", "ye", "yeh", "mera", "meri", "ka", "ki", "کا", "ہے", "میرا",
];

fn is_one_of(word: &str, list: &[&str]) -> bool {
    list.iter()
        .any(|w| words_of(w).first().is_some_and(|k| k == word))
}

/// The ASCII digit of a digit in any script, or `None`.
fn ascii_digit(c: char) -> Option<char> {
    match c {
        '0'..='9' => Some(c),
        '\u{0660}'..='\u{0669}' => char::from_digit(u32::from(c) - 0x0660, 10),
        '\u{06F0}'..='\u{06F9}' => char::from_digit(u32::from(c) - 0x06F0, 10),
        _ => None,
    }
}

/// The runs of exactly 4 digits in the text, as ASCII digits.
fn four_digit_runs(question: &str) -> Vec<String> {
    let mut runs: Vec<String> = Vec::new();
    let mut current = String::new();
    for c in question.chars().chain(std::iter::once(' ')) {
        if let Some(d) = ascii_digit(c) {
            current.push(d);
        } else {
            if current.len() == 4 && !runs.contains(&current) {
                runs.push(std::mem::take(&mut current));
            }
            current.clear();
        }
    }
    runs
}

fn stored_hash(conn: &Connection) -> Result<Option<String>, ServiceError> {
    partner_code::stored_hash_of(conn)
}

/// True when the question holds the Owner's sign. THE one place that decides what counts as the sign
/// in a question (Umar, 07-12-2026): the words of the sign (the app's spelling, or the Urdu letters
/// while it is the default) count only when
/// - a sign word stands right before or right after them ("dastakhat adnan", "sign: adnan"), or
/// - they come right after an edit request, with only little command words between ("edit karo adnan").
///
/// Anywhere else they are a normal word.
///
/// # Errors
/// `ServiceError::Db`.
fn holds_sign(ctx: &Context, words: &[String]) -> Result<bool, ServiceError> {
    let configured = ctx.db.read(owner_sign::configured)?;
    let mut signs: Vec<Vec<String>> = vec![words_of(
        configured.as_deref().unwrap_or(owner_sign::DEFAULT_SIGN),
    )];
    if configured.is_none() {
        signs.push(words_of(owner_sign::DEFAULT_SIGN_URDU));
    }
    Ok(signs.iter().any(|sign| stands_as_the_sign(words, sign)))
}

/// True when the words of `sign` are in `words` with a sign word beside them or an edit request
/// before them.
fn stands_as_the_sign(words: &[String], sign: &[String]) -> bool {
    if sign.is_empty() || sign.len() > words.len() {
        return false;
    }
    (0..=words.len().saturating_sub(sign.len())).any(|start| {
        let end = start.saturating_add(sign.len());
        if words.get(start..end) != Some(sign) {
            return false;
        }
        // A sign word right before, or right after, over only linking words.
        let before = words
            .get(..start)
            .unwrap_or_default()
            .iter()
            .rev()
            .find(|w| !is_one_of(w, &LINK_WORDS));
        let after = words
            .get(end..)
            .unwrap_or_default()
            .iter()
            .find(|w| !is_one_of(w, &LINK_WORDS));
        if [before, after]
            .into_iter()
            .flatten()
            .any(|w| is_one_of(w, &SIGN_WORDS))
        {
            return true;
        }
        // Back over the little command words to an edit word.
        words
            .get(..start)
            .unwrap_or_default()
            .iter()
            .rev()
            .find(|w| !is_one_of(w, &COMMAND_WORDS))
            .is_some_and(|w| is_one_of(w, &EDIT_WORDS))
    })
}

/// True when the question holds the partner code: one of its 4-digit numbers checks against the stored
/// hash. False when no code is set.
///
/// # Errors
/// `ServiceError::Db`.
fn holds_code(ctx: &Context, question: &str) -> Result<bool, ServiceError> {
    let Some(hash) = ctx.db.read(stored_hash)? else {
        return Ok(false);
    };
    Ok(four_digit_runs(question)
        .into_iter()
        .take(MAX_CODE_CANDIDATES)
        .any(|candidate| ctx.hasher.verify(&Secret::new(candidate), &hash)))
}

/// True when the question holds the Owner's sign or the partner code.
///
/// # Errors
/// `ServiceError::Db`.
pub fn question_holds_secret(ctx: &Context, question: &str) -> Result<bool, ServiceError> {
    if holds_sign(ctx, &words_of(question))? {
        return Ok(true);
    }
    holds_code(ctx, question)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sign(question: &str, sign: &str) -> bool {
        stands_as_the_sign(&words_of(question), &words_of(sign))
    }

    #[test]
    fn the_sign_is_a_secret_only_beside_a_sign_word_or_after_an_edit_request() {
        for refused in [
            "dastakhat adnan",
            "sign: adnan",
            "Signature Adnan",
            "adnan dastakhat",
            "edit karo adnan",
            "badal do, sign adnan",
            "edit karo sign Adnan",
            "وصولی 1 کی رقم 9000 کر دو، دستخط adnan",
        ] {
            assert!(sign(refused, "adnan"), "{refused}");
        }
        for fine in [
            "adnan ka bakaya",
            "adnan ke khate ka hisab dikhao",
            "Adnan se kitni wasooli baaki hai",
            "akram ka bakaya aur adnan ka bakaya",
            "9000 kar do adnan",
        ] {
            assert!(!sign(fine, "adnan"), "{fine}");
        }
        // The Urdu spelling of the default sign follows the same rule.
        assert!(sign("sign is عدنان ok", "عدنان"));
        assert!(!sign("عدنان کا بقایا", "عدنان"));
    }

    #[test]
    fn four_digit_runs_are_read_in_any_script() {
        assert_eq!(
            four_digit_runs("akram 5000 aur 12345 aur ٤٨٢٦ 5000"),
            vec!["5000", "4826"]
        );
        assert!(four_digit_runs("5,000 rupay").is_empty());
        assert_eq!(four_digit_runs("4826 peti"), vec!["4826"]);
    }
}
