## ADDED Requirements

### Requirement: Log access menu items

The tray menu SHALL include an item to open the current month's CSV and an item
to reveal the folder containing the session files. Both SHALL be available in
every timer state.

#### Scenario: Items present while idle
- **WHEN** the timer is idle and the user opens the tray menu
- **THEN** items to open this month's CSV and to reveal the data folder are offered

#### Scenario: Items present while running
- **WHEN** a period is running and the user opens the tray menu
- **THEN** both log access items are still offered

#### Scenario: Opening the log does not disturb the timer
- **WHEN** a period is running and the user opens the current month's CSV
- **THEN** the period continues running with its deadline unchanged

### Requirement: Quitting resolves the active period before exit

Selecting Quit from the tray menu SHALL record any active period before the
process exits, rather than discarding it.

#### Scenario: Quit records the active period
- **WHEN** a period is running and the user selects Quit
- **THEN** the period is recorded before the application exits

#### Scenario: Quit still exits promptly
- **WHEN** the user selects Quit
- **THEN** the application exits without waiting indefinitely on the write
