//! German translation tables and formatted strings for [`super`].

use super::*;

pub(super) const STRINGS: Strings = Strings {
    menu: MENU,
    shell: SHELL,
    settings: SETTINGS,
    about: ABOUT,
    welcome: WELCOME,
    order_ticket: ORDER_TICKET,
    accounts: ACCOUNTS,
    watchlist: WATCHLIST,
    alarms: ALARMS,
    guardian: GUARDIAN,
    agenda: AGENDA,
    news: NEWS,
    toolbox: TOOLBOX,
    events: EVENTS,
    setup_menu: SETUP_MENU,
    tags: TAGS,
    symbol_search: SymbolSearchStrings {
        title: "Symbolsuche",
        hint: "Symbol eingeben...",
        no_matches: "Keine passenden Symbole",
        current: "AKTUELL",
        navigate: "Navigieren",
        switch: "Wechseln",
        close: "Schließen",
    },
    timeframe_search: TimeframeSearchStrings {
        title: "Zeitrahmen ändern",
        unsupported: "nicht unterstützt",
        minute: ("Minute", "Minuten"),
        hour: ("Stunde", "Stunden"),
        day: ("Tag", "Tage"),
        week: ("Woche", "Wochen"),
        month: ("Monat", "Monate"),
    },
};

const AGENDA: AgendaStrings = AgendaStrings {
    months: [
        "Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September",
        "Oktober", "November", "Dezember",
    ],
    weekdays: ["Mo", "Di", "Mi", "Do", "Fr", "Sa", "So"],
    prev_month: "Vorheriger Monat",
    next_month: "Nächster Monat",
    today: "Heute",
    load_failed: "Historie konnte nicht geladen werden, neuer Versuch in Kürze",
    net_pnl: "MONATLICHER NETTO-G/V",
    total_win: "BRUTTOGEWINN",
    total_loss: "BRUTTOVERLUST",
    trading_days: "Handelstage",
    trades: "Trades",
    win_days: "Gewinntage",
    loss_days: "Verlusttage",
    no_trades: "Keine Trades an diesem Tag",
    realized: "Realisiert",
    floating: "Offen",
    return_label: "Rendite",
    performance: "PERFORMANCE",
    win_rate: "Trefferquote",
    wins: "Gewinne",
    losses: "Verluste",
    breakeven: "Break-even",
    profit_factor: "Profitfaktor",
    expectancy: "Erwartungswert",
    risk_reward: "Risiko / Ertrag",
    avg_win: "Ø Gewinn",
    avg_loss: "Ø Verlust",
    best_trade: "Bester Trade",
    worst_trade: "Schlechtester Trade",
    max_drawdown: "Max. Drawdown",
    sharpe: "Sharpe-Ratio",
    tip_profit_factor: "Bruttogewinn / Bruttoverlust",
    tip_expectancy: "Netto-G/V (mit Kommission und Swap) pro geschlossenem Trade",
    tip_risk_reward: "Durchschnittlicher Gewinn / durchschnittlicher Verlust",
    tip_max_drawdown: "Größter Rückgang von einem Höchststand des realisierten G/V dieses Monats",
    tip_sharpe: "Täglicher G/V über die Handelstage, annualisiert (√252), risikofreier Zins 0",
};

const NEWS: NewsStrings = NewsStrings {
    refresh: "Aktualisieren",
    loading: "Nachrichten werden geladen...",
    updated: "Aktualisiert",
    failed: "Nachrichten konnten nicht geladen werden",
    high: "Hoch",
    medium: "Mittel",
    low: "Niedrig",
    symbol_only: "Nur Chart-Symbol",
    show_past: "Vergangene Nachrichten anzeigen",
    search: "Währung oder Ereignis...",
    show_on_chart: "Nachrichten im Chart anzeigen",
    sound_alert: "Ton 5 Min. vor hoher Wirkung",
    no_events: "Keine passenden Ereignisse",
    countdown: "in {}",
    actual: "Akt.",
    forecast: "Progn.",
    previous: "Vorh.",
};

const TAGS: LogTagStrings = LogTagStrings {
    guardian: "Guardian",
    bridge: "Bridge",
    mt5_ipc: "MT5 IPC",
    system: "System",
    tools: "Extras",
    alert: "Alarm",
    trade: "Handel",
    worker: "Hintergrund",
};

