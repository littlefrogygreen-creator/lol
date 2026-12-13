// In-browser stand-in for the Tauri backend, used when the UI runs outside the
// desktop app (web build / development / screenshots).
//
// URL parameters pick a scenario:
//   ?demo=idle | readycheck | champselect | loading | live (default) | preview
//   ?onboarding        show the first-run guide
//   ?edit              overlay in "move" mode
//   ?style=icons       overlay style,  ?layout=horizontal,  ?pos=left|top|right
//   ?fullscreen        game reports exclusive fullscreen
//   ?noocr             Windows has no Chinese OCR pack
//   ?offline           League client not running
import type {
    EnemyView,
    HelperConfig,
    HelperState,
    LogEntry,
    Snapshot,
} from "./api";
import {
    mockHighElo,
    mockRecommended,
    mockRuneContext,
    mockScout,
} from "./mockScout";

export const DEFAULT_CONFIG: HelperConfig = {
    autoAccept: true,
    autoAcceptDelay: 1,
    chatOcr: true,
    ocrRegion: null,
    ocrLanguage: "auto",
    ocrIntervalMs: 350,
    captureWindow: true,
    ocrDebug: true,
    tracker: { cosmicMode: "inspiration", pingDelay: 1.5, warnBefore: 30 },
    overlay: {
        enabled: true,
        position: "left",
        x: 0.005,
        y: 0.2,
        scale: 1,
        layout: "vertical",
        clickable: false,
        hideWhenUnfocused: true,
        opacity: 0.95,
        style: "list",
        onlyCooldown: false,
        objectives: true,
    },
    voice: {
        enabled: true,
        warn: true,
        announceDetect: false,
        announceAccept: false,
        volume: 0.8,
    },
    hotkeys: {
        enabled: false,
        slots: [1, 2, 3, 4, 5].map((i) => `Ctrl+Shift+${i}`),
        copySummary: "Ctrl+Shift+0",
        toggleOverlayEdit: "Ctrl+Shift+O",
        toggleOverlay: "Ctrl+Shift+H",
    },
    autoSwitchTab: true,
    focusOnChampSelect: false,
    aramAugments: true,
    onboarded: false,
    scoutEnemies: true,
    collectHighelo: true,
};

type Enemy = Omit<EnemyView, "remaining">;

function team(
    rows: [string, string, string, number, number, boolean][],
): Enemy[] {
    return rows.map(([id, name, pos, slot, haste, insp], index) => {
        const h = haste + (insp ? 18 : 0);
        return {
            index,
            championId: id,
            championName: name,
            position: pos,
            hasFlash: slot > 0,
            flashSlot: slot,
            cooldown: (300 * 100) / (100 + h),
            haste: h,
            cosmicAssumed: insp,
            boots: haste > 0,
            usedAt: null,
            readyAt: null,
            source: "",
        };
    });
}

const LIVE_TEAM = (): Enemy[] =>
    team([
        ["Gangplank", "剛普朗克", "TOP", 2, 0, false],
        ["LeeSin", "李星", "JUNGLE", 2, 0, false],
        ["Anivia", "艾妮維亞", "MIDDLE", 1, 0, true],
        ["Yasuo", "犽宿", "BOTTOM", 1, 10, true],
        ["Lulu", "露璐", "UTILITY", 1, 0, true],
    ]);

const PREVIEW_TEAM = (): Enemy[] =>
    team([
        ["Garen", "蓋倫", "TOP", 2, 0, false],
        ["LeeSin", "李星", "JUNGLE", 2, 0, false],
        ["Ahri", "阿璃", "MIDDLE", 1, 0, true],
        ["Jinx", "吉茵珂絲", "BOTTOM", 1, 0, false],
        ["Thresh", "瑟雷西", "UTILITY", 1, 0, true],
    ]);

const LCU_PHASE: Record<string, string> = {
    idle: "Lobby",
    readycheck: "ReadyCheck",
    champselect: "ChampSelect",
    loading: "GameStart",
    live: "InProgress",
    preview: "Lobby",
};

