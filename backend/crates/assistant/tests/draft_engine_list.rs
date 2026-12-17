//! Plan 113 FR-7.101 (Section 5.3, E2E-82): the list card. One message with several entries makes one
//! card with a row for each. Every row is a card of its own with its own draft; the screen runs each
//! row's own save, so here each save is the screen's own command with that row's draft in `origin`.
//!
//! The world is the worked day (cash 58,484). A recorded model with NO replies is enough for the
//! app's own reader; a test of the model's `prepare_entry` records its call.
#![cfg(test)]

#[path = "../../services/tests/common/mod.rs"]
mod common;
#[path = "support/harness.rs"]
mod harness;
#[path = "support/told.rs"]
mod told;
#[path = "support/worked.rs"]
mod worked;
#[allow(dead_code)]
#[path = "../../services/tests/bikri_preview/support.rs"]
mod world;

use harness::Harness;
use mandi_assistant::ask::{AskOutcome, AskReply};
use mandi_assistant::client::RecordedClient;
use mandi_assistant::draft::list::{
    self, AssistantListRefreshInput, DraftList, DraftListRow, ListRowState,
};
use mandi_assistant::draft::{
    AssistantDraftAnswerInput, AssistantDraftCloseInput, DraftAction, DraftCard, DraftCloseOutcome,
    DraftMode, engine,
};
use mandi_assistant::step::AssistantStep;
use mandi_services::core::error::{ErrorCode, ErrorValue};
use mandi_services::core::origin::Origin;
use mandi_services::{ServiceError, cash, origin, vouchers};
use serde_json::{Value, json};
use told::{told, told_many};

fn ready() -> Harness {
    let h = Harness::day();
    h.runtime.set_local(true);
    h
}

/// A message the app reads itself: no model call and nothing counted.
fn say(h: &Harness, text: &str, conversation: Option<&str>) -> AskReply {
    let (reply, requests) = h.ask(text, conversation, Vec::new());
    assert!(requests.is_empty(), "the model was called for {text:?}");
    assert_eq!(reply.count_today, 0, "{text:?} must not count");
    reply
}

fn list_of(reply: &AskReply) -> &DraftList {
    assert_eq!(reply.outcome, AskOutcome::Draft, "{reply:#?}");
    assert!(reply.draft.is_none(), "a list has no single card");
    reply.list.as_ref().expect("a list")
}

fn text<'a>(card: &'a DraftCard, key: &str) -> &'a str {
    card.fields
        .iter()
        .find(|f| f.key == key)
        .map_or("", |f| f.text.as_str())
}

fn states(list: &DraftList) -> Vec<ListRowState> {
    list.rows.iter().map(|r| r.state).collect()
}

fn paisa(rupees: i64) -> i64 {
    world::rupees(rupees).as_paisa()
}

fn count(h: &Harness, sql: &str) -> i64 {
    common::raw(&h.world.dir)
        .query_row(sql, [], |r| r.get(0))
        .unwrap()
}

fn cash_rupees(h: &Harness) -> i64 {
    let conn = common::raw(&h.world.dir);
    world::r(cash::cash_in_hand(&conn).unwrap())
}

fn draft_outcome(h: &Harness, draft_id: &str) -> String {
    common::raw(&h.world.dir)
        .query_row(
            "SELECT outcome FROM assistant_drafts WHERE draft_id = ?1",
            [draft_id],
            |r| r.get(0),
        )
        .unwrap()
}

fn assistant_origin(draft_id: &str) -> Option<Origin> {
    Some(Origin::Assistant {
        draft_id: draft_id.to_owned(),
        reason: None,
        sign: None,
        code: None,
    })
}

/// The screen's own save of a وصولی row: its own command, with the row's draft in `origin`.
fn save_receipt(h: &Harness, row: &DraftListRow) {
    let w = &h.world;
    let party: i64 = text(&row.card, "party")
        .get(1..)
        .and_then(|id| id.parse().ok())
        .expect("a party");
    let _scope = origin::enter(&w.env.ctx, assistant_origin(&row.card.draft_id)).unwrap();
    vouchers::save_receipt(
        &w.env.ctx,
        &w.owner,
        &worked::receipt(party, text(&row.card, "amount")),
    )
    .unwrap();
}

fn refresh(h: &Harness, reply: &AskReply) -> AskReply {
    let client = RecordedClient::new(Vec::new());
    let emit = |_: AssistantStep| {};
    list::refresh(
        &h.deps(&client, &emit),
        &AssistantListRefreshInput {
            conversation_id: reply.conversation_id.clone(),
            list_id: list_of(reply).list_id.clone(),
        },
    )
    .unwrap()
}

fn answer_row(
    h: &Harness,
    reply: &AskReply,
    row: usize,
    key: &str,
    typed: Option<&str>,
    choice: Option<&str>,
) -> Result<AskReply, ServiceError> {
    let card = &list_of(reply).rows.get(row).expect("a row").card;
    let client = RecordedClient::new(Vec::new());
    let emit = |_: AssistantStep| {};
    let result = engine::answer(
        &h.deps(&client, &emit),
        &AssistantDraftAnswerInput {
            conversation_id: reply.conversation_id.clone(),
            draft_id: card.draft_id.clone(),
            key: key.to_owned(),
            text: typed.map(str::to_owned),
            choice: choice.map(str::to_owned),
        },
    );
    assert!(
        client.requests().is_empty(),
        "an answer never calls the model"
    );
    result
}

// ---- E2E-82 ---------------------------------------------------------------------------------

