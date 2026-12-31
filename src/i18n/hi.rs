//! Hindi translations, using the transliterated terms common on Indian trading platforms.

use super::*;

const AGENDA: AgendaStrings = AgendaStrings {
    months: [
        "जनवरी", "फ़रवरी", "मार्च", "अप्रैल", "मई", "जून", "जुलाई", "अगस्त", "सितंबर",
        "अक्टूबर", "नवंबर", "दिसंबर",
    ],
    weekdays: ["सोम", "मंगल", "बुध", "गुरु", "शुक्र", "शनि", "रवि"],
    prev_month: "पिछला महीना",
    next_month: "अगला महीना",
    today: "आज",
    load_failed: "इतिहास लोड नहीं हो सका, जल्द ही फिर कोशिश होगी",
    net_pnl: "मासिक शुद्ध लाभ/हानि",
    total_win: "कुल लाभ",
    total_loss: "कुल हानि",
    trading_days: "ट्रेडिंग दिन",
    trades: "ट्रेड",
    win_days: "लाभ वाले दिन",
    loss_days: "हानि वाले दिन",
    no_trades: "इस दिन कोई ट्रेड नहीं",
    realized: "वास्तविक",
    floating: "फ़्लोटिंग",
    return_label: "रिटर्न",
    performance: "प्रदर्शन",
    win_rate: "विन रेट",
    wins: "लाभ वाले",
    losses: "हानि वाले",
    breakeven: "ब्रेकईवन",
    profit_factor: "प्रॉफ़िट फ़ैक्टर",
    expectancy: "अपेक्षित लाभ",
    risk_reward: "जोखिम / लाभ",
    avg_win: "औसत लाभ",
    avg_loss: "औसत हानि",
    best_trade: "सबसे अच्छा ट्रेड",
    worst_trade: "सबसे खराब ट्रेड",
    max_drawdown: "अधिकतम ड्रॉडाउन",
    sharpe: "शार्प अनुपात",
    tip_profit_factor: "कुल लाभ / कुल हानि",
    tip_expectancy: "प्रति बंद ट्रेड शुद्ध लाभ/हानि (कमीशन और स्वैप सहित)",
    tip_risk_reward: "औसत लाभ / औसत हानि",
    tip_max_drawdown: "इस महीने वास्तविक लाभ/हानि के शिखर से सबसे बड़ी गिरावट",
    tip_sharpe: "ट्रेडिंग दिनों का दैनिक लाभ/हानि, वार्षिक आधार पर (√252), जोखिम-मुक्त दर 0",
};

const NEWS: NewsStrings = NewsStrings {
    refresh: "रीफ़्रेश करें",
    loading: "समाचार लोड हो रहे हैं...",
    updated: "अपडेट किया गया",
    failed: "समाचार लोड नहीं हो सके",
    high: "उच्च",
    medium: "मध्यम",
    low: "निम्न",
    symbol_only: "केवल चार्ट का सिंबल",
    show_past: "बीते समाचार दिखाएँ",
    search: "मुद्रा या इवेंट...",
    show_on_chart: "चार्ट पर समाचार दिखाएँ",
    sound_alert: "उच्च प्रभाव से 5 मिनट पहले ध्वनि",
    no_events: "कोई मेल खाता इवेंट नहीं",
    countdown: "{} में",
    actual: "वास्तविक",
    forecast: "अनु.",
    previous: "पिछला",
};

const TAGS: LogTagStrings = LogTagStrings {
    guardian: "Guardian",
    bridge: "ब्रिज",
    mt5_ipc: "MT5 IPC",
    system: "सिस्टम",
    tools: "टूल्स",
    alert: "अलर्ट",
    trade: "ट्रेड",
    worker: "बैकग्राउंड",
};

const MENU: MenuStrings = MenuStrings {
    file: "फ़ाइल",
    file_new_chart: "नया चार्ट",
    file_more_symbols: "और सिंबल",
    file_open_deleted: "हटाया गया खोलें",
    file_no_closed_charts: "कोई बंद चार्ट नहीं",
    file_profiles: "प्रोफ़ाइल",
    file_default: "डिफ़ॉल्ट",
    file_save_as: "इस रूप में सहेजें...",
    file_remove: "हटाएँ",
    file_close: "बंद करें",
    file_save: "सहेजें",
    file_save_as_picture: "चित्र के रूप में सहेजें...",
    file_open_data_folder: "डेटा फ़ोल्डर खोलें",
    file_print_setup: "प्रिंट सेटअप...",
    file_print_preview: "प्रिंट पूर्वावलोकन",
    file_print: "प्रिंट करें...",
    file_switch_primary_account: "प्राथमिक खाता बदलें",
    file_auto_mt5_terminal: "स्वचालित MT5 टर्मिनल",
    file_login_to_trade_account: "ट्रेडिंग खाते में लॉगिन करें...",
    file_exit: "बाहर निकलें",

    view: "देखें",
    view_theme: "थीम",
    view_dark_theme: "गहरी थीम",
    view_light_theme: "हल्की थीम",
    view_languages: "भाषाएँ",
    view_toolbars: "टूलबार",
    view_standard_timeframes: "मानक / टाइमफ़्रेम",
    view_line_studies: "लाइन स्टडी (ड्रॉइंग टूल)",
    view_status_bar: "स्टेटस बार",
    view_charts_bar: "चार्ट बार",
    view_symbols: "सिंबल",
    view_depth_of_market: "मार्केट डेप्थ",
    view_market_watch: "मार्केट वॉच",
    view_multi_account_pipes: "मल्टी-अकाउंट पाइप",
    view_data_window: "डेटा विंडो",
    view_navigator: "नेविगेटर",
    view_toolbox: "टूलबॉक्स",
    view_strategy_tester: "स्ट्रैटेजी टेस्टर",
    view_full_screen: "पूर्ण स्क्रीन",

    insert: "जोड़ें",
    insert_indicators: "इंडिकेटर",
    insert_trend: "ट्रेंड",
    insert_ma_ema20: "मूविंग एवरेज (EMA 20)",
    insert_ma_ema50: "मूविंग एवरेज (EMA 50)",
    insert_bollinger_bands: "बोलिंजर बैंड",
    insert_ichimoku: "इचिमोकू किंको ह्यो",
    insert_parabolic_sar: "पैराबोलिक SAR",
    insert_oscillators: "ऑसिलेटर",
    insert_rsi: "रिलेटिव स्ट्रेंथ इंडेक्स (RSI)",
    insert_macd: "MACD",
    insert_stochastic: "स्टोकेस्टिक ऑसिलेटर",
    insert_cci: "कमोडिटी चैनल इंडेक्स (CCI)",
    insert_volumes: "वॉल्यूम",
    insert_volumes_histogram: "वॉल्यूम (हिस्टोग्राम)",
    insert_accum_dist: "संचय/वितरण",
    insert_money_flow_index: "मनी फ़्लो इंडेक्स",
    insert_bill_williams: "बिल विलियम्स",
    insert_alligator: "एलीगेटर",
    insert_awesome_oscillator: "ऑसम ऑसिलेटर",
    insert_fractals: "फ़्रैक्टल",
    insert_custom: "कस्टम",
    insert_no_custom_indicators: "कोई कस्टम इंडिकेटर लोड नहीं है",
    insert_objects: "ऑब्जेक्ट",
    insert_lines: "रेखाएँ",
    insert_vertical_line: "लंबवत रेखा",
    insert_horizontal_line: "क्षैतिज रेखा",
    insert_trendline: "ट्रेंडलाइन",
    insert_ray: "रे",
    insert_channels: "चैनल",
    insert_equidistant_channel: "समदूरस्थ चैनल",
    insert_linear_regression_channel: "लीनियर रिग्रेशन चैनल",
    insert_gann: "गैन",
    insert_gann_line: "गैन रेखा",
    insert_gann_fan: "गैन फ़ैन",
    insert_gann_grid: "गैन ग्रिड",
    insert_fibonacci: "फ़िबोनाची",
    insert_fib_retracement: "फ़िबोनाची रिट्रेसमेंट",
    insert_fib_expansion: "फ़िबोनाची एक्सपैंशन",
    insert_shapes: "आकृतियाँ",
    insert_rectangle: "आयत",
    insert_triangle: "त्रिभुज",
    insert_ellipse: "दीर्घवृत्त",
    insert_arrows: "तीर",
    insert_arrow_up: "ऊपर का तीर",
    insert_arrow_down: "नीचे का तीर",
    insert_check_sign: "सही का निशान",
    insert_experts: "एक्सपर्ट",
    insert_run_inside_mt5: "MT5 टर्मिनल के अंदर चलाएँ",
    insert_scripts: "स्क्रिप्ट",

    charts: "चार्ट",
    charts_indicator_list: "इंडिकेटर सूची",
    charts_ema20: "EMA 20",
    charts_ema50: "EMA 50",
    charts_volumes: "वॉल्यूम",
    charts_object_list: "ऑब्जेक्ट सूची",
    charts_delete_all_objects: "सभी ऑब्जेक्ट हटाएँ",
    charts_bar_chart: "बार चार्ट",
    charts_candlesticks: "कैंडलस्टिक",
    charts_line_chart: "लाइन चार्ट",
    charts_renko_chart: "रेंको",
    charts_timeframes: "टाइमफ़्रेम",
    charts_m45_synthetic: "45m (सिंथेटिक)",
    charts_templates: "टेम्पलेट",
    charts_save_template: "टेम्पलेट सहेजें...",
    charts_load_template: "टेम्पलेट लोड करें...",
    charts_remove_template: "टेम्पलेट हटाएँ",
    charts_grid: "ग्रिड",
    charts_auto_scroll: "ऑटो स्क्रॉल",
    charts_chart_shift: "चार्ट शिफ़्ट",
    charts_trade_levels: "ट्रेड स्तर (एंट्री / SL / TP)",
    charts_zoom_in: "ज़ूम इन",
    charts_zoom_out: "ज़ूम आउट",
    charts_reset_view: "स्केल / दृश्य रीसेट करें",
    charts_step_by_step: "चरण-दर-चरण",
    charts_refresh: "रीफ़्रेश करें",
    charts_properties: "गुण...",

    tools: "टूल्स",
    tools_new_order: "नया ऑर्डर",
    tools_global_variables: "ग्लोबल वेरिएबल",
    tools_metaquotes_editor: "MetaQuotes Language एडिटर",
    tools_task_manager: "टास्क मैनेजर",
    tools_settings: "सेटिंग्स...",

    window: "विंडो",
    window_chart_layout: "चार्ट लेआउट (1-8)",
    window_show_all_panels: "सभी पैनल दिखाएँ",
    window_focus_chart_only: "केवल चार्ट मोड (साइडबार छिपाएँ)",

    help: "सहायता",
    help_topics: "सहायता विषय",
    help_video_guides: "वीडियो गाइड",
    help_mql5_docs: "MQL5 दस्तावेज़",
    help_mql5_community: "MQL5 समुदाय",
    help_check_updates: "अपडेट जाँचें",
    help_about: "परिचय...",

    titlebar_close: "बंद करें",
    titlebar_restore: "पुनर्स्थापित करें",
    titlebar_maximize: "बड़ा करें",
    titlebar_minimize: "छोटा करें",
};

