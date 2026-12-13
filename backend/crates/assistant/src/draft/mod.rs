//! The entry card of the question panel (PRD FR-7.94 to FR-7.102, plan 113 Sections 5, 6, 13 and
//! 17).
//!
//! The assistant PREPARES an entry; the Owner SAVES it with one press, through the screen's own save
//! command with `origin: assistant` (`mandi_core::origin`). This module holds only the contract the
//! panel and the backend share (plan 113 T1): the action words ([`action`]), the card
//! ([`DraftCard`]), the two commands that go with it ([`AssistantDraftAnswerInput`],
//! [`AssistantDraftCloseInput`]) and the end of a draft ([`DraftOutcome`]). The logic that builds a
//! card, reads an answer and checks it arrives with plan 113 T2.
//!
//! Money travels as text, the way the screen sends it, and the card then calls the screen's own
//! preview command with it (Code Standards Q12). A draft holds no amount in the database.
//!
//! Example (E2E-71, after Events 1 to 5): "akram se 5000 wasooli" gives a card with action
//! `receipt`, mode `new`, the fields `party` (`a20`, from the question), `amount` (`5000`, from the
//! question) and `date` (today, `app_default`), nothing missing and no question.

pub mod action;
pub mod close;
mod decide;
pub mod edit;
pub mod edit_ventures;
pub mod engine;
pub mod find;
mod frame;
pub mod hear;
pub mod keys;
pub mod list;
pub mod phase_b;
pub mod phase_c;
pub mod prepare;
pub mod resolve;
pub mod state;
mod stops;

use mandi_services::core::error::FieldError;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub use action::DraftAction;
pub use edit::{DraftEdit, EditRefusal};
pub use find::DraftEntryRef;

use crate::answer::{AnswerName, AnswerOption};

/// Whether the card makes a new entry or changes a saved one (plan 113 Section 11).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum DraftMode {
    /// A new entry.
    New,
    /// A change to a saved entry: `entity_id` names it, and the save needs the reason and the
    /// Owner's sign on any day (rule W5, `ERR_SIGN_REQUIRED`).
    Edit,
}

impl DraftMode {
    /// The word of the `mode` column of `assistant_drafts`.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            DraftMode::New => "new",
            DraftMode::Edit => "edit",
        }
    }
}

/// Where the text of a card field came from (rule W7: never the model's own number).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum FieldSource {
    /// Words or a number the Owner wrote in a message (read by `domain::figures::question_numbers`
    /// for money, or found in his words for text).
    Question,
    /// Typed by the Owner in the card.
    Card,
    /// A screen button the Owner asked for in words ("pura bakaya", PRD FR-7.58).
    Button,
    /// Filled by the app and shown, changeable: today's date, the next free code, the only open
    /// garden.
    AppDefault,
    /// On an edit card: as it is saved in the books, not changed.
    Saved,
}

/// One box of the card. The text is shown and sent as the screen's own input would be.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct DraftField {
    /// The name of the box, the same as the field of the screen's input, for example `party`,
    /// `amount`, `date`, `narration`. The words of each action are plan 113 Section 13.
    pub key: String,
    /// What is in the box, as text: a number as typed (`5000`), a date as `YYYY-MM-DD`, a record as
    /// its key (`a20`, the key `assistant_pick` sends), a name as written. Empty when missing.
    pub text: String,
    /// Where the text came from.
    pub source: FieldSource,
    /// True for a compulsory box (plan 113 Section 13), false for an optional one.
    pub required: bool,
    /// Only on an edit card: the saved text of the box. The box changed when `text` differs from
    /// it ("رقم 10,000 تھی، اب 9,000", PRD FR-7.95).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub old: Option<String>,
}

/// One answer button of a card question.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct DraftChoice {
    /// What `assistant_draft_answer` sends back as `choice`: a record key (`a20`) or a fixed word
    /// such as `buyer`, `seller`, `shop`, `partner`. The panel draws a fixed word from its own
    /// Fluent text (`assistant-draft-choice-<key>-<value>`); the backend never sends words.
    pub value: String,
    /// For a record choice: the record, as the buttons of "کون سا؟" show it. Missing for a fixed
    /// word.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub option: Option<AnswerOption>,
    /// For "کون سا؟" about saved entries: the entry (type, number, date, name, amount).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub entry: Option<DraftEntryRef>,
}

