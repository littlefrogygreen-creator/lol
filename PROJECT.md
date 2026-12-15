# LoL Helper：專案交接文件

這份文件整理了 LoL Helper 到目前為止的全部內容：做了什麼、程式放在哪、怎麼編譯和發版、做過的決定、還沒解決的問題。拿到新的地方繼續開發時，先讀這份就能接上。

- GitHub：https://github.com/littlefrogygreen-creator/lol（公開）
- 主分支：`main`
- 目前版本：1.0.0（尚未建立任何 GitHub Release）
- 最後更新：2026-12-14

---

## 1. 這是什麼

給英雄聯盟玩家用的 Windows 桌面小工具，免安裝（單一 exe）。最早是把朋友寫的「閃現計時＋自動接受」和開源的 DraftGap 選角分析合併，之後陸續加了對手戰績、符文、地圖計時、大亂鬥增幅卡強度、自動更新。

| 分頁 | 功能 |
| --- | --- |
| 選角 | 自己設計的選角畫面，數據與分析沿用 DraftGap。自動同步客戶端選角，顯示預測勝率、推薦英雄／禁用、對位與配合分析 |
| 符文 | 兩套符文頁：客戶端推薦／依本局對手，一鍵套用到客戶端（「大神常用」背景收集已於 2026-12-15 移除） |
| 對手 | 敵方 5 人最近的**積分**表現（只算單雙 420、彈性 440），上一場積分特寫，OP.GG 連結 |
| 地圖 | 輔助眼位建議（依時間與陣營）、水晶重生、巴龍／遠古龍 buff 倒數（也會顯示在遊戲內疊加層） |
| 大亂鬥 | ARAM Mayhem 增幅卡 S–D 強度表；**遊戲中選卡時自動在每張卡上方標出等級** |
| 設定 | 疊加層位置與樣式、語音、自動接受、OCR、快捷鍵、版本與更新 |

---

## 2. 使用者的偏好與要求（做任何改動前請遵守）

- **語言**：介面和回覆一律繁體中文。
- **畫面風格**：Arcane／賽博龐克，但要**乾淨**。
  - 顏色只用粉紅 `#ff2d95`（主色）＋青色 `#1ee3ff`（輔色），深紫底（`#0d0914`、`#1a1325`、`#241a33`）。不要加更多顏色。
  - 字體粗、大、清楚：Noto Sans TC 700/900；裝飾用 Anton、Permanent Marker。
  - 按鈕不要只有方形或細框透明底，用六角膠囊形（`--hexcap` clip-path）、實心底。
  - 要有動態：分頁切換淡入、卡片依序浮現、hover 上浮、光掃過按鈕；`prefers-reduced-motion` 時關閉。
  - **不要**：頂部 logo 和標題文字、粉紅色滴漆邊、分頁上的 01–06 編號。
- **排版**：任何視窗大小、比例都要維持同樣的排版（整體 zoom 縮放，設計尺寸 1400×820）。
- **對手頁**：看「最近表現」，不是最近玩什麼英雄；只算積分，大亂鬥／一般／娛樂模式都不算。
- **Riot 規定（2026-12-15 起）**：不做任何可能令帳號被封的功能。已移除敵方閃現計時（含聊天 OCR、銀河視界、標記快捷鍵）、背景收集高分段符文、疊加層「不被擷取」。不要再加回敵方技能／大絕冷卻計時、等級 6 等強勢期提醒、叫玩家去做什麼的提示。
- **疊加層**：位置可選、可只顯示頭像、預設不用快捷鍵、文字越少越好。
- **數據**：選角數據繼續用 DraftGap，不自己架（要大量對局來源，不實際）。
- **更新**：公開工具，不需要私鑰簽章，公開更新即可。
- **App 圖示**：吉茵珂絲插畫（使用者提供，放在 `apps/frontend/src-tauri/icons/`）。

---

## 3. 技術架構

- **Tauri v2（Rust）+ SolidJS + Tailwind v4 + Vite**，bun workspace（monorepo，turbo）。
- Windows 專用功能（畫面擷取、OCR、語音、視窗）都在 `#[cfg(windows)]` 底下；不依賴平台的邏輯放在 `helper-core`，可以在 Linux 上跑單元測試。

