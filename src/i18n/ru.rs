//! Russian translations, following the MetaTrader 5 Russian localisation.

use super::*;

const AGENDA: AgendaStrings = AgendaStrings {
    months: [
        "Январь", "Февраль", "Март", "Апрель", "Май", "Июнь", "Июль", "Август", "Сентябрь",
        "Октябрь", "Ноябрь", "Декабрь",
    ],
    weekdays: ["Пн", "Вт", "Ср", "Чт", "Пт", "Сб", "Вс"],
    prev_month: "Предыдущий месяц",
    next_month: "Следующий месяц",
    today: "Сегодня",
    load_failed: "Не удалось загрузить историю, скоро повторим попытку",
    net_pnl: "ЧИСТАЯ П/У ЗА МЕСЯЦ",
    total_win: "ОБЩАЯ ПРИБЫЛЬ",
    total_loss: "ОБЩИЙ УБЫТОК",
    trading_days: "торговых дней",
    trades: "сделок",
    win_days: "Прибыльные дни",
    loss_days: "Убыточные дни",
    no_trades: "В этот день сделок не было",
    realized: "Реализовано",
    floating: "Плавающая",
    return_label: "Доходность",
    performance: "РЕЗУЛЬТАТЫ",
    win_rate: "Доля прибыльных",
    wins: "Прибыльные",
    losses: "Убыточные",
    breakeven: "Безубыточные",
    profit_factor: "Профит-фактор",
    expectancy: "Матожидание",
    risk_reward: "Риск / прибыль",
    avg_win: "Средняя прибыль",
    avg_loss: "Средний убыток",
    best_trade: "Лучшая сделка",
    worst_trade: "Худшая сделка",
    max_drawdown: "Макс. просадка",
    sharpe: "Коэффициент Шарпа",
    tip_profit_factor: "Общая прибыль / общий убыток",
    tip_expectancy: "Чистая П/У (с комиссией и свопом) на одну закрытую сделку",
    tip_risk_reward: "Средняя прибыль / средний убыток",
    tip_max_drawdown: "Наибольшее снижение реализованной П/У от пика за этот месяц",
    tip_sharpe: "Дневная П/У по торговым дням в годовом выражении (√252), безрисковая ставка 0",
};

const NEWS: NewsStrings = NewsStrings {
    refresh: "Обновить",
    loading: "Загрузка новостей...",
    updated: "Обновлено",
    failed: "Не удалось загрузить новости",
    high: "Высокая",
    medium: "Средняя",
    low: "Низкая",
    symbol_only: "Только символ графика",
    show_past: "Показывать прошедшие новости",
    search: "Валюта или событие...",
    show_on_chart: "Показывать новости на графике",
    sound_alert: "Звук за 5 мин до важных новостей",
    no_events: "Нет подходящих событий",
    countdown: "через {}",
    actual: "Факт",
    forecast: "Прогн",
    previous: "Пред",
};

const TAGS: LogTagStrings = LogTagStrings {
    guardian: "Guardian",
    bridge: "Мост",
    mt5_ipc: "MT5 IPC",
    system: "Система",
    tools: "Сервис",
    alert: "Алерт",
    trade: "Торговля",
    worker: "Фоновый процесс",
};

const MENU: MenuStrings = MenuStrings {
    file: "Файл",
    file_new_chart: "Новый график",
    file_more_symbols: "Другие символы",
    file_open_deleted: "Открыть удалённый",
    file_no_closed_charts: "Нет закрытых графиков",
    file_profiles: "Профили",
    file_default: "По умолчанию",
    file_save_as: "Сохранить как...",
    file_remove: "Удалить",
    file_close: "Закрыть",
    file_save: "Сохранить",
    file_save_as_picture: "Сохранить как рисунок...",
    file_open_data_folder: "Открыть каталог данных",
    file_print_setup: "Настройка печати...",
    file_print_preview: "Предварительный просмотр",
    file_print: "Печать...",
    file_switch_primary_account: "Сменить основной счёт",
    file_auto_mt5_terminal: "Терминал MT5 автоматически",
    file_login_to_trade_account: "Подключиться к торговому счёту...",
    file_exit: "Выход",

    view: "Вид",
    view_theme: "Тема",
    view_dark_theme: "Тёмная тема",
    view_light_theme: "Светлая тема",
    view_languages: "Языки",
    view_toolbars: "Панели инструментов",
    view_standard_timeframes: "Стандартная / Таймфреймы",
    view_line_studies: "Графические инструменты (рисование)",
    view_status_bar: "Строка состояния",
    view_charts_bar: "Панель графиков",
    view_symbols: "Символы",
    view_depth_of_market: "Стакан цен",
    view_market_watch: "Обзор рынка",
    view_multi_account_pipes: "Каналы нескольких счетов",
    view_data_window: "Окно данных",
    view_navigator: "Навигатор",
    view_toolbox: "Инструменты",
    view_strategy_tester: "Тестер стратегий",
    view_full_screen: "Полный экран",

    insert: "Вставка",
    insert_indicators: "Индикаторы",
    insert_trend: "Трендовые",
    insert_ma_ema20: "Скользящая средняя (EMA 20)",
    insert_ma_ema50: "Скользящая средняя (EMA 50)",
    insert_bollinger_bands: "Полосы Боллинджера",
    insert_ichimoku: "Ichimoku Kinko Hyo",
    insert_parabolic_sar: "Parabolic SAR",
    insert_oscillators: "Осцилляторы",
    insert_rsi: "Индекс относительной силы (RSI)",
    insert_macd: "MACD",
    insert_stochastic: "Стохастический осциллятор",
    insert_cci: "Индекс товарного канала (CCI)",
    insert_volumes: "Объёмы",
    insert_volumes_histogram: "Объёмы (гистограмма)",
    insert_accum_dist: "Накопление/Распределение",
    insert_money_flow_index: "Индекс денежных потоков",
    insert_bill_williams: "Билл Вильямс",
    insert_alligator: "Alligator",
    insert_awesome_oscillator: "Awesome Oscillator",
    insert_fractals: "Фракталы",
    insert_custom: "Пользовательские",
    insert_no_custom_indicators: "Пользовательские индикаторы не загружены",
    insert_objects: "Объекты",
    insert_lines: "Линии",
    insert_vertical_line: "Вертикальная линия",
    insert_horizontal_line: "Горизонтальная линия",
    insert_trendline: "Трендовая линия",
    insert_ray: "Луч",
    insert_channels: "Каналы",
    insert_equidistant_channel: "Равноудалённый канал",
    insert_linear_regression_channel: "Канал линейной регрессии",
    insert_gann: "Ганн",
    insert_gann_line: "Линия Ганна",
    insert_gann_fan: "Веер Ганна",
    insert_gann_grid: "Сетка Ганна",
    insert_fibonacci: "Фибоначчи",
    insert_fib_retracement: "Уровни коррекции Фибоначчи",
    insert_fib_expansion: "Расширение Фибоначчи",
    insert_shapes: "Фигуры",
    insert_rectangle: "Прямоугольник",
    insert_triangle: "Треугольник",
    insert_ellipse: "Эллипс",
    insert_arrows: "Стрелки",
    insert_arrow_up: "Стрелка вверх",
    insert_arrow_down: "Стрелка вниз",
    insert_check_sign: "Галочка",
    insert_experts: "Советники",
    insert_run_inside_mt5: "Запускать в терминале MT5",
    insert_scripts: "Скрипты",

    charts: "Графики",
    charts_indicator_list: "Список индикаторов",
    charts_ema20: "EMA 20",
    charts_ema50: "EMA 50",
    charts_volumes: "Объёмы",
    charts_object_list: "Список объектов",
    charts_delete_all_objects: "Удалить все объекты",
    charts_bar_chart: "Бары",
    charts_candlesticks: "Японские свечи",
    charts_line_chart: "Линия",
    charts_renko_chart: "Ренко",
    charts_timeframes: "Таймфреймы",
    charts_m45_synthetic: "45m (синтетический)",
    charts_templates: "Шаблоны",
    charts_save_template: "Сохранить шаблон...",
    charts_load_template: "Загрузить шаблон...",
    charts_remove_template: "Удалить шаблон",
    charts_grid: "Сетка",
    charts_auto_scroll: "Автопрокрутка",
    charts_chart_shift: "Сдвиг графика",
    charts_trade_levels: "Торговые уровни (вход / SL / TP)",
    charts_zoom_in: "Увеличить",
    charts_zoom_out: "Уменьшить",
    charts_reset_view: "Сбросить масштаб / вид",
    charts_step_by_step: "Пошагово",
    charts_refresh: "Обновить",
    charts_properties: "Свойства...",

    tools: "Сервис",
    tools_new_order: "Новый ордер",
    tools_global_variables: "Глобальные переменные",
    tools_metaquotes_editor: "Редактор MetaQuotes Language",
    tools_task_manager: "Диспетчер задач",
    tools_settings: "Настройки...",

    window: "Окно",
    window_chart_layout: "Раскладка графиков (1-8)",
    window_show_all_panels: "Показать все панели",
    window_focus_chart_only: "Только график (скрыть боковые панели)",

    help: "Справка",
    help_topics: "Вызов справки",
    help_video_guides: "Видеоруководства",
    help_mql5_docs: "Документация MQL5",
    help_mql5_community: "Сообщество MQL5",
    help_check_updates: "Проверить обновления",
    help_about: "О программе...",

    titlebar_close: "Закрыть",
    titlebar_restore: "Восстановить",
    titlebar_maximize: "Развернуть",
    titlebar_minimize: "Свернуть",
};