const SHELL: ShellStrings = ShellStrings {
    toolbar_news: "समाचार",
    toolbar_orders: "ऑर्डर",
    toolbar_charts_label: "चार्ट:",
    toolbar_layout_hover: "चार्ट क्षेत्र को 1-8 स्वतंत्र भागों में बाँटें",
    tf_bar_hover: "टाइमफ़्रेम अनुकूलित करने के लिए राइट-क्लिक करें",
    tf_bar_title: "ऊपरी बार के टाइमफ़्रेम",
    tf_bar_add: "जोड़ें",
    tf_bar_add_hint: "3m, 2h, 2d",
    tf_bar_normal: "सामान्य (बटनों की पंक्ति)",
    tf_bar_small: "छोटा (ड्रॉपडाउन)",

    rail_watchlist_hover: "वॉचलिस्ट (Ctrl+M)",
    rail_drawings_hover: "ड्रॉइंग",
    rail_indicators_hover: "इंडिकेटर",
    rail_alarms_hover: "अलार्म / मूल्य अलर्ट",
    rail_accounts_hover: "मल्टी-अकाउंट MT5 पाइप (एक साथ ट्रेडिंग)",
    rail_guardian_hover: "Guardian (खाता हानि सुरक्षा)",
    rail_agenda_hover: "एजेंडा (दैनिक लाभ/हानि कैलेंडर)",
    drawer_agenda_title: "एजेंडा",
    rail_news_hover: "समाचार (आर्थिक कैलेंडर)",
    drawer_news_title: "समाचार",

    drawer_watchlist_title: "वॉचलिस्ट",
    drawer_drawings_title: "ड्रॉइंग",
    drawer_indicators_title: "इंडिकेटर",
    drawer_alarms_title: "अलार्म",
    drawer_accounts_title: "मल्टी-अकाउंट",
    drawer_guardian_title: "GUARDIAN",
    drawer_collapse_hover: "पैनल समेटें",

    status_mt5_connected: "MT5 कनेक्टेड",
    status_waiting_for_mt5: "MetaTrader 5 IPC की प्रतीक्षा...",
    status_balance_masked: "बैलेंस: ••••   इक्विटी: ••••   मार्जिन: ••••   फ़्री मार्जिन: ••••   मार्जिन स्तर: ••••",
    status_pl_masked: "लाभ/हानि: ••••",

    toolbox_btn_close_label: "टूलबॉक्स",
    toolbox_btn_close_hover: "टूलबॉक्स बंद करें (Ctrl+T)",
    toolbox_btn_open_label: "टूलबॉक्स",
    toolbox_btn_open_hover: "टूलबॉक्स खोलें (Ctrl+T)",
};

