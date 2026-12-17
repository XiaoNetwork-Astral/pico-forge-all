//! Firmware-type abstraction layer.
//!
//! This module provides the [`FirmwareTrait`] trait and two concrete
//! implementations ([`PicoFidoFirmware`], [`RSKeyFirmware`]) that
//! encapsulate per-firmware capability gating. The trait methods are
//! checked throughout [`crate::hal::io`] to select the correct command
//! path for each operation.
//!
//! ## Detection
//!
//! Firmware type is identified from the authenticator's AAGUID. The AAGUID
//! constants live in [`crate::hal::types`]. LK-ONE shares pico-fido's AAGUID
//! and is treated as a pico-fido variant.
//!
//! ## Trait methods
//!
//! | Method | What it gates |
//! |---|---|
//! | `supports_legacy_fido_hardware_config` | Whether the device accepts legacy `vendorPrototype` 0xFF commands for hardware config (pico-fido ≤ 7.2, or RS-Key which uses a separate `0x41` path). |
//! | `supports_fido_config_write` | Whether `authenticatorConfig` + `vendorPrototype` writes can be used for config. |
//! | `supports_rs_key_vendor_command` | Whether RS-Key-specific vendor commands (0x05 etc.) are available. |

pub mod applets;
pub mod picofido;
pub mod rskey;

pub use picofido::*;
pub use rskey::*;

use crate::hal::common::FirmwareVersion;
use crate::hal::types::*;

/// Dispatch enum wrapping a concrete firmware implementation.
///
/// Most callers interact through the [`FirmwareTrait`] methods rather
/// than matching on variants directly.
#[derive(Debug, Clone)]
pub enum AnyFirmware {
    PicoAll(PicoFidoFirmware),
    PicoFido(PicoFidoFirmware),
    RSKey(RSKeyFirmware),
}

/// Capability gating per firmware variant.
///
/// Each method queries a static or version-derived capability flag.
/// The concrete implementations in [`PicoFidoFirmware`] and
/// [`RSKeyFirmware`] encode the known compatibility boundaries for
/// each firmware.
pub trait FirmwareTrait {
    /// Whether the firmware accepts legacy FIDO hardware-config commands.
    fn supports_legacy_fido_hardware_config(&self) -> bool;
    /// Whether the firmware accepts FIDO config writes.
    fn supports_fido_config_write(&self) -> bool;
    /// Whether RS-Key-specific vendor commands are available.
    fn supports_rs_key_vendor_command(&self) -> bool;
}

impl AnyFirmware {
    /// Construct an `AnyFirmware` from a known firmware type and version string.
    ///
    /// LkOne and Unknown are treated as pico-fido variants.
    pub fn new(firmware_variant: FirmwareType, version: &str) -> Self {
        let firmware_version = FirmwareVersion::parse(version).unwrap_or_default();
        match firmware_variant {
            FirmwareType::PicoAll => Self::PicoAll(PicoFidoFirmware::new(firmware_version)),
            FirmwareType::PicoFido => Self::PicoFido(PicoFidoFirmware::new(firmware_version)),
            FirmwareType::RSKey => Self::RSKey(RSKeyFirmware),
            FirmwareType::LkOne | FirmwareType::Unknown => {
                Self::PicoFido(PicoFidoFirmware::new(firmware_version))
            }
        }
    }

    /// Construct an `AnyFirmware` with an explicit legacy-vendor flag for pico-fido.
    ///
    /// The flag is only meaningful for `FirmwareType::PicoFido`; other types
    /// ignore it.
    pub fn new_with_legacy(
        firmware_variant: FirmwareType,
        version: &str,
        has_legacy_vendor: bool,
    ) -> Self {
        let firmware_version = FirmwareVersion::parse(version).unwrap_or_default();
        match firmware_variant {
            FirmwareType::PicoAll => Self::PicoAll(PicoFidoFirmware::new(firmware_version)),
            FirmwareType::PicoFido => Self::PicoFido(
                PicoFidoFirmware::new(firmware_version).with_legacy_vendor(has_legacy_vendor),
            ),
            FirmwareType::RSKey => Self::RSKey(RSKeyFirmware),
            FirmwareType::LkOne | FirmwareType::Unknown => {
                Self::PicoFido(PicoFidoFirmware::new(firmware_version))
            }
        }
    }

    /// Return the concrete [`FirmwareType`] of the inner firmware.
    pub fn firmware_type(&self) -> FirmwareType {
        match self {
            Self::PicoAll(_) => FirmwareType::PicoAll,
            Self::PicoFido(_) => FirmwareType::PicoFido,
            Self::RSKey(_) => FirmwareType::RSKey,
        }
    }

    /// Whether the inner firmware supports legacy FIDO hardware-config commands.
    pub fn supports_legacy_fido_hardware_config(&self) -> bool {
        match self {
            Self::PicoAll(_) => false,
            Self::PicoFido(fw) => fw.supports_legacy_fido_hardware_config(),
            Self::RSKey(fw) => fw.supports_legacy_fido_hardware_config(),
        }
    }

    /// Whether the inner firmware supports FIDO config writes.
    pub fn supports_fido_config_write(&self) -> bool {
        match self {
            Self::PicoAll(_) => false,
            Self::PicoFido(fw) => fw.supports_fido_config_write(),
            Self::RSKey(fw) => fw.supports_fido_config_write(),
        }
    }

    /// Whether RS-Key-specific vendor commands are available on the inner firmware.
    pub fn supports_rs_key_vendor_command(&self) -> bool {
        match self {
            Self::PicoAll(_) => false,
            Self::PicoFido(_) => false,
            Self::RSKey(fw) => fw.supports_rs_key_vendor_command(),
        }
    }
}
