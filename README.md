# Photo Gallery

A lightweight desktop photo gallery built with Rust and egui. It scans folders in the background, groups images by their containing folder, and shows a thumbnail grid.

## Features

- Starts in the Pictures folder (or home folder if Pictures does not exist), with an option to scan the whole computer.
- Groups photos by folder in a searchable folder list.
- Shows a thumbnail gallery; double-click an image to open it.
- Choose a folder to scan, optionally including its subfolders, or add individual images.
- Move unwanted photos to the system Trash or Windows Recycle Bin after confirmation.
- Navigate, zoom, pan, and view images fullscreen.
- Supports JPEG, PNG, WebP, GIF, and BMP.
- Skips Linux virtual system trees (`/proc`, `/sys`, `/dev`, `/run`) and inaccessible folders.

The first scan can take a while for a large folder. It runs in the background and the gallery fills in as images are found. Photo Gallery only scans the folder you choose by default. Whole-computer scan is optional. No image paths or photos are uploaded anywhere.

## Run

With Rust installed:

```sh
cargo run --release
```

On launch, Photo Gallery scans your Pictures folder, or your home folder if Pictures does not exist. **Choose folder…** replaces the current scan scope. **Include subfolders** controls whether nested folders are searched. **Scan whole computer** searches `/` on Linux or available drive letters on Windows.

## Build for Linux and Windows

GitHub Actions builds release executables for both Ubuntu and Windows on every push and pull request. Download the `photoviewer-ubuntu-latest` or `photoviewer-windows-latest` artifact from the workflow run.

Build locally on either operating system with:

```sh
cargo build --release
```

## License

MIT. See [LICENSE](LICENSE).
