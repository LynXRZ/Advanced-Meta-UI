//! Spanish translation tables and dynamic strings for [`super`].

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
        title: "Buscar símbolo",
        hint: "Escriba un símbolo...",
        no_matches: "No hay símbolos coincidentes",
        current: "ACTUAL",
        navigate: "Navegar",
        switch: "Cambiar",
        close: "Cerrar",
    },
    timeframe_search: TimeframeSearchStrings {
        title: "Cambiar intervalo",
        unsupported: "no compatible",
        minute: ("minuto", "minutos"),
        hour: ("hora", "horas"),
        day: ("día", "días"),
        week: ("semana", "semanas"),
        month: ("mes", "meses"),
    },
};

const AGENDA: AgendaStrings = AgendaStrings {
    months: [
        "Enero", "Febrero", "Marzo", "Abril", "Mayo", "Junio", "Julio", "Agosto", "Septiembre",
        "Octubre", "Noviembre", "Diciembre",
    ],
    weekdays: ["Lun", "Mar", "Mié", "Jue", "Vie", "Sáb", "Dom"],
    prev_month: "Mes anterior",
    next_month: "Mes siguiente",
    today: "Hoy",
    load_failed: "No se pudo cargar el historial; se reintentará en breve",
    net_pnl: "PyG NETO MENSUAL",
    total_win: "BENEFICIO BRUTO",
    total_loss: "PÉRDIDA BRUTA",
    trading_days: "días operados",
    trades: "operaciones",
    win_days: "Días ganadores",
    loss_days: "Días perdedores",
    no_trades: "No hay operaciones en este día",
    realized: "Realizado",
    floating: "Flotante",
    return_label: "Rentabilidad",
    performance: "RENDIMIENTO",
    win_rate: "Tasa de acierto",
    wins: "Ganadoras",
    losses: "Perdedoras",
    breakeven: "En tablas",
    profit_factor: "Factor de beneficio",
    expectancy: "Esperanza",
    risk_reward: "Riesgo / beneficio",
    avg_win: "Ganancia media",
    avg_loss: "Pérdida media",
    best_trade: "Mejor operación",
    worst_trade: "Peor operación",
    max_drawdown: "Reducción máx.",
    sharpe: "Ratio de Sharpe",
    tip_profit_factor: "Beneficio bruto / pérdida bruta",
    tip_expectancy: "PyG neto (con comisión y swap) por operación cerrada",
    tip_risk_reward: "Ganancia media / pérdida media",
    tip_max_drawdown: "Mayor caída desde un máximo del PyG realizado de este mes",
    tip_sharpe: "PyG diario de los días operados, anualizado (√252), tasa libre de riesgo 0",
};

const NEWS: NewsStrings = NewsStrings {
    refresh: "Actualizar",
    loading: "Cargando noticias...",
    updated: "Actualizado",
    failed: "No se pudieron cargar las noticias",
    high: "Alto",
    medium: "Medio",
    low: "Bajo",
    symbol_only: "Solo símbolo del gráfico",
    show_past: "Mostrar noticias pasadas",
    search: "Divisa o evento...",
    show_on_chart: "Mostrar noticias en el gráfico",
    sound_alert: "Sonido 5 min antes de alto impacto",
    no_events: "No hay eventos coincidentes",
    countdown: "en {}",
    actual: "Real",
    forecast: "Prev.",
    previous: "Ant.",
};

const TAGS: LogTagStrings = LogTagStrings {
    guardian: "Guardian",
    bridge: "Puente",
    mt5_ipc: "MT5 IPC",
    system: "Sistema",
    tools: "Herramientas",
    alert: "Alerta",
    trade: "Operación",
    worker: "Proceso",
};

