use std::collections::{BTreeMap, HashMap, HashSet};

use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Shape, Stroke, Vec2,
};
use serde::{Deserialize, Serialize};

use crate::protocol::{BarItem, Timeframe};
use crate::theme::{contrast_text, AppTheme, ThemePalette};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
pub enum DrawingTool {
    #[default]
    Cursor,
    TrendLine,
    Ray,
    ExtendedLine,
    HorizontalLine,
    HorizontalRay,
    VerticalLine,
    CrossLine,
    Channel,
    FibRetracement,
    FibExtension,
    PriceRange,
    Rectangle,
    Ellipse,
    Triangle,
    ArrowLine,
    Brush,
    /// Wide translucent marker stroke.
    Highlighter,
    TextNote,
    /// Text box joined to its anchor by a pointer line.
    Callout,
    Measure,
    /// Long/Short Setup tool: click to place an entry/SL/TP risk-sized trade plan.
    LongSetup,
    ShortSetup,
}

impl DrawingTool {
    /// Anchor clicks needed to place this tool; 0 for tools with their own flow.
    pub fn anchor_count(self) -> u8 {
        use DrawingTool::*;
        match self {
            HorizontalLine | HorizontalRay | VerticalLine | CrossLine | TextNote => 1,
            TrendLine | Ray | ExtendedLine | FibRetracement | PriceRange | Rectangle | Ellipse
            | ArrowLine | Callout => 2,
            Channel | FibExtension | Triangle => 3,
            Cursor | Brush | Highlighter | Measure | LongSetup | ShortSetup => 0,
        }
    }

    pub fn icon(self) -> egui::ImageSource<'static> {
        use egui::include_image as img;
        use DrawingTool::*;
        match self {
            Cursor => img!("../assets/icons/drawings/cursor.svg"),
            TrendLine => img!("../assets/icons/drawings/trend_line.svg"),
            Ray => img!("../assets/icons/drawings/ray.svg"),
            ExtendedLine => img!("../assets/icons/drawings/extended_line.svg"),
            HorizontalLine => img!("../assets/icons/drawings/horizontal_line.svg"),
            HorizontalRay => img!("../assets/icons/drawings/horizontal_ray.svg"),
            VerticalLine => img!("../assets/icons/drawings/vertical_line.svg"),
            CrossLine => img!("../assets/icons/drawings/cross_line.svg"),
            Channel => img!("../assets/icons/drawings/channel.svg"),
            FibRetracement => img!("../assets/icons/drawings/fib_retracement.svg"),
            FibExtension => img!("../assets/icons/drawings/fib_extension.svg"),
            PriceRange => img!("../assets/icons/drawings/price_range.svg"),
            Rectangle => img!("../assets/icons/drawings/rectangle.svg"),
            Ellipse => img!("../assets/icons/drawings/ellipse.svg"),
            Triangle => img!("../assets/icons/drawings/triangle.svg"),
            ArrowLine => img!("../assets/icons/drawings/arrow_line.svg"),
            Brush => img!("../assets/icons/drawings/brush.svg"),
            TextNote => img!("../assets/icons/drawings/text_note.svg"),
            Highlighter => img!("../assets/icons/drawings/highlighter.svg"),
            Callout => img!("../assets/icons/drawings/callout.svg"),
            Measure => img!("../assets/icons/drawings/measure.svg"),
            LongSetup => img!("../assets/icons/drawings/long_setup.svg"),
            ShortSetup => img!("../assets/icons/drawings/short_setup.svg"),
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
            DrawingTool::LongSetup => Color32::from_rgb(34, 197, 94),
            DrawingTool::ShortSetup => Color32::from_rgb(239, 68, 68),
            DrawingTool::ExtendedLine
            | DrawingTool::ArrowLine
            | DrawingTool::PriceRange
            | DrawingTool::TextNote
            | DrawingTool::Callout => Color32::from_rgb(56, 189, 248),
            DrawingTool::HorizontalRay => Color32::from_rgb(245, 158, 11),
            DrawingTool::CrossLine => Color32::from_rgb(168, 85, 247),
            DrawingTool::FibExtension | DrawingTool::Highlighter => Color32::from_rgb(250, 204, 21),
            DrawingTool::Ellipse | DrawingTool::Triangle => Color32::from_rgb(59, 130, 246),
        }
    }
}

/// The toolbar's flyout groups, in rail order.
pub const TOOL_GROUPS: [&[DrawingTool]; 6] = [
    &[
        DrawingTool::TrendLine,
        DrawingTool::Ray,
        DrawingTool::ExtendedLine,
        DrawingTool::HorizontalLine,
        DrawingTool::HorizontalRay,
        DrawingTool::VerticalLine,
        DrawingTool::CrossLine,
        DrawingTool::Channel,
        DrawingTool::ArrowLine,
    ],
    &[
        DrawingTool::FibRetracement,
        DrawingTool::FibExtension,
        DrawingTool::PriceRange,
    ],
    &[
        DrawingTool::Rectangle,
        DrawingTool::Ellipse,
        DrawingTool::Triangle,
    ],
    &[DrawingTool::Brush, DrawingTool::Highlighter],
    &[DrawingTool::TextNote, DrawingTool::Callout],
    &[
        DrawingTool::LongSetup,
        DrawingTool::ShortSetup,
        DrawingTool::Measure,
    ],
];

/// Builds the geometry for an anchored tool; unused anchors are ignored.
pub fn build_geometry(
    tool: DrawingTool,
    p1: ChartPoint,
    p2: ChartPoint,
    p3: ChartPoint,
) -> Option<DrawingGeometry> {
    use DrawingGeometry as G;
    Some(match tool {
        DrawingTool::TrendLine => G::TrendLine { p1, p2 },
        DrawingTool::Ray => G::Ray { p1, p2 },
        DrawingTool::ExtendedLine => G::ExtendedLine { p1, p2 },
        DrawingTool::HorizontalLine => G::HorizontalLine { price: p1.price },
        DrawingTool::HorizontalRay => G::HorizontalRay { p: p1 },
        DrawingTool::VerticalLine => G::VerticalLine { time: p1.time },
        DrawingTool::CrossLine => G::CrossLine { p: p1 },
        DrawingTool::Channel => G::Channel {
            p1,
            p2,
            price_offset: p3.price - line_price_at(p1, p2, p3.time),
        },
        DrawingTool::FibRetracement => G::FibRetracement { p1, p2 },
        DrawingTool::FibExtension => G::FibExtension { p1, p2, p3 },
        DrawingTool::PriceRange => G::PriceRange { p1, p2 },
        DrawingTool::Rectangle => G::Rectangle { p1, p2 },
        DrawingTool::Ellipse => G::Ellipse { p1, p2 },
        DrawingTool::Triangle => G::Triangle { p1, p2, p3 },
        DrawingTool::ArrowLine => G::ArrowLine { p1, p2 },
        DrawingTool::TextNote => G::TextNote {
            p: p1,
            text: "Text".to_string(),
        },
        DrawingTool::Callout => G::Callout {
            p1,
            p2,
            text: "Text".to_string(),
        },
        DrawingTool::Cursor
        | DrawingTool::Brush
        | DrawingTool::Highlighter
        | DrawingTool::Measure
        | DrawingTool::LongSetup
        | DrawingTool::ShortSetup => return None,
    })
}

/// Price of the line through `p1`-`p2` at time `t`.
pub(crate) fn line_price_at(p1: ChartPoint, p2: ChartPoint, t: i64) -> f64 {
    let dt = p2.time - p1.time;
    if dt == 0 {
        p2.price
    } else {
        p1.price + (p2.price - p1.price) * ((t - p1.time) as f64 / dt as f64)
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

/// Optional multi-leg mode for a `DrawingGeometry::TradeSetup`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum SetupExtraMode {
    #[default]
    None,
    ClusterEntry,
    MultipleTps,
}

/// Risk sizing mode for a `DrawingGeometry::TradeSetup`: either a percent of account
/// equity, a fixed dollar amount, or a fixed total lot size.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum RiskMode {
    Percent(f64),
    Dollar(f64),
    Lots(f64),
}

impl Default for RiskMode {
    fn default() -> Self {
        RiskMode::Percent(1.0)
    }
}

impl RiskMode {
    pub fn value(self) -> f64 {
        match self {
            RiskMode::Percent(v) | RiskMode::Dollar(v) | RiskMode::Lots(v) => v,
        }
    }

    pub fn is_percent(self) -> bool {
        matches!(self, RiskMode::Percent(_))
    }

    /// Resolves to a dollar risk amount given the account's equity; `None` for
    /// `Lots`, where the risk follows from the size instead.
    pub fn resolve_dollar(self, equity: f64) -> Option<f64> {
        match self {
            RiskMode::Percent(pct) => Some(equity * (pct / 100.0)),
            RiskMode::Dollar(amt) => Some(amt),
            RiskMode::Lots(_) => None,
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
        #[serde(default)]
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
        /// Whether Extra Options are active (`None`, `ClusterEntry`, or `MultipleTps`).
        #[serde(default)]
        extra_mode: SetupExtraMode,
        /// Additional entry levels between `entry_price` and `sl_price`, each `(price, share_pct)`
        /// sharing the same `tp_price` and `sl_price`. Used when `extra_mode == ClusterEntry`.
        #[serde(default)]
        extra_entries: Vec<(f64, f64)>,
    },
    ExtendedLine { p1: ChartPoint, p2: ChartPoint },
    HorizontalRay { p: ChartPoint },
    CrossLine { p: ChartPoint },
    /// Trend-based extension: the `p1`->`p2` move projected from `p3`.
    FibExtension { p1: ChartPoint, p2: ChartPoint, p3: ChartPoint },
    PriceRange { p1: ChartPoint, p2: ChartPoint },
    Ellipse { p1: ChartPoint, p2: ChartPoint },
    Triangle { p1: ChartPoint, p2: ChartPoint, p3: ChartPoint },
    ArrowLine { p1: ChartPoint, p2: ChartPoint },
    TextNote { p: ChartPoint, text: String },
    Highlighter { points: Vec<ChartPoint> },
    /// `p1` is the spot pointed at, `p2` is where the text box sits.
    Callout { p1: ChartPoint, p2: ChartPoint, text: String },
}

impl DrawingGeometry {
    /// The draggable chart points of the purely point-anchored shapes, in handle
    /// order. Empty for shapes with their own handle logic.
    pub fn anchors(&self) -> Vec<ChartPoint> {
        self.clone().anchors_mut().into_iter().map(|p| *p).collect()
    }

