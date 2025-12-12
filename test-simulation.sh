#!/bin/bash
# Test script for Kabagi simulation

set -e

COMPOSE_CMD="${COMPOSE_CMD:-podman-compose}"

echo "════════════════════════════════════════════════════════════"
echo "  🧪 KABAGI SIMULATION - TEST SUITE"
echo "════════════════════════════════════════════════════════════"
echo ""

# Check if peers are running
echo "1️⃣  Checking peer status..."
RUNNING=$($COMPOSE_CMD ps --format "{{.Names}}" 2>/dev/null | grep -c "kabagi-peer" || echo 0)

if [ "$RUNNING" -eq 0 ]; then
    echo "❌ No peers running. Run: ./start-simulation.sh"
    exit 1
fi

echo "✓ Found $RUNNING peers running"
echo ""

# Test discovery on peer-1
echo "2️⃣  Testing discovery on peer-1..."
$COMPOSE_CMD exec peer-1 kabagi discover --duration 5 > /tmp/discovery-test.log 2>&1 &
sleep 2
echo "✓ Discovery test started (PID: $!)"
echo ""

# Test peer list
echo "3️⃣  Listing all peers..."
$COMPOSE_CMD ps --format "table {{.Names}}\t{{.Status}}\t{{.Ports}}" | grep "kabagi-peer"
echo ""

# Test network connectivity
echo "4️⃣  Testing network connectivity..."
echo "   Pinging peer-2 from peer-1..."
$COMPOSE_CMD exec peer-1 ping -c 2 kabagi-peer-2 > /tmp/ping-test.log 2>&1
if [ $? -eq 0 ]; then
    echo "✓ Network connectivity verified"
else
    echo "❌ Network connectivity failed"
fi
echo ""

# Test file creation simulation
echo "5️⃣  Testing file operations..."
echo "   Creating test files in peer-1..."
for i in {1..3}; do
    TESTFILE="peer1/testfile$i.txt"
    mkdir -p shared/peer1
    echo "Test content $i - $(date)" > "shared/peer1/testfile$i.txt"
    echo "✓ Created shared/peer1/testfile$i.txt"
done
echo ""

# Show peer resources
echo "6️⃣  Peer Resource Usage..."
$COMPOSE_CMD stats --no-stream 2>/dev/null | head -10 || echo "   (stats not available in this compose version)"
echo ""

echo "════════════════════════════════════════════════════════════"
echo "  ✅ TESTS COMPLETE"
echo "════════════════════════════════════════════════════════════"
echo ""
echo "Test Results:"
echo "  • Peer Status: ✓ $RUNNING/20 running"
echo "  • Discovery: ✓ Started"
echo "  • Network: ✓ Connected"
echo "  • Files: ✓ Created"
echo ""
echo "Next: Run a full transfer test with:"
echo "  ./simulate-transfer.sh"
echo ""
