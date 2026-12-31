//! Portuguese (Brazilian) translations, following the MetaTrader 5 pt-BR localisation.

use super::*;

const AGENDA: AgendaStrings = AgendaStrings {
    months: [
        "Janeiro", "Fevereiro", "Março", "Abril", "Maio", "Junho", "Julho", "Agosto", "Setembro",
        "Outubro", "Novembro", "Dezembro",
    ],
    weekdays: ["Seg", "Ter", "Qua", "Qui", "Sex", "Sáb", "Dom"],
    prev_month: "Mês anterior",
    next_month: "Próximo mês",
    today: "Hoje",
    load_failed: "Falha ao carregar o histórico, nova tentativa em breve",
    net_pnl: "L/P LÍQUIDO MENSAL",
    total_win: "LUCRO BRUTO",
    total_loss: "PREJUÍZO BRUTO",
    trading_days: "dias de negociação",
    trades: "negociações",
    win_days: "Dias de ganho",
    loss_days: "Dias de perda",
    no_trades: "Sem negociações neste dia",
    realized: "Realizado",
    floating: "Flutuante",
    return_label: "Retorno",
    performance: "DESEMPENHO",
    win_rate: "Taxa de acerto",
    wins: "Ganhos",
    losses: "Perdas",
    breakeven: "No zero a zero",
    profit_factor: "Fator de lucro",
    expectancy: "Expectativa",
    risk_reward: "Risco / retorno",
    avg_win: "Ganho médio",
    avg_loss: "Perda média",
    best_trade: "Melhor negociação",
    worst_trade: "Pior negociação",
    max_drawdown: "Drawdown máximo",
    sharpe: "Índice de Sharpe",
    tip_profit_factor: "Lucro bruto / prejuízo bruto",
    tip_expectancy: "L/P líquido (com comissão e swap) por negociação encerrada",
    tip_risk_reward: "Ganho médio / perda média",
    tip_max_drawdown: "Maior queda a partir de um pico do L/P realizado neste mês",
    tip_sharpe: "L/P diário nos dias de negociação, anualizado (√252), taxa livre de risco 0",
};

const NEWS: NewsStrings = NewsStrings {
    refresh: "Atualizar",
    loading: "Carregando notícias...",
    updated: "Atualizado",
    failed: "Falha ao carregar notícias",
    high: "Alto",
    medium: "Médio",
    low: "Baixo",
    symbol_only: "Só o símbolo do gráfico",
    show_past: "Mostrar notícias passadas",
    search: "Moeda ou evento...",
    show_on_chart: "Mostrar notícias no gráfico",
    sound_alert: "Som 5min antes de alto impacto",
    no_events: "Nenhum evento correspondente",
    countdown: "em {}",
    actual: "Atual",
    forecast: "Prev",
    previous: "Ant",
};

const TAGS: LogTagStrings = LogTagStrings {
    guardian: "Guardian",
    bridge: "Ponte",
    mt5_ipc: "MT5 IPC",
    system: "Sistema",
    tools: "Ferramentas",
    alert: "Alerta",
    trade: "Negociação",
    worker: "Segundo plano",
};

const MENU: MenuStrings = MenuStrings {
    file: "Arquivo",
    file_new_chart: "Novo Gráfico",
    file_more_symbols: "Mais Símbolos",
    file_open_deleted: "Abrir Excluído",
    file_no_closed_charts: "Nenhum gráfico fechado",
    file_profiles: "Perfis",
    file_default: "Padrão",
    file_save_as: "Salvar Como...",
    file_remove: "Remover",
    file_close: "Fechar",
    file_save: "Salvar",
    file_save_as_picture: "Salvar Como Imagem...",
    file_open_data_folder: "Abrir Pasta de Dados",
    file_print_setup: "Configurar Impressão...",
    file_print_preview: "Visualizar Impressão",
    file_print: "Imprimir...",
    file_switch_primary_account: "Trocar Conta Principal",
    file_auto_mt5_terminal: "Terminal MT5 Automático",
    file_login_to_trade_account: "Conectar à Conta de Negociação...",
    file_exit: "Sair",

    view: "Exibir",
    view_theme: "Tema",
    view_dark_theme: "Tema Escuro",
    view_light_theme: "Tema Claro",
    view_languages: "Idiomas",
    view_toolbars: "Barras de Ferramentas",
    view_standard_timeframes: "Padrão / Tempos Gráficos",
    view_line_studies: "Estudos de Linha (Ferramentas de Desenho)",
    view_status_bar: "Barra de Status",
    view_charts_bar: "Barra de Gráficos",
    view_symbols: "Símbolos",
    view_depth_of_market: "Profundidade do Mercado",
    view_market_watch: "Observação do Mercado",
    view_multi_account_pipes: "Pipes Multiconta",
    view_data_window: "Janela de Dados",
    view_navigator: "Navegador",
    view_toolbox: "Caixa de Ferramentas",
    view_strategy_tester: "Testador de Estratégia",
    view_full_screen: "Tela Cheia",

    insert: "Inserir",
    insert_indicators: "Indicadores",
    insert_trend: "Tendência",
    insert_ma_ema20: "Média Móvel (EMA 20)",
    insert_ma_ema50: "Média Móvel (EMA 50)",
    insert_bollinger_bands: "Bandas de Bollinger",
    insert_ichimoku: "Ichimoku Kinko Hyo",
    insert_parabolic_sar: "SAR Parabólico",
    insert_oscillators: "Osciladores",
    insert_rsi: "Índice de Força Relativa (RSI)",
    insert_macd: "MACD",
    insert_stochastic: "Oscilador Estocástico",
    insert_cci: "Índice de Canal de Commodities (CCI)",
    insert_volumes: "Volumes",
    insert_volumes_histogram: "Volumes (Histograma)",
    insert_accum_dist: "Acumulação/Distribuição",
    insert_money_flow_index: "Índice de Fluxo de Dinheiro",
    insert_bill_williams: "Bill Williams",
    insert_alligator: "Alligator",
    insert_awesome_oscillator: "Awesome Oscillator",
    insert_fractals: "Fractais",
    insert_custom: "Personalizado",
    insert_no_custom_indicators: "Nenhum indicador personalizado carregado",
    insert_objects: "Objetos",
    insert_lines: "Linhas",
    insert_vertical_line: "Linha Vertical",
    insert_horizontal_line: "Linha Horizontal",
    insert_trendline: "Linha de Tendência",
    insert_ray: "Raio",
    insert_channels: "Canais",
    insert_equidistant_channel: "Canal Equidistante",
    insert_linear_regression_channel: "Canal de Regressão Linear",
    insert_gann: "Gann",
    insert_gann_line: "Linha de Gann",
    insert_gann_fan: "Leque de Gann",
    insert_gann_grid: "Grade de Gann",
    insert_fibonacci: "Fibonacci",
    insert_fib_retracement: "Retração de Fibonacci",
    insert_fib_expansion: "Expansão de Fibonacci",
    insert_shapes: "Formas",
    insert_rectangle: "Retângulo",
    insert_triangle: "Triângulo",
    insert_ellipse: "Elipse",
    insert_arrows: "Setas",
    insert_arrow_up: "Seta para Cima",
    insert_arrow_down: "Seta para Baixo",
    insert_check_sign: "Sinal de Verificação",
    insert_experts: "Experts",
    insert_run_inside_mt5: "Executar no terminal MT5",
    insert_scripts: "Scripts",

    charts: "Gráficos",
    charts_indicator_list: "Lista de Indicadores",
    charts_ema20: "EMA 20",
    charts_ema50: "EMA 50",
    charts_volumes: "Volumes",
    charts_object_list: "Lista de Objetos",
    charts_delete_all_objects: "Excluir Todos os Objetos",
    charts_bar_chart: "Gráfico de Barras",
    charts_candlesticks: "Candlesticks",
    charts_line_chart: "Gráfico de Linha",
    charts_renko_chart: "Renko",
    charts_timeframes: "Tempos Gráficos",
    charts_m45_synthetic: "45m (Sintético)",
    charts_templates: "Modelos",
    charts_save_template: "Salvar Modelo...",
    charts_load_template: "Carregar Modelo...",
    charts_remove_template: "Remover Modelo",
    charts_grid: "Grade",
    charts_auto_scroll: "Rolagem Automática",
    charts_chart_shift: "Deslocamento do Gráfico",
    charts_trade_levels: "Níveis de Negociação (Entrada / SL / TP)",
    charts_zoom_in: "Aproximar",
    charts_zoom_out: "Afastar",
    charts_reset_view: "Redefinir Escala / Visão",
    charts_step_by_step: "Passo a Passo",
    charts_refresh: "Atualizar",
    charts_properties: "Propriedades...",

    tools: "Ferramentas",
    tools_new_order: "Nova Ordem",
    tools_global_variables: "Variáveis Globais",
    tools_metaquotes_editor: "Editor da MetaQuotes Language",
    tools_task_manager: "Gerenciador de Tarefas",
    tools_settings: "Configurações...",

    window: "Janela",
    window_chart_layout: "Layout de Gráficos (1-8)",
    window_show_all_panels: "Mostrar Todos os Painéis",
    window_focus_chart_only: "Modo Foco no Gráfico (Ocultar Barras Laterais)",

    help: "Ajuda",
    help_topics: "Tópicos da Ajuda",
    help_video_guides: "Guias em Vídeo",
    help_mql5_docs: "Documentação MQL5",
    help_mql5_community: "Comunidade MQL5",
    help_check_updates: "Verificar Atualizações",
    help_about: "Sobre...",

    titlebar_close: "Fechar",
    titlebar_restore: "Restaurar",
    titlebar_maximize: "Maximizar",
    titlebar_minimize: "Minimizar",
};

