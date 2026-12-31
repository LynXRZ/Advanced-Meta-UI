//! Italian translation tables and formatted strings (MetaTrader 5 Italian terminology).

use super::*;

const AGENDA: AgendaStrings = AgendaStrings {
    months: [
        "Gennaio", "Febbraio", "Marzo", "Aprile", "Maggio", "Giugno", "Luglio", "Agosto",
        "Settembre", "Ottobre", "Novembre", "Dicembre",
    ],
    weekdays: ["Lun", "Mar", "Mer", "Gio", "Ven", "Sab", "Dom"],
    prev_month: "Mese precedente",
    next_month: "Mese successivo",
    today: "Oggi",
    load_failed: "Impossibile caricare lo storico, nuovo tentativo a breve",
    net_pnl: "P/L NETTO MENSILE",
    total_win: "PROFITTO LORDO",
    total_loss: "PERDITA LORDA",
    trading_days: "giorni di trading",
    trades: "operazioni",
    win_days: "Giorni positivi",
    loss_days: "Giorni negativi",
    no_trades: "Nessuna operazione in questo giorno",
    realized: "Realizzato",
    floating: "Fluttuante",
    return_label: "Rendimento",
    performance: "PERFORMANCE",
    win_rate: "Percentuale vincite",
    wins: "Vincenti",
    losses: "Perdenti",
    breakeven: "In pareggio",
    profit_factor: "Fattore di profitto",
    expectancy: "Profitto atteso",
    risk_reward: "Rischio / rendimento",
    avg_win: "Vincita media",
    avg_loss: "Perdita media",
    best_trade: "Operazione migliore",
    worst_trade: "Operazione peggiore",
    max_drawdown: "Drawdown massimo",
    sharpe: "Indice di Sharpe",
    tip_profit_factor: "Profitto lordo / perdita lorda",
    tip_expectancy: "P/L netto (con commissioni e swap) per operazione chiusa",
    tip_risk_reward: "Vincita media / perdita media",
    tip_max_drawdown: "Calo maggiore da un picco del P/L realizzato di questo mese",
    tip_sharpe: "P/L giornaliero sui giorni di trading, annualizzato (√252), tasso privo di rischio 0",
};

const NEWS: NewsStrings = NewsStrings {
    refresh: "Aggiorna",
    loading: "Caricamento notizie...",
    updated: "Aggiornato",
    failed: "Impossibile caricare le notizie",
    high: "Alto",
    medium: "Medio",
    low: "Basso",
    symbol_only: "Solo simbolo del grafico",
    show_past: "Mostra notizie passate",
    search: "Valuta o evento...",
    show_on_chart: "Mostra notizie sul grafico",
    sound_alert: "Suono 5 min prima di alto impatto",
    no_events: "Nessun evento corrispondente",
    countdown: "tra {}",
    actual: "Eff.",
    forecast: "Prev.",
    previous: "Prec.",
};

const TAGS: LogTagStrings = LogTagStrings {
    guardian: "Guardian",
    bridge: "Bridge",
    mt5_ipc: "MT5 IPC",
    system: "Sistema",
    tools: "Strumenti",
    alert: "Avviso",
    trade: "Trade",
    worker: "Worker",
};

const MENU: MenuStrings = MenuStrings {
    file: "File",
    file_new_chart: "Nuovo Grafico",
    file_more_symbols: "Altri Simboli",
    file_open_deleted: "Apri Eliminati",
    file_no_closed_charts: "Nessun grafico chiuso",
    file_profiles: "Profili",
    file_default: "Predefinito",
    file_save_as: "Salva con nome...",
    file_remove: "Rimuovi",
    file_close: "Chiudi",
    file_save: "Salva",
    file_save_as_picture: "Salva come Immagine...",
    file_open_data_folder: "Apri Cartella Dati",
    file_print_setup: "Imposta Stampa...",
    file_print_preview: "Anteprima di Stampa",
    file_print: "Stampa...",
    file_switch_primary_account: "Cambia Conto Principale",
    file_auto_mt5_terminal: "Terminale MT5 Automatico",
    file_login_to_trade_account: "Accedi al Conto di Trading...",
    file_exit: "Esci",

    view: "Visualizza",
    view_theme: "Tema",
    view_dark_theme: "Tema Scuro",
    view_light_theme: "Tema Chiaro",
    view_languages: "Lingue",
    view_toolbars: "Barre degli Strumenti",
    view_standard_timeframes: "Standard / Periodi",
    view_line_studies: "Studi Lineari (Strumenti di Disegno)",
    view_status_bar: "Barra di Stato",
    view_charts_bar: "Barra dei Grafici",
    view_symbols: "Simboli",
    view_depth_of_market: "Profondità di Mercato",
    view_market_watch: "Osservazione Mercato",
    view_multi_account_pipes: "Pipe Multi-Conto",
    view_data_window: "Finestra Dati",
    view_navigator: "Navigatore",
    view_toolbox: "Casella Strumenti",
    view_strategy_tester: "Tester Strategie",
    view_full_screen: "Schermo Intero",

    insert: "Inserisci",
    insert_indicators: "Indicatori",
    insert_trend: "Tendenza",
    insert_ma_ema20: "Media Mobile (EMA 20)",
    insert_ma_ema50: "Media Mobile (EMA 50)",
    insert_bollinger_bands: "Bande di Bollinger",
    insert_ichimoku: "Ichimoku Kinko Hyo",
    insert_parabolic_sar: "Parabolic SAR",
    insert_oscillators: "Oscillatori",
    insert_rsi: "Indice di Forza Relativa (RSI)",
    insert_macd: "MACD",
    insert_stochastic: "Oscillatore Stocastico",
    insert_cci: "Commodity Channel Index (CCI)",
    insert_volumes: "Volumi",
    insert_volumes_histogram: "Volumi (Istogramma)",
    insert_accum_dist: "Accumulazione/Distribuzione",
    insert_money_flow_index: "Money Flow Index",
    insert_bill_williams: "Bill Williams",
    insert_alligator: "Alligator",
    insert_awesome_oscillator: "Awesome Oscillator",
    insert_fractals: "Frattali",
    insert_custom: "Personalizzati",
    insert_no_custom_indicators: "Nessun indicatore personalizzato caricato",
    insert_objects: "Oggetti",
    insert_lines: "Linee",
    insert_vertical_line: "Linea Verticale",
    insert_horizontal_line: "Linea Orizzontale",
    insert_trendline: "Linea di Tendenza",
    insert_ray: "Raggio",
    insert_channels: "Canali",
    insert_equidistant_channel: "Canale Equidistante",
    insert_linear_regression_channel: "Canale di Regressione Lineare",
    insert_gann: "Gann",
    insert_gann_line: "Linea di Gann",
    insert_gann_fan: "Ventaglio di Gann",
    insert_gann_grid: "Griglia di Gann",
    insert_fibonacci: "Fibonacci",
    insert_fib_retracement: "Ritracciamento di Fibonacci",
    insert_fib_expansion: "Espansione di Fibonacci",
    insert_shapes: "Forme",
    insert_rectangle: "Rettangolo",
    insert_triangle: "Triangolo",
    insert_ellipse: "Ellisse",
    insert_arrows: "Frecce",
    insert_arrow_up: "Freccia Su",
    insert_arrow_down: "Freccia Giù",
    insert_check_sign: "Segno di Spunta",
    insert_experts: "Expert",
    insert_run_inside_mt5: "Eseguire nel terminale MT5",
    insert_scripts: "Script",

    charts: "Grafici",
    charts_indicator_list: "Lista Indicatori",
    charts_ema20: "EMA 20",
    charts_ema50: "EMA 50",
    charts_volumes: "Volumi",
    charts_object_list: "Lista Oggetti",
    charts_delete_all_objects: "Elimina Tutti gli Oggetti",
    charts_bar_chart: "Grafico a Barre",
    charts_candlesticks: "Candele Giapponesi",
    charts_line_chart: "Grafico a Linee",
    charts_renko_chart: "Renko",
    charts_timeframes: "Periodi",
    charts_m45_synthetic: "45m (Sintetico)",
    charts_templates: "Modelli",
    charts_save_template: "Salva Modello...",
    charts_load_template: "Carica Modello...",
    charts_remove_template: "Rimuovi Modello",
    charts_grid: "Griglia",
    charts_auto_scroll: "Scorrimento Automatico",
    charts_chart_shift: "Spostamento Grafico",
    charts_trade_levels: "Livelli di Trading (Ingresso / SL / TP)",
    charts_zoom_in: "Ingrandisci",
    charts_zoom_out: "Riduci",
    charts_reset_view: "Ripristina Scala / Vista",
    charts_step_by_step: "Passo dopo Passo",
    charts_refresh: "Aggiorna",
    charts_properties: "Proprietà...",

    tools: "Strumenti",
    tools_new_order: "Nuovo Ordine",
    tools_global_variables: "Variabili Globali",
    tools_metaquotes_editor: "Editor del Linguaggio MetaQuotes",
    tools_task_manager: "Gestione Attività",
    tools_settings: "Impostazioni...",

    window: "Finestra",
    window_chart_layout: "Disposizione Grafici (1-8)",
    window_show_all_panels: "Mostra Tutti i Pannelli",
    window_focus_chart_only: "Modalità Focus Grafico (Nascondi Barre Laterali)",

    help: "Guida",
    help_topics: "Argomenti della Guida",
    help_video_guides: "Guide Video",
    help_mql5_docs: "Documentazione MQL5",
    help_mql5_community: "MQL5 Community",
    help_check_updates: "Controlla Aggiornamenti",
    help_about: "Informazioni...",

    titlebar_close: "Chiudi",
    titlebar_restore: "Ripristina",
    titlebar_maximize: "Ingrandisci",
    titlebar_minimize: "Riduci a icona",
};

