use std::collections::HashMap;

use chrono::DateTime;
use eframe::egui::{self, Color32, RichText, Stroke};
use serde::{Deserialize, Serialize};

use crate::indicators::infer_digits;
use crate::protocol::{
    estimate_price_pnl, format_pnl_badge, AccountPayload, CalendarItem, CodebaseItem,
    ExposureItem, HistoryDealItem, HistoryOrderItem, NewsItem, OrderItem, PositionItem,
};
use crate::theme::{AppTheme, ThemePalette};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ToolboxTab {
    Trades,
    Exposure,
    History,
    News,
    Mailbox,
    Calendar,
    Alerts,
    Articles,
    Codebase,
    Experts,
    Journal,
}

impl ToolboxTab {
    pub const ALL: [ToolboxTab; 11] = [
        ToolboxTab::Trades,
        ToolboxTab::Exposure,
        ToolboxTab::History,
        ToolboxTab::News,
        ToolboxTab::Mailbox,
        ToolboxTab::Calendar,
        ToolboxTab::Alerts,
        ToolboxTab::Articles,
        ToolboxTab::Codebase,
        ToolboxTab::Experts,
        ToolboxTab::Journal,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ToolboxTab::Trades => "Trades",
            ToolboxTab::Exposure => "Exposure",
            ToolboxTab::History => "History",
            ToolboxTab::News => "News",
            ToolboxTab::Mailbox => "Mailbox",
            ToolboxTab::Calendar => "Calendar",
            ToolboxTab::Alerts => "Alerts",
            ToolboxTab::Articles => "Articles",
            ToolboxTab::Codebase => "Codebase",
            ToolboxTab::Experts => "Experts",
            ToolboxTab::Journal => "Journal",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AlertCondition {
    BidGte,
    BidLte,
    AskGte,
    AskLte,
    SpreadGte,
}

impl AlertCondition {
    pub const ALL: [AlertCondition; 5] = [
        AlertCondition::BidGte,
        AlertCondition::BidLte,
        AlertCondition::AskGte,
        AlertCondition::AskLte,
        AlertCondition::SpreadGte,
    ];

    pub fn label(self) -> &'static str {
        match self {
            AlertCondition::BidGte => "Bid >=",
            AlertCondition::BidLte => "Bid <=",
            AlertCondition::AskGte => "Ask >=",
            AlertCondition::AskLte => "Ask <=",
            AlertCondition::SpreadGte => "Spread >=",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PriceAlert {
    pub id: u64,
    pub symbol: String,
    pub condition: AlertCondition,
    pub value: f64,
    pub note: String,
    pub enabled: bool,
    pub hits: u32,
    pub last_triggered: String,
}

#[derive(Debug, Clone)]
pub struct MailboxMessage {
    pub id: u64,
    pub time: String,
    pub from: String,
    pub subject: String,
    pub body: String,
    pub unread: bool,
}

#[derive(Debug, Clone)]
pub struct LogEntry {
    pub time: String,
    pub source: String,
    pub message: String,
    pub is_error: bool,
    pub is_ok: bool,
}

pub enum ToolboxAction {
    SelectSymbol(String),
    ClosePosition(u64),
    ModifyPosition { ticket: u64, sl: f64, tp: f64 },
    ModifyOrder { ticket: u64, price: f64, sl: f64, tp: f64 },
    CancelOrder(u64),
    ChangeHistoryDays(u32),
    RefreshNews,
    RefreshCalendar,
    RefreshCodebase,
    RefreshLogs,
    AddAlert {
        symbol: String,
        condition: AlertCondition,
        value: f64,
        note: String,
    },
    ToggleAlert(u64),
    MoveAlert { id: u64, value: f64 },
    DeleteAlert(u64),
    MarkMailRead(u64),
    ClearMailbox,
}

pub struct ToolboxUiState {
    pub active_tab: ToolboxTab,
    pub editing_ticket: Option<u64>,
    pub edit_price: String,
    pub edit_sl: String,
    pub edit_tp: String,
    pub history_show_orders: bool,
    pub selected_mail_id: Option<u64>,
    pub calendar_impact: String,
    pub calendar_currency: String,
    pub alert_symbol: String,
    pub alert_condition: AlertCondition,
    pub alert_value: String,
    pub alert_note: String,
    pub article_filter: String,
    pub codebase_category: String,
    pub codebase_filter: String,
    pub log_filter: String,
    pub col_widths: HashMap<String, Vec<f32>>,
}

impl Default for ToolboxUiState {
    fn default() -> Self {
        Self {
            active_tab: ToolboxTab::Trades,
            editing_ticket: None,
            edit_price: String::new(),
            edit_sl: String::new(),
            edit_tp: String::new(),
            history_show_orders: false,
            selected_mail_id: None,
            calendar_impact: "ALL".into(),
            calendar_currency: "ALL".into(),
            alert_symbol: "EURUSD".into(),
            alert_condition: AlertCondition::BidGte,
            alert_value: String::new(),
            alert_note: String::new(),
            article_filter: String::new(),
            codebase_category: "ALL".into(),
            codebase_filter: String::new(),
            log_filter: String::new(),
            col_widths: HashMap::new(),
        }
    }
}

pub struct ToolboxData<'a> {
    pub account: Option<&'a AccountPayload>,
    pub positions: &'a [PositionItem],
    pub orders: &'a [OrderItem],
    pub exposure: &'a [ExposureItem],
    pub history_deals: &'a [HistoryDealItem],
    pub history_orders: &'a [HistoryOrderItem],
    pub history_days: u32,
    pub history_loading: bool,
    pub news: &'a [NewsItem],
    pub news_error: &'a str,
    pub news_loading: bool,
    pub mailbox: &'a [MailboxMessage],
    pub calendar: &'a [CalendarItem],
    pub calendar_error: &'a str,
    pub calendar_loading: bool,
    pub alerts: &'a [PriceAlert],
    pub symbols: &'a [String],
    pub codebase: &'a [CodebaseItem],
    pub experts_logs: &'a [crate::protocol::TerminalLogLine],
    pub journal_logs: &'a [crate::protocol::TerminalLogLine],
    pub app_logs: &'a [LogEntry],
    pub hide_sensitive_info: bool,
}

fn fmt_unix(ts: i64) -> String {
    DateTime::from_timestamp(ts, 0)
        .map(|dt| dt.format("%m-%d %H:%M:%S").to_string())
        .unwrap_or_else(|| "—".into())
}

const ARTICLES: [(&str, &str, &str, &str); 6] = [
    (
        "Python IPC",
        "MetaTrader 5 Python Integration Reference",
        "Official MetaQuotes Python IPC docs (initialize, copy_rates, order_send, history_deals_get).",
        "https://www.mql5.com/en/docs/python_metatrader5",
    ),
    (
        "Execution",
        "MQL5 Trade Functions & CTrade Standard Library",
        "Order filling modes (FOK, IOC, RETURN), stops validation, and position modification rules.",
        "https://www.mql5.com/en/docs/standardlibrary/tradeclasses/ctrade",
    ),
    (
        "Architecture",
        "Developing Multi-Currency Trading Systems",
        "Symbol synchronization, CopyRates indexing, and spread/margin calculation across assets.",
        "https://www.mql5.com/en/articles",
    ),
    (
        "Risk",
        "Risk Management & Position Sizing Models",
        "Computing pip value, tick_value, contract size, and fixed-fractional lot sizing.",
        "https://www.mql5.com/en/articles/2555",
    ),
    (
        "CodeBase",
        "MQL5 Code Base — Free Indicators & Utilities",
        "Community-contributed indicators, Expert Advisors, and utility scripts for MT5.",
        "https://www.mql5.com/en/code/mt5",
    ),
    (
        "Testing",
        "Strategy Tester & Walk-Forward Optimization",
        "Tick-level modeling modes, forward testing, and custom optimization criteria in MT5.",
        "https://www.mql5.com/en/docs/runtime/testing",
    ),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolboxPanelAction {
    None,
    ToggleMinimize,
    Hide,
}

pub fn render_toolbox(
    ui: &mut egui::Ui,
    state: &mut ToolboxUiState,
    data: ToolboxData<'_>,
    on_tab_change: &mut Option<ToolboxTab>,
    minimized: bool,
) -> (Vec<ToolboxAction>, ToolboxPanelAction) {
    let mut actions = Vec::new();
    let mut panel_action = ToolboxPanelAction::None;
    let unread_mail = data.mailbox.iter().filter(|m| m.unread).count();
    let armed_alerts = data.alerts.iter().filter(|a| a.enabled).count();

    egui::Sides::new().shrink_left().show(
        ui,
        |ui| {
            ui.horizontal_wrapped(|ui| {
                for tab in ToolboxTab::ALL {
                    let mut label = tab.label().to_string();
                    if tab == ToolboxTab::Trades {
                        label = format!("Trades ({})", data.positions.len() + data.orders.len());
                    } else if tab == ToolboxTab::Mailbox && unread_mail > 0 {
                        label = format!("Mailbox ({unread_mail})");
                    } else if tab == ToolboxTab::Alerts && armed_alerts > 0 {
                        label = format!("Alerts ({armed_alerts})");
                    }
                    let selected = !minimized && state.active_tab == tab;
                    if ui.selectable_label(selected, label).clicked() {
                        state.active_tab = tab;
                        *on_tab_change = Some(tab);
                    }
                }
            });
        },
        |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let (min_lbl, min_tip) = if minimized {
                ("↑", "Expand Bottom Panel")
            } else {
                ("↓", "Minimize Bottom Panel")
            };
            if ui.small_button(min_lbl).on_hover_text(min_tip).clicked() {
                panel_action = ToolboxPanelAction::ToggleMinimize;
            }
            if ui
                .small_button("×")
                .on_hover_text("Close Bottom Panel (Ctrl+T)")
                .clicked()
            {
                panel_action = ToolboxPanelAction::Hide;
            }
        },
    );

    if minimized {
        return (actions, panel_action);
    }

    ui.separator();

    match state.active_tab {
        ToolboxTab::Trades => render_trades(ui, state, &data, &mut actions),
        ToolboxTab::Exposure => render_exposure(ui, state, &data),
        ToolboxTab::History => render_history(ui, state, &data, &mut actions),
        ToolboxTab::News => render_news(ui, state, &data, &mut actions),
        ToolboxTab::Mailbox => render_mailbox(ui, state, &data, &mut actions),
        ToolboxTab::Calendar => render_calendar(ui, state, &data, &mut actions),
        ToolboxTab::Alerts => render_alerts(ui, state, &data, &mut actions),
        ToolboxTab::Articles => render_articles(ui, state),
        ToolboxTab::Codebase => render_codebase(ui, state, &data, &mut actions),
        ToolboxTab::Experts => render_logs(ui, state, "MT5 MQL5\\Logs (Experts)", data.experts_logs, &[], &mut actions),
        ToolboxTab::Journal => render_logs(ui, state, "MT5 Journal & Bridge Events", data.journal_logs, data.app_logs, &mut actions),
    }

    (actions, panel_action)
}

struct TableCol<'a> {
    title: &'a str,
    default_w: f32,
    min_w: f32,
}

fn table_palette(ui: &egui::Ui) -> ThemePalette {
    ThemePalette::for_theme(if ui.visuals().dark_mode {
        AppTheme::Dark
    } else {
        AppTheme::Light
    })
}

fn render_bordered_table(
    ui: &mut egui::Ui,
    col_widths_map: &mut HashMap<String, Vec<f32>>,
    table_id: &str,
    cols: &[TableCol<'_>],
    row_count: usize,
    empty_msg: Option<&str>,
    bottom_reserve: f32,
    mut render_cell: impl FnMut(&mut egui::Ui, usize, usize),
) {
    let widths = col_widths_map
        .entry(table_id.to_string())
        .or_insert_with(|| cols.iter().map(|c| c.default_w).collect());
    if widths.len() != cols.len() {
        *widths = cols.iter().map(|c| c.default_w).collect();
    }
    for (i, c) in cols.iter().enumerate() {
        if !widths[i].is_finite() {
            widths[i] = c.default_w;
        }
        widths[i] = widths[i].clamp(c.min_w, 900.0);
    }

    let pal = table_palette(ui);
    let border_col = Color32::from_rgba_unmultiplied(
        pal.muted_fg.r(),
        pal.muted_fg.g(),
        pal.muted_fg.b(),
        if pal.is_dark { 75 } else { 95 },
    );
    let border_stroke = Stroke::new(1.0, border_col);
    let zebra_fill = ui.visuals().faint_bg_color;
    let header_h = 24.0;
    let scroll_bar_reserve = ui.spacing().scroll.bar_width + ui.spacing().scroll.bar_outer_margin + 4.0;
    let body_h = (ui.available_height() - bottom_reserve - header_h - scroll_bar_reserve).max(28.0);

    egui::ScrollArea::horizontal()
        .id_salt((table_id, "hscroll"))
        .auto_shrink([false, true])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let total_w = widths.iter().sum::<f32>().max(60.0);
            let (header_rect, _) =
                ui.allocate_exact_size(egui::Vec2::new(total_w, header_h), egui::Sense::hover());

            ui.painter().rect_filled(header_rect, 0.0, pal.rail_fill);
            ui.painter()
                .line_segment([header_rect.left_top(), header_rect.right_top()], border_stroke);
            ui.painter().line_segment(
                [header_rect.left_bottom(), header_rect.right_bottom()],
                border_stroke,
            );
            ui.painter()
                .line_segment([header_rect.left_top(), header_rect.left_bottom()], border_stroke);

            let hdr_clip = ui.clip_rect();
            let mut x = header_rect.min.x;
            for (col_i, col) in cols.iter().enumerate() {
                let w = widths[col_i];
                let cell_rect = egui::Rect::from_min_max(
                    egui::Pos2::new(x, header_rect.min.y),
                    egui::Pos2::new(x + w, header_rect.max.y),
                );
                let inner_rect = cell_rect.shrink2(egui::Vec2::new(6.0, 2.0));
                let cell_clip = hdr_clip.intersect(inner_rect);
                if cell_clip.width() > 2.0 && cell_clip.height() > 1.0 {
                    ui.scope_builder(
                        egui::UiBuilder::new()
                            .max_rect(inner_rect)
                            .id_salt((table_id, "hdr", col_i)),
                        |ui| {
                            ui.set_clip_rect(cell_clip);
                            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                ui.add(egui::Label::new(RichText::new(col.title).strong()).truncate());
                            });
                        },
                    );
                }
                let right_x = cell_rect.max.x;
                ui.painter().line_segment(
                    [
                        egui::Pos2::new(right_x, header_rect.min.y),
                        egui::Pos2::new(right_x, header_rect.max.y),
                    ],
                    border_stroke,
                );
                let split_rect = egui::Rect::from_min_max(
                    egui::Pos2::new(right_x - 4.0, header_rect.min.y),
                    egui::Pos2::new(right_x + 4.0, header_rect.max.y),
                );
                let split_resp = ui.interact(
                    split_rect,
                    ui.scope_id().with((table_id, "col_res", col_i)),
                    egui::Sense::click_and_drag(),
                );
                if split_resp.hovered() || split_resp.dragged() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                    let hcol = if split_resp.dragged() {
                        pal.splitter_drag
                    } else {
                        pal.splitter_hover
                    };
                    ui.painter().line_segment(
                        [
                            egui::Pos2::new(right_x, header_rect.min.y),
                            egui::Pos2::new(right_x, header_rect.max.y),
                        ],
                        Stroke::new(2.0, hcol),
                    );
                }
                if split_resp.dragged() {
                    widths[col_i] =
                        (widths[col_i] + split_resp.drag_delta().x).clamp(col.min_w, 900.0);
                } else if split_resp.double_clicked() {
                    widths[col_i] = col.default_w;
                }
                x += w;
            }

