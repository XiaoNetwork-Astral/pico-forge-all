//! Device transports.
//!
//! Two physical transports coexist:
//!
//! * **FIDO HID** ([`fido::HidTransport`]) — the primary CTAP2 / CTAPHID channel
//!   over USB HID. Used for normal operations (credential management, PIN,
//!   authentication). Supports both pico-fido and RS-Key firmwares.
//! * **Rescue PC/SC** ([`pcsc::PcscTransport`]) — an ISO 7816-4 APDU channel over
//!   a PC/SC smart-card reader. Used when the device is in rescue/bootloader mode
//!   or when FIDO commands are blocked (e.g. firmware version ≥ 7.4 on pico-fido).

pub mod fido;

pub mod pcsc;

pub mod ccid;
