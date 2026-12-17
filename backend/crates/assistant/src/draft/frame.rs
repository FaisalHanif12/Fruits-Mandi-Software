//! The frame the model fills for one entry (plan 114 Section 18.1 A, PRD FR-7.94): who, the amount
//! as one of the Owner's numbers, which way the money went, and only what he said besides. The model
//! does not pick the entry: `decide` does, from the books. `boxes` then puts each value in its box.
//!
//! A frame is never refused for its form. A value the app does not know is read as not said, and a
//! value the chosen entry has no box for is left out.

use mandi_services::domain::figures::{self, NumberUnit};
use serde_json::{Value, json};

use super::keys::fields_of;
use super::{DraftAction, decide, find, hear, list, phase_b};
use crate::limits::MAX_LIST_ROWS;
use crate::tools::Env;

/// Which way the money went, from the shop's side.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Direction {
    /// Money came from him to the shop ("akram ne diye", "akram se liye").
    Took,
    /// Money went from the shop to him ("akram ko diye").
    Gave,
    /// "us ke khate main add karo".
    Add,
    None,
}

/// What he called the entry, when he named it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Unnamed,
    Wasooli,
    Adaigi,
    Peshgi,
    Kharcha,
    Udhar,
    AlagKhata,
    Sarmaya,
    Bagh,
    Safar,
    Phal,
    Jornal,
    Account,
    UdharPerson,
    Item,
    Packing,
    City,
    Store,
    ExpenseHead,
    Adda,
    Marka,
    Narration,
    Staff,
    CommissionRule,
    AgentShop,
}

const KINDS: [(&str, Kind); 24] = [
    ("wasooli", Kind::Wasooli),
    ("adaigi", Kind::Adaigi),
    ("peshgi", Kind::Peshgi),
    ("kharcha", Kind::Kharcha),
    ("udhar", Kind::Udhar),
    ("alag_khata", Kind::AlagKhata),
    ("sarmaya", Kind::Sarmaya),
    ("bagh", Kind::Bagh),
    ("safar", Kind::Safar),
    ("phal", Kind::Phal),
    ("jornal", Kind::Jornal),
    ("account", Kind::Account),
    ("udhar_person", Kind::UdharPerson),
    ("item", Kind::Item),
    ("packing", Kind::Packing),
    ("city", Kind::City),
    ("store", Kind::Store),
    ("expense_head", Kind::ExpenseHead),
    ("adda", Kind::Adda),
    ("marka", Kind::Marka),
    ("narration", Kind::Narration),
    ("staff", Kind::Staff),
    ("commission_rule", Kind::CommissionRule),
    ("agent_shop", Kind::AgentShop),
];

/// The step of a garden or a trip.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Step {
    None,
    New,
    Qist,
    Cost,
    Sale,
    Arrival,
    Purchase,
    WriteOff,
    Close,
}

const STEPS: [(&str, Step); 8] = [
    ("new", Step::New),
    ("qist", Step::Qist),
    ("cost", Step::Cost),
    ("sale", Step::Sale),
    ("arrival", Step::Arrival),
    ("purchase", Step::Purchase),
    ("loss", Step::WriteOff),
    ("close", Step::Close),
];

/// The role of a new account, when he says it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Role {
    Buyer,
    Seller,
    Khata,
}

impl Role {
    fn word(self) -> &'static str {
        match self {
            Role::Buyer => "buyer",
            Role::Seller => "seller",
            Role::Khata => "khata",
        }
    }
}

/// One entry as the model heard it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Frame {
    /// The name as he typed it, or empty.
    pub who: String,
    /// `q.nN`, `pura`, or empty.
    pub amount: String,
    pub direction: Direction,
    pub kind: Kind,
    pub step: Step,
    pub role: Option<Role>,
    /// His words for the day, or empty.
    pub date: String,
    /// The saved entry or record this changes (`r1`, or a record's name), or empty.
    pub entry: String,
    /// What else he said, by the key of its box.
    pub words: Vec<(String, String)>,
    /// True when the kind is from the words he typed and not from the model.
    pub typed: bool,
}

impl Frame {
    /// A frame with nothing in it: no name, no kind, no amount, no way, no word. The model made it
    /// because the call was forced, and it holds nothing to make an entry of.
    pub(super) fn is_blank(&self) -> bool {
        self.who.is_empty()
            && self.amount.is_empty()
            && self.entry.is_empty()
            && self.kind == Kind::Unnamed
            && self.step == Step::None
            && self.direction == Direction::None
            && self.words.is_empty()
    }

    /// "bijli 1200 or kar aya 300 kharcha": one frame that holds two amounts is two entries of the
    /// same kind. The second takes the amount of the box, and the word before it names it.
    fn split_second_amount(self) -> Vec<Frame> {
        let second = self.words.iter().position(|(key, _)| key == "amount");
        let Some(at) = second.filter(|_| !self.amount.is_empty() && self.kind == Kind::Kharcha)
        else {
            return vec![self];
        };
        let mut first = self.clone();
        let mut next = self;
        // The words before the box of the second amount that are not the first's head name it.
        let reason = next
            .words
            .iter()
            .find(|(key, _)| key == "reason")
            .map(|(_, value)| value.clone());
        first
            .words
            .retain(|(key, _)| !matches!(key.as_str(), "amount" | "reason"));
        next.amount = next
            .words
            .get(at)
            .map(|(_, v)| v.clone())
            .unwrap_or_default();
        next.words = reason.into_iter().map(|r| ("head".to_owned(), r)).collect();
        vec![first, next]
    }

    fn read(row: &Value) -> Frame {
        let said = |key: &str| row[key].as_str().map(str::trim).unwrap_or_default();
        let words = row["words"]
            .as_array()
            .map(|words| {
                words
                    .iter()
                    .filter_map(|word| {
                        let key = word["key"].as_str()?.trim();
                        let value = word["value"].as_str()?.trim();
                        (!key.is_empty() && !value.is_empty())
                            .then(|| (key.to_owned(), value.to_owned()))
                    })
                    .collect()
            })
            .unwrap_or_default();
        Frame {
            who: said("who").to_owned(),
            amount: said("amount").to_owned(),
            direction: match said("direction") {
                "took" => Direction::Took,
                "gave" => Direction::Gave,
                "add" => Direction::Add,
                _ => Direction::None,
            },
            kind: KINDS
                .iter()
                .find(|(word, _)| *word == said("kind"))
                .map_or(Kind::Unnamed, |(_, kind)| *kind),
            step: STEPS
                .iter()
                .find(|(word, _)| *word == said("step"))
                .map_or(Step::None, |(_, step)| *step),
            role: match said("role") {
                "buyer" => Some(Role::Buyer),
                "seller" => Some(Role::Seller),
                "khata" => Some(Role::Khata),
                _ => None,
            },
            date: said("date").to_owned(),
            entry: said("entry").to_owned(),
            words,
            typed: false,
        }
    }
}

