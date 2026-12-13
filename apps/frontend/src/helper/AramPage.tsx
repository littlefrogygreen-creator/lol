import { Component, For, Show, createMemo, createSignal } from "solid-js";
import { Augment, mayhemData as data } from "./mayhem";
import { ARCANE } from "./ddragon";
import { api } from "./api";
import { TIER_STYLE } from "./AugmentOverlay";
import { helper } from "./store";
import { ChampArt, Seg, Toggle } from "./ui";

type Rarity = "all" | "prismatic" | "gold" | "silver";

const TIERS = [
    ["S", "var(--pink)", "必拿"],
    ["A", "#ff6fb5", "很強"],
    ["B", "var(--cyan)", "可以"],
    ["C", "#8f7bb0", "看情況"],
    ["D", "#4a3d63", "別拿"],
] as const;

const RARITY: Record<string, { label: string; ring: string }> = {
    prismatic: {
        label: "稜鏡",
        ring: "conic-gradient(from 30deg,#ff2d95,#ffd23a,#39ff9e,#1ee3ff,#c77dff,#ff2d95)",
    },
    gold: { label: "黃金", ring: "linear-gradient(135deg,#ffe58a,#d19a1b)" },
    silver: { label: "白銀", ring: "linear-gradient(135deg,#eef3fb,#8b98ad)" },
};

export const AramPage: Component = () => {
    const [q, setQ] = createSignal("");
    const [rarity, setRarity] = createSignal<Rarity>("all");
    const list = createMemo(() => {
        const s = q().trim().toLowerCase();
        return data().augments.filter(
            (a) =>
                (rarity() === "all" || a.rarity === rarity()) &&
                (!s || a.zh.toLowerCase().includes(s) || a.en.toLowerCase().includes(s)),
        );
    });
    const byTier = (t: string) => list().filter((a) => a.tier === t);

    return (
        <div class="absolute inset-0 overflow-y-auto hx-scroll">
            <div class="relative px-6 pt-3 pb-8">
                <div class="pointer-events-none absolute right-0 top-0 w-[46%] h-[170px] overflow-hidden opacity-50 [mask-image:linear-gradient(90deg,transparent,#000_40%,#000_75%,transparent)]">
                    <ChampArt
                        id={ARCANE.jinx2[0]}
                        skin={ARCANE.jinx2[1]}
                        kind="splash"
                        class="w-full h-full object-cover object-[50%_18%]"
                    />
                </div>
                <div class="relative flex items-end gap-4 flex-wrap mb-5">
                    <div>
                        <div class="hx-marker text-[15px] text-hex -rotate-2 mb-0.5">
                            ARAM: Mayhem
                        </div>
                        <div class="hx-tc text-[30px] leading-none hx-neon" style={{ "--glow": "var(--pink)" }}>
                            大亂鬥增幅卡
                        </div>
                    </div>
                    <span class="hx-sticker mb-1" style={{ "--sticker": "var(--cyan)", "--tilt": "3deg" }}>
                        {data().patch} 版本
                    </span>
                    <div class="flex-1" />
                    <Seg
                        value={rarity()}
                        options={[
                            { value: "all", label: "全部" },
                            { value: "prismatic", label: "稜鏡" },
                            { value: "gold", label: "黃金" },
                            { value: "silver", label: "白銀" },
                        ]}
                        onChange={setRarity}
                    />
                    <input
                        class="hx-input w-[200px]"
                        placeholder="搜尋卡片"
                        value={q()}
                        onInput={(e) => setQ(e.currentTarget.value)}
                    />
                </div>

                <div class="relative hx-panel hx-rise flex items-center gap-5 px-5 py-4 mb-4" style={{ "--edge": "var(--cyan)" }}>
                    <div class="flex items-center gap-1.5 shrink-0">
                        <For each={["S", "A", "B"]}>
                            {(t) => (
                                <span
                                    class="hx-tc text-[17px] leading-none px-2.5 py-1.5"
                                    style={{
                                        background: TIER_STYLE[t].color,
                                        color: TIER_STYLE[t].ink,
                                        "clip-path": "var(--hexcap)",
                                    }}
                                >
                                    {t}
                                </span>
                            )}
                        </For>
                    </div>
                    <div class="flex-1 min-w-0">
                        <div class="hx-tc text-[18px] text-ink">遊戲中自動標示卡片強度</div>
                        <div class="hx-body text-[14px] text-ink-soft leading-snug">
                            選卡時，每張卡上方會出現它的等級，最強的那張會發光。
                        </div>
                    </div>
                    <button
                        class="hx-btn hx-btn-ghost hx-btn-sm shrink-0"
                        onClick={() => api.previewAugments()}
                        title="在畫面上顯示 8 秒範例"
                    >
                        <span>預覽</span>
                    </button>
                    <Toggle
                        label="遊戲中自動標示卡片強度"
                        value={helper.config.aramAugments}
                        onChange={(v) => helper.updateConfig((c) => (c.aramAugments = v))}
                    />
                </div>

                <div class="relative flex flex-col gap-4">
                    <For each={TIERS}>
                        {([tier, color, hint], i) => (
                            <Show when={byTier(tier).length > 0}>
                                <section
                                    class="hx-panel flex gap-4 p-4 pl-3 hx-rise"
                                    style={{ "--edge": color, "--i": i() }}
                                >
                                    <div class="flex flex-col items-center gap-2 w-[74px] shrink-0 pt-1">
                                        <div
                                            class="hx-tier w-[62px] h-[62px] text-[42px]"
                                            style={{ "--tier": color, color: tier === "D" || tier === "C" ? "#fff" : "#0d0914" }}
                                        >
                                            {tier}
                                        </div>
                                        <span class="hx-tc text-[12.5px] text-ink-soft mt-1">
                                            {hint}
                                        </span>
                                    </div>
                                    <div class="flex-1 grid grid-cols-[repeat(auto-fill,minmax(92px,1fr))] gap-x-2 gap-y-3 min-w-0">
                                        <For each={byTier(tier)}>
                                            {(a) => <Card a={a} />}
                                        </For>
                                    </div>
                                </section>
                            </Show>
                        )}
                    </For>
                    <Show when={list().length === 0}>
                        <div class="py-16 text-center hx-tc text-ink-soft">找不到這張卡</div>
                    </Show>
                </div>
                <div class="mt-4 text-[11.5px] hx-body text-ink-soft/70">
                    排名資料：{data().source}（{data().updated}）
                </div>
            </div>
        </div>
    );
};

