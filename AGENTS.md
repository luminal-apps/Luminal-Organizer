# Guide for AI agents

Luminal Organizer is a task organizer for Android phones with the look of an image editor's panels, in Rust with egui.

- `README.md`: what it does and how to build it.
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
- Raise `version` in `Cargo.toml` for each APK handed out; Android's version code is made from it.

## Where things are

| Path | What |
|---|---|
| `core/` | Tasks, storage, translations. No UI; the tests for logic go here |
| `app/src/app.rs` | State, and everything that changes tasks |
| `app/src/panels.rs` | Drawing: each panel paints itself into a rectangle |
| `core/src/card.rs` | Colours and places of active tasks on the canvas |
| `app/src/canvas.rs` | The canvas in the Navigator: zoom, gestures, cards |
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
