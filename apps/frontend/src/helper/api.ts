import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen, UnlistenFn } from "@tauri-apps/api/event";
import { createMock } from "./mock";

export type CosmicMode = "never" | "inspiration" | "always";

export type FracRect = { x: number; y: number; w: number; h: number };

export type HelperConfig = {
    autoAccept: boolean;
    autoAcceptDelay: number;
    chatOcr: boolean;
    ocrRegion: FracRect | null;
    ocrLanguage: string;
    ocrIntervalMs: number;
    /** Capture the game window itself (other windows on top don't matter). */
    captureWindow: boolean;
    /** Keep a chat-reading log + pictures in the debug folder. */
    ocrDebug: boolean;
    tracker: {
        cosmicMode: CosmicMode;
        pingDelay: number;
        warnBefore: number;
    };
    overlay: OverlayConfig;
    voice: {
        enabled: boolean;
        warn: boolean;
        announceDetect: boolean;
        announceAccept: boolean;
        volume: number;
    };
    hotkeys: {
        enabled: boolean;
        slots: string[];
        copySummary: string;
        toggleOverlayEdit: string;
        toggleOverlay: string;
    };
    autoSwitchTab: boolean;
    focusOnChampSelect: boolean;
    aramAugments: boolean;
    onboarded: boolean;
    /** Look up the enemy team's recent games when a match starts. */
    scoutEnemies: boolean;
    /** Collect Challenger/GM rune pages in the background. */
    collectHighelo: boolean;
};

export type OverlayPosition = "left" | "top" | "right" | "custom";

export type OverlayConfig = {
    enabled: boolean;
    position: OverlayPosition;
    x: number;
    y: number;
    scale: number;
    layout: "vertical" | "horizontal";
    clickable: boolean;
    hideWhenUnfocused: boolean;
    opacity: number;
    style: "list" | "icons";
    onlyCooldown: boolean;
    /** Inhibitor / Baron / Elder timers under the Flash list. */
    objectives: boolean;
};

export type EnemyView = {
    index: number;
    championId: string;
    championName: string;
    position: string;
    hasFlash: boolean;
    flashSlot: number;
    cooldown: number;
    haste: number;
    cosmicAssumed: boolean;
    boots: boolean;
    usedAt: number | null;
    readyAt: number | null;
    remaining: number;
    source: string;
};

export type LogEntry = { gameTime: number; text: string; kind: string };

export type Snapshot = {
    /** idle | loading (loading screen) | live | preview */
    phase: "idle" | "loading" | "live" | "preview";
    inGame: boolean;
    preview: boolean;
    gameTime: number;
    gameMode: string;
    enemies: EnemyView[];
    log: LogEntry[];
    /** "ORDER" = blue side, "CHAOS" = red side, "" = unknown */
    myTeam: string;
    objectives: ObjectiveView[];
};

export type ObjectiveView = {
    /** inhib | baron | elder */
    kind: string;
    /** inhib: whose inhibitor is down; buffs: who has it */
    side: "ally" | "enemy";
    lane: string;
    remaining: number;
};

export type Status = {
    lcuConnected: boolean;
    lcuError: string | null;
    phase: string;
    acceptCount: number;
    acceptPendingSecs: number | null;
    gameWindow: boolean;
    gameWindowSize: [number, number] | null;
    captureMethod: string;
    captureError: string | null;
    ocrLanguage: string;
    ocrLanguages: string[];
    ocrError: string | null;
    ocrActive: boolean;
    ocrMs: number;
    ocrCount: number;
    lastOcrLines: string[];
    lastDetection: string | null;
    overlayEdit: boolean;
    overlayVisible: boolean;
    /** fullscreen | windowed | borderless | "" (unknown) */
    windowMode: string;
    acceptSkipped: boolean;
    /** Share (0..1) of the chat area hidden behind LoL Helper's own windows. */
    chatCovered: number;
};

export type HelperState = {
    snapshot: Snapshot;
    status: Status;
    overlay: OverlayConfig;
};

export type PreviewImage = {
    pngBase64: string;
    /** The chat area as the OCR receives it (black text on white). */
    ocrPngBase64: string | null;
    width: number;
    height: number;
    isGame: boolean;
    region: FracRect;
    autoRegion: FracRect;
    lines: string[];
};

export type RunePage = {
    primary: number;
    sub: number;
    /** 4 primary + 2 secondary perk ids */
    perks: number[];
    /** 3 stat shards */
    shards: number[];
};

export type MatchSummary = {
    gameId: number;
    queueId: number;
    created: number;
    minutes: number;
    championId: number;
    win: boolean;
    kills: number;
    deaths: number;
    assists: number;
    cs: number;
    damage: number;
    gold: number;
    vision: number;
    position: string;
    gameVersion: string;
    runes: RunePage | null;
    /** 0..10 */
    score: number;
};

export type Aggregate = {
    games: number;
    wins: number;
    kills: number;
    deaths: number;
    assists: number;
    score: number;
};

