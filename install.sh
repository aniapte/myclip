#!/bin/bash
# Build and install myclip for personal use

set -e

echo "Building myclip..."
cargo build --release

echo "Installing binary to ~/.local/bin..."
mkdir -p ~/.local/bin
cp target/release/myclip ~/.local/bin/
chmod +x ~/.local/bin/myclip

echo "Installing systemd service..."
mkdir -p ~/.config/systemd/user
cp myclip-monitor.service ~/.config/systemd/user/

echo "Enabling and starting service..."
systemctl --user daemon-reload
systemctl --user enable myclip-monitor
systemctl --user start myclip-monitor

echo ""
echo "✓ myclip installed successfully"
echo "✓ Monitor service started"
echo ""
echo "Check status: systemctl --user status myclip-monitor"
echo "View history: myclip --history"
echo ""
echo "For keyboard shortcut, add to your WM/DE config:"
echo "  Wayland: myclip --dmenu | wofi --dmenu --lines 10 | cut -d: -f1 | xargs myclip --copy"
echo "  X11:     myclip --dmenu | dmenu -l 10 | cut -d: -f1 | xargs myclip --copy"
echo ""
echo "Note: Make sure ~/.local/bin is in your PATH"
