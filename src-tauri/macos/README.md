# Apple Silicon preview

The macOS catalog embeds four locally built apps. Check out the macOS changes for
save-urls, planora, remindo and snapper alongside the nimvoro directory. Review
each packaging script before running it. On an Apple Silicon Mac with Xcode
Command Line Tools, Rust and Node installed, run from the launcher root

```sh
npm ci
bash scripts/prepare-macos.sh
npm run tauri build -- --bundles app
```

Run the preparation step before macOS tests and development builds as well.
To use prebuilt packages, set MACOS_PACKAGES to a directory containing all four
arm64 archives. Only use trusted local builds. Generated checksums check integrity
during installation and do not authenticate the publisher.

The preview uses ad hoc signatures. Distribution needs signing and notarization.
Rebuilding Snapper can require fresh Screen Recording permission.
