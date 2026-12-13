// Rune names / icons (CommunityDragon, zh_TW) and the "本局推薦" rules.
import { createSignal } from "solid-js";
import type { RunePage } from "./api";
import { cdragonAsset, ChampInfo } from "./ddragon";

export type PerkInfo = { id: number; name: string; desc: string; icon: string };

/** Rune trees: keystones, then three rows. Ids from perkstyles.json (16.24). */
export const TREES: Record<number, { name: string; icon: string; rows: number[][] }> = {
    8000: {
        name: "精準",
        icon: "v1/perk-images/styles/7201_precision.png",
        rows: [[8005, 8008, 8021, 8010], [9101, 9111, 8009], [9104, 9105, 9103], [8014, 8017, 8299]],
    },
    8100: {
        name: "征服",
        icon: "v1/perk-images/styles/7200_domination.png",
        rows: [[8112, 8128, 9923], [8126, 8139, 8143], [8137, 8140, 8141], [8135, 8105, 8106]],
    },
    8200: {
        name: "巫術",
        icon: "v1/perk-images/styles/7202_sorcery.png",
        rows: [[8214, 8229, 8230, 8992], [8224, 8226, 8275], [8210, 8234, 8233], [8237, 8232, 8236]],
    },
    8300: {
        name: "啟示",
        icon: "v1/perk-images/styles/7203_whimsy.png",
        rows: [[8351, 8360, 8369], [8306, 8304, 8321], [8313, 8352, 8345], [8347, 8410, 8316]],
    },
    8400: {
        name: "意志",
        icon: "v1/perk-images/styles/7204_resolve.png",
        rows: [[8437, 8439, 8465], [8446, 8463, 8401], [8429, 8444, 8473], [8451, 8453, 8242]],
    },
};
export const SHARD_ROWS = [
    [5008, 5005, 5007],
    [5008, 5010, 5001],
    [5011, 5013, 5001],
];

const CACHE = "cdragon-perks-zh_tw";
const [perks, setPerks] = createSignal<Record<number, PerkInfo>>(
    JSON.parse(localStorage.getItem(CACHE) ?? "{}"),
);
let loading = false;
export function loadPerks() {
    if (loading) return;
    loading = true;
    fetch(
        "https://raw.communitydragon.org/latest/plugins/rcp-be-lol-game-data/global/zh_tw/v1/perks.json",
    )
        .then((r) => r.json())
        .then((list: any[]) => {
            const out: Record<number, PerkInfo> = {};
            for (const p of list)
                out[p.id] = {
                    id: p.id,
                    name: p.name,
                    desc: (p.shortDesc ?? "").replace(/<[^>]+>/g, ""),
                    icon: p.iconPath,
                };
            setPerks(out);
            localStorage.setItem(CACHE, JSON.stringify(out));
        })
        .catch((e) => console.warn("perks.json unavailable", e));
}

export const perk = (id: number) => perks()[id];
export const perkIcon = (id: number) => {
    const p = perks()[id];
    return p ? cdragonAsset(p.icon) : "";
};
export const treeIcon = (id: number) =>
    TREES[id] ? cdragonAsset("/lol-game-data/assets/" + TREES[id]!.icon) : "";

/** Row index of a perk inside a tree, or -1. */
const rowOf = (tree: number, id: number) =>
    TREES[tree]?.rows.findIndex((r) => r.includes(id)) ?? -1;

export function isValidPage(p: RunePage) {
    const pt = TREES[p.primary];
    const st = TREES[p.sub];
    if (!pt || !st || p.primary === p.sub) return false;
    if (p.perks.length !== 6 || p.shards.length !== 3) return false;
    for (let i = 0; i < 4; i++) if (!pt.rows[i]!.includes(p.perks[i]!)) return false;
    const r1 = rowOf(p.sub, p.perks[4]!);
    const r2 = rowOf(p.sub, p.perks[5]!);
    if (r1 < 1 || r2 < 1 || r1 === r2) return false;
    return p.shards.every((s, i) => SHARD_ROWS[i]!.includes(s));
}

/** Same runes (ignoring the order of the two secondary picks). */
export function samePage(a: RunePage, b: RunePage) {
    const sec = (p: RunePage) => [...p.perks.slice(4)].sort().join();
    return (
        a.primary === b.primary &&
        a.sub === b.sub &&
        a.perks.slice(0, 4).join() === b.perks.slice(0, 4).join() &&
        sec(a) === sec(b) &&
        a.shards.join() === b.shards.join()
    );
}

// ── situational page ─────────────────────────────────────────────────────

/** Champions whose kits are mostly hard crowd control. */
const HARD_CC = new Set([
    12, 1, 32, 22, 432, 53, 201, 9, 3, 79, 120, 427, 40, 59, 43, 89, 99, 54, 25, 111, 20,
    78, 33, 113, 98, 14, 44, 412, 77, 254, 106, 143, 526, 497, 555, 518, 711, 888, 233,
    893, 799, 117, 57, 223, 516, 154, 61, 134, 31, 64, 421, 26, 63, 90,
]);
/** Champions that heal / sustain a lot. */
const SUSTAIN = new Set([
    36, 50, 8, 106, 114, 420, 75, 2, 154, 887, 16, 37, 350, 19, 427, 902, 266, 517, 233,
]);

