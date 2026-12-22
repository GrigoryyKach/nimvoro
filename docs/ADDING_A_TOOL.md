# Adding a tool to NIMVORO

The launcher knows nothing about the tools in advance. Everything it shows and installs comes from three places:

1. `catalog.json` in this repository: the list of tool repositories.
2. `nimvoro.json` in the root of the tool's repository: description, icon, screenshots, exe name, translations.
3. The tool's latest GitHub Release: the version (`tag_name`) and the zip to install.

To add a tool you do not need to rebuild the launcher: follow the steps below and add a line to `catalog.json`.

## 1. The manifest `nimvoro.json`

Put it in the root of the tool's repository, on the `main` branch. Base fields are in English; translations go into `i18n`.

```json
{
  "schema": 1,
  "id": "random-wheel",
  "name": "Random Wheel",
  "tagline": "A wheel of fortune for giveaways",
  "description": "A paragraph or two about what it is and why you need it.",
  "features": [
    { "title": "Wheel and list", "text": "Two ways to pick a winner." }
  ],
  "category": "Games",
  "accent": ["#4f6bff", "#8a5bff"],
  "icon": "assets/icon.png",
  "screenshots": ["assets/screenshots/1.png", "assets/screenshots/2.png"],
  "exe": "RandomWheel.exe",
  "asset": "RandomWheel-win-x64.zip",
  "requirements": ["Windows 10/11 x64"],
  "platforms": ["windows", "linux", "macos"],
  "macos": {
    "asset": "RandomWheel-macos-arm64.tar.gz",
    "exe": "Random Wheel.app",
    "requirements": ["macOS · Apple Silicon"]
  },
  "linux": {
    "asset": "RandomWheel-linux-x64.tar.gz",
    "exe": "random-wheel",
    "requirements": ["Linux x86_64 (X11 or Wayland)"]
  },
  "settingsDir": "%APPDATA%\\Random Wheel",
  "i18n": {
    "ru": {
      "tagline": "Колесо фортуны для розыгрышей",
      "description": "Абзац-два о том, что это и зачем.",
      "features": [{ "title": "Колесо и список", "text": "Два режима выбора победителя." }],
      "category": "Игры",
      "requirements": ["Windows 10/11 x64"],
      "linux": { "requirements": ["Linux x86_64 (X11 или Wayland)"] }
    },
    "uk": {
      "tagline": "Колесо фортуни для розіграшів",
      "description": "Абзац-два про те, що це і навіщо.",
      "features": [{ "title": "Колесо і список", "text": "Два режими вибору переможця." }],
      "category": "Ігри",
      "requirements": ["Windows 10/11 x64"],
      "linux": { "requirements": ["Linux x86_64 (X11 або Wayland)"] }
    }
  }
}
```

| Field | Required | What it is |
|---|---|---|
| `schema` | yes | Format version, currently `1` |
| `id` | yes | Unique id, equal to the `id` in `catalog.json`; a tool uses it to call `NIMVORO.exe --update <id>` |
| `name`, `tagline` | yes | Card title and subtitle |
| `description`, `features` | yes | Text in the popup |
| `category` | no | Short label shown as a badge. It is display-only: the launcher never groups or filters by it |
| `accent` | no | Two hex colours `["#dark", "#light"]` (dark theme, light theme). The launcher draws them as the 2 px rule under the tool's name, read live from the manifest, so a new tool needs no launcher rebuild. Without it the launcher falls back to a table by `id` (`TOOL_ACCENTS` in `src/ui/cards.ts`), and then to its own accent |
| `icon` | yes | PNG 256x256 (or larger), a path inside the repository |
| `screenshots` | no | PNG/JPG for the carousel, paths inside the repository |
| `exe` | yes | Path to the exe inside the extracted zip. **Always the Windows one**, whatever `platforms` says |
| `asset` | yes | Zip name in the release. No version in the name, so `releases/latest/download/<asset>` works. Always the Windows one |
| `requirements` | no | Strings shown in the popup on Windows |
| `platforms` | no | Any of `"windows"`, `"linux"`, `"macos"`. Missing means `["windows"]`. The launcher shows a tool only if its list contains the launcher's own platform; on Linux and macOS the other tools are not listed at all (no badge, no grey card) |
| `linux` | if `platforms` has `linux` | `{ "asset", "exe", "requirements" }` for Linux: a `.tar.gz` in the release, the executable inside it, and the strings the Linux popup shows (runtime packages such as `libwebkit2gtk-4.1` or `libayatana-appindicator3`, a note about the GNOME AppIndicator extension) |
| `macos` | if `platforms` has `macos` | `{ "asset", "exe", "requirements" }` for macOS on Apple Silicon: a `.tar.gz` in the release and the `.app` inside it |
| `settingsDir` | no | Where the tool keeps its settings (shown on uninstall) |
| `i18n` | no | Translations, see below |

