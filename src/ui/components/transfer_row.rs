//! A transfer row: identity, progress, rates and actions.

use gpui_kit::component::button::*;
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use gpui_kit::{InteractiveElement, StatefulInteractiveElement};

use crate::engine::{self, Direction, EngineCommand, TransferSnapshot, TransferStatus};
use crate::ui::components::status_pill::status_pill;
use crate::ui::shell::RootView;

impl RootView {
    pub(crate) fn render_transfer_row(
        &self,
        transfer: &TransferSnapshot,
        selected: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme();
        let border = if selected {
            theme.primary
        } else {
            theme.border
        };
        let background = if selected {
            theme.background
        } else {
            theme.sidebar
        };
        let muted = theme.muted_foreground;
        let radius = theme.radius;
        let id = transfer.id;
        let percent = transfer.percent();
        let direction = match transfer.direction {
            Direction::Download => "⇣",
            Direction::Upload => "⇡",
        };
        let source = if transfer.direction == Direction::Upload {
            format!(
                "seeding · {} peers · {}",
                transfer.peers.len(),
                engine::format_rate(transfer.rate_up)
            )
        } else {
            format!(
                "from {} · {} peers · piece {} / {} · {}",
                transfer.source,
                transfer.peers.len(),
                transfer.have_count(),
                transfer.piece_count(),
                engine::format_rate(transfer.rate_down)
            )
        };
        let secondary = if transfer.direction == Direction::Upload {
            format!(
                "complete · uploaded {} this session",
                engine::format_bytes(transfer.uploaded_bytes)
            )
        } else {
            format!(
                "{} / {} · ETA {}",
                engine::format_bytes(transfer.completed_bytes),
                engine::format_bytes(transfer.total_bytes),
                engine::format_eta(transfer.eta)
            )
        };

        v_flex()
            .id(ElementId::NamedInteger("transfer".into(), id))
            .w_full()
            .gap_2()
            .p_3()
            .rounded(radius)
            .bg(background)
            .border_1()
            .border_color(border)
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, _, cx| {
                this.selected_transfer = Some(id);
                this.hovered_piece = None;
                cx.notify();
            }))
            .child(
                h_flex()
                    .items_center()
                    .justify_between()
                    .child(
                        h_flex()
                            .gap_2()
                            .items_center()
                            .child(div().text_lg().text_color(theme.primary).child(direction))
                            .child(div().font_bold().child(transfer.name.clone())),
                    )
                    .child(status_pill(transfer.status, cx)),
            )
            .child(
                h_flex()
                    .gap_3()
                    .items_center()
                    .child(
                        div()
                            .flex_1()
                            .h(px(6.))
                            .rounded(px(3.))
                            .bg(theme.muted)
                            .overflow_hidden()
                            .child(
                                div()
                                    .h_full()
                                    .w(relative(percent))
                                    .rounded(px(3.))
                                    .bg(theme.primary),
                            ),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(muted)
                            .child(format!("{:.0}%", percent * 100.0)),
                    ),
            )
            .child(div().text_xs().text_color(muted).child(source))
            .child(div().text_xs().text_color(muted).child(secondary))
            .when_some(transfer.error.clone(), |this, error| {
                this.child(div().text_xs().text_color(theme.danger).child(error))
            })
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        Button::new(ElementId::NamedInteger("pause".into(), id))
                            .ghost()
                            .small()
                            .label(if transfer.status == TransferStatus::Paused {
                                "Resume"
                            } else {
                                "Pause"
                            })
                            .on_click(cx.listener(move |this, _, _, cx| {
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
                            })),
                    )
                    .child(
                        Button::new(ElementId::NamedInteger("verify".into(), id))
                            .ghost()
                            .small()
                            .label("Verify")
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.engine.dispatch(EngineCommand::Verify(id));
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new(ElementId::NamedInteger("cancel".into(), id))
                            .ghost()
                            .small()
                            .label("Cancel")
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.engine.dispatch(EngineCommand::Cancel(id));
                                cx.notify();
                            })),
                    ),
            )
            .into_any_element()
    }
}
