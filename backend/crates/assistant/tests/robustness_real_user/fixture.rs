//! The books of the live real-user gate (plan 114 Section 18 D): the parties of the dev database
//! (Umar's own test data), built through the app's own saves, so the gate is the same on every run
//! and never touches his files. Today is 11-12-2026, 14:00, and the days up to 10-12-2026 are
//! closed, as in the dev database on 11-12-2026.
//!
//! Balances after the history (the dev database): Mani 422,840, Haroon 316,730, Ans 257,260,
//! Abdul Rehman 152,900, Noman 21,600 (buyers, they owe the shop); Faisal 40, Ehsan 449,560,
//! adnan 32,160 (sellers, the shop owes them; Faisal also has 117,000 of advance open).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use mandi_services::auth::{self, Actor};
use mandi_services::core::accounts::{AccountInput, AccountType};
use mandi_services::core::arrivals::ArrivalInput;
use mandi_services::core::capital::CapitalInput;
use mandi_services::core::error::{ErrorCode, ErrorValue};
use mandi_services::core::expenses::{PersonalExpenseInput, ShopExpenseInput};
use mandi_services::core::gardens::GardenInput;
use mandi_services::core::general::{GeneralInput, GeneralLineInput};
use mandi_services::core::khata::KhataCreateInput;
use mandi_services::core::lent::{LentPersonCreateInput, MoneyLentInput};
use mandi_services::core::masters::{
    CityInput, ExpenseHeadInput, ItemInput, MasterInput, PackingInput, StaffInput,
};
use mandi_services::core::partners::{PartnerCreateInput, PartnersSetSharesInput, ShareInput};
use mandi_services::core::purchases::PurchaseInput;
use mandi_services::core::trips::TripInput;
use mandi_services::core::ventures::{MoneySource, VenturePartnerInput};
use mandi_services::core::vouchers::{AdvanceInput, DayCloseInput, PaymentInput, ReceiptInput};
use mandi_services::testing::TestEnv;
use mandi_services::{
    ServiceError, accounts, day, gardens, khata, lent, masters, partners, purchases, trips,
    vouchers,
};
use tempfile::TempDir;

use crate::common::{login_owner, raw, set_today, set_up};

pub const TODAY: (i32, u32, u32) = (2026, 12, 11);
const TODAY_TEXT: &str = "11-12-2026";

/// The ids the setups of a row need.
#[derive(Debug, Clone, Default)]
pub struct Ids {
    pub accounts: BTreeMap<&'static str, i64>,
    pub partners: [i64; 2],
    pub items: BTreeMap<&'static str, i64>,
    pub packings: BTreeMap<&'static str, i64>,
    pub heads: BTreeMap<&'static str, i64>,
}

pub struct Master {
    pub snapshot: PathBuf,
    _dir: TempDir,
    pub ids: Ids,
    /// id → code and names of everything a card may point to, for the scorer.
    pub names: serde_json::Value,
}

fn words_to_confirm(items: &[mandi_services::Rejection]) -> Option<Vec<String>> {
    if !items
        .iter()
        .all(|i| i.code == ErrorCode::ErrSpellingUnconfirmed)
    {
        return None;
    }
    Some(
        items
            .iter()
            .filter_map(|i| match i.values.get("words") {
                Some(ErrorValue::Text(words)) => Some(words.split(' ').map(str::to_owned)),
                _ => None,
            })
            .flatten()
            .collect(),
    )
}

fn confirming<T>(what: &str, mut save: impl FnMut(&[String]) -> Result<T, ServiceError>) -> T {
    let mut words: Vec<String> = Vec::new();
    loop {
        match save(&words) {
            Ok(v) => return v,
            Err(ServiceError::Rejected(items)) if words_to_confirm(&items).is_some() => {
                words.extend(words_to_confirm(&items).unwrap_or_default());
            }
            Err(other) => panic!("{what}: {other:?}"),
        }
    }
}

fn id_of(env: &TestEnv, code: &str) -> i64 {
    env.ctx
        .db()
        .read(|c| mandi_services::db::accounts::id_by_code(c, code))
        .unwrap()
        .unwrap_or_else(|| panic!("no account {code}"))
}

