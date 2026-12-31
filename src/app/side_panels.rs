use std::fs;
use std::path::PathBuf;

use eframe::egui::{self, Color32, RichText, Stroke, Vec2};

use crate::drawings::{DrawingGeometry, DrawingTool};
use crate::i18n::{
    alarm_hits_line, drawing_tool_label, remove_from_watchlist_hover,
    remove_symbol_item, watchlist_row_hover, Language,
};
use crate::indicators::infer_digits;
use crate::theme::ThemePalette;
use crate::toolbox::{PriceAlert, ToolboxAction};

use super::AdvancedMetaApp;

pub(super) const DEFAULT_WATCHLIST: [&str; 5] = ["EURUSD", "GBPUSD", "USDJPY", "XAUUSD", "BTCUSD"];

fn adjustable_chip(
    ui: &mut egui::Ui,
    selected: bool,
    val: &mut u32,
    min: u32,
    max: u32,
    suffix: &str,
    tip: &str,
) -> (bool, bool) {
    let clamped = (*val).clamp(min, max);
    let resp = ui
        .add(
            egui::Button::new(format!("{clamped}{suffix}"))
                .selected(selected)
                .small()
                .sense(egui::Sense::click_and_drag()),
        )
        .on_hover_text(tip);
    if resp.hovered() || resp.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
    }
    let mut changed = false;
    if resp.dragged() {
        let accum_id = resp.id.with("chip_drag_accum");
        let mut accum = ui.ctx().data(|d| d.get_temp::<f32>(accum_id)).unwrap_or(0.0);
        accum += resp.drag_delta().x;
        let step = (accum / 8.0).trunc() as i32;
        if step != 0 {
            accum -= (step as f32) * 8.0;
            let next = (clamped as i32 + step).clamp(min as i32, max as i32) as u32;
            if next != *val {
                *val = next;
                changed = true;
            }
        }
        ui.ctx().data_mut(|d| d.insert_temp(accum_id, accum));
    } else if resp.drag_stopped() {
        ui.ctx().data_mut(|d| d.remove::<f32>(resp.id.with("chip_drag_accum")));
    }
    if resp.hovered() {
        let scroll_y: f32 = ui.input(|i| {
            i.events
                .iter()
                .filter_map(|e| match e {
                    egui::Event::MouseWheel { delta, .. } => Some(delta.y),
                    _ => None,
                })
                .sum()
        });
        if scroll_y.abs() > 0.01 {
            let step = if scroll_y > 0.0 { 1i32 } else { -1i32 };
            let next = (clamped as i32 + step).clamp(min as i32, max as i32) as u32;
            if next != *val {
                *val = next;
                changed = true;
            }
        }
    }
    (resp.clicked(), changed)
}

fn repeat_nx_chip(
    ui: &mut egui::Ui,
    selected: bool,
    val: &mut u32,
    lang: Language,
) -> (bool, bool) {
    let tip = lang.pick([
        "Repeat count (click, slide, or scroll mouse wheel to adjust 1x..100x)",
        "Tekrar sayısı (tıkla, sürükle veya tekerlek ile 1x..100x ayarla)",
        "Wiederholungen (klicken, ziehen oder Mausrad, 1x..100x)",
        "Nombre de répétitions (clic, glisser ou molette, de 1x à 100x)",
        "Número de repeticiones (clic, deslizar o rueda del ratón, 1x..100x)",
        "Numero di ripetizioni (clic, trascina o rotellina, 1x..100x)",
        "Número de repetições (clique, arraste ou role o mouse, 1x..100x)",
        "दोहराव संख्या (1x..100x के बीच बदलने के लिए क्लिक करें, स्लाइड करें या माउस व्हील घुमाएँ)",
        "Число повторов (щелчок, перетаскивание или колесо мыши: 1x..100x)",
        "تکرار کی تعداد (1x..100x کے درمیان بدلنے کے لیے کلک کریں، سلائیڈ کریں یا ماؤس وہیل گھمائیں)",
    ]);
    adjustable_chip(ui, selected, val, 1, 100, "x", tip)
}

fn repeat_mins_chip(
    ui: &mut egui::Ui,
    selected: bool,
    val: &mut u32,
    lang: Language,
) -> (bool, bool) {
    let tip = lang.pick([
        "Repeat interval (slide or scroll mouse wheel to adjust 1m..120m)",
        "Tekrar dakikası (sürükle veya tekerlek ile 1m..120m ayarla)",
        "Wiederholintervall (ziehen oder Mausrad, 1m..120m)",
        "Intervalle de répétition (glisser ou molette, de 1m à 120m)",
        "Intervalo de repetición (deslizar o rueda del ratón, 1m..120m)",
        "Intervallo di ripetizione (trascina o rotellina, 1m..120m)",
        "Intervalo de repetição (arraste ou role o mouse, 1m..120m)",
        "दोहराव अंतराल (1m..120m के बीच बदलने के लिए स्लाइड करें या माउस व्हील घुमाएँ)",
        "Интервал повтора (перетаскивание или колесо мыши: 1m..120m)",
        "تکرار کا وقفہ (1m..120m کے درمیان بدلنے کے لیے سلائیڈ کریں یا ماؤس وہیل گھمائیں)",
    ]);
    adjustable_chip(ui, selected, val, 1, 120, "m", tip)
}

fn alerts_file_path() -> PathBuf {
    if let Some(appdata) = std::env::var_os("APPDATA") {
        let dir = PathBuf::from(appdata).join("AdvancedMetaUI");
        let _ = fs::create_dir_all(&dir);
        return dir.join("alerts.json");
    }
    std::env::temp_dir().join("advanced_meta_ui_alerts.json")
}