const SHELL: ShellStrings = ShellStrings {
    toolbar_news: "Notizie",
    toolbar_orders: "Ordini",
    toolbar_charts_label: "Grafici:",
    toolbar_layout_hover: "Dividi la schermata dei grafici in 1-8 sezioni indipendenti",
    tf_bar_hover: "Clic destro per personalizzare i periodi",
    tf_bar_title: "Periodi nella barra superiore",
    tf_bar_add: "Aggiungi",
    tf_bar_add_hint: "3m, 2h, 2d",
    tf_bar_normal: "Normale (riga di pulsanti)",
    tf_bar_small: "Compatta (menu a tendina)",

    rail_watchlist_hover: "Watchlist (Ctrl+M)",
    rail_drawings_hover: "Disegni",
    rail_indicators_hover: "Indicatori",
    rail_alarms_hover: "Avvisi / Avvisi di Prezzo",
    rail_accounts_hover: "Pipe MT5 Multi-Conto (Trading Simultaneo)",
    rail_guardian_hover: "Guardian (Protezione dalle Perdite del Conto)",
    rail_agenda_hover: "Agenda (Calendario P/L Giornaliero)",
    drawer_agenda_title: "AGENDA",
    rail_news_hover: "Notizie (Calendario Economico)",
    drawer_news_title: "NOTIZIE",

    drawer_watchlist_title: "WATCHLIST",
    drawer_drawings_title: "DISEGNI",
    drawer_indicators_title: "INDICATORI",
    drawer_alarms_title: "AVVISI",
    drawer_accounts_title: "MULTI-CONTO",
    drawer_guardian_title: "GUARDIAN",
    drawer_collapse_hover: "Comprimi pannello",

    status_mt5_connected: "MT5 Connesso",
    status_waiting_for_mt5: "In attesa dell'IPC di MetaTrader 5...",
    status_balance_masked: "Bilancio: ••••   Equità: ••••   Margine: ••••   Margine Libero: ••••   Livello Margine: ••••",
    status_pl_masked: "P/L: ••••",

    toolbox_btn_close_label: "Strumenti",
    toolbox_btn_close_hover: "Chiudi Casella Strumenti (Ctrl+T)",
    toolbox_btn_open_label: "Strumenti",
    toolbox_btn_open_hover: "Apri Casella Strumenti (Ctrl+T)",
};

