### Ask the app: the chat window above a round button at the end of every screen (plans 49 and 51, PRD 7.7, FR-7.72 to FR-7.88).
### Every Urdu line says what its English line says (NFR-URD-29). The words of an ANSWER are written by the
### model under the checks of FR-7.76; only the panel's own fixed words are here. Business words come from
### glossary.ftl.

## The chat window, its launcher and the status bar button (FR-5.5, FR-7.73).

# review: pending
assistant-button = سوال پوچھیں
# review: pending
assistant-button-count = آج <num>{ $used }</num> / <num>{ $limit }</num>
# review: pending
assistant-dock-label = سوال پوچھیں
# review: pending
assistant-dock-title = عدنان اسسٹنٹ
# review: pending
assistant-close = چیٹ کھڑکی بند کریں
# review: pending
assistant-larger = کھڑکی بڑی کریں
# review: pending
assistant-smaller = کھڑکی چھوٹی کریں
# review: pending
assistant-state-ready = تیار
# review: pending
assistant-state-working = جواب تیار ہو رہا ہے
# review: pending
assistant-state-offline = انٹرنیٹ نہیں ہے
# review: pending
assistant-state-off = بند ہے
# review: pending
assistant-new-conversation = نیا سوال
# review: pending
assistant-conversation-label = سوالات اور جوابات
# review: pending
assistant-box-label = اپنا سوال لکھیں
# review: pending
assistant-box-placeholder = اپنا سوال لکھیں اور { $key } دبائیں
# review: pending
assistant-send = بھیجیں
# review: pending
assistant-empty-title = السلام علیکم! اپنے حساب کے بارے میں مجھ سے کچھ بھی پوچھیں۔
# review: pending
assistant-empty-help = مثلاً: اکرم کا کتنا بقایا ہے؟ آج کا { -commission } کتنا ہوا؟ نیچے کے فوری سوالوں سے بھی شروع کر سکتے ہیں۔
# review: pending
assistant-off = سوال پوچھنا بند ہے۔ آپ اسے ترتیبات میں چالو کر سکتے ہیں۔ فوری سوال چلتے ہیں۔
# review: pending
assistant-no-key = سوال پوچھنے کے لیے OpenRouter کی کلید ابھی محفوظ نہیں۔ ترتیبات میں کلید لگائیں۔ فوری سوال چلتے ہیں۔
# review: pending
assistant-open-settings = ترتیبات کھولیں
# review: pending
assistant-status-failed = سوال پوچھنے کی حالت نہیں پڑھی جا سکی
# review: pending
assistant-count-label = آج کے سوالوں کی گنتی

## The working state: the first line at once, then one line per step (NFR-AI-3).

# review: pending
assistant-understanding = سوال سمجھ رہا ہوں…
# review: pending
assistant-working-label = جواب تیار ہو رہا ہے
# review: pending
assistant-step-generic = جواب تیار کر رہا ہوں…
# review: pending
assistant-step-finding = { $text } کو تلاش کر رہا ہوں…
# review: pending
assistant-step-reading-card = { $name } کا کارڈ دیکھ رہا ہوں…
# review: pending
assistant-step-reading-ledger = { $name } کا { -khata } دیکھ رہا ہوں…
# review: pending
assistant-step-reading-report = رپورٹ { $report } دیکھ رہا ہوں…
# review: pending
assistant-step-reading-analytics = { -tajziat } دیکھ رہا ہوں…
# review: pending
assistant-step-reading-tiles = ڈیش بورڈ کی رقمیں دیکھ رہا ہوں…
# review: pending
assistant-step-period = مدت کی تاریخیں نکال رہا ہوں…
# review: pending
assistant-step-calculating = حساب لگا رہا ہوں…
# review: pending
assistant-step-estimating = اندازہ لگا رہا ہوں…
# review: pending
assistant-step-checking = حساب جانچ رہا ہوں…
# review: pending
assistant-step-rewriting = جواب دوبارہ لکھ رہا ہوں…
# review: pending
assistant-step-understood = { $kind ->
    [list] سمجھ گیا: آپ کھاتوں سے ایک فہرست چاہتے ہیں۔
    [print] سمجھ گیا: آپ کچھ پرنٹ کرنا چاہتے ہیں۔
    [help] سمجھ گیا: آپ جاننا چاہتے ہیں کہ ایپ میں یہ کام کیسے ہوتا ہے۔
    [advice] سمجھ گیا: آپ مشورہ چاہتے ہیں۔
   *[figure] سمجھ گیا: آپ کھاتوں سے ایک رقم چاہتے ہیں۔
}
# review: pending
assistant-step-writing = جواب لکھ رہا ہوں…
# review: pending
assistant-step-retrying = معمول سے زیادہ دیر لگ رہی ہے، دوبارہ کوشش کر رہا ہوں…
# review: pending
assistant-step-tools-off = اب بھی دیر ہو رہی ہے۔ مزید پڑھنا بند کر کے جو پڑھ چکا ہوں اسی سے جواب لکھ رہا ہوں…
# review: pending
assistant-waited = { $seconds } سیکنڈ انتظار

## The quick questions (FR-7.80). They need no internet and no model, and they are not counted.

# review: pending
assistant-chips-label = فوری سوال
# review: pending
assistant-chip-sales = آج کی { -bikri }
# review: pending
assistant-chip-commission = آج کا { -commission }
# review: pending
assistant-chip-cash = موجود { -rokar }
# review: pending
assistant-chip-dues = گاہکوں کے ذمے
# review: pending
assistant-chip-total-dues = { -kul-agrahi }
# review: pending
assistant-chip-dead = { -doobi-raqam }
# review: pending
assistant-chip-payable = بیوپاریوں کو { -adaigi } باقی
# review: pending
assistant-chip-advances = پیشگی باقی
# review: pending
assistant-chip-stock = { -baqi-maal }
# review: pending
assistant-chip-party = کسی پارٹی کا { -khata }
# review: pending
assistant-party-pick-label = پارٹی چنیں
# review: pending
assistant-party-pick-hint = پارٹی کا کوڈ یا نام لکھیں
# review: pending
assistant-party-cancel = رہنے دیں

## The answer block (FR-7.74, FR-7.75, FR-7.76).

# review: pending
assistant-you-asked = آپ کا سوال
# review: pending
assistant-answer-label = جواب
# review: pending
assistant-checked = جانچا ہوا
# review: pending
assistant-direction-more = زیادہ
# review: pending
assistant-direction-less = کم
# review: pending
assistant-direction-same = برابر
# review: pending
assistant-table-label = { $source } کی قطاریں
# review: pending
assistant-table-more = { $count } میں سے پہلی { $shown } قطاریں دکھائی ہیں، باقی پوری رپورٹ میں ہیں
# review: pending
assistant-table-totals = { -meezan }
# review: pending
assistant-chart-label = ماہانہ رقوم کا چارٹ
# review: pending
assistant-chart-past = گزرے مہینے
# review: pending
assistant-chart-ahead = آنے والے مہینے (اندازہ)
# review: pending
assistant-sources-line = ماخذ: { $sources }، { $time }
# review: pending
assistant-open-report = پوری رپورٹ کھولیں
# review: pending
assistant-open-report-of = { $source }: پوری رپورٹ کھولیں
# review: pending
assistant-print = پرنٹ
# review: pending
assistant-next-label = اگلے سوال
# review: pending
assistant-rerun-note = یہ پرانا سوال آج کے کھاتوں پر دوبارہ چلایا گیا ہے۔ رقمیں اس وقت سے بدل چکی ہو سکتی ہیں۔

# The button of a source when the answer left some of its rows out (plan 108); it opens the same report.
# review: pending
assistant-show-more = مزید دیکھیں