            egui::ScrollArea::vertical()
                .id_salt((table_id, "vscroll"))
                .max_height(body_h)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                if row_count == 0 {
                    if let Some(msg) = empty_msg {
                        let (empty_rect, _) = ui.allocate_exact_size(
                            egui::Vec2::new(total_w, 25.0),
                            egui::Sense::hover(),
                        );
                        ui.painter().line_segment(
                            [empty_rect.left_bottom(), empty_rect.right_bottom()],
                            border_stroke,
                        );
                        ui.painter().line_segment(
                            [empty_rect.left_top(), empty_rect.left_bottom()],
                            border_stroke,
                        );
                        ui.painter().line_segment(
                            [empty_rect.right_top(), empty_rect.right_bottom()],
                            border_stroke,
                        );
                        let inner = empty_rect.shrink2(egui::Vec2::new(8.0, 2.0));
                        ui.scope_builder(
                            egui::UiBuilder::new()
                                .max_rect(inner)
                                .id_salt((table_id, "empty")),
                            |ui| {
                                ui.with_layout(
                                    egui::Layout::left_to_right(egui::Align::Center),
                                    |ui| {
                                        ui.weak(msg);
                                    },
                                );
                            },
                        );
                    }
                    return;
                }

                let row_h = 25.0;
                let parent_clip = ui.clip_rect();
                for row_i in 0..row_count {
                    let (row_rect, _) = ui.allocate_exact_size(
                        egui::Vec2::new(total_w, row_h),
                        egui::Sense::hover(),
                    );
                    if !row_rect.intersects(parent_clip) {
                        continue;
                    }
                    if row_i % 2 == 1 {
                        ui.painter().rect_filled(row_rect, 0.0, zebra_fill);
                    }
                    ui.painter().line_segment(
                        [row_rect.left_bottom(), row_rect.right_bottom()],
                        border_stroke,
                    );
                    ui.painter().line_segment(
                        [row_rect.left_top(), row_rect.left_bottom()],
                        border_stroke,
                    );

                    let mut rx = row_rect.min.x;
                    for (col_i, &w) in widths.iter().enumerate() {
                        let cell_rect = egui::Rect::from_min_max(
                            egui::Pos2::new(rx, row_rect.min.y),
                            egui::Pos2::new(rx + w, row_rect.max.y),
                        );
                        let inner_rect = cell_rect.shrink2(egui::Vec2::new(6.0, 2.0));
                        let cell_clip = parent_clip.intersect(inner_rect);
                        if cell_clip.width() > 2.0 && cell_clip.height() > 1.0 {
                            ui.scope_builder(
                                egui::UiBuilder::new()
                                    .max_rect(inner_rect)
                                    .id_salt((table_id, "cell", row_i, col_i)),
                                |ui| {
                                    ui.set_clip_rect(cell_clip);
                                    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                                    ui.with_layout(
                                        egui::Layout::left_to_right(egui::Align::Center),
                                        |ui| {
                                            render_cell(ui, row_i, col_i);
                                        },
                                    );
                                },
                            );
                        }
                        ui.painter().line_segment(
                            [
                                egui::Pos2::new(cell_rect.max.x, row_rect.min.y),
                                egui::Pos2::new(cell_rect.max.x, row_rect.max.y),
                            ],
                            border_stroke,
                        );
                        rx += w;
                    }
                }
            });
        });
}

