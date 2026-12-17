//! View model for the Attestation screen — org (enterprise) attestation key +
//! certificate chain provisioning.

use crate::i18n::LocalizedPlaceholder;
use crate::ui::app::AppModels;
use crate::ui::components::applet_gate::AppletGate;
use crate::ui::components::dialog;
use crate::ui::components::dialog::{DialogContent, StatusContent};
use crate::ui::models::device::{AttStatus, DeviceEvent, DeviceRepo, FirmwareType};
use gpui::*;
use gpui_component::WindowExt;
use gpui_component::button::ButtonVariants;
use gpui_component::input::InputState;

pub struct AttestationViewModel {
    pub(super) device: Entity<DeviceRepo>,
    pub(super) status: Option<AttStatus>,
    /// Why the last read failed; cleared by a successful read.
    pub(super) error: Option<String>,
    pub(super) loading: bool,
    _task: Option<Task<()>>,
}

/// What the status card shows. Derived by [`status_view`] so the mapping is testable.
pub(super) enum StatusView<'a> {
    /// FIDO needs administrator rights; the card offers the restart action.
    AdminRequired,
    /// The last read failed with this message.
    Failed(&'a str),
    /// The device's attestation state is known.
    Loaded(&'a AttStatus),
    /// No read has finished yet.
    Reading,
}

/// Map the read result to the card state. Administrator rights take precedence,
/// then a loaded status, then a recorded failure.
pub(super) fn status_view<'a>(
    admin_required: bool,
    status: Option<&'a AttStatus>,
    error: Option<&'a str>,
) -> StatusView<'a> {
    if admin_required {
        return StatusView::AdminRequired;
    }
    match (status, error) {
        (Some(status), _) => StatusView::Loaded(status),
        (None, Some(error)) => StatusView::Failed(error),
        (None, None) => StatusView::Reading,
    }
}

/// Import needs a known attestation state, because it replaces whatever is installed.
pub(super) fn can_import(loading: bool, view: &StatusView) -> bool {
    !loading && matches!(view, StatusView::Loaded(_))
}

pub enum AttestationEvent {
    Notification(String),
}

impl EventEmitter<AttestationEvent> for AttestationViewModel {}

impl AttestationViewModel {
    pub fn new(_window: &mut Window, cx: &mut Context<Self>, models: &AppModels) -> Self {
        let device = models.device.clone();
        cx.subscribe(&device, |this: &mut Self, _, _: &DeviceEvent, cx| {
            if this.device.read(cx).device_changed {
                this.status = None;
            }
            this.load(cx);
            cx.notify();
        })
        .detach();
        let mut this = Self {
            device,
            status: None,
            error: None,
            loading: false,
            _task: None,
        };
        this.load(cx);
        this
    }

    pub(super) fn gate(&self, cx: &App) -> AppletGate {
        let repo = self.device.read(cx);
        match &repo.status {
            None => AppletGate::Unsupported,
            Some(s) if !matches!(s.firmware_type, FirmwareType::RSKey | FirmwareType::PicoAll) => {
                AppletGate::Unsupported
            }
            Some(_) => AppletGate::Ready,
        }
    }

    fn load(&mut self, cx: &mut Context<Self>) {
        if self.loading || self.gate(cx) != AppletGate::Ready {
            return;
        }
        self.loading = true;
        cx.notify();
        let weak = cx.entity().downgrade();
        self._task = Some(cx.spawn(async move |_, cx| {
            let res = cx
                .background_executor()
                .spawn(async { DeviceRepo::att_status_blocking() })
                .await;
            let _ = weak.update(cx, |this, cx| {
                this.loading = false;
                match res {
                    Ok(s) => {
                        this.status = Some(s);
                        this.error = None;
                    }
                    Err(error) => {
                        // A failed read must not leave an older "installed" state on screen.
                        this.status = None;
                        this.error = Some(error);
                    }
                }
                cx.notify();
            });
        }));
    }

