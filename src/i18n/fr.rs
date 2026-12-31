//! French translation tables and dynamic strings for [`super`].

use super::*;

const AGENDA: AgendaStrings = AgendaStrings {
    months: [
        "Janvier", "Février", "Mars", "Avril", "Mai", "Juin", "Juillet", "Août", "Septembre",
        "Octobre", "Novembre", "Décembre",
    ],
    weekdays: ["Lun", "Mar", "Mer", "Jeu", "Ven", "Sam", "Dim"],
    prev_month: "Mois précédent",
    next_month: "Mois suivant",
    today: "Aujourd'hui",
    load_failed: "Impossible de charger l'historique, nouvel essai sous peu",
    net_pnl: "P&L NET MENSUEL",
    total_win: "PROFIT BRUT",
    total_loss: "PERTE BRUTE",
    trading_days: "jours de trading",
    trades: "trades",
    win_days: "Jours gagnants",
    loss_days: "Jours perdants",
    no_trades: "Aucun trade ce jour-là",
    realized: "Réalisé",
    floating: "Latent",
    return_label: "Rendement",
    performance: "PERFORMANCE",
    win_rate: "Taux de réussite",
    wins: "Gagnants",
    losses: "Perdants",
    breakeven: "Neutres",
    profit_factor: "Facteur de profit",
    expectancy: "Espérance",
    risk_reward: "Risque / rendement",
    avg_win: "Gain moyen",
    avg_loss: "Perte moyenne",
    best_trade: "Meilleur trade",
    worst_trade: "Pire trade",
    max_drawdown: "Drawdown max.",
    sharpe: "Ratio de Sharpe",
    tip_profit_factor: "Profit brut / perte brute",
    tip_expectancy: "P&L net (commission et swap inclus) par trade clôturé",
    tip_risk_reward: "Gain moyen / perte moyenne",
    tip_max_drawdown: "Plus forte baisse depuis un pic du P&L réalisé ce mois-ci",
    tip_sharpe: "P&L quotidien des jours de trading, annualisé (√252), taux sans risque 0",
};

const NEWS: NewsStrings = NewsStrings {
    refresh: "Actualiser",
    loading: "Chargement des actualités...",
    updated: "Mis à jour",
    failed: "Impossible de charger les actualités",
    high: "Élevé",
    medium: "Moyen",
    low: "Faible",
    symbol_only: "Symbole du graphique seul",
    show_past: "Afficher les actualités passées",
    search: "Devise ou événement...",
    show_on_chart: "Afficher les actualités sur le graphique",
    sound_alert: "Son 5 min avant un impact élevé",
    no_events: "Aucun événement correspondant",
    countdown: "dans {}",
    actual: "Act.",
    forecast: "Prév.",
    previous: "Préc.",
};

const TAGS: LogTagStrings = LogTagStrings {
    guardian: "Guardian",
    bridge: "Passerelle",
    mt5_ipc: "MT5 IPC",
    system: "Système",
    tools: "Outils",
    alert: "Alerte",
    trade: "Trade",
    worker: "Arrière-plan",
};

const MENU: MenuStrings = MenuStrings {
    file: "Fichier",
    file_new_chart: "Nouveau graphique",
    file_more_symbols: "Plus de symboles",
    file_open_deleted: "Ouvrir les supprimés",
    file_no_closed_charts: "Aucun graphique fermé",
    file_profiles: "Profils",
    file_default: "Par défaut",
    file_save_as: "Enregistrer sous...",
    file_remove: "Supprimer",
    file_close: "Fermer",
    file_save: "Enregistrer",
    file_save_as_picture: "Enregistrer comme image...",
    file_open_data_folder: "Ouvrir le dossier des données",
    file_print_setup: "Configuration d'impression...",
    file_print_preview: "Aperçu avant impression",
    file_print: "Imprimer...",
    file_switch_primary_account: "Changer de compte principal",
    file_auto_mt5_terminal: "Terminal MT5 automatique",
    file_login_to_trade_account: "Connexion au compte de trading...",
    file_exit: "Quitter",

    view: "Affichage",
    view_theme: "Thème",
    view_dark_theme: "Thème sombre",
    view_light_theme: "Thème clair",
    view_languages: "Langues",
    view_toolbars: "Barres d'outils",
    view_standard_timeframes: "Standard / Unités de temps",
    view_line_studies: "Objets graphiques (outils de dessin)",
    view_status_bar: "Barre d'état",
    view_charts_bar: "Barre des graphiques",
    view_symbols: "Symboles",
    view_depth_of_market: "Profondeur du marché",
    view_market_watch: "Observation du marché",
    view_multi_account_pipes: "Pipes multi-comptes",
    view_data_window: "Fenêtre des données",
    view_navigator: "Navigateur",
    view_toolbox: "Boîte à outils",
    view_strategy_tester: "Testeur de stratégie",
    view_full_screen: "Plein écran",

    insert: "Insertion",
    insert_indicators: "Indicateurs",
    insert_trend: "Tendance",
    insert_ma_ema20: "Moyenne mobile (EMA 20)",
    insert_ma_ema50: "Moyenne mobile (EMA 50)",
    insert_bollinger_bands: "Bandes de Bollinger",
    insert_ichimoku: "Ichimoku Kinko Hyo",
    insert_parabolic_sar: "SAR parabolique",
    insert_oscillators: "Oscillateurs",
    insert_rsi: "Relative Strength Index (RSI)",
    insert_macd: "MACD",
    insert_stochastic: "Oscillateur stochastique",
    insert_cci: "Commodity Channel Index (CCI)",
    insert_volumes: "Volumes",
    insert_volumes_histogram: "Volumes (histogramme)",
    insert_accum_dist: "Accumulation/Distribution",
    insert_money_flow_index: "Money Flow Index",
    insert_bill_williams: "Bill Williams",
    insert_alligator: "Alligator",
    insert_awesome_oscillator: "Awesome Oscillator",
    insert_fractals: "Fractales",
    insert_custom: "Personnalisés",
    insert_no_custom_indicators: "Aucun indicateur personnalisé chargé",
    insert_objects: "Objets",
    insert_lines: "Lignes",
    insert_vertical_line: "Ligne verticale",
    insert_horizontal_line: "Ligne horizontale",
    insert_trendline: "Ligne de tendance",
    insert_ray: "Demi-droite",
    insert_channels: "Canaux",
    insert_equidistant_channel: "Canal équidistant",
    insert_linear_regression_channel: "Canal de régression linéaire",
    insert_gann: "Gann",
    insert_gann_line: "Ligne de Gann",
    insert_gann_fan: "Éventail de Gann",
    insert_gann_grid: "Grille de Gann",
    insert_fibonacci: "Fibonacci",
    insert_fib_retracement: "Retracement de Fibonacci",
    insert_fib_expansion: "Expansion de Fibonacci",
    insert_shapes: "Formes",
    insert_rectangle: "Rectangle",
    insert_triangle: "Triangle",
    insert_ellipse: "Ellipse",
    insert_arrows: "Flèches",
    insert_arrow_up: "Flèche vers le haut",
    insert_arrow_down: "Flèche vers le bas",
    insert_check_sign: "Coche",
    insert_experts: "Experts",
    insert_run_inside_mt5: "S'exécute dans le terminal MT5",
    insert_scripts: "Scripts",

    charts: "Graphiques",
    charts_indicator_list: "Liste des indicateurs",
    charts_ema20: "EMA 20",
    charts_ema50: "EMA 50",
    charts_volumes: "Volumes",
    charts_object_list: "Liste des objets",
    charts_delete_all_objects: "Supprimer tous les objets",
    charts_bar_chart: "Graphique en barres",
    charts_candlesticks: "Chandeliers japonais",
    charts_line_chart: "Graphique en ligne",
    charts_renko_chart: "Renko",
    charts_timeframes: "Unités de temps",
    charts_m45_synthetic: "45m (synthétique)",
    charts_templates: "Modèles",
    charts_save_template: "Enregistrer le modèle...",
    charts_load_template: "Charger un modèle...",
    charts_remove_template: "Supprimer le modèle",
    charts_grid: "Grille",
    charts_auto_scroll: "Défilement automatique",
    charts_chart_shift: "Décalage du graphique",
    charts_trade_levels: "Niveaux de trading (Entrée / SL / TP)",
    charts_zoom_in: "Zoom avant",
    charts_zoom_out: "Zoom arrière",
    charts_reset_view: "Réinitialiser l'échelle / la vue",
    charts_step_by_step: "Pas à pas",
    charts_refresh: "Actualiser",
    charts_properties: "Propriétés...",

    tools: "Outils",
    tools_new_order: "Nouvel ordre",
    tools_global_variables: "Variables globales",
    tools_metaquotes_editor: "Éditeur MetaQuotes Language",
    tools_task_manager: "Gestionnaire des tâches",
    tools_settings: "Paramètres...",

    window: "Fenêtre",
    window_chart_layout: "Disposition des graphiques (1-8)",
    window_show_all_panels: "Afficher tous les panneaux",
    window_focus_chart_only: "Mode focus graphique (masquer les volets)",

    help: "Aide",
    help_topics: "Rubriques d'aide",
    help_video_guides: "Guides vidéo",
    help_mql5_docs: "Documentation MQL5",
    help_mql5_community: "Communauté MQL5",
    help_check_updates: "Rechercher des mises à jour",
    help_about: "À propos...",

    titlebar_close: "Fermer",
    titlebar_restore: "Restaurer",
    titlebar_maximize: "Agrandir",
    titlebar_minimize: "Réduire",
};

