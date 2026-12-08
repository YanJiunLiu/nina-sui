use chrono::Utc;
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
pub struct PikminHubData {
    #[serde(default)]
    pub schema_version: u8,
    pub month: String,
    pub updated_at: String,
    pub source_note: String,
    pub flower_of_month: PikminFlowerInfo,
    pub events: Vec<PikminEventInfo>,
    pub event_mushrooms: Vec<PikminMushroomInfo>,
    pub decor_layers: Vec<PikminDecorLayer>,
    #[serde(default)]
    pub monthly_boost_pikmin: Vec<PikminMonthlyBoostItem>,
    #[serde(default)]
    pub antigravity_refresh_prompt: String,
}

const CURRENT_SCHEMA_VERSION: u8 = 2;

pub fn pikmin_store_path(repo_root: &Path) -> PathBuf {
    repo_root.join(".nina-sui").join("pikmin.json")
}

pub fn build_refresh_prompt(month: &str) -> String {
    format!(
        "請幫我上網查詢《Pikmin Bloom》（皮克敏 Bloom）{month} 最新官方公告，整理以下資訊並更新本專案的 `.nina-sui/pikmin.json`：\n1. 當月主花與當季 6 種花朵。\n2. 當月主打活動、重大更新與社群日詳細條列攻略（時間、任務機制、獎勵與實戰節奏）。\n3. 當月活動香菇與週末巨大場次資訊。\n4. 更新 `monthlyBoostPikmin`（本月限定加成皮克敏名單）與 Layer 1 Top 10 常態活動加成飾品的 `activeThisMonth` 標記。"
    )
}

