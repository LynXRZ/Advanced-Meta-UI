use std::collections::HashMap;

use chrono::DateTime;
use eframe::egui::{self, Color32, RichText, Stroke};
use serde::{Deserialize, Serialize};

use crate::i18n::{
    alerts_tab_label, deals_tab_label, history_totals, history_totals_masked,
    mail_from_line, mailbox_tab_label, orders_tab_label, rate_col_header,
    trades_tab_label, value_col_header, Language,
};
#[cfg(test)]
use crate::i18n::{trades_account_summary, trades_account_summary_masked};
use crate::indicators::infer_digits;
use crate::protocol::{
    estimate_price_pnl, format_pnl_badge, AccountPayload, CodebaseItem,
    ExposureItem, HistoryDealItem, HistoryOrderItem, NewsItem, OrderItem, PositionItem,
};
use crate::theme::{AppTheme, LineStyle, ThemePalette};

fn parse_inline_stop_input(raw: &str) -> Option<f64> {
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

fn parse_inline_positive_input(raw: &str) -> Option<f64> {
    let v = raw.trim().parse::<f64>().ok()?;
    if v.is_finite() && v > 0.0 {
        Some(v)
    } else {
        None
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ToolboxTab {
    #[serde(alias = "Calendar")]
    Trades,
    Exposure,
    History,
    Mailbox,
    Alerts,
    Notifications,
    Articles,
    Codebase,
    Experts,
    Journal,
}

impl ToolboxTab {
    pub const ALL: [ToolboxTab; 10] = [
        ToolboxTab::Trades,
        ToolboxTab::Exposure,
        ToolboxTab::History,
        ToolboxTab::Mailbox,
        ToolboxTab::Alerts,
        ToolboxTab::Notifications,
        ToolboxTab::Articles,
        ToolboxTab::Codebase,
        ToolboxTab::Experts,
        ToolboxTab::Journal,
    ];

    pub fn label(self, lang: Language) -> &'static str {
        let t = &lang.strings().toolbox;
        match self {
            ToolboxTab::Trades => t.tab_trades,
            ToolboxTab::Exposure => t.tab_exposure,
            ToolboxTab::History => t.tab_history,
            ToolboxTab::Mailbox => t.tab_mailbox,
            ToolboxTab::Alerts => t.tab_alerts,
            ToolboxTab::Notifications => lang.pick([
                "Notifications",
                "Bildirimler",
                "Benachrichtigungen",
                "Notifications",
                "Notificaciones",
                "Notifiche",
                "Notificações",
                "सूचनाएँ",
                "Уведомления",
                "اطلاعات",
            ]),
            ToolboxTab::Articles => t.tab_articles,
            ToolboxTab::Codebase => t.tab_codebase,
            ToolboxTab::Experts => t.tab_experts,
            ToolboxTab::Journal => t.tab_journal,
        }
    }
}

/// Price alarms fire when either Ask or Bid meets the target. Aliases load configs saved
/// with the old Bid-only / Ask-only options.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AlertCondition {
    #[serde(alias = "BidGte", alias = "AskGte")]
    AskOrBidGte,
    #[serde(alias = "BidLte", alias = "AskLte")]
    AskOrBidLte,
    /// Removed spread trigger: its value is not a price, so it never fires and is never drawn.
    #[serde(alias = "SpreadGte")]
    SpreadRetired,
    /// No quote yet to take a direction from; decided by the first one that arrives.
    Pending,
}

impl AlertCondition {
    /// Direction from where the target sits relative to the current Bid (the charted price).
    pub fn for_price(price: f64, bid: Option<f64>) -> Self {
        match bid.filter(|b| b.is_finite() && *b > 0.0) {
            Some(bid) if price < bid => AlertCondition::AskOrBidLte,
            Some(_) => AlertCondition::AskOrBidGte,
            None => AlertCondition::Pending,
        }
    }

    pub fn label(self, lang: Language) -> &'static str {
        lang.pick(match self {
            AlertCondition::AskOrBidGte | AlertCondition::AskOrBidLte | AlertCondition::Pending => {
                [
                    "Crosses",
                    "Kesişim",
                    "Kreuzt",
                    "Croise",
                    "Cruza",
                    "Incrocia",
                    "Cruza",
                    "पार करे",
                    "Пересечение",
                    "عبور کرے",
                ]
            }
            AlertCondition::SpreadRetired => [
                "Spread (removed)",
                "Spread (kaldırıldı)",
                "Spread (entfernt)",
                "Spread (supprimé)",
                "Spread (eliminado)",
                "Spread (rimosso)",
                "Spread (removido)",
                "स्प्रेड (हटाया गया)",
                "Спред (удалено)",
                "اسپریڈ (ہٹا دیا گیا)",
            ],
        })
    }

    pub fn is_hit(self, bid: f64, ask: f64, value: f64) -> bool {
        match self {
            AlertCondition::AskOrBidGte => bid >= value || ask >= value,
            AlertCondition::AskOrBidLte => bid <= value || ask <= value,
            AlertCondition::SpreadRetired | AlertCondition::Pending => false,
        }
    }
}

/// How alarms look on the chart. `None` style/color follows the theme.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AlarmDisplay {
    pub show_line: bool,
    pub line_style: Option<LineStyle>,
    pub line_color: Option<[u8; 4]>,
    pub line_width: f32,
    pub hide_triggered: bool,
}

