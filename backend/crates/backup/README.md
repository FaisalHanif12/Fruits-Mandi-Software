# mandi-backup

Local, USB and cloud backup, restore and verification (PRD 20, NFR 4, Architecture 14, plan 18).

- May depend on: `mandi-db` and `mandi-core`. The tests also use `mandi-services` (a dev-dependency) to build the PRD worked day.
- `BackupService` is the one object: `run` (copies), `tick` (what is due now), `retry_queue`, `restore_preview`, `restore`, `test_restore`, `status`, `list`, `key_setup`, `key_confirm`, `settings_set`.
- A copy is one snapshot (SQLite online backup, one step) checked with the full integrity check, counts, books and a blake3 checksum. Local copies are plain `.db` files. USB and cloud copies are `.mbk` bundles: zstd, then age with a passphrase (the backup key, 24 symbols, shown once).
- Every file is written as `.partial` and renamed when whole. A cloud copy goes into the outbox first and leaves it only when the upload is checked by downloading it again.
- Secrets (the key, the cloud keys) live in the Credential Manager (`secrets`), never in the data file.
- The cloud is a trait (`cloud::CloudStore`): `ObjectStoreCloud` over `object_store` (S3, Cloudflare R2) and `LocalFolderCloud`, a folder used by tests until D5-Q2 is answered.
- The readable daily pack (`daily_pack`): the روزنامچہ PDF comes from a `PackSource` the app gives once the report engine exists; the spreadsheets wait for D5-Q1 (Excel). Until then `PendingPack`.
- Tests: `tests/round_trip.rs` is E2E-18; `tests/faults.rs` holds the fault and schedule tests; `tests/fixtures/` holds the request/response pairs of the `backup_*` commands (written and checked by `backend/app/tests/backup_commands.rs`).
- Restore on a new computer (PRD FR-20.11, plan 56): `first_run_list`, `first_run_preview`, `first_run_restore` (modules `first_run`, `first_run_source`, `first_run_install`, types in `first_run_api`). They run before sign-in and only while no Owner exists (`ERR_ALREADY_SET_UP`). Nothing is kept between calls. A copy is fetched, unlocked, checked, upgraded and its two hash chains verified in a scratch folder; only then are the keys saved, the data file replaced in one step and the settings adjusted. A failure undoes everything: the computer stays a fresh install.
- The chain key (`chain`): the key of the journal and audit hash chains (NFR-SEC-6) travels INSIDE the encrypted bundle (`Embedded.chain_key`), never in the `.json` next to a copy and never in a plain local copy. A restore verifies the chains with it and saves it on the computer. A copy without it is accepted only where the computer's own key verifies the chains; otherwise `ERR_BACKUP_CHAIN_KEY_MISSING`. The signed-in restore does the same.
- One cloud copy a day (PRD FR-20.3 v1.62, plan 104). The day of a copy is the shop day when it is made (before the opening time, the day before); only the catch-up uses the last day with entries. Names are `mandi-<stamp>_<YYYYMMDD>.mbk`; older names stay readable.
  - `label`: each `.json` holds the shop day, the install id, the restore generation and the newest journal entry and audit row with their chain hashes. `may_replace` is the only rule that lets a copy replace another: the new books must hold those two rows of the old copy with the same hashes, so they hold all of it. A newer restore alone never replaces.
  - `daily`: covered and uploaded marks, pruning (upload, verify, then delete; a failed or short listing deletes nothing), the queue read again from the outbox after a crash, damaged waiting copies (skipped, then dropped once a later upload holds their books), and the status the screens show. A problem only the Owner can fix is shown before "no internet".
  - When the clock is behind (an entry dated after today), a copy takes the date of the newest entry, and the status says `clock_behind`.
  - Cloud copies are ordered by how far their books go, then by when the cloud confirmed the upload, never by the computer's clock.
  - `catch_up`: a missed or changed earlier day is copied before the first save of the next day. Saves wait only for the snapshot. The snapshot is kept until a copy of it is queued. The app runs it before every database write (`Db::set_before_write`), whichever command saves.
  - Automatic runs (closing time, exit) make no new cloud copy when one already holds every entry. `backup now` always copies. A copy that could not be made is tried again every 10 minutes.
  - A stored time later than now counts as long ago, so a date put right never stops the schedule.
  - Nothing about the backups is written into the books, so a restore puts back exactly what the copy holds. The generation and the problems live in `backup_state.json`.
  - `on_change` and `announce` tell the app after every change; the app sends `backup_state_changed`.
- Tests for plan 104: `tests/plan104.rs` (the plan's Sections 6 to 9 and a new laptop end to end).
- Tests for plan 56: `tests/restore_new_computer.rs` (the flows), `tests/restore_new_computer_faults.rs` (the failures, and the scans that no key is in a plain file or a log), helpers in `tests/new_computer/`; the IPC test and the `backup_first_run_*` fixtures are written by `backend/app/tests/backup_first_run_commands.rs`.
