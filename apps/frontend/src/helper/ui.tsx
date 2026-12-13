import { Component, For, JSX, Show, createSignal } from "solid-js";
import {
    championIconUrl,
    championLoadingUrl,
    championSplashUrl,
    flashIconUrl,
} from "./ddragon";
import { EnemyView, formatClock } from "./api";

export const Panel: Component<{
    title?: JSX.Element;
    eyebrow?: string;
    class?: string;
    children: JSX.Element;
    right?: JSX.Element;
}> = (props) => (
    <section class={`hx-panel p-5 ${props.class ?? ""}`}>
        <Show when={props.title}>
            <div class="mb-3">
                <Show when={props.eyebrow}>
                    <div class="hx-eyebrow mb-0.5">{props.eyebrow}</div>
                </Show>
                <div class="flex items-center gap-3">
                    <h2 class="hx-panel-title flex-1">{props.title}</h2>
                    {props.right}
                </div>
            </div>
        </Show>
        {props.children}
    </section>
);

export const Toggle: Component<{
    value: boolean;
    onChange: (v: boolean) => void;
    disabled?: boolean;
    label?: string;
}> = (props) => (
    <button
        type="button"
        role="switch"
        aria-checked={props.value}
        aria-label={props.label}
        class="hx-switch"
        classList={{ "opacity-40 pointer-events-none": props.disabled }}
        data-on={props.value}
        onClick={() => props.onChange(!props.value)}
    />
);

export function Seg<T extends string>(props: {
    value: T;
    options: { value: T; label: string }[];
    onChange: (v: T) => void;
}) {
    return (
        <div class="hx-seg">
            <For each={props.options}>
                {(o) => (
                    <button
                        type="button"
                        data-active={o.value === props.value}
                        onClick={() => props.onChange(o.value)}
                    >
                        {o.label}
                    </button>
                )}
            </For>
        </div>
    );
}

export const Range: Component<{
    value: number;
    min: number;
    max: number;
    step: number;
    onChange: (v: number) => void;
    format?: (v: number) => string;
}> = (props) => {
    const fill = () =>
        `${((props.value - props.min) / (props.max - props.min)) * 100}%`;
    return (
        <div class="flex items-center gap-3 min-w-[230px]">
            <input
                type="range"
                class="hx-range flex-1"
                style={{ "--fill": fill() }}
                min={props.min}
                max={props.max}
                step={props.step}
                value={props.value}
                onInput={(e) => props.onChange(Number(e.currentTarget.value))}
            />
            <span class="w-14 text-right hx-tc text-[15px] tabular-nums">
                {props.format ? props.format(props.value) : props.value}
            </span>
        </div>
    );
};

/** One setting row: label + description on the left, control on the right. */
export const Row: Component<{
    label: JSX.Element;
    desc?: JSX.Element;
    children: JSX.Element;
}> = (props) => (
    <div class="flex items-center gap-6 py-3 border-b border-dashed border-ink/20 last:border-b-0">
        <div class="flex-1 min-w-0">
            <div class="hx-tc text-[17px] text-ink">{props.label}</div>
            <Show when={props.desc}>
                <div class="hx-body text-[14px] mt-0.5 leading-snug text-ink-soft!">
                    {props.desc}
                </div>
            </Show>
        </div>
        <div class="shrink-0 flex items-center gap-2">{props.children}</div>
    </div>
);

/** Collapsible "進階" block, closed by default so the basics stay simple. */
export const Advanced: Component<{ children: JSX.Element; label?: string }> = (
    props,
) => {
    const [open, setOpen] = createSignal(false);
    return (
        <div class="mt-2">
            <button
                class="flex items-center gap-2 hx-eyebrow py-1 hover:text-ink"
                onClick={() => setOpen(!open())}
            >
                <span
                    class="inline-block transition-transform"
                    style={{ transform: open() ? "rotate(90deg)" : "none" }}
                >
                    ▸
                </span>
                {props.label ?? "進階"}
            </button>
            <Show when={open()}>
                <div class="hx-pop border-t border-ink/15 mt-1">
                    {props.children}
                </div>
            </Show>
        </div>
    );
};

export const Kbd: Component<{ children: JSX.Element }> = (props) => (
    <kbd class="hx-kbd">{props.children}</kbd>
);

