use eframe::egui::{Pos2, Rect, Vec2};

use crate::i18n::Language;
use crate::protocol::{BarItem, OrderItem, PositionItem, Timeframe};
use crate::toolbox::{AlertCondition, PriceAlert};

use super::geometry::{bar_time_signed,bar_x_signed, fmt_axis_time, fmt_time, should_show_synced_horizontal, sync_chart_dataset_state};
use super::draw::{candle_body_width_for_spacing, micro_candle_color, micro_line_width_for_spacing};
use super::hit_test::{commit_trade_drag, find_hovered_alarm_line, find_hovered_trade_line};
use super::trade_lines::{candle_overlap_opacity, candles_reach_right, format_order_line_label, format_position_line_label, format_stop_line_label, resolve_right_label_rect, resolve_side_label_rect, LabelSide, TradeLineSpec};
use super::{compute_split_sizes, drag_split_pair, normalize_split_weights, ChartLayout, ChartState, SharedCrosshair, TradeDragKind, TradeDragState, MIN_BAR_SPACING};

fn sample_position(side: &str, open_price: f64, sl: f64, tp: f64) -> PositionItem {
    PositionItem {
        ticket: 42,
        symbol: "EURUSD".into(),
        side: side.into(),
        volume: 0.1,
        open_price,
        current_price: open_price,
        sl,
        tp,
        profit: 0.0,
        swap: 0.0,
        open_time: 1_700_000_000,
        comment: String::new(),
        tick_value: 1.0,
        tick_size: 1e-5,
    }
}

#[test]
fn commit_trade_drag_maps_sl_tp_and_from_entry() {
    let buy_from_entry_tp = TradeDragState {
        ticket: 42,
        is_order: false,
        is_buy: true,
        open_price: 1.10000,
        orig_sl: 1.09500,
        orig_tp: 0.0,
        kind: TradeDragKind::FromEntry,
        preview_price: 1.10504,
    };
    assert_eq!(commit_trade_drag(&buy_from_entry_tp, 5), Some((42, 1.09500, 1.10504)));

    let buy_from_entry_sl = TradeDragState {
        preview_price: 1.09800,
        ..buy_from_entry_tp
    };
    assert_eq!(commit_trade_drag(&buy_from_entry_sl, 5), Some((42, 1.09800, 0.0)));

    let sell_from_entry_tp = TradeDragState {
        ticket: 99,
        is_order: false,
        is_buy: false,
        open_price: 1.10000,
        orig_sl: 1.10500,
        orig_tp: 0.0,
        kind: TradeDragKind::FromEntry,
        preview_price: 1.09400,
    };
    assert_eq!(commit_trade_drag(&sell_from_entry_tp, 5), Some((99, 1.10500, 1.09400)));

    let move_sl = TradeDragState {
        kind: TradeDragKind::Sl,
        orig_sl: 1.09500,
        orig_tp: 1.10800,
        preview_price: 1.09650,
        ..buy_from_entry_tp
    };
    assert_eq!(commit_trade_drag(&move_sl, 5), Some((42, 1.09650, 1.10800)));

    let unchanged = TradeDragState {
        preview_price: 1.10000,
        ..buy_from_entry_tp
    };
    assert_eq!(commit_trade_drag(&unchanged, 5), None);
}

