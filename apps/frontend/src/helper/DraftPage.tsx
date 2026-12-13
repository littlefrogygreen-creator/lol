import {
    Component,
    createEffect,
    createMemo,
    createSignal,
    For,
    Match,
    Show,
    Switch,
} from "solid-js";
import { Role, ROLES } from "@draftgap/core/src/models/Role";
import { Team } from "@draftgap/core/src/models/Team";
import { ratingToWinrate } from "@draftgap/core/src/rating/ratings";
import { useDataset } from "../contexts/DatasetContext";
import { getVisibleChampionKey, useDraft } from "../contexts/DraftContext";
import { useDraftAnalysis } from "../contexts/DraftAnalysisContext";
import { useDraftFilters } from "../contexts/DraftFiltersContext";
import { useDraftSuggestions } from "../contexts/DraftSuggestionsContext";
import { ClientState, useLolClient } from "../contexts/LolClientContext";
import { useUser } from "../contexts/UserContext";
import { RoleIcon } from "../components/icons/roles/RoleIcon";
import { CountUp } from "../components/CountUp";
import { championName } from "../utils/i18n";
import { championMatchesSearch } from "../utils/search";
import { Seg } from "./ui";

const ROLE_LABEL: Record<Role, string> = {
    [Role.Top]: "上路",
    [Role.Jungle]: "打野",
    [Role.Middle]: "中路",
    [Role.Bottom]: "下路",
    [Role.Support]: "輔助",
};

const TEAM = {
    ally: { label: "我方", color: "var(--pink)" },
    opponent: { label: "敵方", color: "var(--cyan)" },
} as const;

const pct = (w: number, d = 1) => `${(w * 100).toFixed(d)}%`;
/** Rating → winrate change, e.g. "+2.3%". */
const delta = (rating: number) => {
    const d = (ratingToWinrate(rating) - 0.5) * 100;
    return `${d >= 0 ? "+" : "−"}${Math.abs(d).toFixed(1)}%`;
};
const winClass = (w: number) =>
    w >= 0.515 ? "text-hex" : w <= 0.485 ? "text-[#ff6fb5]" : "text-ink";

function useChamp() {
    const { dataset } = useDataset();
    const { config } = useUser();
    return {
        icon: (key: string) => {
            const d = dataset();
            const c = d?.championData[key];
            return c
                ? `https://ddragon.leagueoflegends.com/cdn/${d!.version}/img/champion/${c.id}.png`
                : "";
        },
        name: (key: string) => {
            const c = dataset()?.championData[key];
            return c ? championName(c, config) : "";
        },
    };
}

const Avatar: Component<{ k: string; size: number; class?: string; dim?: boolean; ring?: string }> = (props) => {
    const champ = useChamp();
    return (
        <div
            class={`relative shrink-0 overflow-hidden rounded-full bg-night ${props.class ?? ""}`}
            style={{
                width: `${props.size}px`,
                height: `${props.size}px`,
                "box-shadow": props.ring ? `0 0 0 2px ${props.ring}` : undefined,
            }}
        >
            <img
                src={champ.icon(props.k)}
                alt=""
                class="absolute max-w-none"
                classList={{ "opacity-50 grayscale-[60%]": props.dim }}
                style={{
                    width: `${props.size * 1.14}px`,
                    height: `${props.size * 1.14}px`,
                    left: `${-props.size * 0.07}px`,
                    top: `${-props.size * 0.07}px`,
                }}
            />
        </div>
    );
};