const SHELL: ShellStrings = ShellStrings {
    toolbar_news: "Actualités",
    toolbar_orders: "Ordres",
    toolbar_charts_label: "Graphiques :",
    toolbar_layout_hover: "Diviser l'écran des graphiques en 1 à 8 sections indépendantes",
    tf_bar_hover: "Clic droit pour personnaliser les unités de temps",
    tf_bar_title: "Unités de temps de la barre supérieure",
    tf_bar_add: "Ajouter",
    tf_bar_add_hint: "3m, 2h, 2d",
    tf_bar_normal: "Normal (rangée de boutons)",
    tf_bar_small: "Compact (liste déroulante)",

    rail_watchlist_hover: "Liste de suivi (Ctrl+M)",
    rail_drawings_hover: "Dessins",
    rail_indicators_hover: "Indicateurs",
    rail_alarms_hover: "Alarmes / Alertes de prix",
    rail_accounts_hover: "Pipes MT5 multi-comptes (trading simultané)",
    rail_guardian_hover: "Guardian (protection contre les pertes du compte)",
    rail_agenda_hover: "Agenda (calendrier du P&L quotidien)",
    drawer_agenda_title: "AGENDA",
    rail_news_hover: "Actualités (calendrier économique)",
    drawer_news_title: "ACTUALITÉS",

    drawer_watchlist_title: "LISTE DE SUIVI",
    drawer_drawings_title: "DESSINS",
    drawer_indicators_title: "INDICATEURS",
    drawer_alarms_title: "ALARMES",
    drawer_accounts_title: "MULTI-COMPTES",
    drawer_guardian_title: "GUARDIAN",
    drawer_collapse_hover: "Réduire le panneau",

    status_mt5_connected: "MT5 connecté",
    status_waiting_for_mt5: "En attente de l'IPC MetaTrader 5...",
    status_balance_masked: "Solde : ••••   Capital : ••••   Marge : ••••   Marge libre : ••••   Niveau de marge : ••••",
    status_pl_masked: "P&L : ••••",

    toolbox_btn_close_label: "Boîte à outils",
    toolbox_btn_close_hover: "Fermer la boîte à outils (Ctrl+T)",
    toolbox_btn_open_label: "Boîte à outils",
    toolbox_btn_open_hover: "Ouvrir la boîte à outils (Ctrl+T)",
};