const SETTINGS: SettingsStrings = SettingsStrings {
    window_title: "सेटिंग्स",
    tab_general: "सामान्य",
    tab_theme: "थीम",
    tab_chart: "चार्ट",
    tab_workspace: "कार्यक्षेत्र",
    tab_connection: "कनेक्शन",
    theme_heading: "थीम",
    theme_dark_label: "गहरी",
    theme_light_label: "हल्की",
    font_label: "फ़ॉन्ट:",
    font_default: "egui डिफ़ॉल्ट",
    font_size_label: "फ़ॉन्ट आकार:",
    language_heading: "भाषा",
    timezone_heading: "समय क्षेत्र",
    timezone_auto: "स्वचालित (PC का समय क्षेत्र)",
    timezone_select_label: "समय क्षेत्र:",
    chart_indicators_heading: "चार्ट और इंडिकेटर",
    style_label: "शैली:",
    style_bars: "बार",
    style_candles: "कैंडल",
    style_line: "लाइन",
    style_renko: "रेंको",
    renko_brick_size_label: "रेंको ब्रिक आकार:",
    renko_brick_size_hover: "प्रत्येक रेंको ब्रिक का निश्चित मूल्य आकार। ATR आधारित स्वचालित आकार के लिए 0 रखें।",
    renko_auto_hint: "(0 = स्वचालित)",
    show_grid: "ग्रिड दिखाएँ",
    show_volume: "वॉल्यूम दिखाएँ",
    show_trade_lines: "ऑर्डर / पोज़िशन लाइनें दिखाएँ",
    show_bid_ask_lines: "Bid / Ask मूल्य लाइनें दिखाएँ",
    hide_mt5_windows: "टास्कबार से MT5 विंडो छिपाएँ",
    show_chart_ohlc: "चार्ट हेडर में OHLCV दिखाएँ",
    show_chart_bid_ask: "चार्ट हेडर में Bid/Ask/Spread दिखाएँ",
    chart_hover_mode: "होवर फ़ोकस मोड (माउस ले जाने पर बड़ा करें)",
    chart_hover_mode_hover: "एक से अधिक चार्ट वाले लेआउट में, माउस जिस चार्ट पर हो वह हाइलाइट होकर बड़ा हो जाता है।",
    chart_hover_style_hover: "क्लासिक: माउस के नीचे का चार्ट बड़ा होता है और पास के चार्ट समायोजित होते हैं। पॉप-अप: माउस के नीचे का चार्ट बाकी को छोटा किए बिना ऊपर तैरता हुआ बड़ा दिखता है।",
    hover_style_classic: "क्लासिक",
    hover_style_popup: "पॉप-अप",
    chart_hover_deadzone_label: "चार्ट के बीच डेड ज़ोन:",
    chart_hover_deadzone_hover: "फ़ोकस पड़ोसी चार्ट पर जाने से पहले कर्सर को चार्ट के किनारे से कितने अतिरिक्त पिक्सेल आगे जाना होगा।",
    auto_scroll: "ऑटो स्क्रॉल",
    chart_shift: "चार्ट शिफ़्ट",
    workspace_panels_heading: "कार्यक्षेत्र पैनल",
    chart_tabs_heading: "चार्ट टैब",
    tab_size_label: "आकार",
    top_toolbar: "ऊपरी टूलबार",
    left_drawing_toolbar: "बायाँ ड्रॉइंग टूलबार",
    bottom_status_bar: "निचला स्टेटस बार",
    bottom_toolbox: "निचला टूलबॉक्स",
    wide_mode: "वाइड मोड",
    wide_mode_hover: "चार्ट को अधिक जगह देने के लिए नीचे चुने गए बार छिपाता है; कर्सर को किनारे पर ले जाने पर वे चार्ट के ऊपर दिखाई देते हैं।",
    wide_mode_hide_top: "ऊपर",
    wide_mode_hide_left: "बायाँ",
    wide_mode_hide_right: "दायाँ",
    bridge_engine_heading: "MT5 ब्रिज इंजन",
    privacy_heading: "गोपनीयता",
    hide_sensitive_info: "संवेदनशील जानकारी छिपाएँ",
    hide_sensitive_info_hover: "मेनू, टूलबॉक्स और चार्ट में बैलेंस, इक्विटी, मार्जिन, खाता ID/सर्वर, लाभ और ऑर्डर/पोज़िशन वॉल्यूम छिपाता है।",
    restricted_mode: "प्रतिबंधित मोड (केवल चार्ट)",
    restricted_mode_hover: "चालू होने पर ऑर्डर/पोज़िशन खोलना, भेजना, बदलना और बंद करना (ऑर्डर टिकट, क्विक ऑर्डर, ट्रेड सेटअप, टूलबॉक्स, चार्ट लाइनें, Copy Trader) अवरुद्ध रहता है। ट्रेड करने के लिए इसे बंद करें।",
    restricted_warning: "आप प्रतिबंधित मोड (केवल चार्ट) में हैं। ऑर्डर भेजने या बंद करने के लिए सेटिंग्स में प्रतिबंधित मोड बंद करें।",
    restricted_open_settings: "सेटिंग्स खोलें",
    restricted_disclaimer_title: "अस्वीकरण और जोखिम चेतावनी",
    restricted_disclaimer_body: "प्रतिबंधित मोड बंद करके आप वास्तविक ऑर्डर भेजने, बदलने और बंद करने, क्विक ऑर्डर, ट्रेड सेटअप, चार्ट ऑर्डर लाइनों, Guardian और Copy Trader के निष्पादन को सक्षम करते हैं।\n\nAdvanced Meta UI बिना किसी वारंटी के \"जैसा है\" आधार पर दिया जाता है। वित्तीय साधनों में ट्रेडिंग में उच्च जोखिम होता है और सॉफ़्टवेयर या कनेक्टिविटी विफल हो सकती है। इस सॉफ़्टवेयर के उपयोग से होने वाली वित्तीय हानि, निष्पादन त्रुटियों या क्षति के लिए लेखक और योगदानकर्ता किसी भी प्रकार से उत्तरदायी नहीं हैं।\n\nक्या आप पूरी ज़िम्मेदारी स्वीकार करते हैं और प्रतिबंधित मोड बंद करना चाहते हैं?",
    restricted_disclaimer_accept: "स्वीकार करें और प्रतिबंधित मोड बंद करें",
    restricted_disclaimer_decline: "रद्द करें (प्रतिबंधित मोड रखें)",
    algo_trading_title: "MT5 में एल्गो ट्रेडिंग बंद है",
    algo_trading_warning: "MetaTrader 5 ने ऑर्डर अस्वीकार कर दिया क्योंकि एल्गो ट्रेडिंग (स्वचालित ट्रेडिंग) बंद है।\n\nMetaTrader 5 टर्मिनल खोलें और ऊपरी टूलबार में \"Algo Trading\" पर क्लिक करें (या Ctrl+E दबाएँ) ताकि वह हरा हो जाए, फिर दोबारा कोशिश करें।",
    algo_trading_ok: "ठीक है",
};

const ABOUT: AboutStrings = AboutStrings {
    window_title: "Advanced Meta UI का परिचय",
    heading_version: "Advanced Meta UI v0.1.0",
    subtitle: "MetaTrader 5 के लिए नेटिव Rust (eframe/egui) डेस्कटॉप कार्यक्षेत्र",
    bullet_ipc: "• MetaTrader 5 के साथ नेटिव Rust Named Pipe IPC, ज़रूरत पड़ने पर स्वतः Python का उपयोग",
    bullet_m45: "• 15m बार से सही ढंग से बनाया गया सिंथेटिक 45m टाइमफ़्रेम",
    bullet_sltp_drag: "• SL / TP लाइनों को खींचकर बदलना और एंट्री लाइन से स्टॉप बनाना",
    broker_line_masked: "ब्रोकर: ••••• | खाता #•••• | •••••",
};

