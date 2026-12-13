import {
    Component,
    For,
    Show,
    createEffect,
    createMemo,
    createResource,
    createSignal,
    on,
    onCleanup,
} from "solid-js";
import toast from "solid-toast";
import { api, POSITION_LABEL, RuneContext, RunePage } from "./api";
import {
    champByKey,
    championIconUrl,
    champions,
    ChampInfo,
} from "./ddragon";
import {
    loadPerks,
    perk,
    perkIcon,
    samePage,
    situationalPage,
    TREES,
    treeIcon,
} from "./perks";
import { ChampArt, Seg } from "./ui";

const POSITIONS = ["TOP", "JUNGLE", "MIDDLE", "BOTTOM", "UTILITY"] as const;

/** A rune page drawn as icons: keystone, minor runes, secondary, shards. */
export const RuneView: Component<{ page: RunePage; accent: string }> = (
    props,
) => {
    const key = () => props.page.perks[0]!;
    return (
        <div class="flex flex-col gap-3 min-w-0">
            <div class="flex items-center gap-3 min-w-0">
                <div
                    class="relative w-[84px] h-[84px] shrink-0 rounded-full bg-night border-2"
                    style={{
                        "border-color": props.accent,
                        "box-shadow": `0 0 18px -4px ${props.accent}`,
                    }}
                >
                    <img
                        src={perkIcon(key())}
                        alt=""
                        class="w-full h-full p-1"
                        draggable={false}
                    />
                    <img
                        src={treeIcon(props.page.primary)}
                        alt=""
                        class="absolute -left-1 -bottom-1 w-7 h-7 rounded-full bg-night p-0.5 border border-ink-soft/40"
                    />
                </div>
                <div class="min-w-0">
                    <div class="hx-tc text-[22px] leading-tight truncate">
                        {perk(key())?.name ?? "…"}
                    </div>
                    <div class="flex items-center gap-1.5 mt-1 text-[12.5px] hx-tc text-ink-soft">
                        <span>{TREES[props.page.primary]?.name}</span>
                        <span class="opacity-60">+</span>
                        <img
                            src={treeIcon(props.page.sub)}
                            alt=""
                            class="w-4 h-4"
                        />
                        <span>{TREES[props.page.sub]?.name}</span>
                    </div>
                </div>
            </div>
            <div class="flex items-center gap-2 flex-wrap">
                <For each={props.page.perks.slice(1, 4)}>
                    {(id) => <PerkIcon id={id} size={44} />}
                </For>
                <span class="w-px h-8 bg-ink/20 mx-0.5" />
                <For each={props.page.perks.slice(4)}>
                    {(id) => <PerkIcon id={id} size={38} />}
                </For>
                <span class="w-px h-8 bg-ink/20 mx-0.5" />
                <For each={props.page.shards}>
                    {(id) => <PerkIcon id={id} size={26} shard />}
                </For>
            </div>
        </div>
    );
};

const PerkIcon: Component<{ id: number; size: number; shard?: boolean }> = (
    props,
) => (
    <img
        src={perkIcon(props.id)}
        alt={perk(props.id)?.name ?? ""}
        title={perk(props.id) ? `${perk(props.id)!.name}\n${perk(props.id)!.desc}` : ""}
        class="shrink-0 rounded-full bg-night"
        classList={{ "border border-ink-soft/30 p-[3px]": props.shard }}
        style={{ width: `${props.size}px`, height: `${props.size}px` }}
        draggable={false}
    />
);

type CardPage = { page: RunePage; meta?: string; reasons?: string[] };

