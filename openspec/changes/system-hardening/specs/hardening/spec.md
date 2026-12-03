## ADDED Requirements

### Requirement: Inbound firewall
The system SHALL drop unsolicited inbound traffic except loopback, replies, ICMP, DHCP replies, the USB rescue links, hotspot DHCP/DNS, SSH from private networks and ports the owner opened.

#### Scenario: an unlisted port
- **WHEN** a process listens on a TCP port that is not in `open_tcp` and a LAN host connects
- **THEN** the connection does not reach it, while SSH from the LAN still works

#### Scenario: SSH from a public address
- **WHEN** a host with a public IPv4 address connects to port 22
- **THEN** the packet is dropped

### Requirement: Kernel hardening
The system SHALL apply the hardening sysctls at boot.

#### Scenario: after boot
- **WHEN** the tablet has booted
- **THEN** `net.ipv4.conf.all.accept_redirects` is 0 and `fs.protected_symlinks` is 1

### Requirement: Orphans are reaped
Orphans of the core and the session SHALL be reaped instead of becoming permanent zombies.

#### Scenario: a detached child exits
- **WHEN** a process started under `cyore-ctl subreap` leaves a detached child that later exits
- **THEN** that child was reparented to the subreaper and no zombie of it remains
