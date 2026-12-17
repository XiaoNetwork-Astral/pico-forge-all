use crate::ui::components::application_switch;
use crate::ui::components::{
    administrator,
    button::{PFButton, PFIconButton},
    card::Card,
    dialog,
    page_view::PageView,
};
use crate::ui::models::device::{DeviceMethod, LinkState, StoredCredential};
use crate::ui::models::device::{USB_CAP_FIDO2, USB_CAP_U2F};
use crate::ui::screens::passkeys::view_model::{PasskeysEvent, PasskeysViewModel};
use directories::UserDirs;
use gpui::prelude::FluentBuilder;
use gpui::*;
use gpui_component::Disableable;
use gpui_component::button::{Button, ButtonCustomVariant, ButtonVariants};
use gpui_component::{
    ActiveTheme, Icon, Sizable, StyledExt, Theme, badge::Badge, h_flex, switch::Switch, v_flex,
};

impl PasskeysViewModel {
    fn render_enterprise_attestation(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let csr_ready = self.csr_pem.is_some();
        let show_csr = self.show_csr && csr_ready;
        let is_loading = self.csr_loading;
        let pem = self.csr_pem.clone().unwrap_or_default();
        let pem_for_copy = pem.clone();

        let request_listener = cx.listener(|this, _, window, cx| {
            let status_handle =
                dialog::open_status_dialog(crate::i18n::tr("Certificate Request"), window, cx);
            this.request_csr(status_handle, cx);
        });

        let view_listener = cx.listener(|this, _, _, cx| {
            this.show_csr = !this.show_csr;
            cx.notify();
        });

        let save_listener = cx.listener(|this, _, _, cx| {
            let Some(pem) = this.csr_pem.clone() else {
                return;
            };
            let default_dir = UserDirs::new()
                .and_then(|d| {
                    d.document_dir()
                        .or_else(|| d.download_dir())
                        .map(|p| p.to_path_buf())
                })
                .unwrap_or_else(|| {
                    std::path::PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| ".".into()))
                });
            let receiver = cx.prompt_for_new_path(&default_dir, Some("device_attestation.csr"));
            let entity = cx.entity().downgrade();
            this._task = Some(cx.spawn(async move |_, cx| match receiver.await {
                Ok(Ok(Some(path))) => match std::fs::write(&path, pem.as_bytes()) {
                    Ok(_) => {
                        let _ = entity.update(cx, |_, cx| {
                            cx.emit(PasskeysEvent::Notification(crate::i18n::format(
                                "CSR saved to {0}",
                                &[format!("{}", path.display())],
                            )));
                        });
                    }
                    Err(e) => {
                        let _ = entity.update(cx, |_, cx| {
                            cx.emit(PasskeysEvent::Notification(crate::i18n::format(
                                "Failed to save CSR: {0}",
                                &[format!("{}", e)],
                            )));
                        });
                    }
                },
                Ok(Err(e)) => {
                    let _ = entity.update(cx, |_, cx| {
                        cx.emit(PasskeysEvent::Notification(crate::i18n::format(
                            "Save dialog error: {0}",
                            &[format!("{}", e)],
                        )));
                    });
                }
                _ => {}
            }));
        });

        let upload_listener = cx.listener(|this, _, window, cx| {
            this.open_upload_cert_dialog(window, cx);
        });

        let theme = cx.theme();

        let fido_info = self.device.read(cx).fido_info.clone();
        let enterprise_attestation_set = fido_info
            .as_ref()
            .and_then(|f| f.options.get("ep").copied())
            .unwrap_or(false);

        let enable_ea_listener = cx.listener(|this, _checked: &bool, window, cx| {
            this.open_enable_ea_dialog(window, cx);
        });

        let enable_row = div()
            .border_1()
            .border_color(theme.border)
            .rounded_lg()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .p_4()
                    .child(
                        v_flex().child(
                            div()
                                .font_medium()
                                .child(crate::i18n::tr("Enable enterprise attestation")),
                        ),
                    )
                    .child(
                        h_flex().gap_2().child(
                            Switch::new("enable-ea-switch")
                                .checked(enterprise_attestation_set)
                                .disabled(enterprise_attestation_set)
                                .on_click(enable_ea_listener),
                        ),
                    ),
            );

        let csr_row = div()
            .border_1()
            .border_color(theme.border)
            .rounded_lg()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .p_4()
                    .child(
                        v_flex()
                            .child(div().font_medium().child(crate::i18n::tr("Certificate Signing Request")))
                            .child(div().text_sm().text_color(theme.muted_foreground).child(
                                if csr_ready {
                                    crate::i18n::tr("CSR retrieved")
                                } else {
                                    crate::i18n::tr("Get a CSR for enterprise attestation enrollment")
                                },
                            )),
                    )
                    .child(
                        h_flex()
                            .gap_2()
                            .when(csr_ready, |el| {
                                el.child(
                                    PFButton::new(if show_csr { crate::i18n::tr("Hide CSR") } else { crate::i18n::tr("View CSR") })
                                        .id("view-csr-btn")
                                        .with_colors(rgb(0x222225), rgb(0x2a2a2d), rgb(0x333336))
                                        .on_click(view_listener),
                                )
                            })
                            .child(
                                PFButton::new(if csr_ready { crate::i18n::tr("Refresh") } else { crate::i18n::tr("Request CSR") })
                                    .id("request-csr-btn")
                                    .with_colors(rgb(0x222225), rgb(0x2a2a2d), rgb(0x333336))
                                    .loading(is_loading)
                                    .on_click(request_listener),
                            ),
                    ),
            )
            .when(show_csr, |el| {
                el.child(
                    div().border_t_1().border_color(theme.border).p_4().child(
                        v_flex()
                            .gap_3()
                            .child(div().text_sm().text_color(theme.muted_foreground).child(
                                crate::i18n::tr("Certificate Signing Request from the device's attestation key."),
                            ))
                            .child(
                                div()
                                    .font_family("monospace")
                                    .text_xs()
                                    .bg(theme.muted)
                                    .p_3()
                                    .rounded_lg()
                                    .overflow_hidden()
                                    .child(pem.clone()),
                            )
                            .child(
                                h_flex()
                                    .gap_2()
                                    .child(
                                        Button::new("copy-csr")
                                            .label(crate::i18n::tr("Copy to Clipboard"))
                                            .on_click(move |_, _, cx| {
                                                cx.write_to_clipboard(ClipboardItem::new_string(
                                                    pem_for_copy.clone(),
                                                ));
                                            }),
                                    )
                                    .child(
                                        Button::new("save-csr")
                                            .primary()
                                            .label(crate::i18n::tr("Save to File"))
                                            .on_click(save_listener),
                                    ),
                            ),
                    ),
                )
            });

        let upload_row = div()
            .flex()
            .items_center()
            .justify_between()
            .p_4()
            .border_1()
            .border_color(theme.border)
            .rounded_lg()
            .child(
                v_flex()
                    .child(
                        div()
                            .font_medium()
                            .child(crate::i18n::tr("Upload Certificate")),
                    )
                    .child(div().text_sm().text_color(theme.muted_foreground).child(
                        crate::i18n::tr("Upload the signed certificate to the device"),
                    )),
            )
            .child(
                PFButton::new(crate::i18n::tr("Upload Certificate"))
                    .id("upload-cert-btn")
                    .with_colors(rgb(0x222225), rgb(0x2a2a2d), rgb(0x333336))
                    .on_click(upload_listener),
            );

        Card::new()
            .title(crate::i18n::tr("Enterprise Attestation"))
            .description(crate::i18n::tr("Configure enterprise-specific features"))
            .icon(Icon::default().path("icons/shield-check.svg"))
            .child(
                v_flex()
                    .gap_3()
                    .child(enable_row)
                    .child(csr_row)
                    .child(upload_row),
            )
    }

    fn render_reset_device_row(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();

        let header = gpui_component::h_flex()
            .items_center()
            .justify_between()
            .w_full()
            .gap_4()
            .child(
                v_flex()
                    .gap_1()
                    .child(
                        div()
                            .text_base()
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .text_color(theme.foreground)
                            .child(crate::i18n::tr("Factory Reset")),
                    )
                    .child(div().text_sm().text_color(theme.muted_foreground).child(
                        crate::i18n::tr(
                            "Erase all passkeys, credentials, and PIN. Cannot be undone.",
                        ),
                    )),
            )
            .child(
                Button::new("reset-device")
                    .child(crate::i18n::tr("Reset Device"))
                    .custom(
                        ButtonCustomVariant::new(cx)
                            .color(theme.danger)
                            .hover(theme.danger_hover)
                            .active(theme.danger_active)
                            .foreground(theme.danger_foreground),
                    )
                    .disabled(self.loading)
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.open_reset_dialog(window, cx);
                    })),
            );

        Card::new()
            .title(crate::i18n::tr("Reset"))
            .icon(Icon::default().path("icons/trash.svg"))
            .child(header)
    }

    fn render_no_device(&self, theme: &Theme) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .justify_center()
            .h_64()
            .border_1()
            .border_color(theme.border)
            .rounded_xl()
            .child(
                div()
                    .text_color(theme.muted_foreground)
                    .child(crate::i18n::tr("Connect your pico-key to manage passkeys.")),
            )
            .into_any_element()
    }

    /// Shown when the Rescue channel answers but the FIDO interface needs administrator rights.
    fn render_admin_required(&self, theme: &Theme, cx: &App) -> impl IntoElement {
        v_flex()
            .items_center()
            .justify_center()
            .h_64()
            .gap_3()
            .border_1()
            .border_color(theme.border)
            .rounded_xl()
            .child(
                div()
                    .text_color(theme.muted_foreground)
                    .child(crate::i18n::tr(
                        "FIDO features require running as administrator",
                    )),
            )
            .child(administrator::restart_button(
                "administrator-restart-passkeys",
                cx,
            ))
            .into_any_element()
    }

    fn render_not_supported(&self, theme: &Theme) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .justify_center()
            .h_64()
            .border_1()
            .border_color(theme.border)
            .rounded_xl()
            .child(
                div()
                    .text_color(theme.muted_foreground)
                    .child(crate::i18n::tr(
                        "FIDO2 passkeys are not supported on this device.",
                    )),
            )
            .into_any_element()
    }

    fn render_pin_management(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let status_row = self.render_pin_status_row(cx).into_any_element();
        let min_len_row = self.render_min_pin_length_row(cx).into_any_element();

        Card::new()
            .title(crate::i18n::tr("PIN Management"))
            .icon(Icon::default().path("icons/key.svg"))
            .child(v_flex().gap_4().child(status_row).child(min_len_row))
    }

    fn render_pin_status_row(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let fido_info = self.device.read(cx).fido_info.clone();
        let pin_set = fido_info
            .as_ref()
            .and_then(|f| f.options.get("clientPin").copied())
            .unwrap_or(false);

        let listener = cx.listener(move |this, _, window, cx| {
            if pin_set {
                this.open_change_pin_dialog(window, cx);
            } else {
                this.open_setup_pin_dialog(window, cx);
            }
        });

        let theme = cx.theme();

        div()
            .flex()
            .items_center()
            .justify_between()
            .p_4()
            .border_1()
            .border_color(theme.border)
            .rounded_lg()
            .child(
                v_flex()
                    .child(
                        div()
                            .font_medium()
                            .child(crate::i18n::tr("Current PIN Status")),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(theme.muted_foreground)
                            .child(if pin_set {
                                crate::i18n::tr("PIN is set")
                            } else {
                                crate::i18n::tr("No PIN configured")
                            }),
                    ),
            )
            .child(
                PFButton::new(if pin_set {
                    crate::i18n::tr("Change PIN")
                } else {
                    crate::i18n::tr("Set up PIN")
                })
                .id("change-pin-btn")
                .with_colors(rgb(0x222225), rgb(0x2a2a2d), rgb(0x333336))
                .on_click(listener),
            )
    }

    fn render_min_pin_length_row(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let fido_info = self.device.read(cx).fido_info.clone();
        let min_len = fido_info.as_ref().map(|f| f.min_pin_length).unwrap_or(4);
        let pin_set = fido_info
            .as_ref()
            .and_then(|f| f.options.get("clientPin").copied())
            .unwrap_or(false);

        let theme = cx.theme();

        div()
            .flex()
            .items_center()
            .justify_between()
            .p_4()
            .border_1()
            .border_color(theme.border)
            .rounded_lg()
            .child(
                v_flex()
                    .child(
                        div()
                            .font_medium()
                            .child(crate::i18n::tr("Minimum PIN Length")),
                    )
                    .child(div().text_sm().text_color(theme.muted_foreground).child(
                        crate::i18n::format("Current: {0} characters", &[format!("{}", min_len)]),
                    )),
            )
            .child(
                PFButton::new(crate::i18n::tr("Update Minimum Length"))
                    .id("update-min-len-btn")
                    .with_colors(rgb(0x222225), rgb(0x2a2a2d), rgb(0x333336))
                    .disabled(!pin_set)
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.open_min_pin_length_dialog(window, cx);
                    })),
            )
    }

    fn render_stored_passkeys(&self, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.unlocked {
            self.render_locked_state(cx).into_any_element()
        } else {
            self.render_unlocked_state(cx).into_any_element()
        }
    }

    fn render_locked_state(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let pin_set = self
            .device
            .read(cx)
            .fido_info
            .as_ref()
            .is_some_and(|f| f.options.get("clientPin") == Some(&true));
        let listener = cx.listener(|this, _, window, cx| {
            this.open_unlock_dialog(window, cx);
        });
        let theme = cx.theme();

        Card::new()
            .title(crate::i18n::tr("Stored Passkeys"))
            .icon(Icon::default().path("icons/key-round.svg"))
            .child(
                v_flex()
                    .items_center()
                    .justify_center()
                    .gap_3()
                    .py_3()
                    .child(
                        div().rounded_full().bg(theme.muted).p_4().child(
                            Icon::default()
                                .path("icons/shield.svg")
                                .size_12()
                                .text_color(theme.muted_foreground),
                        ),
                    )
                    .child(
                        div()
                            .text_lg()
                            .font_semibold()
                            .child(if pin_set { crate::i18n::tr("Authentication Required") } else { crate::i18n::tr("Set up a FIDO PIN") }),
                    )
                    .child(
                        div()
                            .text_color(theme.muted_foreground)
                            .text_sm()
                            .child(if pin_set { crate::i18n::tr("Unlock your device to view and manage passkeys.") } else { crate::i18n::tr("Create a PIN before managing stored passkeys. FIDO has no default PIN.") }),
                    )
                    .child(
                        PFIconButton::new(
                            Icon::default().path("icons/lock-open.svg"),
                            if pin_set { crate::i18n::tr("Unlock Storage") } else { crate::i18n::tr("Set up PIN") },
                        )
                        .on_click(listener)
                        .with_colors(rgb(0xe4e4e7), rgb(0xd0d0d3), rgb(0xe4e4e7))
                        .with_text_color(rgb(0x18181b)),
                    ),
            )
    }

    fn render_unlocked_state(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let creds_len = self.credentials.len();
        let lock_listener = cx.listener(|this, _, _, cx| {
            this.lock_storage(cx);
        });

        let mut cards = Vec::new();
        for cred in &self.credentials {
            cards.push(self.render_credential_card(cred, cx).into_any_element());
        }

        let theme = cx.theme();

        Card::new()
            .title(crate::i18n::tr("Stored Passkeys"))
            .icon(Icon::default().path("icons/key-round.svg"))
            .child(
                v_flex()
                    .gap_6()
                    .child(
                        h_flex()
                            .justify_between()
                            .items_center()
                            .child(
                                h_flex()
                                    .gap_4()
                                    .items_center()
                                    .child(
                                        Badge::new()
                                            .child(
                                                h_flex()
                                                    .gap_1()
                                                    .items_center()
                                                    .child(
                                                        Icon::default()
                                                            .path("icons/lock-open.svg")
                                                            .size_3p5(),
                                                    )
                                                    .child(crate::i18n::tr("Unlocked")),
                                            )
                                            .color(gpui::green()),
                                    )
                                    .child(div().w_px().h_4().bg(theme.border))
                                    .child(
                                        div().text_sm().text_color(theme.muted_foreground).child(
                                            crate::i18n::format(
                                                "{0} credentials stored",
                                                &[format!("{}", creds_len)],
                                            ),
                                        ),
                                    ),
                            )
                            .child(
                                PFIconButton::new(
                                    Icon::default().path("icons/lock.svg").size_3p5(),
                                    crate::i18n::tr("Lock Storage"),
                                )
                                .small()
                                .on_click(lock_listener),
                            ),
                    )
                    .child(if self.credentials.is_empty() {
                        self.render_empty_credentials_with_theme(theme)
                            .into_any_element()
                    } else {
                        div()
                            .grid()
                            .grid_cols(3)
                            .gap_4()
                            .children(cards)
                            .into_any_element()
                    }),
            )
    }

    fn render_empty_credentials_with_theme(&self, theme: &Theme) -> impl IntoElement {
        v_flex()
            .items_center()
            .justify_center()
            .py_12()
            .border_1()
            .border_color(theme.border)
            .rounded_xl()
            .gap_4()
            .child(
                div()
                    .rounded_full()
                    .bg(theme.muted)
                    .p_4()
                    .child(
                        Icon::default()
                            .path("icons/key-round.svg")
                            .size_8()
                            .text_color(theme.muted_foreground),
                    ),
            )
            .child(div().text_lg().font_semibold().child(crate::i18n::tr("No Passkeys Found")))
            .child(
                div()
                    .text_color(theme.muted_foreground)
                    .text_sm()
                    .text_center()
                    .max_w(px(384.0))
                    .child(crate::i18n::tr("This device doesn't have any resident credentials stored yet. Create passkeys on websites to see them here.")),
            )
    }

    fn render_credential_card(
        &self,
        cred: &StoredCredential,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let cred_clone = cred.clone();
        let cred_for_click = cred.clone();

        let delete_listener = cx.listener(move |this, _, window, cx| {
            this.open_ask_delete_pin(cred_clone.clone(), window, cx);
        });

        let click_listener = cx.listener(move |this, _, window, cx| {
            this.open_credential_details(&cred_for_click, window, cx);
        });

        let theme = cx.theme();

        div()
            .id(SharedString::from(format!(
                "cred-card-{}",
                cred.credential_id
            )))
            .cursor_pointer()
            .on_click(click_listener)
            .border_1()
            .border_color(theme.border)
            .rounded_xl()
            .p_4()
            .hover(|s| s.bg(theme.accent).border_color(theme.primary))
            .child(
                h_flex()
                    .justify_between()
                    .items_center()
                    .child(
                        h_flex()
                            .gap_3()
                            .items_center()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .size_10()
                                    .rounded_md()
                                    .bg(rgb(0x3b3b3e))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(
                                        Icon::default()
                                            .path("icons/key-round.svg")
                                            .text_color(theme.primary)
                                            .size_5(),
                                    ),
                            )
                            .child(
                                v_flex()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .child(
                                        div()
                                            .font_semibold()
                                            .whitespace_nowrap()
                                            .overflow_hidden()
                                            .text_ellipsis()
                                            .child(if !cred.rp_name.is_empty() {
                                                cred.rp_name.clone()
                                            } else if !cred.rp_id.is_empty() {
                                                cred.rp_id.clone()
                                            } else {
                                                crate::i18n::tr("Unknown Service").to_string()
                                            }),
                                    )
                                    .child(
                                        div()
                                            .text_sm()
                                            .text_color(theme.muted_foreground)
                                            .whitespace_nowrap()
                                            .overflow_hidden()
                                            .text_ellipsis()
                                            .child(cred.user_name.clone()),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                cx.stop_propagation();
                            })
                            .child(
                                Button::new("delete-cred-btn")
                                    .ghost()
                                    .small()
                                    .child(
                                        Icon::default()
                                            .path("icons/trash-2.svg")
                                            .size_4()
                                            .text_color(theme.muted_foreground),
                                    )
                                    .on_click(delete_listener),
                            ),
                    ),
            )
    }
}

