use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, Pos2, Rect, Stroke, Vec2};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BenchResult {
    Ok { wall_us: u64, cpu_us: u64 },
    Failed,
}

impl BenchResult {
    /// Combined score preferring lower CPU usage and faster frame time.
    fn score(self) -> u64 {
        match self {
            BenchResult::Ok { wall_us, cpu_us } => cpu_us.saturating_add(wall_us / 2),
            BenchResult::Failed => u64::MAX,
        }
    }
}

pub fn renderer_name(r: eframe::Renderer) -> &'static str {
    match r {
        eframe::Renderer::Glow => "glow",
        eframe::Renderer::Wgpu => "wgpu",
    }
}

pub fn to_pref(r: eframe::Renderer) -> crate::config::RendererPreference {
    match r {
        eframe::Renderer::Glow => crate::config::RendererPreference::Glow,
        eframe::Renderer::Wgpu => crate::config::RendererPreference::Wgpu,
    }
}

/// Resolves the startup renderer from saved config, only running the benchmark
/// when `renderer_preference == Auto` and no `cached_best_renderer` is saved yet.
/// Returns `(chosen_renderer, newly_benchmarked_pref)`.
pub fn resolve_startup_renderer(
    cfg: &crate::config::WorkspaceConfig,
) -> (eframe::Renderer, Option<crate::config::RendererPreference>) {
    match cfg.renderer_preference {
        crate::config::RendererPreference::Glow => (eframe::Renderer::Glow, None),
        crate::config::RendererPreference::Wgpu => (eframe::Renderer::Wgpu, None),
        crate::config::RendererPreference::Auto => match cfg.cached_best_renderer {
            Some(crate::config::RendererPreference::Glow) => (eframe::Renderer::Glow, None),
            Some(crate::config::RendererPreference::Wgpu) => (eframe::Renderer::Wgpu, None),
            _ => {
                let best = select_best_renderer();
                (best, Some(to_pref(best)))
            }
        },
    }
}

/// Runs hidden single-frame-loop probes for both Glow (OpenGL) and Wgpu (DX12/Vulkan)
/// at launch and picks whichever succeeds with lower CPU + frame time.
pub fn select_best_renderer() -> eframe::Renderer {
    let glow = run_probe("glow");
    let wgpu = run_probe("wgpu");

    let chosen = match (glow, wgpu) {
        (BenchResult::Ok { .. }, BenchResult::Failed) => eframe::Renderer::Glow,
        (BenchResult::Failed, BenchResult::Ok { .. }) => eframe::Renderer::Wgpu,
        (BenchResult::Ok { .. }, BenchResult::Ok { .. }) => {
            if wgpu.score() < glow.score() {
                eframe::Renderer::Wgpu
            } else {
                eframe::Renderer::Glow
            }
        }
        (BenchResult::Failed, BenchResult::Failed) => eframe::Renderer::Glow,
    };
    eprintln!(
        "[renderer-bench] glow={glow:?} wgpu={wgpu:?} -> selected={}",
        renderer_name(chosen)
    );
    chosen
}

fn run_probe(name: &str) -> BenchResult {
    let Ok(exe) = std::env::current_exe() else {
        return BenchResult::Failed;
    };
    let mut cmd = Command::new(exe);
    cmd.arg("--bench-renderer")
        .arg(name)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let Ok(mut child) = cmd.spawn() else {
        return BenchResult::Failed;
    };

    let deadline = Instant::now() + Duration::from_secs(4);
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(15));
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return BenchResult::Failed;
            }
        }
    }

    let Ok(out) = child.wait_with_output() else {
        return BenchResult::Failed;
    };
    if !out.status.success() {
        return BenchResult::Failed;
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    parse_bench_output(&stdout)
}

pub fn parse_bench_output(stdout: &str) -> BenchResult {
    for line in stdout.lines() {
        let mut parts = line.split_whitespace();
        if parts.next() == Some("BENCH_OK") {
            if let (Some(w), Some(c)) = (parts.next(), parts.next()) {
                if let (Ok(wall_us), Ok(cpu_us)) = (w.parse::<u64>(), c.parse::<u64>()) {
                    return BenchResult::Ok { wall_us, cpu_us };
                }
            }
        }
    }
    BenchResult::Failed
}

pub fn run_bench_child(renderer_arg: &str) -> eframe::Result<()> {
    let renderer = match renderer_arg {
        "wgpu" => eframe::Renderer::Wgpu,
        _ => eframe::Renderer::Glow,
    };

    let viewport = egui::ViewportBuilder::default()
        .with_title("AMUI Renderer Probe")
        .with_inner_size([800.0, 600.0])
        .with_visible(false)
        .with_decorations(false)
        .with_taskbar(false);

    let options = eframe::NativeOptions {
        viewport,
        renderer,
        ..Default::default()
    };

    eframe::run_native(
        "AMUI Renderer Probe",
        options,
        Box::new(|_cc| Ok(Box::new(BenchApp::default()))),
    )
}

