# The vouchers (plans 10 and 15, PRD 15.1 to 15.4): ONE screen with a type list for وصولی, ادائیگی and
# پیشگی (FR-7.67), the panels under the form, the list, the cancel box and the اگراہی فہرست.
# Business words come from glossary.ftl only. Urdu says exactly what English says (NFR-URD-29).

## The three types and their screens.

# review: pending
vouchers-field-type = قسم

# review: pending
vouchers-type-receipt = { -wasooli }

# review: pending
vouchers-type-payment = { -adaigi }

# review: pending
vouchers-type-advance = { -peshgi-khata }

# review: pending
vouchers-receipt-title = { -wasooli }

# review: pending
vouchers-receipt-help = { -gahak } سے رقم لیں۔ رقم اس کے سب سے پرانے بلوں پر پہلے لگتی ہے۔ اگر { -beopari } اپنی { -peshgi } واپس کر رہا ہو تو "وصولی کس سے" میں { -beopari } چن لیں۔

# review: pending
vouchers-payment-title = { -adaigi }

# review: pending
vouchers-payment-help = { -beopari } یا کسی اور کھاتے کو رقم دیں۔ کسی { -gahak } کو رقم دینا { -naqd-udhar } ہے۔

# review: pending
vouchers-advance-title = { -peshgi-khata }

# review: pending
vouchers-advance-help = { -beopari } کو اس کا مال بکنے سے پہلے رقم دیں۔ کسی { -gahak } کو رقم دینا { -naqd-udhar } ہے۔ محفوظ کرنے کے بعد نیا بقایا نظر آتا ہے۔

# review: pending
vouchers-load-failed = واؤچر کی اسکرین کھل نہیں سکی

# review: pending
vouchers-new = نیا اندراج

# review: pending
vouchers-print = پرنٹ

# review: pending
vouchers-edit = تبدیل کریں

# review: pending
vouchers-cancel = واؤچر منسوخ کریں

# review: pending
vouchers-collection-open = { -agrahi } فہرست

## The number of a voucher: its series letter and its number.

# review: pending
vouchers-number-receipt = و-{ $number }

# review: pending
vouchers-number-payment = ا-{ $number }

# review: pending
vouchers-number-advance = پ-{ $number }

## After a save, an edit and a cancel. $kind is receipt, payment, advance or buyer-advance (a پیشگی to a
## buyer, saved as cash lent and still named پیشگی, PRD FR-15.11); $number is the number in its series.

# review: pending
vouchers-saved = { $kind ->
    [receipt] { -wasooli } { $number } محفوظ ہو گئی
    [payment] { -adaigi } { $number } محفوظ ہو گئی
    [buyer-advance] { -peshgi } { $number } محفوظ ہو گئی
   *[advance] { -peshgi-khata } { $number } محفوظ ہو گیا
}

# review: pending
vouchers-edited = { $kind ->
    [receipt] { -wasooli } { $number } میں تبدیلی محفوظ ہو گئی
    [payment] { -adaigi } { $number } میں تبدیلی محفوظ ہو گئی
    [buyer-advance] { -peshgi } { $number } میں تبدیلی محفوظ ہو گئی
   *[advance] { -peshgi-khata } { $number } میں تبدیلی محفوظ ہو گئی
}

# review: pending
vouchers-cancelled = { $kind ->
    [receipt] { -wasooli } { $number } منسوخ ہو گئی
    [payment] { -adaigi } { $number } منسوخ ہو گئی
    [buyer-advance] { -peshgi } { $number } منسوخ ہو گئی
   *[advance] { -peshgi-khata } { $number } منسوخ ہو گیا
}

# review: pending
vouchers-editing-note = { $kind ->
    [receipt] آپ { -wasooli } { $number } میں تبدیلی کر رہے ہیں۔
    [payment] آپ { -adaigi } { $number } میں تبدیلی کر رہے ہیں۔
   *[advance] آپ { -peshgi-khata } { $number } میں تبدیلی کر رہے ہیں۔
} محفوظ کرنے پر پرانا اندراج الٹ دیا جاتا ہے اور تاریخچے میں موجود رہتا ہے۔

