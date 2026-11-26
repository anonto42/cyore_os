## ADDED Requirements

### Requirement: Frame pacing is measurable
The system SHALL report, without owner action, how many frames the display pipeline (fbmirror)
and the shell's presenter actually produce per window of time, so frame-rate claims are never
guesswork again.

#### Scenario: fbmirror presents frames
- **WHEN** fbmirror has presented at least one frame since the last report, and roughly 2 seconds
  have elapsed since the window opened
- **THEN** it logs the number of frames presented and the window's actual elapsed time to its
  existing log

#### Scenario: the pipeline is idle
- **WHEN** no frame changed during a window (the screen is static or off)
- **THEN** no frame-count line is logged for that window; this is the expected signal for "idle",
  not a missing feature

#### Scenario: shell instrumentation is opt-in
- **WHEN** `CYORE_FPS` is not set in the shell's environment
- **THEN** the shell's presenter performs no extra work beyond checking that it is unset, and logs
  nothing

#### Scenario: shell instrumentation is enabled
- **WHEN** `CYORE_FPS` is set and the shell presents frames over X11
- **THEN** it logs, roughly every 2 seconds, how many frames were presented and the average
  wall-clock cost of a `present()` call during that window
