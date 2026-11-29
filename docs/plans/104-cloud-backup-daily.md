# Plan 104: One cloud copy a day

Branch: fix/rokar-garden. PRD v1.62, FR-20.3 and FR-20.5. Also NFR-BAK-5, NFR-BAK-6, NFR-BAK-8 and NFR-BAK-10.

## 1. What Umar saw, and what the books say (lead check, 29-11-2026)

**Umar thought there were no backups after 24-11.** The app's backup_log shows cloud uploads, all checked:
- 24-11 18:30Z
- 25-11 17:43Z
- 26-11 16:01Z
- 27-11 16:01Z
- 28-11 18:00Z and 20:08Z

The Cloudflare file list is sorted by name and shown page by page. Umar was looking at page 1, and the later files are on the next page (the ">" button).

**Each copy is 2 files:**
- `.mbk` is the whole database, encrypted with the backup key (NFR-BAK-6). It cannot be opened directly.
- `.json` (344 B) is a label holding the size and checksum. It never holds money.

That is why "the files have no data". Only the app can read a copy, through test restore.

**Several copies a day:** FR-20.3 uploads at the closing time and again at every app exit. Retries of a queued upload add more. For example, the copy made at 22-11 22:17Z was uploaded at 24-11 02:11 Pakistan time.

**The status bar says 29-11 01:14**, but the last cloud upload was 28-11 20:08Z, which is 29-11 01:08 Pakistan time. A local copy was made at 20:14Z. Backend must check whether `last_cloud_at` is ever set from a local copy, and fix it if so.

## 2. Umar's answers (29-11-2026)

- One copy per day, the latest. A later copy of the same day replaces the earlier one.
- Readable spreadsheets: dropped (Umar, 29-11-2026, later the same day). He now understands that the copy is locked with the backup key. No spreadsheets are uploaded, and FR-20.5 stays as it was.

## 3. Requirements

**One copy per day**
- Cloud object names are built from the Pakistan date: `mandi/backups/<YYYY-MM-DD>/mandi-<YYYYMMDD>.mbk` and its `.json`, or an equal per-day key that the backend chooses.
- Order of work:
  1. upload the new copy;
  2. check its checksum;
  3. only then delete the day's older objects.
  A failed upload never leaves a day without a copy.
- Retention (30 daily, 12 monthly, 1 a year) counts days.
- Old timestamp-named files stay readable in the restore list. No prune deletes a day's only copy.

**Other fixes**
- The status bar shows the time of the last confirmed cloud upload only.
- The backup screen lists one row per day for the cloud.

**Tests**
- Two copies on one day leave exactly one copy, the later one.
- A failed second upload keeps the first copy.
- The status bar time equals the last cloud upload.
- golden_day passes with no figure changed.

## 4. Tasks

| # | Task | Owner | Blocked by |
|---|---|---|---|
| T1 | Plan the per-day key and the replace order. Report the contract (backup list rows, status field). | backend | plan 102 hand-off |
| T2 | Build it, fix `last_cloud_at`, write the tests | backend | T1 |
| T3 | Backup screen: one row per day; status bar 'fresh up to' wording; the catch-up waiting message | frontend | T1 |

## 5. Acceptance checklist

- After two backups on one day, the cloud has one `.mbk` and one `.json` for that day.
- The status bar time equals the last cloud upload.
- Test restore of the day's copy shows that day's last entries.

## 6. Robust daily copy (Umar, 29-11-2026)

Umar: "yes of course that is really necessary ... robust ... single one per day ... we have the idea till that date the backup is fresh." His closing time is 6 pm on some days and 9 pm on others, so the closing time setting holds the later one.

