### Restore on a new computer, from the first screen (plan 56, PRD FR-20.11, NFR-INS-2, NFR-INS-6).
### The first screen of a new install, the restore pages, and the reminders after the first sign-in.
### Words of Settings, Backup (the cloud fields, the checks) are reused from backup.ftl.

# review: pending
restore-start-title = Welcome

# review: pending
restore-start-help = Is this a new shop, or a new computer for a shop that already has its books?

# review: pending
restore-start-failed-title = Your data could not be brought back

# review: pending
restore-start-failed-help = Nothing was changed on this computer. You can try again.

# review: pending
restore-start-new-title = Start a new shop

# review: pending
restore-start-new-help = Type the name of the shop, the Owner and the partners. It takes about five minutes.

# review: pending
restore-start-restore-title = Bring back my data

# review: pending
restore-start-restore-help = Get all your books back, exactly as they were, from a copy in the cloud or on a USB drive. You need your printed backup key.

# review: pending
restore-title = Bring back my data

# review: pending
restore-steps = Steps to bring back your data

# review: pending
restore-step-where = Where is the copy

# review: pending
restore-step-copy = Copy and key

# review: pending
restore-step-check = Check

# review: pending
restore-step-restore = Restore

# review: pending
restore-where-title = Where is your backup copy?

# review: pending
restore-where-help = Choose the cloud, a USB drive or folder, or one backup file.

# review: pending
restore-where-group = Place of the copy

# review: pending
restore-where-cloud = Cloud

# review: pending
restore-where-folder = USB drive or folder

# review: pending
restore-where-file = A backup file

# review: pending
restore-where-folder-path = USB drive or folder

# review: pending
restore-where-folder-path-hint = The full path of the folder that holds your copies, for example E:\MandiBackup

# review: pending
restore-where-file-path = Backup file

# review: pending
restore-where-file-path-hint = The full path of the file, for example E:\MandiBackup\mandi-20261010.mbk

# review: pending
restore-where-choose-file = Choose a file

# review: pending
restore-where-choose-folder = Choose a folder

# review: pending
restore-where-file-type = Backup copy

# review: pending
restore-where-finding = Looking for your copies. Please wait.

# review: pending
restore-where-find = Find my copies

# review: pending
restore-where-endpoint-https = The cloud address must start with https://, for example https://your-account.r2.cloudflarestorage.com.

# review: pending
restore-copy-title = Choose the copy

# $days: the days with two copies kept.
# review: pending
restore-copy-conflict = Two copies are kept for these days: <num>{ $days }</num>. Choose one by its time. Its totals are shown before anything is restored.

# review: pending
restore-copy-help =
    { $count ->
        [one] One copy was found.
       *[other] <num>{ $count }</num> copies were found.
    } The newest is chosen. For an older one, move to another row with the arrow keys.

# review: pending
restore-copy-list-label = Copies found

# review: pending
restore-col-newest = Newest

# review: pending
restore-newest = Newest

# review: pending
restore-copy-chosen = Chosen copy: <num>{ $date }</num>

# review: pending
restore-key-hint = Type the key from your printed sheet, with the dashes. It shows as dots. Press the eye to check what you typed.

# review: pending
restore-copy-checking = Opening the copy and checking it. Please wait.

# review: pending
restore-copy-check = Check this copy

# review: pending
restore-copy-empty = No copy was found here

# review: pending
restore-copy-empty-help = Check the place and try again. You can go back and change it.

# review: pending
restore-copy-change-place = Change the place

# review: pending
restore-check-title = This is what is in the copy

# review: pending
restore-check-ok = The copy is good. Every check passed.

# review: pending
restore-check-bad = This copy failed a check. Do not restore it. Go back and choose another copy.

# review: pending
restore-check-list-label = Checks of the copy

# review: pending
restore-check-missing = The copy has not been checked yet

# review: pending
restore-check-missing-help = Your books cannot be restored before the copy is checked.

# review: pending
restore-totals-label = Books in this copy

# review: pending
restore-confirm-title = Put these books on this computer?

# review: pending
restore-confirm-description = All the books of the copy of <num>{ $date }</num> will be put on this computer. This computer has no books yet, so nothing is replaced. It takes a few minutes. Do not close the app meanwhile.

# review: pending
restore-running-title = Bringing back your books

# review: pending
restore-running-help = This can take a few minutes. Please do not close the app or switch off the computer.

# review: pending
restore-progress-label = Progress of this step

# review: pending
restore-stage-downloading = Getting the copy

# review: pending
restore-stage-decrypting = Unlocking the copy with your key

# review: pending
restore-stage-checking = Checking the copy and the books in it

# review: pending
restore-stage-putting-in-place = Putting your books in place

# review: pending
restore-stage-upgrading = Bringing your books up to this version

# review: pending
restore-stage-keys = Keeping the keys on this computer

# review: pending
restore-stage-search-index = Getting search ready

# review: pending
restore-stage-done = Done

# review: pending
restore-done-title = Your books are back

# review: pending
restore-done-help = The books of <num>{ $date }</num> are now on this computer.

# review: pending
restore-done-signin-help = Now sign in with your old user name and password. If you forgot the password, use your printed recovery code on the sign-in page.

# review: pending
restore-done-notes-title = After you sign in

# review: pending
restore-done-note-backup = Make a new backup right away, so this computer has its own first copy.

# review: pending
restore-done-note-cloud-keys = The cloud keys do not come from a file or a folder. Type them again in Backup, Settings, so the daily copy goes to the cloud.

# review: pending
restore-done-note-openrouter = The OpenRouter key does not travel in a copy. Type it again in Settings.

# review: pending
restore-done-signin = Go to sign in

# review: pending
restore-after-title = Things to do now

# review: pending
restore-after-help = Your books are back. Please do these now, so nothing is missed later.

# review: pending
restore-after-backup = Make a new backup

# review: pending
restore-after-cloud-keys = Type the cloud keys in Backup

# review: pending
restore-after-openrouter = Type the OpenRouter key in Settings

# review: pending
restore-after-close = Close

