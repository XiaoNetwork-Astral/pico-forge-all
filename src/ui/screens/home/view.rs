use crate::ui::components::{administrator, card::Card, page_view::PageView, tag::Tag};
use crate::ui::models::device::{
    DeviceMethod, FidoDeviceInfo, FirmwareType, FullDeviceStatus, LinkState,
};
use crate::ui::screens::home::view_model::HomeViewModel;
use gpui::prelude::FluentBuilder;
use gpui::*;
use gpui_component::{ActiveTheme, StyledExt};
use gpui_component::{Icon, IconName, Theme, h_flex, progress::Progress, v_flex};

/// Source text for the boot-mode tag. `None` means the channel did not report it.
fn boot_mode_label(secure_boot: Option<bool>) -> &'static str {
    match secure_boot {
        Some(true) => "Secure Boot",
        Some(false) => "Development",
        None => "Unknown",
    }
}

impl HomeViewModel {
    fn render_kv(
        label: &str,
        value: impl IntoElement,
        theme: &Theme,
        font_mono: bool,
    ) -> impl IntoElement {
        v_flex()
            .gap_1()
            .child(
                div()
                    .text_sm()
                    .text_color(theme.muted_foreground)
                    .child(crate::i18n::text(label)),
            )
            .child(
                div()
                    .text_sm()
                    .font_weight(if font_mono {
                        FontWeight::NORMAL
                    } else {
                        FontWeight::MEDIUM
                    })
                    .font_family(if font_mono { "Mono" } else { "Sans" })
                    .text_color(theme.foreground)
                    .child(value),
            )
    }

    /// RS-Key impersonates a YubiKey's CTAP `firmwareVersion` (e.g. 5.7.4), so
    /// its real build id is the USB bcdDevice; prefer that when we have it.
    fn firmware_version_label(status: &FullDeviceStatus) -> String {
        if status.firmware_type == FirmwareType::RSKey
            && let Some(bcd) = status.info.bcd_device
        {
            if let Some(ver) = Self::rs_key_version_from_bcd(bcd) {
                crate::i18n::format(
                    "RS-Key {0} (build 0x{1})",
                    &[ver.to_string(), format!("{:04X}", bcd)],
                )
            } else {
                crate::i18n::format("RS-Key build 0x{0}", &[format!("{:04X}", bcd)])
            }
        } else {
            format!("v{}", status.info.firmware_version)
        }
    }

    /// Human-readable flash chip size. RP2350 boards are whole-MB (2/4/16 MB).
    fn format_flash_size(bytes: u32) -> String {
        const MB: u32 = 1024 * 1024;
        if bytes >= MB && bytes.is_multiple_of(MB) {
            crate::i18n::format("{0} MB", &[format!("{}", bytes / MB)])
        } else if bytes >= 1024 && bytes.is_multiple_of(1024) {
            crate::i18n::format("{0} KB", &[format!("{}", bytes / 1024)])
        } else {
            crate::i18n::format("{0} B", &[format!("{}", bytes)])
        }
    }