fn render_trades(
    ui: &mut egui::Ui,
    state: &mut ToolboxUiState,
    data: &ToolboxData<'_>,
    actions: &mut Vec<ToolboxAction>,
) {
    let pal = table_palette(ui);
    let green = pal.ok_fg;
    let red = pal.err_fg;
    let pos_len = data.positions.len();
    let total_rows = pos_len + data.orders.len();
    let bottom_reserve = if data.account.is_some() { 26.0 } else { 0.0 };

    const COLS: [TableCol<'static>; 11] = [
        TableCol { title: "Ticket", default_w: 88.0, min_w: 48.0 },
        TableCol { title: "Symbol", default_w: 84.0, min_w: 48.0 },
        TableCol { title: "Type", default_w: 92.0, min_w: 48.0 },
        TableCol { title: "Lots", default_w: 58.0, min_w: 40.0 },
        TableCol { title: "Open/Price", default_w: 88.0, min_w: 52.0 },
        TableCol { title: "Current", default_w: 86.0, min_w: 52.0 },
        TableCol { title: "SL", default_w: 136.0, min_w: 58.0 },
        TableCol { title: "TP", default_w: 136.0, min_w: 58.0 },
        TableCol { title: "Swap", default_w: 64.0, min_w: 42.0 },
        TableCol { title: "Profit", default_w: 80.0, min_w: 48.0 },
        TableCol { title: "Actions", default_w: 124.0, min_w: 76.0 },
    ];

    let editing_ticket = &mut state.editing_ticket;
    let edit_price = &mut state.edit_price;
    let edit_sl = &mut state.edit_sl;
    let edit_tp = &mut state.edit_tp;

    render_bordered_table(
        ui,
        &mut state.col_widths,
        "trades_grid",
        &COLS,
        total_rows,
        Some("No open positions or pending orders"),
        bottom_reserve,
        |ui, row_i, col_i| {
            if row_i < pos_len {
                let pos = &data.positions[row_i];
                let d = infer_digits(&pos.symbol, None);
                let is_editing = *editing_ticket == Some(pos.ticket);
                match col_i {
                    0 => {
                        ui.monospace(format!("#{}", pos.ticket));
                    }
                    1 => {
                        if ui.link(&pos.symbol).clicked() {
                            actions.push(ToolboxAction::SelectSymbol(pos.symbol.clone()));
                        }
                    }
                    2 => {
                        ui.colored_label(if pos.side == "BUY" { green } else { red }, &pos.side);
                    }
                    3 => {
                        ui.monospace(if data.hide_sensitive_info {
                            "••••".into()
                        } else {
                            format!("{:.2}", pos.volume)
                        });
                    }
                    4 => {
                        ui.monospace(format!("{:.d$}", pos.open_price));
                    }
                    5 => {
                        ui.monospace(format!("{:.d$}", pos.current_price));
                    }
                    6 => {
                        if is_editing {
                            ui.add(egui::TextEdit::singleline(edit_sl).desired_width(ui.available_width().max(24.0)));
                        } else {
                            let pnl = estimate_price_pnl(
                                pos.open_price,
                                pos.sl,
                                pos.side.eq_ignore_ascii_case("BUY"),
                                pos.volume,
                                pos.tick_value,
                                pos.tick_size,
                                Some(pos.current_price),
                                Some(pos.profit),
                            );
                            render_stop_level_cell(
                                ui,
                                pos.sl,
                                d,
                                pnl,
                                data.hide_sensitive_info,
                                green,
                                red,
                            );
                        }
                    }
                    7 => {
                        if is_editing {
                            ui.add(egui::TextEdit::singleline(edit_tp).desired_width(ui.available_width().max(24.0)));
                        } else {
                            let pnl = estimate_price_pnl(
                                pos.open_price,
                                pos.tp,
                                pos.side.eq_ignore_ascii_case("BUY"),
                                pos.volume,
                                pos.tick_value,
                                pos.tick_size,
                                Some(pos.current_price),
                                Some(pos.profit),
                            );
                            render_stop_level_cell(
                                ui,
                                pos.tp,
                                d,
                                pnl,
                                data.hide_sensitive_info,
                                green,
                                red,
                            );
                        }
                    }
                    8 => {
                        ui.monospace(if data.hide_sensitive_info {
                            "••••".into()
                        } else {
                            format!("{:.2}", pos.swap)
                        });
                    }
                    9 => {
                        if data.hide_sensitive_info {
                            ui.monospace("••••");
                        } else {
                            ui.colored_label(
                                if pos.profit >= 0.0 { green } else { red },
                                format!("{:+.2}", pos.profit),
                            );
                        }
                    }
                    10 => {
                        if is_editing {
                            if ui.small_button("Save").clicked() {
                                actions.push(ToolboxAction::ModifyPosition {
                                    ticket: pos.ticket,
                                    sl: edit_sl.parse().unwrap_or(0.0),
                                    tp: edit_tp.parse().unwrap_or(0.0),
                                });
                                *editing_ticket = None;
                            }
                            if ui.small_button("Cancel").clicked() {
                                *editing_ticket = None;
                            }
                        } else {
                            if ui.small_button("Edit").clicked() {
                                *editing_ticket = Some(pos.ticket);
                                *edit_sl = if pos.sl > 0.0 { format!("{:.d$}", pos.sl) } else { "0".into() };
                                *edit_tp = if pos.tp > 0.0 { format!("{:.d$}", pos.tp) } else { "0".into() };
                            }
                            if ui.small_button("Close").clicked() {
                                actions.push(ToolboxAction::ClosePosition(pos.ticket));
                            }
                        }
                    }
                    _ => {}
                }
            } else {
                let ord = &data.orders[row_i - pos_len];
                let d = infer_digits(&ord.symbol, None);
                let is_editing = *editing_ticket == Some(ord.ticket);
                match col_i {
                    0 => {
                        ui.monospace(format!("#{}", ord.ticket));
                    }
                    1 => {
                        if ui.link(&ord.symbol).clicked() {
                            actions.push(ToolboxAction::SelectSymbol(ord.symbol.clone()));
                        }
                    }
                    2 => {
                        ui.label(ord.order_type.replace("ORDER_TYPE_", ""));
                    }
                    3 => {
                        ui.monospace(if data.hide_sensitive_info {
                            "••••".into()
                        } else {
                            format!("{:.2}", ord.volume)
                        });
                    }
                    4 => {
                        if is_editing {
                            ui.add(egui::TextEdit::singleline(edit_price).desired_width(ui.available_width().max(24.0)));
                        } else {
                            ui.monospace(format!("{:.d$}", ord.price));
                        }
                    }
                    5 => {
                        ui.label("Pending");
                    }
                    6 => {
                        if is_editing {
                            ui.add(egui::TextEdit::singleline(edit_sl).desired_width(ui.available_width().max(24.0)));
                        } else {
                            let pnl = estimate_price_pnl(
                                ord.price,
                                ord.sl,
                                ord.order_type.to_uppercase().contains("BUY"),
                                ord.volume,
                                ord.tick_value,
                                ord.tick_size,
                                None,
                                None,
                            );
                            render_stop_level_cell(
                                ui,
                                ord.sl,
                                d,
                                pnl,
                                data.hide_sensitive_info,
                                green,
                                red,
                            );
                        }
                    }
                    7 => {
                        if is_editing {
                            ui.add(egui::TextEdit::singleline(edit_tp).desired_width(ui.available_width().max(24.0)));
                        } else {
                            let pnl = estimate_price_pnl(
                                ord.price,
                                ord.tp,
                                ord.order_type.to_uppercase().contains("BUY"),
                                ord.volume,
                                ord.tick_value,
                                ord.tick_size,
                                None,
                                None,
                            );
                            render_stop_level_cell(
                                ui,
                                ord.tp,
                                d,
                                pnl,
                                data.hide_sensitive_info,
                                green,
                                red,
                            );
                        }
                    }
                    8 | 9 => {
                        ui.label("—");
                    }
                    10 => {
                        if is_editing {
                            if ui.small_button("Save").clicked() {
                                actions.push(ToolboxAction::ModifyOrder {
                                    ticket: ord.ticket,
                                    price: edit_price.parse().unwrap_or(ord.price),
                                    sl: edit_sl.parse().unwrap_or(0.0),
                                    tp: edit_tp.parse().unwrap_or(0.0),
                                });
                                *editing_ticket = None;
                            }
                            if ui.small_button("Cancel").clicked() {
                                *editing_ticket = None;
                            }
                        } else {
                            if ui.small_button("Edit").clicked() {
                                *editing_ticket = Some(ord.ticket);
                                *edit_price = format!("{:.d$}", ord.price);
                                *edit_sl = if ord.sl > 0.0 { format!("{:.d$}", ord.sl) } else { "0".into() };
                                *edit_tp = if ord.tp > 0.0 { format!("{:.d$}", ord.tp) } else { "0".into() };
                            }
                            if ui.small_button("Delete").clicked() {
                                actions.push(ToolboxAction::CancelOrder(ord.ticket));
                            }
                        }
                    }
                    _ => {}
                }
            }
        },
    );

    if let Some(acct) = data.account {
        ui.separator();
        ui.horizontal(|ui| {
            ui.monospace(format_trades_account_summary(acct, data.hide_sensitive_info));
        });
    }
}

