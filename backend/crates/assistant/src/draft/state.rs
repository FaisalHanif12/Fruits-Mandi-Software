//! The card the assistant keeps while a draft is open (plan 113 Section 5, rules W7, W13, W14).
//!
//! The panel draws a [`DraftCard`]; this is where its boxes live between messages. The database
//! keeps only the draft row (`assistant_drafts`, no amount); the boxes are in memory for the
//! life of the draft, 30 minutes untouched (state S14). A restart ends every card, like a
//! question that waits.
//!
//! Example: after "akram se 5000 wasooli" the state holds `party = a20` (from the question),
//! `amount = 5000` (from the question) and `date = 2026-10-10` (app default); `missing()` is empty.

use std::time::{Duration, Instant};

use mandi_services::core::error::FieldError;

use super::keys::{self, FieldSpec};
use super::{
    DraftAction, DraftCard, DraftChoice, DraftField, DraftMode, DraftQuestion, FieldSource,
};
use crate::answer::AnswerOption;

/// How long an untouched draft lives (plan 113 state S14).
pub const DRAFT_LIFETIME: Duration = Duration::from_secs(30 * 60);

/// The default word of a `date` box.
const TODAY: &str = "today";
/// The default word of the code box of a new account.
const NEXT_FREE_CODE: &str = "next_free_code";

/// The boxes of one open draft.
#[derive(Debug, Clone)]
pub struct CardState {
    /// The id the card carries.
    pub draft_id: String,
    /// The conversation of the panel it belongs to.
    pub conversation_id: String,
    /// What it makes. It changes when the Owner answers the `kind` box of a shared card.
    pub action: DraftAction,
    /// A new entry or a change.
    pub mode: DraftMode,
    /// For an edit: the saved entry.
    pub entity_id: Option<i64>,
    /// Every box, in the order of the screen.
    pub fields: Vec<DraftField>,
    /// The records offered for the box the card asks about now: the key of the box and the buttons
    /// ("کون سا؟", rule W8).
    pub offered: Option<(String, Vec<AnswerOption>)>,
    /// For a new-account card opened because a voucher named someone with no account: the voucher
    /// that comes back once the account is saved.
    pub then: Option<DraftAction>,
    /// When the Owner last touched the card.
    pub touched: Instant,
}

/// A voucher that named someone with no account (PRD FR-7.94): what the Owner already said is kept
/// in the conversation's memory, with no draft row and nothing in the database (a draft stores no
/// amount, rule W13), until the new account is saved and the voucher card comes back.
#[derive(Debug, Clone)]
pub struct PendingVoucher {
    /// The voucher the Owner asked for.
    pub action: DraftAction,
    /// The boxes he filled with his own words (never the party): the amount as he typed it.
    pub fields: Vec<(String, String, FieldSource)>,
    /// The name he gave, as he wrote it, to start the new account's name.
    pub party_text: String,
    /// The draft of the new-account card, once it is open.
    pub account_draft: Option<String>,
    /// When it was last touched.
    pub touched: Instant,
}

impl PendingVoucher {
    /// True when it is older than a draft may live.
    #[must_use]
    pub fn is_stale(&self) -> bool {
        self.touched.elapsed() > DRAFT_LIFETIME
    }
}

/// The boxes of an action as a new card holds them: every key empty, the app's defaults filled.
/// `today` is the date of the day, `YYYY-MM-DD`; `next_code` the next free code of a new account.
///
/// Example: `blank_fields(DraftAction::Receipt, "2026-10-10", None)` is `party` and `amount`
/// (compulsory, empty), then `date` (`2026-10-10`, app default), `collector` and `narration`.
#[must_use]
pub fn blank_fields(action: DraftAction, today: &str, next_code: Option<&str>) -> Vec<DraftField> {
    keys::fields_of(action)
        .iter()
        .map(|spec| {
            let (text, source) = match spec.default {
                Some(TODAY) => (today.to_owned(), FieldSource::AppDefault),
                Some(NEXT_FREE_CODE) => (
                    next_code.unwrap_or_default().to_owned(),
                    FieldSource::AppDefault,
                ),
                Some(other) => (other.to_owned(), FieldSource::AppDefault),
                None => (String::new(), FieldSource::Card),
            };
            DraftField {
                key: spec.key.to_owned(),
                text,
                source,
                required: spec.required,
            }
        })
        .collect()
}

