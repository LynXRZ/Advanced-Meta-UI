use std::collections::HashMap;
use std::time::{Duration, Instant};

use eframe::egui::{self, Color32};

use crate::chart::{normalize_split_weights, ChartLayout, ChartState, MAX_BAR_SPACING, MIN_BAR_SPACING};
use crate::config::{magnifier_ltf, PaneConfig, SavedDrawing};
use crate::drawings::ChartDrawing;
use crate::indicators::{infer_digits, needs_latest_bar_refresh};
use crate::protocol::{BarItem, DriverCommand, Timeframe};

use super::side_panels::DEFAULT_WATCHLIST;
use super::AdvancedMetaApp;

pub(super) const MAX_EMPTY_RETRIES: u32 = 15;
const EMPTY_RETRY_DELAY: Duration = Duration::from_secs(2);

/// Schedules a retry when an initial chart bar fetch returns empty/errors while MT5 is still
/// finishing startup sync, bounded by `MAX_EMPTY_RETRIES`.
pub(super) fn schedule_empty_retry(retry: &mut Option<Instant>, count: &mut u32, now: Instant) -> bool {
    if retry.is_some() || *count >= MAX_EMPTY_RETRIES {
        return false;
    }
    *retry = Some(now + EMPTY_RETRY_DELAY);
    *count += 1;
    true
}

pub(super) struct ChartPane {
    pub(super) id: u64,
    pub(super) symbol: String,
    pub(super) timeframe: Timeframe,
    pub(super) digits: usize,
    pub(super) bars: Vec<BarItem>,
    pub(super) loading_history: bool,
    pub(super) has_more_history: bool,
    pub(super) last_history_req_at: Instant,
    pub(super) pending_bars_req: Option<(String, Instant)>,
    pub(super) bars_error: Option<String>,
    /// Set when the most recently fetched chunk of bars looked incomplete --
    /// either a suspicious internal gap (see `indicators::find_suspicious_gap`)
    /// or a historical (`start_pos > 0`) fetch that came back empty/claiming
    /// no more history -- most likely MT5 still finishing its background
    /// history sync rather than real gaps/a real end of history. Re-requests
    /// once the deadline passes (the bool is whether to recompute a fresh
    /// historical `start_pos` from the pane's current bar count, vs. just
    /// re-asking for the latest window). Bounded by `gap_retry_count` so a
    /// genuine gap/closure/end-of-history doesn't get retried forever.
    pub(super) gap_retry: Option<(Instant, bool)>,
    pub(super) gap_retry_count: u32,
    pub(super) empty_retry: Option<Instant>,
    pub(super) empty_retry_count: u32,
    pub(super) last_verified_bucket: Option<i64>,
    pub(super) last_verify_req_at: Option<Instant>,
    #[allow(dead_code)]
    pub(super) symbol_filter: String,
    pub(super) chart_state: ChartState,
    pub(super) last_rect: Option<egui::Rect>,
    /// Lower-timeframe bars fetched for the magnifier (see
    /// `ChartState::magnifier_enabled`). Fetched once per toggle-on or
    /// symbol/timeframe change, not continuously live.
    pub(super) magnifier_bars: Vec<BarItem>,
    pub(super) magnifier_timeframe: Option<Timeframe>,
    pub(super) magnifier_loading: bool,
}

impl ChartPane {
    pub(super) fn new(id: u64, symbol: String, timeframe: Timeframe) -> Self {
        let digits = infer_digits(&symbol, None);
        Self {
            id,
            symbol,
            timeframe,
            digits,
            bars: Vec::new(),
            loading_history: false,
            has_more_history: true,
            last_history_req_at: Instant::now() - Duration::from_secs(10),
            pending_bars_req: None,
            bars_error: None,
            gap_retry: None,
            gap_retry_count: 0,
            empty_retry: None,
            empty_retry_count: 0,
            last_verified_bucket: None,
            last_verify_req_at: None,
            symbol_filter: String::new(),
            chart_state: ChartState::default(),
            last_rect: None,
            magnifier_bars: Vec::new(),
            magnifier_timeframe: None,
            magnifier_loading: false,
        }
    }