export function createMock(params: URLSearchParams) {
    const scenario = params.get("demo") ?? "live";
    let config: HelperConfig = structuredClone(DEFAULT_CONFIG);
    config.onboarded = !params.has("onboarding");
    if (params.get("style") === "icons") config.overlay.style = "icons";
    if (params.get("layout") === "horizontal")
        config.overlay.layout = "horizontal";
    const pos = params.get("pos");
    if (pos === "top" || pos === "right" || pos === "left") {
        config.overlay.position = pos;
        config.overlay.layout = pos === "top" ? "horizontal" : "vertical";
    }
    if (scenario === "readycheck") config.autoAcceptDelay = 3;

    let phase: Snapshot["phase"] =
        scenario === "loading"
            ? "loading"
            : scenario === "live"
              ? "live"
              : scenario === "preview"
                ? "preview"
                : "idle";
    const lcuPhase = LCU_PHASE[scenario] ?? "Lobby";
    const offline = params.has("offline");

    const t0 = performance.now() / 1000;
    const elapsed = () => performance.now() / 1000 - t0;
    let baseTime =
        phase === "live" ? 14 * 60 + 5 : phase === "preview" ? 3 * 60 : 0;
    const gameTime = () =>
        phase === "loading" ? 0 : phase === "idle" ? 0 : baseTime + elapsed();

    let enemies: Enemy[] =
        phase === "preview"
            ? PREVIEW_TEAM()
            : phase === "idle"
              ? []
              : LIVE_TEAM();
    let log: LogEntry[] = [];
    let skipped = false;

    const use = (i: number, at: number, source: string) => {
        const e = enemies[i];
        e.usedAt = at;
        e.readyAt = at + e.cooldown;
        e.source = source;
        log.unshift({
            gameTime: gameTime(),
            text: `${e.championName} 閃現已使用（${source}）`,
            kind: source === "聊天" ? "chat" : "manual",
        });
    };

    if (phase === "loading") {
        log.push({
            gameTime: 0,
            text: "載入畫面：已認出敵方 剛普朗克(上) 李星(野) 艾妮維亞(中) 犽宿(下) 露璐(輔)",
            kind: "match",
        });
    }
    if (phase === "live") {
        log.push({
            gameTime: 0,
            text: "對局開始：剛普朗克(上) 李星(野) 艾妮維亞(中) 犽宿(下) 露璐(輔)",
            kind: "match",
        });
        use(1, gameTime() - 200, "聊天");
        use(3, gameTime() - 268, "聊天");
        use(2, gameTime() - 30, "手動");
    }
    if (phase === "preview") {
        use(1, gameTime() - 120, "示範");
        use(2, gameTime() - 250, "示範");
    }

    let overlayEdit = params.has("edit");
    let acceptAt =
        scenario === "readycheck" ? performance.now() / 1000 + 2.4 : null;

    const state = (): HelperState => {
        const gt = gameTime();
        let acceptPendingSecs: number | null = null;
        if (acceptAt && config.autoAccept && !skipped) {
            acceptPendingSecs = acceptAt - performance.now() / 1000;
            if (acceptPendingSecs < 0) {
                acceptAt = performance.now() / 1000 + 3; // loop for the demo
                acceptPendingSecs = 3;
            }
        }
        return {
            snapshot: {
                phase,
                inGame: phase === "live" || phase === "loading",
                preview: phase === "preview",
                gameTime: gt,
                gameMode: "CLASSIC",
                enemies: enemies.map((e) => {
                    const remaining = e.readyAt
                        ? Math.max(0, e.readyAt - gt)
                        : 0;
                    if (e.readyAt && remaining <= 0) {
                        e.readyAt = null;
                        e.usedAt = null;
                    }
                    return { ...e, remaining };
                }),
                log: [...log],
                myTeam: phase === "live" || phase === "preview" ? "ORDER" : "",
                objectives:
                    phase === "live" || phase === "preview"
                        ? (
                              [
                                  { kind: "inhib", side: "enemy", lane: "MID", remaining: 212 - (elapsed() % 200) },
                                  { kind: "baron", side: "ally", lane: "", remaining: 95 - (elapsed() % 90) },
                              ] as const
                          ).map((o) => ({ ...o }))
                        : [],
            },
            status: {
                lcuConnected: !offline,
                lcuError: offline ? "找不到英雄聯盟客戶端" : null,
                phase: offline ? "" : lcuPhase,
                acceptCount: 3,
                acceptPendingSecs,
                gameWindow: phase === "live" || phase === "loading",
                gameWindowSize: [1920, 1080],
                captureMethod: phase === "live" ? "DXGI" : "",
                captureError: null,
                ocrLanguage: params.has("noocr") ? "en-US" : "zh-Hant-TW",
                ocrLanguages: params.has("noocr")
                    ? ["en-US"]
                    : ["zh-Hant-TW", "en-US"],
                ocrError: null,
                ocrActive: phase === "live",
                ocrMs: phase === "live" ? 64 : 0,
                ocrCount: phase === "live" ? 1287 : 0,
                lastOcrLines:
                    phase === "live"
                        ? [
                              "Dondo ( 凱 莎 ) : 宿 已 用 閃 現",
                              "無 冠 名 人 唐 ( 拉 夫 ) 發 出 信 號 吿 知 所 有 人 敵 人 消 失",
                              "TI Fuker ( 卡 蜜 兒 ) : 等 候 E : 3 秒",
                          ]
                        : [],
                lastDetection:
                    phase === "live"
                        ? "犽宿 ← Dondo ( 凱 莎 ) : 宿 已 用 閃 現"
                        : null,
                overlayEdit,
                overlayVisible: phase !== "idle",
                windowMode: params.has("fullscreen")
                    ? "fullscreen"
                    : phase === "idle"
                      ? ""
                      : "borderless",
                acceptSkipped: skipped,
                chatCovered:
                    phase === "live" && params.has("covered") ? 0.42 : 0,
            },
            overlay: config.overlay,
        };
    };

    const invoke = async (cmd: string, args: any = {}): Promise<unknown> => {
        switch (cmd) {
            case "get_helper_state":
                return state();
            case "get_helper_config":
                return structuredClone(config);
            case "set_helper_config":
                config = structuredClone(args.config);
                return [];
            case "reset_helper_config":
                config = {
                    ...structuredClone(DEFAULT_CONFIG),
                    onboarded: config.onboarded,
                };
                return config;
            case "set_preview":
                if (args.on && phase === "idle") {
                    phase = "preview";
                    baseTime = 3 * 60 - elapsed();
                    enemies = PREVIEW_TEAM();
                    log = [];
                    use(1, gameTime() - 120, "示範");
                    use(2, gameTime() - 250, "示範");
                } else if (!args.on && phase === "preview") {
                    phase = "idle";
                    enemies = [];
                    log = [];
                }
                return;
            case "flash_toggle": {
                const e = enemies[args.index];
                if (!e) return;
                if (e.readyAt && e.readyAt > gameTime()) {
                    e.readyAt = null;
                    e.usedAt = null;
                } else use(args.index, gameTime(), "手動");
                return;
            }
            case "flash_adjust": {
                const e = enemies[args.index];
                if (e?.readyAt) e.readyAt += args.delta;
                return;
            }
            case "flash_reset":
                for (const e of enemies)
                    if (args.index == null || e.index === args.index) {
                        e.readyAt = null;
                        e.usedAt = null;
                    }
                return;
            case "copy_summary":
                return "犽宿 閃 18:31 | 李星 閃 18:51";
            case "set_overlay_edit":
                overlayEdit = args.on;
                return;
            case "open_debug_folder":
                return "C:\\Users\\you\\AppData\\Roaming\\lol-helper\\debug";
            case "get_scout":
                return scenario === "noscout"
                    ? { generation: 0, loading: false, players: [], error: null, region: "" }
                    : mockScout();
            case "get_rune_context":
                return mockRuneContext();
            case "get_recommended_runes":
                return mockRecommended(args.championId);
            case "get_highelo_runes":
                return mockHighElo(args.championId);
            case "apply_rune_page":
                if (params.has("runesfull"))
                    throw "符文頁已滿：請在客戶端刪掉一頁，或把目前這頁設成可編輯。";
                return;
            case "get_augments":
                return { hits: [], preview: false };
            case "preview_augments":
                return;
            case "get_update_info":
            case "check_update":
                return {
                    current: "1.0.0",
                    repo: "littlefrogygreen-creator/lol",
                    available: params.has("update"),
                    latest: {
                        version: params.has("update") ? "1.1.0" : "1.0.0",
                        notes: "• 新的選角畫面\n• 自動更新",
                        publishedAt: "2026-12-13T00:00:00Z",
                        exeUrl: "",
                        sigUrl: "",
                    },
                    error: null,
                };
            case "install_update":
                throw "網頁預覽無法更新";
            case "skip_accept":
                skipped = args.skip;
                return;
            case "capture_preview": {
                if (phase !== "live")
                    throw "找不到遊戲視窗。請先進入遊戲（例如訓練模式）再開啟這個畫面。";
                const auto = {
                    x: 0.006 * (1080 / 1920),
                    y: 0.5,
                    w: 0.58 * (1080 / 1920),
                    h: 0.345,
                };
                return {
                    pngBase64: fakeGameShot(auto),
                    ocrPngBase64: fakeOcrView(),
                    width: 1280,
                    height: 720,
                    isGame: true,
                    region: config.ocrRegion ?? auto,
                    autoRegion: auto,
                    lines: [
                        "[14:02] Dondo (凱莎): 宿 已用閃現",
                        "[14:03] TI Fuker (卡蜜兒): 等候 E: 3 秒",
                    ],
                };
            }
            default:
                return;
        }
    };

    return { invoke };
}