#[test]
fn hovered_trade_line_prefers_sl_tp_over_entry_and_detects_orders() {
    let plot_rect = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(800.0, 400.0));
    let positions = vec![sample_position("BUY", 1.10000, 1.09990, 1.10500)];
    let orders = vec![OrderItem {
        ticket: 77,
        symbol: "EURUSD".into(),
        order_type: "BUY_LIMIT".into(),
        volume: 0.2,
        price: 1.09500,
        sl: 1.09200,
        tp: 1.10200,
        time_setup: 1_700_000_000,
        comment: String::new(),
        tick_value: 1.0,
        tick_size: 1e-5,
    }];
    let span = 0.02000;
    let min_p = 1.09000;
    let max_p = min_p + span;
    let y_sl = plot_rect.max.y - (((1.09990 - min_p) / span) as f32) * plot_rect.height();

    let hit = find_hovered_trade_line(
        Pos2::new(200.0, y_sl),
        plot_rect,
        min_p,
        max_p,
        &positions,
        &orders,
        "EURUSD",
    )
    .expect("should hit trade line");
    assert_eq!(hit.kind, TradeDragKind::Sl);
    assert_eq!(hit.ticket, 42);
    assert!(!hit.is_order);

    let y_ord_sl = plot_rect.max.y - (((1.09200 - min_p) / span) as f32) * plot_rect.height();
    let ord_hit = find_hovered_trade_line(
        Pos2::new(200.0, y_ord_sl),
        plot_rect,
        min_p,
        max_p,
        &positions,
        &orders,
        "EURUSD",
    )
    .expect("should hit pending order SL line");
    assert_eq!(ord_hit.kind, TradeDragKind::Sl);
    assert_eq!(ord_hit.ticket, 77);
    assert!(ord_hit.is_order);
}

#[test]
fn future_grid_and_crosshair_time_extrapolate_beyond_last_bar() {
    let bars = vec![
        BarItem {
            time: 1_700_000_000,
            open: 1.10,
            high: 1.11,
            low: 1.09,
            close: 1.105,
            volume: 10,
        },
        BarItem {
            time: 1_700_000_300,
            open: 1.105,
            high: 1.115,
            low: 1.10,
            close: 1.11,
            volume: 12,
        },
    ];
    assert_eq!(bar_time_signed(&bars, Timeframe::M5, 0), Some(1_700_000_000));
    assert_eq!(bar_time_signed(&bars, Timeframe::M5, 1), Some(1_700_000_300));
    // 5 bars into the future past index 1 (6 * 300 = +1800s from index 1 -> index 7 = 6 bars after 1)
    assert_eq!(bar_time_signed(&bars, Timeframe::M5, 7), Some(1_700_000_300 + 6 * 300));
    assert_eq!(bar_time_signed(&bars, Timeframe::M5, -1), Some(1_700_000_000 - 300));

    let plot_rect = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(800.0, 400.0));
    let x1 = bar_x_signed(plot_rect, 11.0, 10.0, 1);
    let x7 = bar_x_signed(plot_rect, 11.0, 10.0, 7);
    assert!((x7 - x1 - 60.0).abs() < 1e-3);
    assert!(x7 > x1 && x7 < plot_rect.max.x);
}

#[test]
fn chart_layout_counts_cover_one_through_eight() {
    for (layout, expected) in [
        (ChartLayout::Single, 1usize),
        (ChartLayout::TwoColumns, 2),
        (ChartLayout::TwoRows, 2),
        (ChartLayout::Three, 3),
        (ChartLayout::FourGrid, 4),
        (ChartLayout::Five, 5),
        (ChartLayout::SixGrid, 6),
        (ChartLayout::Seven, 7),
        (ChartLayout::EightGrid, 8),
    ] {
        assert_eq!(layout.pane_count(), expected);
    }
    for count in 1..=8 {
        assert_eq!(ChartLayout::for_count(count).pane_count(), count);
    }
}

#[test]
fn micro_line_width_is_always_fixed_at_1px_then_jumps_straight_to_a_real_candle() {
    assert_eq!(micro_line_width_for_spacing(MIN_BAR_SPACING), Some(1.0));
    assert_eq!(micro_line_width_for_spacing(3.99), Some(1.0));
    assert_eq!(micro_line_width_for_spacing(4.0), None);
    assert_eq!(micro_line_width_for_spacing(11.0), None);
    assert_eq!(micro_line_width_for_spacing(42.0), None);
}

#[test]
fn zoomed_all_the_way_out_micro_lines_touch_with_no_gap() {
    assert_eq!(MIN_BAR_SPACING, 0.1);
    assert_eq!(micro_line_width_for_spacing(MIN_BAR_SPACING), Some(1.0));
}

