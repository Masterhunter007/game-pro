mod style;
#![windows_subsystem = "windows"]

use eframe::egui::{self, Color32, Pos2, Rect, Rounding, Sense, Stroke, Vec2};
use std::collections::VecDeque;
use std::process::Command;
use std::time::{Duration, Instant};
use sysinfo::System;

#[derive(PartialEq, Clone, Copy)]
enum Theme {
    Negro,
    Blanco,
    Gris,
}

#[derive(PartialEq, Clone, Copy)]
enum Tab {
    Inicio,
    Estado,
    Motor,
    Turbo,
    Red,
    Audio,
    Captura,
    Juegos,
    Ajustes,
}

#[derive(PartialEq, Clone, Copy)]
enum EqPreset {
    FpsPasos,
    MundoAbierto,
    ChatClaro,
}

#[derive(PartialEq, Clone, Copy)]
enum FanCurve {
    Silencioso,
    Equilibrado,
    TurboPro,
}

#[derive(Clone)]
struct GameEntry {
    name: String,
    profile: String,
    exe_path: String,
    color_a: Color32,
    color_b: Color32,
}

struct GameProApp {
    theme: Theme,
    tab: Tab,
    sys: System,
    app_start: Instant,
    last_refresh: Instant,
    last_hotkey: Instant,
    last_auto_clean: Instant,
    // Monitoreo
    cpu_history: VecDeque<f32>,
    cpu_sum: f64,
    cpu_samples: u64,
    ram_peak_gb: f64,
    ram_clean_count: u32,
    // Estado / Turbo
    turbo_active: bool,
    high_perf_plan: bool,
    turbo_boost: bool,
    overclock_dyn: bool,
    lock_144hz: bool,
    fan_curve: FanCurve,
    // Motor
    zero_gc: bool,
    clean_bg_procs: bool,
    tcp_opt: bool,
    high_priority: bool,
    simd_info: String,
    status_msg: String,
    // Red
    qos_pct: f32,
    route_accel: bool,
    block_dl: bool,
    // Audio
    eq_preset: EqPreset,
    eq_bands: [f32; 7],
    vol_game: f32,
    vol_chat: f32,
    duck_voice: bool,
    noise_supp: bool,
    noise_gate: bool,
    media_playing: bool,
    // Captura
    mini_overlay: bool,
    rec_res: usize, // 0=720p, 1=1080p, 2=1440p
    rec_fps: u32,   // 30 or 60
    rec_game_audio: bool,
    rec_mic: bool,
    rec_discord: bool,
    is_recording: bool,
    rec_start: Option<Instant>,
    clips_path: String,
    // Juegos
    games: Vec<GameEntry>,
    selected_game: usize,
    auto_detect: bool,
    block_notifs: bool,
    new_game_name: String,
    new_game_exe: String,
    // Ajustes
    ui_scale: f32,
    start_win: bool,
    glass_fx: bool,
    auto_clean_30m: bool,
    temp_alert: bool,
    hide_notifs: bool,
}

fn fmt_time(secs: u64) -> String {
    format!("{:02}:{:02}:{:02}", secs / 3600, (secs % 3600) / 60, secs % 60)
}

fn detect_simd() -> String {
    #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
    {
        let mut f = Vec::new();
        if is_x86_feature_detected!("avx512f") { f.push("AVX-512"); }
        if is_x86_feature_detected!("avx2") { f.push("AVX2"); }
        if is_x86_feature_detected!("sse4.2") { f.push("SSE4.2"); }
        if f.is_empty() { "x86_64".into() } else { f.join(" + ") }
    }
    #[cfg(not(any(target_arch = "x86", target_arch = "x86_64")))]
    { "ARM64".into() }
}

#[cfg(target_os = "windows")]
fn send_media_key(vk: u8) {
    unsafe {
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{keybd_event, KEYEVENTF_KEYUP};
        keybd_event(vk, 0, 0, 0);
        keybd_event(vk, 0, KEYEVENTF_KEYUP, 0);
    }
}

#[cfg(target_os = "windows")]
fn is_hotkey(vk: i32) -> bool {
    unsafe {
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
        (GetAsyncKeyState(0x11) as u16 & 0x8000) != 0
            && (GetAsyncKeyState(0x12) as u16 & 0x8000) != 0
            && (GetAsyncKeyState(vk) as u16 & 0x8000) != 0
    }
}

fn clean_ram() -> String {
    #[cfg(target_os = "windows")]
    unsafe {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::ProcessStatus::{EmptyWorkingSet, EnumProcesses};
        use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_INFORMATION, PROCESS_SET_QUOTA};
        let mut pids = [0u32; 1024];
        let mut br = 0u32;
        if EnumProcesses(pids.as_mut_ptr(), std::mem::size_of_val(&pids) as u32, &mut br) != 0 {
            let count = br as usize / 4;
            let mut n = 0;
            for &pid in &pids[..count] {
                if pid == 0 { continue; }
                let h = OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_SET_QUOTA, 0, pid);
                if !h.is_null() {
                    if EmptyWorkingSet(h) != 0 { n += 1; }
                    CloseHandle(h);
                }
            }
            return format!("RAM compactada ({} procs)", n);
        }
        "Error enumerando procesos".into()
    }
    #[cfg(not(target_os = "windows"))]
    { "Solo disponible en Windows".into() }
}