/// A seller or buyer with an opening balance dated 01-09-2026.
#[allow(clippy::too_many_arguments)]
fn account(
    env: &TestEnv,
    owner: &Actor,
    kind: AccountType,
    ur: &str,
    en: &str,
    tag: &str,
    city: Option<i64>,
    dr: &str,
    cr: &str,
) -> i64 {
    account_on(env, owner, "01-09-2026", kind, ur, en, tag, city, dr, cr)
}

/// As [`account`], with the day of the opening balance: the second books are added after the days
/// are closed, so theirs is today.
#[allow(clippy::too_many_arguments)]
fn account_on(
    env: &TestEnv,
    owner: &Actor,
    opening_date: &str,
    kind: AccountType,
    ur: &str,
    en: &str,
    tag: &str,
    city: Option<i64>,
    dr: &str,
    cr: &str,
) -> i64 {
    confirming(en, |words| {
        accounts::save(
            &env.ctx,
            owner,
            &AccountInput {
                id: None,
                version: None,
                account_type: kind,
                control_id: None,
                code: String::new(),
                name_ur: ur.into(),
                name_en: en.into(),
                confirmed_rules_words: words.to_vec(),
                father_or_firm_ur: String::new(),
                father_or_firm_en: String::new(),
                city_id: city,
                adda_id: None,
                phone1: String::new(),
                phone2: String::new(),
                address: String::new(),
                linked_account_id: None,
                opening_date: opening_date.into(),
                opening_dr: dr.into(),
                opening_cr: cr.into(),
                opening_is_advance: false,
                credit_allowed: true,
                credit_limit: String::new(),
                default_marka_id: None,
                collector_staff_id: None,
                is_active: true,
                note: String::new(),
                tag: tag.into(),
            },
        )
    })
    .id
}

fn receipt(env: &TestEnv, owner: &Actor, date: &str, account_id: i64, amount: &str) {
    vouchers::save_receipt(
        &env.ctx,
        owner,
        &ReceiptInput {
            date: date.into(),
            account_id,
            amount: amount.into(),
            removed: Default::default(),
            collector_staff_id: None,
            narration: String::new(),
        },
    )
    .unwrap_or_else(|e| panic!("receipt {date} {amount}: {e:?}"));
}

fn payment(env: &TestEnv, owner: &Actor, date: &str, account_id: i64, amount: &str) {
    vouchers::save_payment(
        &env.ctx,
        owner,
        &PaymentInput {
            date: date.into(),
            account_id,
            amount: amount.into(),
            removed: Default::default(),
            reason: String::new(),
            narration: String::new(),
            confirm_cash_below_zero: true,
        },
    )
    .unwrap_or_else(|e| panic!("payment {date} {amount}: {e:?}"));
}

fn advance(env: &TestEnv, owner: &Actor, date: &str, seller: i64, amount: &str) {
    vouchers::save_advance(
        &env.ctx,
        owner,
        &AdvanceInput {
            take_off_balance: false,
            confirm_cash_below_zero: true,
            date: date.into(),
            seller_account_id: seller,
            amount: amount.into(),
            removed: Default::default(),
            expected_goods: String::new(),
            narration: String::new(),
            reason: None,
        },
    )
    .unwrap_or_else(|e| panic!("advance {date} {amount}: {e:?}"));
}

fn capital(env: &TestEnv, owner: &Actor, date: &str, partner: i64, amount: &str) {
    vouchers::save_capital_in(
        &env.ctx,
        owner,
        &CapitalInput {
            date: date.into(),
            partner_id: Some(partner),
            amount: amount.into(),
            narration: None,
            confirm_cash_below_zero: true,
        },
    )
    .unwrap_or_else(|e| panic!("capital {date} {amount}: {e:?}"));
}

fn shop_expense(env: &TestEnv, owner: &Actor, date: &str, head: i64, amount: &str) {
    vouchers::save_shop_expense(
        &env.ctx,
        owner,
        &ShopExpenseInput {
            date: date.into(),
            expense_head_id: Some(head),
            amount: amount.into(),
            paid_to: None,
            narration: None,
            confirm_cash_below_zero: true,
        },
    )
    .unwrap_or_else(|e| panic!("shop expense {date} {amount}: {e:?}"));
}

