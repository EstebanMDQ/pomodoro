## ADDED Requirements

### Requirement: Notification when a period ends

The application SHALL display a desktop notification when a work or rest period
reaches its deadline. The notification SHALL identify which kind of period ended.

No notification SHALL be shown when a period is stopped early by the user, nor
when a period is paused.

#### Scenario: Work period completes
- **WHEN** a running work period reaches its deadline
- **THEN** a desktop notification announces that the work period ended

#### Scenario: Rest period completes
- **WHEN** a running rest period reaches its deadline
- **THEN** a desktop notification announces that the rest period ended

#### Scenario: User stops a period early
- **WHEN** the user stops a running period before its deadline
- **THEN** no notification is shown

#### Scenario: Paused period produces no notification
- **WHEN** a period is paused past what would have been its original deadline
- **THEN** no notification is shown

#### Scenario: Exactly one notification per period
- **WHEN** a period completes and the display refresh runs several more times
- **THEN** exactly one notification was shown for that period

### Requirement: Honest reporting of periods that ended during sleep

The notification SHALL state the actual end time of a period whose deadline
passed while the machine was suspended, rather than implying the period ended at
the moment the notification appeared.

#### Scenario: Notification after a long suspend
- **WHEN** a work period's deadline passed 3 hours ago while the machine was suspended
- **THEN** the notification shown on wake states the time at which the period actually ended

### Requirement: Degrading without notification permission

If the operating system denies notification permission, the application SHALL
continue to run and keep accurate time. Period completion SHALL remain observable
through the tray icon returning to its idle appearance.

#### Scenario: Notification permission denied
- **WHEN** notification permission is denied and a work period completes
- **THEN** the application does not crash or block
- **AND** the tray icon changes to the idle appearance
- **AND** the timer state becomes idle