const SETTINGS: SettingsStrings = SettingsStrings {
    window_title: "Impostazioni",
    tab_general: "Generale",
    tab_theme: "Tema",
    tab_chart: "Grafico",
    tab_workspace: "Area di lavoro",
    tab_connection: "Connessione",
    theme_heading: "Tema",
    theme_dark_label: "Scuro",
    theme_light_label: "Chiaro",
    font_label: "Carattere:",
    font_default: "Predefinito egui",
    font_size_label: "Dimensione carattere:",
    language_heading: "Lingua",
    timezone_heading: "Fuso orario",
    timezone_auto: "Automatico (fuso orario del PC)",
    timezone_select_label: "Fuso orario:",
    chart_indicators_heading: "Grafico e Indicatori",
    style_label: "Stile:",
    style_bars: "Barre",
    style_candles: "Candele",
    style_line: "Linea",
    style_renko: "Renko",
    renko_brick_size_label: "Dimensione mattone Renko:",
    renko_brick_size_hover: "Ampiezza di prezzo fissa per ogni mattone Renko. Imposta 0 per il calcolo automatico basato su ATR.",
    renko_auto_hint: "(0 = Auto)",
    show_grid: "Mostra griglia",
    show_volume: "Mostra volume",
    show_trade_lines: "Mostra linee di ordini / posizioni",
    show_bid_ask_lines: "Mostra linee dei prezzi Bid / Ask",
    hide_mt5_windows: "Nascondi le finestre MT5 dalla barra delle applicazioni",
    show_chart_ohlc: "Mostra OHLCV nell'intestazione del grafico",
    show_chart_bid_ask: "Mostra Bid/Ask/Spread nell'intestazione del grafico",
    chart_hover_mode: "Modalità hover grafico (espandi al passaggio)",
    chart_hover_mode_hover: "Nelle disposizioni con più grafici, il passaggio del mouse evidenzia ed espande il grafico attivo.",
    chart_hover_style_hover: "Classico: espande il grafico sotto il cursore mentre quelli vicini si adattano. Popup: mostra il grafico ingrandito in primo piano senza ridurre gli altri.",
    hover_style_classic: "Classico",
    hover_style_popup: "Popup",
    chart_hover_deadzone_label: "Zona morta tra grafici:",
    chart_hover_deadzone_hover: "Pixel aggiuntivi che il cursore deve superare oltre il bordo di un grafico prima di passare al grafico adiacente.",
    auto_scroll: "Scorrimento automatico",
    chart_shift: "Spostamento grafico",
    workspace_panels_heading: "Pannelli dell'area di lavoro",
    chart_tabs_heading: "Schede dei grafici",
    tab_size_label: "Dimensione",
    top_toolbar: "Barra degli strumenti superiore",
    left_drawing_toolbar: "Barra di disegno sinistra",
    bottom_status_bar: "Barra di stato inferiore",
    bottom_toolbox: "Casella strumenti inferiore",
    wide_mode: "Modalità estesa",
    wide_mode_hover: "Nasconde le barre selezionate qui sotto per massimizzare lo spazio del grafico; avvicinando il cursore al bordo riappaiono in sovrimpressione.",
    wide_mode_hide_top: "Alto",
    wide_mode_hide_left: "Sinistra",
    wide_mode_hide_right: "Destra",
    bridge_engine_heading: "Motore Bridge MT5",
    privacy_heading: "Privacy",
    hide_sensitive_info: "Nascondi informazioni sensibili",
    hide_sensitive_info_hover: "Nasconde bilanci, equità, margine, ID/server dei conti, profitti e lotti di ordini/posizioni in menu, casella strumenti e grafici.",
    restricted_mode: "Modalità limitata (solo grafici)",
    restricted_mode_hover: "Se attiva, è bloccato aprire, inviare, modificare e chiudere ordini/posizioni (finestra ordine, Ordine Rapido, Trade Setup, casella strumenti, linee sul grafico, Copy Trader). Disattivala per fare trading.",
    restricted_warning: "Sei in Modalità limitata (solo grafici). Disattivala nelle Impostazioni per inviare o chiudere ordini.",
    restricted_open_settings: "Apri Impostazioni",
    restricted_disclaimer_title: "Esclusione di responsabilità e avviso di rischio",
    restricted_disclaimer_body: "Disattivando la Modalità limitata, abiliti l'invio reale di ordini, la modifica, la chiusura, l'Ordine Rapido, il Trade Setup, le linee degli ordini sul grafico, Guardian e l'esecuzione del Copy Trader.\n\nAdvanced Meta UI è fornito \"COSÌ COM'È\", senza alcuna garanzia. Il trading di strumenti finanziari comporta un rischio elevato e possono verificarsi problemi software o di connettività. Gli autori e i collaboratori non si assumono alcuna responsabilità per perdite finanziarie, errori di esecuzione o danni derivanti dall'uso di questo software.\n\nAccetti la piena responsabilità e vuoi disattivare la Modalità limitata?",
    restricted_disclaimer_accept: "Accetta e disattiva la Modalità limitata",
    restricted_disclaimer_decline: "Annulla (mantieni la Modalità limitata)",
    algo_trading_title: "Algo Trading disattivato in MT5",
    algo_trading_warning: "MetaTrader 5 ha rifiutato l'ordine perché l'Algo Trading (trading automatico) è disattivato.\n\nApri il terminale MetaTrader 5 e clicca su \"Algo Trading\" nella barra degli strumenti superiore (o premi Ctrl+E) finché non diventa verde, poi riprova.",
    algo_trading_ok: "OK",
};

const ABOUT: AboutStrings = AboutStrings {
    window_title: "Informazioni su Advanced Meta UI",
    heading_version: "Advanced Meta UI v0.1.0",
    subtitle: "Area di lavoro desktop MetaTrader 5 nativa in Rust (eframe/egui)",
    bullet_ipc: "• IPC Named Pipe nativo in Rust verso MetaTrader 5 con ripiego automatico su Python",
    bullet_m45: "• Periodo sintetico 45m aggregato in modo pulito dalle barre a 15m",
    bullet_sltp_drag: "• Trascinamento interattivo delle linee SL / TP e creazione dello stop dall'ingresso",
    broker_line_masked: "Broker: ••••• | Conto #•••• | •••••",
};

