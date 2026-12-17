//! Modal dialog components for PIN prompts, confirmations, and status display.

use super::form::FormErrors;
use crate::i18n::LocalizedPlaceholder;
use gpui::*;
use gpui_component::{
    Disableable, WindowExt,
    button::{Button, ButtonVariant, ButtonVariants},
    h_flex,
    input::{InputEvent, InputState},
    v_flex,
};

type PinPromptCallback = std::rc::Rc<dyn Fn(String, WeakEntity<PinPromptContent>, &mut App)>;
type ConfirmCallback = std::rc::Rc<dyn Fn(WeakEntity<ConfirmContent>, &mut Window, &mut App)>;
type ChangePinCallback =
    std::rc::Rc<dyn Fn(String, String, WeakEntity<ChangePinContent>, &mut App)>;
type SetPinCallback = std::rc::Rc<dyn Fn(String, WeakEntity<SetPinContent>, &mut App)>;

#[derive(Clone, Default)]
enum DialogPhase {
    #[default]
    Input,
    Loading,
    /// Indicates the dialog is blocked on an asynchronous background task,
    /// presenting a specific dynamic status message to guide the user (e.g. "Waiting for touch...").
    LoadingWithMessage(String),
    Success(String),
    Error(String),
}

#[derive(Default)]
struct OperationClock {
    started: Option<std::time::Instant>,
    task: Option<Task<()>>,
}
impl OperationClock {
    fn start<T: 'static>(&mut self, cx: &mut Context<T>) {
        if self.task.is_some() {
            return;
        }
        self.started = Some(std::time::Instant::now());
        self.task = Some(cx.spawn(async |this, cx| {
            loop {
                cx.background_executor()
                    .timer(std::time::Duration::from_secs(1))
                    .await;
                if this.update(cx, |_, cx| cx.notify()).is_err() {
                    break;
                }
            }
        }));
    }
    fn stop(&mut self) {
        self.task = None;
    }
    fn label(&self) -> impl IntoElement {
        let seconds = self.started.map(|t| t.elapsed().as_secs()).unwrap_or(0);
        div()
            .text_sm()
            .text_color(rgb(0xa1a1aa))
            .child(crate::i18n::format(
                "Elapsed: {0}m {1}s",
                &[format!("{}", seconds / 60), format!("{:02}", seconds % 60)],
            ))
    }
}

/// Phase and elapsed-time clock shared by every dialog content entity.
#[derive(Default)]
pub struct DialogState {
    phase: DialogPhase,
    clock: OperationClock,
}

impl DialogState {
    /// Enter a phase that runs an operation, starting the elapsed-time clock.
    fn begin<T: 'static>(&mut self, phase: DialogPhase, cx: &mut Context<T>) {
        self.clock.start(cx);
        self.phase = phase;
        cx.notify();
    }

    /// Enter a phase that ends the operation, stopping the elapsed-time clock.
    fn end<T: 'static>(&mut self, phase: DialogPhase, cx: &mut Context<T>) {
        self.clock.stop();
        self.phase = phase;
        cx.notify();
    }

    fn is_busy(&self) -> bool {
        matches!(
            self.phase,
            DialogPhase::Loading | DialogPhase::LoadingWithMessage(_)
        )
    }

    fn is_success(&self) -> bool {
        matches!(self.phase, DialogPhase::Success(_))
    }

    fn is_error(&self) -> bool {
        matches!(self.phase, DialogPhase::Error(_))
    }

    /// Submitting is refused while an operation runs or after it has succeeded.
    fn can_submit(&self) -> bool {
        !self.is_busy() && !self.is_success()
    }

    fn error_message(&self) -> Option<String> {
        match &self.phase {
            DialogPhase::Error(message) => Some(message.clone()),
            _ => None,
        }
    }
}

