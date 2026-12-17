//! Application sidebar with navigation items and collapse support.

use crate::ui::app::Destination;
use crate::ui::components::administrator;
use crate::ui::components::button::PFIconButton;
use crate::ui::models::device::{DeviceRepo, LinkState};
use gpui::prelude::FluentBuilder;
use gpui::*;
use gpui_component::{
    ActiveTheme, Icon, IconName, Side,
    button::{Button, ButtonVariants},
    h_flex,
    sidebar::*,
    v_flex,
};

/// Badge text and background for the sidebar device status. `link` is `None` when no
/// device snapshot is loaded; `has_error` then selects "Error" over "Offline".
fn status_badge(link: Option<LinkState>, has_error: bool) -> (String, Rgba) {
    match link {
        Some(LinkState::Fido) => (crate::i18n::tr("Online - FIDO").to_string(), rgb(0xf59e0b)),
        Some(LinkState::Rescue) => (crate::i18n::tr("Online").to_string(), rgb(0x16a34a)),
        Some(LinkState::RescueNeedsAdmin) => {
            (crate::i18n::tr("Partial").to_string(), rgb(0xf59e0b))
        }
        None if has_error => (crate::i18n::tr("Error").to_string(), rgb(0xd97706)),
        None => (crate::i18n::tr("Offline").to_string(), rgb(0xef4444)),
    }
}

/// Colour of the collapsed sidebar status dot.
fn status_dot(link: Option<LinkState>, has_error: bool) -> Rgba {
    match link {
        Some(LinkState::Rescue) => rgb(0x22c55e),
        Some(_) => rgb(0xf59e0b),
        None if has_error => rgb(0xf59e0b),
        None => rgb(0xef4444),
    }
}

/// Events emitted by [`AppSidebar`] to its subscribers.
pub enum SidebarEvent {
    /// Navigate to the given destination screen.
    Navigate(Destination),
    /// Re-poll device hardware.
    RefreshDevice,
}

impl EventEmitter<SidebarEvent> for AppSidebar {}

/// Self-contained navigation sidebar. Owns its own collapse state, width animation,
/// and toggle hover state. The toggle button is rendered separately in
/// [`ApplicationRoot`](crate::ui::app::ApplicationRoot) as the last child of `main-area`
/// so it paints on top of the content area.
pub struct AppSidebar {
    pub(crate) collapsed: bool,
    pub(crate) toggle_hovered: bool,
    current_width: Pixels,
    active_destination: Destination,
    device: Entity<DeviceRepo>,
}

impl AppSidebar {
    pub fn new(active_destination: Destination, device: Entity<DeviceRepo>) -> Self {
        Self {
            collapsed: false,
            toggle_hovered: false,
            current_width: px(255.),
            active_destination,
            device,
        }
    }

    /// The current animated sidebar width in pixels.
    pub fn current_width(&self) -> Pixels {
        self.current_width
    }

    /// Whether the sidebar is currently collapsed.
    pub fn collapsed(&self) -> bool {
        self.collapsed
    }

    /// Whether the sidebar toggle button is being hovered.
    pub fn toggle_hovered(&self) -> bool {
        self.toggle_hovered
    }

    /// Update which nav item is highlighted.
    pub fn set_active_destination(&mut self, dest: Destination) {
        self.active_destination = dest;
    }

    fn menu_item(
        &self,
        cx: &mut Context<Self>,
        label: &'static str,
        icon_path: &'static str,
        dest: Destination,
    ) -> SidebarMenuItem {
        SidebarMenuItem::new(label)
            .icon(Icon::default().path(icon_path))
            .active(self.active_destination == dest)
            .on_click(cx.listener(move |_, _, _, cx| {
                cx.emit(SidebarEvent::Navigate(dest));
            }))
    }

    fn menu_item_icon_name(
        &self,
        cx: &mut Context<Self>,
        label: &'static str,
        icon: IconName,
        dest: Destination,
    ) -> SidebarMenuItem {
        SidebarMenuItem::new(label)
            .icon(icon)
            .active(self.active_destination == dest)
            .on_click(cx.listener(move |_, _, _, cx| {
                cx.emit(SidebarEvent::Navigate(dest));
            }))
    }
}

impl Render for AppSidebar {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let is_window_wide = window.bounds().size.width > px(800.0);
        let is_collapsed = self.collapsed || !is_window_wide;

        let target_width = if is_collapsed { px(48.) } else { px(255.) };

