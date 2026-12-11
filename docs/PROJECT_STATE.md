# eCommander project state

Reviewed against current source, manifests and Git diff on 2026-12-06. Source and diff are authoritative; headless tests do not establish working native UI behavior.

## Per-destination write waiting (2026-12-11)

Implemented the owner's design: immediately started jobs and named-list jobs share queue-local
TargetWrites leases. Copy/Move claims each destination before resolve can inspect a live final
file or .ecpart, and holds it through publication, target sync and move-source removal. A job
whose third file overlaps finishes its first two, waits at its third, then continues after the
owner releases it. Following files remain in order; unrelated active jobs are unaffected.
This does not move jobs between queue lists or change existing per-backend scheduling.

Progress::waiting_for_target is optional/defaulted for compatibility. Progress and Queue show
Waiting for destination; this is a running/paused job with a target wait, not a user question.
Waiting publishes no transfer speed/ETA, does not time out like stalled disk I/O, and does not
lock the main window. Cancel drops a waiting reservation without touching the owner's output.
An active reservation remains held through its cleanup. Eligible overlapping waiters are FIFO;
paused/cancelled waiters yield. Dropping a ticket releases it on all exits.

Typed/automatic conflict renames release the previous reservation and acquire/recheck the new
path before asking or writing; existing-target rename-aside also claims its new name. Same-job
nested claims can finish ahead of a subtree waiter blocked by that job's original reservation,
avoiding a dependency cycle. Local parent canonicalization (bounded and best effort), lexical
normalization and backend case sensitivity identify target aliases within the same queue.

Whole-directory fast moves lease a subtree only for free destinations; existing directories
still merge file by file. Extraction uses the file lease, Pack groups lease their declared
archive output, and rclone owns the selected file/subtree while syncing and reclaims a subtree
for optional metadata cleanup. This is not an OS-wide lock: other applications, auxiliary
checksum/split outputs and individual numbered archive parts are outside these leases.

The native-copy overwrite regression still expected the explicitly withdrawn Created-time
policy. Updated it to assert replacement inode/content/mtime/permissions without restoring
Created-time preservation.

Validation: eight destination-wait integration tests passed, covering a queued job's third
file, cancellation on both sides, pausing a waiter, independent destinations, typed/automatic
rename and local parent aliases. Four reservation unit tests cover FIFO, backend/subtree
separation and nested-rename dependency avoidance. Six progress tests, five fast-move tests,
six rclone tests (one optional live rclone test ignored), and 140 existing Copy/Move/conflict/
resume/publication/queue/extract/pack/native-copy integration tests passed (one optional RAR
volume test ignored). The app suite passed 186 tests (one existing IconServices test ignored),
including starting a new F5 operation while another job waits for its target. All 36 repo
lints and the workspace/all-targets check passed. No live external-volume write, interactive
native UI verification, release build or packaging was performed for this change.

## Access-time test setup race resolved (2026-12-11)

Instrumented the failing local property test after baseline setup, set_mtime, stat and
set_properties. set_mtime initially retained atime; the change appeared while stat was awaited.
Independent Python controls then reproduced the change without any eCommander/VFS call:
new files were assigned a fixed atime, only stat was used to inspect them, and after a 1 ms
passive wait their atime had become current. Waiting before assigning the baseline, or assigning
it again after that first change, left it stable. The responsible external reader/host activity
was not identified; there is no evidence here that the timestamp setters caused that change.

Only test preparation/assertions changed. A shared local-test helper establishes a 50 ms quiet
atime baseline, with a two-second setup deadline. It may reapply the expected atime during
setup only. The property test then checks mtime/atime immediately after set_mtime, stat and
set_properties separately, without resetting timestamps between those calls. The existing
stat/plain-list/detail-list/batched-list timestamp test uses the same settled fixture and still
checks exact atime values. A temporary negative control deliberately read file contents after
set_mtime; the strict atime assertion caught it. That injected read was removed before the
successful validation runs.

Repeated local-suite runs exposed the same race in generic conformance: sequential list and
list_batches snapshots compared whole Entry values, including an atime that another reader
can change between calls. That comparison now retains all other fields and atime presence;
exact atime values remain covered by the dedicated settled local timestamp test.

Validation: the entire local VFS suite passed 20 consecutive runs (53 passed, one existing
explicit-volume test ignored per run); all 13 memory-backend tests, 36 repo lints and the
workspace/all-targets check passed. No production I/O behavior was changed, no additional test
was ignored, and the withdrawn Created-time preservation policy remains removed. Earlier
access-time failure notes below are historical and superseded by this investigation.

## Creation-time preservation withdrawn (2026-12-11)

At the owner's request, removed the custom Created-time preservation policy: staged overwrites
no longer read the old target's creation time or apply it to a replacement. Local set_mtime
again updates only modification time through std::fs, without explicitly pinning birth time.
The preserve_created VFS/TimeoutFs/testing hooks, privileged Created request and local timestamp
helper were removed. Local overwrite moves again use normal rename eligibility rather than
being forced to copy solely to retain the old target's Created timestamp. Creation timestamps
follow filesystem behavior; the source-mtime/permission option remains.

Tests that required the withdrawn policy were removed. A regression test verifies overwrite
moves retain source inode identity through rename for both metadata/Verify choices. exFAT
one-pass copying, staged overwrite safety, bounded sync phases, concurrent jobs and compact
progress windows remain in place. Earlier creation-time policy notes below are historical
and superseded by this withdrawal.

Validation: five fast-move tests (including restored overwrite rename), 13 timeout tests,
seven publication, four overwrite, two sync-before-removal, eleven resume and 32 transfer
integration tests passed. The full app suite passed 185 tests (one existing IconServices test
ignored); all 36 repo lints and workspace/all-targets check passed. No release/package or
interactive UI verification was run. The existing VFS access-time assertion still fails in isolation after rollback;
removing Created preservation does not resolve that separate issue.

## External-volume sync deadlines and concurrent refresh (2026-12-11)

The owner reported drive_timed_out while copying 717 MiB alongside a successful 16 MiB move,
with the moved file invisible on refresh until the large job ended. The original real-volume
probe used bare LocalFs; it omitted the engine's TimeoutFs wrapper and did not validate panel
listing during transfer. TimeoutFs treated a native fsync waiting more than 20 seconds without
new byte progress as a stalled copy.

CopyWatch now marks actual filesystem sync, without generating artificial progress.
TimeoutFs retains the short request deadline for ordinary transfer silence, while marked sync
uses the finite listing deadline (300 seconds by default, at least the request deadline).
Transitions restart the silence clock; leaving sync restores the short deadline. Native
publication/copy flushes every 8 MiB and at completion, limiting dirty output accumulated on
FSKit volumes. Pause/cancel is checked on both sides of sync; the kernel call itself cannot
be interrupted. Timeouts log the path, phase, bytes and selected deadline.

Known volumes without exclusive rename now use the same native writer for overwrites into a
unique stage, then the existing settlement/birth-time policy. The old destination remains
until settlement; APFS/unknown-volume and explicit resume paths retain their existing behavior.

The live regression now uses independent timed LocalFs backends for queue and panel, matching
the engine, and starts the small operation only after large-copy progress. The new ignored
`exfat_copy_move_and_refresh` test checks a completed small move appears in a listing while
the big copy is active, then checks large-copy completion and overwrite retry with byte
comparisons. The owner ran it on /Volumes/EV: the listing saw small.bin while the large job
was Running; all operations and comparisons passed in 76.98 seconds (1 passed, 0 failed).
Command: `RC_TEST_EXFAT_DIR=/Volumes/EV scripts/cargo.sh test -p rc-ops --offline --test ops
exfat_copy_move_and_refresh -- --ignored --nocapture`.

Validation: 13 timeout tests, five CopyWatch tests, seven native publication/ownership tests
(one opt-in native-volume test ignored), seven publication integration tests and 16 existing
move-timestamp/overwrite/sync-before-source-removal/native-copy/concurrent-queue tests passed.
The full app suite passed 185 tests (one existing IconServices test ignored), including
completed-local-move refresh and explicit refresh while another local job remains running.
All 36 repo lints and workspace/all-targets check passed. No interactive UI verification,
release build or packaging was performed.

## One-pass external-volume copying and compact progress (2026-12-11)

The owner reported another AlreadyExists after concurrently copying 717 MiB and 16 MiB,
then a long wait at 100% on retry. The earlier fallback rewrote a complete stage into the
final name, so the progress could remain at 100% throughout a second full write. Its prior
real-volume test passed only up to 2 MiB; that did not validate this larger queue scenario.