const WELCOME: WelcomeStrings = WelcomeStrings {
    changelog_title_prefix: "नया क्या है",
    continue_btn: "जारी रखें",
    donation_title: "Advanced Meta UI का समर्थन करें",
    donation_message: "Advanced Meta UI का उपयोग करने के लिए धन्यवाद! यदि यह सॉफ़्टवेयर आपके लिए उपयोगी है और आप इसके निरंतर विकास में सहयोग करना चाहते हैं, तो USDT में दान का हार्दिक स्वागत है:",
    donation_network_note: "भेजने से पहले सुनिश्चित करें कि आपने सही नेटवर्क चुना है।",
    copy_btn: "कॉपी करें",
    copied_btn: "कॉपी हो गया!",
    qr_btn: "QR",
    qr_hide_btn: "QR छिपाएँ",
    back_btn: "वापस",
    close_btn: "बंद करें",
    added_heading: "जोड़ा गया",
    changed_heading: "बदला गया",
    fixed_heading: "ठीक किया गया",
    added_items: &[
        "RSI और MACD ऑसिलेटर: समय पट्टी के ऊपर आकार बदलने योग्य उप-पैनलों में RSI और MACD (12, 26, 9), अवधि, रंग और लाइन मोटाई बदलने योग्य।",
        "बहुभाषा समर्थन: 8 नई भाषाएँ, पहली बार चलाने पर Windows भाषा की स्वतः पहचान, और हर भाषा के लिए फ़ॉन्ट फ़िल्टर व स्वतः बदलाव।",
        "रेंडरर बेंचमार्क और प्रदर्शन टैब: OpenGL के साथ wgpu (DirectX 12 / Vulkan) और एक बार का बेंचमार्क, नया सेटिंग्स -> प्रदर्शन टैब, और डायनेमिक इंडिकेटर गणना विकल्प।",
        "अपडेट जाँच: शुरू होने पर GitHub Releases से रिलीज़ तारीख की जाँच और सूचना पैनल में अपडेट जाँचें बटन।",
        "समय क्षेत्र और FX सत्र: सेटिंग्स में स्वतः/मैनुअल UTC ऑफ़सेट और समाचार के ऊपर FX सत्र टाइमलाइन पर घंटे के निशान।",
        "चार्ट से ट्रेड क्रियाएँ और आंशिक क्लोज़: होवर पर SL/TP, ट्रेड लाइनों पर राइट/मिडल-क्लिक से बंद/रद्द, और टूलबॉक्स ट्रेड में मल्टी-अकाउंट कॉपी के साथ आंशिक क्लोज़।",
    ],
    changed_items: &[
        "अलग कॉन्फ़िग फ़ाइलें: workspace.json को workspace.json, drawings.json, accounts.json और guardian.json में बाँटा गया।",
        "अलार्म, टूलबार और दायाँ रेल: अलार्म अब Active/Passive टॉगल के साथ Crosses पर, वॉल्यूम इंडिकेटर में और समाचार टॉगल ऊपरी बार में, कैलेंडर टैब हटाया गया, मल्टी अकाउंट्स और Guardian सूचना व सेटिंग्स के बीच।",
        "विंडो मोड में ऊपरी बार: टाइमफ़्रेम ड्रॉप-डाउन में, बार अब विंडो बटनों पर नहीं चढ़ता, और विंडो को बार में कहीं से भी खींचा जा सकता है।",
        "प्रतिबंधित मोड डिफ़ॉल्ट: प्रतिबंधित मोड बंद होने पर मल्टी अकाउंट्स और Guardian अब डिफ़ॉल्ट रूप से बंद।",
    ],
    fixed_items: &[
        "CPU और रेंडरिंग प्रदर्शन: खाली समय में drawings.json लिखना हटाया गया, बैकग्राउंड रीपेंट सीमित, इंडिकेटर कैश और लाइन सरलीकरण जोड़ा गया, बंद बाज़ार में कैंडल दोबारा लाने का लूप ठीक किया गया।",
        "कैंडल इतिहास और कनेक्शन स्थिरता: MT5 पाइप कॉल पर समय सीमा, 2,000 कैंडल प्रीलोड वाला कैश, टैब बदलने या अनुपलब्ध सिंबल पर अब कनेक्शन नहीं टूटता।",
        "सेटअप टूल, टूलबॉक्स और ऑसिलेटर: आखिरी कैंडल पर Auto मोड अब मार्केट ऑर्डर देता है; टूलबॉक्स टैब कर्सर, मल्टी-अकाउंट आंशिक क्लोज़ सिंक और क्रॉसहेयर समय लेबल की सीमा ठीक की गई।",
    ],
};

const ORDER_TICKET: OrderTicketStrings = OrderTicketStrings {
    volume_lots: "वॉल्यूम (लॉट)",
    limit_stop_price: "Limit / Stop मूल्य",
    entry_price_hint: "एंट्री मूल्य",
    stop_loss: "स्टॉप लॉस",
    take_profit: "टेक प्रॉफ़िट",
    optional_hint: "वैकल्पिक",
    primary_account_label: "प्राथमिक खाता:",
    primary_account_hover: "प्राथमिक खाता एकल ऑर्डर निष्पादित करता है (जब ब्रॉडकास्ट बंद हो) और इक्विटी-अनुपातिक मोड के लिए संदर्भ इक्विटी देता है।",
    lot_label: "लॉट:",
    sync_sltp_close: "जुड़े खातों में SL/TP और क्लोज़ सिंक करें",
    primary_btn: "प्राथमिक",
    set_primary_btn: "प्राथमिक बनाएँ",
    sell_label: "बेचें",
    buy_label: "खरीदें",
    need_login_hint: "ऑर्डर भेजने के लिए MetaTrader 5 खोलें और लॉगिन करें।",
};

const ACCOUNTS: AccountsStrings = AccountsStrings {
    auto_mt5_terminal: "स्वचालित MT5 टर्मिनल",
    scan_pipes_btn: "पाइप खोजें",
    new_order_btn: "नया ऑर्डर (F9)",
    primary_account_heading: "प्राथमिक खाता",
    primary_account_hint: "चार्ट के भाव, एकल ऑर्डर और इक्विटी-अनुपात का संदर्भ।",
    broadcast_checkbox: "नए ऑर्डर सभी चुने हुए खातों पर भेजें",
    sync_sltp_checkbox: "जुड़े खातों में SL/TP और क्लोज़ सिंक करें",
    auto_copy_checkbox: "ट्रेड कॉपी करें (प्राथमिक -> सक्षम)",
    copy_switch_label: "मल्टी-अकाउंट (मुख्य स्विच)",
    copy_active: "सक्रिय",
    copy_inactive: "निष्क्रिय",
    lot_mode_label: "लॉट मोड:",
    bridge_label: "ब्रिज:",
    no_terminals_hint: "अभी तक कोई MT5 टर्मिनल नहीं मिला।",
    offline_badge: "ऑफ़लाइन",
    set_as_primary_radio: "प्राथमिक के रूप में सेट करें",
    trade_enabled: "सक्षम",
    trade_disabled: "अक्षम",
    tm_heading: "ट्रेड मिलान प्रणाली",
    tm_src_tag: "टैग",
    tm_src_ticket: "टिकट से",
    tm_non_matching: "बिना जोड़ी",
    tm_blocked: "टिकट का मिलान नहीं — SL/TP सिंक अवरुद्ध",
    tm_match_btn: "जोड़ें",
    tm_unmatch_btn: "अलग करें",
    tm_pick_primary: "प्राथमिक टिकट…",
    tm_pick_target: "खाते का टिकट…",
    tm_no_primary: "प्राथमिक खाते पर कोई पोज़िशन नहीं।",
    create_account_hint: "नए खाते का फ़ोल्डर (जैसे Account 2)",
    create_account_btn: "MT5 खाता बनाएँ",
    lock_account_order: "खातों का क्रम लॉक करें",
};

const WATCHLIST: WatchlistStrings = WatchlistStrings {
    filter_hint: "सिंबल फ़िल्टर करें...",
    add_hint: "जोड़ें (जैसे US30)",
    empty_hint: "वॉचलिस्ट खाली है। ऊपर सिंबल जोड़ें।",
    market_watch_matches: "मार्केट वॉच में मिले परिणाम:",
    col_symbol: "सिंबल",
    col_bid: "Bid",
    col_ask: "Ask",
    col_spread: "स्प्रेड",
    col_change: "बदलाव %",
};

