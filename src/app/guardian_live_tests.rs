//! Live Guardian + Copier scenarios against the Tickmill 1/2 DEMO terminals.
//! Run: `cargo test --release live_guardian_copier -- --ignored --nocapture`
//! Only positions/orders carrying `MAGIC` are ever touched.

use std::sync::mpsc::Receiver;
use std::thread::sleep;

use super::*;
use crate::config::OrderKind;
use crate::drawings::PlannedOrder;
use crate::mt5_pipe::DirectMt5Client;
use crate::multi_account::copier::engine::CopierEngine;
use crate::multi_account::copier::mt5_pipe::DirectMt5Worker;
use crate::multi_account::copier::types::{CopierConfig, LotMode};
use crate::multi_account::copier::worker::Mt5Worker;
use crate::multi_account::MultiAccountBridge;
use crate::protocol::{AccountPayload, TickItem};
use crate::worker::WorkerBridge;

const TM1: &str = r"C:\Users\XRZ\AppData\Roaming\AdvancedMetaUI\Terminals\Tickmill 1\terminal64.exe";
const TM2: &str = r"C:\Users\XRZ\AppData\Roaming\AdvancedMetaUI\Terminals\Tickmill 2\terminal64.exe";
const MAGIC: u64 = 990_077;
const SYM: &str = "BTCUSD";
const BUY: i32 = 0;
const BUY_LIMIT: u32 = 2;
const LIMIT: f64 = 10.0; // daily loss and drawdown limit, USD

#[derive(Clone, Copy)]
struct Spec {
    tv: f64,
    ts: f64,
    vol: f64,
    digits: i32,
}

impl Spec {
    /// Price distance that loses `usd` at `vol` lots.
    fn dist(&self, usd: f64) -> f64 {
        usd * self.ts / (self.tv * self.vol)
    }
    fn round(&self, p: f64) -> f64 {
        let f = 10f64.powi(self.digits);
        (p * f).round() / f
    }
}

/// Closes/cancels everything tagged `MAGIC` on both terminals; returns what is left.
fn cleanup() -> usize {
    let mut left = 0;
    for exe in [TM1, TM2] {
        let name = if exe == TM1 { "TM1" } else { "TM2" };
        let mut client = None;
        for _ in 0..10 {
            match DirectMt5Client::connect_existing(exe, "Cleanup", 3000) {
                Ok(c) => {
                    client = Some(c);
                    break;
                }
                Err(_) => sleep(Duration::from_millis(500)),
            }
        }
        let Some(mut c) = client else {
            println!("!! CLEANUP could not connect to {name}; CHECK IT MANUALLY");
            left += 1;
            continue;
        };
        let mut remaining = usize::MAX;
        for _ in 0..5 {
            let (Ok(pos), Ok(ord)) = (c.fetch_positions_all(), c.fetch_orders_all()) else {
                sleep(Duration::from_millis(500));
                continue;
            };
            let pos: Vec<_> = pos.into_iter().filter(|p| p.magic as u64 == MAGIC).collect();
            let ord: Vec<_> = ord.into_iter().filter(|o| o.magic as u64 == MAGIC).collect();
            remaining = pos.len() + ord.len();
            if remaining == 0 {
                break;
            }
            for p in pos {
                let r = c.close_position(p.ticket, &p.symbol, p.pos_type, p.volume, 50, MAGIC);
                println!("cleanup {name}: close #{} ok={} {}", p.ticket, r.ok, r.ret_comment);
            }
            for o in ord {
                let r = c.cancel_pending(o.ticket);
                println!("cleanup {name}: cancel #{} ok={} {}", o.ticket, r.ok, r.ret_comment);
            }
            sleep(Duration::from_millis(800));
        }
        if remaining != 0 {
            println!("!! CLEANUP {name}: test items may remain (magic {MAGIC}); CHECK IT MANUALLY");
            left += 1;
        } else {
            println!("cleanup {name}: no test positions/orders left");
        }
    }
    left
}

struct CleanupGuard;
impl Drop for CleanupGuard {
    fn drop(&mut self) {
        cleanup();
    }
}

struct Term {
    name: &'static str,
    c: DirectMt5Client,
    spec: Spec,
}