impl Default for AlarmDisplay {
    fn default() -> Self {
        Self {
            show_line: false,
            line_style: None,
            line_color: None,
            line_width: 1.1,
            hide_triggered: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum AlarmRepeatMode {
    #[default]
    Once,
    EveryMinutes(u32),
    Constant,
}

fn default_alarm_priority() -> u8 {
    2
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PriceAlert {
    pub id: u64,
    pub symbol: String,
    pub condition: AlertCondition,
    pub value: f64,
    pub note: String,
    pub enabled: bool,
    pub hits: u32,
    pub last_triggered: String,
    #[serde(default = "default_alarm_priority")]
    pub priority: u8,
    #[serde(default)]
    pub sound: crate::sound::AlarmSoundKind,
    #[serde(default)]
    pub repeat_mode: AlarmRepeatMode,
    #[serde(default)]
    pub repeat_times: u32,
    #[serde(default = "default_true")]
    pub focus_chart: bool,
}

fn default_true() -> bool {
    true
}

impl Default for PriceAlert {
    fn default() -> Self {
        Self {
            id: 0,
            symbol: String::new(),
            condition: AlertCondition::Pending,
            value: 0.0,
            note: String::new(),
            enabled: true,
            hits: 0,
            last_triggered: String::new(),
            priority: 2,
            sound: crate::sound::AlarmSoundKind::Chime,
            repeat_mode: AlarmRepeatMode::Once,
            repeat_times: 1,
            focus_chart: true,
        }
    }
}

impl PriceAlert {
    /// (Re-)arms the alarm, taking its direction from the current Bid.
    pub fn arm(&mut self, bid: Option<f64>) {
        self.enabled = true;
        if self.condition != AlertCondition::SpreadRetired {
            self.condition = AlertCondition::for_price(self.value, bid);
        }
    }

    /// Feeds a live quote to the alarm; true when it fires (which disarms it).
    pub fn on_quote(&mut self, bid: f64, ask: f64) -> bool {
        if !self.enabled {
            return false;
        }
        if self.condition == AlertCondition::Pending {
            self.condition = AlertCondition::for_price(self.value, Some(bid));
        }
        let hit = self.condition.is_hit(bid, ask, self.value);
        if hit {
            self.enabled = false;
            self.hits += 1;
        }
        hit
    }

    pub fn visible_on_chart(&self, symbol: &str, hide_triggered: bool) -> bool {
        // Re-arming sets `enabled`, which brings a hidden alarm back.
        let triggered = !self.enabled && self.hits > 0;
        self.symbol.eq_ignore_ascii_case(symbol)
            && self.condition != AlertCondition::SpreadRetired
            && self.value > 0.0
            && !(hide_triggered && triggered)
    }
}

#[derive(Debug, Clone)]
pub struct MailboxMessage {
    pub id: u64,
    pub time: String,
    pub from: String,
    pub subject: String,
    pub body: String,
    pub unread: bool,
}

#[derive(Debug, Clone)]
pub struct LogEntry {
    pub time: String,
    pub source: String,
    pub message: String,
    pub is_error: bool,
    pub is_ok: bool,
}

pub enum ToolboxAction {
    SelectSymbol(String),
    ClosePosition(u64),
    PartialClosePosition { ticket: u64, volume: f64 },
    ModifyPosition { ticket: u64, sl: f64, tp: f64 },
    ModifyOrder { ticket: u64, price: f64, sl: f64, tp: f64 },
    CancelOrder(u64),
    ChangeHistoryDays(u32),
    #[allow(dead_code)]
    RefreshNews,
    RefreshCodebase,
    RefreshLogs,
    AddAlert {
        symbol: String,
        value: f64,
        note: String,
    },
    ToggleAlert(u64),
    MoveAlert { id: u64, value: f64 },
    DeleteAlert(u64),
    MarkMailRead(u64),
    ClearMailbox,
    MarkAllNotificationsRead,
    ClearNotifications,
    OpenSymbolChart(String),
}

pub struct ToolboxUiState {
    pub active_tab: ToolboxTab,
    pub editing_ticket: Option<u64>,
    pub edit_price: String,
    pub edit_sl: String,
    pub edit_tp: String,
    pub partial_close_ticket: Option<u64>,
    pub partial_close_vol: String,
    pub history_show_orders: bool,
    pub selected_mail_id: Option<u64>,
    pub alert_symbol: String,
    pub alert_value: String,
    pub alert_note: String,
    pub alert_priority: u8,
    pub alert_sound: crate::sound::AlarmSoundKind,
    pub alert_repeat_mode: AlarmRepeatMode,
    pub alert_repeat_minutes: u32,
    pub alert_repeat_times: u32,
    pub alert_focus_chart: bool,
    pub article_filter: String,
    pub codebase_category: String,
    pub codebase_filter: String,
    pub log_filter: String,
    pub col_widths: HashMap<String, Vec<f32>>,
}

impl Default for ToolboxUiState {
    fn default() -> Self {
        Self {
            active_tab: ToolboxTab::Trades,
            editing_ticket: None,
            edit_price: String::new(),
            edit_sl: String::new(),
            edit_tp: String::new(),
            partial_close_ticket: None,
            partial_close_vol: String::new(),
            history_show_orders: false,
            selected_mail_id: None,
            alert_symbol: "EURUSD".into(),
            alert_value: String::new(),
            alert_note: String::new(),
            alert_priority: 2,
            alert_sound: crate::sound::AlarmSoundKind::Chime,
            alert_repeat_mode: AlarmRepeatMode::Once,
            alert_repeat_minutes: 5,
            alert_repeat_times: 1,
            alert_focus_chart: true,
            article_filter: String::new(),
            codebase_category: "ALL".into(),
            codebase_filter: String::new(),
            log_filter: String::new(),
            col_widths: HashMap::new(),
        }
    }
}

pub struct ToolboxData<'a> {
    pub account: Option<&'a AccountPayload>,
    pub positions: &'a [PositionItem],
    pub orders: &'a [OrderItem],
    pub exposure: &'a [ExposureItem],
    pub history_deals: &'a [HistoryDealItem],
    pub history_orders: &'a [HistoryOrderItem],
    pub history_days: u32,
    pub history_loading: bool,
    #[allow(dead_code)]
    pub news: &'a [NewsItem],
    #[allow(dead_code)]
    pub news_error: &'a str,
    #[allow(dead_code)]
    pub news_loading: bool,
    pub mailbox: &'a [MailboxMessage],
    pub alerts: &'a [PriceAlert],
    pub notifications: &'a [crate::app::notifications::AppNotification],
    pub symbols: &'a [String],
    pub codebase: &'a [CodebaseItem],
    pub experts_logs: &'a [crate::protocol::TerminalLogLine],
    pub journal_logs: &'a [crate::protocol::TerminalLogLine],
    pub app_logs: &'a [LogEntry],
    pub hide_sensitive_info: bool,
    pub server_offset: i64,
    pub lang: Language,
}

fn fmt_unix_local(ts: i64, server_offset: i64) -> String {
    let utc_ts = ts - server_offset;
    crate::config::ts_in_app_tz(utc_ts)
        .map(|dt| dt.format("%m-%d %H:%M:%S").to_string())
        .or_else(|| {
            DateTime::from_timestamp(utc_ts, 0).map(|dt| dt.format("%m-%d %H:%M:%S").to_string())
        })
        .unwrap_or_else(|| "—".into())
}

const ARTICLES_EN: [(&str, &str, &str, &str); 6] = [
    (
        "Python IPC",
        "MetaTrader 5 Python Integration Reference",
        "Official MetaQuotes Python IPC docs (initialize, copy_rates, order_send, history_deals_get).",
        "https://www.mql5.com/en/docs/python_metatrader5",
    ),
    (
        "Execution",
        "MQL5 Trade Functions & CTrade Standard Library",
        "Order filling modes (FOK, IOC, RETURN), stops validation, and position modification rules.",
        "https://www.mql5.com/en/docs/standardlibrary/tradeclasses/ctrade",
    ),
    (
        "Architecture",
        "Developing Multi-Currency Trading Systems",
        "Symbol synchronization, CopyRates indexing, and spread/margin calculation across assets.",
        "https://www.mql5.com/en/articles",
    ),
    (
        "Risk",
        "Risk Management & Position Sizing Models",
        "Computing pip value, tick_value, contract size, and fixed-fractional lot sizing.",
        "https://www.mql5.com/en/articles/2555",
    ),
    (
        "CodeBase",
        "MQL5 Code Base — Free Indicators & Utilities",
        "Community-contributed indicators, Expert Advisors, and utility scripts for MT5.",
        "https://www.mql5.com/en/code/mt5",
    ),
    (
        "Testing",
        "Strategy Tester & Walk-Forward Optimization",
        "Tick-level modeling modes, forward testing, and custom optimization criteria in MT5.",
        "https://www.mql5.com/en/docs/runtime/testing",
    ),
];

const ARTICLES_TR: [(&str, &str, &str, &str); 6] = [
    (
        "Python IPC",
        "MetaTrader 5 Python Entegrasyon Referansı",
        "Resmi MetaQuotes Python IPC belgeleri (initialize, copy_rates, order_send, history_deals_get).",
        "https://www.mql5.com/en/docs/python_metatrader5",
    ),
    (
        "Emir Yürütme",
        "MQL5 Ticaret Fonksiyonları ve CTrade Standart Kütüphanesi",
        "Emir doldurma modları (FOK, IOC, RETURN), stop doğrulaması ve pozisyon değiştirme kuralları.",
        "https://www.mql5.com/en/docs/standardlibrary/tradeclasses/ctrade",
    ),
    (
        "Mimari",
        "Çok Para Birimli Ticaret Sistemleri Geliştirme",
        "Sembol senkronizasyonu, CopyRates indeksleme ve varlıklar arası spread/teminat hesaplama.",
        "https://www.mql5.com/en/articles",
    ),
    (
        "Risk",
        "Risk Yönetimi ve Pozisyon Büyüklüğü Modelleri",
        "Pip değeri, tick_value, kontrat büyüklüğü ve sabit-oranlı lot hesaplama.",
        "https://www.mql5.com/en/articles/2555",
    ),
    (
        "Kod Tabanı",
        "MQL5 Kod Tabanı — Ücretsiz Göstergeler ve Araçlar",
        "Topluluk tarafından paylaşılan göstergeler, Uzman Danışmanlar ve MT5 için yardımcı betikler.",
        "https://www.mql5.com/en/code/mt5",
    ),
    (
        "Test",
        "Strateji Sınayıcı ve İleriye Dönük Optimizasyon",
        "Tik seviyesinde modelleme modları, ileriye dönük test ve MT5'te özel optimizasyon kriterleri.",
        "https://www.mql5.com/en/docs/runtime/testing",
    ),
];

/// Same articles and links as `ARTICLES_EN`, with (category, title, summary) replaced.
const fn localized_articles(
    text: [(&'static str, &'static str, &'static str); 6],
) -> [(&'static str, &'static str, &'static str, &'static str); 6] {
    let mut out = ARTICLES_EN;
    let mut i = 0;
    while i < 6 {
        (out[i].0, out[i].1, out[i].2) = text[i];
        i += 1;
    }
    out
}

const ARTICLES_DE: [(&str, &str, &str, &str); 6] = localized_articles([
    ("Python IPC", "Referenz zur Python-Integration von MetaTrader 5", "Offizielle MetaQuotes-Dokumentation zur Python-IPC (initialize, copy_rates, order_send, history_deals_get)."),
    ("Ausführung", "MQL5-Handelsfunktionen & CTrade-Standardbibliothek", "Ausführungsarten (FOK, IOC, RETURN), Prüfung von Stops und Regeln zur Positionsänderung."),
    ("Architektur", "Entwicklung von Multiwährungs-Handelssystemen", "Symbolsynchronisierung, CopyRates-Indizierung und Spread-/Marginberechnung über mehrere Instrumente."),
    ("Risiko", "Risikomanagement & Modelle zur Positionsgröße", "Berechnung von Pip-Wert, tick_value, Kontraktgröße und Lotgröße mit festem Risikoanteil."),
    ("CodeBase", "MQL5 Code Base — Kostenlose Indikatoren & Hilfsmittel", "Indikatoren, Expert Advisors und Skripte für MT5 aus der Community."),
    ("Test", "Strategietester & Walk-Forward-Optimierung", "Modellierung auf Tick-Ebene, Forward-Tests und eigene Optimierungskriterien in MT5."),
]);

const ARTICLES_FR: [(&str, &str, &str, &str); 6] = localized_articles([
    ("Python IPC", "Référence d'intégration Python de MetaTrader 5", "Documentation officielle MetaQuotes sur l'IPC Python (initialize, copy_rates, order_send, history_deals_get)."),
    ("Exécution", "Fonctions de trading MQL5 et bibliothèque standard CTrade", "Modes d'exécution (FOK, IOC, RETURN), validation des stops et règles de modification des positions."),
    ("Architecture", "Développer des systèmes de trading multidevises", "Synchronisation des symboles, indexation CopyRates et calcul du spread et de la marge entre actifs."),
    ("Risque", "Gestion du risque et modèles de taille de position", "Calcul de la valeur du pip, de tick_value, de la taille du contrat et du lot à fraction fixe."),
    ("CodeBase", "MQL5 Code Base — Indicateurs et utilitaires gratuits", "Indicateurs, Expert Advisors et scripts pour MT5 proposés par la communauté."),
    ("Tests", "Testeur de stratégie et optimisation walk-forward", "Modes de modélisation au tick, tests forward et critères d'optimisation personnalisés dans MT5."),
]);

const ARTICLES_ES: [(&str, &str, &str, &str); 6] = localized_articles([
    ("Python IPC", "Referencia de integración de MetaTrader 5 con Python", "Documentación oficial de MetaQuotes sobre Python IPC (initialize, copy_rates, order_send, history_deals_get)."),
    ("Ejecución", "Funciones de trading MQL5 y biblioteca estándar CTrade", "Modos de ejecución (FOK, IOC, RETURN), validación de stops y reglas de modificación de posiciones."),
    ("Arquitectura", "Desarrollo de sistemas de trading multidivisa", "Sincronización de símbolos, indexación de CopyRates y cálculo de spread y margen entre activos."),
    ("Riesgo", "Gestión del riesgo y modelos de tamaño de posición", "Cálculo del valor del pip, tick_value, tamaño del contrato y lote de fracción fija."),
    ("CodeBase", "MQL5 Code Base — Indicadores y utilidades gratuitos", "Indicadores, asesores expertos y scripts para MT5 aportados por la comunidad."),
    ("Pruebas", "Probador de estrategias y optimización walk-forward", "Modos de modelado por ticks, pruebas forward y criterios de optimización propios en MT5."),
]);

const ARTICLES_IT: [(&str, &str, &str, &str); 6] = localized_articles([
    ("Python IPC", "Riferimento per l'integrazione Python di MetaTrader 5", "Documentazione ufficiale MetaQuotes su Python IPC (initialize, copy_rates, order_send, history_deals_get)."),
    ("Esecuzione", "Funzioni di trading MQL5 e libreria standard CTrade", "Modalità di esecuzione (FOK, IOC, RETURN), validazione degli stop e regole di modifica delle posizioni."),
    ("Architettura", "Sviluppo di sistemi di trading multivaluta", "Sincronizzazione dei simboli, indicizzazione CopyRates e calcolo di spread e margine tra asset."),
    ("Rischio", "Gestione del rischio e modelli di dimensionamento", "Calcolo del valore del pip, tick_value, dimensione del contratto e lotto a frazione fissa."),
    ("CodeBase", "MQL5 Code Base — Indicatori e utilità gratuiti", "Indicatori, Expert Advisor e script per MT5 creati dalla community."),
    ("Test", "Tester di strategia e ottimizzazione walk-forward", "Modalità di modellazione a livello di tick, test forward e criteri di ottimizzazione personalizzati in MT5."),
]);

const ARTICLES_PT: [(&str, &str, &str, &str); 6] = localized_articles([
    ("Python IPC", "Referência de integração do MetaTrader 5 com Python", "Documentação oficial da MetaQuotes sobre Python IPC (initialize, copy_rates, order_send, history_deals_get)."),
    ("Execução", "Funções de negociação MQL5 e biblioteca padrão CTrade", "Modos de execução (FOK, IOC, RETURN), validação de stops e regras de modificação de posições."),
    ("Arquitetura", "Desenvolvimento de sistemas de negociação multimoeda", "Sincronização de símbolos, indexação com CopyRates e cálculo de spread e margem entre ativos."),
    ("Risco", "Gestão de risco e modelos de tamanho de posição", "Cálculo do valor do pip, tick_value, tamanho do contrato e lote de fração fixa."),
    ("CodeBase", "MQL5 Code Base — Indicadores e utilitários gratuitos", "Indicadores, Expert Advisors e scripts para MT5 criados pela comunidade."),
    ("Testes", "Testador de estratégia e otimização walk-forward", "Modos de modelagem por tick, testes forward e critérios de otimização personalizados no MT5."),
]);

const ARTICLES_HI: [(&str, &str, &str, &str); 6] = localized_articles([
    ("Python IPC", "MetaTrader 5 Python इंटीग्रेशन संदर्भ", "MetaQuotes का आधिकारिक Python IPC दस्तावेज़ (initialize, copy_rates, order_send, history_deals_get)।"),
    ("निष्पादन", "MQL5 ट्रेड फ़ंक्शन और CTrade मानक लाइब्रेरी", "ऑर्डर फ़िलिंग मोड (FOK, IOC, RETURN), स्टॉप सत्यापन और पोज़िशन बदलने के नियम।"),
    ("आर्किटेक्चर", "मल्टी-करेंसी ट्रेडिंग सिस्टम का विकास", "सिंबल सिंक्रनाइज़ेशन, CopyRates इंडेक्सिंग और विभिन्न एसेट में स्प्रेड/मार्जिन की गणना।"),
    ("जोखिम", "जोखिम प्रबंधन और पोज़िशन साइज़िंग मॉडल", "पिप मूल्य, tick_value, कॉन्ट्रैक्ट आकार और निश्चित-अनुपात लॉट की गणना।"),
    ("CodeBase", "MQL5 Code Base — मुफ़्त इंडिकेटर और यूटिलिटी", "MT5 के लिए समुदाय द्वारा साझा किए गए इंडिकेटर, Expert Advisor और यूटिलिटी स्क्रिप्ट।"),
    ("परीक्षण", "स्ट्रैटेजी टेस्टर और वॉक-फ़ॉरवर्ड ऑप्टिमाइज़ेशन", "MT5 में टिक-स्तरीय मॉडलिंग मोड, फ़ॉरवर्ड टेस्टिंग और कस्टम ऑप्टिमाइज़ेशन मानदंड।"),
]);

const ARTICLES_RU: [(&str, &str, &str, &str); 6] = localized_articles([
    ("Python IPC", "Справочник по интеграции MetaTrader 5 с Python", "Официальная документация MetaQuotes по Python IPC (initialize, copy_rates, order_send, history_deals_get)."),
    ("Исполнение", "Торговые функции MQL5 и стандартная библиотека CTrade", "Режимы заполнения ордеров (FOK, IOC, RETURN), проверка стопов и правила изменения позиций."),
    ("Архитектура", "Разработка мультивалютных торговых систем", "Синхронизация символов, индексация CopyRates и расчёт спреда и маржи по разным активам."),
    ("Риск", "Управление риском и модели расчёта размера позиции", "Расчёт стоимости пункта, tick_value, размера контракта и лота с фиксированной долей риска."),
    ("CodeBase", "MQL5 Code Base — бесплатные индикаторы и утилиты", "Индикаторы, советники и вспомогательные скрипты для MT5 от сообщества."),
    ("Тестирование", "Тестер стратегий и форвардная оптимизация", "Режимы моделирования по тикам, форвард-тестирование и пользовательские критерии оптимизации в MT5."),
]);

const ARTICLES_UR: [(&str, &str, &str, &str); 6] = localized_articles([
    ("Python IPC", "MetaTrader 5 Python انٹیگریشن کا حوالہ", "MetaQuotes کی باضابطہ Python IPC دستاویزات (initialize, copy_rates, order_send, history_deals_get)۔"),
    ("عمل درآمد", "MQL5 ٹریڈ فنکشنز اور CTrade معیاری لائبریری", "آرڈر فلنگ موڈز (FOK, IOC, RETURN)، اسٹاپس کی توثیق اور پوزیشن تبدیل کرنے کے اصول۔"),
    ("آرکیٹیکچر", "ملٹی کرنسی ٹریڈنگ سسٹمز کی تیاری", "سمبلز کی ہم آہنگی، CopyRates انڈیکسنگ اور مختلف اثاثوں میں اسپریڈ/مارجن کا حساب۔"),
    ("رسک", "رسک مینجمنٹ اور پوزیشن سائزنگ ماڈلز", "پِپ ویلیو، tick_value، کنٹریکٹ سائز اور مقررہ تناسب والے لاٹ کا حساب۔"),
    ("CodeBase", "MQL5 Code Base — مفت انڈیکیٹرز اور یوٹیلیٹیز", "کمیونٹی کے فراہم کردہ انڈیکیٹرز، Expert Advisors اور MT5 کے لیے یوٹیلیٹی اسکرپٹس۔"),
    ("ٹیسٹنگ", "اسٹریٹجی ٹیسٹر اور واک فارورڈ آپٹیمائزیشن", "MT5 میں ٹک سطح کے ماڈلنگ موڈز، فارورڈ ٹیسٹنگ اور آپٹیمائزیشن کے حسب ضرورت معیارات۔"),
]);

fn articles_for(lang: Language) -> [(&'static str, &'static str, &'static str, &'static str); 6] {
    match lang {
        Language::English => ARTICLES_EN,
        Language::Turkish => ARTICLES_TR,
        Language::German => ARTICLES_DE,
        Language::French => ARTICLES_FR,
        Language::Spanish => ARTICLES_ES,
        Language::Italian => ARTICLES_IT,
        Language::Portuguese => ARTICLES_PT,
        Language::Hindi => ARTICLES_HI,
        Language::Russian => ARTICLES_RU,
        Language::Urdu => ARTICLES_UR,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolboxPanelAction {
    None,
    ToggleMinimize,
    Hide,
}

/// Compact pill toggle switch used for alarm active/passive state.
pub fn alarm_pill_toggle(
    ui: &mut egui::Ui,
    on: bool,
    ok_fg: Color32,
    muted_fg: Color32,
) -> egui::Response {
    let desired_size = egui::vec2(28.0, 15.0);
    let (rect, resp) = ui.allocate_exact_size(desired_size, egui::Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let anim = ui.ctx().animate_bool_responsive(resp.id, on);
    let radius = rect.height() * 0.5;
    let visuals = ui.visuals();
    let track_bg = if on {
        ok_fg
    } else if resp.hovered() {
        visuals.widgets.hovered.bg_fill
    } else {
        visuals.widgets.inactive.bg_fill
    };
    let border_col = if on {
        ok_fg
    } else if resp.hovered() {
        visuals.selection.stroke.color
    } else {
        muted_fg
    };
    ui.painter().rect(
        rect,
        egui::CornerRadius::same(radius.round() as u8),
        track_bg,
        egui::Stroke::new(1.1, border_col),
        egui::StrokeKind::Inside,
    );
    let knob_r = radius - 2.5;
    let knob_x = egui::lerp((rect.left() + radius)..=(rect.right() - radius), anim);
    ui.painter().circle_filled(
        egui::pos2(knob_x, rect.center().y),
        knob_r,
        Color32::WHITE,
    );
    resp
}

pub fn render_toolbox(
    ui: &mut egui::Ui,
    state: &mut ToolboxUiState,
    data: ToolboxData<'_>,
    on_tab_change: &mut Option<ToolboxTab>,
    minimized: bool,
) -> (Vec<ToolboxAction>, ToolboxPanelAction) {
    let mut actions = Vec::new();
    let mut panel_action = ToolboxPanelAction::None;
    let unread_mail = data.mailbox.iter().filter(|m| m.unread).count();
    let armed_alerts = data.alerts.iter().filter(|a| a.enabled).count();
    let lang = data.lang;
    let t = &lang.strings().toolbox;

    egui::Sides::new().shrink_left().show(
        ui,
        |ui| {
            ui.style_mut().interaction.selectable_labels = false;
            ui.horizontal_wrapped(|ui| {
                for tab in ToolboxTab::ALL {
                    let mut label = tab.label(lang).to_string();
                    if tab == ToolboxTab::Trades {
                        label = trades_tab_label(lang, data.positions.len() + data.orders.len());
                    } else if tab == ToolboxTab::Mailbox && unread_mail > 0 {
                        label = mailbox_tab_label(lang, unread_mail);
                    } else if tab == ToolboxTab::Alerts && armed_alerts > 0 {
                        label = alerts_tab_label(lang, armed_alerts);
                    } else if tab == ToolboxTab::Notifications {
                        let unread_notif = data.notifications.iter().filter(|n| !n.read).count();
                        if unread_notif > 0 {
                            label = format!("{} ({unread_notif})", tab.label(lang));
                        }
                    }
                    let selected = !minimized && state.active_tab == tab;
                    if ui
                        .selectable_label(selected, label)
                        .on_hover_cursor(egui::CursorIcon::Default)
                        .clicked()
                    {
                        state.active_tab = tab;
                        *on_tab_change = Some(tab);
                    }
                }
            });
        },
        |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let tint = ui.visuals().text_color();
            let (min_icon, min_tip) = if minimized {
                (crate::ui_icons::UiIcon::ArrowUp, t.expand_panel_hover)
            } else {
                (crate::ui_icons::UiIcon::ArrowDown, t.minimize_panel_hover)
            };
            if crate::ui_icons::small_icon_button(ui, min_icon, 11.0, tint)
                .on_hover_text(min_tip)
                .clicked()
            {
                panel_action = ToolboxPanelAction::ToggleMinimize;
            }
            if crate::ui_icons::small_icon_button(ui, crate::ui_icons::UiIcon::Close, 11.0, tint)
                .on_hover_text(t.close_panel_hover)
                .clicked()
            {
                panel_action = ToolboxPanelAction::Hide;
            }
        },
    );

    if minimized {
        return (actions, panel_action);
    }

    ui.separator();

    let experts_log_title = t.experts_log_title;
    let journal_log_title = t.journal_log_title;
    match state.active_tab {
        ToolboxTab::Trades => render_trades(ui, state, &data, &mut actions),
        ToolboxTab::Exposure => render_exposure(ui, state, &data),
        ToolboxTab::History => render_history(ui, state, &data, &mut actions),
        ToolboxTab::Mailbox => render_mailbox(ui, state, &data, &mut actions),
        ToolboxTab::Alerts => render_alerts(ui, state, &data, &mut actions),
        ToolboxTab::Notifications => render_notifications_tab(ui, &data, &mut actions, lang),
        ToolboxTab::Articles => render_articles(ui, state, lang),
        ToolboxTab::Codebase => render_codebase(ui, state, &data, &mut actions),
        ToolboxTab::Experts => render_logs(ui, state, experts_log_title, data.experts_logs, &[], &mut actions, lang),
        ToolboxTab::Journal => render_logs(ui, state, journal_log_title, data.journal_logs, data.app_logs, &mut actions, lang),
    }

    (actions, panel_action)
}

struct TableCol<'a> {
    title: &'a str,
    default_w: f32,
    min_w: f32,
}

fn table_palette(ui: &egui::Ui) -> ThemePalette {
    ThemePalette::for_theme(if ui.visuals().dark_mode {
        AppTheme::Dark
    } else {
        AppTheme::Light
    })
}

fn render_bordered_table(
    ui: &mut egui::Ui,
    col_widths_map: &mut HashMap<String, Vec<f32>>,
    table_id: &str,
    cols: &[TableCol<'_>],
    row_count: usize,
    empty_msg: Option<&str>,
    bottom_reserve: f32,
    mut render_cell: impl FnMut(&mut egui::Ui, usize, usize),
) {
    let widths = col_widths_map
        .entry(table_id.to_string())
        .or_insert_with(|| cols.iter().map(|c| c.default_w).collect());
    if widths.len() != cols.len() {
        *widths = cols.iter().map(|c| c.default_w).collect();
    }
    for (i, c) in cols.iter().enumerate() {
        if !widths[i].is_finite() {
            widths[i] = c.default_w;
        }
        widths[i] = widths[i].clamp(c.min_w, 900.0);
    }

    let pal = table_palette(ui);
    let border_col = Color32::from_rgba_unmultiplied(
        pal.muted_fg.r(),
        pal.muted_fg.g(),
        pal.muted_fg.b(),
        if pal.is_dark { 135 } else { 150 },
    );
    let border_stroke = Stroke::new(1.0, border_col);
    let zebra_fill = ui.visuals().faint_bg_color;
    let header_h = 24.0;
    let scroll_bar_reserve = ui.spacing().scroll.bar_width + ui.spacing().scroll.bar_outer_margin + 4.0;
    let body_h = (ui.available_height() - bottom_reserve - header_h - scroll_bar_reserve).max(28.0);

    egui::ScrollArea::horizontal()
        .id_salt((table_id, "hscroll"))
        .auto_shrink([false, true])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let total_w = widths.iter().sum::<f32>().max(60.0);
            let (header_rect, _) =
                ui.allocate_exact_size(egui::Vec2::new(total_w, header_h), egui::Sense::hover());

            ui.painter().rect_filled(header_rect, 0.0, pal.rail_fill);
            ui.painter()
                .line_segment([header_rect.left_top(), header_rect.right_top()], border_stroke);
            ui.painter().line_segment(
                [
                    egui::Pos2::new(header_rect.min.x, header_rect.max.y - 0.5),
                    egui::Pos2::new(header_rect.max.x, header_rect.max.y - 0.5),
                ],
                border_stroke,
            );
            ui.painter()
                .line_segment([header_rect.left_top(), header_rect.left_bottom()], border_stroke);

            let hdr_clip = ui.clip_rect();
            let mut x = header_rect.min.x;
            for (col_i, col) in cols.iter().enumerate() {
                let w = widths[col_i];
                let cell_rect = egui::Rect::from_min_max(
                    egui::Pos2::new(x, header_rect.min.y),
                    egui::Pos2::new(x + w, header_rect.max.y),
                );
                let inner_rect = cell_rect.shrink2(egui::Vec2::new(6.0, 2.0));
                let cell_clip = hdr_clip.intersect(inner_rect);
                if cell_clip.width() > 2.0 && cell_clip.height() > 1.0 {
                    ui.scope_builder(
                        egui::UiBuilder::new()
                            .max_rect(inner_rect)
                            .id_salt((table_id, "hdr", col_i)),
                        |ui| {
                            ui.set_clip_rect(cell_clip);
                            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                ui.add(egui::Label::new(RichText::new(col.title).strong()).truncate());
                            });
                        },
                    );
                }
                let right_x = cell_rect.max.x;
                ui.painter().line_segment(
                    [
                        egui::Pos2::new(right_x, header_rect.min.y),
                        egui::Pos2::new(right_x, header_rect.max.y),
                    ],
                    border_stroke,
                );
                let split_rect = egui::Rect::from_min_max(
                    egui::Pos2::new(right_x - 4.0, header_rect.min.y),
                    egui::Pos2::new(right_x + 4.0, header_rect.max.y),
                );
                let split_resp = ui.interact(
                    split_rect,
                    ui.scope_id().with((table_id, "col_res", col_i)),
                    egui::Sense::click_and_drag(),
                );
                if split_resp.hovered() || split_resp.dragged() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                    let hcol = if split_resp.dragged() {
                        pal.splitter_drag
                    } else {
                        pal.splitter_hover
                    };
                    ui.painter().line_segment(
                        [
                            egui::Pos2::new(right_x, header_rect.min.y),
                            egui::Pos2::new(right_x, header_rect.max.y),
                        ],
                        Stroke::new(2.0, hcol),
                    );
                }
                if split_resp.dragged() {
                    widths[col_i] =
                        (widths[col_i] + split_resp.drag_delta().x).clamp(col.min_w, 900.0);
                } else if split_resp.double_clicked() {
                    widths[col_i] = col.default_w;
                }
                x += w;
            }

            egui::ScrollArea::vertical()
                .id_salt((table_id, "vscroll"))
                .max_height(body_h)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                if row_count == 0 {
                    if let Some(msg) = empty_msg {
                        let (empty_rect, _) = ui.allocate_exact_size(
                            egui::Vec2::new(total_w, 25.0),
                            egui::Sense::hover(),
                        );
                        ui.painter().line_segment(
                            [empty_rect.left_bottom(), empty_rect.right_bottom()],
                            border_stroke,
                        );
                        ui.painter().line_segment(
                            [empty_rect.left_top(), empty_rect.left_bottom()],
                            border_stroke,
                        );
                        ui.painter().line_segment(
                            [empty_rect.right_top(), empty_rect.right_bottom()],
                            border_stroke,
                        );
                        let inner = empty_rect.shrink2(egui::Vec2::new(8.0, 2.0));
                        ui.scope_builder(
                            egui::UiBuilder::new()
                                .max_rect(inner)
                                .id_salt((table_id, "empty")),
                            |ui| {
                                ui.with_layout(
                                    egui::Layout::left_to_right(egui::Align::Center),
                                    |ui| {
                                        ui.weak(msg);
                                    },
                                );
                            },
                        );
                    }
                    return;
                }

                let row_h = 25.0;
                let parent_clip = ui.clip_rect();
                for row_i in 0..row_count {
                    let (row_rect, _) = ui.allocate_exact_size(
                        egui::Vec2::new(total_w, row_h),
                        egui::Sense::hover(),
                    );
                    if !row_rect.intersects(parent_clip) {
                        continue;
                    }
                    if row_i % 2 == 1 {
                        ui.painter().rect_filled(row_rect, 0.0, zebra_fill);
                    }
                    // Draw the divider above this row *after* any zebra fill so anti-aliasing
                    // on odd rows never paints over the previous row's border.
                    if row_i > 0 {
                        ui.painter().line_segment(
                            [row_rect.left_top(), row_rect.right_top()],
                            border_stroke,
                        );
                    }
                    if row_i + 1 == row_count {
                        ui.painter().line_segment(
                            [
                                egui::Pos2::new(row_rect.min.x, row_rect.max.y - 0.5),
                                egui::Pos2::new(row_rect.max.x, row_rect.max.y - 0.5),
                            ],
                            border_stroke,
                        );
                    }
                    ui.painter().line_segment(
                        [row_rect.left_top(), row_rect.left_bottom()],
                        border_stroke,
                    );

                    let mut rx = row_rect.min.x;
                    for (col_i, &w) in widths.iter().enumerate() {
                        let cell_rect = egui::Rect::from_min_max(
                            egui::Pos2::new(rx, row_rect.min.y),
                            egui::Pos2::new(rx + w, row_rect.max.y),
                        );
                        let inner_rect = cell_rect.shrink2(egui::Vec2::new(6.0, 2.0));
                        let cell_clip = parent_clip.intersect(inner_rect);
                        if cell_clip.width() > 2.0 && cell_clip.height() > 1.0 {
                            ui.scope_builder(
                                egui::UiBuilder::new()
                                    .max_rect(inner_rect)
                                    .id_salt((table_id, "cell", row_i, col_i)),
                                |ui| {
                                    ui.set_clip_rect(cell_clip);
                                    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                                    ui.with_layout(
                                        egui::Layout::left_to_right(egui::Align::Center),
                                        |ui| {
                                            render_cell(ui, row_i, col_i);
                                        },
                                    );
                                },
                            );
                        }
                        ui.painter().line_segment(
                            [
                                egui::Pos2::new(cell_rect.max.x, row_rect.min.y),
                                egui::Pos2::new(cell_rect.max.x, row_rect.max.y),
                            ],
                            border_stroke,
                        );
                        rx += w;
                    }
                }
            });
        });
}

