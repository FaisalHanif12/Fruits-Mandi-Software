### Backup and restore (plan 18, PRD Section 20, NFR-BAK-1 to NFR-BAK-15, NFR-INS-2).
### The screen, the list of copies, the restore, the test restore, the backup key and its wizard
### step, the status bar item, the settings, and the window-close overlay.

## The screen.

# review: pending
backup-title = Backup

# review: pending
backup-help = Copies of your data are made by themselves. Here you can see them, make one now, and get your data back.

# review: pending
backup-load-failed = The state of the backups could not be opened

# review: pending
backup-now = Back up now

# review: pending
backup-now-done = Backup finished

# review: pending
backup-test-now = Test restore

## The state of the backups: the cloud card (plan 111 I3). The status bar says the same state in its own words.

# review: pending
backup-cloud-card-title = Cloud backup

# review: pending
backup-card-uploading = Uploading to the cloud…

# review: pending
backup-card-uploading-help = The copy is made, checked and sent. You can keep working.

# review: pending
backup-card-uploaded = Your entries are safe in the cloud

# review: pending
backup-card-new-entries = New entries are not in the cloud yet

# review: pending
backup-card-new-entries-help = They are sent by themselves at closing time and when the app closes, or press “{ backup-now }”.

# review: pending
backup-card-offline = No internet. The copy uploads by itself when the internet is back.

# review: pending
backup-card-waiting = The copy is waiting to upload. It is sent by itself.

# review: pending
backup-card-failed = The upload to the cloud failed

# review: pending
backup-card-old = The cloud copy is out of date

# review: pending
backup-card-never = There is no copy in the cloud yet

# review: pending
backup-card-off = The cloud copy is switched off

# review: pending
backup-card-off-help = Switch it on in the backup settings below.

# $day: the day the cloud copy is fresh up to. $time: when its upload was confirmed, for example "1:08 am".
# review: pending
backup-card-last = Last upload: up to <num>{ $day }</num> ✓ (<time>{ $time }</time>)

# review: pending
backup-card-last-earlier = Last upload: up to <num>{ $day }</num> (<time>{ $time }</time>)

## The quiet facts of the other places, under the cloud card.

# review: pending
backup-state-local = Last copy on this computer

# review: pending
backup-state-usb = Last copy on the USB drive

# review: pending
backup-state-last-test = Last test restore

# review: pending
backup-state-never = None yet

# review: pending
backup-state-off = Switched off

# review: pending
backup-state-usb-missing = The USB drive is not plugged in

## What "back up now" did.

# review: pending
backup-run-failed = copy failed.

## Places.

# review: pending
backup-kind-local = This computer

# review: pending
backup-kind-usb = USB drive

# review: pending
backup-kind-cloud = Cloud

## The list of copies (PRD FR-20.8).

# review: pending
backup-list-title = Copies

# review: pending
backup-list-label = Backup copies

# review: pending
backup-filter-label = Show copies from

# review: pending
backup-filter-all = All

# review: pending
backup-filter-local = This computer

# review: pending
backup-filter-usb = USB drive

# review: pending
backup-filter-cloud = Cloud

# review: pending
backup-list-failed = The list of copies could not be opened

# review: pending
backup-list-empty = No copies yet

# review: pending
backup-list-empty-help = Press the button to make the first copy now.

# review: pending
backup-list-how = Select a copy and press Enter, or double-click it, to restore it.

# review: pending
backup-restore-selected = Restore selected

# review: pending
backup-test-selected = Test selected

# review: pending
backup-list-cloud-unreachable = The cloud could not be reached, so its copies are not in this list.

# review: pending
backup-col-created = Made on

# review: pending
backup-col-place = Place

# review: pending
backup-col-size = Size

# review: pending
backup-col-status = Check

# review: pending
backup-col-locked = Locked with key

# review: pending
backup-col-name = File

# review: pending
backup-status-good = Good

# review: pending
backup-status-bad = Failed its check

# review: pending
backup-status-unchecked = Not checked yet

# review: pending
backup-locked-yes = Yes

# review: pending
backup-locked-no = No

# $value is a number as text, $unit is one of the units below.
# review: pending
backup-size-value = { $value } { $unit }

# review: pending
backup-size-bytes = bytes

# review: pending
backup-size-kb = KB

# review: pending
backup-size-mb = MB

# review: pending
backup-size-gb = GB

## Restore (PRD FR-20.9).

# review: pending
backup-restore-title = Restore this backup

# review: pending
backup-restore-help = Your books are replaced by the books in this copy. Look at what is in it first.

# review: pending
backup-restore-key-help = This copy is locked with the backup key, and this computer does not have the key. Type the key from your printed sheet.

# review: pending
backup-restore-key-label = Backup key