    pub(super) fn from_config(id: u64, cfg: &PaneConfig) -> Self {
        let mut pane = Self::new(id, cfg.symbol.clone(), cfg.timeframe);
        pane.chart_state.bar_spacing = cfg.bar_spacing.clamp(MIN_BAR_SPACING, MAX_BAR_SPACING);
        pane.chart_state.right_offset_bars = cfg.right_offset_bars;
        pane.chart_state.auto_scroll = cfg.auto_scroll;
        pane.chart_state.chart_shift = cfg.chart_shift;
        pane.chart_state.auto_price_scale = cfg.auto_price_scale;
        pane.chart_state.manual_min_price = cfg.manual_min_price;
        pane.chart_state.manual_max_price = cfg.manual_max_price;
        pane.chart_state.drawings.lock_tool = cfg.lock_tool;
        pane.chart_state.drawings.show_drawings = cfg.show_drawings;
        pane.chart_state.drawings.groups_by_symbol = cfg.drawing_groups_by_symbol.clone();
        pane.chart_state.drawings.hidden_groups = cfg.hidden_drawing_groups.clone();
        for (sym, list) in &cfg.drawings_by_symbol {
            for sd in list {
                let did = pane.chart_state.drawings.alloc_id();
                let col = Color32::from_rgba_unmultiplied(
                    sd.color[0],
                    sd.color[1],
                    sd.color[2],
                    sd.color[3],
                );
                pane.chart_state.drawings.add_drawing(
                    sym,
                    ChartDrawing {
                        id: did,
                        color: col,
                        geometry: sd.geometry.clone(),
                        group: sd.group.clone(),
                        style: sd.style,
                        visibility: sd.visibility,
                    },
                );
            }
        }
        pane.chart_state.drawings.selected_id = None;
        pane
    }

    pub(super) fn to_config(&self) -> PaneConfig {
        self.to_config_ex(true)
    }

    pub(super) fn to_config_ex(&self, include_drawings: bool) -> PaneConfig {
        let mut drawings_by_symbol = HashMap::new();
        if include_drawings {
            for (sym, list) in &self.chart_state.drawings.drawings_by_symbol {
                if !list.is_empty() {
                    drawings_by_symbol.insert(
                        sym.clone(),
                        list.iter()
                            .map(|d| SavedDrawing {
                                color: d.color.to_array(),
                                geometry: d.geometry.clone(),
                                group: d.group.clone(),
                                style: d.style,
                                visibility: d.visibility,
                            })
                            .collect(),
                    );
                }
            }
        }
        PaneConfig {
            symbol: self.symbol.clone(),
            timeframe: self.timeframe,
            bar_spacing: self.chart_state.bar_spacing,
            right_offset_bars: self.chart_state.right_offset_bars,
            auto_scroll: self.chart_state.auto_scroll,
            chart_shift: self.chart_state.chart_shift,
            auto_price_scale: self.chart_state.auto_price_scale,
            manual_min_price: self.chart_state.manual_min_price,
            manual_max_price: self.chart_state.manual_max_price,
            lock_tool: self.chart_state.drawings.lock_tool,
            show_drawings: self.chart_state.drawings.show_drawings,
            drawings_by_symbol,
            drawing_groups_by_symbol: self.chart_state.drawings.groups_by_symbol.clone(),
            hidden_drawing_groups: self.chart_state.drawings.hidden_groups.clone(),
        }
    }
}

impl AdvancedMetaApp {
    /// Seeds `universal_drawings` from all loaded tabs/panes at startup and pushes
    /// the unified per-symbol lists back out so every tab/layout starts in sync.
    pub(super) fn init_universal_drawings(&mut self) {
        let mut merged: HashMap<String, Vec<ChartDrawing>> = HashMap::new();
        for pane in &self.panes {
            for (sym, list) in &pane.chart_state.drawings.drawings_by_symbol {
                if !list.is_empty() && !merged.contains_key(sym) {
                    merged.insert(sym.clone(), list.clone());
                }
            }
        }
        for tab in &self.chart_tabs {
            for pane in &tab.panes {
                for (sym, list) in &pane.chart_state.drawings.drawings_by_symbol {
                    if !list.is_empty() && !merged.contains_key(sym) {
                        merged.insert(sym.clone(), list.clone());
                    }
                }
            }
        }
        self.universal_drawings = merged;
        let symbols: Vec<String> = self.universal_drawings.keys().cloned().collect();
        for sym in symbols {
            if let Some(list) = self.universal_drawings.get(&sym).cloned() {
                self.sync_drawings_for_symbol(&sym, &list);
            }
        }
    }