const RuneCard: Component<{
    title: string;
    color: string;
    pages: CardPage[] | undefined;
    loading?: boolean;
    empty: string;
    footer?: string;
    name: string;
    i: number;
}> = (props) => {
    const [idx, setIdx] = createSignal(0);
    const [busy, setBusy] = createSignal(false);
    createEffect(on(() => props.pages, () => setIdx(0)));
    const cur = () => props.pages?.[Math.min(idx(), (props.pages?.length ?? 1) - 1)];
    const apply = async () => {
        const c = cur();
        if (!c) return;
        setBusy(true);
        try {
            await api.applyRunePage(props.name, c.page);
            toast.success("已套用到客戶端", { duration: 2500 });
        } catch (e) {
            toast.error(String(e), { duration: 5000 });
        } finally {
            setBusy(false);
        }
    };
    return (
        <section
            class="hx-panel p-5 pt-5 flex flex-col gap-4 min-w-0 min-h-[300px] hx-rise hx-lift"
            style={{ "--edge": props.color, "--i": props.i }}
        >
            <div class="flex items-center gap-2">
                <span
                    class="hx-sticker text-[14px]!"
                    style={{
                        "--sticker": props.color,
                        color: props.color === "var(--cyan)" ? "#0d0914" : "#fff",
                    }}
                >
                    {props.title}
                </span>
                <div class="flex-1" />
                <Show when={(props.pages?.length ?? 0) > 1}>
                    <div class="flex gap-1">
                        <For each={props.pages}>
                            {(_, i) => (
                                <button
                                    class="w-7 h-7 rounded-full hx-title text-[14px] border-2 transition-colors"
                                    style={{
                                        "border-color": props.color,
                                        background:
                                            i() === idx() ? props.color : "transparent",
                                        color: i() === idx() ? "#12081f" : "var(--color-ink)",
                                    }}
                                    onClick={() => setIdx(i())}
                                >
                                    {i() + 1}
                                </button>
                            )}
                        </For>
                    </div>
                </Show>
            </div>
            <Show
                when={cur()}
                fallback={
                    <div class="flex-1 flex items-center justify-center hx-tc text-[14px] text-ink-soft/80 text-center px-2">
                        {props.loading ? "讀取中…" : props.empty}
                    </div>
                }
            >
                {(c) => (
                    <>
                        <div class="hx-pane-enter">
                            <RuneView page={c().page} accent={props.color} />
                        </div>
                        <div class="flex flex-wrap gap-1.5 min-h-[24px]">
                            <Show when={c().meta}>
                                <span class="hx-chip text-[12px]!">{c().meta}</span>
                            </Show>
                            <For each={c().reasons}>
                                {(r) => (
                                    <span
                                        class="hx-chip text-[12px]!"
                                        style={{ "border-color": props.color }}
                                    >
                                        {r}
                                    </span>
                                )}
                            </For>
                        </div>
                        <div class="flex-1" />
                        <button
                            class="hx-btn self-start"
                            style={{
                                "--btn": props.color,
                                color: props.color === "var(--cyan)" ? "#0d0914" : "#fff",
                            }}
                            disabled={busy()}
                            onClick={apply}
                        >
                            <span>{busy() ? "套用中…" : "套用"}</span>
                        </button>
                    </>
                )}
            </Show>
            <Show when={props.footer}>
                <div class="text-[11.5px] hx-body text-ink-soft/80 -mt-1">
                    {props.footer}
                </div>
            </Show>
        </section>
    );
};