    fn render_device_info(status: &FullDeviceStatus, theme: &Theme) -> impl IntoElement {
        let info = &status.info;
        let config = &status.config;
        // RS-Key's rescue FlashInfo is the KV filesystem (credentials & config),
        // not the whole chip — label it honestly and surface objects + chip size.
        let is_rskey = status.firmware_type == FirmwareType::RSKey;
        let flash_label = if is_rskey {
            crate::i18n::tr("Storage (credentials & config)")
        } else {
            crate::i18n::tr("Flash Memory")
        };

        Card::new()
            .title(crate::i18n::tr("Device Information"))
            .icon(Icon::default().path("icons/cpu.svg"))
            .child(
                v_flex()
                    .gap_6()
                    .child(
                        div()
                            .grid()
                            .grid_cols(2)
                            .gap_4()
                            .child(Self::render_kv(
                                crate::i18n::tr("Serial Number"),
                                info.serial.clone(),
                                theme,
                                true,
                            ))
                            .child(Self::render_kv(
                                crate::i18n::tr("Firmware Version"),
                                Self::firmware_version_label(status),
                                theme,
                                true,
                            ))
                            .child(Self::render_kv(
                                crate::i18n::tr("Firmware Type"),
                                status.firmware_type.to_string(),
                                theme,
                                false,
                            ))
                            .child(Self::render_kv(
                                "VID:PID",
                                format!("{}:{}", config.vid, config.pid),
                                theme,
                                true,
                            ))
                            .child(Self::render_kv(
                                crate::i18n::tr("Manufacturer"),
                                info.manufacturer
                                    .clone()
                                    .unwrap_or_else(|| crate::i18n::tr("Unknown").to_string()),
                                theme,
                                false,
                            ))
                            .child(Self::render_kv(
                                crate::i18n::tr("Product Name"),
                                config.product_name.clone(),
                                theme,
                                false,
                            )),
                    )
                    .child(div().h_px().bg(theme.border))
                    .child(
                        v_flex()
                            .gap_2()
                            .child(
                                h_flex()
                                    .justify_between()
                                    .text_sm()
                                    .child(
                                        div().text_color(theme.muted_foreground).child(flash_label),
                                    )
                                    .child(div().text_color(theme.foreground).child(
                                        if let (Some(used), Some(total)) =
                                            (info.flash_used, info.flash_total)
                                        {
                                            crate::i18n::format(
                                                "{0} / {1} KB",
                                                &[format!("{:.0}", used), format!("{:.0}", total)],
                                            )
                                        } else {
                                            crate::i18n::tr("Not Available").to_string()
                                        },
                                    )),
                            )
                            .when(
                                info.flash_used.is_some() && info.flash_total.is_some(),
                                |this| {
                                    let used = info.flash_used.unwrap();
                                    let total = info.flash_total.unwrap();
                                    let flash_percent = (used as f32 / total as f32) * 100.0;
                                    this.child(Progress::new().value(flash_percent))
                                },
                            )
                            .when_some(info.flash_files.filter(|_| is_rskey), |this, nfiles| {
                                this.child(
                                    h_flex()
                                        .justify_between()
                                        .text_sm()
                                        .child(
                                            div()
                                                .text_color(theme.muted_foreground)
                                                .child(crate::i18n::tr("Stored objects")),
                                        )
                                        .child(
                                            div()
                                                .text_color(theme.foreground)
                                                .child(nfiles.to_string()),
                                        ),
                                )
                            })
                            .when_some(info.flash_chip_size.filter(|_| is_rskey), |this, chip| {
                                this.child(
                                    h_flex()
                                        .justify_between()
                                        .text_sm()
                                        .child(
                                            div()
                                                .text_color(theme.muted_foreground)
                                                .child(crate::i18n::tr("Flash chip")),
                                        )
                                        .child(
                                            div()
                                                .text_color(theme.foreground)
                                                .child(Self::format_flash_size(chip)),
                                        ),
                                )
                            }),
                    ),
            )
    }

    fn render_fido_info(
        fido: Option<&FidoDeviceInfo>,
        needs_admin: bool,
        cx: &App,
    ) -> impl IntoElement {
        let theme = cx.theme();
        let card = Card::new()
            .title(crate::i18n::tr("FIDO2 Information"))
            .icon(Icon::default().path("icons/shield.svg"))
            .child(if let Some(fido) = fido {
                v_flex()
                    .gap_3()
                    .text_sm()
                    .child(
                        h_flex()
                            .justify_between()
                            .items_center()
                            .flex_wrap()
                            .gap_1()
                            .child(div().text_color(theme.muted_foreground).child("AAGUID"))
                            .child(
                                div()
                                    .font_family("Mono")
                                    .text_color(theme.foreground)
                                    .child(fido.aaguid.clone()),
                            ),
                    )
                    .child(
                        h_flex()
                            .justify_between()
                            .items_center()
                            .flex_wrap()
                            .gap_1()
                            .child(
                                div()
                                    .text_color(theme.muted_foreground)
                                    .child(crate::i18n::tr("FIDO Versions")),
                            )
                            .child(
                                h_flex().gap_1().flex_wrap().children(
                                    fido.versions
                                        .iter()
                                        .map(|version| Tag::new(version.clone())),
                                ),
                            ),
                    )
                    .child(div().h_px().bg(theme.border))
                    .child(
                        h_flex()
                            .justify_between()
                            .items_center()
                            .child(
                                div()
                                    .text_color(theme.muted_foreground)
                                    .child(crate::i18n::tr("PIN Set")),
                            )
                            .child({
                                let pin_set =
                                    fido.options.get("clientPin").copied().unwrap_or(false);
                                Tag::new(if pin_set {
                                    crate::i18n::tr("Set")
                                } else {
                                    crate::i18n::tr("Not Set")
                                })
                                .active(pin_set)
                            }),
                    )
                    .child(
                        h_flex()
                            .justify_between()
                            .items_center()
                            .child(
                                div()
                                    .text_color(theme.muted_foreground)
                                    .child(crate::i18n::tr("Resident Keys")),
                            )
                            .child({
                                let resident_keys_supported =
                                    fido.options.get("rk").copied().unwrap_or(false);
                                Tag::new(if resident_keys_supported {
                                    crate::i18n::tr("Supported")
                                } else {
                                    crate::i18n::tr("Not Supported")
                                })
                                .active(resident_keys_supported)
                            }),
                    )
                    .child(
                        h_flex()
                            .justify_between()
                            .items_center()
                            .child(
                                div()
                                    .text_color(theme.muted_foreground)
                                    .child(crate::i18n::tr("Min PIN Length")),
                            )
                            .child(
                                div()
                                    .font_medium()
                                    .text_color(theme.foreground)
                                    .child(fido.min_pin_length.to_string()),
                            ),
                    )
                    .child(
                        h_flex()
                            .justify_between()
                            .items_center()
                            .child(
                                div()
                                    .text_color(theme.muted_foreground)
                                    .child(crate::i18n::tr("Enterprise attestation")),
                            )
                            .child(div().font_medium().text_color(theme.foreground).child({
                                let enterprise_attestation_set =
                                    fido.options.get("ep").copied().unwrap_or(false);
                                Tag::new(if enterprise_attestation_set {
                                    crate::i18n::tr("Set")
                                } else {
                                    crate::i18n::tr("Not Set")
                                })
                                .active(enterprise_attestation_set)
                            })),
                    )
                    .when(fido.remaining_discoverable_credentials.is_some(), |this| {
                        this.child(
                            h_flex()
                                .justify_between()
                                .items_center()
                                .child(
                                    div()
                                        .text_color(theme.muted_foreground)
                                        .child(crate::i18n::tr("Remaining Credentials")),
                                )
                                .child(
                                    div().font_medium().text_color(theme.foreground).child(
                                        fido.remaining_discoverable_credentials
                                            .unwrap_or(0)
                                            .to_string(),
                                    ),
                                ),
                        )
                    })
                    .into_any_element()
            } else {
                div()
                    .text_sm()
                    .text_color(theme.muted_foreground)
                    .child(if needs_admin {
                        crate::i18n::tr("FIDO features require running as administrator")
                    } else {
                        crate::i18n::tr("FIDO2 information not available")
                    })
                    .into_any_element()
            });
        if crate::ui::components::administrator::required(cx) {
            card.footer(crate::ui::components::administrator::restart_button(
                "administrator-restart-home",
                cx,
            ))
        } else {
            card
        }
    }

