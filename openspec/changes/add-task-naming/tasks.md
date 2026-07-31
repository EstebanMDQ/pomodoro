## 1. Backend name state

- [x] 1.1 Add an `Option<String>` current-name field to the managed timer state,
      independent of the timer's own state variant.
- [x] 1.2 Implement `set_name(input)` that trims whitespace, caps the result at
      200 characters, and stores `None` when the result is empty, so clearing
      needs no separate command.
- [x] 1.3 Expose `get_name` and `set_name` Tauri commands for the rename window.
- [x] 1.4 Add a `display_label()` helper returning the name, or `Work` / `Rest`
      by period kind when unnamed, as the single source for all displays.
- [x] 1.5 Unit test trimming, the 200 character cap, whitespace-only clearing,
      stickiness across period transitions, and rest inheriting the current name.

## 2. Name persistence

- [x] 2.1 Persist the current name to a small file in the app data directory,
      separate from the session log, written whenever the name changes.
- [x] 2.2 Load the stored name at startup, treating missing, unreadable, or
      malformed content as no name set without failing startup.
- [x] 2.3 Persist the cleared state too, so clearing the name survives a restart
      rather than resurrecting the previous name.
- [x] 2.4 Unit test round-trip save and load, the cleared case, and that a
      corrupt file yields no name and no error.

## 3. Rename window

- [x] 3.1 Define the rename window in `tauri.conf.json`: small, non-resizable,
      always-on-top, no decorations beyond what is needed, and hidden at startup.
- [x] 3.2 Add the rename window's label to a capability in
      `src-tauri/capabilities/` granting `core:default` plus `get_name` and
      `set_name`. The existing `default.json` is scoped to `"windows": ["main"]`,
      so without this the window's IPC calls are rejected at runtime.
- [x] 3.3 Create the window once during setup and reuse it, hiding on dismiss
      rather than destroying, to keep reopening instant.
- [x] 3.4 Build the frontend view in `src/`: a single text input, no framework,
      prefilled from `get_name` and with its text selected on show.
- [x] 3.5 Wire Enter to submit via `set_name` then hide, and Escape to hide
      without applying. Do not add hide-on-blur - it misfires on
      focus-follows-mouse window managers and during macOS activation.

## 4. macOS focus handling

- [x] 4.1 Explicitly activate the application when showing the rename window, as
      an `ActivationPolicy::Accessory` app does not take focus by showing a
      window alone.
- [x] 4.2 Focus the text input on show, on every show and not only the first.
- [ ] 4.3 Manual verification: with a text editor frontmost, open the rename
      window and type - confirm every character lands in the input and none reach
      the editor.

## 5. Tray integration

- [x] 5.1 Add the Rename task item to the tray menu builder for all three states.
- [x] 5.2 Show the current label in the tray menu in full, without truncation.
- [x] 5.3 Extend the macOS tray title format to `MM:SS <name>`, truncating the
      name to at most 20 characters including the ellipsis while keeping the
      countdown fully visible.
- [x] 5.4 Refresh the tray title and menu immediately when the name changes, not
      only on the next one-second tick, observing the existing snapshot-then-
      release lock discipline.

## 6. Verification

- [ ] 6.1 Manual verification on macOS: rename while idle, while running, and
      while paused; confirm the running period's deadline is unaffected.
- [ ] 6.2 Manual verification that clearing the name restores the `Work` and
      `Rest` fallback labels in both the menu and the menu bar.
- [ ] 6.3 Manual verification that the name is still set after quitting and
      relaunching the app.
- [ ] 6.4 Manual verification on Linux: the Rename task item is present in all
      states and the window opens focused with the tray label absent.
- [ ] 6.5 Manual verification that a long name does not push other menu bar icons
      off screen.
