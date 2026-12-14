//! The requests of Phase B (plan 113 T4, PRD FR-7.94, FR-7.98): the rest of روکڑ and the انڈکس,
//! understood without the model. Pure, like `hear`: it reads words, never the books. Every number is
//! a number the Owner typed (rule W7); the engine reads the amount with the number reader and takes
//! a record only when the search finds exactly one (rule W8).
//!
//! A request is clear only when it has its own noun (a list name, "journal", "phal", "rule",
//! "udhar", "alag khata", a payable khata word with a payment word) and a command word or a number.
//! A word of a question, a report, a cancel or an edit makes it no request (the guard of `hear`).
//!
//! Example: "city add karo lahore" is `Direct(City)` with the words `lahore`; "kiraya khata 5000
//! adaigi" is `Direct(PayableKhataPayment)` with the words `kiraya`; "buyer commission rule 6%"
//! is `Direct(CommissionRule)` with the extras side `buyer`, charge `commission`, method `percent`
//! and value `6`.

use std::collections::HashSet;

use mandi_services::domain::figures::{self, NumberUnit};

use super::{
    DraftAction, GeneralLine, Intent, Request, Token, command_words, credit_words, debit_words,
    expense_words, filler_words, has_digit, is_code, is_date_like, is_ordinal, is_phone,
    joins_hundreds, key, line_debit_words, number_end, parts_of, payment_words, receipt_words,
    return_words, set, tokens, unit_words,
};

macro_rules! more_words {
    ($name:ident, [$($w:expr),* $(,)?]) => {
        fn $name() -> &'static HashSet<String> {
            static CELL: std::sync::OnceLock<HashSet<String>> = std::sync::OnceLock::new();
            CELL.get_or_init(|| set(&[$($w),*]))
        }
    };
}

more_words!(
    general_words,
    [
        "journal", "jarnal", "jaizal", "jernal", "general", "جنرل", "جرنل"
    ]
);
more_words!(entry_words, ["entry", "entries", "voucher", "اندراج"]);
more_words!(fruit_words, ["phal", "fal", "fruit", "پھل"]);
more_words!(
    taken_words,
    [
        "liya", "lia", "liye", "liay", "لیا", "لیے", "uthaya", "utha"
    ]
);
more_words!(
    rule_words,
    ["rule", "rules", "usool", "usul", "qaida", "اصول", "قاعدہ"]
);
more_words!(
    udhar_words,
    ["udhar", "udhaar", "qarz", "qarza", "loan", "ادھار", "قرض"]
);
more_words!(
    person_words,
    [
        "wala", "wale", "person", "shakhs", "banda", "log", "والا", "والے", "شخص"
    ]
);
more_words!(alag_words, ["alag", "alg", "separate", "الگ"]);
more_words!(
    khata_nouns,
    ["khata", "khaata", "account", "کھاتہ", "کھاتا"]
);
more_words!(
    salary_words,
    ["salary", "tankhwah", "tankhah", "tankhua", "تنخواہ"]
);
more_words!(raqam_words, ["raqam", "rakam", "رقم", "amount"]);
more_words!(
    in_words,
    [
        "aaye", "aya", "aaya", "aayi", "aai", "mile", "mila", "in", "received", "آئی", "آیا",
        "آئے", "ملے"
    ]
);
more_words!(
    out_words_k,
    [
        "diye", "diya", "dia", "di", "out", "gaye", "nikle", "دیے", "دیئے", "دی", "دیا"
    ]
);
more_words!(
    payable_khata_words,
    [
        "kiraya",
        "kira",
        "freight",
        "mazdoori",
        "mazduri",
        "mazdoory",
        "labour",
        "munshiana",
        "کرایہ",
        "مزدوری",
        "منشیانہ"
    ]
);
more_words!(store_words_k, ["store", "سٹور"]);
more_words!(dukan_words, ["dukan", "dukaan", "shop", "دکان"]);
more_words!(item_nouns, ["item", "items", "qism", "qisam", "قسم"]);
more_words!(packing_nouns, ["packing", "pecking", "پیکنگ"]);
more_words!(city_nouns, ["city", "shehar", "shahar", "sheher", "شہر"]);
more_words!(store_nouns, ["store", "سٹور"]);
more_words!(adda_nouns, ["adda", "اڈا", "اڈہ"]);
// "nayi aarhti dukan Madina Fruit Company": another agent's shop (PRD FR-16.11).
more_words!(
    agent_nouns,
    ["aarhti", "arhti", "aarhati", "arhati", "آڑھتی"]
);
// "Kasur shehar mein": the city of the one named, never a new city.
more_words!(place_words, ["mein", "main", "me", "mai", "میں"]);
more_words!(marka_nouns, ["marka", "mark", "مارکہ"]);
more_words!(narration_nouns, ["narration", "narrations", "نریشن"]);
more_words!(staff_nouns, ["staff", "amla", "عملہ"]);
more_words!(head_nouns, ["mad", "head", "heads", "مد"]);
more_words!(fruit_group, ["phal", "fruit", "پھل"]);
more_words!(
    veg_group,
    ["sabzi", "sabzian", "vegetable", "vegetables", "سبزی"]
);
more_words!(job_munshi, ["munshi", "منشی"]);
more_words!(job_collector, ["collector", "agrahi", "ugrahi", "اگراہی"]);
more_words!(
    job_labour,
    ["mazdoor", "mazdur", "labour", "labor", "مزدور"]
);
more_words!(
    seller_side,
    [
        "seller",
        "bepari",
        "beopari",
        "zamindar",
        "بیوپاری",
        "زمیندار"
    ]
);
more_words!(buyer_side, ["buyer", "gahak", "gahik", "customer", "گاہک"]);
more_words!(
    commission_c,
    ["commission", "kamishan", "comission", "کمیشن"]
);
more_words!(laga_c, ["laga", "لاگا"]);
more_words!(phone_c, ["phone", "fon", "فون"]);
more_words!(percent_words, ["percent", "fisad", "feesad", "فیصد"]);
more_words!(give_take_words, ["dena", "دینا", "لینا"]);
more_words!(
    day_words,
    [
        "tarikh",
        "tareekh",
        "tarik",
        "din",
        "mahine",
        "mahina",
        "saal",
        "month",
        "months",
        "days",
        "تاریخ",
        "دن",
        "مہینے",
        "مہینہ",
        "سال"
    ]
);
more_words!(per_unit_words, ["nag", "نگ"]);
more_words!(per_lot_words, ["lot", "لاٹ"]);
more_words!(
    guest_words,
    ["mehman", "mehmanon", "guest", "guests", "مہمان"]
);
more_words!(own_shop_words, ["apni", "hamari", "our", "اپنی", "ہماری"]);
more_words!(
    other_shop_words,
    ["dusri", "doosri", "other", "doosre", "دوسری", "دوسرے"]
);
more_words!(rate_words, ["rate", "reit", "ریٹ"]);
more_words!(
    pack_words,
    [
        "peti", "petti", "nag", "crate", "kreet", "box", "dana", "bori", "bag", "tokri", "پیٹی",
        "نگ"
    ]
);
more_words!(garden_owner_words, ["bagh", "garden", "باغ"]);
more_words!(owner_words, ["malik", "owner", "مالک"]);
more_words!(trip_words, ["safar", "trip", "سفر"]);