    /// Universal drawing sync: updates the central per-symbol store and mirrors
    /// `list` into every pane, cached layout, and chart tab across the app.
    pub(super) fn sync_drawings_for_symbol(&mut self, symbol: &str, list: &[ChartDrawing]) {
        if list.is_empty() {
            self.universal_drawings.remove(symbol);
        } else {
            self.universal_drawings.insert(symbol.to_string(), list.to_vec());
        }
        let max_id = list.iter().map(|d| d.id).max();
        let saved_list: Vec<SavedDrawing> = list
            .iter()
            .map(|d| SavedDrawing {
                color: d.color.to_array(),
                geometry: d.geometry.clone(),
                group: d.group.clone(),
                style: d.style,
                visibility: d.visibility,
            })
            .collect();

        let sync_pane = |pane: &mut ChartPane| {
            if list.is_empty() {
                pane.chart_state.drawings.drawings_by_symbol.remove(symbol);
            } else {
                pane.chart_state
                    .drawings
                    .drawings_by_symbol
                    .insert(symbol.to_string(), list.to_vec());
            }
            if let Some(id) = max_id {
                pane.chart_state.drawings.observe_external_id(id);
            }
            if pane.symbol == symbol {
                if let Some(sel) = pane.chart_state.drawings.selected_id {
                    if !list.iter().any(|d| d.id == sel) {
                        pane.chart_state.drawings.selected_id = None;
                    }
                }
            }
        };

        for pane in &mut self.panes {
            sync_pane(pane);
        }
        for (_, cfgs) in &mut self.layout_pane_cache {
            for cfg in cfgs {
                if saved_list.is_empty() {
                    cfg.drawings_by_symbol.remove(symbol);
                } else {
                    cfg.drawings_by_symbol.insert(symbol.to_string(), saved_list.clone());
                }
            }
        }
        for tab in &mut self.chart_tabs {
            for pane in &mut tab.panes {
                sync_pane(pane);
            }
            for (_, cfgs) in &mut tab.layout_pane_cache {
                for cfg in cfgs {
                    if saved_list.is_empty() {
                        cfg.drawings_by_symbol.remove(symbol);
                    } else {
                        cfg.drawings_by_symbol.insert(symbol.to_string(), saved_list.clone());
                    }
                }
            }
        }
    }

    fn apply_universal_drawings_to_pane(&self, pane: &mut ChartPane) {
        for (sym, list) in &self.universal_drawings {
            if !list.is_empty() {
                pane.chart_state
                    .drawings
                    .drawings_by_symbol
                    .insert(sym.clone(), list.clone());
                if let Some(max_id) = list.iter().map(|d| d.id).max() {
                    pane.chart_state.drawings.observe_external_id(max_id);
                }
            }
        }
    }

    pub(super) fn sync_subscriptions(&mut self) {
        let mut syms = self.watchlist.clone();
        for pane in &self.panes {
            if !syms.contains(&pane.symbol) {
                syms.push(pane.symbol.clone());
            }
        }
        self.worker.send(&DriverCommand::Subscribe { symbols: syms });
    }

    pub(super) fn request_pane_bars(&mut self, pane_idx: usize, start_pos: u32) {
        if pane_idx >= self.panes.len() {
            return;
        }
        if !self.mt5_connected {
            self.panes[pane_idx].loading_history = false;
            if start_pos == 0 {
                self.panes[pane_idx].bars_error =
                    Some("Waiting for MT5 IPC connection...".into());
                self.panes[pane_idx].pending_bars_req = None;
            }
            return;
        }
        let req_id = self.next_req_id("bars");
        let sym = self.panes[pane_idx].symbol.clone();
        let tf_val = self.panes[pane_idx].timeframe;
        let tf = tf_val.as_str().to_string();
        if start_pos == 0 {
            self.panes[pane_idx].pending_bars_req = Some((req_id.clone(), Instant::now()));
            self.panes[pane_idx].bars_error = None;
            self.panes[pane_idx].empty_retry = None;
        }
        // Initial load stays at 500 for instant first paint without stalling cold D1;
        // scroll-back/backfill fetches 2000 on intraday (1000 on D1+) for fast history loading.
        let count = if start_pos > 0 {
            if tf_val.seconds() < 86_400 { 2000 } else { 1000 }
        } else {
            500
        };
        self.worker.send(&DriverCommand::GetBars {
            request_id: req_id,
            symbol: sym,
            timeframe: tf,
            count,
            start_pos,
        });
    }