fn render_trades(
    ui: &mut egui::Ui,
    state: &mut ToolboxUiState,
    data: &ToolboxData<'_>,
    actions: &mut Vec<ToolboxAction>,
) {
    let pal = table_palette(ui);
    let green = pal.ok_fg;
    let red = pal.err_fg;
    let lang = data.lang;
    let t = &lang.strings().toolbox;
    let pos_len = data.positions.len();
    let total_rows = pos_len + data.orders.len();
    let bottom_reserve = if data.account.is_some() { 26.0 } else { 0.0 };

    let cols: [TableCol<'_>; 11] = [
        TableCol { title: t.col_ticket, default_w: 88.0, min_w: 48.0 },
        TableCol { title: t.col_symbol, default_w: 84.0, min_w: 48.0 },
        TableCol { title: t.col_type, default_w: 92.0, min_w: 48.0 },
        TableCol { title: t.col_lots, default_w: 58.0, min_w: 40.0 },
        TableCol { title: t.col_open_price, default_w: 88.0, min_w: 52.0 },
        TableCol { title: t.col_current, default_w: 86.0, min_w: 52.0 },
        TableCol { title: t.col_sl, default_w: 136.0, min_w: 58.0 },
        TableCol { title: t.col_tp, default_w: 136.0, min_w: 58.0 },
        TableCol { title: t.col_swap, default_w: 64.0, min_w: 42.0 },
        TableCol { title: t.col_profit, default_w: 80.0, min_w: 48.0 },
        TableCol { title: t.col_actions, default_w: 170.0, min_w: 76.0 },
    ];

    let editing_ticket = &mut state.editing_ticket;
    let edit_price = &mut state.edit_price;
    let edit_sl = &mut state.edit_sl;
    let edit_tp = &mut state.edit_tp;
    let partial_close_ticket = &mut state.partial_close_ticket;
    let partial_close_vol = &mut state.partial_close_vol;

    render_bordered_table(
        ui,
        &mut state.col_widths,
        "trades_grid",
        &cols,
        total_rows,
        Some(t.trades_empty),
        bottom_reserve,
        |ui, row_i, col_i| {
            if row_i < pos_len {
                let pos = &data.positions[row_i];
                let d = infer_digits(&pos.symbol, None);
                let is_editing = *editing_ticket == Some(pos.ticket);
                match col_i {
                    0 => {
                        ui.monospace(format!("#{}", pos.ticket));
                    }
                    1 => {
                        if ui.link(&pos.symbol).clicked() {
                            actions.push(ToolboxAction::SelectSymbol(pos.symbol.clone()));
                        }
                    }
                    2 => {
                        ui.colored_label(if pos.side == "BUY" { green } else { red }, &pos.side);
                    }
                    3 => {
                        ui.monospace(if data.hide_sensitive_info {
                            "••••".into()
                        } else {
                            format!("{:.2}", pos.volume)
                        });
                    }
                    4 => {
                        ui.monospace(format!("{:.d$}", pos.open_price));
                    }
                    5 => {
                        ui.monospace(format!("{:.d$}", pos.current_price));
                    }
                    6 => {
                        if is_editing {
                            ui.add(egui::TextEdit::singleline(edit_sl).desired_width(ui.available_width().max(24.0)));
                        } else {
                            let pnl = estimate_price_pnl(
                                pos.open_price,
                                pos.sl,
                                pos.side.eq_ignore_ascii_case("BUY"),
                                pos.volume,
                                pos.tick_value,
                                pos.tick_size,
                                Some(pos.current_price),
                                Some(pos.profit),
                            );
                            render_stop_level_cell(
                                ui,
                                pos.sl,
                                d,
                                pnl,
                                data.hide_sensitive_info,
                                green,
                                red,
                            );
                        }
                    }
                    7 => {
                        if is_editing {
                            ui.add(egui::TextEdit::singleline(edit_tp).desired_width(ui.available_width().max(24.0)));
                        } else {
                            let pnl = estimate_price_pnl(
                                pos.open_price,
                                pos.tp,
                                pos.side.eq_ignore_ascii_case("BUY"),
                                pos.volume,
                                pos.tick_value,
                                pos.tick_size,
                                Some(pos.current_price),
                                Some(pos.profit),
                            );
                            render_stop_level_cell(
                                ui,
                                pos.tp,
                                d,
                                pnl,
                                data.hide_sensitive_info,
                                green,
                                red,
                            );
                        }
                    }
                    8 => {
                        ui.monospace(if data.hide_sensitive_info {
                            "••••".into()
                        } else {
                            format!("{:.2}", pos.swap)
                        });
                    }
                    9 => {
                        if data.hide_sensitive_info {
                            ui.monospace("••••");
                        } else {
                            ui.colored_label(
                                if pos.profit >= 0.0 { green } else { red },
                                format!("{:+.2}", pos.profit),
                            );
                        }
                    }
                    10 => {
                        if is_editing {
                            if ui.small_button(t.btn_save).clicked() {
                                if let (Some(sl), Some(tp)) = (
                                    parse_inline_stop_input(edit_sl),
                                    parse_inline_stop_input(edit_tp),
                                ) {
                                    actions.push(ToolboxAction::ModifyPosition {
                                        ticket: pos.ticket,
                                        sl,
                                        tp,
                                    });
                                    *editing_ticket = None;
                                }
                            }
                            if ui.small_button(t.btn_cancel).clicked() {
                                *editing_ticket = None;
                            }
                        } else if *partial_close_ticket == Some(pos.ticket) {
                            let resp = ui.add(
                                egui::TextEdit::singleline(partial_close_vol)
                                    .desired_width(48.0)
                                    .hint_text("Lot"),
                            );
                            let parsed = partial_close_vol
                                .trim()
                                .replace(',', ".")
                                .parse::<f64>()
                                .ok()
                                .filter(|&v| v.is_finite() && v > 0.0 && v <= pos.volume + 1e-9);
                            let submit = (resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)))
                                || ui.add_enabled(parsed.is_some(), egui::Button::new(t.btn_close).small()).clicked();
                            if submit {
                                if let Some(vol) = parsed {
                                    actions.push(ToolboxAction::PartialClosePosition {
                                        ticket: pos.ticket,
                                        volume: vol.min(pos.volume),
                                    });
                                    *partial_close_ticket = None;
                                }
                            }
                            if ui.small_button(t.btn_cancel).clicked() {
                                *partial_close_ticket = None;
                            }
                        } else {
                            if ui.small_button(t.btn_edit).clicked() {
                                *partial_close_ticket = None;
                                *editing_ticket = Some(pos.ticket);
                                *edit_sl = if pos.sl > 0.0 { format!("{:.d$}", pos.sl) } else { "0".into() };
                                *edit_tp = if pos.tp > 0.0 { format!("{:.d$}", pos.tp) } else { "0".into() };
                            }
                            if ui.small_button(t.btn_partial_close).clicked() {
                                *editing_ticket = None;
                                *partial_close_ticket = Some(pos.ticket);
                                *partial_close_vol = format!("{:.2}", (pos.volume * 0.5).max(0.01).min(pos.volume));
                            }
                            if ui.small_button(t.btn_close).clicked() {
                                actions.push(ToolboxAction::ClosePosition(pos.ticket));
                            }
                        }
                    }
                    _ => {}
                }
            } else {
                let ord = &data.orders[row_i - pos_len];
                let d = infer_digits(&ord.symbol, None);
                let is_editing = *editing_ticket == Some(ord.ticket);
                match col_i {
                    0 => {
                        ui.monospace(format!("#{}", ord.ticket));
                    }
                    1 => {
                        if ui.link(&ord.symbol).clicked() {
                            actions.push(ToolboxAction::SelectSymbol(ord.symbol.clone()));
                        }
                    }
                    2 => {
                        ui.label(ord.order_type.replace("ORDER_TYPE_", ""));
                    }
                    3 => {
                        ui.monospace(if data.hide_sensitive_info {
                            "••••".into()
                        } else {
                            format!("{:.2}", ord.volume)
                        });
                    }
                    4 => {
                        if is_editing {
                            ui.add(egui::TextEdit::singleline(edit_price).desired_width(ui.available_width().max(24.0)));
                        } else {
                            ui.monospace(format!("{:.d$}", ord.price));
                        }
                    }
                    5 => {
                        ui.label(t.pending_label);
                    }
                    6 => {
                        if is_editing {
                            ui.add(egui::TextEdit::singleline(edit_sl).desired_width(ui.available_width().max(24.0)));
                        } else {
                            let pnl = estimate_price_pnl(
                                ord.price,
                                ord.sl,
                                ord.order_type.to_uppercase().contains("BUY"),
                                ord.volume,
                                ord.tick_value,
                                ord.tick_size,
                                None,
                                None,
                            );
                            render_stop_level_cell(
                                ui,
                                ord.sl,
                                d,
                                pnl,
                                data.hide_sensitive_info,
                                green,
                                red,
                            );
                        }
                    }
                    7 => {
                        if is_editing {
                            ui.add(egui::TextEdit::singleline(edit_tp).desired_width(ui.available_width().max(24.0)));
                        } else {
                            let pnl = estimate_price_pnl(
                                ord.price,
                                ord.tp,
                                ord.order_type.to_uppercase().contains("BUY"),
                                ord.volume,
                                ord.tick_value,
                                ord.tick_size,
                                None,
                                None,
                            );
                            render_stop_level_cell(
                                ui,
                                ord.tp,
                                d,
                                pnl,
                                data.hide_sensitive_info,
                                green,
                                red,
                            );
                        }
                    }
                    8 | 9 => {
                        ui.label("—");
                    }
                    10 => {
                        if is_editing {
                            if ui.small_button(t.btn_save).clicked() {
                                if let (Some(price), Some(sl), Some(tp)) = (
                                    parse_inline_positive_input(edit_price),
                                    parse_inline_stop_input(edit_sl),
                                    parse_inline_stop_input(edit_tp),
                                ) {
                                    actions.push(ToolboxAction::ModifyOrder {
                                        ticket: ord.ticket,
                                        price,
                                        sl,
                                        tp,
                                    });
                                    *editing_ticket = None;
                                }
                            }
                            if ui.small_button(t.btn_cancel).clicked() {
                                *editing_ticket = None;
                            }
                        } else {
                            if ui.small_button(t.btn_edit).clicked() {
                                *editing_ticket = Some(ord.ticket);
                                *edit_price = format!("{:.d$}", ord.price);
                                *edit_sl = if ord.sl > 0.0 { format!("{:.d$}", ord.sl) } else { "0".into() };
                                *edit_tp = if ord.tp > 0.0 { format!("{:.d$}", ord.tp) } else { "0".into() };
                            }
                            if ui.small_button(t.btn_delete).clicked() {
                                actions.push(ToolboxAction::CancelOrder(ord.ticket));
                            }
                        }
                    }
                    _ => {}
                }
            }
        },
    );
}