fn render_exposure(ui: &mut egui::Ui, state: &mut ToolboxUiState, data: &ToolboxData<'_>) {
    let curr = data.account.map(|a| a.currency.as_str()).unwrap_or("USD");
    let rate_hdr = format!("Rate ({curr})");
    let val_hdr = format!("Value ({curr})");
    let cols = [
        TableCol { title: "Asset", default_w: 95.0, min_w: 50.0 },
        TableCol { title: "Net Volume", default_w: 120.0, min_w: 60.0 },
        TableCol { title: &rate_hdr, default_w: 115.0, min_w: 60.0 },
        TableCol { title: &val_hdr, default_w: 120.0, min_w: 60.0 },
        TableCol { title: "Share (%)", default_w: 165.0, min_w: 70.0 },
    ];
    let pal = table_palette(ui);

    render_bordered_table(
        ui,
        &mut state.col_widths,
        "exposure_grid",
        &cols,
        data.exposure.len(),
        Some("No exposure data yet."),
        0.0,
        |ui, row_i, col_i| {
            let item = &data.exposure[row_i];
            let c = if item.account_value >= 0.0 {
                pal.ok_fg
            } else {
                pal.err_fg
            };
            match col_i {
                0 => {
                    ui.strong(&item.asset);
                }
                1 => {
                    if data.hide_sensitive_info {
                        ui.monospace("••••");
                    } else {
                        ui.colored_label(c, format!("{:.2}", item.volume));
                    }
                }
                2 => {
                    ui.monospace(format!("{:.5}", item.rate));
                }
                3 => {
                    if data.hide_sensitive_info {
                        ui.monospace("••••");
                    } else {
                        ui.colored_label(c, format!("{:.2}", item.account_value));
                    }
                }
                4 => {
                    let (frac, text) = if data.hide_sensitive_info {
                        (0.0, "••••".into())
                    } else {
                        (
                            (item.pct as f32 / 100.0).clamp(0.0, 1.0),
                            format!("{:.1}%", item.pct),
                        )
                    };
                    ui.add(
                        egui::ProgressBar::new(frac)
                            .text(text)
                            .desired_width(ui.available_width().max(24.0)),
                    );
                }
                _ => {}
            }
        },
    );
}

