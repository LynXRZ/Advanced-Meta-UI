use std::collections::{HashMap, HashSet};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use crate::mt5_pipe::{
    round_to_digits, AnyMt5Client, PipeOrder, PipePosition, PipeTradeResult, MAGIC_MULTI_TRADER,
};

use super::format_trade_msg;
use super::types::{
    AccountExecLog, LinkedEntry, ManagedPipe, ManualTicketLink, MultiEvent, OrdRetryState,
    SltpRetryState, SyncConfigState, TrackedLinkedOrder, TrackedLinkedPosition,
};

/// Manual links as `comment_links` batches (`MANUAL:<n>`), so the strict pairing treats them like broadcast links.
pub(super) fn manual_to_comment_links(links: &[ManualTicketLink]) -> HashMap<String, Vec<LinkedEntry>> {
    let e = |exe: &str, ticket, symbol: &str| LinkedEntry {
        exe_path: exe.to_string(),
        ticket,
        symbol: symbol.to_string(),
    };
    links
        .iter()
        .enumerate()
        .map(|(i, l)| {
            (
                format!("MANUAL:{i}"),
                vec![e(&l.primary_exe, l.primary_ticket, ""), e(&l.target_exe, l.target_ticket, &l.target_symbol)],
            )
        })
        .collect()
}

pub(super) fn is_ct_position_match(m: &PipePosition, s_comment: &str) -> bool {
    let rest = if let Some(r) = s_comment.strip_prefix("CTO:") {
        r
    } else if let Some(r) = s_comment.strip_prefix("CT:") {
        r
    } else {
        return false;
    };
    let Ok(id) = rest.trim().parse::<i64>() else {
        return false;
    };
    id > 0 && (id == m.ticket || (m.pos_id > 0 && id == m.pos_id))
}

pub(super) fn is_ct_order_match(m: &PipeOrder, s_comment: &str) -> bool {
    let rest = if let Some(r) = s_comment.strip_prefix("CTO:") {
        r
    } else if let Some(r) = s_comment.strip_prefix("CT:") {
        r
    } else {
        return false;
    };
    let Ok(id) = rest.trim().parse::<i64>() else {
        return false;
    };
    id > 0 && id == m.ticket
}

/// Positions of `slave` matched to `primary` (index pairs). `true` = matched by `AMUI:`/`CT:`/`CTO:` tag, `false` = manual/confirmed ticket link.
pub fn match_positions(
    primary_exe: &str,
    primary: &[PipePosition],
    slave_exe: &str,
    slave: &[PipePosition],
    links: &[ManualTicketLink],
) -> Vec<(usize, usize, bool)> {
    pair_positions_for_slave(primary_exe, primary, slave_exe, slave, &manual_to_comment_links(links))
        .into_iter()
        .map(|(mi, si)| {
            let by_tag = (primary[mi].comment.starts_with("AMUI:")
                && primary[mi].comment == slave[si].comment)
                || is_ct_position_match(&primary[mi], &slave[si].comment);
            (mi, si, by_tag)
        })
        .collect()
}

/// Pending orders of `slave` matched to `primary` (index pairs). `true` = matched by `AMUI:`/`CT:`/`CTO:` tag, `false` = manual/confirmed ticket link.
pub fn match_orders(
    primary_exe: &str,
    primary: &[PipeOrder],
    slave_exe: &str,
    slave: &[PipeOrder],
    links: &[ManualTicketLink],
) -> Vec<(usize, usize, bool)> {
    pair_orders_for_slave(primary_exe, primary, slave_exe, slave, &manual_to_comment_links(links))
        .into_iter()
        .map(|(mi, si)| {
            let by_tag = (primary[mi].comment.starts_with("AMUI:")
                && primary[mi].comment == slave[si].comment)
                || is_ct_order_match(&primary[mi], &slave[si].comment);
            (mi, si, by_tag)
        })
        .collect()
}

pub(super) fn positions_or_orders_changed(
    old_pos: &[PipePosition],
    new_pos: &[PipePosition],
    old_ord: &[PipeOrder],
    new_ord: &[PipeOrder],
) -> bool {
    if old_pos.len() != new_pos.len() || old_ord.len() != new_ord.len() {
        return true;
    }
    for (a, b) in old_pos.iter().zip(new_pos.iter()) {
        if a.ticket != b.ticket
            || (a.sl - b.sl).abs() > 1e-9
            || (a.tp - b.tp).abs() > 1e-9
            || (a.volume - b.volume).abs() > 1e-9
        {
            return true;
        }
    }
    for (a, b) in old_ord.iter().zip(new_ord.iter()) {
        if a.ticket != b.ticket
            || (a.open_price - b.open_price).abs() > 1e-9
            || (a.sl - b.sl).abs() > 1e-9
            || (a.tp - b.tp).abs() > 1e-9
            || (a.volume - b.volume).abs() > 1e-9
        {
            return true;
        }
    }
    false
}

pub(super) fn prices_differ(a: f64, b: f64, point: f64) -> bool {
    let a_set = a > 0.0;
    let b_set = b > 0.0;
    if a_set != b_set {
        return true;
    }
    if !a_set && !b_set {
        return false;
    }
    let eps = (point * 0.5).max(1e-7);
    (a - b).abs() > eps
}

pub(super) fn slot_is_sync_enabled(sync_cfg: &SyncConfigState, exe_path: &str) -> bool {
    if sync_cfg.primary_exe.eq_ignore_ascii_case(exe_path) {
        return false;
    }
    sync_cfg
        .enabled_exes
        .iter()
        .any(|e| e.eq_ignore_ascii_case(exe_path))
}

