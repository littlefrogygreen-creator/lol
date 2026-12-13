import {
    Component,
    For,
    JSX,
    Show,
    createEffect,
    createSignal,
    onCleanup,
    onMount,
} from "solid-js";
import toast from "solid-toast";
import App from "../App";
import { api, onEvent, PHASE_LABEL } from "./api";
import { AramPage } from "./AramPage";
import { ARCANE, loadDDragon } from "./ddragon";
import { FlashPage } from "./FlashPage";
import { Onboarding } from "./Onboarding";
import { RunesPage } from "./RunesPage";
import { ScoutPage } from "./ScoutPage";
import { SettingsPage } from "./SettingsPage";
import { helper } from "./store";
import { ChampArt, Graffiti, Toggle } from "./ui";
import { MapPage } from "./MapPage";
import { UpdateBanner } from "./UpdateBanner";
import { initUpdates } from "./update";

export type Tab =
    | "draft"
    | "runes"
    | "scout"
    | "flash"
    | "map"
    | "aram"
    | "settings";

const TABS: { id: Tab; label: string }[] = [
    { id: "draft", label: "選角" },
    { id: "runes", label: "符文" },
    { id: "scout", label: "對手" },
    { id: "flash", label: "閃現" },
    { id: "map", label: "地圖" },
    { id: "aram", label: "大亂鬥" },
    { id: "settings", label: "設定" },
];

/** Slow colour glows and faint chalk doodles on the wall behind everything. */
const Decor: Component = () => (
    <div
        class="pointer-events-none absolute inset-0 overflow-hidden"
        aria-hidden="true"
    >
        <div
            class="hx-glow"
            style={{
                width: "46vw",
                height: "46vw",
                right: "-12vw",
                top: "-20vw",
                background: "#ff2d95",
            }}
        />
        <div
            class="hx-glow"
            style={{
                width: "38vw",
                height: "38vw",
                left: "-14vw",
                bottom: "-18vw",
                background: "#5b3fa8",
                "animation-delay": "-13s",
            }}
        />
        <Graffiti class="absolute inset-0 w-full h-full" />
    </div>
);

/** Tab bar with a capsule that slides to the active tab. */
const TabBar: Component<{ tab: Tab; onTab: (t: Tab) => void; live: (t: Tab) => boolean }> = (
    props,
) => {
    const refs: Record<string, HTMLButtonElement> = {};
    const [ink, setInk] = createSignal({ left: 0, width: 0 });
    const measure = () => {
        const el = refs[props.tab];
        if (el) setInk({ left: el.offsetLeft, width: el.offsetWidth });
    };
    createEffect(() => {
        props.tab;
        measure();
    });
    onMount(() => {
        // fonts load late and change the widths
        document.fonts?.ready.then(measure);
        const ro = new ResizeObserver(measure);
        Object.values(refs).forEach((r) => ro.observe(r));
        onCleanup(() => ro.disconnect());
    });
    return (
        <nav class="hx-tabs shrink-0">
            <span
                class="hx-tab-ink"
                style={{ left: `${ink().left}px`, width: `${ink().width}px` }}
            />
            <For each={TABS}>
                {(t) => (
                    <button
                        ref={(el) => (refs[t.id] = el)}
                        class="hx-tab"
                        data-active={props.tab === t.id}
                        onClick={() => props.onTab(t.id)}
                    >
                        {t.label}
                        <Show when={props.live(t.id)}>
                            <span class="hx-dot" data-on="true" />
                        </Show>
                    </button>
                )}
            </For>
        </nav>
    );
};