fn render_history(
    ui: &mut egui::Ui,
    state: &mut ToolboxUiState,
    data: &ToolboxData<'_>,
    actions: &mut Vec<ToolboxAction>,
) {
    let (profit, comm, swap) = data.history_deals.iter().fold((0.0, 0.0, 0.0), |acc, d| {
        (acc.0 + d.profit, acc.1 + d.commission, acc.2 + d.swap)
    });

    ui.horizontal_wrapped(|ui| {
        if ui.selectable_label(!state.history_show_orders, format!("Deals ({})", data.history_deals.len())).clicked() {
            state.history_show_orders = false;
        }
        if ui.selectable_label(state.history_show_orders, format!("Orders ({})", data.history_orders.len())).clicked() {
            state.history_show_orders = true;
        }
        ui.separator();
        for (lbl, d) in [("Today", 0), ("7D", 7), ("30D", 30), ("90D", 90)] {
            if ui.selectable_label(data.history_days == d, lbl).clicked() {
                actions.push(ToolboxAction::ChangeHistoryDays(d));
            }
        }
        if ui.button(if data.history_loading { "Loading..." } else { "Refresh" }).clicked() {
            actions.push(ToolboxAction::ChangeHistoryDays(data.history_days));
        }
        ui.separator();
        ui.monospace(format_history_totals(
            profit,
            comm,
            swap,
            data.hide_sensitive_info,
        ));
    });
    ui.separator();

    let pal = table_palette(ui);
    if !state.history_show_orders {
        const DEAL_COLS: [TableCol<'static>; 11] = [
            TableCol { title: "Time", default_w: 118.0, min_w: 60.0 },
            TableCol { title: "Ticket", default_w: 84.0, min_w: 48.0 },
            TableCol { title: "Symbol", default_w: 82.0, min_w: 48.0 },
            TableCol { title: "Type", default_w: 64.0, min_w: 42.0 },
            TableCol { title: "Entry", default_w: 64.0, min_w: 42.0 },
            TableCol { title: "Lots", default_w: 58.0, min_w: 40.0 },
            TableCol { title: "Price", default_w: 84.0, min_w: 52.0 },
            TableCol { title: "Comm", default_w: 68.0, min_w: 44.0 },
            TableCol { title: "Swap", default_w: 64.0, min_w: 42.0 },
            TableCol { title: "Profit", default_w: 78.0, min_w: 48.0 },
            TableCol { title: "Comment", default_w: 170.0, min_w: 60.0 },
        ];
        render_bordered_table(
            ui,
            &mut state.col_widths,
            "hist_deals",
            &DEAL_COLS,
            data.history_deals.len(),
            Some("No closed deals in this period."),
            0.0,
            |ui, row_i, col_i| {
                let d = &data.history_deals[row_i];
                match col_i {
                    0 => {
                        ui.monospace(fmt_unix(d.time));
                    }
                    1 => {
                        ui.monospace(format!("#{}", d.ticket));
                    }
                    2 => {
                        if !d.symbol.is_empty() && ui.link(&d.symbol).clicked() {
                            actions.push(ToolboxAction::SelectSymbol(d.symbol.clone()));
                        } else if d.symbol.is_empty() {
                            ui.label("—");
                        }
                    }
                    3 => {
                        ui.label(&d.deal_type);
                    }
                    4 => {
                        ui.label(&d.entry);
                    }
                    5 => {
                        ui.monospace(if data.hide_sensitive_info {
                            "••••".into()
                        } else {
                            format!("{:.2}", d.volume)
                        });
                    }
                    6 => {
                        ui.monospace(format!("{}", d.price));
                    }
                    7 => {
                        ui.monospace(if data.hide_sensitive_info {
                            "••••".into()
                        } else {
                            format!("{:.2}", d.commission)
                        });
                    }
                    8 => {
                        ui.monospace(if data.hide_sensitive_info {
                            "••••".into()
                        } else {
                            format!("{:.2}", d.swap)
                        });
                    }
                    9 => {
                        if data.hide_sensitive_info {
                            ui.monospace("••••");
                        } else {
                            let c = if d.profit >= 0.0 { pal.ok_fg } else { pal.err_fg };
                            ui.colored_label(c, format!("{:+.2}", d.profit));
                        }
                    }
                    10 => {
                        ui.label(&d.comment);
                    }
                    _ => {}
                }
            },
        );
    } else {
        const ORDER_COLS: [TableCol<'static>; 10] = [
            TableCol { title: "Setup", default_w: 118.0, min_w: 60.0 },
            TableCol { title: "Ticket", default_w: 84.0, min_w: 48.0 },
            TableCol { title: "Symbol", default_w: 82.0, min_w: 48.0 },
            TableCol { title: "Type", default_w: 94.0, min_w: 48.0 },
            TableCol { title: "Lots", default_w: 58.0, min_w: 40.0 },
            TableCol { title: "Price", default_w: 84.0, min_w: 52.0 },
            TableCol { title: "SL", default_w: 80.0, min_w: 50.0 },
            TableCol { title: "TP", default_w: 80.0, min_w: 50.0 },
            TableCol { title: "State", default_w: 82.0, min_w: 48.0 },
            TableCol { title: "Comment", default_w: 170.0, min_w: 60.0 },
        ];
        render_bordered_table(
            ui,
            &mut state.col_widths,
            "hist_orders",
            &ORDER_COLS,
            data.history_orders.len(),
            Some("No historical orders in this period."),
            0.0,
            |ui, row_i, col_i| {
                let o = &data.history_orders[row_i];
                match col_i {
                    0 => {
                        ui.monospace(fmt_unix(o.time_setup));
                    }
                    1 => {
                        ui.monospace(format!("#{}", o.ticket));
                    }
                    2 => {
                        if ui.link(&o.symbol).clicked() {
                            actions.push(ToolboxAction::SelectSymbol(o.symbol.clone()));
                        }
                    }
                    3 => {
                        ui.label(&o.order_type);
                    }
                    4 => {
                        ui.monospace(if data.hide_sensitive_info {
                            "••••".into()
                        } else {
                            format!("{:.2}", o.volume)
                        });
                    }
                    5 => {
                        ui.monospace(format!("{}", o.price));
                    }
                    6 => {
                        ui.monospace(if o.sl > 0.0 { format!("{}", o.sl) } else { "—".into() });
                    }
                    7 => {
                        ui.monospace(if o.tp > 0.0 { format!("{}", o.tp) } else { "—".into() });
                    }
                    8 => {
                        ui.label(&o.state);
                    }
                    9 => {
                        ui.label(&o.comment);
                    }
                    _ => {}
                }
            },
        );
    }
}

fn render_news(
    ui: &mut egui::Ui,
    state: &mut ToolboxUiState,
    data: &ToolboxData<'_>,
    actions: &mut Vec<ToolboxAction>,
) {
    ui.horizontal(|ui| {
        ui.label("Market News Feed (Investing.com Forex RSS)");
        if ui.button(if data.news_loading { "Fetching..." } else { "Refresh News" }).clicked() {
            actions.push(ToolboxAction::RefreshNews);
        }
    });
    ui.separator();
    if !data.news_error.is_empty() {
        let pal = table_palette(ui);
        ui.colored_label(pal.err_fg, format!("News error: {}", data.news_error));
        return;
    }
    const COLS: [TableCol<'static>; 3] = [
        TableCol { title: "Published", default_w: 170.0, min_w: 80.0 },
        TableCol { title: "Headline", default_w: 480.0, min_w: 120.0 },
        TableCol { title: "Source", default_w: 140.0, min_w: 60.0 },
    ];
    render_bordered_table(
        ui,
        &mut state.col_widths,
        "news_grid",
        &COLS,
        data.news.len(),
        Some("No news loaded yet."),
        0.0,
        |ui, row_i, col_i| {
            let item = &data.news[row_i];
            match col_i {
                0 => {
                    ui.monospace(&item.pub_date);
                }
                1 => {
                    ui.hyperlink_to(&item.title, &item.link);
                }
                2 => {
                    ui.label(&item.source);
                }
                _ => {}
            }
        },
    );
}

