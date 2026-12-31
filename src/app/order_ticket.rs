use eframe::egui::{self, Color32, RichText, Vec2};

use crate::config::OrderKind;
use crate::drawings::PlannedOrder;
use crate::i18n::{
    account_row, account_row_masked, account_row_offline, order_title, send_to_all_enabled_label,
    terminal_display_label,
};
use crate::multi_account::{BroadcastLotMode, MultiCommand};
use crate::protocol::DriverCommand;

use super::AdvancedMetaApp;

fn parse_strict_positive(raw: &str) -> Option<f64> {
    let v = raw.trim().parse::<f64>().ok()?;
    if v.is_finite() && v > 0.0 {
        Some(v)
    } else {
        None
    }
}

fn parse_strict_optional_non_negative(raw: &str) -> Option<f64> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Some(0.0);
    }
    let v = trimmed.parse::<f64>().ok()?;
    if v.is_finite() && v >= 0.0 {
        Some(v)
    } else {
        None
    }
}

/// Warning text when Restricted Mode blocks a trade action; `None` when allowed.
fn restricted_block(restricted: bool, lang: crate::i18n::Language) -> Option<&'static str> {
    restricted.then(|| lang.strings().settings.restricted_warning)
}

impl AdvancedMetaApp {
    /// Gate for every user-initiated open/place/modify/close. Returns `true` when allowed;
    /// otherwise logs the warning, opens the warning popup and returns `false`.
    pub(super) fn require_unrestricted(&mut self) -> bool {
        let Some(msg) = restricted_block(self.restricted_mode, self.language) else {
            return true;
        };
        let tag = self.s().tags.trade;
        self.push_log(tag, msg, false, true);
        self.show_restricted_warning = true;
        false
    }