# review: pending
assistant-show-more-of = { $source }: مزید دیکھیں

# The backend writes it at the end of a list it cut short (plan 108). $count: how many more there are.
# review: pending
assistant-list-more = اور { $count } مزید

## The two bands (FR-7.74, FR-7.86, FR-7.88).

# review: pending
assistant-band-estimate = اندازہ، یقینی نہیں
# review: pending
assistant-band-advice = مشورہ، فیصلہ آپ کا
# review: pending
assistant-band-general = عام مشورہ
# review: pending
assistant-band-general-note = دکان کے لیے عام مشورہ، آپ کے کھاتوں سے نہیں
# review: pending
assistant-estimate-same-pace = اسی رفتار سے
# review: pending
assistant-estimate-same-growth = اسی اضافے سے
# review: pending
assistant-estimate-same-season = پچھلے سال جیسا
# review: pending
assistant-estimate-what-if = اگر رفتار <num>{ $factor }</num> ہو
# review: pending
assistant-estimate-what-if-any = اگر رفتار بدل جائے
# review: pending
assistant-chart-what-if = اگر رفتار { $factor } ہو
# review: pending
assistant-estimate-year-so-far = اس سال اب تک (آپ کے کھاتوں سے)
# review: pending
assistant-estimate-year-months = کھاتوں کے <num>{ $count }</num> مہینے، { $from } سے { $to } تک
# review: pending
assistant-estimate-year-month = کھاتوں کا ایک مہینہ: { $from }
# review: pending
assistant-estimate-year-left = باقی مہینوں کا اندازہ
# review: pending
assistant-estimate-year-total = پورا سال
# review: pending
assistant-estimate-year-note = موجودہ مہینہ پورے اندازے والے مہینے کے طور پر گنا گیا ہے؛ اس کے اب تک کے دن الگ سے شامل نہیں کیے گئے۔
# review: pending
assistant-estimate-months = بنیاد: <num>{ $count }</num> مہینے، { $from } سے { $to } تک
# review: pending
assistant-estimate-ahead = اندازے کے مہینے: { $from } سے { $to } تک
# review: pending
assistant-estimate-few-months = کھاتوں میں صرف <num>{ $count }</num> پورے مہینے ہیں، اس لیے اندازہ نہیں لگایا جا سکا۔

## The states that are not an answer (FR-7.77, FR-7.79, FR-7.81, FR-7.82).

# review: pending
assistant-which-one = کون سا؟
# review: pending
assistant-which-one-more = اور بھی ہیں، کوڈ لکھیں
# review: pending
assistant-not-found = یہ نام نہیں ملا
# review: pending
assistant-not-found-closest = سب سے قریب کے نام:
# review: pending
assistant-not-found-role = { $role ->
    [seller] آپ جس { -beopari } کا پوچھ رہے ہیں، اس نام کا کوئی { -beopari } نہیں۔
    [buyer] آپ جس { -gahak } کا پوچھ رہے ہیں، اس نام کا کوئی { -gahak } نہیں۔
    [item] آپ جس { -qism-maal } کا پوچھ رہے ہیں، اس نام کی کوئی { -qism-maal } نہیں۔
    [partner] آپ جس { -shirakat-dar } کا پوچھ رہے ہیں، اس نام کا کوئی { -shirakat-dar } نہیں۔
    [garden] آپ جس { -bagh } کا پوچھ رہے ہیں، اس نام کا کوئی { -bagh } نہیں۔
    [trip] آپ جس { -market-safar } کا پوچھ رہے ہیں، اس نام کا کوئی { -market-safar } نہیں۔
   *[any] آپ جس نام کا پوچھ رہے ہیں، وہ کھاتوں میں نہیں ملا۔
}
# review: pending
assistant-found-as-other = یہ نام { $asked } نہیں، { $found } ہے۔
# review: pending
assistant-role-seller = { -beopari }
# review: pending
assistant-role-buyer = { -gahak }
# review: pending
assistant-role-item = { -qism-maal }
# review: pending
assistant-role-partner = { -shirakat-dar }
# review: pending
assistant-role-garden = { -bagh }
# review: pending
assistant-role-trip = { -market-safar }
# review: pending
assistant-role-any = کوئی فہرست
# review: pending
assistant-found-as-ask = { $found ->
    [seller] { $name } کی { -bikri } دکھائیں
    [buyer] { $name } کی { -khareedari } دکھائیں
    [item] { $name } کی { -bikri } دکھائیں
    [partner] { $name } کا { -hissa } دکھائیں
    [garden] { $name } کا { -khata } دکھائیں
    [trip] { $name } کا { -khata } دکھائیں
   *[other] { $name } دکھائیں
}
# review: pending
assistant-option-balance-label = بقایا
# { -lot } کب آیا اور اس میں کتنے { -nag } تھے، "کون سا؟" کی { -lot } والی بٹن پر (PRD FR-12.45، plan 71 L9)۔
# review: pending
assistant-option-lot-day = آنے کی تاریخ <date>{ $date }</date>
# review: pending
assistant-option-lot-qty = <num>{ $qty }</num> { -nag } آئے
# review: pending
assistant-need-dates = مدت واضح نہیں۔ شروع اور آخری تاریخ لکھ کر دوبارہ پوچھیں، مثلاً 01-10-2026 سے 15-10-2026 تک۔
# review: pending
assistant-need-party = کس پارٹی کا؟ اس کا نام یا کوڈ لکھیں۔
# review: pending
assistant-outside-books = یہ سوال کھاتوں یا ایپ سے باہر ہے، براہ کرم ایپ سے متعلق پوچھیں
# review: pending
assistant-outside-books-nearest = سب سے قریب کی رپورٹ:
# review: pending
assistant-outside-weather = یہ ایپ موسم کا حال نہیں رکھتی۔ یہ صرف آپ کی دکان کے کھاتے رکھتی ہے۔
# review: pending
assistant-outside-tax = یہ ایپ جی ایس ٹی یا کوئی ٹیکس نہیں نکالتی۔ یہ آپ کی { -bikri }، { -commission } اور { -kharcha } رکھتی ہے۔
# review: pending
assistant-outside-bank = یہ ایپ بینک کا بیلنس نہیں رکھتی۔ آپ کی ساری رقم ایک ہی کھاتے { -rokar } میں ہے۔
# review: pending
assistant-outside-market-rate = یہ ایپ کسی دوسری منڈی کا آج کا ریٹ نہیں جانتی۔ یہ آپ کی اپنی { -bikri } کے ریٹ رکھتی ہے۔
# review: pending
assistant-outside-prices = یہ ایپ آپ کی دکان سے باہر کی قیمتیں نہیں رکھتی، جیسے ڈالر، سونا یا پیٹرول۔
# review: pending
assistant-outside-other = یہ ایپ یہ چیز نہیں رکھتی۔ یہ آپ کی دکان کے کھاتے رکھتی ہے: { -bikri }، پارٹیاں، { -rokar }، { -kharcha } اور { -shirakat-dar }۔
# review: pending
assistant-outside-future = وہ مہینہ ابھی نہیں آیا، اس لیے کھاتوں میں اس کا کچھ درج نہیں۔ اندازہ زیادہ سے زیادہ 12 مہینے آگے تک کا بتایا جا سکتا ہے۔
# The fixed answer to "tum kon ho" / "who are you" (plan 111 I4): said by the app, with no model call.
# review: pending
assistant-identity-answer = میں عدنان اسسٹنٹ ہوں۔ میں اس دکان کے تمام کھاتوں اور حسابات سے متعلق آپ کے ہر سوال کا جواب دے سکتا ہوں۔
# review: pending
assistant-change-refused = میں صرف بتا سکتا ہوں، کچھ لکھ نہیں سکتا
# review: pending
assistant-change-refused-help = نیچے کے بٹن سے اندراج کی اسکرین کھلتی ہے۔ رقم خالی رہتی ہے، آپ خود لکھتے ہیں۔
# review: pending
assistant-open-entry = اندراج کی اسکرین کھولیں
# review: pending
assistant-open-screen = اسکرین کھولیں
# review: pending
assistant-open-commission = { -commission } کا صفحہ کھولیں
# review: pending
assistant-open-screen-of = { $source }: اسکرین کھولیں
# review: pending
assistant-entry-neutral = رقم خالی رہتی ہے، آپ خود لکھتے ہیں
# review: pending
assistant-not-understood = سوال سمجھ نہیں آیا، دوسرے الفاظ میں پوچھیں
# review: pending
assistant-stopped-calls = میں کھاتے پورے نہیں پڑھ سکا۔ سوال چھوٹے حصوں میں پوچھیں، مثلاً ایک پارٹی یا ایک مہینہ۔
# review: pending
assistant-stopped-tokens = پڑھے ہوئے کھاتے ایک جواب کے لیے بہت بڑے تھے۔ سوال چھوٹے حصوں میں پوچھیں، مثلاً کم مدت۔
# review: pending
assistant-time-limit = جواب میں دیر ہو رہی ہے، یہ پڑھا ہوا ریکارڈ ہے۔
# review: pending
assistant-stopped-tables = جو ریکارڈ میں پڑھ سکا وہ نیچے ہیں۔