const WELCOME: WelcomeStrings = WelcomeStrings {
    changelog_title_prefix: "Novità",
    continue_btn: "Continua",
    donation_title: "Sostieni Advanced Meta UI",
    donation_message: "Grazie per aver scelto Advanced Meta UI! Se trovi utile questo software e vuoi sostenerne lo sviluppo e il miglioramento, le donazioni in USDT sono molto apprezzate:",
    donation_network_note: "Prima di inviare, assicurati di selezionare la rete corrispondente.",
    copy_btn: "Copia",
    copied_btn: "Copiato!",
    qr_btn: "QR",
    qr_hide_btn: "Nascondi QR",
    back_btn: "Indietro",
    close_btn: "Chiudi",
    added_heading: "Aggiunte",
    changed_heading: "Modifiche",
    fixed_heading: "Correzioni",
    added_items: &[
        "Oscillatori RSI e MACD: RSI e MACD (12, 26, 9) in riquadri ridimensionabili sopra la barra del tempo, con periodi, colori e spessori personalizzabili.",
        "Supporto multilingua: 8 nuove lingue, rilevamento automatico della lingua di Windows al primo avvio, filtro e cambio automatico del font per lingua.",
        "Benchmark grafico e scheda Performance: wgpu (DirectX 12 / Vulkan) accanto a OpenGL con un test unico, nuova scheda Impostazioni -> Performance e opzione di calcolo dinamico degli indicatori.",
        "Controllo aggiornamenti: verifica all'avvio della data di rilascio su GitHub Releases e pulsante Controlla Aggiornamenti nel pannello Informazioni.",
        "Fuso orario e sessioni FX: scostamento UTC automatico o manuale nelle Impostazioni e tacche orarie sulla linea delle sessioni FX sopra le Notizie.",
        "Azioni sul grafico e chiusura parziale: SL/TP al passaggio del mouse, chiusura/annullamento con clic destro o centrale sulle linee e chiusura parziale nelle operazioni della casella strumenti con copia multi-conto.",
    ],
    changed_items: &[
        "Configurazione divisa: workspace.json è separato in workspace.json, drawings.json, accounts.json e guardian.json.",
        "Avvisi, barra strumenti e barra destra: avvisi uniformati su «Crosses» con interruttori Attivo/Passivo, Volume spostato negli Indicatori e Notizie nella barra superiore, scheda Calendario rimossa, Multi-conto e Guardian tra Informazioni e Impostazioni.",
        "Barra superiore in finestra: i timeframe si raccolgono in un menu a tendina, la barra non copre più i controlli della finestra e permette di trascinarla da qualsiasi punto.",
        "Predefiniti della modalità limitata: Multi-conto e Guardian sono ora disattivati di default quando la modalità limitata è disattivata.",
    ],
    fixed_items: &[
        "Prestazioni CPU e grafica: rimossa la serializzazione di drawings.json a riposo, limitati i ridisegni in background, aggiunte cache degli indicatori e semplificazione delle linee, corretto il ciclo di ricarica candele a mercato chiuso.",
        "Storico candele e stabilità: timeout sulle chiamate pipe MT5, cache con precaricamento di 2.000 candele, niente più disconnessioni al cambio scheda o con simboli non disponibili.",
        "Strumento Setup, casella strumenti e oscillatori: la modalità Auto sull'ultima candela usa un ordine a mercato; corretti il cursore sulle schede, la sincronizzazione delle chiusure parziali multi-conto e i limiti dell'etichetta oraria del mirino.",
    ],
};

const ORDER_TICKET: OrderTicketStrings = OrderTicketStrings {
    volume_lots: "Volume (Lotti)",
    limit_stop_price: "Prezzo Limit / Stop",
    entry_price_hint: "Prezzo di ingresso",
    stop_loss: "Stop Loss",
    take_profit: "Take Profit",
    optional_hint: "Facoltativo",
    primary_account_label: "Conto Principale:",
    primary_account_hover: "Il conto principale esegue gli ordini singoli (con Trasmissione disattivata) e fornisce l'Equità di riferimento in modalità Equità Proporzionale.",
    lot_label: "Lotto:",
    sync_sltp_close: "Sincronizza SL/TP e chiusura tra conti collegati",
    primary_btn: "Principale",
    set_primary_btn: "Rendi principale",
    sell_label: "VENDI",
    buy_label: "COMPRA",
    need_login_hint: "Apri MetaTrader 5 ed effettua l'accesso per inviare ordini.",
};

const ACCOUNTS: AccountsStrings = AccountsStrings {
    auto_mt5_terminal: "Terminale MT5 Automatico",
    scan_pipes_btn: "Scansiona pipe",
    new_order_btn: "Nuovo Ordine (F9)",
    primary_account_heading: "Conto Principale",
    primary_account_hint: "Feed del grafico, ordini singoli e riferimento per l'Equità Proporzionale.",
    broadcast_checkbox: "Invia i nuovi ordini a tutti i selezionati",
    sync_sltp_checkbox: "Sincronizza SL/TP e chiusura tra collegati",
    auto_copy_checkbox: "Copia automatica (Principale -> Abilitati)",
    copy_switch_label: "Multi-conto (interruttore generale)",
    copy_active: "ATTIVO",
    copy_inactive: "INATTIVO",
    lot_mode_label: "Modalità lotti:",
    bridge_label: "Bridge:",
    no_terminals_hint: "Nessun terminale MT5 ancora rilevato.",
    offline_badge: "Offline",
    set_as_primary_radio: "Rendi principale",
    trade_enabled: "Abilitato",
    trade_disabled: "Disabilitato",
    tm_heading: "Sistema di abbinamento operazioni",
    tm_src_tag: "Tag",
    tm_src_ticket: "Ticket abbinato",
    tm_non_matching: "Non abbinati",
    tm_blocked: "Ticket non abbinato — sincronizzazione SL/TP bloccata",
    tm_match_btn: "Abbina",
    tm_unmatch_btn: "Scollega",
    tm_pick_primary: "Ticket principale…",
    tm_pick_target: "Ticket del conto…",
    tm_no_primary: "Nessuna posizione sul conto principale.",
    create_account_hint: "Nuova cartella conto (es. Conto 2)",
    create_account_btn: "Crea conto MT5",
    lock_account_order: "Blocca ordine dei conti",
};

const WATCHLIST: WatchlistStrings = WatchlistStrings {
    filter_hint: "Filtra simboli...",
    add_hint: "Aggiungi (es. US30)",
    empty_hint: "Watchlist vuota. Aggiungi un simbolo qui sopra.",
    market_watch_matches: "Corrispondenze in Osservazione Mercato:",
    col_symbol: "Simbolo",
    col_bid: "Bid",
    col_ask: "Ask",
    col_spread: "Spread",
    col_change: "Var. %",
};

const ALARMS: AlarmsStrings = AlarmsStrings {
    price_value_hint: "Prezzo / Valore",
    now_btn: "Ora",
    now_hover: "Compila con la quotazione attuale",
    note_hint: "Nota (facoltativa)",
    create_alarm_btn: "+ Crea Avviso",
    sound_on: "Suono: Attivo",
    sound_muted: "Suono: Muto",
    sound_toggle_hover: "Attiva/disattiva il suono di notifica degli avvisi",
    test_sound_btn: "Prova suono",
    test_sound_hover: "Riproduci il suono dell'avviso",
    hide_triggered: "Nascondi dal grafico l'avviso se scattato",
    show_line: "Disegna la linea dell'avviso sul grafico",
    line_style: "Stile linea",
    line_width: "Spessore linea",
    line_color: "Colore personalizzato",
    theme_default: "Predefinito del tema",
    no_alarms_hint: "Nessun avviso configurato.",
    delete_alarm_hover: "Elimina avviso",
    armed_label: "Attivo",
    paused_label: "Passivo",
};

