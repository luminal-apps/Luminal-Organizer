# Guide for AI agents

Luminal Organizer is a task organizer for Android phones with the look of an image editor's panels, in Rust with egui.

- `README.md`: a short introduction for people, and how to build it. What the app does in detail is below.
- `Roadmap.md`: what is not made yet. Entries marked *suggested* are not agreed on; ask before building them.

## Rules

- **Naming:** "Luminal" is the author's surname and "Luminal Apps" the GitHub organization. Name code `organizer-*` or
  `luminal-organizer`, never `luminal` alone. The Android ID `io.github.luminal_apps.organizer` must not change: Android
  would treat it as another app, and people would lose their tasks.
- **Tasks must survive updates.** They are one JSON file. New fields need `#[serde(default)]`; a change older versions
  can't read needs a higher `VERSION` in `core/src/model.rs` and code that reads the old form.
- **Placeholders say so** in the interface ("coming later"). Don't present unfinished things as working.
- **No permissions**, network included, without the author's agreement.
- Every text goes in `core/src/i18n.rs`, in English and Russian. Colours come from `app/src/theme.rs`: check a dark and
  a light theme.
- Copied icons, fonts and code need a line in `app/assets/ATTRIBUTION.md`, with their licence file. After a change to
  them or to the dependencies, run `scripts/licenses.py`: it makes `app/assets/LICENSES.txt`, shown in Info.
- The look comes from PhotoCraft and craft-libs (MIT OR Apache-2.0). They are references, not dependencies: `craft-ui`
  pulls in over 800 crates and patched forks of egui and winit.
- Complex tasks can be done in a branch of their own, with several commits: one per step, each of which builds and
  passes the tests. Merging it into `main` is the author's decision.
- The author stages changes to browse them without modifying them by accident. Staged doesn't mean ready to commit, or
  that only those belong in the commit. Stage your own changes when a piece of work is done; commit only when asked.
- Raise `version` in `Cargo.toml` for each APK handed out; Android's version code is made from it.

## What the app does

Keep this up to date when a feature changes.

Tasks live in groups (Work, Life, Hobby and your own), each with three statuses. The buttons at the bottom work on the selected row:

| Button | Does |
|---|---|
| Stop, record, play | Move the task, or all tasks of the selected status, to Backlog, Ideas or Active |
| Folder | New group |
| Plus | New task in the selected status, or in Ideas if a group is selected |
| Bin | Delete a task, a group, or all tasks of a status, with Undo. After a task, the nearest one in its group is selected, first of the same status |
| Half-filled circle | Adjustments: rename the selected group or task, and set a task's date and time |

Tap an arrow or double-tap a group to fold it, and double-tap a task for its adjustments.
Hold a task or a group and drag it to move it; a blue line shows where it will land. Tasks can go to any status
and group, and dropped on a folded group they go to its Ideas.
Names can have several lines: their field starts with one and grows, and Enter starts a new one. The row of a task
shows all that aren't empty and grows with them, that of a group only the first, one in History the first two, and a
card on the canvas as many as fit.
A task can have a date and time, chosen with Android's own pickers and shown at the right of its row.
It gets a coloured plate there, whatever the status: green when it is at most 20 hours ahead, orange once it has passed,
and red from 12 hours on.
"Day schedule" in the "…" menu of Actions adds four tasks with times to the ideas of a group: lunch, dinner, and the
cooking of each, or only preparing if the food is there already. All are counted from the wake-up time, which is now at
first; once changed, a cross in its field sets it to now again. Tasks of the group with the same names, in English or Russian, are replaced after a question, whatever their status and date, with one Undo
for all. OK keeps the form, without the wake-up time, for the next time; Settings can reset it.
The Navigator is a canvas with the active tasks of the selected group, each in a colour of its own. Drag a task to
move it; one that was not selected shows no handles then. Tap it for handles: the corners resize it, and the round
one at the left changes its colour. Another tap hides them. Zoom up to 300 % and move around with two fingers, or use
the slider. The further you zoom in, the stronger the red border.
Settings has four interface brightnesses, two languages, English and Russian, and 24-hour or 12-hour time.
Info has Export and Import: all tasks and settings as one JSON file, for a backup or another phone. Import replaces
what is in the app. Tips, folded at first, lists the double taps, holds and other gestures, and says what to do with done tasks.
Licenses has the credits and the full licence texts of everything in the app.

History lists the deleted tasks, also those of deleted groups, with the latest on top and their dates as in
Actions. Tap one, anywhere on its row, to check or uncheck it. The round arrow puts the checked ones back in their
groups and statuses, with one Undo for all. The bin deletes them for good, without asking, but with an Undo while the
message is shown. The frame checks or unchecks all. To check several in a row, tap the first and hold the last.

## Where things are