/** A hotkey such as "Ctrl+Shift+1" rendered as keycaps. */
export const Keys: Component<{ value: string }> = (props) => (
    <span class="inline-flex items-center gap-1">
        <For each={props.value.split("+")}>
            {(k, i) => (
                <>
                    <Show when={i() > 0}>
                        <span class="text-[11px] opacity-60">+</span>
                    </Show>
                    <Kbd>{k}</Kbd>
                </>
            )}
        </For>
    </span>
);

/** Click, then press a key combination to record a hotkey. */
export const HotkeyInput: Component<{
    value: string;
    onChange: (v: string) => void;
}> = (props) => {
    const [recording, setRecording] = createSignal(false);
    const onKey = (e: KeyboardEvent) => {
        if (!recording()) return;
        e.preventDefault();
        if (e.key === "Escape") {
            setRecording(false);
            return;
        }
        if (e.key === "Backspace" || e.key === "Delete") {
            props.onChange("");
            setRecording(false);
            return;
        }
        if (["Control", "Shift", "Alt", "Meta"].includes(e.key)) return;
        const parts: string[] = [];
        if (e.ctrlKey) parts.push("Ctrl");
        if (e.altKey) parts.push("Alt");
        if (e.shiftKey) parts.push("Shift");
        let key = e.code;
        if (key.startsWith("Digit")) key = key.slice(5);
        else if (key.startsWith("Key")) key = key.slice(3);
        parts.push(key);
        props.onChange(parts.join("+"));
        setRecording(false);
    };
    return (
        <button
            type="button"
            class="hx-input min-w-[160px] text-center font-mono text-[13px]"
            classList={{ "border-vi! text-vi": recording() }}
            onClick={() => setRecording(true)}
            onBlur={() => setRecording(false)}
            onKeyDown={onKey}
        >
            {recording() ? "請按下按鍵…" : props.value || "（未設定）"}
        </button>
    );
};

/** Round champion portrait with a brass gear ring and cooldown sweep. */
export const Portrait: Component<{
    enemy: EnemyView;
    size: number;
    warnBefore?: number;
    countSize?: number;
    showFlash?: boolean;
}> = (props) => {
    const down = () => props.enemy.remaining > 0;
    const frac = () =>
        down() ? props.enemy.remaining / Math.max(1, props.enemy.cooldown) : 0;
    const warn = () =>
        down() && props.enemy.remaining <= (props.warnBefore ?? 30);
    const label = () => {
        const r = props.enemy.remaining;
        return r >= 60 ? formatClock(r) : String(Math.ceil(r));
    };
    return (
        <div
            class="hx-portrait shrink-0"
            data-ready={!down() && props.enemy.hasFlash}
            data-warn={warn()}
            style={{ width: `${props.size}px`, height: `${props.size}px` }}
        >
            <img
                src={championIconUrl(props.enemy.championId)}
                alt={props.enemy.championName}
                style={{
                    filter: down()
                        ? "grayscale(0.85) brightness(0.55)"
                        : "none",
                }}
                draggable={false}
            />
            <Show when={down()}>
                <div
                    class="hx-sweep"
                    style={{
                        background: `conic-gradient(rgba(13,11,16,0.7) ${frac() * 360}deg, transparent 0)`,
                    }}
                />
                <div
                    class="hx-count"
                    style={{
                        "font-size": `${props.countSize ?? props.size * 0.3}px`,
                    }}
                >
                    {label()}
                </div>
            </Show>
            <Show when={props.showFlash !== false && props.enemy.hasFlash}>
                <img
                    src={flashIconUrl()}
                    alt="閃現"
                    class="absolute"
                    style={{
                        width: `${props.size * 0.34}px`,
                        height: `${props.size * 0.34}px`,
                        right: "-4%",
                        bottom: "-4%",
                        border: "2px solid #16131b",
                        "border-radius": "3px",
                        filter: down()
                            ? "grayscale(1) brightness(0.6)"
                            : "none",
                    }}
                    draggable={false}
                />
            </Show>
        </div>
    );
};

/* ── original decorative artwork ───────────────────────────────────────── */

/** A cog outline: n teeth, outer radius R, inner radius r. */
export function gearPath(
    cx: number,
    cy: number,
    R: number,
    r: number,
    n: number,
) {
    const pts: string[] = [];
    for (let i = 0; i < n; i++) {
        const a = (i / n) * Math.PI * 2;
        const w = (Math.PI * 2) / n;
        const p = (ang: number, rad: number) =>
            `${(cx + Math.cos(ang) * rad).toFixed(2)} ${(cy + Math.sin(ang) * rad).toFixed(2)}`;
        pts.push(
            p(a, r),
            p(a + w * 0.12, R),
            p(a + w * 0.42, R),
            p(a + w * 0.54, r),
        );
    }
    return `M${pts.join("L")}Z`;
}

