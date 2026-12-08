import React, { useCallback, useEffect, useMemo, useState } from 'react';
import type { PikminDecorEntry, PikminHubData } from '../types/companion';
import {
  IconBookOpen,
  IconCheck,
  IconCopy,
  IconPlus,
  IconRefresh,
  IconSearch,
  IconSparkle,
  IconSprout,
  IconTrash,
  IconTrophy,
} from './Icons';
import {
  DecorBadgeArt,
  FlowerPlantingAnimator,
  HeadFlowerStageGuide,
  PikminColorArt,
  SeasonalFlowerArt,
  resolvePikminImage,
  type PikminTypeKey,
} from './PikminArtwork';

interface PikminViewProps {
  onNotify: (message: string, isError?: boolean) => void;
}

type PikminTab = 'all' | 'events' | 'ranking' | 'guides';

const BASE_POWER_PIKMIN: Array<{
  key: PikminTypeKey;
  name: string;
  power: number;
  trait: string;
}> = [
  { key: 'purple', name: '紫皮克敏', power: 6, trait: '基礎最高・搬運 5 倍' },
  { key: 'rock', name: '岩石皮克敏', power: 5, trait: '水晶蘑菇主力' },
  { key: 'red', name: '紅皮克敏', power: 4, trait: '火屬性蘑菇主力' },
  { key: 'yellow', name: '黃皮克敏', power: 3, trait: '電屬性蘑菇主力' },
  { key: 'blue', name: '藍皮克敏', power: 3, trait: '水屬性蘑菇主力' },
  { key: 'ice', name: '冰凍皮克敏', power: 3, trait: '冬季／特色隊伍' },
  { key: 'white', name: '白皮克敏', power: 2, trait: '毒蘑菇主力・跑得快' },
  { key: 'winged', name: '羽翅皮克敏', power: 2, trait: '探險飛行最快' },
];

const FLOWER_COLOR_DOTS: Record<string, string> = {
  白色: '#f8fafc',
  黃色: '#facc15',
  紅色: '#ef4444',
  藍色: '#3b82f6',
};

const GOLDEN_HEART_TIERS: Array<{
  tier: string;
  tone: 't0' | 't1' | 't2' | 'skip';
  title: string;
  targetCount: string;
  picks: string[];
  reason: string;
}> = [
  {
    tier: 'T0 必練滿金心',
    tone: 't0',
    title: '紫皮克敏 ＋ 五大屬性蘑菇主力隊',
    targetCount: '優先 40～80 隻',
    picks: [
      '紫皮克敏（基礎 6 最高，全隊滿 8 心單隻常駐可破 30+ 戰力）',
      '五色屬性蘑菇核心：紅（火）／藍（水）／黃（電）／岩（水晶）／白（毒）各挑主力',
      '優先挑「同時擁有 Layer 1 活動飾品或稀有飾品線」的個體，一隻多用最省花蜜',
    ],
    reason:
      '金心 5～8 顆每顆 +4（滿 4 金心額外 +16，是紅心的 4 倍！）。屬性蘑菇只能派對應抗性色系，這 5 色＋萬用紫皮克敏每天都會出戰，回報率最高。',
  },
  {
    tier: 'T1 年度高回報',
    tone: 't1',
    title: 'Layer 1 常青復刻活動飾品',
    targetCount: '各系列保留 1～2 套',
    picks: [
      '聖誕／歲末裝飾、萬聖節（南瓜燈／糖果）、農曆新年、週年慶系列',
      '花牌、麻將牌、復活節彩蛋、冰淇淋等每年高頻復刻飾品',
    ],
    reason:
      '每年復刻活動時會再次獲得「活動奇異蘑菇」高額加成，本身已滿 8 金心就能在復刻首日立刻拉滿星等，不用臨時硬灌特殊愛心花蜜。',
  },
  {
    tier: 'T2 洞窟探索主力',
    tone: 't2',
    title: '神秘洞窟高頻地點飾品（含稀有飾品線）',
    targetCount: '主力 40～60 隻',
    picks: [
      '餐廳、咖啡廳、麵包店、甜點店、美髮沙龍、水邊、公園、超市、車站',
      '同地點盡量分散 8 種顏色，並先練有「稀有飾品（Rare Decor）」點數線的類別',
    ],
    reason:
      '神秘洞窟會針對「指定地點飾品＋高友誼愛心」給額外戰力加成，且探索後該批皮克敏會進入 24 小時休息冷卻，至少需要 2 輪高金心主力輪替才不會斷檔。',
  },
  {
    tier: '不建議灌金心',
    tone: 'skip',
    title: '重複路邊貼紙 ／ 一次性重複活動卡',
    targetCount: '僅留圖鑑，多餘放生',
    picks: [
      '重複的普通路邊貼紙（Roadside Sticker）與已解鎖圖鑑的普通地點重複隻',
      '當月活動結束後多出來的同色重複隻（例如超過 1 隻的重複手搖鈴）',
    ],
    reason:
      '在 300 隻上限下，花大量特殊愛心花蜜練日後會放生的重複隻非常虧；當月活動靠的是飾品本身 +200~+300 加成，紅心 4 顆就夠用，活動結束只留 1 套最愛的慢慢養金心即可。',
  },
];

