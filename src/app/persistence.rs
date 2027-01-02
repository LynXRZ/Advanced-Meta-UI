use std::time::{Duration, Instant};

use crate::config::{workspace_file_path, ChartTabConfig, WorkspaceConfig};

use super::AdvancedMetaApp;

impl AdvancedMetaApp {
    pub(super) fn snapshot_config_ex(&self, include_drawings: bool) -> WorkspaceConfig {
        let active_panes: Vec<_> = self
            .panes
            .iter()
            .map(|p| p.to_config_ex(include_drawings))
            .collect();
        let active_pane = self.active_pane.min(self.panes.len().saturating_sub(1));
        let chart_tabs: Vec<ChartTabConfig> = self
            .chart_tabs
            .iter()
            .enumerate()
            .map(|(i, tab)| {
                if i == self.active_chart_tab {
                    ChartTabConfig {
                        name: tab.name.clone(),
                        chart_layout: self.chart_layout,
                        chart_row_weights: self.chart_row_weights.clone(),
                        chart_col_weights: self.chart_col_weights.clone(),
                        active_pane,
                        panes: active_panes.clone(),
                        layout_panes: self.layout_pane_cache.clone(),
                    }
                } else {
                    ChartTabConfig {
                        name: tab.name.clone(),
                        chart_layout: tab.chart_layout,
                        chart_row_weights: tab.chart_row_weights.clone(),
                        chart_col_weights: tab.chart_col_weights.clone(),
                        active_pane: tab.active_pane.min(tab.panes.len().saturating_sub(1)),
                        panes: tab
                            .panes
                            .iter()
                            .map(|p| p.to_config_ex(include_drawings))
                            .collect(),
                        layout_panes: tab.layout_pane_cache.clone(),
                    }
                }
            })
            .collect();

        let mut cfg = WorkspaceConfig {
            top_bar_timeframes: self.top_bar_timeframes.clone(),
            timeframe_bar_mode: self.timeframe_bar_mode,
            tab_size: self.tab_size,
            chart_tabs,
            active_chart_tab: self.active_chart_tab,
            chart_layout: self.chart_layout,
            chart_row_weights: self.chart_row_weights.clone(),
            chart_col_weights: self.chart_col_weights.clone(),
            active_pane,
            panes: active_panes,
            layout_panes: self.layout_pane_cache.clone(),
            chart_style: self.chart_style,
            renko_brick_size: self.renko_brick_size,
            show_grid: self.show_grid,
            show_volume: self.show_volume,
            show_ema20: self.show_ema20,
            show_ema50: self.show_ema50,
            indicators: self.indicators.clone(),
            show_trade_lines: self.show_trade_lines,
            show_bid_ask_lines: self.show_bid_ask_lines,
            show_chart_ohlc: self.show_chart_ohlc,
            show_chart_bid_ask: self.show_chart_bid_ask,
            chart_hover_mode: self.chart_hover_mode,
            chart_hover_style: self.chart_hover_style,
            chart_hover_deadzone_px: self.chart_hover_deadzone_px,
            hide_sensitive_info: self.hide_sensitive_info,
            restricted_mode: self.restricted_mode,
            hide_mt5_windows: self.hide_mt5_windows,
            selected_terminal: self.selected_terminal.clone(),
            primary_terminal: self.primary_terminal.clone(),
            bridge_mode: self.bridge_mode,
            multi_enabled: self.multi_enabled.clone(),
            multi_copy_enabled: self.multi_copy_enabled,
            broadcast_all_accounts: self.broadcast_all_accounts,
            sync_linked_sltp_close: self.sync_linked_sltp_close,
            manual_ticket_links: self.manual_ticket_links.clone(),
            broadcast_lot_mode: self.broadcast_lot_mode,
            faster_meta_copy: self.faster_meta_copy,
            order_kind: self.order_kind,
            order_volume: self.order_volume.clone(),
            theme: self.theme,
            font_preset: self.font_preset,
            font_size: self.font_size,
            custom_theme: self.custom_theme.clone(),
            language: self.language,
            alarm_sound: self.alarm_sound,
            alarm_display: self.alarm_display,
            notification_position: self.notification_position,
            alarm_notification_position: self.alarm_notification_position,
            show_toolbar: self.show_toolbar,
            show_drawing_toolbar: self.show_drawing_toolbar,
            show_status_bar: self.show_status_bar,
            right_drawer: self.right_drawer,
            right_drawer_width: self.right_drawer_width,
            wide_mode: self.wide_mode,
            wide_mode_hide_top: self.wide_mode_hide_top,
            wide_mode_hide_left: self.wide_mode_hide_left,
            wide_mode_hide_right: self.wide_mode_hide_right,
            show_toolbox: self.show_toolbox,
            toolbox_minimized: self.toolbox_minimized,
            toolbox_height: self.toolbox_height,
            toolbox_tab: self.toolbox_state.active_tab,
            toolbox_col_widths: self.toolbox_state.col_widths.clone(),
            history_days: self.history_days,
            renderer_preference: self.renderer_preference,
            cached_best_renderer: self.cached_best_renderer,
            dynamic_indicator_calculation: self.dynamic_indicator_calculation,
            window_width: self.window_width,
            window_height: self.window_height,
            window_x: self.window_x,
            window_y: self.window_y,
            window_maximized: self.window_maximized,
            always_on_top: self.always_on_top,
            window_opacity: self.window_opacity,
            magnifier_diameter: self.magnifier_diameter,
            magnifier_ltf_by_tf: self.magnifier_ltf_by_tf.clone(),
            favorite_tools: self.favorite_tools.clone(),
            tool_defaults: self.tool_defaults.clone(),
            show_favorites_bar: self.show_favorites_bar,
            favorites_bar_vertical: self.favorites_bar_vertical,
            auto_copy_enabled: self.auto_copy_enabled,
            multi_account_order: self.multi_account_order.clone(),
            lock_account_order: self.lock_account_order,
            guardian_config: self.guardian_config,
            guardian_accounts: self.guardian_accounts.clone(),
            news_source: self.news_state.source,
            news_show_high: self.news_state.filter.high,
            news_show_medium: self.news_state.filter.medium,
            news_show_low: self.news_state.filter.low,
            news_show_past: self.news_state.filter.show_past,
            news_show_on_chart: self.news_state.show_on_chart,
            news_sound_alert: self.news_state.sound_alert,
            news_pulse_high_impact: self.news_state.pulse_high_impact,
            news_server_offset_sec: self.news_state.server_offset,
            last_seen_version: self.last_seen_version.clone(),
            timezone_auto: self.timezone_auto,
            timezone_offset_minutes: self.timezone_offset_minutes,
        };
        cfg.sanitize();
        cfg
    }

