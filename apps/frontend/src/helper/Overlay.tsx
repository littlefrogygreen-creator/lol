import { Component, For, Index, Show, onCleanup, onMount } from "solid-js";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { isTauri } from "@tauri-apps/api/core";
import {
    api,
    EnemyView,
    formatClock,
    ObjectiveView,
    OverlayConfig,
    OverlayPosition,
    onEvent,
} from "./api";
import { championIconUrl, loadDDragon } from "./ddragon";
import { helper } from "./store";
import { Portrait } from "./ui";

/** Sample enemies for previews of the overlay. */
export const DEMO_ENEMIES: EnemyView[] = [
    ["Garen", "蓋倫", 0, 300],
    ["LeeSin", "李星", 112, 300],
    ["Ahri", "阿璃", 0, 254],
    ["Jinx", "吉茵珂絲", 24, 300],
    ["Thresh", "瑟雷西", 0, 254],
].map(([id, name, rem, cd], index) => ({
    index,
    championId: id as string,
    championName: name as string,
    position: "",
    hasFlash: true,
    flashSlot: 1,
    cooldown: cd as number,
    haste: 0,
    cosmicAssumed: false,
    boots: false,
    usedAt: null,
    readyAt: null,
    remaining: rem as number,
    source: "",
}));

type ViewProps = {
    enemies: EnemyView[];
    objectives?: ObjectiveView[];
    cfg: OverlayConfig;
    warnBefore: number;
    clickable: boolean;
    edit?: boolean;
    editHint?: string;
};

const actions = (props: { enemy: EnemyView; clickable: boolean }) => {
    let wheelAt = 0;
    return {
        onClick: () =>
            props.clickable && api.toggle(props.enemy.index).then(helper.poll),
        onContextMenu: (e: MouseEvent) => {
            e.preventDefault();
            if (props.clickable) api.reset(props.enemy.index).then(helper.poll);
        },
        onWheel: (e: WheelEvent) => {
            if (!props.clickable) return;
            const now = Date.now();
            if (now - wheelAt < 80) return;
            wheelAt = now;
            api.adjust(props.enemy.index, e.deltaY > 0 ? -5 : 5).then(
                helper.poll,
            );
        },
    };
};

/** "List" style: a dark plate per enemy with a big countdown. */
const Plate: Component<{
    enemy: EnemyView;
    s: number;
    horizontal: boolean;
    warnBefore: number;
    clickable: boolean;
}> = (props) => {
    const down = () => props.enemy.remaining > 0;
    const warn = () => down() && props.enemy.remaining <= props.warnBefore;
    const ready = () => !down() && props.enemy.hasFlash;
    const s = () => props.s;
    const a = actions(props);
    return (
        <div
            class="hx-plate"
            data-ready={ready()}
            data-warn={warn()}
            style={{
                width: props.horizontal ? `${144 * s()}px` : `${200 * s()}px`,
                height: props.horizontal ? `${64 * s()}px` : `${50 * s()}px`,
                gap: `${8 * s()}px`,
                "padding-left": `${10 * s()}px`,
                "padding-right": `${12 * s()}px`,
                opacity: props.enemy.hasFlash ? 1 : 0.55,
                cursor: props.clickable ? "pointer" : "default",
            }}
            title={`${props.enemy.championName}：點一下標記／清除，右鍵清除，滾輪 ±5 秒`}
            {...a}
        >
            <img
                src={championIconUrl(props.enemy.championId)}
                alt=""
                draggable={false}
                class="shrink-0"
                style={{
                    width: `${36 * s()}px`,
                    height: `${36 * s()}px`,
                    "border-radius": "50%",
                    border: `${2 * s()}px solid ${ready() ? "#22c3d6" : warn() ? "#f0a43a" : "#b88a3e"}`,
                    filter: down() ? "grayscale(0.8) brightness(0.65)" : "none",
                }}
            />
            <div
                class="flex-1 min-w-0 flex flex-col justify-center"
                classList={{ "items-end": props.horizontal }}
            >
                <Show when={!props.horizontal}>
                    <div
                        class="hx-tc truncate leading-tight"
                        style={{ "font-size": `${14 * s()}px` }}
                    >
                        {props.enemy.championName}
                    </div>
                </Show>
                <Show when={props.horizontal}>
                    <div
                        class="hx-tc truncate leading-tight opacity-80"
                        style={{ "font-size": `${11 * s()}px` }}
                    >
                        {props.enemy.championName}
                    </div>
                </Show>
                <Show when={!props.horizontal && !down()}>
                    <div
                        class="leading-tight font-body"
                        style={{
                            "font-size": `${10.5 * s()}px`,
                            color: props.enemy.hasFlash ? "#7fe3ee" : "#958c98",
                        }}
                    >
                        {props.enemy.hasFlash ? "閃現可用" : "沒帶閃現"}
                    </div>
                </Show>
                <Show when={props.horizontal}>
                    <Count enemy={props.enemy} s={s()} warn={warn()} big={26} />
                </Show>
            </div>
            <Show when={!props.horizontal}>
                <Count enemy={props.enemy} s={s()} warn={warn()} big={26} />
            </Show>
            <Show when={down()}>
                <div
                    class="hx-plate-bar"
                    style={{
                        width: `calc((100% - 4px) * ${props.enemy.remaining / Math.max(1, props.enemy.cooldown)})`,
                    }}
                />
            </Show>
        </div>
    );
};