LocalFs now reads per-destination Darwin volume interface capabilities. Fresh local regular
files on volumes explicitly lacking RENAME_EXCL stream once from the original source into
CreateNew output, retaining pause/cancel, read-back Verify, live-descriptor ownership checks
and move-size safety. Permission failures can fall back to the privileged streaming path.
Unknown capabilities, explicit part-file resumes and overwrites retain their existing paths.
The direct path exposes an incomplete final name while copying and does not keep a resumable
stage after cancellation. Flushing still requires the filesystem to finish its sync call.

Copying/Moving progress defaults to 720 x 240 (minimum height 220); persisted 280/400 heights
migrate to 240. Rclone progress retains at least 280. Both progress and queue show Finishing...
when all current-file bytes have arrived but finalization is still pending.

A new opt-in queue test reproduces two concurrent 717 MiB/16 MiB copies and a large overwrite
retry, with full byte comparisons, only inside unique temporary directories. Run:
`RC_TEST_EXFAT_DIR=/Volumes/EV scripts/cargo.sh test -p rc-ops --offline --test ops
exfat_large_concurrent_copies -- --ignored --nocapture`.
The command environment cannot write /Volumes/EV. The owner ran this test on that actual
external volume: both concurrent copies, the overwrite retry and full byte comparisons passed
in 69.69 seconds (1 passed, 0 failed).

Validation: six publication integration tests, five progress tests and 28 existing native-copy,
move-timestamp, concurrent-queue, overwrite and resume integration tests passed. The app suite
passed 184 tests (the existing IconServices test ignored); all 36 repo lints and the workspace
all-targets check passed. The broader local VFS run passed 52 tests, with one selected-volume
test ignored and one previously documented access-time assertion failing; the latter also
failed in isolation. Publication/ownership and volume-query tests passed. Timestamp behavior
and assertions were not changed. No release build, packaging or interactive UI check was run.

## Publication identity checks on the external volume (2026-12-11)

Owner testing reported a completed exFAT copy followed by AlreadyExists. The fallback
compared the destination path's final identity with a snapshot taken while its file was still
empty. Publication and cleanup now compare path metadata against the live open descriptor;
the source stage uses the same live comparison before removal. Output guards retain their
own descriptor, so cancellation cleanup still refuses a replacement or reused path. The
CreateNew collision barrier and final verification remain unchanged. Identity mismatches
also emit targeted diagnostics instead of being indistinguishable in the error log.

Six local publication/ownership tests and three operation fallback tests passed. A dedicated
opt-in test uses only a unique temporary directory on RC_TEST_EXFAT_DIR. The command sandbox
refused temporary directory creation on /Volumes/EV even after the owner authorized it, so
the owner ran the test in Terminal and confirmed it passed on the actual external volume:
empty, 31-byte and 2 MiB files, Verify off/on, and collision checks that retain existing data.
Run with `RC_TEST_EXFAT_DIR=/Volumes/EV scripts/cargo.sh test -p rc-vfs --offline
publication_on_explicitly_selected_volume -- --ignored`.
The final unfiltered app suite passed 183 tests (one existing IconServices test ignored),
all 36 repo lints passed, and workspace/all-targets check passed.

## File publication on FSKit exFAT (2026-12-11)

The owner's external `/Volumes/EV` is mounted as exFAT via FSKit. A read-only
`getattrlist(ATTR_VOL_CAPABILITIES)` probe reports a valid but absent
`VOL_CAP_INT_RENAME_EXCL` capability; the checkout's APFS volume reports it present.
Copies into unused local names previously failed at staged publication because
`renamex_np(RENAME_EXCL)` was mandatory. No data on the external drive was changed during
investigation; DiskManagement queries are unavailable in the command environment.

`Runner::publish_part` retains the existing exclusive rename first. Only Unsupported falls
back to `Vfs::publish_no_replace`; LocalFs copies the completed regular-file stage into a
CreateNew destination, flushes it, optionally reads it back for Verify, then removes the
stage. This fallback cannot publish atomically, but never replaces an existing target.
Sources/final paths are checked for inode identity before stage removal. Symlink stages and
nonregular files are refused; failed/cancelled output cleanup checks its created inode.
CopyWatch carries pause/cancel and progress to TimeoutFs's existing silence deadline, so
finalization is interruptible without being limited by total copy duration. Permission,
I/O and space failures do not trigger the compatibility fallback. Existing overwrite
creation-time preservation and native APFS clone/publication paths remain in place.

Validation: five native publication tests and eleven TimeoutFs tests passed; three operation
integration tests cover unsupported-rename completion with/without Verify, a racing target,
and cancellation. Five existing system-copy and three move timestamp tests passed. The full
app suite passed 183 tests (one existing IconServices test ignored), and all 36 repo lints
passed. Workspace/all-targets check passed. No external-volume write, native interactive
verification, release build or packaging was performed.

## Administrator status text regression resolved (2026-12-11)

The administrator lifecycle regression test expected obsolete success and failure wording.
Its literal expectations now match the existing English catalogue, which distinguishes the
administrator authorizing the request from the root privileges used by the command. Pending
and cancellation wording, numeric error reporting, transient status handling and production
execution code are unchanged. The prior error-42 failure was reproduced before this fix.

Validation: the complete unfiltered app suite passed 183 tests, with only the existing live
IconServices test ignored; all 36 repo lints passed. The administrator lifecycle test is no
longer skipped. No native authorization prompt or privileged command was invoked.

## Concurrent operation windows (2026-12-11)

With separate dialog windows enabled, each directly started operation retains its own
modeless progress window. Main-panel F5/F6, drag and checksum entry points are no longer
blocked by these progress windows; input dialogs and job questions still block new forms.
`DialogWindow::Progress(progress_id)` identifies each window and has a unique widget scope.
Pause/Resume/Cancel, Background, F2/Escape and window close address only that operation.
Queue/strip Show raises its existing window without hiding other operations. Opening windows
are staggered. A stable progress ID passes through a multi-file batch so completing one
member does not replace its native window. Modal job questions retain their existing global
input barrier and temporarily hide only the asking operation's progress window until answered;
other operations' windows remain visible and blocked.

The scheduler already supports independent `AT_ONCE` operations beside queued work; no
production scheduler changes were needed. OK uses that route, while Queue submits into its
selected list with existing scheduling/connection limits. Queue retains running and waiting
operations (subject to its existing list/show-at-once filters), and the background strip
excludes operations already represented by progress windows. Turning separate dialog windows
off retains the single overlay workflow. No version change or release packaging is included.

Validation: workspace/all-targets check and all 36 repo lints passed. The app run passed 182
tests with the IconServices test ignored and the previously recorded administrator lifecycle
wording mismatch explicitly skipped; the initial unfiltered run reproduced that same failure.
Three new app tests cover concurrent F5/F6, window-specific controls/close, and stable batch
window identity. Existing modal and rclone tests now also cover independent operations.
Four operation integration tests passed: the two-immediate-plus-queue scenario, running
server downloads, per-connection limits and the global lane limit. Native multi-window
focus/placement and live FTP/SFTP transfers were not verified interactively.

## rclone Sync command and operation (2026-12-10)

`cm_rclonesync` maps to `rclone.sync`. The internal selector, User Commands/Start menu,
toolbar direct/overflow routes, palette and assignable shortcuts reach the tracked operation
submission path. There is no factory shortcut. Executable and exclusions are read from the
global Programs settings for each invocation. Missing/invalid paths, non-executable files and
programs whose bounded version probe does not identify rclone show a panel warning before
queue submission. The version probe is repeated before a waiting job executes.

Commands > RClone sync appears immediately after Synchronize directories and uses the same
`rclone.sync` palette/command route, including tracked progress and configuration warnings.

Progress details retain the selected entry's name independently of the active child file,
and show per-entry Copies done/total from JSON `transfers` / `totalTransfers`. These counts
are independent of selected-entry position and checks; totals grow as rclone discovers work.
Starting an entry resets its stats, and metadata cleanup restores that folder's own name,
index and transfer counters. The compact layout keeps both identity and file progress visible.
Throttled statistics are flushed on the process timer even when no further output arrives.
Follow-up validation: all six rclone tests (including installed-rclone execution), three app
rclone tests, workspace/all-targets check and all 36 repo lints passed. Coverage includes
per-entry counter resets, selected-entry identity while child files change, live delivery of
an isolated stats packet, and the folder identity/counters restored for metadata cleanup.
Native window appearance remains to be verified interactively.

The engine snapshots source selection (cursor fallback), source root and opposite-panel
destination. Only ordinary local folders/direct children are supported, including mounted
disks/shares. Canonicalization and per-selection overlap checks reject self/recursive targets;
top-level destination symlinks are refused. Source/target roots are rechecked after queuing.