        if (self.current_width - target_width).abs() > px(0.1) {
            self.current_width = self.current_width + (target_width - self.current_width) * 0.2;
            window.request_animation_frame();
        } else {
            self.current_width = target_width;
        }

        let state = self.device.read(cx);
        let error_owned = state.error.clone();
        let link = state.link(administrator::required(cx));

        let sidebar_bg = cx.theme().sidebar;
        let sidebar_fg = cx.theme().sidebar_foreground;
        let border_color = cx.theme().sidebar_border;
        let muted_foreground = cx.theme().muted_foreground;

        let sidebar_width = self.current_width;
        let collapsed = is_collapsed;

        // ── Header ────────────────────────────────────────────────────
        let header = {
            let padding_anim_t = ((sidebar_width - px(48.)) / (px(255.) - px(48.))).clamp(0.0, 1.0);
            let padding_left = px(8.) + (px(16.) - px(8.)) * padding_anim_t;

            let width_icon_start = px(120.);
            let t_icon = ((sidebar_width - px(48.)) / (width_icon_start - px(48.))).clamp(0.0, 1.0);
            let icon_size = px(32.) + (px(48.) - px(32.)) * t_icon;

            let width_text_start = px(200.);
            let text_opacity: f32 = if sidebar_width > width_text_start {
                ((sidebar_width - width_text_start) / (px(255.) - width_text_start)).clamp(0.0, 1.0)
            } else {
                0.0
            };

            h_flex()
                .w_full()
                .items_center()
                .bg(sidebar_bg)
                .pt_4()
                .justify_start()
                .pl(padding_left)
                .child(
                    img("appIcons/in.suyogtandel.picoforge.svg")
                        .w(icon_size)
                        .h(icon_size)
                        .flex_shrink_0(),
                )
                .children(if sidebar_width > px(60.) {
                    Some(
                        div()
                            .ml_2()
                            .opacity(text_opacity)
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(crate::i18n::tr("PicoForge"))
                            .child(
                                img("appIcons/all-patch.svg")
                                    .w(px(42.))
                                    .h(px(28.))
                                    .flex_shrink_0(),
                            )
                            .font_weight(gpui::FontWeight::EXTRA_BOLD)
                            .text_color(sidebar_fg),
                    )
                } else {
                    None
                })
        };

        // ── Navigation items (gpui-component Sidebar) ────────────────
        let nav_sidebar =
            Sidebar::new(Side::Left)
                .collapsed(sidebar_width < px(120.))
                .collapsible(false)
                .w_full()
                .bg(sidebar_bg)
                .border_color(gpui::transparent_white())
                // Grouped so the panel reads as sections, not one long list: the
                // device overview, the credential applets, RS-Key's protection
                // features, then device-wide system actions (Offboard sits just
                // above About as a bottom-of-list decommission action).
                .child(SidebarGroup::new(crate::i18n::tr("Device")).child(
                    SidebarMenu::new().child(self.menu_item(
                        cx,
                        crate::i18n::tr("Home"),
                        "icons/house.svg",
                        Destination::Home,
                    )),
                ))
                .child(
                    SidebarGroup::new(crate::i18n::tr("Credentials")).child(
                        SidebarMenu::new()
                            .child(self.menu_item(
                                cx,
                                crate::i18n::tr("Passkeys"),
                                "icons/key-round.svg",
                                Destination::Passkeys,
                            ))
                            .child(self.menu_item(
                                cx,
                                crate::i18n::tr("Accounts"),
                                "icons/users-round.svg",
                                Destination::Accounts,
                            ))
                            .child(self.menu_item(
                                cx,
                                crate::i18n::tr("Slots"),
                                "icons/touch-app.svg",
                                Destination::Slots,
                            ))
                            .child(self.menu_item(cx, "PIV", "icons/shield.svg", Destination::Piv))
                            .child(self.menu_item(
                                cx,
                                crate::i18n::tr("OpenPGP"),
                                "icons/scroll-text.svg",
                                Destination::OpenPgp,
                            ))
                            .child(self.menu_item(cx, "HSM", "icons/key.svg", Destination::Hsm)),
                    ),
                )
                .child(
                    SidebarGroup::new(crate::i18n::tr("Protection")).child(
                        SidebarMenu::new()
                            .child(self.menu_item(
                                cx,
                                crate::i18n::tr("Audit"),
                                "icons/book-open.svg",
                                Destination::Audit,
                            ))
                            .child(self.menu_item(
                                cx,
                                crate::i18n::tr("Backup"),
                                "icons/save.svg",
                                Destination::Backup,
                            ))
                            .child(self.menu_item(
                                cx,
                                crate::i18n::tr("Lock"),
                                "icons/lock.svg",
                                Destination::Lock,
                            ))
                            .child(self.menu_item(
                                cx,
                                crate::i18n::tr("Attestation"),
                                "icons/building-2.svg",
                                Destination::Attestation,
                            )),
                    ),
                )
                .child(
                    SidebarGroup::new(crate::i18n::tr("System")).child(
                        SidebarMenu::new()
                            .child(self.menu_item(
                                cx,
                                crate::i18n::tr("Compose"),
                                "icons/settings.svg",
                                Destination::Configuration,
                            ))
                            .child(self.menu_item(
                                cx,
                                crate::i18n::tr("Security"),
                                "icons/shield-check.svg",
                                Destination::Security,
                            ))
                            .child(self.menu_item(
                                cx,
                                crate::i18n::tr("Firmware"),
                                "icons/microchip.svg",
                                Destination::Offboard,
                            )),
                    ),
                )
                .child(
                    SidebarGroup::new(crate::i18n::tr("Software")).child(
                        SidebarMenu::new()
                            .child(self.menu_item(
                                cx,
                                crate::i18n::tr("Settings"),
                                "icons/settings-2.svg",
                                Destination::Settings,
                            ))
                            .child(self.menu_item_icon_name(
                                cx,
                                crate::i18n::tr("About"),
                                IconName::Info,
                                Destination::About,
                            )),
                    ),
                );

