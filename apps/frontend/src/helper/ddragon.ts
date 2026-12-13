import { createSignal } from "solid-js";

const FALLBACK_VERSION = "16.24.1";
const [version, setVersion] = createSignal<string>(
    localStorage.getItem("ddragon-version") ?? FALLBACK_VERSION,
);
export type ChampInfo = {
    /** Data Dragon id, e.g. "MonkeyKing" */
    id: string;
    key: number;
    name: string;
    tags: string[];
    info: { attack: number; defense: number; magic: number; difficulty: number };
    partype: string;
    attackrange: number;
};
const [champs, setChamps] = createSignal<Record<number, ChampInfo>>(
    JSON.parse(localStorage.getItem("ddragon-champs") ?? "{}"),
);
/** Champion names by champion key (numeric id as string), for the zh_TW language option. */
const [zhTwNames, setZhTwNames] = createSignal<Record<string, string>>(
    JSON.parse(localStorage.getItem("ddragon-zh_TW") ?? "{}"),
);

let loaded = false;
export async function loadDDragon() {
    if (loaded) return;
    loaded = true;
    try {
        const versions = (await (
            await fetch("https://ddragon.leagueoflegends.com/api/versions.json")
        ).json()) as string[];
        const v = versions[0];
        setVersion(v);
        localStorage.setItem("ddragon-version", v);
        const data = await (
            await fetch(
                `https://ddragon.leagueoflegends.com/cdn/${v}/data/zh_TW/champion.json`,
            )
        ).json();
        const names: Record<string, string> = {};
        const all: Record<number, ChampInfo> = {};
        for (const c of Object.values<any>(data.data)) {
            names[c.key] = c.name;
            all[Number(c.key)] = {
                id: c.id,
                key: Number(c.key),
                name: c.name,
                tags: c.tags ?? [],
                info: c.info,
                partype: c.partype ?? "",
                attackrange: c.stats?.attackrange ?? 0,
            };
        }
        setZhTwNames(names);
        setChamps(all);
        localStorage.setItem("ddragon-zh_TW", JSON.stringify(names));
        localStorage.setItem("ddragon-champs", JSON.stringify(all));
    } catch (e) {
        console.warn("Data Dragon unavailable", e);
    }
}

export const ddragonVersion = version;
export const champions = champs;
export const champByKey = (key: number): ChampInfo | undefined => champs()[key];
export const zhTwName = (key: string) => zhTwNames()[key];

export const championIconUrl = (id: string) =>
    `https://ddragon.leagueoflegends.com/cdn/${version()}/img/champion/${id}.png`;

export const flashIconUrl = () =>
    `https://ddragon.leagueoflegends.com/cdn/${version()}/img/spell/SummonerFlash.png`;

/** Tall loading-screen art. Not versioned on Data Dragon. */
export const championLoadingUrl = (id: string, skin = 0) =>
    `https://ddragon.leagueoflegends.com/cdn/img/champion/loading/${id}_${skin}.jpg`;

/** Wide splash art. */
export const championSplashUrl = (id: string, skin = 0) =>
    `https://ddragon.leagueoflegends.com/cdn/img/champion/splash/${id}_${skin}.jpg`;

/** Arcane skins used as decoration (champion id, skin number). */
export const ARCANE = {
    jinx: ["Jinx", 60],
    jinx2: ["Jinx", 37],
    vi: ["Vi", 48],
    vi2: ["Vi", 29],
    ekko: ["Ekko", 36],
    caitlyn: ["Caitlyn", 28],
    jayce: ["Jayce", 24],
    viktor: ["Viktor", 24],
    heimer: ["Heimerdinger", 33],
} as const satisfies Record<string, readonly [string, number]>;

const CDRAGON = "https://raw.communitydragon.org/latest/plugins/rcp-be-lol-game-data/global/default/";
/** Icon path as returned by CommunityDragon / the client ("/lol-game-data/assets/v1/perk-images/..."). */
export const cdragonAsset = (path: string) =>
    CDRAGON + path.replace(/^\/lol-game-data\/assets\//i, "").toLowerCase();