`rc-ops::rclone` runs one shell-free subprocess per admitted entry: directories use `sync`,
files use `copyto`, with a two-second modification-time tolerance. Since copyto rejects filter
flags, a nonrecursive source-folder lsjson with the configured exclusions admits selections
first. Folder sync uses the same exclusions and `--create-empty-src-dirs`; no hard-coded
transfer exclusions remain. Successful directory transfers get optional flat `dot_clean`
cleanup in directories admitted by rclone, avoiding recursive traversal of excluded folders.
Programs > Clean macOS metadata after sync (`rclone.clean_metadata`) appears directly below
the exclusions and defaults to false. Each submitted job captures the boolean. When off, the
entire finishing/cleanup block and its recursive directory listing are skipped; empty-folder
creation remains independent. Missing/invalid stored values and older job specs default to
false. Apply/OK affects new operations without restarting.
Cleanup-option validation: all seven rclone operation tests (including installed-rclone), four
engine rclone tests, three app rclone tests, workspace/all-targets check and all 36 repo lints
passed. Tests cover default-off behavior, persistence/reopen/invalid fallback, checkbox order,
captured settings, and absence of the cleanup phase/post-scan when disabled. Empty-folder
creation is independent of cleanup. No interactive Settings verification was performed.

JSON statistics feed a dedicated Copy-style progress body and the existing queue lifecycle.
Selected-item counts are separate from discovered per-item bytes/checks/deletions/errors.
Pause/Resume signals the child process group; cancel escalates TERM to KILL and reaps the
child. Pipes/listings/diagnostics are bounded. Background/foreground controls use the normal
operation UI, and both panels refresh after termination. Success produces a transient status
message; the first rclone error stops remaining selections and retains queue diagnostics.
Completed changes are not rolled back by cancellation. These jobs are not persisted/resumed
after application restart. Native rclone metadata behavior applies, including creation times.
The shell script and swiftDialog are not used or changed.

Validation: all 86 engine tests passed (24 live SFTP tests ignored). App suite: 176 passed,
one live IconServices test ignored; the previously recorded administrator lifecycle catalogue
wording mismatch test was explicitly skipped without modification. All 36 repo lints and
workspace/all-targets check passed. Four rclone unit/process tests cover stats, overlap/alias
checks, failure diagnostics, real process-group pause/resume and cancellation/reaping.
The installed-rclone test was explicitly run with rclone 1.76.1 and passed: selection scope,
folder mirroring/deletions, empty folders, global exclusions including selected files, empty
exclusions, literal filenames, overwrites and two-second date tolerance. Ops unit suite:
197 passed, two existing Trash tests denied by `trashItemAtURL`, five optional tests ignored
(including the subsequently run rclone test). No release/package or interactive native-window
verification was performed. Builds ran sequentially with `RC_NO_LOCK=1` due the recorded
restricted lock-owner inspection issue.

## rclone configuration (2026-12-10)

Settings > Programs adds rclone executable path (`rclone.command`) after RAR command path,
immediately followed by rclone exclusions (`rclone.excludes`) and Clean macOS metadata after
sync (`rclone.clean_metadata`, default false). Path and exclusions default to empty, with
no fixed exclusions. The path uses the same protected absolute-path setting and UI save
route as RAR; executable availability is checked for each invocation.
Exclusions use the existing bounded line editor and whitespace/blank-line normalization,
preserving rclone patterns and embedded spaces. No panel-mask interpretation is applied.
Apply/OK uses the existing settings store; Cancel discards draft edits. None of these settings
require a restart. These are global rclone-only preferences; normal Copy/Move filters and
the panel ignore list remain independent. Runtime behavior is described above.

Validation: two engine tests cover blank defaults, path/line validation, pattern preservation,
protected executable updates, file-backed save/reopen/clear and independence from panel ignore
rules. The app placement/visibility test, workspace/all-targets check and all 36 repo lints passed. No interactive Settings
verification or release build was performed.

## Move overwrite creation time (2026-12-10)

Local file overwrites during Move now use the existing staged copy/publication path rather
than renaming the source directly over the target. This preserves the target's Created time
independently of `keep_attributes`, including files inside merged directories. Large eligible
files retain APFS clone acceleration; other files stream. The source is removed only after
publication and destination sync succeed. Creation-time failures or cancellation before
publication leave both original files intact, without changing the source's birth time.
Moves into free names retain the existing rename fast path; remote rename behavior is unchanged.

Validation: all three new move timestamp tests passed, covering small/large files, both
attribute/verification choices, merged directories, refused birth-time writes and cancellation.
The move-filtered integration run passed 46 tests; two live remote/SFTP tests could not bind
their test servers (`Operation not permitted`). All four fast-move unit tests, workspace/all-targets
check and all 36 repo lints passed. Builds ran sequentially with `RC_NO_LOCK=1` after the wrapper
failed to recognize its own lock owner. No release build, packaging or interactive UI test ran.

## File-list size format (2026-12-10)

Settings > Appearance > Columns adds Size format immediately after DateTime format, using
the existing focusable radio-choice control. `columns.size_format` accepts `binary` (default,
1024-based scaling), `decimal` (1000-based scaling, retaining the same B/KiB/MiB/GiB/TiB
labels as requested), or `bytes` (exact integer grouped by dots with no suffix, such as
`4.194.304.000`). Both scaled modes
retain one decimal below 10 and whole-number rounding at 10 or more, capped at TiB.

The existing resize/settings load and live-update path carries a typed `format::SizeFormat`
to both panels' row layouts. Size, counted folder sizes and Packed size use `format::size_in`
in ordinary and custom column layouts. Existing `format::size` callers outside these columns
retain binary formatting. Apply/OK takes effect without navigation/relisting or a restart;
sorting, stored byte counts, widths and automatic folder-size calculation are unaffected.
Missing/invalid saved values fall back to binary. Tests cover schema choices/tab placement,
scaling thresholds, rounding, exact u64 byte counts, persistence/reopen, invalid-value fallback
and live layout updates with a custom view alongside Full view.

Validation: workspace/all-targets check, 173 app tests, 82 engine tests and all 36 repo lints
passed. One live IconServices test and 24 live SFTP tests remain ignored; the previously
recorded administrator lifecycle catalogue-text mismatch test was explicitly skipped without
modification. No release build, packaging or interactive Settings verification was run.

Follow-up: Bytes only now uses dotted groups of three digits (for example `596`,
`4.194.304.000`, `3.611.074.560`), without a unit. Grouping operates on exact integer digits,
including the full u64 range; general count formatting retains its comma separators.
Both format tests passed after this change; the scaled modes retain their previous output.

## Custom column sets in View (2026-12-10)

The native View menu lists saved column sets immediately after Full/Brief/Thumbnails and
before the sorting separator, in saved set order. The dynamic `Slot::ColumnSets` uses stable
`column_set:<id>` identities shared with the palette. Selecting a row dispatches the normal
`SetListMode` command for the active panel; current custom sets participate in native check
state alongside the built-in views. Existing header-menu/palette selection and automatic
folder rules remain in use. View > Column sets... still opens the editor.

Delivered column-set snapshots refill the native menu, including create/delete/reorder.
Refill relabels unchanged IDs too, so renaming a set updates its menu title while retaining
its identity and native mark. Literal ampersands in names are escaped for native mnemonics.
Headless tests cover ordering/placement, names, deletion, empty sets, active-panel selection
and marks when switching panels or returning to a standard view. Native visual verification
requires an interactive macOS session.

Validation: both new column-set menu tests passed; workspace/all-targets check and all 36
repo lints passed. App suite: 168 passed, one IconServices test ignored. The already recorded
administrator lifecycle catalogue-text mismatch test was explicitly skipped; it was not
modified. No release build, packaging or live native-menu verification was run.

## Native menu state marks (2026-12-10)

Nineteen stateful main-menu items now use native macOS check items: Full/Brief/Thumbnails,
Name/Extension/Date/Size sorting, hidden files, All/Mask file filters, ignore list, panel and
separate trees, terminal maximization, both button bars, automatic column sets, branch view
and terminal view. Panel choices follow the active panel; shared switches retain their scope.
Sort marks indicate the key independently of ascending/descending direction; Separate tree
is marked for both One and Two modes. One-shot commands remain ordinary menu items.

