package main

import (
	"context"
)

// App struct holds the application context.
// The context is used for interacting with the Wails runtime (e.g., dialogs, events).
type App struct {
	ctx context.Context
}

// GetInstalledProtonVersions returns a list of installed Proton versions.
// In a real app, this would scan the filesystem or a config file.
func (a *App) GetInstalledProtonVersions() []string {
	return []string{"Proton 8.0"}
}

// GetAvailableProtonVersions returns a list of available Proton versions.
// In a real app, this might fetch from the internet or a local cache.
func (a *App) GetAvailableProtonVersions() []string {
	return []string{"Proton 7.0", "Proton 10.0", "Proton 9.0"}
}

// NewApp creates and returns a new App instance.
func NewApp() *App {
	return &App{}
}

// startup is a special Wails lifecycle method called when the app starts.
// It saves the context so you can use Wails runtime features later.
func (a *App) startup(ctx context.Context) {
	a.ctx = ctx
}