pub(super) fn get_or_fetch_sym_meta(
    pipe: &mut ManagedPipe,
    sym: &str,
    sym_meta: &mut HashMap<(String, String), (i32, f64)>,
) -> (i32, f64) {
    let key = (pipe.info.exe_path.to_lowercase(), sym.to_string());
    if let Some(&cached) = sym_meta.get(&key) {
        return cached;
    }
    if let Some(c) = pipe.client.as_mut() {
        if let Ok(si) = c.symbol_info(sym) {
            let meta = (si.digits, if si.point > 0.0 { si.point } else { 10f64.powi(-si.digits.max(0)) });
            sym_meta.insert(key, meta);
            return meta;
        }
    }
    (5, 1e-5)
}

pub(super) fn sync_linked_positions_sltp(
    pipes: &mut [ManagedPipe],
    comment_links: &HashMap<String, Vec<LinkedEntry>>,
    sync_cfg: &SyncConfigState,
    sym_meta: &mut HashMap<(String, String), (i32, f64)>,
    retry_map: &mut HashMap<(String, i64), SltpRetryState>,
    event_tx: &mpsc::Sender<MultiEvent>,
) -> bool {
    let Some(primary_pipe) = pipes
        .iter()
        .find(|p| p.state.connected && p.info.exe_path.eq_ignore_ascii_case(&sync_cfg.primary_exe))
    else {
        return false;
    };
    let primary_positions = primary_pipe.state.positions.clone();

    let mut live_slave_keys: Vec<(String, i64)> = Vec::new();
    for p in pipes.iter() {
        if slot_is_sync_enabled(sync_cfg, &p.info.exe_path) && p.state.connected {
            let exe_l = p.info.exe_path.to_lowercase();
            for sp in &p.state.positions {
                live_slave_keys.push((exe_l.clone(), sp.ticket));
            }
        }
    }
    retry_map.retain(|k, _| live_slave_keys.contains(k));

    struct PendingMod {
        slave_idx: usize,
        exe_lower: String,
        ticket: i64,
        symbol: String,
        digits: i32,
        target_sl: f64,
        target_tp: f64,
        live_sl: f64,
        live_tp: f64,
    }

    let mut pending: Vec<PendingMod> = Vec::new();
    let enabled_slave_indices: Vec<usize> = pipes
        .iter()
        .enumerate()
        .filter(|(_, p)| p.state.connected && slot_is_sync_enabled(sync_cfg, &p.info.exe_path))
        .map(|(i, _)| i)
        .collect();

    for slave_idx in enabled_slave_indices {
        let slave_exe = pipes[slave_idx].info.exe_path.clone();
        let slave_positions = pipes[slave_idx].state.positions.clone();
        let pairs = pair_positions_for_slave_filtered(
            &sync_cfg.primary_exe,
            &primary_positions,
            &slave_exe,
            &slave_positions,
            comment_links,
            !sync_cfg.auto_copy_active,
        );

        for (mi, si) in pairs {
            let mpos = &primary_positions[mi];
            let spos = &slave_positions[si];
            let live_sl = spos.sl;
            let live_tp = spos.tp;
            let live_sym = spos.symbol.clone();

            let (digits, point) = get_or_fetch_sym_meta(&mut pipes[slave_idx], &live_sym, sym_meta);
            let target_sl = round_to_digits(mpos.sl, digits);
            let target_tp = round_to_digits(mpos.tp, digits);
            if !prices_differ(target_sl, live_sl, point) && !prices_differ(target_tp, live_tp, point) {
                continue;
            }

            let exe_lower = slave_exe.to_lowercase();
            let key = (exe_lower.clone(), spos.ticket);
            let allow = match retry_map.get(&key) {
                None => true,
                Some(prev) => {
                    let target_changed = prices_differ(target_sl, prev.last_target_sl, point)
                        || prices_differ(target_tp, prev.last_target_tp, point);
                    let slave_changed_externally = prices_differ(live_sl, prev.last_live_sl, point)
                        || prices_differ(live_tp, prev.last_live_tp, point);
                    if target_changed || slave_changed_externally {
                        true
                    } else {
                        prev.fail_count < 3
                            && prev.last_attempt.elapsed() >= Duration::from_secs(3)
                    }
                }
            };
            if !allow {
                continue;
            }

            pending.push(PendingMod {
                slave_idx,
                exe_lower,
                ticket: spos.ticket,
                symbol: live_sym,
                digits,
                target_sl,
                target_tp,
                live_sl,
                live_tp,
            });
        }
    }

    if pending.is_empty() {
        return false;
    }

    let mut work: Vec<(PendingMod, AnyMt5Client, String)> = Vec::new();
    for item in pending {
        if let Some(c) = pipes[item.slave_idx].client.take() {
            let lbl = pipes[item.slave_idx].state.label.clone();
            work.push((item, c, lbl));
        }
    }
    if work.is_empty() {
        return false;
    }

    let results: Vec<(PendingMod, AnyMt5Client, String, PipeTradeResult)> = thread::scope(|s| {
        let mut handles = Vec::with_capacity(work.len());
        for (item, mut client, lbl) in work {
            handles.push(s.spawn(move || {
                let res = client.modify_sltp_with_digits(
                    item.ticket,
                    &item.symbol,
                    item.target_sl,
                    item.target_tp,
                    item.digits,
                );
                (item, client, lbl, res)
            }));
        }
        handles.into_iter().filter_map(|h| h.join().ok()).collect()
    });

    let mut logs = Vec::new();
    let mut any_ok = false;
    for (item, client, lbl, res) in results {
        let idx = item.slave_idx;
        let key = (item.exe_lower, item.ticket);
        if res.ok {
            any_ok = true;
            if let Some(sp) = pipes[idx]
                .state
                .positions
                .iter_mut()
                .find(|p| p.ticket == item.ticket)
            {
                sp.sl = item.target_sl;
                sp.tp = item.target_tp;
            }
            retry_map.insert(
                key,
                SltpRetryState {
                    last_target_sl: item.target_sl,
                    last_target_tp: item.target_tp,
                    last_live_sl: item.target_sl,
                    last_live_tp: item.target_tp,
                    fail_count: 0,
                    last_attempt: Instant::now(),
                },
            );
        } else {
            let next_fail = retry_map.get(&key).map(|r| r.fail_count.saturating_add(1)).unwrap_or(1);
            retry_map.insert(
                key,
                SltpRetryState {
                    last_target_sl: item.target_sl,
                    last_target_tp: item.target_tp,
                    last_live_sl: item.live_sl,
                    last_live_tp: item.live_tp,
                    fail_count: next_fail,
                    last_attempt: Instant::now(),
                },
            );
        }
        pipes[idx].client = Some(client);
        logs.push(AccountExecLog {
            label: lbl,
            ok: res.ok,
            message: format_trade_msg("Auto Sync SL/TP", &item.symbol, None, &res),
        });
    }

    if !logs.is_empty() {
        let _ = event_tx.send(MultiEvent::BatchLog {
            title: "Auto SL/TP Sync".to_string(),
            results: logs,
        });
    }
    any_ok
}