    pub(super) fn render_restricted_warning(&mut self, ctx: &egui::Context) {
        if !self.show_restricted_warning {
            return;
        }
        let st = &self.s().settings;
        let (msg, btn) = (st.restricted_warning, st.restricted_open_settings);
        let mut open = true;
        let mut open_settings = false;
        egui::Window::new("Restricted Mode")
            .id(egui::Id::NULL.with("restricted_warning"))
            .order(egui::Order::Foreground)
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_max_width(340.0);
                super::modal_title_bar(ui, "Restricted Mode", &mut open);
                ui.label(RichText::new(msg).color(Color32::from_rgb(240, 180, 60)));
                ui.add_space(6.0);
                open_settings = ui.button(btn).clicked();
            });
        if open_settings {
            self.open_settings_drawer();
        }
        self.show_restricted_warning = open && !open_settings;
    }

    pub(super) fn render_restricted_disclaimer(&mut self, ctx: &egui::Context) {
        if !self.show_restricted_disclaimer {
            return;
        }
        let st = &self.s().settings;
        let (title, body, accept_lbl, decline_lbl) = (
            st.restricted_disclaimer_title,
            st.restricted_disclaimer_body,
            st.restricted_disclaimer_accept,
            st.restricted_disclaimer_decline,
        );
        let mut open = true;
        let mut accepted = false;
        let mut declined = false;
        egui::Window::new(title)
            .id(egui::Id::NULL.with("restricted_disclaimer"))
            .order(egui::Order::Foreground)
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_max_width(420.0);
                super::modal_title_bar(ui, title, &mut open);
                ui.label(RichText::new(body).color(Color32::BLACK));
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if ui.button(accept_lbl).clicked() {
                        accepted = true;
                    }
                    if ui.button(decline_lbl).clicked() {
                        declined = true;
                    }
                });
            });
        if accepted {
            self.restricted_mode = false;
            self.show_restricted_disclaimer = false;
            self.multi_copy_enabled = false;
            self.guardian_config.enabled = false;
            self.sync_multi_config_if_changed();
        } else if declined || !open {
            self.restricted_mode = true;
            self.show_restricted_disclaimer = false;
        }
    }

    pub(super) fn render_algo_trading_warning(&mut self, ctx: &egui::Context) {
        if !self.show_algo_trading_warning {
            return;
        }
        let st = &self.s().settings;
        let (title, msg, ok_lbl) = (st.algo_trading_title, st.algo_trading_warning, st.algo_trading_ok);
        let disabled_list = self.accounts_with_algo_trading_disabled();
        let mut open = true;
        let mut ack = false;
        egui::Window::new(title)
            .id(egui::Id::NULL.with("algo_trading_warning"))
            .order(egui::Order::Foreground)
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_max_width(380.0);
                super::modal_title_bar(ui, title, &mut open);
                ui.label(RichText::new(msg).color(Color32::from_rgb(240, 180, 60)));
                if !disabled_list.is_empty() {
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(format!("Disabled on: {}", disabled_list.join(", ")))
                            .color(Color32::from_rgb(239, 68, 68))
                            .strong(),
                    );
                }
                ui.add_space(8.0);
                if ui.button(ok_lbl).clicked() {
                    ack = true;
                }
            });
        self.show_algo_trading_warning = open && !ack;
    }

    pub(super) fn submit_order(&mut self, side: &str) {
        let Some(vol) = parse_strict_positive(&self.order_volume) else {
            let tag = self.s().tags.trade;
            self.push_log(tag, "Invalid order volume", false, true);
            return;
        };
        let price = if self.order_kind == OrderKind::Market {
            0.0
        } else if let Some(p) = parse_strict_positive(&self.order_price) {
            p
        } else {
            let tag = self.s().tags.trade;
            self.push_log(tag, "Invalid pending order price", false, true);
            return;
        };
        let Some(sl) = parse_strict_optional_non_negative(&self.order_sl) else {
            let tag = self.s().tags.trade;
            self.push_log(tag, "Invalid stop-loss price", false, true);
            return;
        };
        let Some(tp) = parse_strict_optional_non_negative(&self.order_tp) else {
            let tag = self.s().tags.trade;
            self.push_log(tag, "Invalid take-profit price", false, true);
            return;
        };

        let order_sym = self.active_symbol().to_string();
        let ref_price = if self.order_kind == OrderKind::Market {
            self.ticks.get(&order_sym).map(|t| if side.eq_ignore_ascii_case("BUY") { t.ask } else { t.bid }).filter(|p| *p > 0.0)
        } else {
            Some(price)
        };
        if let Some(rp) = ref_price {
            let is_buy = side.eq_ignore_ascii_case("BUY");
            let sl_bad = sl > 0.0 && if is_buy { sl >= rp } else { sl <= rp };
            let tp_bad = tp > 0.0 && if is_buy { tp <= rp } else { tp >= rp };
            if sl_bad || tp_bad {
                let tag = self.s().tags.trade;
                self.push_log(tag, "SL/TP is on the wrong side of order price", false, true);
                return;
            }
        }

        self.route_order(order_sym, side, self.order_kind, vol, price, sl, tp);
    }

    /// Connected accounts a new order will be sent to.
    fn order_target_exes(&self) -> Vec<String> {
        let primary_exe = self.primary_terminal_exe();
        if self.multi_copy_enabled && self.broadcast_all_accounts {
            self.multi_slots
                .iter()
                .filter(|s| s.connected && *self.multi_enabled.get(&s.exe_path).unwrap_or(&true))
                .map(|s| s.exe_path.clone())
                .collect()
        } else if !primary_exe.is_empty()
            && self
                .multi_slots
                .iter()
                .any(|s| s.connected && s.exe_path.eq_ignore_ascii_case(&primary_exe))
        {
            vec![primary_exe]
        } else {
            Vec::new()
        }
    }

    /// `(entry estimate, tick_value, tick_size)`; zeros while still unknown.
    fn order_risk_inputs(&mut self, symbol: &str, side: &str, price: f64) -> (f64, f64, f64) {
        let entry_est = if price > 0.0 {
            price
        } else {
            self.ticks
                .get(symbol)
                .map(|q| if side.eq_ignore_ascii_case("BUY") { q.ask } else { q.bid })
                .filter(|&p| p > 0.0)
                .or_else(|| {
                    self.panes
                        .iter()
                        .find(|p| p.symbol == symbol)
                        .and_then(|p| p.bars.last().map(|b| b.close))
                })
                .unwrap_or(0.0)
        };
        let (tv, ts) = self
            .symbol_spec_or_fetch(symbol)
            .map(|s| (s.tick_value, s.tick_size))
            .or_else(|| {
                self.positions
                    .iter()
                    .find(|p| p.symbol == symbol && p.tick_value > 0.0 && p.tick_size > 0.0)
                    .map(|p| (p.tick_value, p.tick_size))
            })
            .unwrap_or((0.0, 0.0));
        (entry_est, tv, ts)
    }

    /// `true` when a daily risk budget is enforced, so an order without SL has unbounded risk.
    fn guardian_requires_sl(&self) -> bool {
        self.guardian_config.enabled
            && self.guardian_config.mode == crate::config::GuardianMode::Block
            && self.guardian_config.max_risk_per_trade_enabled
            && (self.guardian_config.daily_drawdown_enabled
                || self.guardian_config.daily_loss_enabled)
    }

    /// Log, notification and sound for an order or modification Guardian refused.
    pub(super) fn guardian_reject(&mut self, symbol: String, title: &str, reason: String) {
        let tag = self.s().tags.guardian;
        self.push_log(tag, reason.clone(), false, true);
        self.notify(
            super::notifications::NotificationKind::Guardian,
            super::notifications::NotificationSeverity::Error,
            title,
            reason,
            "",
            Some(symbol),
            10,
        );
        if self.alarm_sound {
            crate::sound::play_sl_hit_sound();
        }
    }

    fn reject_order_without_sl(&mut self, symbol: String) {
        let (title, reason) = self.language.pick([
            (
                "Order Blocked — Stop-Loss Required",
                "Order blocked ({}): Guardian requires a stop-loss to check the daily risk limit.",
            ),
            (
                "Emir Engellendi — Stop-Loss Zorunlu",
                "Emir engellendi ({}): Guardian günlük risk limitini kontrol etmek için stop-loss istiyor.",
            ),
            (
                "Order blockiert — Stop-Loss erforderlich",
                "Order blockiert ({}): Guardian benötigt einen Stop-Loss, um das Tagesrisikolimit zu prüfen.",
            ),
            (
                "Ordre bloqué — Stop Loss requis",
                "Ordre bloqué ({}) : Guardian exige un Stop Loss pour vérifier la limite de risque quotidienne.",
            ),
            (
                "Orden bloqueada — Stop Loss obligatorio",
                "Orden bloqueada ({}): Guardian requiere un Stop Loss para comprobar el límite de riesgo diario.",
            ),
            (
                "Ordine bloccato — Stop Loss obbligatorio",
                "Ordine bloccato ({}): Guardian richiede uno Stop Loss per verificare il limite di rischio giornaliero.",
            ),
            (
                "Ordem bloqueada — Stop Loss obrigatório",
                "Ordem bloqueada ({}): o Guardian exige um Stop Loss para verificar o limite de risco diário.",
            ),
            (
                "ऑर्डर अवरुद्ध — स्टॉप लॉस आवश्यक",
                "ऑर्डर अवरुद्ध ({}): दैनिक जोखिम सीमा जाँचने के लिए Guardian को स्टॉप लॉस चाहिए।",
            ),
            (
                "Ордер заблокирован — нужен стоп-лосс",
                "Ордер заблокирован ({}): Guardian требует стоп-лосс для проверки дневного лимита риска.",
            ),
            (
                "آرڈر بلاک — اسٹاپ لاس لازمی ہے",
                "آرڈر بلاک ({}): روزانہ رسک کی حد جانچنے کے لیے Guardian کو اسٹاپ لاس درکار ہے۔",
            ),
        ]);
        let reason = reason.replace("{}", &symbol);
        self.guardian_reject(symbol, title, reason);
    }

    /// Checks all legs of a Trade Setup together before the first is sent, so a setup
    /// that exceeds the budget is never half placed. `false` = rejected (and reported).
    pub(super) fn guardian_allows_setup(&mut self, legs: &[PlannedOrder]) -> bool {
        let Some(first) = legs.first() else {
            return true;
        };
        if legs.iter().any(|l| l.sl <= 0.0) && self.guardian_requires_sl() {
            self.reject_order_without_sl(first.symbol.clone());
            return false;
        }
        let (symbol, side) = (first.symbol.clone(), first.side);
        let (market, tv, ts) = self.order_risk_inputs(&symbol, side, 0.0);
        let priced: Vec<(f64, f64, f64)> = legs
            .iter()
            .map(|l| {
                let entry = if l.order_kind.eq_ignore_ascii_case("MARKET") || l.price <= 0.0 {
                    market
                } else {
                    l.price
                };
                (entry, l.sl, l.volume)
            })
            .collect();
        let Some((entry, sl, volume)) = combined_leg(side, &priced) else {
            return true;
        };
        let targets = self.order_target_exes();
        let Some(reason) = self
            .guardian_trade_risk_block_reason(&symbol, side, entry, sl, volume, tv, ts, &targets)
        else {
            return true;
        };
        let title = self.language.pick([
            "Setup Blocked — Max Risk Exceeded",
            "Kurulum Engellendi — Maks. Risk Aşıldı",
            "Setup blockiert — Max. Risiko überschritten",
            "Setup bloqué — risque max. dépassé",
            "Setup bloqueado — riesgo máx. superado",
            "Setup bloccato — rischio massimo superato",
            "Setup bloqueado — risco máx. excedido",
            "सेटअप अवरुद्ध — अधिकतम जोखिम पार",
            "Сетап заблокирован — превышен макс. риск",
            "سیٹ اپ بلاک — زیادہ سے زیادہ رسک سے تجاوز",
        ]);
        self.guardian_reject(symbol, title, reason);
        false
    }

    /// Sends a validated order to the active account (or every broadcast target),
    /// unless Guardian blocks it. Shared by the order ticket and Quick Order.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn route_order(
        &mut self,
        order_sym: String,
        side: &str,
        kind: OrderKind,
        vol: f64,
        price: f64,
        sl: f64,
        tp: f64,
    ) {
        if !self.require_unrestricted() {
            return;
        }
        let algo_disabled = self.accounts_with_algo_trading_disabled();
        if !algo_disabled.is_empty() {
            let tag = self.s().tags.trade;
            let msg = self
                .language
                .pick([
                    "Order blocked — Algo Trading is disabled on: {}. Enable Algo Trading (Ctrl+E) in MT5.",
                    "Emir engellendi — şu hesaplarda Algo Trading kapalı: {}. MT5'te Algo Trading'i açın (Ctrl+E).",
                    "Order blockiert — Algo-Trading ist deaktiviert bei: {}. Algo-Trading (Strg+E) in MT5 aktivieren.",
                    "Ordre bloqué — le trading algorithmique est désactivé sur : {}. Activez-le (Ctrl+E) dans MT5.",
                    "Orden bloqueada — el trading algorítmico está desactivado en: {}. Actívalo (Ctrl+E) en MT5.",
                    "Ordine bloccato — il trading algoritmico è disattivato su: {}. Attivalo (Ctrl+E) in MT5.",
                    "Ordem bloqueada — a negociação algorítmica está desativada em: {}. Ative-a (Ctrl+E) no MT5.",
                    "ऑर्डर अवरुद्ध — इन पर एल्गो ट्रेडिंग बंद है: {}। MT5 में एल्गो ट्रेडिंग (Ctrl+E) चालू करें।",
                    "Ордер заблокирован — алготрейдинг отключён на: {}. Включите алготрейдинг (Ctrl+E) в MT5.",
                    "آرڈر بلاک — ان پر الگو ٹریڈنگ بند ہے: {}۔ MT5 میں الگو ٹریڈنگ (Ctrl+E) فعال کریں۔",
                ])
                .replace("{}", &algo_disabled.join(", "));
            self.push_log(tag, msg.clone(), false, true);
            self.notify(
                super::notifications::NotificationKind::Trade,
                super::notifications::NotificationSeverity::Error,
                tag,
                msg,
                "",
                Some(order_sym),
                10,
            );
            self.show_algo_trading_warning = true;
            return;
        }
        let target_exes = self.order_target_exes();

        if let Some(reason) = self.guardian_block_reason_for_targets(&target_exes) {
            let tag = self.s().tags.guardian;
            let title = self.language.pick([
                "Order Cancelled — Guardian Limit",
                "Emir İptal Edildi — Guardian Limiti",
                "Order storniert — Guardian-Limit",
                "Ordre annulé — limite Guardian",
                "Orden cancelada — límite de Guardian",
                "Ordine annullato — limite Guardian",
                "Ordem cancelada — limite do Guardian",
                "ऑर्डर रद्द — Guardian सीमा",
                "Ордер отменён — лимит Guardian",
                "آرڈر منسوخ — Guardian کی حد",
            ]);
            self.push_log(tag, reason.clone(), false, true);
            self.notify(
                super::notifications::NotificationKind::Guardian,
                super::notifications::NotificationSeverity::Error,
                title,
                reason,
                "",
                Some(order_sym),
                10,
            );
            if self.alarm_sound {
                crate::sound::play_sl_hit_sound();
            }
            return;
        }

        if sl <= 0.0 && self.guardian_requires_sl() {
            self.reject_order_without_sl(order_sym);
            return;
        }

        if sl > 0.0 {
            let (entry_est, tv, ts) = self.order_risk_inputs(&order_sym, side, price);
            if let Some(reason) = self.guardian_trade_risk_block_reason(
                &order_sym,
                side,
                entry_est,
                sl,
                vol,
                tv,
                ts,
                &target_exes,
            ) {
                let tag = self.s().tags.guardian;
                let title = self.language.pick([
                    "Order Blocked — Max Risk Exceeded",
                    "Emir Engellendi — Maks. Risk Aşıldı",
                    "Order blockiert — Max. Risiko überschritten",
                    "Ordre bloqué — risque max. dépassé",
                    "Orden bloqueada — riesgo máx. superado",
                    "Ordine bloccato — rischio massimo superato",
                    "Ordem bloqueada — risco máx. excedido",
                    "ऑर्डर अवरुद्ध — अधिकतम जोखिम पार",
                    "Ордер заблокирован — превышен макс. риск",
                    "آرڈر بلاک — زیادہ سے زیادہ رسک سے تجاوز",
                ]);
                self.push_log(tag, reason.clone(), false, true);
                self.notify(
                    super::notifications::NotificationKind::Guardian,
                    super::notifications::NotificationSeverity::Error,
                    title,
                    reason,
                    "",
                    Some(order_sym),
                    10,
                );
                if self.alarm_sound {
                    crate::sound::play_sl_hit_sound();
                }
                return;
            }
            if self.guardian_requires_sl()
                && (tv <= 0.0 || ts <= 0.0 || entry_est <= 0.0)
            {
                let tag = self.s().tags.guardian;
                let reason = self
                    .language
                    .pick([
                        "Order held ({}): symbol risk spec/price still loading — please retry.",
                        "Emir bekletildi ({}): sembol risk verisi/fiyatı yükleniyor — lütfen tekrar deneyin.",
                        "Order zurückgehalten ({}): Risikodaten/Preis des Symbols werden noch geladen — bitte erneut versuchen.",
                        "Ordre en attente ({}) : données de risque/prix du symbole en cours de chargement — veuillez réessayer.",
                        "Orden retenida ({}): los datos de riesgo/precio del símbolo aún se están cargando — reinténtelo.",
                        "Ordine trattenuto ({}): dati di rischio/prezzo del simbolo in caricamento — riprovare.",
                        "Ordem retida ({}): dados de risco/preço do símbolo ainda carregando — tente novamente.",
                        "ऑर्डर रोका गया ({}): सिंबल का जोखिम डेटा/मूल्य अभी लोड हो रहा है — कृपया फिर कोशिश करें।",
                        "Ордер задержан ({}): данные о риске/цене символа ещё загружаются — повторите попытку.",
                        "آرڈر روکا گیا ({}): سمبل کا رسک ڈیٹا/قیمت ابھی لوڈ ہو رہی ہے — براہ کرم دوبارہ کوشش کریں۔",
                    ])
                    .replace("{}", &order_sym);
                self.push_log(tag, reason.clone(), false, true);
                self.notify(
                    super::notifications::NotificationKind::Guardian,
                    super::notifications::NotificationSeverity::Warning,
                    tag,
                    reason,
                    "",
                    Some(order_sym),
                    6,
                );
                return;
            }
        }

        if self.multi_copy_enabled && self.broadcast_all_accounts && target_exes.is_empty() {
            let tag = self.s().tags.trade;
            let msg = "No connected target accounts enabled for broadcast";
            self.push_log(tag, msg, false, true);
            self.notify(
                super::notifications::NotificationKind::Trade,
                super::notifications::NotificationSeverity::Warning,
                tag,
                msg,
                "",
                Some(order_sym),
                8,
            );
            return;
        }

        if !target_exes.is_empty() {
            let batch_id = self.next_id;
            self.next_id += 1;
            let p_exe = self.primary_terminal_exe();
            let ref_eq = self
                .multi_slots
                .iter()
                .find(|s| s.connected && s.exe_path.eq_ignore_ascii_case(&p_exe))
                .and_then(|s| s.account.as_ref())
                .map(|a| a.equity)
                .filter(|&eq| eq > 0.0)
                .or_else(|| {
                    if self.active_terminal_exe().eq_ignore_ascii_case(&p_exe) {
                        self.account.as_ref().map(|a| a.equity).filter(|&eq| eq > 0.0)
                    } else {
                        None
                    }
                })
                .unwrap_or(0.0);
            self.multi_bridge.send(MultiCommand::BroadcastOrder {
                batch_id,
                targets: target_exes,
                symbol: order_sym,
                side: side.to_string(),
                order_kind: kind.as_str().to_string(),
                base_volume: vol,
                reference_equity: ref_eq,
                lot_mode: self.broadcast_lot_mode,
                price,
                sl,
                tp,
            });
            self.worker.send(&DriverCommand::SyncState);
            return;
        }

        let req_id = self.next_req_id("ord");
        self.worker.send(&DriverCommand::PlaceOrder {
            request_id: req_id,
            symbol: order_sym,
            side: side.to_string(),
            order_kind: kind.as_str().to_string(),
            volume: vol,
            price,
            sl,
            tp,
            comment: "AdvancedMetaUI".into(),
        });
    }

    pub(super) fn render_order_modal(&mut self, ctx: &egui::Context) {
        if !self.show_order_window {
            return;
        }
        let mut open = true;
        let lang = self.language;
        let s = self.s();
        let title = order_title(lang, self.active_symbol());
        egui::Window::new(&title)
            .id(egui::Id::NULL.with("order_ticket_modal"))
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .default_width(305.0)
            .show(ctx, |ui| {
                super::modal_title_bar(ui, &title, &mut open);
                ui.horizontal(|ui| {
                    for kind in [OrderKind::Market, OrderKind::Limit, OrderKind::Stop] {
                        if ui
                            .selectable_label(self.order_kind == kind, kind.as_str())
                            .clicked()
                        {
                            self.order_kind = kind;
                        }
                    }
                });
                ui.add_space(6.0);

                ui.label(s.order_ticket.volume_lots);
                ui.add(egui::TextEdit::singleline(&mut self.order_volume).desired_width(f32::INFINITY));
                ui.horizontal(|ui| {
                    for lot in ["0.01", "0.05", "0.10", "0.50", "1.00"] {
                        if ui.small_button(lot).clicked() {
                            self.order_volume = lot.into();
                        }
                    }
                });

                if self.order_kind != OrderKind::Market {
                    ui.add_space(4.0);
                    ui.label(s.order_ticket.limit_stop_price);
                    ui.add(
                        egui::TextEdit::singleline(&mut self.order_price)
                            .hint_text(s.order_ticket.entry_price_hint)
                            .desired_width(f32::INFINITY),
                    );
                }

                ui.add_space(4.0);
                ui.columns(2, |cols| {
                    cols[0].label(s.order_ticket.stop_loss);
                    cols[0].add(
                        egui::TextEdit::singleline(&mut self.order_sl)
                            .hint_text(s.order_ticket.optional_hint)
                            .desired_width(f32::INFINITY),
                    );
                    cols[1].label(s.order_ticket.take_profit);
                    cols[1].add(
                        egui::TextEdit::singleline(&mut self.order_tp)
                            .hint_text(s.order_ticket.optional_hint)
                            .desired_width(f32::INFINITY),
                    );
                });

                if !self.multi_slots.is_empty() || !self.terminals.is_empty() {
                    ui.add_space(6.0);
                    ui.separator();
                    ui.horizontal(|ui| {
                        ui.label(s.order_ticket.primary_account_label);
                        self.render_primary_account_combo(
                            ui,
                            "order_primary_acct",
                            ui.available_width().max(150.0),
                            true,
                        );
                    })
                    .response
                    .on_hover_text(s.order_ticket.primary_account_hover);
                }

                if !self.multi_slots.is_empty() {
                    let connected_n = self.multi_slots.iter().filter(|s| s.connected).count();
                    let enabled_n = self
                        .multi_slots
                        .iter()
                        .filter(|s| s.connected && *self.multi_enabled.get(&s.exe_path).unwrap_or(&true))
                        .count();
                    ui.horizontal(|ui| {
                        ui.checkbox(
                            &mut self.broadcast_all_accounts,
                            send_to_all_enabled_label(lang, enabled_n, connected_n),
                        );
                    });
                    if self.multi_copy_enabled && self.broadcast_all_accounts {
                        ui.horizontal(|ui| {
                            ui.label(s.order_ticket.lot_label);
                            for mode in [BroadcastLotMode::SameLot, BroadcastLotMode::ProportionalEquity] {
                                if ui
                                    .selectable_label(self.broadcast_lot_mode == mode, mode.label())
                                    .clicked()
                                {
                                    self.broadcast_lot_mode = mode;
                                }
                            }
                        });
                        ui.checkbox(&mut self.sync_linked_sltp_close, s.order_ticket.sync_sltp_close);
                        let primary_exe = self.primary_terminal_exe();
                        let mut order_switch_primary: Option<String> = None;
                        egui::ScrollArea::vertical()
                            .id_salt("order_targets_scroll")
                            .max_height(88.0)
                            .show(ui, |ui| {
                                for (idx, slot) in self.multi_slots.iter().enumerate() {
                                    let is_primary = !primary_exe.is_empty()
                                        && primary_exe.eq_ignore_ascii_case(&slot.exe_path);
                                    let entry = self
                                        .multi_enabled
                                        .entry(slot.exe_path.clone())
                                        .or_insert(true);
                                    let display_label = terminal_display_label(
                                        lang,
                                        &slot.label,
                                        idx,
                                        self.hide_sensitive_info,
                                    );
                                    let info = match &slot.account {
                                        Some(_) if self.hide_sensitive_info => {
                                            account_row_masked(lang, &display_label)
                                        }
                                        Some(a) => account_row(lang, &display_label, a.login, a.equity, &a.currency),
                                        None => account_row_offline(lang, &display_label),
                                    };
                                    ui.horizontal(|ui| {
                                        ui.add_enabled_ui(slot.connected, |ui| {
                                            ui.checkbox(entry, info);
                                        });
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                let btn_lbl = if is_primary { s.order_ticket.primary_btn } else { s.order_ticket.set_primary_btn };
                                                if ui
                                                    .selectable_label(is_primary, btn_lbl)
                                                    .clicked()
                                                    && !is_primary
                                                {
                                                    order_switch_primary = Some(slot.exe_path.clone());
                                                }
                                            },
                                        );
                                    });
                                }
                            });
                        if let Some(exe) = order_switch_primary {
                            self.set_primary_terminal(exe);
                        }
                    }
                }

                ui.add_space(10.0);
                let ord_sym = self.active_symbol().to_string();
                let d = self.active_pane().digits;
                let tk = self.ticks.get(&ord_sym);
                let bid_str = tk.map(|t| format!("{:.d$}", t.bid)).unwrap_or_else(|| "---".into());
                let ask_str = tk.map(|t| format!("{:.d$}", t.ask)).unwrap_or_else(|| "---".into());
                let primary_exe = self.primary_terminal_exe();
                let has_pipe = if self.multi_copy_enabled && self.broadcast_all_accounts {
                    self.multi_slots
                        .iter()
                        .any(|s| s.connected && *self.multi_enabled.get(&s.exe_path).unwrap_or(&true))
                } else {
                    self.multi_slots
                        .iter()
                        .any(|s| s.connected && s.exe_path.eq_ignore_ascii_case(&primary_exe))
                };
                let can_trade = if self.multi_copy_enabled && self.broadcast_all_accounts {
                    has_pipe
                } else {
                    self.mt5_connected || has_pipe
                };

                ui.columns(2, |cols| {
                    let sell_btn = egui::Button::new(
                        RichText::new(format!("{}\n{bid_str}", s.order_ticket.sell_label))
                            .color(Color32::WHITE)
                            .strong(),
                    )
                    .fill(Color32::from_rgb(220, 38, 38))
                    .min_size(Vec2::new(cols[0].available_width(), 44.0));
                    if cols[0].add_enabled(can_trade, sell_btn).clicked() {
                        self.submit_order("SELL");
                    }

                    let buy_btn = egui::Button::new(
                        RichText::new(format!("{}\n{ask_str}", s.order_ticket.buy_label))
                            .color(Color32::WHITE)
                            .strong(),
                    )
                    .fill(Color32::from_rgb(22, 163, 74))
                    .min_size(Vec2::new(cols[1].available_width(), 44.0));
                    if cols[1].add_enabled(can_trade, buy_btn).clicked() {
                        self.submit_order("BUY");
                    }
                });

                if !can_trade {
                    ui.add_space(8.0);
                    ui.small(s.order_ticket.need_login_hint);
                }
            });
        if !open {
            self.show_order_window = false;
        }
    }
}

