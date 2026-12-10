use chrono::{Local, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PikminSeasonalFlower {
    pub id: String,
    pub name: String,
    pub art_key: String,
    #[serde(default)]
    pub tag: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PikminFlowerInfo {
    pub name: String,
    pub colors: Vec<String>,
    pub bonus_note: String,
    pub seasonal_flowers: Vec<String>,
    #[serde(default)]
    pub image_url: String,
    #[serde(default)]
    pub seasonal_flower_items: Vec<PikminSeasonalFlower>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PikminEventDetailSection {
    pub heading: String,
    pub items: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PikminEventInfo {
    pub id: String,
    pub title: String,
    pub badge: String, // "主打活動" | "重大更新" | "社群日" | "復刻活動"
    pub start_date: String,
    pub end_date: String,
    pub status: String, // "active" | "upcoming" | "ended"
    pub summary: String,
    pub highlights: Vec<String>,
    #[serde(default)]
    pub featured_decors: Vec<String>,
    #[serde(default)]
    pub rewards: Vec<String>,
    #[serde(default)]
    pub image_url: String,
    #[serde(default)]
    pub detail_sections: Vec<PikminEventDetailSection>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PikminMushroomInfo {
    pub id: String,
    pub name: String,
    pub mushroom_type: String, // "event" | "giant_event" | "seasonal_tip"
    pub schedule: String,
    pub bullhorn_limit: String,
    pub drops: Vec<String>,
    pub strongest_decors: Vec<String>,
    pub strategy_tips: Vec<String>,
    #[serde(default)]
    pub image_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PikminDecorEntry {
    pub id: String,
    #[serde(default)]
    pub rank: Option<u8>,
    pub name: String,
    #[serde(default)]
    pub subtitle: String,
    pub bonus_power_label: String,
    #[serde(default)]
    pub active_this_month: bool,
    pub obtain_hint: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub owned: bool,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub art_key: String,
    #[serde(default)]
    pub image_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PikminDecorLayer {
    pub layer: u8,
    pub tier_code: String,
    pub title: String,
    pub criterion_code: u8,
    pub criterion_label: String,
    pub description: String,
    pub accent_color: String,
    pub items: Vec<PikminDecorEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PikminMonthlyBoostItem {
    pub id: String,
    pub name: String,
    pub tier: String,
    pub bonus_label: String,
    pub obtain_hint: String,
    pub art_key: String,
    #[serde(default)]
    pub image_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PikminMonthlyCalendarEntry {
    pub month_num: u8,
    pub month_label: String,
    pub theme: String,
    pub decors: Vec<String>,
    #[serde(default)]
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PikminCaveRuleItem {
    pub badge: String,
    pub title: String,
    pub bullets: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PikminCavePlayItem {
    pub step: String,
    pub title: String,
    pub summary: String,
    pub bullets: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct PikminCaveGuideData {
    #[serde(default)]
    pub version_note: String,
    #[serde(default)]
    pub rules: Vec<PikminCaveRuleItem>,
    #[serde(default)]
    pub best_plays: Vec<PikminCavePlayItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PikminNonEventMushroom {
    pub category: String, // "elemental" | "normal"
    pub name: String,
    pub restriction: String,
    pub restriction_tone: String, // "strict" | "flex"
    #[serde(default)]
    pub color_bonus: String,
    pub drops: String,
    pub special_nectar: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PikminCustomSection {
    pub id: String,
    pub tab: String, // "monthly" | "caves" | "ranking" | "planting" | "hearts" | "ratio"
    #[serde(default)]
    pub badge: String,
    pub title: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub items: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PikminHubData {
    #[serde(default)]
    pub schema_version: u8,
    pub month: String,
    #[serde(default)]
    pub game_version: String,
    pub updated_at: String,
    pub source_note: String,
    pub flower_of_month: PikminFlowerInfo,
    pub events: Vec<PikminEventInfo>,
    pub event_mushrooms: Vec<PikminMushroomInfo>,
    pub decor_layers: Vec<PikminDecorLayer>,
    #[serde(default)]
    pub monthly_boost_pikmin: Vec<PikminMonthlyBoostItem>,
    #[serde(default)]
    pub monthly_calendar_boosts: Vec<PikminMonthlyCalendarEntry>,
    #[serde(default)]
    pub cave_guide: Option<PikminCaveGuideData>,
    #[serde(default)]
    pub non_event_mushrooms: Vec<PikminNonEventMushroom>,
    #[serde(default)]
    pub planting_tips: Vec<String>,
    #[serde(default)]
    pub heart_guide_tips: Vec<String>,
    #[serde(default)]
    pub roster_summary_note: String,
    #[serde(default)]
    pub custom_sections: Vec<PikminCustomSection>,
    #[serde(default)]
    pub antigravity_refresh_prompt: String,
}

const CURRENT_SCHEMA_VERSION: u8 = 6;

pub fn pikmin_store_path(repo_root: &Path) -> PathBuf {
    repo_root.join(".nina-sui").join("pikmin.json")
}

pub fn build_refresh_prompt(month: &str) -> String {
    format!(
        "請幫我上網查詢《Pikmin Bloom》（皮克敏 Bloom）{month} 最新官方公告，整理以下資訊並更新本專案的 `.nina-sui/pikmin.json`：\n1. 當月主花與當季 6 種花朵。\n2. 當月主打活動、重大更新與社群日詳細條列攻略（時間、任務機制、獎勵與實戰節奏）。\n3. 當月活動香菇與週末巨大場次資訊。\n4. 更新 `monthlyBoostPikmin`（本月限定加成皮克敏名單）與 Layer 1 Top 10 常態活動加成飾品的 `activeThisMonth` 標記。"
    )
}

pub fn default_monthly_calendar_boosts() -> Vec<PikminMonthlyCalendarEntry> {
    vec![
        PikminMonthlyCalendarEntry {
            month_num: 1,
            month_label: "1 月".to_string(),
            theme: "新年・冬季".to_string(),
            decors: vec![
                "跨年眼鏡".to_string(),
                "農曆新年飾品".to_string(),
                "冬季貼紙".to_string(),
                "連指手套".to_string(),
            ],
            note: "元旦與新春主力".to_string(),
        },
        PikminMonthlyCalendarEntry {
            month_num: 2,
            month_label: "2 月".to_string(),
            theme: "情人節".to_string(),
            decors: vec![
                "情人節貼紙".to_string(),
                "巧克力飾品".to_string(),
            ],
            note: "情人節限定加成".to_string(),
        },
        PikminMonthlyCalendarEntry {
            month_num: 3,
            month_label: "3 月".to_string(),
            theme: "早春".to_string(),
            decors: vec![
                "春季貼紙".to_string(),
                "逆轉花藝／盆栽".to_string(),
            ],
            note: "早春主題主力".to_string(),
        },
        PikminMonthlyCalendarEntry {
            month_num: 4,
            month_label: "4 月".to_string(),
            theme: "復活節".to_string(),
            decors: vec![
                "復活節彩蛋".to_string(),
                "兔耳彩蛋".to_string(),
            ],
            note: "每年 4 月固定回歸".to_string(),
        },
        PikminMonthlyCalendarEntry {
            month_num: 5,
            month_label: "5 月".to_string(),
            theme: "撲克・樂器".to_string(),
            decors: vec![
                "撲克牌系列".to_string(),
                "迷你樂器".to_string(),
            ],
            note: "春末主題系列".to_string(),
        },
        PikminMonthlyCalendarEntry {
            month_num: 6,
            month_label: "6 月".to_string(),
            theme: "初夏・出遊".to_string(),
            decors: vec![
                "夏日回憶拼圖".to_string(),
                "起司飾品".to_string(),
                "衝浪板鑰匙圈".to_string(),
            ],
            note: "初夏回憶與旅行".to_string(),
        },
        PikminMonthlyCalendarEntry {
            month_num: 7,
            month_label: "7 月".to_string(),
            theme: "盛夏冰品".to_string(),
            decors: vec![
                "經典冰淇淋".to_string(),
                "2024 冰淇淋".to_string(),
                "刨冰系列".to_string(),
            ],
            note: "每年 7 月必用冰品".to_string(),
        },
        PikminMonthlyCalendarEntry {
            month_num: 8,
            month_label: "8 月".to_string(),
            theme: "夏日祭・麻將".to_string(),
            decors: vec![
                "麻將牌系列".to_string(),
                "夏日貼紙".to_string(),
                "珊瑚飾品".to_string(),
            ],
            note: "麻將與海灘主題".to_string(),
        },
        PikminMonthlyCalendarEntry {
            month_num: 9,
            month_label: "9 月".to_string(),
            theme: "中秋・秋收".to_string(),
            decors: vec![
                "月餅飾品".to_string(),
                "德式香腸＆蝴蝶餅".to_string(),
                "秋日貼紙".to_string(),
            ],
            note: "中秋與秋收節慶".to_string(),
        },
        PikminMonthlyCalendarEntry {
            month_num: 10,
            month_label: "10 月".to_string(),
            theme: "萬聖節".to_string(),
            decors: vec![
                "南瓜燈".to_string(),
                "萬聖糖果".to_string(),
                "萬聖燈飾".to_string(),
                "彩繪玻璃".to_string(),
            ],
            note: "歷代萬聖全體加成".to_string(),
        },
        PikminMonthlyCalendarEntry {
            month_num: 11,
            month_label: "11 月".to_string(),
            theme: "週年慶".to_string(),
            decors: vec![
                "3 週年杯子蛋糕".to_string(),
                "4 週年花盒".to_string(),
                "5 週年玩具珠寶".to_string(),
                "週年點心".to_string(),
            ],
            note: "全年最大週年慶".to_string(),
        },
        PikminMonthlyCalendarEntry {
            month_num: 12,
            month_label: "12 月".to_string(),
            theme: "歲末佳節".to_string(),
            decors: vec![
                "手搖鈴".to_string(),
                "2025 裝飾".to_string(),
                "裝飾球".to_string(),
            ],
            note: "本月生效中！".to_string(),
        },
    ]
}

pub fn default_cave_guide() -> PikminCaveGuideData {
    PikminCaveGuideData {
        version_note: String::new(),
        rules: vec![
            PikminCaveRuleItem {
                badge: "會遇到什麼".to_string(),
                title: "皮克敏在洞窟中會遇到什麼情況？".to_string(),
                bullets: vec![
                    "派出至少 20 隻（系統分為最多 40 隻戰鬥組＋待機替補組），依地圖深度自動推進據點、對抗原生生物並開箱拿寶物（記入寶物圖鑑＋累積稀有飾品點數）。被擊倒絕不會死亡或消失，只會由待機組自動遞補並於結束後安全歸隊。".to_string(),
                ],
            },
            PikminCaveRuleItem {
                badge: "行進自動＆打怪手動".to_string(),
                title: "探索 1～3 天中，需要人為操作打原生生物／Boss 嗎？".to_string(),
                bullets: vec![
                    "採「據點間自動行進 ＋ 抵達原生生物／Boss 據點手動開戰」混合玩法！皮克敏在地下據點間會自動移動（數小時～1～3 天），抵達守護寶物的原生生物／Boss 時需手動點「GO」開戰 → 集氣按「Charge」突擊 → 怪物眼睛發光準備反擊時按「Whistle」吹哨召回閃避！".to_string(),
                ],
            },
            PikminCaveRuleItem {
                badge: "冷卻＆限制".to_string(),
                title: "什麼情況會冷卻？多久？洞中與冷卻期還能打菇嗎？".to_string(),
                bullets: vec![
                    "看完戰鬥結果領獎後，該批皮克敏立即休息 24 小時（僅新手免費「起始之地洞窟」免休）。在洞窟探索中（1～3 天）及領獎後 24h 休息期間，這批參戰皮克敏處於鎖定狀態，完全無法打蘑菇、探險、種花或再進洞窟。".to_string(),
                ],
            },
            PikminCaveRuleItem {
                badge: "冷卻期能幹嘛".to_string(),
                title: "冷卻期間可以幹嘛？洞穴有哪些入場限制？".to_string(),
                bullets: vec![
                    "改派「其他沒進洞窟的皮克敏」照常打菇、種花、探險或開別張洞窟地圖！入場限制：玩家達 Lv.20 解鎖、單隊最少 20 隻（總隊伍達 200+ 時戰鬥組最多 40 隻同時上場）。".to_string(),
                ],
            },
            PikminCaveRuleItem {
                badge: "明信片拿地圖".to_string(),
                title: "明信片拿地圖是什麼意思？觸發機率是多少？".to_string(),
                bullets: vec![
                    "通關練習洞後，探險／打菇／好友寄來的明信片會「隨機附帶」洞窟地圖（收件時務必點「接收」別誤刪）。官方未公開精確百分比，僅說明「收集滿前 3 張地圖之前機率較高」，之後回歸常態隨機。".to_string(),
                ],
            },
            PikminCaveRuleItem {
                badge: "稀有明信片真相".to_string(),
                title: "怎麼挑明信片送人較容易觸發？有「稀有明信片」嗎？".to_string(),
                bullets: vec![
                    "明信片本質都一樣，官方沒有「稀有明信片」等級或特定景點／圖案加權！每天多打蘑菇、做探險、跟好友互寄明信片衝「收件總次數」，就是最穩的拿地圖方法。".to_string(),
                ],
            },
        ],
        best_plays: vec![
            PikminCavePlayItem {
                step: "多久能打".to_string(),
                title: "每天會刷新嗎？拿到新明信片地圖能立刻打嗎？".to_string(),
                summary: "不會每天自動刷新！有地圖＋20 隻以上空閒皮克敏隨時都能開打。".to_string(),
                bullets: vec![
                    "收到新明信片附帶的地圖馬上就能開打，不用等隔天刷新。單一隊伍完整跑完「自動探索 1～3 天 ＋ 休息 24h」約 2～4 天一輪。".to_string(),
                ],
            },
            PikminCavePlayItem {
                step: "雙隊輪替".to_string(),
                title: "「雙隊輪替」是什麼意思？".to_string(),
                summary: "把「洞窟專用隊 A」與「日常打菇主力 B」分開，避免活動主力被鎖 2～4 天！".to_string(),
                bullets: vec![
                    "因為進洞探索（1～3 天）＋休息（24h）期間該批皮克敏無法打蘑菇，把高頻常駐地點隊分給 A 隊專門下洞窟，把當月奇異菇與屬性菇主力留在 B 隊打每日 3 場免費蘑菇與種花。".to_string(),
                ],
            },
            PikminCavePlayItem {
                step: "滿星打法".to_string(),
                title: "如何穩拿高星金寶箱與稀有飾品點數？".to_string(),
                summary: "出發前「同地點飾品＋滿金心 40 隻」＋ 據點手動三拍打 Boss！".to_string(),
                bullets: vec![
                    "① 出發前配隊：湊滿 40 隻戰鬥組＋待機替補，優先選同地點類別飾品與滿金心主力；② 抵達 Boss／原生生物據點後：點 GO 攻擊集氣 → 滿格發動 Charge 突擊 → 眼睛發光反擊前按 Whistle 吹哨召回無傷通關！".to_string(),
                ],
            },
        ],
    }
}

pub fn default_non_event_mushrooms() -> Vec<PikminNonEventMushroom> {
    vec![
        PikminNonEventMushroom {
            category: "elemental".to_string(),
            name: "🔥 火蘑菇（Fire）".to_string(),
            restriction: "嚴格僅限 紅皮克敏（他色無法上場）".to_string(),
            restriction_tone: "strict".to_string(),
            color_bonus: "紅皮克敏專屬（基礎 4 ＋ 屬性菇高倍率）".to_string(),
            drops: "紅色普通／當季紅色季節花蜜".to_string(),
            special_nectar: "中 4★ 1顆 / 大 4★ 2顆".to_string(),
        },
        PikminNonEventMushroom {
            category: "elemental".to_string(),
            name: "💧 水蘑菇（Water）".to_string(),
            restriction: "嚴格僅限 藍皮克敏（他色無法上場）".to_string(),
            restriction_tone: "strict".to_string(),
            color_bonus: "藍皮克敏專屬（基礎 3 ＋ 屬性菇高倍率）".to_string(),
            drops: "最稀缺「藍色普通／藍色季節花蜜」".to_string(),
            special_nectar: "中 4★ 1顆 / 大 4★ 2顆".to_string(),
        },
        PikminNonEventMushroom {
            category: "elemental".to_string(),
            name: "⚡ 電蘑菇（Electric）".to_string(),
            restriction: "嚴格僅限 黃皮克敏（他色無法上場）".to_string(),
            restriction_tone: "strict".to_string(),
            color_bonus: "黃皮克敏專屬（基礎 3 ＋ 屬性菇高倍率）".to_string(),
            drops: "黃色普通／當季黃色季節花蜜".to_string(),
            special_nectar: "中 4★ 1顆 / 大 4★ 2顆".to_string(),
        },
        PikminNonEventMushroom {
            category: "elemental".to_string(),
            name: "💎 水晶蘑菇（Crystal）".to_string(),
            restriction: "嚴格僅限 岩石皮克敏（他色無法上場）".to_string(),
            restriction_tone: "strict".to_string(),
            color_bonus: "岩皮克敏專屬（基礎 5 ＋ 屬性菇高倍率）".to_string(),
            drops: "白色／多色混合季節花蜜（可替代毒菇補白蜜！）".to_string(),
            special_nectar: "中 4★ 1顆 / 大 4★ 2顆".to_string(),
        },
        PikminNonEventMushroom {
            category: "elemental".to_string(),
            name: "☠️ 毒蘑菇（Poison）".to_string(),
            restriction: "嚴格僅限 白皮克敏（他色無法上場）".to_string(),
            restriction_tone: "strict".to_string(),
            color_bonus: "白皮克敏專屬（基礎 2 ＋ 屬性菇高倍率）".to_string(),
            drops: "白色／全色隨機季節花蜜（可避開不打）".to_string(),
            special_nectar: "中 4★ 1顆 / 大 4★ 2顆".to_string(),
        },
        PikminNonEventMushroom {
            category: "normal".to_string(),
            name: "🍄 紅／黃／藍一般菇".to_string(),
            restriction: "不限種類（同色 +12，非同色約 +3；紫／岩通用輸出高）".to_string(),
            restriction_tone: "flex".to_string(),
            color_bonus: "紅→紅菇 +12、黃→黃菇 +12、藍→藍菇 +12（比非同色多 +9）".to_string(),
            drops: "對應紅／黃／藍色普通＆季節花蜜".to_string(),
            special_nectar: "大菇 4★ 掉 1 顆".to_string(),
        },
        PikminNonEventMushroom {
            category: "normal".to_string(),
            name: "🍄 紫／粉／白／灰一般菇".to_string(),
            restriction: "不限種類（同色 +12，非同色約 +3；紫／岩通用輸出高）".to_string(),
            restriction_tone: "flex".to_string(),
            color_bonus: "紫→紫菇 +12、羽→粉菇 +12、白→白菇 +12、岩→灰菇 +12".to_string(),
            drops: "紫→藍/白蜜；粉→紅/白蜜；白/灰→白/混合蜜".to_string(),
            special_nectar: "大菇 4★ 掉 1 顆".to_string(),
        },
        PikminNonEventMushroom {
            category: "normal".to_string(),
            name: "🍄 棕一般菇（Brown）".to_string(),
            restriction: "不限種類（無棕色皮克敏，全色皆無 +12；直接派紫／岩最高攻）".to_string(),
            restriction_tone: "flex".to_string(),
            color_bonus: "無對應色（全色僅非同色約 +3）；紫基礎 6、岩基礎 5 輸出最強".to_string(),
            drops: "白／紅／黃／藍隨機普通與季節花蜜".to_string(),
            special_nectar: "大菇 4★ 掉 1 顆".to_string(),
        },
    ]
}

pub fn default_pikmin_data() -> PikminHubData {
    let month = "2026-12".to_string();
    PikminHubData {
        schema_version: CURRENT_SCHEMA_VERSION,
        month: month.clone(),
        game_version: "v134+ · 神秘洞窟版本".to_string(),
        updated_at: Utc::now().to_rfc3339(),
        source_note: "Pikmin Bloom 2026-12 最新版本情報與攻略".to_string(),
        flower_of_month: PikminFlowerInfo {
            name: "酢漿草（Wood Sorrel）".to_string(),
            colors: vec![
                "白色".to_string(),
                "黃色".to_string(),
                "紅色".to_string(),
                "藍色".to_string(),
            ],
            bonus_note: "頭頂開「酢漿草」打蘑菇單隻 +5（全隊最高 +200），出征前必餵！".to_string(),
            seasonal_flowers: vec![
                "酢漿草".to_string(),
                "聖誕紅".to_string(),
                "雪花蓮".to_string(),
                "鼠尾草".to_string(),
                "報春花".to_string(),
                "天竺葵".to_string(),
            ],
            image_url: "/pikmin/flower-wood-sorrel.jpg".to_string(),
            seasonal_flower_items: vec![
                PikminSeasonalFlower {
                    id: "fl-wood-sorrel".to_string(),
                    name: "酢漿草".to_string(),
                    art_key: "wood-sorrel".to_string(),
                    tag: "本月主花 +5".to_string(),
                },
                PikminSeasonalFlower {
                    id: "fl-poinsettia".to_string(),
                    name: "聖誕紅".to_string(),
                    art_key: "poinsettia".to_string(),
                    tag: "冬季季節花".to_string(),
                },
                PikminSeasonalFlower {
                    id: "fl-snowdrop".to_string(),
                    name: "雪花蓮".to_string(),
                    art_key: "snowdrop".to_string(),
                    tag: "冬季季節花".to_string(),
                },
                PikminSeasonalFlower {
                    id: "fl-salvia".to_string(),
                    name: "鼠尾草".to_string(),
                    art_key: "salvia".to_string(),
                    tag: "冬季季節花".to_string(),
                },
                PikminSeasonalFlower {
                    id: "fl-primrose".to_string(),
                    name: "報春花".to_string(),
                    art_key: "primrose".to_string(),
                    tag: "冬季季節花".to_string(),
                },
                PikminSeasonalFlower {
                    id: "fl-geranium".to_string(),
                    name: "天竺葵".to_string(),
                    art_key: "geranium".to_string(),
                    tag: "冬季季節花".to_string(),
                },
            ],
        },
        events: vec![
            PikminEventInfo {
                id: "evt-2026-12-holiday".to_string(),
                title: "歲末佳節：全新「手搖鈴」飾品".to_string(),
                badge: "主打活動".to_string(),
                start_date: "2026-12-01".to_string(),
                end_date: "2026-12-31".to_string(),
                status: "active".to_string(),
                summary: "全新 8 色手搖鈴登場＋復刻 2025 裝飾與裝飾球，集雪花球換花苗。".to_string(),
                highlights: vec![
                    "全新 8 色「手搖鈴」：奇異蘑菇 S+ 最強戰力".to_string(),
                    "階段中央大花綻放保底 1 顆金色花苗".to_string(),
                    "收集雪花球兌換復刻「2025 裝飾／裝飾球」與佳節服裝".to_string(),
                ],
                featured_decors: vec![
                    "手搖鈴（8 色）".to_string(),
                    "2025 裝飾".to_string(),
                    "裝飾球".to_string(),
                ],
                rewards: vec![
                    "手搖鈴金苗".to_string(),
                    "雪花球".to_string(),
                    "佳節 Mii 服裝".to_string(),
                ],
                image_url: "/pikmin/pikmin-handbell.jpg".to_string(),
                detail_sections: vec![
                    PikminEventDetailSection {
                        heading: "活動時間與焦點飾品".to_string(),
                        items: vec![
                            "期間：2026/12/01（二）00:00 ～ 2026/12/31（四）23:59 全月開放。".to_string(),
                            "全新飾品：「手搖鈴（Handbell）」共 8 色（紅、黃、藍、紫、白、羽翅、岩石、冰凍），為本月奇異蘑菇最高 S+ 輸出主力。".to_string(),
                            "復刻飾品：「2025 裝飾（2025 Ornament）」與「裝飾球（Ball Ornament，不含冰凍）」同步回歸，享有高復刻加成。".to_string(),
                        ],
                    },
                    PikminEventDetailSection {
                        heading: "階段任務、保底與入場券重點".to_string(),
                        items: vec![
                            "每完成 1 項活動挑戰任務可轉盤抽獎，隨機取得雪花球（Snow Globes）、手搖鈴花苗、季節花瓣或道具。".to_string(),
                            "每通關一整個 Stage 並讓中央大花綻放，保底必得 1 顆手搖鈴金色花苗（8 色隨機，不保證不重複）。".to_string(),
                            "高級活動入場券：每過一階額外送季節花蜜；通關 Stage 4 可「自選指定顏色」手搖鈴金苗（12/1–12/7 早鳥加贈雪花球）。".to_string(),
                        ],
                    },
                    PikminEventDetailSection {
                        heading: "每日推進實戰節奏".to_string(),
                        items: vec![
                            "開局手搖鈴數量還少時，先用去年囤的「2025 裝飾／裝飾球」撐起奇異蘑菇主力隊伍。".to_string(),
                            "平日 3 次免費場打一般奇異蘑菇補雪花球與冬季花蜜；週末全部集中打「巨大奇異蘑菇」＋每日 3 次大聲公揪好友衝星等。".to_string(),
                            "出征前全隊先餵食 1 顆「酢漿草花蜜」，讓頭頂開花再上陣，可額外多賺最高 +200 團隊戰力。".to_string(),
                        ],
                    },
                ],
            },
            PikminEventInfo {
                id: "evt-2026-12-secret-caves".to_string(),
                title: "常駐新玩法「神秘洞窟」上線".to_string(),
                badge: "重大更新".to_string(),
                start_date: "2026-12-09".to_string(),
                end_date: "常駐開放".to_string(),
                status: "upcoming".to_string(),
                summary: "Lv.20 解鎖地下探險與原生生物戰鬥，收集寶物登錄寶物圖鑑。".to_string(),
                highlights: vec![
                    "Lv.20 解鎖，明信片旁新增「神秘洞窟」分頁與練習地圖".to_string(),
                    "至少派出 20 隻（戰鬥最多 40 隻輪替），同地點類別大幅加分".to_string(),
                    "不會永久死亡！收集高 Sparklium 寶物可賺稀有飾品點數".to_string(),
                ],
                featured_decors: vec!["對應洞窟地點飾品＋高友誼主力".to_string()],
                rewards: vec![
                    "寶物圖鑑".to_string(),
                    "Sparklium 稀有飾品點數".to_string(),
                ],
                image_url: "/pikmin/event-secret-caves.jpg".to_string(),
                detail_sections: vec![
                    PikminEventDetailSection {
                        heading: "解鎖條件與洞窟地圖來源".to_string(),
                        items: vec![
                            "開放時間：2026/12/09（三）UTC 01:00（台灣時間 09:00）起永久常駐。".to_string(),
                            "解鎖門檻：玩家達 Lv.20 以上，於「明信片」旁開啟「神秘洞窟」分頁，首發免費領取「起始之地洞窟（Starting Grounds Cave）」練習地圖。".to_string(),
                            "地圖取得：皮克敏探險帶回或好友寄來的明信片有機率附帶洞窟地圖（點擊領取）；連動《Pikmin 4 Switch 2 Edition》也能解鎖額外地圖。".to_string(),
                        ],
                    },
                    PikminEventDetailSection {
                        heading: "組隊策略與地下戰鬥技巧".to_string(),
                        items: vec![
                            "隊伍門檻：至少派出 20 隻皮克敏，派出越多可深入越底層（戰鬥最多 40 隻分為場上＋候補輪替）。".to_string(),
                            "地點類別匹配：派出與該洞窟主題相符的地點飾品（如餐廳、公園、水邊、咖啡廳）＋高友誼心數，戰鬥效率顯著提升。".to_string(),
                            "組隊自動戰鬥：出發後全程非同步自動探索與自動戰鬥（無須中途手動操作），場上皮克敏被打退時由待機組自動遞補。".to_string(),
                            "安全機制：皮克敏絕對不會死亡或消失！探索期間（1～3 天）及看完結果領獎後的 24 小時休息期間，該批參戰皮克敏無法打蘑菇、探險或種花（練習洞免休）。".to_string(),
                        ],
                    },
                    PikminEventDetailSection {
                        heading: "寶箱、Sparklium 與圖鑑收益".to_string(),
                        items: vec![
                            "快速通關與高技巧評價可拿高星等，提升寶箱升級出高價值「亮晶晶能量（Sparklium）」寶物的機率。".to_string(),
                            "收集對應類別的高 Sparklium 寶物，可額外獲得該地點的「稀有飾品點數（Rare Decor Points）」。".to_string(),
                            "所有出土寶物皆永久紀錄於全新「寶物圖鑑（Treasure Catalog）」，含首次發現日期與關聯明信片。".to_string(),
                        ],
                    },
                ],
            },
            PikminEventInfo {
                id: "evt-2026-12-community-day".to_string(),
                title: "12 月社群日：酢漿草盛開日".to_string(),
                badge: "社群日".to_string(),
                start_date: "2026-12-12".to_string(),
                end_date: "2026-12-13".to_string(),
                status: "upcoming".to_string(),
                summary: "種普通花瓣 100% 開酢漿草大花，單日 10,000 步拿限定徽章。".to_string(),
                highlights: vec![
                    "巨大花朵種一般花瓣 100% 必開「酢漿草」".to_string(),
                    "單日步數達 10,000 步領取 12 月酢漿草限定徽章".to_string(),
                    "趁這兩天刷滿最稀缺的「藍色酢漿草」花蜜".to_string(),
                ],
                featured_decors: vec!["頭戴酢漿草的全體皮克敏".to_string()],
                rewards: vec![
                    "12 月酢漿草徽章".to_string(),
                    "四色酢漿草果實花蜜".to_string(),
                ],
                image_url: "/pikmin/flower-wood-sorrel.jpg".to_string(),
                detail_sections: vec![
                    PikminEventDetailSection {
                        heading: "活動時間與核心規則".to_string(),
                        items: vec![
                            "期間：2026/12/12（六）～ 2026/12/13（日）週末兩日全天。".to_string(),
                            "大花保底機制：於巨大花朵周圍種植一般普通花瓣，必定 100% 綻放本月主花「酢漿草」（紅／黃／藍／白）。".to_string(),
                            "徽章條件：兩天內任選單日走滿 10,000 步即獲「2026 年 12 月酢漿草社群日徽章」。".to_string(),
                        ],
                    },
                    PikminEventDetailSection {
                        heading: "行前準備與雙倍花瓣攻略".to_string(),
                        items: vec![
                            "事前先清出花蜜與花瓣背包空間，並將普通紅／黃／藍／白花瓣補滿。".to_string(),
                            "鎖定尚未綻放的巨大花朵繞外圈開大花，優先收滿最難取得的「藍色酢漿草」果實。".to_string(),
                            "餵食酢漿草花蜜前，務必先讓皮克敏變成「花苞」狀態再餵，可立刻採收 2 倍花瓣，整個月打蘑菇與解種花任務直接無痛通關！".to_string(),
                        ],
                    },
                ],
            },
        ],
        event_mushrooms: vec![
            PikminMushroomInfo {
                id: "mush-bizarre-regular".to_string(),
                name: "奇異蘑菇（平日全月常駐）".to_string(),
                mushroom_type: "event".to_string(),
                schedule: "12/01 ~ 12/31 全月".to_string(),
                bullhorn_limit: "平日 1 次 / 日".to_string(),
                drops: vec![
                    "神秘箱（雪花球、季節花瓣、花苗）".to_string(),
                    "冬季季節果實（酢漿草等 6 種花蜜）".to_string(),
                ],
                strongest_decors: vec![
                    "手搖鈴（S+）".to_string(),
                    "2025 裝飾（A+）".to_string(),
                    "裝飾球（A）".to_string(),
                ],
                strategy_tips: vec![
                    "優先上陣手搖鈴＋復刻聖誕飾品，單隻加成遠超滿心常駐款".to_string(),
                    "出征前全隊先餵「酢漿草」花蜜，頭頂開花額外 +5/隻".to_string(),
                ],
                image_url: "/pikmin/mushroom-bizarre.jpg".to_string(),
            },
            PikminMushroomInfo {
                id: "mush-bizarre-giant".to_string(),
                name: "巨大奇異蘑菇（週末限定）".to_string(),
                mushroom_type: "giant_event".to_string(),
                schedule: "12/5-6、12/12-13、12/19-20、12/26-27".to_string(),
                bullhorn_limit: "週末提升至 3 次 / 日".to_string(),
                drops: vec![
                    "稀有神秘箱（必掉大量雪花球與稀缺獎勵）".to_string(),
                    "大型冬季酢漿草果實".to_string(),
                ],
                strongest_decors: vec![
                    "手搖鈴（S+ 核心）".to_string(),
                    "2025 裝飾＋裝飾球（副主力）".to_string(),
                ],
                strategy_tips: vec![
                    "週末 3 次免費次數全留給巨大奇異蘑菇，雪花球效率最高".to_string(),
                    "善用每日 3 次大聲公揪滿好友合打，穩衝高星等拿大顆果實".to_string(),
                ],
                image_url: "/pikmin/mushroom-bizarre.jpg".to_string(),
            },
        ],
        // Layer 1：已排除 1～12 月固定月曆加成款 → 精選「全年常駐高工作力＋稀有飾品線＋高頻洞窟＋不定期復刻」Top 10
        decor_layers: vec![PikminDecorLayer {
            layer: 1,
            tier_code: "Top 10 · 常駐核心".to_string(),
            title: "非月曆常駐高工作力 Top 10".to_string(),
            criterion_code: 1,
            criterion_label: "已排除 1～12 月節慶款・聚焦洞窟＋稀有線＋跨季主力".to_string(),
            description: "1～12 月節慶加成請看上方行事曆；以下 10 款為全年常駐最值得滿金心投資的非節慶核心戰力。".to_string(),
            accent_color: "#059669".to_string(),
            items: vec![
                PikminDecorEntry {
                    id: "d-rare-restaurant".to_string(),
                    rank: Some(1),
                    name: "餐廳（主廚帽・稀有線）".to_string(),
                    subtitle: "紅／黃／藍稀有主廚帽 ＋ 全色常駐".to_string(),
                    bonus_power_label: "洞窟超高頻 ＋ 稀有飾品點數".to_string(),
                    active_this_month: false,
                    obtain_hint: "餐廳地標探測器／洞窟寶箱".to_string(),
                    tags: vec!["稀有線".to_string(), "洞窟T0".to_string()],
                    owned: false,
                    note: "紅黃藍三色有閃亮稀有款，洞窟與屬性菇雙棲。".to_string(),
                    art_key: "anniversary".to_string(),
                    image_url: None,
                },
                PikminDecorEntry {
                    id: "d-rare-cafe".to_string(),
                    rank: Some(2),
                    name: "咖啡廳（咖啡杯・稀有線）".to_string(),
                    subtitle: "全 8 色涵蓋 ＋ 閃亮稀有款".to_string(),
                    bonus_power_label: "城市最高頻洞窟 ＋ 屬性共格".to_string(),
                    active_this_month: false,
                    obtain_hint: "咖啡店地標探測器".to_string(),
                    tags: vec!["稀有線".to_string(), "洞窟T0".to_string()],
                    owned: false,
                    note: "最容易刷滿全色金心，兼任五色屬性蘑菇主力。".to_string(),
                    art_key: "ice-cream".to_string(),
                    image_url: None,
                },
                PikminDecorEntry {
                    id: "d-rare-waterside".to_string(),
                    rank: Some(3),
                    name: "水邊（魚餌・稀有線）".to_string(),
                    subtitle: "水邊釣魚飾品 ＋ 稀有升級線".to_string(),
                    bonus_power_label: "水蘑菇滿編 ＋ 水邊洞窟".to_string(),
                    active_this_month: false,
                    obtain_hint: "河岸／湖泊／溪流地標".to_string(),
                    tags: vec!["稀有線".to_string(), "水菇必備".to_string()],
                    owned: false,
                    note: "養藍皮克敏滿編首選，穩定刷稀缺藍色花蜜。".to_string(),
                    art_key: "puzzle".to_string(),
                    image_url: None,
                },
                PikminDecorEntry {
                    id: "d-rare-bakery".to_string(),
                    rank: Some(4),
                    name: "麵包店（法棍・稀有線）".to_string(),
                    subtitle: "麵包飾品 ＋ 稀有飾品點數線".to_string(),
                    bonus_power_label: "高頻城市洞窟 ＋ Sparklium".to_string(),
                    active_this_month: false,
                    obtain_hint: "烘焙坊／麵包店地標".to_string(),
                    tags: vec!["稀有線".to_string(), "洞窟主力".to_string()],
                    owned: false,
                    note: "洞窟地圖常見主題，紫／岩滿金心效益高。".to_string(),
                    art_key: "easter".to_string(),
                    image_url: None,
                },
                PikminDecorEntry {
                    id: "d-rare-salon".to_string(),
                    rank: Some(5),
                    name: "美髮沙龍（剪刀／梳子・稀有線）".to_string(),
                    subtitle: "沙龍造型 ＋ 稀有升級線".to_string(),
                    bonus_power_label: "日常極易取得 ＋ 洞窟加成".to_string(),
                    active_this_month: false,
                    obtain_hint: "街區美髮店地標".to_string(),
                    tags: vec!["稀有線".to_string(), "好集齊".to_string()],
                    owned: false,
                    note: "市區密度高，最快衝滿稀有等級與全色陣容。".to_string(),
                    art_key: "rotation".to_string(),
                    image_url: None,
                },
                PikminDecorEntry {
                    id: "d-rare-station".to_string(),
                    rank: Some(6),
                    name: "車站（車票／紙火車・稀有線）".to_string(),
                    subtitle: "通勤火車票 ＋ 稀有飾品線".to_string(),
                    bonus_power_label: "通勤穩刷 ＋ 交通洞窟".to_string(),
                    active_this_month: false,
                    obtain_hint: "捷運／火車站地標".to_string(),
                    tags: vec!["稀有線".to_string(), "通勤必備".to_string()],
                    owned: false,
                    note: "每天上下班順手補苗，容易養出滿金心主力。".to_string(),
                    art_key: "mahjong".to_string(),
                    image_url: None,
                },
                PikminDecorEntry {
                    id: "d-rare-supermarket".to_string(),
                    rank: Some(7),
                    name: "超市（香蕉／香菇・稀有線）".to_string(),
                    subtitle: "香蕉稀有線 ＋ 超市全色".to_string(),
                    bonus_power_label: "日常高頻 ＋ 紫／岩輸出".to_string(),
                    active_this_month: false,
                    obtain_hint: "超市／賣場地標".to_string(),
                    tags: vec!["稀有線".to_string(), "常駐核心".to_string()],
                    owned: false,
                    note: "採買順路即拿，香蕉線解鎖稀有飾品點數。".to_string(),
                    art_key: "easter".to_string(),
                    image_url: None,
                },
                PikminDecorEntry {
                    id: "d-rare-park".to_string(),
                    rank: Some(8),
                    name: "公園（四葉草・稀有線）".to_string(),
                    subtitle: "三葉草 ＋ 稀有四葉草".to_string(),
                    bonus_power_label: "公園洞窟 ＋ 偶發綠菇加成".to_string(),
                    active_this_month: false,
                    obtain_hint: "公園地標（稀有四葉草）".to_string(),
                    tags: vec!["稀有線".to_string(), "四葉草".to_string()],
                    owned: false,
                    note: "四葉草款稀有度高，綠系／公園洞窟戰力強。".to_string(),
                    art_key: "wood-sorrel".to_string(),
                    image_url: None,
                },
                PikminDecorEntry {
                    id: "d-hanafuda".to_string(),
                    rank: Some(9),
                    name: "花牌（Hanafuda 不定期復刻）".to_string(),
                    subtitle: "Vol.1 / Vol.2 經典花札".to_string(),
                    bonus_power_label: "跨月份不定期高頻復刻加成".to_string(),
                    active_this_month: false,
                    obtain_hint: "特別主題與跨季復刻花苗".to_string(),
                    tags: vec!["不定期復刻".to_string(), "高出場率".to_string()],
                    owned: false,
                    note: "不綁死單一月份，一年多次被拉回當副主力。".to_string(),
                    art_key: "hanafuda".to_string(),
                    image_url: None,
                },
                PikminDecorEntry {
                    id: "d-chess-fingerboard".to_string(),
                    rank: Some(10),
                    name: "西洋棋／手指滑板／球鞋鑰匙圈".to_string(),
                    subtitle: "跨季不定期復刻輪替池".to_string(),
                    bonus_power_label: "淡季月份高頻返場補位".to_string(),
                    active_this_month: false,
                    obtain_hint: "淡季特別挑戰與復刻任務".to_string(),
                    tags: vec!["不定期復刻".to_string(), "輪替池".to_string()],
                    owned: false,
                    note: "非大節日月份最常臨時返場的副加成常客。".to_string(),
                    art_key: "rotation".to_string(),
                    image_url: None,
                },
            ],
        }],
        // 與上方「1～12 月必加成行事曆」結合呈現之當月主力清單
        monthly_boost_pikmin: vec![
            PikminMonthlyBoostItem {
                id: "mb-handbell".to_string(),
                name: "手搖鈴（Handbell）".to_string(),
                tier: "S+ 本月最強".to_string(),
                bonus_label: "奇異蘑菇最高加成（全新 8 色）".to_string(),
                obtain_hint: "12 月活動挑戰／中央大花金苗".to_string(),
                art_key: "handbell".to_string(),
                image_url: Some("/pikmin/pikmin-handbell.jpg".to_string()),
            },
            PikminMonthlyBoostItem {
                id: "mb-2025-ornament".to_string(),
                name: "2025 裝飾（2025 Ornament）".to_string(),
                tier: "A+ 高額復刻".to_string(),
                bonus_label: "奇異蘑菇高額復刻加成".to_string(),
                obtain_hint: "雪花球兌換／去年留存".to_string(),
                art_key: "christmas".to_string(),
                image_url: Some("/pikmin/pikmin-ornaments.jpg".to_string()),
            },
            PikminMonthlyBoostItem {
                id: "mb-ball-ornament".to_string(),
                name: "裝飾球（Ball Ornament）".to_string(),
                tier: "A 復刻副主力".to_string(),
                bonus_label: "奇異蘑菇復刻加成（不含冰凍）".to_string(),
                obtain_hint: "雪花球兌換／歷年留存".to_string(),
                art_key: "ball-ornament".to_string(),
                image_url: Some("/pikmin/pikmin-ornaments.jpg".to_string()),
            },
            PikminMonthlyBoostItem {
                id: "mb-wood-sorrel-head".to_string(),
                name: "頭戴「酢漿草」的全體皮克敏".to_string(),
                tier: "全體 +5 疊加".to_string(),
                bonus_label: "單隻 +5（全隊 40 隻 +200）".to_string(),
                obtain_hint: "出征前餵酢漿草花蜜".to_string(),
                art_key: "wood-sorrel".to_string(),
                image_url: Some("/pikmin/flower-wood-sorrel.jpg".to_string()),
            },
        ],
        monthly_calendar_boosts: default_monthly_calendar_boosts(),
        cave_guide: Some(default_cave_guide()),
        non_event_mushrooms: default_non_event_mushrooms(),
        planting_tips: vec![
            "滿編 40 隻：同樣花瓣種植面積最大".to_string(),
            "直線／大圈走：5m 格冷卻 5 分鐘，原地繞圈會空燒花瓣".to_string(),
            "速度 ≤ 20 km/h：快走／慢跑／單車最佳，超速停止種花".to_string(),
            "花苞餵稀有蜜：採收 2 倍花瓣；大花圈內目標花過半（>160 朵）保底開花".to_string(),
        ],
        heart_guide_tips: vec![
            "紅心 1～4 顆每顆 +1；金心 5～8 顆每顆 +4（滿 8 心共 +20）".to_string(),
            "種花結算會加愛心（隊伍中皮克敏每 24h 觸發 1 次）；單純走路不直接加心（只孵苗與讓葉子長回花苞）".to_string(),
            "切忌餵到第 6 次「光頭」：第 5 次享 +10 好感爆發，第 6 次僅 +1 且會鎖住無法餵蜜（斷掉 2h 免費重置循環）、打蘑菇頭頂加成變 +0".to_string(),
            "每日 3 場免費蘑菇（+3 好感/場）優先派 T0 紫／五色屬性主力；特殊愛心花蜜（+53 = 1 紅心）只灌 T0 主力".to_string(),
        ],
        roster_summary_note: "300 格精簡白／羽（避毒菇）：紫65 紅45 藍45 岩45 黃40 羽20 白15 冰/彈性25".to_string(),
        custom_sections: Vec::new(),
        antigravity_refresh_prompt: build_refresh_prompt(&month),
    }
}

fn pikmin_file_stamp(path: &Path) -> Option<(u64, u128)> {
    let meta = fs::metadata(path).ok()?;
    let mtime = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    Some((meta.len(), mtime))
}

static PIKMIN_MEM_CACHE: std::sync::OnceLock<
    std::sync::RwLock<std::collections::HashMap<PathBuf, (u64, u128, PikminHubData)>>,
> = std::sync::OnceLock::new();

fn pikmin_cache(
) -> &'static std::sync::RwLock<std::collections::HashMap<PathBuf, (u64, u128, PikminHubData)>> {
    PIKMIN_MEM_CACHE.get_or_init(|| std::sync::RwLock::new(std::collections::HashMap::new()))
}

pub fn load_pikmin_data(repo_root: &Path) -> PikminHubData {
    let path = pikmin_store_path(repo_root);
    let stamp = pikmin_file_stamp(&path);
    if let Some((len, mtime)) = stamp {
        if let Ok(guard) = pikmin_cache().read() {
            if let Some((c_len, c_mtime, cached)) = guard.get(&path) {
                if *c_len == len && *c_mtime == mtime {
                    return cached.clone();
                }
            }
        }
    }

    let mut data = if path.is_file() {
        let parsed = fs::read_to_string(&path)
            .ok()
            .and_then(|raw| serde_json::from_str::<PikminHubData>(&raw).ok());

        match parsed {
            Some(existing) if existing.schema_version >= CURRENT_SCHEMA_VERSION => existing,
            Some(legacy) => {
                // 自動無痛升級舊版 5 Layer JSON -> 新版 Layer 1 Top 10 + 本月加成 + 圖片與攻略，同時保留既有已收藏狀態
                let owned_ids: HashSet<String> = legacy
                    .decor_layers
                    .iter()
                    .flat_map(|l| l.items.iter())
                    .filter(|it| it.owned)
                    .map(|it| it.id.clone())
                    .collect();
                let mut upgraded = default_pikmin_data();
                for layer in &mut upgraded.decor_layers {
                    for item in &mut layer.items {
                        if owned_ids.contains(&item.id) {
                            item.owned = true;
                        }
                    }
                }
                let _ = save_pikmin_data(repo_root, upgraded.clone());
                upgraded
            }
            None => {
                let seeded = default_pikmin_data();
                let _ = save_pikmin_data(repo_root, seeded.clone());
                seeded
            }
        }
    } else {
        let seeded = default_pikmin_data();
        let _ = save_pikmin_data(repo_root, seeded.clone());
        seeded
    };

    if data.antigravity_refresh_prompt.trim().is_empty() {
        data.antigravity_refresh_prompt = build_refresh_prompt(&data.month);
    }
    if data.monthly_calendar_boosts.is_empty() {
        data.monthly_calendar_boosts = default_monthly_calendar_boosts();
    }
    if data.cave_guide.is_none() {
        data.cave_guide = Some(default_cave_guide());
    }
    if data.non_event_mushrooms.is_empty() {
        data.non_event_mushrooms = default_non_event_mushrooms();
    }
    if let Some((len, mtime)) = pikmin_file_stamp(&path) {
        if let Ok(mut guard) = pikmin_cache().write() {
            guard.insert(path, (len, mtime, data.clone()));
        }
    }
    data
}

pub fn save_pikmin_data(
    repo_root: &Path,
    mut data: PikminHubData,
) -> Result<PikminHubData, String> {
    if data.decor_layers.is_empty() {
        return Err("飾品工作力排行榜至少需保留 Layer 1（Top 10）".to_string());
    }
    data.schema_version = CURRENT_SCHEMA_VERSION;
    data.month = if data.month.trim().is_empty() {
        "2026-12".to_string()
    } else {
        data.month.trim().to_string()
    };
    data.updated_at = Utc::now().to_rfc3339();
    data.antigravity_refresh_prompt = build_refresh_prompt(&data.month);

    let path = pikmin_store_path(repo_root);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("建立資料目錄失敗：{e}"))?;
    }
    // Compact JSON 縮小體積並加快讀寫
    let json =
        serde_json::to_string(&data).map_err(|e| format!("序列化皮克敏資料失敗：{e}"))?;
    fs::write(&path, json).map_err(|e| format!("寫入皮克敏資料失敗：{e}"))?;
    if let Some((len, mtime)) = pikmin_file_stamp(&path) {
        if let Ok(mut guard) = pikmin_cache().write() {
            guard.insert(path, (len, mtime, data.clone()));
        }
    }
    Ok(data)
}

pub fn reset_pikmin_data(repo_root: &Path) -> Result<PikminHubData, String> {
    save_pikmin_data(repo_root, default_pikmin_data())
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PikminGeminiRefreshRequest {
    #[serde(default)]
    pub month: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PikminGeminiRefreshResponse {
    pub ok: bool,
    pub mode: String,
    pub model: String,
    pub message: String,
    pub data: PikminHubData,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PikminMonthlyPatch {
    #[serde(default)]
    month: Option<String>,
    #[serde(default)]
    game_version: Option<String>,
    #[serde(default)]
    source_note: Option<String>,
    #[serde(default)]
    flower_of_month: Option<PikminFlowerInfo>,
    #[serde(default)]
    events: Vec<PikminEventInfo>,
    #[serde(default)]
    event_mushrooms: Vec<PikminMushroomInfo>,
    #[serde(default)]
    monthly_boost_pikmin: Vec<PikminMonthlyBoostItem>,
    #[serde(default)]
    monthly_calendar_boosts: Vec<PikminMonthlyCalendarEntry>,
    #[serde(default)]
    top10_decors: Vec<PikminDecorEntry>,
    #[serde(default)]
    cave_guide: Option<PikminCaveGuideData>,
    #[serde(default)]
    non_event_mushrooms: Vec<PikminNonEventMushroom>,
    #[serde(default)]
    planting_tips: Vec<String>,
    #[serde(default)]
    heart_guide_tips: Vec<String>,
    #[serde(default)]
    roster_summary_note: Option<String>,
    #[serde(default)]
    custom_sections: Option<Vec<PikminCustomSection>>,
}

fn extract_json_slice(raw: &str) -> Option<&str> {
    let trimmed = raw.trim();
    if let Some(idx) = trimmed.find("```json") {
        let after = &trimmed[idx + 7..];
        if let Some(end) = after.find("```") {
            let block = after[..end].trim();
            if block.starts_with('{') && block.ends_with('}') {
                return Some(block);
            }
        }
    }
    if let (Some(start), Some(end)) = (trimmed.find('{'), trimmed.rfind('}')) {
        if end > start {
            return Some(&trimmed[start..=end]);
        }
    }
    None
}

/// 將 Gemini 依需求或遊戲最新版本回傳的 JSON 補丁合併至全部 6 大分頁，同時保留既有「已收藏」勾選狀態
pub fn apply_monthly_patch(
    mut existing: PikminHubData,
    raw_reply: &str,
    target_month: &str,
) -> Result<PikminHubData, String> {
    let json_slice = extract_json_slice(raw_reply)
        .ok_or_else(|| "Gemini 回應未包含有效的 JSON 格式，未變更既有資料".to_string())?;
    let patch: PikminMonthlyPatch = serde_json::from_str(json_slice)
        .map_err(|e| format!("解析 Gemini 更新 JSON 失敗：{e}"))?;

    let has_any_change = patch.flower_of_month.is_some()
        || !patch.events.is_empty()
        || !patch.event_mushrooms.is_empty()
        || !patch.monthly_boost_pikmin.is_empty()
        || !patch.monthly_calendar_boosts.is_empty()
        || !patch.top10_decors.is_empty()
        || patch.cave_guide.is_some()
        || !patch.non_event_mushrooms.is_empty()
        || !patch.planting_tips.is_empty()
        || !patch.heart_guide_tips.is_empty()
        || patch
            .roster_summary_note
            .as_deref()
            .map(str::trim)
            .is_some_and(|s| !s.is_empty())
        || patch.custom_sections.is_some()
        || patch
            .game_version
            .as_deref()
            .map(str::trim)
            .is_some_and(|s| !s.is_empty())
        || patch
            .month
            .as_deref()
            .map(str::trim)
            .is_some_and(|s| !s.is_empty());

    if !has_any_change {
        return Err("補丁缺少可更新的皮克敏欄位，未變更既有資料".to_string());
    }

    let next_month = patch
        .month
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(target_month)
        .to_string();
    existing.month = next_month.clone();

    if let Some(ver) = patch
        .game_version
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        existing.game_version = ver.to_string();
    }

    if let Some(note) = patch
        .source_note
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        existing.source_note = note.to_string();
    } else {
        existing.source_note = format!("Pikmin Bloom {next_month} 最新版本情報（由 Gemini 更新）");
    }

    if let Some(mut flower) = patch.flower_of_month {
        if flower.image_url.trim().is_empty() {
            flower.image_url = existing.flower_of_month.image_url.clone();
        }
        if flower.colors.is_empty() {
            flower.colors = vec![
                "白色".to_string(),
                "黃色".to_string(),
                "紅色".to_string(),
                "藍色".to_string(),
            ];
        }
        if flower.seasonal_flower_items.is_empty() && !flower.seasonal_flowers.is_empty() {
            let art_keys = [
                "wood-sorrel",
                "poinsettia",
                "snowdrop",
                "salvia",
                "primrose",
                "geranium",
            ];
            flower.seasonal_flower_items = flower
                .seasonal_flowers
                .iter()
                .enumerate()
                .map(|(i, name)| PikminSeasonalFlower {
                    id: format!("sf-{}", i + 1),
                    name: name.clone(),
                    art_key: art_keys[i % art_keys.len()].to_string(),
                    tag: if i == 0 {
                        "本月主花 +5".to_string()
                    } else {
                        "當季花蜜".to_string()
                    },
                })
                .collect();
        }
        existing.flower_of_month = flower;
    }

    if !patch.events.is_empty() {
        existing.events = patch
            .events
            .into_iter()
            .enumerate()
            .map(|(idx, mut evt)| {
                if evt.id.trim().is_empty() {
                    evt.id = format!("evt-{next_month}-{}", idx + 1);
                }
                if evt.image_url.trim().is_empty() {
                    evt.image_url = if evt.badge.contains("社群") || evt.title.contains("社群日") {
                        "/pikmin/flower-wood-sorrel.jpg".to_string()
                    } else if evt.title.contains("洞窟") {
                        "/pikmin/event-secret-caves.jpg".to_string()
                    } else {
                        "/pikmin/pikmin-handbell.jpg".to_string()
                    };
                }
                if evt.status.trim().is_empty() {
                    evt.status = "active".to_string();
                }
                evt
            })
            .collect();
    }

    if !patch.event_mushrooms.is_empty() {
        existing.event_mushrooms = patch
            .event_mushrooms
            .into_iter()
            .enumerate()
            .map(|(idx, mut m)| {
                if m.id.trim().is_empty() {
                    m.id = format!("mush-{next_month}-{}", idx + 1);
                }
                if m.image_url.trim().is_empty() {
                    m.image_url = "/pikmin/mushroom-bizarre.jpg".to_string();
                }
                if m.mushroom_type.trim().is_empty() {
                    m.mushroom_type = if m.name.contains("巨大") {
                        "giant_event".to_string()
                    } else {
                        "event".to_string()
                    };
                }
                m
            })
            .collect();
    }

    if !patch.monthly_boost_pikmin.is_empty() {
        existing.monthly_boost_pikmin = patch
            .monthly_boost_pikmin
            .into_iter()
            .enumerate()
            .map(|(idx, mut mb)| {
                if mb.id.trim().is_empty() {
                    mb.id = format!("mb-{next_month}-{}", idx + 1);
                }
                if mb.art_key.trim().is_empty() {
                    mb.art_key = "handbell".to_string();
                }
                mb
            })
            .collect();
    }

    if patch.monthly_calendar_boosts.len() == 12 {
        existing.monthly_calendar_boosts = patch.monthly_calendar_boosts;
    }

    if !patch.top10_decors.is_empty() {
        let owned_keys: HashSet<String> = existing
            .decor_layers
            .iter()
            .flat_map(|l| l.items.iter())
            .filter(|it| it.owned)
            .flat_map(|it| [it.id.clone(), it.name.clone()])
            .collect();
        let updated_items: Vec<PikminDecorEntry> = patch
            .top10_decors
            .into_iter()
            .enumerate()
            .map(|(idx, mut it)| {
                if it.id.trim().is_empty() {
                    it.id = format!("d-top-{}", idx + 1);
                }
                if it.rank.is_none() {
                    it.rank = Some((idx + 1) as u8);
                }
                if it.art_key.trim().is_empty() {
                    it.art_key = "rotation".to_string();
                }
                if owned_keys.contains(&it.id) || owned_keys.contains(&it.name) {
                    it.owned = true;
                }
                it
            })
            .collect();
        if let Some(layer1) = existing.decor_layers.first_mut() {
            layer1.items = updated_items;
        }
    }

    if let Some(cg) = patch.cave_guide {
        if !cg.rules.is_empty() || !cg.best_plays.is_empty() {
            let mut merged_cg = existing
                .cave_guide
                .clone()
                .unwrap_or_else(default_cave_guide);
            if !cg.version_note.trim().is_empty() {
                merged_cg.version_note = cg.version_note;
            }
            if !cg.rules.is_empty() {
                merged_cg.rules = cg.rules;
            }
            if !cg.best_plays.is_empty() {
                merged_cg.best_plays = cg.best_plays;
            }
            existing.cave_guide = Some(merged_cg);
        }
    }

    if !patch.non_event_mushrooms.is_empty() {
        existing.non_event_mushrooms = patch.non_event_mushrooms;
    }
    if !patch.planting_tips.is_empty() {
        existing.planting_tips = patch.planting_tips;
    }
    if !patch.heart_guide_tips.is_empty() {
        existing.heart_guide_tips = patch.heart_guide_tips;
    }
    if let Some(note) = patch
        .roster_summary_note
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        existing.roster_summary_note = note.to_string();
    }
    if let Some(sections) = patch.custom_sections {
        existing.custom_sections = sections
            .into_iter()
            .enumerate()
            .filter(|(_, s)| !s.title.trim().is_empty())
            .map(|(idx, mut s)| {
                if s.id.trim().is_empty() {
                    s.id = format!("custom-sec-{}", idx + 1);
                }
                if s.tab.trim().is_empty() {
                    s.tab = "monthly".to_string();
                }
                if s.badge.trim().is_empty() {
                    s.badge = "自訂補充".to_string();
                }
                s
            })
            .collect();
    }

    Ok(existing)
}

/* =========================================================
   詢問 Gemini（4 階段討論 → Implementation Plan → 確認執行）
   ========================================================= */

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PikminChatMessage {
    pub role: String,
    pub content: String,
    #[serde(default)]
    pub timestamp: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PikminImplementationPlan {
    pub title: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub target_tabs: Vec<String>,
    #[serde(default)]
    pub changes_summary: Vec<String>,
    pub patch: serde_json::Value,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PikminGeminiDiscussRequest {
    #[serde(default)]
    pub messages: Vec<PikminChatMessage>,
    #[serde(default)]
    pub active_tab: Option<String>,
    #[serde(default)]
    pub current_plan: Option<PikminImplementationPlan>,
    #[serde(default)]
    pub force_plan: bool,
    #[serde(default)]
    pub conversation_id: Option<String>,
    #[serde(default)]
    pub prefer_local_only: bool,
    #[serde(default)]
    pub model: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PikminGeminiDiscussResponse {
    pub mode: String,
    pub model: String,
    pub reply: String,
    pub phase: String, // "discuss" | "plan_ready"
    pub plan: Option<PikminImplementationPlan>,
    pub conversation_id: Option<String>,
    pub warning: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExecutePikminPlanRequest {
    pub plan: PikminImplementationPlan,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExecutePikminPlanResponse {
    pub ok: bool,
    pub message: String,
    pub updated_tabs: Vec<String>,
    pub data: PikminHubData,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawPikminDiscussReply {
    #[serde(default)]
    reply: String,
    #[serde(default)]
    #[allow(dead_code)]
    phase: String,
    #[serde(default)]
    plan: Option<PikminImplementationPlan>,
}

fn infer_target_tabs_from_patch(patch: &serde_json::Value) -> Vec<String> {
    let mut tabs = Vec::new();
    let Some(obj) = patch.as_object() else {
        return tabs;
    };
    if obj.contains_key("flowerOfMonth")
        || obj.contains_key("events")
        || obj.contains_key("eventMushrooms")
        || obj.contains_key("month")
        || obj.contains_key("gameVersion")
    {
        tabs.push("主花，活動，香菇".to_string());
    }
    if obj.contains_key("caveGuide") {
        tabs.push("神秘洞窟攻略".to_string());
    }
    if obj.contains_key("monthlyBoostPikmin")
        || obj.contains_key("monthlyCalendarBoosts")
        || obj.contains_key("top10Decors")
    {
        tabs.push("工作力排行".to_string());
    }
    if obj.contains_key("plantingTips") {
        tabs.push("高效種花攻略".to_string());
    }
    if obj.contains_key("heartGuideTips") {
        tabs.push("愛心培育攻略".to_string());
    }
    if obj.contains_key("rosterSummaryNote") || obj.contains_key("nonEventMushrooms") {
        tabs.push("皮克敏配比".to_string());
    }
    if let Some(arr) = obj.get("customSections").and_then(|v| v.as_array()) {
        for sec in arr {
            let label = match sec.get("tab").and_then(|v| v.as_str()).unwrap_or("") {
                "monthly" => "主花，活動，香菇",
                "caves" => "神秘洞窟攻略",
                "ranking" => "工作力排行",
                "planting" => "高效種花攻略",
                "hearts" => "愛心培育攻略",
                "ratio" => "皮克敏配比",
                _ => "自訂區塊",
            };
            if !tabs.iter().any(|t| t == label) {
                tabs.push(label.to_string());
            }
        }
    }
    tabs
}

fn build_local_pikmin_fallback(
    existing: &PikminHubData,
    req: &PikminGeminiDiscussRequest,
    warning: Option<String>,
) -> PikminGeminiDiscussResponse {
    let last_user = req
        .messages
        .iter()
        .rev()
        .find(|m| m.role == "user")
        .map(|m| m.content.trim().to_string())
        .unwrap_or_default();

    let tab_key = req
        .active_tab
        .as_deref()
        .unwrap_or("monthly")
        .trim()
        .to_string();
    let tab_label = match tab_key.as_str() {
        "caves" => "神秘洞窟攻略",
        "ranking" => "工作力排行",
        "planting" => "高效種花攻略",
        "hearts" => "愛心培育攻略",
        "ratio" => "皮克敏配比",
        _ => "主花，活動，香菇",
    };

    if !req.force_plan && last_user.is_empty() {
        return PikminGeminiDiscussResponse {
            mode: "guided_local".to_string(),
            model: "Local Plan Helper".to_string(),
            reply: "請告訴我您想修改哪一個皮克敏分頁的文字、攻略重點、月份活動或新增自訂卡片，我會幫您整理成 Implementation Plan。".to_string(),
            phase: "discuss".to_string(),
            plan: req.current_plan.clone(),
            conversation_id: req.conversation_id.clone(),
            warning,
        };
    }

    let mut sections = existing.custom_sections.clone();
    if !last_user.is_empty() {
        sections.push(PikminCustomSection {
            id: format!("custom-{}", Utc::now().timestamp()),
            tab: tab_key.clone(),
            badge: "自訂備註".to_string(),
            title: format!("{tab_label} 補充筆記"),
            summary: "依您的需求建立之自訂區塊（可在右側直接編輯 JSON 細節）".to_string(),
            items: vec![last_user.clone()],
        });
    }

    let patch = serde_json::json!({
        "sourceNote": format!("依需求調整（{tab_label}）"),
        "customSections": sections,
    });

    let plan = PikminImplementationPlan {
        title: format!("更新「{tab_label}」畫面內容"),
        summary: if last_user.is_empty() {
            format!("為 {tab_label} 建立可編輯的畫面更新計畫")
        } else {
            format!("依指示「{last_user}」調整 {tab_label} 內容")
        },
        target_tabs: vec![tab_label.to_string()],
        changes_summary: vec![
            format!("於「{tab_label}」新增／更新對應區塊內容"),
            "確認右側 JSON 補丁無誤後，按下「確認並執行 Plan」即刻套用至畫面並存檔".to_string(),
        ],
        patch,
    };

    PikminGeminiDiscussResponse {
        mode: "guided_local".to_string(),
        model: "Local Plan Helper".to_string(),
        reply: format!(
            "已為您整理右側 Implementation Plan（目標分頁：**{tab_label}**）。\n您可以直接在右側預覽或微調 JSON 補丁，確認無誤後點選「確認並執行 Plan」即刻更新畫面！"
        ),
        phase: "plan_ready".to_string(),
        plan: Some(plan),
        conversation_id: req.conversation_id.clone(),
        warning,
    }
}

pub async fn run_pikmin_gemini_discuss(
    repo_root: &Path,
    req: PikminGeminiDiscussRequest,
) -> PikminGeminiDiscussResponse {
    let existing = load_pikmin_data(repo_root);
    let agy_disabled = std::env::var("NINA_SUI_DISABLE_AGY")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false);

    if req.prefer_local_only || agy_disabled {
        return build_local_pikmin_fallback(
            &existing,
            &req,
            Some("目前以離線導引模式產生 Plan（可直接在右側微調後套用）。".to_string()),
        );
    }

    let active_tab = req.active_tab.as_deref().unwrap_or("monthly");
    let current_snapshot = serde_json::json!({
        "month": existing.month,
        "gameVersion": existing.game_version,
        "flowerOfMonth": existing.flower_of_month,
        "eventsCount": existing.events.len(),
        "eventTitles": existing.events.iter().map(|e| &e.title).collect::<Vec<_>>(),
        "eventMushroomsCount": existing.event_mushrooms.len(),
        "monthlyBoostPikmin": existing.monthly_boost_pikmin,
        "top10Names": existing.decor_layers.first().map(|l| l.items.iter().map(|i| &i.name).collect::<Vec<_>>()).unwrap_or_default(),
        "caveGuide": existing.cave_guide,
        "nonEventMushrooms": existing.non_event_mushrooms,
        "plantingTips": existing.planting_tips,
        "heartGuideTips": existing.heart_guide_tips,
        "rosterSummaryNote": existing.roster_summary_note,
        "customSections": existing.custom_sections,
    });

    let mut transcript = String::new();
    for m in &req.messages {
        let who = if m.role == "user" { "使用者" } else { "Gemini" };
        transcript.push_str(&format!("{who}: {}\n", m.content.trim()));
    }

    let current_plan_json = req
        .current_plan
        .as_ref()
        .and_then(|p| serde_json::to_string_pretty(p).ok())
        .unwrap_or_else(|| "null".to_string());

    let mode_instruction = if req.force_plan {
        "使用者要求立即產出或重整 Implementation Plan，請務必設定 phase 為 \"plan_ready\" 並提供完整的 plan.patch！"
    } else if req.current_plan.is_some() {
        "使用者正在修訂既有 Plan，請依新指示調整 plan.patch 並說明修改重點。"
    } else {
        "目前處於【討論釐清階段】（尚未產生 Plan）：請先與使用者溝通確認要改哪個分頁與具體內容，**嚴禁提前產生 plan**，務必將 phase 設為 \"discuss\" 且 plan 設為 null，等使用者點選「產生 Plan」後再輸出完整 patch。"
    };

    let system_prompt = format!(
        "你是 nina-sui「皮克敏資訊（Pikmin Bloom）」畫面的專屬 AI 編輯助理。\n\
         你的任務是先與使用者多輪對話釐清修改需求，待使用者按下「產生 Plan」後才產出結構化 Implementation Plan。\n\
         若使用者要求查最新遊戲版本、當月主花／活動／香菇或攻略數據，你可以直接運用網路搜尋查證最新官方資訊。\n\n\
         目前使用者所在分頁：{active_tab}\n\
         目前皮克敏資料摘要（.nina-sui/pikmin.json）：\n\
         ```json\n{}\n```\n\n\
         既有 Plan（若有，請在此基礎上依使用者新指示修改）：\n\
         ```json\n{current_plan_json}\n```\n\n\
         指導原則：\n\
         - {mode_instruction}\n\
         - plan.patch 只需要包含**有變動**的欄位即可（未包含的欄位會自動保留原值）。\n\
         - 可更新欄位包括：\n\
           `month`, `gameVersion`, `sourceNote`, `flowerOfMonth`, `events`, `eventMushrooms`, `monthlyBoostPikmin`, `monthlyCalendarBoosts` (需滿 12 筆), `top10Decors`, `caveGuide` (`{{ versionNote, rules: [{{badge, title, bullets}}], bestPlays: [{{step, title, summary, bullets}}] }}`), `nonEventMushrooms` (`[{{category, name, restriction, restrictionTone, colorBonus, drops, specialNectar}}]`), `plantingTips` (字串陣列), `heartGuideTips` (字串陣列), `rosterSummaryNote` (字串), `customSections` (`[{{id, tab: \"monthly\"|\"caves\"|\"ranking\"|\"planting\"|\"hearts\"|\"ratio\", badge, title, summary, items: [...]}}]`)。\n\
         - 請使用繁體中文，並嚴格只回傳以下 JSON 格式（不要有多餘前言）：\n\
         ```json\n\
         {{\n\
           \"reply\": \"給使用者的簡潔繁體中文回覆（說明你做了什麼修改或提問）\",\n\
           \"phase\": \"discuss\" 或 \"plan_ready\",\n\
           \"plan\": null 或 {{\n\
             \"title\": \"簡短 Plan 標題\",\n\
             \"summary\": \"一句話說明此 Plan 會如何改變畫面\",\n\
             \"targetTabs\": [\"主花，活動，香菇\" 或 \"神秘洞窟攻略\" 等中文分頁名],\n\
             \"changesSummary\": [\"變更重點 1\", \"變更重點 2\"],\n\
             \"patch\": {{ ...只放有變動的欄位... }}\n\
           }}\n\
         }}\n\
         ```",
        serde_json::to_string_pretty(&current_snapshot).unwrap_or_else(|_| "{}".to_string()),
    );

    let mut chat_messages: Vec<(String, String)> = req
        .messages
        .iter()
        .filter(|m| !m.content.trim().is_empty())
        .map(|m| (m.role.clone(), m.content.trim().to_string()))
        .collect();
    if chat_messages.is_empty() {
        chat_messages.push(("user".to_string(), "請協助我規劃皮克敏畫面的調整。".to_string()));
    }
    if req.force_plan {
        chat_messages.push((
            "user".to_string(),
            "請根據以上討論，立即產生完整的 Implementation Plan（phase 設為 \"plan_ready\"）。"
                .to_string(),
        ));
    }

    let gemini_res = crate::google_auth::call_gemini_chat_with_model(
        repo_root,
        Some(&system_prompt),
        &chat_messages,
        req.model.as_deref(),
        false,
        true,
        75,
    )
    .await;

    let (raw_response, model_used, fallback_notice) = match gemini_res {
        Ok(out) => (out.text, out.model_used, out.fallback_notice),
        Err(err) => {
            let msg = err.message().to_string();
            return PikminGeminiDiscussResponse {
                mode: "error".to_string(),
                model: "Google Gemini".to_string(),
                reply: format!("⚠️ 無法連線 Google Gemini：{msg}"),
                phase: "error".to_string(),
                plan: req.current_plan,
                conversation_id: req.conversation_id,
                warning: Some(msg),
            };
        }
    };

    let raw_text = raw_response.trim();
    if let Some(json_slice) = extract_json_slice(raw_text) {
        if let Ok(parsed) = serde_json::from_str::<RawPikminDiscussReply>(json_slice) {
            let mut plan = if !req.force_plan && req.current_plan.is_none() {
                None
            } else {
                parsed.plan
            };
            if let Some(ref mut p) = plan {
                if p.target_tabs.is_empty() {
                    p.target_tabs = infer_target_tabs_from_patch(&p.patch);
                }
            }
            let phase = if plan.is_some() {
                "plan_ready".to_string()
            } else {
                "discuss".to_string()
            };
            return PikminGeminiDiscussResponse {
                mode: "google_oauth_gemini".to_string(),
                model: format!("Google Gemini · {model_used}"),
                reply: if parsed.reply.trim().is_empty() {
                    "已完成整理，請查看右側 Implementation Plan。".to_string()
                } else {
                    parsed.reply
                },
                phase,
                plan,
                conversation_id: req.conversation_id,
                warning: fallback_notice,
            };
        }
    }

    PikminGeminiDiscussResponse {
        mode: "google_oauth_gemini".to_string(),
        model: format!("Google Gemini · {model_used}"),
        reply: if raw_text.is_empty() {
            "Google Gemini 未回傳內容，請再試一次或按下「產生 Plan」。".to_string()
        } else {
            raw_text.to_string()
        },
        phase: "discuss".to_string(),
        plan: req.current_plan,
        conversation_id: req.conversation_id,
        warning: fallback_notice.or_else(|| Some("Gemini 本次回覆非結構化 Plan JSON，可點擊「產生 Plan」要求重新整理。".to_string())),
    }
}

pub fn execute_pikmin_plan(
    repo_root: &Path,
    req: ExecutePikminPlanRequest,
) -> Result<ExecutePikminPlanResponse, String> {
    let existing = load_pikmin_data(repo_root);
    let patch_text = serde_json::to_string(&req.plan.patch)
        .map_err(|e| format!("序列化 Plan 補丁失敗：{e}"))?;
    let target_month = existing.month.clone();
    let merged = apply_monthly_patch(existing, &patch_text, &target_month)?;
    let saved = save_pikmin_data(repo_root, merged)?;
    let _ = crate::gdrive_sync::export_portable_workspace_bundle(repo_root);
    let updated_tabs = if req.plan.target_tabs.is_empty() {
        infer_target_tabs_from_patch(&req.plan.patch)
    } else {
        req.plan.target_tabs
    };
    let tabs_str = if updated_tabs.is_empty() {
        "皮克敏資訊".to_string()
    } else {
        updated_tabs.join("、")
    };
    Ok(ExecutePikminPlanResponse {
        ok: true,
        message: format!("已成功套用 Plan「{}」，更新分頁：{tabs_str}！", req.plan.title),
        updated_tabs,
        data: saved,
    })
}

/// 直接透過 Antigravity Gemini 依最新遊戲版本上網查詢並更新全部 6 大皮克敏分頁
pub async fn refresh_pikmin_monthly_with_gemini(
    repo_root: &Path,
    req: PikminGeminiRefreshRequest,
) -> Result<PikminGeminiRefreshResponse, String> {
    let existing = load_pikmin_data(repo_root);
    let target_month = req
        .month
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .unwrap_or_else(|| Local::now().format("%Y-%m").to_string());

    let prompt = format!(
        "請使用網路搜尋查詢《Pikmin Bloom》（皮克敏 Bloom）{target_month} 最新遊戲版本更新與官方公告，\
         依照最新遊戲版本同步更新全部 6 大分頁資料（1.主花活動香菇、2.神秘洞窟攻略、3.工作力排行與1-12月必加成、4.高效種花、5.愛心培育、6.皮克敏配比）。\
         所有文案務必極致精簡、重點條列，並以繁體中文嚴格只回傳以下 JSON 物件（不要加上多餘解釋文字）：\n\
         {{\n\
           \"month\": \"{target_month}\",\n\
           \"gameVersion\": \"最新遊戲版本號與重點（例：v134+ · 神秘洞窟）\",\n\
           \"sourceNote\": \"Pikmin Bloom {target_month} 最新版本情報（由 Gemini 更新）\",\n\
           \"flowerOfMonth\": {{\n\
             \"name\": \"本月主花中文名稱（英文名）\",\n\
             \"colors\": [\"白色\", \"黃色\", \"紅色\", \"藍色\"],\n\
             \"bonusNote\": \"頭頂開本月主花單隻 +5（全隊最高 +200）\",\n\
             \"seasonalFlowers\": [\"主花\", \"季節花2\", \"季節花3\", \"季節花4\", \"季節花5\", \"季節花6\"],\n\
             \"imageUrl\": \"\",\n\
             \"seasonalFlowerItems\": []\n\
           }},\n\
           \"events\": [\n\
             {{\n\
               \"id\": \"evt-1\",\n\
               \"title\": \"活動名稱\",\n\
               \"badge\": \"主打活動\" | \"社群日\" | \"復刻活動\" | \"重大更新\",\n\
               \"startDate\": \"YYYY-MM-DD\",\n\
               \"endDate\": \"YYYY-MM-DD\",\n\
               \"status\": \"active\" | \"upcoming\" | \"ended\",\n\
               \"summary\": \"一句精簡摘要\",\n\
               \"highlights\": [\"重點1\", \"重點2\", \"重點3\"],\n\
               \"featuredDecors\": [\"主打飾品\"],\n\
               \"rewards\": [\"主要獎勵\"],\n\
               \"imageUrl\": \"\",\n\
               \"detailSections\": []\n\
             }}\n\
           ],\n\
           \"eventMushrooms\": [\n\
             {{\n\
               \"id\": \"mush-1\",\n\
               \"name\": \"活動蘑菇名稱\",\n\
               \"mushroomType\": \"event\" | \"giant_event\",\n\
               \"schedule\": \"排程\",\n\
               \"bullhornLimit\": \"大聲公上限\",\n\
               \"drops\": [\"掉落物\"],\n\
               \"strongestDecors\": [\"最強加成飾品\"],\n\
               \"strategyTips\": [\"一句實戰建議\"],\n\
               \"imageUrl\": \"\"\n\
             }}\n\
           ],\n\
           \"monthlyBoostPikmin\": [\n\
             {{\n\
               \"id\": \"mb-1\",\n\
               \"name\": \"本月最強加成飾品\",\n\
               \"tier\": \"S+ 本月最強\",\n\
               \"bonusLabel\": \"奇異蘑菇最高加成\",\n\
               \"obtainHint\": \"取得途徑\",\n\
               \"artKey\": \"handbell\",\n\
               \"imageUrl\": null\n\
             }}\n\
           ],\n\
           \"monthlyCalendarBoosts\": [\n\
             {{\"monthNum\": 1, \"monthLabel\": \"1 月\", \"theme\": \"主題\", \"decors\": [\"飾品1\", \"飾品2\"], \"note\": \"短註記\"}}\n\
           ],\n\
           \"top10Decors\": [\n\
             {{\n\
               \"id\": \"d-top-1\",\n\
               \"rank\": 1,\n\
               \"name\": \"非 1~12 月節慶之常駐高工作力／稀有線／不定期復刻飾品（共 10 筆）\",\n\
               \"subtitle\": \"副標題\",\n\
               \"bonusPowerLabel\": \"優勢標籤\",\n\
               \"activeThisMonth\": false,\n\
               \"obtainHint\": \"取得方式\",\n\
               \"tags\": [\"稀有線\", \"洞窟主力\"],\n\
               \"owned\": false,\n\
               \"note\": \"一句理由\",\n\
               \"artKey\": \"rotation\",\n\
               \"imageUrl\": null\n\
             }}\n\
           ],\n\
           \"caveGuide\": {{\n\
             \"versionNote\": \"最新版本洞窟重點\",\n\
             \"rules\": [{{\"badge\": \"標籤\", \"title\": \"短標題\", \"bullets\": [\"短句1\", \"短句2\"]}}],\n\
             \"bestPlays\": [{{\"step\": \"STEP 1\", \"title\": \"短標題\", \"summary\": \"一句重點\", \"bullets\": [\"短句1\"]}}]\n\
           }},\n\
           \"plantingTips\": [\"精簡種花重點1\", \"精簡種花重點2\", \"精簡種花重點3\", \"精簡種花重點4\"],\n\
           \"heartGuideTips\": [\"精簡愛心培育重點1\", \"精簡愛心培育重點2\", \"精簡愛心培育重點3\", \"精簡愛心培育重點4\"],\n\
           \"rosterSummaryNote\": \"最新上限與最佳配比一句公式\"\n\
         }}"
    );

    let oauth_model = std::env::var("NINA_GEMINI_MODEL")
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| crate::google_auth::DEFAULT_GEMINI_MODEL.to_string());

    let gemini_text = crate::google_auth::call_gemini_with_google_oauth(
        repo_root,
        None,
        &prompt,
        true,
        90,
    )
    .await
    .map_err(|e| e.message().to_string())?;

    let merged = apply_monthly_patch(existing, &gemini_text, &target_month)?;
    let saved = save_pikmin_data(repo_root, merged)?;
    Ok(PikminGeminiRefreshResponse {
        ok: true,
        mode: "google_oauth_gemini".to_string(),
        model: format!("Google Gemini · {oauth_model}"),
        message: format!(
            "已依最新版本（{}）更新 {} 全部 6 大皮克敏分頁！",
            if saved.game_version.is_empty() {
                "最新"
            } else {
                &saved.game_version
            },
            saved.month
        ),
        data: saved,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn pikmin_seed_load_update_and_validate_layer1_top10() {
        let dir = tempdir().unwrap();
        let mut data = load_pikmin_data(dir.path());
        assert_eq!(data.month, "2026-12");
        assert_eq!(data.schema_version, CURRENT_SCHEMA_VERSION);
        assert_eq!(data.decor_layers.len(), 1);
        assert_eq!(data.decor_layers[0].layer, 1);
        assert_eq!(data.decor_layers[0].items.len(), 10);
        assert!(!data.monthly_boost_pikmin.is_empty());
        assert!(!data.events.is_empty());
        assert!(!data.event_mushrooms.is_empty());

        // 切換已擁有並儲存
        data.decor_layers[0].items[0].owned = true;
        let saved = save_pikmin_data(dir.path(), data).unwrap();
        assert!(saved.decor_layers[0].items[0].owned);

        let reloaded = load_pikmin_data(dir.path());
        assert!(reloaded.decor_layers[0].items[0].owned);

        // 若 decor_layers 為空應報錯
        let mut invalid = reloaded;
        invalid.decor_layers.clear();
        assert!(save_pikmin_data(dir.path(), invalid).is_err());
    }

    #[test]
    fn monthly_patch_updates_all_tabs_by_version_and_preserves_owned() {
        let mut base = default_pikmin_data();
        assert_eq!(base.monthly_calendar_boosts.len(), 12);
        assert!(base.cave_guide.is_some());
        base.decor_layers[0].items[0].owned = true;
        let first_id = base.decor_layers[0].items[0].id.clone();

        let gemini_reply = format!(
            r#"```json
        {{
          "month": "2027-01",
          "gameVersion": "v136 · 新春版本",
          "sourceNote": "Pikmin Bloom 2027-01 官方公告（由 Gemini 更新）",
          "flowerOfMonth": {{
            "name": "山茶花（Camellia）",
            "colors": ["白色", "紅色", "黃色", "藍色"],
            "bonusNote": "頭頂開山茶花單隻 +5",
            "seasonalFlowers": ["山茶花", "水仙", "梅花", "雪花蓮", "聖誕紅", "報春花"],
            "imageUrl": "",
            "seasonalFlowerItems": []
          }},
          "events": [
            {{
              "id": "",
              "title": "2027 新春煙火活動",
              "badge": "主打活動",
              "startDate": "2027-01-01",
              "endDate": "2027-01-31",
              "status": "active",
              "summary": "全新新春飾品登場",
              "highlights": ["新春飾品 S+ 加成"],
              "featuredDecors": ["新春煙火"],
              "rewards": ["金色花苗"],
              "imageUrl": "",
              "detailSections": []
            }}
          ],
          "eventMushrooms": [
            {{
              "id": "",
              "name": "奇異新春蘑菇",
              "mushroomType": "event",
              "schedule": "01/01 ~ 01/31",
              "bullhornLimit": "平日 1 次 / 週末 3 次",
              "drops": ["新春神秘箱"],
              "strongestDecors": ["新春煙火"],
              "strategyTips": ["出征前餵山茶花"],
              "imageUrl": ""
            }}
          ],
          "top10Decors": [
            {{
              "id": "{first_id}",
              "rank": 1,
              "name": "餐廳（主廚帽・稀有線）",
              "subtitle": "稀有主廚帽",
              "bonusPowerLabel": "洞窟T0＋稀有線",
              "activeThisMonth": false,
              "obtainHint": "餐廳地標",
              "tags": ["稀有線"],
              "owned": false,
              "note": "雙棲主力",
              "artKey": "anniversary",
              "imageUrl": null
            }}
          ],
          "plantingTips": ["v136 滿編 40 隻直線種花"],
          "rosterSummaryNote": "v136 最佳配比 300 隻共格"
        }}
        ```"#
        );

        let updated = apply_monthly_patch(base, &gemini_reply, "2027-01").unwrap();
        assert_eq!(updated.month, "2027-01");
        assert_eq!(updated.game_version, "v136 · 新春版本");
        assert_eq!(updated.flower_of_month.name, "山茶花（Camellia）");
        assert_eq!(updated.events.len(), 1);
        assert_eq!(updated.event_mushrooms.len(), 1);
        assert_eq!(updated.planting_tips, vec!["v136 滿編 40 隻直線種花"]);
        assert_eq!(updated.roster_summary_note, "v136 最佳配比 300 隻共格");
        // 更新 Top 10 時保留使用者既有的 owned 收藏狀態
        assert!(updated.decor_layers[0].items[0].owned);
    }

    #[tokio::test]
    async fn pikmin_gemini_discuss_and_execute_plan_updates_screen_data() {
        let dir = tempdir().unwrap();
        let discuss_resp = run_pikmin_gemini_discuss(
            dir.path(),
            PikminGeminiDiscussRequest {
                messages: vec![PikminChatMessage {
                    role: "user".to_string(),
                    content: "請在神秘洞窟攻略加入一條週末開洞提醒".to_string(),
                    timestamp: None,
                }],
                active_tab: Some("caves".to_string()),
                current_plan: None,
                force_plan: true,
                conversation_id: None,
                prefer_local_only: true,
                model: None,
            },
        )
        .await;

        assert_eq!(discuss_resp.phase, "plan_ready");
        let plan = discuss_resp.plan.expect("expected generated plan");
        assert!(plan.target_tabs.iter().any(|t| t.contains("神秘洞窟")));

        let exec_resp = execute_pikmin_plan(
            dir.path(),
            ExecutePikminPlanRequest { plan },
        )
        .expect("execute_pikmin_plan should succeed");
        assert!(exec_resp.ok);
        assert_eq!(exec_resp.data.custom_sections.len(), 1);
        assert_eq!(exec_resp.data.custom_sections[0].tab, "caves");

        let reloaded = load_pikmin_data(dir.path());
        assert_eq!(reloaded.custom_sections.len(), 1);
        assert!(reloaded
            .non_event_mushrooms
            .iter()
            .any(|m| m.name.contains("棕一般菇")));
    }
}