impl Term {
    fn connect(name: &'static str, exe: &str) -> Self {
        let mut c = DirectMt5Client::connect_existing(exe, "LiveScenario", 5000).expect("connect");
        assert_eq!(c.fetch_trade_mode().expect("trade_mode"), 0, "{name} is NOT a demo account");
        let acct = c.fetch_account_info().expect("account");
        let term = c.fetch_terminal_info().expect("terminal");
        assert!(term.connected && term.trade_allowed && acct.trade_allowed, "{name}: enable Algo Trading");
        c.symbol_select(SYM, true).expect("symbol_select");
        let si = c.symbol_info(SYM).expect("symbol_info");
        assert!(si.bid > 0.0 && si.tick_value > 0.0 && si.tick_size > 0.0);
        println!(
            "{name}: DEMO login={} balance={:.2} | {SYM} bid={} ask={} tick_value={} tick_size={} volume_min={}",
            acct.login, acct.balance, si.bid, si.ask, si.tick_value, si.tick_size, si.volume_min
        );
        let spec = Spec { tv: si.tick_value, ts: si.tick_size, vol: si.volume_min, digits: si.digits };
        Term { name, c, spec }
    }

    fn quote(&mut self) -> (f64, f64) {
        let si = self.c.symbol_info(SYM).expect("symbol_info");
        (si.bid, si.ask)
    }

    fn positions(&mut self) -> Vec<PipePosition> {
        let all = self.c.fetch_positions_all().expect("positions");
        all.into_iter().filter(|p| p.magic as u64 == MAGIC).collect()
    }

    fn orders(&mut self) -> Vec<PipeOrder> {
        let all = self.c.fetch_orders_all().expect("orders");
        all.into_iter().filter(|o| o.magic as u64 == MAGIC).collect()
    }

    /// Market BUY whose SL risks `usd` measured from the ask.
    fn buy(&mut self, usd: f64) -> u64 {
        let spec = self.spec;
        let sl = spec.round(self.quote().1 - spec.dist(usd));
        let r = self.c.open_market(SYM, BUY, self.spec.vol, sl, 0.0, 50, MAGIC, "LIVETEST");
        assert!(r.ok, "open_market: {r:?}");
        sleep(Duration::from_millis(800));
        let p = self.positions().into_iter().find(|p| p.ticket == r.pos_id).expect("position listed");
        assert!(p.sl > 0.0, "SL not attached: {r:?}");
        p.ticket as u64
    }

    /// BUY_LIMIT 20% under market; `risk = None` means no SL.
    fn limit(&mut self, risk: Option<f64>) -> u64 {
        let spec = self.spec;
        let price = spec.round(self.quote().0 * 0.8);
        let sl = risk.map_or(0.0, |u| spec.round(price - spec.dist(u)));
        let r = self.c.place_pending(SYM, BUY_LIMIT, self.spec.vol, price, sl, 0.0, MAGIC, "LIVETEST");
        assert!(r.ok, "place_pending: {r:?}");
        sleep(Duration::from_millis(500));
        r.order as u64
    }

    /// Mirrors this terminal's test trades into the app, as the primary bridge would.
    fn sync(&mut self, app: &mut AdvancedMetaApp) {
        let acct = self.c.fetch_account_info().expect("account");
        let spec = self.spec;
        app.positions = self
            .positions()
            .iter()
            .map(|p| PositionItem { tick_value: spec.tv, tick_size: spec.ts, ..slot_position_item(p) })
            .collect();
        app.orders = self
            .orders()
            .iter()
            .map(|o| OrderItem {
                order_type: if o.ord_type == BUY_LIMIT as i32 { "BUY_LIMIT" } else { "OTHER" }.into(),
                tick_value: spec.tv,
                tick_size: spec.ts,
                ..slot_order_item(o)
            })
            .collect();
        // Equity from test positions only, so other trades on the demo can't skew the budget.
        let floating: f64 = app.positions.iter().map(|p| p.profit + p.swap).sum();
        app.account = Some(AccountPayload {
            balance: acct.balance,
            equity: acct.balance + floating,
            margin: acct.margin,
            free_margin: acct.margin_free,
            profit: floating,
            currency: acct.currency,
        });
        app.guardian_state.day_start_balance = Some(acct.balance);
        let (bid, ask) = self.quote();
        app.ticks.insert(
            SYM.into(),
            TickItem { symbol: SYM.into(), bid, ask, last: bid, volume: 0, time_msc: 0 },
        );
        app.symbol_specs.insert(
            SYM.into(),
            SymbolSpecCached {
                digits: spec.digits,
                tick_value: spec.tv,
                tick_size: spec.ts,
                volume_min: spec.vol,
                volume_max: 100.0,
                volume_step: spec.vol,
            },
        );
        app.recompute_guardian_breaches();
    }