```
apps/frontend/                      前端
  index.html / overlay.html / augments.html   三個視窗的入口
  src/index.tsx                     主視窗（DraftGap 的 context providers + Shell）
  src/helper/                       LoL Helper 的畫面
    Shell.tsx                       外框、分頁列、狀態、準備確認橫幅
    DraftPage.tsx                   選角（用 DraftGap 的 contexts）
    RunesPage / ScoutPage / MapPage / AramPage / SettingsPage
    Readiness.tsx                   新手導覽的準備狀態檢查
    Overlay.tsx                     遊戲內水晶／巴龍／遠古龍計時疊加層
    AugmentOverlay.tsx              遊戲內大亂鬥卡片等級標示
    UpdateBanner.tsx + update.ts    自動更新 UI
    mayhem.ts                       大亂鬥強度表（內建＋從 repo 線上更新）
    api.ts / mock.ts                Tauri 指令；網頁預覽時用模擬資料
    theme.css                       全部樣式（Arcane 主題）
    data/mayhem-augments.json       強度表（228 張已評分）
    data/augment-names.json         全部增幅卡中英文名稱（600 張，CommunityDragon）
  scripts/update-augment-names.ts   重新抓 augment-names.json
  src-tauri/
    src/main.rs                     啟動、指令註冊
    src/helper.rs                   自動接受、遊戲資料輪詢、聊天 OCR、卡片 OCR、疊加視窗
    src/updater.rs                  自動更新（GitHub Releases）
    src/crash.rs                    啟動紀錄與錯誤紀錄
    src/lcu.rs                      英雄聯盟客戶端 API（讀 lockfile）
    src/scout.rs / runes.rs         對手戰績、符文
    src/config.rs                   設定（存成 JSON）
    src/win/                        Windows：capture（DXGI/GDI）、wgc（視窗擷取）、ocr、tts、window
    helper-core/                    純邏輯＋單元測試
      chat.rs text.rs               聊天解析、模糊比對
      live.rs tracker.rs            Live Client Data、計時器、水晶／巴龍／遠古龍
      augments.rs                   卡名比對（OCR 行 → 增幅卡）
      update.rs                     版本比較、Release 解析、下載檢查
      scout.rs runes.rs image.rs
packages/core/                      DraftGap 的分析邏輯（MIT）
apps/dataset/                       DraftGap 原本的數據爬蟲（未使用）
.github/workflows/release.yml       發版流程
release/screenshots/                各畫面截圖
```

### 資料來源

| 資料 | 來源 | 更新方式 |
| --- | --- | --- |
| 選角統計 | `https://bucket.draftgap.com/datasets/v5/{current-patch,30-days}.json` | 每次開程式自動抓最新，存在 IndexedDB |
| 英雄名稱與圖示 | Riot Data Dragon | 自動抓最新版本 |
| 客戶端狀態、選角、戰績、符文 | LCU（本機，讀 lockfile） | 即時 |
| 遊戲內資料（英雄、時間、事件） | Live Client Data API `https://127.0.0.1:2999` | 即時 |
| 大亂鬥強度表 | `mayhem-augments.json`（來源 arammayhem.com） | 改檔推到 `main` 並把 `updated` 改新，使用者下次開程式自動拿到（`raw.githubusercontent.com/{repo}/HEAD/...`） |
| 增幅卡名稱 | CommunityDragon `cherry-augments.json` | 跑 `bun scripts/update-augment-names.ts`，需要發新版本 |

不要用 OP.GG 的內部 API（違反使用條款），只放連結。

### 重要做法

- **畫面擷取**：Windows Graphics Capture 擷取遊戲視窗（不行就 DXGI 螢幕擷取，並把自己的視窗塗黑）→ 預處理 → Windows.Media.Ocr。現在只用在大亂鬥卡片。`helper-core` 的 chat／tracker 閃現邏輯和測試還在，但 app 不再呼叫。
- **大亂鬥卡片**：遊戲模式是 `KIWI`／含 `ARAM` 時，每 0.9 秒擷取畫面中央（x 6–88%、y 10–76%）→ OCR → 和 600 個卡名比對 → 至少兩張卡在同一列才算 → 過濾比標題小很多的字（例如其他工具的側邊清單）。標示畫在一個全遊戲大小、滑鼠可穿透、視窗上（已不再設定「不被擷取」），位置在卡片上緣（標題 y 往上 0.33 個畫面高）。沒評分的卡顯示灰色「?」。位置是用一張 1280×720 的實際選卡截圖量的。
- **自動更新**：版本來源在編譯時用 `LH_UPDATE_REPO` 環境變數寫進 exe（沒設就不檢查）。啟動 8 秒後和每 6 小時查 `api.github.com/repos/{repo}/releases/latest`；下載 `LoLHelper.exe`，確認大小與 PE 檔頭 → 把執行中的 exe 改名 `.old`、新檔換上 → 直接啟動新 exe 並帶 `--after-update`（新程式先等 2 秒再啟動；不再用 `cmd ping`，減少防毒誤判） → 下次啟動刪 `.old`。沒有簽章（使用者決定），所以 GitHub 帳號要開兩步驟驗證。
- **縮放**：`src/utils/mobile.ts` 依視窗大小算 zoom＝clamp(min(w/1400, h/820), 0.55, 1.5)，套在 html 上；視窗最小 800×480。
- **字型**：從 JS 匯入 `@fontsource/*`（從 CSS `@import` 會打包不到字型檔）。