#[test]
fn e2e_82_three_receipts_make_a_list_two_are_saved_one_by_one_and_the_unknown_one_waits() {
    let h = ready();
    assert_eq!(cash_rupees(&h), 58_484);
    let reply = told_many(
        &h,
        "aaj ki wasooliyan: akram 1000, arshad 2000, faraz 500",
        None,
        &[
            ("receipt", &[("party", "akram"), ("amount", "q.n1")]),
            ("receipt", &[("party", "arshad"), ("amount", "q.n2")]),
            ("receipt", &[("party", "faraz"), ("amount", "q.n3")]),
        ],
    );
    let rows = list_of(&reply);
    assert_eq!(rows.rows.len(), 3);
    assert!(rows.unread.is_empty() && !rows.too_many);
    assert_eq!(
        states(rows),
        [
            ListRowState::Ready,
            ListRowState::Ready,
            ListRowState::NotFound
        ]
    );
    assert_eq!(
        rows.rows.iter().map(|r| r.number).collect::<Vec<_>>(),
        [1, 2, 3]
    );
    assert_eq!(rows.rows[0].amount, Some(paisa(1_000)));
    assert_eq!(rows.rows[1].amount, Some(paisa(2_000)));
    // The party comes with his code, so the screen needs no lookup.
    assert!(rows.rows[0].name.as_ref().is_some_and(|n| n.code.is_some()));
    // "faraz" is in no account: nothing is drafted on him, and his row says so (W9, X1).
    assert_eq!(rows.rows[2].unknown_name.as_deref(), Some("faraz"));
    assert!(rows.rows[2].name.is_none());
    assert!(rows.rows[2].saved.is_none());
    // The totals are those of the rows that are ready: 58,484 + 1,000 + 2,000.
    assert_eq!(rows.totals.count, 2);
    assert_eq!(rows.totals.money_in, paisa(3_000));
    assert_eq!(rows.totals.money_out, 0);
    assert_eq!(rows.totals.cash_after, paisa(61_484));
    // Each row has a draft of its own, and nothing is saved before the press.
    assert_eq!(
        count(
            &h,
            "SELECT COUNT(*) FROM assistant_drafts WHERE outcome = 'open'"
        ),
        3
    );
    assert_eq!(cash_rupees(&h), 58_484);

    // The screen saves the ready rows in order, each its own posting.
    let vouchers_before = count(&h, "SELECT COUNT(*) FROM vouchers");
    save_receipt(&h, &rows.rows[0]);
    save_receipt(&h, &rows.rows[1]);
    assert_eq!(
        count(&h, "SELECT COUNT(*) FROM vouchers"),
        vouchers_before + 2
    );
    assert_eq!(cash_rupees(&h), 61_484);

    let after = refresh(&h, &reply);
    let rows = list_of(&after);
    assert_eq!(rows.list_id, list_of(&reply).list_id);
    assert_eq!(
        states(rows),
        [
            ListRowState::Saved,
            ListRowState::Saved,
            ListRowState::NotFound
        ]
    );
    assert!(rows.rows[0].saved.is_some() && rows.rows[1].saved.is_some());
    assert_eq!(rows.totals.count, 0);
    assert_eq!(rows.totals.cash_after, paisa(61_484));
    // The third waits, unsaved; a saved row never saves again (W13).
    assert_eq!(draft_outcome(&h, &rows.rows[2].card.draft_id), "open");
    let again = origin::enter(
        &h.world.env.ctx,
        assistant_origin(&rows.rows[0].card.draft_id),
    )
    .unwrap_err();
    match again {
        ServiceError::Rejected(items) => {
            assert_eq!(items[0].code, ErrorCode::ErrDraftAlreadySaved);
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn rows_of_other_kinds_are_listed_with_money_in_and_out_told_apart() {
    let h = ready();
    let reply = say(
        &h,
        "akram se 5000 wasooli, dukan ka bijli kharcha 3000",
        None,
    );
    let rows = list_of(&reply);
    assert_eq!(rows.rows.len(), 2);
    assert_eq!(rows.rows[0].card.action, DraftAction::Receipt);
    assert_eq!(rows.rows[1].card.action, DraftAction::ShopExpense);
    assert_eq!(states(rows), [ListRowState::Ready, ListRowState::Ready]);
    // The head of an expense is named like a party.
    assert!(rows.rows[1].name.is_some());
    assert_eq!(rows.totals.count, 2);
    assert_eq!(rows.totals.money_in, paisa(5_000));
    assert_eq!(rows.totals.money_out, paisa(3_000));
    assert_eq!(rows.totals.cash_after, paisa(60_484));
}

// ---- what is not a list ---------------------------------------------------------------------

/// Plan 114 L6 and 17.5: a part the app does not read sends the message to the model. Chatter with
/// no amount adds no line and nothing is asked.
#[test]
fn a_list_with_chatter_beside_it_is_read_by_the_model() {
    let h = ready();
    let reply = told_many(
        &h,
        "aaj ki wasooliyan: akram 5000, arshad 3000, baqi baad mein dekhenge",
        None,
        &[
            ("receipt", &[("party", "akram"), ("amount", "q.n1")]),
            ("receipt", &[("party", "arshad"), ("amount", "q.n2")]),
        ],
    );
    let rows = list_of(&reply);
    assert_eq!(rows.rows.len(), 2);
    assert_eq!(rows.rows[0].amount, Some(paisa(5_000)));
    assert_eq!(rows.rows[1].amount, Some(paisa(3_000)));
    assert!(rows.unread.is_empty(), "{rows:#?}");
}

/// F3: an amount that no line of the model took is given back with its words, never dropped.
#[test]
fn a_line_the_model_leaves_unclear_is_given_back_to_the_owner() {
    let h = ready();
    let reply = told_many(
        &h,
        "aaj ki wasooliyan: akram 5000, arshad 3000, 500 wala hisab",
        None,
        &[
            ("receipt", &[("party", "akram"), ("amount", "q.n1")]),
            ("receipt", &[("party", "arshad"), ("amount", "q.n2")]),
        ],
    );
    let rows = list_of(&reply);
    assert_eq!(rows.rows.len(), 2);
    assert_eq!(rows.unread, ["500 wala hisab"]);
    let saved = count(&h, "SELECT COUNT(*) FROM vouchers");
    // With one line only too: a list of that line and the part left out, not a lone card.
    let one = told(
        &h,
        "akram se 1000 wasooli, arshad ko 2000",
        None,
        "receipt",
        &[("party", "akram"), ("amount", "q.n1")],
    );
    let rows = list_of(&one);
    assert_eq!(rows.rows.len(), 1);
    assert_eq!(rows.rows[0].amount, Some(paisa(1_000)));
    assert_eq!(rows.unread, ["arshad ko 2000"]);
    assert_eq!(count(&h, "SELECT COUNT(*) FROM vouchers"), saved);
}

/// Lines of one amount are told apart by their place, so the line given back is the one left out:
/// naming another would have the Owner add a line twice.
#[test]
fn of_lines_with_one_amount_the_one_left_out_is_the_one_given_back() {
    let h = ready();
    let message = "aaj ki wasooliyan: akram 5000, arshad 5000, faraz 5000 wala hisab";
    let reply = told_many(
        &h,
        message,
        None,
        &[
            ("receipt", &[("party", "akram"), ("amount", "q.n1")]),
            ("receipt", &[("party", "faraz"), ("amount", "q.n3")]),
        ],
    );
    assert_eq!(list_of(&reply).unread, ["arshad 5000"]);
    // The model naming one number for two lines of that amount leaves nothing out.
    let reply = told_many(
        &h,
        "aaj ki wasooliyan: akram 5000, arshad 5000 wala hisab",
        None,
        &[
            ("receipt", &[("party", "akram"), ("amount", "q.n1")]),
            ("receipt", &[("party", "arshad"), ("amount", "q.n1")]),
        ],
    );
    assert!(list_of(&reply).unread.is_empty());
}

/// A line of the message stands for one row. A model that names one line twice, or leaves a middle
/// line out, never adds money twice or drops the line without a word (money check of plan 114).
#[test]
fn one_line_of_the_message_is_one_row_whatever_number_the_model_names() {
    let h = ready();
    let reply = told_many(
        &h,
        "aaj ki wasooliyan: akram 5000, arshad 3000 wala hisab",
        None,
        &[
            ("receipt", &[("party", "akram"), ("amount", "q.n1")]),
            ("receipt", &[("party", "akram"), ("amount", "q.n1")]),
        ],
    );
    let rows = list_of(&reply);
    assert_eq!(rows.rows[0].amount, Some(paisa(5_000)));
    assert_eq!(rows.rows[1].amount, None, "asked, not added twice");
    assert_eq!(rows.unread, ["arshad 3000 wala hisab"]);
    // The model takes the wrong numbers for the rows: the line without a row is still the one given
    // back, by its party.
    let reply = told_many(
        &h,
        "aaj ki wasooliyan: akram 5000, arshad 5000, faraz 5000 wala hisab",
        None,
        &[
            ("receipt", &[("party", "akram"), ("amount", "q.n2")]),
            ("receipt", &[("party", "faraz"), ("amount", "q.n1")]),
        ],
    );
    assert_eq!(list_of(&reply).unread, ["arshad 5000"]);
}

/// Entries typed with no comma between them: a number goes to the name before it, and a model that
/// swaps them leaves both rows asking.
#[test]
fn entries_with_no_comma_never_swap_their_amounts() {
    let h = ready();
    let message = "akram se 5000 arshad se 3000 wasooli";
    let right = told_many(
        &h,
        message,
        None,
        &[
            ("receipt", &[("party", "akram"), ("amount", "q.n1")]),
            ("receipt", &[("party", "arshad"), ("amount", "q.n2")]),
        ],
    );
    let rows = list_of(&right);
    assert_eq!(rows.rows[0].amount, Some(paisa(5_000)), "{rows:#?}");
    assert_eq!(rows.rows[1].amount, Some(paisa(3_000)), "{rows:#?}");
    let swapped = told_many(
        &h,
        message,
        None,
        &[
            ("receipt", &[("party", "akram"), ("amount", "q.n2")]),
            ("receipt", &[("party", "arshad"), ("amount", "q.n1")]),
        ],
    );
    let rows = list_of(&swapped);
    assert_eq!(rows.rows[0].amount, None, "{rows:#?}");
    assert_eq!(rows.rows[1].amount, None, "{rows:#?}");
    assert_eq!(rows.totals.count, 0);
}

/// Two numbers in one line: which one is the money is the Owner's to say.
#[test]
fn a_count_in_a_line_is_never_taken_for_the_amount() {
    let h = ready();
    let reply = told_many(
        &h,
        "aaj ki wasooliyan: akram 5000, arshad 12 peti 3000",
        None,
        &[
            ("receipt", &[("party", "akram"), ("amount", "q.n1")]),
            ("receipt", &[("party", "arshad"), ("amount", "q.n2")]),
        ],
    );
    let rows = list_of(&reply);
    assert_eq!(rows.rows[0].amount, Some(paisa(5_000)));
    assert_eq!(rows.rows[1].amount, None, "{rows:#?}");
    assert_eq!(rows.totals.count, 1);
}

/// Plan 114 L5 (Umar, 10-12-2026): one message takes up to 50 lines. A 51st is not drafted: the
/// first 50 are, and the list says the rest is to be sent in the next message (`too_many`).
#[test]
fn more_than_fifty_entries_draft_the_first_fifty() {
    let h = ready();
    let parts: Vec<String> = (0..51).map(|n| format!("akram {}", 100 + n)).collect();
    let reply = say(
        &h,
        &format!("aaj ki wasooliyan: {}", parts.join(", ")),
        None,
    );
    let rows = list_of(&reply);
    assert_eq!(rows.rows.len(), 50, "{rows:#?}");
    assert!(rows.too_many);
    assert_eq!(count(&h, "SELECT COUNT(*) FROM assistant_drafts"), 50);
    // The 50th line is the last one drafted: amount 149, not the 51st (150).
    assert_eq!(rows.rows[49].amount, Some(paisa(149)));
    // Fifty are a list with nothing left over.
    let h = ready();
    let fifty = say(
        &h,
        &format!("aaj ki wasooliyan: {}", parts[..50].join(", ")),
        None,
    );
    let rows = list_of(&fifty);
    assert_eq!(rows.rows.len(), 50);
    assert!(!rows.too_many);
}

#[test]
fn one_entry_is_one_card_and_a_name_with_a_comma_is_no_list() {
    let h = ready();
    for text in ["akram se 5000 wasooli", "akram, arshad se 5000 wasooli"] {
        let reply = h.ask(text, None, Vec::new()).0;
        assert!(reply.list.is_none(), "{text}: {reply:#?}");
    }
}

// ---- corrections and answers ----------------------------------------------------------------

#[test]
fn a_correction_by_chat_names_the_row() {
    let h = ready();
    let first = say(
        &h,
        "aaj ki wasooliyan: akram 1000, arshad 2000, akram 500",
        None,
    );
    let list_id = list_of(&first).list_id.clone();
    let conversation = first.conversation_id.clone();

    // "teesri wali 3500": the third row's amount, nothing else.
    let third = say(&h, "teesri wali 3500", Some(&conversation));
    let rows = list_of(&third);
    assert_eq!(rows.list_id, list_id);
    assert_eq!(
        rows.rows.iter().map(|r| r.amount).collect::<Vec<_>>(),
        [Some(paisa(1_000)), Some(paisa(2_000)), Some(paisa(3_500))]
    );
    assert_eq!(rows.totals.money_in, paisa(6_500));
    assert_eq!(rows.totals.cash_after, paisa(64_984));
    // Nothing is saved by a correction.
    assert_eq!(cash_rupees(&h), 58_484);

    // "arshad wali 4000": one row has that name.
    let second = say(&h, "arshad wali 4000", Some(&conversation));
    assert_eq!(list_of(&second).rows[1].amount, Some(paisa(4_000)));
    // The rows keep their places and their drafts.
    assert_eq!(
        list_of(&second)
            .rows
            .iter()
            .map(|r| r.card.draft_id.clone())
            .collect::<Vec<_>>(),
        list_of(&first)
            .rows
            .iter()
            .map(|r| r.card.draft_id.clone())
            .collect::<Vec<_>>()
    );
}

#[test]
fn a_name_two_records_have_asks_on_its_row_only() {
    let w = worked::worked_day();
    worked::events_1_to_5(&w);
    // A second buyer اکرم with the tag K, no entries (E2E-52).
    let k = world::add_account_tagged(
        &w.env,
        &w.owner,
        mandi_services::core::accounts::AccountType::Buyer,
        ("اکرم", "Akram"),
        (true, ""),
        "K",
    );
    let akram = w.akram;
    let h = Harness::over(w);
    h.runtime.set_local(true);
    let reply = say(&h, "aaj ki wasooliyan: akram 1000, arshad 2000", None);
    let rows = list_of(&reply);
    assert_eq!(states(rows), [ListRowState::Asks, ListRowState::Ready]);
    assert_eq!(rows.totals.count, 1);
    let question = rows.rows[0].card.question.as_ref().expect("a question");
    let offered: Vec<&str> = question.choices.iter().map(|c| c.value.as_str()).collect();
    assert!(
        offered.contains(&format!("a{akram}").as_str())
            && offered.contains(&format!("a{k}").as_str())
    );

    // The button answers the row; the whole list comes back, the same list, the same drafts.
    let after = answer_row(&h, &reply, 0, "party", None, Some(&format!("a{akram}"))).unwrap();
    let rows_after = list_of(&after);
    assert_eq!(rows_after.list_id, rows.list_id);
    assert_eq!(
        states(rows_after),
        [ListRowState::Ready, ListRowState::Ready]
    );
    assert_eq!(rows_after.totals.count, 2);
    assert_eq!(rows_after.totals.cash_after, paisa(61_484));
    assert_eq!(after.count_today, 0);
    // A record that was not offered is not taken.
    let wrong = answer_row(&h, &after, 0, "party", None, Some("a999999")).unwrap_err();
    assert!(matches!(wrong, ServiceError::Rejected(_)));
}

#[test]
fn a_new_request_is_no_answer_to_a_row_and_leaves_the_list_as_it_was() {
    let h = ready();
    let first = told_many(
        &h,
        "aaj ki wasooliyan: akram 1000, faraz 500",
        None,
        &[
            ("receipt", &[("party", "akram"), ("amount", "q.n1")]),
            ("receipt", &[("party", "faraz"), ("amount", "q.n2")]),
        ],
    );
    assert_eq!(
        states(list_of(&first)),
        [ListRowState::Ready, ListRowState::NotFound]
    );
    // "naya khata banao" makes its own card; the unknown row keeps the name it had.
    let card = say(&h, "naya khata banao", Some(&first.conversation_id));
    assert!(card.list.is_none());
    assert_eq!(
        card.draft.as_ref().expect("a card").action,
        DraftAction::Account
    );
    let again = refresh(&h, &first);
    let rows = list_of(&again);
    assert_eq!(rows.rows[1].unknown_name.as_deref(), Some("faraz"));
}

#[test]
fn a_row_left_by_the_panel_goes_from_the_list_and_the_others_keep_their_numbers() {
    let h = ready();
    let first = say(
        &h,
        "aaj ki wasooliyan: akram 1000, arshad 2000, akram 500",
        None,
    );
    let second_row = list_of(&first).rows[1].card.draft_id.clone();
    let client = RecordedClient::new(Vec::new());
    let emit = |_: AssistantStep| {};
    let deps = h.deps(&client, &emit);
    engine::close(
        deps.ctx,
        deps.runtime,
        &AssistantDraftCloseInput {
            draft_id: second_row,
            outcome: DraftCloseOutcome::Left,
        },
    )
    .unwrap();
    let after = refresh(&h, &first);
    let rows = list_of(&after);
    assert_eq!(
        rows.rows.iter().map(|r| r.number).collect::<Vec<_>>(),
        [1, 3]
    );
    assert_eq!(rows.totals.count, 2);
    assert_eq!(rows.totals.money_in, paisa(1_500));
}

// ---- the model's call ------------------------------------------------------------------------

fn usage() -> Value {
    json!({"prompt_tokens": 5000, "completion_tokens": 60,
        "prompt_tokens_details": {"cached_tokens": 0},
        "completion_tokens_details": {"reasoning_tokens": 20}})
}

fn call(name: &str, args: &Value) -> Value {
    json!({
        "model": "openai/gpt-6-luna",
        "choices": [{"finish_reason": "tool_calls", "message": {
            "role": "assistant", "content": null,
            "tool_calls": [{"id": "call_0", "type": "function",
                "function": {"name": name, "arguments": args.to_string()}}]}}],
        "usage": usage(),
    })
}

fn entry(action: &str, fields: &[(&str, &str)]) -> Value {
    told::frame(action, fields)
}

#[test]
fn the_models_several_entries_are_one_list_and_a_number_it_made_up_is_never_filled() {
    let h = ready();
    let rows = [
        entry("receipt", &[("party", "akram"), ("amount", "q.n1")]),
        entry("receipt", &[("party", "arshad"), ("amount", "q.n2")]),
    ];
    let (reply, requests) = h.ask(
        "akram 5000 aur arshad 3000, dono ki wasooli",
        None,
        vec![call("prepare_entry", &json!({ "entries": rows }))],
    );
    assert_eq!(requests.len(), 1);
    let list = list_of(&reply);
    assert_eq!(states(list), [ListRowState::Ready, ListRowState::Ready]);
    assert_eq!(list.totals.money_in, paisa(8_000));
    assert_eq!(list.totals.cash_after, paisa(66_484));

    // A second row with a number the Owner never said asks for its amount (W7).
    let h = ready();
    let invented = [
        entry("receipt", &[("party", "akram"), ("amount", "q.n1")]),
        entry("receipt", &[("party", "arshad"), ("amount", "7000")]),
    ];
    let (reply, _) = h.ask(
        "akram 5000 aur arshad ki wasooli",
        None,
        vec![call("prepare_entry", &json!({ "entries": invented }))],
    );
    let list = list_of(&reply);
    assert_eq!(states(list), [ListRowState::Ready, ListRowState::Asks]);
    assert_eq!(list.rows[1].amount, None);
    assert_eq!(list.rows[1].card.missing, ["amount"]);
    assert_eq!(list.totals.money_in, paisa(5_000));
}

/// An entry a list cannot hold (a سرمایہ beside a وصولی) is no row and is never dropped: the first
/// card is on screen, and it carries the action of the next (`then`), which comes back when the first
/// is saved (BK-G01, BK-G04). The model is called once.
#[test]
fn an_entry_a_list_cannot_hold_comes_after_the_first_card() {
    let h = ready();
    let mixed = [
        entry("receipt", &[("party", "akram"), ("amount", "q.n1")]),
        entry("capital_in", &[("amount", "q.n1")]),
    ];
    let (reply, requests) = h.ask(
        "akram 5000 wasooli aur sarmaya 5000",
        None,
        vec![call("prepare_entry", &json!({ "entries": mixed }))],
    );
    assert_eq!(requests.len(), 1, "{reply:#?}");
    assert!(reply.list.is_none());
    let card = reply.draft.as_ref().expect("the first card");
    assert_eq!(card.action, DraftAction::Receipt, "{card:#?}");
    assert_eq!(card.then, Some(DraftAction::CapitalIn), "{card:#?}");
}

#[test]
fn a_number_of_another_part_and_a_button_of_another_row_are_never_taken() {
    // The model swapped the two numbers: each row asks for its amount (W7).
    let h = ready();
    let swapped = [
        entry("receipt", &[("party", "akram"), ("amount", "q.n2")]),
        entry("receipt", &[("party", "arshad"), ("amount", "q.n1")]),
    ];
    let (reply, _) = h.ask(
        "akram 1000, arshad 2000 ki wasooli",
        None,
        vec![call("prepare_entry", &json!({ "entries": swapped }))],
    );
    let list = list_of(&reply);
    assert_eq!(states(list), [ListRowState::Asks, ListRowState::Asks]);
    assert!(list.rows.iter().all(|r| r.amount.is_none()));

    // "pura bakaya" is filled from the books only when the whole message is a sure form (plan 114
    // Section 21, point 13). Here another line holds a number, so akram's amount is asked and
    // nobody's whole balance is filled. arshad's own line gives his 2,000: that row is ready.
    let h = ready();
    let buttons = [
        entry("receipt", &[("party", "akram"), ("amount", "pura")]),
        entry("receipt", &[("party", "arshad"), ("amount", "q.n1")]),
    ];
    let (reply, _) = h.ask(
        "akram pura bakaya, arshad 2000 ki wasooli",
        None,
        vec![call("prepare_entry", &json!({ "entries": buttons }))],
    );
    let list = list_of(&reply);
    assert_eq!(list.rows[0].amount, None);
    assert_eq!(list.rows[0].card.missing, ["amount"]);
    assert_eq!(list.rows[1].amount, Some(paisa(2_000)));
    assert!(list.rows[1].card.missing.is_empty(), "{:#?}", list.rows[1]);
    // The model sends the button for both rows: neither gets a whole balance.
    let h = ready();
    let both = [
        entry("receipt", &[("party", "akram"), ("amount", "pura")]),
        entry("receipt", &[("party", "arshad"), ("amount", "pura")]),
    ];
    let (reply, _) = h.ask(
        "akram pura bakaya, arshad 2000 ki wasooli",
        None,
        vec![call("prepare_entry", &json!({ "entries": both }))],
    );
    let list = list_of(&reply);
    assert!(list.rows.iter().all(|r| r.amount.is_none()), "{list:#?}");
}

#[test]
fn a_part_that_goes_against_the_kind_of_the_header_is_asked_not_filled() {
    let h = ready();
    // The model reads "ko" as money paid; ارشد is a buyer, so that line asks and is not saved.
    let reply = told_many(
        &h,
        "aaj ki wasooliyan: akram se 1000, arshad ko 2000",
        None,
        &[
            ("receipt", &[("party", "akram"), ("amount", "q.n1")]),
            ("payment", &[("party", "arshad"), ("amount", "q.n2")]),
        ],
    );
    let rows = list_of(&reply);
    assert_eq!(rows.rows.len(), 2);
    assert_eq!(rows.rows[0].state, ListRowState::Ready, "{rows:#?}");
    assert_ne!(rows.rows[1].state, ListRowState::Ready, "{rows:#?}");
    assert_eq!(rows.totals.count, 1);
}

/// The money check of plan 114 L6: an unread part that holds a number or a name, or points back at
/// a line, drafts nothing, so no line is ever saved at an amount the rest of the message changes.
#[test]
fn an_unread_part_that_may_change_a_line_drafts_nothing() {
    let mut bad = Vec::new();
    for question in [
        "aaj ki wasooliyan: akram 5000, arshad 3000, 500 zyada",
        "aaj ki wasooliyan: akram 5000, arshad 3000, -500",
        "aaj ki wasooliyan: akram 15,0000, arshad 3000",
        "aaj ki wasooliyan: akram 5000, arshad 3000, akram wala rehne do",
        "aaj ki wasooliyan: akram aur arshad se 5000, arshad 3000",
    ] {
        let h = ready();
        let (reply, _) = h.ask(question, None, Vec::new());
        let ready_rows: Vec<_> = reply.list.as_ref().map_or_else(Vec::new, |list| {
            list.rows
                .iter()
                .map(|r| (r.name.as_ref().map(|n| n.name_en.clone()), r.amount))
                .collect()
        });
        let card = reply.draft.as_ref().map(|c| {
            (
                c.missing.clone(),
                c.fields
                    .iter()
                    .find(|f| f.key == "amount")
                    .map(|f| f.text.clone()),
            )
        });
        if !ready_rows.is_empty() {
            bad.push(format!("{question}: rows {ready_rows:?}"));
        } else {
            eprintln!("{question}: outcome {:?}, card {card:?}", reply.outcome);
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}

/// Plan 114 L3 (WP053): a name and a kind with no amount is a line that asks it; the others are
/// ready, and a name in no book is its own line.
#[test]
fn a_line_with_no_amount_asks_it_and_the_others_stay() {
    let h = ready();
    let reply = told_many(
        &h,
        "akram se 1000 wasooli, arshad ki wasooli, faraz se 500 wasooli",
        None,
        &[
            ("receipt", &[("party", "akram"), ("amount", "q.n1")]),
            ("receipt", &[("party", "arshad")]),
            ("receipt", &[("party", "faraz"), ("amount", "q.n2")]),
        ],
    );
    let rows = list_of(&reply);
    assert_eq!(rows.rows.len(), 3, "{rows:#?}");
    assert_eq!(rows.rows[0].amount, Some(paisa(1_000)));
    assert_eq!(rows.rows[1].amount, None);
    assert_eq!(rows.rows[1].card.missing, ["amount"]);
    assert_eq!(rows.rows[2].unknown_name.as_deref(), Some("faraz"));

    // A message with no amount at all and no header is no list.
    let h = ready();
    let (reply, requests) = h.ask("akram aur arshad ki wasooli", None, Vec::new());
    assert!(reply.list.is_none(), "{reply:#?} {requests:?}");
}

/// Plan 114 L4 (WP054): the same line said twice. Both are kept, and the second is warned with the
/// number of the first. A different amount or another name is no such line.
#[test]
fn a_line_said_twice_is_warned_with_the_first_ones_number() {
    let warned = |question: &str| -> Vec<Option<i64>> {
        let h = ready();
        let reply = say(&h, question, None);
        list_of(&reply)
            .rows
            .iter()
            .map(|row| {
                row.card
                    .warnings
                    .iter()
                    .flatten()
                    .find(|w| w.code == ErrorCode::ErrSameEntryInList)
                    .map(|w| match w.values.get("row") {
                        Some(ErrorValue::Number(n)) => *n,
                        other => panic!("no row number: {other:?}"),
                    })
            })
            .collect()
    };
    assert_eq!(
        warned("akram se 1000 wasooli, akram se 1000 wasooli"),
        [None, Some(1)]
    );
    assert_eq!(
        warned("akram se 1000 wasooli, akram se 2000 wasooli, arshad se 1000 wasooli"),
        [None, None, None]
    );
}

/// Plan 114 E6 and L3: in a list, a line that may change a saved expense asks "new or change?" on
/// its own row and the other lines are ready. "new" makes the line ready. "edit" takes it off the
/// list and opens the saved expense, so no second expense is saved beside the first.
#[test]
fn a_line_that_may_change_a_saved_expense_asks_on_its_own_row() {
    let action = |h: &Harness, draft_id: &str| -> String {
        common::raw(&h.world.dir)
            .query_row(
                "SELECT action FROM assistant_drafts WHERE draft_id = ?1",
                [draft_id],
                |r| r.get(0),
            )
            .unwrap()
    };
    let message = "bijli ka kharcha 1200 kar do, akram se 1000 wasooli";
    let h = ready();
    let reply = say(&h, message, None);
    let rows = list_of(&reply);
    assert_eq!(
        states(rows),
        [ListRowState::Asks, ListRowState::Ready],
        "{rows:#?}"
    );
    let asking = &rows.rows[0].card;
    assert_eq!(asking.missing, ["mode"]);
    assert_eq!(
        asking.question.as_ref().map(|q| q.ask.as_str()),
        Some("assistant-ask-new-or-edit")
    );
    assert_eq!(action(&h, &asking.draft_id), "asking", "no save takes it");
    assert_eq!(rows.totals.count, 1, "only the ready line is counted");
    // A header that says خرچہ lends the word: the line still asks.
    let lent = say(&ready(), "kharche: bijli ka 1200 kar do, bijli 500", None);
    let lent = list_of(&lent);
    assert_eq!(
        lent.rows.first().map(|row| row.card.missing.clone()),
        Some(vec!["mode".to_owned()]),
        "{lent:#?}"
    );

    let new = answer_row(&h, &reply, 0, "mode", None, Some("new")).unwrap();
    let rows = list_of(&new);
    assert_eq!(
        states(rows),
        [ListRowState::Ready, ListRowState::Ready],
        "{rows:#?}"
    );
    assert_eq!(text(&rows.rows[0].card, "amount"), "1200");
    assert_eq!(action(&h, &rows.rows[0].card.draft_id), "shop_expense");

    let h = ready();
    let reply = say(&h, message, None);
    let edit = answer_row(&h, &reply, 0, "mode", None, Some("edit")).unwrap();
    // This one reply carries both: the list without that line, and the saved entry to change.
    let left = edit.list.as_ref().expect("the list");
    assert_eq!(states(left), [ListRowState::Ready], "{left:#?}");
    assert_eq!(left.rows[0].number, 2);
    let card = edit.draft.as_ref().expect("the saved expense, to change");
    assert_eq!(card.mode, DraftMode::Edit, "{card:#?}");
    assert_eq!(text(card, "amount"), "1200");
    let gone = &list_of(&reply).rows[0].card.draft_id;
    assert_eq!(draft_outcome(&h, gone), "left");
}

/// Plan 114 L8: "5000" typed while two lines ask the amount fills neither. The app asks which line
/// and gives it to the one he names, by its button or by typing its number.
#[test]
fn an_answer_two_lines_could_take_asks_which_line() {
    let message = "akram ki wasooli, arshad ki wasooli, faraz se 500 wasooli";
    // The button, and the line's number as it may be typed (an Urdu keyboard writes "۲").
    for typed in [
        None,
        Some("2"),
        Some("۲"),
        Some("line 2"),
        Some("دوسری والی"),
    ] {
        let h = ready();
        let first = told_many(
            &h,
            message,
            None,
            &[
                ("receipt", &[("party", "akram")]),
                ("receipt", &[("party", "arshad")]),
                ("receipt", &[("party", "faraz"), ("amount", "q.n1")]),
            ],
        );
        let asked = say(&h, "5000", Some(&first.conversation_id));
        let rows = list_of(&asked);
        assert!(
            rows.rows.iter().take(2).all(|row| row.amount.is_none()),
            "{rows:#?}"
        );
        let question = rows.rows[0].card.question.as_ref().expect("which line?");
        assert_eq!(
            (question.key.as_str(), question.ask.as_str()),
            ("line", "assistant-ask-which-line")
        );
        let values: Vec<&str> = question.choices.iter().map(|c| c.value.as_str()).collect();
        assert_eq!(values, ["1", "2"]);
        // Line 3 is no line that waits: nothing is filled and the question stays.
        let still = say(&h, "۳", Some(&first.conversation_id));
        let rows = list_of(&still);
        assert!(
            rows.rows.iter().take(2).all(|row| row.amount.is_none()),
            "{rows:#?}"
        );
        assert_eq!(
            rows.rows[0].card.question.as_ref().map(|q| q.key.as_str()),
            Some("line")
        );
        let done = match typed {
            None => answer_row(&h, &asked, 0, "line", None, Some("2")).unwrap(),
            Some(words) => say(&h, words, Some(&first.conversation_id)),
        };
        let rows = list_of(&done);
        assert_eq!(rows.rows[1].amount, Some(paisa(5_000)), "typed {typed:?}");
        assert_eq!(rows.rows[0].amount, None);
        assert_ne!(
            rows.rows[0].card.question.as_ref().map(|q| q.key.as_str()),
            Some("line")
        );
    }
}

/// The words that name a line are never read as its new amount.
#[test]
fn naming_a_line_alone_changes_no_amount() {
    let h = ready();
    let first = say(&h, "akram se 1000 wasooli, arshad se 2000 wasooli", None);
    for words in ["line 2", "دوسری والی", "number 2"] {
        let (reply, _) = h.ask(words, Some(&first.conversation_id), vec![]);
        if let Some(list) = reply.list {
            assert_eq!(
                list.rows[1].amount,
                Some(paisa(2_000)),
                "{words}: {list:#?}"
            );
        }
    }
    let waits = say(&h, "akram ki wasooli, arshad se 2000 wasooli", None);
    for words in ["2 wali", "2 ko", "۲ number"] {
        let (reply, _) = h.ask(words, Some(&waits.conversation_id), vec![]);
        if let Some(list) = reply.list {
            assert_eq!(list.rows[0].amount, None, "{words}: {list:#?}");
        }
    }
    let changed = say(&h, "line 2 3500", Some(&first.conversation_id));
    assert_eq!(list_of(&changed).rows[1].amount, Some(paisa(3_500)));
}

/// Plan 114 L9 (WP060): "faraz wali hata do" takes that line off the list.
#[test]
fn a_line_is_taken_off_the_list_by_its_name() {
    let h = ready();
    let first = told_many(
        &h,
        "aaj ki wasooliyan: akram 1000, arshad 2000, faraz 500",
        None,
        &[
            ("receipt", &[("party", "akram"), ("amount", "q.n1")]),
            ("receipt", &[("party", "arshad"), ("amount", "q.n2")]),
            ("receipt", &[("party", "faraz"), ("amount", "q.n3")]),
        ],
    );
    assert_eq!(list_of(&first).rows.len(), 3);
    // "500 hata do" takes money off: no line goes and no amount is set to 500, in any digits or
    // in words.
    for question in [
        "arshad wali se 500 hata do",
        "ارشد والی سے ۵۰۰ ہٹا دو",
        "arshad wali se paanch sau hata do",
        "arshad wali se hazar hata do",
    ] {
        let (kept, _) = h.ask(question, Some(&first.conversation_id), Vec::new());
        assert!(
            kept.list.as_ref().is_none_or(
                |list| list.rows.len() == 3 && list.rows[1].amount == Some(paisa(2_000))
            ),
            "{question}: {kept:#?}"
        );
    }
    let reply = say(&h, "faraz wali hata do", Some(&first.conversation_id));
    let rows = list_of(&reply);
    assert_eq!(rows.rows.len(), 2, "{rows:#?}");
    assert!(rows.rows.iter().all(|row| row.unknown_name.is_none()));
    // The numbers of the lines that stay do not change.
    assert_eq!(
        rows.rows.iter().map(|row| row.number).collect::<Vec<_>>(),
        [1, 2]
    );
}

#[test]
fn a_correction_with_a_kind_word_is_the_rows_and_a_request_of_its_own_never_wipes_a_row() {
    let h = ready();
    let first = say(
        &h,
        "aaj ki wasooliyan: akram 1000, arshad 2000, akram 500",
        None,
    );
    let conversation = first.conversation_id.clone();
    // The words of an edit of a saved entry ("wali wasooli") are this unsaved row's correction.
    let after = say(&h, "arshad wali wasooli 3500 kar do", Some(&conversation));
    assert_eq!(list_of(&after).rows[1].amount, Some(paisa(3_500)));
    assert!(after.draft.is_none());
    // "dusri wasooli 3000 likho" is a new entry: it never clears the second row's party or amount.
    let _ = h.ask("dusri wasooli 3000 likho", Some(&conversation), Vec::new());
    let kept = refresh(&h, &first);
    let row = &list_of(&kept).rows[1];
    assert_eq!(row.state, ListRowState::Ready);
    assert_eq!(row.amount, Some(paisa(3_500)));
    assert!(row.name.is_some());
}

// ---- plan 114: the short question of a row (C2), close names (C3), the same party twice (L4) ------

/// L3, C2: a row with no amount asks that and nothing else, and names its party. The ready row
/// beside it saves with its own press.
#[test]
fn l3_a_row_with_no_amount_asks_only_the_amount_and_names_the_party() {
    let h = ready();
    let rows = [
        entry("receipt", &[("party", "akram"), ("amount", "q.n1")]),
        entry("receipt", &[("party", "arshad")]),
    ];
    let (reply, _) = h.ask(
        "akram 5000 aur arshad ki wasooli",
        None,
        vec![call("prepare_entry", &json!({ "entries": rows }))],
    );
    let list = list_of(&reply);
    assert_eq!(states(list), [ListRowState::Ready, ListRowState::Asks]);
    let asking = &list.rows[1];
    let question = asking.card.question.as_ref().expect("a question");
    assert_eq!(
        (question.key.as_str(), question.ask.as_str()),
        ("amount", "assistant-ask-amount")
    );
    assert!(question.choices.is_empty());
    assert!(asking.name.is_some());
    assert_eq!(
        asking.card.name.as_ref().map(|n| n.name_en.as_str()),
        asking.name.as_ref().map(|n| n.name_en.as_str())
    );
    // The amount typed for that row finishes it.
    let after = answer_row(&h, &reply, 1, "amount", Some("3000"), None).unwrap();
    assert_eq!(
        states(list_of(&after)),
        [ListRowState::Ready, ListRowState::Ready]
    );
    assert_eq!(list_of(&after).totals.money_in, paisa(8_000));
}

/// S9, L3, C3: a name that is in no account (and one account close to it) is a not_found row, with
/// that close name as its button. The other rows go ahead, and the button finishes the row.
#[test]
fn s9_a_row_on_a_name_not_in_the_books_offers_the_close_name_and_the_others_go_ahead() {
    let h = ready();
    let reply = told_many(
        &h,
        "aaj ki wasooliyan: arshadiya 1000, akram 2000",
        None,
        &[
            ("receipt", &[("party", "arshadiya"), ("amount", "q.n1")]),
            ("receipt", &[("party", "akram"), ("amount", "q.n2")]),
        ],
    );
    let list = list_of(&reply);
    assert_eq!(states(list), [ListRowState::NotFound, ListRowState::Ready]);
    assert_eq!(
        list.rows[0].amount,
        Some(paisa(1_000)),
        "the amount is kept"
    );
    let question = list.rows[0].card.question.as_ref().expect("a question");
    assert_eq!(question.ask, "assistant-ask-meant");
    assert_eq!(question.typed.as_deref(), Some("arshadiya"));
    let arshad = format!("a{}", h.world.arshad);
    assert_eq!(
        question
            .choices
            .iter()
            .map(|c| c.value.as_str())
            .collect::<Vec<_>>(),
        [arshad.as_str()]
    );
    // Only the ready row is in the totals.
    assert_eq!(list.totals.count, 1);
    assert_eq!(list.totals.money_in, paisa(2_000));
    let after = answer_row(&h, &reply, 0, "party", None, Some(&arshad)).unwrap();
    let list = list_of(&after);
    assert_eq!(states(list), [ListRowState::Ready, ListRowState::Ready]);
    assert_eq!(list.totals.money_in, paisa(3_000));
    assert_eq!(list.totals.cash_after, paisa(61_484));
}

/// L4: the same party twice keeps both lines. Once the first is saved, the second shows the
/// "same entry already today" warning (FR-7.99).
#[test]
fn l4_the_same_party_twice_keeps_both_lines_and_the_second_warns_after_the_first_is_saved() {
    let h = ready();
    let reply = say(&h, "aaj ki wasooliyan: akram 1000, akram 1000", None);
    let list = list_of(&reply);
    assert_eq!(list.rows.len(), 2);
    assert_eq!(states(list), [ListRowState::Ready, ListRowState::Ready]);
    save_receipt(&h, &list.rows[0]);
    let after = refresh(&h, &reply);
    let list = list_of(&after);
    assert_eq!(list.rows[0].state, ListRowState::Saved);
    let warnings = list.rows[1].card.warnings.as_ref().expect("a warning");
    assert!(
        warnings
            .iter()
            .any(|e| e.code == ErrorCode::ErrSameEntryToday),
        "{warnings:#?}"
    );
    assert_eq!(
        list.rows[1].state,
        ListRowState::Ready,
        "a warning never blocks"
    );
}