#[test]
fn candle_body_width_tiers_up_as_spacing_grows_then_scales_continuously() {
    assert!((candle_body_width_for_spacing(4.0) - 3.0).abs() < 1e-3);
    assert!((candle_body_width_for_spacing(5.0) - 3.0).abs() < 1e-3);
    assert!((candle_body_width_for_spacing(11.0) - 7.92).abs() < 1e-3);
    assert!((candle_body_width_for_spacing(42.0) - 24.0).abs() < 1e-3);
}

#[test]
fn synced_crosshair_shows_horizontal_only_for_same_symbol() {
    let ch = SharedCrosshair {
        source_pane_id: 1,
        symbol: "EURUSD".into(),
        time: 1_700_000_300,
        price: 1.10250,
    };
    assert!(should_show_synced_horizontal(&ch, "EURUSD"));
    assert!(should_show_synced_horizontal(&ch, "eurusd"));
    assert!(!should_show_synced_horizontal(&ch, "GBPUSD"));
}

#[test]
fn chart_alarm_hit_test_and_condition_direction_work() {
    assert_eq!(AlertCondition::for_price(1.1050, Some(1.1000)), AlertCondition::AskOrBidGte);
    assert_eq!(AlertCondition::for_price(1.0950, Some(1.1000)), AlertCondition::AskOrBidLte);
    assert_eq!(AlertCondition::for_price(1.0950, None), AlertCondition::Pending);

    let plot_rect = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(800.0, 400.0));
    let price_axis_rect = Rect::from_min_max(Pos2::new(800.0, 0.0), Pos2::new(876.0, 400.0));
    let alerts = vec![
        PriceAlert {
            id: 10,
            symbol: "EURUSD".into(),
            condition: AlertCondition::AskOrBidGte,
            value: 1.10500,
            note: String::new(),
            enabled: true,
            hits: 0,
            last_triggered: String::new(),
            ..Default::default()
        },
        PriceAlert {
            id: 11,
            symbol: "EURUSD".into(),
            condition: AlertCondition::SpreadRetired,
            value: 1.10500,
            note: String::new(),
            enabled: true,
            hits: 0,
            last_triggered: String::new(),
            ..Default::default()
        },
        PriceAlert {
            id: 12,
            symbol: "GBPUSD".into(),
            condition: AlertCondition::AskOrBidLte,
            value: 1.10500,
            note: String::new(),
            enabled: true,
            hits: 0,
            last_triggered: String::new(),
            ..Default::default()
        },
    ];
    let min_p = 1.09000;
    let max_p = 1.11000;
    let y = plot_rect.max.y - (((1.10500 - min_p) / (max_p - min_p)) as f32) * plot_rect.height();
    // Middle of chart should not hit since alarms have no line across the chart.
    assert!(find_hovered_alarm_line(
        Pos2::new(300.0, y + 2.0),
        price_axis_rect,
        min_p,
        max_p,
        &alerts,
        "EURUSD",
        false,
    )
    .is_none());
    let hit = find_hovered_alarm_line(
        Pos2::new(price_axis_rect.center().x, y + 2.0),
        price_axis_rect,
        min_p,
        max_p,
        &alerts,
        "EURUSD",
        false,
    )
    .expect("should hit EURUSD price alert triangle at right edge");
    assert_eq!(hit.alert_id, 10);
    assert!((hit.orig_price - 1.10500).abs() < 1e-6);

    // A triggered alarm leaves the chart (and can't be grabbed) only with the option on.
    let mut fired = alerts[0].clone();
    fired.enabled = false;
    fired.hits = 1;
    assert!(fired.visible_on_chart("EURUSD", false));
    assert!(!fired.visible_on_chart("EURUSD", true));
    assert!(alerts[0].visible_on_chart("EURUSD", true));
    assert!(find_hovered_alarm_line(
        Pos2::new(price_axis_rect.center().x, y),
        price_axis_rect,
        min_p,
        max_p,
        &[fired],
        "EURUSD",
        true,
    )
    .is_none());
}