impl Frame {
    /// The frame held to his words (plan 114 Section 18.5). What the app can check in the message it
    /// checks, and the model's word is dropped when the message does not say it: a kind he did not
    /// say is not taken ("ke khate main" is no الگ کھاتہ, "ne ada kiye" is no payment we made, no
    /// سرمایہ without the word), the way the money went is read from his words when they say it, and
    /// a name keeps no title, no pointer word and no book word ("ehsan bhai", "jo mani", "khandan
    /// ka khata"). Then the books decide.
    fn held_to(mut self, question: &str, alone: bool) -> Frame {
        if !self.says_kind(self.kind, question) {
            self.kind = Kind::Unnamed;
        }
        // A word for the staff wins over another list the model named: "akram ko munshi rakh lo
        // naya amla" is a new member of the staff, never an item.
        if matches!(
            self.kind,
            Kind::Item
                | Kind::Packing
                | Kind::City
                | Kind::Store
                | Kind::ExpenseHead
                | Kind::Adda
                | Kind::Marka
                | Kind::Narration
                | Kind::CommissionRule
                | Kind::AgentShop
        ) && hear::says_staff(question)
        {
            self.kind = Kind::Staff;
        }
        // "akram ko munshi rakh lo": the model sent no kind and a word called "staff" (RU-N33).
        if self.kind == Kind::Unnamed
            && self.amount.is_empty()
            && self.words.iter().any(|(key, _)| key == "staff")
            && hear::says_staff(question)
        {
            self.kind = Kind::Staff;
        }
        let new_book = self.step == Step::New
            || matches!(
                self.kind,
                Kind::Account | Kind::AlagKhata | Kind::UdharPerson
            );
        // "naya market safar multan", "khandan ka alag khata banao": the model put the name of a new
        // trip, garden or book in a word of its own.
        if self.who.is_empty() && new_book {
            // A phrase of only "naya safar" is no name: it is dropped, and the market it stands
            // beside is the market.
            self.words.retain(|(key, value)| {
                !(matches!(key.as_str(), "trip" | "garden") && hear::is_only_venture_words(value))
            });
            let at = self.words.iter().position(|(key, _)| {
                matches!(
                    key.as_str(),
                    "trip" | "garden" | "market" | "name" | "name_ur" | "name_en"
                )
            });
            if let Some(at) = at {
                self.who = self.words.remove(at).1;
            }
        }
        // "naya item anar add krdo": the model put the name of a new list record in a word called
        // by its kind, or "name", and left `who` empty (RU-N30).
        // Two such words that give different names are no name: the card asks.
        if self.who.is_empty()
            && let Some(keys) = name_keys(self.kind)
            && let Some(name) = one_value(&self.words, keys)
        {
            self.words
                .retain(|(key, value)| !(keys.contains(&key.as_str()) && same_text(value, &name)));
            self.who = name;
        }
        // The name goes in its box by its script: the same name in a box of its own is no other.
        let same = self.who.to_lowercase();
        self.words.retain(|(key, value)| {
            !(matches!(key.as_str(), "name" | "name_ur" | "name_en")
                && !same.is_empty()
                && value.to_lowercase() == same)
        });
        self.who = hear::without_titles(&self.who);
        self.who = hear::without_pointers(&self.who);
        if new_book || self.kind == Kind::Unnamed {
            self.who = hear::without_khata_words(&self.who);
        }
        // "swat adda add karo": the word that says what it is, is no part of the name of an اڈا.
        if self.kind == Kind::Adda {
            self.who = hear::without_adda_words(&self.who);
        }
        if new_book {
            // "boon gahaq", "sharif kisan": the word that says what he is, is no part of the name.
            let (name, role) = if matches!(self.kind, Kind::Bagh | Kind::Safar) {
                let (name, role) = hear::without_buyer_seller_words(&self.who);
                (hear::without_last_wala(&name), role)
            } else {
                hear::without_role_words(&self.who)
            };
            self.who = name;
            if self.role.is_none() {
                self.role = match role {
                    Some("buyer") => Some(Role::Buyer),
                    Some("seller") => Some(Role::Seller),
                    _ => None,
                };
            }
        }
        // "gahak banao, nahi nahi seller banao": what he settled on is the role.
        match hear::role_after_take_back(question) {
            Some("buyer") => self.role = Some(Role::Buyer),
            Some("seller") => self.role = Some(Role::Seller),
            _ => {}
        }
        if self.step == Step::None && !matches!(self.kind, Kind::Bagh | Kind::Safar) {
            // "ans wale fasal ke": what follows "wale" is the reason, not a part of the name.
            let (name, rest) = hear::before_wala(&self.who);
            if !rest.is_empty() && !self.words.iter().any(|(key, _)| key == "reason") {
                self.words.push(("reason".to_owned(), rest));
            }
            self.who = name;
        }
        // "udhar wala naya banda Rafiq" is a person of ادھار رقم, and "sadam ko 2000 udhar" is money
        // lent, never a new person: the model called both the same.
        let new_person = hear::says_udhar_person(question) || hear::says_create(question);
        if self.kind == Kind::Account && hear::says_udhar_person(question) {
            self.kind = Kind::UdharPerson;
            self.role = None;
        } else if self.kind == Kind::UdharPerson && !new_person {
            self.kind = Kind::Udhar;
        }
        // A new الگ کھاتہ: "alag khata banao", whatever else the model called it.
        if hear::says_separate(question)
            && hear::says_create(question)
            && self.step == Step::None
            && self.direction == Direction::None
            && matches!(self.kind, Kind::AlagKhata | Kind::Account | Kind::Unnamed)
        {
            self.kind = Kind::AlagKhata;
            self.step = Step::New;
            self.role = Some(Role::Khata);
        } else if matches!(
            self.kind,
            Kind::Unnamed | Kind::Kharcha | Kind::Adaigi | Kind::Peshgi | Kind::Wasooli
        ) && hear::says_separate_book(question)
            && !self.who.is_empty()
            && (self.direction != Direction::None || !self.amount.is_empty())
        {
            // "ans ke alag khate se 5000 diye ghar ke kharche ke liye": the book he named wins over
            // a word of the reason.
            self.kind = Kind::AlagKhata;
        }
        // "beopari ko 20k diye": "beopari" says his side and is no name. The card asks the name
        // (RU-P32).
        if hear::is_only_side_word(&self.who) {
            if self.role.is_none() {
                self.role = match hear::side_word_of(&self.who) {
                    Some("buyer") => Some(Role::Buyer),
                    Some("seller") => Some(Role::Seller),
                    _ => None,
                };
            }
            self.who.clear();
        }
        // "bijli ka bill": a head of expense and no name is a shop expense, whatever else is missing.
        if self.kind == Kind::Unnamed
            && self.who.is_empty()
            && self.step == Step::None
            && self.entry.is_empty()
            && self.words.iter().any(|(key, _)| key == "head")
        {
            self.kind = Kind::Kharcha;
        }
        // Goods of a trip with no word that says they were bought or came in: the model guessed the
        // step. There is none, and the card asks the type (RU-T21).
        if self.kind == Kind::Safar
            && matches!(self.step, Step::Purchase | Step::Arrival)
            && self.direction == Direction::None
            && self.amount.is_empty()
            && !hear::says_goods_in(question)
            && !hear::says_freight(question)
        {
            self.step = Step::None;
        }
        // A step is a garden's or a trip's, whatever kind the model named with it.
        if self.step != Step::None && !matches!(self.kind, Kind::Bagh | Kind::Safar) {
            match (hear::says_garden(question), hear::says_trip(question)) {
                (true, false) => self.kind = Kind::Bagh,
                (false, true) => self.kind = Kind::Safar,
                _ => {}
            }
        } else if self.step == Step::None
            && self.kind == Kind::Unnamed
            && self.who.is_empty()
            && self.direction == Direction::None
            && self.amount.is_empty()
            && self.words.iter().any(|(key, _)| key == "qty")
            && hear::says_trip(question)
            && !hear::says_garden(question)
        {
            // "30 peti aam safar wale": goods of the trip with no word for what happened to them.
            // The card asks the type (bought, sold or lost), with the boxes kept (RU-T21).
            self.kind = Kind::Safar;
        } else if self.step == Step::None
            && self.kind == Kind::Unnamed
            && self.who.is_empty()
            && hear::says_expense(question)
        {
            // "safar ka kharcha": a cost of the trip, with the amount and the reason still to ask.
            match (hear::says_garden(question), hear::says_trip(question)) {
                (true, false) => {
                    self.kind = Kind::Bagh;
                    self.step = Step::Cost;
                }
                (false, true) => {
                    self.kind = Kind::Safar;
                    self.step = Step::Cost;
                }
                _ => {}
            }
        } else if self.step == Step::None
            && matches!(self.kind, Kind::Kharcha | Kind::Unnamed | Kind::Adaigi)
            && !self.who.is_empty()
        {
            // "pomp bagh ka kharcha 4500": a word of the place says whose cost it is.
            let kharcha = self.kind == Kind::Kharcha;
            match (hear::says_garden(question), hear::says_trip(question)) {
                (true, false) if kharcha => {
                    self.kind = Kind::Bagh;
                    self.step = Step::Cost;
                }
                (false, true) if kharcha => {
                    self.kind = Kind::Safar;
                    self.step = Step::Cost;
                }
                _ => {}
            }
        }
        // The way the money went, when his words say it ("usman ne 4000 liye" is money out): the
        // words win over the model, for one entry. A list says it line by line.
        if alone {
            match hear::money_way(question) {
                // Money that came in is no installment, no cost and no bill: those are paid out.
                Some(hear::MoneyWay::In) => {
                    let paid_out = self.kind == Kind::Kharcha
                        || (matches!(self.kind, Kind::Bagh | Kind::Safar)
                            && matches!(self.step, Step::Qist | Step::Cost | Step::Purchase));
                    if !paid_out {
                        self.direction = Direction::Took;
                    }
                }
                Some(hear::MoneyWay::Out) => self.direction = Direction::Gave,
                None => {}
            }
        }
        // "saeed ki tankhwah se 5000 kaat lo udhar wale": cut from his pay, money lent coming back.
        if self.direction == Direction::None
            && hear::says_cut(question)
            && hear::says_lent(question)
            && !hear::says_not_done(question)
            && !hear::tokens(question)
                .iter()
                .any(|t| t.key == hear::key("ko"))
        {
            self.direction = Direction::Took;
        }
        // Items, a quantity or a rate with no kind and no trip or garden: fruit a person took.
        if self.kind == Kind::Unnamed
            && self.step == Step::None
            && self.words.iter().any(|(key, _)| key == "item")
        {
            self.kind = Kind::Phal;
        }
        // "pump wala bagh band kar do" with no step in the call: his words close the garden (RU-G16).
        if alone
            && self.step == Step::None
            && self.direction == Direction::None
            && self.amount.is_empty()
            && hear::says_garden_close(question)
        {
            self.step = Step::Close;
            self.kind = Kind::Bagh;
        }
        // A whole sentence sent as the garden's name is no name (RU-G20).
        if matches!(self.kind, Kind::Bagh | Kind::Safar)
            && !matches!(self.step, Step::None | Step::New)
            && let Some(name) = hear::name_in_a_sentence(&self.who)
        {
            self.who = name;
        }
        if alone {
            self.hold_to_the_advance(question);
        }
        // He typed the kind and the model sent none, or one his words do not say: his word is the
        // kind. "karim ki peshgi 18000" is an advance, never a payment (PRD FR-17.13). Only for a
        // message of one new entry.
        if alone
            && self.kind == Kind::Unnamed
            && self.step == Step::None
            && self.entry.is_empty()
            && !hear::says_separate(question)
        {
            self.take_the_typed_kind(question);
        }
        self
    }