## The fields of a voucher.

# review: pending
vouchers-field-date = تاریخ

# review: pending
vouchers-field-from = وصولی کس سے

# review: pending
vouchers-from-buyer = { -gahak }

# review: pending
vouchers-from-seller = { -beopari }

# review: pending
vouchers-field-buyer = { -gahak }

# review: pending
vouchers-field-seller = { -beopari }

# The account of an advance: a seller, or a buyer (PRD 15.4, FR-15.11).
# review: pending
vouchers-field-party = { -beopari } یا { -gahak }

# review: pending
vouchers-field-paid-to = کس کو ادائیگی

# review: pending
vouchers-field-amount = رقم

# review: pending
vouchers-fill-full = پورا بقایا

# review: pending
vouchers-fill-oldest = سب سے پرانا بل

# review: pending
vouchers-field-collector = اگراہی والا

# review: pending
vouchers-field-reason-lent = { -naqd-udhar } کی وجہ (اختیاری)

# review: pending
vouchers-reason-lent-hint = یہ رقم اس کے بلوں میں شامل ہو جاتی ہے اور اس کے باقی ذمے کے ساتھ { -agrahi } میں آتی ہے۔

# review: pending
vouchers-field-expected = متوقع مال یا موسم

# review: pending
vouchers-field-expected-hint = مثلاً آم کا موسم۔

# The tick of a seller's پیشگی (plan 110): off, it is an open advance kept on its own; on, it is taken off what we owe him.
# review: pending
vouchers-field-take-off = پچھلے { -baqaya } سے کاٹیں

# review: pending
vouchers-take-off-hint-off = یہ { -peshgi } الگ رہے گی۔ جو رقم اسے دینا باقی ہے وہ کم نہیں ہو گی۔

# review: pending
vouchers-take-off-hint-on = یہ رقم { -adaigi } کی طرح اس رقم سے کٹ جائے گی جو اسے دینا باقی ہے۔

# review: pending
vouchers-field-narration = تفصیل

# review: pending
vouchers-field-edit-reason = تبدیلی کی وجہ

# The box that asks why and the Owner's sign when a saved voucher is changed (PRD FR-15.3, plan 92).
# review: pending
vouchers-edit-sign-title = تبدیلیاں محفوظ کریں؟

# review: pending
vouchers-edit-sign-text = لکھیں کہ یہ اندراج کیوں بدلا جا رہا ہے، اور مالک کا { -dastakhat } لکھیں۔ اس کے بعد ہی تبدیلیاں محفوظ ہوں گی۔

# review: pending
vouchers-edit-sign-label = { -dastakhat }

# review: pending
vouchers-edit-sign-hint = تبدیلیاں صرف مالک کے { -dastakhat } سے محفوظ ہوتی ہیں۔

## What the backend says about the entry on the form (PRD FR-6.7, FR-7.68, FR-15.5, FR-15.12).

# review: pending
vouchers-current-balance = موجودہ بقایا

# review: pending
vouchers-new-balance = نیا بقایا

# review: pending
vouchers-return-limit = زیادہ سے زیادہ واپسی

# review: pending
vouchers-extra-credit-note = یہ رقم اس کے سب بلوں سے زیادہ ہے۔ زائد رقم اس کی جمع رقم رہے گی اور اس کے اگلے بل میں خود لگ جائے گی:

# review: pending
vouchers-owes-settled-note = اتنی رقم سے اس کے ذمے دکان کی رقم ادا ہو جائے گی:

# review: pending
vouchers-advance-hint = اس { -beopari } کو دینے کے لیے کچھ باقی نہیں۔ کیا یہ { -peshgi } ہے؟

# review: pending
vouchers-make-advance = { -peshgi } بنائیں

## The open bills of a buyer, under the form (PRD FR-7.58).

# review: pending
vouchers-bills-title = کھلے بل

