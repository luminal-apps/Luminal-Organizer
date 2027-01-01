# <img src="docs/icon.png" width="30" align="absmiddle" alt=""> Luminal Organizer

A task organizer for Android phones and tablets, inspired by the Adobe Photoshop UI. If you are used to working in the editor, you will get into a productive mood!

<p align="center">
  <img src="docs/screenshot.png" alt="The app in its four color themes: the Navigator on top with active tasks as colored rectangles, and groups of tasks in the Actions panel below">
</p>

**Alpha stage:** the app is in early development. Some parts are still placeholders, and things may change.

**No permissions:** the app asks for none, not even internet access. Your tasks stay on your device unless you export them.

The icons and styles come from [PhotoCraft](https://github.com/storytold/photocraft), an open-source reimplementation of Photoshop, and its [craft-libs](https://github.com/storytold/craft-libs).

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
A task can have a date and time, chosen with Android's own pickers and shown at the right of its row.
The Navigator is a canvas with the active tasks of the selected group, each in a colour of its own. Drag a task to
move it. Tap the selected task for handles: the corners resize it, and the round one at the left changes its colour.
Another tap hides them. Zoom up to 300 % and move around with two fingers, or use the
slider. The further you zoom in, the stronger the red border.
Settings has four interface brightnesses, two languages, English and Russian, and 24-hour or 12-hour time.
Info has Export and Import: all tasks and settings as one JSON file, for a backup or another phone. Import replaces
what is in the app. Tips, folded at first, lists the double taps, holds and other gestures.
Licenses has the credits and the full licence texts of everything in the app.

History lists the deleted tasks, also those of deleted groups, with the latest on top. Tap one to put it back
in its group and status, with Undo. The bin deletes the checked ones for good, without asking, and the frame
checks or unchecks all. To check several in a row, tap the checkbox of the first and hold the last.

Further plans are in [Roadmap.md](Roadmap.md).

## Build

Android 8 or newer, on 64-bit and 32-bit ARM and x86-64. You need Rust with the targets
`aarch64-linux-android`, `armv7-linux-androideabi` and `x86_64-linux-android`, a JDK, `zip`, and the
Android SDK (build-tools, platform 36) and NDK.

```sh
export ANDROID_HOME=… ANDROID_NDK_HOME=…
scripts/build-apk.sh              # build/luminal-organizer.apk
cargo test                        # task logic and storage
cargo run -p organizer-app          # preview in a desktop window
```

The APK is signed with Android's debug key unless `KEYSTORE`, `KEYSTORE_PASS` and `KEY_ALIAS` are set.

## Layout

- `core/`: tasks, storage (one JSON file) and translations, without any UI.
- `app/`: the interface, drawn with [egui](https://github.com/emilk/egui).
- `android/`: the manifest, resources and a small Java activity for text entry, date pickers and system bars.

Third-party icons, fonts and colours are listed in [app/assets/ATTRIBUTION.md](app/assets/ATTRIBUTION.md).