const GUARDIAN: GuardianStrings = GuardianStrings {
    enable_guardian: "Abilita Guardian",
    mode_label: "Modalità:",
    mode_warning: "Avvertimento",
    mode_warning_hover: "Segnala una violazione ma non ferma il trading",
    mode_block: "Blocco",
    mode_block_hover: "Rifiuta l'invio di nuovi ordini finché la violazione persiste",
    disabled_hint: "Guardian è disattivato.",
    all_clear: "Tutto regolare",
    blocked_heading: "Bloccato:",
    warning_heading: "Attenzione:",
    daily_loss_heading: "Limite di perdita giornaliera",
    enabled_checkbox: "Abilitato",
    percent_label: "%",
    dollar_label: "$",
    daily_drawdown_heading: "Drawdown fluttuante giornaliero",
    cooldown_heading: "Pausa dopo una vincita",
    minutes_label: "Minuti:",
    require_sl_heading: "Stop Loss obbligatorio",
    require_sl_hint: "Solo in modalità Blocco: ogni posizione aperta senza SL viene chiusa circa 60 s dopo il rilevamento, previo avvertimento registrato nel log.",
    protect_sl_heading: "Proteggi Stop Loss",
    protect_sl_hint: "Solo in modalità Blocco: se lo SL di una posizione esistente viene allentato o rimosso, Guardian ripristina l'ultimo valore approvato.",
    close_reason_breach: "è stato superato un limite giornaliero di perdita/drawdown",
    close_reason_no_sl: "non è stato impostato uno stop loss entro il periodo di tolleranza",
    tray_show: "Mostra",
    tray_exit: "Esci",
    tray_tooltip: "Advanced Meta UI (Guardian attivo)",
    minimized_to_tray_log: "Guardian è attivo: la finestra è stata ridotta nell'area di notifica invece di chiudersi. Usa Esci dall'icona nell'area di notifica per terminare.",
};

const TOOLBOX: ToolboxStrings = ToolboxStrings {
    tab_trades: "Operazioni",
    tab_exposure: "Esposizione",
    tab_history: "Storico",
    tab_news: "Notizie",
    tab_mailbox: "Posta",
    tab_calendar: "Calendario",
    tab_alerts: "Avvisi",
    tab_articles: "Articoli",
    tab_codebase: "Code Base",
    tab_experts: "Expert",
    tab_journal: "Diario",

    expand_panel_hover: "Espandi pannello inferiore",
    minimize_panel_hover: "Riduci pannello inferiore",
    close_panel_hover: "Chiudi pannello inferiore (Ctrl+T)",

    btn_save: "Salva",
    btn_cancel: "Annulla",
    btn_edit: "Modifica",
    btn_close: "Chiudi",
    btn_partial_close: "Parziale",
    btn_delete: "Elimina",
    pending_label: "In sospeso",

    col_ticket: "Ticket",
    col_symbol: "Simbolo",
    col_type: "Tipo",
    col_lots: "Lotti",
    col_open_price: "Apertura/Prezzo",
    col_current: "Attuale",
    col_sl: "SL",
    col_tp: "TP",
    col_swap: "Swap",
    col_profit: "Profitto",
    col_actions: "Azioni",
    trades_empty: "Nessuna posizione aperta o ordine pendente",

    col_asset: "Asset",
    col_net_volume: "Volume netto",
    col_share_pct: "Quota (%)",
    exposure_empty: "Ancora nessun dato sull'esposizione.",

    today_label: "Oggi",
    loading_label: "Caricamento...",
    refresh_btn: "Aggiorna",
    col_time: "Orario",
    col_entry: "Entrata",
    col_price: "Prezzo",
    col_comm: "Comm.",
    col_comment: "Commento",
    deals_empty: "Nessun affare chiuso in questo periodo.",
    orders_empty: "Nessun ordine storico in questo periodo.",
    col_setup: "Inserito",
    col_state: "Stato",

    news_feed_label: "Notizie di mercato (Investing.com Forex RSS)",
    fetching_label: "Recupero...",
    refresh_news_btn: "Aggiorna notizie",
    col_published: "Pubblicato",
    col_headline: "Titolo",
    col_source: "Fonte",
    news_empty: "Nessuna notizia ancora caricata.",

    mailbox_label: "Notifiche su conto, esecuzioni e avvisi",
    clear_mailbox_btn: "Svuota posta",
    inbox_empty: "La posta in arrivo è vuota.",

    currency_label: "Valuta:",
    refresh_calendar_btn: "Aggiorna calendario",
    col_date: "Data",
    col_currency: "Valuta",
    col_impact: "Impatto",
    col_event: "Evento",
    col_forecast: "Previsione",
    col_previous: "Precedente",
    calendar_empty: "Nessun evento del calendario corrisponde al filtro.",

    create_alert_btn: "+ Crea Avviso",
    col_condition: "Condizione",
    col_target: "Obiettivo",
    col_hits: "Scatti",
    col_last_triggered: "Ultimo scatto",
    col_note: "Nota",
    col_action: "Azione",
    alerts_empty: "Nessun avviso di prezzo creato.",

    filter_label: "Filtro:",
    browse_articles_link: "Sfoglia tutti gli articoli MQL5",
    col_category: "Categoria",
    col_title: "Titolo",
    col_summary: "Sommario",
    articles_empty: "Nessun articolo corrisponde al filtro.",

    search_mql5_hint: "Cerca in MQL5 locale...",
    rescan_mql5_btn: "Riscansiona cartella MQL5",
    codebase_link_label: "MQL5 CodeBase",
    col_name: "Nome",
    col_relative_path: "Percorso relativo",
    col_size: "Dimensione",
    col_modified: "Modificato",
    codebase_empty: "Nessun file MQL5 locale trovato.",

    filter_logs_hint: "Filtra log...",
    refresh_logs_btn: "Aggiorna log",
    col_message: "Messaggio",
    logs_empty: "Nessuna voce nel log.",
    experts_log_title: "MT5 MQL5\\Logs (Expert)",
    journal_log_title: "Diario MT5 ed eventi del Bridge",
};

const EVENTS: EventsStrings = EventsStrings {
    price_alert_mail_from: "Avviso di prezzo",
    trade_execution_mail_subject: "Esecuzione operazione",
};