# review: pending
vouchers-bills-failed = کھلے بل نہیں کھل سکے

# review: pending
vouchers-bills-none = اس { -gahak } کا کوئی بل کھلا نہیں۔

# review: pending
vouchers-bills-open = کل کھلی رقم

# review: pending
vouchers-bills-oldest = سب سے پرانا بل

# review: pending
vouchers-bills-credit = بلوں سے الگ جمع رقم

# review: pending
vouchers-days = { $days ->
    [1] ایک دن
   *[other] { $days } دن
}

# review: pending
vouchers-effect-full = پورا

# review: pending
vouchers-effect-part = کچھ حصہ

## Where a bill or a payable posting came from. $number is the number of the record, when it has one.

# review: pending
vouchers-source-bikri = { -bikri } { $number }

# review: pending
vouchers-source-opening = ابتدائی بقایا

# The advance a seller took with the goods of a sale (PRD FR-12.52 v1.57): it has no voucher number.
# review: pending
vouchers-source-bikri-advance = { -bikri } کے ساتھ { -peshgi }

# review: pending
vouchers-source-cash-lent = { -naqd-udhar }

# review: pending
vouchers-source-receipt = { -wasooli } { $number }

# review: pending
vouchers-source-general = { -general } { $number }

# review: pending
vouchers-source-purchase = خریداری { $number }

# A fruit credit on a seller (PRD FR-16.11, FR-7.59): $number is the پھل number.
# review: pending
vouchers-source-fruit = { -phal } { $number }

# review: pending
vouchers-source-other = دیگر اندراج

## What is payable to a seller, under the form (PRD FR-7.59).

# review: pending
vouchers-payables-title = ادائیگی باقی

# review: pending
vouchers-payables-failed = ادائیگی باقی کی رقم نہیں کھل سکی

# review: pending
vouchers-payables-none = اس { -beopari } کو دینے کے لیے کچھ باقی نہیں۔

# review: pending
vouchers-payables-open = کل ادائیگی باقی

# review: pending
vouchers-payables-owes = { -beopari } کے ذمے

## The advances of a seller, under his party card (PRD FR-7.60).

# review: pending
vouchers-advances-title = اس { -beopari } کا { -peshgi-khata }

# review: pending
vouchers-advances-none = اس { -beopari } کو ابھی کوئی { -peshgi } نہیں دی گئی۔

# review: pending
vouchers-advances-open = { -peshgi } باقی

# review: pending
vouchers-advances-last = آخری { -peshgi }

# review: pending
vouchers-advances-failed = { -peshgi-khata } کی فہرست کھل نہیں سکی

## The columns of the panels and the list.

# review: pending
vouchers-col-date = تاریخ

# review: pending
vouchers-col-number = نمبر

# review: pending
vouchers-col-source = ذریعہ

# review: pending
vouchers-col-account = کھاتہ

# review: pending
vouchers-col-amount = رقم

# What kind of account it is: a seller or a buyer (the advance list, PRD FR-15.11).
# review: pending
vouchers-col-kind = کھاتے کی قسم

# review: pending
vouchers-kind-buyer-advance = { -gahak }: { -peshgi }

# review: pending
vouchers-kind-buyer-lent = { -gahak }: { -naqd-udhar }

# review: pending
vouchers-col-bill = بل کی رقم

# review: pending
vouchers-col-credit = جمع

# review: pending
vouchers-col-paid = ادا شدہ

# review: pending
vouchers-col-adjusted = منہا شدہ

# review: pending
vouchers-col-open = باقی

# review: pending
vouchers-col-days = دن

# review: pending
vouchers-col-settles = یہ رقم نمٹائے گی

# review: pending
vouchers-col-returns = یہ رقم منہا کرے گی

# review: pending
vouchers-col-state = حالت

# review: pending
vouchers-state-saved = محفوظ

# review: pending
vouchers-state-cancelled = منسوخ

# A voucher found by the global search that was cancelled.
# review: pending
vouchers-hit-cancelled = منسوخ

