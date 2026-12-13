import {
    Component,
    For,
    JSX,
    Match,
    Show,
    Switch,
    createSignal,
} from "solid-js";
import { Readiness } from "./FlashPage";
import {
    chooseOverlayPosition,
    PlacementPreview,
    POSITION_OPTIONS,
} from "./Overlay";
import { helper } from "./store";
import { ChampArt, Logo, PaintStroke, Seg, Toggle } from "./ui";
import { ARCANE } from "./ddragon";

const STEPS = ["歡迎", "檢查", "計時位置", "完成"];

/** First-run guide: four short steps, everything already has sane defaults. */
export const Onboarding: Component<{ onDone: () => void }> = (props) => {
    const initial = Number(
        new URLSearchParams(location.search).get("step") ?? 0,
    );
    const [step, setStep] = createSignal(
        Math.min(Math.max(initial, 0), STEPS.length - 1),
    );
    const next = () =>
        step() < STEPS.length - 1 ? setStep(step() + 1) : props.onDone();
    const back = () => setStep(Math.max(0, step() - 1));

    return (
        <div class="fixed inset-0 z-50 bg-night/80 backdrop-blur-[3px] flex items-center justify-center p-8">
            <div class="hx-panel hx-pop w-full max-w-[920px] min-h-[540px] flex flex-col overflow-hidden">
                <div class="relative px-8 pt-6 pb-3 flex items-center gap-4">
                    <Logo class="w-9 h-9" />
                    <div class="hx-title text-[18px] tracking-[0.16em]">
                        LOL HELPER
                    </div>
                    <div class="flex-1" />
                    <div class="flex items-center gap-2">
                        <For each={STEPS}>
                            {(name, i) => (
                                <button
                                    class="flex items-center gap-2"
                                    onClick={() => setStep(i())}
                                >
                                    <span
                                        class="w-3 h-3 rotate-45 border-[1.5px] border-ink-soft transition-colors"
                                        classList={{
                                            "bg-vi": i() === step(),
                                            "bg-hex": i() < step(),
                                            "bg-paper-2": i() > step(),
                                        }}
                                    />
                                    <span
                                        class="hx-tc text-[13px]"
                                        classList={{
                                            "text-ink": i() === step(),
                                            "text-ink-soft/60": i() !== step(),
                                        }}
                                    >
                                        {name}
                                    </span>
                                    <Show when={i() < STEPS.length - 1}>
                                        <span class="w-5 h-px bg-ink/30" />
                                    </Show>
                                </button>
                            )}
                        </For>
                    </div>
                </div>

                <div class="flex-1 px-8 py-4 relative">
                    <Switch>
                        <Match when={step() === 0}>
                            <Welcome />
                        </Match>
                        <Match when={step() === 1}>
                            <div class="grid grid-cols-[1fr_200px] gap-8 items-start">
                                <div>
                                    <StepTitle title="先幫你檢查一下" />
                                    <div class="mt-3">
                                        <Readiness />
                                    </div>
                                </div>
                                <ArtCard art={ARCANE.caitlyn} />
                            </div>
                        </Match>
                        <Match when={step() === 2}>
                            <OverlayStep />
                        </Match>
                        <Match when={step() === 3}>
                            <DoneStep />
                        </Match>
                    </Switch>
                </div>

                <div class="px-8 py-5 flex items-center gap-3 border-t border-ink/15">
                    <Show
                        when={step() > 0}
                        fallback={
                            <button class="hx-link" onClick={props.onDone}>
                                略過
                            </button>
                        }
                    >
                        <button class="hx-btn hx-btn-ghost" onClick={back}>
                            上一步
                        </button>
                    </Show>
                    <div class="flex-1" />
                    <button class="hx-btn hx-btn-lg" onClick={next}>
                        {step() === 0
                            ? "開始"
                            : step() === STEPS.length - 1
                              ? "開始使用"
                              : "下一步"}
                    </button>
                </div>
            </div>
        </div>
    );
};

const StepTitle: Component<{ title: string; children?: JSX.Element }> = (
    props,
) => (
    <div>
        <h2 class="hx-tc text-[32px] leading-tight">{props.title}</h2>
        <Show when={props.children}>
            <p class="hx-body text-[14.5px] mt-1.5">{props.children}</p>
        </Show>
    </div>
);

/** A single framed, slightly tilted champion card. */
const ArtCard: Component<{ art: readonly [string, number]; tilt?: number }> = (props) => (
    <div
        class="w-full aspect-[308/560] bg-night border-[1.5px] border-night p-[3px] shadow-[0_14px_24px_-12px_rgba(27,24,32,0.7)]"
        style={{ transform: `rotate(${props.tilt ?? 3}deg)` }}
        aria-hidden="true"
    >
        <div class="w-full h-full border border-brass-light/70 overflow-hidden bg-ink-2">
            <ChampArt id={props.art[0]} skin={props.art[1]} class="w-full h-full object-cover" />
        </div>
    </div>
);