const SETUP_MENU: SetupMenuStrings = SetupMenuStrings {
    new_order_f9: "Nuovo Ordine (F9)",
    reset_chart_view: "Ripristina vista grafico",
    refresh: "Aggiorna",
    clear_drawings: "Cancella disegni",
    settings_ellipsis: "Impostazioni...",
    long_setup_label: "Setup Long",
    short_setup_label: "Setup Short",
    risk_label: "Rischio:",
    entry_label: "Ingresso:",
    sl_label: "SL:",
    tp_label: "TP:",
    split_entries_label: "Ingressi frazionati:",
    extra_tps_label: "TP aggiuntivi:",
    add_tp_btn: "+ Aggiungi TP",
    place_orders_btn: "Invia ordine/i",
    delete_setup_btn: "Elimina setup",
    fetching_symbol_info: "Recupero informazioni sul simbolo...",
    type_label: "Tipo:",
    lot: "Lotto",
    lot_size_label: "Dimensione lotto",
};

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
        title: "Ricerca simbolo",
        hint: "Digita un simbolo...",
        no_matches: "Nessun simbolo corrispondente",
        current: "ATTUALE",
        navigate: "Naviga",
        switch: "Cambia",
        close: "Chiudi",
    },
    timeframe_search: TimeframeSearchStrings {
        title: "Cambia periodo",
        unsupported: "non supportato",
        minute: ("minuto", "minuti"),
        hour: ("ora", "ore"),
        day: ("giorno", "giorni"),
        week: ("settimana", "settimane"),
        month: ("mese", "mesi"),
    },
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
        "Bilancio: {balance:.2} {currency}   Equità: {equity:.2}   Margine: {margin:.2}   Margine Libero: {free_margin:.2}   Livello Margine: {margin_level}"
    )
}

pub(super) fn status_pl_line(profit: f64) -> String {
    let label = "P/L";
    if profit.abs() < 0.005 {
        format!("{label}: 0.00")
    } else {
        format!("{label}: {profit:+.2}")
    }
}

pub(super) fn settings_active_bridge_line(bridge_label: &str) -> String {
    format!("Bridge principale attivo: {bridge_label}")
}

pub(super) fn about_broker_line(broker: &str, account: i64, server: &str) -> String {
    format!("Broker: {broker} | Conto #{account} | {server}")
}

pub(super) fn about_terminal_line(terminal_path: &str) -> String {
    format!("Terminale: {terminal_path}")
}

pub(super) fn order_title(symbol: &str) -> String {
    format!("Ordine — {symbol}")
}

pub(super) fn send_to_all_enabled_label(enabled_n: usize, connected_n: usize) -> String {
    format!("Invia a tutti gli abilitati ({enabled_n}/{connected_n})")
}

pub(super) fn account_row_masked(label: &str) -> String {
    format!("{label} (#••••, Eq ••••)")
}

pub(super) fn account_row(label: &str, login: i64, equity: f64, currency: &str) -> String {
    format!("{label} (#{login}, Eq {equity:.0} {currency})")
}

pub(super) fn account_row_offline(label: &str) -> String {
    format!("{label} (Offline)")
}

pub(super) fn auto_terminal_with_label(label: &str) -> String {
    format!("Automatico ({label})")
}

pub(super) fn active_terminal_label(label: &str) -> String {
    format!("{label} [Attivo]")
}

pub(super) fn generic_terminal_label(idx: usize) -> String {
    format!("Terminale {}", idx + 1)
}

pub(super) fn terminal_label_masked(label: &str) -> String {
    format!("{label} (#••••)")
}

pub(super) fn terminal_label_with_login(label: &str, login: i64) -> String {
    format!("{label} (#{login})")
}

pub(super) fn terminal_detail_masked(label: &str) -> String {
    format!("{label} (#•••• • Eq ••••)")
}

pub(super) fn terminal_detail_with_equity(label: &str, login: i64, equity: f64, currency: &str) -> String {
    format!("{label} (#{login} • Eq {equity:.0} {currency})")
}

pub(super) fn bridge_mode_switched_msg(mode_label: &str) -> String {
    format!("Modalità bridge MT5 cambiata -> {mode_label}")
}

pub(super) fn switching_terminal_msg(target: &str) -> String {
    format!("Passaggio al terminale {target}")
}

pub(super) fn auto_label() -> &'static str {
    "Automatico"
}

pub(super) fn open_data_folder_failed_msg(err: &str) -> String {
    format!("Impossibile aprire la cartella dati: {err}")
}

pub(super) fn open_data_folder_opened_msg(path: &str) -> String {
    format!("Cartella dati aperta: {path}")
}

pub(super) fn open_data_folder_opened_msg_masked() -> &'static str {
    "Cartella dati aperta"
}

pub(super) fn metaeditor_not_found_msg() -> &'static str {
    "MetaEditor64.exe non trovato nella cartella di installazione di MT5."
}

pub(super) fn launch_metaeditor_failed_msg(err: &str) -> String {
    format!("Impossibile avviare MetaEditor: {err}")
}

pub(super) fn metaeditor_launched_msg() -> &'static str {
    "Editor del Linguaggio MetaQuotes avviato."
}

pub(super) fn account_identity_masked() -> &'static str {
    "#•••• • ••••• (1:••)"
}

pub(super) fn account_identity(login: i64, company: &str, leverage: i64) -> String {
    format!("#{login} • {company} (1:{leverage})")
}

pub(super) fn account_bal_eq_masked() -> &'static str {
    "Bil •••• | Eq ••••"
}

pub(super) fn account_bal_eq(balance: f64, equity: f64, currency: &str) -> String {
    format!("Bil {balance:.2} | Eq {equity:.2} {currency}")
}

pub(super) fn account_pos_pending_trade(positions: usize, pending: usize, trade_allowed_word: &str) -> String {
    format!("Pos: {positions} | Pendenti: {pending} | Trading: {trade_allowed_word}")
}

pub(super) fn trade_match_summary(matched: usize, non: usize) -> String {
    format!("Abbinati: {matched} · Non abbinati: {non}")
}

pub(super) fn remove_from_watchlist_hover(sym: &str) -> String {
    format!("Rimuovi {sym} dalla watchlist")
}

pub(super) fn remove_symbol_item(sym: &str) -> String {
    format!("Rimuovi {sym}")
}

pub(super) fn watchlist_row_hover(sym: &str, bid: &str, ask: &str) -> String {
    format!("{sym}  {bid} / {ask}")
}

pub(super) fn add_symbol_btn(sym: &str) -> String {
    format!("+ {sym}")
}

pub(super) fn alarm_hits_line(hits: u32, last_triggered: &str) -> String {
    format!("Scatti: {hits} ({last_triggered})")
}

pub(super) fn daily_loss_breach_desc(current: f64, limit: f64) -> String {
    format!("limite di perdita giornaliera raggiunto (${current:.2} / limite ${limit:.2})")
}

pub(super) fn daily_drawdown_breach_desc(current: f64, limit: f64) -> String {
    format!("limite di drawdown giornaliero raggiunto (${current:.2} / limite ${limit:.2})")
}

pub(super) fn daily_loss_breach_desc_masked() -> &'static str {
    "limite di perdita giornaliera raggiunto"
}

