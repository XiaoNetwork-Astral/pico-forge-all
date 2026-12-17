//! Copy secrets to the clipboard and clear them again after a short delay.

use gpui::*;
use std::time::Duration;

/// How long a copied secret stays on the clipboard.
pub const CLEAR_AFTER: Duration = Duration::from_secs(30);

/// Copies `secret`, then clears the clipboard once `CLEAR_AFTER` has passed, but
/// only if it still holds exactly this value. `on_timeout` runs on the UI thread
/// afterwards so the view can drop its notice. The task is detached, so the clear
/// still happens if the view is closed first.
pub fn copy_secret<T: 'static>(secret: String, cx: &mut Context<T>, on_timeout: fn(&mut T)) {
    cx.write_to_clipboard(ClipboardItem::new_string(secret.clone()));
    cx.spawn(async move |this, cx| {
        cx.background_executor().timer(CLEAR_AFTER).await;
        let _ = cx.update(|cx| clear_if_unchanged(cx, &secret));
        let _ = this.update(cx, |this, cx| {
            on_timeout(this);
            cx.notify();
        });
    })
    .detach();
}

fn clear_if_unchanged(cx: &mut App, secret: &str) {
    let current = cx.read_from_clipboard().and_then(|item| item.text());
    if current.as_deref() == Some(secret) {
        cx.write_to_clipboard(ClipboardItem::new_string(String::new()));
    }
}

/// Notice shown under a copied secret while it is still scheduled for clearing.
pub fn notice() -> String {
    crate::i18n::format(
        "Copied; clipboard clears in {0} seconds",
        &[CLEAR_AFTER.as_secs().to_string()],
    )
}
