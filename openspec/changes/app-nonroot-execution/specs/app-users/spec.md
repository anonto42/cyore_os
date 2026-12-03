## ADDED Requirements

### Requirement: Browsers run unprivileged
The normal browser SHALL run as the user `browser` and the Tor browser's Firefox as `torbrowser`, never as root.

#### Scenario: opening the Browser app
- **WHEN** the owner opens Browser, a link from another app, or a map location
- **THEN** every Firefox process runs with uid 61000 and cannot read `/root`

#### Scenario: opening the Tor browser
- **WHEN** the owner opens the Tor browser
- **THEN** its Firefox processes run with uid 61001 while tor runs as `tor`

### Requirement: Fail-closed privilege drop
A launcher SHALL NOT fall back to root when the drop fails.

#### Scenario: the user cannot be prepared
- **WHEN** the app user cannot be created or its home cannot be made
- **THEN** Firefox does not start and the reason is logged

#### Scenario: a system account is named
- **WHEN** `cyore-ctl runas` is given a user with uid below 10000 (an Android fixed id such as 1001 included) or `nobody`
- **THEN** it exits with 126 without running the command

### Requirement: Profile and downloads carried over
The first start as `browser` SHALL keep the owner's existing Firefox profile and make downloads visible in Files.

#### Scenario: first start after the update
- **WHEN** `/home/browser/.mozilla` does not exist and `/root/.mozilla` does
- **THEN** the profile is copied (the original stays) and `/root/Downloads/Browser` links to `/home/browser/Downloads`
