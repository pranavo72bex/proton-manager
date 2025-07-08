package main

import (
	"archive/tar"
	"compress/gzip"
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

func (a *App) DownloadAndExtract(url string, destFolder string) (string, error) {
	resp, err := http.Get(url)
	if err != nil {
		return "", err
	}
	defer resp.Body.Close()

	// Create a temporary directory for extraction
	tmpDir, err := os.MkdirTemp("", "protonge_extract")
	if err != nil {
		return "", err
	}
	defer os.RemoveAll(tmpDir) // Clean up temp files on exit

	// Save the tar.gz to a temp file
	tmpTarGz := filepath.Join(tmpDir, "archive.tar.gz")
	out, err := os.Create(tmpTarGz)
	if err != nil {
		return "", err
	}
	if _, err := io.Copy(out, resp.Body); err != nil {
		out.Close()
		return "", err
	}
	out.Close()

	// Open the tar.gz file for extraction
	f, err := os.Open(tmpTarGz)
	if err != nil {
		return "", err
	}
	defer f.Close()
	gzr, err := gzip.NewReader(f)
	if err != nil {
		return "", err
	}
	defer gzr.Close()
	tr := tar.NewReader(gzr)

	var topLevelDir string

	for {
		header, err := tr.Next()
		if err == io.EOF {
			break
		}
		if err != nil {
			return "", err
		}

		target := filepath.Join(tmpDir, header.Name)

		// Save the top-level directory name
		if topLevelDir == "" {
			parts := strings.Split(header.Name, string(os.PathSeparator))
			if len(parts) > 0 {
				topLevelDir = parts[0]
			}
		}

		switch header.Typeflag {
		case tar.TypeDir:
			if err := os.MkdirAll(target, 0755); err != nil {
				return "", err
			}
		case tar.TypeReg:
			if err := os.MkdirAll(filepath.Dir(target), 0755); err != nil {
				return "", err
			}
			f, err := os.Create(target)
			if err != nil {
				return "", err
			}
			if _, err := io.Copy(f, tr); err != nil {
				f.Close()
				return "", err
			}
			f.Close()
		}
	}

	// Move the extracted top-level folder to destFolder
	srcPath := filepath.Join(tmpDir, topLevelDir)
	destPath := filepath.Join(destFolder, topLevelDir)
	if err := os.MkdirAll(destFolder, 0755); err != nil {
		return "", err
	}
	if err := os.Rename(srcPath, destPath); err != nil {
		// If rename fails (e.g., across filesystems), fallback to copy
		err = copyDir(srcPath, destPath)
		if err != nil {
			return "", err
		}
	}

	return destPath, nil
}

// Helper to copy a directory recursively
func copyDir(src string, dst string) error {
	return filepath.Walk(src, func(path string, info os.FileInfo, err error) error {
		if err != nil {
			return err
		}
		relPath, err := filepath.Rel(src, path)
		if err != nil {
			return err
		}
		targetPath := filepath.Join(dst, relPath)
		if info.IsDir() {
			return os.MkdirAll(targetPath, info.Mode())
		}
		srcFile, err := os.Open(path)
		if err != nil {
			return err
		}
		defer srcFile.Close()
		dstFile, err := os.Create(targetPath)
		if err != nil {
			return err
		}
		defer dstFile.Close()
		_, err = io.Copy(dstFile, srcFile)
		return err
	})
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