const CAP300_COLOR_PLAN: Array<{
  key: PikminTypeKey;
  name: string;
  count: number;
  pct: number;
  role: string;
  reason: string;
  colorHex: string;
}> = [
  {
    key: 'red',
    name: '紅皮克敏',
    count: 40,
    pct: 13.3,
    role: '火屬性蘑菇滿編隊',
    reason: '火蘑菇強制抗火（僅紅可出戰），40 隻剛好湊滿單場滿編上限，且基礎力 4 表現穩健。',
    colorHex: '#ef4444',
  },
  {
    key: 'blue',
    name: '藍皮克敏',
    count: 40,
    pct: 13.3,
    role: '水屬性蘑菇滿編隊',
    reason: '水蘑菇唯一抗性色，打水蘑菇也是穩定取得稀有「藍色花蜜」的關鍵來源，必留滿 40 隻。',
    colorHex: '#3b82f6',
  },
  {
    key: 'yellow',
    name: '黃皮克敏',
    count: 40,
    pct: 13.3,
    role: '電屬性蘑菇滿編隊',
    reason: '電蘑菇唯一抗性色，湊滿 40 隻才能在單人或組隊打大／中電蘑菇時穩定拿高星果實。',
    colorHex: '#eab308',
  },
  {
    key: 'rock',
    name: '岩石皮克敏',
    count: 40,
    pct: 13.3,
    role: '水晶蘑菇滿編 ＋ 洞窟副打手',
    reason: '水晶蘑菇唯一抗性色；基礎力高達 5（僅次於紫），無屬性或洞窟戰也能頂上主力輸出。',
    colorHex: '#475569',
  },
  {
    key: 'white',
    name: '白皮克敏',
    count: 40,
    pct: 13.3,
    role: '毒屬性蘑菇滿編 ＋ 高速搬運',
    reason: '毒蘑菇唯一抗性色；雖然基礎力 2，但打毒蘑菇抗性倍率極高，且搬運速度全色最快。',
    colorHex: '#94a3b8',
  },
  {
    key: 'purple',
    name: '紫皮克敏',
    count: 45,
    pct: 15.0,
    role: '全能核心輸出 ＋ 洞窟主力',
    reason: '基礎攻擊力 6 全色最高、單隻搬運力等於 5 隻！多配 5 隻緩衝，確保打完神秘洞窟進入 24h 休息後，打一般／灰色／奇異蘑菇依然有滿編高攻戰力。',
    colorHex: '#7c3aed',
  },
  {
    key: 'winged',
    name: '羽翅皮克敏',
    count: 35,
    pct: 11.7,
    role: '高速探險 ＋ 粉／奇異蘑菇支援',
    reason: '目前沒有羽翅專屬的屬性蘑菇；35 隻已夠應付高速探險與洞窟補位，加上當月活動羽翅飾品即可輕鬆滿 40 隻。',
    colorHex: '#ec4899',
  },
  {
    key: 'ice',
    name: '冰凍 ＋ 活動孵化彈性格',
    count: 20,
    pct: 6.8,
    role: '冰凍收藏 ＋ 當月新苗緩衝空間',
    reason: '預留給冰凍皮克敏（目前飾品種數較少）與每月孵化活動花苗的「呼吸空間」，避免背包卡死在 300/300 無法領苗或拔苗。',
    colorHex: '#0ea5e9',
  },
];

