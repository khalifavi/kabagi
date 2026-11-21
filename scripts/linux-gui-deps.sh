#!/usr/bin/env bash
# Create a local linker search directory for GPUI's X11 libraries.
#
# Needed only on systems that have the runtime .so files but not the -dev
# packages (which provide the unversioned .so symlinks). No root required.
#
# Usage:
#   eval "$(./scripts/linux-gui-deps.sh)"
#   cargo build --features gui --bin kabagi-gui
set -euo pipefail

dir="${KABAGI_LIB_DIR:-$HOME/.local/lib/kabagi-deps}"
mkdir -p "$dir"

link() {
    local soname="$1"
    local linkname="$2"
    local source
    source="$(ldconfig -p 2>/dev/null | awk -v name="$soname" '$1 == name { print $NF; exit }')"
    if [ -z "$source" ]; then
        echo "warning: $soname not found in the linker cache" >&2
        return 0
    fi
    ln -sf "$source" "$dir/$linkname"
}

link libxcb.so.1 libxcb.so
link libxkbcommon.so.0 libxkbcommon.so
link libxkbcommon-x11.so.0 libxkbcommon-x11.so

echo "export LIBRARY_PATH=\"$dir\${LIBRARY_PATH:+:\$LIBRARY_PATH}\""
