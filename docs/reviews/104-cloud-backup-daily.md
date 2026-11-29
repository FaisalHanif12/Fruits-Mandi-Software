# Review: plan 104, one cloud copy per day

Robustness gate (robustness-tester), 29-11-2026. No reviewer run (gate items wait for Umar's go-ahead; he approved only the robustness fault test for the backup).

## Round 1: FAIL
12 findings (7 major, 5 minor). All fixed. See plan 104 Section 15.

## Round 2 (recheck): FAIL
All 12 fixed. 4 new findings: a future-dated save collapsed daily copies (blocker), a stale copy offered first with two laptops (major), one failed read marked a copy damaged for ever (minor), a catch-up stuck into the next day lost the day between (minor). All fixed (plan 104 Section 15.3).

## Round 3 (full set): FAIL, 1 major
The full set passed in PKT, UTC and New York: 47 fault, 17 kill, real full disk. A new test showed that a copy uploaded under a wrong date was offered first on a new laptop. Fixed by grouping copies by install (Section 15.4).

## Round 4: PASS WITH MINOR
- robustness_plan104: 48 pass, 0 fail, 1 ignored (the real full disk, passed on its own earlier).
- robustness_plan104_kill: 17/17.
- Run in PKT only after the last change (service.rs). UTC, New York and the real full disk passed on the code just before it.

## Follow-ups (minor)
1. No cap on kept catch-up snapshots (src/catch_up.rs). A fault lasting weeks adds one plain copy per missed day in backups/catchup.
2. Not covered: Windows, a real R2 account, a kill inside the SQLite page copy, speed of the new before-write hook.
3. Urdu reviewer for the new backup words.