const MENU: MenuStrings = MenuStrings {
    file: "Archivo",
    file_new_chart: "Nuevo gráfico",
    file_more_symbols: "Más símbolos",
    file_open_deleted: "Abrir eliminados",
    file_no_closed_charts: "No hay gráficos cerrados",
    file_profiles: "Perfiles",
    file_default: "Predeterminado",
    file_save_as: "Guardar como...",
    file_remove: "Eliminar",
    file_close: "Cerrar",
    file_save: "Guardar",
    file_save_as_picture: "Guardar como imagen...",
    file_open_data_folder: "Abrir carpeta de datos",
    file_print_setup: "Configurar impresión...",
    file_print_preview: "Vista preliminar",
    file_print: "Imprimir...",
    file_switch_primary_account: "Cambiar cuenta principal",
    file_auto_mt5_terminal: "Terminal MT5 automático",
    file_login_to_trade_account: "Conectar con cuenta comercial...",
    file_exit: "Salir",

    view: "Ver",
    view_theme: "Tema",
    view_dark_theme: "Tema oscuro",
    view_light_theme: "Tema claro",
    view_languages: "Idiomas",
    view_toolbars: "Barras de herramientas",
    view_standard_timeframes: "Estándar / Temporalidades",
    view_line_studies: "Estudios lineales (herramientas de dibujo)",
    view_status_bar: "Barra de estado",
    view_charts_bar: "Barra de gráficos",
    view_symbols: "Símbolos",
    view_depth_of_market: "Profundidad de mercado",
    view_market_watch: "Observación del mercado",
    view_multi_account_pipes: "Conexiones multicuenta",
    view_data_window: "Ventana de datos",
    view_navigator: "Navegador",
    view_toolbox: "Caja de herramientas",
    view_strategy_tester: "Probador de estrategias",
    view_full_screen: "Pantalla completa",

    insert: "Insertar",
    insert_indicators: "Indicadores",
    insert_trend: "Tendencia",
    insert_ma_ema20: "Media móvil (EMA 20)",
    insert_ma_ema50: "Media móvil (EMA 50)",
    insert_bollinger_bands: "Bandas de Bollinger",
    insert_ichimoku: "Ichimoku Kinko Hyo",
    insert_parabolic_sar: "SAR parabólico",
    insert_oscillators: "Osciladores",
    insert_rsi: "Índice de fuerza relativa (RSI)",
    insert_macd: "MACD",
    insert_stochastic: "Oscilador estocástico",
    insert_cci: "Índice del canal de materias primas (CCI)",
    insert_volumes: "Volúmenes",
    insert_volumes_histogram: "Volúmenes (histograma)",
    insert_accum_dist: "Acumulación/Distribución",
    insert_money_flow_index: "Índice de flujo de dinero",
    insert_bill_williams: "Bill Williams",
    insert_alligator: "Alligator",
    insert_awesome_oscillator: "Awesome Oscillator",
    insert_fractals: "Fractales",
    insert_custom: "Personalizados",
    insert_no_custom_indicators: "No hay indicadores personalizados",
    insert_objects: "Objetos",
    insert_lines: "Líneas",
    insert_vertical_line: "Línea vertical",
    insert_horizontal_line: "Línea horizontal",
    insert_trendline: "Línea de tendencia",
    insert_ray: "Rayo",
    insert_channels: "Canales",
    insert_equidistant_channel: "Canal equidistante",
    insert_linear_regression_channel: "Canal de regresión lineal",
    insert_gann: "Gann",
    insert_gann_line: "Línea de Gann",
    insert_gann_fan: "Abanico de Gann",
    insert_gann_grid: "Rejilla de Gann",
    insert_fibonacci: "Fibonacci",
    insert_fib_retracement: "Retroceso de Fibonacci",
    insert_fib_expansion: "Expansión de Fibonacci",
    insert_shapes: "Formas",
    insert_rectangle: "Rectángulo",
    insert_triangle: "Triángulo",
    insert_ellipse: "Elipse",
    insert_arrows: "Flechas",
    insert_arrow_up: "Flecha arriba",
    insert_arrow_down: "Flecha abajo",
    insert_check_sign: "Signo de verificación",
    insert_experts: "Asesores expertos",
    insert_run_inside_mt5: "Se ejecuta en el terminal MT5",
    insert_scripts: "Scripts",

    charts: "Gráficos",
    charts_indicator_list: "Lista de indicadores",
    charts_ema20: "EMA 20",
    charts_ema50: "EMA 50",
    charts_volumes: "Volúmenes",
    charts_object_list: "Lista de objetos",
    charts_delete_all_objects: "Eliminar todos los objetos",
    charts_bar_chart: "Gráfico de barras",
    charts_candlesticks: "Velas japonesas",
    charts_line_chart: "Gráfico de líneas",
    charts_renko_chart: "Renko",
    charts_timeframes: "Temporalidades",
    charts_m45_synthetic: "45m (sintético)",
    charts_templates: "Plantillas",
    charts_save_template: "Guardar plantilla...",
    charts_load_template: "Cargar plantilla...",
    charts_remove_template: "Eliminar plantilla",
    charts_grid: "Rejilla",
    charts_auto_scroll: "Desplazamiento automático",
    charts_chart_shift: "Margen derecho del gráfico",
    charts_trade_levels: "Niveles de trading (Entrada / SL / TP)",
    charts_zoom_in: "Acercar",
    charts_zoom_out: "Alejar",
    charts_reset_view: "Restablecer escala / vista",
    charts_step_by_step: "Paso a paso",
    charts_refresh: "Actualizar",
    charts_properties: "Propiedades...",

    tools: "Herramientas",
    tools_new_order: "Nueva orden",
    tools_global_variables: "Variables globales",
    tools_metaquotes_editor: "Editor de MetaQuotes Language",
    tools_task_manager: "Administrador de tareas",
    tools_settings: "Configuración...",

    window: "Ventana",
    window_chart_layout: "Disposición de gráficos (1-8)",
    window_show_all_panels: "Mostrar todos los paneles",
    window_focus_chart_only: "Modo enfoque (ocultar barras laterales)",

    help: "Ayuda",
    help_topics: "Temas de ayuda",
    help_video_guides: "Videotutoriales",
    help_mql5_docs: "Documentación MQL5",
    help_mql5_community: "Comunidad MQL5",
    help_check_updates: "Buscar actualizaciones",
    help_about: "Acerca de...",

    titlebar_close: "Cerrar",
    titlebar_restore: "Restaurar",
    titlebar_maximize: "Maximizar",
    titlebar_minimize: "Minimizar",
};

const SHELL: ShellStrings = ShellStrings {
    toolbar_news: "Noticias",
    toolbar_orders: "Órdenes",
    toolbar_charts_label: "Gráficos:",
    toolbar_layout_hover: "Dividir la pantalla de gráficos en 1-8 secciones independientes",
    tf_bar_hover: "Clic derecho para personalizar las temporalidades",
    tf_bar_title: "Temporalidades de la barra superior",
    tf_bar_add: "Añadir",
    tf_bar_add_hint: "3m, 2h, 2d",
    tf_bar_normal: "Normal (fila de botones)",
    tf_bar_small: "Pequeño (desplegable)",

    rail_watchlist_hover: "Lista de seguimiento (Ctrl+M)",
    rail_drawings_hover: "Dibujos",
    rail_indicators_hover: "Indicadores",
    rail_alarms_hover: "Alarmas / Alertas de precio",
    rail_accounts_hover: "Conexiones MT5 multicuenta (trading simultáneo)",
    rail_guardian_hover: "Guardian (protección contra pérdidas de la cuenta)",
    rail_agenda_hover: "Agenda (calendario de PyG diario)",
    drawer_agenda_title: "AGENDA",
    rail_news_hover: "Noticias (calendario económico)",
    drawer_news_title: "NOTICIAS",

    drawer_watchlist_title: "SEGUIMIENTO",
    drawer_drawings_title: "DIBUJOS",
    drawer_indicators_title: "INDICADORES",
    drawer_alarms_title: "ALARMAS",
    drawer_accounts_title: "MULTICUENTA",
    drawer_guardian_title: "GUARDIAN",
    drawer_collapse_hover: "Contraer panel",

    status_mt5_connected: "MT5 conectado",
    status_waiting_for_mt5: "Esperando el IPC de MetaTrader 5...",
    status_balance_masked: "Balance: ••••   Equidad: ••••   Margen: ••••   Margen libre: ••••   Nivel de margen: ••••",
    status_pl_masked: "PyG: ••••",

    toolbox_btn_close_label: "Herramientas",
    toolbox_btn_close_hover: "Cerrar la caja de herramientas (Ctrl+T)",
    toolbox_btn_open_label: "Herramientas",
    toolbox_btn_open_hover: "Abrir la caja de herramientas (Ctrl+T)",
};

