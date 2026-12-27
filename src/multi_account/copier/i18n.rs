use crate::multi_account::copier::types::Language;

pub struct Strings {
    pub app_title: &'static str,
    pub start_copier: &'static str,
    pub stop: &'static str,
    pub pause_new: &'static str,
    pub resume_new: &'static str,
    pub settings: &'static str,
    pub master_account: &'static str,
    pub copier_account: &'static str,
    pub login_broker: &'static str,
    pub balance_eq: &'static str,
    pub open_pending: &'static str,
    pub pos_word: &'static str,
    pub ord_word: &'static str,
    pub lot_mode_lbl: &'static str,
    pub active_lbl: &'static str,
    pub configuration: &'static str,
    pub stop_to_edit: &'static str,
    pub main_switch: &'static str,
    pub main_switch_on: &'static str,
    pub main_switch_off: &'static str,
    pub enable_to_edit: &'static str,
    pub save_config: &'static str,
    pub scan_folders: &'static str,
    pub language_lbl: &'static str,
    pub master_exe: &'static str,
    pub copier_exe: &'static str,
    pub pick_detected: &'static str,
    pub portable: &'static str,
    pub lot_sizing_mode: &'static str,
    pub risk_mult: &'static str,
    pub fx_scale: &'static str,
    pub fixed_lot: &'static str,
    pub symbol_mapping: &'static str,
    pub master_suffix: &'static str,
    pub copier_suffix: &'static str,
    pub map_lbl: &'static str,
    pub auto_match: &'static str,
    pub safety_filters: &'static str,
    pub copy_existing: &'static str,
    pub copy_sltp: &'static str,
    pub copy_pending: &'static str,
    pub close_on_master: &'static str,
    pub min_lot_clamp: &'static str,
    pub limits_bridge: &'static str,
    pub poll_ms: &'static str,
    pub slippage_pts: &'static str,
    pub max_lot_cap: &'static str,
    pub magic_filter: &'static str,
    pub blank_all: &'static str,
    pub synced_positions: &'static str,
    pub no_open_positions: &'static str,
    pub col_master_id: &'static str,
    pub col_m_symbol: &'static str,
    pub col_side: &'static str,
    pub col_m_lot: &'static str,
    pub col_copier_id: &'static str,
    pub col_c_symbol: &'static str,
    pub col_c_lot: &'static str,
    pub col_sl: &'static str,
    pub col_tp: &'static str,
    pub col_status: &'static str,
    pub activity_log: &'static str,
    pub clear: &'static str,
    pub ready_msg: &'static str,
    pub error_prefix: &'static str,
    pub select_both_err: &'static str,
    pub diff_paths_err: &'static str,
    pub bridge_type_lbl: &'static str,
}

