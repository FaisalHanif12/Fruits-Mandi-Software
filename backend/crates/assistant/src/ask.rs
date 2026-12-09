//! The commands that ask a question and the reply they all give (PRD FR-7.72 to FR-7.82, D6
//! Section 2, plan 48 Section 4).
//!
//! `assistant_ask` sends a typed question to the model. `assistant_quick` answers a chip with no
//! model (FR-7.80). `assistant_pick` goes on after "کون سا؟" or after the partner code (FR-7.77,
//! FR-7.82). `assistant_rerun` reads an old answer again on today's books (FR-7.84). All four
//! give an [`AskReply`] and none writes to the books; each writes one row of the question log.
//!
//! The app language is not sent with a question: the backend reads the saved language
//! preference (`prefs_set`, PRD FR-7.30), the same one the panel's language switch writes.
//!
//! Example (worked day): `assistant_ask {"text": "ikram ke total bakaya kitne hai",
//! "conversation_id": null}` gives outcome `answered`, one `name`, one `text` and one `figure`
//! part (288000 paisa, side `dr`, checked), the R13 table, and `count_today` 1 of `limit` 40.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::answer::{Answer, AnswerName, AnswerOption, ConfirmOption, EntryRoute};
use crate::draft::{DraftCard, EditRefusal};

/// How a question ended (PRD FR-7.84). The log stores the same word.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum AskOutcome {
    /// A checked answer.
    Answered,
    /// An answer with an estimate figure (the amber band shows).
    Estimate,
    /// An answer with advice (the advice band shows).
    Advice,
    /// Two to five names fit: the panel shows a button for each (`options`).
    WhichOne,
    /// The words could mean two figures: the app asks which, and shows no figure until the Owner
    /// chooses (plan 107 section 2b). The question is in `answer`, the buttons in `confirm`. The
    /// question log keeps it as `which_one`.
    Confirm,
    /// The period is not one the app knows: ask for the dates.
    NeedDates,
    /// The question needs a party and names none.
    NeedParty,
    /// No name fits: the panel shows up to 3 closest names (`options`).
    NotFound,
    /// The question is outside the books.
    OutsideBooks,
    /// The Owner asked for a change; the assistant only tells (`entry_route`).
    ChangeRefused,
    /// The assistant prepared an entry (PRD FR-7.94, plan 113): `draft` holds the card, which the
    /// panel draws in its form size. Nothing is saved until the Owner presses محفوظ کریں. The
    /// question log keeps it as `answered`.
    Draft,
    /// The model's reply could not be used, or it said it could not tell what was asked, or a limit
    /// stopped the question (then `stop_reason` says which).
    NotUnderstood,
    /// The answer failed its checks twice: the panel shows the tool results as plain tables.
    ChecksFailed,
    /// A figure's two places differ: the answer is refused (final, no rewrite).
    RecordsDiffer,
    /// A partner figure is needed and the section is locked: the question waits for the code.
    Locked,
    /// 40 questions are done today.
    LimitReached,
    /// There is no internet.
    Offline,
    /// The model could not answer (see `failure`).
    Error,
    /// The question reached its hard limit of 25 seconds (plan 55 Section 3), or the line dropped
    /// after the books were read: `answer` holds what was read as plain tables, and the panel adds
    /// a plain line that the answer is late. Never an error and never "not understood". If
    /// nothing was read the question ends as `error` instead.
    TimeLimit,
}

/// Why a model call or the connection test failed. The panel has one reviewed message for each.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum FailureKind {
    /// No internet: the connection to the service could not be made, even after one retry (plan 52
    /// item 6). A connection that was made and then dropped is `dropped`, not this.
    Offline,
    /// The connection was made and then dropped before the answer came, even after one retry
    /// (plan 52 item 6). The internet may be fine, so the panel does not say it is down.
    Dropped,
    /// No reply within 12 seconds of a try (and again after the one retry), or the question went
    /// past 25 (plan 55 Section 3). A timeout at any stage, the wait for the first byte or the read
    /// of the body, is this and never `bad_reply`. When the books were read first, the question
    /// ends as `time_limit` with what was read instead.
    Timeout,
    /// HTTP 401: the key is wrong.
    BadKey,
    /// HTTP 402: no credit left on the key.
    NoCredit,
    /// HTTP 404: no Azure endpoint matches the provider rules (zero retention, no fallback), for
    /// example a model that Azure does not serve.
    NoEndpoint,
    /// HTTP 429: busy, try again.
    Busy,
    /// HTTP 5xx: the service failed.
    Server,
    /// A reply the app cannot use: bad JSON, a cut-off reply (`finish_reason` length), a reply
    /// too big.
    BadReply,
    /// Anything else.
    Other,
}

