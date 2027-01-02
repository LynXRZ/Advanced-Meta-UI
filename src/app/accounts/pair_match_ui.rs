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
        let lang = self.language;
        let title = lang.pick([
            "Symbol Matching System",
            "Sembol Eşleştirme Sistemi",
            "Symbolzuordnung",
            "Correspondance des symboles",
            "Emparejamiento de símbolos",
            "Abbinamento simboli",
            "Correspondência de símbolos",
            "सिंबल मिलान प्रणाली",
            "Система сопоставления символов",
            "سمبل میچنگ سسٹم",
        ]);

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

        let offline = self.language.pick([
            "offline",
            "çevrimdışı",
            "offline",
            "hors ligne",
            "sin conexión",
            "offline",
            "offline",
            "ऑफ़लाइन",
            "не в сети",
            "آف لائن",
        ]);
        let label_for = |exe: &str| -> String {
            slot_choices
                .iter()
                .find(|(p, _, _)| p.eq_ignore_ascii_case(exe))
                .map(|(_, lbl, conn)| {
                    if *conn {
                        lbl.clone()
                    } else {
                        format!("{lbl} ({offline})")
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
                    ui.label(lang.pick([
                        "Account A:",
                        "Hesap A:",
                        "Konto A:",
                        "Compte A :",
                        "Cuenta A:",
                        "Conto A:",
                        "Conta A:",
                        "खाता A:",
                        "Счёт A:",
                        "اکاؤنٹ A:",
                    ]));
                    egui::ComboBox::from_id_salt("pair_match_acct_a")
                        .width(170.0)
                        .selected_text(label_for(&self.pair_match_ui.exe_a))
                        .show_ui(ui, |ui| {
                            for (exe, lbl, conn) in &slot_choices {
                                let txt = if *conn {
                                    lbl.clone()
                                } else {
                                    format!("{lbl} ({offline})")
                                };
                                ui.selectable_value(
                                    &mut self.pair_match_ui.exe_a,
                                    exe.clone(),
                                    txt,
                                );
                            }
                        });

                    ui.label(lang.pick([
                        "Account B:",
                        "Hesap B:",
                        "Konto B:",
                        "Compte B :",
                        "Cuenta B:",
                        "Conto B:",
                        "Conta B:",
                        "खाता B:",
                        "Счёт B:",
                        "اکاؤنٹ B:",
                    ]));
                    egui::ComboBox::from_id_salt("pair_match_acct_b")
                        .width(170.0)
                        .selected_text(label_for(&self.pair_match_ui.exe_b))
                        .show_ui(ui, |ui| {
                            for (exe, lbl, conn) in &slot_choices {
                                let txt = if *conn {
                                    lbl.clone()
                                } else {
                                    format!("{lbl} ({offline})")
                                };
                                ui.selectable_value(
                                    &mut self.pair_match_ui.exe_b,
                                    exe.clone(),
                                    txt,
                                );
                            }
                        });

                    let scan_lbl = if self.pair_match_ui.scanning {
                        lang.pick([
                            "Scanning...",
                            "Taranıyor...",
                            "Suche...",
                            "Analyse...",
                            "Escaneando...",
                            "Scansione...",
                            "Analisando...",
                            "स्कैन हो रहा है...",
                            "Сканирование...",
                            "اسکین جاری ہے...",
                        ])
                    } else {
                        lang.pick([
                            "Scan",
                            "Tara",
                            "Suchen",
                            "Analyser",
                            "Escanear",
                            "Scansiona",
                            "Analisar",
                            "स्कैन करें",
                            "Сканировать",
                            "اسکین کریں",
                        ])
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
                    ui.label(lang.pick([
                        "Filter:",
                        "Filtre:",
                        "Filter:",
                        "Filtre :",
                        "Filtro:",
                        "Filtro:",
                        "Filtro:",
                        "फ़िल्टर:",
                        "Фильтр:",
                        "فلٹر:",
                    ]));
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
                    let (cand_w, conf_w, saved_w) = lang.pick([
                        ("candidates", "confirmed", "saved"),
                        ("aday", "onaylı", "kayıtlı"),
                        ("Kandidaten", "bestätigt", "gespeichert"),
                        ("candidats", "confirmés", "enregistrés"),
                        ("candidatos", "confirmados", "guardados"),
                        ("candidati", "confermati", "salvati"),
                        ("candidatos", "confirmados", "salvos"),
                        ("उम्मीदवार", "पुष्ट", "सहेजे गए"),
                        ("кандидатов", "подтверждено", "сохранено"),
                        ("امیدوار", "تصدیق شدہ", "محفوظ شدہ"),
                    ]);
                    ui.weak(format!(
                        "{} {cand_w} • {confirmed_cnt} {conf_w} • {} {saved_w}",
                        self.pair_match_ui.candidates.len(),
                        self.saved_pair_matches.len()
                    ));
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
                                format!(
                                    "{} (#{short_hash})",
                                    lang.pick([
                                        "Verified",
                                        "Doğrulandı",
                                        "Verifiziert",
                                        "Vérifié",
                                        "Verificado",
                                        "Verificato",
                                        "Verificado",
                                        "सत्यापित",
                                        "Проверено",
                                        "تصدیق شدہ",
                                    ])
                                ),
                            );
                        } else {
                            ui.colored_label(
                                pal.warn_fg,
                                format!(
                                    "{} (#{short_hash})",
                                    lang.pick([
                                        "Unverified",
                                        "Doğrulanmadı",
                                        "Nicht verifiziert",
                                        "Non vérifié",
                                        "Sin verificar",
                                        "Non verificato",
                                        "Não verificado",
                                        "असत्यापित",
                                        "Не проверено",
                                        "غیر تصدیق شدہ",
                                    ])
                                ),
                            );
                        }
                    }
                });
                ui.small(
                    RichText::new(lang.pick([
                        "Note: Matching pairs with similarity below 100% is not recommended due to spread differences, even if they share the same symbol.",
                        "Not: Aynı sembole sahip olsalar bile spread farkı nedeniyle %100'den düşük benzerliğe sahip çiftleri eşleştirmeniz önerilmez.",
                        "Hinweis: Paare mit weniger als 100 % Ähnlichkeit sollten wegen Spread-Unterschieden nicht zugeordnet werden, auch bei gleichem Symbol.",
                        "Remarque : associer des paires avec une similarité inférieure à 100 % est déconseillé en raison des écarts de spread, même si le symbole est identique.",
                        "Nota: no se recomienda emparejar pares con una similitud inferior al 100 % por las diferencias de spread, aunque compartan símbolo.",
                        "Nota: si sconsiglia di abbinare coppie con somiglianza inferiore al 100% per le differenze di spread, anche se il simbolo è lo stesso.",
                        "Nota: não é recomendado combinar pares com similaridade abaixo de 100% devido às diferenças de spread, mesmo que o símbolo seja o mesmo.",
                        "ध्यान दें: स्प्रेड के अंतर के कारण 100% से कम समानता वाले पेयर का मिलान करने की सलाह नहीं दी जाती, भले ही उनका सिंबल एक ही हो।",
                        "Примечание: из-за разницы спредов не рекомендуется связывать пары со сходством ниже 100%, даже если символ у них одинаковый.",
                        "نوٹ: اسپریڈ کے فرق کی وجہ سے 100% سے کم مماثلت والے پیئرز کو ملانے کی سفارش نہیں کی جاتی، چاہے ان کا سمبل ایک ہی ہو۔",
                    ]))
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
                        ui.strong(lang.pick([
                            "Match",
                            "Onay",
                            "Paar",
                            "Valider",
                            "Vincular",
                            "Abbina",
                            "Parear",
                            "मिलान",
                            "Связь",
                            "میچ",
                        ]));
                    });
                    col_cell(ui, col_w[1], row_h, |ui| {
                        ui.strong(lang.pick([
                            "Symbol A",
                            "Sembol A",
                            "Symbol A",
                            "Symbole A",
                            "Símbolo A",
                            "Simbolo A",
                            "Símbolo A",
                            "सिंबल A",
                            "Символ A",
                            "سمبل A",
                        ]));
                    });
                    col_cell(ui, col_w[2], row_h, |ui| {
                        ui.strong(lang.pick([
                            "Live Price A",
                            "Canlı Fiyat A",
                            "Live-Preis A",
                            "Cours en direct A",
                            "Precio en vivo A",
                            "Prezzo live A",
                            "Preço atual A",
                            "लाइव मूल्य A",
                            "Текущая цена A",
                            "لائیو قیمت A",
                        ]));
                    });
                    col_cell(ui, col_w[3], row_h, |ui| {
                        ui.strong(lang.pick([
                            "Symbol B",
                            "Sembol B",
                            "Symbol B",
                            "Symbole B",
                            "Símbolo B",
                            "Simbolo B",
                            "Símbolo B",
                            "सिंबल B",
                            "Символ B",
                            "سمبل B",
                        ]));
                    });
                    col_cell(ui, col_w[4], row_h, |ui| {
                        ui.strong(lang.pick([
                            "Live Price B",
                            "Canlı Fiyat B",
                            "Live-Preis B",
                            "Cours en direct B",
                            "Precio en vivo B",
                            "Prezzo live B",
                            "Preço atual B",
                            "लाइव मूल्य B",
                            "Текущая цена B",
                            "لائیو قیمت B",
                        ]));
                    });
                    col_cell(ui, col_w[5], row_h, |ui| {
                        ui.strong(lang.pick([
                            "Similarity",
                            "Benzerlik",
                            "Ähnlichkeit",
                            "Similarité",
                            "Similitud",
                            "Somiglianza",
                            "Similaridade",
                            "समानता",
                            "Сходство",
                            "مماثلت",
                        ]));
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
                                            format!(
                                                "{} (Δ{:.2}%)",
                                                lang.pick([
                                                    "Same symbol",
                                                    "Aynı sembol",
                                                    "Gleiches Symbol",
                                                    "Même symbole",
                                                    "Mismo símbolo",
                                                    "Stesso simbolo",
                                                    "Mesmo símbolo",
                                                    "समान सिंबल",
                                                    "Тот же символ",
                                                    "ایک ہی سمبل",
                                                ]),
                                                cand.price_diff_pct * 100.0
                                            )
                                        }
                                        None => {
                                            if self.pair_match_ui.scanning {
                                                format!(
                                                    "{} (Δ{:.2}%)",
                                                    lang.pick([
                                                        "Checking",
                                                        "Ölçülüyor",
                                                        "Prüfung",
                                                        "Vérification",
                                                        "Comprobando",
                                                        "Verifica",
                                                        "Verificando",
                                                        "जाँच हो रही है",
                                                        "Проверка",
                                                        "جانچ جاری ہے",
                                                    ]),
                                                    cand.price_diff_pct * 100.0
                                                )
                                            } else {
                                                format!(
                                                    "{} Δ{:.2}%",
                                                    lang.pick([
                                                        "Price",
                                                        "Fiyat",
                                                        "Preis",
                                                        "Prix",
                                                        "Precio",
                                                        "Prezzo",
                                                        "Preço",
                                                        "मूल्य",
                                                        "Цена",
                                                        "قیمت",
                                                    ]),
                                                    cand.price_diff_pct * 100.0
                                                )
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
                    let save_lbl = lang.pick([
                        "Save Matches",
                        "Eşleşmeleri Kaydet",
                        "Zuordnungen speichern",
                        "Enregistrer les paires",
                        "Guardar pares",
                        "Salva abbinamenti",
                        "Salvar pares",
                        "मिलान सहेजें",
                        "Сохранить связи",
                        "میچز محفوظ کریں",
                    ]);
                    if ui
                        .add_enabled(
                            !self.pair_match_ui.candidates.is_empty(),
                            egui::Button::new(save_lbl),
                        )
                        .clicked()
                    {
                        do_save = true;
                    }
                    let close_lbl = lang.pick([
                        "Close",
                        "Kapat",
                        "Schließen",
                        "Fermer",
                        "Cerrar",
                        "Chiudi",
                        "Fechar",
                        "बंद करें",
                        "Закрыть",
                        "بند کریں",
                    ]);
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
            self.pair_match_ui.progress_text = Some(
                lang.pick([
                    "Scanning quotes...",
                    "Fiyatlar taranıyor...",
                    "Kurse werden geprüft...",
                    "Analyse des cours...",
                    "Escaneando cotizaciones...",
                    "Scansione quotazioni...",
                    "Analisando cotações...",
                    "भाव स्कैन हो रहे हैं...",
                    "Сканирование котировок...",
                    "قیمتیں اسکین ہو رہی ہیں...",
                ])
                .into(),
            );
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
            self.worker.send(&crate::protocol::DriverCommand::ReloadPairMatches);
            self.pair_match_ui.saved_notice = Some(
                lang.pick([
                    "Saved matches to pair_matches.json.",
                    "Eşleşmeler pair_matches.json dosyasına kaydedildi.",
                    "Zuordnungen in pair_matches.json gespeichert.",
                    "Paires enregistrées dans pair_matches.json.",
                    "Pares guardados en pair_matches.json.",
                    "Abbinamenti salvati in pair_matches.json.",
                    "Pares salvos em pair_matches.json.",
                    "मिलान pair_matches.json में सहेजे गए।",
                    "Связи сохранены в pair_matches.json.",
                    "میچز pair_matches.json میں محفوظ ہو گئے۔",
                ])
                .into(),
            );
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
        let lang = self.language;
        let cancel_lbl = lang.pick([
            "Cancel",
            "İptal",
            "Abbrechen",
            "Annuler",
            "Cancelar",
            "Annulla",
            "Cancelar",
            "रद्द करें",
            "Отмена",
            "منسوخ کریں",
        ]);
        let scanning_lbl = lang.pick([
            "Scanning...",
            "Taranıyor...",
            "Suche...",
            "Analyse...",
            "Escaneando...",
            "Scansione...",
            "Analisando...",
            "स्कैन हो रहा है...",
            "Сканирование...",
            "اسکین جاری ہے...",
        ]);
        let missing = self.symbol_scan_ui.missing_symbol.clone();
        let mut open = self.symbol_scan_ui.open;
        let mut start_scan = false;
        let mut confirm_symbol: Option<String> = None;

        if !self.symbol_scan_ui.confirmed_prompt {
            let title = format!(
                "{}: {missing}",
                lang.pick([
                    "Symbol Not Found",
                    "Sembol Bulunamadı",
                    "Symbol nicht gefunden",
                    "Symbole introuvable",
                    "Símbolo no encontrado",
                    "Simbolo non trovato",
                    "Símbolo não encontrado",
                    "सिंबल नहीं मिला",
                    "Символ не найден",
                    "سمبل نہیں ملا",
                ])
            );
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
                    let msg = lang
                        .pick([
                            "Symbol \"{}\" is not available at this broker.\nWould you like to scan broker symbols and prices to find a matching symbol with a different name?",
                            "\"{}\" sembolü bu brokerda mevcut değil.\nFarklı isimdeki eşleşen sembolü bulmak için broker sembolleri ve fiyatları taransın mı?",
                            "Das Symbol \"{}\" ist bei diesem Broker nicht verfügbar.\nSymbole und Kurse durchsuchen, um ein passendes Symbol mit anderem Namen zu finden?",
                            "Le symbole « {} » n'est pas disponible chez ce courtier.\nAnalyser les symboles et les cours pour trouver un équivalent sous un autre nom ?",
                            "El símbolo \"{}\" no está disponible en este bróker.\n¿Desea escanear los símbolos y precios para encontrar uno equivalente con otro nombre?",
                            "Il simbolo \"{}\" non è disponibile presso questo broker.\nAnalizzare simboli e prezzi per trovarne uno equivalente con un altro nome?",
                            "O símbolo \"{}\" não está disponível nesta corretora.\nDeseja analisar os símbolos e preços para achar um equivalente com outro nome?",
                            "सिंबल \"{}\" इस ब्रोकर पर उपलब्ध नहीं है।\nक्या आप अलग नाम वाला मेल खाता सिंबल खोजने के लिए ब्रोकर के सिंबल और भाव स्कैन करना चाहते हैं?",
                            "Символ \"{}\" недоступен у этого брокера.\nПросканировать символы и цены брокера, чтобы найти соответствующий символ с другим названием?",
                            "سمبل \"{}\" اس بروکر پر دستیاب نہیں ہے۔\nکیا آپ مختلف نام والا مماثل سمبل تلاش کرنے کے لیے بروکر کے سمبلز اور قیمتیں اسکین کرنا چاہتے ہیں؟",
                        ])
                        .replace("{}", &missing);
                    ui.add(egui::Label::new(msg).wrap());
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        let scan_lbl = lang.pick([
                            "Scan Broker",
                            "Broker'ı Tara",
                            "Broker durchsuchen",
                            "Analyser le courtier",
                            "Escanear bróker",
                            "Scansiona broker",
                            "Analisar corretora",
                            "ब्रोकर स्कैन करें",
                            "Сканировать брокера",
                            "بروکر اسکین کریں",
                        ]);
                        if ui.button(RichText::new(scan_lbl).strong()).clicked() {
                            start_scan = true;
                        }
                        if ui.button(cancel_lbl).clicked() {
                            open = false;
                        }
                    });
                });
        } else {
            let title = format!(
                "{} — {missing}",
                lang.pick([
                    "Symbol Match Scan",
                    "Sembol Eşleştirme",
                    "Symbolsuche",
                    "Recherche de correspondance",
                    "Búsqueda de equivalencias",
                    "Ricerca corrispondenze",
                    "Busca de correspondência",
                    "सिंबल मिलान स्कैन",
                    "Поиск соответствия символа",
                    "سمبل میچ اسکین",
                ])
            );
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
                            let ref_lbl = lang.pick([
                                "Reference price",
                                "Referans fiyat",
                                "Referenzpreis",
                                "Prix de référence",
                                "Precio de referencia",
                                "Prezzo di riferimento",
                                "Preço de referência",
                                "संदर्भ मूल्य",
                                "Опорная цена",
                                "حوالہ قیمت",
                            ]);
                            ui.small(format!("{ref_lbl}: {tp:.5}"));
                        } else {
                            ui.small(lang.pick([
                                "Ranked by name/alias & live quote availability",
                                "İsim/fiyat benzerliğine göre taranıyor",
                                "Sortiert nach Name/Alias und verfügbaren Live-Kursen",
                                "Classé par nom/alias et disponibilité des cours",
                                "Ordenado por nombre/alias y cotización disponible",
                                "Ordinato per nome/alias e quotazione disponibile",
                                "Ordenado por nome/alias e cotação disponível",
                                "नाम/उपनाम और लाइव भाव की उपलब्धता के अनुसार क्रमबद्ध",
                                "Упорядочено по названию/псевдониму и наличию котировок",
                                "نام/عرف اور لائیو قیمت کی دستیابی کے لحاظ سے ترتیب",
                            ]));
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let rescan_lbl = if self.symbol_scan_ui.scanning {
                                scanning_lbl
                            } else {
                                lang.pick([
                                    "Rescan",
                                    "Yeniden Tara",
                                    "Erneut suchen",
                                    "Relancer",
                                    "Reescanear",
                                    "Riscansiona",
                                    "Reanalisar",
                                    "फिर स्कैन करें",
                                    "Сканировать снова",
                                    "دوبارہ اسکین کریں",
                                ])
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
                            .hint_text(lang.pick([
                                "Filter symbols...",
                                "Sembol filtrele...",
                                "Symbole filtern...",
                                "Filtrer les symboles...",
                                "Filtrar símbolos...",
                                "Filtra simboli...",
                                "Filtrar símbolos...",
                                "सिंबल फ़िल्टर करें...",
                                "Фильтр символов...",
                                "سمبلز فلٹر کریں...",
                            ]))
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
                                    ui.strong(lang.pick([
                                        "Broker Symbol",
                                        "Broker Sembolü",
                                        "Broker-Symbol",
                                        "Symbole du courtier",
                                        "Símbolo del bróker",
                                        "Simbolo del broker",
                                        "Símbolo da corretora",
                                        "ब्रोकर सिंबल",
                                        "Символ брокера",
                                        "بروکر سمبل",
                                    ]));
                                    ui.strong("Bid");
                                    ui.strong("Ask");
                                    ui.strong(lang.pick([
                                        "Diff / Match",
                                        "Fark / Skor",
                                        "Abw. / Treffer",
                                        "Écart / Score",
                                        "Dif. / Coinc.",
                                        "Diff. / Corrisp.",
                                        "Dif. / Corresp.",
                                        "अंतर / मिलान",
                                        "Разница / Сходство",
                                        "فرق / میچ",
                                    ]));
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
                        let confirm_lbl = lang.pick([
                            "Confirm & Use Symbol",
                            "Onayla ve Sembolü Kullan",
                            "Bestätigen & Symbol nutzen",
                            "Confirmer et utiliser",
                            "Confirmar y usar símbolo",
                            "Conferma e usa simbolo",
                            "Confirmar e usar símbolo",
                            "पुष्टि करें और सिंबल उपयोग करें",
                            "Подтвердить и использовать",
                            "تصدیق کریں اور سمبل استعمال کریں",
                        ]);
                        if ui
                            .add_enabled(chosen.is_some(), egui::Button::new(confirm_lbl))
                            .clicked()
                        {
                            confirm_symbol = chosen;
                        }
                        if ui.button(cancel_lbl).clicked() {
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
