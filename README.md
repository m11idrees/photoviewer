# Photo Viewer

A small desktop image viewer built with Rust, [egui](https://github.com/emilk/egui), and [eframe](https://github.com/emilk/egui/tree/master/crates/eframe).

## Features

- Open an image from the command line or drag and drop it into the window.
- Browse neighboring images in the same folder.
- Zoom with the mouse wheel and pan by dragging.
- Reset the view, toggle fullscreen, and navigate with keyboard shortcuts.
- Supports JPEG, PNG, WebP, GIF, and BMP files.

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

Images are scaled down to a maximum side of 2048 pixels before display to limit memory use.

## License

This project is licensed under the MIT License. See [LICENSE](LICENSE).
