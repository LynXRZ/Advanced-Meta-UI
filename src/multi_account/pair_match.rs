use std::collections::HashMap;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use crate::mt5_pipe::{strip_common_suffix, DirectMt5Client};
use crate::protocol::BarItem;

use super::types::{ManagedPipe, MultiEvent, PairMatchCandidate, SavedPairMatch};

fn pair_matches_file_path() -> std::path::PathBuf {
    if let Some(appdata) = std::env::var_os("APPDATA") {
        let dir = std::path::PathBuf::from(appdata).join("AdvancedMetaUI");
        let _ = std::fs::create_dir_all(&dir);
        return dir.join("pair_matches.json");
    }
    std::env::temp_dir().join("advanced_meta_ui_pair_matches.json")
}

pub fn load_pair_matches() -> Vec<SavedPairMatch> {
    let path = pair_matches_file_path();
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_pair_matches(matches: &[SavedPairMatch]) {
    if let Ok(json) = serde_json::to_string_pretty(matches) {
        crate::config::WorkspaceConfig::save_json_to_path(&json, &pair_matches_file_path());
    }
}

/// Computes a deterministic SHA-256 verification hash binding two MT5 account numbers.
pub fn compute_account_pair_hash(login_a: i64, login_b: i64) -> String {
    if login_a <= 0 || login_b <= 0 {
        return String::new();
    }
    let (lo, hi) = if login_a <= login_b {
        (login_a, login_b)
    } else {
        (login_b, login_a)
    };
    let digest = crate::mt5_pipe::sha256(format!("AMUI_PAIR_V1:{lo}:{hi}").as_bytes());
    let mut hex = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write;
        let _ = write!(&mut hex, "{b:02x}");
    }
    hex
}

/// Returns true when `m` carries a valid verification hash for `(login_a, login_b)`.
pub fn is_pair_match_verified(m: &SavedPairMatch, login_a: i64, login_b: i64) -> bool {
    if login_a <= 0 || login_b <= 0 || m.verification_hash.is_empty() {
        return false;
    }
    m.verification_hash == compute_account_pair_hash(login_a, login_b)
}

/// Returns true if at least one saved match for `(exe_a, exe_b)` is hash-verified for `(login_a, login_b)`.
pub fn has_verified_matches_for_accounts(
    saved: &[SavedPairMatch],
    exe_a: &str,
    login_a: i64,
    exe_b: &str,
    login_b: i64,
) -> bool {
    if login_a <= 0 || login_b <= 0 {
        return false;
    }
    saved.iter().any(|m| {
        let same_exes = (m.exe_a.eq_ignore_ascii_case(exe_a)
            && m.exe_b.eq_ignore_ascii_case(exe_b))
            || (m.exe_b.eq_ignore_ascii_case(exe_a) && m.exe_a.eq_ignore_ascii_case(exe_b));
        same_exes && is_pair_match_verified(m, login_a, login_b)
    })
}

/// Replaces saved matches for `(exe_a, exe_b)` with confirmed candidates stamped with the account-pair hash.
pub fn replace_matches_for_pair(
    saved: &mut Vec<SavedPairMatch>,
    exe_a: &str,
    login_a: i64,
    exe_b: &str,
    login_b: i64,
    candidates: &[PairMatchCandidate],
) {
    saved.retain(|m| {
        !((m.exe_a.eq_ignore_ascii_case(exe_a) && m.exe_b.eq_ignore_ascii_case(exe_b))
            || (m.exe_b.eq_ignore_ascii_case(exe_a) && m.exe_a.eq_ignore_ascii_case(exe_b)))
    });
    let verification_hash = compute_account_pair_hash(login_a, login_b);
    for c in candidates {
        if c.confirmed {
            saved.push(SavedPairMatch {
                exe_a: exe_a.to_string(),
                exe_b: exe_b.to_string(),
                sym_a: c.sym_a.clone(),
                sym_b: c.sym_b.clone(),
                similarity: c.bar_similarity.unwrap_or(1.0),
                account_a: login_a,
                account_b: login_b,
                verification_hash: verification_hash.clone(),
            });
        }
    }
}

#[allow(dead_code)]
pub fn resolve_pair_match(
    saved: &[SavedPairMatch],
    src_exe: &str,
    dst_exe: &str,
    sym: &str,
    dst_available: &[String],
) -> Option<String> {
    resolve_pair_match_for_accounts(saved, src_exe, 0, dst_exe, 0, sym, dst_available)
}