const SETTINGS: SettingsStrings = SettingsStrings {
    window_title: "Paramètres",
    tab_general: "Général",
    tab_theme: "Thème",
    tab_chart: "Graphique",
    tab_workspace: "Espace de travail",
    tab_connection: "Connexion",
    theme_heading: "Thème",
    theme_dark_label: "Sombre",
    theme_light_label: "Clair",
    font_label: "Police :",
    font_default: "Police egui par défaut",
    font_size_label: "Taille de police :",
    language_heading: "Langue",
    timezone_heading: "Fuseau horaire",
    timezone_auto: "Auto (fuseau du PC)",
    timezone_select_label: "Fuseau horaire :",
    chart_indicators_heading: "Graphique et indicateurs",
    style_label: "Style :",
    style_bars: "Barres",
    style_candles: "Chandeliers",
    style_line: "Ligne",
    style_renko: "Renko",
    renko_brick_size_label: "Taille des briques Renko :",
    renko_brick_size_hover: "Taille de prix fixe par brique Renko. Mettez 0 pour un calcul automatique basé sur l'ATR.",
    renko_auto_hint: "(0 = Auto)",
    show_grid: "Afficher la grille",
    show_volume: "Afficher le volume",
    show_trade_lines: "Afficher les lignes d'ordres / positions",
    show_bid_ask_lines: "Afficher les lignes de prix Bid / Ask",
    hide_mt5_windows: "Masquer les fenêtres MT5 de la barre des tâches",
    show_chart_ohlc: "Afficher OHLCV dans l'en-tête du graphique",
    show_chart_bid_ask: "Afficher Bid/Ask/Spread dans l'en-tête du graphique",
    chart_hover_mode: "Mode survol des graphiques (agrandir au survol)",
    chart_hover_mode_hover: "En disposition multi-graphiques, le survol met en évidence et agrandit le graphique actif.",
    chart_hover_style_hover: "Classique : agrandit le graphique survolé, les voisins s'ajustent. Flottant : affiche le graphique survolé en plus grand sans réduire les autres.",
    hover_style_classic: "Classique",
    hover_style_popup: "Flottant",
    chart_hover_deadzone_label: "Zone morte entre graphiques :",
    chart_hover_deadzone_hover: "Pixels supplémentaires que le curseur doit franchir au-delà du bord d'un graphique avant de passer au graphique voisin.",
    auto_scroll: "Défilement automatique",
    chart_shift: "Décalage du graphique",
    workspace_panels_heading: "Panneaux de l'espace de travail",
    chart_tabs_heading: "Onglets de graphiques",
    tab_size_label: "Taille",
    top_toolbar: "Barre d'outils supérieure",
    left_drawing_toolbar: "Barre de dessin gauche",
    bottom_status_bar: "Barre d'état inférieure",
    bottom_toolbox: "Boîte à outils inférieure",
    wide_mode: "Mode large",
    wide_mode_hover: "Masque les barres sélectionnées ci-dessous pour maximiser l'espace du graphique ; le survol de leur bord les affiche en superposition flottante.",
    wide_mode_hide_top: "Haut",
    wide_mode_hide_left: "Gauche",
    wide_mode_hide_right: "Droite",
    bridge_engine_heading: "Moteur de passerelle MT5",
    privacy_heading: "Confidentialité",
    hide_sensitive_info: "Masquer les informations sensibles",
    hide_sensitive_info_hover: "Masque les soldes, le capital, la marge, les identifiants/serveurs de compte, les profits et les lots des ordres/positions dans les menus, la boîte à outils et les graphiques.",
    restricted_mode: "Mode restreint (graphiques seuls)",
    restricted_mode_hover: "Lorsqu'il est activé, l'ouverture, le placement, la modification et la clôture d'ordres/positions (ticket d'ordre, Ordre rapide, Trade Setup, boîte à outils, lignes du graphique, Copy Trader) sont bloqués. Désactivez-le pour trader.",
    restricted_warning: "Vous êtes en mode restreint (graphiques seuls). Désactivez le mode restreint dans les Paramètres pour passer ou clôturer des ordres.",
    restricted_open_settings: "Ouvrir les paramètres",
    restricted_disclaimer_title: "Avertissement et notice de risque",
    restricted_disclaimer_body: "En désactivant le mode restreint, vous activez en réel le placement, la modification et la clôture d'ordres, l'Ordre rapide, Trade Setup, les lignes d'ordre sur graphique, Guardian et l'exécution par Copy Trader.\n\nAdvanced Meta UI est fourni « EN L'ÉTAT », sans aucune garantie. Le trading d'instruments financiers comporte un risque élevé, et des problèmes logiciels ou de connexion peuvent survenir. Les auteurs et contributeurs déclinent toute responsabilité pour les pertes financières, erreurs d'exécution ou dommages résultant de l'utilisation de ce logiciel.\n\nAcceptez-vous l'entière responsabilité et souhaitez-vous désactiver le mode restreint ?",
    restricted_disclaimer_accept: "Accepter et désactiver le mode restreint",
    restricted_disclaimer_decline: "Annuler (rester en mode restreint)",
    algo_trading_title: "Algo Trading désactivé dans MT5",
    algo_trading_warning: "MetaTrader 5 a rejeté l'ordre car l'Algo Trading (trading automatique) est désactivé.\n\nOuvrez votre terminal MetaTrader 5 et cliquez sur « Algo Trading » dans la barre d'outils supérieure (ou appuyez sur Ctrl+E) jusqu'à ce qu'il devienne vert, puis réessayez.",
    algo_trading_ok: "OK",
};

const ABOUT: AboutStrings = AboutStrings {
    window_title: "À propos d'Advanced Meta UI",
    heading_version: "Advanced Meta UI v0.1.0",
    subtitle: "Espace de travail MetaTrader 5 de bureau, natif en Rust (eframe/egui)",
    bullet_ipc: "• IPC natif Rust par Named Pipe vers MetaTrader 5 avec repli Python automatique",
    bullet_m45: "• Unité de temps synthétique 45m agrégée proprement à partir des barres 15m",
    bullet_sltp_drag: "• Glisser interactif des lignes SL / TP et création du stop depuis l'entrée",
    broker_line_masked: "Courtier : ••••• | Compte #•••• | •••••",
};