const SHELL: ShellStrings = ShellStrings {
    toolbar_news: "Notícias",
    toolbar_orders: "Ordens",
    toolbar_charts_label: "Gráficos:",
    toolbar_layout_hover: "Dividir a tela de gráficos em 1-8 seções independentes",
    tf_bar_hover: "Clique com o botão direito para personalizar os tempos gráficos",
    tf_bar_title: "Tempos gráficos da barra superior",
    tf_bar_add: "Adicionar",
    tf_bar_add_hint: "3m, 2h, 2d",
    tf_bar_normal: "Normal (fileira de botões)",
    tf_bar_small: "Pequeno (lista suspensa)",

    rail_watchlist_hover: "Lista de observação (Ctrl+M)",
    rail_drawings_hover: "Desenhos",
    rail_indicators_hover: "Indicadores",
    rail_alarms_hover: "Alarmes / Alertas de Preço",
    rail_accounts_hover: "Pipes MT5 Multiconta (Negociação Simultânea)",
    rail_guardian_hover: "Guardian (Proteção contra Perdas da Conta)",
    rail_agenda_hover: "Agenda (Calendário de L/P Diário)",
    drawer_agenda_title: "AGENDA",
    rail_news_hover: "Notícias (Calendário Econômico)",
    drawer_news_title: "NOTÍCIAS",

    drawer_watchlist_title: "OBSERVAÇÃO",
    drawer_drawings_title: "DESENHOS",
    drawer_indicators_title: "INDICADORES",
    drawer_alarms_title: "ALARMES",
    drawer_accounts_title: "MULTICONTAS",
    drawer_guardian_title: "GUARDIAN",
    drawer_collapse_hover: "Recolher painel",

    status_mt5_connected: "MT5 Conectado",
    status_waiting_for_mt5: "Aguardando IPC do MetaTrader 5...",
    status_balance_masked: "Saldo: ••••   Capital Líquido: ••••   Margem: ••••   Margem Livre: ••••   Nível de Margem: ••••",
    status_pl_masked: "L/P: ••••",

    toolbox_btn_close_label: "Ferramentas",
    toolbox_btn_close_hover: "Fechar Caixa de Ferramentas (Ctrl+T)",
    toolbox_btn_open_label: "Ferramentas",
    toolbox_btn_open_hover: "Abrir Caixa de Ferramentas (Ctrl+T)",
};

