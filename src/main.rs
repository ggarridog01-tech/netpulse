#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui::{
    self, Align, Button, CentralPanel, Color32, Frame, Layout, Margin, Pos2, Rect, RichText,
    Rounding, Stroke, TopBottomPanel, Vec2,
};
use std::collections::VecDeque;
use std::net::ToSocketAddrs;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

const MAX_HISTORY: usize = 45;

#[derive(Clone)]
struct TargetHost {
    id: usize,
    label: String,
    address: String,
    port: u16,
    history: VecDeque<Option<f32>>,
    sent: u64,
    lost: u64,
    active: bool,
}

impl TargetHost {
    fn new(id: usize, label: &str, address: &str, port: u16) -> Self {
        Self {
            id,
            label: label.to_string(),
            address: address.to_string(),
            port,
            history: VecDeque::with_capacity(MAX_HISTORY),
            sent: 0,
            lost: 0,
            active: true,
        }
    }

    fn last_ms(&self) -> Option<f32> {
        self.history.back().copied().flatten()
    }

    fn avg_ms(&self) -> Option<f32> {
        let valid: Vec<f32> = self.history.iter().filter_map(|&x| x).collect();
        if valid.is_empty() { None } else { Some(valid.iter().sum::<f32>() / valid.len() as f32) }
    }

    fn loss_pct(&self) -> f32 {
        if self.sent == 0 { 0.0 } else { (self.lost as f32 / self.sent as f32) * 100.0 }
    }
}

struct NetPulseApp {
    hosts: Arc<Mutex<Vec<TargetHost>>>,
    new_label: String,
    new_ip: String,
    new_port: String,
    next_id: usize,
    is_running: Arc<Mutex<bool>>,
}
impl NetPulseApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        cc.egui_ctx.set_visuals(egui::Visuals::dark());
        let initial_hosts = vec![
            TargetHost::new(1, "Cloudflare DNS", "1.1.1.1", 443),
            TargetHost::new(2, "Google DNS", "8.8.8.8", 443),
            TargetHost::new(3, "Quad9 DNS", "9.9.9.9", 443),
        ];
        let hosts = Arc::new(Mutex::new(initial_hosts));
        let is_running = Arc::new(Mutex::new(true));

        let hosts_bg = Arc::clone(&hosts);
        let running_bg = Arc::clone(&is_running);
        let ctx_bg = cc.egui_ctx.clone();

        thread::spawn(move || loop {
            if *running_bg.lock().unwrap() {
                let snapshot: Vec<(usize, String, u16, bool)> = hosts_bg
                    .lock().unwrap().iter()
                    .map(|h| (h.id, h.address.clone(), h.port, h.active))
                    .collect();

                for (id, addr, port, active) in snapshot {
                    if !active { continue; }
                    let result = measure_latency(&addr, port, Duration::from_millis(1500));
                    if let Ok(mut list) = hosts_bg.lock() {
                        if let Some(host) = list.iter_mut().find(|h| h.id == id) {
                            host.sent += 1;
                            if result.is_none() { host.lost += 1; }
                            if host.history.len() >= MAX_HISTORY { host.history.pop_front(); }
                            host.history.push_back(result);
                        }
                    }
                    ctx_bg.request_repaint();
                }
            }
            thread::sleep(Duration::from_secs(1));
        });

        Self {
            hosts,
            new_label: String::new(),
            new_ip: String::new(),
            new_port: String::from("443"),
            next_id: 4,
            is_running,
        }
    }
}

fn measure_latency(host: &str, _port: u16, timeout: Duration) -> Option<f32> {
    let target = format!("{}:0", host.trim());
    let ip = target.to_socket_addrs().ok()?.next()?.ip();
    let data = [0u8; 32];
    let options = ping_rs::PingOptions {
        ttl: 128,
        dont_fragment: true,
    };
    let reply = ping_rs::send_ping(&ip, timeout, &data, Some(&options)).ok()?;
    Some(reply.rtt as f32)
}