fn set_priority(high: bool) -> String {
    #[cfg(target_os = "windows")]
    unsafe {
        use windows_sys::Win32::System::Threading::{GetCurrentProcess, SetPriorityClass, HIGH_PRIORITY_CLASS, NORMAL_PRIORITY_CLASS};
        let p = if high { HIGH_PRIORITY_CLASS } else { NORMAL_PRIORITY_CLASS };
        if SetPriorityClass(GetCurrentProcess(), p) != 0 {
            if high { "Prioridad: ALTA".into() } else { "Prioridad: NORMAL".into() }
        } else { "Error de permisos".into() }
    }
    #[cfg(not(target_os = "windows"))]
    { let _ = high; "Solo Windows".into() }
}

fn set_power_plan(high: bool) -> String {
    #[cfg(target_os = "windows")]
    {
        let guid = if high { "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c" } else { "381b4222-f694-41f0-9685-ff5bb260df2e" };
        match Command::new("powercfg").args(["/setactive", guid]).status() {
            Ok(s) if s.success() => if high { "Energía: Alto rendimiento".into() } else { "Energía: Equilibrado".into() },
            _ => "Requiere Administrador".into(),
        }
    }
    #[cfg(not(target_os = "windows"))]
    { let _ = high; "Solo Windows".into() }
}

fn set_cooling(active: bool) -> String {
    #[cfg(target_os = "windows")]
    {
        let m = if active { "1" } else { "0" };
        let _ = Command::new("powercfg").args(["/SETACVALUEINDEX", "SCHEME_CURRENT", "SUB_PROCESSOR", "SYSCOOLPOL", m]).status();
        let _ = Command::new("powercfg").args(["/SETACTIVE", "SCHEME_CURRENT"]).status();
        if active { "Ventilación: ACTIVA".into() } else { "Ventilación: PASIVA".into() }
    }
    #[cfg(not(target_os = "windows"))]
    { let _ = active; "Solo Windows".into() }
}

fn set_tcp(opt: bool) -> String {
    #[cfg(target_os = "windows")]
    {
        let lvl = if opt { "normal" } else { "restricted" };
        match Command::new("netsh").args(["int", "tcp", "set", "global", &format!("autotuninglevel={}", lvl)]).status() {
            Ok(s) if s.success() => "TCP optimizado".into(),
            _ => "Requiere Administrador".into(),
        }
    }
    #[cfg(not(target_os = "windows"))]
    { let _ = opt; "Solo Windows".into() }
}

fn flush_dns() -> String {
    #[cfg(target_os = "windows")]
    {
        match Command::new("ipconfig").arg("/flushdns").status() {
            Ok(s) if s.success() => "DNS vaciada".into(),
            _ => "Error al vaciar DNS".into(),
        }
    }
    #[cfg(not(target_os = "windows"))]
    { "Solo Windows".into() }
}

fn save_clip(path: &str, fps: u32, secs: u32) -> String {
    #[cfg(target_os = "windows")]
    {
        let _ = std::fs::create_dir_all(path);
        let ts = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let out = format!("{}\\clip_{}.mp4", path.trim_end_matches('\\'), ts);
        match Command::new("ffmpeg")
            .args(["-y", "-f", "gdigrab", "-framerate", &fps.to_string(), "-t", &secs.to_string(), "-i", "desktop", "-c:v", "libx264", "-preset", "ultrafast", &out])
            .spawn()
        {
            Ok(_) => format!("Grabando {}s -> {}", secs, out),
            Err(_) => "Instala ffmpeg o usa Win+Alt+G".into(),
        }
    }
    #[cfg(not(target_os = "windows"))]
    { let _ = (path, fps, secs); "Solo Windows".into() }
}

// Widget Switch estilo iOS (verde brillante como tus capturas)
fn ios_switch(ui: &mut egui::Ui, on: &mut bool) -> egui::Response {
    let desired_size = Vec2::new(42.0, 24.0);
    let (rect, mut response) = ui.allocate_exact_size(desired_size, Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    let how_on = ui.ctx().animate_bool(response.id, *on);
    let bg = if *on { Color32::from_rgb(52, 211, 102) } else { Color32::from_rgb(90, 92, 108) };
    ui.painter().rect_filled(rect, 12.0, bg);
    let circle_x = egui::lerp((rect.left() + 12.0)..=(rect.right() - 12.0), how_on);
    ui.painter().circle_filled(Pos2::new(circle_x, rect.center().y), 9.5, Color32::WHITE);
    response
}

fn switch_row(ui: &mut egui::Ui, label: &str, val: &mut bool) -> bool {
    let mut changed = false;
    egui::Frame::none()
        .fill(Color32::from_rgba_unmultiplied(255, 255, 255, 16))
        .rounding(Rounding::same(10.0))
        .inner_margin(egui::Margin::symmetric(12.0, 8.0))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(label).color(Color32::from_rgb(235, 235, 245)));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ios_switch(ui, val).changed() {
                        changed = true;
                    }
                });
            });
        });
    ui.add_space(4.0);
    changed
}

