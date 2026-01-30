#!/bin/bash
# Uninstall myclip

echo "Stopping myclip monitor service..."
systemctl --user stop myclip-monitor 2>/dev/null || true

echo "Disabling service..."
systemctl --user disable myclip-monitor 2>/dev/null || true

echo "Removing service file..."
rm -f ~/.config/systemd/user/myclip-monitor.service

echo "Removing binary..."
rm -f ~/.local/bin/myclip

echo "Removing socket..."
rm -f /tmp/myclip.sock

echo "Reloading systemd..."
systemctl --user daemon-reload

echo ""
echo "✓ myclip uninstalled successfully"