const CAP300_DECOR_PLAN: Array<{
  id: string;
  label: string;
  range: string;
  pct: number;
  accent: string;
  summary: string;
  bullets: string[];
  why: string;
}> = [
  {
    id: 'layer1-recurring',
    label: 'Layer 1 常青復刻活動飾品',
    range: '120～140 隻（約 43%）',
    pct: 43,
    accent: '#dc2626',
    summary: '保留 Top 10 高頻復刻系列，每系列各色留 1 隻（共 7～8 隻／套）',
    bullets: [
      '必留：聖誕／歲末裝飾、萬聖節、農曆新年、週年慶、花牌、麻將牌、復活節、冰淇淋、拼圖',
      '每色皆有一隻常青飾品，能同時兼任「五色屬性蘑菇隊員」，格位完全不浪費！',
    ],
    why: '活動奇異蘑菇給的戰力加成為 +200～+300+，遠超普通飾品（+4）。留住高頻復刻飾品＝一年之中有超過一半的月份開局即擁有一線戰力。',
  },
  {
    id: 'cave-locations',
    label: '神秘洞窟高頻地點 ＋ 稀有飾品線',
    range: '110～130 隻（約 40%）',
    pct: 40,
    accent: '#059669',
    summary: '精選常見城市地點飾品，每個地點分散保留不同顏色並養高金心',
    bullets: [
      '優先地點：餐廳、咖啡廳、麵包店、甜點店、美髮沙龍、水邊、公園、超市、車站、電影院',
      '同步推進「稀有飾品（Rare Decor）」解鎖等級，並覆蓋洞窟指定地點加成條件',
    ],
    why: '神秘洞窟不只看基礎顏色，還會對符合洞窟主題的「地點飾品」給額外戰力與閃亮值（Sparklium）；且洞窟探索後會休息 24 小時，需要足夠深度才能每天無縫推進。',
  },
  {
    id: 'monthly-rotating',
    label: '當月活動輪替主力（動態區）',
    range: '20～40 隻（約 12%）',
    pct: 12,
    accent: '#d97706',
    summary: '當月活動期間全數保留衝奇異蘑菇，跨月後收斂為「各色 1 隻」',
    bullets: [
      '活動進行中（如本月手搖鈴）：不管重複幾隻都先留著上場打巨大奇異蘑菇',
      '隔月 1 號加成消失後：只留每色最滿意（或已高愛心）的 1 隻，其餘果斷放生換 10 瓣花瓣',
    ],
    why: '飾品圖鑑一旦點亮就永久保留！只留當月動態位能把 300 格空間發揮到極致，既能打滿當月獎勵，又不會被過期重複苗塞爆背包。',
  },
  {
    id: 'release-rule',
    label: '彈性緩衝與果斷放生區',
    range: '預留 15～20 空位（約 5%）',
    pct: 5,
    accent: '#6366f1',
    summary: '只靠圖鑑紀錄、不必常駐背包的類型，解鎖後直接放生領花瓣',
    bullets: [
      '優先放生：重複路邊貼紙（Roadside）、重複普通硬幣、超過 1 隻的過期活動飾品',
      '放生前先餵 1 顆「藍色一般花蜜」再放生，可直接回收 10 瓣藍色普通花瓣！',
    ],
    why: '永遠保留 15～20 格空位，解社群日或活動 Stage 任務「拔出 N 隻皮克敏」時才不會卡關；這套「顏色 × 飾品共格」配法能讓 300 隻同時兼顧全屬性蘑菇與每日神秘洞窟！',
  },
];

function makeId(prefix: string): string {
  return `${prefix}-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 6)}`;
}