pub fn resolve_pair_match_for_accounts(
    saved: &[SavedPairMatch],
    src_exe: &str,
    src_login: i64,
    dst_exe: &str,
    dst_login: i64,
    sym: &str,
    dst_available: &[String],
) -> Option<String> {
    let candidate = saved.iter().find_map(|m| {
        let hash_ok = if !m.verification_hash.is_empty() && src_login > 0 && dst_login > 0 {
            is_pair_match_verified(m, src_login, dst_login)
        } else {
            true
        };
        if !hash_ok {
            return None;
        }
        if m.exe_a.eq_ignore_ascii_case(src_exe)
            && m.exe_b.eq_ignore_ascii_case(dst_exe)
            && m.sym_a.eq_ignore_ascii_case(sym)
        {
            Some(m.sym_b.clone())
        } else if m.exe_b.eq_ignore_ascii_case(src_exe)
            && m.exe_a.eq_ignore_ascii_case(dst_exe)
            && m.sym_b.eq_ignore_ascii_case(sym)
        {
            Some(m.sym_a.clone())
        } else {
            None
        }
    })?;
    if dst_available.is_empty()
        || dst_available
            .iter()
            .any(|s| s.eq_ignore_ascii_case(&candidate))
    {
        Some(candidate)
    } else {
        None
    }
}

/// Resolves `sym` onto `dst_exe` (`dst_login`) using `saved` pair matches.
/// Prefers an explicit `(src_exe, src_login) -> (dst_exe, dst_login)` match when `src_exe`
/// is known, and otherwise falls back to any verified match targeting `(dst_exe, dst_login)`
/// whose other-broker symbol equals `sym` and whose target symbol exists in `dst_available`.
pub fn resolve_pair_match_for_target(
    saved: &[SavedPairMatch],
    src_exe: Option<&str>,
    src_login: i64,
    dst_exe: &str,
    dst_login: i64,
    sym: &str,
    dst_available: &[String],
) -> Option<String> {
    if let Some(se) = src_exe.filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case(dst_exe)) {
        if let Some(found) =
            resolve_pair_match_for_accounts(saved, se, src_login, dst_exe, dst_login, sym, dst_available)
        {
            return Some(found);
        }
    }
    if dst_exe.is_empty() {
        return None;
    }
    let candidate = saved.iter().find_map(|m| {
        if !m.verification_hash.is_empty()
            && m.account_a > 0
            && m.account_b > 0
            && !is_pair_match_verified(m, m.account_a, m.account_b)
        {
            return None;
        }
        if m.exe_b.eq_ignore_ascii_case(dst_exe)
            && (dst_login <= 0 || m.account_b <= 0 || m.account_b == dst_login)
            && m.sym_a.eq_ignore_ascii_case(sym)
        {
            Some(m.sym_b.clone())
        } else if m.exe_a.eq_ignore_ascii_case(dst_exe)
            && (dst_login <= 0 || m.account_a <= 0 || m.account_a == dst_login)
            && m.sym_b.eq_ignore_ascii_case(sym)
        {
            Some(m.sym_a.clone())
        } else {
            None
        }
    })?;
    if dst_available.is_empty() {
        Some(candidate)
    } else {
        dst_available
            .iter()
            .find(|s| s.eq_ignore_ascii_case(&candidate))
            .cloned()
    }
}

pub fn compute_bar_similarity(bars_a: &[BarItem], bars_b: &[BarItem]) -> Option<f32> {
    let map_b: HashMap<i64, f64> = bars_b
        .iter()
        .filter(|b| b.close.is_finite() && b.close > 0.0)
        .map(|b| (b.time, b.close))
        .collect();
    let aligned: Vec<(f64, f64)> = bars_a
        .iter()
        .filter(|b| b.close.is_finite() && b.close > 0.0)
        .filter_map(|a| map_b.get(&a.time).map(|&cb| (a.close, cb)))
        .collect();
    // Never fall back to unaligned positional zipping: if brokers have different
    // session/weekend close times, zipping by index compares different hours and
    // produces a bogus ~0% correlation.
    if aligned.len() < 6 {
        return None;
    }
    let mut ra = Vec::with_capacity(aligned.len() - 1);
    let mut rb = Vec::with_capacity(aligned.len() - 1);
    for w in aligned.windows(2) {
        ra.push((w[1].0 - w[0].0) / w[0].0);
        rb.push((w[1].1 - w[0].1) / w[0].1);
    }
    let n = ra.len() as f64;
    let mean_a = ra.iter().sum::<f64>() / n;
    let mean_b = rb.iter().sum::<f64>() / n;
    let mut num = 0.0;
    let mut den_a = 0.0;
    let mut den_b = 0.0;
    for (&x, &y) in ra.iter().zip(&rb) {
        let dx = x - mean_a;
        let dy = y - mean_b;
        num += dx * dy;
        den_a += dx * dx;
        den_b += dy * dy;
    }
    let denom = (den_a * den_b).sqrt();
    if denom <= 1e-18 || !denom.is_finite() {
        if den_a <= 1e-18 && den_b <= 1e-18 {
            return Some(1.0);
        }
        return None;
    }
    let corr = (num / denom).clamp(0.0, 1.0);
    Some(corr as f32)
}