const MENU: MenuStrings = MenuStrings {
    file: "Datei",
    file_new_chart: "Neuer Chart",
    file_more_symbols: "Weitere Symbole",
    file_open_deleted: "Gelöschte öffnen",
    file_no_closed_charts: "Keine geschlossenen Charts",
    file_profiles: "Profile",
    file_default: "Standard",
    file_save_as: "Speichern unter...",
    file_remove: "Entfernen",
    file_close: "Schließen",
    file_save: "Speichern",
    file_save_as_picture: "Als Bild speichern...",
    file_open_data_folder: "Datenordner öffnen",
    file_print_setup: "Druckeinrichtung...",
    file_print_preview: "Druckvorschau",
    file_print: "Drucken...",
    file_switch_primary_account: "Hauptkonto wechseln",
    file_auto_mt5_terminal: "Automatisches MT5-Terminal",
    file_login_to_trade_account: "Mit Handelskonto verbinden...",
    file_exit: "Beenden",

    view: "Ansicht",
    view_theme: "Design",
    view_dark_theme: "Dunkles Design",
    view_light_theme: "Helles Design",
    view_languages: "Sprachen",
    view_toolbars: "Symbolleisten",
    view_standard_timeframes: "Standard / Zeitrahmen",
    view_line_studies: "Linienstudien (Zeichenwerkzeuge)",
    view_status_bar: "Statusleiste",
    view_charts_bar: "Chartleiste",
    view_symbols: "Symbole",
    view_depth_of_market: "Markttiefe",
    view_market_watch: "Marktübersicht",
    view_multi_account_pipes: "Multi-Konto-Pipes",
    view_data_window: "Datenfenster",
    view_navigator: "Navigator",
    view_toolbox: "Werkzeugkasten",
    view_strategy_tester: "Strategietester",
    view_full_screen: "Vollbild",

    insert: "Einfügen",
    insert_indicators: "Indikatoren",
    insert_trend: "Trend",
    insert_ma_ema20: "Gleitender Durchschnitt (EMA 20)",
    insert_ma_ema50: "Gleitender Durchschnitt (EMA 50)",
    insert_bollinger_bands: "Bollinger-Bänder",
    insert_ichimoku: "Ichimoku Kinko Hyo",
    insert_parabolic_sar: "Parabolic SAR",
    insert_oscillators: "Oszillatoren",
    insert_rsi: "Relative-Stärke-Index (RSI)",
    insert_macd: "MACD",
    insert_stochastic: "Stochastik-Oszillator",
    insert_cci: "Commodity Channel Index (CCI)",
    insert_volumes: "Volumen",
    insert_volumes_histogram: "Volumen (Histogramm)",
    insert_accum_dist: "Akkumulation/Distribution",
    insert_money_flow_index: "Money Flow Index",
    insert_bill_williams: "Bill Williams",
    insert_alligator: "Alligator",
    insert_awesome_oscillator: "Awesome Oscillator",
    insert_fractals: "Fraktale",
    insert_custom: "Benutzerdefiniert",
    insert_no_custom_indicators: "Keine eigenen Indikatoren geladen",
    insert_objects: "Objekte",
    insert_lines: "Linien",
    insert_vertical_line: "Vertikale Linie",
    insert_horizontal_line: "Horizontale Linie",
    insert_trendline: "Trendlinie",
    insert_ray: "Strahl",
    insert_channels: "Kanäle",
    insert_equidistant_channel: "Äquidistanter Kanal",
    insert_linear_regression_channel: "Linearer Regressionskanal",
    insert_gann: "Gann",
    insert_gann_line: "Gann-Linie",
    insert_gann_fan: "Gann-Fächer",
    insert_gann_grid: "Gann-Gitter",
    insert_fibonacci: "Fibonacci",
    insert_fib_retracement: "Fibonacci-Retracement",
    insert_fib_expansion: "Fibonacci-Expansion",
    insert_shapes: "Formen",
    insert_rectangle: "Rechteck",
    insert_triangle: "Dreieck",
    insert_ellipse: "Ellipse",
    insert_arrows: "Pfeile",
    insert_arrow_up: "Pfeil nach oben",
    insert_arrow_down: "Pfeil nach unten",
    insert_check_sign: "Häkchen",
    insert_experts: "Expert Advisors",
    insert_run_inside_mt5: "Läuft im MT5-Terminal",
    insert_scripts: "Skripte",

    charts: "Charts",
    charts_indicator_list: "Indikatorenliste",
    charts_ema20: "EMA 20",
    charts_ema50: "EMA 50",
    charts_volumes: "Volumen",
    charts_object_list: "Objektliste",
    charts_delete_all_objects: "Alle Objekte löschen",
    charts_bar_chart: "Balkenchart",
    charts_candlesticks: "Kerzenchart",
    charts_line_chart: "Linienchart",
    charts_renko_chart: "Renko",
    charts_timeframes: "Zeitrahmen",
    charts_m45_synthetic: "45m (synthetisch)",
    charts_templates: "Vorlagen",
    charts_save_template: "Vorlage speichern...",
    charts_load_template: "Vorlage laden...",
    charts_remove_template: "Vorlage entfernen",
    charts_grid: "Gitter",
    charts_auto_scroll: "Auto-Scroll",
    charts_chart_shift: "Chartverschiebung",
    charts_trade_levels: "Handelsniveaus (Einstieg / SL / TP)",
    charts_zoom_in: "Vergrößern",
    charts_zoom_out: "Verkleinern",
    charts_reset_view: "Skala / Ansicht zurücksetzen",
    charts_step_by_step: "Schritt für Schritt",
    charts_refresh: "Aktualisieren",
    charts_properties: "Eigenschaften...",

    tools: "Extras",
    tools_new_order: "Neue Order",
    tools_global_variables: "Globale Variablen",
    tools_metaquotes_editor: "MetaQuotes Language Editor",
    tools_task_manager: "Task-Manager",
    tools_settings: "Einstellungen...",

    window: "Fenster",
    window_chart_layout: "Chart-Anordnung (1-8)",
    window_show_all_panels: "Alle Bereiche anzeigen",
    window_focus_chart_only: "Chart-Fokusmodus (Seitenleisten ausblenden)",

    help: "Hilfe",
    help_topics: "Hilfethemen",
    help_video_guides: "Videoanleitungen",
    help_mql5_docs: "MQL5-Dokumentation",
    help_mql5_community: "MQL5-Community",
    help_check_updates: "Nach Updates suchen",
    help_about: "Über...",

    titlebar_close: "Schließen",
    titlebar_restore: "Wiederherstellen",
    titlebar_maximize: "Maximieren",
    titlebar_minimize: "Minimieren",
};

const SHELL: ShellStrings = ShellStrings {
    toolbar_news: "News",
    toolbar_orders: "Orders",
    toolbar_charts_label: "Charts:",
    toolbar_layout_hover: "Chartbereich in 1-8 unabhängige Abschnitte teilen",
    tf_bar_hover: "Rechtsklick, um Zeitrahmen anzupassen",
    tf_bar_title: "Zeitrahmen der oberen Leiste",
    tf_bar_add: "Hinzufügen",
    tf_bar_add_hint: "3m, 2h, 2d",
    tf_bar_normal: "Normal (Schaltflächen)",
    tf_bar_small: "Klein (Auswahlliste)",

    rail_watchlist_hover: "Watchlist (Ctrl+M)",
    rail_drawings_hover: "Zeichnungen",
    rail_indicators_hover: "Indikatoren",
    rail_alarms_hover: "Alarme / Preisalarme",
    rail_accounts_hover: "Multi-Konto-MT5-Pipes (gleichzeitiger Handel)",
    rail_guardian_hover: "Guardian (Verlustschutz für das Konto)",
    rail_agenda_hover: "Agenda (täglicher G/V-Kalender)",
    drawer_agenda_title: "AGENDA",
    rail_news_hover: "Nachrichten (Wirtschaftskalender)",
    drawer_news_title: "NACHRICHTEN",

    drawer_watchlist_title: "WATCHLIST",
    drawer_drawings_title: "ZEICHNUNGEN",
    drawer_indicators_title: "INDIKATOREN",
    drawer_alarms_title: "ALARME",
    drawer_accounts_title: "MULTI-KONTEN",
    drawer_guardian_title: "GUARDIAN",
    drawer_collapse_hover: "Bereich einklappen",

    status_mt5_connected: "MT5 verbunden",
    status_waiting_for_mt5: "Warten auf MetaTrader 5 IPC...",
    status_balance_masked: "Kontostand: ••••   Kapital: ••••   Margin: ••••   Freie Margin: ••••   Margin-Level: ••••",
    status_pl_masked: "G/V: ••••",

    toolbox_btn_close_label: "Werkzeugkasten",
    toolbox_btn_close_hover: "Werkzeugkasten schließen (Ctrl+T)",
    toolbox_btn_open_label: "Werkzeugkasten",
    toolbox_btn_open_hover: "Werkzeugkasten öffnen (Ctrl+T)",
};

