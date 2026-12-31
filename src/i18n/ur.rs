//! Urdu translations, using the transliterated terms common on trading platforms.

use super::*;

const AGENDA: AgendaStrings = AgendaStrings {
    months: [
        "جنوری", "فروری", "مارچ", "اپریل", "مئی", "جون", "جولائی", "اگست", "ستمبر",
        "اکتوبر", "نومبر", "دسمبر",
    ],
    weekdays: ["پیر", "منگل", "بدھ", "جمعرات", "جمعہ", "ہفتہ", "اتوار"],
    prev_month: "پچھلا مہینہ",
    next_month: "اگلا مہینہ",
    today: "آج",
    load_failed: "ہسٹری لوڈ نہیں ہو سکی، جلد دوبارہ کوشش ہوگی",
    net_pnl: "ماہانہ خالص نفع/نقصان",
    total_win: "کل منافع",
    total_loss: "کل نقصان",
    trading_days: "ٹریڈنگ کے دن",
    trades: "ٹریڈز",
    win_days: "منافع والے دن",
    loss_days: "نقصان والے دن",
    no_trades: "اس دن کوئی ٹریڈ نہیں",
    realized: "حاصل شدہ",
    floating: "فلوٹنگ",
    return_label: "ریٹرن",
    performance: "کارکردگی",
    win_rate: "جیت کی شرح",
    wins: "منافع بخش",
    losses: "نقصان والی",
    breakeven: "بریک ایون",
    profit_factor: "پرافٹ فیکٹر",
    expectancy: "متوقع منافع",
    risk_reward: "رسک / منافع",
    avg_win: "اوسط منافع",
    avg_loss: "اوسط نقصان",
    best_trade: "بہترین ٹریڈ",
    worst_trade: "بدترین ٹریڈ",
    max_drawdown: "زیادہ سے زیادہ ڈرا ڈاؤن",
    sharpe: "شارپ ریشو",
    tip_profit_factor: "کل منافع / کل نقصان",
    tip_expectancy: "فی بند ٹریڈ خالص نفع/نقصان (کمیشن اور سویپ سمیت)",
    tip_risk_reward: "اوسط منافع / اوسط نقصان",
    tip_max_drawdown: "اس مہینے حاصل شدہ نفع/نقصان کی بلند ترین سطح سے سب سے بڑی کمی",
    tip_sharpe: "ٹریڈنگ کے دنوں کا روزانہ نفع/نقصان، سالانہ بنیاد پر (√252)، رسک فری شرح 0",
};

const NEWS: NewsStrings = NewsStrings {
    refresh: "ریفریش کریں",
    loading: "خبریں لوڈ ہو رہی ہیں...",
    updated: "اپ ڈیٹ ہوا",
    failed: "خبریں لوڈ نہیں ہو سکیں",
    high: "زیادہ",
    medium: "درمیانہ",
    low: "کم",
    symbol_only: "صرف چارٹ کا سمبل",
    show_past: "گزشتہ خبریں دکھائیں",
    search: "کرنسی یا ایونٹ...",
    show_on_chart: "چارٹ پر خبریں دکھائیں",
    sound_alert: "زیادہ اثر والی خبر سے 5 منٹ پہلے آواز",
    no_events: "کوئی مماثل ایونٹ نہیں",
    countdown: "{} میں",
    actual: "اصل",
    forecast: "پیش گوئی",
    previous: "پچھلا",
};

const TAGS: LogTagStrings = LogTagStrings {
    guardian: "Guardian",
    bridge: "برج",
    mt5_ipc: "MT5 IPC",
    system: "سسٹم",
    tools: "ٹولز",
    alert: "الرٹ",
    trade: "ٹریڈ",
    worker: "بیک گراؤنڈ",
};

const MENU: MenuStrings = MenuStrings {
    file: "فائل",
    file_new_chart: "نیا چارٹ",
    file_more_symbols: "مزید سمبلز",
    file_open_deleted: "حذف شدہ کھولیں",
    file_no_closed_charts: "کوئی بند چارٹ نہیں",
    file_profiles: "پروفائلز",
    file_default: "ڈیفالٹ",
    file_save_as: "بطور محفوظ کریں...",
    file_remove: "ہٹائیں",
    file_close: "بند کریں",
    file_save: "محفوظ کریں",
    file_save_as_picture: "تصویر کے طور پر محفوظ کریں...",
    file_open_data_folder: "ڈیٹا فولڈر کھولیں",
    file_print_setup: "پرنٹ سیٹ اپ...",
    file_print_preview: "پرنٹ کا پیش منظر",
    file_print: "پرنٹ کریں...",
    file_switch_primary_account: "بنیادی اکاؤنٹ تبدیل کریں",
    file_auto_mt5_terminal: "خودکار MT5 ٹرمینل",
    file_login_to_trade_account: "ٹریڈنگ اکاؤنٹ میں لاگ ان کریں...",
    file_exit: "باہر نکلیں",

    view: "دیکھیں",
    view_theme: "تھیم",
    view_dark_theme: "گہری تھیم",
    view_light_theme: "ہلکی تھیم",
    view_languages: "زبانیں",
    view_toolbars: "ٹول بارز",
    view_standard_timeframes: "معیاری / ٹائم فریمز",
    view_line_studies: "لائن اسٹڈیز (ڈرائنگ ٹولز)",
    view_status_bar: "اسٹیٹس بار",
    view_charts_bar: "چارٹس بار",
    view_symbols: "سمبلز",
    view_depth_of_market: "مارکیٹ ڈیپتھ",
    view_market_watch: "مارکیٹ واچ",
    view_multi_account_pipes: "ملٹی اکاؤنٹ پائپس",
    view_data_window: "ڈیٹا ونڈو",
    view_navigator: "نیویگیٹر",
    view_toolbox: "ٹول باکس",
    view_strategy_tester: "اسٹریٹجی ٹیسٹر",
    view_full_screen: "فل اسکرین",

    insert: "شامل کریں",
    insert_indicators: "انڈیکیٹرز",
    insert_trend: "ٹرینڈ",
    insert_ma_ema20: "موونگ ایوریج (EMA 20)",
    insert_ma_ema50: "موونگ ایوریج (EMA 50)",
    insert_bollinger_bands: "بولنجر بینڈز",
    insert_ichimoku: "اچیموکو کنکو ہیو",
    insert_parabolic_sar: "پیرابولک SAR",
    insert_oscillators: "آسیلیٹرز",
    insert_rsi: "ریلیٹو اسٹرینتھ انڈیکس (RSI)",
    insert_macd: "MACD",
    insert_stochastic: "اسٹوکیسٹک آسیلیٹر",
    insert_cci: "کموڈٹی چینل انڈیکس (CCI)",
    insert_volumes: "والیومز",
    insert_volumes_histogram: "والیومز (ہسٹوگرام)",
    insert_accum_dist: "اکیومولیشن/ڈسٹری بیوشن",
    insert_money_flow_index: "منی فلو انڈیکس",
    insert_bill_williams: "بل ولیمز",
    insert_alligator: "ایلیگیٹر",
    insert_awesome_oscillator: "آسم آسیلیٹر",
    insert_fractals: "فریکٹلز",
    insert_custom: "حسب ضرورت",
    insert_no_custom_indicators: "کوئی کسٹم انڈیکیٹر لوڈ نہیں ہے",
    insert_objects: "آبجیکٹس",
    insert_lines: "لائنیں",
    insert_vertical_line: "عمودی لائن",
    insert_horizontal_line: "افقی لائن",
    insert_trendline: "ٹرینڈ لائن",
    insert_ray: "رے",
    insert_channels: "چینلز",
    insert_equidistant_channel: "مساوی فاصلے کا چینل",
    insert_linear_regression_channel: "لینیئر ریگریشن چینل",
    insert_gann: "گین",
    insert_gann_line: "گین لائن",
    insert_gann_fan: "گین فین",
    insert_gann_grid: "گین گرڈ",
    insert_fibonacci: "فبوناچی",
    insert_fib_retracement: "فبوناچی ریٹریسمنٹ",
    insert_fib_expansion: "فبوناچی ایکسپینشن",
    insert_shapes: "اشکال",
    insert_rectangle: "مستطیل",
    insert_triangle: "مثلث",
    insert_ellipse: "بیضوی",
    insert_arrows: "تیر",
    insert_arrow_up: "اوپر کا تیر",
    insert_arrow_down: "نیچے کا تیر",
    insert_check_sign: "درست کا نشان",
    insert_experts: "ایکسپرٹس",
    insert_run_inside_mt5: "MT5 ٹرمینل کے اندر چلائیں",
    insert_scripts: "اسکرپٹس",

    charts: "چارٹس",
    charts_indicator_list: "انڈیکیٹرز کی فہرست",
    charts_ema20: "EMA 20",
    charts_ema50: "EMA 50",
    charts_volumes: "والیومز",
    charts_object_list: "آبجیکٹس کی فہرست",
    charts_delete_all_objects: "تمام آبجیکٹس حذف کریں",
    charts_bar_chart: "بار چارٹ",
    charts_candlesticks: "کینڈل اسٹکس",
    charts_line_chart: "لائن چارٹ",
    charts_renko_chart: "رینکو",
    charts_timeframes: "ٹائم فریمز",
    charts_m45_synthetic: "45m (مصنوعی)",
    charts_templates: "ٹیمپلیٹس",
    charts_save_template: "ٹیمپلیٹ محفوظ کریں...",
    charts_load_template: "ٹیمپلیٹ لوڈ کریں...",
    charts_remove_template: "ٹیمپلیٹ ہٹائیں",
    charts_grid: "گرڈ",
    charts_auto_scroll: "آٹو اسکرول",
    charts_chart_shift: "چارٹ شفٹ",
    charts_trade_levels: "ٹریڈ لیولز (انٹری / SL / TP)",
    charts_zoom_in: "زوم اِن",
    charts_zoom_out: "زوم آؤٹ",
    charts_reset_view: "اسکیل / منظر ری سیٹ کریں",
    charts_step_by_step: "مرحلہ وار",
    charts_refresh: "ریفریش کریں",
    charts_properties: "خصوصیات...",

    tools: "ٹولز",
    tools_new_order: "نیا آرڈر",
    tools_global_variables: "گلوبل ویری ایبلز",
    tools_metaquotes_editor: "MetaQuotes Language ایڈیٹر",
    tools_task_manager: "ٹاسک مینیجر",
    tools_settings: "سیٹنگز...",

    window: "ونڈو",
    window_chart_layout: "چارٹ لے آؤٹ (1-8)",
    window_show_all_panels: "تمام پینلز دکھائیں",
    window_focus_chart_only: "صرف چارٹ موڈ (سائیڈ بارز چھپائیں)",

    help: "مدد",
    help_topics: "مدد کے موضوعات",
    help_video_guides: "ویڈیو گائیڈز",
    help_mql5_docs: "MQL5 دستاویزات",
    help_mql5_community: "MQL5 کمیونٹی",
    help_check_updates: "اپ ڈیٹس چیک کریں",
    help_about: "تعارف...",

    titlebar_close: "بند کریں",
    titlebar_restore: "بحال کریں",
    titlebar_maximize: "بڑا کریں",
    titlebar_minimize: "چھوٹا کریں",
};