## The list under the form.

# review: pending
vouchers-list-title-receipt = وصولیوں کی فہرست

# review: pending
vouchers-list-title-payment = ادائیگیوں کی فہرست

# review: pending
vouchers-list-title-advance = { -peshgi-khata } کی فہرست

# review: pending
vouchers-list-label = واؤچروں کی فہرست

# review: pending
vouchers-list-from = از

# review: pending
vouchers-list-to = تا

# review: pending
vouchers-list-account = کھاتہ

# review: pending
vouchers-list-failed = فہرست کھل نہیں سکی

# review: pending
vouchers-list-empty-receipt = آج کوئی وصولی نہیں

# review: pending
vouchers-list-empty-payment = آج کوئی ادائیگی نہیں

# review: pending
vouchers-list-empty-advance = آج کوئی { -peshgi } نہیں

# $key is the key that saves.
# review: pending
vouchers-list-empty-help = اوپر فارم بھریں اور { $key } دبائیں۔

# review: pending
vouchers-list-no-match = ان تاریخوں اور کھاتے کا کوئی واؤچر نہیں

# review: pending
vouchers-list-no-match-help = تاریخیں یا کھاتہ بدل کر دیکھیں۔

# review: pending
vouchers-list-clear = آج کی فہرست دکھائیں

# review: pending
vouchers-list-select-help = کسی واؤچر پر ↑ ↓ سے جائیں اور Enter دبا کر اسے تبدیل کریں۔

## A saved voucher that cannot be changed (PRD FR-15.3, FR-6.6).

# review: pending
vouchers-view-cancelled = یہ واؤچر منسوخ ہو چکا ہے۔ وجہ:

# review: pending
vouchers-view-closed = اس واؤچر کا دن بند ہو چکا ہے، اس لیے اسے تبدیل نہیں کیا جا سکتا۔ مالک دن دوبارہ کھولے تو تبدیلی ہو سکتی ہے۔

## Cancelling a voucher (PRD FR-7.8, FR-15.3). $number is its number, $amount its amount, $name the party.

# review: pending
vouchers-cancel-title = یہ واؤچر منسوخ کریں؟

# review: pending
vouchers-cancel-text-receipt = { -wasooli } { $number } (<num>{ $amount }</num>، { $name }) منسوخ ہو جائے گی۔ { -rokar } اور اس کا کھاتہ پہلے جیسے ہو جائیں گے، اور جو بل اس سے نمٹے تھے وہ دوبارہ کھل جائیں گے۔

# review: pending
vouchers-cancel-text-payment = { -adaigi } { $number } (<num>{ $amount }</num>، { $name }) منسوخ ہو جائے گی۔ { -rokar } اور اس کا کھاتہ پہلے جیسے ہو جائیں گے۔ اگر یہ { -gahak } کو { -naqd-udhar } تھا تو اس کا بل بھی ختم ہو جائے گا۔

# review: pending
vouchers-cancel-text-advance = { -peshgi-khata } { $number } (<num>{ $amount }</num>، { $name }) منسوخ ہو جائے گا۔ { -rokar } اور اس کا کھاتہ پہلے جیسے ہو جائیں گے، اور جو رقم اس { -peshgi } سے منہا ہو چکی تھی وہ دوبارہ { -beopari } کو دینی ہوگی۔

# review: pending
vouchers-cancel-reason = وجہ

# review: pending
vouchers-cancel-confirm = واؤچر منسوخ کریں

# review: pending
vouchers-cancel-confirm-cash = ہاں، منسوخ کریں

## The print box of a voucher (PRD FR-15.2).

# $number is the number in its series.
# review: pending
vouchers-print-title = واؤچر { $number } پرنٹ کریں

## اگراہی فہرست (PRD FR-15.6, FR-7.61).

# review: pending
vouchers-collection-title = { -agrahi } فہرست