const SETTINGS: SettingsStrings = SettingsStrings {
    window_title: "Einstellungen",
    tab_general: "Allgemein",
    tab_theme: "Design",
    tab_chart: "Chart",
    tab_workspace: "Arbeitsbereich",
    tab_connection: "Verbindung",
    theme_heading: "Design",
    theme_dark_label: "Dunkel",
    theme_light_label: "Hell",
    font_label: "Schriftart:",
    font_default: "egui-Standard",
    font_size_label: "Schriftgröße:",
    language_heading: "Sprache",
    timezone_heading: "Zeitzone",
    timezone_auto: "Automatisch (PC-Zeitzone)",
    timezone_select_label: "Zeitzone:",
    chart_indicators_heading: "Chart & Indikatoren",
    style_label: "Stil:",
    style_bars: "Balken",
    style_candles: "Kerzen",
    style_line: "Linie",
    style_renko: "Renko",
    renko_brick_size_label: "Renko-Boxgröße:",
    renko_brick_size_hover: "Feste Preisgröße je Renko-Box. 0 für automatische Größe auf ATR-Basis.",
    renko_auto_hint: "(0 = Auto)",
    show_grid: "Gitter anzeigen",
    show_volume: "Volumen anzeigen",
    show_trade_lines: "Order-/Positionslinien anzeigen",
    show_bid_ask_lines: "Bid-/Ask-Preislinien anzeigen",
    hide_mt5_windows: "MT5-Fenster in der Taskleiste ausblenden",
    show_chart_ohlc: "OHLCV in der Chart-Kopfzeile anzeigen",
    show_chart_bid_ask: "Bid/Ask/Spread in der Chart-Kopfzeile anzeigen",
    chart_hover_mode: "Chart-Hover-Modus (Vergrößern beim Überfahren)",
    chart_hover_mode_hover: "In Layouts mit mehreren Charts wird der überfahrene Chart hervorgehoben und vergrößert.",
    chart_hover_style_hover: "Klassisch: vergrößert den überfahrenen Chart, die Nachbarn passen sich an. Popup: zeigt den überfahrenen Chart größer schwebend an, ohne andere Charts zu verkleinern.",
    hover_style_classic: "Klassisch",
    hover_style_popup: "Popup",
    chart_hover_deadzone_label: "Totzone zwischen Charts:",
    chart_hover_deadzone_hover: "Zusätzliche Pixel, die der Cursor über den Chartrand hinausgehen muss, bevor der Fokus zum Nachbarchart wechselt.",
    auto_scroll: "Auto-Scroll",
    chart_shift: "Chartverschiebung",
    workspace_panels_heading: "Bereiche im Arbeitsbereich",
    chart_tabs_heading: "Chart-Tabs",
    tab_size_label: "Größe",
    top_toolbar: "Obere Symbolleiste",
    left_drawing_toolbar: "Linke Zeichenleiste",
    bottom_status_bar: "Untere Statusleiste",
    bottom_toolbox: "Unterer Werkzeugkasten",
    wide_mode: "Breitbildmodus",
    wide_mode_hover: "Blendet die unten gewählten Leisten aus, um mehr Platz für den Chart zu schaffen; beim Überfahren des Rands erscheinen sie als schwebende Überlagerung.",
    wide_mode_hide_top: "Oben",
    wide_mode_hide_left: "Links",
    wide_mode_hide_right: "Rechts",
    bridge_engine_heading: "MT5-Bridge-Engine",
    privacy_heading: "Datenschutz",
    hide_sensitive_info: "Sensible Daten ausblenden",
    hide_sensitive_info_hover: "Blendet Kontostände, Kapital, Margin, Kontonummern/Server, Gewinne und Lotgrößen von Orders/Positionen in Menüs, Werkzeugkasten und Charts aus.",
    restricted_mode: "Eingeschränkter Modus (nur Charts)",
    restricted_mode_hover: "Wenn aktiv, ist das Öffnen, Platzieren, Ändern und Schließen von Orders/Positionen (Orderfenster, Schnellorder, Trade Setup, Werkzeugkasten, Chartlinien, Copy Trader) gesperrt. Zum Handeln deaktivieren.",
    restricted_warning: "Sie sind im eingeschränkten Modus (nur Charts). Deaktivieren Sie ihn in den Einstellungen, um Orders zu platzieren oder zu schließen.",
    restricted_open_settings: "Einstellungen öffnen",
    restricted_disclaimer_title: "Haftungsausschluss & Risikohinweis zum Handel",
    restricted_disclaimer_body: "Durch Deaktivieren des eingeschränkten Modus aktivieren Sie das Platzieren, Ändern und Schließen echter Orders, Schnellorder, Trade Setup, Orderlinien im Chart, Guardian und die Ausführung durch Copy Trader.\n\nAdvanced Meta UI wird \"WIE BESEHEN\" ohne jegliche Gewährleistung bereitgestellt. Der Handel mit Finanzinstrumenten ist mit hohen Risiken verbunden, und es können Software- oder Verbindungsprobleme auftreten. Die Autoren und Mitwirkenden übernehmen keine Verantwortung oder Haftung für finanzielle Verluste, Ausführungsfehler oder Schäden, die aus Ihrer Nutzung dieser Software entstehen.\n\nÜbernehmen Sie die volle Verantwortung und möchten Sie den eingeschränkten Modus deaktivieren?",
    restricted_disclaimer_accept: "Akzeptieren & Modus deaktivieren",
    restricted_disclaimer_decline: "Abbrechen (Modus beibehalten)",
    algo_trading_title: "Algo-Handel in MT5 deaktiviert",
    algo_trading_warning: "MetaTrader 5 hat die Order abgelehnt, weil der Algo-Handel (automatischer Handel) deaktiviert ist.\n\nÖffnen Sie Ihr MetaTrader-5-Terminal und klicken Sie in der oberen Symbolleiste auf \"Algo-Handel\" (oder drücken Sie Ctrl+E), bis die Schaltfläche grün ist, und versuchen Sie es erneut.",
    algo_trading_ok: "OK",
};

const ABOUT: AboutStrings = AboutStrings {
    window_title: "Über Advanced Meta UI",
    heading_version: "Advanced Meta UI v0.1.0",
    subtitle: "Nativer Rust-Desktop-Arbeitsbereich (eframe/egui) für MetaTrader 5",
    bullet_ipc: "• Native Rust-Named-Pipe-IPC zu MetaTrader 5 mit automatischem Python-Fallback",
    bullet_m45: "• Synthetischer 45m-Zeitrahmen, sauber aus 15m-Kerzen zusammengesetzt",
    bullet_sltp_drag: "• Interaktives Ziehen von SL-/TP-Linien und Erstellen vom Einstieg zum Stop",
    broker_line_masked: "Broker: ••••• | Konto #•••• | •••••",
};

