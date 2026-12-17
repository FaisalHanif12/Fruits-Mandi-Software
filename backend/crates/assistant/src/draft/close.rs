//! The close names of a name that is in no account (plan 114 C3, PRD FR-7.101 S9).
//!
//! "faraz" is not in the books, but "faraaz" and "firaz" are: they are offered as buttons, up to 4,
//! so a misspelt name never ends in "no such name". The search of the pickers and of the model's
//! `find` already takes a letter or two away; this one goes a little further, because it is asked
//! only after they found nothing. It never picks: the Owner does (rule W9). Only seller and buyer
//! accounts are offered, as for a voucher.
//!
//! Example: "arshd" is close to "Arshad" (one letter), and "Zubair" is not close to "Akram".

use mandi_services::core::accounts::{AccountScope, AccountType, SearchAccountsInput};
use mandi_services::core::search::SearchScope;
use mandi_services::core::text;
use mandi_services::search;

use super::engine::{answer_name, is_app_account, name_words, plain_option};
use crate::answer::{AnswerOption, OptionRole};
use crate::run::Run;
use crate::tools::names_only::distance;

/// The most close names offered.
const MAX_CLOSE: usize = 4;
/// The records read from one page of the search.
const PAGE: u32 = 200;
/// The most pages read: 4,000 accounts of each kind.
const PAGES: u32 = 20;

/// The accounts whose name is close to the typed words, the closest first, then by code. Empty when
/// none is, or when the books cannot be read.
pub(super) fn names(run: &Run<'_>, typed: &str) -> Vec<AnswerOption> {
    let typed_words = name_words(typed);
    if typed_words.is_empty() {
        return Vec::new();
    }
    let mut found: Vec<(usize, String, AnswerOption)> = Vec::new();
    for scope in [SearchScope::Seller, SearchScope::Buyer] {
        for page in 0..PAGES {
            let offset = page.saturating_mul(PAGE);
            let Ok(hits) = search::search_page(&run.snap, run.d.actor, scope, "", offset, PAGE)
            else {
                break;
            };
            let count = hits.len();
            for hit in hits {
                let mut own = name_words(&hit.name_ur);
                own.extend(name_words(&hit.name_en));
                if let Some(score) = gap(&typed_words, &own) {
                    let mut option = plain_option(
                        format!("a{}", hit.id),
                        answer_name(&hit.name_ur, &hit.name_en, Some(&hit.code)),
                    );
                    option.role = Some(if scope == SearchScope::Seller {
                        OptionRole::Seller
                    } else {
                        OptionRole::Buyer
                    });
                    // No voucher takes the app's own accounts, so they are never offered.
                    if !is_app_account(run, &option) {
                        found.push((score, hit.code.clone(), option));
                    }
                }
            }
            if count < usize::try_from(PAGE).unwrap_or(usize::MAX) {
                break;
            }
        }
    }
    found.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    found
        .into_iter()
        .take(MAX_CLOSE)
        .map(|(_, _, option)| option)
        .collect()
}

/// The people of ادھار رقم whose name is close to the typed words, the closest first, at most four.
/// Only for a line about money lent: a receipt or a payment never offers them (BK-Y08).
pub(super) fn lent(run: &Run<'_>, typed: &str) -> Vec<AnswerOption> {
    let typed_words = name_words(typed);
    if typed_words.is_empty() {
        return Vec::new();
    }
    let mut found: Vec<(usize, String, AnswerOption)> = Vec::new();
    for page in 0..PAGES {
        let Ok(hits) = search::search_accounts(
            &run.snap,
            run.d.actor,
            &SearchAccountsInput {
                scope: AccountScope::Any,
                control_id: None,
                text: String::new(),
                limit: PAGE,
                offset: page.saturating_mul(PAGE),
                include_dead: None,
                with_chukta: None,
            },
        ) else {
            break;
        };
        let count = hits.len();
        for hit in hits {
            if hit.account_type != AccountType::MoneyLent {
                continue;
            }
            let mut own = name_words(&hit.name_ur);
            own.extend(name_words(&hit.name_en));
            if let Some(score) = gap(&typed_words, &own) {
                let mut option = plain_option(
                    format!("a{}", hit.id),
                    answer_name(&hit.name_ur, &hit.name_en, Some(&hit.code)),
                );
                option.role = Some(OptionRole::MoneyLent);
                found.push((score, hit.code.clone(), option));
            }
        }
        if count < usize::try_from(PAGE).unwrap_or(usize::MAX) {
            break;
        }
    }
    found.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    found
        .into_iter()
        .take(MAX_CLOSE)
        .map(|(_, _, option)| option)
        .collect()
}