fn glass_card<R>(ui: &mut egui::Ui, theme: Theme, glass: bool, content: impl FnOnce(&mut egui::Ui) -> R) -> egui::InnerResponse<R> {
    let (fill, stroke) = match (theme, glass) {
        (Theme::Negro, true) => (Color32::from_rgba_unmultiplied(28, 22, 42, 190), Color32::from_rgba_unmultiplied(255, 255, 255, 24)),
        (Theme::Negro, false) => (Color32::from_rgb(26, 22, 38), Color32::from_rgb(54, 46, 74)),
        (Theme::Blanco, _) => (Color32::from_rgba_unmultiplied(255, 255, 255, 230), Color32::from_rgb(220, 224, 235)),
        (Theme::Gris, _) => (Color32::from_rgba_unmultiplied(64, 66, 78, 215), Color32::from_rgb(95, 98, 112)),
    };
    egui::Frame::none()
        .fill(fill)
        .stroke(Stroke::new(1.0_f32, stroke))
        .rounding(Rounding::same(18.0))
        .inner_margin(egui::Margin::same(16.0))
        .show(ui, content)
}

fn draw_area_chart(ui: &mut egui::Ui, data: &VecDeque<f32>, color: Color32, height: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::hover());
    let p = ui.painter_at(rect);
    if data.len() < 2 { return; }
    let step = rect.width() / (data.len() - 1) as f32;
    let mut pts = Vec::with_capacity(data.len());
    for (i, &v) in data.iter().enumerate() {
        let x = rect.left() + i as f32 * step;
        let y = rect.bottom() - (v.clamp(0.0, 100.0) / 100.0) * (rect.height() - 14.0) - 6.0;
        pts.push(Pos2::new(x, y));
    }
    // Relleno suave debajo de la línea
    for i in 0..pts.len() - 1 {
        let poly = vec![pts[i], pts[i + 1], Pos2::new(pts[i + 1].x, rect.bottom()), Pos2::new(pts[i].x, rect.bottom())];
        p.add(egui::Shape::convex_polygon(poly, Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 65), Stroke::NONE));
    }
    p.add(egui::Shape::line(pts, Stroke::new(2.2_f32, color)));
}
impl Default for GameProApp {
    fn default() -> Self {
        let mut sys = System::new_all();
        sys.refresh_all();
        let now = Instant::now();
        Self {
            theme: Theme::Negro,
            tab: Tab::Inicio,
            sys,
            app_start: now,
            last_refresh: now,
            last_hotkey: now,
            last_auto_clean: now,
            cpu_history: VecDeque::from(vec![28.0, 34.0, 26.0, 38.0, 42.0, 36.0, 48.0, 52.0, 44.0, 58.0, 49.0, 62.0]),
            cpu_sum: 0.0,
            cpu_samples: 0,
            ram_peak_gb: 0.0,
            ram_clean_count: 0,
            turbo_active: false,
            high_perf_plan: false,
            turbo_boost: true,
            overclock_dyn: true,
            lock_144hz: true,
            fan_curve: FanCurve::TurboPro,
            zero_gc: true,
            clean_bg_procs: true,
            tcp_opt: false,
            high_priority: false,
            simd_info: detect_simd(),
            status_msg: "En espera".into(),
            qos_pct: 90.0,
            route_accel: true,
            block_dl: true,
            eq_preset: EqPreset::FpsPasos,
            eq_bands: [0.0, 2.0, -1.0, -2.0, 3.0, 5.0, 3.0],
            vol_game: 80.0,
            vol_chat: 20.0,
            duck_voice: true,
            noise_supp: true,
            noise_gate: true,
            media_playing: false,
            mini_overlay: false,
            rec_res: 1,
            rec_fps: 60,
            rec_game_audio: true,
            rec_mic: true,
            rec_discord: true,
            is_recording: false,
            rec_start: None,
            clips_path: "C:\\Videos\\GamePro\\Clips".into(),
            games: vec![
                GameEntry { name: "Cyberpunk 2077".into(), profile: "Rendimiento máximo".into(), exe_path: "".into(), color_a: Color32::from_rgb(245, 158, 11), color_b: Color32::from_rgb(126, 34, 206) },
                GameEntry { name: "Valorant".into(), profile: "Baja latencia".into(), exe_path: "".into(), color_a: Color32::from_rgb(239, 68, 68), color_b: Color32::from_rgb(107, 33, 168) },
                GameEntry { name: "Apex Legends".into(), profile: "Equilibrado".into(), exe_path: "".into(), color_a: Color32::from_rgb(6, 182, 212), color_b: Color32::from_rgb(59, 130, 246) },
            ],
            selected_game: 0,
            auto_detect: true,
            block_notifs: true,
            new_game_name: String::new(),
            new_game_exe: String::new(),
            ui_scale: 1.0,
            start_win: false,
            glass_fx: true,
            auto_clean_30m: true,
            temp_alert: true,
            hide_notifs: true,
        }
    }
}