const WELCOME: WelcomeStrings = WelcomeStrings {
    changelog_title_prefix: "Nouveautés",
    continue_btn: "Continuer",
    donation_title: "Soutenir Advanced Meta UI",
    donation_message: "Merci d'utiliser Advanced Meta UI ! Si ce logiciel vous est utile et que vous souhaitez soutenir son développement et ses améliorations, les dons en USDT sont très appréciés :",
    donation_network_note: "Veillez à sélectionner le réseau correspondant avant d'envoyer.",
    copy_btn: "Copier",
    copied_btn: "Copié !",
    qr_btn: "QR",
    qr_hide_btn: "Masquer le QR",
    back_btn: "Retour",
    close_btn: "Fermer",
    added_heading: "Ajouts",
    changed_heading: "Modifications",
    fixed_heading: "Corrections",
    added_items: &[
        "Oscillateurs RSI et MACD : RSI et MACD (12, 26, 9) dans des sous-panneaux redimensionnables au-dessus de la barre de temps, avec périodes, couleurs et épaisseurs personnalisables.",
        "Prise en charge multilingue : 8 nouvelles langues, détection automatique de la langue de Windows au premier lancement, filtrage et changement automatique de police par langue.",
        "Benchmark graphique et onglet Performance : wgpu (DirectX 12 / Vulkan) en plus d'OpenGL avec un test unique, nouvel onglet Paramètres -> Performance et option de calcul dynamique des indicateurs.",
        "Vérification des mises à jour : contrôle de la date de version sur GitHub Releases au démarrage et bouton Rechercher des mises à jour dans le panneau Informations.",
        "Fuseau horaire et sessions FX : décalage UTC automatique ou manuel dans les Paramètres et repères horaires sur la frise des sessions FX au-dessus des Actualités.",
        "Actions sur graphique et clôture partielle : SL/TP au survol, clôture/annulation par clic droit ou central sur les lignes, et clôture partielle dans les trades de la boîte à outils avec copie multi-comptes.",
    ],
    changed_items: &[
        "Configuration répartie : workspace.json est scindé en workspace.json, drawings.json, accounts.json et guardian.json.",
        "Alarmes, barre d'outils et barre droite : alarmes uniformisées sur « Crosses » avec boutons Active/Passive, Volume déplacé dans les Indicateurs et Actualités dans la barre supérieure, onglet Calendrier supprimé, Multi-comptes et Guardian placés entre Informations et Paramètres.",
        "Barre supérieure en mode fenêtré : les unités de temps sont regroupées dans une liste, la barre ne recouvre plus les boutons de fenêtre et permet de déplacer la fenêtre depuis n'importe quel point.",
        "Valeurs par défaut du mode restreint : Multi-comptes et Guardian sont désormais désactivés par défaut quand le mode restreint est désactivé.",
    ],
    fixed_items: &[
        "Performances CPU et affichage : suppression de la sérialisation de drawings.json au repos, limitation des rafraîchissements, cache d'indicateurs et simplification des courbes, correction de la boucle de rechargement des bougies marché fermé.",
        "Historique des bougies et stabilité : délais limites sur les appels au pipe MT5, cache avec préchargement de 2 000 bougies, plus de déconnexions au changement d'onglet ou avec un symbole indisponible.",
        "Outil Setup, boîte à outils et oscillateurs : le mode Auto sur la dernière bougie passe un ordre au marché ; correction du curseur des onglets, de la synchronisation des clôtures partielles et des limites de l'étiquette horaire du réticule.",
    ],
};

const ORDER_TICKET: OrderTicketStrings = OrderTicketStrings {
    volume_lots: "Volume (lots)",
    limit_stop_price: "Prix Limit / Stop",
    entry_price_hint: "Prix d'entrée",
    stop_loss: "Stop Loss",
    take_profit: "Take Profit",
    optional_hint: "Facultatif",
    primary_account_label: "Compte principal :",
    primary_account_hover: "Le compte principal exécute les ordres simples (quand la diffusion est désactivée) et fournit le capital de référence en mode capital proportionnel.",
    lot_label: "Lot :",
    sync_sltp_close: "Synchroniser SL/TP et clôture entre comptes liés",
    primary_btn: "Principal",
    set_primary_btn: "Définir principal",
    sell_label: "VENDRE",
    buy_label: "ACHETER",
    need_login_hint: "Ouvrez MetaTrader 5 et connectez-vous pour envoyer des ordres.",
};

const ACCOUNTS: AccountsStrings = AccountsStrings {
    auto_mt5_terminal: "Terminal MT5 auto",
    scan_pipes_btn: "Analyser les pipes",
    new_order_btn: "Nouvel ordre (F9)",
    primary_account_heading: "Compte principal",
    primary_account_hint: "Flux du graphique, ordres simples et référence du capital proportionnel.",
    broadcast_checkbox: "Diffuser les nouveaux ordres à tous les cochés",
    sync_sltp_checkbox: "Synchroniser SL/TP et clôture entre liés",
    auto_copy_checkbox: "Copie auto des trades (Principal -> Activés)",
    copy_switch_label: "Multi-comptes (interrupteur général)",
    copy_active: "ACTIF",
    copy_inactive: "INACTIF",
    lot_mode_label: "Mode de lot :",
    bridge_label: "Passerelle :",
    no_terminals_hint: "Aucun terminal MT5 détecté pour le moment.",
    offline_badge: "Hors ligne",
    set_as_primary_radio: "Définir comme principal",
    trade_enabled: "Activé",
    trade_disabled: "Désactivé",
    tm_heading: "Système d'appariement des trades",
    tm_src_tag: "Étiquette",
    tm_src_ticket: "Appariement par ticket",
    tm_non_matching: "Non apparié",
    tm_blocked: "Ticket non apparié — synchro SL/TP bloquée",
    tm_match_btn: "Apparier",
    tm_unmatch_btn: "Dissocier",
    tm_pick_primary: "Ticket principal…",
    tm_pick_target: "Ticket du compte…",
    tm_no_primary: "Aucune position sur le compte principal.",
    create_account_hint: "Dossier du nouveau compte (ex. Compte 2)",
    create_account_btn: "Créer un compte MT5",
    lock_account_order: "Verrouiller l'ordre des comptes",
};

const WATCHLIST: WatchlistStrings = WatchlistStrings {
    filter_hint: "Filtrer les symboles...",
    add_hint: "Ajouter (ex. US30)",
    empty_hint: "Liste de suivi vide. Ajoutez un symbole ci-dessus.",
    market_watch_matches: "Résultats de l'observation du marché :",
    col_symbol: "Symbole",
    col_bid: "Bid",
    col_ask: "Ask",
    col_spread: "Spread",
    col_change: "Var. %",
};

const ALARMS: AlarmsStrings = AlarmsStrings {
    price_value_hint: "Prix / Valeur",
    now_btn: "Actuel",
    now_hover: "Remplir avec la cotation actuelle",
    note_hint: "Note (facultatif)",
    create_alarm_btn: "+ Créer une alarme",
    sound_on: "Son : activé",
    sound_muted: "Son : coupé",
    sound_toggle_hover: "Activer/couper le son des alarmes",
    test_sound_btn: "Tester le son",
    test_sound_hover: "Jouer le son d'alarme",
    hide_triggered: "Masquer l'alarme du graphique si déclenchée",
    show_line: "Tracer la ligne d'alarme sur le graphique",
    line_style: "Style de ligne",
    line_width: "Épaisseur de ligne",
    line_color: "Couleur personnalisée",
    theme_default: "Couleur du thème",
    no_alarms_hint: "Aucune alarme configurée.",
    delete_alarm_hover: "Supprimer l'alarme",
    armed_label: "Active",
    paused_label: "Inactive",
};