/// Behaviour shared by the dialog content entities. Each content supplies its
/// state and, when it has one, its submit action; the phase transitions are defined once here.
pub trait DialogContent: Sized + 'static {
    fn dialog_state(&self) -> &DialogState;
    fn dialog_state_mut(&mut self) -> &mut DialogState;

    /// Runs the submit action (Enter key or primary button). Contents without one keep this no-op.
    fn submit(&mut self, _cx: &mut Context<Self>) {}

    /// Shows the busy state with the default "Working…" text.
    fn set_working(&mut self, cx: &mut Context<Self>) {
        self.dialog_state_mut().begin(DialogPhase::Loading, cx);
    }

    /// Shows the busy state with a message describing the current step.
    fn set_loading(&mut self, msg: impl Into<String>, cx: &mut Context<Self>) {
        let phase = DialogPhase::LoadingWithMessage(crate::i18n::text(msg.into()));
        self.dialog_state_mut().begin(phase, cx);
    }

    /// Transition the dialog to a success state.
    fn set_success(&mut self, msg: String, cx: &mut Context<Self>) {
        let phase = DialogPhase::Success(crate::i18n::text(msg));
        self.dialog_state_mut().end(phase, cx);
    }

    /// Transition the dialog to an error state with the given message.
    fn set_error(&mut self, msg: String, cx: &mut Context<Self>) {
        let phase = DialogPhase::Error(crate::i18n::text(msg));
        self.dialog_state_mut().end(phase, cx);
    }
}

/// Optional copyable output, kept in the operation dialog until it is dismissed.
#[derive(Clone)]
pub struct OperationResult {
    pub label: String,
    pub display: String,
    pub copy: String,
}

fn success_message(msg: &str) -> AnyElement {
    success_with_result(msg, None)
}

fn success_with_result(msg: &str, result: Option<&OperationResult>) -> AnyElement {
    let mut body = v_flex().w_full().gap_4().child(
        div()
            .w_full()
            .px_3()
            .py_2()
            .rounded_md()
            .bg(rgb(0x18181b))
            .text_sm()
            .text_color(rgb(0x22c55e))
            .child(crate::i18n::text(msg)),
    );
    let mut buttons = h_flex().w_full().justify_end().gap_2();
    if let Some(result) = result {
        body = body.child(
            v_flex()
                .w_full()
                .gap_2()
                .child(
                    div()
                        .text_sm()
                        .text_color(rgb(0xa1a1aa))
                        .child(result.label.clone()),
                )
                .child(
                    div()
                        .id("operation-result")
                        .w_full()
                        .max_h(px(240.))
                        .overflow_y_scroll()
                        .p_3()
                        .rounded_md()
                        .bg(rgb(0x18181b))
                        .text_sm()
                        .font_family("monospace")
                        .child(result.display.clone()),
                ),
        );
        let copy = result.copy.clone();
        buttons = buttons.child(
            Button::new("copy-result")
                .label(crate::i18n::tr("Copy"))
                .on_click(move |_, _, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(copy.clone()));
                }),
        );
    }
    body.child(
        buttons.child(
            Button::new("done")
                .label(crate::i18n::tr("Done"))
                .on_click(|_, window, cx| window.close_dialog(cx)),
        ),
    )
    .into_any_element()
}

/// Red error box shown above the form or the close button.
fn error_box(message: String) -> impl IntoElement {
    div()
        .px_3()
        .py_2()
        .rounded_md()
        .bg(rgb(0x18181b))
        .text_sm()
        .text_color(rgb(0xef4444))
        .child(render_error_message(message))
}

fn cancel_button() -> Button {
    Button::new("cancel")
        .label(crate::i18n::tr("Cancel"))
        .on_click(|_, window, cx| window.close_dialog(cx))
}

/// Spinner panel with the step message and elapsed time, used while a PIN dialog is busy.
fn working_view(state: &DialogState) -> AnyElement {
    v_flex()
        .gap_4()
        .items_center()
        .child(match &state.phase {
            DialogPhase::LoadingWithMessage(msg) => msg.clone(),
            _ => crate::i18n::tr("Working…").into(),
        })
        .child(state.clock.label())
        .child(
            Button::new("working")
                .label(crate::i18n::tr("Working…"))
                .loading(true),
        )
        .into_any_element()
}

/// Success and busy views shared by the PIN dialogs. `None` means the form should be shown.
fn pin_status_view(state: &DialogState) -> Option<AnyElement> {
    match &state.phase {
        DialogPhase::Success(msg) => Some(success_message(msg)),
        DialogPhase::Loading | DialogPhase::LoadingWithMessage(_) => Some(working_view(state)),
        _ => None,
    }
}

/// Cancel and primary submit buttons shared by the PIN dialogs.
fn submit_row<T: DialogContent>(
    confirm_label: SharedString,
    cx: &mut Context<T>,
) -> impl IntoElement {
    h_flex().justify_end().gap_2().child(cancel_button()).child(
        Button::new("confirm")
            .primary()
            .label(confirm_label)
            .on_click(cx.listener(|this, _, _, cx| this.submit(cx))),
    )
}

