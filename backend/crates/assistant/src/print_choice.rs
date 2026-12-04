//! The one print button of an answer (plan 108 section 3b, Umar 30-11-2026: "the print button
//! should also be along with the response, according to the question"). The app picks it from what
//! was asked, with the days, party and بکری of the answer's reads, and only with the filters the
//! report takes (the report catalogue). The panel prints it with the print the screens use
//! (FR-19.3); the other sources keep only their open buttons. An answer with no figure of the
//! books has none: an ask-back, a refusal, app help or general advice.
//!
//! Example: "akram ka bakaya" prints R13, اکرم's ledger; "aaj ki bikri" prints the whole sale
//! print of today.

use mandi_reports::reports::{CatalogEntry, FilterKind, ReportId, catalog};
use serde::Serialize;
use ts_rs::TS;

use crate::answer::{Answer, AnswerPart, AnswerSource};
use crate::ask::QuickChip;
use crate::source::{AnswerRecord, SourceParty, SourceReportFilters};
use crate::understand::{FigureKind, Outcome, PartyRole, PeriodKind, Understanding};

/// What an answer prints.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AnswerPrint {
    /// A report or an analytics view, with its own print (FR-19.3).
    Source {
        /// A `report` or `analytics` source, with its filters.
        source: Box<AnswerSource>,
    },
    /// The whole sale print, پوری بکری (FR-19.15): a day, or one بکری of that day.
    SalePrint {
        /// The day, `YYYY-MM-DD`.
        date: String,
        /// One بکری posted that day. Null for the whole day.
        #[ts(type = "number | null")]
        bikri_id: Option<i64>,
    },
}

/// What was asked, as the table of the plan names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrintTopic {
    /// A report the question names, or one a topic always prints.
    Report(ReportId),
    /// One buyer, seller, khata or borrower: his statement (R13) for the days asked.
    Party,
    /// A بکری, or the sales of a day: the whole sale print.
    Sale,
    /// ادائیگی: the payments made (R25), or what is still to pay (R24). They share their words,
    /// so what the answer read decides, else whether the question names days.
    Payments,
    /// ادھار: the buyers' ادھاری تفصیل (R5), or the money lent (R32) when the answer read it.
    Lending {
        /// The question speaks of the buyers, or of today.
        buyers: bool,
    },
}

/// The topic of a question, from what the app understood of it. `None` when the question names
/// none: the answer's own view or report is printed.
#[must_use]
pub fn topic_of(u: &Understanding) -> Option<PrintTopic> {
    use FigureKind as K;
    use PrintTopic::{Lending, Party, Payments, Report, Sale};
    let has = |kind: K| u.figures.value.contains(&kind);
    // A name with several records counts too: the click on one of them asks for his print.
    let role = |wanted: &[PartyRole]| {
        u.parties.iter().any(|p| match &p.outcome {
            Outcome::Found(hit) | Outcome::FoundAs(hit) => wanted.contains(&hit.role),
            Outcome::Several(hits) => {
                !hits.is_empty() && hits.iter().all(|hit| wanted.contains(&hit.role))
            }
            Outcome::NotFound => false,
        })
    };
    let named = u.figures.value.iter().find_map(|k| match k {
        K::Report(id) => report_of(id),
        _ => None,
    });
    let today = u.periods.iter().any(|p| p.kind == PeriodKind::Today);
    let a_party = role(&[
        PartyRole::Buyer,
        PartyRole::Seller,
        PartyRole::Khata,
        PartyRole::Staff,
    ]);
    let topic = if let Some(id) = named {
        Report(id)
    } else if has(K::FruitTaken) {
        Report(ReportId::R37)
    } else if has(K::Stock) || u.unsold_asked {
        Report(ReportId::R10)
    } else if u.garden_asked || role(&[PartyRole::Garden]) {
        Report(ReportId::R36)
    } else if u.trip_asked || role(&[PartyRole::Trip]) {
        Report(ReportId::R33)
    } else if has(K::Cash) && !u.paid_ask {
        Report(ReportId::R12)
    } else if has(K::Expense) || has(K::PartnerTaken) {
        Report(ReportId::R29)
    } else if has(K::Receipts) {
        Report(ReportId::R23)
    } else if has(K::Advance) {
        Report(ReportId::R26)
    } else if has(K::DeadAmount) {
        Report(ReportId::R38)
    } else if has(K::PartnerTotal)
        || has(K::PartnerShare)
        || has(K::Capital)
        || role(&[PartyRole::Partner])
    {
        Report(ReportId::R31)
    } else if a_party {
        Party
    } else if has(K::MoneyLent) {
        Lending {
            buyers: u.buyer_word || today,
        }
    } else if has(K::Payable) {
        Payments
    } else if (has(K::Dues) || has(K::Balance)) && u.seller_word {
        Report(ReportId::R24)
    } else if has(K::Dues) && today {
        Report(ReportId::R5)
    } else if has(K::Dues) || has(K::Balance) {
        Report(ReportId::R20)
    } else if has(K::Sale) || has(K::SaleCount) || u.last_bikri || u.bikri_number.is_some() {
        Sale
    } else {
        return None;
    };
    Some(topic)
}

