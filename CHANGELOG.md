# Changelog

All notable changes to `smartcard_manager` will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.2.2] - 2026-12-01

### Changed

- Replaced the 1.5-second card-presence polling loop with zero-polling, event-driven monitoring (`wait_for_slot_event_blocking`) via PKCS#11 `C_WaitForSlotEvent`, falling back to PC/SC `SCardGetStatusChange` / `SCardCancel` (including `SCARD_PNP_NOTIFICATION` reader attach/detach detection).
- Switched background card monitor and PIN/PUK operation callbacks in `src/ui/window.rs` and `src/ui/tab_pin.rs` from `std::sync::mpsc` + `glib::spawn_future_local` to non-blocking `glib::MainContext::default().invoke(...)` UI updates.
- Updated the `smartcard_driver` dependency from `v0.1.0` to `v0.2.0` for PC/SC event primitives.
- Updated the Debian package dependency in `scripts/build-deb.sh` to `ate-pkcs11 (>= 0.2.0)`.
- Updated `README.md`, About dialog version, and startup log banner to `0.2.2`.

### Added

- Graceful shutdown handling (`shutdown_pkcs11_events`) on window close to cancel active PC/SC waits and call `C_Finalize`.
- Unit tests in `src/card_engine.rs` (`test_wait_respects_stop_flag`, `test_card_state_equality_and_sha1`).

## [0.2.1] - 2026-12-01

### Added

- Initial public release of `smartcard_manager`, a native Rust + GTK4 desktop manager for Modello ATe and CNS smart cards on Linux.
- Card Holder viewer (`src/ui/tab_identity.rs`) reading CNS personal and service/military data (`EF_DATI_PERSONALI`, `EF_DATI_AGGIUNTIVI`, `EF_DATI_VARIABILI`).
- X.509 certificate inspector and PEM/DER exporter (`src/ui/tab_certificates.rs`) with SHA-1 and SHA-256 fingerprint calculation and copy actions.
- Dual Card PIN and Qualified Signature PIN/PUK verification, change, and unblock workflows (`src/ui/tab_pin.rs`, `src/ui/dialogs.rs`).
- Hardware and PKCS#11 / PC/SC diagnostics (`src/ui/tab_hardware.rs`, `src/ui/tab_system.rs`) for `libate_pkcs11.so`, `pcscd`, `pkcs11-tool`, and `ldd`.
- Live runtime Italian / English UI language switcher (`src/i18n.rs`, auto-detecting `LC_ALL`, `LC_MESSAGES`, and `LANG`).
- Event Log & Operation Console with timestamps, Clear, and Copy Log actions, plus Debian `.deb` build script (`scripts/build-deb.sh`).

### Changed

- Removed the vendored `vendor/ate_pkcs11` crate and switched to the external [`smartcard_driver`](https://github.com/corradoproietti/smartcard_driver) (`v0.1.0`) dependency.

[0.2.2]: https://github.com/corradoproietti/smartcard_manager/compare/v0.2.1...v0.2.2
[0.2.1]: https://github.com/corradoproietti/smartcard_manager/releases/tag/v0.2.1