const SETTINGS: SettingsStrings = SettingsStrings {
    window_title: "Configurações",
    tab_general: "Geral",
    tab_theme: "Tema",
    tab_chart: "Gráfico",
    tab_workspace: "Área de Trabalho",
    tab_connection: "Conexão",
    theme_heading: "Tema",
    theme_dark_label: "Escuro",
    theme_light_label: "Claro",
    font_label: "Fonte:",
    font_default: "Padrão do egui",
    font_size_label: "Tamanho da Fonte:",
    language_heading: "Idioma",
    timezone_heading: "Fuso Horário",
    timezone_auto: "Automático (fuso do PC)",
    timezone_select_label: "Fuso horário:",
    chart_indicators_heading: "Gráfico e Indicadores",
    style_label: "Estilo:",
    style_bars: "Barras",
    style_candles: "Candles",
    style_line: "Linha",
    style_renko: "Renko",
    renko_brick_size_label: "Tamanho do Tijolo Renko:",
    renko_brick_size_hover: "Tamanho de preço fixo por tijolo Renko. Use 0 para dimensionamento automático baseado em ATR.",
    renko_auto_hint: "(0 = Auto)",
    show_grid: "Mostrar Grade",
    show_volume: "Mostrar Volume",
    show_trade_lines: "Mostrar Linhas de Ordens / Posições",
    show_bid_ask_lines: "Mostrar Linhas de Preço Bid / Ask",
    hide_mt5_windows: "Ocultar Janelas do MT5 da Barra de Tarefas",
    show_chart_ohlc: "Mostrar OHLCV no Cabeçalho do Gráfico",
    show_chart_bid_ask: "Mostrar Bid/Ask/Spread no Cabeçalho do Gráfico",
    chart_hover_mode: "Modo de Foco por Cursor (Expandir ao Passar)",
    chart_hover_mode_hover: "Em layouts com vários gráficos, passar o cursor sobre eles destaca e expande o gráfico ativo.",
    chart_hover_style_hover: "Clássico: expande o gráfico sob o cursor enquanto os vizinhos se ajustam. Pop-up: exibe o gráfico sob o cursor flutuando maior, sem encolher os demais.",
    hover_style_classic: "Clássico",
    hover_style_popup: "Pop-up",
    chart_hover_deadzone_label: "Zona morta entre gráficos:",
    chart_hover_deadzone_hover: "Pixels extras que o cursor precisa ultrapassar além da borda de um gráfico antes de o foco passar ao gráfico vizinho.",
    auto_scroll: "Rolagem Automática",
    chart_shift: "Deslocamento do Gráfico",
    workspace_panels_heading: "Painéis da Área de Trabalho",
    chart_tabs_heading: "Abas de gráficos",
    tab_size_label: "Tamanho",
    top_toolbar: "Barra de Ferramentas Superior",
    left_drawing_toolbar: "Barra de Desenho à Esquerda",
    bottom_status_bar: "Barra de Status Inferior",
    bottom_toolbox: "Caixa de Ferramentas Inferior",
    wide_mode: "Modo Amplo",
    wide_mode_hover: "Oculta as barras selecionadas abaixo para ampliar o espaço do gráfico; ao aproximar o cursor da borda, elas ainda aparecem sobrepostas.",
    wide_mode_hide_top: "Superior",
    wide_mode_hide_left: "Esquerda",
    wide_mode_hide_right: "Direita",
    bridge_engine_heading: "Mecanismo de Ponte MT5",
    privacy_heading: "Privacidade",
    hide_sensitive_info: "Ocultar Informações Sensíveis",
    hide_sensitive_info_hover: "Oculta saldos, capital líquido, margem, IDs/servidores de conta, lucros e volumes de ordens/posições nos menus, na caixa de ferramentas e nos gráficos.",
    restricted_mode: "Modo Restrito (somente gráficos)",
    restricted_mode_hover: "Quando ativado, abrir, enviar, modificar e fechar ordens/posições (boleta de ordens, Ordem Rápida, Setup de Negociação, caixa de ferramentas, linhas do gráfico, Copy Trader) fica bloqueado. Desative para negociar.",
    restricted_warning: "Você está no Modo Restrito (somente gráficos). Desative o Modo Restrito nas Configurações para enviar ou fechar ordens.",
    restricted_open_settings: "Abrir Configurações",
    restricted_disclaimer_title: "Termo de Responsabilidade e Aviso de Risco",
    restricted_disclaimer_body: "Ao desativar o Modo Restrito, você habilita o envio, a modificação e o fechamento de ordens reais, a Ordem Rápida, o Setup de Negociação, as linhas de ordens no gráfico, o Guardian e a execução do Copy Trader.\n\nO Advanced Meta UI é fornecido \"NO ESTADO EM QUE SE ENCONTRA\", sem qualquer garantia. Negociar instrumentos financeiros envolve alto risco, e podem ocorrer falhas de software ou de conectividade. Os autores e colaboradores não assumem qualquer responsabilidade por perdas financeiras, erros de execução ou danos resultantes do uso deste software.\n\nVocê aceita total responsabilidade e deseja desativar o Modo Restrito?",
    restricted_disclaimer_accept: "Aceitar e Desativar o Modo Restrito",
    restricted_disclaimer_decline: "Cancelar (Manter Modo Restrito)",
    algo_trading_title: "Algotrading Desativado no MT5",
    algo_trading_warning: "O MetaTrader 5 rejeitou a ordem porque o Algotrading (negociação automatizada) está desativado.\n\nAbra o terminal MetaTrader 5 e clique em \"Algotrading\" na barra de ferramentas superior (ou pressione Ctrl+E) até ficar verde e tente novamente.",
    algo_trading_ok: "OK",
};

const ABOUT: AboutStrings = AboutStrings {
    window_title: "Sobre o Advanced Meta UI",
    heading_version: "Advanced Meta UI v0.1.0",
    subtitle: "Área de trabalho desktop nativa em Rust (eframe/egui) para MetaTrader 5",
    bullet_ipc: "• IPC nativo em Rust via Named Pipe com o MetaTrader 5, com fallback automático para Python",
    bullet_m45: "• Tempo gráfico sintético de 45m agregado de forma limpa a partir de barras de 15m",
    bullet_sltp_drag: "• Arraste interativo das linhas SL / TP e criação de stop a partir da entrada",
    broker_line_masked: "Corretora: ••••• | Conta #•••• | •••••",
};