    /// One real Guardian pass; returns the commands it sent to the (inert) worker.
    fn enforce(&mut self, app: &mut AdvancedMetaApp, rx: &Receiver<DriverCommand>) -> Vec<DriverCommand> {
        self.sync(app);
        app.enforce_guardian_actions();
        rx.try_iter().collect()
    }

    /// Executes a Guardian command on the live terminal.
    fn execute(&mut self, cmd: &DriverCommand) {
        let r = match *cmd {
            DriverCommand::ClosePosition { ticket, .. } => {
                let p = self.positions().into_iter().find(|p| p.ticket as u64 == ticket).expect("own ticket");
                self.c.close_position(p.ticket, &p.symbol, p.pos_type, p.volume, 50, MAGIC)
            }
            DriverCommand::CancelOrder { ticket, .. } => self.c.cancel_pending(ticket as i64),
            DriverCommand::ModifyPosition { ticket, sl, tp, .. } => {
                self.c.modify_sltp(ticket as i64, SYM, sl, tp)
            }
            ref other => panic!("unexpected command {other:?}"),
        };
        assert!(r.ok, "execute {cmd:?}: {r:?}");
        sleep(Duration::from_millis(800));
    }
}

fn new_app() -> (AdvancedMetaApp, Receiver<DriverCommand>) {
    let cc = eframe::CreationContext::_new_kittest(egui::Context::default());
    let (worker, rx) = WorkerBridge::inert();
    let mut cfg = crate::config::WorkspaceConfig::default();
    cfg.sanitize();
    let mut app = AdvancedMetaApp::build(&cc, cfg, Vec::new(), worker, MultiAccountBridge::inert());
    app.language = Language::English;
    app.restricted_mode = false;
    app.multi_copy_enabled = false;
    app.broadcast_all_accounts = false;
    app.guardian_config = GuardianConfig {
        enabled: true,
        mode: GuardianMode::Block,
        max_risk_per_trade_enabled: true,
        daily_loss_enabled: true,
        daily_loss_mode: GuardianLimitMode::Dollar(LIMIT),
        daily_drawdown_enabled: true,
        daily_drawdown_mode: GuardianLimitMode::Dollar(LIMIT),
        cooldown_enabled: false,
        require_sl_enabled: false,
        protect_sl_enabled: true,
        monitor_multi_accounts: false,
        ..GuardianConfig::default()
    };
    rx.try_iter().count();
    (app, rx)
}

fn reset(app: &mut AdvancedMetaApp) {
    app.guardian_state = GuardianRuntimeState::default();
    app.guardian_config.daily_loss_mode = GuardianLimitMode::Dollar(LIMIT);
    app.guardian_config.daily_drawdown_mode = GuardianLimitMode::Dollar(LIMIT);
}