# The app cannot tell which of two readings was meant, so it asks before any figure (plan 107 2b).
# review: pending
assistant-confirm-commission = کیا آپ { -beopari } { $name } سے لیا گیا { $period } کا { -commission } پوچھ رہے ہیں؟ (نہیں دبائیں تو اس کے مال پر کل { -commission } بتایا جائے گا)

# review: pending
assistant-confirm-yes = ہاں

# review: pending
assistant-confirm-no = نہیں

# Before the line of what the app understood, above an answer (plan 107 2c).
# review: pending
assistant-understood = سمجھا:

# The order of a ranking, inside the line of what the app understood (plan 107 2c).
# review: pending
assistant-understood-rank = { $direction ->
    [lowest] سب سے کم
   *[top] سب سے زیادہ
}

## The how-to steps under an answer that shows how to print or find something (plan 54 S2). The
## backend sends the step ids and their values; the dates are shown as DD-MM-YYYY.

# review: pending
assistant-how-label = طریقہ
# review: pending
assistant-how-open-report = رپورٹ { $report } کھولیں
# review: pending
assistant-how-role = { $role ->
    [seller] { -beopari }
    [partner] { -shirakat-dar }
    [garden] { -bagh }
    [trip] { -market-safar }
    [khata] { -alag-khata }
    [staff] عملے کا فرد
    [city] شہر
    [adda] { -adda }
    [head] { -kharcha } مد
    [item] { -qism-maal }
   *[buyer] { -gahak }
}
# review: pending
assistant-how-set-party = { assistant-how-role } چنیں: { $party } ({ $code })
# review: pending
assistant-how-set-record = { assistant-how-role } چنیں: { $name }
# review: pending
assistant-how-find-row = { $name } کی سطر دیکھیں
# review: pending
assistant-how-open-analytics = { -tajziat } کھولیں: قسم { $view }
# review: pending
assistant-how-set-group = { $group ->
    [vegetable] { masters-item-group } چنیں: { masters-item-group-vegetable }
   *[fruit] { masters-item-group } چنیں: { masters-item-group-fruit }
}
# review: pending
assistant-how-set-guests = چنیں: صرف دکان کے { -mehman }
# review: pending
assistant-how-set-bikri = { -bikri } نمبر { $number } چنیں
# review: pending
assistant-how-assumed-day = کوئی دن نہیں بتایا گیا، اس لیے آج ({ $day }) لیا گیا ہے
# review: pending
assistant-how-set-day = تاریخ { $day } رکھیں
# review: pending
assistant-how-set-dates = تاریخیں { $from } سے { $to } تک رکھیں
# review: pending
assistant-how-press-print = پرنٹ کے لیے F9 دبائیں
# review: pending
assistant-checks-failed = میں جانچا ہوا جواب نہیں لکھ سکا، نیچے اصل ریکارڈ ہے
# review: pending
assistant-records-differ = ریکارڈ میں فرق ملا، رپورٹ کھول کر دیکھیں
# review: pending
assistant-limit-reached = آج کے <num>{ $limit }</num> سوال پورے ہو گئے، کل دوبارہ پوچھیں
# review: pending
assistant-limit-chips = فوری سوال اب بھی چلتے ہیں۔
# review: pending
assistant-offline = سوال کے لیے انٹرنیٹ چاہیے، نیچے والے فوری سوال چلتے ہیں
# review: pending
assistant-error = جواب نہیں آ سکا، دوبارہ کوشش کریں
# review: pending
assistant-error-retry = دوبارہ پوچھیں
# review: pending
assistant-quick-failed = فوری سوال کا جواب نہیں آ سکا، دوبارہ کوشش کریں

## Settings, the group "سوال پوچھیں" (FR-7.85).

# review: pending
assistant-settings-title = سوال پوچھیں
# review: pending
assistant-settings-help = اپنے حساب کے بارے میں سوال پوچھیں۔ سوال اور اس کے لیے درکار ریکارڈ OpenRouter کو جاتے ہیں۔ فون نمبر، پتے، نوٹ اور وجوہات کبھی نہیں جاتے۔
# review: pending
assistant-settings-enabled = سوال پوچھنا چالو
# review: pending
assistant-settings-enabled-needs-key = پہلے کلید محفوظ کریں، پھر اسے چالو کریں۔
# review: pending
assistant-settings-key = OpenRouter کی کلید
# review: pending
assistant-settings-key-paste = کلید یہاں چسپاں کریں
# review: pending
assistant-settings-key-save = کلید محفوظ کریں
# review: pending
assistant-settings-key-saved = کلید محفوظ ہے: <num>••••{ $last4 }</num>
# review: pending
assistant-settings-key-none = کلید ابھی محفوظ نہیں
# review: pending
assistant-settings-key-replace = تبدیل کریں
# review: pending
assistant-settings-key-remove = ہٹائیں
# review: pending
assistant-settings-key-password = اپنا پاس ورڈ لکھیں
# review: pending
assistant-settings-key-password-help = کلید لگانے، بدلنے یا ہٹانے کے لیے آپ کا پاس ورڈ چاہیے۔
# review: pending
assistant-settings-key-confirm-replace = تبدیل کریں
# review: pending
assistant-settings-key-confirm-remove = ہٹائیں
# review: pending
assistant-settings-key-cancel = رہنے دیں
# review: pending
assistant-settings-model = ماڈل
# review: pending
assistant-settings-model-help = نیا ماڈل لگانے سے پہلے اس کی جانچ ضروری ہے، اور اس کا ڈیٹا نہ رکھنے والا Azure اینڈ پوائنٹ ہونا چاہیے۔
# review: pending
assistant-settings-model-save = ماڈل محفوظ کریں
# review: pending
assistant-settings-test = کنکشن جانچیں
# review: pending
assistant-settings-test-help = ایک طے شدہ سوال بھیج کر دیکھتا ہے۔ یہ بھی سوالوں کی گنتی میں آتا ہے۔
# review: pending
assistant-settings-test-needs-key = کنکشن جانچنے کے لیے پہلے کلید محفوظ کریں۔
# review: pending
assistant-settings-test-working = جانچ ہو رہی ہے…
# review: pending
assistant-settings-test-ok = کنکشن ٹھیک ہے: <num>{ $ms }</num> ملی سیکنڈ
# review: pending
assistant-settings-test-failed = کنکشن نہیں بن سکا: { $error }
# review: pending
assistant-settings-count = آج کی گنتی: <num>{ $used }</num> / <num>{ $limit }</num>
# review: pending
assistant-settings-limit-fixed = روزانہ حد طے شدہ ہے، ترتیب نہیں۔
# review: pending
assistant-settings-entry-limit = ایک اندراج کی زیادہ سے زیادہ رقم
# review: pending
assistant-settings-entry-limit-help = اسسٹنٹ سے اس سے بڑی رقم کا اندراج نہیں ہوتا؛ وہ مکمل فارم سے کریں۔
# review: pending
assistant-settings-entry-limit-save = رقم کی حد محفوظ کریں
# review: pending
assistant-settings-failed = سوال پوچھنے کی ترتیبات نہیں پڑھی جا سکیں
# review: pending
assistant-settings-save-failed = یہ تبدیلی محفوظ نہیں ہو سکی