pub(super) fn sync_linked_positions_close(
    pipes: &mut [ManagedPipe],
    comment_links: &HashMap<String, Vec<LinkedEntry>>,
    sync_cfg: &SyncConfigState,
    tracked: &mut HashMap<(String, i64), TrackedLinkedPosition>,
    event_tx: &mpsc::Sender<MultiEvent>,
) -> bool {
    let Some(primary_pipe) = pipes
        .iter()
        .find(|p| p.state.connected && p.state.terminal_connected && p.info.exe_path.eq_ignore_ascii_case(&sync_cfg.primary_exe))
    else {
        return false;
    };
    let primary_exe_lower = sync_cfg.primary_exe.to_lowercase();
    let master_login = primary_pipe.state.account.as_ref().map(|a| a.login).unwrap_or(0);
    let primary_positions = primary_pipe.state.positions.clone();

    let mut live_slave_keys: HashSet<(String, i64)> = HashSet::new();
    let enabled_slave_indices: Vec<usize> = pipes
        .iter()
        .enumerate()
        .filter(|(_, p)| p.state.connected && p.state.terminal_connected && slot_is_sync_enabled(sync_cfg, &p.info.exe_path))
        .map(|(i, _)| i)
        .collect();

    let mut connected_slave_exes: HashSet<String> = HashSet::new();
    for &slave_idx in &enabled_slave_indices {
        let exe_l = pipes[slave_idx].info.exe_path.to_lowercase();
        connected_slave_exes.insert(exe_l.clone());
        for sp in &pipes[slave_idx].state.positions {
            live_slave_keys.insert((exe_l.clone(), sp.ticket));
        }
    }
    // Preserve tracked entries for temporarily disconnected slaves so a primary close
    // while a slave is offline still closes the slave position once it reconnects.
    tracked.retain(|k, v| {
        v.primary_exe_lower == primary_exe_lower
            && v.master_login == master_login
            && (!connected_slave_exes.contains(&k.0) || live_slave_keys.contains(k))
    });

    // Record currently paired positions so an external close on primary (e.g. mobile MT5)
    // is detected on the next poll and mirrored to the linked slave position(s).
    for &slave_idx in &enabled_slave_indices {
        let slave_exe = pipes[slave_idx].info.exe_path.clone();
        let slave_exe_l = slave_exe.to_lowercase();
        let slave_positions = &pipes[slave_idx].state.positions;
        for (mi, si) in pair_positions_for_slave_filtered(
            &sync_cfg.primary_exe,
            &primary_positions,
            &slave_exe,
            slave_positions,
            comment_links,
            !sync_cfg.auto_copy_active,
        ) {
            let mpos = &primary_positions[mi];
            let spos = &slave_positions[si];
            tracked
                .entry((slave_exe_l.clone(), spos.ticket))
                .and_modify(|e| {
                    e.primary_ticket = mpos.ticket;
                    e.primary_pos_id = mpos.pos_id;
                })
                .or_insert_with(|| TrackedLinkedPosition {
                    master_login,
                    primary_exe_lower: primary_exe_lower.clone(),
                    primary_ticket: mpos.ticket,
                    primary_pos_id: mpos.pos_id,
                    fail_count: 0,
                    last_attempt: Instant::now() - Duration::from_secs(10),
                });
        }
    }

    struct PendingClose {
        slave_idx: usize,
        exe_lower: String,
        ticket: i64,
        symbol: String,
        pos_type: i32,
        volume: f64,
        primary_ticket: i64,
    }

    let mut pending: Vec<PendingClose> = Vec::new();
    for &slave_idx in &enabled_slave_indices {
        let exe_l = pipes[slave_idx].info.exe_path.to_lowercase();
        for sp in &pipes[slave_idx].state.positions {
            let key = (exe_l.clone(), sp.ticket);
            let Some(t) = tracked.get(&key) else {
                continue;
            };
            let still_open_on_primary = primary_positions.iter().any(|p| {
                p.ticket == t.primary_ticket || (t.primary_pos_id > 0 && p.pos_id == t.primary_pos_id)
            });
            if still_open_on_primary {
                continue;
            }
            if t.fail_count >= 3 || (t.fail_count > 0 && t.last_attempt.elapsed() < Duration::from_secs(2)) {
                continue;
            }
            pending.push(PendingClose {
                slave_idx,
                exe_lower: exe_l.clone(),
                ticket: sp.ticket,
                symbol: sp.symbol.clone(),
                pos_type: sp.pos_type,
                volume: sp.volume,
                primary_ticket: t.primary_ticket,
            });
        }
    }

    if pending.is_empty() {
        return false;
    }

    let mut work: Vec<(PendingClose, AnyMt5Client, String)> = Vec::new();
    for item in pending {
        if let Some(client) = pipes[item.slave_idx].client.take() {
            let lbl = pipes[item.slave_idx].state.label.clone();
            work.push((item, client, lbl));
        }
    }
    if work.is_empty() {
        return false;
    }

    let results: Vec<(PendingClose, AnyMt5Client, String, PipeTradeResult)> = thread::scope(|s| {
        let mut handles = Vec::with_capacity(work.len());
        for (item, mut client, lbl) in work {
            handles.push(s.spawn(move || {
                let res = client.close_position(
                    item.ticket,
                    &item.symbol,
                    item.pos_type,
                    item.volume,
                    30,
                    MAGIC_MULTI_TRADER,
                );
                (item, client, lbl, res)
            }));
        }
        handles.into_iter().filter_map(|h| h.join().ok()).collect()
    });

    let mut logs = Vec::new();
    let mut any_ok = false;
    for (item, client, lbl, res) in results {
        let idx = item.slave_idx;
        let key = (item.exe_lower, item.ticket);
        if res.ok {
            any_ok = true;
            pipes[idx].state.positions.retain(|p| p.ticket != item.ticket);
            tracked.remove(&key);
        } else if let Some(t) = tracked.get_mut(&key) {
            t.fail_count = t.fail_count.saturating_add(1);
            t.last_attempt = Instant::now();
            if t.fail_count == 3 {
                logs.push(AccountExecLog {
                    label: lbl.clone(),
                    ok: false,
                    message: format!(
                        "Gave up closing {} #{} after 3 attempts, close it manually",
                        item.symbol, item.ticket
                    ),
                });
            }
        }
        pipes[idx].client = Some(client);
        logs.push(AccountExecLog {
            label: lbl,
            ok: res.ok,
            message: format_trade_msg(
                &format!("Sync Close #{}", item.primary_ticket),
                &item.symbol,
                None,
                &res,
            ),
        });
    }

    if !logs.is_empty() {
        let _ = event_tx.send(MultiEvent::BatchLog {
            title: "Auto Sync Close".to_string(),
            results: logs,
        });
    }
    any_ok
}