fn shop_part(partner_id: i64, share: &str) -> VenturePartnerInput {
    VenturePartnerInput {
        partner_id,
        share: share.to_owned(),
        source: MoneySource::Shop,
    }
}

pub fn build() -> Master {
    let dir = tempfile::tempdir().expect("a folder for the books");
    let env = TestEnv::new(dir.path()).expect("a database");
    // Set up on the first day of the books (shares are never backdated), then move to today.
    set_today(&env, 2026, 9, 1);
    set_up(&env);
    login_owner(&env);
    let owner = auth::require(&env.ctx).expect("the Owner");
    let mut ids = Ids::default();

    let city = |ur: &str, en: &str| {
        confirming(en, |words| {
            masters::save(
                &env.ctx,
                &owner,
                &MasterInput::City(CityInput {
                    id: None,
                    version: None,
                    code: String::new(),
                    name_ur: ur.into(),
                    name_en: en.into(),
                    confirmed_rules_words: words.to_vec(),
                }),
            )
        })
        .id()
    };
    let lahore = city("لاہور", "Lahore");
    let krk = city("کوٹ رادھا کشن", "Kot Radha Kishan");
    let islamabad = city("اسلام آباد", "Islamabad");
    let multan = city("ملتان", "Multan");

    for (ur, en, group) in [
        ("کیلا", "banana", "fruit"),
        ("سیب", "saib", "fruit"),
        ("مالٹا", "Malta", "fruit"),
        ("آم", "Mango", "fruit"),
        ("لیچی", "leechi", "fruit"),
        ("امرود", "amrood", "fruit"),
        ("پنڈی", "pindi", "vegetable"),
    ] {
        let id = confirming(en, |words| {
            masters::save(
                &env.ctx,
                &owner,
                &MasterInput::Item(ItemInput {
                    id: None,
                    version: None,
                    code: String::new(),
                    name_ur: ur.into(),
                    name_en: en.into(),
                    item_group: group.into(),
                    default_packing_id: None,
                    sold_by: "unit".into(),
                    confirmed_rules_words: words.to_vec(),
                }),
            )
        })
        .id();
        ids.items.insert(en, id);
    }
    for (ur, en) in [
        ("لنگر", "lunger"),
        ("پیٹی", "peti"),
        ("نگ", "Nag"),
        ("پلہ", "Pala"),
    ] {
        let id = confirming(en, |words| {
            masters::save(
                &env.ctx,
                &owner,
                &MasterInput::Packing(PackingInput {
                    id: None,
                    version: None,
                    code: String::new(),
                    name_ur: ur.into(),
                    name_en: en.into(),
                    approx_kg: String::new(),
                    confirmed_rules_words: words.to_vec(),
                }),
            )
        })
        .id();
        ids.packings.insert(en, id);
    }
    for (ur, en) in [("بجلی", "Bijli"), ("کر عیہ", "Kar Aya")] {
        let id = confirming(en, |words| {
            masters::save(
                &env.ctx,
                &owner,
                &MasterInput::ExpenseHead(ExpenseHeadInput {
                    id: None,
                    version: None,
                    code: String::new(),
                    name_ur: ur.into(),
                    name_en: en.into(),
                    confirmed_rules_words: words.to_vec(),
                }),
            )
        })
        .id();
        ids.heads.insert(en, id);
    }
    confirming("Sadam", |words| {
        masters::save(
            &env.ctx,
            &owner,
            &MasterInput::Staff(StaffInput {
                id: None,
                version: None,
                name_ur: "سادام".into(),
                name_en: "Sadam".into(),
                code: String::new(),
                job: "munshi".into(),
                phone: String::new(),
                confirmed_rules_words: words.to_vec(),
            }),
        )
    });

    for (i, (ur, en)) in [("عدنان", "Adnan"), ("عثمان", "Usman")]
        .into_iter()
        .enumerate()
    {
        ids.partners[i] = confirming(en, |words| {
            partners::create(
                &env.ctx,
                &owner,
                &PartnerCreateInput {
                    name_ur: ur.into(),
                    name_en: en.into(),
                    opening_capital: None,
                    opening_capital_where: None,
                    confirmed_rules_words: words.to_vec(),
                },
            )
        })
        .id;
    }
    let [adnan_p, usman_p] = ids.partners;
    partners::set_shares(
        &env.ctx,
        &owner,
        &PartnersSetSharesInput {
            effective_from: "01-09-2026".into(),
            shares: [(adnan_p, "50"), (usman_p, "50")]
                .iter()
                .map(|&(partner_id, share)| ShareInput {
                    partner_id,
                    share: share.to_owned(),
                })
                .collect(),
        },
    )
    .expect("the shares");

    // Cash first, so no opening and no payment takes روکڑ below 0.
    capital(&env, &owner, "01-09-2026", adnan_p, "500,000");
    capital(&env, &owner, "01-09-2026", usman_p, "500,000");

    // Sellers 0010 to 0012, then buyers 0020 to 0024: the codes of the dev database.
    let s = AccountType::Seller;
    let b = AccountType::Buyer;
    let a = &mut ids.accounts;
    a.insert(
        "0010",
        account(
            &env,
            &owner,
            s,
            "فیصل",
            "Faisal",
            "F",
            Some(lahore),
            "",
            "117,040",
        ),
    );
    a.insert(
        "0011",
        account(
            &env,
            &owner,
            s,
            "احسان",
            "Ehsan",
            "",
            Some(krk),
            "",
            "549,560",
        ),
    );
    a.insert(
        "0012",
        account(
            &env,
            &owner,
            s,
            "عدنان",
            "adnan",
            "",
            Some(multan),
            "",
            "32,160",
        ),
    );
    a.insert(
        "0020",
        account(
            &env,
            &owner,
            b,
            "مانی",
            "Mani",
            "",
            Some(islamabad),
            "172,840",
            "",
        ),
    );
    a.insert(
        "0021",
        account(
            &env,
            &owner,
            b,
            "ہارون",
            "Haroon",
            "",
            Some(lahore),
            "316,730",
            "",
        ),
    );
    a.insert(
        "0022",
        account(
            &env,
            &owner,
            b,
            "انس",
            "Ans",
            "",
            Some(lahore),
            "381,260",
            "",
        ),
    );
    a.insert(
        "0023",
        account(
            &env,
            &owner,
            b,
            "عبد رحمان",
            "Abdul Rehman",
            "",
            None,
            "152,900",
            "",
        ),
    );
    a.insert(
        "0024",
        account(
            &env,
            &owner,
            b,
            "نعمان",
            "Noman",
            "",
            Some(lahore),
            "21,600",
            "",
        ),
    );

    let khata_id = confirming("khata Ans", |words| {
        khata::create(
            &env.ctx,
            &owner,
            &KhataCreateInput {
                name_ur: "انس".into(),
                name_en: "Ans".into(),
                note: None,
                confirmed_rules_words: words.to_vec(),
            },
        )
    })
    .account
    .id;
    ids.accounts.insert("khata", khata_id);
    let saeed = confirming("Saeed", |words| {
        lent::person_create(
            &env.ctx,
            &owner,
            &LentPersonCreateInput {
                name_ur: "سعید".into(),
                name_en: "Saeed".into(),
                phone: None,
                staff_id: None,
                confirmed_rules_words: words.to_vec(),
            },
        )
    })
    .account
    .id;
    ids.accounts.insert("saeed", saeed);

    // What the shop owes the transporter, the labour and the munshi (from his بکری lots). Every
    // entry is saved with the clock on its own day, as it was in the dev database: "saved today"
    // is about the day of saving.
    let at = |day: u32, month: u32| set_today(&env, 2026, month, day);
    let line = |code: &str, dr: &str, cr: &str| GeneralLineInput {
        account_id: Some(id_of(&env, code)),
        dr: dr.into(),
        cr: cr.into(),
        narration: None,
    };
    at(2, 9);
    vouchers::general_save(
        &env.ctx,
        &owner,
        &GeneralInput {
            date: "02-09-2026".into(),
            narration: None,
            lines: vec![
                line("01010001", "49,400", ""),
                line("02010001", "", "15,500"),
                line("02010002", "", "31,000"),
                line("02010004", "", "2,900"),
            ],
            confirm_cash_below_zero: true,
        },
    )
    .expect("the payables");

    // The history of the dev database, same days and amounts, same voucher numbers.
    let acc = ids.accounts.clone();
    let (ehsan, ans, mani, faisal) = (acc["0011"], acc["0022"], acc["0020"], acc["0010"]);
    let (bijli, karaya) = (ids.heads["Bijli"], ids.heads["Kar Aya"]);
    at(16, 11);
    payment(&env, &owner, "16-11-2026", ehsan, "100,000");
    receipt(&env, &owner, "16-11-2026", ans, "110,000");

    // The garden of the dev database, with mango that has arrived.
    at(20, 11);
    let garden = confirming("garden", |words| {
        gardens::create(
            &env.ctx,
            &owner,
            &GardenInput {
                name_ur: "پومپ والا باغ".into(),
                name_en: "Pump Wala Bagh".into(),
                confirmed_rules_words: words.to_vec(),
                date: "20-11-2026".into(),
                item_id: Some(ids.items["Mango"]),
                item_ids: Vec::new(),
                rent: "1,450,000".into(),
                season_end: None,
                note: None,
                partners: vec![shop_part(adnan_p, "50"), shop_part(usman_p, "50")],
                paid_now: None,
                paid_now_reason: None,
                parts: Vec::new(),
                confirm_cash_below_zero: true,
            },
        )
    })
    .row;
    at(21, 11);
    for qty in ["50", "20"] {
        gardens::arrivals::save(
            &env.ctx,
            &owner,
            &ArrivalInput {
                garden_id: Some(garden.id),
                date: "21-11-2026".into(),
                sell_date: None,
                item_id: Some(ids.items["Mango"]),
                packing_id: Some(ids.packings["peti"]),
                qty: qty.into(),
                weight: None,
                note: None,
            },
        )
        .expect("mango arrived");
    }

    at(24, 11);
    shop_expense(&env, &owner, "24-11-2026", bijli, "40,000");
    vouchers::save_personal_expense(
        &env.ctx,
        &owner,
        &PersonalExpenseInput {
            date: "24-11-2026".into(),
            partner_id: Some(adnan_p),
            amount: "2,000".into(),
            reason: "گھر".into(),
            return_by: None,
            taken_by: None,
            narration: None,
            confirm_cash_below_zero: true,
        },
    )
    .expect("a drawing");
    at(26, 11);
    shop_expense(&env, &owner, "26-11-2026", karaya, "10,000");
    shop_expense(&env, &owner, "26-11-2026", karaya, "10,000");
    payment(&env, &owner, "26-11-2026", mani, "50,000");
    vouchers::save_money_lent(
        &env.ctx,
        &owner,
        &MoneyLentInput {
            date: "26-11-2026".into(),
            person_account_id: Some(saeed),
            amount: "50,000".into(),
            reason: "ضرورت".into(),
            return_by: None,
            narration: None,
            confirm_cash_below_zero: true,
        },
    )
    .expect("money lent");
    capital(&env, &owner, "26-11-2026", usman_p, "200,000");
    capital(&env, &owner, "26-11-2026", usman_p, "200,000");
    advance(&env, &owner, "26-11-2026", faisal, "100,000");
    at(27, 11);
    capital(&env, &owner, "27-11-2026", adnan_p, "400,000");
    at(3, 12);
    payment(&env, &owner, "03-12-2026", id_of(&env, "02010004"), "2,000");
    payment(&env, &owner, "03-12-2026", mani, "200,000");
    advance(&env, &owner, "03-12-2026", faisal, "17,000");
    at(9, 12);
    receipt(&env, &owner, "09-12-2026", ans, "4,000");
    at(10, 12);
    receipt(&env, &owner, "10-12-2026", ans, "10,000");

    set_today(&env, TODAY.0, TODAY.1, TODAY.2);
    day::close(
        &env.ctx,
        &owner,
        &DayCloseInput {
            up_to: "10-12-2026".into(),
        },
    )
    .expect("the days up to 10-12");

    let names = names_of(&dir);
    // Flush the WAL into the file, so a copy of the one file is the whole database.
    raw(&dir)
        .execute_batch("PRAGMA wal_checkpoint(TRUNCATE);")
        .expect("a checkpoint");
    let snapshot = dir.path().join("snapshot.db");
    std::fs::copy(dir.path().join("data").join("mandi.db"), &snapshot).expect("the snapshot");
    Master {
        snapshot,
        _dir: dir,
        ids,
        names,
    }
}