/// The topic of a quick question (FR-7.80). The day totals print the day summary (R34).
#[must_use]
pub fn chip_topic(chip: QuickChip) -> PrintTopic {
    use PrintTopic::{Party, Report, Sale};
    match chip {
        QuickChip::TodaySales => Sale,
        QuickChip::TodayCommission | QuickChip::TotalDues => Report(ReportId::R34),
        QuickChip::CashInHand => Report(ReportId::R12),
        QuickChip::BuyersDues => Report(ReportId::R20),
        QuickChip::DeadAmount => Report(ReportId::R38),
        QuickChip::SellersPayable => Report(ReportId::R24),
        QuickChip::AdvancesOpen => Report(ReportId::R26),
        QuickChip::StockLeft => Report(ReportId::R10),
        QuickChip::PartyLedger => Party,
    }
}

fn report_of(code: &str) -> Option<ReportId> {
    serde_json::from_value(serde_json::Value::String(code.to_owned())).ok()
}

/// What the choice is made from.
pub struct PrintAsk<'a> {
    /// What was asked.
    pub topic: Option<PrintTopic>,
    /// The one period the question names, as its first and last day, `YYYY-MM-DD`.
    pub days: Option<&'a (String, String)>,
    /// Today, `YYYY-MM-DD`.
    pub today: &'a str,
    /// The result of the answer's first figure.
    pub first_cited: Option<&'a str>,
}

/// The print of an answer, or `None` when it has no figure of the books. `bikri_date` gives the
/// day of a saved بکری.
#[must_use]
pub fn choose(
    ask: &PrintAsk<'_>,
    answer: &Answer,
    bikri_date: &dyn Fn(i64) -> Option<String>,
) -> Option<AnswerPrint> {
    let figures = !answer.tables.is_empty()
        || answer
            .parts
            .iter()
            .any(|p| matches!(p, AnswerPart::Figure { .. }));
    if !figures || answer.general_advice || answer.sources.is_empty() {
        return None;
    }
    let sources = &answer.sources;
    let chosen = match ask.topic {
        None => own(sources, ask.first_cited),
        Some(PrintTopic::Report(id)) => of_report(id, ask, sources),
        Some(PrintTopic::Party) => statement(ask, sources),
        Some(PrintTopic::Sale) => return sale(ask, sources, bikri_date),
        Some(PrintTopic::Payments) => {
            let id = if read(sources, ReportId::R25).is_some() {
                ReportId::R25
            } else if read(sources, ReportId::R24).is_some()
                || sources
                    .iter()
                    .any(|s| matches!(s, AnswerSource::Tiles { .. }))
            {
                ReportId::R24
            } else if ask.days.is_some() {
                ReportId::R25
            } else {
                ReportId::R24
            };
            of_report(id, ask, sources)
        }
        Some(PrintTopic::Lending { buyers }) => {
            let id = if buyers && read(sources, ReportId::R32).is_none() {
                ReportId::R5
            } else {
                ReportId::R32
            };
            of_report(id, ask, sources)
        }
    }?;
    // The sale book of one بکری prints as the whole sale print of that بکری.
    if let AnswerSource::Report {
        id: ReportId::R1,
        filters,
        ..
    } = &chosen
    {
        let bikri = filters.bikri?;
        return Some(AnswerPrint::SalePrint {
            date: bikri_date(bikri.id)?,
            bikri_id: Some(bikri.id),
        });
    }
    Some(AnswerPrint::Source {
        source: Box::new(chosen),
    })
}