const GUARDIAN: GuardianStrings = GuardianStrings {
    enable_guardian: "Activer Guardian",
    mode_label: "Mode :",
    mode_warning: "Alerte",
    mode_warning_hover: "Signale un dépassement sans arrêter le trading",
    mode_block: "Blocage",
    mode_block_hover: "Refuse l'envoi de nouveaux ordres tant que la limite est dépassée",
    disabled_hint: "Guardian est désactivé.",
    all_clear: "Tout est en ordre",
    blocked_heading: "Bloqué :",
    warning_heading: "Alerte :",
    daily_loss_heading: "Limite de perte journalière",
    enabled_checkbox: "Activé",
    percent_label: "%",
    dollar_label: "$",
    daily_drawdown_heading: "Drawdown latent journalier",
    cooldown_heading: "Pause après un gain",
    minutes_label: "Minutes :",
    require_sl_heading: "Stop Loss obligatoire",
    require_sl_hint: "Mode Blocage uniquement : toute position ouverte sans SL est clôturée ~60 s après sa détection, après un avertissement au journal.",
    protect_sl_heading: "Protection du Stop Loss",
    protect_sl_hint: "Mode Blocage uniquement : si le SL d'une position est élargi ou supprimé, Guardian rétablit la dernière valeur approuvée.",
    close_reason_breach: "une limite journalière de perte/drawdown a été dépassée",
    close_reason_no_sl: "aucun stop loss n'a été placé dans le délai de grâce",
    tray_show: "Afficher",
    tray_exit: "Quitter",
    tray_tooltip: "Advanced Meta UI (Guardian actif)",
    minimized_to_tray_log: "Guardian est actif : réduction dans la zone de notification au lieu de fermer. Utilisez Quitter sur l'icône pour fermer l'application.",
};

const TOOLBOX: ToolboxStrings = ToolboxStrings {
    tab_trades: "Trading",
    tab_exposure: "Exposition",
    tab_history: "Historique",
    tab_news: "Actualités",
    tab_mailbox: "Boîte mail",
    tab_calendar: "Calendrier",
    tab_alerts: "Alertes",
    tab_articles: "Articles",
    tab_codebase: "CodeBase",
    tab_experts: "Experts",
    tab_journal: "Journal",

    expand_panel_hover: "Agrandir le panneau inférieur",
    minimize_panel_hover: "Réduire le panneau inférieur",
    close_panel_hover: "Fermer le panneau inférieur (Ctrl+T)",

    btn_save: "Enregistrer",
    btn_cancel: "Annuler",
    btn_edit: "Modifier",
    btn_close: "Clôturer",
    btn_partial_close: "Partielle",
    btn_delete: "Supprimer",
    pending_label: "En attente",

    col_ticket: "Ticket",
    col_symbol: "Symbole",
    col_type: "Type",
    col_lots: "Lots",
    col_open_price: "Ouverture/Prix",
    col_current: "Actuel",
    col_sl: "SL",
    col_tp: "TP",
    col_swap: "Swap",
    col_profit: "Profit",
    col_actions: "Actions",
    trades_empty: "Aucune position ouverte ni ordre en attente",

    col_asset: "Actif",
    col_net_volume: "Volume net",
    col_share_pct: "Part (%)",
    exposure_empty: "Aucune donnée d'exposition pour le moment.",

    today_label: "Aujourd'hui",
    loading_label: "Chargement...",
    refresh_btn: "Actualiser",
    col_time: "Heure",
    col_entry: "Entrée",
    col_price: "Prix",
    col_comm: "Comm.",
    col_comment: "Commentaire",
    deals_empty: "Aucune transaction clôturée sur cette période.",
    orders_empty: "Aucun ordre dans l'historique sur cette période.",
    col_setup: "Placement",
    col_state: "État",

    news_feed_label: "Fil d'actualités du marché (RSS Forex Investing.com)",
    fetching_label: "Récupération...",
    refresh_news_btn: "Actualiser les actualités",
    col_published: "Publié",
    col_headline: "Titre",
    col_source: "Source",
    news_empty: "Aucune actualité chargée.",

    mailbox_label: "Notifications de compte, d'exécution et d'alertes",
    clear_mailbox_btn: "Vider la boîte mail",
    inbox_empty: "La boîte de réception est vide.",

    currency_label: "Devise :",
    refresh_calendar_btn: "Actualiser le calendrier",
    col_date: "Date",
    col_currency: "Devise",
    col_impact: "Impact",
    col_event: "Événement",
    col_forecast: "Prévision",
    col_previous: "Précédent",
    calendar_empty: "Aucun événement du calendrier ne correspond à ce filtre.",

    create_alert_btn: "+ Créer une alerte",
    col_condition: "Condition",
    col_target: "Cible",
    col_hits: "Décl.",
    col_last_triggered: "Dernier décl.",
    col_note: "Note",
    col_action: "Action",
    alerts_empty: "Aucune alerte de prix créée.",

    filter_label: "Filtre :",
    browse_articles_link: "Parcourir tous les articles MQL5",
    col_category: "Catégorie",
    col_title: "Titre",
    col_summary: "Résumé",
    articles_empty: "Aucun article ne correspond au filtre.",

    search_mql5_hint: "Rechercher dans MQL5 local...",
    rescan_mql5_btn: "Réanalyser le dossier MQL5",
    codebase_link_label: "CodeBase MQL5",
    col_name: "Nom",
    col_relative_path: "Chemin relatif",
    col_size: "Taille",
    col_modified: "Modifié",
    codebase_empty: "Aucun fichier MQL5 local trouvé.",

    filter_logs_hint: "Filtrer le journal...",
    refresh_logs_btn: "Actualiser le journal",
    col_message: "Message",
    logs_empty: "Aucune entrée dans le journal.",
    experts_log_title: "MT5 MQL5\\Logs (Experts)",
    journal_log_title: "Journal MT5 et événements de la passerelle",
};

const EVENTS: EventsStrings = EventsStrings {
    price_alert_mail_from: "Alerte de prix",
    trade_execution_mail_subject: "Exécution de trade",
};