const WELCOME: WelcomeStrings = WelcomeStrings {
    changelog_title_prefix: "Neuigkeiten",
    continue_btn: "Weiter",
    donation_title: "Advanced Meta UI unterstützen",
    donation_message: "Vielen Dank, dass Sie Advanced Meta UI nutzen! Wenn Ihnen die Software hilft und Sie die weitere Entwicklung und Verbesserung unterstützen möchten, freuen wir uns sehr über USDT-Spenden:",
    donation_network_note: "Bitte wählen Sie vor dem Senden unbedingt das passende Netzwerk.",
    copy_btn: "Kopieren",
    copied_btn: "Kopiert!",
    qr_btn: "QR",
    qr_hide_btn: "QR ausblenden",
    back_btn: "Zurück",
    close_btn: "Schließen",
    added_heading: "Neu",
    changed_heading: "Geändert",
    fixed_heading: "Behoben",
    added_items: &[
        "RSI- und MACD-Oszillatoren: RSI und MACD (12, 26, 9) in größenveränderbaren Unterfenstern über der Zeitleiste, mit einstellbaren Perioden, Farben und Linienstärken.",
        "Mehrsprachigkeit: 8 neue Sprachen, automatische Erkennung der Windows-Anzeigesprache beim ersten Start sowie Schriftartfilter und automatischer Wechsel je Sprache.",
        "Renderer-Benchmark & Performance-Tab: wgpu (DirectX 12 / Vulkan) neben OpenGL mit einmaligem Benchmark, neuer Tab Einstellungen -> Performance und Schalter für dynamische Indikatorberechnung.",
        "Update-Prüfung: Prüfung des Release-Datums bei GitHub Releases beim Start und Schaltfläche „Nach Updates suchen“ im Informationsbereich.",
        "Zeitzone & FX-Sitzungen: Automatischer oder manueller UTC-Versatz in den Einstellungen und Stundenmarken auf der FX-Sitzungs-Zeitleiste über den Nachrichten.",
        "Handelsaktionen im Chart & Teilschließung: SL/TP bei Mouseover, Schließen/Löschen per Rechts- oder Mittelklick auf Handelslinien und Teilschließung unter Handel im Werkzeugkasten mit Multi-Konto-Kopie.",
    ],
    changed_items: &[
        "Getrennte Konfigurationsdateien: workspace.json wurde in workspace.json, drawings.json, accounts.json und guardian.json aufgeteilt.",
        "Alarme, Symbolleiste & rechte Leiste: Alarme einheitlich auf „Crosses“ mit Aktiv/Passiv-Schaltern, Volumen zu den Indikatoren und Nachrichten-Schalter in die obere Leiste verschoben, Kalender-Tab entfernt, Multi-Konten und Guardian zwischen Information und Einstellungen.",
        "Obere Leiste im Fenstermodus: Zeiteinheiten werden zu einer Auswahlliste, die Leiste überlappt die Fenstersteuerung nicht mehr, und das Fenster lässt sich überall daran ziehen.",
        "Standards im eingeschränkten Modus: Multi-Konten und Guardian sind bei deaktiviertem eingeschränktem Modus nun standardmäßig aus.",
    ],
    fixed_items: &[
        "CPU- & Rendering-Leistung: drawings.json-Serialisierung im Leerlauf entfernt, Hintergrund-Neuzeichnungen begrenzt, Indikator-Cache und Linienausdünnung ergänzt, Kerzen-Nachladeschleife bei geschlossenem Markt behoben.",
        "Kerzenverlauf & Pipe-Stabilität: Timeouts für MT5-Pipe-Aufrufe, Kerzen-Cache mit Vorladen von 2.000 Kerzen, keine Abbrüche mehr beim Tabwechsel oder bei nicht verfügbaren Symbolen.",
        "Setup-Werkzeug, Werkzeugkasten & Oszillatoren: Der Auto-Modus auf der letzten Kerze wählt nun eine Market-Order; Mauszeiger über Tabs, Teilschließungs-Abgleich bei Multi-Konten und Grenzen der Fadenkreuz-Zeitmarke behoben.",
    ],
};

const ORDER_TICKET: OrderTicketStrings = OrderTicketStrings {
    volume_lots: "Volumen (Lots)",
    limit_stop_price: "Limit-/Stop-Preis",
    entry_price_hint: "Einstiegspreis",
    stop_loss: "Stop-Loss",
    take_profit: "Take-Profit",
    optional_hint: "Optional",
    primary_account_label: "Hauptkonto:",
    primary_account_hover: "Das Hauptkonto führt Einzelorders aus (bei deaktivierter Übertragung) und liefert das Referenzkapital im Modus Proportionales Kapital.",
    lot_label: "Lot:",
    sync_sltp_close: "SL/TP & Schließen über verknüpfte Konten synchronisieren",
    primary_btn: "Haupt",
    set_primary_btn: "Als Hauptkonto",
    sell_label: "VERKAUFEN",
    buy_label: "KAUFEN",
    need_login_hint: "Öffnen Sie MetaTrader 5 und melden Sie sich an, um Orders zu senden.",
};

const ACCOUNTS: AccountsStrings = AccountsStrings {
    auto_mt5_terminal: "Automatisches MT5-Terminal",
    scan_pipes_btn: "Pipes suchen",
    new_order_btn: "Neue Order (F9)",
    primary_account_heading: "Hauptkonto",
    primary_account_hint: "Chartdaten, Einzelorders & Referenz für Proportionales Kapital.",
    broadcast_checkbox: "Neue Orders an alle markierten senden",
    sync_sltp_checkbox: "SL/TP & Schließen verknüpft synchronisieren",
    auto_copy_checkbox: "Trades automatisch kopieren (Haupt -> Aktivierte)",
    copy_switch_label: "Multi-Konten (Hauptschalter)",
    copy_active: "AKTIV",
    copy_inactive: "INAKTIV",
    lot_mode_label: "Lot-Modus:",
    bridge_label: "Bridge:",
    no_terminals_hint: "Noch keine MT5-Terminals gefunden.",
    offline_badge: "Offline",
    set_as_primary_radio: "Als Hauptkonto",
    trade_enabled: "Aktiviert",
    trade_disabled: "Deaktiviert",
    tm_heading: "Trade-Abgleich",
    tm_src_tag: "Tag",
    tm_src_ticket: "Ticket-Abgleich",
    tm_non_matching: "Nicht zugeordnet",
    tm_blocked: "Ticket nicht zugeordnet — SL/TP-Sync blockiert",
    tm_match_btn: "Zuordnen",
    tm_unmatch_btn: "Trennen",
    tm_pick_primary: "Haupt-Ticket…",
    tm_pick_target: "Konto-Ticket…",
    tm_no_primary: "Keine Positionen im Hauptkonto.",
    create_account_hint: "Neuer Kontoordner (z. B. Konto 2)",
    create_account_btn: "MT5-Konto erstellen",
    lock_account_order: "Kontoreihenfolge sperren",
};

const WATCHLIST: WatchlistStrings = WatchlistStrings {
    filter_hint: "Symbole filtern...",
    add_hint: "Hinzufügen (z. B. US30)",
    empty_hint: "Watchlist leer. Fügen Sie oben ein Symbol hinzu.",
    market_watch_matches: "Treffer in der Marktübersicht:",
    col_symbol: "Symbol",
    col_bid: "Bid",
    col_ask: "Ask",
    col_spread: "Spread",
    col_change: "Änd. %",
};