const SETTINGS: SettingsStrings = SettingsStrings {
    window_title: "Configuración",
    tab_general: "General",
    tab_theme: "Tema",
    tab_chart: "Gráfico",
    tab_workspace: "Espacio de trabajo",
    tab_connection: "Conexión",
    theme_heading: "Tema",
    theme_dark_label: "Oscuro",
    theme_light_label: "Claro",
    font_label: "Fuente:",
    font_default: "Predeterminada de egui",
    font_size_label: "Tamaño de fuente:",
    language_heading: "Idioma",
    timezone_heading: "Zona horaria",
    timezone_auto: "Automática (zona horaria del PC)",
    timezone_select_label: "Zona horaria:",
    chart_indicators_heading: "Gráfico e indicadores",
    style_label: "Estilo:",
    style_bars: "Barras",
    style_candles: "Velas",
    style_line: "Línea",
    style_renko: "Renko",
    renko_brick_size_label: "Tamaño del ladrillo Renko:",
    renko_brick_size_hover: "Tamaño fijo de precio por ladrillo Renko. Ponga 0 para el tamaño automático basado en ATR.",
    renko_auto_hint: "(0 = Auto)",
    show_grid: "Mostrar rejilla",
    show_volume: "Mostrar volumen",
    show_trade_lines: "Mostrar líneas de órdenes / posiciones",
    show_bid_ask_lines: "Mostrar líneas de precio Bid / Ask",
    hide_mt5_windows: "Ocultar las ventanas de MT5 en la barra de tareas",
    show_chart_ohlc: "Mostrar OHLCV en el encabezado del gráfico",
    show_chart_bid_ask: "Mostrar Bid/Ask/Spread en el encabezado del gráfico",
    chart_hover_mode: "Modo de ampliación al pasar el cursor",
    chart_hover_mode_hover: "En disposiciones de varios gráficos, al pasar el cursor por ellos se resalta y amplía el gráfico activo.",
    chart_hover_style_hover: "Clásico: amplía el gráfico señalado y los contiguos se ajustan. Emergente: muestra el gráfico señalado flotando más grande sin reducir los demás.",
    hover_style_classic: "Clásico",
    hover_style_popup: "Emergente",
    chart_hover_deadzone_label: "Zona muerta entre gráficos:",
    chart_hover_deadzone_hover: "Píxeles adicionales que el cursor debe superar tras el borde de un gráfico antes de pasar el foco al contiguo.",
    auto_scroll: "Desplazamiento automático",
    chart_shift: "Margen derecho del gráfico",
    workspace_panels_heading: "Paneles del espacio de trabajo",
    chart_tabs_heading: "Pestañas de gráficos",
    tab_size_label: "Tamaño",
    top_toolbar: "Barra de herramientas superior",
    left_drawing_toolbar: "Barra de dibujo izquierda",
    bottom_status_bar: "Barra de estado inferior",
    bottom_toolbox: "Caja de herramientas inferior",
    wide_mode: "Modo amplio",
    wide_mode_hover: "Oculta las barras seleccionadas abajo para maximizar el espacio del gráfico; al acercar el cursor a su borde vuelven a mostrarse como capa flotante.",
    wide_mode_hide_top: "Superior",
    wide_mode_hide_left: "Izquierda",
    wide_mode_hide_right: "Derecha",
    bridge_engine_heading: "Motor de conexión MT5",
    privacy_heading: "Privacidad",
    hide_sensitive_info: "Ocultar información confidencial",
    hide_sensitive_info_hover: "Oculta balances, equidad, margen, números/servidores de cuenta, beneficios y lotes de órdenes/posiciones en menús, caja de herramientas y gráficos.",
    restricted_mode: "Modo restringido (solo gráficos)",
    restricted_mode_hover: "Si está activado, se bloquea abrir, enviar, modificar y cerrar órdenes/posiciones (ventana de orden, Orden rápida, Trade Setup, caja de herramientas, líneas del gráfico, Copy Trader). Desactívelo para operar.",
    restricted_warning: "Está en Modo restringido (solo gráficos). Desactive el Modo restringido en Configuración para enviar o cerrar órdenes.",
    restricted_open_settings: "Abrir configuración",
    restricted_disclaimer_title: "Descargo de responsabilidad y aviso de riesgo",
    restricted_disclaimer_body: "Al desactivar el Modo restringido, habilita el envío, la modificación y el cierre de órdenes reales, Orden rápida, Trade Setup, las líneas de órdenes en el gráfico, Guardian y la ejecución de Copy Trader.\n\nAdvanced Meta UI se ofrece \"TAL CUAL\", sin garantía alguna. Operar con instrumentos financieros conlleva un alto riesgo y pueden producirse fallos de software o de conectividad. Los autores y colaboradores no aceptan ninguna responsabilidad por pérdidas económicas, errores de ejecución o daños derivados del uso de este software.\n\n¿Acepta toda la responsabilidad y desea desactivar el Modo restringido?",
    restricted_disclaimer_accept: "Aceptar y desactivar el Modo restringido",
    restricted_disclaimer_decline: "Cancelar (mantener Modo restringido)",
    algo_trading_title: "Algo Trading desactivado en MT5",
    algo_trading_warning: "MetaTrader 5 rechazó la orden porque Algo Trading (trading automático) está desactivado.\n\nAbra su terminal MetaTrader 5 y haga clic en \"Algo Trading\" en la barra de herramientas superior (o pulse Ctrl+E) hasta que se ponga en verde; después inténtelo de nuevo.",
    algo_trading_ok: "Aceptar",
};

const ABOUT: AboutStrings = AboutStrings {
    window_title: "Acerca de Advanced Meta UI",
    heading_version: "Advanced Meta UI v0.1.0",
    subtitle: "Espacio de trabajo de escritorio para MetaTrader 5 en Rust nativo (eframe/egui)",
    bullet_ipc: "• IPC nativo en Rust por Named Pipe con MetaTrader 5 y respaldo automático en Python",
    bullet_m45: "• Temporalidad sintética de 45m agregada limpiamente a partir de barras de 15m",
    bullet_sltp_drag: "• Arrastre interactivo de líneas SL / TP y creación del stop desde la entrada",
    broker_line_masked: "Bróker: ••••• | Cuenta #•••• | •••••",
};

