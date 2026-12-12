//! The limits of one question, as named constants (Code Standards Q9, G8, NFR-AI-5).
//!
//! Example: a question may use 6 model calls and 1 rewrite, 12 tool calls, 4,000 output tokens
//! (1,500 a call) and 90,000 input tokens, within 20 seconds a try and 45 seconds in all (plan 82).
//! The last call always answers: it goes out with the tools switched off (plan 52 item 1).

/// Counted questions a day, a hard stop (PRD FR-7.81, v1.69, Code Standards Q9). The day starts at
/// midnight, Pakistan time. 40 since Umar's decision of 07-12-2026 (plan 113; it was 20): an entry
/// card that needs the model counts once, however many corrections follow.
pub const DAILY_LIMIT: i64 = 40;
/// Model calls of one question, not counting the rewrite. 6 since Umar's answer of 02-11-2026
/// (plan 52, NFR-AI-5): the last of them has the tools switched off, so it always answers.
pub const MAX_MODEL_CALLS: u32 = 6;
/// Extra model calls allowed to rewrite an answer that failed its checks (PRD FR-7.76).
pub const MAX_REWRITES: u32 = 1;
/// Tool calls of one question (12 since plan 52).
pub const MAX_TOOL_CALLS: u32 = 12;
/// The most entries one message may hold: the rows of a list card (PRD FR-7.101 [A]).
pub const MAX_LIST_ROWS: usize = 50;
/// Output tokens of one question, reasoning tokens included (5,000 since plan 114, 4,000 since plan
/// 52): one `prepare_entry` call of 50 lines and the call that follows it.
pub const MAX_OUTPUT_TOKENS: u32 = 5_000;
/// Output tokens of one model call (3,000 since plan 114, lead decision 10-12-2026 for the 50-line
/// message of PRD FR-7.101; 1,500 before). Measured with the `o200k_base` tokenizer, 50 lines of a
/// party and an amount are 1,404 tokens (names in Roman letters) to 1,804 (names in Urdu script),
/// 3,154 with a day and a narration on each line, and the reasoning of the call, 100 to 600 tokens,
/// counts in the same limit.
pub const MAX_CALL_OUTPUT_TOKENS: u32 = 3_000;
/// Input tokens of one question, cached tokens included (90,000 since plan 52).
pub const MAX_INPUT_TOKENS: u32 = 90_000;
/// The fixed part of a request (tools, instructions, answer schema), in tokens, as the `o200k_base`
/// tokenizer counts it (the model counts about 3.4% more). 13,300 since plan 113 T7 (Umar approved
/// about 13,500, plan 113 Q6): the tools `prepare_entry` and `find_entry` and the section on entries
/// the Owner asks for (measured 13,238). It was 12,200 since plan 99 (PRD v1.60 FR-7.87,
/// Umar approved up to 12,800 on 27-11-2026): the `period` word on reads, `bikri: "last"`, R13 per
/// بکری and the new routing table (D6-system-prompt v1.15, measured 12,122). It was 11,800 since
/// NFR v1.23 NFR-AI-5 and Code Standards v1.29 Q9 (Umar, 20-11-2026, plan 82): the three lines of D6-system-prompt v1.13 (zero is
/// cited or said as none, a typed day is `{{q.n1}}`, `not_found` only for a name with no match; the
/// fixed part measured 11,695). It was 11,600 since NFR v1.16 and Code Standards v1.20 Q9 (Umar,
/// 06-11-2026): the item group filter of the report and view tools. It was 11,500 since NFR v1.15 and Code Standards v1.19 (D6-system-prompt v1.5: the tenth tool
/// `app_state`, the estimate with `head`, `partner` and `party`, ten more entry screens and the
/// `audit` topic; 11,494 measured). It was 11,000 in v1.3 (Umar, 02-11-2026, plan 52): 6 calls and
/// 12 tools, forgiving tools, typed names, general advice, one-call help and the whole-year
/// estimate. It was 9,500 in v1.2: the tools list the sort and where words of every report and
/// view, and the tool `app_help` comes with the help button.
/// Plan 114 17.5 (Umar, 10-12-2026): 13,500, his limit, for the mandi words and the new کھاتہ rule
/// of the writes the model reads (13,438 measured).
pub const MAX_PREFIX_TOKENS: u32 = 13_500;
/// Seconds one try of a model call may wait for the reply (plan 82, lead decision 20-11-2026; it
/// was 12 in plan 55): the model takes 4 to 10 s a call on a good line, and a call that carries tool
/// results was cut at 12 s four times in a row in the question log (ids 42 to 45). The first try is
/// cut at 20 s and is tried once more. The reply of the model comes whole, so this is the wait for
/// the first byte of it.
pub const FIRST_BYTE_SECS: u64 = 20;
/// Seconds after which the last call of a question goes out with the tools off, and answers from
/// what has been read (plan 82; it was 20 when the question had 25). It leaves 15 s of the 45 for
/// that last call, which takes 4 to 10 s.
pub const TOOLS_OFF_AT_SECS: u64 = 30;
/// Seconds one whole question may take (plan 82: 45; it was 25, plan 55, and 90 before it,
/// NFR-AI-3). At 45 s the panel shows what was read as plain tables (outcome `time_limit`), and no
/// model call is made.
pub const QUESTION_TIMEOUT_SECS: u64 = 45;
/// Milliseconds to wait before the one retry of a call that failed on the network, on 429 or on a
/// 5xx (plan 52 item 6). The client may say another time (the tests say none).
pub const RETRY_WAIT_MILLIS: u64 = 1_500;
/// Milliseconds to wait before the one retry of a call that only ran out of time or lost its line
/// (plan 82). A busy (429) or failing (5xx) server is given [`RETRY_WAIT_MILLIS`] instead.
pub const RETRY_QUICK_MILLIS: u64 = 250;
/// Seconds of the question that must be left for a retry to be tried. A retry that cannot finish
/// is not started.
pub const RETRY_MIN_LEFT_SECS: u64 = 6;

