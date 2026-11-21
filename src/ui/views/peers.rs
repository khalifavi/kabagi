//! Peers screen: real mDNS discovery results and a read-only peer inspector.

use gpui_kit::component::button::*;
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use gpui_kit::{InteractiveElement, StatefulInteractiveElement};

use crate::engine::{EngineCommand, PeerSnapshot};
use crate::ui::shell::RootView;

impl RootView {
    pub(crate) fn render_peers(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let window_width: f32 = window.bounds().size.width.into();
        let wide = window_width >= 1000.0;
        let muted = cx.theme().muted_foreground;
        let primary = cx.theme().primary;
        let border = cx.theme().border;
        let peers = &self.snapshot.peers;
        let online = peers.iter().filter(|peer| peer.online).count();
        let sharing = peers.iter().filter(|peer| peer.share.is_some()).count();
        let selected = peers
            .iter()
            .find(|peer| Some(&peer.id) == self.selected_peer.as_ref());
        let discovery = &self.snapshot.discovery;

        let header = h_flex()
            .justify_between()
            .items_start()
            .child(
                v_flex()
                    .gap_1()
                    .child(div().text_xl().child("Peers on your network"))
                    .child(div().text_sm().text_color(muted).child(format!(
                        "{} online · {} sharing · discovery {}",
                        online,
                        sharing,
                        if discovery.discovering { "on" } else { "off" }
                    ))),
            )
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .child(
                        Button::new("peer-refresh")
                            .ghost()
                            .small()
                            .label("Rescan")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.engine.dispatch(EngineCommand::RefreshDiscovery);
                                cx.notify();
                            })),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(muted)
                            .child(format!("last scan {}", last_scan(discovery.last_scan))),
                    ),
            );

        let stats = h_flex()
            .w_full()
            .gap_3()
            .child(self.peer_stat("PEERS ONLINE", online.to_string(), primary, cx))
            .child(self.peer_stat("SHARING", sharing.to_string(), primary, cx))
            .child(self.peer_stat("NETWORK", discovery.interface.clone(), primary, cx))
            .child(self.peer_stat("SERVICE", "_kabagi._tcp".to_string(), primary, cx));

        let list = v_flex()
            .id("peer-list")
            .flex_1()
            .min_w_0()
            .min_h_0()
            .gap_1()
            .justify_start()
            .overflow_y_scroll()
            .child(self.peer_table_header(cx))
            .when(peers.is_empty(), |this| this.child(self.empty_peers(cx)))
            .children(peers.iter().map(|peer| self.peer_row(peer, cx)));

        let detail = self.render_peer_detail(selected, wide, cx);
        let body = if wide {
            h_flex()
                .flex_1()
                .min_h_0()
                .items_stretch()
                .gap_3()
                .child(list)
                .child(detail)
                .into_any_element()
        } else {
            v_flex()
                .flex_1()
                .min_h_0()
                .gap_3()
                .child(list)
                .child(detail)
                .into_any_element()
        };

        v_flex()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .p_4()
            .gap_3()
            .child(header)
            .when_some(discovery.error.clone(), |this, error| {
                this.child(
                    div()
                        .px_3()
                        .py_2()
                        .rounded(cx.theme().radius)
                        .border_1()
                        .border_color(cx.theme().warning)
                        .text_xs()
                        .text_color(cx.theme().warning)
                        .child(format!("Discovery error: {error}")),
                )
            })
            .child(stats)
            .child(div().w_full().h(px(1.)).bg(border))
            .child(body)
            .into_any_element()
    }

    fn peer_stat(
        &self,
        label: &'static str,
        value: String,
        accent: Hsla,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        v_flex()
            .flex_1()
            .min_w_0()
            .gap_1()
            .p_3()
            .rounded(cx.theme().radius)
            .border_1()
            .border_color(cx.theme().border)
            .child(div().text_xs().text_color(muted).child(label))
            .child(div().text_lg().text_color(accent).child(value))
            .into_any_element()
    }

    fn peer_table_header(&self, cx: &mut Context<Self>) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        h_flex()
            .w_full()
            .gap_3()
            .px_3()
            .py_1()
            .text_xs()
            .text_color(muted)
            .child(div().w(px(16.)))
            .child(div().flex_1().child("PEER"))
            .child(div().w(px(130.)).child("ADDRESS"))
            .child(div().w(px(140.)).child("SHARING"))
            .child(div().w(px(56.)).child("VERSION"))
            .child(div().w(px(20.)))
            .into_any_element()
    }

    fn peer_row(&self, peer: &PeerSnapshot, cx: &mut Context<Self>) -> AnyElement {
        let selected = self.selected_peer.as_deref() == Some(peer.id.as_str());
        let muted = cx.theme().muted_foreground;
        let primary = cx.theme().primary;
        let success = cx.theme().success;
        let border = if selected { primary } else { cx.theme().border };
        let hover_background = cx.theme().background;
        let background = if selected {
            hover_background
        } else {
            cx.theme().sidebar
        };
        let id = peer.id.clone();

        h_flex()
            .id(ElementId::Name(format!("peer-{}", peer.id).into()))
            .w_full()
            .gap_3()
            .px_3()
            .py_2()
            .items_center()
            .rounded(cx.theme().radius)
            .border_1()
            .border_color(border)
            .bg(background)
            .cursor_pointer()
            .hover(move |style| style.bg(hover_background))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.selected_peer = Some(id.clone());
                cx.notify();
            }))
            .child(
                div()
                    .w(px(16.))
                    .child(div().size(px(7.)).rounded(px(4.)).bg(if peer.online {
                        success
                    } else {
                        muted
                    })),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_0()
                    .child(div().child(peer.name.clone()))
                    .child(div().text_xs().text_color(muted).child(if peer.online {
                        "online"
                    } else {
                        "offline"
                    })),
            )
            .child(
                div()
                    .w(px(130.))
                    .text_xs()
                    .text_color(muted)
                    .child(format!("{}:{}", peer.address, peer.port)),
            )
            .child(
                div()
                    .w(px(140.))
                    .text_xs()
                    .text_color(if peer.share.is_some() { primary } else { muted })
                    .child(peer.share.clone().unwrap_or_else(|| "—".to_string())),
            )
            .child(
                div()
                    .w(px(56.))
                    .text_xs()
                    .text_color(muted)
                    .child(peer.version.clone().unwrap_or_else(|| "—".to_string())),
            )
            .child(div().w(px(20.)).text_xs().text_color(muted).child("›"))
            .into_any_element()
    }

    fn render_peer_detail(
        &self,
        peer: Option<&PeerSnapshot>,
        wide: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        let border = cx.theme().border;
        let success = cx.theme().success;

        let Some(peer) = peer else {
            return v_flex()
                .when(wide, |this| this.w(px(340.)))
                .flex_shrink_0()
                .h_full()
                .p_4()
                .border_l_1()
                .border_color(border)
                .child(
                    div()
                        .text_xs()
                        .text_color(muted)
                        .child("Select a peer to inspect its advertised share."),
                )
                .into_any_element();
        };

        v_flex()
            .when(wide, |this| this.w(px(340.)))
            .when(!wide, |this| this.w_full().h(px(260.)))
            .flex_shrink_0()
            .min_h_0()
            .gap_3()
            .p_4()
            .when(wide, |this| this.border_l_1().border_color(border))
            .when(!wide, |this| this.border_t_1().border_color(border))
            .child(
                h_flex()
                    .justify_between()
                    .items_center()
                    .child(div().font_bold().child(peer.name.clone()))
                    .child(
                        h_flex()
                            .gap_1()
                            .items_center()
                            .child(div().size(px(6.)).rounded(px(3.)).bg(if peer.online {
                                success
                            } else {
                                muted
                            }))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(if peer.online { success } else { muted })
                                    .child(if peer.online { "online" } else { "offline" }),
                            ),
                    ),
            )
            .child(detail_row(
                "ADDRESS",
                format!("{}:{}", peer.address, peer.port),
                muted,
            ))
            .child(detail_row(
                "SHARING",
                peer.share
                    .clone()
                    .unwrap_or_else(|| "Nothing advertised".to_string()),
                muted,
            ))
            .child(detail_row(
                "VERSION",
                peer.version.clone().unwrap_or_else(|| "—".to_string()),
                muted,
            ))
            .child(detail_row("SERVICE", peer.id.clone(), muted))
            .child(
                div()
                    .mt_2()
                    .p_3()
                    .rounded(cx.theme().radius)
                    .border_1()
                    .border_color(border)
                    .text_xs()
                    .text_color(muted)
                    .child(if peer.share.is_some() {
                        "Discovery only for now. Downloading and browsing this share will \
                         arrive with the transfer layer."
                    } else {
                        "This peer is online but is not advertising a share yet."
                    }),
            )
            .into_any_element()
    }

    fn empty_peers(&self, cx: &mut Context<Self>) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        v_flex()
            .w_full()
            .min_h(px(140.))
            .items_center()
            .justify_start()
            .gap_2()
            .p_8()
            .rounded(cx.theme().radius)
            .border_1()
            .border_color(cx.theme().border)
            .child(div().text_sm().child("No peers yet"))
            .child(
                div()
                    .text_xs()
                    .text_color(muted)
                    .child("Peers appear automatically when they open Kabagi on this network."),
            )
            .child(
                Button::new("peer-empty-rescan")
                    .ghost()
                    .small()
                    .label("Rescan")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.engine.dispatch(EngineCommand::RefreshDiscovery);
                        cx.notify();
                    })),
            )
            .into_any_element()
    }
}

fn detail_row(label: &'static str, value: String, muted: Hsla) -> AnyElement {
    v_flex()
        .gap_0()
        .child(div().text_xs().text_color(muted).child(label))
        .child(div().text_sm().child(value))
        .into_any_element()
}

fn last_scan(last_scan: Option<std::time::Instant>) -> String {
    match last_scan {
        None => "—".to_string(),
        Some(instant) => {
            let seconds = instant.elapsed().as_secs();
            if seconds < 2 {
                "just now".to_string()
            } else if seconds < 60 {
                format!("{seconds}s ago")
            } else {
                format!("{}m ago", seconds / 60)
            }
        }
    }
}