const Count: Component<{
    enemy: EnemyView;
    s: number;
    warn: boolean;
    big: number;
}> = (props) => (
    <Show
        when={props.enemy.remaining > 0}
        fallback={
            <span
                class="hx-title shrink-0"
                style={{
                    "font-size": `${props.big * 0.8 * props.s}px`,
                    color: props.enemy.hasFlash ? "#22c3d6" : "#6e6673",
                }}
            >
                {props.enemy.hasFlash ? "✓" : "—"}
            </span>
        }
    >
        <span
            class="hx-title shrink-0 tabular-nums"
            style={{
                "font-size": `${props.big * props.s}px`,
                color: props.warn ? "#f0a43a" : "#f7f2ea",
                "letter-spacing": "0.02em",
            }}
        >
            {props.enemy.remaining >= 60
                ? formatClock(props.enemy.remaining)
                : Math.ceil(props.enemy.remaining)}
        </span>
    </Show>
);

const SHORT: Record<string, string> = { TOP: "上", MID: "中", BOT: "下" };

/** "敵中路水晶 3:12" style timer under the flash list. */
const ObjectiveChip: Component<{ o: ObjectiveView; s: number }> = (props) => {
    const ally = () => props.o.side === "ally";
    const label = () =>
        props.o.kind === "inhib"
            ? `${ally() ? "我" : "敵"}${SHORT[props.o.lane] ?? ""}水晶`
            : `${ally() ? "我" : "敵"}${props.o.kind === "baron" ? "巴龍" : "遠古"}`;
    return (
        <div
            class="flex items-center justify-between gap-2 hx-tc"
            style={{
                height: `${30 * props.s}px`,
                padding: `0 ${8 * props.s}px`,
                "font-size": `${13 * props.s}px`,
                color: "#f7f0ff",
                background: "rgba(13,9,20,.86)",
                "border-left": `${3 * props.s}px solid ${ally() ? "#1ee3ff" : "#ff2d95"}`,
            }}
        >
            <span class="whitespace-nowrap">{label()}</span>
            <span class="hx-title tabular-nums" style={{ "font-size": `${16 * props.s}px` }}>
                {formatClock(props.o.remaining)}
            </span>
        </div>
    );
};

/** The overlay's content; also used for previews inside the main window. */
export const OverlayView: Component<ViewProps> = (props) => {
    const s = () => props.cfg.scale;
    const horizontal = () => props.cfg.layout === "horizontal";
    const shown = () =>
        props.cfg.onlyCooldown && !props.edit
            ? props.enemies.filter((e) => e.remaining > 0)
            : props.enemies;
    return (
        <div
            class="relative flex"
            classList={{
                "flex-col": !horizontal(),
                "flex-row": horizontal(),
                "outline-2 outline-dashed outline-brass-light -outline-offset-2 bg-[#16131b]/55 cursor-move":
                    !!props.edit,
            }}
            style={{
                gap: props.cfg.style === "list" ? `${6 * s()}px` : "0px",
                padding: "8px",
                "padding-bottom": props.edit ? "22px" : "8px",
                opacity: props.cfg.opacity,
            }}
        >
            <Index each={shown()}>
                {(item) => {
                    const e = () => item();
                    return (
                        <Show
                            when={props.cfg.style === "list"}
                            fallback={
                                <div
                                    class="flex items-center justify-center"
                                    style={{
                                        width: `${74 * s()}px`,
                                        height: `${70 * s()}px`,
                                    }}
                                    {...actions({
                                        get enemy() {
                                            return e();
                                        },
                                        get clickable() {
                                            return props.clickable;
                                        },
                                    })}
                                >
                                    <Portrait
                                        enemy={e()}
                                        size={56 * s()}
                                        warnBefore={props.warnBefore}
                                        countSize={19 * s()}
                                        showFlash={false}
                                    />
                                </div>
                            }
                        >
                            <Plate
                                enemy={e()}
                                s={s()}
                                horizontal={horizontal()}
                                warnBefore={props.warnBefore}
                                clickable={props.clickable}
                            />
                        </Show>
                    );
                }}
            </Index>
            <Show when={props.cfg.objectives && (props.objectives?.length ?? 0) > 0}>
                <div
                    class="flex gap-1"
                    classList={{ "flex-col": !horizontal(), "flex-row": horizontal() }}
                    style={{ "margin-top": horizontal() ? "0" : `${4 * s()}px` }}
                >
                    <For each={props.objectives!.slice(0, 3)}>
                        {(o) => <ObjectiveChip o={o} s={s()} />}
                    </For>
                </div>
            </Show>
            <Show when={props.edit}>
                <div class="absolute left-1/2 -translate-x-1/2 bottom-1 whitespace-nowrap text-[10px] font-body text-ink bg-night/80 px-2 rounded-sm pointer-events-none">
                    {props.editHint ?? "拖曳移動"}
                </div>
            </Show>
        </div>
    );
};

