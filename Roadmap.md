# Roadmap

What Luminal Organizer doesn't do yet. The order is not decided. Ideas marked *suggested* come from Claude and
are not agreed on.

## Already in the app as placeholders

- **Layers tab**: empty for now, see below.

## New features

- **Layers**: a tab for any type of data. Pixel layers to store images. Text layers to store notes. Groups.
  - The Navigator's canvas plays a completely different role there: it shows the content of the selected layer, such as
    a note, instead of the active tasks.
  - The canvas follows the open panel. Actions shows the active tasks, and Layers the selected layer. The other panels
    (History, Info, Settings) keep what was shown last: from Actions to Settings it still shows the tasks, from Layers
    to Settings the same layer.
  - The code is ready for this: `canvas::Content` in `app/src/canvas.rs` gets a second kind of content.
  - Share target for both text and images.

## Decided against

- The `«` button that collapses the panels.
- The canvas in full screen, also when the phone is turned: it has the full width already.
- Opening "Task adjustments" by a double tap on the canvas.