`app/palette/menu_bar/checks.rs` derives marks from current UI state. Automatic-column and
ignore-list settings load through the existing menu task at startup, setting changes and
event resynchronization. Unchanged marks schedule no native update. The platform updates
check items on `window::run`, preserves marks across refill/relabel, and restores authoritative
marks before forwarding native clicks so a cancelled/failed command cannot leave a false
native toggle. No accelerators or command dispatch behavior changed. Live AppKit menu
tracking and visual verification remain separate from headless state/routing coverage.

Validation: workspace/all-targets check, all 10 menu tests (three new) and all 36 repo lints
passed. Full app suite: 166 passed, one IconServices test ignored, one pre-existing failure
in `administrator_lifecycle_reports_failure_success_and_cancellation_as_transient_status`:
the test expects "Administrator command failed (error 42)." but the unchanged catalogue
returns "Command with root privileges failed (error 42)." The test/catalogue were not changed.
No release build, packaging or live native-menu verification was run.

## Returning from the embedded terminal (2026-12-10)

`panel.show_files` and the terminal/file-list toggle now re-read the returning panel's
folder even when its path has not changed. This catches files copied by Finder while the
terminal was visible, independently of file-watcher, prompt-refresh and focus-refresh
settings. Existing refresh behavior preserves surviving selection and cursor entries.
Following the shell to a different folder already lists it and does not add a second read;
showing an already visible file list does not add a read either. Other panels are untouched.
Failed refreshes retain the existing list and are logged. Headless regression tests cover
both panels and both command routes, external additions/deletion, cursor/selection retention
and the already-visible case. Live Finder/terminal switching requires interactive verification.
Validation: all 82 engine tests passed, including the two new regression tests; 24 live
SFTP tests remain ignored. No release build or packaging was run.

## File-name sorting choices (2026-12-09)

Settings > Folders > Sort names adds **Case Insensitive (with hyphens and apostrophes)**
(`with_punctuation`, the default for unset/invalid settings) and **Alphabetical**
(`alphabetical`). Explicit legacy `windows`, `linux` and `by_target` choices remain intact.
The new case-insensitive order retains accent/sharp-s folding but compares hyphens and
apostrophes as punctuation, placing all `rc-...` folders before `rcommander`.
Alphabetical compares letters before case and places Turkish letters alphabetically,
including the I/dotless-i and dotted-I/i case pairs. Case only breaks otherwise equal
whole-name comparisons, uppercase first, so dotted uppercase I stays between dotless i and j.
NFC handles decomposed macOS names; other letters use Unicode lowercase mappings. This is
not locale-aware collation. The numeric-value switch applies to every mode.
Existing settings persistence/live-apply routing refreshes both panels and clears tree caches.

Validation: 80 engine tests and all 36 repo lints passed; 24 live SFTP tests remain ignored.
Workspace/all-targets check passed. Eight new sort tests cover punctuation, legacy modes,
case/accent folding, Turkish uppercase/lowercase ordering, normalization, numeric options,
ASCII/Unicode comparator parity, schema defaults and mixed-case filename regression coverage
for letter-first ordering. Live Settings UI was not verified.
Builds ran sequentially with `RC_NO_LOCK=1` due the previously recorded restricted lock-owner
inspection issue. The owner's existing manifest/lockfile edits were preserved; no release
build or packaging was run.

## Local operations through a root helper (2026-12-09)

Local file writes/creation, mkdir, rename/move, removal, timestamps, permissions and links
can retry through a root helper after an explicit permission confirmation. The application
stays unprivileged. On first use, macOS requests administrator authorization to start the
helper as root; a private authenticated socket is reused until application exit. Passwords are neither received nor stored by Rust.
Consent for all items is ephemeral and shared only by the current queue batch/operation.
New operations ask again. Protected Trash fallback moves into the invoking user's private
Trash with exclusive collision handling and never substitutes permanent deletion.

Helper mode runs before app/store initialization, accepts typed filesystem operations and
transfers opened descriptors to the existing VFS streams. It preserves new-file ownership,
exclusive creation, staged publication and cancellation before queued privileged requests.
I/O deadlines exclude authorization waits. Root cannot bypass SIP/read-only volumes or
all macOS privacy controls; external editors remain unprivileged. Native authorization and
actual protected `/Library` operations still require interactive verification.

Validation: workspace/all-targets check passed; 72 engine tests, 164 app tests and all
36 repo lints passed (24 live SFTP tests and one IconServices test ignored). The 15 new
noninteractive authorization tests passed, including pending-consent cancellation,
operation-scoped consent, descriptor transfer, path quoting, exclusive placement and Trash
collision handling. Both delete unit tests passed, including cancelled authorization.
Ops unit run: 193 passed, two existing native Trash tests denied by `trashItemAtURL`, four
installed-RAR tests ignored. The Unix socket peer-identity test cannot bind its listener in
this environment (`Operation not permitted`). Existing VFS access-time assertions also fail
intermittently; the timestamp failure was reproduced using HEAD's unchanged `local.rs`.
No tests or production timestamp behavior were weakened to hide these failures. At that point native
password entry, session reuse and real protected-location operations were unverified; see
the owner-confirmed deletion and follow-up below.
Builds ran sequentially with `RC_NO_LOCK=1`: restricted process inspection prevents the
wrapper from recognizing its own lock owner and otherwise causes recursive lock waiting.
No release build, packaging or protected-system-file modification was performed.

### Successful deletion followed by an error (2026-12-09)

Owner testing confirmed the permission confirmation, macOS password prompt and actual
protected-file deletion, but an error question appeared afterward. The nonblocking listener
can pass O_NONBLOCK to accepted sockets on Darwin. The client then reads before the helper
reply arrives, reports EAGAIN/WouldBlock and drops a connection whose mutation may already
have completed. Accepted connections now explicitly switch to blocking mode before the
handshake and request/reply protocol.

A socket-pair regression uses the real helper request loop with a delayed reply: delete
acknowledgement, real ENOENT on repeated deletion, and a successful subsequent mkdir on the
same connection. Without the fix it fails with Darwin error 35 (WouldBlock); with the fix
all 16 runnable authorization tests pass. The listener-bind identity test remains blocked
by this command environment. Live protected-location retesting of this follow-up is pending.

## Handoff snapshot

- Version `0.1.5`, HEAD `928a9c9`. No manifest/lockfile changes. `scripts/set-version.sh --check` passed during this documentation review. Nothing staged at review; no commit or release requested.
- Pending work: default folder selection, Compare Directories internal-selector routing, Copy names, status-message expiry, Escape deselection, inline-rename selection cycling, and removal of Load list file / View Programs. Earlier shortcuts/shared-selection/archive/native work is already tracked in HEAD.
- Include these currently untracked files with their features: engine `commands/panel_list_settings.rs`, `file_filter_tests.rs`; app `file_ops/dialog_tests.rs`, `keys_tests.rs`, `status_bar_tests.rs` (app paths under `crates/rcommander/src/app/`).
- Intentional pending deletions: engine `commands/list_file.rs`, `commands/load_list.rs`; app `palette/lists.rs`. Ignore-list behavior formerly in `load_list.rs` remains in `panel_list_settings.rs`.
- Preserve the owner's modified `YAPILACAK.md`; its entries are not confirmed bugs. Recheck Git status/diffs before editing or staging; this snapshot will age.

## Product scope and fork

Retained: dual-panel local/archive/remote management, operation queues, FTP/FTPS/SFTP/SSH, terminals, login scripts, forwarding, workspaces/tabs/themes, search, ordinary comparison, checksums, multi-rename/undo and retention.

This macOS ARM / English fork removed Windows/Linux implementations and packaging, WSL, plugins, self-update, MCP server/CLI/grant UI, inventory, secret-source and structure comparison. Migration 0034 drops removed subsystem tables. Historical comments and some metadata still refer to removed features.

OpenSSH config and TC button-bar/user-command imports remain; TC connection/hotlist/tab and Remote Desktop Manager import UIs do not. About, Plugins and Vault settings pages are absent; vault storage/locking remains. `rc-cert` is standalone. Internal Lister/Quick View is removed: F3 uses `files.viewer` or the macOS default, Alt+F3 bypasses configuration. Archive temporary copies, watched remote write-back, decoded thumbnails, EXIF properties and bounded reads remain.

## Implemented behavior

English catalogue text now describes the macOS UI: Trash, native network-share mounting,
local paths, terminal process shutdown and supported image files. Removed WSL and executable
icon-resource instructions are no longer advertised. SFTP case options describe behavior
rather than assume a server OS; Windows-1252 remains a supported encoding name. Existing
catalogue keys and stored sorting values are preserved.

### File-list date formatting