export const DraftPage: Component = () => {
    const { config } = useUser();
    const { isLoaded, isError, dataset } = useDataset();
    const { startLolClientIntegration, stopLolClientIntegration } = useLolClient();
    const [view, setView] = createSignal<"suggest" | "analysis">("suggest");

    createEffect(() => {
        if (config.disableLeagueClientIntegration) stopLolClientIntegration();
        else startLolClientIntegration();
    });

    return (
        <div class="absolute inset-0 px-5 pb-4 pt-1">
            <Switch>
                <Match when={isError()}>
                    <Centered>
                        <div class="hx-tc text-[22px] text-ink">讀不到選角數據</div>
                        <div class="hx-body text-[15px] text-ink-soft">
                            請檢查網路，稍後會自動重試。
                        </div>
                    </Centered>
                </Match>
                <Match when={!isLoaded()}>
                    <Centered>
                        <div class="hx-spin-slow w-12 h-12 rounded-full border-4 border-vi border-t-transparent" />
                        <div class="hx-tc text-[18px] text-ink-soft">載入最新選角數據…</div>
                    </Centered>
                </Match>
                <Match when={isLoaded()}>
                    <div class="h-full grid grid-cols-[250px_minmax(0,1fr)_250px] gap-4 hx-pane-enter">
                        <TeamColumn team="ally" />
                        <div class="flex flex-col gap-3 min-h-0">
                            <WinPanel />
                            <div class="flex items-center gap-3">
                                <Seg
                                    value={view()}
                                    options={[
                                        { value: "suggest", label: "推薦英雄" },
                                        { value: "analysis", label: "陣容分析" },
                                    ]}
                                    onChange={setView}
                                />
                                <div class="flex-1" />
                                <span class="hx-body text-[12.5px] text-ink-soft/80">
                                    數據：DraftGap · {dataset()?.version.split(".").slice(0, 2).join(".")} 版本
                                </span>
                            </div>
                            <div class="flex-1 min-h-0">
                                <Show when={view() === "suggest"} fallback={<AnalysisView />}>
                                    <SuggestView />
                                </Show>
                            </div>
                        </div>
                        <TeamColumn team="opponent" />
                    </div>
                </Match>
            </Switch>
        </div>
    );
};

const Centered: Component<{ children: any }> = (props) => (
    <div class="h-full flex flex-col items-center justify-center gap-4">{props.children}</div>
);

// ─── team columns ──────────────────────────────────────────────

const TeamColumn: Component<{ team: Team }> = (props) => {
    const draft = useDraft();
    const { clientState } = useLolClient();
    const picks = () => (props.team === "ally" ? draft.allyTeam : draft.opponentTeam);
    const t = () => TEAM[props.team];

    return (
        <div class="flex flex-col gap-2.5 min-h-0">
            <div class="flex items-center gap-2 px-1">
                <span class="hx-tc text-[22px]" style={{ color: t().color }}>
                    {t().label}
                </span>
                <Show when={props.team === "ally" && clientState() === ClientState.InChampSelect}>
                    <span class="hx-chip text-[12px]! py-0.5!">
                        <span class="hx-dot" data-on="true" />
                        同步客戶端
                    </span>
                </Show>
                <div class="flex-1" />
                <button
                    class="hx-btn hx-btn-ghost hx-btn-sm text-[13px]!"
                    onClick={() => draft.resetTeam(props.team)}
                    title="清空這一隊"
                >
                    <span>清空</span>
                </button>
            </div>
            <For each={picks()}>
                {(_, i) => <PickSlot team={props.team} index={i()} />}
            </For>
            <BanRow team={props.team} />
        </div>
    );
};