fn render_exposure(ui: &mut egui::Ui, state: &mut ToolboxUiState, data: &ToolboxData<'_>) {
    let lang = data.lang;
    let t = &lang.strings().toolbox;
    let curr = data.account.map(|a| a.currency.as_str()).unwrap_or("USD");
    let rate_hdr = rate_col_header(lang, curr);
    let val_hdr = value_col_header(lang, curr);
    let cols = [
        TableCol { title: t.col_asset, default_w: 95.0, min_w: 50.0 },
        TableCol { title: t.col_net_volume, default_w: 120.0, min_w: 60.0 },
        TableCol { title: &rate_hdr, default_w: 115.0, min_w: 60.0 },
        TableCol { title: &val_hdr, default_w: 120.0, min_w: 60.0 },
        TableCol { title: t.col_share_pct, default_w: 165.0, min_w: 70.0 },
    ];
    let pal = table_palette(ui);

    render_bordered_table(
        ui,
        &mut state.col_widths,
        "exposure_grid",
        &cols,
        data.exposure.len(),
        Some(t.exposure_empty),
        0.0,
        |ui, row_i, col_i| {
            let item = &data.exposure[row_i];
            let c = if item.account_value >= 0.0 {
                pal.ok_fg
            } else {
                pal.err_fg
            };
            match col_i {
                0 => {
                    ui.strong(&item.asset);
                }
                1 => {
                    if data.hide_sensitive_info {
                        ui.monospace("••••");
                    } else {
                        ui.colored_label(c, format!("{:.2}", item.volume));
                    }
                }
                2 => {
                    ui.monospace(format!("{:.5}", item.rate));
                }
                3 => {
                    if data.hide_sensitive_info {
                        ui.monospace("••••");
                    } else {
                        ui.colored_label(c, format!("{:.2}", item.account_value));
                    }
                }
                4 => {
                    let (frac, text) = if data.hide_sensitive_info {
                        (0.0, "••••".into())
                    } else {
                        (
                            (item.pct as f32 / 100.0).clamp(0.0, 1.0),
                            format!("{:.1}%", item.pct),
                        )
                    };
                    ui.add(
                        egui::ProgressBar::new(frac)
                            .text(text)
                            .desired_width(ui.available_width().max(24.0)),
                    );
                }
                _ => {}
            }
        },
    );
}

