//! The amount in words of a typed amount, for the amount boxes of the entry card (PRD FR-7.97,
//! FR-19.7, plan 113 Section 7.2). Read only: it writes nothing and works out no money, it only
//! parses the text like a money box does and says the result in words.
//!
//! Example: `"19,316"` in Urdu is "انیس ہزار تین سو سولہ روپے"; `"20+25"` in English is
//! "Forty-five rupees only"; `""`, `"abc"` and `"1,200.50"` give no words (the screen's own
//! preview says what is wrong with them).

use mandi_domain::core::auth::Language;
use mandi_domain::core::english_words::english_words;
use mandi_domain::core::money::parse_sum_rupees;
use mandi_domain::core::urdu_words::urdu_words;

use crate::context::Context;
use crate::error::ServiceError;
use crate::settings_ext;

/// The words of a typed amount in the language asked for, or `None` when the text is empty, is not
/// whole rupees (a simple sum such as `20+25` is read, PRD FR-7.48), is below 0 or is above the
/// largest allowed amount. English uses the saved number grouping (PRD FR-19.7).
///
/// # Errors
/// `ServiceError::Db` when the grouping setting cannot be read.
pub fn amount_words(
    ctx: &Context,
    text: &str,
    language: Language,
) -> Result<Option<String>, ServiceError> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    let Ok(amount) = parse_sum_rupees(trimmed) else {
        return Ok(None);
    };
    Ok(match language {
        Language::Ur => urdu_words(amount).ok(),
        Language::En => english_words(amount, settings_ext::number_grouping(ctx)?).ok(),
    })
}