Settings > Appearance > Columns includes **DateTime format** (`columns.datetime_format`).
The default `%Y-%m-%d %H:%M:%S` uses local time with seconds. Apply/OK updates Modified,
Created and Accessed columns in both panels without restarting. Invalid or multiline patterns
are rejected; invalid stored values fall back to the default. README lists format codes.
The default Date width is 168 pixels; stored widths are preserved.

### Selection, shortcuts and internal commands

- `State::remembered_selection` is one ephemeral name set shared by both panels/all tabs. Save replaces it; Restore replaces the target selection with matching current names when nonempty. Empty memory is a no-op; saving empty clears it. Implicit-source operations can snapshot a nonempty selection into the same record. No path/backend identity or persistence.
- Mark places Save Selection before Restore Selection. `cm_saveselection` maps to `panel.save_selection` with no default key; `cm_restoreselection` maps to `panel.restore_selection`, default NumDivide.
- Settings > Folders: `selection.include_folders` now defaults **true**, label **Select/Unselect Group select folders too**. Stored false values remain false. Mask selection/unselection includes matching folders when enabled; `*.*` includes every folder. The same setting also controls unique-folder selection in Compare Directories.
- Escape defaults to `panel.deselect_all` through the editable keymap, alongside Ctrl+NumSubtract. Its former Folders preference and special fallback are removed. Shortcut removal/reassignment and persisted overrides apply normally; prompt/dialog, cancellation, command-line/search, captured-key and terminal/tree handling keep priority.
- Settings > Shortcuts is its own page. User Command, Start menu and Workspace Add Key preselect their targets there. Internal-key entry accepts supported aliases/assignable rows through the existing recorder, conflict confirmation and `keys.overrides`. Every listed shortcut is editable, including window actions, Tab and Escape; arbitrary registry IDs remain rejected. Cancel recording stops key capture, and unbound window actions remain in menus/palette.
- Engine `keymap/internal_keys.rs` supplies no-default-key Save Selection, Here archive and toolbar-toggle bindings; standard bindings retain parameters/context.
- `cm_comparedirs` already maps to `compare.select_differences` (Mark > Compare directories, Shift+F2). Execute Internal Command now runs it even after removing its default shortcut; description is Compare Directories. Menu, selector, User Command and reassigned-key behavior are tested.
- Internal actions split comma-separated rows and ignore `CommandRef.params`; Program actions own parameters/placeholders and `?` prompting.

### File-operation window focus

Queue list filtering automatically removes fully successful completed rows on the next job
update or refresh, including named lists and run-at-once jobs. Completed jobs with skipped
files or failures, failed jobs and cancelled jobs remain visible. The existing refresh path
repairs selection and marks; backend snapshots remain available for job completion follow-ups.
Queue auto-close is armed by observing work or explicitly sending work to Queue, including
jobs completed before the first draw. It closes only when its visible rows are empty and
all retained queue jobs succeeded without failures or skips; empty manual opens and manual
clears do not close it. Pending/failed/cancelled work in other lists prevents auto-close.
Closing a background job question restores Queue ahead of the main-window opener, unless
another wanted modal window takes priority or Queue is itself closing. No focus is taken
when the closing question no longer owns the keyboard.

Sending a foreground operation to Background (button, F2 or Escape in progress) only hides
progress; it does not open or raise Queue. Stale job messages are ignored and execution
continues unchanged.
The collapsed background-strip header always includes a live progress bar and percentage.
It aggregates the cached unfinished-job snapshots through `Totals` (bytes, with file-count
fallback and an estimate marker for uncounted jobs); expanded per-job rows remain available.
Normal progress events update these snapshots without new polling or filesystem work.
Submitting Copy/Move with Queue/F2 opens or raises Queue after successful submission;
validation errors and refused submissions do not open it. Inline rename remains unaffected.

Dialog input routing provides a scoped Tab/Shift+Tab fallback for every native tool/dialog
window when its own handler leaves Tab unhandled. Existing focus callbacks and the trust
questions' answer cursors retain their handling; captured keys and modified shortcuts do not
trigger the fallback. File-operation windows bypass the generic modeless-window interceptor,
so progress receives Tab/Shift+Tab and its F2/Escape actions. Main-panel Tab remains unchanged.

Overwrite/conflict and job-error questions are application-modal. While a question waits,
background window roots reject mouse, touch and keyboard input and expose no popup overlays.
Global key handling, file drops and background close requests are blocked as well. The progress window is excluded from the wanted windows while a modal job question waits,
then returns if the job remains in the foreground. Its tracked progress is retained. Progress
is modeless when no question waits. Tab/Shift+Tab is scoped to the active window; the
question initially focuses Overwrite/Retry. Plain arrows use enabled button layout bounds
to choose a neighbor in that direction, preferring the same row/column, without edge wrapping.
Text fields retain their cursor keys; Tab/Shift+Tab retains its reading-order wrap.
Compare opened by the question becomes its modal
child; closing it returns to the still-unanswered question. Normal background updates continue.

### Copy timestamp behavior

Fresh, unverified Local-to-Local files >=1 MiB now try exclusive `fclonefileat` via
`rc-vfs/local/system_copy.rs` and its private native boundary. User/file-provider xattrs and
nonzero source flags decline cloning (system-added provenance is allowed). Fresh mode and
birth/mtime/atime are normalized before existing rc-ops metadata/publication policy applies.
Unsupported/cross-filesystem copies, verification and partial-file continuation stream as
before. No fcopyfile physical-copy path was retained: its measured gain was negligible and
the streaming path preserves crash resumption. Pause/cancel is checked before publication,
including cancellation received with a clone's final progress event. Failed/cancelled native
output cleanup only removes the inode created by this call. Trickle test backends explicitly
decline native copying to preserve their stream-delay contract.

Opt-in queue benchmark: `scripts/cargo.sh test --locked -p rc-ops --test ops
copy_benchmark::local_copy_comparison -- --ignored --nocapture`. Development measurements
(debug build, warm cache, same APFS filesystem, three-run median): 128 MiB stream ~23–25 ms,
native clone ~0.95–1.2 ms; 400 x 4 KiB files ~230 ms in either route. These are not cross-disk
throughput claims. The existing 1 MiB threshold and 4 x 256 KiB stream buffers are unchanged.

Copy staging uses `.filename.ecpart`; archive/system-copy staging uses `.filename.job.ecpart`.
Scoped live-writer guards register exact backend/path ownership before creation, releasing on
all return/drop paths. Listing filters hide owned paths regardless of ignore/hidden settings;
ordinary listings expose orphan `.ecpart` and legacy `.rcpart` entries for recovery even when
hidden files are off. Resumable legacy parts migrate with no-replace rename only when the new
part is absent; an existing new-format part wins without modifying its legacy counterpart.
Restored-job cancellation cleans whichever format is present. Copy publication uses the
existing staged settle path.

Created timestamps use normal filesystem copy/rename behavior. The custom preservation policy
was withdrawn on 2026-12-11 (see the current handoff above). The preservation option controls
source modification time and permissions.

### Clipboard, notifications and rename

- Own file clipboard writes retain paths and cut intent with the generation returned by
  native `clearContents`. Unchanged ownership lets Paste reuse those paths without AppKit
  file-URL import/sandbox-extension consumption. Ownership is checked twice; foreign content
  keeps the arboard reader and always pastes as a copy, even when paths match an earlier cut.
  A cut is spent once. Services keep separate pasteboards. This avoids the suspected warning
  path for own copies; foreign native imports can still log system warnings.
- Same-folder clipboard copies now duplicate directories as siblings (`folder (2)`,
  `folder (3)`) with their nested files and empty directories. Dots stay in the directory
  name (`project.v1 (2)`). Numbered destinations are created exclusively, so existing or
  concurrently created entries are skipped rather than merged into. Source trees remain
  unchanged; ordinary directory merging, same-folder drops and cut/paste behavior remain.
- Mark > Copy names is immediately above Copy names with path. Its palette action uses `run_bound(Command::CopyNames)` with `NameFormat::Names`, the same operation as context-menu Copy name. It has no new default shortcut.
- Transient left status messages use `App::show_info` and expire after five seconds through a deadline-keyed subscription. Repeating identical text restarts the deadline; old expiry messages cannot clear a newer message. Startup `notice` and right-side connection indicators retain their separate behavior.
- Inline Rename in place starts with the full name selected. Repeating the menu action or assigned shortcut cycles full name → stem → extension → full name, using the draft's last dot and character offsets. Extension selection excludes the dot; dotless names always select all. Draft edits survive cycling; reopening resets to full selection. Captured/custom keys work. Existing multi-selection rename-mask dialogs remain.

### Removed commands/features