const ALARMS: AlarmsStrings = AlarmsStrings {
    price_value_hint: "मूल्य / मान",
    now_btn: "अभी",
    now_hover: "वर्तमान भाव भरें",
    note_hint: "नोट (वैकल्पिक)",
    create_alarm_btn: "+ अलार्म बनाएँ",
    sound_on: "ध्वनि: चालू",
    sound_muted: "ध्वनि: म्यूट",
    sound_toggle_hover: "अलार्म की सूचना ध्वनि चालू/बंद करें",
    test_sound_btn: "ध्वनि जाँचें",
    test_sound_hover: "अलार्म ध्वनि बजाएँ",
    hide_triggered: "ट्रिगर हो चुका अलार्म चार्ट से छिपाएँ",
    show_line: "चार्ट पर अलार्म लाइन बनाएँ",
    line_style: "लाइन शैली",
    line_width: "लाइन मोटाई",
    line_color: "कस्टम रंग",
    theme_default: "थीम डिफ़ॉल्ट",
    no_alarms_hint: "कोई अलार्म सेट नहीं है।",
    delete_alarm_hover: "अलार्म हटाएँ",
    armed_label: "सक्रिय",
    paused_label: "निष्क्रिय",
};

const GUARDIAN: GuardianStrings = GuardianStrings {
    enable_guardian: "Guardian सक्षम करें",
    mode_label: "मोड:",
    mode_warning: "चेतावनी",
    mode_warning_hover: "उल्लंघन दिखाता है, पर ट्रेडिंग नहीं रोकता",
    mode_block: "ब्लॉक",
    mode_block_hover: "उल्लंघन रहने तक नए ऑर्डर भेजने से मना करता है",
    disabled_hint: "Guardian बंद है।",
    all_clear: "सब ठीक है",
    blocked_heading: "अवरुद्ध:",
    warning_heading: "चेतावनी:",
    daily_loss_heading: "दैनिक हानि सीमा",
    enabled_checkbox: "सक्षम",
    percent_label: "%",
    dollar_label: "$",
    daily_drawdown_heading: "दैनिक फ़्लोटिंग ड्रॉडाउन",
    cooldown_heading: "लाभ के बाद विराम",
    minutes_label: "मिनट:",
    require_sl_heading: "स्टॉप लॉस अनिवार्य करें",
    require_sl_hint: "केवल ब्लॉक मोड में: बिना SL वाली कोई भी खुली पोज़िशन पता चलने के ~60 सेकंड बाद बंद कर दी जाती है; पहले लॉग में चेतावनी दर्ज होती है।",
    protect_sl_heading: "स्टॉप लॉस की सुरक्षा करें",
    protect_sl_hint: "केवल ब्लॉक मोड में: यदि मौजूदा पोज़िशन का SL ढीला किया या हटाया जाए, तो Guardian उसे अंतिम स्वीकृत मान पर लौटा देता है।",
    close_reason_breach: "दैनिक हानि/ड्रॉडाउन सीमा का उल्लंघन हुआ",
    close_reason_no_sl: "छूट अवधि के भीतर स्टॉप लॉस नहीं लगाया गया",
    tray_show: "दिखाएँ",
    tray_exit: "बाहर निकलें",
    tray_tooltip: "Advanced Meta UI (Guardian सक्रिय)",
    minimized_to_tray_log: "Guardian सक्रिय है: बंद करने के बजाय ऐप को ट्रे में छोटा किया गया। पूरी तरह बंद करने के लिए ट्रे आइकन से \"बाहर निकलें\" चुनें।",
};

const TOOLBOX: ToolboxStrings = ToolboxStrings {
    tab_trades: "ट्रेड",
    tab_exposure: "एक्सपोज़र",
    tab_history: "इतिहास",
    tab_news: "समाचार",
    tab_mailbox: "मेलबॉक्स",
    tab_calendar: "कैलेंडर",
    tab_alerts: "अलर्ट",
    tab_articles: "लेख",
    tab_codebase: "कोड बेस",
    tab_experts: "एक्सपर्ट",
    tab_journal: "जर्नल",

    expand_panel_hover: "निचला पैनल बड़ा करें",
    minimize_panel_hover: "निचला पैनल छोटा करें",
    close_panel_hover: "निचला पैनल बंद करें (Ctrl+T)",

    btn_save: "सहेजें",
    btn_cancel: "रद्द करें",
    btn_edit: "संपादित करें",
    btn_close: "बंद करें",
    btn_partial_close: "आंशिक",
    btn_delete: "हटाएँ",
    pending_label: "पेंडिंग",

    col_ticket: "टिकट",
    col_symbol: "सिंबल",
    col_type: "प्रकार",
    col_lots: "लॉट",
    col_open_price: "ओपन/मूल्य",
    col_current: "वर्तमान",
    col_sl: "SL",
    col_tp: "TP",
    col_swap: "स्वैप",
    col_profit: "लाभ",
    col_actions: "कार्रवाइयाँ",
    trades_empty: "कोई खुली पोज़िशन या पेंडिंग ऑर्डर नहीं",

    col_asset: "एसेट",
    col_net_volume: "शुद्ध वॉल्यूम",
    col_share_pct: "हिस्सा (%)",
    exposure_empty: "अभी कोई एक्सपोज़र डेटा नहीं है।",

    today_label: "आज",
    loading_label: "लोड हो रहा है...",
    refresh_btn: "रीफ़्रेश करें",
    col_time: "समय",
    col_entry: "एंट्री",
    col_price: "मूल्य",
    col_comm: "कमी.",
    col_comment: "टिप्पणी",
    deals_empty: "इस अवधि में कोई बंद सौदा नहीं।",
    orders_empty: "इस अवधि के इतिहास में कोई ऑर्डर नहीं।",
    col_setup: "निर्माण",
    col_state: "स्थिति",

    news_feed_label: "बाज़ार समाचार (Investing.com Forex RSS)",
    fetching_label: "प्राप्त किया जा रहा है...",
    refresh_news_btn: "समाचार रीफ़्रेश करें",
    col_published: "प्रकाशित",
    col_headline: "शीर्षक",
    col_source: "स्रोत",
    news_empty: "अभी कोई समाचार लोड नहीं हुआ।",

    mailbox_label: "खाता, निष्पादन और अलर्ट सूचनाएँ",
    clear_mailbox_btn: "मेलबॉक्स साफ़ करें",
    inbox_empty: "इनबॉक्स खाली है।",

    currency_label: "मुद्रा:",
    refresh_calendar_btn: "कैलेंडर रीफ़्रेश करें",
    col_date: "तारीख",
    col_currency: "मुद्रा",
    col_impact: "प्रभाव",
    col_event: "इवेंट",
    col_forecast: "अनुमान",
    col_previous: "पिछला",
    calendar_empty: "फ़िल्टर से मेल खाता कोई कैलेंडर इवेंट नहीं।",

    create_alert_btn: "+ अलर्ट बनाएँ",
    col_condition: "शर्त",
    col_target: "लक्ष्य",
    col_hits: "ट्रिगर",
    col_last_triggered: "अंतिम ट्रिगर",
    col_note: "नोट",
    col_action: "कार्रवाई",
    alerts_empty: "कोई मूल्य अलर्ट नहीं बनाया गया।",

    filter_label: "फ़िल्टर:",
    browse_articles_link: "सभी MQL5 लेख देखें",
    col_category: "श्रेणी",
    col_title: "शीर्षक",
    col_summary: "सारांश",
    articles_empty: "फ़िल्टर से मेल खाता कोई लेख नहीं।",

    search_mql5_hint: "स्थानीय MQL5 में खोजें...",
    rescan_mql5_btn: "MQL5 फ़ोल्डर फिर स्कैन करें",
    codebase_link_label: "MQL5 CodeBase",
    col_name: "नाम",
    col_relative_path: "सापेक्ष पथ",
    col_size: "आकार",
    col_modified: "संशोधित",
    codebase_empty: "कोई स्थानीय MQL5 फ़ाइल नहीं मिली।",

    filter_logs_hint: "लॉग फ़िल्टर करें...",
    refresh_logs_btn: "लॉग रीफ़्रेश करें",
    col_message: "संदेश",
    logs_empty: "कोई लॉग प्रविष्टि नहीं।",
    experts_log_title: "MT5 MQL5\\Logs (एक्सपर्ट)",
    journal_log_title: "MT5 जर्नल और ब्रिज इवेंट",
};

