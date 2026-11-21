# Kabagi Desktop GUI (GPUI)

The desktop client is built with [GPUI](https://gpui.rs/) through
[`gpui-kit`](https://crates.io/crates/gpui-kit) `0.10`. The CLI remains a
separate binary and does not compile GPUI.

## Decisions

- **Toolkit:** `gpui-kit = "=0.10.0"`, which pins `gpui-pre 0.3.12` and enables
  `font-kit`, X11/Wayland and runtime shaders on Linux.
- **Theme:** dark first. The light theme will use the same semantic tokens.
- **Shell:** a single window with a persistent sidebar.
- **First slice:** Transfers + PieceMap.
- **Removed:** the Iced desktop binary and the Iced progress application.

## Running

```bash
# Live shell. Transfer data is labelled unavailable until the core lands.
cargo run --features gui --bin kabagi-gui

# Deterministic development data for the Transfers screen.
cargo run --features gui --bin kabagi-gui -- --fixture

# Start on the Peers screen (also useful for screenshots).
cargo run --features gui --bin kabagi-gui -- --peers

# Start on the Library screen and create a share from a folder.
cargo run --features gui --bin kabagi-gui -- --library --share ~/Pictures
```

The default build stays lean:

```bash
cargo build            # CLI only, no GPUI
cargo test             # core + geometry tests, no GPUI
```

### Linux prerequisites

On Debian/Ubuntu install the development packages:

```bash
sudo apt install libxcb1-dev libxkbcommon-dev libfontconfig1-dev
```

If you cannot install packages, the runtime libraries are usually present; the
only missing pieces are the unversioned `.so` symlinks and `fontconfig.pc`.
`.cargo/config.toml` already makes fontconfig load dynamically. Build a local
link directory for the X11 libraries and use it for the build:

```bash
eval "$(./scripts/linux-gui-deps.sh)"
cargo build --features gui --bin kabagi-gui
```

## Layout

```text
┌────────────────────────────────────────────────────────────────────┐
│ kabagi   Transfers                     Ctrl 1–4   Space   DARK    │
├──────────────┬─────────────────────────────────────────────────────┤
│ Peers     4  │ Transfers        ↓ 12.4 MB/s  ↑ 3.1 MB/s  [Pause]  │
│ Library   3  │ [Active 2] [Completed 7] [All]                      │
│ Transfers 3  │ ┌─────────────────────────────────┐ ┌─────────────┐ │
│ Settings     │ │ ⇣ raw-footage          62%      │ │ PIECE MAP   │ │
│              │ │ from studio-imac · 3 peers      │ │ ████▒▒░░░░  │ │
│              │ │ [Pause] [Verify] [Cancel]       │ │ peers...    │ │
│              │ └─────────────────────────────────┘ └─────────────┘ │
├──────────────┴─────────────────────────────────────────────────────┤
│ ◉ Discovery on · peer KABAGI-7F3A · eth0 · ↓ 0 B/s · ↑ 0 B/s      │
└────────────────────────────────────────────────────────────────────┘
```

![Transfers screen in fixture mode](screenshots/transfers-fixture.png)

![Peers screen in fixture mode](screenshots/peers-fixture.png)

### Peers

- Live mDNS discovery through `DiscoverySession`: publishes `_kabagi._tcp` and
  browses for other instances continuously
- Online/sharing/network/service summary cards
- Peer rows with online state, address, advertised share and version
- Read-only peer inspector with an explicit note about the transfer slice
- Empty and discovery-error states, plus `Rescan`

![Library screen in fixture mode](screenshots/library-fixture.png)

### Library

- Drop a file or folder on the drop zone to create a torrent
- Hashing runs on a worker thread; the share appears immediately with a
  `Hashing` status and becomes `Ready` when metadata is complete
- Real piece hashing verification via `verify_torrent_hashes`; a changed source
  file turns the share `Invalid` with the failing path and reason
- Piece map, file/folder counts and metadata summary
- Remove a share from the list
- Piece serving is explicitly labelled as not implemented yet

![Library with a live share](screenshots/library-live-share.png)

### Transfers

- Summary header with aggregate rates, active count and a pause-all control
- Active / Completed / All filters with counts
- Rows: direction, name, status, progress, source peers, piece counts, ETA
- Per-row pause/resume, verify and cancel
- Inspector with the piece map, legend, peer breakdown and actions
- The inspector is inline above 1100 px and stacks below the list on narrow
  windows

### PieceMap

The map is custom drawn, not a div per cell.

- `PieceGrid` (in `src/piece_geometry.rs`) owns the pure math: columns, row
  count, total height, visible rows, hit testing and gap rejection. It is
  unit-tested without GPUI.
- The grid is a `canvas`. Prepaint captures the canvas bounds and computes the
  first visible row from the scroll handle; paint emits only visible cells with
  `window.paint_quad`.
- Hover is resolved from `Window::mouse_position()` and the captured bounds,
  then the flat piece index. The state updates only when the index changes.
- Colors: have, verifying, in flight, missing, invalid. A hovered cell gets a
  1 px outline.

## Engine boundary

The UI never talks to Tokio, mDNS or sockets. It reads an immutable snapshot and
sends commands.

```text
GPUI RootView ──reads──▶ Arc<EngineSnapshot> ◀──watch── Engine
      │                                                   ▲
      └──────────── EngineCommand ────────────────────────┘
```

- `LiveEngine` publishes an empty snapshot with an explicit notice because the
  transfer layer is not implemented yet. It never invents progress.
- `FixtureEngine` is `--fixture` only. It advances piece state on a 250 ms timer
  so the map and rates can be exercised.
- `TransferSnapshot::pieces` is an `Arc<[PieceState]>`, so the render path does
  not copy 20k+ piece states.
- `RootView::new` subscribes to the watch channel and calls `cx.notify()` when a
  new snapshot arrives.

## Keyboard

| Shortcut | Action |
| --- | --- |
| `Ctrl+1` | Peers |
| `Ctrl+2` | Library |
| `Ctrl+3` | Transfers |
| `Ctrl+4` | Settings |
| `Space` | Pause or resume the selected transfer |
| `Ctrl+R` | Refresh discovery (fixture increments the count) |

macOS will use `Cmd` when the keymap is split per platform.

## Current limitations

- Settings is the only remaining placeholder screen.
- Library can create and verify torrent metadata, but it cannot serve pieces to
  other peers yet.
- Live transfer progress requires the core wire/transfer implementation; three
  `wire.rs` tests were failing before this slice and are now fixed.
- The window uses native OS decorations for now. Custom window chrome is
  deferred until Linux WM behavior is validated.
- The create-share flow, file drop, tray, notifications and packaging are not
  part of this slice.

## Next slices

1. Settings: persistence, port validation, bandwidth limits.
2. Transfer core: BitTorrent handshake, piece serving and download wiring.
3. Polish: light theme, command palette, accessibility pass, packaging.
