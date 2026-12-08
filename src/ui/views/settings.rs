//! Settings: network discovery, ports and saved limits.

use gpui_kit::component::*;
use gpui_kit::*;
use gpui_kit::{InteractiveElement, StatefulInteractiveElement};

use crate::engine::{AppSettings, EngineCommand, EngineMode};
use crate::ui::shell::RootView;

impl RootView {
    pub(crate) fn render_settings(&self, cx: &mut Context<Self>) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        let settings = &self.snapshot.settings;

        let header = v_flex()
            .gap_1()
            .child(div().text_xl().child("Settings"))
            .child(
                div()
                    .text_sm()
                    .text_color(muted)
                    .child("Changes save automatically to the platform config directory."),
            );

        let network = self.settings_card(
            "NETWORK",
            vec![
                setting_row(
                    "Discover peers on the LAN",
                    "Publish and browse _kabagi._tcp.local. over mDNS",
                    self.toggle(
                        "settings-discovery",
                        settings.discovery_enabled,
                        |settings, enabled| settings.discovery_enabled = enabled,
                        cx,
                    ),
                    cx,
                ),
                setting_row(
                    "Listen port",
                    "Used for the advertised mDNS service",
                    self.port_stepper(settings.listen_port, cx),
                    cx,
                ),
                setting_row(
                    "Instance name",
                    "Advertised as the mDNS instance label",
                    div().text_sm().child(settings.instance_name.clone()),
                    cx,
                ),
                setting_row(
                    "Interface",
                    "Current local address used for discovery",
                    div()
                        .text_sm()
                        .child(self.snapshot.discovery.interface.clone()),
                    cx,
                ),
            ],
            cx,
        );

        let transfers = self.settings_card(
            "TRANSFERS",
            vec![
                setting_row(
                    "Max download",
                    "Not enforced until the transfer core lands",
                    div().text_sm().child("Unlimited"),
                    cx,
                ),
                setting_row(
                    "Max upload",
                    "Not enforced until the transfer core lands",
                    div().text_sm().child("Unlimited"),
                    cx,
                ),
                setting_row(
                    "Verify after download",
                    "Pieces will be checked when downloads are implemented",
                    div().text_sm().child(if settings.verify_after_download {
                        "On"
                    } else {
                        "Off"
                    }),
                    cx,
                ),
            ],
            cx,
        );

        let about = self.settings_card(
            "ABOUT",
            vec![
                setting_row(
                    "Kabagi",
                    "LAN file sharing via torrent",
                    div().text_sm().child(env!("CARGO_PKG_VERSION").to_string()),
                    cx,
                ),
                setting_row("UI", "GPUI + gpui-kit", div().text_sm().child("0.10"), cx),
                setting_row(
                    "Peer ID",
                    "This instance's ephemeral identity",
                    div()
                        .text_sm()
                        .child(self.snapshot.discovery.peer_id.clone()),
                    cx,
                ),
                setting_row(
                    "Mode",
                    "Live data or deterministic preview",
                    div().text_sm().child(match self.snapshot.mode {
                        EngineMode::Fixture => "Fixture",
                        EngineMode::Live => "Live",
                    }),
                    cx,
                ),
            ],
            cx,
        );

        v_flex()
            .id("settings-scroll")
            .flex_1()
            .min_w_0()
            .min_h_0()
            .p_4()
            .gap_2()
            .overflow_y_scroll()
            .child(header)
            .child(network)
            .child(transfers)
            .child(about)
            .into_any_element()
    }

    fn settings_card(
        &self,
        title: &'static str,
        rows: Vec<AnyElement>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        v_flex()
            .w_full()
            .gap_1()
            .p_3()
            .rounded(cx.theme().radius)
            .border_1()
            .border_color(cx.theme().border)
            .child(div().text_xs().text_color(muted).child(title))
            .children(rows)
            .into_any_element()
    }

    fn toggle(
        &self,
        id: &'static str,
        enabled: bool,
        set: fn(&mut AppSettings, bool),
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let label = if enabled { "On" } else { "Off" };
        let background = if enabled {
            cx.theme().primary
        } else {
            cx.theme().background
        };
        let foreground = if enabled {
            cx.theme().primary_foreground
        } else {
            cx.theme().muted_foreground
        };
        let border = if enabled {
            cx.theme().primary
        } else {
            cx.theme().border
        };

        h_flex()
            .id(ElementId::Name(id.into()))
            .px_3()
            .py_1()
            .rounded(cx.theme().radius)
            .bg(background)
            .text_color(foreground)
            .border_1()
            .border_color(border)
            .text_sm()
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, _, cx| {
                let mut settings = this.snapshot.settings.clone();
                set(&mut settings, !enabled);
                this.apply_settings(settings, cx);
            }))
            .child(label)
            .into_any_element()
    }

    fn port_stepper(&self, port: u16, cx: &mut Context<Self>) -> AnyElement {
        h_flex()
            .gap_2()
            .items_center()
            .child(self.port_button("settings-port-down", "−", port, -1, cx))
            .child(
                div()
                    .w(px(56.))
                    .text_center()
                    .text_sm()
                    .child(port.to_string()),
            )
            .child(self.port_button("settings-port-up", "+", port, 1, cx))
            .into_any_element()
    }

    fn port_button(
        &self,
        id: &'static str,
        label: &'static str,
        port: u16,
        delta: i32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        h_flex()
            .id(ElementId::Name(id.into()))
            .size(px(26.))
            .items_center()
            .justify_center()
            .rounded(cx.theme().radius)
            .border_1()
            .border_color(cx.theme().border)
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, _, cx| {
                let mut settings = this.snapshot.settings.clone();
                let next = (port as i32 + delta).clamp(1024, 65_535);
                settings.listen_port = next as u16;
                this.apply_settings(settings, cx);
            }))
            .child(label)
            .into_any_element()
    }

    fn apply_settings(&self, settings: AppSettings, cx: &mut Context<Self>) {
        self.engine
            .dispatch(EngineCommand::UpdateSettings(settings.normalized()));
        cx.notify();
    }
}

fn setting_row<C: IntoElement>(
    label: &'static str,
    description: &'static str,
    control: C,
    cx: &mut Context<RootView>,
) -> AnyElement {
    let muted = cx.theme().muted_foreground;
    h_flex()
        .justify_between()
        .items_center()
        .gap_4()
        .py(px(6.))
        .child(
            v_flex()
                .gap_0()
                .min_w_0()
                .flex_1()
                .child(div().text_sm().child(label))
                .child(div().text_xs().text_color(muted).child(description)),
        )
        .child(control)
        .into_any_element()
}
