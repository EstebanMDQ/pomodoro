## ADDED Requirements

### Requirement: Rename task menu item

The tray menu SHALL include a Rename task item in every timer state, including
idle. Selecting it SHALL show the rename window.

#### Scenario: Rename offered while idle
- **WHEN** the timer is idle and the user opens the tray menu
- **THEN** a Rename task item is offered

#### Scenario: Rename offered while running
- **WHEN** a period is running and the user opens the tray menu
- **THEN** a Rename task item is offered

#### Scenario: Rename offered while paused
- **WHEN** a period is paused and the user opens the tray menu
- **THEN** a Rename task item is offered

## MODIFIED Requirements

### Requirement: Countdown text where the platform supports it

On macOS the application SHALL render the remaining time of a running or paused
period as `MM:SS` text beside the menu bar icon, refreshed at least once per
second while running. When a task name is set, it SHALL be appended after the
countdown, truncated to at most 20 characters including an ellipsis when longer.

On Linux the application SHALL attempt to set the same label, and SHALL treat the
label being ignored or dropped by the desktop environment as normal operation
rather than an error condition.

When no period is active, no countdown text SHALL be displayed.

#### Scenario: Countdown visible on macOS
- **WHEN** a work period with 18 minutes and 42 seconds remaining is running on macOS
- **THEN** the menu bar shows `18:42` beside the icon

#### Scenario: Countdown with a task name
- **WHEN** a work period named `Write specs` has 18 minutes and 42 seconds remaining on macOS
- **THEN** the menu bar shows `18:42` followed by `Write specs`

#### Scenario: Long name is truncated in the menu bar
- **WHEN** the running period has a 60 character name
- **THEN** at most 20 characters of it are shown, ending in an ellipsis
- **AND** the countdown remains fully visible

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