        // ── Footer (device status + refresh) ─────────────────────────
        let footer = v_flex()
            .w_full()
            .bg(rgb(0x111113))
            .mt_1()
            .border_t_1()
            .border_color(border_color)
            .p_2()
            .gap_3()
            .child(if collapsed {
                v_flex()
                    .items_center()
                    .justify_center()
                    .gap_2()
                    .child(
                        Button::new("refresh-btn-collapsed")
                            .ghost()
                            .child(Icon::default().path("icons/refresh-cw.svg"))
                            .on_click(cx.listener(|_, _, _, cx| {
                                cx.emit(SidebarEvent::RefreshDevice);
                            }))
                            .w_full(),
                    )
                    .child(
                        div()
                            .w(px(8.))
                            .h(px(8.))
                            .rounded_full()
                            .bg(status_dot(link, error_owned.is_some())),
                    )
            } else {
                v_flex()
                    .gap_3()
                    .child(
                        h_flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(muted_foreground)
                                    .child(crate::i18n::tr("Device Status")),
                            )
                            .child({
                                let (text, color_bg) = status_badge(link, error_owned.is_some());
                                let color_text = rgb(0xffffff);

                                div()
                                    .id("device-status-badge")
                                    .px(px(6.))
                                    .h(px(20.))
                                    .flex()
                                    .items_center()
                                    .rounded(px(10.))
                                    .bg(color_bg)
                                    .child(
                                        div()
                                            .text_size(px(10.))
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .text_color(color_text)
                                            .child(text),
                                    )
                                    // The admin reason is a tooltip, not a footer line, so
                                    // the footer stays one row and the nav keeps its height.
                                    .when(link == Some(LinkState::RescueNeedsAdmin), |this| {
                                        this.tooltip(|window, cx| {
                                            gpui_component::tooltip::Tooltip::new(crate::i18n::tr(
                                                "FIDO features require running as administrator",
                                            ))
                                            .build(window, cx)
                                        })
                                    })
                            }),
                    )
                    .child(
                        PFIconButton::new(
                            Icon::default().path("icons/refresh-cw.svg"),
                            crate::i18n::tr("Refresh"),
                        )
                        .on_click(cx.listener(|_, _, _, cx| {
                            cx.emit(SidebarEvent::RefreshDevice);
                        })),
                    )
            });

        // ── Sidebar content column (header + nav + footer) ──────────
        let sidebar_column = v_flex()
            .h_full()
            .bg(sidebar_bg)
            .border_r_1()
            .border_color(border_color)
            .w(sidebar_width)
            .child(header)
            .child(
                div()
                    .flex_1()
                    .min_h(px(0.))
                    .overflow_hidden()
                    .child(nav_sidebar),
            )
            .child(footer);

        div()
            .id("sidebar-section")
            .h_full()
            .w(sidebar_width)
            .flex_shrink_0()
            .child(sidebar_column)
    }
}
