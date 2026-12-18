//! Load only encrypted OpenSC file contents into the import form.
use super::*;
use std::{cell::RefCell, rc::Rc};

pub(super) fn validate(action: Action, args: &[String], errors: &FormErrors) {
    let importing = matches!(action, Action::DkekFile) || !args[1].trim().is_empty();
    if importing && let Err(e) = hsm::validate_pin(args[0].as_bytes()) {
        errors.set(0, crate::i18n::text(e.to_string()));
    }
    let parsed = if matches!(action, Action::DkekFile) {
        if args[2].is_empty() {
            errors.set(2, crate::i18n::tr("Enter the OpenSC file password."));
        }
        hsm::dkek::EncryptedShare::from_hex(&args[1]).map(|_| ())
    } else {
        hsm::dkek::raw_share(&args[1]).map(|_| ())
    };
    if let Err(e) = parsed {
        errors.set(1, crate::i18n::text(e.to_string()));
    }
}

#[derive(Default)]
enum Selection {
    #[default]
    Paste,
    Reading,
    File(String),
    Failed(String),
}

#[derive(Clone, Default)]
pub(super) struct Picker(Rc<RefCell<Selection>>);

impl Picker {
    pub(super) fn reading(&self) -> bool {
        matches!(*self.0.borrow(), Selection::Reading)
    }

    pub(super) fn field(
        &self,
        input: &Entity<InputState>,
        errors: &FormErrors,
        label: &str,
        cx: &App,
    ) -> impl IntoElement {
        let picker = self.clone();
        let field = input.clone();
        let choose = Button::new("choose-dkek")
            .label(crate::i18n::tr("Choose .pbe file"))
            .disabled(self.reading())
            .on_click(move |_, w, cx| picker.choose(&field, w, cx));
        let mut section = v_flex().gap_2().child(choose);
        match &*self.0.borrow() {
            Selection::Reading => section.child(crate::i18n::tr("Reading file…")),
            Selection::File(name) => {
                let picker = self.clone();
                let field = input.clone();
                section.child(
                    h_flex()
                        .gap_2()
                        .child(div().flex_1().truncate().child(name.clone()))
                        .child(
                            Button::new("clear-dkek")
                                .label(crate::i18n::tr("Clear"))
                                .on_click(move |_, w, cx| {
                                    *picker.0.borrow_mut() = Selection::Paste;
                                    field.update(cx, |f, cx| f.set_value("", w, cx));
                                    w.refresh();
                                }),
                        ),
                )
            }
            state => {
                if let Selection::Failed(message) = state
                    && input.read(cx).text().len() == 0
                    && errors.message(1).is_none()
                {
                    section = section.child(
                        div()
                            .text_sm()
                            .text_color(rgb(0xef4444))
                            .child(message.clone()),
                    );
                }
                section.child(errors.field(1, label, input, true))
            }
        }
    }

    fn choose(&self, input: &Entity<InputState>, window: &mut Window, cx: &mut App) {
        if self.reading() {
            return;
        }
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(crate::i18n::tr("Choose .pbe file").into()),
        });
        let previous = self.0.replace(Selection::Reading);
        let picker = self.clone();
        let handle = window.window_handle();
        let input = input.downgrade();
        window.refresh();
        cx.spawn(async move |cx| {
            let result = match receiver.await {
                Ok(Ok(Some(paths))) => match paths.into_iter().next() {
                    Some(path) => Some(
                        cx.background_executor()
                            .spawn(async move {
                                let name = path
                                    .file_name()
                                    .unwrap_or_default()
                                    .to_string_lossy()
                                    .into_owned();
                                hsm::dkek::EncryptedShare::read(&path)
                                    .map(|file| (name, file.encrypted_hex()))
                                    .map_err(|e| e.to_string())
                            })
                            .await,
                    ),
                    None => None,
                },
                Ok(Ok(None)) => None,
                _ => Some(Err("Could not open the file picker.".into())),
            };
            let _ = cx.update_window(handle, |_, window, cx| {
                let _ = input.update(cx, |field, cx| {
                    *picker.0.borrow_mut() = match result {
                        Some(Ok((name, hex))) => {
                            field.set_value(hex, window, cx);
                            Selection::File(name)
                        }
                        Some(Err(message)) => {
                            field.set_value("", window, cx);
                            Selection::Failed(crate::i18n::text(message))
                        }
                        None => previous,
                    };
                    window.refresh();
                });
            });
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[core::prelude::v1::test]
    fn dialog_separates_file_password_from_pin_and_raw_status() {
        assert_eq!(Action::DkekFile.fields().len(), 3);
        assert!(Action::DkekFile.fields().iter().all(|(_, masked)| *masked));
        let errors = FormErrors::default();
        let mut args = [String::new(), String::new(), String::new()];
        validate(Action::Dkek, &args, &errors);
        assert!(errors.is_empty());
        args[1] = "a5".repeat(32);
        validate(Action::Dkek, &args, &errors);
        assert!(errors.message(0).is_some());
        assert!(errors.message(1).is_none());
        errors.clear();
        args[0] = "test01".into();
        args[1] = hex::encode([b"Salted__".as_slice(), &[0; 56]].concat());
        validate(Action::Dkek, &args, &errors);
        assert!(errors.message(1).is_some());
        errors.clear();
        validate(Action::DkekFile, &args, &errors);
        assert!(errors.message(2).is_some());
        assert!(
            execute(Action::DkekFile, &args, 0, Some("A"))
                .unwrap_err()
                .contains("password")
        );
        args[2] = "example".into();
        errors.clear();
        validate(Action::DkekFile, &args, &errors);
        assert!(errors.is_empty());
    }
}