const EVENTS: EventsStrings = EventsStrings {
    price_alert_mail_from: "मूल्य अलर्ट",
    trade_execution_mail_subject: "ट्रेड निष्पादन",
};

const SETUP_MENU: SetupMenuStrings = SetupMenuStrings {
    new_order_f9: "नया ऑर्डर (F9)",
    reset_chart_view: "चार्ट दृश्य रीसेट करें",
    refresh: "रीफ़्रेश करें",
    clear_drawings: "ड्रॉइंग साफ़ करें",
    settings_ellipsis: "सेटिंग्स...",
    long_setup_label: "लॉन्ग सेटअप",
    short_setup_label: "शॉर्ट सेटअप",
    risk_label: "जोखिम:",
    entry_label: "एंट्री:",
    sl_label: "SL:",
    tp_label: "TP:",
    split_entries_label: "एंट्री बाँटें:",
    extra_tps_label: "अतिरिक्त TP:",
    add_tp_btn: "+ TP जोड़ें",
    place_orders_btn: "ऑर्डर भेजें",
    delete_setup_btn: "सेटअप हटाएँ",
    fetching_symbol_info: "सिंबल की जानकारी ली जा रही है...",
    type_label: "प्रकार:",
    lot: "लॉट",
    lot_size_label: "लॉट आकार",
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
        title: "सिंबल खोज",
        hint: "सिंबल टाइप करें...",
        no_matches: "कोई सिंबल नहीं मिला",
        current: "वर्तमान",
        navigate: "नेविगेट करें",
        switch: "बदलें",
        close: "बंद करें",
    },
    timeframe_search: TimeframeSearchStrings {
        title: "टाइमफ़्रेम बदलें",
        unsupported: "समर्थित नहीं",
        minute: ("मिनट", "मिनट"),
        hour: ("घंटा", "घंटे"),
        day: ("दिन", "दिन"),
        week: ("सप्ताह", "सप्ताह"),
        month: ("महीना", "महीने"),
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
        "बैलेंस: {balance:.2} {currency}   इक्विटी: {equity:.2}   मार्जिन: {margin:.2}   फ़्री मार्जिन: {free_margin:.2}   मार्जिन स्तर: {margin_level}"
    )
}

pub(super) fn status_pl_line(profit: f64) -> String {
    let label = "लाभ/हानि";
    if profit.abs() < 0.005 {
        format!("{label}: 0.00")
    } else {
        format!("{label}: {profit:+.2}")
    }
}

pub(super) fn settings_active_bridge_line(bridge_label: &str) -> String {
    format!("सक्रिय प्राथमिक ब्रिज: {bridge_label}")
}

pub(super) fn about_broker_line(broker: &str, account: i64, server: &str) -> String {
    format!("ब्रोकर: {broker} | खाता #{account} | {server}")
}

pub(super) fn about_terminal_line(terminal_path: &str) -> String {
    format!("टर्मिनल: {terminal_path}")
}

pub(super) fn order_title(symbol: &str) -> String {
    format!("ऑर्डर — {symbol}")
}

pub(super) fn send_to_all_enabled_label(enabled_n: usize, connected_n: usize) -> String {
    format!("सभी सक्षम खातों पर भेजें ({enabled_n}/{connected_n})")
}

pub(super) fn account_row_masked(label: &str) -> String {
    format!("{label} (#••••, इक्विटी ••••)")
}

pub(super) fn account_row(label: &str, login: i64, equity: f64, currency: &str) -> String {
    format!("{label} (#{login}, इक्विटी {equity:.0} {currency})")
}

pub(super) fn account_row_offline(label: &str) -> String {
    format!("{label} (ऑफ़लाइन)")
}

pub(super) fn auto_terminal_with_label(label: &str) -> String {
    format!("स्वचालित ({label})")
}

pub(super) fn active_terminal_label(label: &str) -> String {
    format!("{label} [सक्रिय]")
}

pub(super) fn generic_terminal_label(idx: usize) -> String {
    format!("टर्मिनल {}", idx + 1)
}

pub(super) fn terminal_label_masked(label: &str) -> String {
    format!("{label} (#••••)")
}

pub(super) fn terminal_label_with_login(label: &str, login: i64) -> String {
    format!("{label} (#{login})")
}

pub(super) fn terminal_detail_masked(label: &str) -> String {
    format!("{label} (#•••• • इक्विटी ••••)")
}

pub(super) fn terminal_detail_with_equity(label: &str, login: i64, equity: f64, currency: &str) -> String {
    format!("{label} (#{login} • इक्विटी {equity:.0} {currency})")
}

pub(super) fn bridge_mode_switched_msg(mode_label: &str) -> String {
    format!("MT5 ब्रिज मोड बदला गया -> {mode_label}")
}

pub(super) fn switching_terminal_msg(target: &str) -> String {
    format!("टर्मिनल {target} पर बदला जा रहा है")
}

pub(super) fn auto_label() -> &'static str {
    "स्वचालित"
}

pub(super) fn open_data_folder_failed_msg(err: &str) -> String {
    format!("डेटा फ़ोल्डर नहीं खुल सका: {err}")
}

pub(super) fn open_data_folder_opened_msg(path: &str) -> String {
    format!("डेटा फ़ोल्डर खोला गया: {path}")
}

pub(super) fn open_data_folder_opened_msg_masked() -> &'static str {
    "डेटा फ़ोल्डर खोला गया"
}

pub(super) fn metaeditor_not_found_msg() -> &'static str {
    "MT5 इंस्टॉलेशन डायरेक्टरी में MetaEditor64.exe नहीं मिला।"
}

pub(super) fn launch_metaeditor_failed_msg(err: &str) -> String {
    format!("MetaEditor शुरू नहीं हो सका: {err}")
}

pub(super) fn metaeditor_launched_msg() -> &'static str {
    "MetaQuotes Language एडिटर शुरू किया गया।"
}

pub(super) fn account_identity_masked() -> &'static str {
    "#•••• • ••••• (1:••)"
}

pub(super) fn account_identity(login: i64, company: &str, leverage: i64) -> String {
    format!("#{login} • {company} (1:{leverage})")
}

pub(super) fn account_bal_eq_masked() -> &'static str {
    "बैलेंस •••• | इक्विटी ••••"
}

pub(super) fn account_bal_eq(balance: f64, equity: f64, currency: &str) -> String {
    format!("बैलेंस {balance:.2} | इक्विटी {equity:.2} {currency}")
}

pub(super) fn account_pos_pending_trade(positions: usize, pending: usize, trade_allowed_word: &str) -> String {
    format!("पोज़िशन: {positions} | पेंडिंग: {pending} | ट्रेडिंग: {trade_allowed_word}")
}

pub(super) fn trade_match_summary(matched: usize, non: usize) -> String {
    format!("जोड़ी सहित: {matched} · बिना जोड़ी: {non}")
}

pub(super) fn remove_from_watchlist_hover(sym: &str) -> String {
    format!("{sym} को वॉचलिस्ट से हटाएँ")
}

pub(super) fn remove_symbol_item(sym: &str) -> String {
    format!("{sym} हटाएँ")
}

pub(super) fn watchlist_row_hover(sym: &str, bid: &str, ask: &str) -> String {
    format!("{sym}  {bid} / {ask}")
}

pub(super) fn add_symbol_btn(sym: &str) -> String {
    format!("+ {sym}")
}