pub(super) fn daily_drawdown_breach_desc_masked() -> &'static str {
    "limite di drawdown giornaliero raggiunto"
}

pub(super) fn cooldown_breach_desc(mins: i64) -> String {
    format!("pausa dopo una vincita attiva ({mins} min rimanenti)")
}

pub(super) fn guardian_block_reason_msg(joined_breaches: &str) -> String {
    format!("Guardian: {joined_breaches}")
}

pub(super) fn no_sl_warning_msg(ticket: u64) -> String {
    format!(
        "La posizione #{ticket} non ha uno stop loss -- verrà chiusa automaticamente tra circa 60 s se non ne viene impostato uno."
    )
}

pub(super) fn closing_position_msg(ticket: u64, reason_txt: &str) -> String {
    format!("Chiusura della posizione #{ticket}: {reason_txt}.")
}

pub(super) fn sl_reverted_msg(ticket: u64, sl: f64) -> String {
    format!(
        "Lo stop loss della posizione #{ticket} è stato allentato o rimosso -- ripristino a ${sl:.5}."
    )
}

pub(super) fn realized_today_line(current: f64, limit: f64) -> String {
    let sign = if current < 0.0 { "-" } else { "" };
    let cur = current.abs();
    let lim = limit.abs();
    format!("Realizzato oggi: {sign}${cur:.2}  (limite -${lim:.2})")
}

pub(super) fn floating_drawdown_line(current: f64, limit: f64) -> String {
    let sign = if current < 0.0 { "-" } else { "" };
    let cur = current.abs();
    let lim = limit.abs();
    format!("Drawdown fluttuante giornaliero: {sign}${cur:.2}  (limite -${lim:.2})")
}

pub(super) fn realized_today_line_masked() -> &'static str {
    "Realizzato oggi: ••••  (limite ••••)"
}

pub(super) fn floating_drawdown_line_masked() -> &'static str {
    "Drawdown fluttuante giornaliero: ••••  (limite ••••)"
}

pub(super) fn cooldown_active_line(mins: u64, secs: u64) -> String {
    format!("Pausa attiva, {mins} min {secs} s rimanenti")
}

pub(super) fn no_sl_countdown_line(ticket: u64, remaining: u64) -> String {
    format!("  #{ticket}: senza SL, chiusura tra {remaining} s")
}

pub(super) fn trades_tab_label(count: usize) -> String {
    format!("Operazioni ({count})")
}

pub(super) fn mailbox_tab_label(count: usize) -> String {
    format!("Posta ({count})")
}

pub(super) fn alerts_tab_label(count: usize) -> String {
    format!("Avvisi ({count})")
}

pub(super) fn rate_col_header(currency: &str) -> String {
    format!("Tasso ({currency})")
}

pub(super) fn value_col_header(currency: &str) -> String {
    format!("Valore ({currency})")
}

pub(super) fn deals_tab_label(count: usize) -> String {
    format!("Affari ({count})")
}

pub(super) fn orders_tab_label(count: usize) -> String {
    format!("Ordini ({count})")
}

pub(super) fn news_error_line(err: &str) -> String {
    format!("Errore notizie: {err}")
}

pub(super) fn calendar_error_line(err: &str) -> String {
    format!("Errore calendario: {err}")
}

pub(super) fn mail_from_line(from: &str, time: &str) -> String {
    format!("Da: {from} • {time}")
}

#[cfg(test)]
pub(super) fn trades_account_summary_masked() -> &'static str {
    "Bilancio: ••••   Equità: ••••   Margine: ••••   Margine Libero: ••••   Livello Margine: ••••   Profitto: ••••"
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
        "Bilancio: {balance:.2} {currency}   Equità: {equity:.2}   Margine: {margin:.2}   Margine Libero: {free_margin:.2}   Livello Margine: {margin_level}   Profitto: {profit:+.2}"
    )
}

pub(super) fn history_totals_masked() -> &'static str {
    "Profitto: ••••  Comm: ••••  Swap: ••••  Netto: ••••"
}

pub(super) fn history_totals(profit: f64, comm: f64, swap: f64) -> String {
    format!(
        "Profitto: {profit:+.2}  Comm: {comm:.2}  Swap: {swap:.2}  Netto: {:+.2}",
        profit + comm + swap
    )
}

pub(super) fn alert_triggered_msg(symbol: &str, condition: &str, value: f64, bid: f64, ask: f64) -> String {
    format!("Avviso scattato: {symbol} {condition} {value} (Bid {bid}, Ask {ask})")
}

pub(super) fn alert_triggered_mail_subject(symbol: &str) -> String {
    format!("Avviso {symbol} scattato")
}

pub(super) fn connected_account_msg(account: i64, broker: &str, trade_mode: &str, bridge_tag: &str) -> String {
    format!("Conto collegato #{account} ({broker} • {trade_mode}) [{bridge_tag}]")
}

pub(super) fn connected_account_mail_body(
    server: &str,
    currency: &str,
    leverage: i64,
    terminal_path: &str,
) -> String {
    format!("Server: {server}\nValuta: {currency}\nLeva: 1:{leverage}\nTerminale: {terminal_path}")
}

pub(super) fn order_result_msg(ticket: u64, comment: &str, retcode: u32, price: f64) -> String {
    format!("Ordine #{ticket}: {comment} (retcode={retcode}, prezzo={price})")
}

pub(super) fn order_executed_subject(ticket: u64) -> String {
    format!("Ordine eseguito #{ticket}")
}

pub(super) fn order_rejected_subject(retcode: u32) -> String {
    format!("Ordine rifiutato ({retcode})")
}

pub(super) fn multi_log_tag(label: &str) -> String {
    format!("Multi • {label}")
}

pub(super) fn chart_layout_label(layout: crate::chart::ChartLayout) -> &'static str {
    use crate::chart::ChartLayout;
    match layout {
        ChartLayout::Single => "1 Grafico",
        ChartLayout::TwoColumns => "2 Grafici (affiancati)",
        ChartLayout::TwoRows => "2 Grafici (sovrapposti)",
        ChartLayout::Three => "3 Grafici (2+1)",
        ChartLayout::FourGrid => "4 Grafici (2x2)",
        ChartLayout::Five => "5 Grafici (3+2)",
        ChartLayout::SixGrid => "6 Grafici (2x3)",
        ChartLayout::Seven => "7 Grafici (4+3)",
        ChartLayout::EightGrid => "8 Grafici (2x4)",
    }
}

