# Kabagi Simulation - 20 Peer Network

Complete Podman-based simulation environment for testing Kabagi in a 20-peer LAN network.

## Overview

This simulation setup allows you to:
- ✅ Run 20 independent Kabagi peers
- ✅ Test peer discovery across all nodes
- ✅ Simulate multi-peer file transfers
- ✅ Verify BitTorrent protocol with large peer counts
- ✅ Monitor real-time transfer statistics
- ✅ Stress test the network

## Prerequisites

### Install Podman & Podman Compose

**Ubuntu/Debian:**
```bash
sudo apt-get install podman podman-compose
```

**macOS (with Homebrew):**
```bash
brew install podman podman-compose
```

**Fedora/RHEL:**
```bash
sudo dnf install podman podman-compose
```

**Windows (WSL2):**
```bash
# Inside WSL2
sudo apt-get install podman podman-compose
```

### Verify Installation

```bash
podman --version
podman-compose --version
```

### System Requirements

- **CPU:** 4+ cores recommended
- **RAM:** 8GB+ (can run with less, but slower)
- **Disk:** 20GB free space for containers and test data
- **Network:** Docker/Podman bridge networking

## Quick Start

### 1. Start the Simulation

```bash
./start-simulation.sh
```

This will:
- ✓ Create data directories for all 20 peers
- ✓ Build Kabagi Docker image
- ✓ Start all 20 containers
- ✓ Set up isolated network (172.20.0.0/16)

### 2. Run Tests

```bash
./test-simulation.sh
```

Verifies:
- ✓ All 20 peers running
- ✓ Network connectivity
- ✓ File operations
- ✓ Discovery mechanism

### 3. Simulate Transfer

```bash
./simulate-transfer.sh
```

Simulates:
- ✓ Create 100MB test files
- ✓ Generate torrent metadata
- ✓ Serve from peer-1 (seeder)
- ✓ Download on peers 2-5 (leechers)
- ✓ Verify integrity

## Detailed Usage

### Utility Scripts

**Start/Stop:**
```bash
./utils.sh start           # Start all peers
./utils.sh stop            # Stop all peers
./utils.sh reset           # Stop and clean everything
```

**Monitoring:**
```bash
./utils.sh ps              # List running peers
./utils.sh logs            # Show all logs
./utils.sh logs peer-1     # Show logs from peer-1
./utils.sh stats           # Show resource usage
./utils.sh inspect 1       # Inspect peer-1
```

**Operations:**
```bash
./utils.sh exec peer-1 kabagi discover      # Run discovery on peer-1
./utils.sh clean           # Clean all data
./utils.sh stress          # Stress test all peers
```

### Python Orchestrator

For advanced scenarios:

```bash
# Start simulation
./orchestrator.py start

# Run discovery on all peers
./orchestrator.py discover --duration 10

# Simulate complete transfer scenario
./orchestrator.py transfer

# Stress test for 60 seconds
./orchestrator.py stress --duration 60

# Create test files (100MB)
./orchestrator.py create-files --peer 1 --size 100

# Create torrent
./orchestrator.py create-torrent --peer 1
```

### Manual Commands via Docker Compose

```bash
# Start all containers
podman-compose up -d

# Stop all containers
podman-compose down

# View logs
podman-compose logs -f peer-1

# Execute command in container
podman-compose exec peer-1 kabagi discover

# Show statistics
podman-compose stats

# List containers
podman-compose ps
```

## Network Architecture

### Topology

```
┌─────────────────────────────────────────┐
│      Podman Bridge Network              │
│       172.20.0.0/16                     │
│  ┌───────────────────────────────────┐  │
│  │  20 Independent Peers             │  │
│  │  ├─ peer-1  (172.20.0.10:6881)   │  │
│  │  ├─ peer-2  (172.20.0.11:6881)   │  │
│  │  ├─ peer-3  (172.20.0.12:6881)   │  │
│  │  ├─ ...                           │  │
│  │  └─ peer-20 (172.20.0.30:6881)   │  │
│  └───────────────────────────────────┘  │
│                                         │
│  All peers can discover each other     │
│  via mDNS on the same network          │
└─────────────────────────────────────────┘
```