const WELCOME: WelcomeStrings = WelcomeStrings {
    changelog_title_prefix: "Novedades",
    continue_btn: "Continuar",
    donation_title: "Apoye Advanced Meta UI",
    donation_message: "¡Gracias por usar Advanced Meta UI! Si este software le resulta útil y desea apoyar su desarrollo y mejora continuos, agradecemos enormemente las donaciones en USDT:",
    donation_network_note: "Asegúrese de seleccionar la red correspondiente antes de enviar.",
    copy_btn: "Copiar",
    copied_btn: "¡Copiado!",
    qr_btn: "QR",
    qr_hide_btn: "Ocultar QR",
    back_btn: "Atrás",
    close_btn: "Cerrar",
    added_heading: "Añadido",
    changed_heading: "Cambiado",
    fixed_heading: "Corregido",
    added_items: &[
        "Osciladores RSI y MACD: RSI y MACD (12, 26, 9) en subpaneles redimensionables sobre la barra de tiempo, con periodos, colores y grosores personalizables.",
        "Soporte multiidioma: 8 idiomas nuevos, detección automática del idioma de Windows en el primer inicio y filtrado y cambio automático de fuente por idioma.",
        "Benchmark gráfico y pestaña Rendimiento: wgpu (DirectX 12 / Vulkan) junto a OpenGL con una prueba única, nueva pestaña Configuración -> Rendimiento y opción de cálculo dinámico de indicadores.",
        "Comprobador de actualizaciones: comprobación al inicio de la fecha de versión en GitHub Releases y botón Buscar actualizaciones en el panel de Información.",
        "Zona horaria y sesiones FX: desfase UTC automático o manual en Configuración y marcas horarias en la línea de sesiones FX sobre Noticias.",
        "Operaciones en el gráfico y cierre parcial: SL/TP al pasar el cursor, cerrar/cancelar con clic derecho o central en las líneas y cierre parcial en Operaciones de la Caja de herramientas con copia multicuenta.",
    ],
    changed_items: &[
        "Configuración dividida: workspace.json se separa en workspace.json, drawings.json, accounts.json y guardian.json.",
        "Alarmas, barra y panel derecho: alarmas unificadas en «Crosses» con interruptores Activa/Pasiva, Volumen pasa a Indicadores y el botón Noticias a la barra superior, se elimina la pestaña Calendario y Multicuentas y Guardian se sitúan entre Información y Configuración.",
        "Barra superior en ventana: las temporalidades se agrupan en un desplegable, la barra ya no invade los controles de ventana y se puede arrastrar la ventana desde cualquier punto de ella.",
        "Valores del modo restringido: Multicuentas y Guardian quedan desactivados por defecto cuando el modo restringido está desactivado.",
    ],
    fixed_items: &[
        "CPU y rendimiento gráfico: eliminada la serialización de drawings.json en reposo, repintados en segundo plano limitados, caché de indicadores y simplificación de líneas, y corregido el bucle de recarga de velas con mercado cerrado.",
        "Historial de velas y estabilidad de la conexión: límites de tiempo en las llamadas al pipe de MT5, caché con precarga de 2.000 velas y sin desconexiones al cambiar de pestaña o con símbolos no disponibles.",
        "Herramienta Setup, herramientas y osciladores: el modo Auto en la última vela usa orden a mercado; corregidos el cursor de las pestañas, la sincronización de cierres parciales multicuenta y los límites de la etiqueta horaria del cursor en cruz.",
    ],
};

const ORDER_TICKET: OrderTicketStrings = OrderTicketStrings {
    volume_lots: "Volumen (lotes)",
    limit_stop_price: "Precio Limit / Stop",
    entry_price_hint: "Precio de entrada",
    stop_loss: "Stop Loss",
    take_profit: "Take Profit",
    optional_hint: "Opcional",
    primary_account_label: "Cuenta principal:",
    primary_account_hover: "La cuenta principal ejecuta las órdenes individuales (con la difusión desactivada) y aporta la equidad de referencia en el modo de equidad proporcional.",
    lot_label: "Lote:",
    sync_sltp_close: "Sincronizar SL/TP y cierre entre cuentas vinculadas",
    primary_btn: "Principal",
    set_primary_btn: "Hacer principal",
    sell_label: "VENDER",
    buy_label: "COMPRAR",
    need_login_hint: "Abra MetaTrader 5 e inicie sesión para enviar órdenes.",
};

const ACCOUNTS: AccountsStrings = AccountsStrings {
    auto_mt5_terminal: "Terminal MT5 automático",
    scan_pipes_btn: "Buscar conexiones",
    new_order_btn: "Nueva orden (F9)",
    primary_account_heading: "Cuenta principal",
    primary_account_hint: "Datos del gráfico, órdenes individuales y referencia de equidad proporcional.",
    broadcast_checkbox: "Difundir órdenes nuevas a todas las marcadas",
    sync_sltp_checkbox: "Sincronizar SL/TP y cierre entre vinculadas",
    auto_copy_checkbox: "Copiar operaciones (Principal -> Habilitadas)",
    copy_switch_label: "Multicuenta (interruptor principal)",
    copy_active: "ACTIVO",
    copy_inactive: "INACTIVO",
    lot_mode_label: "Modo de lote:",
    bridge_label: "Puente:",
    no_terminals_hint: "Aún no se han detectado terminales MT5.",
    offline_badge: "Sin conexión",
    set_as_primary_radio: "Hacer principal",
    trade_enabled: "Habilitado",
    trade_disabled: "Deshabilitado",
    tm_heading: "Sistema de emparejamiento de operaciones",
    tm_src_tag: "Etiqueta",
    tm_src_ticket: "Ticket emparejado",
    tm_non_matching: "Sin pareja",
    tm_blocked: "Ticket sin pareja: sincronización de SL/TP bloqueada",
    tm_match_btn: "Emparejar",
    tm_unmatch_btn: "Desemparejar",
    tm_pick_primary: "Ticket principal…",
    tm_pick_target: "Ticket de la cuenta…",
    tm_no_primary: "No hay posiciones en la cuenta principal.",
    create_account_hint: "Carpeta de cuenta nueva (p. ej., Cuenta 2)",
    create_account_btn: "Crear cuenta MT5",
    lock_account_order: "Bloquear orden de cuentas",
};

const WATCHLIST: WatchlistStrings = WatchlistStrings {
    filter_hint: "Filtrar símbolos...",
    add_hint: "Añadir (p. ej., US30)",
    empty_hint: "Lista de seguimiento vacía. Añada un símbolo arriba.",
    market_watch_matches: "Coincidencias en Observación del mercado:",
    col_symbol: "Símbolo",
    col_bid: "Bid",
    col_ask: "Ask",
    col_spread: "Spread",
    col_change: "Var. %",
};

const ALARMS: AlarmsStrings = AlarmsStrings {
    price_value_hint: "Precio / Valor",
    now_btn: "Actual",
    now_hover: "Rellenar con la cotización actual",
    note_hint: "Nota (opcional)",
    create_alarm_btn: "+ Crear alarma",
    sound_on: "Sonido: activado",
    sound_muted: "Sonido: silenciado",
    sound_toggle_hover: "Activar o silenciar el sonido de las alarmas",
    test_sound_btn: "Probar sonido",
    test_sound_hover: "Reproducir el tono de alarma",
    hide_triggered: "Ocultar la alarma del gráfico si se ha disparado",
    show_line: "Dibujar la línea de alarma en el gráfico",
    line_style: "Estilo de línea",
    line_width: "Grosor de línea",
    line_color: "Color personalizado",
    theme_default: "Predeterminado del tema",
    no_alarms_hint: "No hay alarmas configuradas.",
    delete_alarm_hover: "Eliminar alarma",
    armed_label: "Activa",
    paused_label: "Pasiva",
};