impl CardState {
    /// A new, blank card of an action.
    #[must_use]
    pub fn new(
        draft_id: &str,
        conversation_id: &str,
        action: DraftAction,
        today: &str,
        next_code: Option<&str>,
    ) -> Self {
        Self {
            draft_id: draft_id.to_owned(),
            conversation_id: conversation_id.to_owned(),
            action,
            mode: DraftMode::New,
            entity_id: None,
            fields: blank_fields(action, today, next_code),
            offered: None,
            then: None,
            touched: Instant::now(),
        }
    }

    /// True when the card was not touched for [`DRAFT_LIFETIME`].
    #[must_use]
    pub fn is_stale(&self) -> bool {
        self.touched.elapsed() > DRAFT_LIFETIME
    }

    /// The text of a box, empty when the card has no such box or it is empty.
    #[must_use]
    pub fn text(&self, key: &str) -> &str {
        self.fields
            .iter()
            .find(|f| f.key == key)
            .map_or("", |f| f.text.as_str())
    }

    /// True when the card has the box.
    #[must_use]
    pub fn has(&self, key: &str) -> bool {
        self.fields.iter().any(|f| f.key == key)
    }

    /// Puts text into a box. A key the card does not have is ignored (a box the screen does not
    /// have is never made, plan 113 Section 13). Returns whether the box was there.
    pub fn set(&mut self, key: &str, text: &str, source: FieldSource) -> bool {
        self.touched = Instant::now();
        match self.fields.iter_mut().find(|f| f.key == key) {
            Some(field) => {
                field.text = text.to_owned();
                field.source = source;
                true
            }
            None => false,
        }
    }

