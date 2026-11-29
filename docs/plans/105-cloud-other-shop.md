# Plan 105: another shop's copies in the same cloud bucket

Umar, 30-11-2026: "yes go ahead with both fixes".

## 1. Goal

A new shop can be given the cloud details (bucket and keys) of an older shop. Today the cloud clean-up counts every copy in the bucket, so after about 30 days the new shop's copies push out the old shop's copies, and the old shop's data can disappear. Two fixes:

1. The clean-up only ever deletes copies made by this same shop. Another shop's copies are never deleted.
2. When cloud details are saved and the bucket already holds another shop's copies, the app warns and offers: bring back that data, use a different bucket, or carry on (old copies are kept).

## 2. Requirements

- PRD FR-20.3 (one cloud copy a day, retention), FR-20.11 (restore on a new computer), NFR-BAK-8 (retention), NFR-BAK-15.
- Plan 104 rules stay: same-day replace only when the new copy holds the old one; a day never loses its only copy.
- PRD change after the build: FR-20.3 gets one line (the clean-up never deletes another shop's copies; the warning on save). Lead writes it, v1.64.

## 3. Worked example

Bucket holds the old shop A: copies for 01-10 to 30-11 (61 days), install id `A`. A new shop B is set up on 01-12 with the same bucket. B makes one copy a day.

- On 15-01 B has 46 days of copies. Today's rule would keep only the 30 newest days of the whole bucket, all of B, and delete A's daily copies. New rule: B's clean-up looks only at B's copies (keeps B's 30 newest days, months, years). A's 61 copies are all still there.
- On saving the bucket on 01-12, B sees: "اس جگہ پچھلی دکان کا بیک اپ موجود ہے: 61 دن کی کاپیاں، آخری 30-11-2026".

## 4. Contract

### 4.1 Which shop a copy belongs to

- A copy belongs to this shop when its `.json` label has `install_id` equal to this computer's install id.
- After a restore (first screen or the backup screen) from a copy, this computer takes the **install id of that copy**, so the restored shop goes on as the same shop and its old copies stay its own. (Backend: check what happens today and fix it if the install id changes on restore.)
- A copy with no label, or a label that cannot be read now, is never deleted by the clean-up. (Same-day replace keeps its plan 104 rules.)

### 4.2 Clean-up (backend only, `retention.rs`, `daily.rs::prune_cloud`)

- `cloud_delete` runs only over this shop's copies. Another shop's copies are not in the list it is given and are never deleted.
- Same-day replace (plan 104) also only considers this shop's copies.
- Restore listings are unchanged: they still show every shop's copies, grouped by install (plan 104 15.4).

### 4.3 New command `backup_cloud_check`

Read-only. Called by the backup settings screen before it saves new cloud details.

- Input `BackupCloudCheckInput`: the same cloud fields as `BackupSettingsInput` (address, bucket, key id, secret). A secret left empty means "the saved one".
- Output `BackupCloudCheck`:
  - `other_shop_days: number` (count of shop days with copies of another install; 0 = nothing to warn about)
  - `other_shop_newest_day: string | null` (YYYY-MM-DD, the newest such day)
  - `other_shop_newest_at: string | null` (UTC time of that copy)
  - `unlabelled_copies: number` (copies with no readable label)
- Errors: the existing cloud errors of `backup_settings_set` (cannot reach, wrong keys, no bucket), each on the field it already points to.
- It writes nothing and changes no setting.

### 4.4 Screen (frontend, backup settings)

- On save of cloud details: call `backup_cloud_check` first. If `other_shop_days` is 0, save as today.
- If above 0, a box: "اس جگہ پچھلی دکان کا بیک اپ موجود ہے" with the days and the newest date, and three buttons:
  1. "پچھلا ڈیٹا واپس لائیں" (Bring back that data): opens the restore on the backup screen with these cloud details.
  2. "دوسری جگہ استعمال کریں" (Use a different bucket): closes the box, nothing saved, focus on the bucket field.
  3. "جاری رکھیں، پرانی کاپیاں محفوظ رہیں گی" (Carry on, the old copies stay): saves.
- Words in both languages through Fluent; focus starts on button 2. Keyboard and both directions as every box.

### 4.5 Lead decisions after the robustness pre-read (30-11-2026)

These replace anything above that says otherwise.

1. **A copy with no label.** Same-day replace and the clean-up delete a bundle with no `.json` only when this computer uploaded that exact name (a name it keeps in its own queue or state). Any other copy with no label is never deleted. A copy with an unreadable label is never deleted.
2. **The readable pack.** Its cloud path gets the install id: `pack/<install_id>/<day>/<file>.age`, so two shops on one bucket never overwrite each other's pack. Old pack paths are left as they are.
3. **Two live computers with one install id** (a trial laptop, or "bring back that data" while the old shop still works). The clean-up deletes a copy only when it has this install id **and** this computer's books hold its newest rows (`holds_rows`, as in plan 104). Retention past 30 days follows the same check: a day goes as a whole only if every copy in it passes. Cost: a branch left behind after a restore stays in the cloud for ever. Safety first.
4. **The check.** The box of 4.4 also shows when `unlabelled_copies > 0` (old copies whose shop cannot be told, for example those made before plan 104). Its text then says "اس جگہ پرانی کاپیاں موجود ہیں جن کی دکان معلوم نہیں". If labels cannot be read now (cloud error part way), `backup_cloud_check` returns the cloud error, never 0.

### 4.6 More decisions (30-11-2026)

1. **4.5 item 3 is an extra condition.** For same-day replace, both must hold: the copy being sent holds the old copy's rows (plan 104), and this computer's live books hold them. The live-books check never replaces the plan 104 check. Test: plan 104 `a_waiting_copy_is_never_dropped_for_books_that_do_not_hold_it` still passes.
2. **"Bring back that data" saves the cloud details first,** because `backup_restore` reads the saved settings. It then opens the restore box on the other shop's newest copy, which asks for the printed key. Saving is safe: the clean-up never deletes the other shop's copies.
3. **Contract addition:** `BackupCloudCheck.other_shop_newest_name: string | null`, the cloud name of the other shop's newest copy, so the restore box can open on it.

### 4.7 Wrong details and the label (30-11-2026)

1. **The right key typed loosely is accepted.** `BackupKey::parse` takes the right key in any case and with or without spaces and dashes, so the Owner can type it from paper. That stays. A wrong key (another key, a letter changed, added or missing, empty) is always refused, however it is typed.
2. **The install id travels inside the locked copy.** Backend puts `install_id` and the other label fields inside the `.mbk` (the encrypted part). A restore takes the install id from there only, and refuses a copy whose `.json` disagrees with it. Copies made before this have none inside: then the `.json` id is used, or a new id when there is no `.json` (for example a single `.mbk` file from a USB). Backend says which in the HANDOFF.
3. **Only unlabelled copies found:** button 1 saves the details, shows the cloud copies in the list and asks the Owner to pick one and press Restore.

### 4.8 Backend points (30-11-2026)

1. **Shop id and computer id.** `install_id` is the shop identity, taken over on restore (4.1, 4.7). A new label field `computer_id` (in the `.json` only, never taken over) is what the plan 104 15.4 list groups by. Old labels use `install_id` for both. No binding or migration change.
2. **Unlabelled copies stay.** 4.1 wins over `robustness_plan104::two_years_of_history_keep_exactly_30_days...`: robustness changes that test to plant labelled copies (or to expect unlabelled ones to stay). Same-day replace keeps the 4.5 item 1 rule for unlabelled copies.
3. **Two computers with one shop id: yes, guarded** (this is 4.5 item 3). The clean-up deletes a copy of another `computer_id` only if the copy just sent holds its rows (hash check), retention included. Only copies a restore left behind stay for ever.
4. **Errors of `backup_cloud_check`:** `ERR_BACKUP_CLOUD_FAILED {reason}`: offline on `cloud_endpoint`; refused on `cloud_access_key_id` and `cloud_secret_access_key`; not_found on `cloud_bucket`. No saved secret and none typed: `ERR_REQUIRED` on that field. Field checks as Save.

### 4.9 Where the shop id lives (30-11-2026)

The shop id (`install_id`) is kept **in the books** (a system settings key, for example `backup_shop_id`, written once, no new table), so it travels inside every copy and survives a lost or damaged `backup_state.json`. A restore brings it back with the books. Books that do not have it yet take it once from the state file, else from a label in the outbox or the local backups folder, else a new id, and keep it. The `computer_id` stays in the state file; if that file is lost a new computer id is made, which only changes the list grouping (the clean-up still deletes such copies only when the books hold their rows, 4.8 item 3). `killed_with_the_state_file_half_written` keeps its expectation of 1 copy for the day. Details agreed with backend: `backup_shop_id` writes no audit row (an internal system note, written once, like `journal_head`); a restore writes nothing into the books but sets the id in the state file, and books without the key take it at the next copy; a restore of a plain local `.db` keeps the current shop id. A `.json` that disagrees with the locked copy gives `ERR_BACKUP_LABEL_MISMATCH`.

### 4.10 The backup screen shows only this shop's copies (Umar, 30-11-2026: "yes go")

A new shop is only for the new shop. Its books always start empty; cloud details never bring old data in by themselves.

- **Contract:** each cloud row of `backup_list` gets `shop: "this" | "other" | "unknown"` (`this` = the label's shop id equals ours; `other` = another shop id; `unknown` = no readable label, for example copies made before plan 104). Local and USB rows are always `this`.
- **Screen:** the backup screen lists only `this` rows by default. A switch "پچھلی دکان کی اور پرانی کاپیاں دکھائیں" (Show the previous shop's and old copies), off by default and not remembered, shows the `other` and `unknown` rows too, each marked "پچھلی دکان" or "پرانی کاپی". When the switch is off and such rows exist, one line says how many are hidden.
- The "bring back that data" button of 4.4 turns the switch on and opens the restore box on the other shop's newest copy.
- **Paging (agreed by frontend and backend):** `backup_list` takes a filter `show_other_shops: boolean` (default false) and returns, with the page, `hidden_other_count: number` (rows left out by the filter). The filter and the count are done in the backend, because the list loads page by page (FR-19.11).
- The `shop` mark is a screen label only, read from the `.json` shop id, with no hash check, so our own copies left on a branch after a restore stay `this`. A tampered `.json` can change the label, but not what matters: its restore is refused (4.7) and the clean-up never deletes on its strength (4.8 item 3). A keyed signature on the label is out of scope.
- Restoring any copy still needs that copy's printed key. The first-screen restore list (a computer with no shop) is unchanged: it shows every copy.

## 5. Tasks

| # | Task | Owner | Blocked by |
|---|---|---|---|
| T1 | Contract types and `backup_cloud_check` stub, `pnpm gen:types` | backend | |
| T2 | Clean-up by install id, install id after restore, the check command, tests (incl. the worked example) | backend | T1 |
| T3 | Warning box on the backup settings save, tests ur and en | frontend | T1 |
| T4 | Robustness: two installs in one bucket, 60+ days, restore, labels missing or unreadable, cloud errors | robustness | T2 |
| T5 | Lead check, PRD line, commit and push | lead | T2, T3, T4 |

## 6. Acceptance

- Two installs in one bucket: after 60 days of B's copies, every copy of A is still in the bucket. B's own copies follow 30 days, 12 months, 1 a year.
- A restore of A on a new computer: the new computer's copies are A's copies; A's old copies are pruned by the normal rule, not kept forever as "another shop".
- No copy with a missing or unreadable label is deleted by the clean-up.
- Saving cloud details of a bucket with another shop's copies shows the box; each of the three buttons does what 4.4 says.
- Wrong details never work (Umar, 30-11-2026): a wrong backup key (one letter off, the other shop's key, empty, extra spaces inside) refuses the restore on the first screen and on the backup screen, with a clear message, and changes nothing (no books replaced, no install id taken, no settings saved). Wrong cloud address, bucket, key id or secret refuses the check with the error on its field; the screen saves only after the check passes, so nothing is saved (`backup_settings_set` itself does not call the cloud and refuses only a badly formed address; robustness T4 minor, accepted 30-11-2026). A tampered or cut-off copy is refused the same way.
- Plan 104 tests (plan104, robustness_plan104) still pass. Golden tests unchanged.

## 7. Out of scope

- Deleting another shop's copies on request.
- A separate folder per shop inside the bucket.

## 8. Open questions

None.
