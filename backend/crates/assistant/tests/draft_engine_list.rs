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
    engine,
};
use mandi_assistant::step::AssistantStep;
use mandi_services::core::error::ErrorCode;
use mandi_services::core::origin::Origin;
use mandi_services::{ServiceError, cash, origin, vouchers};
use serde_json::{Value, json};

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
    let reply = say(
        &h,
        "aaj ki wasooliyan: akram 1000, arshad 2000, faraz 500",
        None,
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

#[test]
fn a_line_that_is_no_entry_drafts_nothing_and_is_given_back() {
    let h = ready();
    let reply = say(
        &h,
        "aaj ki wasooliyan: akram 5000, arshad 3000, baqi baad mein dekhenge",
        None,
    );
    let rows = list_of(&reply);
    assert!(rows.rows.is_empty());
    assert_eq!(rows.unread, ["baqi baad mein dekhenge"]);
    assert_eq!(count(&h, "SELECT COUNT(*) FROM assistant_drafts"), 0);
}

#[test]
fn more_than_thirty_entries_draft_nothing() {
    let h = ready();
    let parts: Vec<String> = (0..31).map(|n| format!("akram {}", 100 + n)).collect();
    let reply = say(
        &h,
        &format!("aaj ki wasooliyan: {}", parts.join(", ")),
        None,
    );
    let rows = list_of(&reply);
    assert!(rows.rows.is_empty() && rows.too_many);
    assert_eq!(count(&h, "SELECT COUNT(*) FROM assistant_drafts"), 0);
    // Thirty are a list.
    let thirty = say(
        &h,
        &format!("aaj ki wasooliyan: {}", parts[..30].join(", ")),
        None,
    );
    assert_eq!(list_of(&thirty).rows.len(), 30);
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
    let first = say(&h, "aaj ki wasooliyan: akram 1000, faraz 500", None);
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
    let fields: Vec<Value> = fields
        .iter()
        .map(|(key, value)| json!({"key": key, "value": value}))
        .collect();
    json!({"action": action, "fields": fields})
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

#[test]
fn an_entry_a_list_cannot_hold_is_told_to_the_model() {
    let h = ready();
    let mixed = [
        entry("receipt", &[("party", "akram"), ("amount", "q.n1")]),
        entry("capital_in", &[("amount", "q.n1")]),
    ];
    let change_request = json!({
        "model": "openai/gpt-6-luna",
        "choices": [{"finish_reason": "stop", "message": {"role": "assistant", "content": json!({
            "kind": "change_request", "text": "", "show": [], "next": [], "choose": null,
            "entry": {"screen": "wasooli", "party": null}, "nearest": null
        }).to_string()}}],
        "usage": usage(),
    });
    let (reply, requests) = h.ask(
        "akram 5000 wasooli aur sarmaya 5000",
        None,
        vec![
            call("prepare_entry", &json!({ "entries": mixed })),
            change_request,
        ],
    );
    assert_eq!(requests.len(), 2);
    assert!(
        requests[1]
            .to_string()
            .contains("a list holds only these entries")
    );
    assert!(reply.list.is_none());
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

    // "pura bakaya" was said for akram only: arshad's row does not get his whole balance.
    let h = ready();
    let buttons = [
        entry("receipt", &[("party", "akram"), ("amount", "pura")]),
        entry("receipt", &[("party", "arshad"), ("amount", "pura")]),
    ];
    let (reply, _) = h.ask(
        "akram pura bakaya, arshad 2000 ki wasooli",
        None,
        vec![call("prepare_entry", &json!({ "entries": buttons }))],
    );
    let list = list_of(&reply);
    assert_eq!(list.rows[0].amount, Some(paisa(2_880)));
    assert_eq!(list.rows[1].amount, None);
    assert_eq!(list.rows[1].card.missing, ["amount"]);
}

#[test]
fn a_part_that_goes_against_the_kind_of_the_header_is_asked_not_filled() {
    let h = ready();
    let reply = say(&h, "aaj ki wasooliyan: akram se 1000, arshad ko 2000", None);
    let rows = list_of(&reply);
    assert!(rows.rows.is_empty());
    assert_eq!(rows.unread, ["arshad ko 2000"]);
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
