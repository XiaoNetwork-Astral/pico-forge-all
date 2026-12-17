//! Firmware management UI; the old full-device Offboard action is no longer exposed.
use crate::error::PFError;
use crate::hal::firmware::{self, Request};
use crate::i18n::LocalizedPlaceholder;
use crate::ui::app::AppModels;
use crate::ui::components::form::{FormErrors, LabeledU8, select_state};
use crate::ui::models::device::DeviceRepo;
use gpui::*;
use gpui_component::{
    WindowExt,
    button::{Button, ButtonVariants},
    input::{Input, InputEvent, InputState},
    select::{SelectEvent, SelectState},
    v_flex,
};

pub struct OffboardViewModel {
    pub(super) device: Entity<DeviceRepo>,
    pub(super) inputs: Vec<Entity<InputState>>,
    pub(super) loading: bool,
    pub(super) log: super::console::Console,
    pub(super) log_scroll: ScrollHandle,
    pub(super) log_level: Entity<SelectState<Vec<LabeledU8>>>,
    pub(super) error: Option<String>,
    pub(super) pending: Option<Request>,
    pub(super) boot_tested: bool,
    task: Option<Task<()>>,
    pub(super) read_status: Option<crate::hal::types::FullDeviceStatus>,
    pub(super) read_attempted: bool,
    pub(super) selection: super::workflow::FirmwareSelection,
}

/// Log text for a failed device read. "No device found" usually means the device is in
/// BOOTSEL (update) mode, where device information cannot be read, so say how to recover.
fn read_failure_message(error: &PFError) -> String {
    match error {
        PFError::NoDevice => crate::i18n::tr(
            "No device found; the device may be in update (BOOTSEL) mode. Switch it to normal mode to read device information.",
        )
        .to_string(),
        other => other.to_string(),
    }
}