const SHELL: ShellStrings = ShellStrings {
    toolbar_news: "خبریں",
    toolbar_orders: "آرڈرز",
    toolbar_charts_label: "چارٹس:",
    toolbar_layout_hover: "چارٹ کے حصے کو 1-8 آزاد حصوں میں تقسیم کریں",
    tf_bar_hover: "ٹائم فریمز حسب ضرورت بنانے کے لیے رائٹ کلک کریں",
    tf_bar_title: "اوپری بار کے ٹائم فریمز",
    tf_bar_add: "شامل کریں",
    tf_bar_add_hint: "3m, 2h, 2d",
    tf_bar_normal: "عام (بٹنوں کی قطار)",
    tf_bar_small: "چھوٹا (ڈراپ ڈاؤن)",

    rail_watchlist_hover: "واچ لسٹ (Ctrl+M)",
    rail_drawings_hover: "ڈرائنگز",
    rail_indicators_hover: "انڈیکیٹرز",
    rail_alarms_hover: "الارمز / پرائس الرٹس",
    rail_accounts_hover: "ملٹی اکاؤنٹ MT5 پائپس (بیک وقت ٹریڈنگ)",
    rail_guardian_hover: "Guardian (اکاؤنٹ کو نقصان سے تحفظ)",
    rail_agenda_hover: "ایجنڈا (روزانہ نفع/نقصان کیلنڈر)",
    drawer_agenda_title: "ایجنڈا",
    rail_news_hover: "خبریں (معاشی کیلنڈر)",
    drawer_news_title: "خبریں",

    drawer_watchlist_title: "واچ لسٹ",
    drawer_drawings_title: "ڈرائنگز",
    drawer_indicators_title: "انڈیکیٹرز",
    drawer_alarms_title: "الارمز",
    drawer_accounts_title: "ملٹی اکاؤنٹس",
    drawer_guardian_title: "GUARDIAN",
    drawer_collapse_hover: "پینل سمیٹیں",

    status_mt5_connected: "MT5 منسلک ہے",
    status_waiting_for_mt5: "MetaTrader 5 IPC کا انتظار...",
    status_balance_masked: "بیلنس: ••••   ایکویٹی: ••••   مارجن: ••••   فری مارجن: ••••   مارجن لیول: ••••",
    status_pl_masked: "نفع/نقصان: ••••",

    toolbox_btn_close_label: "ٹول باکس",
    toolbox_btn_close_hover: "ٹول باکس بند کریں (Ctrl+T)",
    toolbox_btn_open_label: "ٹول باکس",
    toolbox_btn_open_hover: "ٹول باکس کھولیں (Ctrl+T)",
};