### Translations (`i18n`)

`i18n` maps a language code (`ru`, `uk`) to the translatable fields: `name`, `tagline`, `description`, `features`, `requirements` and `category`. The Linux and macOS requirements are translated in `i18n.<lang>.linux.requirements` and `i18n.<lang>.macos.requirements`.
The launcher shows `manifest.i18n[lang]` for the chosen language and falls back, field by field, to the base English fields. English needs no entry. Keep the base values in English.

## 2. Release

- Tag `vX.Y.Z` (semver). The version in the tag must match the version baked into the exe.
- The release holds a zip named as in `asset` (Windows) and, for Linux tools, a `.tar.gz` named as in `linux.asset`. Inside: a ready-to-run folder with the executable and everything it needs in the archive root. The Linux archive holds the executable (its executable bit set inside the tar), `icon.png` (512 px: the launcher uses it for the `.desktop` entry) and nothing that needs installing.
- The workflow template is `.github/workflows/release.yml` in any existing tool. It has two jobs: `windows-latest` builds, zips and publishes the release on a tag push (unchanged), and `ubuntu-22.04` (older glibc, so wider compatibility) installs the dev packages, builds, runs the tests, packs the `.tar.gz` and uploads it to the **same** release. The version check covers both jobs. GitHub adds a SHA-256 digest to every asset; the launcher verifies it.
- **macOS:** a `.tar.gz` named as in `macos.asset` with the `.app` bundle in the archive root (`macos.exe` is its name). Regular files and folders only (the launcher skips links), packed with `COPYFILE_DISABLE=1` so that no `._*` files break the signature, signed ad hoc (`codesign --force --sign -`). Built on an arm64 runner and attached to the same release. While the latest release has no such file, the macOS launcher offers neither an install nor an update.
- **New tools must support Linux unless that is technically impossible; then set `"platforms": ["windows"]`** and say "Windows only" in the manifest and the README (en/ru/uk).

## 3. What the launcher does on install

1. Asks for the install folder (default `<install root>\<Name>`; Linux: `~/.local/share/nimvoro/apps/<id>`; macOS: `~/Library/Application Support/nimvoro/apps/<id>`) and whether to create a desktop shortcut. The choice becomes the tool's folder. Updates do not ask.
2. Downloads the platform's archive (`asset`, `linux.asset` or `macos.asset`), verifies SHA-256, extracts it (a `.tar.gz` keeps the executable bit). On update, files that are gone from the new version are removed, but only those the launcher installed.
3. Writes the **language marker** `<tool folder>\.nimvoro.json` (see below).
4. Creates the **shortcuts** (see below) and records everything in `%APPDATA%\NIMVORO\installed.json` (Linux: `~/.config/NIMVORO/installed.json`; macOS: `~/Library/Application Support/NIMVORO/installed.json`).

### Language marker

`<tool folder>\.nimvoro.json` looks like `{ "id": "...", "version": "...", "repo": "...", "language": "uk" }`.
On the first install the launcher writes its current interface language (`en`, `ru` or `uk`) to `language`; on updates the existing value is kept.

A tool picks its starting language in this order:

1. `language` in the tool's own config;
2. `language` from the marker next to its exe;
3. `en`.

The result is saved to the tool's config. So changing the language in the launcher only affects tools installed afterwards. On Linux the marker sits next to the executable too.

### Theme