---

## 4. 開發與編譯

```bash
bun install
cd apps/frontend
bun run typecheck
bun run build                     # 產生 dist/（main、overlay、augments 三頁）
bun x vite preview --port 4173    # 網頁預覽（模擬資料），例如 /?tab=draft、/augments.html
```

網頁預覽的網址參數：`?tab=draft|runes|scout|flash|map|aram|settings`；`?update` 顯示更新橫幅；`?runesfull`、`noscout` 等模擬情境見 `mock.ts`。選角頁在預覽時可用 `window.DRAFTGAP_DEBUG.pickChampion('ally', 0, '266', 0)` 放英雄。

```bash
cd apps/frontend/src-tauri
cargo test -p helper-core         # 42 個測試
# Linux 上交叉編譯 Windows exe：
LH_UPDATE_REPO=littlefrogygreen-creator/lol cargo xwin build --release --target x86_64-pc-windows-msvc
# 產物：target/x86_64-pc-windows-msvc/release/app.exe → 改名 LoLHelper.exe，壓成 LoLHelper.zip
```

Linux 上要跑整個 app（例如檢查啟動會不會崩潰）需要 `libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev xvfb`，然後 `cargo build --release` 再用 `xvfb-run` 執行；設 `APPDATA` 環境變數可以指定紀錄檔位置。

換圖示：準備 1024×1024 PNG，在 `apps/frontend` 跑 `bun x tauri icon 圖片.png`，刪掉產生的 `icons/android`、`icons/ios`，再把 `icons/icon.ico` 複製到 `src/assets/favicon.ico`。

---

## 5. 發版

1. 改好推到 `main`。
2. 建立版本標籤（擇一）：
   - 網頁：Releases → Draft a new release → 新標籤 `v1.0.0`（目標 `main`）→ Publish。
   - 指令：`git tag v1.0.0 && git push origin v1.0.0`
3. `.github/workflows/release.yml` 在 Windows runner 上：依標籤改 `tauri.conf.json` 和 `Cargo.toml` 的版本 → `bun install` → `vite build` → `cargo build --release`（帶 `LH_UPDATE_REPO`）→ 打包 `LoLHelper.exe`、`LoLHelper.zip` → 建立 Release（若已在網頁建立則改成上傳檔案）。不需要任何 secret。
4. 已安裝的程式 6 小時內會跳出「新版本已推出」。

注意：之前的雲端開發環境不能推標籤（HTTP 403），所以第一個 v1.0.0 要從網頁建立。

---

## 6. 目前狀態與待辦

### 尚未解決
- **新版在使用者電腦上開啟會閃退**（加入選角新畫面、自動更新、大亂鬥卡片視窗之後才出現）。
  - 已做：補上 `augments` 視窗的權限（`capabilities/desktop.json`）、疊加視窗建立失敗不再讓程式關閉、`augments` 加入 window-state 的排除清單、加入錯誤紀錄。
  - 在 Linux 上實際跑過 30 秒不會崩潰，所以問題在 Windows 專用的程式碼。
  - **下一步**：請使用者開最新版，若仍閃退，取得 `%APPDATA%\lol-helper\startup.log` 和 `crash.log`（啟動每一步都有紀錄；Rust panic 會跳出錯誤視窗）。也可以看 Windows 事件檢視器 → Windows 記錄 → 應用程式 裡 LoLHelper.exe 的錯誤。
- **還沒建立第一個 GitHub Release**，所以發版流程和自動更新都還沒實際跑過一次。

### 沒在實機驗證過的
所有東西都是在 Linux 交叉編譯，**沒有在真的 Windows＋英雄聯盟上跑過**：
- 大亂鬥卡片 OCR 與標示位置（用網路截圖量的，可能要依實際畫面調）
- 地圖眼位座標（大概位置）
- 自動更新的換檔與重開

### 可以做的改進
- 大亂鬥強度表加入更多卡（目前 600 張裡只有 228 張有評分）。
- 收到使用者的閃退紀錄後修正，並把 Linux 上不能測的部分補測試。
- `apps/dataset`、`App.tsx`（DraftGap 原本的介面）已不使用，可以清掉。

---

## 7. 授權與聲明

- 選角數據與分析：DraftGap（MIT，© Vigo Vlugt），原始說明在 `README.draftgap.md`。
- 英雄與卡片圖示：Riot Data Dragon、CommunityDragon。
- 只讀畫面與 Riot 官方本機 API，不注入、不改遊戲。非 Riot Games 官方產品。
