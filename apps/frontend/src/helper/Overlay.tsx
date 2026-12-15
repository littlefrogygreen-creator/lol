import { Component, For, Show, onMount } from "solid-js";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { isTauri } from "@tauri-apps/api/core";
import { formatClock, ObjectiveView, OverlayConfig, OverlayPosition } from "./api";
import { loadDDragon } from "./ddragon";
import { helper } from "./store";

/** Sample timers for previews of the overlay. */
export const DEMO_OBJECTIVES: ObjectiveView[] = [
    { kind: "baron", side: "ally", lane: "", remaining: 142 },
    { kind: "inhib", side: "enemy", lane: "MID", remaining: 192 },
];

type ViewProps = {
    objectives?: ObjectiveView[];
    cfg: OverlayConfig;
    edit?: boolean;
    editHint?: string;
};

const SHORT: Record<string, string> = { TOP: "上", MID: "中", BOT: "下" };

/** "敵中路水晶 3:12" style timer. */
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
            <Show when={(props.objectives?.length ?? 0) > 0}>
                <div
                    class="flex gap-1"
                    classList={{ "flex-col": !horizontal(), "flex-row": horizontal() }}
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

    onMount(() => {
        document.documentElement.style.background = "transparent";
        document.body.style.background = "transparent";
        loadDDragon();
        helper.loadConfig();
        helper.startPolling(250);
    });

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
                    objectives={
                        edit() && state()!.snapshot.objectives.length === 0
                            ? DEMO_OBJECTIVES
                            : state()!.snapshot.objectives
                    }
                    cfg={state()!.overlay}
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
                    objectives={DEMO_OBJECTIVES}
                    cfg={{
                        ...cfg(),
                        scale: s(),
                        opacity: 1,
                    }}
                />
            </div>
        </div>
    );
};