    /// True when his words say this kind, with the way the money went. A kind that moves no money
    /// needs no word.
    fn says_kind(&self, kind: Kind, question: &str) -> bool {
        match kind {
            Kind::AlagKhata => hear::says_separate(question),
            // "wasooliyan: arshad ko 2000" stays a payment he is asked about: it goes against its
            // header.
            Kind::Adaigi => {
                (hear::says_payment(question) && self.direction != Direction::Took)
                    || (self.direction == Direction::Gave && hear::says_receipt(question))
            }
            Kind::Wasooli => self.direction != Direction::Gave && hear::says_receipt(question),
            Kind::Peshgi => hear::says_advance(question),
            // "bijli bill 800": a bill and a head of expense are a خرچہ without the word. A head
            // does not outweigh another kind he typed.
            Kind::Kharcha => {
                hear::says_expense(question)
                    || hear::says_bill(question)
                    || (self.words.iter().any(|(key, _)| key == "head")
                        && money_kinds(question)
                            .iter()
                            .all(|k| matches!(k, Kind::Kharcha | Kind::Adaigi)))
            }
            Kind::Udhar => hear::says_lent(question),
            Kind::Sarmaya => hear::says_capital(question),
            // A garden or a trip with a step is what the step says.
            Kind::Bagh => self.step != Step::None || hear::says_garden(question),
            Kind::Safar => self.step != Step::None || hear::says_trip(question),
            _ => true,
        }
    }

    /// PRD FR-15.7: an advance is made only with پیشگی, so when he writes it and money goes out, it is
    /// a پیشگی ("salim ko peshgi wali adaigi 5000"), whatever kind the model gave. "peshgi aur
    /// adaigi" names two things and is asked. Money coming in stays with the rules of a return.
    fn hold_to_the_advance(&mut self, question: &str) {
        if self.step != Step::None
            || !self.entry.is_empty()
            || self.direction == Direction::Took
            || !matches!(self.kind, Kind::Unnamed | Kind::Adaigi | Kind::Peshgi)
            || !says_an_advance(question)
            || hear::says_receipt(question)
            || turns_it_down(question)
        {
            return;
        }
        if joins_two_entries(question) {
            self.kind = Kind::Unnamed;
            self.direction = Direction::None;
        } else if self.kind == Kind::Adaigi || names_a_payment(question) {
            self.kind = Kind::Peshgi;
            self.typed = true;
        }
    }

    /// The kind from the words he typed: one kind of money, or a garden or a trip. When his word
    /// goes against the way of the money, or two kinds clash, the type is asked.
    fn take_the_typed_kind(&mut self, question: &str) {
        let named = money_kinds(question);
        self.typed = true;
        let place = match (hear::says_garden(question), hear::says_trip(question)) {
            (true, false) => Some(Kind::Bagh),
            (false, true) => Some(Kind::Safar),
            _ => None,
        };
        match (named.as_slice(), place) {
            ([kind], None) if self.says_kind(*kind, question) => self.kind = *kind,
            // "akram ne 5000 adaigi ki": money that came in is left to who he is.
            ([Kind::Adaigi], None) if self.direction == Direction::Took => {}
            ([_], None) => self.direction = Direction::None,
            // "salim ko peshgi de do safar se pehle": with a name, his word is the kind.
            ([kind @ (Kind::Peshgi | Kind::Udhar)], Some(_)) if !self.who.is_empty() => {
                self.kind = *kind;
            }
            ([Kind::Kharcha], Some(place)) if !self.who.is_empty() => {
                self.kind = place;
                self.step = Step::Cost;
            }
            // With a name, the name may be a party: a bare "bagh" does not pick the garden.
            ([], Some(place)) if self.who.is_empty() => self.kind = place,
            // Two words that say one thing ("peshgi wali adaigi", "udhar wasool") are left to the
            // rules of who he is and which way the money went.
            (
                []
                | [Kind::Wasooli, Kind::Peshgi | Kind::Udhar | Kind::Sarmaya]
                | [
                    Kind::Adaigi,
                    Kind::Peshgi | Kind::Kharcha | Kind::Udhar | Kind::Sarmaya,
                ],
                _,
            ) => {}
            (_, None) => self.direction = Direction::None,
            _ => {}
        }
    }
}

/// True when he names a payment as a kind ("adaigi", "payment"). "ada kiye", "pay kar do" are only
/// verbs: "akram ne 5000 ada kiye" is money that came in.
fn names_a_payment(question: &str) -> bool {
    let without_verbs: Vec<&str> = question
        .split_whitespace()
        .filter(|word| {
            let word = word.trim_matches(|c: char| !c.is_alphanumeric());
            !["ada", "pay", "paid", "\u{627}\u{62f}\u{627}"]
                .iter()
                .any(|verb| word.eq_ignore_ascii_case(verb))
        })
        .collect();
    hear::says_payment(&without_verbs.join(" "))
}

/// The words of a message, without the marks around them.
fn bare_words(question: &str) -> Vec<&str> {
    question
        .split_whitespace()
        .map(|word| word.trim_matches(|c: char| !c.is_alphanumeric()))
        .collect()
}

/// True when he says پیشگی and does not deny it: "peshgi nahi, adaigi" says none.
fn says_an_advance(question: &str) -> bool {
    let words = bare_words(question);
    words.iter().enumerate().any(|(at, word)| {
        hear::says_advance(word)
            && !words
                .get(at.saturating_add(1))
                .is_some_and(|next| is_a_no(next))
    })
}

fn is_a_no(word: &str) -> bool {
    [
        "nahi",
        "nahin",
        "nhi",
        "na",
        "mat",
        "\u{646}\u{6c1}\u{6cc}\u{6ba}",
        "\u{646}\u{6c1}",
        "\u{645}\u{62a}",
    ]
    .iter()
    .any(|no| word.eq_ignore_ascii_case(no))
}

/// True when his پیشگی is not what this entry is: turned down ("peshgi wali nahi"), put aside
/// ("peshgi ki jagah") or cut off first ("peshgi kaat kar baqi adaigi"). The model's kind stays.
fn turns_it_down(question: &str) -> bool {
    hear::says_cut(question)
        || bare_words(question).iter().any(|word| {
            is_a_no(word)
                || ["jagah", "bajaye", "bajaey"]
                    .iter()
                    .any(|instead| word.eq_ignore_ascii_case(instead))
        })
}

/// "peshgi aur adaigi likh do": two entries named together, not one kind.
fn joins_two_entries(question: &str) -> bool {
    let words = bare_words(question);
    let advance = words.iter().position(|word| hear::says_advance(word));
    let payment = words.iter().position(|word| names_a_payment(word));
    let (Some(advance), Some(payment)) = (advance, payment) else {
        return false;
    };
    words
        .get(advance.min(payment)..advance.max(payment))
        .is_some_and(|between| {
            between
                .iter()
                .any(|word| matches!(*word, "aur" | "or" | "\u{627}\u{648}\u{631}"))
        })
}

/// The kinds of money his words name, each once, in this order. A word of a return ("wapas") names
/// no kind.
fn money_kinds(question: &str) -> Vec<Kind> {
    [
        (Kind::Wasooli, hear::says_receipt(question)),
        (Kind::Adaigi, names_a_payment(question)),
        (Kind::Peshgi, says_an_advance(question)),
        (Kind::Kharcha, hear::says_expense(question)),
        (Kind::Udhar, hear::says_lent(question)),
        (Kind::Sarmaya, hear::says_capital(question)),
    ]
    .into_iter()
    .filter_map(|(kind, said)| said.then_some(kind))
    .collect()
}

