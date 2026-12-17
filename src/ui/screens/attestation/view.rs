//! Attestation screen rendering.

use crate::ui::components::administrator;
use crate::ui::components::button::PFButton;
use crate::ui::components::card::Card;
use crate::ui::components::page_view::PageView;
use crate::ui::models::device::LinkState;
use crate::ui::screens::attestation::view_model::{
    AttestationViewModel, StatusView, can_import, status_view,
};
use gpui::*;
use gpui_component::button::{Button, ButtonCustomVariant, ButtonVariants};
use gpui_component::{ActiveTheme, Disableable, Icon, StyledExt, Theme, h_flex, v_flex};

fn empty_state(heading: &str, body: String, theme: &Theme) -> AnyElement {
    v_flex()
        .items_center()
        .justify_center()
        .h_64()
        .gap_2()
        .border_1()
        .border_color(theme.border)
        .rounded_xl()
        .child(div().font_semibold().child(heading.to_string()))
        .child(
            div()
                .text_sm()
                .max_w(px(380.))
                .text_color(theme.muted_foreground)
                .child(body),
        )
        .into_any_element()
}

impl AttestationViewModel {
    fn action_row(
        &self,
        title: &'static str,
        subtitle: &'static str,
        btn: impl IntoElement,
        theme: &Theme,
    ) -> impl IntoElement {
        h_flex()
            .items_center()
            .justify_between()
            .p_4()
            .border_1()
            .border_color(theme.border)
            .rounded_lg()
            .child(
                v_flex()
                    .gap_0p5()
                    .child(div().font_medium().child(title))
                    .child(
                        div()
                            .text_sm()
                            .text_color(theme.muted_foreground)
                            .child(subtitle),
                    ),
            )
            .child(btn)
    }
}

impl Render for AttestationViewModel {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        const TITLE: &str = "Attestation";
        const SUBTITLE: &str = "Organisation (enterprise) attestation key and chain.";

        if let Some((heading, body)) = self.gate(cx).message() {
            let theme = cx.theme();
            return PageView::build(TITLE, SUBTITLE, empty_state(heading, body, theme), theme)
                .into_any_element();
        }

        let admin_required = self.device.read(cx).link(administrator::required(cx))
            == Some(LinkState::RescueNeedsAdmin);
        let state = status_view(admin_required, self.status.as_ref(), self.error.as_deref());
        let installed = matches!(state, StatusView::Loaded(s) if s.installed);
        let theme = cx.theme();

        let refresh_btn = Button::new("att-refresh")
            .icon(Icon::default().path("icons/refresh-cw.svg"))
            .custom(
                ButtonCustomVariant::new(cx)
                    .color(rgb(0x1b1b1d).into())
                    .hover(rgb(0x232325).into())
                    .active(rgb(0x3f3f46).into())
                    .border(theme.border),
            )
            .disabled(self.loading)
            .on_click(cx.listener(|this, _, _, cx| this.refresh(cx)));
        let import_btn = PFButton::new(if installed {
            crate::i18n::tr("Replace")
        } else {
            crate::i18n::tr("Import")
        })
        .id("att-import")
        .with_colors(rgb(0x222225), rgb(0x2a2a2d), rgb(0x333336))
        .disabled(!can_import(self.loading, &state))
        .on_click(cx.listener(|this, _, window, cx| this.open_import(window, cx)));
        let clear_btn = Button::new("att-clear")
            .label(crate::i18n::tr("Remove"))
            .danger()
            .disabled(self.loading || !installed)
            .on_click(cx.listener(|this, _, window, cx| this.open_clear(window, cx)));

        let status_card = {
            let body = match state {
                StatusView::AdminRequired => v_flex()
                    .gap_3()
                    .child(div().text_sm().text_color(theme.muted_foreground).child(
                        crate::i18n::tr("FIDO features require running as administrator"),
                    ))
                    .child(administrator::restart_button(
                        "administrator-restart-attestation",
                        cx,
                    ))
                    .into_any_element(),
                StatusView::Failed(error) => v_flex()
                    .gap_1()
                    .child(
                        div()
                            .text_sm()
                            .font_semibold()
                            .child(crate::i18n::tr("Could not read attestation status")),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(theme.muted_foreground)
                            .child(error.to_string()),
                    )
                    .into_any_element(),
                StatusView::Loaded(s) => {
                    let mut col = crate::ui::components::information::grid()
                        .child(crate::ui::components::information::field(
                            crate::i18n::tr("Organisation keychain"),
                            if s.installed {
                                crate::i18n::tr("Installed")
                            } else {
                                crate::i18n::tr("Not installed")
                            },
                            theme,
                        ))
                        .child(crate::ui::components::information::field(
                            crate::i18n::tr("Certificate source"),
                            if s.installed {
                                crate::i18n::tr("Organisation")
                            } else {
                                crate::i18n::tr("Self-signed")
                            },
                            theme,
                        ));
                    if let Some(h) = &s.chain_hash {
                        col = col.child(
                            v_flex()
                                .gap_0p5()
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.muted_foreground)
                                        .child(crate::i18n::tr("Chain hash")),
                                )
                                .child(div().font_family("monospace").text_xs().child(h.clone())),
                        );
                    }
                    col.into_any_element()
                }
                StatusView::Reading => div()
                    .text_sm()
                    .text_color(theme.muted_foreground)
                    .child(crate::i18n::tr("Reading attestation state…"))
                    .into_any_element(),
            };
            Card::new()
                .title(crate::i18n::tr("Attestation status"))
                .description(crate::i18n::tr("Org attestation keychain status"))
                .icon(Icon::default().path("icons/building-2.svg"))
                .header_right(refresh_btn)
                .child(body)
        };

        let actions_card = Card::new()
            .title(crate::i18n::tr("Manage"))
            .description(crate::i18n::tr("Provision or remove the org attestation"))
            .icon(Icon::default().path("icons/shield-check.svg"))
            .child(
                v_flex()
                    .gap_2()
                    .child(self.action_row(
                        crate::i18n::tr("Import key + chain"),
                        crate::i18n::tr(
                            "P-256 key (PEM/DER) and certificate chain; confirm on the device",
                        ),
                        import_btn,
                        theme,
                    ))
                    .child(self.action_row(
                        crate::i18n::tr("Remove attestation"),
                        crate::i18n::tr("Revert to the self-signed device certificate"),
                        clear_btn,
                        theme,
                    )),
            );

        let content = v_flex().gap_6().child(status_card).child(actions_card);
        PageView::build(TITLE, SUBTITLE, content, theme).into_any_element()
    }
}