pub fn default_pikmin_data() -> PikminHubData {
    let month = "2026-12".to_string();
    PikminHubData {
        schema_version: CURRENT_SCHEMA_VERSION,
        month: month.clone(),
        updated_at: Utc::now().to_rfc3339(),
        source_note: "Pikmin Bloom 2026-12 官方情報與常態工作力 Top 10 圖鑑".to_string(),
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
                            "手動操作加分：滑動投擲皮克敏瞄準原生生物弱點、集滿能量發動「突擊（Charge）」，怪物反擊前即時「吹哨子（Whistle）」召回閃避。".to_string(),
                            "安全機制：皮克敏絕對不會死亡或消失！被擊倒只會退回恢復，探索結束後參戰皮克敏需休息 24 小時才可再下洞窟（不影響日常使用）。".to_string(),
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
        // 僅保留 Layer 1：常態性工作力最常獲得活動加成的 Top 10 必留飾品
        decor_layers: vec![PikminDecorLayer {
            layer: 1,
            tier_code: "Layer 1 · Top 10".to_string(),
            title: "常態活動加成必留飾品 Top 10".to_string(),
            criterion_code: 1,
            criterion_label: "常態回歸・高頻活動額外加成".to_string(),
            description: "只留最會重複登場的常青戰力！這 10 個系列每年固定或高頻復刻獲得蘑菇大幅加成，最值得優先練滿金心。".to_string(),
            accent_color: "#dc2626".to_string(),
            items: vec![
                PikminDecorEntry {
                    id: "d-holiday-ornaments".to_string(),
                    rank: Some(1),
                    name: "聖誕／歲末裝飾系列".to_string(),
                    subtitle: "2025 裝飾・裝飾球・冬季手套".to_string(),
                    bonus_power_label: "每年 12 月固定大幅加成".to_string(),
                    active_this_month: true,
                    obtain_hint: "12 月雪花球任務／歷年聖誕活動".to_string(),
                    tags: vec!["12月必用".to_string(), "本月生效".to_string()],
                    owned: false,
                    note: "每年 12 月首日立刻上陣扛輸出，CP 值第一。".to_string(),
                    art_key: "christmas".to_string(),
                    image_url: Some("/pikmin/pikmin-ornaments.jpg".to_string()),
                },
                PikminDecorEntry {
                    id: "d-halloween".to_string(),
                    rank: Some(2),
                    name: "萬聖節系列".to_string(),
                    subtitle: "南瓜燈・萬聖糖果・彩繪玻璃".to_string(),
                    bonus_power_label: "每年 10 月固定大幅加成".to_string(),
                    active_this_month: false,
                    obtain_hint: "10 月萬聖節挑戰與神秘箱".to_string(),
                    tags: vec!["10月必用".to_string(), "年度核心".to_string()],
                    owned: false,
                    note: "三代萬聖節舊款每年全數享高額加成。".to_string(),
                    art_key: "halloween".to_string(),
                    image_url: None,
                },
                PikminDecorEntry {
                    id: "d-lunar-new-year".to_string(),
                    rank: Some(3),
                    name: "農曆新年／新年眼鏡".to_string(),
                    subtitle: "春節飾品・跨年眼鏡".to_string(),
                    bonus_power_label: "每年 1–2 月雙節回歸".to_string(),
                    active_this_month: false,
                    obtain_hint: "元旦與農曆春節活動".to_string(),
                    tags: vec!["1-2月必用".to_string(), "年度核心".to_string()],
                    owned: false,
                    note: "12 月後緊接跨年與春節，練滿馬上接棒。".to_string(),
                    art_key: "lunar-new-year".to_string(),
                    image_url: None,
                },
                PikminDecorEntry {
                    id: "d-anniversary".to_string(),
                    rank: Some(4),
                    name: "週年紀念系列".to_string(),
                    subtitle: "週年點心・杯子蛋糕・週年花牌".to_string(),
                    bonus_power_label: "每年 11 月週年慶加成".to_string(),
                    active_this_month: false,
                    obtain_hint: "11 月 Pikmin Bloom 週年慶".to_string(),
                    tags: vec!["11月必用".to_string(), "多代聯動".to_string()],
                    owned: false,
                    note: "歷代週年款常於 11 月同步啟動加成。".to_string(),
                    art_key: "anniversary".to_string(),
                    image_url: None,
                },
                PikminDecorEntry {
                    id: "d-hanafuda".to_string(),
                    rank: Some(5),
                    name: "花牌（Hanafuda）".to_string(),
                    subtitle: "Vol.1 / Vol.2 經典花札".to_string(),
                    bonus_power_label: "全年高頻復刻常客".to_string(),
                    active_this_month: false,
                    obtain_hint: "新春、週年與主題復刻花苗".to_string(),
                    tags: vec!["高出場率".to_string(), "復刻常客".to_string()],
                    owned: false,
                    note: "幾乎每年多次配合節慶回歸拿副加成。".to_string(),
                    art_key: "hanafuda".to_string(),
                    image_url: None,
                },
                PikminDecorEntry {
                    id: "d-mahjong".to_string(),
                    rank: Some(6),
                    name: "麻將牌（Mahjong Tiles）".to_string(),
                    subtitle: "多波次復刻人氣系列".to_string(),
                    bonus_power_label: "高頻主題復刻加成".to_string(),
                    active_this_month: false,
                    obtain_hint: "麻將復刻活動與神秘箱".to_string(),
                    tags: vec!["復刻常客".to_string(), "款式豐富".to_string()],
                    owned: false,
                    note: "多次返場提供高額奇異蘑菇戰力。".to_string(),
                    art_key: "mahjong".to_string(),
                    image_url: None,
                },
                PikminDecorEntry {
                    id: "d-easter".to_string(),
                    rank: Some(7),
                    name: "復活節彩蛋／兔耳蛋".to_string(),
                    subtitle: "Easter / Bunny Egg".to_string(),
                    bonus_power_label: "每年 3–4 月春季固定回歸".to_string(),
                    active_this_month: false,
                    obtain_hint: "春季復活節挑戰活動".to_string(),
                    tags: vec!["3-4月必用".to_string(), "固定季節".to_string()],
                    owned: false,
                    note: "春季開局首日舊款彩蛋可直接上場。".to_string(),
                    art_key: "easter".to_string(),
                    image_url: None,
                },
                PikminDecorEntry {
                    id: "d-ice-cream".to_string(),
                    rank: Some(8),
                    name: "冰淇淋系列".to_string(),
                    subtitle: "經典口味・2024 口味".to_string(),
                    bonus_power_label: "每年 7–8 月夏季回歸".to_string(),
                    active_this_month: false,
                    obtain_hint: "夏季活動挑戰與復刻".to_string(),
                    tags: vec!["7-8月必用".to_string(), "夏季常客".to_string()],
                    owned: false,
                    note: "經典與新款夏季常雙雙享加成。".to_string(),
                    art_key: "ice-cream".to_string(),
                    image_url: None,
                },
                PikminDecorEntry {
                    id: "d-puzzle".to_string(),
                    rank: Some(9),
                    name: "拼圖回憶系列".to_string(),
                    subtitle: "夏日回憶・秋日回憶".to_string(),
                    bonus_power_label: "季節交替副加成常客".to_string(),
                    active_this_month: false,
                    obtain_hint: "夏秋主題活動與復刻任務".to_string(),
                    tags: vec!["季節輪替".to_string(), "復刻常客".to_string()],
                    owned: false,
                    note: "常與其他月主題並存擔任次要主力。".to_string(),
                    art_key: "puzzle".to_string(),
                    image_url: None,
                },
                PikminDecorEntry {
                    id: "d-chess-fingerboard".to_string(),
                    rank: Some(10),
                    name: "復刻常客輪替池".to_string(),
                    subtitle: "西洋棋・手指滑板・球鞋鑰匙圈".to_string(),
                    bonus_power_label: "淡季月份週期返場".to_string(),
                    active_this_month: false,
                    obtain_hint: "官方復刻活動與特別任務".to_string(),
                    tags: vec!["輪替池".to_string(), "建議留存".to_string()],
                    owned: false,
                    note: "非大節日月份最常被拉回補副加成的系列。".to_string(),
                    art_key: "rotation".to_string(),
                    image_url: None,
                },
            ],
        }],
        // 獨立側欄：本月（2026-12）限定加成皮克敏名單
        monthly_boost_pikmin: vec![
            PikminMonthlyBoostItem {
                id: "mb-handbell".to_string(),
                name: "手搖鈴（Handbell）".to_string(),
                tier: "S+ 本月最強".to_string(),
                bonus_label: "奇異蘑菇最高額外加成（全新 8 色）".to_string(),
                obtain_hint: "12 月活動挑戰任務／階段中央大花金苗".to_string(),
                art_key: "handbell".to_string(),
                image_url: Some("/pikmin/pikmin-handbell.jpg".to_string()),
            },
            PikminMonthlyBoostItem {
                id: "mb-2025-ornament".to_string(),
                name: "2025 裝飾（2025 Ornament）".to_string(),
                tier: "A+ 高額復刻".to_string(),
                bonus_label: "奇異蘑菇高額復刻加成".to_string(),
                obtain_hint: "雪花球兌換任務／去年聖誕留存".to_string(),
                art_key: "christmas".to_string(),
                image_url: Some("/pikmin/pikmin-ornaments.jpg".to_string()),
            },
            PikminMonthlyBoostItem {
                id: "mb-ball-ornament".to_string(),
                name: "裝飾球（Ball Ornament）".to_string(),
                tier: "A 復刻副主力".to_string(),
                bonus_label: "奇異蘑菇復刻加成（不含冰凍）".to_string(),
                obtain_hint: "雪花球兌換任務／歷年聖誕留存".to_string(),
                art_key: "ball-ornament".to_string(),
                image_url: Some("/pikmin/pikmin-ornaments.jpg".to_string()),
            },
            PikminMonthlyBoostItem {
                id: "mb-wood-sorrel-head".to_string(),
                name: "頭戴「酢漿草」的全體皮克敏".to_string(),
                tier: "全體 +5 疊加".to_string(),
                bonus_label: "單隻頭頂花朵最高 +5（整隊 40 隻 +200）".to_string(),
                obtain_hint: "打蘑菇前餵食酢漿草花蜜（12/12-13 社群日大補貨）".to_string(),
                art_key: "wood-sorrel".to_string(),
                image_url: Some("/pikmin/flower-wood-sorrel.jpg".to_string()),
            },
        ],
        antigravity_refresh_prompt: build_refresh_prompt(&month),
    }
}

pub fn load_pikmin_data(repo_root: &Path) -> PikminHubData {
    let path = pikmin_store_path(repo_root);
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
    let json =
        serde_json::to_string_pretty(&data).map_err(|e| format!("序列化皮克敏資料失敗：{e}"))?;
    fs::write(&path, json).map_err(|e| format!("寫入皮克敏資料失敗：{e}"))?;
    Ok(data)
}

pub fn reset_pikmin_data(repo_root: &Path) -> Result<PikminHubData, String> {
    save_pikmin_data(repo_root, default_pikmin_data())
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
}