const SHELL: ShellStrings = ShellStrings {
    toolbar_news: "Новости",
    toolbar_orders: "Ордера",
    toolbar_charts_label: "Графики:",
    toolbar_layout_hover: "Разделить область графиков на 1-8 независимых секций",
    tf_bar_hover: "Щёлкните правой кнопкой, чтобы настроить таймфреймы",
    tf_bar_title: "Таймфреймы верхней панели",
    tf_bar_add: "Добавить",
    tf_bar_add_hint: "3m, 2h, 2d",
    tf_bar_normal: "Обычный (ряд кнопок)",
    tf_bar_small: "Компактный (выпадающий список)",

    rail_watchlist_hover: "Список наблюдения (Ctrl+M)",
    rail_drawings_hover: "Рисунки",
    rail_indicators_hover: "Индикаторы",
    rail_alarms_hover: "Алармы / Ценовые алерты",
    rail_accounts_hover: "Каналы MT5 для нескольких счетов (одновременная торговля)",
    rail_guardian_hover: "Guardian (защита счёта от убытков)",
    rail_agenda_hover: "Календарь П/У (по дням)",
    drawer_agenda_title: "КАЛЕНДАРЬ П/У",
    rail_news_hover: "Новости (экономический календарь)",
    drawer_news_title: "НОВОСТИ",

    drawer_watchlist_title: "НАБЛЮДЕНИЕ",
    drawer_drawings_title: "РИСУНКИ",
    drawer_indicators_title: "ИНДИКАТОРЫ",
    drawer_alarms_title: "АЛАРМЫ",
    drawer_accounts_title: "МУЛЬТИСЧЕТА",
    drawer_guardian_title: "GUARDIAN",
    drawer_collapse_hover: "Свернуть панель",

    status_mt5_connected: "MT5 подключён",
    status_waiting_for_mt5: "Ожидание MetaTrader 5 IPC...",
    status_balance_masked: "Баланс: ••••   Средства: ••••   Маржа: ••••   Свободная маржа: ••••   Уровень маржи: ••••",
    status_pl_masked: "П/У: ••••",

    toolbox_btn_close_label: "Инструменты",
    toolbox_btn_close_hover: "Закрыть панель «Инструменты» (Ctrl+T)",
    toolbox_btn_open_label: "Инструменты",
    toolbox_btn_open_hover: "Открыть панель «Инструменты» (Ctrl+T)",
};

