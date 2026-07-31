## Why

A pomodoro with no label is just a countdown. The value of the log this app will
produce comes almost entirely from knowing *what* each period was spent on, and
that name has to be captured at the moment of work, not reconstructed later.

Naming must be possible whether or not a period is running. In practice a user
starts a pomodoro first and remembers to label it a minute in, or relabels
mid-period when the work turns out to be something else. Requiring the name up
front, or locking it once started, would make the feature go unused.

This change depends on `add-tray-pomodoro-timer` for the timer and tray menu.

## What Changes

- The tray menu gains a Rename task item, available in every state, including
  idle.
- Selecting it opens a small, focused, always-on-top window with a single text
  input, prefilled with the current name.
- Confirming applies the name immediately to the active period, or to the next
  period started if none is active.
- The current name appears in the tray menu, and on macOS is appended to the menu
  bar countdown in truncated form.
- The name is sticky: it carries across periods until the user changes or clears
  it, because consecutive pomodoros usually cover the same task.
- Clearing the name returns the display to the default `Work` or `Rest` label.
- The name lives in backend state alongside the timer, so closing the rename
  window does not discard it.

## Capabilities

### New Capabilities

- `task-naming`: capturing, editing, clearing, and displaying the name attached
  to the current and next period.

### Modified Capabilities

- `tray-control`: the tray menu gains the Rename task item in all states, and the
  macOS tray title format changes to include the name.

## Impact

- `src-tauri/` - the timer state module gains a current-name field and commands
  to read and set it; the tray menu builder gains a new item and a name-aware
  title format.
- `src/` - first real use of the Vite frontend: a rename window with a text
  input, Enter to confirm and Escape to cancel.
- `tauri.conf.json` - defines the rename window (small, non-resizable,
  always-on-top, not shown at startup).
- macOS: an accessory-policy app must explicitly activate to give the rename
  window keyboard focus.

## Non-goals

- Tags, projects, categories, or any structure beyond a single free-text name.
- Autocomplete, history, or suggestions from previously used names.
- Editing the name of a period that has already finished. Corrections are made by
  editing the CSV once `add-session-csv-log` exists.
- A global hotkey for renaming.
- Per-period distinct names carried in a queue. There is one current name.