/// The partners whose name is close to the typed words, the closest first, at most four.
pub(super) fn partners(run: &Run<'_>, typed: &str) -> Vec<AnswerOption> {
    let typed_words = name_words(typed);
    if typed_words.is_empty() {
        return Vec::new();
    }
    let mut found: Vec<(usize, AnswerOption)> = Vec::new();
    for option in super::engine::partner_options(run) {
        let mut own = name_words(&option.name.name_ur);
        own.extend(name_words(&option.name.name_en));
        if let Some(score) = gap(&typed_words, &own) {
            found.push((score, option));
        }
    }
    found.sort_by_key(|(score, _)| *score);
    found
        .into_iter()
        .take(MAX_CLOSE)
        .map(|(_, option)| option)
        .collect()
}

/// The word of the Owner's messages that the model wrote in Urdu letters ("ایشن" for "eshan"): the one
/// word whose Urdu spelling is close to it, or `None` when none or two are (BK-M05). The party is
/// then looked for, or asked with the close names, by the Owner's own spelling.
pub(super) fn own_word_for(run: &Run<'_>, model_word: &str, messages: &[&str]) -> Option<String> {
    let wanted = name_words(model_word);
    if wanted.len() != 1 || model_word.is_ascii() {
        return None;
    }
    let mut found: Option<(String, String)> = None;
    for message in messages {
        for word in message.split_whitespace() {
            let word = word.trim_matches(|c: char| !c.is_alphanumeric());
            if word.chars().count() < 3 || word.chars().any(|c| c.is_ascii_digit() || !c.is_ascii())
            {
                continue;
            }
            let Some(urdu) = super::engine::top_translit(
                run,
                word,
                mandi_services::core::translit::Direction::ToUrdu,
            ) else {
                continue;
            };
            let own = name_words(&urdu);
            if gap(&wanted, &own).is_none() {
                continue;
            }
            match &found {
                Some((_, seen)) if *seen == own.join(" ") => {}
                Some(_) => return None,
                None => found = Some((word.to_owned(), own.join(" "))),
            }
        }
    }
    found.map(|(word, _)| word)
}

/// How far the typed words are from a name: the sum, over the typed words, of the distance to the
/// closest word of the name. `None` when a typed word has no close word. A word of 3 letters or
/// fewer may be one letter away, of 4 or 5 two, of more three; the same sound counts as one; a word
/// the name starts with counts as none.
pub(super) fn gap(typed: &[String], own: &[String]) -> Option<usize> {
    let mut total = 0_usize;
    for word in typed {
        let allowed = match word.chars().count() {
            0..=3 => 1,
            4..=5 => 2,
            _ => 3,
        };
        let sound = text::search_phonetic(word);
        let best = own
            .iter()
            .map(|name_word| {
                if name_word.starts_with(word.as_str()) {
                    return 0;
                }
                let far = distance(word, name_word);
                let same_sound =
                    sound.chars().count() >= 2 && text::search_phonetic(name_word) == sound;
                if same_sound { far.min(1) } else { far }
            })
            .min()?;
        if best > allowed {
            return None;
        }
        total = total.saturating_add(best);
    }
    Some(total)
}

#[cfg(test)]
mod tests {
    use super::gap;

    fn words(text: &[&str]) -> Vec<String> {
        text.iter().map(|w| (*w).to_owned()).collect()
    }

    #[test]
    fn a_letter_away_is_close_and_a_stranger_is_not() {
        // One letter missing is one away; a name that starts with the typed word is none away.
        assert_eq!(gap(&words(&["arshd"]), &words(&["arshad"])), Some(1));
        assert_eq!(gap(&words(&["arsh"]), &words(&["arshad"])), Some(0));
        assert!(gap(&words(&["faraz"]), &words(&["faraaz"])).is_some());
        assert!(gap(&words(&["zubair"]), &words(&["akram"])).is_none());
    }

    #[test]
    fn every_typed_word_must_be_close() {
        assert!(gap(&words(&["haroon", "xyz"]), &words(&["haroon", "rashid"])).is_none());
        assert!(gap(&words(&["haroon", "rashed"]), &words(&["haroon", "rashid"])).is_some());
    }
}
