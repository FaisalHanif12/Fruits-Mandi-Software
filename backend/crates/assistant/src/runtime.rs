//! What the assistant keeps while the app runs: the place of the key and the conversations (plan
//! 48). One [`Runtime`] is made at start-up and shared by the commands.
//!
//! The key is not kept here: only the store that holds it (Code Standards Q8, NFR-SEC-15).

use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use mandi_services::Context;

use crate::conversation::Conversation;
use crate::draft::state::{CardState, PendingVoucher};
use crate::keys::{KeyStore, KeyringStore};

/// The assistant's memory while the app runs.
pub struct Runtime {
    keys: Arc<dyn KeyStore>,
    conversations: AtomicU64,
    memory: Mutex<HashMap<String, Conversation>>,
    /// The entry cards that are open, by draft id (plan 113): the boxes live here between
    /// messages; the database keeps only the draft row.
    cards: Mutex<HashMap<String, CardState>>,
    /// The list cards that are open, by list id (plan 113 Section 5.3): their rows' cards live here.
    pub(crate) lists: crate::draft::list::Lists,
    /// A voucher that named someone with no account, by conversation: kept until the new account is
    /// saved (PRD FR-7.94). Memory only: a draft row stores no amount.
    pending: Mutex<HashMap<String, PendingVoucher>>,
    /// The cards of the other entries of a message that holds several garden, trip or other
    /// entries that are no list rows, by conversation: the first card is on screen, and each next
    /// one comes back when the one before is saved (`card.then`, `assistant_draft_start`).
    queue: Mutex<HashMap<String, VecDeque<CardState>>>,
    drafts: AtomicU64,
    busy: AtomicBool,
    /// When the warm-up call may go out (plan 82, `crate::warm`).
    warm: Mutex<crate::warm::WarmGate>,
    /// Whether the app finds the party of a plain lookup question before the first call (plan 52
    /// P52-S1, item 10). OFF in the app until the findings of the money agent's identity review
    /// are fixed (a role-only search can pre-find a near name in the wrong role, the shared چکتا
    /// account can be found, one ambiguous word does not stop it). The tests of this step switch
    /// it on.
    prefind: AtomicBool,
    /// Whether the app answers by itself, with no model call, a question it understood completely
    /// and whose answer is already in the app: a print, a how-to, a name nobody has (plan 54 S2,
    /// plan 55 Section 2). ON in the app. The tests of the model path (recorded transcripts of
    /// the model's own help and lookup answers) switch it off; the tests of the local answers
    /// switch it on.
    local: AtomicBool,
    /// Whether the app reads the books before the first call when it understood the question
    /// (plan 54 S3). ON in the app; the recorded transcripts of the model's own tool choices switch
    /// it off.
    read_first: AtomicBool,
    /// Whether a simple figure is answered by the app itself, with no model call, from the reads
    /// of the plan (PRD FR-7.90, plan 55 Section 10). ON in the app; the recorded transcripts of
    /// the model's own answers switch it off, and the tests of the instant answers switch it on.
    instant: AtomicBool,
    /// Whether a call whose data is already read, and help, think "low" (plan 54 S4). ON in the
    /// app until the bank shows a quality drop; the tests of the recorded requests switch it off.
    low_effort: AtomicBool,
    /// Whether a question that asks several different measures is answered by the app alone (lead decision
    /// D333): [`crate::understand::MULTI_MEASURE_INSTANT`] in the app, switched by the tests of both paths.
    multi_measure: AtomicBool,
}

/// Held while a question runs: only one question runs at a time (`ERR_ASSISTANT_BUSY`). Dropping it
/// frees the place, whatever way the question ended.
#[derive(Debug)]
pub struct BusyGuard<'a> {
    flag: &'a AtomicBool,
}

impl Drop for BusyGuard<'_> {
    fn drop(&mut self) {
        self.flag.store(false, Ordering::SeqCst);
    }
}

impl std::fmt::Debug for Runtime {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Runtime").finish_non_exhaustive()
    }
}