const WELCOME: WelcomeStrings = WelcomeStrings {
    changelog_title_prefix: "Novidades",
    continue_btn: "Continuar",
    donation_title: "Apoie o Advanced Meta UI",
    donation_message: "Obrigado por usar o Advanced Meta UI! Se este software é útil para você e deseja apoiar a continuidade do desenvolvimento e das melhorias, doações em USDT são muito bem-vindas:",
    donation_network_note: "Certifique-se de selecionar a rede correspondente antes de enviar.",
    copy_btn: "Copiar",
    copied_btn: "Copiado!",
    qr_btn: "QR",
    qr_hide_btn: "Ocultar QR",
    back_btn: "Voltar",
    close_btn: "Fechar",
    added_heading: "Adicionado",
    changed_heading: "Alterado",
    fixed_heading: "Corrigido",
    added_items: &[
        "Osciladores RSI e MACD: RSI e MACD (12, 26, 9) em subpainéis redimensionáveis acima da barra de tempo, com períodos, cores e espessuras personalizáveis.",
        "Suporte a Vários Idiomas: 8 novos idiomas, detecção automática do idioma do Windows na primeira execução e filtro e troca automática de fonte por idioma.",
        "Benchmark Gráfico e Aba Desempenho: wgpu (DirectX 12 / Vulkan) junto ao OpenGL com teste único, nova aba Configurações -> Desempenho e opção de cálculo dinâmico de indicadores.",
        "Verificador de Atualizações: verificação da data de lançamento no GitHub Releases ao iniciar e botão Verificar Atualizações no painel de Informações.",
        "Fuso Horário e Sessões FX: deslocamento UTC automático ou manual nas Configurações e marcas de hora na linha das sessões FX acima das Notícias.",
        "Ações no Gráfico e Fechamento Parcial: SL/TP ao passar o mouse, fechar/cancelar com clique direito ou do meio nas linhas e Fechamento Parcial nas operações da Caixa de Ferramentas com cópia multiconta.",
    ],
    changed_items: &[
        "Configuração Dividida: workspace.json foi separado em workspace.json, drawings.json, accounts.json e guardian.json.",
        "Alarmes, Barra e Trilho Direito: alarmes padronizados em \"Crosses\" com botões Ativo/Passivo, Volume movido para Indicadores e Notícias para a barra superior, aba Calendário removida, Multicontas e Guardian entre Informações e Configurações.",
        "Barra Superior em Janela: os tempos gráficos viram uma lista suspensa, a barra não cobre mais os controles da janela e permite arrastá-la por qualquer ponto.",
        "Padrões do Modo Restrito: Multicontas e Guardian agora ficam desligados por padrão quando o Modo Restrito está desativado.",
    ],
    fixed_items: &[
        "Desempenho de CPU e Renderização: removida a serialização ociosa de drawings.json, repinturas em segundo plano limitadas, cache de indicadores e simplificação de linhas, e corrigido o loop de recarga de velas com mercado fechado.",
        "Histórico de Velas e Estabilidade: tempo limite nas chamadas ao pipe do MT5, cache com pré-carregamento de 2.000 velas e sem desconexões ao trocar de aba ou com símbolos indisponíveis.",
        "Ferramenta Setup, Caixa de Ferramentas e Osciladores: o modo Auto na última vela usa ordem a mercado; corrigidos o cursor das abas, a sincronização do fechamento parcial multiconta e os limites do rótulo de hora da mira.",
    ],
};

const ORDER_TICKET: OrderTicketStrings = OrderTicketStrings {
    volume_lots: "Volume (Lotes)",
    limit_stop_price: "Preço Limit / Stop",
    entry_price_hint: "Preço de entrada",
    stop_loss: "Stop Loss",
    take_profit: "Take Profit",
    optional_hint: "Opcional",
    primary_account_label: "Conta Principal:",
    primary_account_hover: "A conta principal executa ordens individuais (com a Transmissão desativada) e fornece o Capital de Referência no modo Proporcional ao Capital.",
    lot_label: "Lote:",
    sync_sltp_close: "Sincronizar SL/TP e Fechamento entre contas vinculadas",
    primary_btn: "Principal",
    set_primary_btn: "Tornar Principal",
    sell_label: "VENDER",
    buy_label: "COMPRAR",
    need_login_hint: "Abra o MetaTrader 5 e faça login para enviar ordens.",
};

const ACCOUNTS: AccountsStrings = AccountsStrings {
    auto_mt5_terminal: "Terminal MT5 Automático",
    scan_pipes_btn: "Buscar Pipes",
    new_order_btn: "Nova Ordem (F9)",
    primary_account_heading: "Conta Principal",
    primary_account_hint: "Cotações do gráfico, ordens individuais e referência do Capital Proporcional.",
    broadcast_checkbox: "Transmitir Novas Ordens a Todas as Marcadas",
    sync_sltp_checkbox: "Sincronizar SL/TP e Fechamento nas Vinculadas",
    auto_copy_checkbox: "Copiar Negociações (Principal -> Ativadas)",
    copy_switch_label: "Multicontas (chave geral)",
    copy_active: "ATIVO",
    copy_inactive: "INATIVO",
    lot_mode_label: "Modo de Lote:",
    bridge_label: "Ponte:",
    no_terminals_hint: "Nenhum terminal MT5 encontrado ainda.",
    offline_badge: "Offline",
    set_as_primary_radio: "Definir como Principal",
    trade_enabled: "Ativada",
    trade_disabled: "Desativada",
    tm_heading: "Sistema de Correspondência",
    tm_src_tag: "Tag",
    tm_src_ticket: "Por Ticket",
    tm_non_matching: "Sem par",
    tm_blocked: "Ticket sem correspondência — sincronização de SL/TP bloqueada",
    tm_match_btn: "Vincular",
    tm_unmatch_btn: "Desvincular",
    tm_pick_primary: "Ticket principal…",
    tm_pick_target: "Ticket da conta…",
    tm_no_primary: "Sem posições na conta principal.",
    create_account_hint: "Pasta da nova conta (ex.: Account 2)",
    create_account_btn: "Criar Conta MT5",
    lock_account_order: "Travar ordem das contas",
};

const WATCHLIST: WatchlistStrings = WatchlistStrings {
    filter_hint: "Filtrar símbolos...",
    add_hint: "Adicionar (ex.: US30)",
    empty_hint: "Lista vazia. Adicione um símbolo acima.",
    market_watch_matches: "Resultados na Observação do Mercado:",
    col_symbol: "Símbolo",
    col_bid: "Bid",
    col_ask: "Ask",
    col_spread: "Spread",
    col_change: "Var %",
};

const ALARMS: AlarmsStrings = AlarmsStrings {
    price_value_hint: "Preço / Valor",
    now_btn: "Agora",
    now_hover: "Preencher com a cotação atual",
    note_hint: "Nota (opcional)",
    create_alarm_btn: "+ Criar Alarme",
    sound_on: "Som: Ligado",
    sound_muted: "Som: Mudo",
    sound_toggle_hover: "Ligar/desligar o som de notificação dos alarmes",
    test_sound_btn: "Testar Som",
    test_sound_hover: "Tocar o som do alarme",
    hide_triggered: "Ocultar do gráfico o alarme já disparado",
    show_line: "Desenhar a linha do alarme no gráfico",
    line_style: "Estilo da linha",
    line_width: "Espessura da linha",
    line_color: "Cor personalizada",
    theme_default: "Padrão do tema",
    no_alarms_hint: "Nenhum alarme configurado.",
    delete_alarm_hover: "Excluir alarme",
    armed_label: "Ativo",
    paused_label: "Passivo",
};