pub(super) fn order_was_filled_on_primary(
    primary_ticket: i64,
    primary_comment: &str,
    primary_positions: &[PipePosition],
) -> bool {
    primary_positions.iter().any(|p| {
        p.ticket == primary_ticket
            || p.pos_id == primary_ticket
            || (!primary_comment.is_empty() && p.comment == primary_comment)
    })
}

pub(super) fn sync_linked_orders_cancel(
    pipes: &mut [ManagedPipe],
    comment_links: &HashMap<String, Vec<LinkedEntry>>,
    sync_cfg: &SyncConfigState,
    tracked: &mut HashMap<(String, i64), TrackedLinkedOrder>,
    event_tx: &mpsc::Sender<MultiEvent>,
) -> bool {
    let Some(primary_pipe) = pipes
        .iter()
        .find(|p| p.state.connected && p.state.terminal_connected && p.info.exe_path.eq_ignore_ascii_case(&sync_cfg.primary_exe))
    else {
        return false;
    };
    let primary_exe_lower = sync_cfg.primary_exe.to_lowercase();
    let master_login = primary_pipe.state.account.as_ref().map(|a| a.login).unwrap_or(0);
    let primary_orders = primary_pipe.state.orders.clone();
    let primary_positions = primary_pipe.state.positions.clone();

    let mut live_slave_keys: HashSet<(String, i64)> = HashSet::new();
    let enabled_slave_indices: Vec<usize> = pipes
        .iter()
        .enumerate()
        .filter(|(_, p)| p.state.connected && p.state.terminal_connected && slot_is_sync_enabled(sync_cfg, &p.info.exe_path))
        .map(|(i, _)| i)
        .collect();

    let mut connected_slave_exes: HashSet<String> = HashSet::new();
    for &slave_idx in &enabled_slave_indices {
        let exe_l = pipes[slave_idx].info.exe_path.to_lowercase();
        connected_slave_exes.insert(exe_l.clone());
        for so in &pipes[slave_idx].state.orders {
            live_slave_keys.insert((exe_l.clone(), so.ticket));
        }
    }
    tracked.retain(|k, v| {
        v.primary_exe_lower == primary_exe_lower
            && v.master_login == master_login
            && (!connected_slave_exes.contains(&k.0) || live_slave_keys.contains(k))
    });

    for &slave_idx in &enabled_slave_indices {
        let slave_exe = pipes[slave_idx].info.exe_path.clone();
        let slave_exe_l = slave_exe.to_lowercase();
        let slave_orders = &pipes[slave_idx].state.orders;
        for (mi, si) in pair_orders_for_slave_filtered(
            &sync_cfg.primary_exe,
            &primary_orders,
            &slave_exe,
            slave_orders,
            comment_links,
            !sync_cfg.auto_copy_active,
        ) {
            let mord = &primary_orders[mi];
            let sord = &slave_orders[si];
            tracked
                .entry((slave_exe_l.clone(), sord.ticket))
                .and_modify(|e| {
                    e.primary_ticket = mord.ticket;
                    e.primary_comment = mord.comment.clone();
                })
                .or_insert_with(|| TrackedLinkedOrder {
                    master_login,
                    primary_exe_lower: primary_exe_lower.clone(),
                    primary_ticket: mord.ticket,
                    primary_comment: mord.comment.clone(),
                    fail_count: 0,
                    last_attempt: Instant::now() - Duration::from_secs(10),
                });
        }
    }

    struct PendingOrderCancel {
        slave_idx: usize,
        exe_lower: String,
        ticket: i64,
        symbol: String,
        primary_ticket: i64,
    }

    let mut pending: Vec<PendingOrderCancel> = Vec::new();
    let mut filled_keys: Vec<(String, i64)> = Vec::new();
    for &slave_idx in &enabled_slave_indices {
        let exe_l = pipes[slave_idx].info.exe_path.to_lowercase();
        for so in &pipes[slave_idx].state.orders {
            let key = (exe_l.clone(), so.ticket);
            let Some(t) = tracked.get(&key) else {
                continue;
            };
            if primary_orders.iter().any(|o| o.ticket == t.primary_ticket) {
                continue;
            }
            if order_was_filled_on_primary(t.primary_ticket, &t.primary_comment, &primary_positions)
            {
                filled_keys.push(key);
                continue;
            }
            if t.fail_count >= 3
                || (t.fail_count > 0 && t.last_attempt.elapsed() < Duration::from_secs(2))
            {
                continue;
            }
            pending.push(PendingOrderCancel {
                slave_idx,
                exe_lower: exe_l.clone(),
                ticket: so.ticket,
                symbol: so.symbol.clone(),
                primary_ticket: t.primary_ticket,
            });
        }
    }
    for k in filled_keys {
        tracked.remove(&k);
    }

    if pending.is_empty() {
        return false;
    }

    let mut work: Vec<(PendingOrderCancel, AnyMt5Client, String)> = Vec::new();
    for item in pending {
        if let Some(client) = pipes[item.slave_idx].client.take() {
            let lbl = pipes[item.slave_idx].state.label.clone();
            work.push((item, client, lbl));
        }
    }
    if work.is_empty() {
        return false;
    }

    let results: Vec<(PendingOrderCancel, AnyMt5Client, String, PipeTradeResult)> =
        thread::scope(|s| {
            let mut handles = Vec::with_capacity(work.len());
            for (item, mut client, lbl) in work {
                handles.push(s.spawn(move || {
                    let res = client.cancel_pending(item.ticket);
                    (item, client, lbl, res)
                }));
            }
            handles.into_iter().filter_map(|h| h.join().ok()).collect()
        });

    let mut logs = Vec::new();
    let mut any_ok = false;
    for (item, client, lbl, res) in results {
        let idx = item.slave_idx;
        let key = (item.exe_lower, item.ticket);
        if res.ok {
            any_ok = true;
            pipes[idx].state.orders.retain(|o| o.ticket != item.ticket);
            tracked.remove(&key);
        } else if let Some(t) = tracked.get_mut(&key) {
            t.fail_count = t.fail_count.saturating_add(1);
            t.last_attempt = Instant::now();
            if t.fail_count == 3 {
                logs.push(AccountExecLog {
                    label: lbl.clone(),
                    ok: false,
                    message: format!(
                        "Gave up cancelling {} #{} after 3 attempts, cancel it manually",
                        item.symbol, item.ticket
                    ),
                });
            }
        }
        pipes[idx].client = Some(client);
        logs.push(AccountExecLog {
            label: lbl,
            ok: res.ok,
            message: format_trade_msg(
                &format!("Cancel Order #{} (primary #{})", item.ticket, item.primary_ticket),
                &item.symbol,
                None,
                &res,
            ),
        });
    }
    if !logs.is_empty() {
        let _ = event_tx.send(MultiEvent::BatchLog {
            title: "Auto Sync Cancel Order".to_string(),
            results: logs,
        });
    }
    any_ok
}