#[test]
fn alarm_triggers_on_ask_or_bid_and_loads_legacy_conditions() {
    use AlertCondition::{AskOrBidGte, AskOrBidLte, SpreadRetired};
    let (bid, ask) = (1.1000, 1.1002);
    assert!(AskOrBidGte.is_hit(bid, ask, 1.1001)); // Ask only reaches it
    assert!(AskOrBidGte.is_hit(bid, ask, 1.0999)); // Bid reaches it
    assert!(!AskOrBidGte.is_hit(bid, ask, 1.1003));
    assert!(AskOrBidLte.is_hit(bid, ask, 1.1001)); // Bid only reaches it
    assert!(AskOrBidLte.is_hit(bid, ask, 1.1003)); // Ask reaches it
    assert!(!AskOrBidLte.is_hit(bid, ask, 1.0999));
    assert!(!SpreadRetired.is_hit(bid, ask, 0.0001));

    for (old, new) in [
        ("BidGte", AskOrBidGte),
        ("AskGte", AskOrBidGte),
        ("BidLte", AskOrBidLte),
        ("AskLte", AskOrBidLte),
        ("SpreadGte", SpreadRetired),
    ] {
        let json = format!(
            r#"[{{"id":1,"symbol":"EURUSD","condition":"{old}","value":1.1,"note":"","enabled":true,"hits":0,"last_triggered":""}}]"#
        );
        let loaded: Vec<PriceAlert> = serde_json::from_str(&json).unwrap();
        assert_eq!(loaded[0].condition, new, "{old}");
    }
}

#[test]
fn alarm_direction_follows_price_on_create_drag_and_rearm() {
    use AlertCondition::{AskOrBidGte, AskOrBidLte, Pending};
    let mut a = PriceAlert {
        id: 1,
        symbol: "EURUSD".into(),
        condition: Pending,
        value: 1.1050,
        note: String::new(),
        enabled: false,
        hits: 0,
        last_triggered: String::new(),
            ..Default::default()
    };

    // Above the market: fires on the way up.
    a.arm(Some(1.1000));
    assert_eq!(a.condition, AskOrBidGte);
    assert!(!a.on_quote(1.1000, 1.1002));
    assert!(a.on_quote(1.1049, 1.1050));
    assert!(!a.enabled && a.hits == 1);

    // Re-armed with the market now above it: fires on the way down.
    a.arm(Some(1.1100));
    assert_eq!(a.condition, AskOrBidLte);
    assert!(!a.on_quote(1.1100, 1.1102));
    assert!(a.on_quote(1.1050, 1.1052));

    // Dragged across the current price, both ways.
    a.value = 1.0900;
    a.arm(Some(1.1000));
    assert_eq!(a.condition, AskOrBidLte);
    a.value = 1.1200;
    a.arm(Some(1.1000));
    assert_eq!(a.condition, AskOrBidGte);

    // No quote yet: saved as pending, the first quote decides without firing.
    for (value, expected) in [(1.1050, AskOrBidGte), (1.0950, AskOrBidLte)] {
        a.value = value;
        a.arm(None);
        let json = serde_json::to_string(&a).unwrap();
        a = serde_json::from_str(&json).unwrap();
        assert_eq!(a.condition, Pending);
        assert!(!a.on_quote(1.1000, 1.1002));
        assert_eq!(a.condition, expected);
        assert!(a.on_quote(value, value));
    }
}

#[test]
fn grid_split_weights_normalize_and_drag_preserves_total() {
    let mut weights = normalize_split_weights(&[], 3);
    assert_eq!(weights.len(), 3);
    assert!((weights.iter().sum::<f32>() - 1.0).abs() < 1e-5);

    let sizes = compute_split_sizes(910.0, 5.0, &weights);
    assert_eq!(sizes.len(), 3);
    assert!((sizes.iter().sum::<f32>() - 900.0).abs() < 1e-3);

    drag_split_pair(&mut weights, 0, 910.0, 5.0, 0.0, 450.0, 100.0);
    assert!((weights.iter().sum::<f32>() - 1.0).abs() < 1e-5);
    let new_sizes = compute_split_sizes(910.0, 5.0, &weights);
    assert!((new_sizes[0] - 447.5).abs() < 1.5);
    assert!((new_sizes[2] - 300.0).abs() < 1.5);
}