## The question log in Settings (FR-7.84).

# review: pending
assistant-log-title = سوالات کا ریکارڈ
# review: pending
assistant-log-help = ہر سوال یہاں درج ہے۔ کسی سوال پر دبائیں تو وہ آج کے کھاتوں پر دوبارہ چلتا ہے۔ ریکارڈ بدلا یا صاف نہیں کیا جا سکتا۔
# review: pending
assistant-log-empty = ابھی کوئی سوال نہیں پوچھا گیا
# review: pending
assistant-log-empty-help = جب آپ سوال پوچھیں گے تو وہ یہاں نظر آئے گا۔
# review: pending
assistant-log-failed = سوالات کا ریکارڈ نہیں کھل سکا
# review: pending
assistant-log-col-time = وقت
# review: pending
assistant-log-col-question = سوال
# review: pending
assistant-log-col-kind = قسم
# review: pending
assistant-log-col-outcome = نتیجہ
# review: pending
assistant-log-col-tools = استعمال ہونے والے اوزار
# review: pending
assistant-log-col-counted = گنتی میں
# review: pending
assistant-log-kind-model = ماڈل کا سوال
# review: pending
assistant-log-kind-quick = فوری سوال
# review: pending
assistant-log-kind-pick = انتخاب کے بعد
# review: pending
assistant-log-kind-rerun = دوبارہ دیکھا
# review: pending
assistant-log-kind-test = کنکشن کی جانچ
# review: pending
assistant-log-counted-yes = گنا گیا
# review: pending
assistant-log-counted-no = نہیں گنا گیا
# review: pending
assistant-log-open = دوبارہ دیکھیں
# review: pending
assistant-log-open-row = دوبارہ دیکھیں: { $question }
# review: pending
assistant-log-no-tools = کوئی اوزار نہیں
# review: pending
assistant-log-col-took = کتنی دیر
# review: pending
assistant-log-took = <num>{ $total }</num> { $total_unit } (ماڈل <num>{ $model }</num> { $model_unit }، اوزار <num>{ $tools }</num> { $tools_unit })
# review: pending
assistant-log-took-total = <num>{ $total }</num> { $total_unit }
# review: pending
assistant-log-took-none = درج نہیں
# review: pending
assistant-unit-s = سیکنڈ
# review: pending
assistant-unit-ms = ملی سیکنڈ

## The outcome of a question, in the log (FR-7.84).

# review: pending
assistant-outcome-answered = جواب دیا گیا
# review: pending
assistant-outcome-estimate = اندازہ دیا گیا
# review: pending
assistant-outcome-advice = مشورہ دیا گیا
# review: pending
assistant-outcome-which-one = کون سا؟ پوچھا گیا
# review: pending
assistant-outcome-need-dates = تاریخیں مانگی گئیں
# review: pending
assistant-outcome-need-party = پارٹی مانگی گئی
# review: pending
assistant-outcome-not-found = نام نہیں ملا
# review: pending
assistant-outcome-outside-books = کھاتوں سے باہر
# review: pending
assistant-outcome-change-refused = تبدیلی سے انکار
# review: pending
assistant-outcome-not-understood = سمجھ نہیں آیا
# review: pending
assistant-outcome-checks-failed = جانچ پوری نہیں ہوئی
# review: pending
assistant-outcome-records-differ = ریکارڈ میں فرق
# review: pending
assistant-outcome-locked = کوڈ کے پیچھے
# review: pending
assistant-outcome-limit-reached = حد پوری
# review: pending
assistant-outcome-offline = انٹرنیٹ نہیں
# review: pending
assistant-outcome-error = خرابی
# review: pending
assistant-outcome-time-limit = وقت ختم، پڑھا ہوا ریکارڈ دکھایا گیا

# The log's outcome type has it, though the backend records a confirm as "which one?" today.
# review: pending
assistant-outcome-confirm = تصدیق پوچھی

# PRD FR-7.84، FR-7.94: سوال سے اندراج کارڈ کھلا۔ ریکارڈ میں کوئی رقم نہیں رکھی جاتی۔
# review: pending
assistant-outcome-draft = اندراج کارڈ تیار کیا

## Sources, buttons and the estimate band (FR-7.74, FR-7.86).

# review: pending
assistant-source-party-card = پارٹی کارڈ
# review: pending
assistant-source-commission = { -commission }
# review: pending
assistant-source-analytics = { -tajziat } { $title }
# review: pending
assistant-sources-separator = ، 
# review: pending
assistant-open-dashboard = ڈیش بورڈ کھولیں
# review: pending
assistant-open-entry-party = { $name } کے لیے اندراج کی اسکرین کھولیں
# review: pending
assistant-estimate-per-month = ہر مہینے
# review: pending
assistant-estimate-step = ہر مہینے تبدیلی
# review: pending
assistant-estimate-total = کل
# review: pending
assistant-estimate-target = ہدف
# review: pending
assistant-estimate-target-reached = ہدف { $month } میں پورا ہو گا
# review: pending
assistant-estimate-target-not = ہدف ان مہینوں میں پورا نہیں ہوتا

## The working under ⓘ (FR-7.43, FR-7.75). The titles are the ones the backend names.

# review: pending
assistant-working-average-of = اوسط:
# review: pending
assistant-working-sum = رقموں کا میزان
# review: pending
assistant-working-difference = رقموں کا فرق
# review: pending
assistant-working-average = رقموں کا اوسط
# review: pending
assistant-working-percent-of = فیصد
# review: pending
assistant-working-change-percent = تبدیلی کا فیصد
# review: pending
assistant-working-percent-more = رقم اور فیصد زیادہ: رقم × (100% + فیصد)
# review: pending
assistant-working-percent-less = رقم اور فیصد کم: رقم × (100% − فیصد)
# review: pending
assistant-working-same-pace = اسی رفتار سے: پچھلے مہینوں کا اوسط، مہینوں سے ضرب
# review: pending
assistant-working-year-parts = آخری سطر: اب تک کے کھاتوں کے مہینے + باقی مہینوں کا اندازہ
# review: pending
assistant-working-what-if-pace = اسی رفتار، تبدیلی کے ساتھ
# review: pending
assistant-working-same-growth = اسی اضافے سے: ہر مہینے کی اوسط تبدیلی، ہر مہینے میں جمع
# review: pending
assistant-working-balance-pace = اسی رفتار سے: اب کا { -baqaya } + ایک مہینے کی اوسط تبدیلی، آگے کے مہینوں سے ضرب
# review: pending
assistant-working-balance-pace-cash = اسی رفتار سے: اب کی موجود { -rokar } + ایک مہینے کی اوسط تبدیلی، آگے کے مہینوں سے ضرب
# review: pending
assistant-working-balance-pace-dues = اسی رفتار سے: اب گاہکوں کے ذمے + ایک مہینے کی اوسط تبدیلی، آگے کے مہینوں سے ضرب
# review: pending
assistant-working-same-season = پچھلے سال جیسا: پچھلے سال کے وہی مہینے