const SETTINGS: SettingsStrings = SettingsStrings {
    window_title: "سیٹنگز",
    tab_general: "عمومی",
    tab_theme: "تھیم",
    tab_chart: "چارٹ",
    tab_workspace: "ورک اسپیس",
    tab_connection: "کنکشن",
    theme_heading: "تھیم",
    theme_dark_label: "گہری",
    theme_light_label: "ہلکی",
    font_label: "فونٹ:",
    font_default: "egui ڈیفالٹ",
    font_size_label: "فونٹ کا سائز:",
    language_heading: "زبان",
    timezone_heading: "ٹائم زون",
    timezone_auto: "خودکار (PC کا ٹائم زون)",
    timezone_select_label: "ٹائم زون:",
    chart_indicators_heading: "چارٹ اور انڈیکیٹرز",
    style_label: "اسٹائل:",
    style_bars: "بارز",
    style_candles: "کینڈلز",
    style_line: "لائن",
    style_renko: "رینکو",
    renko_brick_size_label: "رینکو برک کا سائز:",
    renko_brick_size_hover: "ہر رینکو برک کا مقررہ قیمتی سائز۔ ATR کی بنیاد پر خودکار سائز کے لیے 0 رکھیں۔",
    renko_auto_hint: "(0 = خودکار)",
    show_grid: "گرڈ دکھائیں",
    show_volume: "والیوم دکھائیں",
    show_trade_lines: "آرڈر / پوزیشن لائنیں دکھائیں",
    show_bid_ask_lines: "Bid / Ask قیمت کی لائنیں دکھائیں",
    hide_mt5_windows: "ٹاسک بار سے MT5 ونڈوز چھپائیں",
    show_chart_ohlc: "چارٹ ہیڈر میں OHLCV دکھائیں",
    show_chart_bid_ask: "چارٹ ہیڈر میں Bid/Ask/Spread دکھائیں",
    chart_hover_mode: "ہوور فوکس موڈ (ماؤس لے جانے پر بڑا کریں)",
    chart_hover_mode_hover: "ایک سے زیادہ چارٹس والے لے آؤٹ میں، ماؤس جس چارٹ پر ہو وہ نمایاں ہو کر بڑا ہو جاتا ہے۔",
    chart_hover_style_hover: "کلاسک: ماؤس کے نیچے والا چارٹ بڑا ہوتا ہے اور ساتھ والے چارٹس ایڈجسٹ ہو جاتے ہیں۔ پاپ اپ: ماؤس کے نیچے والا چارٹ باقی چارٹس کو چھوٹا کیے بغیر اوپر بڑا دکھائی دیتا ہے۔",
    hover_style_classic: "کلاسک",
    hover_style_popup: "پاپ اپ",
    chart_hover_deadzone_label: "چارٹس کے درمیان ڈیڈ زون:",
    chart_hover_deadzone_hover: "فوکس ساتھ والے چارٹ پر جانے سے پہلے کرسر کو چارٹ کے کنارے سے کتنے اضافی پکسلز آگے جانا ہوگا۔",
    auto_scroll: "آٹو اسکرول",
    chart_shift: "چارٹ شفٹ",
    workspace_panels_heading: "ورک اسپیس پینلز",
    chart_tabs_heading: "چارٹ ٹیبز",
    tab_size_label: "سائز",
    top_toolbar: "اوپری ٹول بار",
    left_drawing_toolbar: "بائیں ڈرائنگ ٹول بار",
    bottom_status_bar: "نچلی اسٹیٹس بار",
    bottom_toolbox: "نچلا ٹول باکس",
    wide_mode: "وائیڈ موڈ",
    wide_mode_hover: "چارٹ کو زیادہ جگہ دینے کے لیے نیچے منتخب کردہ بارز چھپاتا ہے؛ کرسر کنارے پر لے جانے سے وہ چارٹ کے اوپر ظاہر ہو جاتی ہیں۔",
    wide_mode_hide_top: "اوپر",
    wide_mode_hide_left: "بائیں",
    wide_mode_hide_right: "دائیں",
    bridge_engine_heading: "MT5 برج انجن",
    privacy_heading: "رازداری",
    hide_sensitive_info: "حساس معلومات چھپائیں",
    hide_sensitive_info_hover: "مینیو، ٹول باکس اور چارٹس میں بیلنس، ایکویٹی، مارجن، اکاؤنٹ ID/سرور، منافع اور آرڈر/پوزیشن کے والیوم چھپاتا ہے۔",
    restricted_mode: "محدود موڈ (صرف چارٹس)",
    restricted_mode_hover: "فعال ہونے پر آرڈرز/پوزیشنز کھولنا، بھیجنا، تبدیل کرنا اور بند کرنا (آرڈر ٹکٹ، کوئیک آرڈر، ٹریڈ سیٹ اپ، ٹول باکس، چارٹ لائنیں، Copy Trader) بلاک رہتا ہے۔ ٹریڈ کرنے کے لیے اسے بند کریں۔",
    restricted_warning: "آپ محدود موڈ (صرف چارٹس) میں ہیں۔ آرڈر بھیجنے یا بند کرنے کے لیے سیٹنگز میں محدود موڈ بند کریں۔",
    restricted_open_settings: "سیٹنگز کھولیں",
    restricted_disclaimer_title: "دستبرداری اور رسک کا انتباہ",
    restricted_disclaimer_body: "محدود موڈ بند کر کے آپ حقیقی آرڈرز بھیجنے، تبدیل کرنے اور بند کرنے، کوئیک آرڈر، ٹریڈ سیٹ اپ، چارٹ کی آرڈر لائنوں، Guardian اور Copy Trader کی عمل درآمدی کو فعال کرتے ہیں۔\n\nAdvanced Meta UI بغیر کسی وارنٹی کے \"جیسا ہے\" کی بنیاد پر فراہم کیا جاتا ہے۔ مالیاتی آلات کی ٹریڈنگ میں زیادہ رسک ہوتا ہے اور سافٹ ویئر یا کنکشن کی خرابیاں ہو سکتی ہیں۔ اس سافٹ ویئر کے استعمال سے ہونے والے مالی نقصان، عمل درآمد کی غلطیوں یا کسی بھی ہرجانے کے لیے مصنفین اور معاونین ذمہ دار نہیں ہیں۔\n\nکیا آپ پوری ذمہ داری قبول کرتے ہیں اور محدود موڈ بند کرنا چاہتے ہیں؟",
    restricted_disclaimer_accept: "قبول کریں اور محدود موڈ بند کریں",
    restricted_disclaimer_decline: "منسوخ کریں (محدود موڈ برقرار رکھیں)",
    algo_trading_title: "MT5 میں الگو ٹریڈنگ بند ہے",
    algo_trading_warning: "MetaTrader 5 نے آرڈر مسترد کر دیا کیونکہ الگو ٹریڈنگ (خودکار ٹریڈنگ) بند ہے۔\n\nMetaTrader 5 ٹرمینل کھولیں اور اوپری ٹول بار میں \"Algo Trading\" پر کلک کریں (یا Ctrl+E دبائیں) تاکہ وہ سبز ہو جائے، پھر دوبارہ کوشش کریں۔",
    algo_trading_ok: "ٹھیک ہے",
};

const ABOUT: AboutStrings = AboutStrings {
    window_title: "Advanced Meta UI کا تعارف",
    heading_version: "Advanced Meta UI v0.1.0",
    subtitle: "MetaTrader 5 کے لیے نیٹو Rust (eframe/egui) ڈیسک ٹاپ ورک اسپیس",
    bullet_ipc: "• MetaTrader 5 کے ساتھ نیٹو Rust Named Pipe IPC، ضرورت پڑنے پر خودکار طور پر Python کا استعمال",
    bullet_m45: "• 15m بارز سے درست طور پر بنایا گیا مصنوعی 45m ٹائم فریم",
    bullet_sltp_drag: "• SL / TP لائنوں کو گھسیٹ کر بدلنا اور انٹری لائن سے اسٹاپ بنانا",
    broker_line_masked: "بروکر: ••••• | اکاؤنٹ #•••• | •••••",
};