const SETTINGS: SettingsStrings = SettingsStrings {
    window_title: "Настройки",
    tab_general: "Общие",
    tab_theme: "Тема",
    tab_chart: "График",
    tab_workspace: "Рабочая область",
    tab_connection: "Подключение",
    theme_heading: "Тема",
    theme_dark_label: "Тёмная",
    theme_light_label: "Светлая",
    font_label: "Шрифт:",
    font_default: "По умолчанию egui",
    font_size_label: "Размер шрифта:",
    language_heading: "Язык",
    timezone_heading: "Часовой пояс",
    timezone_auto: "Автоматически (часовой пояс ПК)",
    timezone_select_label: "Часовой пояс:",
    chart_indicators_heading: "График и индикаторы",
    style_label: "Стиль:",
    style_bars: "Бары",
    style_candles: "Свечи",
    style_line: "Линия",
    style_renko: "Ренко",
    renko_brick_size_label: "Размер кирпича Ренко:",
    renko_brick_size_hover: "Фиксированный ценовой размер одного кирпича Ренко. Укажите 0 для автоматического расчёта по ATR.",
    renko_auto_hint: "(0 = авто)",
    show_grid: "Показывать сетку",
    show_volume: "Показывать объём",
    show_trade_lines: "Показывать линии ордеров / позиций",
    show_bid_ask_lines: "Показывать линии цен Bid / Ask",
    hide_mt5_windows: "Скрывать окна MT5 с панели задач",
    show_chart_ohlc: "Показывать OHLCV в заголовке графика",
    show_chart_bid_ask: "Показывать Bid/Ask/Spread в заголовке графика",
    chart_hover_mode: "Фокус по наведению (увеличение графика)",
    chart_hover_mode_hover: "В раскладках с несколькими графиками график под курсором выделяется и увеличивается.",
    chart_hover_style_hover: "Классический: график под курсором увеличивается, а соседние подстраиваются. Всплывающий: график под курсором отображается увеличенным поверх остальных, не сжимая их.",
    hover_style_classic: "Классический",
    hover_style_popup: "Всплывающий",
    chart_hover_deadzone_label: "Мёртвая зона между графиками:",
    chart_hover_deadzone_hover: "Сколько дополнительных пикселей курсор должен пройти за край графика, прежде чем фокус перейдёт на соседний.",
    auto_scroll: "Автопрокрутка",
    chart_shift: "Сдвиг графика",
    workspace_panels_heading: "Панели рабочей области",
    chart_tabs_heading: "Вкладки графиков",
    tab_size_label: "Размер",
    top_toolbar: "Верхняя панель инструментов",
    left_drawing_toolbar: "Левая панель рисования",
    bottom_status_bar: "Нижняя строка состояния",
    bottom_toolbox: "Нижняя панель «Инструменты»",
    wide_mode: "Широкий режим",
    wide_mode_hover: "Скрывает выбранные ниже панели, освобождая место для графика; при подведении курсора к краю они появляются поверх него.",
    wide_mode_hide_top: "Верхняя",
    wide_mode_hide_left: "Левая",
    wide_mode_hide_right: "Правая",
    bridge_engine_heading: "Механизм моста MT5",
    privacy_heading: "Конфиденциальность",
    hide_sensitive_info: "Скрывать конфиденциальные данные",
    hide_sensitive_info_hover: "Скрывает баланс, средства, маржу, номера счетов и серверы, прибыль и объёмы ордеров/позиций в меню, на панели «Инструменты» и на графиках.",
    restricted_mode: "Ограниченный режим (только графики)",
    restricted_mode_hover: "Когда режим включён, открытие, отправка, изменение и закрытие ордеров/позиций (окно ордера, быстрый ордер, торговый сетап, панель «Инструменты», линии на графике, Copy Trader) заблокированы. Отключите его, чтобы торговать.",
    restricted_warning: "Включён ограниченный режим (только графики). Отключите ограниченный режим в настройках, чтобы отправлять или закрывать ордера.",
    restricted_open_settings: "Открыть настройки",
    restricted_disclaimer_title: "Отказ от ответственности и предупреждение о рисках",
    restricted_disclaimer_body: "Отключая ограниченный режим, вы разрешаете отправку, изменение и закрытие реальных ордеров, быстрый ордер, торговый сетап, линии ордеров на графике, Guardian и исполнение Copy Trader.\n\nAdvanced Meta UI предоставляется «КАК ЕСТЬ», без каких-либо гарантий. Торговля финансовыми инструментами сопряжена с высоким риском, возможны сбои программного обеспечения или связи. Авторы и участники проекта не несут никакой ответственности за финансовые потери, ошибки исполнения или ущерб, возникшие в результате использования этой программы.\n\nВы принимаете на себя полную ответственность и хотите отключить ограниченный режим?",
    restricted_disclaimer_accept: "Принять и отключить ограниченный режим",
    restricted_disclaimer_decline: "Отмена (оставить ограниченный режим)",
    algo_trading_title: "Алготрейдинг в MT5 отключён",
    algo_trading_warning: "MetaTrader 5 отклонил ордер, потому что алготрейдинг (автоматическая торговля) отключён.\n\nОткройте терминал MetaTrader 5 и нажмите кнопку «Алготрейдинг» на верхней панели инструментов (или Ctrl+E), чтобы она стала зелёной, затем повторите попытку.",
    algo_trading_ok: "ОК",
};

const ABOUT: AboutStrings = AboutStrings {
    window_title: "О программе Advanced Meta UI",
    heading_version: "Advanced Meta UI v0.1.0",
    subtitle: "Нативная рабочая среда на Rust (eframe/egui) для MetaTrader 5",
    bullet_ipc: "• Нативный Rust IPC с MetaTrader 5 через именованные каналы с автоматическим переходом на Python",
    bullet_m45: "• Синтетический таймфрейм 45m, корректно собранный из 15-минутных баров",
    bullet_sltp_drag: "• Перетаскивание линий SL / TP и создание стопа от линии входа",
    broker_line_masked: "Брокер: ••••• | Счёт #•••• | •••••",
};

