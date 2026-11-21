//! Custom-drawn piece map.
//!
//! The grid is painted with a `canvas`, not one div per cell. Only the visible
//! rows are emitted, so a 20k-piece torrent stays cheap. Hover is resolved from
//! the pointer position and the canvas bounds captured during prepaint.

use std::sync::Arc;

use gpui_kit::component::*;
use gpui_kit::*;
use gpui_kit::{InteractiveElement, StatefulInteractiveElement};

use crate::engine::{PieceState, TransferSnapshot, format_bytes};
use crate::ui::shell::RootView;
use crate::ui::theme;

impl RootView {
    pub(crate) fn render_piece_map(
        &self,
        transfer: &TransferSnapshot,
        width: f32,
        viewport_height: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        self.render_piece_map_data(
            Arc::clone(&transfer.pieces),
            transfer.piece_length,
            transfer.total_bytes,
            transfer.completed_bytes,
            0x1000_0000 + transfer.id,
            width,
            viewport_height,
            cx,
        )
    }

    /// Draw a piece map for any owner: a transfer or a local share.
    pub(crate) fn render_piece_map_data(
        &self,
        pieces: Arc<[PieceState]>,
        piece_length: u32,
        total_bytes: u64,
        completed_bytes: u64,
        key: u64,
        width: f32,
        viewport_height: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if self.piece_map_key.get() != key {
            self.piece_scroll.scroll_to_item(0);
            self.piece_map_key.set(key);
        }
        let theme_ref = cx.theme();
        let muted = theme_ref.muted_foreground;
        let border = theme_ref.border;
        let count = pieces.len();
        self.piece_count.set(count);
        let have_count = pieces
            .iter()
            .filter(|piece| **piece == PieceState::Have)
            .count();
        let percent = if total_bytes > 0 {
            (completed_bytes as f64 / total_bytes as f64).clamp(0.0, 1.0) as f32
        } else if count > 0 {
            have_count as f32 / count as f32
        } else {
            0.0
        };
        let grid = self.piece_grid;
        let total_height = grid.total_height(count, width);
        // Small shares should not reserve a mostly empty viewport.
        let viewport_height = viewport_height.min(total_height.max(40.0));
        let scroll = self.piece_scroll.clone();
        let bounds_cell = self.piece_bounds.clone();
        let hovered = self.hovered_piece;
        let hover_state = hovered.and_then(|index| pieces.get(index).copied());
        let scroll_handle = scroll.clone();

        let canvas = canvas(
            move |bounds, _window, _cx| {
                bounds_cell.set(bounds);
                let width: f32 = bounds.size.width.into();
                let columns = grid.columns_for(width);
                let first_row = grid.first_visible_row(scroll.offset().y.into());
                (columns, first_row)
            },
            move |bounds, (columns, first_row), window, _cx| {
                let rows = count.div_ceil(columns);
                let visible_rows = grid.visible_row_count(viewport_height);
                let last_row = (first_row + visible_rows + 1).min(rows);
                let stride = grid.stride();

                for row in first_row..last_row {
                    for column in 0..columns {
                        let index = row * columns + column;
                        if index >= count {
                            break;
                        }
                        let origin = point(
                            bounds.origin.x + px(column as f32 * stride),
                            bounds.origin.y + px(row as f32 * stride),
                        );
                        let cell = Bounds::new(origin, size(px(grid.cell), px(grid.cell)));
                        window.paint_quad(fill(cell, piece_color(pieces[index])));
                        if hovered == Some(index) {
                            window.paint_quad(outline(
                                cell,
                                theme::hover_ring(),
                                BorderStyle::Solid,
                            ));
                        }
                    }
                }
            },
        )
        .size_full();

        let hover_text = match (hovered, hover_state) {
            (Some(index), Some(state)) if index < count => {
                format!(
                    "piece {index} · {} · {} / {}",
                    piece_label(state),
                    index + 1,
                    count
                )
            }
            _ => format!("{:.1}% complete · {} pieces", percent * 100.0, count),
        };

        v_flex()
            .w_full()
            .gap_2()
            .p_2()
            .rounded(cx.theme().radius)
            .border_1()
            .border_color(border)
            .child(
                h_flex()
                    .justify_between()
                    .items_center()
                    .child(
                        div()
                            .text_xs()
                            .text_color(muted)
                            .child(format!("PIECE MAP · {count} pieces")),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(muted)
                            .child(format!("{have_count} / {count} have")),
                    ),
            )
            .child(
                div()
                    .id("piece-map-scroll")
                    .w_full()
                    .h(px(viewport_height))
                    .overflow_y_scroll()
                    .track_scroll(&scroll_handle)
                    .on_mouse_move(cx.listener(Self::on_piece_mouse_move))
                    .on_mouse_exit(cx.listener(Self::on_piece_mouse_exit))
                    .child(div().w_full().h(px(total_height)).child(canvas)),
            )
            .child(
                h_flex()
                    .gap_3()
                    .items_center()
                    .text_xs()
                    .text_color(muted)
                    .child(legend_swatch(theme::piece_have(), "have"))
                    .child(legend_swatch(theme::piece_verifying(), "verifying"))
                    .child(legend_swatch(theme::piece_in_flight(), "in flight"))
                    .child(legend_swatch(theme::piece_missing(), "missing"))
                    .child(legend_swatch(theme::piece_invalid(), "invalid")),
            )
            .child(
                h_flex()
                    .justify_between()
                    .text_xs()
                    .text_color(muted)
                    .child(hover_text)
                    .child(format!("piece size {}", format_bytes(piece_length as u64))),
            )
            .into_any_element()
    }

    pub(crate) fn on_piece_mouse_move(
        &mut self,
        _: &MouseMoveEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let count = self.piece_count.get();
        if count == 0 {
            return;
        }

        let bounds = self.piece_bounds.get();
        let position = window.mouse_position();
        let next = if bounds.contains(&position) {
            let x: f32 = (position.x - bounds.origin.x).into();
            let y: f32 = (position.y - bounds.origin.y).into();
            let columns = self.piece_grid.columns_for(bounds.size.width.into());
            self.piece_grid
                .index_at(x, y, columns)
                .filter(|index| *index < count)
        } else {
            None
        };

        if next != self.hovered_piece {
            self.hovered_piece = next;
            cx.notify();
        }
    }

    pub(crate) fn on_piece_mouse_exit(
        &mut self,
        _: &MouseExitEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.hovered_piece.take().is_some() {
            cx.notify();
        }
    }
}

fn piece_color(state: PieceState) -> Rgba {
    match state {
        PieceState::Missing => theme::piece_missing(),
        PieceState::InFlight => theme::piece_in_flight(),
        PieceState::Have => theme::piece_have(),
        PieceState::Verifying => theme::piece_verifying(),
        PieceState::Invalid => theme::piece_invalid(),
    }
}

fn piece_label(state: PieceState) -> &'static str {
    match state {
        PieceState::Missing => "missing",
        PieceState::InFlight => "in flight",
        PieceState::Have => "have",
        PieceState::Verifying => "verifying",
        PieceState::Invalid => "invalid",
    }
}

fn legend_swatch(color: Rgba, label: &'static str) -> AnyElement {
    h_flex()
        .gap_1()
        .items_center()
        .child(div().size(px(6.)).rounded(px(1.)).bg(color))
        .child(label)
        .into_any_element()
}
