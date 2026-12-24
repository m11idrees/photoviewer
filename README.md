# Photo Viewer

A small desktop image viewer built with Rust, [egui](https://github.com/emilk/egui), and [eframe](https://github.com/emilk/egui/tree/master/crates/eframe).

## Features

- Open an image from the command line or drag and drop it into the window.
- Browse neighboring images in the same folder.
- Zoom with the mouse wheel and pan by dragging.
- Reset the view, toggle fullscreen, and navigate with keyboard shortcuts.
- Supports JPEG, PNG, WebP, GIF, and BMP files.

## Windows download

A prebuilt 64-bit Windows executable is included: [Download photoviewer.exe](https://github.com/m11idrees/photoviewer/releases/download/v0.1.0/photoviewer.exe) (4.24 MiB). Download it from this repository and open an image with it, or launch it and drop an image into the window.

## Build and run

You need a recent stable Rust toolchain with Cargo. From this directory:

```sh
cargo run --release -- /path/to/image.jpg
```

You can also start the app without a file and drop an image into its window:

```sh
cargo run --release
```

## Controls

| Action | Control |
| --- | --- |
| Next image | Right Arrow or Space |
| Previous image | Left Arrow or Backspace |
| Zoom | Mouse wheel |
| Pan | Drag the image |
| Reset zoom and position | Double-click or 0 |
| Fullscreen | F or F11 |
| Quit | Escape |

Images are scaled down to a maximum side of 2048 pixels before display to limit memory use. Image decoding runs on a background thread so the UI can stay responsive while a file loads.

## Performance

The project is designed to keep image browsing lightweight. These are implementation facts, not comparative benchmark results:

| Measure | Photo Viewer |
| --- | ---: |
| Included Windows executable | 4.24 MiB (4,438,528 bytes) |
| Maximum decoded image side | 2,048 pixels |
| Image decoding | Background thread |
| Load-time comparison with Microsoft Photos | Not measured |

There is no verified speed comparison with Microsoft Photos yet. Rust by itself does not establish that this app loads images faster. A useful comparison needs the same Windows computer, image files and cache conditions, and should measure time from opening each image to the first fully displayed frame. Windows version and Microsoft Photos version should be recorded too. Compatibility with older Windows versions has not been verified.

## License

This project is licensed under the MIT License. See [LICENSE](LICENSE).
