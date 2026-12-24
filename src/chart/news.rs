//! News markers on the plot and the countdown pill under the next one's sign.

use eframe::egui::{Color32,CornerRadius, FontId, Painter, Pos2, Rect, Stroke, Vec2};

use crate::app::impact_color;
use crate::drawings::ChartTransform;
use crate::news::{fmt_countdown, next_event, NewsFilter, NewsItem};
use crate::theme::{contrast_text, ThemePalette};

use super::geometry::draw_dotted_segment;

#[derive(Clone, Copy)]
pub struct NewsOverlay<'a> {
    pub items: &'a [NewsItem],
    pub filter: NewsFilter,
    /// Current time, UTC.
    pub now: i64,
    /// Broker server time minus UTC.
    pub server_offset: i64,
}

#[allow(clippy::too_many_arguments)]
pub(super) fn draw_news(
    outer: &Painter,
    plot_rect: Rect,
    time_axis_rect: Rect,
    xf: &ChartTransform<'_>,
    symbol: &str,
    news: NewsOverlay<'_>,
    hover: Option<Pos2>,
    pal: &ThemePalette,
) {
    let painter = outer.with_clip_rect(plot_rect);
    let badge_y = plot_rect.max.y - 10.0;
    let mut hovered: Vec<&NewsItem> = Vec::new();
    // Draw lower-impact events first so the highest-impact badge/line wins when timestamps tie.
    let mut visible: Vec<&NewsItem> = news
        .items
        .iter()
        .filter(|i| news.filter.shows(i, symbol, news.now))
        .collect();
    visible.sort_by_key(|i| (i.time, std::cmp::Reverse(i.impact as u8)));
    for item in visible {
        let x = xf.time_to_x(item.time + news.server_offset);
        if x < plot_rect.min.x || x > plot_rect.max.x {
            continue;
        }
        let color = impact_color(item.impact, pal);
        draw_dotted_segment(
            &painter,
            Pos2::new(x, plot_rect.min.y),
            Pos2::new(x, plot_rect.max.y),
            Stroke::new(1.0, color.gamma_multiply(0.45)),
        );
        // Clock badge.
        let c = Pos2::new(x, badge_y);
        let fg = contrast_text(color);
        painter.circle_filled(c, 7.0, color);
        painter.line_segment([c, c - Vec2::new(0.0, 4.5)], Stroke::new(1.5, fg));
        painter.line_segment([c, c + Vec2::new(3.5, 0.0)], Stroke::new(1.5, fg));
        if hover.is_some_and(|p| p.distance(c) <= 8.0) {
            hovered.push(item);
        }
    }
    hovered.sort_by_key(|i| i.impact as u8);

    let mut tip_bottom = badge_y - 12.0;
    if let Some(next) = next_event(news.items, &news.filter, symbol, news.now) {
        let imminent = next.imminent_high(news.now);
        let pulse_on = news.now % 2 == 0;
        let color = impact_color(next.impact, pal);
        let bg = if imminent && !pulse_on { color.gamma_multiply(0.65) } else { color };
        let fg = contrast_text(color);
        let galley = painter.layout_no_wrap(fmt_countdown(next.time - news.now), FontId::proportional(12.0), fg);
        let size = galley.size() + Vec2::new(14.0, 3.0);
        // Under the news sign; clamped so it stays on the axis when the sign is off-screen.
        let min_x = time_axis_rect.min.x + size.x / 2.0 + 2.0;
        let max_x = (time_axis_rect.max.x - size.x / 2.0 - 2.0).max(min_x);
        let x = xf.time_to_x(next.time + news.server_offset).clamp(min_x, max_x);
        let rect = Rect::from_center_size(Pos2::new(x, time_axis_rect.center().y), size);
        // Unclipped painter: the pill sits on the time axis, outside the plot.
        outer.rect_filled(rect, CornerRadius::same(8), bg);
        outer.galley(rect.min + Vec2::new(7.0, 1.5), galley, fg);
        if hover.is_some_and(|p| rect.contains(p)) {
            hovered = vec![next];
            tip_bottom = rect.min.y - 4.0;
        }
    }

    if !hovered.is_empty() {
        let lines: Vec<String> = hovered
            .iter()
            .map(|i| {
                let time = chrono::DateTime::from_timestamp(i.time, 0)
                    .map(|t| t.with_timezone(&chrono::Local).format("%d.%m %H:%M").to_string())
                    .unwrap_or_default();
                let mut line = format!("{time}  {}  [{:?}]  {}", i.currency, i.impact, i.title);
                if !i.forecast.is_empty() || !i.previous.is_empty() {
                    line.push_str(&format!("\n    F: {}   P: {}", i.forecast, i.previous));
                }
                line
            })
            .collect();
        let galley = painter.layout_no_wrap(lines.join("\n"), FontId::proportional(11.5), Color32::PLACEHOLDER);
        let size = galley.size() + Vec2::splat(10.0);
        let x = hover.map_or(0.0, |p| p.x - size.x / 2.0);
        let x = x.clamp(plot_rect.min.x, (plot_rect.max.x - size.x).max(plot_rect.min.x));
        let tip = Rect::from_min_size(Pos2::new(x, tip_bottom - size.y), size);
        outer.rect_filled(tip, CornerRadius::same(4), pal.hud_bg);
        outer.rect_stroke(tip, CornerRadius::same(4), Stroke::new(1.0, pal.chart_border), eframe::egui::StrokeKind::Outside);
        outer.galley(tip.min + Vec2::splat(5.0), galley, pal.axis_text);
    }
}
