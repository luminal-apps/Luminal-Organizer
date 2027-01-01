# Roadmap

What Luminal Organizer doesn't do yet. The order is not decided. Ideas marked *suggested* come from Claude and
are not agreed on.

## Already in the app as placeholders

- **Layers tab**: empty for now, see below.
- **Info tab**: has Export and Import; what else goes there is not decided.

## New features

- **Day schedule from the wake-up time**: a function that adds a set of scheduled tasks counted from when you woke up.
  For example breakfast immediately, cooking after 5 hours, lunch after cooking.
  - Open question: where to put it. An "fx" button would fit the style, but is too much for a single entry.
    *Suggested:* the "…" menu of the Actions panel until there are more functions, then an "fx" button.
- **Inactive tasks move to Ideas**: an active task that has not been selected for a set time moves from Active to Ideas
  by itself. Should show "*" before the name as a warning that it should be "bumped"
  - Open questions: how long, whether it can be turned off, and whether tasks with a date are left alone.
- **Layers**: a tab for any type of data. Pixel layers to store images. Text layers to store notes. Groups.
  - The Navigator's canvas plays a completely different role there: it shows the content of the selected layer, such as
    a note, instead of the active tasks.
  - The canvas follows the open panel. Actions shows the active tasks, and Layers the selected layer. The other panels
    (History, Info, Settings) keep what was shown last: from Actions to Settings it still shows the tasks, from Layers
    to Settings the same layer.
  - The code is ready for this: `canvas::Content` in `app/src/canvas.rs` gets a second kind of content.
- **Info about not obvious features**: goes into info panel

## Decided against

- The `«` button that collapses the panels.
- The canvas in full screen, also when the phone is turned: it has the full width already.
- Opening "Task adjustments" by a double tap on the canvas.
