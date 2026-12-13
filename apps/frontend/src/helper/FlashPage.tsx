import {
    Component,
    For,
    Index,
    JSX,
    Match,
    Show,
    Switch,
    createSignal,
} from "solid-js";
import toast from "solid-toast";
import { api, EnemyView, formatClock, POSITION_LABEL } from "./api";
import { ARCANE, championLoadingUrl, flashIconUrl } from "./ddragon";
import { RegionPicker } from "./RegionPicker";
import { helper } from "./store";
import { ArtCollage, Panel, Toggle } from "./ui";

/* ── enemy card ──────────────────────────────────────────────────────── */

const EnemyCard: Component<{
    enemy: EnemyView;
    loading: boolean;
    delay: number;
}> = (props) => {
    const down = () => props.enemy.remaining > 0;
    const warn = () =>
        down() && props.enemy.remaining <= helper.config.tracker.warnBefore;
    const toggle = () =>
        !props.loading &&
        props.enemy.hasFlash &&
        api.toggle(props.enemy.index).then(helper.poll);
    const details = () =>
        [
            `閃現冷卻 ${Math.round(props.enemy.cooldown)} 秒`,
            props.enemy.boots ? "艾歐尼亞之靴" : "",
            props.enemy.cosmicAssumed ? "銀河視界" : "",
            props.enemy.source ? `來源：${props.enemy.source}` : "",
        ]
            .filter(Boolean)
            .join(" · ");
    return (
        <div
            class="hx-card hx-rise h-[380px] flex flex-col"
            style={{ "animation-delay": `${props.delay}ms` }}
            title={details()}
        >
            <img
                class="hx-card-art"
                src={championLoadingUrl(props.enemy.championId)}
                alt={props.enemy.championName}
                draggable={false}
                style={{
                    filter: down()
                        ? "grayscale(0.75) brightness(0.55) contrast(1.1)"
                        : props.enemy.hasFlash
                          ? "none"
                          : "grayscale(0.4) brightness(0.7)",
                }}
            />
            <div class="hx-card-shade" />
            <div class="hx-card-frame" />

            <div class="relative p-3">
                <span class="hx-tc text-[13px] text-ink bg-paper px-2 py-0.5 border border-vi">
                    {POSITION_LABEL[props.enemy.position] ??
                        `#${props.enemy.index + 1}`}
                </span>
            </div>

            <button
                class="relative flex-1 cursor-pointer disabled:cursor-default"
                disabled={props.loading || !props.enemy.hasFlash}
                onClick={toggle}
            >
                <Show when={down()}>
                    <div class="absolute inset-x-0 top-[16%] flex justify-center">
                        <span
                            class="hx-title hx-outline-text text-[64px] tabular-nums"
                            style={{ color: warn() ? "#f0a43a" : "#f7f2ea" }}
                        >
                            {formatClock(props.enemy.remaining)}
                        </span>
                    </div>
                </Show>
            </button>

            <div class="relative px-4 pb-4 flex flex-col gap-2.5">
                <div class="flex items-end justify-between gap-2">
                    <div class="hx-tc text-[24px] text-ink leading-none truncate drop-shadow-[0_2px_2px_rgba(0,0,0,0.8)]">
                        {props.enemy.championName}
                    </div>
                    <Show when={props.enemy.hasFlash}>
                        <img
                            src={flashIconUrl()}
                            alt="閃現"
                            class="w-7 h-7 border-2 border-vi rounded-sm shrink-0"
                            style={{
                                filter: down()
                                    ? "grayscale(1) brightness(.6)"
                                    : "none",
                            }}
                        />
                    </Show>
                </div>

                <Switch>
                    <Match when={!props.enemy.hasFlash}>
                        <div class="hx-tc text-[15px] text-neutral-400">
                            沒帶閃現
                        </div>
                    </Match>
                    <Match when={down()}>
                        <div class="h-1.5 bg-paper/15 overflow-hidden">
                            <div
                                class="h-full"
                                style={{
                                    width: `${(props.enemy.remaining / Math.max(1, props.enemy.cooldown)) * 100}%`,
                                    background: warn()
                                        ? "var(--color-amber)"
                                        : "var(--color-vi)",
                                }}
                            />
                        </div>
                    </Match>
                    <Match when={true}>
                        <div class="flex">
                            <span
                                class="hx-tc text-[17px] text-night hx-paint px-2"
                                style={{ "--paint": "var(--color-hex)" }}
                            >
                                閃現可用
                            </span>
                        </div>
                    </Match>
                </Switch>

                <Show when={!props.loading && props.enemy.hasFlash}>
                    <div class="flex gap-1.5">
                        <Show
                            when={down()}
                            fallback={
                                <button
                                    class="hx-btn hx-btn-red hx-btn-sm flex-1"
                                    onClick={toggle}
                                >
                                    已用閃現
                                </button>
                            }
                        >
                            <button
                                class="hx-btn hx-btn-ghost hx-btn-sm flex-1"
                                onClick={() =>
                                    api
                                        .adjust(props.enemy.index, -10)
                                        .then(helper.poll)
                                }
                            >
                                −10s
                            </button>
                            <button
                                class="hx-btn hx-btn-ghost hx-btn-sm flex-1"
                                onClick={() =>
                                    api
                                        .adjust(props.enemy.index, 10)
                                        .then(helper.poll)
                                }
                            >
                                +10s
                            </button>
                            <button
                                class="hx-btn hx-btn-paper hx-btn-sm flex-1"
                                onClick={() =>
                                    api
                                        .reset(props.enemy.index)
                                        .then(helper.poll)
                                }
                            >
                                清除
                            </button>
                        </Show>
                    </div>
                </Show>
            </div>
        </div>
    );
};