pub(super) fn spawn_pair_match_scan(
    pipes: &[ManagedPipe],
    saved_pair_matches: &[SavedPairMatch],
    exe_a: String,
    exe_b: String,
    event_tx: &mpsc::Sender<MultiEvent>,
    ctx: &eframe::egui::Context,
) {
    let idx_a = pipes
        .iter()
        .position(|p| p.info.exe_path.eq_ignore_ascii_case(&exe_a));
    let idx_b = pipes
        .iter()
        .position(|p| p.info.exe_path.eq_ignore_ascii_case(&exe_b));
    let (Some(ia), Some(ib)) = (idx_a, idx_b) else {
        let _ = event_tx.send(MultiEvent::PairMatchScanResult {
            exe_a,
            exe_b,
            candidates: Vec::new(),
            error: Some("Selected accounts not found.".into()),
        });
        return;
    };
    if ia == ib {
        let _ = event_tx.send(MultiEvent::PairMatchScanResult {
            exe_a,
            exe_b,
            candidates: Vec::new(),
            error: Some("Please select two different accounts.".into()),
        });
        return;
    }
    if pipes[ia].client.is_none() || pipes[ib].client.is_none() {
        let _ = event_tx.send(MultiEvent::PairMatchScanResult {
            exe_a,
            exe_b,
            candidates: Vec::new(),
            error: Some("Both accounts must be connected to scan.".into()),
        });
        return;
    }
    let syms_a_cached = pipes[ia].state.symbols.clone();
    let syms_b_cached = pipes[ib].state.symbols.clone();
    let saved_snapshot = saved_pair_matches.to_vec();
    let ev_tx = event_tx.clone();
    let ctx_bg = ctx.clone();

    // Run the entire scan on a dedicated background thread with its own
    // short-lived pipe connections so `run_multi_loop` never stalls.
    std::thread::spawn(move || {
        let Ok(mut client_a) =
            DirectMt5Client::connect_existing(&exe_a, "PairScanA", 3000)
        else {
            let _ = ev_tx.send(MultiEvent::PairMatchScanResult {
                exe_a,
                exe_b,
                candidates: Vec::new(),
                error: Some("Could not open scan pipe to Account A.".into()),
            });
            ctx_bg.request_repaint();
            return;
        };
        client_a.set_read_timeout(Some(Duration::from_millis(1500)));
        let Ok(mut client_b) =
            DirectMt5Client::connect_existing(&exe_b, "PairScanB", 3000)
        else {
            let _ = ev_tx.send(MultiEvent::PairMatchScanResult {
                exe_a,
                exe_b,
                candidates: Vec::new(),
                error: Some("Could not open scan pipe to Account B.".into()),
            });
            ctx_bg.request_repaint();
            return;
        };
        client_b.set_read_timeout(Some(Duration::from_millis(1500)));

        let scan_res = thread::scope(|s| {
            let ha = s.spawn(move || {
                let syms = if syms_a_cached.is_empty() {
                    client_a.list_symbols().unwrap_or_default()
                } else {
                    syms_a_cached
                };
                let mut quotes = Vec::new();
                for sym in syms.iter().take(1000) {
                    if let Ok(si) = client_a.symbol_info(sym) {
                        if si.bid > 0.0 && si.ask > 0.0 && si.volume_min > 0.0 && si.tick_time > 0 {
                            quotes.push((sym.clone(), si.bid, si.ask));
                        }
                    }
                }
                (client_a, syms, quotes)
            });
            let hb = s.spawn(move || {
                let syms = if syms_b_cached.is_empty() {
                    client_b.list_symbols().unwrap_or_default()
                } else {
                    syms_b_cached
                };
                let mut quotes = Vec::new();
                for sym in syms.iter().take(1000) {
                    if let Ok(si) = client_b.symbol_info(sym) {
                        if si.bid > 0.0 && si.ask > 0.0 && si.volume_min > 0.0 && si.tick_time > 0 {
                            quotes.push((sym.clone(), si.bid, si.ask));
                        }
                    }
                }
                (client_b, syms, quotes)
            });
            let (ca_done, sa_all, qa) = ha.join().unwrap();
            let (cb_done, sb_all, qb) = hb.join().unwrap();

            let mut raw_cands: Vec<PairMatchCandidate> = Vec::new();
            for (sym_a, bid_a, ask_a) in &qa {
                let mid_a = (bid_a + ask_a) * 0.5;
                let mut best_for_a: Vec<PairMatchCandidate> = Vec::new();
                for (sym_b, bid_b, ask_b) in &qb {
                    let mid_b = (bid_b + ask_b) * 0.5;
                    let denom = mid_a.max(mid_b);
                    if denom <= 0.0 {
                        continue;
                    }
                    let diff_pct = (mid_a - mid_b).abs() / denom;
                    if diff_pct <= 0.015 {
                        let already_saved = saved_snapshot.iter().any(|m| {
                            (m.exe_a.eq_ignore_ascii_case(&exe_a)
                                && m.exe_b.eq_ignore_ascii_case(&exe_b)
                                && m.sym_a.eq_ignore_ascii_case(sym_a)
                                && m.sym_b.eq_ignore_ascii_case(sym_b))
                                || (m.exe_b.eq_ignore_ascii_case(&exe_a)
                                    && m.exe_a.eq_ignore_ascii_case(&exe_b)
                                    && m.sym_b.eq_ignore_ascii_case(sym_a)
                                    && m.sym_a.eq_ignore_ascii_case(sym_b))
                        });
                        best_for_a.push(PairMatchCandidate {
                            sym_a: sym_a.clone(),
                            bid_a: *bid_a,
                            ask_a: *ask_a,
                            sym_b: sym_b.clone(),
                            bid_b: *bid_b,
                            ask_b: *ask_b,
                            price_diff_pct: diff_pct,
                            bar_similarity: None,
                            confirmed: already_saved,
                        });
                    }
                }
                best_for_a.sort_by(|x, y| {
                    let x_same = strip_common_suffix(&x.sym_a)
                        .eq_ignore_ascii_case(&strip_common_suffix(&x.sym_b));
                    let y_same = strip_common_suffix(&y.sym_a)
                        .eq_ignore_ascii_case(&strip_common_suffix(&y.sym_b));
                    y_same
                        .cmp(&x_same)
                        .then_with(|| x.price_diff_pct.total_cmp(&y.price_diff_pct))
                });
                let take_n = if best_for_a.first().is_some_and(|c| {
                    strip_common_suffix(&c.sym_a)
                        .eq_ignore_ascii_case(&strip_common_suffix(&c.sym_b))
                }) {
                    1
                } else {
                    2
                };
                raw_cands.extend(best_for_a.into_iter().take(take_n));
            }

            // Include same-base pairs where one or both brokers returned 0/0 from symbol_info
            let qa_map: HashMap<String, (String, f64, f64)> = qa
                .iter()
                .map(|(s, b, a)| (s.to_ascii_uppercase(), (s.clone(), *b, *a)))
                .collect();
            let qb_map: HashMap<String, (String, f64, f64)> = qb
                .iter()
                .map(|(s, b, a)| (s.to_ascii_uppercase(), (s.clone(), *b, *a)))
                .collect();
            let sb_by_base: HashMap<String, String> = sb_all
                .iter()
                .take(1000)
                .map(|sb| (strip_common_suffix(sb).to_ascii_uppercase(), sb.clone()))
                .collect();
            for sym_a in sa_all.iter().take(1000) {
                let base_a = strip_common_suffix(sym_a).to_ascii_uppercase();
                if let Some(sym_b) = sb_by_base.get(&base_a) {
                    let already_cand = raw_cands.iter().any(|c| {
                        c.sym_a.eq_ignore_ascii_case(sym_a)
                            && c.sym_b.eq_ignore_ascii_case(sym_b)
                    });
                    if already_cand {
                        continue;
                    }
                    let (bid_a, ask_a) = qa_map
                        .get(&sym_a.to_ascii_uppercase())
                        .map(|(_, b, a)| (*b, *a))
                        .unwrap_or((0.0, 0.0));
                    let (bid_b, ask_b) = qb_map
                        .get(&sym_b.to_ascii_uppercase())
                        .map(|(_, b, a)| (*b, *a))
                        .unwrap_or((0.0, 0.0));
                    if bid_a <= 0.0 || ask_a <= 0.0 || bid_b <= 0.0 || ask_b <= 0.0 {
                        continue;
                    }
                    let already_saved = saved_snapshot.iter().any(|m| {
                        (m.exe_a.eq_ignore_ascii_case(&exe_a)
                            && m.exe_b.eq_ignore_ascii_case(&exe_b)
                            && m.sym_a.eq_ignore_ascii_case(sym_a)
                            && m.sym_b.eq_ignore_ascii_case(sym_b))
                            || (m.exe_b.eq_ignore_ascii_case(&exe_a)
                                && m.exe_a.eq_ignore_ascii_case(&exe_b)
                                && m.sym_b.eq_ignore_ascii_case(sym_a)
                                && m.sym_a.eq_ignore_ascii_case(sym_b))
                    });
                    raw_cands.push(PairMatchCandidate {
                        sym_a: sym_a.clone(),
                        bid_a,
                        ask_a,
                        sym_b: sym_b.clone(),
                        bid_b,
                        ask_b,
                        price_diff_pct: 0.0,
                        bar_similarity: None,
                        confirmed: already_saved,
                    });
                }
            }

            // Check closest-price pairs first (and prefer same-base on ties) so same-broker
            // pairs and exact cross-broker aliases both receive H4 similarity scores.
            raw_cands.sort_by(|x, y| {
                let x_same = strip_common_suffix(&x.sym_a)
                    .eq_ignore_ascii_case(&strip_common_suffix(&x.sym_b));
                let y_same = strip_common_suffix(&y.sym_a)
                    .eq_ignore_ascii_case(&strip_common_suffix(&y.sym_b));
                x.price_diff_pct
                    .total_cmp(&y.price_diff_pct)
                    .then_with(|| y_same.cmp(&x_same))
            });

            const PERIOD_H4: u32 = 16388;

            fn fetch_one_h4(
                client: &mut DirectMt5Client,
                exe_path: &str,
                role: &str,
                sym: &str,
            ) -> (Vec<BarItem>, bool) {
                match client.symbol_info_no_select(sym) {
                    Ok(si) if si.bid <= 0.0 && si.ask <= 0.0 && si.tick_time == 0 => {
                        return (Vec::new(), true);
                    }
                    Err(e) if e.contains("timed out") || e.contains("Pipe is closed") => {
                        std::thread::sleep(Duration::from_millis(250));
                        if let Ok(mut nc) = DirectMt5Client::connect_existing(exe_path, role, 2000) {
                            nc.set_read_timeout(Some(Duration::from_millis(1500)));
                            *client = nc;
                            return (Vec::new(), true);
                        } else {
                            return (Vec::new(), false);
                        }
                    }
                    _ => {}
                }
                match client.copy_rates_from_pos(sym, PERIOD_H4, 0, 120) {
                    Ok(b) => (b, true),
                    Err(e) if e.contains("timed out") || e.contains("Pipe is closed") => {
                        std::thread::sleep(Duration::from_millis(250));
                        if let Ok(mut nc) = DirectMt5Client::connect_existing(exe_path, role, 2000) {
                            nc.set_read_timeout(Some(Duration::from_millis(1500)));
                            *client = nc;
                            (Vec::new(), true)
                        } else {
                            (Vec::new(), false)
                        }
                    }
                    Err(_) => (Vec::new(), true),
                }
            }

            let check_total = raw_cands.len().min(450);
            let mut bars_a_map: HashMap<String, Vec<BarItem>> = HashMap::new();
            let mut bars_b_map: HashMap<String, Vec<BarItem>> = HashMap::new();
            let mut ca_cur = ca_done;
            let mut cb_cur = cb_done;
            let mut pipe_ok_a = true;
            let mut pipe_ok_b = true;
            let exe_a_ref = &exe_a;
            let exe_b_ref = &exe_b;

            let emit_partial = |cands: &[PairMatchCandidate], prog: Option<String>| {
                let partial_cands: Vec<PairMatchCandidate> = cands
                    .iter()
                    .filter(|c| c.bid_a > 0.0 && c.bid_b > 0.0)
                    .cloned()
                    .collect();
                let _ = ev_tx.send(MultiEvent::PairMatchScanPartial {
                    exe_a: exe_a.clone(),
                    exe_b: exe_b.clone(),
                    candidates: partial_cands,
                    progress: prog,
                });
                ctx_bg.request_repaint();
            };

            emit_partial(
                &raw_cands,
                Some(format!("Found {} pairs, checking H4 0/{check_total}...", raw_cands.len())),
            );

            for idx in 0..check_total {
                let sym_a = raw_cands[idx].sym_a.clone();
                let sym_b = raw_cands[idx].sym_b.clone();
                let key_a = sym_a.to_ascii_uppercase();
                let key_b = sym_b.to_ascii_uppercase();

                emit_partial(
                    &raw_cands,
                    Some(format!("Checking {sym_a} <-> {sym_b} ({}/{check_total})...", idx + 1)),
                );

                let need_a = pipe_ok_a && !bars_a_map.contains_key(&key_a);
                let need_b = pipe_ok_b && !bars_b_map.contains_key(&key_b);
                if need_a || need_b {
                    let ca_ref = &mut ca_cur;
                    let cb_ref = &mut cb_cur;
                    let (ba_opt, ok_a, bb_opt, ok_b) = thread::scope(|s2| {
                        let ha = if need_a {
                            let sa = &sym_a;
                            Some(s2.spawn(move || fetch_one_h4(ca_ref, exe_a_ref, "PairScanA", sa)))
                        } else {
                            None
                        };
                        let hb = if need_b {
                            let sb = &sym_b;
                            Some(s2.spawn(move || fetch_one_h4(cb_ref, exe_b_ref, "PairScanB", sb)))
                        } else {
                            None
                        };
                        let (ba_n, ok_a_n) = match ha {
                            Some(h) => {
                                let (b, ok) = h.join().unwrap();
                                (Some(b), ok)
                            }
                            None => (None, true),
                        };
                        let (bb_n, ok_b_n) = match hb {
                            Some(h) => {
                                let (b, ok) = h.join().unwrap();
                                (Some(b), ok)
                            }
                            None => (None, true),
                        };
                        (ba_n, ok_a_n, bb_n, ok_b_n)
                    });
                    if let Some(b) = ba_opt {
                        bars_a_map.insert(key_a.clone(), b);
                    }
                    if let Some(b) = bb_opt {
                        bars_b_map.insert(key_b.clone(), b);
                    }
                    pipe_ok_a = pipe_ok_a && ok_a;
                    pipe_ok_b = pipe_ok_b && ok_b;
                }

                let ba = bars_a_map.get(&key_a).map(Vec::as_slice).unwrap_or(&[]);
                let bb = bars_b_map.get(&key_b).map(Vec::as_slice).unwrap_or(&[]);
                let cand = &mut raw_cands[idx];
                if (cand.bid_a <= 0.0 || cand.ask_a <= 0.0) && !ba.is_empty() {
                    if let Some(last) = ba.last().filter(|b| b.close.is_finite() && b.close > 0.0) {
                        cand.bid_a = last.close;
                        cand.ask_a = last.close;
                    }
                }
                if (cand.bid_b <= 0.0 || cand.ask_b <= 0.0) && !bb.is_empty() {
                    if let Some(last) = bb.last().filter(|b| b.close.is_finite() && b.close > 0.0) {
                        cand.bid_b = last.close;
                        cand.ask_b = last.close;
                    }
                }
                let mid_a = (cand.bid_a + cand.ask_a) * 0.5;
                let mid_b = (cand.bid_b + cand.ask_b) * 0.5;
                let denom = mid_a.max(mid_b);
                if denom > 0.0 {
                    cand.price_diff_pct = (mid_a - mid_b).abs() / denom;
                }
                cand.bar_similarity = compute_bar_similarity(ba, bb);
                cand.confirmed = cand
                    .bar_similarity
                    .is_some_and(|sim| sim >= 0.995 && cand.price_diff_pct <= 0.005);

                if !pipe_ok_a || !pipe_ok_b {
                    break;
                }
            }

            raw_cands.retain(|c| {
                let same_base = strip_common_suffix(&c.sym_a)
                    .eq_ignore_ascii_case(&strip_common_suffix(&c.sym_b));
                c.bid_a > 0.0
                    && c.bid_b > 0.0
                    && (same_base || c.bar_similarity.is_none_or(|sim| sim >= 0.60))
            });
            raw_cands.sort_by(|x, y| {
                y.confirmed
                    .cmp(&x.confirmed)
                    .then_with(|| {
                        let sx = x.bar_similarity.unwrap_or(0.5);
                        let sy = y.bar_similarity.unwrap_or(0.5);
                        sy.total_cmp(&sx)
                    })
                    .then_with(|| x.price_diff_pct.total_cmp(&y.price_diff_pct))
            });
            raw_cands
        });

        let _ = ev_tx.send(MultiEvent::PairMatchScanResult {
            exe_a,
            exe_b,
            candidates: scan_res,
            error: None,
        });
        ctx_bg.request_repaint();
    });
}