export const PikminView: React.FC<PikminViewProps> = ({ onNotify }) => {
  const [data, setData] = useState<PikminHubData | null>(null);
  const [loading, setLoading] = useState(true);
  const [saving, setSaving] = useState(false);
  const [activeTab, setActiveTab] = useState<PikminTab>('all');

  const [searchQuery, setSearchQuery] = useState('');
  const [copiedPrompt, setCopiedPrompt] = useState(false);

  // Add custom entry to Layer 1 Top 10 list
  const [addFormOpen, setAddFormOpen] = useState(false);
  const [newDecorName, setNewDecorName] = useState('');
  const [newDecorSubtitle, setNewDecorSubtitle] = useState('');
  const [newDecorBonus, setNewDecorBonus] = useState('');
  const [newDecorHint, setNewDecorHint] = useState('');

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
    loadData();
  }, [loadData]);

  const persistData = useCallback(
    async (next: PikminHubData, successMsg?: string) => {
      setSaving(true);
      try {
        const res = await fetch('/api/pikmin', {
          method: 'PUT',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify(next),
        });
        if (!res.ok) throw new Error(`HTTP ${res.status}`);
        const saved: PikminHubData = await res.json();
        setData(saved);
        if (successMsg) onNotify(successMsg);
      } catch (err) {
        onNotify(err instanceof Error ? `更新失敗：${err.message}` : '更新失敗', true);
      } finally {
        setSaving(false);
      }
    },
    [onNotify]
  );

  const handleReset = async () => {
    setSaving(true);
    try {
      const res = await fetch('/api/pikmin/reset', { method: 'POST' });
      if (!res.ok) throw new Error(`HTTP ${res.status}`);
      const reset: PikminHubData = await res.json();
      setData(reset);
      onNotify('已重設為最新 2026-12 皮克敏預設情報');
    } catch (err) {
      onNotify(err instanceof Error ? `重設失敗：${err.message}` : '重設失敗', true);
    } finally {
      setSaving(false);
    }
  };

  const handleCopyRefreshPrompt = () => {
    if (!data) return;
    navigator.clipboard?.writeText(data.antigravityRefreshPrompt).catch(() => {});
    setCopiedPrompt(true);
    onNotify('已複製情報更新指令，可貼給 Antigravity 自動查詢並更新');
    window.setTimeout(() => setCopiedPrompt(false), 2200);
  };

  const layer1 = data?.decorLayers?.[0] ?? null;

  const handleToggleOwned = (itemId: string) => {
    if (!data || !layer1) return;
    const next: PikminHubData = {
      ...data,
      decorLayers: data.decorLayers.map((l, idx) =>
        idx !== 0
          ? l
          : {
              ...l,
              items: l.items.map((it) => (it.id === itemId ? { ...it, owned: !it.owned } : it)),
            }
      ),
    };
    void persistData(next);
  };

  const handleDeleteDecor = (itemId: string, name: string) => {
    if (!data || !layer1) return;
    const next: PikminHubData = {
      ...data,
      decorLayers: data.decorLayers.map((l, idx) =>
        idx !== 0 ? l : { ...l, items: l.items.filter((it) => it.id !== itemId) }
      ),
    };
    void persistData(next, `已移除「${name}」`);
  };

  const handleAddDecor = (e: React.FormEvent) => {
    e.preventDefault();
    if (!data || !layer1 || !newDecorName.trim()) return;
    const nextRank = layer1.items.length + 1;
    const newItem: PikminDecorEntry = {
      id: makeId('d-custom'),
      rank: nextRank,
      name: newDecorName.trim(),
      subtitle: newDecorSubtitle.trim() || '自訂常態飾品',
      bonusPowerLabel: newDecorBonus.trim() || '高頻活動復刻加成',
      activeThisMonth: false,
      obtainHint: newDecorHint.trim() || '活動任務或季節復刻',
      tags: ['自訂'],
      owned: false,
      note: '',
      artKey: 'rotation',
      imageUrl: null,
    };
    const next: PikminHubData = {
      ...data,
      decorLayers: data.decorLayers.map((l, idx) =>
        idx === 0 ? { ...l, items: [...l.items, newItem] } : l
      ),
    };
    setNewDecorName('');
    setNewDecorSubtitle('');
    setNewDecorBonus('');
    setNewDecorHint('');
    setAddFormOpen(false);
    void persistData(next, `已新增「${newItem.name}」至 Top 排行`);
  };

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

  const ownedCount = useMemo(
    () => (layer1?.items ?? []).filter((i) => i.owned).length,
    [layer1]
  );

  if (loading && !data) {
    return (
      <div className="pikmin-stage">
        <div className="pikmin-loading">正在載入皮克敏最新情報與圖鑑...</div>
      </div>
    );
  }

  if (!data) {
    return (
      <div className="pikmin-stage">
        <div className="pikmin-loading">無法載入皮克敏資料，請重新整理。</div>
      </div>
    );
  }

  const seasonalFlowerItems =
    data.flowerOfMonth.seasonalFlowerItems && data.flowerOfMonth.seasonalFlowerItems.length > 0
      ? data.flowerOfMonth.seasonalFlowerItems
      : data.flowerOfMonth.seasonalFlowers.map((name, idx) => ({
          id: `sf-${idx}`,
          name,
          artKey: ['wood-sorrel', 'poinsettia', 'snowdrop', 'salvia', 'primrose', 'geranium'][
            idx % 6
          ],
          tag: idx === 0 ? '本月主花 +5' : '冬季季節花',
        }));

  const monthlyBoosts = data.monthlyBoostPikmin ?? [];

  return (
    <div className="pikmin-stage">
      <div className="pikmin-container">
        {/* Top Compact Hero Header */}
        <header className="pikmin-header">
          <div className="pikmin-header-left">
            <span className="pikmin-hero-icon">
              <IconSprout size={20} />
            </span>
            <div>
              <div className="pikmin-eyebrow-row">
                <span className="pikmin-month-badge">{data.month} 當月情報</span>
                <span className="pikmin-source-hint">{data.sourceNote}</span>
              </div>
              <h1 className="pikmin-h1">皮克敏資訊圖鑑與攻略</h1>
            </div>
          </div>

          <div className="pikmin-header-actions">
            <button
              type="button"
              className="btn-secondary btn-sm"
              onClick={handleCopyRefreshPrompt}
              title="複製指令給 Antigravity 自動查詢最新月份並更新"
            >
              {copiedPrompt ? <IconCheck size={13} /> : <IconCopy size={13} />}
              {copiedPrompt ? '已複製更新指令' : '透過 Gemini 更新'}
            </button>
            <button
              type="button"
              className="btn-ghost btn-sm"
              onClick={handleReset}
              disabled={saving}
            >
              重設預設
            </button>
            <button
              type="button"
              className="btn-icon sm"
              onClick={loadData}
              disabled={loading}
              title="重新載入"
            >
              <IconRefresh size={14} />
            </button>
          </div>
        </header>

        {/* Sub-navigation Tabs */}
        <nav className="pikmin-subtabs" aria-label="皮克敏資訊分類">
          <button
            type="button"
            className={`pikmin-subtab ${activeTab === 'all' ? 'active' : ''}`}
            onClick={() => setActiveTab('all')}
          >
            全部總覽
          </button>
          <button
            type="button"
            className={`pikmin-subtab ${activeTab === 'events' ? 'active' : ''}`}
            onClick={() => setActiveTab('events')}
          >
            主花・活動・香菇
          </button>
          <button
            type="button"
            className={`pikmin-subtab ${activeTab === 'ranking' ? 'active' : ''}`}
            onClick={() => setActiveTab('ranking')}
          >
            <IconTrophy size={13} />
            工作力排行（Top 10 ＋ 本月加成）
          </button>
          <button
            type="button"
            className={`pikmin-subtab ${activeTab === 'guides' ? 'active' : ''}`}
            onClick={() => setActiveTab('guides')}
          >
            <IconBookOpen size={13} />
            種花動畫・滿金心・300 隻配比與攻略
          </button>
        </nav>

        {/* ================= SECTION 1: FLOWER OF MONTH + VISUAL EVENTS + MUSHROOMS ================= */}
        {(activeTab === 'all' || activeTab === 'events') && (
          <section className="pikmin-section">
            {/* Flower of the Month Visual Spotlight + 6 Seasonal Flower Cards */}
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
                    {data.month} 本月主花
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
                <div className="pikmin-strip-title">當季 6 種果實花蜜</div>
                <div className="pikmin-seasonal-grid">
                  {seasonalFlowerItems.map((fl) => (
                    <div key={fl.id} className="pikmin-seasonal-card">
                      <SeasonalFlowerArt artKey={fl.artKey} size={42} />
                      <div className="pikmin-seasonal-meta">
                        <strong>{fl.name}</strong>
                        <span>{fl.tag || '冬季花蜜'}</span>
                      </div>
                    </div>
                  ))}
                </div>
              </div>
            </div>

            {/* Visual Event Cards (Concise) */}
            <div className="pikmin-section-head">
              <h2>當月焦點活動（{data.month}）</h2>
              <button
                type="button"
                className="btn-ghost btn-sm"
                onClick={() => setActiveTab('guides')}
              >
                看完整條列攻略 →
              </button>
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
                        {evt.startDate.slice(5)} ~ {evt.endDate.length > 5 ? evt.endDate.slice(5) : evt.endDate}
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

            {/* Compact Event Mushrooms with Image */}
            <div className="pikmin-section-head" style={{ marginTop: 4 }}>
              <h2>當月活動香菇</h2>
              <span className="pikmin-section-sub">週末集中打巨大場次＋每日 3 次大聲公</span>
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
                        {m.mushroomType === 'giant_event' ? '週末限定 · 巨大場次' : '全月常駐'}
                      </span>
                      <h3 className="pikmin-mush-title">{m.name}</h3>
                      <div className="pikmin-mush-pills">
                        <span className="pikmin-chip soft">{m.schedule}</span>
                        <span className="pikmin-chip accent">{m.bullhornLimit}</span>
                      </div>
                    </div>
                  </div>

                  <div className="pikmin-chip-list">
                    <span className="pikmin-tag-label">主力加成：</span>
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
          </section>
        )}

        {/* ================= SECTION 2: LAYER 1 TOP 10 + MONTHLY BOOST SIDEBAR ================= */}
        {(activeTab === 'all' || activeTab === 'ranking') && layer1 && (
          <section className="pikmin-section">
            <div className="pikmin-section-head">
              <div>
                <h2>飾品工作力排行（Layer 1 · 常態前十名 ＋ 本月限定加成）</h2>
                <span className="pikmin-section-sub">
                  左欄：歷年最常復刻加成的常青 Top 10（已收藏 {ownedCount} / {layer1.items.length}）｜右欄：{data.month} 當月加成皮克敏
                </span>
              </div>
              <button
                type="button"
                className="btn-secondary btn-sm"
                onClick={() => setAddFormOpen((v) => !v)}
              >
                <IconPlus size={13} />
                {addFormOpen ? '收合新增' : '自訂條目'}
              </button>
            </div>

            {addFormOpen && (
              <form className="pikmin-add-form" onSubmit={handleAddDecor}>
                <div className="pikmin-add-grid">
                  <input
                    type="text"
                    className="ui-input sm"
                    placeholder="飾品系列名稱（必填）"
                    value={newDecorName}
                    onChange={(e) => setNewDecorName(e.target.value)}
                    required
                  />
                  <input
                    type="text"
                    className="ui-input sm"
                    placeholder="包含款式（副標題）"
                    value={newDecorSubtitle}
                    onChange={(e) => setNewDecorSubtitle(e.target.value)}
                  />
                  <input
                    type="text"
                    className="ui-input sm"
                    placeholder="復刻頻率／加成（例：每年春季回歸）"
                    value={newDecorBonus}
                    onChange={(e) => setNewDecorBonus(e.target.value)}
                  />
                  <input
                    type="text"
                    className="ui-input sm"
                    placeholder="取得方式"
                    value={newDecorHint}
                    onChange={(e) => setNewDecorHint(e.target.value)}
                  />
                </div>
                <div className="pikmin-add-foot">
                  <button
                    type="button"
                    className="btn-ghost btn-sm"
                    onClick={() => setAddFormOpen(false)}
                  >
                    取消
                  </button>
                  <button type="submit" className="btn-primary btn-sm" disabled={saving}>
                    <IconPlus size={12} />
                    加入排行
                  </button>
                </div>
              </form>
            )}

            <div className="pikmin-ranking-split">
              {/* LEFT: Layer 1 Permanent Top 10 */}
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
                    <div>
                      <h3 className="pikmin-layer-title">{layer1.title}</h3>
                      <p className="pikmin-layer-desc">{layer1.description}</p>
                    </div>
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
                  <div className="pikmin-layer-empty">無符合搜尋條件的飾品</div>
                ) : (
                  <div className="pikmin-top10-grid">
                    {top10Items.map((item, idx) => {
                      const rankNum = item.rank ?? idx + 1;
                      return (
                        <div
                          key={item.id}
                          className={`pikmin-top10-card ${item.activeThisMonth ? 'is-active-month' : ''} ${item.owned ? 'is-owned' : ''}`}
                        >
                          <div className="pikmin-top10-art">
                            <span className={`pikmin-rank-medal r${rankNum <= 3 ? rankNum : 'n'}`}>
                              #{rankNum}
                            </span>
                            <DecorBadgeArt
                              artKey={item.artKey}
                              imageUrl={item.imageUrl}
                              alt={item.name}
                              size={54}
                            />
                          </div>

                          <div className="pikmin-top10-body">
                            <div className="pikmin-decor-top">
                              <div className="pikmin-decor-name-row">
                                <strong>{item.name}</strong>
                                {item.activeThisMonth && (
                                  <span className="pikmin-active-pill">本月生效</span>
                                )}
                              </div>
                              <button
                                type="button"
                                className={`pikmin-owned-btn ${item.owned ? 'owned' : ''}`}
                                onClick={() => handleToggleOwned(item.id)}
                                disabled={saving}
                              >
                                {item.owned ? <IconCheck size={11} /> : null}
                                {item.owned ? '已收藏' : '收藏'}
                              </button>
                            </div>

                            <div className="pikmin-decor-sub">{item.subtitle}</div>
                            <div className="pikmin-decor-power">{item.bonusPowerLabel}</div>
                            {item.note && <div className="pikmin-decor-note">{item.note}</div>}

                            <div className="pikmin-decor-foot">
                              <div className="pikmin-chip-list">
                                {item.tags.map((tag) => (
                                  <span key={tag} className="pikmin-chip mini">
                                    {tag}
                                  </span>
                                ))}
                              </div>
                              <button
                                type="button"
                                className="btn-icon sm cal-food-del-btn"
                                onClick={() => handleDeleteDecor(item.id, item.name)}
                                title="刪除此條目"
                              >
                                <IconTrash size={12} />
                              </button>
                            </div>
                          </div>
                        </div>
                      );
                    })}
                  </div>
                )}
              </div>

              {/* RIGHT: Monthly Boost Pikmin Panel */}
              <aside className="pikmin-monthly-boost-panel">
                <div className="pikmin-monthly-boost-head">
                  <span className="pikmin-active-pill">本月限定加成</span>
                  <h3>{data.month} 必派皮克敏清單</h3>
                  <p>打本月奇異蘑菇與巨大場次享最高加成</p>
                </div>

                <div className="pikmin-monthly-boost-list">
                  {monthlyBoosts.map((mb) => (
                    <div key={mb.id} className="pikmin-monthly-boost-card">
                      <DecorBadgeArt
                        artKey={mb.artKey}
                        imageUrl={mb.imageUrl}
                        alt={mb.name}
                        size={52}
                      />
                      <div className="pikmin-monthly-boost-info">
                        <span className="pikmin-boost-tier">{mb.tier}</span>
                        <strong>{mb.name}</strong>
                        <div className="pikmin-monthly-boost-bonus">{mb.bonusLabel}</div>
                        <div className="pikmin-monthly-boost-hint">{mb.obtainHint}</div>
                      </div>
                    </div>
                  ))}
                </div>
              </aside>
            </div>
          </section>
        )}

        {/* ================= SECTION 3: GUIDES (ANIMATED PLANTING / POWER / DETAILED EVENTS) ================= */}
        {(activeTab === 'all' || activeTab === 'guides') && (
          <section className="pikmin-section">
            <div className="pikmin-section-head">
              <h2>實用攻略與補充說明</h2>
              <span className="pikmin-section-sub">互動動畫看懂種花、單體工作力拆解、頭頂花朵圖解與當月詳細攻略</span>
            </div>

            {/* Guide A: Best Flower Planting Method with Animations */}
            <div className="pikmin-guide-panel">
              <div className="pikmin-guide-panel-head">
                <span className="pikmin-guide-num">攻略 1</span>
                <div>
                  <h3>最佳的種花方式（互動動畫圖解）</h3>
                  <p>掌握 40 隻滿編、5m 格子 5 分鐘冷卻、以及 15–20 km/h 速度上限</p>
                </div>
              </div>

              <FlowerPlantingAnimator />

              <ul className="pikmin-guide-bullets">
                <li>
                  <strong>隊伍務必塞滿 40 隻皮克敏：</strong>種植面積最大，消耗同樣花瓣數能種出最多花朵。
                </li>
                <li>
                  <strong>直線行走或大圈路線：</strong>每個約 5m × 5m 的格子種過後會冷卻 5 分鐘，原地徘徊或短距折返只會空燒稀有花瓣。
                </li>
                <li>
                  <strong>控制速度在 15–20 km/h 以內：</strong>快走、慢跑或慢速單車效率最佳；搭公車／捷運超速會自動停止種花。
                </li>
                <li>
                  <strong>開大花與東西向微技巧：</strong>沿大花外圈走大圓（東西向覆蓋略優於南北向），先看計數有在爬升再換上稀有花瓣。
                </li>
              </ul>
            </div>

            {/* Guide B: How to Increase Individual Pikmin Work Power */}
            <div className="pikmin-guide-panel">
              <div className="pikmin-guide-panel-head">
                <span className="pikmin-guide-num">攻略 2</span>
                <div>
                  <h3>如何提高單體皮克敏的工作力？</h3>
                  <p>單體總攻擊力 ＝ 基礎色系 ＋ 友誼愛心 ＋ 飾品加成 ＋ 頭頂花朵 ＋ 蘑菇屬性匹配</p>
                </div>
              </div>

              {/* 8 Pikmin Banner + Base Power Cards */}
              <div className="pikmin-squad-banner">
                <img
                  src={resolvePikminImage('/pikmin/pikmin-squad.jpg')}
                  alt="8 種皮克敏全體圖鑑"
                  className="pikmin-squad-banner-img"
                  loading="lazy"
                />
                <div className="pikmin-base-power-grid">
                  {BASE_POWER_PIKMIN.map((p) => (
                    <div key={p.key} className="pikmin-base-card">
                      <PikminColorArt kind={p.key} size={38} />
                      <div className="pikmin-base-meta">
                        <div className="pikmin-base-top">
                          <strong>{p.name}</strong>
                          <span className="pikmin-base-num">基礎 {p.power}</span>
                        </div>
                        <span>{p.trait}</span>
                      </div>
                    </div>
                  ))}
                </div>
              </div>

              {/* 4 Key Boost Pillars */}
              <div className="pikmin-power-pillars">
                <div className="pikmin-pillar-card">
                  <strong>❤️ 友誼愛心（最高 +20）</strong>
                  <ul>
                    <li>紅心（1～4 顆）：每滿 1 顆 <code>+1</code>（共 +4）。</li>
                    <li>
                      <strong>金心（5～8 顆）：每滿 1 顆 <code>+4</code>（4 金心額外 +16！）</strong>
                    </li>
                    <li>衝心最快：餵「特殊愛心花蜜」＋每天派去打蘑菇與探險。</li>
                  </ul>
                </div>

                <div className="pikmin-pillar-card">
                  <strong>🎀 飾品加成（+4 → 活動 +300）</strong>
                  <ul>
                    <li>一般常駐飾品：穿上固定 <code>+4</code>。</li>
                    <li>
                      <strong>當月活動飾品打奇異蘑菇：單隻暴增 <code>+200 ~ +300+</code></strong>，優先度遠高於滿心普通皮克敏。
                    </li>
                  </ul>
                </div>

                <div className="pikmin-pillar-card">
                  <strong>🍄 蘑菇顏色與屬性匹配</strong>
                  <ul>
                    <li>一般彩色蘑菇：同色系 <code>+12</code>（異色僅 <code>+3</code>）。</li>
                    <li>屬性蘑菇（火／水／水晶／電／毒）：派對應抗性色系享大幅倍率加成。</li>
                  </ul>
                </div>
              </div>

              {/* Beginner-Friendly 6-Stage Head Flower Visual Guide */}
              <HeadFlowerStageGuide />
            </div>

            {/* Guide C: Detailed Bulleted Event Guides (2026-12) */}
            <div className="pikmin-guide-panel">
              <div className="pikmin-guide-panel-head">
                <span className="pikmin-guide-num">攻略 3</span>
                <div>
                  <h3>{data.month} 最新活動詳細攻略（分主題條列版）</h3>
                  <p>完整整理時間、任務保底、新玩法機制與每日最佳節奏</p>
                </div>
              </div>

              <div className="pikmin-detailed-guides-stack">
                {data.events.map((evt) => (
                  <article key={`guide-${evt.id}`} className="pikmin-detailed-event-card">
                    <div className="pikmin-detailed-event-head">
                      {evt.imageUrl && (
                        <img
                          src={resolvePikminImage(evt.imageUrl)}
                          alt={evt.title}
                          className="pikmin-detailed-event-thumb"
                          loading="lazy"
                        />
                      )}
                      <div>
                        <div className="pikmin-eyebrow-row">
                          <span className={`pikmin-evt-badge ${evt.status}`}>{evt.badge}</span>
                          <span className="pikmin-evt-dates">
                            {evt.startDate} ~ {evt.endDate}
                          </span>
                        </div>
                        <h4>{evt.title}</h4>
                        <p>{evt.summary}</p>
                      </div>
                    </div>

                    <div className="pikmin-detailed-sections-grid">
                      {(evt.detailSections && evt.detailSections.length > 0
                        ? evt.detailSections
                        : [{ heading: '活動重點', items: evt.highlights }]
                      ).map((sec, sIdx) => (
                        <div key={sIdx} className="pikmin-detailed-subblock">
                          <h5>{sec.heading}</h5>
                          <ul className="pikmin-bullet-list">
                            {sec.items.map((line, lIdx) => (
                              <li key={lIdx}>{line}</li>
                            ))}
                          </ul>
                        </div>
                      ))}
                    </div>
                  </article>
                ))}
              </div>
            </div>

            {/* Guide D: Which Pikmin to Train to Golden Max Hearts (8 Hearts) */}
            <div className="pikmin-guide-panel">
              <div className="pikmin-guide-panel-head">
                <span className="pikmin-guide-num is-gold">攻略 4</span>
                <div>
                  <h3>哪些皮克敏需要培育成「金色滿愛心（8 心）」？</h3>
                  <p>
                    紅心 1～4 顆每顆僅 +1，但金心 5～8 顆每顆暴漲為 +4（滿 8 心共 +20）！資源有限，按以下優先順序投資最划算
                  </p>
                </div>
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
                    <div className="pikmin-gold-reason">
                      <strong>原因：</strong>
                      {g.reason}
                    </div>
                  </article>
                ))}
              </div>

              <div className="pikmin-gold-tip-bar">
                <strong>💡 快速衝金心秘訣：</strong>
                <span>
                  1 顆「特殊愛心花蜜」＝ 1 顆完整紅心（約 1/4 金心）；平常先把隊伍派去打蘑菇（+3 好感）＋ 每日餵花蜜 5 次停手（避免變光頭），特殊花蜜留給「T0 屬性主力」與「T1 常青復刻飾品」。
                </span>
              </div>
            </div>

            {/* Guide E: 300-Pikmin Cap Optimal Roster for Mushrooms + Secret Caves */}
            <div className="pikmin-guide-panel">
              <div className="pikmin-guide-panel-head">
                <span className="pikmin-guide-num is-indigo">攻略 5</span>
                <div>
                  <h3>300 隻上限最佳培育配比（打香菇 ＋ 神秘洞窟導向）</h3>
                  <p>
                    關鍵心法：每隻皮克敏同時擁有「顏色」與「飾品」，所以 <strong>300 格是顏色配比與飾品配比共用</strong>——讓屬性隊員直接穿上活動或洞窟地點飾品，戰力最大且完全不浪費格位！
                  </p>
                </div>
              </div>

              {/* Part 1: Color Ratio (Exact 300) */}
              <div className="pikmin-roster-block">
                <div className="pikmin-roster-subhead">
                  <h4>一、顏色配比（總計剛好 300 隻）</h4>
                  <span className="pikmin-roster-formula">
                    紅 40 ＋ 藍 40 ＋ 黃 40 ＋ 岩 40 ＋ 白 40 ＋ 紫 45 ＋ 羽翅 35 ＋ 冰凍/彈性 20 ＝ 300
                  </span>
                </div>

                <div className="pikmin-stacked-bar" aria-label="300 隻顏色比例條">
                  {CAP300_COLOR_PLAN.map((c) => (
                    <div
                      key={c.key}
                      className="pikmin-stacked-seg"
                      style={{ width: `${c.pct}%`, backgroundColor: c.colorHex }}
                      title={`${c.name}：${c.count} 隻 (${c.pct}%)`}
                    >
                      <span>{c.count}</span>
                    </div>
                  ))}
                </div>

                <div className="pikmin-color-ratio-grid">
                  {CAP300_COLOR_PLAN.map((c) => (
                    <div key={c.key} className="pikmin-color-ratio-card">
                      <div className="pikmin-color-ratio-head">
                        <PikminColorArt kind={c.key} size={40} />
                        <div className="pikmin-color-ratio-title">
                          <div className="pikmin-color-ratio-row">
                            <strong>{c.name}</strong>
                            <span className="pikmin-ratio-count">{c.count} 隻</span>
                          </div>
                          <span className="pikmin-color-ratio-role">{c.role}</span>
                        </div>
                      </div>
                      <p className="pikmin-color-ratio-reason">{c.reason}</p>
                    </div>
                  ))}
                </div>
              </div>

              {/* Part 2: Decor Ratio (Shared 300 Slots) */}
              <div className="pikmin-roster-block">
                <div className="pikmin-roster-subhead">
                  <h4>二、裝飾配比（與上述 300 隻顏色共用格位）</h4>
                  <span className="pikmin-roster-formula">
                    常青活動 43% ＋ 洞窟地點/稀有線 40% ＋ 當月輪替 12% ＋ 孵苗彈性空位 5%
                  </span>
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
                      <p className="pikmin-decor-ratio-sum">{d.summary}</p>
                      <ul className="pikmin-bullet-list compact">
                        {d.bullets.map((b, idx) => (
                          <li key={idx}>{b}</li>
                        ))}
                      </ul>
                      <div className="pikmin-gold-reason">
                        <strong>為什麼這樣配？</strong>
                        {d.why}
                      </div>
                    </article>
                  ))}
                </div>
              </div>
            </div>
          </section>
        )}
      </div>
    </div>
  );
};