/// Subscribes to Enter in a PIN input so it submits the dialog.
fn submit_on_enter<T: DialogContent>(
    input: &Entity<InputState>,
    cx: &mut Context<T>,
) -> Subscription {
    cx.subscribe(input, |this: &mut T, _, event, cx| {
        if matches!(event, InputEvent::PressEnter { .. }) {
            this.submit(cx);
        }
    })
}

fn masked_pin_input(
    window: &mut Window,
    cx: &mut App,
    placeholder: impl Into<SharedString>,
) -> Entity<InputState> {
    let placeholder = placeholder.into();
    cx.new(|cx| {
        InputState::new(window, cx)
            .localized_placeholder(placeholder, cx)
            .masked(true)
    })
}

/// Checks a new PIN and its repeat, reporting errors on fields 1 and 2 of the PIN forms.
fn check_new_pin(errors: &FormErrors, new_pin: &str, confirm_pin: &str) {
    errors.required(1, crate::i18n::tr("New PIN"), new_pin);
    errors.required(2, crate::i18n::tr("Repeat new PIN"), confirm_pin);
    if !new_pin.is_empty() && new_pin.chars().count() < 4 {
        errors.set(
            1,
            crate::i18n::tr("PIN must contain at least 4 characters."),
        );
    }
    if !confirm_pin.is_empty() && new_pin != confirm_pin {
        errors.set(2, crate::i18n::tr("New PIN entries do not match."));
    }
}

/// Opens `content` in a modal. The title and keyboard policy follow the content's phase
/// and live here rather than in the content entity.
fn open_content_dialog<T: DialogContent + Render>(
    window: &mut Window,
    cx: &mut App,
    content: Entity<T>,
    title: SharedString,
) {
    window
        .observe(&content, cx, |_, window, _| window.refresh())
        .detach();
    window.open_dialog(cx, move |dialog, _, cx| {
        let state = content.read(cx).dialog_state();
        let dialog_title = if state.is_error() {
            SharedString::from(crate::i18n::tr("Error"))
        } else if state.is_success() {
            SharedString::from(crate::i18n::tr("Success"))
        } else {
            title.clone()
        };
        dialog
            .title(dialog_title)
            .keyboard(!state.is_busy())
            .child(content.clone())
            .overlay_closable(false)
            .close_button(false)
    });
}

/// Dialog content for collecting the FIDO PIN from the user.
pub struct PinPromptContent {
    errors: FormErrors,
    state: DialogState,
    description: SharedString,
    warning: Option<SharedString>,
    confirm_label: SharedString,
    pin_input: Entity<InputState>,
    on_confirm: PinPromptCallback,
    _subscription: Subscription,
}

impl DialogContent for PinPromptContent {
    fn dialog_state(&self) -> &DialogState {
        &self.state
    }

    fn dialog_state_mut(&mut self) -> &mut DialogState {
        &mut self.state
    }

    fn submit(&mut self, cx: &mut Context<Self>) {
        if !self.state.can_submit() {
            return;
        }
        let pin = self.pin_input.read(cx).text().to_string();
        self.errors.clear();
        self.errors.required(0, "PIN", &pin);
        if !self.errors.is_empty() {
            cx.notify();
            return;
        }
        let handle = cx.entity().downgrade();
        self.set_working(cx);
        (self.on_confirm)(pin, handle, cx);
    }
}

impl Render for PinPromptContent {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(view) = pin_status_view(&self.state) {
            return view;
        }
        let mut form = v_flex().gap_4().child(self.description.clone());
        if let Some(warning) = &self.warning {
            form = form.child(
                div()
                    .text_sm()
                    .text_color(rgb(0xef4444))
                    .child(warning.clone()),
            );
        }
        form.children(self.state.error_message().map(error_box))
            .child(self.errors.field(0, "PIN", &self.pin_input, true))
            .child(submit_row(self.confirm_label.clone(), cx))
            .into_any_element()
    }
}