const SETUP_MENU: SetupMenuStrings = SetupMenuStrings {
    new_order_f9: "Nouvel ordre (F9)",
    reset_chart_view: "Réinitialiser la vue du graphique",
    refresh: "Actualiser",
    clear_drawings: "Effacer les dessins",
    settings_ellipsis: "Paramètres...",
    long_setup_label: "Setup long",
    short_setup_label: "Setup short",
    risk_label: "Risque :",
    entry_label: "Entrée :",
    sl_label: "SL :",
    tp_label: "TP :",
    split_entries_label: "Entrées fractionnées :",
    extra_tps_label: "TP supplémentaires :",
    add_tp_btn: "+ Ajouter TP",
    place_orders_btn: "Placer le(s) ordre(s)",
    delete_setup_btn: "Supprimer le setup",
    fetching_symbol_info: "Récupération des infos du symbole...",
    type_label: "Type :",
    lot: "Lot",
    lot_size_label: "Taille du lot",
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
        title: "Recherche de symbole",
        hint: "Saisissez un symbole...",
        no_matches: "Aucun symbole correspondant",
        current: "ACTUEL",
        navigate: "Naviguer",
        switch: "Changer",
        close: "Fermer",
    },
    timeframe_search: TimeframeSearchStrings {
        title: "Changer d'unité de temps",
        unsupported: "non pris en charge",
        minute: ("minute", "minutes"),
        hour: ("heure", "heures"),
        day: ("jour", "jours"),
        week: ("semaine", "semaines"),
        month: ("mois", "mois"),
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
        "Solde : {balance:.2} {currency}   Capital : {equity:.2}   Marge : {margin:.2}   Marge libre : {free_margin:.2}   Niveau de marge : {margin_level}"
    )
}

pub(super) fn status_pl_line(profit: f64) -> String {
    let label = "P&L";
    if profit.abs() < 0.005 {
        format!("{label} : 0.00")
    } else {
        format!("{label} : {profit:+.2}")
    }
}

pub(super) fn settings_active_bridge_line(bridge_label: &str) -> String {
    format!("Passerelle principale active : {bridge_label}")
}

pub(super) fn about_broker_line(broker: &str, account: i64, server: &str) -> String {
    format!("Courtier : {broker} | Compte #{account} | {server}")
}

pub(super) fn about_terminal_line(terminal_path: &str) -> String {
    format!("Terminal : {terminal_path}")
}

pub(super) fn order_title(symbol: &str) -> String {
    format!("Ordre — {symbol}")
}

pub(super) fn send_to_all_enabled_label(enabled_n: usize, connected_n: usize) -> String {
    format!("Envoyer à tous les activés ({enabled_n}/{connected_n})")
}

pub(super) fn account_row_masked(label: &str) -> String {
    format!("{label} (#••••, Cap. ••••)")
}

pub(super) fn account_row(label: &str, login: i64, equity: f64, currency: &str) -> String {
    format!("{label} (#{login}, Cap. {equity:.0} {currency})")
}

pub(super) fn account_row_offline(label: &str) -> String {
    format!("{label} (hors ligne)")
}

pub(super) fn auto_terminal_with_label(label: &str) -> String {
    format!("Auto ({label})")
}

pub(super) fn active_terminal_label(label: &str) -> String {
    format!("{label} [Actif]")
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
    format!("{label} (#•••• • Cap. ••••)")
}

pub(super) fn terminal_detail_with_equity(label: &str, login: i64, equity: f64, currency: &str) -> String {
    format!("{label} (#{login} • Cap. {equity:.0} {currency})")
}

pub(super) fn bridge_mode_switched_msg(mode_label: &str) -> String {
    format!("Mode de passerelle MT5 changé -> {mode_label}")
}

pub(super) fn switching_terminal_msg(target: &str) -> String {
    format!("Basculement vers le terminal {target}")
}

pub(super) fn auto_label() -> &'static str {
    "Auto"
}

pub(super) fn open_data_folder_failed_msg(err: &str) -> String {
    format!("Échec de l'ouverture du dossier des données : {err}")
}

pub(super) fn open_data_folder_opened_msg(path: &str) -> String {
    format!("Dossier des données ouvert : {path}")
}

pub(super) fn open_data_folder_opened_msg_masked() -> &'static str {
    "Dossier des données ouvert"
}

pub(super) fn metaeditor_not_found_msg() -> &'static str {
    "MetaEditor64.exe introuvable dans le répertoire d'installation de MT5."
}

pub(super) fn launch_metaeditor_failed_msg(err: &str) -> String {
    format!("Échec du lancement de MetaEditor : {err}")
}

pub(super) fn metaeditor_launched_msg() -> &'static str {
    "Éditeur MetaQuotes Language lancé."
}

pub(super) fn account_identity_masked() -> &'static str {
    "#•••• • ••••• (1:••)"
}

pub(super) fn account_identity(login: i64, company: &str, leverage: i64) -> String {
    format!("#{login} • {company} (1:{leverage})")
}

pub(super) fn account_bal_eq_masked() -> &'static str {
    "Solde •••• | Cap. ••••"
}

pub(super) fn account_bal_eq(balance: f64, equity: f64, currency: &str) -> String {
    format!("Solde {balance:.2} | Cap. {equity:.2} {currency}")
}

pub(super) fn account_pos_pending_trade(positions: usize, pending: usize, trade_allowed_word: &str) -> String {
    format!("Pos. : {positions} | En attente : {pending} | Trading : {trade_allowed_word}")
}

pub(super) fn trade_match_summary(matched: usize, non: usize) -> String {
    format!("Appariés : {matched} · Non appariés : {non}")
}

pub(super) fn remove_from_watchlist_hover(sym: &str) -> String {
    format!("Retirer {sym} de la liste de suivi")
}

pub(super) fn remove_symbol_item(sym: &str) -> String {
    format!("Retirer {sym}")
}

pub(super) fn watchlist_row_hover(sym: &str, bid: &str, ask: &str) -> String {
    format!("{sym}  {bid} / {ask}")
}

pub(super) fn add_symbol_btn(sym: &str) -> String {
    format!("+ {sym}")
}

pub(super) fn alarm_hits_line(hits: u32, last_triggered: &str) -> String {
    format!("Déclenchements : {hits} ({last_triggered})")
}

pub(super) fn daily_loss_breach_desc(current: f64, limit: f64) -> String {
    format!("limite de perte journalière atteinte (${current:.2} / limite ${limit:.2})")
}

pub(super) fn daily_drawdown_breach_desc(current: f64, limit: f64) -> String {
    format!("limite de drawdown journalier atteinte (${current:.2} / limite ${limit:.2})")
}

pub(super) fn daily_loss_breach_desc_masked() -> &'static str {
    "limite de perte journalière atteinte"
}

pub(super) fn daily_drawdown_breach_desc_masked() -> &'static str {
    "limite de drawdown journalier atteinte"
}

pub(super) fn cooldown_breach_desc(mins: i64) -> String {
    format!("pause après gain active ({mins} min restantes)")
}