/** Root of the transparent, always-on-top overlay window. */
export const Overlay: Component = () => {
    const state = () => helper.state();
    const edit = () => !!state()?.status.overlayEdit;

    let unlisten: (() => void) | undefined;
    onMount(() => {
        document.documentElement.style.background = "transparent";
        document.body.style.background = "transparent";
        loadDDragon();
        helper.loadConfig();
        helper.startPolling(250);
        // A detected flash shows up immediately instead of at the next poll.
        onEvent("helper:detected", () => helper.poll()).then(
            (u) => (unlisten = u),
        );
    });
    onCleanup(() => unlisten?.());

    const startDrag = (e: MouseEvent) => {
        if (!edit() || e.button !== 0 || !isTauri()) return;
        getCurrentWindow().startDragging();
    };

    return (
        <div
            class="w-screen h-screen select-none overflow-hidden"
            onMouseDown={startDrag}
        >
            <Show when={state()?.overlay}>
                <OverlayView
                    enemies={state()!.snapshot.enemies}
                    objectives={state()!.snapshot.objectives}
                    cfg={state()!.overlay}
                    warnBefore={helper.config.tracker.warnBefore}
                    clickable={!edit() && state()!.overlay.clickable}
                    edit={edit()}
                    editHint={
                        helper.config.hotkeys.enabled
                            ? `拖曳移動 · ${helper.config.hotkeys.toggleOverlayEdit} 完成`
                            : "拖曳移動 · 回程式按「完成」"
                    }
                />
            </Show>
        </div>
    );
};

export const POSITION_OPTIONS: { value: OverlayPosition; label: string }[] = [
    { value: "left", label: "左邊" },
    { value: "top", label: "上面" },
    { value: "right", label: "右邊" },
];

export function chooseOverlayPosition(p: OverlayPosition) {
    helper.updateConfig((c) => {
        c.overlay.position = p;
        if (p !== "custom")
            c.overlay.layout = p === "top" ? "horizontal" : "vertical";
    });
}

/** A small 16:9 "game screen" showing where the overlay will sit. */
export const PlacementPreview: Component<{
    width: number;
    enemies?: EnemyView[];
}> = (props) => {
    const cfg = () => helper.config.overlay;
    const H = () => (props.width * 9) / 16;
    const s = () => cfg().scale * (props.width / 1920) * 1.7;
    const place = () => {
        const o = cfg();
        switch (o.position) {
            case "left":
                return { left: "0.4%", top: "20%" };
            case "top":
                return {
                    left: "50%",
                    top: "4.5%",
                    transform: "translateX(-50%)",
                };
            case "right":
                return { right: "0.4%", top: "34%" };
            default:
                return { left: `${o.x * 100}%`, top: `${o.y * 100}%` };
        }
    };
    return (
        <div
            class="relative overflow-hidden border-[1.5px] border-night shrink-0"
            style={{
                width: `${props.width}px`,
                height: `${H()}px`,
                background:
                    "radial-gradient(ellipse at 55% 45%, #56683f, #34422b 60%, #1d251a)",
            }}
        >
            <div class="absolute left-[-10%] top-[32%] w-[120%] h-[12%] bg-[#4a7690]/45 rotate-[14deg] blur-[3px]" />
            <div class="absolute right-0 top-0 w-[21%] h-[4%] bg-black/80" />
            <div class="absolute left-[32%] bottom-0 w-[36%] h-[12%] bg-[#101418] border-2 border-b-0 border-[#7d6331] rounded-t-md" />
            <div class="absolute right-0 bottom-0 w-[16%] h-[28%] bg-[#1c2a20] border-2 border-[#7d6331]" />
            <div class="absolute left-[1%] top-[74%] flex flex-col gap-[3px]">
                <div class="h-[3px] w-[90px] bg-white/50" />
                <div class="h-[3px] w-[70px] bg-white/50" />
                <div class="h-[3px] w-[80px] bg-white/50" />
            </div>
            <div class="absolute" style={place()}>
                <OverlayView
                    enemies={props.enemies ?? DEMO_ENEMIES}
                    cfg={{
                        ...cfg(),
                        scale: s(),
                        opacity: 1,
                        onlyCooldown: false,
                    }}
                    warnBefore={30}
                    clickable={false}
                />
            </div>
        </div>
    );
};