const ALARMS: AlarmsStrings = AlarmsStrings {
    price_value_hint: "Preis / Wert",
    now_btn: "Jetzt",
    now_hover: "Mit aktuellem Kurs ausfüllen",
    note_hint: "Notiz (optional)",
    create_alarm_btn: "+ Alarm erstellen",
    sound_on: "Ton: Ein",
    sound_muted: "Ton: Stumm",
    sound_toggle_hover: "Benachrichtigungston für Alarme ein-/ausschalten",
    test_sound_btn: "Ton testen",
    test_sound_hover: "Alarmton abspielen",
    hide_triggered: "Ausgelösten Alarm im Chart ausblenden",
    show_line: "Alarmlinie im Chart zeichnen",
    line_style: "Linienstil",
    line_width: "Linienstärke",
    line_color: "Eigene Farbe",
    theme_default: "Design-Standard",
    no_alarms_hint: "Keine Alarme eingerichtet.",
    delete_alarm_hover: "Alarm löschen",
    armed_label: "Aktiv",
    paused_label: "Passiv",
};

const GUARDIAN: GuardianStrings = GuardianStrings {
    enable_guardian: "Guardian aktivieren",
    mode_label: "Modus:",
    mode_warning: "Warnung",
    mode_warning_hover: "Zeigt einen Verstoß an, stoppt den Handel aber nicht",
    mode_block: "Sperren",
    mode_block_hover: "Lehnt neue Orders während eines Verstoßes ab",
    disabled_hint: "Guardian ist deaktiviert.",
    all_clear: "Alles in Ordnung",
    blocked_heading: "Gesperrt:",
    warning_heading: "Warnung:",
    daily_loss_heading: "Tägliches Verlustlimit",
    enabled_checkbox: "Aktiviert",
    percent_label: "%",
    dollar_label: "$",
    daily_drawdown_heading: "Täglicher offener Drawdown",
    cooldown_heading: "Abkühlphase nach Gewinn",
    minutes_label: "Minuten:",
    require_sl_heading: "Stop-Loss vorschreiben",
    require_sl_hint: "Nur im Sperrmodus: Jede offene Position ohne SL wird ca. 60 s nach Erkennung geschlossen, zuvor wird eine Warnung protokolliert.",
    protect_sl_heading: "Stop-Loss schützen",
    protect_sl_hint: "Nur im Sperrmodus: Wird der SL einer bestehenden Position gelockert oder entfernt, setzt Guardian ihn auf den zuletzt genehmigten Wert zurück.",
    close_reason_breach: "ein tägliches Verlust-/Drawdown-Limit wurde überschritten",
    close_reason_no_sl: "innerhalb der Frist wurde kein Stop-Loss gesetzt",
    tray_show: "Anzeigen",
    tray_exit: "Beenden",
    tray_tooltip: "Advanced Meta UI (Guardian aktiv)",
    minimized_to_tray_log: "Guardian ist aktiv: in den Infobereich minimiert statt geschlossen. Zum Beenden \"Beenden\" im Symbol des Infobereichs wählen.",
};

const TOOLBOX: ToolboxStrings = ToolboxStrings {
    tab_trades: "Handel",
    tab_exposure: "Engagement",
    tab_history: "Historie",
    tab_news: "Nachrichten",
    tab_mailbox: "Postfach",
    tab_calendar: "Kalender",
    tab_alerts: "Alarme",
    tab_articles: "Artikel",
    tab_codebase: "Codebase",
    tab_experts: "Experten",
    tab_journal: "Journal",

    expand_panel_hover: "Unteren Bereich vergrößern",
    minimize_panel_hover: "Unteren Bereich minimieren",
    close_panel_hover: "Unteren Bereich schließen (Ctrl+T)",

    btn_save: "Speichern",
    btn_cancel: "Abbrechen",
    btn_edit: "Ändern",
    btn_close: "Schließen",
    btn_partial_close: "Teilw.",
    btn_delete: "Löschen",
    pending_label: "Pending",

    col_ticket: "Ticket",
    col_symbol: "Symbol",
    col_type: "Typ",
    col_lots: "Lots",
    col_open_price: "Eröffnung/Preis",
    col_current: "Aktuell",
    col_sl: "SL",
    col_tp: "TP",
    col_swap: "Swap",
    col_profit: "Gewinn",
    col_actions: "Aktionen",
    trades_empty: "Keine offenen Positionen oder Pending Orders",

    col_asset: "Asset",
    col_net_volume: "Nettovolumen",
    col_share_pct: "Anteil (%)",
    exposure_empty: "Noch keine Engagement-Daten.",

    today_label: "Heute",
    loading_label: "Laden...",
    refresh_btn: "Aktualisieren",
    col_time: "Zeit",
    col_entry: "Einstieg",
    col_price: "Preis",
    col_comm: "Komm.",
    col_comment: "Kommentar",
    deals_empty: "Keine abgeschlossenen Deals in diesem Zeitraum.",
    orders_empty: "Keine historischen Orders in diesem Zeitraum.",
    col_setup: "Erstellt",
    col_state: "Status",

    news_feed_label: "Marktnachrichten (Investing.com Forex RSS)",
    fetching_label: "Abrufen...",
    refresh_news_btn: "Nachrichten aktualisieren",
    col_published: "Veröffentlicht",
    col_headline: "Schlagzeile",
    col_source: "Quelle",
    news_empty: "Noch keine Nachrichten geladen.",

    mailbox_label: "Benachrichtigungen zu Konto, Ausführung & Alarmen",
    clear_mailbox_btn: "Postfach leeren",
    inbox_empty: "Der Posteingang ist leer.",

    currency_label: "Währung:",
    refresh_calendar_btn: "Kalender aktualisieren",
    col_date: "Datum",
    col_currency: "Währung",
    col_impact: "Wirkung",
    col_event: "Ereignis",
    col_forecast: "Prognose",
    col_previous: "Vorherig",
    calendar_empty: "Keine Kalenderereignisse für diesen Filter.",

    create_alert_btn: "+ Alarm erstellen",
    col_condition: "Bedingung",
    col_target: "Ziel",
    col_hits: "Treffer",
    col_last_triggered: "Zuletzt ausgelöst",
    col_note: "Notiz",
    col_action: "Aktion",
    alerts_empty: "Keine Preisalarme erstellt.",

    filter_label: "Filter:",
    browse_articles_link: "Alle MQL5-Artikel durchsuchen",
    col_category: "Kategorie",
    col_title: "Titel",
    col_summary: "Zusammenfassung",
    articles_empty: "Keine Artikel entsprechen dem Filter.",

    search_mql5_hint: "Lokales MQL5 durchsuchen...",
    rescan_mql5_btn: "MQL5-Ordner neu einlesen",
    codebase_link_label: "MQL5 CodeBase",
    col_name: "Name",
    col_relative_path: "Relativer Pfad",
    col_size: "Größe",
    col_modified: "Geändert",
    codebase_empty: "Keine lokalen MQL5-Dateien gefunden.",

    filter_logs_hint: "Protokolle filtern...",
    refresh_logs_btn: "Protokolle aktualisieren",
    col_message: "Meldung",
    logs_empty: "Keine Protokolleinträge.",
    experts_log_title: "MT5 MQL5\\Logs (Experten)",
    journal_log_title: "MT5-Journal & Bridge-Ereignisse",
};

