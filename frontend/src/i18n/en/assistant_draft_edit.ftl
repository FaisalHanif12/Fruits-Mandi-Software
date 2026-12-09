### The edit card of the question panel (plan 113 D4, PRD FR-7.95, FR-7.97). The words of the amber line, the changes,
### their effect and the refusals are the screens' own (edit.ftl, errors.ftl); only what is new to the card is here.
### Every Urdu line says what its English line says (NFR-URD-29). Business words come from glossary.ftl.

# The title of an edit card. $kind: the name of the entry's kind (for example "Receipt").
# review: pending
assistant-draft-edit-heading = Change: { $kind }

# The same title in the card's fixed header, naming the saved entry. $number: its number, $date: its day.
# review: pending
assistant-draft-edit-heading-entry = Change: { $kind } { $number } ({ $date })

# For a record with a name and no day (an account, a list record, a rule). $name: its name.
# review: pending
assistant-draft-edit-heading-record = Change: { $kind } { $name }
# A change to an entry of a garden or trip also names it.
# review: pending
assistant-draft-edit-heading-venture = Change: { $kind } { $number } ({ $date }), { $name }

# The compulsory box with the reason of the change (PRD FR-7.95).
# review: pending
assistant-draft-edit-reason = Why is it changed?

# Shown while the saved entry is read.
# review: pending
assistant-draft-edit-reading = Reading the saved entry…

# After the save. $kind: the kind of entry, $number: its number, or empty for a record.
# review: pending
assistant-draft-edit-saved = Change saved: { $kind } { $number }

# The question when more than one saved entry fits the Owner's words (PRD FR-7.95).
# review: pending
assistant-draft-edit-which = Which one?

# review: pending
assistant-draft-edit-not-found = No such entry was found.

# Why the app cannot change a record from the panel.
# review: pending
assistant-draft-edit-system-account = The app made this account itself, so it cannot be changed.

# review: pending
assistant-draft-edit-on-screen = This entry has more lines than the card can hold. Open it and change it on its own screen.

# review: pending
assistant-draft-edit-locked = This entry cannot be changed.

# What a saved record is called in an edit card (its title, the chat line, "which one?" and the saved line). The
# new card's titles say "new", which would be wrong for a record that exists.
# review: pending
assistant-draft-edit-kind-account = Account

# review: pending
assistant-draft-edit-kind-person = Person

# review: pending
assistant-draft-edit-kind-khata = { -alag-khata }

# review: pending
assistant-draft-edit-kind-agent-shop = { -arhti-dukan }

# review: pending
assistant-draft-edit-kind-item = { -qism-maal }

# review: pending
assistant-draft-edit-kind-packing = { -packing }

# review: pending
assistant-draft-edit-kind-city = City

# review: pending
assistant-draft-edit-kind-store = Store

# review: pending
assistant-draft-edit-kind-expense-head = { -kharcha } head

# review: pending
assistant-draft-edit-kind-adda = { -adda }

# review: pending
assistant-draft-edit-kind-marka = { -marka }

# review: pending
assistant-draft-edit-kind-narration = Narration

# review: pending
assistant-draft-edit-kind-staff = Staff member

# review: pending
assistant-draft-edit-kind-rule = { -commission } rule

# The day to sell and the split of goods each save by their own command (plan 113 D5).
# review: pending
assistant-draft-edit-one-at-a-time = These two changes are saved one at a time. Put one back, save, then ask for the other.