/** Click → a searchable grid of every champion. */
const ChampPicker: Component<{
    value: ChampInfo | undefined;
    onPick: (key: number) => void;
}> = (props) => {
    const [open, setOpen] = createSignal(false);
    const [q, setQ] = createSignal("");
    const list = createMemo(() =>
        Object.values(champions())
            .filter(
                (c) =>
                    !q() ||
                    c.name.includes(q()) ||
                    c.id.toLowerCase().includes(q().toLowerCase()),
            )
            .sort((a, b) => a.name.localeCompare(b.name, "zh-Hant")),
    );
    let input!: HTMLInputElement;
    return (
        <div class="relative">
            <button
                class="flex items-center gap-3 pr-3 hover:brightness-110"
                onClick={() => {
                    setOpen(!open());
                    queueMicrotask(() => input?.focus());
                }}
            >
                <Show
                    when={props.value}
                    fallback={
                        <div class="w-14 h-14 border-2 border-dashed border-ink-soft/50 flex items-center justify-center hx-title text-2xl text-ink-soft">
                            ?
                        </div>
                    }
                >
                    <img
                        src={championIconUrl(props.value!.id)}
                        alt=""
                        class="w-14 h-14 border-2 border-vi shadow-[3px_3px_0_#1ee3ff]"
                    />
                </Show>
                <div class="text-left">
                    <div class="hx-tc text-[24px] leading-none">
                        {props.value?.name ?? "選英雄"}
                    </div>
                    <div class="hx-eyebrow mt-1">CHANGE ▾</div>
                </div>
            </button>
            <Show when={open()}>
                <div
                    class="fixed inset-0 z-30"
                    onClick={() => setOpen(false)}
                />
                <div class="absolute z-40 left-0 top-[calc(100%+8px)] w-[560px] max-w-[80vw] hx-dark p-3 shadow-[8px_8px_0_#0b0614] hx-pop">
                    <input
                        ref={input}
                        class="hx-input w-full mb-2"
                        placeholder="搜尋英雄"
                        value={q()}
                        onInput={(e) => setQ(e.currentTarget.value)}
                    />
                    <div class="grid grid-cols-[repeat(auto-fill,minmax(52px,1fr))] gap-1.5 max-h-[300px] overflow-y-auto hx-scroll pr-1">
                        <For each={list()}>
                            {(c) => (
                                <button
                                    class="flex flex-col items-center gap-0.5 p-0.5 hover:bg-vi/20"
                                    title={c.name}
                                    onClick={() => {
                                        props.onPick(c.key);
                                        setOpen(false);
                                        setQ("");
                                    }}
                                >
                                    <img
                                        src={championIconUrl(c.id)}
                                        alt=""
                                        loading="lazy"
                                        class="w-11 h-11"
                                    />
                                    <span class="text-[10.5px] hx-tc truncate w-full text-center">
                                        {c.name}
                                    </span>
                                </button>
                            )}
                        </For>
                    </div>
                </div>
            </Show>
        </div>
    );
};

