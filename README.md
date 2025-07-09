# Proton Manager

Proton Manager is a Linux-only desktop application for managing [Steam Proton](https://github.com/ValveSoftware/Proton) versions. Built with [Wails](https://wails.io/) (Go + modern frontend), it provides a simple interface to view, install, and manage different Proton versions for your Steam games.

## Features

- **Linux-only:** Designed specifically for Linux users.
- **Steam Proton Management:**  
  - List installed Proton versions  
  - Download and install new Proton versions  
  - Remove or update existing Proton versions  
  - Set default Proton version for Steam
- **Modern UI:** Fast, responsive desktop experience.

## Getting Started

### Prerequisites

- **Linux** (tested on Ubuntu, Fedora, Arch)
- [Go](https://golang.org/dl/) 1.21+ (recommended: Go 1.23.3+)
- [Node.js](https://nodejs.org/) 15+ (Node 22+ recommended)
- [npm](https://www.npmjs.com/) (latest recommended)
- [Wails CLI](https://wails.io/docs/gettingstarted/installation/)
- Steam installed on your system

### Installation

1. **Clone the repository:**
    ```bash
    git clone https://github.com/yourusername/protonmanger.git
    cd protonmanger
    ```

2. **Install frontend dependencies:**
    ```bash
    cd frontend
    npm install
    cd ..
    ```

3. **Run the app in development mode:**
    ```bash
    wails dev
    ```

4. **Build the app for production:**
    ```bash
    wails build
    ```

## Project Structure

```
protonmanger/
├── app.go         # Go backend logic
├── main.go        # App entry point
├── wails.json     # Wails project config
├── frontend/      # Frontend source code
│   ├── src/
│   ├── index.html
│   └── ...
├── build/         # Build output
├── go.mod
├── go.sum
└── README.md
```

## Customization

- Edit Go backend logic in `app.go`.
- Customize the frontend in the `frontend/` directory.

## License


# 🚀 ProtonManager Feature Roadmap

## 🎮 Compatibility Tool Management

- [ ] Proton-GE (GE-Proton) for Steam
- [ ] Wine-GE for Lutris
- [ ] Luxtorpeda (native Linux games)
- [ ] Boxtron (DOSBox games)
- [ ] SteamTinkerLaunch (custom launch options)
- [ ] Proton-CachyOS (v2.12+)
- [ ] proton-ge-rtsp and WineZGUI (v2.11+)
- [ ] Roberta, Kron4ek's Vanilla Wine, NorthstarProton

## 🎮 Multi-Launcher Support

- [ ] Steam
- [ ] Lutris
- [ ] Heroic Games Launcher
- [ ] Others

## 🧩 Game-Specific Compatibility Selection

- [ ] Assign different tools per game
- [ ] See ProtonDB ratings, anti-cheat status, and Steam Deck compatibility

## ℹ️ Game Information Display

- [ ] Double-click a tool to see:
    - [ ] Which games use it
    - [ ] Installed games & assigned Proton versions

## 🎯 Steam Shortcut Editor

- [ ] Customize launch options within Steam

## 🔄 Batch Update & Migration

- [ ] Batch update games to new Proton versions
- [ ] Migrate from older Proton-GE builds
- [ ] Steam must be closed during updates

## 🎮 Steam Deck Optimization

- [ ] Gamepad support and Steam Deck UI theme (v2.12+)
- [ ] Add as non-Steam game to use in Gaming Mode

## 🧩 Installation Options

- [ ] Flatpak (Flathub)
- [ ] AppImage (make executable)
- [ ] AUR / other distro repos
- [ ] No root required (e.g., for SteamTinkerLaunch)

## 🌍 Translation Support

- [ ] Multi-language support (e.g., German, Finnish, Spanish)
- [ ] Translations via Weblate
- [ ] Qt Linguist for local editing

## 🎨 Theme Customization

- [ ] Manage color themes
- [ ] Dark, big-button Deck theme (v2.12+)

## 🔧 Regular Updates & Fixes

- [ ] Frequent bug fixes and feature additions
- [ ] Updates for tools like DXVK-Async and NorthstarProton

## 🌐 Community-Driven

- [ ] Open-source with GitHub contributions (issues, PRs, translations)

## 🧠 User-Friendly

- [ ] No manual file management
- [ ] Automates tool updates (e.g., SteamTinkerLaunch)

## ⚙️ Custom Install Support

- [ ] GitHub/GitLab token config
- [ ] Extract icons from AppImages

## 🚫 No Auto-Update

- [ ] Users manually check for tool updates


