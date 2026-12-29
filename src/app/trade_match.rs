//! Trade Match System: shows which primary trades are matched to trades on other accounts
//! (`AMUI:` tag or explicit ticket link) and lets the user link/unlink tickets manually.
//! Only matched trades get SL/TP synced; see `multi_account::pair_positions_for_slave`.

use eframe::egui::{self, RichText};

use crate::i18n::{terminal_display_label, trade_match_summary};
use crate::mt5_pipe::{
    ORDER_TYPE_BUY_LIMIT, ORDER_TYPE_BUY_STOP, ORDER_TYPE_SELL_LIMIT, ORDER_TYPE_SELL_STOP,
    POS_TYPE_BUY,
};
use crate::multi_account::{
    match_orders, match_positions, ticket_match_hash, ManualTicketLink, MultiCommand,
};
use crate::theme::ThemePalette;

use super::AdvancedMetaApp;

struct Target {
    label: String,
    ticket: i64,
    by_tag: bool,
    exe: String,
    hash: String,
}

struct PrimaryRow {
    ticket: i64,
    text: String,
    targets: Vec<Target>,
}

fn side(pos_type: i32) -> &'static str {
    if pos_type == POS_TYPE_BUY {
        "BUY"
    } else {
        "SELL"
    }
}

fn order_side(ord_type: i32) -> &'static str {
    match ord_type as u32 {
        ORDER_TYPE_BUY_LIMIT => "BUY LIMIT",
        ORDER_TYPE_SELL_LIMIT => "SELL LIMIT",
        ORDER_TYPE_BUY_STOP => "BUY STOP",
        ORDER_TYPE_SELL_STOP => "SELL STOP",
        _ => "ORDER",
    }
}

impl AdvancedMetaApp {
    /// Drops manual links whose ticket closed, and pushes changes to the multi-account worker.
    pub(super) fn sync_manual_links(&mut self) {
        let slots = &self.multi_slots;
        // Unknown / offline accounts keep their links: only prune when the account is live and the ticket is gone.
        let live = |exe: &str, t: i64| match slots.iter().find(|s| s.exe_path.eq_ignore_ascii_case(exe)) {
            Some(s) if s.connected && s.account.is_some() => {
                s.positions.iter().any(|p| p.ticket == t || p.pos_id == t) || s.orders.iter().any(|o| o.ticket == t)
            }
            _ => true,
        };
        self.manual_ticket_links
            .retain(|l| live(&l.primary_exe, l.primary_ticket) && live(&l.target_exe, l.target_ticket));
        if self.manual_ticket_links != self.last_sent_manual_links {
            self.last_sent_manual_links = self.manual_ticket_links.clone();
            self.multi_bridge
                .send(MultiCommand::SetManualLinks(self.manual_ticket_links.clone()));
        }
    }

