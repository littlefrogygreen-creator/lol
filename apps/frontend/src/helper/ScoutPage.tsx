import { openUrl } from "@tauri-apps/plugin-opener";
import {
    Component,
    For,
    JSX,
    Show,
    createEffect,
    createSignal,
    on,
    onCleanup,
    onMount,
} from "solid-js";
import {
    api,
    MatchSummary,
    onEvent,
    POSITION_LABEL,
    ScoutPlayer,
    ScoutState,
} from "./api";
import { ARCANE, champByKey, championIconUrl } from "./ddragon";
import { helper } from "./store";
import { ArtCollage, Toggle } from "./ui";

const TIER: Record<string, string> = {
    IRON: "鐵",
    BRONZE: "銅",
    SILVER: "銀",
    GOLD: "金",
    PLATINUM: "白金",
    EMERALD: "翡翠",
    DIAMOND: "鑽石",
    MASTER: "大師",
    GRANDMASTER: "宗師",
    CHALLENGER: "菁英",
};
const QUEUE: Record<number, string> = { 420: "單雙", 440: "彈性" };

const WIN = "var(--cyan)";
const LOSS = "var(--pink)";

const fmt = (n: number) => (Math.round(n * 10) / 10).toFixed(1);
const kdaRatio = (k: number, d: number, a: number) => (d > 0 ? (k + a) / d : k + a);
const gameName = (id: string) => id.split("#")[0] || id;

function ago(ms: number) {
    const m = Math.max(0, (Date.now() - ms) / 60000);
    if (m < 60) return `${Math.round(m)} 分鐘前`;
    const h = m / 60;
    if (h < 24) return `${Math.round(h)} 小時前`;
    return `${Math.round(h / 24)} 天前`;
}

/** One short verdict for a player's recent ranked form. */
function form(recent: MatchSummary[], avgScore: number) {
    if (recent.length === 0) return null;
    let streak = 1;
    while (streak < recent.length && recent[streak]!.win === recent[0]!.win) streak++;
    if (streak >= 3)
        return recent[0]!.win
            ? { text: `${streak} 連勝`, hot: true }
            : { text: `${streak} 連敗`, hot: false };
    if (avgScore >= 6.5) return { text: "手感火熱", hot: true };
    if (avgScore <= 4.2) return { text: "狀態低迷", hot: false };
    return { text: "表現穩定", hot: null };
}

/** Animates a number from 0 to its value. */
const CountUp: Component<{ value: number; digits?: number }> = (props) => {
    const [shown, setShown] = createSignal(0);
    createEffect(
        on(
            () => props.value,
            (to) => {
                const from = 0;
                const t0 = performance.now();
                let raf = 0;
                const step = (t: number) => {
                    const k = Math.min(1, (t - t0) / 700);
                    const e = 1 - Math.pow(1 - k, 3);
                    setShown(from + (to - from) * e);
                    if (k < 1) raf = requestAnimationFrame(step);
                };
                raf = requestAnimationFrame(step);
                onCleanup(() => cancelAnimationFrame(raf));
            },
        ),
    );
    return <>{shown().toFixed(props.digits ?? 1)}</>;
};

export const ScoutPage: Component<{ active: boolean }> = (props) => {
    const [data, setData] = createSignal<ScoutState | null>(null);
    const load = () => api.getScout().then(setData).catch(() => {});
    onMount(async () => {
        load();
        const un = await onEvent<number>("helper:scout", load);
        onCleanup(un);
    });
    createEffect(() => {
        if (!props.active) return;
        load();
        const t = setInterval(load, 4000);
        onCleanup(() => clearInterval(t));
    });

    const players = () => data()?.players ?? [];
    const loading = () => !!data()?.loading;

    return (
        <div class="absolute inset-0 overflow-y-auto hx-scroll">
            <div class="px-6 pt-1 pb-6 flex flex-col gap-3 min-h-full">
                <Show
                    when={helper.config.scoutEnemies}
                    fallback={
                        <Empty>
                            <div class="flex items-center gap-3 hx-tc text-[19px]">
                                開局自動查對手
                                <Toggle
                                    label="開局自動查對手"
                                    value={false}
                                    onChange={(v) =>
                                        helper.updateConfig((c) => (c.scoutEnemies = v))
                                    }
                                />
                            </div>
                        </Empty>
                    }
                >
                    <Show
                        when={players().length > 0 || loading()}
                        fallback={
                            <Empty>
                                <span class="hx-tc text-[30px]">開局後自動顯示</span>
                                <span class="hx-body text-[16px] text-ink-soft!">
                                    {data()?.error ?? "五位對手最近的積分表現"}
                                </span>
                            </Empty>
                        }
                    >
                        <div class="grid grid-cols-5 gap-4 items-start">
                            <Show when={loading() && players().length === 0}>
                                <For each={[0, 1, 2, 3, 4]}>
                                    {() => <div class="hx-panel h-[520px] animate-pulse opacity-50" />}
                                </For>
                            </Show>
                            <For each={players()}>
                                {(p, i) => (
                                    <PlayerColumn p={p} i={i()} region={data()?.region ?? ""} />
                                )}
                            </For>
                        </div>
                    </Show>
                </Show>
            </div>
        </div>
    );
};

