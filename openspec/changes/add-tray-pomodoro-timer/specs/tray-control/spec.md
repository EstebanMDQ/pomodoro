## ADDED Requirements

### Requirement: Tray-resident application

The application SHALL install a tray icon on startup and SHALL NOT display any
window on startup. The application SHALL NOT appear in the macOS Dock or the
Linux taskbar as a running windowed application.

Closing an application window SHALL NOT quit the application.

#### Scenario: Launching the application
- **WHEN** the application is launched
- **THEN** a tray icon appears
- **AND** no window is shown
- **AND** no Dock or taskbar entry is created

#### Scenario: Closing a window keeps the app alive
- **WHEN** the user closes an application window
- **THEN** the application keeps running and the tray icon remains

#### Scenario: Quitting from the tray
- **WHEN** the user selects Quit from the tray menu
- **THEN** the application exits and the tray icon is removed

### Requirement: Tray icon conveys state without text

The tray icon SHALL have a visually distinct appearance for each of the four
states: idle, work running, rest running, and paused.

The four icons SHALL differ by shape or fill, not by color alone, so they remain
distinguishable in monochrome tray themes and to color-blind users.

The application SHALL NOT rely on any text label to communicate state.

#### Scenario: Icon reflects a running work period
- **WHEN** a work period is running
- **THEN** the tray icon shows the work-running appearance

#### Scenario: Icon reflects a paused period
- **WHEN** a running period is paused
- **THEN** the tray icon changes to the paused appearance

#### Scenario: Icon returns to idle after stopping
- **WHEN** the current period is stopped
- **THEN** the tray icon shows the idle appearance

#### Scenario: State is readable without color
- **WHEN** the four state icons are rendered in a single color
- **THEN** each remains distinguishable from the other three by shape or fill

### Requirement: Countdown text where the platform supports it

On macOS the application SHALL render the remaining time of a running or paused
period as `MM:SS` text beside the menu bar icon, refreshed at least once per
second while running.

On Linux the application SHALL attempt to set the same label, and SHALL treat the
label being ignored or dropped by the desktop environment as normal operation
rather than an error condition.

When no period is active, no countdown text SHALL be displayed.

#### Scenario: Countdown visible on macOS
- **WHEN** a work period with 18 minutes and 42 seconds remaining is running on macOS
- **THEN** the menu bar shows `18:42` beside the icon

#### Scenario: Countdown updates while running
- **WHEN** a period is running on macOS
- **THEN** the displayed countdown text updates at least once per second

#### Scenario: Linux desktop ignores the label
- **WHEN** the application sets a tray label on a Linux desktop that does not render labels
- **THEN** the application continues operating normally and logs no error
- **AND** the timer state remains readable from the tray icon appearance

#### Scenario: No countdown when idle
- **WHEN** the state is idle
- **THEN** no countdown text is displayed beside the icon

### Requirement: All actions reachable from the tray menu

Every user action SHALL be reachable from the tray menu. No action SHALL be
available exclusively through a click gesture on the tray icon.

The menu SHALL offer at least start work, start rest, pause, resume, stop, and
quit, with items shown only when applicable to the current state. Later changes
MAY add further items to this menu without contradicting this requirement.

#### Scenario: Menu contents while idle
- **WHEN** the state is idle and the user opens the tray menu
- **THEN** start work, start rest, and quit are offered
- **AND** pause, resume, and stop are not offered

#### Scenario: Menu contents while running
- **WHEN** a period is running and the user opens the tray menu
- **THEN** pause, stop, and quit are offered
- **AND** resume is not offered

#### Scenario: Menu contents while paused
- **WHEN** a period is paused and the user opens the tray menu
- **THEN** resume, stop, and quit are offered
- **AND** pause is not offered

#### Scenario: No gesture-only action
- **WHEN** the desktop environment reports every tray click as the same button
- **THEN** the user can still reach every action through the tray menu

### Requirement: Menu reflects state changes

The tray menu SHALL be rebuilt and reinstalled whenever the timer state changes,
rather than mutated in place, so that desktop environments which cache menu
contents do not display stale items.

#### Scenario: Menu updates after a state transition
- **WHEN** the user starts a work period and then reopens the tray menu
- **THEN** the menu shows pause and stop rather than start work and start rest

#### Scenario: Menu updates after automatic completion
- **WHEN** a running period reaches its deadline and completes on its own
- **THEN** the tray menu returns to its idle contents without user interaction

### Requirement: The application is never invisible and unquittable

The application SHALL NOT run with no tray icon and no window, because it would
then have no user-reachable interface and could only be terminated from a
terminal.

If the tray icon cannot be created, the application SHALL show a window
explaining the platform prerequisite instead of continuing headless.

The application SHALL additionally accept a command-line flag that starts it with
a visible window, as an escape hatch on desktops where the tray icon is created
successfully but never rendered.

#### Scenario: Tray icon creation fails
- **WHEN** the application starts and the tray icon cannot be created
- **THEN** a window is shown explaining that a system tray is required and how to enable one
- **AND** the application does not run headless

#### Scenario: Escape hatch flag
- **WHEN** the application is launched with the window flag
- **THEN** a window is shown from which the application can be quit

#### Scenario: Tray host present but not rendering
- **WHEN** the tray icon is created successfully but the desktop environment renders nothing
- **THEN** the user can still reach and quit the application by relaunching with the window flag
