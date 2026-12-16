use std::collections::{HashMap, HashSet};

use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Shape, Stroke, Vec2,
};
use serde::{Deserialize, Serialize};

use crate::protocol::{BarItem, Timeframe};
use crate::theme::{contrast_text, AppTheme, ThemePalette};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DrawingTool {
    #[default]
    Cursor,
    TrendLine,
    Ray,
    HorizontalLine,
    VerticalLine,
    Channel,
    FibRetracement,
    Rectangle,
    Brush,
    Measure,
    /// Long/Short Setup tool: click to place an entry/SL/TP risk-sized trade plan.
    LongSetup,
    ShortSetup,
}

impl DrawingTool {
    pub const ALL: [DrawingTool; 12] = [
        DrawingTool::Cursor,
        DrawingTool::TrendLine,
        DrawingTool::Ray,
        DrawingTool::HorizontalLine,
        DrawingTool::VerticalLine,
        DrawingTool::Channel,
        DrawingTool::FibRetracement,
        DrawingTool::Rectangle,
        DrawingTool::Brush,
        DrawingTool::Measure,
        DrawingTool::LongSetup,
        DrawingTool::ShortSetup,
    ];

    pub fn color(self) -> Color32 {
        match self {
            DrawingTool::Cursor => Color32::from_rgb(56, 189, 248),
            DrawingTool::TrendLine | DrawingTool::Ray => Color32::from_rgb(56, 189, 248),
            DrawingTool::HorizontalLine => Color32::from_rgb(245, 158, 11),
            DrawingTool::VerticalLine => Color32::from_rgb(168, 85, 247),
            DrawingTool::Channel => Color32::from_rgb(34, 197, 94),
            DrawingTool::FibRetracement => Color32::from_rgb(250, 204, 21),
            DrawingTool::Rectangle => Color32::from_rgb(59, 130, 246),
            DrawingTool::Brush => Color32::from_rgb(244, 114, 182),
            DrawingTool::Measure => Color32::from_rgb(56, 189, 248),
            DrawingTool::LongSetup => Color32::from_rgb(34, 197, 94),
            DrawingTool::ShortSetup => Color32::from_rgb(239, 68, 68),
        }
    }
}

/// Order execution mode for a `DrawingGeometry::TradeSetup`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum SetupOrderType {
    #[default]
    Auto,
    Market,
    Limit,
    Stop,
}

/// Risk sizing mode for a `DrawingGeometry::TradeSetup`: either a percent of account
/// equity, or a fixed dollar amount.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum RiskMode {
    Percent(f64),
    Dollar(f64),
}

impl RiskMode {
    pub fn value(self) -> f64 {
        match self {
            RiskMode::Percent(v) | RiskMode::Dollar(v) => v,
        }
    }

    pub fn is_percent(self) -> bool {
        matches!(self, RiskMode::Percent(_))
    }

    pub fn with_value(self, v: f64) -> Self {
        match self {
            RiskMode::Percent(_) => RiskMode::Percent(v),
            RiskMode::Dollar(_) => RiskMode::Dollar(v),
        }
    }