struct HistoryTradeRow {
    time: i64,
    ticket: u64,
    symbol: String,
    deal_type: String,
    entry: String,
    volume: f64,
    price_text: String,
    commission: f64,
    swap: f64,
    profit: f64,
    comment: String,
}

/// Combines MT5 `IN` and closing (`OUT`/`INOUT`/`OUT_BY`) deals sharing a `position_id > 0`
/// into a single trade row, matching MetaTrader's one-line-per-position history view.
fn build_history_trade_rows(deals: &[HistoryDealItem]) -> Vec<HistoryTradeRow> {
    use std::collections::{HashMap, HashSet};

    struct EntryInfo<'a> {
        deal: &'a HistoryDealItem,
        commission: f64,
        swap: f64,
        profit: f64,
    }

    let mut entry_by_pos: HashMap<u64, EntryInfo<'_>> = HashMap::new();
    let mut has_closing: HashSet<u64> = HashSet::new();
    for d in deals {
        if d.position_id == 0 {
            continue;
        }
        if d.entry == "IN" {
            entry_by_pos
                .entry(d.position_id)
                .and_modify(|e| {
                    e.commission += d.commission;
                    e.swap += d.swap;
                    e.profit += d.profit;
                })
                .or_insert(EntryInfo {
                    deal: d,
                    commission: d.commission,
                    swap: d.swap,
                    profit: d.profit,
                });
        } else {
            has_closing.insert(d.position_id);
        }
    }

    let mut rows = Vec::with_capacity(deals.len());
    for d in deals {
        if d.entry == "IN" && d.position_id > 0 && has_closing.contains(&d.position_id) {
            continue;
        }
        if d.entry != "IN" && d.position_id > 0 {
            if let Some(in_info) = entry_by_pos.remove(&d.position_id) {
                let in_d = in_info.deal;
                rows.push(HistoryTradeRow {
                    time: d.time,
                    ticket: d.position_id,
                    symbol: if d.symbol.is_empty() {
                        in_d.symbol.clone()
                    } else {
                        d.symbol.clone()
                    },
                    deal_type: in_d.deal_type.clone(),
                    entry: format!("{} -> {}", in_d.entry, d.entry),
                    volume: d.volume,
                    price_text: format!("{} -> {}", in_d.price, d.price),
                    commission: d.commission + in_info.commission,
                    swap: d.swap + in_info.swap,
                    profit: d.profit + in_info.profit,
                    comment: if d.comment.is_empty() {
                        in_d.comment.clone()
                    } else {
                        d.comment.clone()
                    },
                });
                continue;
            }
        }
        rows.push(HistoryTradeRow {
            time: d.time,
            ticket: if d.position_id > 0 { d.position_id } else { d.ticket },
            symbol: d.symbol.clone(),
            deal_type: d.deal_type.clone(),
            entry: d.entry.clone(),
            volume: d.volume,
            price_text: format!("{}", d.price),
            commission: d.commission,
            swap: d.swap,
            profit: d.profit,
            comment: d.comment.clone(),
        });
    }
    rows
}

