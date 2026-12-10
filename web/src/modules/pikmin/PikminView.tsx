import React, { useCallback, useEffect, useMemo, useState } from 'react';
import type {
  GoogleAuthStatusPublic,
  PikminCustomSection,
  PikminHubData,
  PikminMonthlyCalendarEntry,
  PikminNonEventMushroom,
} from '../../types/companion';
import {
  IconExternal,
  IconSearch,
  IconSparkle,
  IconSprout,
  IconTrophy,
} from '../../shared/Icons';
import {
  DecorBadgeArt,
  FlowerPlantingAnimator,
  HeadFlowerStageGuide,
  HeartGrowthAnimator,
  PikminColorArt,
  SeasonalFlowerArt,
  SecretCaveBattleAnimator,
  SecretCaveRulesAnimator,
  resolvePikminImage,
  type PikminTypeKey,
} from './PikminArtwork';
import { PikminGeminiModal } from './PikminGeminiModal';
import { evaluateGoogleFeature } from '../../utils/googleGuard';

interface PikminViewProps {
  onNotify: (message: string, isError?: boolean) => void;
  googleAuth?: GoogleAuthStatusPublic | null;
  onQuickGoogleLogin?: () => void;
  onOpenGoogleSettings?: () => void;
}

type PikminTab = 'monthly' | 'caves' | 'ranking' | 'planting' | 'hearts' | 'ratio';
type RosterPreset = 'balanced' | 'low_white_winged';

const TAB_LABELS: Record<PikminTab, string> = {
  monthly: '主花，活動，香菇',
  caves: '神秘洞窟攻略',
  ranking: '工作力排行',
  planting: '高效種花攻略',
  hearts: '愛心培育攻略',
  ratio: '皮克敏配比',
};

const BASE_POWER_PIKMIN: Array<{
  key: PikminTypeKey;
  name: string;
  power: number;
  trait: string;
}> = [
  { key: 'purple', name: '紫', power: 6, trait: '最高攻・搬運5x' },
  { key: 'rock', name: '岩', power: 5, trait: '水晶菇主力' },
  { key: 'red', name: '紅', power: 4, trait: '火菇主力' },
  { key: 'yellow', name: '黃', power: 3, trait: '電菇主力' },
  { key: 'blue', name: '藍', power: 3, trait: '水菇主力' },
  { key: 'ice', name: '冰', power: 2, trait: '特色隊伍' },
  { key: 'white', name: '白', power: 2, trait: '毒菇・速搬' },
  { key: 'winged', name: '羽', power: 2, trait: '探險最快' },
];

const FLOWER_COLOR_DOTS: Record<string, string> = {
  白色: '#f8fafc',
  黃色: '#facc15',
  紅色: '#ef4444',
  藍色: '#3b82f6',
};

/** 對應各飾品皮克敏的 Pikipedia 圖鑑連結（官網無網頁版單項圖鑑，Pikipedia 含完整官方圖與分類） */
function resolveDecorCatalogUrl(name: string): string {
  const base = 'https://www.pikminwiki.com/Decor_Pikmin';
  const rules: Array<[string[], string]> = [
    [['手搖鈴', '2025 裝飾', '裝飾球', '聖誕', '歲末'], `${base}#Holiday_ornaments`],
    [['跨年眼鏡', '眼鏡'], `${base}#2024_Glasses`],
    [['農曆新年', '春節'], `${base}#Lunar_New_Year_Ornament`],
    [['冬季貼紙'], `${base}#Winter_Sticker`],
    [['手套', '連指手套'], `${base}#Mitten`],
    [['情人節'], `${base}#Valentine_Sticker`],
    [['巧克力'], `${base}#Chocolate`],
    [['春季貼紙'], `${base}#Spring_Sticker`],
    [['花藝', '盆栽'], `${base}#Reverse_Valentine`],
    [['復活節', '兔耳彩蛋', '彩蛋'], `${base}#Easter_Egg`],
    [['撲克牌'], `${base}#Playing_Card`],
    [['樂器'], `${base}#Tiny_Instrument`],
    [['夏日回憶', '拼圖'], `${base}#Puzzle`],
    [['起司'], `${base}#Cheese`],
    [['衝浪板'], `${base}#Surfboard_Keychain`],
    [['冰淇淋', '刨冰'], `${base}#Ice_Cream`],
    [['麻將'], `${base}#Mahjong_Tile`],
    [['夏日貼紙'], `${base}#Summer_Sticker`],
    [['珊瑚'], `${base}#Coral`],
    [['月餅'], `${base}#Mooncake`],
    [['香腸', '蝴蝶餅'], `${base}#Wurst`],
    [['秋日貼紙'], `${base}#Fall_Sticker`],
    [['南瓜', '萬聖', '彩繪玻璃'], `${base}#Halloween`],
    [['週年', '杯子蛋糕', '花盒', '珠寶'], `${base}#Anniversary`],
    [['餐廳', '主廚帽'], `${base}#Restaurant`],
    [['咖啡廳', '咖啡杯'], `${base}#Café`],
    [['水邊', '魚餌'], `${base}#Waterside`],
    [['麵包店', '法棍'], `${base}#Bakery`],
    [['美髮', '沙龍'], `${base}#Hair_Salon`],
    [['車站', '火車'], `${base}#Station`],
    [['超市', '香蕉'], `${base}#Supermarket`],
    [['公園', '四葉草'], `${base}#Park`],
    [['花牌'], `${base}#Flower_Card`],
    [['西洋棋', '手指滑板', '球鞋'], `${base}#Chess_Piece`],
  ];
  for (const [keywords, url] of rules) {
    if (keywords.some((kw) => name.includes(kw))) return url;
  }
  return base;
}