pub(super) fn load_alerts() -> Vec<PriceAlert> {
    let path = alerts_file_path();
    fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub(crate) fn save_alerts(alerts: &[PriceAlert]) {
    if let Ok(json) = serde_json::to_string_pretty(alerts) {
        crate::config::WorkspaceConfig::save_json_to_path(&json, &alerts_file_path());
    }
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(super) struct WatchlistGroup {
    pub name: String,
    #[serde(default)]
    pub collapsed: bool,
    #[serde(default)]
    pub symbols: Vec<String>,
}

#[derive(serde::Serialize, serde::Deserialize)]
#[serde(untagged)]
enum WatchlistFile {
    Grouped {
        symbols: Vec<String>,
        #[serde(default)]
        groups: Vec<WatchlistGroup>,
    },
    Legacy(Vec<String>),
}

fn watchlist_file_path() -> PathBuf {
    if let Some(appdata) = std::env::var_os("APPDATA") {
        let dir = PathBuf::from(appdata).join("AdvancedMetaUI");
        let _ = fs::create_dir_all(&dir);
        return dir.join("watchlist.json");
    }
    std::env::temp_dir().join("advanced_meta_ui_watchlist.json")
}

pub(super) fn load_watchlist_data() -> (Vec<String>, Vec<WatchlistGroup>) {
    let path = watchlist_file_path();
    if let Ok(s) = fs::read_to_string(path) {
        if let Ok(parsed) = serde_json::from_str::<WatchlistFile>(&s) {
            let (symbols, mut groups) = match parsed {
                WatchlistFile::Grouped { symbols, groups } => (symbols, groups),
                WatchlistFile::Legacy(symbols) => (symbols, Vec::new()),
            };
            let mut seen = std::collections::HashSet::new();
            for g in &mut groups {
                g.symbols.retain(|sym| symbols.contains(sym) && seen.insert(sym.clone()));
            }
            return (symbols, groups);
        }
    }
    (
        DEFAULT_WATCHLIST.iter().map(|s| (*s).to_string()).collect(),
        Vec::new(),
    )
}

fn save_watchlist_data(watchlist: &[String], groups: &[WatchlistGroup]) {
    let data = WatchlistFile::Grouped {
        symbols: watchlist.to_vec(),
        groups: groups.to_vec(),
    };
    if let Ok(json) = serde_json::to_string_pretty(&data) {
        crate::config::WorkspaceConfig::save_json_to_path(&json, &watchlist_file_path());
    }
}

fn move_symbol_to_group(groups: &mut [WatchlistGroup], sym: &str, target_group: Option<usize>) {
    for g in groups.iter_mut() {
        g.symbols.retain(|s| s != sym);
    }
    if let Some(idx) = target_group {
        if let Some(g) = groups.get_mut(idx) {
            if !g.symbols.iter().any(|s| s == sym) {
                g.symbols.push(sym.to_string());
            }
        }
    }
}

fn symbol_group_index(groups: &[WatchlistGroup], sym: &str) -> Option<usize> {
    groups.iter().position(|g| g.symbols.iter().any(|s| s == sym))
}

fn input_frame(pal: &ThemePalette) -> egui::Frame {
    egui::Frame::NONE
        .fill(pal.extreme_bg)
        .stroke(Stroke::new(1.0, pal.chart_border))
        .corner_radius(egui::CornerRadius::same(8))
        .inner_margin(egui::Margin::symmetric(8, 2))
}

/// Moves `src` next to `dst` (below it if `after`). Returns whether the order changed.
fn reorder_watchlist(list: &mut Vec<String>, src: &str, dst: &str, after: bool) -> bool {
    let pos = |l: &[String], sym: &str| l.iter().position(|s| s == sym);
    let (Some(from), Some(_)) = (pos(list, src), pos(list, dst)) else {
        return false;
    };
    if src == dst {
        return false;
    }
    let item = list.remove(from);
    let to = pos(list, dst).map_or(from, |i| i + usize::from(after));
    list.insert(to, item);
    to != from
}

/// Right-aligned watchlist columns. Spread, then change %, then Ask drop out as rows narrow.
struct Columns {
    name_right: f32,
    bid_right: f32,
    ask_right: Option<f32>,
    spread_right: Option<f32>,
    change: Option<egui::Rect>,
}

impl Columns {
    fn new(row: egui::Rect) -> Self {
        let mut right = row.right() - 18.0; // delete-button gutter
        let change = (row.width() >= 275.0).then(|| {
            let cell = egui::Rect::from_min_max(
                egui::Pos2::new(right - 52.0, row.top()),
                egui::Pos2::new(right, row.bottom()),
            );
            right = cell.left() - 8.0;
            cell
        });
        let spread_right = (row.width() >= 320.0).then(|| {
            let x = right;
            right -= 40.0;
            x
        });
        // shortcut: below 275px a 9-char price crosses the divider; size from the text if it matters.
        let price_w = if change.is_some() { 70.0 } else { 62.0 };
        let ask_right = (row.width() >= 190.0).then(|| {
            let x = right;
            right -= price_w;
            x
        });
        Self {
            name_right: right - price_w,
            bid_right: right,
            ask_right,
            spread_right,
            change,
        }
    }

    /// X of each vertical divider between the visible columns.
    fn dividers(&self) -> impl Iterator<Item = f32> {
        let after_ask = self.spread_right.is_some() || self.change.is_some();
        let after_bid = self.ask_right.is_some() || after_ask;
        let before_change = self.spread_right.and(self.change).map(|c| c.left() - 3.0);
        [
            Some(self.name_right),
            after_bid.then_some(self.bid_right + 3.0),
            self.ask_right.filter(|_| after_ask).map(|x| x + 3.0),
            before_change,
        ]
        .into_iter()
        .flatten()
    }

    /// Column dividers plus the bottom separator of a header or row.
    fn paint_grid(&self, painter: &egui::Painter, row: egui::Rect, color: Color32) {
        let stroke = Stroke::new(1.0, color);
        for x in self.dividers() {
            painter.vline(x, row.y_range(), stroke);
        }
        painter.hline(row.x_range(), row.bottom() - 0.5, stroke);
    }
}

fn spread_points(bid: f64, ask: f64, digits: usize) -> Option<i64> {
    (bid > 0.0 && ask >= bid).then(|| ((ask - bid) * 10f64.powi(digits as i32)).round() as i64)
}

fn daily_change_pct(price: f64, ref_price: f64) -> Option<f64> {
    (price > 0.0 && ref_price > 0.0).then(|| (price - ref_price) / ref_price * 100.0)
}

/// Label plus sign (-1, 0, 1), both taken from the value rounded to 2 decimals.
fn format_change(pct: Option<f64>) -> (String, i8) {
    let Some(pct) = pct else {
        return ("—".into(), 0);
    };
    let r = (pct * 100.0).round() / 100.0;
    if r > 0.0 {
        (format!("+{r:.2}%"), 1)
    } else if r < 0.0 {
        (format!("{r:.2}%"), -1)
    } else {
        ("0.00%".into(), 0)
    }
}

impl AdvancedMetaApp {
    pub(super) fn add_watchlist_symbol(&mut self, sym: String) {
        if !sym.is_empty() && !self.watchlist.contains(&sym) {
            self.watchlist.push(sym);
            save_watchlist_data(&self.watchlist, &self.watchlist_groups);
            self.sync_subscriptions();
        }
    }

    pub(super) fn remove_watchlist_symbol(&mut self, sym: &str) {
        let before = self.watchlist.len();
        self.watchlist.retain(|s| s != sym);
        for g in &mut self.watchlist_groups {
            g.symbols.retain(|s| s != sym);
        }
        if self.watchlist.len() != before {
            save_watchlist_data(&self.watchlist, &self.watchlist_groups);
            self.sync_subscriptions();
            if self.active_symbol() == sym {
                if let Some(next_sym) = self.watchlist.first().cloned() {
                    let tf = self.active_timeframe();
                    self.switch_symbol_or_tf(next_sym, tf);
                }
            }
        }
    }

    pub(super) fn render_right_watchlist(&mut self, ui: &mut egui::Ui) {
        let lang = self.language;
        let s = self.s();
        let pal = ThemePalette::for_theme(self.theme);
        // Floating scrollbar keeps the rows aligned with the column header above them.
        ui.spacing_mut().scroll = egui::style::ScrollStyle::floating();

        // Add symbol button wired to the existing SymbolSearch modal.
        let search_btn_resp = input_frame(&pal)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.set_height(24.0);
                    let (icon, _) = ui.allocate_exact_size(Vec2::splat(14.0), egui::Sense::hover());
                    let lens = icon.center() - Vec2::splat(1.5);
                    let stroke = Stroke::new(1.5, pal.muted_fg);
                    ui.painter().circle_stroke(lens, 4.5, stroke);
                    ui.painter()
                        .line_segment([lens + Vec2::splat(3.2), lens + Vec2::splat(7.0)], stroke);
                    ui.label(
                        RichText::new(lang.pick([
                            "Search / add symbol...",
                            "Sembol ara / ekle...",
                            "Symbol suchen / hinzufügen...",
                            "Rechercher / ajouter un symbole...",
                            "Buscar / añadir símbolo...",
                            "Cerca / aggiungi simbolo...",
                            "Buscar / adicionar símbolo...",
                            "सिंबल खोजें / जोड़ें...",
                            "Найти / добавить символ...",
                            "سمبل تلاش / شامل کریں...",
                        ]))
                            .color(pal.muted_fg),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(RichText::new("+").size(16.0).color(pal.accent));
                    });
                });
            })
            .response
            .interact(egui::Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        if search_btn_resp.clicked() {
            self.symbol_search = Some(super::symbol_search::SymbolSearch::for_watchlist());
        }
        ui.add_space(3.0);

        // Create new watchlist group row.
        input_frame(&pal).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.set_height(22.0);
                let w = (ui.available_width() - 30.0).max(20.0);
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut self.new_watchlist_group)
                        .hint_text(lang.pick([
                            "New group name...",
                            "Yeni grup adı...",
                            "Neuer Gruppenname...",
                            "Nom du nouveau groupe...",
                            "Nombre del nuevo grupo...",
                            "Nome del nuovo gruppo...",
                            "Nome do novo grupo...",
                            "नए समूह का नाम...",
                            "Имя новой группы...",
                            "نئے گروپ کا نام...",
                        ]))
                        .frame(egui::Frame::NONE)
                        .desired_width(w),
                );
                let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                let plus = egui::Button::new(RichText::new("+").size(15.0).color(pal.accent))
                    .frame(false);
                if ui.add_sized([22.0, 20.0], plus).clicked() || enter {
                    let name = self.new_watchlist_group.trim().to_string();
                    if !name.is_empty()
                        && !self
                            .watchlist_groups
                            .iter()
                            .any(|g| g.name.eq_ignore_ascii_case(&name))
                    {
                        self.watchlist_groups.push(WatchlistGroup {
                            name,
                            collapsed: false,
                            symbols: Vec::new(),
                        });
                        self.new_watchlist_group.clear();
                        save_watchlist_data(&self.watchlist, &self.watchlist_groups);
                    }
                }
            });
        });
        ui.add_space(4.0);

        // Column header. No vertical spacing, so the column dividers run unbroken.
        ui.spacing_mut().item_spacing.y = 0.0;
        let (head, _) = ui.allocate_exact_size(
            Vec2::new(ui.available_width().max(1.0), 18.0),
            egui::Sense::hover(),
        );
        let cols = Columns::new(head);
        ui.painter().rect_filled(head, 4.0, pal.rail_fill);
        let head_text = |x: f32, align: egui::Align2, text: &str| {
            ui.painter().text(
                egui::Pos2::new(x, head.center().y),
                align,
                text,
                egui::FontId::proportional(11.0),
                pal.muted_fg,
            );
        };
        head_text(head.left() + 8.0, egui::Align2::LEFT_CENTER, s.watchlist.col_symbol);
        head_text(cols.bid_right, egui::Align2::RIGHT_CENTER, s.watchlist.col_bid);
        if let Some(x) = cols.ask_right {
            head_text(x, egui::Align2::RIGHT_CENTER, s.watchlist.col_ask);
        }
        if let Some(x) = cols.spread_right {
            head_text(x, egui::Align2::RIGHT_CENTER, s.watchlist.col_spread);
        }
        if let Some(r) = cols.change {
            head_text(r.center().x, egui::Align2::CENTER_CENTER, s.watchlist.col_change);
        }
        cols.paint_grid(ui.painter(), head, pal.chart_border);
        ui.add_space(3.0);

        // Real digits for the spread column; only for symbols MT5 is already quoting.
        let quoted: Vec<String> = self
            .watchlist
            .iter()
            .filter(|s| self.ticks.contains_key(*s))
            .cloned()
            .collect();
        for sym in &quoted {
            self.symbol_spec_or_fetch(sym);
        }

        let mut select_sym: Option<String> = None;
        let mut remove_sym: Option<String> = None;
        let mut reorder: Option<(String, String, bool)> = None;
        let mut move_to_group: Option<(String, Option<usize>)> = None;
        let mut toggle_group: Option<usize> = None;
        let mut delete_group: Option<usize> = None;
        let dragging = egui::DragAndDrop::payload::<String>(ui.ctx());
        let released = ui.input(|i| i.pointer.any_released());
        let group_names: Vec<String> = self.watchlist_groups.iter().map(|g| g.name.clone()).collect();
        let ungrouped: Vec<String> = self
            .watchlist
            .iter()
            .filter(|sym| symbol_group_index(&self.watchlist_groups, sym).is_none())
            .cloned()
            .collect();
        let mut drag_card_width = ui.available_width().max(120.0);

        egui::ScrollArea::vertical()
            .id_salt("right_watchlist_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                ui.spacing_mut().item_spacing.y = 3.0;
                if self.watchlist.is_empty() {
                    ui.weak(s.watchlist.empty_hint);
                }

                let mut render_symbol_card = |ui: &mut egui::Ui,
                                              sym: &str,
                                              cur_group: Option<usize>,
                                              move_to_group: &mut Option<(String, Option<usize>)>| {
                    let d = infer_digits(sym, self.symbol_specs.get(sym).map(|s| s.digits));
                    let tk = self.ticks.get(sym);
                    let bid = tk
                        .map(|t| format!("{:.d$}", t.bid))
                        .unwrap_or_else(|| "—".into());
                    let ask = tk
                        .map(|t| format!("{:.d$}", t.ask))
                        .unwrap_or_else(|| "—".into());
                    let spread = tk.and_then(|t| spread_points(t.bid, t.ask, d));
                    let spread_txt = spread.map_or_else(|| "—".into(), |p| p.to_string());
                    let change = tk.and_then(|t| {
                        daily_change_pct(t.bid, *self.daily_ref_prices.get(sym)?)
                    });
                    let (change_txt, change_sign) = format_change(change);
                    let is_active = sym == self.active_symbol();
                    let is_dragged = dragging.as_deref().map(String::as_str) == Some(sym);

                    let row_w = ui.available_width().max(1.0);
                    drag_card_width = row_w;
                    let (rect, _) =
                        ui.allocate_exact_size(Vec2::new(row_w, 32.0), egui::Sense::hover());
                    let cols = Columns::new(rect);
                    let row_hovered = ui.rect_contains_pointer(rect);
                    let drop_after = dragging
                        .as_deref()
                        .filter(|src| *src != sym && ui.rect_contains_pointer(rect))
                        .and_then(|_| ui.ctx().pointer_latest_pos())
                        .map(|p| p.y >= rect.center().y);
                    let del_rect = egui::Rect::from_center_size(
                        egui::Pos2::new(rect.right() - 9.0, rect.center().y),
                        Vec2::splat(16.0),
                    );
                    let main_rect = egui::Rect::from_min_max(
                        rect.min,
                        egui::Pos2::new(del_rect.left() - 1.0, rect.max.y),
                    );
                    let row_resp = ui.interact(
                        main_rect,
                        ui.scope_id().with(("wl_row", sym)),
                        egui::Sense::click_and_drag(),
                    );
                    if row_resp.drag_started_by(egui::PointerButton::Primary) {
                        egui::DragAndDrop::set_payload(ui.ctx(), sym.to_string());
                    }
                    row_resp.widget_info(|| {
                        egui::WidgetInfo::selected(egui::Role::Button, true, is_active, sym)
                    });

                    let radius = egui::CornerRadius::same(6);
                    if is_dragged {
                        ui.painter().rect_filled(
                            rect,
                            radius,
                            pal.rail_fill.gamma_multiply(0.5),
                        );
                        ui.painter().rect_stroke(
                            rect,
                            radius,
                            Stroke::new(1.2, pal.accent),
                            egui::StrokeKind::Inside,
                        );
                    } else if is_active {
                        ui.painter().rect_filled(rect, radius, pal.selection_bg);
                        ui.painter().rect_stroke(
                            rect,
                            radius,
                            Stroke::new(1.0, pal.accent.gamma_multiply(0.6)),
                            egui::StrokeKind::Inside,
                        );
                        let bar = egui::Rect::from_min_size(
                            rect.min + Vec2::new(2.0, 7.0),
                            Vec2::new(3.0, rect.height() - 14.0),
                        );
                        ui.painter()
                            .rect_filled(bar, egui::CornerRadius::same(2), pal.accent);
                    } else {
                        let fill = if row_hovered {
                            pal.widget_hovered_bg
                        } else {
                            pal.extreme_bg.gamma_multiply(0.55)
                        };
                        ui.painter().rect_filled(rect, radius, fill);
                        ui.painter().rect_stroke(
                            rect,
                            radius,
                            Stroke::new(1.0, pal.chart_border),
                            egui::StrokeKind::Inside,
                        );
                    }

                    let fg = if is_dragged {
                        pal.muted_fg
                    } else {
                        ui.visuals().strong_text_color()
                    };
                    let cy = rect.center().y;
                    let mono = egui::FontId::monospace(12.0);
                    let name_clip = egui::Rect::from_min_max(
                        egui::Pos2::new(rect.left() + 8.0, rect.top()),
                        egui::Pos2::new(cols.name_right - 4.0, rect.bottom()),
                    );
                    ui.painter().with_clip_rect(name_clip).text(
                        egui::Pos2::new(name_clip.left(), cy),
                        egui::Align2::LEFT_CENTER,
                        sym,
                        egui::FontId::proportional(13.0),
                        fg,
                    );
                    ui.painter().text(
                        egui::Pos2::new(cols.bid_right, cy),
                        egui::Align2::RIGHT_CENTER,
                        &bid,
                        mono.clone(),
                        fg,
                    );
                    if let Some(x) = cols.ask_right {
                        ui.painter().text(
                            egui::Pos2::new(x, cy),
                            egui::Align2::RIGHT_CENTER,
                            &ask,
                            mono.clone(),
                            fg,
                        );
                    }
                    if let Some(x) = cols.spread_right {
                        ui.painter().text(
                            egui::Pos2::new(x, cy),
                            egui::Align2::RIGHT_CENTER,
                            &spread_txt,
                            mono,
                            pal.muted_fg,
                        );
                    }
                    if let Some(cell) = cols.change {
                        let col = match change_sign {
                            1 => pal.ok_fg,
                            -1 => pal.err_fg,
                            _ => pal.muted_fg,
                        };
                        let pill = egui::Rect::from_center_size(
                            cell.center(),
                            Vec2::new(cell.width(), 18.0),
                        );
                        ui.painter().rect_filled(
                            pill,
                            egui::CornerRadius::same(9),
                            Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 30),
                        );
                        ui.painter().text(
                            pill.center(),
                            egui::Align2::CENTER_CENTER,
                            &change_txt,
                            egui::FontId::monospace(11.0),
                            col,
                        );
                    }

                    if let Some(after) = drop_after {
                        let y = if after { rect.bottom() } else { rect.top() };
                        ui.painter().hline(rect.x_range(), y, Stroke::new(2.0, pal.accent));
                        if released {
                            if let Some(src) = egui::DragAndDrop::take_payload::<String>(ui.ctx()) {
                                let src_sym = (*src).clone();
                                *move_to_group = Some((src_sym.clone(), cur_group));
                                reorder = Some((src_sym, sym.to_string(), after));
                            }
                        }
                    }

                    if row_hovered && dragging.is_none() {
                        let del_resp = ui.interact(
                            del_rect,
                            ui.scope_id().with(("wl_del", sym)),
                            egui::Sense::click(),
                        );
                        let del_hov = del_resp.hovered();
                        if del_hov {
                            ui.painter().rect_filled(
                                del_rect,
                                3.0,
                                Color32::from_rgba_unmultiplied(pal.err_fg.r(), pal.err_fg.g(), pal.err_fg.b(), 36),
                            );
                        }
                        let x_col = if del_hov { pal.err_fg } else { pal.muted_fg };
                        let xr = del_rect.shrink(4.5);
                        ui.painter().line_segment([xr.left_top(), xr.right_bottom()], Stroke::new(1.4, x_col));
                        ui.painter().line_segment([xr.right_top(), xr.left_bottom()], Stroke::new(1.4, x_col));
                        if del_resp
                            .on_hover_text(remove_from_watchlist_hover(lang, sym))
                            .clicked()
                        {
                            remove_sym = Some(sym.to_string());
                        }
                    }

                    row_resp.context_menu(|ui| {
                        if !group_names.is_empty() {
                            let move_lbl = lang.pick([
                                "Move to Group",
                                "Gruba Taşı",
                                "In Gruppe verschieben",
                                "Déplacer vers le groupe",
                                "Mover al grupo",
                                "Sposta nel gruppo",
                                "Mover para o grupo",
                                "समूह में ले जाएँ",
                                "Переместить в группу",
                                "گروپ میں منتقل کریں",
                            ]);
                            ui.menu_button(move_lbl, |ui| {
                                if cur_group.is_some() {
                                    let ungrp = lang.pick([
                                        "Ungrouped",
                                        "Gruplanmamış",
                                        "Ohne Gruppe",
                                        "Sans groupe",
                                        "Sin grupo",
                                        "Senza gruppo",
                                        "Sem grupo",
                                        "बिना समूह",
                                        "Без группы",
                                        "بغیر گروپ",
                                    ]);
                                    if ui.button(ungrp).clicked() {
                                        *move_to_group = Some((sym.to_string(), None));
                                        ui.close();
                                    }
                                }
                                for (g_idx, g_name) in group_names.iter().enumerate() {
                                    if cur_group != Some(g_idx) && ui.button(g_name).clicked() {
                                        *move_to_group = Some((sym.to_string(), Some(g_idx)));
                                        ui.close();
                                    }
                                }
                            });
                        }
                        if ui.button(remove_symbol_item(lang, sym)).clicked() {
                            remove_sym = Some(sym.to_string());
                            ui.close();
                        }
                    });

                    let hover = format!(
                        "{}\n{}: {}\n{}: {}",
                        watchlist_row_hover(lang, sym, &bid, &ask),
                        s.watchlist.col_spread,
                        spread.map_or_else(|| "—".into(), |p| format!("{p} pt")),
                        s.watchlist.col_change,
                        change_txt,
                    );
                    if row_resp.on_hover_text(hover).clicked() {
                        select_sym = Some(sym.to_string());
                    }
                };

                // Render grouped watchlist sections first.
                let groups_snapshot = self.watchlist_groups.clone();
                for (g_idx, group) in groups_snapshot.iter().enumerate() {
                    let group_frame = egui::Frame::NONE
                        .fill(pal.rail_fill.gamma_multiply(0.75))
                        .stroke(Stroke::new(1.0, pal.chart_border))
                        .corner_radius(egui::CornerRadius::same(6))
                        .inner_margin(egui::Margin::symmetric(5, 4));
                    group_frame.show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        let (hdr_rect, _) = ui.allocate_exact_size(
                            Vec2::new(ui.available_width().max(1.0), 22.0),
                            egui::Sense::hover(),
                        );
                        let hdr_hov = ui.rect_contains_pointer(hdr_rect);
                        let del_g_rect = egui::Rect::from_center_size(
                            egui::Pos2::new(hdr_rect.right() - 9.0, hdr_rect.center().y),
                            Vec2::splat(16.0),
                        );
                        let hdr_main = egui::Rect::from_min_max(
                            hdr_rect.min,
                            egui::Pos2::new(del_g_rect.left() - 2.0, hdr_rect.max.y),
                        );
                        let hdr_resp = ui.interact(
                            hdr_main,
                            ui.scope_id().with(("wl_grp_hdr", g_idx)),
                            egui::Sense::click(),
                        );
                        if dragging.is_some() && hdr_hov {
                            ui.painter().rect_stroke(
                                hdr_rect,
                                egui::CornerRadius::same(4),
                                Stroke::new(1.5, pal.accent),
                                egui::StrokeKind::Inside,
                            );
                            if released {
                                if let Some(src) = egui::DragAndDrop::take_payload::<String>(ui.ctx()) {
                                    move_to_group = Some(((*src).clone(), Some(g_idx)));
                                }
                            }
                        } else if hdr_hov {
                            ui.painter().rect_filled(
                                hdr_rect,
                                egui::CornerRadius::same(4),
                                pal.widget_hovered_bg,
                            );
                        }
                        let arrow = if group.collapsed { "▸" } else { "▾" };
                        ui.painter().text(
                            egui::Pos2::new(hdr_rect.left() + 6.0, hdr_rect.center().y),
                            egui::Align2::LEFT_CENTER,
                            format!("{arrow} {} ({})", group.name, group.symbols.len()),
                            egui::FontId::proportional(12.5),
                            ui.visuals().strong_text_color(),
                        );
                        if hdr_resp.clicked() {
                            toggle_group = Some(g_idx);
                        }
                        if hdr_hov && dragging.is_none() {
                            let del_g_resp = ui.interact(
                                del_g_rect,
                                ui.scope_id().with(("wl_grp_del", g_idx)),
                                egui::Sense::click(),
                            );
                            let x_col = if del_g_resp.hovered() {
                                pal.err_fg
                            } else {
                                pal.muted_fg
                            };
                            let xr = del_g_rect.shrink(4.5);
                            ui.painter().line_segment([xr.left_top(), xr.right_bottom()], Stroke::new(1.4, x_col));
                            ui.painter().line_segment([xr.right_top(), xr.left_bottom()], Stroke::new(1.4, x_col));
                            if del_g_resp
                                .on_hover_text(lang.pick([
                                    "Delete group",
                                    "Grubu sil",
                                    "Gruppe löschen",
                                    "Supprimer le groupe",
                                    "Eliminar grupo",
                                    "Elimina gruppo",
                                    "Excluir grupo",
                                    "समूह हटाएँ",
                                    "Удалить группу",
                                    "گروپ حذف کریں",
                                ]))
                                .clicked()
                            {
                                delete_group = Some(g_idx);
                            }
                        }
                        if !group.collapsed {
                            ui.add_space(2.0);
                            if group.symbols.is_empty() {
                                ui.weak(lang.pick([
                                    "Drag a symbol card here",
                                    "Sembolü buraya sürükleyin",
                                    "Symbolkarte hierher ziehen",
                                    "Glissez un symbole ici",
                                    "Arrastre un símbolo aquí",
                                    "Trascina qui un simbolo",
                                    "Arraste um símbolo aqui",
                                    "सिंबल कार्ड यहाँ खींचें",
                                    "Перетащите сюда карточку символа",
                                    "سمبل کارڈ یہاں گھسیٹیں",
                                ]));
                            } else {
                                for sym in &group.symbols {
                                    render_symbol_card(ui, sym, Some(g_idx), &mut move_to_group);
                                }
                            }
                        }
                    });
                }

                // Render ungrouped symbols (with drop header when groups exist).
                if !groups_snapshot.is_empty() {
                    let (ungrp_rect, _) = ui.allocate_exact_size(
                        Vec2::new(ui.available_width().max(1.0), 20.0),
                        egui::Sense::hover(),
                    );
                    let ungrp_hov = ui.rect_contains_pointer(ungrp_rect);
                    if dragging.is_some() && ungrp_hov {
                        ui.painter().rect_stroke(
                            ungrp_rect,
                            egui::CornerRadius::same(4),
                            Stroke::new(1.5, pal.accent),
                            egui::StrokeKind::Inside,
                        );
                        if released {
                            if let Some(src) = egui::DragAndDrop::take_payload::<String>(ui.ctx()) {
                                move_to_group = Some(((*src).clone(), None));
                            }
                        }
                    }
                    ui.painter().text(
                        egui::Pos2::new(ungrp_rect.left() + 6.0, ungrp_rect.center().y),
                        egui::Align2::LEFT_CENTER,
                        lang.pick([
                            "Ungrouped",
                            "Gruplanmamış",
                            "Ohne Gruppe",
                            "Sans groupe",
                            "Sin grupo",
                            "Senza gruppo",
                            "Sem grupo",
                            "बिना समूह",
                            "Без группы",
                            "بغیر گروپ",
                        ]),
                        egui::FontId::proportional(11.5),
                        pal.muted_fg,
                    );
                }
                for sym in &ungrouped {
                    render_symbol_card(ui, sym, None, &mut move_to_group);
                }
            });

        // Floating card preview following the cursor while dragging a symbol card.
        if let Some(drag_sym) = dragging.as_deref() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
            if let Some(pointer_pos) = ui.ctx().pointer_latest_pos() {
                let d = infer_digits(
                    drag_sym,
                    self.symbol_specs.get(drag_sym).map(|s| s.digits),
                );
                let tk = self.ticks.get(drag_sym);
                let bid = tk.map(|t| format!("{:.d$}", t.bid)).unwrap_or_else(|| "—".into());
                let ask = tk.map(|t| format!("{:.d$}", t.ask)).unwrap_or_else(|| "—".into());
                let card_w = drag_card_width.clamp(160.0, 280.0);
                egui::Area::new(egui::Id::unique("wl_drag_card_preview"))
                    .order(egui::Order::Tooltip)
                    .interactable(false)
                    .fixed_pos(pointer_pos - Vec2::new(card_w * 0.5, 16.0))
                    .show(ui.ctx(), |ui| {
                        egui::Frame::NONE
                            .fill(pal.window_fill)
                            .stroke(Stroke::new(1.5, pal.accent))
                            .corner_radius(egui::CornerRadius::same(6))
                            .inner_margin(egui::Margin::symmetric(10, 6))
                            .shadow(egui::Shadow {
                                offset: [0, 3],
                                blur: 10,
                                spread: 0,
                                color: Color32::from_black_alpha(60),
                            })
                            .show(ui, |ui| {
                                ui.set_width(card_w - 20.0);
                                ui.horizontal(|ui| {
                                    ui.strong(drag_sym);
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            ui.monospace(format!("{bid} / {ask}"));
                                        },
                                    );
                                });
                            });
                    });
            }
        }

        let mut changed = false;
        if let Some(g_idx) = toggle_group {
            if let Some(g) = self.watchlist_groups.get_mut(g_idx) {
                g.collapsed = !g.collapsed;
                changed = true;
            }
        }
        if let Some(g_idx) = delete_group {
            if g_idx < self.watchlist_groups.len() {
                self.watchlist_groups.remove(g_idx);
                changed = true;
            }
        }
        if let Some((sym, target_group)) = move_to_group {
            move_symbol_to_group(&mut self.watchlist_groups, &sym, target_group);
            changed = true;
        }
        if let Some((src, dst, after)) = reorder {
            if reorder_watchlist(&mut self.watchlist, &src, &dst, after) {
                changed = true;
            }
            if let Some(g_idx) = symbol_group_index(&self.watchlist_groups, &dst) {
                if let Some(g) = self.watchlist_groups.get_mut(g_idx) {
                    if reorder_watchlist(&mut g.symbols, &src, &dst, after) {
                        changed = true;
                    }
                }
            }
        }
        if changed {
            save_watchlist_data(&self.watchlist, &self.watchlist_groups);
        }

        if let Some(sym) = remove_sym {
            self.remove_watchlist_symbol(&sym);
        } else if let Some(sym) = select_sym {
            let tf = self.active_timeframe();
            self.switch_symbol_or_tf(sym, tf);
        }
    }

    pub(super) fn render_right_alarms(&mut self, ui: &mut egui::Ui, all_symbols: &[String]) -> Vec<ToolboxAction> {
        let pal = ThemePalette::for_theme(self.theme);
        let lang = self.language;
        let s = self.s();
        let mut actions = Vec::new();
        if self.toolbox_state.alert_symbol.is_empty() {
            self.toolbox_state.alert_symbol = self.active_symbol().to_string();
        }

        egui::Frame::group(ui.style()).show(ui, |ui| {
            egui::ComboBox::from_id_salt("right_alert_sym")
                .selected_text(&self.toolbox_state.alert_symbol)
                .width(ui.available_width())
                .show_ui(ui, |ui| {
                    for s in all_symbols {
                        ui.selectable_value(&mut self.toolbox_state.alert_symbol, s.clone(), s);
                    }
                });

            ui.horizontal(|ui| {
                let input_w = (ui.available_width() - 48.0).max(20.0);
                ui.add(
                    egui::TextEdit::singleline(&mut self.toolbox_state.alert_value)
                        .hint_text(s.alarms.price_value_hint)
                        .desired_width(input_w),
                );
                if ui
                    .small_button(s.alarms.now_btn)
                    .on_hover_text(s.alarms.now_hover)
                    .clicked()
                {
                    if let Some(tk) = self.ticks.get(&self.toolbox_state.alert_symbol) {
                        let d = infer_digits(&self.toolbox_state.alert_symbol, None);
                        self.toolbox_state.alert_value = format!("{:.d$}", tk.bid);
                    }
                }
            });

            ui.add(
                egui::TextEdit::singleline(&mut self.toolbox_state.alert_note)
                    .hint_text(s.alarms.note_hint)
                    .desired_width(f32::INFINITY),
            );

            let priority_roman = |p: u8| match p {
                1 => "I",
                2 => "II",
                3 => "III",
                _ => "II",
            };
            let priority_color = |p: u8| match p {
                1 => pal.err_fg,
                2 => Color32::from_rgb(245, 140, 30),
                _ => Color32::from_rgb(230, 200, 60),
            };
            ui.horizontal(|ui| {
                ui.small(lang.pick([
                    "Priority:",
                    "Öncelik:",
                    "Priorität:",
                    "Priorité :",
                    "Prioridad:",
                    "Priorità:",
                    "Prioridade:",
                    "प्राथमिकता:",
                    "Приоритет:",
                    "ترجیح:",
                ]));
                for p in [1u8, 2, 3] {
                    let selected = self.toolbox_state.alert_priority == p;
                    let lbl = RichText::new(priority_roman(p)).strong().color(priority_color(p));
                    if ui.selectable_label(selected, lbl).clicked() {
                        self.toolbox_state.alert_priority = p;
                        self.toolbox_state.alert_sound =
                            crate::sound::AlarmSoundKind::default_for_priority(p);
                    }
                }
            });
            ui.horizontal(|ui| {
                ui.small(lang.pick([
                    "Sound:",
                    "Ses:",
                    "Ton:",
                    "Son :",
                    "Sonido:",
                    "Suono:",
                    "Som:",
                    "ध्वनि:",
                    "Звук:",
                    "آواز:",
                ]));
                egui::ComboBox::from_id_salt("right_alert_new_sound")
                    .selected_text(self.toolbox_state.alert_sound.label(lang))
                    .width(90.0)
                    .show_ui(ui, |ui| {
                        for kind in crate::sound::AlarmSoundKind::ALL {
                            ui.selectable_value(
                                &mut self.toolbox_state.alert_sound,
                                kind,
                                kind.label(lang),
                            );
                        }
                    });
                if crate::ui_icons::small_icon_button(
                    ui,
                    crate::ui_icons::UiIcon::Play,
                    11.0,
                    ui.visuals().text_color(),
                )
                .on_hover_text(s.alarms.test_sound_hover)
                .clicked()
                {
                    crate::sound::play_alarm_sound_kind(self.toolbox_state.alert_sound);
                }
            });
            ui.horizontal(|ui| {
                use crate::toolbox::AlarmRepeatMode;
                ui.small(lang.pick([
                    "Repeat:",
                    "Tekrar:",
                    "Wiederholen:",
                    "Répéter :",
                    "Repetir:",
                    "Ripeti:",
                    "Repetir:",
                    "दोहराएँ:",
                    "Повтор:",
                    "دہرائیں:",
                ]));
                let is_once = matches!(self.toolbox_state.alert_repeat_mode, AlarmRepeatMode::Once);
                let mut times = self.toolbox_state.alert_repeat_times.max(1);
                let (nx_clicked, nx_changed) = repeat_nx_chip(ui, is_once, &mut times, lang);
                if nx_clicked || nx_changed {
                    self.toolbox_state.alert_repeat_times = times;
                    self.toolbox_state.alert_repeat_mode = AlarmRepeatMode::Once;
                }
                let is_mins = matches!(
                    self.toolbox_state.alert_repeat_mode,
                    AlarmRepeatMode::EveryMinutes(_)
                );
                let mut mins = self.toolbox_state.alert_repeat_minutes.max(1);
                let (m_clicked, m_changed) = repeat_mins_chip(ui, is_mins, &mut mins, lang);
                if m_clicked || m_changed {
                    self.toolbox_state.alert_repeat_minutes = mins;
                    self.toolbox_state.alert_repeat_mode = AlarmRepeatMode::EveryMinutes(mins);
                }
                if ui
                    .selectable_label(
                        matches!(self.toolbox_state.alert_repeat_mode, AlarmRepeatMode::Constant),
                        lang.pick([
                            "Const",
                            "Sürekli",
                            "Dauernd",
                            "Continu",
                            "Continuo",
                            "Continuo",
                            "Contínuo",
                            "लगातार",
                            "Постоянно",
                            "مسلسل",
                        ]),
                    )
                    .clicked()
                {
                    self.toolbox_state.alert_repeat_mode = AlarmRepeatMode::Constant;
                }
            });
            ui.checkbox(
                &mut self.toolbox_state.alert_focus_chart,
                lang.pick([
                    "Bring to front",
                    "Öne Getir",
                    "In den Vordergrund",
                    "Mettre au premier plan",
                    "Traer al frente",
                    "Porta in primo piano",
                    "Trazer para frente",
                    "सामने लाएँ",
                    "На передний план",
                    "سامنے لائیں",
                ]),
            );

            if ui
                .add(egui::Button::new(s.alarms.create_alarm_btn).min_size(Vec2::new(ui.available_width(), 24.0)))
                .clicked()
            {
                if let Ok(val) = self.toolbox_state.alert_value.trim().parse::<f64>() {
                    if val > 0.0 {
                        actions.push(ToolboxAction::AddAlert {
                            symbol: self.toolbox_state.alert_symbol.clone(),
                            value: val,
                            note: self.toolbox_state.alert_note.trim().to_string(),
                        });
                        self.toolbox_state.alert_value.clear();
                        self.toolbox_state.alert_note.clear();
                    }
                }
            }
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let lbl = if self.alarm_sound { s.alarms.sound_on } else { s.alarms.sound_muted };
                let col = if self.alarm_sound { pal.ok_fg } else { pal.muted_fg };
                if ui
                    .small_button(RichText::new(lbl).color(col))
                    .on_hover_text(s.alarms.sound_toggle_hover)
                    .clicked()
                {
                    self.alarm_sound = !self.alarm_sound;
                    self.worker.sync_alarms(&self.alerts, self.alarm_sound);
                }
                if ui
                    .small_button(s.alarms.test_sound_btn)
                    .on_hover_text(s.alarms.test_sound_hover)
                    .clicked()
                {
                    crate::sound::play_alarm_sound_kind(self.toolbox_state.alert_sound);
                }
                if self.worker.has_ringing_alarms()
                    && crate::ui_icons::small_icon_text_button(
                        ui,
                        crate::ui_icons::UiIcon::Stop,
                        11.0,
                        pal.err_fg,
                        RichText::new("Stop").color(pal.err_fg),
                    )
                    .clicked()
                {
                    self.worker.clear_ringing_alarms();
                }
            });
        });

        ui.add_space(4.0);
        egui::Frame::group(ui.style()).show(ui, |ui| {
            let d = &mut self.alarm_display;
            ui.checkbox(&mut d.hide_triggered, s.alarms.hide_triggered);
            ui.checkbox(&mut d.show_line, s.alarms.show_line);
            ui.horizontal(|ui| {
                ui.label(s.alarms.line_style);
                let style_name = |st: Option<crate::theme::LineStyle>| {
                    st.map_or(s.alarms.theme_default, |st| super::shell::line_style_label(st, lang))
                };
                egui::ComboBox::from_id_salt("alarm_line_style")
                    .selected_text(style_name(d.line_style))
                    .show_ui(ui, |ui| {
                        let styles = crate::theme::LineStyle::ALL.map(Some);
                        for st in std::iter::once(None).chain(styles) {
                            ui.selectable_value(&mut d.line_style, st, style_name(st));
                        }
                    });
            });
            ui.horizontal(|ui| {
                ui.label(s.alarms.line_width);
                ui.add(egui::Slider::new(&mut d.line_width, 0.5..=5.0));
            });
            ui.horizontal(|ui| {
                let mut custom = d.line_color.is_some();
                if ui.checkbox(&mut custom, s.alarms.line_color).changed() {
                    d.line_color = custom.then(|| pal.alarm_line.to_array());
                }
                if let Some(c) = &mut d.line_color {
                    ui.color_edit_button_srgba_unmultiplied(c);
                }
            });
        });

        ui.add_space(6.0);
        if self.alerts.is_empty() {
            ui.weak(s.alarms.no_alarms_hint);
            return actions;
        }

        let mut alerts_modified = false;
        let priority_roman = |p: u8| match p {
            1 => "I",
            2 => "II",
            3 => "III",
            _ => "II",
        };
        let priority_color = |p: u8| match p {
            1 => pal.err_fg,
            2 => Color32::from_rgb(245, 140, 30),
            _ => Color32::from_rgb(230, 200, 60),
        };
        egui::ScrollArea::vertical()
            .id_salt("right_alarms_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for a in &mut self.alerts {
                    let card = egui::Frame::group(ui.style())
                        .inner_margin(egui::Margin::symmetric(6, 4))
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            ui.horizontal(|ui| {
                                ui.colored_label(
                                    priority_color(a.priority),
                                    RichText::new(priority_roman(a.priority)).strong(),
                                );
                                ui.strong(&a.symbol);
                                ui.monospace(format!("{} {}", a.condition.label(lang), a.value));
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if crate::ui_icons::small_icon_button(
                                        ui,
                                        crate::ui_icons::UiIcon::Close,
                                        11.0,
                                        ui.visuals().text_color(),
                                    )
                                    .on_hover_text(s.alarms.delete_alarm_hover)
                                    .clicked()
                                    {
                                        actions.push(ToolboxAction::DeleteAlert(a.id));
                                    }
                                    let state_lbl = if a.enabled {
                                        s.alarms.armed_label
                                    } else {
                                        s.alarms.paused_label
                                    };
                                    if crate::toolbox::alarm_pill_toggle(ui, a.enabled, pal.ok_fg, pal.muted_fg)
                                        .on_hover_text(state_lbl)
                                        .clicked()
                                    {
                                        actions.push(ToolboxAction::ToggleAlert(a.id));
                                    }
                                });
                            });
                            ui.horizontal(|ui| {
                                for p in [1u8, 2, 3] {
                                    let lbl = RichText::new(priority_roman(p))
                                        .strong()
                                        .color(priority_color(p));
                                    if ui.selectable_label(a.priority == p, lbl).clicked()
                                        && a.priority != p
                                    {
                                        a.priority = p;
                                        alerts_modified = true;
                                    }
                                }
                                egui::ComboBox::from_id_salt(("alarm_snd", a.id))
                                    .selected_text(a.sound.label(lang))
                                    .width(72.0)
                                    .show_ui(ui, |ui| {
                                        for kind in crate::sound::AlarmSoundKind::ALL {
                                            if ui.selectable_value(&mut a.sound, kind, kind.label(lang)).changed() {
                                                alerts_modified = true;
                                            }
                                        }
                                    });
                                if crate::ui_icons::small_icon_button(
                                    ui,
                                    crate::ui_icons::UiIcon::Play,
                                    11.0,
                                    ui.visuals().text_color(),
                                )
                                .clicked()
                                {
                                    crate::sound::play_alarm_sound_kind(a.sound);
                                }
                            });
                            ui.horizontal(|ui| {
                                use crate::toolbox::AlarmRepeatMode;
                                let is_once = matches!(a.repeat_mode, AlarmRepeatMode::Once);
                                let mut times = a.repeat_times.max(1);
                                let (nx_clicked, nx_changed) = repeat_nx_chip(ui, is_once, &mut times, lang);
                                if nx_clicked || nx_changed {
                                    a.repeat_times = times;
                                    a.repeat_mode = AlarmRepeatMode::Once;
                                    alerts_modified = true;
                                }
                                let is_m = matches!(a.repeat_mode, AlarmRepeatMode::EveryMinutes(_));
                                let mut mins = match a.repeat_mode {
                                    AlarmRepeatMode::EveryMinutes(m) => m.max(1),
                                    _ => 5,
                                };
                                let (m_clicked, m_changed) = repeat_mins_chip(ui, is_m, &mut mins, lang);
                                if m_clicked || m_changed {
                                    a.repeat_mode = AlarmRepeatMode::EveryMinutes(mins);
                                    alerts_modified = true;
                                }
                                if ui
                                    .selectable_label(
                                        matches!(a.repeat_mode, AlarmRepeatMode::Constant),
                                        lang.pick([
                                            "Const",
                                            "Sürekli",
                                            "Dauernd",
                                            "Continu",
                                            "Continuo",
                                            "Continuo",
                                            "Contínuo",
                                            "लगातार",
                                            "Постоянно",
                                            "مسلسل",
                                        ]),
                                    )
                                    .clicked()
                                {
                                    a.repeat_mode = AlarmRepeatMode::Constant;
                                    alerts_modified = true;
                                }
                                if ui
                                    .checkbox(
                                        &mut a.focus_chart,
                                        lang.pick([
                                            "Bring to front",
                                            "Öne Getir",
                                            "In den Vordergrund",
                                            "Mettre au premier plan",
                                            "Traer al frente",
                                            "Porta in primo piano",
                                            "Trazer para frente",
                                            "सामने लाएँ",
                                            "На передний план",
                                            "سامنے لائیں",
                                        ]),
                                    )
                                    .changed()
                                {
                                    alerts_modified = true;
                                }
                            });
                            if !a.note.is_empty() || a.hits > 0 {
                                ui.horizontal(|ui| {
                                    if a.hits > 0 {
                                        ui.small(alarm_hits_line(
                                            lang,
                                            a.hits,
                                            if a.last_triggered.is_empty() { "—" } else { &a.last_triggered },
                                        ));
                                    }
                                    if !a.note.is_empty() {
                                        ui.small(&a.note);
                                    }
                                });
                            }
                        });
                    if card.response.hovered() || ui.rect_contains_pointer(card.response.rect) {
                        self.hovered_alarm_id = Some(a.id);
                    }
                    ui.add_space(2.0);
                }
            });
        if alerts_modified {
            save_alerts(&self.alerts);
            self.worker.sync_alarms(&self.alerts, self.alarm_sound);
        }

        actions
    }

    pub(super) fn render_right_indicators(&mut self, ui: &mut egui::Ui) {
        let pal = ThemePalette::for_theme(self.theme);
        let lang = self.language;
        let query = self.indicator_search.trim().to_lowercase();

        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.indicator_search)
                    .hint_text(lang.pick([
                        "Search indicators (EMA, SMA)...",
                        "Gösterge ara (EMA, SMA)...",
                        "Indikatoren suchen (EMA, SMA)...",
                        "Rechercher (EMA, SMA)...",
                        "Buscar indicadores (EMA, SMA)...",
                        "Cerca indicatori (EMA, SMA)...",
                        "Buscar indicadores (EMA, SMA)...",
                        "इंडिकेटर खोजें (EMA, SMA)...",
                        "Поиск индикаторов (EMA, SMA)...",
                        "انڈیکیٹرز تلاش کریں (EMA, SMA)...",
                    ]))
                    .desired_width(ui.available_width() - 28.0),
            );
            if !self.indicator_search.is_empty()
                && crate::ui_icons::small_icon_button(
                    ui,
                    crate::ui_icons::UiIcon::Close,
                    11.0,
                    ui.visuals().text_color(),
                )
                .clicked()
            {
                self.indicator_search.clear();
            }
        });
        ui.add_space(6.0);

        let catalog_matches: Vec<crate::indicators::IndicatorKind> =
            crate::indicators::IndicatorKind::ALL
                .iter()
                .copied()
                .filter(|k| {
                    query.is_empty()
                        || k.short_name().to_lowercase().contains(&query)
                        || k.full_name(lang).to_lowercase().contains(&query)
                        || k.full_name(Language::English).to_lowercase().contains(&query)
                })
                .collect();

        let vol_matches = query.is_empty()
            || "vol".contains(&query)
            || "volume".contains(&query)
            || "hacim".contains(&query);

        if catalog_matches.is_empty() && !vol_matches {
            ui.weak(lang.pick([
                "No matching indicators.",
                "Eşleşen gösterge bulunamadı.",
                "Keine passenden Indikatoren.",
                "Aucun indicateur correspondant.",
                "No hay indicadores coincidentes.",
                "Nessun indicatore corrispondente.",
                "Nenhum indicador encontrado.",
                "कोई मेल खाता इंडिकेटर नहीं।",
                "Подходящих индикаторов нет.",
                "کوئی مماثل انڈیکیٹر نہیں۔",
            ]));
        } else {
            if vol_matches {
                ui.horizontal(|ui| {
                    ui.strong("VOL");
                    ui.weak(lang.pick([
                        "Volume",
                        "Hacim",
                        "Volumen",
                        "Volume",
                        "Volumen",
                        "Volume",
                        "Volume",
                        "वॉल्यूम",
                        "Объём",
                        "والیوم",
                    ]));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let lbl = if self.show_volume {
                            lang.pick([
                                "On",
                                "Açık",
                                "Ein",
                                "Activé",
                                "Sí",
                                "Attivo",
                                "Ligado",
                                "चालू",
                                "Вкл.",
                                "آن",
                            ])
                        } else {
                            lang.pick([
                                "Off",
                                "Kapalı",
                                "Aus",
                                "Désactivé",
                                "No",
                                "Disattivo",
                                "Desligado",
                                "बंद",
                                "Выкл.",
                                "آف",
                            ])
                        };
                        ui.toggle_value(&mut self.show_volume, lbl);
                    });
                });
            }
            for kind in catalog_matches {
                ui.horizontal(|ui| {
                    ui.strong(kind.short_name());
                    ui.weak(kind.full_name(lang));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let add_lbl = lang.pick([
                            "+ Add",
                            "+ Ekle",
                            "+ Neu",
                            "+ Ajouter",
                            "+ Añadir",
                            "+ Aggiungi",
                            "+ Adicionar",
                            "+ जोड़ें",
                            "+ Добавить",
                            "+ شامل کریں",
                        ]);
                        if ui.small_button(add_lbl).clicked() {
                            let id = self.next_indicator_id;
                            self.next_indicator_id += 1;
                            let count_same = self
                                .indicators
                                .iter()
                                .filter(|i| i.kind == kind)
                                .count();
                            let default_period = match (kind, count_same) {
                                (crate::indicators::IndicatorKind::Ema, 0) => 20,
                                (crate::indicators::IndicatorKind::Ema, 1) => 50,
                                (crate::indicators::IndicatorKind::Ema, _) => 200,
                                (crate::indicators::IndicatorKind::Sma, 0) => 20,
                                (crate::indicators::IndicatorKind::Sma, _) => 50,
                                (crate::indicators::IndicatorKind::BollingerBands, _) => 20,
                                (crate::indicators::IndicatorKind::Rsi, _) => 14,
                                (crate::indicators::IndicatorKind::Macd, _) => 12,
                            };
                            let c = match kind {
                                crate::indicators::IndicatorKind::Rsi => {
                                    egui::Color32::from_rgb(168, 85, 247)
                                }
                                crate::indicators::IndicatorKind::Macd => pal.ema20,
                                _ => match count_same % 3 {
                                    0 => pal.ema20,
                                    1 => pal.ema50,
                                    _ => pal.accent,
                                },
                            };
                            self.indicators.push(crate::indicators::ChartIndicator {
                                id,
                                kind,
                                enabled: true,
                                period: default_period,
                                color: c.to_array(),
                                line_width: 1.5,
                                deviations: 2.0,
                                slow_period: 26,
                                signal_period: 9,
                            });
                            self.editing_indicator_id = Some(id);
                        }
                    });
                });
            }
        }

        ui.add_space(6.0);
        ui.separator();
        ui.add_space(4.0);

        if self.indicators.is_empty() {
            ui.vertical_centered(|ui| {
                ui.add_space(12.0);
                ui.weak(lang.pick([
                    "No indicators on chart.",
                    "Eklenmiş gösterge yok.",
                    "Keine Indikatoren im Chart.",
                    "Aucun indicateur sur le graphique.",
                    "No hay indicadores en el gráfico.",
                    "Nessun indicatore sul grafico.",
                    "Nenhum indicador no gráfico.",
                    "चार्ट पर कोई इंडिकेटर नहीं।",
                    "На графике нет индикаторов.",
                    "چارٹ پر کوئی انڈیکیٹر نہیں۔",
                ]));
            });
            return;
        }

        let mut remove_id: Option<u64> = None;
        let editing_id = &mut self.editing_indicator_id;
        let dynamic_calc = self.dynamic_indicator_calculation;
        let draft_slot = &mut self.indicator_draft;
        if dynamic_calc || editing_id.is_none() {
            *draft_slot = None;
        }
        egui::ScrollArea::vertical()
            .id_salt("indicators_active_list")
            .show(ui, |ui| {
                for ind in &mut self.indicators {
                    let is_editing = *editing_id == Some(ind.id);
                    ui.group(|ui| {
                        ui.horizontal(|ui| {
                            ui.checkbox(&mut ind.enabled, "");
                            let [r, g, b, a] = ind.color;
                            let sw = egui::Color32::from_rgba_unmultiplied(r, g, b, a);
                            let (swatch_rect, _) = ui.allocate_exact_size(
                                egui::vec2(10.0, 10.0),
                                egui::Sense::hover(),
                            );
                            ui.painter().circle_filled(swatch_rect.center(), 4.5, sw);
                            ui.label(format!("{} ({})", ind.kind.short_name(), ind.period));

                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if crate::ui_icons::small_icon_button(
                                    ui,
                                    crate::ui_icons::UiIcon::Trash,
                                    12.0,
                                    ui.visuals().text_color(),
                                )
                                .clicked()
                                {
                                    remove_id = Some(ind.id);
                                }
                                let cfg_btn = ui.add(
                                    egui::Button::image(crate::ui_icons::svg_image(
                                        crate::ui_icons::UiIcon::Settings,
                                        12.0,
                                        ui.visuals().text_color(),
                                    ))
                                    .selected(is_editing)
                                    .small(),
                                );
                                if cfg_btn.clicked() {
                                    *editing_id = if is_editing { None } else { Some(ind.id) };
                                }
                            });
                        });

                        if *editing_id == Some(ind.id) {
                            ui.add_space(4.0);
                            let ind_id = ind.id;
                            let target: &mut crate::indicators::ChartIndicator = if dynamic_calc {
                                ind
                            } else {
                                let d = draft_slot.get_or_insert_with(|| ind.clone());
                                if d.id != ind_id {
                                    *d = ind.clone();
                                }
                                d
                            };
                            let mut any_editing = false;
                            egui::Grid::new(("ind_cfg", ind_id))
                                .num_columns(2)
                                .spacing([8.0, 4.0])
                                .show(ui, |ui| {
                                    ui.label(if target.kind == crate::indicators::IndicatorKind::Macd {
                                        "Fast"
                                    } else {
                                        lang.pick([
                                            "Period",
                                            "Periyot",
                                            "Periode",
                                            "Période",
                                            "Periodo",
                                            "Periodo",
                                            "Período",
                                            "अवधि",
                                            "Период",
                                            "پیریڈ",
                                        ])
                                    });
                                    let mut p = target.period as u32;
                                    let p_resp = ui.add(
                                        egui::DragValue::new(&mut p).range(1..=1000).speed(1.0),
                                    );
                                    if p_resp.changed() {
                                        target.period = p as usize;
                                    }
                                    any_editing |= p_resp.dragged() || p_resp.has_focus();
                                    ui.end_row();

                                    if target.kind == crate::indicators::IndicatorKind::Macd {
                                        ui.label("Slow");
                                        let mut sp = target.slow_period as u32;
                                        let sp_resp = ui.add(
                                            egui::DragValue::new(&mut sp).range(2..=1000).speed(1.0),
                                        );
                                        if sp_resp.changed() {
                                            target.slow_period = sp as usize;
                                        }
                                        any_editing |= sp_resp.dragged() || sp_resp.has_focus();
                                        ui.end_row();

                                        ui.label("Signal");
                                        let mut sg = target.signal_period as u32;
                                        let sg_resp = ui.add(
                                            egui::DragValue::new(&mut sg).range(1..=200).speed(1.0),
                                        );
                                        if sg_resp.changed() {
                                            target.signal_period = sg as usize;
                                        }
                                        any_editing |= sg_resp.dragged() || sg_resp.has_focus();
                                        ui.end_row();
                                    }

                                    ui.label(lang.pick([
                                        "Color",
                                        "Renk",
                                        "Farbe",
                                        "Couleur",
                                        "Color",
                                        "Colore",
                                        "Cor",
                                        "रंग",
                                        "Цвет",
                                        "رنگ",
                                    ]));
                                    let mut c32 = egui::Color32::from_rgba_unmultiplied(
                                        target.color[0],
                                        target.color[1],
                                        target.color[2],
                                        target.color[3],
                                    );
                                    let c_resp = ui.color_edit_button_srgba(&mut c32);
                                    if c_resp.changed() {
                                        target.color = c32.to_array();
                                    }
                                    any_editing |= c_resp.dragged() || c_resp.has_focus();
                                    ui.end_row();

                                    ui.label(lang.pick([
                                        "Width",
                                        "Kalınlık",
                                        "Breite",
                                        "Épaisseur",
                                        "Grosor",
                                        "Spessore",
                                        "Espessura",
                                        "मोटाई",
                                        "Толщина",
                                        "موٹائی",
                                    ]));
                                    let w_resp = ui.add(
                                        egui::DragValue::new(&mut target.line_width)
                                            .range(0.5..=8.0)
                                            .speed(0.1)
                                            .fixed_decimals(1),
                                    );
                                    any_editing |= w_resp.dragged() || w_resp.has_focus();
                                    ui.end_row();

                                    if target.kind == crate::indicators::IndicatorKind::BollingerBands
                                    {
                                        ui.label(lang.pick([
                                            "Deviations",
                                            "Sapma",
                                            "Abweichungen",
                                            "Écarts-types",
                                            "Desviaciones",
                                            "Deviazioni",
                                            "Desvios",
                                            "विचलन",
                                            "Отклонения",
                                            "انحراف",
                                        ]));
                                        let d_resp = ui.add(
                                            egui::DragValue::new(&mut target.deviations)
                                                .range(0.1..=10.0)
                                                .speed(0.1)
                                                .fixed_decimals(1),
                                        );
                                        any_editing |= d_resp.dragged() || d_resp.has_focus();
                                        ui.end_row();
                                    }
                                });
                            if !dynamic_calc {
                                let pointer_down = ui.ctx().input(|i| i.pointer.any_down());
                                if !any_editing && !pointer_down {
                                    if let Some(d) = draft_slot.as_ref() {
                                        if d != ind {
                                            *ind = d.clone();
                                        }
                                    }
                                }
                            }
                        }
                    });
                }
            });

        if let Some(id) = remove_id {
            self.indicators.retain(|i| i.id != id);
            if self.editing_indicator_id == Some(id) {
                self.editing_indicator_id = None;
            }
        }
    }

    pub(super) fn render_right_drawings(&mut self, ui: &mut egui::Ui) {
        let pal = ThemePalette::for_theme(self.theme);
        let lang = self.language;
        let active_sym = self.active_symbol().to_string();
        let digits = self.active_pane().digits.clamp(0, 8);
        let show_drawings = self.active_pane().chart_state.drawings.show_drawings;
        let selected_id = self.active_pane().chart_state.drawings.selected_id;
        let drawings = self
            .active_pane()
            .chart_state
            .drawings
            .drawings_for(&active_sym)
            .to_vec();
        let groups = self
            .active_pane()
            .chart_state
            .drawings
            .groups_for(&active_sym);

        let mut toggle_show: Option<bool> = None;
        let mut clear_active = false;
        let mut create_group = false;
        let mut select_id: Option<u64> = None;
        let mut delete_id: Option<u64> = None;
        let mut toggle_group_collapse: Option<String> = None;
        let mut toggle_group_hidden: Option<String> = None;
        let mut delete_group: Option<String> = None;
        let mut rename_group: Option<(String, String)> = None;
        let mut move_to_group: Option<(u64, Option<String>)> = None;
        let mut reorder_to: Option<(u64, u64, bool, Option<String>)> = None;

        ui.horizontal(|ui| {
            ui.strong(format!("{active_sym} ({})", drawings.len()));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if !drawings.is_empty() {
                    let clear_lbl = lang.pick([
                        "Clear",
                        "Temizle",
                        "Leeren",
                        "Effacer",
                        "Borrar",
                        "Cancella",
                        "Limpar",
                        "साफ़ करें",
                        "Очистить",
                        "صاف کریں",
                    ]);
                    if ui.small_button(clear_lbl).clicked() {
                        clear_active = true;
                    }
                }
                let grp_lbl = lang.pick([
                    "+ Group",
                    "+ Grup",
                    "+ Gruppe",
                    "+ Groupe",
                    "+ Grupo",
                    "+ Gruppo",
                    "+ Grupo",
                    "+ समूह",
                    "+ Группа",
                    "+ گروپ",
                ]);
                if ui.small_button(grp_lbl).clicked() {
                    create_group = true;
                }
                let mut visible = show_drawings;
                let show_lbl = lang.pick([
                    "Show",
                    "Göster",
                    "Anzeigen",
                    "Afficher",
                    "Mostrar",
                    "Mostra",
                    "Mostrar",
                    "दिखाएँ",
                    "Показать",
                    "دکھائیں",
                ]);
                if ui.checkbox(&mut visible, show_lbl).changed() {
                    toggle_show = Some(visible);
                }
            });
        });
        ui.separator();

        let rename_state_id = ui.scope_id().with(("dr_grp_rename", active_sym.as_str()));
        let mut renaming: Option<(String, String)> =
            ui.ctx().data_mut(|d| d.get_temp(rename_state_id));

        let dragging_id = egui::DragAndDrop::payload::<u64>(ui.ctx()).map(|p| *p);
        let pointer_released = ui.input(|i| i.pointer.any_released());

        egui::ScrollArea::vertical()
            .id_salt("right_drawings_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if drawings.is_empty() && groups.is_empty() {
                    let empty_msg = lang
                        .pick([
                            "No drawings on {}.",
                            "{} üzerinde çizim yok.",
                            "Keine Zeichnungen auf {}.",
                            "Aucun dessin sur {}.",
                            "No hay dibujos en {}.",
                            "Nessun disegno su {}.",
                            "Nenhum desenho em {}.",
                            "{} पर कोई ड्रॉइंग नहीं।",
                            "На {} нет рисунков.",
                            "{} پر کوئی ڈرائنگ نہیں۔",
                        ])
                        .replace("{}", &active_sym);
                    ui.colored_label(pal.muted_fg, empty_msg);
                    return;
                }

                ui.spacing_mut().item_spacing.y = 2.0;

                for group_name in &groups {
                    let is_collapsed = self
                        .active_pane()
                        .chart_state
                        .drawings
                        .is_group_collapsed(&active_sym, group_name);
                    let is_hidden = self
                        .active_pane()
                        .chart_state
                        .drawings
                        .is_group_hidden(&active_sym, group_name);
                    let group_items: Vec<_> = drawings
                        .iter()
                        .filter(|d| d.group.as_deref() == Some(group_name.as_str()))
                        .collect();

                    let row_w = ui.available_width();
                    let (hdr_rect, _) =
                        ui.allocate_exact_size(Vec2::new(row_w, 22.0), egui::Sense::hover());
                    let drop_hover =
                        dragging_id.is_some() && ui.rect_contains_pointer(hdr_rect);

                    ui.painter().rect_filled(hdr_rect, 3.0, pal.rail_fill);
                    if drop_hover {
                        ui.painter().rect_stroke(
                            hdr_rect,
                            3.0,
                            Stroke::new(1.5, pal.accent),
                            egui::StrokeKind::Inside,
                        );
                        if pointer_released {
                            if let Some(pid) = egui::DragAndDrop::take_payload::<u64>(ui.ctx()) {
                                move_to_group = Some((*pid, Some(group_name.clone())));
                            }
                        }
                    }

                    let mut hdr_ui = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(hdr_rect.shrink2(Vec2::new(4.0, 1.0)))
                            .layout(egui::Layout::left_to_right(egui::Align::Center)),
                    );
                    hdr_ui.spacing_mut().item_spacing.x = 4.0;
                    let arrow = if is_collapsed {
                        crate::ui_icons::UiIcon::ChevronRight
                    } else {
                        crate::ui_icons::UiIcon::ChevronDown
                    };
                    let hdr_fg = hdr_ui.visuals().text_color();
                    if crate::ui_icons::small_icon_button(&mut hdr_ui, arrow, 12.0, hdr_fg).clicked() {
                        toggle_group_collapse = Some(group_name.clone());
                    }

                    let editing_this = renaming
                        .as_ref()
                        .is_some_and(|(old, _)| old == group_name);
                    if editing_this {
                        let mut commit_rename = false;
                        if let Some((ref old, ref mut draft)) = renaming {
                            let ed = hdr_ui.add(
                                egui::TextEdit::singleline(draft)
                                    .desired_width((hdr_rect.width() - 95.0).max(50.0)),
                            );
                            if ed.lost_focus() || hdr_ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                                rename_group = Some((old.clone(), draft.clone()));
                                commit_rename = true;
                            }
                        }
                        if commit_rename {
                            renaming = None;
                        }
                    } else {
                        let title_col = if is_hidden {
                            pal.muted_fg
                        } else {
                            ui.visuals().strong_text_color()
                        };
                        let title_lbl = hdr_ui.add(
                            egui::Label::new(
                                RichText::new(format!("{group_name} ({})", group_items.len()))
                                    .size(11.5)
                                    .strong()
                                    .color(title_col),
                            )
                            .sense(egui::Sense::click()),
                        );
                        if title_lbl.double_clicked() {
                            renaming = Some((group_name.clone(), group_name.clone()));
                        } else if title_lbl.clicked() {
                            toggle_group_collapse = Some(group_name.clone());
                        }
                    }

                    hdr_ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let ungroup_tip = lang.pick([
                            "Remove group (keeps drawings)",
                            "Grubu kaldır (çizimler korunur)",
                            "Gruppe entfernen (Zeichnungen bleiben)",
                            "Supprimer le groupe (dessins conservés)",
                            "Quitar grupo (conserva los dibujos)",
                            "Rimuovi gruppo (mantiene i disegni)",
                            "Remover grupo (mantém os desenhos)",
                            "समूह हटाएँ (ड्रॉइंग बनी रहेंगी)",
                            "Удалить группу (рисунки останутся)",
                            "گروپ ہٹائیں (ڈرائنگز برقرار رہیں گی)",
                        ]);
                        if crate::ui_icons::small_icon_button(
                            ui,
                            crate::ui_icons::UiIcon::Close,
                            11.0,
                            ui.visuals().text_color(),
                        )
                        .on_hover_text(ungroup_tip)
                        .clicked()
                        {
                            delete_group = Some(group_name.clone());
                        }
                        if crate::ui_icons::small_icon_button(
                            ui,
                            crate::ui_icons::UiIcon::Edit,
                            12.0,
                            ui.visuals().text_color(),
                        )
                        .clicked()
                        {
                            renaming = Some((group_name.clone(), group_name.clone()));
                        }
                        let (eye_icon, eye_col) = if is_hidden {
                            (crate::ui_icons::UiIcon::EyeOff, pal.muted_fg)
                        } else {
                            (crate::ui_icons::UiIcon::Eye, pal.ok_fg)
                        };
                        if crate::ui_icons::small_icon_button(ui, eye_icon, 13.0, eye_col).clicked()
                        {
                            toggle_group_hidden = Some(group_name.clone());
                        }
                    });

                    if !is_collapsed {
                        for d in group_items {
                            let row_act = render_compact_drawing_row(
                                ui,
                                d,
                                selected_id == Some(d.id),
                                dragging_id,
                                pointer_released,
                                digits,
                                10.0,
                                lang,
                                &pal,
                            );
                            if row_act.deleted {
                                delete_id = Some(d.id);
                            } else if row_act.clicked {
                                select_id = Some(d.id);
                            }
                            if let Some((src, dst, after)) = row_act.dropped_on {
                                reorder_to = Some((src, dst, after, d.group.clone()));
                            }
                        }
                    }
                }

                let ungrouped: Vec<_> = drawings
                    .iter()
                    .filter(|d| d.group.is_none())
                    .collect();

                if !groups.is_empty() {
                    let row_w = ui.available_width();
                    let (ung_rect, _) =
                        ui.allocate_exact_size(Vec2::new(row_w, 20.0), egui::Sense::hover());
                    let drop_hover =
                        dragging_id.is_some() && ui.rect_contains_pointer(ung_rect);
                    if drop_hover {
                        ui.painter().rect_filled(ung_rect, 3.0, pal.rail_fill);
                        ui.painter().rect_stroke(
                            ung_rect,
                            3.0,
                            Stroke::new(1.5, pal.accent),
                            egui::StrokeKind::Inside,
                        );
                        if pointer_released {
                            if let Some(pid) = egui::DragAndDrop::take_payload::<u64>(ui.ctx()) {
                                move_to_group = Some((*pid, None));
                            }
                        }
                    }
                    let ung_lbl = format!(
                        "{} ({})",
                        lang.pick([
                            "Ungrouped",
                            "Grupsuz",
                            "Ohne Gruppe",
                            "Sans groupe",
                            "Sin grupo",
                            "Senza gruppo",
                            "Sem grupo",
                            "बिना समूह",
                            "Без группы",
                            "بغیر گروپ",
                        ]),
                        ungrouped.len()
                    );
                    ui.painter().text(
                        egui::Pos2::new(ung_rect.left() + 4.0, ung_rect.center().y),
                        egui::Align2::LEFT_CENTER,
                        ung_lbl,
                        egui::FontId::proportional(10.5),
                        pal.muted_fg,
                    );
                }

                for d in ungrouped {
                    let row_act = render_compact_drawing_row(
                        ui,
                        d,
                        selected_id == Some(d.id),
                        dragging_id,
                        pointer_released,
                        digits,
                        0.0,
                        lang,
                        &pal,
                    );
                    if row_act.deleted {
                        delete_id = Some(d.id);
                    } else if row_act.clicked {
                        select_id = Some(d.id);
                    }
                    if let Some((src, dst, after)) = row_act.dropped_on {
                        reorder_to = Some((src, dst, after, None));
                    }
                }
            });

        if let Some(drag_id) = dragging_id {
            if let (Some(d), Some(pos)) = (
                drawings.iter().find(|d| d.id == drag_id),
                ui.ctx().pointer_latest_pos(),
            ) {
                let title = drawing_tool_label(lang, geometry_tool(&d.geometry));
                egui::Area::new(ui.scope_id().with("dr_drag_preview"))
                    .order(egui::Order::Tooltip)
                    .fixed_pos(pos + Vec2::new(12.0, 12.0))
                    .interactable(false)
                    .show(ui.ctx(), |ui| {
                        egui::Frame::popup(ui.style()).show(ui, |ui| {
                            ui.small(title);
                        });
                    });
            }
        }

        ui.ctx().data_mut(|d| {
            if let Some(r) = renaming {
                d.insert_temp(rename_state_id, r);
            } else {
                d.remove::<(String, String)>(rename_state_id);
            }
        });

        if let Some(vis) = toggle_show {
            for pane in &mut self.panes {
                pane.chart_state.drawings.show_drawings = vis;
            }
        }
        if create_group {
            let new_name = self.active_pane_mut().chart_state.drawings.create_group(&active_sym);
            for pane in &mut self.panes {
                if pane.symbol == active_sym {
                    let groups = pane
                        .chart_state
                        .drawings
                        .groups_by_symbol
                        .entry(active_sym.clone())
                        .or_default();
                    if !groups.iter().any(|g| g == &new_name) {
                        groups.push(new_name.clone());
                    }
                }
            }
        }
        if let Some(g) = toggle_group_collapse {
            for pane in &mut self.panes {
                if pane.symbol == active_sym {
                    pane.chart_state.drawings.toggle_group_collapsed(&active_sym, &g);
                }
            }
        }
        if let Some(g) = toggle_group_hidden {
            for pane in &mut self.panes {
                if pane.symbol == active_sym {
                    pane.chart_state.drawings.toggle_group_hidden(&active_sym, &g);
                }
            }
        }
        let mut drawings_changed = false;
        if let Some(g) = delete_group {
            for pane in &mut self.panes {
                if pane.symbol == active_sym {
                    pane.chart_state.drawings.delete_group(&active_sym, &g);
                }
            }
            drawings_changed = true;
        }
        if let Some((old, new_name)) = rename_group {
            for pane in &mut self.panes {
                if pane.symbol == active_sym {
                    pane.chart_state.drawings.rename_group(&active_sym, &old, &new_name);
                }
            }
            drawings_changed = true;
        }
        if let Some((id, target_group)) = move_to_group {
            for pane in &mut self.panes {
                if pane.symbol == active_sym {
                    pane.chart_state
                        .drawings
                        .set_drawing_group(&active_sym, id, target_group.clone());
                }
            }
            drawings_changed = true;
        }
        if let Some((src_id, dst_id, insert_after, target_group)) = reorder_to {
            for pane in &mut self.panes {
                if pane.symbol == active_sym {
                    pane.chart_state.drawings.reorder_drawing(
                        &active_sym,
                        src_id,
                        dst_id,
                        insert_after,
                        target_group.clone(),
                    );
                }
            }
            drawings_changed = true;
        }
        if let Some(id) = select_id {
            for pane in &mut self.panes {
                if pane.symbol == active_sym {
                    pane.chart_state.drawings.selected_id = Some(id);
                }
            }
        }
        if let Some(id) = delete_id {
            for pane in &mut self.panes {
                if pane.symbol == active_sym {
                    if let Some(list) = pane.chart_state.drawings.drawings_by_symbol.get_mut(&active_sym) {
                        list.retain(|d| d.id != id);
                    }
                    if pane.chart_state.drawings.selected_id == Some(id) {
                        pane.chart_state.drawings.selected_id = None;
                    }
                    pane.chart_state.drawings.active_drag = None;
                }
            }
            drawings_changed = true;
        }
        if clear_active {
            for pane in &mut self.panes {
                if pane.symbol == active_sym {
                    pane.chart_state.drawings.clear_symbol(&active_sym);
                }
            }
            drawings_changed = true;
        }
        if drawings_changed {
            let updated = self
                .active_pane()
                .chart_state
                .drawings
                .drawings_for(&active_sym)
                .to_vec();
            self.sync_drawings_for_symbol(&active_sym, &updated);
        }
    }
}

