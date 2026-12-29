use eframe::egui::{self, RichText};

use crate::app::{modal_title_bar, AdvancedMetaApp};
use crate::i18n::terminal_display_label;
use crate::multi_account::MultiCommand;
use crate::theme::ThemePalette;

#[derive(Default)]
pub(in crate::app) struct PairMatchUiState {
    pub open: bool,
    pub exe_a: String,
    pub exe_b: String,
    pub scanning: bool,
    pub progress_text: Option<String>,
    pub error: Option<String>,
    pub filter: String,
    pub candidates: Vec<crate::multi_account::PairMatchCandidate>,
    pub last_price_refresh: Option<std::time::Instant>,
    pub saved_notice: Option<String>,
    pub auto_scanned_hashes: std::collections::HashSet<String>,
    pub auto_scan_failed: Vec<(std::time::Instant, String)>,
    pub auto_scan_queue: std::collections::VecDeque<(String, String, i64, i64)>,
    pub auto_scan_active: Option<(String, String, i64, i64)>,
    pub auto_scan_progress: Option<String>,
}

impl AdvancedMetaApp {
    pub(in crate::app) fn load_saved_candidates_for_selected_pair(&mut self) {
        let ea = &self.pair_match_ui.exe_a;
        let eb = &self.pair_match_ui.exe_b;
        if ea.is_empty() || eb.is_empty() {
            return;
        }
        let login_a = self.slot_login_for(ea);
        let login_b = self.slot_login_for(eb);
        let mut loaded = Vec::new();
        for m in &self.saved_pair_matches {
            if !m.verification_hash.is_empty()
                && login_a > 0
                && login_b > 0
                && !crate::multi_account::is_pair_match_verified(m, login_a, login_b)
            {
                continue;
            }
            if m.exe_a.eq_ignore_ascii_case(ea) && m.exe_b.eq_ignore_ascii_case(eb) {
                loaded.push(crate::multi_account::PairMatchCandidate {
                    sym_a: m.sym_a.clone(),
                    bid_a: 0.0,
                    ask_a: 0.0,
                    sym_b: m.sym_b.clone(),
                    bid_b: 0.0,
                    ask_b: 0.0,
                    price_diff_pct: 0.0,
                    bar_similarity: Some(m.similarity),
                    confirmed: m.similarity >= 0.995,
                });
            } else if m.exe_b.eq_ignore_ascii_case(ea) && m.exe_a.eq_ignore_ascii_case(eb) {
                loaded.push(crate::multi_account::PairMatchCandidate {
                    sym_a: m.sym_b.clone(),
                    bid_a: 0.0,
                    ask_a: 0.0,
                    sym_b: m.sym_a.clone(),
                    bid_b: 0.0,
                    ask_b: 0.0,
                    price_diff_pct: 0.0,
                    bar_similarity: Some(m.similarity),
                    confirmed: m.similarity >= 0.995,
                });
            }
        }
        self.pair_match_ui.candidates = loaded;
        self.pair_match_ui.last_price_refresh = None;
    }