/* ── page ────────────────────────────────────────────────────────────── */

export const FlashPage: Component<{ goSettings: () => void }> = (props) => {
    const snap = () => helper.state()?.snapshot;
    const status = () => helper.state()?.status;
    const phase = () => snap()?.phase ?? "idle";

    const copy = async () => {
        const text = await api.copySummary();
        toast.success(`已複製「${text}」`, { duration: 3000 });
    };

    return (
        <div class="h-full overflow-y-auto hx-scroll px-6 pb-8 pt-2 flex flex-col gap-5 relative">
            <Hero />
            <Notices goSettings={props.goSettings} />

            <Show when={phase() !== "idle"} fallback={<IdleView />}>
                <div class="grid grid-cols-5 gap-4">
                    {/* Index, not For: the snapshot is a fresh object every poll. */}
                    <Index each={snap()?.enemies}>
                        {(e, i) => (
                            <EnemyCard
                                enemy={e()}
                                loading={phase() === "loading"}
                                delay={i * 60}
                            />
                        )}
                    </Index>
                </div>

                <div class="flex items-center gap-3 flex-wrap">
                    <Show when={phase() !== "loading"}>
                        <button
                            class="hx-btn hx-btn-blue"
                            onClick={copy}
                            title="貼到遊戲聊天：Enter → Ctrl+V"
                        >
                            複製計時
                        </button>
                    </Show>
                    <Show when={phase() === "live"}>
                        <button
                            class="hx-btn hx-btn-ghost"
                            onClick={() => api.reset().then(helper.poll)}
                        >
                            全部重設
                        </button>
                    </Show>
                    <Show when={phase() === "preview"}>
                        <button
                            class="hx-btn hx-btn-ghost"
                            onClick={() =>
                                api.setPreview(false).then(helper.poll)
                            }
                        >
                            結束預覽
                        </button>
                    </Show>
                    <Show when={status()?.overlayEdit}>
                        <button
                            class="hx-btn"
                            onClick={() =>
                                api.setOverlayEdit(false).then(helper.poll)
                            }
                        >
                            位置調好了
                        </button>
                    </Show>
                    <div class="flex-1" />
                    <span class="hx-tc text-[15px] text-ink-soft">
                        遊戲中按 <span class="hx-kbd">Tab</span> → 點敵方的閃現
                        → 自動計時
                    </span>
                </div>

                <Show when={phase() !== "loading"}>
                    <div class="grid grid-cols-[3fr_2fr] gap-5">
                        <ChatPanel />
                        <LogPanel />
                    </div>
                </Show>
            </Show>
        </div>
    );
};