const WELCOME: WelcomeStrings = WelcomeStrings {
    changelog_title_prefix: "نیا کیا ہے",
    continue_btn: "جاری رکھیں",
    donation_title: "Advanced Meta UI کی حمایت کریں",
    donation_message: "Advanced Meta UI استعمال کرنے کا شکریہ! اگر یہ سافٹ ویئر آپ کے لیے مفید ہے اور آپ اس کی مسلسل ترقی میں تعاون کرنا چاہتے ہیں تو USDT میں عطیات کا خیر مقدم ہے:",
    donation_network_note: "بھیجنے سے پہلے یقینی بنائیں کہ آپ نے درست نیٹ ورک منتخب کیا ہے۔",
    copy_btn: "کاپی کریں",
    copied_btn: "کاپی ہو گیا!",
    qr_btn: "QR",
    qr_hide_btn: "QR چھپائیں",
    back_btn: "واپس",
    close_btn: "بند کریں",
    added_heading: "شامل کیا گیا",
    changed_heading: "تبدیل کیا گیا",
    fixed_heading: "درست کیا گیا",
    added_items: &[
        "RSI اور MACD آسیلیٹرز: ٹائم بار کے اوپر سائز تبدیل ہونے والے ذیلی پینلز میں RSI اور MACD (12, 26, 9)، مدت، رنگ اور لائن کی موٹائی قابل تبدیلی۔",
        "کثیر لسانی سپورٹ: 8 نئی زبانیں، پہلی بار چلانے پر Windows کی زبان کی خودکار شناخت، اور ہر زبان کے لیے فونٹ فلٹر اور خودکار تبدیلی۔",
        "رینڈرر بینچ مارک اور کارکردگی ٹیب: OpenGL کے ساتھ wgpu (DirectX 12 / Vulkan) اور ایک بار کا بینچ مارک، نیا سیٹنگز -> کارکردگی ٹیب، اور ڈائنامک انڈیکیٹر حساب کا آپشن۔",
        "اپ ڈیٹ چیکر: آغاز پر GitHub Releases سے ریلیز کی تاریخ کی جانچ اور معلومات کے پینل میں اپ ڈیٹس چیک کریں بٹن۔",
        "ٹائم زون اور FX سیشنز: سیٹنگز میں خودکار/دستی UTC آفسیٹ اور خبروں کے اوپر FX سیشنز ٹائم لائن پر گھنٹوں کے نشان۔",
        "چارٹ سے ٹریڈ اور جزوی بندش: ہوور پر SL/TP، ٹریڈ لائنوں پر رائٹ/مڈل کلک سے بند/منسوخ، اور ٹول باکس ٹریڈز میں ملٹی اکاؤنٹ کاپی کے ساتھ جزوی بندش۔",
    ],
    changed_items: &[
        "الگ کنفیگ فائلیں: workspace.json کو workspace.json، drawings.json، accounts.json اور guardian.json میں تقسیم کیا گیا۔",
        "الارم، ٹول بار اور دائیں ریل: الارم اب Active/Passive ٹوگل کے ساتھ Crosses پر، والیوم انڈیکیٹرز میں اور خبروں کا ٹوگل اوپری بار میں، کیلنڈر ٹیب ہٹا دیا گیا، ملٹی اکاؤنٹس اور Guardian معلومات اور سیٹنگز کے درمیان۔",
        "ونڈو موڈ میں اوپری بار: ٹائم فریمز ڈراپ ڈاؤن میں، بار اب ونڈو بٹنوں پر نہیں چڑھتی، اور ونڈو کو بار پر کہیں سے بھی گھسیٹا جا سکتا ہے۔",
        "محدود موڈ کے ڈیفالٹس: محدود موڈ بند ہونے پر ملٹی اکاؤنٹس اور Guardian اب بطور ڈیفالٹ بند ہیں۔",
    ],
    fixed_items: &[
        "CPU اور رینڈرنگ کارکردگی: فارغ وقت میں drawings.json لکھنا ختم، پس منظر کی ری پینٹ محدود، انڈیکیٹر کیش اور لائن سادگی شامل، بند مارکیٹ میں کینڈل دوبارہ لانے کا لوپ درست۔",
        "کینڈل ہسٹری اور کنکشن کا استحکام: MT5 پائپ کالز پر وقت کی حد، 2,000 کینڈل پری لوڈ والا کیش، ٹیب بدلنے یا غیر دستیاب سمبل پر اب کنکشن نہیں ٹوٹتا۔",
        "سیٹ اپ ٹول، ٹول باکس اور آسیلیٹرز: آخری کینڈل پر Auto موڈ اب مارکیٹ آرڈر دیتا ہے؛ ٹول باکس ٹیب کرسر، ملٹی اکاؤنٹ جزوی بندش سنک اور کراس ہیئر وقت لیبل کی حد درست کی گئی۔",
    ],
};

const ORDER_TICKET: OrderTicketStrings = OrderTicketStrings {
    volume_lots: "والیوم (لاٹس)",
    limit_stop_price: "Limit / Stop قیمت",
    entry_price_hint: "انٹری قیمت",
    stop_loss: "اسٹاپ لاس",
    take_profit: "ٹیک پرافٹ",
    optional_hint: "اختیاری",
    primary_account_label: "بنیادی اکاؤنٹ:",
    primary_account_hover: "بنیادی اکاؤنٹ انفرادی آرڈرز پر عمل کرتا ہے (جب براڈکاسٹ بند ہو) اور ایکویٹی کے تناسب والے موڈ کے لیے حوالہ جاتی ایکویٹی فراہم کرتا ہے۔",
    lot_label: "لاٹ:",
    sync_sltp_close: "منسلک اکاؤنٹس میں SL/TP اور بندش ہم آہنگ کریں",
    primary_btn: "بنیادی",
    set_primary_btn: "بنیادی بنائیں",
    sell_label: "فروخت",
    buy_label: "خرید",
    need_login_hint: "آرڈر بھیجنے کے لیے MetaTrader 5 کھولیں اور لاگ ان کریں۔",
};

const ACCOUNTS: AccountsStrings = AccountsStrings {
    auto_mt5_terminal: "خودکار MT5 ٹرمینل",
    scan_pipes_btn: "پائپس تلاش کریں",
    new_order_btn: "نیا آرڈر (F9)",
    primary_account_heading: "بنیادی اکاؤنٹ",
    primary_account_hint: "چارٹ کی قیمتیں، انفرادی آرڈرز اور ایکویٹی کے تناسب کا حوالہ۔",
    broadcast_checkbox: "نئے آرڈرز تمام منتخب اکاؤنٹس پر بھیجیں",
    sync_sltp_checkbox: "منسلک اکاؤنٹس میں SL/TP اور بندش ہم آہنگ کریں",
    auto_copy_checkbox: "ٹریڈز کاپی کریں (بنیادی -> فعال)",
    copy_switch_label: "ملٹی اکاؤنٹس (مرکزی سوئچ)",
    copy_active: "فعال",
    copy_inactive: "غیر فعال",
    lot_mode_label: "لاٹ موڈ:",
    bridge_label: "برج:",
    no_terminals_hint: "ابھی تک کوئی MT5 ٹرمینل نہیں ملا۔",
    offline_badge: "آف لائن",
    set_as_primary_radio: "بنیادی کے طور پر سیٹ کریں",
    trade_enabled: "فعال",
    trade_disabled: "غیر فعال",
    tm_heading: "ٹریڈ میچنگ سسٹم",
    tm_src_tag: "ٹیگ",
    tm_src_ticket: "ٹکٹ سے",
    tm_non_matching: "بغیر جوڑ",
    tm_blocked: "ٹکٹ کا جوڑ نہیں ملا — SL/TP ہم آہنگی بلاک ہے",
    tm_match_btn: "جوڑیں",
    tm_unmatch_btn: "الگ کریں",
    tm_pick_primary: "بنیادی ٹکٹ…",
    tm_pick_target: "اکاؤنٹ کا ٹکٹ…",
    tm_no_primary: "بنیادی اکاؤنٹ پر کوئی پوزیشن نہیں۔",
    create_account_hint: "نئے اکاؤنٹ کا فولڈر (مثلاً Account 2)",
    create_account_btn: "MT5 اکاؤنٹ بنائیں",
    lock_account_order: "اکاؤنٹس کی ترتیب لاک کریں",
};

const WATCHLIST: WatchlistStrings = WatchlistStrings {
    filter_hint: "سمبلز فلٹر کریں...",
    add_hint: "شامل کریں (مثلاً US30)",
    empty_hint: "واچ لسٹ خالی ہے۔ اوپر سمبل شامل کریں۔",
    market_watch_matches: "مارکیٹ واچ میں ملنے والے نتائج:",
    col_symbol: "سمبل",
    col_bid: "Bid",
    col_ask: "Ask",
    col_spread: "اسپریڈ",
    col_change: "تبدیلی %",
};