const FALLBACK_CAVE_RULES_QA: Array<{ badge: string; title: string; bullets: string[] }> = [
  {
    badge: '會遇到什麼',
    title: '皮克敏在洞窟中會遇到什麼情況？',
    bullets: [
      '派出至少 20 隻（系統分為最多 40 隻戰鬥組＋待機替補組），依地圖深度自動推進據點、對抗原生生物並開箱拿寶物（記入寶物圖鑑＋累積稀有飾品點數）。被擊倒絕不會死亡或消失，只會由待機組自動遞補並於結束後安全歸隊。',
    ],
  },
  {
    badge: '行進自動＆打怪手動',
    title: '探索 1～3 天中，需要人為操作打原生生物／Boss 嗎？',
    bullets: [
      '採「據點間自動行進 ＋ 抵達原生生物／Boss 據點手動開戰」混合玩法！皮克敏在地下據點間會自動移動（數小時～1～3 天），抵達守護寶物的原生生物／Boss 時需手動點「GO」開戰 → 集氣按「Charge」突擊 → 怪物眼睛發光準備反擊時按「Whistle」吹哨召回閃避！',
    ],
  },
  {
    badge: '冷卻＆限制',
    title: '什麼情況會冷卻？多久？洞中與冷卻期還能打菇嗎？',
    bullets: [
      '看完戰鬥結果領獎後，該批皮克敏立即休息 24 小時（僅新手免費「起始之地洞窟」免休）。在洞窟探索中（1～3 天）及領獎後 24h 休息期間，這批參戰皮克敏處於鎖定狀態，完全無法打蘑菇、探險、種花或再進洞窟。',
    ],
  },
  {
    badge: '冷卻期能幹嘛',
    title: '冷卻期間可以幹嘛？洞穴有哪些入場限制？',
    bullets: [
      '改派「其他沒進洞窟的皮克敏」照常打菇、種花、探險或開別張洞窟地圖！入場限制：玩家達 Lv.20 解鎖、單隊最少 20 隻（總隊伍達 200+ 時戰鬥組最多 40 隻同時上場）。',
    ],
  },
  {
    badge: '明信片拿地圖',
    title: '明信片拿地圖是什麼意思？觸發機率是多少？',
    bullets: [
      '通關練習洞後，探險／打菇／好友寄來的明信片會「隨機附帶」洞窟地圖（收件時務必點「接收」別誤刪）。官方未公開精確百分比，僅說明「收集滿前 3 張地圖之前機率較高」，之後回歸常態隨機。',
    ],
  },
  {
    badge: '稀有明信片真相',
    title: '怎麼挑明信片送人較容易觸發？有「稀有明信片」嗎？',
    bullets: [
      '明信片本質都一樣，官方沒有「稀有明信片」等級或特定景點／圖案加權！每天多打蘑菇、做探險、跟好友互寄明信片衝「收件總次數」，就是最穩的拿地圖方法。',
    ],
  },
];

const FALLBACK_CAVE_PLAY_QA: Array<{ step: string; title: string; summary: string; bullets: string[] }> = [
  {
    step: '多久能打',
    title: '每天會刷新嗎？拿到新明信片地圖能立刻打嗎？',
    summary: '不會每天自動刷新！有地圖＋20 隻以上空閒皮克敏隨時都能開打。',
    bullets: [
      '收到新明信片附帶的地圖馬上就能開打，不用等隔天刷新。單一隊伍完整跑完「自動探索 1～3 天 ＋ 休息 24h」約 2～4 天一輪。',
    ],
  },
  {
    step: '雙隊輪替',
    title: '「雙隊輪替」是什麼意思？',
    summary: '把「洞窟專用隊 A」與「日常打菇主力 B」分開，避免活動主力被鎖 2～4 天！',
    bullets: [
      '因為進洞探索（1～3 天）＋休息（24h）期間該批皮克敏無法打蘑菇，把高頻常駐地點隊分給 A 隊專門下洞窟，把當月奇異菇與屬性菇主力留在 B 隊打每日 3 場免費蘑菇與種花。',
    ],
  },
  {
    step: '滿星打法',
    title: '如何穩拿高星金寶箱與稀有飾品點數？',
    summary: '出發前「同地點飾品＋滿金心 40 隻」＋ 據點手動三拍打 Boss！',
    bullets: [
      '① 出發前配隊：湊滿 40 隻戰鬥組＋待機替補，優先選同地點類別飾品與滿金心主力；② 抵達 Boss／原生生物據點後：點 GO 攻擊集氣 → 滿格發動 Charge 突擊 → 眼睛發光反擊前按 Whistle 吹哨召回無傷通關！',
    ],
  },
];

const GOLDEN_HEART_TIERS: Array<{
  tier: string;
  tone: 't0' | 't1' | 't2' | 'skip';
  title: string;
  targetCount: string;
  picks: string[];
}> = [
  {
    tier: 'T0 必滿金心',
    tone: 't0',
    title: '紫皮克敏 ＋ 屬性菇主力',
    targetCount: '40～80 隻',
    picks: [
      '紫皮克敏（基礎 6 最高，滿 8 心單隻 30+ 戰力）',
      '紅(火)／藍(水)／黃(電)／岩(水晶) 主力優先（有打毒菇再練白）',
    ],
  },
  {
    tier: 'T1 年度高回報',
    tone: 't1',
    title: '1～12 月常青復刻活動飾品',
    targetCount: '各套 1 輪',
    picks: [
      '聖誕、萬聖節、農曆新年、週年慶、復活節、冰淇淋、麻將',
      '復刻首日直接滿心上場，省下特殊愛心花蜜',
    ],
  },
  {
    tier: 'T2 洞窟主力',
    tone: 't2',
    title: '高頻地點 ＋ 稀有飾品線',
    targetCount: '40～60 隻',
    picks: [
      '餐廳、咖啡廳、水邊、麵包店、美髮沙龍、車站、超市、公園',
      '專供洞窟 A 隊使用，不搶日常打菇主力',
    ],
  },
  {
    tier: '不灌金心',
    tone: 'skip',
    title: '重複貼紙 ／ 過期重複活動隻',
    targetCount: '開圖鑑即放生',
    picks: [
      '重複路邊貼紙、過期多餘活動隻；當月活動靠飾品本身 +200~300，4 紅心即夠用',
    ],
  },
];