fn render_mailbox(
    ui: &mut egui::Ui,
    state: &mut ToolboxUiState,
    data: &ToolboxData<'_>,
    actions: &mut Vec<ToolboxAction>,
) {
    ui.horizontal(|ui| {
        ui.label("Account, Execution & Alert Notifications");
        if ui.button("Clear Mailbox").clicked() {
            actions.push(ToolboxAction::ClearMailbox);
        }
    });
    ui.separator();
    ui.columns(2, |cols| {
        egui::ScrollArea::vertical().id_salt("mail_list").show(&mut cols[0], |ui| {
            for m in data.mailbox {
                let prefix = if m.unread { "● " } else { "" };
                let selected = state.selected_mail_id == Some(m.id);
                if ui
                    .selectable_label(selected, format!("{}{} — {} ({})", prefix, m.subject, m.from, m.time))
                    .clicked()
                {
                    state.selected_mail_id = Some(m.id);
                    actions.push(ToolboxAction::MarkMailRead(m.id));
                }
            }
        });
        egui::ScrollArea::vertical().id_salt("mail_body").show(&mut cols[1], |ui| {
            let msg = state
                .selected_mail_id
                .and_then(|id| data.mailbox.iter().find(|m| m.id == id))
                .or_else(|| data.mailbox.first());
            if let Some(m) = msg {
                ui.strong(&m.subject);
                ui.label(RichText::new(format!("From: {} • {}", m.from, m.time)).small().weak());
                ui.separator();
                ui.label(&m.body);
            } else {
                ui.label("Inbox is empty.");
            }
        });
    });
}

fn render_calendar(
    ui: &mut egui::Ui,
    state: &mut ToolboxUiState,
    data: &ToolboxData<'_>,
    actions: &mut Vec<ToolboxAction>,
) {
    ui.horizontal_wrapped(|ui| {
        for imp in ["ALL", "HIGH", "MEDIUM", "LOW"] {
            if ui.selectable_label(state.calendar_impact == imp, imp).clicked() {
                state.calendar_impact = imp.into();
            }
        }
        ui.separator();
        ui.label("Currency:");
        ui.add(egui::TextEdit::singleline(&mut state.calendar_currency).desired_width(60.0));
        if ui.button(if data.calendar_loading { "Loading..." } else { "Refresh Calendar" }).clicked() {
            actions.push(ToolboxAction::RefreshCalendar);
        }
    });
    ui.separator();
    let pal = ThemePalette::for_theme(if ui.visuals().dark_mode {
        AppTheme::Dark
    } else {
        AppTheme::Light
    });
    if !data.calendar_error.is_empty() {
        ui.colored_label(pal.err_fg, format!("Calendar error: {}", data.calendar_error));
        return;
    }
    let cur_filter = state.calendar_currency.trim().to_uppercase();
    let filtered: Vec<&CalendarItem> = data
        .calendar
        .iter()
        .filter(|ev| {
            (state.calendar_impact == "ALL" || ev.impact.to_uppercase() == state.calendar_impact)
                && (cur_filter == "ALL"
                    || cur_filter.is_empty()
                    || ev.country.to_uppercase() == cur_filter)
        })
        .collect();
    const COLS: [TableCol<'static>; 6] = [
        TableCol { title: "Date", default_w: 145.0, min_w: 70.0 },
        TableCol { title: "Currency", default_w: 76.0, min_w: 44.0 },
        TableCol { title: "Impact", default_w: 76.0, min_w: 44.0 },
        TableCol { title: "Event", default_w: 320.0, min_w: 100.0 },
        TableCol { title: "Forecast", default_w: 88.0, min_w: 50.0 },
        TableCol { title: "Previous", default_w: 88.0, min_w: 50.0 },
    ];
    render_bordered_table(
        ui,
        &mut state.col_widths,
        "cal_grid",
        &COLS,
        filtered.len(),
        Some("No calendar events match this filter."),
        0.0,
        |ui, row_i, col_i| {
            let ev = filtered[row_i];
            match col_i {
                0 => {
                    ui.monospace(&ev.date);
                }
                1 => {
                    ui.strong(&ev.country);
                }
                2 => {
                    let imp_col = match ev.impact.to_lowercase().as_str() {
                        "high" => pal.err_fg,
                        "medium" => pal.warn_fg,
                        _ => pal.muted_fg,
                    };
                    ui.colored_label(imp_col, &ev.impact);
                }
                3 => {
                    ui.label(&ev.title);
                }
                4 => {
                    ui.monospace(if ev.forecast.is_empty() { "—" } else { &ev.forecast });
                }
                5 => {
                    ui.monospace(if ev.previous.is_empty() { "—" } else { &ev.previous });
                }
                _ => {}
            }
        },
    );
}

fn render_alerts(
    ui: &mut egui::Ui,
    state: &mut ToolboxUiState,
    data: &ToolboxData<'_>,
    actions: &mut Vec<ToolboxAction>,
) {
    ui.horizontal_wrapped(|ui| {
        egui::ComboBox::from_id_salt("alert_sym")
            .selected_text(&state.alert_symbol)
            .width(90.0)
            .show_ui(ui, |ui| {
                for s in data.symbols {
                    ui.selectable_value(&mut state.alert_symbol, s.clone(), s);
                }
            });
        egui::ComboBox::from_id_salt("alert_cond")
            .selected_text(state.alert_condition.label())
            .width(90.0)
            .show_ui(ui, |ui| {
                for c in AlertCondition::ALL {
                    ui.selectable_value(&mut state.alert_condition, c, c.label());
                }
            });
        ui.add(egui::TextEdit::singleline(&mut state.alert_value).hint_text("Price / Value").desired_width(90.0));
        ui.add(egui::TextEdit::singleline(&mut state.alert_note).hint_text("Note (optional)").desired_width(150.0));
        if ui.button("+ Create Alert").clicked() {
            if let Ok(val) = state.alert_value.trim().parse::<f64>() {
                if val > 0.0 {
                    actions.push(ToolboxAction::AddAlert {
                        symbol: state.alert_symbol.clone(),
                        condition: state.alert_condition,
                        value: val,
                        note: state.alert_note.trim().to_string(),
                    });
                    state.alert_value.clear();
                    state.alert_note.clear();
                }
            }
        }
    });
    ui.separator();

    const COLS: [TableCol<'static>; 8] = [
        TableCol { title: "State", default_w: 74.0, min_w: 50.0 },
        TableCol { title: "Symbol", default_w: 84.0, min_w: 48.0 },
        TableCol { title: "Condition", default_w: 86.0, min_w: 50.0 },
        TableCol { title: "Target", default_w: 84.0, min_w: 50.0 },
        TableCol { title: "Hits", default_w: 52.0, min_w: 36.0 },
        TableCol { title: "Last Triggered", default_w: 110.0, min_w: 60.0 },
        TableCol { title: "Note", default_w: 195.0, min_w: 60.0 },
        TableCol { title: "Action", default_w: 74.0, min_w: 50.0 },
    ];
    render_bordered_table(
        ui,
        &mut state.col_widths,
        "alerts_grid",
        &COLS,
        data.alerts.len(),
        Some("No price alerts created."),
        0.0,
        |ui, row_i, col_i| {
            let a = &data.alerts[row_i];
            match col_i {
                0 => {
                    if ui.small_button(if a.enabled { "Armed" } else { "Paused" }).clicked() {
                        actions.push(ToolboxAction::ToggleAlert(a.id));
                    }
                }
                1 => {
                    ui.strong(&a.symbol);
                }
                2 => {
                    ui.monospace(a.condition.label());
                }
                3 => {
                    ui.monospace(format!("{}", a.value));
                }
                4 => {
                    ui.monospace(format!("{}", a.hits));
                }
                5 => {
                    ui.monospace(if a.last_triggered.is_empty() { "—" } else { &a.last_triggered });
                }
                6 => {
                    ui.label(if a.note.is_empty() { "—" } else { &a.note });
                }
                7 => {
                    if ui.small_button("Delete").clicked() {
                        actions.push(ToolboxAction::DeleteAlert(a.id));
                    }
                }
                _ => {}
            }
        },
    );
}

