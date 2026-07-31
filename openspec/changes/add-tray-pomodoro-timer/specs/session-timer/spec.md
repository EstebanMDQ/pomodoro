## ADDED Requirements

### Requirement: Period state machine

The application SHALL maintain exactly one current timer state at a time, which
is one of: `Idle`, `Running`, or `Paused`. A `Running` or `Paused` state SHALL
carry a period kind of either `Work` or `Rest`.

Starting a period while another is active SHALL replace the active period, and
the replaced period SHALL be treated as stopped early.

#### Scenario: Starting a work period from idle
- **WHEN** the state is `Idle` and the user starts a work period
- **THEN** the state becomes `Running` with kind `Work` and a deadline 25 minutes from now

#### Scenario: Starting a rest period from idle
- **WHEN** the state is `Idle` and the user starts a rest period
- **THEN** the state becomes `Running` with kind `Rest` and a deadline 5 minutes from now

#### Scenario: Starting a period while one is already running
- **WHEN** a work period is `Running` and the user starts a rest period
- **THEN** the work period is discarded as stopped early
- **AND** the state becomes `Running` with kind `Rest` and a deadline 5 minutes from now

#### Scenario: Stopping a running period
- **WHEN** a period is `Running` or `Paused` and the user stops it
- **THEN** the state becomes `Idle`

#### Scenario: Stop is unavailable when idle
- **WHEN** the state is `Idle`
- **THEN** no stop, pause, or resume action is offered to the user

### Requirement: Period provenance fields

A `Running` or `Paused` period SHALL additionally carry the instant at which it
was started and the total time it has actually spent running, so that a later
change can record a period without reconstructing its history.

Accumulated running time SHALL exclude time spent paused. The start instant SHALL
NOT change when a period is paused, resumed, or renamed.

#### Scenario: Start instant is retained
- **WHEN** a period is started, paused, resumed, and renamed
- **THEN** its start instant is still the moment it was originally started

#### Scenario: Accumulated running time excludes pauses
- **WHEN** a period runs 5 minutes, is paused 30 minutes, and then runs 5 more minutes
- **THEN** its accumulated running time is approximately 10 minutes

#### Scenario: Accumulated running time at natural completion
- **WHEN** a 25 minute work period runs to its deadline without ever being paused
- **THEN** its accumulated running time is approximately 25 minutes

### Requirement: Wall-clock timekeeping

A `Running` period SHALL store an absolute end instant computed once when the
period starts. Remaining time SHALL always be derived by subtracting the current
instant from the stored end instant.

The application SHALL NOT compute remaining time by decrementing a counter on a
recurring interval.

#### Scenario: Remaining time is derived, not accumulated
- **WHEN** a 25 minute work period has been running for 10 minutes
- **THEN** the reported remaining time is 15 minutes, computed from the stored end instant

#### Scenario: Missed refresh ticks do not affect correctness
- **WHEN** the periodic display refresh fails to fire for 30 seconds
- **THEN** the next reported remaining time is still correct relative to the stored end instant

### Requirement: Survival across system sleep

The timer SHALL remain correct when the host machine suspends and resumes.

When a period's end instant has already passed at the moment the application next
evaluates it, the period SHALL be treated as having completed at its stored end
instant, not at the time of evaluation.

#### Scenario: Machine sleeps and wakes before the period ends
- **WHEN** a 25 minute work period is started, the machine sleeps for 5 minutes, and then wakes
- **THEN** the remaining time reflects 5 minutes of elapsed wall-clock time during sleep

#### Scenario: Machine sleeps past the end of the period
- **WHEN** a 25 minute work period is started and the machine sleeps for 3 hours
- **THEN** on wake the period is reported as completed
- **AND** its completion instant is the original 25 minute deadline, not the wake time
- **AND** the period is not reported as having lasted 3 hours

### Requirement: Behavior across system clock changes

The timer SHALL bound the effect of a system clock change on a running period.

A backwards clock jump SHALL NOT extend a period indefinitely, and a forwards
clock jump SHALL NOT be recorded as time actually worked. Accumulated running
time SHALL never decrease and SHALL never be negative.

#### Scenario: Clock jumps backwards during a period
- **WHEN** the system clock moves backwards by 1 hour during a running work period
- **THEN** the period does not gain an extra hour of remaining time

#### Scenario: Clock jumps forwards past the deadline
- **WHEN** the system clock moves forwards by 3 hours during a running work period
- **THEN** the period completes
- **AND** its accumulated running time does not include the 3 hour jump

#### Scenario: Accumulated running time is monotonic
- **WHEN** any sequence of clock changes occurs during a period
- **THEN** the period's accumulated running time never decreases and is never negative

### Requirement: Pause and resume

A `Running` period SHALL be pausable. A `Paused` period SHALL store the remaining
duration rather than an end instant. Resuming SHALL compute a new end instant as
the current instant plus the stored remaining duration.

Paused time SHALL NOT count toward the period's duration.

#### Scenario: Pausing a running period
- **WHEN** a work period with 12 minutes remaining is paused
- **THEN** the state becomes `Paused` with 12 minutes remaining
- **AND** the remaining time no longer decreases

#### Scenario: Resuming a paused period
- **WHEN** a period paused with 12 minutes remaining is resumed
- **THEN** the state becomes `Running` with an end instant 12 minutes from now

#### Scenario: Repeated pause and resume does not drift
- **WHEN** a period is paused and resumed 10 times in succession
- **THEN** the total remaining time lost is under one second

#### Scenario: Paused period does not expire
- **WHEN** a period is paused with 1 minute remaining and 10 minutes pass
- **THEN** the period is still `Paused` with 1 minute remaining and has not completed

### Requirement: Deadline takes precedence over a late stop

When the user stops a period whose deadline has already passed, the period SHALL
be treated as having completed at its deadline rather than as stopped early.

#### Scenario: Stop arrives after the deadline
- **WHEN** a work period's deadline passed 2 seconds ago and the user selects stop
- **THEN** the period is treated as completed at its deadline, not as stopped early

#### Scenario: Stop arrives before the deadline
- **WHEN** a work period has 3 minutes remaining and the user selects stop
- **THEN** the period is treated as stopped early

#### Scenario: A period resolves exactly once
- **WHEN** the deadline passes and the user selects stop at nearly the same moment
- **THEN** the period is resolved exactly once, either as completed or as stopped early, never both

### Requirement: Timer state ownership

Timer state SHALL be owned by the Rust backend and SHALL NOT depend on any
webview window being open. Opening or closing any application window SHALL NOT
alter the timer state.

#### Scenario: Timer survives window closure
- **WHEN** a work period is running and every application window is closed
- **THEN** the period continues running and completes at its scheduled end instant

#### Scenario: A newly opened window reflects current state
- **WHEN** a window is opened while a work period has 8 minutes remaining
- **THEN** that window displays 8 minutes remaining for a work period

### Requirement: No timer state survives process exit

A period that is active when the process exits SHALL NOT be resumed on the next
launch. The application SHALL start `Idle` every time.

#### Scenario: Restart begins idle
- **WHEN** the application exits with a work period running and is then relaunched
- **THEN** the timer state is `Idle` and no period is running