    fn anchors_mut(&mut self) -> Vec<&mut ChartPoint> {
        use DrawingGeometry::*;
        match self {
            TrendLine { p1, p2 }
            | Ray { p1, p2 }
            | ExtendedLine { p1, p2 }
            | FibRetracement { p1, p2 }
            | PriceRange { p1, p2 }
            | Rectangle { p1, p2 }
            | Ellipse { p1, p2 }
            | ArrowLine { p1, p2 }
            | Callout { p1, p2, .. } => vec![p1, p2],
            FibExtension { p1, p2, p3 } | Triangle { p1, p2, p3 } => vec![p1, p2, p3],
            HorizontalRay { p } | CrossLine { p } | TextNote { p, .. } => vec![p],
            HorizontalLine { .. }
            | VerticalLine { .. }
            | Channel { .. }
            | Brush { .. }
            | Highlighter { .. }
            | TradeSetup { .. } => Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct DrawingStyle {
    pub line_width: f32,
    pub line_style: crate::theme::LineStyle,
    pub fill_alpha: u8,
    /// Inside fill RGB; `None` follows the outline color.
    #[serde(default)]
    pub fill_color: Option<[u8; 4]>,
}

impl Default for DrawingStyle {
    fn default() -> Self {
        Self {
            line_width: 1.0,
            line_style: crate::theme::LineStyle::Solid,
            fill_alpha: 32,
            fill_color: None,
        }
    }
}

impl DrawingStyle {
    pub fn for_tool(tool: DrawingTool) -> Self {
        match tool {
            DrawingTool::Highlighter => Self {
                fill_alpha: 71,
                ..Self::default()
            },
            _ => Self::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TfRange {
    pub enabled: bool,
    pub min: u16,
    pub max: u16,
}

impl TfRange {
    pub const fn new(enabled: bool, min: u16, max: u16) -> Self {
        Self { enabled, min, max }
    }

    pub fn contains(self, val: u16) -> bool {
        self.enabled && val >= self.min && val <= self.max
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimeframeVisibility {
    pub minutes: TfRange,
    pub hours: TfRange,
    pub days: TfRange,
    pub weeks: TfRange,
    pub months: TfRange,
}

impl Default for TimeframeVisibility {
    fn default() -> Self {
        Self {
            minutes: TfRange::new(true, 1, 59),
            hours: TfRange::new(true, 1, 24),
            days: TfRange::new(true, 1, 6),
            weeks: TfRange::new(true, 1, 52),
            months: TfRange::new(true, 1, 12),
        }
    }
}

impl TimeframeVisibility {
    pub fn matches(&self, tf: Timeframe) -> bool {
        use crate::protocol::CustomTfUnit;
        match tf {
            Timeframe::M1 => self.minutes.contains(1),
            Timeframe::M2 => self.minutes.contains(2),
            Timeframe::M3 => self.minutes.contains(3),
            Timeframe::M4 => self.minutes.contains(4),
            Timeframe::M5 => self.minutes.contains(5),
            Timeframe::M6 => self.minutes.contains(6),
            Timeframe::M10 => self.minutes.contains(10),
            Timeframe::M12 => self.minutes.contains(12),
            Timeframe::M15 => self.minutes.contains(15),
            Timeframe::M20 => self.minutes.contains(20),
            Timeframe::M30 => self.minutes.contains(30),
            Timeframe::M45 => self.minutes.contains(45),
            Timeframe::H1 => self.hours.contains(1),
            Timeframe::H2 => self.hours.contains(2),
            Timeframe::H3 => self.hours.contains(3),
            Timeframe::H4 => self.hours.contains(4),
            Timeframe::H6 => self.hours.contains(6),
            Timeframe::H8 => self.hours.contains(8),
            Timeframe::H12 => self.hours.contains(12),
            Timeframe::D1 => {
                self.days.contains(1) || (!self.days.enabled && self.hours.contains(24))
            }
            Timeframe::W1 => self.weeks.contains(1),
            Timeframe::MN1 => self.months.contains(1),
            Timeframe::Custom { unit, count } => match unit {
                CustomTfUnit::Minutes => {
                    if count < 60 {
                        self.minutes.contains(count)
                    } else {
                        let hrs = (count / 60).clamp(1, 24);
                        self.hours.contains(hrs)
                    }
                }
                CustomTfUnit::Hours => {
                    if count <= 24 {
                        self.hours.contains(count)
                    } else {
                        let days = (count / 24).clamp(1, 6);
                        self.days.contains(days)
                    }
                }
                CustomTfUnit::Days => self.days.contains(count.clamp(1, 6)),
                CustomTfUnit::Weeks => self.weeks.contains(count.clamp(1, 52)),
                CustomTfUnit::Months => self.months.contains(count.clamp(1, 12)),
            },
        }
    }
}

/// The look remembered per tool and applied to its next drawings.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ToolDrawingDefaults {
    pub color: [u8; 4],
    pub style: DrawingStyle,
    pub visibility: TimeframeVisibility,
    #[serde(default)]
    pub setup_risk_mode: Option<RiskMode>,
    #[serde(default)]
    pub setup_order_type: Option<SetupOrderType>,
}

impl ToolDrawingDefaults {
    pub fn of(d: &ChartDrawing) -> Self {
        Self {
            color: d.color.to_array(),
            style: d.style,
            visibility: d.visibility,
            setup_risk_mode: match &d.geometry {
                DrawingGeometry::TradeSetup { risk_mode, .. } => Some(*risk_mode),
                _ => None,
            },
            setup_order_type: match &d.geometry {
                DrawingGeometry::TradeSetup { order_type, .. } => Some(*order_type),
                _ => None,
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChartDrawing {
    pub id: u64,
    pub color: Color32,
    pub geometry: DrawingGeometry,
    pub group: Option<String>,
    pub style: DrawingStyle,
    pub visibility: TimeframeVisibility,
}

impl ChartDrawing {
    #[cfg(test)]
    pub fn new(id: u64, color: Color32, geometry: DrawingGeometry) -> Self {
        Self {
            id,
            color,
            geometry,
            group: None,
            style: DrawingStyle::default(),
            visibility: TimeframeVisibility::default(),
        }
    }

    pub fn with_tool_style(id: u64, tool: DrawingTool, geometry: DrawingGeometry) -> Self {
        Self {
            id,
            color: tool.color(),
            geometry,
            group: None,
            style: DrawingStyle::for_tool(tool),
            visibility: TimeframeVisibility::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum PendingDrawing {
    TwoPoint {
        tool: DrawingTool,
        p1: ChartPoint,
        p2: ChartPoint,
        drag_gesture: bool,
    },
    ThreePoint {
        tool: DrawingTool,
        p1: ChartPoint,
        p2: ChartPoint,
        p3: ChartPoint,
        stage: u8, // 1 = placing p2, 2 = placing p3
        drag_gesture: bool,
    },
    /// Freehand stroke in progress (`Brush` or `Highlighter`).
    Brush {
        tool: DrawingTool,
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
    ExtraEntry(usize),
    /// Rectangle dot: which point (1 or 2, 0 = neither) supplies its time and price.
    Box(u8, u8),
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

const HISTORY_CAP: usize = 50;

#[derive(Clone, Default)]
struct Snapshot {
    drawings: Vec<ChartDrawing>,
    groups: Vec<String>,
}

#[derive(Clone, Default)]
struct History {
    /// Last recorded state; an edit is whatever differs from it.
    base: Snapshot,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
}

/// Equality that ignores a Market setup's entry, which follows every tick.
fn same_drawings(a: &[ChartDrawing], b: &[ChartDrawing]) -> bool {
    a.len() == b.len()
        && a.iter().zip(b).all(|(a, b)| {
            a == b || {
                let mut a = a.clone();
                if let (
                    DrawingGeometry::TradeSetup {
                        entry_price,
                        order_type: SetupOrderType::Market,
                        ..
                    },
                    DrawingGeometry::TradeSetup { entry_price: live, .. },
                ) = (&mut a.geometry, &b.geometry)
                {
                    *entry_price = *live;
                }
                a == *b
            }
        })
}

pub struct DrawingManager {
    /// Session-only undo/redo, per symbol.
    history: HashMap<String, History>,
    pub active_tool: DrawingTool,
    pub lock_tool: bool,
    pub magnet_mode: bool,
    pub show_drawings: bool,
    pub drawings_by_symbol: HashMap<String, Vec<ChartDrawing>>,
    pub groups_by_symbol: HashMap<String, Vec<String>>,
    pub hidden_groups: HashMap<String, HashSet<String>>,
    pub collapsed_groups: HashMap<String, HashSet<String>>,
    pub selected_id: Option<u64>,
    pub selected_ids: HashSet<u64>,
    pub pending: Option<PendingDrawing>,
    pub active_drag: Option<DrawingDragState>,
    pub active_multi_drag: Vec<(u64, DrawingGeometry)>,
    pub selection_box: Option<(Pos2, Pos2)>,
    pub measure: Option<MeasureOverlay>,
    /// Last-used tool of each `TOOL_GROUPS` entry, shown on its toolbar button.
    pub group_tools: [DrawingTool; TOOL_GROUPS.len()],
    next_id: u64,
    /// Mirrors the app-wide map, which is what gets persisted.
    pub tool_defaults: BTreeMap<DrawingTool, ToolDrawingDefaults>,
}

impl Default for DrawingManager {
    fn default() -> Self {
        Self {
            history: HashMap::new(),
            active_tool: DrawingTool::Cursor,
            lock_tool: false,
            magnet_mode: false,
            show_drawings: true,
            drawings_by_symbol: HashMap::new(),
            groups_by_symbol: HashMap::new(),
            hidden_groups: HashMap::new(),
            collapsed_groups: HashMap::new(),
            selected_id: None,
            selected_ids: HashSet::new(),
            pending: None,
            active_drag: None,
            active_multi_drag: Vec::new(),
            selection_box: None,
            measure: None,
            group_tools: TOOL_GROUPS.map(|tools| tools[0]),
            next_id: 1,
            tool_defaults: BTreeMap::new(),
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

    /// Returns the last saved `RiskMode` for `TradeSetup` drawings (defaulting to `1%`).
    pub fn saved_setup_risk_mode(&self) -> RiskMode {
        self.tool_defaults
            .get(&DrawingTool::LongSetup)
            .and_then(|d| d.setup_risk_mode)
            .or_else(|| {
                self.tool_defaults
                    .get(&DrawingTool::ShortSetup)
                    .and_then(|d| d.setup_risk_mode)
            })
            .unwrap_or_default()
    }

    /// Saves `mode` as the default risk mode for future Long and Short `TradeSetup` drawings.
    pub fn save_setup_risk_mode(&mut self, mode: RiskMode) {
        for tool in [DrawingTool::LongSetup, DrawingTool::ShortSetup] {
            let mut defaults = self.tool_defaults.get(&tool).copied().unwrap_or_else(|| {
                ToolDrawingDefaults {
                    color: tool.color().to_array(),
                    style: DrawingStyle::default(),
                    visibility: TimeframeVisibility::default(),
                    setup_risk_mode: Some(mode),
                    setup_order_type: None,
                }
            });
            defaults.setup_risk_mode = Some(mode);
            self.tool_defaults.insert(tool, defaults);
        }
    }

    /// Returns the last saved `SetupOrderType` for `TradeSetup` drawings (defaulting to `Auto`).
    pub fn saved_setup_order_type(&self) -> SetupOrderType {
        self.tool_defaults
            .get(&DrawingTool::LongSetup)
            .and_then(|d| d.setup_order_type)
            .or_else(|| {
                self.tool_defaults
                    .get(&DrawingTool::ShortSetup)
                    .and_then(|d| d.setup_order_type)
            })
            .unwrap_or(SetupOrderType::Auto)
    }

    /// Saves `order_type` as the default order type for future Long and Short `TradeSetup` drawings.
    pub fn save_setup_order_type(&mut self, order_type: SetupOrderType) {
        for tool in [DrawingTool::LongSetup, DrawingTool::ShortSetup] {
            let mut defaults = self.tool_defaults.get(&tool).copied().unwrap_or_else(|| {
                ToolDrawingDefaults {
                    color: tool.color().to_array(),
                    style: DrawingStyle::default(),
                    visibility: TimeframeVisibility::default(),
                    setup_risk_mode: None,
                    setup_order_type: Some(order_type),
                }
            });
            defaults.setup_order_type = Some(order_type);
            self.tool_defaults.insert(tool, defaults);
        }
    }

    /// A new drawing of `tool`, wearing whatever the user last set for that tool.
    pub fn new_drawing(&self, id: u64, tool: DrawingTool, geometry: DrawingGeometry) -> ChartDrawing {
        let mut d = ChartDrawing::with_tool_style(id, tool, geometry);
        if let Some(saved) = self.tool_defaults.get(&tool) {
            let [r, g, b, a] = saved.color;
            d.color = Color32::from_rgba_premultiplied(r, g, b, a);
            d.style = saved.style;
            d.visibility = saved.visibility;
        }
        d
    }

    pub fn select_tool(&mut self, tool: DrawingTool) {
        self.active_tool = tool;
        if let Some(i) = TOOL_GROUPS.iter().position(|tools| tools.contains(&tool)) {
            self.group_tools[i] = tool;
        }
        self.pending = None;
        self.active_drag = None;
        if tool != DrawingTool::Measure {
            self.measure = None;
        }
    }

    fn snapshot(&self, symbol: &str) -> Snapshot {
        Snapshot {
            drawings: self.drawings_for(symbol).to_vec(),
            groups: self.groups_by_symbol.get(symbol).cloned().unwrap_or_default(),
        }
    }

    /// Turns whatever changed since the last call into one undo step. Call it
    /// only between gestures, so a whole drag is a single step.
    pub fn record_history(&mut self, symbol: &str) {
        let Some(h) = self.history.get(symbol) else {
            let base = self.snapshot(symbol);
            self.history
                .insert(symbol.to_string(), History { base, ..Default::default() });
            return;
        };
        let groups = self.groups_by_symbol.get(symbol).map_or(&[][..], Vec::as_slice);
        if same_drawings(&h.base.drawings, self.drawings_for(symbol))
            && h.base.groups.as_slice() == groups
        {
            return;
        }
        let now = self.snapshot(symbol);
        let h = self.history.get_mut(symbol).expect("checked above");
        h.undo.push(std::mem::replace(&mut h.base, now));
        if h.undo.len() > HISTORY_CAP {
            h.undo.remove(0);
        }
        h.redo.clear();
    }

    pub fn undo(&mut self, symbol: &str) -> bool {
        self.step_history(symbol, false)
    }

    pub fn redo(&mut self, symbol: &str) -> bool {
        self.step_history(symbol, true)
    }

    fn step_history(&mut self, symbol: &str, redo: bool) -> bool {
        self.record_history(symbol);
        let Some(h) = self.history.get_mut(symbol) else {
            return false;
        };
        let (from, to) = if redo {
            (&mut h.redo, &mut h.undo)
        } else {
            (&mut h.undo, &mut h.redo)
        };
        let Some(next) = from.pop() else {
            return false;
        };
        to.push(std::mem::replace(&mut h.base, next.clone()));
        self.restore(symbol, next);
        true
    }

    fn restore(&mut self, symbol: &str, snap: Snapshot) {
        if self
            .selected_id
            .is_some_and(|sel| !snap.drawings.iter().any(|d| d.id == sel))
        {
            self.selected_id = None;
        }
        self.pending = None;
        self.active_drag = None;
        self.drawings_by_symbol
            .insert(symbol.to_string(), snap.drawings);
        self.groups_by_symbol
            .insert(symbol.to_string(), snap.groups);
    }

    /// Makes this manager's `symbol` identical to `source`'s, history included,
    /// so panes showing one symbol don't record a synced undo as a new edit.
    pub fn mirror_symbol(&mut self, symbol: &str, source: &DrawingManager) {
        self.restore(symbol, source.snapshot(symbol));
        if let Some(h) = source.history.get(symbol) {
            self.history.insert(symbol.to_string(), h.clone());
        }
        self.next_id = self.next_id.max(source.next_id);
    }

    pub fn add_drawing(&mut self, symbol: &str, drawing: ChartDrawing) {
        self.selected_id = Some(drawing.id);
        self.selected_ids.clear();
        self.selected_ids.insert(drawing.id);
        self.drawings_by_symbol
            .entry(symbol.to_string())
            .or_default()
            .push(drawing);
        // Brush stays armed for consecutive strokes until Cursor or Esc.
        if !self.lock_tool && self.active_tool != DrawingTool::Brush {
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

    pub fn is_selected(&self, id: u64) -> bool {
        self.selected_id == Some(id) || self.selected_ids.contains(&id)
    }

    pub fn set_single_selection(&mut self, id: Option<u64>) {
        self.selected_id = id;
        self.selected_ids.clear();
        if let Some(id) = id {
            self.selected_ids.insert(id);
        }
    }

    pub fn toggle_selection(&mut self, id: u64) {
        if self.selected_ids.contains(&id) {
            self.selected_ids.remove(&id);
            if self.selected_id == Some(id) {
                self.selected_id = self.selected_ids.iter().copied().next();
            }
        } else {
            if let Some(prev) = self.selected_id {
                self.selected_ids.insert(prev);
            }
            self.selected_ids.insert(id);
            self.selected_id = Some(id);
        }
    }

    pub fn clear_selection(&mut self) {
        self.selected_id = None;
        self.selected_ids.clear();
    }

    pub fn delete_selected_or_clear(&mut self, symbol: &str) {
        if self.selected_id.is_some() || !self.selected_ids.is_empty() {
            let mut to_remove = self.selected_ids.clone();
            if let Some(sel_id) = self.selected_id {
                to_remove.insert(sel_id);
            }
            if let Some(list) = self.drawings_by_symbol.get_mut(symbol) {
                list.retain(|d| !to_remove.contains(&d.id));
            }
            self.clear_selection();
        } else {
            self.clear_symbol(symbol);
        }
        self.active_drag = None;
        self.active_multi_drag.clear();
    }

    pub fn clear_symbol(&mut self, symbol: &str) {
        self.drawings_by_symbol.remove(symbol);
        self.groups_by_symbol.remove(symbol);
        self.hidden_groups.remove(symbol);
        self.collapsed_groups.remove(symbol);
        self.clear_selection();
        self.pending = None;
        self.active_drag = None;
        self.active_multi_drag.clear();
        self.selection_box = None;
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

    pub fn visible_drawings_for_tf(&self, symbol: &str, tf: Timeframe) -> Vec<ChartDrawing> {
        self.drawings_for(symbol)
            .iter()
            .filter(|d| self.is_drawing_visible(symbol, d) && d.visibility.matches(tf))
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
    icon: egui::ImageSource<'static>,
) -> egui::Response {
    let size = Vec2::splat(30.0);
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
    ui.painter().rect_filled(rect, CornerRadius::same(6), bg);
    if active {
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(6),
            Stroke::new(1.0, pal.rail_btn_active_border),
            egui::StrokeKind::Inside,
        );
    }
    egui::Image::new(icon).tint(fg).paint_at(ui, rect.shrink(2.5));
    resp
}

/// A tool-group button: clicking it selects the group's last-used tool, while the
/// corner arrow (or a right-click) opens a styled flyout with every tool in the group.
fn draw_group_button(
    ui: &mut egui::Ui,
    mgr: &mut DrawingManager,
    group: usize,
    favorite_tools: &mut Vec<DrawingTool>,
    pal: &ThemePalette,
    lang: crate::i18n::Language,
) {
    let tool = mgr.group_tools[group];
    let resp = draw_tool_button(ui, mgr.active_tool == tool, pal, tool.icon())
        .on_hover_text(crate::i18n::drawing_tool_label(lang, tool));
    let corner = resp.rect.max;
    let arrow_hit = Rect::from_min_max(corner - Vec2::splat(13.0), corner);
    let arrow_hovered = resp.hovered()
        && ui
            .ctx()
            .pointer_latest_pos()
            .is_some_and(|p| arrow_hit.contains(p));
    let arrow_col = if arrow_hovered || mgr.active_tool == tool {
        pal.accent
    } else {
        pal.rail_btn_idle_fg
    };
    ui.painter().add(Shape::convex_polygon(
        vec![
            corner + Vec2::new(-8.5, -2.5),
            corner + Vec2::new(-2.5, -8.5),
            corner + Vec2::new(-2.5, -2.5),
        ],
        arrow_col,
        Stroke::NONE,
    ));
    let on_arrow = resp.clicked() && resp.interact_pointer_pos().is_some_and(|p| arrow_hit.contains(p));
    if resp.clicked() && !on_arrow {
        mgr.select_tool(tool);
    }
    let popup_frame = egui::Frame::popup(ui.style())
        .fill(pal.window_fill)
        .stroke(Stroke::new(1.0, pal.chart_border))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(egui::Margin::same(5));
    egui::Popup::from_response(&resp)
        .open_memory((on_arrow || resp.secondary_clicked()).then_some(egui::SetOpenCommand::Toggle))
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .align(egui::RectAlign::RIGHT_START)
        .gap(6.0)
        .frame(popup_frame)
        .show(|ui| {
            // Fits the longest label ("Fibonacci Geri Çekilmesi") plus icon and star.
            ui.set_width(204.0);
            ui.spacing_mut().item_spacing = Vec2::new(4.0, 1.0);

            ui.horizontal(|ui| {
                ui.add_space(3.0);
                ui.label(
                    egui::RichText::new(crate::i18n::drawing_group_name(lang, group))
                        .size(10.5)
                        .strong()
                        .color(pal.muted_fg),
                );
            });
            ui.add_space(1.0);
            let sep_rect = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover()).0;
            ui.painter().rect_filled(sep_rect, 0.0, pal.chart_border);
            ui.add_space(2.0);

            let star_empty = egui::include_image!("../assets/icons/drawings/star.svg");
            let star_filled = egui::include_image!("../assets/icons/drawings/star_filled.svg");
            let gold = Color32::from_rgb(250, 204, 21);

            for &item in TOOL_GROUPS[group] {
                let selected = mgr.active_tool == item;
                let row_w = ui.available_width();
                let (row_rect, _) =
                    ui.allocate_exact_size(Vec2::new(row_w, 26.0), Sense::hover());
                let star_rect = Rect::from_center_size(
                    Pos2::new(row_rect.right() - 12.0, row_rect.center().y),
                    Vec2::splat(22.0),
                );
                let main_rect = Rect::from_min_max(
                    row_rect.min,
                    Pos2::new(star_rect.left() - 2.0, row_rect.max.y),
                );
                let main_resp = ui.interact(
                    main_rect,
                    ui.scope_id().with(("tool_item", group, item as usize)),
                    Sense::click(),
                );
                let star_resp = ui.interact(
                    star_rect,
                    ui.scope_id().with(("tool_star", group, item as usize)),
                    Sense::click(),
                );
                let hovered = main_resp.hovered() || star_resp.hovered();
                let bg = if selected {
                    pal.rail_btn_active_bg
                } else if hovered {
                    pal.rail_btn_hover_bg
                } else {
                    Color32::TRANSPARENT
                };
                ui.painter().rect_filled(row_rect, CornerRadius::same(5), bg);
                if selected {
                    let bar = Rect::from_min_max(
                        Pos2::new(row_rect.min.x + 2.0, row_rect.min.y + 4.0),
                        Pos2::new(row_rect.min.x + 5.0, row_rect.max.y - 4.0),
                    );
                    ui.painter().rect_filled(bar, CornerRadius::same(2), pal.accent);
                }
                let fg = if selected {
                    pal.rail_btn_active_fg
                } else if hovered {
                    pal.rail_btn_hover_fg
                } else {
                    pal.rail_btn_idle_fg
                };
                let icon_rect = Rect::from_center_size(
                    Pos2::new(row_rect.min.x + 17.0, row_rect.center().y),
                    Vec2::splat(16.0),
                );
                egui::Image::new(item.icon()).tint(fg).paint_at(ui, icon_rect);

                let label = crate::i18n::drawing_tool_label(lang, item);
                ui.painter().text(
                    Pos2::new(row_rect.min.x + 30.0, row_rect.center().y),
                    Align2::LEFT_CENTER,
                    label,
                    FontId::proportional(12.0),
                    fg,
                );

                let is_fav = favorite_tools.contains(&item);
                let star_col = if is_fav {
                    gold
                } else if star_resp.hovered() {
                    pal.rail_btn_hover_fg
                } else {
                    pal.muted_fg
                };
                egui::Image::new(if is_fav { star_filled.clone() } else { star_empty.clone() })
                    .tint(star_col)
                    .paint_at(ui, star_rect.shrink(4.0));
                if star_resp.clicked() {
                    if let Some(pos) = favorite_tools.iter().position(|t| *t == item) {
                        favorite_tools.remove(pos);
                    } else {
                        favorite_tools.push(item);
                    }
                }
                if main_resp.clicked() {
                    mgr.select_tool(item);
                    ui.close();
                }
            }
        });
}

/// Icon-only variant of the drawing toolbar, used only inside the
/// hover-expanded floating overlay (`src/app/chart_grid.rs`) -- same tools
/// and click behavior as the old always-docked rail, just floating instead.
#[allow(clippy::too_many_arguments)]
pub fn render_left_drawing_toolbar_expanded(
    ui: &mut egui::Ui,
    mgr: &mut DrawingManager,
    active_symbol: &str,
    active_tf: crate::protocol::Timeframe,
    theme: AppTheme,
    magnifier_enabled: &mut bool,
    magnifier_custom_tf: Option<crate::protocol::Timeframe>,
    magnifier_diameter: &mut f32,
    favorite_tools: &mut Vec<DrawingTool>,
    show_favorites_bar: &mut bool,
    lang: crate::i18n::Language,
) -> Option<LeftToolbarAction> {
    let pal = ThemePalette::for_theme(theme);
    let mut action = None;

    ui.vertical_centered(|ui| {
    ui.add_space(4.0);

    let cursor = DrawingTool::Cursor;
    if draw_tool_button(ui, mgr.active_tool == cursor, &pal, cursor.icon())
        .on_hover_text(crate::i18n::drawing_tool_label(lang, cursor))
        .clicked()
    {
        mgr.select_tool(cursor);
    }
    ui.add_space(2.0);

    for group in 0..TOOL_GROUPS.len() {
        draw_group_button(ui, mgr, group, favorite_tools, &pal, lang);
        ui.add_space(2.0);
    }

    ui.separator();
    ui.add_space(2.0);

    let lock_icon = if mgr.lock_tool {
        egui::include_image!("../assets/icons/drawings/lock.svg")
    } else {
        egui::include_image!("../assets/icons/drawings/unlock.svg")
    };
    let lock_resp = draw_tool_button(ui, mgr.lock_tool, &pal, lock_icon)
        .on_hover_text(crate::i18n::drawing_lock_tool_hover(lang));
    if lock_resp.clicked() {
        mgr.lock_tool = !mgr.lock_tool;
    }
    ui.add_space(2.0);

    let magnet_icon = egui::include_image!("../assets/icons/drawings/magnet.svg");
    let magnet_resp = draw_tool_button(ui, mgr.magnet_mode, &pal, magnet_icon)
    .on_hover_text(crate::i18n::drawing_magnet_hover(lang, mgr.magnet_mode));
    if magnet_resp.clicked() {
        mgr.magnet_mode = !mgr.magnet_mode;
    }
    ui.add_space(2.0);

    let eye_icon = if mgr.show_drawings {
        egui::include_image!("../assets/icons/drawings/eye.svg")
    } else {
        egui::include_image!("../assets/icons/drawings/eye_off.svg")
    };
    let vis_resp = draw_tool_button(ui, !mgr.show_drawings, &pal, eye_icon)
    .on_hover_text(crate::i18n::drawing_toggle_all_hover(lang, mgr.show_drawings));
    if vis_resp.clicked() {
        mgr.show_drawings = !mgr.show_drawings;
    }
    ui.add_space(2.0);

    let mag_tip = format!(
        "{}\n{}",
        crate::i18n::drawing_magnifier_hover(lang, *magnifier_enabled),
        lang.pick([
            "Left + Right-click on chart: toggle on/off\nRight-click icon: timeframe & size  |  Ctrl+Scroll: resize",
            "Grafikte Sol + Sağ tık: aç/kapat\nSimgeye sağ tık: zaman dilimi & boyut  |  Ctrl+Tekerlek: boyutlandır",
            "Links- + Rechtsklick im Chart: ein/aus\nRechtsklick auf Symbol: Zeitrahmen & Größe  |  Strg+Mausrad: Größe ändern",
            "Clic gauche + droit sur le graphique : activer/désactiver\nClic droit sur l'icône : unité de temps et taille  |  Ctrl+Molette : redimensionner",
            "Clic izquierdo + derecho en el gráfico: activar/desactivar\nClic derecho en el icono: marco temporal y tamaño  |  Ctrl+Rueda: redimensionar",
            "Clic sinistro + destro sul grafico: attiva/disattiva\nClic destro sull'icona: timeframe e dimensione  |  Ctrl+Rotellina: ridimensiona",
            "Clique esquerdo + direito no gráfico: ligar/desligar\nClique direito no ícone: período e tamanho  |  Ctrl+Rolagem: redimensionar",
            "चार्ट पर बायाँ + दायाँ क्लिक: चालू/बंद\nआइकन पर दायाँ क्लिक: टाइमफ़्रेम और आकार | Ctrl+स्क्रॉल: आकार बदलें",
            "Левый + правый щелчок на графике: вкл./выкл.\nПравый щелчок по значку: таймфрейм и размер | Ctrl+колесо: изменить размер",
            "چارٹ پر بایاں + دایاں کلک: آن/آف\nآئیکن پر دایاں کلک: ٹائم فریم اور سائز | Ctrl+اسکرول: سائز تبدیل کریں",
        ])
    );
    let mag_icon = egui::include_image!("../assets/icons/drawings/magnifier.svg");
    let mag_resp = draw_tool_button(ui, *magnifier_enabled, &pal, mag_icon).on_hover_text(mag_tip);
    if mag_resp.clicked() {
        *magnifier_enabled = !*magnifier_enabled;
    }
    mag_resp.context_menu(|ui| {
        let auto_lbl = lang.pick([
            "Auto (1 step lower)",
            "Otomatik (1 alt periyot)",
            "Auto (1 Stufe tiefer)",
            "Auto (1 cran en dessous)",
            "Auto (1 nivel inferior)",
            "Auto (1 livello inferiore)",
            "Auto (1 nível abaixo)",
            "स्वचालित (1 स्तर नीचे)",
            "Авто (на 1 шаг ниже)",
            "خودکار (1 درجہ نیچے)",
        ]);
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
                    .selectable_label(magnifier_custom_tf == Some(tf), tf.short_label())
                    .clicked()
                {
                    *magnifier_enabled = true;
                    action = Some(LeftToolbarAction::SetMagnifierTimeframe(Some(tf)));
                    ui.close();
                }
            }
        }
        ui.separator();
        let size_lbl = lang.pick([
            "Diameter", "Çap", "Durchmesser", "Diamètre", "Diámetro", "Diametro", "Diâmetro",
            "व्यास",
            "Диаметр",
            "قطر",
        ]);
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
            let trash_icon = egui::include_image!("../assets/icons/drawings/trash.svg");
            draw_tool_button(ui, false, &pal, trash_icon)
        })
        .inner
        .on_hover_text(del_tip);
    if del_resp.clicked() {
        action = Some(LeftToolbarAction::DeleteSelectedOrClear);
    }
    });

    ui.with_layout(egui::Layout::bottom_up(egui::Align::Center), |ui| {
        ui.add_space(4.0);
        let fav_icon = if *show_favorites_bar {
            egui::include_image!("../assets/icons/drawings/star_filled.svg")
        } else {
            egui::include_image!("../assets/icons/drawings/star.svg")
        };
        let fav_tip = lang.pick(if *show_favorites_bar {
            [
                "Hide Favorites Toolbar",
                "Favori Araç Çubuğunu Gizle",
                "Favoritenleiste ausblenden",
                "Masquer la barre des favoris",
                "Ocultar barra de favoritos",
                "Nascondi barra preferiti",
                "Ocultar barra de favoritos",
                "पसंदीदा टूलबार छिपाएँ",
                "Скрыть панель избранного",
                "پسندیدہ ٹول بار چھپائیں",
            ]
        } else {
            [
                "Show Favorites Toolbar",
                "Favori Araç Çubuğunu Göster",
                "Favoritenleiste anzeigen",
                "Afficher la barre des favoris",
                "Mostrar barra de favoritos",
                "Mostra barra preferiti",
                "Mostrar barra de favoritos",
                "पसंदीदा टूलबार दिखाएँ",
                "Показать панель избранного",
                "پسندیدہ ٹول بار دکھائیں",
            ]
        });
        if draw_tool_button(ui, *show_favorites_bar, &pal, fav_icon)
            .on_hover_text(fav_tip)
            .clicked()
        {
            *show_favorites_bar = !*show_favorites_bar;
        }
    });

    action
}

/// Draggable floating Favorites drawing toolbar (horizontal by default, switchable to vertical).
pub fn render_favorites_floating_bar(
    ctx: &egui::Context,
    mgr: &mut DrawingManager,
    favorite_tools: &[DrawingTool],
    vertical: &mut bool,
    theme: AppTheme,
    lang: crate::i18n::Language,
) -> Option<DrawingTool> {
    let pal = ThemePalette::for_theme(theme);
    let mut picked: Option<DrawingTool> = None;
    let frame = egui::Frame::popup(&ctx.global_style())
        .fill(pal.window_fill)
        .stroke(Stroke::new(1.0, pal.chart_border))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(egui::Margin::same(5));

    egui::Area::new(egui::Id::unique("favorites_floating_bar"))
        .order(egui::Order::Middle)
        .default_pos(Pos2::new(64.0, 76.0))
        .movable(true)
        .show(ctx, |ui| {
            frame.show(ui, |ui| {
                let is_vertical = *vertical;
                let mut render_controls = |ui: &mut egui::Ui, picked: &mut Option<DrawingTool>| {
                    // Drag grip indicator
                    if is_vertical {
                        let (grip_rect, _) =
                            ui.allocate_exact_size(Vec2::new(30.0, 10.0), Sense::hover());
                        for col in [-5.0_f32, 0.0, 5.0] {
                            ui.painter().circle_filled(
                                grip_rect.center() + Vec2::new(col, -2.0),
                                1.2,
                                pal.muted_fg,
                            );
                            ui.painter().circle_filled(
                                grip_rect.center() + Vec2::new(col, 2.0),
                                1.2,
                                pal.muted_fg,
                            );
                        }
                    } else {
                        let (grip_rect, _) =
                            ui.allocate_exact_size(Vec2::new(10.0, 26.0), Sense::hover());
                        for row in [-5.0_f32, 0.0, 5.0] {
                            ui.painter().circle_filled(
                                grip_rect.center() + Vec2::new(-2.0, row),
                                1.2,
                                pal.muted_fg,
                            );
                            ui.painter().circle_filled(
                                grip_rect.center() + Vec2::new(2.0, row),
                                1.2,
                                pal.muted_fg,
                            );
                        }
                    }

                    // Orientation toggle (Horizontal <-> Vertical)
                    let orient_icon = if *vertical {
                        crate::ui_icons::UiIcon::ArrowsHorizontal
                    } else {
                        crate::ui_icons::UiIcon::ArrowsVertical
                    };
                    let orient_tip = lang.pick([
                        "Toggle Horizontal / Vertical",
                        "Yatay / Dikey Değiştir",
                        "Horizontal / Vertikal wechseln",
                        "Basculer horizontal / vertical",
                        "Alternar horizontal / vertical",
                        "Alterna orizzontale / verticale",
                        "Alternar horizontal / vertical",
                        "क्षैतिज / लंबवत बदलें",
                        "Горизонтально / вертикально",
                        "افقی / عمودی تبدیل کریں",
                    ]);
                    let orient_btn = egui::Button::image(crate::ui_icons::svg_image(
                        orient_icon,
                        13.0,
                        pal.muted_fg,
                    ))
                    .frame(false);
                    let orient_size = if is_vertical { [30.0, 20.0] } else { [22.0, 26.0] };
                    if ui.add_sized(orient_size, orient_btn).on_hover_text(orient_tip).clicked() {
                        *vertical = !*vertical;
                    }

                    if favorite_tools.is_empty() {
                        let empty_txt = lang.pick([
                            "Star tools in groups",
                            "Gruplardan araç yıldızla",
                            "Tools in Gruppen mit Stern markieren",
                            "Ajoutez des outils avec l'étoile",
                            "Marque herramientas con la estrella",
                            "Aggiungi strumenti con la stella",
                            "Marque ferramentas com a estrela",
                            "समूहों में टूल पर तारा लगाएँ",
                            "Отметьте инструменты звёздочкой в группах",
                            "گروپس میں ٹولز پر ستارہ لگائیں",
                        ]);
                        ui.horizontal(|ui| {
                            crate::ui_icons::icon(
                                ui,
                                crate::ui_icons::UiIcon::StarFilled,
                                12.0,
                                pal.muted_fg,
                            );
                            ui.label(egui::RichText::new(empty_txt).size(11.5).color(pal.muted_fg));
                        });
                    } else {
                        for &tool in favorite_tools {
                            let active = mgr.active_tool == tool;
                            let size = Vec2::splat(30.0);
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
                            egui::Image::new(tool.icon()).tint(fg).paint_at(ui, rect.shrink(5.0));
                            if resp
                                .on_hover_text(crate::i18n::drawing_tool_label(lang, tool))
                                .clicked()
                            {
                                mgr.select_tool(tool);
                                *picked = Some(tool);
                            }
                        }
                    }
                };

                if is_vertical {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::splat(3.0);
                        if !favorite_tools.is_empty() {
                            ui.set_max_width(30.0);
                        }
                        render_controls(ui, &mut picked);
                    });
                } else {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::splat(3.0);
                        render_controls(ui, &mut picked);
                    });
                }
            });
        });
    picked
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

    /// Time of the candle slot under `x`, whatever the pointer's height.
    pub fn x_to_candle_time(&self, x: f32) -> i64 {
        let spacing = self.bar_spacing.max(0.1);
        let idx = (self.right_idx_f + 0.5 - (self.plot_rect.max.x - x) / spacing).round();
        self.x_to_time(self.plot_rect.max.x - (self.right_idx_f + 0.5 - idx) * spacing)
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

pub(crate) fn freehand_geometry(tool: DrawingTool, points: Vec<ChartPoint>) -> DrawingGeometry {
    if tool == DrawingTool::Highlighter {
        DrawingGeometry::Highlighter { points }
    } else {
        DrawingGeometry::Brush { points }
    }
}

pub const FIB_EXTENSION_LEVELS:[f64; 9] =
    [0.0, 0.382, 0.5, 0.618, 1.0, 1.272, 1.618, 2.0, 2.618];

/// Horizontal span of the extension levels: starts at the third anchor and is as
/// wide as the trend leg (never narrower than 60px).
fn fib_extension_x_range(
    xf: &ChartTransform<'_>,
    p1: ChartPoint,
    p2: ChartPoint,
    p3: ChartPoint,
) -> (f32, f32) {
    let x0 = xf.time_to_x(p3.time);
    let width = (xf.time_to_x(p2.time) - xf.time_to_x(p1.time)).abs().max(60.0);
    (x0, x0 + width)
}

/// The line through `a` and `b`, long enough to cross the whole of `rect` even
/// when both anchors are off screen. The painter's clip trims the excess.
fn extended_segment(a: Pos2, b: Pos2, rect: Rect) -> [Pos2; 2] {
    let dir = (b - a).normalized();
    let reach = a.distance(rect.center()) + rect.width() + rect.height();
    [a - dir * reach, a + dir * reach]
}

fn ellipse_points(r: Rect) -> Vec<Pos2> {
    (0..64)
        .map(|i| {
            let t = i as f32 / 64.0 * std::f32::consts::TAU;
            r.center() + Vec2::new(t.cos() * r.width() * 0.5, t.sin() * r.height() * 0.5)
        })
        .collect()
}

// shortcut: width estimated from the char count; measure the galley if wide glyphs miss.
fn text_note_rect(anchor: Pos2, text: &str) -> Rect {
    let w = text.chars().count().max(1) as f32 * 7.5;
    Rect::from_min_max(
        anchor + Vec2::new(-6.0, -10.0),
        anchor + Vec2::new(12.0 + w, 10.0),
    )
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
            extra_mode,
            extra_entries,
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
                if *extra_mode == SetupExtraMode::MultipleTps {
                    for (idx, (px, _)) in extra_tps.iter().enumerate() {
                        if (pos.y - xf.price_to_y(*px)).abs() <= SETUP_LINE_R {
                            return Some((d.id, DrawingHandle::ExtraTp(idx)));
                        }
                    }
                }
                if *extra_mode == SetupExtraMode::ClusterEntry {
                    for (idx, (px, _)) in extra_entries.iter().enumerate() {
                        if (pos.y - xf.price_to_y(*px)).abs() <= SETUP_LINE_R {
                            return Some((d.id, DrawingHandle::ExtraEntry(idx)));
                        }
                    }
                }
                if pos.x <= x1 + LINE_R {
                    let mut y_min = y_e.min(y_sl).min(y_tp);
                    let mut y_max = y_e.max(y_sl).max(y_tp);
                    if *extra_mode == SetupExtraMode::MultipleTps {
                        for (px, _) in extra_tps {
                            let yx = xf.price_to_y(*px);
                            y_min = y_min.min(yx);
                            y_max = y_max.max(yx);
                        }
                    }
                    if pos.y >= y_min - LINE_R && pos.y <= y_max + LINE_R {
                        return Some((d.id, DrawingHandle::Body));
                    }
                }
            }
            continue;
        }
        // A widened highlighter is grabbable across its whole stroke.
        let tol = match d.geometry {
            DrawingGeometry::Highlighter { .. } => LINE_R.max(d.style.line_width * 0.5 + 1.0),
            _ => LINE_R,
        };
        if hits_drawing_body(pos, &d.geometry, xf, tol) {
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
        DrawingGeometry::TrendLine { .. }
        | DrawingGeometry::Ray { .. }
        | DrawingGeometry::ExtendedLine { .. }
        | DrawingGeometry::HorizontalRay { .. }
        | DrawingGeometry::CrossLine { .. }
        | DrawingGeometry::FibRetracement { .. }
        | DrawingGeometry::FibExtension { .. }
        | DrawingGeometry::PriceRange { .. }
        | DrawingGeometry::Ellipse { .. }
        | DrawingGeometry::Triangle { .. }
        | DrawingGeometry::ArrowLine { .. }
        | DrawingGeometry::TextNote { .. }
        | DrawingGeometry::Callout { .. } => [
            DrawingHandle::Point1,
            DrawingHandle::Point2,
            DrawingHandle::Point3,
        ]
        .into_iter()
        .zip(geom.anchors())
        .map(|(h, p)| (h, xf.chart_point_to_pos(p)))
        .collect(),
        DrawingGeometry::Rectangle { p1, p2 } => {
            let a = xf.chart_point_to_pos(*p1);
            let b = xf.chart_point_to_pos(*p2);
            let x = [a.x.midpoint(b.x), a.x, b.x];
            let y = [a.y.midpoint(b.y), a.y, b.y];
            // Corners first so they win over midpoints on tiny boxes.
            [(1, 1), (2, 2), (2, 1), (1, 2), (0, 1), (0, 2), (1, 0), (2, 0)]
                .into_iter()
                .map(|(t, p)| {
                    let pos = Pos2::new(x[usize::from(t)], y[usize::from(p)]);
                    (DrawingHandle::Box(t, p), pos)
                })
                .collect()
        }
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
            extra_mode,
            extra_entries,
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
            if *extra_mode == SetupExtraMode::MultipleTps {
                for (idx, (px, _)) in extra_tps.iter().enumerate() {
                    handles.push((
                        DrawingHandle::ExtraTp(idx),
                        xf.chart_point_to_pos(ChartPoint {
                            time: *entry_time,
                            price: *px,
                        }),
                    ));
                }
            }
            if *extra_mode == SetupExtraMode::ClusterEntry {
                for (idx, (px, _)) in extra_entries.iter().enumerate() {
                    handles.push((
                        DrawingHandle::ExtraEntry(idx),
                        xf.chart_point_to_pos(ChartPoint {
                            time: *entry_time,
                            price: *px,
                        }),
                    ));
                }
            }
            handles
        }
        DrawingGeometry::HorizontalLine { .. }
        | DrawingGeometry::VerticalLine { .. }
        | DrawingGeometry::Brush { .. }
        | DrawingGeometry::Highlighter { .. } => Vec::new(),
    }
}

fn hits_polyline(pos: Pos2, points: &[ChartPoint], xf: &ChartTransform<'_>, tol: f32) -> bool {
    points.windows(2).any(|w| {
        dist_point_to_segment(pos, xf.chart_point_to_pos(w[0]), xf.chart_point_to_pos(w[1])) <= tol
    })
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
        DrawingGeometry::ExtendedLine { p1, p2 } => {
            let [a, b] = extended_segment(
                xf.chart_point_to_pos(*p1),
                xf.chart_point_to_pos(*p2),
                xf.plot_rect,
            );
            dist_point_to_segment(pos, a, b) <= tol
        }
        DrawingGeometry::ArrowLine { p1, p2 } => {
            dist_point_to_segment(pos, xf.chart_point_to_pos(*p1), xf.chart_point_to_pos(*p2)) <= tol
        }
        DrawingGeometry::HorizontalRay { p } => {
            let a = xf.chart_point_to_pos(*p);
            pos.x >= a.x - tol && (pos.y - a.y).abs() <= tol
        }
        DrawingGeometry::CrossLine { p } => {
            let a = xf.chart_point_to_pos(*p);
            (pos.x - a.x).abs() <= tol || (pos.y - a.y).abs() <= tol
        }
        DrawingGeometry::FibExtension { p1, p2, p3 } => {
            let [a, b, c] = [*p1, *p2, *p3].map(|p| xf.chart_point_to_pos(p));
            let (x0, x1) = fib_extension_x_range(xf, *p1, *p2, *p3);
            let on_level = pos.x >= x0 - tol
                && pos.x <= x1 + tol
                && FIB_EXTENSION_LEVELS.iter().any(|lvl| {
                    let y = xf.price_to_y(p3.price + (p2.price - p1.price) * lvl);
                    (pos.y - y).abs() <= tol
                });
            on_level
                || dist_point_to_segment(pos, a, b) <= tol
                || dist_point_to_segment(pos, b, c) <= tol
        }
        DrawingGeometry::PriceRange { p1, p2 } => {
            let r = Rect::from_two_pos(xf.chart_point_to_pos(*p1), xf.chart_point_to_pos(*p2));
            r.expand(tol * 0.5).contains(pos)
        }
        DrawingGeometry::Ellipse { p1, p2 } => {
            let r = Rect::from_two_pos(xf.chart_point_to_pos(*p1), xf.chart_point_to_pos(*p2));
            let d = pos - r.center();
            let rx = r.width() * 0.5 + tol * 0.5;
            let ry = r.height() * 0.5 + tol * 0.5;
            (d.x / rx).powi(2) + (d.y / ry).powi(2) <= 1.0
        }
        DrawingGeometry::Triangle { p1, p2, p3 } => {
            let [a, b, c] = [*p1, *p2, *p3].map(|p| xf.chart_point_to_pos(p));
            let side = |u: Pos2, v: Pos2| (v.x - u.x) * (pos.y - u.y) - (v.y - u.y) * (pos.x - u.x);
            let s = [side(a, b), side(b, c), side(c, a)];
            // A collinear triangle has no inside; only its edges are grabbable.
            let area = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
            let inside = area.abs() > 1.0 && (s.iter().all(|v| *v >= 0.0) || s.iter().all(|v| *v <= 0.0));
            inside
                || [(a, b), (b, c), (c, a)]
                    .iter()
                    .any(|(u, v)| dist_point_to_segment(pos, *u, *v) <= tol)
        }
        DrawingGeometry::TextNote { p, text } => {
            text_note_rect(xf.chart_point_to_pos(*p), text).contains(pos)
        }
        DrawingGeometry::Brush { points } => hits_polyline(pos, points, xf, tol),
        DrawingGeometry::Highlighter { points } => {
            hits_polyline(pos, points, xf, tol)
        }
        DrawingGeometry::Callout { p1, p2, text } => {
            let a = xf.chart_point_to_pos(*p1);
            let r = text_note_rect(xf.chart_point_to_pos(*p2), text);
            r.contains(pos) || dist_point_to_segment(pos, a, r.clamp(a)) <= tol
        }
        DrawingGeometry::TradeSetup {
            entry_time,
            end_time,
            entry_price,
            sl_price,
            tp_price,
            extra_tps,
            extra_mode,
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
            if *extra_mode == SetupExtraMode::MultipleTps {
                for (px, _) in extra_tps {
                    let yx = xf.price_to_y(*px);
                    y_min = y_min.min(yx);
                    y_max = y_max.max(yx);
                }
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

    if let (
        DrawingHandle::Box(t, p),
        DrawingGeometry::Rectangle { p1, p2 },
        DrawingGeometry::Rectangle { p1: o1, p2: o2 },
    ) = (handle, &mut *geom, original)
    {
        (*p1, *p2) = (*o1, *o2);
        match t {
            1 => p1.time = current.time,
            2 => p2.time = current.time,
            _ => {}
        }
        match p {
            1 => p1.price = current.price,
            2 => p2.price = current.price,
            _ => {}
        }
        return;
    }

    let original_anchors = original.anchors();
    if !original_anchors.is_empty() {
        for (i, (p, o)) in geom.anchors_mut().into_iter().zip(original_anchors).enumerate() {
            match (handle, i) {
                (DrawingHandle::Body, _) => *p = shift(o),
                (DrawingHandle::Point1, 0)
                | (DrawingHandle::Point2, 1)
                | (DrawingHandle::Point3, 2) => *p = current,
                _ => {}
            }
        }
        return;
    }

    match (geom, original) {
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
            DrawingHandle::Point4 | DrawingHandle::ExtraTp(_) | DrawingHandle::ExtraEntry(_) | DrawingHandle::Box(..) => {}
        },
        (DrawingGeometry::HorizontalLine { price }, DrawingGeometry::HorizontalLine { price: op }) => {
            *price = (*op + dp).max(1e-8);
        }
        (DrawingGeometry::VerticalLine { time }, DrawingGeometry::VerticalLine { time: ot }) => {
            *time = *ot + dt;
        }
        (DrawingGeometry::Brush { points }, DrawingGeometry::Brush { points: orig_pts })
        | (
            DrawingGeometry::Highlighter { points },
            DrawingGeometry::Highlighter { points: orig_pts },
        ) => {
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
                extra_entries,
                ..
            },
            DrawingGeometry::TradeSetup {
                entry_time: ot,
                end_time: oend,
                entry_price: oe,
                sl_price: osl,
                tp_price: otp,
                extra_tps: oextra,
                extra_entries: oentries,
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
                for ((px, _), (opx, _)) in extra_entries.iter_mut().zip(oentries.iter()) {
                    *px = (*opx + dp).max(1e-8);
                }
            }
            DrawingHandle::Point1 => {
                *entry_time = if *oend > *ot {
                    (*ot + dt).min(*oend - 60)
                } else {
                    *ot + dt
                };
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
            DrawingHandle::ExtraEntry(idx) => {
                let lo = entry_price.min(*sl_price);
                let hi = entry_price.max(*sl_price);
                if let Some((px, _)) = extra_entries.get_mut(idx) {
                    *px = current.price.clamp(lo, hi).max(1e-8);
                }
            }
            DrawingHandle::Box(..) => {}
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
            // Keep runs joined so a wide translucent stroke doesn't darken at every joint.
            let r = (r - stroke.width * 0.5).max(0.0);
            let mut run: Vec<Pos2> = Vec::new();
            for w in pts.windows(2) {
                let Some([a, b]) = clip_segment_to_circle(w[0], w[1], c, r) else {
                    continue;
                };
                if run.last().is_some_and(|last| last.distance(a) > 0.5) {
                    self.painter.line(std::mem::take(&mut run), stroke);
                }
                if run.is_empty() {
                    run.push(a);
                }
                run.push(b);
            }
            if run.len() >= 2 {
                self.painter.line(run, stroke);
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

    fn styled_line_segment(&self, pts: [Pos2; 2], stroke: Stroke, style: crate::theme::LineStyle) {
        use crate::theme::LineStyle;
        if style == LineStyle::Solid {
            self.line_segment(pts, stroke);
            return;
        }
        let [a, b] = match self.clip {
            Some((c, r)) => match clip_segment_to_circle(pts[0], pts[1], c, r) {
                Some(seg) => seg,
                None => return,
            },
            None => pts,
        };
        let delta = b - a;
        let len = delta.length();
        if len < 1e-3 {
            return;
        }
        let dir = delta / len;
        match style {
            LineStyle::Solid => {
                self.painter.line_segment([a, b], stroke);
            }
            LineStyle::Dashed => {
                let dash = 7.0_f32;
                let gap = 5.0_f32;
                let mut t = 0.0_f32;
                while t < len {
                    let end = (t + dash).min(len);
                    self.painter.line_segment([a + dir * t, a + dir * end], stroke);
                    t += dash + gap;
                }
            }
            LineStyle::Dotted => {
                let step = 5.0_f32;
                let rad = (stroke.width * 0.55).max(1.0);
                let mut t = 0.0_f32;
                while t <= len {
                    self.painter.circle_filled(a + dir * t, rad, stroke.color);
                    t += step;
                }
            }
        }
    }

    fn styled_line(&self, pts: Vec<Pos2>, stroke: Stroke, style: crate::theme::LineStyle) {
        if style == crate::theme::LineStyle::Solid {
            self.line(pts, stroke);
            return;
        }
        for w in pts.windows(2) {
            self.styled_line_segment([w[0], w[1]], stroke, style);
        }
    }

    fn styled_rect_stroke(
        &self,
        rect: Rect,
        cr: impl Into<CornerRadius>,
        stroke: Stroke,
        kind: egui::StrokeKind,
        style: crate::theme::LineStyle,
    ) {
        if style == crate::theme::LineStyle::Solid {
            self.rect_stroke(rect, cr, stroke, kind);
        } else {
            self.styled_line_segment([rect.left_top(), rect.right_top()], stroke, style);
            self.styled_line_segment([rect.right_top(), rect.right_bottom()], stroke, style);
            self.styled_line_segment([rect.right_bottom(), rect.left_bottom()], stroke, style);
            self.styled_line_segment([rect.left_bottom(), rect.left_top()], stroke, style);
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

/// Optional account/symbol context used to render dollar risk/reward on `TradeSetup` drawings.
#[derive(Debug, Clone, Copy, Default)]
pub struct TradeSetupDisplaySpec {
    pub account_equity: f64,
    pub tick_value: f64,
    pub tick_size: f64,
    pub volume_min: f64,
    pub volume_max: f64,
    pub volume_step: f64,
    pub hide_sensitive: bool,
    pub server_offset: i64,
}

#[allow(clippy::too_many_arguments)]
pub fn drawing_intersects_rect(
    geom: &DrawingGeometry,
    xf: &ChartTransform<'_>,
    rect: Rect,
) -> bool {
    match geom {
        DrawingGeometry::HorizontalLine { price } => {
            let y = xf.price_to_y(*price);
            y >= rect.top() && y <= rect.bottom()
        }
        DrawingGeometry::VerticalLine { time } => {
            let x = xf.time_to_x(*time);
            x >= rect.left() && x <= rect.right()
        }
        DrawingGeometry::HorizontalRay { p } => {
            let pos = xf.chart_point_to_pos(*p);
            pos.y >= rect.top() && pos.y <= rect.bottom() && pos.x <= rect.right()
        }
        DrawingGeometry::CrossLine { p } => {
            let pos = xf.chart_point_to_pos(*p);
            (pos.y >= rect.top() && pos.y <= rect.bottom())
                || (pos.x >= rect.left() && pos.x <= rect.right())
        }
        DrawingGeometry::TradeSetup {
            entry_time,
            end_time,
            entry_price,
            sl_price,
            tp_price,
            ..
        } => {
            let x0 = xf.time_to_x(*entry_time);
            let x1 = xf
                .time_to_x(trade_setup_end_time(*entry_time, *end_time, xf))
                .max(x0 + 28.0);
            let y_min = xf.price_to_y(*entry_price).min(xf.price_to_y(*sl_price)).min(xf.price_to_y(*tp_price));
            let y_max = xf.price_to_y(*entry_price).max(xf.price_to_y(*sl_price)).max(xf.price_to_y(*tp_price));
            Rect::from_min_max(Pos2::new(x0, y_min), Pos2::new(x1, y_max)).intersects(rect)
        }
        DrawingGeometry::Brush { points } | DrawingGeometry::Highlighter { points } => {
            points.iter().any(|pt| rect.contains(xf.chart_point_to_pos(*pt)))
        }
        _ => {
            let anchors = geom.anchors();
            if anchors.is_empty() {
                return false;
            }
            let mut min_x = f32::INFINITY;
            let mut max_x = f32::NEG_INFINITY;
            let mut min_y = f32::INFINITY;
            let mut max_y = f32::NEG_INFINITY;
            for pt in anchors {
                let p = xf.chart_point_to_pos(pt);
                if rect.contains(p) {
                    return true;
                }
                min_x = min_x.min(p.x);
                max_x = max_x.max(p.x);
                min_y = min_y.min(p.y);
                max_y = max_y.max(p.y);
            }
            Rect::from_min_max(Pos2::new(min_x, min_y), Pos2::new(max_x, max_y)).intersects(rect)
        }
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
    setup_spec: Option<TradeSetupDisplaySpec>,
) {
    let cp = CirclePainter {
        painter: plot_painter,
        clip: None,
    };
    render_all_drawings_impl(
        &cp,
        full_painter,
        full_rect,
        mgr,
        symbol,
        digits,
        xf,
        theme,
        true,
        setup_spec,
    );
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
    render_all_drawings_impl(
        &cp,
        painter,
        lens_rect,
        mgr,
        symbol,
        digits,
        xf,
        theme,
        false,
        None,
    );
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
    setup_spec: Option<TradeSetupDisplaySpec>,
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
            if !mgr.is_drawing_visible(symbol, d) || !d.visibility.matches(xf.timeframe) {
                continue;
            }
            let selected = mgr.is_selected(d.id);
            render_geometry(
                plot_painter,
                full_painter,
                full_rect,
                &d.geometry,
                adapt_color(d.color),
                d.style,
                selected,
                digits,
                xf,
                &pal,
                show_axis_badges,
                setup_spec,
            );
        }
    }

    if let Some(pending) = &mgr.pending {
        let (geom, tool) = match pending {
            PendingDrawing::TwoPoint { tool, p1, p2, .. } => {
                (build_geometry(*tool, *p1, *p2, *p2), *tool)
            }
            PendingDrawing::ThreePoint { tool, p1, p2, p3, .. } => {
                (build_geometry(*tool, *p1, *p2, *p3), *tool)
            }
            PendingDrawing::Brush { tool, points } => {
                (Some(freehand_geometry(*tool, points.clone())), *tool)
            }
        };
        if let Some(g) = geom {
            let look = mgr.new_drawing(0, tool, g);
            render_geometry(
                plot_painter,
                full_painter,
                full_rect,
                &look.geometry,
                adapt_color(look.color),
                look.style,
                !matches!(tool, DrawingTool::Brush | DrawingTool::Highlighter),
                digits,
                xf,
                &pal,
                show_axis_badges,
                setup_spec,
            );
        }
    }

    if let Some(m) = &mgr.measure {
        render_measure_overlay(plot_painter, m, digits, xf, &pal);
    }
}

fn price_axis_badge(
    painter: &egui::Painter,
    full_rect: Rect,
    xf: &ChartTransform<'_>,
    price: f64,
    color: Color32,
    digits: usize,
) {
    let y = xf.price_to_y(price);
    let badge = Rect::from_min_max(
        Pos2::new(xf.plot_rect.max.x + 2.0, y - 8.0),
        Pos2::new(full_rect.max.x - 2.0, y + 8.0),
    );
    painter.rect_filled(badge, CornerRadius::same(3), color);
    painter.text(
        badge.center(),
        Align2::CENTER_CENTER,
        format!("{price:.digits$}"),
        FontId::monospace(9.5),
        contrast_text(color),
    );
}

fn draw_arrow(
    painter: &CirclePainter<'_>,
    a: Pos2,
    b: Pos2,
    stroke: Stroke,
    style: crate::theme::LineStyle,
) {
    painter.styled_line_segment([a, b], stroke, style);
    let dir = (b - a).normalized();
    let back = b - dir * 10.0;
    painter.line_segment([b, back + dir.rot90() * 5.0], stroke);
    painter.line_segment([b, back - dir.rot90() * 5.0], stroke);
}

#[allow(clippy::too_many_arguments)]
fn render_geometry(
    plot_painter: &CirclePainter<'_>,
    full_painter: &egui::Painter,
    full_rect: Rect,
    geom: &DrawingGeometry,
    color: Color32,
    style: DrawingStyle,
    selected: bool,
    digits: usize,
    xf: &ChartTransform<'_>,
    pal: &ThemePalette,
    show_axis_badges: bool,
    setup_spec: Option<TradeSetupDisplaySpec>,
) {
    // Selection is shown by the handle dots only, never by a thicker line.
    let width = style.line_width.clamp(0.5, 24.0);
    let stroke = Stroke::new(width, color);
    let ls = style.line_style;
    let fa = style.fill_alpha;

    match geom {
        DrawingGeometry::TrendLine { p1, p2 } => {
            plot_painter.styled_line_segment([xf.chart_point_to_pos(*p1), xf.chart_point_to_pos(*p2)], stroke, ls);
        }
        DrawingGeometry::Ray { p1, p2 } => {
            let a = xf.chart_point_to_pos(*p1);
            let b = extend_ray_to_rect(a, xf.chart_point_to_pos(*p2), xf.plot_rect);
            plot_painter.styled_line_segment([a, b], stroke, ls);
        }
        DrawingGeometry::HorizontalLine { price } => {
            let y = xf.price_to_y(*price);
            if y >= xf.plot_rect.min.y && y <= xf.plot_rect.max.y {
                plot_painter.styled_line_segment(
                    [Pos2::new(xf.plot_rect.min.x, y), Pos2::new(xf.plot_rect.max.x, y)],
                    stroke,
                    ls,
                );
                if show_axis_badges {
                    price_axis_badge(full_painter, full_rect, xf, *price, color, digits);
                }
            }
        }
        DrawingGeometry::HorizontalRay { p } => {
            let a = xf.chart_point_to_pos(*p);
            if a.y >= xf.plot_rect.min.y && a.y <= xf.plot_rect.max.y && a.x < xf.plot_rect.max.x {
                plot_painter.styled_line_segment(
                    [
                        Pos2::new(a.x.max(xf.plot_rect.min.x), a.y),
                        Pos2::new(xf.plot_rect.max.x, a.y),
                    ],
                    stroke,
                    ls,
                );
                if show_axis_badges {
                    price_axis_badge(full_painter, full_rect, xf, p.price, color, digits);
                }
            }
        }
        DrawingGeometry::CrossLine { p } => {
            for part in [
                DrawingGeometry::HorizontalLine { price: p.price },
                DrawingGeometry::VerticalLine { time: p.time },
            ] {
                render_geometry(
                    plot_painter,
                    full_painter,
                    full_rect,
                    &part,
                    color,
                    style,
                    selected,
                    digits,
                    xf,
                    pal,
                    show_axis_badges,
                    setup_spec,
                );
            }
        }
        DrawingGeometry::ExtendedLine { p1, p2 } => {
            plot_painter.styled_line_segment(
                extended_segment(
                    xf.chart_point_to_pos(*p1),
                    xf.chart_point_to_pos(*p2),
                    xf.plot_rect,
                ),
                stroke,
                ls,
            );
        }
        DrawingGeometry::ArrowLine { p1, p2 } => {
            draw_arrow(
                plot_painter,
                xf.chart_point_to_pos(*p1),
                xf.chart_point_to_pos(*p2),
                stroke,
                ls,
            );
        }
        DrawingGeometry::FibExtension { p1, p2, p3 } => {
            let [a, b, c] = [*p1, *p2, *p3].map(|p| xf.chart_point_to_pos(p));
            let legs = Stroke::new(1.0, Color32::from_rgba_unmultiplied(148, 163, 184, 150));
            plot_painter.line(vec![a, b, c], legs);
            let (x0, x1) = fib_extension_x_range(xf, *p1, *p2, *p3);
            for lvl in FIB_EXTENSION_LEVELS {
                let price = p3.price + (p2.price - p1.price) * lvl;
                let y = xf.price_to_y(price);
                plot_painter.styled_line_segment([Pos2::new(x0, y), Pos2::new(x1, y)], stroke, ls);
                plot_painter.text(
                    Pos2::new(x0 + 4.0, y - 2.0),
                    Align2::LEFT_BOTTOM,
                    format!("{lvl:.3} ({price:.digits$})"),
                    FontId::monospace(9.5),
                    color,
                );
            }
        }
        DrawingGeometry::PriceRange { p1, p2 } => {
            let a = xf.chart_point_to_pos(*p1);
            let b = xf.chart_point_to_pos(*p2);
            let r = Rect::from_two_pos(a, b);
            let [fr, fg, fb, _] = style.fill_color.unwrap_or_else(|| color.to_array());
            let fill = Color32::from_rgba_unmultiplied(fr, fg, fb, fa);
            plot_painter.rect_filled(r, 0.0, fill);
            plot_painter.styled_rect_stroke(r, 0.0, stroke, egui::StrokeKind::Inside, ls);
            let mid_x = r.center().x;
            draw_arrow(plot_painter, Pos2::new(mid_x, a.y), Pos2::new(mid_x, b.y), stroke, ls);
            let dp = p2.price - p1.price;
            let pct = dp / p1.price.max(1e-9) * 100.0;
            let badge = Rect::from_center_size(Pos2::new(mid_x, r.min.y - 11.0), Vec2::new(150.0, 18.0));
            plot_painter.rect_filled(badge, CornerRadius::same(3), color);
            plot_painter.text(
                badge.center(),
                Align2::CENTER_CENTER,
                format!("{dp:+.digits$} ({pct:+.2}%)"),
                FontId::monospace(10.0),
                contrast_text(color),
            );
        }
        DrawingGeometry::Ellipse { p1, p2 } => {
            let r = Rect::from_two_pos(xf.chart_point_to_pos(*p1), xf.chart_point_to_pos(*p2));
            let mut pts = ellipse_points(r);
            let fill = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), fa);
            plot_painter.add_convex_polygon(pts.clone(), fill, Stroke::NONE);
            pts.push(pts[0]);
            plot_painter.styled_line(pts, stroke, ls);
        }
        DrawingGeometry::Triangle { p1, p2, p3 } => {
            let [a, b, c] = [*p1, *p2, *p3].map(|p| xf.chart_point_to_pos(p));
            let fill = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), fa);
            plot_painter.add_convex_polygon(vec![a, b, c], fill, Stroke::NONE);
            plot_painter.styled_line(vec![a, b, c, a], stroke, ls);
        }
        DrawingGeometry::TextNote { p, text } => {
            let a = xf.chart_point_to_pos(*p);
            if selected {
                plot_painter.rect_stroke(
                    text_note_rect(a, text),
                    CornerRadius::same(2),
                    Stroke::new(1.0, color),
                    egui::StrokeKind::Inside,
                );
            }
            plot_painter.text(
                a + Vec2::new(8.0, 0.0),
                Align2::LEFT_CENTER,
                text,
                FontId::proportional(13.0),
                color,
            );
        }
        DrawingGeometry::Callout { p1, p2, text } => {
            let a = xf.chart_point_to_pos(*p1);
            let b = xf.chart_point_to_pos(*p2);
            let r = text_note_rect(b, text);
            let fill = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), fa);
            plot_painter.styled_line_segment([a, r.clamp(a)], stroke, ls);
            plot_painter.circle_filled(a, 2.5, color);
            plot_painter.rect_filled(r, CornerRadius::same(4), fill);
            plot_painter.styled_rect_stroke(r, CornerRadius::same(4), stroke, egui::StrokeKind::Inside, ls);
            plot_painter.text(
                b + Vec2::new(3.0, 0.0),
                Align2::LEFT_CENTER,
                text,
                FontId::proportional(13.0),
                color,
            );
        }
        DrawingGeometry::Highlighter { points } => {
            if points.len() >= 2 {
                let pts: Vec<Pos2> = points.iter().map(|pt| xf.chart_point_to_pos(*pt)).collect();
                let w = style.line_width.clamp(1.0, 28.0);
                let ink = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), fa.max(30));
                plot_painter.styled_line(pts, Stroke::new(w, ink), ls);
            }
        }
        DrawingGeometry::VerticalLine { time } => {
            let x = xf.time_to_x(*time);
            if x >= xf.plot_rect.min.x && x <= xf.plot_rect.max.x {
                plot_painter.styled_line_segment(
                    [Pos2::new(x, xf.plot_rect.min.y), Pos2::new(x, xf.plot_rect.max.y)],
                    stroke,
                    ls,
                );
                if show_axis_badges {
                    let utc_ts = *time - setup_spec.map_or(0, |s| s.server_offset);
                    let dt_fmt = {
                        let fmt_str = if xf.timeframe.seconds() >= 86400 {
                            "%Y-%m-%d"
                        } else {
                            "%m-%d %H:%M"
                        };
                        crate::config::ts_in_app_tz(utc_ts)
                            .map(|dt| dt.format(fmt_str).to_string())
                            .or_else(|| {
                                chrono::DateTime::from_timestamp(utc_ts, 0)
                                    .map(|dt| dt.format(fmt_str).to_string())
                            })
                    };
                    if let Some(lbl) = dt_fmt {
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
            plot_painter.styled_line_segment([a1, b1], stroke, ls);
            plot_painter.styled_line_segment([a2, b2], stroke, ls);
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
                    Stroke::new(width, *lc),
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
            let fill = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), fa);
            plot_painter.rect_filled(r, 0.0, fill);
            plot_painter.styled_rect_stroke(r, 0.0, stroke, egui::StrokeKind::Inside, ls);
        }
        DrawingGeometry::Brush { points } => {
            if points.len() >= 2 {
                let pts: Vec<Pos2> = points.iter().map(|pt| xf.chart_point_to_pos(*pt)).collect();
                plot_painter.styled_line(pts, stroke, ls);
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
            risk_mode,
            extra_mode,
            extra_entries,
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
            if *extra_mode == SetupExtraMode::MultipleTps {
                for (px, _) in extra_tps {
                    zone(y_entry, xf.price_to_y(*px), tp_color);
                }
            }

            let summary = match setup_spec {
                Some(spec) if !spec.hide_sensitive => trade_setup_summary(
                    geom,
                    spec.account_equity,
                    spec.tick_value,
                    spec.tick_size,
                    spec.volume_min,
                    spec.volume_max,
                    spec.volume_step,
                ),
                _ => None,
            };
            let masked = matches!(setup_spec, Some(spec) if spec.hide_sensitive);
            let sl_suffix = if masked {
                " (•••)".to_string()
            } else if let Some(ref s) = summary {
                format!(" (-${:.2})", s.risk_amount)
            } else if let Some(spec) = setup_spec {
                if let Some(risk) = risk_mode.resolve_dollar(spec.account_equity) {
                    format!(" (-${risk:.2})")
                } else {
                    String::new()
                }
            } else {
                String::new()
            };
            let tp_dollar_for = |target_tp: f64| -> Option<f64> {
                let spec = setup_spec?;
                let s = summary.as_ref()?;
                if spec.tick_size <= 0.0 {
                    return None;
                }
                let amt: f64 = s
                    .legs
                    .iter()
                    .filter(|&&(_, tp, _)| (tp - target_tp).abs() <= 1e-12)
                    .map(|&(e, tp, lots)| ((tp - e).abs() / spec.tick_size) * spec.tick_value * lots)
                    .sum();
                Some(amt)
            };

            let line_at = |y: f32, c: Color32, lbl: String, font_size: f32, center_if_fits: bool| {
                plot_painter.line_segment(
                    [Pos2::new(x0, y), Pos2::new(x1, y)],
                    Stroke::new(width, c),
                );
                let font = FontId::monospace(font_size);
                let fg = contrast_text(c);
                let galley = plot_painter.painter.layout_no_wrap(lbl.clone(), font.clone(), fg);
                let badge_w = (galley.size().x + 14.0).max(90.0);
                let badge_h = (galley.size().y + 6.0).max(16.0);
                let badge = if x1 - x0 >= badge_w + 10.0 {
                    if center_if_fits {
                        Rect::from_center_size(
                            Pos2::new((x0 + x1) * 0.5, y),
                            egui::vec2(badge_w, badge_h),
                        )
                    } else {
                        Rect::from_min_max(
                            Pos2::new(x1 - badge_w - 2.0, y - badge_h * 0.5),
                            Pos2::new(x1 - 2.0, y + badge_h * 0.5),
                        )
                    }
                } else {
                    Rect::from_min_max(
                        Pos2::new(x1 + 4.0, y - badge_h * 0.5),
                        Pos2::new(x1 + 4.0 + badge_w, y + badge_h * 0.5),
                    )
                };
                plot_painter.rect_filled(badge, CornerRadius::same(3), c);
                plot_painter.text(badge.center(), Align2::CENTER_CENTER, lbl, font, fg);
            };
            let ref_1r = (*entry_price - *sl_price).abs();
            let sl_r = -1.0_f64;
            let tp_r_for = |target_tp: f64| -> String {
                if ref_1r > 1e-12 {
                    format!("+{:.2}R ", (target_tp - *entry_price).abs() / ref_1r)
                } else {
                    String::new()
                }
            };
            let multi_tps = *extra_mode == SetupExtraMode::MultipleTps && !extra_tps.is_empty();
            let cluster = *extra_mode == SetupExtraMode::ClusterEntry && !extra_entries.is_empty();
            let tp1_r = tp_r_for(*tp_price);
            let tp1_pct = (100.0
                - extra_tps
                    .iter()
                    .map(|(_, p)| p.max(0.0))
                    .sum::<f64>())
            .max(0.0);
            let tp1_lbl = if !multi_tps {
                if masked {
                    format!("{tp1_r}TP {tp_price:.digits$} (•••)")
                } else if let Some(ref s) = summary {
                    format!("{tp1_r}TP {tp_price:.digits$} (+${:.2})", s.reward_amount)
                } else {
                    format!("{tp1_r}TP {tp_price:.digits$}")
                }
            } else if masked {
                format!("{tp1_r}TP1 {tp_price:.digits$} ({tp1_pct:.0}% •••)")
            } else if let Some(amt) = tp_dollar_for(*tp_price) {
                format!("{tp1_r}TP1 {tp_price:.digits$} ({tp1_pct:.0}% +${amt:.2})")
            } else {
                format!("{tp1_r}TP1 {tp_price:.digits$} ({tp1_pct:.0}%)")
            };
            const SETUP_BADGE_FONT_SIZE: f32 = 14.0;
            if cluster {
                let e1_pct = (100.0
                    - extra_entries
                        .iter()
                        .map(|(_, p)| p.max(0.0))
                        .sum::<f64>())
                .max(0.0);
                line_at(
                    y_entry,
                    color,
                    format!("E1 {entry_price:.digits$} ({e1_pct:.0}%)"),
                    SETUP_BADGE_FONT_SIZE,
                    true,
                );
                for (idx, (px, pct)) in extra_entries.iter().enumerate() {
                    line_at(
                        xf.price_to_y(*px),
                        color,
                        format!("E{} {px:.digits$} ({pct:.0}%)", idx + 2),
                        SETUP_BADGE_FONT_SIZE,
                        true,
                    );
                }
            } else {
                line_at(y_entry, color, format!("Entry {entry_price:.digits$}"), SETUP_BADGE_FONT_SIZE, true);
            }
            line_at(y_sl, sl_color, format!("{sl_r:+.2}R SL {sl_price:.digits$}{sl_suffix}"), SETUP_BADGE_FONT_SIZE, true);
            line_at(y_tp, tp_color, tp1_lbl, SETUP_BADGE_FONT_SIZE, true);
            if multi_tps {
                for (idx, (px, pct)) in extra_tps.iter().enumerate() {
                    let extra_r = tp_r_for(*px);
                    let extra_lbl = if masked {
                        format!("{extra_r}TP{} {px:.digits$} ({pct:.0}% •••)", idx + 2)
                    } else if let Some(amt) = tp_dollar_for(*px) {
                        format!("{extra_r}TP{} {px:.digits$} ({pct:.0}% +${amt:.2})", idx + 2)
                    } else {
                        format!("{extra_r}TP{} {px:.digits$} ({pct:.0}%)", idx + 2)
                    };
                    line_at(xf.price_to_y(*px), tp_color, extra_lbl, SETUP_BADGE_FONT_SIZE, true);
                }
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

/// Live-computed info for a `TradeSetup`: the exact (entry, tp, lots) legs that would be
/// sent, and the lot total / SL $ / TP $ derived from them.
#[derive(Debug, Clone)]
pub struct TradeSetupSummary {
    pub legs: Vec<(f64, f64, f64)>,
    pub total_volume: f64,
    pub risk_amount: f64,
    pub reward_amount: f64,
}

/// Evenly spaces `split` entry prices between `ladder_from` (the market price at
/// setup-creation time) and `geom_entry` (the chosen limit/stop entry); `split <= 1`
/// is just the single entry price.
#[allow(dead_code)]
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

/// One leg per (ladder entry x TP level). Every leg is floored at
/// `volume_min.max(0.01)`, so tiny sizes can exceed the requested risk. `None` when the
/// symbol's tick_value/tick_size isn't known yet or the sizing inputs are invalid.
pub fn trade_setup_summary(
    geom: &DrawingGeometry,
    equity: f64,
    tick_value: f64,
    tick_size: f64,
    volume_min: f64,
    volume_max: f64,
    volume_step: f64,
) -> Option<TradeSetupSummary> {
    let DrawingGeometry::TradeSetup {
        entry_price,
        sl_price,
        tp_price,
        extra_tps,
        risk_mode,
        extra_mode,
        extra_entries,
        ..
    } = geom
    else {
        return None;
    };
    if tick_value <= 0.0
        || tick_size <= 0.0
        || !tick_value.is_finite()
        || !tick_size.is_finite()
        || !entry_price.is_finite()
        || !sl_price.is_finite()
        || !tp_price.is_finite()
        || extra_tps.iter().any(|(p, pct)| !p.is_finite() || !pct.is_finite())
        || extra_entries.iter().any(|(p, pct)| !p.is_finite() || !pct.is_finite())
    {
        return None;
    }
    let min = volume_min.max(0.01);
    let max = if volume_max > 0.0 { volume_max.max(min) } else { f64::MAX };
    let per_price = tick_value / tick_size;
    let mut legs = Vec::new();
    let (mut total_volume, mut risk_amount, mut reward_amount) = (0.0, 0.0, 0.0);

    if *extra_mode == SetupExtraMode::ClusterEntry && !extra_entries.is_empty() {
        let mut entry_levels: Vec<(f64, f64)> = Vec::new();
        let mut remaining = 100.0;
        for &(ep, pct) in extra_entries {
            if pct > 0.0 && remaining > 0.0 {
                let take = pct.min(remaining);
                entry_levels.push((ep, take));
                remaining -= take;
            }
        }
        if remaining > 0.0 {
            entry_levels.insert(0, (*entry_price, remaining));
        }
        let total_size = match risk_mode.resolve_dollar(equity) {
            Some(_) if risk_mode.is_percent() && equity <= 0.0 => return None,
            Some(risk) if !risk.is_finite() || risk <= 0.0 => return None,
            Some(risk) => {
                let weighted_dist: f64 = entry_levels
                    .iter()
                    .map(|&(ep, pct)| (ep - *sl_price).abs() * (pct / 100.0))
                    .sum();
                if weighted_dist <= 0.0 {
                    return None;
                }
                risk / (per_price * weighted_dist)
            }
            None => {
                let lots = risk_mode.value();
                if !lots.is_finite() || entry_levels.iter().any(|&(ep, _)| ep == *sl_price) {
                    return None;
                }
                lots
            }
        };
        for (ep, pct) in entry_levels {
            let vol = crate::mt5_pipe::normalize_lot(total_size * (pct / 100.0), min, max, volume_step)
                .max(min);
            total_volume += vol;
            risk_amount += (ep - *sl_price).abs() * per_price * vol;
            reward_amount += (*tp_price - ep).abs() * per_price * vol;
            legs.push((ep, *tp_price, vol));
        }
    } else {
        let entry_size = match risk_mode.resolve_dollar(equity) {
            Some(_) if risk_mode.is_percent() && equity <= 0.0 => return None,
            Some(risk) if !risk.is_finite() || risk <= 0.0 => return None,
            Some(risk) => {
                let dist = (*entry_price - *sl_price).abs();
                if dist <= 0.0 {
                    return None;
                }
                risk / (per_price * dist)
            }
            None => {
                let lots = risk_mode.value();
                if !lots.is_finite() || *entry_price == *sl_price {
                    return None;
                }
                lots
            }
        };
        let mut tp_levels: Vec<(f64, f64)> = Vec::new();
        if *extra_mode == SetupExtraMode::MultipleTps {
            let mut remaining = 100.0;
            for &(tp, pct) in extra_tps {
                if pct > 0.0 && remaining > 0.0 {
                    let take = pct.min(remaining);
                    tp_levels.push((tp, take));
                    remaining -= take;
                }
            }
            if remaining > 0.0 {
                tp_levels.insert(0, (*tp_price, remaining));
            }
        } else {
            tp_levels.push((*tp_price, 100.0));
        }
        for (tp, pct) in tp_levels {
            let vol = crate::mt5_pipe::normalize_lot(entry_size * (pct / 100.0), min, max, volume_step)
                .max(min);
            total_volume += vol;
            risk_amount += (*entry_price - *sl_price).abs() * per_price * vol;
            reward_amount += (tp - *entry_price).abs() * per_price * vol;
            legs.push((*entry_price, tp, vol));
        }
    }
    Some(TradeSetupSummary {
        legs,
        total_volume,
        risk_amount,
        reward_amount,
    })
}

/// Returns `true` when `entry_time` falls within the horizontal span of the last candle.
pub fn is_on_last_candle(entry_time: i64, last_bar_time: Option<i64>, tf_secs: i64) -> bool {
    let Some(last) = last_bar_time else {
        return false;
    };
    let half = (tf_secs.max(1) / 2).max(1);
    entry_time >= last - half && entry_time <= last + half
}

/// Builds the concrete order(s) to submit for a `TradeSetup`: one per summary leg.
/// Market vs. pending order type is picked per-entry from `current_price` (on the last
/// candle in `Auto` mode or within ~2 ticks of the entry price submits at market;
/// otherwise a resting limit/stop in the implied direction). Returns `None` when
/// `trade_setup_summary` does.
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
    on_last_candle: bool,
) -> Option<Vec<PlannedOrder>> {
    let DrawingGeometry::TradeSetup {
        is_long,
        sl_price,
        order_type,
        ..
    } = geom
    else {
        return None;
    };
    let summary = trade_setup_summary(
        geom,
        equity,
        tick_value,
        tick_size,
        volume_min,
        volume_max,
        volume_step,
    )?;

    let tol = tick_size.max(1e-9) * 2.0;
    let mut out = Vec::new();
    for (entry, tp, vol) in &summary.legs {
        let order_kind: &'static str = match order_type {
            SetupOrderType::Market => "MARKET",
            SetupOrderType::Limit => "LIMIT",
            SetupOrderType::Stop => "STOP",
            SetupOrderType::Auto => {
                if on_last_candle || (entry - current_price).abs() <= tol {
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
        out.push(PlannedOrder {
            symbol: symbol.to_string(),
            side: if *is_long { "BUY" } else { "SELL" },
            order_kind,
            volume: *vol,
            price: if order_kind == "MARKET" { 0.0 } else { *entry },
            sl: *sl_price,
            tp: *tp,
        });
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

    fn hline(id: u64, price: f64) -> ChartDrawing {
        ChartDrawing::with_tool_style(
            id,
            DrawingTool::HorizontalLine,
            DrawingGeometry::HorizontalLine { price },
        )
    }

    #[test]
    fn history_undo_redo_add_edit_and_clear() {
        let mut m = DrawingManager::default();
        m.record_history("X");
        assert!(!m.undo("X") && !m.redo("X"));

        m.add_drawing("X", hline(1, 1.0));
        m.record_history("X");
        assert!(m.undo("X"));
        assert!(m.drawings_for("X").is_empty());
        assert_eq!(m.selected_id, None);
        assert!(m.redo("X"));
        assert_eq!(m.count_for("X"), 1);

        m.drawings_by_symbol.get_mut("X").unwrap()[0] = hline(1, 2.0);
        m.record_history("X");
        m.clear_symbol("X");
        assert!(m.undo("X"), "unrecorded clear is flushed by undo");
        assert!(m.drawings_for("X") == [hline(1, 2.0)]);
        assert!(m.undo("X"));
        assert!(m.drawings_for("X") == [hline(1, 1.0)]);
        assert!(m.redo("X"));
        assert!(m.drawings_for("X") == [hline(1, 2.0)]);

        // A new edit drops the redo branch.
        m.add_drawing("X", hline(2, 3.0));
        m.record_history("X");
        assert!(!m.redo("X"));
    }

    #[test]
    fn history_follows_mirrored_pane() {
        let (mut a, mut b) = (DrawingManager::default(), DrawingManager::default());
        a.record_history("X");
        a.add_drawing("X", hline(1, 1.0));
        assert!(a.undo("X"));
        b.mirror_symbol("X", &a);
        b.record_history("X");
        assert!(b.redo("X"));
        assert_eq!(b.count_for("X"), 1);
    }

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
            ChartDrawing::new(
                1,
                DrawingTool::HorizontalLine.color(),
                DrawingGeometry::HorizontalLine { price: 1.1000 },
            ),
            ChartDrawing::new(
                2,
                DrawingTool::TrendLine.color(),
                DrawingGeometry::TrendLine {
                    p1: ChartPoint {
                        time: bars[10].time,
                        price: 1.0950,
                    },
                    p2: ChartPoint {
                        time: bars[30].time,
                        price: 1.1050,
                    },
                },
            ),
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
            extra_mode: SetupExtraMode::MultipleTps,
            extra_entries: vec![],
        };
        let drawings = vec![ChartDrawing::new(7, Color32::GREEN, geom.clone())];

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

        let orders = build_setup_orders(&moved, "EURUSD", 10_000.0, 1.0, 0.0001, 0.01, 100.0, 0.01, 1.1000, false)
            .expect("orders");
        assert!(orders.iter().all(|o| o.order_kind == "LIMIT"));
    }

    #[test]
    fn trade_setup_auto_on_last_candle_is_market() {
        let mut geom = sizing_setup(RiskMode::Dollar(100.0));
        if let DrawingGeometry::TradeSetup { order_type, .. } = &mut geom {
            *order_type = SetupOrderType::Auto;
        }
        let orders_on_last = build_setup_orders(
            &geom, "EURUSD", 10_000.0, 1.0, 0.00001, 0.01, 50.0, 0.01, 1.1050, true,
        )
        .expect("orders");
        assert_eq!(orders_on_last[0].order_kind, "MARKET");
        assert_eq!(orders_on_last[0].price, 0.0);

        let orders_off_last = build_setup_orders(
            &geom, "EURUSD", 10_000.0, 1.0, 0.00001, 0.01, 50.0, 0.01, 1.1050, false,
        )
        .expect("orders");
        assert_eq!(orders_off_last[0].order_kind, "LIMIT");
        assert!((orders_off_last[0].price - 1.1000).abs() < 1e-9);
    }

    #[test]
    fn new_shapes_hit_test_and_drag() {
        let bars = sample_bars(40, 1_700_000_000, 900);
        let xf = ChartTransform {
            plot_rect: Rect::from_min_max(Pos2::ZERO, Pos2::new(800.0, 400.0)),
            bars: &bars,
            timeframe: Timeframe::M15,
            right_idx_f: 43.0,
            bar_spacing: 10.0,
            min_p: 1.0900,
            max_p: 1.1100,
        };
        let pt = |i: usize, price: f64| ChartPoint { time: bars[i].time, price };
        let at = |i: usize, price: f64| xf.chart_point_to_pos(pt(i, price));
        let hit = |tool: DrawingTool, pos: Pos2| {
            // p1 bar 10 @1.0950, p2 bar 20 @1.1050, p3 bar 30 @1.0950
            let g = build_geometry(tool, pt(10, 1.0950), pt(20, 1.1050), pt(30, 1.0950)).unwrap();
            hits_drawing_body(pos, &g, &xf, 6.5)
        };

        // Extended line reaches beyond both anchors; a segment-only arrow doesn't.
        assert!(hit(DrawingTool::ExtendedLine, at(5, 1.0900)));
        assert!(!hit(DrawingTool::ArrowLine, at(5, 1.0900)));
        assert!(hit(DrawingTool::HorizontalRay, at(35, 1.0950)));
        assert!(!hit(DrawingTool::HorizontalRay, at(2, 1.0950)));
        assert!(hit(DrawingTool::CrossLine, at(2, 1.0950)));
        assert!(hit(DrawingTool::CrossLine, at(10, 1.1080)));
        assert!(hit(DrawingTool::Ellipse, at(15, 1.1000)));
        assert!(!hit(DrawingTool::Ellipse, at(10, 1.1050)), "bounding-box corner");
        assert!(hit(DrawingTool::Triangle, at(20, 1.1000)));
        assert!(!hit(DrawingTool::Triangle, at(10, 1.1050)));
        assert!(hit(DrawingTool::PriceRange, at(15, 1.1000)));
        // 100% level: 1.0950 + (1.1050 - 1.0950) = 1.1050, right of p3.
        assert!(hit(DrawingTool::FibExtension, at(35, 1.1050)));
        assert!(hit(DrawingTool::TextNote, at(10, 1.0950) + Vec2::new(12.0, 0.0)));

        let original = build_geometry(
            DrawingTool::Triangle,
            pt(10, 1.0950),
            pt(20, 1.1050),
            pt(30, 1.0950),
        )
        .unwrap();
        let mut moved = original.clone();
        apply_drawing_drag(&mut moved, &original, DrawingHandle::Point3, pt(30, 1.0950), pt(32, 1.0960));
        assert_eq!(moved.anchors(), vec![pt(10, 1.0950), pt(20, 1.1050), pt(32, 1.0960)]);
        apply_drawing_drag(&mut moved, &original, DrawingHandle::Body, pt(10, 1.0950), pt(11, 1.0950));
        assert_eq!(moved.anchors()[0], pt(11, 1.0950));
        assert_eq!(drawing_handles(&moved, &xf).len(), 3);
    }

    #[test]
    fn tool_groups_cover_every_tool_once_and_remember_last_used() {
        let grouped: Vec<DrawingTool> = TOOL_GROUPS.concat();
        for (i, tool) in grouped.iter().enumerate() {
            assert!(!grouped[..i].contains(tool), "{tool:?} is in two groups");
        }
        assert_eq!(grouped.len(), 22); // every tool except Cursor

        let mut mgr = DrawingManager::default();
        mgr.select_tool(DrawingTool::Ellipse);
        mgr.select_tool(DrawingTool::Ray);
        mgr.select_tool(DrawingTool::Cursor);
        assert_eq!(mgr.group_tools[0], DrawingTool::Ray);
        assert_eq!(mgr.group_tools[2], DrawingTool::Ellipse);

        mgr.select_tool(DrawingTool::Highlighter);
        mgr.select_tool(DrawingTool::Callout);
        assert_eq!(mgr.group_tools[3], DrawingTool::Highlighter);
        assert_eq!(mgr.group_tools[4], DrawingTool::Callout);
    }

    #[test]
    fn brush_stays_active_until_cursor_selected() {
        let stroke = || {
            let pt = ChartPoint { time: 0, price: 1.0 };
            ChartDrawing::with_tool_style(1, DrawingTool::Brush, freehand_geometry(DrawingTool::Brush, vec![pt, pt]))
        };
        let mut mgr = DrawingManager::default();
        mgr.select_tool(DrawingTool::Brush);
        mgr.add_drawing("X", stroke());
        mgr.add_drawing("X", stroke());
        assert_eq!(mgr.active_tool, DrawingTool::Brush);
        // Esc and the crosshair button both go through select_tool(Cursor).
        mgr.select_tool(DrawingTool::Cursor);
        assert_eq!(mgr.active_tool, DrawingTool::Cursor);

        mgr.select_tool(DrawingTool::Highlighter);
        mgr.add_drawing("X", stroke());
        assert_eq!(mgr.active_tool, DrawingTool::Cursor);
    }

    #[test]
    fn every_tool_defaults_to_one_pixel() {
        assert_eq!(DrawingStyle::default().line_width, 1.0);
        for &tool in TOOL_GROUPS.iter().flat_map(|g| g.iter()) {
            assert_eq!(DrawingStyle::for_tool(tool).line_width, 1.0, "{tool:?}");
        }
    }

    #[test]
    fn changed_settings_stick_to_their_tool_only() {
        let mut mgr = DrawingManager::default();
        let line = DrawingGeometry::HorizontalLine { price: 1.0 };
        let mut edited = mgr.new_drawing(1, DrawingTool::TrendLine, line.clone());
        edited.color = Color32::RED;
        edited.style.line_width = 3.0;
        edited.style.line_style = crate::theme::LineStyle::Dashed;
        edited.visibility.minutes.enabled = false;
        mgr.tool_defaults
            .insert(DrawingTool::TrendLine, ToolDrawingDefaults::of(&edited));

        // Survives the trip through the workspace file.
        let json = serde_json::to_string(&mgr.tool_defaults).unwrap();
        mgr.tool_defaults = serde_json::from_str(&json).unwrap();

        let next = mgr.new_drawing(2, DrawingTool::TrendLine, line.clone());
        assert_eq!(ToolDrawingDefaults::of(&next), ToolDrawingDefaults::of(&edited));
        let other = mgr.new_drawing(3, DrawingTool::HorizontalLine, line);
        assert_eq!(other.style, DrawingStyle::default());
        assert_eq!(other.color, DrawingTool::HorizontalLine.color());
        assert_eq!(other.visibility, TimeframeVisibility::default());
    }

    #[test]
    fn highlighter_and_callout_hit_test_and_drag() {
        let bars = sample_bars(40, 1_700_000_000, 900);
        let xf = ChartTransform {
            plot_rect: Rect::from_min_max(Pos2::ZERO, Pos2::new(800.0, 400.0)),
            bars: &bars,
            timeframe: Timeframe::M15,
            right_idx_f: 43.0,
            bar_spacing: 10.0,
            min_p: 1.0900,
            max_p: 1.1100,
        };
        let pt = |i: usize, price: f64| ChartPoint { time: bars[i].time, price };
        let at = |i: usize, price: f64| xf.chart_point_to_pos(pt(i, price));
        let drawing = |geometry: DrawingGeometry| {
            vec![ChartDrawing::new(1, Color32::WHITE, geometry)]
        };

        let points = vec![pt(10, 1.1000), pt(30, 1.1000)];
        let marker = freehand_geometry(DrawingTool::Highlighter, points.clone());
        let near = at(20, 1.1000) + Vec2::new(0.0, 6.9);
        let mut wide = drawing(marker.clone());
        assert_eq!(hit_test_drawings(near, &wide, None, &xf), None, "1px by default");
        wide[0].style.line_width = 12.0;
        assert_eq!(
            hit_test_drawings(near, &wide, None, &xf),
            Some((1, DrawingHandle::Body))
        );
        let thin = freehand_geometry(DrawingTool::Brush, points);
        assert!(!hits_drawing_body(near, &thin, &xf, 6.5));
        let mut moved = marker.clone();
        apply_drawing_drag(&mut moved, &marker, DrawingHandle::Body, pt(10, 1.1000), pt(12, 1.1000));
        assert_eq!(
            moved,
            DrawingGeometry::Highlighter { points: vec![pt(12, 1.1000), pt(32, 1.1000)] }
        );

        let (a, b) = (pt(10, 1.0950), pt(20, 1.1050));
        let callout = build_geometry(DrawingTool::Callout, a, b, b).unwrap();
        let list = drawing(callout.clone());
        // Pointer line, then the text box.
        for pos in [at(15, 1.1000), at(20, 1.1050) + Vec2::new(12.0, 0.0)] {
            assert_eq!(hit_test_drawings(pos, &list, None, &xf), Some((1, DrawingHandle::Body)));
        }
        assert_eq!(
            hit_test_drawings(at(10, 1.0950), &list, Some(1), &xf),
            Some((1, DrawingHandle::Point1))
        );
        assert_eq!(
            hit_test_drawings(at(20, 1.1050), &list, Some(1), &xf),
            Some((1, DrawingHandle::Point2))
        );
        let mut moved = callout.clone();
        apply_drawing_drag(&mut moved, &callout, DrawingHandle::Point1, a, pt(11, 1.0960));
        assert_eq!(moved.anchors(), vec![pt(11, 1.0960), b]);
        apply_drawing_drag(&mut moved, &callout, DrawingHandle::Point2, b, pt(22, 1.1060));
        assert_eq!(moved.anchors()[1], pt(22, 1.1060));
        apply_drawing_drag(&mut moved, &callout, DrawingHandle::Body, a, pt(11, 1.0950));
        assert_eq!(moved.anchors(), vec![pt(11, 1.0950), pt(21, 1.1050)]);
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
    fn timeframe_visibility_ranges_filter_correctly() {
        let vis = TimeframeVisibility {
            minutes: TfRange::new(false, 1, 59),
            hours: TfRange::new(true, 1, 24),
            days: TfRange::new(false, 1, 6),
            weeks: TfRange::new(true, 1, 2),
            months: TfRange::new(false, 1, 12),
        };
        assert!(!vis.matches(Timeframe::M15));
        assert!(vis.matches(Timeframe::H1));
        assert!(vis.matches(Timeframe::H4));
        assert!(vis.matches(Timeframe::H12));
        assert!(vis.matches(Timeframe::new(crate::protocol::CustomTfUnit::Hours, 24).unwrap()));
        assert!(!vis.matches(Timeframe::new(crate::protocol::CustomTfUnit::Days, 2).unwrap()));
        assert!(vis.matches(Timeframe::W1));
        assert!(!vis.matches(Timeframe::new(crate::protocol::CustomTfUnit::Weeks, 3).unwrap()));
        assert!(!vis.matches(Timeframe::MN1));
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

    fn sizing_setup(risk_mode: RiskMode) -> DrawingGeometry {
        DrawingGeometry::TradeSetup {
            is_long: true,
            entry_time: 0,
            end_time: 0,
            entry_price: 1.1000,
            sl_price: 1.0950,
            tp_price: 1.1100,
            extra_tps: vec![],
            risk_mode,
            split_entries: 1,
            ladder_from_price: 1.1000,
            order_type: SetupOrderType::Limit,
            extra_mode: SetupExtraMode::None,
            extra_entries: vec![],
        }
    }

    #[test]
    fn trade_setup_lot_size_never_drops_below_minimum() {
        for mode in [RiskMode::Dollar(0.01), RiskMode::Percent(0.001), RiskMode::Lots(0.0)] {
            let geom = sizing_setup(mode);
            // A broker volume_min below 0.01 still floors at 0.01.
            let s = trade_setup_summary(&geom, 1000.0, 1.0, 0.00001, 0.001, 50.0, 0.001).unwrap();
            assert!((s.total_volume - 0.01).abs() < 1e-9, "{mode:?}: {}", s.total_volume);
            let orders =
                build_setup_orders(&geom, "EURUSD", 1000.0, 1.0, 0.00001, 0.01, 50.0, 0.01, 1.1010, false)
                    .unwrap();
            assert!((orders[0].volume - 0.01).abs() < 1e-9);
        }
    }

    #[test]
    fn trade_setup_lots_mode_derives_sl_and_tp_dollars_from_lot_size() {
        let mut geom = sizing_setup(RiskMode::Lots(0.05));
        let summary = |g: &DrawingGeometry| {
            trade_setup_summary(g, 0.0, 1.0, 0.00001, 0.01, 50.0, 0.01).unwrap()
        };
        let s = summary(&geom);
        assert!((s.total_volume - 0.05).abs() < 1e-9);
        assert!((s.risk_amount - 25.0).abs() < 1e-6); // 500 ticks * $1 * 0.05
        assert!((s.reward_amount - 50.0).abs() < 1e-6);

        // Multiple TPs (1.1100 + 1.1200) on 0.04 lots: two 0.02 legs.
        if let DrawingGeometry::TradeSetup {
            extra_mode,
            extra_tps,
            risk_mode,
            extra_entries,
            ..
        } = &mut geom
        {
            *extra_mode = SetupExtraMode::MultipleTps;
            *extra_tps = vec![(1.1200, 50.0)];
            *risk_mode = RiskMode::Lots(0.04);
            // Cluster Entry test: two entries (1.1000 + 1.0980) sharing 1.1100 TP.
            let _ = extra_entries;
        }
        let s = summary(&geom);
        assert_eq!(s.legs.len(), 2);
        assert!((s.total_volume - 0.04).abs() < 1e-9);

        if let DrawingGeometry::TradeSetup {
            extra_mode,
            extra_entries,
            ..
        } = &mut geom
        {
            *extra_mode = SetupExtraMode::ClusterEntry;
            *extra_entries = vec![(1.0980, 50.0)];
        }
        let s = summary(&geom);
        assert_eq!(s.legs.len(), 2);
        assert!((s.legs[0].1 - 1.1100).abs() < 1e-9);
        assert!((s.legs[1].1 - 1.1100).abs() < 1e-9);
        assert!((s.risk_amount - 16.0).abs() < 1e-6, "{}", s.risk_amount);
        assert!((s.reward_amount - 44.0).abs() < 1e-6, "{}", s.reward_amount);
    }

    #[test]
    fn rectangle_has_eight_dots_and_separate_fill_color() {
        let at = |time, price| ChartPoint { time, price };
        // Inverted box: p1 is the right/top point.
        let original = DrawingGeometry::Rectangle { p1: at(200, 20.0), p2: at(100, 10.0) };
        let xf = ChartTransform {
            plot_rect: Rect::from_min_max(Pos2::ZERO, Pos2::new(100.0, 100.0)),
            bars: &[],
            timeframe: Timeframe::M1,
            right_idx_f: 0.0,
            bar_spacing: 9.0,
            min_p: 0.0,
            max_p: 100.0,
        };
        assert_eq!(drawing_handles(&original, &xf).len(), 8);

        for (handle, p1, p2) in [
            (DrawingHandle::Box(1, 1), at(150, 15.0), at(100, 10.0)),
            (DrawingHandle::Box(2, 2), at(200, 20.0), at(150, 15.0)),
            (DrawingHandle::Box(2, 1), at(200, 15.0), at(150, 10.0)),
            (DrawingHandle::Box(1, 2), at(150, 20.0), at(100, 15.0)),
            (DrawingHandle::Box(0, 1), at(200, 15.0), at(100, 10.0)),
            (DrawingHandle::Box(0, 2), at(200, 20.0), at(100, 15.0)),
            (DrawingHandle::Box(1, 0), at(150, 20.0), at(100, 10.0)),
            (DrawingHandle::Box(2, 0), at(200, 20.0), at(150, 10.0)),
        ] {
            let mut geom = original.clone();
            apply_drawing_drag(&mut geom, &original, handle, at(0, 0.0), at(150, 15.0));
            assert_eq!(geom, DrawingGeometry::Rectangle { p1, p2 }, "{handle:?}");
        }

        let mut d = ChartDrawing::with_tool_style(1, DrawingTool::Rectangle, original);
        assert_eq!(d.style.fill_color, None);
        let line = d.color;
        d.style.fill_color = Some([1, 2, 3, 255]);
        let json = serde_json::to_string(&ToolDrawingDefaults::of(&d)).unwrap();
        let back: ToolDrawingDefaults = serde_json::from_str(&json).unwrap();
        assert_eq!(back.style.fill_color, Some([1, 2, 3, 255]));
        assert_eq!(back.color, line.to_array());
        // Styles saved before fill colors existed still load.
        let old = r#"{"line_width":1.0,"line_style":"Solid","fill_alpha":32}"#;
        assert_eq!(serde_json::from_str::<DrawingStyle>(old).unwrap().fill_color, None);
    }

    #[test]
    fn trade_setup_summary_rejects_invalid_or_non_finite_risk() {
        for bad in [
            RiskMode::Dollar(0.0),
            RiskMode::Dollar(-10.0),
            RiskMode::Dollar(f64::NAN),
            RiskMode::Percent(f64::INFINITY),
        ] {
            let geom = sizing_setup(bad);
            assert!(
                trade_setup_summary(&geom, 1000.0, 1.0, 0.00001, 0.01, 50.0, 0.01).is_none(),
                "expected None for {bad:?}"
            );
        }
    }
}
