import { Component, JSX, Show } from "solid-js";
import { api } from "./api";
import { helper } from "./store";
import { Toggle } from "./ui";

/* Start-up checklist shown in the first-run guide. */

type CheckState = "ok" | "warn" | "bad" | "wait";

/** One status line; the explanation only shows when something needs attention. */
const Check: Component<{
    state: CheckState;
    title: string;
    children?: JSX.Element;
    right?: JSX.Element;
}> = (props) => (
    <div class="hx-check items-center!">
        <div class="hx-check-mark" data-state={props.state}>
            <span>
                {props.state === "ok"
                    ? "✓"
                    : props.state === "wait"
                      ? "…"
                      : "!"}
            </span>
        </div>
        <div class="flex-1 min-w-0">
            <div class="hx-tc text-[15.5px]">{props.title}</div>
            <Show when={props.state !== "ok" && props.children}>
                <div class="hx-body text-[13px] leading-snug">
                    {props.children}
                </div>
            </Show>
        </div>
        <div class="shrink-0">{props.right}</div>
    </div>
);

export const Readiness: Component = () => {
    const status = () => helper.state()?.status;
    const c = helper.config;
    const set = helper.updateConfig;
    return (
        <div>
            <Check
                state={status()?.lcuConnected ? "ok" : "wait"}
                title={
                    status()?.lcuConnected
                        ? "英雄聯盟客戶端已連線"
                        : "等待英雄聯盟客戶端"
                }
            >
                打開客戶端就會自動連上。
            </Check>
            <Check
                state={c.autoAccept ? "ok" : "warn"}
                title="自動接受對戰"
                right={
                    <Toggle
                        value={c.autoAccept}
                        onChange={(v) => set((x) => (x.autoAccept = v))}
                    />
                }
            />
            <Check
                state={c.overlay.enabled ? "ok" : "warn"}
                title="遊戲畫面上顯示水晶／巴龍／遠古龍計時"
                right={
                    <Toggle
                        value={c.overlay.enabled}
                        onChange={(v) => set((x) => (x.overlay.enabled = v))}
                    />
                }
            />
            <Check
                state={c.voice.enabled ? "ok" : "warn"}
                title="語音提醒"
                right={
                    <div class="flex items-center gap-3">
                        <button
                            class="hx-link"
                            onClick={() =>
                                api.testVoice("已自動接受對戰")
                            }
                        >
                            試聽
                        </button>
                        <Toggle
                            value={c.voice.enabled}
                            onChange={(v) => set((x) => (x.voice.enabled = v))}
                        />
                    </div>
                }
            />
        </div>
    );
};