## What an estimate is about, what a figure is, and where its two places are (FR-7.75, FR-7.76).

# review: pending
assistant-measure-sales = { -kham-bikri }
# review: pending
assistant-measure-commission-seller = بیوپاری کا { -commission }
# review: pending
assistant-measure-commission-buyer = گاہک کا { -commission }
# review: pending
assistant-measure-commission-laga = { -laga }
# review: pending
assistant-measure-commission-all = کل { -commission } ({ -laga } سمیت)
# review: pending
assistant-measure-expenses = { -dukan-kharcha }
# review: pending
assistant-measure-profit = منافع
# review: pending
assistant-measure-receipts = { -wasooli }
# review: pending
assistant-measure-garden-sales = { -bagh } کی فروخت
# review: pending
assistant-measure-trip-sales = { -safar } کی فروخت
# review: pending
assistant-measure-balance-change = ہر مہینے { -baqaya } میں تبدیلی
# review: pending
assistant-measure-party-balance = پارٹی کا { -baqaya }
# review: pending
assistant-measure-cash-balance = موجود { -rokar }
# review: pending
assistant-measure-buyers-dues = گاہکوں کے ذمے
# review: pending
assistant-measure-partner-profit = { -shirakat-dar } کا منافع
# review: pending
assistant-figure-party-balance = پارٹی کا بقایا
# review: pending
assistant-figure-buyers-dues = گاہکوں کے ذمے
# review: pending
assistant-figure-sellers-dues = بیوپاریوں کے ذمے
# review: pending
assistant-figure-dead-amount = { -doobi-raqam }
# review: pending
assistant-figure-total-dues = { -kul-agrahi }
# review: pending
assistant-figure-cash = موجود { -rokar }
# review: pending
assistant-figure-day-sales = دن کی { -bikri }
# review: pending
assistant-figure-day-commission = دن کا { -commission }
# review: pending
assistant-figure-partner-total = شراکت دار کی { -kul-raqam }
# A partner's capital, read from his capital history (plan 59 D331). It is not his { -kul-raqam }.
# review: pending
assistant-figure-partner-capital = شراکت دار کا { -sarmaya }
# review: pending
assistant-place-party-card = پارٹی کارڈ
# review: pending
assistant-place-r13-closing = R13 کا آخری بقایا
# review: pending
assistant-place-tile-buyers-dues = ڈیش بورڈ: گاہکوں کے ذمے
# review: pending
assistant-place-r20-total = R20 کا میزان
# review: pending
assistant-place-tile-sellers-dues = ڈیش بورڈ: بیوپاریوں کے ذمے
# review: pending
assistant-place-r24-total = R24 کا میزان
# review: pending
assistant-place-tile-dead-amount = ڈیش بورڈ: { -doobi-raqam }
# review: pending
assistant-place-r38-total = R38 کا میزان
# review: pending
assistant-place-tile-total-dues = ڈیش بورڈ: { -kul-agrahi }
# review: pending
assistant-place-tile-cash = ڈیش بورڈ: موجود { -rokar }
# review: pending
assistant-place-r12-closing = R12 کا آخری بقایا
# review: pending
assistant-place-tile-day = ڈیش بورڈ: آج کی رقم
# review: pending
assistant-place-r34 = R34 دن کا خلاصہ
# review: pending
assistant-place-view-a-total = { -tajziat } A کا میزان
# review: pending
assistant-place-partner-overview = شراکت داروں کا خلاصہ
# The balance at the end of one partner's capital history (PRD 17.4), as the capital screen shows it.
# review: pending
assistant-place-capital-history = { -sarmaya } کے تاریخچے کا آخری بقایا
# review: pending
assistant-place-r31-closing = R31 کا آخری میزان

## Why a model call failed (D6 Section 2, FailureKind). One reviewed message for each.

# review: pending
assistant-failure-offline = انٹرنیٹ نہیں ملا۔
# review: pending
assistant-failure-dropped = رابطہ ٹوٹ گیا۔ براہ کرم دوبارہ پوچھیں۔
# review: pending
assistant-failure-timeout = جواب میں بہت دیر ہو گئی۔ دوبارہ پوچھیں۔
# review: pending
assistant-failure-bad-key = OpenRouter نے کلید قبول نہیں کی۔ ترتیبات میں کلید دیکھیں۔
# review: pending
assistant-failure-no-credit = OpenRouter کھاتے میں رقم ختم ہے۔
# review: pending
assistant-failure-no-endpoint = ڈیٹا نہ رکھنے والے کسی Azure سرور نے یہ درخواست قبول نہیں کی۔ دیکھیں کہ اس ماڈل کے OpenRouter پر Azure سرور موجود ہیں، اور یہ کہ ایپ کوئی ایسی سیٹنگ نہیں بھیج رہی جو Azure قبول نہیں کرتا۔ ماڈل ترتیبات میں ہے۔
# review: pending
assistant-failure-busy = OpenRouter ابھی مصروف ہے۔ تھوڑی دیر بعد کوشش کریں۔
# review: pending
assistant-failure-server = OpenRouter کی طرف سے خرابی آئی۔
# review: pending
assistant-failure-bad-reply = ماڈل کا جواب پڑھا نہیں جا سکا۔
# review: pending
assistant-failure-other = نامعلوم خرابی۔