# review: pending
backup-restore-key-hint = Copy it exactly as printed, with the dashes.

# review: pending
backup-restore-key-continue = Continue

# review: pending
backup-restore-preview-failed = This copy could not be read

# review: pending
backup-restore-made-on = This copy was made on <num>{ $date }</num>.

# review: pending
backup-restore-totals-label = Books in this copy and books now

# review: pending
backup-restore-lost-none = Nothing will be lost: there is nothing newer than this copy.

# $journal, $bikri and $vouchers are the records newer than the copy, as numbers.
# review: pending
backup-restore-lost = Everything entered after this copy will be lost: <num>{ $journal }</num> posted entries, <num>{ $bikri }</num> { -bikri } entries and <num>{ $vouchers }</num> vouchers.

# review: pending
backup-restore-upgrade = This copy is from an older version of the app. It is upgraded by itself after the restore.

# review: pending
backup-restore-safety = Before anything is replaced, a safety copy of your present data is made and checked. You are signed out after the restore and sign in again.

# review: pending
backup-restore-button = Restore

# review: pending
backup-restore-confirm-title = Restore this backup?

# $lost is the number of records newer than the copy; the choice only tells none from some.
# review: pending
backup-restore-confirm-description =
    { $lost ->
        [0] A safety copy of your present data is made first. Then all your books are replaced by the copy made on <num>{ $date }</num>. You are signed out.
       *[other] A safety copy of your present data is made first. Then all your books are replaced by the copy made on <num>{ $date }</num>. These will be lost: <num>{ $journal }</num> posted entries, <num>{ $bikri }</num> { -bikri } entries and <num>{ $vouchers }</num> vouchers. You are signed out.
    }

# review: pending
backup-restored = Restored from the copy of { $date }. Please sign in again.

## The books of a copy next to the books now.

# review: pending
backup-totals-what = Books

# review: pending
backup-totals-in-backup = In this copy

# review: pending
backup-totals-now = Now

# review: pending
backup-totals-restored = Restored test copy

# review: pending
backup-totals-live = Live data

# review: pending
backup-totals-accounts = Accounts

# review: pending
backup-totals-bikri = { -bikri } entries

# review: pending
backup-totals-vouchers = Vouchers

# review: pending
backup-totals-journal = Posted entries

# review: pending
backup-totals-last-entry = Date of the newest entry

# review: pending
backup-totals-debit = Total { -banaam }

# review: pending
backup-totals-credit = Total { -jama }

# review: pending
backup-totals-cash = Cash in hand

# review: pending
backup-totals-none = None

## Test restore (PRD NFR-BAK-11).

# review: pending
backup-test-title = Test restore

# review: pending
backup-test-help = The copy is restored into a separate place and checked. Your real data is not touched.

# review: pending
backup-test-running = Restoring the copy into a test place and checking it. Please wait.

# review: pending
backup-test-again = Test again

# review: pending
backup-test-failed = The test restore could not run

# review: pending
backup-test-close = Close

# review: pending
backup-test-ok = This copy is good. It restores correctly and its books balance.

# review: pending
backup-test-not-ok = This copy failed a check. Do not rely on it. Make a new copy now.

# review: pending
backup-test-totals-label = Books in the test copy and live books

# review: pending
backup-check-opens = The copy opens

# review: pending
backup-check-checksum = The copy is not damaged

# review: pending
backup-check-integrity = The data file is sound

# review: pending
backup-check-counts = The number of records is right

# review: pending
backup-check-balanced = The books balance

# review: pending
backup-check-chains = The books were not changed outside the app

# review: pending
backup-check-passed = Passed

# review: pending
backup-check-failed = Failed

## The backup key (PRD FR-20.10, NFR-BAK-7).

# review: pending
backup-key-title = Backup key

# review: pending
backup-key-help = This key locks the copies on the USB drive and in the cloud. Without it nobody can open them, not even us. It is shown only once. Print it and keep it in a safe place, away from this computer.

# review: pending
backup-key-failed = The backup key could not be made

# review: pending
backup-key-already = A backup key is in use already, so a new one cannot be made. The key is not shown again.

# review: pending
backup-key-continue = Continue

# review: pending
backup-key-made-on = Made on <num>{ $date }</num>

# review: pending
backup-key-printed = I have printed the key and put it in a safe place

# review: pending
backup-key-print = Print

# review: pending
backup-key-type-label = Type the key from the printed sheet

# review: pending
backup-key-type-hint = This proves that you have the key. Copy it exactly as printed, with the dashes.

# review: pending
backup-key-confirm = Confirm the key

# review: pending
backup-key-confirmed = The backup key is confirmed.

# review: pending
backup-key-later = Do this later

# review: pending
backup-key-later-help = The key is not kept if you leave now. You can make a new one on the Backup screen.

