# Tasks: Bangladesh SIM USSD & Contacts Support

## Host checks
- [x] Add `PhoneUssd` / `PhoneUssdCancel` / `PhoneSimContacts` IPC commands and `UssdStatus` / `PhoneStatus.ussd` to `cyore-proto`
- [x] Add `+CUSD:` and `+CPBR:` parsers (including UCS-2 hex decoding) to `crates/cyore-core/src/phone/parse.rs`
- [x] Implement `Op::Ussd`, `Op::UssdCancel`, and `Op::SimContactsRange`/`Op::SimContactsRead` in `crates/cyore-core/src/phone/mod.rs` and wire them in `crates/cyore-core/src/daemon.rs`
- [x] Wire USSD response display and "SIM" contacts button in `crates/cyore-shell` (`app.rs`, `phone_ui.rs`, `app/phone_flow.rs`)
- [x] Run `bash scripts/check.sh` and confirm `ALL CHECKS PASSED`

## Device checks
- [x] Deploy `cyore-core`, `cyore-shell` to tablet (`192.168.0.106`) via `scripts/deploy.sh`
- [x] Verify `cyore-core` and `cyore-shell` are live and responsive