/// The one question the card asks next, with buttons when there are choices (plan 113 Section 8).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct DraftQuestion {
    /// The box the question is about: one of `missing`.
    pub key: String,
    /// The buttons. Empty when the answer is typed text (an amount, a name, a reason).
    pub choices: Vec<DraftChoice>,
    /// The short question the line shows, as the id of a Fluent message (plan 114 C2): the panel
    /// writes the words, the backend only says which one. One of `assistant-ask-amount`,
    /// `-which-amount` (more than one number, `choices` are the numbers), `-party` (a name is
    /// missing), `-which` (2 to 5 records or entries match, `choices`), `-narrow` (more than 5
    /// match, a typed answer), `-not-found` (the name is in no account, `choices` are the close
    /// names, up to 5), `-type` (the kind of entry or expense is asked), `-account-type` (a new
    /// account: بیوپاری, گاہک or الگ کھاتہ), `-date`, `-head` (the expense head), `-name` (one
    /// question for the two spellings), `-opening-side`
    /// (بنام or جمع, with the amount of `opening_amount` when it is given), `-opening-dr` and
    /// `-opening-cr` (the amount of that side), `-new-or-edit` (a new expense or the saved one
    /// changed: key `mode`, no box of the card, `choices` `new` and `edit`) and `-box` (any other
    /// box: the panel's words for the box `key`; there is no general question).
    pub ask: String,
    /// The words the Owner typed for a name that matched none or too many ("انس"), for the
    /// message of `-not-found` and `-narrow`. Missing on every other question.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub typed: Option<String>,
}

/// The entry card of the question panel: the answer kind `draft` of `assistant_ask` (plan 113
/// Section 17).
///
/// Example: a وصولی with the party and the amount given: `fields` holds `party`, `amount` and
/// `date`, `missing` is empty and `question` is null, so the card is ready to save. A وصولی with
/// only an amount: `missing` is `["party"]` and `question` is `{ key: "party", choices: [] }`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct DraftCard {
    /// The id of the draft, made by the app (1 to 64 of `A-Z a-z 0-9 - _`). The save sends it back
    /// in `origin`, and it saves once only (rule W13).
    pub draft_id: String,
    /// What the card makes.
    pub action: DraftAction,
    /// A new entry or a change.
    pub mode: DraftMode,
    /// For an edit: the saved entry (its id in its own table). Null for a new entry.
    #[ts(type = "number | null")]
    pub entity_id: Option<i64>,
    /// Every box the card has now, compulsory ones first, in the order the screen has them.
    pub fields: Vec<DraftField>,
    /// The keys of the compulsory boxes that are still empty. Empty: the card can be saved.
    pub missing: Vec<String>,
    /// The next question, for the first of `missing`. Null when nothing is missing.
    pub question: Option<DraftQuestion>,
    /// Every question the card has now, one for each of `missing` and in that order, except that
    /// a name is asked once for its two spellings; `question` is the first. The panel shows them one under the other (plan 114 D8). Each is answered by its
    /// own `key`, in any order. Empty when nothing is missing.
    pub questions: Vec<DraftQuestion>,
    /// The party, head, partner, person or khata of the line, with its code, for the short line
    /// and its question ("ہارون کی وصولی کتنی؟", plan 114 C2). Missing while none is chosen.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub name: Option<AnswerName>,
    /// What the books say about the card as it is now (plan 113 Section 9, PRD FR-7.99): a وصولی
    /// above what he owes, an amount far above the usual, the same entry already saved today, a
    /// date that is not today, a credit limit passed, a name like an existing one. They ask and
    /// never block: the button then reads "ہاں، پھر بھی محفوظ کریں". Missing when there is none.
    /// The errors and the effect (cash below zero, a payment above the payable) still come from
    /// the screen's own preview.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub warnings: Option<Vec<FieldError>>,
    /// Only on a new-account card that was opened because a voucher named someone with no account
    /// ("faraz se 5000 wasooli", PRD FR-7.94): the action of that voucher. When the account is
    /// saved, call `assistant_draft_start` with this action and the same conversation: the voucher
    /// card comes back with the new account in `party` and the amount the Owner gave kept. Missing
    /// on every other card.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub then: Option<DraftAction>,
    /// Only on an edit card (`mode` is `edit`): the saved entry it changes. The card also needs a
    /// reason and the Owner's sign; they are not `fields` and never come here: the panel sends
    /// them with the save (PRD FR-7.97, FR-7.100).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub edit: Option<DraftEdit>,
    /// The entries of the same message that come after this card, in order, with the boxes they
    /// are filled with. The next one comes back when this card is saved (`then`). The panel shows
    /// them, so no number the Owner said is out of sight. Missing when the message held one entry.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub queued: Option<Vec<QueuedEntry>>,
}