/// The sellers and buyers only the second books have (plan 114 Section 21 point 6): a seller "علی", a buyer "عثمان"
/// who is also a partner, names that sound alike, and a longer list. In the order they are added, so their codes are
/// the next of each series: sellers 0013 to 0019, buyers 0025 to 0029 and 00210 to 00215.
const MORE_PARTIES: [(AccountType, &str, &str, &str); 18] = [
    (AccountType::Seller, "علی", "Ali", "90,000"),
    (AccountType::Seller, "احسن", "Ahsan", "15,000"),
    (AccountType::Seller, "حامد", "Hamid", "40,000"),
    (AccountType::Seller, "یاسر", "Yasir", "10,000"),
    (AccountType::Seller, "غلام رسول", "Ghulam Rasool", "65,000"),
    (AccountType::Seller, "اکبر علی", "Akbar Ali", "20,000"),
    (AccountType::Seller, "کاشف", "Kashif", "8,000"),
    (AccountType::Buyer, "عثمان", "Usman", "45,000"),
    (AccountType::Buyer, "عمران", "Imran", "12,000"),
    (AccountType::Buyer, "عمر", "Umar", "8,000"),
    (AccountType::Buyer, "رشید", "Rasheed", "60,000"),
    (AccountType::Buyer, "راشد", "Rashid", "5,000"),
    (AccountType::Buyer, "حمزہ", "Hamza", "14,000"),
    (AccountType::Buyer, "اسلم", "Aslam", "22,000"),
    (AccountType::Buyer, "اکرم", "Akram", "18,500"),
    (AccountType::Buyer, "بلال", "Bilal", "75,000"),
    (AccountType::Buyer, "شفیق", "Shafiq", "30,000"),
    (AccountType::Buyer, "منصور", "Mansoor", "9,000"),
];