fn section1(t: &mut Term, full: bool) {
    let n = t.name;
    let (mut app, rx) = new_app();

    // 1.1 oversized market order
    let tk = t.buy(20.0);
    let cmds = t.enforce(&mut app, &rx);
    assert!(
        matches!(cmds[..], [DriverCommand::ClosePosition { ticket, .. }] if ticket == tk),
        "1.1 {cmds:?}"
    );
    t.execute(&cmds[0]);
    assert!(t.positions().is_empty());
    println!("PASS 1.1 {n}: $20-risk market BUY #{tk} (budget ~${LIMIT}) -> ClosePosition sent, closed on MT5");

    // 1.2 oversized and SL=0 pending orders
    for (risk, label) in [(Some(20.0), "$20-risk"), (None, "SL=0")] {
        reset(&mut app);
        let tk = t.limit(risk);
        let cmds = t.enforce(&mut app, &rx);
        assert!(
            matches!(cmds[..], [DriverCommand::CancelOrder { ticket, .. }] if ticket == tk),
            "1.2 {cmds:?}"
        );
        t.execute(&cmds[0]);
        assert!(t.orders().is_empty());
        println!("PASS 1.2 {n}: {label} BUY_LIMIT #{tk} -> CancelOrder sent, cancelled on MT5");
    }

    if full {
        // 1.3 floating loss must not be counted twice
        reset(&mut app);
        let tk = t.buy(5.0);
        let mut done = false;
        for _ in 0..60 {
            t.sync(&mut app);
            let p = app.positions[0].clone();
            let loss = -(p.profit + p.swap);
            if loss <= 0.03 {
                sleep(Duration::from_millis(500));
                continue;
            }
            let from_current = position_sl_risk(&p, t.spec.tv, t.spec.ts).unwrap();
            let from_open =
                estimate_trade_sl_risk_usd(&p.side, p.open_price, p.sl, p.volume, t.spec.tv, t.spec.ts).unwrap();
            // Budget lands between the two risk measures.
            let limit = from_current + 1.5 * loss;
            app.guardian_config.daily_loss_mode = GuardianLimitMode::Dollar(limit);
            app.guardian_config.daily_drawdown_mode = GuardianLimitMode::Dollar(limit);
            app.recompute_guardian_breaches();
            app.enforce_guardian_actions();
            let cmds: Vec<_> = rx.try_iter().collect();
            let budget = limit - loss;
            assert!(from_open > budget + 0.01, "setup: {from_open} vs {budget}");
            assert!(cmds.is_empty(), "1.3 {cmds:?}");
            println!(
                "PASS 1.3 {n}: #{tk} floating -${loss:.2}, budget ${budget:.2}, risk from current ${from_current:.2} \
                 (from open would be ${from_open:.2}) -> no command, kept open"
            );
            done = true;
            break;
        }
        assert!(done, "1.3 inconclusive: position never showed > $0.03 floating loss");
        t.execute(&DriverCommand::ClosePosition { request_id: String::new(), ticket: tk, volume: 0.0 });

        // 1.4 Protect SL wins over Max Risk when an approved SL is loosened
        reset(&mut app);
        let tk = t.buy(5.0);
        let cmds = t.enforce(&mut app, &rx);
        assert!(cmds.is_empty(), "1.4 baseline {cmds:?}");
        let safe = app.guardian_state.approved_sl[&tk];
        let spec = t.spec;
        let loose = spec.round(t.quote().1 - spec.dist(20.0));
        let r = t.c.modify_sltp(tk as i64, SYM, loose, 0.0);
        assert!(r.ok, "loosen: {r:?}");
        sleep(Duration::from_millis(800));
        assert!((t.positions()[0].sl - loose).abs() < 1.0);
        let cmds = t.enforce(&mut app, &rx);
        assert!(
            matches!(cmds[..], [DriverCommand::ModifyPosition { ticket, sl, .. }] if ticket == tk && (sl - safe).abs() < 1e-6),
            "1.4 {cmds:?}"
        );
        t.execute(&cmds[0]);
        let restored = t.positions()[0].sl;
        assert!((restored - safe).abs() < 0.01, "restored {restored} != {safe}");
        let cmds = t.enforce(&mut app, &rx);
        assert!(cmds.is_empty(), "1.4 after revert {cmds:?}");
        t.execute(&DriverCommand::ClosePosition { request_id: String::new(), ticket: tk, volume: 0.0 });
        assert!(t.positions().is_empty());
        println!("PASS 1.4 {n}: #{tk} SL {safe} loosened on MT5 to {loose} -> ModifyPosition only, MT5 SL back to {restored}, stayed open, closed cleanly");
    }

    // 1.5 daily breach cancels an otherwise valid pending order
    reset(&mut app);
    let tk = t.limit(Some(5.0));
    let cmds = t.enforce(&mut app, &rx);
    assert!(cmds.is_empty(), "1.5 control {cmds:?}");
    app.guardian_state.realized_pnl_today = -LIMIT;
    let cmds = t.enforce(&mut app, &rx);
    assert!(app.guardian_state.breaches.iter().any(|b| matches!(b, GuardianBreach::DailyLoss { .. })));
    assert!(
        matches!(cmds[..], [DriverCommand::CancelOrder { ticket, .. }] if ticket == tk),
        "1.5 {cmds:?}"
    );
    t.execute(&cmds[0]);
    assert!(t.orders().is_empty());
    println!("PASS 1.5 {n}: $5-risk BUY_LIMIT #{tk} kept before breach; simulated -${LIMIT} realized -> cancelled on MT5");
}

