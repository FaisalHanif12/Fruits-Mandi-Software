# Architecture and Diagrams
# Mandi Software for Commission Agents (آڑھتی)

| | |
|---|---|
| Version | 1.33 (plan 113 of 07-12-2026; plan 95 of 23-11-2026; plan 85 of 20-11-2026; plans 80 and 81 of 19 and 20-11-2026; Umar's changes of 14-10-2026, 15-10-2026, 18-10-2026, 19-10-2026, 22-10-2026, 27-10-2026, 30-10-2026, 31-10-2026, 01-11-2026, 02-11-2026, 03-11-2026, 09-11-2026, 12-11-2026 13-11-2026, 14-11-2026 and 17-11-2026, and his answers of 15-10-2026) |
| Date | 12 November 2026 |
| Status | Final for build |
| Derived from | PRD v1.43 (the master), NFR v1.17, Tech Stack v1.10, Code Standards v1.23 |
| Diagram format | Mermaid (renders on GitHub, in VS Code, and is readable by Claude Code as text) |

---

## 0. How to read this document

Every diagram comes from a section of the PRD. The heading of each diagram names that section, so a builder can go from a requirement to its design and back. Section 15 is the full data dictionary that the first database migration is built from.

| # | Diagram | From PRD |
|---|---|---|
| 1 | System context | 1, 20 |
| 2 | Containers (inside the app) | Tech Stack 1 |
| 3 | Backend layers and crates | Tech Stack 5.4 |
| 4 | Frontend structure | Tech Stack 5.3, PRD 5, 7 |
| 5 | Screen and navigation map | 5 |
| 6 | Module interconnection | 6 |
| 7 | Save a بکری (preview and save) | 12.5, 12.6 |
| 8 | Charge rule resolution | 11 |
| 9 | Journal of a بکری posting | 12.6 (FR-12.9) |
| 10 | Partner split | 17, 22 (C10, C11) |
| 11 | وصولی with oldest-first matching | 15.2, 13 |
| 12 | Edit and cancel by reversal | 12.9, 6 |
| 13 | Life cycles (بکری, day, lot, backup) | 12, 21, 20 |
| 14 | Backup and restore | 20, NFR 4 |
| 15 | Data model and data dictionary | All modules |
| 16 | Error and validation flow | Code Standards 4 |
| 17 | Deployment | Tech Stack 7 |
| 18 | Language switch | 7.5 |
| 19 | English-to-Urdu typing and learning | 7.4 |
| 20 | Code to party card, short codes and smart search | 7.6 |
| 21 | Ask the app: the model thinks, the app reads and checks | 7.7 |

---

## 1. System context

```mermaid
flowchart LR
    owner["مالک - Owner, the only user"]
    app["Mandi Software - Windows desktop app"]
    printer["Printer - A4 / A5 / 80mm"]
    usb["USB drive"]
    cloud["Cloud storage - Cloudflare R2"]
    update["Update server - signed releases"]
    ai["OpenRouter, Azure endpoint - GPT-6 Luna, zero retention"]

    owner --> app
    app --> printer
    app -- "encrypted daily copy" --> usb
    app -- "encrypted daily copy + readable pack" --> cloud
    app -- "check for updates, Owner approves" --> update
    app -- "the question and the records its tools read, never the fields PRD FR-7.83 keeps back" --> ai
```

The app works fully offline. Internet is only used for cloud backup, update checks and the questions of the question panel (PRD 7.7, NFR-SEC-9). Without internet, every screen works and the quick questions still answer. For a question, the model reads the records it needs through the app's read-only tools; the app leaves out every field PRD FR-7.83 says never goes, such as phones, addresses, notes and keys.

---

## 2. Containers (inside the app)

```mermaid
flowchart TB
    subgraph PC["Client's Windows computer"]
        subgraph APP["Mandi Software process"]
            FE["Frontend - React + TypeScript in WebView2
            screens, grids, keyboard engine,
            Urdu and English text, direction"]
            CMD["Tauri command layer
            sign-in check, input parsing"]
            BE["Backend - Rust crates
            services, domain rules, reports, backup,
            search index, translit"]
        end
        DB[("SQLite database
        mandi.db")]
        LB[("Local backups folder")]
        LOG[("Log files")]
        KEY["Windows Credential Manager
        cloud key, backup key, hash-chain key"]
    end
    CLOUD[("Cloud storage")]
    USB[("USB drive")]

    FE -- "typed commands, text inputs" --> CMD
    CMD --> BE
    BE -- "results in paisa, error codes" --> FE
    BE --> DB
    BE --> LB
    BE --> LOG
    BE --> KEY
    BE --> CLOUD
    BE --> USB
```

The frontend only talks to the command layer. It never touches the database, files or network.

---

## 3. Backend layers and crates

```mermaid
flowchart TB
    APPC["mandi-app
    Tauri commands - thin"]
    SVC["mandi-services
    one transaction per user action,
    search index, read-only assist queries"]
    REP["mandi-reports
    report queries, print data, Excel"]
    BAK["mandi-backup
    local, USB, cloud, restore, verify"]
    DOM["mandi-domain
    pure business rules: rules engine, bikri maths,
    journal builder, partner split, matching"]
    DBC["mandi-db
    SQLite, migrations, repositories"]
    AST["mandi-assistant
    ask the app: read-only tools, checks,
    answers, OpenRouter client - no money maths"]
    CORE["mandi-core
    money: Paisa, Bps, round_to_rupee, parsing
    dates, ids, Urdu and English search keys, translit,
    amount in words (Urdu, English), validation"]

    APPC --> SVC
    APPC --> REP
    APPC --> BAK
    APPC --> AST
    AST --> SVC
    AST --> REP
    SVC --> DOM
    SVC --> DBC
    REP --> DBC
    REP --> CORE
    BAK --> DBC
    BAK --> CORE
    DOM --> CORE
    DBC --> CORE
```

Arrows only point down. `mandi-domain` never depends on `mandi-db`. `mandi-assistant` only reads through `mandi-services` and `mandi-reports` and holds no money maths; its calculator and estimator are `domain::figures` and `domain::forecast`, reached through `mandi-services` (Code Standards Q5, M14). All money maths sits in `mandi-core::money` and `mandi-domain`.

### 3.1 Inside a module (example: bikri)

```mermaid
flowchart LR
    C["app/commands/bikri.rs
    bikri_preview, bikri_save, bikri_later_sale,
    bikri_edit, bikri_cancel, bikri_find"]
    S["services/bikri
    preview(), save(), later_sale(), edit(), cancel()"]
    D1["domain/rules
    resolve_charge()"]
    D2["domain/bikri
    calc_line(), calc_lot(), calc_posting()"]
    D3["domain/ledger
    build_bikri_entry(), build_reversal()"]
    D4["domain/partners
    split_income()"]
    D5["domain/matching
    match_bills(), match_advances()"]
    R["db/bikri, db/ledger,
    db/partners, db/analytics, db/matching"]

    C --> S
    S --> D1
    S --> D2
    S --> D3
    S --> D4
    S --> D5
    S --> R
```

---

## 4. Frontend structure

```mermaid
flowchart TB
    MAIN["main.tsx"] --> APPSHELL["app/
    App, router, providers,
    layout: MainNav, SideMenu, StatusBar,
    TopBar: search, attention bell, language switch"]
    APPSHELL --> FEAT["features/
    one folder per module:
    auth, dashboard, masters, rules, bikri, party_ledgers,
    vouchers, cashbook, fruit, gardens, trips, purchases,
    partners, analytics, reports, backup, settings, audit"]
    FEAT --> SHARED["shared/
    ui design system: AccountPicker, PartyCard,
    RomanUrduInput, NamePair, CalcInfo;
    grid, keyboard engine, urdu typing,
    i18n helpers: displayName, direction;
    format, api client"]
    FEAT --> I18N["i18n/ - Fluent ur and en files
    also embedded into the backend at build time"]
    FEAT --> BIND["bindings/ - types generated from Rust"]
    SHARED --> TOK["styles/tokens.css - the only place for colours, spacing, sizes"]
    FEAT -- "api.ts calls" --> TAURI["Tauri commands"]
```

Each feature folder has the same inside: `pages/`, `components/`, `hooks/`, `api.ts`, `schemas.ts`, `routes.tsx`, `index.ts`.

---

## 5. Screen and navigation map (PRD 5)

```mermaid
flowchart RL
    LOGIN["لاگ ان"] --> DASH["ڈیش بورڈ"]
    DASH --> NAV{{"Main navigation"}}
    NAV --> IDX["انڈکس"]
    NAV --> BIK["بکری"]
    NAV --> ROK["روکڑ"]
    NAV --> GRD["باغات"]
    NAV --> TRP["مارکیٹ سفر"]
    NAV --> PRT["شراکت دار"]
    NAV --> ANL["تجزیات"]
    NAV --> REP["رپورٹ"]
    NAV --> BAK["بیک اپ"]
    NAV --> SET["ترتیبات"]
    DASH -.-> TOP["Top bar on every screen:
    search, توجہ طلب bell, اردو | English"]

    IDX --> IDX1["Chart of accounts: Head, Control, Tree"]
    IDX --> IDX2["Accounts - sellers 0010, buyers 0020, chukta 0030"]
    IDX --> IDX3["Items, Packing, City, اڈا, مارکہ, Store, Narration, Expense heads, Staff"]
    IDX --> IDX4["کمیشن اصول - rules"]

    BIK --> B1["بکری بک"]
    BIK --> B3["وصولی / اگراہی"]
    BIK --> B4["ادائیگی"]
    BIK --> B5["پیشگی کھاتہ"]
    BIK --> B6["پچھلی بکری - past sales"]
    BIK --> B7["پارٹی کھاتے - party ledgers"]
    BIK --> B8["باقی مال"]
    GRD --> G1["Gardens list; one garden: installments, costs,
    sales in another shop, running balance, closing"]
    TRP --> T1["Trips list; one trip: خریداری, trip costs,
    sales in another shop, stock, write-off, result"]
    PRT --> P1["Partner setup, overview, capital, statement"]

    ROK --> R1["روکڑ بک"]
    ROK --> R2["خرچہ - one screen:
    دکان خرچہ, ذاتی خرچہ, واپسی"]
    ROK --> R6["پھل - fruit taken, a tab next to خرچہ"]
    ROK --> R3["ادھار رقم"]
    ROK --> R5["الگ کھاتہ"]
    ROK --> R4["جنرل"]
    ROK -.-> B3
    ROK -.-> B4
    ROK -.-> B5
```

Dotted lines: the same screens are reachable from روکڑ (PRD FR-15.10). B3, B4 and B5 are one voucher screen, opened with its type already chosen. Related entries share one screen with a type list at the top (PRD FR-7.67): R2 holds دکان خرچہ and ذاتی خرچہ, R3 lent and returned, R5 paid out and received, G1 a garden's entries, T1 a trip's entries (v1.6).

---

## 6. Module interconnection (PRD 6)

Every action is a posting event. Each arrow is written inside that action's single save.

```mermaid
flowchart LR
    SAVE_BIKRI(["Save بکری / later sale"])
    EDIT(["Edit or cancel"])
    SAVE_REC(["Save وصولی"])
    SAVE_PAY(["Save ادائیگی"])
    SAVE_ADV(["Save پیشگی"])
    SAVE_SHOP(["Save خرچہ as دکان خرچہ"])
    SAVE_PERS(["Save خرچہ as ذاتی خرچہ or واپسی"])
    SAVE_LENT(["Save ادھار رقم or its واپسی"])
    SAVE_PUR(["Save a trip purchase or trip cost,
    or a garden installment or cost"])
    SAVE_OTHER(["Sale in another shop
    (trip or garden)"])
    SAVE_GCLOSE(["Close a garden"])
    SAVE_FRUIT(["Save پھل"])
    SAVE_CAP(["Save سرمایہ جمع or واپسی"])
    SAVE_GEN(["Save جنرل"])
    DAYC(["Day close"])

    JRN[("Journal - ledgers,
    روزنامچہ, trial balance, cash")]
    SPLIT[("Partner share rows")]
    STOCK[("Stock moves")]
    FACTS[("Analytics facts - sales")]
    MATCH[("Bill and advance matching")]
    AUD[("Audit log")]
    DAYS[("Closed-up-to date")]
    BACKUP[("Cloud backup job")]
    DASHV["Dashboard, اگراہی list,
    payables, advances, analytics, reports"]

    SAVE_BIKRI --> JRN & SPLIT & STOCK & FACTS & MATCH & AUD
    EDIT --> JRN & SPLIT & STOCK & FACTS & MATCH & AUD
    SAVE_REC --> JRN & MATCH & AUD
    SAVE_PAY --> JRN & MATCH & AUD
    SAVE_ADV --> JRN & MATCH & AUD
    SAVE_SHOP --> JRN & SPLIT & AUD
    SAVE_PERS --> JRN & AUD
    SAVE_LENT --> JRN & SPLIT & AUD
    SAVE_PUR --> JRN & STOCK & AUD
    SAVE_OTHER --> JRN & STOCK & AUD
    SAVE_GCLOSE --> JRN & AUD
    SAVE_FRUIT --> JRN & STOCK & AUD
    SAVE_CAP --> JRN & AUD
    SAVE_GEN --> JRN & SPLIT & MATCH & AUD
    SAVE_ACC(["Save or edit an account"]) --> JRN & AUD & SIDX[("Search index - after commit")]
    SAVE_DEAD(["Move to dead amount or make active"]) --> AUD & DASHV
    DAYC --> DAYS & BACKUP & AUD

    JRN & SPLIT & STOCK & FACTS & MATCH --> DASHV
```

Sales analytics read `analytics_facts`. Expense and profit analytics read the journal and partner share rows (PRD FR-18.6). Garden, trip and fruit analytics read their own tables and the journal lines of the 0604 and 0306 accounts. No screen keeps its own totals (PRD FR-6.1). A garden or trip payment from pockets only writes no journal entry (PRD FR-12.30).

---

## 7. Save a بکری: live preview and save (PRD 12.5, 12.6)

```mermaid
sequenceDiagram
    actor U as Munshi
    participant FE as Frontend - بکری بک
    participant CMD as Command layer
    participant SVC as services::bikri
    participant DOM as domain - rules, bikri, ledger, partners, matching
    participant DB as SQLite

    U->>FE: types buyer, qty, rate
    FE->>CMD: bikri_preview(draft as text), 50 ms after the last key
    CMD->>CMD: sign-in check, parse text to Paisa, Bps, Grams
    CMD->>SVC: preview(draft)
    SVC->>DB: read rules, partner shares, accounts (read only)
    SVC->>DOM: calc_posting(draft, rules, shares)
    DOM-->>SVC: lines, lots, summary, journal, split
    SVC-->>FE: summary in paisa + any warnings
    FE-->>U: live summary and partner split update

    U->>FE: F10 save
    FE->>CMD: bikri_save(draft)
    CMD->>SVC: save(draft)
    SVC->>DB: BEGIN
    SVC->>DOM: calc_posting(...) - same function as preview
    SVC->>DOM: build_bikri_entry(...) - sale part + cash part
    DOM-->>SVC: balanced entry or error
    SVC->>DB: assign بکری number and lot counters, insert bikri_entries, lots, sales with snapshots
    SVC->>DB: insert journal entry (draft) and its lines
    SVC->>DB: update entry to posted - trigger checks balance
    SVC->>DB: insert partner share rows, stock moves, analytics facts
    SVC->>DOM: match_bills, match_advances
    SVC->>DB: insert matching rows, audit entry, delete draft
    SVC->>DB: COMMIT
    SVC-->>FE: saved, بکری number
    FE-->>U: toast "بکری محفوظ ہو گئی", next بکری ready
```

If anything fails before COMMIT, the whole save is rolled back and the user sees one clear Urdu message (NFR-REL-1).

---

## 8. Charge rule resolution (PRD 11)

Used for every allowed charge (PRD 11.2). The rule date is the posting date. The party is the seller for seller-side charges and the buyer for buyer-side charges.

```mermaid
flowchart TD
    START(["Need: side, charge, party, item, posting date"]) --> ALLOW{"Charge allowed for this side?
    PRD 11.2"}
    ALLOW -- no --> NA(["Not possible - the rule screen never offers it"])
    ALLOW -- yes --> P1{"Manual value on the line?
    only commission and لاگا, allowed by default"}
    P1 -- yes --> USE1["Use manual value, method دستی"]
    P1 -- no --> P2{"Active rule for party + item on the date?"}
    P2 -- yes --> USE2["Use party + item rule"]
    P2 -- no --> P3{"Active rule for party only?"}
    P3 -- yes --> USE3["Use party rule"]
    P3 -- no --> P4{"Active rule for item only?"}
    P4 -- yes --> USE4["Use item rule"]
    P4 -- no --> P5{"Active rule for the item's group?
    پھل or سبزی"}
    P5 -- yes --> USE5["Use item group rule
    e.g. fruit: لاگا 8 per نگ"]
    P5 -- no --> USE6["Use global default for the side and charge
    seller 6%, buyer 6%; لاگا, مزدوری, منشیانہ, فون 0"]
    USE1 & USE2 & USE3 & USE4 & USE5 & USE6 --> M{"Method?"}
    M -- "فیصد" --> PCT["apply_bps: round_to_rupee(base × bps ÷ 10,000)"]
    M -- "فی نگ" --> PU["qty × value
    line qty for line charges, received qty for lot charges"]
    M -- "فی لاٹ" --> PL["value, once per lot, first posting only"]
    PCT & PU & PL --> SNAP["Save method, value, rule id and amount - snapshot"]
```

Tie rule: two rules at the same level overlapping in dates, the newer one wins (FR-11.5): the later start date, and on the same start date the one saved last. There is no party + item group level: a rule with a party never has an item group (PRD 11.1). Unchanged lines in an edit skip this whole flow and keep their snapshot (FR-12.20).

---

## 9. Journal of a بکری posting (PRD FR-12.9)

```mermaid
flowchart TD
    IN(["Calculated posting: lines, lots, totals"]) --> L1["Sale part - for each sale line"]
    L1 --> DRB["Line's buyer account بنام buyer_total
    own account, نقدی منڈی, or چکتا کھاتہ with person key"]
    IN --> L2["Sale part - for each lot"]
    L2 --> CRS["Seller جمع seller credit C8; a garden lot: the garden's account
    a trip's own lot: each trip partner's 0604 جمع his % (C25)
    بنام if negative; cost of trip goods C21 is stored, never posted"]
    IN --> INC["Income جمع: کمیشن بیوپاری, کمیشن گاہک, لاگا, فون, ریٹ فرق
    Payables جمع: مزدوری, کرایہ if paid by آڑھتی, منشیانہ, کرایہ سٹور
    lot charges only in the first posting"]
    IN --> L3["Cash part"]
    L3 --> CSH["Each lot with نقد: seller بنام, روکڑ جمع"]
    L3 --> CSB["Each line with paid above 0: روکڑ بنام paid, same buyer account جمع paid"]
    DRB & CRS & INC & CSH & CSB --> CHK{"Σ بنام = Σ جمع ?"}
    CHK -- yes --> OK(["Write entry as draft, lines, then mark posted"])
    CHK -- no --> ERR(["ERR_JOURNAL_UNBALANCED - nothing saved"])
```

Worked check from PRD 4.4. Sale part: بنام 12,880 + 18,684 = 31,564; جمع 24,316 + 1,764 + 1,764 + 400 + 20 + 250 + 3,000 + 50 = 31,564. Cash part adds 5,000 on each side. Whole entry 36,564 = 36,564.

No journal line holds a negative number. A negative amount (for example a negative seller credit or a negative ریٹ فرق) is written on the opposite side.

---

## 10. Partner split (PRD 17, C10, C11)

```mermaid
flowchart TD
    A(["Amount to split from one posting
    income: e.g. 3,948 / shop expense: e.g. 3,000"]) --> S{"Sign?"}
    S -- "expense or negative" --> ABS["Work with the absolute amount,
    make every part negative at the end"]
    S -- "income, positive" --> B
    ABS --> B["Load partner shares active on the posting date
    e.g. الف 4000 bps, ب 3000, ج 3000"]
    B --> C{"Shares total 10,000 bps?"}
    C -- no --> E(["ERR_SHARES_NOT_100 - save blocked"])
    C -- yes --> D["For each partner:
    part = floor(amount × bps ÷ 10,000) whole rupees
    1,579 / 1,184 / 1,184"]
    D --> F["leftover = amount − Σ parts
    3,948 − 3,947 = 1"]
    F --> G["Leftover to the partner with the largest share
    tie: partner created first
    الف 1,580"]
    G --> H{"Σ parts = amount ?"}
    H -- yes --> I(["Write one share row per partner, with the sign"])
    H -- no --> J(["Internal error - nothing saved"])
```

Example of the negative case (E2E-20): an expense of 3,384 splits as 1,354 / 1,015 / 1,015 and is recorded as −1,354 / −1,015 / −1,015.

---

## 11. وصولی with oldest-first matching (PRD 15.2, 13)

```mermaid
sequenceDiagram
    actor U as Munshi
    participant FE as Frontend - وصولی
    participant SVC as services::vouchers
    participant DOM as domain::matching
    participant DB as SQLite

    U->>FE: picks buyer اکرم, amount 10,000
    FE->>SVC: vouchers_save_receipt
    SVC->>DB: BEGIN
    SVC->>DB: read open bills for the account, oldest first
    Note over SVC,DB: bills = debit journal lines on the account: sale lines, openings, cash lent, جنرل debits
    SVC->>DOM: match_bills(10,000, open bills)
    DOM-->>SVC: bill 1: 10,000 of 12,880, remaining 2,880
    SVC->>DB: insert voucher, journal entry: روکڑ بنام, اکرم جمع
    SVC->>DB: insert bill_allocations rows
    SVC->>DB: audit entry
    SVC->>DB: COMMIT
    SVC-->>FE: new balance 2,880, aging updated
```

Money paid on the spot does not come through this flow: the بکری save pins its credit line to that line's own bill (PRD FR-12.44). What is left of the bill is a normal open bill. If the amount is more than all open bills, the extra stays as the buyer's credit and is matched to his next bill (FR-15.5). Advances to sellers use the same flow with `match_advances` (FR-15.8).

---

## 12. Edit and cancel by reversal (PRD 12.9)

```mermaid
flowchart TD
    S(["Edit one posting, or cancel the whole بکری"]) --> D{"Every affected posting date open?"}
    D -- no --> O(["Owner must reopen the day first - FR-21.2.
    No other path."])
    D -- yes --> R["Write a reversal entry for each affected posting, same date:
    journal lines swapped, share rows negated,
    stock moves reversed, facts with sign −1"]
    R --> M["Set matching rows of those postings to inactive;
    their receipts become unmatched credit"]
    M --> K{"Edit or cancel?"}
    K -- cancel --> C["Mark بکری منسوخ"]
    K -- edit --> N["Post the new version, same date.
    Unchanged lines keep their stored values.
    Changed or new lines look up rules again;
    a change of only the buyer or only the seller
    looks up that side's rules only (FR-12.20)."]
    C & N --> RM["Re-run matching for each affected party, oldest first"]
    RM --> A["Audit entry with old and new values and reason"]
    A --> Z(["Commit - all or nothing"])
```

Posted journal lines are never changed or deleted, only reversed.

---

## 13. Life cycles

### 13.1 بکری

```mermaid
stateDiagram-v2
    [*] --> Draft: new بکری, kept in the drafts table, no number yet
    Draft --> Draft: typing, auto-save every 5 s
    Draft --> Saved: first save, number given, first posting
    Draft --> [*]: discarded by user
    Saved --> Saved: later sale - new posting
    Saved --> Saved: edit of an open-day posting - reversal + new posting
    Saved --> Cancelled: cancel, all its posting days open
    Cancelled --> [*]
```

### 13.2 Days (one "closed up to" date)

```mermaid
stateDiagram-v2
    [*] --> Open: any date after the closed-up-to date, up to today
    Open --> Closed: day close, oldest open day first, trial balance 0
    Closed --> Open: Owner reopens this date - every later date reopens too
    Closed --> [*]
```

### 13.3 Lot stock

```mermaid
stateDiagram-v2
    [*] --> Received: lot saved
    Received --> PartSold: some sold
    Received --> SoldOut: all sold
    Received --> WrittenOff: whole balance written off
    PartSold --> SoldOut: rest sold in a later sale
    PartSold --> WrittenOff: rest written off with a reason
    PartSold --> Received: sales reversed by edit or cancel
    SoldOut --> PartSold: some sales reversed by edit or cancel
    WrittenOff --> PartSold: write-off undone
    SoldOut --> [*]
    WrittenOff --> [*]
```

### 13.4 Backup job

```mermaid
stateDiagram-v2
    [*] --> Scheduled
    Scheduled --> Snapshotting: time reached or app exit
    Snapshotting --> Verifying: consistent copy made
    Verifying --> Failed: check or counts mismatch
    Verifying --> DoneLocal: local target - kept as a plain copy
    Verifying --> Compressing: USB or cloud target
    Compressing --> Encrypting
    Encrypting --> DoneUsb: USB target
    Encrypting --> Uploading: cloud target
    Uploading --> Retrying: no internet
    Retrying --> Uploading: every 10 minutes
    Uploading --> DoneCloud: upload confirmed by checksum
    Failed --> Scheduled: alert shown
    DoneLocal --> Scheduled
    DoneUsb --> Scheduled
    DoneCloud --> Scheduled
```

---

## 14. Backup and restore (PRD 20, NFR 4)

```mermaid
sequenceDiagram
    participant T as Scheduler
    participant B as mandi-backup
    participant W as Hidden print window
    participant DB as SQLite
    participant L as Local folder
    participant U as USB
    participant C as Cloud

    T->>B: closing time reached, or app exit (exit waits for this)
    B->>DB: online backup API - consistent snapshot while the app runs
    B->>B: open snapshot, full integrity check, record counts, blake3 checksum
    B->>L: keep plain snapshot, prune to last 48
    B->>W: render روزنامچہ print template, PrintToPdf
    W-->>B: روزنامچہ PDF
    B->>B: build spreadsheets with rust_xlsxwriter, headings from Fluent
    B->>B: compress snapshot with zstd, encrypt with age key from Credential Manager
    B->>U: copy if a USB drive is present, prune to last 30
    B->>C: upload encrypted snapshot + readable pack
    C-->>B: stored, checksum matches
    B->>DB: write backup_log row
    Note over B,C: If upload fails, retry every 10 minutes. Status bar red after 24 hours.
```

The 15-minute local copies follow only the first four steps.

Restore:

```mermaid
sequenceDiagram
    actor O as Owner
    participant FE as Backup screen
    participant B as mandi-backup
    participant DB as SQLite

    O->>FE: pick a backup, enter key if from cloud or USB
    FE->>B: backup_restore_preview
    B-->>FE: date, totals, what will be lost
    O->>FE: confirm
    FE->>B: backup_restore
    B->>B: safety backup of current data
    B->>B: decrypt, decompress, integrity check
    B->>DB: close, replace file, reopen, run migrations if older version
    B-->>FE: restored, totals shown for checking
```

---

## 15. Data model

### 15.1 Diagram (main relationships)

System columns are left out to keep the diagram readable.

```mermaid
erDiagram
    ACCOUNT_HEADS ||--o{ ACCOUNT_CONTROLS : has
    ACCOUNT_CONTROLS ||--o{ ACCOUNTS : has
    ACCOUNTS ||--o| ACCOUNTS : "linked seller-buyer"
    ITEMS ||--o{ CHARGE_RULES : "for item"
    ACCOUNTS ||--o{ CHARGE_RULES : "for party"

    BIKRI_ENTRIES ||--|{ BIKRI_LOTS : has
    BIKRI_LOTS ||--|{ BIKRI_SALES : has
    ACCOUNTS ||--o{ BIKRI_LOTS : seller
    ACCOUNTS ||--o{ BIKRI_SALES : buyer
    ITEMS ||--o{ BIKRI_LOTS : item
    CHARGE_RULES ||--o{ BIKRI_SALES : "snapshot from"

    JOURNAL_ENTRIES ||--|{ JOURNAL_LINES : has
    JOURNAL_ENTRIES ||--o| JOURNAL_ENTRIES : "reverses"
    BIKRI_ENTRIES ||--|{ JOURNAL_ENTRIES : "postings"
    VOUCHERS ||--|{ JOURNAL_ENTRIES : "postings"
    BIKRI_SALES }o--|| JOURNAL_ENTRIES : "posted in"
    ACCOUNTS ||--o{ JOURNAL_LINES : on

    JOURNAL_LINES ||--o{ BILL_ALLOCATIONS : "bill"
    JOURNAL_LINES ||--o{ BILL_ALLOCATIONS : "payment"
    JOURNAL_LINES ||--o{ ADVANCE_ALLOCATIONS : "advance"
    JOURNAL_LINES ||--o{ ADVANCE_ALLOCATIONS : "seller credit"

    PARTNERS ||--|{ PARTNER_SHARES : "share history"
    PARTNERS ||--o{ PARTNER_SHARE_ROWS : earns
    JOURNAL_ENTRIES ||--o{ PARTNER_SHARE_ROWS : "split of"

    BIKRI_SALES ||--|{ ANALYTICS_FACTS : "fact rows"
    BIKRI_LOTS ||--|{ STOCK_MOVES : moves
    PURCHASES ||--o{ BIKRI_LOTS : "own lots"
    PURCHASES ||--|{ STOCK_MOVES : moves
    VENTURES ||--|{ VENTURE_PARTNERS : "shares and sources"
    VENTURES ||--o{ VENTURE_ENTRIES : "payments, sales elsewhere, closing"
    VENTURE_ENTRIES ||--|{ VENTURE_ENTRY_PARTS : "one part per partner"
    VENTURES ||--o{ PURCHASES : "a trip's purchases"
    PARTNERS ||--o{ VENTURE_PARTNERS : in
    FRUIT_TAKES }o--o| BIKRI_LOTS : "taken from"
    USERS ||--o{ AUDIT_LOG : did
```

### 15.2 Rules for every table

- Every table has these system columns: `id INTEGER PRIMARY KEY`, `created_at TEXT`, `created_by INTEGER`, `updated_at TEXT`, `updated_by INTEGER`, `version INTEGER`.
- All tables are `STRICT`. Foreign keys are on.
- Money columns are `INTEGER` paisa, end in `_paisa`, and are always a multiple of 100 (`CHECK (x_paisa % 100 = 0)`).
- Rates end in `_bps` (`INTEGER`, 1% = 100). Weights end in `_grams` (`INTEGER`). Dates end in `_date` (`TEXT YYYY-MM-DD`). Times end in `_at` (`TEXT`, UTC).
- Every named record has `name_ur` and `name_en`, both `NOT NULL` (PRD FR-7.24, Code Standards 4.2), plus three indexed search columns built only by `core::text`: `search_ur` (normalised Urdu), `search_en` (lower-case English) and `search_phonetic`. Below, "+ search columns" means these three.
- Migration 0020 (v1.20, PRD FR-13.9): renames every `pukhta_*` column to `chukta_*` and `is_pukhta_khata` to `is_chukta_khata`, renames the account 0030, makes 0031 inactive and renames it to say it is an old closed account, fills `chukta_buyers` from the distinct people of old lines on 0030, and renames `is_pukhta_party` to `was_one_time_party` (a column of the old mark, never read again), so those accounts stay as plain sellers or buyers. Migrations 0001 to 0019 are never edited, so the old word stays in them. No posted entry, amount or chain hash changes.
- Append-only tables (Code Standards B17): `journal_lines`, `audit_log`, `partner_share_rows`, `stock_moves`, `analytics_facts`. `journal_entries` allows only `draft` to `posted`.

### 15.3 Security, settings, operations

| Table | Columns (besides system columns) |
|---|---|
| `users` | One row only, the Owner (PRD Section 2). `username` (unique), `password_hash`, `display_name`, `role` (kept from migration 0001, always owner; no check reads it), `partner_id` (always null, not used), `is_active`, `failed_attempts`, `locked_until_at`, `last_login_at` |
| `settings` | `key` (unique), `value_json`. Includes `firm_contacts` (up to 6: name_ur, name_en, role (owner, munshi), phone (optional); v1.10) and `trade_mark` (text), printed in every print header (PRD 21, FR-19.13, v1.7), `default_language` (the backup pack language, PRD 21) and the computer-level `login_language` (last language used on this computer, PRD FR-7.30). |
| `audit_log` | `at`, `user_id`, `action`, `entity`, `entity_id`, `old_json`, `new_json`, `reason`, `chain_hash` |
| (settings keys, v1.11) | `partner_code` (Argon2id hash of the 4-digit partner code, PRD FR-17.11) and `partner_code_tries` (wrong tries and the wait until). The unlock lives in the app state only, like the sign-in, and is lost on leaving the section, idle lock, logout or exit. The edit stamp and history (PRD FR-7.71) are read from `audit_log` by entity and entity id; no new table. From v1.25 (PRD v1.36): the settings key `owner_sign` (the Owner's sign for reopening a day, PRD FR-21.4, default "adnan"); the audit entries of a reopen and of the edits saved in that fix carry the sign beside the reason in `new_json`. |
| `day_state` | single row: `closed_up_to_date`. From v1.31 (plan 85) the settings keys `day_manual_reopen` (the days the Owner reopened by hand, kept until a close reaches the last of them; the automatic close leaves them alone) and `day_fix_pending` (a reopen-and-fix in progress, with its token, days, sign and `opened_at`; the automatic close leaves it alone for at most 12 hours) |
| `day_closes` | `entry_date`, `action` (close, reopen), `by_user_id`, `at`, `reason`, `summary_json` |
| `month_closes` | `month` (YYYY-MM), `journal_entry_id`, `is_active`, `reversed_entry_id` (null) |
| `drafts` | `screen`, `user_id`, `payload_json`, `saved_at` |
| `backup_log` | `at`, `kind` (local, usb, cloud), `path_or_key`, `size_bytes`, `checksum`, `integrity_ok`, `row_counts_json`, `error` |
| `edit_windows` | `entity` (purchase, venture_entry, garden_arrival, venture), `entity_id`. Migration 0012 (plan 44). Empty at all times outside an edit save. The edit service inserts one row inside its transaction, the BEFORE UPDATE and DELETE triggers of `purchases`, `venture_entries`, `venture_entry_parts`, `garden_arrivals` and `ventures.rent_paisa` allow a change of that one entry only while its row exists, and the service deletes the row before COMMIT. The journal is still reversed and posted again (PRD FR-7.70, FR-6.3); the audit log keeps old and new. A test checks the table is empty after every save. |
| `user_prefs` | `user_id`, `key`, `value_json`. Unique (`user_id`, `key`). Keys: `language` (ur, en; ur at first run, PRD FR-7.30), `text_size`, `last_screen`, `filters.<screen>`, `print_after_save`, `recent.<screen>` (last 10 record IDs). PRD FR-7.30, FR-7.41, FR-7.45, FR-7.57. |
| `translit_pairs` | `roman` (lower case), `urdu`, `kind` (name, place, item, word), `use_count`, `last_used_at`. Unique (`roman`, `urdu`). Learned pairs only; the starting word list is a file inside the app (Tech Stack 4.4). PRD FR-7.26. |
| `assistant_drafts` | Plan 113 (v1.33, next free migration). `draft_id` (unique), `conversation_id`, `action`, `mode` (new, edit), `created_at`, `outcome` (open, saved, left, expired, failed), `entity`, `entity_id`, `saved_at`. One outcome change from open, guarded by a trigger; no amount stored. A saved draft id can never save again. |
| `assistant_questions` | The question log of PRD FR-7.84 (v1.16, the next free migration number, 0015 today). `asked_at` (UTC), `asked_day` (the Pakistan date, for the daily count of FR-7.81), `asked_by`, `question` (as typed), `language`, `conversation_id`, `parent_id` (null, or the question a continuation belongs to), `source` (chip, model, continue, rerun, test), `counted` (1 when it counts in the daily 20: a model question or a connection test), `sources_json` (each source read, with its filters), `outcome` (answered, estimate, advice, which_one, need_dates, need_party, not_found, outside_books, change_refused, not_understood, checks_failed, records_differ, locked, limit_reached, offline, error), `tool_calls_json` (each tool called with its inputs, in order; for a chip, its fixed tool calls), `answer_json` (the answer as the model wrote it, with its references, not the figures; null for a chip), `model` (null for a chip), `model_calls`, `tokens_in`, `tokens_cached`, `tokens_out`, `tokens_reasoning` (all null for a chip), `finish_reason` (null for a chip; when a limit stops the loop, the reason: call_limit, tool_limit, token_limit or time_limit), and from migration 0017 (v1.16) `total_millis`, `model_millis`, `tool_millis` (null for older rows) and `calls_json` (per model call: its time, tokens and tools). Append-only: triggers block `UPDATE` and `DELETE` (B17). No amount is stored. Index (`asked_day`, `counted`) for the count, (`asked_at`) for the list, (`parent_id`) for continuations. The settings keys `assistant_enabled` and `assistant_model` hold the on or off state and the model name; the key itself is only in Credential Manager (NFR-SEC-15). Migration 0018 (plan 54, v1.18) remakes the table with the same columns and rows so its outcome check also takes `time_limit`. |

### 15.4 Chart of accounts and masters

| Table | Columns |
|---|---|
| `account_heads` | `code` (unique), `name_ur`, `name_en`, `nature` (asset, payable, party, income, expense, capital) |
| `account_controls` | `head_id`, `code` (unique), `name_ur`, `name_en`, `party_type` (seller, buyer, separate, garden, other; separate = a الگ کھاتہ under control 0305, PRD 16.6; garden = a garden's account under control 0306, PRD 12.11) |
| `accounts` | `control_id`, `code` (unique; for sellers, buyers and the accounts 0030 and 0031 the type number + `serial` with no padding, for example 0010, PRD 10.2, v1.8), `serial` (for those, the running number from 0; else the 4-digit serial), `party_type`, `name_ur`, `name_en`, `tag` (null; 1 to 4 English capital letters and dots, shown after the name, PRD 10.2, v1.7), + search columns (the tag is in the search keys), `father_or_firm_ur`, `father_or_firm_en`, `city_id`, `adda_id`, `phone1`, `phone2`, `address`, `linked_account_id`, `opening_date`, `opening_dr_paisa`, `opening_cr_paisa`, `opening_is_advance`, `opening_entry_id`, `credit_allowed`, `credit_limit_paisa`, `default_marka_id`, `collector_staff_id`, `collection_weekday` (kept from migration 0001, not used from v1.17: there is no collection day, PRD FR-15.6), `is_system`, `is_chukta_khata` (0030, and the old closed 0031), `is_active`, `note`; from migration 0023 (v1.26, PRD FR-16.6, FR-16.13): `link_kind` (none, shop, partner; a الگ کھاتہ or an ادھار رقم person), `link_partner_id` (null), `link_since_entry_id` (the last journal entry before the current link was set; an entry at or before it is not edited under the new link), `person_type` (staff, garden_owner, trip_person, other; ادھار رقم persons only). Seeded: control 0307 with the contra 03070001, and control 0605 with one account per partner |
| `cities` | `code`, `name_ur`, `name_en`, + search columns, `is_active` |
| `items` | `code`, `name_ur`, `name_en`, + search columns, `item_group` (fruit, vegetable), `default_packing_id`, `sold_by` (unit, weight), `is_active` |
| `packings` | `code`, `name_ur`, `name_en`, + search columns, `approx_grams`, `is_active` |
| `addas` | `code`, `name_ur`, `name_en`, + search columns, `city_id`, `is_active` |
| `markas` | `code`, `mark_text` (as typed, one script), `owner_account_id`, `is_active` |
| `stores` | `code`, `name_ur`, `name_en`, + search columns, `is_active` |
| `narrations` | `text_ur`, `text_en`, `used_in_json`, `is_active` |
| `expense_heads` | `code`, `name_ur`, `name_en`, + search columns, `account_id`, `is_active` |
| `staff` | `code` (unique; type number 006 + running number, PRD 10.2, v1.8), `name_ur`, `name_en`, + search columns, `role` (munshi, collector, labour; the job, not a login role), `phone`, `account_id` (null; his ادھار رقم account under control 0103, made the first time he is lent money), `is_active` |
| `bank_accounts` | `bank_name`, `title`, `number` (all as typed, one script), `account_id`, `is_active`. Kept from migration 0001; not used from v1.6 (PRD FR-10.4: all money is روکڑ). |
| `chukta_buyers` | The list of چکتا buyers (PRD Section 13, migration 0020, v1.20). `person_key` (unique), `name_ur`, `name_en`, + search columns, `phone` (null), `is_active`. A sale line to one of them is on the account 0030 and carries his names, phone and key. |
| `dead_marks` | A person moved to the dead amount (PRD FR-10.10, v1.10). `account_id`, `chukta_person_key` (null; old rows only, no new mark has one, v1.20), `entry_date`, `reason` (died, left, other), `note`, `owed_paisa` (what he owed on that date, shown only), `is_active` (0 when undone), `undone_at`, `undone_by`, `undo_reason`, `after_entry_id` (the last posted entry when he was moved; later entries count as recoveries or corrections), `undone_after_entry_id` and `undone_date` (freeze the figures of an undone move). Nothing posts: what he still owes is his balance, read from `journal_lines`. At most one active mark per account or person key. |

### 15.5 Rules and partners

| Table | Columns |
|---|---|
| `charge_rules` | `side` (seller, buyer), `charge_type` (commission, laga, labour, munshiana, phone), `account_id` (null = any), `item_id` (null = any), `item_group` (fruit, vegetable; null = any; only when `item_id` and `account_id` are both null, PRD 11.1), `method` (percent, per_unit, per_lot), `value_bps` (for percent), `value_paisa` (for per_unit and per_lot), `from_date`, `to_date` (null), `is_active`, `note`. CHECK: exactly one of `value_bps`, `value_paisa` is set, matching the method; CHECK: only the combinations in PRD 11.2. |
| `partners` | `name_ur`, `name_en`, `user_id` (always null, not used; partners do not log in), `capital_account_id`, `drawings_account_id`, `venture_account_id` (his garden, trip and fruit account under control 0604, v1.6), `linked_account_id` (his linked khata and money lent account under control 0605, migration 0023, v1.26), `is_active` (the "created first" tie rule uses the lowest `id`) |
| `partner_shares` | `partner_id`, `share_bps`, `effective_from` (not earlier than the day it was entered) |
| `partner_share_rows` | `journal_entry_id`, `entry_date`, `partner_id`, `kind` (income, expense), `base_paisa`, `share_bps`, `amount_paisa` (signed) |
| `ventures` | Gardens and trips (PRD 12.10, 12.11). `kind` (garden, trip), `number` (unique per kind, given at save), `entry_date`, `name_ur`, `name_en` + search columns (garden; a trip's are made from its number and date), `item_id` (null), `rent_paisa` (garden; 0 for a trip), `rent_original_paisa` (null until the rent is changed by a relief, PRD FR-12.51, migration 0025), `season_end_date` (null), `market`, `sent_person` (trip, as typed), `account_id` (garden: its account under 0306; null for a trip), `status` (open, closed), `closed_date` (null), `close_entry_id` (null), `note` |
| `venture_partners` | `venture_id`, `partner_id`, `share_bps`, `source` (shop, pocket). Unique (`venture_id`, `partner_id`). The rows of one venture total 10,000 bps. No change after its first entry (PRD FR-12.29); from migration 0026 (v1.29) a garden's goods arrived (`garden_arrivals`) counts as an entry for this lock, in the service and in the trigger. Rows may be replaced before that (a recorded exception to Code Standards D3). |
| `venture_entries` | `venture_id`, `kind` (installment, cost, purchase, other_sale, close, refund; refund = رعایت واپسی from the garden owner, posting type venture_receipt, PRD FR-12.51, migration 0025), `number` (unique per kind), `entry_date`, `amount_paisa` (the payment, or the money received), `reason`, `purchase_id` (null; a trip purchase, or the purchase sold in another shop), `qty` (null; other_sale), `shop_name` (null; as typed), `journal_entry_id` (null when nothing posts, PRD FR-12.30), `status` (saved, cancelled), `cancel_reason`, `current_entry_id` |
| `venture_entry_parts` | `entry_id`, `partner_id`, `share_bps`, `source` (shop, pocket), `amount_paisa`. One row per partner in the venture; the parts add up to the entry's amount (C23, C25, C26). A pocket part has no journal line. Migration 0014: `is_active` and `replaced_by`; an edit retires the old parts and writes new ones, never deletes (CLAUDE.md rule 4); one active row per (`entry_id`, `partner_id`); readers use active rows only. |
| `venture_items` | A garden's items, one or several (PRD 12.11, v1.43, migration 0025). `venture_id`, `item_id`, `is_active`. Unique (`venture_id`, `item_id`). Backfilled from `ventures.item_id`, which keeps the first item. Arrival lines are not limited to these items. |
| `purchase_cost_parts` | How one trip cost is spread over its purchases (C24). Migration 0014: `is_active` and `replaced_by`, one active row per (entry, purchase), retired on an edit, never deleted; readers use active rows only. |

### 15.6 Sales and stock

| Table | Columns |
|---|---|
| `bikri_entries` | From v1.22 (PRD v1.34, 12.2) a new بکری writes only `number`, `entry_date` and `bill_date` (= `entry_date`); the other header columns stay for old rows and are read only. `number` (unique, given at first save), `book`, `entry_date`, `bill_date`, `truck_no`, `zamindar_account_id`, `adda_id`, `driver_name`, `driver_phone`, `total_freight_paisa`, `store_id`, `note`, `status` (saved, cancelled), `cancel_reason`, `cancelled_by`, `cancelled_at`, `print_count` |
| `bikri_lots` | `bikri_id`, `lot_no`, `lot_counter` (migration 0022, v1.22, PRD FR-12.45: not null after the migration; given at the lot's first save; unique per seller and item among lots ever saved and never reused; an edit that changes the seller or item takes the next number; the migration numbers old lots per seller and item by first posting date, then lot id, and changes no amount, entry or chain hash), `seller_account_id`, `chukta_name_ur`, `chukta_name_en`, `chukta_phone`, `chukta_person_key` (all four null on a new lot; old rows only, v1.20), `item_id`, `packing_id`, `marka_id`, `store_id`, `qty_received`, `weight_received_grams`, `freight_paisa`, `freight_paid_by` (firm, seller), `labour_method`, `labour_value_paisa`, `labour_paisa`, `labour_rule_id`, `munshiana_method`, `munshiana_value_paisa`, `munshiana_paisa`, `munshiana_rule_id`, `phone_method`, `phone_value_paisa`, `phone_paisa`, `phone_rule_id` (method per_unit, per_lot or manual; PRD FR-12.20), `cash_paid_paisa`, `store_rent_paisa`, `adjust_advance` (0 or 1, default 1; PRD FR-12.23), `purchase_id` (null; set when the seller is اپنا مال, PRD FR-12.26), `advance_paisa` (from migration 0029, v1.32, PRD FR-12.52: an advance the seller takes with this lot, whole rupees, null on trip, garden and arrival lots; posted as its own journal entry, posting type `advance`, source the بکری, one seller بنام line marked `is_advance` per lot and one روکڑ جمع, in the same transaction; never part of deductions, net or seller credit), `first_entry_id`, `removed_at` (null; from migration 0027, the time an edit of the first posting removed the lot, PRD FR-7.70 v1.45; the row stays as the record, every read that lists or sums lots leaves it out, and triggers refuse any sale, write-off or fruit taken on it), and kept up to date in the same save: `qty_sold`, `qty_written_off`, `qty_taken` (fruit taken, PRD FR-16.11, v1.6), `gross_paisa`, `seller_comm_paisa`, `deductions_paisa`, `net_paisa` |
| `lot_counters` | Migration 0022 (v1.23, PRD FR-12.45). `seller_account_id`, `item_id`, `last_counter` (the biggest lot counter ever given for that seller and item). Unique (`seller_account_id`, `item_id`). It only goes up, so a number is never reused, even when a lot is cancelled or an edit moves it to another seller or item. The migration fills it from the numbered old lots. |
| `bikri_sales` | `bikri_id`, `lot_id`, `line_no`, `journal_entry_id` (the posting it belongs to), `entry_date`, `buyer_account_id`, `chukta_name_ur`, `chukta_name_en`, `chukta_phone`, `chukta_person_key` (a line on 0030), `qty`, `weight_grams` (null), `seller_rate_paisa`, `seller_amount_paisa`, `seller_comm_method`, `seller_comm_value_bps`, `seller_comm_value_paisa`, `seller_comm_rule_id`, `seller_comm_paisa`, `buyer_rate_paisa`, `buyer_value_paisa`, `buyer_comm_method`, `buyer_comm_value_bps`, `buyer_comm_value_paisa`, `buyer_comm_rule_id`, `buyer_comm_paisa`, `laga_method`, `laga_value_bps`, `laga_value_paisa`, `laga_rule_id`, `laga_paisa`, `buyer_total_paisa`, `rate_diff_paisa`, `cost_paisa` (0, or the cost of trip goods sold on this line, C21, stored and never posted), `paid_paisa` (a new numbered migration, v1.20, PRD FR-12.44; not null, default 0, a multiple of 100, at least 0, not above `buyer_total_paisa`; the migration sets it to `buyer_total_paisa` on cash lines and 0 on credit lines, then freezes it in `bikri_sales_snapshot_is_final`), `payment_type` (credit, cash; still written: cash when paid = buyer total, else credit; nothing decides money from it, v1.20), `grade` (null, or first, second, third; PRD FR-12.42, migration 0019), `is_active` (0 when replaced by an edit or cancelled), `replaced_by_sale_id`, `note` |
| `purchases` | `number` (unique, given at save), `venture_id` (its trip), `entry_date`, `supplier_text` (null; as typed), `item_id`, `packing_id`, `qty`, `weight_grams` (null), `rate_paisa`, `value_paisa`, `freight_paisa`, `labour_paisa`, `other_cost_paisa`, `paid_now_paisa` (value + freight + labour + other cost), `trip_cost_paisa` (its part of the trip costs, C24), `total_cost_paisa` (paid now + trip cost part), `journal_entry_id` (null when every part is from a pocket), `status` (saved, cancelled), `cancel_reason`, `note`, and kept up to date in the same save: `qty_sold`, `qty_written_off`, `cost_released_paisa` (cost already taken by sales and write-offs, C21). PRD 12.10. No supplier account, no credit and no bank (v1.6). |
| `stock_moves` | `lot_id` (null for a purchase move), `purchase_id` (null), `journal_entry_id` (null for write-offs), `move_date`, `kind` (received, sold, written_off, taken, reversal; taken = fruit taken from a lot, PRD FR-16.11), `qty` (signed), `reason` |
| `fruit_takes` | `number` (unique, given at save), `entry_date`, `partner_id` (null = for the shop's guests, PRD FR-16.10), `source` (shop, other_shop), `lot_id` (null), `credit_account_id` (the lot's seller, or the other agent's account), `chukta_person_key` (null; old rows only, v1.20), `item_id`, `packing_id`, `qty`, `weight_grams` (null), `rate_paisa`, `value_paisa`, `note`, `journal_entry_id`, `status` (saved, cancelled), `cancel_reason`, `current_entry_id` |
| `analytics_facts` | `journal_entry_id`, `entry_date`, `year`, `month`, `bikri_id`, `lot_id`, `sale_id`, `item_id`, `seller_account_id`, `buyer_account_id`, `chukta_person_key`, `city_id`, `adda_id` (null for a new بکری from v1.22), `qty`, `seller_amount_paisa`, `seller_comm_paisa`, `buyer_value_paisa`, `buyer_comm_paisa`, `laga_paisa`, `purchase_id` (null; trip goods), `venture_id` (null; the garden or trip whose goods were sold, for the analytics filters), `cost_paisa`, `sign` (+1, or −1 for reversal rows). Totals are `SUM(sign × value)`. |

### 15.7 Vouchers, journal and matching

| Table | Columns |
|---|---|
| `vouchers` | `type` (receipt, payment, advance, shop_expense, personal_expense, personal_return, money_lent, money_lent_return, capital_in, capital_out, khata_out, khata_in, general), `number` (unique per type, given at save), `entry_date`, `account_id`, `chukta_person_key` (null; old rows only, v1.20), `amount_paisa`, `mode` (cash or salary from v1.6; salary only for money_lent_return; bank and cheque stay in the column check from migration 0001 but are never written), `bank_account_id`, `cheque_no`, `cheque_date` (never written from v1.6), `collector_staff_id`, `partner_id`, `expense_head_id`, `expected_goods`, `reason` (required for personal_expense, money_lent, and a payment to a buyer), `return_by_date` (null), `taken_by` (null), `narration`, `status` (saved, cancelled), `cancel_reason`, `current_entry_id` |
| `journal_entries` | `entry_date`, `posting_type` (bikri_first, bikri_later, reversal, receipt, payment, advance, shop_expense, personal_expense, personal_return, money_lent, money_lent_return, capital_in, capital_out, khata_out, khata_in, purchase, trip_cost, garden_payment, venture_receipt, garden_close, fruit_taken, general, opening, month_close; own_write_off is not used from v1.6), `source_type` (bikri, voucher, purchase, venture, fruit, account, month_close), `source_id`, `reverses_entry_id` (null), `narration`, `status` (draft, posted), `total_paisa`, `chain_hash` |
| `journal_lines` | `entry_id`, `line_no`, `account_id`, `chukta_person_key` (null), `dr_paisa`, `cr_paisa`, `is_advance` (seller debit that counts as an advance), `narration`. CHECK: both ≥ 0, exactly one of them > 0. |
| `bill_allocations` | `bill_line_id` (a debit line on a buyer account), `payment_line_id` (a credit line on the same account), `account_id`, `chukta_person_key`, `amount_paisa`, `is_active`, `undone_at`, `undone_by` |
| (no table) seller payable working | Paid and still open per seller credit are worked out at read time, oldest first, from `journal_lines` and `advance_allocations` (PRD FR-7.59). Nothing is stored. |
| (who owns an entry) | A trip purchase has one `purchases` row and one `venture_entries` row (kind purchase, `purchase_id` set) that holds its partner parts. The journal entry belongs to the purchase (source type purchase, source id the purchase); both rows carry the same `journal_entry_id`. Trip costs, sales in another shop, garden payments and a garden's closing belong to their venture entry (source type venture). Fruit taken belongs to its `fruit_takes` row (source type fruit). |
| (no table) garden and trip working | A garden's running balance, a trip's result per purchase, day and trip, and each partner's money in and money back are worked out at read time from `venture_entries`, `venture_entry_parts`, `purchases` and `bikri_sales.cost_paisa` (PRD FR-12.27, FR-12.37). Nothing extra is stored. |
| (no table) money lent and partner money working | Returned and still open per loan (PRD FR-16.5) and per partner take (PRD FR-16.2) are worked out at read time, oldest first, from `journal_lines` and `vouchers` (`return_by_date`). Nothing is stored. |
| `advance_allocations` | `advance_line_id` (a seller debit line with `is_advance`), `credit_line_id` (a seller credit line from a بکری posting whose lot has `adjust_advance = 1`, or from a seller's receipt, PRD FR-15.12), `account_id`, `chukta_person_key`, `amount_paisa`, `is_active`, `undone_at`, `undone_by` |

### 15.8 Key indexes

| Table | Index on |
|---|---|
| `journal_lines` | (`account_id`, `entry_id`), (`account_id`, `chukta_person_key`); migration 0002: `idx_journal_lines_account_amounts` (`account_id`, `entry_id`, `dr_paisa`, `cr_paisa`) for balances, and `idx_journal_lines_advance` (`account_id`, `entry_id`) where `is_advance = 1` |
| `journal_entries` | (`entry_date`), (`source_type`, `source_id`); migration 0002: `idx_journal_entries_unposted` (`id`) where `status <> 'posted'`; migration 0016: `idx_journal_entries_opening` (`id`) where `posting_type = 'opening'` |
| `bikri_sales` | (`lot_id`), (`buyer_account_id`, `entry_date`), (`journal_entry_id`); migration 0028: `idx_bikri_sales_register`, a covering index for the totals of the sales registers R2, R3 and R4 (NFR-SPD-10, NFR-SPD-24) |
| `bikri_lots` | (`bikri_id`), unique (`seller_account_id`, `item_id`, `lot_counter`) from migration 0022, (`seller_account_id`, `id`) for seller memory, (`item_id`, `packing_id`) for the rate hint, (`qty_received`, `qty_sold`, `qty_written_off`) for باقی مال |
| `purchases` | (`entry_date`), (`venture_id`), (`item_id`), (`qty`, `qty_sold`, `qty_written_off`) for stock left |
| `ventures` | (`kind`, `status`), (`account_id`) |
| `venture_entries` | (`venture_id`, `entry_date`), (`journal_entry_id`) |
| `venture_entry_parts` | (`entry_id`), (`partner_id`) |
| `fruit_takes` | (`entry_date`), (`partner_id`, `entry_date`), (`lot_id`) |
| `analytics_facts` | (`entry_date`), (`item_id`, `entry_date`), (`seller_account_id`, `entry_date`), (`buyer_account_id`, `entry_date`); migration 0024: `idx_analytics_facts_date_sums` (`entry_date`, `sign`, `seller_comm_paisa`, `buyer_comm_paisa`, `laga_paisa`) and `idx_analytics_facts_views` (`entry_date`, `item_id`, `seller_account_id`, `buyer_account_id`, `chukta_person_key`, `bikri_id`, `sign`, `qty`, the money columns) for the analytics views; migration 0025: `idx_analytics_facts_goods_sums` (`entry_date`, `venture_id`, `seller_account_id`, `sign`, `seller_comm_paisa`, `buyer_comm_paisa`, `laga_paisa`) for the commission page goods filter (PRD FR-9.3 v1.43) |
| `venture_items` | (`item_id`) (`idx_venture_items_item`, migration 0025) |
| `partner_share_rows` | (`partner_id`, `entry_date`); migration 0024: `idx_partner_share_rows_kind_date` (`kind`, `entry_date`, `partner_id`, `amount_paisa`) for the commission page and the partner reads |
| `bill_allocations`, `advance_allocations` | (`account_id`, `chukta_person_key`, `is_active`); migration 0016: `idx_bill_allocations_open_sum` (`bill_line_id`, `amount_paisa`) where `is_active = 1` |
| `bikri_entries` | (`truck_no`, `entry_date`), kept for old rows; truck memory and the same-truck check are retired from v1.22 |
| Every table with search columns | (`search_ur`), (`search_en`), (`search_phonetic`), (`code`) where it has one |
| `accounts` | (`party_type`, `serial`) for short codes. Lists sorted by code use type number, then length, then code, so 0019 comes before 00110 (v1.8) |
| `staff` | unique (`code`) (`idx_staff_code`, migration 0007) |
| `user_prefs` | unique (`user_id`, `key`) |
| `translit_pairs` | unique (`roman`, `urdu`) |
| `dead_marks` | unique (`account_id`, `COALESCE(chukta_person_key, '')`) where `is_active = 1` (SQLite treats two NULLs as different, so the plain pair would allow two active marks on one account) |
| `charge_rules` | (`side`, `charge_type`, `account_id`, `item_id`, `item_group`, `from_date`) |

---

## 16. Error and validation flow (Code Standards 4)

```mermaid
flowchart LR
    IN(["User input as text"]) --> L1["Layer 1 - Frontend hints
    Zod, instant, not trusted"]
    L1 --> L2["Layer 2 - Command parsing
    text to Paisa, Bps, Grams, qty, dates"]
    L2 -- invalid --> E["Error list:
    code + field + values"]
    L2 --> L3["Layer 3 - Domain rules
    qty within lot, shares 100%, open date"]
    L3 -- invalid --> E
    L3 --> L4["Layer 4 - Database
    CHECK, foreign keys, balance trigger"]
    L4 -- invalid --> E
    L4 --> OK(["Saved"])
    E --> UI["Frontend maps code to a message
    in the app language from errors.ftl
    and highlights the field"]
```

---

## 17. Deployment

```mermaid
flowchart LR
    DEV["Developer Mac
    code + Claude Code"] -- push --> GH["GitHub repository"]
    GH --> CI["GitHub Actions - Windows runner
    format, lint, tests, golden tests,
    speed tests, build MSI/NSIS, sign"]
    CI --> REL["Signed release + update manifest"]
    REL -- "installer, first time" --> PC["Client Windows PC
    WebView2 bundled"]
    REL -- "update check, Owner approves" --> PC
    PC -- "daily encrypted backup" --> R2[("Cloudflare R2")]
```

---

## 18. Language switch (PRD 7.5)

One `language` value drives the whole screen. Unsaved entries live in stores and form state above the screens, so re-creating grids loses nothing.

```mermaid
sequenceDiagram
    actor U as User
    participant TB as Top bar switch
    participant ST as App store (language)
    participant UI as Fluent, Radix, charts
    participant G as AG Grid
    participant F as Entry store and form state
    participant BE as Backend (settings)
    U->>TB: Alt+L or click English
    TB->>ST: language = en
    ST->>UI: html dir=ltr lang=en, Fluent en bundle, DirectionProvider ltr
    UI->>UI: names re-drawn through displayName(record, en)
    ST->>G: re-create grids with enableRtl = false
    G->>F: read rows, selected row, focused cell
    F-->>G: same unsaved values
    ST->>BE: settings_set_pref(language = en)
    Note over U,BE: Under 500 ms, no restart, nothing typed is lost (NFR-SPD-19)
```

Names come from the record (`name_ur` or `name_en`); notes, مارکہ text and other free text are shown as typed (PRD FR-7.25). Prints pass their own language (PRD FR-7.36).

---

## 19. English-to-Urdu typing and learning (PRD 7.4)

```mermaid
flowchart TB
    T(["User types a word in English letters
    in an Urdu field, e.g. arshad"]) --> RI["RomanUrduInput
    mode: رومن سے اردو"]
    RI -- "each key press" --> CMD["translit_suggest(word, to_urdu)"]
    CMD --> SV["services/translit
    learned pairs held in memory"]
    SV --> ENG["core::translit (pure)"]
    ENG --> L1{"In learned pairs?"}
    L1 -- yes --> C["Candidates merged in order:
    learned, word list, rules;
    duplicates removed, at most 3"]
    L1 -- "no, or fewer than 3" --> L2{"In the word list?"}
    L2 -- yes --> C
    L2 -- "no, or fewer than 3" --> L3["Spelling rules
    + letter-pair scoring"]
    L3 --> C
    C --> TOP["Top 3 shown, first highlighted:
    ارشد"]
    TOP --> ACC{"User"}
    ACC -- "Space, Enter or leaves the field" --> FIRST["Highlighted one taken"]
    ACC -- "picks another or edits the word" --> OTHER["Choice taken"]
    OTHER --> LEARN["translit_learn(roman, urdu)
    translit_pairs: insert or use_count + 1"]
    LEARN --> SV
    FIRST --> NP["NamePair fills the English name
    Arshad, unless the user edited it"]
    OTHER --> NP
    NP --> SAVE(["Saved with the record:
    name_ur, name_en + search columns"])
```

The reverse direction (Urdu typed, English suggested) uses the same engine with `to_english`. A learned pair never changes a saved name (Code Standards B28).

---

## 20. Code to party card, short codes and smart search (PRD 7.6)

```mermaid
sequenceDiagram
    actor U as User
    participant P as AccountPicker (buyer field)
    participant S as search_accounts
    participant IX as Search index (memory)
    participant A as assist_party_card
    participant DB as SQLite
    participant C as PartyCard
    U->>P: types 0
    P->>S: text = "1", scope = buyer
    S->>IX: exact code? running number 0 among buyers?
    IX-->>S: 0020 اکرم ٹول ٹیکس (only match)
    S-->>P: match list, first = 0020
    P->>A: account_id of 0020
    A->>DB: balance from journal_lines, credit limit,<br/>oldest open bill from bill_allocations, last entry date
    DB-->>A: 2,880 بنام, bill 10-10-26, 0 days
    A-->>C: card data (read-only)
    C-->>U: name, city, phone, balance, warnings
    U->>P: Enter
    P-->>U: focus moves to qty
```

```mermaid
flowchart LR
    SAVEACC(["Save or edit an account
    (one transaction)"]) --> DBW[("accounts row
    name_ur, name_en, search columns")]
    DBW -- "after commit" --> IX[("Search index in memory")]
    START(["App start or restore"]) --> IX
    IX --> PICK["Every AccountPicker
    and global search"]
    DBW --> CARD["PartyCard balances
    always read from the database"]
```

Search order (Tech Stack 4.7): exact code, exact running number (taken on Enter; in an any-account field both the seller and the buyer with that running number are listed), names starting with the typed text, recent and frequent, then close matches by spelling distance.

---

## 21. Ask the app: the model thinks, the app reads and checks (PRD 7.7)

```mermaid
sequenceDiagram
    actor O as Owner
    participant P as Question panel (frontend)
    participant A as mandi-assistant
    participant M as OpenRouter, Azure endpoint (GPT-6 Luna, zero retention)
    participant T as Read-only tools: find, party card, reports, views, tiles, period, calculate, estimate
    participant DB as SQLite

    O->>P: "ikram ke total bakaya kitne hai" + Enter
    P->>A: assistant_ask(text, conversation id)
    A->>DB: sign-in, setting on, key saved, today's count < 20, open one read snapshot
    A->>M: call 1: instructions, conversation, today, language, question, the tools
    M-->>A: tool call: find("ikram", buyer)
    A->>T: find - inputs checked first
    T-->>A: r1: one match, اکرم ٹول ٹیکس (0020)
    A-->>P: step line "اکرم ٹول ٹیکس کا کھاتہ دیکھ رہا ہوں"
    A->>M: call 2: r1
    M-->>A: tool calls: party_card(0020), report R13(0020)
    A->>T: both, in the same snapshot
    T-->>A: r2: balance 2,880 بنام, checked (card = R13 closing), r3: rows
    A->>M: call 3: r2, r3 (never the fields of FR-7.83)
    M-->>A: answer: "{{r1.matches.0.name}} کے ذمے {{r2.balance}} باقی ہیں ..."
    A->>A: check.rs: references resolve, no digits typed, checked figures, script, glossary, length
    A->>A: fill references: 2,880 بنام ✓, names through displayName
    A-->>P: answer text, table of r3, source line, buttons, next questions
    A->>DB: close the snapshot, write the question log row (own save)
    P-->>O: the answer, and "پوری رپورٹ کھولیں" opens R13 with his filters
```

```mermaid
flowchart LR
    Q(["Question"]) --> K{"Quick question chip?"}
    K -- yes --> FIX["Fixed tool calls, fixed words, no model"]
    K -- no --> LIM{"On, key, online, count < 20?"}
    LIM -- no --> MSG["Message; chips still work"]
    LIM -- yes --> MOD["Model call"]
    MOD --> TC{"Tool calls or answer?"}
    TC -- "tool calls" --> IN{"Inputs valid?"}
    IN -- no --> ERR["Error result to the model"]
    IN -- yes --> LK{"Partner source while locked?"}
    LK -- yes --> PAUSE(["Pause: the code box, no model call; after the code the paused calls run and the model goes on"])
    LK -- no --> RUN["Run the tool on the read snapshot;
    tool_result_json leaves out the fields of FR-7.83"]
    ERR & RUN --> CAP{"Within 4 calls, 8 tools, size limits?"}
    CAP -- yes --> MOD
    CAP -- no --> NU["Not understood; logged"]
    TC -- answer --> CHK{"check.rs passes?"}
    CHK -- yes --> SHOW(["Fill references, show answer, sources, buttons"])
    CHK -- "no, first time" --> RW["One rewrite with the reasons"] --> CHK2{"Passes?"}
    CHK2 -- yes --> SHOW
    CHK2 -- no --> PLAIN(["Plain tables of the tool results; no model figure"])
    CHK -- "figure's two places differ" --> DIFF(["No answer; difference message; attention item"])
```

The model never touches the database and no tool writes (Code Standards Q2). From v1.33 (PRD FR-7.94) `prepare_entry` returns a draft; the panel shows it as an entry card, the card calls the screen's own preview command, and only the Owner's press calls the screen's own save command with `origin: assistant`, which writes the audit mark and the `assistant_drafts` outcome in the same transaction. Cancel and بکری commands refuse that origin (FR-7.96). Every figure on the screen is a reference the app filled from a tool result, the calculator or the estimator, and checked (PRD FR-7.75, FR-7.76). An estimate comes only from `domain::forecast` and is never stored (PRD FR-7.86). Advice is written only from figures read for the question and is never stored (PRD FR-7.88). The instructions, tools and answer schema the model reads are the fixed files of `docs/deliverables/D6-system-prompt.md`.

---

## 22. Change log

| Version | Date | Change |
|---|---|---|
| 1.0 | 10-10-2026 | Pre-build drafts and reviews: Umar's requirements, analysis of the old software video, research, client review comments and full cross-document reviews. |
| 1.1 | 10-10-2026 | **Final baseline for build.** From the start of development, every change raises the version (1.2, 1.3 ...) and adds a line here. |
| 1.2 | 12-10-2026 | PRD v1.2: one user (diagrams 1, 2, 5, 7; `users.role`, `users.partner_id` and `partners.user_id` kept but not used). Money lent and partner returns (diagram 6; `vouchers` types, mode, reason, return-by; posting types; read-time working). `bikri_lots` method and value columns and `adjust_advance`; advance matching from seller receipts; `staff.account_id`. |
| 1.3 | 15-10-2026 | PRD v1.3: own goods (`purchases` table; `bikri_lots.purchase_id`; `bikri_sales.cost_paisa`; `stock_moves.purchase_id`; `analytics_facts.purchase_id` and `cost_paisa`; posting types purchase and own_write_off; diagrams 5, 6 and 15.1). Partner capital (voucher and posting types capital_in, capital_out). الگ کھاتہ (party_type separate, control 0305, voucher and posting types khata_out, khata_in; a lot's seller may be a separate khata). These go in a new numbered migration if 0001 is released by then. |
| 1.4 | 15-10-2026 | PRD v1.4: one خرچہ screen and one voucher screen (diagrams 5 and 6). No table, column or posting type changed: each type on a shared screen keeps its voucher type and posting type (15.7). |
| 1.5 | 15-10-2026 | PRD v1.5, approved by Umar: the rule tie and no party + group level (diagram 8); line commission allowed by default (diagram 8). `charge_rules.item_group` only with no item and no party (15.5). Section 15.8 lists the three indexes of migration 0002 (no table or column changed). |
| 1.6 | 19-10-2026 | PRD v1.6, approved by Umar: gardens and market trips (diagrams 4, 5, 6, 9 and 15.1; tables `ventures`, `venture_partners`, `venture_entries`, `venture_entry_parts`; `partners.venture_account_id`; party type garden; `purchases` belongs to a trip, with no supplier account, credit or bank; `analytics_facts.venture_id`; posting types trip_cost, garden_payment, venture_receipt, garden_close, fruit_taken, own_write_off no longer used). Fruit taken (`fruit_takes`, `bikri_lots.qty_taken`, stock move kind taken). One cash account: `bank_accounts`, voucher bank and cheque columns kept but not used. The unreleased migration 0006 of plan 16b carries every v1.6 table, column, posting type and seeded account, for trips, gardens and fruit alike, so later plans need no new migration. |
| 1.7 | 22-10-2026 | PRD v1.7, approved by Umar: `accounts.tag` (15.4), added by the same unreleased migration 0006; the settings keys `firm_contacts` and `trade_mark` (15.3). No posting type changed. |
| 1.8 | 27-10-2026 | PRD v1.8, approved by Umar: codes by type (`accounts.code` for sellers, buyers and پختہ کھاتہ, and the codes of items, packings and staff, are the type number + `serial` from 0 with no padding; a new numbered migration renumbers existing rows); diagrams 5 and 20. |
| 1.9 | 30-10-2026 | PRD v1.10, approved by Umar: table `dead_marks` for the dead amount (15.4, 15.8, diagram 6), in a new numbered migration. No posting type changed. |
| 1.10 | 31-10-2026 | PRD v1.12, approved by Umar: the settings key `firm_contacts` holds up to 6 people with a role (15.3). No table or posting type changed. |
| 1.11 | 31-10-2026 | PRD v1.13, approved by Umar: the settings keys `partner_code` and `partner_code_tries` (15.3); the edit stamp is read from `audit_log`. No table or posting type changed. |
| 1.12 | 31-10-2026 | Lead decision for PRD v1.13 FR-7.70 (plan 44): the `edit_windows` table and migration 0012 let the edit service change one trip or garden entry inside its own save; outside it those tables stay read-only (15.3). No PRD change. |
| 1.13 | 01-11-2026 | PRD v1.15, approved by Umar: `accounts.is_pukhta_party` and migration 0013 for a پختہ party's own account (15.4). No posting type changed. |
| 1.14 | 01-11-2026 | Lead decision (CLAUDE.md rule 4, plan 47 Section 11): `venture_entry_parts` and `purchase_cost_parts` are soft state from migration 0014 (`is_active`, `replaced_by`); an edit retires parts instead of deleting them (15.5). Schema version 14. No PRD change. |
| 1.15 | 01-11-2026 | PRD v1.16, approved by Umar: ask the app (diagrams 1 and 3; new diagram 21; table `assistant_questions` and the settings keys `assistant_enabled` and `assistant_model` in 15.3, in the next free migration, 0015 today). The change log is now Section 22. No posting type changed. Amended 02-11-2026 before release (Umar): every request goes only to the zero-retention Azure endpoint, with no fallback; the model is the brain and reads through read-only tools, the app checks every figure (diagrams 1, 3 and 21; `tool_calls_json`, `answer_json`, `model_calls` and the token columns in 15.3). Further amended 02-11-2026 (Umar): the outcome advice (15.3); a locked partner question pauses with no model call (Section 21). |
| 1.16 | 02-11-2026 | Approved by Umar: the speed fix of plan 48 adds two indexes in migration 0016 (15.8); the question log gets its timing columns and the stop reasons in migration 0017 (15.3). No table, posting type or amount changed. |
| 1.17 | 03-11-2026 | PRD v1.22, approved by Umar: `accounts.collection_weekday` is kept but not used (15.4). A new account's opening entry may be dated on a closed day (PRD FR-10.11). No table, posting type or index changed. |
| 1.18 | 04-11-2026 | Plan 54, approved by Umar (the hard time limit of plan 55): migration 0018 lets the question log keep the outcome `time_limit` (15.3). It changes no book, amount or chain hash. |
| 1.19 | 06-11-2026 | PRD v1.30, Umar: migration 0019 adds `bikri_sales.grade` (null or first, second, third), the quality of a sale line (15.6). It changes no amount or chain hash. |
| 1.20 | 09-11-2026 | PRD v1.32, approved by Umar through D8: `bikri_sales.paid_paisa` (15.6); table `chukta_buyers` (15.4); migration 0020 renames `pukhta_*` columns to `chukta_*` and `is_pukhta_khata` to `is_chukta_khata` (15.2 to 15.8); diagrams 4, 5, 6, 9 and 11. Old migrations are unchanged. It changes no amount or chain hash. |
| 1.33 | 07-12-2026 | Plan 113 (PRD v1.69): the entry card flow in Section 21; table `assistant_drafts` (15.3). No amount or chain hash changes. |
| 1.32 | 23-11-2026 | Plan 95 (PRD v1.57, FR-12.52): migration 0029 adds `bikri_lots.advance_paisa`; a lot advance posts as its own `advance` entry with source the بکری, in the بکری's save (15.6). No other table changed; no amount or chain hash of old data changes. |
| 1.31 | 20-11-2026 | Plan 85: the settings keys `day_manual_reopen` and `day_fix_pending.opened_at` that keep the automatic close away from a day in use (15.3). No table changed. |
| 1.30 | 20-11-2026 | Migration 0027: `bikri_lots.removed_at` and its three guard triggers, a removed lot stays as a row (15.6, PRD v1.45 FR-7.70). Migration 0028: the covering index `idx_bikri_sales_register` (15.8). Plan 81 (PRD v1.46): no table changed. No amount or chain hash changes. |
| 1.29 | 19-11-2026 | The plan 80 gate (PRD v1.45, FR-12.29): migration 0026 makes the `venture_partners` lock also count a garden's goods arrived (15.5). No table, column, amount or chain hash changes. |
| 1.28 | 17-11-2026 | PRD v1.43, approved by Umar (plan 78): migration 0025 (schema version 25): table `venture_items`, a garden with several items (15.5); `ventures.rent_original_paisa` and the venture entry kind refund for the rent relief (FR-12.51); indexes `idx_venture_items_item` and `idx_analytics_facts_goods_sums` (15.8). No amount or chain hash changes. Advances in the partners' totals (FR-17.13) are worked out at read time, with no new table. |
| 1.27 | 14-11-2026 | Correction from the plan 76 backend handoff: migration 0023 adds `accounts.link_since_entry_id` and no voucher link columns (15.4, 15.7). PRD v1.42 (plan 77) changes no table. Migration 0024 (plan 76 and 77 speed fixes) adds covering indexes only (15.8); no amount or chain hash changes. |
| 1.26 | 14-11-2026 | PRD v1.41, approved by Umar (plan 76): migration 0023 adds the link, link-since and person type columns on accounts (no voucher column), the control 0605 with one account per partner, and the contra 03070001 (15.4, 15.5, 15.7). A mixed بکری save writes a later entry per carried lot and one first entry for new lots (no new table). Unlinked khatas and loans post as before; no amount or chain hash changes. |
| 1.25 | 13-11-2026 | PRD v1.36, approved by Umar (plan 73): the settings key `owner_sign`; the sign is kept in the audit entries of a reopen and its edits (15.3). No table or amount changed. |
| 1.24 | 12-11-2026 | PRD v1.35, approved by Umar (plan 72): diagram 5 names the screen پچھلی بکری (Past Sales). No table or amount changed. |
| 1.23 | 12-11-2026 | Plan 71: table `lot_counters` from migration 0022, the biggest counter given per seller and item, so a lot number is never reused (15.6, PRD FR-12.45). It changes no amount or chain hash. |
| 1.22 | 12-11-2026 | PRD v1.34, approved by Umar (plan 71): `bikri_lots.lot_counter` and its unique index in migration 0022 (15.6, 15.8); a new بکری writes only its number and dates (15.6); `analytics_facts.adda_id` is null for a new بکری; the truck index is kept for old rows (15.8); diagram 7. It changes no amount or chain hash. |
| 1.21 | 10-11-2026 | PRD v1.33, Umar: in an edit, a change of only the buyer or only the seller looks up that side's rules only (diagram 12). No table changed. |