/// The frames of a call, or `None` when it holds no entry or more than a message may.
pub(super) fn frames_of(args: &Value, question: &str) -> Option<Vec<Frame>> {
    let rows = args["entries"].as_array()?;
    if rows.is_empty() || rows.len() > MAX_LIST_ROWS {
        return None;
    }
    let alone = rows.len() == 1;
    let mut frames: Vec<Frame> = rows
        .iter()
        .flat_map(|row| {
            Frame::read(row)
                .held_to(question, alone)
                .split_second_amount()
        })
        .collect();
    drop_borrowed_amounts(&mut frames);
    // A frame with nothing in it beside others holds nothing: what he said is in the others.
    if frames.iter().any(|frame| !frame.is_blank()) {
        frames.retain(|frame| !frame.is_blank());
    }
    // "mani ka bakaya batao aur 5000 wasooli likh do": the read part made a frame of the same name
    // and kind with no amount. It holds no number; the frame with the amount is the entry.
    let with_amount: Vec<(String, Kind, Direction)> = frames
        .iter()
        .filter(|f| !f.amount.is_empty() && !f.who.is_empty())
        .map(|f| (f.who.to_lowercase(), f.kind, f.direction))
        .collect();
    frames.retain(|f| {
        f.words.iter().any(|(key, _)| key != "date")
            || !f.amount.is_empty()
            || f.who.is_empty()
            || f.step != Step::None
            || !f.entry.is_empty()
            || !with_amount.contains(&(f.who.to_lowercase(), f.kind, f.direction))
    });
    fold_trip_freight(&mut frames, question);
    drop_second_use_of_a_number(&mut frames, question);
    drop_repeated_venture_rows(&mut frames);
    drop_nameless_twins(&mut frames);
    // "3000 nahi 4000": the number he took back is no amount, the next one is (G4).
    let back = hear::taken_back(question);
    for frame in &mut frames {
        let named = frame
            .amount
            .strip_prefix("q.n")
            .and_then(|d| d.parse::<usize>().ok());
        if let Some(mut place) = named {
            while place > 0 && back.contains(&place.saturating_sub(1)) {
                place = place.saturating_add(1);
            }
            frame.amount = format!("q.n{place}");
        }
    }
    // One mention heard twice: the model made more frames than the message has amounts. The same
    // frame again goes, and so does a new person of ادھار رقم with the name and amount of an entry
    // that gives him money ("saeed ko udhar 2000": the model made both).
    let amounts = figures::question_numbers(&hear::money_words(question))
        .into_iter()
        .filter(|n| matches!(n.unit, NumberUnit::Plain | NumberUnit::Amount))
        .count()
        .saturating_sub(back.len());
    let mut at = 0;
    while at < frames.len() && frames.len() > amounts {
        let Some(mine) = frames.get(at) else {
            break;
        };
        let twin = !mine.who.is_empty()
            && frames.iter().enumerate().any(|(other, frame)| {
                other != at
                    && frame.who == mine.who
                    && frame.amount == mine.amount
                    && ((other < at && frame == mine)
                        || (mine.kind == Kind::UdharPerson && frame.kind == Kind::Udhar))
            });
        if twin {
            frames.remove(at);
        } else {
            at = at.saturating_add(1);
        }
    }
    Some(frames)
}

/// The words under which the model may send the name of a new list record of a kind, `None` for a
/// kind that is no list record.
fn name_keys(kind: Kind) -> Option<&'static [&'static str]> {
    Some(match kind {
        Kind::Item => &["item", "name"],
        Kind::Packing => &["packing", "name"],
        Kind::City => &["city", "name"],
        Kind::Store => &["store", "name"],
        Kind::ExpenseHead => &["head", "expense_head", "name"],
        Kind::Adda => &["adda", "name"],
        Kind::Marka => &["marka", "name"],
        Kind::Narration => &["narration", "name"],
        Kind::Staff => &["staff", "name"],
        Kind::AgentShop => &["agent_shop", "shop", "name"],
        _ => return None,
    })
}

/// True when two words are the same, whatever the case of the letters.
fn same_text(one: &str, other: &str) -> bool {
    one.to_lowercase() == other.to_lowercase()
}

/// The value of the words under these keys, when they all give the same one.
fn one_value(words: &[(String, String)], keys: &[&str]) -> Option<String> {
    let mut values = words
        .iter()
        .filter(|(key, _)| keys.contains(&key.as_str()))
        .map(|(_, value)| value);
    let first = values.next()?;
    values
        .all(|value| same_text(value, first))
        .then(|| first.clone())
}

/// One number has one use (plan 114 M15): a bare row (no name, no word, no other kind) that holds a
/// mention another row holds, in its amount or a word, is dropped. The same amount said for two
/// names is two mentions and stays two cards.
fn drop_nameless_twins(frames: &mut Vec<Frame>) {
    let adds_nothing = |bare: &Frame, other: &Frame| {
        bare.who.is_empty()
            && (bare.amount == other.amount
                || other.words.iter().any(|(_, value)| *value == bare.amount))
            && bare.words.is_empty()
            && bare.date.is_empty()
            && bare.entry.is_empty()
            && (bare.kind == Kind::Unnamed || bare.kind == other.kind)
            && (bare.direction == Direction::None || bare.direction == other.direction)
            && (bare.step == Step::None || bare.step == other.step)
    };
    let mut at = 0;
    while at < frames.len() {
        let twin = frames.get(at).is_some_and(|bare| {
            bare.amount.starts_with("q.n")
                && frames
                    .iter()
                    .enumerate()
                    .any(|(there, other)| there != at && adds_nothing(bare, other))
        });
        if twin {
            frames.remove(at);
        } else {
            at = at.saturating_add(1);
        }
    }
}

/// A word "amount" that names another entry's amount says nothing of this one (BK-G04).
fn drop_borrowed_amounts(frames: &mut [Frame]) {
    let amounts: Vec<String> = frames.iter().map(|f| f.amount.clone()).collect();
    for (at, frame) in frames.iter_mut().enumerate() {
        let own = frame.amount.clone();
        frame.words.retain(|(key, value)| {
            key != "amount"
                || own.is_empty()
                || *value == own
                || !amounts
                    .iter()
                    .enumerate()
                    .any(|(other, amount)| other != at && amount == value)
        });
    }
}

/// "safar pe 20 peti seb liye 1500 rate kiraya 2000": the model made a second entry for the freight,
/// a cost of the trip with the reason "kiraya". The purchase has a freight box: the amount goes
/// there, and no second entry is made (T11).
fn fold_trip_freight(frames: &mut Vec<Frame>, question: &str) {
    let is_venture = |f: &Frame| matches!(f.kind, Kind::Safar | Kind::Bagh);
    let cost = |f: &Frame| is_venture(f) && f.step == Step::Cost && !f.amount.is_empty();
    let buys = |f: &Frame| is_venture(f) && matches!(f.step, Step::Purchase | Step::Arrival);
    let Some(buy) = frames.iter().position(buys) else {
        return;
    };
    let held = frames.get(buy).and_then(|f| {
        f.words
            .iter()
            .find(|(key, _)| key == "kiraya" || key == "freight")
            .map(|(_, value)| value.clone())
    });
    // The mention of the freight his words name, when its number is said only once.
    let numbers = figures::question_numbers(question);
    let said = hear::freight_of(question, DraftAction::TripPurchase).and_then(|freight| {
        let mut places = numbers
            .iter()
            .enumerate()
            .filter(|(_, n)| n.number.to_string() == freight);
        let (at, _) = places.next()?;
        places
            .next()
            .is_none()
            .then(|| format!("q.n{}", at.saturating_add(1)))
    });
    // A cost that is the freight's own mention is no second entry, whatever it calls itself. With
    // no freight yet, a cost of two rows that says it is the freight is it too.
    let two = frames.len() == 2;
    let is_the_freight = |f: &Frame| {
        cost(f)
            && (held.as_ref() == Some(&f.amount)
                || said.as_ref() == Some(&f.amount)
                || hear::is_only_freight(question, &f.amount)
                || (two && held.is_none() && f.words.iter().any(|(_, v)| hear::says_freight(v))))
    };
    let Some(at) = frames.iter().position(is_the_freight) else {
        return;
    };
    let amount = frames.get(at).map(|f| f.amount.clone()).unwrap_or_default();
    if held.is_none()
        && let Some(buying) = frames.get_mut(buy)
    {
        buying.words.push(("kiraya".to_owned(), amount));
    }
    // One freight is one use: every row that is it goes, not only the first.
    frames.retain(|f| !is_the_freight(f));
}

