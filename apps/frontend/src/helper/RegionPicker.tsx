import { Component, For, Show, createSignal } from "solid-js";
import { api, FracRect, PreviewImage } from "./api";
import { helper } from "./store";

/** Optional: check / adjust the chat reading area on a screenshot of the game. */
export const RegionPicker: Component<{ onClose: () => void }> = (props) => {
    const [img, setImg] = createSignal<PreviewImage | null>(null);
    const [error, setError] = createSignal<string | null>(null);
    const [loading, setLoading] = createSignal(false);
    const [rect, setRect] = createSignal<FracRect | null>(null);
    let box!: HTMLDivElement;

    const capture = async () => {
        setLoading(true);
        setError(null);
        try {
            const p = await api.capturePreview();
            setImg(p);
            setRect(p.region);
        } catch (e) {
            setError(String(e));
        }
        setLoading(false);
    };
    capture();

    const drag = (mode: "move" | "resize") => (e: PointerEvent) => {
        e.preventDefault();
        e.stopPropagation();
        const start = { x: e.clientX, y: e.clientY };
        const r0 = rect()!;
        const bounds = box.getBoundingClientRect();
        const onMove = (ev: PointerEvent) => {
            const dx = (ev.clientX - start.x) / bounds.width;
            const dy = (ev.clientY - start.y) / bounds.height;
            if (mode === "move") {
                setRect({
                    ...r0,
                    x: Math.min(Math.max(0, r0.x + dx), 1 - r0.w),
                    y: Math.min(Math.max(0, r0.y + dy), 1 - r0.h),
                });
            } else {
                setRect({
                    ...r0,
                    w: Math.min(Math.max(0.05, r0.w + dx), 1 - r0.x),
                    h: Math.min(Math.max(0.05, r0.h + dy), 1 - r0.y),
                });
            }
        };
        const onUp = () => {
            window.removeEventListener("pointermove", onMove);
            window.removeEventListener("pointerup", onUp);
        };
        window.addEventListener("pointermove", onMove);
        window.addEventListener("pointerup", onUp);
    };

    const save = () => {
        const r = rect();
        helper.updateConfig((c) => (c.ocrRegion = r));
        props.onClose();
    };
    const useAuto = () => {
        helper.updateConfig((c) => (c.ocrRegion = null));
        const p = img();
        if (p) setRect(p.autoRegion);
    };

    return (
        <div class="fixed inset-0 z-50 bg-night/80 backdrop-blur-[2px] flex items-center justify-center p-8">
            <div class="hx-panel hx-pop p-6 w-full max-w-5xl max-h-full overflow-y-auto hx-scroll flex flex-col gap-4">
                <div class="flex items-start gap-3">
                    <div class="flex-1">
                        <div class="hx-eyebrow">Chat area</div>
                        <h2 class="hx-tc text-[26px] leading-tight">
                            聊天室範圍（選用）
                        </h2>
                        <p class="hx-body text-[13.5px] mt-1">
                            青色框要包住左下角的聊天文字。預設會自動對準，通常不用動；
                            如果你改過聊天室大小，把框拖過去（右下角圓點可以縮放）。
                        </p>
                    </div>
                    <button
                        class="hx-btn hx-btn-ghost hx-btn-sm"
                        onClick={capture}
                        disabled={loading()}
                    >
                        {loading() ? "擷取中…" : "重新擷取"}
                    </button>
                    <button
                        class="hx-btn hx-btn-ghost hx-btn-sm"
                        onClick={props.onClose}
                        aria-label="關閉"
                    >
                        ✕
                    </button>
                </div>
                <Show
                    when={img()}
                    fallback={
                        <div class="h-64 hx-dark flex flex-col items-center justify-center gap-2 text-center px-8">
                            <div class="hx-tc text-lg">
                                {error()
                                    ? "目前看不到遊戲畫面"
                                    : "擷取遊戲畫面中…"}
                            </div>
                            <div class="font-body text-sm text-neutral-300">
                                {error()}
                            </div>
                        </div>
                    }
                >
                    <div
                        ref={box}
                        class="relative select-none overflow-hidden border-[1.5px] border-night w-fit mx-auto"
                    >
                        <img
                            src={`data:image/png;base64,${img()!.pngBase64}`}
                            class="block max-h-[46vh] w-auto"
                            draggable={false}
                        />
                        <Show when={rect()}>
                            <div
                                class="absolute border-[3px] border-hex bg-hex/10 cursor-move shadow-[0_0_0_9999px_rgba(13,11,16,0.5)]"
                                style={{
                                    left: `${rect()!.x * 100}%`,
                                    top: `${rect()!.y * 100}%`,
                                    width: `${rect()!.w * 100}%`,
                                    height: `${rect()!.h * 100}%`,
                                }}
                                onPointerDown={drag("move")}
                            >
                                <span class="absolute -top-7 left-0 hx-tc text-[12px] bg-hex text-night px-2 py-0.5 border border-night">
                                    聊天辨識範圍
                                </span>
                                <div
                                    class="absolute -right-2.5 -bottom-2.5 w-5 h-5 rounded-full bg-hex border-2 border-night cursor-se-resize"
                                    onPointerDown={drag("resize")}
                                />
                            </div>
                        </Show>
                    </div>
                    <Show when={img()!.ocrPngBase64}>
                        <div>
                            <div class="hx-body text-[12.5px] mb-1">
                                電腦看到的聊天室（應該是白底黑字，敵方英雄名字要看得出來）：
                            </div>
                            <img
                                src={`data:image/png;base64,${img()!.ocrPngBase64}`}
                                class="block max-h-[22vh] w-auto border border-ink/40 bg-white"
                                draggable={false}
                            />
                        </div>
                    </Show>
                    <div class="bg-night text-ink-2 p-2.5 font-mono text-xs max-h-24 overflow-y-auto hx-scroll rounded-sm">
                        <div class="opacity-60 mb-1">框內讀到的文字：</div>
                        <For
                            each={img()!.lines}
                            fallback={
                                <div class="opacity-60">（沒有文字）</div>
                            }
                        >
                            {(l) => <div>{l}</div>}
                        </For>
                    </div>
                </Show>
                <div class="flex justify-end gap-3">
                    <button class="hx-btn hx-btn-ghost" onClick={useAuto}>
                        使用自動範圍
                    </button>
                    <button class="hx-btn" onClick={save} disabled={!rect()}>
                        儲存
                    </button>
                </div>
            </div>
        </div>
    );
};