/// An entry of the message that waits behind the shown card (RU-G01, BK-G04).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct QueuedEntry {
    pub action: DraftAction,
    pub fields: Vec<DraftField>,
}

/// How a draft ended (the `outcome` column of `assistant_drafts`, plan 113 Section 6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum DraftOutcome {
    /// Still open: the card is on screen. The only state a draft starts in.
    Open,
    /// The Owner saved it (S9). Set by the save itself, in its own transaction.
    Saved,
    /// The Owner left it, "رہنے دیں" (S13).
    Left,
    /// It ended untouched after 30 minutes, on "نیا سوال", logout, idle lock or closing the app
    /// (S14).
    Expired,
    /// The save failed and the card was not kept (S12 keeps the card, so this is rare).
    Failed,
}

impl DraftOutcome {
    /// The word of the outcome: the `outcome` column of `assistant_drafts`.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            DraftOutcome::Open => "open",
            DraftOutcome::Saved => "saved",
            DraftOutcome::Left => "left",
            DraftOutcome::Expired => "expired",
            DraftOutcome::Failed => "failed",
        }
    }
}

/// How the panel ends a draft by itself. The save ends its draft as `saved` in its own
/// transaction, so the panel never sends that.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum DraftCloseOutcome {
    /// "رہنے دیں" (S13).
    Left,
    /// The card timed out or the panel closed it (S14).
    Expired,
}

impl From<DraftCloseOutcome> for DraftOutcome {
    fn from(outcome: DraftCloseOutcome) -> Self {
        match outcome {
            DraftCloseOutcome::Left => DraftOutcome::Left,
            DraftCloseOutcome::Expired => DraftOutcome::Expired,
        }
    }
}

/// An answer to the question of a card (`assistant_draft_answer`). Give `text` for a typed answer or
/// `choice` for a button, not both and not neither (`ERR_REQUIRED` on `text`).
///
/// Example: the card asks "کس کا کھاتہ؟" with the buttons `buyer` and `seller`; the Owner presses
/// the first: `{ conversation_id: "c-1", draft_id: "d-7", key: "party_type", text: null, choice:
/// "buyer" }`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, TS)]
pub struct AssistantDraftAnswerInput {
    /// The conversation of the panel (`AskReply.conversation_id`).
    pub conversation_id: String,
    /// The draft the answer is for. `ERR_DRAFT_NOT_FOUND` when it is not in this conversation,
    /// `ERR_DRAFT_NOT_OPEN` when it has ended.
    pub draft_id: String,
    /// The box answered: the `key` of the card's question.
    pub key: String,
    /// A typed answer, raw text, 1 to 500 characters after trimming (`ERR_TEXT_TOO_LONG`).
    pub text: Option<String>,
    /// A button: the `value` of one of the question's `choices`.
    pub choice: Option<String>,
}

/// A write chip (plan 113 Section 7.5, state S0): opens an EMPTY card of one action with no model
/// call, no count and no internet (PRD FR-7.94). The reply is an `AskReply` of outcome `draft`: the
/// card with every box of the action (`draft::keys`), the app's defaults filled (today's date, the
/// next free code), `missing` listing the compulsory boxes, and `question` set to the first missing
/// box when it is a choice (the `kind` of a new account or of a خرچہ), else null. Nothing is sent to
/// the model. The draft row is made here.
///
/// Example: `{ action: "receipt", conversation_id: null }` gives the وصولی card with `party` and
/// `amount` missing and the date filled; `{ action: "account" }` also asks `kind` first.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, TS)]
pub struct AssistantDraftStartInput {
    /// What the chip makes. An action whose phase is not built yet is `ERR_NOT_IMPLEMENTED`.
    pub action: DraftAction,
    /// The conversation of the panel, or null to start a new one (the reply names it).
    pub conversation_id: Option<String>,
}