fn section3(t: &mut Term) {
    let (mut app, rx) = new_app();
    let spec = t.spec;
    let tk = t.buy(5.0);
    let ord = t.limit(Some(3.0));
    t.sync(&mut app);

    let check = |app: &AdvancedMetaApp, usd: f64| {
        let ask = app.ticks[SYM].ask;
        app.guardian_trade_risk_block_reason(SYM, "BUY", ask, ask - spec.dist(usd), spec.vol, spec.tv, spec.ts, &[])
    };
    assert_eq!(check(&app, 1.0), None);
    let reason = check(&app, 4.0).expect("stacked risk must block");
    println!("PASS 3.1 stacked: open $5 + pending $3: new $1 allowed, new $4 blocked: {reason}");

    // route_order: what the order ticket / Quick Order actually do.
    let ask = app.ticks[SYM].ask;
    let placed = |rx: &Receiver<DriverCommand>| {
        rx.try_iter().filter(|c| matches!(c, DriverCommand::PlaceOrder { .. })).count()
    };
    let route = |app: &mut AdvancedMetaApp, sl: f64| {
        app.route_order(SYM.into(), "BUY", OrderKind::Market, spec.vol, 0.0, sl, 0.0);
        placed(&rx)
    };
    assert_eq!(route(&mut app, 0.0), 0);
    assert_eq!(route(&mut app, ask - spec.dist(4.0)), 0);
    assert_eq!(route(&mut app, ask - spec.dist(1.0)), 1);
    println!("PASS 3.2 route_order: SL=0 -> 0 orders sent; stacked $4 -> 0 sent; $1 -> 1 sent (captured, not executed)");

    let leg = |sl: f64| PlannedOrder {
        symbol: SYM.into(),
        side: "BUY",
        order_kind: "MARKET",
        volume: spec.vol,
        price: 0.0,
        sl,
        tp: 0.0,
    };
    assert!(!app.guardian_allows_setup(&[leg(ask - spec.dist(1.0)), leg(0.0)]));
    println!("PASS 3.3 setup with one SL=0 leg rejected");
    // Clear committed risk so only the setup's own legs count.
    let (positions, orders) = (std::mem::take(&mut app.positions), std::mem::take(&mut app.orders));
    let six = leg(ask - spec.dist(6.0));
    assert!(app.guardian_allows_setup(std::slice::from_ref(&six)));
    assert!(!app.guardian_allows_setup(&[six.clone(), six]));
    let two = leg(ask - spec.dist(2.0));
    assert!(app.guardian_allows_setup(&[two.clone(), two]));
    println!("PASS 3.4 multi-leg: one $6 leg allowed, 2x$6 rejected, 2x$2 allowed");
    app.positions = positions;
    app.orders = orders;

    let current = app.positions[0].current_price;
    let modify = |app: &mut AdvancedMetaApp, usd: f64| {
        app.guardian_allows_modify(&ToolboxAction::ModifyPosition { ticket: tk, sl: current - spec.dist(usd), tp: 0.0 })
    };
    assert!(!modify(&mut app, 20.0));
    assert!(modify(&mut app, 6.0));
    assert!(modify(&mut app, 2.0));
    let price = app.orders[0].price;
    let modify_ord = |app: &mut AdvancedMetaApp, usd: f64| {
        app.guardian_allows_modify(&ToolboxAction::ModifyOrder { ticket: ord, price, sl: price - spec.dist(usd), tp: 0.0 })
    };
    assert!(!modify_ord(&mut app, 20.0));
    assert!(modify_ord(&mut app, 2.0));
    println!("PASS 3.5 allows_modify: position $20 blocked, $6 and $2 allowed; pending $20 blocked, $2 allowed");

    t.execute(&DriverCommand::ClosePosition { request_id: String::new(), ticket: tk, volume: 0.0 });
    t.execute(&DriverCommand::CancelOrder { request_id: String::new(), ticket: ord });
}

type Engine = CopierEngine<DirectMt5Worker>;

/// Steps the engine until `done` (or ~`steps` x 300 ms), printing its log.
fn pump(e: &mut Engine, steps: usize, done: impl Fn(&mut Engine) -> bool) -> (bool, Vec<String>) {
    let mut logs = Vec::new();
    let mut ok = false;
    for _ in 0..steps {
        e.step();
        logs.extend(e.drain_logs());
        sleep(Duration::from_millis(300));
        if done(e) {
            ok = true;
            break;
        }
    }
    for l in &logs {
        println!("    {l}");
    }
    (ok, logs)
}