struct DrawingRowAction {
    clicked: bool,
    deleted: bool,
    dropped_on: Option<(u64, u64, bool)>,
}

fn render_compact_drawing_row(
    ui: &mut egui::Ui,
    d: &crate::drawings::ChartDrawing,
    is_selected: bool,
    dragging_id: Option<u64>,
    pointer_released: bool,
    digits: usize,
    indent: f32,
    lang: Language,
    pal: &ThemePalette,
) -> DrawingRowAction {
    let title = drawing_tool_label(lang, geometry_tool(&d.geometry));
    let detail = format_drawing_summary(&d.geometry, digits);
    let row_w = ui.available_width();
    let (full_rect, _) = ui.allocate_exact_size(Vec2::new(row_w, 22.0), egui::Sense::hover());
    let row_rect = egui::Rect::from_min_max(
        egui::Pos2::new((full_rect.left() + indent).min(full_rect.right()), full_rect.top()),
        full_rect.right_bottom(),
    );
    let hovered = ui.rect_contains_pointer(row_rect);

    if is_selected {
        ui.painter()
            .rect_filled(row_rect, 3.0, ui.visuals().selection.bg_fill);
    } else if hovered {
        ui.painter()
            .rect_filled(row_rect, 3.0, ui.visuals().widgets.hovered.bg_fill);
    }

    let mut dropped_on = None;
    if let Some(drag_id) = dragging_id.filter(|&id| id != d.id) {
        if let Some(pos) = ui.ctx().pointer_latest_pos().filter(|p| row_rect.contains(*p)) {
            let insert_after = pos.y >= row_rect.center().y;
            let line_y = if insert_after { row_rect.bottom() } else { row_rect.top() };
            ui.painter().line_segment(
                [
                    egui::Pos2::new(row_rect.left(), line_y),
                    egui::Pos2::new(row_rect.right(), line_y),
                ],
                Stroke::new(2.0, pal.accent),
            );
            ui.painter().circle_filled(
                egui::Pos2::new(row_rect.left() + 2.0, line_y),
                2.5,
                pal.accent,
            );
            if pointer_released {
                if let Some(pid) = egui::DragAndDrop::take_payload::<u64>(ui.ctx()) {
                    dropped_on = Some((*pid, d.id, insert_after));
                } else {
                    dropped_on = Some((drag_id, d.id, insert_after));
                }
            }
        }
    }

    let del_rect = egui::Rect::from_min_size(
        egui::Pos2::new(row_rect.right() - 20.0, row_rect.top() + 2.0),
        Vec2::splat(18.0),
    );
    let main_rect = egui::Rect::from_min_max(
        row_rect.min,
        egui::Pos2::new(del_rect.left() - 2.0, row_rect.bottom()),
    );
    let row_resp = ui.interact(
        main_rect,
        ui.scope_id().with(("dr_row", d.id)),
        egui::Sense::click_and_drag(),
    );
    if row_resp.drag_started() {
        egui::DragAndDrop::set_payload(ui.ctx(), d.id);
    }

    ui.painter().circle_filled(
        egui::Pos2::new(main_rect.left() + 8.0, main_rect.center().y),
        3.5,
        d.color,
    );

    let label_text = if detail.is_empty() {
        title.to_string()
    } else {
        format!("{title}  {detail}")
    };
    let text_rect = egui::Rect::from_min_max(
        egui::Pos2::new(main_rect.left() + 16.0, main_rect.top()),
        main_rect.right_bottom(),
    );
    let text_col = if is_selected {
        ui.visuals().strong_text_color()
    } else {
        ui.visuals().text_color()
    };
    let galley = ui.fonts_mut(|f| {
        f.layout_no_wrap(label_text.clone(), egui::FontId::proportional(11.5), text_col)
    });
    let pos = egui::Pos2::new(text_rect.left(), text_rect.center().y - 0.5 * galley.size().y);
    ui.painter().with_clip_rect(text_rect).galley(pos, galley, text_col);

    let del_resp = ui.interact(
        del_rect,
        ui.scope_id().with(("dr_del", d.id)),
        egui::Sense::click(),
    );
    let del_hov = del_resp.hovered();
    if del_hov {
        ui.painter().rect_filled(
            del_rect,
            3.0,
            Color32::from_rgba_unmultiplied(pal.err_fg.r(), pal.err_fg.g(), pal.err_fg.b(), 36),
        );
    }
    let x_col = if del_hov { pal.err_fg } else { pal.muted_fg };
    let xr = del_rect.shrink(4.5);
    ui.painter().line_segment([xr.left_top(), xr.right_bottom()], Stroke::new(1.3, x_col));
    ui.painter().line_segment([xr.right_top(), xr.left_bottom()], Stroke::new(1.3, x_col));

    let deleted = del_resp.clicked();
    let clicked = !deleted && row_resp.on_hover_text(label_text).clicked();
    DrawingRowAction {
        clicked,
        deleted,
        dropped_on,
    }
}

