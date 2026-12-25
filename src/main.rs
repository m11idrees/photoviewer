#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

use eframe::egui::{self, Color32, Key, Rect, Vec2};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::Duration;

const MAX_SIDE: u32 = 2048;
const THUMB_SIDE: u32 = 192;
const EXTS: [&str; 6] = ["jpg", "jpeg", "png", "webp", "gif", "bmp"];

struct Loaded {
    path: PathBuf,
    img: Result<egui::ColorImage, String>,
}
enum ScanMsg {
    Batch(Vec<PathBuf>),
    Finished,
}
struct App {
    ctx: egui::Context,
    images: Vec<PathBuf>,
    image_set: HashSet<PathBuf>,
    folder_counts: BTreeMap<PathBuf, usize>,
    selected_folder: Option<PathBuf>,
    folder_filter: String,
    scan_rx: Receiver<ScanMsg>,
    scan_running: bool,
    scan_count: usize,
    scan_roots: Vec<PathBuf>,
    scan_computer: bool,
    include_subfolders: bool,
    scan_cancel: Arc<AtomicBool>,
    delete_target: Option<PathBuf>,
    delete_error: Option<String>,
    thumb_rx: Receiver<Loaded>,
    thumb_tx: Sender<Loaded>,
    thumbs: HashMap<PathBuf, egui::TextureHandle>,
    thumb_loading: HashSet<PathBuf>,
    mode_viewer: bool,
    current: Option<PathBuf>,
    viewer_files: Vec<PathBuf>,
    viewer_index: usize,
    texture: Option<egui::TextureHandle>,
    zoom: f32,
    offset: Vec2,
    fullscreen: bool,
    error: Option<String>,
}

fn is_image(path: &Path) -> bool {
    path.extension()
        .and_then(|s| s.to_str())
        .map(|s| EXTS.iter().any(|e| s.eq_ignore_ascii_case(e)))
        .unwrap_or(false)
}

fn load(path: &Path, max_side: u32) -> Result<egui::ColorImage, String> {
    let mut img = image::open(path).map_err(|e| e.to_string())?;
    if img.width().max(img.height()) > max_side {
        img = img.thumbnail(max_side, max_side);
    }
    let rgba = img.to_rgba8();
    Ok(egui::ColorImage::from_rgba_unmultiplied(
        [rgba.width() as usize, rgba.height() as usize],
        rgba.as_raw(),
    ))
}

fn scan_roots() -> Vec<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        (b'A'..=b'Z')
            .map(|letter| PathBuf::from(format!("{}:\\", letter as char)))
            .filter(|p| p.is_dir())
            .collect()
    }
    #[cfg(not(target_os = "windows"))]
    {
        vec![PathBuf::from("/")]
    }
}

fn default_scan_root() -> PathBuf {
    let home = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
    let pictures = home.join("Pictures");
    if pictures.is_dir() {
        pictures
    } else {
        home
    }
}