pub(super) fn alarm_hits_line(hits: u32, last_triggered: &str) -> String {
    format!("ट्रिगर: {hits} ({last_triggered})")
}

pub(super) fn daily_loss_breach_desc(current: f64, limit: f64) -> String {
    format!("दैनिक हानि सीमा पूरी हुई (${current:.2} / सीमा ${limit:.2})")
}

pub(super) fn daily_drawdown_breach_desc(current: f64, limit: f64) -> String {
    format!("दैनिक ड्रॉडाउन सीमा पूरी हुई (${current:.2} / सीमा ${limit:.2})")
}

pub(super) fn daily_loss_breach_desc_masked() -> &'static str {
    "दैनिक हानि सीमा पूरी हुई"
}

pub(super) fn daily_drawdown_breach_desc_masked() -> &'static str {
    "दैनिक ड्रॉडाउन सीमा पूरी हुई"
}

pub(super) fn cooldown_breach_desc(mins: i64) -> String {
    format!("लाभ के बाद विराम सक्रिय ({mins} मिनट शेष)")
}

pub(super) fn guardian_block_reason_msg(joined_breaches: &str) -> String {
    format!("Guardian: {joined_breaches}")
}

pub(super) fn no_sl_warning_msg(ticket: u64) -> String {
    format!(
        "पोज़िशन #{ticket} में स्टॉप लॉस नहीं है -- यदि नहीं लगाया गया तो यह ~60 सेकंड में स्वतः बंद हो जाएगी।"
    )
}

pub(super) fn closing_position_msg(ticket: u64, reason_txt: &str) -> String {
    format!("पोज़िशन #{ticket} बंद की जा रही है: {reason_txt}।")
}

pub(super) fn sl_reverted_msg(ticket: u64, sl: f64) -> String {
    format!("पोज़िशन #{ticket} का स्टॉप लॉस ढीला किया या हटाया गया -- इसे ${sl:.5} पर लौटाया जा रहा है।")
}

pub(super) fn realized_today_line(current: f64, limit: f64) -> String {
    let sign = if current < 0.0 { "-" } else { "" };
    let cur = current.abs();
    let lim = limit.abs();
    format!("आज वास्तविक: {sign}${cur:.2}  (सीमा -${lim:.2})")
}

pub(super) fn floating_drawdown_line(current: f64, limit: f64) -> String {
    let sign = if current < 0.0 { "-" } else { "" };
    let cur = current.abs();
    let lim = limit.abs();
    format!("दैनिक फ़्लोटिंग ड्रॉडाउन: {sign}${cur:.2}  (सीमा -${lim:.2})")
}

pub(super) fn realized_today_line_masked() -> &'static str {
    "आज वास्तविक: ••••  (सीमा ••••)"
}

pub(super) fn floating_drawdown_line_masked() -> &'static str {
    "दैनिक फ़्लोटिंग ड्रॉडाउन: ••••  (सीमा ••••)"
}

pub(super) fn cooldown_active_line(mins: u64, secs: u64) -> String {
    format!("विराम सक्रिय, {mins} मिनट {secs} सेकंड शेष")
}

pub(super) fn no_sl_countdown_line(ticket: u64, remaining: u64) -> String {
    format!("  #{ticket}: SL नहीं, {remaining} सेकंड में बंद होगी")
}

pub(super) fn trades_tab_label(count: usize) -> String {
    format!("ट्रेड ({count})")
}

pub(super) fn mailbox_tab_label(count: usize) -> String {
    format!("मेलबॉक्स ({count})")
}

pub(super) fn alerts_tab_label(count: usize) -> String {
    format!("अलर्ट ({count})")
}

pub(super) fn rate_col_header(currency: &str) -> String {
    format!("दर ({currency})")
}

pub(super) fn value_col_header(currency: &str) -> String {
    format!("मूल्य ({currency})")
}

pub(super) fn deals_tab_label(count: usize) -> String {
    format!("सौदे ({count})")
}

pub(super) fn orders_tab_label(count: usize) -> String {
    format!("ऑर्डर ({count})")
}

pub(super) fn news_error_line(err: &str) -> String {
    format!("समाचार त्रुटि: {err}")
}

pub(super) fn calendar_error_line(err: &str) -> String {
    format!("कैलेंडर त्रुटि: {err}")
}

pub(super) fn mail_from_line(from: &str, time: &str) -> String {
    format!("प्रेषक: {from} • {time}")
}

#[cfg(test)]
pub(super) fn trades_account_summary_masked() -> &'static str {
    "बैलेंस: ••••   इक्विटी: ••••   मार्जिन: ••••   फ़्री मार्जिन: ••••   मार्जिन स्तर: ••••   लाभ: ••••"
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
        "बैलेंस: {balance:.2} {currency}   इक्विटी: {equity:.2}   मार्जिन: {margin:.2}   फ़्री मार्जिन: {free_margin:.2}   मार्जिन स्तर: {margin_level}   लाभ: {profit:+.2}"
    )
}

pub(super) fn history_totals_masked() -> &'static str {
    "लाभ: ••••  कमीशन: ••••  स्वैप: ••••  शुद्ध: ••••"
}

pub(super) fn history_totals(profit: f64, comm: f64, swap: f64) -> String {
    format!(
        "लाभ: {profit:+.2}  कमीशन: {comm:.2}  स्वैप: {swap:.2}  शुद्ध: {:+.2}",
        profit + comm + swap
    )
}

pub(super) fn alert_triggered_msg(symbol: &str, condition: &str, value: f64, bid: f64, ask: f64) -> String {
    format!("अलर्ट ट्रिगर हुआ: {symbol} {condition} {value} (Bid {bid}, Ask {ask})")
}

pub(super) fn alert_triggered_mail_subject(symbol: &str) -> String {
    format!("{symbol} अलर्ट ट्रिगर हुआ")
}

pub(super) fn connected_account_msg(account: i64, broker: &str, trade_mode: &str, bridge_tag: &str) -> String {
    format!("खाता कनेक्ट हुआ #{account} ({broker} • {trade_mode}) [{bridge_tag}]")
}

pub(super) fn connected_account_mail_body(server: &str, currency: &str, leverage: i64, terminal_path: &str) -> String {
    format!("सर्वर: {server}\nमुद्रा: {currency}\nलीवरेज: 1:{leverage}\nटर्मिनल: {terminal_path}")
}

pub(super) fn order_result_msg(ticket: u64, comment: &str, retcode: u32, price: f64) -> String {
    format!("ऑर्डर #{ticket}: {comment} (retcode={retcode}, मूल्य={price})")
}

pub(super) fn order_executed_subject(ticket: u64) -> String {
    format!("ऑर्डर निष्पादित #{ticket}")
}

pub(super) fn order_rejected_subject(retcode: u32) -> String {
    format!("ऑर्डर अस्वीकृत ({retcode})")
}

pub(super) fn multi_log_tag(label: &str) -> String {
    format!("मल्टी • {label}")
}

pub(super) fn chart_layout_label(layout: crate::chart::ChartLayout) -> &'static str {
    use crate::chart::ChartLayout;
    match layout {
        ChartLayout::Single => "1 चार्ट",
        ChartLayout::TwoColumns => "2 चार्ट (अगल-बगल)",
        ChartLayout::TwoRows => "2 चार्ट (ऊपर-नीचे)",
        ChartLayout::Three => "3 चार्ट (2+1)",
        ChartLayout::FourGrid => "4 चार्ट (2x2)",
        ChartLayout::Five => "5 चार्ट (3+2)",
        ChartLayout::SixGrid => "6 चार्ट (2x3)",
        ChartLayout::Seven => "7 चार्ट (4+3)",
        ChartLayout::EightGrid => "8 चार्ट (2x4)",
    }
}