/// The second books: the first ones and more records on top, so every id of the first books means the same record
/// here. The first books do not change.
#[allow(dead_code)]
pub fn his_books(base: &Master) -> Master {
    let (dir, env, owner) = copy(base);
    for (kind, ur, en, opening) in MORE_PARTIES {
        let (dr, cr) = match kind {
            AccountType::Buyer => (opening, ""),
            _ => ("", opening),
        };
        account_on(&env, &owner, TODAY_TEXT, kind, ur, en, "", None, dr, cr);
    }
    for (ur, en) in [("چائے", "Chai"), ("ٹیلی فون", "Telephone")] {
        confirming(en, |words| {
            masters::save(
                &env.ctx,
                &owner,
                &MasterInput::ExpenseHead(ExpenseHeadInput {
                    id: None,
                    version: None,
                    code: String::new(),
                    name_ur: ur.into(),
                    name_en: en.into(),
                    confirmed_rules_words: words.to_vec(),
                }),
            )
        });
    }
    confirming("Nadeem", |words| {
        lent::person_create(
            &env.ctx,
            &owner,
            &LentPersonCreateInput {
                name_ur: "ندیم".into(),
                name_en: "Nadeem".into(),
                phone: None,
                staff_id: None,
                confirmed_rules_words: words.to_vec(),
            },
        )
    });
    let names = names_of(&dir);
    raw(&dir)
        .execute_batch("PRAGMA wal_checkpoint(TRUNCATE);")
        .expect("a checkpoint");
    let snapshot = dir.path().join("snapshot.db");
    std::fs::copy(dir.path().join("data").join("mandi.db"), &snapshot).expect("the snapshot");
    Master {
        snapshot,
        _dir: dir,
        ids: base.ids.clone(),
        names,
    }
}