# Instant answers, no model call (PRD FR-7.90, plan 55 Section 10). Same messages as the English file.
# review: pending
assistant-instant-period = { $shape ->
    [day] { $day }
    [range] { $from } سے { $to } تک
    [all] اب تک
   *[today] آج
}
# review: pending
assistant-instant-sale = { $role ->
    [item] { $name } کی { $period } کی { -bikri }: { $figure }
    [seller] { -beopari } { $name } کی { $period } کی { -bikri }: { $figure }
    [buyer] { $name } کی { $period } کی خریداری: { $figure }
   *[shop] { $period } کی { -bikri }: { $figure }
}
# review: pending
assistant-instant-sale-count = { $role ->
    [seller] { -beopari } { $name } کی { $period } کی { -bikri } کی تعداد: { $figure }
   *[shop] { $period } کی { -bikri } کی تعداد: { $figure }
}
# review: pending
assistant-instant-commission = { $role ->
    [item] { $name } پر { $period } کا { -commission } ({ -laga } سمیت): { $figure }
    [seller-own] { -beopari } { $name } سے لیا گیا { $period } کا { -commission }: { $figure }
    [seller] { -beopari } { $name } کے مال پر { $period } کا کل { -commission } (دونوں طرف اور { -laga }، اوپر والی لائن سمیت): { $figure }
    [seller-goods] { -beopari } { $name } کے مال پر { $period } کا کل { -commission } (دونوں طرف اور { -laga }): { $figure }
    [buyer] { $name } سے لیا گیا { $period } کا { -commission }: { $figure }
    [buyer-total] { $name } سے لیا گیا { $period } کا { -commission } اور { -laga } ملا کر کل: { $figure }
   *[shop] { $period } کا { -commission } ({ -laga } سمیت): { $figure }
}
# review: pending
assistant-instant-laga = { $role ->
    [item] { $name } پر { $period } کا { -laga }: { $figure }
    [buyer] { $name } سے لیا گیا { $period } کا { -laga }: { $figure }
   *[shop] { $period } کا { -laga }: { $figure }
}
# review: pending
assistant-instant-commission-buyer-item = { $name } سے { $item } پر لیا گیا { $period } کا { -commission }: { $figure }
# review: pending
assistant-instant-commission-seller-item-own = { -beopari } { $name } سے { $item } پر لیا گیا { $period } کا { -commission }: { $figure }
# review: pending
assistant-instant-commission-seller-item = { -beopari } { $name } کے { $item } پر { $period } کا کل { -commission } (دونوں طرف اور { -laga }، اوپر والی لائن سمیت): { $figure }
# review: pending
assistant-instant-laga-buyer-item = { $name } سے { $item } پر لیا گیا { $period } کا { -laga }: { $figure }
# review: pending
assistant-instant-last-rate-item = { $item } کا { $period } کا آخری ریٹ: { $figure }، مورخہ { $date }
# review: pending
assistant-instant-last-rate-buyer-item = { $name } کو { $item } کا { $period } کا آخری ریٹ: { $figure }، مورخہ { $date }
# review: pending
assistant-instant-party = { $kind ->
    [payable] { $name } کو { -adaigi } باقی: { $figure }
    [advance] { $name } کی { -peshgi } باقی: { $figure }
   *[balance] { $name } کا { -baqaya }: { $figure }
}
# review: pending
assistant-instant-shop = { $kind ->
    [buyers-dues] گاہکوں کے ذمے: { $figure }
    [total-dues] { -kul-agrahi }: { $figure }
    [payable] بیوپاریوں کو { -adaigi } باقی: { $figure }
    [advances] { -peshgi } باقی: { $figure }
    [dead] { -doobi-raqam }: { $figure }
    [lent] { -adhar-raqam } باقی: { $figure }
   *[cash] موجود { -rokar }: { $figure }
}
# review: pending
assistant-instant-stock = { $role ->
    [item] { $name } کا { -baqi-maal }: { $qty } { -nag } ({ -lot }: { $lots })
   *[shop] { -baqi-maal }: { $qty } { -nag } ({ -lot }: { $lots })
}
# review: pending
assistant-instant-partner-total = { $name } کی { -kul-raqam }: { $figure }
# review: pending
assistant-instant-partner-capital = { $name } کا { -sarmaya }: { $figure }

# Instant answers, plan 59 F3 batch 1. Same messages as the English file.
# review: pending
assistant-instant-qty = { $role ->
    [item] { $name } کی { $period } کی { -bikri } کے { -nag }: { $figure }
    [seller] { -beopari } { $name } کی { $period } کی { -bikri } کے { -nag }: { $figure }
    [buyer] { $name } کی { $period } کی خریداری کے { -nag }: { $figure }
    [seller-item] { -beopari } { $name } کی { $period } کی { -bikri }، { $item } کے { -nag }: { $figure }
    [buyer-item] { $name } کی { $period } کی خریداری، { $item } کے { -nag }: { $figure }
   *[shop] { $period } کی { -bikri } کے { -nag }: { $figure }
}
# review: pending
assistant-instant-rate-average = { $role ->
    [seller-item] { -beopari } { $name } کے { $item } کا { $period } کا اوسط ریٹ: { $figure }
   *[item] { $item } کا { $period } کا اوسط ریٹ: { $figure }
}
# review: pending
assistant-instant-expense = { $kind ->
    [head] { $name } پر { $period } کا { -dukan-kharcha }: { $figure }
   *[shop] { $period } کا { -dukan-kharcha }: { $figure }
}
# review: pending
assistant-instant-receipts = { $role ->
    [collector] { -agrahi } والے { $name } کی { $period } کی { -wasooli }: { $figure }
   *[shop] { $period } کی { -wasooli }: { $figure }
}
# review: pending
assistant-instant-cash-book = { $kind ->
    [in] { $period } کی { -rokar } میں آنے والی رقم: { $figure }
    [out] { $period } کی { -rokar } سے ادا کی گئی رقم: { $figure }
   *[closing] { -rokar } کا { $period } کا آخری بقایا: { $figure }
}
# review: pending
assistant-instant-sale-kind = { $kind ->
    [credit] { $period } کی { -udhari } { -bikri }: { $figure }
   *[cash] { $period } کی { -naqdi } { -bikri }: { $figure }
}
# The seller's { -safi-bikri } for the period: his gross sale less his deductions. It is not what the shop still owes him.
# review: pending
assistant-instant-sale-net = { -beopari } { $name } کی { $period } کی { -safi-bikri }: { $figure }
# review: pending
assistant-instant-sale-net-shop = { $period } کی { -safi-bikri }: { $figure }
# review: pending
assistant-instant-bills = { $role ->
    [buyer] { -gahak } { $name } کے { $period } کے بلوں کی کل رقم (مال، { -commission } اور { -laga } سمیت): { $figure }
   *[shop] تمام { -gahakon } کے { $period } کے بلوں کی کل رقم (مال، { -commission } اور { -laga } سمیت): { $figure }
}
# review: pending
assistant-instant-profit = { $period } کا دکان کا منافع (مشترکہ آمدن میں سے { -dukan-kharcha } نکال کر): { $figure }
# review: pending
assistant-instant-commission-sides = { $period } کا { -commission } ({ -laga } کے بغیر): { -beopariyon } سے لیا گیا { $seller }، { -gahakon } سے لیا گیا { $buyer }
# review: pending
assistant-instant-fruit = { $role ->
    [partner] { $name } کا { $period } کا { -phal }، قیمت: { $figure }
    [guests] دکان کے { -mehman } کے لیے { $period } کا { -phal }، قیمت: { $figure }
   *[shop] { $period } کا { -phal }، قیمت: { $figure }
}
# review: pending
assistant-instant-capital-flow = { $kind ->
    [out] { $period } کا { -sarmaya } واپسی: { $figure }
   *[in] { $period } کا { -sarmaya } جمع: { $figure }
}

# Instant answers, plan 59 F3 batch 2. Same messages as the English file.
# review: pending
assistant-instant-group = { $kind ->
    [commission] { $group ->
        [vegetable] { masters-item-group-vegetable }
       *[fruit] { masters-item-group-fruit }
    } پر { $period } کا { -commission } ({ -laga } سمیت): { $figure }
    [laga] { $group ->
        [vegetable] { masters-item-group-vegetable }
       *[fruit] { masters-item-group-fruit }
    } پر { $period } کا { -laga }: { $figure }
    [qty] { $group ->
        [vegetable] { masters-item-group-vegetable }
       *[fruit] { masters-item-group-fruit }
    } کی { $period } کی { -bikri } کے { -nag }: { $figure }
   *[sale] { $group ->
        [vegetable] { masters-item-group-vegetable }
       *[fruit] { masters-item-group-fruit }
    } کی { $period } کی { -bikri }: { $figure }
}
# review: pending
assistant-instant-party-asof = { $name } کا { $date } تک کا { -baqaya }: { $figure }

# Instant answers, plan 59 F3 batch 3. Same message as the English file.
# review: pending
assistant-instant-seller-advance = { $kind ->
    [payable] { -beopari } { $name }: اب { -adaigi } باقی { $payable }، { -peshgi } باقی { $advance }، { -khata } کا { -baqaya } { $balance } (اس میں { -peshgi } شامل ہے)
   *[none] { -beopari } { $name }: { -peshgi } باقی { $advance }، { -khata } کا { -baqaya } { $balance } (اس میں { -peshgi } شامل ہے)، اب { -adaigi } کے لیے کچھ باقی نہیں
}