    /// Refetches enabled magnifiers whose lower timeframe no longer matches the saved choice.
    pub(super) fn refresh_stale_magnifiers(&mut self) {
        for idx in 0..self.panes.len() {
            let pane = &self.panes[idx];
            if pane.chart_state.magnifier_enabled
                && pane.magnifier_timeframe != magnifier_ltf(&self.magnifier_ltf_by_tf, pane.timeframe)
            {
                self.request_magnifier_bars(idx);
            }
        }
    }

    /// Fetches the lower-timeframe bars for this pane's magnifier (see
    /// `ChartState::magnifier_enabled`). No-op if the pane is already at the floor
    /// timeframe (M1) or not connected. Call once per toggle-on or symbol/timeframe
    /// change -- the magnifier isn't continuously live-updated.
    pub(super) fn request_magnifier_bars(&mut self, pane_idx: usize) {
        if pane_idx >= self.panes.len() || !self.mt5_connected {
            return;
        }
        let Some(lower_tf) = magnifier_ltf(&self.magnifier_ltf_by_tf, self.panes[pane_idx].timeframe) else {
            self.panes[pane_idx].magnifier_timeframe = None;
            self.panes[pane_idx].magnifier_bars.clear();
            return;
        };
        let req_id = self.next_req_id("mag-bars");
        let sym = self.panes[pane_idx].symbol.clone();
        self.panes[pane_idx].magnifier_timeframe = Some(lower_tf);
        self.panes[pane_idx].magnifier_loading = true;
        self.worker.send(&DriverCommand::GetBars {
            request_id: req_id,
            symbol: sym,
            timeframe: lower_tf.as_str().to_string(),
            count: 2000,
            start_pos: 0,
        });
    }

    pub(super) fn request_older_magnifier_bars(&mut self, pane_idx: usize, target_ts: i64) {
        if pane_idx >= self.panes.len() || !self.mt5_connected {
            return;
        }
        let pane = &mut self.panes[pane_idx];
        if pane.magnifier_loading {
            return;
        }
        let Some(lower_tf) = pane.magnifier_timeframe else {
            return;
        };
        let Some(oldest) = pane.magnifier_bars.first().map(|b| b.time) else {
            return;
        };
        if target_ts >= oldest {
            return;
        }
        let ltf_sec = lower_tf.seconds().max(1);
        let needed = ((oldest - target_ts) / ltf_sec).max(0) as u32 + 500;
        let count = needed.clamp(500, 3000);
        let start_pos = pane.magnifier_bars.len() as u32;
        let sym = pane.symbol.clone();
        pane.magnifier_loading = true;
        let req_id = self.next_req_id("mag-older");
        self.worker.send(&DriverCommand::GetBars {
            request_id: req_id,
            symbol: sym,
            timeframe: lower_tf.as_str().to_string(),
            count,
            start_pos,
        });
    }

    pub(super) fn request_all_pane_bars(&mut self) {
        if !self.mt5_connected {
            return;
        }
        let mut requested: Vec<(String, String)> = Vec::new();
        for idx in 0..self.panes.len() {
            let key = (
                self.panes[idx].symbol.clone(),
                self.panes[idx].timeframe.as_str().to_string(),
            );
            if !requested.contains(&key) {
                requested.push(key);
                self.request_pane_bars(idx, 0);
            }
        }
    }

    pub(super) fn verify_pane_candles(&mut self, ctx: &egui::Context) {
        let minimized_now = ctx.input(|i| i.viewport().minimized == Some(true))
            || self.tray_hidden.load(std::sync::atomic::Ordering::Relaxed);
        let just_restored = self.was_window_minimized && !minimized_now;
        self.was_window_minimized = minimized_now;
        if minimized_now || !self.mt5_connected {
            return;
        }

        if just_restored {
            for pane in &mut self.panes {
                pane.last_verified_bucket = None;
            pane.last_verify_req_at = None;
            }
            self.last_candle_verify_at = Instant::now();
            self.request_all_pane_bars();
            return;
        }

        if self.last_candle_verify_at.elapsed() < Duration::from_secs(2) {
            return;
        }
        self.last_candle_verify_at = Instant::now();

        let server_now_sec = self.current_server_now_sec();
        let mut requested: Vec<(String, String)> = Vec::new();
        for idx in 0..self.panes.len() {
            let key = (
                self.panes[idx].symbol.clone(),
                self.panes[idx].timeframe.as_str().to_string(),
            );
            if requested.contains(&key) {
                continue;
            }
            let pending_fresh = self.panes[idx]
                .pending_bars_req
                .as_ref()
                .is_some_and(|(_, t)| t.elapsed() < Duration::from_secs(22));
            if pending_fresh {
                continue;
            }
            let pane = &self.panes[idx];
            if pane.bars_error.is_some()
                || self.unavailable_symbols.contains(&pane.symbol)
                || pane
                    .last_verify_req_at
                    .is_some_and(|t| t.elapsed() < Duration::from_secs(30))
            {
                continue;
            }
            if needs_latest_bar_refresh(
                &pane.bars,
                server_now_sec,
                pane.timeframe,
                pane.last_verified_bucket,
            ) {
                requested.push(key);
                self.panes[idx].last_verify_req_at = Some(Instant::now());
                self.request_pane_bars(idx, 0);
            }
        }
    }

