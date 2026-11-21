//! Application shell: window chrome, sidebar, routing and status bar.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::assets::IconName;
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use gpui_kit::{InteractiveElement, StatefulInteractiveElement};

use crate::engine::{
    self, Engine, EngineCommand, EngineMode, EngineSnapshot, TransferId, TransferSnapshot,
    TransferStatus,
};
use crate::piece_geometry::PieceGrid;
use crate::ui::actions::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Route {
    Peers,
    Library,
    Transfers,
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransferFilter {
    Active,
    Completed,
    All,
}

impl TransferFilter {
    pub fn matches(self, transfer: &TransferSnapshot) -> bool {
        match self {
            Self::Active => transfer.status.is_active(),
            Self::Completed => transfer.status == TransferStatus::Complete,
            Self::All => true,
        }
    }
}

pub struct RootView {
    pub(crate) engine: Arc<dyn Engine>,
    pub(crate) snapshot: Arc<EngineSnapshot>,
    pub(crate) route: Route,
    pub(crate) selected_transfer: Option<TransferId>,
    pub(crate) selected_peer: Option<String>,
    pub(crate) selected_share: Option<u64>,
    pub(crate) filter: TransferFilter,
    pub(crate) piece_grid: PieceGrid,
    pub(crate) piece_scroll: ScrollHandle,
    pub(crate) piece_bounds: Rc<Cell<Bounds<Pixels>>>,
    pub(crate) piece_count: Rc<Cell<usize>>,
    pub(crate) piece_map_key: Rc<Cell<u64>>,
    pub(crate) hovered_piece: Option<usize>,
}

impl RootView {
    pub fn new(
        cx: &mut Context<Self>,
        fixture: bool,
        route: Route,
        initial_share: Option<std::path::PathBuf>,
    ) -> Self {
        let engine = engine::create(fixture);
        if let Some(path) = initial_share {
            engine.dispatch(EngineCommand::CreateShare(path));
        }
        let snapshot = engine.snapshot();
        let selected_transfer = snapshot.transfers.first().map(|transfer| transfer.id);
        let selected_peer = snapshot.peers.first().map(|peer| peer.id.clone());
        let selected_share = snapshot.shares.first().map(|share| share.id);

        let mut receiver = engine.subscribe();
        cx.spawn(async move |this, cx| {
            while receiver.changed().await.is_ok() {
                let snapshot = receiver.borrow().clone();
                let updated = this.update(cx, |this, cx| {
                    let still_selected = this
                        .selected_transfer
                        .and_then(|id| snapshot.selected(Some(id)))
                        .is_some();
                    if !still_selected {
                        this.selected_transfer = snapshot.transfers.first().map(|t| t.id);
                    }
                    let peer_still_present = this
                        .selected_peer
                        .as_deref()
                        .is_some_and(|id| snapshot.peers.iter().any(|peer| peer.id == id));
                    if !peer_still_present {
                        this.selected_peer = snapshot.peers.first().map(|peer| peer.id.clone());
                    }
                    let share_still_present = this
                        .selected_share
                        .is_some_and(|id| snapshot.shares.iter().any(|share| share.id == id));
                    if !share_still_present {
                        this.selected_share = snapshot.shares.first().map(|share| share.id);
                    }
                    this.snapshot = snapshot;
                    cx.notify();
                });
                if updated.is_err() {
                    break;
                }
            }
        })
        .detach();

        Self {
            engine,
            snapshot,
            route,
            selected_transfer,
            selected_peer,
            selected_share,
            filter: TransferFilter::Active,
            piece_grid: PieceGrid::new(10.0, 2.0),
            piece_scroll: ScrollHandle::new(),
            piece_bounds: Rc::new(Cell::new(Bounds::default())),
            piece_count: Rc::new(Cell::new(0)),
            piece_map_key: Rc::new(Cell::new(u64::MAX)),
            hovered_piece: None,
        }
    }

    fn on_nav_peers(&mut self, _: &NavPeers, _: &mut Window, cx: &mut Context<Self>) {
        self.route = Route::Peers;
        if self.selected_peer.is_none() {
            self.selected_peer = self.snapshot.peers.first().map(|peer| peer.id.clone());
        }
        cx.notify();
    }

    fn on_nav_library(&mut self, _: &NavLibrary, _: &mut Window, cx: &mut Context<Self>) {
        self.route = Route::Library;
        if self.selected_share.is_none() {
            self.selected_share = self.snapshot.shares.first().map(|share| share.id);
        }
        cx.notify();
    }

    fn on_nav_transfers(&mut self, _: &NavTransfers, _: &mut Window, cx: &mut Context<Self>) {
        self.route = Route::Transfers;
        cx.notify();
    }

    fn on_nav_settings(&mut self, _: &NavSettings, _: &mut Window, cx: &mut Context<Self>) {
        self.route = Route::Settings;
        cx.notify();
    }

    fn on_pause_selected(&mut self, _: &PauseSelected, _: &mut Window, cx: &mut Context<Self>) {
        let Some(transfer) = self.snapshot.selected(self.selected_transfer) else {
            return;
        };
        let command = if transfer.status == TransferStatus::Paused {
            EngineCommand::Resume(transfer.id)
        } else {
            EngineCommand::Pause(transfer.id)
        };
        self.engine.dispatch(command);
        cx.notify();
    }

    fn on_refresh_discovery(
        &mut self,
        _: &RefreshDiscovery,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.engine.dispatch(EngineCommand::RefreshDiscovery);
        cx.notify();
    }

    fn render_app_header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let primary = cx.theme().primary;
        let fixture = self.snapshot.mode == EngineMode::Fixture;

        h_flex()
            .h(px(44.))
            .w_full()
            .flex_shrink_0()
            .px_4()
            .items_center()
            .justify_between()
            .bg(cx.theme().title_bar)
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .child(div().size(px(18.)).rounded(px(5.)).bg(primary))
                    .child(div().font_bold().child("kabagi"))
                    .child(div().text_xs().text_color(muted).child("LAN file sharing")),
            )
            .child(
                h_flex()
                    .gap_3()
                    .items_center()
                    .child(div().text_xs().text_color(muted).child("Ctrl 1–4 · Space"))
                    .when(fixture, |this| {
                        this.child(
                            div()
                                .px_2()
                                .py(px(2.))
                                .rounded(cx.theme().radius)
                                .border_1()
                                .border_color(cx.theme().warning)
                                .text_xs()
                                .text_color(cx.theme().warning)
                                .child("FIXTURE"),
                        )
                    }),
            )
    }

    fn nav_item(
        &self,
        route: Route,
        label: &'static str,
        icon: IconName,
        count: Option<usize>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let active = self.route == route;
        let background = if active {
            cx.theme().sidebar_primary
        } else {
            cx.theme().sidebar
        };
        let foreground = if active {
            cx.theme().sidebar_primary_foreground
        } else {
            cx.theme().foreground
        };
        let hover = cx.theme().background;
        let radius = cx.theme().radius;
        let muted = cx.theme().muted_foreground;

        h_flex()
            .id(ElementId::NamedInteger("nav".into(), route as u64))
            .w_full()
            .px_3()
            .py_2()
            .gap_2()
            .items_center()
            .rounded(radius)
            .bg(background)
            .text_color(foreground)
            .cursor_pointer()
            .hover(move |style| style.bg(hover))
            .child(Icon::new(icon))
            .child(div().flex_1().child(label))
            .when_some(count, |this, count| {
                this.child(div().text_xs().text_color(muted).child(count.to_string()))
            })
            .on_click(cx.listener(move |this, _, _, cx| {
                this.route = route;
                cx.notify();
            }))
            .into_any_element()
    }

    fn render_sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let sidebar_bg = cx.theme().sidebar;
        let border = cx.theme().border;
        let muted = cx.theme().muted_foreground;
        let transfer_count = self.snapshot.transfers.len();

        v_flex()
            .w(px(210.))
            .h_full()
            .flex_shrink_0()
            .gap_1()
            .p_3()
            .bg(sidebar_bg)
            .border_r_1()
            .border_color(border)
            .child(
                div()
                    .px_2()
                    .pt_1()
                    .pb_2()
                    .text_xs()
                    .text_color(muted)
                    .child("WORKSPACE"),
            )
            .child(self.nav_item(
                Route::Peers,
                "Peers",
                IconName::Network,
                Some(self.snapshot.peers.len()),
                cx,
            ))
            .child(self.nav_item(
                Route::Library,
                "Library",
                IconName::Folder,
                Some(self.snapshot.shares.len()),
                cx,
            ))
            .child(self.nav_item(
                Route::Transfers,
                "Transfers",
                IconName::ArrowLeftRight,
                Some(transfer_count),
                cx,
            ))
            .child(self.nav_item(Route::Settings, "Settings", IconName::Settings, None, cx))
            .child(div().flex_1())
            .child(
                v_flex()
                    .gap_1()
                    .p_2()
                    .rounded(cx.theme().radius)
                    .border_1()
                    .border_color(border)
                    .child(div().text_xs().text_color(muted).child(
                        if self.snapshot.mode == EngineMode::Fixture {
                            "FIXTURE MODE"
                        } else {
                            "LIVE MODE"
                        },
                    ))
                    .child(div().text_xs().text_color(muted).child(format!(
                        "{} peers online",
                        self.snapshot.discovery.peers_online
                    ))),
            )
    }

    fn render_status_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let border = cx.theme().border;
        let discovery = &self.snapshot.discovery;
        let dot = if discovery.discovering { "◉" } else { "○" };
        let discovery_label = if discovery.discovering { "on" } else { "off" };

        h_flex()
            .h(px(26.))
            .flex_shrink_0()
            .px_4()
            .gap_4()
            .items_center()
            .border_t_1()
            .border_color(border)
            .text_xs()
            .text_color(muted)
            .child(format!("{dot} Discovery {discovery_label}"))
            .child(format!("peer {}", discovery.peer_id))
            .child(discovery.interface.clone())
            .child(div().flex_1())
            .child(format!(
                "↓ {}",
                engine::format_rate(self.snapshot.totals.rate_down)
            ))
            .child(format!(
                "↑ {}",
                engine::format_rate(self.snapshot.totals.rate_up)
            ))
            .child(format!("{} active", self.snapshot.totals.active))
    }

    fn render_placeholder(
        &self,
        title: &'static str,
        body: &'static str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        v_flex()
            .flex_1()
            .min_w_0()
            .p_6()
            .gap_3()
            .child(div().text_xl().child(title))
            .child(
                div()
                    .max_w(px(520.))
                    .text_sm()
                    .text_color(muted)
                    .child(body),
            )
            .child(
                div()
                    .mt_2()
                    .px_2()
                    .py_1()
                    .rounded(cx.theme().radius)
                    .border_1()
                    .border_color(cx.theme().border)
                    .text_xs()
                    .text_color(muted)
                    .child("Scheduled after the Transfers + PieceMap slice."),
            )
            .into_any_element()
    }

    fn render_content(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        match self.route {
            Route::Transfers => self.render_transfers(window, cx),
            Route::Peers => self.render_peers(window, cx),
            Route::Library => self.render_library(window, cx),
            Route::Settings => self.render_placeholder(
                "Settings",
                "Listen port, interface, discovery and bandwidth limits will be configured here. Values will persist in the platform config directory.",
                cx,
            ),
        }
    }
}

impl Render for RootView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let background = cx.theme().background;
        let foreground = cx.theme().foreground;

        div()
            .flex()
            .flex_col()
            .size_full()
            .bg(background)
            .text_color(foreground)
            .child(self.render_app_header(cx))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(self.render_sidebar(cx))
                    .child(self.render_content(window, cx)),
            )
            .child(self.render_status_bar(cx))
            .on_action(cx.listener(Self::on_nav_peers))
            .on_action(cx.listener(Self::on_nav_library))
            .on_action(cx.listener(Self::on_nav_transfers))
            .on_action(cx.listener(Self::on_nav_settings))
            .on_action(cx.listener(Self::on_pause_selected))
            .on_action(cx.listener(Self::on_refresh_discovery))
    }
}
