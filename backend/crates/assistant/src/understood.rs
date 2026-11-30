//! The one small line an answer shows of what the app understood, so the Owner can check it (plan
//! 107 section 2c, Umar 30-11-2026): whom, his role, which figure, which days. It is written from
//! what the app itself read and holds the answer to, never from the model, and only for a question
//! about a commission, a sale or a ranking that the app understood whole. The words are the Fluent
//! ones of the screens; the panel writes its own "سمجھا:" before the line.
//!
//! Example: "احسان (بیوپاری)، کمیشن بیوپاری، اب تک".

use mandi_services::core::auth::Language;

use crate::answer::{AnswerName, AnswerPart};
use crate::results::Words;
use crate::tools::{State, records};
use crate::understand::{
    CommissionSide, CommissionWords, FigureKind, LagaView, Outcome, PartyRole, RankAsk, RankedSide,
    Understanding,
};

/// The days the line names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Days {
    /// Every day of the books up to today.
    All,
    /// Today.
    Today,
    /// From one day to another, `YYYY-MM-DD`; the same day twice is that day.
    Range(String, String),
}

/// What the app understood.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    /// The one party: his key (`a29`) and the side he is on.
    pub who: Option<(String, RankedSide)>,
    /// A ranking: whom it ranks, and whether from the lowest.
    pub ranking: Option<(RankedSide, bool)>,
    /// The Fluent messages that name each figure asked; the parts of one entry are added together
    /// in that figure ("کمیشن گاہک + لاگا").
    pub measures: Vec<&'static [&'static str]>,
    /// Which days.
    pub days: Days,
}

const SELLER_OWN: &[&str] = &["report-col-seller-comm"];
const ON_GOODS: &[&str] = &["commission-col-goods"];
const BUYER_COMMISSION: &[&str] = &["report-col-buyer-comm", "report-col-laga"];
const BUYER_BILL: &[&str] = &["report-col-buyer-total"];
const GROSS: &[&str] = &["report-col-gross"];
const PURCHASE: &[&str] = &["analytics-col-purchase-value"];
const LAGA: &[&str] = &["report-col-laga"];
const QUANTITY: &[&str] = &["report-col-qty"];
const NET: &[&str] = &["report-col-net"];

/// The names of a column of a ranking or of a party's row.
fn column_names(side: RankedSide, column: &str) -> Option<&'static [&'static str]> {
    Some(match column {
        "seller_comm" => SELLER_OWN,
        "total_comm" => match side {
            RankedSide::Buyers => BUYER_COMMISSION,
            RankedSide::Sellers => ON_GOODS,
            RankedSide::Items => &["report-col-total-comm"],
        },
        "buyer_total" => BUYER_BILL,
        "gross" => GROSS,
        "purchase_value" => PURCHASE,
        "laga" => LAGA,
        "nag" => QUANTITY,
        "net" => NET,
        _ => return None,
    })
}

impl Record {
    /// The record of one seller's commission in the column `column`, of every day.
    pub fn seller(key: &str, column: &str, days: Days) -> Option<Record> {
        Some(Record {
            who: Some((key.to_owned(), RankedSide::Sellers)),
            ranking: None,
            measures: vec![column_names(RankedSide::Sellers, column)?],
            days,
        })
    }

    /// The record of a ranking the app read: one side only (with several, no one line is true).
    pub fn ranking(sides: &[(RankedSide, &str)], lowest: bool, days: Days) -> Option<Record> {
        let [(side, column)] = sides else {
            return None;
        };
        Some(Record {
            who: None,
            ranking: Some((*side, lowest)),
            measures: vec![column_names(*side, column)?],
            days,
        })
    }