fn test_positions(w: &mut DirectMt5Worker) -> Vec<crate::multi_account::copier::types::Position> {
    let snap = w.snapshot().expect("snapshot");
    snap.positions.into_iter().filter(|p| p.magic as u64 == MAGIC).collect()
}

fn section2(spec: Spec) {
    let state_dir = std::env::temp_dir().join(format!("amui_live_{}", std::process::id()));
    let cfg = CopierConfig {
        channel_name: "LiveScenario".into(),
        magic_number: MAGIC as i64,
        magic_filter: Some(MAGIC as i64),
        symbol_filter: vec![SYM.into()],
        lot_mode: LotMode::Fixed,
        fixed_lot: spec.vol,
        state_dir: state_dir.to_string_lossy().into_owned(),
        ..CopierConfig::default()
    };
    let master = DirectMt5Worker::connect(TM1, false, "Master", 5000).expect("master");
    let copier = DirectMt5Worker::connect(TM2, false, "Copier", 5000).expect("copier");
    let mut e = CopierEngine::new(cfg, master, copier);
    e.initialize().expect("initialize");
    e.tick_specs.insert(SYM.into(), (spec.tv, spec.ts));
    pump(&mut e, 2, |_| false);
    assert!(e.initial_sync_done && test_positions(&mut e.copier).is_empty());

    for (id, blocked, budget, risk, copies) in [
        ("2.1", true, None, 5.0, false),
        ("2.2", false, Some(10.0), 20.0, false),
        ("2.3", false, Some(10.0), 5.0, true),
    ] {
        e.guardian_blocked = blocked;
        e.guardian_remaining_budget = budget;
        let ask = e.master.symbol_info(SYM).expect("quote").ask;
        let sl = spec.round(ask - spec.dist(risk));
        let r = e.master.open_market(SYM, BUY, spec.vol, sl, 0.0, 50, MAGIC as i64, "LIVETEST");
        assert!(r.ok, "{id} master open: {r:?}");
        let pid = r.pos_id;
        sleep(Duration::from_millis(500));
        let (copied, logs) = pump(&mut e, 12, |e| !test_positions(&mut e.copier).is_empty());
        assert_eq!(copied, copies, "{id}");

        let slave = test_positions(&mut e.copier);
        if copies {
            assert_eq!(slave.len(), 1);
            let s = &slave[0];
            assert_eq!(s.comment, format!("CT:{pid}"));
            assert!((s.volume - spec.vol).abs() < 1e-9);
            assert!((s.sl - sl).abs() < 0.01, "slave SL {} != {sl}", s.sl);
            println!("PASS {id}: budget $10, ${risk} SL: master #{pid} -> slave #{} {} {} SL={}", s.ticket, s.volume, s.symbol, s.sl);
        } else {
            let needle = format!("Skipped Master #{pid} ");
            assert!(logs.iter().any(|l| l.contains("[GUARDIAN]") && l.contains(&needle)), "{id}: gate did not log");
            println!("PASS {id}: blocked={blocked} budget={budget:?} ${risk} SL: master #{pid} NOT copied to TM2");
        }

        let m = test_positions(&mut e.master).into_iter().find(|p| p.pos_id == pid).expect("master pos");
        let r = e.master.close_position(m.ticket, SYM, m.pos_type, m.volume, 50, MAGIC as i64);
        assert!(r.ok, "{id} master close: {r:?}");
        sleep(Duration::from_millis(500));
        let (closed, _) = pump(&mut e, 20, |e| {
            test_positions(&mut e.master).is_empty() && test_positions(&mut e.copier).is_empty()
        });
        assert!(closed, "{id}: positions left open after master close");
        if copies {
            println!("PASS {id}: master close on TM1 closed the slave on TM2");
        }
    }
    let _ = std::fs::remove_dir_all(state_dir);
}

