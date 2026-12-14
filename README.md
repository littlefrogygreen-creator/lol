# LoL Helper

英雄聯盟小幫手：選角分析、對手戰績、符文、地圖計時、大亂鬥增幅卡強度，加上自動接受對戰。

![選角](release/screenshots/draft.png)

其他畫面：`release/screenshots/`。

## 下載

到 [Releases](../../releases/latest) 下載 `LoLHelper.zip`，解壓後執行 `LoLHelper.exe`（Windows 10/11，免安裝）。
之後有新版本時，程式上方會出現「新版本已推出」，按「立即更新」就會自動下載、重新啟動。

## 功能

| 分頁 | 內容 |
| --- | --- |
| 選角 | 自己的選角介面，數據用 DraftGap（每次開啟都會抓最新版本的數據）。進選角時自動同步雙方 pick/ban，顯示預測勝率、推薦英雄、禁用建議、對位與配合分析 |
| 符文 | 兩套符文：客戶端推薦／本局對手，一鍵套用 |
| 對手 | 敵方 5 人最近的**積分**表現（不算大亂鬥、一般、娛樂模式）＋上一場積分特寫 |
| 地圖 | 輔助眼位建議（依時間與陣營），水晶重生、巴龍／遠古龍 buff 倒數（也會顯示在遊戲畫面上） |
| 大亂鬥 | ARAM Mayhem 增幅卡強度表（S–D）。**遊戲中選卡時自動在每張卡上標出等級**，最強的那張會發光 |

## 需求

- Windows 10/11（內建 WebView2）
- 大亂鬥卡片辨識用 Windows 內建 OCR，需要「中文(台灣)」語言套件的「光學字元辨識」：Windows 設定 → 時間與語言 → 語言與地區。缺少時程式內會提示。

## 注意

- 只讀取畫面與 Riot 官方的本機 API（LCU、Live Client Data），不注入、不修改遊戲。
- 依 Riot 第三方工具規定，**不追蹤敵方召喚師技能（閃現）或大絕冷卻**，也不在背景大量查詢其他玩家戰績。
- 仍是第三方工具，非 Riot Games 官方產品。
- 大亂鬥卡片辨識、地圖眼位是依畫面位置推估的，第一次使用建議先在「大亂鬥」頁按「預覽」看看效果。

## 發佈新版本

1. 改好程式並推到 `main`。
2. 建立版本標籤，兩種方式擇一：
   - 網頁：repo 的 Releases → Draft a new release → Choose a tag 輸入 `v1.1.0`（Create new tag，目標 `main`）→ Publish release。約 10 分鐘後 exe 和 zip 會自動加到這個 Release。
   - 指令：
     ```bash
     git tag v1.1.0
     git push origin v1.1.0
     ```
3. GitHub Actions（`.github/workflows/release.yml`）會在 Windows 上編譯並建立 Release，不需要設定任何 secret。已安裝的使用者會在 6 小時內收到更新通知（或在「設定 → 版本與更新」手動檢查）。

大亂鬥強度表在 `apps/frontend/src/helper/data/mayhem-augments.json`。只改這個檔案並推到 `main`（把 `updated` 日期改新），使用者下次開程式就會拿到新表，不必發新版本。

## 開發

```
apps/frontend/                 SolidJS 前端（src/helper/* 是 LoL Helper 的畫面）
apps/frontend/src-tauri/       Tauri 後端
  src/helper.rs                自動接受、遊戲資料、聊天／卡片 OCR、疊加視窗
  src/updater.rs               自動更新
  src/win/                     Windows：畫面擷取、OCR、語音、視窗
  helper-core/                 不依賴平台的邏輯（聊天解析、計時、卡片比對、版本檢查），含單元測試
packages/core/                 DraftGap 的分析邏輯
```

```bash
bun install
cd apps/frontend && bun run build
cd src-tauri && cargo test -p helper-core
cargo xwin build --release --target x86_64-pc-windows-msvc   # 在 Linux 上交叉編譯
```

## 授權

選角數據與分析來自 [DraftGap](https://github.com/vigovlugt/draftgap)（MIT, © Vigo Vlugt），原始說明見 `README.draftgap.md`。英雄與卡片圖示來自 Riot Data Dragon／CommunityDragon。LoL Helper 不是 Riot Games 的官方產品。
