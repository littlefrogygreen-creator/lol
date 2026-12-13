import { createSignal } from "solid-js";
import { api, onEvent, UpdateInfo, UpdateProgress } from "./api";
import { refreshMayhem } from "./mayhem";

const [info, setInfo] = createSignal<UpdateInfo | null>(null);
const [checking, setChecking] = createSignal(false);
const [installing, setInstalling] = createSignal(false);
const [progress, setProgress] = createSignal<UpdateProgress | null>(null);
const [error, setError] = createSignal<string | null>(null);
const [dismissed, setDismissed] = createSignal<string | null>(null);

let started = false;

/** Loads the last known update state and listens for background checks. */
export async function initUpdates() {
    if (started) return;
    started = true;
    const i = await api.getUpdateInfo().catch(() => null);
    setInfo(i);
    if (!api.isMock) refreshMayhem(i?.repo);
    await onEvent<UpdateInfo>("helper:update", setInfo);
    await onEvent<UpdateProgress>("helper:update-progress", setProgress);
}

export async function checkNow() {
    setChecking(true);
    setError(null);
    try {
        const i = await api.checkUpdate();
        setInfo(i);
        if (i.error) setError(i.error);
        return i;
    } catch (e) {
        setError(String(e));
    } finally {
        setChecking(false);
    }
}

export async function installNow() {
    setInstalling(true);
    setError(null);
    setProgress({ stage: "download", percent: 0 });
    try {
        await api.installUpdate();
        // The app restarts itself from here.
    } catch (e) {
        setError(String(e));
        setInstalling(false);
        setProgress(null);
    }
}

export const updates = {
    info,
    checking,
    installing,
    progress,
    error,
    /** A newer version the user has not hidden for this session. */
    pending: () => {
        const i = info();
        return i?.available && i.latest && dismissed() !== i.latest.version
            ? i.latest
            : null;
    },
    dismiss: () => setDismissed(info()?.latest?.version ?? null),
};

export function progressLabel(p: UpdateProgress | null) {
    if (!p) return "準備中…";
    if (p.stage === "download") return `下載中 ${p.percent}%`;
    if (p.stage === "verify") return "驗證中…";
    return "重新啟動…";
}