pub(super) fn guardian_block_reason_msg(joined_breaches: &str) -> String {
    format!("Guardian : {joined_breaches}")
}

pub(super) fn no_sl_warning_msg(ticket: u64) -> String {
    format!(
        "La position #{ticket} n'a pas de stop loss -- elle sera clôturée automatiquement dans ~60 s si aucun n'est placé."
    )
}

pub(super) fn closing_position_msg(ticket: u64, reason_txt: &str) -> String {
    format!("Clôture de la position #{ticket} : {reason_txt}.")
}

pub(super) fn sl_reverted_msg(ticket: u64, sl: f64) -> String {
    format!(
        "Le stop loss de la position #{ticket} a été élargi ou supprimé -- rétablissement à ${sl:.5}."
    )
}

pub(super) fn realized_today_line(current: f64, limit: f64) -> String {
    let sign = if current < 0.0 { "-" } else { "" };
    let cur = current.abs();
    let lim = limit.abs();
    format!("Réalisé aujourd'hui : {sign}${cur:.2}  (limite -${lim:.2})")
}

pub(super) fn floating_drawdown_line(current: f64, limit: f64) -> String {
    let sign = if current < 0.0 { "-" } else { "" };
    let cur = current.abs();
    let lim = limit.abs();
    format!("Drawdown latent journalier : {sign}${cur:.2}  (limite -${lim:.2})")
}

pub(super) fn realized_today_line_masked() -> &'static str {
    "Réalisé aujourd'hui : ••••  (limite ••••)"
}

pub(super) fn floating_drawdown_line_masked() -> &'static str {
    "Drawdown latent journalier : ••••  (limite ••••)"
}

pub(super) fn cooldown_active_line(mins: u64, secs: u64) -> String {
    format!("Pause active, {mins} min {secs} s restantes")
}

pub(super) fn no_sl_countdown_line(ticket: u64, remaining: u64) -> String {
    format!("  #{ticket} : pas de SL, clôture dans {remaining} s")
}

pub(super) fn trades_tab_label(count: usize) -> String {
    format!("Trading ({count})")
}

pub(super) fn mailbox_tab_label(count: usize) -> String {
    format!("Boîte mail ({count})")
}

pub(super) fn alerts_tab_label(count: usize) -> String {
    format!("Alertes ({count})")
}

pub(super) fn rate_col_header(currency: &str) -> String {
    format!("Taux ({currency})")
}

pub(super) fn value_col_header(currency: &str) -> String {
    format!("Valeur ({currency})")
}

pub(super) fn deals_tab_label(count: usize) -> String {
    format!("Transactions ({count})")
}

pub(super) fn orders_tab_label(count: usize) -> String {
    format!("Ordres ({count})")
}

pub(super) fn news_error_line(err: &str) -> String {
    format!("Erreur d'actualités : {err}")
}

pub(super) fn calendar_error_line(err: &str) -> String {
    format!("Erreur du calendrier : {err}")
}

pub(super) fn mail_from_line(from: &str, time: &str) -> String {
    format!("De : {from} • {time}")
}

#[cfg(test)]
pub(super) fn trades_account_summary_masked() -> &'static str {
    "Solde : ••••   Capital : ••••   Marge : ••••   Marge libre : ••••   Niveau de marge : ••••   Profit : ••••"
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
        "Solde : {balance:.2} {currency}   Capital : {equity:.2}   Marge : {margin:.2}   Marge libre : {free_margin:.2}   Niveau de marge : {margin_level}   Profit : {profit:+.2}"
    )
}

pub(super) fn history_totals_masked() -> &'static str {
    "Profit : ••••  Comm. : ••••  Swap : ••••  Net : ••••"
}

pub(super) fn history_totals(profit: f64, comm: f64, swap: f64) -> String {
    format!(
        "Profit : {profit:+.2}  Comm. : {comm:.2}  Swap : {swap:.2}  Net : {:+.2}",
        profit + comm + swap
    )
}

pub(super) fn alert_triggered_msg(symbol: &str, condition: &str, value: f64, bid: f64, ask: f64) -> String {
    format!("Alerte déclenchée : {symbol} {condition} {value} (Bid {bid}, Ask {ask})")
}

pub(super) fn alert_triggered_mail_subject(symbol: &str) -> String {
    format!("Alerte {symbol} déclenchée")
}

pub(super) fn connected_account_msg(account: i64, broker: &str, trade_mode: &str, bridge_tag: &str) -> String {
    format!("Compte connecté #{account} ({broker} • {trade_mode}) [{bridge_tag}]")
}

pub(super) fn connected_account_mail_body(
    server: &str,
    currency: &str,
    leverage: i64,
    terminal_path: &str,
) -> String {
    format!(
        "Serveur : {server}\nDevise : {currency}\nLevier : 1:{leverage}\nTerminal : {terminal_path}"
    )
}

pub(super) fn order_result_msg(ticket: u64, comment: &str, retcode: u32, price: f64) -> String {
    format!("Ordre #{ticket} : {comment} (retcode={retcode}, prix={price})")
}

pub(super) fn order_executed_subject(ticket: u64) -> String {
    format!("Ordre exécuté #{ticket}")
}

pub(super) fn order_rejected_subject(retcode: u32) -> String {
    format!("Ordre rejeté ({retcode})")
}

pub(super) fn multi_log_tag(label: &str) -> String {
    format!("Multi • {label}")
}

pub(super) fn chart_layout_label(layout: crate::chart::ChartLayout) -> &'static str {
    use crate::chart::ChartLayout;
    match layout {
        ChartLayout::Single => "1 graphique",
        ChartLayout::TwoColumns => "2 graphiques (côte à côte)",
        ChartLayout::TwoRows => "2 graphiques (superposés)",
        ChartLayout::Three => "3 graphiques (2+1)",
        ChartLayout::FourGrid => "4 graphiques (2x2)",
        ChartLayout::Five => "5 graphiques (3+2)",
        ChartLayout::SixGrid => "6 graphiques (2x3)",
        ChartLayout::Seven => "7 graphiques (4+3)",
        ChartLayout::EightGrid => "8 graphiques (2x4)",
    }
}

pub(super) fn chart_layout_short_label(layout: crate::chart::ChartLayout) -> &'static str {
    use crate::chart::ChartLayout;
    match layout {
        ChartLayout::Single => "1",
        ChartLayout::TwoColumns => "2 col.",
        ChartLayout::TwoRows => "2 lig.",
        ChartLayout::Three => "3",
        ChartLayout::FourGrid => "4 (2x2)",
        ChartLayout::Five => "5",
        ChartLayout::SixGrid => "6 (2x3)",
        ChartLayout::Seven => "7",
        ChartLayout::EightGrid => "8 (2x4)",
    }
}

