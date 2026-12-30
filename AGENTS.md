# Guide for AI agents

Luminal Organizer is a task organizer for Android phones with the look of an image editor's panels, in Rust with egui.

- `README.md`: what it does and how to build it.
- `Concept.md`: the author's own words and decisions. Read it before changing behaviour, and add new decisions to it.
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
- Copied icons, fonts and code need a line in `app/assets/ATTRIBUTION.md`, with their licence file. The look comes from
  PhotoCraft and craft-libs (MIT OR Apache-2.0). They are references, not dependencies: `craft-ui` pulls in over 800
  crates and patched forks of egui and winit.
- Raise `version` in `Cargo.toml` for each APK handed out; Android's version code is made from it.

## Where things are

| Path | What |
|---|---|
| `core/` | Tasks, storage, translations. No UI; the tests for logic go here |
| `app/src/app.rs` | State, and everything that changes tasks |
| `app/src/panels.rs` | Drawing: each panel paints itself into a rectangle |
| `app/src/platform.rs` | Calls between Rust and Java |
| `app/src/touch.rs` | Repairs touch events, see below |
| `android/java/…/MainActivity.java` | Text box, system bars, leaving the app |
| `scripts/build-apk.sh` | Builds and signs the APK without Gradle |

## Things that are easy to break

- **Text entry is a native Android field** (`MainActivity.askText`), because egui can't work with Android keyboards well.
  The Java box and `App::dialog` in `panels.rs` draw the same design: change both. The colour array has the same order
  in `platform.rs` and in Java.
- **JNI names:** the `Java_io_github_luminal_1apps_organizer_…` functions must match the Java package, class and method.
- **Back:** winit takes the key, so `App::back` handles it. The text box handles its own. `enableOnBackInvokedCallback`
  stays `false`: winit doesn't support the newer Back system.
- **Touches:** egui-winit sends no release when Android cancels a touch, and no move before a release. `touch.rs` adds
  both; without it a swipe can count as a tap.
- **One event loop per process:** winit can't start a second one, so `android_main` ends with `exit`, and Back moves the
  app to the background instead of closing it.
- **System bars:** the app draws behind them. Lay things out inside the `safe` rectangle in `App::ui`.

## Before committing

```sh
cargo fmt --check
cargo clippy --all-targets        # no warnings
cargo test
scripts/build-apk.sh              # needs ANDROID_HOME and ANDROID_NDK_HOME
```

Then try the change in an emulator, with real taps and a screenshot: on Android 13, and on Android 8 (the oldest
supported) when Java code or system bars change. Use a throwaway copy (`emulator -avd … -read-only -port 5558`), so an
emulator the author has open is left alone. Say what was tested and how.