const GUARDIAN: GuardianStrings = GuardianStrings {
    enable_guardian: "Ativar Guardian",
    mode_label: "Modo:",
    mode_warning: "Aviso",
    mode_warning_hover: "Mostra a violação, mas não interrompe a negociação",
    mode_block: "Bloquear",
    mode_block_hover: "Recusa o envio de novas ordens enquanto houver violação",
    disabled_hint: "O Guardian está desativado.",
    all_clear: "Tudo certo",
    blocked_heading: "Bloqueado:",
    warning_heading: "Aviso:",
    daily_loss_heading: "Limite de Perda Diária",
    enabled_checkbox: "Ativado",
    percent_label: "%",
    dollar_label: "$",
    daily_drawdown_heading: "Drawdown Flutuante Diário",
    cooldown_heading: "Pausa Após Ganho",
    minutes_label: "Minutos:",
    require_sl_heading: "Exigir Stop Loss",
    require_sl_hint: "Somente no modo Bloquear: qualquer posição aberta sem SL é fechada ~60s após ser detectada, com um aviso registrado antes.",
    protect_sl_heading: "Proteger Stop Loss",
    protect_sl_hint: "Somente no modo Bloquear: se o SL de uma posição existente for afrouxado ou removido, o Guardian o restaura para o último valor aprovado.",
    close_reason_breach: "um limite de perda/drawdown diário foi violado",
    close_reason_no_sl: "não recebeu stop loss dentro do período de tolerância",
    tray_show: "Mostrar",
    tray_exit: "Sair",
    tray_tooltip: "Advanced Meta UI (Guardian ativo)",
    minimized_to_tray_log: "O Guardian está ativo: minimizado para a bandeja em vez de fechar. Use Sair no ícone da bandeja para encerrar.",
};

const TOOLBOX: ToolboxStrings = ToolboxStrings {
    tab_trades: "Negociação",
    tab_exposure: "Exposição",
    tab_history: "Histórico",
    tab_news: "Notícias",
    tab_mailbox: "Caixa de Correio",
    tab_calendar: "Calendário",
    tab_alerts: "Alertas",
    tab_articles: "Artigos",
    tab_codebase: "Code Base",
    tab_experts: "Experts",
    tab_journal: "Diário",

    expand_panel_hover: "Expandir Painel Inferior",
    minimize_panel_hover: "Minimizar Painel Inferior",
    close_panel_hover: "Fechar Painel Inferior (Ctrl+T)",

    btn_save: "Salvar",
    btn_cancel: "Cancelar",
    btn_edit: "Editar",
    btn_close: "Fechar",
    btn_partial_close: "Parcial",
    btn_delete: "Excluir",
    pending_label: "Pendente",

    col_ticket: "Ticket",
    col_symbol: "Símbolo",
    col_type: "Tipo",
    col_lots: "Lotes",
    col_open_price: "Abert./Preço",
    col_current: "Atual",
    col_sl: "SL",
    col_tp: "TP",
    col_swap: "Swap",
    col_profit: "Lucro",
    col_actions: "Ações",
    trades_empty: "Sem posições abertas ou ordens pendentes",

    col_asset: "Ativo",
    col_net_volume: "Volume Líquido",
    col_share_pct: "Participação (%)",
    exposure_empty: "Ainda não há dados de exposição.",

    today_label: "Hoje",
    loading_label: "Carregando...",
    refresh_btn: "Atualizar",
    col_time: "Horário",
    col_entry: "Entrada",
    col_price: "Preço",
    col_comm: "Com.",
    col_comment: "Comentário",
    deals_empty: "Sem transações encerradas neste período.",
    orders_empty: "Sem ordens no histórico deste período.",
    col_setup: "Criação",
    col_state: "Estado",

    news_feed_label: "Notícias do Mercado (RSS Forex do Investing.com)",
    fetching_label: "Buscando...",
    refresh_news_btn: "Atualizar Notícias",
    col_published: "Publicado",
    col_headline: "Manchete",
    col_source: "Fonte",
    news_empty: "Nenhuma notícia carregada ainda.",

    mailbox_label: "Notificações de Conta, Execução e Alertas",
    clear_mailbox_btn: "Limpar Caixa",
    inbox_empty: "A caixa de entrada está vazia.",

    currency_label: "Moeda:",
    refresh_calendar_btn: "Atualizar Calendário",
    col_date: "Data",
    col_currency: "Moeda",
    col_impact: "Impacto",
    col_event: "Evento",
    col_forecast: "Previsão",
    col_previous: "Anterior",
    calendar_empty: "Nenhum evento do calendário corresponde ao filtro.",

    create_alert_btn: "+ Criar Alerta",
    col_condition: "Condição",
    col_target: "Alvo",
    col_hits: "Disparos",
    col_last_triggered: "Último Disparo",
    col_note: "Nota",
    col_action: "Ação",
    alerts_empty: "Nenhum alerta de preço criado.",

    filter_label: "Filtro:",
    browse_articles_link: "Ver Todos os Artigos MQL5",
    col_category: "Categoria",
    col_title: "Título",
    col_summary: "Resumo",
    articles_empty: "Nenhum artigo corresponde ao filtro.",

    search_mql5_hint: "Buscar no MQL5 local...",
    rescan_mql5_btn: "Reler Pasta MQL5",
    codebase_link_label: "MQL5 CodeBase",
    col_name: "Nome",
    col_relative_path: "Caminho Relativo",
    col_size: "Tamanho",
    col_modified: "Modificado",
    codebase_empty: "Nenhum arquivo MQL5 local encontrado.",

    filter_logs_hint: "Filtrar registros...",
    refresh_logs_btn: "Atualizar Registros",
    col_message: "Mensagem",
    logs_empty: "Sem registros.",
    experts_log_title: "MT5 MQL5\\Logs (Experts)",
    journal_log_title: "Diário do MT5 e Eventos da Ponte",
};

const EVENTS: EventsStrings = EventsStrings {
    price_alert_mail_from: "Alerta de Preço",
    trade_execution_mail_subject: "Execução de Negociação",
};

