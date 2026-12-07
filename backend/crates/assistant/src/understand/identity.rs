//! "tum kon ho?": who the assistant is (plan 111 I4, Umar 04-12-2026). The app answers with its own
//! fixed words (`assistant-identity-answer`), with no model call, no figure and no button, so the
//! question is not counted in the daily 20 (PRD FR-7.81).
//!
//! The match is strict: the whole question, without greetings and "please tell me" words, must be
//! one of the forms below. A question about somebody in the books ("akram kon hai") or about the app
//! ("app kya hai") is never taken for it. Only reads the words; no books, no names.
//!
//! Example: "assalam o alaikum, aap kaun hain?" is true; "akram kaun hai" is false.

use mandi_services::core::auth::Language;

use super::compose_common::{Composed, bare};
use super::lexicon::key;
use crate::answer::AnswerPart;
use crate::results::Words;

/// The Fluent sentence that says who the assistant is.
pub const IDENTITY_MESSAGE: &str = "assistant-identity-answer";

/// The longest question read as "who are you", in words.
const MAX_WORDS: usize = 12;

/// One word for every spelling of it. A word that is not here stays as it is.
#[rustfmt::skip]
const SPELLINGS: &[(&str, &[&str])] = &[
    ("tum", &["tu", "tm", "تم", "تو"]),
    ("ap", &["aap", "aapp", "آپ"]),
    ("kon", &["kaun", "koun", "kown", "kawn", "kn", "کون"]),
    ("ho", &["hai", "he", "hay", "hy", "hain", "hen", "hein", "hn", "ہو", "ہے", "ہیں"]),
    ("kya", &["kia", "kiya", "kyaa", "ky", "کیا"]),
    ("naam", &["nam", "name", "نام"]),
    ("tumhara", &[
        "tumhare", "tumhari", "tumara", "tumari", "tumharay", "tmhara", "tera", "teri", "apka", "apki",
        "apke", "aapka", "aapki", "aapke", "تمہارا", "تمہاری", "تمہارے", "تمھارا", "تیرا", "تیری",
        "آپکا", "آپکی",
    ]),
    ("apna", &["apni", "اپنا", "اپنی"]),
    ("apne", &["اپنے"]),
    ("taaruf", &["taruf", "taarruf", "tarruf", "tuaruf", "intro", "introduction", "تعارف"]),
    ("karwao", &[
        "karwain", "karwayen", "karwaen", "karwaein", "karwaiye", "karao", "karain", "karein", "karen",
        "karo", "kro", "krwao", "krain", "kar", "do", "dein", "den", "dijiye", "karwa", "krwa", "کروائیں",
        "کرواؤ", "کرائیں", "کراؤ", "کریں", "کرو", "کر", "دیں", "دو", "کروا",
    ]),
    ("bare", &["baare", "barey", "بارے"]),
    ("mein", &["me", "main", "mai", "میں"]),
    ("are", &["r"]),
    ("you", &["u"]),
    ("your", &["ur"]),
    ("what", &["whats", "wat"]),
    ("is", &["s"]),
    ("yourself", &["urself"]),
];

/// Greetings and politeness that may stand around the question.
#[rustfmt::skip]
const FILLERS: &[&str] = &[
    "hello", "helo", "hi", "hey", "salam", "salaam", "assalam", "asalam", "assalamualaikum", "aoa",
    "o", "alaikum", "walaikum", "bhai", "yaar", "yar", "ji", "jee", "acha", "achha", "ok", "okay",
    "sir", "please", "plz", "pls", "zara", "batao", "bata", "btao", "batayen", "bataen", "bataein",
    "bataye", "bataiye", "waise", "ye", "yeh", "k",
    "السلام", "علیکم", "سلام", "جی", "بھائی", "اچھا", "ذرا", "یہ", "بتاؤ", "بتائیں", "بتائیے", "بتا",
    "کہ",
];

/// "Of", the word that makes "ap ka" into "your".
const OF: [&str; 6] = ["ka", "ki", "ke", "کا", "کی", "کے"];

/// The forms of the question, in the words of [`SPELLINGS`]. Trailing "karwao" words are dropped
/// before the match ("apna taaruf karwa dein").
#[rustfmt::skip]
const FORMS: &[&str] = &[
    "tum kon ho", "tum kon", "tum ho kon", "kon ho tum", "tum kya ho",
    "ap kon ho", "ap kon", "ap ho kon", "kon ho ap", "ap kya ho",
    // "app" is kept apart: "app kya hai" asks what the app is, never who the assistant is.
    "app kon ho", "app kon",
    "tumhara naam", "tumhara naam kya", "tumhara naam kya ho", "tumhara kya naam ho",
    "kya naam ho tumhara", "naam kya ho tumhara",
    "apna taaruf", "tumhara taaruf", "apne bare mein", "tumhara bare mein",
    "who are you", "who you are", "what are you", "what you are", "your naam",
    "what is your naam", "what your naam", "introduce yourself", "about yourself",
];