fn render_history(
    ui: &mut egui::Ui,
    state: &mut ToolboxUiState,
    data: &ToolboxData<'_>,
    actions: &mut Vec<ToolboxAction>,
) {
    let lang = data.lang;
    let t = &lang.strings().toolbox;
    let trade_rows = build_history_trade_rows(data.history_deals);
    let (profit, comm, swap) = data.history_deals.iter().fold((0.0, 0.0, 0.0), |acc, d| {
        (acc.0 + d.profit, acc.1 + d.commission, acc.2 + d.swap)
    });

    ui.horizontal_wrapped(|ui| {
        if ui.selectable_label(!state.history_show_orders, deals_tab_label(lang, trade_rows.len())).clicked() {
            state.history_show_orders = false;
        }
        if ui.selectable_label(state.history_show_orders, orders_tab_label(lang, data.history_orders.len())).clicked() {
            state.history_show_orders = true;
        }
        ui.separator();
        for (lbl, d) in [(t.today_label, 0), ("7D", 7), ("30D", 30), ("90D", 90)] {
            if ui.selectable_label(data.history_days == d, lbl).clicked() {
                actions.push(ToolboxAction::ChangeHistoryDays(d));
            }
        }
        if ui.button(if data.history_loading { t.loading_label } else { t.refresh_btn }).clicked() {
            actions.push(ToolboxAction::ChangeHistoryDays(data.history_days));
        }
        ui.separator();
        ui.monospace(format_history_totals(
            lang,
            profit,
            comm,
            swap,
            data.hide_sensitive_info,
        ));
    });
    ui.separator();

    let pal = table_palette(ui);
    if !state.history_show_orders {
        let deal_cols: [TableCol<'_>; 11] = [
            TableCol { title: t.col_time, default_w: 118.0, min_w: 60.0 },
            TableCol { title: t.col_ticket, default_w: 84.0, min_w: 48.0 },
            TableCol { title: t.col_symbol, default_w: 82.0, min_w: 48.0 },
            TableCol { title: t.col_type, default_w: 64.0, min_w: 42.0 },
            TableCol { title: t.col_entry, default_w: 72.0, min_w: 42.0 },
            TableCol { title: t.col_lots, default_w: 58.0, min_w: 40.0 },
            TableCol { title: t.col_price, default_w: 132.0, min_w: 64.0 },
            TableCol { title: t.col_comm, default_w: 68.0, min_w: 44.0 },
            TableCol { title: t.col_swap, default_w: 64.0, min_w: 42.0 },
            TableCol { title: t.col_profit, default_w: 78.0, min_w: 48.0 },
            TableCol { title: t.col_comment, default_w: 170.0, min_w: 60.0 },
        ];
        render_bordered_table(
            ui,
            &mut state.col_widths,
            "hist_deals",
            &deal_cols,
            trade_rows.len(),
            Some(t.deals_empty),
            0.0,
            |ui, row_i, col_i| {
                let d = &trade_rows[row_i];
                match col_i {
                    0 => {
                        ui.monospace(fmt_unix_local(d.time, data.server_offset));
                    }
                    1 => {
                        ui.monospace(format!("#{}", d.ticket));
                    }
                    2 => {
                        if !d.symbol.is_empty() && ui.link(&d.symbol).clicked() {
                            actions.push(ToolboxAction::SelectSymbol(d.symbol.clone()));
                        } else if d.symbol.is_empty() {
                            ui.label("—");
                        }
                    }
                    3 => {
                        ui.label(&d.deal_type);
                    }
                    4 => {
                        ui.label(&d.entry);
                    }
                    5 => {
                        ui.monospace(if data.hide_sensitive_info {
                            "••••".into()
                        } else {
                            format!("{:.2}", d.volume)
                        });
                    }
                    6 => {
                        ui.monospace(&d.price_text);
                    }
                    7 => {
                        ui.monospace(if data.hide_sensitive_info {
                            "••••".into()
                        } else {
                            format!("{:.2}", d.commission)
                        });
                    }
                    8 => {
                        ui.monospace(if data.hide_sensitive_info {
                            "••••".into()
                        } else {
                            format!("{:.2}", d.swap)
                        });
                    }
                    9 => {
                        if data.hide_sensitive_info {
                            ui.monospace("••••");
                        } else {
                            let c = if d.profit >= 0.0 { pal.ok_fg } else { pal.err_fg };
                            ui.colored_label(c, format!("{:+.2}", d.profit));
                        }
                    }
                    10 => {
                        ui.label(&d.comment);
                    }
                    _ => {}
                }
            },
        );
    } else {
        let order_cols: [TableCol<'_>; 10] = [
            TableCol { title: t.col_setup, default_w: 118.0, min_w: 60.0 },
            TableCol { title: t.col_ticket, default_w: 84.0, min_w: 48.0 },
            TableCol { title: t.col_symbol, default_w: 82.0, min_w: 48.0 },
            TableCol { title: t.col_type, default_w: 94.0, min_w: 48.0 },
            TableCol { title: t.col_lots, default_w: 58.0, min_w: 40.0 },
            TableCol { title: t.col_price, default_w: 84.0, min_w: 52.0 },
            TableCol { title: t.col_sl, default_w: 80.0, min_w: 50.0 },
            TableCol { title: t.col_tp, default_w: 80.0, min_w: 50.0 },
            TableCol { title: t.col_state, default_w: 82.0, min_w: 48.0 },
            TableCol { title: t.col_comment, default_w: 170.0, min_w: 60.0 },
        ];
        render_bordered_table(
            ui,
            &mut state.col_widths,
            "hist_orders",
            &order_cols,
            data.history_orders.len(),
            Some(t.orders_empty),
            0.0,
            |ui, row_i, col_i| {
                let o = &data.history_orders[row_i];
                match col_i {
                    0 => {
                        ui.monospace(fmt_unix_local(o.time_setup, data.server_offset));
                    }
                    1 => {
                        ui.monospace(format!("#{}", o.ticket));
                    }
                    2 => {
                        if ui.link(&o.symbol).clicked() {
                            actions.push(ToolboxAction::SelectSymbol(o.symbol.clone()));
                        }
                    }
                    3 => {
                        ui.label(&o.order_type);
                    }
                    4 => {
                        ui.monospace(if data.hide_sensitive_info {
                            "••••".into()
                        } else {
                            format!("{:.2}", o.volume)
                        });
                    }
                    5 => {
                        ui.monospace(format!("{}", o.price));
                    }
                    6 => {
                        ui.monospace(if o.sl > 0.0 { format!("{}", o.sl) } else { "—".into() });
                    }
                    7 => {
                        ui.monospace(if o.tp > 0.0 { format!("{}", o.tp) } else { "—".into() });
                    }
                    8 => {
                        ui.label(&o.state);
                    }
                    9 => {
                        ui.label(&o.comment);
                    }
                    _ => {}
                }
            },
        );
    }
}

fn render_mailbox(
    ui: &mut egui::Ui,
    state: &mut ToolboxUiState,
    data: &ToolboxData<'_>,
    actions: &mut Vec<ToolboxAction>,
) {
    let lang = data.lang;
    let t = &lang.strings().toolbox;
    ui.horizontal(|ui| {
        ui.label(t.mailbox_label);
        if ui.button(t.clear_mailbox_btn).clicked() {
            actions.push(ToolboxAction::ClearMailbox);
        }
    });
    ui.separator();
    ui.columns(2, |cols| {
        egui::ScrollArea::vertical().id_salt("mail_list").show(&mut cols[0], |ui| {
            for m in data.mailbox {
                let selected = state.selected_mail_id == Some(m.id);
                let clicked = ui
                    .horizontal(|ui| {
                        if m.unread {
                            crate::ui_icons::icon(
                                ui,
                                crate::ui_icons::UiIcon::DotFilled,
                                8.0,
                                ui.visuals().hyperlink_color,
                            );
                        }
                        ui.selectable_label(
                            selected,
                            format!("{} — {} ({})", m.subject, m.from, m.time),
                        )
                        .clicked()
                    })
                    .inner;
                if clicked {
                    state.selected_mail_id = Some(m.id);
                    actions.push(ToolboxAction::MarkMailRead(m.id));
                }
            }
        });
        egui::ScrollArea::vertical().id_salt("mail_body").show(&mut cols[1], |ui| {
            let msg = state
                .selected_mail_id
                .and_then(|id| data.mailbox.iter().find(|m| m.id == id))
                .or_else(|| data.mailbox.first());
            if let Some(m) = msg {
                ui.strong(&m.subject);
                ui.label(RichText::new(mail_from_line(lang, &m.from, &m.time)).small().weak());
                ui.separator();
                ui.label(&m.body);
            } else {
                ui.label(t.inbox_empty);
            }
        });
    });
}