const WELCOME: WelcomeStrings = WelcomeStrings {
    changelog_title_prefix: "Что нового",
    continue_btn: "Продолжить",
    donation_title: "Поддержать Advanced Meta UI",
    donation_message: "Спасибо, что пользуетесь Advanced Meta UI! Если программа вам полезна и вы хотите поддержать её дальнейшее развитие, мы будем очень признательны за пожертвования в USDT:",
    donation_network_note: "Перед отправкой убедитесь, что выбрана соответствующая сеть.",
    copy_btn: "Копировать",
    copied_btn: "Скопировано!",
    qr_btn: "QR",
    qr_hide_btn: "Скрыть QR",
    back_btn: "Назад",
    close_btn: "Закрыть",
    added_heading: "Добавлено",
    changed_heading: "Изменено",
    fixed_heading: "Исправлено",
    added_items: &[
        "Осцилляторы RSI и MACD: RSI и MACD (12, 26, 9) в изменяемых по размеру подокнах над шкалой времени, с настройкой периодов, цветов и толщины линий.",
        "Многоязычность: 8 новых языков, автоопределение языка Windows при первом запуске, фильтрация и автосмена шрифта для каждого языка.",
        "Тест рендерера и вкладка производительности: wgpu (DirectX 12 / Vulkan) наряду с OpenGL и разовый тест скорости, новая вкладка производительности в настройках и опция динамического расчёта индикаторов.",
        "Проверка обновлений: сверка даты релиза с GitHub Releases при запуске и кнопка «Проверить обновления» на панели информации.",
        "Часовой пояс и FX-сессии: автоматический или ручной сдвиг UTC в настройках и часовые отметки на шкале FX-сессий над новостями.",
        "Действия на графике и частичное закрытие: SL/TP при наведении, закрытие/отмена правым или средним кликом по линиям и частичное закрытие в сделках панели «Инструменты» с копированием на мультисчета.",
    ],
    changed_items: &[
        "Раздельные файлы настроек: workspace.json разделён на workspace.json, drawings.json, accounts.json и guardian.json.",
        "Алармы, верхняя и правая панели: алармы переведены на «Crosses» с переключателями Active/Passive, объём перенесён в индикаторы, кнопка новостей — на верхнюю панель, вкладка календаря удалена, мультисчета и Guardian расположены между информацией и настройками.",
        "Верхняя панель в оконном режиме: таймфреймы свёрнуты в выпадающий список, панель не налезает на кнопки окна, а окно можно перетаскивать за любое место панели.",
        "Значения ограниченного режима: при выключенном ограниченном режиме мультисчета и Guardian теперь по умолчанию выключены.",
    ],
    fixed_items: &[
        "Нагрузка на ЦП и отрисовка: убрана сериализация drawings.json в простое, ограничены фоновые перерисовки, добавлены кэш индикаторов и прореживание линий, исправлен цикл перезагрузки свечей на закрытом рынке.",
        "История свечей и стабильность канала: тайм-ауты вызовов pipe MT5, кэш с предзагрузкой 2000 свечей, нет разрывов при переключении вкладок и недоступных символах.",
        "Инструмент Setup, «Инструменты» и осцилляторы: режим Auto на последней свече теперь ставит рыночный ордер; исправлены курсор на вкладках, синхронизация частичного закрытия на мультисчетах и границы метки времени перекрестия.",
    ],
};

const ORDER_TICKET: OrderTicketStrings = OrderTicketStrings {
    volume_lots: "Объём (лоты)",
    limit_stop_price: "Цена Limit / Stop",
    entry_price_hint: "Цена входа",
    stop_loss: "Стоп Лосс",
    take_profit: "Тейк Профит",
    optional_hint: "Необязательно",
    primary_account_label: "Основной счёт:",
    primary_account_hover: "Основной счёт исполняет одиночные ордера (когда рассылка выключена) и задаёт базовые средства для режима «Пропорционально средствам».",
    lot_label: "Лот:",
    sync_sltp_close: "Синхронизировать SL/TP и закрытие на связанных счетах",
    primary_btn: "Основной",
    set_primary_btn: "Сделать основным",
    sell_label: "ПРОДАТЬ",
    buy_label: "КУПИТЬ",
    need_login_hint: "Чтобы отправлять ордера, откройте MetaTrader 5 и войдите в счёт.",
};

const ACCOUNTS: AccountsStrings = AccountsStrings {
    auto_mt5_terminal: "Терминал MT5 автоматически",
    scan_pipes_btn: "Найти каналы",
    new_order_btn: "Новый ордер (F9)",
    primary_account_heading: "Основной счёт",
    primary_account_hint: "Котировки графика, одиночные ордера и база для пропорционального расчёта по средствам.",
    broadcast_checkbox: "Отправлять новые ордера на все отмеченные счета",
    sync_sltp_checkbox: "Синхронизировать SL/TP и закрытие на связанных",
    auto_copy_checkbox: "Копировать сделки (основной -> включённые)",
    copy_switch_label: "Мультисчета (главный переключатель)",
    copy_active: "ВКЛЮЧЕНО",
    copy_inactive: "ВЫКЛЮЧЕНО",
    lot_mode_label: "Режим лота:",
    bridge_label: "Мост:",
    no_terminals_hint: "Терминалы MT5 пока не найдены.",
    offline_badge: "Не в сети",
    set_as_primary_radio: "Сделать основным",
    trade_enabled: "Включена",
    trade_disabled: "Отключена",
    tm_heading: "Система сопоставления сделок",
    tm_src_tag: "Метка",
    tm_src_ticket: "По тикету",
    tm_non_matching: "Без пары",
    tm_blocked: "Тикет без пары — синхронизация SL/TP заблокирована",
    tm_match_btn: "Связать",
    tm_unmatch_btn: "Разорвать связь",
    tm_pick_primary: "Тикет основного счёта…",
    tm_pick_target: "Тикет счёта…",
    tm_no_primary: "На основном счёте нет позиций.",
    create_account_hint: "Папка нового счёта (напр., Account 2)",
    create_account_btn: "Создать счёт MT5",
    lock_account_order: "Закрепить порядок счетов",
};

const WATCHLIST: WatchlistStrings = WatchlistStrings {
    filter_hint: "Фильтр символов...",
    add_hint: "Добавить (напр., US30)",
    empty_hint: "Список пуст. Добавьте символ выше.",
    market_watch_matches: "Найдено в «Обзоре рынка»:",
    col_symbol: "Символ",
    col_bid: "Bid",
    col_ask: "Ask",
    col_spread: "Спред",
    col_change: "Изм. %",
};

const ALARMS: AlarmsStrings = AlarmsStrings {
    price_value_hint: "Цена / значение",
    now_btn: "Сейчас",
    now_hover: "Подставить текущую котировку",
    note_hint: "Заметка (необязательно)",
    create_alarm_btn: "+ Создать аларм",
    sound_on: "Звук: вкл.",
    sound_muted: "Звук: выкл.",
    sound_toggle_hover: "Включить/выключить звук уведомлений алармов",
    test_sound_btn: "Проверить звук",
    test_sound_hover: "Воспроизвести звук аларма",
    hide_triggered: "Скрывать сработавший аларм с графика",
    show_line: "Рисовать линию аларма на графике",
    line_style: "Стиль линии",
    line_width: "Толщина линии",
    line_color: "Свой цвет",
    theme_default: "Как в теме",
    no_alarms_hint: "Алармы не настроены.",
    delete_alarm_hover: "Удалить аларм",
    armed_label: "Активен",
    paused_label: "Неактивен",
};

