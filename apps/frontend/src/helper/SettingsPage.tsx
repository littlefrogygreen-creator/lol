import { ARCANE } from "./ddragon";
import { Component, Show } from "solid-js";
import { api } from "./api";
import {
    chooseOverlayPosition,
    PlacementPreview,
    POSITION_OPTIONS,
} from "./Overlay";
import { helper } from "./store";
import { checkNow, installNow, progressLabel, updates } from "./update";
import {
    Advanced,
    ChampArt,
    HotkeyInput,
    Panel,
    Range,
    Row,
    Seg,
    Toggle,
} from "./ui";


function updateDesc() {
    const i = updates.info();
    if (updates.error()) return updates.error();
    if (!i) return "";
    if (!i.repo) return "開發版本，不會自動更新。";
    if (i.available) return `新版本 v${i.latest?.version} 可以更新。`;
    if (i.error) return i.error;
    return "已是最新版本。程式每 6 小時自動檢查一次，選角數據每次開啟都會更新。";
}

export const SettingsPage: Component<{ openGuide: () => void }> = (props) => {
    const c = helper.config;
    const set = helper.updateConfig;
    const status = () => helper.state()?.status;

    return (
        <div class="h-full overflow-y-auto hx-scroll px-6 pb-8 pt-2">
            <div class="flex items-center gap-4 mb-5 max-w-[1400px] mx-auto pt-3">
                <h1 class="hx-tc text-[40px] leading-none">設定</h1>
                <span class="hx-body text-[14px] mt-2">改了會自動儲存</span>
                <div class="flex-1" />
                <button class="hx-btn hx-btn-ghost" onClick={props.openGuide}>
                    使用說明
                </button>
            </div>

            <div class="grid grid-cols-2 gap-6 max-w-[1400px] mx-auto items-start">
                <div class="flex flex-col gap-6">
                    <Panel title="遊戲畫面上的計時">
                        <Row label="顯示">
                            <Toggle
                                value={c.overlay.enabled}
                                onChange={(v) =>
                                    set((x) => (x.overlay.enabled = v))
                                }
                            />
                        </Row>
                        <Row label="位置">
                            <Seg
                                value={
                                    c.overlay.position === "custom"
                                        ? ("custom" as const)
                                        : c.overlay.position
                                }
                                onChange={chooseOverlayPosition}
                                options={[
                                    ...POSITION_OPTIONS,
                                    ...(c.overlay.position === "custom"
                                        ? [
                                              {
                                                  value: "custom" as const,
                                                  label: "自訂",
                                              },
                                          ]
                                        : []),
                                ]}
                            />
                        </Row>
                        <Row label="大小">
                            <Range
                                value={c.overlay.scale}
                                min={0.6}
                                max={1.8}
                                step={0.1}
                                format={(v) => `${Math.round(v * 100)}%`}
                                onChange={(v) =>
                                    set((x) => (x.overlay.scale = v))
                                }
                            />
                        </Row>
                        <div class="flex justify-center pt-3">
                            <PlacementPreview width={520} />
                        </div>
                        <Advanced>
                            <Row
                                label="拖曳到其他位置"
                                desc="遊戲中拖好後，回來按「完成」。"
                            >
                                <button
                                    class="hx-btn hx-btn-ghost hx-btn-sm"
                                    onClick={() =>
                                        api
                                            .setOverlayEdit(
                                                !status()?.overlayEdit,
                                            )
                                            .then(helper.poll)
                                    }
                                >
                                    {status()?.overlayEdit
                                        ? "完成"
                                        : "開始拖曳"}
                                </button>
                            </Row>
                            <Row label="透明度">
                                <Range
                                    value={c.overlay.opacity}
                                    min={0.3}
                                    max={1}
                                    step={0.05}
                                    format={(v) => `${Math.round(v * 100)}%`}
                                    onChange={(v) =>
                                        set((x) => (x.overlay.opacity = v))
                                    }
                                />
                            </Row>
                            <Row label="切出遊戲時隱藏">
                                <Toggle
                                    value={c.overlay.hideWhenUnfocused}
                                    onChange={(v) =>
                                        set(
                                            (x) =>
                                                (x.overlay.hideWhenUnfocused =
                                                    v),
                                        )
                                    }
                                />
                            </Row>
                        </Advanced>
                    </Panel>

                    <Panel title="語音提醒">
                        <Row label="語音提醒">
                            <Toggle
                                value={c.voice.enabled}
                                onChange={(v) =>
                                    set((x) => (x.voice.enabled = v))
                                }
                            />
                        </Row>
                        <Row label="音量">
                            <Range
                                value={c.voice.volume}
                                min={0}
                                max={1}
                                step={0.05}
                                format={(v) => `${Math.round(v * 100)}%`}
                                onChange={(v) =>
                                    set((x) => (x.voice.volume = v))
                                }
                            />
                            <button
                                class="hx-btn hx-btn-ghost hx-btn-sm"
                                onClick={() =>
                                    api.testVoice("犽宿 閃現 30 秒後回來")
                                }
                            >
                                試聽
                            </button>
                        </Row>
                        <Advanced>
                            <Row label="自動接受時播報">
                                <Toggle
                                    value={c.voice.announceAccept}
                                    onChange={(v) =>
                                        set((x) => (x.voice.announceAccept = v))
                                    }
                                />
                            </Row>
                        </Advanced>
                    </Panel>
                </div>

                <div class="flex flex-col gap-6">
                    <div class="relative h-[150px] -mb-2 overflow-hidden border-[1.5px] border-night">
                        <ChampArt
                            id={ARCANE.heimer[0]}
                            skin={ARCANE.heimer[1]}
                            kind="splash"
                            class="absolute inset-0 w-full h-full object-cover object-[50%_28%]"
                        />
                        <div class="absolute inset-0 bg-gradient-to-r from-night/85 via-night/30 to-transparent" />
                        <div class="absolute left-5 top-1/2 -translate-y-1/2 hx-tc text-ink text-[22px] leading-snug">
                            預設已經調好
                            <br />
                            <span class="text-[15px] text-ink-2">
                                通常不需要改
                            </span>
                        </div>
                    </div>

                    <Panel title="自動接受">
                        <Row label="自動接受對戰">
                            <Toggle
                                value={c.autoAccept}
                                onChange={(v) => set((x) => (x.autoAccept = v))}
                            />
                        </Row>
                        <Advanced>
                            <Row label="等幾秒再接受">
                                <Range
                                    value={c.autoAcceptDelay}
                                    min={0}
                                    max={8}
                                    step={0.5}
                                    format={(v) => `${v} 秒`}
                                    onChange={(v) =>
                                        set((x) => (x.autoAcceptDelay = v))
                                    }
                                />
                            </Row>
                        </Advanced>
                    </Panel>

                    <Panel title="對手 · 符文">
                        <Row label="開局自動查對手">
                            <Toggle
                                value={c.scoutEnemies}
                                onChange={(v) => set((x) => (x.scoutEnemies = v))}
                            />
                        </Row>
                        <Row label="收集大神符文" desc="閒置時在背景讀取菁英/宗師對局">
                            <Toggle
                                value={c.collectHighelo}
                                onChange={(v) => set((x) => (x.collectHighelo = v))}
                            />
                        </Row>
                    </Panel>

                    <Panel title="其他">
                        <Row label="自動切換分頁">
                            <Toggle
                                value={c.autoSwitchTab}
                                onChange={(v) =>
                                    set((x) => (x.autoSwitchTab = v))
                                }
                            />
                        </Row>
                        <Advanced label="快捷鍵（選用）">
                            <Row
                                label="啟用快捷鍵"
                                desc="用來移動或隱藏遊戲中的計時。"
                            >
                                <Toggle
                                    value={c.hotkeys.enabled}
                                    onChange={(v) =>
                                        set((x) => (x.hotkeys.enabled = v))
                                    }
                                />
                            </Row>
                            <Show when={c.hotkeys.enabled}>
                                <Row label="拖曳計時位置">
                                    <HotkeyInput
                                        value={c.hotkeys.toggleOverlayEdit}
                                        onChange={(v) =>
                                            set(
                                                (x) =>
                                                    (x.hotkeys.toggleOverlayEdit =
                                                        v),
                                            )
                                        }
                                    />
                                </Row>
                                <Row label="顯示／隱藏計時">
                                    <HotkeyInput
                                        value={c.hotkeys.toggleOverlay}
                                        onChange={(v) =>
                                            set(
                                                (x) =>
                                                    (x.hotkeys.toggleOverlay =
                                                        v),
                                            )
                                        }
                                    />
                                </Row>
                                <Show when={helper.hotkeyErrors().length > 0}>
                                    <div
                                        class="hx-note mt-2"
                                        style={{ "--note": "var(--color-vi)" }}
                                    >
                                        被其他程式占用：
                                        {helper.hotkeyErrors().join("、")}
                                    </div>
                                </Show>
                            </Show>
                        </Advanced>
                        <Advanced>
                            <Row label="選角時把視窗拉到前面">
                                <Toggle
                                    value={c.focusOnChampSelect}
                                    onChange={(v) =>
                                        set((x) => (x.focusOnChampSelect = v))
                                    }
                                />
                            </Row>
                            <Row label="還原所有設定">
                                <button
                                    class="hx-btn hx-btn-red hx-btn-sm"
                                    onClick={() => helper.resetConfig()}
                                >
                                    還原
                                </button>
                            </Row>
                        </Advanced>
                    </Panel>

                    <Panel title="版本與更新">
                        <Row
                            label={`目前版本 v${updates.info()?.current ?? "…"}`}
                            desc={updateDesc()}
                        >
                            <Show
                                when={updates.info()?.available && !updates.installing()}
                                fallback={
                                    <button
                                        class="hx-btn hx-btn-ghost hx-btn-sm"
                                        disabled={updates.checking() || updates.installing()}
                                        onClick={checkNow}
                                    >
                                        <span>
                                            {updates.installing()
                                                ? progressLabel(updates.progress())
                                                : updates.checking()
                                                  ? "檢查中…"
                                                  : "檢查更新"}
                                        </span>
                                    </button>
                                }
                            >
                                <button class="hx-btn hx-btn-sm" onClick={installNow}>
                                    <span>更新到 v{updates.info()?.latest?.version}</span>
                                </button>
                            </Show>
                        </Row>
                    </Panel>

                    <div class="hx-body text-[12px] leading-relaxed px-1 opacity-80">
                        選角資料：DraftGap（MIT，© Vigo Vlugt）。英雄圖片：Riot
                        Data Dragon。非 Riot Games 官方產品。
                    </div>
                </div>
            </div>
        </div>
    );
};