fn result_of(source: &AnswerSource) -> &str {
    match source {
        AnswerSource::PartyCard { result_id, .. }
        | AnswerSource::Report { result_id, .. }
        | AnswerSource::Analytics { result_id, .. }
        | AnswerSource::Commission { result_id, .. }
        | AnswerSource::Screen { result_id, .. }
        | AnswerSource::Tiles { result_id } => result_id,
    }
}

/// A source with a print of its own. R31 is one partner's statement, so a read of every partner
/// at once has none.
fn printable(source: &AnswerSource) -> bool {
    match source {
        AnswerSource::Report {
            id: ReportId::R31,
            filters,
            ..
        } => filters.partner.is_some(),
        AnswerSource::Report { .. } | AnswerSource::Analytics { .. } => true,
        _ => false,
    }
}

fn read(sources: &[AnswerSource], wanted: ReportId) -> Option<AnswerSource> {
    sources
        .iter()
        .filter(|s| printable(s))
        .find(|s| matches!(s, AnswerSource::Report { id, .. } if *id == wanted))
        .cloned()
}

fn report_filters(sources: &[AnswerSource]) -> impl Iterator<Item = &SourceReportFilters> {
    sources.iter().filter_map(|s| match s {
        AnswerSource::Report { filters, .. } => Some(filters),
        _ => None,
    })
}

/// The parties an answer read, each once.
fn parties(sources: &[AnswerSource]) -> Vec<SourceParty> {
    let mut found: Vec<SourceParty> = Vec::new();
    for source in sources {
        let party = match source {
            AnswerSource::PartyCard { party, .. } => Some(SourceParty {
                record: party.clone(),
                person_key: None,
            }),
            AnswerSource::Report { filters, .. } => filters.party.clone(),
            AnswerSource::Commission { party, .. } => Some(party.clone()),
            _ => None,
        };
        if let Some(party) = party
            && !found.iter().any(|p| p.record.id == party.record.id)
        {
            found.push(party);
        }
    }
    found
}

/// The one party of an answer. `None` when it read none, or more than one.
fn one_party(sources: &[AnswerSource]) -> Option<SourceParty> {
    let mut found = parties(sources);
    (found.len() == 1).then(|| found.remove(0))
}

/// A seller by his code (type 001, PRD FR-10.2).
fn is_seller(record: &AnswerRecord) -> bool {
    record.code.as_deref().is_some_and(|c| c.starts_with("001"))
}

/// The days of the first report or view the answer read for days.
fn read_days(sources: &[AnswerSource]) -> Option<(String, String)> {
    sources.iter().find_map(|s| match s {
        AnswerSource::Report { filters, .. } if !filters.to.is_empty() => {
            Some((filters.from.clone(), filters.to.clone()))
        }
        AnswerSource::Analytics { filters, .. } if !filters.to.is_empty() => {
            Some((filters.from.clone(), filters.to.clone()))
        }
        _ => None,
    })
}

/// A source of `entry`'s report with `filters`.
fn report_source(
    entry: CatalogEntry,
    ask: &PrintAsk<'_>,
    sources: &[AnswerSource],
    filters: SourceReportFilters,
) -> AnswerSource {
    let result_id = ask
        .first_cited
        .or_else(|| sources.first().map(result_of))
        .unwrap_or_default()
        .to_owned();
    AnswerSource::Report {
        result_id,
        label_id: entry.title_id,
        id: entry.id,
        filters,
    }
}

