//! Library screen: local torrent metadata, sharing status and verification.

use gpui_kit::component::button::*;
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use gpui_kit::{ExternalPaths, InteractiveElement, StatefulInteractiveElement};

use crate::engine::{self, EngineCommand, ShareSnapshot, ShareStatus};
use crate::ui::shell::RootView;

impl RootView {
    pub(crate) fn render_library(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let window_width: f32 = window.bounds().size.width.into();
        let wide = window_width >= 1050.0;
        let muted = cx.theme().muted_foreground;
        let border = cx.theme().border;
        let shares = &self.snapshot.shares;
        let total_bytes: u64 = shares.iter().map(|share| share.total_bytes).sum();
        let selected = shares
            .iter()
            .find(|share| Some(share.id) == self.selected_share);

        let header = h_flex()
            .justify_between()
            .items_start()
            .child(
                v_flex()
                    .gap_1()
                    .child(div().text_xl().child("Library"))
                    .child(div().text_sm().text_color(muted).child(format!(
                        "{} shares · {} total",
                        shares.len(),
                        engine::format_bytes(total_bytes)
                    ))),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(muted)
                    .child("Drop a file or folder to create a share"),
            );

        let drop_zone = div()
            .id("library-drop")
            .w_full()
            .p_4()
            .rounded(cx.theme().radius)
            .border_1()
            .border_color(border)
            .cursor_pointer()
            .on_drop::<ExternalPaths>(cx.listener(|this, paths: &ExternalPaths, _, cx| {
                if let Some(path) = paths.paths().first() {
                    this.engine
                        .dispatch(EngineCommand::CreateShare(path.clone()));
                    cx.notify();
                }
            }))
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .justify_center()
                    .child(div().text_sm().child("Drop a file or folder here"))
                    .child(
                        div()
                            .text_xs()
                            .text_color(muted)
                            .child("· hashing runs in the background"),
                    ),
            );

        let list = v_flex()
            .id("share-list")
            .flex_1()
            .min_w_0()
            .min_h_0()
            .gap_1()
            .justify_start()
            .overflow_y_scroll()
            .child(self.share_table_header(cx))
            .when(shares.is_empty(), |this| this.child(self.empty_shares(cx)))
            .children(shares.iter().map(|share| self.share_row(share, cx)));