    pub(super) fn set_pane_symbol_or_tf(&mut self, pane_idx: usize, symbol: String, tf: Timeframe) {
        if pane_idx >= self.panes.len() {
            return;
        }
        self.active_pane = pane_idx;
        let same_dataset = self.panes[pane_idx].symbol == symbol
            && self.panes[pane_idx].timeframe == tf
            && !self.panes[pane_idx].bars.is_empty();
        if same_dataset {
            return;
        }
        let changed_sym = self.panes[pane_idx].symbol != symbol;
        let cached = self.bar_cache.get(&(symbol.clone(), tf)).cloned();
        {
            let pane = &mut self.panes[pane_idx];
            pane.symbol = symbol.clone();
            pane.timeframe = tf;
            pane.digits = cached
                .as_ref()
                .map(|(_, d)| *d)
                .unwrap_or_else(|| infer_digits(&symbol, None));
            pane.has_more_history = true;
            pane.loading_history = false;
            pane.pending_bars_req = None;
            pane.bars_error = None;
            pane.gap_retry = None;
            pane.gap_retry_count = 0;
            pane.empty_retry = None;
            pane.empty_retry_count = 0;
            pane.last_verified_bucket = None;
            pane.last_verify_req_at = None;
            if let Some((bars, _)) = cached {
                pane.bars = bars;
            } else {
                pane.bars.clear();
            }
            pane.magnifier_bars.clear();
            pane.magnifier_loading = false;
            if changed_sym {
                pane.chart_state.auto_price_scale = true;
            }
        }
        if changed_sym {
            self.order_price.clear();
            self.order_sl.clear();
            self.order_tp.clear();
            self.toolbox_state.alert_symbol = symbol;
            self.sync_subscriptions();
        }
        self.request_pane_bars(pane_idx, 0);
        if self.panes[pane_idx].chart_state.magnifier_enabled {
            self.request_magnifier_bars(pane_idx);
        }
    }

    pub(super) fn switch_symbol_or_tf(&mut self, symbol: String, tf: Timeframe) {
        let idx = self.active_pane.min(self.panes.len().saturating_sub(1));
        self.set_pane_symbol_or_tf(idx, symbol, tf);
    }

    pub(super) fn ensure_chart_grid_weights(&mut self) {
        let rows = self.chart_layout.row_counts();
        if self.chart_row_weights.len() != rows.len() {
            self.chart_row_weights = normalize_split_weights(&[], rows.len());
        } else {
            self.chart_row_weights = normalize_split_weights(&self.chart_row_weights, rows.len());
        }
        let mut next_cols = Vec::with_capacity(rows.len());
        for (ri, &cols) in rows.iter().enumerate() {
            let cur = self.chart_col_weights.get(ri).map(Vec::as_slice).unwrap_or(&[]);
            next_cols.push(normalize_split_weights(cur, cols));
        }
        self.chart_col_weights = next_cols;

        if self.hover_row_weights.len() != self.chart_row_weights.len() {
            self.hover_row_weights = self.chart_row_weights.clone();
        } else {
            self.hover_row_weights = normalize_split_weights(&self.hover_row_weights, rows.len());
        }
        if self.hover_col_weights.len() != self.chart_col_weights.len() {
            self.hover_col_weights = self.chart_col_weights.clone();
        } else {
            for (ri, base_c) in self.chart_col_weights.iter().enumerate() {
                if self.hover_col_weights[ri].len() != base_c.len() {
                    self.hover_col_weights[ri] = base_c.clone();
                } else {
                    self.hover_col_weights[ri] =
                        normalize_split_weights(&self.hover_col_weights[ri], base_c.len());
                }
            }
        }
        if self.panes.len() <= 1 || self.hover_popup_pane.is_some_and(|i| i >= self.panes.len()) {
            self.hover_popup_pane = None;
            self.hover_popup_rect = None;
        }
    }