/** A stand-in for the cleaned-up chat crop the OCR receives. */
function fakeOcrView() {
    const cv = document.createElement("canvas");
    cv.width = 900;
    cv.height = 300;
    const g = cv.getContext("2d")!;
    g.fillStyle = "#fff";
    g.fillRect(0, 0, 900, 300);
    g.fillStyle = "#000";
    g.font = "bold 34px 'Noto Sans TC', sans-serif";
    [
        "[14:01] 無冠名人唐 (拉夫) 發出信號：敵人消失",
        "[14:02] Dondo (凱莎): 犽宿 閃現",
        "[14:03] TI Fuker (卡蜜兒): 等候 E: 3 秒",
        "[14:04] 你已擊殺 李星",
    ].forEach((t, i) => g.fillText(t, 14, 160 + i * 44));
    return cv.toDataURL("image/png").split(",")[1];
}

/** A stand-in "game screenshot" for the chat-area picker in the web preview. */
function fakeGameShot(chat: { x: number; y: number; w: number; h: number }) {
    const W = 1280;
    const H = 720;
    const cv = document.createElement("canvas");
    cv.width = W;
    cv.height = H;
    const g = cv.getContext("2d")!;
    const bg = g.createLinearGradient(0, 0, W, H);
    bg.addColorStop(0, "#2d3b2a");
    bg.addColorStop(0.5, "#3c4a33");
    bg.addColorStop(1, "#24301f");
    g.fillStyle = bg;
    g.fillRect(0, 0, W, H);
    // river + lanes
    g.strokeStyle = "rgba(70,110,140,.55)";
    g.lineWidth = 70;
    g.beginPath();
    g.moveTo(-50, 160);
    g.bezierCurveTo(400, 300, 800, 380, 1330, 560);
    g.stroke();
    g.strokeStyle = "rgba(150,130,90,.35)";
    g.lineWidth = 40;
    g.beginPath();
    g.moveTo(0, 700);
    g.lineTo(1280, 40);
    g.stroke();
    // HUD bar + minimap
    g.fillStyle = "#101418";
    g.fillRect(380, 640, 520, 80);
    g.strokeStyle = "#8a6a2f";
    g.lineWidth = 3;
    g.strokeRect(380, 640, 520, 80);
    g.fillStyle = "#1b2a22";
    g.fillRect(1080, 520, 200, 200);
    g.strokeRect(1080, 520, 200, 200);
    // chat
    const cx = chat.x * W + 6;
    let cy = chat.y * H + chat.h * H - 110;
    g.font = "16px 'Microsoft JhengHei', 'Noto Sans TC', sans-serif";
    const lines: [string, string][] = [
        ["#8fd3ff", "[14:01] 無冠名人唐 (拉夫) 發出信號：敵人消失"],
        ["#ffffff", "[14:02] Dondo (凱莎): 宿 已用閃現"],
        ["#ffffff", "[14:03] TI Fuker (卡蜜兒): 等候 E: 3 秒"],
        ["#c8c8c8", "[14:04] 你已擊殺 李星"],
    ];
    for (const [color, text] of lines) {
        g.fillStyle = "rgba(0,0,0,.55)";
        g.fillText(text, cx + 1, cy + 1);
        g.fillStyle = color;
        g.fillText(text, cx, cy);
        cy += 24;
    }
    return cv.toDataURL("image/png").split(",")[1];
}