pub(super) fn chart_layout_short_label(layout: crate::chart::ChartLayout) -> &'static str {
    use crate::chart::ChartLayout;
    match layout {
        ChartLayout::Single => "1",
        ChartLayout::TwoColumns => "2 Col.",
        ChartLayout::TwoRows => "2 Righe",
        ChartLayout::Three => "3",
        ChartLayout::FourGrid => "4 (2x2)",
        ChartLayout::Five => "5",
        ChartLayout::SixGrid => "6 (2x3)",
        ChartLayout::Seven => "7",
        ChartLayout::EightGrid => "8 (2x4)",
    }
}

pub(super) fn pause_alarm_label(price: &str) -> String {
    format!("Sospendi avviso ({price})")
}

pub(super) fn arm_alarm_label(price: &str) -> String {
    format!("Attiva avviso ({price})")
}

pub(super) fn delete_alarm_label(price: &str) -> String {
    format!("Elimina avviso ({price})")
}

pub(super) fn add_alarm_at_label(price: &str) -> String {
    format!("Aggiungi avviso a {price}")
}

pub(super) fn drawing_tool_label(tool: crate::drawings::DrawingTool) -> &'static str {
    use crate::drawings::DrawingTool;
    match tool {
        DrawingTool::ExtendedLine => "Linea estesa",
        DrawingTool::HorizontalRay => "Raggio orizzontale",
        DrawingTool::CrossLine => "Linea a croce",
        DrawingTool::FibExtension => "Estensione di Fibonacci",
        DrawingTool::PriceRange => "Intervallo di prezzo",
        DrawingTool::Ellipse => "Ellisse",
        DrawingTool::Triangle => "Triangolo",
        DrawingTool::ArrowLine => "Freccia",
        DrawingTool::TextNote => "Nota di testo",
        DrawingTool::Cursor => "Mirino / Seleziona (Esc)",
        DrawingTool::TrendLine => "Linea di tendenza",
        DrawingTool::Ray => "Raggio",
        DrawingTool::HorizontalLine => "Linea orizzontale",
        DrawingTool::VerticalLine => "Linea verticale",
        DrawingTool::Channel => "Canale parallelo",
        DrawingTool::FibRetracement => "Ritracciamento di Fibonacci",
        DrawingTool::Rectangle => "Zona rettangolare",
        DrawingTool::Brush => "Pennello",
        DrawingTool::Measure => "Misura / Righello",
        DrawingTool::LongSetup => "Setup Long",
        DrawingTool::ShortSetup => "Setup Short",
        DrawingTool::Highlighter => "Evidenziatore",
        DrawingTool::Callout => "Fumetto",
    }
}

pub(super) fn drawing_group_name(group: usize) -> &'static str {
    let names = ["Linee", "Fibonacci", "Forme", "Pennelli", "Testo", "Previsione e misura"];
    names[group]
}

pub(super) fn drawing_note_default() -> &'static str {
    "Testo"
}

pub(super) fn drawing_lock_tool_hover() -> &'static str {
    "Resta in modalità disegno (blocca strumento)"
}

pub(super) fn drawing_toggle_all_hover(currently_shown: bool) -> &'static str {
    match currently_shown {
        true => "Nascondi tutti i disegni",
        false => "Mostra tutti i disegni",
    }
}

pub(super) fn drawing_remove_selected_hover() -> &'static str {
    "Rimuovi il disegno selezionato (Del)"
}

pub(super) fn drawing_remove_all_hover(count: usize) -> String {
    format!("Rimuovi tutti i disegni ({count})")
}

pub(super) fn drawing_magnifier_hover(currently_on: bool) -> &'static str {
    match currently_on {
        true => "Nascondi lente",
        false => "Mostra lente (dettaglio del periodo inferiore vicino al cursore)",
    }
}

pub(super) fn drawing_magnet_hover(currently_on: bool) -> &'static str {
    match currently_on {
        true => "Modalità magnete: ATTIVA (aggancio a OHLC — tieni premuto Ctrl per disattivare)",
        false => "Modalità magnete: DISATTIVATA (tieni premuto Ctrl per agganciare all'OHLC della candela)",
    }
}

pub(super) fn transparency_hover(currently_on: bool) -> &'static str {
    match currently_on {
        true => "Trasparenza: ATTIVA (clic destro per le opzioni)",
        false => "Trasparenza: DISATTIVATA (clic destro per le opzioni)",
    }
}

pub(super) fn transparency_menu_labels() -> [&'static str; 3] {
    ["Trasparenza (in primo piano)", "Opacità", "Click passante (Ctrl+Shift+F12)"]
}

pub(super) fn chart_search_ticker_hint() -> &'static str {
    "Cerca simbolo..."
}

pub(super) fn chart_add_alarm_hint() -> &'static str {
    "Aggiungi avviso"
}

pub(super) fn chart_set_stop_tag(is_tp: bool) -> &'static str {
    match is_tp {
        true => "IMPOSTA TP",
        false => "IMPOSTA SL",
    }
}

pub(super) fn chart_loading_history_badge() -> &'static str {
    "[Caricamento storico...]"
}

pub(super) fn chart_close_section_hover() -> &'static str {
    "Chiudi sezione grafico"
}

pub(super) fn quick_order_open_hover() -> &'static str {
    "Ordine rapido"
}

pub(super) fn quick_order_close_hover() -> &'static str {
    "Comprimi ordine rapido"
}

pub(super) fn quick_order_lots_hover() -> &'static str {
    "Dimensione lotto (trascina o digita)"
}

pub(super) fn quick_order_sell() -> &'static str {
    "VENDI"
}

pub(super) fn quick_order_buy() -> &'static str {
    "COMPRA"
}

pub(super) fn chart_retry_load_btn() -> &'static str {
    "Riprova"
}

pub(super) fn chart_waiting_for_candles(symbol: &str, timeframe: &str) -> String {
    format!("In attesa delle candele {symbol} ({timeframe})...\nAssicurati che MetaTrader 5 sia in esecuzione.")
}

pub(super) fn chart_timed_out_loading(symbol: &str, timeframe: &str) -> String {
    format!(
        "Tempo scaduto nel caricamento delle candele {symbol} ({timeframe}).\nClicca su Riprova o controlla MetaTrader 5."
    )
}

pub(super) fn chart_auto_pill_label() -> &'static str {
    "AUTO"
}

pub(super) fn chart_market_closed_label() -> &'static str {
    "Chiuso"
}

pub(super) fn chart_magnifier_loading(timeframe: &str) -> String {
    format!("Caricamento {timeframe}...")
}

pub(super) fn chart_magnifier_no_data(timeframe: &str) -> String {
    format!("Nessun dato {timeframe}")
}

pub(super) fn broadcast_lot_mode_label(same_lot: bool) -> &'static str {
    match same_lot {
        true => "Stesso lotto su tutti",
        false => "Equità proporzionale",
    }
}
