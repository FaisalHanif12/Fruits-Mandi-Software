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

use super::edit::EditState;
use super::hear::EditRequest;
use super::keys::{self, FieldSpec};
use super::{
    DraftAction, DraftCard, DraftChoice, DraftField, DraftMode, DraftQuestion, FieldSource,
};
use crate::answer::AnswerOption;

/// How long an untouched draft lives (plan 113 state S14).
pub const DRAFT_LIFETIME: Duration = Duration::from_secs(30 * 60);

/// The boxes that keep their text when a shared card changes its action (PRD FR-7.67): the خرچہ
/// types share the date, the amount and the narration; the new-account kinds share the names.
const SHARED_KEYS: [&str; 6] = ["date", "amount", "narration", "name_ur", "name_en", "note"];

/// The key of the question "new or change?" (no box of the card) and its two buttons.
pub(super) const EITHER_KEY: &str = "mode";
/// The box that asks what happened to the goods of a trip when the words do not say (RU-T21).
pub(super) const TRIP_TYPE_KEY: &str = "type";
/// The choice of that box that keeps the card as it is: the goods were bought.
pub(super) const TRIP_PURCHASE: &str = "trip_purchase";
pub(super) const EITHER_NEW: &str = "new";
pub(super) const EITHER_EDIT: &str = "edit";

/// The default word of a `date` box.
const TODAY: &str = "today";

/// True for the English box of a name whose Urdu box is also empty: one question asks for both.
fn second_spelling(key: &str, missing: &[String]) -> bool {
    let first = match key {
        "name_en" => "name_ur",
        "text_en" => "text_ur",
        _ => return false,
    };
    missing.iter().any(|k| k == first)
}
/// The default word of the code box of a new account.
const NEXT_FREE_CODE: &str = "next_free_code";

/// "bijli ka kharcha 1200 kar do" with a saved bijli expense: the request that finds it and the
/// Owner's own words, kept while the card asks which of the two he means (plan 114 E6).
#[derive(Debug, Clone)]
pub struct TwoWay {
    /// The change it would be.
    pub request: EditRequest,
    /// His message.
    pub text: String,
}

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
    /// Boxes the books make compulsory now (an item sold by weight, a garden with goods): the
    /// condition `books` of `keys`.
    pub needs: Vec<String>,
    /// The records offered for the box the card asks about now: the key of the box and the buttons
    /// ("کون سا؟", rule W8).
    pub offered: Option<(String, Vec<AnswerOption>)>,
    /// For a new-account card opened because a voucher named someone with no account: the voucher
    /// that comes back once the account is saved.
    pub then: Option<DraftAction>,
    /// A loan to a new man he asked to add, with the name as he gave it: the card of the new person
    /// opens first and the loan waits for it, even when the name is in the books already.
    pub creates_person: Option<String>,
    /// His words give a new account's amount both sides, so the side is asked, never derived.
    pub sides_disagree: bool,
    /// The sources the Owner said for partners (`s4`, `pocket`), kept until the garden or trip is
    /// chosen, so its partners' rows take them.
    pub sources: Vec<(String, &'static str)>,
    /// A name the Owner typed for a box that is in no record: the box and his words (plan 114 S9).
    /// The card asks "not found" with the close names as buttons.
    pub not_found: Option<(String, String)>,
    /// A name that matched more than 5 records: the box and his words (S8). The card asks for a
    /// little more of the name, typed.
    pub narrow: Option<(String, String)>,
    /// A name that matched 2 to 5 accounts: the box and his words, told back in "which one?".
    pub which: Option<(String, String)>,
    /// A name that is only on the other side of the books (a وصولی from a seller, an ادائیگی to a
    /// buyer): the box and his words. Nothing is drafted on it (plan 114 R3, R4).
    pub wrong_side: Option<(String, String)>,
    /// The Owner's words for the party of a voucher, kept so an entry whose type is asked can say
    /// them again when the type he picks does not take that side.
    pub party_words: Option<String>,
    /// His own words named the kind of the entry ("peshgi", "wasooli", "adaigi"). Only then is the
    /// party looked for among the people the kind accepts; a kind from a loose word ("jama", "add")
    /// never drops anyone: with two matches the card asks which one.
    pub kind_named: bool,
    /// The numbers of the message when it holds two or more and none is said to be the amount
    /// (S5): the card asks which one is the amount.
    pub amounts: Vec<String>,
    /// The numbers of his message that are on no box because the model lost them twice: the digits
    /// of each, the part of his message that holds it, and how many boxes held those digits when
    /// the note was made (another number of the same value may stand in a box already). The card
    /// shows the note until more boxes hold the digits (plan 114 point 25).
    pub left_out: Vec<(String, String, usize)>,
    /// The numbers of his message that are on no box while a box of the card asks a number: the
    /// same entries as `left_out`. They stay asleep while the card asks, because he may type the
    /// number in that box. Once no box asks a number any more, they are the note of the card
    /// unless a box holds the digits (plan 114 point 25, G1 final check).
    pub excused: Vec<(String, String, usize)>,
    /// The amount the Owner said is right after the card asked (plan 114 17.6). Another amount is
    /// asked about again.
    pub amount_checked: Option<String>,
    /// The types a card that asks the type offers: those that fit who the name is (plan 114 18.1).
    pub types: &'static [&'static str],
    /// The entry a partner's button makes when a name is both an account and a partner
    /// (plan 114 18.4).
    pub partner_action: Option<DraftAction>,
    /// A new entry or a change of a saved one: the card asks "new or change?" and is not ready
    /// until he says.
    pub either: Option<Box<TwoWay>>,
    /// The cards the other types of a trip's goods would make, when the words give no type
    /// ("30 peti aam safar wale", RU-T21): this card is the first type (`trip_purchase`). The card
    /// asks the type, and the one he picks takes the place of this one with its boxes kept.
    pub alternates: Vec<(&'static str, CardState)>,
    /// Only on an edit card: the saved entry, or the entries he is asked to choose between.
    pub edit: Option<Box<EditState>>,
    /// When the Owner last touched the card.
    pub touched: Instant,
    /// When it was opened: the oldest card of a conversation is the one on screen.
    pub opened: Instant,
}

