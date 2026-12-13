import { createSignal } from "solid-js";
import bundled from "./data/mayhem-augments.json";

export type MayhemData = typeof bundled;
export type Augment = MayhemData["augments"][number];

const CACHE_KEY = "lh.mayhem";
const DATA_PATH = "apps/frontend/src/helper/data/mayhem-augments.json";

function cached(): MayhemData | null {
    try {
        const d = JSON.parse(localStorage.getItem(CACHE_KEY) ?? "null");
        return d && Array.isArray(d.augments) && d.updated > bundled.updated ? d : null;
    } catch {
        return null;
    }
}

const [data, setData] = createSignal<MayhemData>(cached() ?? bundled);
export const mayhemData = data;

let fetched = false;

/**
 * Pulls the tier list from the release repo, so tier changes reach users
 * without shipping a new exe. Keeps whichever copy has the newer `updated` date.
 */
export async function refreshMayhem(repo: string | null | undefined) {
    if (!repo || fetched) return;
    fetched = true;
    try {
        const res = await fetch(`https://raw.githubusercontent.com/${repo}/HEAD/${DATA_PATH}`, { cache: "no-cache" });
        if (!res.ok) return;
        const d = (await res.json()) as MayhemData;
        if (!Array.isArray(d.augments) || !(d.updated > data().updated)) return;
        setData(d);
        localStorage.setItem(CACHE_KEY, JSON.stringify(d));
    } catch {
        // offline: keep the current copy
    }
}