/// The words of a question in one spelling each, without the greetings.
fn words_of(question: &str) -> Vec<String> {
    let typed: Vec<String> = key(question)
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_owned)
        .collect();
    // "tell me who you are": "tell me" asks nothing of its own ("me" is "mein" otherwise).
    let mut kept: Vec<String> = Vec::with_capacity(typed.len());
    let mut skip = false;
    for (at, word) in typed.iter().enumerate() {
        if skip {
            skip = false;
            continue;
        }
        if word == "tell" && typed.get(at.saturating_add(1)).is_some_and(|w| w == "me") {
            skip = true;
            continue;
        }
        if FILLERS.iter().any(|f| key(f) == *word) {
            continue;
        }
        let same = SPELLINGS
            .iter()
            .find(|(one, others)| key(one) == *word || others.iter().any(|o| key(o) == *word))
            .map_or_else(|| word.clone(), |(one, _)| (*one).to_owned());
        // "ap ka naam", "آپ کا نام" is "your name".
        if OF.iter().any(|of| key(of) == same)
            && let Some(last) = kept.last_mut()
            && last == "ap"
        {
            "tumhara".clone_into(last);
            continue;
        }
        kept.push(same);
    }
    while kept.last().is_some_and(|w| w == "karwao") {
        kept.pop();
    }
    kept
}

/// True when the whole question asks who the assistant is.
///
/// Example: "tum kon ho?", "who are you", "آپ کا نام کیا ہے" are true.
#[must_use]
pub fn asks_identity(question: &str) -> bool {
    if question.split_whitespace().count() > MAX_WORDS {
        return false;
    }
    let words = words_of(question).join(" ");
    FORMS.contains(&words.as_str())
}

/// The fixed answer in the app language.
#[must_use]
pub fn compose_identity(language: Language, words: &Words, read_at: &str) -> Composed {
    let mut answer = bare(read_at);
    answer.parts.push(AnswerPart::Text {
        text: words.text(language, IDENTITY_MESSAGE),
    });
    Composed::answered(answer)
}

#[cfg(test)]
mod tests {
    use super::asks_identity;

    #[test]
    fn every_way_of_asking_who_the_assistant_is() {
        for question in [
            "tum kon ho?",
            "tum kon ho",
            "Tum Kaun Ho",
            "tm kon ho",
            "tum koun ho?",
            "tum kon",
            "kon ho tum",
            "tu kon hai",
            "ap kon ho",
            "aap kon ho",
            "aap kaun hain",
            "aap kaun hain?",
            "ap kon hain",
            "app kon ho",
            "ap kya ho",
            "tum kya ho",
            "who are you",
            "Who are you?",
            "who r u",
            "what are you",
            "tell me who you are",
            "introduce yourself",
            "tell me about yourself",
            "what is your name",
            "what's your name?",
            "your name",
            "apna taaruf",
            "apna taaruf karwao",
            "apna taruf karwa dein",
            "apna taaruf karwa do",
            "اپنا تعارف کروا دیں",
            "apne baare mein batao",
            "tumhara naam kya hai",
            "tumhara naam kia he",
            "aap ka naam kya hai",
            "apka naam kya hai",
            "hello, tum kon ho?",
            "assalam o alaikum aap kon hain",
            "ye batao k tum kon ho",
            "تم کون ہو",
            "تم کون ہو؟",
            "آپ کون ہیں",
            "آپ کون ہیں؟",
            "آپ کون ہو",
            "تمہارا نام کیا ہے",
            "آپ کا نام کیا ہے",
            "اپنا تعارف کروائیں",
            "اپنے بارے میں بتائیں",
            "السلام علیکم آپ کون ہیں",
        ] {
            assert!(asks_identity(question), "{question}");
        }
    }

    #[test]
    fn a_question_of_the_books_or_the_app_is_never_the_identity() {
        for question in [
            "",
            "?",
            "akram kon hai",
            "akram kaun hai",
            "kaun hai",
            "kon ho",
            "app kya hai",
            "ye app kya hai",
            "tum akram ka bakaya batao",
            "tum kon ho aur akram ka bakaya kitna hai",
            "sab se bara buyer kon hai",
            "aap ke paas kitna cash hai",
            "tumhara bakaya",
            "mera naam kya hai",
            "munshi ka naam kya hai",
            "what are your dues",
            "who owes the most",
            "what is your commission",
            "اکرم کون ہے",
            "دکان کا نام کیا ہے",
            "wasooli kaise likhun",
        ] {
            assert!(!asks_identity(question), "{question}");
        }
    }
}