const GUARDIAN: GuardianStrings = GuardianStrings {
    enable_guardian: "Activar Guardian",
    mode_label: "Modo:",
    mode_warning: "Aviso",
    mode_warning_hover: "Muestra la infracción, pero no detiene el trading",
    mode_block: "Bloqueo",
    mode_block_hover: "Rechaza enviar órdenes nuevas mientras dure la infracción",
    disabled_hint: "Guardian está desactivado.",
    all_clear: "Todo en orden",
    blocked_heading: "Bloqueado:",
    warning_heading: "Aviso:",
    daily_loss_heading: "Límite de pérdida diaria",
    enabled_checkbox: "Activado",
    percent_label: "%",
    dollar_label: "$",
    daily_drawdown_heading: "Reducción flotante diaria",
    cooldown_heading: "Pausa tras ganancia",
    minutes_label: "Minutos:",
    require_sl_heading: "Exigir Stop Loss",
    require_sl_hint: "Solo en modo Bloqueo: toda posición abierta sin SL se cierra ~60 s después de detectarse, registrando antes un aviso.",
    protect_sl_heading: "Proteger Stop Loss",
    protect_sl_hint: "Solo en modo Bloqueo: si se afloja o elimina el SL de una posición existente, Guardian lo devuelve al último valor aprobado.",
    close_reason_breach: "se superó un límite de pérdida/reducción diaria",
    close_reason_no_sl: "no tenía Stop Loss dentro del plazo de gracia",
    tray_show: "Mostrar",
    tray_exit: "Salir",
    tray_tooltip: "Advanced Meta UI (Guardian activo)",
    minimized_to_tray_log: "Guardian está activo: la ventana se minimizó a la bandeja en lugar de cerrarse. Para salir, use Salir en el icono de la bandeja.",
};

const TOOLBOX: ToolboxStrings = ToolboxStrings {
    tab_trades: "Operaciones",
    tab_exposure: "Exposición",
    tab_history: "Historial",
    tab_news: "Noticias",
    tab_mailbox: "Buzón",
    tab_calendar: "Calendario",
    tab_alerts: "Alertas",
    tab_articles: "Artículos",
    tab_codebase: "Código base",
    tab_experts: "Expertos",
    tab_journal: "Diario",

    expand_panel_hover: "Expandir el panel inferior",
    minimize_panel_hover: "Minimizar el panel inferior",
    close_panel_hover: "Cerrar el panel inferior (Ctrl+T)",

    btn_save: "Guardar",
    btn_cancel: "Cancelar",
    btn_edit: "Editar",
    btn_close: "Cerrar",
    btn_partial_close: "Parcial",
    btn_delete: "Borrar",
    pending_label: "Pendiente",

    col_ticket: "Ticket",
    col_symbol: "Símbolo",
    col_type: "Tipo",
    col_lots: "Lotes",
    col_open_price: "Apert./Precio",
    col_current: "Actual",
    col_sl: "SL",
    col_tp: "TP",
    col_swap: "Swap",
    col_profit: "Beneficio",
    col_actions: "Acciones",
    trades_empty: "No hay posiciones abiertas ni órdenes pendientes",

    col_asset: "Activo",
    col_net_volume: "Volumen neto",
    col_share_pct: "Cuota (%)",
    exposure_empty: "Aún no hay datos de exposición.",

    today_label: "Hoy",
    loading_label: "Cargando...",
    refresh_btn: "Actualizar",
    col_time: "Hora",
    col_entry: "Entrada",
    col_price: "Precio",
    col_comm: "Com.",
    col_comment: "Comentario",
    deals_empty: "No hay transacciones cerradas en este periodo.",
    orders_empty: "No hay órdenes históricas en este periodo.",
    col_setup: "Colocación",
    col_state: "Estado",

    news_feed_label: "Noticias del mercado (RSS Forex de Investing.com)",
    fetching_label: "Obteniendo...",
    refresh_news_btn: "Actualizar noticias",
    col_published: "Publicado",
    col_headline: "Titular",
    col_source: "Fuente",
    news_empty: "Aún no se han cargado noticias.",

    mailbox_label: "Notificaciones de cuenta, ejecución y alertas",
    clear_mailbox_btn: "Vaciar buzón",
    inbox_empty: "La bandeja de entrada está vacía.",

    currency_label: "Divisa:",
    refresh_calendar_btn: "Actualizar calendario",
    col_date: "Fecha",
    col_currency: "Divisa",
    col_impact: "Impacto",
    col_event: "Evento",
    col_forecast: "Previsión",
    col_previous: "Anterior",
    calendar_empty: "Ningún evento del calendario coincide con este filtro.",

    create_alert_btn: "+ Crear alerta",
    col_condition: "Condición",
    col_target: "Objetivo",
    col_hits: "Activaciones",
    col_last_triggered: "Última activación",
    col_note: "Nota",
    col_action: "Acción",
    alerts_empty: "No se han creado alertas de precio.",

    filter_label: "Filtro:",
    browse_articles_link: "Ver todos los artículos de MQL5",
    col_category: "Categoría",
    col_title: "Título",
    col_summary: "Resumen",
    articles_empty: "Ningún artículo coincide con el filtro.",

    search_mql5_hint: "Buscar en MQL5 local...",
    rescan_mql5_btn: "Reexaminar carpeta MQL5",
    codebase_link_label: "CodeBase de MQL5",
    col_name: "Nombre",
    col_relative_path: "Ruta relativa",
    col_size: "Tamaño",
    col_modified: "Modificado",
    codebase_empty: "No se encontraron archivos MQL5 locales.",

    filter_logs_hint: "Filtrar registros...",
    refresh_logs_btn: "Actualizar registros",
    col_message: "Mensaje",
    logs_empty: "No hay entradas en el registro.",
    experts_log_title: "MT5 MQL5\\Logs (Expertos)",
    journal_log_title: "Diario de MT5 y eventos del puente",
};

const EVENTS: EventsStrings = EventsStrings {
    price_alert_mail_from: "Alerta de precio",
    trade_execution_mail_subject: "Ejecución de operación",
};