| Removed | Preserved / compatibility |
|---|---|
| Connection-specific panel/SSH themes and their settings/form controls | All panels, tabs and terminals use the application theme; legacy connection theme columns remain for storage compatibility |
| Settings > Programs > Git program (`panels.git_program`) | Panel Git status uses automatic discovery from absolute PATH directories; legacy custom-program values are ignored |
| Settings > Folders > Drives never watched (`panels.watch_exclude`), drive-list validation and exclusion filtering | Local/network/background watcher controls remain; legacy exclusion values are ignored |
| Settings > Folders > Follow the other panel on the same drive from a typed drive letter (`drives.follow_on_own_drive`) | The separate `drives.follow_other_panel` option still follows when switching to a different drive; legacy same-drive values are ignored |
| Settings > Programs > External compare program and its arguments; external-process launch and copy notice | Compare by content, overwrite-conflict Compare and sync-row comparison use the built-in diff window; legacy external-tool settings are ignored |
| Settings > Folders > Dim the files git ignores and Git branch in the status line, ignored-file dimming and branch/upstream metadata | Git change letters, folder dots, custom Git columns and deleted-file counts remain; legacy display keys are ignored and Git requests neither ignored entries nor branch metadata |
| All file comments: Edit Comment, Comments view, `cm_togglecomments`, `panel.toggle_comments`, comment columns/sorting and Properties display | `descript.ion` files remain ordinary user files; old Comments modes/sorts fall back to Full/Name and stored column sets omit legacy comment columns |
| File > Test Archives, `archive.test`, `cm_testarchive`, Alt+Shift+F9 and its job/runner | Ordinary archive read/pack/extract integrity handling |
| Selection save/load to/from files and loading selection from clipboard | Shared in-memory Save/Restore Selection |
| Commands > Load list file, `panel.load_list`, reader/parser, picker routing, errors/catalogue | Ignore-list settings and search-result flat views |
| View > Programs, Ctrl+F11, `FileFilter::Programs`, `filters.programs`, extension-list setting kind/UI | All/Mask filters, saved masks, ignore list and Settings > Programs; old program-only tab filters fall back to All and old shortcut rows become stale |

### Archive and native behavior

- Settings > Programs offers Browse buttons for External viewer and Editor, using the shared
  native `.app` picker also used by External terminal. Selection edits the existing draft;
  cancelling preserves it, and Apply/OK retains the normal settings-save flow. Application
  bundles already launch through macOS `open -a`; manually typed paths remain supported.
- Native context menus reserve plain Enter/Space/Escape and navigation keys for AppKit menu
  tracking. Open's Enter binding is not installed as a native key equivalent, so activating
  another highlighted item does not invoke Open instead. Modified/function shortcuts remain.
- Pack supports optional ZIP/7z numbered volumes through `volume_size` (bytes) and a MiB
  field in the dialog. Empty means one archive; split output uses `.zip.001` / `.7z.001`.
  The seekable writer writes directly into staged parts, including header backpatches, then
  publishes the complete set with rollback on placement errors. Passwords and per-source
  archives compose with splitting; source deletion waits for complete publication.
- Unpack and archive browsing discover numeric volumes, native ZIP/ZIP64 `.z01` + `.zip`,
  RAR5 `partN.rar` and legacy RAR `.rar` + `.r00` sets on the original VFS backend. Any
  selected part can open the archive; selecting all parts extracts it once. Missing parts
  fail, and known part metadata participates in cache/session invalidation. Volume sets are
  read-only for archive Add/Delete; rewriting only one physical component is refused.

- Pack also offers direct `gz` output (`PackFormat::Gzip`, serialized as `gzip`), without
  TAR. Single-file defaults retain the complete source name (`file.txt.gz`). Selecting gzip
  with multiple files enables one output per file; folders require tar.gz. Gzip uses the
  existing queue's temporary placement, cancellation/progress and source-deletion safeguards.
  Unpack uses the original filename in the first gzip member's header when present;
  missing/empty header names fall back to stripping the compression suffix. Stored names
  retain the shared archive traversal/absolute-path checks.

- New ZIP/7z packing offers optional password and confirmation fields. ZIP uses AES-256
  with visible filenames; 7z encrypts content and headers. Passwords travel through
  `SecretParam` and task-only queue setup, never serialized commands, job specs or settings.
  Switching to a TAR format clears the password draft. Existing-archive Add is unchanged.

- RAR4/RAR5 reading uses `unrar-rs` with the Rust crypto backend, without an external
  unpacker. Unpack/Unpack Here use the existing queue, password questions, target backend,
  masks and path/link guards; `.rar` also opens in a panel with Enter. Solid RAR5 and encrypted
  content/headers have regression fixtures. RAR volume discovery is supported; new RAR creation
  uses the configured executable described below. Updating existing RAR archives remains unsupported. The decoder license is bundled as `unrar-rs-LICENSE`.

- External terminal support: Settings > Terminal has an application path and native `.app` picker, defaulting to macOS Terminal.app (empty also uses the default). `cm_externalterminal` / `terminal.external` opens the active local panel folder through Launch Services; remote/archive/device folders are rejected. The app must support opening folders. Settings are read on each invocation; selector, palette, user commands, toolbar and assigned shortcuts are wired without a default key. Headless tests cover folder selection, settings changes, literal arguments, failures and routing; live application/picker behavior remains to be verified.

- `cm_shellexecute` maps to `file.shell_execute`: the cursor entry is handed to macOS, so local `.app` bundles launch rather than being entered. Internal associations and archive browsing are bypassed; normal Enter behavior is unchanged. File > Open App invokes this command directly below Open with the Default App. Also available through the internal selector, palette, User Commands, toolbar and assigned shortcuts, with no default key. Archive/remote file handling retains existing safeguards; remote/archive directories are unsupported.

- Pack/Unpack default to the opposite panel; Here variants to the active panel. All four UI actions prompt and retain `target_panel` through submission. Direct registry operations may enqueue without prompts.
- Menu order: Pack, Pack Here, Unpack, Unpack Here. Toolbar direct/overflow/sub-bar routes, internal selector, User Commands and entry context menus preserve the UI handoff. Internal archive rows emit `WindowRow`.
- The shared toolbar seed uses Here actions and places Compare directories immediately after Synchronize folders. The new button uses `compare.select_differences` and `Icon::Compare` (`branch_compare`); direct and overflow activation use the Mark menu command independently of shortcut assignment. The pre-Compare seed is retained for exact-match upgrades. Only exact untouched historical Default bars are upgraded; customized/renamed/other bars remain intact and migration 0033 is unchanged.
- Native menus, visible-row worker icons, row padding/text styling, file clipboard and drag are implemented. Local icons use actual paths; archive/remote icons use types. Generic/Off fallbacks and disabled Iced `web-colors` remain.

## External RAR creation (2026-12-07)

- Settings > Programs has **RAR command path** (`archive.rar_command`), an optional protected
  absolute executable path such as `/opt/homebrew/bin/rar`. It is read on every new pack;
  supported settings edits apply without a restart. Empty/invalid paths fail before queuing.
- Pack offers `rar`, levels 0–5, solid mode, recursion, retained/flattened paths, separate
  archives per source, stored links and move-to-archive. The selected target panel is retained;
  output must be local, as for the other writers. Existing RAR archive update stays disabled.
- `rc-ops` stages only planned/admitted VFS members privately, invokes the executable without
  a shell, and verifies output before publication. Pause/resume signal the child process group;
  cancel kills/reaps it. The RAR configuration/environment defaults are disabled.
- Passwords encrypt contents and headers (`-hp`), supplied as a single stdin line. They never
  enter argv, environment, temporary password files or serialized jobs. Encrypted process
  stdout/stderr is discarded to prevent accidental echoes reaching diagnostics. RAR accepts
  at most 127 characters; line breaks/NUL are rejected rather than truncated or reinterpreted.
- Optional MiB volumes use native `.partN.rar` names, retaining RAR's number padding. Single
  files and complete volume sets share staged publication with backup/rollback. Overwrites
  remove stale parts, including when changing part size or switching back to a single file.
  Sources are removed only after publication succeeds; failures preserve sources/old archives.
- Native tests can be run with `scripts/cargo.sh test -p rc-ops --offline --lib installed_rar -- --ignored`.
  Set `RC_TEST_RAR` for an executable outside `/opt/homebrew/bin/rar`. The four native tests were
  explicitly run: normal/encrypted and single/split archives, solid modes, empty/nested/literal
  names, correct/wrong passwords, native/app reading, options and stale-part transitions passed.
  Existing extraction policy still refuses archive symlinks; stored links are checked via VFS.

## File-operation performance (2026-12-07)

