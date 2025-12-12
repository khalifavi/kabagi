#!/usr/bin/env python3
"""
Kabagi Simulation Orchestrator
Manages 20-peer simulation with various scenarios
"""

import subprocess
import json
import time
import os
import sys
from pathlib import Path
from dataclasses import dataclass
from typing import List, Optional
import argparse

@dataclass
class PeerConfig:
    id: int
    hostname: str
    ip: str
    port: int
    
    @property
    def container_name(self) -> str:
        return f"kabagi-peer-{self.id}"

class KabagiOrchestrator:
    def __init__(self, compose_cmd: str = "podman-compose"):
        self.compose_cmd = compose_cmd
        self.peers = [
            PeerConfig(
                id=i,
                hostname=f"kabagi-peer-{i}",
                ip=f"172.20.0.{9+i}",
                port=6880+i
            )
            for i in range(1, 21)
        ]
    
    def run_command(self, *args: str, check: bool = True) -> subprocess.CompletedProcess:
        """Run a command"""
        cmd = [self.compose_cmd] + list(args)
        return subprocess.run(cmd, check=check, capture_output=True, text=True)
    
    def exec_peer(self, peer_id: int, *args: str) -> subprocess.CompletedProcess:
        """Execute command in peer"""
        peer = self.peers[peer_id - 1]
        return self.run_command("exec", peer.container_name, *args)
    
    def start(self) -> None:
        """Start all peers"""
        print("🚀 Starting 20 peers...")
        result = self.run_command("up", "-d")
        if result.returncode == 0:
            print("✓ All peers started")
            self._wait_for_startup()
        else:
            print(f"❌ Error: {result.stderr}")
    
    def stop(self) -> None:
        """Stop all peers"""
        print("⏹️  Stopping all peers...")
        result = self.run_command("down")
        if result.returncode == 0:
            print("✓ All peers stopped")
        else:
            print(f"❌ Error: {result.stderr}")
    
    def status(self) -> None:
        """Show status of all peers"""
        print("📊 Peer Status:")
        result = self.run_command("ps", "--format", "table {{.Names}}\\t{{.Status}}")
        print(result.stdout)
    
    def logs(self, peer_id: Optional[int] = None) -> None:
        """Show logs"""
        if peer_id:
            peer = self.peers[peer_id - 1]
            print(f"📋 Logs from {peer.container_name}:")
            result = self.run_command("logs", "-f", peer.container_name)
        else:
            print("📋 Logs from all peers:")
            result = self.run_command("logs", "-f")
        print(result.stdout)
    
    def discover_peers(self, duration: int = 10) -> None:
        """Run discovery on all peers"""
        print(f"🔍 Running discovery on all peers ({duration}s)...")
        for peer in self.peers:
            result = self.run_command(
                "exec", "-d", peer.container_name,
                "kabagi", "discover", "--duration", str(duration)
            )
            if result.returncode == 0:
                print(f"  ✓ {peer.hostname}")
            else:
                print(f"  ❌ {peer.hostname}: {result.stderr}")
    
    def create_test_files(self, peer_id: int = 1, size_mb: int = 100) -> None:
        """Create test files on a peer"""
        print(f"📁 Creating test files ({size_mb}MB) on peer-{peer_id}...")
        
        commands = [
            f"mkdir -p /shared/test-data",
            f"dd if=/dev/zero of=/shared/test-data/file1.bin bs=1M count={size_mb//2} 2>/dev/null",
            f"dd if=/dev/urandom of=/shared/test-data/file2.bin bs=1M count={size_mb//2} 2>/dev/null",
            f"ls -lh /shared/test-data/"
        ]
        
        for cmd in commands:
            result = self.exec_peer(peer_id, "/bin/bash", "-c", cmd)
            if result.returncode == 0:
                print(f"  ✓ {cmd.split('/')[-1] if '/' in cmd else cmd[:30]}")
            else:
                print(f"  ❌ Error: {result.stderr}")
    
    def create_torrent(self, peer_id: int = 1) -> None:
        """Create torrent on a peer"""
        print(f"📦 Creating torrent on peer-{peer_id}...")
        result = self.exec_peer(
            peer_id, "/bin/bash", "-c",
            "cd /shared && kabagi create test-data"
        )
        if result.returncode == 0:
            print(result.stdout)
            print("✓ Torrent created")
        else:
            print(f"❌ Error: {result.stderr}")
    
    def simulate_transfer(self, seeder_id: int = 1, leecher_ids: List[int] = None) -> None:
        """Simulate a transfer scenario"""
        if leecher_ids is None:
            leecher_ids = list(range(2, 6))
        
        print(f"📤 Simulating transfer: peer-{seeder_id} → peers {leecher_ids}")
        print()
        
        # Create files on seeder
        self.create_test_files(seeder_id, 100)
        print()
        
        # Create torrent
        self.create_torrent(seeder_id)
        print()
        
        # Start serving
        print(f"🚀 Starting serve on peer-{seeder_id}...")
        result = self.exec_peer(
            seeder_id, "/bin/bash", "-c",
            "cd /shared && kabagi serve test-data.torrent.json --port 6881"
        )
        if result.returncode == 0:
            print("✓ Serve started")
        print()
        
        # Start downloads on leechers
        print(f"📥 Starting downloads on leechers...")
        for leecher_id in leecher_ids:
            print(f"  Peer {leecher_id} downloading...")
            self.exec_peer(
                leecher_id, "/bin/bash", "-c",
                "cd /data && kabagi download /shared/test-data.torrent.json --dest /downloads"
            )
        print("✓ Downloads started")
        print()
        
        # Show dashboard
        print("📊 Dashboard:")
        result = self.exec_peer(seeder_id, "kabagi", "dashboard")
        if result.returncode == 0:
            print(result.stdout)
    
    def stress_test(self, duration: int = 60) -> None:
        """Run stress test on all peers"""
        print(f"💪 Running {duration}s stress test on all peers...")
        
        for peer in self.peers:
            self.run_command(
                "exec", "-d", peer.container_name,
                "kabagi", "discover", "--duration", str(duration)
            )
        
        print(f"✓ Stress test started on 20 peers")
        print(f"  Run './utils.sh logs' to monitor")
    
    def cleanup(self) -> None:
        """Clean all data"""
        print("🧹 Cleaning all data...")
        for i in range(1, 21):
            subprocess.run(
                f"rm -rf data/peer{i}/* downloads/peer{i}/* 2>/dev/null",
                shell=True
            )
        print("✓ Cleanup complete")
    
    def _wait_for_startup(self) -> None:
        """Wait for peers to start"""
        print("⏳ Waiting for startup...")
        time.sleep(3)

