#!/bin/bash
# Simulation startup script for Kabagi with 20 peers

set -e

echo "════════════════════════════════════════════════════════════"
echo "  🚀 KABAGI SIMULATION - 20 PEERS"
echo "════════════════════════════════════════════════════════════"
echo ""

COMPOSE_CMD="${COMPOSE_CMD:-podman-compose}"
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

# Check if podman-compose is available
if ! command -v $COMPOSE_CMD &> /dev/null; then
    echo "❌ Error: podman-compose not found"
    echo "Install with: pip3 install podman-compose"
    exit 1
fi

# Create directories
echo "📁 Creating data directories..."
for i in {1..20}; do
    mkdir -p "$SCRIPT_DIR/data/peer$i"
    mkdir -p "$SCRIPT_DIR/shared/peer$i"
    mkdir -p "$SCRIPT_DIR/downloads/peer$i"
done

echo "✓ Directories created"
echo ""

# Build image
echo "🔨 Building Kabagi Docker image..."
if [ "$1" = "--rebuild" ]; then
    $COMPOSE_CMD build --no-cache
else
    $COMPOSE_CMD build
fi
echo "✓ Build complete"
echo ""

# Start containers
echo "▶️  Starting 20 peers..."
$COMPOSE_CMD up -d

echo "✓ All 20 peers started!"
echo ""

# Wait for startup
echo "⏳ Waiting for peers to initialize (5 seconds)..."
sleep 5

# Show status
echo ""
echo "════════════════════════════════════════════════════════════"
echo "  📊 SIMULATION STATUS"
echo "════════════════════════════════════════════════════════════"
echo ""

RUNNING=$($COMPOSE_CMD ps --format "{{.Names}}" 2>/dev/null | grep -c "kabagi-peer" || echo 0)
echo "✓ Running peers: $RUNNING/20"
echo ""

echo "Network Configuration:"
echo "  • Network: kabagi-network (172.20.0.0/16)"
echo "  • Gateway: 172.20.0.1"
echo ""

echo "Peer Port Mapping:"
echo "  • Peer 1:  localhost:6881 → container:6881"
echo "  • Peer 2:  localhost:6882 → container:6881"
echo "  • Peer 3:  localhost:6883 → container:6881"
echo "  • ... (6881-6900 for peers 1-20)"
echo ""

echo "Data Directories:"
echo "  • Shared files: ./shared/peer{1..20}/"
echo "  • Downloads:    ./downloads/peer{1..20}/"
echo "  • Data:         ./data/peer{1..20}/"
echo ""

echo "════════════════════════════════════════════════════════════"
echo "  📌 NEXT STEPS"
echo "════════════════════════════════════════════════════════════"
echo ""
echo "1. View peer logs:"
echo "   $COMPOSE_CMD logs -f peer-1"
echo ""
echo "2. Execute command in peer:"
echo "   $COMPOSE_CMD exec peer-1 kabagi discover"
echo ""
echo "3. Stop all peers:"
echo "   $COMPOSE_CMD down"
echo ""
echo "4. Monitor network:"
echo "   $COMPOSE_CMD stats"
echo ""
echo "════════════════════════════════════════════════════════════"