    pub(super) fn maybe_save_workspace_config(&mut self, force: bool) {
        if !force && self.last_config_save_at.elapsed() < Duration::from_millis(450) {
            return;
        }
        self.last_config_save_at = Instant::now();
        let check_drawings = force
            || (self.drawings_possibly_dirty
                && self.last_drawings_save_at.elapsed() >= Duration::from_secs(2));
        if check_drawings {
            self.drawings_possibly_dirty = false;
            self.last_drawings_save_at = Instant::now();
        }
        let cfg = self.snapshot_config_ex(check_drawings);
        let split = cfg.to_split_jsons_ex(check_drawings);
        let ws_path = workspace_file_path();
        if let Some(dir) = ws_path.parent() {
            if ws_path.file_name().and_then(|n| n.to_str()) == Some("workspace.json") {
                if force || split.workspace != self.last_saved_split.workspace {
                    WorkspaceConfig::save_json_to_path(&split.workspace, &ws_path);
                    self.last_saved_split.workspace = split.workspace;
                }
                if check_drawings && (force || split.drawings != self.last_saved_split.drawings) {
                    WorkspaceConfig::save_json_to_path(&split.drawings, &dir.join("drawings.json"));
                    self.last_saved_split.drawings = split.drawings;
                }
                if force || split.accounts != self.last_saved_split.accounts {
                    WorkspaceConfig::save_json_to_path(&split.accounts, &dir.join("accounts.json"));
                    self.last_saved_split.accounts = split.accounts;
                }
                if force || split.guardian != self.last_saved_split.guardian {
                    WorkspaceConfig::save_json_to_path(&split.guardian, &dir.join("guardian.json"));
                    self.last_saved_split.guardian = split.guardian;
                }
                return;
            }
        }
        if force || split.workspace != self.last_saved_split.workspace {
            WorkspaceConfig::save_json_to_path(&split.workspace, &ws_path);
            self.last_saved_split.workspace = split.workspace;
        }
    }
}