/// The end of a draft (`assistant_draft_close`): "رہنے دیں", or a card that timed out.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, TS)]
pub struct AssistantDraftCloseInput {
    /// The draft to end. `ERR_DRAFT_NOT_FOUND` for an unknown id; `ERR_DRAFT_NOT_OPEN` when it has
    /// ended already (a saved draft is never reopened or changed).
    pub draft_id: String,
    /// How it ends.
    pub outcome: DraftCloseOutcome,
}

/// What `assistant_draft_close` gives back.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct DraftClosed {
    /// The draft that ended.
    pub draft_id: String,
    /// How it ended.
    pub outcome: DraftOutcome,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_card_has_the_wire_shape_the_panel_reads() {
        let card = DraftCard {
            draft_id: "d-7".into(),
            action: DraftAction::Receipt,
            mode: DraftMode::New,
            entity_id: None,
            fields: vec![
                DraftField {
                    key: "party".into(),
                    text: String::new(),
                    source: FieldSource::Question,
                    required: true,
                    old: None,
                },
                DraftField {
                    key: "amount".into(),
                    text: "5000".into(),
                    source: FieldSource::Question,
                    required: true,
                    old: None,
                },
                DraftField {
                    key: "date".into(),
                    text: "2026-10-10".into(),
                    source: FieldSource::AppDefault,
                    required: false,
                    old: None,
                },
            ],
            missing: vec!["party".into()],
            question: Some(DraftQuestion {
                key: "party".into(),
                choices: vec![DraftChoice {
                    value: "buyer".into(),
                    option: None,
                    entry: None,
                }],
                ask: "assistant-ask-party".into(),
                typed: None,
            }),
            questions: Vec::new(),
            name: None,
            warnings: None,
            then: None,
            edit: None,
            queued: None,
        };
        let json = serde_json::to_value(&card).unwrap();
        assert_eq!(json["action"], "receipt");
        assert_eq!(json["mode"], "new");
        assert_eq!(json["entity_id"], serde_json::Value::Null);
        assert_eq!(json["fields"][2]["source"], "app_default");
        assert_eq!(json["missing"], serde_json::json!(["party"]));
        // A fixed-word choice has no `option` key at all.
        assert!(json["question"]["choices"][0].get("option").is_none());
        // No warning, no key.
        assert!(json.get("warnings").is_none());
        assert!(json.get("then").is_none());
    }

    #[test]
    fn the_outcome_words_are_the_words_of_the_table() {
        for (outcome, word) in [
            (DraftOutcome::Open, "open"),
            (DraftOutcome::Saved, "saved"),
            (DraftOutcome::Left, "left"),
            (DraftOutcome::Expired, "expired"),
            (DraftOutcome::Failed, "failed"),
        ] {
            assert_eq!(outcome.word(), word);
            assert_eq!(
                serde_json::to_string(&outcome).unwrap(),
                format!("\"{word}\"")
            );
        }
        // The panel can only leave or expire a draft.
        assert_eq!(
            DraftOutcome::from(DraftCloseOutcome::Left),
            DraftOutcome::Left
        );
        assert_eq!(
            DraftOutcome::from(DraftCloseOutcome::Expired),
            DraftOutcome::Expired
        );
        assert!(serde_json::from_str::<DraftCloseOutcome>("\"saved\"").is_err());
    }

    #[test]
    fn the_commands_read_their_inputs() {
        let start: AssistantDraftStartInput =
            serde_json::from_str(r#"{"action":"receipt","conversation_id":null}"#).unwrap();
        assert_eq!(start.action, DraftAction::Receipt);
        assert!(
            serde_json::from_str::<AssistantDraftStartInput>(
                r#"{"action":"robot","conversation_id":null}"#
            )
            .is_err()
        );
        let answer: AssistantDraftAnswerInput = serde_json::from_str(
            r#"{"conversation_id":"c-1","draft_id":"d-7","key":"party_type","text":null,"choice":"buyer"}"#,
        )
        .unwrap();
        assert_eq!(answer.choice.as_deref(), Some("buyer"));
        assert_eq!(answer.text, None);
        let close: AssistantDraftCloseInput =
            serde_json::from_str(r#"{"draft_id":"d-7","outcome":"left"}"#).unwrap();
        assert_eq!(close.outcome, DraftCloseOutcome::Left);
    }
}