impl Runtime {
    /// A runtime over a key store.
    pub fn new(keys: Arc<dyn KeyStore>) -> Self {
        Self {
            keys,
            conversations: AtomicU64::new(0),
            memory: Mutex::new(HashMap::new()),
            cards: Mutex::new(HashMap::new()),
            lists: crate::draft::list::Lists::default(),
            pending: Mutex::new(HashMap::new()),
            queue: Mutex::new(HashMap::new()),
            drafts: AtomicU64::new(0),
            busy: AtomicBool::new(false),
            warm: Mutex::new(crate::warm::WarmGate::default()),
            prefind: AtomicBool::new(false),
            local: AtomicBool::new(true),
            read_first: AtomicBool::new(true),
            instant: AtomicBool::new(true),
            low_effort: AtomicBool::new(true),
            multi_measure: AtomicBool::new(crate::understand::MULTI_MEASURE_INSTANT),
        }
    }

    /// True while the app may find the party of a plain lookup question itself.
    pub fn prefind(&self) -> bool {
        self.prefind.load(Ordering::Relaxed)
    }

    /// Switches the pre-find on or off (a test switch; it is off in the app for now).
    pub fn set_prefind(&self, on: bool) {
        self.prefind.store(on, Ordering::Relaxed);
    }

    /// True while the app may answer a completely understood question by itself.
    pub fn local(&self) -> bool {
        self.local.load(Ordering::Relaxed)
    }

    /// Switches the local answers on or off (a test switch; they are on in the app).
    pub fn set_local(&self, on: bool) {
        self.local.store(on, Ordering::Relaxed);
    }

    /// True while the app may read the books before the first call.
    pub fn read_first(&self) -> bool {
        self.read_first.load(Ordering::Relaxed)
    }

    /// Switches the read before the first call on or off (a test switch).
    pub fn set_read_first(&self, on: bool) {
        self.read_first.store(on, Ordering::Relaxed);
    }

    /// True while the app may answer a simple figure by itself from the reads of the plan.
    pub fn instant(&self) -> bool {
        self.instant.load(Ordering::Relaxed)
    }

    /// Switches the instant figure answers on or off (a test switch; they are on in the app).
    pub fn set_instant(&self, on: bool) {
        self.instant.store(on, Ordering::Relaxed);
    }

    /// True while the app may answer a question that asks several different measures by itself.
    pub fn multi_measure(&self) -> bool {
        self.multi_measure.load(Ordering::Relaxed)
    }

    /// Switches the several-measure instant answers on or off (a test switch; the app uses the gate
    /// `MULTI_MEASURE_INSTANT`).
    pub fn set_multi_measure(&self, on: bool) {
        self.multi_measure.store(on, Ordering::Relaxed);
    }

    /// True while a call with its data already read thinks "low".
    pub fn low_effort(&self) -> bool {
        self.low_effort.load(Ordering::Relaxed)
    }

    /// Switches the low effort on or off (a test switch).
    pub fn set_low_effort(&self, on: bool) {
        self.low_effort.store(on, Ordering::Relaxed);
    }

    /// The real runtime: the key in Windows Credential Manager.
    pub fn real() -> Self {
        Self::new(Arc::new(KeyringStore))
    }

    /// The place of the key.
    pub fn keys(&self) -> &dyn KeyStore {
        self.keys.as_ref()
    }

    /// A new conversation id, unique in this run of the app and across runs (it holds the time).
    pub fn new_conversation_id(&self, ctx: &Context) -> String {
        let n = self.conversations.fetch_add(1, Ordering::Relaxed);
        let stamp: String = ctx
            .now_text()
            .chars()
            .filter(char::is_ascii_digit)
            .collect();
        format!("c-{stamp}-{n}")
    }

    /// A new draft id (1 to 64 of `A-Z a-z 0-9 - _`), unique in this run of the app and across runs.
    pub fn new_draft_id(&self, ctx: &Context) -> String {
        let n = self.drafts.fetch_add(1, Ordering::Relaxed);
        let stamp: String = ctx
            .now_text()
            .chars()
            .filter(char::is_ascii_digit)
            .collect();
        format!("d-{stamp}-{n}")
    }

    /// Keeps an open card.
    pub fn put_card(&self, card: CardState) {
        self.cards
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(card.draft_id.clone(), card);
    }

    /// Takes a card out of memory to work on it (put it back with [`Runtime::put_card`]), or ends
    /// it.
    pub fn take_card(&self, draft_id: &str) -> Option<CardState> {
        self.cards
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(draft_id)
    }

    /// The card of a conversation that is on screen: the oldest open one. A new request opens a
    /// second card that waits until the Owner leaves the first or drops the new one (plan 113
    /// Section 6).
    pub fn card_of_conversation(&self, conversation_id: &str) -> Option<CardState> {
        self.cards_of_conversation(conversation_id)
            .into_iter()
            .next()
    }

