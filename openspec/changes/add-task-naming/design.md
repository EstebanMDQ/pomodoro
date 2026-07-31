## Context

`add-tray-pomodoro-timer` established a tray-resident app whose timer state is
owned by Rust and whose webview windows are incidental and usually closed. This
change introduces the first window that actually matters to the product, and
therefore the first place where the "windows are pure views" rule is tested.

The original request was that clicking the title should open the rename prompt.
That was rejected during stack selection because left-click and right-click are
not reliably distinguishable across Linux desktop environments, and overloading a
click that conventionally opens the tray menu would break on exactly the desktops
that are already the weakest link. The rename action is a menu item instead.

## Goals / Non-Goals

**Goals:**

- Let the user set or change the name at any time, running or idle.
- Keep the interaction to: open menu, click Rename task, type, press Enter.
- Show the current name where the user already looks - the tray menu, and the
  macOS menu bar.
- Keep the name in backend state so no window lifecycle can lose it.

**Non-Goals:**

- Structured metadata: tags, projects, clients, estimates.
- Name history, autocomplete, or reuse suggestions.
- Retroactive editing of finished periods.
- A global hotkey.

## Decisions

### The name is sticky across periods

The alternative - clearing the name when a period ends - was rejected. Real usage
is several consecutive pomodoros on one task, so clearing would force a rename
before every single period and the feature would be abandoned within a day.

The cost is the opposite failure: a stale name silently attached to a period that
is actually different work. This is accepted because it is visible. The name is
displayed in the tray menu and in the menu bar, so a wrong name is on screen the
whole time rather than discovered later in a CSV.

Rest periods inherit the same name. A rest between two pomodoros on the same task
is legitimately part of that task's block, and forcing a distinct rest label would
be busywork.

### One current name, not a per-period queue

Setting a name during a running period changes *that* period's name, and also
becomes the default for the next. There is no separate "name for the next period"
slot. A single mutable field is simpler to reason about and matches the sticky
behavior; a queue would introduce a state the user cannot see and therefore
cannot predict.

### Rename is a window, not a native dialog

Tauri exposes no cross-platform text-input dialog. The options were shelling out
to `osascript` and `zenity`, or using a webview window. Shelling out means two
divergent code paths, a hard dependency on `zenity` being installed, and no
control over appearance. A small webview window is one code path on both
platforms and reuses the frontend that already exists in the scaffold.

The window is created once and hidden on cancel or confirm, rather than created
and destroyed each time. Creating a webview costs hundreds of milliseconds, which
is very noticeable on an action meant to take two seconds.

### Escape and confirm are the only ways out; no hide-on-blur

Dismissing the rename window when it loses focus is tempting, and wrong here. On
focus-follows-mouse Linux window managers the window would vanish as the pointer
crossed it. On macOS the explicit activation an accessory app needs in order to
take focus can itself produce a transient blur, dismissing the window during the
act of opening it.

Enter confirms, Escape cancels. Both are unambiguous and neither can fire by
accident.

### The name is persisted to its own small file

The name is sticky across periods by design. If it were in-memory only it would
still be cleared on every launch, so anyone who shuts down at the end of the day
would retype it every morning - which reintroduces exactly the friction that
stickiness exists to remove.

It is stored in its own small file in the app data directory, deliberately not in
the session log. The log is an append-only record of the past; the current name
is mutable present state, and mixing the two would mean rewriting log files.

A missing or malformed file is treated as no name set. This state is worth
nothing and must never be a reason the app fails to start.

### Truncate in the menu bar, full text in the menu

Menu bar width is a shared and scarce resource; an unbounded name would push
other apps' icons off screen. The tray title truncates to a fixed character
budget with an ellipsis. The tray menu, which has no such constraint, shows the
full name. This means the menu bar is a hint and the menu is the source of truth.

### Empty name means unnamed, not empty string

Submitting an empty or whitespace-only input clears the name. Display then falls
back to `Work` or `Rest`. This gives clearing an obvious gesture - select all,
delete, Enter - without a separate Clear command in the menu.

## Risks / Trade-offs

- **A stale sticky name mislabels a period.** The core trade-off of stickiness.
  Mitigated by always showing the current name in the menu bar and tray menu,
  never hiding it. Not fully preventable, and accepted.

- **Keyboard focus for an accessory app on macOS.** With `ActivationPolicy::
  Accessory` the app has no Dock presence, and showing a window does not reliably
  give it keyboard focus. The rename window must explicitly activate the app and
  focus the input, or the user types into whatever was previously frontmost -
  which is worse than useless, since it inserts text into their actual work.
  This needs explicit verification on macOS, not just a `set_focus` call.

- **Always-on-top is intrusive.** Necessary, because an accessory app's window
  can otherwise appear behind the editor the user is looking at, where they will
  never find it. Mitigated by the window being small and dismissible with Escape.

- **Behavior across sleep/wake.** Nothing in this change is time-dependent, so
  suspend and resume have no effect on the name or on persistence. The one case
  worth naming: if the machine sleeps with the rename window open, it is still
  open and still focused on wake, showing a name that may now belong to a period
  that completed during the suspend. Harmless - confirming still applies the name
  to whatever is current, which is the same behavior as renaming at any other
  time.

- **The window is created eagerly at startup.** Reusing one hidden window makes
  reopening instant, at the cost of paying webview creation on every app launch
  even for users who never rename anything. Accepted: startup happens once per
  day, renaming happens many times.

- **Renaming mid-period makes the eventual CSV ambiguous.** A period that was
  called one thing for 20 minutes and another for 5 is recorded under only the
  final name. Accepted: recording a name-change history would be far more
  machinery than the problem justifies, and the final name is usually the correct
  one because that is when the user realized what they were doing.

- **Rest periods inherit a work task's name.** Reading the CSV, a rest labeled
  "Write specs" could be misread as work. Mitigated by the period kind being a
  separate column, so the two are never confused by anything reading the file
  correctly.

- **Long names on Linux.** With no menu bar text on most Linux desktops, the name
  is visible only after opening the tray menu. Degraded but not broken, and
  consistent with the existing rule that the icon carries state on Linux.