    /// Collapsible panel shown at the top of the Multi Accounts and Guardian drawers.
    pub(super) fn render_trade_match_panel(
        &mut self,
        ui: &mut egui::Ui,
        id: &str,
        include_guarded: bool,
    ) {
        let pal = ThemePalette::for_theme(self.theme);
        let lang = self.language;
        let s = self.s();
        let hidden = self.hide_sensitive_info;
        let primary_exe = self.primary_terminal_exe();

        let mut rows: Vec<PrimaryRow> = Vec::new();
        // (account label, ticket, symbol, side, exe): positions/orders on other accounts with no match.
        let mut orphans: Vec<(String, i64, String, &'static str, String)> = Vec::new();
        let mut matched = 0usize;
        if let Some(prim) = self
            .multi_slots
            .iter()
            .find(|sl| sl.connected && sl.exe_path.eq_ignore_ascii_case(&primary_exe))
        {
            let pos_offset = 0usize;
            for p in &prim.positions {
                rows.push(PrimaryRow {
                    ticket: p.ticket,
                    text: format!("#{} {} {}", p.ticket, p.symbol, side(p.pos_type)),
                    targets: Vec::new(),
                });
            }
            let ord_offset = prim.positions.len();
            for o in &prim.orders {
                rows.push(PrimaryRow {
                    ticket: o.ticket,
                    text: format!("#{} {} {}", o.ticket, o.symbol, order_side(o.ord_type)),
                    targets: Vec::new(),
                });
            }
            for (idx, sl) in self.multi_slots.iter().enumerate() {
                let multi_on = self.multi_enabled.get(&sl.exe_path).copied().unwrap_or(true);
                let guarded_on = include_guarded
                    && self
                        .guardian_accounts
                        .iter()
                        .any(|(g, &on)| on && g.eq_ignore_ascii_case(&sl.exe_path));
                if !sl.connected
                    || (!multi_on && !guarded_on)
                    || sl.exe_path.eq_ignore_ascii_case(&primary_exe)
                {
                    continue;
                }
                let label = terminal_display_label(lang, &sl.label, idx, hidden);
                let pos_pairs = match_positions(
                    &primary_exe,
                    &prim.positions,
                    &sl.exe_path,
                    &sl.positions,
                    &self.manual_ticket_links,
                );
                matched += pos_pairs.len();
                for &(mi, si, by_tag) in &pos_pairs {
                    let pt = prim.positions[mi].ticket;
                    let st = sl.positions[si].ticket;
                    rows[pos_offset + mi].targets.push(Target {
                        label: label.clone(),
                        ticket: st,
                        by_tag,
                        exe: sl.exe_path.clone(),
                        hash: ticket_match_hash(&primary_exe, pt, &sl.exe_path, st),
                    });
                }
                for (si, p) in sl.positions.iter().enumerate() {
                    if !pos_pairs.iter().any(|&(_, j, _)| j == si) {
                        orphans.push((
                            label.clone(),
                            p.ticket,
                            p.symbol.clone(),
                            side(p.pos_type),
                            sl.exe_path.clone(),
                        ));
                    }
                }

                let ord_pairs = match_orders(
                    &primary_exe,
                    &prim.orders,
                    &sl.exe_path,
                    &sl.orders,
                    &self.manual_ticket_links,
                );
                matched += ord_pairs.len();
                for &(mi, si, by_tag) in &ord_pairs {
                    let pt = prim.orders[mi].ticket;
                    let st = sl.orders[si].ticket;
                    rows[ord_offset + mi].targets.push(Target {
                        label: label.clone(),
                        ticket: st,
                        by_tag,
                        exe: sl.exe_path.clone(),
                        hash: ticket_match_hash(&primary_exe, pt, &sl.exe_path, st),
                    });
                }
                for (si, o) in sl.orders.iter().enumerate() {
                    if !ord_pairs.iter().any(|&(_, j, _)| j == si) {
                        orphans.push((
                            label.clone(),
                            o.ticket,
                            o.symbol.clone(),
                            order_side(o.ord_type),
                            sl.exe_path.clone(),
                        ));
                    }
                }
            }
        }
        let has_others = !orphans.is_empty() || rows.iter().any(|r| !r.targets.is_empty());
        let non_matching = orphans.len() + if has_others { rows.iter().filter(|r| r.targets.is_empty()).count() } else { 0 };

        let title = format!("{} — {}", s.accounts.tm_heading, trade_match_summary(lang, matched, non_matching));
        let mut unmatch: Option<(i64, String, i64)> = None;
        egui::CollapsingHeader::new(RichText::new(title).strong())
            .id_salt(id)
            .default_open(false)
            .show(ui, |ui| {
                if rows.is_empty() {
                    ui.weak(s.accounts.tm_no_primary);
                }
                for r in &rows {
                    ui.horizontal_wrapped(|ui| {
                        ui.monospace(&r.text);
                        if r.targets.is_empty() && has_others {
                            crate::ui_icons::icon(ui, crate::ui_icons::UiIcon::Warning, 13.0, pal.warn_fg);
                            ui.colored_label(pal.warn_fg, s.accounts.tm_non_matching)
                                .on_hover_text(s.accounts.tm_blocked);
                        }
                        for t in &r.targets {
                            let src = if t.by_tag { s.accounts.tm_src_tag } else { s.accounts.tm_src_ticket };
                            crate::ui_icons::icon(ui, crate::ui_icons::UiIcon::ArrowRight, 13.0, pal.ok_fg);
                            ui.colored_label(
                                pal.ok_fg,
                                format!("{} #{} [{} · #{}]", t.label, t.ticket, src, &t.hash[..6.min(t.hash.len())]),
                            );
                            if !t.by_tag && ui.small_button(s.accounts.tm_unmatch_btn).clicked() {
                                unmatch = Some((r.ticket, t.exe.clone(), t.ticket));
                            }
                        }
                    });
                }
                for (label, ticket, sym, sd, _) in &orphans {
                    ui.horizontal_wrapped(|ui| {
                        ui.monospace(format!("{label} #{ticket} {sym} {sd}"));
                        crate::ui_icons::icon(ui, crate::ui_icons::UiIcon::Warning, 13.0, pal.warn_fg);
                        ui.colored_label(pal.warn_fg, s.accounts.tm_blocked);
                    });
                }
                if rows.is_empty() || orphans.is_empty() {
                    return;
                }
                ui.horizontal_wrapped(|ui| {
                    let ptxt = self
                        .tm_primary_pick
                        .and_then(|t| rows.iter().find(|r| r.ticket == t))
                        .map_or(s.accounts.tm_pick_primary.to_string(), |r| r.text.clone());
                    egui::ComboBox::from_id_salt((id, "p")).selected_text(ptxt).show_ui(ui, |ui| {
                        for r in &rows {
                            ui.selectable_value(&mut self.tm_primary_pick, Some(r.ticket), &r.text);
                        }
                    });
                    let ttxt = self
                        .tm_target_pick
                        .as_ref()
                        .map_or(s.accounts.tm_pick_target.to_string(), |(e, t, _)| {
                            orphans
                                .iter()
                                .find(|o| o.1 == *t && o.4 == *e)
                                .map_or(format!("#{t}"), |o| format!("{} #{}", o.0, o.1))
                        });
                    egui::ComboBox::from_id_salt((id, "t")).selected_text(ttxt).show_ui(ui, |ui| {
                        for (label, ticket, sym, sd, exe) in &orphans {
                            ui.selectable_value(
                                &mut self.tm_target_pick,
                                Some((exe.clone(), *ticket, sym.clone())),
                                format!("{label} #{ticket} {sym} {sd}"),
                            );
                        }
                    });
                    let ready = self.tm_primary_pick.is_some() && self.tm_target_pick.is_some();
                    if ui.add_enabled(ready, egui::Button::new(s.accounts.tm_match_btn)).clicked() {
                        if let (Some(pt), Some((te, tt, ts))) = (self.tm_primary_pick.take(), self.tm_target_pick.take()) {
                            // One link per (primary ticket, account) and per target ticket.
                            self.manual_ticket_links.retain(|l| {
                                !(l.primary_exe.eq_ignore_ascii_case(&primary_exe)
                                    && l.target_exe.eq_ignore_ascii_case(&te)
                                    && (l.primary_ticket == pt || l.target_ticket == tt))
                            });
                            self.manual_ticket_links.push(ManualTicketLink::new(
                                primary_exe.clone(),
                                pt,
                                te,
                                tt,
                                ts,
                            ));
                        }
                    }
                });
            });
        if let Some((pt, te, tt)) = unmatch {
            self.manual_ticket_links.retain(|l| {
                !(l.primary_exe.eq_ignore_ascii_case(&primary_exe)
                    && l.primary_ticket == pt
                    && l.target_ticket == tt
                    && l.target_exe.eq_ignore_ascii_case(&te))
            });
        }
        ui.separator();
    }
}