    fn render_led_config(status: &FullDeviceStatus, theme: &Theme) -> impl IntoElement {
        let config = &status.config;
        let has_fido_config =
            status.firmware_type == FirmwareType::RSKey || status.method != DeviceMethod::Fido;
        Card::new()
            .title(crate::i18n::tr("LED Configuration"))
            .icon(Icon::default().path("icons/microchip.svg"))
            .child(if !has_fido_config {
                v_flex()
                    .items_center()
                    .justify_center()
                    .py_4()
                    .gap_2()
                    .child(
                        Icon::new(IconName::TriangleAlert)
                            .size_8()
                            .text_color(gpui::yellow()),
                    )
                    .child(div().text_sm().text_color(theme.muted_foreground).child(
                        crate::i18n::tr(
                            "Information is not available in Fido only communication mode.",
                        ),
                    ))
                    .into_any_element()
            } else {
                v_flex()
                    .gap_3()
                    .text_sm()
                    .child(
                        h_flex()
                            .justify_between()
                            .child(
                                div()
                                    .text_color(theme.muted_foreground)
                                    .child(crate::i18n::tr("LED GPIO Pin")),
                            )
                            .child(
                                config
                                    .led_gpio
                                    .map(|g| crate::i18n::format("GPIO {0}", &[format!("{}", g)]))
                                    .or_else(|| {
                                        config.effective_led_gpio.map(|g| {
                                            crate::i18n::format(
                                                "GPIO {0} (default)",
                                                &[format!("{}", g)],
                                            )
                                        })
                                    })
                                    .unwrap_or_else(|| crate::i18n::tr("Firmware default").into()),
                            ),
                    )
                    .child(
                        h_flex()
                            .justify_between()
                            .child(
                                div()
                                    .text_color(theme.muted_foreground)
                                    .child(crate::i18n::tr("LED Brightness")),
                            )
                            .child(
                                config
                                    .led_brightness
                                    .map(|b| b.to_string())
                                    .unwrap_or_else(|| crate::i18n::tr("Firmware default").into()),
                            ),
                    )
                    .child(
                        h_flex()
                            .justify_between()
                            .child(
                                div()
                                    .text_color(theme.muted_foreground)
                                    .child(crate::i18n::tr("Presence Touch Timeout")),
                            )
                            .child(
                                config
                                    .touch_timeout
                                    .map(|t| format!("{}s", t))
                                    .or_else(|| {
                                        config.effective_touch_timeout.map(|t| {
                                            crate::i18n::format(
                                                "{0}s (default)",
                                                &[format!("{}", t)],
                                            )
                                        })
                                    })
                                    .unwrap_or_else(|| crate::i18n::tr("Firmware default").into()),
                            ),
                    )
                    .child(
                        h_flex()
                            .justify_between()
                            .child(
                                div()
                                    .text_color(theme.muted_foreground)
                                    .child(crate::i18n::tr("LED Dimmable")),
                            )
                            .child(
                                Tag::new(if config.led_dimmable {
                                    crate::i18n::tr("Yes")
                                } else {
                                    crate::i18n::tr("No")
                                })
                                .active(config.led_dimmable),
                            ),
                    )
                    .child(
                        h_flex()
                            .justify_between()
                            .child(
                                div()
                                    .text_color(theme.muted_foreground)
                                    .child(crate::i18n::tr("LED Steady Mode")),
                            )
                            .child(
                                Tag::new(if config.led_steady {
                                    crate::i18n::tr("On")
                                } else {
                                    crate::i18n::tr("Off")
                                })
                                .active(config.led_steady),
                            ),
                    )
                    .into_any_element()
            })
    }