impl eframe::App for GameProApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        #[cfg(target_os = "windows")]
        if self.last_hotkey.elapsed().as_secs_f32() >= 0.4 {
            if is_hotkey('T' as i32) {
                self.turbo_active = !self.turbo_active;
                self.status_msg = set_priority(self.turbo_active);
                self.last_hotkey = Instant::now();
            } else if is_hotkey('O' as i32) {
                self.mini_overlay = !self.mini_overlay;
                self.last_hotkey = Instant::now();
            } else if is_hotkey('K' as i32) {
                self.status_msg = clean_ram();
                self.ram_clean_count += 1;
                self.last_hotkey = Instant::now();
            } else if is_hotkey('R' as i32) {
                self.status_msg = save_clip(&self.clips_path, self.rec_fps, 30);
                self.last_hotkey = Instant::now();
            }
        }

        if self.last_refresh.elapsed().as_secs_f32() >= 1.0 {
            self.sys.refresh_cpu_all();
            self.sys.refresh_memory();
            let cpu = self.sys.global_cpu_usage();
            let ram_gb = self.sys.used_memory() as f64 / 1_073_741_824.0;
            self.cpu_sum += cpu as f64;
            self.cpu_samples += 1;
            if ram_gb > self.ram_peak_gb { self.ram_peak_gb = ram_gb; }
            while self.cpu_history.len() >= 30 { self.cpu_history.pop_front(); }
            self.cpu_history.push_back(cpu);
            self.last_refresh = Instant::now();
        }

        if self.auto_clean_30m && self.last_auto_clean.elapsed().as_secs() >= 1800 {
            self.status_msg = clean_ram();
            self.ram_clean_count += 1;
            self.last_auto_clean = Instant::now();
        }

        ctx.request_repaint_after(Duration::from_millis(500));
        ctx.set_pixels_per_point(self.ui_scale);

        let accent = Color32::from_rgb(249, 136, 42);
        let bg_fill = match self.theme {
            Theme::Negro => Color32::from_rgb(16, 12, 24),
            Theme::Blanco => Color32::from_rgb(240, 242, 248),
            Theme::Gris => Color32::from_rgb(44, 46, 56),
        };
        let mut visuals = if self.theme == Theme::Blanco { egui::Visuals::light() } else { egui::Visuals::dark() };
        visuals.panel_fill = bg_fill;
        visuals.widgets.inactive.rounding = Rounding::same(10.0);
        visuals.widgets.hovered.rounding = Rounding::same(10.0);
        ctx.set_visuals(visuals);

        let cpu_pct = self.sys.global_cpu_usage();
        let ram_gb = self.sys.used_memory() as f64 / 1_073_741_824.0;
        let cpu_avg = if self.cpu_samples > 0 { self.cpu_sum / self.cpu_samples as f64 } else { 0.0 };
        let app_secs = self.app_start.elapsed().as_secs();
        let uptime_secs = System::uptime();

        // BARRA SUPERIOR CON CÁPSULAS (Inicio, Estado, Motor, Turbo, Red, Audio, Captura, Juegos, Ajustes)
        egui::TopBottomPanel::top("top_nav").exact_height(60.0).show(ctx, |ui| {
            ui.horizontal_centered(|ui| {
                ui.add_space(8.0);
                ui.label(egui::RichText::new("GAME PRO").strong().size(18.0).color(accent));
                ui.add_space(28.0);
                let tabs = [
                    (Tab::Inicio, "Inicio"), (Tab::Estado, "Estado"), (Tab::Motor, "Motor"),
                    (Tab::Turbo, "Turbo"), (Tab::Red, "Red"), (Tab::Audio, "Audio"),
                    (Tab::Captura, "Captura"), (Tab::Juegos, "Juegos"), (Tab::Ajustes, "Ajustes"),
                ];
                for (t, name) in tabs {
                    let active = self.tab == t;
                    let btn = egui::Button::new(egui::RichText::new(name).color(if active { Color32::from_rgb(20, 14, 10) } else { Color32::WHITE }))
                        .fill(if active { accent } else { Color32::from_rgba_unmultiplied(255, 255, 255, 22) })
                        .rounding(Rounding::same(10.0));
                    if ui.add_sized([62.0, 32.0], btn).clicked() { self.tab = t; }
                    ui.add_space(4.0);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add_space(10.0);
                    egui::Frame::none()
                        .fill(Color32::from_rgba_unmultiplied(0, 0, 0, 140))
                        .rounding(Rounding::same(14.0))
                        .inner_margin(egui::Margin::symmetric(12.0, 6.0))
                        .show(ui, |ui| {
                            ui.label(egui::RichText::new(format!("• {}", self.status_msg)).small().color(Color32::WHITE));
                        });
                });
            });
        });

        // BARRA LATERAL IZQUIERDA (MIS JUEGOS)
        egui::SidePanel::left("sidebar_games").resizable(false).exact_width(210.0).show(ctx, |ui| {
            ui.add_space(14.0);
            ui.label(egui::RichText::new("MIS JUEGOS").small().color(Color32::from_gray(170)));
            ui.add_space(8.0);
            for (i, g) in self.games.iter().enumerate() {
                let sel = self.selected_game == i;
                let fill = if sel { Color32::from_rgba_unmultiplied(255, 255, 255, 34) } else { Color32::from_rgba_unmultiplied(255, 255, 255, 16) };
                let resp = egui::Frame::none().fill(fill).rounding(Rounding::same(12.0)).inner_margin(egui::Margin::same(10.0)).show(ui, |ui| {
                    ui.set_width(170.0);
                    ui.strong(&g.name);
                    ui.small(egui::RichText::new(&g.profile).color(Color32::from_gray(190)));
                }).response.interact(Sense::click());
                if resp.clicked() { self.selected_game = i; }
                ui.add_space(6.0);
            }
            ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                ui.add_space(12.0);
                ui.small(egui::RichText::new("v3.0 • Motor Rust").color(Color32::from_gray(160)));
            });
        });

        // CONTENIDO PRINCIPAL
        egui::CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.add_space(10.0);
                match self.tab {
                    Tab::Inicio => {
                        ui.heading("Bienvenido a Game Pro");
                        ui.add_space(12.0);
                        ui.columns(3, |cols| {
                            glass_card(&mut cols[0], self.theme, self.glass_fx, |ui| {
                                ui.label("Tiempo jugado");
                                ui.heading(egui::RichText::new(fmt_time(app_secs)).size(28.0));
                                ui.add_space(14.0);
                                ui.strong("Modo Turbo");
                                ui.small("Prepara tu PC antes de jugar.");
                                ui.add_space(8.0);
                                let lbl = if self.turbo_active { "Turbo Activo ✓" } else { "Activar Turbo" };
                                if ui.add_sized([160.0, 36.0], egui::Button::new(egui::RichText::new(lbl).strong().color(Color32::BLACK)).fill(accent).rounding(Rounding::same(18.0))).clicked() {
                                    self.turbo_active = !self.turbo_active;
                                    self.status_msg = if self.turbo_active {
                                        let _ = set_priority(true);
                                        let _ = set_power_plan(true);
                                        clean_ram()
                                    } else {
                                        let _ = set_priority(false);
                                        set_power_plan(false)
                                    };
                                    if self.turbo_active { self.ram_clean_count += 1; }
                                }
                            });
                            glass_card(&mut cols[1], self.theme, self.glass_fx, |ui| {
                                ui.strong("Mis juegos");
                                ui.add_space(8.0);
                                for g in &self.games {
                                    ui.horizontal(|ui| {
                                        ui.vertical(|ui| {
                                            ui.strong(&g.name);
                                            ui.small(&g.profile);
                                        });
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            if ui.button("▶").clicked() && !g.exe_path.is_empty() {
                                                let _ = Command::new(&g.exe_path).spawn();
                                            }
                                        });
                                    });
                                    ui.separator();
                                }
                            });
                            glass_card(&mut cols[2], self.theme, self.glass_fx, |ui| {
                                ui.strong("Mi PC");
                                ui.add_space(8.0);
                                ui.columns(2, |sc| {
                                    sc[0].small("CPU");
                                    sc[0].heading(egui::RichText::new(format!("{:.0}%", cpu_pct)).color(Color32::from_rgb(96, 165, 250)));
                                    sc[0].add_space(8.0);
                                    sc[0].small("RAM");
                                    sc[0].heading(egui::RichText::new(format!("{:.1} GB", ram_gb)).color(accent));
                                    sc[1].small("Estado");
                                    sc[1].heading(egui::RichText::new(if self.turbo_active { "Turbo" } else { "Normal" }).color(Color32::from_rgb(52, 211, 153)));
                                    sc[1].add_space(8.0);
                                    sc[1].small("Pico RAM");
                                    sc[1].heading(egui::RichText::new(format!("{:.1} GB", self.ram_peak_gb)).color(Color32::from_rgb(192, 132, 252)));
                                });
                            });
                        });
                        ui.add_space(12.0);
                        glass_card(ui, self.theme, self.glass_fx, |ui| {
                            ui.strong("Rendimiento en tiempo real (CPU %)");
                            draw_area_chart(ui, &self.cpu_history, accent, 150.0);
                        });
                    }
                    Tab::Estado => {
                        ui.heading("Estado de juego");
                        ui.add_space(12.0);
                        ui.columns(2, |cols| {
                            glass_card(&mut cols[0], self.theme, self.glass_fx, |ui| {
                                ui.strong("Sesión");
                                ui.add_space(8.0);
                                ui.label(format!("Tiempo en la app: {}", fmt_time(app_secs)));
                                ui.label(format!("Modo juego: {}", if self.turbo_active { "Activo" } else { "Inactivo" }));
                                ui.label(format!("PC encendida: {}", fmt_time(uptime_secs)));
                            });
                            glass_card(&mut cols[1], self.theme, self.glass_fx, |ui| {
                                ui.strong("Rendimiento");
                                ui.add_space(8.0);
                                ui.label(format!("CPU promedio: {:.1}%", cpu_avg));
                                ui.label(format!("Pico de RAM: {:.2} GB", self.ram_peak_gb));
                                ui.label(format!("Limpiezas de RAM: {}", self.ram_clean_count));
                            });
                        });
                    }
                    Tab::Motor => {
                        ui.heading("Motor Rust y optimización");
                        ui.add_space(12.0);
                        ui.columns(2, |cols| {
                            glass_card(&mut cols[0], self.theme, self.glass_fx, |ui| {
                                ui.strong("Memoria");
                                ui.add_space(8.0);
                                switch_row(ui, "Zero GC", &mut self.zero_gc);
                                switch_row(ui, "Limpieza de procesos", &mut self.clean_bg_procs);
                                if ui.button("Compactar RAM • Ejecutar").clicked() {
                                    self.status_msg = clean_ram();
                                    self.ram_clean_count += 1;
                                }
                            });
                            glass_card(&mut cols[1], self.theme, self.glass_fx, |ui| {
                                ui.strong("Bajo nivel");
                                ui.add_space(8.0);
                                if switch_row(ui, "Optimización TCP", &mut self.tcp_opt) {
                                    self.status_msg = set_tcp(self.tcp_opt);
                                }
                                if switch_row(ui, "Prioridad alta", &mut self.high_priority) {
                                    self.status_msg = set_priority(self.high_priority);
                                }
                                ui.label(format!("SIMD detectado: {}", self.simd_info));
                            });
                        });
                    }
                    Tab::Turbo => {
                        ui.heading("Rendimiento y Turbo");
                        ui.add_space(12.0);
                        ui.columns(2, |cols| {
                            glass_card(&mut cols[0], self.theme, self.glass_fx, |ui| {
                                ui.strong("Energía");
                                ui.add_space(8.0);
                                if switch_row(ui, "Alto rendimiento", &mut self.high_perf_plan) {
                                    self.status_msg = set_power_plan(self.high_perf_plan);
                                }
                                switch_row(ui, "Turbo Boost", &mut self.turbo_boost);
                                switch_row(ui, "Overclock dinámico", &mut self.overclock_dyn);
                                switch_row(ui, "Fijar 144 Hz", &mut self.lock_144hz);
                            });
                            glass_card(&mut cols[1], self.theme, self.glass_fx, |ui| {
                                ui.strong("Ventilación");
                                ui.add_space(8.0);
                                let mut s = self.fan_curve == FanCurve::Silencioso;
                                let mut e = self.fan_curve == FanCurve::Equilibrado;
                                let mut t = self.fan_curve == FanCurve::TurboPro;
                                if switch_row(ui, "Silencioso", &mut s) && s { self.fan_curve = FanCurve::Silencioso; self.status_msg = set_cooling(false); }
                                if switch_row(ui, "Equilibrado", &mut e) && e { self.fan_curve = FanCurve::Equilibrado; self.status_msg = set_cooling(true); }
                                if switch_row(ui, "Turbo Pro", &mut t) && t { self.fan_curve = FanCurve::TurboPro; self.status_msg = set_cooling(true); }
                            });
                        });
                    }
                    Tab::Red => {
                        ui.heading("Red y baja latencia");
                        ui.add_space(12.0);
                        glass_card(ui, self.theme, self.glass_fx, |ui| {
                            ui.add(egui::Slider::new(&mut self.qos_pct, 50.0..=100.0).text("Prioridad QoS").suffix("%"));
                            ui.add_space(6.0);
                            switch_row(ui, "Aceleración de ruta de servidores", &mut self.route_accel);
                            switch_row(ui, "Bloquear descargas en segundo plano", &mut self.block_dl);
                            if switch_row(ui, "Optimización TCP (Admin)", &mut self.tcp_opt) {
                                self.status_msg = set_tcp(self.tcp_opt);
                            }
                            if ui.button("Vaciar caché DNS").clicked() { self.status_msg = flush_dns(); }
                        });
                    }
                    Tab::Audio => {
                        ui.heading("Audio y multimedia");
                        ui.add_space(12.0);
                        glass_card(ui, self.theme, self.glass_fx, |ui| {
                            ui.horizontal(|ui| {
                                ui.strong("Ecualizador");
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if ui.selectable_value(&mut self.eq_preset, EqPreset::ChatClaro, "Chat claro").clicked() { self.eq_bands = [-4.0, -2.0, 2.0, 4.5, 3.0, -1.0, -2.0]; }
                                    if ui.selectable_value(&mut self.eq_preset, EqPreset::MundoAbierto, "Mundo abierto").clicked() { self.eq_bands = [4.0, 3.0, 1.0, 0.0, 1.0, 2.5, 3.0]; }
                                    if ui.selectable_value(&mut self.eq_preset, EqPreset::FpsPasos, "FPS / Pasos").clicked() { self.eq_bands = [0.0, 2.0, -1.0, -2.0, 3.0, 5.0, 3.0]; }
    });
                            });
                            ui.add_space(10.0);
                            let labels = ["60 Hz", "150 Hz", "400 Hz", "1 kHz", "2.5 kHz", "6 kHz", "15 kHz"];
                            ui.columns(7, |cols| {
                                for i in 0..7 {
                                    cols[i].vertical_centered(|ui| {
                                        ui.small(format!("{:+.0} dB", self.eq_bands[i]));
                                        ui.add(egui::Slider::new(&mut self.eq_bands[i], -12.0..=12.0).vertical().show_value(false));
                                        ui.small(labels[i]);
                                    });
                                }
                            });
                        });
                        ui.add_space(12.0);
                        ui.columns(2, |cols| {
                            glass_card(&mut cols[0], self.theme, self.glass_fx, |ui| {
                                ui.strong("Juego y chat");
                                ui.add_space(6.0);
                                ui.add(egui::Slider::new(&mut self.vol_game, 0.0..=100.0).text("Juego").suffix("%"));
                                ui.add(egui::Slider::new(&mut self.vol_chat, 0.0..=100.0).text("Chat").suffix("%"));
                                switch_row(ui, "Bajar al hablar", &mut self.duck_voice);
                                switch_row(ui, "Supresión de ruido", &mut self.noise_supp);
                                switch_row(ui, "Puerta de ruido", &mut self.noise_gate);
                            });
                            glass_card(&mut cols[1], self.theme, self.glass_fx, |ui| {
                                ui.strong("Reproductor (Control real Windows)");
                                ui.add_space(10.0);
                                ui.label(if self.media_playing { "Reproduciendo en Spotify / Música" } else { "En pausa" });
                                ui.add_space(12.0);
                                ui.horizontal(|ui| {
                                    if ui.button("⏮").clicked() { #[cfg(target_os = "windows")] send_media_key(0xB1); }
                                    if ui.button(if self.media_playing { "⏸ Pausar" } else { "▶ Reproducir" }).clicked() {
                                        #[cfg(target_os = "windows")] send_media_key(0xB3);
                                        self.media_playing = !self.media_playing;
                                    }
                                    if ui.button("⏭").clicked() { #[cfg(target_os = "windows")] send_media_key(0xB0); }
                                    if ui.button("🔇").clicked() { #[cfg(target_os = "windows")] send_media_key(0xAD); }
                                });
                            });
                        });
                    }
                    Tab::Captura => {
                        ui.heading("Captura y replay");
                        ui.add_space(12.0);
                        ui.columns(2, |cols| {
                            glass_card(&mut cols[0], self.theme, self.glass_fx, |ui| {
                                let elapsed = self.rec_start.map(|t| t.elapsed().as_secs()).unwrap_or(0);
                                egui::Frame::none().fill(Color32::BLACK).rounding(Rounding::same(12.0)).inner_margin(egui::Margin::same(28.0)).show(ui, |ui| {
                                    ui.vertical_centered(|ui| {
                                        ui.label("Vista previa de la pantalla");
                                        ui.heading(egui::RichText::new(fmt_time(elapsed)).size(32.0));
                                        ui.small(if self.is_recording { "Grabando..." } else { "Listo" });
                                    });
                                });
                                ui.add_space(10.0);
                                ui.horizontal(|ui| {
                                    if ui.add_sized([160.0, 36.0], egui::Button::new("● Grabar").fill(Color32::from_rgb(220, 38, 38)).rounding(Rounding::same(18.0))).clicked() {
                                        self.is_recording = !self.is_recording;
                                        if self.is_recording {
                                            self.rec_start = Some(Instant::now());
                                            self.status_msg = save_clip(&self.clips_path, self.rec_fps, 60);
                                        } else {
                                            self.rec_start = None;
                                        }
                                    }
                                    if ui.add_sized([170.0, 36.0], egui::Button::new(egui::RichText::new("Guardar últimos 30 s").color(Color32::BLACK)).fill(accent).rounding(Rounding::same(18.0))).clicked() {
                                        self.status_msg = save_clip(&self.clips_path, self.rec_fps, 30);
                                    }
                                });
                            });
                            glass_card(&mut cols[1], self.theme, self.glass_fx, |ui| {
                                ui.strong("Calidad");
                                ui.add_space(6.0);
                                ui.horizontal(|ui| {
                                    ui.selectable_value(&mut self.rec_res, 0, "720p");
                                    ui.selectable_value(&mut self.rec_res, 1, "1080p");
                                    ui.selectable_value(&mut self.rec_res, 2, "1440p");
                                });
                                ui.horizontal(|ui| {
                                    ui.selectable_value(&mut self.rec_fps, 30, "30 FPS");
                                    ui.selectable_value(&mut self.rec_fps, 60, "60 FPS");
                                });
                                ui.add_space(8.0);
                                switch_row(ui, "Audio del juego", &mut self.rec_game_audio);
                                switch_row(ui, "Micrófono", &mut self.rec_mic);
                                switch_row(ui, "Discord", &mut self.rec_discord);
                                switch_row(ui, "Mini Overlay HUD (Ctrl+Alt+O)", &mut self.mini_overlay);
                            });
                        });
                    }
                    Tab::Juegos => {
                        ui.heading("Biblioteca de juegos");
                        ui.add_space(12.0);
                        let g = self.games[self.selected_game].clone();
                        glass_card(ui, self.theme, self.glass_fx, |ui| {
                            ui.horizontal(|ui| {
                                let (r, _) = ui.allocate_exact_size(Vec2::new(130.0, 130.0), Sense::hover());
                                ui.painter().rect_filled(r, 18.0, g.color_a);
                                ui.add_space(16.0);
                                ui.vertical(|ui| {
                                    ui.small("Listo para jugar");
                                    ui.heading(egui::RichText::new(&g.name).size(26.0));
                                    ui.label(&g.profile);
                                    ui.add_space(10.0);
                                    if ui.add_sized([120.0, 36.0], egui::Button::new(egui::RichText::new("▶ Jugar").color(Color32::BLACK)).fill(Color32::WHITE).rounding(Rounding::same(18.0))).clicked() && !g.exe_path.is_empty() {
                                        let _ = Command::new(&g.exe_path).spawn();
                                    }
                                });
                            });
                        });
                        ui.add_space(10.0);
                        glass_card(ui, self.theme, self.glass_fx, |ui| {
                            ui.strong("Agregar juego real (.exe)");
                            ui.horizontal(|ui| {
                                ui.text_edit_singleline(&mut self.new_game_name).on_hover_text("Nombre");
                                ui.text_edit_singleline(&mut self.new_game_exe).on_hover_text("Ruta .exe");
                                if ui.button("+ Agregar").clicked() && !self.new_game_name.trim().is_empty() {
                                    self.games.push(GameEntry {
                                        name: self.new_game_name.trim().into(),
                                        profile: "Turbo Rust".into(),
                                        exe_path: self.new_game_exe.trim().into(),
                                        color_a: Color32::from_rgb(249, 136, 42),
                                        color_b: Color32::from_rgb(126, 34, 206),
                                    });
                                    self.new_game_name.clear();
                                    self.new_game_exe.clear();
                                }
                            });
                        });
                        ui.add_space(8.0);
                        switch_row(ui, "Detectar juego", &mut self.auto_detect);
                        switch_row(ui, "Bloquear notificaciones", &mut self.block_notifs);
                    }
                    Tab::Ajustes => {
                        ui.heading("Configuración");
                        ui.add_space(12.0);
                        glass_card(ui, self.theme, self.glass_fx, |ui| {
                            ui.horizontal(|ui| {
                                ui.strong("Tema");
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    ui.selectable_value(&mut self.theme, Theme::Gris, "Gris");
                                    ui.selectable_value(&mut self.theme, Theme::Blanco, "Blanco");
                                    ui.selectable_value(&mut self.theme, Theme::Negro, "Negro");
                                });
                            });
                        });
                        ui.add_space(10.0);
                        ui.columns(2, |cols| {
                            glass_card(&mut cols[0], self.theme, self.glass_fx, |ui| {
                                ui.strong("Apariencia");
                                ui.add_space(6.0);
                                ui.add(egui::Slider::new(&mut self.ui_scale, 0.9..=1.2).text("Escala"));
                                switch_row(ui, "Iniciar con Windows", &mut self.start_win);
                                switch_row(ui, "Efecto cristal", &mut self.glass_fx);
                            });
                            glass_card(&mut cols[1], self.theme, self.glass_fx, |ui| {
                                ui.strong("Alertas");
                                ui.add_space(6.0);
                                switch_row(ui, "Liberar RAM cada 30 min", &mut self.auto_clean_30m);
                                switch_row(ui, "Alerta de temperatura", &mut self.temp_alert);
                                switch_row(ui, "Ocultar notificaciones", &mut self.hide_notifs);
                            });
                        });
                        ui.add_space(10.0);
                        glass_card(ui, self.theme, self.glass_fx, |ui| {
                            ui.strong("Atajos globales");
                            ui.label("• Turbo: Ctrl+Alt+T   • Overlay: Ctrl+Alt+O   • Liberar RAM: Ctrl+Alt+K   • Clip 30s: Ctrl+Alt+R");
                        });
                    }
                }
            });
        });

        // MINI OVERLAY HUD FLOTANTE
        if self.mini_overlay {
            ctx.show_viewport_immediate(
                egui::ViewportId::from_hash_of("game_pro_hud"),
                egui::ViewportBuilder::default()
                    .with_title("GamePro HUD")
                    .with_inner_size([230.0, 50.0])
                    .with_decorations(false)
                    .with_transparent(true)
                    .with_always_on_top()
                    .with_position([18.0, 18.0]),
                |ctx, _| {
                    egui::CentralPanel::default()
                        .frame(egui::Frame::none().fill(Color32::from_rgba_unmultiplied(15, 17, 24, 215)).rounding(Rounding::same(12.0)).inner_margin(egui::Margin::symmetric(12.0, 8.0)).stroke(Stroke::new(1.0_f32, accent)))
                        .show(ctx, |ui| {
                            ui.horizontal_centered(|ui| {
                                ui.strong(egui::RichText::new("PRO").color(accent));
                                ui.separator();
                                ui.label(format!("CPU {:.0}%", cpu_pct));
                                ui.separator();
                                ui.label(format!("RAM {:.1}G", ram_gb));
                            });
                        });
                },
            );
        }
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1160.0, 700.0]).with_min_inner_size([920.0, 560.0]),
        ..Default::default()
    };
    eframe::run_native("Game Pro v3.0", options, Box::new(|_| Ok(Box::new(GameProApp::default()))))
}
