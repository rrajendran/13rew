# 13rew ☕️

A modern, native-feeling GUI for Homebrew — fast, safe, and developer-friendly.

![macOS](https://img.shields.io/badge/macOS-12%2B-blue)
![Tauri](https://img.shields.io/badge/Tauri-2-orange)
![Rust](https://img.shields.io/badge/Rust-1.90%2B-red)
![License](https://img.shields.io/badge/license-MIT-green)

## ✨ Features

- 🎯 **Visual Package Management** - Install, uninstall, upgrade packages with a click
- 📊 **Real-time Dashboard** - System stats and quick actions at a glance
- 🔍 **Package Discovery** - Search Homebrew's entire registry instantly
- ⬆️ **Safe Upgrade Flows** - Preview changes before running commands
- 📝 **Command History** - Track all operations with detailed logs
- 🎨 **Three Beautiful Themes** - Night Drive, Overdrive, Steady Cruise
- 🔒 **Security First** - No passwords, always confirm destructive actions
- ⚡ **Native Performance** - macOS-native UI, fast and responsive
- 🎛️ **Sidebar Toggle** - Positioned in titlebar, just like native macOS apps

## 🚀 Quick Start

### Prerequisites

- macOS 12 (Monterey) or later
- Homebrew installed

To **build from source** you also need Node.js 22+, Rust (stable, 1.90+) and the Xcode Command Line Tools.

### Installation

```bash
# Clone or download this repository
cd 13rew

# Install dependencies
npm install

# Run in development mode (hot reload is not needed: the UI is plain files)
npm run dev
```

Tip: `REW13_DATA_DIR=/tmp/13rew-dev npm run dev` runs a debug build against throwaway settings.

### Build for Distribution

```bash
npm run build
```

Creates the app and a DMG in `src-tauri/target/release/bundle/` (≈ 6 MB). Releases are built, signed and
published by GitHub Actions — see [docs/RELEASING.md](docs/RELEASING.md).

## 🎨 Themes

Choose from three carefully crafted themes:

### Night Drive (Default)
High-performance dark mode inspired by sports car dashboards. Perfect for long coding sessions.

### Overdrive  
High-energy dark theme with electric purple and cyan accents. For bold interfaces.

### Steady Cruise
Professional light mode for productivity. Clear, calm, and focused.

**Switch themes:** Settings → Theme dropdown

## 📖 Documentation

- **[Architecture](ARCHITECTURE.md)** - How the app is built (Tauri, Rust backend, IPC, security)
- **[Contributing](CONTRIBUTING.md)** - Setup, tests, Git workflow
- **[Releasing](docs/RELEASING.md)** - Release process, secrets, auto-update, recovery
- **[Electron → Tauri migration](docs/migration/)** - Assessment, API mapping, report

## 🎯 Key Features Explained

### Dashboard
Real-time Homebrew statistics with formulae count, cask count, outdated packages, and quick actions for common tasks.

### Package Management
- **Installed**: Browse and search all installed packages
- **Outdated**: See what needs updating with version comparison
- **Install**: Search and install from Homebrew's registry

### Sidebar with Titlebar Toggle
The sidebar toggle button is positioned **inside the titlebar**, right next to macOS traffic lights - just like native macOS apps. Click to collapse/expand with smooth animation.

### Activity Logs
Chronological history of all operations with success/failure indicators and detailed error messages when needed.

### Settings
Configure Homebrew path, enable auto-updates, toggle notifications, choose themes, and set safe mode preferences.

## 🏗️ Tech Stack

- **Tauri 2** - Desktop app framework (system WebKit, no bundled browser)
- **Rust** - Backend: runs `brew`, settings, tray, updates
- **Vanilla JavaScript** - No framework overhead
- **JSON settings file** - `~/Library/Application Support/13rew/config.json`
- **Native macOS styling** - Feels like a native app

## 🔒 Security

- The UI can only call a fixed list of app commands (Tauri capabilities); no file-system or shell access from the UI
- `brew` is spawned directly (never through a shell); package names and arguments are validated
- Strict content-security policy, no remote scripts
- Update bundles are signed; unsigned or tampered updates are rejected
- No password prompts or storage
- User confirmation for destructive actions

## 🎯 Target Users

- Developers managing many tools
- Power users who prefer GUI + terminal hybrid
- Beginners learning Homebrew safely

## 📦 Building & Distribution

Push a version tag and GitHub Actions builds a universal (Apple Silicon + Intel) app, signs the update
bundle, and publishes a GitHub Release. Installed apps update themselves (Settings → About).
Code signing / notarization are optional and enabled by adding Apple secrets.

See [docs/RELEASING.md](docs/RELEASING.md).

## 🐛 Troubleshooting

### "Homebrew not found at: …"

This means Homebrew is not found at the expected location. The app now auto-detects brew on startup!

**Find your brew location:**
```bash
which brew
```

**Common locations:**
- Apple Silicon Mac: `/opt/homebrew/bin/brew`
- Intel Mac: `/usr/local/bin/brew`
- Homebrew not installed? Install from [brew.sh](https://brew.sh/)

**If auto-detection fails:**
1. Launch the app
2. Go to Settings (ignore any errors)
3. Update "Brew Binary Path" with your actual path
4. Refresh the app

### Can't find Homebrew?
Update the brew path in Settings:
- Apple Silicon: `/opt/homebrew/bin/brew`
- Intel Mac: `/usr/local/bin/brew`
- Run `which brew` to find your exact path

### Build from source fails?
Check the toolchain:
```bash
rustc --version   # 1.90+
node --version    # 22+
xcode-select -p   # Command Line Tools installed
```

### App opens only in the menu bar?
"Background Mode" is on. Use the tray menu → **Open 13rew**, or turn Background Mode off there.

### Update failed?
Download the previous or latest installer from the [Releases](https://github.com/rrajendran/13rew/releases) page — your settings are kept.
See the recovery steps in [docs/RELEASING.md](docs/RELEASING.md).

## 🤝 Contributing

Contributions are welcome! Please:

1. Fork the repository
2. Create a feature branch
3. Make your changes
4. Test thoroughly
5. Submit a pull request

See [CONTRIBUTING.md](CONTRIBUTING.md) for setup, tests and the Git workflow, and [ARCHITECTURE.md](ARCHITECTURE.md) for design.

## 📝 License

MIT License - see package.json for details

## 🎉 Acknowledgments

- Built with [Tauri](https://tauri.app/)
- Inspired by macOS native utilities
- Powered by [Homebrew](https://brew.sh/)

---

**Version:** see [Releases](https://github.com/rrajendran/13rew/releases)  
**Platform:** macOS 12+

Made with ☕️ for the developer community