export const RunesPage: Component<{ active: boolean }> = (props) => {
    loadPerks();
    const [ctx, setCtx] = createSignal<RuneContext | null>(null);
    const [manualChamp, setManualChamp] = createSignal<number | null>(null);
    const [manualPos, setManualPos] = createSignal<string | null>(null);

    const refreshCtx = () =>
        api
            .getRuneContext()
            .then(setCtx)
            .catch(() => {});
    createEffect(() => {
        if (!props.active) return;
        refreshCtx();
        const t = setInterval(refreshCtx, 3000);
        onCleanup(() => clearInterval(t));
    });
    // A new lock-in in champ select replaces a manual pick.
    createEffect(
        on(
            () => ctx()?.championId,
            (id) => {
                if (id) setManualChamp(null);
            },
            { defer: true },
        ),
    );

    const champId = () => manualChamp() ?? (ctx()?.championId || 0);
    const position = () =>
        manualPos() ?? (ctx()?.position?.toUpperCase() || "MIDDLE");
    const mapId = () => ctx()?.mapId || 11;
    const me = () => champByKey(champId());

    const [recommended] = createResource(
        () => (champId() ? ([champId(), position(), mapId()] as const) : null),
        ([c, p, m]) => api.getRecommendedRunes(c, p, m).catch(() => []),
    );
    const [tick, setTick] = createSignal(0);
    createEffect(() => {
        if (!props.active) return;
        const t = setInterval(() => setTick((n) => n + 1), 15000);
        onCleanup(() => clearInterval(t));
    });
    const [highelo] = createResource(
        () => (champId() ? ([champId(), position(), tick()] as const) : null),
        ([c, p]) => api.getHighEloRunes(c, p).catch(() => null),
    );

    const clientPages = (): CardPage[] | undefined =>
        recommended()?.map((page) => ({ page }));
    const proPages = (): CardPage[] | undefined =>
        highelo()?.pages.map((s) => ({
            page: s.page,
            meta: `${s.games} 場 · 勝率 ${Math.round((s.wins / Math.max(1, s.games)) * 100)}%`,
        }));
    const enemies = () =>
        (ctx()?.enemies ?? []).filter((id) => id > 0).map(champByKey);
    const situational = (): CardPage[] | undefined => {
        const base = highelo()?.pages[0]?.page ?? recommended()?.[0];
        if (!base || enemies().length === 0) return undefined;
        const s = situationalPage(base, me(), enemies(), position());
        const same = samePage(s.page, base);
        return [
            {
                page: s.page,
                reasons: s.reasons.length
                    ? s.reasons
                    : same
                      ? ["這局照原本的就好"]
                      : [],
            },
        ];
    };
    const crawlFooter = () => {
        const st = highelo()?.state;
        if (!st) return undefined;
        if (st.crawling && st.playersTotal > 0)
            return `收集高分段資料 ${st.playersDone}/${st.playersTotal}`;
        if (st.samples > 0) return `${st.samples.toLocaleString()} 場菁英/宗師對局`;
        return undefined;
    };
    const proEmpty = () => {
        const st = highelo()?.state;
        if (st?.error) return st.error;
        if (st?.crawling) return "還在收集高分段對局，稍後再看";
        return "這隻英雄的高分段樣本不夠";
    };

    return (
        <div class="absolute inset-0 overflow-y-auto hx-scroll">
            <div class="relative px-6 pt-3 pb-6 flex flex-col gap-4 min-h-full">
                {/* the selected champion's splash, faded in behind the header */}
                <Show when={me()}>
                    <div class="pointer-events-none absolute right-0 top-0 w-[58%] h-[210px] overflow-hidden opacity-45 [mask-image:linear-gradient(90deg,transparent,#000_45%,#000_70%,transparent)]">
                        <ChampArt
                            id={me()!.id}
                            kind="splash"
                            class="w-full h-full object-cover object-[50%_20%]"
                        />
                    </div>
                </Show>
                <div class="relative flex items-center gap-5 flex-wrap">
                    <ChampPicker value={me()} onPick={setManualChamp} />
                    <Seg
                        value={position()}
                        options={POSITIONS.map((p) => ({
                            value: p,
                            label: POSITION_LABEL[p]!,
                        }))}
                        onChange={(v) => setManualPos(v)}
                    />
                    <Show when={ctx()?.inChampSelect}>
                        <span class="hx-sticker" style={{ "--sticker": "var(--cyan)" }}>
                            選角中 · 自動同步
                        </span>
                    </Show>
                    <Show when={enemies().length > 0}>
                        <div class="flex items-center gap-1.5">
                            <span class="hx-eyebrow mr-1 text-vi!">VS</span>
                            <For each={enemies()}>
                                {(c) => (
                                    <Show when={c}>
                                        <img
                                            src={championIconUrl(c!.id)}
                                            alt={c!.name}
                                            title={c!.name}
                                            class="w-8 h-8 border border-vi/70"
                                        />
                                    </Show>
                                )}
                            </For>
                        </div>
                    </Show>
                </div>
                <Show
                    when={champId()}
                    fallback={
                        <div class="relative flex-1 flex flex-col items-center justify-center gap-2 hx-tc text-ink-soft text-[16px]">
                            <span class="hx-marker text-[34px] text-vi -rotate-3">pick a champ!</span>
                            選角時會自動帶入，也可以按左上角自己選
                        </div>
                    }
                >
                    <div class="relative grid grid-cols-3 gap-5 items-stretch">
                        <RuneCard
                            title="客戶端推薦"
                            color="#8f7bb0"
                            i={0}
                            name={`LH ${me()?.name ?? ""}`}
                            pages={clientPages()}
                            loading={recommended.loading}
                            empty="連上客戶端後顯示"
                        />
                        <RuneCard
                            title="大神推薦"
                            color="var(--pink)"
                            i={1}
                            name={`LH 大神 ${me()?.name ?? ""}`}
                            pages={proPages()}
                            loading={highelo.loading && !highelo()}
                            empty={proEmpty()}
                            footer={crawlFooter()}
                        />
                        <RuneCard
                            title="本局推薦"
                            color="var(--cyan)"
                            i={2}
                            name={`LH 本局 ${me()?.name ?? ""}`}
                            pages={situational()}
                            empty="看到對手英雄後出現"
                        />
                    </div>
                </Show>
            </div>
        </div>
    );
};
