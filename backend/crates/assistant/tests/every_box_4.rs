//! Plan 114 Section 19.1, backend-4: parties, lists of entries and new accounts. Each test gives the
//! model's saved call of a bank row (and other wordings of it) through `run::ask` on the books of
//! the real-user gate, with no network.

#![cfg(test)]

#[path = "../../services/tests/common/mod.rs"]
mod common;
#[allow(dead_code)]
#[path = "robustness_real_user/fixture.rs"]
mod fixture;

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use mandi_assistant::ask::{AskOutcome, AskReply, AssistantAskInput};
use mandi_assistant::client::{CallError, ModelClient, Reply, ToolCall, Usage};
use mandi_assistant::draft::{AssistantDraftAnswerInput, engine};
use mandi_assistant::draft::{DraftAction, DraftCard};
use mandi_assistant::keys::MemoryKeyStore;
use mandi_assistant::run::{self, Deps};
use mandi_assistant::runtime::Runtime;
use mandi_assistant::settings::DEFAULT_MODEL;
use mandi_reports::dashboard::BackupFacts;
use mandi_services::auth::Actor;
use mandi_services::core::accounts::{AccountInput, AccountType};
use mandi_services::core::arrivals::{ArrivalEntryInput, ArrivalLineInput};
use mandi_services::core::error::{ErrorCode, ErrorValue};
use mandi_services::core::gardens::GardenInput;
use mandi_services::core::ventures::{MoneySource, VenturePartnerInput};
use mandi_services::core::vouchers::VoucherPreviewInput;
use mandi_services::{Context, ServiceError, accounts, assistant, gardens, vouchers};
use serde_json::{Value, json};

/// A model that answers its first call with `tool` and every later call with a few words.
struct Saved {
    tool: (&'static str, String),
    calls: AtomicUsize,
}

impl ModelClient for Saved {
    fn call(&self, _key: &str, _body: &Value, _timeout: Duration) -> Result<Reply, CallError> {
        let first = self.calls.fetch_add(1, Ordering::Relaxed) == 0;
        let tool_calls = if first {
            vec![ToolCall {
                id: "call_0".to_owned(),
                name: self.tool.0.to_owned(),
                arguments: self.tool.1.clone(),
            }]
        } else {
            Vec::new()
        };
        let message = json!({"role": "assistant", "content": null});
        Ok(Reply {
            finish_reason: if first { "tool_calls" } else { "stop" }.to_owned(),
            content: (!first).then(|| {
                json!({"kind": "not_understood", "text": "", "show": [], "next": [],
                       "choose": null, "entry": null, "nearest": null})
                .to_string()
            }),
            tool_calls,
            usage: Usage {
                prompt_tokens: 100,
                cached_tokens: 0,
                completion_tokens: 10,
                reasoning_tokens: 0,
            },
            model: Some("saved".to_owned()),
            message,
        })
    }

    fn retry_wait(&self) -> Duration {
        Duration::ZERO
    }
}

struct Books {
    master: fixture::Master,
}

struct Said {
    reply: AskReply,
    model_calls: usize,
}

impl Books {
    fn new() -> Self {
        Books {
            master: fixture::build(),
        }
    }