#[derive(Default)]
struct BenchApp {
    frame_idx: u32,
    start_wall: Option<Instant>,
    start_cpu_us: u64,
    reported: bool,
}

impl eframe::App for BenchApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        const WARMUP_FRAMES: u32 = 2;
        const TIMED_FRAMES: u32 = 10;

        if self.frame_idx == WARMUP_FRAMES {
            self.start_wall = Some(Instant::now());
            self.start_cpu_us = process_cpu_us();
        }

        egui::CentralPanel::default().show(ui, |ui| {
            let rect = ui.available_rect_before_wrap();
            let p = ui.painter_at(rect);
            draw_synthetic_chart(&p, rect, self.frame_idx);
        });

        self.frame_idx += 1;
        if self.frame_idx >= WARMUP_FRAMES + TIMED_FRAMES {
            if !self.reported {
                self.reported = true;
                let wall_us = self
                    .start_wall
                    .map_or(0, |t| t.elapsed().as_micros() as u64);
                let cpu_us = process_cpu_us().saturating_sub(self.start_cpu_us);
                println!("BENCH_OK {wall_us} {cpu_us}");
            }
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        } else {
            ui.ctx().request_repaint();
        }
    }
}

fn draw_synthetic_chart(painter: &egui::Painter, rect: Rect, phase: u32) {
    let bars = 300usize;
    let dx = (rect.width() / bars as f32).max(1.0);
    let mut ema_pts = Vec::with_capacity(bars);
    let mut bb_up = Vec::with_capacity(bars);
    let mut bb_dn = Vec::with_capacity(bars);

    for i in 0..bars {
        let t = (i as f32 + phase as f32 * 0.25) * 0.12;
        let mid = rect.center().y + t.sin() * (rect.height() * 0.22);
        let wick = 18.0 + (t * 1.7).cos().abs() * 14.0;
        let body = 7.0 + (t * 0.9).sin().abs() * 9.0;
        let x = rect.left() + i as f32 * dx;
        let bull = i % 2 == 0;
        let col = if bull {
            Color32::from_rgb(38, 166, 154)
        } else {
            Color32::from_rgb(239, 83, 80)
        };
        painter.line_segment(
            [Pos2::new(x, mid - wick), Pos2::new(x, mid + wick)],
            Stroke::new(1.0, col),
        );
        painter.rect_filled(
            Rect::from_center_size(Pos2::new(x, mid), Vec2::new((dx * 0.65).max(1.5), body)),
            0.0,
            col,
        );
        ema_pts.push(Pos2::new(x, mid + 6.0));
        bb_up.push(Pos2::new(x, mid - 28.0));
        bb_dn.push(Pos2::new(x, mid + 28.0));
    }

    painter.line(ema_pts, Stroke::new(1.5, Color32::from_rgb(56, 189, 248)));
    painter.line(bb_up, Stroke::new(1.2, Color32::from_rgb(245, 158, 11)));
    painter.line(bb_dn, Stroke::new(1.2, Color32::from_rgb(245, 158, 11)));
}

#[cfg(windows)]
fn process_cpu_us() -> u64 {
    use windows_sys::Win32::Foundation::FILETIME;
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};

    unsafe {
        let mut creation: FILETIME = std::mem::zeroed();
        let mut exit: FILETIME = std::mem::zeroed();
        let mut kernel: FILETIME = std::mem::zeroed();
        let mut user: FILETIME = std::mem::zeroed();
        if GetProcessTimes(
            GetCurrentProcess(),
            &mut creation,
            &mut exit,
            &mut kernel,
            &mut user,
        ) != 0
        {
            let k = ((kernel.dwHighDateTime as u64) << 32) | (kernel.dwLowDateTime as u64);
            let u = ((user.dwHighDateTime as u64) << 32) | (user.dwLowDateTime as u64);
            // FILETIME is in 100-nanosecond intervals.
            (k + u) / 10
        } else {
            0
        }
    }
}

#[cfg(not(windows))]
fn process_cpu_us() -> u64 {
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_and_score_bench_output() {
        assert_eq!(parse_bench_output("noise\n"), BenchResult::Failed);
        let fast = parse_bench_output("BENCH_OK 12000 4000\n");
        let slow = parse_bench_output("BENCH_OK 20000 9000\n");
        assert!(fast.score() < slow.score());
    }
}