const ALARMS: AlarmsStrings = AlarmsStrings {
    price_value_hint: "قیمت / قدر",
    now_btn: "ابھی",
    now_hover: "موجودہ قیمت بھریں",
    note_hint: "نوٹ (اختیاری)",
    create_alarm_btn: "+ الارم بنائیں",
    sound_on: "آواز: آن",
    sound_muted: "آواز: خاموش",
    sound_toggle_hover: "الارم کی اطلاعی آواز آن/آف کریں",
    test_sound_btn: "آواز آزمائیں",
    test_sound_hover: "الارم کی آواز چلائیں",
    hide_triggered: "فعال ہو چکا الارم چارٹ سے چھپائیں",
    show_line: "چارٹ پر الارم لائن بنائیں",
    line_style: "لائن اسٹائل",
    line_width: "لائن کی موٹائی",
    line_color: "حسب ضرورت رنگ",
    theme_default: "تھیم ڈیفالٹ",
    no_alarms_hint: "کوئی الارم سیٹ نہیں ہے۔",
    delete_alarm_hover: "الارم حذف کریں",
    armed_label: "فعال",
    paused_label: "غیر فعال",
};

const GUARDIAN: GuardianStrings = GuardianStrings {
    enable_guardian: "Guardian فعال کریں",
    mode_label: "موڈ:",
    mode_warning: "انتباہ",
    mode_warning_hover: "خلاف ورزی دکھاتا ہے مگر ٹریڈنگ نہیں روکتا",
    mode_block: "بلاک",
    mode_block_hover: "خلاف ورزی برقرار رہنے تک نئے آرڈر بھیجنے سے روکتا ہے",
    disabled_hint: "Guardian بند ہے۔",
    all_clear: "سب ٹھیک ہے",
    blocked_heading: "بلاک شدہ:",
    warning_heading: "انتباہ:",
    daily_loss_heading: "روزانہ نقصان کی حد",
    enabled_checkbox: "فعال",
    percent_label: "%",
    dollar_label: "$",
    daily_drawdown_heading: "روزانہ فلوٹنگ ڈرا ڈاؤن",
    cooldown_heading: "منافع کے بعد وقفہ",
    minutes_label: "منٹ:",
    require_sl_heading: "اسٹاپ لاس لازمی کریں",
    require_sl_hint: "صرف بلاک موڈ میں: SL کے بغیر کوئی بھی کھلی پوزیشن پتہ چلنے کے ~60 سیکنڈ بعد بند کر دی جاتی ہے؛ پہلے لاگ میں انتباہ درج ہوتا ہے۔",
    protect_sl_heading: "اسٹاپ لاس کی حفاظت کریں",
    protect_sl_hint: "صرف بلاک موڈ میں: اگر موجودہ پوزیشن کا SL ڈھیلا کیا یا ہٹایا جائے تو Guardian اسے آخری منظور شدہ قدر پر واپس لے آتا ہے۔",
    close_reason_breach: "روزانہ نقصان/ڈرا ڈاؤن کی حد کی خلاف ورزی ہوئی",
    close_reason_no_sl: "مہلت کے اندر اسٹاپ لاس نہیں لگایا گیا",
    tray_show: "دکھائیں",
    tray_exit: "باہر نکلیں",
    tray_tooltip: "Advanced Meta UI (Guardian فعال)",
    minimized_to_tray_log: "Guardian فعال ہے: بند کرنے کے بجائے ایپ کو ٹرے میں چھوٹا کر دیا گیا۔ مکمل بند کرنے کے لیے ٹرے آئیکن سے \"باہر نکلیں\" منتخب کریں۔",
};

const TOOLBOX: ToolboxStrings = ToolboxStrings {
    tab_trades: "ٹریڈ",
    tab_exposure: "ایکسپوژر",
    tab_history: "ہسٹری",
    tab_news: "خبریں",
    tab_mailbox: "میل باکس",
    tab_calendar: "کیلنڈر",
    tab_alerts: "الرٹس",
    tab_articles: "مضامین",
    tab_codebase: "کوڈ بیس",
    tab_experts: "ایکسپرٹس",
    tab_journal: "جرنل",

    expand_panel_hover: "نچلا پینل بڑا کریں",
    minimize_panel_hover: "نچلا پینل چھوٹا کریں",
    close_panel_hover: "نچلا پینل بند کریں (Ctrl+T)",

    btn_save: "محفوظ کریں",
    btn_cancel: "منسوخ کریں",
    btn_edit: "ترمیم کریں",
    btn_close: "بند کریں",
    btn_partial_close: "جزوی",
    btn_delete: "حذف کریں",
    pending_label: "زیر التوا",

    col_ticket: "ٹکٹ",
    col_symbol: "سمبل",
    col_type: "قسم",
    col_lots: "لاٹس",
    col_open_price: "اوپن/قیمت",
    col_current: "موجودہ",
    col_sl: "SL",
    col_tp: "TP",
    col_swap: "سویپ",
    col_profit: "منافع",
    col_actions: "اقدامات",
    trades_empty: "کوئی کھلی پوزیشن یا زیر التوا آرڈر نہیں",

    col_asset: "اثاثہ",
    col_net_volume: "خالص والیوم",
    col_share_pct: "حصہ (%)",
    exposure_empty: "ابھی ایکسپوژر کا کوئی ڈیٹا نہیں۔",

    today_label: "آج",
    loading_label: "لوڈ ہو رہا ہے...",
    refresh_btn: "ریفریش کریں",
    col_time: "وقت",
    col_entry: "انٹری",
    col_price: "قیمت",
    col_comm: "کمیشن",
    col_comment: "تبصرہ",
    deals_empty: "اس مدت میں کوئی بند سودا نہیں۔",
    orders_empty: "اس مدت کی ہسٹری میں کوئی آرڈر نہیں۔",
    col_setup: "تشکیل",
    col_state: "حالت",

    news_feed_label: "مارکیٹ کی خبریں (Investing.com Forex RSS)",
    fetching_label: "حاصل کیا جا رہا ہے...",
    refresh_news_btn: "خبریں ریفریش کریں",
    col_published: "شائع شدہ",
    col_headline: "سرخی",
    col_source: "ذریعہ",
    news_empty: "ابھی تک کوئی خبر لوڈ نہیں ہوئی۔",

    mailbox_label: "اکاؤنٹ، عمل درآمد اور الرٹ اطلاعات",
    clear_mailbox_btn: "میل باکس صاف کریں",
    inbox_empty: "ان باکس خالی ہے۔",

    currency_label: "کرنسی:",
    refresh_calendar_btn: "کیلنڈر ریفریش کریں",
    col_date: "تاریخ",
    col_currency: "کرنسی",
    col_impact: "اثر",
    col_event: "ایونٹ",
    col_forecast: "پیش گوئی",
    col_previous: "پچھلا",
    calendar_empty: "فلٹر سے مماثل کوئی کیلنڈر ایونٹ نہیں۔",

    create_alert_btn: "+ الرٹ بنائیں",
    col_condition: "شرط",
    col_target: "ہدف",
    col_hits: "ٹرگرز",
    col_last_triggered: "آخری ٹرگر",
    col_note: "نوٹ",
    col_action: "عمل",
    alerts_empty: "کوئی پرائس الرٹ نہیں بنایا گیا۔",

    filter_label: "فلٹر:",
    browse_articles_link: "تمام MQL5 مضامین دیکھیں",
    col_category: "زمرہ",
    col_title: "عنوان",
    col_summary: "خلاصہ",
    articles_empty: "فلٹر سے مماثل کوئی مضمون نہیں۔",

    search_mql5_hint: "مقامی MQL5 میں تلاش کریں...",
    rescan_mql5_btn: "MQL5 فولڈر دوبارہ اسکین کریں",
    codebase_link_label: "MQL5 CodeBase",
    col_name: "نام",
    col_relative_path: "متعلقہ پاتھ",
    col_size: "سائز",
    col_modified: "ترمیم شدہ",
    codebase_empty: "کوئی مقامی MQL5 فائل نہیں ملی۔",

    filter_logs_hint: "لاگز فلٹر کریں...",
    refresh_logs_btn: "لاگز ریفریش کریں",
    col_message: "پیغام",
    logs_empty: "لاگ میں کوئی اندراج نہیں۔",
    experts_log_title: "MT5 MQL5\\Logs (ایکسپرٹس)",
    journal_log_title: "MT5 جرنل اور برج ایونٹس",
};