fn render_alerts(
    ui: &mut egui::Ui,
    state: &mut ToolboxUiState,
    data: &ToolboxData<'_>,
    actions: &mut Vec<ToolboxAction>,
) {
    let lang = data.lang;
    let t = &lang.strings().toolbox;
    let a_s = &lang.strings().alarms;
    ui.horizontal_wrapped(|ui| {
        egui::ComboBox::from_id_salt("alert_sym")
            .selected_text(&state.alert_symbol)
            .width(90.0)
            .show_ui(ui, |ui| {
                for s in data.symbols {
                    ui.selectable_value(&mut state.alert_symbol, s.clone(), s);
                }
            });
        ui.add(egui::TextEdit::singleline(&mut state.alert_value).hint_text(a_s.price_value_hint).desired_width(90.0));
        ui.add(egui::TextEdit::singleline(&mut state.alert_note).hint_text(a_s.note_hint).desired_width(150.0));
        if ui.button(t.create_alert_btn).clicked() {
            if let Ok(val) = state.alert_value.trim().parse::<f64>() {
                if val.is_finite() && val > 0.0 {
                    actions.push(ToolboxAction::AddAlert {
                        symbol: state.alert_symbol.clone(),
                        value: val,
                        note: state.alert_note.trim().to_string(),
                    });
                    state.alert_value.clear();
                    state.alert_note.clear();
                }
            }
        }
    });
    ui.separator();

    let pal = table_palette(ui);
    let cols: [TableCol<'_>; 8] = [
        TableCol { title: t.col_state, default_w: 74.0, min_w: 50.0 },
        TableCol { title: t.col_symbol, default_w: 84.0, min_w: 48.0 },
        TableCol { title: t.col_condition, default_w: 110.0, min_w: 50.0 },
        TableCol { title: t.col_target, default_w: 84.0, min_w: 50.0 },
        TableCol { title: t.col_hits, default_w: 52.0, min_w: 36.0 },
        TableCol { title: t.col_last_triggered, default_w: 110.0, min_w: 60.0 },
        TableCol { title: t.col_note, default_w: 195.0, min_w: 60.0 },
        TableCol { title: t.col_action, default_w: 74.0, min_w: 50.0 },
    ];
    render_bordered_table(
        ui,
        &mut state.col_widths,
        "alerts_grid",
        &cols,
        data.alerts.len(),
        Some(t.alerts_empty),
        0.0,
        |ui, row_i, col_i| {
            let a = &data.alerts[row_i];
            match col_i {
                0 => {
                    let tip = if a.enabled { a_s.armed_label } else { a_s.paused_label };
                    if alarm_pill_toggle(ui, a.enabled, pal.ok_fg, pal.muted_fg)
                        .on_hover_text(tip)
                        .clicked()
                    {
                        actions.push(ToolboxAction::ToggleAlert(a.id));
                    }
                }
                1 => {
                    ui.strong(&a.symbol);
                }
                2 => {
                    ui.monospace(a.condition.label(lang));
                }
                3 => {
                    ui.monospace(format!("{}", a.value));
                }
                4 => {
                    ui.monospace(format!("{}", a.hits));
                }
                5 => {
                    ui.monospace(if a.last_triggered.is_empty() { "—" } else { &a.last_triggered });
                }
                6 => {
                    ui.label(if a.note.is_empty() { "—" } else { &a.note });
                }
                7 => {
                    if ui.small_button(t.btn_delete).clicked() {
                        actions.push(ToolboxAction::DeleteAlert(a.id));
                    }
                }
                _ => {}
            }
        },
    );
}

fn render_articles(ui: &mut egui::Ui, state: &mut ToolboxUiState, lang: Language) {
    let t = &lang.strings().toolbox;
    ui.horizontal(|ui| {
        ui.label(t.filter_label);
        ui.add(egui::TextEdit::singleline(&mut state.article_filter).desired_width(220.0));
        ui.hyperlink_to(t.browse_articles_link, "https://www.mql5.com/en/articles");
        crate::ui_icons::icon(
            ui,
            crate::ui_icons::UiIcon::ArrowUpRight,
            11.0,
            ui.visuals().hyperlink_color,
        );
    });
    ui.separator();
    let q = state.article_filter.trim().to_lowercase();
    let filtered: Vec<(&str, &str, &str, &str)> = articles_for(lang)
        .iter()
        .copied()
        .filter(|(cat, title, summary, _)| {
            q.is_empty()
                || cat.to_lowercase().contains(&q)
                || title.to_lowercase().contains(&q)
                || summary.to_lowercase().contains(&q)
        })
        .collect();
    let cols: [TableCol<'_>; 3] = [
        TableCol { title: t.col_category, default_w: 110.0, min_w: 60.0 },
        TableCol { title: t.col_title, default_w: 290.0, min_w: 100.0 },
        TableCol { title: t.col_summary, default_w: 480.0, min_w: 120.0 },
    ];
    render_bordered_table(
        ui,
        &mut state.col_widths,
        "articles_grid",
        &cols,
        filtered.len(),
        Some(t.articles_empty),
        0.0,
        |ui, row_i, col_i| {
            let (cat, title, summary, url) = filtered[row_i];
            match col_i {
                0 => {
                    ui.label(cat);
                }
                1 => {
                    ui.hyperlink_to(title, url);
                }
                2 => {
                    ui.label(summary);
                }
                _ => {}
            }
        },
    );
}

fn render_codebase(
    ui: &mut egui::Ui,
    state: &mut ToolboxUiState,
    data: &ToolboxData<'_>,
    actions: &mut Vec<ToolboxAction>,
) {
    let lang = data.lang;
    let t = &lang.strings().toolbox;
    ui.horizontal_wrapped(|ui| {
        for cat in ["ALL", "Experts", "Indicators", "Scripts"] {
            if ui.selectable_label(state.codebase_category == cat, cat).clicked() {
                state.codebase_category = cat.into();
            }
        }
        ui.add(egui::TextEdit::singleline(&mut state.codebase_filter).hint_text(t.search_mql5_hint).desired_width(150.0));
        if ui.button(t.rescan_mql5_btn).clicked() {
            actions.push(ToolboxAction::RefreshCodebase);
        }
        ui.hyperlink_to(t.codebase_link_label, "https://www.mql5.com/en/code/mt5");
        crate::ui_icons::icon(
            ui,
            crate::ui_icons::UiIcon::ArrowUpRight,
            11.0,
            ui.visuals().hyperlink_color,
        );
    });
    ui.separator();

    let q = state.codebase_filter.trim().to_lowercase();
    let filtered: Vec<&CodebaseItem> = data
        .codebase
        .iter()
        .filter(|item| {
            (state.codebase_category == "ALL" || item.category == state.codebase_category)
                && (q.is_empty() || item.name.to_lowercase().contains(&q))
        })
        .collect();
    let cols: [TableCol<'_>; 6] = [
        TableCol { title: t.col_category, default_w: 92.0, min_w: 55.0 },
        TableCol { title: t.col_name, default_w: 190.0, min_w: 80.0 },
        TableCol { title: t.col_type, default_w: 66.0, min_w: 44.0 },
        TableCol { title: t.col_relative_path, default_w: 280.0, min_w: 100.0 },
        TableCol { title: t.col_size, default_w: 82.0, min_w: 50.0 },
        TableCol { title: t.col_modified, default_w: 126.0, min_w: 65.0 },
    ];
    render_bordered_table(
        ui,
        &mut state.col_widths,
        "codebase_grid",
        &cols,
        filtered.len(),
        Some(t.codebase_empty),
        0.0,
        |ui, row_i, col_i| {
            let item = filtered[row_i];
            match col_i {
                0 => {
                    ui.label(&item.category);
                }
                1 => {
                    ui.strong(&item.name);
                }
                2 => {
                    ui.monospace(&item.kind);
                }
                3 => {
                    ui.monospace(&item.rel_path);
                }
                4 => {
                    ui.monospace(format!("{:.1} KB", item.size_bytes as f64 / 1024.0));
                }
                5 => {
                    ui.monospace(fmt_unix_local(item.modified, 0));
                }
                _ => {}
            }
        },
    );
}

fn render_logs(
    ui: &mut egui::Ui,
    state: &mut ToolboxUiState,
    title: &str,
    mt5_lines: &[crate::protocol::TerminalLogLine],
    app_lines: &[LogEntry],
    actions: &mut Vec<ToolboxAction>,
    lang: Language,
) {
    let t = &lang.strings().toolbox;
    ui.horizontal(|ui| {
        ui.label(title);
        ui.add(egui::TextEdit::singleline(&mut state.log_filter).hint_text(t.filter_logs_hint).desired_width(180.0));
        if ui.button(t.refresh_logs_btn).clicked() {
            actions.push(ToolboxAction::RefreshLogs);
        }
    });
    ui.separator();

    let pal = table_palette(ui);
    let default_col = ui.visuals().text_color();
    let q = state.log_filter.trim().to_lowercase();
    let filtered_app: Vec<&LogEntry> = app_lines
        .iter()
        .filter(|e| {
            q.is_empty()
                || e.message.to_lowercase().contains(&q)
                || e.source.to_lowercase().contains(&q)
        })
        .collect();
    let filtered_mt5: Vec<&crate::protocol::TerminalLogLine> = mt5_lines
        .iter()
        .filter(|l| {
            q.is_empty()
                || l.message.to_lowercase().contains(&q)
                || l.source.to_lowercase().contains(&q)
        })
        .collect();
    let app_n = filtered_app.len();
    let total = app_n + filtered_mt5.len();
    let cols: [TableCol<'_>; 3] = [
        TableCol { title: t.col_time, default_w: 112.0, min_w: 60.0 },
        TableCol { title: t.col_source, default_w: 135.0, min_w: 60.0 },
        TableCol { title: t.col_message, default_w: 580.0, min_w: 120.0 },
    ];
    render_bordered_table(
        ui,
        &mut state.col_widths,
        "logs_grid",
        &cols,
        total,
        Some(t.logs_empty),
        0.0,
        |ui, row_i, col_i| {
            if row_i < app_n {
                let e = filtered_app[row_i];
                match col_i {
                    0 => {
                        ui.monospace(&e.time);
                    }
                    1 => {
                        ui.monospace(&e.source);
                    }
                    2 => {
                        let col = if e.is_error {
                            pal.err_fg
                        } else if e.is_ok {
                            pal.ok_fg
                        } else {
                            default_col
                        };
                        ui.colored_label(col, &e.message);
                    }
                    _ => {}
                }
            } else {
                let l = filtered_mt5[row_i - app_n];
                match col_i {
                    0 => {
                        ui.monospace(if l.time.is_empty() { "—" } else { &l.time });
                    }
                    1 => {
                        ui.monospace(&l.source);
                    }
                    2 => {
                        ui.label(&l.message);
                    }
                    _ => {}
                }
            }
        },
    );
}