const Card: Component<{ a: Augment }> = (props) => {
    const [broken, setBroken] = createSignal(!props.a.icon);
    const r = () => RARITY[props.a.rarity] ?? RARITY.silver!;
    return (
        <div
            class="group flex flex-col items-center gap-1 min-w-0 cursor-default"
            title={`${props.a.zh}（${props.a.en}）· ${r().label} · 第 ${props.a.rank} 名`}
        >
            <div
                class="relative w-[56px] h-[56px] p-[2.5px] rounded-[12px] transition-transform duration-300 group-hover:-translate-y-1 group-hover:scale-110"
                style={{ background: r().ring }}
            >
                <div class="w-full h-full rounded-[10px] bg-night overflow-hidden flex items-center justify-center">
                    <Show
                        when={!broken()}
                        fallback={<span class="hx-title text-[20px] text-ink-soft">?</span>}
                    >
                        <img
                            src={data().iconBase + props.a.icon}
                            alt=""
                            loading="lazy"
                            class="w-full h-full object-contain"
                            onError={() => setBroken(true)}
                        />
                    </Show>
                </div>
                <Show when={props.a.mod}>
                    <span
                        class="absolute -top-1.5 -right-1.5 w-[18px] h-[18px] flex items-center justify-center hx-title text-[13px] border-[1.5px] border-night"
                        style={{
                            background: props.a.mod === "+" ? "var(--pink)" : "#4a3d63",
                            color: "#fff",
                        }}
                    >
                        {props.a.mod}
                    </span>
                </Show>
            </div>
            <span class="hx-tc text-[13.5px] leading-tight text-center w-full line-clamp-2 break-words">
                {props.a.zh}
            </span>
        </div>
    );
};