const PlayerColumn: Component<{ p: ScoutPlayer; i: number; region: string }> = (props) => {
    const champ = () => champByKey(props.p.championId);
    const t = () => props.p.total;
    const last = () => props.p.recent[0];
    const verdict = () => form(props.p.recent, t().score);
    const opgg = () => {
        const [name, tag] = props.p.riotId.split("#");
        if (!name || !tag || !props.region) return null;
        return `https://op.gg/lol/summoners/${props.region}/${encodeURIComponent(name)}-${encodeURIComponent(tag)}`;
    };
    const rankText = () => {
        const r = props.p.rank;
        if (!r) return props.p.hidden ? "未公開" : "無牌位";
        const apex = ["MASTER", "GRANDMASTER", "CHALLENGER"].includes(r.tier);
        return `${TIER[r.tier] ?? r.tier}${apex ? "" : " " + r.division} · ${r.lp} LP`;
    };
    return (
        <div class="flex flex-col gap-3 min-w-0 hx-rise" style={{ "--i": props.i }}>
            {/* who */}
            <section class="hx-panel px-4 pt-4 pb-3.5 hx-lift">
                <div class="flex items-center gap-3">
                    <div class="relative shrink-0">
                        <Show
                            when={champ()}
                            fallback={<div class="w-[58px] h-[58px] rounded-full bg-paper-3" />}
                        >
                            <img
                                src={championIconUrl(champ()!.id)}
                                alt={champ()!.name}
                                class="w-[58px] h-[58px] rounded-full border-[3px] border-vi"
                            />
                        </Show>
                        <Show when={POSITION_LABEL[props.p.position]}>
                            <span class="absolute -bottom-1 left-1/2 -translate-x-1/2 hx-sticker text-[11.5px]! px-2! py-0!">
                                {POSITION_LABEL[props.p.position]}
                            </span>
                        </Show>
                    </div>
                    <div class="min-w-0 flex-1">
                        <div class="hx-tc text-[18px] leading-tight truncate" title={props.p.riotId}>
                            {gameName(props.p.riotId)}
                        </div>
                        <div class="hx-body text-[13.5px] text-ink-soft! mt-0.5 truncate">
                            {rankText()}
                        </div>
                    </div>
                </div>
                <Show when={t().games > 0}>
                    <div class="flex items-center gap-3 mt-3">
                        <div class="hx-title text-[38px] leading-none w-[64px]" style={{ color: t().score >= 6 ? "var(--pink)" : "var(--color-ink)" }}>
                            <CountUp value={t().score} />
                        </div>
                        <div class="flex-1 min-w-0">
                            <div class="hx-title text-[19px] tabular-nums leading-none">
                                <span style={{ color: WIN }}>{t().wins}勝</span>{" "}
                                <span style={{ color: LOSS }}>{t().games - t().wins}敗</span>
                                <span class="hx-body text-[12.5px] text-ink-soft! ml-2">
                                    {fmt(t().kills)}/{fmt(t().deaths)}/{fmt(t().assists)}
                                </span>
                            </div>
                            <div class="mt-1.5 h-[6px] rounded-full overflow-hidden" style={{ background: LOSS }}>
                                <div
                                    class="h-full rounded-full transition-[width] duration-700"
                                    style={{ width: `${(t().wins / t().games) * 100}%`, background: WIN }}
                                />
                            </div>
                        </div>
                    </div>
                </Show>
                <div class="flex items-center gap-2 mt-3 min-h-[30px]">
                    <Show when={verdict()}>
                        <span
                            class="hx-sticker text-[14px]!"
                            style={{
                                "--sticker":
                                    verdict()!.hot === true
                                        ? "var(--pink)"
                                        : verdict()!.hot === false
                                          ? "#3a7f95"
                                          : "#4a3d63",
                            }}
                        >
                            {verdict()!.text}
                        </span>
                    </Show>
                    <div class="flex-1" />
                    <Show when={opgg()}>
                        <button
                            class="hx-btn hx-btn-ghost hx-btn-sm text-[12.5px]! px-3!"
                            onClick={() => {
                                const u = opgg()!;
                                if (api.isMock) window.open(u, "_blank");
                                else openUrl(u);
                            }}
                        >
                            OP.GG
                        </button>
                    </Show>
                </div>
            </section>

            <Show
                when={t().games > 0}
                fallback={
                    <section class="hx-panel px-4 py-10 text-center">
                        <div class="hx-tc text-[17px] text-ink-soft">
                            {props.p.hidden ? "戰績未公開" : "近期沒有積分對戰"}
                        </div>
                    </section>
                }
            >
                {/* the last ranked game, close up */}
                <Show when={last()}>
                    <LastGame m={last()!} />
                </Show>

                {/* recent ranked games */}
                <section class="hx-panel px-2 py-2">
                    <For each={props.p.recent.slice(1)}>
                        {(m, j) => <GameRow m={m} i={j()} />}
                    </For>
                </section>
            </Show>
        </div>
    );
};