const Welcome: Component = () => {
    const features: [string, string, readonly [string, number], string][] = [
        ["選角 · 符文", "選角同步、三種符文推薦", ARCANE.caitlyn, "#1ee3ff"],
        ["對手", "開局自動查五位對手", ARCANE.vi, "#ff2d95"],
        ["閃現", "秒數直接顯示在遊戲上", ARCANE.ekko, "#ff2d95"],
        ["大亂鬥", "增幅卡 S～D 排名", ARCANE.jinx, "#1ee3ff"],
    ];
    return (
        <div class="relative">
            <PaintStroke
                id="ob-vi"
                color="#ff2d95"
                class="absolute -left-14 -top-1 pointer-events-none"
                style={{
                    width: "440px",
                    height: "86px",
                    opacity: 0.9,
                    transform: "rotate(-3deg)",
                }}
            />
            <h1 class="relative hx-tc text-[44px] leading-tight pt-2">
                歡迎使用 LoL Helper
            </h1>
            <div class="grid grid-cols-4 gap-4 mt-8">
                <For each={features}>
                    {([t, d, id, color], i) => (
                        <div
                            class="relative h-[250px] overflow-hidden border-[1.5px] border-night bg-night hx-pop"
                            style={{ "animation-delay": `${i() * 90}ms` }}
                        >
                            <ChampArt
                                id={id[0]}
                                skin={id[1]}
                                kind="splash"
                                class="absolute inset-0 w-full h-full object-cover object-[50%_25%]"
                            />
                            <div class="absolute inset-0 bg-gradient-to-t from-night via-night/40 to-transparent" />
                            <div class="absolute left-0 right-0 bottom-0 p-4">
                                <div class="hx-tc text-[22px] text-ink">
                                    {t}
                                </div>
                                <div class="font-body text-[13px] text-ink-2 mt-1">
                                    {d}
                                </div>
                            </div>
                            <div
                                class="absolute left-0 bottom-0 h-1 w-full"
                                style={{ background: color }}
                            />
                        </div>
                    )}
                </For>
            </div>
        </div>
    );
};

const OverlayStep: Component = () => {
    const c = helper.config;
    const set = helper.updateConfig;
    return (
        <div class="grid grid-cols-[1fr_440px] gap-8 items-start">
            <div>
                <StepTitle title="計時要放哪裡？">
                    不會擋到操作，滑鼠點下去還是給遊戲。
                </StepTitle>
                <div class="mt-6 flex flex-col gap-5">
                    <div class="flex items-center gap-4">
                        <span class="hx-tc w-20">位置</span>
                        <Seg
                            value={
                                c.overlay.position === "custom"
                                    ? "left"
                                    : c.overlay.position
                            }
                            onChange={chooseOverlayPosition}
                            options={POSITION_OPTIONS}
                        />
                    </div>
                    <div class="flex items-center gap-4">
                        <span class="hx-tc w-20">樣式</span>
                        <Seg
                            value={c.overlay.style}
                            onChange={(v) => set((x) => (x.overlay.style = v))}
                            options={[
                                { value: "list", label: "名字＋秒數" },
                                { value: "icons", label: "只有頭像" },
                            ]}
                        />
                    </div>
                    <div class="flex items-center gap-4">
                        <span class="hx-tc w-20">語音提醒</span>
                        <Toggle
                            value={c.voice.enabled}
                            onChange={(v) => set((x) => (x.voice.enabled = v))}
                        />
                    </div>
                </div>
            </div>
            <PlacementPreview width={440} />
        </div>
    );
};

const DoneStep: Component = () => {
    const rows: [JSX.Element, string][] = [
        [
            <span class="hx-tc">照平常玩就好</span>,
            "排隊、選角、載入、計時都會自動進行",
        ],
        [
            <span class="hx-tc inline-flex items-center gap-1.5">
                按住 <span class="hx-kbd">Tab</span> → 點敵方閃現
            </span>,
            "你或隊友點了，就會自動開始計時",
        ],
        [<span class="hx-tc">快好時</span>, "語音會提醒你"],
    ];
    return (
        <div class="grid grid-cols-[1fr_200px] gap-8 items-start">
            <div>
                <StepTitle title="好了！" />
                <div class="mt-5 flex flex-col">
                    <For each={rows}>
                        {([k, d]) => (
                            <div class="flex items-center gap-5 py-3.5 border-b border-dashed border-ink/20 last:border-b-0">
                                <div class="w-[240px] shrink-0 text-[16px]">
                                    {k}
                                </div>
                                <div class="hx-body text-[14px]">{d}</div>
                            </div>
                        )}
                    </For>
                </div>
            </div>
            <ArtCard art={ARCANE.ekko} tilt={-3} />
        </div>
    );
};