The rules are in PRD FR-20.3 v1.62:
1. The day of a copy is the shop day. A copy made before 05:00 belongs to the previous day.
2. Three moments make the day's copy: the closing time, any app exit, and backup now. A later copy replaces the earlier one, but only after the new one is uploaded and checked.
3. Catch-up when the app opens. A day with entries that has no daily copy gets one first, before the first save of the new day. The snapshot is local and takes a few seconds. A save that comes in meanwhile waits with "پچھلے دن کا بیک اپ بن رہا ہے" and then goes on by itself. The upload is queued and retried.
4. A day with no entries needs no new copy.
5. The status bar shows the day the cloud copy is fresh up to, with its time: green when uploaded, amber while waiting, red after 24 hours with no copy.
6. The backup screen shows one cloud row per day, with its state.

**Extra tests (backend):**
- A copy at 01:08 is labelled with the previous day.
- When the app opens with yesterday missing, yesterday's copy is made before today's first save is written, and the snapshot holds no row of today.
- With no internet, the copy is queued, and the status is amber.
- A day with no entries makes no copy.
- Two copies on one day leave one.
- A failed replacement keeps the old copy.

**Frontend:**
- The status bar wording ("... تک ✓").
- The waiting message while a save waits.
- The backup screen rows.

## 7. Retry until uploaded, and a new laptop (Umar, 29-11-2026)

**Retry until uploaded**
- Failed is never final. A queued copy is retried every 10 minutes while the app is open, and at every start, until it is uploaded and checked.
- The row shows the tries, the last reason, and "دوبارہ کوشش کریں".
- A newer copy of the same day replaces the older one in the queue.
- Tests: an upload fails three times, then succeeds, and its state goes from waiting to ✓. A restart keeps the queue.

**New laptop (FR-20.11)**
- An end-to-end test: make daily copies over several days, then start a fresh, empty data folder.
- From the first screen, list the cloud copies with a fake object store. The newest day is chosen first.
- Restore it with the key.
- Check the totals, the chain check (NFR-SEC-6) and the closed-up-to date: all equal the source at that copy.
- Do the same from a .mbk file.
- Check that the daily copy then goes on to the same cloud place.
- A wrong key is refused, and nothing on the new laptop changes.

## 8. Entries after the day's copy (Umar, 29-11-2026)

A day's copy is out of date when any save happens after it was taken, for example a وصولی at 21:40 after the 21:00 copy.
- The next app exit, backup now, or the catch-up at the next start makes a fresh copy of the same shop day and replaces the old one, upload first.
- The catch-up rule therefore reads: "a day with entries that has no copy, **or that changed after its copy**".
- The status bar shows amber, "نئے اندراج کا بیک اپ باقی ہے", until the fresh copy is uploaded.
- Tests:
  - A copy at 21:00, a save at 21:40, then app exit: the cloud has one copy for the day, and it holds the 21:40 entry.
  - The same, but the laptop dies with no exit: the next start makes the copy before the first save, and it holds the 21:40 entry and nothing of the new day.

## 9. Lead review of every case (29-11-2026): rules that make it fail-safe

Umar: "can't afford the failure here." Every rule below must hold, and each has a test.

1. **Never replace newer data with older data.** Each copy's label (.json) carries:
   - the install id;
   - a restore generation, raised by every restore;
   - a high-water mark: the last journal entry id, the last audit id and their time.

   A new copy may replace a day's cloud copy only when it comes from the same install and generation and its high-water mark is the same or higher, or when it comes from a newer generation (after a restore). Otherwise both copies are kept and the screen warns. This covers a wrong laptop clock, a restored older copy, and the old laptop turning up again after a new one took over.

2. **Upload, verify, then delete.**
   - The upload is atomic (PUT).
   - The object's checksum is read back and compared with the copy.
   - Only after that is the day's older object deleted.
   - A delete that fails leaves two copies, never zero. The next prune removes the extra one.

3. **The snapshot is safe before anything leaves the laptop.**
   - The snapshot uses the online backup API, so it is consistent during saves (NFR-BAK-4).
   - The integrity check and both hash chains are checked before the upload (NFR-BAK-5).
   - The file is written to a temporary name and then renamed.
   - The queue entry is written to disk before the upload starts, so a crash or force-quit only means the upload resumes at the next start.