    /// Saves the current pane set (tickers/timeframes/view) under `self.chart_layout`
    /// so switching away from it and back later restores it instead of resetting.
    fn cache_current_layout_panes(&mut self) {
        let cfgs: Vec<PaneConfig> = self.panes.iter().map(ChartPane::to_config).collect();
        if let Some(entry) = self
            .layout_pane_cache
            .iter_mut()
            .find(|(l, _)| *l == self.chart_layout)
        {
            entry.1 = cfgs;
        } else {
            self.layout_pane_cache.push((self.chart_layout, cfgs));
            if self.layout_pane_cache.len() > 9 {
                self.layout_pane_cache.remove(0);
            }
        }
    }

    fn take_cached_layout_panes(&self, layout: ChartLayout) -> Option<Vec<PaneConfig>> {
        self.layout_pane_cache
            .iter()
            .find(|(l, _)| *l == layout)
            .map(|(_, panes)| panes.clone())
    }

    pub(super) fn set_chart_layout(&mut self, layout: ChartLayout) {
        if layout == self.chart_layout {
            return;
        }
        self.cache_current_layout_panes();
        self.chart_layout = layout;
        let target = layout.pane_count().clamp(1, 8);

        if let Some(saved) = self
            .take_cached_layout_panes(layout)
            .filter(|p| p.len() == target)
        {
            let panes: Vec<ChartPane> = saved
                .iter()
                .map(|p| {
                    let id = self.next_id;
                    self.next_id += 1;
                    let mut pane = ChartPane::from_config(id, p);
                    self.apply_universal_drawings_to_pane(&mut pane);
                    pane
                })
                .collect();
            self.panes = panes;
            if self.active_pane >= self.panes.len() {
                self.active_pane = self.panes.len().saturating_sub(1);
            }
            self.sync_subscriptions();
            for idx in 0..self.panes.len() {
                self.request_pane_bars(idx, 0);
            }
            self.hover_popup_pane = None;
            self.hover_popup_rect = None;
            self.ensure_chart_grid_weights();
            return;
        }

        if self.panes.len() < target {
            let mut candidates: Vec<String> = self.watchlist.clone();
            if let Some(h) = &self.hello {
                for s in &h.symbols {
                    if !candidates.contains(s) {
                        candidates.push(s.clone());
                    }
                }
            }
            for fallback in DEFAULT_WATCHLIST {
                let s = fallback.to_string();
                if !candidates.contains(&s) {
                    candidates.push(s);
                }
            }
            if candidates.is_empty() {
                candidates.push("EURUSD".into());
            }

            let active_tf = self.active_timeframe();
            let tool = self.active_pane().chart_state.drawings.active_tool;
            let lock = self.active_pane().chart_state.drawings.lock_tool;
            let show_drawings = self.active_pane().chart_state.drawings.show_drawings;

            let start_len = self.panes.len();
            while self.panes.len() < target {
                let sym = candidates
                    .iter()
                    .find(|c| !self.panes.iter().any(|p| p.symbol == **c))
                    .cloned()
                    .unwrap_or_else(|| candidates[self.panes.len() % candidates.len()].clone());
                let id = self.next_id;
                self.next_id += 1;
                let mut pane = ChartPane::new(id, sym, active_tf);
                pane.chart_state.drawings.select_tool(tool);
                pane.chart_state.drawings.lock_tool = lock;
                pane.chart_state.drawings.show_drawings = show_drawings;
                self.apply_universal_drawings_to_pane(&mut pane);
                self.panes.push(pane);
            }
            self.sync_subscriptions();
            for idx in start_len..self.panes.len() {
                self.request_pane_bars(idx, 0);
            }
        } else if self.panes.len() > target {
            self.panes.truncate(target);
            if self.active_pane >= self.panes.len() {
                self.active_pane = self.panes.len().saturating_sub(1);
            }
        }
        self.hover_popup_pane = None;
        self.hover_popup_rect = None;
        self.ensure_chart_grid_weights();
    }