const SETUP_MENU: SetupMenuStrings = SetupMenuStrings {
    new_order_f9: "Nueva orden (F9)",
    reset_chart_view: "Restablecer vista del gráfico",
    refresh: "Actualizar",
    clear_drawings: "Borrar dibujos",
    settings_ellipsis: "Configuración...",
    long_setup_label: "Setup en largo",
    short_setup_label: "Setup en corto",
    risk_label: "Riesgo:",
    entry_label: "Entrada:",
    sl_label: "SL:",
    tp_label: "TP:",
    split_entries_label: "Entradas divididas:",
    extra_tps_label: "TP adicionales:",
    add_tp_btn: "+ Añadir TP",
    place_orders_btn: "Enviar orden(es)",
    delete_setup_btn: "Eliminar setup",
    fetching_symbol_info: "Obteniendo datos del símbolo...",
    type_label: "Tipo:",
    lot: "Lote",
    lot_size_label: "Tamaño del lote",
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
        "Balance: {balance:.2} {currency}   Equidad: {equity:.2}   Margen: {margin:.2}   Margen libre: {free_margin:.2}   Nivel de margen: {margin_level}"
    )
}

pub(super) fn status_pl_line(profit: f64) -> String {
    let label = "PyG";
    if profit.abs() < 0.005 {
        format!("{label}: 0.00")
    } else {
        format!("{label}: {profit:+.2}")
    }
}

#[allow(dead_code)]
pub(super) fn settings_active_bridge_line(bridge_label: &str) -> String {
    format!("Puente principal activo: {bridge_label}")
}

pub(super) fn about_broker_line(broker: &str, account: i64, server: &str) -> String {
    format!("Bróker: {broker} | Cuenta #{account} | {server}")
}

pub(super) fn about_terminal_line(terminal_path: &str) -> String {
    format!("Terminal: {terminal_path}")
}

pub(super) fn order_title(symbol: &str) -> String {
    format!("Orden — {symbol}")
}

pub(super) fn send_to_all_enabled_label(enabled_n: usize, connected_n: usize) -> String {
    format!("Enviar a todas las habilitadas ({enabled_n}/{connected_n})")
}

pub(super) fn account_row_masked(label: &str) -> String {
    format!("{label} (#••••, Eq ••••)")
}

pub(super) fn account_row(label: &str, login: i64, equity: f64, currency: &str) -> String {
    format!("{label} (#{login}, Eq {equity:.0} {currency})")
}

pub(super) fn account_row_offline(label: &str) -> String {
    format!("{label} (Sin conexión)")
}

pub(super) fn auto_terminal_with_label(label: &str) -> String {
    format!("Auto ({label})")
}

pub(super) fn active_terminal_label(label: &str) -> String {
    format!("{label} [Activo]")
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
    format!("{label} (#•••• • Eq ••••)")
}

pub(super) fn terminal_detail_with_equity(label: &str, login: i64, equity: f64, currency: &str) -> String {
    format!("{label} (#{login} • Eq {equity:.0} {currency})")
}

#[allow(dead_code)]
pub(super) fn bridge_mode_switched_msg(mode_label: &str) -> String {
    format!("Modo del puente MT5 cambiado -> {mode_label}")
}

pub(super) fn switching_terminal_msg(target: &str) -> String {
    format!("Cambiando de terminal a {target}")
}

pub(super) fn auto_label() -> &'static str {
    "Auto"
}

pub(super) fn open_data_folder_failed_msg(err: &str) -> String {
    format!("No se pudo abrir la carpeta de datos: {err}")
}

pub(super) fn open_data_folder_opened_msg(path: &str) -> String {
    format!("Carpeta de datos abierta: {path}")
}

pub(super) fn open_data_folder_opened_msg_masked() -> &'static str {
    "Carpeta de datos abierta"
}

pub(super) fn metaeditor_not_found_msg() -> &'static str {
    "No se encontró MetaEditor64.exe en el directorio de instalación de MT5."
}

pub(super) fn launch_metaeditor_failed_msg(err: &str) -> String {
    format!("No se pudo iniciar MetaEditor: {err}")
}

pub(super) fn metaeditor_launched_msg() -> &'static str {
    "Editor de MetaQuotes Language iniciado."
}

pub(super) fn account_identity_masked() -> &'static str {
    "#•••• • ••••• (1:••)"
}

pub(super) fn account_identity(login: i64, company: &str, leverage: i64) -> String {
    format!("#{login} • {company} (1:{leverage})")
}

pub(super) fn account_bal_eq_masked() -> &'static str {
    "Bal •••• | Eq ••••"
}

pub(super) fn account_bal_eq(balance: f64, equity: f64, currency: &str) -> String {
    format!("Bal {balance:.2} | Eq {equity:.2} {currency}")
}

pub(super) fn account_pos_pending_trade(positions: usize, pending: usize, trade_allowed_word: &str) -> String {
    format!("Pos.: {positions} | Pendientes: {pending} | Trading: {trade_allowed_word}")
}

pub(super) fn trade_match_summary(matched: usize, non: usize) -> String {
    format!("Emparejadas: {matched} · Sin pareja: {non}")
}

pub(super) fn remove_from_watchlist_hover(sym: &str) -> String {
    format!("Quitar {sym} de la lista de seguimiento")
}

pub(super) fn remove_symbol_item(sym: &str) -> String {
    format!("Quitar {sym}")
}

pub(super) fn watchlist_row_hover(sym: &str, bid: &str, ask: &str) -> String {
    format!("{sym}  {bid} / {ask}")
}

#[allow(dead_code)]
pub(super) fn add_symbol_btn(sym: &str) -> String {
    format!("+ {sym}")
}

pub(super) fn alarm_hits_line(hits: u32, last_triggered: &str) -> String {
    format!("Activaciones: {hits} ({last_triggered})")
}

pub(super) fn daily_loss_breach_desc(current: f64, limit: f64) -> String {
    format!("límite de pérdida diaria alcanzado (${current:.2} / límite ${limit:.2})")
}

pub(super) fn daily_drawdown_breach_desc(current: f64, limit: f64) -> String {
    format!("límite de reducción diaria alcanzado (${current:.2} / límite ${limit:.2})")
}

pub(super) fn daily_loss_breach_desc_masked() -> &'static str {
    "límite de pérdida diaria alcanzado"
}

pub(super) fn daily_drawdown_breach_desc_masked() -> &'static str {
    "límite de reducción diaria alcanzado"
}

pub(super) fn cooldown_breach_desc(mins: i64) -> String {
    format!("pausa tras ganancia activa (quedan {mins} min)")
}

