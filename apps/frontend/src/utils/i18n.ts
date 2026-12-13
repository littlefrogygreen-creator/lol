import { ChampionData } from "@draftgap/core/src/models/dataset/ChampionData";
import { DraftGapConfig } from "@draftgap/core/src/models/user/Config";
import { zhTwName } from "../helper/ddragon";

export function championName(champion: ChampionData, config: DraftGapConfig) {
    if (config.language === "en_US") {
        return champion.name;
    }
    if (config.language === "zh_TW") {
        return zhTwName(champion.key) ?? champion.name;
    }

    return champion.i18n[config.language]?.name ?? champion.name;
}
