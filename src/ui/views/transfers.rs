//! Transfers screen: summary, filter tabs, rows and the piece inspector.

use gpui_kit::component::button::*;
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use gpui_kit::{InteractiveElement, StatefulInteractiveElement};

use crate::engine::{self, EngineCommand, TransferSnapshot, TransferStatus};
use crate::ui::components::status_pill::status_pill;
use crate::ui::shell::{RootView, TransferFilter};

impl RootView {
    pub(crate) fn render_transfers(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let window_width: f32 = window.bounds().size.width.into();
        let wide = window_width >= 1100.0;
        let muted = cx.theme().muted_foreground;
        let primary = cx.theme().primary;
        let totals = self.snapshot.totals;

        let transfers: Vec<TransferSnapshot> = self
            .snapshot
            .transfers
            .iter()
            .filter(|transfer| self.filter.matches(transfer))
            .cloned()
            .collect();

        let active_count = self
            .snapshot
            .transfers
            .iter()
            .filter(|transfer| transfer.status.is_active())
            .count();
        let completed_count = self
            .snapshot
            .transfers
            .iter()
            .filter(|transfer| transfer.status == TransferStatus::Complete)
            .count();
        let all_count = self.snapshot.transfers.len();

        let header = h_flex()
            .items_start()
            .justify_between()
            .child(
                v_flex()
                    .gap_1()
                    .child(div().text_xl().child("Transfers"))
                    .child(div().text_sm().text_color(muted).child(format!(
                        "{} active · {} peers · {} queued",
                        totals.active,
                        totals.peers,
                        self.snapshot.transfers.len().saturating_sub(totals.active)
                    ))),
            )
            .child(
                h_flex()
                    .gap_5()
                    .items_center()
                    .child(metric("↓", totals.rate_down, muted, primary))
                    .child(metric("↑", totals.rate_up, muted, primary))
                    .child(
                        Button::new("pause-all")
                            .ghost()
                            .small()
                            .label(if totals.active > 0 {
                                "Pause all"
                            } else {
                                "Resume all"
                            })
                            .on_click(cx.listener(|this, _, _, cx| {
                                let command = if this.snapshot.totals.active > 0 {
                                    EngineCommand::PauseAll
                                } else {
                                    EngineCommand::ResumeAll
                                };
                                this.engine.dispatch(command);
                                cx.notify();
                            })),
                    ),
            );

        let tabs = h_flex()
            .gap_2()
            .items_center()
            .child(self.filter_tab("Active", TransferFilter::Active, active_count, cx))
            .child(self.filter_tab("Completed", TransferFilter::Completed, completed_count, cx))
            .child(self.filter_tab("All", TransferFilter::All, all_count, cx))
            .child(div().flex_1())
            .child(div().text_xs().text_color(muted).child("Sort: recent"));

        let list = v_flex()
            .id("transfer-list")
            .flex_1()
            .min_w_0()
            .min_h_0()
            .gap_2()
            .justify_start()
            .overflow_y_scroll()
            .when(transfers.is_empty(), |this| {
                this.child(self.empty_transfers(cx))
            })
            .children(transfers.iter().map(|transfer| {
                self.render_transfer_row(transfer, self.selected_transfer == Some(transfer.id), cx)
            }));

        let selected = self.snapshot.selected(self.selected_transfer).cloned();

        let body = if wide {
            let map_width = 340.0;
            h_flex()
                .flex_1()
                .min_h_0()
                .items_stretch()
                .gap_3()
                .child(list)
                .child(self.render_inspector(selected.as_ref(), map_width, true, cx))
                .into_any_element()
        } else {
            let map_width = (window_width - 300.0).max(240.0);
            v_flex()
                .flex_1()
                .min_h_0()
                .gap_3()
                .child(list)
                .child(self.render_inspector(selected.as_ref(), map_width, false, cx))
                .into_any_element()
        };

        v_flex()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .p_4()
            .gap_3()
            .child(header)
            .when_some(self.snapshot.notice.clone(), |this, notice| {
                this.child(
                    div()
                        .px_3()
                        .py_2()
                        .rounded(cx.theme().radius)
                        .border_1()
                        .border_color(cx.theme().warning)
                        .text_xs()
                        .text_color(cx.theme().warning)
                        .child(notice),
                )
            })
            .child(tabs)
            .child(body)
            .into_any_element()
    }