### Port Mapping

Each peer exposes two ports:

| Component | Container | Host |
|-----------|-----------|------|
| peer-1 | 6881 | 6881 |
| peer-2 | 6881 | 6882 |
| peer-3 | 6881 | 6883 |
| ... | ... | ... |
| peer-20 | 6881 | 6900 |

**Access from host:**
```bash
# Peer 1
localhost:6881

# Peer 5
localhost:6885

# Peer 20
localhost:6900
```

## Directory Structure

```
kabagi/
├── shared/
│   ├── peer1/          # Files to share from peer-1
│   ├── peer2/          # Files to share from peer-2
│   └── ...
├── downloads/
│   ├── peer1/          # Downloaded files for peer-1
│   ├── peer2/          # Downloaded files for peer-2
│   └── ...
├── data/
│   ├── peer1/          # Peer-1 data/metadata
│   ├── peer2/          # Peer-2 data/metadata
│   └── ...
├── compose.yaml        # Podman Compose configuration
├── Dockerfile          # Kabagi image definition
├── start-simulation.sh  # Startup script
├── test-simulation.sh   # Test suite
├── simulate-transfer.sh # Transfer simulation
├── utils.sh            # Utility commands
└── orchestrator.py     # Python orchestration tool
```

## Example Scenarios

### Scenario 1: Basic Peer Discovery

```bash
# Start simulation
./start-simulation.sh

# Run discovery on peer-1
./utils.sh exec peer-1 kabagi discover --duration 5

# View results
./utils.sh logs peer-1 | grep "Found"
```

### Scenario 2: File Transfer (1 Seeder → 5 Leechers)

```bash
# Start simulation
./start-simulation.sh

# Simulate transfer
./simulate-transfer.sh

# Monitor peer-1 (seeder)
./utils.sh logs peer-1

# Check download progress
./utils.sh logs peer-2
./utils.sh logs peer-3
```

### Scenario 3: Stress Test (All Peers)

```bash
# Start simulation
./start-simulation.sh

# Run stress test
./utils.sh stress

# Monitor in another terminal
./utils.sh logs

# After 60 seconds, check results
./utils.sh stats
```

### Scenario 4: Custom Transfer

```bash
# Start simulation
./start-simulation.sh

# Create test files on peer-1
./orchestrator.py create-files --peer 1 --size 500

# Create torrent
./orchestrator.py create-torrent --peer 1

# Manually transfer to other peers
./utils.sh exec peer-5 kabagi download /shared/test-data.torrent.json --dest /downloads

# Verify on peer-5
./utils.sh exec peer-5 kabagi verify /shared/test-data.torrent.json --path /downloads
```

## Monitoring & Diagnostics

### View Real-time Logs

```bash
# All peers
./utils.sh logs

# Single peer
./utils.sh logs peer-1

# Filter by keyword
./utils.sh logs peer-1 | grep "Verified"
```

### Check Network Connectivity

```bash
# From peer-1 to peer-10
./utils.sh exec peer-1 ping -c 3 kabagi-peer-10

# DNS resolution
./utils.sh exec peer-1 nslookup kabagi-peer-10
```

### Monitor Resource Usage

```bash
./utils.sh stats
```

Output shows:
- CPU usage per container
- Memory usage
- Network I/O
- Disk usage

### Inspect Peer Details

```bash
./utils.sh inspect 1
```

Shows:
- Network interfaces
- Shared files
- Downloaded files
- Stored data

## Troubleshooting

### Issue: "podman-compose not found"

**Solution:**
```bash
pip3 install podman-compose
# or
pip install podman-compose
```

### Issue: Peers can't communicate

**Solution:**
```bash
# Check network
podman network ls

# Inspect network
podman network inspect kabagi_kabagi-network

# Rebuild network
./utils.sh reset
./start-simulation.sh
```

### Issue: Out of disk space