const EVENTS: EventsStrings = EventsStrings {
    price_alert_mail_from: "Preisalarm",
    trade_execution_mail_subject: "Orderausführung",
};

const SETUP_MENU: SetupMenuStrings = SetupMenuStrings {
    new_order_f9: "Neue Order (F9)",
    reset_chart_view: "Chartansicht zurücksetzen",
    refresh: "Aktualisieren",
    clear_drawings: "Zeichnungen löschen",
    settings_ellipsis: "Einstellungen...",
    long_setup_label: "Long-Setup",
    short_setup_label: "Short-Setup",
    risk_label: "Risiko:",
    entry_label: "Einstieg:",
    sl_label: "SL:",
    tp_label: "TP:",
    split_entries_label: "Geteilte Einstiege:",
    extra_tps_label: "Zusätzliche TPs:",
    add_tp_btn: "+ TP hinzufügen",
    place_orders_btn: "Order(s) platzieren",
    delete_setup_btn: "Setup löschen",
    fetching_symbol_info: "Symbolinfo wird abgerufen...",
    type_label: "Typ:",
    lot: "Lot",
    lot_size_label: "Lotgröße",
};

pub(super) fn status_balance_line(
    balance: f64,
    currency: &str,
    equity: f64,
    margin: f64,
    free_margin: f64,
    margin_level: &str,
) -> String {
    format!(
        "Kontostand: {balance:.2} {currency}   Kapital: {equity:.2}   Margin: {margin:.2}   Freie Margin: {free_margin:.2}   Margin-Level: {margin_level}"
    )
}

pub(super) fn status_pl_line(profit: f64) -> String {
    let label = "G/V";
    if profit.abs() < 0.005 {
        format!("{label}: 0.00")
    } else {
        format!("{label}: {profit:+.2}")
    }
}

pub(super) fn settings_active_bridge_line(bridge_label: &str) -> String {
    format!("Aktive Haupt-Bridge: {bridge_label}")
}

pub(super) fn about_broker_line(broker: &str, account: i64, server: &str) -> String {
    format!("Broker: {broker} | Konto #{account} | {server}")
}

pub(super) fn about_terminal_line(terminal_path: &str) -> String {
    format!("Terminal: {terminal_path}")
}

pub(super) fn order_title(symbol: &str) -> String {
    format!("Order — {symbol}")
}

pub(super) fn send_to_all_enabled_label(enabled_n: usize, connected_n: usize) -> String {
    format!("An alle aktivierten senden ({enabled_n}/{connected_n})")
}

pub(super) fn account_row_masked(label: &str) -> String {
    format!("{label} (#••••, Kap. ••••)")
}

pub(super) fn account_row(label: &str, login: i64, equity: f64, currency: &str) -> String {
    format!("{label} (#{login}, Kap. {equity:.0} {currency})")
}

pub(super) fn account_row_offline(label: &str) -> String {
    format!("{label} (Offline)")
}

pub(super) fn auto_terminal_with_label(label: &str) -> String {
    format!("Auto ({label})")
}

pub(super) fn active_terminal_label(label: &str) -> String {
    format!("{label} [Aktiv]")
}

pub(super) fn generic_terminal_label(idx: usize) -> String {
    format!("Terminal {}", idx + 1)
}

pub(super) fn terminal_label_masked(label: &str) -> String {
    format!("{label} (#••••)")
}

pub(super) fn terminal_label_with_login(label: &str, login: i64) -> String {
    format!("{label} (#{login})")
}

pub(super) fn terminal_detail_masked(label: &str) -> String {
    format!("{label} (#•••• • Kap. ••••)")
}

pub(super) fn terminal_detail_with_equity(label: &str, login: i64, equity: f64, currency: &str) -> String {
    format!("{label} (#{login} • Kap. {equity:.0} {currency})")
}

pub(super) fn bridge_mode_switched_msg(mode_label: &str) -> String {
    format!("MT5-Bridge-Modus gewechselt -> {mode_label}")
}

pub(super) fn switching_terminal_msg(target: &str) -> String {
    format!("Terminal wird gewechselt zu {target}")
}

pub(super) fn auto_label() -> &'static str {
    "Auto"
}

pub(super) fn open_data_folder_failed_msg(err: &str) -> String {
    format!("Datenordner konnte nicht geöffnet werden: {err}")
}

pub(super) fn open_data_folder_opened_msg(path: &str) -> String {
    format!("Datenordner geöffnet: {path}")
}

pub(super) fn open_data_folder_opened_msg_masked() -> &'static str {
    "Datenordner geöffnet"
}

pub(super) fn metaeditor_not_found_msg() -> &'static str {
    "MetaEditor64.exe wurde im MT5-Installationsverzeichnis nicht gefunden."
}

pub(super) fn launch_metaeditor_failed_msg(err: &str) -> String {
    format!("MetaEditor konnte nicht gestartet werden: {err}")
}

pub(super) fn metaeditor_launched_msg() -> &'static str {
    "MetaQuotes Language Editor gestartet."
}

pub(super) fn account_identity_masked() -> &'static str {
    "#•••• • ••••• (1:••)"
}

pub(super) fn account_identity(login: i64, company: &str, leverage: i64) -> String {
    format!("#{login} • {company} (1:{leverage})")
}

pub(super) fn account_bal_eq_masked() -> &'static str {
    "Saldo •••• | Kap. ••••"
}

pub(super) fn account_bal_eq(balance: f64, equity: f64, currency: &str) -> String {
    format!("Saldo {balance:.2} | Kap. {equity:.2} {currency}")
}

pub(super) fn account_pos_pending_trade(positions: usize, pending: usize, trade_allowed_word: &str) -> String {
    format!("Pos.: {positions} | Pending: {pending} | Handel: {trade_allowed_word}")
}

pub(super) fn trade_match_summary(matched: usize, non: usize) -> String {
    format!("Zugeordnet: {matched} · Nicht zugeordnet: {non}")
}

pub(super) fn remove_from_watchlist_hover(sym: &str) -> String {
    format!("{sym} aus der Watchlist entfernen")
}

pub(super) fn remove_symbol_item(sym: &str) -> String {
    format!("{sym} entfernen")
}

pub(super) fn watchlist_row_hover(sym: &str, bid: &str, ask: &str) -> String {
    format!("{sym}  {bid} / {ask}")
}

pub(super) fn add_symbol_btn(sym: &str) -> String {
    format!("+ {sym}")
}

pub(super) fn alarm_hits_line(hits: u32, last_triggered: &str) -> String {
    format!("Treffer: {hits} ({last_triggered})")
}

pub(super) fn daily_loss_breach_desc(current: f64, limit: f64) -> String {
    format!("tägliches Verlustlimit erreicht (${current:.2} / ${limit:.2} Limit)")
}

pub(super) fn daily_drawdown_breach_desc(current: f64, limit: f64) -> String {
    format!("tägliches Drawdown-Limit erreicht (${current:.2} / ${limit:.2} Limit)")
}