export const Shell: Component = () => {
    const [tab, setTab] = createSignal<Tab>("draft");
    const [guide, setGuide] = createSignal(false);
    const status = () => helper.state()?.status;
    const snap = () => helper.state()?.snapshot;

    onMount(async () => {
        loadDDragon();
        initUpdates();
        await helper.loadConfig();
        helper.startPolling(500);
        const subs = await Promise.all([
            onEvent<string>("helper:phase", (phase) => {
                if (!helper.config.autoSwitchTab) return;
                if (phase === "ChampSelect") setTab("draft");
            }),
            onEvent<string>("helper:game", () => {
                if (helper.config.autoSwitchTab) setTab("flash");
            }),
            onEvent<number>("helper:accepted", () =>
                toast.success("已自動接受對戰", { duration: 3000 }),
            ),
            onEvent<string>("helper:copied", (t) =>
                toast.success(`已複製：${t}`, { duration: 3000 }),
            ),
            onEvent<{ enemyIndex: number }>("helper:detected", (p) => {
                helper.poll(); // show the new timer now, not at the next poll
                const e = snap()?.enemies[p.enemyIndex];
                if (e)
                    toast(`偵測到 ${e.championName} 交了閃現`, {
                        duration: 4000,
                    });
            }),
        ]);
        onCleanup(() => subs.forEach((u) => u()));
        // In the web preview, ?tab=flash etc. opens a page directly.
        const t = new URLSearchParams(location.search).get("tab") as Tab | null;
        if (t && TABS.some((x) => x.id === t)) setTab(t);
    });

    const phaseLabel = () => {
        const s = status();
        if (!s) return "啟動中…";
        if (!s.lcuConnected) return "等待英雄聯盟客戶端";
        return PHASE_LABEL[s.phase] ?? (s.phase || "已連線");
    };

    const showGuide = () =>
        guide() || (helper.configLoaded() && !helper.config.onboarded);

    return (
        <div
            class="flex flex-col hx-app-bg relative overflow-hidden"
            style={{ height: "calc(var(--vh, 1vh) * 100)" }}
        >
            <Decor />
            <header class="relative flex items-center gap-4 px-6 pt-4 pb-3">
                <TabBar
                    tab={tab()}
                    onTab={setTab}
                    live={(t) =>
                        (t === "flash" &&
                            (snap()?.phase === "live" ||
                                snap()?.phase === "loading")) ||
                        (t === "draft" && status()?.phase === "ChampSelect") ||
                        (t === "map" && snap()?.phase === "live")
                    }
                />
                <div class="flex-1" />
                <div class="flex items-center gap-2 shrink-0">
                    <span class="hx-chip" title={status()?.lcuError ?? ""}>
                        <span
                            class="hx-dot"
                            data-on={!!status()?.lcuConnected}
                            data-warn={status()?.phase === "ReadyCheck"}
                        />
                        {phaseLabel()}
                    </span>
                    <span class="hx-chip gap-2.5!">
                        自動接受
                        <Toggle
                            label="自動接受"
                            value={helper.config.autoAccept}
                            onChange={(v) =>
                                helper.updateConfig((c) => (c.autoAccept = v))
                            }
                        />
                    </span>
                    <button
                        class="hx-btn hx-btn-ghost hx-btn-round text-[18px]!"
                        onClick={() => setGuide(true)}
                        title="使用說明"
                    >
                        <span>?</span>
                    </button>
                </div>
            </header>
            <ReadyCheckBanner />
            <UpdateBanner />
            <main class="flex-1 min-h-0 relative">
                <TabPane visible={tab() === "draft"}>
                    <div class="absolute inset-0 px-5 pb-5 pt-1">
                        <div class="hx-dark h-full overflow-hidden relative">
                            <App />
                        </div>
                    </div>
                </TabPane>
                <TabPane visible={tab() === "runes"}>
                    <RunesPage active={tab() === "runes"} />
                </TabPane>
                <TabPane visible={tab() === "scout"}>
                    <ScoutPage active={tab() === "scout"} />
                </TabPane>
                <TabPane visible={tab() === "flash"}>
                    <FlashPage goSettings={() => setTab("settings")} />
                </TabPane>
                <TabPane visible={tab() === "map"}>
                    <MapPage />
                </TabPane>
                <TabPane visible={tab() === "aram"}>
                    <AramPage />
                </TabPane>
                <TabPane visible={tab() === "settings"}>
                    <SettingsPage openGuide={() => setGuide(true)} />
                </TabPane>
            </main>
            <Show when={api.isMock}>
                <div class="absolute left-3 bottom-2 hx-tag opacity-70 pointer-events-none">
                    網頁預覽 · 模擬資料
                </div>
            </Show>
            <Show when={showGuide()}>
                <Onboarding
                    onDone={() => {
                        setGuide(false);
                        if (!helper.config.onboarded)
                            helper.updateConfig((c) => (c.onboarded = true));
                    }}
                />
            </Show>
        </div>
    );
};

/** Shown while the client is asking "Accept match?". */
const ReadyCheckBanner: Component = () => {
    const s = () => helper.state()?.status;
    const auto = () => helper.config.autoAccept && !s()?.acceptSkipped;
    return (
        <Show when={s()?.phase === "ReadyCheck"}>
            <div class="relative mx-5 mb-3 hx-dark hx-pop flex items-center gap-5 px-6 py-3.5 overflow-hidden [&>:not(img)]:relative">
                <ChampArt
                    id={ARCANE.jinx[0]}
                    skin={ARCANE.jinx[1]}
                    kind="splash"
                    class="absolute right-0 top-0 h-full w-[55%] object-cover object-[50%_22%] opacity-45 [mask-image:linear-gradient(90deg,transparent,#000_60%)]"
                />
                <span
                    class="hx-tc text-[26px] text-white hx-paint px-3"
                    style={{ "--paint": "var(--pink)" }}
                >
                    找到對戰！
                </span>
                <div class="flex flex-col">
                    <Show
                        when={auto()}
                        fallback={
                            <span class="hx-tc text-lg">
                                {s()?.acceptSkipped
                                    ? "這場不自動接受"
                                    : "自動接受已關閉"}
                                ，請到客戶端自己按「接受」。
                            </span>
                        }
                    >
                        <span class="hx-tc text-lg">
                            <span class="hx-title text-3xl text-hex tabular-nums mr-1">
                                {Math.max(
                                    0,
                                    Math.ceil(s()?.acceptPendingSecs ?? 0),
                                )}
                            </span>
                            秒後自動接受
                        </span>
                    </Show>
                </div>
                <div class="flex-1" />
                <Show
                    when={helper.config.autoAccept}
                    fallback={
                        <button
                            class="hx-btn hx-btn-paper"
                            onClick={() =>
                                helper.updateConfig(
                                    (c) => (c.autoAccept = true),
                                )
                            }
                        >
                            開啟自動接受
                        </button>
                    }
                >
                    <Show
                        when={!s()?.acceptSkipped}
                        fallback={
                            <button
                                class="hx-btn hx-btn-paper"
                                onClick={() =>
                                    api.skipAccept(false).then(helper.poll)
                                }
                            >
                                還是幫我接受
                            </button>
                        }
                    >
                        <button
                            class="hx-btn hx-btn-red"
                            onClick={() =>
                                api.skipAccept(true).then(helper.poll)
                            }
                        >
                            這場不要自動接受
                        </button>
                    </Show>
                </Show>
            </div>
        </Show>
    );
};

/** Keeps pages mounted (DraftGap keeps syncing with champ select in the background). */
const TabPane: Component<{ visible: boolean; children: JSX.Element }> = (
    props,
) => (
    <div
        class="absolute inset-0 hx-pane-enter"
        style={{ display: props.visible ? "block" : "none" }}
    >
        {props.children}
    </div>
);