4. **Failures are loud, never silent.** Each of these sets the status to red with its reason, adds an attention list item, and is retried:
   - Keychain refused (the error we saw today);
   - no backup key;
   - disk full (free space is checked before the snapshot);
   - wrong or expired cloud keys, or the bucket missing;
   - no internet.

5. **The catch-up never blocks work for long.**
   - A save waits only while the snapshot runs (a few seconds).
   - If the snapshot fails, the save goes ahead with a red warning, because the books on the laptop are safe. The copy is tried again every 10 minutes.

6. **Pruning can never lose a day.**
   - Prune only objects with our prefix and name pattern.
   - Never prune when the listing failed or was cut short.
   - Never delete a day's only copy.
   - Keep 30 days, 12 months and 1 copy a year forever (NFR-BAK-8).
   - Old timestamp-named copies count in the same rules.

7. **A long gap** (the app not opened for days) makes one catch-up copy, labelled with the last day that has entries. The status shows exactly that day.

8. **Time.**
   - The shop day is worked out in fixed Pakistan time, whatever zone the computer is set to.
   - A clock moved backwards is caught by rule 1 and logged (NFR-REL-11).

9. **The exit copy.**
   - At exit the snapshot is taken first, then the upload runs, with progress shown (FR-20.3).
   - If the user force-quits, the queued upload resumes at the next start.

10. **Monthly test restore** (NFR-BAK-11): the reminder works, and test restore reads the newest day.

**Tests for each rule:**
- rule 1: three cases (an older high-water mark is refused, another install is kept, a newer generation is accepted);
- rule 2: a delete failure leaves two copies;
- rule 3: a crash after the snapshot resumes at start;
- rule 4: each failure reason shows red, then recovers to green;
- rule 5: a snapshot failure lets the save go ahead;
- rule 6: a cut-short listing deletes nothing;
- rule 8: shop day at TZ=UTC 20:30 is the next Pakistan day; at 00:30 Pakistan time it is still the previous shop day.

The money agent is not needed. The robustness tester reviews this plan at the gate (fault injection) once Umar says go.

## 10. The screen updates on its own (Umar, 29-11-2026)

The status must change by itself the moment the backup state changes. For example, red turns green as soon as the upload is confirmed, and amber shows the moment a new entry makes the day's copy out of date. The user never refreshes or reopens a page.
- Backend emits one event, `backup_state_changed`, when the copy, upload or queue state changes, with the new status.
- Frontend listens for it and updates the status bar, the bell item and the backup screen at once.
- A slow poll (60 s) stays as a safety net.
- Tests:
  - backend: the event is emitted on upload success, failure and a new queue entry;
  - frontend: an event turns red into green with no reload.

## 11. Contract (T1, backend, 29-11-2026)

**A) Names and the copy's day**
- Names stay flat: `mandi-<stamp>_<YYYYMMDD shop day>.mbk` and `.json`. Old names stay listed and restorable.
- The shop day of a copy is the shop day of the newest data change inside it.
  - A copy at 01:08 after yesterday's entries belongs to yesterday.
  - A holiday makes no new day.
- A data change is a new journal entry, or an audit row other than sign-in, lock, a wrong code or sign, and backup rows.

**B) The label (.json) and the replace rule**
- The label adds: shop_day, install_id (kept in backup_state.json), restore_generation, high_water {journal_id, audit_id, at} and data_mark.
- The replace rule (pure, tested):
  - a newer generation replaces the old copy;
  - the same install and generation replaces only if journal_id and audit_id are the same or higher;
  - a label from before plan 104 is replaced by a copy made later;
  - in any other case both copies are kept, and the screen warns.

**C) Rules already met and new work**
- Already met: rules 2, 3 and 9, the 10-minute retry and the new-laptop restore.
- New:
  - rule 1;
  - rule 4: the attention item, and red with the reason;
  - rules 5 and 8: the catch-up;
  - rules 6 and 7;
  - no cloud copy on a day with no data change;
  - retry at every start;
  - a newer same-day copy replaces the queued one;
  - retried uploads write backup_log rows;
  - local copies never set last_cloud_at;
  - the new-laptop end-to-end test.