pub(super) fn guardian_block_reason_msg(joined_breaches: &str) -> String {
    format!("Guardian: {joined_breaches}")
}

pub(super) fn no_sl_warning_msg(ticket: u64) -> String {
    format!(
        "La posición #{ticket} no tiene Stop Loss: se cerrará automáticamente en ~60 s si no se establece uno."
    )
}

pub(super) fn closing_position_msg(ticket: u64, reason_txt: &str) -> String {
    format!("Cerrando la posición #{ticket}: {reason_txt}.")
}

pub(super) fn sl_reverted_msg(ticket: u64, sl: f64) -> String {
    format!(
        "Se aflojó o eliminó el Stop Loss de la posición #{ticket}: se restablece a ${sl:.5}."
    )
}

pub(super) fn realized_today_line(current: f64, limit: f64) -> String {
    let sign = if current < 0.0 { "-" } else { "" };
    let cur = current.abs();
    let lim = limit.abs();
    format!("Realizado hoy: {sign}${cur:.2}  (límite -${lim:.2})")
}

pub(super) fn floating_drawdown_line(current: f64, limit: f64) -> String {
    let sign = if current < 0.0 { "-" } else { "" };
    let cur = current.abs();
    let lim = limit.abs();
    format!("Reducción flotante diaria: {sign}${cur:.2}  (límite -${lim:.2})")
}

pub(super) fn realized_today_line_masked() -> &'static str {
    "Realizado hoy: ••••  (límite ••••)"
}

pub(super) fn floating_drawdown_line_masked() -> &'static str {
    "Reducción flotante diaria: ••••  (límite ••••)"
}

pub(super) fn cooldown_active_line(mins: u64, secs: u64) -> String {
    format!("Pausa activa, quedan {mins} min {secs} s")
}

pub(super) fn no_sl_countdown_line(ticket: u64, remaining: u64) -> String {
    format!("  #{ticket}: sin SL, se cierra en {remaining} s")
}

pub(super) fn trades_tab_label(count: usize) -> String {
    format!("Operaciones ({count})")
}

pub(super) fn mailbox_tab_label(count: usize) -> String {
    format!("Buzón ({count})")
}

pub(super) fn alerts_tab_label(count: usize) -> String {
    format!("Alertas ({count})")
}

pub(super) fn rate_col_header(currency: &str) -> String {
    format!("Cambio ({currency})")
}

pub(super) fn value_col_header(currency: &str) -> String {
    format!("Valor ({currency})")
}

pub(super) fn deals_tab_label(count: usize) -> String {
    format!("Transacciones ({count})")
}

pub(super) fn orders_tab_label(count: usize) -> String {
    format!("Órdenes ({count})")
}

#[allow(dead_code)]
pub(super) fn news_error_line(err: &str) -> String {
    format!("Error de noticias: {err}")
}

#[allow(dead_code)]
pub(super) fn calendar_error_line(err: &str) -> String {
    format!("Error del calendario: {err}")
}

pub(super) fn mail_from_line(from: &str, time: &str) -> String {
    format!("De: {from} • {time}")
}

#[cfg(test)]
pub(super) fn trades_account_summary_masked() -> &'static str {
    "Balance: ••••   Equidad: ••••   Margen: ••••   Margen libre: ••••   Nivel de margen: ••••   Beneficio: ••••"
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
        "Balance: {balance:.2} {currency}   Equidad: {equity:.2}   Margen: {margin:.2}   Margen libre: {free_margin:.2}   Nivel de margen: {margin_level}   Beneficio: {profit:+.2}"
    )
}

pub(super) fn history_totals_masked() -> &'static str {
    "Beneficio: ••••  Com.: ••••  Swap: ••••  Neto: ••••"
}

pub(super) fn history_totals(profit: f64, comm: f64, swap: f64) -> String {
    format!(
        "Beneficio: {profit:+.2}  Com.: {comm:.2}  Swap: {swap:.2}  Neto: {:+.2}",
        profit + comm + swap
    )
}

pub(super) fn alert_triggered_msg(
    symbol: &str,
    condition: &str,
    value: f64,
    bid: f64,
    ask: f64,
) -> String {
    format!("Alerta activada: {symbol} {condition} {value} (Bid {bid}, Ask {ask})")
}

pub(super) fn alert_triggered_mail_subject(symbol: &str) -> String {
    format!("Alerta de {symbol} activada")
}

pub(super) fn connected_account_msg(
    account: i64,
    broker: &str,
    trade_mode: &str,
    bridge_tag: &str,
) -> String {
    format!("Cuenta conectada #{account} ({broker} • {trade_mode}) [{bridge_tag}]")
}

pub(super) fn connected_account_mail_body(
    server: &str,
    currency: &str,
    leverage: i64,
    terminal_path: &str,
) -> String {
    format!(
        "Servidor: {server}\nDivisa: {currency}\nApalancamiento: 1:{leverage}\nTerminal: {terminal_path}"
    )
}

pub(super) fn order_result_msg(ticket: u64, comment: &str, retcode: u32, price: f64) -> String {
    format!("Orden #{ticket}: {comment} (retcode={retcode}, precio={price})")
}

pub(super) fn order_executed_subject(ticket: u64) -> String {
    format!("Orden ejecutada #{ticket}")
}

pub(super) fn order_rejected_subject(retcode: u32) -> String {
    format!("Orden rechazada ({retcode})")
}

pub(super) fn multi_log_tag(label: &str) -> String {
    format!("Multi • {label}")
}

pub(super) fn chart_layout_label(layout: crate::chart::ChartLayout) -> &'static str {
    use crate::chart::ChartLayout;
    match layout {
        ChartLayout::Single => "1 gráfico",
        ChartLayout::TwoColumns => "2 gráficos (lado a lado)",
        ChartLayout::TwoRows => "2 gráficos (apilados)",
        ChartLayout::Three => "3 gráficos (2+1)",
        ChartLayout::FourGrid => "4 gráficos (2x2)",
        ChartLayout::Five => "5 gráficos (3+2)",
        ChartLayout::SixGrid => "6 gráficos (2x3)",
        ChartLayout::Seven => "7 gráficos (4+3)",
        ChartLayout::EightGrid => "8 gráficos (2x4)",
    }
}

pub(super) fn chart_layout_short_label(layout: crate::chart::ChartLayout) -> &'static str {
    use crate::chart::ChartLayout;
    match layout {
        ChartLayout::Single => "1",
        ChartLayout::TwoColumns => "2 col.",
        ChartLayout::TwoRows => "2 filas",
        ChartLayout::Three => "3",
        ChartLayout::FourGrid => "4 (2x2)",
        ChartLayout::Five => "5",
        ChartLayout::SixGrid => "6 (2x3)",
        ChartLayout::Seven => "7",
        ChartLayout::EightGrid => "8 (2x4)",
    }
}