/// Open a PIN prompt dialog and return the submitted PIN.
#[allow(clippy::too_many_arguments)]
pub fn open_pin_prompt(
    title: &str,
    description: &str,
    placeholder: &str,
    warning: Option<&str>,
    confirm_label: &str,
    window: &mut Window,
    cx: &mut App,
    on_confirm: impl Fn(String, WeakEntity<PinPromptContent>, &mut App) + 'static,
) {
    let title_str = SharedString::from(title.to_string());
    let description = SharedString::from(description.to_string());
    let warning = warning.map(|w| SharedString::from(w.to_string()));
    let confirm_label = SharedString::from(confirm_label.to_string());
    let pin_input = masked_pin_input(window, cx, SharedString::from(placeholder.to_string()));

    let content = cx.new(|cx| PinPromptContent {
        errors: FormErrors::default(),
        state: DialogState::default(),
        description,
        warning,
        confirm_label,
        pin_input: pin_input.clone(),
        on_confirm: std::rc::Rc::new(on_confirm),
        _subscription: submit_on_enter(&pin_input, cx),
    });

    let errors = content.read(cx).errors.clone();
    errors.watch(0, &content.read(cx).pin_input.clone(), window, cx);
    open_content_dialog(window, cx, content, title_str);
}

/// Dialog content for confirming a destructive or irreversible action.
pub struct ConfirmContent {
    state: DialogState,
    message: String,
    ok_label: SharedString,
    ok_variant: ButtonVariant,
    on_ok: ConfirmCallback,
}

impl DialogContent for ConfirmContent {
    fn dialog_state(&self) -> &DialogState {
        &self.state
    }

    fn dialog_state_mut(&mut self) -> &mut DialogState {
        &mut self.state
    }
}

impl ConfirmContent {
    /// Ok and Cancel buttons. Ok switches to the busy state before handing off to `on_ok`.
    fn action_row(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let on_ok = self.on_ok.clone();
        let handle = cx.entity().downgrade();
        h_flex().justify_end().gap_2().child(cancel_button()).child(
            Button::new("ok")
                .with_variant(self.ok_variant)
                .label(self.ok_label.clone())
                .on_click(move |_, window, cx| {
                    if let Some(h) = handle.upgrade() {
                        h.update(cx, |this, cx| this.set_working(cx));
                    }
                    on_ok(handle.clone(), window, cx);
                }),
        )
    }

    fn form(&self, error: Option<String>, cx: &mut Context<Self>) -> AnyElement {
        v_flex()
            .gap_4()
            .child(self.message.clone())
            .children(error.map(error_box))
            .child(self.action_row(cx))
            .into_any_element()
    }
}

impl Render for ConfirmContent {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        match &self.state.phase {
            DialogPhase::Success(msg) => success_message(msg),

            DialogPhase::Loading | DialogPhase::LoadingWithMessage(_) => v_flex()
                .gap_4()
                .child(self.state.clock.label())
                .child(self.message.clone())
                .child(
                    h_flex()
                        .justify_end()
                        .gap_2()
                        .child(
                            Button::new("cancel")
                                .label(crate::i18n::tr("Cancel"))
                                .disabled(true),
                        )
                        .child(
                            Button::new("ok")
                                .with_variant(self.ok_variant)
                                .label(crate::i18n::tr("Loading..."))
                                .loading(true),
                        ),
                )
                .into_any_element(),

            DialogPhase::Error(err_msg) => self.form(Some(err_msg.clone()), cx),
            DialogPhase::Input => self.form(None, cx),
        }
    }
}

/// Open a confirmation dialog and return whether the user accepted.
pub fn open_confirm(
    title: &str,
    message: String,
    ok_label: &str,
    ok_variant: ButtonVariant,
    window: &mut Window,
    cx: &mut App,
    on_ok: impl Fn(WeakEntity<ConfirmContent>, &mut Window, &mut App) + 'static,
) {
    let content = cx.new(|_cx| ConfirmContent {
        state: DialogState::default(),
        message,
        ok_label: SharedString::from(ok_label.to_string()),
        ok_variant,
        on_ok: std::rc::Rc::new(on_ok),
    });

    open_content_dialog(window, cx, content, SharedString::from(title.to_string()));
}

/// Dialog content for changing an existing FIDO PIN.
pub struct ChangePinContent {
    errors: FormErrors,
    state: DialogState,
    current_pin: Entity<InputState>,
    new_pin: Entity<InputState>,
    confirm_pin: Entity<InputState>,
    on_confirm: ChangePinCallback,
    _subscriptions: Vec<Subscription>,
}

impl DialogContent for ChangePinContent {
    fn dialog_state(&self) -> &DialogState {
        &self.state
    }

    fn dialog_state_mut(&mut self) -> &mut DialogState {
        &mut self.state
    }

