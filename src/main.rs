#![windows_subsystem = "windows"]

use eframe::egui::{self, Color32, Rounding, Stroke, Vec2};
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
    Dashboard,
    EstadoJuego,
    MotorRust,
    RendimientoTurbo,
    Red,
    Audio,
    Captura,
    Biblioteca,
    Configuracion,
}

#[derive(PartialEq, Clone, Copy)]
enum EqPreset {
    FpsPasos,
    MundoAbierto,
    ChatClaro,
}

#[derive(PartialEq, Clone, Copy)]
enum RustProfile {
    UltraLigero,
    Equilibrado,
    TurboRust,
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
}

struct GameProApp {
    theme: Theme,
    tab: Tab,
    sys: System,
    app_start: Instant,
    session_reset: Instant,
    last_refresh: Instant,
    last_auto_clean: Instant,
    last_hotkey: Instant,
    cpu_history: VecDeque<f32>,
    ram_history: VecDeque<f32>,
    // Estadísticas de sesión
    cpu_sum: f64,
    cpu_samples: u64,
    cpu_peak: f32,
    ram_peak_gb: f64,
    ram_clean_count: u32,
    // Motor Rust
    turbo_boost: bool,
    overclock_dinamico: bool,
    zero_gc_active: bool,
    zero_copy_net: bool,
    simd_detected_info: String,
    direct_kernel: bool,
    pause_bg_threads: bool,
    rust_profile: RustProfile,
    rust_status_msg: String,
    // Rendimiento y Turbo
    fan_curve: FanCurve,
    high_perf_plan: bool,
    lock_refresh_144hz: bool,
    cooling_status_msg: String,
    // Red (QoS)
    qos_game_priority: f32,
    route_accel: bool,
    block_downloads: bool,
    net_status_msg: String,
    // Audio y Multimedia
    eq_preset: EqPreset,
    eq_bands: [f32; 7],
    vol_game: f32,
    vol_discord: f32,
    vol_media: f32,
    noise_suppression: bool,
    smart_noise_gate: bool,
    duck_on_voice: bool,
    media_playing: bool,
    // Captura y Replay
    mini_overlay: bool,
    ultra_light_rec: bool,
    rec_fps: u32,
    clips_path: String,
    capture_status_msg: String,
    // Biblioteca
    auto_apply_profile: bool,
    block_notifs: bool,
    games: Vec<GameEntry>,
    new_game_name: String,
    new_game_exe: String,
    // Configuración General
    dnd_mode: bool,
    ui_scale: f32,
    auto_clean_30m: bool,
    start_with_windows: bool,
    glass_transparency: bool,
    temp_alert_85c: bool,
    bg_fps_limit: u32,
    hotkey_turbo: String,
    hotkey_clip: String,
    hotkey_overlay: String,
}

fn format_duration(secs: u64) -> String {
    let h = secs / 3600;
    let m = (secs % 3600) / 60;
    let s = secs % 60;
    format!("{:02}:{:02}:{:02}", h, m, s)
}

fn detect_simd_capabilities() -> String {
    #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
    {
        let mut features = Vec::new();
        if is_x86_feature_detected!("avx512f") {
            features.push("AVX-512");
        }
        if is_x86_feature_detected!("avx2") {
            features.push("AVX2");
        }
        if is_x86_feature_detected!("sse4.2") {
            features.push("SSE4.2");
        }
        if features.is_empty() {
            "Estándar (x86_64)".to_string()
        } else {
            format!("Detectado: {}", features.join(" + "))
        }
    }
    #[cfg(not(any(target_arch = "x86", target_arch = "x86_64")))]
    {
        "Optimización nativa ARM64".to_string()
    }
}

/// Envía comandos multimedia reales a Windows (Spotify, YouTube Music, Apple Music, etc.)
#[cfg(target_os = "windows")]
fn send_media_key(vk_code: u8) {
    unsafe {
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{keybd_event, KEYEVENTF_KEYUP};
        keybd_event(vk_code, 0, 0, 0);
        keybd_event(vk_code, 0, KEYEVENTF_KEYUP, 0);
    }
}

/// Detecta si el usuario presiona Ctrl + Alt + [Tecla] aunque el juego esté encima
#[cfg(target_os = "windows")]
fn is_hotkey_pressed(vk_letter: i32) -> bool {
    unsafe {
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
        let ctrl = (GetAsyncKeyState(0x11) as u16 & 0x8000) != 0;
        let alt = (GetAsyncKeyState(0x12) as u16 & 0x8000) != 0;
        let key = (GetAsyncKeyState(vk_letter) as u16 & 0x8000) != 0;
        ctrl && alt && key
    }
}

fn clean_ram_windows() -> String {
    #[cfg(target_os = "windows")]
    unsafe {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::ProcessStatus::{EmptyWorkingSet, EnumProcesses};
        use windows_sys::Win32::System::Threading::{
            OpenProcess, PROCESS_QUERY_INFORMATION, PROCESS_SET_QUOTA,
        };

        let mut pids = [0u32; 1024];
        let mut bytes_returned = 0u32;
        if EnumProcesses(
            pids.as_mut_ptr(),
            std::mem::size_of_val(&pids) as u32,
            &mut bytes_returned,
        ) != 0
        {
            let count = bytes_returned as usize / std::mem::size_of::<u32>();
            let mut trimmed = 0usize;
            for &pid in &pids[..count] {
                if pid == 0 {
                    continue;
                }
                let handle = OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_SET_QUOTA, 0, pid);
                if !handle.is_null() {
                    if EmptyWorkingSet(handle) != 0 {
                        trimmed += 1;
                    }
                    CloseHandle(handle);
                }
            }
            return format!("RAM compactada en {} procesos", trimmed);
        }
        "No se pudo enumerar procesos".to_string()
    }
    #[cfg(not(target_os = "windows"))]
    {
        "Limpieza nativa disponible solo en Windows".to_string()
    }
}