fn render_notifications_tab(
    ui: &mut egui::Ui,
    data: &ToolboxData<'_>,
    actions: &mut Vec<ToolboxAction>,
    lang: Language,
) {
    let pal = if ui.visuals().dark_mode {
        ThemePalette::dark()
    } else {
        ThemePalette::light()
    };
    let unread = data.notifications.iter().filter(|n| !n.read).count();
    ui.horizontal(|ui| {
        let (total_w, unread_w) = lang.pick([
            ("notifications", "unread"),
            ("bildirim", "okunmamış"),
            ("Benachrichtigungen", "ungelesen"),
            ("notifications", "non lues"),
            ("notificaciones", "sin leer"),
            ("notifiche", "non lette"),
            ("notificações", "não lidas"),
            ("सूचनाएँ", "अपठित"),
            ("уведомлений", "непрочитанных"),
            ("اطلاعات", "غیر پڑھی"),
        ]);
        ui.weak(format!("{} {total_w} ({unread} {unread_w})", data.notifications.len()));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let clear_lbl = lang.pick([
                "Clear all",
                "Temizle",
                "Alle löschen",
                "Tout effacer",
                "Borrar todo",
                "Cancella tutto",
                "Limpar tudo",
                "सभी साफ़ करें",
                "Очистить всё",
                "سب صاف کریں",
            ]);
            if ui.small_button(clear_lbl).clicked() {
                actions.push(ToolboxAction::ClearNotifications);
            }
            let read_lbl = lang.pick([
                "Mark all read",
                "Okundu İşaretle",
                "Alle gelesen",
                "Tout marquer lu",
                "Marcar leídas",
                "Segna lette",
                "Marcar lidas",
                "सभी को पढ़ा हुआ चिह्नित करें",
                "Прочитать все",
                "سب کو پڑھا ہوا نشان زد کریں",
            ]);
            if ui.small_button(read_lbl).clicked() {
                actions.push(ToolboxAction::MarkAllNotificationsRead);
            }
        });
    });
    ui.separator();

    if data.notifications.is_empty() {
        ui.add_space(16.0);
        ui.weak(lang.pick([
            "No notification history yet.",
            "Henüz bildirim geçmişi yok.",
            "Noch kein Benachrichtigungsverlauf.",
            "Aucun historique de notifications.",
            "Aún no hay historial de notificaciones.",
            "Nessuna cronologia notifiche.",
            "Ainda não há histórico de notificações.",
            "अभी कोई सूचना इतिहास नहीं।",
            "История уведомлений пока пуста.",
            "ابھی اطلاعات کی کوئی ہسٹری نہیں۔",
        ]));
        return;
    }

    egui::ScrollArea::vertical()
        .id_salt("toolbox_notifications_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for n in data.notifications.iter().rev() {
                let accent = n.accent_color(&pal);
                ui.horizontal(|ui| {
                    ui.weak(RichText::new(&n.timestamp).monospace().size(11.5));
                    crate::ui_icons::icon(ui, n.kind.icon(), 12.0, accent);
                    ui.colored_label(
                        accent,
                        RichText::new(format!("[{}] {}", n.kind.tag_label(lang), n.title)).strong(),
                    );
                    if !n.message.is_empty() {
                        ui.label(&n.message);
                    }
                    if !n.detail.is_empty() {
                        ui.weak(&n.detail);
                    }
                    if let Some(sym) = &n.symbol {
                        let chart_lbl = lang.pick([
                            "Chart",
                            "Grafik",
                            "Chart",
                            "Graphique",
                            "Gráfico",
                            "Grafico",
                            "Gráfico",
                            "चार्ट",
                            "График",
                            "چارٹ",
                        ]);
                        if ui.small_button(chart_lbl).clicked() {
                            actions.push(ToolboxAction::OpenSymbolChart(sym.clone()));
                        }
                    }
                });
                ui.separator();
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toolbox_tabs_stay_visible_inside_bottom_panel() {
        let ctx = egui::Context::default();
        let mut state = ToolboxUiState::default();
        state.col_widths.insert(
            "trades_grid".into(),
            vec![350.0, 150.0, 92.0, 58.0, 88.0, 86.0, 86.0, 86.0, 64.0, 80.0, 124.0],
        );
        let acct = AccountPayload {
            balance: 10000.0,
            equity: 10000.0,
            margin: 0.0,
            free_margin: 10000.0,
            profit: 0.0,
            currency: "USD".into(),
        };

        for tab in [ToolboxTab::Trades, ToolboxTab::History, ToolboxTab::Journal] {
            state.active_tab = tab;
            let mut panel_rect = egui::Rect::NOTHING;
            let mut start_avail = egui::Rect::NOTHING;
            let mut end_min = egui::Rect::NOTHING;
            let mut remaining = egui::Rect::NOTHING;

            for _frame in 0..3 {
                let mut full_out = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::Vec2::new(1400.0, 900.0),
                        )),
                        ..Default::default()
                    },
                    |ui| {
                        egui::Panel::bottom("statusbar").show(ui, |ui| {
                            ui.small("Status");
                        });
                        let resp = egui::Panel::bottom("toolbox")
                            .resizable(false)
                            .exact_size(193.0)
                            .show_separator_line(true)
                            .show(ui, |ui| {
                                let data = ToolboxData {
                                    account: Some(&acct),
                                    positions: &[],
                                    orders: &[],
                                    exposure: &[],
                                    history_deals: &[],
                                    history_orders: &[],
                                    history_days: 30,
                                    history_loading: false,
                                    news: &[],
                                    news_error: "",
                                    news_loading: false,
                                    mailbox: &[],
                                    alerts: &[],
                                    notifications: &[],
                                    symbols: &[],
                                    codebase: &[],
                                    experts_logs: &[],
                                    journal_logs: &[],
                                    app_logs: &[],
                                    hide_sensitive_info: false,
                                    server_offset: 0,
                                    lang: Language::English,
                                };
                                let mut changed = None;
                                start_avail = ui.available_rect_before_wrap();
                                render_toolbox(ui, &mut state, data, &mut changed, false);
                                end_min = ui.min_rect();
                            });
                        panel_rect = resp.response.rect;
                        remaining = ui.available_rect_before_wrap();
                    },
                );
                full_out.textures_delta.clear();
            }

            assert!(
                end_min.max.y <= start_avail.max.y + 1.0,
                "tab {tab:?} overflowed bottom panel: start={start_avail:?} end={end_min:?}"
            );
            assert!(
                panel_rect.min.y >= remaining.max.y - 1.0,
                "tab {tab:?} overlapped CentralPanel: remaining={remaining:?} panel_rect={panel_rect:?}"
            );
            assert!(
                panel_rect.max.y <= 900.0,
                "tab {tab:?} pushed below screen_rect: panel_rect={panel_rect:?}"
            );
        }
    }

    #[test]
    fn scrolled_table_cells_clip_inside_scroll_viewport() {
        let ctx = egui::Context::default();
        let mut widths = HashMap::new();
        let cols = [
            TableCol { title: "Ticket", default_w: 90.0, min_w: 40.0 },
            TableCol { title: "Symbol", default_w: 90.0, min_w: 40.0 },
        ];
        let mut header_end_y = 0.0f32;
        let mut clipped_min_y = f32::MAX;

        for frame in 0..3 {
            let mut full_out = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::Vec2::new(800.0, 400.0),
                    )),
                    ..Default::default()
                },
                |ui| {
                    ui.label("Top Tabs Placeholder");
                    header_end_y = ui.cursor().min.y;
                    if frame == 1 {
                        ui.scroll_with_delta(egui::Vec2::new(0.0, -200.0));
                    }
                    render_bordered_table(
                        ui,
                        &mut widths,
                        "clip_test_grid",
                        &cols,
                        40,
                        None,
                        0.0,
                        |ui, row_i, col_i| {
                            if frame == 2 {
                                clipped_min_y = clipped_min_y.min(ui.clip_rect().min.y);
                            }
                            ui.label(format!("R{row_i}C{col_i}"));
                        },
                    );
                },
            );
            full_out.textures_delta.clear();
        }
        // Cells must stay clipped at or below the table header (never overlapping "Top Tabs Placeholder").
        assert!(
            clipped_min_y >= header_end_y + 20.0,
            "expected cell clip min_y >= header bottom {}, got {}",
            header_end_y + 24.0,
            clipped_min_y
        );
    }

    #[test]
    fn privacy_mode_masks_toolbox_account_and_history_summaries() {
        let acct = AccountPayload {
            balance: 25432.10,
            equity: 25678.90,
            margin: 1200.0,
            free_margin: 24478.90,
            profit: 246.80,
            currency: "USD".into(),
        };
        let visible = format_trades_account_summary(Language::English, &acct, false);
        assert!(visible.contains("25432.10"));
        assert!(visible.contains("+246.80"));
        let hidden = format_trades_account_summary(Language::English, &acct, true);
        assert!(!hidden.contains("25432"));
        assert!(!hidden.contains("25678"));
        assert!(!hidden.contains("246.80"));
        assert!(hidden.contains("Balance: ••••"));
        assert!(hidden.contains("Profit: ••••"));

        let hist_visible = format_history_totals(Language::English, 150.0, -12.5, -3.5, false);
        assert!(hist_visible.contains("+150.00"));
        let hist_hidden = format_history_totals(Language::English, 150.0, -12.5, -3.5, true);
        assert!(!hist_hidden.contains("150"));
        assert!(!hist_hidden.contains("12.5"));
        assert!(hist_hidden.contains("Net: ••••"));
    }

    #[test]
    fn history_trade_rows_merge_in_and_out_into_one_line() {
        let deals = vec![
            HistoryDealItem {
                ticket: 101,
                order: 1001,
                position_id: 500,
                time: 1_700_000_000,
                symbol: "EURUSD".into(),
                deal_type: "BUY".into(),
                entry: "IN".into(),
                volume: 0.10,
                price: 1.0850,
                commission: -0.35,
                swap: 0.0,
                profit: 0.0,
                fee: 0.0,
                comment: "entry".into(),
            },
            HistoryDealItem {
                ticket: 102,
                order: 1002,
                position_id: 500,
                time: 1_700_003_600,
                symbol: "EURUSD".into(),
                deal_type: "SELL".into(),
                entry: "OUT".into(),
                volume: 0.10,
                price: 1.0880,
                commission: -0.35,
                swap: -0.10,
                profit: 30.0,
                fee: 0.0,
                comment: String::new(),
            },
        ];
        let rows = build_history_trade_rows(&deals);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].ticket, 500);
        assert_eq!(rows[0].deal_type, "BUY");
        assert_eq!(rows[0].entry, "IN -> OUT");
        assert_eq!(rows[0].price_text, "1.085 -> 1.088");
        assert!((rows[0].commission - -0.70).abs() < 1e-9);
        assert!((rows[0].swap - -0.10).abs() < 1e-9);
        assert!((rows[0].profit - 30.0).abs() < 1e-9);
        assert_eq!(rows[0].comment, "entry");
    }
}

fn render_stop_level_cell(
    ui: &mut egui::Ui,
    price: f64,
    digits: usize,
    pnl: Option<f64>,
    hide_sensitive: bool,
    green: Color32,
    red: Color32,
) {
    if price <= 0.0 {
        ui.monospace("—");
        return;
    }
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        ui.monospace(format!("{:.digits$}", price));
        let badge = format_pnl_badge(pnl, hide_sensitive);
        if !badge.is_empty() {
            let col = if hide_sensitive {
                ui.visuals().weak_text_color()
            } else if pnl.unwrap_or(0.0) >= 0.0 {
                green
            } else {
                red
            };
            ui.colored_label(col, RichText::new(badge).monospace());
        }
    });
}

#[cfg(test)]
fn format_trades_account_summary(lang: Language, acct: &AccountPayload, hide_sensitive: bool) -> String {
    if hide_sensitive {
        return trades_account_summary_masked(lang).to_string();
    }
    let ml = if acct.margin > 0.0 {
        format!("{:.2}%", (acct.equity / acct.margin) * 100.0)
    } else {
        "—".into()
    };
    trades_account_summary(
        lang,
        acct.balance,
        &acct.currency,
        acct.equity,
        acct.margin,
        acct.free_margin,
        &ml,
        acct.profit,
    )
}

fn format_history_totals(lang: Language, profit: f64, comm: f64, swap: f64, hide_sensitive: bool) -> String {
    if hide_sensitive {
        history_totals_masked(lang).to_string()
    } else {
        history_totals(lang, profit, comm, swap)
    }
}
