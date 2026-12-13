import { Component, For, Show, createMemo, createSignal } from "solid-js";
import { formatClock, ObjectiveView } from "./api";
import { ddragonVersion } from "./ddragon";
import { helper } from "./store";
import { Seg } from "./ui";

type Phase = "early" | "mid" | "late";
type Side = "blue" | "red";
type Spot = {
    /** position on the 512×512 minimap, seen from the blue side */
    x: number;
    y: number;
    name: string;
    why: string;
    /** control ward */
    pink?: boolean;
};

/** Support ward spots for the blue side; the red side is the mirror image. */
const SPOTS: Record<Phase, Spot[]> = {
    early: [
        { x: 385, y: 385, name: "下路河道入口", why: "看對面打野來抓下" },
        { x: 300, y: 305, name: "河道草叢", why: "看打野、守小龍", pink: true },
        { x: 440, y: 300, name: "對面三角草", why: "知道對面打野在哪" },
    ],
    mid: [
        { x: 372, y: 318, name: "小龍坑入口", why: "開龍前一分鐘插", pink: true },
        { x: 402, y: 262, name: "對面藍 buff", why: "深眼，抓打野路線" },
        { x: 226, y: 276, name: "中路河道", why: "看中路遊走" },
    ],
    late: [
        { x: 195, y: 182, name: "巴龍坑入口", why: "開巴龍前插好", pink: true },
        { x: 140, y: 215, name: "上路河道入口", why: "看繞後" },
        { x: 250, y: 118, name: "對面紅 buff", why: "看對面集合" },
        { x: 300, y: 205, name: "對面野區入口", why: "推進時的視野" },
    ],
};

const PHASE_LABEL: Record<Phase, string> = { early: "前期", mid: "中期", late: "後期" };

const phaseAt = (t: number): Phase => (t < 6 * 60 ? "early" : t < 20 * 60 ? "mid" : "late");

const OBJ_LABEL: Record<string, string> = {
    inhib: "水晶",
    baron: "巴龍 buff",
    elder: "遠古龍 buff",
};
const LANE: Record<string, string> = { TOP: "上路", MID: "中路", BOT: "下路" };

export const objectiveTitle = (o: ObjectiveView) =>
    o.kind === "inhib"
        ? `${o.side === "ally" ? "我方" : "敵方"}${LANE[o.lane] ?? ""}水晶`
        : `${o.side === "ally" ? "我方" : "敵方"} ${OBJ_LABEL[o.kind]}`;

export const objectiveVerb = (o: ObjectiveView) => (o.kind === "inhib" ? "重生" : "結束");