- Rule 3 change: a failed state write is now loud.

**D) Catch-up**
- It is due when the newest daily copy misses the newest data change and that change is from an earlier shop day.
- It runs at app start, in the background, and before the first save of a new shop day.
- It holds the write lock, so a save waits only while it runs.
- If it fails, saves go ahead, the status turns red, and it is retried every 10 minutes.

**E) Types**
- `BackupStatus` adds:
  - cloud_state: off, uploaded, waiting, new_entries, failed or old;
  - cloud_fresh_day, cloud_copy_made_at, cloud_failure {code, reason}, catch_up_running and cloud_conflict_days.
- `last_cloud_at` is the time the upload was confirmed.
- Colours: green for uploaded; amber for waiting or new_entries; red for failed or old.
- "old" means something not backed up is more than 24 hours old, or there is no cloud copy at all. The lead accepted this, so a holiday with everything uploaded stays green.
- `BackupRow` shows one cloud row per day, with shop_day, attempts and last_reason. Its status can also be waiting or conflict.
- New command `backup_retry_now`.
- Events: `backup-catch-up` {phase} and `backup_state_changed` (Section 10).
- New attention kind: backup_failed.

## 12. Contract corrections (T2, 29-11-2026, lead decisions)

These replace the matching parts of Section 11.
1. **The copy's day** is the shop day when the copy is made. Before 05:00 it counts as the day before (FR-20.3 as written). Only a catch-up uses the last day with entries. The T1 rule "newest data change" let copies made on different days share one day.
2. **Saves wait on their own gate** while the snapshot runs, not on the DB write lock. The effect is the same.
3. **No new attention kind** (it would break a robustness file). The existing backup_old line carries the problem and its reason.
4. **Keychain refused** uses the existing code ERR_KEYSTORE_DENIED. It already has ur and en words telling the user what to do. No new ERR_BACKUP_KEYCHAIN.
5. **Other changes:**
   - `BackupStatus` adds cloud_behind_hours.
   - `BackupRow` last_reason and last_code are typed codes, never English text.
   - The restore generation lives in the backup state file, not in the books, so a restore keeps every setting exact (FR-20.11).
   - After a restore, no copy is made until there is a new entry.
6. **Colours of a failure:**
   - No internet (or a temporary cloud error): amber, with the reason and an attention line. It turns red after 24 hours (FR-20.6, NFR-BAK-10).
   - A failure the user must fix turns **red at once**, with its reason and an attention line: Keychain refused, no backup key, disk full, wrong or expired cloud keys, the bucket missing. It is still retried every 10 minutes.
7. **The event `backup_state_changed`** carries the new BackupStatus. It is emitted on upload success or failure, a new queue entry, the end of a run, a restore, and after each entry save, so amber shows at once.

## 13. Backend hand-off (T2, 29-11-2026)

**Checks:**
- fmt passes. Clippy on the whole workspace passes.
- backup: 157 passed and 0 failed, including every existing robustness backup file.
- app, reports, db, golden_day and the dashboard and attention targets: 792 passed. golden_day: 176/176.
- plan104 covers Sections 6 to 10, every Section 9 rule and the new-laptop end-to-end test.
- gen:types passes.

**The 01:14 cause** was found in the code: retried uploads wrote no log row. It was not checked on Umar's data.

**Behaviour:**
- After a restore, no copy is made until there is a new entry or a backup now.
- While a day's newer copy waits to upload, the list shows two rows for that day.

**Test changes:**
- The colour test in faults.rs now follows v1.62.
- robustness_security has the command `backup_retry_now`.

**Next:** the robustness fault test of the backup (Umar approved it on 29-11). Then the frontend's T3, and the lead commits.

## 14. Frontend hand-off (T3, 29-11-2026)