- Trash submits each selected source directly to the backend without recursively listing it.
  Permanent deletion retains its bottom-up plan and skipped-entry protections.
- Single-source local moves first try a non-replacing rename of a regular file or whole
  directory to a free destination. Existing destinations, cross-volume failures, links and
  guarded jobs retain the original transfer path. Default per-item batches benefit as well.
  Trash and whole-directory renames count selected entries, not descendant files/bytes.
- Copy follow-up refreshes only panels related to its destination, preserving source
  deselection. Delete avoids refreshing unrelated folders. Flat views and changed source
  locations retain conservative refreshes; moves still refresh both panels.
- Adjacent queued refresh-only jobs with the same origin are merged per explicit panel.
  Navigation, selection, cursor placement and dynamically resolved panels remain boundaries.
  Watcher refreshes remain independent; full refresh still lists and sorts the entire folder.
- New tests assert zero descendant listings for whole-directory moves and Trash, and cover
  merge/cross-volume fallback, refresh boundaries, same-folder copies, source deselection,
  related deletion views and navigation before completion.

Validation: workspace/all-targets check passed; 82 app tests and 36 repo lints passed, with
one live IconServices test ignored. Ops unit tests: 173 passed, two native Trash tests failed
because `trashItemAtURL` was denied permission. Ops integration: 218 passed, 16 local FTP/SFTP
server tests failed on `bind: Operation not permitted`, three ignored. No release/package,
live UI timing or unrestricted native/network validation was performed.

## macOS Program authorization (2026-12-07)

- The shared Program form now labels elevation **Run with administrator privileges**
  and explains the macOS authorization flow. Start menu entries, User Commands,
  button-bar programs and internal associations use the same form and launcher.
- `user_commands/elevation.rs` sends AppleScript over osascript stdin, independently
  quotes executable/arguments/start folder, and launches with root privileges after
  system authorization. Passwords remain with macOS; command text and subprocess
  diagnostics are not echoed in errors. Existing `elevated` storage remains intact.
- Cancel reports `RunAsAdminCancelled` without starting or retrying unelevated.
  Other authorization/setup errors retain a numeric macOS code. The command-line
  `*<line>` prefix shares this flow, explicitly using `/bin/sh -c`.
- Elevated programs now stay in the authorization scope until completion instead
  of being detached with `nohup` and `&`. A background Rust task monitors their
  numeric exit status and publishes pending/completed/failed/cancelled events
  without holding the engine command queue. Root's environment applies; standard
  streams are suppressed and no interactive terminal is opened.
- Owner testing showed the authorization prompt but no output directory for
  `/usr/bin/mktemp -d`, while the same entry succeeded without elevation. The
  earlier background launch discarded the real result. The revised foreground
  authorization scope and completion reporting still need the owner's native retest.
- Headless coverage includes launch routing, literal arguments/working directory,
  cancellation/error protocol, invalid input, shell setup failures and AppleScript
  compilation/string round trips. Live authorization remains unverified: even an
  unprivileged Standard Additions probe returned `-1708` with a connection-invalid
  error for `com.apple.hiservices-xpcservice` in this command environment. No real
  authorization prompt or root command was invoked during validation.
- Validation: workspace/all-targets check passed; 54 engine tests, 93 app tests and
  36 repo lints passed. Twenty-four live SFTP tests and one live IconServices test
  remain ignored. No release build or packaging was performed.

## Copy/Move file masks (2026-12-07)

- Copy, Copy Here and Move dialogs offer **Only files of this type:**, initially
  `*.*`. Empty, `*` and `*.*` retain the original unfiltered paths. This field is
  separate from the destination rename mask and is not shown for Rename.
