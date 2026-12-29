use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, CornerRadius, RichText, Stroke};

use crate::i18n::Language;
use crate::theme::ThemePalette;
use crate::ui_icons::{self, UiIcon};

use super::AdvancedMetaApp;

const MAX_NOTIFICATIONS: usize = 120;
const MAX_VISIBLE_TOASTS: usize = 4;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum NotificationKind {
    PriceAlarm {
        alert_id: u64,
        symbol: String,
        priority: u8,
    },
    Guardian,
    Trade,
    News,
    System,
}

impl NotificationKind {
    pub(crate) fn icon(&self) -> UiIcon {
        match self {
            Self::PriceAlarm { .. } => UiIcon::Alarms,
            Self::Guardian | Self::News | Self::System => UiIcon::Warning,
            Self::Trade => UiIcon::Check,
        }
    }

    pub(crate) fn tag_label(&self, tr: bool) -> &'static str {
        match (self, tr) {
            (Self::PriceAlarm { .. }, false) => "Alarm",
            (Self::PriceAlarm { .. }, true) => "Alarm",
            (Self::Guardian, false) => "Guardian",
            (Self::Guardian, true) => "Guardian",
            (Self::Trade, false) => "Trade",
            (Self::Trade, true) => "İşlem",
            (Self::News, false) => "News",
            (Self::News, true) => "Haber",
            (Self::System, false) => "System",
            (Self::System, true) => "Sistem",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NotificationSeverity {
    Info,
    Success,
    Warning,
    Error,
}

impl NotificationSeverity {
    pub(crate) fn color(self, pal: &ThemePalette) -> Color32 {
        match self {
            Self::Info => pal.accent,
            Self::Success => pal.ok_fg,
            Self::Warning => pal.warn_fg,
            Self::Error => pal.err_fg,
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct AppNotification {
    pub id: u64,
    pub kind: NotificationKind,
    pub severity: NotificationSeverity,
    pub title: String,
    pub message: String,
    pub detail: String,
    pub timestamp: String,
    pub created_at: Instant,
    pub ttl_secs: u64,
    pub toast_visible: bool,
    pub read: bool,
    pub symbol: Option<String>,
}

impl AppNotification {
    pub(crate) fn accent_color(&self, pal: &ThemePalette) -> Color32 {
        match &self.kind {
            NotificationKind::PriceAlarm { priority: 1, .. } => pal.err_fg,
            NotificationKind::PriceAlarm { priority: 2, .. } => Color32::from_rgb(245, 140, 30),
            NotificationKind::PriceAlarm { .. } => Color32::from_rgb(230, 200, 60),
            _ => self.severity.color(pal),
        }
    }
}

#[derive(Default)]
pub(super) struct NotificationCenter {
    next_id: u64,
    pub items: Vec<AppNotification>,
    pub panel_open: bool,
}

impl NotificationCenter {
    pub fn push(
        &mut self,
        kind: NotificationKind,
        severity: NotificationSeverity,
        title: impl Into<String>,
        message: impl Into<String>,
        detail: impl Into<String>,
        symbol: Option<String>,
        ttl_secs: u64,
    ) -> u64 {
        self.next_id += 1;
        let id = self.next_id;
        let timestamp = chrono::Local::now().format("%H:%M:%S").to_string();
        self.items.push(AppNotification {
            id,
            kind,
            severity,
            title: title.into(),
            message: message.into(),
            detail: detail.into(),
            timestamp,
            created_at: Instant::now(),
            ttl_secs,
            toast_visible: true,
            read: false,
            symbol,
        });
        if self.items.len() > MAX_NOTIFICATIONS {
            let excess = self.items.len() - MAX_NOTIFICATIONS;
            self.items.drain(0..excess);
        }
        id
    }

    pub fn expire_toasts(&mut self, has_ringing_alarm: bool) {
        let now = Instant::now();
        for item in &mut self.items {
            if !item.toast_visible {
                continue;
            }
            if matches!(item.kind, NotificationKind::PriceAlarm { .. }) && has_ringing_alarm {
                continue;
            }
            if now.duration_since(item.created_at) >= Duration::from_secs(item.ttl_secs) {
                item.toast_visible = false;
            }
        }
    }

    /// Dismisses a toast from the popup stack (keeping it in the center history)
    /// and returns the alarm ID if it was a price alarm.
    pub fn dismiss_toast(&mut self, id: u64) -> Option<u64> {
        let item = self.items.iter_mut().find(|n| n.id == id)?;
        item.toast_visible = false;
        item.read = true;
        match item.kind {
            NotificationKind::PriceAlarm { alert_id, .. } => Some(alert_id),
            _ => None,
        }
    }

    pub fn unread_count(&self) -> usize {
        self.items.iter().filter(|n| !n.read).count()
    }

    pub fn mark_all_read(&mut self) {
        for item in &mut self.items {
            item.read = true;
        }
    }

    pub fn clear(&mut self) {
        self.items.clear();
    }
}

impl AdvancedMetaApp {
    pub(super) fn notify(
        &mut self,
        kind: NotificationKind,
        severity: NotificationSeverity,
        title: impl Into<String>,
        message: impl Into<String>,
        detail: impl Into<String>,
        symbol: Option<String>,
        ttl_secs: u64,
    ) -> u64 {
        self.notifications
            .push(kind, severity, title, message, detail, symbol, ttl_secs)
    }

    pub(super) fn render_notifications(&mut self, ctx: &egui::Context, pal: &ThemePalette) {
        let has_ringing = self.worker.has_ringing_alarms();
        self.notifications.expire_toasts(has_ringing);
        self.render_toast_stack(ctx, pal);
        self.render_notification_center_window(ctx, pal);
    }

    fn render_toast_stack(&mut self, ctx: &egui::Context, pal: &ThemePalette) {
        let visible_ids: Vec<u64> = self
            .notifications
            .items
            .iter()
            .rev()
            .filter(|n| n.toast_visible)
            .take(MAX_VISIBLE_TOASTS)
            .map(|n| n.id)
            .collect();
        if visible_ids.is_empty() {
            return;
        }

        let tr = matches!(self.language, Language::Turkish);
        let mut dismiss_id: Option<u64> = None;
        let mut open_sym: Option<String> = None;

        egui::Area::new(egui::Id::unique("notification_center_toasts"))
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, -34.0))
            .show(ctx, |ui| {
                ui.set_max_width(350.0);
                for id in visible_ids {
                    let Some(n) = self.notifications.items.iter().find(|x| x.id == id) else {
                        continue;
                    };
                    let accent = n.accent_color(pal);
                    let icon = match (&n.kind, n.severity) {
                        (NotificationKind::Trade, NotificationSeverity::Error) => UiIcon::Warning,
                        (NotificationKind::Trade, NotificationSeverity::Warning) => UiIcon::Warning,
                        _ => n.kind.icon(),
                    };
                    egui::Frame::popup(ui.style())
                        .fill(pal.window_fill)
                        .stroke(Stroke::new(1.5, accent))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(10.0)
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui_icons::icon(ui, icon, 14.0, accent);
                                ui.colored_label(accent, RichText::new(&n.title).strong());
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        let dismiss_lbl = match (&n.kind, tr) {
                                            (NotificationKind::PriceAlarm { .. }, true) => {
                                                "Durdur / Kapat"
                                            }
                                            (NotificationKind::PriceAlarm { .. }, false) => {
                                                "Dismiss"
                                            }
                                            (_, true) => "Kapat",
                                            (_, false) => "Dismiss",
                                        };
                                        if ui.small_button(dismiss_lbl).clicked() {
                                            dismiss_id = Some(n.id);
                                        }
                                        if let Some(sym) = &n.symbol {
                                            let chart_lbl = if tr { "Grafik" } else { "Chart" };
                                            if ui.small_button(chart_lbl).clicked() {
                                                open_sym = Some(sym.clone());
                                            }
                                        }
                                    },
                                );
                            });
                            if !n.message.is_empty() {
                                ui.label(&n.message);
                            }
                            if !n.detail.is_empty() {
                                ui.weak(&n.detail);
                            }
                        });
                    ui.add_space(4.0);
                }
            });

        if let Some(id) = dismiss_id {
            if let Some(alert_id) = self.notifications.dismiss_toast(id) {
                self.worker.stop_ringing_alarm(alert_id);
            }
        }
        if let Some(sym) = open_sym {
            self.focus_or_open_chart_for_symbol(&sym);
        }
    }

    fn render_notification_center_window(&mut self, ctx: &egui::Context, pal: &ThemePalette) {
        if !self.notifications.panel_open {
            return;
        }
        let tr = matches!(self.language, Language::Turkish);
        let title = if tr {
            "Bildirim Merkezi"
        } else {
            "Notification Center"
        };
        let mut open = self.notifications.panel_open;
        let mut open_sym: Option<String> = None;
        let mut stop_alarm_id: Option<u64> = None;

        egui::Window::new(title)
            .id(egui::Id::unique("notification_center_window"))
            .title_bar(false)
            .open(&mut open)
            .default_size([400.0, 420.0])
            .resizable(true)
            .anchor(egui::Align2::RIGHT_BOTTOM, egui::vec2(-14.0, -34.0))
            .show(ctx, |ui| {
                let mut bar_open = true;
                super::modal_title_bar(ui, title, &mut bar_open);
                if !bar_open {
                    self.notifications.panel_open = false;
                }
                ui.horizontal(|ui| {
                    let unread = self.notifications.unread_count();
                    ui.weak(if tr {
                        format!("{} bildirim ({unread} okunmamış)", self.notifications.items.len())
                    } else {
                        format!("{} notifications ({unread} unread)", self.notifications.items.len())
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let clear_lbl = if tr { "Temizle" } else { "Clear all" };
                        if ui.small_button(clear_lbl).clicked() {
                            self.notifications.clear();
                        }
                        let read_lbl = if tr { "Okundu" } else { "Mark all read" };
                        if ui.small_button(read_lbl).clicked() {
                            self.notifications.mark_all_read();
                        }
                    });
                });
                ui.separator();

                if self.notifications.items.is_empty() {
                    ui.add_space(24.0);
                    ui.centered_and_justified(|ui| {
                        ui.weak(if tr {
                            "Henüz bildirim yok."
                        } else {
                            "No notifications yet."
                        });
                    });
                } else {
                    egui::ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            for n in self.notifications.items.iter().rev() {
                                let accent = n.severity.color(pal);
                                let fill = if n.read {
                                    pal.panel_fill
                                } else {
                                    pal.window_fill
                                };
                                egui::Frame::NONE
                                    .fill(fill)
                                    .stroke(Stroke::new(
                                        if n.read { 0.5 } else { 1.0 },
                                        if n.read { pal.muted_fg } else { accent },
                                    ))
                                    .corner_radius(CornerRadius::same(6))
                                    .inner_margin(8.0)
                                    .show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            ui_icons::icon(ui, n.kind.icon(), 13.0, accent);
                                            ui.colored_label(
                                                accent,
                                                RichText::new(format!(
                                                    "[{}] {}",
                                                    n.kind.tag_label(tr),
                                                    n.title
                                                ))
                                                .strong()
                                                .size(12.5),
                                            );
                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    ui.weak(
                                                        RichText::new(&n.timestamp).size(11.0),
                                                    );
                                                    if let Some(sym) = &n.symbol {
                                                        let chart_lbl =
                                                            if tr { "Grafik" } else { "Chart" };
                                                        if ui.small_button(chart_lbl).clicked() {
                                                            open_sym = Some(sym.clone());
                                                        }
                                                    }
                                                    if let NotificationKind::PriceAlarm {
                                                        alert_id,
                                                        ..
                                                    } = n.kind
                                                    {
                                                        if self.worker.has_ringing_alarms()
                                                            && ui
                                                                .small_button(if tr {
                                                                    "Durdur"
                                                                } else {
                                                                    "Stop"
                                                                })
                                                                .clicked()
                                                        {
                                                            stop_alarm_id = Some(alert_id);
                                                        }
                                                    }
                                                },
                                            );
                                        });
                                        if !n.message.is_empty() {
                                            ui.label(RichText::new(&n.message).size(12.5));
                                        }
                                        if !n.detail.is_empty() {
                                            ui.weak(RichText::new(&n.detail).size(11.5));
                                        }
                                    });
                                ui.add_space(4.0);
                            }
                        });
                }
            });

        if !open {
            self.notifications.panel_open = false;
        }
        if let Some(sym) = open_sym {
            self.focus_or_open_chart_for_symbol(&sym);
        }
        if let Some(id) = stop_alarm_id {
            self.worker.stop_ringing_alarm(id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notification_center_tracks_unread_and_dismisses_alarm_toast() {
        let mut nc = NotificationCenter::default();
        let id1 = nc.push(
            NotificationKind::Guardian,
            NotificationSeverity::Error,
            "Order Cancelled",
            "Daily loss limit reached",
            "",
            Some("EURUSD".into()),
            10,
        );
        let id2 = nc.push(
            NotificationKind::PriceAlarm {
                alert_id: 42,
                symbol: "XAUUSD".into(),
                priority: 3,
            },
            NotificationSeverity::Warning,
            "XAUUSD",
            "Bid >= 2650",
            "",
            Some("XAUUSD".into()),
            12,
        );
        assert_eq!(nc.unread_count(), 2);
        assert_eq!(nc.dismiss_toast(id1), None);
        assert_eq!(nc.unread_count(), 1);
        assert!(!nc.items[0].toast_visible);
        assert_eq!(nc.dismiss_toast(id2), Some(42));
        assert_eq!(nc.unread_count(), 0);
        assert_eq!(nc.items.len(), 2);
        nc.clear();
        assert!(nc.items.is_empty());
    }
}