    /// The record of a question the app is sure of about the sale or the commission of one seller
    /// or buyer, or `None` for any other question.
    pub fn of_party(u: &Understanding) -> Option<Record> {
        let [party] = u.parties.as_slice() else {
            return None;
        };
        let Outcome::Found(hit) = &party.outcome else {
            return None;
        };
        let side = match hit.role {
            PartyRole::Seller => RankedSide::Sellers,
            PartyRole::Buyer => RankedSide::Buyers,
            _ => return None,
        };
        let plain = u.sure
            && !u.instant_stop
            && u.items.is_empty()
            && u.records.is_empty()
            && u.list.is_none()
            && u.ranked.is_none()
            && u.sale_day.is_none()
            && !u.compare
            && u.periods.len() <= 1
            && u.laga_view == LagaView::Whole;
        if !plain {
            return None;
        }
        let days = match u.periods.first() {
            None => Days::All,
            Some(p) if p.kind == crate::understand::PeriodKind::Today => Days::Today,
            Some(p) => Days::Range(p.from?.to_string(), p.to.to_string()),
        };
        let commission: &[&'static [&'static str]] = match (side, u.commission_words) {
            (RankedSide::Buyers, _) => &[BUYER_COMMISSION],
            (_, Some(CommissionWords::OnGoods)) => &[ON_GOODS],
            (_, Some(CommissionWords::Taken)) => &[SELLER_OWN],
            _ if u.commission_side == Some(CommissionSide::Seller) => &[SELLER_OWN],
            // Both named lines of a seller (plan 82).
            _ if !u.periods.is_empty() => &[SELLER_OWN, ON_GOODS],
            // The words do not say which and no period is named: the app asks, so no line.
            _ => return None,
        };
        let mut measures: Vec<&'static [&'static str]> = Vec::new();
        for kind in &u.figures.value {
            match kind {
                FigureKind::Commission => measures.extend_from_slice(commission),
                FigureKind::Sale if side == RankedSide::Sellers => measures.push(GROSS),
                FigureKind::Sale => measures.push(PURCHASE),
                _ => return None,
            }
        }
        (!measures.is_empty()).then(|| Record {
            who: Some((hit.key.clone(), side)),
            ranking: None,
            measures,
            days,
        })
    }

    /// The days of a ranking the app read, from the day of its بکری or the days asked.
    pub fn ranking_days(day: Option<&str>, asked: &RankAsk) -> Days {
        if let Some(day) = day {
            return Days::Range(day.to_owned(), day.to_owned());
        }
        match &asked.of {
            crate::understand::RankDays::Asked {
                from: Some(from),
                to: Some(to),
            } => Days::Range(from.clone(), to.clone()),
            _ => Days::All,
        }
    }

    /// The line in the app language, or `None` when a name or a word is missing.
    pub fn line(
        &self,
        words: &Words,
        language: Language,
        state: &State,
    ) -> Option<Vec<AnswerPart>> {
        let comma = match language {
            Language::Ur => "، ",
            Language::En => ", ",
        };
        let word = |id: &str, args: &[(&str, &str)]| {
            let text = words.text_with(language, id, args);
            (text != id).then_some(text)
        };
        let role = |side: RankedSide| match side {
            RankedSide::Sellers => word("assistant-role-seller", &[]),
            RankedSide::Buyers => word("assistant-role-buyer", &[]),
            RankedSide::Items => word("assistant-role-item", &[]),
        };
        let text = |text: String| AnswerPart::Text { text };
        let mut parts: Vec<AnswerPart> = Vec::new();
        if let Some((side, lowest)) = self.ranking {
            let direction = if lowest { "lowest" } else { "top" };
            let rank = word("assistant-understood-rank", &[("direction", direction)])?;
            parts.push(text(format!("{rank} {}{comma}", role(side)?)));
        }
        if let Some((key, side)) = &self.who {
            let found = records::answer_record(state, key)?;
            let name = AnswerName {
                name_ur: found.name_ur,
                name_en: found.name_en,
                tag: found.tag,
                code: found.code,
            };
            parts.push(AnswerPart::Name { name });
            parts.push(text(format!(" ({}){comma}", role(*side)?)));
        }
        let measures = self
            .measures
            .iter()
            .map(|ids| {
                ids.iter()
                    .map(|id| word(id, &[]))
                    .collect::<Option<Vec<_>>>()
                    .map(|names| names.join(" + "))
            })
            .collect::<Option<Vec<_>>>()?;
        parts.push(text(format!("{}{comma}", measures.join(comma))));
        let period = |shape: &str| word("assistant-instant-period", &[("shape", shape)]);
        match &self.days {
            Days::All => parts.push(text(period("all")?)),
            Days::Today => parts.push(text(period("today")?)),
            Days::Range(from, to) => {
                parts.push(AnswerPart::Date { iso: from.clone() });
                if from != to {
                    parts.push(text(" - ".to_owned()));
                    parts.push(AnswerPart::Date { iso: to.clone() });
                }
            }
        }
        Some(parts)
    }
}