    /// The message on a fresh copy of the books, the model answering with `tool`.
    fn ask(&self, message: &str, tool: (&'static str, Value)) -> Said {
        let (_dir, env, owner) = fixture::copy(&self.master);
        assistant::set_config(&env.ctx, &owner, true, DEFAULT_MODEL, true).expect("on");
        let runtime = Runtime::new(Arc::new(MemoryKeyStore::with_key("not-a-key-only-a-test")));
        let client = Saved {
            tool: (tool.0, tool.1.to_string()),
            calls: AtomicUsize::new(0),
        };
        let emit = |_step| {};
        let deps = Deps {
            ctx: &env.ctx,
            actor: &owner,
            runtime: &runtime,
            client: &client,
            emit: &emit,
            backup: BackupFacts {
                cloud_on: false,
                cloud_age_hours: None,
            },
        };
        let reply = run::ask(
            &deps,
            &AssistantAskInput {
                text: message.to_owned(),
                conversation_id: None,
            },
        )
        .expect("an answer");
        Said {
            reply,
            model_calls: client.calls.load(Ordering::Relaxed),
        }
    }

    /// The second books: more parties (an "Ali" seller, an "Usman" buyer beside the partner).
    fn his() -> Self {
        Books {
            master: fixture::his_books(&fixture::build()),
        }
    }

    /// Two messages of one chat on one copy of the books: the answer to the second.
    fn chat(&self, turns: [(&str, (&'static str, Value)); 2]) -> Said {
        let (_dir, env, owner) = fixture::copy(&self.master);
        assistant::set_config(&env.ctx, &owner, true, DEFAULT_MODEL, true).expect("on");
        let runtime = Runtime::new(Arc::new(MemoryKeyStore::with_key("not-a-key-only-a-test")));
        let emit = |_step| {};
        let mut conversation = None;
        let mut last = None;
        for (message, tool) in turns {
            let client = Saved {
                tool: (tool.0, tool.1.to_string()),
                calls: AtomicUsize::new(0),
            };
            let deps = Deps {
                ctx: &env.ctx,
                actor: &owner,
                runtime: &runtime,
                client: &client,
                emit: &emit,
                backup: BackupFacts {
                    cloud_on: false,
                    cloud_age_hours: None,
                },
            };
            let reply = run::ask(
                &deps,
                &AssistantAskInput {
                    text: message.to_owned(),
                    conversation_id: conversation.clone(),
                },
            )
            .expect("an answer");
            conversation = Some(reply.conversation_id.clone());
            last = Some(Said {
                reply,
                model_calls: client.calls.load(Ordering::Relaxed),
            });
        }
        last.expect("two turns")
    }

    fn party(&self, code: &str) -> String {
        format!("a{}", self.master.ids.accounts[code])
    }

    fn partner(&self, at: usize) -> String {
        format!("s{}", self.master.ids.partners[at])
    }

    fn head(&self, name: &str) -> String {
        format!("h{}", self.master.ids.heads[name])
    }
}

/// One `prepare_entry` call with these frames.
fn prepare(frames: Value) -> (&'static str, Value) {
    ("prepare_entry", json!({ "entries": frames }))
}

/// The `find` call the model made instead of a frame.
fn find(text: &str) -> (&'static str, Value) {
    ("find", json!({"role": "any_party", "text": text}))
}

fn frame(who: &str, amount: &str, direction: &str, kind: &str, role: &str, words: Value) -> Value {
    json!({"who": who, "amount": amount, "direction": direction, "kind": kind, "step": "",
           "role": role, "date": "", "entry": "", "words": words})
}

fn words(pairs: &[(&str, &str)]) -> Value {
    Value::Array(
        pairs
            .iter()
            .map(|(key, value)| json!({"key": key, "value": value}))
            .collect(),
    )
}

fn card(said: &Said) -> &DraftCard {
    assert_eq!(
        said.reply.outcome,
        AskOutcome::Draft,
        "{:?} {:?}",
        said.reply.edit_refusal,
        said.reply.options
    );
    said.reply.draft.as_ref().expect("a card")
}

fn text<'a>(card: &'a DraftCard, key: &str) -> &'a str {
    card.fields
        .iter()
        .find(|f| f.key == key)
        .map_or("", |f| f.text.as_str())
}

/// The boxes the card asks.
fn asked(card: &DraftCard) -> Vec<String> {
    let mut asked = card.missing.clone();
    asked.extend(card.questions.iter().map(|q| q.key.clone()));
    asked.sort();
    asked.dedup();
    asked
}

fn row(said: &Said, at: usize) -> &DraftCard {
    &said.reply.list.as_ref().expect("a list").rows[at].card
}

// ---------------------------------------------------------------- S15, L15

#[test]
fn a_name_the_books_know_with_an_amount_asks_only_the_type() {
    let books = Books::new();
    for (message, party, types) in [
        (
            "usman ke 5000",
            books.partner(1),
            ["capital_in", "personal_expense"],
        ),
        (
            "usman 5000",
            books.partner(1),
            ["capital_in", "personal_expense"],
        ),
        (
            "عثمان کے 5000",
            books.partner(1),
            ["capital_in", "personal_expense"],
        ),
        (
            "saeed 5000",
            books.party("saeed"),
            ["money_lent", "money_lent_return"],
        ),
        (
            "saeed ke 5000",
            books.party("saeed"),
            ["money_lent", "money_lent_return"],
        ),
    ] {
        let said = books.ask(message, find("usman"));
        assert_eq!(said.model_calls, 0, "{message}");
        let card = card(&said);
        assert_eq!(card.action, DraftAction::Entry, "{message}");
        assert_eq!(text(card, "party"), party, "{message}");
        assert_eq!(text(card, "amount"), "5000", "{message}");
        assert_eq!(asked(card), ["type"], "{message}");
        let offered = card
            .questions
            .iter()
            .find(|q| q.key == "type")
            .map(|q| {
                q.choices
                    .iter()
                    .map(|c| c.value.clone())
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        assert_eq!(offered, types, "{message}");
    }
}

#[test]
fn a_name_that_only_sounds_like_one_is_left_to_the_model() {
    let books = Books::new();
    for message in ["usmaan 5000", "saaeed 5000"] {
        let said = books.ask(message, find("x"));
        assert!(said.model_calls > 0, "{message}");
        assert!(
            said.reply.draft.is_none(),
            "{message}: {:#?}",
            said.reply.draft
        );
    }
}

// ---------------------------------------------------------------- W27

#[test]
fn a_name_inside_a_phrase_that_points_at_him_is_found() {
    let books = Books::new();
    let message = "jo mani aya tha us se 40000 le liye wasooli";
    for who in [
        "jo mani aya tha",
        "jo mani",
        "mani aya tha",
        "wo mani",
        "mani",
    ] {
        let said = books.ask(
            message,
            prepare(json!([frame(
                who,
                "q.n1",
                "took",
                "wasooli",
                "",
                words(&[])
            )])),
        );
        let card = card(&said);
        assert_eq!(card.action, DraftAction::Receipt, "{who}");
        assert_eq!(text(card, "party"), books.party("0020"), "{who}");
        assert_eq!(text(card, "amount"), "40000", "{who}");
        assert!(asked(card).is_empty(), "{who}: {:?}", asked(card));
    }
}

// ---------------------------------------------------------------- M13, M16

#[test]
fn a_side_word_beside_the_name_says_which_of_the_two_he_means() {
    let books = Books::new();
    let message = "faisal ko 500 diye\nehsan ko 600 diye\nadnan beopari ko 700 diye";
    for (who, kind, role) in [
        ("adnan beopari", "adaigi", "seller"),
        ("adnan", "adaigi", "seller"),
        ("adnan", "", "seller"),
        ("adnan", "adaigi", ""),
        ("adnan", "", ""),
    ] {
        let said = books.ask(
            message,
            prepare(json!([
                frame("faisal", "q.n1", "gave", kind, "", words(&[])),
                frame("ehsan", "q.n2", "gave", kind, "", words(&[])),
                frame(who, "q.n3", "gave", kind, role, words(&[])),
            ])),
        );
        let third = row(&said, 2);
        assert_eq!(third.action, DraftAction::Payment, "{who} {kind} {role}");
        assert_eq!(
            text(third, "party"),
            books.party("0012"),
            "{who} {kind} {role}"
        );
        assert!(
            asked(third).is_empty(),
            "{who} {kind} {role}: {:?}",
            asked(third)
        );
    }
    // With no word of a side, the two are asked.
    let said = books.ask(
        "adnan ko 700 diye",
        prepare(json!([frame("adnan", "q.n1", "gave", "", "", words(&[]))])),
    );
    let card = card(&said);
    assert!(card.questions.iter().any(|q| q.key == "party"), "{card:#?}");
}

#[test]
fn a_row_the_model_gave_no_kind_takes_the_udhar_of_its_own_line() {
    let books = Books::new();
    let message = "faisal ko peshgi 5k, ehsan ko adaigi 10k, saeed ko udhar 2000 bike ke liye";
    for kind in ["", "udhar", "udhar_person"] {
        let said = books.ask(
            message,
            prepare(json!([
                frame("faisal", "q.n1", "add", "peshgi", "", words(&[])),
                frame("ehsan", "q.n2", "gave", "adaigi", "", words(&[])),
                frame(
                    "saeed",
                    "q.n3",
                    "none",
                    kind,
                    "",
                    words(&[("reason", "bike ke liye")])
                ),
            ])),
        );
        let third = row(&said, 2);
        assert_eq!(third.action, DraftAction::MoneyLent, "{kind}");
        assert_eq!(text(third, "person"), books.party("saeed"), "{kind}");
        assert_eq!(text(third, "amount"), "2000", "{kind}");
    }
    // The udhar of one line is not the next line's.
    let said = books.ask(
        "saeed ko udhar 2000, ans se 500",
        prepare(json!([
            frame("saeed", "q.n1", "none", "", "", words(&[])),
            frame("ans", "q.n2", "took", "", "", words(&[])),
        ])),
    );
    assert_eq!(row(&said, 1).action, DraftAction::Receipt);
}

#[test]
fn a_staff_member_is_told_that_he_is_not_a_person_of_udhar() {
    let books = Books::new();
    for kind in ["", "udhar"] {
        let said = books.ask(
            "sadam ko 3000 udhar",
            prepare(json!([frame(
                "sadam",
                "q.n1",
                "none",
                kind,
                "",
                words(&[])
            )])),
        );
        assert!(
            said.reply.draft.is_none(),
            "{kind}: {:#?}",
            said.reply.draft
        );
        let code = said
            .reply
            .edit_refusal
            .as_ref()
            .map(|r| format!("{:?}", r.error.code))
            .unwrap_or_default();
        assert_eq!(code, "ErrAssistantStaffNotLent", "{kind}");
    }
}

// ---------------------------------------------------------------- N10, N11, N29

#[test]
fn a_new_khata_takes_its_name_from_the_words_when_the_model_gave_none() {
    let books = Books::new();
    for (message, name) in [
        ("khandan ka alag khata banao", "Khandan"),
        ("خاندانی کھاتہ الگ بنائیں", "خاندانی"),
    ] {
        for (who, given) in [("", words(&[])), ("", words(&[("name_ur", name)]))] {
            let said = books.ask(
                message,
                prepare(json!([frame(
                    who,
                    "",
                    "none",
                    "alag_khata",
                    "khata",
                    given
                )])),
            );
            let card = card(&said);
            assert_eq!(card.action, DraftAction::Khata, "{message}");
            assert!(
                [text(card, "name_en"), text(card, "name_ur")].contains(&name),
                "{message}: {card:#?}"
            );
            assert!(asked(card).is_empty(), "{message}: {:?}", asked(card));
        }
    }
}

#[test]
fn a_city_before_wala_goes_to_its_box_and_the_name_keeps_the_rest() {
    let books = Books::new();
    let message = "bhai ek buyer shahid islamabad wala add kar dena";
    for (who, kind, given) in [
        ("shahid", "account", words(&[("city", "islamabad")])),
        ("shahid", "account", words(&[("city", "islamabad wala")])),
        ("shahid islamabad wala", "account", words(&[])),
        ("shahid", "", words(&[("city", "islamabad")])),
    ] {
        let said = books.ask(
            message,
            prepare(json!([frame(who, "", "none", kind, "buyer", given)])),
        );
        let card = card(&said);
        assert_eq!(card.action, DraftAction::Account, "{who} {kind}");
        assert_eq!(text(card, "name_en"), "Shahid", "{who} {kind}");
        assert_eq!(text(card, "kind"), "buyer", "{who} {kind}");
        assert!(!text(card, "city").is_empty(), "{who} {kind}: {card:#?}");
    }
}

// ---------------------------------------------------------------- K11, K33, S08

#[test]
fn the_head_named_in_the_message_is_the_head() {
    let books = Books::new();
    let message = "kiraye wale gari ke 4000 kar aya mein likho";
    for (who, given) in [
        ("gari", words(&[("head", "kiraye wale gari")])),
        ("kiraye wale gari", words(&[])),
    ] {
        let said = books.ask(
            message,
            prepare(json!([frame(who, "q.n1", "none", "kharcha", "", given)])),
        );
        let card = card(&said);
        assert_eq!(card.action, DraftAction::ShopExpense, "{who}");
        assert_eq!(text(card, "head"), books.head("Kar Aya"), "{who}");
        assert!(asked(card).is_empty(), "{who}: {:?}", asked(card));
    }
}

#[test]
fn the_payable_khata_is_found_in_either_script() {
    let books = Books::new();
    let message = "munshiana 900 ada kar do";
    for (who, amount, kind, given) in [
        ("", "q.n1", "adaigi", words(&[("head", "منشیانہ")])),
        ("", "q.n1", "adaigi", words(&[("reason", "munshiana")])),
        ("منشیانہ", "q.n1", "adaigi", words(&[])),
        ("", "", "", words(&[("head", "munshiana")])),
        (
            "",
            "",
            "adaigi",
            words(&[("head", "munshiana"), ("amount", "q.n1")]),
        ),
    ] {
        let said = books.ask(
            message,
            prepare(json!([frame(who, amount, "gave", kind, "", given)])),
        );
        let card = card(&said);
        assert_eq!(card.action, DraftAction::PayableKhataPayment, "{who}");
        assert!(!text(card, "khata").is_empty(), "{who}: {card:#?}");
        assert_eq!(text(card, "amount"), "900", "{who}");
    }
}

#[test]
fn a_shop_the_books_lack_is_not_found_and_the_rest_is_kept() {
    let books = Books::new();
    let message = "usman ke liye 2 peti aam al rehman dukan se 1500 rate";
    for given in [
        words(&[
            ("item", "aam"),
            ("qty", "q.n1"),
            ("rate", "q.n2"),
            ("source", "al rehman dukan"),
        ]),
        words(&[
            ("l1_item", "aam"),
            ("l1_qty", "q.n1"),
            ("rate", "q.n2"),
            ("source", "al rehman dukan"),
        ]),
        words(&[
            ("item", "aam"),
            ("qty", "q.n1"),
            ("rate", "q.n2"),
            ("shop", "al rehman dukan"),
        ]),
    ] {
        let said = books.ask(
            message,
            prepare(json!([frame("usman", "", "none", "", "", given)])),
        );
        let card = card(&said);
        assert_eq!(card.action, DraftAction::Fruit);
        assert!(
            card.questions
                .iter()
                .any(|q| q.key == "agent" && q.ask.starts_with("assistant-ask-not-found")),
            "{card:#?}"
        );
        for key in ["item", "qty", "rate", "partner"] {
            assert!(!text(card, key).is_empty(), "{key}: {card:#?}");
        }
        assert_eq!(text(card, "source"), "other_shop");
    }
}

// ---------------------------------------------------------------- lists keep to their own rows

#[test]
fn a_row_of_a_list_never_takes_a_neighbours_head() {
    let books = Books::new();
    for (message, second) in [
        ("do kharche likho bijli 500 aur chai 200", "chai"),
        ("chai pani 200 aur bijli 1000 kharcha", "bijli"),
    ] {
        let first = message.split_whitespace().next().unwrap_or_default();
        let _ = first;
        let (a, b) = if second == "chai" {
            (("bijli", "q.n1"), ("chai", "q.n2"))
        } else {
            (("chai pani", "q.n1"), ("bijli", "q.n2"))
        };
        let said = books.ask(
            message,
            prepare(json!([
                frame("", a.1, "none", "kharcha", "", words(&[("head", a.0)])),
                frame("", b.1, "none", "kharcha", "", words(&[("head", b.0)])),
            ])),
        );
        let list = said.reply.list.as_ref().expect("a list");
        for row in &list.rows {
            if row.card.action == DraftAction::ShopExpense {
                assert!(!text(&row.card, "amount").is_empty(), "{message}");
            }
        }
        let unknown = if second == "chai" { 1 } else { 0 };
        assert_eq!(text(&list.rows[unknown].card, "head"), "", "{message}");
    }
    let said = books.ask(
        "bijli 1200 or kar aya 300 kharcha",
        prepare(json!([
            frame(
                "",
                "q.n1",
                "none",
                "kharcha",
                "",
                words(&[("head", "bijli")])
            ),
            frame(
                "",
                "q.n2",
                "none",
                "kharcha",
                "",
                words(&[("head", "kar aya")])
            ),
        ])),
    );
    let second = row(&said, 1);
    assert_eq!(second.action, DraftAction::ShopExpense);
    assert_eq!(text(second, "head"), books.head("Kar Aya"));
}

#[test]
fn words_that_name_no_shop_are_no_other_shop() {
    let books = Books::new();
    let said = books.ask(
        "adnan ke ghar 2 peti malta 1400 wali bhej di",
        prepare(json!([frame(
            "adnan",
            "",
            "none",
            "phal",
            "",
            words(&[
                ("item", "malta"),
                ("qty", "q.n1"),
                ("rate", "q.n2"),
                ("source", "ghar bhej di"),
            ]),
        )])),
    );
    let card = card(&said);
    assert_eq!(asked(card), ["source"], "{card:#?}");
}

// ---------------------------------------------------------------- plan 114 Section 21

#[test]
fn words_around_a_name_are_no_part_of_it() {
    let books = Books::new();
    let message = "usman name ki capital add krdo";
    for who in [
        "usman",
        "usman name",
        "usman naam",
        "usman ke naam",
        "usman sahab",
        "usman wale",
        "usman bhai",
    ] {
        let said = books.ask(
            message,
            prepare(json!([frame(who, "", "none", "sarmaya", "", words(&[]))])),
        );
        let card = card(&said);
        assert_eq!(card.action, DraftAction::CapitalIn, "{who}");
        assert_eq!(text(card, "partner"), books.partner(1), "{who}");
        assert_eq!(asked(card), ["amount"], "{who}");
    }
    // A sentence the app leaves to the model: the same words, the same record.
    for (message, who, party, action) in [
        (
            "faisal sahab ki adaigi krdo",
            "faisal sahab",
            "0010",
            DraftAction::Payment,
        ),
        (
            "faisal wale ki peshgi",
            "faisal naam",
            "0010",
            DraftAction::Advance,
        ),
        (
            "haroon name ki wasooli add krdo",
            "haroon name",
            "0021",
            DraftAction::Receipt,
        ),
    ] {
        let said = books.ask(
            message,
            prepare(json!([frame(
                who,
                "",
                "none",
                action_kind(action),
                "",
                words(&[])
            )])),
        );
        let card = card(&said);
        assert_eq!(card.action, action, "{message}");
        assert_eq!(text(card, "party"), books.party(party), "{message}");
        assert_eq!(asked(card), ["amount"], "{message}");
    }
}

fn action_kind(action: DraftAction) -> &'static str {
    match action {
        DraftAction::Receipt => "wasooli",
        DraftAction::Advance => "peshgi",
        _ => "adaigi",
    }
}

#[test]
fn a_new_udhar_person_who_borrows_an_amount_keeps_the_amount() {
    let books = Books::new();
    let message = "ali naam ka naya banda add kro jis ne udhar lena hai 5000";
    for (kind, role) in [("account", "buyer"), ("udhar_person", ""), ("account", "")] {
        let said = books.ask(
            message,
            prepare(json!([frame(
                "ali",
                "q.n1",
                "none",
                kind,
                role,
                words(&[])
            )])),
        );
        let card = card(&said);
        // The new person's card opens at once, and the loan of 5000 waits for it.
        assert_eq!(card.action, DraftAction::MoneyLentPerson, "{kind} {role}");
        assert_eq!(card.then, Some(DraftAction::MoneyLent), "{kind} {role}");
        assert_eq!(text(card, "name_en"), "Ali", "{kind} {role}");
    }
    // With no amount it is the new person alone.
    let said = books.ask(
        "udhar wala naya banda Rafiq add kar lo",
        prepare(json!([frame(
            "rafiq",
            "",
            "none",
            "account",
            "",
            words(&[])
        )])),
    );
    assert_eq!(card(&said).action, DraftAction::MoneyLentPerson);
}

#[test]
fn the_side_of_a_new_account_follows_its_role() {
    let books = Books::new();
    for (message, role, side) in [
        (
            "aik naya gahaq ali naam ka khata bana do us main 50k add krdo",
            "buyer",
            "dr",
        ),
        ("naya beopari ali ka khata banao 50k", "seller", "cr"),
    ] {
        let said = books.ask(
            message,
            prepare(json!([frame(
                "ali",
                "q.n1",
                "none",
                "account",
                role,
                words(&[])
            )])),
        );
        let card = card(&said);
        assert_eq!(card.action, DraftAction::Account, "{message}");
        assert_eq!(text(card, "opening_amount"), "50000", "{message}");
        assert_eq!(text(card, "opening_side"), side, "{message}");
        assert!(asked(card).is_empty(), "{message}: {:?}", asked(card));
    }
    // His own words win over the role.
    let said = books.ask(
        "naya gahak ali ka khata banao 50k us ko hum ne dene hain",
        prepare(json!([frame(
            "ali",
            "q.n1",
            "none",
            "account",
            "buyer",
            words(&[])
        )])),
    );
    assert_eq!(text(card(&said), "opening_side"), "cr");
    // With no role said, only the role is asked: the side follows from the answer.
    let said = books.ask(
        "sajid ka khata banao 20k",
        prepare(json!([frame(
            "sajid",
            "q.n1",
            "none",
            "account",
            "",
            words(&[])
        )])),
    );
    let card = card(&said);
    assert_eq!(asked(card), ["kind"]);
    assert_eq!(text(card, "opening_amount"), "20000");
}

#[test]
fn a_partner_named_with_the_words_of_a_name_is_that_partner() {
    // Usman is a partner and a buyer in these books, and a capital names the partner.
    let books = Books::his();
    for (message, who, kind, direction) in [
        (
            "usman name ki capital add krdo",
            "usman name",
            "sarmaya",
            "none",
        ),
        ("usman wale ki capital add krdo", "usman", "sarmaya", "none"),
        (
            "usman wale ki capital add krdo",
            "usman wale ki",
            "sarmaya",
            "took",
        ),
        ("usman wale ki capital add krdo", "عثمان", "", "none"),
        ("usman wale ki capital add krdo", "", "sarmaya", "none"),
        ("usman wale ki capital add krdo", "usman", "", "took"),
    ] {
        let said = books.ask(
            message,
            prepare(json!([frame(who, "", direction, kind, "", words(&[]))])),
        );
        let card = card(&said);
        assert_eq!(
            card.action,
            DraftAction::CapitalIn,
            "{who} {kind} {direction}"
        );
        assert_eq!(text(card, "partner"), books.partner(1), "{who} {kind}");
        assert_eq!(asked(card), ["amount"], "{who} {kind} {direction}");
    }
}

#[test]
fn every_kind_of_party_is_found_behind_those_words() {
    let books = Books::new();
    for (message, who, kind, action, key, value) in [
        (
            "haroon name ki wasooli add krdo",
            "haroon name",
            "wasooli",
            DraftAction::Receipt,
            "party",
            books.party("0021"),
        ),
        (
            "faisal sahab ki adaigi krdo",
            "faisal sahab",
            "adaigi",
            DraftAction::Payment,
            "party",
            books.party("0010"),
        ),
        (
            "saeed naam ka udhar add krdo",
            "saeed naam",
            "udhar",
            DraftAction::MoneyLent,
            "person",
            books.party("saeed"),
        ),
    ] {
        let said = books.ask(
            message,
            prepare(json!([frame(who, "", "none", kind, "", words(&[]))])),
        );
        let card = card(&said);
        assert_eq!(card.action, action, "{message}");
        assert_eq!(text(card, key), value, "{message}");
        assert!(asked(card).contains(&"amount".to_owned()), "{message}");
        assert!(!asked(card).contains(&key.to_owned()), "{message}");
    }
    // The model gave no name: it is in his words only.
    for (message, kind, action, key, value) in [
        (
            "haroon sahab ki wasooli add krdo",
            "wasooli",
            DraftAction::Receipt,
            "party",
            books.party("0021"),
        ),
        (
            "faisal wale ki adaigi krdo",
            "adaigi",
            DraftAction::Payment,
            "party",
            books.party("0010"),
        ),
        (
            "saeed wale ka udhar add krdo",
            "udhar",
            DraftAction::MoneyLent,
            "person",
            books.party("saeed"),
        ),
    ] {
        let said = books.ask(
            message,
            prepare(json!([frame("", "", "none", kind, "", words(&[]))])),
        );
        let card = card(&said);
        assert_eq!(card.action, action, "{message}");
        assert_eq!(text(card, key), value, "{message}");
    }
    for (message, who, kind, action) in [
        (
            "haroon name ki 5000 wasooli",
            "haroon name",
            "wasooli",
            DraftAction::Receipt,
        ),
        (
            "faisal wale ko 5000 diye",
            "faisal wale",
            "adaigi",
            DraftAction::Payment,
        ),
        (
            "saeed bhai ko 500 udhar",
            "saeed bhai",
            "udhar",
            DraftAction::MoneyLent,
        ),
    ] {
        let said = books.ask(
            message,
            prepare(json!([frame(who, "q.n1", "gave", kind, "", words(&[]))])),
        );
        let card = card(&said);
        assert_eq!(card.action, action, "{message}");
        assert!(!text(card, "amount").is_empty(), "{message}");
    }
}

#[test]
fn a_new_khata_of_a_buyer_is_always_a_new_account() {
    // In these books "Ali" is a seller already, and "Akbar Ali" too.
    let books = Books::his();
    let message = "aik naya gahaq ali naam ka khata bana do us main 50k add krdo";
    for (kind, role, direction) in [
        ("account", "buyer", "none"),
        ("account", "", "add"),
        ("peshgi", "buyer", "add"),
        ("udhar", "buyer", "add"),
        ("udhar_person", "buyer", "none"),
        ("", "buyer", "add"),
        ("wasooli", "buyer", "took"),
    ] {
        let said = books.ask(
            message,
            prepare(json!([frame(
                "ali",
                "q.n1",
                direction,
                kind,
                role,
                words(&[])
            )])),
        );
        let card = card(&said);
        assert_eq!(
            card.action,
            DraftAction::Account,
            "{kind} {role} {direction}"
        );
        assert_eq!(text(card, "opening_amount"), "50000", "{kind} {role}");
        assert_eq!(text(card, "name_en"), "Ali", "{kind} {role}");
        if role == "buyer" {
            assert_eq!(text(card, "opening_side"), "dr", "{kind}");
            assert!(asked(card).is_empty(), "{kind}: {:?}", asked(card));
        }
    }
    // With a card still open in the same chat.
    let said = books.chat([
        ("haroon ki peshgi", find("x")),
        (
            message,
            prepare(json!([frame(
                "ali",
                "q.n1",
                "add",
                "account",
                "buyer",
                words(&[])
            )])),
        ),
    ]);
    let card = card(&said);
    assert_eq!(card.action, DraftAction::Account);
    assert_eq!(text(card, "opening_amount"), "50000");
}

#[test]
fn a_new_borrower_is_a_new_person_even_when_the_name_exists() {
    let books = Books::new();
    let said = books.ask(
        "saeed naam ka naya banda add kro jis ne udhar lena hai 5000",
        prepare(json!([frame(
            "saeed",
            "q.n1",
            "none",
            "account",
            "buyer",
            words(&[])
        )])),
    );
    let card = card(&said);
    assert_eq!(card.action, DraftAction::MoneyLentPerson);
    assert_eq!(card.then, Some(DraftAction::MoneyLent));
    let queued = card.queued.as_ref().expect("the loan that waits");
    assert_eq!(queued.len(), 1);
    assert!(
        queued[0]
            .fields
            .iter()
            .any(|f| f.key == "amount" && f.text == "5000"),
        "{queued:#?}"
    );
}

#[test]
fn an_old_balance_or_a_return_is_never_a_new_loan() {
    let books = Books::new();
    for message in [
        "udhar wala naya banda rafiq banao us ki taraf 5000 baki hain",
        "naya udhar wala banda rafiq add karo pichle mahine 5000 diye the",
    ] {
        let said = books.ask(
            message,
            prepare(json!([frame(
                "rafiq",
                "q.n1",
                "none",
                "udhar_person",
                "",
                words(&[])
            )])),
        );
        assert!(
            said.reply
                .draft
                .as_ref()
                .is_none_or(|d| d.action != DraftAction::MoneyLent && d.then.is_none()),
            "{message}: {:#?}",
            said.reply.draft
        );
    }
}

#[test]
fn the_two_sides_said_at_once_are_asked() {
    let books = Books::new();
    for message in [
        "naya gahak ali ka khata banao 50k jama banam",
        "naya gahak ali ka khata banao 50k us ne dene hain hum ne dene hain",
    ] {
        let said = books.ask(
            message,
            prepare(json!([frame(
                "ali",
                "q.n1",
                "none",
                "account",
                "buyer",
                words(&[])
            )])),
        );
        let card = card(&said);
        assert_eq!(asked(card), ["opening_side"], "{message}");
        assert_eq!(text(card, "opening_amount"), "50000", "{message}");
    }
    // "us ne dene hain": he owes, whatever his role.
    let said = books.ask(
        "naya beopari ali ka khata banao 50k us ne dene hain",
        prepare(json!([frame(
            "ali",
            "q.n1",
            "none",
            "account",
            "seller",
            words(&[])
        )])),
    );
    assert_eq!(text(card(&said), "opening_side"), "dr");
}

#[test]
fn the_saved_opening_has_the_side_of_the_card() {
    let books = Books::new();
    for (message, role, kind, sign) in [
        (
            "naya gahak zahid ka khata banao 50k",
            "buyer",
            AccountType::Buyer,
            1,
        ),
        (
            "naya beopari zahid ka khata banao 50k",
            "seller",
            AccountType::Seller,
            -1,
        ),
    ] {
        let (_dir, env, owner) = fixture::copy(&books.master);
        let said = books.ask(
            message,
            prepare(json!([frame(
                "zahid",
                "q.n1",
                "none",
                "account",
                role,
                words(&[])
            )])),
        );
        let card = card(&said);
        let amount = text(card, "opening_amount").to_owned();
        let (dr, cr) = match text(card, "opening_side") {
            "dr" => (amount, String::new()),
            _ => (String::new(), amount),
        };
        let input: AccountInput = serde_json::from_value(json!({
            "id": null, "version": null, "account_type": kind, "control_id": null, "code": "",
            "name_ur": text(card, "name_ur"), "name_en": text(card, "name_en"),
            "confirmed_rules_words": [], "father_or_firm_ur": "", "father_or_firm_en": "",
            "city_id": null, "adda_id": null, "phone1": "", "phone2": "", "address": "",
            "linked_account_id": null, "opening_date": "11-12-2026", "opening_dr": dr,
            "opening_cr": cr, "opening_is_advance": false, "credit_allowed": true,
            "credit_limit": "", "default_marka_id": null, "collector_staff_id": null,
            "is_active": true, "note": "", "tag": ""
        }))
        .expect("the screen's input");
        let saved = accounts::save(&env.ctx, &owner, &input).expect("saved");
        let row = accounts::get(&env.ctx, saved.id).expect("the account");
        let balance = serde_json::to_value(row.balance).expect("a balance");
        let side = if sign > 0 { "dr" } else { "cr" };
        assert_eq!(
            balance,
            json!({"amount_paisa": 5_000_000, "side": side}),
            "{message}"
        );
    }
}

/// The app's own accounts, as their names would show in a reply.
const APP_ACCOUNTS: [&str; 3] = ["Cash Buyer", "Apna Maal", "Pukhta Khata ("];

#[test]
fn a_voucher_never_offers_one_of_the_apps_own_accounts() {
    let books = Books::new();
    for name in ["bashir", "cash", "naqdi mandi", "apna maal", "pukhta khata"] {
        for (rest, kind, direction) in [
            ("ko 5000 peshgi", "peshgi", "none"),
            ("se 5000 wasooli", "wasooli", "none"),
            ("ko 5000 adaigi", "adaigi", "none"),
            ("5000 add", "", "add"),
        ] {
            let message = format!("{name} {rest}");
            let said = books.ask(
                &message,
                prepare(json!([frame(
                    name,
                    "q.n1",
                    direction,
                    kind,
                    "",
                    words(&[])
                )])),
            );
            let shown = format!("{:?}", said.reply);
            for account in APP_ACCOUNTS {
                assert!(!shown.contains(account), "{message}: {shown}");
            }
        }
    }
    // Typed into the party box of an open card.
    let tool = prepare(json!([frame(
        "",
        "q.n1",
        "none",
        "wasooli",
        "",
        words(&[])
    )]));
    on_its_card(&books, "5000 wasooli", tool, |deps, reply, id| {
        for typed in ["cash", "naqdi", "bashir", "pukhta"] {
            let Ok(answered) =
                engine::answer(deps, &box_answer(reply, id, "party", Some(typed), None))
            else {
                continue;
            };
            let shown = format!("{answered:?}");
            for account in APP_ACCOUNTS {
                assert!(!shown.contains(account), "{typed}: {shown}");
            }
        }
    });
}

/// The message on a copy of the books, then what is done on its card. The card's boxes are answered
/// as the panel answers them.
fn on_its_card(
    books: &Books,
    message: &str,
    tool: (&'static str, Value),
    act: impl FnOnce(&Deps<'_>, &AskReply, &str),
) {
    on_its_card_after(books, "", message, tool, act);
}

/// As [`on_its_card`], on books that have first been set up as the gate names it (`open_trip_goods`).
fn on_its_card_after(
    books: &Books,
    setup: &str,
    message: &str,
    tool: (&'static str, Value),
    act: impl FnOnce(&Deps<'_>, &AskReply, &str),
) {
    let (_dir, env, owner) = fixture::copy(&books.master);
    fixture::apply_setup(&env, &owner, &books.master.ids, setup);
    assistant::set_config(&env.ctx, &owner, true, DEFAULT_MODEL, true).expect("on");
    let runtime = Runtime::new(Arc::new(MemoryKeyStore::with_key("not-a-key-only-a-test")));
    let client = Saved {
        tool: (tool.0, tool.1.to_string()),
        calls: AtomicUsize::new(0),
    };
    let emit = |_step| {};
    let deps = Deps {
        ctx: &env.ctx,
        actor: &owner,
        runtime: &runtime,
        client: &client,
        emit: &emit,
        backup: BackupFacts {
            cloud_on: false,
            cloud_age_hours: None,
        },
    };
    let reply = run::ask(
        &deps,
        &AssistantAskInput {
            text: message.to_owned(),
            conversation_id: None,
        },
    )
    .expect("an answer");
    let draft_id = reply
        .draft
        .as_ref()
        .unwrap_or_else(|| panic!("no card: {reply:?}"))
        .draft_id
        .clone();
    act(&deps, &reply, &draft_id);
}

fn box_answer(
    reply: &AskReply,
    draft_id: &str,
    key: &str,
    typed: Option<&str>,
    choice: Option<&str>,
) -> AssistantDraftAnswerInput {
    AssistantDraftAnswerInput {
        conversation_id: reply.conversation_id.clone(),
        draft_id: draft_id.to_owned(),
        key: key.to_owned(),
        text: typed.map(str::to_owned),
        choice: choice.map(str::to_owned),
    }
}

#[test]
fn fruit_from_our_shop_with_nothing_in_stock_says_why() {
    let books = Books::new();
    let tool = prepare(json!([frame(
        "",
        "",
        "none",
        "phal",
        "",
        words(&[("for", "guests"), ("item", "kela"), ("packing", "peti")])
    )]));
    on_its_card(
        &books,
        "mehmanon ke liye 1 peti kela",
        tool,
        |deps, reply, id| {
            let answered =
                engine::answer(deps, &box_answer(reply, id, "source", None, Some("shop")))
                    .expect("answered");
            let card = answered.draft.expect("the card stays");
            assert!(
                format!("{:?}", card.warnings).contains("ErrNothingToSell"),
                "{card:#?}"
            );
            // Our shop has nothing: no lot is asked, and "our shop" is not offered.
            assert!(!card.missing.iter().any(|key| key == "lot"), "{card:#?}");
            let source = card
                .questions
                .iter()
                .find(|question| question.key == "source")
                .unwrap_or_else(|| panic!("the source is asked: {card:#?}"));
            assert!(
                source.choices.iter().all(|choice| choice.value != "shop"),
                "{source:#?}"
            );
        },
    );
}

#[test]
fn a_typed_amount_that_cannot_be_taken_says_why() {
    let books = Books::new();
    let tool = prepare(json!([frame(
        "faisal",
        "",
        "none",
        "adaigi",
        "",
        words(&[])
    )]));
    on_its_card(&books, "faisal ki adaigi", tool, |deps, reply, id| {
        for (typed, code) in [
            ("0", "ErrMustBeMoreThanZero"),
            ("-5", "ErrNegative"),
            ("10.5", "ErrDecimalsNotAllowed"),
            ("abc", "ErrNotANumber"),
        ] {
            let error = engine::answer(deps, &box_answer(reply, id, "amount", Some(typed), None))
                .expect_err("refused");
            assert!(format!("{error:?}").contains(code), "{typed}: {error:?}");
        }
    });
}

/// The whole balance said in no sure form never gives a figure, not even the number beside it:
/// "pura baqaya minus 500" is not 500. The box refuses and the card keeps no amount.
#[test]
fn the_whole_balance_in_no_sure_form_never_fills_the_amount_box() {
    let books = Books::new();
    let tool = prepare(json!([frame(
        "faisal",
        "",
        "none",
        "adaigi",
        "",
        words(&[])
    )]));
    on_its_card(&books, "faisal ki adaigi", tool, |deps, reply, id| {
        for typed in [
            "pura baqaya minus 500",
            "aadha baqaya",
            "pura baqaya ka teesra hissa",
            "pura baqaya 500 kam",
            "purana bill minus 500",
        ] {
            let result = engine::answer(deps, &box_answer(reply, id, "amount", Some(typed), None));
            assert!(
                result.is_err(),
                "{typed} was read: {:?}",
                result.ok().and_then(|r| r.draft)
            );
        }
    });
}

#[test]
fn a_typed_amount_over_the_limit_keeps_the_card() {
    let books = Books::new();
    let tool = prepare(json!([frame(
        "faisal",
        "",
        "none",
        "adaigi",
        "",
        words(&[])
    )]));
    on_its_card(&books, "faisal ki adaigi", tool, |deps, reply, id| {
        let over = box_answer(reply, id, "amount", Some("60000000"), None);
        let error = engine::answer(deps, &over).expect_err("refused");
        assert!(
            format!("{error:?}").contains("ErrAssistantAmountAboveLimit"),
            "{error:?}"
        );
        // The card is still open: he types a new amount.
        let answered = engine::answer(deps, &box_answer(reply, id, "amount", Some("5000"), None))
            .expect("answered");
        let card = answered.draft.expect("the card stays");
        assert_eq!(text(&card, "amount"), "5000", "{card:#?}");
        assert!(card.missing.is_empty(), "{card:#?}");
    });
}

#[test]
fn a_list_row_over_the_limit_is_refused_under_its_box() {
    let books = Books::new();
    let tool = prepare(json!([
        frame("faisal", "", "none", "adaigi", "", words(&[])),
        frame("haroon", "q.n1", "none", "wasooli", "", words(&[])),
    ]));
    let (_dir, env, owner) = fixture::copy(&books.master);
    assistant::set_config(&env.ctx, &owner, true, DEFAULT_MODEL, true).expect("on");
    let runtime = Runtime::new(Arc::new(MemoryKeyStore::with_key("not-a-key-only-a-test")));
    let client = Saved {
        tool: (tool.0, tool.1.to_string()),
        calls: AtomicUsize::new(0),
    };
    let emit = |_step| {};
    let deps = Deps {
        ctx: &env.ctx,
        actor: &owner,
        runtime: &runtime,
        client: &client,
        emit: &emit,
        backup: BackupFacts {
            cloud_on: false,
            cloud_age_hours: None,
        },
    };
    let reply = run::ask(
        &deps,
        &AssistantAskInput {
            text: "faisal ki adaigi aur haroon se 500 wasooli".to_owned(),
            conversation_id: None,
        },
    )
    .expect("an answer");
    let list = reply
        .list
        .as_ref()
        .unwrap_or_else(|| panic!("no list: {reply:?}"));
    let id = list.rows[0].card.draft_id.clone();
    let over = box_answer(&reply, &id, "amount", Some("60000000"), None);
    let error = engine::answer(&deps, &over).expect_err("refused");
    assert!(
        format!("{error:?}").contains("ErrAssistantAmountAboveLimit"),
        "{error:?}"
    );
    let answered = engine::answer(&deps, &box_answer(&reply, &id, "amount", Some("700"), None))
        .expect("answered");
    let list = answered.list.expect("the list stays");
    assert_eq!(list.rows.len(), 2, "{list:#?}");
    assert_eq!(list.rows[0].amount, Some(70_000), "{list:#?}");
}

#[test]
fn a_garden_with_nothing_left_to_sell_is_refused_with_the_reason() {
    let books = Books::new();
    let mut said = frame(
        "bagh wala",
        "",
        "none",
        "bagh",
        "",
        words(&[("qty", "q.n1"), ("amount", "q.n2")]),
    );
    said["step"] = json!("sale");
    let said = books.ask(
        "bagh wala maal mandi mein bech diya 5 peti 6000",
        prepare(json!([said])),
    );
    let shown = format!("{:?}", said.reply);
    assert!(said.reply.draft.is_none(), "{shown}");
    assert!(shown.contains("ErrNothingToSell"), "{shown}");
}

#[test]
fn leave_that_one_takes_a_row_off_the_list() {
    let books = Books::new();
    for leave in ["haroon wali rehne do", "haroon wali chhor do"] {
        let said = books.chat([
            (
                "faisal ko 900 adaigi aur haroon se 500 wasooli",
                prepare(json!([
                    frame("faisal", "q.n1", "none", "adaigi", "", words(&[])),
                    frame("haroon", "q.n2", "none", "wasooli", "", words(&[])),
                ])),
            ),
            (leave, prepare(json!([]))),
        ]);
        let list = said
            .reply
            .list
            .as_ref()
            .unwrap_or_else(|| panic!("{leave}: no list: {:?}", said.reply));
        assert_eq!(list.rows.len(), 1, "{leave}: {list:#?}");
    }
}

#[test]
fn a_payment_to_a_head_of_expense_is_a_shop_expense() {
    let books = Books::new();
    for (message, who) in [
        ("bijli bill 12,500/- ada kiya", "bijli bill"),
        ("bijli 12500 ada kiye", "bijli"),
        ("bijli ki adaigi 5000", "bijli"),
    ] {
        // The model leaves the kind empty, or says adaigi itself.
        for kind in ["", "adaigi"] {
            let said = books.ask(
                message,
                prepare(json!([frame(who, "q.n1", "gave", kind, "", words(&[]))])),
            );
            let card = card(&said);
            assert_eq!(card.action, DraftAction::ShopExpense, "{message} {kind}");
            assert_eq!(text(card, "head"), books.head("Bijli"), "{message} {kind}");
        }
    }
    // A seller stays an ادائیگی, and a payable کھاتہ keeps its own card.
    for (message, who, action) in [
        ("ehsan ko 5000 ada kiye", "ehsan", DraftAction::Payment),
        (
            "kiraya khata 5000 ada kro",
            "kiraya khata",
            DraftAction::PayableKhataPayment,
        ),
    ] {
        let said = books.ask(
            message,
            prepare(json!([frame(who, "q.n1", "gave", "", "", words(&[]))])),
        );
        assert_eq!(card(&said).action, action, "{message}");
    }
}

/// A second garden with mango set aside for another shop. Its key as a card holds it.
fn garden_with_goods(books: &Books, ctx: &Context, owner: &Actor) -> String {
    let ids = &books.master.ids;
    let mut words_said: Vec<String> = Vec::new();
    let garden = loop {
        let input = GardenInput {
            name_ur: "شاہ پور باغ".into(),
            name_en: "Shahpur Bagh".into(),
            confirmed_rules_words: words_said.clone(),
            date: "11-12-2026".into(),
            item_id: Some(ids.items["Mango"]),
            item_ids: Vec::new(),
            rent: "100,000".into(),
            season_end: None,
            note: None,
            partners: ids
                .partners
                .iter()
                .map(|partner| VenturePartnerInput {
                    partner_id: *partner,
                    share: "50".into(),
                    source: MoneySource::Shop,
                })
                .collect(),
            paid_now: None,
            paid_now_reason: None,
            parts: Vec::new(),
            confirm_cash_below_zero: true,
        };
        match gardens::create(ctx, owner, &input) {
            Ok(created) => break created.row.id,
            Err(ServiceError::Rejected(items))
                if items
                    .iter()
                    .all(|i| i.code == ErrorCode::ErrSpellingUnconfirmed) =>
            {
                for item in &items {
                    if let Some(ErrorValue::Text(text)) = item.values.get("words") {
                        words_said.extend(text.split(' ').map(str::to_owned));
                    }
                }
            }
            Err(other) => panic!("garden: {other:?}"),
        }
    };
    gardens::arrivals::entry_save(
        ctx,
        owner,
        &ArrivalEntryInput {
            garden_id: Some(garden),
            date: "11-12-2026".into(),
            sell_date: None,
            lines: vec![ArrivalLineInput {
                key: "1".into(),
                item_id: Some(ids.items["Mango"]),
                packing_id: Some(ids.packings["peti"]),
                qty: "30".into(),
                weight: None,
                note: None,
                other_qty: Some("30".into()),
                shop_name: Some("بشیر".into()),
            }],
        },
    )
    .expect("goods arrived");
    format!("g{garden}")
}

#[test]
fn a_garden_with_nothing_left_offers_the_gardens_that_have_goods() {
    let books = Books::new();
    let (_dir, env, owner) = fixture::copy(&books.master);
    assistant::set_config(&env.ctx, &owner, true, DEFAULT_MODEL, true).expect("on");
    let other = garden_with_goods(&books, &env.ctx, &owner);
    let runtime = Runtime::new(Arc::new(MemoryKeyStore::with_key("not-a-key-only-a-test")));
    let mut said = frame(
        "pump bagh",
        "",
        "none",
        "bagh",
        "",
        words(&[("qty", "q.n1"), ("amount", "q.n2")]),
    );
    said["step"] = json!("sale");
    let tool = prepare(json!([said]));
    let client = Saved {
        tool: (tool.0, tool.1.to_string()),
        calls: AtomicUsize::new(0),
    };
    let emit = |_step| {};
    let deps = Deps {
        ctx: &env.ctx,
        actor: &owner,
        runtime: &runtime,
        client: &client,
        emit: &emit,
        backup: BackupFacts {
            cloud_on: false,
            cloud_age_hours: None,
        },
    };
    let reply = run::ask(
        &deps,
        &AssistantAskInput {
            text: "pump bagh ka maal mandi mein bech diya 5 peti 6000".to_owned(),
            conversation_id: None,
        },
    )
    .expect("an answer");
    let card = reply
        .draft
        .as_ref()
        .unwrap_or_else(|| panic!("no card: {reply:?}"));
    assert_eq!(card.action, DraftAction::GardenOtherSale, "{card:#?}");
    assert!(
        format!("{:?}", card.warnings).contains("ErrNothingToSell"),
        "{card:#?}"
    );
    assert!(
        !card.missing.iter().any(|key| key == "arrival"),
        "{card:#?}"
    );
    let garden = card
        .questions
        .iter()
        .find(|question| question.key == "garden")
        .unwrap_or_else(|| panic!("the garden is asked: {card:#?}"));
    let offered: Vec<&str> = garden.choices.iter().map(|c| c.value.as_str()).collect();
    assert_eq!(offered, [other.as_str()], "{card:#?}");
    let draft_id = card.draft_id.clone();
    let picked = engine::answer(
        &deps,
        &box_answer(&reply, &draft_id, "garden", None, Some(&other)),
    )
    .expect("picked");
    let card = picked.draft.expect("the card stays");
    assert_eq!(text(&card, "garden"), other, "{card:#?}");
    // For this round the total of "5 peti 6000" is asked: the app does not know the name before
    // "bagh" yet (the strict rule), so only the amount is missing. The next step (names from his
    // books) makes the total fill again, and then nothing is missing here.
    assert_eq!(card.missing, ["amount"], "{card:#?}");
    let typed = engine::answer(
        &deps,
        &box_answer(&reply, &draft_id, "amount", Some("6000"), None),
    )
    .expect("typed");
    let card = typed.draft.expect("the card stays");
    assert_eq!(text(&card, "amount"), "6000", "{card:#?}");
    assert!(card.missing.is_empty(), "{card:#?}");
}

/// The preview of the screen for the entry a card saves, with this account: the save's own rule.
fn refuses_the_account(ctx: &Context, action: DraftAction, id: i64) -> Option<String> {
    let date = "11-12-2026";
    let entry = match action {
        DraftAction::Receipt => json!({
            "type": "receipt", "date": date, "account_id": id, "amount": "1", "narration": ""
        }),
        DraftAction::Payment => json!({
            "type": "payment", "date": date, "account_id": id, "amount": "1", "reason": "",
            "narration": ""
        }),
        DraftAction::Advance => json!({
            "type": "advance", "date": date, "seller_account_id": id, "amount": "1",
            "expected_goods": "", "narration": ""
        }),
        _ => return None,
    };
    let input: VoucherPreviewInput =
        serde_json::from_value(json!({ "entry": entry })).expect("a preview input");
    let preview = vouchers::preview(ctx, &input).expect("previewed");
    preview
        .errors
        .iter()
        .find(|error| {
            error.field.ends_with("account_id") || error.field.ends_with("account_id.name")
        })
        .map(|error| format!("{:?}", error.code))
}

/// Every account key the reply offers for a voucher: the party it filled and the choices it asks.
fn offered_parties(reply: &AskReply) -> Vec<(DraftAction, i64)> {
    let cards = reply.draft.iter().chain(
        reply
            .list
            .iter()
            .flat_map(|list| list.rows.iter().map(|row| &row.card)),
    );
    let mut offered = Vec::new();
    for card in cards {
        let filled = card
            .fields
            .iter()
            .filter(|field| field.key == "party")
            .map(|field| field.text.as_str());
        let asked = card
            .questions
            .iter()
            .filter(|question| question.key == "party")
            .flat_map(|question| question.choices.iter().map(|c| c.value.as_str()));
        for key in filled.chain(asked) {
            if let Some(id) = key.strip_prefix('a').and_then(|id| id.parse().ok()) {
                offered.push((card.action, id));
            }
        }
    }
    offered
}

/// Every account of the books is named to every voucher: whatever is offered, the save accepts it.
/// A new account of the app, under any code, is caught here.
#[test]
fn every_party_a_voucher_offers_is_one_its_save_accepts() {
    let books = Books::his();
    let (_dir, env, owner) = fixture::copy(&books.master);
    assistant::set_config(&env.ctx, &owner, true, DEFAULT_MODEL, true).expect("on");
    let all: Vec<_> = (1..=400)
        .filter_map(|id| accounts::get(&env.ctx, id).ok())
        .collect();
    // The app's own ones of the seed are among them: the cash buyer (03040000), our goods
    // (030119998) and the چکتا کھاتہ (0030). None of them is ever offered, whatever its code is.
    let own: Vec<i64> = all
        .iter()
        .filter(|a| {
            a.is_chukta_khata
                || (a.is_system
                    && matches!(a.account_type, AccountType::Buyer | AccountType::Seller))
        })
        .map(|a| a.id)
        .collect();
    assert!(all.iter().any(|a| a.is_chukta_khata), "no chukta khata");
    assert!(
        own.len() >= 3,
        "only {} of the app's own accounts",
        own.len()
    );
    let mut names: Vec<String> = Vec::new();
    for account in &all {
        names.push(account.name_en.clone());
        if account.is_system {
            names.push(account.name_ur.clone());
            // A name typed a little wrong is offered as a close name.
            let mut near = account.name_en.clone();
            near.pop();
            names.push(near);
        }
    }
    names.extend(
        [
            "cash",
            "chukta",
            "chukta khata",
            "pukhta khata",
            "apna maal",
        ]
        .map(str::to_owned),
    );
    let mut checked = 0;
    let mut refused = Vec::new();
    // One runtime for all of it, so that each draft has its own id.
    let runtime = Runtime::new(Arc::new(MemoryKeyStore::with_key("not-a-key-only-a-test")));
    for name in &names {
        for (rest, kind) in [
            ("se 5000 wasooli", "wasooli"),
            ("ko 5000 adaigi", "adaigi"),
            ("ko 5000 peshgi", "peshgi"),
        ] {
            let tool = prepare(json!([frame(name, "q.n1", "none", kind, "", words(&[]))]));
            let client = Saved {
                tool: (tool.0, tool.1.to_string()),
                calls: AtomicUsize::new(0),
            };
            let emit = |_step| {};
            let deps = Deps {
                ctx: &env.ctx,
                actor: &owner,
                runtime: &runtime,
                client: &client,
                emit: &emit,
                backup: BackupFacts {
                    cloud_on: false,
                    cloud_age_hours: None,
                },
            };
            let message = format!("{name} {rest}");
            let reply = run::ask(
                &deps,
                &AssistantAskInput {
                    text: message.clone(),
                    conversation_id: None,
                },
            )
            .unwrap_or_else(|error| panic!("{message}: {error:?}"));
            for (action, id) in offered_parties(&reply) {
                checked += 1;
                assert!(
                    !own.contains(&id),
                    "{message}: {action:?} offers one of the app's own accounts ({id})"
                );
                if let Some(code) = refuses_the_account(&env.ctx, action, id) {
                    refused.push(format!("{message}: {action:?} account {id} {code}"));
                }
            }
        }
    }
    assert!(checked > 50, "only {checked} offers were checked");
    assert!(refused.is_empty(), "{refused:#?}");
}

/// After the button "our shop" was refused for having no stock, a message in the chat answers the
/// box that is asked now (the source), not another one: "dusri dukan se" is read, and "apni dukan
/// se" is refused with its reason again.
#[test]
fn a_typed_answer_after_a_no_stock_card_is_read_or_refused_with_the_reason() {
    let books = Books::new();
    let tool = prepare(json!([frame(
        "",
        "",
        "none",
        "phal",
        "",
        words(&[("for", "guests"), ("item", "kela"), ("packing", "peti")])
    )]));
    for (typed, source, refused) in [
        ("apni dukan se", "", true),
        ("dusri dukan se", "other_shop", false),
    ] {
        on_its_card(
            &books,
            "mehmanon ke liye 1 peti kela",
            tool.clone(),
            |deps, reply, id| {
                let first =
                    engine::answer(deps, &box_answer(reply, id, "source", None, Some("shop")))
                        .expect("answered");
                let shown = first.draft.expect("the card stays");
                assert!(
                    format!("{:?}", shown.warnings).contains("ErrNothingToSell"),
                    "{shown:#?}"
                );
                let said = run::ask(
                    deps,
                    &AssistantAskInput {
                        text: typed.to_owned(),
                        conversation_id: Some(reply.conversation_id.clone()),
                    },
                )
                .expect("an answer");
                let card = said
                    .draft
                    .unwrap_or_else(|| panic!("{typed}: no card: {:?}", said.outcome));
                let boxed = card
                    .fields
                    .iter()
                    .find(|field| field.key == "source")
                    .map(|field| field.text.clone())
                    .unwrap_or_default();
                assert_eq!(boxed, source, "{typed}: {card:#?}");
                assert_eq!(
                    format!("{:?}", card.warnings).contains("ErrNothingToSell"),
                    refused,
                    "{typed}: {card:#?}"
                );
            },
        );
    }
}

/// A freight he said that the app could not read ("kiraya 50 fi peti" is per packing, no total) is
/// asked, and the mark ends when he answers: a figure fills it, and 0 is no freight. A mark that
/// never ended would lock the save.
#[test]
fn an_asked_freight_is_not_asked_again_once_he_answers() {
    let books = Books::new();
    let tool = prepare(json!([{
        "who": "", "amount": "", "direction": "none", "kind": "safar", "step": "purchase",
        "role": "", "date": "", "entry": "",
        "words": words(&[("item", "saib"), ("qty", "q.n1"), ("rate", "q.n2")])
    }]));
    for (typed, kept) in [("4500", "4500"), ("0", "0")] {
        on_its_card_after(
            &books,
            "open_trip_goods",
            "safar pe 30 peti saib 900 rate kharide, kiraya 50 fi peti",
            tool.clone(),
            |deps, reply, id| {
                let asked = reply.draft.as_ref().expect("the card");
                assert!(
                    asked.missing.iter().any(|key| key == "l1_freight"),
                    "the freight is asked first: {asked:#?}"
                );
                let answered = engine::answer(
                    deps,
                    &box_answer(reply, id, "l1_freight", Some(typed), None),
                )
                .unwrap_or_else(|error| panic!("{typed} refused: {error:?}"));
                let card = answered.draft.expect("the card");
                assert_eq!(text(&card, "l1_freight"), kept, "{typed}: {card:#?}");
                assert!(
                    !card.missing.iter().any(|key| key == "l1_freight"),
                    "{typed}: asked again: {card:#?}"
                );
                assert!(
                    card.questions.iter().all(|q| q.key != "l1_freight"),
                    "{typed}: a question stays: {card:#?}"
                );
            },
        );
    }
}

/// The boxes an answer is read into, for the money boxes in the box and in the chat: one plain
/// amount is taken, with nothing but words of money and numbers, the box's own name and the polite
/// words. Anything else may be the price of one ("50 fi peti"), never the whole amount: the box
/// refuses, keeps what it had and asks again.
const GOOD_AMOUNTS: [(&str, &str); 14] = [
    ("Rs 4500", "4500"),
    ("2 hazar", "2000"),
    ("4.5 hazar", "4500"),
    ("4500", "4500"),
    ("4,500", "4500"),
    ("45 sau", "4500"),
    ("4 hazar 5 sau", "4500"),
    ("25 hazar 500", "25500"),
    ("4500 rupay", "4500"),
    ("rs. 4500", "4500"),
    ("4500/-", "4500"),
    ("4500 kar do", "4500"),
    ("4500 rupay likho", "4500"),
    ("do hazar paintees sau", "5500"),
];
const BAD_AMOUNTS: [&str; 17] = [
    "150 har peti",
    "aadha 3000",
    "30*50",
    "1500+0",
    "4500 aur 200",
    "50 fi peti",
    "150 per peti",
    "150/peti",
    "@150",
    "2 trolley",
    "kiraya 50 fi peti",
    "faisal 4500",
    "4500 peti",
    "har peti ka 150",
    "150 ek peti ka",
    "5 log 4500",
    "teen peti 150",
];

#[test]
fn an_amount_box_takes_only_one_plain_amount() {
    let books = Books::new();
    let tool = prepare(json!([frame(
        "faisal",
        "",
        "none",
        "adaigi",
        "",
        words(&[])
    )]));
    on_its_card(&books, "faisal ki adaigi", tool, |deps, reply, id| {
        for (typed, amount) in GOOD_AMOUNTS {
            let card = engine::answer(deps, &box_answer(reply, id, "amount", Some(typed), None))
                .unwrap_or_else(|error| panic!("{typed} refused: {error:?}"))
                .draft
                .expect("the card");
            assert_eq!(text(&card, "amount"), amount, "{typed}");
        }
        // Every refusal keeps the amount the last good answer gave.
        for typed in BAD_AMOUNTS {
            let result = engine::answer(deps, &box_answer(reply, id, "amount", Some(typed), None));
            assert!(
                result.is_err(),
                "{typed} was read: {:?}",
                result
                    .ok()
                    .and_then(|r| r.draft)
                    .map(|c| text(&c, "amount").to_owned())
            );
        }
    });
}

#[test]
fn a_freight_box_takes_its_own_name_and_one_plain_amount() {
    let books = Books::new();
    let tool = prepare(json!([{
        "who": "", "amount": "", "direction": "none", "kind": "safar", "step": "purchase",
        "role": "", "date": "", "entry": "",
        "words": words(&[("item", "saib"), ("qty", "q.n1"), ("rate", "q.n2")])
    }]));
    on_its_card_after(
        &books,
        "open_trip_goods",
        "safar pe 30 peti saib 900 rate kharide, kiraya 50 fi peti",
        tool,
        |deps, reply, id| {
            for typed in BAD_AMOUNTS {
                let result = engine::answer(
                    deps,
                    &box_answer(reply, id, "l1_freight", Some(typed), None),
                );
                assert!(
                    result.is_err(),
                    "{typed} was read: {:?}",
                    result
                        .ok()
                        .and_then(|r| r.draft)
                        .map(|c| text(&c, "l1_freight").to_owned())
                );
            }
            for (typed, amount) in GOOD_AMOUNTS.iter().chain(&[("kiraya 4500", "4500")]) {
                let card = engine::answer(
                    deps,
                    &box_answer(reply, id, "l1_freight", Some(typed), None),
                )
                .unwrap_or_else(|error| panic!("{typed} refused: {error:?}"))
                .draft
                .expect("the card");
                assert_eq!(text(&card, "l1_freight"), *amount, "{typed}");
            }
        },
    );
}

#[test]
fn in_the_chat_a_price_of_one_is_no_amount_and_a_plain_one_is() {
    let books = Books::new();
    let tool = prepare(json!([frame(
        "faisal",
        "",
        "none",
        "adaigi",
        "",
        words(&[])
    )]));
    for (typed, filled) in [
        ("4500 kar do", Some("4500")),
        ("45 sau rupay", Some("4500")),
        ("150 per peti", None),
        ("50 fi peti", None),
        ("2 trolley", None),
    ] {
        on_its_card(
            &books,
            "faisal ki adaigi",
            tool.clone(),
            |deps, reply, _| {
                let said = run::ask(
                    deps,
                    &AssistantAskInput {
                        text: typed.to_owned(),
                        conversation_id: Some(reply.conversation_id.clone()),
                    },
                )
                .expect("an answer");
                let amount = said
                    .draft
                    .as_ref()
                    .map(|card| text(card, "amount").to_owned())
                    .unwrap_or_default();
                assert_eq!(
                    (!amount.is_empty()).then_some(amount.as_str()),
                    filled,
                    "{typed}: {said:#?}"
                );
            },
        );
    }
}

/// BK-A02 and RU-M18: "Ans" is two records, the buyer and the الگ کھاتہ. A loose word ("jama", "add")
/// names no kind, so the card asks which one, and the pick sets the kind: the buyer stays a پیشگی,
/// the khata turns the card into the one that asks its type, with the amount kept.
#[test]
fn a_name_of_two_records_under_a_loose_word_asks_which_one() {
    let books = Books::new();
    let ask = |message: &str, frames: Value| books.ask(message, prepare(frames));
    let said = ask(
        "ans ke khate mein 5000 jama",
        json!([frame("ans", "q.n1", "add", "", "", words(&[]))]),
    );
    let first = card(&said);
    assert_eq!(first.action, DraftAction::Advance, "{first:#?}");
    assert_eq!(text(first, "party"), "", "{first:#?}");
    assert_eq!(text(first, "amount"), "5000", "{first:#?}");
    let which: Vec<&str> = first
        .questions
        .iter()
        .filter(|q| q.key == "party")
        .flat_map(|q| q.choices.iter().map(|c| c.value.as_str()))
        .collect();
    let buyer = books.party("0022");
    let khata = format!("a{}", books.master.ids.accounts["khata"]);
    assert_eq!(which, [buyer.as_str(), khata.as_str()], "{first:#?}");

    // RU-M18: the first of two lines asks which, the second (Mani) is a ready پیشگی.
    let said = ask(
        "ans ki 10k or mani ki 20k add krdo",
        json!([
            frame("ans", "q.n1", "add", "", "", words(&[])),
            frame("mani", "q.n2", "add", "", "", words(&[]))
        ]),
    );
    let rows = &said.reply.list.as_ref().expect("a list").rows;
    assert_eq!(rows.len(), 2);
    assert_eq!(text(&rows[0].card, "party"), "", "{:#?}", rows[0].card);
    assert!(
        rows[0].card.questions.iter().any(|q| q.key == "party"),
        "{:#?}",
        rows[0].card
    );
    assert_eq!(text(&rows[1].card, "party"), books.party("0020"));

    // His own word for the kind ("peshgi") takes the khata off the list: the card is the buyer's.
    for (kind, direction) in [("peshgi", "gave"), ("peshgi", "none"), ("", "none")] {
        let said = ask(
            "ans ko 5000 peshgi do",
            json!([frame("ans", "q.n1", direction, kind, "", words(&[]))]),
        );
        let shown = card(&said);
        assert_eq!(
            shown.action,
            DraftAction::Advance,
            "{kind}/{direction}: {shown:#?}"
        );
        assert_eq!(
            text(shown, "party"),
            buyer,
            "{kind}/{direction}: {shown:#?}"
        );
        assert!(asked(shown).is_empty(), "{kind}/{direction}: {shown:#?}");
    }

    // The pick sets the kind.
    let tool = prepare(json!([frame("ans", "q.n1", "add", "", "", words(&[]))]));
    for (pick, action) in [
        (buyer.clone(), DraftAction::Advance),
        (khata, DraftAction::Entry),
    ] {
        on_its_card(
            &books,
            "ans ke khate mein 5000 jama",
            tool.clone(),
            |deps, reply, id| {
                let card = engine::answer(deps, &box_answer(reply, id, "party", None, Some(&pick)))
                    .expect("answered")
                    .draft
                    .expect("the card");
                assert_eq!(card.action, action, "{pick}: {card:#?}");
                assert_eq!(text(&card, "party"), pick, "{pick}: {card:#?}");
                assert_eq!(text(&card, "amount"), "5000", "{pick}: {card:#?}");
                if action == DraftAction::Entry {
                    let types: Vec<&str> = card
                        .questions
                        .iter()
                        .filter(|q| q.key == "type")
                        .flat_map(|q| q.choices.iter().map(|c| c.value.as_str()))
                        .collect();
                    assert_eq!(types, ["khata_out", "khata_in"], "{card:#?}");
                }
            },
        );
    }
}

/// The twin of the rule test: every name that belongs to two people, said with a loose word, never
/// makes a ready card for one of them, whatever kind and direction the model sends with it. His own
/// word for the kind ("peshgi") is the only thing that takes the other person off the list.
#[test]
fn a_loose_message_with_a_name_of_two_people_never_picks_one() {
    let books = Books::new();
    let mut checked = 0;
    let mut silent = Vec::new();
    for name in ["ans", "adnan"] {
        for message in [
            format!("{name} ke khate mein 5000 jama"),
            format!("{name} ki 5000 add krdo"),
            format!("{name} ka 5000 daal do"),
        ] {
            for kind in [
                "",
                "peshgi",
                "wasooli",
                "adaigi",
                "kharcha",
                "udhar",
                "alag_khata",
            ] {
                // Money that came in ("took") is a وصولی on the buyer's own side: BK-W05 and RU-U04 expect
                // the card for the buyer, so it is not a two-people question.
                for direction in ["add", "gave", "none"] {
                    let said = books.ask(
                        &message,
                        prepare(json!([frame(
                            name,
                            "q.n1",
                            direction,
                            kind,
                            "",
                            words(&[])
                        )])),
                    );
                    checked += 1;
                    let Some(card) = said.reply.draft.as_ref() else {
                        continue;
                    };
                    let picked = !text(card, "party").is_empty()
                        && !text(card, "party").starts_with('s')
                        && asked(card).is_empty();
                    if picked {
                        silent.push(format!(
                            "{message} [{kind}/{direction}]: {:?} {}",
                            card.action,
                            text(card, "party")
                        ));
                    }
                }
            }
        }
    }
    assert!(checked >= 120, "only {checked} were tried");
    assert!(silent.is_empty(), "{silent:#?}");
}
