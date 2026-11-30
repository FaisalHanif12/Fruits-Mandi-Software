### Party ledgers (plan 66, PRD FR-12.43): each buyer's and each seller's own ledger, in three levels.
### Level 1 is the list of parties, level 2 the statement of one party, level 3 the day slip.
### Every Urdu line says what its English line says (NFR-URD-29).

## The screen

# review: pending
party-ledgers-title = Party Ledgers

# review: pending
party-ledgers-help = First choose Buyer or Seller and press Enter on a party: his ledger shows one row for each date on which he has an entry, 30 days at a time. Press Enter on a date: that day's slip opens right under its row, and you can print it there. Use the buttons under the table, or Page Up and Page Down, to move 30 days back or forward. Esc goes back to the list.

# review: pending
party-ledgers-side-label = Kind of party

# review: pending
party-ledgers-side-buyer = { -gahak }

# review: pending
party-ledgers-side-seller = { -beopari }

## Level 1: the list of parties

# review: pending
party-ledgers-search = Type a code or a name

# review: pending
party-ledgers-list-label = List of party ledgers

# review: pending
party-ledgers-list-failed = The party ledgers could not be opened

# review: pending
party-ledgers-col-code = Code

# review: pending
party-ledgers-col-name = Name

# review: pending
party-ledgers-col-debit = { -banaam }

# review: pending
party-ledgers-col-credit = { -jama }

# review: pending
party-ledgers-empty-buyer = No { -gahak } yet

# review: pending
party-ledgers-empty-seller = No { -beopari } yet

# review: pending
party-ledgers-empty-help = Add a buyer or a seller in the Index. { -chukta-khata } buyers have no ledger of their own.

# review: pending
party-ledgers-empty-action = Open the Index

# review: pending
party-ledgers-no-match = No party found

# review: pending
party-ledgers-no-match-help = Try another code or name.

# review: pending
party-ledgers-clear = Clear the search

## Level 2: the statement of one party

# review: pending
party-ledgers-back-list = Party list

# review: pending
party-ledgers-statement-label = Ledger of this party

# review: pending
party-ledgers-statement-failed = The ledger could not be opened

# review: pending
party-ledgers-from = From

# review: pending
party-ledgers-to = To

# review: pending
party-ledgers-col-date = Date

# review: pending
party-ledgers-col-previous = { -sabiqa-raqam }

# review: pending
party-ledgers-col-buyer-charged = Charged

# review: pending
party-ledgers-col-buyer-paid = Paid

# review: pending
party-ledgers-col-seller-charged = Credited

# review: pending
party-ledgers-col-seller-paid = Paid to him

# review: pending
party-ledgers-col-balance = New { -baqaya }

# review: pending
party-ledgers-statement-no-match = No entries in this period

# review: pending
party-ledgers-statement-no-match-help = Try other first and last dates.

# review: pending
party-ledgers-clear-dates = Clear the dates

## Level 2: 30 days at a time and a day opened in place (PRD FR-12.47, plan 74)

# review: pending
party-ledgers-nav-label = Move 30 days back or forward

# review: pending
party-ledgers-back-days = Earlier <num>{ $days }</num> days

# review: pending
party-ledgers-forward-days = Later <num>{ $days }</num> days

# review: pending
party-ledgers-range = <num>{ $from }</num> to <num>{ $to }</num>

# review: pending
party-ledgers-nav-latest = Already the latest days

# review: pending
party-ledgers-nav-latest-button = Back to the days up to today

# review: pending
party-ledgers-goto = Go to date

# review: pending
party-ledgers-goto-hint = Type a day, for example 05-11-2026. The entry of that day opens. A short form works too: 5 is the 5th of this month.

# review: pending
party-ledgers-goto-placeholder = DD-MM-YYYY

# review: pending
party-ledgers-goto-none = No entry on this date: <num>{ $date }</num>. The days around it are below.

# review: pending
party-ledgers-window-empty = No entries in these days

# review: pending
party-ledgers-window-empty-help = Press the earlier button below, or go to a date.

# review: pending
party-ledgers-day-heading = Slip of <num>{ $date }</num>

# review: pending
party-ledgers-day-print-name = Print preview of the slip of { $date }

## Level 3: the day slip

# review: pending
party-ledgers-back-statement = Back to the ledger

# review: pending
party-ledgers-day-title = <name>{ $name }</name> <code>{ $code }</code>, <date>{ $date }</date>

## Plan 78 B1 to B3: a statement with one row for each entry.

# review: pending
party-ledgers-col-entry = Entry

# review: pending
party-ledgers-col-detail = Details

# One goods line of a sale row, as R5 writes it, "(item qty . rate)" (plan 109). It comes in two parts, so a
# narrow column breaks it only between them. $item: the item with its quality, or a seller's lot name.
# review: pending
party-ledgers-goods-item = ({ $item }

# review: pending
party-ledgers-goods-figures = { $qty } . { $rate })

# Goods sold by weight: the kilos before the rate per kg.
# review: pending
party-ledgers-goods-figures-weight = { $qty }, { $weight } kg . { $rate })

# Plan 109: what makes up a sale row. A buyer: goods value, commission and laga (together his debit).
# A seller: gross sale, commission and other deductions (the gross less both is his credit).
# review: pending
party-ledgers-col-goods = Value of Goods

# review: pending
party-ledgers-col-commission = { -commission }

# review: pending
party-ledgers-col-laga = { -laga }

# review: pending
party-ledgers-col-gross = { -kham-bikri }

# review: pending
party-ledgers-col-deductions = Deductions

# The part of the credit a buyer paid on the spot, in the same row as his bill (PRD FR-12.44).
# review: pending
party-ledgers-col-cash = Cash

# The first line of a window that starts after the first entry: the balance before it.
# review: pending
party-ledgers-brought-forward = { -sabiqa-raqam }

# The running balance after an entry.
# review: pending
party-ledgers-col-running = { -baqaya }

# Shown beside an entry that an edit or a cancel replaced (only with the cancelled entries shown).
# review: pending
party-ledgers-replaced = Replaced

# review: pending
party-ledgers-show-history = Show cancelled too

# $reason: the reason typed with the edit.
# review: pending
party-ledgers-edited-reason = Reason for the change: { $reason }

# review: pending
party-ledgers-day-slip-button = Slip of this day

# review: pending
party-ledgers-open-record = Open the entry