/// The failure behind outcome `error` or `offline`, and behind a failed connection test.
///
/// Example: a 403 whose body says `{"error":{"code":403,"message":"Key limit exceeded"}}` has
/// `http_status` 403 and `reason` `403: Key limit exceeded`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct AssistantFailure {
    /// What kind of failure.
    pub kind: FailureKind,
    /// The HTTP status when there was a reply (401, 402, 404, 429, 500 ...). Null otherwise.
    #[ts(type = "number | null")]
    pub http_status: Option<i64>,
    /// What the provider said when it refused the call: its error message and code, or the start of
    /// its reply, on one line of at most 300 characters, with anything that looks like a key hidden
    /// (`provider_reason`, NFR-OBS-2, NFR-SEC-7). Left out when the reply had no body or there was
    /// no reply.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub reason: Option<String>,
}

/// Why a question was stopped before it was answered (plan 51 B2). Only with outcome
/// `not_understood`. The panel then says the books could not be read in the time allowed and asks
/// the Owner to ask in smaller parts, instead of "I did not understand".
///
/// Example: the model used its 4 calls on tool refusals: `stop_reason` is `calls`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum StopReason {
    /// The question used its model calls (4, and the one rewrite).
    Calls,
    /// The question used its token limit (input or output).
    Tokens,
}

impl StopReason {
    /// The word the question log keeps in `finish_reason`.
    pub fn word(self) -> &'static str {
        match self {
            StopReason::Calls => "call_limit",
            StopReason::Tokens => "token_limit",
        }
    }
}

/// The kind of record a name was asked for, with a `not_found` (plan 52 Section 8). The panel's
/// words follow it: "no seller by that name", "no item by that name".
///
/// Example: "Faisal ne kya becha" searches a seller: `seller`. A made-up item gives `item`; a
/// search in no particular role (a city, a ledger of any account) gives `any`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum AskedRole {
    /// A seller (بیوپاری).
    Seller,
    /// A buyer (گاہک).
    Buyer,
    /// An item (قسم مال).
    Item,
    /// A partner (شراکت دار).
    Partner,
    /// A garden (باغ).
    Garden,
    /// A market trip (مارکیٹ سفر).
    Trip,
    /// Any other record, or any account.
    Any,
}

/// A name that exists, but in another role than the one asked (plan 52 Section 8). With a
/// `not_found`: "This name is a buyer, not a seller."
///
/// Example: Faisal is a buyer and was asked as a seller: `{"key":"a31","id":31,"role":"buyer",
/// "name":{"name_ur":"فیصل","name_en":"Faisal",...}}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct FoundAs {
    /// The record's key, for example `a31`. `assistant_pick` takes it.
    pub key: String,
    /// The record's id.
    #[ts(type = "number")]
    pub id: i64,
    /// What he is: `seller`, `buyer` or `partner`.
    pub role: AskedRole,
    /// His name with the tag and code, to be shown through `displayName`.
    pub name: AnswerName,
}

/// What every ask command gives back (plan 48 Section 4).
///
/// Which fields are set for each outcome:
///
/// | outcome | `answer` | `options` | `entry_route` | `failure` |
/// |---|---|---|---|---|
/// | answered, estimate, advice | set | empty | null, or set when a change was also asked | null |
/// | which_one, not_found | null | the matches | null | null |
/// | not_found only | `asked_role` set; `found_as` set when the name is another role's | | | |
/// | need_dates, need_party, not_understood | null | empty | null | null |
/// | not_understood with `stop_reason` | null, or the plain tables of the results that were read | empty | null | null |
/// | outside_books | set (the nearest source) or null | empty | null | null |
/// | change_refused | set or null | empty | set | null |
/// | checks_failed, records_differ | set (tables, sources, differences) | empty | null | null |
/// | locked | null | empty | null | null (`locked` is true) |
/// | limit_reached | null | empty | null | null |
/// | offline, error | null | empty | null | set |
/// | time_limit | set (the plain tables of what was read) | empty | null | null |
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct AskReply {
    /// The row of the question log this reply is. `assistant_pick` and `assistant_rerun` take it.
    #[ts(type = "number")]
    pub question_id: i64,
    /// The conversation the panel keeps (PRD FR-7.78). The panel sends it with its next question.
    pub conversation_id: String,
    /// How the question ended.
    pub outcome: AskOutcome,
    /// The answer, or null (see the table above).
    pub answer: Option<Answer>,
    /// For `which_one` and `not_found`: up to 5 records.
    pub options: Vec<AnswerOption>,
    /// True when more than 5 names fit: the panel adds "اور بھی ہیں، کوڈ لکھیں" (PRD FR-7.77).
    pub more_options: bool,
    /// For `change_refused`: the entry screen to open, with the party chosen and no amount.
    pub entry_route: Option<EntryRoute>,
    /// True when the question waits for the partner code (outcome `locked`). After the code is
    /// given (`partners_code_unlock`), `assistant_pick` with `partner_code` goes on.
    pub locked: bool,
    /// For `error` and `offline`: why.
    pub failure: Option<AssistantFailure>,
    /// For `not_understood` after a limit: which one (plan 51 B2). Null for every other reply,
    /// including a `not_understood` where the model could not tell what was asked.
    pub stop_reason: Option<StopReason>,
    /// Today's counted questions, after this one (PRD FR-7.81). The panel shows "آج 5 / 40".
    #[ts(type = "number")]
    pub count_today: i64,
    /// The daily limit, 40.
    #[ts(type = "number")]
    pub limit: i64,
    /// For `not_found`: the kind of record that was asked for (plan 52 Section 8). Missing for
    /// every other outcome.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub asked_role: Option<AskedRole>,
    /// For `not_found` when the name exists in another role: that record, with his role. Missing
    /// otherwise (no such name at all, or any other outcome).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub found_as: Option<FoundAs>,
    /// The buttons of the outcome `confirm`, in order.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub confirm: Option<Vec<ConfirmOption>>,
    /// The entry card of the outcome `draft` (plan 113 Section 17). Missing for every other
    /// outcome.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub draft: Option<DraftCard>,
    /// The list card of the outcome `draft` when one message asked for several entries (PRD
    /// FR-7.101); `draft` is then missing. Missing for every other outcome.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub list: Option<crate::draft::list::DraftList>,
    /// An edit that gets no card (PRD FR-7.96): the screen's own error and the entry to open. With
    /// the outcome `change_refused`, or `not_found` for "ایسا کوئی اندراج نہیں ملا".
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub edit_refusal: Option<EditRefusal>,
}