const PickSlot: Component<{ team: Team; index: number }> = (props) => {
    const draft = useDraft();
    const analysis = useDraftAnalysis();
    const champ = useChamp();
    const pick = () => (props.team === "ally" ? draft.allyTeam : draft.opponentTeam)[props.index];
    const key = () => getVisibleChampionKey(pick(), analysis.analyzeHovers()) ?? pick().championKey;
    const comp = () => (props.team === "ally" ? analysis.allyTeamComp() : analysis.opponentTeamComp());
    const role = () => {
        const k = key();
        if (!k) return undefined;
        for (const [r, c] of comp()) if (c === k) return r as Role;
        return pick().role as Role | undefined;
    };
    const rating = () => {
        const res = analysis.allyDraftAnalysis();
        const list =
            props.team === "ally"
                ? res?.allyChampionRating.championResults
                : res?.enemyChampionRating.championResults;
        return list?.find((c) => c.championKey === key())?.rating;
    };
    const selected = () =>
        draft.selection.type === "pick" &&
        draft.selection.team === props.team &&
        draft.selection.index === props.index;
    const color = () => TEAM[props.team].color;

    return (
        <button
            class="hx-slot group"
            classList={{ "hx-slot-on": selected() }}
            style={{ "--team": color(), "--i": props.index }}
            onClick={() => draft.select(props.team, props.index)}
            onContextMenu={(e) => {
                e.preventDefault();
                draft.resetChampion(props.team, props.index);
            }}
        >
            <Show
                when={key()}
                fallback={
                    <div class="w-[52px] h-[52px] rounded-full border-2 border-dashed border-ink/25 grid place-items-center hx-tc text-[18px] text-ink/40 shrink-0">
                        {props.index + 1}
                    </div>
                }
            >
                {(k) => <Avatar k={k()} size={52} dim={pick().hover} />}
            </Show>
            <div class="flex-1 min-w-0 text-left">
                <div class="hx-tc text-[17px] leading-tight truncate text-ink">
                    {key() ? champ.name(key()!) : selected() ? "選擇英雄…" : "空位"}
                </div>
                <div class="flex items-center gap-1.5 mt-0.5 text-[13px] hx-body text-ink-soft">
                    <Show when={role() !== undefined}>
                        <RoleIcon role={role()!} class="w-3.5 h-3.5 opacity-80" />
                        <span>{ROLE_LABEL[role()!]}</span>
                    </Show>
                    <Show when={pick().hover && key()}>
                        <span class="text-ink-soft/70">· 預選</span>
                    </Show>
                </div>
            </div>
            <Show when={rating() !== undefined}>
                <span class={`hx-tc text-[15px] ${winClass(ratingToWinrate(rating()!))}`}>
                    {pct(ratingToWinrate(rating()!))}
                </span>
            </Show>
            <Show when={key()}>
                <span
                    class="hx-slot-x"
                    title="移除"
                    onClick={(e) => {
                        e.stopPropagation();
                        draft.resetChampion(props.team, props.index);
                    }}
                >
                    ×
                </span>
            </Show>
        </button>
    );
};

const BanRow: Component<{ team: Team }> = (props) => {
    const draft = useDraft();
    return (
        <div class="mt-1 px-1">
            <div class="hx-body text-[12.5px] text-ink-soft mb-1.5">禁用</div>
            <div class="flex gap-2">
                <For each={draft.bans[props.team]}>
                    {(ban, i) => {
                        const on = () =>
                            draft.selection.type === "ban" &&
                            draft.selection.team === props.team &&
                            draft.selection.index === i();
                        return (
                            <button
                                class="hx-ban"
                                classList={{ "hx-ban-on": on() }}
                                style={{ "--team": TEAM[props.team].color }}
                                title={ban ? "點一下移除" : "選擇禁用"}
                                onClick={() =>
                                    ban
                                        ? draft.resetBan(props.team, i())
                                        : draft.select(props.team, i(), { type: "ban" })
                                }
                            >
                                <Show when={ban}>{(k) => <Avatar k={k()} size={36} class="grayscale" />}</Show>
                            </button>
                        );
                    }}
                </For>
            </div>
        </div>
    );
};

// ─── win prediction ────────────────────────────────────────────