**Solution:**
```bash
# Clean up data
./utils.sh clean

# Remove containers
./utils.sh stop

# Remove Docker images
podman image prune -a
```

### Issue: High memory usage

**Solution:**
```bash
# Stop simulation
./utils.sh stop

# Clean everything
./utils.sh reset

# Start with fewer peers (modify compose.yaml)
```

### Issue: Slow performance

**Solution:**
- Reduce number of peers in `compose.yaml`
- Increase system resources
- Use SSD for better I/O
- Check `./utils.sh stats` for bottlenecks

## Performance Tuning

### Increase System File Limits

```bash
# Check current limit
ulimit -n

# Increase (temporary)
ulimit -n 4096

# Increase (permanent - add to ~/.bashrc)
echo "ulimit -n 4096" >> ~/.bashrc
```

### Enable Podman Resource Limits

Edit `compose.yaml` to add:

```yaml
services:
  peer-1:
    # ... existing config ...
    deploy:
      resources:
        limits:
          cpus: '0.5'
          memory: 512M
        reservations:
          cpus: '0.25'
          memory: 256M
```

### Network Optimization

```bash
# Check bridge MTU
podman network inspect kabagi_kabagi-network | grep MTU

# For better performance, increase MTU if possible
```

## Testing Checklist

- [ ] All 20 peers start successfully
- [ ] Network connectivity verified (ping between peers)
- [ ] Peer discovery works (peers find each other)
- [ ] File sharing works (create/serve/download)
- [ ] Hash verification works (all pieces valid)
- [ ] Dashboard displays correctly
- [ ] CLI commands execute without errors
- [ ] Logs show expected operations
- [ ] Cleanup removes all data properly

## Advanced Topics

### Custom Test Scenarios

Modify `simulate-transfer.sh` to create custom scenarios:

```bash
# Example: Transfer 1GB file
for i in {1..10}; do
    dd if=/dev/zero of=shared/peer1/file-$i.bin bs=1M count=100
done
```

### Multi-Network Testing

Create multiple networks to test inter-network communication:

```bash
# Edit compose.yaml to create multiple networks
# See podman-compose documentation
```

### Performance Benchmarking

```bash
# Measure transfer speed
time ./orchestrator.py transfer

# Measure discovery time
time ./utils.sh exec peer-1 kabagi discover
```

## Cleanup

### Stop All Peers

```bash
./utils.sh stop
```

### Clean All Data

```bash
./utils.sh clean
```

### Complete Reset

```bash
./utils.sh reset
```

### Remove Images

```bash
podman image rm kabagi:latest
```

## Logs & Debugging

### Enable Debug Logging

Set environment variable:

```bash
RUST_LOG=debug ./utils.sh start
```

### Export Logs

```bash
./utils.sh logs > simulation.log 2>&1
```

### Check Container Errors

```bash
podman-compose logs --tail 100 peer-1
```

## Performance Benchmarks

Expected performance on a modern system:

| Metric | Value |
|--------|-------|
| Startup time (20 peers) | 10-15 seconds |
| Discovery time | 5-10 seconds |
| File transfer speed | 50-100 MB/s |
| Hash verification | 100-200 MB/s |
| Memory per peer | 50-100 MB |
| Total memory (20 peers) | 1.5-2 GB |

## Next Steps

1. **Start simulation:** `./start-simulation.sh`
2. **Run tests:** `./test-simulation.sh`
3. **Simulate transfer:** `./simulate-transfer.sh`
4. **Monitor logs:** `./utils.sh logs`
5. **Stop simulation:** `./utils.sh stop`

## Support

For issues or questions:
1. Check logs: `./utils.sh logs`
2. Check network: `./utils.sh ps`
3. Check resources: `./utils.sh stats`
4. Reset and retry: `./utils.sh reset`

---

**Status:** ✅ Ready to simulate 20-peer Kabagi network
**Build:** Complete with Dockerfile and compose.yaml
**Scripts:** 5 helper scripts + Python orchestrator
**Documentation:** Comprehensive