more_words!(mulazim_words, ["mulazim", "naukar", "ملازم"]);
more_words!(
    other_words,
    ["other", "dusra", "doosra", "aur", "koi", "دیگر", "دوسرا"]
);
more_words!(
    none_words,
    ["none", "koi", "nahi", "nahin", "no", "نہیں", "کوئی"]
);
more_words!(
    partner_link_words,
    ["partner", "shirakat", "sharik", "ghar", "شراکت", "گھر"]
);
more_words!(weight_by_words, ["wazan", "weight", "kilo", "kg", "وزن"]);
more_words!(unit_by_words, ["unit", "nag", "نگ"]);
more_words!(
    cash_words,
    ["cash", "naqd", "nakad", "rokar", "نقد", "روکڑ"]
);
more_words!(
    shop_source_words,
    ["apni", "hamari", "shop", "dukan", "اپنی", "ہماری", "دکان"]
);

/// The fixed word a typed answer says for a choice box of Phase B, or `None` (plan 113 Section 8.1:
/// "staff" for the person type, "buyer" for the side of a rule, "dr" for the side of a جنرل line).
pub(in crate::draft) fn choice_of_more(question_key: &str, toks: &[Token]) -> Option<&'static str> {
    use std::collections::HashSet;
    let pick = |table: &[(&'static str, &HashSet<String>)]| {
        table
            .iter()
            .find(|(_, words)| any_in(words, toks))
            .map(|(word, _)| *word)
    };
    if question_key.starts_with('l') && question_key.ends_with("_side") {
        return pick(&[("dr", line_debit_words()), ("cr", credit_words())]);
    }
    match question_key {
        "kind" => pick(&[
            ("khata", alag_words()),
            ("money_lent_person", udhar_words()),
            ("payable_khata", payment_words()),
            ("payable_khata", payable_khata_words()),
        ]),
        "person_type" => pick(&[
            ("staff", staff_nouns()),
            ("staff", mulazim_words()),
            ("garden_owner", owner_words()),
            ("garden_owner", garden_owner_words()),
            ("trip_person", trip_words()),
            ("other", other_words()),
        ]),
        "link" => pick(&[
            ("shop", dukan_words()),
            ("partner", partner_link_words()),
            ("none", none_words()),
        ]),
        "item_group" | "group" => pick(&[("fruit", fruit_group()), ("vegetable", veg_group())]),
        "sold_by" => pick(&[("weight", weight_by_words()), ("unit", unit_by_words())]),
        "job" => pick(&[
            ("munshi", job_munshi()),
            ("collector", job_collector()),
            ("labour", job_labour()),
        ]),
        "mode" => pick(&[("salary", salary_words()), ("cash", cash_words())]),
        "for" => pick(&[("guests", guest_words()), ("partner", partner_link_words())]),
        "source" => pick(&[
            ("other_shop", other_shop_words()),
            ("shop", shop_source_words()),
        ]),
        "side" => pick(&[("buyer", buyer_side()), ("seller", seller_side())]),
        "charge" => {
            if toks.iter().any(|t| t.key == key("mazdoori")) {
                return Some("labour");
            }
            pick(&[
                ("laga", laga_c()),
                ("phone", phone_c()),
                ("commission", commission_c()),
                ("labour", job_labour()),
                ("munshiana", munshiana_words()),
            ])
        }
        "method" => {
            if toks.iter().any(|t| t.raw.contains('%')) {
                return Some("percent");
            }
            pick(&[
                ("percent", percent_words()),
                ("per_lot", per_lot_words()),
                ("per_unit", per_unit_words()),
            ])
        }
        _ => None,
    }
}
more_words!(munshiana_words, ["munshiana", "منشیانہ"]);