# review: pending
backup-key-sheet-title = Backup key

# review: pending
backup-key-sheet-note = Keep this sheet in a safe place, away from the computer. Anyone who has this key can open the copies of your data. If it is lost, the copies on the USB drive and in the cloud cannot be opened.

# review: pending
backup-key-make = Make the backup key

# review: pending
backup-key-missing = There is no backup key yet. Without it, copies cannot be locked and sent to the USB drive or the cloud.

# review: pending
backup-key-confirm-due = You made the backup key more than 7 days ago and have not confirmed it. Type it from your printed sheet.

# review: pending
backup-key-unconfirmed = You have not confirmed the backup key yet. Type it from your printed sheet to prove that you have it.

# review: pending
backup-key-lost = I lost the printed sheet

# review: pending
backup-key-lost-help = A new key can be made only while no copy on the USB drive or in the cloud is locked with the old one.

# review: pending
backup-key-reveal-button = See the key again

# review: pending
backup-key-reveal-title = See the backup key again

# review: pending
backup-key-reveal-help = The printed sheet is lost? Type your password and your { -dastakhat }. The key is shown on this screen only until you close this box.

# review: pending
backup-key-reveal-password = Your password

# review: pending
backup-key-reveal-sign = Your { -dastakhat }

# review: pending
backup-key-reveal-show = Show the key

# review: pending
backup-key-reveal-wrong-password = The password is wrong. Tries left: { $tries_left }

# review: pending
backup-key-reveal-shown = This is your backup key. Print it and keep the sheet in a safe place, away from this computer. It leaves the screen when you close this box.

# review: pending
backup-key-reveal-close = Close

# review: pending
backup-key-reveal-idle = The backup key is set. If you lost the printed sheet, you can see the key again.

# review: pending
backup-wizard-step-key = Backup key

# review: pending
backup-wizard-key-title = Print the backup key and keep it safe

## The status bar (PRD FR-5.5, NFR-BAK-10).

# review: pending
backup-bar-check-failed = A backup failed its check

# review: pending
backup-bar-unknown = Backup: state unknown

## The state of the cloud copy (PRD FR-20.3, FR-20.6, plan 104). The status bar and the backup screen say the same words.

# $day: the day the cloud copy is fresh up to. $time: when its upload was confirmed, for example "1:08 am".
# review: pending
backup-cloud-fresh = up to <num>{ $day }</num> ✓ (<time>{ $time }</time>)

# review: pending
backup-cloud-fresh-undated = up to date ✓

# review: pending
backup-cloud-uploading = uploading…

# review: pending
backup-cloud-waiting = upload waiting

# review: pending
backup-cloud-new-entries = new entries not backed up yet

# review: pending
backup-cloud-failed = failed

# review: pending
backup-cloud-old = out of date, only up to <num>{ $day }</num>

# review: pending
backup-cloud-never = no cloud copy yet

# The reason, after the state.
# review: pending
backup-cloud-reason = ({ $reason })

# review: pending
backup-bar-cloud = Cloud backup: <state></state>

# review: pending
backup-problem-offline = No internet

# review: pending
backup-problem-refused = The cloud keys are wrong or expired

# review: pending
backup-problem-not-found = The cloud bucket was not found

# review: pending
backup-problem-not-set-up = The cloud settings are not complete

# review: pending
backup-problem-cloud = The copy did not reach the cloud

# review: pending
backup-problem-no-key = No backup key yet

# review: pending
backup-problem-keychain = Access to the saved key was refused

# review: pending
backup-problem-disk-full = The disk is full

# review: pending
backup-problem-check = The copy failed its check

# A waiting copy whose file is damaged: it is not sent.
# review: pending
backup-waiting-damaged = Damaged file, skipped. It goes once a later upload holds its data.

# review: pending
backup-problem-local = The copy on this computer was not made

# review: pending
backup-problem-usb = The USB drive copy was not made

# review: pending
backup-problem-other = The backup had a problem

## The copy of an earlier day, before the first save of today.

# review: pending
backup-catch-up = Making the previous day's backup

# review: pending
backup-catch-up-help = The entry is saved by itself right after.

# review: pending
backup-catch-up-failed = The previous day's backup could not be made. The entry is being saved, and the copy will be tried again.

# $days: the days with two copies kept.
# review: pending
backup-state-conflict = The cloud keeps two copies for these days: <num>{ $days }</num>. Either one can be restored or tested.

# The newest change in the books was saved later than the clock shows now, so the computer's clock is
# behind (NFR-REL-11, plan 104 Section 15.3).
# review: pending
backup-clock-behind-short = The computer's clock is behind. Please set the date and time.