pub(super) fn sync_linked_orders_sltp(
    pipes: &mut [ManagedPipe],
    comment_links: &HashMap<String, Vec<LinkedEntry>>,
    sync_cfg: &SyncConfigState,
    sym_meta: &mut HashMap<(String, String), (i32, f64)>,
    retry_map: &mut HashMap<(String, i64), OrdRetryState>,
    event_tx: &mpsc::Sender<MultiEvent>,
) -> bool {
    let Some(primary_pipe) = pipes
        .iter()
        .find(|p| p.state.connected && p.info.exe_path.eq_ignore_ascii_case(&sync_cfg.primary_exe))
    else {
        return false;
    };
    let primary_orders = primary_pipe.state.orders.clone();

    let mut live_slave_keys: Vec<(String, i64)> = Vec::new();
    for p in pipes.iter() {
        if slot_is_sync_enabled(sync_cfg, &p.info.exe_path) && p.state.connected {
            let exe_l = p.info.exe_path.to_lowercase();
            for so in &p.state.orders {
                live_slave_keys.push((exe_l.clone(), so.ticket));
            }
        }
    }
    retry_map.retain(|k, _| live_slave_keys.contains(k));

    struct PendingOrdMod {
        slave_idx: usize,
        exe_lower: String,
        ticket: i64,
        symbol: String,
        digits: i32,
        target_price: f64,
        target_sl: f64,
        target_tp: f64,
        live_price: f64,
        live_sl: f64,
        live_tp: f64,
    }

    let mut pending: Vec<PendingOrdMod> = Vec::new();
    let enabled_slave_indices: Vec<usize> = pipes
        .iter()
        .enumerate()
        .filter(|(_, p)| p.state.connected && slot_is_sync_enabled(sync_cfg, &p.info.exe_path))
        .map(|(i, _)| i)
        .collect();

    for slave_idx in enabled_slave_indices {
        let slave_exe = pipes[slave_idx].info.exe_path.clone();
        let slave_orders = pipes[slave_idx].state.orders.clone();
        let pairs = pair_orders_for_slave_filtered(
            &sync_cfg.primary_exe,
            &primary_orders,
            &slave_exe,
            &slave_orders,
            comment_links,
            !sync_cfg.auto_copy_active,
        );

        for (mi, si) in pairs {
            let mord = &primary_orders[mi];
            let sord = &slave_orders[si];
            let live_price = sord.open_price;
            let live_sl = sord.sl;
            let live_tp = sord.tp;
            let live_sym = sord.symbol.clone();

            let (digits, point) = get_or_fetch_sym_meta(&mut pipes[slave_idx], &live_sym, sym_meta);
            let target_price = round_to_digits(mord.open_price, digits);
            let target_sl = round_to_digits(mord.sl, digits);
            let target_tp = round_to_digits(mord.tp, digits);
            if !prices_differ(target_price, live_price, point)
                && !prices_differ(target_sl, live_sl, point)
                && !prices_differ(target_tp, live_tp, point)
            {
                continue;
            }

            let exe_lower = slave_exe.to_lowercase();
            let key = (exe_lower.clone(), sord.ticket);
            let allow = match retry_map.get(&key) {
                None => true,
                Some(prev) => {
                    let target_changed = prices_differ(target_price, prev.last_target_price, point)
                        || prices_differ(target_sl, prev.last_target_sl, point)
                        || prices_differ(target_tp, prev.last_target_tp, point);
                    let slave_changed = prices_differ(live_price, prev.last_live_price, point)
                        || prices_differ(live_sl, prev.last_live_sl, point)
                        || prices_differ(live_tp, prev.last_live_tp, point);
                    if target_changed || slave_changed {
                        true
                    } else {
                        prev.fail_count < 3
                            && prev.last_attempt.elapsed() >= Duration::from_secs(3)
                    }
                }
            };
            if !allow {
                continue;
            }

            pending.push(PendingOrdMod {
                slave_idx,
                exe_lower,
                ticket: sord.ticket,
                symbol: live_sym,
                digits,
                target_price,
                target_sl,
                target_tp,
                live_price,
                live_sl,
                live_tp,
            });
        }
    }

    if pending.is_empty() {
        return false;
    }

    let mut work: Vec<(PendingOrdMod, AnyMt5Client, String)> = Vec::new();
    for item in pending {
        if let Some(c) = pipes[item.slave_idx].client.take() {
            let lbl = pipes[item.slave_idx].state.label.clone();
            work.push((item, c, lbl));
        }
    }
    if work.is_empty() {
        return false;
    }

    let results: Vec<(PendingOrdMod, AnyMt5Client, String, PipeTradeResult)> = thread::scope(|s| {
        let mut handles = Vec::with_capacity(work.len());
        for (item, mut client, lbl) in work {
            handles.push(s.spawn(move || {
                let res = client.modify_pending_with_digits(
                    item.ticket,
                    &item.symbol,
                    item.target_price,
                    item.target_sl,
                    item.target_tp,
                    item.digits,
                );
                (item, client, lbl, res)
            }));
        }
        handles.into_iter().filter_map(|h| h.join().ok()).collect()
    });

    let mut logs = Vec::new();
    let mut any_ok = false;
    for (item, client, lbl, res) in results {
        let idx = item.slave_idx;
        let key = (item.exe_lower, item.ticket);
        if res.ok {
            any_ok = true;
            if let Some(so) = pipes[idx]
                .state
                .orders
                .iter_mut()
                .find(|o| o.ticket == item.ticket)
            {
                so.open_price = item.target_price;
                so.sl = item.target_sl;
                so.tp = item.target_tp;
            }
            retry_map.insert(
                key,
                OrdRetryState {
                    last_target_price: item.target_price,
                    last_target_sl: item.target_sl,
                    last_target_tp: item.target_tp,
                    last_live_price: item.target_price,
                    last_live_sl: item.target_sl,
                    last_live_tp: item.target_tp,
                    fail_count: 0,
                    last_attempt: Instant::now(),
                },
            );
        } else {
            let next_fail = retry_map.get(&key).map(|r| r.fail_count.saturating_add(1)).unwrap_or(1);
            retry_map.insert(
                key,
                OrdRetryState {
                    last_target_price: item.target_price,
                    last_target_sl: item.target_sl,
                    last_target_tp: item.target_tp,
                    last_live_price: item.live_price,
                    last_live_sl: item.live_sl,
                    last_live_tp: item.live_tp,
                    fail_count: next_fail,
                    last_attempt: Instant::now(),
                },
            );
        }
        pipes[idx].client = Some(client);
        logs.push(AccountExecLog {
            label: lbl,
            ok: res.ok,
            message: format_trade_msg("Auto Sync Order", &item.symbol, None, &res),
        });
    }

    if !logs.is_empty() {
        let _ = event_tx.send(MultiEvent::BatchLog {
            title: "Auto Order SL/TP Sync".to_string(),
            results: logs,
        });
    }
    any_ok
}

