// Refreshes src/helper/data/augment-names.json: every augment name (Arena + ARAM Mayhem)
// in English and Traditional Chinese, from CommunityDragon. Used to recognise the cards
// on screen, including ones the tier list has not rated yet.
// Run: bun scripts/update-augment-names.ts
import { writeFileSync } from "node:fs";
const BASE = "https://raw.communitydragon.org/latest/plugins/rcp-be-lol-game-data/global";
type Raw = { id: number; nameTRA: string; rarity: string; augmentSmallIconPath: string };

const get = async (lang: string): Promise<Raw[]> => {
    const res = await fetch(`${BASE}/${lang}/v1/cherry-augments.json`);
    if (!res.ok) throw new Error(`${lang}: HTTP ${res.status}`);
    return res.json();
};

const [en, zh] = await Promise.all([get("default"), get("zh_tw")]);
const zhById = new Map(zh.map((a) => [a.id, a.nameTRA]));
const augments = en
    .filter((a) => a.nameTRA && zhById.get(a.id))
    .map((a) => ({
        id: a.id,
        en: a.nameTRA.trim(),
        zh: zhById.get(a.id)!.trim(),
        rarity: a.rarity.replace(/^k/, "").toLowerCase(),
        mayhem: /\/kiwi\//i.test(a.augmentSmallIconPath ?? ""),
    }))
    .sort((a, b) => a.id - b.id);

const out = { updated: new Date().toISOString().slice(0, 10), source: "communitydragon.org", augments };
writeFileSync(
    new URL("../src/helper/data/augment-names.json", import.meta.url),
    JSON.stringify(out) + "\n",
);
console.log(`${augments.length} augments`);