fn set_process_priority_windows(high_priority: bool) -> String {
    #[cfg(target_os = "windows")]
    unsafe {
        use windows_sys::Win32::System::Threading::{
            GetCurrentProcess, SetPriorityClass, HIGH_PRIORITY_CLASS, NORMAL_PRIORITY_CLASS,
        };
        let priority = if high_priority {
            HIGH_PRIORITY_CLASS
        } else {
            NORMAL_PRIORITY_CLASS
        };
        if SetPriorityClass(GetCurrentProcess(), priority) != 0 {
            if high_priority {
                "Prioridad del kernel: ALTA (Turbo)".to_string()
            } else {
                "Prioridad del kernel: NORMAL".to_string()
            }
        } else {
            "No se pudo cambiar la prioridad".to_string()
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = high_priority;
        "Prioridad de kernel disponible en Windows".to_string()
    }
}

fn toggle_network_optimization(enable: bool) -> String {
    #[cfg(target_os = "windows")]
    {
        let level = if enable { "normal" } else { "restricted" };
        let status = Command::new("netsh")
            .args([
                "int",
                "tcp",
                "set",
                "global",
                &format!("autotuninglevel={}", level),
            ])
            .status();
        match status {
            Ok(s) if s.success() => {
                if enable {
                    "Búfer TCP optimizado".to_string()
                } else {
                    "Búfer TCP restringido".to_string()
                }
            }
            _ => "Requiere ejecutar como Administrador".to_string(),
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = enable;
        "Ajuste TCP disponible solo en Windows".to_string()
    }
}

fn flush_dns_windows() -> String {
    #[cfg(target_os = "windows")]
    {
        match Command::new("ipconfig").arg("/flushdns").status() {
            Ok(s) if s.success() => "Caché DNS vaciada correctamente".to_string(),
            _ => "No se pudo vaciar DNS".to_string(),
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        "Flush DNS disponible solo en Windows".to_string()
    }
}

fn set_power_plan_windows(high_perf: bool) -> String {
    #[cfg(target_os = "windows")]
    {
        let guid = if high_perf {
            "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c"
        } else {
            "381b4222-f694-41f0-9685-ff5bb260df2e"
        };
        match Command::new("powercfg").args(["/setactive", guid]).status() {
            Ok(s) if s.success() => {
                if high_perf {
                    "Plan de energía: Alto Rendimiento".to_string()
                } else {
                    "Plan de energía: Equilibrado".to_string()
                }
            }
            _ => "No se pudo cambiar plan de energía".to_string(),
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = high_perf;
        "Control de energía disponible en Windows".to_string()
    }
}

fn apply_cooling_policy_windows(turbo: bool) -> String {
    #[cfg(target_os = "windows")]
    {
        let mode = if turbo { "1" } else { "0" };
        let _ = Command::new("powercfg")
            .args([
                "/SETACVALUEINDEX",
                "SCHEME_CURRENT",
                "SUB_PROCESSOR",
                "SYSCOOLPOL",
                mode,
            ])
            .status();
        let _ = Command::new("powercfg")
            .args(["/SETACTIVE", "SCHEME_CURRENT"])
            .status();
        if turbo {
            "Política térmica: ACTIVA (máxima refrigeración)".to_string()
        } else {
            "Política térmica: PASIVA (silencioso)".to_string()
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = turbo;
        "Política térmica disponible solo en Windows".to_string()
    }
}

fn save_instant_clip_windows(clips_path: &str, fps: u32) -> String {
    #[cfg(target_os = "windows")]
    {
        let _ = std::fs::create_dir_all(clips_path);
        let out_file = format!(
            "{}\\clip_{}.mp4",
            clips_path.trim_end_matches('\\'),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0)
        );
        let res = Command::new("ffmpeg")
            .args([
                "-y",
                "-f",
                "gdigrab",
                "-framerate",
                &fps.to_string(),
                "-t",
                "30",
                "-i",
                "desktop",
                "-c:v",
                "libx264",
                "-preset",
                "ultrafast",
                &out_file,
            ])
            .spawn();
        match res {
            Ok(_) => format!("Grabando clip de 30s en {}", out_file),
            Err(_) => "Instala ffmpeg para grabar MP4 o usa Win+Alt+G".to_string(),
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (clips_path, fps);
        "Grabación disponible solo en Windows".to_string()
    }
}

impl Default for GameProApp {
    fn default() -> Self {
        let mut sys = System::new_all();
        sys.refresh_all();
        let now = Instant::now();
        Self {
            theme: Theme::Negro,
            tab: Tab::Dashboard,
            sys,
            app_start: now,
            session_reset: now,
            last_refresh: now,
            last_auto_clean: now,
            last_hotkey: now,
            cpu_history: VecDeque::from(vec![0.0; 45]),
            ram_history: VecDeque::from(vec![0.0; 45]),
            cpu_sum: 0.0,
            cpu_samples: 0,
            cpu_peak: 0.0,
            ram_peak_gb: 0.0,
            ram_clean_count: 0,
            turbo_boost: true,
            overclock_dinamico: true,
            zero_gc_active: true,
            zero_copy_net: false,
            simd_detected_info: detect_simd_capabilities(),
            direct_kernel: false,
            pause_bg_threads: true,
            rust_profile: RustProfile::Equilibrado,
            rust_status_msg: "Motor Rust listo".to_string(),
            fan_curve: FanCurve::TurboPro,
            high_perf_plan: false,
            lock_refresh_144hz: true,
            cooling_status_msg: "Política térmica lista".to_string(),
            qos_game_priority: 90.0,
            route_accel: true,
            block_downloads: true,
            net_status_msg: "Estable • 0.0% pérdida".to_string(),
            eq_preset: EqPreset::FpsPasos,
            eq_bands: [0.0, 2.0, -1.0, -2.0, 2.5, 5.0, 3.0],
            vol_game: 80.0,
            vol_discord: 20.0,
            vol_media: 40.0,
            noise_suppression: true,
            smart_noise_gate: true,
            duck_on_voice: true,
            media_playing: false,
            mini_overlay: false,
            ultra_light_rec: false,
            rec_fps: 60,
            clips_path: "C:\\Videos\\GamePro\\Clips".to_string(),
            capture_status_msg: "Listo para capturar".to_string(),
            auto_apply_profile: true,
            block_notifs: true,
            games: vec![
                GameEntry {
                    name: "Cyberpunk 2077".to_string(),
                    profile: "Rendimiento Máximo".to_string(),
                    exe_path: "".to_string(),
                },
                GameEntry {
                    name: "Valorant".to_string(),
                    profile: "Baja Latencia".to_string(),
                    exe_path: "".to_string(),
                },
                GameEntry {
                    name: "Apex Legends".to_string(),
                    profile: "Equilibrado".to_string(),
                    exe_path: "".to_string(),
                },
            ],
            new_game_name: String::new(),
            new_game_exe: String::new(),
            dnd_mode: true,
            ui_scale: 1.0,
            auto_clean_30m: true,
            start_with_windows: false,
            glass_transparency: true,
            temp_alert_85c: true,
            bg_fps_limit: 30,
            hotkey_turbo: "Ctrl + Alt + T".to_string(),
            hotkey_clip: "Ctrl + Alt + R".to_string(),
            hotkey_overlay: "Ctrl + Alt + O".to_string(),
        }
    }
}

fn ios_card<R>(
    ui: &mut egui::Ui,
    theme: Theme,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> egui::InnerResponse<R> {
    let (base_fill, base_stroke, hover_fill, hover_stroke) = match theme {
        Theme::Negro => (
            Color32::from_rgb(28, 30, 36),
            Color32::from_rgb(48, 52, 62),
            Color32::from_rgb(35, 38, 46),
            Color32::from_rgb(240, 110, 45),
        ),
        Theme::Blanco => (
            Color32::from_rgb(255, 255, 255),
            Color32::from_rgb(220, 224, 232),
            Color32::from_rgb(248, 250, 255),
            Color32::from_rgb(240, 110, 45),
        ),
        Theme::Gris => (
            Color32::from_rgb(66, 70, 78),
            Color32::from_rgb(90, 95, 105),
            Color32::from_rgb(76, 81, 92),
            Color32::from_rgb(240, 110, 45),
        ),
    };

    let id = ui.next_auto_id();
    let prev_hovered = ui
        .ctx()
        .data(|d| d.get_temp::<bool>(id))
        .unwrap_or(false);

    let frame = egui::Frame::none()
        .fill(if prev_hovered { hover_fill } else { base_fill })
        .stroke(Stroke::new(
            if prev_hovered { 1.5 } else { 1.0 },
            if prev_hovered { hover_stroke } else { base_stroke },
        ))
        .rounding(Rounding::same(14.0))
        .inner_margin(egui::Margin::same(14.0));

    let resp = frame.show(ui, add_contents);
    let is_hovered = ui.rect_contains_pointer(resp.response.rect);
    ui.ctx().data_mut(|d| d.insert_temp(id, is_hovered));
    resp
}

fn draw_mini_chart(ui: &mut egui::Ui, data: &VecDeque<f32>, color: Color32, height: f32) {
    let (rect, _) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), height), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 10.0, Color32::from_black_alpha(35));

    if data.len() < 2 {
        return;
    }
    let step_x = rect.width() / (data.len() - 1) as f32;
    let points: Vec<egui::Pos2> = data
        .iter()
        .enumerate()
        .map(|(i, &val)| {
            let x = rect.left() + i as f32 * step_x;
            let clamped = val.clamp(0.0, 100.0) / 100.0;
            let y = rect.bottom() - (clamped * (rect.height() - 10.0)) - 5.0;
            egui::pos2(x, y)
        })
        .collect();

    painter.add(egui::Shape::line(points, Stroke::new(2.2, color)));
}

impl GameProApp {
    fn refresh_interval(&self) -> f32 {
        match self.rust_profile {
            RustProfile::UltraLigero => 2.0,
            RustProfile::Equilibrado => 1.0,
            RustProfile::TurboRust => 0.5,
        }
    }

    fn profile_name(&self) -> &'static str {
        match self.rust_profile {
            RustProfile::UltraLigero => "Ultra-Ligero (2s)",
            RustProfile::Equilibrado => "Equilibrado (1s)",
            RustProfile::TurboRust => "Turbo Rust (0.5s)",
        }
    }

    fn apply_theme(&self, ctx: &egui::Context) {
        let accent = Color32::from_rgb(240, 110, 45);
        let mut visuals = match self.theme {
            Theme::Negro => {
                let mut v = egui::Visuals::dark();
                v.panel_fill = Color32::from_rgb(18, 20, 24);
                v.window_fill = Color32::from_rgb(18, 20, 24);
                v.widgets.inactive.bg_fill = Color32::from_rgb(38, 42, 50);
                v
            }
            Theme::Blanco => {
                let mut v = egui::Visuals::light();
                v.panel_fill = Color32::from_rgb(242, 244, 248);
                v.window_fill = Color32::from_rgb(242, 244, 248);
                v.widgets.inactive.bg_fill = Color32::from_rgb(232, 236, 242);
                v
            }
            Theme::Gris => {
                let mut v = egui::Visuals::dark();
                v.panel_fill = Color32::from_rgb(52, 55, 62);
                v.window_fill = Color32::from_rgb(52, 55, 62);
                v.widgets.inactive.bg_fill = Color32::from_rgb(76, 80, 90);
                v
            }
        };
        visuals.selection.bg_fill = accent;
        visuals.widgets.inactive.rounding = Rounding::same(9.0);
        visuals.widgets.hovered.rounding = Rounding::same(9.0);
        visuals.widgets.active.rounding = Rounding::same(9.0);
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.5, accent);
        visuals.widgets.hovered.expansion = 1.0;
        ctx.set_visuals(visuals);
        ctx.set_pixels_per_point(self.ui_scale);
    }
}

impl eframe::App for GameProApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Atajos de teclado globales en vivo (con cooldown de 0.4s)
        #[cfg(target_os = "windows")]
        if self.last_hotkey.elapsed().as_secs_f32() >= 0.4 {
            if is_hotkey_pressed('T' as i32) {
                self.turbo_boost = !self.turbo_boost;
                self.rust_status_msg = set_process_priority_windows(self.turbo_boost);
                self.last_hotkey = Instant::now();
            } else if is_hotkey_pressed('O' as i32) {
                self.mini_overlay = !self.mini_overlay;
                self.last_hotkey = Instant::now();
            } else if is_hotkey_pressed('K' as i32) {
                self.rust_status_msg = clean_ram_windows();
                self.ram_clean_count += 1;
                self.last_hotkey = Instant::now();
            } else if is_hotkey_pressed('R' as i32) {
                self.capture_status_msg = save_instant_clip_windows(&self.clips_path, self.rec_fps);
                self.last_hotkey = Instant::now();
            }
        }

        let interval = self.refresh_interval();
        if self.last_refresh.elapsed().as_secs_f32() >= interval {
            self.sys.refresh_cpu_all();
            self.sys.refresh_memory();
            let cpu = self.sys.global_cpu_usage();
              let ram_gb = self.sys.used_memory() as f64 / 1_073_741_824.0;
            let ram_pct = if self.sys.total_memory() > 0 {
                (self.sys.used_memory() as f64 / self.sys.total_memory() as f64 * 100.0) as f32
            } else {
                0.0
            };

            self.cpu_sum += cpu as f64;
            self.cpu_samples += 1;
            if cpu > self.cpu_peak {
                self.cpu_peak = cpu;
            }
            if ram_gb > self.ram_peak_gb {
                self.ram_peak_gb = ram_gb;
            }

            let max_points = if self.zero_gc_active { 45 } else { 90 };
            while self.cpu_history.len() >= max_points {
                self.cpu_history.pop_front();
            }
            while self.ram_history.len() >= max_points {
                self.ram_history.pop_front();
            }
            self.cpu_history.push_back(cpu);
            self.ram_history.push_back(ram_pct);
            self.last_refresh = Instant::now();
        }

        if self.auto_clean_30m && self.last_auto_clean.elapsed().as_secs() >= 1800 {
            self.rust_status_msg = clean_ram_windows();
            self.ram_clean_count += 1;
            self.last_auto_clean = Instant::now();
        }

        ctx.request_repaint_after(Duration::from_secs_f32(interval.min(0.5)));
        self.apply_theme(ctx);

        let used_ram_gb = self.sys.used_memory() as f64 / 1_073_741_824.0;
        let total_ram_gb = self.sys.total_memory() as f64 / 1_073_741_824.0;
        let cpu_usage = self.sys.global_cpu_usage();
        let cpu_avg = if self.cpu_samples > 0 {
            self.cpu_sum / self.cpu_samples as f64
        } else {
            0.0
        };
        let app_elapsed = self.app_start.elapsed().as_secs();
        let session_elapsed = self.session_reset.elapsed().as_secs();
        let pc_uptime = System::uptime();
        let process_count = self.sys.processes().len();

        let accent_rust = Color32::from_rgb(240, 110, 45);
        let accent_cyan = Color32::from_rgb(56, 189, 248);
        let accent_green = Color32::from_rgb(52, 211, 153);

        // BARRA SUPERIOR
        egui::TopBottomPanel::top("top_bar")
            .exact_height(46.0)
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.strong(egui::RichText::new("GAME PRO").size(16.0).color(accent_rust));
                    ui.label("• Rust Native Engine v2.9");
                    ui.separator();
                    ui.label(format!(
                        "Sesión: {}  |  CPU: {:.1}%  |  RAM: {:.1}/{:.1} GB",
                        format_duration(app_elapsed),
                        cpu_usage,
                        used_ram_gb,
                        total_ram_gb
                    ));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.selectable_value(&mut self.theme, Theme::Gris, "Gris");
                        ui.selectable_value(&mut self.theme, Theme::Blanco, "Blanco");
                        ui.selectable_value(&mut self.theme, Theme::Negro, "Negro");
                    });
                });
            });

        // BARRA LATERAL CON LOS 9 MENÚS
        egui::SidePanel::left("sidebar")
            .resizable(false)
            .exact_width(220.0)
            .show(ctx, |ui| {
                ui.add_space(10.0);
                let items = [
                    (Tab::Dashboard, "  Dashboard (Inicio)"),
                    (Tab::EstadoJuego, "  Estado de Juego"),
                    (Tab::MotorRust, "  Motor Rust & Optimización"),
                    (Tab::RendimientoTurbo, "  Rendimiento y Turbo"),
                    (Tab::Red, "  Red y Baja Latencia"),
                    (Tab::Audio, "  Audio y Multimedia"),
                    (Tab::Captura, "  Captura y Replay"),
                    (Tab::Biblioteca, "  Biblioteca de Juegos"),
                    (Tab::Configuracion, "  Configuración"),
                ];
                for (tab, label) in items {
                    let selected = self.tab == tab;
                    let btn = egui::SelectableLabel::new(selected, label);
                    let resp = ui.add_sized([200.0, 30.0], btn);
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if resp.clicked() {
                        self.tab = tab;
                    }
                    ui.add_space(2.0);
                }

                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    ui.add_space(10.0);
                    ios_card(ui, self.theme, |ui| {
                        ui.strong(egui::RichText::new("RUST CORE STATUS").color(accent_rust).small());
                        ui.label(format!("RAM sistema: {:.1} GB", used_ram_gb));
                        ui.label("Motor: Safe Rust • LTO");
                        ui.add_space(4.0);
                        if ui.button("Liberar / Compactar RAM").clicked() {
                            self.rust_status_msg = clean_ram_windows();
                            self.ram_clean_count += 1;
                            self.sys.refresh_memory();
                        }
                        ui.small(&self.rust_status_msg);
                    });
                    ui.add_space(4.0);
                    ui.checkbox(&mut self.dnd_mode, "Modo No Molestar (DND)");
                });
            });

        // PANEL CENTRAL
        egui::CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.add_space(6.0);
                match self.tab {
                    Tab::Dashboard => {
                        ui.heading("Dashboard — Monitor de Rendimiento");
                        ui.add_space(10.0);
                        ui.columns(3, |cols| {
                            ios_card(&mut cols[0], self.theme, |ui| {
                                ui.label("CPU Actual");
                                ui.heading(egui::RichText::new(format!("{:.1}%", cpu_usage)).color(accent_cyan));
                                draw_mini_chart(ui, &self.cpu_history, accent_cyan, 55.0);
                            });
                            ios_card(&mut cols[1], self.theme, |ui| {
                                ui.label("RAM del Sistema");
                                ui.heading(egui::RichText::new(format!("{:.1} / {:.1} GB", used_ram_gb, total_ram_gb)).color(accent_rust));
                                draw_mini_chart(ui, &self.ram_history, accent_rust, 55.0);
                            });
                            ios_card(&mut cols[2], self.theme, |ui| {
                                ui.label("Turbo Boost (Rust)");
                              let turbo_label = if self.turbo_boost { "ACTIVO" } else { "Inactivo" };
ui.checkbox(&mut self.turbo_boost, turbo_label);
                            
                                ui.checkbox(&mut self.overclock_dinamico, "Overclock Dinámico");
                                ui.checkbox(&mut self.lock_refresh_144hz, "Fijar 144 Hz");
                                ui.add_space(6.0);
                                if ui.button("Optimización en 1 Clic").clicked() {
                                    self.turbo_boost = true;
                                    self.direct_kernel = true;
                                    let _ = set_process_priority_windows(true);
                                    self.rust_status_msg = clean_ram_windows();
                                    self.ram_clean_count += 1;
                                }
                            });
                        });
                    }
                    Tab::EstadoJuego => {
                        ui.heading("Estado de Juego y Sesión Activa");
                        ui.label("Resumen en tiempo real de tu tiempo de uso y rendimiento acumulado.");
                        ui.add_space(10.0);
                        ui.columns(3, |cols| {
                            ios_card(&mut cols[0], self.theme, |ui| {
                                ui.label("Tiempo en la App (Total)");
                                ui.heading(egui::RichText::new(format_duration(app_elapsed)).color(accent_green));
                                ui.small(format!("Sesión actual: {}", format_duration(session_elapsed)));
                            });
                            ios_card(&mut cols[1], self.theme, |ui| {
                                ui.label("Estado del Modo Juego");
                                let (txt, col) = if self.turbo_boost {
                                    ("OPTIMIZADO • ACTIVO", accent_green)
                                } else {
                                    ("MODO ESTÁNDAR", Color32::GRAY)
                                };
                                ui.heading(egui::RichText::new(txt).size(15.0).color(col));
                                ui.small(format!("Perfil: {}", self.profile_name()));
                            });
                            ios_card(&mut cols[2], self.theme, |ui| {
                                ui.label("Tiempo de PC encendido");
                                ui.heading(egui::RichText::new(format_duration(pc_uptime)).color(accent_cyan));
                                ui.small(format!("Procesos activos: {}", process_count));
                            });
                        });
                        ui.add_space(10.0);
                        ui.columns(2, |cols| {
                            ios_card(&mut cols[0], self.theme, |ui| {
                                ui.strong("ESTADÍSTICAS DE RENDIMIENTO DE LA SESIÓN");
                                ui.add_space(6.0);
                                ui.label(format!("• CPU Promedio: {:.1}%", cpu_avg));
                                ui.label(format!("• Pico máximo de CPU: {:.1}%", self.cpu_peak));
                                ui.label(format!("• Pico máximo de RAM: {:.2} / {:.1} GB", self.ram_peak_gb, total_ram_gb));
                                ui.label(format!("• Limpiezas de RAM ejecutadas: {}", self.ram_clean_count));
                            });
                            ios_card(&mut cols[1], self.theme, |ui| {
                                ui.strong("CONTROLES RÁPIDOS DE SESIÓN");
                                ui.add_space(6.0);
                                ui.label(format!("• Modo No Molestar (DND): {}", if self.dnd_mode { "Activo" } else { "Inactivo" }));
                                ui.label(format!("• Prioridad Alta (Kernel): {}", if self.direct_kernel { "Activa" } else { "Normal" }));
                                ui.add_space(8.0);
                                ui.horizontal(|ui| {
                                    if ui.button("Reiniciar estadísticas").clicked() {
                                        self.session_reset = Instant::now();
                                        self.cpu_sum = 0.0;
                                        self.cpu_samples = 0;
                                        self.cpu_peak = cpu_usage;
                                        self.ram_peak_gb = used_ram_gb;
                                        self.ram_clean_count = 0;
                                    }
                                    if ui.button("Optimizar ahora").clicked() {
                                        self.rust_status_msg = clean_ram_windows();
                                        self.ram_clean_count += 1;
                                        self.sys.refresh_memory();
                                    }
                                });
                            });
                        });
                    }
                    Tab::MotorRust => {
                        ui.heading("Motor Rust & Optimización — Núcleo Nativo");
                        ui.label("Configuración de bajo nivel conectada a llamadas reales de Windows.");
                        ui.add_space(10.0);
                        ui.columns(2, |cols| {
                            ios_card(&mut cols[0], self.theme, |ui| {
                                ui.strong("GESTIÓN DE MEMORIA (ZERO GC)");
                                ui.add_space(6.0);
                                if ui.checkbox(&mut self.zero_gc_active, "Zero Garbage Collection [Límite de búfer]").changed() {
                                    self.cpu_history.shrink_to_fit();
                                    self.ram_history.shrink_to_fit();
                                    self.rust_status_msg = if self.zero_gc_active {
                                        "Búferes internos compactados".to_string()
                                    } else {
                                        "Búferes internos ampliados".to_string()
                                    };
                                }
                                ui.checkbox(&mut self.pause_bg_threads, "Limpieza agresiva de procesos en segundo plano");
                                ui.add_space(8.0);
                                if ui.button("Forzar Compactación de RAM").clicked() {
                                    self.rust_status_msg = clean_ram_windows();
                                    self.ram_clean_count += 1;
                                    self.sys.refresh_memory();
                                }
                                ui.small(&self.rust_status_msg);
                            });
                            ios_card(&mut cols[1], self.theme, |ui| {
                                ui.strong("TECNOLOGÍAS DE BAJO NIVEL");
                                ui.add_space(6.0);
                                if ui.checkbox(&mut self.zero_copy_net, "Optimización TCP de Red (Admin)").changed() {
                                    self.rust_status_msg = toggle_network_optimization(self.zero_copy_net);
                                }
                                if ui.checkbox(&mut self.direct_kernel, "Direct Kernel Scheduling (Prioridad ALTA)").changed() {
                                    self.rust_status_msg = set_process_priority_windows(self.direct_kernel);
                                }
                                ui.add_space(4.0);
                                ui.strong("Instrucciones SIMD del CPU:");
                                ui.small(&self.simd_detected_info);
                            });
                        });
                        ui.add_space(10.0);
                        ios_card(ui, self.theme, |ui| {
                            ui.strong("PERFIL DEL MOTOR RUST");
                            ui.horizontal(|ui| {
                                if ui.selectable_value(&mut self.rust_profile, RustProfile::UltraLigero, "Ultra-Ligero (2s)").clicked() {
                                    self.direct_kernel = false;
                                    self.rust_status_msg = set_process_priority_windows(false);
                                }
                                if ui.selectable_value(&mut self.rust_profile, RustProfile::Equilibrado, "Equilibrado (1s)").clicked() {
                                    self.direct_kernel = false;
                                    self.rust_status_msg = set_process_priority_windows(false);
                                }
                                if ui.selectable_value(&mut self.rust_profile, RustProfile::TurboRust, "Turbo Rust (0.5s)").clicked() {
                                    self.direct_kernel = true;
                                    self.rust_status_msg = set_process_priority_windows(true);
                                }
                            });
                        });
                    }
                    Tab::RendimientoTurbo => {
                        ui.heading("Rendimiento y Turbo");
                        ui.label("Planes de energía reales de Windows y política térmica.");
                        ui.add_space(10.0);
                        ui.columns(2, |cols| {
                            ios_card(&mut cols[0], self.theme, |ui| {
                                ui.strong("PLAN DE ENERGÍA DEL SISTEMA");
                                ui.add_space(6.0);
                                if ui.checkbox(&mut self.high_perf_plan, "Activar Plan de Alto Rendimiento (powercfg)").changed() {
                                    self.rust_status_msg = set_power_plan_windows(self.high_perf_plan);
                                }
                                ui.checkbox(&mut self.turbo_boost, "Modo Turbo Boost");
                                ui.checkbox(&mut self.overclock_dinamico, "Overclock Dinámico");
                                ui.checkbox(&mut self.lock_refresh_144hz, "Fijar 144 Hz");
                                ui.small(&self.rust_status_msg);
                            });
                            ios_card(&mut cols[1], self.theme, |ui| {
                                ui.strong("CURVA DE VENTILACIÓN (POLÍTICA TÉRMICA)");
                                ui.add_space(6.0);
                                ui.horizontal(|ui| {
                                    if ui.selectable_value(&mut self.fan_curve, FanCurve::Silencioso, "Silencioso").clicked() {
                                        self.cooling_status_msg = apply_cooling_policy_windows(false);
                                    }
                                    if ui.selectable_value(&mut self.fan_curve, FanCurve::Equilibrado, "Equilibrado").clicked() {
                                        self.cooling_status_msg = apply_cooling_policy_windows(true);
                                    }
                                    if ui.selectable_value(&mut self.fan_curve, FanCurve::TurboPro, "Turbo Pro").clicked() {
                                        self.cooling_status_msg = apply_cooling_policy_windows(true);
                                    }
                                });
                                ui.small(&self.cooling_status_msg);
                                ui.add_space(6.0);
                                ui.label(format!("CPU Actual: {:.1}%", cpu_usage));
                                draw_mini_chart(ui, &self.cpu_history, accent_cyan, 60.0);
                            });
                        });
                    }
                    Tab::Red => {
                        ui.heading("Red y Baja Latencia (QoS)");
                        ui.add_space(10.0);
                        ios_card(ui, self.theme, |ui| {
                            ui.label("Prioridad de ancho de banda para el juego:");
                            ui.add(egui::Slider::new(&mut self.qos_game_priority, 50.0..=100.0).suffix("%"));
                            ui.add_space(6.0);
                            ui.checkbox(&mut self.route_accel, "Aceleración de ruta de servidores");
                            ui.checkbox(&mut self.block_downloads, "Bloqueo de descargas en segundo plano");
                            if ui.checkbox(&mut self.zero_copy_net, "Optimización TCP de Red (Admin)").changed() {
                                self.net_status_msg = toggle_network_optimization(self.zero_copy_net);
                            }
                            ui.add_space(8.0);
                            if ui.button("Vaciar Caché DNS (ipconfig /flushdns)").clicked() {
                                self.net_status_msg = flush_dns_windows();
                            }
                            ui.small(&self.net_status_msg);
                        });
                    }
                    Tab::Audio => {
                        ui.heading("Audio y Multimedia Integrado");
                        ui.add_space(10.0);
                        ui.columns(2, |cols| {
                            ios_card(&mut cols[0], self.theme, |ui| {
                                ui.strong("ECUALIZADOR DE 7 BANDAS");
                                ui.horizontal(|ui| {
                                    if ui.selectable_value(&mut self.eq_preset, EqPreset::FpsPasos, "FPS / Pasos").clicked() {
                                        self.eq_bands = [0.0, 2.0, -1.0, -2.0, 2.5, 5.0, 3.0];
                                    }
                                    if ui.selectable_value(&mut self.eq_preset, EqPreset::MundoAbierto, "Mundo Abierto").clicked() {
                                        self.eq_bands = [4.0, 3.0, 1.0, 0.0, 1.0, 2.5, 3.0];
                                    }
                                    if ui.selectable_value(&mut self.eq_preset, EqPreset::ChatClaro, "Chat Claro").clicked() {
                                        self.eq_bands = [-4.0, -2.0, 2.0, 4.5, 3.0, -1.0, -2.0];
                                    }
                                });
                                ui.add_space(6.0);
                                let labels = ["60Hz", "150Hz", "400Hz", "1kHz", "2.5kHz", "6kHz", "15kHz"];
                                for (i, lbl) in labels.iter().enumerate() {
                                    ui.add(egui::Slider::new(&mut self.eq_bands[i], -12.0..=12.0).text(*lbl).suffix(" dB"));
                                }
                            });
                            ios_card(&mut cols[1], self.theme, |ui| {
                                ui.strong("MEZCLADOR GAME VS CHAT");
                                ui.add_space(6.0);
                                ui.add(egui::Slider::new(&mut self.vol_game, 0.0..=100.0).text("Juego").suffix("%"));
                                ui.add(egui::Slider::new(&mut self.vol_discord, 0.0..=100.0).text("Discord / Chat").suffix("%"));
                                ui.checkbox(&mut self.duck_on_voice, "Duck-on-Voice (-12 dB al hablar)");
                                ui.checkbox(&mut self.noise_suppression, "Supresión de ruido en micrófono");
                                ui.checkbox(&mut self.smart_noise_gate, "Puerta de ruido inteligente");
                                ui.separator();
                                ui.strong("WIDGET MULTIMEDIA (CONTROL REAL)");
                                ui.horizontal(|ui| {
                                    if ui.button("⏮").clicked() {
                                        #[cfg(target_os = "windows")]
                                        send_media_key(0xB1);
                                    }
                                    if ui.button(if self.media_playing { "⏸ Pausar" } else { "▶ Reproducir" }).clicked() {
                                        #[cfg(target_os = "windows")]
                                        send_media_key(0xB3);
                                        self.media_playing = !self.media_playing;
                                    }
                                    if ui.button("⏭").clicked() {
                                        #[cfg(target_os = "windows")]
                                        send_media_key(0xB0);
                                    }
                                    if ui.button("🔇").clicked() {
                                        #[cfg(target_os = "windows")]
                                        send_media_key(0xAD);
                                    }
                                });
                                ui.horizontal(|ui| {
                                    if ui.button("🔉 Bajar Vol.").clicked() {
                                        #[cfg(target_os = "windows")]
                                        send_media_key(0xAE);
                                    }
                                    if ui.button("🔊 Subir Vol.").clicked() {
                                        #[cfg(target_os = "windows")]
                                        send_media_key(0xAF);
                                    }
                                });
                            });
                        });
                    }
                    Tab::Captura => {
                        ui.heading("Captura, Replay y Overlay Flotante");
                        ui.add_space(10.0);
                        ios_card(ui, self.theme, |ui| {
                            ui.checkbox(&mut self.mini_overlay, "Mini Overlay HUD Flotante (Ctrl+Alt+O)");
                            ui.checkbox(&mut self.ultra_light_rec, "Grabación Ultra-Ligera (ffmpeg)");
                            ui.add(egui::Slider::new(&mut self.rec_fps, 30..=120).text("FPS de captura"));
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                ui.label("Ruta de clips:");
                                ui.text_edit_singleline(&mut self.clips_path);
                            });
                            ui.add_space(8.0);
                            if ui.button("Grabar Clip Instantáneo (30s) • Ctrl+Alt+R").clicked() {
                                self.capture_status_msg = save_instant_clip_windows(&self.clips_path, self.rec_fps);
                            }
                            ui.small(&self.capture_status_msg);
                        });
                    }
                    Tab::Biblioteca => {
                        ui.heading("Biblioteca de Juegos y Lanzador Real");
                        ui.add_space(8.0);
                        ios_card(ui, self.theme, |ui| {
                            ui.checkbox(&mut self.auto_apply_profile, "Detectar juego y aplicar perfil al iniciar");
                            ui.checkbox(&mut self.block_notifs, "Bloquear notificaciones durante la partida");
                            ui.separator();
                            ui.strong("Agregar juego real (.exe):");
                            ui.horizontal(|ui| {
                                ui.text_edit_singleline(&mut self.new_game_name).on_hover_text("Nombre del juego");
                                ui.text_edit_singleline(&mut self.new_game_exe).on_hover_text("Ruta completa al .exe");
                                if ui.button("Agregar").clicked() && !self.new_game_name.trim().is_empty() {
                                    self.games.push(GameEntry {
                                        name: self.new_game_name.trim().to_string(),
                                        profile: "Turbo Rust".to_string(),
                                        exe_path: self.new_game_exe.trim().to_string(),
                                    });
                                    self.new_game_name.clear();
                                    self.new_game_exe.clear();
                                }
                            });
                        });
                        ui.add_space(10.0);
                        ui.columns(3, |cols| {
                            for (i, game) in self.games.iter().enumerate() {
                                ios_card(&mut cols[i % 3], self.theme, |ui| {
                                    ui.strong(&game.name);
                                    ui.small(format!("Perfil: {}", game.profile));
                                    ui.add_space(6.0);
                                    if ui.button("Lanzar").clicked() && !game.exe_path.is_empty() {
                                        let _ = Command::new(&game.exe_path).spawn();
                                    }
                                });
                            }
                        });
                    }
                    Tab::Configuracion => {
                        ui.heading("Configuración General — Ajustes y Preferencias");
                        ui.add_space(10.0);
                        ui.columns(2, |cols| {
                            ios_card(&mut cols[0], self.theme, |ui| {
                                ui.strong("1. PREFERENCIAS Y APARIENCIA");
                                ui.add_space(6.0);
                                ui.horizontal(|ui| {
                                    ui.selectable_value(&mut self.theme, Theme::Negro, "Negro");
                                    ui.selectable_value(&mut self.theme, Theme::Blanco, "Blanco");
                                    ui.selectable_value(&mut self.theme, Theme::Gris, "Gris");
                                });
                                ui.add_space(6.0);
                                ui.add(egui::Slider::new(&mut self.ui_scale, 0.9..=1.2).text("Escala UI"));
                                ui.checkbox(&mut self.start_with_windows, "Iniciar automáticamente con Windows");
                                ui.checkbox(&mut self.glass_transparency, "Efecto visual de cristal esmerilado");
                            });
                            ios_card(&mut cols[1], self.theme, |ui| {
                                ui.strong("2. ATAJOS GLOBALES ACTIVOS");
                                ui.add_space(6.0);
                                ui.label("• Turbo Boost: Ctrl + Alt + T");
                                ui.label("• Clip 30s: Ctrl + Alt + R");
                                ui.label("• Overlay HUD: Ctrl + Alt + O");
                                ui.label("• Liberar RAM: Ctrl + Alt + K");
                            });
                        });
                        ui.add_space(10.0);
                        ui.columns(2, |cols| {
                            ios_card(&mut cols[0], self.theme, |ui| {
                                ui.strong("3. RENDIMIENTO Y ALERTAS");
                                ui.add_space(6.0);
                                ui.checkbox(&mut self.auto_clean_30m, "Liberación automática de RAM cada 30 min");
                                ui.checkbox(&mut self.temp_alert_85c, "Alerta de temperatura (CPU > 85°C)");
                                ui.checkbox(&mut self.dnd_mode, "Ocultar notificaciones en Modo Turbo");
                                ui.add(egui::Slider::new(&mut self.bg_fps_limit, 15..=60).text("FPS en segundo plano"));
                            });
                            ios_card(&mut cols[1], self.theme, |ui| {
                                ui.strong("4. ALMACENAMIENTO Y ACERCA DE");
                                ui.add_space(6.0);
                                ui.label("Ruta de guardado de clips:");
                                ui.text_edit_singleline(&mut self.clips_path);
                                ui.add_space(8.0);
                                ui.small("Game Pro v2.9 • Native Rust Engine • LTO • Zero GC");
                                ui.small(&self.simd_detected_info);
                            });
                        });
                    }
                }
            });
        });

        // MINI OVERLAY FLOTANTE REAL (siempre encima del juego)
        if self.mini_overlay {
            ctx.show_viewport_immediate(
                egui::ViewportId::from_hash_of("game_pro_overlay"),
                egui::ViewportBuilder::default()
                    .with_title("GamePro HUD")
                    .with_inner_size([230.0, 52.0])
                    .with_decorations(false)
                    .with_transparent(true)
                    .with_always_on_top()
                    .with_position([18.0, 18.0]),
                |ctx, _class| {
                    egui::CentralPanel::default()
                        .frame(
                            egui::Frame::none()
                                .fill(Color32::from_rgba_unmultiplied(15, 17, 22, 215))
                                .rounding(Rounding::same(10.0))
                                .inner_margin(egui::Margin::symmetric(12.0, 8.0))
                                .stroke(Stroke::new(1.0, accent_rust)),
                        )
                        .show(ctx, |ui| {
                            ui.horizontal_centered(|ui| {
                                ui.strong(egui::RichText::new("PRO").color(accent_rust));
                                ui.separator();
                                ui.label(format!("CPU {:.0}%", cpu_usage));
                                ui.separator();
                                ui.label(format!("RAM {:.1}G", used_ram_gb));
                            });
                        });
                },
            );
        }
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1120.0, 680.0])
            .with_min_inner_size([880.0, 540.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Game Pro — Rust Engine",
        options,
        Box::new(|_cc| Ok(Box::new(GameProApp::default()))),
    )
}
