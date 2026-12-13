### The short question a waiting entry asks under its line (plan 114 Section 12 item 2, PRD FR-7.98).
### The backend chooses the id and gives the args; it never sends words. $typed: the Owner's own words for a name.
### Every Urdu line says what its English line says (NFR-URD-29). Business words come from glossary.ftl.

# A missing amount.
# review: pending
assistant-ask-amount = کتنی رقم؟

# Two or more numbers were said and one of them is the amount. The buttons are the numbers.
# review: pending
assistant-ask-which-amount = ان میں سے کون سی رقم ہے؟

# A missing party.
# review: pending
assistant-ask-party = کس پارٹی کا؟

# Two to five accounts or entries fit. The buttons are the choices.
# review: pending
assistant-ask-which = کون سا؟

# More than five accounts fit what he said: he types more of the name.
# review: pending
assistant-ask-narrow = “{ $typed }” سے بہت سے نام ملتے ہیں۔ نام کا کچھ اور حصہ لکھیں۔

# The name is in no account. The buttons are the close names, if there are any.
# review: pending
assistant-ask-not-found = “{ $typed }” نام کا کوئی کھاتہ نہیں۔ ملتا جلتا نام چنیں یا دوبارہ لکھیں۔

# The kind of entry is not clear (a receipt or a payment?).
# review: pending
assistant-ask-type = یہ کس قسم کا اندراج ہے؟

# A missing date.
# review: pending
assistant-ask-date = کون سی تاریخ؟

# A missing expense head.
# review: pending
assistant-ask-head = کون سا { -kharcha }؟
# $typed: the head he said, which is in no account. The close heads are the buttons.
# review: pending
assistant-ask-not-found-head = “{ $typed }”: یہ مد نہیں ملی۔ ایک چنیں۔

# The kind of a market trip's goods entry, as a button of "which type?".
# review: pending
assistant-draft-choice-type-trip-purchase = { -khareedari }
# review: pending
assistant-draft-choice-type-trip-sale = { -bikri }
# review: pending
assistant-draft-choice-type-trip-write-off = { -tijarati-nuqsan }

# The kind of a person or record, said after its name ("ہارون (0021، گاہک)").
# review: pending
assistant-option-role-buyer = { -gahak }
# review: pending
assistant-option-role-seller = { -beopari }
# review: pending
assistant-option-role-chukta = { -chukta-khata }
# review: pending
assistant-option-role-money_lent = { -adhar-raqam }
# review: pending
assistant-option-role-khata = { -alag-khata }
# review: pending
assistant-option-role-partner = { -shirakat-dar }
# $name, $code, $role: the name the app thinks he meant, with its code and its kind.
# review: pending
assistant-meant-who-both = { $name } ({ $code }، { $role })
# review: pending
assistant-meant-who-code = { $name } ({ $code })
# review: pending
assistant-meant-who-role = { $name } ({ $role })

# The app wants to check a reading of his words. $name: what it understood.
# review: pending
assistant-ask-meant = کیا آپ کی مراد { $name } ہے؟

# Any other missing box. The panel shows the words of the box itself; this line is for a box it does not know.
# review: pending
assistant-ask-box = اس کا جواب لکھیں۔

# Many accounts fit and he said which name. $typed: his words.
# review: pending
assistant-ask-which-named = { $typed } کون سا؟

# He said "make the expense 1200": a new expense, or the saved one changed? The buttons are the two answers.
# review: pending
assistant-ask-new-or-edit = نیا { -kharcha } یا پچھلا بدلنا ہے؟

# The two buttons of that question.
# review: pending
assistant-draft-choice-mode-new = نیا

# review: pending
assistant-draft-choice-mode-edit = پچھلا بدلیں

# "How much?" when the card knows whose entry it is. $kind: the kind of entry, so each sentence agrees with its noun.
# review: pending
assistant-ask-amount-named =
    { $kind ->
        [receipt] { $name } کی { -wasooli } کتنی؟
        [payment] { $name } کی { -adaigi } کتنی؟
        [advance] { $name } کی { -peshgi } کتنی؟
       *[other] { $name }: کتنی رقم؟
    }

# A name of the other side: a receipt is only from a buyer, a payment only to a seller. $typed: his words; $kind: the kind
# of entry. The buttons under it are the close names of the right side, and for a payment "make it an advance".
# review: pending
assistant-ask-wrong-side =
    { $kind ->
        [receipt] { $typed } { -beopari } ہے، { -wasooli } صرف { -gahak } سے۔
        [payment] { $typed } { -gahak } ہے، { -adaigi } صرف { -beopari } کو۔
       *[other] { $typed } دوسری طرف کا ہے۔
    }

# The button that turns that payment into an advance (cash lent to the buyer).
# review: pending
assistant-draft-choice-make-advance = { -peshgi } بنائیں

# Another card waits and everything before it is saved (plan 114 E6).
# review: pending
assistant-draft-waiting-next = اگلا اندراج تیار ہے۔

# review: pending
assistant-draft-waiting-open = کھولیں

# A correction that two lines of a list could take ("20k karo"). $typed: his words. A button for each line is under it.
# review: pending
assistant-ask-which-line = “{ $typed }” کس سطر کا ہے؟

# A new account's kind: buyer, seller or other ledger. The buttons are the three.
# review: pending
assistant-ask-account-type = کس قسم کا { -khata }؟

# The side of a new account's opening balance, with the amount when the card has it. Debit: he owes the shop.
# review: pending
assistant-ask-opening-side = { -ibtidai-baqaya } { -banaam } ہے یا { -jama }؟

# review: pending
assistant-ask-opening-side-amount = { $amount }: { -banaam } یا { -jama }؟

# The opening amount, when its side is known.
# review: pending
assistant-ask-opening-dr = کتنی رقم { -banaam }؟

# review: pending
assistant-ask-opening-cr = کتنی رقم { -jama }؟

# A missing name, asked once for both spellings.
# review: pending
assistant-ask-name = نام کیا ہے؟

# An amount far above what is usual, checked once before the card is ready.
# review: pending
assistant-ask-amount-check = کیا یہ رقم درست ہے؟

# review: pending
assistant-ask-amount-check-amount = { $amount }: کیا یہ رقم درست ہے؟

# review: pending
assistant-draft-choice-amount-yes = ہاں، درست ہے

# review: pending
assistant-draft-choice-amount-no = نہیں