/// One number, one use (plan 114 W9): in a trip or a garden, a row with no name is a second use of
/// a number when an earlier row of the message already uses its place ("q.n3"), or when it is the
/// place of the freight that the purchase of the message takes into its own box. "safar pe 30 peti
/// saib 900 rate kharide, kiraya 1500": the model sent the purchase and a bare row of 1500, and the
/// 1500 became the freight and also a second, queued entry. The same value said twice has two
/// places and stays two rows ("kiraya 1500, mazdoori 1500"). It fails closed (money review 8):
/// - the freight rule works only for a value said once in the message, because the freight is
///   found by its value;
/// - a row that gives its own reason, said in the message ("mazdoori" beside "kiraya"), is a second
///   cost with its own words, not a repeat, even at the same place ("kiraya aur mazdoori dono 800").
///   It is kept with its amount empty, so it asks: the one number is never filled into two entries;
/// - a row with a name or an entry word is never dropped.
fn drop_second_use_of_a_number(frames: &mut Vec<Frame>, question: &str) {
    let is_venture = |f: &Frame| matches!(f.kind, Kind::Safar | Kind::Bagh);
    // A row with only an amount in it: no name, no kind, no step, no word of its own.
    let is_bare = |f: &Frame| {
        f.kind == Kind::Unnamed
            && f.step == Step::None
            && f.who.is_empty()
            && f.entry.is_empty()
            && f.direction == Direction::None
            && f.words.iter().all(|(key, _)| key == "date")
    };
    let place_of = |f: &Frame| {
        f.amount
            .strip_prefix("q.n")
            .and_then(|d| d.parse::<usize>().ok())
    };
    if !frames.iter().any(is_venture) {
        return;
    }
    let numbers = figures::question_numbers(question);
    // The places (from 0) of the numbers that his words give to a freight, when the value is said once.
    // The places that the purchase itself uses as a quantity or a rate: the words of a freight may
    // reach them ("saib at 900, freight 1500"), but they are no freight.
    let own: Vec<usize> = frames
        .iter()
        .filter(|f| is_venture(f))
        .flat_map(|f| f.words.iter())
        .filter(|(key, _)| {
            matches!(
                key.as_str(),
                "qty" | "rate" | "weight" | "other_qty" | "price"
            )
        })
        .filter_map(|(_, value)| value.strip_prefix("q.n")?.parse::<usize>().ok())
        .map(|place| place.saturating_sub(1))
        .collect();
    let claimed: Vec<usize> = hear::freight_places(question)
        .into_iter()
        .filter(|place| !own.contains(place))
        .collect();
    // The part of his words (cut at commas) that each number is in.
    let mut part_of: Vec<usize> = Vec::new();
    for (at_part, tokens) in hear::parts_of(&hear::ascii_digits(question))
        .into_iter()
        .map(hear::tokens)
        .enumerate()
    {
        for token in &tokens {
            if hear::has_digit(&token.raw) {
                part_of.push(at_part);
            }
        }
    }
    // One freight phrase ("kiraya 2 trolley 1500") may claim two numbers, but only in one part. Two
    // parts that each claim a number ("wapsi ka kiraya 800, jaane ka kiraya 1500") are two freights:
    // which one the freight box takes is not clear, so no row is called a repeat of it.
    let one_phrase = part_of.len() == numbers.len()
        && claimed.iter().all(|place| {
            part_of.get(*place) == claimed.first().and_then(|first| part_of.get(*first))
        });
    let freight: Vec<usize> = claimed
        .iter()
        .copied()
        .filter(|place| {
            numbers
                .get(*place)
                .is_some_and(|n| numbers.iter().filter(|m| m.number == n.number).count() == 1)
        })
        .filter(|_| one_phrase)
        .collect();
    let said = question.to_lowercase();
    let mut at = 0;
    while at < frames.len() {
        let mut shared_with_a_reason = false;
        let repeats = frames.get(at).is_some_and(|row| {
            let Some(place) = place_of(row) else {
                return false;
            };
            if !(is_venture(row) || is_bare(row)) || !row.who.is_empty() || !row.entry.is_empty() {
                return false;
            }
            let here = format!("q.n{place}");
            let sharing: Vec<&Frame> = frames
                .iter()
                .take(at)
                .filter(|before| {
                    (is_venture(before) || is_bare(before))
                        && (before.amount == here
                            || before
                                .words
                                .iter()
                                .any(|(key, value)| key != "date" && *value == here))
                })
                .collect();
            // A reason of its own, said in the message and not given by the rows before it.
            let own_reason = row.words.iter().any(|(key, value)| {
                key != "date"
                    && !value.starts_with("q.n")
                    && value.chars().count() >= 3
                    && said.contains(&value.to_lowercase())
                    && !sharing
                        .iter()
                        .any(|before| before.words.iter().any(|(_, v)| v == value))
            });
            shared_with_a_reason = !sharing.is_empty() && own_reason;
            let used_before = !sharing.is_empty() && !own_reason;
            // The freight box of a purchase takes this number. A cost or a bare row of it is a second
            // use. Without a purchase there is no such box: the cost is the entry.
            let is_the_freight = matches!(row.step, Step::None | Step::Cost)
                && !own_reason
                && freight.contains(&place.saturating_sub(1))
                && frames.iter().enumerate().any(|(other, f)| {
                    other != at && is_venture(f) && matches!(f.step, Step::Purchase | Step::Arrival)
                });
            used_before || is_the_freight
        });
        if repeats {
            frames.remove(at);
        } else {
            if shared_with_a_reason && let Some(row) = frames.get_mut(at) {
                row.amount = String::new();
            }
            at = at.saturating_add(1);
        }
    }
}

/// One mention, one use: in a trip or a garden, a row that repeats an earlier row in everything (the
/// same step, the same place of the amount, the same words) is the same thing said twice by the
/// model, not a second entry. The amount is a place in his words ("q.n3"), so two rows with one
/// place are one mention; the same number said twice has two places and stays two rows.
fn drop_repeated_venture_rows(frames: &mut Vec<Frame>) {
    let mut at = 0;
    while at < frames.len() {
        let repeats = frames.get(at).is_some_and(|row| {
            matches!(row.kind, Kind::Safar | Kind::Bagh)
                && row.amount.starts_with("q.n")
                && frames.iter().take(at).any(|before| {
                    Frame {
                        typed: row.typed,
                        ..before.clone()
                    } == *row
                })
        });
        if repeats {
            frames.remove(at);
        } else {
            at = at.saturating_add(1);
        }
    }
}

/// The amount of a frame as a box takes it: the Owner's own number, never one the model made.
fn amount_of(env: &Env<'_>, said: &str) -> Option<String> {
    if said == "pura" || find::owners_number(env, said).is_some() {
        return Some(said.to_owned());
    }
    // A number typed out is taken only when it is one of the numbers of the message.
    let typed: i64 = said.replace(',', "").parse().ok()?;
    env.numbers
        .iter()
        .position(|n| n.number == typed && matches!(n.unit, NumberUnit::Plain | NumberUnit::Amount))
        .map(|at| format!("q.n{}", at.saturating_add(1)))
}

fn in_urdu(words: &str) -> bool {
    words
        .chars()
        .any(|c| ('\u{0600}'..='\u{06FF}').contains(&c))
}

