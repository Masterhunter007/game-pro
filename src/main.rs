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
            let ram_gb = self.sys.used_memory() as f64 / 1_073_74