const GUARDIAN: GuardianStrings = GuardianStrings {
    enable_guardian: "Включить Guardian",
    mode_label: "Режим:",
    mode_warning: "Предупреждение",
    mode_warning_hover: "Показывает нарушение, но не останавливает торговлю",
    mode_block: "Блокировка",
    mode_block_hover: "Запрещает отправку новых ордеров, пока действует нарушение",
    disabled_hint: "Guardian выключен.",
    all_clear: "Всё в порядке",
    blocked_heading: "Заблокировано:",
    warning_heading: "Предупреждение:",
    daily_loss_heading: "Лимит дневного убытка",
    enabled_checkbox: "Включено",
    percent_label: "%",
    dollar_label: "$",
    daily_drawdown_heading: "Дневная плавающая просадка",
    cooldown_heading: "Пауза после прибыли",
    minutes_label: "Минуты:",
    require_sl_heading: "Требовать Стоп Лосс",
    require_sl_hint: "Только в режиме блокировки: любая открытая позиция без SL закрывается через ~60 с после обнаружения; предупреждение заранее записывается в журнал.",
    protect_sl_heading: "Защищать Стоп Лосс",
    protect_sl_hint: "Только в режиме блокировки: если SL существующей позиции ослаблен или удалён, Guardian возвращает последнее одобренное значение.",
    close_reason_breach: "нарушен дневной лимит убытка/просадки",
    close_reason_no_sl: "стоп-лосс не установлен за отведённое время",
    tray_show: "Показать",
    tray_exit: "Выход",
    tray_tooltip: "Advanced Meta UI (Guardian активен)",
    minimized_to_tray_log: "Guardian активен: вместо закрытия приложение свёрнуто в трей. Чтобы завершить работу, выберите «Выход» в меню значка в трее.",
};

const TOOLBOX: ToolboxStrings = ToolboxStrings {
    tab_trades: "Торговля",
    tab_exposure: "Активы",
    tab_history: "История",
    tab_news: "Новости",
    tab_mailbox: "Почта",
    tab_calendar: "Календарь",
    tab_alerts: "Алерты",
    tab_articles: "Статьи",
    tab_codebase: "Библиотека",
    tab_experts: "Эксперты",
    tab_journal: "Журнал",

    expand_panel_hover: "Развернуть нижнюю панель",
    minimize_panel_hover: "Свернуть нижнюю панель",
    close_panel_hover: "Закрыть нижнюю панель (Ctrl+T)",

    btn_save: "Сохранить",
    btn_cancel: "Отмена",
    btn_edit: "Изменить",
    btn_close: "Закрыть",
    btn_partial_close: "Частично",
    btn_delete: "Удалить",
    pending_label: "Отложенный",

    col_ticket: "Тикет",
    col_symbol: "Символ",
    col_type: "Тип",
    col_lots: "Лоты",
    col_open_price: "Откр./Цена",
    col_current: "Текущая",
    col_sl: "SL",
    col_tp: "TP",
    col_swap: "Своп",
    col_profit: "Прибыль",
    col_actions: "Действия",
    trades_empty: "Нет открытых позиций и отложенных ордеров",

    col_asset: "Актив",
    col_net_volume: "Чистый объём",
    col_share_pct: "Доля (%)",
    exposure_empty: "Данных об активах пока нет.",

    today_label: "Сегодня",
    loading_label: "Загрузка...",
    refresh_btn: "Обновить",
    col_time: "Время",
    col_entry: "Вход",
    col_price: "Цена",
    col_comm: "Ком.",
    col_comment: "Комментарий",
    deals_empty: "За этот период нет закрытых сделок.",
    orders_empty: "За этот период нет ордеров в истории.",
    col_setup: "Установлен",
    col_state: "Состояние",

    news_feed_label: "Новости рынка (RSS Форекс от Investing.com)",
    fetching_label: "Получение...",
    refresh_news_btn: "Обновить новости",
    col_published: "Опубликовано",
    col_headline: "Заголовок",
    col_source: "Источник",
    news_empty: "Новости ещё не загружены.",

    mailbox_label: "Уведомления о счёте, исполнении и алертах",
    clear_mailbox_btn: "Очистить почту",
    inbox_empty: "Входящих сообщений нет.",

    currency_label: "Валюта:",
    refresh_calendar_btn: "Обновить календарь",
    col_date: "Дата",
    col_currency: "Валюта",
    col_impact: "Важность",
    col_event: "Событие",
    col_forecast: "Прогноз",
    col_previous: "Предыдущее",
    calendar_empty: "Нет событий календаря, соответствующих фильтру.",

    create_alert_btn: "+ Создать алерт",
    col_condition: "Условие",
    col_target: "Цель",
    col_hits: "Срабатывания",
    col_last_triggered: "Последнее срабатывание",
    col_note: "Заметка",
    col_action: "Действие",
    alerts_empty: "Ценовые алерты не созданы.",

    filter_label: "Фильтр:",
    browse_articles_link: "Все статьи MQL5",
    col_category: "Категория",
    col_title: "Название",
    col_summary: "Описание",
    articles_empty: "Нет статей, соответствующих фильтру.",

    search_mql5_hint: "Поиск в локальной папке MQL5...",
    rescan_mql5_btn: "Пересканировать папку MQL5",
    codebase_link_label: "MQL5 CodeBase",
    col_name: "Имя",
    col_relative_path: "Относительный путь",
    col_size: "Размер",
    col_modified: "Изменён",
    codebase_empty: "Локальные файлы MQL5 не найдены.",

    filter_logs_hint: "Фильтр журнала...",
    refresh_logs_btn: "Обновить журнал",
    col_message: "Сообщение",
    logs_empty: "Записей нет.",
    experts_log_title: "MT5 MQL5\\Logs (Эксперты)",
    journal_log_title: "Журнал MT5 и события моста",
};

const EVENTS: EventsStrings = EventsStrings {
    price_alert_mail_from: "Ценовой алерт",
    trade_execution_mail_subject: "Исполнение сделки",
};

const SETUP_MENU: SetupMenuStrings = SetupMenuStrings {
    new_order_f9: "Новый ордер (F9)",
    reset_chart_view: "Сбросить вид графика",
    refresh: "Обновить",
    clear_drawings: "Очистить рисунки",
    settings_ellipsis: "Настройки...",
    long_setup_label: "Сетап на покупку",
    short_setup_label: "Сетап на продажу",
    risk_label: "Риск:",
    entry_label: "Вход:",
    sl_label: "SL:",
    tp_label: "TP:",
    split_entries_label: "Разделить входы:",
    extra_tps_label: "Доп. TP:",
    add_tp_btn: "+ Добавить TP",
    place_orders_btn: "Отправить ордер(а)",
    delete_setup_btn: "Удалить сетап",
    fetching_symbol_info: "Получение данных символа...",
    type_label: "Тип:",
    lot: "Лот",
    lot_size_label: "Размер лота",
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
        title: "Поиск символа",
        hint: "Введите символ...",
        no_matches: "Символы не найдены",
        current: "ТЕКУЩИЙ",
        navigate: "Навигация",
        switch: "Выбрать",
        close: "Закрыть",
    },
    timeframe_search: TimeframeSearchStrings {
        title: "Сменить таймфрейм",
        unsupported: "не поддерживается",
        minute: ("мин", "мин"),
        hour: ("ч", "ч"),
        day: ("дн", "дн"),
        week: ("нед", "нед"),
        month: ("мес", "мес"),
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
        "Баланс: {balance:.2} {currency}   Средства: {equity:.2}   Маржа: {margin:.2}   Свободная маржа: {free_margin:.2}   Уровень маржи: {margin_level}"
    )
}