const EVENTS: EventsStrings = EventsStrings {
    price_alert_mail_from: "پرائس الرٹ",
    trade_execution_mail_subject: "ٹریڈ پر عمل درآمد",
};

const SETUP_MENU: SetupMenuStrings = SetupMenuStrings {
    new_order_f9: "نیا آرڈر (F9)",
    reset_chart_view: "چارٹ کا منظر ری سیٹ کریں",
    refresh: "ریفریش کریں",
    clear_drawings: "ڈرائنگز صاف کریں",
    settings_ellipsis: "سیٹنگز...",
    long_setup_label: "لانگ سیٹ اپ",
    short_setup_label: "شارٹ سیٹ اپ",
    risk_label: "رسک:",
    entry_label: "انٹری:",
    sl_label: "SL:",
    tp_label: "TP:",
    split_entries_label: "انٹریز تقسیم کریں:",
    extra_tps_label: "اضافی TP:",
    add_tp_btn: "+ TP شامل کریں",
    place_orders_btn: "آرڈر بھیجیں",
    delete_setup_btn: "سیٹ اپ حذف کریں",
    fetching_symbol_info: "سمبل کی معلومات حاصل کی جا رہی ہیں...",
    type_label: "قسم:",
    lot: "لاٹ",
    lot_size_label: "لاٹ سائز",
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
        title: "سمبل کی تلاش",
        hint: "سمبل ٹائپ کریں...",
        no_matches: "کوئی سمبل نہیں ملا",
        current: "موجودہ",
        navigate: "نیویگیٹ کریں",
        switch: "تبدیل کریں",
        close: "بند کریں",
    },
    timeframe_search: TimeframeSearchStrings {
        title: "ٹائم فریم تبدیل کریں",
        unsupported: "معاونت یافتہ نہیں",
        minute: ("منٹ", "منٹ"),
        hour: ("گھنٹہ", "گھنٹے"),
        day: ("دن", "دن"),
        week: ("ہفتہ", "ہفتے"),
        month: ("مہینہ", "مہینے"),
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
        "بیلنس: {balance:.2} {currency}   ایکویٹی: {equity:.2}   مارجن: {margin:.2}   فری مارجن: {free_margin:.2}   مارجن لیول: {margin_level}"
    )
}

pub(super) fn status_pl_line(profit: f64) -> String {
    let label = "نفع/نقصان";
    if profit.abs() < 0.005 {
        format!("{label}: 0.00")
    } else {
        format!("{label}: {profit:+.2}")
    }
}

pub(super) fn settings_active_bridge_line(bridge_label: &str) -> String {
    format!("فعال بنیادی برج: {bridge_label}")
}

pub(super) fn about_broker_line(broker: &str, account: i64, server: &str) -> String {
    format!("بروکر: {broker} | اکاؤنٹ #{account} | {server}")
}

pub(super) fn about_terminal_line(terminal_path: &str) -> String {
    format!("ٹرمینل: {terminal_path}")
}

pub(super) fn order_title(symbol: &str) -> String {
    format!("آرڈر — {symbol}")
}

pub(super) fn send_to_all_enabled_label(enabled_n: usize, connected_n: usize) -> String {
    format!("تمام فعال اکاؤنٹس پر بھیجیں ({enabled_n}/{connected_n})")
}

pub(super) fn account_row_masked(label: &str) -> String {
    format!("{label} (#••••, ایکویٹی ••••)")
}

pub(super) fn account_row(label: &str, login: i64, equity: f64, currency: &str) -> String {
    format!("{label} (#{login}, ایکویٹی {equity:.0} {currency})")
}

pub(super) fn account_row_offline(label: &str) -> String {
    format!("{label} (آف لائن)")
}

pub(super) fn auto_terminal_with_label(label: &str) -> String {
    format!("خودکار ({label})")
}

pub(super) fn active_terminal_label(label: &str) -> String {
    format!("{label} [فعال]")
}

pub(super) fn generic_terminal_label(idx: usize) -> String {
    format!("ٹرمینل {}", idx + 1)
}

pub(super) fn terminal_label_masked(label: &str) -> String {
    format!("{label} (#••••)")
}

pub(super) fn terminal_label_with_login(label: &str, login: i64) -> String {
    format!("{label} (#{login})")
}

pub(super) fn terminal_detail_masked(label: &str) -> String {
    format!("{label} (#•••• • ایکویٹی ••••)")
}

pub(super) fn terminal_detail_with_equity(label: &str, login: i64, equity: f64, currency: &str) -> String {
    format!("{label} (#{login} • ایکویٹی {equity:.0} {currency})")
}

pub(super) fn bridge_mode_switched_msg(mode_label: &str) -> String {
    format!("MT5 برج موڈ تبدیل ہوا -> {mode_label}")
}

pub(super) fn switching_terminal_msg(target: &str) -> String {
    format!("ٹرمینل {target} پر منتقل کیا جا رہا ہے")
}

pub(super) fn auto_label() -> &'static str {
    "خودکار"
}

pub(super) fn open_data_folder_failed_msg(err: &str) -> String {
    format!("ڈیٹا فولڈر نہیں کھل سکا: {err}")
}

pub(super) fn open_data_folder_opened_msg(path: &str) -> String {
    format!("ڈیٹا فولڈر کھولا گیا: {path}")
}

pub(super) fn open_data_folder_opened_msg_masked() -> &'static str {
    "ڈیٹا فولڈر کھولا گیا"
}

pub(super) fn metaeditor_not_found_msg() -> &'static str {
    "MT5 کی انسٹالیشن ڈائریکٹری میں MetaEditor64.exe نہیں ملا۔"
}

pub(super) fn launch_metaeditor_failed_msg(err: &str) -> String {
    format!("MetaEditor شروع نہیں ہو سکا: {err}")
}

pub(super) fn metaeditor_launched_msg() -> &'static str {
    "MetaQuotes Language ایڈیٹر شروع ہو گیا۔"
}

pub(super) fn account_identity_masked() -> &'static str {
    "#•••• • ••••• (1:••)"
}

pub(super) fn account_identity(login: i64, company: &str, leverage: i64) -> String {
    format!("#{login} • {company} (1:{leverage})")
}

pub(super) fn account_bal_eq_masked() -> &'static str {
    "بیلنس •••• | ایکویٹی ••••"
}

pub(super) fn account_bal_eq(balance: f64, equity: f64, currency: &str) -> String {
    format!("بیلنس {balance:.2} | ایکویٹی {equity:.2} {currency}")
}

pub(super) fn account_pos_pending_trade(positions: usize, pending: usize, trade_allowed_word: &str) -> String {
    format!("پوزیشنز: {positions} | زیر التوا: {pending} | ٹریڈنگ: {trade_allowed_word}")
}

pub(super) fn trade_match_summary(matched: usize, non: usize) -> String {
    format!("جوڑ کے ساتھ: {matched} · بغیر جوڑ: {non}")
}

pub(super) fn remove_from_watchlist_hover(sym: &str) -> String {
    format!("{sym} کو واچ لسٹ سے ہٹائیں")
}

pub(super) fn remove_symbol_item(sym: &str) -> String {
    format!("{sym} ہٹائیں")
}