/// Strict 1-to-1 pairing between Primary positions and a Slave account's positions:
/// 1) Exact `AMUI:<batch_id>` comment tag;
/// 2) `comment_links` ticket match (broadcast batches and manual Trade Match links).
/// Anything else is a non-matching ticket: never fuzzy-paired, so SL/TP is never synced to it.
pub(super) fn pair_positions_for_slave(
    primary_exe: &str,
    primary_positions: &[PipePosition],
    slave_exe: &str,
    slave_positions: &[PipePosition],
    comment_links: &HashMap<String, Vec<LinkedEntry>>,
) -> Vec<(usize, usize)> {
    pair_positions_for_slave_filtered(
        primary_exe,
        primary_positions,
        slave_exe,
        slave_positions,
        comment_links,
        true,
    )
}

pub(super) fn pair_positions_for_slave_filtered(
    primary_exe: &str,
    primary_positions: &[PipePosition],
    slave_exe: &str,
    slave_positions: &[PipePosition],
    comment_links: &HashMap<String, Vec<LinkedEntry>>,
    include_ct_tags: bool,
) -> Vec<(usize, usize)> {
    let mut used_m = vec![false; primary_positions.len()];
    let mut used_s = vec![false; slave_positions.len()];
    let mut pairs = Vec::new();

    // Pass 1: AMUI:<id> comment tag match (1-to-1)
    for (mi, m) in primary_positions.iter().enumerate() {
        if !m.comment.starts_with("AMUI:") {
            continue;
        }
        if let Some((si, _)) = slave_positions
            .iter()
            .enumerate()
            .find(|(si, s)| !used_s[*si] && s.comment == m.comment)
        {
            used_m[mi] = true;
            used_s[si] = true;
            pairs.push((mi, si));
        }
    }

    // Pass 1b: Copy Trader CT:<master_ticket> / CTO:<master_ticket> comment tag match
    if include_ct_tags {
        for (mi, m) in primary_positions.iter().enumerate() {
            if used_m[mi] {
                continue;
            }
            if let Some((si, _)) = slave_positions
                .iter()
                .enumerate()
                .find(|(si, s)| !used_s[*si] && is_ct_position_match(m, &s.comment))
            {
                used_m[mi] = true;
                used_s[si] = true;
                pairs.push((mi, si));
            }
        }
    }

    // Pass 2: Explicit in-session batch links (even if broker modified comments)
    for (mi, m) in primary_positions.iter().enumerate() {
        if used_m[mi] {
            continue;
        }
        for entries in comment_links.values() {
            let primary_in_batch = entries.iter().any(|e| {
                e.exe_path.eq_ignore_ascii_case(primary_exe)
                    && (e.ticket == m.ticket || (m.pos_id > 0 && e.ticket == m.pos_id))
            });
            if !primary_in_batch {
                continue;
            }
            if let Some((si, _)) = slave_positions.iter().enumerate().find(|(si, s)| {
                !used_s[*si]
                    && entries.iter().any(|e| {
                        e.exe_path.eq_ignore_ascii_case(slave_exe)
                            && (e.ticket == s.ticket || (s.pos_id > 0 && e.ticket == s.pos_id))
                    })
            }) {
                used_m[mi] = true;
                used_s[si] = true;
                pairs.push((mi, si));
                break;
            }
        }
    }

    pairs
}