/// When no reply has come by now, a second identical request is sent and the first reply to come
/// is used (the hedge, plan 55 Section 3; live run 1: 90% of short calls end in 6 s, 94% in 8 s).
/// 7 s again since the live check of 21-11-2026 (NFR-AI-3 v1.24; it was 10 s in plan 82): 21% of the model
/// calls timed out on provider stalls, and a copy sent at 7 s rescues them sooner.
pub const HEDGE_AFTER_SECS: u64 = 7;

/// The copy is sent only when at least this long is left for it.
pub const HEDGE_MIN_COPY_SECS: u64 = 3;

/// Seconds a connection (TCP and TLS together) may take to be made. A handshake that is not done by
/// then is stuck: on the shop's line it took 0.5 s most times, up to 4 s now and then, and once did
/// not finish in 21 s (measured 20-11-2026). The request is sent once more on a new connection at
/// once, and nothing of it went out, so nothing is billed twice (`client::retry_connect`).
pub const CONNECT_TIMEOUT_SECS: u64 = 5;
/// The second try of a stuck connection is made only when at least this long is left of the call.
pub const CONNECT_RETRY_MIN_LEFT_SECS: u64 = 4;
/// Seconds a connection to the model may stay open and unused before it is closed. Calls inside a
/// question, and questions asked one after another, reuse it and skip the handshake (on the shop's
/// line the first call of a question took 14 to 32 s when it had to make a new one, and 3 to 5 s
/// when the connection was open). The keep-alive probes of [`TCP_KEEPALIVE_SECS`] keep it alive
/// and show a dead one; a request that fails on a dead one is tried again by the loop.
pub const POOL_IDLE_SECS: u64 = 120;
/// Seconds between the keep-alive probes of an open connection.
pub const TCP_KEEPALIVE_SECS: u64 = 15;
/// Bytes of JSON of one tool result; rows are dropped from the end to fit.
pub const MAX_RESULT_BYTES: usize = 16_000;
/// Words of an answer, counted after the references are filled, each reference as one word.
pub const MAX_ANSWER_WORDS: usize = 130;
/// Rows of a table in an answer (PRD A82; 20 from plan 108, Umar 30-11-2026: 7 was very few).
pub const MAX_TABLE_ROWS: usize = 20;
/// Tables and charts one answer may show.
pub const MAX_SHOW: usize = 3;
/// Suggested next questions of one answer.
pub const MAX_NEXT: usize = 3;
/// Matches offered after "کون سا؟" (PRD FR-7.77).
pub const MAX_OPTIONS: usize = 5;
/// Months ahead an estimate may look (PRD FR-7.86).
pub const MAX_MONTHS_AHEAD: u32 = 12;
/// Earlier questions of the conversation that are sent with a new one (PRD FR-7.78).
pub const CONVERSATION_QUESTIONS: usize = 3;
/// Rows of one page of the question log (Code Standards B31).
pub const LOG_PAGE_ROWS: i64 = 100;
/// Longest question, in characters after trimming (2,500 since plan 114, lead decision 10-12-2026: a
/// message of 50 lines of about 50 characters, PRD FR-7.101; 500 before; other free text stays 500,
/// Code Standards 4.2).
pub const MAX_QUESTION_CHARS: usize = 2_500;
/// Longest conversation id the panel may send, in characters after trimming. The ids the app makes
/// (`c-20261110090000000-3`) are about 25 characters (plan 80, T5-7).
pub const MAX_CONVERSATION_ID_CHARS: usize = 64;