pub enum OffboardEvent {
    // Matched by the app and security screens, but not emitted anywhere yet.
    #[allow(dead_code)]
    Notification(String),
}
impl EventEmitter<OffboardEvent> for OffboardViewModel {}
pub(super) const FIELDS: [&str; 5] = [
    "picotool",
    "Device serial",
    "Firmware UF2",
    "Signing key PEM (secp256k1)",
    "Boot key slot (0–3)",
];
impl OffboardViewModel {
    pub fn new(window: &mut Window, cx: &mut Context<Self>, models: &AppModels) -> Self {
        let serial = models
            .device
            .read(cx)
            .status
            .as_ref()
            .map(|s| s.info.serial.clone())
            .unwrap_or_default();
        let values = [
            std::env::var("PICOTOOL").unwrap_or_default(),
            serial,
            String::new(),
            String::new(),
            "0".into(),
        ];
        let inputs: Vec<Entity<InputState>> = values
            .into_iter()
            .enumerate()
            .map(|(i, value)| {
                cx.new(|cx| {
                    let mut input = InputState::new(window, cx).localized_placeholder(
                        if i == 0 {
                            crate::i18n::tr("Automatic (or choose picotool)")
                        } else {
                            crate::i18n::tr(FIELDS[i])
                        },
                        cx,
                    );
                    input.set_value(value, window, cx);
                    input
                })
            })
            .collect();
        for index in [1, 2] {
            cx.subscribe(
                &inputs[index],
                move |this, input, event: &InputEvent, cx| {
                    if matches!(event, InputEvent::Change) {
                        let value = input.read(cx).text().to_string();
                        if index == 2 {
                            this.selection.file_changed(value.trim());
                        } else {
                            this.selection.device_changed(&value.trim().to_uppercase());
                        }
                        this.pending = None;
                        cx.notify();
                    }
                },
            )
            .detach();
        }
        cx.subscribe_in(
            &models.device,
            window,
            |this, _, _: &crate::ui::models::device::DeviceEvent, w, cx| {
                if let Some(serial) = this
                    .device
                    .read(cx)
                    .status
                    .as_ref()
                    .map(|s| s.info.serial.clone())
                {
                    if this.inputs[1].read(cx).text().to_string().is_empty() {
                        this.inputs[1].update(cx, |i, cx| i.set_value(serial, w, cx));
                    }
                    this.read_status = None;
                    this.read_attempted = false;
                    cx.notify();
                }
            },
        )
        .detach();
        let saved_level = crate::preferences::get().log_level;
        let level_options: Vec<_> = super::console::LEVELS
            .iter()
            .enumerate()
            .map(|(index, label)| (*label, index as u8))
            .collect();
        let default_level = super::console::LEVELS
            .iter()
            .position(|level| *level == saved_level)
            .unwrap_or(2);
        let log_level = select_state(window, cx, &level_options, default_level);
        cx.subscribe(
            &log_level,
            |this, _, event: &SelectEvent<Vec<LabeledU8>>, cx| {
                if let SelectEvent::Confirm(Some(value)) = event {
                    let mut preferences = crate::preferences::get();
                    preferences.log_level = super::console::LEVELS[*value as usize].into();
                    if let Err(error) = crate::preferences::save(preferences) {
                        log::warn!("Settings: {error}");
                    }
                    this.log_scroll.scroll_to_bottom();
                    cx.notify();
                }
            },
        )
        .detach();
        Self {
            read_status: None,
            read_attempted: false,
            selection: super::workflow::FirmwareSelection::default(),
            device: models.device.clone(),
            inputs,
            loading: false,
            log: super::console::Console::default(),
            log_scroll: ScrollHandle::new(),
            log_level,
            error: None,
            pending: None,
            boot_tested: false,
            task: None,
        }
    }
    fn read_device(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let serial = self.inputs[1]
            .read(cx)
            .text()
            .to_string()
            .trim()
            .to_uppercase();
        if !firmware::serial_valid(&serial) {
            self.log
                .push("WARN", crate::i18n::tr("Enter a 16-digit device serial."));
            cx.notify();
            return;
        }
        self.loading = true;
        self.read_status = None;
        self.read_attempted = true;
        self.log.push(
            "INFO",
            crate::i18n::format(
                "Reading device information\nRequested serial: {0}",
                std::slice::from_ref(&serial),
            ),
        );
        self.task = Some(cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    let state = DeviceRepo::read_device_state_blocking()
                        .map_err(|e| read_failure_message(&e))?;
                    if !state.status.info.serial.eq_ignore_ascii_case(&serial) {
                        return Err(crate::i18n::format(
                            "Device {0} is not connected in normal mode.",
                            std::slice::from_ref(&serial),
                        ));
                    }
                    Ok(state)
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.loading = false;
                match result {
                    Ok(state) => {
                        this.log
                            .push("INFO", crate::i18n::tr("Device information refreshed."));
                        let status = state.status.clone();
                        this.device
                            .update(cx, |device, cx| device.apply_fresh_state(state, cx));
                        this.read_status = Some(status);
                    }
                    Err(error) => this.log.push("ERROR", error),
                }
                this.log_scroll.scroll_to_bottom();
                cx.notify();
            });
        }));
        cx.notify();
    }
    fn request(&self, action: &str, cx: &App) -> Request {
        let text = |i: usize| {
            self.inputs[i]
                .read(cx)
                .text()
                .to_string()
                .trim()
                .to_string()
        };
        Request {
            action: action.into(),
            picotool: text(0),
            serial: text(1).to_uppercase(),
            firmware: text(2),
            key: text(3),
            output: String::new(),
            slot: text(4).parse().unwrap_or(u8::MAX),
            ..Default::default()
        }
    }
    pub(super) fn select_file(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(crate::i18n::tr("Select").into()),
        });
        let field = self.inputs[index].clone();
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(paths))) = receiver.await
                && let Some(path) = paths.first()
            {
                let _ = cx.update(|window, cx| {
                    field.update(cx, |input, cx| {
                        input.set_value(path.to_string_lossy().to_string(), window, cx)
                    });
                    if index == 2 {
                        let _ = this.update(cx, |this, cx| this.start("image", window, cx));
                    }
                });
            }
        })
        .detach();
    }
    pub(crate) fn start(
        &mut self,
        action: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.loading {
            return;
        }
        if action == "info" {
            self.read_device(window, cx);
            return;
        }
        let request = self.request(action, cx);
        if action == "flash" || action == "prepare" {
            self.confirm(request, window, cx);
        } else {
            if matches!(action, "image" | "inspect") {
                self.selection = super::workflow::FirmwareSelection::default();
            }
            self.run(request, window, cx);
        }
    }
    fn write_or_confirm_mismatch(
        &mut self,
        mut request: Request,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self
            .selection
            .assessment
            .as_ref()
            .is_some_and(|a| a.mismatch)
            && !request.mismatch_accepted
        {
            let weak = cx.entity().downgrade();
            request.mismatch_accepted = true;
            window.open_dialog(cx, move |dialog, _, _| {
                let request = request.clone();
                let weak = weak.clone();
                dialog.title(crate::i18n::tr("Different firmware signing key"))
                    .child(crate::i18n::tr("The signing key differs from the installed firmware, or no installed key is available. Secure Boot is off. Continue only if you trust this firmware's source."))
                    .footer(move |_, _, _, _| {
                        let request = request.clone(); let weak = weak.clone();
                        vec![
                            Button::new("cancel-mismatch").label(crate::i18n::tr("Cancel")).on_click(|_, w, cx| w.close_dialog(cx)),
                            Button::new("accept-mismatch").danger().label(crate::i18n::tr("Continue with update")).on_click(move |_, w, cx| {
                                w.close_dialog(cx);
                                let _ = weak.update(cx, |this, cx| this.run(request.clone(), w, cx));
                            })
                        ]
                    })
            });
        } else {
            self.run(request, window, cx);
        }
    }
    pub(super) fn confirm_pending(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(mut request) = self.pending.clone() {
            request.boot_tested = self.boot_tested;
            self.confirm(request, window, cx);
        }
    }
    fn confirm(&mut self, request: Request, window: &mut Window, cx: &mut Context<Self>) {
        let verb = if request.action == "prepare" {
            "ERASE".into()
        } else {
            request.action.to_uppercase()
        };
        let phrase =
            crate::i18n::format("{0} {1}", &[verb.to_string(), request.serial.to_string()]);
        let warning = match request.action.as_str() {
            "flash" => crate::i18n::tr(
                "Flashing firmware may erase your data. Back up anything you need before continuing.",
            ),
            "prepare" => crate::i18n::tr(
                "This erases all application credentials, PINs and settings. Firmware and permanent hardware locks are retained.",
            ),
            _ => crate::i18n::tr(
                "This permanently programs the reviewed security fuses. It cannot be undone. Keep the trusted signing key backed up.",
            ),
        };
        let warning_title =
            crate::i18n::tr(if matches!(request.action.as_str(), "flash" | "prepare") {
                "Data loss warning"
            } else {
                "Confirm device operation"
            });
        let input = cx.new(|cx| InputState::new(window, cx).placeholder(phrase.clone()));
        let errors = FormErrors::default();
        errors.watch(0, &input, window, cx);
        let weak = cx.entity().downgrade();
        let submit = std::rc::Rc::new({
            let input = input.clone();
            let phrase = phrase.clone();
            let errors = errors.clone();
            move |w: &mut Window, cx: &mut App| {
                let value = input.read(cx).text().to_string();
                if value != phrase {
                    errors.set(
                        0,
                        crate::i18n::tr(
                            "Confirmation text does not match. Enter the phrase shown above.",
                        ),
                    );
                    w.refresh();
                    return;
                }
                let mut request = request.clone();
                request.phrase = value;
                if request.action == "flash" {
                    request.action = "check".into();
                }
                w.close_dialog(cx);
                let _ = weak.update(cx, |this, cx| this.run(request, w, cx));
            }
        });
        window.open_dialog(cx, move |dialog, _, _| {
            let submit = submit.clone();
            let ok = submit.clone();
            let prompt = crate::i18n::format("Type {0} to continue", std::slice::from_ref(&phrase));
            let highlights = prompt.find(&phrase).map(|start| {
                (
                    start..start + phrase.len(),
                    HighlightStyle {
                        color: Some(rgb(0x67e8f9).into()),
                        font_weight: Some(FontWeight::BOLD),
                        ..Default::default()
                    },
                )
            });
            let mut editor = Input::new(&input);
            let mut field = v_flex().gap_2();
            let error = errors.message(0);
            if error.is_some() {
                editor = editor.border_color(rgb(0xef4444));
            }
            field = field.child(editor);
            if let Some(error) = error {
                field = field.child(div().text_sm().text_color(rgb(0xef4444)).child(error));
            }
            dialog
                .title(crate::i18n::tr("Confirm device operation"))
                .border_1()
                .border_color(rgb(0xef4444))
                .child(
                    v_flex()
                        .gap_3()
                        .child(crate::ui::components::notice::warning(
                            warning_title,
                            warning,
                            true,
                        ))
                        .child(div().child(StyledText::new(prompt).with_highlights(highlights)))
                        .child(field),
                )
                .on_ok(move |_, w, cx| {
                    ok(w, cx);
                    false
                })
                .footer(move |_, _, _, _| {
                    let submit = submit.clone();
                    vec![
                        Button::new("cancel-firmware")
                            .label(crate::i18n::tr("Cancel"))
                            .on_click(|_, w, cx| w.close_dialog(cx)),
                        Button::new("confirm-firmware")
                            .danger()
                            .label(crate::i18n::tr("Confirm"))
                            .on_click(move |_, w, cx| submit(w, cx)),
                    ]
                })
        });
    }
    fn run(&mut self, request: Request, window: &mut Window, cx: &mut Context<Self>) {
        if self.loading {
            return;
        }
        self.loading = true;
        self.error = None;
        self.pending = None;
        let (log_tx, log_rx) = std::sync::mpsc::channel();
        let (result_tx, result_rx) = std::sync::mpsc::channel();
        let next = request.clone();
        std::thread::spawn(move || {
            let _ = result_tx.send(firmware::run(request, log_tx));
        });
        self.task = Some(cx.spawn_in(window, async move |this, cx| {
            loop {
                let mut lines: Vec<_> = log_rx.try_iter().collect();
                let result = result_rx.try_recv();
                lines.extend(log_rx.try_iter());
                let finished = !matches!(result, Err(std::sync::mpsc::TryRecvError::Empty));
                let _ = cx.update(|window, cx| {
                    let _ = this.update(cx, |this, cx| {
                        let has_output = !lines.is_empty() || finished;
                        for line in lines {
                            this.log.worker(line);
                        }
                        match result {
                            Ok(Ok(result)) => {
                                this.loading = false;
                                if let Some(image) = result.image {
                                    let path = result
                                        .output
                                        .clone()
                                        .unwrap_or_else(|| next.firmware.clone());
                                    this.selection.inspected(
                                        path,
                                        image,
                                        result.assessment.clone(),
                                    );
                                }
                                if let Some(path) = result.output {
                                    this.inputs[2]
                                        .update(cx, |i, cx| i.set_value(path, window, cx));
                                }
                                if let Some(a) = result.assessment
                                    && let Some(req) = super::workflow::confirmed_flash(&next, &a)
                                {
                                    this.write_or_confirm_mismatch(req, window, cx);
                                }
                                if let Some(review) = result.review {
                                    let mut req = next.clone();
                                    req.review = Some(review);
                                    this.pending = Some(req);
                                    this.boot_tested = false;
                                }
                            }
                            Ok(Err(error)) => {
                                this.loading = false;
                                this.log.push("ERROR", error.clone());
                                this.error = Some(error);
                            }
                            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                                this.loading = false;
                                this.log.push(
                                    "ERROR",
                                    crate::i18n::tr("Firmware worker stopped unexpectedly."),
                                );
                            }
                            _ => {}
                        }
                        if has_output {
                            this.log_scroll.scroll_to_bottom();
                        }
                        cx.notify();
                    });
                });
                if finished {
                    break;
                }
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(60))
                    .await;
            }
        }));
        cx.notify();
    }
}