pub(super) fn chart_layout_short_label(layout: crate::chart::ChartLayout) -> &'static str {
    use crate::chart::ChartLayout;
    match layout {
        ChartLayout::Single => "1",
        ChartLayout::TwoColumns => "2 कॉलम",
        ChartLayout::TwoRows => "2 पंक्ति",
        ChartLayout::Three => "3",
        ChartLayout::FourGrid => "4 (2x2)",
        ChartLayout::Five => "5",
        ChartLayout::SixGrid => "6 (2x3)",
        ChartLayout::Seven => "7",
        ChartLayout::EightGrid => "8 (2x4)",
    }
}

pub(super) fn pause_alarm_label(price: &str) -> String {
    format!("अलार्म रोकें ({price})")
}

pub(super) fn arm_alarm_label(price: &str) -> String {
    format!("अलार्म सक्रिय करें ({price})")
}

pub(super) fn delete_alarm_label(price: &str) -> String {
    format!("अलार्म हटाएँ ({price})")
}

pub(super) fn add_alarm_at_label(price: &str) -> String {
    format!("{price} पर अलार्म जोड़ें")
}

pub(super) fn drawing_tool_label(tool: crate::drawings::DrawingTool) -> &'static str {
    use crate::drawings::DrawingTool;
    match tool {
        DrawingTool::ExtendedLine => "विस्तारित रेखा",
        DrawingTool::HorizontalRay => "क्षैतिज रे",
        DrawingTool::CrossLine => "क्रॉस लाइन",
        DrawingTool::FibExtension => "फ़िबोनाची एक्सटेंशन",
        DrawingTool::PriceRange => "मूल्य सीमा",
        DrawingTool::Ellipse => "दीर्घवृत्त",
        DrawingTool::Triangle => "त्रिभुज",
        DrawingTool::ArrowLine => "तीर",
        DrawingTool::TextNote => "टेक्स्ट नोट",
        DrawingTool::Cursor => "क्रॉस / चुनें (Esc)",
        DrawingTool::TrendLine => "ट्रेंडलाइन",
        DrawingTool::Ray => "रे",
        DrawingTool::HorizontalLine => "क्षैतिज रेखा",
        DrawingTool::VerticalLine => "लंबवत रेखा",
        DrawingTool::Channel => "समानांतर चैनल",
        DrawingTool::FibRetracement => "फ़िबोनाची रिट्रेसमेंट",
        DrawingTool::Rectangle => "आयताकार ज़ोन",
        DrawingTool::Brush => "ब्रश",
        DrawingTool::Measure => "मापें / रूलर",
        DrawingTool::LongSetup => "लॉन्ग सेटअप",
        DrawingTool::ShortSetup => "शॉर्ट सेटअप",
        DrawingTool::Highlighter => "हाइलाइटर",
        DrawingTool::Callout => "कॉलआउट",
    }
}

pub(super) fn drawing_group_name(group: usize) -> &'static str {
    ["रेखाएँ", "फ़िबोनाची", "आकृतियाँ", "ब्रश", "टेक्स्ट", "पूर्वानुमान और माप"][group]
}

pub(super) fn drawing_note_default() -> &'static str {
    "टेक्स्ट"
}

pub(super) fn drawing_lock_tool_hover() -> &'static str {
    "ड्रॉइंग मोड में बने रहें (टूल लॉक करें)"
}

pub(super) fn drawing_toggle_all_hover(currently_shown: bool) -> &'static str {
    match currently_shown {
        true => "सभी ड्रॉइंग छिपाएँ",
        false => "सभी ड्रॉइंग दिखाएँ",
    }
}

pub(super) fn drawing_remove_selected_hover() -> &'static str {
    "चुनी हुई ड्रॉइंग हटाएँ (Del)"
}

pub(super) fn drawing_remove_all_hover(count: usize) -> String {
    format!("सभी ड्रॉइंग हटाएँ ({count})")
}

pub(super) fn drawing_magnifier_hover(currently_on: bool) -> &'static str {
    match currently_on {
        true => "मैग्निफ़ायर छिपाएँ",
        false => "मैग्निफ़ायर दिखाएँ (कर्सर के पास छोटे टाइमफ़्रेम का विवरण)",
    }
}

pub(super) fn drawing_magnet_hover(currently_on: bool) -> &'static str {
    match currently_on {
        true => "मैग्नेट मोड: चालू (OHLC पर स्नैप — रोकने के लिए Ctrl दबाए रखें)",
        false => "मैग्नेट मोड: बंद (कैंडल के OHLC पर स्नैप के लिए Ctrl दबाए रखें)",
    }
}

pub(super) fn transparency_hover(currently_on: bool) -> &'static str {
    match currently_on {
        true => "पारदर्शिता: चालू (विकल्पों के लिए राइट-क्लिक करें)",
        false => "पारदर्शिता: बंद (विकल्पों के लिए राइट-क्लिक करें)",
    }
}

pub(super) fn transparency_menu_labels() -> [&'static str; 3] {
    ["पारदर्शिता (सबसे ऊपर)", "अपारदर्शिता", "क्लिक-थ्रू (Ctrl+Shift+F12)"]
}

pub(super) fn chart_search_ticker_hint() -> &'static str {
    "सिंबल खोजें..."
}

pub(super) fn chart_add_alarm_hint() -> &'static str {
    "अलार्म जोड़ें"
}

pub(super) fn chart_set_stop_tag(is_tp: bool) -> &'static str {
    match is_tp {
        true => "TP सेट करें",
        false => "SL सेट करें",
    }
}

pub(super) fn chart_loading_history_badge() -> &'static str {
    "[इतिहास लोड हो रहा है...]"
}

pub(super) fn chart_close_section_hover() -> &'static str {
    "चार्ट सेक्शन बंद करें"
}

pub(super) fn quick_order_open_hover() -> &'static str {
    "क्विक ऑर्डर"
}

pub(super) fn quick_order_close_hover() -> &'static str {
    "क्विक ऑर्डर समेटें"
}

pub(super) fn quick_order_lots_hover() -> &'static str {
    "लॉट आकार (खींचें या टाइप करें)"
}

pub(super) fn quick_order_sell() -> &'static str {
    "बेचें"
}

pub(super) fn quick_order_buy() -> &'static str {
    "खरीदें"
}

pub(super) fn chart_retry_load_btn() -> &'static str {
    "फिर कोशिश करें"
}

pub(super) fn chart_waiting_for_candles(symbol: &str, timeframe: &str) -> String {
    format!("{symbol} ({timeframe}) की कैंडल की प्रतीक्षा...\nसुनिश्चित करें कि MetaTrader 5 चल रहा है।")
}

pub(super) fn chart_timed_out_loading(symbol: &str, timeframe: &str) -> String {
    format!(
        "{symbol} ({timeframe}) की कैंडल लोड करने का समय समाप्त हो गया।\n\"फिर कोशिश करें\" पर क्लिक करें या MetaTrader 5 जाँचें।"
    )
}

pub(super) fn chart_auto_pill_label() -> &'static str {
    "ऑटो"
}

pub(super) fn chart_market_closed_label() -> &'static str {
    "बंद"
}

pub(super) fn chart_magnifier_loading(timeframe: &str) -> String {
    format!("{timeframe} लोड हो रहा है...")
}

pub(super) fn chart_magnifier_no_data(timeframe: &str) -> String {
    format!("{timeframe} का कोई डेटा नहीं")
}

pub(super) fn broadcast_lot_mode_label(same_lot: bool) -> &'static str {
    match same_lot {
        true => "सभी पर समान लॉट",
        false => "इक्विटी के अनुपात में",
    }
}