export type ScoutPlayer = {
    riotId: string;
    championId: number;
    position: string;
    rank: {
        tier: string;
        division: string;
        lp: number;
        wins: number;
        losses: number;
    } | null;
    hidden: boolean;
    recent: MatchSummary[];
    total: Aggregate;
    onChamp: Aggregate;
    cosmic: boolean | null;
};

export type ScoutState = {
    generation: number;
    loading: boolean;
    players: ScoutPlayer[];
    error: string | null;
    /** OP.GG region slug, "" when unknown */
    region: string;
};

export type RuneContext = {
    inChampSelect: boolean;
    championId: number;
    position: string;
    mapId: number;
    queueId: number;
    allies: number[];
    enemies: number[];
};

export type HighEloState = {
    crawling: boolean;
    playersDone: number;
    playersTotal: number;
    samples: number;
    updatedAt: number;
    error: string | null;
};

export type PageStat = { page: RunePage; games: number; wins: number };

export type HighEloResult = {
    pages: PageStat[];
    championGames: number;
    state: HighEloState;
};

export type AugmentHit = {
    id: number;
    name: string;
    tier: string;
    rarity: string;
    x: number;
    y: number;
    w: number;
    h: number;
    score: number;
};

export type AugmentView = { hits: AugmentHit[]; preview: boolean };

export type Release = {
    version: string;
    notes: string;
    publishedAt: string;
    exeUrl: string;
    exeSize: number;
};

export type UpdateInfo = {
    current: string;
    repo: string | null;
    available: boolean;
    latest: Release | null;
    error: string | null;
};

export type UpdateProgress = {
    stage: "download" | "verify" | "restart";
    percent: number;
};

const mock = isTauri()
    ? null
    : createMock(new URLSearchParams(location.search));

function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
    if (mock) return mock.invoke(cmd, args) as Promise<T>;
    return invoke<T>(cmd, args);
}

export const api = {
    isMock: mock !== null,
    getState: () => call<HelperState>("get_helper_state"),
    getConfig: () => call<HelperConfig>("get_helper_config"),
    setConfig: (config: HelperConfig) =>
        call<string[]>("set_helper_config", { config }),
    resetConfig: () => call<HelperConfig>("reset_helper_config"),
    toggle: (index: number) => call<void>("flash_toggle", { index }),
    adjust: (index: number, delta: number) =>
        call<void>("flash_adjust", { index, delta }),
    reset: (index?: number) => call<void>("flash_reset", { index }),
    setPreview: (on: boolean) => call<void>("set_preview", { on }),
    copySummary: () => call<string>("copy_summary"),
    setOverlayEdit: (on: boolean) => call<void>("set_overlay_edit", { on }),
    commitOverlayPosition: () => call<void>("overlay_commit_position"),
    testVoice: (text: string) => call<void>("test_voice", { text }),
    capturePreview: () => call<PreviewImage>("capture_preview"),
    skipAccept: (skip: boolean) => call<void>("skip_accept", { skip }),
    openDebugFolder: () => call<string>("open_debug_folder"),
    getScout: () => call<ScoutState>("get_scout"),
    getRuneContext: () => call<RuneContext>("get_rune_context"),
    getRecommendedRunes: (championId: number, position: string, mapId: number) =>
        call<RunePage[]>("get_recommended_runes", { championId, position, mapId }),
    getHighEloRunes: (championId: number, position: string) =>
        call<HighEloResult>("get_highelo_runes", { championId, position }),
    applyRunePage: (name: string, page: RunePage) =>
        call<void>("apply_rune_page", { name, page }),
    getAugments: () => call<AugmentView>("get_augments"),
    previewAugments: () => call<void>("preview_augments"),
    getUpdateInfo: () => call<UpdateInfo>("get_update_info"),
    checkUpdate: () => call<UpdateInfo>("check_update"),
    installUpdate: () => call<void>("install_update"),
};

export function onEvent<T>(
    name: string,
    cb: (payload: T) => void,
): Promise<UnlistenFn> {
    if (mock) return Promise.resolve(() => {});
    return listen<T>(name, (e) => cb(e.payload));
}

export function formatClock(secs: number) {
    const s = Math.max(0, Math.round(secs));
    return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
}

export const POSITION_LABEL: Record<string, string> = {
    TOP: "上路",
    JUNGLE: "打野",
    MIDDLE: "中路",
    BOTTOM: "下路",
    UTILITY: "輔助",
};

export const PHASE_LABEL: Record<string, string> = {
    None: "大廳",
    Lobby: "房間中",
    Matchmaking: "排隊中",
    ReadyCheck: "找到對戰",
    ChampSelect: "選角中",
    GameStart: "載入中",
    InProgress: "遊戲中",
    WaitingForStats: "結算中",
    PreEndOfGame: "結算中",
    EndOfGame: "對戰結束",
    Reconnect: "重新連線",
};