fn render_articles(ui: &mut egui::Ui, state: &mut ToolboxUiState) {
    ui.horizontal(|ui| {
        ui.label("Filter:");
        ui.add(egui::TextEdit::singleline(&mut state.article_filter).desired_width(220.0));
        ui.hyperlink_to("Browse All MQL5 Articles ↗", "https://www.mql5.com/en/articles");
    });
    ui.separator();
    let q = state.article_filter.trim().to_lowercase();
    let filtered: Vec<(&str, &str, &str, &str)> = ARTICLES
        .iter()
        .copied()
        .filter(|(cat, title, summary, _)| {
            q.is_empty()
                || cat.to_lowercase().contains(&q)
                || title.to_lowercase().contains(&q)
                || summary.to_lowercase().contains(&q)
        })
        .collect();
    const COLS: [TableCol<'static>; 3] = [
        TableCol { title: "Category", default_w: 110.0, min_w: 60.0 },
        TableCol { title: "Title", default_w: 290.0, min_w: 100.0 },
        TableCol { title: "Summary", default_w: 480.0, min_w: 120.0 },
    ];
    render_bordered_table(
        ui,
        &mut state.col_widths,
        "articles_grid",
        &COLS,
        filtered.len(),
        Some("No articles match filter."),
        0.0,
        |ui, row_i, col_i| {
            let (cat, title, summary, url) = filtered[row_i];
            match col_i {
                0 => {
                    ui.label(cat);
                }
                1 => {
                    ui.hyperlink_to(title, url);
                }
                2 => {
                    ui.label(summary);
                }
                _ => {}
            }
        },
    );
}

fn render_codebase(
    ui: &mut egui::Ui,
    state: &mut ToolboxUiState,
    data: &ToolboxData<'_>,
    actions: &mut Vec<ToolboxAction>,
) {
    ui.horizontal_wrapped(|ui| {
        for cat in ["ALL", "Experts", "Indicators", "Scripts"] {
            if ui.selectable_label(state.codebase_category == cat, cat).clicked() {
                state.codebase_category = cat.into();
            }
        }
        ui.add(egui::TextEdit::singleline(&mut state.codebase_filter).hint_text("Search local MQL5...").desired_width(150.0));
        if ui.button("Rescan MQL5 Folder").clicked() {
            actions.push(ToolboxAction::RefreshCodebase);
        }
        ui.hyperlink_to("MQL5 CodeBase ↗", "https://www.mql5.com/en/code/mt5");
    });
    ui.separator();

    let q = state.codebase_filter.trim().to_lowercase();
    let filtered: Vec<&CodebaseItem> = data
        .codebase
        .iter()
        .filter(|item| {
            (state.codebase_category == "ALL" || item.category == state.codebase_category)
                && (q.is_empty() || item.name.to_lowercase().contains(&q))
        })
        .collect();
    const COLS: [TableCol<'static>; 6] = [
        TableCol { title: "Category", default_w: 92.0, min_w: 55.0 },
        TableCol { title: "Name", default_w: 190.0, min_w: 80.0 },
        TableCol { title: "Type", default_w: 66.0, min_w: 44.0 },
        TableCol { title: "Relative Path", default_w: 280.0, min_w: 100.0 },
        TableCol { title: "Size", default_w: 82.0, min_w: 50.0 },
        TableCol { title: "Modified", default_w: 126.0, min_w: 65.0 },
    ];
    render_bordered_table(
        ui,
        &mut state.col_widths,
        "codebase_grid",
        &COLS,
        filtered.len(),
        Some("No local MQL5 files found."),
        0.0,
        |ui, row_i, col_i| {
            let item = filtered[row_i];
            match col_i {
                0 => {
                    ui.label(&item.category);
                }
                1 => {
                    ui.strong(&item.name);
                }
                2 => {
                    ui.monospace(&item.kind);
                }
                3 => {
                    ui.monospace(&item.rel_path);
                }
                4 => {
                    ui.monospace(format!("{:.1} KB", item.size_bytes as f64 / 1024.0));
                }
                5 => {
                    ui.monospace(fmt_unix(item.modified));
                }
                _ => {}
            }
        },
    );
}