/// Every record a card can name, by table: id → [code, Urdu name, English name].
fn names_of(dir: &TempDir) -> serde_json::Value {
    let conn = raw(dir);
    let table = |sql: &str| {
        let mut stmt = conn.prepare(sql).expect("a list");
        let mut rows = stmt.query([]).expect("rows");
        let mut out = serde_json::Map::new();
        while let Some(r) = rows.next().expect("a row") {
            let id: i64 = r.get(0).expect("id");
            let code: Option<String> = r.get(1).expect("code");
            let ur: String = r.get(2).expect("ur");
            let en: String = r.get(3).expect("en");
            out.insert(id.to_string(), serde_json::json!([code, ur, en]));
        }
        serde_json::Value::Object(out)
    };
    serde_json::json!({
        "accounts": table("SELECT id, code, name_ur, name_en FROM accounts"),
        "partners": table("SELECT id, NULL, name_ur, name_en FROM partners"),
        "expense_heads": table("SELECT id, code, name_ur, name_en FROM expense_heads"),
        "items": table("SELECT id, code, name_ur, name_en FROM items"),
        "packings": table("SELECT id, code, name_ur, name_en FROM packings"),
        "cities": table("SELECT id, code, name_ur, name_en FROM cities"),
        "ventures": table("SELECT id, kind, name_ur, name_en FROM ventures"),
        "staff": table("SELECT id, NULL, name_ur, name_en FROM staff"),
    })
}