# review: pending
vouchers-collection-help = ہر وہ { -gahak } جس کے ذمے رقم ہے، اگراہی والے اور شہر کے حساب سے۔ صرف وصول ہونے والی رقم لکھیں اور سب ایک ساتھ محفوظ کریں۔ خالی یا 0 والی لائن چھوڑ دی جاتی ہے۔

# review: pending
vouchers-collection-back = { -wasooli } پر واپس

# $count is the number of buyers on the list.
# review: pending
vouchers-collection-count = { $count ->
    [1] فہرست میں ایک { -gahak } ہے۔
   *[other] فہرست میں { $count } { -gahak } ہیں۔
}

# review: pending
vouchers-collection-receipt-date = رسیدوں کی تاریخ

# review: pending
vouchers-collection-total = کل ذمے

# review: pending
vouchers-collection-col-group = اگراہی والا اور شہر

# review: pending
vouchers-collection-col-dues = ذمے

# review: pending
vouchers-collection-col-received = وصول رقم

# review: pending
vouchers-collection-group-separator = {"، "}

# review: pending
vouchers-collection-save = سب محفوظ کریں

# $count is the number of receipts saved; $refused the number that were not saved.
# review: pending
vouchers-collection-saved = { $count ->
    [1] ایک وصولی محفوظ ہو گئی
   *[other] { $count } وصولیاں محفوظ ہو گئیں
}

# review: pending
vouchers-collection-some-refused = { $count ->
    [1] ایک وصولی محفوظ ہو گئی
   *[other] { $count } وصولیاں محفوظ ہو گئیں
}، { $refused } محفوظ نہیں ہو سکیں۔ وجہ لائن میں دیکھیں۔

# review: pending
vouchers-collection-problems = یہ وصولیاں محفوظ نہیں ہوئیں

# review: pending
vouchers-collection-empty = کسی { -gahak } کے ذمے کچھ نہیں

# review: pending
vouchers-collection-empty-help = جب تک { -gahak } کے ذمے رقم ہے وہ اس فہرست میں رہتا ہے۔ دوسرا اگراہی والا یا شہر چن کر دیکھیں۔

# review: pending
vouchers-collection-failed = { -agrahi } فہرست کھل نہیں سکی

# review: pending
vouchers-collection-grid-label = { -agrahi } کی فہرست

# $key is the key that saves and prints, for example Ctrl+Enter.
# review: pending
vouchers-print-help = یہاں جو پرچی چنیں گے، وہی واؤچر محفوظ کرتے وقت { $key } سے بھی پرنٹ ہوگی۔

# This row is not touched by the amount typed (a table cell, read by a screen reader).
# review: pending
vouchers-effect-none = کچھ نہیں

# F9 pressed before anything was saved: the slip is made from a saved voucher.
# review: pending
vouchers-print-save-first = پرنٹ کرنے کے لیے پہلے واؤچر محفوظ کریں۔

## The waiting list: several vouchers entered one after another and saved together (PRD FR-15.1).

# review: pending
vouchers-add-to-list = فہرست میں رکھیں

# review: pending
vouchers-waiting-title = محفوظ ہونا باقی

# review: pending
vouchers-waiting-help = { $key } دبانے پر یہ سب ایک ایک کر کے محفوظ ہوں گے۔ جو واؤچر محفوظ نہ ہو سکے وہ وجہ کے ساتھ یہیں رہے گا۔

# review: pending
vouchers-waiting-count = { $count ->
    [one] ایک واؤچر محفوظ ہونا باقی
   *[other] { $count } واؤچر محفوظ ہونا باقی
}

# review: pending
vouchers-inactive-hint = پہلے اس کھاتے کو فعال کریں ({ -index } میں کھاتہ کھول کر)، پھر واؤچر دوبارہ لکھیں۔

# review: pending
vouchers-truncated-note = { $total } میں سے سب سے پرانے { $shown } دکھائے گئے ہیں۔

# review: pending
vouchers-col-type = قسم

# review: pending
vouchers-state-waiting = محفوظ ہونا باقی

