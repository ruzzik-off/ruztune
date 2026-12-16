# RuzTune on Linux

The Linux workflow builds x86-64 packages on Ubuntu 22.04 (glibc 2.35).
Extract the GitHub Actions artifact and choose one format.

- **Debian / Ubuntu** — run `sudo apt install ./RuzTune*.deb`, then open RuzTune from the application menu.
- **AppImage** — run `chmod +x RuzTune*.AppImage`, then `./RuzTune*.AppImage`. If FUSE 2 is unavailable, try `./RuzTune*.AppImage --appimage-extract-and-run`.
- **Portable archive** — run `tar -xzf RuzTune-linux-x86_64.tar.gz`, then `./RuzTune/run.sh`. Keep the folder writable. The launcher stores music, settings and local session data in its own `data/` directory. Keep that directory private.

The archive uses system GTK 3, WebKitGTK 4.1, Ayatana AppIndicator and GStreamer. On Ubuntu 22.04 install them with

```sh
sudo apt install libgtk-3-0 libwebkit2gtk-4.1-0 libayatana-appindicator3-1 \
  gstreamer1.0-plugins-good gstreamer1.0-plugins-bad gstreamer1.0-libav
```

The included desktop entry expects `ruztune` on PATH and an installed `ruztune` icon. For a per-user menu entry, run these commands inside the extracted folder and keep it in place.

```sh
mkdir -p ~/.local/bin
ln -s "$PWD/run.sh" ~/.local/bin/ruztune
install -Dm644 ruztune.png ~/.local/share/icons/hicolor/256x256/apps/ruztune.png
install -Dm644 ruztune.desktop ~/.local/share/applications/ruztune.desktop
```

## Desktop controls

With a session D-Bus, try `playerctl -p ruztune play-pause`, `playerctl -p ruztune next` or `playerctl -p ruztune position 10+`. Live radio has no seek bar. GNOME may need an AppIndicator extension to show the tray. Hide the main window from the tray to keep playback running. Closing it exits.

Hold H+J for one second in the player to toggle the HUD. Wayland compositors control placement and stacking. Use `GDK_BACKEND=x11 ruztune` under XWayland for explicit HUD positioning.

## Build

Install stable Rust, Node.js and the Ubuntu build dependencies listed in [the workflow](../.github/workflows/build-linux.yml). From the repository root run

```sh
npx --yes @tauri-apps/cli@2.13.0 build --ci --bundles deb,appimage
scripts/package-linux-portable.sh
```

Outputs are under `target/release/bundle/`. For a local HTTP-only run, use `target/release/ruztune --headless` and open http://127.0.0.1:8787/.