const EN: Strings = Strings {
    app_title: "MT5 Local Copy Trader",
    start_copier: "Start Copier",
    stop: "Stop",
    pause_new: "Pause New",
    resume_new: "Resume New",
    settings: "Settings",
    master_account: "MASTER ACCOUNT",
    copier_account: "COPIER ACCOUNT",
    login_broker: "Login / Broker",
    balance_eq: "Balance / Eq",
    open_pending: "Open / Pending",
    pos_word: "pos",
    ord_word: "orders",
    lot_mode_lbl: "Lot Mode",
    active_lbl: "Active",
    configuration: "Configuration",
    stop_to_edit: "(Stop copier to apply changes)",
    main_switch: "Enable Copy Trader",
    main_switch_on: "ACTIVE",
    main_switch_off: "INACTIVE",
    enable_to_edit: "Enable Copy Trader to edit options",
    save_config: "Save Config",
    scan_folders: "Scan MT5 Folders",
    language_lbl: "Language:",
    master_exe: "Master terminal64.exe:",
    copier_exe: "Copier terminal64.exe:",
    pick_detected: "Pick detected...",
    portable: "Portable",
    lot_sizing_mode: "Lot Sizing Mode:",
    risk_mult: "Risk Mult:",
    fx_scale: "FX Scale:",
    fixed_lot: "Fixed Lot:",
    symbol_mapping: "Symbol Mapping:",
    master_suffix: "Master Suffix:",
    copier_suffix: "Copier Suffix:",
    map_lbl: "Map:",
    auto_match: "Auto-match",
    safety_filters: "Safety & Filters:",
    copy_existing: "Copy Existing on Start",
    copy_sltp: "Copy SL/TP",
    copy_pending: "Copy Pending",
    close_on_master: "Close on Master Close",
    min_lot_clamp: "Min Lot Clamp",
    limits_bridge: "Limits & Bridge:",
    poll_ms: "Poll (ms):",
    slippage_pts: "Slippage (pts):",
    max_lot_cap: "Max Lot Cap:",
    magic_filter: "Magic Filter:",
    blank_all: "blank = all",
    synced_positions: "Synced Positions",
    no_open_positions: "No open positions on Master account.",
    col_master_id: "Master #",
    col_m_symbol: "M. Symbol",
    col_side: "Side",
    col_m_lot: "M. Lot",
    col_copier_id: "Copier #",
    col_c_symbol: "C. Symbol",
    col_c_lot: "C. Lot",
    col_sl: "SL",
    col_tp: "TP",
    col_status: "Status",
    activity_log: "Activity Log",
    clear: "Clear",
    ready_msg: "Ready. Click 'Start Copier' to connect.",
    error_prefix: "Error:",
    select_both_err: "Select both Master and Copier terminal64.exe paths first.",
    diff_paths_err: "Master and Copier must point to two different terminal64.exe paths.",
    bridge_type_lbl: "Bridge Type:",
};

const TR: Strings = Strings {
    app_title: "MT5 Yerel İşlem Kopyalayıcı",
    start_copier: "Kopyalamayı Başlat",
    stop: "Durdur",
    pause_new: "Yenileri Duraklat",
    resume_new: "Yenilere Devam Et",
    settings: "Ayarlar",
    master_account: "ANA (MASTER) HESAP",
    copier_account: "KOPYA (COPIER) HESAP",
    login_broker: "Giriş / Aracı Kurum",
    balance_eq: "Bakiye / Varlık",
    open_pending: "Açık / Bekleyen",
    pos_word: "işlem",
    ord_word: "emir",
    lot_mode_lbl: "Lot Modu",
    active_lbl: "Aktif",
    configuration: "Yapılandırma",
    stop_to_edit: "(Değişiklik için kopyalayıcıyı durdurun)",
    main_switch: "Copy Trader'ı Etkinleştir",
    main_switch_on: "AKTİF",
    main_switch_off: "PASİF",
    enable_to_edit: "Seçenekleri düzenlemek için Copy Trader'ı etkinleştirin",
    save_config: "Ayarları Kaydet",
    scan_folders: "MT5 Klasörlerini Tara",
    language_lbl: "Dil / Language:",
    master_exe: "Ana terminal64.exe:",
    copier_exe: "Kopya terminal64.exe:",
    pick_detected: "Bulunanlardan seç...",
    portable: "Taşınabilir (Portable)",
    lot_sizing_mode: "Lot Boyutu Modu:",
    risk_mult: "Risk Çarpanı:",
    fx_scale: "Kur Oranı:",
    fixed_lot: "Sabit Lot:",
    symbol_mapping: "Sembol Eşleme:",
    master_suffix: "Ana Ek (Suffix):",
    copier_suffix: "Kopya Ek:",
    map_lbl: "Eşleme:",
    auto_match: "Otomatik eşleştir",
    safety_filters: "Güvenlik ve Filtreler:",
    copy_existing: "Başlangıçta Açıkları Kopyala",
    copy_sltp: "SL/TP Kopyala",
    copy_pending: "Bekleyen Emirleri Kopyala",
    close_on_master: "Ana Kapanınca Kapat",
    min_lot_clamp: "Min Lot Yuvarla",
    limits_bridge: "Limitler ve Köprü:",
    poll_ms: "Tarama (ms):",
    slippage_pts: "Kayma (puan):",
    max_lot_cap: "Maks Lot Sınırı:",
    magic_filter: "Magic Filtresi:",
    blank_all: "boş = tümü",
    synced_positions: "Eşzamanlı İşlemler",
    no_open_positions: "Ana hesapta açık işlem yok.",
    col_master_id: "Ana #",
    col_m_symbol: "Ana Sembol",
    col_side: "Yön",
    col_m_lot: "Ana Lot",
    col_copier_id: "Kopya #",
    col_c_symbol: "Kopya Sembol",
    col_c_lot: "Kopya Lot",
    col_sl: "SL",
    col_tp: "TP",
    col_status: "Durum",
    activity_log: "İşlem Günlüğü",
    clear: "Temizle",
    ready_msg: "Hazır. Bağlanmak için 'Kopyalamayı Başlat'a tıklayın.",
    error_prefix: "Hata:",
    select_both_err: "Önce hem Ana hem de Kopya terminal64.exe yollarını seçin.",
    diff_paths_err: "Ana ve Kopya iki farklı terminal64.exe yolunu göstermelidir.",
    bridge_type_lbl: "Köprü Türü:",
};