fn geometry_tool(geom: &DrawingGeometry) -> DrawingTool {
    match geom {
        DrawingGeometry::TrendLine { .. } => DrawingTool::TrendLine,
        DrawingGeometry::Ray { .. } => DrawingTool::Ray,
        DrawingGeometry::HorizontalLine { .. } => DrawingTool::HorizontalLine,
        DrawingGeometry::VerticalLine { .. } => DrawingTool::VerticalLine,
        DrawingGeometry::Channel { .. } => DrawingTool::Channel,
        DrawingGeometry::FibRetracement { .. } => DrawingTool::FibRetracement,
        DrawingGeometry::Rectangle { .. } => DrawingTool::Rectangle,
        DrawingGeometry::Brush { .. } => DrawingTool::Brush,
        DrawingGeometry::TradeSetup { is_long: true, .. } => DrawingTool::LongSetup,
        DrawingGeometry::TradeSetup { is_long: false, .. } => DrawingTool::ShortSetup,
        DrawingGeometry::ExtendedLine { .. } => DrawingTool::ExtendedLine,
        DrawingGeometry::HorizontalRay { .. } => DrawingTool::HorizontalRay,
        DrawingGeometry::CrossLine { .. } => DrawingTool::CrossLine,
        DrawingGeometry::FibExtension { .. } => DrawingTool::FibExtension,
        DrawingGeometry::PriceRange { .. } => DrawingTool::PriceRange,
        DrawingGeometry::Ellipse { .. } => DrawingTool::Ellipse,
        DrawingGeometry::Triangle { .. } => DrawingTool::Triangle,
        DrawingGeometry::ArrowLine { .. } => DrawingTool::ArrowLine,
        DrawingGeometry::TextNote { .. } => DrawingTool::TextNote,
        DrawingGeometry::Highlighter { .. } => DrawingTool::Highlighter,
        DrawingGeometry::Callout { .. } => DrawingTool::Callout,
    }
}