- Examples: `*.json`, `*.json;*.txt`, `*.* | node_modules/ vendor/ .git/` and
  `| node_modules`. The existing `rc-ops::mask` parser handles semicolons/whitespace,
  quoted masks, `|` exclusions, case-insensitive matching and directory suffixes.
  File includes match basenames; directory traversal is independent of file includes.
  Bare exclusions apply to files and directories; trailing `/` or `\` means dirs only.
- The editable mask field has a full-width history dropdown shared by Copy, Copy
  Here and Move. `mru::TRANSFER_MASKS` persists the latest 15 unique trimmed masks
  under `ops.file_mask_history` through `Db` settings; reusing an entry moves it
  to the front and evicts the oldest beyond 15. OK/Queue remembers the accepted
  draft; cancellation and blank drafts do not create records. Startup trims and
  sanitizes saved values before exposing them. The initial draft remains `*.*`.
  App `file_ops/mask_history.rs` owns the field/history UI, preserving ordinary
  text input, Enter submission and focus-ring navigation.
- `JobOptions::file_mask` retains the mask through named transfers, per-item batches,
  queue lists and serialized jobs. Older jobs default to no mask. Options now clone
  rather than copy because the optional mask owns text.
- Transfer planning prunes excluded directories before listing/following them and
  excludes nonmatching files from totals. Masked moves bypass whole-directory and
  case-only rename shortcuts. Nonmatching files and excluded trees stay at source;
  followed directory links remain when filtering leaves content behind. Ordinary
  empty-directory handling is retained.
- The transfer dialog's default/minimum heights accommodate the new labeled field
  and syntax hint. Headless tests exercise dialog edits, immediate/queued submission,
  engine execution, local/VFS transfers, subtree pruning, links and job serialization.
  Live layout/focus has not been verified. History follow-up: 98 app tests and
  36 repo lints passed; file-backed reopen tests cover bounds, normalization and
  deduplication, and dialog tests cover OK/Queue/cancel and editing recalled masks.
- Validation: workspace/all-targets check passed; 95 app tests, 54 engine tests,
  36 repo lints and eight transfer-mask integration tests passed. Ops unit tests:
  186 passed, two existing native Trash tests failed because `trashItemAtURL` denied
  permission, four installed-RAR tests ignored. Twenty-four live SFTP tests and one
  live IconServices test remain ignored. No release/package or live GUI verification.

## Native theme color wheel (2026-12-07)

- Theme editor swatches are focusable buttons; they and Choose open a native macOS
  color wheel through the existing `EditorMsg::Pick/Picked` flow. Hex editing,
  debounced preview, Reset and the existing save/cancel behavior remain.
- `platform/colour_picker.rs` creates an independent `NSColorPanel` on Iced's
  event-loop thread through `window::run`. The modal panel starts at the current
  RGB color, hides alpha and has localized OK/Cancel accessory buttons. Its retained
  delegate handles window close as cancellation; Escape uses Cancel's key equivalent.
  The panel's target remains retained until modal completion and the previous key
  window is restored. No winit delegate or view is modified.
- Confirmed colors convert through sRGB into owned RGB bytes; cancellation returns
  no color. The same native picker is available to existing color-rule callers.
- Validation: 103 app tests and 36 repo lints passed. Tests cover channel rounding,
  callback registration and picked/cancelled/reset editor drafts. An independent,
  noninteractive Swift/AppKit probe created a wheel-mode panel (mode 6), with a
  content view and correct sRGB round trip. This does not establish working live
  picking, modal OK/Cancel/Escape/window-close or focus restoration. No release or
  packaging was requested.

## Architecture decisions

Keep Iced/macOS UI in the app, GUI-independent state/dispatch in `rc-engine`, file access/operations in VFS/ops, and stores/secrets in DB/vault. Settings use `ecommander.json`; selected configuration tables use DB-owned JSON; relational/secret/bulk data stays in SQLite. JSON adoption occurs after SQL migrations and makes the adopted data folder incompatible with older builds. See `ARCHITECTURE.md` for the store split and source map; do not add parallel caches or backup/export UI.

## Validation

External RAR creation/encryption/volumes (2026-12-07): workspace/all-targets check passed;
46 engine tests, 89 app tests and 36 repo lints passed (24 live SFTP tests and one live
IconServices test ignored). Ops unit tests: 185 passed, two native Trash tests failed on
`trashItemAtURL` permissions; four optional installed-RAR tests were then explicitly run
and all passed. Ops integration: 218 passed, 16 local FTP/SFTP server tests failed on
`bind: Operation not permitted`, three ignored. Mock-process tests verify pause/resume,
cancel/reap, missing executable configuration, invalid password rejection and secret-free
argv/metadata/diagnostics. Rollback tests preserve old single files and volume sets on
publication failure. No release/package or live encrypted Pack-dialog verification was run.

Own-clipboard sandbox-warning mitigation (2026-12-07): 88 app tests and 36 repo lints
passed (one live IconServices test ignored), and workspace/all-targets check passed. Five new
tests cover repeated own pastes without native import, one-time cut intent, foreign copies
of identical paths, text/empty replacement and ownership changes during lookup. A Swift
probe on a private pasteboard returned `writeObjects=false`, `changeCount=0` in this command
environment, so it could not reproduce or verify disappearance of the native console warning.
The general clipboard was not modified. Live own copy/paste and Finder interoperability still
need verification; no permission/signing/entitlement changes or global log suppression added.

Same-folder directory duplication (2026-12-07): workspace/all-targets check passed;
83 app tests and 36 repo lints passed (one live IconServices test ignored). Ops unit tests:
175 passed, two native Trash tests denied by `trashItemAtURL` permissions. Ops integration:
218 passed, 16 local FTP/SFTP server tests denied by socket-bind permissions, three ignored.
New tests cover repeated directory pastes through the app handler and panel refresh, nested
and empty directories, dotted names, grouped files/folders and concurrent name collisions.
Native clipboard contents were not modified; no live keyboard/clipboard verification ran.

Catalogue mnemonic cleanup: removed access-key ampersands from built-in labels and replaced
the user-command title mnemonic hint with a plain naming hint. The literal ampersand in the
unsafe-argument character list remains. Keys and placeholders are unchanged. 77 app tests
and 35 repo lints passed (one live IconServices test ignored); the existing `en_backup.json`
still causes the single-catalogue lint failure.

`block` compatibility patch: the root Cargo patch resolves both wgpu-hal and metal to
`vendor/block` 0.1.6. Its private FFI class is an inhabited opaque C struct; implicit C ABIs
are explicit. Three native Blocks runtime tests (invocation, copy/retain and capture disposal)
and workspace/all-targets check passed without the previous future-incompatibility warning.
No GUI renderer verification or release packaging was run. See `vendor/block/PATCH.md`.

macOS catalogue cleanup: JSON parsing, unique/nonempty entries and placeholder preservation
checks passed. 35 repo lints passed; the sole failure remains the second catalogue detected
from the existing `locales/en_backup.json`, which was preserved. No live GUI verification.

Same-drive follow removal: 45 engine tests, 77 app tests and 35 repo lints passed (24 live SFTP
tests and one live IconServices test ignored). The catalogue lint still fails on the preserved
`locales/en_backup.json` owner file, as recorded below. Regression
coverage checks that legacy `drives.follow_on_own_drive` values cannot enable same-drive
following, while the independent other-panel setting still works when switching drives.

Watcher-exclusion removal: 44 engine tests, 77 app tests and 35 repo lints passed; 24 live SFTP
tests and one live IconServices test remain ignored. The remaining catalogue lint fails because
the pre-existing untracked `locales/en_backup.json` is treated as a second language catalogue;
that owner file was preserved. Regression coverage checks that legacy exclusion values are
ignored while the main/network controls and terminal/flat-view guards still apply.

External-compare removal: 43 engine tests, 77 app tests and 36 repo lints passed; 24 live SFTP
tests and one live IconServices test remain ignored. Regression coverage checks that legacy
external-tool/argument values cannot redirect comparison and that both panel-selected and
explicit remote/local pairs reach the built-in diff window with their backend identity.
No live GUI verification or release packaging was run.

Git-program setting removal: 77 app tests, 36 repo lints and the legacy-value/schema regression
test passed (one live IconServices test ignored). The terminal-alias test now uses the registered
`cm_toggleterminalandlist` spelling; the full engine run passed 42 tests, with 24 live SFTP tests
ignored.

Context-menu keyboard fix: 77 app tests and 36 repo lints passed; one live IconServices test
remains ignored. Tests cover native shortcut filtering and drawn-menu arrow/Enter activation
of Pack/Unpack Here on both panels alongside click/native outcome routing. Live AppKit menu
tracking still requires interactive verification.

Multipart archives: workspace/all-targets check, 222 VFS tests, 76 app tests, 36 repo lints, 13 pack unit tests,
nine existing pack integration tests, seven multipart integration tests, nine archive-update
tests and 14 extraction tests passed. Independently generated native ZIP/ZIP64, RAR4/RAR5
and 7z fixtures cover first/middle/last-part opening, passwords and missing parts; 7-Zip also
validated the app's generated ZIP/7z parts with and without passwords. Coverage includes
direct seekable part writing, rollback/cancellation, stale-part replacement, source retention,
VFS backend identity and refusing component-only updates. One live IconServices test remains
ignored; no live GUI verification or release packaging was run.

Gzip header filenames: 215 VFS tests, four gzip integration tests and 36 repo lints passed.
Coverage includes the `sample-1.gz` / `sample-1.webp` naming case, absent/empty names,
UTF-8/Latin-1 names, concatenated members and unsafe stored paths. No live GUI verification.

Direct gzip: workspace/all-targets check, 74 app tests, 36 repo lints, 11 pack unit tests,
nine existing pack integration tests and three gzip integration tests passed. System gzip
and the VFS both decode the generated streams; levels 0/9, empty files, per-file outputs,
folder refusal, retained sources/old output, default filenames and target-panel routing are
covered. One live IconServices test remains ignored; no live GUI or packaging was run.

Pack encryption: 72 app tests and 36 repo lints passed (one live IconServices test ignored).
The pack-related ops filter passed 14 tests, with one external-tools test ignored and one
SFTP test blocked by the environment's socket-bind permission. Encryption tests cover stored
and compressed ZIP, solid/non-solid 7z, header protection, wrong/missing passwords, empty
members, confirmation/format changes, and secret-free command/job serialization. No live
GUI verification or release packaging was run.

RAR addition: workspace/all-targets check, 212 `rc-vfs` tests, 14 extraction integration
tests (including three RAR queue tests), and 36 repo lints passed. `rc-ops --lib` passed
166 tests; two native-trash tests failed because `trashItemAtURL` was denied permission.
RAR4 stored fixtures and independently compressed solid/encrypted RAR5 fixtures are covered;
live GUI unpacking and release packaging were not run.

Latest implementation runs before this documentation-only task:

- `scripts/cargo.sh test -p rc-engine --offline`: **30 passed**, **24 live SFTP tests ignored**.
- `scripts/cargo.sh test -p ecommander --offline`: **64 app tests + 36 repo lints passed**, **1 live IconServices test ignored**.
- Coverage includes removal/legacy-filter fallback, mask filters, menu reachability/order, internal command parity, Escape scope/precedence/settings, transient-message deadline state, rename cycle/current draft/non-ASCII names, and archive round trips. Harness tasks do not prove actual text selection, clipboard delivery, wall-clock expiry or native focus behavior.
- Workspace/all-targets check passed at the earlier handoff, **not rerun against this session's pending diff**. Version check passed again during this review. No implementation tests were rerun for documentation-only changes.
- Earlier ops runs reported restricted native-trash permission failures and FTP/SFTP test-server socket-bind failures; this is not an unrestricted full ops-suite pass.
- Builds ran sequentially because `flock` is unavailable here. The earlier transitive `block v0.1.6` future-incompatibility warning is resolved by the local compatibility patch documented above. No release/package, notarization, CI or live app verification in this session.

## Open issues and next steps

1. Interactively verify rename selection/focus from native menu and shortcuts, edited drafts, Unicode/edge-dot names, Enter/Escape; Escape preference startup/live apply; Copy names clipboard output; and five-second message expiry/replacement. Current tests cover state and routing without a window.
2. Quick Look's previously reported JPG failure remains unverified. Responder/data-source lifetime code exists; selector tests do not prove preview display, multi-item navigation, repeat open/close or focus restoration. Check on an unrestricted Mac with a usable key/main window.
3. Verify Finder icon fidelity/scrolling/live modes, F3/Alt+F3, native context-menu actions, repeated/cancelled/remote drags and text rendering. Command-environment IconServices placeholders do not establish a production bug.
4. File/folder dialogs and image-clipboard reading remain unavailable/stubbed; device hub exposes no portable devices. Quick Look thumbnail generation is absent. Cut tracking is process-local; Finder-origin file pastes are copies.
5. `WindowRow` carries only a name and is delivered against the then-active panel; multi-row execution does not wait for dialog confirmation. Other window-key-only selector rows may do nothing.
6. Stale inventory entries remain in `app/palette/reach.json`. Clean these only in a scoped follow-up, not by inferring supported functionality from old comments. The obsolete `fuzz/` project has been removed.
7. Reproduce backlog reports before fixing them; earlier Terminal/Ghostty, comparison, Shell Execute, masks and external-tool reports remain unverified. Run workspace/all-targets and unrestricted native/network checks before a requested release. Preserve the current diff and include new modules/tests when committing.
