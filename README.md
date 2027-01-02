# <img src="docs/icon.png" width="30" align="absmiddle" alt=""> Luminal Organizer

A task organizer for Android phones and tablets, inspired by the Adobe Photoshop UI. If you are used to working in the editor, you will get into a productive mood!

<p align="center">
  <img src="docs/screenshot.png" alt="The app in its four color themes: the Navigator on top with active tasks as colored rectangles, and groups of tasks in the Actions panel below">
</p>

**Alpha stage:** the app is in early development. Some parts are still placeholders, and things may change.

**No permissions:** the app asks for none, not even internet access. Your tasks stay on your device unless you export them.

**Languages:** English and Russian. Want to add your own? Feel free to use a coding agent to open a pull request: all texts are in [core/src/i18n.rs](core/src/i18n.rs).

The icons and styles come from [PhotoCraft](https://github.com/storytold/photocraft), an open-source reimplementation of Photoshop, and its [craft-libs](https://github.com/storytold/craft-libs).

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
