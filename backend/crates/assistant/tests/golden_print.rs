//! Plan 108 section 3b (Umar, 30-11-2026): an answer with figures from the books has one print,
//! chosen by what was asked, with the same days, party and بکری, and only filters the report
//! takes; every other source keeps only its open button. One check for each row of the plan's
//! table, and answers with no print. No test calls the network.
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

use harness::{Harness, answer_of, transcript};
use mandi_assistant::answer::{Answer, AnswerPart, AnswerSource};
use mandi_assistant::ask::{AskOutcome, PickChoice, QuickChip};
use mandi_assistant::print_choice::{AnswerPrint, PrintAsk, choose, topic_of};
use mandi_assistant::source::{
    AnswerRecord, SourceAnalyticsFilters, SourceBikri, SourceParty, SourceReportFilters,
};
use mandi_assistant::understand::{Reader, asked_days, understand};
use mandi_reports::analytics::AnalyticsView;
use mandi_reports::reports::{Cell, ReportId, ReportRunInput, catalog, run};
use mandi_services::core::accounts::AccountType;
use mandi_services::core::auth::Language;
use mandi_services::core::dates::BusinessDate;

const TODAY: &str = "2026-10-10";

/// An answer with one figure and the sources `sources`.
fn with_figure(sources: Vec<AnswerSource>) -> Answer {
    Answer {
        parts: vec![AnswerPart::Figure {
            cell: Cell::Number { value: 1 },
            dir: None,
            checked: false,
            working: None,
        }],
        tables: Vec::new(),
        charts: Vec::new(),
        estimate: None,
        advice: false,
        general_advice: false,
        sources,
        how: Vec::new(),
        differences: Vec::new(),
        next: Vec::new(),
        print: None,
        show_more: Vec::new(),
        read_at: "2026-10-10T09:00:00".to_owned(),
        understood: None,
    }
}

fn record(id: i64, code: &str) -> AnswerRecord {
    AnswerRecord {
        id,
        code: Some(code.to_owned()),
        name_ur: "اکرم ٹول ٹیکس".to_owned(),
        name_en: "Akram Toll Tax".to_owned(),
        tag: None,
    }
}

fn card(id: i64, code: &str) -> AnswerSource {
    AnswerSource::PartyCard {
        result_id: "r1".to_owned(),
        party: record(id, code),
    }
}

fn tiles() -> AnswerSource {
    AnswerSource::Tiles {
        result_id: "r1".to_owned(),
    }
}

fn read_with(id: ReportId, filters: SourceReportFilters) -> AnswerSource {
    AnswerSource::Report {
        result_id: "r2".to_owned(),
        label_id: "x".to_owned(),
        id,
        filters,
    }
}

fn read(id: ReportId) -> AnswerSource {
    read_with(id, SourceReportFilters::default())
}

fn view(of: AnalyticsView, item: Option<AnswerRecord>) -> AnswerSource {
    AnswerSource::Analytics {
        result_id: "r3".to_owned(),
        label_id: "x".to_owned(),
        view: of,
        filters: SourceAnalyticsFilters {
            item,
            ..SourceAnalyticsFilters::default()
        },
    }
}

/// The print the app picks for `question` when the answer read `sources`.
fn print_of(
    reader: &Reader<'_>,
    question: &str,
    sources: Vec<AnswerSource>,
) -> Option<AnswerPrint> {
    let u = understand(reader, question);
    let days = asked_days(question, reader.today);
    let ask = PrintAsk {
        topic: topic_of(&u),
        days: days.as_ref(),
        today: TODAY,
        first_cited: Some("r3"),
    };
    choose(&ask, &with_figure(sources), &|id| {
        (id == 5).then(|| "2026-10-09".to_owned())
    })
}

/// A report print, checked to hold only filters the report takes.
fn report_print(print: Option<AnswerPrint>, question: &str) -> (ReportId, SourceReportFilters) {
    match print {
        Some(AnswerPrint::Source { source }) => match *source {
            AnswerSource::Report { id, filters, .. } => (id, filters),
            other => panic!("not a report print for {question}: {other:?}"),
        },
        other => panic!("no report print for {question}: {other:?}"),
    }
}

fn day_book() -> (world::World, BusinessDate) {
    let w = worked::worked_day();
    worked::events_1_to_5(&w);
    (w, BusinessDate::parse_iso(TODAY).unwrap())
}