pub(super) fn pair_orders_for_slave(
    primary_exe: &str,
    primary_orders: &[PipeOrder],
    slave_exe: &str,
    slave_orders: &[PipeOrder],
    comment_links: &HashMap<String, Vec<LinkedEntry>>,
) -> Vec<(usize, usize)> {
    pair_orders_for_slave_filtered(
        primary_exe,
        primary_orders,
        slave_exe,
        slave_orders,
        comment_links,
        true,
    )
}

pub(super) fn pair_orders_for_slave_filtered(
    primary_exe: &str,
    primary_orders: &[PipeOrder],
    slave_exe: &str,
    slave_orders: &[PipeOrder],
    comment_links: &HashMap<String, Vec<LinkedEntry>>,
    include_ct_tags: bool,
) -> Vec<(usize, usize)> {
    let mut used_m = vec![false; primary_orders.len()];
    let mut used_s = vec![false; slave_orders.len()];
    let mut pairs = Vec::new();

    for (mi, m) in primary_orders.iter().enumerate() {
        if !m.comment.starts_with("AMUI:") {
            continue;
        }
        if let Some((si, _)) = slave_orders
            .iter()
            .enumerate()
            .find(|(si, s)| !used_s[*si] && s.comment == m.comment)
        {
            used_m[mi] = true;
            used_s[si] = true;
            pairs.push((mi, si));
        }
    }

    // Pass 1b: Copy Trader CTO:<master_ticket> / CT:<master_ticket> comment tag match
    if include_ct_tags {
        for (mi, m) in primary_orders.iter().enumerate() {
            if used_m[mi] {
                continue;
            }
            if let Some((si, _)) = slave_orders
                .iter()
                .enumerate()
                .find(|(si, s)| !used_s[*si] && is_ct_order_match(m, &s.comment))
            {
                used_m[mi] = true;
                used_s[si] = true;
                pairs.push((mi, si));
            }
        }
    }

    for (mi, m) in primary_orders.iter().enumerate() {
        if used_m[mi] {
            continue;
        }
        for entries in comment_links.values() {
            let primary_in_batch = entries
                .iter()
                .any(|e| e.exe_path.eq_ignore_ascii_case(primary_exe) && e.ticket == m.ticket);
            if !primary_in_batch {
                continue;
            }
            if let Some((si, _)) = slave_orders.iter().enumerate().find(|(si, s)| {
                !used_s[*si]
                    && entries.iter().any(|e| {
                        e.exe_path.eq_ignore_ascii_case(slave_exe) && e.ticket == s.ticket
                    })
            }) {
                used_m[mi] = true;
                used_s[si] = true;
                pairs.push((mi, si));
                break;
            }
        }
    }

    pairs
}

/// Confirms newly placed orders (Market, Limit, or Stop) from a `PlaceOrderAll` batch,
/// pairs the Primary ticket with every Secondary ticket, and computes each pair's SHA-256 `match_hash`.
pub(super) fn confirm_order_batch(
    primary_exe: &str,
    created_links: &[LinkedEntry],
    emitted_hashes: &mut HashSet<String>,
) -> Vec<ManualTicketLink> {
    if primary_exe.is_empty() {
        return Vec::new();
    }
    let Some(primary_entry) = created_links
        .iter()
        .find(|e| e.exe_path.eq_ignore_ascii_case(primary_exe))
    else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in created_links {
        if entry.exe_path.eq_ignore_ascii_case(primary_exe) {
            continue;
        }
        let link = ManualTicketLink::new(
            primary_exe.to_string(),
            primary_entry.ticket,
            entry.exe_path.clone(),
            entry.ticket,
            entry.symbol.clone(),
        );
        if emitted_hashes.insert(link.match_hash.clone()) {
            out.push(link);
        }
    }
    out
}

