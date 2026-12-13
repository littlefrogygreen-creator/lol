import { ARCANE } from "./ddragon";
import { Component, For, Show, createSignal } from "solid-js";
import { api } from "./api";
import {
    chooseOverlayPosition,
    PlacementPreview,
    POSITION_OPTIONS,
} from "./Overlay";
import { RegionPicker } from "./RegionPicker";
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

const SLOT_NAMES = ["上路", "打野", "中路", "下路", "輔助"];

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
    const [picker, setPicker] = createSignal(false);

    return (
        <div class="h-full overflow-y-auto hx-scroll px-6 pb-8 pt-2">
            <Show when={picker()}>
                <RegionPicker onClose={() => setPicker(false)} />
            </Show>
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
                        <Row label="樣式">
                            <Seg
                                value={c.overlay.style}
                                onChange={(v) =>
                                    set((x) => (x.overlay.style = v))
                                }
                                options={[
                                    { value: "list", label: "名字＋秒數" },
                                    { value: "icons", label: "只有頭像" },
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
                            <Row label="水晶重生、巴龍／遠古龍計時">
                                <Toggle
                                    value={c.overlay.objectives}
                                    onChange={(v) =>
                                        set((x) => (x.overlay.objectives = v))
                                    }
                                />
                            </Row>
                            <Row label="只顯示冷卻中的敵人">
                                <Toggle
                                    value={c.overlay.onlyCooldown}
                                    onChange={(v) =>
                                        set((x) => (x.overlay.onlyCooldown = v))
                                    }
                                />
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
                            <Row
                                label="可以用滑鼠點"
                                desc="開啟後點到計時的位置，遊戲收不到那一下。"
                            >
                                <Toggle
                                    value={c.overlay.clickable}
                                    onChange={(v) =>
                                        set((x) => (x.overlay.clickable = v))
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
                            <Row label="快好時提醒">
                                <Toggle
                                    value={c.voice.warn}
                                    onChange={(v) =>
                                        set((x) => (x.voice.warn = v))
                                    }
                                />
                            </Row>
                            <Row label="提前幾秒">
                                <Range
                                    value={c.tracker.warnBefore}
                                    min={0}
                                    max={60}
                                    step={5}
                                    format={(v) =>
                                        v === 0 ? "不提醒" : `${v} 秒`
                                    }
                                    onChange={(v) =>
                                        set((x) => (x.tracker.warnBefore = v))
                                    }
                                />
                            </Row>
                            <Row label="偵測到交閃時播報">
                                <Toggle
                                    value={c.voice.announceDetect}
                                    onChange={(v) =>
                                        set((x) => (x.voice.announceDetect = v))
                                    }
                                />
                            </Row>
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

                    <Panel title="閃現偵測">
                        <Row label="讀聊天自動計時">
                            <Toggle
                                value={c.chatOcr}
                                onChange={(v) => set((x) => (x.chatOcr = v))}
                            />
                        </Row>
                        <Advanced>
                            <Row
                                label="銀河視界"
                                desc="會看對手最近戰績有沒有帶（閃現冷卻縮短）。"
                            >
                                <Seg
                                    value={c.tracker.cosmicMode}
                                    onChange={(v) =>
                                        set((x) => (x.tracker.cosmicMode = v))
                                    }
                                    options={[
                                        { value: "never", label: "不算" },
                                        {
                                            value: "inspiration",
                                            label: "自動判斷",
                                        },
                                        { value: "always", label: "都算" },
                                    ]}
                                />
                            </Row>
                            <Row
                                label="聊天室範圍"
                                desc={c.ocrRegion ? "自訂" : "自動"}
                            >
                                <Show when={c.ocrRegion}>
                                    <button
                                        class="hx-btn hx-btn-ghost hx-btn-sm"
                                        onClick={() =>
                                            set((x) => (x.ocrRegion = null))
                                        }
                                    >
                                        改回自動
                                    </button>
                                </Show>
                                <button
                                    class="hx-btn hx-btn-ghost hx-btn-sm"
                                    onClick={() => setPicker(true)}
                                >
                                    查看
                                </button>
                            </Row>
                            <Row label="文字辨識語言">
                                <select
                                    class="hx-input"
                                    value={c.ocrLanguage}
                                    onChange={(e) =>
                                        set(
                                            (x) =>
                                                (x.ocrLanguage =
                                                    e.currentTarget.value),
                                        )
                                    }
                                >
                                    <option value="auto">自動</option>
                                    <For each={status()?.ocrLanguages ?? []}>
                                        {(l) => <option value={l}>{l}</option>}
                                    </For>
                                </select>
                            </Row>
                            <Row label="讀取頻率">
                                <Range
                                    value={c.ocrIntervalMs}
                                    min={150}
                                    max={1500}
                                    step={50}
                                    format={(v) => `${(v / 1000).toFixed(2)}s`}
                                    onChange={(v) =>
                                        set((x) => (x.ocrIntervalMs = v))
                                    }
                                />
                            </Row>
                            <Row
                                label="直接讀遊戲視窗"
                                desc="不會被 Discord、YouTube 等視窗擋住"
                            >
                                <Toggle
                                    value={c.captureWindow}
                                    onChange={(v) =>
                                        set((x) => (x.captureWindow = v))
                                    }
                                />
                            </Row>
                            <Row label="記錄辨識過程（除錯用）">
                                <Toggle
                                    value={c.ocrDebug}
                                    onChange={(v) => set((x) => (x.ocrDebug = v))}
                                />
                            </Row>
                            <Row label="訊息延遲補正">
                                <Range
                                    value={c.tracker.pingDelay}
                                    min={0}
                                    max={6}
                                    step={0.5}
                                    format={(v) => `${v} 秒`}
                                    onChange={(v) =>
                                        set((x) => (x.tracker.pingDelay = v))
                                    }
                                />
                            </Row>
                        </Advanced>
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
                                desc="大部分人用 Tab 點閃現就夠了。"
                            >
                                <Toggle
                                    value={c.hotkeys.enabled}
                                    onChange={(v) =>
                                        set((x) => (x.hotkeys.enabled = v))
                                    }
                                />
                            </Row>
                            <Show when={c.hotkeys.enabled}>
                                <For each={SLOT_NAMES}>
                                    {(name, i) => (
                                        <Row label={`標記敵方${name}`}>
                                            <HotkeyInput
                                                value={
                                                    c.hotkeys.slots[i()] ?? ""
                                                }
                                                onChange={(v) =>
                                                    set(
                                                        (x) =>
                                                            (x.hotkeys.slots[
                                                                i()
                                                            ] = v),
                                                    )
                                                }
                                            />
                                        </Row>
                                    )}
                                </For>
                                <Row label="複製計時">
                                    <HotkeyInput
                                        value={c.hotkeys.copySummary}
                                        onChange={(v) =>
                                            set(
                                                (x) =>
                                                    (x.hotkeys.copySummary = v),
                                            )
                                        }
                                    />
                                </Row>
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