#[test]
fn each_row_of_the_print_table_prints_its_own_report() {
    let (w, today) = day_book();
    let reader = Reader {
        ctx: &w.env.ctx,
        actor: &w.owner,
        language: Language::Ur,
        today,
        partner_locked: false,
    };
    let one_partner = read_with(
        ReportId::R31,
        SourceReportFilters {
            partner: Some(record(2, "06020001")),
            ..SourceReportFilters::default()
        },
    );
    // The question, what the answer read, and the report the table asks for.
    let rows: [(&str, Vec<AnswerSource>, ReportId); 15] = [
        (
            "aaj gahakon ka udhar kitna hai",
            vec![read(ReportId::R20)],
            ReportId::R5,
        ),
        (
            "akram ka bakaya",
            vec![card(w.akram, "0020")],
            ReportId::R13,
        ),
        ("is mahine ka kharcha", vec![tiles()], ReportId::R29),
        ("is mahine kitni wasooli hui", vec![tiles()], ReportId::R23),
        (
            "is mahine kitni adaigi ki",
            vec![read(ReportId::R25)],
            ReportId::R25,
        ),
        ("peshgi kitni di hai", vec![tiles()], ReportId::R26),
        ("cash kitna hai", vec![tiles()], ReportId::R12),
        ("bagh ka kharcha kitna hua", vec![tiles()], ReportId::R36),
        ("trip ki laagat kitni hai", vec![tiles()], ReportId::R33),
        (
            "is mahine kitna phal liya gaya",
            vec![tiles()],
            ReportId::R37,
        ),
        ("baqi maal mein kya para hai", vec![tiles()], ReportId::R10),
        ("gahakon ke zimme kitna hai", vec![tiles()], ReportId::R20),
        ("beopariyon ko kitna dena hai", vec![tiles()], ReportId::R24),
        ("doobi raqam kitni hai", vec![tiles()], ReportId::R38),
        (
            "partner ki kul raqam kitni hai",
            vec![one_partner.clone()],
            ReportId::R31,
        ),
    ];
    for (question, sources, wanted) in rows {
        let had_read = sources
            .iter()
            .any(|s| matches!(s, AnswerSource::Report { id, .. } if *id == wanted));
        let (id, filters) = report_print(print_of(&reader, question, sources), question);
        assert_eq!(id, wanted, "{question}");
        if had_read {
            continue;
        }
        // A print built by the app holds only the filters the report takes: the engine runs it.
        if id != ReportId::R31 {
            run(
                w.env.ctx.db(),
                &ReportRunInput {
                    id,
                    filters: filters.to_filters(),
                    offset: 0,
                    limit: 5,
                    sort: None,
                    group_by_month: false,
                },
            )
            .unwrap_or_else(|e| panic!("{question}: {id:?} refused {filters:?}: {e:?}"));
        }
        let entry = catalog().into_iter().find(|e| e.id == id).unwrap();
        let party_asked = filters.party.is_some();
        assert!(
            !party_asked || entry.party_required || id == ReportId::R23,
            "{question}: {filters:?}"
        );
        if wanted == ReportId::R13 {
            assert_eq!(filters.party.clone().unwrap().record.id, w.akram);
            assert_eq!(filters.from, "", "no period asked: the whole ledger");
        }
        if wanted == ReportId::R29 || wanted == ReportId::R23 {
            assert_eq!(filters.from, "2026-10-01", "{question}");
            assert_eq!(filters.to, TODAY, "{question}");
        }
        if wanted == ReportId::R5 || wanted == ReportId::R12 {
            assert_eq!((filters.from.as_str(), filters.to.as_str()), (TODAY, TODAY));
        }
    }
    // R31 is one partner's statement: a read of every partner at once has no print.
    assert_eq!(
        print_of(
            &reader,
            "partner ki kul raqam kitni hai",
            vec![read(ReportId::R31)]
        ),
        None
    );
    // A day's sales print the whole sale print of that day; a named بکری, that بکری.
    assert_eq!(
        print_of(&reader, "aaj ki bikri kitni hui", vec![tiles()]),
        Some(AnswerPrint::SalePrint {
            date: TODAY.to_owned(),
            bikri_id: None
        })
    );
    let sale_book = read_with(
        ReportId::R1,
        SourceReportFilters {
            bikri: Some(SourceBikri { id: 5, number: 3 }),
            ..SourceReportFilters::default()
        },
    );
    assert_eq!(
        print_of(&reader, "pichli bikri kitni thi", vec![sale_book]),
        Some(AnswerPrint::SalePrint {
            date: "2026-10-09".to_owned(),
            bikri_id: Some(5)
        })
    );
    // One item's sales, and analytics figures, print the view they came from.
    let banana = view(AnalyticsView::A, Some(record(3, "0040")));
    assert_eq!(
        print_of(&reader, "aaj kele ki bikri kitni hui", vec![banana.clone()]),
        Some(AnswerPrint::Source {
            source: Box::new(banana)
        })
    );
    let top = view(AnalyticsView::A, None);
    assert_eq!(
        print_of(
            &reader,
            "kis item par sab se zyada commission aaya",
            vec![read(ReportId::R7), top.clone()]
        ),
        Some(AnswerPrint::Source {
            source: Box::new(top)
        })
    );
    // Two buyers: one statement would leave the other out, so the buyers' dues list prints.
    let (id, filters) = report_print(
        print_of(
            &reader,
            "akram aur arshad ka bakaya",
            vec![card(7, "0020"), card(8, "0021")],
        ),
        "two buyers",
    );
    assert_eq!(id, ReportId::R20);
    assert_eq!(filters.party, None::<SourceParty>);
}