const SETUP_MENU: SetupMenuStrings = SetupMenuStrings {
    new_order_f9: "Nova Ordem (F9)",
    reset_chart_view: "Redefinir Visão do Gráfico",
    refresh: "Atualizar",
    clear_drawings: "Limpar Desenhos",
    settings_ellipsis: "Configurações...",
    long_setup_label: "Setup de Compra",
    short_setup_label: "Setup de Venda",
    risk_label: "Risco:",
    entry_label: "Entrada:",
    sl_label: "SL:",
    tp_label: "TP:",
    split_entries_label: "Dividir entradas:",
    extra_tps_label: "TPs extras:",
    add_tp_btn: "+ Adicionar TP",
    place_orders_btn: "Enviar Ordem(ns)",
    delete_setup_btn: "Excluir Setup",
    fetching_symbol_info: "Obtendo dados do símbolo...",
    type_label: "Tipo:",
    lot: "Lote",
    lot_size_label: "Tamanho do Lote",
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
        title: "Busca de Símbolos",
        hint: "Digite um símbolo...",
        no_matches: "Nenhum símbolo encontrado",
        current: "ATUAL",
        navigate: "Navegar",
        switch: "Trocar",
        close: "Fechar",
    },
    timeframe_search: TimeframeSearchStrings {
        title: "Alterar Tempo Gráfico",
        unsupported: "não suportado",
        minute: ("minuto", "minutos"),
        hour: ("hora", "horas"),
        day: ("dia", "dias"),
        week: ("semana", "semanas"),
        month: ("mês", "meses"),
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
        "Saldo: {balance:.2} {currency}   Capital Líquido: {equity:.2}   Margem: {margin:.2}   Margem Livre: {free_margin:.2}   Nível de Margem: {margin_level}"
    )
}

pub(super) fn status_pl_line(profit: f64) -> String {
    let label = "L/P";
    if profit.abs() < 0.005 {
        format!("{label}: 0.00")
    } else {
        format!("{label}: {profit:+.2}")
    }
}

pub(super) fn settings_active_bridge_line(bridge_label: &str) -> String {
    format!("Ponte Principal Ativa: {bridge_label}")
}

pub(super) fn about_broker_line(broker: &str, account: i64, server: &str) -> String {
    format!("Corretora: {broker} | Conta #{account} | {server}")
}

pub(super) fn about_terminal_line(terminal_path: &str) -> String {
    format!("Terminal: {terminal_path}")
}

pub(super) fn order_title(symbol: &str) -> String {
    format!("Ordem — {symbol}")
}

pub(super) fn send_to_all_enabled_label(enabled_n: usize, connected_n: usize) -> String {
    format!("Enviar a Todas as Ativadas ({enabled_n}/{connected_n})")
}

pub(super) fn account_row_masked(label: &str) -> String {
    format!("{label} (#••••, Cap ••••)")
}

pub(super) fn account_row(label: &str, login: i64, equity: f64, currency: &str) -> String {
    format!("{label} (#{login}, Cap {equity:.0} {currency})")
}

pub(super) fn account_row_offline(label: &str) -> String {
    format!("{label} (Offline)")
}

pub(super) fn auto_terminal_with_label(label: &str) -> String {
    format!("Automático ({label})")
}

pub(super) fn active_terminal_label(label: &str) -> String {
    format!("{label} [Ativo]")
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
    format!("{label} (#•••• • Cap ••••)")
}

pub(super) fn terminal_detail_with_equity(label: &str, login: i64, equity: f64, currency: &str) -> String {
    format!("{label} (#{login} • Cap {equity:.0} {currency})")
}

pub(super) fn bridge_mode_switched_msg(mode_label: &str) -> String {
    format!("Modo de ponte MT5 alterado -> {mode_label}")
}

pub(super) fn switching_terminal_msg(target: &str) -> String {
    format!("Trocando o terminal para {target}")
}

pub(super) fn auto_label() -> &'static str {
    "Automático"
}

pub(super) fn open_data_folder_failed_msg(err: &str) -> String {
    format!("Falha ao abrir a pasta de dados: {err}")
}

pub(super) fn open_data_folder_opened_msg(path: &str) -> String {
    format!("Pasta de dados aberta: {path}")
}

pub(super) fn open_data_folder_opened_msg_masked() -> &'static str {
    "Pasta de dados aberta"
}

pub(super) fn metaeditor_not_found_msg() -> &'static str {
    "MetaEditor64.exe não encontrado no diretório de instalação do MT5."
}

pub(super) fn launch_metaeditor_failed_msg(err: &str) -> String {
    format!("Falha ao iniciar o MetaEditor: {err}")
}

pub(super) fn metaeditor_launched_msg() -> &'static str {
    "Editor da MetaQuotes Language iniciado."
}

pub(super) fn account_identity_masked() -> &'static str {
    "#•••• • ••••• (1:••)"
}

pub(super) fn account_identity(login: i64, company: &str, leverage: i64) -> String {
    format!("#{login} • {company} (1:{leverage})")
}

pub(super) fn account_bal_eq_masked() -> &'static str {
    "Saldo •••• | Cap ••••"
}

pub(super) fn account_bal_eq(balance: f64, equity: f64, currency: &str) -> String {
    format!("Saldo {balance:.2} | Cap {equity:.2} {currency}")
}

pub(super) fn account_pos_pending_trade(positions: usize, pending: usize, trade_allowed_word: &str) -> String {
    format!("Pos: {positions} | Pendentes: {pending} | Negociação: {trade_allowed_word}")
}

pub(super) fn trade_match_summary(matched: usize, non: usize) -> String {
    format!("Com par: {matched} · Sem par: {non}")
}

pub(super) fn remove_from_watchlist_hover(sym: &str) -> String {
    format!("Remover {sym} da lista de observação")
}

pub(super) fn remove_symbol_item(sym: &str) -> String {
    format!("Remover {sym}")
}

pub(super) fn watchlist_row_hover(sym: &str, bid: &str, ask: &str) -> String {
    format!("{sym}  {bid} / {ask}")
}

pub(super) fn add_symbol_btn(sym: &str) -> String {
    format!("+ {sym}")
}

pub(super) fn alarm_hits_line(hits: u32, last_triggered: &str) -> String {
    format!("Disparos: {hits} ({last_triggered})")
}

pub(super) fn daily_loss_breach_desc(current: f64, limit: f64) -> String {
    format!("limite de perda diária atingido (${current:.2} / limite de ${limit:.2})")
}

pub(super) fn daily_drawdown_breach_desc(current: f64, limit: f64) -> String {
    format!("limite de drawdown diário atingido (${current:.2} / limite de ${limit:.2})")
}

pub(super) fn daily_loss_breach_desc_masked() -> &'static str {
    "limite de perda diária atingido"
}

pub(super) fn daily_drawdown_breach_desc_masked() -> &'static str {
    "limite de drawdown diário atingido"
}

pub(super) fn cooldown_breach_desc(mins: i64) -> String {
    format!("pausa após ganho ativa (restam {mins}min)")
}