export const MapPage: Component = () => {
    const snap = () => helper.state()?.snapshot;
    const live = () => snap()?.phase === "live" || snap()?.phase === "preview";
    const [phaseSel, setPhaseSel] = createSignal<Phase | "auto">("auto");
    const [sideSel, setSideSel] = createSignal<Side | "auto">("auto");
    const autoPhase = () => phaseAt(snap()?.gameTime ?? 0);
    const autoSide = (): Side => (snap()?.myTeam === "CHAOS" ? "red" : "blue");
    const phase = () => (phaseSel() === "auto" ? autoPhase() : (phaseSel() as Phase));
    const side = () => (sideSel() === "auto" ? autoSide() : (sideSel() as Side));
    const spots = createMemo(() =>
        SPOTS[phase()].map((s) =>
            side() === "red" ? { ...s, x: 512 - s.x, y: 512 - s.y } : s,
        ),
    );
    const objectives = () => snap()?.objectives ?? [];

    return (
        <div class="absolute inset-0 overflow-y-auto hx-scroll">
            <div class="px-6 pt-2 pb-6 flex gap-7 items-start">
                {/* minimap */}
                <div class="relative shrink-0 w-[min(600px,calc(var(--vh,1vh)*100-150px))] aspect-square">
                    <div class="absolute inset-0 hx-dark overflow-hidden">
                        <img
                            src={`https://ddragon.leagueoflegends.com/cdn/${ddragonVersion()}/img/map/map11.png`}
                            alt=""
                            class="w-full h-full"
                            style={{ filter: "grayscale(1) brightness(.62) contrast(1.15)" }}
                            draggable={false}
                        />
                        <div class="absolute inset-0 mix-blend-color" style={{ background: "#5b3a8c" }} />
                    </div>
                    {/* key = phase+side so markers re-animate on change */}
                    <For each={spots()}>
                        {(s, i) => (
                            <div
                                class="absolute -translate-x-1/2 -translate-y-1/2 hx-rise"
                                style={{
                                    left: `${(s.x / 512) * 100}%`,
                                    top: `${(s.y / 512) * 100}%`,
                                    "--i": i(),
                                }}
                            >
                                <span
                                    class="absolute inset-0 rounded-full animate-ping opacity-60"
                                    style={{ background: s.pink ? "var(--cyan)" : "var(--pink)" }}
                                />
                                <span
                                    class="relative flex items-center justify-center w-9 h-9 rounded-full hx-title text-[18px] border-[3px] border-night"
                                    style={{
                                        background: s.pink ? "var(--cyan)" : "var(--pink)",
                                        color: s.pink ? "#0d0914" : "#fff",
                                    }}
                                >
                                    {i() + 1}
                                </span>
                            </div>
                        )}
                    </For>
                    <span class="absolute left-3 bottom-3 hx-sticker" style={{ "--sticker": side() === "blue" ? "#3b6fd6" : "#d63b55" }}>
                        {side() === "blue" ? "藍方" : "紅方"}
                    </span>
                </div>

                {/* list + timers */}
                <div class="flex-1 min-w-0 flex flex-col gap-5">
                    <div class="flex items-center gap-3 flex-wrap">
                        <Seg
                            value={phaseSel()}
                            options={[
                                { value: "auto", label: `自動・${PHASE_LABEL[autoPhase()]}` },
                                { value: "early", label: "前期" },
                                { value: "mid", label: "中期" },
                                { value: "late", label: "後期" },
                            ]}
                            onChange={setPhaseSel}
                        />
                        <Seg
                            value={sideSel()}
                            options={[
                                { value: "auto", label: "自動" },
                                { value: "blue", label: "藍方" },
                                { value: "red", label: "紅方" },
                            ]}
                            onChange={setSideSel}
                        />
                    </div>

                    <section class="hx-panel p-5">
                        <div class="hx-panel-title mb-3">輔助插眼</div>
                        <div class="flex flex-col gap-2">
                            <For each={spots()}>
                                {(s, i) => (
                                    <div
                                        class="flex items-center gap-3.5 py-2 hx-rise"
                                        style={{ "--i": i() }}
                                    >
                                        <span
                                            class="flex items-center justify-center w-9 h-9 shrink-0 rounded-full hx-title text-[18px]"
                                            style={{
                                                background: s.pink ? "var(--cyan)" : "var(--pink)",
                                                color: s.pink ? "#0d0914" : "#fff",
                                            }}
                                        >
                                            {i() + 1}
                                        </span>
                                        <div class="min-w-0">
                                            <div class="hx-tc text-[19px] leading-tight">
                                                {s.name}
                                                <Show when={s.pink}>
                                                    <span class="ml-2 text-[13px] text-hex">控制守衛</span>
                                                </Show>
                                            </div>
                                            <div class="hx-body text-[14px] text-ink-soft!">{s.why}</div>
                                        </div>
                                    </div>
                                )}
                            </For>
                        </div>
                    </section>

                    <section class="hx-panel hx-panel-cyan p-5">
                        <div class="hx-panel-title mb-3">計時</div>
                        <Show
                            when={objectives().length > 0}
                            fallback={
                                <div class="hx-body text-[15px] text-ink-soft! py-2">
                                    {live()
                                        ? "水晶被打掉、拿到巴龍或遠古龍時會自動倒數"
                                        : "遊戲中自動顯示水晶重生、巴龍與遠古龍 buff 剩餘時間"}
                                </div>
                            }
                        >
                            <div class="grid grid-cols-2 gap-3">
                                <For each={objectives()}>
                                    {(o, i) => <ObjectiveCard o={o} i={i()} />}
                                </For>
                            </div>
                        </Show>
                    </section>
                </div>
            </div>
        </div>
    );
};

const ObjectiveCard: Component<{ o: ObjectiveView; i: number }> = (props) => {
    const ally = () => props.o.side === "ally";
    return (
        <div
            class="flex items-center gap-3 px-4 py-3 hx-rise"
            style={{
                "--i": props.i,
                background: ally() ? "rgba(30,227,255,.1)" : "rgba(255,45,149,.12)",
                "border-left": `4px solid ${ally() ? "var(--cyan)" : "var(--pink)"}`,
            }}
        >
            <div class="min-w-0 flex-1">
                <div class="hx-tc text-[16px] truncate">{objectiveTitle(props.o)}</div>
                <div class="hx-body text-[12.5px] text-ink-soft!">{objectiveVerb(props.o)}</div>
            </div>
            <div class="hx-title text-[30px] tabular-nums">{formatClock(props.o.remaining)}</div>
        </div>
    );
};
