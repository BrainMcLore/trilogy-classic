#![windows_subsystem = "windows"]
use std::sync::atomic::{AtomicBool, Ordering};
static EN: AtomicBool = AtomicBool::new(false);
fn english() -> bool {
    EN.load(Ordering::Relaxed)
}
macro_rules! tr {
    ($ru:expr,$en:expr) => {
        if crate::english() {
            $en
        } else {
            $ru
        }
    };
}
macro_rules! localized {
 ($ru:literal,$en:literal $(,$arg:expr)* $(,)?) => {
 tr!(format!($ru $(,$arg)*),format!($en $(,$arg)*))
 };
}
mod install;
mod online;
mod pack;
use eframe::egui::*;
use pack::*;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{mpsc, Arc},
};
const MINT: Color32 = Color32::from_rgb(116, 237, 196);
const MUTED: Color32 = Color32::from_rgb(164, 176, 193);
const INK: Color32 = Color32::from_rgb(12, 16, 24);
const CARD: Color32 = Color32::from_rgb(27, 34, 47);
const PINK: Color32 = Color32::from_rgb(255, 137, 198);
const GOLD: Color32 = Color32::from_rgb(255, 185, 101);
fn title(s: &str, n: f32, c: Color32) -> RichText {
    RichText::new(s).size(n).color(c).strong()
}
fn btn(s: &str, on: bool) -> Button<'_> {
    Button::new(title(s, 15., if on { INK } else { Color32::WHITE }))
        .fill(if on {
            MINT
        } else {
            Color32::from_rgb(46, 57, 74)
        })
        .corner_radius(7)
        .min_size(vec2(104., 36.))
}
fn skyline(ui: &mut Ui, i: usize, color: Color32) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 80.), Sense::hover());
    let p = ui.painter_at(r);
    let pt = |x: f32, y: f32| pos2(r.left() + x, r.top() + y);
    let boxy = |x, y, w, h, c| {
        p.rect_filled(Rect::from_min_size(pt(x, y), vec2(w, h)), 0., c);
    };
    p.rect_filled(r, 6., color.gamma_multiply(0.13));
    let sun = r.width() * [0.29, 0.68, 0.52][i];
    p.circle_filled(pt(sun, 38.), 29., color);
    for k in 0..5 {
        boxy(sun - 30., 39. + k as f32 * 5., 60., 1.4, CARD);
    }
    for k in 0..24 {
        let x = k as f32 * 13.;
        let h = 12. + ((k * 17 + 13 * i) % 29) as f32;
        boxy(x, 80. - h, 14., h, color.gamma_multiply(0.23));
    }
    for k in 0..16 {
        let x = k as f32 * 19.;
        let h = 13. + ((k * 31 + i * 23) % 32) as f32;
        boxy(x, 80. - h, 20., h, INK);
        if i == 0 && k == 7 {
            boxy(x + 2., 16., 15., 44., INK);
            boxy(x + 5., 11., 9., 8., INK);
            boxy(x + 9., 2., 1., 14., INK);
        }
        for j in 0..3 {
            if (k + j) % 3 != 0 {
                boxy(
                    x + 4. + j as f32 * 5.,
                    85. - h,
                    2.,
                    3.,
                    color.gamma_multiply(0.6),
                )
            }
        }
    }
    if i > 0 {
        for (x, y) in [(36., 22.), (r.width() - 38., 32.)] {
            let line = |a, b, w: f32| {
                p.line_segment([a, b], Stroke::new(w, INK));
            };
            line(pt(x - 6., 78.), pt(x, y), 4.);
            for j in -3i32..=3 {
                let d = j as f32;
                let mid = pt(x + d * 5., y - 11. + d.abs() * 2.);
                line(pt(x, y), mid, 4.);
                line(mid, pt(x + d * 8., y - 10. + d.abs() * 5.), 3.);
            }
        }
    }
}
enum Done {
    Online(Pack, String),
    Loaded(Pack),
    Report(String),
}
struct App {
    lib: online::Library,
    pool: Arc<Pack>,
    root: String,
    selected: [bool; 3],
    pack: Arc<Pack>,
    status: String,
    busy: Option<mpsc::Receiver<Result<Done>>>,
    confirm: Option<usize>,
    preview: bool,
    frame: u32,
}
impl App {
    fn job(&mut self, ctx: &Context, f: impl FnOnce() -> Result<Done> + Send + 'static) {
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        self.busy = Some(rx);
        self.status = tr!("Обработка файлов…", "Working…").into();
        std::thread::spawn(move || {
            let _ = tx.send(f());
            ctx.request_repaint();
        });
    }
    fn update_selection(&mut self) {
        for i in 0..3 {
            self.selected[i] = installed(Path::new(&self.root), i)
                && (self.pack.keys().any(|&id| catalog()[id].game == i)
                    || install::has_backup(Path::new(&self.root), i));
        }
    }
}
impl App {
    fn library_ui(&mut self, ctx: &Context, ui: &mut Ui) {
        let ready = self.busy.is_none();
        ui.visuals_mut().override_text_color = Some(Color32::from_rgb(220, 227, 240));
        let mut job = None;
        let lib = &mut self.lib;
        ui.add_enabled_ui(ready, |ui| {
            ui.horizontal(|u| {
                if u.add(btn(tr!("Назад", "Back"), false)).clicked() {
                    lib.open = false;
                    lib.key.clear();
                }
                u.label(title(tr!("БИБЛИОТЕКА МОДОВ", "MOD LIBRARY"), 17., MINT));
                u.with_layout(Layout::right_to_left(Align::Center), |v| {
                    v.hyperlink_to("Nexus API ↗", "https://www.nexusmods.com/users/myaccount?tab=api");
                });
            });
            ui.label(tr!(
                "Nexus Free — скачайте архивы по ссылкам. Premium — вставьте личный API-ключ для автозагрузки.",
                "Nexus Free — use the links to download archives. Premium — enter your personal API key for automatic downloads."
            ));
            ui.horizontal(|u| {
                if u.add(btn(tr!("Архивы…", "Archives…"), false)).clicked() {
                    if let Some(d) = rfd::FileDialog::new().pick_folder() {
                        lib.folder = d;
                    }
                }
                u.label(lib.folder.file_name().unwrap_or_default().to_string_lossy()).on_hover_text(lib.folder.display().to_string());
                u.add(TextEdit::singleline(&mut lib.key).password(true).desired_width(330.).hint_text(tr!("Ключ Nexus · необязательно", "Nexus key · optional")));
            });
            let cat = catalog();
            ui.columns(3, |cols| {
                for (g, col) in cols.iter_mut().enumerate() {
                    let color = [MINT, PINK, GOLD][g];
                    Frame::NONE.fill(CARD).corner_radius(10).inner_margin(10).show(col, |v| {
                        v.set_min_width(v.available_width());
                        v.horizontal(|row| {
                            let mut all = online::GROUPS.iter().enumerate().filter(|(_, r)| cat[r.1].game == g).all(|(i, _)| lib.enabled[i]);
                            if row.checkbox(&mut all, title(GAMES[g].0, 18., color)).changed() {
                                for (i, r) in online::GROUPS.iter().enumerate() {
                                    if cat[r.1].game == g {
                                        lib.enabled[i] = all
                                    }
                                }
                            }
                        });
                        for (i, (name, a, b, n)) in online::GROUPS.iter().copied().enumerate() {
                            if cat[a].game != g {
                                continue;
                            }
                            v.horizontal(|row| {
                                row.checkbox(&mut lib.enabled[i], name);
                                row.with_layout(Layout::right_to_left(Align::Center), |right| {
                                    if (a..b).all(|id| self.pool.contains_key(&id)) {
                                        right.colored_label(MINT, "OK");
                                    } else if n > 0 {
                                        right.hyperlink_to("Nexus", format!("https://www.nexusmods.com/grandtheftautothetrilogy/mods/{n}?tab=files"));
                                    } else if i == 0 {
                                        right.label(tr!("Локально", "Local"));
                                    } else {
                                        right.label("GitHub");
                                    }
                                });
                            });
                        }
                    });
                }
            });
            ui.horizontal(|u| {
                if u.add_enabled(lib.enabled.contains(&true), btn(tr!("Собрать набор", "Get selected mods"), true)).clicked() {
                    let flags = lib.enabled;
                    let folder = lib.folder.clone();
                    let key = std::mem::take(&mut lib.key);
                    let progress = lib.progress.clone();
                    *progress.lock().unwrap() = Default::default();
                    let pool = self.pool.clone();
                    lib.report.clear();
                    job = Some(move || online::collect(&pool, flags, folder, key, progress).map(|(p, r)| Done::Online(p, r)));
                }
                u.label(tr!("Сначала локальные файлы и кеш, затем сеть.", "Local files and cache first, then online sources."));
            });
        });
        if let Some(task) = job {
            self.job(ctx, task);
        }
        if ready {
            ScrollArea::vertical().max_height(90.).show(ui, |u| {
                u.label(if self.lib.report.is_empty() {
                    tr!("После сборки проверьте состав и подтвердите установку на главном экране.", "Review the resulting set before confirming installation on the main screen.")
                } else {
                    &self.lib.report
                });
            });
        } else {
            let (r, text) = self.lib.progress.lock().unwrap().clone();
            ui.add(ProgressBar::new(r).text(text).animate(true));
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        if let Some(rx) = &self.busy {
            if let Ok(r) = rx.try_recv() {
                self.busy = None;
                self.status = match r {
                    Ok(Done::Loaded(p)) => {
                        self.pack = Arc::new(p);
                        self.pool = self.pack.clone();
                        self.lib.report.clear();
                        self.update_selection();
                        localized!(
                            "Проверено файлов: {}. Укажите папку назначения.",
                            "Verified {} files. Choose a destination.",
                            self.pack.len()
                        )
                    }
                    Ok(Done::Online(p, r)) => {
                        let mut msg = localized!("Готово файлов: {}", "Files ready: {}", p.len());
                        if !r.is_empty() {
                            msg.push_str(tr!(" · Пропущено: ", " · Skipped: "));
                            msg.push_str(&r);
                        }
                        self.lib.report = msg.clone();
                        if !p.is_empty() {
                            Arc::make_mut(&mut self.pool).extend(p.clone());
                            self.pack = Arc::new(p);
                            self.update_selection();
                            self.lib.open = false;
                        } else {
                            msg.push_str(tr!(
                                " · Прежний набор сохранён",
                                " · Previous set retained"
                            ));
                            self.lib.report = msg.clone();
                        }
                        msg
                    }
                    Ok(Done::Report(s)) => s,
                    Err(e) => {
                        let msg = localized!("Ошибка: {e}", "Error: {e}");
                        self.lib.report = msg.clone();
                        msg
                    }
                };
            }
        }
        let cat = catalog();
        let ready = self.busy.is_none();
        let populated = !self.pack.is_empty();
        CentralPanel::default()
            .frame(Frame::NONE.fill(INK).inner_margin(26))
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing = vec2(9., 9.);
                ui.horizontal(|u| {
                    for color in [MINT, PINK, GOLD] {
                        let (r, _) = u.allocate_exact_size(vec2(5., 23.), Sense::hover());
                        u.painter().line_segment(
                            [r.left_bottom(), r.right_top()],
                            Stroke::new(4.0_f32, color),
                        );
                    }
                    u.label(title("TRILOGY  CLASSIC", 25., Color32::WHITE));
                    u.with_layout(Layout::right_to_left(Align::Center), |v| {
                        if v.add_enabled(ready, btn(tr!("EN", "RU"), false)).clicked() {
                            EN.fetch_xor(true, Ordering::Relaxed);
                            self.status = hint(&self.pack);
                        }
                        v.label(title("v1.1.0   /   WINDOWS  x64", 12., MUTED));
                    });
                });
                ui.label(title(
                    tr!(
                        "Установщик модов  ·  The Definitive Edition",
                        "Mod installer  ·  The Definitive Edition"
                    ),
                    16.,
                    MUTED,
                ));
                ui.add_space(6.);
                if self.lib.open {
                    self.library_ui(ctx, ui);
                    return;
                }
                ui.add_enabled_ui(ready && self.confirm.is_none(), |ui| {
                    ui.horizontal(|u| {
                        if u.add(btn(tr!("Моды", "Mods"), true)).clicked() {
                            self.lib.open = true;
                        }
                        if u.add(btn(tr!("Источник", "Source"), false))
                            .on_hover_text(tr!(
                                "Выбрать папку с модами вместо встроенного набора",
                                "Replace the embedded set with mods from a folder"
                            ))
                            .clicked()
                        {
                            if let Some(path) = rfd::FileDialog::new()
                                .set_title(tr!(
                                    "Распакованные моды или папка трилогии",
                                    "Extracted mods or trilogy folder"
                                ))
                                .pick_folder()
                            {
                                self.job(ctx, move || scan(&path).map(Done::Loaded));
                            }
                        }
                        u.label(title(
                            &localized!(
                                "Файлы модов: {} / {}   ·   {:.1} МБ",
                                "Mod files: {} / {}   ·   {:.1} MiB",
                                self.pack.len(),
                                cat.len(),
                                self.pack.values().map(Vec::len).sum::<usize>() as f64 / 1048576.
                            ),
                            14.,
                            MINT,
                        ));
                        u.with_layout(Layout::right_to_left(Align::Center), |v| {
                            if v.add_enabled(populated, btn(tr!("Собрать EXE", "Build EXE"), false))
                                .clicked()
                            {
                                if let Some(path) = rfd::FileDialog::new()
                                    .set_file_name("Trilogy-Classic-Offline.exe")
                                    .save_file()
                                {
                                    let pack = self.pack.clone();
                                    self.job(ctx, move || {
                                        bundle(&path, &pack)?;
                                        Ok(Done::Report(
                                            tr!(
                                                "Автономный EXE проверен и сохранён.",
                                                "Offline EXE verified and saved."
                                            )
                                            .into(),
                                        ))
                                    });
                                }
                            }
                        });
                    });
                    ui.add_space(3.);
                    ui.label(title(tr!("ПАПКА НАЗНАЧЕНИЯ", "DESTINATION"), 12., MUTED));
                    ui.horizontal(|u| {
                        let w = u.available_width() - 114.;
                        if u.add_sized(
                            [w, 35.],
                            TextEdit::singleline(&mut self.root)
                                .font(FontId::proportional(16.))
                                .margin(Margin::same(8))
                                .hint_text(tr!(
                                    "Папка трилогии или одной игры",
                                    "Trilogy folder or a single game folder"
                                )),
                        )
                        .changed()
                        {
                            self.update_selection();
                        }
                        if u.add(btn(tr!("Обзор…", "Browse…"), false)).clicked() {
                            if let Some(p) = rfd::FileDialog::new().pick_folder() {
                                self.root = p.display().to_string();
                                self.update_selection();
                            }
                        }
                    });
                    ui.add_space(5.);
                    ui.columns(3, |cols| {
                        for (i, u) in cols.iter_mut().enumerate() {
                            let color = [MINT, PINK, GOLD][i];
                            let found = installed(Path::new(&self.root), i);
                            let n = self.pack.keys().filter(|&&id| cat[id].game == i).count();
                            let total = cat.iter().filter(|e| e.game == i).count();
                            let sel = self.selected[i];
                            Frame::NONE
                                .fill(CARD)
                                .stroke(Stroke::new(1.0_f32, if sel { color } else { CARD }))
                                .corner_radius(10)
                                .inner_margin(12)
                                .show(u, |v| {
                                    skyline(v, i, color);
                                    v.horizontal(|row| {
                                        row.add_enabled(
                                            found
                                                && (n > 0
                                                    || install::has_backup(
                                                        Path::new(&self.root),
                                                        i,
                                                    )),
                                            Checkbox::without_text(&mut self.selected[i]),
                                        );
                                        row.label(title(
                                            ["GTA III", "Vice City", "San Andreas"][i],
                                            21.,
                                            color,
                                        ));
                                    });
                                    v.label(title(
                                        if n == total {
                                            ["PS2 ReShade + REST", "Classic Renderer", "SkyGfxDE"]
                                                [i]
                                        } else {
                                            tr!("Выборочный набор", "Custom selection")
                                        },
                                        15.,
                                        Color32::WHITE,
                                    ));
                                    v.label(title(
                                        if n == total {
                                            [
                                                tr!(
                                                    "Клод · радар · звуки",
                                                    "Claude · radar · audio"
                                                ),
                                                tr!(
                                                    "Томми · радар · звуки",
                                                    "Tommy · radar · audio"
                                                ),
                                                tr!(
                                                    "PS2 Restorations · казино",
                                                    "PS2 Restorations · casino"
                                                ),
                                            ][i]
                                        } else {
                                            tr!("Состав по каталогу", "See catalog for details")
                                        },
                                        13.,
                                        MUTED,
                                    ));
                                    v.separator();
                                    v.label(title(
                                        &format!(
                                            "{}  ·  {n}/{total}",
                                            if found {
                                                tr!("Игра найдена", "Game found")
                                            } else {
                                                tr!("Не найдена", "Not found")
                                            }
                                        ),
                                        13.,
                                        if found { color } else { MUTED },
                                    ))
                                    .on_hover_text(
                                        self.pack
                                            .keys()
                                            .filter(|&&id| cat[id].game == i)
                                            .map(|&id| cat[id].path)
                                            .collect::<Vec<_>>()
                                            .join("\n"),
                                    );
                                });
                        }
                    });
                    ui.add_space(5.);
                    ui.horizontal(|u| {
                        let any = self.selected.contains(&true);
                        for (action, name) in [
                            (1, tr!("Установить", "Install")),
                            (0, tr!("Проверить", "Verify")),
                            (2, tr!("Откатить", "Roll back")),
                        ] {
                            if u.add_enabled(
                                any && (populated || action == 2),
                                btn(name, action == 1),
                            )
                            .clicked()
                            {
                                self.confirm = Some(action);
                            }
                        }
                        u.with_layout(Layout::right_to_left(Align::Center), |v| {
                            v.label(title(
                                tr!("Без игр и озвучки", "No games or voice packs"),
                                14.,
                                MUTED,
                            ));
                        });
                    });
                });
                if let Some(action) = self.confirm {
                    let mut go = action == 0;
                    if !go {
                        ui.horizontal_wrapped(|u| {
                            u.label(if action == 1 {
                                tr!(
                                    "Заменить совпадающие пути с резервной копией?",
                                    "Back up and replace matching files?"
                                )
                            } else {
                                tr!(
                                    "Вернуть файлы до установки?",
                                    "Restore files to their previous state?"
                                )
                            });
                            if u.add(btn(tr!("Да", "Yes"), true)).clicked() {
                                go = true
                            }
                            if u.add(btn(tr!("Отмена", "Cancel"), false)).clicked() {
                                self.confirm = None;
                            }
                        });
                    }
                    if go {
                        self.confirm = None;
                        let root = PathBuf::from(&self.root);
                        let selected = self.selected;
                        let pack = self.pack.clone();
                        self.job(ctx, move || {
                            let mut messages = vec![];
                            for i in 0..3 {
                                if selected[i] {
                                    messages.push(format!(
                                        "{} — {}",
                                        GAMES[i].0,
                                        install::run(&root, i, &pack, action).unwrap_or_else(
                                            |e| localized!("Ошибка: {e}", "Error: {e}")
                                        )
                                    ))
                                }
                            }
                            Ok(Done::Report(messages.join("\n")))
                        });
                    }
                } else {
                    ui.separator();
                    if !ready {
                        ui.spinner();
                    }
                    ScrollArea::vertical().max_height(105.).show(ui, |u| {
                        u.label(title(&self.status, 15., MUTED));
                    });
                }
            });
        let area = ctx.screen_rect();
        ctx.layer_painter(LayerId::background()).text(
            area.left_bottom() + vec2(26., -14.),
            Align2::LEFT_BOTTOM,
            "GTA III / SA   ·   Classic Lighting: OFF      /      VC   ·   F7      /      SA   ·   Ctrl + Shift + M",
            FontId::proportional(13.),
            MUTED,
        );
        if self.preview {
            self.frame += 1;
            if self.frame == 4 {
                ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
            }
            ctx.request_repaint();
            {
                for e in ctx.input(|i| i.events.clone()) {
                    if let Event::Screenshot { image, .. } = e {
                        let data: Vec<u8> =
                            image.pixels.iter().flat_map(|p| p.to_array()).collect();
                        image::save_buffer(
                            "preview.png",
                            &data,
                            image.width() as u32,
                            image.height() as u32,
                            image::ColorType::Rgba8,
                        )
                        .unwrap();
                        ctx.send_viewport_cmd(ViewportCommand::Close);
                    }
                }
            }
        }
    }
}
fn cli(args: &[std::ffi::OsString]) -> Result<()> {
    match args[1].to_str() {
        Some("--pack") if args.len() == 4 => {
            bundle(Path::new(&args[3]), &scan(Path::new(&args[2]))?)
        }
        Some("--test-bundle") if args.len() == 3 => {
            let p = decode(&fs::read(&args[2])?)?;
            if p.len() != catalog().len() {
                return Err(err("Incomplete"));
            }
            Ok(())
        }
        _ => Err(err("Usage: --pack SOURCE OUTPUT.exe | --test-bundle FILE")),
    }
}
fn hint(pack: &Pack) -> String {
    if pack.is_empty() {
        tr!(
            "Откройте «Моды» для загрузки или «Источник» для импорта готового профиля.",
            "Open Mods to download files or Source to import an existing profile."
        )
    } else {
        tr!(
            "Закройте выбранные игры. Перед заменой файлов будет создана резервная копия.",
            "Close the selected games. Existing files will be backed up before replacement."
        )
    }
    .into()
}
fn main() {
    let args: Vec<_> = std::env::args_os().collect();
    EN.store(args.iter().any(|a| a == "--en"), Ordering::Relaxed);
    let preview = args.get(1).is_some_and(|s| s == "--preview");
    if args.len() > 1 && !preview && args[1] != "--en" {
        if let Err(e) = cli(&args) {
            eprintln!("{e}");
            std::process::exit(1)
        }
        return;
    }
    let raw = fs::read(std::env::current_exe().unwrap()).unwrap();
    let pack = match decode(&raw) {
        Ok(p) => p,
        Err(e) => {
            rfd::MessageDialog::new()
                .set_description(e.to_string())
                .show();
            return;
        }
    };
    drop(raw);
    let root = r"C:\Games\GTA - The Trilogy - DE";
    let mut app = App {
        lib: online::Library {
            open: args.iter().any(|a| a == "--library"),
            ..Default::default()
        },
        pool: Arc::default(),
        root: if Path::new(root).is_dir() || preview {
            root.into()
        } else {
            String::new()
        },
        selected: [false; 3],
        status: hint(&pack),
        pack: Arc::new(pack),
        confirm: None,
        busy: None,
        preview,
        frame: 0,
    };
    app.pool = app.pack.clone();
    app.update_selection();
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../docs/icon.png")).unwrap();
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_inner_size([900., 620.])
            .with_min_inner_size([860., 610.])
            .with_icon(icon),
        ..Default::default()
    };
    eframe::run_native(
        "Trilogy Classic",
        options,
        Box::new(|cc| {
            cc.egui_ctx.set_visuals(Visuals::dark());
            Ok(Box::new(app))
        }),
    )
    .unwrap();
}
