### The short question a waiting entry asks under its line (plan 114 Section 12 item 2, PRD FR-7.98).
### The backend chooses the id and gives the args; it never sends words. $typed: the Owner's own words for a name.
### Every Urdu line says what its English line says (NFR-URD-29). Business words come from glossary.ftl.

# A missing amount.
# review: pending
assistant-ask-amount = How much?

# Two or more numbers were said and one of them is the amount. The buttons are the numbers.
# review: pending
assistant-ask-which-amount = Which of these is the amount?

# A missing party.
# review: pending
assistant-ask-party = Which party?

# Two to five accounts or entries fit. The buttons are the choices.
# review: pending
assistant-ask-which = Which one?

# More than five accounts fit what he said: he types more of the name.
# review: pending
assistant-ask-narrow = Many names fit “{ $typed }”. Type more of the name.

# The name is in no account. The buttons are the close names, if there are any.
# review: pending
assistant-ask-not-found = There is no account named “{ $typed }”. Pick a close name or type it again.

# The kind of entry is not clear (a receipt or a payment?).
# review: pending
assistant-ask-type = What kind of entry is it?

# A missing date.
# review: pending
assistant-ask-date = Which date?

# A missing expense head.
# review: pending
assistant-ask-head = Which expense head?
# $typed: the head he said, which is in no account. The close heads are the buttons.
# review: pending
assistant-ask-not-found-head = No such expense head: “{ $typed }”. Pick one.

# The kind of a market trip's goods entry, as a button of "which type?".
# review: pending
assistant-draft-choice-type-trip-purchase = { -khareedari }
# review: pending
assistant-draft-choice-type-trip-sale = { -bikri }
# review: pending
assistant-draft-choice-type-trip-write-off = { -tijarati-nuqsan }

# The kind of a person or record, said after its name ("Haroon (0021, buyer)").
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
assistant-meant-who-both = { $name } ({ $code }, { $role })
# review: pending
assistant-meant-who-code = { $name } ({ $code })
# review: pending
assistant-meant-who-role = { $name } ({ $role })

# The app wants to check a reading of his words. $name: what it understood.
# review: pending
assistant-ask-meant = Did you mean { $name }?

# Any other missing box. The panel shows the words of the box itself; this line is for a box it does not know.
# review: pending
assistant-ask-box = Type the answer.

# Many accounts fit and he said which name. $typed: his words.
# review: pending
assistant-ask-which-named = Which “{ $typed }”?

# He said "make the expense 1200": a new expense, or the saved one changed? The buttons are the two answers.
# review: pending
assistant-ask-new-or-edit = A new expense, or change the saved one?

# The two buttons of that question.
# review: pending
assistant-draft-choice-mode-new = A new one

# review: pending
assistant-draft-choice-mode-edit = Change the saved one

# "How much?" when the card knows whose entry it is. $kind: the kind of entry, so each sentence agrees with its noun.
# review: pending
assistant-ask-amount-named =
    { $kind ->
        [receipt] How much is { $name }’s { -wasooli }?
        [payment] How much is { $name }’s { -adaigi }?
        [advance] How much is { $name }’s { -peshgi }?
       *[other] How much for { $name }?
    }

# A name of the other side: a receipt is only from a buyer, a payment only to a seller. $typed: his words; $kind: the kind
# of entry. The buttons under it are the close names of the right side, and for a payment "make it an advance".
# review: pending
assistant-ask-wrong-side =
    { $kind ->
        [receipt] { $typed } is a { -beopari }. A { -wasooli } is only from a { -gahak }.
        [payment] { $typed } is a { -gahak }. A { -adaigi } goes only to a { -beopari }.
       *[other] { $typed } is on the other side.
    }

# The button that turns that payment into an advance (cash lent to the buyer).
# review: pending
assistant-draft-choice-make-advance = Make it an { -peshgi }

# Another card waits and everything before it is saved (plan 114 E6).
# review: pending
assistant-draft-waiting-next = The next entry is ready.

# review: pending
assistant-draft-waiting-open = Open it

# A correction that two lines of a list could take ("20k karo"). $typed: his words. A button for each line is under it.
# review: pending
assistant-ask-which-line = Which line is “{ $typed }” for?

# A new account's kind: buyer, seller or other ledger. The buttons are the three.
# review: pending
assistant-ask-account-type = What kind of account?

# The side of a new account's opening balance, with the amount when the card has it. Debit: he owes the shop.
# review: pending
assistant-ask-opening-side = Is the { -ibtidai-baqaya } { -banaam } or { -jama }?

# review: pending
assistant-ask-opening-side-amount = { $amount }: { -banaam } or { -jama }?

# The opening amount, when its side is known.
# review: pending
assistant-ask-opening-dr = How much { -banaam }?

# review: pending
assistant-ask-opening-cr = How much { -jama }?

# A missing name, asked once for both spellings.
# review: pending
assistant-ask-name = What is the name?

# An amount far above what is usual, checked once before the card is ready.
# review: pending
assistant-ask-amount-check = Is this amount right?

# review: pending
assistant-ask-amount-check-amount = { $amount }: is this amount right?

# review: pending
assistant-draft-choice-amount-yes = Yes, it is right

# review: pending
assistant-draft-choice-amount-no = No