    pub(in crate::app) fn render_pair_match_window(
        &mut self,
        ctx: &egui::Context,
        pal: &crate::theme::ThemePalette,
    ) {
        if !self.pair_match_ui.open {
            return;
        }
        let tr = matches!(self.language, crate::i18n::Language::Turkish);
        let title = if tr {
            "Sembol Eşleştirme Sistemi"
        } else {
            "Symbol Matching System"
        };

        if self.pair_match_ui.exe_a.is_empty() {
            let p_exe = self.primary_terminal_exe();
            if !p_exe.is_empty() {
                self.pair_match_ui.exe_a = p_exe;
            } else if let Some(first) = self.multi_slots.first() {
                self.pair_match_ui.exe_a = first.exe_path.clone();
            }
        }
        if self.pair_match_ui.exe_b.is_empty() {
            if let Some(other) = self
                .multi_slots
                .iter()
                .find(|s| !s.exe_path.eq_ignore_ascii_case(&self.pair_match_ui.exe_a))
            {
                self.pair_match_ui.exe_b = other.exe_path.clone();
            }
        }
        if self.pair_match_ui.candidates.is_empty()
            && !self.pair_match_ui.scanning
            && self.pair_match_ui.error.is_none()
        {
            self.load_saved_candidates_for_selected_pair();
        }
        let prev_exe_a = self.pair_match_ui.exe_a.clone();
        let prev_exe_b = self.pair_match_ui.exe_b.clone();

        if !self.pair_match_ui.scanning
            && !self.pair_match_ui.candidates.is_empty()
            && self
                .pair_match_ui
                .last_price_refresh
                .is_none_or(|t| t.elapsed() >= std::time::Duration::from_millis(700))
        {
            self.pair_match_ui.last_price_refresh = Some(std::time::Instant::now());
            let pairs: Vec<(String, String)> = self
                .pair_match_ui
                .candidates
                .iter()
                .take(80)
                .map(|c| (c.sym_a.clone(), c.sym_b.clone()))
                .collect();
            self.multi_bridge
                .send(MultiCommand::RefreshPairMatchPrices {
                    exe_a: self.pair_match_ui.exe_a.clone(),
                    exe_b: self.pair_match_ui.exe_b.clone(),
                    pairs,
                });
        }

        let mut open = self.pair_match_ui.open;
        let mut do_scan = false;
        let mut do_save = false;
        let slot_choices: Vec<(String, String, bool)> = self
            .multi_slots
            .iter()
            .enumerate()
            .map(|(idx, s)| {
                let lbl = terminal_display_label(
                    self.language,
                    &s.label,
                    idx,
                    self.hide_sensitive_info,
                );
                (s.exe_path.clone(), lbl, s.connected)
            })
            .collect();

        let label_for = |exe: &str| -> String {
            slot_choices
                .iter()
                .find(|(p, _, _)| p.eq_ignore_ascii_case(exe))
                .map(|(_, lbl, conn)| {
                    if *conn {
                        lbl.clone()
                    } else {
                        format!("{lbl} (offline)")
                    }
                })
                .unwrap_or_else(|| exe.to_string())
        };

        egui::Window::new(title)
            .id(egui::Id::unique("pair_matching_system_window"))
            .order(egui::Order::Foreground)
            .title_bar(false)
            .open(&mut open)
            .default_size([780.0, 500.0])
            .min_width(720.0)
            .resizable(true)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ctx, |ui| {
                let mut bar_open = true;
                modal_title_bar(ui, title, &mut bar_open);
                if !bar_open {
                    self.pair_match_ui.open = false;
                }

                ui.horizontal(|ui| {
                    ui.label(if tr { "Hesap A:" } else { "Account A:" });
                    egui::ComboBox::from_id_salt("pair_match_acct_a")
                        .width(170.0)
                        .selected_text(label_for(&self.pair_match_ui.exe_a))
                        .show_ui(ui, |ui| {
                            for (exe, lbl, conn) in &slot_choices {
                                let txt = if *conn {
                                    lbl.clone()
                                } else {
                                    format!("{lbl} (offline)")
                                };
                                ui.selectable_value(
                                    &mut self.pair_match_ui.exe_a,
                                    exe.clone(),
                                    txt,
                                );
                            }
                        });

                    ui.label(if tr { "Hesap B:" } else { "Account B:" });
                    egui::ComboBox::from_id_salt("pair_match_acct_b")
                        .width(170.0)
                        .selected_text(label_for(&self.pair_match_ui.exe_b))
                        .show_ui(ui, |ui| {
                            for (exe, lbl, conn) in &slot_choices {
                                let txt = if *conn {
                                    lbl.clone()
                                } else {
                                    format!("{lbl} (offline)")
                                };
                                ui.selectable_value(
                                    &mut self.pair_match_ui.exe_b,
                                    exe.clone(),
                                    txt,
                                );
                            }
                        });

                    let scan_lbl = if self.pair_match_ui.scanning {
                        if tr { "Taranıyor..." } else { "Scanning..." }
                    } else if tr {
                        "Tara"
                    } else {
                        "Scan"
                    };
                    if ui
                        .add_enabled(!self.pair_match_ui.scanning, egui::Button::new(scan_lbl))
                        .clicked()
                    {
                        do_scan = true;
                    }
                    if let Some(prog) = &self.pair_match_ui.progress_text {
                        ui.small(RichText::new(prog).color(pal.warn_fg));
                    }
                });
                if !self.pair_match_ui.scanning
                    && (self.pair_match_ui.exe_a != prev_exe_a
                        || self.pair_match_ui.exe_b != prev_exe_b)
                {
                    self.pair_match_ui.saved_notice = None;
                    self.pair_match_ui.error = None;
                    self.load_saved_candidates_for_selected_pair();
                }

                if let Some(err) = &self.pair_match_ui.error {
                    ui.colored_label(pal.err_fg, err);
                }
                if let Some(notice) = &self.pair_match_ui.saved_notice {
                    ui.colored_label(pal.ok_fg, notice);
                }

                ui.horizontal(|ui| {
                    ui.label(if tr { "Filtre:" } else { "Filter:" });
                    ui.add(
                        egui::TextEdit::singleline(&mut self.pair_match_ui.filter)
                            .hint_text("NAS100 / USTEC / EURUSD...")
                            .desired_width(220.0),
                    );
                    let confirmed_cnt = self
                        .pair_match_ui
                        .candidates
                        .iter()
                        .filter(|c| c.confirmed)
                        .count();
                    ui.weak(if tr {
                        format!(
                            "{} aday • {} onaylı • {} kayıtlı",
                            self.pair_match_ui.candidates.len(),
                            confirmed_cnt,
                            self.saved_pair_matches.len()
                        )
                    } else {
                        format!(
                            "{} candidates • {} confirmed • {} saved",
                            self.pair_match_ui.candidates.len(),
                            confirmed_cnt,
                            self.saved_pair_matches.len()
                        )
                    });
                    let login_a = self
                        .multi_slots
                        .iter()
                        .find(|s| s.exe_path.eq_ignore_ascii_case(&self.pair_match_ui.exe_a))
                        .and_then(|s| s.account.as_ref().map(|a| a.login))
                        .unwrap_or(0);
                    let login_b = self
                        .multi_slots
                        .iter()
                        .find(|s| s.exe_path.eq_ignore_ascii_case(&self.pair_match_ui.exe_b))
                        .and_then(|s| s.account.as_ref().map(|a| a.login))
                        .unwrap_or(0);
                    if login_a > 0 && login_b > 0 {
                        let hash = crate::multi_account::compute_account_pair_hash(login_a, login_b);
                        let short_hash = &hash[..hash.len().min(8)];
                        let verified = crate::multi_account::has_verified_matches_for_accounts(
                            &self.saved_pair_matches,
                            &self.pair_match_ui.exe_a,
                            login_a,
                            &self.pair_match_ui.exe_b,
                            login_b,
                        );
                        if verified {
                            ui.colored_label(
                                pal.ok_fg,
                                if tr {
                                    format!("Doğrulandı (#{short_hash})")
                                } else {
                                    format!("Verified (#{short_hash})")
                                },
                            );
                        } else {
                            ui.colored_label(
                                pal.warn_fg,
                                if tr {
                                    format!("Doğrulanmadı (#{short_hash})")
                                } else {
                                    format!("Unverified (#{short_hash})")
                                },
                            );
                        }
                    }
                });
                ui.small(
                    RichText::new(if tr {
                        "Not: Aynı sembole sahip olsalar bile spread farkı nedeniyle %100'den düşük benzerliğe sahip çiftleri eşleştirmeniz önerilmez."
                    } else {
                        "Note: Matching pairs with similarity below 100% is not recommended due to spread differences, even if they share the same symbol."
                    })
                    .color(pal.warn_fg),
                );
                ui.separator();

                let q = self.pair_match_ui.filter.trim().to_lowercase();
                let filtered_indices: Vec<usize> = self
                    .pair_match_ui
                    .candidates
                    .iter()
                    .enumerate()
                    .filter(|(_, c)| {
                        q.is_empty()
                            || c.sym_a.to_lowercase().contains(&q)
                            || c.sym_b.to_lowercase().contains(&q)
                    })
                    .map(|(i, _)| i)
                    .collect();

                let avail_w = ui.available_width().max(700.0);
                let fixed_sum = 42.0 + 92.0 + 158.0 + 92.0 + 158.0 + 5.0 * 8.0;
                let sim_w = (avail_w - fixed_sum).max(145.0);
                let col_w: [f32; 6] = [42.0, 92.0, 158.0, 92.0, 158.0, sim_w];
                let row_h = ui.spacing().interact_size.y.max(22.0);
                let grid_stroke = ui.visuals().widgets.noninteractive.bg_stroke;
                let draw_row_grid = |painter: &egui::Painter, rect: egui::Rect| {
                    painter.hline(rect.x_range(), rect.bottom(), grid_stroke);
                    let mut x = rect.min.x;
                    for w in &col_w[..5] {
                        x += *w + 4.0;
                        painter.vline(x, rect.y_range(), grid_stroke);
                        x += 4.0;
                    }
                };
                fn col_cell(
                    ui: &mut egui::Ui,
                    w: f32,
                    row_h: f32,
                    add: impl FnOnce(&mut egui::Ui),
                ) {
                    ui.allocate_ui_with_layout(
                        egui::vec2(w, row_h),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            ui.set_min_size(egui::vec2(w, row_h));
                            ui.set_max_width(w);
                            add(ui);
                        },
                    );
                }

                let hdr_resp = ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    col_cell(ui, col_w[0], row_h, |ui| {
                        ui.strong(if tr { "Onay" } else { "Match" });
                    });
                    col_cell(ui, col_w[1], row_h, |ui| {
                        ui.strong(if tr { "Sembol A" } else { "Symbol A" });
                    });
                    col_cell(ui, col_w[2], row_h, |ui| {
                        ui.strong(if tr { "Canlı Fiyat A" } else { "Live Price A" });
                    });
                    col_cell(ui, col_w[3], row_h, |ui| {
                        ui.strong(if tr { "Sembol B" } else { "Symbol B" });
                    });
                    col_cell(ui, col_w[4], row_h, |ui| {
                        ui.strong(if tr { "Canlı Fiyat B" } else { "Live Price B" });
                    });
                    col_cell(ui, col_w[5], row_h, |ui| {
                        ui.strong(if tr { "Benzerlik" } else { "Similarity" });
                    });
                });
                let hdr_rect = hdr_resp.response.rect;
                ui.painter().hline(hdr_rect.x_range(), hdr_rect.top(), grid_stroke);
                draw_row_grid(ui.painter(), hdr_rect);

                egui::ScrollArea::vertical()
                    .max_height(310.0)
                    .auto_shrink([false, false])
                    .show_viewport(ui, |ui, viewport| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        let total = filtered_indices.len();
                        let first = (viewport.min.y / row_h).floor().max(0.0) as usize;
                        let last = ((viewport.max.y / row_h).ceil().max(0.0) as usize + 1).min(total);
                        let first = first.min(last);
                        if first > 0 {
                            ui.add_space(first as f32 * row_h);
                        }
                        let stripe_col = ui.visuals().faint_bg_color;
                        for (local_i, idx) in filtered_indices[first..last].iter().enumerate() {
                            let row_idx = first + local_i;
                            let cand = &mut self.pair_match_ui.candidates[*idx];
                            let row_bg = if row_idx % 2 == 1 {
                                stripe_col
                            } else {
                                egui::Color32::TRANSPARENT
                            };
                            let frame_resp = egui::Frame::NONE.fill(row_bg).show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 8.0;
                                    col_cell(ui, col_w[0], row_h, |ui| {
                                        ui.checkbox(&mut cand.confirmed, "");
                                    });
                                    col_cell(ui, col_w[1], row_h, |ui| {
                                        ui.add(
                                            egui::Label::new(RichText::new(&cand.sym_a).monospace())
                                                .truncate(),
                                        );
                                    });
                                    col_cell(ui, col_w[2], row_h, |ui| {
                                        let fmt_p = |p: f64| {
                                            if p >= 100.0 {
                                                format!("{p:.2}")
                                            } else if p >= 10.0 {
                                                format!("{p:.3}")
                                            } else {
                                                format!("{p:.5}")
                                            }
                                        };
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(format!(
                                                    "{} / {}",
                                                    fmt_p(cand.bid_a),
                                                    fmt_p(cand.ask_a)
                                                ))
                                                .monospace(),
                                            )
                                            .truncate(),
                                        );
                                    });
                                    col_cell(ui, col_w[3], row_h, |ui| {
                                        ui.add(
                                            egui::Label::new(RichText::new(&cand.sym_b).monospace())
                                                .truncate(),
                                        );
                                    });
                                    col_cell(ui, col_w[4], row_h, |ui| {
                                        let fmt_p = |p: f64| {
                                            if p >= 100.0 {
                                                format!("{p:.2}")
                                            } else if p >= 10.0 {
                                                format!("{p:.3}")
                                            } else {
                                                format!("{p:.5}")
                                            }
                                        };
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(format!(
                                                    "{} / {}",
                                                    fmt_p(cand.bid_b),
                                                    fmt_p(cand.ask_b)
                                                ))
                                                .monospace(),
                                            )
                                            .truncate(),
                                        );
                                    });
                                    let same_base = crate::mt5_pipe::strip_common_suffix(&cand.sym_a)
                                        .eq_ignore_ascii_case(
                                            &crate::mt5_pipe::strip_common_suffix(&cand.sym_b),
                                        );
                                    let sim_txt = match cand.bar_similarity {
                                        Some(s) => format!(
                                            "{:.0}% (Δ{:.2}%)",
                                            s * 100.0,
                                            cand.price_diff_pct * 100.0
                                        ),
                                        None if same_base && cand.price_diff_pct <= 0.002 => {
                                            if tr {
                                                format!("Aynı sembol (Δ{:.2}%)", cand.price_diff_pct * 100.0)
                                            } else {
                                                format!("Same symbol (Δ{:.2}%)", cand.price_diff_pct * 100.0)
                                            }
                                        }
                                        None => {
                                            if self.pair_match_ui.scanning {
                                                if tr {
                                                    format!("Ölçülüyor (Δ{:.2}%)", cand.price_diff_pct * 100.0)
                                                } else {
                                                    format!("Checking (Δ{:.2}%)", cand.price_diff_pct * 100.0)
                                                }
                                            } else if tr {
                                                format!("Fiyat Δ{:.2}%", cand.price_diff_pct * 100.0)
                                            } else {
                                                format!("Price Δ{:.2}%", cand.price_diff_pct * 100.0)
                                            }
                                        }
                                    };
                                    let sim_col = if cand.bar_similarity.is_some_and(|s| s >= 0.995) {
                                        pal.ok_fg
                                    } else {
                                        pal.warn_fg
                                    };
                                    col_cell(ui, col_w[5], row_h, |ui| {
                                        ui.add(
                                            egui::Label::new(RichText::new(sim_txt).color(sim_col))
                                                .truncate(),
                                        );
                                    });
                                });
                            });
                            draw_row_grid(ui.painter(), frame_resp.response.rect);
                        }
                        if last < total {
                            ui.add_space((total - last) as f32 * row_h);
                        }
                    });

                ui.separator();
                ui.horizontal(|ui| {
                    let save_lbl = if tr {
                        "Eşleşmeleri Kaydet"
                    } else {
                        "Save Matches"
                    };
                    if ui
                        .add_enabled(
                            !self.pair_match_ui.candidates.is_empty(),
                            egui::Button::new(save_lbl),
                        )
                        .clicked()
                    {
                        do_save = true;
                    }
                    let close_lbl = if tr { "Kapat" } else { "Close" };
                    if ui.button(close_lbl).clicked() {
                        self.pair_match_ui.open = false;
                    }
                });
            });

        if !open {
            self.pair_match_ui.open = false;
        }
        if do_scan {
            self.pair_match_ui.scanning = true;
            self.pair_match_ui.progress_text = Some(if tr {
                "Fiyatlar taranıyor...".into()
            } else {
                "Scanning quotes...".into()
            });
            self.pair_match_ui.error = None;
            self.pair_match_ui.saved_notice = None;
            self.multi_bridge.send(MultiCommand::ScanPairMatches {
                exe_a: self.pair_match_ui.exe_a.clone(),
                exe_b: self.pair_match_ui.exe_b.clone(),
            });
        }
        if do_save {
            let ea = self.pair_match_ui.exe_a.clone();
            let eb = self.pair_match_ui.exe_b.clone();
            let login_a = self
                .multi_slots
                .iter()
                .find(|s| s.exe_path.eq_ignore_ascii_case(&ea))
                .and_then(|s| s.account.as_ref().map(|a| a.login))
                .unwrap_or(0);
            let login_b = self
                .multi_slots
                .iter()
                .find(|s| s.exe_path.eq_ignore_ascii_case(&eb))
                .and_then(|s| s.account.as_ref().map(|a| a.login))
                .unwrap_or(0);
            crate::multi_account::replace_matches_for_pair(
                &mut self.saved_pair_matches,
                &ea,
                login_a,
                &eb,
                login_b,
                &self.pair_match_ui.candidates,
            );
            crate::multi_account::save_pair_matches(&self.saved_pair_matches);
            self.multi_bridge
                .send(MultiCommand::SetPairMatches(self.saved_pair_matches.clone()));
            self.pair_match_ui.saved_notice = Some(if tr {
                "Eşleşmeler pair_matches.json dosyasına kaydedildi.".into()
            } else {
                "Saved matches to pair_matches.json.".into()
            });
        }
    }

    pub(in crate::app) fn render_symbol_scan_window(
        &mut self,
        ctx: &egui::Context,
        pal: &ThemePalette,
    ) {
        if !self.symbol_scan_ui.open {
            return;
        }
        let tr = matches!(self.language, crate::i18n::Language::Turkish);
        let missing = self.symbol_scan_ui.missing_symbol.clone();
        let mut open = self.symbol_scan_ui.open;
        let mut start_scan = false;
        let mut confirm_symbol: Option<String> = None;

        if !self.symbol_scan_ui.confirmed_prompt {
            let title = if tr {
                format!("Sembol Bulunamadı: {missing}")
            } else {
                format!("Symbol Not Found: {missing}")
            };
            egui::Window::new(&title)
                .id(egui::Id::unique("symbol_scan_prompt"))
                .order(egui::Order::Foreground)
                .title_bar(false)
                .collapsible(false)
                .resizable(false)
                .auto_sized()
                .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.set_width(380.0);
                    modal_title_bar(ui, &title, &mut open);
                    ui.add_space(6.0);
                    let msg = if tr {
                        format!(
                            "\"{missing}\" sembolü bu brokerda mevcut değil.\nFarklı isimdeki eşleşen sembolü bulmak için broker sembolleri ve fiyatları taransın mı?"
                        )
                    } else {
                        format!(
                            "Symbol \"{missing}\" is not available at this broker.\nWould you like to scan broker symbols and prices to find a matching symbol with a different name?"
                        )
                    };
                    ui.add(egui::Label::new(msg).wrap());
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        let scan_lbl = if tr { "Broker'ı Tara" } else { "Scan Broker" };
                        let cancel_lbl = if tr { "İptal" } else { "Cancel" };
                        if ui.button(RichText::new(scan_lbl).strong()).clicked() {
                            start_scan = true;
                        }
                        if ui.button(cancel_lbl).clicked() {
                            open = false;
                        }
                    });
                });
        } else {
            let title = if tr {
                format!("Sembol Eşleştirme — {missing}")
            } else {
                format!("Symbol Match Scan — {missing}")
            };
            egui::Window::new(&title)
                .id(egui::Id::unique("symbol_scan_results"))
                .order(egui::Order::Foreground)
                .title_bar(false)
                .collapsible(false)
                .resizable(true)
                .default_size([520.0, 420.0])
                .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
                .show(ctx, |ui| {
                    modal_title_bar(ui, &title, &mut open);
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        if let Some(tp) = self.symbol_scan_ui.target_price {
                            ui.small(if tr {
                                format!("Referans fiyat: {tp:.5}")
                            } else {
                                format!("Reference price: {tp:.5}")
                            });
                        } else {
                            ui.small(if tr {
                                "İsim/fiyat benzerliğine göre taranıyor"
                            } else {
                                "Ranked by name/alias & live quote availability"
                            });
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let rescan_lbl = if self.symbol_scan_ui.scanning {
                                if tr { "Taranıyor..." } else { "Scanning..." }
                            } else if tr {
                                "Yeniden Tara"
                            } else {
                                "Rescan"
                            };
                            if ui
                                .add_enabled(!self.symbol_scan_ui.scanning, egui::Button::new(rescan_lbl))
                                .clicked()
                            {
                                start_scan = true;
                            }
                        });
                    });
                    if let Some(err) = &self.symbol_scan_ui.error {
                        ui.colored_label(pal.err_fg, err);
                    }
                    ui.add(
                        egui::TextEdit::singleline(&mut self.symbol_scan_ui.filter)
                            .hint_text(if tr { "Sembol filtrele..." } else { "Filter symbols..." })
                            .desired_width(f32::INFINITY),
                    );
                    ui.add_space(4.0);
                    let q = self.symbol_scan_ui.filter.trim().to_lowercase();
                    egui::ScrollArea::vertical()
                        .id_salt("symbol_scan_scroll")
                        .max_height(260.0)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            egui::Grid::new("symbol_scan_grid")
                                .num_columns(5)
                                .striped(true)
                                .spacing([12.0, 4.0])
                                .show(ui, |ui| {
                                    ui.strong("");
                                    ui.strong(if tr { "Broker Sembolü" } else { "Broker Symbol" });
                                    ui.strong("Bid");
                                    ui.strong("Ask");
                                    ui.strong(if tr { "Fark / Skor" } else { "Diff / Match" });
                                    ui.end_row();

                                    for cand in &self.symbol_scan_ui.candidates {
                                        if !q.is_empty() && !cand.symbol.to_lowercase().contains(&q) {
                                            continue;
                                        }
                                        let mut checked = self
                                            .symbol_scan_ui
                                            .selected_symbol
                                            .as_deref()
                                            == Some(cand.symbol.as_str());
                                        if ui.checkbox(&mut checked, "").changed() {
                                            self.symbol_scan_ui.selected_symbol = if checked {
                                                Some(cand.symbol.clone())
                                            } else {
                                                None
                                            };
                                        }
                                        ui.strong(&cand.symbol);
                                        let d = (cand.digits as usize).clamp(1, 6);
                                        ui.monospace(format!("{:.d$}", cand.bid));
                                        ui.monospace(format!("{:.d$}", cand.ask));
                                        let meta = if let Some(diff) = cand.price_diff_pct {
                                            format!("{diff:.2}%")
                                        } else {
                                            format!("{:.0}%", (cand.name_score * 100.0).min(100.0))
                                        };
                                        ui.monospace(meta);
                                        ui.end_row();
                                    }
                                });
                        });
                    ui.separator();
                    ui.horizontal(|ui| {
                        let chosen = self.symbol_scan_ui.selected_symbol.clone();
                        let confirm_lbl = if tr {
                            "Onayla ve Sembolü Kullan"
                        } else {
                            "Confirm & Use Symbol"
                        };
                        if ui
                            .add_enabled(chosen.is_some(), egui::Button::new(confirm_lbl))
                            .clicked()
                        {
                            confirm_symbol = chosen;
                        }
                        if ui.button(if tr { "İptal" } else { "Cancel" }).clicked() {
                            open = false;
                        }
                    });
                });
        }

        if start_scan {
            self.symbol_scan_ui.confirmed_prompt = true;
            self.symbol_scan_ui.scanning = true;
            self.symbol_scan_ui.error = None;
            self.worker.send(&crate::protocol::DriverCommand::ScanBrokerSymbols {
                missing_symbol: missing,
                target_price: self.symbol_scan_ui.target_price,
            });
        } else if let Some(new_sym) = confirm_symbol {
            self.replace_missing_symbol(&missing, &new_sym);
            self.symbol_scan_ui.open = false;
        } else if !open {
            self.symbol_scan_ui.open = false;
        }
    }
}