# review: pending
backup-clock-behind = The computer's clock is behind: the last change in the books was saved at a later time than the clock shows now. Please set the date and time. Until then, a copy takes the day of that change.

# review: pending
backup-col-day = Day

# review: pending
backup-col-waiting = Waiting

# review: pending
backup-retry = Try again

# review: pending
backup-status-uploading = Uploading now

# review: pending
backup-status-waiting = Waiting to upload

# review: pending
backup-status-conflict = Two copies

# $count: the tries so far.
# review: pending
backup-waiting-tries = { $count ->
    [0] Not tried yet
    [one] { $count } try
   *[other] { $count } tries
}

## The copy at exit (PRD FR-20.3).

# review: pending
backup-exit-title = Saving a backup before closing

# review: pending
backup-exit-help = The app closes by itself as soon as the backup is done. Please wait.

## Settings (PRD FR-20.2 to FR-20.4, Section 21).

# review: pending
backup-set-title = Backup settings

# review: pending
backup-settings-failed = The backup settings could not be opened

# review: pending
backup-settings-saved = Backup settings saved

# review: pending
backup-set-local-dir = Folder for the copies on this computer

# review: pending
backup-set-local-dir-hint = Leave it empty to use <code>{ $folder }</code>. Use a full path. A folder on a second disk keeps your copies if this disk fails.

# review: pending
backup-set-closing-time = Daily copy time

# review: pending
backup-set-closing-time-hint = Hours and minutes, for example 21:00. The USB and cloud copies are made at this time every day.

# review: pending
backup-set-usb-on = Make a copy on a USB drive

# review: pending
backup-set-usb-folder = Folder on the USB drive

# review: pending
backup-set-usb-folder-hint = The full path, for example E:\MandiBackup

# review: pending
backup-set-cloud-on = Make a copy in the cloud

# review: pending
backup-set-endpoint = Cloud address

# review: pending
backup-set-endpoint-hint = For example https://your-account.r2.cloudflarestorage.com

# The fix under a cloud address that has a path after the host (ERR_BACKUP_CLOUD_ADDRESS_PATH).
# review: pending
backup-fix-address-path = Remove the path
# review: pending
backup-fix-address-bucket = The bucket name { $bucket } goes into the bucket box.
# review: pending
backup-set-bucket = Bucket name

# review: pending
backup-set-region = Region

# review: pending
backup-set-region-hint = Cloudflare R2 uses auto.

# review: pending
backup-set-prefix = Folder inside the bucket

# review: pending
backup-set-prefix-hint = A name for all the copies of this shop, for example mandi.

# review: pending
backup-set-key-id = Cloud access key

# review: pending
backup-set-secret = Cloud secret key

# review: pending
backup-set-key-stored = A key is stored. Type a new one to replace it.

# review: pending
backup-set-key-none = No key is stored.

# review: pending
backup-set-key-will-remove = The stored key will be removed when you save.

# review: pending
backup-set-key-remove = Remove the stored key

## Another shop's copies in the same cloud place, before new cloud details are saved (plan 105).

# review: pending
backup-other-shop-title = A previous shop's backup is already here

# $count: for the plural. $days: the number of days with a copy, as digits. $day: the newest of them.
# review: pending
backup-other-shop-found =
    { $count ->
        [one] A copy of <num>{ $days }</num> day, the newest from <num>{ $day }</num>.
       *[other] Copies of <num>{ $days }</num> days, the newest from <num>{ $day }</num>.
    }

# Copies with no readable label: whose they are cannot be told (plan 105 Section 4.5).
# review: pending
backup-other-shop-unlabelled = This place has old copies whose shop cannot be told.

# review: pending
backup-other-shop-unlabelled-title = This place has old copies whose shop cannot be told

# review: pending
backup-other-shop-help = If this is your own shop's data, bring it back. If you carry on, these copies are not deleted.

# review: pending
backup-other-shop-restore = Bring back that data

# review: pending
backup-other-shop-other-bucket = Use a different bucket

# review: pending
backup-other-shop-carry-on = Carry on, the old copies stay

# Asked to pick the copy to bring back, from the cloud list (plan 105).
# review: pending
backup-list-pick = Pick the copy to bring back in the list below, then press “{ backup-restore-selected }”.

## The previous shop's and old copies in the list (plan 105 4.10).

# review: pending
backup-show-other-shops = Show the previous shop's and old copies

# $count: for the plural. $copies: the number of copies left out, as digits.
# review: pending
backup-hidden-others =
    { $count ->
        [one] <num>{ $copies }</num> copy of the previous shop or an old copy is hidden.
       *[other] <num>{ $copies }</num> copies of the previous shop or old copies are hidden.
    }

# review: pending
backup-row-shop-other = Previous shop

# review: pending
backup-row-shop-unknown = Old copy