pub(super) fn watchlist_row_hover(sym: &str, bid: &str, ask: &str) -> String {
    format!("{sym}  {bid} / {ask}")
}

pub(super) fn add_symbol_btn(sym: &str) -> String {
    format!("+ {sym}")
}

pub(super) fn alarm_hits_line(hits: u32, last_triggered: &str) -> String {
    format!("ٹرگرز: {hits} ({last_triggered})")
}

pub(super) fn daily_loss_breach_desc(current: f64, limit: f64) -> String {
    format!("روزانہ نقصان کی حد پوری ہو گئی (${current:.2} / حد ${limit:.2})")
}

pub(super) fn daily_drawdown_breach_desc(current: f64, limit: f64) -> String {
    format!("روزانہ ڈرا ڈاؤن کی حد پوری ہو گئی (${current:.2} / حد ${limit:.2})")
}

pub(super) fn daily_loss_breach_desc_masked() -> &'static str {
    "روزانہ نقصان کی حد پوری ہو گئی"
}

pub(super) fn daily_drawdown_breach_desc_masked() -> &'static str {
    "روزانہ ڈرا ڈاؤن کی حد پوری ہو گئی"
}

pub(super) fn cooldown_breach_desc(mins: i64) -> String {
    format!("منافع کے بعد وقفہ جاری ہے ({mins} منٹ باقی)")
}

pub(super) fn guardian_block_reason_msg(joined_breaches: &str) -> String {
    format!("Guardian: {joined_breaches}")
}

pub(super) fn no_sl_warning_msg(ticket: u64) -> String {
    format!(
        "پوزیشن #{ticket} پر اسٹاپ لاس نہیں ہے -- اگر نہ لگایا گیا تو یہ ~60 سیکنڈ میں خودکار طور پر بند ہو جائے گی۔"
    )
}

pub(super) fn closing_position_msg(ticket: u64, reason_txt: &str) -> String {
    format!("پوزیشن #{ticket} بند کی جا رہی ہے: {reason_txt}۔")
}

pub(super) fn sl_reverted_msg(ticket: u64, sl: f64) -> String {
    format!("پوزیشن #{ticket} کا اسٹاپ لاس ڈھیلا کیا یا ہٹایا گیا -- اسے ${sl:.5} پر واپس لایا جا رہا ہے۔")
}

pub(super) fn realized_today_line(current: f64, limit: f64) -> String {
    let sign = if current < 0.0 { "-" } else { "" };
    let cur = current.abs();
    let lim = limit.abs();
    format!("آج حاصل شدہ: {sign}${cur:.2}  (حد -${lim:.2})")
}

pub(super) fn floating_drawdown_line(current: f64, limit: f64) -> String {
    let sign = if current < 0.0 { "-" } else { "" };
    let cur = current.abs();
    let lim = limit.abs();
    format!("روزانہ فلوٹنگ ڈرا ڈاؤن: {sign}${cur:.2}  (حد -${lim:.2})")
}

pub(super) fn realized_today_line_masked() -> &'static str {
    "آج حاصل شدہ: ••••  (حد ••••)"
}

pub(super) fn floating_drawdown_line_masked() -> &'static str {
    "روزانہ فلوٹنگ ڈرا ڈاؤن: ••••  (حد ••••)"
}

pub(super) fn cooldown_active_line(mins: u64, secs: u64) -> String {
    format!("وقفہ جاری ہے، {mins} منٹ {secs} سیکنڈ باقی")
}

pub(super) fn no_sl_countdown_line(ticket: u64, remaining: u64) -> String {
    format!("  #{ticket}: SL نہیں، {remaining} سیکنڈ میں بند ہوگی")
}

pub(super) fn trades_tab_label(count: usize) -> String {
    format!("ٹریڈ ({count})")
}

pub(super) fn mailbox_tab_label(count: usize) -> String {
    format!("میل باکس ({count})")
}

pub(super) fn alerts_tab_label(count: usize) -> String {
    format!("الرٹس ({count})")
}

pub(super) fn rate_col_header(currency: &str) -> String {
    format!("ریٹ ({currency})")
}

pub(super) fn value_col_header(currency: &str) -> String {
    format!("مالیت ({currency})")
}

pub(super) fn deals_tab_label(count: usize) -> String {
    format!("سودے ({count})")
}

pub(super) fn orders_tab_label(count: usize) -> String {
    format!("آرڈرز ({count})")
}

pub(super) fn news_error_line(err: &str) -> String {
    format!("خبروں کی خرابی: {err}")
}

pub(super) fn calendar_error_line(err: &str) -> String {
    format!("کیلنڈر کی خرابی: {err}")
}

pub(super) fn mail_from_line(from: &str, time: &str) -> String {
    format!("از: {from} • {time}")
}

#[cfg(test)]
pub(super) fn trades_account_summary_masked() -> &'static str {
    "بیلنس: ••••   ایکویٹی: ••••   مارجن: ••••   فری مارجن: ••••   مارجن لیول: ••••   منافع: ••••"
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
        "بیلنس: {balance:.2} {currency}   ایکویٹی: {equity:.2}   مارجن: {margin:.2}   فری مارجن: {free_margin:.2}   مارجن لیول: {margin_level}   منافع: {profit:+.2}"
    )
}

pub(super) fn history_totals_masked() -> &'static str {
    "منافع: ••••  کمیشن: ••••  سویپ: ••••  خالص: ••••"
}

pub(super) fn history_totals(profit: f64, comm: f64, swap: f64) -> String {
    format!(
        "منافع: {profit:+.2}  کمیشن: {comm:.2}  سویپ: {swap:.2}  خالص: {:+.2}",
        profit + comm + swap
    )
}

pub(super) fn alert_triggered_msg(symbol: &str, condition: &str, value: f64, bid: f64, ask: f64) -> String {
    format!("الرٹ ٹرگر ہوا: {symbol} {condition} {value} (Bid {bid}, Ask {ask})")
}

pub(super) fn alert_triggered_mail_subject(symbol: &str) -> String {
    format!("{symbol} الرٹ ٹرگر ہوا")
}

pub(super) fn connected_account_msg(account: i64, broker: &str, trade_mode: &str, bridge_tag: &str) -> String {
    format!("اکاؤنٹ منسلک ہوا #{account} ({broker} • {trade_mode}) [{bridge_tag}]")
}

pub(super) fn connected_account_mail_body(server: &str, currency: &str, leverage: i64, terminal_path: &str) -> String {
    format!("سرور: {server}\nکرنسی: {currency}\nلیوریج: 1:{leverage}\nٹرمینل: {terminal_path}")
}

pub(super) fn order_result_msg(ticket: u64, comment: &str, retcode: u32, price: f64) -> String {
    format!("آرڈر #{ticket}: {comment} (retcode={retcode}, قیمت={price})")
}

pub(super) fn order_executed_subject(ticket: u64) -> String {
    format!("آرڈر پر عمل ہو گیا #{ticket}")
}

pub(super) fn order_rejected_subject(retcode: u32) -> String {
    format!("آرڈر مسترد ({retcode})")
}

pub(super) fn multi_log_tag(label: &str) -> String {
    format!("ملٹی • {label}")
}

pub(super) fn chart_layout_label(layout: crate::chart::ChartLayout) -> &'static str {
    use crate::chart::ChartLayout;
    match layout {
        ChartLayout::Single => "1 چارٹ",
        ChartLayout::TwoColumns => "2 چارٹس (ساتھ ساتھ)",
        ChartLayout::TwoRows => "2 چارٹس (اوپر نیچے)",
        ChartLayout::Three => "3 چارٹس (2+1)",
        ChartLayout::FourGrid => "4 چارٹس (2x2)",
        ChartLayout::Five => "5 چارٹس (3+2)",
        ChartLayout::SixGrid => "6 چارٹس (2x3)",
        ChartLayout::Seven => "7 چارٹس (4+3)",
        ChartLayout::EightGrid => "8 چارٹس (2x4)",
    }
}