**What is built:**
- The status bar reads "کلاؤڈ بیک اپ: 28-11-2026 تک ✓ (رات 1:08)". It is green when uploaded, amber while waiting or with new entries, and red when failed or old, each with its reason.
- The catch-up message shows while the catch-up runs.
- The backup screen has a Day column. A waiting row shows its tries, the reason and a retry button, and there is a warning when a day has two copies.
- The bell and dashboard lines give the reason.
- The live event updates everything, with the 60 s poll kept as a safety net.
- The first-screen restore shows the newest day first.

**Checks:** the affected tests pass, 2,381 of 2,381. i18n, typecheck, lint and prettier pass.

**Lead decision:** the ERR_KEYSTORE_DENIED advice depends on the platform, through a Fluent selector. The Mac wording stays, and Windows names the Credential Manager.

**Still to check (LOCAL-ONLY):** Windows, and the real app with a real cloud.

## 15. Robustness fault test: FAIL, 7 major and 5 minor (29-11-2026)

No saved entry was lost from the live books in any test. But cloud copies could be missed, hidden or deleted. robustness added 3 test files (35 + 17 tests); 18 of them fail until the fixes land. All findings go to backend, in this order: 2, 3, 1, 4 with 5, 6, 7, then the minor ones.

**Findings:**
1. The S3 adapter files every upload error as offline. Wrong keys, an expired token and a missing bucket must be red at once.
2. A catch-up that fails after its snapshot deletes that snapshot, so the missed day is lost. Keep it until a copy is queued.
3. A closing-time copy that fails before it is queued is never retried, because the local copy that worked marked the day as done.
4. A wrong future date, once put right, stops the automatic copies, because a stored time later than now never counts as due. A stored time later than now must count as due.
5. After an upload made with a wrong date, the status and the new-laptop list show the stale copy. Order by the high-water mark and confirmed upload, not by the stamp or the name.
6. **Lead decision (the spec contradicted itself):** a newer restore generation must NOT replace on its own.
   - The label carries the chain hash of its high-water journal entry and audit row.
   - A new copy may replace a cloud copy only when its books contain both rows with the same hashes, so it holds everything the old copy held.
   - Otherwise both copies are kept, the day shows a conflict warning, and the event is logged. This applies after a restore and on a new laptop alike.
   - This replaces the "or a newer generation" sentence of Section 9 rule 1.
7. A race: a save can slip in while the catch-up is still deciding. Return "due" on WouldBlock.
8. (minor) An older waiting upload clears a failure that is still there.
9. (minor) An offline retry hides a full disk.
10. (minor) One damaged waiting copy blocks every copy behind it. Skip it, mark it, and send the others.
11. (minor) **Lead decision:**
   - A copy's day may never be earlier than the newest entry date in its books. If the clock says earlier, label the copy with that entry date, warn that the clock is behind, and log it (NFR-REL-11).
   - It never replaces an earlier day's copy.
12. (minor) bikri_cancel, vouchers_cancel and accounts_save with an opening use `run`, not `run_save`, so they skip missed_copy_first. Switch them, and every other command that posts.

**What held:**
- network cuts at every step;
- 16 kill points;
- a real disk-full;
- damaged copies;
- bad .mbk files;
- failed listings;
- retention over 800 days;
- the old laptop turning up again;
- restore during a catch-up;
- late entries;
- the offline colours;
- TZ=UTC and New York.

**Correction to decision #11 (lead, after robustness's note, 29-11-2026):** the clock counts as behind only when the newest entry date in the books is later than the Pakistan **calendar** date now, not the shop day. No entry can be saved with a date after the calendar today, so only then is the clock wrong. In that case, label the copy with the entry date, warn and log. Otherwise the 05:00 shop-day rule stays: a copy at 01:08 on 11-10, after an after-hours entry dated 11-10, is still the 10-10 copy. A guard test covers this case.

### 15.1 Contract addition (lead, 29-11-2026)