| Path | What |
|---|---|
| `core/` | Tasks, storage, translations. No UI; the tests for logic go here |
| `core/src/schedule.rs` | The day schedule: its form, times, and replacing the last one |
| `app/src/app.rs` | State, and everything that changes tasks |
| `app/src/panels.rs` | Drawing: each panel paints itself into a rectangle |
| `core/src/card.rs` | The label colours (`Label`), and the cards of active tasks on the canvas |
| `app/src/canvas.rs` | The canvas in the Navigator: zoom, gestures, cards |
| `app/src/clock.rs` | The local time, and the colours of dates near it |
| `app/src/day.rs` | The window "Day schedule", with its number pad |
| `app/src/widgets.rs` | Controls for any dialog or panel: dropdown, checkbox with text, small button |
| `app/src/drag.rs` | Where a dragged task or group lands |
| `app/src/platform.rs` | Calls between Rust and Java |
| `app/src/touch.rs` | Repairs touch events, see below |
| `android/java/…/MainActivity.java` | Text box, date and time pickers, system bars, file picker, leaving the app |
| `scripts/build-apk.sh` | Builds and signs the APK without Gradle |

## Things that are easy to break

- **Text entry is a native Android field** (`MainActivity.askText`), because egui can't work with Android keyboards well.
  "Task adjustments" is a window of its own (`MainActivity.adjustTask`, `App::task_dialog`). The Java boxes and
  `App::dialog_frame` in `panels.rs` draw the same design: change both. The colours are sent in the same order
  in `platform.rs` (`open_box`) and `MainActivity.Colors`.
- **Ids in egui:** `Id::unique(("name", 0u8))` and `Id::unique(("name", 0usize))` are the same id, and the later control
  then takes the taps of both. `dialog_frame` uses `(id, 0)` and `(id, 1)` for its buttons.
- **The names of scheduled tasks** (`NAMES` in `schedule.rs`) are how an earlier schedule is found. If a translation
  changes, tasks with the old name are no longer replaced.
- **A tap outside a text field or interval** takes the focus from it and hides the keyboard or number pad, in the Java
  windows (`showDialog`) as in `day.rs`.
- **One dialog at a time:** `App::dialog` (`enum Dialog`) holds the open one. Java must answer every request to open
  one, also when it refuses: until then no other dialog opens.
- **Canvas:** `canvas::Content` says what it shows; only tabs with a canvas of their own change it. Areas are parts of
  the 16:10 page (0 to 1), not points. The page always has the colours of the light theme, the space beside it those of
  the current one.
- **Cards** are made by `Document::lay_out`, which `App::save` calls: save after each change to the tasks.
- **Dates** are the wall clock's, without a time zone, stored as `2027-01-07T14:00` (`core/src/when.rs`). Only
  `i18n::date_time` puts them in words; Java asks it through `dateText`.
- **JNI names:** the `Java_io_github_luminal_1apps_organizer_…` functions must match the Java package, class and method.
- **Back:** winit takes the key, so `App::back` handles it. The text box handles its own. `enableOnBackInvokedCallback`
  stays `false`: winit doesn't support the newer Back system.
- **Touches:** egui-winit sends no release when Android cancels a touch, and no move before a release. `touch.rs` adds
  both; without it a swipe can count as a tap.
- **One event loop per process:** winit can't start a second one, so `android_main` ends with `exit`, and Back moves the
  app to the background instead of closing it.
- **System bars:** the app draws behind them. Lay things out inside the `safe` rectangle in `App::ui`.

## Updating the README screenshot

Update only if the user asks

`docs/screenshot.png` shows the four themes side by side. Take it again when the main screen changes visibly:

1. Start a throwaway Android 13 emulator (see "Before committing"), 1080 × 2340, and install the current APK. Never use
   the author's own tasks: only the sample ones seen in the present screenshot.
2. Start the app once, so that it makes its file. Run `adb root`, then for each theme (`Dark`, `MediumGray`,
   `LightGray`, `Light`): `am force-stop` the app, write the sample tasks into
   `/data/data/io.github.luminal_apps.organizer/files/tasks.json` with
   `"settings":{"theme":"Dark","language":"En"}`, and start the app again. Write with `cat new.json > tasks.json` in the
   device's shell, which keeps the owner of the file.
3. Clean the status bar with Android's demo mode: `settings put global sysui_demo_allowed 1`, then broadcasts of
   `com.android.systemui.demo`: clock 10:00, full battery, Wi-Fi only, no notifications.
4. Keep the view the same in all four: Life unfolded, Work and Hobby folded, "Go to the English club" selected by a tap in the list,
   all groups on screen. Capture with `adb exec-out screencap -p`.
5. Scale each to 540 × 1170 and put them in a row in the order above, with transparent gaps of 20 pixels: 2220 × 1170 in
   all. Look at the result, and update the `alt` text in `README.md` if it no longer fits.

## Before committing

```sh
cargo fmt --check
cargo clippy --all-targets        # no warnings
cargo test
scripts/licenses.py --check
scripts/build-apk.sh              # needs ANDROID_HOME and ANDROID_NDK_HOME
```

Then try the change in an emulator, with real taps and a screenshot: on Android 13, and on Android 8 (the oldest
supported) when Java code or system bars change. Use a throwaway copy (`emulator -avd … -read-only -port 5558`), so an
emulator the author has open is left alone. Say what was tested and how.