const Hero: Component = () => {
    const snap = () => helper.state()?.snapshot;
    const phase = () => snap()?.phase ?? "idle";
    const count = () => snap()?.enemies.length ?? 0;
    return (
        <div class="flex items-baseline gap-4 pt-3">
            <h1 class="hx-tc text-[40px] leading-none">
                <Switch>
                    <Match when={phase() === "idle"}>等待對局</Match>
                    <Match when={phase() === "loading"}>載入中</Match>
                    <Match when={phase() === "live"}>遊戲中</Match>
                    <Match when={phase() === "preview"}>預覽</Match>
                </Switch>
            </h1>
            <Show when={phase() === "live" || phase() === "preview"}>
                <span class="hx-title text-[40px] tabular-nums text-vi">
                    {formatClock(snap()?.gameTime ?? 0)}
                </span>
            </Show>
            <Show when={phase() === "loading" && count() > 0}>
                <span
                    class="hx-tc text-[18px] text-night hx-paint px-3"
                    style={{ "--paint": "var(--color-hex)" }}
                >
                    已認出敵方 {count()} 位英雄
                </span>
            </Show>
        </div>
    );
};

/** Problems the user should know about, each with the fix. */
const Notices: Component<{ goSettings: () => void }> = (props) => {
    const status = () => helper.state()?.status;
    const snap = () => helper.state()?.snapshot;
    const [hideMode, setHideMode] = createSignal(false);
    const noChineseOcr = () =>
        helper.config.chatOcr &&
        (status()?.ocrLanguages.length ?? 0) > 0 &&
        !status()!.ocrLanguages.some((l) => l.startsWith("zh"));
    return (
        <>
            <Show
                when={
                    !hideMode() &&
                    helper.config.overlay.enabled &&
                    status()?.windowMode === "fullscreen" &&
                    snap()?.phase !== "idle"
                }
            >
                <div
                    class="hx-note flex items-center gap-4"
                    style={{ "--note": "var(--color-amber)" }}
                >
                    <div class="flex-1">
                        <b class="hx-tc text-ink">
                            遊戲是「全螢幕」，畫面上的計時可能看不到
                        </b>
                        （計時和語音照常）。改成「無邊框」就一定看得到：遊戲內
                        Esc → 影像 → 視窗模式。
                    </div>
                    <button
                        class="hx-btn hx-btn-ghost hx-btn-sm"
                        onClick={() => setHideMode(true)}
                    >
                        知道了
                    </button>
                </div>
            </Show>
            <Show when={noChineseOcr()}>
                <div
                    class="hx-note flex items-center gap-4"
                    style={{ "--note": "var(--color-vi)" }}
                >
                    <div class="flex-1">
                        <b class="hx-tc text-ink">
                            缺少中文文字辨識，讀不到聊天。
                        </b>
                        Windows 設定 → 時間與語言 → 語言與地區 →
                        新增「中文(台灣)」→ 勾選「光學字元辨識」，再重開本程式。
                    </div>
                    <button
                        class="hx-btn hx-btn-ghost hx-btn-sm"
                        onClick={props.goSettings}
                    >
                        設定
                    </button>
                </div>
            </Show>
            <Show when={status()?.ocrError}>
                <div class="hx-note" style={{ "--note": "var(--color-vi)" }}>
                    <b class="hx-tc text-ink">聊天辨識出錯：</b>
                    {status()?.ocrError}
                </div>
            </Show>
        </>
    );
};

/* ── idle: readiness + art ───────────────────────────────────────────── */

type CheckState = "ok" | "warn" | "bad" | "wait";