        let detail = self.render_share_detail(selected, wide, window_width, cx);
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
            .child(drop_zone)
            .child(body)
            .into_any_element()
    }

    fn share_table_header(&self, cx: &mut Context<Self>) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        h_flex()
            .w_full()
            .gap_3()
            .px_3()
            .py_1()
            .text_xs()
            .text_color(muted)
            .child(div().flex_1().child("NAME"))
            .child(div().w(px(44.)).child("TYPE"))
            .child(div().w(px(80.)).child("SIZE"))
            .child(div().w(px(80.)).child("PIECES"))
            .child(div().w(px(84.)).child("STATUS"))
            .child(div().w(px(20.)))
            .into_any_element()
    }

    fn share_row(&self, share: &ShareSnapshot, cx: &mut Context<Self>) -> AnyElement {
        let selected = self.selected_share == Some(share.id);
        let muted = cx.theme().muted_foreground;
        let primary = cx.theme().primary;
        let hover_background = cx.theme().background;
        let border = if selected { primary } else { cx.theme().border };
        let background = if selected {
            hover_background
        } else {
            cx.theme().sidebar
        };
        let kind = if share.folder_count > 0 {
            "dir"
        } else {
            "file"
        };
        let id = share.id;

        h_flex()
            .id(ElementId::Name(format!("share-{}", share.id).into()))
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
                this.selected_share = Some(id);
                this.hovered_piece = None;
                cx.notify();
            }))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_0()
                    .child(div().child(share.name.clone()))
                    .child(div().text_xs().text_color(muted).child(share.path.clone())),
            )
            .child(div().w(px(44.)).text_xs().text_color(muted).child(kind))
            .child(
                div()
                    .w(px(80.))
                    .text_xs()
                    .text_color(muted)
                    .child(if share.total_bytes == 0 {
                        "—".to_string()
                    } else {
                        engine::format_bytes(share.total_bytes)
                    }),
            )
            .child(div().w(px(80.)).text_xs().text_color(muted).child(
                if share.piece_count() == 0 {
                    "—".to_string()
                } else {
                    format!("{} / {}", share.have_count(), share.piece_count())
                },
            ))
            .child(share_status(share.status, cx))
            .child(div().w(px(20.)).text_xs().text_color(muted).child("›"))
            .into_any_element()
    }

    fn render_share_detail(
        &self,
        share: Option<&ShareSnapshot>,
        wide: bool,
        window_width: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        let border = cx.theme().border;

        let Some(share) = share else {
            return v_flex()
                .when(wide, |this| this.w(px(380.)))
                .flex_shrink_0()
                .h_full()
                .p_4()
                .border_l_1()
                .border_color(border)
                .child(
                    div()
                        .text_xs()
                        .text_color(muted)
                        .child("Create a share to inspect its pieces."),
                )
                .into_any_element();
        };

        let map_width = if wide {
            340.0
        } else {
            (window_width - 300.0).max(240.0)
        };

        v_flex()
            .when(wide, |this| this.w(px(380.)))
            .when(!wide, |this| this.w_full().h(px(400.)))
            .flex_shrink_0()
            .min_h_0()
            .gap_2()
            .p_3()
            .when(wide, |this| this.border_l_1().border_color(border))
            .when(!wide, |this| this.border_t_1().border_color(border))
            .child(
                h_flex()
                    .justify_between()
                    .items_center()
                    .child(div().font_bold().child(share.name.clone()))
                    .child(share_status(share.status, cx)),
            )
            .child(div().text_xs().text_color(muted).child(share.path.clone()))
            .child(h_flex().gap_4().text_xs().text_color(muted).child(format!(
                "{} · {} files · {} folders",
                engine::format_bytes(share.total_bytes),
                share.file_count,
                share.folder_count
            )))
            .child(self.render_piece_map_data(
                share.pieces.clone(),
                share.piece_length,
                share.total_bytes,
                (share.have_count() as u64 * share.piece_length as u64).min(share.total_bytes),
                0x2000_0000 + share.id,
                map_width,
                if wide { 150.0 } else { 120.0 },
                cx,
            ))
            .when_some(share.notice.clone(), |this, notice| {
                this.child(div().text_xs().text_color(muted).child(notice))
            })
            .when_some(share.error.clone(), |this, error| {
                this.child(div().text_xs().text_color(cx.theme().danger).child(error))
            })
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        Button::new("share-verify")
                            .ghost()
                            .small()
                            .label("Check files")
                            .on_click(cx.listener({
                                let id = share.id;
                                move |this, _, _, cx| {
                                    this.engine.dispatch(EngineCommand::VerifyShare(id));
                                    cx.notify();
                                }
                            })),
                    )
                    .child(
                        Button::new("share-remove")
                            .ghost()
                            .small()
                            .label("Remove")
                            .on_click(cx.listener({
                                let id = share.id;
                                move |this, _, _, cx| {
                                    this.engine.dispatch(EngineCommand::RemoveShare(id));
                                    cx.notify();
                                }
                            })),
                    ),
            )
            .into_any_element()
    }

    fn empty_shares(&self, cx: &mut Context<Self>) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        v_flex()
            .w_full()
            .min_h(px(120.))
            .items_center()
            .justify_start()
            .gap_2()
            .p_6()
            .rounded(cx.theme().radius)
            .border_1()
            .border_color(cx.theme().border)
            .child(div().text_sm().child("No shares yet"))
            .child(
                div()
                    .text_xs()
                    .text_color(muted)
                    .child("Drop a file or folder above, or create one from the CLI."),
            )
            .into_any_element()
    }
}

fn share_status(status: ShareStatus, cx: &mut Context<RootView>) -> AnyElement {
    let color = match status {
        ShareStatus::Ready => cx.theme().success,
        ShareStatus::Hashing | ShareStatus::Verifying => cx.theme().primary,
        ShareStatus::Invalid | ShareStatus::Failed => cx.theme().danger,
    };
    h_flex()
        .w(px(84.))
        .gap_1()
        .items_center()
        .child(div().size(px(6.)).rounded(px(3.)).bg(color))
        .child(div().text_xs().text_color(color).child(status.label()))
        .into_any_element()
}