/// A typed question.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, TS)]
pub struct AssistantAskInput {
    /// The question as typed, raw text in any script (no Roman-to-Urdu conversion). 1 to 500
    /// characters after trimming. Empty is `ERR_REQUIRED`, longer is `ERR_TEXT_TOO_LONG`, on
    /// `text`.
    pub text: String,
    /// The conversation of the panel, or null to start a new one.
    pub conversation_id: Option<String>,
}

/// The quick questions that need no internet and no model (PRD FR-7.80).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum QuickChip {
    /// آج کی بکری.
    TodaySales,
    /// آج کا کمیشن.
    TodayCommission,
    /// موجود روکڑ.
    CashInHand,
    /// گاہکوں کے ذمے.
    BuyersDues,
    /// کل اگراہی.
    TotalDues,
    /// ڈوبی رقم.
    DeadAmount,
    /// بیوپاریوں کو ادائیگی باقی.
    SellersPayable,
    /// پیشگی باقی.
    AdvancesOpen,
    /// باقی مال.
    StockLeft,
    /// کسی پارٹی کا کھاتہ: needs `party_id`.
    PartyLedger,
}

/// A quick question.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, TS)]
pub struct AssistantQuickInput {
    /// Which chip.
    pub chip: QuickChip,
    /// The party for `party_ledger`, chosen with the account picker. Null for the other chips.
    /// A missing party for `party_ledger` is `ERR_REQUIRED` on `party_id`.
    #[ts(type = "number | null")]
    pub party_id: Option<i64>,
    /// The conversation of the panel, or null to start a new one. An addition to the plan, so a
    /// quick answer is part of the conversation and "aur pichle mahine?" can follow it
    /// (PRD FR-7.78).
    pub conversation_id: Option<String>,
}

/// How a paused question goes on.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PickChoice {
    /// The Owner chose one of the `options` ("کون سا؟", PRD FR-7.77).
    Match {
        /// The `key` of the option, for example `a20`.
        key: String,
    },
    /// The partner code was given (`partners_code_unlock` worked): run the paused tools and go
    /// on (PRD FR-7.82). If the section is still locked: `ERR_PARTNER_LOCKED`.
    PartnerCode,
}

/// A continuation of a question that is waiting.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, TS)]
pub struct AssistantPickInput {
    /// The `question_id` of the reply that is waiting (outcome `which_one`, `not_found` or
    /// `locked`). `ERR_NOT_FOUND` on `question_id` if there is no such question;
    /// `ERR_ASSISTANT_NOT_WAITING` if it is not waiting for this choice.
    #[ts(type = "number")]
    pub question_id: i64,
    /// The choice.
    pub choice: PickChoice,
}

/// Reading an old answer again.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, TS)]
pub struct AssistantRerunInput {
    /// The row of the log. `ERR_NOT_FOUND` on `question_id` if there is none.
    #[ts(type = "number")]
    pub question_id: i64,
}

/// Starting a new conversation (PRD FR-7.78).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, TS)]
pub struct AssistantNewConversationInput {
    /// The conversation the panel leaves. Its memory is dropped at once. Null, or an id the app
    /// does not know, drops nothing; the new id is given either way.
    pub conversation_id: Option<String>,
}

/// What `assistant_new_conversation` gives: the panel forgets the old conversation (PRD FR-7.78).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct ConversationStarted {
    /// The new conversation.
    pub conversation_id: String,
}