# Instant answers, plan 59 F3b. Same messages as the English file.
# review: pending
assistant-instant-last-rate-item-no-sale = { $item } کی { $period } کی کوئی { -bikri } نہیں ہوئی۔ اس سے پہلے آخری ریٹ { $figure } تھا، مورخہ { $date }۔
# review: pending
assistant-instant-last-rate-buyer-item-no-sale = { $name } کو { $item } کی { $period } کی کوئی { -bikri } نہیں ہوئی۔ اس سے پہلے آخری ریٹ { $figure } تھا، مورخہ { $date }۔

# Instant answers, plan 59 F3b. Same messages as the English file.
# review: pending
assistant-instant-trial-total = { $kind ->
    [debit] { -trial-balance }، { -banaam } کا { -meezan }: { $figure }
   *[credit] { -trial-balance }، { -jama } کا { -meezan }: { $figure }
}
# review: pending
assistant-instant-city-dues = { $name } کے گاہکوں کے ذمے: { $figure }

# The last button of a list of lots: every lot of that seller and item (key `l*`).
# review: pending
assistant-option-all-lots = سب { -lot }

## اندراج کارڈ: اسسٹنٹ اندراج تیار کرتا ہے اور مالک ایک دبانے سے محفوظ کرتا ہے (plan 113, PRD FR-7.94 to FR-7.102).

# review: pending
assistant-draft-label = اندراج کارڈ
# review: pending
assistant-draft-heading = نیا اندراج: { $kind }
# review: pending
assistant-draft-title-other = نیا اندراج
# review: pending
assistant-draft-unsupported = یہ اندراج ابھی یہاں تیار نہیں ہو سکتا۔ اسے اس کی اسکرین پر درج کریں۔
# review: pending
assistant-draft-save = محفوظ کریں
# review: pending
assistant-draft-save-anyway = ہاں، پھر بھی محفوظ کریں
# review: pending
assistant-draft-back = واپس جائیں
# review: pending
assistant-draft-leave = رہنے دیں
# review: pending
assistant-draft-close = بند کریں
# review: pending
assistant-draft-another = ایک اور
# review: pending
assistant-draft-leave-ask = کیا یہ اندراج چھوڑ دیں؟ کچھ محفوظ نہیں ہوا۔
# review: pending
assistant-draft-leave-yes = چھوڑیں
# review: pending
assistant-draft-leave-no = رکیں
# review: pending
assistant-draft-waiting = پہلا اندراج ابھی محفوظ نہیں ہوا۔ اسے چھوڑ دیں؟
# review: pending
assistant-draft-waiting-yes = چھوڑیں
# review: pending
assistant-draft-waiting-no = واپس
# review: pending
# The line after a save (plan 113 S9). One whole sentence for each kind, so "محفوظ ہو گیا" or "محفوظ ہو گئی" agrees
# with the noun (NFR-URD-6). A list record shows its code (a narration and a commission rule have none). A purchase and
# an arrival show their number as their screens write it (خ-5, مآ-3).
assistant-draft-saved = { $action ->
    [account] { accounts-new-title } <num>{ $code }</num> محفوظ ہو گیا۔
    [money_lent_person] { cashbook-add-person-title } <num>{ $code }</num> محفوظ ہو گیا۔
    [khata] { cashbook-add-khata-title } <num>{ $code }</num> محفوظ ہو گیا۔
    [item] { masters-item-new } <num>{ $code }</num> محفوظ ہو گئی۔
    [packing] { masters-packing-new } <num>{ $code }</num> محفوظ ہو گئی۔
    [city] { masters-city-new } <num>{ $code }</num> محفوظ ہو گیا۔
    [store] { masters-store-new } <num>{ $code }</num> محفوظ ہو گیا۔
    [expense_head] { masters-expense-head-new } <num>{ $code }</num> محفوظ ہو گئی۔
    [adda] { masters-adda-new } <num>{ $code }</num> محفوظ ہو گیا۔
    [marka] { masters-marka-new } <num>{ $code }</num> محفوظ ہو گیا۔
    [narration] { masters-narration-new } محفوظ ہو گئی۔
    [staff] { masters-staff-new } <num>{ $code }</num> محفوظ ہو گیا۔
    [commission_rule] { -commission } اصول محفوظ ہو گیا۔
    [agent_shop] { agent-shop-add-title } <num>{ $code }</num> محفوظ ہو گئی۔
    [receipt] { -wasooli } <num>{ $number }</num> محفوظ ہو گئی۔
    [payment] { -adaigi } <num>{ $number }</num> محفوظ ہو گئی۔
    [advance] { -peshgi-khata } <num>{ $number }</num> محفوظ ہو گیا۔
    [shop_expense] { -dukan-kharcha } <num>{ $number }</num> محفوظ ہو گیا۔
    [personal_expense] { -zati-kharcha } <num>{ $number }</num> محفوظ ہو گیا۔
    [personal_return] { -zati-kharcha } { -wapsi } <num>{ $number }</num> محفوظ ہو گئی۔
    [payable_khata_payment] { assistant-draft-title-payable-khata } <num>{ $number }</num> محفوظ ہو گئی۔
    [money_lent] { -adhar-raqam } <num>{ $number }</num> محفوظ ہو گئی۔
    [money_lent_return] { -adhar-raqam } { -wapsi } <num>{ $number }</num> محفوظ ہو گئی۔
    [khata_out] { -alag-khata }: { cashbook-type-khata-out } <num>{ $number }</num> محفوظ ہو گئی۔
    [khata_in] { -alag-khata }: { cashbook-type-khata-in } <num>{ $number }</num> محفوظ ہو گئی۔
    [general] { assistant-draft-title-general } <num>{ $number }</num> محفوظ ہو گیا۔
    [fruit] { -phal } <num>{ $number }</num> محفوظ ہو گیا۔
    [capital_in] { cashbook-type-capital-in } <num>{ $number }</num> محفوظ ہو گیا۔
    [capital_out] { cashbook-type-capital-out } <num>{ $number }</num> محفوظ ہو گئی۔
    [garden_new] { -bagh } <num>{ $number }</num> محفوظ ہو گیا۔
    [garden_installment] { -qist } <num>{ $number }</num> محفوظ ہو گئی۔
    [garden_cost] { gardens-type-cost } <num>{ $number }</num> محفوظ ہو گیا۔
    [garden_other_sale] { gardens-type-other-sale } <num>{ $number }</num> محفوظ ہو گئی۔
    [garden_arrival] { -maal-aaya } { gardens-arrival-number } محفوظ ہو گیا۔
    [garden_close] { -bagh } <num>{ $number }</num> بند ہو گیا۔
    [trip_new] { -market-safar } <num>{ $number }</num> محفوظ ہو گیا۔
    [trip_purchase] { -khareedari } { purchases-number } محفوظ ہو گئی۔
    [trip_cost] { trips-type-cost } <num>{ $number }</num> محفوظ ہو گیا۔
    [trip_other_sale] { trips-type-other-sale } <num>{ $number }</num> محفوظ ہو گئی۔
    [trip_write_off] { -khareedari } { purchases-number } سے ضائع مال محفوظ ہو گیا۔
   *[other] اندراج محفوظ ہو گیا۔
}
# review: pending
assistant-draft-saved-balance = نیا بقایا
# review: pending
assistant-draft-saved-cash = موجود روکڑ
# review: pending
assistant-draft-expired = یہ اندراج 30 منٹ بعد ختم ہو گیا۔ نیا شروع کرنے کے لیے دوبارہ کہیں۔
# review: pending
assistant-draft-left = اندراج چھوڑ دیا گیا۔ کچھ محفوظ نہیں ہوا۔
# review: pending
assistant-nothing-written = آپ کے مطابق یہ کام ابھی نہیں ہوا، اس لیے کچھ درج نہیں کیا گیا۔ جب ہو جائے تو دوبارہ لکھیں۔
# review: pending
assistant-one-at-a-time = یہ صاف نہیں کہ کون سی رقم دی گئی اور کون سی باقی ہے، اس لیے کچھ درج نہیں کیا گیا۔ ایک وقت میں ایک اندراج لکھیں۔
# review: pending
assistant-draft-ask-party = کس پارٹی کا؟
# review: pending
assistant-draft-ask-amount = کتنی رقم؟
# review: pending
assistant-draft-ask-kind = کون سی قسم ہے؟
# review: pending
assistant-draft-ask-partner = کون سا { -shirakat-dar }؟
# review: pending
assistant-draft-ask-head = کون سا { -kharcha }؟
# review: pending
assistant-draft-answer-label = آپ کا جواب
# review: pending
assistant-draft-choice-kind-shop = { -dukan-kharcha }
# review: pending
assistant-draft-choice-kind-partner = { -zati-kharcha }
# review: pending
assistant-draft-choice-kind-partner-return = { -zati-kharcha } { -wapsi }
# review: pending
assistant-draft-choice-kind-payable-khata = ادائیگی (کرایہ یا مزدوری کھاتے کی)
# review: pending
assistant-draft-choice-kind-buyer = { -gahak }
# review: pending
assistant-draft-choice-kind-seller = { -beopari }
# review: pending
assistant-draft-choice-kind-money-lent-person = { -adhar-raqam } والا
# review: pending
assistant-draft-choice-kind-khata = { -alag-khata }