`BackupStatus.clock_behind: boolean` (backend, finding fix). It is true only when the newest data change was saved (data_at, UTC) later than now (Section 15.3 #1, which replaces the entry-date rule of decision #11). The frontend shows the clock-behind warning from this field and works out nothing itself. Agreed by backend and frontend.

### 15.2 Frontend hand-off of the finding fixes (29-11-2026)

- clock_behind: an amber line above the status bar on every screen, and a longer note on the backup screen.
- A damaged waiting copy (ERR_BACKUP_CHECK_FAILED) shows as skipped, with no try-again button.
- Restore on a new laptop: a note names the days with two copies and says to choose by time.
- At 1024 in English only the backup words wrap; the status bar no longer breaks.
- Checks: 9 backup and restore test files 255/255, i18n:check, typecheck, lint and prettier pass. Screenshots in Urdu and English at 1024 and 1366, with no sideways scroll.
- After the StatusBar change: app-shell, app-layout, day and urdu-in-english, 4 files, 168/168 pass.
- LOCAL-ONLY: Windows, and the real app with a real cloud.

### 15.3 Robustness recheck (29-11-2026): FAIL, 4 new findings; all 12 earlier findings fixed

Lead decisions:
1. [BLOCKER] Decision #11 is replaced. "Clock behind" means the newest data change (its saved time, data_at, UTC) is later than now. An entry's business date never makes the clock count as behind. While the clock is behind, a copy takes the shop day of that newest change. A same-day copy is never replaced when the new books hold a change saved after that day and the old copy holds none. Example: a save made while the clock showed 2027 does not stop the copies of 11, 12 and 13 once the clock is right.
2. [MAJOR] The cloud list for a new laptop is ordered by the time of the newest change inside each copy (label data_at), newest first. Restore count is not used, because it only means something on one laptop.
3. [MINOR] A waiting copy is damaged only when the file reads in full and its checksum differs. A read error is retried like any other failure.
4. [MINOR] Catch-up keeps one snapshot per missed day with entries, so the day in between still gets its copy.
Tests: the 4 red tests in robustness_plan104.rs. Owner: backend. Then robustness reruns them under the three time zones.
- Lead, 29-11-2026: there is no margin on the 15.3 #1 rule. A save at 01:00 PKT followed by the clock set back to 00:00 is a clock behind (clock_behind true). It is false again once the clock is at 01:00 or later. Robustness changes its 0108 test assert to match. Backend also fixes the catch-up when a wrongly dated future entry is first in line.

### 15.4 Final robustness run (29-11-2026): FAIL, 1 major left

The full set passes in PKT, UTC and New York: 47 fault tests, 17 kill tests and the real full-disk test. One new test fails:
- [MAJOR] A copy uploaded while the date was wrong is offered first on a new laptop, because 15.3 #2 orders by data_at, which comes from the laptop's clock.
- Lead decision: the cloud list groups copies by the label's install_id. Inside one install, copies are ordered by how far the books go (restore count, then audit id, then journal id), as the status already does. data_at only orders the installs against each other, using each install's furthest copy. This replaces 15.3 #2.
- Test: a_copy_uploaded_while_the_date_was_wrong_is_never_offered_first_on_a_new_laptop, plus the two-laptop list test and the_status_and_the_new_laptop_show_the_real_newest_copy_after_a_wrong_date.
- Follow-up (minor, code reading): there is no cap on kept catch-up snapshots, so a fault lasting weeks adds one plain copy per missed day in backups/catchup.
- Backend hand-off of 15.3 (29-11-2026): 4 findings fixed. cargo test -p mandi-backup 221 passed, 0 failed, 6 ignored; plan104 27 passed; fmt and clippy clean. New label field latest_change_day (.json only). restore_new_computer_faults takes 57 to 75 s; the reported hour was Mac sleep. Snapshot cap: kept as is for now (minor follow-up).
- Backend hand-off of 15.4 (29-11-2026): the list is grouped by install_id; data_at orders installs only; a copy with no label ranks last; the first-screen folder list uses the same order. The 3 named tests pass 3/3, plan104 27/27, fmt and clippy clean.

### 15.5 Final verdict (29-11-2026): PASS WITH MINOR
robustness_plan104 48 pass, 0 fail, 1 ignored; kill 17/17; PKT. Follow-ups are in docs/reviews/104-cloud-backup-daily.md.
