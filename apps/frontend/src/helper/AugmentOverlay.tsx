import { Component, For, Show, createSignal, onCleanup, onMount } from "solid-js";
import { api, AugmentHit, AugmentView, onEvent } from "./api";
import { mayhemData } from "./mayhem";

export const TIER_STYLE: Record<string, { color: string; ink: string; label: string }> = {
    S: { color: "#ff2d95", ink: "#0d0914", label: "必拿" },
    A: { color: "#ff6fb5", ink: "#0d0914", label: "很強" },
    B: { color: "#1ee3ff", ink: "#0d0914", label: "可以" },
    C: { color: "#8f7bb0", ink: "#ffffff", label: "看情況" },
    D: { color: "#4a3d63", ink: "#ffffff", label: "別拿" },
};
const UNRATED = { color: "#3a3150", ink: "#d8cdea", label: "未評分" };
const ORDER = "SABCD";
/** Card top edge sits this far (share of screen height) above the title. */
const TITLE_TO_TOP = 0.33;

/** The demo shown in the browser preview (?demo). */
const DEMO: AugmentHit[] = [
    { id: 1310, name: "小丑學院", tier: "S", rarity: "prismatic", x: 0.152, y: 0.447, w: 0.15, h: 0.033, score: 1 },
    { id: 1349, name: "大絕覺醒", tier: "B", rarity: "prismatic", x: 0.425, y: 0.447, w: 0.15, h: 0.033, score: 1 },
    { id: 1342, name: "雪球輪盤", tier: "", rarity: "gold", x: 0.698, y: 0.447, w: 0.15, h: 0.033, score: 1 },
];

/** Full-window, click-through layer: a tier badge above each augment card on screen. */
export const AugmentOverlay: Component = () => {
    const demo = api.isMock;
    const [view, setView] = createSignal<AugmentView>({ hits: demo ? DEMO : [], preview: demo });

    onMount(async () => {
        if (demo) return;
        setView(await api.getAugments().catch(() => ({ hits: [], preview: false })));
        const un = await onEvent<AugmentView>("helper:augments", setView);
        onCleanup(un);
    });

    // Newest tier list (refreshed from the repo) wins over the copy built into the exe.
    const tierOf = (h: AugmentHit) =>
        mayhemData().augments.find((a) => a.id === h.id)?.tier ?? h.tier;
    // Unrated cards rank last and are never the pick.
    const rank = (h: AugmentHit) => {
        const t = tierOf(h);
        return t && ORDER.includes(t) ? ORDER.indexOf(t) : 99;
    };
    const isBest = (h: AugmentHit) => {
        const r = rank(h);
        const ranks = view().hits.map(rank);
        // Only call out a pick when it is strictly better than at least one other card.
        return r < 99 && r === Math.min(...ranks) && ranks.some((x) => x > r);
    };

    return (
        <div class="fixed inset-0 pointer-events-none select-none overflow-hidden">
            <Show when={demo}>
                <DemoCards />
            </Show>
            <For each={view().hits}>
                {(h) => <Badge hit={h} tier={tierOf(h)} best={isBest(h)} />}
            </For>
            <Show when={view().preview && !demo}>
                <div class="hx-aug-note">預覽 · 進入大亂鬥後會自動標示</div>
            </Show>
        </div>
    );
};

const Badge: Component<{ hit: AugmentHit; tier: string; best: boolean }> = (props) => {
    const st = () => TIER_STYLE[props.tier] ?? UNRATED;
    return (
        <div
            class="hx-aug-badge"
            classList={{ "hx-aug-best": props.best }}
            style={{
                left: `${(props.hit.x + props.hit.w / 2) * 100}%`,
                top: `${Math.max(0.04, props.hit.y - TITLE_TO_TOP) * 100}%`,
                "--tier": st().color,
                "--tier-ink": st().ink,
            }}
        >
            <Show when={props.best}>
                <div class="hx-aug-pick">推薦</div>
            </Show>
            <div class="hx-aug-chip">
                <span class="hx-aug-letter">{TIER_STYLE[props.tier] ? props.tier : "?"}</span>
                <span class="hx-aug-label">{st().label}</span>
            </div>
        </div>
    );
};

/** Rough stand-ins for the in-game cards, only for the browser preview. */
const DemoCards: Component = () => (
    <div class="absolute inset-0" style={{ background: "radial-gradient(ellipse at 50% 40%, #2a2140, #0b0812 70%)" }}>
        <For each={DEMO}>
            {(h) => (
                <div
                    class="absolute rounded-[1.2vh] border-2"
                    style={{
                        left: `${(h.x + h.w / 2 - 0.125) * 100}%`,
                        width: "25%",
                        top: "13%",
                        height: "72%",
                        background: "linear-gradient(180deg,#3a2f52,#1a1426)",
                        "border-color": h.rarity === "prismatic" ? "#c9b6ff" : h.rarity === "gold" ? "#d9a63c" : "#9aa6ba",
                    }}
                >
                    <div
                        class="absolute left-0 right-0 text-center hx-tc text-white"
                        style={{ top: `${((h.y - 0.13) / 0.72) * 100}%`, "font-size": "3vh" }}
                    >
                        {h.name}
                    </div>
                    <div
                        class="absolute left-[10%] right-[10%] hx-body text-white/60 text-center"
                        style={{ top: "62%", "font-size": "1.6vh" }}
                    >
                        卡片說明文字……
                    </div>
                </div>
            )}
        </For>
    </div>
);
