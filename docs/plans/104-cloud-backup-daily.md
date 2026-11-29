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