def main():
    parser = argparse.ArgumentParser(
        description="Kabagi Simulation Orchestrator"
    )
    parser.add_argument(
        "command",
        choices=[
            "start", "stop", "status", "logs",
            "discover", "transfer", "stress", "cleanup",
            "create-files", "create-torrent"
        ],
        help="Command to execute"
    )
    parser.add_argument(
        "--peer", type=int, default=1,
        help="Peer ID (1-20)"
    )
    parser.add_argument(
        "--duration", type=int, default=10,
        help="Duration in seconds"
    )
    parser.add_argument(
        "--size", type=int, default=100,
        help="File size in MB"
    )
    
    args = parser.parse_args()
    
    orchestrator = KabagiOrchestrator()
    
    try:
        if args.command == "start":
            orchestrator.start()
        elif args.command == "stop":
            orchestrator.stop()
        elif args.command == "status":
            orchestrator.status()
        elif args.command == "logs":
            orchestrator.logs(args.peer if args.peer else None)
        elif args.command == "discover":
            orchestrator.discover_peers(args.duration)
        elif args.command == "transfer":
            orchestrator.simulate_transfer()
        elif args.command == "stress":
            orchestrator.stress_test(args.duration)
        elif args.command == "cleanup":
            orchestrator.cleanup()
        elif args.command == "create-files":
            orchestrator.create_test_files(args.peer, args.size)
        elif args.command == "create-torrent":
            orchestrator.create_torrent(args.peer)
    except KeyboardInterrupt:
        print("\n⚠️  Interrupted by user")
        sys.exit(1)
    except Exception as e:
        print(f"❌ Error: {e}")
        sys.exit(1)

if __name__ == "__main__":
    main()