const LastGame: Component<{ m: MatchSummary }> = (props) => {
    const color = () => (props.m.win ? WIN : LOSS);
    const ratio = () => kdaRatio(props.m.kills, props.m.deaths, props.m.assists);
    return (
        <section
            class="relative overflow-hidden px-4 pt-3 pb-3.5"
            style={{
                background: `linear-gradient(150deg, color-mix(in srgb, ${color()} 26%, #241a33), #1a1325 70%)`,
                "clip-path":
                    "polygon(0 0, calc(100% - 14px) 0, 100% 14px, 100% 100%, 0 100%)",
            }}
        >
            <div class="flex items-center gap-2">
                <span class="hx-tc text-[13px] text-ink-2">上一把</span>
                <span class="hx-sticker text-[13px]!" style={{ "--sticker": color(), color: "#0d0914" }}>
                    {props.m.win ? "勝利" : "失敗"}
                </span>
                <div class="flex-1" />
                <span class="hx-body text-[12px] text-ink-soft!">{ago(props.m.created)}</span>
            </div>
            <div class="flex items-end gap-3 mt-2">
                <div class="hx-title text-[34px] leading-none tabular-nums whitespace-nowrap">
                    {props.m.kills}
                    <span class="text-ink-soft/50">/</span>
                    <span style={{ color: LOSS }}>{props.m.deaths}</span>
                    <span class="text-ink-soft/50">/</span>
                    {props.m.assists}
                </div>
                <div class="flex-1" />
                <div class="text-right">
                    <div class="hx-title text-[30px] leading-none" style={{ color: color() }}>
                        <CountUp value={props.m.score} />
                    </div>
                    <div class="hx-body text-[11px] text-ink-soft!">評分</div>
                </div>
            </div>
            <div class="grid grid-cols-3 gap-1 mt-3 text-center">
                <Stat label="KDA" value={ratio().toFixed(2)} />
                <Stat label="補刀/分" value={(props.m.cs / Math.max(1, props.m.minutes)).toFixed(1)} />
                <Stat
                    label="傷害/分"
                    value={Math.round(props.m.damage / Math.max(1, props.m.minutes)).toString()}
                />
            </div>
        </section>
    );
};

const Stat: Component<{ label: string; value: JSX.Element }> = (props) => (
    <div class="bg-night/50 py-1.5">
        <div class="hx-title text-[17px] tabular-nums">{props.value}</div>
        <div class="hx-body text-[11px] text-ink-soft!">{props.label}</div>
    </div>
);

const GameRow: Component<{ m: MatchSummary; i: number }> = (props) => {
    const color = () => (props.m.win ? WIN : LOSS);
    return (
        <div
            class="flex items-center gap-2.5 px-2 py-[5px] hx-rise"
            style={{ "--i": props.i + 3 }}
        >
            <span class="w-[4px] h-[22px] rounded-full shrink-0" style={{ background: color() }} />
            <span
                class="hx-title text-[17px] tabular-nums whitespace-nowrap w-[78px]"
                style={{ color: color() }}
            >
                {props.m.kills}-{props.m.deaths}-{props.m.assists}
            </span>
            <div class="flex-1 h-[6px] rounded-full bg-night/70 overflow-hidden min-w-[20px]">
                <div
                    class="h-full rounded-full"
                    style={{ width: `${props.m.score * 10}%`, background: color(), opacity: 0.85 }}
                />
            </div>
            <span class="hx-title text-[15px] tabular-nums w-[28px] text-right">
                {props.m.score.toFixed(1)}
            </span>
            <span class="hx-body text-[11.5px] text-ink-soft! w-[30px] text-right shrink-0">
                {QUEUE[props.m.queueId] ?? ""}
            </span>
        </div>
    );
};

const Empty: Component<{ children: JSX.Element }> = (props) => (
    <div class="flex-1 flex items-center justify-center gap-12">
        <ArtCollage
            art={[ARCANE.ekko, ARCANE.jinx, ARCANE.vi]}
            class="w-[340px] h-[330px] shrink-0"
        />
        <div class="flex flex-col gap-3 items-start">{props.children}</div>
    </div>
);
