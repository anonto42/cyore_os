## ADDED Requirements

### Requirement: Microphone source for apps

The system SHALL offer a PulseAudio source "Microphone" (`cyore_mic`) as the default source, fed from
the codec capture PCM only while at least one app records from it.

#### Scenario: an app records
- **WHEN** an app opens a recording stream on the default source
- **THEN** cyore-mic starts arecord on hw:0,1 and the app receives microphone audio

#### Scenario: the last app stops
- **WHEN** the last recording stream on cyore_mic closes
- **THEN** arecord stops and the capture PCM is closed

#### Scenario: the speaker keeps playing
- **WHEN** the default source is the Microphone
- **THEN** the speaker bridge still records cyore.monitor, and is restarted if it is not