const FALLBACK_NON_EVENT_MUSHROOMS: PikminNonEventMushroom[] = [
  {
    category: 'elemental',
    name: '🔥 火蘑菇（Fire）',
    restriction: '嚴格僅限 紅皮克敏（他色無法上場）',
    restrictionTone: 'strict',
    colorBonus: '紅皮克敏專屬（基礎 4 ＋ 屬性菇高倍率）',
    drops: '紅色普通／當季紅色季節花蜜',
    specialNectar: '中 4★ 1顆 / 大 4★ 2顆',
  },
  {
    category: 'elemental',
    name: '💧 水蘑菇（Water）',
    restriction: '嚴格僅限 藍皮克敏（他色無法上場）',
    restrictionTone: 'strict',
    colorBonus: '藍皮克敏專屬（基礎 3 ＋ 屬性菇高倍率）',
    drops: '最稀缺「藍色普通／藍色季節花蜜」',
    specialNectar: '中 4★ 1顆 / 大 4★ 2顆',
  },
  {
    category: 'elemental',
    name: '⚡ 電蘑菇（Electric）',
    restriction: '嚴格僅限 黃皮克敏（他色無法上場）',
    restrictionTone: 'strict',
    colorBonus: '黃皮克敏專屬（基礎 3 ＋ 屬性菇高倍率）',
    drops: '黃色普通／當季黃色季節花蜜',
    specialNectar: '中 4★ 1顆 / 大 4★ 2顆',
  },
  {
    category: 'elemental',
    name: '💎 水晶蘑菇（Crystal）',
    restriction: '嚴格僅限 岩石皮克敏（他色無法上場）',
    restrictionTone: 'strict',
    colorBonus: '岩皮克敏專屬（基礎 5 ＋ 屬性菇高倍率）',
    drops: '白色／多色混合季節花蜜（可替代毒菇補白蜜！）',
    specialNectar: '中 4★ 1顆 / 大 4★ 2顆',
  },
  {
    category: 'elemental',
    name: '☠️ 毒蘑菇（Poison）',
    restriction: '嚴格僅限 白皮克敏（他色無法上場）',
    restrictionTone: 'strict',
    colorBonus: '白皮克敏專屬（基礎 2 ＋ 屬性菇高倍率）',
    drops: '白色／全色隨機季節花蜜（可避開不打）',
    specialNectar: '中 4★ 1顆 / 大 4★ 2顆',
  },
  {
    category: 'normal',
    name: '🍄 紅／黃／藍一般菇',
    restriction: '不限種類（同色 +12，非同色約 +3；紫／岩通用輸出高）',
    restrictionTone: 'flex',
    colorBonus: '紅→紅菇 +12、黃→黃菇 +12、藍→藍菇 +12（比非同色多 +9）',
    drops: '對應紅／黃／藍色普通＆季節花蜜',
    specialNectar: '大菇 4★ 掉 1 顆',
  },
  {
    category: 'normal',
    name: '🍄 紫／粉／白／灰一般菇',
    restriction: '不限種類（同色 +12，非同色約 +3；紫／岩通用輸出高）',
    restrictionTone: 'flex',
    colorBonus: '紫→紫菇 +12、羽→粉菇 +12、白→白菇 +12、岩→灰菇 +12',
    drops: '紫→藍/白蜜；粉→紅/白蜜；白/灰→白/混合蜜',
    specialNectar: '大菇 4★ 掉 1 顆',
  },
  {
    category: 'normal',
    name: '🍄 棕一般菇（Brown）',
    restriction: '不限種類（無棕色皮克敏，全色皆無 +12；直接派紫／岩最高攻）',
    restrictionTone: 'flex',
    colorBonus: '無對應色（全色僅非同色約 +3）；紫基礎 6、岩基礎 5 輸出最強',
    drops: '白／紅／黃／藍隨機普通與季節花蜜',
    specialNectar: '大菇 4★ 掉 1 顆',
  },
];

const CAP300_COLOR_PLANS: Record<
  RosterPreset,
  Array<{
    key: PikminTypeKey;
    name: string;
    count: number;
    pct: number;
    role: string;
    colorHex: string;
  }>
> = {
  low_white_winged: [
    { key: 'purple', name: '紫', count: 65, pct: 21.7, role: '最高攻・洞窟＋一般菇雙隊', colorHex: '#7c3aed' },
    { key: 'red', name: '紅', count: 45, pct: 15.0, role: '火菇滿編＋洞窟備援', colorHex: '#ef4444' },
    { key: 'blue', name: '藍', count: 45, pct: 15.0, role: '水菇滿編（刷藍蜜）', colorHex: '#3b82f6' },
    { key: 'rock', name: '岩', count: 45, pct: 15.0, role: '水晶菇滿編（代補白蜜）', colorHex: '#475569' },
    { key: 'yellow', name: '黃', count: 40, pct: 13.3, role: '電菇滿編', colorHex: '#eab308' },
    { key: 'winged', name: '羽翅', count: 20, pct: 6.7, role: '已壓低！僅留極速探險', colorHex: '#ec4899' },
    { key: 'white', name: '白', count: 15, pct: 5.0, role: '已壓低！避開毒菇省 25 格', colorHex: '#94a3b8' },
    { key: 'ice', name: '冰/彈性', count: 25, pct: 8.3, role: '冰凍收藏＋孵苗空位', colorHex: '#0ea5e9' },
  ],
  balanced: [
    { key: 'red', name: '紅', count: 40, pct: 13.3, role: '火菇滿編', colorHex: '#ef4444' },
    { key: 'blue', name: '藍', count: 40, pct: 13.3, role: '水菇・藍蜜', colorHex: '#3b82f6' },
    { key: 'yellow', name: '黃', count: 40, pct: 13.3, role: '電菇滿編', colorHex: '#eab308' },
    { key: 'rock', name: '岩', count: 40, pct: 13.3, role: '水晶菇・副攻', colorHex: '#475569' },
    { key: 'white', name: '白', count: 40, pct: 13.3, role: '毒菇滿編', colorHex: '#94a3b8' },
    { key: 'purple', name: '紫', count: 45, pct: 15.0, role: '最強輸出・洞窟', colorHex: '#7c3aed' },
    { key: 'winged', name: '羽翅', count: 35, pct: 11.7, role: '極速探險', colorHex: '#ec4899' },
    { key: 'ice', name: '冰/彈性', count: 20, pct: 6.8, role: '冰凍＋孵苗空位', colorHex: '#0ea5e9' },
  ],
};

const CAP300_DECOR_PLAN: Array<{
  id: string;
  label: string;
  range: string;
  pct: number;
  accent: string;
  bullets: string[];
}> = [
  {
    id: 'layer1-recurring',
    label: '1～12 月年度復刻飾品',
    range: '120～140 隻（43%）',
    pct: 43,
    accent: '#dc2626',
    bullets: ['聖誕／萬聖／春節／週年／彩蛋／冰品／麻將各色留 1 隻', '同時兼任屬性菇隊員'],
  },
  {
    id: 'cave-locations',
    label: '稀有線 ＋ 高頻洞窟地點',
    range: '110～130 隻（40%）',
    pct: 40,
    accent: '#059669',
    bullets: ['餐廳／咖啡／水邊／麵包／美髮／車站／超市／公園', '支撐洞窟 A 隊與稀有飾品升級'],
  },
  {
    id: 'monthly-rotating',
    label: '當月活動動態區',
    range: '20～40 隻（12%）',
    pct: 12,
    accent: '#d97706',
    bullets: ['當月全留衝奇異菇；跨月後收斂為每色 1 隻'],
  },
  {
    id: 'release-rule',
    label: '孵苗空位＆放生規則',
    range: '預留 15～20 格（5%）',
    pct: 5,
    accent: '#6366f1',
    bullets: ['放生前餵 1 顆藍色普通花蜜 → 穩定回收 10 瓣藍花瓣！'],
  },
];

function parseMonthNumber(monthStr: string): number {
  const parts = monthStr.split('-');
  const m = Number(parts[1]);
  if (Number.isFinite(m) && m >= 1 && m <= 12) return m;
  return new Date().getMonth() + 1;
}