/// A row's own copy of the books, signed in, on 11-12-2026.
pub fn copy(master: &Master) -> (TempDir, TestEnv, Actor) {
    let dir = tempfile::tempdir().expect("a folder for the copy");
    std::fs::create_dir_all(dir.path().join("data")).expect("the data folder");
    std::fs::copy(&master.snapshot, dir.path().join("data").join("mandi.db")).expect("the copy");
    let env = TestEnv::new(dir.path()).expect("open the copy");
    set_today(&env, TODAY.0, TODAY.1, TODAY.2);
    login_owner(&env);
    let owner = auth::require(&env.ctx).expect("the Owner");
    (dir, env, owner)
}

/// What a row needs to exist before its message (the `setup` column).
pub fn apply_setup(env: &TestEnv, owner: &Actor, ids: &Ids, setup: &str) {
    match setup {
        "" | "saved_first_turn" => {}
        "today_receipt_haroon_10000" => {
            receipt(env, owner, TODAY_TEXT, ids.accounts["0021"], "10,000");
        }
        // A trip of today with goods: 80 مالٹا at 1,200, 40 for our shop and 40 for another shop.
        "open_trip_goods" => {
            let trip = trips::create(
                &env.ctx,
                owner,
                &TripInput {
                    date: TODAY_TEXT.into(),
                    market: Some("Lahore".into()),
                    sent_person: None,
                    note: None,
                    partners: vec![
                        shop_part(ids.partners[0], "50"),
                        shop_part(ids.partners[1], "50"),
                    ],
                },
            )
            .expect("an open trip");
            purchases::save(
                &env.ctx,
                owner,
                &PurchaseInput {
                    trip_id: Some(trip.id),
                    date: TODAY_TEXT.into(),
                    supplier: None,
                    item_id: Some(ids.items["Malta"]),
                    packing_id: Some(ids.packings["peti"]),
                    qty: "80".into(),
                    weight: None,
                    sell_date: None,
                    rate: "1,200".into(),
                    freight: None,
                    labour: None,
                    other_cost: None,
                    note: None,
                    parts: Vec::new(),
                    confirm_cash_below_zero: true,
                    other_qty: Some("40".into()),
                    shop_name: None,
                },
            )
            .expect("goods of the trip");
        }
        other => panic!("unknown setup {other}"),
    }
}

/// The path of the live results, if the test was asked to write them.
pub fn path_of(name: &str) -> Option<PathBuf> {
    std::env::var(name)
        .ok()
        .map(|p| Path::new(&p).to_path_buf())
}