export type Situational = { page: RunePage; reasons: string[] };

/**
 * Starts from a good page for the champion (high-elo or client) and
 * adjusts it to this game's enemy team.
 */
export function situationalPage(
    base: RunePage,
    me: ChampInfo | undefined,
    enemies: (ChampInfo | undefined)[],
    position: string,
): Situational {
    const p: RunePage = structuredClone(base);
    const reasons: string[] = [];
    const known = enemies.filter((e): e is ChampInfo => !!e);
    if (!me || known.length === 0) return { page: p, reasons };

    const count = (f: (c: ChampInfo) => boolean) => known.filter(f).length;
    const has = (c: ChampInfo, t: string) => c.tags.includes(t);
    const cc = count((c) => HARD_CC.has(c.key) || has(c, "Tank"));
    const assassins = count((c) => has(c, "Assassin"));
    const tanks = count((c) => has(c, "Tank") || (has(c, "Fighter") && c.info.defense >= 6));
    const ap = count((c) => c.info.magic >= 7 && c.info.attack <= 5);
    const ranged = count((c) => c.attackrange >= 400);
    const sustain = count((c) => SUSTAIN.has(c.key));
    const melee = me.attackrange < 300;
    const squishy = has(me, "Marksman") || (has(me, "Mage") && me.info.defense <= 4);
    const usesTree = (t: number) => p.primary === t || p.sub === t;

    const setPrimaryRow = (row: number, id: number) => {
        if (TREES[p.primary]?.rows[row]?.includes(id) && p.perks[row] !== id) {
            p.perks[row] = id;
            return true;
        }
        return false;
    };
    /** Put `id` into the secondary tree, replacing the pick in the same row or the weaker one. */
    const setSecondary = (id: number, keep?: number) => {
        const row = rowOf(p.sub, id);
        if (row < 1) return false;
        if (p.perks.slice(4).includes(id)) return false;
        const sameRow = [4, 5].find((i) => rowOf(p.sub, p.perks[i]!) === row);
        const slot = sameRow ?? (p.perks[4] === keep ? 5 : 4);
        p.perks[slot] = id;
        return true;
    };
    const switchSecondary = (tree: number, picks: [number, number]) => {
        if (p.primary === tree) return false;
        p.sub = tree;
        p.perks[4] = picks[0];
        p.perks[5] = picks[1];
        return true;
    };

    // 1. Lots of hard CC → tenacity shard.
    if (cc >= 3 && p.shards[2] !== 5013) {
        p.shards[2] = 5013;
        reasons.push("控場多 → 韌性");
    } else if (assassins >= 2 && squishy && p.shards[2] !== 5011) {
        p.shards[2] = 5011;
        reasons.push("刺客多 → 生命");
    }

    // 2. Squishy carry vs several assassins → Bone Plating.
    if (assassins >= 2 && squishy && !usesTree(8400) && p.primary !== 8400) {
        if (switchSecondary(8400, [8473, 8451])) reasons.push("防刺客 → 骨甲");
    } else if (assassins >= 2 && squishy && p.sub === 8400) {
        if (setSecondary(8473)) reasons.push("防刺客 → 骨甲");
    }

    // 3. Melee laner vs ranged poke → Second Wind.
    if (
        melee &&
        (position === "TOP" || position === "MIDDLE") &&
        ranged >= 3 &&
        !reasons.some((r) => r.includes("骨甲"))
    ) {
        if (p.sub === 8400) {
            if (setSecondary(8444)) reasons.push("對面遠程多 → 復甦之風");
        } else if (p.primary === 8400) {
            if (setPrimaryRow(2, 8444)) reasons.push("對面遠程多 → 復甦之風");
        } else if (!has(me, "Assassin") && switchSecondary(8400, [8444, 8451])) {
            reasons.push("對面遠程多 → 復甦之風");
        }
    }

    // 4. Heavy magic damage, frontline → Conditioning.
    if (ap >= 3 && !squishy && (has(me, "Tank") || has(me, "Fighter"))) {
        if (p.primary === 8400) {
            if (setPrimaryRow(2, 8429)) reasons.push("魔法傷害多 → 堅定");
        } else if (p.sub === 8400 && setSecondary(8429)) reasons.push("魔法傷害多 → 堅定");
    }

    // 5. Tanky enemy team → Cut Down.
    if (tanks >= 3 && p.primary === 8000 && setPrimaryRow(3, 8017))
        reasons.push("坦克多 → 斬殺");
    else if (tanks <= 1 && p.primary === 8000 && melee && setPrimaryRow(3, 8299))
        reasons.push("對面脆 → 最後抵抗");

    // 6. Healing-heavy team (no rune for it, but Taste of Blood is weak vs it).
    if (sustain >= 3 && reasons.length < 3) reasons.push("對面回血多 → 記得出重傷");

    if (!isValidPage(p)) return { page: structuredClone(base), reasons: [] };
    return { page: p, reasons: reasons.slice(0, 3) };
}