    fn render_security_status(status: &FullDeviceStatus, theme: &Theme) -> impl IntoElement {
        Card::new()
            .title(crate::i18n::tr("Security Status"))
            .icon(Icon::default().path("icons/shield-check.svg"))
            .child(
                v_flex()
                    .gap_3()
                    .text_sm()
                    .child(
                        h_flex()
                            .justify_between()
                            .items_center()
                            .child(
                                div()
                                    .text_color(theme.muted_foreground)
                                    .child(crate::i18n::tr("Boot Mode")),
                            )
                            .child(
                                h_flex()
                                    .gap_2()
                                    .items_center()
                                    .child(match status.secure_boot {
                                        Some(true) => Icon::default()
                                            .path("icons/lock.svg")
                                            .size_3p5()
                                            .text_color(gpui::green()),
                                        Some(false) => Icon::default()
                                            .path("icons/lock-open.svg")
                                            .size_3p5()
                                            .text_color(rgb(0xfe9a00)),
                                        None => Icon::default()
                                            .path("icons/lock-open.svg")
                                            .size_3p5()
                                            .text_color(theme.muted_foreground),
                                    })
                                    .child(
                                        Tag::new(crate::i18n::tr(boot_mode_label(
                                            status.secure_boot,
                                        )))
                                        .active(status.secure_boot == Some(true)),
                                    ),
                            ),
                    )
                    .child(
                        h_flex()
                            .justify_between()
                            .items_center()
                            .child(
                                div()
                                    .text_color(theme.muted_foreground)
                                    .child(crate::i18n::tr("Debug Interface")),
                            )
                            .child(div().font_medium().text_color(theme.foreground).child(
                                if status.secure_lock {
                                    crate::i18n::tr("Read-out Locked")
                                } else {
                                    crate::i18n::tr("Debug Enabled")
                                },
                            )),
                    )
                    .child(
                        h_flex()
                            .justify_between()
                            .items_center()
                            .child(
                                div()
                                    .text_color(theme.muted_foreground)
                                    .child(crate::i18n::tr("Secure Lock")),
                            )
                            .child(
                                Tag::new(if status.secure_lock {
                                    crate::i18n::tr("Acknowledged")
                                } else {
                                    crate::i18n::tr("Pending")
                                })
                                .active(status.secure_lock),
                            ),
                    ),
            )
    }
}

impl Render for HomeViewModel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let device = self.device.read(cx);
        let connected = device.status.is_some();
        let is_wide = window.bounds().size.width > px(1100.0);
        let columns = if is_wide { 2 } else { 1 };

        PageView::build(
            crate::i18n::tr("Device Overview"),
            crate::i18n::tr("Quick view of your device status and specifications."),
            if !connected {
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .h_64()
                    .border_1()
                    .border_color(cx.theme().border)
                    .rounded_xl()
                    .child(
                        div()
                            .text_color(cx.theme().muted_foreground)
                            .child(crate::i18n::tr("No Device Connected")),
                    )
                    .into_any_element()
            } else {
                let status = device.status.as_ref().unwrap();
                let needs_admin =
                    device.link(administrator::required(cx)) == Some(LinkState::RescueNeedsAdmin);
                div()
                    .grid()
                    .grid_cols(columns)
                    .gap_6()
                    .child(Self::render_device_info(status, cx.theme()))
                    .child(Self::render_fido_info(
                        device.fido_info.as_ref(),
                        needs_admin,
                        cx,
                    ))
                    .child(Self::render_led_config(status, cx.theme()))
                    .child(Self::render_security_status(status, cx.theme()))
                    .into_any_element()
            },
            cx.theme(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::boot_mode_label;

    #[test]
    fn unknown_boot_mode_is_not_reported_as_development() {
        assert_eq!(boot_mode_label(Some(true)), "Secure Boot");
        assert_eq!(boot_mode_label(Some(false)), "Development");
        assert_eq!(boot_mode_label(None), "Unknown");
    }
}