/// A voucher that named someone with no account (PRD FR-7.94): what the Owner already said is kept
/// in the conversation's memory, with no draft row and nothing in the database (a draft stores no
/// amount, rule W13), until the new account is saved and the voucher card comes back.
#[derive(Debug, Clone)]
pub struct PendingVoucher {
    /// The voucher the Owner asked for.
    pub action: DraftAction,
    /// The box of the voucher that holds the missing record (`party`, `person`, `khata`, `agent`).
    pub party_key: String,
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
                old: None,
            }
        })
        .collect()
}

impl CardState {
    /// True when a name of the other side may become a پیشگی: money to a buyer, or money from a
    /// seller who is also a partner, beside the partner's own button (BK-W04). A plain seller's
    /// وصولی offers only close buyers (R3). Never for a change of a saved entry.
    fn offers_advance(&self) -> bool {
        self.edit.is_none()
            && match self.action {
                DraftAction::Payment => true,
                DraftAction::Receipt => self.partner_action.is_some(),
                _ => false,
            }
    }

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
            needs: Vec::new(),
            offered: None,
            then: None,
            creates_person: None,
            sides_disagree: false,
            sources: Vec::new(),
            not_found: None,
            narrow: None,
            which: None,
            wrong_side: None,
            party_words: None,
            kind_named: false,
            amounts: Vec::new(),
            left_out: Vec::new(),
            excused: Vec::new(),
            amount_checked: None,
            types: super::decide::ANY_TYPES,
            partner_action: None,
            either: None,
            alternates: Vec::new(),
            edit: None,
            touched: Instant::now(),
            opened: Instant::now(),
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
        // "No opening balance", the app's or his, gives way to an amount he gives later: the card
        // asks the side again and the amount is never dropped.
        if key == "opening_amount"
            && !text.trim().is_empty()
            && let Some(side) = self.fields.iter_mut().find(|f| f.key == "opening_side")
            && side.text == "none"
        {
            side.text.clear();
        }
        let found = match self.fields.iter_mut().find(|f| f.key == key) {
            Some(field) => {
                field.text = text.to_owned();
                field.source = source;
                true
            }
            None => false,
        };
        if found && matches!(key, "kind" | "opening_amount" | "opening_side") {
            self.side_from_role();
        }
        found
    }

    /// The side of a new account's amount follows its role: بنام for a گاہک, جمع for a بیوپاری (PRD
    /// FR-7.98). It is never asked then, and it moves with the role. A side from his own words or
    /// taps stays. For any other kind of account the side is asked.
    fn side_from_role(&mut self) {
        if self.action != DraftAction::Account || self.mode != DraftMode::New || self.sides_disagree
        {
            return;
        }
        let amount = !self.text("opening_amount").trim().is_empty();
        let side = match self.text("kind") {
            "buyer" if amount => "dr",
            "seller" if amount => "cr",
            _ => "",
        };
        let asked = self.needs.iter().any(|key| key == "opening_side");
        if let Some(field) = self.fields.iter_mut().find(|f| f.key == "opening_side")
            && (field.text.is_empty() || field.source == FieldSource::AppDefault)
        {
            let text = if amount {
                side
            } else if matches!(field.text.as_str(), "dr" | "cr") {
                // With the amount taken out again, a side the role gave goes back to "none".
                if asked { "" } else { "none" }
            } else {
                // With no amount, "none" or an empty box stays as it is.
                return;
            };
            field.text = text.to_owned();
            field.source = FieldSource::AppDefault;
        }
    }

    /// The spec of a box.
    #[must_use]
    pub fn spec(&self, key: &str) -> Option<&'static FieldSpec> {
        keys::fields_of(self.action).iter().find(|s| s.key == key)
    }

    /// True when a box is compulsory now: a plain compulsory box, or one whose condition holds (see
    /// `keys` for the two forms of a condition).
    #[must_use]
    pub fn required_now(&self, spec: &FieldSpec) -> bool {
        // With an amount and no role yet, only the role is asked: the side follows it.
        if spec.key == "opening_side"
            && self.action == DraftAction::Account
            && self.text("kind").is_empty()
            && !self.text("opening_amount").trim().is_empty()
        {
            return false;
        }
        if self.needs.iter().any(|key| key == spec.key) {
            return true;
        }
        match spec.required_when {
            None => spec.required,
            Some(condition) => self.condition_holds(spec.key, condition),
        }
    }

    /// `line filled`: a box of the same جنرل line has text. `key is a or b`: the box `key` holds
    /// one of the words.
    fn condition_holds(&self, key: &str, condition: &str) -> bool {
        if condition == "line filled" {
            let Some((line, _)) = key.split_once('_') else {
                return false;
            };
            return self.fields.iter().any(|f| {
                f.key.split_once('_').map(|(l, _)| l) == Some(line) && !f.text.trim().is_empty()
            });
        }
        let mut parts = condition.splitn(3, ' ');
        match (parts.next(), parts.next(), parts.next()) {
            (Some(other), Some("is"), Some(words)) => {
                let value = self.text(other);
                words.split(" or ").any(|w| w == value)
            }
            _ => false,
        }
    }

    /// The keys of the compulsory boxes that are still empty, in the order of the screen. A box
    /// with a condition counts only while the condition holds: the opening amount of a new account
    /// once a side is chosen, the salary head of a return by salary.
    #[must_use]
    pub fn missing(&self) -> Vec<String> {
        // "نیا خرچہ یا پچھلا بدلنا ہے؟" comes before any box: nothing is ready until he says.
        if self.either.is_some() {
            return vec![EITHER_KEY.to_owned()];
        }
        // "خریداری، بکری یا نقصان؟": nothing is ready until he says.
        if !self.alternates.is_empty() {
            return vec![TRIP_TYPE_KEY.to_owned()];
        }
        self.fields
            .iter()
            .filter(|f| {
                self.spec(&f.key)
                    .map_or(f.required, |spec| self.required_now(spec))
            })
            .filter(|f| f.text.trim().is_empty())
            .map(|f| f.key.clone())
            .collect()
    }

    /// The card as the panel draws it. `warnings` are those of the books checks, `partners` the
    /// buttons of a partner question (one for each active partner).
    #[must_use]
    pub fn to_card(
        &self,
        warnings: Vec<FieldError>,
        partners: &[AnswerOption],
        khatas: &[AnswerOption],
    ) -> DraftCard {
        // "کون سا؟": no entry is chosen yet, so the only question is which.
        let offered = self
            .edit
            .as_ref()
            .map(|e| e.choices.as_slice())
            .unwrap_or_default();
        let missing = if offered.is_empty() {
            self.missing()
        } else {
            vec!["entry".to_owned()]
        };
        let asked = |key: &String| {
            let choices = if offered.is_empty() {
                self.choices_for(key, partners, khatas)
            } else {
                offered
                    .iter()
                    .map(|entry| DraftChoice {
                        value: entry.key.clone(),
                        option: None,
                        entry: Some(entry.clone()),
                    })
                    .collect()
            };
            let (ask, typed) = self.ask_of(key, !offered.is_empty());
            DraftQuestion {
                key: key.clone(),
                choices,
                ask: ask.to_owned(),
                typed,
            }
        };
        // Every open box has its question, so the panel can show them together (plan 114 D8). A
        // name is one question for its two spellings: the app writes the other one (W4).
        let questions: Vec<DraftQuestion> = missing
            .iter()
            .filter(|key| !second_spelling(key, &missing))
            .map(asked)
            .collect();
        let question = questions.first().cloned();
        DraftCard {
            draft_id: self.draft_id.clone(),
            action: self.action,
            mode: self.mode,
            entity_id: self.entity_id,
            fields: self.fields_shown(),
            missing,
            question,
            questions,
            name: None,
            warnings: (!warnings.is_empty()).then_some(warnings),
            then: self.then,
            edit: self.edit.as_ref().map(|e| e.shown.clone()),
            queued: None,
        }
    }

    /// The short question about a box, as the id of a Fluent message, and the words the Owner typed
    /// when the question is about them (plan 114 C2). `entries` is true for "کون سا؟" about saved
    /// entries.
    fn ask_of(&self, key: &str, entries: bool) -> (&'static str, Option<String>) {
        let typed_for = |slot: &Option<(String, String)>| {
            slot.as_ref()
                .filter(|(typed_key, _)| typed_key == key)
                .map(|(_, words)| words.clone())
        };
        if entries {
            return ("assistant-ask-which", None);
        }
        if key == EITHER_KEY && self.either.is_some() {
            return ("assistant-ask-new-or-edit", None);
        }
        if let Some(words) = typed_for(&self.narrow) {
            return ("assistant-ask-narrow", Some(words));
        }
        if let Some(words) = typed_for(&self.wrong_side) {
            return ("assistant-ask-wrong-side", Some(words));
        }
        if let Some(words) = typed_for(&self.not_found) {
            // A close name is a question of its own: "کیا آپ کا مطلب ... ہے؟", the closest first and
            // the others beside it (plan 114 S18, Umar 12-12-2026).
            let any_close = self
                .offered
                .as_ref()
                .is_some_and(|(k, options)| k == key && !options.is_empty());
            return if any_close {
                ("assistant-ask-meant", Some(words))
            } else if key == "head" {
                ("assistant-ask-not-found-head", Some(words))
            } else {
                ("assistant-ask-not-found", Some(words))
            };
        }
        if self.offered.as_ref().is_some_and(|(k, _)| k == key) {
            return ("assistant-ask-which", typed_for(&self.which));
        }
        // Every question names what it needs (plan 114 W4): there is no "one more thing".
        let ask = match key {
            "amount" if !self.amounts.is_empty() => "assistant-ask-which-amount",
            "kind" if self.spec(key).is_some_and(|s| s.input == "account_type") => {
                "assistant-ask-account-type"
            }
            "opening_amount" if self.text("opening_side") == "cr" => "assistant-ask-opening-cr",
            // The panel writes the card's amount into the opening side: "20,000: بنام یا جمع؟".
            _ => keys::ask_id_of(key).unwrap_or("assistant-ask-box"),
        };
        (ask, None)
    }

    /// The boxes as the card shows them: a box with a condition is compulsory only while it holds.
    fn fields_shown(&self) -> Vec<DraftField> {
        self.fields
            .iter()
            .map(|f| {
                let mut f = f.clone();
                if let Some(spec) = self.spec(&f.key) {
                    f.required = self.required_now(spec);
                }
                f
            })
            .collect()
    }

    /// True when a choice would throw away an opening amount the Owner gave: "no opening balance",
    /// or a type that has none (a الگ کھاتہ, a person of ادھار رقم). Neither is a button or an
    /// answer while the card holds one.
    pub(super) fn drops_the_opening(&self, key: &str, value: &str) -> bool {
        !self.text("opening_amount").trim().is_empty()
            && matches!(
                (key, value),
                ("opening_side", "none") | ("kind", "khata" | "money_lent_person")
            )
    }

    /// The buttons of the question about a box: the fixed words of a choice box, the records that
    /// matched a name ("کون سا؟"), or a button for each partner.
    fn choices_for(
        &self,
        key: &str,
        partners: &[AnswerOption],
        khatas: &[AnswerOption],
    ) -> Vec<DraftChoice> {
        if key == TRIP_TYPE_KEY && !self.alternates.is_empty() {
            return std::iter::once(TRIP_PURCHASE)
                .chain(self.alternates.iter().map(|(value, _)| *value))
                .map(|value| DraftChoice {
                    value: value.to_owned(),
                    option: None,
                    entry: None,
                })
                .collect();
        }
        if key == EITHER_KEY && self.either.is_some() {
            return [EITHER_NEW, EITHER_EDIT]
                .into_iter()
                .map(|value| DraftChoice {
                    value: value.to_owned(),
                    option: None,
                    entry: None,
                })
                .collect();
        }
        // A name of the other side: the close names of the right side, and for an ادائیگی the
        // پیشگی instead (cash lent to a buyer, PRD FR-15.11), plan 114 R3, R4.
        let wrong_side = self.wrong_side.as_ref().is_some_and(|(k, _)| k == key);
        if let Some((offered_key, options)) = &self.offered
            && offered_key == key
        {
            let mut buttons: Vec<DraftChoice> = options
                .iter()
                .map(|o| DraftChoice {
                    value: o.key.clone(),
                    option: Some(o.clone()),
                    entry: None,
                })
                .collect();
            if wrong_side && self.offers_advance() {
                buttons.push(DraftChoice {
                    value: "advance".to_owned(),
                    option: None,
                    entry: None,
                });
            }
            return buttons;
        }
        if wrong_side && self.offers_advance() {
            return vec![DraftChoice {
                value: "advance".to_owned(),
                option: None,
                entry: None,
            }];
        }
        // Two numbers and none said to be the amount: each number is a button (plan 114 S5).
        if key == "amount" && !self.amounts.is_empty() {
            return self
                .amounts
                .iter()
                .map(|number| DraftChoice {
                    value: number.clone(),
                    option: None,
                    entry: None,
                })
                .collect();
        }
        // A name that is in no record, and no close name to offer: no button of a list of all.
        if self.not_found.as_ref().is_some_and(|(k, _)| k == key) {
            return Vec::new();
        }
        match self.spec(key) {
            Some(spec) if !spec.choices.is_empty() => spec
                .choices
                .iter()
                // With an opening amount given, "no opening balance" and a type with none are no
                // buttons: they would drop it.
                .filter(|word| !self.drops_the_opening(key, word))
                .filter(|word| {
                    key != "type" || self.action != DraftAction::Entry || self.types.contains(word)
                })
                .map(|word| DraftChoice {
                    value: (*word).to_owned(),
                    option: None,
                    entry: None,
                })
                .collect(),
            Some(spec) if spec.kind == keys::FieldKind::Partner => partners
                .iter()
                .map(|o| DraftChoice {
                    value: o.key.clone(),
                    option: Some(o.clone()),
                    entry: None,
                })
                .collect(),
            // The payable khatas are four: each is a button (PRD FR-16.15). The open gardens, trips
            // and lines of goods of Phase C come in the same list.
            Some(spec)
                if matches!(
                    spec.kind,
                    keys::FieldKind::PayableKhata
                        | keys::FieldKind::Garden
                        | keys::FieldKind::Trip
                        | keys::FieldKind::GardenGoods
                        | keys::FieldKind::TripGoods
                ) =>
            {
                khatas
                    .iter()
                    .map(|o| DraftChoice {
                        value: o.key.clone(),
                        option: Some(o.clone()),
                        entry: None,
                    })
                    .collect()
            }
            _ => Vec::new(),
        }
    }

    /// Changes the action of a shared card (the `kind` box, PRD FR-7.67): the boxes of the new
    /// action replace the old, and only the shared ones (date, amount, narration) keep their
    /// text, as on the screen. The draft id stays.
    pub fn switch_action(&mut self, action: DraftAction, today: &str) {
        let mut fresh = blank_fields(action, today, None);
        for field in &mut fresh {
            // The card of an entry whose type is asked keeps its party too (plan 114 S11), in the
            // box the new type has for it. An ادائیگی that becomes a پیشگی keeps its reason (R4).
            let named =
                self.action == DraftAction::Entry && field.key == super::list::named_box(action);
            let from = if named { "party" } else { field.key.as_str() };
            if (SHARED_KEYS.contains(&field.key.as_str())
                || named
                || (self.action == DraftAction::Payment
                    && action == DraftAction::Advance
                    && field.key == "reason"))
                && let Some(old) = self.fields.iter().find(|f| f.key == from)
            {
                field.text.clone_from(&old.text);
                field.source = old.source;
            }
        }
        self.action = action;
        self.fields = fresh;
        self.offered = None;
        self.not_found = None;
        self.narrow = None;
        self.which = None;
        self.wrong_side = None;
        self.amounts.clear();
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
        let shown = card.to_card(Vec::new(), &[], &[]);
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
        assert!(card.to_card(Vec::new(), &[], &[]).question.is_none());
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
    fn a_box_with_a_condition_is_compulsory_only_while_it_holds() {
        // A person of ادھار رقم: the partner is asked only when the link is a partner.
        let mut card = CardState::new(
            "d-1",
            "c-1",
            DraftAction::MoneyLentPerson,
            "2026-10-10",
            None,
        );
        card.set("kind", "money_lent_person", FieldSource::Card);
        card.set("name_ur", "اسلم", FieldSource::Card);
        card.set("name_en", "Aslam", FieldSource::Card);
        card.set("person_type", "staff", FieldSource::Card);
        assert!(card.missing().is_empty());
        card.set("link", "partner", FieldSource::Card);
        assert_eq!(card.missing(), vec!["link_partner"]);
        // A return by salary asks for the salary head.
        let mut back = CardState::new(
            "d-2",
            "c-1",
            DraftAction::MoneyLentReturn,
            "2026-10-10",
            None,
        );
        back.set("person", "a5", FieldSource::Card);
        back.set("amount", "100", FieldSource::Card);
        assert_eq!(back.text("mode"), "cash");
        assert!(back.missing().is_empty());
        back.set("mode", "salary", FieldSource::Card);
        assert_eq!(back.missing(), vec!["salary_head"]);
        // A پھل from the shop asks for the lot, from another shop for the agent.
        let mut fruit = CardState::new("d-3", "c-1", DraftAction::Fruit, "2026-10-10", None);
        fruit.set("source", "shop", FieldSource::Card);
        assert!(fruit.missing().contains(&"lot".to_owned()));
        assert!(!fruit.missing().contains(&"agent".to_owned()));
        fruit.set("source", "other_shop", FieldSource::Card);
        assert!(fruit.missing().contains(&"agent".to_owned()));
        assert!(!fruit.missing().contains(&"lot".to_owned()));
    }

    #[test]
    fn the_lines_of_a_general_are_compulsory_once_a_box_of_the_line_is_filled() {
        let mut card = CardState::new("d-1", "c-1", DraftAction::General, "2026-10-10", None);
        // The first two lines are always compulsory: 3 boxes each.
        assert_eq!(card.missing().len(), 6);
        card.set("l10_narration", "x", FieldSource::Card);
        // A box of line 10 makes line 10 compulsory; line 1 is not mixed up with it.
        let missing = card.missing();
        assert!(missing.contains(&"l10_account".to_owned()), "{missing:?}");
        assert!(!missing.contains(&"l1_narration".to_owned()));
        assert!(!missing.contains(&"l3_account".to_owned()));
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