fn format_drawing_summary(geom: &DrawingGeometry, digits: usize) -> String {
    let d = digits.min(8);
    match geom {
        DrawingGeometry::TrendLine { p1, p2 }
        | DrawingGeometry::Ray { p1, p2 }
        | DrawingGeometry::FibRetracement { p1, p2 }
        | DrawingGeometry::Rectangle { p1, p2 }
        | DrawingGeometry::ExtendedLine { p1, p2 }
        | DrawingGeometry::FibExtension { p1, p2, .. }
        | DrawingGeometry::PriceRange { p1, p2 }
        | DrawingGeometry::Ellipse { p1, p2 }
        | DrawingGeometry::Triangle { p1, p2, .. }
        | DrawingGeometry::ArrowLine { p1, p2 } => {
            format!("{:.d$} -> {:.d$}", p1.price, p2.price)
        }
        DrawingGeometry::HorizontalRay { p } | DrawingGeometry::CrossLine { p } => {
            format!("{:.d$}", p.price)
        }
        DrawingGeometry::TextNote { text, .. } | DrawingGeometry::Callout { text, .. } => {
            text.clone()
        }
        DrawingGeometry::HorizontalLine { price } => format!("{price:.d$}"),
        DrawingGeometry::VerticalLine { time } => {
            chrono::DateTime::from_timestamp(*time, 0)
                .map(|dt| dt.format("%Y-%m-%d %H:%M").to_string())
                .unwrap_or_else(|| time.to_string())
        }
        DrawingGeometry::Channel { p1, p2, .. } => format!("{:.d$} -> {:.d$}", p1.price, p2.price),
        DrawingGeometry::Brush { points } | DrawingGeometry::Highlighter { points } => {
            format!("{} pts", points.len())
        }
        DrawingGeometry::TradeSetup {
            entry_price,
            sl_price,
            tp_price,
            ..
        } => format!("E {entry_price:.d$} | SL {sl_price:.d$} | TP {tp_price:.d$}"),
    }
}