pub(super) fn refresh_pair_match_prices(
    pipes: &mut [ManagedPipe],
    exe_a: String,
    exe_b: String,
    pairs: Vec<(String, String)>,
    event_tx: &mpsc::Sender<MultiEvent>,
) {
    use std::sync::atomic::{AtomicBool, Ordering};
    static REFRESH_IN_FLIGHT: AtomicBool = AtomicBool::new(false);

    if pairs.is_empty()
        || REFRESH_IN_FLIGHT
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
    {
        return;
    }

    let idx_a = pipes
        .iter()
        .position(|p| p.info.exe_path.eq_ignore_ascii_case(&exe_a));
    let idx_b = pipes
        .iter()
        .position(|p| p.info.exe_path.eq_ignore_ascii_case(&exe_b));
    let (Some(ia), Some(ib)) = (idx_a, idx_b) else {
        REFRESH_IN_FLIGHT.store(false, Ordering::Release);
        return;
    };
    if ia == ib || pipes[ia].client.is_none() || pipes[ib].client.is_none() {
        REFRESH_IN_FLIGHT.store(false, Ordering::Release);
        return;
    }

    let ev_tx = event_tx.clone();
    std::thread::spawn(move || {
        let _guard = scopeguard_reset(&REFRESH_IN_FLIGHT);
        let Ok(mut client_a) = DirectMt5Client::connect_existing(&exe_a, "PairRefreshA", 1500) else {
            return;
        };
        let Ok(mut client_b) = DirectMt5Client::connect_existing(&exe_b, "PairRefreshB", 1500) else {
            return;
        };
        client_a.set_read_timeout(Some(Duration::from_millis(1200)));
        client_b.set_read_timeout(Some(Duration::from_millis(1200)));

        let quotes = thread::scope(|s| {
            let pairs_a: Vec<String> = pairs.iter().map(|(a, _)| a.clone()).collect();
            let pairs_b: Vec<String> = pairs.iter().map(|(_, b)| b.clone()).collect();
            let ha = s.spawn(move || {
                let mut out = HashMap::new();
                for sym in pairs_a {
                    if let Ok(si) = client_a.symbol_info(&sym) {
                        out.insert(sym, (si.bid, si.ask));
                    }
                }
                out
            });
            let hb = s.spawn(move || {
                let mut out = HashMap::new();
                for sym in pairs_b {
                    if let Ok(si) = client_b.symbol_info(&sym) {
                        out.insert(sym, (si.bid, si.ask));
                    }
                }
                out
            });
            let map_a = ha.join().unwrap_or_default();
            let map_b = hb.join().unwrap_or_default();
            let mut q = Vec::new();
            for (sa, sb) in &pairs {
                if let (Some(&(ba, aa)), Some(&(bb, ab))) = (map_a.get(sa), map_b.get(sb)) {
                    q.push((sa.clone(), sb.clone(), ba, aa, bb, ab));
                }
            }
            q
        });
        if !quotes.is_empty() {
            let _ = ev_tx.send(MultiEvent::PairMatchPricesUpdated {
                exe_a,
                exe_b,
                quotes,
            });
        }
    });
}

struct ResetFlag<'a>(&'a std::sync::atomic::AtomicBool);
impl<'a> Drop for ResetFlag<'a> {
    fn drop(&mut self) {
        self.0.store(false, std::sync::atomic::Ordering::Release);
    }
}
fn scopeguard_reset(flag: &std::sync::atomic::AtomicBool) -> ResetFlag<'_> {
    ResetFlag(flag)
}