/** One status line; the explanation only shows when something needs attention. */
const Check: Component<{
    state: CheckState;
    title: string;
    children?: JSX.Element;
    right?: JSX.Element;
}> = (props) => (
    <div class="hx-check items-center!">
        <div class="hx-check-mark" data-state={props.state}>
            <span>
                {props.state === "ok"
                    ? "✓"
                    : props.state === "wait"
                      ? "…"
                      : "!"}
            </span>
        </div>
        <div class="flex-1 min-w-0">
            <div class="hx-tc text-[15.5px]">{props.title}</div>
            <Show when={props.state !== "ok" && props.children}>
                <div class="hx-body text-[13px] leading-snug">
                    {props.children}
                </div>
            </Show>
        </div>
        <div class="shrink-0">{props.right}</div>
    </div>
);

export const Readiness: Component = () => {
    const status = () => helper.state()?.status;
    const c = helper.config;
    const set = helper.updateConfig;
    const zh = () => status()?.ocrLanguages.some((l) => l.startsWith("zh"));
    return (
        <div>
            <Check
                state={status()?.lcuConnected ? "ok" : "wait"}
                title={
                    status()?.lcuConnected
                        ? "英雄聯盟客戶端已連線"
                        : "等待英雄聯盟客戶端"
                }
            >
                打開客戶端就會自動連上。
            </Check>
            <Check
                state={c.autoAccept ? "ok" : "warn"}
                title="自動接受對戰"
                right={
                    <Toggle
                        value={c.autoAccept}
                        onChange={(v) => set((x) => (x.autoAccept = v))}
                    />
                }
            />
            <Check
                state={
                    !c.chatOcr
                        ? "warn"
                        : zh()
                          ? "ok"
                          : status()?.ocrLanguages.length
                            ? "bad"
                            : "wait"
                }
                title="讀聊天自動計時"
                right={
                    <Toggle
                        value={c.chatOcr}
                        onChange={(v) => set((x) => (x.chatOcr = v))}
                    />
                }
            >
                {!c.chatOcr
                    ? "關閉時只能手動點卡片。"
                    : "缺少中文文字辨識：Windows 設定 → 語言與地區 → 新增「中文(台灣)」並勾選「光學字元辨識」。"}
            </Check>
            <Check
                state={c.overlay.enabled ? "ok" : "warn"}
                title="遊戲畫面上顯示秒數"
                right={
                    <Toggle
                        value={c.overlay.enabled}
                        onChange={(v) => set((x) => (x.overlay.enabled = v))}
                    />
                }
            />
            <Check
                state={c.voice.enabled ? "ok" : "warn"}
                title="語音提醒"
                right={
                    <div class="flex items-center gap-3">
                        <button
                            class="hx-link"
                            onClick={() =>
                                api.testVoice("犽宿 閃現 30 秒後回來")
                            }
                        >
                            試聽
                        </button>
                        <Toggle
                            value={c.voice.enabled}
                            onChange={(v) => set((x) => (x.voice.enabled = v))}
                        />
                    </div>
                }
            />
        </div>
    );
};

const IdleView: Component = () => (
    <div class="grid grid-cols-[1fr_1fr] gap-6 items-start">
        <Panel title="準備狀態">
            <Readiness />
        </Panel>
        <div class="flex flex-col gap-4">
            <ArtCollage art={[ARCANE.jinx, ARCANE.ekko, ARCANE.vi]} class="h-[380px]" />
            <div class="flex items-center gap-4 px-2">
                <div class="hx-tc text-[17px] leading-relaxed flex-1">
                    載入畫面自動認出敵人 → 隊友點閃現就計時 →
                    秒數直接顯示在遊戲裡
                </div>
                <button
                    class="hx-btn shrink-0"
                    onClick={() => api.setPreview(true).then(helper.poll)}
                >
                    先預覽看看
                </button>
            </div>
        </div>
    </div>
);

/* ── live panels ─────────────────────────────────────────────────────── */