#[test]
fn an_answer_with_no_figure_or_no_answer_has_no_print() {
    let ask = PrintAsk {
        topic: None,
        days: None,
        today: TODAY,
        first_cited: None,
    };
    let no_day = |_| None;
    let mut bare = with_figure(vec![read(ReportId::R20)]);
    bare.parts = vec![AnswerPart::Text {
        text: "مدد".to_owned(),
    }];
    assert_eq!(choose(&ask, &bare, &no_day), None);
    // General advice, and a figure with no source (a number from the question), print nothing.
    let mut advice = with_figure(vec![read(ReportId::R20)]);
    advice.general_advice = true;
    assert_eq!(choose(&ask, &advice, &no_day), None);
    assert_eq!(choose(&ask, &with_figure(Vec::new()), &no_day), None);
    // Through the app: a figure the app answers prints; an outside question does not; the quick
    // questions print too.
    let (w, _) = day_book();
    let h = Harness::over(w);
    h.runtime.set_read_first(true);
    h.runtime.set_local(true);
    h.runtime.set_instant(true);
    let (reply, _) = h.ask("akram ka bakaya", None, Vec::new());
    let (id, filters) = report_print(answer_of(&reply).print.clone(), "akram ka bakaya");
    assert_eq!(id, ReportId::R13);
    assert!(filters.party.is_some());
    let (outside, _) = h.ask("mosam kaisa hai", None, Vec::new());
    assert!(outside.answer.is_none());
    let cash = h.chip(QuickChip::CashInHand);
    let (id, filters) = report_print(answer_of(&cash).print.clone(), "cash chip");
    assert_eq!(id, ReportId::R12);
    assert_eq!(filters.to, TODAY);
    let sales = h.chip(QuickChip::TodaySales);
    assert_eq!(
        answer_of(&sales).print,
        Some(AnswerPrint::SalePrint {
            date: TODAY.to_owned(),
            bikri_id: None
        })
    );
}

#[test]
fn a_click_on_one_of_two_akrams_prints_his_statement() {
    // A second buyer اکرم, tag K (E2E-52, its recorded model replies). The question names both
    // until the Owner picks one.
    let (w, _) = day_book();
    world::add_account_tagged(
        &w.env,
        &w.owner,
        AccountType::Buyer,
        ("اکرم", "Akram"),
        (true, ""),
        "K",
    );
    let akram = w.akram;
    // As the shop's app runs: understanding, reading ahead and instant answers all on.
    let h = Harness::over(w);
    h.runtime.set_read_first(true);
    h.runtime.set_local(true);
    h.runtime.set_instant(true);
    let (waiting, _) = h.ask(
        "akram ka bakaya",
        None,
        transcript(include_str!("fixtures/model/e2e-52a.json")),
    );
    assert_eq!(waiting.outcome, AskOutcome::WhichOne, "{waiting:#?}");
    let (done, _) = h.pick(
        waiting.question_id,
        PickChoice::Match {
            key: format!("a{akram}"),
        },
        transcript(include_str!("fixtures/model/e2e-52b.json")),
    );
    let (id, filters) = report_print(answer_of(&done).print.clone(), "the click");
    assert_eq!(id, ReportId::R13);
    assert_eq!(filters.party.unwrap().record.id, akram);
}