#[test]
#[ignore]
fn live_guardian_copier_scenarios() {
    // Declared first so it drops last, after every pipe handle is released.
    let _guard = CleanupGuard;
    let spec = {
        let mut t1 = Term::connect("TM1", TM1);
        let mut t2 = Term::connect("TM2", TM2);
        assert!(t1.positions().is_empty() && t1.orders().is_empty(), "TM1 has leftover test trades");
        assert!(t2.positions().is_empty() && t2.orders().is_empty(), "TM2 has leftover test trades");
        println!("\n== 1. Live MT5 enforcement ==");
        section1(&mut t1, true);
        section1(&mut t2, false);
        println!("\n== 3. App pre-trade / setup / modify gates (TM1) ==");
        section3(&mut t1);
        t1.spec
    };
    println!("\n== 2. CopierEngine Guardian gate TM1 -> TM2 ==");
    section2(spec);
    println!("\n== cleanup ==");
    assert_eq!(cleanup(), 0, "test trades left behind");
}

#[test]
fn guardian_re_enabling_reverts_sl_loosened_while_off() {
    let (mut app, cmd_rx) = new_app();
    app.mt5_connected = true;
    app.account = Some(AccountPayload {
        balance: 10_000.0,
        equity: 10_000.0,
        margin: 0.0,
        free_margin: 10_000.0,
        profit: 0.0,
        currency: "USD".into(),
    });
    app.positions = vec![PositionItem {
        ticket: 1,
        symbol: "EURUSD".into(),
        side: "BUY".into(),
        volume: 0.1,
        open_price: 1.1000,
        current_price: 1.1000,
        sl: 1.0950,
        tp: 0.0,
        profit: 0.0,
        swap: 0.0,
        open_time: 0,
        comment: String::new(),
        tick_value: 1.0,
        tick_size: 0.0001,
    }];

    // Latch baseline while ON
    app.poll_guardian();
    let _: Vec<_> = cmd_rx.try_iter().collect();
    assert_eq!(app.guardian_state.approved_sl.get(&1), Some(&1.0950));

    // Turn OFF and loosen SL -> no revert while OFF, baseline preserved
    app.guardian_config.enabled = false;
    app.positions[0].sl = 1.0900;
    app.poll_guardian();
    let off_mods: Vec<_> = cmd_rx
        .try_iter()
        .filter(|c| matches!(c, DriverCommand::ModifyPosition { .. } | DriverCommand::ClosePosition { .. }))
        .collect();
    assert!(off_mods.is_empty(), "Guardian acted while OFF: {off_mods:?}");
    assert_eq!(app.guardian_state.approved_sl.get(&1), Some(&1.0950));

    // Turn back ON -> reverts SL to original 1.0950
    app.guardian_config.enabled = true;
    app.poll_guardian();
    let cmds: Vec<_> = cmd_rx
        .try_iter()
        .filter(|c| matches!(c, DriverCommand::ModifyPosition { .. }))
        .collect();
    assert!(matches!(
        cmds.as_slice(),
        [DriverCommand::ModifyPosition { ticket: 1, sl, .. }] if (*sl - 1.0950).abs() < 1e-6
    ));
}

#[test]
#[ignore]
fn live_guardian_disabled_does_not_act() {
    let _guard = CleanupGuard;
    let mut t1 = Term::connect("TM1", TM1);
    assert!(t1.positions().is_empty() && t1.orders().is_empty(), "TM1 has leftover test trades");

    let (mut app, cmd_rx) = new_app();
    let tk = t1.buy(5.0);

    // 1. Latch approved_sl while Guardian is ON
    let cmds_on = t1.enforce(&mut app, &cmd_rx);
    assert!(cmds_on.is_empty());
    assert!(app.guardian_state.approved_sl.contains_key(&tk));

    // 2. Turn Guardian OFF, loosen SL to $20 risk (> $10 limit), and verify Guardian does nothing
    app.guardian_config.enabled = false;
    let spec = t1.spec;
    let sl_loose = spec.round(t1.quote().1 - spec.dist(20.0));
    let r = t1.c.modify_sltp(tk as i64, SYM, sl_loose, 0.0);
    assert!(r.ok, "TM1 loosen SL failed: {r:?}");
    let cmds = t1.enforce(&mut app, &cmd_rx);
    assert!(cmds.is_empty(), "Guardian acted while disabled: {cmds:?}");
    assert!(app.guardian_state.breaches.is_empty());
    assert!(app.guardian_block_reason().is_none());
    assert!(app.guardian_allows_modify(&ToolboxAction::ModifyPosition {
        ticket: tk,
        sl: sl_loose,
        tp: 0.0,
    }));
    println!("PASS: Guardian OFF -> 0 commands sent when SL loosened from $5 to $20 risk");

    assert_eq!(cleanup(), 0, "test trades left behind");
}