pub(super) fn status_pl_line(profit: f64) -> String {
    let label = "П/У";
    if profit.abs() < 0.005 {
        format!("{label}: 0.00")
    } else {
        format!("{label}: {profit:+.2}")
    }
}

pub(super) fn settings_active_bridge_line(bridge_label: &str) -> String {
    format!("Активный мост основного счёта: {bridge_label}")
}

pub(super) fn about_broker_line(broker: &str, account: i64, server: &str) -> String {
    format!("Брокер: {broker} | Счёт #{account} | {server}")
}

pub(super) fn about_terminal_line(terminal_path: &str) -> String {
    format!("Терминал: {terminal_path}")
}

pub(super) fn order_title(symbol: &str) -> String {
    format!("Ордер — {symbol}")
}

pub(super) fn send_to_all_enabled_label(enabled_n: usize, connected_n: usize) -> String {
    format!("Отправить на все включённые ({enabled_n}/{connected_n})")
}

pub(super) fn account_row_masked(label: &str) -> String {
    format!("{label} (#••••, Ср-ва ••••)")
}

pub(super) fn account_row(label: &str, login: i64, equity: f64, currency: &str) -> String {
    format!("{label} (#{login}, Ср-ва {equity:.0} {currency})")
}

pub(super) fn account_row_offline(label: &str) -> String {
    format!("{label} (Не в сети)")
}

pub(super) fn auto_terminal_with_label(label: &str) -> String {
    format!("Авто ({label})")
}

pub(super) fn active_terminal_label(label: &str) -> String {
    format!("{label} [Активен]")
}

pub(super) fn generic_terminal_label(idx: usize) -> String {
    format!("Терминал {}", idx + 1)
}

pub(super) fn terminal_label_masked(label: &str) -> String {
    format!("{label} (#••••)")
}

pub(super) fn terminal_label_with_login(label: &str, login: i64) -> String {
    format!("{label} (#{login})")
}

pub(super) fn terminal_detail_masked(label: &str) -> String {
    format!("{label} (#•••• • Ср-ва ••••)")
}

pub(super) fn terminal_detail_with_equity(label: &str, login: i64, equity: f64, currency: &str) -> String {
    format!("{label} (#{login} • Ср-ва {equity:.0} {currency})")
}

pub(super) fn bridge_mode_switched_msg(mode_label: &str) -> String {
    format!("Режим моста MT5 изменён -> {mode_label}")
}

pub(super) fn switching_terminal_msg(target: &str) -> String {
    format!("Переключение терминала на {target}")
}

pub(super) fn auto_label() -> &'static str {
    "Авто"
}

pub(super) fn open_data_folder_failed_msg(err: &str) -> String {
    format!("Не удалось открыть каталог данных: {err}")
}

pub(super) fn open_data_folder_opened_msg(path: &str) -> String {
    format!("Каталог данных открыт: {path}")
}

pub(super) fn open_data_folder_opened_msg_masked() -> &'static str {
    "Каталог данных открыт"
}

pub(super) fn metaeditor_not_found_msg() -> &'static str {
    "MetaEditor64.exe не найден в каталоге установки MT5."
}

pub(super) fn launch_metaeditor_failed_msg(err: &str) -> String {
    format!("Не удалось запустить MetaEditor: {err}")
}

pub(super) fn metaeditor_launched_msg() -> &'static str {
    "Редактор MetaQuotes Language запущен."
}

pub(super) fn account_identity_masked() -> &'static str {
    "#•••• • ••••• (1:••)"
}

pub(super) fn account_identity(login: i64, company: &str, leverage: i64) -> String {
    format!("#{login} • {company} (1:{leverage})")
}

pub(super) fn account_bal_eq_masked() -> &'static str {
    "Баланс •••• | Ср-ва ••••"
}

pub(super) fn account_bal_eq(balance: f64, equity: f64, currency: &str) -> String {
    format!("Баланс {balance:.2} | Ср-ва {equity:.2} {currency}")
}

pub(super) fn account_pos_pending_trade(positions: usize, pending: usize, trade_allowed_word: &str) -> String {
    format!("Поз.: {positions} | Отложенные: {pending} | Торговля: {trade_allowed_word}")
}

pub(super) fn trade_match_summary(matched: usize, non: usize) -> String {
    format!("С парой: {matched} · Без пары: {non}")
}

pub(super) fn remove_from_watchlist_hover(sym: &str) -> String {
    format!("Удалить {sym} из списка наблюдения")
}

pub(super) fn remove_symbol_item(sym: &str) -> String {
    format!("Удалить {sym}")
}

pub(super) fn watchlist_row_hover(sym: &str, bid: &str, ask: &str) -> String {
    format!("{sym}  {bid} / {ask}")
}

pub(super) fn add_symbol_btn(sym: &str) -> String {
    format!("+ {sym}")
}

pub(super) fn alarm_hits_line(hits: u32, last_triggered: &str) -> String {
    format!("Срабатывания: {hits} ({last_triggered})")
}

pub(super) fn daily_loss_breach_desc(current: f64, limit: f64) -> String {
    format!("достигнут лимит дневного убытка (${current:.2} / лимит ${limit:.2})")
}

pub(super) fn daily_drawdown_breach_desc(current: f64, limit: f64) -> String {
    format!("достигнут лимит дневной просадки (${current:.2} / лимит ${limit:.2})")
}

pub(super) fn daily_loss_breach_desc_masked() -> &'static str {
    "достигнут лимит дневного убытка"
}

pub(super) fn daily_drawdown_breach_desc_masked() -> &'static str {
    "достигнут лимит дневной просадки"
}

pub(super) fn cooldown_breach_desc(mins: i64) -> String {
    format!("действует пауза после прибыли (осталось {mins} мин)")
}