    pub(super) fn close_chart_pane(&mut self, pane_idx: usize) {
        if self.panes.len() <= 1 || pane_idx >= self.panes.len() {
            return;
        }
        self.panes.remove(pane_idx);
        if self.active_pane >= self.panes.len() {
            self.active_pane = self.panes.len().saturating_sub(1);
        } else if pane_idx < self.active_pane {
            self.active_pane = self.active_pane.saturating_sub(1);
        }
        self.hover_popup_pane = None;
        self.hover_popup_rect = None;
        self.chart_layout = ChartLayout::for_count(self.panes.len());
        self.ensure_chart_grid_weights();
    }

    pub(super) fn switch_chart_tab(&mut self, new_idx: usize) {
        if new_idx >= self.chart_tabs.len() || new_idx == self.active_chart_tab {
            return;
        }
        let cur_idx = self.active_chart_tab;
        self.chart_tabs[cur_idx].chart_layout = self.chart_layout;
        self.chart_tabs[cur_idx].chart_row_weights = std::mem::take(&mut self.chart_row_weights);
        self.chart_tabs[cur_idx].chart_col_weights = std::mem::take(&mut self.chart_col_weights);
        self.chart_tabs[cur_idx].panes = std::mem::take(&mut self.panes);
        self.chart_tabs[cur_idx].active_pane = self.active_pane;
        self.chart_tabs[cur_idx].layout_pane_cache = std::mem::take(&mut self.layout_pane_cache);

        let next = &mut self.chart_tabs[new_idx];
        self.chart_layout = next.chart_layout;
        self.chart_row_weights = std::mem::take(&mut next.chart_row_weights);
        self.chart_col_weights = std::mem::take(&mut next.chart_col_weights);
        self.panes = std::mem::take(&mut next.panes);
        self.active_pane = next.active_pane.min(self.panes.len().saturating_sub(1));
        self.layout_pane_cache = std::mem::take(&mut next.layout_pane_cache);
        self.active_chart_tab = new_idx;

        self.ensure_chart_grid_weights();
        self.hover_row_weights = self.chart_row_weights.clone();
        self.hover_col_weights = self.chart_col_weights.clone();
        self.last_hovered_pane = None;
        self.hover_popup_pane = None;
        self.hover_popup_rect = None;
        self.renaming_chart_tab = None;

        self.sync_subscriptions();
        self.request_all_pane_bars();
        self.refresh_stale_magnifiers();
    }

    pub(super) fn add_chart_tab(&mut self) {
        let sym = self.active_symbol().to_string();
        self.add_chart_tab_with_symbol(&sym);
    }

    pub(super) fn add_chart_tab_with_symbol(&mut self, sym: &str) {
        let tf = self.active_timeframe();
        let id = self.next_id;
        self.next_id += 1;
        let mut pane = ChartPane::new(id, sym.to_string(), tf);
        self.apply_universal_drawings_to_pane(&mut pane);
        self.chart_tabs.push(new_tab_state(pane));
        let new_idx = self.chart_tabs.len() - 1;
        self.switch_chart_tab(new_idx);
    }

    /// Focuses an open chart pane matching `symbol` (switching tabs if needed),
    /// or opens a new chart tab for `symbol` if none exists.
    pub(super) fn focus_or_open_chart_for_symbol(&mut self, symbol: &str) {
        if let Some(p_idx) = self
            .panes
            .iter()
            .position(|p| p.symbol.eq_ignore_ascii_case(symbol))
        {
            self.active_pane = p_idx;
            return;
        }
        for (t_idx, tab) in self.chart_tabs.iter().enumerate() {
            if t_idx == self.active_chart_tab {
                continue;
            }
            if let Some(p_idx) = tab
                .panes
                .iter()
                .position(|p| p.symbol.eq_ignore_ascii_case(symbol))
            {
                self.switch_chart_tab(t_idx);
                self.active_pane = p_idx;
                return;
            }
        }
        self.add_chart_tab_with_symbol(symbol);
    }

    pub(super) fn close_chart_tab(&mut self, idx: usize) {
        if self.chart_tabs.len() <= 1 || idx >= self.chart_tabs.len() {
            return;
        }
        let new_active = active_after_close(self.active_chart_tab, idx, self.chart_tabs.len());
        if idx == self.active_chart_tab {
            let next_idx = if idx + 1 < self.chart_tabs.len() {
                idx + 1
            } else {
                idx - 1
            };
            self.switch_chart_tab(next_idx);
        }
        self.chart_tabs.remove(idx);
        self.active_chart_tab = new_active;
        self.renaming_chart_tab = None;
    }

