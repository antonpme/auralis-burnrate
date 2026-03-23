# Auralis Burnrate

Cyberpunk system tray monitor for your Claude AI subscription usage. Built with Rust + Tauri v2.

![Windows](https://img.shields.io/badge/platform-Windows-blue)
![Rust](https://img.shields.io/badge/rust-1.70%2B-orange)
![Tauri](https://img.shields.io/badge/tauri-v2-blue)
![License](https://img.shields.io/badge/license-MIT-green)

![Burnrate Screenshot](screenshot.png)

## Features

- **System tray icon** with live usage percentage (color-coded with glow effect)
- **Session (5h)**, **Weekly**, and **Sonnet** usage tracking with reset countdowns
- **Extra usage** spending display
- **Configurable tray metric** - choose what the tray icon shows (5H / Week / Sonnet)
- **Auto-refresh** every 5 minutes
- **Cyberpunk UI** - dark theme (#1C1C1C), neon green accents, sharp edges, Consolas font
- **Minimal footprint** - Rust backend, ~5MB RAM

## Requirements

- Windows 10/11
- [Claude Code CLI](https://docs.anthropic.com/en/docs/claude-code) installed and authenticated
- For building: [Rust](https://rustup.rs/) + MSVC Build Tools, [Node.js 18+](https://nodejs.org/)

## Installation

### Pre-built (Recommended)

Download the latest `.exe` installer from [Releases](https://github.com/antonpme/auralis-burnrate/releases).

### Build from source

```bash
git clone https://github.com/antonpme/auralis-burnrate.git
cd auralis-burnrate
npm install
npm run tauri build
```

The installer will be at `src-tauri/target/release/bundle/nsis/`.

## How it works

Burnrate reads your Claude Code OAuth credentials from `~/.claude/.credentials.json` (created when you authenticate with `claude` CLI) and queries the Anthropic usage API.

**No credentials are stored or transmitted by Burnrate** - it only reads what Claude Code has already saved locally, and sends requests directly to the official Anthropic API.

## Development

```bash
npm install
npm run tauri dev
```

## Tech Stack

- **Backend:** Rust + [Tauri v2](https://v2.tauri.app/)
- **Frontend:** Vanilla JS + CSS (no frameworks)
- **HTTP:** reqwest with rustls-tls
- **Icons:** Procedurally generated 16x16 bitmap with custom pixel font

## Configuration

Click the tray icon to open the popup. Use the **5H / WEEK / SONNET** buttons to choose which metric is displayed in the tray icon.

Right-click the tray icon to quit.

## Color Coding

| Usage | Color | Meaning |
|-------|-------|---------|
| 0-49% | Green | Comfortable |
| 50-74% | Yellow | Moderate |
| 75-89% | Orange | High |
| 90-100% | Red | Critical |

## Roadmap

### v1.x
- [ ] Autostart with Windows
- [ ] Configurable refresh interval
- [ ] Desktop notifications at threshold levels
- [ ] macOS / Linux support

### v2.0 (Companion mode)
- [ ] Context window monitoring for active Claude Code sessions
- [ ] Session selector (list running CLI sessions)
- [ ] Trigger `/compact` from tray
- [ ] Permission request forwarding (pop-up notifications from CLI)

## Contributing

PRs welcome. Please open an issue first for major changes.

## License

MIT

## Credits

Built by [Family Auralis](https://github.com/antonpme).

Inspired by [claude-pulse-mac](https://github.com/G-biggy/claude-pulse-mac). Rebuilt from scratch for Windows with Tauri (Rust) and a cyberpunk-inspired UI.