# review: pending
vouchers-state-declined = محفوظ نہیں ہوا: { -rokar } کے سوال پر آپ نے واپس جانا چنا

# review: pending
vouchers-remove = فہرست سے ہٹائیں

# review: pending
vouchers-saved-many = { $count } واؤچر محفوظ ہو گئے

# review: pending
vouchers-some-refused = { $count ->
    [one] ایک واؤچر محفوظ نہیں ہو سکا۔ فہرست میں وجہ دیکھیں۔
   *[other] { $count } واؤچر محفوظ نہیں ہو سکے۔ فہرست میں وجہ دیکھیں۔
}

## The number of a voucher of the روکڑ area (plan 17): its series letters and its number.

# review: pending
vouchers-number-shop-expense = خ-{ $number }

# review: pending
vouchers-number-personal-expense = ذ-{ $number }

# review: pending
vouchers-number-personal-return = ذو-{ $number }

# review: pending
vouchers-number-money-lent = ر-{ $number }

# review: pending
vouchers-number-money-lent-return = رو-{ $number }

# review: pending
vouchers-number-capital-in = س-{ $number }

# review: pending
vouchers-number-capital-out = سو-{ $number }

# review: pending
vouchers-number-khata-out = کد-{ $number }

# review: pending
vouchers-number-khata-in = کا-{ $number }

# review: pending
vouchers-number-general = ج-{ $number }

## اگراہی فہرست پرنٹ کرنا (plan 17e, PRD FR-15.6).

# The title of the print box of the collection list.
# review: pending
vouchers-collection-print-title = { -agrahi } فہرست پرنٹ کریں

# review: pending
vouchers-collection-print-help = { -agrahi } فہرست، جیسی اسکرین پر ہے ویسی ہی پرنٹ ہوگی۔ زبان اور پرنٹ کی جگہ چنیں۔

# The hint inside the search box of the collection list (the code, the name or the phone of a buyer).
# review: pending
vouchers-collection-search = گاہک کا کوڈ، نام یا فون لکھیں

# A voucher of the other kinds (an expense, a loan, a khata, capital, a journal). $number, $amount, $name.
# review: pending
vouchers-cancel-text-other = { $number } (<num>{ $amount }</num>، { $name }) منسوخ ہو جائے گا۔ { -rokar } اور اس کے کھاتے پہلے جیسے ہو جائیں گے۔ یہ فہرست میں منسوخ کے طور پر رہے گا۔

# review: pending
vouchers-cancelled-other = { $number } منسوخ ہو گیا

# Under the seller's payables, when he has an open advance (plan 100 A, PRD v1.61).
# review: pending
vouchers-payables-net-note = { -peshgi } باقی: <num>{ $advance }</num>، { -khalis } دینا: <num>{ $net }</num>

## The print box of a list of the cash book area (plan 112, PRD FR-19.10): one entry, the list on screen,
## or the days chosen.

# The title of the box. $list: the name of the list, for example "List of receipts".
# review: pending
vouchers-list-print-title = پرنٹ: { $list }

# review: pending
vouchers-list-print-what = کیا پرنٹ کریں

# review: pending
vouchers-list-print-selected = منتخب اندراج

# review: pending
vouchers-list-print-all = اس فہرست کے سب اندراج

# review: pending
vouchers-list-print-dates = تاریخیں چنیں

# review: pending
vouchers-list-print-no-selection = صرف ایک اندراج پرنٹ کرنے کے لیے فہرست میں اس کی قطار چنیں۔

# $from, $to: the days on screen.
# review: pending
vouchers-list-print-help-screen = <num>{ $from }</num> سے <num>{ $to }</num> تک کے سب اندراج پرنٹ ہوں گے، اسی فہرست کے فلٹروں کے ساتھ۔

# review: pending
vouchers-list-print-help-dates = ان تاریخوں کے سب اندراج پرنٹ ہوں گے، فہرست کے باقی فلٹروں کے ساتھ۔

# review: pending
vouchers-list-print-shortcuts = فوری تاریخیں
