import { Component, Show } from "solid-js";
import { installNow, progressLabel, updates } from "./update";

/** Slim bar under the header when a newer version is out. */
export const UpdateBanner: Component = () => (
    <Show when={updates.pending()}>
        {(r) => (
            <div class="relative mx-6 mb-2 hx-update-bar hx-pane-enter">
                <span class="hx-update-dot" />
                <div class="flex-1 min-w-0">
                    <div class="hx-tc text-[17px] text-ink">
                        新版本 v{r().version} 已推出
                    </div>
                    <Show when={r().notes}>
                        <div class="hx-body text-[13px] text-ink-soft! truncate">
                            {r().notes.split("\n").join("　")}
                        </div>
                    </Show>
                </div>
                <Show
                    when={!updates.installing()}
                    fallback={
                        <div class="flex items-center gap-3 shrink-0">
                            <div class="hx-update-track">
                                <div
                                    class="hx-update-fill"
                                    style={{
                                        width: `${updates.progress()?.percent ?? 0}%`,
                                    }}
                                />
                            </div>
                            <span class="hx-tc text-[15px] text-ink w-28">
                                {progressLabel(updates.progress())}
                            </span>
                        </div>
                    }
                >
                    <Show when={updates.error()}>
                        <span class="hx-body text-[13px] text-vi max-w-64 truncate">
                            {updates.error()}
                        </span>
                    </Show>
                    <button class="hx-btn hx-btn-sm" onClick={installNow}>
                        <span>立即更新</span>
                    </button>
                    <button
                        class="hx-btn hx-btn-ghost hx-btn-sm"
                        onClick={updates.dismiss}
                    >
                        <span>稍後</span>
                    </button>
                </Show>
            </div>
        )}
    </Show>
);