export const Gear: Component<{
    class?: string;
    teeth?: number;
    color?: string;
    hole?: boolean;
}> = (props) => (
    <svg viewBox="0 0 100 100" class={props.class} aria-hidden="true">
        <path
            d={gearPath(50, 50, 48, 41, props.teeth ?? 18)}
            fill="none"
            stroke={props.color ?? "currentColor"}
            stroke-width="2.4"
            stroke-linejoin="round"
        />
        <circle
            cx="50"
            cy="50"
            r="31"
            fill="none"
            stroke={props.color ?? "currentColor"}
            stroke-width="1.4"
        />
        <Show when={props.hole !== false}>
            <circle
                cx="50"
                cy="50"
                r="10"
                fill="none"
                stroke={props.color ?? "currentColor"}
                stroke-width="2.4"
            />
            <For each={[0, 60, 120, 180, 240, 300]}>
                {(d) => (
                    <line
                        x1="50"
                        y1="50"
                        x2={50 + Math.cos((d * Math.PI) / 180) * 31}
                        y2={50 + Math.sin((d * Math.PI) / 180) * 31}
                        stroke={props.color ?? "currentColor"}
                        stroke-width="1.4"
                    />
                )}
            </For>
        </Show>
    </svg>
);

/** App mark: a spray-painted sticker with a lightning bolt. */
export const Logo: Component<{ class?: string }> = (props) => (
    <svg viewBox="0 0 64 64" class={props.class} aria-hidden="true">
        <path
            d="M8 14 50 6l8 40-40 12z"
            fill="#ff2d95"
            stroke="#0b0614"
            stroke-width="3"
            stroke-linejoin="round"
        />
        <path
            d="M36 12 21 35h10l-5 17 18-25H33z"
            fill="#1ee3ff"
            stroke="#0b0614"
            stroke-width="2.6"
            stroke-linejoin="round"
        />
        <path
            d="M52 50l6 2M56 44l5-1M48 56l2 5"
            stroke="#e8ff3a"
            stroke-width="2.6"
            stroke-linecap="round"
        />
    </svg>
);

/** Chalk / spray doodles for the wall behind everything (original drawings). */
export const Graffiti: Component<{ class?: string; style?: JSX.CSSProperties }> = (
    props,
) => (
    <svg
        viewBox="0 0 1200 760"
        preserveAspectRatio="xMidYMid slice"
        class={props.class}
        style={props.style}
        aria-hidden="true"
    >
        <defs>
            <filter id="chalk" x="-5%" y="-5%" width="110%" height="110%">
                <feTurbulence type="fractalNoise" baseFrequency="0.9" numOctaves="2" seed="3" />
                <feDisplacementMap in="SourceGraphic" scale="3.2" />
            </filter>
        </defs>
        <g
            fill="none"
            stroke-linecap="round"
            stroke-linejoin="round"
            filter="url(#chalk)"
        >
            {/* spiral */}
            <path
                stroke="#ff2d95"
                stroke-width="5"
                opacity="0.33"
                d="M1080 120c-20 0-34 14-32 32 2 24 30 34 50 22 28-16 24-58-6-70-40-16-82 14-80 56 2 50 58 74 100 52"
            />
            {/* stars */}
            <path
                stroke="#8f7bb0"
                stroke-width="4"
                opacity="0.33"
                d="M150 610l14 30 32 4-24 22 8 32-30-16-30 16 8-32-24-22 32-4z"
            />
            <path stroke="#8f7bb0" stroke-width="3.5" opacity="0.30" d="M960 640l6 14 15 2-11 10 3 15-13-8-14 8 4-15-11-10 15-2z" />
            {/* crosses */}
            <path stroke="#ff2d95" stroke-width="5" opacity="0.30" d="M70 140l36 36M106 140l-36 36" />
            <path stroke="#8f7bb0" stroke-width="4" opacity="0.27" d="M1130 420l26 26M1156 420l-26 26" />
            {/* zig-zag + arrow */}
            <path
                stroke="#8f7bb0"
                stroke-width="4"
                opacity="0.27"
                d="M820 60l20 22 18-22 20 22 18-22 20 22"
            />
            <path
                stroke="#8f7bb0"
                stroke-width="4"
                opacity="0.27"
                d="M40 380c40-30 90-36 140-20M168 344l14 18-20 12"
            />
            {/* burst lines */}
            <path
                stroke="#8f7bb0"
                stroke-width="3.5"
                opacity="0.24"
                d="M600 700l-10-36M630 700l6-34M660 712l22-26M570 712l-24-24"
            />
            {/* little heart with an X */}
            <path stroke="#ff2d95" stroke-width="4" opacity="0.27" d="M1010 520c-14-22-48-10-36 16l36 34 36-34c12-26-22-38-36-16z" />
        </g>
        <g font-family="Permanent Marker, cursive" opacity="0.07">
            <text x="880" y="300" font-size="64" fill="#ff2d95" transform="rotate(-9 880 300)">
                BOOM!
            </text>
            <text x="90" y="520" font-size="46" fill="#8f7bb0" transform="rotate(7 90 520)">
                GG EZ?
            </text>
        </g>
    </svg>
);