pub(super) fn guardian_block_reason_msg(joined_breaches: &str) -> String {
    format!("Guardian: {joined_breaches}")
}

pub(super) fn no_sl_warning_msg(ticket: u64) -> String {
    format!(
        "У позиции #{ticket} нет стоп-лосса -- если он не будет установлен, она автоматически закроется через ~60 с."
    )
}

pub(super) fn closing_position_msg(ticket: u64, reason_txt: &str) -> String {
    format!("Закрытие позиции #{ticket}: {reason_txt}.")
}

pub(super) fn sl_reverted_msg(ticket: u64, sl: f64) -> String {
    format!("Стоп-лосс позиции #{ticket} был ослаблен или удалён -- возвращаем ${sl:.5}.")
}

pub(super) fn realized_today_line(current: f64, limit: f64) -> String {
    let sign = if current < 0.0 { "-" } else { "" };
    let cur = current.abs();
    let lim = limit.abs();
    format!("Реализовано сегодня: {sign}${cur:.2}  (лимит -${lim:.2})")
}

pub(super) fn floating_drawdown_line(current: f64, limit: f64) -> String {
    let sign = if current < 0.0 { "-" } else { "" };
    let cur = current.abs();
    let lim = limit.abs();
    format!("Дневная плавающая просадка: {sign}${cur:.2}  (лимит -${lim:.2})")
}

pub(super) fn realized_today_line_masked() -> &'static str {
    "Реализовано сегодня: ••••  (лимит ••••)"
}

pub(super) fn floating_drawdown_line_masked() -> &'static str {
    "Дневная плавающая просадка: ••••  (лимит ••••)"
}

pub(super) fn cooldown_active_line(mins: u64, secs: u64) -> String {
    format!("Пауза активна, осталось {mins} мин {secs} с")
}

pub(super) fn no_sl_countdown_line(ticket: u64, remaining: u64) -> String {
    format!("  #{ticket}: нет SL, закрытие через {remaining} с")
}

pub(super) fn trades_tab_label(count: usize) -> String {
    format!("Торговля ({count})")
}

pub(super) fn mailbox_tab_label(count: usize) -> String {
    format!("Почта ({count})")
}

pub(super) fn alerts_tab_label(count: usize) -> String {
    format!("Алерты ({count})")
}

pub(super) fn rate_col_header(currency: &str) -> String {
    format!("Курс ({currency})")
}

pub(super) fn value_col_header(currency: &str) -> String {
    format!("Стоимость ({currency})")
}

pub(super) fn deals_tab_label(count: usize) -> String {
    format!("Сделки ({count})")
}

pub(super) fn orders_tab_label(count: usize) -> String {
    format!("Ордера ({count})")
}

pub(super) fn news_error_line(err: &str) -> String {
    format!("Ошибка новостей: {err}")
}

pub(super) fn calendar_error_line(err: &str) -> String {
    format!("Ошибка календаря: {err}")
}

pub(super) fn mail_from_line(from: &str, time: &str) -> String {
    format!("От: {from} • {time}")
}

#[cfg(test)]
pub(super) fn trades_account_summary_masked() -> &'static str {
    "Баланс: ••••   Средства: ••••   Маржа: ••••   Свободная маржа: ••••   Уровень маржи: ••••   Прибыль: ••••"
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
        "Баланс: {balance:.2} {currency}   Средства: {equity:.2}   Маржа: {margin:.2}   Свободная маржа: {free_margin:.2}   Уровень маржи: {margin_level}   Прибыль: {profit:+.2}"
    )
}

pub(super) fn history_totals_masked() -> &'static str {
    "Прибыль: ••••  Ком.: ••••  Своп: ••••  Итого: ••••"
}

pub(super) fn history_totals(profit: f64, comm: f64, swap: f64) -> String {
    format!(
        "Прибыль: {profit:+.2}  Ком.: {comm:.2}  Своп: {swap:.2}  Итого: {:+.2}",
        profit + comm + swap
    )
}

pub(super) fn alert_triggered_msg(symbol: &str, condition: &str, value: f64, bid: f64, ask: f64) -> String {
    format!("Сработал алерт: {symbol} {condition} {value} (Bid {bid}, Ask {ask})")
}

pub(super) fn alert_triggered_mail_subject(symbol: &str) -> String {
    format!("Сработал алерт по {symbol}")
}

pub(super) fn connected_account_msg(account: i64, broker: &str, trade_mode: &str, bridge_tag: &str) -> String {
    format!("Подключён счёт #{account} ({broker} • {trade_mode}) [{bridge_tag}]")
}

pub(super) fn connected_account_mail_body(server: &str, currency: &str, leverage: i64, terminal_path: &str) -> String {
    format!("Сервер: {server}\nВалюта: {currency}\nПлечо: 1:{leverage}\nТерминал: {terminal_path}")
}

pub(super) fn order_result_msg(ticket: u64, comment: &str, retcode: u32, price: f64) -> String {
    format!("Ордер #{ticket}: {comment} (retcode={retcode}, цена={price})")
}

pub(super) fn order_executed_subject(ticket: u64) -> String {
    format!("Ордер исполнен #{ticket}")
}

pub(super) fn order_rejected_subject(retcode: u32) -> String {
    format!("Ордер отклонён ({retcode})")
}

pub(super) fn multi_log_tag(label: &str) -> String {
    format!("Мульти • {label}")
}

pub(super) fn chart_layout_label(layout: crate::chart::ChartLayout) -> &'static str {
    use crate::chart::ChartLayout;
    match layout {
        ChartLayout::Single => "1 график",
        ChartLayout::TwoColumns => "2 графика (рядом)",
        ChartLayout::TwoRows => "2 графика (друг под другом)",
        ChartLayout::Three => "3 графика (2+1)",
        ChartLayout::FourGrid => "4 графика (2x2)",
        ChartLayout::Five => "5 графиков (3+2)",
        ChartLayout::SixGrid => "6 графиков (2x3)",
        ChartLayout::Seven => "7 графиков (4+3)",
        ChartLayout::EightGrid => "8 графиков (2x4)",
    }
}

pub(super) fn chart_layout_short_label(layout: crate::chart::ChartLayout) -> &'static str {
    use crate::chart::ChartLayout;
    match layout {
        ChartLayout::Single => "1",
        ChartLayout::TwoColumns => "2 стлб.",
        ChartLayout::TwoRows => "2 стр.",
        ChartLayout::Three => "3",
        ChartLayout::FourGrid => "4 (2x2)",
        ChartLayout::Five => "5",
        ChartLayout::SixGrid => "6 (2x3)",
        ChartLayout::Seven => "7",
        ChartLayout::EightGrid => "8 (2x4)",
    }
}

