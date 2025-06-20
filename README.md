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

MIT

---

*Built for Linux