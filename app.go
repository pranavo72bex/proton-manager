package main

import (
	"context"
	"encoding/json"
	"fmt"
	"io"
	"net/http"
	"os"
	"path/filepath"
	"strings"
)

// App struct holds the application context.
// The context is used for interacting with the Wails runtime (e.g., dialogs, events).
type App struct {
	ctx context.Context
}

type ProtonRelease struct {
	Flavor  string `json:"flavor"`
	Version string `json:"version"`
	URL     string `json:"url"`
}

func (a *App) GetProtonReleases(flavor, owner, repo string) ([]ProtonRelease, error) {
	apiURL := fmt.Sprintf("https://api.github.com/repos/%s/%s/releases", owner, repo)
	req, err := http.NewRequestWithContext(context.Background(), "GET", apiURL, nil)
	if err != nil {
		return nil, err
	}
	req.Header.Set("Accept", "application/vnd.github.v3+json")
	req.Header.Set("User-Agent", "protonmanager")

	resp, err := http.DefaultClient.Do(req)
	if err != nil {
		return nil, err
	}
	defer resp.Body.Close()

	var releases []struct {
		Name   string `json:"name"`
		Assets []struct {
			BrowserDownloadURL string `json:"browser_download_url"`
			Name               string `json:"name"`
		} `json:"assets"`
	}

	if err := json.NewDecoder(resp.Body).Decode(&releases); err != nil {
		return nil, err
	}

	var result []ProtonRelease
	for _, rel := range releases {
		for _, asset := range rel.Assets {
			// Only include Linux tar.gz assets
			if strings.HasSuffix(asset.Name, ".tar.gz") {
				result = append(result, ProtonRelease{
					Flavor:  flavor,
					Version: rel.Name,
					URL:     asset.BrowserDownloadURL,
				})
			}
		}
	}
	return result, nil
}

func (a *App) DownloadFile(url string, destFolder string) (string, error) {
	resp, err := http.Get(url)
	if err != nil {
		return "", err
	}
	defer resp.Body.Close()

	_, file := filepath.Split(url)
	destPath := filepath.Join(destFolder, file)

	if err := os.MkdirAll(destFolder, 0755); err != nil {
		return "", err
	}
	out, err := os.Create(destPath)
	if err != nil {
		return "", err
	}
	defer out.Close()

	_, err = io.Copy(out, resp.Body)
	if err != nil {
		return "", err
	}

	return destPath, nil
}

// Only export Proton GE releases for now
func (a *App) GetProtonGEReleases() ([]ProtonRelease, error) {
	return a.GetProtonReleases("GE", "GloriousEggroll", "proton-ge-custom")
}

// Example wrapper for Proton-Cachy
func (a *App) GetProtonCachyReleases() ([]ProtonRelease, error) {
	return a.GetProtonReleases("Cachy", "cachyos", "proton-cachyos")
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
