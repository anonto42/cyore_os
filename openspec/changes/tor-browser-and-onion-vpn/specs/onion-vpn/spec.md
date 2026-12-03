## ADDED Requirements

### Requirement: Tor browser app
The system SHALL offer a "Tor browser" app, separate from the normal browser, that only connects through
the local Tor SOCKS proxy with remote DNS and SHALL NOT fall back to a direct connection.

#### Scenario: the Tor browser opens a site
- **WHEN** the Tor browser app is opened and tor has bootstrapped
- **THEN** https://check.torproject.org reports a Tor connection and the normal browser's profile is unchanged

#### Scenario: tor is not installed
- **WHEN** the Tor browser app is opened and the tor binary is missing
- **THEN** a local page explains how to install it and no page loads over the direct network

### Requirement: Onion VPN profile
The VPN SHALL always list a built-in profile `onion` of kind `tor` that cannot be imported over or removed.

#### Scenario: the profile list
- **WHEN** the VPN status is read
- **THEN** `profiles` contains `{name: "onion", kind: "tor"}`, and `vpn_remove {name: "onion"}` is refused

### Requirement: Onion routing
When the onion profile is on, the system SHALL send all outbound TCP through the Tor TransPort and all DNS
through the Tor DNSPort, and SHALL reject every other outbound packet except loopback, DHCP, the hotspot
interface, the LAN and tor's own traffic.

#### Scenario: onion routing is turned on
- **WHEN** `vpn {on: true, profile: "onion"}` succeeds
- **THEN** the status is `on` with kind `tor`, the `nat` table has the `CYORE_TOR` chain and `filter` has the reject chain

#### Scenario: tor dies while on
- **WHEN** the tor process is killed while onion routing is on
- **THEN** outbound internet traffic stays blocked until tor is back or the VPN is turned off

### Requirement: Clean onion teardown
Turning the onion VPN off or a failed start SHALL remove its `nat` and `filter` chains and restore routes and DNS.

#### Scenario: onion routing is turned off
- **WHEN** the onion VPN is turned off
- **THEN** `iptables -S` and `iptables -t nat -S` have no CYORE chain and resolv.conf equals the saved file