fn scan_worker(tx: Sender<ScanMsg>, roots: Vec<PathBuf>, recursive: bool, cancel: Arc<AtomicBool>) {
    let mut stack = roots;
    let mut batch = Vec::with_capacity(128);
    while let Some(dir) = stack.pop() {
        if cancel.load(Ordering::Relaxed) {
            return;
        }
        #[cfg(target_os = "linux")]
        if dir == Path::new("/proc")
            || dir == Path::new("/sys")
            || dir == Path::new("/dev")
            || dir == Path::new("/run")
        {
            continue;
        }
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            if cancel.load(Ordering::Relaxed) {
                return;
            }
            let path = entry.path();
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() && recursive {
                stack.push(path);
            } else if kind.is_file() && is_image(&path) {
                batch.push(path);
                if batch.len() >= 128 {
                    if tx.send(ScanMsg::Batch(std::mem::take(&mut batch))).is_err() {
                        return;
                    }
                    batch = Vec::with_capacity(128);
                }
            }
        }
    }
    if !batch.is_empty() && tx.send(ScanMsg::Batch(batch)).is_err() {
        return;
    }
    let _ = tx.send(ScanMsg::Finished);
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let (_scan_tx, scan_rx) = channel();
        let (thumb_tx, thumb_rx) = channel();
        let mut app = Self {
            ctx: cc.egui_ctx.clone(),
            images: Vec::new(),
            image_set: HashSet::new(),
            folder_counts: BTreeMap::new(),
            selected_folder: None,
            folder_filter: String::new(),
            scan_rx,
            scan_running: false,
            scan_count: 0,
            scan_roots: Vec::new(),
            scan_computer: false,
            include_subfolders: true,
            scan_cancel: Arc::new(AtomicBool::new(false)),
            delete_target: None,
            delete_error: None,
            thumb_rx,
            thumb_tx,
            thumbs: HashMap::new(),
            thumb_loading: HashSet::new(),
            mode_viewer: false,
            current: None,
            viewer_files: Vec::new(),
            viewer_index: 0,
            texture: None,
            zoom: 1.0,
            offset: Vec2::ZERO,
            fullscreen: false,
            error: None,
        };
        app.start_scan(vec![default_scan_root()], false, true);
        app
    }

    fn start_scan(&mut self, roots: Vec<PathBuf>, whole_computer: bool, recursive: bool) {
        self.scan_cancel.store(true, Ordering::Relaxed);
        let cancel = Arc::new(AtomicBool::new(false));
        self.scan_cancel = cancel.clone();
        let (tx, rx) = channel();
        self.scan_rx = rx;
        self.scan_roots = roots.clone();
        self.scan_computer = whole_computer;
        self.scan_running = true;
        self.scan_count = 0;
        self.images.clear();
        self.image_set.clear();
        self.folder_counts.clear();
        self.thumbs.clear();
        self.thumb_loading.clear();
        self.selected_folder = None;
        self.mode_viewer = false;
        self.current = None;
        self.texture = None;
        std::thread::spawn(move || scan_worker(tx, roots, recursive, cancel));
    }

    fn add_images(&mut self, paths: Vec<PathBuf>) {
        for path in paths {
            if !self.image_set.insert(path.clone()) {
                continue;
            }
            if let Some(parent) = path.parent() {
                *self.folder_counts.entry(parent.to_path_buf()).or_default() += 1;
            }
            self.images.push(path);
        }
        self.scan_count = self.images.len();
    }

    fn visible_images(&self) -> Vec<PathBuf> {
        self.images
            .iter()
            .filter(|p| {
                let folder_ok = self
                    .selected_folder
                    .as_ref()
                    .map(|f| p.parent() == Some(f.as_path()))
                    .unwrap_or(true);
                folder_ok
                    && (self.folder_filter.is_empty()
                        || p.to_string_lossy()
                            .to_lowercase()
                            .contains(&self.folder_filter.to_lowercase()))
            })
            .cloned()
            .collect()
    }

    fn open_image(&mut self, path: PathBuf) {
        let parent = path.parent().map(Path::to_path_buf);
        self.viewer_files = self
            .images
            .iter()
            .filter(|p| p.parent() == parent.as_deref())
            .cloned()
            .collect();
        if self.viewer_files.is_empty() {
            self.viewer_files.push(path.clone());
        }
        self.viewer_index = self
            .viewer_files
            .iter()
            .position(|p| p == &path)
            .unwrap_or(0);
        self.current = Some(path.clone());
        self.mode_viewer = true;
        self.texture = None;
        self.error = None;
        self.zoom = 1.0;
        self.offset = Vec2::ZERO;
        self.load_current();
    }

    fn load_current(&mut self) {
        let Some(path) = self.viewer_files.get(self.viewer_index).cloned() else {
            return;
        };
        self.current = Some(path.clone());
        let tx = self.thumb_tx.clone();
        let ctx = self.ctx.clone();
        std::thread::spawn(move || {
            let img = load(&path, MAX_SIDE);
            let _ = tx.send(Loaded { path, img });
            ctx.request_repaint();
        });
    }

    fn step(&mut self, delta: isize) {
        if self.viewer_files.is_empty() {
            return;
        }
        self.viewer_index = (self.viewer_index as isize + delta)
            .rem_euclid(self.viewer_files.len() as isize) as usize;
        self.texture = None;
        self.load_current();
    }

    fn choose_images(&mut self) {
        if let Some(paths) = rfd::FileDialog::new()
            .add_filter("Images", &EXTS)
            .pick_files()
        {
            self.add_images(paths.clone());
            if let Some(path) = paths.into_iter().next() {
                self.open_image(path);
            }
        }
    }

    fn choose_folder(&mut self) {
        if let Some(path) = rfd::FileDialog::new().pick_folder() {
            self.selected_folder = Some(path.clone());
            let recursive = self.include_subfolders;
            self.start_scan(vec![path], false, recursive);
        }
    }

    fn scan_whole_computer(&mut self) {
        self.start_scan(scan_roots(), true, true);
    }

    fn rescan_current_scope(&mut self) {
        let roots = if self.scan_computer {
            scan_roots()
        } else {
            self.scan_roots.clone()
        };
        let recursive = self.scan_computer || self.include_subfolders;
        self.start_scan(roots, self.scan_computer, recursive);
    }

    fn request_delete(&mut self, path: PathBuf) {
        self.delete_error = None;
        self.delete_target = Some(path);
    }

    fn remove_trashed_image(&mut self, path: &Path) {
        self.images.retain(|p| p != path);
        self.image_set.remove(path);
        if let Some(parent) = path.parent() {
            if let Some(count) = self.folder_counts.get_mut(parent) {
                *count = count.saturating_sub(1);
                if *count == 0 {
                    self.folder_counts.remove(parent);
                }
            }
        }
        self.thumbs.remove(path);
        self.thumb_loading.remove(path);
        if self.mode_viewer {
            self.viewer_files.retain(|p| p != path);
            if self.viewer_files.is_empty() {
                self.mode_viewer = false;
                self.current = None;
                self.texture = None;
            } else {
                self.viewer_index = self.viewer_index.min(self.viewer_files.len() - 1);
                self.texture = None;
                self.load_current();
            }
        }
    }

    fn show_delete_confirmation(&mut self, ctx: &egui::Context) {
        let Some(path) = self.delete_target.clone() else {
            return;
        };
        let mut open = true;
        let mut confirm = false;
        let mut cancel = false;
        egui::Window::new("Move photo to Trash?")
            .collapsible(false)
            .resizable(false)
            .open(&mut open)
            .show(ctx, |ui| {
                ui.label(path.file_name().unwrap_or_default().to_string_lossy());
                ui.label("You can restore it later from your system Trash or Recycle Bin.");
                if let Some(error) = &self.delete_error {
                    ui.colored_label(Color32::LIGHT_RED, error);
                }
                ui.horizontal(|ui| {
                    if ui.button("Cancel").clicked() {
                        cancel = true;
                    }
                    if ui.button("Move to Trash").clicked() {
                        confirm = true;
                    }
                });
            });
        if cancel {
            open = false;
        }
        if confirm {
            let args = vec![path.to_string_lossy().into_owned()];
            let status = rtrash::put::run("Photo Gallery", &args);
            if status == 0 {
                self.delete_target = None;
                self.delete_error = None;
                self.remove_trashed_image(&path);
            } else {
                self.delete_error = Some(format!(
                    "Could not move this photo to Trash (error {status})."
                ));
            }
        } else if !open {
            self.delete_target = None;
            self.delete_error = None;
        }
    }

    fn request_thumb(&mut self, path: &PathBuf) {
        if self.thumbs.contains_key(path) || !self.thumb_loading.insert(path.clone()) {
            return;
        }
        let path = path.clone();
        let tx = self.thumb_tx.clone();
        let ctx = self.ctx.clone();
        std::thread::spawn(move || {
            let img = load(&path, THUMB_SIDE);
            let _ = tx.send(Loaded { path, img });
            ctx.request_repaint();
        });
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        while let Ok(msg) = self.scan_rx.try_recv() {
            match msg {
                ScanMsg::Batch(paths) => self.add_images(paths),
                ScanMsg::Finished => {
                    self.images
                        .sort_by_key(|p| p.to_string_lossy().to_lowercase());
                    self.scan_running = false;
                }
            }
        }
        while let Ok(loaded) = self.thumb_rx.try_recv() {
            self.thumb_loading.remove(&loaded.path);
            if let Ok(img) = loaded.img {
                if self.current.as_ref() == Some(&loaded.path) {
                    self.texture =
                        Some(ctx.load_texture("viewer", img.clone(), egui::TextureOptions::LINEAR));
                }
                self.thumbs.insert(
                    loaded.path,
                    ctx.load_texture("thumbnail", img, egui::TextureOptions::LINEAR),
                );
            } else if self.current.as_ref() == Some(&loaded.path) {
                self.error = Some("Could not decode this image".into());
            }
        }

        let (next, prev, reset, full, back, open) = ctx.input(|i| {
            (
                i.key_pressed(Key::ArrowRight) || i.key_pressed(Key::Space),
                i.key_pressed(Key::ArrowLeft) || i.key_pressed(Key::Backspace),
                i.key_pressed(Key::Num0),
                i.key_pressed(Key::F11),
                i.key_pressed(Key::Escape),
                i.key_pressed(Key::O) && i.modifiers.command,
            )
        });
        if open {
            self.choose_images();
        }
        if self.mode_viewer {
            if next {
                self.step(1);
            }
            if prev {
                self.step(-1);
            }
            if reset {
                self.zoom = 1.0;
                self.offset = Vec2::ZERO;
            }
            if full {
                self.fullscreen = !self.fullscreen;
                ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.fullscreen));
            }
            if back {
                self.mode_viewer = false;
                self.fullscreen = false;
                ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(false));
            }
            egui::TopBottomPanel::top("viewer_toolbar").show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if ui.button("← Gallery").clicked() {
                        self.mode_viewer = false;
                    }
                    if ui.button("Open images…").clicked() {
                        self.choose_images();
                    }
                    if ui.button("Move to Trash…").clicked() {
                        if let Some(path) = self.current.clone() {
                            self.request_delete(path);
                        }
                    }
                    ui.label(
                        self.current
                            .as_ref()
                            .map(|p| p.to_string_lossy().to_string())
                            .unwrap_or_default(),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(format!(
                            "{}/{}",
                            self.viewer_index + 1,
                            self.viewer_files.len()
                        ));
                    });
                })
            });
            egui::CentralPanel::default()
                .frame(egui::Frame::none().fill(Color32::BLACK))
                .show(ctx, |ui| {
                    let rect = ui.max_rect();
                    let response =
                        ui.interact(rect, ui.id().with("viewer"), egui::Sense::click_and_drag());
                    let scroll = ctx.input(|i| i.smooth_scroll_delta.y);
                    if scroll != 0.0 {
                        self.zoom = (self.zoom * (1.0 + scroll * 0.002)).clamp(0.1, 20.0);
                    }
                    if response.dragged() {
                        self.offset += response.drag_delta();
                    }
                    if response.double_clicked() {
                        self.zoom = 1.0;
                        self.offset = Vec2::ZERO;
                    }
                    if let Some(tex) = &self.texture {
                        let size = tex.size_vec2();
                        let fit = (rect.width() / size.x).min(rect.height() / size.y);
                        let image_rect = Rect::from_center_size(
                            rect.center() + self.offset,
                            size * fit * self.zoom,
                        );
                        ui.painter().image(
                            tex.id(),
                            image_rect,
                            Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                            Color32::WHITE,
                        );
                    } else {
                        ui.centered_and_justified(|ui| {
                            ui.label(
                                self.error
                                    .clone()
                                    .unwrap_or_else(|| "Loading image…".into()),
                            )
                        });
                    }
                });
            self.show_delete_confirmation(ctx);
            return;
        }

        egui::TopBottomPanel::top("gallery_toolbar").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.heading("Photo Gallery");
                ui.separator();
                if ui.button("Choose folder…").clicked() {
                    self.choose_folder();
                }
                if ui.button("Scan whole computer").clicked() {
                    self.scan_whole_computer();
                }
                if ui.button("Rescan").clicked() {
                    self.rescan_current_scope();
                }
                if ui.button("Add images…").clicked() {
                    self.choose_images();
                }
                ui.separator();
                if !self.scan_computer {
                    let changed = ui
                        .checkbox(&mut self.include_subfolders, "Include subfolders")
                        .changed();
                    if changed {
                        self.rescan_current_scope();
                    }
                }
                ui.separator();
                if self.scan_running {
                    ui.spinner();
                    ui.label(format!("Scanning… {} images found", self.scan_count));
                } else {
                    ui.label(format!(
                        "{} images in {} folders",
                        self.images.len(),
                        self.folder_counts.len()
                    ));
                }
            })
        });
        egui::SidePanel::left("folders")
            .default_width(270.0)
            .resizable(true)
            .show(ctx, |ui| {
                ui.heading("Folders");
                ui.text_edit_singleline(&mut self.folder_filter);
                ui.small("Filter folders and image paths");
                ui.separator();
                let all_selected = self.selected_folder.is_none();
                if ui
                    .selectable_label(all_selected, format!("All images ({})", self.images.len()))
                    .clicked()
                {
                    self.selected_folder = None;
                }
                egui::ScrollArea::vertical().show(ui, |ui| {
                    let folders: Vec<_> = self
                        .folder_counts
                        .iter()
                        .filter(|(folder, _)| {
                            self.folder_filter.is_empty()
                                || folder
                                    .to_string_lossy()
                                    .to_lowercase()
                                    .contains(&self.folder_filter.to_lowercase())
                        })
                        .map(|(p, n)| (p.clone(), *n))
                        .collect();
                    for (folder, count) in folders {
                        let selected = self.selected_folder.as_ref() == Some(&folder);
                        if ui
                            .selectable_label(
                                selected,
                                format!("{}  ({})", folder.display(), count),
                            )
                            .clicked()
                        {
                            self.selected_folder = Some(folder);
                        }
                    }
                });
            });
        egui::CentralPanel::default().show(ctx, |ui| {
            let paths = self.visible_images();
            if paths.is_empty() {
                ui.vertical_centered(|ui| {
                    ui.add_space(80.0);
                    ui.heading(if self.scan_running {
                        "Searching for images…"
                    } else {
                        "No images found"
                    });
                    ui.label("Choose a folder to scan, or run a whole-computer scan.");
                });
                return;
            }
            let tile_w = 156.0;
            let cols = ((ui.available_width() / tile_w).floor() as usize).max(1);
            let rows = (paths.len() + cols - 1) / cols;
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show_rows(ui, 164.0, rows, |ui, row_range| {
                    for row in row_range {
                        ui.horizontal(|ui| {
                            for col in 0..cols {
                                let index = row * cols + col;
                                if let Some(path) = paths.get(index) {
                                    self.request_thumb(path);
                                    ui.vertical(|ui| {
                                        let shown = if let Some(tex) = self.thumbs.get(path) {
                                            ui.add(
                                                egui::Image::new((
                                                    tex.id(),
                                                    egui::vec2(140.0, 118.0),
                                                ))
                                                .sense(egui::Sense::click()),
                                            )
                                        } else {
                                            ui.add_sized([140.0, 118.0], egui::Spinner::new())
                                        };
                                        if shown.double_clicked() {
                                            self.open_image(path.clone());
                                        }
                                        let name =
                                            path.file_name().unwrap_or_default().to_string_lossy();
                                        if ui
                                            .add_sized(
                                                [140.0, 28.0],
                                                egui::Button::new(name).truncate(),
                                            )
                                            .clicked()
                                        {
                                            self.open_image(path.clone());
                                        }
                                    });
                                } else {
                                    ui.add_space(tile_w);
                                }
                            }
                        });
                    }
                });
        });
        self.show_delete_confirmation(ctx);
        if self.scan_running {
            ctx.request_repaint_after(Duration::from_millis(150));
        }
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1180.0, 760.0])
            .with_title("Photo Gallery"),
        ..Default::default()
    };
    eframe::run_native(
        "Photo Gallery",
        options,
        Box::new(|cc| Ok(Box::new(App::new(cc)))),
    )
}