const WinPanel: Component = () => {
    const analysis = useDraftAnalysis();
    const draft = useDraft();
    const res = () => analysis.allyDraftAnalysis();
    const win = () => res()?.winrate ?? 0.5;
    const anyPick = () =>
        [...draft.allyTeam, ...draft.opponentTeam].some((p) => p.championKey !== undefined);
    const parts = () => {
        const r = res();
        if (!r) return [];
        return [
            { label: "英雄強度", rating: r.allyChampionRating.totalRating - r.enemyChampionRating.totalRating },
            { label: "隊友配合", rating: r.allyDuoRating.totalRating - r.enemyDuoRating.totalRating },
            { label: "對線對位", rating: r.matchupRating.totalRating },
        ];
    };

    return (
        <div class="hx-panel px-6 py-4 flex items-center gap-6">
            <div class="shrink-0">
                <div class="hx-body text-[13px] text-ink-soft">預測勝率</div>
                <div class="flex items-baseline gap-1">
                    <Show when={anyPick()} fallback={<span class="hx-winnum text-ink/40">—</span>}>
                        <CountUp
                            value={win() * 100}
                            formatFn={(v) => v.toFixed(1)}
                            class={`hx-winnum ${winClass(win())}`}
                        />
                        <span class="hx-tc text-[22px] text-ink-soft">%</span>
                    </Show>
                </div>
            </div>
            <div class="flex-1 min-w-0">
                <div class="flex justify-between hx-tc text-[13px] mb-1.5">
                    <span style={{ color: TEAM.ally.color }}>我方</span>
                    <span style={{ color: TEAM.opponent.color }}>敵方</span>
                </div>
                <div class="hx-winbar">
                    <div class="hx-winbar-ally" style={{ width: `${(anyPick() ? win() : 0.5) * 100}%` }} />
                </div>
                <div class="flex gap-2 mt-3 min-h-[30px]">
                    <For each={anyPick() ? parts() : []}>
                        {(p) => (
                            <span class="hx-chip text-[13px]! gap-2!">
                                {p.label}
                                <b class={winClass(ratingToWinrate(p.rating))}>{delta(p.rating)}</b>
                            </span>
                        )}
                    </For>
                </div>
            </div>
        </div>
    );
};

// ─── suggestions ───────────────────────────────────────────────

const SuggestView: Component = () => {
    const draft = useDraft();
    const { dataset } = useDataset();
    const { config } = useUser();
    const filters = useDraftFilters();
    const sugg = useDraftSuggestions();
    const banning = () => draft.selection.type === "ban";

    const taken = createMemo(() => {
        const s = new Set(draft.allBans());
        for (const p of [...draft.allyTeam, ...draft.opponentTeam]) if (p.championKey) s.add(p.championKey);
        return s;
    });
    const matches = (key: string) =>
        !filters.search() || championMatchesSearch(dataset()!.championData[key], filters.search(), config);

    const picks = createMemo(() => {
        const list = draft.selection.team === "opponent" ? sugg.opponentSuggestions() : sugg.allySuggestions();
        const current = draft.selectedChampionKey();
        return list
            .filter(
                (s) =>
                    (!taken().has(s.championKey) || s.championKey === current) &&
                    (filters.roleFilter() === undefined || s.role === filters.roleFilter()) &&
                    matches(s.championKey),
            )
            .slice(0, 60);
    });
    const bans = createMemo(() => sugg.banSuggestions().filter((b) => matches(b.championKey)).slice(0, 60));

    const target = () => {
        const s = draft.selection;
        if (!s.team) return "先點左右兩邊的位置";
        return `${banning() ? "禁用" : "選角"}：${TEAM[s.team].label} ${s.index + 1} 號位`;
    };

    const choose = (key: string, role?: Role) => {
        const s = draft.selection;
        if (!s.team) return;
        if (banning()) draft.banChampion(s.team, s.index, key);
        else draft.pickChampion(s.team, s.index, key, role);
    };

    return (
        <div class="hx-panel h-full flex flex-col p-4 gap-3" style={{ "--edge": draft.selection.team ? TEAM[draft.selection.team].color : undefined }}>
            <div class="flex items-center gap-3 flex-wrap">
                <span
                    class="hx-tc text-[15px] px-3 py-1.5 text-night"
                    style={{
                        background: draft.selection.team ? TEAM[draft.selection.team].color : "var(--line)",
                        "clip-path": "var(--hexcap)",
                    }}
                >
                    {target()}
                </span>
                <Show when={!banning()}>
                    <div class="flex gap-1">
                        <button
                            class="hx-role"
                            classList={{ "hx-role-on": filters.roleFilter() === undefined }}
                            onClick={() => filters.setRoleFilter(undefined)}
                        >
                            全部
                        </button>
                        <For each={ROLES}>
                            {(r) => (
                                <button
                                    class="hx-role"
                                    classList={{ "hx-role-on": filters.roleFilter() === r }}
                                    title={ROLE_LABEL[r]}
                                    onClick={() => filters.setRoleFilter(filters.roleFilter() === r ? undefined : r)}
                                >
                                    <RoleIcon role={r} class="w-5 h-5" />
                                </button>
                            )}
                        </For>
                    </div>
                </Show>
                <div class="flex-1" />
                <input
                    class="hx-input w-[180px]"
                    placeholder="搜尋英雄"
                    value={filters.search()}
                    onInput={(e) => filters.setSearch(e.currentTarget.value)}
                />
            </div>
            <div class="flex-1 min-h-0 overflow-y-auto hx-scroll pr-1">
                <Show
                    when={!banning()}
                    fallback={
                        <div class="grid grid-cols-[repeat(auto-fill,minmax(190px,1fr))] gap-2">
                            <For each={bans()}>
                                {(b, i) => (
                                    <SuggestCard
                                        k={b.championKey}
                                        i={i()}
                                        role={b.threats[0]?.role}
                                        value={`威脅 +${(b.score * 100).toFixed(1)}%`}
                                        valueClass="text-[#ff6fb5]"
                                        onClick={() => choose(b.championKey)}
                                    />
                                )}
                            </For>
                        </div>
                    }
                >
                    <div class="grid grid-cols-[repeat(auto-fill,minmax(190px,1fr))] gap-2">
                        <For each={picks()}>
                            {(s, i) => (
                                <SuggestCard
                                    k={s.championKey}
                                    i={i()}
                                    role={s.role}
                                    value={pct(s.draftResult.winrate)}
                                    valueClass={winClass(s.draftResult.winrate)}
                                    current={s.championKey === draft.selectedChampionKey()}
                                    onClick={() => choose(s.championKey, s.role)}
                                />
                            )}
                        </For>
                    </div>
                </Show>
                <Show when={(banning() ? bans() : picks()).length === 0}>
                    <div class="py-12 text-center hx-tc text-ink-soft">沒有符合的英雄</div>
                </Show>
            </div>
        </div>
    );
};