    fn submit(&mut self, cx: &mut Context<Self>) {
        if !self.state.can_submit() {
            return;
        }

        let current_pin_text = self.current_pin.read(cx).text().to_string();
        let new_pin_text = self.new_pin.read(cx).text().to_string();
        let confirm_pin_text = self.confirm_pin.read(cx).text().to_string();

        self.errors.clear();
        self.errors
            .required(0, crate::i18n::tr("Current PIN"), &current_pin_text);
        check_new_pin(&self.errors, &new_pin_text, &confirm_pin_text);
        if !self.errors.is_empty() {
            cx.notify();
            return;
        }

        let handle = cx.entity().downgrade();
        self.set_working(cx);
        (self.on_confirm)(current_pin_text, new_pin_text, handle, cx);
    }
}

impl Render for ChangePinContent {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(view) = pin_status_view(&self.state) {
            return view;
        }
        let form = v_flex().gap_4().child(SharedString::from(crate::i18n::tr(
            "Enter your current PIN and choose a new one.",
        )));

        form.children(self.state.error_message().map(error_box))
            .child(
                self.errors
                    .field(0, crate::i18n::tr("Current PIN"), &self.current_pin, true),
            )
            .child(
                self.errors
                    .field(1, crate::i18n::tr("New PIN"), &self.new_pin, true),
            )
            .child(self.errors.field(
                2,
                crate::i18n::tr("Repeat new PIN"),
                &self.confirm_pin,
                true,
            ))
            .child(submit_row(SharedString::from(crate::i18n::tr("Save")), cx))
            .into_any_element()
    }
}

/// Open a dialog to change the FIDO PIN.
pub fn open_change_pin(
    window: &mut Window,
    cx: &mut App,
    on_confirm: impl Fn(String, String, WeakEntity<ChangePinContent>, &mut App) + 'static,
) {
    let current_pin = masked_pin_input(window, cx, "Enter current PIN");
    let new_pin = masked_pin_input(window, cx, "Enter new PIN");
    let confirm_pin = masked_pin_input(window, cx, "Confirm new PIN");

    let content = cx.new(|cx| {
        let sub = submit_on_enter(&confirm_pin, cx);

        ChangePinContent {
            errors: FormErrors::default(),
            state: DialogState::default(),
            current_pin,
            new_pin,
            confirm_pin,
            on_confirm: std::rc::Rc::new(on_confirm),
            _subscriptions: vec![sub],
        }
    });

    let errors = content.read(cx).errors.clone();
    errors.watch(0, &content.read(cx).current_pin.clone(), window, cx);
    errors.watch(1, &content.read(cx).new_pin.clone(), window, cx);
    errors.watch(2, &content.read(cx).confirm_pin.clone(), window, cx);
    open_content_dialog(
        window,
        cx,
        content,
        SharedString::from(crate::i18n::tr("Change PIN")),
    );
}

/// Dialog content for setting an initial FIDO PIN.
pub struct SetPinContent {
    errors: FormErrors,
    state: DialogState,
    new_pin: Entity<InputState>,
    confirm_pin: Entity<InputState>,
    on_confirm: SetPinCallback,
    _subscriptions: Vec<Subscription>,
}

impl DialogContent for SetPinContent {
    fn dialog_state(&self) -> &DialogState {
        &self.state
    }

    fn dialog_state_mut(&mut self) -> &mut DialogState {
        &mut self.state
    }

    fn submit(&mut self, cx: &mut Context<Self>) {
        if !self.state.can_submit() {
            return;
        }

        let new_pin_text = self.new_pin.read(cx).text().to_string();
        let confirm_pin_text = self.confirm_pin.read(cx).text().to_string();

        self.errors.clear();
        check_new_pin(&self.errors, &new_pin_text, &confirm_pin_text);
        if !self.errors.is_empty() {
            cx.notify();
            return;
        }

        let handle = cx.entity().downgrade();
        self.set_working(cx);
        (self.on_confirm)(new_pin_text, handle, cx);
    }
}

impl Render for SetPinContent {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(view) = pin_status_view(&self.state) {
            return view;
        }
        let form = v_flex().gap_4().child(SharedString::from(crate::i18n::tr(
            "Choose a PIN for your pico-key.",
        )));

        form.children(self.state.error_message().map(error_box))
            .child(
                self.errors
                    .field(1, crate::i18n::tr("New PIN"), &self.new_pin, true),
            )
            .child(self.errors.field(
                2,
                crate::i18n::tr("Repeat new PIN"),
                &self.confirm_pin,
                true,
            ))
            .child(submit_row(SharedString::from(crate::i18n::tr("Save")), cx))
            .into_any_element()
    }
}