pub(super) fn daily_loss_breach_desc_masked() -> &'static str {
    "tägliches Verlustlimit erreicht"
}

pub(super) fn daily_drawdown_breach_desc_masked() -> &'static str {
    "tägliches Drawdown-Limit erreicht"
}

pub(super) fn cooldown_breach_desc(mins: i64) -> String {
    format!("Abkühlphase nach Gewinn aktiv (noch {mins} Min.)")
}

pub(super) fn guardian_block_reason_msg(joined_breaches: &str) -> String {
    format!("Guardian: {joined_breaches}")
}

pub(super) fn no_sl_warning_msg(ticket: u64) -> String {
    format!(
        "Position #{ticket} hat keinen Stop-Loss -- sie wird in ca. 60 s automatisch geschlossen, wenn keiner gesetzt wird."
    )
}

pub(super) fn closing_position_msg(ticket: u64, reason_txt: &str) -> String {
    format!("Position #{ticket} wird geschlossen: {reason_txt}.")
}

pub(super) fn sl_reverted_msg(ticket: u64, sl: f64) -> String {
    format!(
        "Der Stop-Loss von Position #{ticket} wurde gelockert oder entfernt -- er wird auf ${sl:.5} zurückgesetzt."
    )
}

pub(super) fn realized_today_line(current: f64, limit: f64) -> String {
    let sign = if current < 0.0 { "-" } else { "" };
    let cur = current.abs();
    let lim = limit.abs();
    format!("Heute realisiert: {sign}${cur:.2}  (Limit -${lim:.2})")
}

pub(super) fn floating_drawdown_line(current: f64, limit: f64) -> String {
    let sign = if current < 0.0 { "-" } else { "" };
    let cur = current.abs();
    let lim = limit.abs();
    format!("Täglicher offener Drawdown: {sign}${cur:.2}  (Limit -${lim:.2})")
}

pub(super) fn realized_today_line_masked() -> &'static str {
    "Heute realisiert: ••••  (Limit ••••)"
}

pub(super) fn floating_drawdown_line_masked() -> &'static str {
    "Täglicher offener Drawdown: ••••  (Limit ••••)"
}

pub(super) fn cooldown_active_line(mins: u64, secs: u64) -> String {
    format!("Abkühlphase aktiv, noch {mins} Min. {secs} s")
}

pub(super) fn no_sl_countdown_line(ticket: u64, remaining: u64) -> String {
    format!("  #{ticket}: kein SL, Schließung in {remaining} s")
}

pub(super) fn trades_tab_label(count: usize) -> String {
    format!("Handel ({count})")
}

pub(super) fn mailbox_tab_label(count: usize) -> String {
    format!("Postfach ({count})")
}

pub(super) fn alerts_tab_label(count: usize) -> String {
    format!("Alarme ({count})")
}

pub(super) fn rate_col_header(currency: &str) -> String {
    format!("Kurs ({currency})")
}

pub(super) fn value_col_header(currency: &str) -> String {
    format!("Wert ({currency})")
}

pub(super) fn deals_tab_label(count: usize) -> String {
    format!("Deals ({count})")
}

pub(super) fn orders_tab_label(count: usize) -> String {
    format!("Orders ({count})")
}

pub(super) fn news_error_line(err: &str) -> String {
    format!("Nachrichtenfehler: {err}")
}

pub(super) fn calendar_error_line(err: &str) -> String {
    format!("Kalenderfehler: {err}")
}

pub(super) fn mail_from_line(from: &str, time: &str) -> String {
    format!("Von: {from} • {time}")
}

#[cfg(test)]
pub(super) fn trades_account_summary_masked() -> &'static str {
    "Kontostand: ••••   Kapital: ••••   Margin: ••••   Freie Margin: ••••   Margin-Level: ••••   Gewinn: ••••"
}

#[cfg(test)]
pub(super) fn trades_account_summary(
    balance: f64,
    currency: &str,
    equity: f64,
    margin: f64,
    free_margin: f64,
    margin_level: &str,
    profit: f64,
) -> String {
    format!(
        "Kontostand: {balance:.2} {currency}   Kapital: {equity:.2}   Margin: {margin:.2}   Freie Margin: {free_margin:.2}   Margin-Level: {margin_level}   Gewinn: {profit:+.2}"
    )
}

pub(super) fn history_totals_masked() -> &'static str {
    "Gewinn: ••••  Komm.: ••••  Swap: ••••  Netto: ••••"
}

pub(super) fn history_totals(profit: f64, comm: f64, swap: f64) -> String {
    format!(
        "Gewinn: {profit:+.2}  Komm.: {comm:.2}  Swap: {swap:.2}  Netto: {:+.2}",
        profit + comm + swap
    )
}

pub(super) fn alert_triggered_msg(symbol: &str, condition: &str, value: f64, bid: f64, ask: f64) -> String {
    format!("Alarm ausgelöst: {symbol} {condition} {value} (Bid {bid}, Ask {ask})")
}

pub(super) fn alert_triggered_mail_subject(symbol: &str) -> String {
    format!("{symbol}-Alarm ausgelöst")
}

pub(super) fn connected_account_msg(account: i64, broker: &str, trade_mode: &str, bridge_tag: &str) -> String {
    format!("Konto verbunden #{account} ({broker} • {trade_mode}) [{bridge_tag}]")
}

pub(super) fn connected_account_mail_body(
    server: &str,
    currency: &str,
    leverage: i64,
    terminal_path: &str,
) -> String {
    format!("Server: {server}\nWährung: {currency}\nHebel: 1:{leverage}\nTerminal: {terminal_path}")
}

pub(super) fn order_result_msg(ticket: u64, comment: &str, retcode: u32, price: f64) -> String {
    format!("Order #{ticket}: {comment} (retcode={retcode}, Preis={price})")
}

pub(super) fn order_executed_subject(ticket: u64) -> String {
    format!("Order ausgeführt #{ticket}")
}

pub(super) fn order_rejected_subject(retcode: u32) -> String {
    format!("Order abgelehnt ({retcode})")
}

pub(super) fn multi_log_tag(label: &str) -> String {
    format!("Multi • {label}")
}

pub(super) fn chart_layout_label(layout: crate::chart::ChartLayout) -> &'static str {
    use crate::chart::ChartLayout;
    match layout {
        ChartLayout::Single => "1 Chart",
        ChartLayout::TwoColumns => "2 Charts (nebeneinander)",
        ChartLayout::TwoRows => "2 Charts (übereinander)",
        ChartLayout::Three => "3 Charts (2+1)",
        ChartLayout::FourGrid => "4 Charts (2x2)",
        ChartLayout::Five => "5 Charts (3+2)",
        ChartLayout::SixGrid => "6 Charts (2x3)",
        ChartLayout::Seven => "7 Charts (4+3)",
        ChartLayout::EightGrid => "8 Charts (2x4)",
    }
}

