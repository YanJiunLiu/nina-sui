use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PikminFlowerInfo {
    pub name: String,
    pub colors: Vec<String>,
    pub bonus_note: String,
    pub seasonal_flowers: Vec<String>,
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
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PikminDecorEntry {
    pub id: String,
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
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PikminDecorLayer {
    pub layer: u8,          // 1..=5
    pub tier_code: String,  // "L1 · S" .. "L5 · D"
    pub title: String,
    pub criterion_code: u8, // 1 | 2 | 3
    pub criterion_label: String,
    pub description: String,
    pub accent_color: String,
    pub items: Vec<PikminDecorEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PikminHubData {
    pub month: String,
    pub updated_at: String,
    pub source_note: String,
    pub flower_of_month: PikminFlowerInfo,
    pub events: Vec<PikminEventInfo>,
    pub event_mushrooms: Vec<PikminMushroomInfo>,
    pub decor_layers: Vec<PikminDecorLayer>,
    #[serde(default)]
    pub antigravity_refresh_prompt: String,
}

pub fn pikmin_store_path(repo_root: &Path) -> PathBuf {
    repo_root.join(".nina-sui").join("pikmin.json")
}

pub fn build_refresh_prompt(month: &str) -> String {
    format!(
        "請幫我上網查詢《Pikmin Bloom》（皮克敏 Bloom）{month} 最新官方公告，整理以下資訊並更新本專案的 `.nina-sui/pikmin.json`：\n1. 當月的活動最新資訊（主打活動、期間、新飾品與復刻飾品、社群日、重大更新）。\n2. 當月的活動香菇最新資訊（活動蘑菇名稱、巨大活動蘑菇週末場次、大聲公次數上限、神秘箱掉落物、最強加成飾品名單）。\n3. 依 5 個 Layer（對應 3 大分類標準：常態易獲活動加成／曾有活動加成／無活動加成）更新當月 activeThisMonth 標記與新增的飾品條目。"
    )
}

pub fn default_pikmin_data() -> PikminHubData {
    let month = "2026-12".to_string();
    PikminHubData {
        month: month.clone(),
        updated_at: Utc::now().to_rfc3339(),
        source_note: "彙整自 Pikmin Bloom 官方 2026 年 12 月活動公告與 Pikipedia 飾品工作力加成機制（可於本頁直接自訂標記或更新）".to_string(),
        flower_of_month: PikminFlowerInfo {
            name: "酢漿草（Wood Sorrel）".to_string(),
            colors: vec![
                "白色".to_string(),
                "黃色".to_string(),
                "紅色".to_string(),
                "藍色".to_string(),
            ],
            bonus_note: "12 月期間，頭部開出「酢漿草」的皮克敏對蘑菇擁有額外攻擊力加成；出征前建議先餵食酢漿草花蜜。".to_string(),
            seasonal_flowers: vec![
                "酢漿草（本月新主花）".to_string(),
                "聖誕紅".to_string(),
                "雪花蓮".to_string(),
                "鼠尾草".to_string(),
                "報春花".to_string(),
                "天竺葵".to_string(),
            ],
        },
        events: vec![
            PikminEventInfo {
                id: "evt-2026-12-holiday".to_string(),
                title: "2026 歲末佳節活動：全新「手搖鈴」飾品皮克敏登場".to_string(),
                badge: "主打活動".to_string(),
                start_date: "2026-12-01".to_string(),
                end_date: "2026-12-31".to_string(),
                status: "active".to_string(),
                summary: "12 月全月舉行歲末佳節主題活動，全新 8 色「手搖鈴」飾品皮克敏首度亮相，並同步復刻去年的聖誕裝飾系列。".to_string(),
                highlights: vec![
                    "全新「手搖鈴（Handbell）」飾品皮克敏共 8 種（紅、黃、藍、紫、白、羽翅、岩石、冰凍）。".to_string(),
                    "完成活動挑戰任務可隨機獲得花苗、花瓣與「雪花球（Snow Globes）」，階段中央巨大花朵綻放必得金色花苗。".to_string(),
                    "復刻「2025 裝飾（2025 Ornament）」與「裝飾球（Ball Ornament，不含冰凍）」飾品皮克敏，可收集雪花球兌換指定花苗。".to_string(),
                    "商店同步推出高級活動入場券，提供額外季節花蜜與指定色金色花苗。".to_string(),
                ],
                featured_decors: vec![
                    "手搖鈴（全新 8 色）".to_string(),
                    "2025 裝飾（復刻）".to_string(),
                    "裝飾球（復刻）".to_string(),
                ],
                rewards: vec![
                    "手搖鈴金色花苗".to_string(),
                    "活動道具「雪花球」".to_string(),
                    "限定佳節 Mii 服裝".to_string(),
                ],
            },
            PikminEventInfo {
                id: "evt-2026-12-secret-caves".to_string(),
                title: "重大常駐新玩法「神秘洞窟（Secret Caves）」正式上線".to_string(),
                badge: "重大更新".to_string(),
                start_date: "2026-12-09".to_string(),
                end_date: "常駐開放".to_string(),
                status: "upcoming".to_string(),
                summary: "12 月 9 日（UTC 01:00）起開放全新地下探索系統，等級 20 以上玩家可使用洞窟地圖深入地下收集寶物。".to_string(),
                highlights: vec![
                    "解鎖門檻：玩家等級達 Lv.20 以上，於全新「神秘洞窟」分頁取得洞窟地圖。".to_string(),
                    "每次需派出至少 20 隻皮克敏組隊深入地下，遭遇皮克敏系列經典原生生物。".to_string(),
                    "收集到的所有地下寶物將收錄至全新「寶物圖鑑（Treasure Catalog）」。".to_string(),
                ],
                featured_decors: vec!["全系列高友誼皮克敏皆可派駐".to_string()],
                rewards: vec![
                    "寶物圖鑑收藏進度".to_string(),
                    "洞窟探索道具與獎勵".to_string(),
                ],
            },
            PikminEventInfo {
                id: "evt-2026-12-community-day".to_string(),
                title: "2026 年 12 月社群日：酢漿草盛開日".to_string(),
                badge: "社群日".to_string(),
                start_date: "2026-12-12".to_string(),
                end_date: "2026-12-13".to_string(),
                status: "upcoming".to_string(),
                summary: "週末兩日舉辦 12 月社群日，巨大花朵種植普通花瓣必開當月主花「酢漿草」，達標可領取限定花朵徽章。".to_string(),
                highlights: vec![
                    "活動期間在巨大花朵周圍種植一般花瓣，必定綻放 12 月主花「酢漿草」。".to_string(),
                    "單日步數達 10,000 步即可獲得 12 月酢漿草社群日限定徽章。".to_string(),
                    "建議趁社群日大量補給各色酢漿草花蜜，提升整月打蘑菇的工作力。".to_string(),
                ],
                featured_decors: vec!["頭戴酢漿草花朵的全體皮克敏".to_string()],
                rewards: vec![
                    "12 月酢漿草限定徽章".to_string(),
                    "大量酢漿草花蜜與果實".to_string(),
                ],
            },
        ],
        event_mushrooms: vec![
            PikminMushroomInfo {
                id: "mush-bizarre-regular".to_string(),
                name: "奇異蘑菇（Bizarre / Mystery Mushroom）".to_string(),
                mushroom_type: "event".to_string(),
                schedule: "2026-12-01 ~ 2026-12-31 全月常駐".to_string(),
                bullhorn_limit: "平日每日 1 次（週末巨大場次提升至 3 次）".to_string(),
                drops: vec![
                    "神秘箱（內含雪花球、季節花瓣、道具或花苗）".to_string(),
                    "冬季季節果實（酢漿草、聖誕紅、雪花蓮、鼠尾草、報春花、天竺葵花蜜）".to_string(),
                ],
                strongest_decors: vec![
                    "手搖鈴飾品皮克敏（最高額外工作力加成）".to_string(),
                    "2025 裝飾飾品皮克敏（高復刻工作力加成）".to_string(),
                    "裝飾球飾品皮克敏（復刻工作力加成）".to_string(),
                ],
                strategy_tips: vec![
                    "優先將手搖鈴與去年的 2025 裝飾／裝飾球皮克敏編入主力隊伍，單隻活動加成遠超一般 8 心常駐皮克敏。".to_string(),
                    "出征前一律先餵食「酢漿草」花蜜，可額外疊加本月主花攻擊力。".to_string(),
                    "若初期尚未湊齊手搖鈴，先用去年囤積的聖誕裝飾系列撐起主力輸出。".to_string(),
                ],
            },
            PikminMushroomInfo {
                id: "mush-bizarre-giant".to_string(),
                name: "巨大奇異蘑菇（Giant Bizarre Mushroom）".to_string(),
                mushroom_type: "giant_event".to_string(),
                schedule: "12 月特定週末限定（12/5-6、12/12-13、12/19-20、12/26-27）".to_string(),
                bullhorn_limit: "活動週末期間「蘑菇戰鬥大聲公」每日上限提升至 3 次".to_string(),
                drops: vec![
                    "稀有神秘箱（保證更高數量「雪花球」與稀缺獎勵）".to_string(),
                    "大型冬季花蜜果實".to_string(),
                ],
                strongest_decors: vec![
                    "手搖鈴飾品皮克敏（主力核心）".to_string(),
                    "2025 裝飾 + 裝飾球飾品皮克敏（必備副主力）".to_string(),
                ],
                strategy_tips: vec![
                    "週末務必保留每日 3 次免費蘑菇次數專打巨大奇異蘑菇，雪花球效率最高。".to_string(),
                    "善用每日 3 次大聲公揪好友合打，快速衝高星等拿更大顆的酢漿草果實。".to_string(),
                ],
            },
        ],
        decor_layers: vec![
            PikminDecorLayer {
                layer: 1,
                tier_code: "Layer 1 · S".to_string(),
                title: "當月核心＆年度高頻常駐加成飾品".to_string(),
                criterion_code: 1,
                criterion_label: "常態在活動中比較容易出現額外加成".to_string(),
                description: "當月主打飾品以及幾乎每年固定回歸、於大型季節活動香菇提供最高額外工作力加成的王牌系列，最值得優先留存並練滿友誼紅／金心。".to_string(),
                accent_color: "#dc2626".to_string(),
                items: vec![
                    PikminDecorEntry {
                        id: "d-handbell".to_string(),
                        name: "手搖鈴（Handbell）".to_string(),
                        subtitle: "2026 年 12 月主打活動 · 8 色".to_string(),
                        bonus_power_label: "當月 S+ 最高加成".to_string(),
                        active_this_month: true,
                        obtain_hint: "12 月活動挑戰任務、階段中央巨大花朵保底金苗".to_string(),
                        tags: vec!["當月主打".to_string(), "奇異蘑菇主力".to_string(), "佳節系列".to_string()],
                        owned: false,
                        note: "本月奇異蘑菇最強輸出，務必優先孵化培養。".to_string(),
                    },
                    PikminDecorEntry {
                        id: "d-holiday-ornaments".to_string(),
                        name: "聖誕／歲末裝飾系列（2025 裝飾、裝飾球、冬季手套）".to_string(),
                        subtitle: "每年 12 月高頻復刻回歸".to_string(),
                        bonus_power_label: "常態大幅加成（本月生效）".to_string(),
                        active_this_month: true,
                        obtain_hint: "12 月雪花球兌換任務與歷年聖誕活動".to_string(),
                        tags: vec!["本月復刻".to_string(), "每年固定回歸".to_string(), "必留系列".to_string()],
                        owned: false,
                        note: "每年 12 月開局第一天即可直接上陣打奇異蘑菇，CP 值極高。".to_string(),
                    },
                    PikminDecorEntry {
                        id: "d-halloween".to_string(),
                        name: "萬聖節系列（南瓜燈、萬聖節糖果、彩繪玻璃）".to_string(),
                        subtitle: "每年 10 月固定大幅加成".to_string(),
                        bonus_power_label: "年度高頻大幅加成".to_string(),
                        active_this_month: false,
                        obtain_hint: "歷年 10 月萬聖節活動挑戰與蘑菇神秘箱".to_string(),
                        tags: vec!["年度核心".to_string(), "10月必用".to_string()],
                        owned: false,
                        note: "舊款萬聖節飾品每年都會在新萬聖節蘑菇維持高額加成。".to_string(),
                    },
                    PikminDecorEntry {
                        id: "d-lunar-new-year".to_string(),
                        name: "農曆新年／新年眼鏡系列".to_string(),
                        subtitle: "每年 1–2 月固定雙節回歸".to_string(),
                        bonus_power_label: "年度高頻大幅加成".to_string(),
                        active_this_month: false,
                        obtain_hint: "元旦新年活動與春節活動任務".to_string(),
                        tags: vec!["年度核心".to_string(), "1-2月必用".to_string()],
                        owned: false,
                        note: "12 月之後緊接著 1 月跨年與農曆新年，提前練滿心數馬上派上用場。".to_string(),
                    },
                    PikminDecorEntry {
                        id: "d-anniversary".to_string(),
                        name: "週年紀念系列（週年點心、杯子蛋糕、花牌週年版）".to_string(),
                        subtitle: "每年 11 月週年慶重點加成".to_string(),
                        bonus_power_label: "年度高頻大幅加成".to_string(),
                        active_this_month: false,
                        obtain_hint: "每年 11 月 Pikmin Bloom 週年慶活動".to_string(),
                        tags: vec!["年度核心".to_string(), "11月必用".to_string()],
                        owned: false,
                        note: "週年慶活動常同時讓多代週年飾品享有蘑菇加成。".to_string(),
                    },
                ],
            },
            PikminDecorLayer {
                layer: 2,
                tier_code: "Layer 2 · A".to_string(),
                title: "常態復刻與季節輪替加成常客".to_string(),
                criterion_code: 1,
                criterion_label: "常態在活動中比較容易出現額外加成".to_string(),
                description: "經常作為次要復刻活動或跨月輪替主角登場的飾品系列，一年當中出場拿加成的次數名列前茅，建議保留各色至少 1~2 隻。".to_string(),
                accent_color: "#d97706".to_string(),
                items: vec![
                    PikminDecorEntry {
                        id: "d-hanafuda".to_string(),
                        name: "花牌（Hanafuda Vol.1 / Vol.2）".to_string(),
                        subtitle: "高頻復刻經典系列".to_string(),
                        bonus_power_label: "常態次要／復刻加成".to_string(),
                        active_this_month: false,
                        obtain_hint: "新春、週年與主題復刻活動花苗".to_string(),
                        tags: vec!["復刻常客".to_string(), "高出場率".to_string()],
                        owned: false,
                        note: "幾乎每年都會配合節慶或聯動活動再度獲得加成。".to_string(),
                    },
                    PikminDecorEntry {
                        id: "d-mahjong".to_string(),
                        name: "麻將牌（Mahjong Tiles）".to_string(),
                        subtitle: "高人氣多波次復刻".to_string(),
                        bonus_power_label: "常態復刻加成".to_string(),
                        active_this_month: false,
                        obtain_hint: "麻將主題復刻活動與神秘箱花苗".to_string(),
                        tags: vec!["復刻常客".to_string(), "款式眾多".to_string()],
                        owned: false,
                        note: "曾多次回歸並於該月份奇異蘑菇提供高額加成。".to_string(),
                    },
                    PikminDecorEntry {
                        id: "d-puzzle".to_string(),
                        name: "拼圖回憶系列（夏日回憶／秋日回憶）".to_string(),
                        subtitle: "季節交替常駐副加成".to_string(),
                        bonus_power_label: "常態季節副加成".to_string(),
                        active_this_month: false,
                        obtain_hint: "夏季／秋季主題活動與復刻任務".to_string(),
                        tags: vec!["季節輪替".to_string(), "復刻常客".to_string()],
                        owned: false,
                        note: "常與其他月份主題並存擔任次要加成戰力。".to_string(),
                    },
                    PikminDecorEntry {
                        id: "d-ice-cream".to_string(),
                        name: "冰淇淋（經典口味／2024 口味）".to_string(),
                        subtitle: "每年夏季高機率復刻".to_string(),
                        bonus_power_label: "夏季常態加成".to_string(),
                        active_this_month: false,
                        obtain_hint: "夏季 7–8 月活動挑戰與復刻".to_string(),
                        tags: vec!["夏季必留".to_string(), "復刻常客".to_string()],
                        owned: false,
                        note: "經典與新款冰淇淋在夏季活動經常雙雙享有加成。".to_string(),
                    },
                    PikminDecorEntry {
                        id: "d-easter".to_string(),
                        name: "復活節彩蛋／兔耳蛋（Easter / Bunny Egg）".to_string(),
                        subtitle: "每年春季 3–4 月固定復刻".to_string(),
                        bonus_power_label: "春季常態加成".to_string(),
                        active_this_month: false,
                        obtain_hint: "春季復活節活動挑戰".to_string(),
                        tags: vec!["春季必留".to_string(), "固定季節".to_string()],
                        owned: false,
                        note: "每年復活節活動開打時舊彩蛋都能立即上陣。".to_string(),
                    },
                    PikminDecorEntry {
                        id: "d-chess-fingerboard".to_string(),
                        name: "西洋棋／手指滑板／球鞋鑰匙圈".to_string(),
                        subtitle: "官方偏愛的復刻輪替池".to_string(),
                        bonus_power_label: "週期性復刻加成".to_string(),
                        active_this_month: false,
                        obtain_hint: "官方復刻活動與特別任務".to_string(),
                        tags: vec!["復刻常客".to_string()],
                        owned: false,
                        note: "多次在非大型節日月份被拉回來提供副加成。".to_string(),
                    },
                ],
            },
            PikminDecorLayer {
                layer: 3,
                tier_code: "Layer 3 · B".to_string(),
                title: "曾獲活動加成 — 特定主題與限定活動飾品".to_string(),
                criterion_code: 2,
                criterion_label: "有在活動中出現過額外加成的".to_string(),
                description: "曾在單一月份主題活動、節日或跨界聯名中獲得過額外蘑菇工作力加成；復刻頻率不如 Layer 1–2 固定，但一旦遇到同主題回歸仍會大幅增值。".to_string(),
                accent_color: "#2563eb".to_string(),
                items: vec![
                    PikminDecorEntry {
                        id: "d-valentine".to_string(),
                        name: "情人節貼紙／巧克力系列".to_string(),
                        subtitle: "2 月情人節主題限定".to_string(),
                        bonus_power_label: "曾獲主題活動加成".to_string(),
                        active_this_month: false,
                        obtain_hint: "2 月情人節主題活動".to_string(),
                        tags: vec!["節日限定".to_string(), "曾獲加成".to_string()],
                        owned: false,
                        note: "2 月活動常視年份主題決定是否復刻加成。".to_string(),
                    },
                    PikminDecorEntry {
                        id: "d-playing-cards".to_string(),
                        name: "撲克牌（Playing Cards）".to_string(),
                        subtitle: "卡牌主題活動系列".to_string(),
                        bonus_power_label: "曾獲主題活動加成".to_string(),
                        active_this_month: false,
                        obtain_hint: "撲克牌主題活動花苗".to_string(),
                        tags: vec!["主題活動".to_string(), "曾獲加成".to_string()],
                        owned: false,
                        note: "花色多樣，曾在專屬月份獲得完整活動加成。".to_string(),
                    },
                    PikminDecorEntry {
                        id: "d-coral-summer".to_string(),
                        name: "珊瑚／夏日慶典貼紙／夏季主題飾品".to_string(),
                        subtitle: "特定夏季主題月限定".to_string(),
                        bonus_power_label: "曾獲主題活動加成".to_string(),
                        active_this_month: false,
                        obtain_hint: "夏季限定活動挑戰".to_string(),
                        tags: vec!["夏季主題".to_string(), "曾獲加成".to_string()],
                        owned: false,
                        note: "視當年夏季企劃輪流回歸加成。".to_string(),
                    },
                    PikminDecorEntry {
                        id: "d-mooncake-cheese".to_string(),
                        name: "月餅／起司／烘焙下午茶／派對拉炮等單月主題".to_string(),
                        subtitle: "單月節氣與飲食主題".to_string(),
                        bonus_power_label: "曾獲當月活動加成".to_string(),
                        active_this_month: false,
                        obtain_hint: "各月份專屬主題活動".to_string(),
                        tags: vec!["單月主題".to_string(), "曾獲加成".to_string()],
                        owned: false,
                        note: "在首發當月為最強主力，後續視復刻安排再次登場。".to_string(),
                    },
                    PikminDecorEntry {
                        id: "d-collab-journey".to_string(),
                        name: "實體與聯名活動飾品（Journey 徽章、瑪利歐帽等）".to_string(),
                        subtitle: "跨界聯名與線下售票活動".to_string(),
                        bonus_power_label: "特定活動曾獲加成".to_string(),
                        active_this_month: false,
                        obtain_hint: "Pikmin Bloom Journey、任天堂帳號連結或特殊合作點位".to_string(),
                        tags: vec!["稀有收藏".to_string(), "聯名限定".to_string()],
                        owned: false,
                        note: "收藏稀缺度極高，部分場次曾享專屬工作力加成。".to_string(),
                    },
                ],
            },
            PikminDecorLayer {
                layer: 4,
                tier_code: "Layer 4 · C".to_string(),
                title: "曾獲活動加成 — 地點型稀有／偶發加成飾品".to_string(),
                criterion_code: 2,
                criterion_label: "有在活動中出現過額外加成的".to_string(),
                description: "本質為常駐地點飾品，但包含「冬季貼紙」或具備「稀有飾品（Rare Decor）」升級體系，且曾在特定主題／合作活動中被納入額外加成或任務重點。".to_string(),
                accent_color: "#0891b2".to_string(),
                items: vec![
                    PikminDecorEntry {
                        id: "d-roadside-winter".to_string(),
                        name: "路邊（冬季貼紙／硬幣／稀有硬幣）".to_string(),
                        subtitle: "冬季貼紙曾於冬季活動獲加成".to_string(),
                        bonus_power_label: "偶發季節加成 + 稀有體系".to_string(),
                        active_this_month: false,
                        obtain_hint: "一般路邊偵測器（冬季貼紙限冬季期間）".to_string(),
                        tags: vec!["地點型".to_string(), "稀有飾品".to_string(), "冬季貼紙".to_string()],
                        owned: false,
                        note: "路邊冬季貼紙曾獲冬季蘑菇加成，且路邊已開放稀有金幣系統。".to_string(),
                    },
                    PikminDecorEntry {
                        id: "d-cafe-rare".to_string(),
                        name: "咖啡廳（咖啡杯／稀有咖啡杯）".to_string(),
                        subtitle: "曾配合手搖／咖啡聯名點位登場".to_string(),
                        bonus_power_label: "偶發合作活動 + 稀有體系".to_string(),
                        active_this_month: false,
                        obtain_hint: "咖啡廳地點與台灣 CoCo 等特殊合作點位".to_string(),
                        tags: vec!["地點型".to_string(), "稀有飾品".to_string()],
                        owned: false,
                        note: "基礎 +4 飾品加成，稀有飾品辨識度與收藏價值高。".to_string(),
                    },
                    PikminDecorEntry {
                        id: "d-restaurant-rare".to_string(),
                        name: "餐廳（主廚帽／稀有主廚帽）".to_string(),
                        subtitle: "最早開放稀有變體的經典地點".to_string(),
                        bonus_power_label: "偶發飲食主題 + 稀有體系".to_string(),
                        active_this_month: false,
                        obtain_hint: "餐廳周邊花苗與稀有飾品進度條".to_string(),
                        tags: vec!["地點型".to_string(), "稀有飾品".to_string()],
                        owned: false,
                        note: "容易取得高星等主力色，稀有主廚帽全色可蒐集。".to_string(),
                    },
                    PikminDecorEntry {
                        id: "d-bakery-waterside-salon".to_string(),
                        name: "麵包店／甜點店／理髮廳／水邊（含稀有飾品線）".to_string(),
                        subtitle: "具稀有飾品進階與節慶偶發聯動".to_string(),
                        bonus_power_label: "基礎 +4 · 偶發任務重點".to_string(),
                        active_this_month: false,
                        obtain_hint: "對應地點花苗（可累積點數解鎖稀有飾品禮盒）".to_string(),
                        tags: vec!["地點型".to_string(), "稀有飾品".to_string()],
                        owned: false,
                        note: "平時為同色屬性蘑菇主力，建議保留 8 心高友誼個體。".to_string(),
                    },
                ],
            },
            PikminDecorLayer {
                layer: 5,
                tier_code: "Layer 5 · D".to_string(),
                title: "一般常駐地點飾品（無活動額外加成）".to_string(),
                criterion_code: 3,
                criterion_label: "不在活動中出現過額外加成的".to_string(),
                description: "不會在活動奇異蘑菇享有活動專屬加成，僅提供標準飾品固定 +4 工作力（實際戰力主要取決於皮克敏顏色屬性匹配、紅／金心友誼度與頭頂花朵種類）。適合補足火、水、水晶、電、毒等一般屬性蘑菇隊伍。".to_string(),
                accent_color: "#64748b".to_string(),
                items: vec![
                    PikminDecorEntry {
                        id: "d-nature".to_string(),
                        name: "自然與戶外（森林、公園、海灘、山岳、橋樑）".to_string(),
                        subtitle: "鍬形蟲、橡果、四葉草、貝殼、徽章等".to_string(),
                        bonus_power_label: "基礎飾品 +4（無活動加成）".to_string(),
                        active_this_month: false,
                        obtain_hint: "各地自然景點與公園偵測器".to_string(),
                        tags: vec!["常駐地點".to_string(), "屬性蘑菇填補".to_string()],
                        owned: false,
                        note: "公園四葉草稀有度高，但蘑菇計算仍屬一般飾品基準。".to_string(),
                    },
                    PikminDecorEntry {
                        id: "d-daily-shops".to_string(),
                        name: "生活商圈（超市、便利商店、藥局、電影院、服飾店、書局）".to_string(),
                        subtitle: "蘑菇、香蕉、瓶蓋、零食、牙刷、爆米花等".to_string(),
                        bonus_power_label: "基礎飾品 +4（無活動加成）".to_string(),
                        active_this_month: false,
                        obtain_hint: "日常通勤與商圈步行取得".to_string(),
                        tags: vec!["常駐地點".to_string(), "日常易得".to_string()],
                        owned: false,
                        note: "適合大量挑出紫／岩／紅／黃／藍主力色練滿 8 心打一般屬性香菇。".to_string(),
                    },
                    PikminDecorEntry {
                        id: "d-dining-misc".to_string(),
                        name: "特色餐飲（漢堡店、拉麵店、壽司店、披薩店、咖哩店、墨西哥捲餅）".to_string(),
                        subtitle: "各類美食專屬飾品".to_string(),
                        bonus_power_label: "基礎飾品 +4（無活動加成）".to_string(),
                        active_this_month: false,
                        obtain_hint: "對應餐廳類型偵測器".to_string(),
                        tags: vec!["常駐地點".to_string(), "美食圖鑑".to_string()],
                        owned: false,
                        note: "無活動加成，主要作為圖鑑收集與一般屬性香菇戰力。".to_string(),
                    },
                    PikminDecorEntry {
                        id: "d-transport-culture".to_string(),
                        name: "交通與文化設施（機場、車站、動物園、美術館、郵局、神社寺廟、飯店、體育館、家電行、洗衣店、工具行）".to_string(),
                        subtitle: "紙火車、玩具飛機、畫框、御神籤、郵票等".to_string(),
                        bonus_power_label: "基礎飾品 +4（無活動加成）".to_string(),
                        active_this_month: false,
                        obtain_hint: "旅遊與對應公共設施點位".to_string(),
                        tags: vec!["常駐地點".to_string(), "旅遊收藏".to_string()],
                        owned: false,
                        note: "一般香菇配隊時以同色 + 金心 + 季節花朵為優先考量。".to_string(),
                    },
                ],
            },
        ],
        antigravity_refresh_prompt: build_refresh_prompt(&month),
    }
}

pub fn load_pikmin_data(repo_root: &Path) -> PikminHubData {
    let path = pikmin_store_path(repo_root);
    let mut data = if path.is_file() {
        fs::read_to_string(&path)
            .ok()
            .and_then(|raw| serde_json::from_str::<PikminHubData>(&raw).ok())
            .unwrap_or_else(default_pikmin_data)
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
    if data.decor_layers.len() != 5 {
        return Err("飾品工作力排行榜必須維持 5 個 Layer（Layer 1 ~ Layer 5）".to_string());
    }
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
    fn pikmin_seed_load_update_and_validate_five_layers() {
        let dir = tempdir().unwrap();
        let mut data = load_pikmin_data(dir.path());
        assert_eq!(data.month, "2026-12");
        assert_eq!(data.decor_layers.len(), 5);
        assert!(!data.events.is_empty());
        assert!(!data.event_mushrooms.is_empty());

        // 驗證 5 個 Layer 對應 3 大分類標準
        assert_eq!(data.decor_layers[0].criterion_code, 1);
        assert_eq!(data.decor_layers[1].criterion_code, 1);
        assert_eq!(data.decor_layers[2].criterion_code, 2);
        assert_eq!(data.decor_layers[3].criterion_code, 2);
        assert_eq!(data.decor_layers[4].criterion_code, 3);

        // 切換已擁有並儲存
        data.decor_layers[0].items[0].owned = true;
        let saved = save_pikmin_data(dir.path(), data).unwrap();
        assert!(saved.decor_layers[0].items[0].owned);

        let reloaded = load_pikmin_data(dir.path());
        assert!(reloaded.decor_layers[0].items[0].owned);

        // 若不是 5 層應報錯
        let mut invalid = reloaded;
        invalid.decor_layers.pop();
        assert!(save_pikmin_data(dir.path(), invalid).is_err());
    }
}
