//! Status pill shared by transfer rows and the inspector.

use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::engine::TransferStatus;

pub fn status_pill(status: TransferStatus, cx: &App) -> AnyElement {
    let color = match status {
        TransferStatus::Active => cx.theme().success,
        TransferStatus::Complete => cx.theme().success,
        TransferStatus::Paused => cx.theme().muted_foreground,
        TransferStatus::Queued => cx.theme().muted_foreground,
        TransferStatus::Failed => cx.theme().danger,
        TransferStatus::Unavailable => cx.theme().warning,
    };

    h_flex()
        .gap_1()
        .items_center()
        .child(div().size(px(6.)).rounded(px(3.)).bg(color))
        .child(div().text_xs().text_color(color).child(status.label()))
        .when(status == TransferStatus::Active, |this| {
            this.child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child("·"),
            )
        })
        .into_any_element()
}