/// Scans live positions and pending orders on Primary vs Secondary accounts and automatically
/// confirms & hashes any `AMUI:`-tagged or `comment_links`-paired trades not yet emitted.
pub(super) fn discover_auto_matches(
    pipes: &[ManagedPipe],
    comment_links: &HashMap<String, Vec<LinkedEntry>>,
    primary_exe: &str,
    emitted_hashes: &mut HashSet<String>,
) -> Vec<ManualTicketLink> {
    if primary_exe.is_empty() {
        return Vec::new();
    }
    let Some(primary_pipe) = pipes
        .iter()
        .find(|p| p.state.connected && p.info.exe_path.eq_ignore_ascii_case(primary_exe))
    else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for p in pipes {
        if !p.state.connected || p.info.exe_path.eq_ignore_ascii_case(primary_exe) {
            continue;
        }
        for (mi, si) in pair_positions_for_slave(
            primary_exe,
            &primary_pipe.state.positions,
            &p.info.exe_path,
            &p.state.positions,
            comment_links,
        ) {
            let mp = &primary_pipe.state.positions[mi];
            let sp = &p.state.positions[si];
            let link = ManualTicketLink::new(
                primary_exe.to_string(),
                mp.ticket,
                p.info.exe_path.clone(),
                sp.ticket,
                sp.symbol.clone(),
            );
            if emitted_hashes.insert(link.match_hash.clone()) {
                out.push(link);
            }
        }
        for (mi, si) in pair_orders_for_slave(
            primary_exe,
            &primary_pipe.state.orders,
            &p.info.exe_path,
            &p.state.orders,
            comment_links,
        ) {
            let mo = &primary_pipe.state.orders[mi];
            let so = &p.state.orders[si];
            let link = ManualTicketLink::new(
                primary_exe.to_string(),
                mo.ticket,
                p.info.exe_path.clone(),
                so.ticket,
                so.symbol.clone(),
            );
            if emitted_hashes.insert(link.match_hash.clone()) {
                out.push(link);
            }
        }
    }
    out
}

pub(super) fn find_linked_positions(
    pipes: &[ManagedPipe],
    comment_links: &HashMap<String, Vec<LinkedEntry>>,
    primary_exe: &str,
    primary_ticket: i64,
    fallback_symbol: &str,
    sync_linked: bool,
) -> Vec<LinkedEntry> {
    if !sync_linked {
        return Vec::new();
    }
    let Some(primary_pipe) = pipes
        .iter()
        .find(|p| p.info.exe_path.eq_ignore_ascii_case(primary_exe))
    else {
        return Vec::new();
    };
    let Some(master_idx) = primary_pipe
        .state
        .positions
        .iter()
        .position(|pos| pos.ticket == primary_ticket || pos.pos_id == primary_ticket)
    else {
        let _ = fallback_symbol;
        let mut out = Vec::new();
        for entries in comment_links.values() {
            if entries
                .iter()
                .any(|e| e.exe_path.eq_ignore_ascii_case(primary_exe) && e.ticket == primary_ticket)
            {
                for e in entries {
                    if !e.exe_path.eq_ignore_ascii_case(primary_exe) {
                        out.push(e.clone());
                    }
                }
                break;
            }
        }
        return out;
    };

    let mut out = Vec::new();
    for p in pipes {
        if p.info.exe_path.eq_ignore_ascii_case(primary_exe) {
            continue;
        }
        let pairs = pair_positions_for_slave(
            primary_exe,
            &primary_pipe.state.positions,
            &p.info.exe_path,
            &p.state.positions,
            comment_links,
        );
        if let Some((_, si)) = pairs.into_iter().find(|(mi, _)| *mi == master_idx) {
            let sp = &p.state.positions[si];
            out.push(LinkedEntry {
                exe_path: p.info.exe_path.clone(),
                ticket: sp.ticket,
                symbol: sp.symbol.clone(),
            });
        }
    }
    out
}

pub(super) fn find_linked_orders(
    pipes: &[ManagedPipe],
    comment_links: &HashMap<String, Vec<LinkedEntry>>,
    primary_exe: &str,
    primary_ticket: i64,
    fallback_symbol: &str,
    sync_linked: bool,
) -> Vec<LinkedEntry> {
    if !sync_linked {
        return Vec::new();
    }
    let Some(primary_pipe) = pipes
        .iter()
        .find(|p| p.info.exe_path.eq_ignore_ascii_case(primary_exe))
    else {
        return Vec::new();
    };
    let Some(master_idx) = primary_pipe
        .state
        .orders
        .iter()
        .position(|o| o.ticket == primary_ticket)
    else {
        let _ = fallback_symbol;
        let mut out = Vec::new();
        for entries in comment_links.values() {
            if entries
                .iter()
                .any(|e| e.exe_path.eq_ignore_ascii_case(primary_exe) && e.ticket == primary_ticket)
            {
                for e in entries {
                    if !e.exe_path.eq_ignore_ascii_case(primary_exe) {
                        out.push(e.clone());
                    }
                }
                break;
            }
        }
        return out;
    };

    let mut out = Vec::new();
    for p in pipes {
        if p.info.exe_path.eq_ignore_ascii_case(primary_exe) {
            continue;
        }
        let pairs = pair_orders_for_slave(
            primary_exe,
            &primary_pipe.state.orders,
            &p.info.exe_path,
            &p.state.orders,
            comment_links,
        );
        if let Some((_, si)) = pairs.into_iter().find(|(mi, _)| *mi == master_idx) {
            let so = &p.state.orders[si];
            out.push(LinkedEntry {
                exe_path: p.info.exe_path.clone(),
                ticket: so.ticket,
                symbol: so.symbol.clone(),
            });
        }
    }
    out
}

pub(super) fn checkout_clients(
    pipes: &mut [ManagedPipe],
    targets: &[LinkedEntry],
) -> Vec<(usize, AnyMt5Client, String, i64, String)> {
    let mut active = Vec::new();
    for t in targets {
        if let Some(idx) = pipes
            .iter()
            .position(|p| p.info.exe_path.eq_ignore_ascii_case(&t.exe_path))
        {
            if let Some(c) = pipes[idx].client.take() {
                active.push((idx, c, pipes[idx].state.label.clone(), t.ticket, t.symbol.clone()));
            }
        }
    }
    active
}