    /// The spec of a box.
    #[must_use]
    pub fn spec(&self, key: &str) -> Option<&'static FieldSpec> {
        keys::fields_of(self.action).iter().find(|s| s.key == key)
    }

    /// The keys of the compulsory boxes that are still empty, in the order of the screen. The
    /// opening amount of a new account counts only when an opening side is chosen.
    #[must_use]
    pub fn missing(&self) -> Vec<String> {
        self.fields
            .iter()
            .filter(|f| f.required && f.text.trim().is_empty())
            .filter(|f| {
                f.key != "opening_amount" || matches!(self.text("opening_side"), "dr" | "cr")
            })
            .map(|f| f.key.clone())
            .collect()
    }

    /// The card as the panel draws it. `warnings` are those of the books checks, `partners` the
    /// buttons of a partner question (one for each active partner).
    #[must_use]
    pub fn to_card(&self, warnings: Vec<FieldError>, partners: &[AnswerOption]) -> DraftCard {
        let missing = self.missing();
        let question = missing.first().map(|key| {
            let choices = self.choices_for(key, partners);
            DraftQuestion {
                key: key.clone(),
                choices,
            }
        });
        DraftCard {
            draft_id: self.draft_id.clone(),
            action: self.action,
            mode: self.mode,
            entity_id: self.entity_id,
            fields: self.fields_shown(),
            missing,
            question,
            warnings: (!warnings.is_empty()).then_some(warnings),
            then: self.then,
        }
    }

    /// The boxes as the card shows them: the opening amount of a new account is compulsory only
    /// when a side is chosen.
    fn fields_shown(&self) -> Vec<DraftField> {
        let opening = matches!(self.text("opening_side"), "dr" | "cr");
        self.fields
            .iter()
            .map(|f| {
                let mut f = f.clone();
                if f.key == "opening_amount" {
                    f.required = opening;
                }
                f
            })
            .collect()
    }

    /// The buttons of the question about a box: the fixed words of a choice box, the records that
    /// matched a name ("کون سا؟"), or a button for each partner.
    fn choices_for(&self, key: &str, partners: &[AnswerOption]) -> Vec<DraftChoice> {
        if let Some((offered_key, options)) = &self.offered
            && offered_key == key
        {
            return options
                .iter()
                .map(|o| DraftChoice {
                    value: o.key.clone(),
                    option: Some(o.clone()),
                })
                .collect();
        }
        match self.spec(key) {
            Some(spec) if !spec.choices.is_empty() => spec
                .choices
                .iter()
                .map(|word| DraftChoice {
                    value: (*word).to_owned(),
                    option: None,
                })
                .collect(),
            Some(spec) if spec.kind == keys::FieldKind::Partner => partners
                .iter()
                .map(|o| DraftChoice {
                    value: o.key.clone(),
                    option: Some(o.clone()),
                })
                .collect(),
            _ => Vec::new(),
        }
    }

    /// Changes the action of a shared card (the `kind` box, PRD FR-7.67): the boxes of the new
    /// action replace the old, and only the shared ones (date, amount, narration) keep their
    /// text, as on the screen. The draft id stays.
    pub fn switch_action(&mut self, action: DraftAction, today: &str) {
        let mut fresh = blank_fields(action, today, None);
        for field in &mut fresh {
            if matches!(field.key.as_str(), "date" | "amount" | "narration")
                && let Some(old) = self.fields.iter().find(|f| f.key == field.key)
            {
                field.text.clone_from(&old.text);
                field.source = old.source;
            }
        }
        self.action = action;
        self.fields = fresh;
        self.offered = None;
        self.touched = Instant::now();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_blank_receipt_misses_the_party_and_the_amount() {
        let card = CardState::new("d-1", "c-1", DraftAction::Receipt, "2026-10-10", None);
        assert_eq!(card.missing(), vec!["party", "amount"]);
        assert_eq!(card.text("date"), "2026-10-10");
        let shown = card.to_card(Vec::new(), &[]);
        assert_eq!(
            shown.question.as_ref().map(|q| q.key.as_str()),
            Some("party")
        );
        assert!(shown.warnings.is_none());
    }

    #[test]
    fn a_filled_card_has_no_question() {
        let mut card = CardState::new("d-1", "c-1", DraftAction::Receipt, "2026-10-10", None);
        assert!(card.set("party", "a20", FieldSource::Question));
        assert!(card.set("amount", "5000", FieldSource::Question));
        assert!(!card.set("no_such_box", "x", FieldSource::Card));
        assert!(card.missing().is_empty());
        assert!(card.to_card(Vec::new(), &[]).question.is_none());
    }

    #[test]
    fn the_opening_amount_is_asked_only_after_a_side() {
        let mut card = CardState::new(
            "d-1",
            "c-1",
            DraftAction::Account,
            "2026-10-10",
            Some("0022"),
        );
        card.set("kind", "buyer", FieldSource::Question);
        card.set("name_ur", "طارق", FieldSource::Question);
        card.set("name_en", "Tariq", FieldSource::Question);
        assert_eq!(card.missing(), vec!["opening_side"]);
        card.set("opening_side", "none", FieldSource::Card);
        assert!(card.missing().is_empty());
        card.set("opening_side", "dr", FieldSource::Card);
        assert_eq!(card.missing(), vec!["opening_amount"]);
        assert_eq!(card.text("code"), "0022");
    }

    #[test]
    fn a_kind_change_keeps_only_the_shared_boxes() {
        let mut card = CardState::new("d-1", "c-1", DraftAction::ShopExpense, "2026-10-10", None);
        card.set("amount", "3000", FieldSource::Question);
        card.set("head", "h4", FieldSource::Question);
        card.set("narration", "bill", FieldSource::Question);
        card.switch_action(DraftAction::PersonalExpense, "2026-10-10");
        assert_eq!(card.action, DraftAction::PersonalExpense);
        assert_eq!(card.text("amount"), "3000");
        assert_eq!(card.text("narration"), "bill");
        assert!(!card.has("head"));
        assert_eq!(card.text("partner"), "");
    }
}
