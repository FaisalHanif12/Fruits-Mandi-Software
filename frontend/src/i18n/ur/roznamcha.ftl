# روزنامچہ، دن کی کتاب (PRD FR-19.18، plan 103). Business words come from glossary.ftl.
# Reviewer (Urdu): pending, the Urdu reviewer and the munshi (NFR-URD-4).

roznamcha-title = { -roznamcha }
roznamcha-help =
    ایک دن کی پوری کتاب: ہر اندراج اس کے کھاتوں کے ساتھ، وقت کی ترتیب میں۔ Page Up پچھلا دن اور Page Down اگلا دن کھولتا ہے۔
roznamcha-failed = { -roznamcha } نہیں کھل سکا
roznamcha-print = دن کا پرنٹ
roznamcha-print-preview-title = { -roznamcha } کا پرنٹ

roznamcha-day-nav-label = { -roznamcha } کے دن
roznamcha-day-title = <num>{ $date }</num>
roznamcha-day-open = دن کھلا ہے
roznamcha-day-closed = دن بند ہے
roznamcha-first-day-note = یہ پہلا دن ہے

roznamcha-card-cash-start = دن کے شروع میں { -rokar }
roznamcha-card-cash-in = { -rokar } میں آمد
roznamcha-card-cash-out = { -rokar } سے نکاسی
roznamcha-card-cash-end = آخر میں { -rokar }
roznamcha-check-label = { -banaam } اور { -jama } کی جانچ
roznamcha-check-equal = برابر ہیں
roznamcha-check-different = برابر نہیں
roznamcha-check-warning = دن کے { -banaam } اور { -jama } برابر نہیں۔ فوراً جانچیں۔

roznamcha-types-label = اندراج کی قسم
roznamcha-types-all = سب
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
roznamcha-type-month-close = مہینہ بند
roznamcha-type-other = دیگر

# What one entry is: the title of its block.
roznamcha-entry-bikri = { -bikri }
roznamcha-entry-bikri-later = بعد کی { -bikri }
roznamcha-entry-receipt = { -wasooli }
roznamcha-entry-payment = { -adaigi }
roznamcha-entry-advance = { -peshgi }
roznamcha-entry-bikri-advance = { -peshgi } { -bikri } نمبر
roznamcha-entry-buyer-advance = { -peshgi } ({ -gahak })
roznamcha-entry-shop-expense = { -dukan-kharcha }
roznamcha-entry-personal-expense = { -zati-kharcha }
roznamcha-entry-personal-return = { -zati-kharcha } { -wapsi }
roznamcha-entry-money-lent = { -adhar-raqam }
roznamcha-entry-money-lent-return = { -adhar-raqam } { -wapsi }
roznamcha-entry-cash-lent = { -naqd-udhar }
roznamcha-entry-khata-out = { -alag-khata }: رقم دی
roznamcha-entry-khata-in = { -alag-khata }: رقم آئی
roznamcha-entry-capital-in = { -sarmaya } جمع
roznamcha-entry-capital-out = { -sarmaya } { -wapsi }
roznamcha-entry-garden-installment = { -bagh } کی { -qist }
roznamcha-entry-garden-cost = { -bagh } خرچ
roznamcha-entry-garden-other-sale = { -bagh }: { -dusri-dukan } میں فروخت
roznamcha-entry-garden-refund = رعایت { -wapsi }
roznamcha-entry-garden-close = { -bagh } کی بندش
roznamcha-entry-purchase = { -khareedari }
roznamcha-entry-trip-cost = { -safar } خرچ
roznamcha-entry-trip-other-sale = { -safar }: { -dusri-dukan } میں فروخت
roznamcha-entry-fruit = { -phal }
roznamcha-entry-general = { -general }
roznamcha-entry-opening = { -ibtidai-baqaya }
roznamcha-entry-month-close = مہینہ بند
roznamcha-entry-other = دیگر اندراج

roznamcha-filter-number = اندراج کا نمبر
roznamcha-filter-number-hint = مثلاً 12
roznamcha-filter-account = پارٹی یا { -khata }
roznamcha-show-history = پرانے اور منسوخ بھی دکھائیں

roznamcha-open-entry = { $title } کھولیں
roznamcha-lines-label = { $title } کی لائنیں
# Between two party names in a block's header.
roznamcha-name-comma = ،
roznamcha-more-parties = اور { $count } مزید
roznamcha-status-old = پرانا اندراج
roznamcha-status-reversal = الٹا اندراج
roznamcha-status-cancelled = منسوخ

roznamcha-empty = { $date } کو کوئی اندراج نہیں
roznamcha-empty-help = دوسرا دن چنیں، یا آج پر جائیں۔
roznamcha-empty-today-help = نئی { -bikri } کے لیے Alt+B دبائیں۔
roznamcha-new-bikri = نئی { -bikri }
roznamcha-empty-filtered = ان فلٹروں سے کوئی اندراج نہیں ملا
roznamcha-empty-filtered-help = فلٹر ہٹائیں تو پورا دن نظر آئے گا۔
roznamcha-clear-filters = سب فلٹر ہٹائیں

roznamcha-print-day-total = دن کا { -meezan }

# The header of the printed day book (the backend sends these IDs, plan 103).
print-roznamcha-title = { -roznamcha }
print-roznamcha-day = دن
print-roznamcha-number = اندراج کا نمبر
print-roznamcha-col-time = وقت
print-roznamcha-col-old-debit = پرانا { -banaam } (میزان میں شامل نہیں)
print-roznamcha-col-old-credit = پرانا { -jama } (میزان میں شامل نہیں)