#[test]
fn privacy_mode_masks_chart_trade_line_labels() {
    let pos = PositionItem {
        ticket: 101,
        symbol: "EURUSD".into(),
        side: "BUY".into(),
        volume: 0.75,
        open_price: 1.1000,
        current_price: 1.1050,
        sl: 0.0,
        tp: 0.0,
        profit: 375.0,
        swap: -2.0,
        open_time: 1_700_000_000,
        comment: String::new(),
        tick_value: 1.0,
        tick_size: 1e-5,
    };
    assert_eq!(format_position_line_label(&pos, false), "BUY 0.75 (+375.00)");
    let masked_pos = format_position_line_label(&pos, true);
    assert_eq!(masked_pos, "BUY •••• (••••)");
    assert!(!masked_pos.contains("0.75"));
    assert!(!masked_pos.contains("375"));

    let ord = OrderItem {
        ticket: 202,
        symbol: "EURUSD".into(),
        order_type: "BUY_LIMIT".into(),
        volume: 1.50,
        price: 1.0950,
        sl: 0.0,
        tp: 0.0,
        time_setup: 1_700_000_000,
        comment: String::new(),
        tick_value: 1.0,
        tick_size: 1e-5,
    };
    assert_eq!(format_order_line_label(&ord, false), "BUY_LIMIT 1.5 #202");
    let masked_ord = format_order_line_label(&ord, true);
    assert_eq!(masked_ord, "BUY_LIMIT •••• #202");
    assert!(!masked_ord.contains("1.5"));

    let mut pos_with_sl = pos.clone();
    pos_with_sl.sl = 1.0975;
    assert_eq!(format_position_line_label(&pos_with_sl, false), "BUY 0.75 (+375.00 | +2.00R)");

    let spec = TradeLineSpec {
        open_price: 1.08453,
        sl_price: 1.08656,
        ref_risk_dist: None,
        is_buy: false,
        volume: 0.10,
        tick_value: 1.0,
        tick_size: 1e-5,
        live_price: Some(1.08596),
        live_profit: Some(-14.30),
    };
    assert_eq!(
        format_stop_line_label("SL", 1.08656, false, 5, spec, false),
        "-1.00R SL (-20.30)"
    );
    assert_eq!(
        format_stop_line_label("TP", 1.07897, false, 5, spec, false),
        "+2.74R TP (+55.60)"
    );
    assert_eq!(
        format_stop_line_label("SL", 1.08656, true, 5, spec, true),
        "-1.00R SL -> 1.08656 (••••)"
    );
}

#[test]
fn new_candles_preserve_manual_price_scale_and_offset() {
    let mut st = ChartState::default();
    sync_chart_dataset_state(&mut st, "EURUSD", Timeframe::M15, 500);
    assert!(st.auto_price_scale);

    // User switches to manual scale and custom offset
    st.auto_price_scale = false;
    st.manual_min_price = 1.0700;
    st.manual_max_price = 1.0950;
    st.right_offset_bars = -11.5;
    st.bar_spacing = 14.0;

    // New candle arrives on the same symbol & timeframe
    sync_chart_dataset_state(&mut st, "EURUSD", Timeframe::M15, 501);
    assert!(!st.auto_price_scale);
    assert_eq!(st.right_offset_bars, -11.5);
    assert_eq!(st.bar_spacing, 14.0);
    assert_eq!(st.manual_min_price, 1.0700);
    assert_eq!(st.manual_max_price, 1.0950);
}

#[test]
fn first_bar_load_keeps_restored_view() {
    let mut st = ChartState {
        auto_price_scale: false,
        manual_min_price: 1.07,
        manual_max_price: 1.095,
        right_offset_bars: 24.0,
        bar_spacing: 12.5,
        ..ChartState::default()
    };
    sync_chart_dataset_state(&mut st, "EURUSD", Timeframe::M15, 500);
    assert!(!st.auto_price_scale);
    assert_eq!((st.manual_min_price, st.manual_max_price), (1.07, 1.095));
    assert_eq!((st.right_offset_bars, st.bar_spacing), (24.0, 12.5));
}