/** Rough paint stroke (filled) – used for big background streaks. */
export const PaintStroke: Component<{
    class?: string;
    color: string;
    id: string;
    d?: string;
    style?: JSX.CSSProperties;
}> = (props) => (
    <svg
        viewBox="0 0 600 200"
        class={props.class}
        style={props.style}
        preserveAspectRatio="none"
        aria-hidden="true"
    >
        <defs>
            <filter id={props.id} x="-10%" y="-30%" width="120%" height="160%">
                <feTurbulence
                    type="fractalNoise"
                    baseFrequency="0.035 0.6"
                    numOctaves="3"
                    seed="7"
                />
                <feDisplacementMap in="SourceGraphic" scale="26" />
            </filter>
        </defs>
        <path
            filter={`url(#${props.id})`}
            fill={props.color}
            d={
                props.d ??
                "M20 110C90 60 200 52 320 48s210-6 262 10c-6 20 4 36-8 52 8 18-2 30 2 44-70 14-180 10-290 16-110 6-200 10-266-6 10-16 0-30 8-46-8-12 0-20-8-18z"
            }
        />
    </svg>
);

/** Champion art from Riot Data Dragon; hides itself when offline. */
export const ChampArt: Component<{
    id: string;
    skin?: number;
    kind?: "loading" | "splash";
    class?: string;
    style?: JSX.CSSProperties;
}> = (props) => {
    const [failed, setFailed] = createSignal(false);
    return (
        <Show when={!failed()}>
            <img
                src={
                    props.kind === "splash"
                        ? championSplashUrl(props.id, props.skin)
                        : championLoadingUrl(props.id, props.skin)
                }
                alt=""
                aria-hidden="true"
                draggable={false}
                class={props.class}
                style={props.style}
                onError={() => setFailed(true)}
            />
        </Show>
    );
};

/** Three tilted champion cards, like posters pasted on a wall. */
export const ArtCollage: Component<{
    art: (readonly [string, number])[];
    class?: string;
}> = (props) => (
    <div class={`relative ${props.class ?? ""}`} aria-hidden="true">
        <PaintStroke
            id={`col-${props.art[0][0]}`}
            color="#ff2d95"
            class="absolute left-[-6%] top-[38%] w-[112%] h-[26%]"
            style={{ transform: "rotate(-8deg)", opacity: 0.85 }}
        />
        <PaintStroke
            id={`col2-${props.art[0][0]}`}
            color="#1ee3ff"
            class="absolute left-[10%] top-[66%] w-[90%] h-[14%]"
            style={{ transform: "rotate(5deg)", opacity: 0.7 }}
        />
        <For each={props.art}>
            {(a, i) => (
                <div
                    class="absolute top-[4%] h-[86%] aspect-[308/560] bg-[#0b0614] p-[4px] shadow-[6px_6px_0_#0b0614]"
                    style={{
                        left: `${[8, 35, 62][i()]}%`,
                        transform: `rotate(${[-7, 2, 8][i()]}deg) translateY(${[6, -2, 10][i()]}%)`,
                        "z-index": [1, 3, 2][i()],
                        outline: `2px solid ${["#ff2d95", "#1ee3ff", "#f7f0ff"][i()]}`,
                    }}
                >
                    <div class="w-full h-full overflow-hidden">
                        <ChampArt
                            id={a[0]}
                            skin={a[1]}
                            class="w-full h-full object-cover"
                        />
                    </div>
                </div>
            )}
        </For>
    </div>
);