#[cfg(test)]
mod watchlist_tests {
    use super::*;
    use crate::protocol::{daily_ref, BarItem};

    #[test]
    fn five_columns_at_default_width_and_compact_when_narrow() {
        let cols = |w| Columns::new(egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(w, 32.0)));
        // 340px drawer minus the panel's side margins.
        let full = cols(324.0);
        assert!(full.ask_right.is_some() && full.spread_right.is_some() && full.change.is_some());
        assert!(full.name_right >= 60.0);
        let x: Vec<f32> = full.dividers().collect();
        assert_eq!(x.len(), 4);
        assert!(x.windows(2).all(|p| p[0] < p[1]));

        let visible = |c: Columns| (c.ask_right.is_some(), c.spread_right.is_some(), c.change.is_some());
        assert_eq!(visible(cols(279.0)), (true, false, true));
        assert_eq!(visible(cols(230.0)), (true, false, false));
        assert_eq!(visible(cols(150.0)), (false, false, false));
        assert_eq!(cols(150.0).dividers().count(), 1);
    }

    #[test]
    fn watchlist_reorder() {
        let mut l: Vec<String> = ["A", "B", "C"].map(String::from).to_vec();
        assert!(reorder_watchlist(&mut l, "A", "C", true));
        assert_eq!(l, ["B", "C", "A"]);
        assert!(reorder_watchlist(&mut l, "A", "B", false));
        assert_eq!(l, ["A", "B", "C"]);
        assert!(!reorder_watchlist(&mut l, "A", "B", false));
        assert!(!reorder_watchlist(&mut l, "A", "A", true));
        assert!(!reorder_watchlist(&mut l, "Z", "A", true));
        assert!(!reorder_watchlist(&mut l, "A", "Z", true));
        assert_eq!(l, ["A", "B", "C"]);
    }

    #[test]
    fn spread_in_points() {
        assert_eq!(spread_points(1.08500, 1.08512, 5), Some(12));
        assert_eq!(spread_points(150.100, 150.115, 3), Some(15));
        assert_eq!(spread_points(2000.0, 2000.0, 2), Some(0));
        assert_eq!(spread_points(0.0, 1.0, 5), None);
        assert_eq!(spread_points(1.2, 1.1, 5), None);
    }

    #[test]
    fn daily_change_and_format() {
        let f = |p, r| format_change(daily_change_pct(p, r));
        assert_eq!(f(100.42, 100.0), ("+0.42%".into(), 1));
        assert_eq!(f(99.82, 100.0), ("-0.18%".into(), -1));
        assert_eq!(f(99.999, 100.0), ("0.00%".into(), 0));
        assert_eq!(f(100.0, 0.0), ("—".into(), 0));
    }

    #[test]
    fn daily_ref_uses_previous_close_else_today_open() {
        let bar = |open, close| BarItem { time: 0, open, high: 0.0, low: 0.0, close, volume: 0 };
        assert_eq!(daily_ref(&[]), None);
        assert_eq!(daily_ref(&[bar(5.0, 6.0)]), Some(5.0));
        assert_eq!(daily_ref(&[bar(1.0, 2.0), bar(3.0, 4.0)]), Some(2.0));
    }
}