export const PikminView: React.FC<PikminViewProps> = ({
  onNotify,
  googleAuth,
  onQuickGoogleLogin,
  onOpenGoogleSettings,
}) => {
  const geminiGuard = evaluateGoogleFeature(googleAuth, 'gemini');
  const canUseGemini = geminiGuard.allowed;
  const [data, setData] = useState<PikminHubData | null>(null);
  const [loading, setLoading] = useState(true);
  const [activeTab, setActiveTab] = useState<PikminTab>('monthly');
  const [rosterPreset, setRosterPreset] = useState<RosterPreset>('low_white_winged');
  const [geminiModalOpen, setGeminiModalOpen] = useState(false);

  const [searchQuery, setSearchQuery] = useState('');

  const loadData = useCallback(async () => {
    setLoading(true);
    try {
      const res = await fetch('/api/pikmin');
      if (!res.ok) throw new Error(`HTTP ${res.status}`);
      const payload: PikminHubData = await res.json();
      setData(payload);
    } catch (err) {
      onNotify(
        err instanceof Error ? `載入皮克敏資訊失敗：${err.message}` : '載入皮克敏資訊失敗',
        true
      );
    } finally {
      setLoading(false);
    }
  }, [onNotify]);

  useEffect(() => {
    void loadData();
  }, [loadData]);

  const layer1 = data?.decorLayers?.[0] ?? null;

  const top10Items = useMemo(() => {
    const items = layer1?.items ?? [];
    const q = searchQuery.trim().toLowerCase();
    if (!q) return items;
    return items.filter(
      (item) =>
        item.name.toLowerCase().includes(q) ||
        item.subtitle.toLowerCase().includes(q) ||
        item.obtainHint.toLowerCase().includes(q) ||
        item.tags.some((t) => t.toLowerCase().includes(q))
    );
  }, [layer1, searchQuery]);

  // Deduplicated 1~12月 all boosted Pikmin list (zero duplicates across the entire year!)
  const dedupedAnnualCalendar = useMemo(() => {
    const months: PikminMonthlyCalendarEntry[] = data?.monthlyCalendarBoosts ?? [];
    const seen = new Set<string>();
    return months.map((entry) => {
      const uniqueDecors: string[] = [];
      for (const raw of entry.decors) {
        const clean = raw.replace(/（.*?）/g, '').trim();
        if (!clean || seen.has(clean)) continue;
        seen.add(clean);
        uniqueDecors.push(clean);
      }
      return { ...entry, decors: uniqueDecors };
    });
  }, [data?.monthlyCalendarBoosts]);

  if (loading && !data) {
    return (
      <div className="pikmin-stage">
        <div className="pikmin-loading">正在載入皮克敏情報...</div>
      </div>
    );
  }

  if (!data) {
    return (
      <div className="pikmin-stage">
        <div className="pikmin-loading">無法載入皮克敏資料，請重新整理頁面。</div>
      </div>
    );
  }

  const activeMonthNum = parseMonthNumber(data.month);
  const seasonalFlowerItems =
    data.flowerOfMonth.seasonalFlowerItems && data.flowerOfMonth.seasonalFlowerItems.length > 0
      ? data.flowerOfMonth.seasonalFlowerItems
      : data.flowerOfMonth.seasonalFlowers.map((name, idx) => ({
          id: `sf-${idx}`,
          name,
          artKey: ['wood-sorrel', 'poinsettia', 'snowdrop', 'salvia', 'primrose', 'geranium'][
            idx % 6
          ],
          tag: idx === 0 ? '本月主花 +5' : '當季花蜜',
        }));

  const monthlyBoosts = data.monthlyBoostPikmin ?? [];
  const activeColorPlan = CAP300_COLOR_PLANS[rosterPreset];
  const caveRules =
    data.caveGuide?.rules && data.caveGuide.rules.length > 0
      ? data.caveGuide.rules
      : FALLBACK_CAVE_RULES_QA;
  const caveBestPlays =
    data.caveGuide?.bestPlays && data.caveGuide.bestPlays.length > 0
      ? data.caveGuide.bestPlays
      : FALLBACK_CAVE_PLAY_QA;
  const nonEventMushrooms =
    data.nonEventMushrooms && data.nonEventMushrooms.length > 0
      ? data.nonEventMushrooms
      : FALLBACK_NON_EVENT_MUSHROOMS;

  const customSectionsForTab = (tab: PikminTab): PikminCustomSection[] =>
    (data.customSections ?? []).filter((s) => s.tab === tab);

  const renderCustomSections = (tab: PikminTab) => {
    const list = customSectionsForTab(tab);
    if (list.length === 0) return null;
    return list.map((sec) => (
      <div key={sec.id} className="pikmin-guide-panel">
        <div className="pikmin-guide-panel-head">
          <span className="pikmin-guide-num is-indigo">{sec.badge || '自訂區塊'}</span>
          <h3>{sec.title}</h3>
        </div>
        {sec.summary && (
          <p className="pikmin-flower-note" style={{ marginBottom: 10 }}>
            {sec.summary}
          </p>
        )}
        {sec.items.length > 0 && (
          <ul className="pikmin-guide-bullets">
            {sec.items.map((it, idx) => (
              <li key={idx}>{it}</li>
            ))}
          </ul>
        )}
      </div>
    ));
  };

  return (
    <div className="pikmin-stage">
      <div className="pikmin-container">
        {/* Compact Header */}
        <header className="pikmin-header">
          <div className="pikmin-header-left">
            <span className="pikmin-hero-icon">
              <IconSprout size={20} />
            </span>
            <div>
              <div className="pikmin-eyebrow-row">
                <span className="pikmin-month-badge">{data.month}</span>
                {data.gameVersion && <span className="pikmin-chip soft">{data.gameVersion}</span>}
              </div>
              <h1 className="pikmin-h1">皮克敏資訊</h1>
            </div>
          </div>

          <div className="pikmin-header-actions">
            <button
              type="button"
              className={`btn-primary btn-sm ${!canUseGemini ? 'is-google-locked' : ''}`}
              onClick={() => {
                if (!geminiGuard.allowed) {
                  if (geminiGuard.layer === 'login') {
                    onQuickGoogleLogin?.();
                    return;
                  }
                  onNotify(geminiGuard.reason, true);
                  onOpenGoogleSettings?.();
                  return;
                }
                setGeminiModalOpen(true);
              }}
              title={
                canUseGemini
                  ? '先與 Google Gemini 對話釐清，確認後再產出 Plan 修改皮克敏資訊畫面'
                  : geminiGuard.reason
              }
            >
              <IconSparkle size={13} />
              {canUseGemini ? '詢問Gemini' : '🔒 詢問Gemini'}
            </button>
          </div>
        </header>

        {/* 6 Concise Tabs (Default: 主花，活動，香菇) */}
        <nav className="pikmin-subtabs" aria-label="皮克敏資訊分類" role="tablist">
          {(
            [
              ['monthly', '主花，活動，香菇'],
              ['caves', '神秘洞窟攻略'],
              ['ranking', '工作力排行'],
              ['planting', '高效種花攻略'],
              ['hearts', '愛心培育攻略'],
              ['ratio', '皮克敏配比'],
            ] as Array<[PikminTab, string]>
          ).map(([tabKey, label]) => (
            <button
              key={tabKey}
              type="button"
              role="tab"
              aria-selected={activeTab === tabKey}
              className={`pikmin-subtab ${activeTab === tabKey ? 'active' : ''}`}
              onClick={() => setActiveTab(tabKey)}
            >
              {tabKey === 'ranking' && <IconTrophy size={13} />}
              {label}
            </button>
          ))}
        </nav>

        {/* ================= TAB 1: 主花，活動，香菇 ================= */}
        {activeTab === 'monthly' && (
          <section className="pikmin-section">
            <div className="pikmin-flower-showcase">
              <div className="pikmin-flower-hero">
                <img
                  src={
                    resolvePikminImage(data.flowerOfMonth.imageUrl) ||
                    resolvePikminImage('/pikmin/flower-wood-sorrel.jpg')
                  }
                  alt={data.flowerOfMonth.name}
                  className="pikmin-flower-hero-img"
                />
                <div className="pikmin-flower-hero-body">
                  <span className="pikmin-flower-pill">
                    <IconSparkle size={12} />
                    {data.month} 主花
                  </span>
                  <strong className="pikmin-flower-name">{data.flowerOfMonth.name}</strong>
                  <p className="pikmin-flower-note">{data.flowerOfMonth.bonusNote}</p>
                  <div className="pikmin-color-dots-row">
                    {data.flowerOfMonth.colors.map((c) => (
                      <span key={c} className="pikmin-color-pill">
                        <span
                          className="pikmin-color-dot"
                          style={{ backgroundColor: FLOWER_COLOR_DOTS[c] || '#94a3b8' }}
                        />
                        {c}
                      </span>
                    ))}
                  </div>
                </div>
              </div>

              <div className="pikmin-seasonal-strip">
                <div className="pikmin-strip-title">當季 6 種花蜜</div>
                <div className="pikmin-seasonal-grid">
                  {seasonalFlowerItems.map((fl) => (
                    <div key={fl.id} className="pikmin-seasonal-card">
                      <SeasonalFlowerArt artKey={fl.artKey} size={40} />
                      <div className="pikmin-seasonal-meta">
                        <strong>{fl.name}</strong>
                        <span>{fl.tag || '當季花蜜'}</span>
                      </div>
                    </div>
                  ))}
                </div>
              </div>
            </div>

            <div className="pikmin-section-head">
              <h2>焦點活動（{data.month}）</h2>
            </div>

            <div className="pikmin-events-grid">
              {data.events.map((evt) => (
                <article key={evt.id} className="pikmin-event-card visual">
                  {evt.imageUrl && (
                    <div className="pikmin-event-cover-wrap">
                      <img
                        src={resolvePikminImage(evt.imageUrl)}
                        alt={evt.title}
                        className="pikmin-event-cover"
                        loading="lazy"
                      />
                      <span className={`pikmin-evt-badge floating ${evt.status}`}>{evt.badge}</span>
                      <span className="pikmin-evt-dates floating">
                        {evt.startDate.slice(5)} ~{' '}
                        {evt.endDate.length > 5 ? evt.endDate.slice(5) : evt.endDate}
                      </span>
                    </div>
                  )}
                  <div className="pikmin-event-card-body">
                    <h3 className="pikmin-evt-title">{evt.title}</h3>
                    <ul className="pikmin-bullet-list compact">
                      {evt.highlights.map((h, i) => (
                        <li key={i}>{h}</li>
                      ))}
                    </ul>
                    {evt.featuredDecors.length > 0 && (
                      <div className="pikmin-evt-foot">
                        {evt.featuredDecors.map((d) => (
                          <span key={d} className="pikmin-chip accent">
                            {d}
                          </span>
                        ))}
                      </div>
                    )}
                  </div>
                </article>
              ))}
            </div>

            <div className="pikmin-section-head">
              <h2>活動香菇</h2>
            </div>

            <div className="pikmin-mushrooms-grid">
              {data.eventMushrooms.map((m) => (
                <article
                  key={m.id}
                  className={`pikmin-mushroom-card ${m.mushroomType === 'giant_event' ? 'is-giant' : ''}`}
                >
                  <div className="pikmin-mush-top-visual">
                    <img
                      src={
                        resolvePikminImage(m.imageUrl) ||
                        resolvePikminImage('/pikmin/mushroom-bizarre.jpg')
                      }
                      alt={m.name}
                      className="pikmin-mush-thumb"
                      loading="lazy"
                    />
                    <div className="pikmin-mush-head-info">
                      <span className={`pikmin-mush-type ${m.mushroomType}`}>
                        {m.mushroomType === 'giant_event' ? '週末巨大' : '全月常駐'}
                      </span>
                      <h3 className="pikmin-mush-title">{m.name}</h3>
                      <div className="pikmin-mush-pills">
                        <span className="pikmin-chip soft">{m.schedule}</span>
                        <span className="pikmin-chip accent">{m.bullhornLimit}</span>
                      </div>
                    </div>
                  </div>

                  <div className="pikmin-chip-list">
                    {m.strongestDecors.map((d) => (
                      <span key={d} className="pikmin-chip boost">
                        {d}
                      </span>
                    ))}
                  </div>

                  <ul className="pikmin-bullet-list compact">
                    {m.drops.map((d, i) => (
                      <li key={`drop-${i}`}>掉落：{d}</li>
                    ))}
                    {m.strategyTips.map((tip, i) => (
                      <li key={`tip-${i}`}>{tip}</li>
                    ))}
                  </ul>
                </article>
              ))}
            </div>
            {renderCustomSections('monthly')}
          </section>
        )}

        {/* ================= TAB 2: 神秘洞窟攻略（超直白 Q&A ＋ 動畫） ================= */}
        {activeTab === 'caves' && (
          <section className="pikmin-section">
            <div className="pikmin-cave-hero compact">
              <img
                src={resolvePikminImage('/pikmin/event-secret-caves.jpg')}
                alt="神秘洞窟"
                className="pikmin-cave-hero-img"
              />
              <div className="pikmin-cave-hero-body">
                <h2>神秘洞窟攻略</h2>
                <div className="pikmin-cave-quick-stats">
                  <span className="pikmin-chip accent">20～40 隻入場（自動行進＋手動打 Boss）</span>
                  <span className="pikmin-chip boost">洞中＋休 24h 無法打菇／探險</span>
                </div>
              </div>
            </div>

            {/* Part 1: 機制規則總整理（白話 Q&A ＋ 互動動畫） */}
            <div className="pikmin-guide-panel">
              <div className="pikmin-guide-panel-head">
                <span className="pikmin-guide-num">一、機制規則總整理</span>
              </div>

              <SecretCaveRulesAnimator />

              <div className="pikmin-qa-grid">
                {caveRules.map((item) => (
                  <article key={item.title} className="pikmin-qa-card">
                    <span className="pikmin-cave-badge">{item.badge}</span>
                    <h4>{item.title}</h4>
                    {item.bullets.map((b, idx) => (
                      <p key={idx}>{b}</p>
                    ))}
                  </article>
                ))}
              </div>
            </div>

            {/* Part 2: 實戰滿星通關與高收益循環技巧 */}
            <div className="pikmin-guide-panel">
              <div className="pikmin-guide-panel-head">
                <span className="pikmin-guide-num is-gold">二、實戰滿星通關與高收益循環技巧</span>
              </div>

              <SecretCaveBattleAnimator />

              <div className="pikmin-qa-grid three-col">
                {caveBestPlays.map((item) => (
                  <article key={item.title} className="pikmin-qa-card is-play">
                    <span className="pikmin-cave-step-pill">{item.step}</span>
                    <h4>{item.title}</h4>
                    {item.summary && <p style={{ fontWeight: 600 }}>{item.summary}</p>}
                    {item.bullets.map((b, idx) => (
                      <p key={idx}>{b}</p>
                    ))}
                  </article>
                ))}
              </div>
            </div>
            {renderCustomSections('caves')}
          </section>
        )}

        {/* ================= TAB 3: 工作力排行 ================= */}
        {activeTab === 'ranking' && layer1 && (
          <section className="pikmin-section">
            {/* Unified Panel: 1～12 月年度必加成 × 本月主力（不重複＋全連結圖鑑） */}
            <div className="pikmin-guide-panel">
              <div className="pikmin-guide-panel-head" style={{ justifyContent: 'space-between' }}>
                <span className="pikmin-guide-num is-gold">1～12 月年度必加成 × 本月主力</span>
                <a
                  href="https://pikminbloom.com"
                  target="_blank"
                  rel="noopener noreferrer"
                  className="btn-ghost btn-sm"
                >
                  <IconExternal size={12} />
                  Pikmin Bloom 官網
                </a>
              </div>

              {/* 本月生效主力（直接與 1~12 月結合） */}
              {monthlyBoosts.length > 0 && (
                <div className="pikmin-cal12-detail">
                  <div className="pikmin-cal12-detail-head">
                    <strong>本月限定主力（{data.month}）</strong>
                    <span className="pikmin-active-pill">本月生效中</span>
                  </div>
                  <div className="pikmin-monthly-boost-row">
                    {monthlyBoosts.map((mb) => (
                      <a
                        key={mb.id}
                        href={resolveDecorCatalogUrl(mb.name)}
                        target="_blank"
                        rel="noopener noreferrer"
                        className="pikmin-monthly-boost-card compact is-link"
                        title={`開啟「${mb.name}」飾品圖鑑`}
                      >
                        <DecorBadgeArt
                          artKey={mb.artKey}
                          imageUrl={mb.imageUrl}
                          alt={mb.name}
                          size={42}
                        />
                        <div className="pikmin-monthly-boost-info">
                          <span className="pikmin-boost-tier">{mb.tier}</span>
                          <strong>
                            {mb.name} <IconExternal size={10} />
                          </strong>
                          <div className="pikmin-monthly-boost-bonus">{mb.bonusLabel}</div>
                        </div>
                      </a>
                    ))}
                  </div>
                </div>
              )}

              {/* 1～12 月所有必加成飾品（去重、每隻皆可點開圖鑑） */}
              <div className="pikmin-cal12-grid">
                {dedupedAnnualCalendar.map((entry) => {
                  const isCurrent = entry.monthNum === activeMonthNum;
                  return (
                    <div
                      key={entry.monthNum}
                      className={`pikmin-cal12-cell static ${isCurrent ? 'is-current' : ''}`}
                    >
                      <div className="pikmin-cal12-top">
                        <strong>{entry.monthLabel}</strong>
                        <span className="pikmin-cal12-theme">{entry.theme}</span>
                      </div>
                      <div className="pikmin-cal12-links">
                        {entry.decors.map((d) => (
                          <a
                            key={d}
                            href={resolveDecorCatalogUrl(d)}
                            target="_blank"
                            rel="noopener noreferrer"
                            className={`pikmin-decor-link-pill ${isCurrent ? 'is-current' : ''}`}
                            title={`查看 ${d} 圖鑑`}
                          >
                            <span>{d}</span>
                            <IconExternal size={9} />
                          </a>
                        ))}
                      </div>
                    </div>
                  );
                })}
              </div>
            </div>

            {/* Top 10 · 常駐核心（極簡標頭、無收藏與刪除） */}
            <div className="pikmin-layer-card">
              <div
                className="pikmin-layer-head"
                style={{ borderLeftColor: layer1.accentColor }}
              >
                <div className="pikmin-layer-head-left">
                  <span
                    className="pikmin-tier-badge"
                    style={{
                      backgroundColor: `${layer1.accentColor}16`,
                      color: layer1.accentColor,
                      borderColor: `${layer1.accentColor}40`,
                    }}
                  >
                    {layer1.tierCode}
                  </span>
                </div>
                <div className="pikmin-search-wrap compact">
                  <IconSearch size={13} />
                  <input
                    type="text"
                    className="pikmin-search-input"
                    placeholder="篩選 Top 10..."
                    value={searchQuery}
                    onChange={(e) => setSearchQuery(e.target.value)}
                  />
                </div>
              </div>

              {top10Items.length === 0 ? (
                <div className="pikmin-layer-empty">無符合條件的飾品</div>
              ) : (
                <div className="pikmin-top10-grid">
                  {top10Items.map((item, idx) => {
                    const rankNum = item.rank ?? idx + 1;
                    return (
                      <a
                        key={item.id}
                        href={resolveDecorCatalogUrl(item.name)}
                        target="_blank"
                        rel="noopener noreferrer"
                        className="pikmin-top10-card is-link"
                        title={`開啟「${item.name}」飾品圖鑑`}
                      >
                        <div className="pikmin-top10-art">
                          <span className={`pikmin-rank-medal r${rankNum <= 3 ? rankNum : 'n'}`}>
                            #{rankNum}
                          </span>
                          <DecorBadgeArt
                            artKey={item.artKey}
                            imageUrl={item.imageUrl}
                            alt={item.name}
                            size={46}
                          />
                        </div>

                        <div className="pikmin-top10-body">
                          <div className="pikmin-decor-top">
                            <strong>{item.name}</strong>
                            <IconExternal size={12} />
                          </div>

                          <div className="pikmin-decor-power">{item.bonusPowerLabel}</div>
                          {item.note && <div className="pikmin-decor-note">{item.note}</div>}

                          <div className="pikmin-chip-list">
                            {item.tags.map((tag) => (
                              <span key={tag} className="pikmin-chip mini">
                                {tag}
                              </span>
                            ))}
                          </div>
                        </div>
                      </a>
                    );
                  })}
                </div>
              )}
            </div>

            {/* Compact 8-Color Base Power Reference */}
            <div className="pikmin-guide-panel">
              <div className="pikmin-guide-panel-head">
                <span className="pikmin-guide-num">8 色基礎戰力</span>
                <h3>單體攻擊 ＝ 基礎力 ＋ 愛心(最高+20) ＋ 飾品(+4 / 活動+300) ＋ 主花(+5)</h3>
              </div>
              <div className="pikmin-base-power-grid compact">
                {BASE_POWER_PIKMIN.map((p) => (
                  <div key={p.key} className="pikmin-base-card">
                    <PikminColorArt kind={p.key} size={34} />
                    <div className="pikmin-base-meta">
                      <div className="pikmin-base-top">
                        <strong>{p.name}</strong>
                        <span className="pikmin-base-num">{p.power}</span>
                      </div>
                      <span>{p.trait}</span>
                    </div>
                  </div>
                ))}
              </div>
            </div>
            {renderCustomSections('ranking')}
          </section>
        )}

        {/* ================= TAB 4: 高效種花攻略 ================= */}
        {activeTab === 'planting' && (
          <section className="pikmin-section">
            <div className="pikmin-guide-panel">
              <div className="pikmin-guide-panel-head">
                <span className="pikmin-guide-num">種花動畫</span>
                <h3>40 隻滿編・5m 格 5 分鐘冷卻・速度 ≤ 20 km/h</h3>
              </div>

              <FlowerPlantingAnimator />

              <ul className="pikmin-guide-bullets">
                {(data.plantingTips && data.plantingTips.length > 0
                  ? data.plantingTips
                  : [
                      '滿編 40 隻：同樣花瓣種植面積最大',
                      '直線／大圈走：5m 格冷卻 5 分鐘，原地繞圈空燒花瓣',
                      '速度 ≤ 20 km/h：快走／慢跑／單車最佳，超速停止種花',
                      '花苞餵稀有蜜拿 2 倍花瓣；大花圈內目標花 >160 朵保底開花',
                    ]
                ).map((tip, idx) => (
                  <li key={idx}>{tip}</li>
                ))}
              </ul>
            </div>

            <div className="pikmin-guide-panel">
              <div className="pikmin-guide-panel-head">
                <span className="pikmin-guide-num is-gold">花苞 2x 採收</span>
                <h3>頭頂花朵 6 階段圖解</h3>
              </div>
              <HeadFlowerStageGuide />
            </div>
            {renderCustomSections('planting')}
          </section>
        )}

        {/* ================= TAB 5: 愛心培育攻略 ================= */}
        {activeTab === 'hearts' && (
          <section className="pikmin-section">
            <div className="pikmin-cave-hero compact">
              <img
                src={resolvePikminImage('/pikmin/pikmin-squad.jpg')}
                alt="皮克敏愛心培育"
                className="pikmin-cave-hero-img"
              />
              <div className="pikmin-cave-hero-body">
                <span className="pikmin-flower-pill">滿 8 金心 ＝ 單體 +20 戰力</span>
                <h2>愛心培育攻略</h2>
                <div className="pikmin-cave-quick-stats">
                  <span className="pikmin-chip soft">紅心 1～4：每顆 +1</span>
                  <span className="pikmin-chip boost">金心 5～8：每顆 +4（4 倍！）</span>
                  <span className="pikmin-chip accent">餵 5 次停手防光頭</span>
                </div>
              </div>
            </div>

            <div className="pikmin-guide-panel">
              <div className="pikmin-guide-panel-head">
                <span className="pikmin-guide-num is-gold">動畫圖解</span>
                <h3>金心戰力暴漲・5/6 餵蜜法則・好感來源排行</h3>
              </div>
              <HeartGrowthAnimator />
              <div className="pikmin-low-ww-callout" style={{ marginTop: 12 }}>
                <div>
                  <strong>🌼 走路／種花會提高愛心嗎？</strong>
                  「<strong>種花</strong>」會！每次結束種花時，當時在<strong>隊伍中（Active Squad）</strong>的皮克敏可獲好感度（<strong>每 24 小時最多 1 次</strong>）。「<strong>單純走路</strong>」不會直接加愛心，只用來孵花苗與讓光頭／葉子長回花苞。
                </div>
                <div>
                  <strong>🚫 為什麼不要餵食到「光頭（第 6 次）」？</strong>
                  ① <strong>性價比暴跌</strong>：第 5 次享 <strong>+10 巨額好感</strong>，第 6 次拔光變光頭只給 +1；② <strong>中斷 2 小時免費循環</strong>：停在 5/6 等 2 小時即可重置再吃下一輪 +10，變光頭後<strong>完全不能餵花蜜</strong>（得走滿 ~1,800～2,000 步或等隔天重置才長回葉子）；③ <strong>打蘑菇戰力下降</strong>：光頭頭頂花朵加成為 <strong>+0</strong>（比本月主花 +5 少高達全隊 200 戰力！）。
                </div>
              </div>
            </div>

            <div className="pikmin-guide-panel">
              <div className="pikmin-guide-panel-head">
                <span className="pikmin-guide-num">投資優先序</span>
                <h3>哪些皮克敏最值得練滿 8 顆金心？</h3>
              </div>

              <div className="pikmin-gold-grid">
                {GOLDEN_HEART_TIERS.map((g) => (
                  <article key={g.tier} className={`pikmin-gold-card tone-${g.tone}`}>
                    <div className="pikmin-gold-card-top">
                      <span className={`pikmin-gold-badge tone-${g.tone}`}>{g.tier}</span>
                      <span className="pikmin-gold-count">{g.targetCount}</span>
                    </div>
                    <h4>{g.title}</h4>
                    <ul className="pikmin-bullet-list compact">
                      {g.picks.map((p, idx) => (
                        <li key={idx}>{p}</li>
                      ))}
                    </ul>
                  </article>
                ))}
              </div>
            </div>
            {renderCustomSections('hearts')}
          </section>
        )}

        {/* ================= TAB 6: 皮克敏配比（含非活動香菇總表 ＋ 壓低白／羽方案） ================= */}
        {activeTab === 'ratio' && (
          <section className="pikmin-section">
            {/* Part 1: 能否壓低白＆羽翅分析 ＋ 雙方案切換 */}
            <div className="pikmin-guide-panel">
              <div className="pikmin-guide-panel-head" style={{ justifyContent: 'space-between' }}>
                <div style={{ display: 'flex', alignItems: 'center', gap: 10, flexWrap: 'wrap' }}>
                  <span className="pikmin-guide-num is-indigo">300 隻最佳配比</span>
                  <h3>可以壓低白色與羽翅！避開毒蘑菇可多騰出 35～45 格給紫／岩／洞窟隊</h3>
                </div>
                <div className="pikmin-mini-toggle-group">
                  <button
                    type="button"
                    className={`pikmin-mini-toggle ${rosterPreset === 'low_white_winged' ? 'active' : ''}`}
                    onClick={() => setRosterPreset('low_white_winged')}
                  >
                    精簡白／羽（推薦・避毒菇）
                  </button>
                  <button
                    type="button"
                    className={`pikmin-mini-toggle ${rosterPreset === 'balanced' ? 'active' : ''}`}
                    onClick={() => setRosterPreset('balanced')}
                  >
                    標準全能（含毒菇滿編）
                  </button>
                </div>
              </div>

              <div className="pikmin-low-ww-callout">
                <div>
                  <strong>✅ 白色可壓到 15 隻（省 25 格）：</strong>
                  白皮克敏基礎攻僅 2（全色最低），唯一剛需是「毒蘑菇」。只要<strong>主動略過毒蘑菇</strong>（白花蜜打水晶菇／奇異菇一樣大量掉），留 15 隻收藏＋小搬運即可！
                </div>
                <div>
                  <strong>✅ 羽翅可壓到 20 隻（省 15 格）：</strong>
                  目前<strong>沒有羽翅專屬的屬性蘑菇</strong>，粉蘑菇也不限色（紫／岩可打）。羽翅只用來高速撿果實／花苗，15～20 隻綽綽有餘！
                </div>
                <div>
                  <strong>🚀 省下的 40 格怎麼補？</strong>
                  直接加碼 <strong>紫（45→65 隻）</strong> 與 <strong>紅／藍／岩（各 45 隻）</strong>，就算 40 隻去跑洞窟＋休 24h，外面打火／水／水晶與奇異菇照樣滿編！
                </div>
              </div>

              <div className="pikmin-roster-block">
                <div className="pikmin-roster-subhead">
                  <h4>
                    一、顏色配比（{rosterPreset === 'low_white_winged' ? '精簡白／羽版' : '標準全能版'} · 總計 300 隻）
                  </h4>
                </div>
                <div className="pikmin-stacked-bar" aria-label="300 隻顏色比例條">
                  {activeColorPlan.map((c) => (
                    <div
                      key={c.key}
                      className="pikmin-stacked-seg"
                      style={{ width: `${c.pct}%`, backgroundColor: c.colorHex }}
                      title={`${c.name}：${c.count} 隻`}
                    >
                      <span>{c.count}</span>
                    </div>
                  ))}
                </div>
                <div className="pikmin-color-ratio-grid">
                  {activeColorPlan.map((c) => (
                    <div key={c.key} className="pikmin-color-ratio-card compact">
                      <div className="pikmin-color-ratio-head">
                        <PikminColorArt kind={c.key} size={36} />
                        <div className="pikmin-color-ratio-title">
                          <div className="pikmin-color-ratio-row">
                            <strong>{c.name}皮克敏</strong>
                            <span className="pikmin-ratio-count">{c.count} 隻</span>
                          </div>
                          <span className="pikmin-color-ratio-role">{c.role}</span>
                        </div>
                      </div>
                    </div>
                  ))}
                </div>
              </div>

              <div className="pikmin-roster-block">
                <div className="pikmin-roster-subhead">
                  <h4>二、裝飾共格配比（43% / 40% / 12% / 5%）</h4>
                </div>
                <div className="pikmin-stacked-bar" aria-label="300 隻飾品比例條">
                  {CAP300_DECOR_PLAN.map((d) => (
                    <div
                      key={d.id}
                      className="pikmin-stacked-seg"
                      style={{ width: `${d.pct}%`, backgroundColor: d.accent }}
                      title={`${d.label}：${d.range}`}
                    >
                      <span>{d.pct}%</span>
                    </div>
                  ))}
                </div>
                <div className="pikmin-decor-ratio-grid">
                  {CAP300_DECOR_PLAN.map((d) => (
                    <article
                      key={d.id}
                      className="pikmin-decor-ratio-card"
                      style={{ borderTopColor: d.accent }}
                    >
                      <div className="pikmin-decor-ratio-top">
                        <strong>{d.label}</strong>
                        <span
                          className="pikmin-decor-ratio-pill"
                          style={{
                            color: d.accent,
                            backgroundColor: `${d.accent}14`,
                            borderColor: `${d.accent}40`,
                          }}
                        >
                          {d.range}
                        </span>
                      </div>
                      <ul className="pikmin-bullet-list compact">
                        {d.bullets.map((b, idx) => (
                          <li key={idx}>{b}</li>
                        ))}
                      </ul>
                    </article>
                  ))}
                </div>
              </div>
            </div>

            {/* Part 2: 所有非活動種類香菇：皮克敏限制、同色加成與掉落物總表 */}
            <div className="pikmin-guide-panel">
              <div className="pikmin-guide-panel-head">
                <span className="pikmin-guide-num">非活動香菇總表</span>
                <h3>五大屬性菇（嚴格限色・掉 2 顆愛心蜜）＆ 一般彩色菇同色 +12 加成與掉落物</h3>
              </div>

              <div className="pikmin-mush-table-wrap">
                <table className="pikmin-mush-table">
                  <thead>
                    <tr>
                      <th>香菇種類</th>
                      <th>皮克敏種類限制</th>
                      <th>同色／特定加成</th>
                      <th>主要花蜜掉落</th>
                      <th>特殊愛心花蜜</th>
                    </tr>
                  </thead>
                  <tbody>
                    {nonEventMushrooms.map((row) => (
                      <tr key={row.name}>
                        <td>
                          <strong>{row.name}</strong>
                        </td>
                        <td>
                          <span className={`pikmin-mush-restrict ${row.restrictionTone}`}>
                            {row.restriction}
                          </span>
                        </td>
                        <td>{row.colorBonus || '—'}</td>
                        <td>{row.drops}</td>
                        <td className="mono">{row.specialNectar}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            </div>
            {renderCustomSections('ratio')}
          </section>
        )}
      </div>

      {/* 詢問 Gemini（參考 Jira 4 階段對話室＋Implementation Plan） */}
      <PikminGeminiModal
        open={geminiModalOpen}
        activeTab={activeTab}
        activeTabLabel={TAB_LABELS[activeTab]}
        currentData={data}
        onClose={() => setGeminiModalOpen(false)}
        onPlanExecuted={(resp) => {
          setData(resp.data);
        }}
        onNotify={onNotify}
      />
    </div>
  );
};