const SuggestCard: Component<{
    k: string;
    i: number;
    role?: Role;
    value: string;
    valueClass: string;
    current?: boolean;
    onClick: () => void;
}> = (props) => {
    const champ = useChamp();
    return (
        <button
            class="hx-sugg hx-rise"
            classList={{ "hx-sugg-current": props.current }}
            style={{ "--i": Math.min(props.i, 14) }}
            onClick={props.onClick}
        >
            <Avatar k={props.k} size={40} />
            <div class="flex-1 min-w-0 text-left">
                <div class="hx-tc text-[15px] leading-tight truncate text-ink">{champ.name(props.k)}</div>
                <div class="flex items-center gap-1 text-[12px] hx-body text-ink-soft whitespace-nowrap">
                    <Show when={props.role !== undefined}>
                        <RoleIcon role={props.role!} class="w-3 h-3" />
                        {ROLE_LABEL[props.role!]}
                    </Show>
                </div>
            </div>
            <span class={`hx-tc text-[15px] ${props.valueClass}`}>{props.value}</span>
        </button>
    );
};

// ─── analysis ──────────────────────────────────────────────────

const AnalysisView: Component = () => {
    const analysis = useDraftAnalysis();
    const res = () => analysis.allyDraftAnalysis();
    const matchups = () =>
        [...(res()?.matchupRating.matchupResults ?? [])]
            .sort((a, b) => Math.abs(b.rating) - Math.abs(a.rating))
            .slice(0, 8);
    const duos = (team: "ally" | "enemy") =>
        [...((team === "ally" ? res()?.allyDuoRating : res()?.enemyDuoRating)?.duoResults ?? [])]
            .sort((a, b) => Math.abs(b.rating) - Math.abs(a.rating))
            .slice(0, 5);

    return (
        <div class="h-full grid grid-cols-3 gap-3 min-h-0">
            <AnalysisCard title="英雄強度" hint="各英雄在這個位置的勝率">
                <For each={[...(res()?.allyChampionRating.championResults ?? []), ...(res()?.enemyChampionRating.championResults ?? [])]}>
                    {(c, i) => (
                        <Line i={i()}>
                            <Avatar
                                k={c.championKey}
                                size={30}
                                ring={i() < (res()?.allyChampionRating.championResults.length ?? 0) ? TEAM.ally.color : TEAM.opponent.color}
                            />
                            <ChampLabel k={c.championKey} role={c.role} />
                            <span class={`hx-tc text-[14px] ${winClass(ratingToWinrate(c.rating))}`}>
                                {pct(ratingToWinrate(c.rating))}
                            </span>
                        </Line>
                    )}
                </For>
            </AnalysisCard>
            <AnalysisCard title="對線對位" hint="影響最大的對位（我方視角）">
                <For each={matchups()}>
                    {(m, i) => (
                        <Line i={i()}>
                            <Avatar k={m.championKeyA} size={30} ring={TEAM.ally.color} />
                            <span class="hx-body text-[12px] text-ink-soft">vs</span>
                            <Avatar k={m.championKeyB} size={30} ring={TEAM.opponent.color} />
                            <div class="flex-1" />
                            <span class={`hx-tc text-[14px] ${winClass(ratingToWinrate(m.rating))}`}>{delta(m.rating)}</span>
                        </Line>
                    )}
                </For>
            </AnalysisCard>
            <AnalysisCard title="隊友配合" hint="兩兩組合的加成">
                <div class="hx-body text-[12px] mb-1" style={{ color: TEAM.ally.color }}>我方</div>
                <For each={duos("ally")}>
                    {(d, i) => (
                        <Line i={i()}>
                            <Avatar k={d.championKeyA} size={28} />
                            <Avatar k={d.championKeyB} size={28} />
                            <div class="flex-1" />
                            <span class={`hx-tc text-[14px] ${winClass(ratingToWinrate(d.rating))}`}>{delta(d.rating)}</span>
                        </Line>
                    )}
                </For>
                <div class="hx-body text-[12px] mt-2 mb-1" style={{ color: TEAM.opponent.color }}>敵方</div>
                <For each={duos("enemy")}>
                    {(d, i) => (
                        <Line i={i() + 5}>
                            <Avatar k={d.championKeyA} size={28} />
                            <Avatar k={d.championKeyB} size={28} />
                            <div class="flex-1" />
                            <span class={`hx-tc text-[14px] ${winClass(ratingToWinrate(d.rating))}`}>{delta(d.rating)}</span>
                        </Line>
                    )}
                </For>
            </AnalysisCard>
        </div>
    );
};

const AnalysisCard: Component<{ title: string; hint: string; children: any }> = (props) => (
    <div class="hx-panel p-4 flex flex-col min-h-0">
        <div class="hx-tc text-[17px] text-ink">{props.title}</div>
        <div class="hx-body text-[12.5px] text-ink-soft mb-2">{props.hint}</div>
        <div class="flex-1 min-h-0 overflow-y-auto hx-scroll flex flex-col gap-1.5 pr-1">{props.children}</div>
    </div>
);

const Line: Component<{ i: number; children: any }> = (props) => (
    <div class="flex items-center gap-2 hx-rise" style={{ "--i": props.i }}>
        {props.children}
    </div>
);

const ChampLabel: Component<{ k: string; role: Role }> = (props) => {
    const champ = useChamp();
    return (
        <div class="flex-1 min-w-0">
            <div class="hx-tc text-[14px] leading-tight truncate text-ink">{champ.name(props.k)}</div>
            <div class="hx-body text-[11.5px] text-ink-soft">{ROLE_LABEL[props.role]}</div>
        </div>
    );
};