pub(super) fn guardian_block_reason_msg(joined_breaches: &str) -> String {
    format!("Guardian: {joined_breaches}")
}

pub(super) fn no_sl_warning_msg(ticket: u64) -> String {
    format!(
        "A posição #{ticket} está sem stop loss -- ela será fechada automaticamente em ~60s se nenhum for definido."
    )
}

pub(super) fn closing_position_msg(ticket: u64, reason_txt: &str) -> String {
    format!("Fechando a posição #{ticket}: {reason_txt}.")
}

pub(super) fn sl_reverted_msg(ticket: u64, sl: f64) -> String {
    format!("O stop loss da posição #{ticket} foi afrouxado ou removido -- restaurando para ${sl:.5}.")
}

pub(super) fn realized_today_line(current: f64, limit: f64) -> String {
    let sign = if current < 0.0 { "-" } else { "" };
    let cur = current.abs();
    let lim = limit.abs();
    format!("Realizado hoje: {sign}${cur:.2}  (limite -${lim:.2})")
}

pub(super) fn floating_drawdown_line(current: f64, limit: f64) -> String {
    let sign = if current < 0.0 { "-" } else { "" };
    let cur = current.abs();
    let lim = limit.abs();
    format!("Drawdown flutuante diário: {sign}${cur:.2}  (limite -${lim:.2})")
}

pub(super) fn realized_today_line_masked() -> &'static str {
    "Realizado hoje: ••••  (limite ••••)"
}

pub(super) fn floating_drawdown_line_masked() -> &'static str {
    "Drawdown flutuante diário: ••••  (limite ••••)"
}

pub(super) fn cooldown_active_line(mins: u64, secs: u64) -> String {
    format!("Pausa ativa, restam {mins}min {secs}s")
}

pub(super) fn no_sl_countdown_line(ticket: u64, remaining: u64) -> String {
    format!("  #{ticket}: sem SL, fechando em {remaining}s")
}

pub(super) fn trades_tab_label(count: usize) -> String {
    format!("Negociação ({count})")
}

pub(super) fn mailbox_tab_label(count: usize) -> String {
    format!("Caixa de Correio ({count})")
}

pub(super) fn alerts_tab_label(count: usize) -> String {
    format!("Alertas ({count})")
}

pub(super) fn rate_col_header(currency: &str) -> String {
    format!("Cotação ({currency})")
}

pub(super) fn value_col_header(currency: &str) -> String {
    format!("Valor ({currency})")
}

pub(super) fn deals_tab_label(count: usize) -> String {
    format!("Transações ({count})")
}

pub(super) fn orders_tab_label(count: usize) -> String {
    format!("Ordens ({count})")
}

pub(super) fn news_error_line(err: &str) -> String {
    format!("Erro nas notícias: {err}")
}

pub(super) fn calendar_error_line(err: &str) -> String {
    format!("Erro no calendário: {err}")
}

pub(super) fn mail_from_line(from: &str, time: &str) -> String {
    format!("De: {from} • {time}")
}

#[cfg(test)]
pub(super) fn trades_account_summary_masked() -> &'static str {
    "Saldo: ••••   Capital Líquido: ••••   Margem: ••••   Margem Livre: ••••   Nível de Margem: ••••   Lucro: ••••"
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
        "Saldo: {balance:.2} {currency}   Capital Líquido: {equity:.2}   Margem: {margin:.2}   Margem Livre: {free_margin:.2}   Nível de Margem: {margin_level}   Lucro: {profit:+.2}"
    )
}

pub(super) fn history_totals_masked() -> &'static str {
    "Lucro: ••••  Com.: ••••  Swap: ••••  Líquido: ••••"
}

pub(super) fn history_totals(profit: f64, comm: f64, swap: f64) -> String {
    format!(
        "Lucro: {profit:+.2}  Com.: {comm:.2}  Swap: {swap:.2}  Líquido: {:+.2}",
        profit + comm + swap
    )
}

pub(super) fn alert_triggered_msg(symbol: &str, condition: &str, value: f64, bid: f64, ask: f64) -> String {
    format!("Alerta disparado: {symbol} {condition} {value} (Bid {bid}, Ask {ask})")
}

pub(super) fn alert_triggered_mail_subject(symbol: &str) -> String {
    format!("Alerta de {symbol} Disparado")
}

pub(super) fn connected_account_msg(account: i64, broker: &str, trade_mode: &str, bridge_tag: &str) -> String {
    format!("Conta Conectada #{account} ({broker} • {trade_mode}) [{bridge_tag}]")
}

pub(super) fn connected_account_mail_body(server: &str, currency: &str, leverage: i64, terminal_path: &str) -> String {
    format!("Servidor: {server}\nMoeda: {currency}\nAlavancagem: 1:{leverage}\nTerminal: {terminal_path}")
}

pub(super) fn order_result_msg(ticket: u64, comment: &str, retcode: u32, price: f64) -> String {
    format!("Ordem #{ticket}: {comment} (retcode={retcode}, preço={price})")
}

pub(super) fn order_executed_subject(ticket: u64) -> String {
    format!("Ordem Executada #{ticket}")
}

pub(super) fn order_rejected_subject(retcode: u32) -> String {
    format!("Ordem Rejeitada ({retcode})")
}

pub(super) fn multi_log_tag(label: &str) -> String {
    format!("Multi • {label}")
}

pub(super) fn chart_layout_label(layout: crate::chart::ChartLayout) -> &'static str {
    use crate::chart::ChartLayout;
    match layout {
        ChartLayout::Single => "1 Gráfico",
        ChartLayout::TwoColumns => "2 Gráficos (Lado a Lado)",
        ChartLayout::TwoRows => "2 Gráficos (Empilhados)",
        ChartLayout::Three => "3 Gráficos (2+1)",
        ChartLayout::FourGrid => "4 Gráficos (2x2)",
        ChartLayout::Five => "5 Gráficos (3+2)",
        ChartLayout::SixGrid => "6 Gráficos (2x3)",
        ChartLayout::Seven => "7 Gráficos (4+3)",
        ChartLayout::EightGrid => "8 Gráficos (2x4)",
    }
}

pub(super) fn chart_layout_short_label(layout: crate::chart::ChartLayout) -> &'static str {
    use crate::chart::ChartLayout;
    match layout {
        ChartLayout::Single => "1",
        ChartLayout::TwoColumns => "2 Col.",
        ChartLayout::TwoRows => "2 Lin.",
        ChartLayout::Three => "3",
        ChartLayout::FourGrid => "4 (2x2)",
        ChartLayout::Five => "5",
        ChartLayout::SixGrid => "6 (2x3)",
        ChartLayout::Seven => "7",
        ChartLayout::EightGrid => "8 (2x4)",
    }
}