    /// Drops the tab at `from` into the gap `slot` (0 = before the first tab, len = after the last).
    pub(super) fn move_chart_tab(&mut self, from: usize, slot: usize) {
        self.active_chart_tab = move_tab(&mut self.chart_tabs, self.active_chart_tab, from, slot);
        self.renaming_chart_tab = None;
    }

    pub(super) fn rename_chart_tab(&mut self, idx: usize, new_name: &str) {
        let trimmed = new_name.trim();
        if !trimmed.is_empty() {
            if let Some(tab) = self.chart_tabs.get_mut(idx) {
                tab.name = trimmed.to_string();
            }
        }
    }
}

fn new_tab_state(pane: ChartPane) -> super::ChartTabState {
    super::ChartTabState {
        name: pane.symbol.clone(),
        chart_layout: crate::chart::ChartLayout::Single,
        chart_row_weights: vec![1.0],
        chart_col_weights: vec![vec![1.0]],
        panes: vec![pane],
        active_pane: 0,
        layout_pane_cache: Vec::new(),
    }
}

/// Active index once `closed` is removed from `len` (>= 2) tabs.
fn active_after_close(active: usize, closed: usize, len: usize) -> usize {
    if closed < active || (closed == active && active + 1 == len) {
        active - 1
    } else {
        active
    }
}

/// Moves `tabs[from]` into gap `slot` and returns where the active tab ended up.
fn move_tab<T>(tabs: &mut Vec<T>, active: usize, from: usize, slot: usize) -> usize {
    if from >= tabs.len() || slot > tabs.len() {
        return active;
    }
    let to = if slot > from { slot - 1 } else { slot };
    let tab = tabs.remove(from);
    tabs.insert(to, tab);
    if active == from {
        return to;
    }
    let without = if active > from { active - 1 } else { active };
    if without >= to {
        without + 1
    } else {
        without
    }
}

#[cfg(test)]
mod tab_tests {
    use super::*;

    #[test]
    fn reorder_keeps_active_tab_identity() {
        for from in 0..4 {
            for slot in 0..=4 {
                for active in 0..4 {
                    let mut tabs = vec!['a', 'b', 'c', 'd'];
                    let name = tabs[active];
                    let new_active = move_tab(&mut tabs, active, from, slot);
                    assert_eq!(tabs[new_active], name, "from {from} slot {slot}");
                }
            }
        }
        let mut tabs = vec!['a', 'b', 'c'];
        move_tab(&mut tabs, 0, 0, 3);
        assert_eq!(tabs, ['b', 'c', 'a']);
        move_tab(&mut tabs, 0, 2, 0);
        assert_eq!(tabs, ['a', 'b', 'c']);
    }

    #[test]
    fn close_updates_active_tab() {
        assert_eq!(active_after_close(2, 0, 3), 1); // left of active
        assert_eq!(active_after_close(0, 2, 3), 0); // right of active
        assert_eq!(active_after_close(1, 1, 3), 1); // active: right neighbour takes over
        assert_eq!(active_after_close(2, 2, 3), 1); // active last: left neighbour
    }

    #[test]
    fn new_tab_is_named_after_its_pair() {
        let pane = ChartPane::new(1, "XAUUSD".into(), crate::protocol::Timeframe::H1);
        assert_eq!(new_tab_state(pane).name, "XAUUSD");
    }

    #[test]
    fn empty_retry_bounds_retries_and_sets_delay() {
        let mut retry = None;
        let mut count = 0;
        let t0 = Instant::now();
        assert!(schedule_empty_retry(&mut retry, &mut count, t0));
        assert_eq!(count, 1);
        assert_eq!(retry, Some(t0 + EMPTY_RETRY_DELAY));
        // Already scheduled -> no duplicate increment
        assert!(!schedule_empty_retry(&mut retry, &mut count, t0));
        assert_eq!(count, 1);
        //Exhausting MAX_EMPTY_RETRIES stops scheduling
        count = MAX_EMPTY_RETRIES;
        retry = None;
        assert!(!schedule_empty_retry(&mut retry, &mut count, t0));
        assert!(retry.is_none());
    }
}
