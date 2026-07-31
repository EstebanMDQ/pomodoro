## MODIFIED Requirements

### Requirement: Period state machine

The application SHALL maintain exactly one current timer state at a time, which
is one of: `Idle`, `Running`, or `Paused`. A `Running` or `Paused` state SHALL
carry a period kind of either `Work` or `Rest`.

Starting a period while another is active SHALL replace the active period, and
the replaced period SHALL be recorded as stopped early rather than discarded.

#### Scenario: Starting a work period from idle
- **WHEN** the state is `Idle` and the user starts a work period
- **THEN** the state becomes `Running` with kind `Work` and a deadline 25 minutes from now

#### Scenario: Starting a rest period from idle
- **WHEN** the state is `Idle` and the user starts a rest period
- **THEN** the state becomes `Running` with kind `Rest` and a deadline 5 minutes from now

#### Scenario: Starting a period while one is already running
- **WHEN** a work period has been running for 10 minutes and the user starts a rest period
- **THEN** the work period is recorded as aborted with approximately 600 seconds of duration
- **AND** the state becomes `Running` with kind `Rest` and a deadline 5 minutes from now

#### Scenario: Replacing a paused period
- **WHEN** a period is `Paused` and the user starts a new period
- **THEN** the paused period is recorded as aborted with the duration it actually ran
- **AND** the new period starts

#### Scenario: Stopping a running period
- **WHEN** a period is `Running` or `Paused` and the user stops it
- **THEN** the state becomes `Idle`

#### Scenario: Stop is unavailable when idle
- **WHEN** the state is `Idle`
- **THEN** no stop, pause, or resume action is offered to the user
