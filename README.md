# Photo Gallery

A lightweight desktop photo gallery built with Rust and egui. It scans folders in the background, groups images by their containing folder, and shows a thumbnail grid.

## Features

- Scans the Linux filesystem or every available Windows drive for images.
- Groups photos by folder in a searchable folder list.
- Shows a thumbnail gallery; double-click an image to open it.
- Add a folder or individual images, and rescan the computer at any time.
- Navigate, zoom, pan, and view images fullscreen.
- Supports JPEG, PNG, WebP, GIF, and BMP.
- Skips Linux virtual system trees (`/proc`, `/sys`, `/dev`, `/run`) and inaccessible folders.

The first whole-computer scan can take a while on large disks. It runs in the background and the gallery fills in as images are found. No image paths or photos are uploaded anywhere.

## Run

With Rust installed:

```sh
cargo run --release
```

On Linux, Photo Gallery scans from `/`. On Windows, it checks available drive letters. Use **Add folder…** to include another location, or **Rescan computer** to start the whole-system scan again.

## Build for Linux and Windows

GitHub Actions builds release executables for both Ubuntu and Windows on every push and pull request. Download the `photoviewer-ubuntu-latest` or `photoviewer-windows-latest` artifact from the workflow run.

Build locally on either operating system with:

```sh
cargo build --release
```

## License

MIT. See [LICENSE](LICENSE).