const ChatPanel: Component = () => {
    const status = () => helper.state()?.status;
    const [raw, setRaw] = createSignal(false);
    const [picker, setPicker] = createSignal(false);
    const covered = () =>
        helper.config.chatOcr && (status()?.chatCovered ?? 0) > 0.03;
    const line = () => {
        const s = status();
        if (!helper.config.chatOcr)
            return { state: "warn", text: "已關閉，只能手動標記" };
        if (s?.ocrError) return { state: "bad", text: "出錯了，請看上方說明" };
        if (s?.ocrActive)
            return {
                state: "on",
                text:
                    s.captureMethod === "WGC"
                        ? "正在讀聊天室（直接讀遊戲視窗）"
                        : "正在讀聊天室",
            };
        return { state: "idle", text: "待機中" };
    };
    return (
        <Panel
            title="聊天自動辨識"
            right={
                <Toggle
                    value={helper.config.chatOcr}
                    onChange={(v) =>
                        helper.updateConfig((c) => (c.chatOcr = v))
                    }
                />
            }
        >
            <div class="flex items-center gap-2.5 mb-3">
                <span
                    class="hx-dot"
                    data-on={line().state === "on"}
                    data-warn={line().state === "warn"}
                    data-bad={line().state === "bad"}
                />
                <span class="hx-tc text-[15px]">{line().text}</span>
                <div class="flex-1" />
                <button
                    class="hx-link text-[12px]!"
                    onClick={() => setPicker(true)}
                >
                    檢查範圍
                </button>
                <button
                    class="hx-link text-[12px]!"
                    title="辨識紀錄和閃現訊息的截圖，回報問題時附上"
                    onClick={async () => {
                        try {
                            const dir = await api.openDebugFolder();
                            toast(`除錯資料在：${dir}`, { duration: 6000 });
                        } catch (e) {
                            toast.error(String(e));
                        }
                    }}
                >
                    除錯資料
                </button>
                <button
                    class="hx-link text-[12px]!"
                    onClick={() => setRaw(!raw())}
                >
                    {raw() ? "收起" : "讀到的文字"}
                </button>
            </div>
            <Show when={covered()}>
                <div
                    class="hx-note mb-2"
                    style={{ "--note": "var(--color-hex)" }}
                >
                    <span class="hx-tc text-ink">這個視窗蓋住了聊天室。</span>
                    被蓋住的地方讀不到，把 LoL Helper 移開或切回遊戲就好。
                </div>
            </Show>
            <Show when={status()?.lastDetection}>
                <div class="hx-note" style={{ "--note": "var(--color-hex)" }}>
                    <span class="hx-tc text-ink">最近：</span>
                    {status()?.lastDetection}
                </div>
            </Show>
            <Show when={raw()}>
                <div class="hx-body text-[12px] mt-2">
                    聊天室其他訊息讀成怪字是正常的，只有「英雄 閃現」那種訊息會用到。
                </div>
                <div class="mt-1 bg-night text-ink-2 p-2 font-mono text-xs h-24 overflow-y-auto hx-scroll rounded-sm">
                    <For
                        each={status()?.lastOcrLines}
                        fallback={<div class="opacity-50">（尚無內容）</div>}
                    >
                        {(l) => <div class="truncate">{l}</div>}
                    </For>
                </div>
            </Show>
            <Show when={picker()}>
                <RegionPicker onClose={() => setPicker(false)} />
            </Show>
        </Panel>
    );
};

const LogPanel: Component = () => {
    const snap = () => helper.state()?.snapshot;
    const color: Record<string, string> = {
        chat: "var(--color-hex)",
        manual: "var(--color-vi)",
        ready: "var(--color-zaun)",
        match: "var(--color-ink-soft)",
    };
    return (
        <Panel title="紀錄">
            <div class="h-[120px] overflow-y-auto hx-scroll flex flex-col gap-1.5 pr-1">
                <For
                    each={snap()?.log}
                    fallback={<div class="hx-body text-sm">（尚無紀錄）</div>}
                >
                    {(l) => (
                        <div class="flex gap-2 text-[13.5px] items-start">
                            <span class="hx-kbd shrink-0 tabular-nums">
                                {formatClock(l.gameTime)}
                            </span>
                            <span
                                class="font-body"
                                style={{
                                    color: color[l.kind] ?? "var(--color-ink)",
                                }}
                            >
                                {l.text}
                            </span>
                        </div>
                    )}
                </For>
            </div>
        </Panel>
    );
};