pub(super) fn pause_alarm_label(price: &str) -> String {
    format!("Suspendre l'alarme ({price})")
}

pub(super) fn arm_alarm_label(price: &str) -> String {
    format!("Activer l'alarme ({price})")
}

pub(super) fn delete_alarm_label(price: &str) -> String {
    format!("Supprimer l'alarme ({price})")
}

pub(super) fn add_alarm_at_label(price: &str) -> String {
    format!("Ajouter une alarme à {price}")
}

pub(super) fn drawing_tool_label(tool: crate::drawings::DrawingTool) -> &'static str {
    use crate::drawings::DrawingTool;
    match tool {
        DrawingTool::ExtendedLine => "Droite étendue",
        DrawingTool::HorizontalRay => "Demi-droite horizontale",
        DrawingTool::CrossLine => "Lignes en croix",
        DrawingTool::FibExtension => "Extension de Fibonacci",
        DrawingTool::PriceRange => "Plage de prix",
        DrawingTool::Ellipse => "Ellipse",
        DrawingTool::Triangle => "Triangle",
        DrawingTool::ArrowLine => "Flèche",
        DrawingTool::TextNote => "Note texte",
        DrawingTool::Cursor => "Réticule / Sélection (Esc)",
        DrawingTool::TrendLine => "Ligne de tendance",
        DrawingTool::Ray => "Demi-droite",
        DrawingTool::HorizontalLine => "Ligne horizontale",
        DrawingTool::VerticalLine => "Ligne verticale",
        DrawingTool::Channel => "Canal parallèle",
        DrawingTool::FibRetracement => "Retracement de Fibonacci",
        DrawingTool::Rectangle => "Zone rectangulaire",
        DrawingTool::Brush => "Pinceau",
        DrawingTool::Measure => "Mesure / Règle",
        DrawingTool::LongSetup => "Setup long",
        DrawingTool::ShortSetup => "Setup short",
        DrawingTool::Highlighter => "Surligneur",
        DrawingTool::Callout => "Bulle d'annotation",
    }
}

pub(super) fn drawing_group_name(group: usize) -> &'static str {
    let names = ["Lignes", "Fibonacci", "Formes", "Pinceaux", "Texte", "Prévision et mesure"];
    names[group]
}

pub(super) fn drawing_note_default() -> &'static str {
    "Texte"
}

pub(super) fn drawing_lock_tool_hover() -> &'static str {
    "Rester en mode dessin (verrouiller l'outil)"
}

pub(super) fn drawing_toggle_all_hover(currently_shown: bool) -> &'static str {
    match currently_shown {
        true => "Masquer tous les dessins",
        false => "Afficher tous les dessins",
    }
}

pub(super) fn drawing_remove_selected_hover() -> &'static str {
    "Supprimer le dessin sélectionné (Del)"
}

pub(super) fn drawing_remove_all_hover(count: usize) -> String {
    format!("Supprimer tous les dessins ({count})")
}

pub(super) fn drawing_magnifier_hover(currently_on: bool) -> &'static str {
    match currently_on {
        true => "Masquer la loupe",
        false => "Afficher la loupe (détail d'une unité de temps inférieure près du curseur)",
    }
}

pub(super) fn drawing_magnet_hover(currently_on: bool) -> &'static str {
    match currently_on {
        true => "Mode aimant : ACTIVÉ (accroche OHLC — maintenez Ctrl pour désactiver)",
        false => "Mode aimant : DÉSACTIVÉ (maintenez Ctrl pour accrocher à l'OHLC des bougies)",
    }
}

pub(super) fn transparency_hover(currently_on: bool) -> &'static str {
    match currently_on {
        true => "Transparence : ACTIVÉE (clic droit pour les options)",
        false => "Transparence : DÉSACTIVÉE (clic droit pour les options)",
    }
}

pub(super) fn transparency_menu_labels() -> [&'static str; 3] {
    ["Transparence (au premier plan)", "Opacité", "Clic traversant (Ctrl+Shift+F12)"]
}

pub(super) fn chart_search_ticker_hint() -> &'static str {
    "Rechercher un symbole..."
}

pub(super) fn chart_add_alarm_hint() -> &'static str {
    "Ajouter une alarme"
}

pub(super) fn chart_set_stop_tag(is_tp: bool) -> &'static str {
    match is_tp {
        true => "DÉFINIR TP",
        false => "DÉFINIR SL",
    }
}

pub(super) fn chart_loading_history_badge() -> &'static str {
    "[Chargement de l'historique...]"
}

pub(super) fn chart_close_section_hover() -> &'static str {
    "Fermer la section du graphique"
}

pub(super) fn quick_order_open_hover() -> &'static str {
    "Ordre rapide"
}

pub(super) fn quick_order_close_hover() -> &'static str {
    "Réduire l'ordre rapide"
}

pub(super) fn quick_order_lots_hover() -> &'static str {
    "Taille du lot (glisser ou saisir)"
}

pub(super) fn quick_order_sell() -> &'static str {
    "VENDRE"
}

pub(super) fn quick_order_buy() -> &'static str {
    "ACHETER"
}

pub(super) fn chart_retry_load_btn() -> &'static str {
    "Réessayer"
}

pub(super) fn chart_waiting_for_candles(symbol: &str, timeframe: &str) -> String {
    format!(
        "En attente des bougies {symbol} ({timeframe})...\nVérifiez que MetaTrader 5 est lancé."
    )
}

pub(super) fn chart_timed_out_loading(symbol: &str, timeframe: &str) -> String {
    format!(
        "Délai dépassé lors du chargement des bougies {symbol} ({timeframe}).\nCliquez sur Réessayer ou vérifiez MetaTrader 5."
    )
}

pub(super) fn chart_auto_pill_label() -> &'static str {
    "AUTO"
}

pub(super) fn chart_market_closed_label() -> &'static str {
    "Fermé"
}

pub(super) fn chart_magnifier_loading(timeframe: &str) -> String {
    format!("Chargement {timeframe}...")
}

pub(super) fn chart_magnifier_no_data(timeframe: &str) -> String {
    format!("Aucune donnée {timeframe}")
}

pub(super) fn broadcast_lot_mode_label(same_lot: bool) -> &'static str {
    match same_lot {
        true => "Même lot partout",
        false => "Capital proportionnel",
    }
}
