# LoL Helper

把 **閃現計時**、**自動接受對戰** 和 **DraftGap 選角分析** 合併成一個程式。

![遊戲中的閃現計時](release/screenshots/09-live.png)

![遊戲畫面上的計時](release/screenshots/13-overlay-left.png)

所有畫面的截圖在 `release/screenshots/`。

## 使用方式

1. 執行 `release/LoLHelper.exe`（Windows 10/11，免安裝）。第一次開會有 4 步的新手導覽（約 30 秒，可略過；之後按右上角「？ 說明」可再看一次）。
2. 開英雄聯盟。右上角會顯示「大廳／排隊中／選角中／遊戲中」。
3. **選角分析**：進選角時會自動同步雙方的 pick/ban，並給出推薦（DraftGap 的數據）。英雄名稱預設為繁體中文。
4. **閃現計時**：在**載入畫面**就會自動認出敵方 5 位英雄、位置和誰帶了閃現（讀客戶端的對局資料，不用 OCR）。
   - 隊友在記分板（Tab）點敵方閃現、聊天出現「犽宿 已使用閃現」時，**會自動開始計時**。
   - 自己按住 Tab 點敵方閃現也一樣會計時；也可以直接點程式裡的卡片。
   - 「複製計時」按鈕會把計時複製到剪貼簿，在遊戲裡按 Enter → Ctrl+V 就能傳給隊友。
   - 閃現回來前 30 秒和回來時會有**語音提醒**。
5. **遊戲內計時**：位置可選「左邊／上面／右邊」，樣式可選「名字＋秒數」或「只有頭像」。預設不吃滑鼠點擊，不會擋到操作。全螢幕、無邊框、視窗模式都能讀聊天計時；但「全螢幕」時畫面上的計時可能被遊戲蓋住（語音照常），想一定看得到請用「無邊框」。
6. **找到對戰**時視窗上方會出現倒數橫幅，可以按「這場不要自動接受」。

## 和舊版相比改了什麼

| 舊版的問題 | 新版 |
| --- | --- |
| 要自己框選聊天室 | 依遊戲視窗大小**自動**找到左下角聊天室（設定裡仍可預覽／微調） |
| 只能用無邊框模式 | 改用 DXGI Desktop Duplication 擷取畫面，**全螢幕／無邊框／視窗模式都能辨識**。疊加層在全螢幕下可能被遊戲蓋住，所以另外加了語音提醒和快捷鍵 |
| OCR 經常失敗（log 裡有 3,846 次 `user-mapped section` 錯誤） | 直接呼叫 Windows OCR，不經過 PowerShell，也不寫暫存檔 |
| 名字被 OCR 吃掉字（犽宿→宿、艾妮維亞→妮亞）就認不出來 | 只比對這場的 10 位英雄，殘缺的名字也能對上；隊友回報自己的閃現（「已用閃現」）不會被誤判 |
| 介面陽春 | 原創的手繪海報風介面（紙張、墨線、黃銅齒輪、洋紅／藍色筆刷），新手導覽、準備狀態清單、設定分「基本／進階」 |
| 沒有選角工具 | 內建 DraftGap |

其他新增：艾歐尼亞之靴會自動算進冷卻、宇宙洞悉可以選怎麼假設、±10 秒微調、對局紀錄、自動接受前可設定等待秒數（來得及自己拒絕）、快捷鍵（預設關閉，設定 → 其他 → 快捷鍵）可自訂。

## 需求

- Windows 10/11（內建 WebView2）
- 自動辨識中文聊天需要「中文(台灣)」的 OCR 語言套件：Windows 設定 → 時間與語言 → 語言與地區 → 新增「中文(台灣)」，勾選「光學字元辨識」。缺套件時程式內會提示。

## 注意

- 本程式只讀取畫面、Riot 官方的本機 API（LCU、Live Client Data），不注入、也不修改遊戲。但它仍是第三方工具，使用風險請自行評估。
- 這版是在 Linux 上交叉編譯出來的。邏輯有單元測試，聊天解析也用舊版 log 裡真實的 OCR 文字測過，但**還沒有在真的 Windows + 英雄聯盟上跑過**。第一次使用時建議先開一場訓練模式，請朋友在聊天按敵方閃現（或自己打「犽宿 已使用閃現」測試），看「閃現計時」頁「顯示畫面上讀到的聊天文字」是否正確。
- 想不開遊戲先看介面：在「閃現計時」頁按「先預覽看看」會用示範資料跑計時和遊戲內顯示。

## 開發

```
apps/frontend/               SolidJS 前端（DraftGap + 新的 src/helper/*）
apps/frontend/src-tauri/     Tauri 後端
  src/helper.rs              自動接受、遊戲資料輪詢、聊天 OCR、疊加層
  src/lcu.rs                 英雄聯盟客戶端 API（讀 lockfile）
  src/win/                   Windows：畫面擷取、OCR、語音、視窗
  helper-core/               不依賴平台的邏輯（聊天解析、計時器），含單元測試
```

```bash
bun install
cd apps/frontend && bun run build
cd src-tauri && cargo test -p helper-core
cargo xwin build --release --target x86_64-pc-windows-msvc   # 在 Linux 上交叉編譯
```

用舊版 log 測聊天解析：`cargo run -p helper-core --example scan_log -- lol-helper.log`

## 授權

選角分析來自 [DraftGap](https://github.com/vigovlugt/draftgap)（MIT, © Vigo Vlugt），原始說明見 `README.draftgap.md`。Lilita One 字型為 SIL OFL。英雄圖示來自 Riot Data Dragon。LoL Helper 不是 Riot Games 的官方產品。