/// The text of a percent without floats: `250` bps is `2.5`, `600` is `6`.
pub(in crate::draft) fn percent_text(bps: i32) -> String {
    let whole = bps.checked_div(100).unwrap_or(0);
    let frac = bps.checked_rem(100).unwrap_or(0);
    if frac == 0 {
        whole.to_string()
    } else if frac % 10 == 0 {
        format!("{whole}.{}", frac.checked_div(10).unwrap_or(0))
    } else {
        format!("{whole}.{frac:02}")
    }
}

/// True when a token is a plain number (digits, commas), not a phone, a code or a mark made of
/// letters and a dash ("LES-1234" is a truck number, never an amount).
fn is_number(t: &Token) -> bool {
    has_digit(&t.raw)
        && !is_phone(&t.raw)
        && !is_code(&t.raw)
        && !(t.raw.contains('-') && t.raw.chars().any(char::is_alphabetic))
}

/// The number that starts at the word `at`, as typed with its unit words ("5 hazar", "3 lakh 50
/// hazar"), and the place of the first word after it.
fn number_from(toks: &[Token], at: usize) -> (String, usize) {
    let end = number_end(
        |i| toks.get(i).is_some_and(|t| unit_words().contains(&t.key)),
        |i| toks.get(i).is_some_and(is_number),
        |i| {
            let word = |j: Option<usize>| j.and_then(|j| toks.get(j));
            joins_hundreds(
                word(i.checked_sub(2)).map(|t| t.raw.as_str()),
                word(i.checked_sub(1)).map(|t| t.key.as_str()),
                toks.get(i).map_or("", |t| t.raw.as_str()),
                toks.get(i.saturating_add(1)).map(|t| t.key.as_str()),
            )
        },
        at,
    );
    let text = toks
        .iter()
        .take(end)
        .skip(at)
        .map(|t| t.raw.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    (text, end)
}

/// A value the words give once. Two different ones are unclear: the card asks (rule W7).
#[derive(Default)]
struct Once {
    value: Option<String>,
    unclear: bool,
}

impl Once {
    fn say(&mut self, text: String) {
        if self.value.as_ref().is_some_and(|old| *old != text) {
            self.unclear = true;
        }
        self.value.get_or_insert(text);
    }

    fn take(self) -> Option<String> {
        self.value.filter(|_| !self.unclear)
    }
}

/// True when the text speaks of a sale ("bikri banao ...").
#[must_use]
pub(in crate::draft) fn says_a_sale(text: &str) -> bool {
    speaks_of_a_sale(&tokens(text))
}

/// True when the words speak of a sale. The assistant never makes a بکری (PRD FR-7.96), and a
/// message about sales is a question, even with "udhaar" and a number in it.
fn speaks_of_a_sale(toks: &[Token]) -> bool {
    toks.iter().any(|t| {
        ["bikri", "bikree", "sale", "sales", "بکری"]
            .iter()
            .any(|w| key(w) == t.key)
    })
}

/// A loan or its return is asked for by a command word, or by a number with a word that says who or
/// which way ("aslam ko 5000 udhar"). "2026 ka udhar" is a question about credit, not a loan.
fn says_who_or_which_way(toks: &[Token]) -> bool {
    any_in(raqam_words(), toks)
        || any_in(return_words(), toks)
        || toks.iter().any(|t| {
            ["ko", "se", "ne", "کو", "سے", "نے"]
                .iter()
                .any(|w| key(w) == t.key)
        })
}

/// The words left once the listed word sets, the numbers, phones, command and filler words are
/// taken out, in the order and spelling typed.
fn leftover(toks: &[Token], skip: &[&HashSet<String>]) -> Vec<String> {
    toks.iter()
        .filter(|t| {
            !has_digit(&t.raw)
                && !is_phone(&t.raw)
                && !command_words().contains(&t.key)
                && !filler_words().contains(&t.key)
                && !unit_words().contains(&t.key)
                && !skip.iter().any(|set| set.contains(&t.key))
        })
        .map(|t| t.raw.clone())
        .collect()
}

fn request(intent: Intent, words: Vec<String>, typed: &str) -> Request {
    let numbers_text = typed
        .split_whitespace()
        .filter(|w| !is_phone(w) && !is_code(w))
        .collect::<Vec<_>>()
        .join(" ");
    let phone = typed
        .split(|c: char| c.is_whitespace() || matches!(c, ',' | ';'))
        .find(|w| is_phone(w))
        .map(str::to_owned);
    Request {
        intent,
        words,
        numbers_text,
        phone,
        opening_side: None,
        extras: Vec::new(),
        lines: Vec::new(),
        day: None,
    }
}

/// The group, job and similar fixed words a master's words carry.
fn master_extras(toks: &[Token], action: DraftAction) -> Vec<(&'static str, String)> {
    let mut extras = Vec::new();
    if action == DraftAction::Item {
        if any_in(fruit_group(), toks) {
            extras.push(("item_group", "fruit".to_owned()));
        } else if any_in(veg_group(), toks) {
            extras.push(("item_group", "vegetable".to_owned()));
        }
    }
    if action == DraftAction::Staff {
        let job = if any_in(job_munshi(), toks) {
            Some("munshi")
        } else if any_in(job_collector(), toks) {
            Some("collector")
        } else if any_in(job_labour(), toks) {
            Some("labour")
        } else {
            None
        };
        if let Some(job) = job {
            extras.push(("job", job.to_owned()));
        }
    }
    extras
}

fn any_in(words: &HashSet<String>, toks: &[Token]) -> bool {
    toks.iter().any(|t| words.contains(&t.key))
}

/// "naya udhar raqam wala" and its forms: a new person of ادھار رقم. The word "wala" is also a word
/// of an edit, so `hear` lets this one request through its guard.
pub(super) fn is_new_lent_person(toks: &[Token]) -> bool {
    any_in(udhar_words(), toks)
        && any_in(person_words(), toks)
        && !toks.iter().any(|t| has_digit(&t.raw))
        && toks.iter().any(|t| {
            [
                "naya", "nayi", "naye", "new", "add", "banao", "نیا", "نئی", "نئے",
            ]
            .iter()
            .any(|w| key(w) == t.key)
        })
}

/// A request of Phase B, or `None`. `toks` are the words of `typed`, already checked to be no
/// question, report, cancel or edit.
pub(super) fn hear_more(typed: &str, toks: &[Token]) -> Option<Request> {
    if speaks_of_a_sale(toks) {
        return None;
    }
    let has_command = any_in(command_words(), toks);
    let has_number = toks.iter().any(is_number);
    let voucher_word = any_in(receipt_words(), toks)
        || any_in(payment_words(), toks)
        || any_in(super::advance_words(), toks)
        || any_in(super::capital_words(), toks);

    if any_in(general_words(), toks) && (has_command || has_number) {
        return Some(general(typed, toks));
    }
    // A list of the انڈکس: its noun and a command word, and no entry word.
    if has_command
        && !voucher_word
        && !has_number_of_money(toks)
        && let Some(found) = master(typed, toks)
    {
        return Some(found);
    }
    if any_in(payment_words(), toks)
        && any_in(payable_khata_words(), toks)
        && !any_in(dukan_words(), toks)
        && !any_in(udhar_words(), toks)
        && (has_command || has_number)
    {
        let words = toks
            .iter()
            .filter(|t| payable_khata_words().contains(&t.key) || store_words_k().contains(&t.key))
            .map(|t| t.raw.clone())
            .collect();
        return Some(request(
            Intent::Direct(DraftAction::PayableKhataPayment),
            words,
            typed,
        ));
    }
    if any_in(udhar_words(), toks) && (has_command || (has_number && says_who_or_which_way(toks))) {
        return lent(typed, toks);
    }
    if any_in(alag_words(), toks) && any_in(khata_nouns(), toks) {
        return khata(typed, toks);
    }
    if any_in(rule_words(), toks)
        && (any_in(commission_c(), toks)
            || any_in(laga_c(), toks)
            || any_in(phone_c(), toks)
            || any_in(payable_khata_words(), toks))
    {
        return Some(rule(typed, toks));
    }
    if any_in(fruit_words(), toks) && (has_command || has_number) && !voucher_word {
        return Some(fruit(typed, toks));
    }
    None
}

/// A list noun that is not money: a list name has no amount of its own ("packing 50 kg" is a
/// weight). Used so a number in a voucher request never reads as a list.
fn has_number_of_money(toks: &[Token]) -> bool {
    toks.iter().any(is_number) && !any_in(packing_nouns(), toks)
}

/// A new entry of a list: the noun says which.
fn master(typed: &str, toks: &[Token]) -> Option<Request> {
    // "Bhatti Adda, Kasur shehar mein": the city noun tells where the adda is, so the adda is new.
    let place = toks.iter().enumerate().find(|(i, t)| {
        city_nouns().contains(&t.key)
            && toks
                .get(i.saturating_add(1))
                .is_some_and(|n| place_words().contains(&n.key))
    });
    let city_is_place = place.is_some() && any_in(adda_nouns(), toks);
    let action = if any_in(expense_words(), toks) && any_in(head_nouns(), toks) {
        DraftAction::ExpenseHead
    } else if any_in(udhar_words(), toks) && any_in(person_words(), toks) {
        DraftAction::MoneyLentPerson
    } else if any_in(agent_nouns(), toks) && any_in(dukan_words(), toks) {
        DraftAction::AgentShop
    } else if any_in(item_nouns(), toks) {
        DraftAction::Item
    } else if any_in(packing_nouns(), toks) {
        DraftAction::Packing
    } else if any_in(city_nouns(), toks) && !city_is_place {
        DraftAction::City
    } else if any_in(store_nouns(), toks) {
        DraftAction::Store
    } else if any_in(adda_nouns(), toks) {
        DraftAction::Adda
    } else if any_in(marka_nouns(), toks) {
        DraftAction::Marka
    } else if any_in(narration_nouns(), toks) {
        DraftAction::Narration
    } else if any_in(staff_nouns(), toks) {
        DraftAction::Staff
    } else {
        return None;
    };
    // The city of an adda is not part of its name: "Kasur shehar mein" is left out.
    let name_toks: Vec<Token> = match place {
        Some((at, _)) if city_is_place => toks
            .iter()
            .enumerate()
            .filter(|(i, _)| *i < at.saturating_sub(1) || *i > at.saturating_add(1))
            .map(|(_, t)| t.clone())
            .collect(),
        _ => toks.to_vec(),
    };
    let skip = [
        agent_nouns(),
        expense_words(),
        head_nouns(),
        udhar_words(),
        person_words(),
        item_nouns(),
        packing_nouns(),
        city_nouns(),
        store_nouns(),
        adda_nouns(),
        marka_nouns(),
        narration_nouns(),
        staff_nouns(),
        fruit_group(),
        veg_group(),
        job_munshi(),
        job_collector(),
        job_labour(),
        raqam_words(),
        garden_owner_words(),
        owner_words(),
        trip_words(),
        dukan_words(),
    ];
    let mut found = request(Intent::Direct(action), leftover(&name_toks, &skip), typed);
    found.extras = master_extras(toks, action);
    if action == DraftAction::MoneyLentPerson {
        found.extras.extend(person_extras(toks));
    }
    Some(found)
}

/// True when the words name staff ("amla", "staff", "mulazim"): "akram ko munshi rakh lo naya
/// amla" is a new member of the staff, whatever list the model named.
#[must_use]
pub(in crate::draft) fn says_staff(input: &str) -> bool {
    let toks = tokens(input);
    any_in(staff_nouns(), &toks) || any_in(mulazim_words(), &toks)
}

/// The type and the link a new person of ادھار رقم is given in words.
fn person_extras(toks: &[Token]) -> Vec<(&'static str, String)> {
    let mut extras = Vec::new();
    let kind = if any_in(staff_nouns(), toks) {
        Some("staff")
    } else if any_in(garden_owner_words(), toks) && any_in(owner_words(), toks) {
        Some("garden_owner")
    } else if any_in(trip_words(), toks) {
        Some("trip_person")
    } else {
        None
    };
    if let Some(kind) = kind {
        extras.push(("person_type", kind.to_owned()));
    }
    if any_in(dukan_words(), toks) {
        extras.push(("link", "shop".to_owned()));
    }
    extras
}

/// ادھار رقم دی or واپسی. A request that also says "wala" or "person" is a new person (handled by
/// `master`, which runs first when the command word is a "naya").
fn lent(typed: &str, toks: &[Token]) -> Option<Request> {
    let returned = any_in(return_words(), toks);
    let action = if returned {
        DraftAction::MoneyLentReturn
    } else {
        DraftAction::MoneyLent
    };
    let skip = [
        udhar_words(),
        raqam_words(),
        return_words(),
        salary_words(),
        out_words_k(),
        in_words(),
    ];
    let mut found = request(Intent::Direct(action), leftover(toks, &skip), typed);
    if returned && any_in(salary_words(), toks) {
        found.extras.push(("mode", "salary".to_owned()));
    }
    Some(found)
}

/// الگ کھاتہ: a new one, or money out or in (the direction must be said).
fn khata(typed: &str, toks: &[Token]) -> Option<Request> {
    let has_number = toks.iter().any(is_number);
    let out = any_in(out_words_k(), toks);
    let inward = any_in(in_words(), toks);
    let skip = [
        alag_words(),
        khata_nouns(),
        raqam_words(),
        out_words_k(),
        in_words(),
    ];
    if has_number {
        let action = match (out, inward) {
            (true, false) => DraftAction::KhataOut,
            (false, true) => DraftAction::KhataIn,
            _ => return None,
        };
        return Some(request(
            Intent::Direct(action),
            leftover(toks, &skip),
            typed,
        ));
    }
    if any_in(command_words(), toks) {
        let mut found = request(
            Intent::Direct(DraftAction::Khata),
            leftover(toks, &skip),
            typed,
        );
        if any_in(dukan_words(), toks) {
            found.extras.push(("link", "shop".to_owned()));
        }
        return Some(found);
    }
    None
}

/// A commission rule: the words give the side, the charge, the method and the value.
fn rule(typed: &str, toks: &[Token]) -> Request {
    let mut extras: Vec<(&'static str, String)> = Vec::new();
    let side = if any_in(buyer_side(), toks) {
        Some("buyer")
    } else if any_in(seller_side(), toks) {
        Some("seller")
    } else {
        None
    };
    if let Some(side) = side {
        extras.push(("side", side.to_owned()));
    }
    let charge = if any_in(laga_c(), toks) {
        Some("laga")
    } else if any_in(phone_c(), toks) {
        Some("phone")
    } else if any_in(commission_c(), toks) {
        Some("commission")
    } else if any_in(job_labour(), toks) || toks.iter().any(|t| t.key == key("mazdoori")) {
        Some("labour")
    } else if toks.iter().any(|t| t.key == key("munshiana")) {
        Some("munshiana")
    } else {
        None
    };
    if let Some(charge) = charge {
        extras.push(("charge", charge.to_owned()));
    }
    // The value: the one number marked as a percent, else the only number; the method follows the
    // words. A day or a date ("1 tarikh se") is no value, and two numbers are no value either.
    let mut method: Option<&'static str> = None;
    let mut percents = Once::default();
    let mut plain = Once::default();
    let mut at = 0_usize;
    while let Some(t) = toks.get(at) {
        if !is_number(t) || is_date_like(&t.raw) || is_ordinal(&t.raw) {
            at = at.saturating_add(1);
            continue;
        }
        let (mut reading, end) = number_from(toks, at);
        at = end;
        let next = toks.get(end);
        if next.is_some_and(|n| day_words().contains(&n.key)) {
            continue;
        }
        if !reading.contains('%') && next.is_some_and(|n| percent_words().contains(&n.key)) {
            reading.push('%');
        }
        for n in figures::question_numbers(&reading) {
            match (n.unit, n.bps) {
                (NumberUnit::Percent, Some(bps)) => percents.say(percent_text(bps)),
                (NumberUnit::Plain | NumberUnit::Amount, _) => plain.say(n.number.to_string()),
                _ => {}
            }
        }
    }
    let value = if percents.value.is_some() {
        method = Some("percent");
        percents.take()
    } else {
        plain.take()
    };
    if method.is_none() {
        if any_in(per_lot_words(), toks) {
            method = Some("per_lot");
        } else if any_in(per_unit_words(), toks) {
            method = Some("per_unit");
        } else if any_in(percent_words(), toks) {
            method = Some("percent");
        }
    }
    if let Some(method) = method {
        extras.push(("method", method.to_owned()));
    }
    if let Some(value) = value {
        extras.push(("value", value));
    }
    let skip = [
        rule_words(),
        buyer_side(),
        seller_side(),
        commission_c(),
        laga_c(),
        phone_c(),
        job_labour(),
        percent_words(),
        per_lot_words(),
        per_unit_words(),
        raqam_words(),
    ];
    let mut found = request(
        Intent::Direct(DraftAction::CommissionRule),
        leftover(toks, &skip),
        typed,
    );
    found.extras = extras;
    found
}

/// پھل: for whom, from where, the quantity by a pack word, the rate by a rate word or an `@`.
fn fruit(typed: &str, toks: &[Token]) -> Request {
    let mut extras: Vec<(&'static str, String)> = Vec::new();
    if any_in(guest_words(), toks) {
        extras.push(("for", "guests".to_owned()));
    }
    if any_in(other_shop_words(), toks) && any_in(dukan_words(), toks) {
        extras.push(("source", "other_shop".to_owned()));
    } else if any_in(own_shop_words(), toks) && any_in(dukan_words(), toks) {
        extras.push(("source", "shop".to_owned()));
    }
    let mut qty = Once::default();
    let mut rate = Once::default();
    let mut at = 0_usize;
    while let Some(t) = toks.get(at) {
        let start = at;
        if !is_number(t) {
            at = at.saturating_add(1);
            continue;
        }
        let (reading, end) = number_from(toks, start);
        at = end;
        let Some(number) = figures::question_numbers(&reading)
            .into_iter()
            .find(|n| matches!(n.unit, NumberUnit::Plain | NumberUnit::Amount))
        else {
            continue;
        };
        let word = |back: usize| start.checked_sub(back).and_then(|i| toks.get(i));
        let before = word(1);
        let next = toks.get(end);
        let after = toks.get(end.saturating_add(1));
        let is_rate_word = |t: &Token| rate_words().contains(&t.key) || t.raw == "@";
        let rate_before = before.is_some_and(is_rate_word) || t.raw.starts_with('@');
        // "rate 1400 peti": the rate word has no number of its own before it, so it is this one's.
        let claimed = rate_before
            && !word(2).is_some_and(|t| is_number(t) || unit_words().contains(&t.key))
            && !word(3).is_some_and(|t| {
                is_number(t) && word(2).is_some_and(|f| filler_words().contains(&f.key))
            });
        // A number right before a pack word is the quantity ("3 peti").
        let near_pack = !claimed && next.is_some_and(|n| pack_words().contains(&n.key));
        let near_rate = !near_pack
            && (rate_before
                || next.is_some_and(|n| rate_words().contains(&n.key))
                || (next.is_some_and(|n| filler_words().contains(&n.key))
                    && after.is_some_and(|n| rate_words().contains(&n.key))));
        let text = number.number.to_string();
        if near_rate {
            rate.say(text);
        } else if near_pack {
            qty.say(text);
        }
    }
    if let Some(rate) = rate.take() {
        extras.push(("rate", rate));
    }
    if let Some(qty) = qty.take() {
        extras.push(("qty", qty));
    }
    let skip = [
        fruit_words(),
        taken_words(),
        guest_words(),
        own_shop_words(),
        other_shop_words(),
        dukan_words(),
        rate_words(),
        raqam_words(),
        pack_words(),
        credit_words(),
        debit_words(),
    ];
    let mut found = request(
        Intent::Direct(DraftAction::Fruit),
        leftover(toks, &skip),
        typed,
    );
    found.extras = extras;
    found
}

/// A جنرل: the lines are the parts split by a comma, each with its words, side and amount.
fn general(typed: &str, toks: &[Token]) -> Request {
    let mut found = request(Intent::Direct(DraftAction::General), Vec::new(), typed);
    for part in parts_of(typed) {
        let words = tokens(part);
        let side = if words.iter().any(|t| line_debit_words().contains(&t.key)) {
            Some("dr")
        } else if words.iter().any(|t| credit_words().contains(&t.key)) {
            Some("cr")
        } else {
            None
        };
        // The numbers of the line with their unit words; codes, phones and car numbers are none.
        let readable = words
            .iter()
            .filter(|t| !has_digit(&t.raw) || is_number(t))
            .map(|t| t.raw.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        let mut numbers = figures::question_numbers(&readable)
            .into_iter()
            .filter(|n| matches!(n.unit, NumberUnit::Plain | NumberUnit::Amount));
        let amount = match (numbers.next(), numbers.next()) {
            (Some(one), None) => Some(one.number.to_string()),
            _ => None,
        };
        let skip = [
            general_words(),
            entry_words(),
            debit_words(),
            credit_words(),
            raqam_words(),
            give_take_words(),
        ];
        let account_words = leftover(&words, &skip).join(" ");
        if side.is_none() && amount.is_none() && account_words.is_empty() {
            continue;
        }
        found.lines.push(GeneralLine {
            account_words,
            side,
            amount,
        });
    }
    // A request that only names the entry ("journal entry add karo") has the name as its one
    // part; it is no line.
    let named_only = found
        .lines
        .iter()
        .all(|l| l.side.is_none() && l.amount.is_none());
    if named_only || toks.is_empty() {
        found.lines.clear();
    }
    found
}

/// The side each line of a جنرل says in the words (`dr` or `cr`), in the order of its lines. A line
/// that names no side gives `None`.
///
/// Example: `general_sides("akram dr 1000, arshad cr 1000")` is `[Some("dr"), Some("cr")]`.
pub(in crate::draft) fn general_sides(typed: &str) -> Vec<Option<&'static str>> {
    let toks = tokens(typed);
    general(typed, &toks)
        .lines
        .iter()
        .map(|line| line.side)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::hear;
    use super::*;

    fn direct(text: &str) -> Request {
        hear(text).unwrap_or_else(|| panic!("{text} is a request"))
    }

    #[test]
    fn a_list_noun_with_a_command_is_a_new_list_entry() {
        let r = direct("city add karo lahore");
        assert_eq!(r.intent, Intent::Direct(DraftAction::City));
        assert_eq!(r.words, ["lahore"]);
        let r = direct("naya item aam phal");
        assert_eq!(r.intent, Intent::Direct(DraftAction::Item));
        assert_eq!(r.words, ["aam"]);
        assert_eq!(r.extras, [("item_group", "fruit".to_owned())]);
        let r = direct("staff add karo asif munshi 03001234567");
        assert_eq!(r.intent, Intent::Direct(DraftAction::Staff));
        assert_eq!(r.extras, [("job", "munshi".to_owned())]);
        assert_eq!(r.phone.as_deref(), Some("03001234567"));
        let r = direct("kharcha mad add karo gas");
        assert_eq!(r.intent, Intent::Direct(DraftAction::ExpenseHead));
        assert_eq!(r.words, ["gas"]);
        // A list noun with no command, or with a report word, is no request.
        assert!(hear("city list dikhao").is_none());
        assert!(hear("item").is_none());
    }

    #[test]
    fn money_requests_of_the_cash_book() {
        let r = direct("kiraya khata 5000 adaigi");
        assert_eq!(r.intent, Intent::Direct(DraftAction::PayableKhataPayment));
        assert_eq!(r.words, ["kiraya"]);
        // The shop's own rent is an expense head, not a payable khata.
        assert_ne!(
            direct("dukan ka kiraya 5000 kharcha").intent,
            Intent::Direct(DraftAction::PayableKhataPayment)
        );
        let r = direct("aslam ko 5000 udhar raqam di");
        assert_eq!(r.intent, Intent::Direct(DraftAction::MoneyLent));
        assert_eq!(r.words, ["aslam"]);
        let r = direct("aslam se 2000 udhar wapsi tankhwah se");
        assert_eq!(r.intent, Intent::Direct(DraftAction::MoneyLentReturn));
        assert_eq!(r.extras, [("mode", "salary".to_owned())]);
        let r = direct("khandani alag khata 10000 diye");
        assert_eq!(r.intent, Intent::Direct(DraftAction::KhataOut));
        assert_eq!(r.words, ["khandani"]);
        let r = direct("khandani alag khata 4000 aaye");
        assert_eq!(r.intent, Intent::Direct(DraftAction::KhataIn));
        // The direction is never guessed.
        assert!(hear("khandani alag khata 4000").is_none());
        let r = direct("naya alag khata banao khandani");
        assert_eq!(r.intent, Intent::Direct(DraftAction::Khata));
        let r = direct("naya udhar raqam wala banda aslam staff");
        assert_eq!(r.intent, Intent::Direct(DraftAction::MoneyLentPerson));
        assert_eq!(r.extras, [("person_type", "staff".to_owned())]);
    }

    #[test]
    fn a_rule_gives_its_words_and_the_value_as_typed() {
        let r = direct("buyer commission rule 6%");
        assert_eq!(r.intent, Intent::Direct(DraftAction::CommissionRule));
        assert_eq!(
            r.extras,
            [
                ("side", "buyer".to_owned()),
                ("charge", "commission".to_owned()),
                ("method", "percent".to_owned()),
                ("value", "6".to_owned())
            ]
        );
        let r = direct("seller commission rule 2.5 percent");
        assert!(r.extras.contains(&("value", "2.5".to_owned())));
        let r = direct("seller mazdoori rule 5 per nag");
        assert!(r.extras.contains(&("method", "per_unit".to_owned())));
        assert!(r.extras.contains(&("charge", "labour".to_owned())));
        assert!(r.extras.contains(&("value", "5".to_owned())));
    }

    #[test]
    fn fruit_and_general_requests() {
        let r = direct("alif ne 2 peti malta 1400 ke rate phal liya apni dukan se");
        assert_eq!(r.intent, Intent::Direct(DraftAction::Fruit));
        assert!(r.extras.contains(&("qty", "2".to_owned())));
        assert!(r.extras.contains(&("rate", "1400".to_owned())));
        assert!(r.extras.contains(&("source", "shop".to_owned())));
        assert!(r.words.contains(&"alif".to_owned()) && r.words.contains(&"malta".to_owned()));
        let r = direct("mehmanon ke liye phal 3 peti");
        assert!(r.extras.contains(&("for", "guests".to_owned())));
        // Two lines with a side and an amount each.
        let r = direct("journal entry: akram 5000 banam, cash 5000 jama");
        assert_eq!(r.intent, Intent::Direct(DraftAction::General));
        assert_eq!(
            r.lines,
            [
                GeneralLine {
                    account_words: "akram".into(),
                    side: Some("dr"),
                    amount: Some("5000".into())
                },
                GeneralLine {
                    account_words: "cash".into(),
                    side: Some("cr"),
                    amount: Some("5000".into())
                }
            ]
        );
        let r = direct("journal entry add karo");
        assert!(r.lines.is_empty());
    }

    /// The percent text of a rule value is parsed back by the screen's own parser (`parse_bps`): every
    /// basis point from 0.00% to 100.00% comes back as itself (PRD 11.1: a percent has up to two
    /// decimals), so the card can never change what the Owner typed.
    #[test]
    fn every_percent_text_is_read_back_as_the_same_basis_points() {
        for bps in 0..=10_000_i32 {
            let shown = percent_text(bps);
            let back = mandi_services::core::money::parse_bps(&shown)
                .unwrap_or_else(|e| panic!("{bps}: {shown}: {e:?}"));
            assert_eq!(back.get(), bps, "{shown}");
        }
    }

    #[test]
    fn a_question_about_credit_or_sales_is_never_a_loan() {
        for question in [
            "LES-1234 ki aaj udhaar bikri",
            "aaj udhaar bikri 5000 se zyada",
            "2026 ka udhar",
            "LES-1234 udhar",
        ] {
            assert!(
                super::super::hear(question).is_none(),
                "{question} was taken as a request"
            );
        }
        for request in [
            "aslam ko 5000 udhar",
            "5000 udhar raqam aslam",
            "aslam ko udhar do",
        ] {
            assert!(super::super::hear(request).is_some(), "{request}");
        }
    }

    #[test]
    fn a_number_is_read_with_its_unit_words_and_its_thousands_comma() {
        let r = direct("journal entry: akram 5 hazar banam, cash 5,000 jama");
        let amounts: Vec<_> = r.lines.iter().map(|l| l.amount.as_deref()).collect();
        assert_eq!(amounts, [Some("5000"), Some("5000")], "{:?}", r.lines);
        let r = direct("journal entry: akram 10,000 banam,cash 10,000 jama");
        assert_eq!(r.lines.len(), 2, "{:?}", r.lines);
        assert_eq!(r.lines[0].account_words, "akram");
        assert_eq!(r.lines[0].amount.as_deref(), Some("10000"));
        assert_eq!(r.lines[1].amount.as_deref(), Some("10000"));
        let r = direct("phal malta 2 peti rate 1 hazar");
        assert!(r.extras.contains(&("rate", "1000".to_owned())), "{r:?}");
        assert!(r.extras.contains(&("qty", "2".to_owned())), "{r:?}");
        let r = direct("commission rule 5 hazar fi lot");
        assert!(r.extras.contains(&("value", "5000".to_owned())), "{r:?}");
        let r = direct("akram se 10,000 wasooli");
        assert_eq!(r.words, ["akram"]);
        assert!(r.numbers_text.contains("10,000"));
    }

    #[test]
    fn an_unclear_number_is_never_a_value() {
        let value = |text: &str| {
            direct(text)
                .extras
                .iter()
                .find(|(k, _)| *k == "value")
                .map(|(_, v)| v.clone())
        };
        let text = "1 tarikh se seller commission rule 7 percent";
        assert_eq!(value(text).as_deref(), Some("7"));
        assert_eq!(
            value("01-12-2026 se seller commission rule 7%").as_deref(),
            Some("7")
        );
        assert_eq!(value("seller mazdoori rule 5 ya 6 per nag"), None);
        // A rate word right before the number keeps it from being the count.
        let r = direct("phal malta rate 1400 peti");
        assert!(r.extras.contains(&("rate", "1400".to_owned())), "{r:?}");
        assert!(!r.extras.iter().any(|(k, _)| *k == "qty"), "{r:?}");
        let r = direct("phal malta 80 peti mein se 5 peti");
        assert!(!r.extras.iter().any(|(k, _)| *k == "qty"), "{r:?}");
        // "ko dena" is no book side: the card asks.
        let r = direct("journal entry: akram ko 5000 dena, commission 5000 jama");
        assert_eq!(r.lines[0].side, None, "{:?}", r.lines);
        assert_eq!(r.lines[0].account_words, "akram");
        assert_eq!(r.lines[1].side, Some("cr"));
    }

    #[test]
    fn percent_text_has_no_float() {
        assert_eq!(percent_text(600), "6");
        assert_eq!(percent_text(250), "2.5");
        assert_eq!(percent_text(125), "1.25");
        assert_eq!(percent_text(5), "0.05");
    }
}