#[test]
fn timeframe_change_on_same_symbol_keeps_manual_price_scale() {
    let mut st = ChartState::default();
    sync_chart_dataset_state(&mut st, "EURUSD", Timeframe::M15, 500);

    // User manually sets a price range, scroll offset, and spacing on M15.
    st.auto_price_scale = false;
    st.manual_min_price = 1.0700;
    st.manual_max_price = 1.0950;
    st.right_offset_bars = 24.0;
    st.bar_spacing = 12.5;

    // Switching timeframe (same symbol) must not force auto-scale or jump candles to the right.
    sync_chart_dataset_state(&mut st, "EURUSD", Timeframe::H1, 500);
    assert!(!st.auto_price_scale);
    assert_eq!(st.manual_min_price, 1.0700);
    assert_eq!(st.manual_max_price, 1.0950);
    assert_eq!(st.right_offset_bars, 24.0);
    assert_eq!(st.bar_spacing, 12.5);

    // Switching to a different symbol must still reset to auto-scale.
    sync_chart_dataset_state(&mut st, "XAUUSD", Timeframe::H1, 500);
    assert!(st.auto_price_scale);
}

#[test]
fn same_level_sl_tp_labels_do_not_overlap() {
    let plot_rect = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(600.0, 400.0));
    let mut placed = Vec::new();
    let sz = Vec2::new(90.0, 15.0);

    let r1 = resolve_right_label_rect(plot_rect, 200.0, sz, &mut placed);
    let r2 = resolve_right_label_rect(plot_rect, 200.0, sz, &mut placed);
    let r3 = resolve_right_label_rect(plot_rect, 204.0, sz, &mut placed);

    assert!(!r1.intersects(r2));
    assert!(!r1.intersects(r3));
    assert!(!r2.intersects(r3));
    assert_eq!(r1.max.y, r2.max.y);
    assert!(r2.max.x < r1.min.x);
    for r in [r1, r2, r3] {
        assert!(plot_rect.contains_rect(r));
    }
}

#[test]
fn label_transparency_increases_with_candle_overlap() {
    let pill = Rect::from_min_max(Pos2::new(400.0, 180.0), Pos2::new(500.0, 200.0));
    let empty = candle_overlap_opacity(pill, &[]);
    assert!((empty - 1.0).abs() < 1e-6);

    let far = Rect::from_min_max(Pos2::new(100.0, 100.0), Pos2::new(110.0, 220.0));
    assert!((candle_overlap_opacity(pill, &[(far, 1.0)]) - 1.0).abs() < 1e-6);

    let one_candle = vec![(Rect::from_min_max(Pos2::new(440.0, 170.0), Pos2::new(446.0, 210.0)), 1.0)];
    let a1 = candle_overlap_opacity(pill, &one_candle);

    let three_candles = vec![
        (Rect::from_min_max(Pos2::new(430.0, 170.0), Pos2::new(438.0, 210.0)), 1.0),
        (Rect::from_min_max(Pos2::new(442.0, 170.0), Pos2::new(450.0, 210.0)), 1.0),
        (Rect::from_min_max(Pos2::new(454.0, 170.0), Pos2::new(462.0, 210.0)), 1.0),
    ];
    let a3 = candle_overlap_opacity(pill, &three_candles);

    let heavy = vec![(Rect::from_min_max(Pos2::new(410.0, 175.0), Pos2::new(490.0, 205.0)), 1.0)];
    let a_heavy = candle_overlap_opacity(pill, &heavy);

    assert!(a1 <= 0.38 && a1 > a3);
    assert!(a3 > a_heavy && a_heavy >= 0.08);
}