/// Folds same-symbol, same-side `(entry, sl, volume)` legs into one `(entry, sl, volume)`
/// carrying their summed SL risk. `None` when no leg can lose.
// shortcut: per-account lot normalization then applies to the summed volume, not per leg.
fn combined_leg(side: &str, legs: &[(f64, f64, f64)]) -> Option<(f64, f64, f64)> {
    let dist = |entry: f64, sl: f64| {
        if entry <= 0.0 || sl <= 0.0 {
            0.0
        } else if side.eq_ignore_ascii_case("BUY") {
            (entry - sl).max(0.0)
        } else {
            (sl - entry).max(0.0)
        }
    };
    let &(entry, sl, _) = legs.iter().find(|&&(e, s, _)| dist(e, s) > 0.0)?;
    let total: f64 = legs.iter().map(|&(e, s, v)| dist(e, s) * v).sum();
    Some((entry, sl, total / dist(entry, sl)))
}

#[cfg(test)]
mod tests {
    use super::{combined_leg, restricted_block};
    use crate::i18n::Language;

    #[test]
    fn combined_leg_sums_risk_of_all_legs() {
        let (entry, sl, vol) =
            combined_leg("BUY", &[(110.0, 100.0, 1.0), (105.0, 100.0, 2.0)]).unwrap();
        assert!(((entry - sl) * vol - 20.0).abs() < 1e-9);
        assert!(combined_leg("SELL", &[(110.0, 100.0, 1.0)]).is_none());
    }

    #[test]
    fn restricted_mode_blocks_with_warning_and_unrestricted_allows() {
        for lang in Language::ALL {
            let msg = restricted_block(true, lang).expect("blocked when restricted");
            assert_eq!(msg, lang.strings().settings.restricted_warning);
            assert!(restricted_block(false, lang).is_none());
        }
        assert!(restricted_block(true, Language::English).unwrap().contains("Restricted Mode"));
    }
}
