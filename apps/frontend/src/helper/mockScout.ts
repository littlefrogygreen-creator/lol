// Sample data for the 對手 / 符文 pages in the web preview.
import type {
    HighEloResult,
    MatchSummary,
    RuneContext,
    RunePage,
    ScoutPlayer,
    ScoutState,
} from "./api";

const page = (
    primary: number,
    perks: number[],
    sub: number,
    shards = [5008, 5008, 5011],
): RunePage => ({ primary, sub, perks, shards });

/** A few realistic pages (current rune ids). */
export const PAGES = {
    jinxPta: page(8000, [8005, 9111, 9104, 8017, 8139, 8135], 8100, [5005, 5008, 5011]),
    jinxFleet: page(8000, [8021, 9111, 9104, 8299, 8226, 8237], 8200, [5005, 5008, 5011]),
    jinxHail: page(8100, [9923, 8126, 8137, 8135, 9111, 8014], 8000, [5005, 5008, 5011]),
    ahriElec: page(8100, [8112, 8139, 8140, 8135, 8226, 8210], 8200),
    ahriComet: page(8200, [8229, 8226, 8210, 8237, 8345, 8347], 8300),
    ahriFirst: page(8300, [8369, 8304, 8345, 8347, 8226, 8237], 8200),
    yasuoLt: page(8000, [8008, 9111, 9104, 8299, 8444, 8453], 8400, [5005, 5008, 5011]),
    leeConq: page(8000, [8010, 9111, 9105, 8299, 8143, 8135], 8100, [5005, 5008, 5011]),
    threshAft: page(8400, [8439, 8446, 8473, 8453, 8345, 8347], 8300, [5007, 5010, 5011]),
    garenConq: page(8000, [8010, 9111, 9105, 8299, 8444, 8451], 8400, [5005, 5008, 5011]),
};

let seed = 7;
const rnd = () => ((seed = (seed * 16807) % 2147483647) / 2147483647);

function games(
    champs: number[],
    position: string,
    winRate: number,
    skill: number,
    n = 10,
): MatchSummary[] {
    const now = Date.now();
    return Array.from({ length: n }, (_, i) => {
        const win = rnd() < winRate;
        const k = Math.round(rnd() * 9 * skill + (win ? 2 : 0));
        const d = Math.round(1 + rnd() * 8 * (1.3 - skill) + (win ? 0 : 2));
        const a = Math.round(rnd() * 12 + (position === "UTILITY" ? 6 : 0));
        const score = Math.max(
            0.8,
            Math.min(9.8, 3.2 + skill * 4 + (win ? 1.2 : -0.8) + (rnd() - 0.5) * 2.4),
        );
        return {
            gameId: 7000000000 + i,
            queueId: i % 4 === 2 ? 440 : 420,
            created: now - (i + 1) * 3.4 * 3600_000,
            minutes: 22 + rnd() * 14,
            championId: champs[i % champs.length]!,
            win,
            kills: k,
            deaths: d,
            assists: a,
            cs: position === "UTILITY" ? 32 : Math.round(160 + rnd() * 120),
            damage: Math.round(12000 + rnd() * 22000),
            gold: Math.round(9000 + rnd() * 6000),
            vision: Math.round(12 + rnd() * 30),
            position,
            gameVersion: "16.24.1",
            runes: null,
            score: Math.round(score * 10) / 10,
        };
    });
}

function player(
    riotId: string,
    championId: number,
    position: string,
    rank: ScoutPlayer["rank"],
    recent: MatchSummary[],
    cosmic: boolean | null = null,
): ScoutPlayer {
    const agg = (ms: MatchSummary[]) => {
        const n = ms.length || 1;
        return {
            games: ms.length,
            wins: ms.filter((m) => m.win).length,
            kills: ms.reduce((s, m) => s + m.kills, 0) / n,
            deaths: ms.reduce((s, m) => s + m.deaths, 0) / n,
            assists: ms.reduce((s, m) => s + m.assists, 0) / n,
            score: ms.reduce((s, m) => s + m.score, 0) / n,
        };
    };
    return {
        riotId,
        championId,
        position,
        rank,
        hidden: false,
        recent,
        total: agg(recent),
        onChamp: agg(recent.filter((m) => m.championId === championId)),
        cosmic,
    };
}

export function mockScout(): ScoutState {
    seed = 7;
    return {
        generation: 1,
        loading: false,
        error: null,
        region: "tw",
        players: [
            player(
                "石頭打不破#TW2",
                41,
                "TOP",
                { tier: "DIAMOND", division: "II", lp: 54, wins: 112, losses: 97 },
                games([41, 41, 86, 41, 122], "TOP", 0.6, 0.75),
            ),
            player(
                "偷龍專家#8888",
                64,
                "JUNGLE",
                { tier: "EMERALD", division: "I", lp: 12, wins: 63, losses: 66 },
                games([64, 64, 64, 234, 64], "JUNGLE", 0.45, 0.55),
            ),
            player(
                "冰鳥孵蛋中#egg",
                34,
                "MIDDLE",
                { tier: "PLATINUM", division: "III", lp: 77, wins: 40, losses: 31 },
                games([34, 103, 34, 34, 61], "MIDDLE", 0.55, 0.62),
                true,
            ),
            {
                ...player("hidden#000", 157, "BOTTOM", null, []),
                riotId: "風之快遞#TW1",
                hidden: true,
            },
            player(
                "露璐小精靈#fae",
                117,
                "UTILITY",
                null,
                games([117, 117, 412, 117, 267], "UTILITY", 0.5, 0.5, 6),
                true,
            ),
        ],
    };
}

export function mockRuneContext(): RuneContext {
    return {
        inChampSelect: true,
        championId: 222,
        position: "BOTTOM",
        mapId: 11,
        queueId: 420,
        allies: [86, 64, 103, 222, 412],
        enemies: [54, 32, 238, 157, 89],
    };
}

const BY_CHAMP: Record<number, RunePage[]> = {
    222: [PAGES.jinxFleet, PAGES.jinxPta],
    103: [PAGES.ahriElec, PAGES.ahriFirst],
    157: [PAGES.yasuoLt],
    64: [PAGES.leeConq],
    412: [PAGES.threshAft],
    86: [PAGES.garenConq],
};

export function mockRecommended(championId: number): RunePage[] {
    return BY_CHAMP[championId] ?? [PAGES.garenConq];
}

export function mockHighElo(championId: number): HighEloResult {
    const state = {
        crawling: true,
        playersDone: 148,
        playersTotal: 220,
        samples: 2961,
        updatedAt: Date.now() - 3 * 3600_000,
        error: null,
    };
    const pages =
        championId === 222
            ? [
                  { page: PAGES.jinxPta, games: 41, wins: 24 },
                  { page: PAGES.jinxHail, games: 17, wins: 9 },
                  { page: PAGES.jinxFleet, games: 6, wins: 3 },
              ]
            : championId === 103
              ? [
                    { page: PAGES.ahriElec, games: 33, wins: 18 },
                    { page: PAGES.ahriFirst, games: 21, wins: 12 },
                ]
              : [];
    return {
        pages,
        championGames: pages.reduce((s, p) => s + p.games, 0),
        state,
    };
}