    /// The open cards of a conversation, the oldest first.
    pub fn cards_of_conversation(&self, conversation_id: &str) -> Vec<CardState> {
        let mut cards: Vec<CardState> = self
            .cards
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .values()
            .filter(|card| card.conversation_id == conversation_id)
            .cloned()
            .collect();
        cards.sort_by_key(|card| card.opened);
        cards
    }

    /// Keeps the voucher of a conversation that waits for its new account.
    pub fn put_pending(&self, conversation_id: &str, pending: PendingVoucher) {
        self.pending
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(conversation_id.to_owned(), pending);
    }

    /// The conversation's voucher that waits for its new account, if it has one and it is not stale.
    pub fn pending_of(&self, conversation_id: &str) -> Option<PendingVoucher> {
        self.pending
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(conversation_id)
            .filter(|p| !p.is_stale())
            .cloned()
    }

    /// Keeps the cards of the entries that come after the one on screen, oldest first.
    pub fn put_queue(&self, conversation_id: &str, cards: Vec<CardState>) {
        let mut queue = self.queue.lock().unwrap_or_else(PoisonError::into_inner);
        if cards.is_empty() {
            queue.remove(conversation_id);
        } else {
            queue.insert(conversation_id.to_owned(), cards.into());
        }
    }

    /// The action of the next card of the conversation's queue, if there is one.
    pub fn queued_action(&self, conversation_id: &str) -> Option<crate::draft::DraftAction> {
        self.queue
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(conversation_id)
            .and_then(|cards| cards.front())
            .map(|card| card.action)
    }

    /// The entries that wait in the conversation's queue, in order, with their boxes.
    pub fn queued_entries(&self, conversation_id: &str) -> Vec<crate::draft::QueuedEntry> {
        self.queue
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(conversation_id)
            .map(|cards| {
                cards
                    .iter()
                    .map(|card| crate::draft::QueuedEntry {
                        action: card.action,
                        fields: card.to_card(Vec::new(), &[], &[]).fields,
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Takes the next card of the queue when it is a card of `action`.
    pub fn take_queued(
        &self,
        conversation_id: &str,
        action: crate::draft::DraftAction,
    ) -> Option<CardState> {
        let mut queue = self.queue.lock().unwrap_or_else(PoisonError::into_inner);
        let cards = queue.get_mut(conversation_id)?;
        let taken = cards.front().is_some_and(|card| card.action == action);
        let card = if taken { cards.pop_front() } else { None };
        if cards.is_empty() {
            queue.remove(conversation_id);
        }
        card
    }

    /// Drops the conversation's queue.
    pub fn take_queue(&self, conversation_id: &str) {
        self.queue
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(conversation_id);
    }

    /// Drops the conversation's waiting voucher.
    pub fn take_pending(&self, conversation_id: &str) -> Option<PendingVoucher> {
        self.pending
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(conversation_id)
    }

    /// True while a question is running.
    pub fn is_busy(&self) -> bool {
        self.busy.load(Ordering::SeqCst)
    }

    /// Asks the gate whether a warm-up may go out now (`crate::warm`); writes it down when it may.
    ///
    /// # Errors
    /// Why it may not: too soon after the last one, or the day is full.
    pub fn allow_warm(
        &self,
        now: std::time::Instant,
        day: &str,
    ) -> Result<(), crate::warm::WarmOutcome> {
        self.warm
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .allow(now, day)
    }

    /// Takes the place to run a question, or `None` when one is running.
    pub fn try_begin(&self) -> Option<BusyGuard<'_>> {
        self.busy
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .ok()
            .map(|_| BusyGuard { flag: &self.busy })
    }

    /// Takes a conversation out of memory to work on it (put it back with [`Runtime::keep`]).
    pub fn take(&self, id: &str) -> Option<Conversation> {
        self.memory
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(id)
    }

    /// Drops a conversation's memory at once (the panel started a new one). `true` when it was
    /// there; an unknown id drops nothing.
    pub fn forget(&self, id: &str) -> bool {
        self.memory
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(id)
            .is_some()
    }

    /// Puts a conversation back. A conversation with no turns is not kept.
    pub fn keep(&self, conversation: Conversation) {
        if conversation.turns.is_empty() {
            return;
        }
        self.memory
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(conversation.id.clone(), conversation);
    }
}