pub(super) fn pause_alarm_label(price: &str) -> String {
    format!("Приостановить аларм ({price})")
}

pub(super) fn arm_alarm_label(price: &str) -> String {
    format!("Включить аларм ({price})")
}

pub(super) fn delete_alarm_label(price: &str) -> String {
    format!("Удалить аларм ({price})")
}

pub(super) fn add_alarm_at_label(price: &str) -> String {
    format!("Добавить аларм на {price}")
}

pub(super) fn drawing_tool_label(tool: crate::drawings::DrawingTool) -> &'static str {
    use crate::drawings::DrawingTool;
    match tool {
        DrawingTool::ExtendedLine => "Продолженная линия",
        DrawingTool::HorizontalRay => "Горизонтальный луч",
        DrawingTool::CrossLine => "Перекрёстные линии",
        DrawingTool::FibExtension => "Расширение Фибоначчи",
        DrawingTool::PriceRange => "Диапазон цен",
        DrawingTool::Ellipse => "Эллипс",
        DrawingTool::Triangle => "Треугольник",
        DrawingTool::ArrowLine => "Стрелка",
        DrawingTool::TextNote => "Текстовая заметка",
        DrawingTool::Cursor => "Перекрестие / Выбор (Esc)",
        DrawingTool::TrendLine => "Трендовая линия",
        DrawingTool::Ray => "Луч",
        DrawingTool::HorizontalLine => "Горизонтальная линия",
        DrawingTool::VerticalLine => "Вертикальная линия",
        DrawingTool::Channel => "Параллельный канал",
        DrawingTool::FibRetracement => "Коррекция Фибоначчи",
        DrawingTool::Rectangle => "Прямоугольная зона",
        DrawingTool::Brush => "Кисть",
        DrawingTool::Measure => "Измерение / Линейка",
        DrawingTool::LongSetup => "Сетап на покупку",
        DrawingTool::ShortSetup => "Сетап на продажу",
        DrawingTool::Highlighter => "Маркер",
        DrawingTool::Callout => "Выноска",
    }
}

pub(super) fn drawing_group_name(group: usize) -> &'static str {
    ["Линии", "Фибоначчи", "Фигуры", "Кисти", "Текст", "Прогноз и измерение"][group]
}

pub(super) fn drawing_note_default() -> &'static str {
    "Текст"
}

pub(super) fn drawing_lock_tool_hover() -> &'static str {
    "Оставаться в режиме рисования (закрепить инструмент)"
}

pub(super) fn drawing_toggle_all_hover(currently_shown: bool) -> &'static str {
    match currently_shown {
        true => "Скрыть все рисунки",
        false => "Показать все рисунки",
    }
}

pub(super) fn drawing_remove_selected_hover() -> &'static str {
    "Удалить выбранный рисунок (Del)"
}

pub(super) fn drawing_remove_all_hover(count: usize) -> String {
    format!("Удалить все рисунки ({count})")
}

pub(super) fn drawing_magnifier_hover(currently_on: bool) -> &'static str {
    match currently_on {
        true => "Скрыть лупу",
        false => "Показать лупу (детали младшего таймфрейма у курсора)",
    }
}

pub(super) fn drawing_magnet_hover(currently_on: bool) -> &'static str {
    match currently_on {
        true => "Магнит: ВКЛ. (привязка к OHLC — удерживайте Ctrl, чтобы отключить)",
        false => "Магнит: ВЫКЛ. (удерживайте Ctrl для привязки к OHLC свечи)",
    }
}

pub(super) fn transparency_hover(currently_on: bool) -> &'static str {
    match currently_on {
        true => "Прозрачность: ВКЛ. (правая кнопка — параметры)",
        false => "Прозрачность: ВЫКЛ. (правая кнопка — параметры)",
    }
}

pub(super) fn transparency_menu_labels() -> [&'static str; 3] {
    ["Прозрачность (поверх окон)", "Непрозрачность", "Клик насквозь (Ctrl+Shift+F12)"]
}

pub(super) fn chart_search_ticker_hint() -> &'static str {
    "Поиск символа..."
}

pub(super) fn chart_add_alarm_hint() -> &'static str {
    "Добавить аларм"
}

pub(super) fn chart_set_stop_tag(is_tp: bool) -> &'static str {
    match is_tp {
        true => "ЗАДАТЬ TP",
        false => "ЗАДАТЬ SL",
    }
}

pub(super) fn chart_loading_history_badge() -> &'static str {
    "[Загрузка истории...]"
}

pub(super) fn chart_close_section_hover() -> &'static str {
    "Закрыть секцию графика"
}

pub(super) fn quick_order_open_hover() -> &'static str {
    "Быстрый ордер"
}

pub(super) fn quick_order_close_hover() -> &'static str {
    "Свернуть быстрый ордер"
}

pub(super) fn quick_order_lots_hover() -> &'static str {
    "Размер лота (перетащите или введите)"
}

pub(super) fn quick_order_sell() -> &'static str {
    "ПРОДАТЬ"
}

pub(super) fn quick_order_buy() -> &'static str {
    "КУПИТЬ"
}

pub(super) fn chart_retry_load_btn() -> &'static str {
    "Повторить"
}

pub(super) fn chart_waiting_for_candles(symbol: &str, timeframe: &str) -> String {
    format!("Ожидание свечей {symbol} ({timeframe})...\nУбедитесь, что MetaTrader 5 запущен.")
}

pub(super) fn chart_timed_out_loading(symbol: &str, timeframe: &str) -> String {
    format!(
        "Истекло время загрузки свечей {symbol} ({timeframe}).\nНажмите «Повторить» или проверьте MetaTrader 5."
    )
}

pub(super) fn chart_auto_pill_label() -> &'static str {
    "АВТО"
}

pub(super) fn chart_market_closed_label() -> &'static str {
    "Закрыт"
}

pub(super) fn chart_magnifier_loading(timeframe: &str) -> String {
    format!("Загрузка {timeframe}...")
}

pub(super) fn chart_magnifier_no_data(timeframe: &str) -> String {
    format!("Нет данных {timeframe}")
}

pub(super) fn broadcast_lot_mode_label(same_lot: bool) -> &'static str {
    match same_lot {
        true => "Одинаковый лот на всех",
        false => "Пропорционально средствам",
    }
}