/// Open a dialog to set an initial FIDO PIN.
pub fn open_setup_pin(
    window: &mut Window,
    cx: &mut App,
    on_confirm: impl Fn(String, WeakEntity<SetPinContent>, &mut App) + 'static,
) {
    let new_pin = masked_pin_input(window, cx, "Enter new PIN");
    let confirm_pin = masked_pin_input(window, cx, "Confirm new PIN");

    let content = cx.new(|cx| {
        let sub = submit_on_enter(&confirm_pin, cx);

        SetPinContent {
            errors: FormErrors::default(),
            state: DialogState::default(),
            new_pin,
            confirm_pin,
            on_confirm: std::rc::Rc::new(on_confirm),
            _subscriptions: vec![sub],
        }
    });

    let errors = content.read(cx).errors.clone();
    errors.watch(1, &content.read(cx).new_pin.clone(), window, cx);
    errors.watch(2, &content.read(cx).confirm_pin.clone(), window, cx);
    open_content_dialog(
        window,
        cx,
        content,
        SharedString::from(crate::i18n::tr("Set Up PIN")),
    );
}

/// Dialog content for showing operation progress, success, or error.
pub struct StatusContent {
    result: Option<OperationResult>,
    state: DialogState,
}

impl DialogContent for StatusContent {
    fn dialog_state(&self) -> &DialogState {
        &self.state
    }

    fn dialog_state_mut(&mut self) -> &mut DialogState {
        &mut self.state
    }
}

impl StatusContent {
    pub fn set_result(&mut self, msg: String, result: OperationResult, cx: &mut Context<Self>) {
        self.result = Some(result);
        self.set_success(msg, cx);
    }
}

impl Render for StatusContent {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        match &self.state.phase {
            DialogPhase::Success(msg) => success_with_result(msg, self.result.as_ref()),

            DialogPhase::Error(err_msg) => v_flex()
                .gap_4()
                .child(error_box(err_msg.clone()))
                .child(
                    h_flex().justify_end().child(
                        Button::new("close")
                            .label(crate::i18n::tr("Close"))
                            .on_click(|_, window, cx| {
                                window.close_dialog(cx);
                            }),
                    ),
                )
                .into_any_element(),

            _ => v_flex()
                .gap_4()
                .items_center()
                .child(match &self.state.phase {
                    DialogPhase::LoadingWithMessage(msg) => msg.clone(),
                    _ => crate::i18n::tr("Applying configuration…").into(),
                })
                .child(self.state.clock.label())
                .child(
                    Button::new("loading")
                        .primary()
                        .label(crate::i18n::tr("Working…"))
                        .loading(true),
                )
                .into_any_element(),
        }
    }
}

/// Open a status dialog showing progress, success, or error state.
pub fn open_status_dialog(
    title: &str,
    window: &mut Window,
    cx: &mut App,
) -> WeakEntity<StatusContent> {
    let content = cx.new(|cx| {
        let mut state = DialogState {
            phase: DialogPhase::Loading,
            clock: OperationClock::default(),
        };
        state.clock.start(cx);
        StatusContent {
            result: None,
            state,
        }
    });

    let handle = content.downgrade();
    open_content_dialog(window, cx, content, SharedString::from(title.to_string()));
    handle
}

fn render_error_message(msg: String) -> impl IntoElement {
    let msg = crate::i18n::text(msg);
    let troubleshooting_phrase = crate::i18n::tr("troubleshooting guide");
    let url = "https://github.com/librekeys/picoforge/wiki/Troubleshooting#1-my-key-is-not-detected-by-picoforge-or-picoforge-displays-a-device-status-of-online---fido-and-there-are-some-settings-that-i-cannot-configure";

    if msg.contains(troubleshooting_phrase) {
        v_flex()
            .child(crate::i18n::tr("The device firmware does not support being configured in fido only communication mode."))
            .child(
                h_flex()
                    .gap_1()
                    .child(crate::i18n::tr("Have a look at the"))
                    .child(
                        div()
                            .text_color(rgb(0x3b82f6))
                            .cursor_pointer()
                            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                cx.open_url(url);
                            })
                            .child(troubleshooting_phrase.to_string()),
                    )
                    .child(crate::i18n::tr("to fix this")),
            )
    } else {
        div().child(msg)
    }
}
