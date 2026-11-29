# The day book (PRD FR-19.18, plan 103). Business words come from glossary.ftl.
# Reviewer (English): pending, the English reviewer and the Owner (NFR-URD-21).

roznamcha-title = { -roznamcha }
roznamcha-help =
    The whole book of one day: every entry with its accounts, in time order. Page Up opens the day before and Page Down the day after.
roznamcha-failed = The { -roznamcha } could not be read
roznamcha-print = Print the day
roznamcha-print-preview-title = { -roznamcha } print preview

roznamcha-day-nav-label = Days of the { -roznamcha }
roznamcha-day-title = <num>{ $date }</num>
roznamcha-day-open = Day open
roznamcha-day-closed = Day closed
roznamcha-first-day-note = This is the first day

roznamcha-card-cash-start = Cash at the start
roznamcha-card-cash-in = Cash in
roznamcha-card-cash-out = Cash out
roznamcha-card-cash-end = Cash at the end
roznamcha-check-label = { -banaam } and { -jama } check
roznamcha-check-equal = Equal
roznamcha-check-different = Not equal
roznamcha-check-warning = The day’s { -banaam } and { -jama } are not equal. Check at once.

roznamcha-types-label = Entry type
roznamcha-types-all = All
roznamcha-type-bikri = { -bikri }
roznamcha-type-receipt = { -wasooli }
roznamcha-type-payment = { -adaigi }
roznamcha-type-advance = { -peshgi }
roznamcha-type-expense = { -kharcha }
roznamcha-type-lent = { -adhar-raqam }
roznamcha-type-khata = { -alag-khata }
roznamcha-type-capital = { -sarmaya }
roznamcha-type-garden = { -bagh }
roznamcha-type-trip = { -safar }
roznamcha-type-fruit = { -phal }
roznamcha-type-general = { -general }
roznamcha-type-opening = { -ibtidai-baqaya }
roznamcha-type-month-close = Month close
roznamcha-type-other = Other

# What one entry is: the title of its block.
roznamcha-entry-bikri = { -bikri }
roznamcha-entry-bikri-later = Later { -bikri }
roznamcha-entry-receipt = { -wasooli }
roznamcha-entry-payment = { -adaigi }
roznamcha-entry-advance = { -peshgi }
roznamcha-entry-bikri-advance = { -peshgi } with { -bikri }
roznamcha-entry-buyer-advance = { -peshgi } ({ -gahak })
roznamcha-entry-shop-expense = { -dukan-kharcha }
roznamcha-entry-personal-expense = { -zati-kharcha }
roznamcha-entry-personal-return = { -zati-kharcha } { -wapsi }
roznamcha-entry-money-lent = { -adhar-raqam }
roznamcha-entry-money-lent-return = { -adhar-raqam } { -wapsi }
roznamcha-entry-cash-lent = { -naqd-udhar }
roznamcha-entry-khata-out = { -alag-khata }: paid out
roznamcha-entry-khata-in = { -alag-khata }: received
roznamcha-entry-capital-in = { -sarmaya } invested
roznamcha-entry-capital-out = { -sarmaya } taken back
roznamcha-entry-garden-installment = { -bagh } { -qist }
roznamcha-entry-garden-cost = { -bagh } cost
roznamcha-entry-garden-other-sale = { -bagh }: sale in { -dusri-dukan }
roznamcha-entry-garden-refund = Relief refund
roznamcha-entry-garden-close = { -bagh } closing
roznamcha-entry-purchase = { -khareedari }
roznamcha-entry-trip-cost = { -safar } cost
roznamcha-entry-trip-other-sale = { -safar }: sale in { -dusri-dukan }
roznamcha-entry-fruit = { -phal }
roznamcha-entry-general = { -general }
roznamcha-entry-opening = { -ibtidai-baqaya }
roznamcha-entry-month-close = Month close
roznamcha-entry-other = Other entry

roznamcha-filter-number = Entry number
roznamcha-filter-number-hint = For example 12
roznamcha-filter-account = Party or account
roznamcha-show-history = Show old and cancelled too

roznamcha-open-entry = Open { $title }
roznamcha-lines-label = Lines of { $title }
# Between two party names in a block's header.
roznamcha-name-comma = ,
roznamcha-more-parties = and { $count } more
roznamcha-status-old = Old version
roznamcha-status-reversal = Reversal
roznamcha-status-cancelled = Cancelled

roznamcha-empty = No entry on { $date }
roznamcha-empty-help = Choose another day, or go to today.
roznamcha-empty-today-help = Press Alt+B for a new { -bikri }.
roznamcha-new-bikri = New { -bikri }
roznamcha-empty-filtered = No entry matches these filters
roznamcha-empty-filtered-help = Take the filters away to see the whole day.
roznamcha-clear-filters = Clear all filters

roznamcha-print-day-total = Day’s { -meezan }

# The header of the printed day book (the backend sends these IDs, plan 103).
print-roznamcha-title = { -roznamcha }
print-roznamcha-day = Day
print-roznamcha-number = Entry number
print-roznamcha-col-time = Time
print-roznamcha-col-old-debit = Old { -banaam } (not in the total)
print-roznamcha-col-old-credit = Old { -jama } (not in the total)