Every tool has a `theme` setting: `system`, `light` or `dark` (default `system`; System follows Windows). The launcher has the same setting. Use the suite base: graphite ramp, IBM Plex Sans and Mono, one solid accent per app (no gradients, no glow). For HTML apps copy `src/tokens.css` and `src/fonts/` from the launcher byte for byte; see `tasks/unslop-web-base.md`.

### Shortcuts

- Start menu, always: `%APPDATA%\Microsoft\Windows\Start Menu\Programs\<Name>.lnk` (`<Name>` is the manifest `name`).
- Desktop, if the user ticked "Create a desktop shortcut"; the last choice is remembered in the launcher settings.
- The shortcut paths are stored in `installed.json`; uninstall removes them.
- On every start the launcher recreates a missing Start-menu shortcut for installed tools, so tools installed by older launchers get one too.
- **Linux:** a menu entry `~/.local/share/applications/nimvoro-<id>.desktop` (always) with `Icon=` the installed `icon.png` and `Exec=` the quoted path of the executable; a desktop copy in `xdg-user-dir DESKTOP` on request (`chmod +x`, plus `gio set <file> metadata::trusted true` when `gio` exists).
- **macOS:** a symbolic link to the `.app` in `~/Applications` (always) and on the desktop on request. An existing file of that name that is not this link is left alone. The launcher opens a tool with `open -n`, so the tool must be single-instance itself: a second start shows the running one's window.

### Paths

| | Windows | Linux | macOS |
|---|---|---|---|
| Config and data | `%APPDATA%\<Name>` | `$XDG_CONFIG_HOME/<Name>` (default `~/.config/<Name>`) | `~/Library/Application Support/<Name>` |
| Launcher pointer | `%APPDATA%\NIMVORO\launcher.json` | `~/.config/NIMVORO/launcher.json`; `path` = the AppImage (`$APPIMAGE`) or the binary | `~/Library/Application Support/NIMVORO/launcher.json`; `path` = the binary inside the `.app` (not written while the app runs from a translocated copy) |
| Tool install root | `<install root>\<Name>` | `~/.local/share/nimvoro/apps/<id>/` | `~/Library/Application Support/nimvoro/apps/<id>/` |
| Start menu | `.lnk` in Start Menu | `~/.local/share/applications/nimvoro-<id>.desktop` | link in `~/Applications` |
| Autostart | HKCU Run | `~/.config/autostart/<id>.desktop` | a plist in `~/Library/LaunchAgents` |
| Update command | `NIMVORO.exe --update <id>` | `<launcher path> --update <id>` | `<launcher path> --update <id>` |

## 4. Update check inside the tool

Every tool has a "Check for updates on startup" switch in its settings (on by default).

1. On start, if the switch is on: `GET https://github.com/<owner>/<repo>/releases/latest` **without following the redirect**. The answer is a 302 whose `Location` is `.../releases/tag/<tag>`; compare the tag with the tool's own version. This is not the API, so it does not use the 60 requests per hour limit of `api.github.com` (an unauthenticated IP runs out of it after a few launches, and then every check in every tool fails). A `Location` without a tag (a repository without releases points to `/releases`) means "no releases". Call the API only when file data of the new version is needed (name, size, digest); updating through the launcher needs none, because the launcher reads it itself. Keep the network call in a background thread.
2. If a newer one exists, show a "Version X is available" banner with an "Update" button.
3. "Update": read `%APPDATA%\NIMVORO\launcher.json` (Linux: `~/.config/NIMVORO/launcher.json`, macOS: `~/Library/Application Support/NIMVORO/launcher.json`; `{"path": "C:\\...\\NIMVORO.exe"}`, written by the launcher on every start; on Linux `path` is the AppImage).
   If the launcher is there, run `<path> --update <id>` and exit. Otherwise open the release page in the browser.

Ready implementations: `src/nimvoro.rs` in the Rust tools (copied as is), `src/updater.js` in Smart Switcher, `Updater.cs` in FPS Overlay.

On `--update <id>` the launcher downloads the new zip, closes the old process if needed, replaces the files and starts the tool again.

## 5. The `catalog.json` line

```json
{ "id": "random-wheel", "repo": "GrigoryyKach/random-wheel" }
```