pub fn tr(lang: Language) -> &'static Strings {
    match lang {
        Language::English => &EN,
        Language::Turkish => &TR,
    }
}

pub fn translate_status(status: &str, lang: Language) -> String {
    if lang == Language::English {
        return status.to_string();
    }
    if status == "Stopped" {
        return "Durduruldu".to_string();
    }
    if status == "CONNECTED (Live)" {
        return "BAĞLI (Canlı)".to_string();
    }
    if status.starts_with("PAUSED") {
        return "DURAKLATILDI (Yeni girişler durduruldu; kapama/SL aktif)".to_string();
    }
    if status.starts_with("WARNING: Algo Trading") {
        return "UYARI: Kopya MT5'te Algo Trading kapalı!".to_string();
    }
    if status.starts_with("ERROR: Master and Copier") {
        return "HATA: Ana ve Kopya aynı hesap numarasına bağlı!".to_string();
    }
    if status == "Connecting to MT5 terminals..." {
        return "MT5 terminallerine bağlanılıyor...".to_string();
    }
    if let Some(rest) = status.strip_prefix("Master unavailable: ") {
        return format!("Ana terminal erişilemiyor: {}", rest);
    }
    if let Some(rest) = status.strip_prefix("Copier unavailable: ") {
        return format!("Kopya terminal erişilemiyor: {}", rest);
    }
    if status == "Stopped (Master connect error)" {
        return "Durduruldu (Ana terminal bağlantı hatası)".to_string();
    }
    if status == "Stopped (Copier connect error)" {
        return "Durduruldu (Kopya terminal bağlantı hatası)".to_string();
    }
    if status == "Stopped (Init error)" {
        return "Durduruldu (Başlatma hatası)".to_string();
    }
    status.to_string()
}

pub fn translate_row_status(status: &str, lang: Language) -> String {
    if lang == Language::English {
        return status.to_string();
    }
    if status == "Active" {
        return "Aktif".to_string();
    }
    if status == "Ignored" {
        return "Yoksayıldı".to_string();
    }
    if status == "Pending Sync" {
        return "Bekleniyor".to_string();
    }
    if let Some(rest) = status.strip_prefix("Retrying ") {
        return format!("Tekrar deneniyor {}", rest);
    }
    status.to_string()
}

pub fn translate_side(side: &str, lang: Language) -> &'static str {
    match (side, lang) {
        ("BUY", Language::Turkish) => "ALIŞ",
        ("SELL", Language::Turkish) => "SATIŞ",
        ("BUY", Language::English) => "BUY",
        ("SELL", Language::English) => "SELL",
        _ => "",
    }
}