    /// Resolves to a dollar risk amount given the account's equity.
    pub fn resolve_dollar(self, equity: f64) -> f64 {
        match self {
            RiskMode::Percent(pct) => equity * (pct / 100.0),
            RiskMode::Dollar(amt) => amt,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ChartPoint {
    pub time: i64,
    pub price: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum DrawingGeometry {
    TrendLine { p1: ChartPoint, p2: ChartPoint },
    Ray { p1: ChartPoint, p2: ChartPoint },
    HorizontalLine { price: f64 },
    VerticalLine { time: i64 },
    Channel { p1: ChartPoint, p2: ChartPoint, price_offset: f64 },
    FibRetracement { p1: ChartPoint, p2: ChartPoint },
    Rectangle { p1: ChartPoint, p2: ChartPoint },
    Brush { points: Vec<ChartPoint> },
    /// A Long/Short Setup placed by `DrawingTool::LongSetup`/`ShortSetup`: entry/SL/TP
    /// price handles (dragged via `DrawingHandle::Point1/2/3`) plus the risk-sizing
    /// config needed to compute lot size and build the resulting order(s).
    TradeSetup {
        is_long: bool,
        entry_time: i64,
        #[serde(default)]
        end_time: i64,
        entry_price: f64,
        sl_price: f64,
        /// Primary take-profit (handle `Point3`).
        tp_price: f64,
        /// Additional TP levels beyond the primary one, each `(price, close_pct)`
        /// where `close_pct` is this level's share of total size (0-100). Each level
        /// becomes its own separate position with its own fixed TP when placed.
        extra_tps: Vec<(f64, f64)>,
        risk_mode: RiskMode,
        /// Number of laddered pending entries (1 = a single entry at `entry_price`).
        /// When > 1, entries are evenly spaced in price between `ladder_from_price`
        /// and `entry_price`.
        split_entries: u32,
        /// The market price captured when the setup was created/last reset -- the
        /// start of the split-entry ladder. Unused when `split_entries == 1`.
        ladder_from_price: f64,
        /// Order type override (`Auto`, `Market`, `Limit`, or `Stop`).
        #[serde(default)]
        order_type: SetupOrderType,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChartDrawing {
    pub id: u64,
    pub color: Color32,
    pub geometry: DrawingGeometry,
    pub group: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PendingDrawing {
    TwoPoint {
        tool: DrawingTool,
        p1: ChartPoint,
        p2: ChartPoint,
        drag_gesture: bool,
    },
    Channel {
        p1: ChartPoint,
        p2: ChartPoint,
        p3_offset: f64,
        stage: u8, // 1 = placing p2, 2 = placing offset
        drag_gesture: bool,
    },
    Brush {
        points: Vec<ChartPoint>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrawingHandle {
    Body,
    Point1,
    Point2,
    Point3,
    Point4,
    ExtraTp(usize),
}

#[derive(Debug, Clone)]
pub struct DrawingDragState {
    pub id: u64,
    pub handle: DrawingHandle,
    pub start_pointer: ChartPoint,
    pub original: DrawingGeometry,
}

#[derive(Debug, Clone)]
pub struct MeasureOverlay {
    pub p1: ChartPoint,
    pub p2: ChartPoint,
    pub active: bool,
}

pub struct DrawingManager {
    pub active_tool: DrawingTool,
    pub lock_tool: bool,
    pub magnet_mode: bool,
    pub show_drawings: bool,
    pub drawings_by_symbol: HashMap<String, Vec<ChartDrawing>>,
    pub groups_by_symbol: HashMap<String, Vec<String>>,
    pub hidden_groups: HashMap<String, HashSet<String>>,
    pub collapsed_groups: HashMap<String, HashSet<String>>,
    pub selected_id: Option<u64>,
    pub pending: Option<PendingDrawing>,
    pub active_drag: Option<DrawingDragState>,
    pub measure: Option<MeasureOverlay>,
    next_id: u64,
}

impl Default for DrawingManager {
    fn default() -> Self {
        Self {
            active_tool: DrawingTool::Cursor,
            lock_tool: false,
            magnet_mode: false,
            show_drawings: true,
            drawings_by_symbol: HashMap::new(),
            groups_by_symbol: HashMap::new(),
            hidden_groups: HashMap::new(),
            collapsed_groups: HashMap::new(),
            selected_id: None,
            pending: None,
            active_drag: None,
            measure: None,
            next_id: 1,
        }
    }
}

impl DrawingManager {
    pub fn alloc_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    /// Bumps this manager's id counter so it never reissues an id already used by a
    /// drawing it didn't itself allocate (e.g. one mirrored in from another pane
    /// showing the same symbol).
    pub fn observe_external_id(&mut self, id: u64) {
        if id >= self.next_id {
            self.next_id = id + 1;
        }
    }

    pub fn select_tool(&mut self, tool: DrawingTool) {
        self.active_tool = tool;
        self.pending = None;
        self.active_drag = None;
        if tool != DrawingTool::Measure {
            self.measure = None;
        }
    }

    pub fn add_drawing(&mut self, symbol: &str, drawing: ChartDrawing) {
        self.selected_id = Some(drawing.id);
        self.drawings_by_symbol
            .entry(symbol.to_string())
            .or_default()
            .push(drawing);
        if !self.lock_tool {
            self.active_tool = DrawingTool::Cursor;
        }
    }

    pub fn drawings_for(&self, symbol: &str) -> &[ChartDrawing] {
        self.drawings_by_symbol
            .get(symbol)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    pub fn count_for(&self, symbol: &str) -> usize {
        self.drawings_for(symbol).len()
    }

    pub fn delete_selected_or_clear(&mut self, symbol: &str) {
        if let Some(sel_id) = self.selected_id.take() {
            if let Some(list) = self.drawings_by_symbol.get_mut(symbol) {
                list.retain(|d| d.id != sel_id);
            }
        } else {
            self.clear_symbol(symbol);
        }
        self.active_drag = None;
    }

    pub fn clear_symbol(&mut self, symbol: &str) {
        self.drawings_by_symbol.remove(symbol);
        self.groups_by_symbol.remove(symbol);
        self.hidden_groups.remove(symbol);
        self.collapsed_groups.remove(symbol);
        self.selected_id = None;
        self.pending = None;
        self.active_drag = None;
        self.measure = None;
    }

    pub fn is_group_hidden(&self, symbol: &str, group: &str) -> bool {
        self.hidden_groups
            .get(symbol)
            .is_some_and(|set| set.contains(group))
    }

    pub fn is_group_collapsed(&self, symbol: &str, group: &str) -> bool {
        self.collapsed_groups
            .get(symbol)
            .is_some_and(|set| set.contains(group))
    }

    pub fn is_drawing_visible(&self, symbol: &str, d: &ChartDrawing) -> bool {
        match d.group.as_deref() {
            Some(g) => !self.is_group_hidden(symbol, g),
            None => true,
        }
    }

    pub fn visible_drawings_for(&self, symbol: &str) -> Vec<ChartDrawing> {
        self.drawings_for(symbol)
            .iter()
            .filter(|d| self.is_drawing_visible(symbol, d))
            .cloned()
            .collect()
    }

    pub fn groups_for(&self, symbol: &str) -> Vec<String> {
        let mut out = self.groups_by_symbol.get(symbol).cloned().unwrap_or_default();
        for d in self.drawings_for(symbol) {
            if let Some(g) = &d.group {
                if !out.iter().any(|existing| existing == g) {
                    out.push(g.clone());
                }
            }
        }
        out
    }

    pub fn create_group(&mut self, symbol: &str) -> String {
        let existing = self.groups_for(symbol);
        let mut n = 1usize;
        let name = loop {
            let candidate = format!("Group {n}");
            if !existing.iter().any(|g| g == &candidate) {
                break candidate;
            }
            n += 1;
        };
        self.groups_by_symbol
            .entry(symbol.to_string())
            .or_default()
            .push(name.clone());
        name
    }

    pub fn rename_group(&mut self, symbol: &str, old_name: &str, new_name: &str) {
        let trimmed = new_name.trim();
        if trimmed.is_empty() || trimmed == old_name {
            return;
        }
        let target = trimmed.to_string();
        if let Some(list) = self.groups_by_symbol.get_mut(symbol) {
            let already = list.iter().any(|g| g == &target);
            if already {
                list.retain(|g| g != old_name);
            } else if let Some(slot) = list.iter_mut().find(|g| g.as_str() == old_name) {
                *slot = target.clone();
            } else {
                list.push(target.clone());
            }
        }
        if let Some(drawings) = self.drawings_by_symbol.get_mut(symbol) {
            for d in drawings {
                if d.group.as_deref() == Some(old_name) {
                    d.group = Some(target.clone());
                }
            }
        }
        if let Some(set) = self.hidden_groups.get_mut(symbol) {
            if set.remove(old_name) {
                set.insert(target.clone());
            }
        }
        if let Some(set) = self.collapsed_groups.get_mut(symbol) {
            if set.remove(old_name) {
                set.insert(target);
            }
        }
    }

    pub fn delete_group(&mut self, symbol: &str, name: &str) {
        if let Some(list) = self.groups_by_symbol.get_mut(symbol) {
            list.retain(|g| g != name);
        }
        if let Some(set) = self.hidden_groups.get_mut(symbol) {
            set.remove(name);
        }
        if let Some(set) = self.collapsed_groups.get_mut(symbol) {
            set.remove(name);
        }
        if let Some(drawings) = self.drawings_by_symbol.get_mut(symbol) {
            for d in drawings {
                if d.group.as_deref() == Some(name) {
                    d.group = None;
                }
            }
        }
    }

    pub fn set_drawing_group(&mut self, symbol: &str, id: u64, group: Option<String>) {
        if let Some(ref g) = group {
            let groups = self.groups_by_symbol.entry(symbol.to_string()).or_default();
            if !groups.iter().any(|existing| existing == g) {
                groups.push(g.clone());
            }
            if let Some(set) = self.collapsed_groups.get_mut(symbol) {
                set.remove(g);
            }
        }
        if let Some(drawings) = self.drawings_by_symbol.get_mut(symbol) {
            if let Some(d) = drawings.iter_mut().find(|d| d.id == id) {
                d.group = group;
            }
        }
    }

    pub fn reorder_drawing(
        &mut self,
        symbol: &str,
        id: u64,
        target_id: u64,
        insert_after: bool,
        target_group: Option<String>,
    ) {
        if id == target_id {
            return;
        }
        if let Some(ref g) = target_group {
            let groups = self.groups_by_symbol.entry(symbol.to_string()).or_default();
            if !groups.iter().any(|existing| existing == g) {
                groups.push(g.clone());
            }
            if let Some(set) = self.collapsed_groups.get_mut(symbol) {
                set.remove(g);
            }
        }
        let Some(drawings) = self.drawings_by_symbol.get_mut(symbol) else {
            return;
        };
        let Some(src_idx) = drawings.iter().position(|d| d.id == id) else {
            return;
        };
        let mut item = drawings.remove(src_idx);
        item.group = target_group;
        let dst_idx = drawings
            .iter()
            .position(|d| d.id == target_id)
            .map(|idx| if insert_after { idx + 1 } else { idx })
            .unwrap_or(drawings.len());
        drawings.insert(dst_idx.min(drawings.len()), item);
    }

    pub fn toggle_group_hidden(&mut self, symbol: &str, name: &str) {
        let set = self.hidden_groups.entry(symbol.to_string()).or_default();
        if !set.remove(name) {
            set.insert(name.to_string());
        }
    }

    pub fn toggle_group_collapsed(&mut self, symbol: &str, name: &str) {
        let set = self.collapsed_groups.entry(symbol.to_string()).or_default();
        if !set.remove(name) {
            set.insert(name.to_string());
        }
    }
}

pub enum LeftToolbarAction {
    DeleteSelectedOrClear,
    SetMagnifierTimeframe(Option<crate::protocol::Timeframe>),
}

/// Draws a single 28x28 icon-only drawing-tool button. Used only inside the
/// hover-expanded floating left toolbar (`render_left_drawing_toolbar_expanded`);
/// the tool's name is shown as a hover tooltip (with a longer-than-default
/// delay, set by the caller) rather than an inline label, to keep the rail
/// narrow.
fn draw_tool_button(
    ui: &mut egui::Ui,
    active: bool,
    pal: &ThemePalette,
    paint_icon: impl FnOnce(&egui::Painter, Rect, Color32),
) -> egui::Response {
    let size = Vec2::splat(28.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let hovered = resp.hovered();
    let bg = if active {
        pal.rail_btn_active_bg
    } else if hovered {
        pal.rail_btn_hover_bg
    } else {
        Color32::TRANSPARENT
    };
    let fg = if active {
        pal.rail_btn_active_fg
    } else if !ui.is_enabled() {
        pal.rail_btn_disabled_fg
    } else if hovered {
        pal.rail_btn_hover_fg
    } else {
        pal.rail_btn_idle_fg
    };
    ui.painter().rect_filled(rect, CornerRadius::same(5), bg);
    if active {
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(5),
            Stroke::new(1.0, pal.rail_btn_active_border),
            egui::StrokeKind::Inside,
        );
    }
    paint_icon(ui.painter(), rect.shrink(6.0), fg);
    resp
}

/// Icon-only variant of the drawing toolbar, used only inside the
/// hover-expanded floating overlay (`src/app/chart_grid.rs`) -- same tools
/// and click behavior as the old always-docked rail, just floating instead.
pub fn render_left_drawing_toolbar_expanded(
    ui: &mut egui::Ui,
    mgr: &mut DrawingManager,
    active_symbol: &str,
    active_tf: crate::protocol::Timeframe,
    theme: AppTheme,
    magnifier_enabled: &mut bool,
    magnifier_custom_tf: Option<crate::protocol::Timeframe>,
    magnifier_diameter: &mut f32,
    lang: crate::i18n::Language,
) -> Option<LeftToolbarAction> {
    let pal = ThemePalette::for_theme(theme);
    let mut action = None;

    ui.vertical_centered(|ui| {
    ui.add_space(4.0);

    for tool in DrawingTool::ALL {
        let selected = mgr.active_tool == tool;
        let resp = draw_tool_button(ui, selected, &pal, |painter, rect, stroke_col| {
            paint_tool_icon(painter, rect, tool, stroke_col)
        })
        .on_hover_text(crate::i18n::drawing_tool_label(lang, tool));
        if resp.clicked() {
            mgr.select_tool(tool);
        }
        ui.add_space(2.0);
    }

    ui.separator();
    ui.add_space(2.0);

    let lock_resp = draw_tool_button(ui, mgr.lock_tool, &pal, |painter, rect, stroke_col| {
        paint_lock_icon(painter, rect, mgr.lock_tool, stroke_col)
    })
    .on_hover_text(crate::i18n::drawing_lock_tool_hover(lang));
    if lock_resp.clicked() {
        mgr.lock_tool = !mgr.lock_tool;
    }
    ui.add_space(2.0);

    let magnet_resp = draw_tool_button(ui, mgr.magnet_mode, &pal, |painter, rect, stroke_col| {
        paint_magnet_icon(painter, rect, stroke_col)
    })
    .on_hover_text(crate::i18n::drawing_magnet_hover(lang, mgr.magnet_mode));
    if magnet_resp.clicked() {
        mgr.magnet_mode = !mgr.magnet_mode;
    }
    ui.add_space(2.0);

    let vis_resp = draw_tool_button(ui, !mgr.show_drawings, &pal, |painter, rect, stroke_col| {
        paint_eye_icon(painter, rect, mgr.show_drawings, stroke_col)
    })
    .on_hover_text(crate::i18n::drawing_toggle_all_hover(lang, mgr.show_drawings));
    if vis_resp.clicked() {
        mgr.show_drawings = !mgr.show_drawings;
    }
    ui.add_space(2.0);

    let mag_tip = format!(
        "{}\n{}",
        crate::i18n::drawing_magnifier_hover(lang, *magnifier_enabled),
        match lang {
            crate::i18n::Language::English => "Right-click: timeframe & size  |  Ctrl+Scroll: resize",
            crate::i18n::Language::Turkish => "Sağ tık: zaman dilimi & boyut  |  Ctrl+Tekerlek: boyutlandır",
        }
    );
    let mag_resp = draw_tool_button(ui, *magnifier_enabled, &pal, |painter, rect, stroke_col| {
        paint_magnifier_icon(painter, rect, stroke_col)
    })
    .on_hover_text(mag_tip);
    if mag_resp.clicked() {
        *magnifier_enabled = !*magnifier_enabled;
    }
    mag_resp.context_menu(|ui| {
        let auto_lbl = match lang {
            crate::i18n::Language::English => "Auto (1 step lower)",
            crate::i18n::Language::Turkish => "Otomatik (1 alt periyot)",
        };
        if ui.selectable_label(magnifier_custom_tf.is_none(), auto_lbl).clicked() {
            *magnifier_enabled = true;
            action = Some(LeftToolbarAction::SetMagnifierTimeframe(None));
            ui.close();
        }
        let lower_tfs: Vec<_> = crate::protocol::Timeframe::ALL
            .iter()
            .copied()
            .filter(|tf| tf.seconds() < active_tf.seconds())
            .collect();
        if !lower_tfs.is_empty() {
            ui.separator();
            for tf in lower_tfs {
                if ui
                    .selectable_label(magnifier_custom_tf == Some(tf), tf.as_str())
                    .clicked()
                {
                    *magnifier_enabled = true;
                    action = Some(LeftToolbarAction::SetMagnifierTimeframe(Some(tf)));
                    ui.close();
                }
            }
        }
        ui.separator();
        let size_lbl = match lang {
            crate::i18n::Language::English => "Diameter",
            crate::i18n::Language::Turkish => "Çap",
        };
        ui.horizontal(|ui| {
            ui.label(size_lbl);
            ui.add(
                egui::Slider::new(magnifier_diameter, 140.0..=520.0)
                    .step_by(10.0)
                    .suffix(" px"),
            );
        });
    });
    ui.add_space(2.0);

    let count = mgr.count_for(active_symbol);
    let del_tip = if mgr.selected_id.is_some() {
        crate::i18n::drawing_remove_selected_hover(lang).to_string()
    } else {
        crate::i18n::drawing_remove_all_hover(lang, count)
    };
    let del_resp = ui
        .add_enabled_ui(count > 0 || mgr.measure.is_some(), |ui| {
            draw_tool_button(ui, false, &pal, |painter, rect, stroke_col| {
                paint_trash_icon(painter, rect, stroke_col);
            })
        })
        .inner
        .on_hover_text(del_tip);
    if del_resp.clicked() {
        action = Some(LeftToolbarAction::DeleteSelectedOrClear);
    }
    });

    action
}

fn paint_tool_icon(painter: &egui::Painter, r: Rect, tool: DrawingTool, col: Color32) {
    let s = Stroke::new(1.4, col);
    let c = r.center();
    match tool {
        DrawingTool::Cursor => {
            painter.line_segment([Pos2::new(c.x, r.min.y), Pos2::new(c.x, r.max.y)], s);
            painter.line_segment([Pos2::new(r.min.x, c.y), Pos2::new(r.max.x, c.y)], s);
            painter.circle_stroke(c, 2.0, s);
        }
        DrawingTool::TrendLine => {
            let p1 = Pos2::new(r.min.x + 1.0, r.max.y - 1.0);
            let p2 = Pos2::new(r.max.x - 1.0, r.min.y + 1.0);
            painter.line_segment([p1, p2], s);
            painter.circle_filled(p1, 2.0, col);
            painter.circle_filled(p2, 2.0, col);
        }
        DrawingTool::Ray => {
            let p1 = Pos2::new(r.min.x + 1.0, r.max.y - 1.0);
            let p2 = Pos2::new(r.max.x - 1.0, r.min.y + 1.0);
            painter.line_segment([p1, p2], s);
            painter.circle_filled(p1, 2.2, col);
            painter.line_segment([p2, Pos2::new(p2.x - 4.5, p2.y + 0.5)], s);
            painter.line_segment([p2, Pos2::new(p2.x - 0.5, p2.y + 4.5)], s);
        }
        DrawingTool::HorizontalLine => {
            painter.line_segment([Pos2::new(r.min.x, c.y), Pos2::new(r.max.x, c.y)], s);
            painter.circle_filled(c, 2.1, col);
        }
        DrawingTool::VerticalLine => {
            painter.line_segment([Pos2::new(c.x, r.min.y), Pos2::new(c.x, r.max.y)], s);
            painter.circle_filled(c, 2.1, col);
        }
        DrawingTool::Channel => {
            painter.line_segment(
                [Pos2::new(r.min.x, r.max.y - 4.0), Pos2::new(r.max.x - 3.0, r.min.y)],
                s,
            );
            painter.line_segment(
                [Pos2::new(r.min.x + 3.0, r.max.y), Pos2::new(r.max.x, r.min.y + 4.0)],
                s,
            );
        }
        DrawingTool::FibRetracement => {
            for frac in [0.15, 0.4, 0.65, 0.9] {
                let y = r.min.y + r.height() * frac;
                painter.line_segment([Pos2::new(r.min.x, y), Pos2::new(r.max.x, y)], s);
            }
        }
        DrawingTool::Rectangle => {
            painter.rect_stroke(r.shrink(1.0), CornerRadius::same(1), s, egui::StrokeKind::Inside);
        }
        DrawingTool::Brush => {
            let pts = vec![
                Pos2::new(r.min.x, r.max.y - 2.0),
                Pos2::new(r.min.x + r.width() * 0.35, r.min.y + 2.0),
                Pos2::new(r.min.x + r.width() * 0.65, r.max.y - 2.0),
                Pos2::new(r.max.x, r.min.y + 2.0),
            ];
            painter.line(pts, s);
        }
        DrawingTool::Measure => {
            painter.rect_stroke(
                Rect::from_center_size(c, Vec2::new(r.width(), r.height() * 0.55)),
                CornerRadius::same(1),
                s,
                egui::StrokeKind::Inside,
            );
            for frac in [0.25, 0.5, 0.75] {
                let x = r.min.x + r.width() * frac;
                painter.line_segment([Pos2::new(x, c.y - 4.0), Pos2::new(x, c.y)], s);
            }
        }
        DrawingTool::LongSetup => {
            painter.line_segment([Pos2::new(c.x, r.max.y - 1.0), Pos2::new(c.x, r.min.y + 1.0)], s);
            painter.line_segment([Pos2::new(c.x, r.min.y + 1.0), Pos2::new(c.x - 3.5, r.min.y + 4.5)], s);
            painter.line_segment([Pos2::new(c.x, r.min.y + 1.0), Pos2::new(c.x + 3.5, r.min.y + 4.5)], s);
        }
        DrawingTool::ShortSetup => {
            painter.line_segment([Pos2::new(c.x, r.min.y + 1.0), Pos2::new(c.x, r.max.y - 1.0)], s);
            painter.line_segment([Pos2::new(c.x, r.max.y - 1.0), Pos2::new(c.x - 3.5, r.max.y - 4.5)], s);
            painter.line_segment([Pos2::new(c.x, r.max.y - 1.0), Pos2::new(c.x + 3.5, r.max.y - 4.5)], s);
        }
    }
}

fn paint_lock_icon(painter: &egui::Painter, r: Rect, locked: bool, col: Color32) {
    let s = Stroke::new(1.3, col);
    let body = Rect::from_min_max(
        Pos2::new(r.min.x + 2.0, r.center().y - 1.0),
        Pos2::new(r.max.x - 2.0, r.max.y - 1.0),
    );
    painter.rect_stroke(body, CornerRadius::same(2), s, egui::StrokeKind::Inside);
    let arch_x0 = r.center().x - 3.0;
    let arch_x1 = r.center().x + 3.0;
    let arch_y = body.min.y;
    let top_y = r.min.y + 1.0;
    painter.line_segment([Pos2::new(arch_x0, arch_y), Pos2::new(arch_x0, top_y)], s);
    painter.line_segment([Pos2::new(arch_x0, top_y), Pos2::new(arch_x1, top_y)], s);
    if locked {
        painter.line_segment([Pos2::new(arch_x1, top_y), Pos2::new(arch_x1, arch_y)], s);
    }
}

fn paint_eye_icon(painter: &egui::Painter, r: Rect, visible: bool, col: Color32) {
    let s = Stroke::new(1.3, col);
    let c = r.center();
    let pts_top = vec![
        Pos2::new(r.min.x, c.y),
        Pos2::new(c.x, r.min.y + 2.5),
        Pos2::new(r.max.x, c.y),
    ];
    let pts_bot = vec![
        Pos2::new(r.min.x, c.y),
        Pos2::new(c.x, r.max.y - 2.5),
        Pos2::new(r.max.x, c.y),
    ];
    painter.line(pts_top, s);
    painter.line(pts_bot, s);
    painter.circle_filled(c, 2.2, col);
    if !visible {
        painter.line_segment(
            [Pos2::new(r.min.x + 1.0, r.max.y - 1.0), Pos2::new(r.max.x - 1.0, r.min.y + 1.0)],
            Stroke::new(1.5, Color32::from_rgb(239, 68, 68)),
        );
    }
}

fn paint_magnifier_icon(painter: &egui::Painter, r: Rect, col: Color32) {
    let s = Stroke::new(1.3, col);
    let lens_r = r.width() * 0.28;
    let lens_c = Pos2::new(r.center().x - r.width() * 0.08, r.center().y - r.height() * 0.08);
    painter.circle_stroke(lens_c, lens_r, s);
    let handle_dir = Vec2::new(1.0, 1.0).normalized();
    let handle_start = lens_c + handle_dir * (lens_r + 1.0);
    let handle_end = Pos2::new(r.max.x - 1.5, r.max.y - 1.5);
    painter.line_segment([handle_start, handle_end], Stroke::new(1.6, col));
}

fn paint_magnet_icon(painter: &egui::Painter, r: Rect, col: Color32) {
    let s = Stroke::new(1.5, col);
    let cx = r.center().x;
    let half_w = (r.width() * 0.34).max(3.5);
    let top_y = r.min.y + 1.5;
    let mid_y = r.center().y + 1.0;
    let bot_y = r.max.y - 1.5;
    // Left & right vertical legs
    painter.line_segment([Pos2::new(cx - half_w, top_y), Pos2::new(cx - half_w, mid_y)], s);
    painter.line_segment([Pos2::new(cx + half_w, top_y), Pos2::new(cx + half_w, mid_y)], s);
    // U-shaped bottom arc
    let arc_pts: Vec<Pos2> = (0..=8)
        .map(|i| {
            let a = std::f32::consts::PI * (i as f32 / 8.0);
            Pos2::new(
                cx - half_w * a.cos(),
                mid_y + (bot_y - mid_y) * a.sin(),
            )
        })
        .collect();
    painter.line(arc_pts, s);
    // Pole tips
    let tip = Stroke::new(1.8, col);
    painter.line_segment(
        [Pos2::new(cx - half_w - 1.0, top_y + 2.0), Pos2::new(cx - half_w + 1.0, top_y + 2.0)],
        tip,
    );
    painter.line_segment(
        [Pos2::new(cx + half_w - 1.0, top_y + 2.0), Pos2::new(cx + half_w + 1.0, top_y + 2.0)],
        tip,
    );
}

fn paint_trash_icon(painter: &egui::Painter, r: Rect, col: Color32) {
    let s = Stroke::new(1.3, col);
    painter.line_segment(
        [Pos2::new(r.min.x + 1.0, r.min.y + 3.0), Pos2::new(r.max.x - 1.0, r.min.y + 3.0)],
        s,
    );
    painter.line_segment(
        [Pos2::new(r.center().x - 2.5, r.min.y + 1.0), Pos2::new(r.center().x + 2.5, r.min.y + 1.0)],
        s,
    );
    painter.rect_stroke(
        Rect::from_min_max(
            Pos2::new(r.min.x + 3.0, r.min.y + 3.5),
            Pos2::new(r.max.x - 3.0, r.max.y - 1.0),
        ),
        CornerRadius::same(1),
        s,
        egui::StrokeKind::Inside,
    );
}

#[derive(Clone, Copy)]
pub struct ChartTransform<'a> {
    pub plot_rect: Rect,
    pub bars: &'a [BarItem],
    pub timeframe: Timeframe,
    pub right_idx_f: f32,
    pub bar_spacing: f32,
    pub min_p: f64,
    pub max_p: f64,
}

impl<'a> ChartTransform<'a> {
    pub fn price_to_y(&self, price: f64) -> f32 {
        let span = (self.max_p - self.min_p).max(1e-9);
        let ratio = ((price - self.min_p) / span) as f32;
        self.plot_rect.max.y - ratio * self.plot_rect.height()
    }

    pub fn y_to_price(&self, y: f32) -> f64 {
        let span = (self.max_p - self.min_p).max(1e-9);
        let ratio = ((self.plot_rect.max.y - y) / self.plot_rect.height().max(1.0)) as f64;
        self.min_p + ratio * span
    }

    pub fn time_to_x(&self, time: i64) -> f32 {
        if self.bars.is_empty() {
            return self.plot_rect.center().x;
        }
        let n = self.bars.len();
        let tf_sec = self.timeframe.seconds().max(1) as f64;
        let idx_f = if time <= self.bars[0].time {
            ((time - self.bars[0].time) as f64 / tf_sec) as f32
        } else if time >= self.bars[n - 1].time {
            (n - 1) as f32 + ((time - self.bars[n - 1].time) as f64 / tf_sec) as f32
        } else {
            let hi = self.bars.partition_point(|b| b.time < time).clamp(1, n - 1);
            let lo = hi - 1;
            let dt = (self.bars[hi].time - self.bars[lo].time).max(1) as f64;
            lo as f32 + ((time - self.bars[lo].time) as f64 / dt) as f32
        };
        self.plot_rect.max.x
            - (self.right_idx_f - idx_f) * self.bar_spacing
            - self.bar_spacing * 0.5
    }

    /// Maps an exact execution timestamp to the horizontal center of the candle
    /// containing it on the current timeframe.
    pub fn candle_center_x(&self, time: i64) -> f32 {
        if self.bars.is_empty() {
            return self.plot_rect.center().x;
        }
        let n = self.bars.len();
        let tf_sec = self.timeframe.seconds().max(1);
        let idx_f = if time < self.bars[0].time {
            (time - self.bars[0].time).div_euclid(tf_sec) as f32
        } else if time >= self.bars[n - 1].time {
            (n - 1) as f32 + (time - self.bars[n - 1].time).div_euclid(tf_sec) as f32
        } else {
            let hi = self.bars.partition_point(|b| b.time <= time).clamp(1, n - 1);
            (hi - 1) as f32
        };
        self.plot_rect.max.x
            - (self.right_idx_f - idx_f) * self.bar_spacing
            - self.bar_spacing * 0.5
    }

    pub fn x_to_time(&self, x: f32) -> i64 {
        if self.bars.is_empty() {
            return 0;
        }
        let n = self.bars.len();
        let tf_sec = self.timeframe.seconds().max(1) as f64;
        let spacing = if self.bar_spacing.is_finite() {
            self.bar_spacing.max(0.1)
        } else {
            9.0
        };
        let idx_f = self.right_idx_f + 0.5 - (self.plot_rect.max.x - x) / spacing;
        if !idx_f.is_finite() || n == 1 || idx_f <= 0.0 {
            let clamped = if idx_f.is_finite() { idx_f } else { 0.0 };
            self.bars[0].time + (clamped as f64 * tf_sec).round() as i64
        } else if idx_f >= (n - 1) as f32 {
            self.bars[n - 1].time + ((idx_f - (n - 1) as f32) as f64 * tf_sec).round() as i64
        } else {
            let lo = (idx_f.floor() as usize).min(n - 2);
            let hi = lo + 1;
            let frac = (idx_f - lo as f32) as f64;
            self.bars[lo].time + (frac * (self.bars[hi].time - self.bars[lo].time) as f64).round() as i64
        }
    }

    pub fn pos_to_chart_point(&self, pos: Pos2, digits: usize) -> ChartPoint {
        let factor = 10.0_f64.powi(digits as i32);
        let raw_p = self.y_to_price(pos.y);
        let price = ((raw_p * factor).round() / factor).max(1.0 / factor);
        ChartPoint {
            time: self.x_to_time(pos.x),
            price,
        }
    }

    /// Converts screen position to a `ChartPoint`, optionally snapping to the
    /// nearest candle's OHLC price when `magnet` is true.
    pub fn pos_to_chart_point_snapped(
        &self,
        pos: Pos2,
        digits: usize,
        magnet: bool,
    ) -> ChartPoint {
        if !magnet || self.bars.is_empty() {
            return self.pos_to_chart_point(pos, digits);
        }
        let spacing = if self.bar_spacing.is_finite() {
            self.bar_spacing.max(0.1)
        } else {
            9.0
        };
        let idx_f = self.right_idx_f + 0.5 - (self.plot_rect.max.x - pos.x) / spacing;
        if !idx_f.is_finite() {
            return self.pos_to_chart_point(pos, digits);
        }
        let idx = (idx_f.round() as isize).clamp(0, (self.bars.len() - 1) as isize) as usize;
        let bar = &self.bars[idx];
        let bx = self.time_to_x(bar.time);
        if (bx - pos.x).abs() > spacing.max(14.0) {
            return self.pos_to_chart_point(pos, digits);
        }
        let y_high = self.price_to_y(bar.high);
        let y_low = self.price_to_y(bar.low);
        let y_top = y_high.min(y_low);
        let y_bot = y_high.max(y_low);
        if pos.y < y_top - 32.0 || pos.y > y_bot + 32.0 {
            return self.pos_to_chart_point(pos, digits);
        }
        let ohlc = [bar.open, bar.high, bar.low, bar.close];
        let best_price = ohlc
            .into_iter()
            .min_by(|a, b| {
                let da = (self.price_to_y(*a) - pos.y).abs();
                let db = (self.price_to_y(*b) - pos.y).abs();
                da.total_cmp(&db)
            })
            .unwrap_or(bar.close);
        let factor = 10.0_f64.powi(digits as i32);
        let price = ((best_price * factor).round() / factor).max(1.0 / factor);
        ChartPoint {
            time: bar.time,
            price,
        }
    }

    /// Constrains `pos` relative to `anchor` to the nearest 0°, ±45°, or ±90° angle
    /// in screen space (used when holding Shift while drawing).
    pub fn snap_angle_point(&self, anchor: ChartPoint, pos: Pos2, digits: usize) -> ChartPoint {
        let a = self.chart_point_to_pos(anchor);
        let dx = pos.x - a.x;
        let dy = pos.y - a.y;
        if dx * dx + dy * dy < 1.0 {
            return self.pos_to_chart_point(pos, digits);
        }
        let step = std::f32::consts::FRAC_PI_4;
        let octant = (dy.atan2(dx) / step).round() as i32;
        let norm_oct = octant.rem_euclid(8);
        match norm_oct {
            0 | 4 => {
                // Horizontal (0° / 180°): lock price to anchor
                ChartPoint {
                    time: self.x_to_time(pos.x),
                    price: anchor.price,
                }
            }
            2 | 6 => {
                // Vertical (±90°): lock time to anchor
                let raw_p = self.y_to_price(pos.y);
                let factor = 10.0_f64.powi(digits as i32);
                ChartPoint {
                    time: anchor.time,
                    price: ((raw_p * factor).round() / factor).max(1.0 / factor),
                }
            }
            _ => {
                // Diagonal (±45° / ±135°)
                let angle = octant as f32 * step;
                let dir = Vec2::new(angle.cos(), angle.sin());
                let proj_len = (dx * dir.x + dy * dir.y).max(0.0);
                let snapped_pos = a + dir * proj_len;
                self.pos_to_chart_point(snapped_pos, digits)
            }
        }
    }

    pub fn chart_point_to_pos(&self, pt: ChartPoint) -> Pos2 {
        Pos2::new(self.time_to_x(pt.time), self.price_to_y(pt.price))
    }
}

fn dist_point_to_segment(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let ab = b - a;
    let len_sq = ab.length_sq();
    if len_sq < 1e-4 {
        return p.distance(a);
    }
    let t = ((p - a).dot(ab) / len_sq).clamp(0.0, 1.0);
    let proj = a + ab * t;
    p.distance(proj)
}

fn extend_ray_to_rect(a: Pos2, b: Pos2, rect: Rect) -> Pos2 {
    let d = b - a;
    if d.length_sq() < 1e-3 {
        return b;
    }
    let mut best_t = f32::INFINITY;
    if d.x.abs() > 1e-4 {
        let tx = if d.x > 0.0 {
            (rect.max.x - a.x) / d.x
        } else {
            (rect.min.x - a.x) / d.x
        };
        if tx > 0.0 {
            best_t = best_t.min(tx);
        }
    }
    if d.y.abs() > 1e-4 {
        let ty = if d.y > 0.0 {
            (rect.max.y - a.y) / d.y
        } else {
            (rect.min.y - a.y) / d.y
        };
        if ty > 0.0 {
            best_t = best_t.min(ty);
        }
    }
    if best_t.is_finite() {
        a + d * best_t.max(1.0)
    } else {
        b
    }
}

pub fn hit_test_drawings(
    pos: Pos2,
    drawings: &[ChartDrawing],
    selected_id: Option<u64>,
    xf: &ChartTransform<'_>,
) -> Option<(u64, DrawingHandle)> {
    const HANDLE_R: f32 = 8.0;
    const LINE_R: f32 = 6.5;

    // 1. Control handles of currently selected drawing win first
    if let Some(sel_id) = selected_id {
        if let Some(d) = drawings.iter().find(|d| d.id == sel_id) {
            for (handle, hpos) in drawing_handles(&d.geometry, xf) {
                if pos.distance(hpos) <= HANDLE_R {
                    return Some((d.id, handle));
                }
            }
        }
    }

    // 2. Hit test bodies (topmost/latest first)
    for d in drawings.iter().rev() {
        if let DrawingGeometry::TradeSetup {
            entry_time,
            end_time,
            entry_price,
            sl_price,
            tp_price,
            extra_tps,
            ..
        } = &d.geometry
        {
            const SETUP_LINE_R: f32 = 8.5;
            let x0 = xf.time_to_x(*entry_time);
            let x1 = xf
                .time_to_x(trade_setup_end_time(*entry_time, *end_time, xf))
                .max(x0 + 28.0);
            let x1_hit = if x1 - x0 < 100.0 { x1 + 94.0 } else { x1 };
            if pos.x >= x0 - SETUP_LINE_R && pos.x <= x1_hit + SETUP_LINE_R {
                let y_e = xf.price_to_y(*entry_price);
                let y_sl = xf.price_to_y(*sl_price);
                let y_tp = xf.price_to_y(*tp_price);
                if (pos.y - y_e).abs() <= SETUP_LINE_R {
                    return Some((d.id, DrawingHandle::Point1));
                }
                if (pos.y - y_sl).abs() <= SETUP_LINE_R {
                    return Some((d.id, DrawingHandle::Point2));
                }
                if (pos.y - y_tp).abs() <= SETUP_LINE_R {
                    return Some((d.id, DrawingHandle::Point3));
                }
                for (idx, (px, _)) in extra_tps.iter().enumerate() {
                    if (pos.y - xf.price_to_y(*px)).abs() <= SETUP_LINE_R {
                        return Some((d.id, DrawingHandle::ExtraTp(idx)));
                    }
                }
                if pos.x <= x1 + LINE_R {
                    let mut y_min = y_e.min(y_sl).min(y_tp);
                    let mut y_max = y_e.max(y_sl).max(y_tp);
                    for (px, _) in extra_tps {
                        let yx = xf.price_to_y(*px);
                        y_min = y_min.min(yx);
                        y_max = y_max.max(yx);
                    }
                    if pos.y >= y_min - LINE_R && pos.y <= y_max + LINE_R {
                        return Some((d.id, DrawingHandle::Body));
                    }
                }
            }
            continue;
        }
        if hits_drawing_body(pos, &d.geometry, xf, LINE_R) {
            return Some((d.id, DrawingHandle::Body));
        }
    }
    None
}

fn trade_setup_end_time(entry_time: i64, end_time: i64, xf: &ChartTransform<'_>) -> i64 {
    if end_time > entry_time {
        end_time
    } else {
        entry_time + 20 * xf.timeframe.seconds().max(1)
    }
}

pub fn trade_setup_overlaps_right(
    plot_rect: Rect,
    drawings: &[ChartDrawing],
    xf: &ChartTransform<'_>,
) -> bool {
    let zone_w = (plot_rect.width() * 0.22).clamp(60.0, 120.0);
    let threshold_x = plot_rect.max.x - zone_w;
    drawings.iter().any(|d| {
        if let DrawingGeometry::TradeSetup {
            entry_time,
            end_time,
            ..
        } = &d.geometry
        {
            let x0 = xf.time_to_x(*entry_time);
            let x1 = xf
                .time_to_x(trade_setup_end_time(*entry_time, *end_time, xf))
                .max(x0 + 28.0);
            let x1_eff = if x1 - x0 < 100.0 { x1 + 94.0 } else { x1 };
            x1_eff >= threshold_x && x0 <= plot_rect.max.x
        } else {
            false
        }
    })
}

fn drawing_handles(geom: &DrawingGeometry, xf: &ChartTransform<'_>) -> Vec<(DrawingHandle, Pos2)> {
    match geom {
        DrawingGeometry::TrendLine { p1, p2 }
        | DrawingGeometry::Ray { p1, p2 }
        | DrawingGeometry::FibRetracement { p1, p2 }
        | DrawingGeometry::Rectangle { p1, p2 } => vec![
            (DrawingHandle::Point1, xf.chart_point_to_pos(*p1)),
            (DrawingHandle::Point2, xf.chart_point_to_pos(*p2)),
        ],
        DrawingGeometry::Channel {
            p1,
            p2,
            price_offset,
        } => {
            let mid_t = p1.time / 2 + p2.time / 2;
            let mid_p = (p1.price + p2.price) * 0.5 + *price_offset;
            vec![
                (DrawingHandle::Point1, xf.chart_point_to_pos(*p1)),
                (DrawingHandle::Point2, xf.chart_point_to_pos(*p2)),
                (
                    DrawingHandle::Point3,
                    xf.chart_point_to_pos(ChartPoint {
                        time: mid_t,
                        price: mid_p,
                    }),
                ),
            ]
        }
        DrawingGeometry::TradeSetup {
            entry_time,
            end_time,
            entry_price,
            sl_price,
            tp_price,
            extra_tps,
            ..
        } => {
            let eff_end = trade_setup_end_time(*entry_time, *end_time, xf);
            let mut handles = vec![
                (
                    DrawingHandle::Point1,
                    xf.chart_point_to_pos(ChartPoint {
                        time: *entry_time,
                        price: *entry_price,
                    }),
                ),
                (
                    DrawingHandle::Point2,
                    xf.chart_point_to_pos(ChartPoint {
                        time: *entry_time,
                        price: *sl_price,
                    }),
                ),
                (
                    DrawingHandle::Point3,
                    xf.chart_point_to_pos(ChartPoint {
                        time: *entry_time,
                        price: *tp_price,
                    }),
                ),
                (
                    DrawingHandle::Point4,
                    xf.chart_point_to_pos(ChartPoint {
                        time: eff_end,
                        price: *entry_price,
                    }),
                ),
            ];
            for (idx, (px, _)) in extra_tps.iter().enumerate() {
                handles.push((
                    DrawingHandle::ExtraTp(idx),
                    xf.chart_point_to_pos(ChartPoint {
                        time: *entry_time,
                        price: *px,
                    }),
                ));
            }
            handles
        }
        DrawingGeometry::HorizontalLine { .. }
        | DrawingGeometry::VerticalLine { .. }
        | DrawingGeometry::Brush { .. } => Vec::new(),
    }
}

fn hits_drawing_body(
    pos: Pos2,
    geom: &DrawingGeometry,
    xf: &ChartTransform<'_>,
    tol: f32,
) -> bool {
    match geom {
        DrawingGeometry::TrendLine { p1, p2 } => {
            dist_point_to_segment(pos, xf.chart_point_to_pos(*p1), xf.chart_point_to_pos(*p2)) <= tol
        }
        DrawingGeometry::Ray { p1, p2 } => {
            let a = xf.chart_point_to_pos(*p1);
            let b = extend_ray_to_rect(a, xf.chart_point_to_pos(*p2), xf.plot_rect);
            dist_point_to_segment(pos, a, b) <= tol
        }
        DrawingGeometry::HorizontalLine { price } => (pos.y - xf.price_to_y(*price)).abs() <= tol,
        DrawingGeometry::VerticalLine { time } => (pos.x - xf.time_to_x(*time)).abs() <= tol,
        DrawingGeometry::Channel {
            p1,
            p2,
            price_offset,
        } => {
            let a1 = xf.chart_point_to_pos(*p1);
            let b1 = xf.chart_point_to_pos(*p2);
            let a2 = xf.chart_point_to_pos(ChartPoint {
                time: p1.time,
                price: p1.price + *price_offset,
            });
            let b2 = xf.chart_point_to_pos(ChartPoint {
                time: p2.time,
                price: p2.price + *price_offset,
            });
            dist_point_to_segment(pos, a1, b1) <= tol || dist_point_to_segment(pos, a2, b2) <= tol
        }
        DrawingGeometry::FibRetracement { p1, p2 } => {
            let a = xf.chart_point_to_pos(*p1);
            let b = xf.chart_point_to_pos(*p2);
            let min_x = a.x.min(b.x);
            let max_x = a.x.max(b.x);
            if pos.x < min_x - tol || pos.x > max_x + tol {
                return false;
            }
            for &lvl in &[0.0, 0.236, 0.382, 0.5, 0.618, 0.786, 1.0] {
                let p = p2.price + (p1.price - p2.price) * lvl;
                if (pos.y - xf.price_to_y(p)).abs() <= tol {
                    return true;
                }
            }
            dist_point_to_segment(pos, a, b) <= tol
        }
        DrawingGeometry::Rectangle { p1, p2 } => {
            let r = Rect::from_two_pos(xf.chart_point_to_pos(*p1), xf.chart_point_to_pos(*p2));
            r.expand(tol * 0.5).contains(pos)
        }
        DrawingGeometry::Brush { points } => {
            points.windows(2).any(|w| {
                dist_point_to_segment(pos, xf.chart_point_to_pos(w[0]), xf.chart_point_to_pos(w[1]))
                    <= tol
            })
        }
        DrawingGeometry::TradeSetup {
            entry_time,
            end_time,
            entry_price,
            sl_price,
            tp_price,
            extra_tps,
            ..
        } => {
            let x0 = xf.time_to_x(*entry_time);
            let x1 = xf
                .time_to_x(trade_setup_end_time(*entry_time, *end_time, xf))
                .max(x0 + 28.0);
            let y_e = xf.price_to_y(*entry_price);
            let y_sl = xf.price_to_y(*sl_price);
            let y_tp = xf.price_to_y(*tp_price);
            let mut y_min = y_e.min(y_sl).min(y_tp);
            let mut y_max = y_e.max(y_sl).max(y_tp);
            for (px, _) in extra_tps {
                let yx = xf.price_to_y(*px);
                y_min = y_min.min(yx);
                y_max = y_max.max(yx);
            }
            pos.x >= x0 - tol && pos.x <= x1 + tol && pos.y >= y_min - tol && pos.y <= y_max + tol
        }
    }
}

pub fn apply_drawing_drag(
    geom: &mut DrawingGeometry,
    original: &DrawingGeometry,
    handle: DrawingHandle,
    start: ChartPoint,
    current: ChartPoint,
) {
    let dt = current.time - start.time;
    let dp = current.price - start.price;
    let shift = |p: ChartPoint| ChartPoint {
        time: p.time + dt,
        price: (p.price + dp).max(1e-8),
    };

    match (geom, original) {
        (DrawingGeometry::TrendLine { p1, p2 }, DrawingGeometry::TrendLine { p1: o1, p2: o2 })
        | (DrawingGeometry::Ray { p1, p2 }, DrawingGeometry::Ray { p1: o1, p2: o2 })
        | (
            DrawingGeometry::FibRetracement { p1, p2 },
            DrawingGeometry::FibRetracement { p1: o1, p2: o2 },
        )
        | (DrawingGeometry::Rectangle { p1, p2 }, DrawingGeometry::Rectangle { p1: o1, p2: o2 }) => {
            match handle {
                DrawingHandle::Body => {
                    *p1 = shift(*o1);
                    *p2 = shift(*o2);
                }
                DrawingHandle::Point1 => *p1 = current,
                DrawingHandle::Point2 => *p2 = current,
                DrawingHandle::Point3 | DrawingHandle::Point4 | DrawingHandle::ExtraTp(_) => {}
            }
        }
        (
            DrawingGeometry::Channel {
                p1,
                p2,
                price_offset,
            },
            DrawingGeometry::Channel {
                p1: o1,
                p2: o2,
                price_offset: oo,
            },
        ) => match handle {
            DrawingHandle::Body => {
                *p1 = shift(*o1);
                *p2 = shift(*o2);
            }
            DrawingHandle::Point1 => *p1 = current,
            DrawingHandle::Point2 => *p2 = current,
            DrawingHandle::Point3 => {
                *price_offset = *oo + dp;
            }
            DrawingHandle::Point4 | DrawingHandle::ExtraTp(_) => {}
        },
        (DrawingGeometry::HorizontalLine { price }, DrawingGeometry::HorizontalLine { price: op }) => {
            *price = (*op + dp).max(1e-8);
        }
        (DrawingGeometry::VerticalLine { time }, DrawingGeometry::VerticalLine { time: ot }) => {
            *time = *ot + dt;
        }
        (DrawingGeometry::Brush { points }, DrawingGeometry::Brush { points: orig_pts }) => {
            for (pt, opt) in points.iter_mut().zip(orig_pts.iter()) {
                *pt = shift(*opt);
            }
        }
        (
            DrawingGeometry::TradeSetup {
                entry_time,
                end_time,
                entry_price,
                sl_price,
                tp_price,
                extra_tps,
                order_type,
                ..
            },
            DrawingGeometry::TradeSetup {
                entry_time: ot,
                end_time: oend,
                entry_price: oe,
                sl_price: osl,
                tp_price: otp,
                extra_tps: oextra,
                ..
            },
        ) => match handle {
            DrawingHandle::Body => {
                *entry_time = *ot + dt;
                if *oend > *ot {
                    *end_time = *oend + dt;
                }
                if *order_type != SetupOrderType::Market {
                    *entry_price = (*oe + dp).max(1e-8);
                }
                *sl_price = (*osl + dp).max(1e-8);
                *tp_price = (*otp + dp).max(1e-8);
                for ((px, _), (opx, _)) in extra_tps.iter_mut().zip(oextra.iter()) {
                    *px = (*opx + dp).max(1e-8);
                }
            }
            DrawingHandle::Point1 => {
                if *order_type != SetupOrderType::Market {
                    *entry_price = current.price.max(1e-8);
                }
            }
            DrawingHandle::Point2 => *sl_price = current.price.max(1e-8),
            DrawingHandle::Point3 => *tp_price = current.price.max(1e-8),
            DrawingHandle::Point4 => {
                *end_time = current.time.max(*entry_time + 60);
            }
            DrawingHandle::ExtraTp(idx) => {
                if let Some((px, _)) = extra_tps.get_mut(idx) {
                    *px = current.price.max(1e-8);
                }
            }
        },
        _ => {}
    }
}

/// Clips a line segment `[a, b]` to a circle `(center, r)`.
pub(crate) fn clip_segment_to_circle(
    a: Pos2,
    b: Pos2,
    center: Pos2,
    r: f32,
) -> Option<[Pos2; 2]> {
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    let fx = a.x - center.x;
    let fy = a.y - center.y;
    let aa = dx * dx + dy * dy;
    if aa < 1e-6 {
        return ((fx * fx + fy * fy) <= r * r).then_some([a, b]);
    }
    let bb = 2.0 * (fx * dx + fy * dy);
    let cc = fx * fx + fy * fy - r * r;
    let disc = bb * bb - 4.0 * aa * cc;
    if disc < 0.0 {
        return None;
    }
    let sqrt_d = disc.sqrt();
    let t0 = ((-bb - sqrt_d) / (2.0 * aa)).max(0.0);
    let t1 = ((-bb + sqrt_d) / (2.0 * aa)).min(1.0);
    if t0 > t1 {
        return None;
    }
    Some([
        Pos2::new(a.x + dx * t0, a.y + dy * t0),
        Pos2::new(a.x + dx * t1, a.y + dy * t1),
    ])
}

/// Clips a convex polygon against a circle approximated by a 28-gon using
/// Sutherland-Hodgman half-plane clipping.
fn clip_polygon_to_circle(pts: &[Pos2], center: Pos2, r: f32) -> Vec<Pos2> {
    const SIDES: usize = 28;
    let mut out = pts.to_vec();
    for i in 0..SIDES {
        if out.is_empty() {
            break;
        }
        let a0 = (i as f32 / SIDES as f32) * std::f32::consts::TAU;
        let a1 = ((i + 1) as f32 / SIDES as f32) * std::f32::consts::TAU;
        let p0 = Pos2::new(center.x + r * a0.cos(), center.y + r * a0.sin());
        let p1 = Pos2::new(center.x + r * a1.cos(), center.y + r * a1.sin());
        let edge = p1 - p0;
        let inside = |p: Pos2| edge.x * (p.y - p0.y) - edge.y * (p.x - p0.x) >= 0.0;
        let intersect = |s: Pos2, e: Pos2| -> Pos2 {
            let se = e - s;
            let denom = edge.x * se.y - edge.y * se.x;
            if denom.abs() < 1e-6 {
                return s;
            }
            let t = ((p0.x - s.x) * edge.y - (p0.y - s.y) * edge.x) / -denom;
            Pos2::new(s.x + se.x * t.clamp(0.0, 1.0), s.y + se.y * t.clamp(0.0, 1.0))
        };
        let mut next = Vec::with_capacity(out.len() + 2);
        let mut s = *out.last().unwrap();
        let mut s_in = inside(s);
        for &e in &out {
            let e_in = inside(e);
            if e_in {
                if !s_in {
                    next.push(intersect(s, e));
                }
                next.push(e);
            } else if s_in {
                next.push(intersect(s, e));
            }
            s = e;
            s_in = e_in;
        }
        out = next;
    }
    out
}

/// Painter wrapper that optionally clips all drawing primitives to a circle.
struct CirclePainter<'a> {
    painter: &'a egui::Painter,
    clip: Option<(Pos2, f32)>,
}

impl<'a> CirclePainter<'a> {
    fn line_segment(&self, pts: [Pos2; 2], stroke: Stroke) {
        if let Some((c, r)) = self.clip {
            if let Some(seg) = clip_segment_to_circle(pts[0], pts[1], c, r) {
                self.painter.line_segment(seg, stroke);
            }
        } else {
            self.painter.line_segment(pts, stroke);
        }
    }

    fn line(&self, pts: Vec<Pos2>, stroke: Stroke) {
        if let Some((c, r)) = self.clip {
            for w in pts.windows(2) {
                if let Some(seg) = clip_segment_to_circle(w[0], w[1], c, r) {
                    self.painter.line_segment(seg, stroke);
                }
            }
        } else {
            self.painter.line(pts, stroke);
        }
    }

    fn rect_filled(&self, rect: Rect, cr: impl Into<CornerRadius>, fill: Color32) {
        if let Some((c, r)) = self.clip {
            let bounds = Rect::from_center_size(c, Vec2::splat(r * 2.0));
            if !rect.intersects(bounds) {
                return;
            }
            let poly = clip_polygon_to_circle(
                &[
                    rect.left_top(),
                    rect.right_top(),
                    rect.right_bottom(),
                    rect.left_bottom(),
                ],
                c,
                r,
            );
            if poly.len() >= 3 {
                self.painter.add(Shape::convex_polygon(poly, fill, Stroke::NONE));
            }
        } else {
            self.painter.rect_filled(rect, cr, fill);
        }
    }

    fn rect_stroke(
        &self,
        rect: Rect,
        cr: impl Into<CornerRadius>,
        stroke: Stroke,
        kind: egui::StrokeKind,
    ) {
        if self.clip.is_some() {
            self.line_segment([rect.left_top(), rect.right_top()], stroke);
            self.line_segment([rect.right_top(), rect.right_bottom()], stroke);
            self.line_segment([rect.right_bottom(), rect.left_bottom()], stroke);
            self.line_segment([rect.left_bottom(), rect.left_top()], stroke);
        } else {
            self.painter.rect_stroke(rect, cr, stroke, kind);
        }
    }

    fn add_convex_polygon(&self, pts: Vec<Pos2>, fill: Color32, stroke: Stroke) {
        if let Some((c, r)) = self.clip {
            let clipped = clip_polygon_to_circle(&pts, c, r);
            if clipped.len() >= 3 {
                self.painter.add(Shape::convex_polygon(clipped, fill, stroke));
            }
        } else {
            self.painter.add(Shape::convex_polygon(pts, fill, stroke));
        }
    }

    fn text(
        &self,
        pos: Pos2,
        align: Align2,
        text: impl ToString,
        font: FontId,
        color: Color32,
    ) {
        if let Some((c, r)) = self.clip {
            if pos.distance(c) > (r - 6.0).max(4.0) {
                return;
            }
        }
        self.painter.text(pos, align, text, font, color);
    }

    fn circle_filled(&self, pos: Pos2, radius: f32, fill: Color32) {
        if let Some((c, r)) = self.clip {
            if pos.distance(c) > r {
                return;
            }
        }
        self.painter.circle_filled(pos, radius, fill);
    }

    fn circle_stroke(&self, pos: Pos2, radius: f32, stroke: Stroke) {
        if let Some((c, r)) = self.clip {
            if pos.distance(c) > r {
                return;
            }
        }
        self.painter.circle_stroke(pos, radius, stroke);
    }
}

pub fn render_all_drawings(
    plot_painter: &egui::Painter,
    full_painter: &egui::Painter,
    full_rect: Rect,
    mgr: &DrawingManager,
    symbol: &str,
    digits: usize,
    xf: &ChartTransform<'_>,
    theme: AppTheme,
) {
    let cp = CirclePainter {
        painter: plot_painter,
        clip: None,
    };
    render_all_drawings_impl(&cp, full_painter, full_rect, mgr, symbol, digits, xf, theme, true);
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn render_all_drawings_in_circle(
    painter: &egui::Painter,
    circle_center: Pos2,
    circle_radius: f32,
    lens_rect: Rect,
    mgr: &DrawingManager,
    symbol: &str,
    digits: usize,
    xf: &ChartTransform<'_>,
    theme: AppTheme,
) {
    let cp = CirclePainter {
        painter,
        clip: Some((circle_center, circle_radius)),
    };
    render_all_drawings_impl(&cp, painter, lens_rect, mgr, symbol, digits, xf, theme, false);
}

#[allow(clippy::too_many_arguments)]
fn render_all_drawings_impl(
    plot_painter: &CirclePainter<'_>,
    full_painter: &egui::Painter,
    full_rect: Rect,
    mgr: &DrawingManager,
    symbol: &str,
    digits: usize,
    xf: &ChartTransform<'_>,
    theme: AppTheme,
    show_axis_badges: bool,
) {
    let pal = ThemePalette::for_theme(theme);
    let adapt_color = |c: Color32| -> Color32 {
        if !pal.is_dark && c == Color32::from_rgb(250, 204, 21) {
            Color32::from_rgb(202, 138, 4)
        } else if !pal.is_dark && c == Color32::from_rgb(56, 189, 248) {
            pal.accent
        } else {
            c
        }
    };
    if mgr.show_drawings {
        for d in mgr.drawings_for(symbol) {
            if !mgr.is_drawing_visible(symbol, d) {
                continue;
            }
            let selected = mgr.selected_id == Some(d.id);
            render_geometry(
                plot_painter,
                full_painter,
                full_rect,
                &d.geometry,
                adapt_color(d.color),
                selected,
                digits,
                xf,
                &pal,
                show_axis_badges,
            );
        }
    }

    if let Some(pending) = &mgr.pending {
        match pending {
            PendingDrawing::TwoPoint {
                tool,
                p1,
                p2,
                ..
            } => {
                let geom = match tool {
                    DrawingTool::TrendLine => Some(DrawingGeometry::TrendLine { p1: *p1, p2: *p2 }),
                    DrawingTool::Ray => Some(DrawingGeometry::Ray { p1: *p1, p2: *p2 }),
                    DrawingTool::FibRetracement => {
                        Some(DrawingGeometry::FibRetracement { p1: *p1, p2: *p2 })
                    }
                    DrawingTool::Rectangle => Some(DrawingGeometry::Rectangle { p1: *p1, p2: *p2 }),
                    _ => None,
                };
                if let Some(g) = geom {
                    render_geometry(
                        plot_painter,
                        full_painter,
                        full_rect,
                        &g,
                        adapt_color(tool.color()),
                        true,
                        digits,
                        xf,
                        &pal,
                        show_axis_badges,
                    );
                }
            }
            PendingDrawing::Channel {
                p1,
                p2,
                p3_offset,
                ..
            } => {
                let g = DrawingGeometry::Channel {
                    p1: *p1,
                    p2: *p2,
                    price_offset: *p3_offset,
                };
                render_geometry(
                    plot_painter,
                    full_painter,
                    full_rect,
                    &g,
                    adapt_color(DrawingTool::Channel.color()),
                    true,
                    digits,
                    xf,
                    &pal,
                    show_axis_badges,
                );
            }
            PendingDrawing::Brush { points } => {
                let g = DrawingGeometry::Brush {
                    points: points.clone(),
                };
                render_geometry(
                    plot_painter,
                    full_painter,
                    full_rect,
                    &g,
                    adapt_color(DrawingTool::Brush.color()),
                    false,
                    digits,
                    xf,
                    &pal,
                    show_axis_badges,
                );
            }
        }
    }

    if let Some(m) = &mgr.measure {
        render_measure_overlay(plot_painter, m, digits, xf, &pal);
    }
}

#[allow(clippy::too_many_arguments)]
fn render_geometry(
    plot_painter: &CirclePainter<'_>,
    full_painter: &egui::Painter,
    full_rect: Rect,
    geom: &DrawingGeometry,
    color: Color32,
    selected: bool,
    digits: usize,
    xf: &ChartTransform<'_>,
    pal: &ThemePalette,
    show_axis_badges: bool,
) {
    let width = if selected { 2.0 } else { 1.4 };
    let stroke = Stroke::new(width, color);

    match geom {
        DrawingGeometry::TrendLine { p1, p2 } => {
            plot_painter.line_segment([xf.chart_point_to_pos(*p1), xf.chart_point_to_pos(*p2)], stroke);
        }
        DrawingGeometry::Ray { p1, p2 } => {
            let a = xf.chart_point_to_pos(*p1);
            let b = extend_ray_to_rect(a, xf.chart_point_to_pos(*p2), xf.plot_rect);
            plot_painter.line_segment([a, b], stroke);
        }
        DrawingGeometry::HorizontalLine { price } => {
            let y = xf.price_to_y(*price);
            if y >= xf.plot_rect.min.y && y <= xf.plot_rect.max.y {
                plot_painter.line_segment(
                    [Pos2::new(xf.plot_rect.min.x, y), Pos2::new(xf.plot_rect.max.x, y)],
                    stroke,
                );
                if show_axis_badges {
                    let badge = Rect::from_min_max(
                        Pos2::new(xf.plot_rect.max.x + 2.0, y - 8.0),
                        Pos2::new(full_rect.max.x - 2.0, y + 8.0),
                    );
                    full_painter.rect_filled(badge, CornerRadius::same(3), color);
                    full_painter.text(
                        badge.center(),
                        Align2::CENTER_CENTER,
                        format!("{price:.digits$}"),
                        FontId::monospace(9.5),
                        contrast_text(color),
                    );
                }
            }
        }
        DrawingGeometry::VerticalLine { time } => {
            let x = xf.time_to_x(*time);
            if x >= xf.plot_rect.min.x && x <= xf.plot_rect.max.x {
                plot_painter.line_segment(
                    [Pos2::new(x, xf.plot_rect.min.y), Pos2::new(x, xf.plot_rect.max.y)],
                    stroke,
                );
                if show_axis_badges {
                    if let Some(dt) = chrono::DateTime::from_timestamp(*time, 0) {
                        let lbl = if xf.timeframe.seconds() >= 86400 {
                            dt.format("%Y-%m-%d").to_string()
                        } else {
                            dt.format("%m-%d %H:%M").to_string()
                        };
                        let badge = Rect::from_min_max(
                            Pos2::new(x - 42.0, xf.plot_rect.max.y + 2.0),
                            Pos2::new(x + 42.0, full_rect.max.y - 2.0),
                        );
                        full_painter.rect_filled(badge, CornerRadius::same(3), color);
                        full_painter.text(
                            badge.center(),
                            Align2::CENTER_CENTER,
                            lbl,
                            FontId::monospace(9.5),
                            contrast_text(color),
                        );
                    }
                }
            }
        }
        DrawingGeometry::Channel {
            p1,
            p2,
            price_offset,
        } => {
            let a1 = xf.chart_point_to_pos(*p1);
            let b1 = xf.chart_point_to_pos(*p2);
            let a2 = xf.chart_point_to_pos(ChartPoint {
                time: p1.time,
                price: p1.price + *price_offset,
            });
            let b2 = xf.chart_point_to_pos(ChartPoint {
                time: p2.time,
                price: p2.price + *price_offset,
            });
            let fill = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 24);
            plot_painter.add_convex_polygon(
                vec![a1, b1, b2, a2],
                fill,
                Stroke::NONE,
            );
            plot_painter.line_segment([a1, b1], stroke);
            plot_painter.line_segment([a2, b2], stroke);
            let mid1 = Pos2::new((a1.x + a2.x) * 0.5, (a1.y + a2.y) * 0.5);
            let mid2 = Pos2::new((b1.x + b2.x) * 0.5, (b1.y + b2.y) * 0.5);
            plot_painter.line_segment(
                [mid1, mid2],
                Stroke::new(1.0, Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 120)),
            );
        }
        DrawingGeometry::FibRetracement { p1, p2 } => {
            let x1 = xf.time_to_x(p1.time);
            let x2 = xf.time_to_x(p2.time);
            let x_min = x1.min(x2);
            let x_max = x1.max(x2).max(x_min + 60.0);
            let a = xf.chart_point_to_pos(*p1);
            let b = xf.chart_point_to_pos(*p2);
            plot_painter.line_segment(
                [a, b],
                Stroke::new(1.0, Color32::from_rgba_unmultiplied(148, 163, 184, 150)),
            );

            let levels: [(f64, Color32); 7] = if pal.is_dark {
                [
                    (0.0, Color32::from_rgb(148, 163, 184)),
                    (0.236, Color32::from_rgb(248, 113, 113)),
                    (0.382, Color32::from_rgb(251, 191, 36)),
                    (0.5, Color32::from_rgb(52, 211, 153)),
                    (0.618, Color32::from_rgb(56, 189, 248)),
                    (0.786, Color32::from_rgb(167, 139, 250)),
                    (1.0, Color32::from_rgb(148, 163, 184)),
                ]
            } else {
                [
                    (0.0, Color32::from_rgb(100, 116, 139)),
                    (0.236, Color32::from_rgb(220, 38, 38)),
                    (0.382, Color32::from_rgb(217, 119, 6)),
                    (0.5, Color32::from_rgb(5, 150, 105)),
                    (0.618, Color32::from_rgb(2, 132, 199)),
                    (0.786, Color32::from_rgb(124, 58, 237)),
                    (1.0, Color32::from_rgb(100, 116, 139)),
                ]
            };
            for (idx, (lvl, lc)) in levels.iter().enumerate() {
                let price = p2.price + (p1.price - p2.price) * *lvl;
                let y = xf.price_to_y(price);
                if idx + 1 < levels.len() {
                    let next_p = p2.price + (p1.price - p2.price) * levels[idx + 1].0;
                    let next_y = xf.price_to_y(next_p);
                    let band = Rect::from_min_max(
                        Pos2::new(x_min, y.min(next_y)),
                        Pos2::new(x_max, y.max(next_y)),
                    );
                    plot_painter.rect_filled(
                        band,
                        0.0,
                        Color32::from_rgba_unmultiplied(lc.r(), lc.g(), lc.b(), 16),
                    );
                }
                plot_painter.line_segment(
                    [Pos2::new(x_min, y), Pos2::new(x_max, y)],
                    Stroke::new(if selected { 1.6 } else { 1.1 }, *lc),
                );
                plot_painter.text(
                    Pos2::new(x_min + 4.0, y - 2.0),
                    Align2::LEFT_BOTTOM,
                    format!("{lvl:.3} ({price:.digits$})"),
                    FontId::monospace(9.5),
                    *lc,
                );
            }
        }
        DrawingGeometry::Rectangle { p1, p2 } => {
            let r = Rect::from_two_pos(xf.chart_point_to_pos(*p1), xf.chart_point_to_pos(*p2));
            let fill = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 32);
            plot_painter.rect_filled(r, 0.0, fill);
            plot_painter.rect_stroke(r, 0.0, stroke, egui::StrokeKind::Inside);
        }
        DrawingGeometry::Brush { points } => {
            if points.len() >= 2 {
                let pts: Vec<Pos2> = points.iter().map(|pt| xf.chart_point_to_pos(*pt)).collect();
                plot_painter.line(pts, stroke);
            }
        }
        DrawingGeometry::TradeSetup {
            is_long,
            entry_time,
            end_time,
            entry_price,
            sl_price,
            tp_price,
            extra_tps,
            ..
        } => {
            let x0 = xf.time_to_x(*entry_time);
            let x1 = xf
                .time_to_x(trade_setup_end_time(*entry_time, *end_time, xf))
                .max(x0 + 28.0);
            let sl_color = Color32::from_rgb(239, 68, 68);
            let tp_color = Color32::from_rgb(34, 197, 94);
            let y_entry = xf.price_to_y(*entry_price);
            let y_sl = xf.price_to_y(*sl_price);
            let y_tp = xf.price_to_y(*tp_price);

            let zone = |y_a: f32, y_b: f32, c: Color32| {
                let r = Rect::from_min_max(
                    Pos2::new(x0, y_a.min(y_b)),
                    Pos2::new(x1, y_a.max(y_b)),
                );
                plot_painter.rect_filled(r, 0.0, Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), 22));
            };
            zone(y_entry, y_sl, sl_color);
            zone(y_entry, y_tp, tp_color);
            for (px, _) in extra_tps {
                zone(y_entry, xf.price_to_y(*px), tp_color);
            }

            let line_at = |y: f32, c: Color32, lbl: String| {
                plot_painter.line_segment(
                    [Pos2::new(x0, y), Pos2::new(x1, y)],
                    Stroke::new(if selected { 2.0 } else { 1.4 }, c),
                );
                let badge = if x1 - x0 >= 100.0 {
                    Rect::from_min_max(
                        Pos2::new(x1 - 92.0, y - 8.0),
                        Pos2::new(x1 - 2.0, y + 8.0),
                    )
                } else {
                    Rect::from_min_max(
                        Pos2::new(x1 + 4.0, y - 8.0),
                        Pos2::new(x1 + 94.0, y + 8.0),
                    )
                };
                plot_painter.rect_filled(badge, CornerRadius::same(3), c);
                plot_painter.text(
                    badge.center(),
                    Align2::CENTER_CENTER,
                    lbl,
                    FontId::monospace(9.5),
                    contrast_text(c),
                );
            };
            let tp1_lbl = if extra_tps.is_empty() {
                format!("TP {tp_price:.digits$}")
            } else {
                format!("TP1 {tp_price:.digits$}")
            };
            line_at(y_entry, color, format!("Entry {entry_price:.digits$}"));
            line_at(y_sl, sl_color, format!("SL {sl_price:.digits$}"));
            line_at(y_tp, tp_color, tp1_lbl);
            for (idx, (px, pct)) in extra_tps.iter().enumerate() {
                line_at(
                    xf.price_to_y(*px),
                    tp_color,
                    format!("TP{} {px:.digits$} ({pct:.0}%)", idx + 2),
                );
            }

            let dir_lbl = if *is_long { "LONG" } else { "SHORT" };
            plot_painter.text(
                Pos2::new(x0 + 4.0, y_entry - 4.0),
                Align2::LEFT_BOTTOM,
                dir_lbl,
                FontId::monospace(10.0),
                color,
            );
        }
    }

    if selected {
        for (_, hpos) in drawing_handles(geom, xf) {
            plot_painter.circle_filled(hpos, 4.5, pal.handle_fill);
            plot_painter.circle_stroke(hpos, 4.5, Stroke::new(1.5, color));
        }
    }
}

fn render_measure_overlay(
    plot_painter: &CirclePainter<'_>,
    m: &MeasureOverlay,
    digits: usize,
    xf: &ChartTransform<'_>,
    pal: &ThemePalette,
) {
    let a = xf.chart_point_to_pos(m.p1);
    let b = xf.chart_point_to_pos(m.p2);
    let rect = Rect::from_two_pos(a, b);
    let dp = m.p2.price - m.p1.price;
    let is_up = dp >= 0.0;
    let accent = if is_up { pal.accent } else { pal.down_candle };
    let fill = Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 36);
    plot_painter.rect_filled(rect, 0.0, fill);
    plot_painter.rect_stroke(rect, 0.0, Stroke::new(1.0, accent), egui::StrokeKind::Inside);

    let mid_x = (a.x + b.x) * 0.5;
    let mid_y = (a.y + b.y) * 0.5;
    plot_painter.line_segment([Pos2::new(a.x, mid_y), Pos2::new(b.x, mid_y)], Stroke::new(1.0, accent));
    plot_painter.line_segment([Pos2::new(mid_x, a.y), Pos2::new(mid_x, b.y)], Stroke::new(1.0, accent));

    let pct = if m.p1.price.abs() > 1e-9 {
        (dp / m.p1.price) * 100.0
    } else {
        0.0
    };
    let points = (dp * 10.0_f64.powi(digits as i32)).round() as i64;
    let tf_sec = xf.timeframe.seconds().max(1);
    let bars_delta = ((m.p2.time - m.p1.time) as f64 / tf_sec as f64).round() as i64;
    let label = format!("{dp:+.digits$} ({pct:+.2}%, {points:+} pts) | {bars_delta} bars");

    let x_min = xf.plot_rect.min.x + 90.0;
    let x_max = xf.plot_rect.max.x - 90.0;
    let clamped_x = if x_min <= x_max {
        mid_x.clamp(x_min, x_max)
    } else {
        xf.plot_rect.center().x
    };
    let box_pos = Pos2::new(
        clamped_x,
        (rect.max.y + 16.0).min(xf.plot_rect.max.y - 16.0),
    );
    let box_rect = Rect::from_center_size(box_pos, Vec2::new(235.0, 22.0));
    plot_painter.rect_filled(box_rect, CornerRadius::same(4), accent);
    plot_painter.text(
        box_rect.center(),
        Align2::CENTER_CENTER,
        label,
        FontId::monospace(10.0),
        contrast_text(accent),
    );
}

/// A single planned order to submit for a `DrawingGeometry::TradeSetup`, built by
/// `build_setup_orders` and dispatched by the app as one `DriverCommand::PlaceOrder`
/// each -- no further app-side tracking/monitoring after that (see plan: "Multiple
/// TPs" = separate positions, "Split entries" = separate pending orders).
#[derive(Debug, Clone)]
pub struct PlannedOrder {
    pub symbol: String,
    pub side: &'static str,
    pub order_kind: &'static str,
    pub volume: f64,
    pub price: f64,
    pub sl: f64,
    pub tp: f64,
}

/// Live-computed info for a `TradeSetup`, shown in its context menu (lot size, total
/// risk $, R:R). `None` when the symbol's tick_value/tick_size spec isn't known yet.
#[derive(Debug, Clone)]
pub struct TradeSetupSummary {
    pub entry_prices: Vec<f64>,
    pub entry_sizes: Vec<f64>,
    pub total_volume: f64,
    pub risk_amount: f64,
    pub reward_amount: f64,
}

/// Evenly spaces `split` entry prices between `ladder_from` (the market price at
/// setup-creation time) and `geom_entry` (the chosen limit/stop entry); `split <= 1`
/// is just the single entry price.
fn ladder_entry_prices(geom_entry: f64, ladder_from: f64, split: u32) -> Vec<f64> {
    let n = split.max(1);
    if n == 1 {
        return vec![geom_entry];
    }
    (0..n)
        .map(|i| {
            let t = i as f64 / (n as f64 - 1.0);
            ladder_from + (geom_entry - ladder_from) * t
        })
        .collect()
}

pub fn trade_setup_summary(
    geom: &DrawingGeometry,
    equity: f64,
    tick_value: f64,
    tick_size: f64,
) -> Option<TradeSetupSummary> {
    let DrawingGeometry::TradeSetup {
        entry_price,
        sl_price,
        tp_price,
        risk_mode,
        split_entries,
        ladder_from_price,
        ..
    } = geom
    else {
        return None;
    };
    if tick_value <= 0.0 || tick_size <= 0.0 {
        return None;
    }
    let entry_prices = ladder_entry_prices(*entry_price, *ladder_from_price, *split_entries);
    let risk_amount = risk_mode.resolve_dollar(equity);
    let entry_sizes = crate::protocol::compute_split_entry_sizes(
        &entry_prices,
        *sl_price,
        risk_amount,
        tick_value,
        tick_size,
    )?;
    let total_volume: f64 = entry_sizes.iter().sum();
    let reward_distance = (tp_price - entry_price).abs();
    let risk_distance = (sl_price - entry_price).abs();
    let reward_amount = if risk_distance > 1e-12 {
        risk_amount * (reward_distance / risk_distance)
    } else {
        0.0
    };
    Some(TradeSetupSummary {
        entry_prices,
        entry_sizes,
        total_volume,
        risk_amount,
        reward_amount,
    })
}

/// Builds the concrete order(s) to submit for a `TradeSetup`: one per (ladder entry x
/// TP level) combination, each sized as its ladder entry's risk-sized volume split
/// across TP levels by `close_pct`, rounded to the symbol's volume step. Market vs.
/// pending order type is picked per-entry from `current_price` (within ~2 ticks of the
/// entry price submits at market; otherwise a resting limit/stop in the implied
/// direction). Returns `None` when the geometry isn't a `TradeSetup` or the risk
/// sizing inputs are invalid (mirrors `trade_setup_summary`).
pub fn build_setup_orders(
    geom: &DrawingGeometry,
    symbol: &str,
    equity: f64,
    tick_value: f64,
    tick_size: f64,
    volume_min: f64,
    volume_max: f64,
    volume_step: f64,
    current_price: f64,
) -> Option<Vec<PlannedOrder>> {
    let DrawingGeometry::TradeSetup {
        is_long,
        sl_price,
        tp_price,
        extra_tps,
        order_type,
        ..
    } = geom
    else {
        return None;
    };
    let summary = trade_setup_summary(geom, equity, tick_value, tick_size)?;

    let mut tp_levels: Vec<(f64, f64)> = Vec::new();
    if extra_tps.is_empty() {
        tp_levels.push((*tp_price, 100.0));
    } else {
        let mut remaining = 100.0;
        let mut capped_extras: Vec<(f64, f64)> = Vec::new();
        for &(tp, pct) in extra_tps {
            if pct > 0.0 && remaining > 0.0 {
                let take = pct.min(remaining);
                capped_extras.push((tp, take));
                remaining -= take;
            }
        }
        if remaining > 0.0 {
            tp_levels.push((*tp_price, remaining));
        }
        tp_levels.extend(capped_extras);
    }

    let tol = tick_size.max(1e-9) * 2.0;
    let mut out = Vec::new();
    for (entry, size) in summary.entry_prices.iter().zip(summary.entry_sizes.iter()) {
        let order_kind: &'static str = match order_type {
            SetupOrderType::Market => "MARKET",
            SetupOrderType::Limit => "LIMIT",
            SetupOrderType::Stop => "STOP",
            SetupOrderType::Auto => {
                if (entry - current_price).abs() <= tol {
                    "MARKET"
                } else if *is_long {
                    if *entry < current_price {
                        "LIMIT"
                    } else {
                        "STOP"
                    }
                } else if *entry > current_price {
                    "LIMIT"
                } else {
                    "STOP"
                }
            }
        };
        for (tp, pct) in &tp_levels {
            let raw_vol = size * (pct / 100.0);
            let vol = crate::mt5_pipe::normalize_lot(raw_vol, volume_min, volume_max, volume_step);
            if vol <= 0.0 {
                continue;
            }
            out.push(PlannedOrder {
                symbol: symbol.to_string(),
                side: if *is_long { "BUY" } else { "SELL" },
                order_kind,
                volume: vol,
                price: if order_kind == "MARKET" { 0.0 } else { *entry },
                sl: *sl_price,
                tp: *tp,
            });
        }
    }
    if out.is_empty() {
        None
    } else {
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_bars(count: usize, start_ts: i64, step: i64) -> Vec<BarItem> {
        (0..count)
            .map(|i| BarItem {
                time: start_ts + i as i64 * step,
                open: 1.1000,
                high: 1.1020,
                low: 1.0980,
                close: 1.1010,
                volume: 100,
            })
            .collect()
    }

    #[test]
    fn time_x_roundtrip_stays_accurate_including_future() {
        let bars = sample_bars(50, 1_700_000_000, 900);
        let xf = ChartTransform {
            plot_rect: Rect::from_min_max(Pos2::new(40.0, 0.0), Pos2::new(840.0, 400.0)),
            bars: &bars,
            timeframe: Timeframe::M15,
            right_idx_f: 53.0,
            bar_spacing: 10.0,
            min_p: 1.0900,
            max_p: 1.1100,
        };

        let x_bar = xf.time_to_x(bars[25].time);
        assert_eq!(xf.x_to_time(x_bar), bars[25].time);

        let future_ts = bars[49].time + 900 * 3;
        let x_future = xf.time_to_x(future_ts);
        assert_eq!(xf.x_to_time(x_future), future_ts);
    }

    #[test]
    fn hit_testing_detects_trendline_and_hline() {
        let bars = sample_bars(40, 1_700_000_000, 900);
        let xf = ChartTransform {
            plot_rect: Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(800.0, 400.0)),
            bars: &bars,
            timeframe: Timeframe::M15,
            right_idx_f: 43.0,
            bar_spacing: 10.0,
            min_p: 1.0900,
            max_p: 1.1100,
        };
        let drawings = vec![
            ChartDrawing {
                id: 1,
                color: DrawingTool::HorizontalLine.color(),
                geometry: DrawingGeometry::HorizontalLine { price: 1.1000 },
                group: None,
            },
            ChartDrawing {
                id: 2,
                color: DrawingTool::TrendLine.color(),
                geometry: DrawingGeometry::TrendLine {
                    p1: ChartPoint {
                        time: bars[10].time,
                        price: 1.0950,
                    },
                    p2: ChartPoint {
                        time: bars[30].time,
                        price: 1.1050,
                    },
                },
                group: None,
            },
        ];

        let p_mid = xf.chart_point_to_pos(ChartPoint {
            time: bars[20].time,
            price: 1.1000,
        });
        assert_eq!(hit_test_drawings(p_mid, &drawings, None, &xf), Some((2, DrawingHandle::Body)));

        let p_hline = Pos2::new(xf.time_to_x(bars[5].time), xf.price_to_y(1.1000));
        assert_eq!(
            hit_test_drawings(p_hline, &drawings, None, &xf),
            Some((1, DrawingHandle::Body))
        );
    }

    #[test]
    fn trade_setup_horizontal_lines_and_extra_tps_are_grabbable_and_movable() {
        let bars = sample_bars(60, 1_700_000_000, 60);
        let xf = ChartTransform {
            plot_rect: Rect::from_min_max(Pos2::ZERO, Pos2::new(600.0, 400.0)),
            bars: &bars,
            timeframe: crate::protocol::Timeframe::M1,
            right_idx_f: 59.0,
            bar_spacing: 8.0,
            min_p: 1.0800,
            max_p: 1.1200,
        };
        let geom = DrawingGeometry::TradeSetup {
            is_long: true,
            entry_time: bars[20].time,
            end_time: bars[35].time,
            entry_price: 1.1000,
            sl_price: 1.0950,
            tp_price: 1.1100,
            extra_tps: vec![(1.1150, 50.0)],
            risk_mode: RiskMode::Dollar(100.0),
            split_entries: 1,
            ladder_from_price: 1.1000,
            order_type: SetupOrderType::Limit,
        };
        let drawings = vec![ChartDrawing {
            id: 7,
            color: Color32::GREEN,
            geometry: geom.clone(),
            group: None,
        }];

        let mid_x = xf.time_to_x(bars[27].time);
        assert_eq!(
            hit_test_drawings(Pos2::new(mid_x, xf.price_to_y(1.1000)), &drawings, Some(7), &xf),
            Some((7, DrawingHandle::Point1))
        );
        assert_eq!(
            hit_test_drawings(Pos2::new(mid_x, xf.price_to_y(1.0950)), &drawings, Some(7), &xf),
            Some((7, DrawingHandle::Point2))
        );
        assert_eq!(
            hit_test_drawings(Pos2::new(mid_x, xf.price_to_y(1.1100)), &drawings, Some(7), &xf),
            Some((7, DrawingHandle::Point3))
        );
        assert_eq!(
            hit_test_drawings(Pos2::new(mid_x, xf.price_to_y(1.1150)), &drawings, Some(7), &xf),
            Some((7, DrawingHandle::ExtraTp(0)))
        );

        let mut moved = geom.clone();
        apply_drawing_drag(
            &mut moved,
            &geom,
            DrawingHandle::ExtraTp(0),
            ChartPoint { time: bars[27].time, price: 1.1150 },
            ChartPoint { time: bars[27].time, price: 1.1180 },
        );
        if let DrawingGeometry::TradeSetup { extra_tps, .. } = &moved {
            assert!((extra_tps[0].0 - 1.1180).abs() < 1e-9);
        } else {
            panic!("expected TradeSetup");
        }

        let orders = build_setup_orders(&moved, "EURUSD", 10_000.0, 1.0, 0.0001, 0.01, 100.0, 0.01, 1.1000)
            .expect("orders");
        assert!(orders.iter().all(|o| o.order_kind == "LIMIT"));
    }

    #[test]
    fn candle_center_x_snaps_intra_bar_execution_to_candle_center() {
        let bars = sample_bars(30, 1_700_000_000, 3600);
        let xf = ChartTransform {
            plot_rect: Rect::from_min_max(Pos2::ZERO, Pos2::new(600.0, 400.0)),
            bars: &bars,
            timeframe: Timeframe::H1,
            right_idx_f: 29.0,
            bar_spacing: 12.0,
            min_p: 1.0800,
            max_p: 1.1200,
        };
        let bar10_center = xf.time_to_x(bars[10].time);
        assert!((xf.candle_center_x(bars[10].time + 1845) - bar10_center).abs() < 1e-4);
        assert!((xf.candle_center_x(bars[10].time + 3599) - bar10_center).abs() < 1e-4);

        let bar_last_center = xf.time_to_x(bars[29].time);
        assert!((xf.candle_center_x(bars[29].time + 1200) - bar_last_center).abs() < 1e-4);
    }

    #[test]
    fn magnet_mode_snaps_to_nearest_candle_ohlc() {
        let mut bars = sample_bars(30, 1_700_000_000, 3600);
        bars[20].open = 1.1010;
        bars[20].high = 1.1095;
        bars[20].low = 1.0950;
        bars[20].close = 1.1040;
        let xf = ChartTransform {
            plot_rect: Rect::from_min_max(Pos2::ZERO, Pos2::new(600.0, 400.0)),
            bars: &bars,
            timeframe: Timeframe::H1,
            right_idx_f: 29.0,
            bar_spacing: 12.0,
            min_p: 1.0800,
            max_p: 1.1200,
        };
        let x20 = xf.time_to_x(bars[20].time);
        let near_high = Pos2::new(x20 + 2.0, xf.price_to_y(1.1095) + 5.0);
        let snapped_high = xf.pos_to_chart_point_snapped(near_high, 4, true);
        assert_eq!(snapped_high.time, bars[20].time);
        assert!((snapped_high.price - 1.1095).abs() < 1e-6);

        let near_low = Pos2::new(x20 - 2.0, xf.price_to_y(1.0950) - 4.0);
        let snapped_low = xf.pos_to_chart_point_snapped(near_low, 4, true);
        assert_eq!(snapped_low.time, bars[20].time);
        assert!((snapped_low.price - 1.0950).abs() < 1e-6);
    }

    #[test]
    fn shift_angle_snap_locks_horizontal_45_and_vertical() {
        let bars = sample_bars(30, 1_700_000_000, 3600);
        let xf = ChartTransform {
            plot_rect: Rect::from_min_max(Pos2::ZERO, Pos2::new(600.0, 400.0)),
            bars: &bars,
            timeframe: Timeframe::H1,
            right_idx_f: 29.0,
            bar_spacing: 12.0,
            min_p: 1.0800,
            max_p: 1.1200,
        };
        let anchor = ChartPoint {
            time: bars[15].time,
            price: 1.1000,
        };
        let a = xf.chart_point_to_pos(anchor);

        // Near horizontal -> price locked to anchor
        let h_pt = xf.snap_angle_point(anchor, Pos2::new(a.x + 100.0, a.y + 8.0), 4);
        assert!((h_pt.price - anchor.price).abs() < 1e-9);

        // Near vertical -> time locked to anchor
        let v_pt = xf.snap_angle_point(anchor, Pos2::new(a.x + 6.0, a.y - 90.0), 4);
        assert_eq!(v_pt.time, anchor.time);

        // Near 45° -> |dx| == |dy| in screen space
        let d_pt = xf.snap_angle_point(anchor, Pos2::new(a.x + 80.0, a.y - 72.0), 4);
        let d_pos = xf.chart_point_to_pos(d_pt);
        let dx = (d_pos.x - a.x).abs();
        let dy = (d_pos.y - a.y).abs();
        assert!((dx - dy).abs() < 2.0, "expected ~45 deg, dx={dx}, dy={dy}");
    }
}