#[test]
fn candles_reach_right_moves_labels_to_left_without_overlap() {
    let plot_rect = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(600.0, 400.0));
    let shifted_left = vec![(Rect::from_min_max(Pos2::new(350.0, 100.0), Pos2::new(360.0, 200.0)), 1.0)];
    assert!(!candles_reach_right(plot_rect, &shifted_left));

    let near_right = vec![(Rect::from_min_max(Pos2::new(520.0, 100.0), Pos2::new(530.0, 200.0)), 1.0)];
    assert!(candles_reach_right(plot_rect, &near_right));

    let mut placed = Vec::new();
    let sz = Vec2::new(90.0, 15.0);
    let r1 = resolve_side_label_rect(plot_rect, 200.0, sz, LabelSide::Left, &mut placed);
    let r2 = resolve_side_label_rect(plot_rect, 200.0, sz, LabelSide::Left, &mut placed);
    assert!(!r1.intersects(r2));
    assert!(r1.min.x < 20.0);
    assert!(r2.min.x > r1.max.x);
    assert!(plot_rect.contains_rect(r1));
    assert!(plot_rect.contains_rect(r2));
}

#[test]
fn micro_candle_color_falls_back_to_border_or_wick_when_body_matches_bg() {
    let white = eframe::egui::Color32::WHITE;
    let black = eframe::egui::Color32::BLACK;
    assert_eq!(micro_candle_color(white, black, black, white, 1.0), black);
    assert_eq!(micro_candle_color(white, white, black, white, 1.0), black);
    assert_eq!(micro_candle_color(black, black, black, white, 1.0), black);
}

#[test]
fn fmt_time_uses_weekday_day_month_year_hh_mm() {
    // 2026-12-14 17:08:00 UTC (Monday)
    let ts = 1797268080;
    assert_eq!(fmt_time(ts, Timeframe::M15, Language::English), "Monday 14 December 2026 17:08");
    assert_eq!(fmt_time(ts, Timeframe::D1, Language::English), "Monday 14 December 2026 17:08");
    assert_eq!(fmt_time(ts, Timeframe::M15, Language::Turkish), "Pazartesi 14 Aralık 2026 17:08");
    assert_eq!(fmt_axis_time(ts, Timeframe::M15, Language::English), "17:08");
    assert_eq!(fmt_axis_time(ts, Timeframe::H4, Language::Turkish), "17:08");
    assert_eq!(fmt_axis_time(ts, Timeframe::D1, Language::English), "14 Dec");
    assert_eq!(fmt_axis_time(ts, Timeframe::D1, Language::Turkish), "14 Ara");
    assert_eq!(fmt_axis_time(ts, Timeframe::W1, Language::English), "W51 14 Dec");
    assert_eq!(fmt_axis_time(ts, Timeframe::W1, Language::Turkish), "H51 14 Ara");
}

#[test]
fn radial_favorites_wheel_maps_angles_and_deadzone() {
    let center = Pos2::new(300.0, 300.0);
    // Inside inner deadzone -> None
    assert_eq!(super::draw::radial_sector_for_pos(center, Some(Pos2::new(310.0, 305.0)), 4, 34.0), None);
    // Top -> sector 0
    assert_eq!(super::draw::radial_sector_for_pos(center, Some(Pos2::new(300.0, 230.0)), 4, 34.0), Some(0));
    // Right -> sector 1
    assert_eq!(super::draw::radial_sector_for_pos(center, Some(Pos2::new(370.0, 300.0)), 4, 34.0), Some(1));
    // Bottom -> sector 2
    assert_eq!(super::draw::radial_sector_for_pos(center, Some(Pos2::new(300.0, 370.0)), 4, 34.0), Some(2));
    // Left -> sector 3
    assert_eq!(super::draw::radial_sector_for_pos(center, Some(Pos2::new(230.0, 300.0)), 4, 34.0), Some(3));
}