/// The box the frame's amount fills. It is never a پھل rate: the number there may be the whole
/// value, so a rate comes only from his word "rate". With the word "limit" and no plain opening
/// word, it is the credit limit or nothing, never an opening balance. A saved record's opening
/// changes only when he speaks of it. A box he named with its own number keeps it. When the model
/// gave the limit its own number and the frame's amount is another place of the message, the amount
/// is no limit: "limit 50000, pehle ka baqaya 12000" is the limit and the opening balance (plan
/// 114 point 21). That holds for a new account only, with his word of an opening beside it, when no
/// other word of the row holds the amount's place, and when the limit points at the number beside
/// his word "limit" and the amount does not. A row that fails one of these keeps the old reading.
fn amount_box(env: &Env<'_>, frame: &Frame, has: &impl Fn(&str) -> bool) -> Option<&'static str> {
    let amount = amount_of(env, &frame.amount);
    let beside_limit = places_beside(env.question, hear::says_a_limit);
    let beside_opening = places_beside(env.question, decide::mentions_opening);
    let in_limit = |place: &str| place_of(place).is_some_and(|at| beside_limit.contains(&at));
    let in_opening = |place: &str| place_of(place).is_some_and(|at| beside_opening.contains(&at));
    let limit_has_its_own_number = frame.entry.is_empty()
        && decide::mentions_opening(env.question)
        && amount.as_deref().is_some_and(|place| {
            !in_limit(place)
                && in_opening(place)
                && frame.words.iter().all(|(k, value)| {
                    // The limit and the opening's own words may hold the place: they are the boxes.
                    k == "credit_limit"
                        || k.contains("opening")
                        || amount_of(env, value).as_deref() != Some(place)
                })
        })
        && frame.words.iter().any(|(k, value)| {
            k == "credit_limit"
                && amount_of(env, value)
                    .is_some_and(|place| Some(&place) != amount.as_ref() && in_limit(&place))
        });
    let limit = has("credit_limit")
        && hear::says_a_limit(env.question)
        && !hear::says_an_opening(env.question)
        && !limit_has_its_own_number;
    let key = if limit {
        "credit_limit"
    } else {
        ["amount", "opening_amount", "rent", "value"]
            .into_iter()
            .find(|key| has(key))?
    };
    if key == "opening_amount" && !frame.entry.is_empty() && !decide::mentions_opening(env.question)
    {
        return None;
    }
    // The model swapped the two places of a new account ("limit 50000, pehle ka baqaya 12000" with
    // the limit at the 12000): the amount is the number beside his word "limit", so the limit's own
    // word does not keep the box. The other number is then told to the model, never saved as the
    // limit (money review, W1).
    let swapped = key == "credit_limit"
        && frame.entry.is_empty()
        && beside_limit.len() == 1
        && amount.as_deref().is_some_and(in_limit)
        && frame.words.iter().any(|(k, value)| {
            k == "credit_limit"
                && amount_of(env, value)
                    .is_some_and(|place| Some(&place) != amount.as_ref() && !in_limit(&place))
        });
    let numbered = !swapped
        && frame
            .words
            .iter()
            .any(|(k, value)| k == key && find::owners_number(env, value).is_some());
    (!numbered).then_some(key)
}

/// The place (from 0) of a number written `q.n3`.
fn place_of(text: &str) -> Option<usize> {
    text.strip_prefix("q.n")?
        .parse::<usize>()
        .ok()?
        .checked_sub(1)
}

/// The places (from 0) of the numbers of the part of his message (between commas and the words
/// "aur" and "or") that holds a word he says: of a limit, of an opening.
fn places_beside(question: &str, says: impl Fn(&str) -> bool) -> Vec<usize> {
    let mut places = Vec::new();
    let mut seen = 0usize;
    for part in hear::parts_of(question) {
        let mut pieces = vec![part];
        for joiner in [" aur ", " or ", " اور "] {
            pieces = pieces.into_iter().flat_map(|p| p.split(joiner)).collect();
        }
        for piece in pieces {
            let count = figures::question_numbers(piece).len();
            if says(piece) {
                places.extend(seen..seen.saturating_add(count));
            }
            seen = seen.saturating_add(count);
        }
    }
    places
}

/// The boxes of the chosen entry that the frame fills, as key and value. Nothing he said is dropped
/// when the entry has a box for it, and a box he spoke of by its own name wins over the one name.
pub(super) fn boxes(env: &Env<'_>, frame: &Frame, action: DraftAction) -> Vec<(String, String)> {
    let specs = fields_of(action);
    let has = |key: &str| specs.iter().any(|spec| spec.key == key);
    let said = |key: &str| frame.words.iter().any(|(k, _)| k == key);
    let mut out: Vec<(String, String)> = Vec::new();
    let mut put = |key: &str, value: &str| {
        if has(key) && !value.is_empty() && !out.iter().any(|(k, _)| k == key) {
            out.push((key.to_owned(), value.to_owned()));
        }
    };
    if let Some(amount) = amount_of(env, &frame.amount)
        && let Some(key) = amount_box(env, frame, &has)
    {
        put(key, &amount);
    }
    // A change is of the entry of the name: the name is no new value of it.
    if frame.entry.is_empty() && !frame.who.is_empty() {
        let name = if has("name_ur") {
            Some(if in_urdu(&frame.who) {
                "name_ur"
            } else {
                "name_en"
            })
        } else {
            [
                list::named_box(action),
                phase_b::party_key(action),
                "partner",
                "garden",
                "trip",
                "market",
            ]
            .into_iter()
            .find(|key| has(key))
        };
        // Fruit a partner took names no other shop.
        if let Some(key) = name
            && !(action == DraftAction::Fruit && said("partner"))
        {
            if !said(key) {
                put(key, &frame.who);
            } else if frame.words.iter().all(|(_, value)| *value != frame.who) {
                // "chai wale ko bijli kharcha": the head is said, the name is who was paid.
                put("paid_to", &frame.who);
            }
        }
    }
    if action == DraftAction::Account
        && let Some(role) = frame.role
    {
        put("kind", role.word());
    }
    // Today is what a card starts with.
    if !matches!(frame.date.as_str(), "today" | "aaj" | "\u{0622}\u{062c}") {
        put("date", &frame.date);
    }
    for (key, value) in &frame.words {
        // A sale's "rate" with no rate word in his message is its total (RU-T12, RU-G20).
        if matches!(key.as_str(), "rate" | "l1_rate")
            && matches!(
                action,
                DraftAction::GardenOtherSale | DraftAction::TripOtherSale
            )
            && let Some(total) = hear::sale_total(env.question, action)
            && find::owners_number(env, value).is_some_and(|n| n.number.to_string() == total)
        {
            put("amount", value);
            continue;
        }
        // "safar pe 30 peti saib 900 rate kharide, kiraya 1500": the model left the freight in a word
        // called "amount" or "cost", which a card of goods has no box for. Only the freight's own
        // number goes there ("30000 ke, kiraya baad mein" leaves the freight to be asked).
        if matches!(key.as_str(), "amount" | "cost")
            && !has(key)
            && hear::freight_of(env.question, action).is_some_and(|freight| {
                find::owners_number(env, value).is_some_and(|n| n.number.to_string() == freight)
            })
            && let Some(home) = ["l1_freight", "freight"].into_iter().find(|k| has(k))
        {
            put(home, value);
            continue;
        }
        // "item", "qty", "packing" and "rate" of a card of goods are its first line.
        let first_line = format!("l1_{key}");
        if has(key) {
            put(key, value);
        } else if has(&first_line) {
            put(&first_line, value);
        } else if let Some(home) = homes_of(key).iter().find(|home| has(home)) {
            // A word the card has no box of that name for, said in the words of another card: the
            // box that holds what he said ("qist" is what was paid now, "kiraya" is freight).
            put(home, value);
        }
    }
    // His words name the freight, wherever the model left it ("kiraya 2000").
    if let Some(home) = ["l1_freight", "freight"].into_iter().find(|key| has(key))
        && !out
            .iter()
            .any(|(k, v)| k == home && find::owners_number(env, v).is_some())
        && let Some(freight) = hear::freight_of(env.question, action)
        // A place of the number that no box holds yet, so one freight is never counted twice.
        && let Some(path) = (1..=12).map(|n| format!("q.n{n}")).find(|p| {
            find::owners_number(env, p).is_some_and(|q| q.number.to_string() == freight)
                && !out.iter().any(|(_, v)| v == p)
        })
    {
        out.retain(|(k, _)| k != home);
        out.push((home.to_owned(), path));
    }
    // A pack word right after the quantity ("40 peti kela safar pe kharida 900 wala") is the
    // packing the model left out: the app reads it from the words.
    if let Some(key) = ["l1_packing", "packing"].into_iter().find(|key| has(key))
        && let Some(word) = hear::parse_ventures(env.question, action, &|_| None)
            .lines
            .first()
            .and_then(|line| line.packing.clone())
    {
        // A pack word the model spelt in another script ("پیتی" for "peti") is no word of the Owner:
        // the app's own read of his words replaces it (RU-S07).
        let said = super::engine::name_words(env.question);
        let spelt_by_model = out.iter().find(|(k, _)| k == key).is_some_and(|(_, v)| {
            !super::engine::name_words(v)
                .iter()
                .all(|w| said.contains(w))
        });
        if spelt_by_model {
            out.retain(|(k, _)| k != key);
        }
        if !out.iter().any(|(k, _)| k == key) {
            out.push((key.to_owned(), word));
        }
    }
    out
}

/// The boxes a word that is no box of the card may mean, the first one the card has.
fn homes_of(key: &str) -> &'static [&'static str] {
    match key {
        "installment" | "qist" | "first_qist" | "first_installment" | "paid" | "down_payment" => {
            &["paid_now"]
        }
        "charge" | "kiraya" | "fare" | "freight" | "l1_charge" => &["l1_freight", "freight"],
        "mazdoori" | "labour" => &["l1_labour"],
        "l1_qty" | "quantity" => &["qty"],
        "l1_value" | "value" | "total" | "price" => &["amount"],
        "l1_item" => &["purchase"],
        "l1_packing" | "l1_rate" => &[],
        // The city of a new trip is its market.
        "city" | "shop_name" | "dukan" | "to_shop" => &["shop", "market"],
        // "ans alag khate main 10000 aaye kiraye ke": a head of a card with no head is its reason.
        "reason_text" | "why" | "wajah" | "head" | "item" => &["reason"],
        // "ghar ke kharche ke liye": the model calls the reason "for" or "purpose" (RU-A01, RU-K15).
        // A card with a box of that name keeps it: a fruit card's "for" is a partner or guests.
        "for" | "purpose" | "ke_liye" | "note" | "detail" | "details" | "description" => {
            &["reason"]
        }
        "adda" | "mandi" | "place" | "city_market" => &["market"],
        _ => &[],
    }
}