pub(super) fn chart_layout_short_label(layout: crate::chart::ChartLayout) -> &'static str {
    use crate::chart::ChartLayout;
    match layout {
        ChartLayout::Single => "1",
        ChartLayout::TwoColumns => "2 Sp.",
        ChartLayout::TwoRows => "2 Z.",
        ChartLayout::Three => "3",
        ChartLayout::FourGrid => "4 (2x2)",
        ChartLayout::Five => "5",
        ChartLayout::SixGrid => "6 (2x3)",
        ChartLayout::Seven => "7",
        ChartLayout::EightGrid => "8 (2x4)",
    }
}

pub(super) fn pause_alarm_label(price: &str) -> String {
    format!("Alarm pausieren ({price})")
}

pub(super) fn arm_alarm_label(price: &str) -> String {
    format!("Alarm aktivieren ({price})")
}

pub(super) fn delete_alarm_label(price: &str) -> String {
    format!("Alarm löschen ({price})")
}

pub(super) fn add_alarm_at_label(price: &str) -> String {
    format!("Alarm bei {price} hinzufügen")
}

pub(super) fn drawing_tool_label(tool: crate::drawings::DrawingTool) -> &'static str {
    use crate::drawings::DrawingTool;
    match tool {
        DrawingTool::ExtendedLine => "Verlängerte Linie",
        DrawingTool::HorizontalRay => "Horizontaler Strahl",
        DrawingTool::CrossLine => "Kreuzlinie",
        DrawingTool::FibExtension => "Fibonacci-Extension",
        DrawingTool::PriceRange => "Preisspanne",
        DrawingTool::Ellipse => "Ellipse",
        DrawingTool::Triangle => "Dreieck",
        DrawingTool::ArrowLine => "Pfeil",
        DrawingTool::TextNote => "Textnotiz",
        DrawingTool::Cursor => "Fadenkreuz / Auswählen (Esc)",
        DrawingTool::TrendLine => "Trendlinie",
        DrawingTool::Ray => "Strahl",
        DrawingTool::HorizontalLine => "Horizontale Linie",
        DrawingTool::VerticalLine => "Vertikale Linie",
        DrawingTool::Channel => "Parallelkanal",
        DrawingTool::FibRetracement => "Fibonacci-Retracement",
        DrawingTool::Rectangle => "Rechteckzone",
        DrawingTool::Brush => "Pinsel",
        DrawingTool::Measure => "Messen / Lineal",
        DrawingTool::LongSetup => "Long-Setup",
        DrawingTool::ShortSetup => "Short-Setup",
        DrawingTool::Highlighter => "Textmarker",
        DrawingTool::Callout => "Sprechblase",
    }
}

pub(super) fn drawing_group_name(group: usize) -> &'static str {
    ["Linien", "Fibonacci", "Formen", "Pinsel", "Text", "Prognose & Messung"][group]
}

pub(super) fn drawing_note_default() -> &'static str {
    "Text"
}

pub(super) fn drawing_lock_tool_hover() -> &'static str {
    "Im Zeichenmodus bleiben (Werkzeug sperren)"
}

pub(super) fn drawing_toggle_all_hover(currently_shown: bool) -> &'static str {
    match currently_shown {
        true => "Alle Zeichnungen ausblenden",
        false => "Alle Zeichnungen anzeigen",
    }
}

pub(super) fn drawing_remove_selected_hover() -> &'static str {
    "Ausgewählte Zeichnung entfernen (Del)"
}

pub(super) fn drawing_remove_all_hover(count: usize) -> String {
    format!("Alle Zeichnungen entfernen ({count})")
}

pub(super) fn drawing_magnifier_hover(currently_on: bool) -> &'static str {
    match currently_on {
        true => "Lupe ausblenden",
        false => "Lupe anzeigen (Details eines kleineren Zeitrahmens am Cursor)",
    }
}

pub(super) fn drawing_magnet_hover(currently_on: bool) -> &'static str {
    match currently_on {
        true => "Magnetmodus: EIN (Einrasten auf OHLC — Ctrl halten zum Deaktivieren)",
        false => "Magnetmodus: AUS (Ctrl halten, um auf Kerzen-OHLC einzurasten)",
    }
}

pub(super) fn transparency_hover(currently_on: bool) -> &'static str {
    match currently_on {
        true => "Transparenz: EIN (Rechtsklick für Optionen)",
        false => "Transparenz: AUS (Rechtsklick für Optionen)",
    }
}

pub(super) fn transparency_menu_labels() -> [&'static str; 3] {
    ["Transparenz (im Vordergrund)", "Deckkraft", "Klicks durchlassen (Ctrl+Shift+F12)"]
}

pub(super) fn chart_search_ticker_hint() -> &'static str {
    "Symbol suchen..."
}

pub(super) fn chart_add_alarm_hint() -> &'static str {
    "Alarm hinzufügen"
}

pub(super) fn chart_set_stop_tag(is_tp: bool) -> &'static str {
    match is_tp {
        true => "TP SETZEN",
        false => "SL SETZEN",
    }
}

pub(super) fn chart_loading_history_badge() -> &'static str {
    "[Historie wird geladen...]"
}

pub(super) fn chart_close_section_hover() -> &'static str {
    "Chartbereich schließen"
}

pub(super) fn quick_order_open_hover() -> &'static str {
    "Schnellorder"
}

pub(super) fn quick_order_close_hover() -> &'static str {
    "Schnellorder einklappen"
}

pub(super) fn quick_order_lots_hover() -> &'static str {
    "Lotgröße (ziehen oder eingeben)"
}

pub(super) fn quick_order_sell() -> &'static str {
    "VERKAUFEN"
}

pub(super) fn quick_order_buy() -> &'static str {
    "KAUFEN"
}

pub(super) fn chart_retry_load_btn() -> &'static str {
    "Erneut laden"
}

pub(super) fn chart_waiting_for_candles(symbol: &str, timeframe: &str) -> String {
    format!("Warten auf {symbol}-Kerzen ({timeframe})...\nStellen Sie sicher, dass MetaTrader 5 läuft.")
}

pub(super) fn chart_timed_out_loading(symbol: &str, timeframe: &str) -> String {
    format!(
        "Zeitüberschreitung beim Laden der {symbol}-Kerzen ({timeframe}).\nKlicken Sie auf \"Erneut laden\" oder prüfen Sie MetaTrader 5."
    )
}

pub(super) fn chart_auto_pill_label() -> &'static str {
    "AUTO"
}

pub(super) fn chart_market_closed_label() -> &'static str {
    "Geschlossen"
}

pub(super) fn chart_magnifier_loading(timeframe: &str) -> String {
    format!("{timeframe} wird geladen...")
}

pub(super) fn chart_magnifier_no_data(timeframe: &str) -> String {
    format!("Keine {timeframe}-Daten")
}

pub(super) fn broadcast_lot_mode_label(same_lot: bool) -> &'static str {
    match same_lot {
        true => "Gleiches Lot für alle",
        false => "Proportionales Kapital",
    }
}