pub(super) fn pause_alarm_label(price: &str) -> String {
    format!("Pausar alarma ({price})")
}

pub(super) fn arm_alarm_label(price: &str) -> String {
    format!("Activar alarma ({price})")
}

pub(super) fn delete_alarm_label(price: &str) -> String {
    format!("Eliminar alarma ({price})")
}

pub(super) fn add_alarm_at_label(price: &str) -> String {
    format!("Añadir alarma en {price}")
}

pub(super) fn drawing_tool_label(tool: crate::drawings::DrawingTool) -> &'static str {
    use crate::drawings::DrawingTool;
    match tool {
        DrawingTool::ExtendedLine => "Línea extendida",
        DrawingTool::HorizontalRay => "Rayo horizontal",
        DrawingTool::CrossLine => "Línea en cruz",
        DrawingTool::FibExtension => "Extensión de Fibonacci",
        DrawingTool::PriceRange => "Rango de precios",
        DrawingTool::Ellipse => "Elipse",
        DrawingTool::Triangle => "Triángulo",
        DrawingTool::ArrowLine => "Flecha",
        DrawingTool::TextNote => "Nota de texto",
        DrawingTool::Cursor => "Cruz / Seleccionar (Esc)",
        DrawingTool::TrendLine => "Línea de tendencia",
        DrawingTool::Ray => "Rayo",
        DrawingTool::HorizontalLine => "Línea horizontal",
        DrawingTool::VerticalLine => "Línea vertical",
        DrawingTool::Channel => "Canal paralelo",
        DrawingTool::FibRetracement => "Retroceso de Fibonacci",
        DrawingTool::Rectangle => "Zona rectangular",
        DrawingTool::Brush => "Pincel",
        DrawingTool::Measure => "Medir / Regla",
        DrawingTool::LongSetup => "Setup en largo",
        DrawingTool::ShortSetup => "Setup en corto",
        DrawingTool::Highlighter => "Resaltador",
        DrawingTool::Callout => "Globo de texto",
    }
}

pub(super) fn drawing_group_name(group: usize) -> &'static str {
    let names = ["Líneas", "Fibonacci", "Formas", "Pinceles", "Texto", "Pronóstico y medición"];
    names[group]
}

pub(super) fn drawing_note_default() -> &'static str {
    "Texto"
}

pub(super) fn drawing_lock_tool_hover() -> &'static str {
    "Permanecer en modo dibujo (bloquear herramienta)"
}

pub(super) fn drawing_toggle_all_hover(currently_shown: bool) -> &'static str {
    match currently_shown {
        true => "Ocultar todos los dibujos",
        false => "Mostrar todos los dibujos",
    }
}

pub(super) fn drawing_remove_selected_hover() -> &'static str {
    "Eliminar el dibujo seleccionado (Del)"
}

pub(super) fn drawing_remove_all_hover(count: usize) -> String {
    format!("Eliminar todos los dibujos ({count})")
}

pub(super) fn drawing_magnifier_hover(currently_on: bool) -> &'static str {
    match currently_on {
        true => "Ocultar lupa",
        false => "Mostrar lupa (detalle de temporalidad inferior junto al cursor)",
    }
}

pub(super) fn drawing_magnet_hover(currently_on: bool) -> &'static str {
    match currently_on {
        true => "Modo imán: ACTIVADO (ajuste a OHLC — mantenga Ctrl para desactivar)",
        false => "Modo imán: DESACTIVADO (mantenga Ctrl para ajustar al OHLC de la vela)",
    }
}

pub(super) fn transparency_hover(currently_on: bool) -> &'static str {
    match currently_on {
        true => "Transparencia: ACTIVADA (clic derecho para opciones)",
        false => "Transparencia: DESACTIVADA (clic derecho para opciones)",
    }
}

pub(super) fn transparency_menu_labels() -> [&'static str; 3] {
    ["Transparencia (siempre visible)", "Opacidad", "Clic a través (Ctrl+Shift+F12)"]
}

#[allow(dead_code)]
pub(super) fn chart_search_ticker_hint() -> &'static str {
    "Buscar símbolo..."
}

pub(super) fn chart_add_alarm_hint() -> &'static str {
    "Añadir alarma"
}

pub(super) fn chart_set_stop_tag(is_tp: bool) -> &'static str {
    match is_tp {
        true => "FIJAR TP",
        false => "FIJAR SL",
    }
}

pub(super) fn chart_loading_history_badge() -> &'static str {
    "[Cargando historial...]"
}

pub(super) fn chart_close_section_hover() -> &'static str {
    "Cerrar sección del gráfico"
}

pub(super) fn quick_order_open_hover() -> &'static str {
    "Orden rápida"
}

pub(super) fn quick_order_close_hover() -> &'static str {
    "Contraer orden rápida"
}

pub(super) fn quick_order_lots_hover() -> &'static str {
    "Tamaño del lote (arrastre o escriba)"
}

pub(super) fn quick_order_sell() -> &'static str {
    "VENDER"
}

pub(super) fn quick_order_buy() -> &'static str {
    "COMPRAR"
}

pub(super) fn chart_retry_load_btn() -> &'static str {
    "Reintentar carga"
}

pub(super) fn chart_waiting_for_candles(symbol: &str, timeframe: &str) -> String {
    format!(
        "Esperando velas de {symbol} ({timeframe})...\nAsegúrese de que MetaTrader 5 esté en ejecución."
    )
}

pub(super) fn chart_timed_out_loading(symbol: &str, timeframe: &str) -> String {
    format!(
        "Se agotó el tiempo al cargar las velas de {symbol} ({timeframe}).\nHaga clic en Reintentar carga o revise MetaTrader 5."
    )
}

pub(super) fn chart_auto_pill_label() -> &'static str {
    "AUTO"
}

pub(super) fn chart_market_closed_label() -> &'static str {
    "Cerrado"
}

pub(super) fn chart_magnifier_loading(timeframe: &str) -> String {
    format!("Cargando {timeframe}...")
}

pub(super) fn chart_magnifier_no_data(timeframe: &str) -> String {
    format!("Sin datos de {timeframe}")
}

pub(super) fn broadcast_lot_mode_label(same_lot: bool) -> &'static str {
    match same_lot {
        true => "Mismo lote en todas",
        false => "Equidad proporcional",
    }
}