/// What the question log keeps of the entries of a call: the fixed words and the names of what was
/// given, never what was in them.
pub(super) fn log_of(args: &Value) -> Vec<Value> {
    let rows = args["entries"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    rows.iter()
        .map(|row| {
            let frame = Frame::read(row);
            let kind = KINDS.iter().find(|(_, kind)| *kind == frame.kind);
            let step = STEPS.iter().find(|(_, step)| *step == frame.step);
            let direction = match frame.direction {
                Direction::Took => "took",
                Direction::Gave => "gave",
                Direction::Add => "add",
                Direction::None => "none",
            };
            let keys: Vec<&str> = [
                ("who", &frame.who),
                ("amount", &frame.amount),
                ("date", &frame.date),
                ("entry", &frame.entry),
            ]
            .into_iter()
            .filter(|(_, value)| !value.is_empty())
            .map(|(key, _)| key)
            .chain(frame.words.iter().map(|(key, _)| key.as_str()))
            .collect();
            json!({
                "kind": kind.map_or("", |(word, _)| word),
                "step": step.map_or("", |(word, _)| word),
                "direction": direction,
                "keys": keys,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(who: &str, amount: &str, kind: &str) -> Value {
        json!({"who": who, "amount": amount, "direction": "none", "kind": kind,
            "step": "", "role": "", "date": "", "entry": "", "words": []})
    }

    #[test]
    fn one_mention_heard_twice_is_one_entry() {
        let question = "faisal ko peshgi 5k, ehsan ko adaigi 10k, saeed ko udhar 2000 bike ke liye";
        let said = json!({"entries": [
            frame("faisal", "q.n1", "peshgi"),
            frame("ehsan", "q.n2", "adaigi"),
            frame("saeed", "q.n3", "udhar_person"),
            frame("saeed", "q.n3", "udhar"),
        ]});
        let frames = frames_of(&said, question).unwrap();
        assert_eq!(frames.len(), 3);
        assert_eq!(frames[2].kind, Kind::Udhar);
        // The same frame twice is one.
        let twice = json!({"entries": [frame("akram", "q.n1", ""), frame("akram", "q.n1", "")]});
        assert_eq!(frames_of(&twice, "akram 5000").unwrap().len(), 1);
        // Two entries of one name with two amounts are two.
        let two = json!({"entries": [frame("akram", "q.n1", ""), frame("akram", "q.n2", "")]});
        assert_eq!(frames_of(&two, "akram 5000, akram 3000").unwrap().len(), 2);
    }

    #[test]
    fn an_udhar_person_word_makes_a_new_account_a_person_of_money_lent() {
        let said = json!({"entries": [frame("Rafiq", "", "account")]});
        let frames = frames_of(&said, "udhar wala naya banda Rafiq add kar lo").unwrap();
        assert_eq!(frames[0].kind, Kind::UdharPerson);
        let frames = frames_of(&said, "naya gahak Rafiq add kar lo").unwrap();
        assert_eq!(frames[0].kind, Kind::Account);
    }

    #[test]
    fn a_bill_and_a_head_make_a_kharcha_without_the_word() {
        let mut bill = frame("bijli bill", "q.n3", "kharcha");
        bill["words"] = json!([{"key": "head", "value": "bijli"}]);
        let said = json!({"entries": [
            frame("Haroon", "q.n1", "wasooli"),
            frame("Faisal", "q.n2", "peshgi"),
            bill,
        ]});
        let frames = frames_of(
            &said,
            "haroon 5000 wasooli, faisal ko 10000 peshgi aur bijli bill 800",
        )
        .unwrap();
        assert_eq!(frames.len(), 3);
        assert_eq!(frames[2].kind, Kind::Kharcha);
        assert_eq!(frames[2].who, "bijli bill");
    }

    fn only(args: Value, question: &str) -> Frame {
        let mut frames = frames_of(&json!({"entries": [args]}), question).unwrap();
        assert_eq!(frames.len(), 1, "{question}");
        frames.remove(0)
    }

    fn kinded(kind: &str, direction: &str) -> Value {
        let mut f = frame("akram", "q.n1", kind);
        f["direction"] = json!(direction);
        f
    }

    /// Plan 114 18.5, live gate 1: a kind the model names is kept only when the message says it.
    #[test]
    fn a_kind_is_kept_only_when_the_message_has_a_word_for_it() {
        for (kind, direction, said, unsaid) in [
            (
                "wasooli",
                "took",
                "akram se 5000 wasooli",
                "akram se 5000 aaye",
            ),
            ("adaigi", "gave", "akram ko 5000 adaigi", "akram ko 5000"),
            ("peshgi", "gave", "akram ko 5000 peshgi", "akram ko 5000"),
            ("kharcha", "gave", "akram ka kharcha 5000", "akram 5000"),
            ("udhar", "gave", "akram ko 5000 udhar", "akram ko 5000"),
            (
                "alag_khata",
                "gave",
                "akram alag khata 5000 diye",
                "akram khata 5000 diye",
            ),
            ("sarmaya", "none", "akram sarmaya 5000", "akram 5000"),
            ("bagh", "none", "akram bagh 5000", "akram 5000"),
            ("safar", "none", "akram safar 5000", "akram 5000"),
        ] {
            assert_eq!(
                only(kinded(kind, direction), said).kind,
                kind_of(kind),
                "{said}"
            );
            assert_eq!(
                only(kinded(kind, direction), unsaid).kind,
                Kind::Unnamed,
                "{unsaid}"
            );
        }
        // A bill, or a head of expense the model found, is a خرچہ without the word.
        assert_eq!(
            only(kinded("kharcha", "none"), "bijli bill 800").kind,
            Kind::Kharcha
        );
        let mut head = kinded("kharcha", "none");
        head["words"] = json!([{"key": "head", "value": "chai"}]);
        assert_eq!(only(head, "chai 300").kind, Kind::Kharcha);
        // A step makes a garden or a trip: "qist" of "pomp wale" says no word of باغ.
        let mut qist = kinded("bagh", "gave");
        qist["step"] = json!("qist");
        assert_eq!(only(qist, "pomp wale ki 1 lakh").kind, Kind::Bagh);
    }

    fn kind_of(word: &str) -> Kind {
        KINDS
            .iter()
            .find(|(w, _)| *w == word)
            .map(|(_, kind)| *kind)
            .unwrap()
    }

    /// "usman ne 4000 liye" is money out of the shop, and "ali ne ghar ke liye 5000 liye" too: the
    /// words win over the model for one entry. A list says it line by line.
    #[test]
    fn the_way_his_words_say_wins_over_the_model_for_one_entry() {
        for (question, model, expected) in [
            ("usman ne 4000 liye", "took", Direction::Gave),
            ("ali ne ghar ke liye 5000 liye", "took", Direction::Gave),
            ("akram ne 5000 diye", "gave", Direction::Took),
            ("akram se 5000 aaye", "none", Direction::Took),
            ("akram ko 5000 diye", "took", Direction::Gave),
            // Not a word of money out: "ke liye" is "for".
            ("ghar ke liye 5000 chahiye", "none", Direction::None),
            // His own "add" stays.
            ("akram ke khate main 5000 jama", "add", Direction::Add),
        ] {
            let mut f = frame("usman", "q.n1", "");
            f["direction"] = json!(model);
            assert_eq!(only(f, question).direction, expected, "{question}");
        }
        let said = json!({"entries": [
            {"who": "akram", "amount": "q.n1", "direction": "took", "kind": "", "step": "",
             "role": "", "date": "", "entry": "", "words": []},
            {"who": "arshad", "amount": "q.n2", "direction": "gave", "kind": "", "step": "",
             "role": "", "date": "", "entry": "", "words": []},
        ]});
        let frames = frames_of(&said, "akram ne 5000 diye, arshad ko 3000 diye").unwrap();
        assert_eq!(frames[0].direction, Direction::Took);
        assert_eq!(frames[1].direction, Direction::Gave);
    }

    /// The name is only the name: no title, no word that points at him, no word for the book or for
    /// what he is, and nothing after "wala" that is the reason.
    #[test]
    fn a_name_keeps_nothing_that_is_not_the_name() {
        let who = |who: &str, kind: &str, question: &str| only(frame(who, "q.n1", kind), question);
        assert_eq!(who("jo mani", "", "jo mani aya tha").who, "mani");
        assert_eq!(who("ehsan bhai", "", "ehsan bhai 5000").who, "ehsan");
        let mut account = frame("boon gahaq", "", "account");
        account["role"] = json!("buyer");
        let got = only(account, "boon gahaq ke naam ka khata banao");
        assert_eq!((got.who.as_str(), got.role), ("boon", Some(Role::Buyer)));
        let mut seller = frame("sharif kisan", "", "account");
        seller["role"] = json!("");
        let got = only(seller, "sharif kisan ka khata banao");
        assert_eq!((got.who.as_str(), got.role), ("sharif", Some(Role::Seller)));
        // "ans wale fasal ke": the name is Ans, the rest is the reason.
        let got = who(
            "ans wale fasal",
            "alag_khata",
            "alag khate me 7500 jama kiye ans wale fasal ke",
        );
        assert_eq!(got.who, "ans");
        assert_eq!(got.words, [("reason".to_owned(), "fasal".to_owned())]);
        // A garden keeps its "wala".
        let mut garden = frame("pomp wala bagh", "", "bagh");
        garden["step"] = json!("qist");
        assert_eq!(
            only(garden, "pomp wala bagh ki qist 5000").who,
            "pomp wala bagh"
        );
    }

    /// "khandan ka alag khata banao" makes a new الگ کھاتہ, whatever the model called it, and the
    /// name the model put in a box of its own is the name.
    #[test]
    fn a_new_alag_khata_is_named_by_its_words() {
        let mut said = frame("", "", "alag_khata");
        said["role"] = json!("khata");
        said["words"] = json!([{"key": "name_ur", "value": "khandan"}]);
        let got = only(said, "khandan ka alag khata banao");
        assert_eq!(
            (got.kind, got.step, got.who.as_str()),
            (Kind::AlagKhata, Step::New, "khandan")
        );
        assert!(got.words.is_empty());
        let mut said = frame("", "", "alag_khata");
        said["words"] = json!([{"key": "name", "value": "خاندانی کھاتہ"}]);
        let got = only(said, "خاندانی کھاتہ الگ بنائیں");
        assert_eq!((got.step, got.who.as_str()), (Step::New, "خاندانی"));
        // No "banao": money moving in an الگ کھاتہ, not a new one.
        let got = only(frame("ans", "q.n1", "alag_khata"), "ans alag khata 5000");
        assert_eq!(got.step, Step::None);
    }

    /// A step belongs to a garden or a trip, whatever kind the model named with it, and a word of the
    /// place says whose cost a خرچہ is.
    #[test]
    fn a_step_and_a_word_of_the_place_make_a_garden_or_a_trip() {
        let mut said = frame("pomp bagh", "q.n1", "kharcha");
        said["step"] = json!("cost");
        assert_eq!(
            only(said, "pomp bagh ki dawai ka 4500 kharcha").kind,
            Kind::Bagh
        );
        let mut sale = frame("safar", "", "");
        sale["step"] = json!("sale");
        assert_eq!(
            only(sale, "safar ka 10 peti malta 18000 mein becha").kind,
            Kind::Safar
        );
        let mut arrival = frame("pump wala bagh", "", "phal");
        arrival["step"] = json!("arrival");
        assert_eq!(
            only(arrival, "pump wala bagh se 20 peti aam aaye").kind,
            Kind::Bagh
        );
        // No step: a kharcha of a garden is its cost.
        let got = only(
            frame("pomp bagh", "q.n1", "kharcha"),
            "pomp bagh ka kharcha 4500",
        );
        assert_eq!((got.kind, got.step), (Kind::Bagh, Step::Cost));
        // Batch 3, T13: "safar ka kharcha" with no name is the cost of the trip, its amount and
        // reason still to ask.
        let got = only(frame("", "", ""), "safar ka kharcha");
        assert_eq!((got.kind, got.step), (Kind::Safar, Step::Cost));
        let got = only(frame("", "", ""), "bagh ka kharcha");
        assert_eq!((got.kind, got.step), (Kind::Bagh, Step::Cost));
        // A word of neither: it stays what it was.
        assert_eq!(
            only(frame("chai", "q.n1", "kharcha"), "chai ka kharcha 300").kind,
            Kind::Kharcha
        );
    }

    /// The root round (plan 114): role words are never part of a new name, "market" is no trip name,
    /// a frame with nothing is dropped beside others, and two amounts in one frame are two entries.
    #[test]
    fn names_markets_blank_frames_and_second_amounts() {
        // N37: "sabzi wala" says what he is; the name keeps the person words, and he is a seller.
        let got = only(
            frame("ملک اکرم سبزی والا", "", "account"),
            "نیا زمیندار ملک اکرم سبزی والا",
        );
        assert_eq!(got.who, "ملک اکرم");
        assert_eq!(got.role, Some(Role::Seller));
        // "chai wala" alone is a name: nothing else is there to keep.
        let got = only(frame("chai wala", "", "account"), "naya khata chai wala");
        assert_eq!(got.who, "chai wala");
        // N34: the word "adda" is no part of the name of an اڈا.
        assert_eq!(
            only(frame("swat adda", "", "adda"), "swat adda add karo").who,
            "swat"
        );
        // T02: "naya market safar" names no trip; the market beside it is the market.
        let mut trip = frame("", "", "safar");
        trip["step"] = json!("new");
        trip["words"] = json!([
            {"key": "trip", "value": "naya market safar"},
            {"key": "city", "value": "multan"}
        ]);
        let got = only(trip, "naya market safar banao multan");
        assert!(got.who.is_empty(), "{got:?}");
        // K27: a head and no name is a shop expense.
        let mut bill = frame("", "", "");
        bill["words"] = json!([{"key": "head", "value": "bijli"}]);
        assert_eq!(only(bill, "bijli ka bill").kind, Kind::Kharcha);
        // X05: a blank frame beside a real one holds nothing, and is dropped.
        let said = json!({"entries": [frame("mani", "q.n1", "wasooli"), frame("", "", "")]});
        let frames = frames_of(&said, "mani ka bakaya batao aur 5000 wasooli likh do").unwrap();
        assert_eq!(frames.len(), 1);
        // A blank frame alone stays, for the call to refuse.
        let alone = json!({"entries": [frame("", "", "")]});
        assert!(frames_of(&alone, "asdkj qwe 123").unwrap()[0].is_blank());
        // M04: two amounts in one frame are two entries; the second is named by the word before it.
        let mut two = frame("", "q.n1", "kharcha");
        two["words"] = json!([
            {"key": "head", "value": "bijli"},
            {"key": "reason", "value": "kar aya"},
            {"key": "amount", "value": "q.n2"}
        ]);
        let frames = frames_of(
            &json!({"entries": [two]}),
            "bijli 1200 or kar aya 300 kharcha",
        )
        .unwrap();
        assert_eq!(frames.len(), 2, "{frames:?}");
        assert_eq!(frames[0].amount, "q.n1");
        assert_eq!(frames[1].amount, "q.n2");
        assert!(
            frames[1]
                .words
                .contains(&("head".to_owned(), "kar aya".to_owned())),
            "{:?}",
            frames[1]
        );
    }

    /// Critical round 14-12-2026: a new garden keeps every place word, a read beside a write is no
    /// second entry, and the freight of a bought trip line is no second entry.
    #[test]
    fn place_words_stay_a_read_is_no_entry_and_the_freight_folds() {
        // G09, G22: only a "wala" that ends the name goes; "chak barah" stays whole.
        let mut garden = frame("چک بارہ والا", "q.n1", "bagh");
        garden["step"] = json!("new");
        assert_eq!(
            only(garden, "نیا باغ چک بارہ والا ٹھیکہ دس لاکھ").who,
            "چک بارہ"
        );
        let mut garden = frame("رائے ونڈ والا", "q.n1", "bagh");
        garden["step"] = json!("new");
        assert_eq!(
            only(garden, "نئے باغ کا نام رائے ونڈ والا ٹھیکہ 250000").who,
            "رائے ونڈ"
        );
        // X05: the read part made a frame of the same name and kind with no amount.
        let mut read = frame("مانی", "", "wasooli");
        read["direction"] = json!("took");
        let mut write = frame("مانی", "q.n1", "wasooli");
        write["direction"] = json!("took");
        let frames = frames_of(
            &json!({"entries": [read, write]}),
            "mani ka bakaya batao aur 5000 wasooli likh do",
        )
        .unwrap();
        assert_eq!(frames.len(), 1, "{frames:?}");
        assert_eq!(frames[0].amount, "q.n1");
        // T11: the freight entry of the same message goes into the purchase.
        let mut buy = frame("", "", "safar");
        buy["step"] = json!("purchase");
        buy["words"] = json!([
            {"key": "item", "value": "seb"}, {"key": "qty", "value": "q.n1"},
            {"key": "rate", "value": "q.n2"}
        ]);
        let mut cost = frame("", "q.n3", "safar");
        cost["step"] = json!("cost");
        cost["words"] = json!([{"key": "reason", "value": "kiraya"}]);
        let frames = frames_of(
            &json!({"entries": [buy, cost]}),
            "safar pe 20 peti seb liye 1500 rate kiraya 2000",
        )
        .unwrap();
        assert_eq!(frames.len(), 1, "{frames:?}");
        assert!(
            frames[0]
                .words
                .contains(&("kiraya".to_owned(), "q.n3".to_owned())),
            "{frames:?}"
        );
        // BK-T01: the freight word may stand in the box of a head.
        let mut buy = frame("", "", "safar");
        buy["step"] = json!("purchase");
        buy["words"] = json!([{"key": "item", "value": "saib"}, {"key": "qty", "value": "q.n1"}]);
        let mut cost = frame("", "q.n3", "safar");
        cost["step"] = json!("cost");
        cost["words"] = json!([{"key": "head", "value": "kiraya"}]);
        let frames = frames_of(
            &json!({"entries": [buy, cost]}),
            "safar pe 30 peti saib 900 rate kharide, kiraya 1500",
        )
        .unwrap();
        assert_eq!(frames.len(), 1, "{frames:?}");
    }

    /// One number has one use (plan 114): a cost that is the freight's own mention is no second
    /// entry, with or without a freight word, and a bare row that repeats a mention is dropped.
    #[test]
    fn a_number_used_twice_makes_one_entry() {
        let row = |who: &str, amount: &str, kind: &str, step: &str| {
            let mut said = frame(who, amount, kind);
            said["step"] = json!(step);
            said
        };
        let made = |rows: Vec<Value>, text: &str| {
            frames_of(&json!({"entries": rows}), text).expect("frames")
        };
        let text = "safar pe 20 peti seb liye 1500 rate, kiraya 2000";
        let mut buy = row("", "", "safar", "purchase");
        buy["words"] = json!([{"key": "kiraya", "value": "q.n3"}]);
        for held in [buy, row("", "", "safar", "purchase")] {
            let got = made(vec![held, row("", "q.n3", "safar", "cost")], text);
            assert_eq!(got.len(), 1, "{got:#?}");
            let freight = ("kiraya".to_owned(), "q.n3".to_owned());
            assert!(got[0].words.contains(&freight), "{got:#?}");
        }
        // Every row that is the one freight goes, not only the first, and a row that repeats an
        // earlier one in everything is the same mention said twice.
        let got = made(
            vec![
                row("", "", "safar", "purchase"),
                row("", "q.n3", "safar", "cost"),
                row("", "q.n3", "safar", "cost"),
                row("", "q.n3", "safar", "cost"),
            ],
            text,
        );
        assert_eq!(got.len(), 1, "{got:#?}");
        let got = made(
            vec![
                row("", "", "safar", "purchase"),
                row("", "q.n1", "safar", "sale"),
                row("", "q.n1", "safar", "sale"),
                row("", "q.n2", "safar", "sale"),
            ],
            text,
        );
        assert_eq!(got.len(), 3, "{got:#?}");
        // A cost of another number stays.
        let other = "safar pe 20 peti seb liye 1500 rate, kiraya 2000, mazdoori 700";
        let got = made(
            vec![
                row("", "", "safar", "purchase"),
                row("", "q.n4", "safar", "cost"),
            ],
            other,
        );
        assert_eq!(got.len(), 2, "{got:#?}");

        let got = made(
            vec![row("akram", "q.n1", "wasooli", ""), row("", "q.n1", "", "")],
            "akram se 5000 wasooli",
        );
        assert_eq!(got.len(), 1, "{got:#?}");
        let got = made(
            vec![
                row("akram", "q.n1", "wasooli", ""),
                row("ans", "q.n2", "wasooli", ""),
            ],
            "akram se 5000, ans se 5000 wasooli",
        );
        assert_eq!(got.len(), 2, "{got:#?}");
    }
}