impl Render for PasskeysViewModel {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let device = self.device.read(cx);
        let device_connected = device.status.is_some();

        if !device_connected {
            let theme = cx.theme();
            return PageView::build_with_apps(
                crate::i18n::tr("Passkeys"),
                crate::i18n::tr("Manage your security PIN and the FIDO credentials (passkeys) stored on your device."),
                self.render_no_device(theme).into_any_element(),
                theme, application_switch::render(&self.device, &[USB_CAP_FIDO2, USB_CAP_U2F], cx))
            .into_any_element();
        }

        let has_fido = device
            .status
            .as_ref()
            .map(|s| s.method == DeviceMethod::Fido)
            .unwrap_or(false)
            || device.fido_info.is_some();

        if !device.applet_enabled(USB_CAP_FIDO2) {
            let theme = cx.theme();
            return PageView::build_with_apps(
                crate::i18n::tr("Passkeys"),
                crate::i18n::tr("Manage your security PIN and the FIDO credentials (passkeys) stored on your device."),
                crate::ui::components::applet_gate::empty_state(
                    crate::i18n::tr("Applet disabled"),
                    crate::i18n::format("Turn {0} on above to use it.", &["FIDO2".into()]), theme),
                theme,
                application_switch::render(&self.device, &[USB_CAP_FIDO2, USB_CAP_U2F], cx),
            ).into_any_element();
        }
        if !has_fido {
            let theme = cx.theme();
            let needs_admin =
                device.link(administrator::required(cx)) == Some(LinkState::RescueNeedsAdmin);
            let body = if needs_admin {
                self.render_admin_required(theme, cx).into_any_element()
            } else {
                self.render_not_supported(theme).into_any_element()
            };
            return PageView::build_with_apps(
                crate::i18n::tr("Passkeys"),
                crate::i18n::tr("Manage your security PIN and the FIDO credentials (passkeys) stored on your device."),
                body,
                theme, application_switch::render(&self.device, &[USB_CAP_FIDO2, USB_CAP_U2F], cx))
            .into_any_element();
        }

        let content = v_flex()
            .gap_6()
            .child(self.render_pin_management(cx))
            .child(self.render_stored_passkeys(cx))
            .child(self.render_enterprise_attestation(cx))
            .child(self.render_reset_device_row(cx));

        let theme = cx.theme();

        div()
            .size_full()
            .relative()
            .child(PageView::build_with_apps(
                crate::i18n::tr("Passkeys"),
                crate::i18n::tr("Manage your security PIN and the FIDO credentials (passkeys) stored on your device."),
                content.into_any_element(),
                theme, application_switch::render(&self.device, &[USB_CAP_FIDO2, USB_CAP_U2F], cx)))
            .into_any_element()
    }
}