    fn filter_tab(
        &self,
        label: &'static str,
        filter: TransferFilter,
        count: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let active = self.filter == filter;
        let background = if active {
            cx.theme().primary
        } else {
            cx.theme().background
        };
        let foreground = if active {
            cx.theme().primary_foreground
        } else {
            cx.theme().muted_foreground
        };
        let border = if active {
            cx.theme().primary
        } else {
            cx.theme().border
        };

        h_flex()
            .id(ElementId::NamedInteger("filter".into(), filter as u64))
            .gap_2()
            .items_center()
            .px_3()
            .py_1()
            .rounded(cx.theme().radius)
            .bg(background)
            .text_color(foreground)
            .border_1()
            .border_color(border)
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, _, cx| {
                this.filter = filter;
                this.selected_transfer = this
                    .snapshot
                    .transfers
                    .iter()
                    .find(|transfer| filter.matches(transfer))
                    .map(|transfer| transfer.id);
                this.hovered_piece = None;
                cx.notify();
            }))
            .child(label)
            .child(div().text_xs().child(count.to_string()))
            .into_any_element()
    }

    fn empty_transfers(&self, cx: &mut Context<Self>) -> AnyElement {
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
            .child(div().text_sm().child("No transfers in this view"))
            .child(
                div().text_xs().text_color(muted).child(
                    "Start a download from the Peers screen, or create a share in the Library.",
                ),
            )
            .into_any_element()
    }

    fn render_inspector(
        &self,
        transfer: Option<&TransferSnapshot>,
        map_width: f32,
        wide: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(transfer) = transfer else {
            return v_flex()
                .when(wide, |this| this.w(px(380.)))
                .flex_shrink_0()
                .h_full()
                .p_4()
                .border_l_1()
                .border_color(cx.theme().border)
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child("Select a transfer to inspect its pieces."),
                )
                .into_any_element();
        };

        let muted = cx.theme().muted_foreground;
        let border = cx.theme().border;

        v_flex()
            .when(wide, |this| this.w(px(380.)))
            .when(!wide, |this| this.w_full().h(px(360.)))
            .flex_shrink_0()
            .min_h_0()
            .gap_2()
            .p_3()
            .when(wide, |this| this.border_l_1().border_color(border))
            .when(!wide, |this| this.border_t_1().border_color(border))
            .child(
                h_flex()
                    .items_center()
                    .justify_between()
                    .child(
                        v_flex()
                            .gap_0()
                            .child(div().font_bold().child(transfer.name.clone()))
                            .child(div().text_xs().text_color(muted).child(format!(
                                "{} · {} files",
                                engine::format_bytes(transfer.total_bytes),
                                transfer.file_count
                            ))),
                    )
                    .child(status_pill(transfer.status, cx)),
            )
            .child(self.render_piece_map(transfer, map_width, if wide { 150.0 } else { 120.0 }, cx))
            .child(self.render_peer_list(transfer, cx))
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        Button::new("inspect-pause")
                            .ghost()
                            .small()
                            .label(if transfer.status == TransferStatus::Paused {
                                "Resume"
                            } else {
                                "Pause"
                            })
                            .on_click(cx.listener({
                                let id = transfer.id;
                                move |this, _, _, cx| {
                                    let command = if this
                                        .snapshot
                                        .selected(Some(id))
                                        .is_some_and(|t| t.status == TransferStatus::Paused)
                                    {
                                        EngineCommand::Resume(id)
                                    } else {
                                        EngineCommand::Pause(id)
                                    };
                                    this.engine.dispatch(command);
                                    cx.notify();
                                }
                            })),
                    )
                    .child(
                        Button::new("inspect-verify")
                            .ghost()
                            .small()
                            .label("Verify")
                            .on_click(cx.listener({
                                let id = transfer.id;
                                move |this, _, _, cx| {
                                    this.engine.dispatch(EngineCommand::Verify(id));
                                    cx.notify();
                                }
                            })),
                    ),
            )
            .into_any_element()
    }

    fn render_peer_list(&self, transfer: &TransferSnapshot, cx: &mut Context<Self>) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        let primary = cx.theme().primary;

        v_flex()
            .gap_2()
            .child(div().text_xs().text_color(muted).child("PEERS"))
            .children(transfer.peers.iter().map(|peer| {
                h_flex()
                    .justify_between()
                    .items_center()
                    .gap_3()
                    .child(
                        v_flex()
                            .gap_0()
                            .min_w_0()
                            .child(div().text_xs().child(peer.name.clone()))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(muted)
                                    .child(peer.address.clone()),
                            ),
                    )
                    .child(
                        v_flex()
                            .items_end()
                            .gap_1()
                            .child(
                                div()
                                    .text_xs()
                                    .child(format!("{:.0}%", peer.progress * 100.0)),
                            )
                            .child(
                                div()
                                    .w(px(80.))
                                    .h(px(4.))
                                    .rounded(px(2.))
                                    .bg(muted)
                                    .overflow_hidden()
                                    .child(div().h_full().w(relative(peer.progress)).bg(primary)),
                            ),
                    )
                    .into_any_element()
            }))
            .into_any_element()
    }
}

fn metric(label: &'static str, rate: u64, muted: Hsla, accent: Hsla) -> AnyElement {
    h_flex()
        .gap_1()
        .items_center()
        .child(div().text_xs().text_color(muted).child(label))
        .child(
            div()
                .text_sm()
                .text_color(accent)
                .child(engine::format_rate(rate)),
        )
        .into_any_element()
}