impl eframe::App for NetPulseApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        TopBottomPanel::top("header")
            .frame(Frame::none().fill(Color32::from_rgb(28, 30, 35)).inner_margin(Margin::symmetric(20.0, 14.0)).stroke(Stroke::new(1.0_f32, Color32::from_gray(45))))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("NetPulse").size(20.0).strong().color(Color32::from_rgb(65, 175, 245)));
                    ui.label(RichText::new("Public IP Latency Monitor").size(13.0).weak());
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let mut running = self.is_running.lock().unwrap();
                        let btn_text = if *running { "Pause" } else { "Resume" };
                        let btn_color = if *running { Color32::from_rgb(45, 130, 190) } else { Color32::from_rgb(60, 165, 115) };
                        if ui.add(Button::new(RichText::new(btn_text).color(Color32::WHITE)).fill(btn_color)).clicked() {
                            *running = !*running;
                        }
                    });
                });
            });

        CentralPanel::default()
            .frame(Frame::none().fill(Color32::from_rgb(20, 22, 26)).inner_margin(Margin::symmetric(24.0, 18.0)))
            .show(ctx, |ui| {
                Frame::none().fill(Color32::from_rgb(28, 30, 35)).stroke(Stroke::new(1.0_f32, Color32::from_gray(48))).rounding(Rounding::same(8.0)).inner_margin(Margin::same(12.0)).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.add_sized([140.0, 28.0], egui::TextEdit::singleline(&mut self.new_label).hint_text("Name (e.g. AWS)"));
                        ui.add_sized([180.0, 28.0], egui::TextEdit::singleline(&mut self.new_ip).hint_text("Public IP or Domain"));
                        ui.add_sized([60.0, 28.0], egui::TextEdit::singleline(&mut self.new_port).hint_text("Port"));
                        if ui.add_sized([95.0, 28.0], Button::new(RichText::new("+ Add Host").color(Color32::WHITE)).fill(Color32::from_rgb(40, 135, 195))).clicked() && !self.new_ip.trim().is_empty() {
                            let port = self.new_port.trim().parse::<u16>().unwrap_or(443);
                            let label = if self.new_label.trim().is_empty() { self.new_ip.trim().to_string() } else { self.new_label.trim().to_string() };
                            self.hosts.lock().unwrap().push(TargetHost::new(self.next_id, &label, self.new_ip.trim(), port));
                            self.next_id += 1;
                            self.new_label.clear();
                            self.new_ip.clear();
                        }
                    });
                });

                ui.add_space(16.0);

                egui::ScrollArea::vertical().show(ui, |ui| {
                    let mut to_remove = None;
                    let mut hosts = self.hosts.lock().unwrap();
                    for host in hosts.iter_mut() {
                        let (status_text, status_color) = match host.last_ms() {
                            Some(ms) if ms < 60.0 => (format!("{:.1} ms", ms), Color32::from_rgb(65, 200, 130)),
                            Some(ms) if ms < 150.0 => (format!("{:.1} ms", ms), Color32::from_rgb(235, 185, 60)),
                            Some(ms) => (format!("{:.1} ms", ms), Color32::from_rgb(240, 110, 70)),
                            None if host.sent > 0 => ("TIMEOUT".to_string(), Color32::from_rgb(235, 75, 75)),
                            None => ("WAIT...".to_string(), Color32::from_gray(140)),
                        };

                        Frame::none().fill(Color32::from_rgb(28, 30, 35)).stroke(Stroke::new(1.0_f32, Color32::from_gray(48))).rounding(Rounding::same(8.0)).inner_margin(Margin::same(14.0)).show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.label(RichText::new(&host.label).size(15.5).strong());
                                    ui.label(RichText::new(format!("{} (ICMP)", host.address)).size(12.0).monospace().weak());
                                });
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if ui.small_button("X").clicked() { to_remove = Some(host.id); }
                                    ui.add_space(12.0);
                                    ui.label(RichText::new(&status_text).size(18.0).monospace().strong().color(status_color));
                                });
                            });

                            ui.add_space(8.0);
                            draw_sparkline(ui, &host.history);
                            ui.add_space(6.0);

                            ui.horizontal(|ui| {
                                let avg_str = host.avg_ms().map(|a| format!("Avg: {:.1} ms", a)).unwrap_or_else(|| "Avg: --".into());
                                ui.label(RichText::new(avg_str).size(12.0).weak());
                                ui.add_space(16.0);
                                ui.label(RichText::new(format!("Loss: {:.1}% ({}/{})", host.loss_pct(), host.lost, host.sent)).size(12.0).weak());
                            });
                        });
                        ui.add_space(10.0);
                    }
                    if let Some(id) = to_remove { hosts.retain(|h| h.id != id); }
                });
            });
    }
}

fn draw_sparkline(ui: &mut egui::Ui, history: &VecDeque<Option<f32>>) {
    let desired_size = Vec2::new(ui.available_width(), 32.0);
    let (rect, _resp) = ui.allocate_exact_size(desired_size, egui::Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, Rounding::same(4.0), Color32::from_rgb(20, 22, 26));
    if history.is_empty() { return; }

    let max_val = history.iter().filter_map(|&v| v).fold(50.0_f32, |acc, v| acc.max(v));
    let bar_w = rect.width() / MAX_HISTORY as f32;
    for (i, sample) in history.iter().enumerate() {
        let x = rect.min.x + i as f32 * bar_w;
        match sample {
            Some(ms) => {
                let h = ((ms / max_val) * (rect.height() - 4.0)).clamp(3.0, rect.height() - 4.0);
                let color = if *ms < 60.0 { Color32::from_rgb(65, 200, 130) } else if *ms < 150.0 { Color32::from_rgb(235, 185, 60) } else { Color32::from_rgb(240, 110, 70) };
                painter.rect_filled(Rect::from_min_max(Pos2::new(x + 1.0, rect.max.y - h - 2.0), Pos2::new(x + bar_w - 1.0, rect.max.y - 2.0)), Rounding::same(1.5), color);
            }
            None => {
                painter.rect_filled(Rect::from_min_max(Pos2::new(x + 1.0, rect.min.y + 4.0), Pos2::new(x + bar_w - 1.0, rect.max.y - 2.0)), Rounding::same(1.5), Color32::from_rgb(210, 60, 60));
            }
        }
    }
}

fn load_window_icon() -> Option<egui::IconData> {
    let bytes = include_bytes!("../assets/icon.png");
    let img = image::load_from_memory(bytes).ok()?.into_rgba8();
    let (width, height) = img.dimensions();
    Some(egui::IconData { rgba: img.into_raw(), width, height })
}

fn main() -> eframe::Result<()> {
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([600.0, 540.0])
        .with_min_inner_size([480.0, 420.0])
        .with_title("NetPulse");

    if let Some(icon) = load_window_icon() {
        viewport = viewport.with_icon(icon);
    }

    let options = eframe::NativeOptions { viewport, ..Default::default() };
    eframe::run_native("NetPulse", options, Box::new(|cc| Ok(Box::new(NetPulseApp::new(cc)))))
}