    pub(super) fn refresh(&mut self, cx: &mut Context<Self>) {
        self.load(cx);
    }

    fn pin_input(window: &mut Window, cx: &mut Context<Self>) -> Entity<InputState> {
        cx.new(|cx| {
            InputState::new(window, cx)
                .masked(true)
                .localized_placeholder("Enter your FIDO PIN, if set", cx)
        })
    }

    // ── Import (key file → chain file → PIN → run) ───────────────────────────

    pub(super) fn open_import(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let handle = window.window_handle();
        let key_recv = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(crate::i18n::tr("Select attestation P-256 private key (PEM/DER)").into()),
        });
        let view = cx.entity().downgrade();
        self._task = Some(cx.spawn(async move |_, cx| {
            let Ok(Ok(Some(kp))) = key_recv.await else {
                return;
            };
            let Some(key_path) = kp.into_iter().next() else {
                return;
            };
            let Ok(key_bytes) = std::fs::read(&key_path) else {
                let _ = view.update(cx, |_, cx| {
                    cx.emit(AttestationEvent::Notification(crate::i18n::tr("Could not read the key file").into()))
                });
                return;
            };
            // Now the chain file.
            let chain_recv = cx.update_window(handle, |_, _window, cx| {
                cx.prompt_for_paths(PathPromptOptions {
                    files: true,
                    directories: false,
                    multiple: false,
                    prompt: Some(crate::i18n::tr("Select certificate chain, leaf first (PEM/DER)").into()),
                })
            });
            let Ok(chain_recv) = chain_recv else { return };
            let Ok(Ok(Some(cp))) = chain_recv.await else {
                return;
            };
            let Some(chain_path) = cp.into_iter().next() else {
                return;
            };
            let Ok(chain_bytes) = std::fs::read(&chain_path) else {
                let _ = view.update(cx, |_, cx| {
                    cx.emit(AttestationEvent::Notification(crate::i18n::tr("Could not read the chain file").into()))
                });
                return;
            };
            let _ = cx.update_window(handle, |_, window, cx| {
                let _ = view.update(cx, |this, cx| {
                    this.open_pin_dialog(
                        crate::i18n::tr("Import Org Attestation"),
                        crate::i18n::tr("Installs the org attestation key and chain (P-256). Requires physical confirmation and, when configured, the FIDO PIN."),
                        move |pin, this, window, cx| {
                            let status = dialog::open_status_dialog(crate::i18n::tr("Importing Attestation"), window, cx);
                            let (kb, cb) = (key_bytes.clone(), chain_bytes.clone());
                            this.run_unit(
                                move || DeviceRepo::att_import_blocking(pin, kb, cb),
                                crate::i18n::tr("Org attestation installed."),
                                status,
                                cx,
                            );
                        },
                        window,
                        cx,
                    );
                });
            });
        }));
    }

    // ── Clear ────────────────────────────────────────────────────────────────

    pub(super) fn open_clear(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_pin_dialog(
            crate::i18n::tr("Remove Org Attestation"),
            crate::i18n::tr("Removes the org attestation and reverts to the self-signed device certificate. Requires physical confirmation and, when configured, the FIDO PIN."),
            |pin, this, window, cx| {
                let status = dialog::open_status_dialog(crate::i18n::tr("Removing Attestation"), window, cx);
                this.run_unit(
                    move || DeviceRepo::att_clear_blocking(pin),
                    crate::i18n::tr("Org attestation removed."),
                    status,
                    cx,
                );
            },
            window,
            cx,
        );
    }

    /// An optional-PIN dialog that invokes `on_submit(pin, this, window, cx)`.
    fn open_pin_dialog(
        &mut self,
        title: &'static str,
        body: &'static str,
        on_submit: impl Fn(Option<String>, &mut Self, &mut Window, &mut Context<Self>) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let pin = Self::pin_input(window, cx);
        let view = cx.entity().downgrade();
        let on_submit = std::rc::Rc::new(on_submit);
        let submit = {
            let pin = pin.clone();
            std::rc::Rc::new(move |window: &mut Window, cx: &mut App| {
                let p = pin.read(cx).text().to_string();
                let p = (!p.is_empty()).then_some(p);
                window.close_dialog(cx);
                let on_submit = on_submit.clone();
                let _ = view.update(cx, |this, cx| on_submit(p, this, window, cx));
            })
        };
        window.open_dialog(cx, move |dialog, _w, _| {
            let pin = pin.clone();
            let ok = submit.clone();
            let btn = submit.clone();
            dialog
                .title(crate::i18n::text(title))
                .child(body)
                .child(
                    gpui_component::v_flex()
                        .gap_2()
                        .pb_2()
                        .child(crate::i18n::tr("FIDO PIN"))
                        .child(gpui_component::input::Input::new(&pin)),
                )
                .on_ok(move |_, window, cx| {
                    ok(window, cx);
                    false
                })
                .footer(move |_, _w, _c, _| {
                    let s = btn.clone();
                    vec![
                        gpui_component::button::Button::new("cancel")
                            .label(crate::i18n::tr("Cancel"))
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                        gpui_component::button::Button::new("go")
                            .primary()
                            .label(crate::i18n::tr("Run"))
                            .on_click(move |_, window, cx| s(window, cx)),
                    ]
                })
        });
    }

    fn run_unit(
        &mut self,
        op: impl FnOnce() -> Result<(), String> + Send + 'static,
        ok_msg: &'static str,
        status: WeakEntity<StatusContent>,
        cx: &mut Context<Self>,
    ) {
        if self.loading {
            return;
        }
        self.loading = true;
        let _ = status.update(cx, |d, cx| {
            d.set_loading(crate::ui::components::copy::CONFIRM_ON_DEVICE, cx)
        });
        cx.notify();
        let weak = cx.entity().downgrade();
        self._task = Some(cx.spawn(async move |_, cx| {
            let res = cx.background_executor().spawn(async move { op() }).await;
            let _ = weak.update(cx, |this, cx| {
                this.loading = false;
                match res {
                    Ok(_) => {
                        let _ = status.update(cx, |d, cx| d.set_success(ok_msg.into(), cx));
                        this.load(cx);
                    }
                    Err(e) => {
                        let _ = status.update(cx, |d, cx| d.set_error(e, cx));
                    }
                }
                cx.notify();
            });
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::{StatusView, can_import, status_view};
    use crate::ui::models::device::AttStatus;

    fn att(installed: bool) -> AttStatus {
        AttStatus {
            installed,
            chain_hash: None,
        }
    }

    #[test]
    fn failed_read_is_an_error_state_not_reading() {
        let view = status_view(false, None, Some("Could not open HID transport: boom"));
        assert!(matches!(view, StatusView::Failed(msg) if msg.contains("boom")));
    }

    #[test]
    fn no_result_yet_is_reading() {
        assert!(matches!(
            status_view(false, None, None),
            StatusView::Reading
        ));
    }

    #[test]
    fn admin_required_takes_precedence_over_a_failure() {
        let view = status_view(true, None, Some("Could not open HID transport"));
        assert!(matches!(view, StatusView::AdminRequired));
    }

    #[test]
    fn loaded_status_is_shown() {
        let status = att(true);
        assert!(matches!(
            status_view(false, Some(&status), None),
            StatusView::Loaded(s) if s.installed
        ));
    }

    #[test]
    fn import_needs_a_known_state_and_no_pending_read() {
        let status = att(false);
        assert!(!can_import(false, &status_view(false, None, None)));
        assert!(!can_import(
            false,
            &status_view(false, None, Some("failed"))
        ));
        assert!(!can_import(false, &status_view(true, None, None)));
        assert!(!can_import(true, &status_view(false, Some(&status), None)));
        assert!(can_import(false, &status_view(false, Some(&status), None)));
    }
}