fn render_logs(
    ui: &mut egui::Ui,
    state: &mut ToolboxUiState,
    title: &str,
    mt5_lines: &[crate::protocol::TerminalLogLine],
    app_lines: &[LogEntry],
    actions: &mut Vec<ToolboxAction>,
) {
    ui.horizontal(|ui| {
        ui.label(title);
        ui.add(egui::TextEdit::singleline(&mut state.log_filter).hint_text("Filter logs...").desired_width(180.0));
        if ui.button("Refresh Logs").clicked() {
            actions.push(ToolboxAction::RefreshLogs);
        }
    });
    ui.separator();

    let pal = table_palette(ui);
    let default_col = ui.visuals().text_color();
    let q = state.log_filter.trim().to_lowercase();
    let filtered_app: Vec<&LogEntry> = app_lines
        .iter()
        .filter(|e| {
            q.is_empty()
                || e.message.to_lowercase().contains(&q)
                || e.source.to_lowercase().contains(&q)
        })
        .collect();
    let filtered_mt5: Vec<&crate::protocol::TerminalLogLine> = mt5_lines
        .iter()
        .filter(|l| {
            q.is_empty()
                || l.message.to_lowercase().contains(&q)
                || l.source.to_lowercase().contains(&q)
        })
        .collect();
    let app_n = filtered_app.len();
    let total = app_n + filtered_mt5.len();
    const COLS: [TableCol<'static>; 3] = [
        TableCol { title: "Time", default_w: 112.0, min_w: 60.0 },
        TableCol { title: "Source", default_w: 135.0, min_w: 60.0 },
        TableCol { title: "Message", default_w: 580.0, min_w: 120.0 },
    ];
    render_bordered_table(
        ui,
        &mut state.col_widths,
        "logs_grid",
        &COLS,
        total,
        Some("No log entries."),
        0.0,
        |ui, row_i, col_i| {
            if row_i < app_n {
                let e = filtered_app[row_i];
                match col_i {
                    0 => {
                        ui.monospace(&e.time);
                    }
                    1 => {
                        ui.monospace(&e.source);
                    }
                    2 => {
                        let col = if e.is_error {
                            pal.err_fg
                        } else if e.is_ok {
                            pal.ok_fg
                        } else {
                            default_col
                        };
                        ui.colored_label(col, &e.message);
                    }
                    _ => {}
                }
            } else {
                let l = filtered_mt5[row_i - app_n];
                match col_i {
                    0 => {
                        ui.monospace(if l.time.is_empty() { "—" } else { &l.time });
                    }
                    1 => {
                        ui.monospace(&l.source);
                    }
                    2 => {
                        ui.label(&l.message);
                    }
                    _ => {}
                }
            }
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toolbox_tabs_stay_visible_inside_bottom_panel() {
        let ctx = egui::Context::default();
        let mut state = ToolboxUiState::default();
        state.col_widths.insert(
            "trades_grid".into(),
            vec![350.0, 150.0, 92.0, 58.0, 88.0, 86.0, 86.0, 86.0, 64.0, 80.0, 124.0],
        );
        let acct = AccountPayload {
            balance: 10000.0,
            equity: 10000.0,
            margin: 0.0,
            free_margin: 10000.0,
            profit: 0.0,
            currency: "USD".into(),
        };

        for tab in [ToolboxTab::Trades, ToolboxTab::History, ToolboxTab::Journal] {
            state.active_tab = tab;
            let mut panel_rect = egui::Rect::NOTHING;
            let mut start_avail = egui::Rect::NOTHING;
            let mut end_min = egui::Rect::NOTHING;
            let mut remaining = egui::Rect::NOTHING;

            for _frame in 0..3 {
                let mut full_out = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::Vec2::new(1400.0, 900.0),
                        )),
                        ..Default::default()
                    },
                    |ui| {
                        egui::Panel::bottom("statusbar").show(ui, |ui| {
                            ui.small("Status");
                        });
                        let resp = egui::Panel::bottom("toolbox")
                            .resizable(false)
                            .exact_size(193.0)
                            .show_separator_line(true)
                            .show(ui, |ui| {
                                let data = ToolboxData {
                                    account: Some(&acct),
                                    positions: &[],
                                    orders: &[],
                                    exposure: &[],
                                    history_deals: &[],
                                    history_orders: &[],
                                    history_days: 30,
                                    history_loading: false,
                                    news: &[],
                                    news_error: "",
                                    news_loading: false,
                                    mailbox: &[],
                                    calendar: &[],
                                    calendar_error: "",
                                    calendar_loading: false,
                                    alerts: &[],
                                    symbols: &[],
                                    codebase: &[],
                                    experts_logs: &[],
                                    journal_logs: &[],
                                    app_logs: &[],
                                    hide_sensitive_info: false,
                                };
                                let mut changed = None;
                                start_avail = ui.available_rect_before_wrap();
                                render_toolbox(ui, &mut state, data, &mut changed, false);
                                end_min = ui.min_rect();
                            });
                        panel_rect = resp.response.rect;
                        remaining = ui.available_rect_before_wrap();
                    },
                );
                full_out.textures_delta.clear();
            }

            assert!(
                end_min.max.y <= start_avail.max.y + 1.0,
                "tab {tab:?} overflowed bottom panel: start={start_avail:?} end={end_min:?}"
            );
            assert!(
                panel_rect.min.y >= remaining.max.y - 1.0,
                "tab {tab:?} overlapped CentralPanel: remaining={remaining:?} panel_rect={panel_rect:?}"
            );
            assert!(
                panel_rect.max.y <= 900.0,
                "tab {tab:?} pushed below screen_rect: panel_rect={panel_rect:?}"
            );
        }
    }

    #[test]
    fn scrolled_table_cells_clip_inside_scroll_viewport() {
        let ctx = egui::Context::default();
        let mut widths = HashMap::new();
        let cols = [
            TableCol { title: "Ticket", default_w: 90.0, min_w: 40.0 },
            TableCol { title: "Symbol", default_w: 90.0, min_w: 40.0 },
        ];
        let mut header_end_y = 0.0f32;
        let mut clipped_min_y = f32::MAX;

        for frame in 0..3 {
            let mut full_out = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::Vec2::new(800.0, 400.0),
                    )),
                    ..Default::default()
                },
                |ui| {
                    ui.label("Top Tabs Placeholder");
                    header_end_y = ui.cursor().min.y;
                    if frame == 1 {
                        ui.scroll_with_delta(egui::Vec2::new(0.0, -200.0));
                    }
                    render_bordered_table(
                        ui,
                        &mut widths,
                        "clip_test_grid",
                        &cols,
                        40,
                        None,
                        0.0,
                        |ui, row_i, col_i| {
                            if frame == 2 {
                                clipped_min_y = clipped_min_y.min(ui.clip_rect().min.y);
                            }
                            ui.label(format!("R{row_i}C{col_i}"));
                        },
                    );
                },
            );
            full_out.textures_delta.clear();
        }
        // Cells must stay clipped at or below the table header (never overlapping "Top Tabs Placeholder").
        assert!(
            clipped_min_y >= header_end_y + 20.0,
            "expected cell clip min_y >= header bottom {}, got {}",
            header_end_y + 24.0,
            clipped_min_y
        );
    }

    #[test]
    fn privacy_mode_masks_toolbox_account_and_history_summaries() {
        let acct = AccountPayload {
            balance: 25432.10,
            equity: 25678.90,
            margin: 1200.0,
            free_margin: 24478.90,
            profit: 246.80,
            currency: "USD".into(),
        };
        let visible = format_trades_account_summary(&acct, false);
        assert!(visible.contains("25432.10"));
        assert!(visible.contains("+246.80"));
        let hidden = format_trades_account_summary(&acct, true);
        assert!(!hidden.contains("25432"));
        assert!(!hidden.contains("25678"));
        assert!(!hidden.contains("246.80"));
        assert!(hidden.contains("Balance: ••••"));
        assert!(hidden.contains("Profit: ••••"));

        let hist_visible = format_history_totals(150.0, -12.5, -3.5, false);
        assert!(hist_visible.contains("+150.00"));
        let hist_hidden = format_history_totals(150.0, -12.5, -3.5, true);
        assert!(!hist_hidden.contains("150"));
        assert!(!hist_hidden.contains("12.5"));
        assert!(hist_hidden.contains("Net: ••••"));
    }
}

fn render_stop_level_cell(
    ui: &mut egui::Ui,
    price: f64,
    digits: usize,
    pnl: Option<f64>,
    hide_sensitive: bool,
    green: Color32,
    red: Color32,
) {
    if price <= 0.0 {
        ui.monospace("—");
        return;
    }
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        ui.monospace(format!("{:.digits$}", price));
        let badge = format_pnl_badge(pnl, hide_sensitive);
        if !badge.is_empty() {
            let col = if hide_sensitive {
                ui.visuals().weak_text_color()
            } else if pnl.unwrap_or(0.0) >= 0.0 {
                green
            } else {
                red
            };
            ui.colored_label(col, RichText::new(badge).monospace());
        }
    });
}

fn format_trades_account_summary(acct: &AccountPayload, hide_sensitive: bool) -> String {
    if hide_sensitive {
        return "Balance: ••••   Equity: ••••   Margin: ••••   Free Margin: ••••   Margin Level: ••••   Profit: ••••".into();
    }
    let ml = if acct.margin > 0.0 {
        format!("{:.2}%", (acct.equity / acct.margin) * 100.0)
    } else {
        "—".into()
    };
    format!(
        "Balance: {:.2} {}   Equity: {:.2}   Margin: {:.2}   Free Margin: {:.2}   Margin Level: {}   Profit: {:+.2}",
        acct.balance, acct.currency, acct.equity, acct.margin, acct.free_margin, ml, acct.profit
    )
}

fn format_history_totals(profit: f64, comm: f64, swap: f64, hide_sensitive: bool) -> String {
    if hide_sensitive {
        "Profit: ••••  Comm: ••••  Swap: ••••  Net: ••••".into()
    } else {
        format!(
            "Profit: {:+.2}  Comm: {:.2}  Swap: {:.2}  Net: {:+.2}",
            profit,
            comm,
            swap,
            profit + comm + swap
        )
    }
}