/// A report the answer read, as it read it; else the report with those of the answer's filters
/// that it takes. A report that needs a person the answer does not have is not offered.
fn of_report(id: ReportId, ask: &PrintAsk<'_>, sources: &[AnswerSource]) -> Option<AnswerSource> {
    if let Some(read) = read(sources, id) {
        return Some(read);
    }
    let entry = catalog().into_iter().find(|e| e.id == id)?;
    let (from, to) = ask
        .days
        .cloned()
        .or_else(|| read_days(sources))
        .unwrap_or_else(|| {
            // The ادھاری sheet is of one day, and cash in hand is today's closing.
            if matches!(id, ReportId::R5 | ReportId::R12) {
                (ask.today.to_owned(), ask.today.to_owned())
            } else {
                (String::new(), String::new())
            }
        });
    let mut filters = SourceReportFilters::default();
    for kind in &entry.filters {
        match kind {
            FilterKind::DateRange => {
                filters.from.clone_from(&from);
                filters.to.clone_from(&to);
            }
            FilterKind::AsOf => filters.as_of.clone_from(&to),
            FilterKind::Party => filters.party = one_party(sources),
            FilterKind::Seller => {
                filters.seller = one_party(sources).map(|p| p.record).filter(is_seller);
            }
            FilterKind::Partner => {
                filters.partner = report_filters(sources).find_map(|f| f.partner.clone());
            }
            FilterKind::Item => {
                filters.item = report_filters(sources).find_map(|f| f.item.clone());
            }
            FilterKind::Garden => {
                filters.garden = report_filters(sources).find_map(|f| f.garden.clone());
            }
            _ => {}
        }
    }
    let lacks_person = entry.party_required
        && match id {
            ReportId::R31 => filters.partner.is_none(),
            ReportId::R1 => true,
            _ => filters.party.is_none(),
        };
    if lacks_person {
        return own(sources, ask.first_cited);
    }
    Some(report_source(entry, ask, sources, filters))
}

/// One party's statement for the days asked: the ledger the answer read, else R13.
fn statement(ask: &PrintAsk<'_>, sources: &[AnswerSource]) -> Option<AnswerSource> {
    let Some(party) = one_party(sources) else {
        // Two parties: one statement would leave the other out. The view the answer read, else
        // the dues list that holds them all.
        let whole: Vec<AnswerSource> = sources
            .iter()
            .filter(|s| match s {
                AnswerSource::PartyCard { .. } => false,
                AnswerSource::Report { filters, .. } => filters.party.is_none(),
                _ => true,
            })
            .cloned()
            .collect();
        let named = parties(sources);
        let all_of = |kind: &str| {
            named.len() > 1
                && named.iter().all(|p| {
                    p.record
                        .code
                        .as_deref()
                        .is_some_and(|c| c.starts_with(kind))
                })
        };
        let list = if all_of("002") {
            ReportId::R20
        } else if all_of("001") {
            ReportId::R24
        } else {
            return own(&whole, ask.first_cited);
        };
        return own(&whole, ask.first_cited).or_else(|| of_report(list, ask, &whole));
    };
    if let Some(read) = read(sources, ReportId::R13).or_else(|| read(sources, ReportId::R14)) {
        return Some(read);
    }
    let entry = catalog().into_iter().find(|e| e.id == ReportId::R13)?;
    let (from, to) = ask.days.cloned().unwrap_or_default();
    let filters = SourceReportFilters {
        from,
        to,
        party: Some(party),
        ..SourceReportFilters::default()
    };
    Some(report_source(entry, ask, sources, filters))
}

/// The whole sale print of the بکری the answer read, or of the one day asked. A sale of one item
/// or over many days prints the answer's own view or report.
fn sale(
    ask: &PrintAsk<'_>,
    sources: &[AnswerSource],
    bikri_date: &dyn Fn(i64) -> Option<String>,
) -> Option<AnswerPrint> {
    if let Some(bikri) = report_filters(sources).find_map(|f| f.bikri) {
        return Some(AnswerPrint::SalePrint {
            date: bikri_date(bikri.id)?,
            bikri_id: Some(bikri.id),
        });
    }
    let by_item = report_filters(sources).any(|f| f.item.is_some() || f.item_group.is_some())
        || sources.iter().any(|s| {
            matches!(s, AnswerSource::Analytics { filters, .. }
                if filters.item.is_some() || filters.item_group.is_some())
        });
    match ask.days.cloned().or_else(|| read_days(sources)) {
        Some((from, to)) if from == to && !to.is_empty() && !by_item => {
            Some(AnswerPrint::SalePrint {
                date: to,
                bikri_id: None,
            })
        }
        _ => own(sources, ask.first_cited).map(|source| AnswerPrint::Source {
            source: Box::new(source),
        }),
    }
}

/// The answer's own report or view: the one its first figure came from, else its first view,
/// else its first report.
fn own(sources: &[AnswerSource], first_cited: Option<&str>) -> Option<AnswerSource> {
    sources
        .iter()
        .filter(|s| printable(s))
        .find(|s| Some(result_of(s)) == first_cited)
        .or_else(|| {
            sources
                .iter()
                .find(|s| matches!(s, AnswerSource::Analytics { .. }))
        })
        .or_else(|| sources.iter().find(|s| printable(s)))
        .cloned()
}
