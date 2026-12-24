#![windows_subsystem = "windows"]

use eframe::egui::{self, Color32, Key, Rect, Vec2};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};

const MAX_SIDE: u32 = 2048;
const EXTS: [&str; 6] = ["jpg", "jpeg", "png", "webp", "gif", "bmp"];

struct Loaded {
    path: PathBuf,
    img: Result<egui::ColorImage, String>,
}

struct App {
    ctx: egui::Context,
    files: Vec<PathBuf>,
    index: usize,
    texture: Option<egui::TextureHandle>,
    zoom: f32,
    offset: Vec2,
    fullscreen: bool,
    error: Option<String>,
    tx: Sender<Loaded>,
    rx: Receiver<Loaded>,
}

fn load(path: &PathBuf) -> Result<egui::ColorImage, String> {
    let mut img = image::open(path).map_err(|e| e.to_string())?;
    if img.width().max(img.height()) > MAX_SIDE {
        img = img.thumbnail(MAX_SIDE, MAX_SIDE);
    }
    let rgba = img.to_rgba8();
    let size = [rgba.width() as usize, rgba.height() as usize];
    Ok(egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw()))
}

impl App {
    fn new(cc: &eframe::CreationContext, arg: Option<PathBuf>) -> Self {
        let (tx, rx) = channel();
        let mut app = App {
            ctx: cc.egui_ctx.clone(),
            files: vec![],
            index: 0,
            texture: None,
            zoom: 1.0,
            offset: Vec2::ZERO,
            fullscreen: false,
            error: None,
            tx,
            rx,
        };
        if let Some(p) = arg {
            app.open_path(p);
        }
        app
    }

    fn open_path(&mut self, path: PathBuf) {
        let dir = match path.parent() {
            Some(d) => d.to_path_buf(),
            None => return,
        };
        let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
            .map(|rd| {
                rd.filter_map(|e| e.ok())
                    .map(|e| e.path())
                    .filter(|p| {
                        p.extension()
                            .and_then(|x| x.to_str())
                            .map(|x| EXTS.contains(&x.to_lowercase().as_str()))
                            .unwrap_or(false)
                    })
                    .collect()
            })
            .unwrap_or_default();
        files.sort_by_key(|p| p.file_name().map(|n| n.to_ascii_lowercase()));
        self.index = files.iter().position(|p| *p == path).unwrap_or(0);
        self.files = files;
        self.load_current();
    }

    fn load_current(&mut self) {
        let Some(path) = self.files.get(self.index).cloned() else { return };
        let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        self.ctx.send_viewport_cmd(egui::ViewportCommand::Title(format!(
            "{} ({}/{})", name, self.index + 1, self.files.len()
        )));
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        std::thread::spawn(move || {
            let img = load(&path);
            let _ = tx.send(Loaded { path, img });
            ctx.request_repaint();
        });
    }

    fn step(&mut self, delta: isize) {
        if self.files.is_empty() { return; }
        let n = self.files.len() as isize;
        self.index = ((self.index as isize + delta).rem_euclid(n)) as usize;
        self.load_current();
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Receive finished loads (ignore stale ones)
        while let Ok(l) = self.rx.try_recv() {
            if self.files.get(self.index) == Some(&l.path) {
                match l.img {
                    Ok(img) => {
                        self.texture = Some(ctx.load_texture("photo", img, egui::TextureOptions::LINEAR));
                        self.error = None;
                    }
                    Err(e) => {
                        self.texture = None;
                        self.error = Some(e);
                    }
                }
                self.zoom = 1.0;
                self.offset = Vec2::ZERO;
            }
        }

        // Drag-and-drop a file onto the window
        let dropped = ctx.input(|i| i.raw.dropped_files.first().and_then(|f| f.path.clone()));
        if let Some(p) = dropped {
            self.open_path(p);
        }

        // Keys
        let (next, prev, reset, full, quit) = ctx.input(|i| {
            (
                i.key_pressed(Key::ArrowRight) || i.key_pressed(Key::Space),
                i.key_pressed(Key::ArrowLeft) || i.key_pressed(Key::Backspace),
                i.key_pressed(Key::Num0),
                i.key_pressed(Key::F11) || i.key_pressed(Key::F),
                i.key_pressed(Key::Escape),
            )
        });
        if next { self.step(1); }
        if prev { self.step(-1); }
        if reset { self.zoom = 1.0; self.offset = Vec2::ZERO; }
        if full {
            self.fullscreen = !self.fullscreen;
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.fullscreen));
        }
        if quit { ctx.send_viewport_cmd(egui::ViewportCommand::Close); }

        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(Color32::BLACK))
            .show(ctx, |ui| {
                let rect = ui.max_rect();
                let resp = ui.interact(rect, ui.id().with("view"), egui::Sense::click_and_drag());

                let scroll = ctx.input(|i| i.smooth_scroll_delta.y);
                if scroll != 0.0 {
                    self.zoom = (self.zoom * (1.0 + scroll * 0.002)).clamp(0.1, 20.0);
                }
                if resp.dragged() { self.offset += resp.drag_delta(); }
                if resp.double_clicked() { self.zoom = 1.0; self.offset = Vec2::ZERO; }

                if let Some(tex) = &self.texture {
                    let t = tex.size_vec2();
                    let fit = (rect.width() / t.x).min(rect.height() / t.y);
                    let size = t * fit * self.zoom;
                    let img_rect = Rect::from_center_size(rect.center() + self.offset, size);
                    ui.painter().image(
                        tex.id(),
                        img_rect,
                        Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                        Color32::WHITE,
                    );
                } else {
                    let msg = self.error.clone().unwrap_or_else(|| {
                        "Drop an image here, or right-click a photo → Open with".into()
                    });
                    ui.painter().text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        msg,
                        egui::FontId::proportional(18.0),
                        Color32::GRAY,
                    );
                }
            });
    }
}

fn main() -> eframe::Result<()> {
    let arg = std::env::args().nth(1).map(PathBuf::from);
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([960.0, 640.0])
            .with_title("Photo Viewer"),
        ..Default::default()
    };
    eframe::run_native(
        "Photo Viewer",
        options,
        Box::new(move |cc| Ok(Box::new(App::new(cc, arg)))),
    )
}
