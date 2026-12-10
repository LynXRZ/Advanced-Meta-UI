use std::collections::HashMap;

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
}

impl DrawingTool {
    pub const ALL: [DrawingTool; 10] = [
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
    ];

    pub fn label(self) -> &'static str {
        match self {
            DrawingTool::Cursor => "Crosshair / Select (Esc)",
            DrawingTool::TrendLine => "Trend Line",
            DrawingTool::Ray => "Ray",
            DrawingTool::HorizontalLine => "Horizontal Line",
            DrawingTool::VerticalLine => "Vertical Line",
            DrawingTool::Channel => "Parallel Channel",
            DrawingTool::FibRetracement => "Fibonacci Retracement",
            DrawingTool::Rectangle => "Rectangle Zone",
            DrawingTool::Brush => "Brush",
            DrawingTool::Measure => "Measure / Ruler",
        }
    }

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
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChartDrawing {
    pub id: u64,
    pub color: Color32,
    pub geometry: DrawingGeometry,
}

#[derive(Debug, Clone)]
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
    pub show_drawings: bool,
    pub drawings_by_symbol: HashMap<String, Vec<ChartDrawing>>,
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
            show_drawings: true,
            drawings_by_symbol: HashMap::new(),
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
        self.selected_id = None;
        self.pending = None;
        self.active_drag = None;
        self.measure = None;
    }
}

pub enum LeftToolbarAction {
    DeleteSelectedOrClear,
}

/// Renders the TradingView-style vertical drawing toolbar on the left side of the chart.
pub fn render_left_drawing_toolbar(
    ui: &mut egui::Ui,
    mgr: &mut DrawingManager,
    active_symbol: &str,
    theme: AppTheme,
    magnifier_enabled: &mut bool,
) -> Option<LeftToolbarAction> {
    let pal = ThemePalette::for_theme(theme);
    let mut action = None;

    ui.vertical_centered(|ui| {
        ui.add_space(4.0);

        for tool in DrawingTool::ALL {
            let selected = mgr.active_tool == tool;
            let resp = draw_tool_button(ui, selected, &pal, |painter, rect, stroke_col| {
                paint_tool_icon(painter, rect, tool, stroke_col);
            })
            .on_hover_text(tool.label());

            if resp.clicked() {
                mgr.select_tool(tool);
            }
            ui.add_space(2.0);
        }

        ui.separator();
        ui.add_space(2.0);

        // Keep Drawing Mode Locked
        let lock_resp = draw_tool_button(ui, mgr.lock_tool, &pal, |painter, rect, stroke_col| {
            paint_lock_icon(painter, rect, mgr.lock_tool, stroke_col);
        })
        .on_hover_text("Stay in Drawing Mode (Lock Tool)");
        if lock_resp.clicked() {
            mgr.lock_tool = !mgr.lock_tool;
        }
        ui.add_space(2.0);

        // Hide / Show Drawings
        let vis_resp = draw_tool_button(ui, !mgr.show_drawings, &pal, |painter, rect, stroke_col| {
            paint_eye_icon(painter, rect, mgr.show_drawings, stroke_col);
        })
        .on_hover_text(if mgr.show_drawings {
            "Hide All Drawings"
        } else {
            "Show All Drawings"
        });
        if vis_resp.clicked() {
            mgr.show_drawings = !mgr.show_drawings;
        }
        ui.add_space(2.0);

        // Magnifier: shows the next timeframe down's candles near the cursor while
        // hovering. Per-pane, not synced across panes like the tool selection above.
        let mag_resp = draw_tool_button(ui, *magnifier_enabled, &pal, |painter, rect, stroke_col| {
            paint_magnifier_icon(painter, rect, stroke_col);
        })
        .on_hover_text(if *magnifier_enabled {
            "Hide Magnifier"
        } else {
            "Show Magnifier (lower timeframe detail near cursor)"
        });
        if mag_resp.clicked() {
            *magnifier_enabled = !*magnifier_enabled;
        }
        ui.add_space(2.0);

        // Delete Selected / Clear Symbol Drawings
        let count = mgr.count_for(active_symbol);
        let del_tip = if mgr.selected_id.is_some() {
            "Remove Selected Drawing (Del)".to_string()
        } else {
            format!("Remove All Drawings ({count})")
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

    pub fn x_to_time(&self, x: f32) -> i64 {
        if self.bars.is_empty() {
            return 0;
        }
        let n = self.bars.len();
        let tf_sec = self.timeframe.seconds().max(1) as f64;
        let idx_f = self.right_idx_f + 0.5 - (self.plot_rect.max.x - x) / self.bar_spacing.max(1.0);
        if idx_f <= 0.0 {
            self.bars[0].time + (idx_f as f64 * tf_sec).round() as i64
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
        if hits_drawing_body(pos, &d.geometry, xf, LINE_R) {
            return Some((d.id, DrawingHandle::Body));
        }
    }
    None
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
                DrawingHandle::Point3 => {}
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
        _ => {}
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
                );
            }
        }
    }

    if let Some(m) = &mgr.measure {
        render_measure_overlay(plot_painter, m, digits, xf, &pal);
    }
}

fn render_geometry(
    plot_painter: &egui::Painter,
    full_painter: &egui::Painter,
    full_rect: Rect,
    geom: &DrawingGeometry,
    color: Color32,
    selected: bool,
    digits: usize,
    xf: &ChartTransform<'_>,
    pal: &ThemePalette,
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
        DrawingGeometry::VerticalLine { time } => {
            let x = xf.time_to_x(*time);
            if x >= xf.plot_rect.min.x && x <= xf.plot_rect.max.x {
                plot_painter.line_segment(
                    [Pos2::new(x, xf.plot_rect.min.y), Pos2::new(x, xf.plot_rect.max.y)],
                    stroke,
                );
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
            plot_painter.add(Shape::convex_polygon(
                vec![a1, b1, b2, a2],
                fill,
                Stroke::NONE,
            ));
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
    }

    if selected {
        for (_, hpos) in drawing_handles(geom, xf) {
            plot_painter.circle_filled(hpos, 4.5, pal.handle_fill);
            plot_painter.circle_stroke(hpos, 4.5, Stroke::new(1.5, color));
        }
    }
}

fn render_measure_overlay(
    plot_painter: &egui::Painter,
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

    let box_pos = Pos2::new(
        mid_x.clamp(xf.plot_rect.min.x + 90.0, xf.plot_rect.max.x - 90.0),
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
}