The launcher loads a fresh `catalog.json` from `main` on every start; without a network it uses the copy baked into the build.
A tool that leaves the catalog (like `transluent`, now `sidekick`) simply disappears from the view; its record in `installed.json` is left alone.

## 6. Testing the launcher

Never test against the real `%APPDATA%\NIMVORO` or installed programs. The launcher has these overrides:

| Variable | Effect |
|---|---|
| `NIMVORO_DATA_DIR` | settings, installed list, cache and `launcher.json` go here instead of the config folder |
| `NIMVORO_START_MENU_DIR`, `NIMVORO_DESKTOP_DIR` | where the menu and desktop shortcuts are written |
| `NIMVORO_UPDATER_ENDPOINT` | replaces the `latest.json` URL the launcher reads to update itself (a test server on `127.0.0.1`). The signature is still checked against the public key of that build, so it cannot install an unsigned file; a plain `http` endpoint also needs `dangerousInsecureTransportProtocol` in the build's updater config, which only test builds set |
| `NIMVORO_TEST_BASE_URL` | a local mirror of GitHub, for example `http://127.0.0.1:8000`: `<base>/<owner>/<repo>/main/<path>` replaces `raw.githubusercontent.com`, `<base>/<owner>/<repo>/releases/latest` (a 302 with `Location: .../releases/tag/<tag>`) replaces the github.com redirect used to find the latest tag, `<base>/repos/<owner>/<repo>/releases/latest` replaces the API (a file with the JSON GitHub would return), and the asset URLs in it can point anywhere, e.g. `<base>/assets/tool.tar.gz` |

The Linux check in `docker/` uses the mirror to install a demo tool from a locally built `.tar.gz` (before a tool has a Linux release) and update it, under Xvfb.

### The launcher's own update

The launcher updates itself with the Tauri updater plugin (`src-tauri/src/updater.rs`), not with the tool protocol above:

1. The banner comes from the GitHub release check. "Update" opens an overlay (title, `old → new`, a thin progress bar with MB, then "Installing…").
2. The updater reads `latest.json` from the latest release, downloads the installer, **verifies its minisign signature** against `plugins.updater.pubkey` and only then installs. A bad signature never installs; the overlay shows the error, "Try again" and "Download manually".
3. **Windows:** the quiet NSIS installer runs in `/UPDATE` mode with no window, keeps the install folder, the Start-menu and desktop shortcuts as they are (it does not create a desktop shortcut that was not there), and starts the new version itself. The installed tools, `%APPDATA%NIMVORO` and the language are not touched. **Linux AppImage:** the file is replaced in place and the launcher restarts. **Linux deb:** installed with `pkexec dpkg -i`; where `pkexec` is missing the banner button only opens the release page. **macOS:** `NIMVORO.app` is replaced by the one from `NIMVORO-macos-arm64.app.tar.gz` (`darwin-aarch64` in `latest.json`) and the launcher restarts; a translocated copy (never moved out of the download) only gets the release page. The app is not notarized: the first start of a downloaded dmg needs **System Settings > Privacy & Security > Open Anyway**, after dragging it to Applications.
4. A tool's own "Update" button still calls `NIMVORO.exe --update <id>`; that protocol is unchanged.

Releases are signed in CI; see "Update signing" in the README. The private key exists only in the Actions secrets.

## 7. Site page

Every tool has its own page on `https://grigoryykach.github.io/<id>/`, generated from `nimvoro.json` by the `projects/site` repository. For a new tool:

1. Name the release assets without a version (`Planora-win-x64.zip`, `Planora-linux-x64.tar.gz`), so that the site's download button can use `releases/latest/download/<asset>` and never needs a rebuild after a release. `check.py` fails on a version number in `asset` or `linux.asset`.
2. Add the tool to `projects/site/tools/tags.py` (`APP_TAGS`): 2 to 4 tags from the shared vocabulary, the first one being the tool's `category`. Add a tag with en, ru and uk labels to `TAGS` only if none fits. The `linux` tag is added automatically from `platforms`; a `macos` tool also gets a download button for `macos.asset`.
3. In `projects/site` run `python tools/build.py && python tools/check.py`, then commit the generated pages.
4. Push the site together with the tool's first release, so that the page's download links work from the day it goes live.

