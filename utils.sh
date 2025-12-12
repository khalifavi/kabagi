#!/bin/bash
# Utility scripts for Kabagi simulation management

set -e

COMPOSE_CMD="${COMPOSE_CMD:-podman-compose}"

function show_help() {
    cat << EOF
════════════════════════════════════════════════════════════
  🛠️  KABAGI SIMULATION - UTILITIES
════════════════════════════════════════════════════════════

Usage: ./utils.sh <command> [options]

Commands:
  start           Start all 20 peers
  stop            Stop all peers
  logs            Show logs (all or specific peer)
  exec            Execute command in peer
  stats           Show peer statistics
  clean           Clean all data/downloads
  reset           Stop and clean everything
  ps              List running peers
  inspect         Show peer details
  stress          Run stress test (all peers)
  help            Show this help message

Examples:
  ./utils.sh start
  ./utils.sh logs peer-1
  ./utils.sh exec peer-1 kabagi discover
  ./utils.sh stats
  ./utils.sh clean
  ./utils.sh reset

EOF
}

function start_peers() {
    echo "▶️  Starting 20 peers..."
    $COMPOSE_CMD up -d
    echo "✓ All peers started"
}

function stop_peers() {
    echo "⏹️  Stopping all peers..."
    $COMPOSE_CMD down
    echo "✓ All peers stopped"
}

function show_logs() {
    if [ -z "$1" ]; then
        echo "📋 Showing logs from all peers..."
        $COMPOSE_CMD logs -f
    else
        echo "📋 Showing logs from $1..."
        $COMPOSE_CMD logs -f "$1"
    fi
}

function exec_command() {
    if [ -z "$1" ] || [ -z "$2" ]; then
        echo "Usage: ./utils.sh exec <peer> <command>"
        exit 1
    fi
    PEER=$1
    shift
    $COMPOSE_CMD exec "$PEER" "$@"
}

function show_stats() {
    echo "📊 Peer Statistics:"
    echo ""
    $COMPOSE_CMD stats --no-stream 2>/dev/null || echo "Stats not available"
    echo ""
    echo "Disk Usage:"
    du -sh data/peer* shared/peer* downloads/peer* 2>/dev/null | sort
}

function clean_data() {
    echo "🧹 Cleaning data directories..."
    rm -rf downloads/peer*/* 2>/dev/null || true
    rm -rf data/peer*/* 2>/dev/null || true
    echo "✓ Data cleaned"
}

function reset_everything() {
    echo "🔄 Resetting entire simulation..."
    stop_peers || true
    clean_data
    echo "✓ Simulation reset"
}

function list_peers() {
    echo "📋 Running Peers:"
    $COMPOSE_CMD ps --format "table {{.Names}}\t{{.Status}}\t{{.Ports}}"
}

function inspect_peer() {
    if [ -z "$1" ]; then
        echo "Usage: ./utils.sh inspect <peer-number>"
        exit 1
    fi
    PEER="peer-$1"
    echo "🔍 Inspecting $PEER..."
    echo ""
    echo "Network Info:"
    $COMPOSE_CMD exec "$PEER" ip addr show 2>/dev/null || true
    echo ""
    echo "Shared Files:"
    $COMPOSE_CMD exec "$PEER" ls -lh /shared/ 2>/dev/null || true
    echo ""
    echo "Downloaded Files:"
    $COMPOSE_CMD exec "$PEER" ls -lh /downloads/ 2>/dev/null || true
}

function stress_test() {
    echo "💪 Running stress test on all peers..."
    echo "   Each peer will run discovery for 30 seconds"
    echo ""
    
    for i in {1..20}; do
        echo "   Starting peer-$i..."
        $COMPOSE_CMD exec -d "peer-$i" kabagi discover --duration 30 || true
    done
    
    echo "✓ Stress test started on all 20 peers"
    echo "   Monitor with: ./utils.sh logs"
}

# Main script
if [ "$#" -eq 0 ]; then
    show_help
    exit 0
fi

case "$1" in
    start)
        start_peers
        ;;
    stop)
        stop_peers
        ;;
    logs)
        show_logs "$2"
        ;;
    exec)
        shift
        exec_command "$@"
        ;;
    stats)
        show_stats
        ;;
    clean)
        clean_data
        ;;
    reset)
        reset_everything
        ;;
    ps)
        list_peers
        ;;
    inspect)
        inspect_peer "$2"
        ;;
    stress)
        stress_test
        ;;
    help|--help|-h)
        show_help
        ;;
    *)
        echo "❌ Unknown command: $1"
        show_help
        exit 1
        ;;
esac