pub(super) fn chart_layout_short_label(layout: crate::chart::ChartLayout) -> &'static str {
    use crate::chart::ChartLayout;
    match layout {
        ChartLayout::Single => "1",
        ChartLayout::TwoColumns => "2 کالم",
        ChartLayout::TwoRows => "2 قطار",
        ChartLayout::Three => "3",
        ChartLayout::FourGrid => "4 (2x2)",
        ChartLayout::Five => "5",
        ChartLayout::SixGrid => "6 (2x3)",
        ChartLayout::Seven => "7",
        ChartLayout::EightGrid => "8 (2x4)",
    }
}

pub(super) fn pause_alarm_label(price: &str) -> String {
    format!("الارم روکیں ({price})")
}

pub(super) fn arm_alarm_label(price: &str) -> String {
    format!("الارم فعال کریں ({price})")
}

pub(super) fn delete_alarm_label(price: &str) -> String {
    format!("الارم حذف کریں ({price})")
}

pub(super) fn add_alarm_at_label(price: &str) -> String {
    format!("{price} پر الارم شامل کریں")
}

pub(super) fn drawing_tool_label(tool: crate::drawings::DrawingTool) -> &'static str {
    use crate::drawings::DrawingTool;
    match tool {
        DrawingTool::ExtendedLine => "توسیعی لائن",
        DrawingTool::HorizontalRay => "افقی رے",
        DrawingTool::CrossLine => "کراس لائن",
        DrawingTool::FibExtension => "فبوناچی ایکسٹینشن",
        DrawingTool::PriceRange => "قیمت کی رینج",
        DrawingTool::Ellipse => "بیضوی",
        DrawingTool::Triangle => "مثلث",
        DrawingTool::ArrowLine => "تیر",
        DrawingTool::TextNote => "ٹیکسٹ نوٹ",
        DrawingTool::Cursor => "کراس / منتخب کریں (Esc)",
        DrawingTool::TrendLine => "ٹرینڈ لائن",
        DrawingTool::Ray => "رے",
        DrawingTool::HorizontalLine => "افقی لائن",
        DrawingTool::VerticalLine => "عمودی لائن",
        DrawingTool::Channel => "متوازی چینل",
        DrawingTool::FibRetracement => "فبوناچی ریٹریسمنٹ",
        DrawingTool::Rectangle => "مستطیل زون",
        DrawingTool::Brush => "برش",
        DrawingTool::Measure => "پیمائش / رولر",
        DrawingTool::LongSetup => "لانگ سیٹ اپ",
        DrawingTool::ShortSetup => "شارٹ سیٹ اپ",
        DrawingTool::Highlighter => "ہائی لائٹر",
        DrawingTool::Callout => "کال آؤٹ",
    }
}

pub(super) fn drawing_group_name(group: usize) -> &'static str {
    ["لائنیں", "فبوناچی", "اشکال", "برش", "ٹیکسٹ", "پیش گوئی اور پیمائش"][group]
}

pub(super) fn drawing_note_default() -> &'static str {
    "ٹیکسٹ"
}

pub(super) fn drawing_lock_tool_hover() -> &'static str {
    "ڈرائنگ موڈ میں رہیں (ٹول لاک کریں)"
}

pub(super) fn drawing_toggle_all_hover(currently_shown: bool) -> &'static str {
    match currently_shown {
        true => "تمام ڈرائنگز چھپائیں",
        false => "تمام ڈرائنگز دکھائیں",
    }
}

pub(super) fn drawing_remove_selected_hover() -> &'static str {
    "منتخب ڈرائنگ ہٹائیں (Del)"
}

pub(super) fn drawing_remove_all_hover(count: usize) -> String {
    format!("تمام ڈرائنگز ہٹائیں ({count})")
}

pub(super) fn drawing_magnifier_hover(currently_on: bool) -> &'static str {
    match currently_on {
        true => "میگنیفائر چھپائیں",
        false => "میگنیفائر دکھائیں (کرسر کے پاس چھوٹے ٹائم فریم کی تفصیل)",
    }
}

pub(super) fn drawing_magnet_hover(currently_on: bool) -> &'static str {
    match currently_on {
        true => "میگنٹ موڈ: آن (OHLC پر اسنیپ — روکنے کے لیے Ctrl دبائے رکھیں)",
        false => "میگنٹ موڈ: آف (کینڈل کے OHLC پر اسنیپ کے لیے Ctrl دبائے رکھیں)",
    }
}

pub(super) fn transparency_hover(currently_on: bool) -> &'static str {
    match currently_on {
        true => "شفافیت: آن (آپشنز کے لیے رائٹ کلک کریں)",
        false => "شفافیت: آف (آپشنز کے لیے رائٹ کلک کریں)",
    }
}

pub(super) fn transparency_menu_labels() -> [&'static str; 3] {
    ["شفافیت (سب سے اوپر)", "غیر شفافیت", "کلک تھرو (Ctrl+Shift+F12)"]
}

pub(super) fn chart_search_ticker_hint() -> &'static str {
    "سمبل تلاش کریں..."
}

pub(super) fn chart_add_alarm_hint() -> &'static str {
    "الارم شامل کریں"
}

pub(super) fn chart_set_stop_tag(is_tp: bool) -> &'static str {
    match is_tp {
        true => "TP سیٹ کریں",
        false => "SL سیٹ کریں",
    }
}

pub(super) fn chart_loading_history_badge() -> &'static str {
    "[ہسٹری لوڈ ہو رہی ہے...]"
}

pub(super) fn chart_close_section_hover() -> &'static str {
    "چارٹ سیکشن بند کریں"
}

pub(super) fn quick_order_open_hover() -> &'static str {
    "کوئیک آرڈر"
}

pub(super) fn quick_order_close_hover() -> &'static str {
    "کوئیک آرڈر سمیٹیں"
}

pub(super) fn quick_order_lots_hover() -> &'static str {
    "لاٹ سائز (گھسیٹیں یا ٹائپ کریں)"
}

pub(super) fn quick_order_sell() -> &'static str {
    "فروخت"
}

pub(super) fn quick_order_buy() -> &'static str {
    "خرید"
}

pub(super) fn chart_retry_load_btn() -> &'static str {
    "دوبارہ کوشش کریں"
}

pub(super) fn chart_waiting_for_candles(symbol: &str, timeframe: &str) -> String {
    format!("{symbol} ({timeframe}) کی کینڈلز کا انتظار...\nیقینی بنائیں کہ MetaTrader 5 چل رہا ہے۔")
}

pub(super) fn chart_timed_out_loading(symbol: &str, timeframe: &str) -> String {
    format!(
        "{symbol} ({timeframe}) کی کینڈلز لوڈ کرنے کا وقت ختم ہو گیا۔\n\"دوبارہ کوشش کریں\" پر کلک کریں یا MetaTrader 5 چیک کریں۔"
    )
}

pub(super) fn chart_auto_pill_label() -> &'static str {
    "آٹو"
}

pub(super) fn chart_market_closed_label() -> &'static str {
    "بند"
}

pub(super) fn chart_magnifier_loading(timeframe: &str) -> String {
    format!("{timeframe} لوڈ ہو رہا ہے...")
}

pub(super) fn chart_magnifier_no_data(timeframe: &str) -> String {
    format!("{timeframe} کا کوئی ڈیٹا نہیں")
}

pub(super) fn broadcast_lot_mode_label(same_lot: bool) -> &'static str {
    match same_lot {
        true => "تمام پر یکساں لاٹ",
        false => "ایکویٹی کے تناسب سے",
    }
}