#[test]
fn left_held_right_press_toggles_magnifier() {
    use eframe::egui::{self, PointerButton::{Secondary, Primary}};
    let ctx = egui::Context::default();
    let mut state = ChartState::default();
    // One frame with a single button change; returns whether the chord owned it.
    let mut frame = |button, pressed| {
        let pos = Pos2::new(10.0, 10.0);
        let event = egui::Event::PointerButton { pos, button, pressed, modifiers: Default::default() };
        let input = egui::RawInput { events: vec![egui::Event::PointerMoved(pos), event], ..Default::default() };
        let mut owned = false;
        let mut out = ctx.run_ui(input, |ui| {
            owned = ui.input(|i| state.apply_magnifier_chord(&i.pointer, true));
        });
        out.textures_delta.clear();
        (owned, state.magnifier_enabled)
    };

    assert_eq!(frame(Secondary, true), (false, false), "plain right-click");
    assert_eq!(frame(Secondary, false), (false, false));

    for on in [true, false] {
        assert_eq!(frame(Primary, true), (false, !on));
        assert_eq!(frame(Secondary, true), (true, on));
        assert_eq!(frame(Secondary, false), (true, on));
        assert_eq!(frame(Primary, false), (true, on), "release click is swallowed");
    }

    assert_eq!(frame(Primary, true), (false, false), "next click is normal");


    // Left released first, then pressed again while right is still held: chord keeps the mouse.
    assert_eq!(frame(Secondary, true), (true, true));
    assert_eq!(frame(Primary, false), (true, true));
    assert_eq!(frame(Primary, true), (true, true));
    assert_eq!(frame(Primary, false), (true, true));
    assert_eq!(frame(Secondary, false), (true, true));
}

#[test]
fn drag_sl_or_tp_onto_another_box_snaps_to_same_level() {
    use super::render::snap_trade_drag_to_box;

    let other_sl_box = Rect::from_min_max(Pos2::new(500.0, 200.0), Pos2::new(590.0, 218.0));
    let other_tp_box = Rect::from_min_max(Pos2::new(500.0, 100.0), Pos2::new(590.0, 118.0));
    let other_sl = TradeDragState {
        ticket: 202,
        is_order: false,
        is_buy: true,
        open_price: 1.1000,
        orig_sl: 1.0950,
        orig_tp: 1.1100,
        kind: TradeDragKind::Sl,
        preview_price: 1.0950,
    };
    let other_tp = TradeDragState {
        kind: TradeDragKind::Tp,
        ..other_sl
    };
    let hits = vec![(other_sl_box, other_sl), (other_tp_box, other_tp)];

    // Dragging SL onto another SL box snaps to 1.0950.
    let drag_sl = TradeDragState {
        ticket: 101,
        is_order: false,
        is_buy: true,
        open_price: 1.1020,
        orig_sl: 1.0960,
        orig_tp: 1.1120,
        kind: TradeDragKind::Sl,
        preview_price: 1.0960,
    };
    assert_eq!(
        snap_trade_drag_to_box(Pos2::new(540.0, 209.0), &drag_sl, 1.0942, &hits),
        Some(1.0950)
    );
    // Dragging SL onto a TP box does not snap to TP.
    assert_eq!(
        snap_trade_drag_to_box(Pos2::new(540.0, 109.0), &drag_sl, 1.1100, &hits),
        None
    );

    // Dragging TP onto another TP box snaps to 1.1100.
    let drag_tp = TradeDragState {
        kind: TradeDragKind::Tp,
        ..drag_sl
    };
    assert_eq!(
        snap_trade_drag_to_box(Pos2::new(540.0, 109.0), &drag_tp, 1.1088, &hits),
        Some(1.1100)
    );

    // Dragging FromEntry onto SL/TP box snaps to matching SL/TP level.
    let drag_entry = TradeDragState {
        kind: TradeDragKind::FromEntry,
        ..drag_sl
    };
    assert_eq!(
        snap_trade_drag_to_box(Pos2::new(540.0, 209.0), &drag_entry, 1.0945, &hits),
        Some(1.0950)
    );
    assert_eq!(
        snap_trade_drag_to_box(Pos2::new(540.0, 109.0), &drag_entry, 1.1092, &hits),
        Some(1.1100)
    );
}