# PRD FR-7.94، plan 113 Section 7.5: چپس کی دوسری قطار۔ ہر چپ خالی اندراج کارڈ کھولتی ہے، ماڈل اور گنتی کے بغیر۔
# review: pending
assistant-write-chips-label = اندراج لکھیں
# review: pending
assistant-write-chip-account = { accounts-new-title }
# review: pending
assistant-write-chip-receipt = { -wasooli }
# review: pending
assistant-write-chip-payment = { -adaigi }
# review: pending
assistant-write-chip-advance = { -peshgi }
# review: pending
assistant-write-chip-shop-expense = { -kharcha }
# review: pending
assistant-write-chip-capital = { -sarmaya }
# PRD FR-7.98 (X1): ایسا نام جو کسی کھاتے میں نہیں۔ بٹن نئے کھاتے کا کارڈ کھولتا ہے۔
# review: pending
assistant-not-found-new-account = نیا کھاتہ بنائیں

# PRD FR-7.94 (X1): جس وصولی نے نئے کھاتے کا انتظار کیا وہ واپس آنے سے پہلے چیٹ میں یہ بتایا جاتا ہے۔
# review: pending
assistant-account-made = شامل ہو گیا:

# PRD FR-7.98، plan 113 Section 8.2: بعد کے مرحلوں کے خانوں کے لیے کارڈ کیا پوچھتا ہے۔
# review: pending
assistant-draft-ask-khata = کون سا { -alag-khata }؟
# review: pending
assistant-draft-ask-person = کون سا شخص؟
# review: pending
assistant-draft-ask-agent = کون سی دکان؟
# review: pending
assistant-draft-ask-lot = کون سی { -lot }؟
# review: pending
assistant-draft-ask-item = کون سی { -qism-maal }؟
# review: pending
assistant-draft-ask-packing = کون سی پیکنگ؟
# review: pending
assistant-draft-ask-name = نام کیا ہے؟
# review: pending
assistant-draft-ask-person-type = کس قسم کا شخص ہے؟
# review: pending
assistant-draft-ask-link = کس سے جڑا ہے؟
# review: pending
assistant-draft-ask-item-group = پھل یا سبزی؟
# review: pending
assistant-draft-ask-sold-by = کس حساب سے بکتا ہے؟
# review: pending
assistant-draft-ask-job = اس کا کام کیا ہے؟
# review: pending
assistant-draft-ask-mode = کیسے واپس ہوا؟
# review: pending
assistant-draft-ask-for = کس کے لیے؟
# review: pending
assistant-draft-ask-source = کہاں سے؟
# review: pending
assistant-draft-ask-side = کون سی جانب؟
# review: pending
assistant-draft-ask-charge = کون سا چارج؟
# review: pending
assistant-draft-ask-method = کون سا طریقہ؟
# review: pending
assistant-draft-ask-value = کتنی شرح؟
# review: pending
assistant-draft-ask-from-date = کس تاریخ سے؟
# review: pending
assistant-draft-ask-reason = وجہ کیا ہے؟
# review: pending
assistant-draft-ask-opening-side = ابتدائی بقایا ہے؟
# review: pending
assistant-draft-ask-qty = کتنے نگ؟
# review: pending
assistant-draft-ask-rate = ریٹ کیا ہے؟
# review: pending
assistant-draft-choice-line-side-dr = { -banaam }
# review: pending
assistant-draft-choice-line-side-cr = { -jama }

# PRD FR-7.94، plan 113 Section 8: جو نام کسی فہرست میں نہیں اسے کارڈ سے بنایا جا سکتا ہے۔
# review: pending
assistant-not-found-new-person = نیا شخص بنائیں
# review: pending
assistant-not-found-new-khata = نیا { -alag-khata } بنائیں
# review: pending
assistant-not-found-new-agent-shop = نئی { -arhti-dukan } بنائیں

# review: pending
assistant-write-chip-money-lent = { -adhar-raqam }

# review: pending
assistant-write-chip-khata = { -alag-khata }

# review: pending
assistant-write-chip-general = { -general }

# review: pending
assistant-write-chip-fruit = { -phal }

# review: pending
assistant-write-chip-more = مزید

## The one short line under a locked Save: what is still missing (plan 114 Section 20).
# review: pending
assistant-draft-locked-amount = پہلے رقم لکھیں۔
# review: pending
assistant-draft-locked-name = پہلے نام لکھیں۔
# review: pending
assistant-draft-locked-question = پہلے سوال کا جواب دیں۔
# review: pending
assistant-draft-locked-yes = پہلے ”ہاں، پھر بھی“ دبائیں۔
# review: pending
assistant-draft-locked-proof = تبدیلی کی وجہ اور اپنا { -dastakhat } لکھیں۔
# review: pending
assistant-draft-locked-proof-code = { -shirakat-dar } کوڈ، وجہ اور اپنا { -dastakhat } لکھیں۔
# review: pending
assistant-draft-locked-general = وجہ اور اپنا { -dastakhat } لکھیں۔
# review: pending
assistant-draft-locked-unchanged = ابھی کچھ نہیں بدلا۔
# review: pending
assistant-draft-locked-form = باقی خانے ”مکمل فارم“ میں بھریں۔
# review: pending
assistant-draft-locked-fix = پہلے اوپر لکھی بات درست کریں۔
# review: pending
assistant-draft-locked-rows-question = پہلے سطروں کے سوالوں کا جواب دیں۔
# review: pending
assistant-draft-locked-rows-check = پہلے سطروں میں لکھی بات دیکھیں۔

## Who owes whom on a new account with an opening balance (PRD FR-7.98, v1.79).
# review: pending
assistant-draft-owes-shop = { $name } نے { $amount } دینے ہیں
# review: pending
assistant-draft-owes-them = آپ نے { $name } کے { $amount } دینے ہیں
# review: pending
assistant-draft-owes-to-jama = { -jama } میں لکھیں
# review: pending
assistant-draft-owes-to-banam = { -banaam } میں لکھیں
