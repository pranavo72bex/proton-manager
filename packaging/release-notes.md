## Download Proton Manager @VERSION@

| Your computer | Download |
|---|---|
| 🐧 Ubuntu, Debian, Linux Mint | [**Download .deb**](@URL@/proton-manager_@VERSION@-1_amd64.deb) |
| 🐧 Fedora, openSUSE | [**Download .rpm**](@URL@/proton-manager-@VERSION@-1.x86_64.rpm) |
| 🐧 Arch Linux, CachyOS, Manjaro | [**Download pacman package**](@URL@/proton-manager-@VERSION@-1-x86_64.pkg.tar.zst) |
| 🐧 Any other Linux, Steam Deck | [**Download AppImage**](@URL@/Proton_Manager-@VERSION@-x86_64.AppImage) |
| 🎮 Decky Loader, in addition to the app | [**Download plugin**](@URL@/Proton_Manager-@VERSION@-decky.zip) |

<details>
<summary><strong>Linux on ARM</strong></summary>

| Your computer | Download |
|---|---|
| 🐧 Ubuntu, Debian on ARM | [**.deb**](@URL@/proton-manager_@VERSION@-1_arm64.deb) |
| 🐧 Fedora, openSUSE on ARM | [**.rpm**](@URL@/proton-manager-@VERSION@-1.aarch64.rpm) |
| 🐧 Arch Linux on ARM | [**pacman package**](@URL@/proton-manager-@VERSION@-1-aarch64.pkg.tar.zst) |
| 🐧 Any other Linux on ARM | [**AppImage**](@URL@/Proton_Manager-@VERSION@-aarch64.AppImage) |

</details>

## Open it the first time

- **.deb:** `sudo apt install ./proton-manager_*.deb`
- **.rpm:** `sudo dnf install ./proton-manager-*.rpm`, or on openSUSE `sudo zypper install --allow-unsigned-rpm ./proton-manager-*.rpm`
- **pacman package:** `sudo pacman -U proton-manager-*.pkg.tar.zst`
- **AppImage:** right-click the file, open **Properties › Permissions** and allow it to run as a program.
- **Decky plugin:** turn on the developer mode in Decky's settings, then choose **Developer › Install Plugin from ZIP File**.

Needs Ubuntu 22.04, Debian 12, or any system with glibc 2.35 or newer.

## What’s new

- **Rewritten in Blood:** the same app in a smaller download. Your settings, profiles and backups stay.
- **No GitHub token:** Settings no longer has a field for one, and an old one is not used.
- **Safer prefixes:** backup, reset and restore now handle a prefix that is a link to another folder without harming that folder.
- **Decky plugin:** it no longer waits for the AppImage to clean up after each command.
- **Less memory:** about 120 MB instead of 155 MB with a known AMD, NVIDIA or Intel graphics driver.
- **Faster with large libraries:** launch options are read once, and the OptiScaler download is kept for the next game.
- **Small screens:** the **Save** button stays in view when the window is low.
- **New icon.**

<details>
<summary><strong>Check your download</strong></summary>

With `SHA256SUMS` in the same folder: `sha256sum --ignore-missing -c SHA256SUMS`. The [README](https://github.com/pranavo72bex/proton-manager#build) shows how to check its signature.

</details>
