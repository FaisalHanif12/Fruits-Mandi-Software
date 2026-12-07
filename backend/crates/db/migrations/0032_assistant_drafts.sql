-- Migration 32 (plan 113 T1, PRD FR-7.94, rule W13, Architecture 15.3): `assistant_drafts`, one row for
-- each entry card the question panel opens.
--
-- A card is a draft: the assistant prepares the entry, the Owner saves it with one press, and the
-- screen's own save command runs with the origin `assistant` and this draft id. This table is how a
-- draft saves ONCE (rule W13): a second press, a repeated message or a crash finds the draft id
-- already `saved` and the save is refused (`ERR_DRAFT_ALREADY_SAVED`).
--
-- What it holds: the draft id, the conversation it belongs to, the action (the word of the catalogue
-- in plan 113 Section 13, for example `receipt` or `shop_expense`), the mode (a new entry or an edit),
-- when it was made, how it ended (`open` until then; then `saved`, `left`, `expired` or `failed`), and
-- the entry it saved or edits (`entity` and `entity_id`). NO AMOUNT, no name, no reason, no sign and no
-- partner code is stored: the books hold the entry itself (Code Standards Q13, PRD FR-7.100).
--
-- Not append-only, but guarded: an `open` draft may change its action and gets its final outcome once
-- (and, when it saved a new entry, its `entity`, `entity_id` and `saved_at`). A final draft never
-- changes again, a row is never deleted, and a new row always starts `open`. Nothing else in the books changes; no
-- existing row is touched.

CREATE TABLE assistant_drafts (
    id INTEGER PRIMARY KEY,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    created_by INTEGER,
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    updated_by INTEGER,
    version INTEGER NOT NULL DEFAULT 1,
    -- Made by the app: 1 to 64 of letters, digits, `-` and `_`.
    draft_id TEXT NOT NULL UNIQUE CHECK (length(draft_id) BETWEEN 1 AND 64),
    conversation_id TEXT NOT NULL CHECK (length(conversation_id) > 0),
    -- The action of the catalogue (a word, not a list: a new action needs no migration).
    action TEXT NOT NULL CHECK (length(action) > 0),
    mode TEXT NOT NULL CHECK (mode IN ('new', 'edit')),
    outcome TEXT NOT NULL DEFAULT 'open' CHECK (outcome IN ('open', 'saved', 'left', 'expired', 'failed')),
    -- The kind of record and its id: the entry an edit changes (set when the draft is made), or the
    -- entry a new draft saved (set once, with the outcome `saved`).
    entity TEXT,
    entity_id INTEGER,
    saved_at TEXT,
    CHECK ((entity IS NULL) = (entity_id IS NULL)),
    CHECK ((outcome = 'saved') = (saved_at IS NOT NULL))
) STRICT;

-- The open card of a conversation, and the drafts of a day.
CREATE INDEX idx_assistant_drafts_conversation ON assistant_drafts (conversation_id, outcome);
CREATE INDEX idx_assistant_drafts_created_at ON assistant_drafts (created_at);

-- A new draft is always open, and a draft id is never replaced (INSERT OR REPLACE would delete a
-- saved draft without firing the delete trigger, so it is refused here).
CREATE TRIGGER assistant_drafts_insert_is_open BEFORE INSERT ON assistant_drafts
WHEN NEW.outcome <> 'open'
BEGIN SELECT RAISE(ABORT, 'ERR_APPEND_ONLY'); END;
CREATE TRIGGER assistant_drafts_no_replace BEFORE INSERT ON assistant_drafts
WHEN EXISTS (SELECT 1 FROM assistant_drafts WHERE draft_id = NEW.draft_id OR id = NEW.id)
BEGIN SELECT RAISE(ABORT, 'ERR_APPEND_ONLY'); END;

-- The changes an OPEN draft may have, and nothing else:
--   1. its action changes (the Owner picked another `kind` on a card that several types share, as on
--      the خرچہ screen, PRD FR-7.67: the draft id stays);
--   2. it ends: `open` becomes `saved`, `left`, `expired` or `failed`, and a new draft gets its entry
--      (`entity`, `entity_id`, `saved_at`) at the same time.
-- The draft id, the conversation, the mode and the creation never change; an edit's own entry never
-- changes; and an open draft takes an entry only with its final outcome. A final draft never changes
-- again. The touch columns (updated_at, updated_by, version) may change with any of it.
CREATE TRIGGER assistant_drafts_one_outcome_change BEFORE UPDATE ON assistant_drafts
WHEN NOT (
    OLD.outcome = 'open'
    AND NEW.id = OLD.id AND NEW.draft_id = OLD.draft_id
    AND NEW.conversation_id = OLD.conversation_id
    AND NEW.mode = OLD.mode
    AND NEW.created_at = OLD.created_at AND NEW.created_by IS OLD.created_by
    AND (OLD.entity IS NULL OR (NEW.entity IS OLD.entity AND NEW.entity_id IS OLD.entity_id))
    AND (NEW.outcome <> 'open' OR (NEW.entity IS OLD.entity AND NEW.entity_id IS OLD.entity_id))
)
BEGIN SELECT RAISE(ABORT, 'ERR_APPEND_ONLY'); END;

CREATE TRIGGER assistant_drafts_no_delete BEFORE DELETE ON assistant_drafts
BEGIN SELECT RAISE(ABORT, 'ERR_APPEND_ONLY'); END;