pub(super) fn pause_alarm_label(price: &str) -> String {
    format!("Pausar Alarme ({price})")
}

pub(super) fn arm_alarm_label(price: &str) -> String {
    format!("Armar Alarme ({price})")
}

pub(super) fn delete_alarm_label(price: &str) -> String {
    format!("Excluir Alarme ({price})")
}

pub(super) fn add_alarm_at_label(price: &str) -> String {
    format!("Adicionar Alarme em {price}")
}

pub(super) fn drawing_tool_label(tool: crate::drawings::DrawingTool) -> &'static str {
    use crate::drawings::DrawingTool;
    match tool {
        DrawingTool::ExtendedLine => "Linha Estendida",
        DrawingTool::HorizontalRay => "Raio Horizontal",
        DrawingTool::CrossLine => "Linha em Cruz",
        DrawingTool::FibExtension => "Extensão de Fibonacci",
        DrawingTool::PriceRange => "Intervalo de Preço",
        DrawingTool::Ellipse => "Elipse",
        DrawingTool::Triangle => "Triângulo",
        DrawingTool::ArrowLine => "Seta",
        DrawingTool::TextNote => "Nota de Texto",
        DrawingTool::Cursor => "Cruz / Selecionar (Esc)",
        DrawingTool::TrendLine => "Linha de Tendência",
        DrawingTool::Ray => "Raio",
        DrawingTool::HorizontalLine => "Linha Horizontal",
        DrawingTool::VerticalLine => "Linha Vertical",
        DrawingTool::Channel => "Canal Paralelo",
        DrawingTool::FibRetracement => "Retração de Fibonacci",
        DrawingTool::Rectangle => "Zona Retangular",
        DrawingTool::Brush => "Pincel",
        DrawingTool::Measure => "Medir / Régua",
        DrawingTool::LongSetup => "Setup de Compra",
        DrawingTool::ShortSetup => "Setup de Venda",
        DrawingTool::Highlighter => "Marca-texto",
        DrawingTool::Callout => "Balão de Chamada",
    }
}

pub(super) fn drawing_group_name(group: usize) -> &'static str {
    ["Linhas", "Fibonacci", "Formas", "Pincéis", "Texto", "Previsão e Medição"][group]
}

pub(super) fn drawing_note_default() -> &'static str {
    "Texto"
}

pub(super) fn drawing_lock_tool_hover() -> &'static str {
    "Permanecer no Modo de Desenho (Travar Ferramenta)"
}

pub(super) fn drawing_toggle_all_hover(currently_shown: bool) -> &'static str {
    match currently_shown {
        true => "Ocultar Todos os Desenhos",
        false => "Mostrar Todos os Desenhos",
    }
}

pub(super) fn drawing_remove_selected_hover() -> &'static str {
    "Remover Desenho Selecionado (Del)"
}

pub(super) fn drawing_remove_all_hover(count: usize) -> String {
    format!("Remover Todos os Desenhos ({count})")
}

pub(super) fn drawing_magnifier_hover(currently_on: bool) -> &'static str {
    match currently_on {
        true => "Ocultar Lupa",
        false => "Mostrar Lupa (detalhe de tempo gráfico menor junto ao cursor)",
    }
}

pub(super) fn drawing_magnet_hover(currently_on: bool) -> &'static str {
    match currently_on {
        true => "Modo Ímã: LIGADO (ajusta ao OHLC — segure Ctrl para desativar)",
        false => "Modo Ímã: DESLIGADO (segure Ctrl para ajustar ao OHLC do candle)",
    }
}

pub(super) fn transparency_hover(currently_on: bool) -> &'static str {
    match currently_on {
        true => "Transparência: LIGADA (botão direito para opções)",
        false => "Transparência: DESLIGADA (botão direito para opções)",
    }
}

pub(super) fn transparency_menu_labels() -> [&'static str; 3] {
    ["Transparência (no topo)", "Opacidade", "Clique Através (Ctrl+Shift+F12)"]
}

pub(super) fn chart_search_ticker_hint() -> &'static str {
    "Buscar símbolo..."
}

pub(super) fn chart_add_alarm_hint() -> &'static str {
    "Adicionar Alarme"
}

pub(super) fn chart_set_stop_tag(is_tp: bool) -> &'static str {
    match is_tp {
        true => "DEFINIR TP",
        false => "DEFINIR SL",
    }
}

pub(super) fn chart_loading_history_badge() -> &'static str {
    "[Carregando histórico...]"
}

pub(super) fn chart_close_section_hover() -> &'static str {
    "Fechar seção do gráfico"
}

pub(super) fn quick_order_open_hover() -> &'static str {
    "Ordem Rápida"
}

pub(super) fn quick_order_close_hover() -> &'static str {
    "Recolher Ordem Rápida"
}

pub(super) fn quick_order_lots_hover() -> &'static str {
    "Tamanho do lote (arraste ou digite)"
}

pub(super) fn quick_order_sell() -> &'static str {
    "VENDER"
}

pub(super) fn quick_order_buy() -> &'static str {
    "COMPRAR"
}

pub(super) fn chart_retry_load_btn() -> &'static str {
    "Tentar Novamente"
}

pub(super) fn chart_waiting_for_candles(symbol: &str, timeframe: &str) -> String {
    format!("Aguardando candles de {symbol} ({timeframe})...\nVerifique se o MetaTrader 5 está em execução.")
}

pub(super) fn chart_timed_out_loading(symbol: &str, timeframe: &str) -> String {
    format!(
        "Tempo esgotado ao carregar candles de {symbol} ({timeframe}).\nClique em Tentar Novamente ou verifique o MetaTrader 5."
    )
}

pub(super) fn chart_auto_pill_label() -> &'static str {
    "AUTO"
}

pub(super) fn chart_market_closed_label() -> &'static str {
    "Fechado"
}

pub(super) fn chart_magnifier_loading(timeframe: &str) -> String {
    format!("Carregando {timeframe}...")
}

pub(super) fn chart_magnifier_no_data(timeframe: &str) -> String {
    format!("Sem dados de {timeframe}")
}

pub(super) fn broadcast_lot_mode_label(same_lot: bool) -> &'static str {
    match same_lot {
        true => "Mesmo Lote em Todas",
        false => "Proporcional ao Capital",
    }
}
