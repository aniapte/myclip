# myclip

A personal Wayland clipboard manager with history tracking and keyboard shortcut integration.

## Features

- Monitors Wayland clipboard and maintains history of copied items
- IPC via Unix socket for instant query response
- dmenu/rofi integration for keyboard shortcuts
- Systemd user service for automatic startup
- Configurable history size
- Fast and lightweight

## Requirements

- Wayland compositor with `zwlr_data_control_v1` protocol support
  - Works on: wlroots-based compositors (Sway, Hyprland, etc.), COSMIC
  - Does NOT work on: X11, sandboxed environments (Flatpak, Snap)
- `wl-copy` command (from wl-clipboard package)
- `wofi` (recommended for Wayland) or `rofi`/`dmenu` for keyboard shortcuts
- Rust toolchain (for building)

## Installation

Run the installation script:

```bash
./install.sh
```

This will:
1. Build the release binary
2. Install to `~/.local/bin/myclip`
3. Set up systemd user service
4. Enable and start the monitor service

Make sure `~/.local/bin` is in your PATH:

```bash
echo 'export PATH="$HOME/.local/bin:$PATH"' >> ~/.bashrc
# or for zsh:
echo 'export PATH="$HOME/.local/bin:$PATH"' >> ~/.zshrc
```

## Usage

### Command-line

View clipboard history:
```bash
myclip --history
```

Copy item from history:
```bash
myclip --copy 0    # Copy most recent item
myclip --copy 5    # Copy 6th item
```

dmenu-friendly output:
```bash
myclip --dmenu
```

### Keyboard Shortcuts

The recommended way to use myclip is with a keyboard shortcut that shows history in a menu selector.

**For Wayland (recommended):**
```bash
myclip --dmenu | wofi --dmenu --lines 10 | cut -d: -f1 | xargs myclip --copy
```

**For X11 or with dmenu:**
```bash
myclip --dmenu | dmenu -l 10 | cut -d: -f1 | xargs myclip --copy
```

This command:
1. Gets history in menu-friendly format
2. Shows it in wofi/dmenu (10 lines visible)
3. Extracts the selected index
4. Copies that item to clipboard

#### Setting up keyboard shortcuts

**COSMIC:**
1. Open COSMIC Settings
2. Go to Keyboard → Shortcuts (or Keyboard Shortcuts)
3. Add custom shortcut:
   - Name: "Clipboard History"
   - Command: `myclip --dmenu | wofi --dmenu --lines 10 | cut -d: -f1 | xargs myclip --copy`
   - Shortcut: Super+V (or your preference)

**GNOME:**
1. Settings → Keyboard → Keyboard Shortcuts → Custom Shortcuts
2. Add new shortcut:
   - Name: "Clipboard History"
   - Command: `myclip --dmenu | wofi --dmenu --lines 10 | cut -d: -f1 | xargs myclip --copy`
   - Shortcut: Super+V (or your preference)

**KDE Plasma:**
1. System Settings → Shortcuts → Custom Shortcuts
2. Edit → New → Global Shortcut → Command/URL
3. Trigger: Super+V
4. Action: `myclip --dmenu | wofi --dmenu --lines 10 | cut -d: -f1 | xargs myclip --copy`

**i3/Sway:**
Add to `~/.config/i3/config` or `~/.config/sway/config`:
```
bindsym $mod+v exec myclip --dmenu | wofi --dmenu --lines 10 | cut -d: -f1 | xargs myclip --copy
```

**Hyprland:**
Add to `~/.config/hypr/hyprland.conf`:
```
bind = SUPER, V, exec, myclip --dmenu | wofi --dmenu --lines 10 | cut -d: -f1 | xargs myclip --copy
```

**Alternative menu selectors:**
- **rofi**: `myclip --dmenu | rofi -dmenu -l 10 -p "Clipboard" | cut -d: -f1 | xargs myclip --copy`
- **dmenu** (X11 only): `myclip --dmenu | dmenu -l 10 | cut -d: -f1 | xargs myclip --copy`
- **fuzzel**: `myclip --dmenu | fuzzel --dmenu --lines 10 | cut -d: -f1 | xargs myclip --copy`

## Service Management

Check service status:
```bash
systemctl --user status myclip-monitor
```

View logs:
```bash
journalctl --user -u myclip-monitor -f
```

Stop service:
```bash
systemctl --user stop myclip-monitor
```

Start service:
```bash
systemctl --user start myclip-monitor
```

Restart service:
```bash
systemctl --user restart myclip-monitor
```

## Configuration

### Change history size

Edit the service file:
```bash
nano ~/.config/systemd/user/myclip-monitor.service
```

Change the `--max-history` value (keep `--quiet` flag):
```
ExecStart=%h/.local/bin/myclip --quiet --max-history 200
```

Then reload and restart:
```bash
systemctl --user daemon-reload
systemctl --user restart myclip-monitor
```

### Security: Quiet mode

The systemd service runs with `--quiet` flag to prevent logging clipboard content (including passwords) to the journal. If you run myclip manually without `--quiet`, clipboard content will be printed to stdout.

## Troubleshooting

### Service won't start

Check logs for errors:
```bash
journalctl --user -u myclip-monitor -n 50
```

Common issues:
- Binary not in `~/.local/bin` - reinstall with `./install.sh`
- Wayland compositor not running - myclip only works on Wayland
- Missing wl-clipboard - install with your package manager

### Socket connection failed

Make sure the monitor service is running:
```bash
systemctl --user status myclip-monitor
```

Check if socket exists:
```bash
ls -la /tmp/myclip.sock
```

If socket exists but connection fails, restart the service:
```bash
systemctl --user restart myclip-monitor
```

### Keyboard shortcut doesn't work

Test the command manually in a terminal first:
```bash
myclip --dmenu | dmenu -l 10 | cut -d: -f1 | xargs myclip --copy
```

Make sure dmenu or rofi is installed:
```bash
which dmenu
# or
which rofi
```

### History is empty

The monitor only tracks clipboard changes while running. Copy some text after starting the service.

Check if monitor is running:
```bash
systemctl --user status myclip-monitor
```

## Uninstallation

Run the uninstall script:

```bash
./uninstall.sh
```

This will:
1. Stop and disable the service
2. Remove the binary
3. Remove the service file
4. Clean up the socket

## How It Works

- **Monitor process**: Runs in the background, watches Wayland clipboard events
- **History storage**: In-memory, lost on restart (not persisted to disk for security)
- **IPC**: Unix socket at `/tmp/myclip.sock` for instant communication
- **Threading**: Monitor runs in main thread, IPC handler in separate thread
- **Copy mechanism**: Uses `wl-copy` to write items back to Wayland clipboard
- **Security**: Service runs with `--quiet` to prevent logging sensitive data

## Security Notes

- Clipboard history is stored **in memory only** and cleared on restart/reboot
- The systemd service uses `--quiet` flag to prevent logging clipboard content
- No clipboard data is written to disk or system logs
- History is limited to configured size (default: 100 items)
- Consider the security implications of clipboard history for sensitive data

## License

Extracted from cosmic-clipboard-manager, which is licensed under GPL-3.0.
