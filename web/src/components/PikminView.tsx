import React, { useCallback, useEffect, useMemo, useState } from 'react';
import type { PikminDecorEntry, PikminHubData } from '../types/companion';
import {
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

interface PikminViewProps {
  onNotify: (message: string, isError?: boolean) => void;
}

type PikminTab = 'all' | 'events' | 'mushrooms' | 'ranking';
type CriterionFilter = 'all' | 1 | 2 | 3;

function makeId(prefix: string): string {
  return `${prefix}-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 6)}`;
}

export const PikminView: React.FC<PikminViewProps> = ({ onNotify }) => {
  const [data, setData] = useState<PikminHubData | null>(null);
  const [loading, setLoading] = useState(true);
  const [saving, setSaving] = useState(false);
  const [activeTab, setActiveTab] = useState<PikminTab>('all');

  // Ranking filters
  const [criterionFilter, setCriterionFilter] = useState<CriterionFilter>('all');
  const [searchQuery, setSearchQuery] = useState('');
  const [onlyActiveThisMonth, setOnlyActiveThisMonth] = useState(false);
  const [copiedPrompt, setCopiedPrompt] = useState(false);

  // Add custom decor item drawer
  const [addFormOpen, setAddFormOpen] = useState(false);
  const [newDecorLayer, setNewDecorLayer] = useState<number>(1);
  const [newDecorName, setNewDecorName] = useState('');
  const [newDecorSubtitle, setNewDecorSubtitle] = useState('');
  const [newDecorBonus, setNewDecorBonus] = useState('');
  const [newDecorHint, setNewDecorHint] = useState('');
  const [newDecorActive, setNewDecorActive] = useState(false);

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
    onNotify('已複製本月皮克敏情報更新指令，可貼給 Antigravity 自動查詢並更新');
    window.setTimeout(() => setCopiedPrompt(false), 2200);
  };

  const handleToggleOwned = (layerNum: number, itemId: string) => {
    if (!data) return;
    const next: PikminHubData = {
      ...data,
      decorLayers: data.decorLayers.map((l) =>
        l.layer !== layerNum
          ? l
          : {
              ...l,
              items: l.items.map((it) => (it.id === itemId ? { ...it, owned: !it.owned } : it)),
            }
      ),
    };
    void persistData(next);
  };

  const handleMoveDecorLayer = (fromLayer: number, toLayer: number, itemId: string) => {
    if (!data || fromLayer === toLayer) return;
    let movedItem: PikminDecorEntry | null = null;
    const without = data.decorLayers.map((l) => {
      if (l.layer !== fromLayer) return l;
      const found = l.items.find((it) => it.id === itemId) ?? null;
      if (found) movedItem = found;
      return { ...l, items: l.items.filter((it) => it.id !== itemId) };
    });
    if (!movedItem) return;
    const itemToInsert: PikminDecorEntry = movedItem;
    const next: PikminHubData = {
      ...data,
      decorLayers: without.map((l) =>
        l.layer === toLayer ? { ...l, items: [itemToInsert, ...l.items] } : l
      ),
    };
    void persistData(next, `已調整「${itemToInsert.name}」至 Layer ${toLayer}`);
  };

  const handleDeleteDecor = (layerNum: number, itemId: string, name: string) => {
    if (!data) return;
    const next: PikminHubData = {
      ...data,
      decorLayers: data.decorLayers.map((l) =>
        l.layer !== layerNum ? l : { ...l, items: l.items.filter((it) => it.id !== itemId) }
      ),
    };
    void persistData(next, `已移除飾品「${name}」`);
  };

  const handleAddDecor = (e: React.FormEvent) => {
    e.preventDefault();
    if (!data || !newDecorName.trim()) return;
    const newItem: PikminDecorEntry = {
      id: makeId('d-custom'),
      name: newDecorName.trim(),
      subtitle: newDecorSubtitle.trim() || '自訂飾品條目',
      bonusPowerLabel: newDecorBonus.trim() || '自訂工作力加成',
      activeThisMonth: newDecorActive,
      obtainHint: newDecorHint.trim() || '活動任務或地點花苗',
      tags: newDecorActive ? ['本月加成', '自訂'] : ['自訂'],
      owned: false,
      note: '',
    };
    const next: PikminHubData = {
      ...data,
      decorLayers: data.decorLayers.map((l) =>
        l.layer === newDecorLayer ? { ...l, items: [newItem, ...l.items] } : l
      ),
    };
    setNewDecorName('');
    setNewDecorSubtitle('');
    setNewDecorBonus('');
    setNewDecorHint('');
    setNewDecorActive(false);
    setAddFormOpen(false);
    void persistData(next, `已新增「${newItem.name}」至 Layer ${newDecorLayer}`);
  };

  const rankingStats = useMemo(() => {
    if (!data) return { total: 0, owned: 0, active: 0 };
    let total = 0;
    let owned = 0;
    let active = 0;
    for (const l of data.decorLayers) {
      total += l.items.length;
      owned += l.items.filter((i) => i.owned).length;
      active += l.items.filter((i) => i.activeThisMonth).length;
    }
    return { total, owned, active };
  }, [data]);

  const filteredLayers = useMemo(() => {
    if (!data) return [];
    const q = searchQuery.trim().toLowerCase();
    return data.decorLayers
      .filter((layer) => criterionFilter === 'all' || layer.criterionCode === criterionFilter)
      .map((layer) => ({
        ...layer,
        items: layer.items.filter((item) => {
          if (onlyActiveThisMonth && !item.activeThisMonth) return false;
          if (!q) return true;
          return (
            item.name.toLowerCase().includes(q) ||
            item.subtitle.toLowerCase().includes(q) ||
            item.obtainHint.toLowerCase().includes(q) ||
            item.note.toLowerCase().includes(q) ||
            item.tags.some((t) => t.toLowerCase().includes(q))
          );
        }),
      }));
  }, [data, criterionFilter, searchQuery, onlyActiveThisMonth]);

  if (loading && !data) {
    return (
      <div className="pikmin-stage">
        <div className="pikmin-loading">正在載入皮克敏最新活動與飾品排行...</div>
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

  return (
    <div className="pikmin-stage">
      <div className="pikmin-container">
        {/* Top Hero Header */}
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
              <h1 className="pikmin-h1">皮克敏最新資訊中心</h1>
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
              {copiedPrompt ? '已複製更新指令' : '透過 Gemini 更新情報'}
            </button>
            <button
              type="button"
              className="btn-ghost btn-sm"
              onClick={handleReset}
              disabled={saving}
              title="還原為 2026-12 預設資料"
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
            當月活動（{data.events.length}）
          </button>
          <button
            type="button"
            className={`pikmin-subtab ${activeTab === 'mushrooms' ? 'active' : ''}`}
            onClick={() => setActiveTab('mushrooms')}
          >
            當月活動香菇（{data.eventMushrooms.length}）
          </button>
          <button
            type="button"
            className={`pikmin-subtab ${activeTab === 'ranking' ? 'active' : ''}`}
            onClick={() => setActiveTab('ranking')}
          >
            <IconTrophy size={13} />
            5 Layer 飾品工作力排行（{rankingStats.total}）
          </button>
        </nav>

        {/* ================= SECTION A: MONTHLY EVENTS & FLOWER ================= */}
        {(activeTab === 'all' || activeTab === 'events') && (
          <section className="pikmin-section">
            <div className="pikmin-section-head">
              <h2>當月活動最新資訊（{data.month}）</h2>
              <span className="pikmin-section-sub">掌握主打活動時程、新飾品花苗來源與社群日</span>
            </div>

            {/* Flower of the Month Spotlight */}
            <div className="pikmin-flower-banner">
              <div className="pikmin-flower-left">
                <span className="pikmin-flower-pill">
                  <IconSparkle size={12} />
                  本月主花
                </span>
                <strong className="pikmin-flower-name">{data.flowerOfMonth.name}</strong>
                <p className="pikmin-flower-note">{data.flowerOfMonth.bonusNote}</p>
              </div>
              <div className="pikmin-flower-tags">
                <div className="pikmin-tag-group">
                  <span className="pikmin-tag-label">花色：</span>
                  {data.flowerOfMonth.colors.map((c) => (
                    <span key={c} className="pikmin-chip soft">
                      {c}
                    </span>
                  ))}
                </div>
                <div className="pikmin-tag-group">
                  <span className="pikmin-tag-label">當季果實花蜜：</span>
                  {data.flowerOfMonth.seasonalFlowers.map((f) => (
                    <span key={f} className="pikmin-chip">
                      {f}
                    </span>
                  ))}
                </div>
              </div>
            </div>

            {/* Event Cards */}
            <div className="pikmin-events-grid">
              {data.events.map((evt) => (
                <article key={evt.id} className="pikmin-event-card">
                  <div className="pikmin-event-top">
                    <span className={`pikmin-evt-badge ${evt.status}`}>{evt.badge}</span>
                    <span className="pikmin-evt-dates">
                      {evt.startDate} ~ {evt.endDate}
                    </span>
                  </div>
                  <h3 className="pikmin-evt-title">{evt.title}</h3>
                  <p className="pikmin-evt-summary">{evt.summary}</p>
                  <ul className="pikmin-bullet-list">
                    {evt.highlights.map((h, i) => (
                      <li key={i}>{h}</li>
                    ))}
                  </ul>
                  {evt.featuredDecors.length > 0 && (
                    <div className="pikmin-evt-foot">
                      <span className="pikmin-tag-label">焦點飾品：</span>
                      {evt.featuredDecors.map((d) => (
                        <span key={d} className="pikmin-chip accent">
                          {d}
                        </span>
                      ))}
                    </div>
                  )}
                </article>
              ))}
            </div>
          </section>
        )}

        {/* ================= SECTION B: EVENT MUSHROOMS ================= */}
        {(activeTab === 'all' || activeTab === 'mushrooms') && (
          <section className="pikmin-section">
            <div className="pikmin-section-head">
              <h2>當月活動香菇最新資訊</h2>
              <span className="pikmin-section-sub">
                奇異蘑菇與週末巨大場次時程、大聲公次數與高工作力配隊攻略
              </span>
            </div>

            <div className="pikmin-mushrooms-grid">
              {data.eventMushrooms.map((m) => (
                <article
                  key={m.id}
                  className={`pikmin-mushroom-card ${m.mushroomType === 'giant_event' ? 'is-giant' : ''}`}
                >
                  <div className="pikmin-mush-head">
                    <div>
                      <span className={`pikmin-mush-type ${m.mushroomType}`}>
                        {m.mushroomType === 'giant_event' ? '週末限定 · 巨大活動香菇' : '全月常駐 · 活動香菇'}
                      </span>
                      <h3 className="pikmin-mush-title">{m.name}</h3>
                    </div>
                  </div>

                  <div className="pikmin-mush-meta">
                    <div className="pikmin-meta-row">
                      <span className="pikmin-meta-k">出現時間</span>
                      <span className="pikmin-meta-v">{m.schedule}</span>
                    </div>
                    <div className="pikmin-meta-row">
                      <span className="pikmin-meta-k">大聲公上限</span>
                      <span className="pikmin-meta-v">{m.bullhornLimit}</span>
                    </div>
                  </div>

                  <div className="pikmin-mush-block">
                    <strong>最強加成飾品推薦</strong>
                    <div className="pikmin-chip-list">
                      {m.strongestDecors.map((d) => (
                        <span key={d} className="pikmin-chip boost">
                          {d}
                        </span>
                      ))}
                    </div>
                  </div>

                  <div className="pikmin-mush-block">
                    <strong>主要獎勵掉落</strong>
                    <ul className="pikmin-bullet-list">
                      {m.drops.map((d, i) => (
                        <li key={i}>{d}</li>
                      ))}
                    </ul>
                  </div>

                  <div className="pikmin-mush-block">
                    <strong>實戰攻略建議</strong>
                    <ul className="pikmin-bullet-list">
                      {m.strategyTips.map((tip, i) => (
                        <li key={i}>{tip}</li>
                      ))}
                    </ul>
                  </div>
                </article>
              ))}
            </div>
          </section>
        )}

        {/* ================= SECTION C: 5-LAYER DECOR WORK POWER RANKING ================= */}
        {(activeTab === 'all' || activeTab === 'ranking') && (
          <section className="pikmin-section">
            <div className="pikmin-section-head">
              <div>
                <h2>飾品工作力排行榜（5 個 Layer 分類）</h2>
                <span className="pikmin-section-sub">
                  依三大活動額外加成標準劃分為 Layer 1 ~ Layer 5 · 已收藏標記 {rankingStats.owned} /{' '}
                  {rankingStats.total}（本月生效 {rankingStats.active} 組）
                </span>
              </div>
              <button
                type="button"
                className="btn-primary btn-sm"
                onClick={() => setAddFormOpen((v) => !v)}
              >
                <IconPlus size={13} />
                {addFormOpen ? '收合新增表單' : '新增飾品條目'}
              </button>
            </div>

            {/* 3 Classification Criteria Filter Strip */}
            <div className="pikmin-criteria-grid">
              <button
                type="button"
                className={`pikmin-criterion-card ${criterionFilter === 'all' ? 'active' : ''}`}
                onClick={() => setCriterionFilter('all')}
              >
                <span className="pikmin-crit-tag">全部 5 層</span>
                <strong>完整排行榜（Layer 1 ~ 5）</strong>
                <span className="pikmin-crit-desc">共 {rankingStats.total} 個飾品系列</span>
              </button>

              <button
                type="button"
                className={`pikmin-criterion-card c1 ${criterionFilter === 1 ? 'active' : ''}`}
                onClick={() => setCriterionFilter(1)}
              >
                <span className="pikmin-crit-tag c1">標準 1 · Layer 1–2</span>
                <strong>常態在活動中比較容易出現額外加成</strong>
                <span className="pikmin-crit-desc">當月主打、每年固定回歸與高頻復刻系列</span>
              </button>

              <button
                type="button"
                className={`pikmin-criterion-card c2 ${criterionFilter === 2 ? 'active' : ''}`}
                onClick={() => setCriterionFilter(2)}
              >
                <span className="pikmin-crit-tag c2">標準 2 · Layer 3–4</span>
                <strong>有在活動中出現過額外加成的</strong>
                <span className="pikmin-crit-desc">特定主題限定活動與偶發加成／稀有地點飾品</span>
              </button>

              <button
                type="button"
                className={`pikmin-criterion-card c3 ${criterionFilter === 3 ? 'active' : ''}`}
                onClick={() => setCriterionFilter(3)}
              >
                <span className="pikmin-crit-tag c3">標準 3 · Layer 5</span>
                <strong>不在活動中出現過額外加成的</strong>
                <span className="pikmin-crit-desc">一般常駐地點飾品（基礎 +4，供屬性蘑菇配隊）</span>
              </button>
            </div>

            {/* Search & Quick Toggle Bar */}
            <div className="pikmin-filter-bar">
              <div className="pikmin-search-wrap">
                <IconSearch size={14} />
                <input
                  type="text"
                  className="pikmin-search-input"
                  placeholder="搜尋飾品名稱、取得方式或標籤（例如：手搖鈴、麻將、餐廳）..."
                  value={searchQuery}
                  onChange={(e) => setSearchQuery(e.target.value)}
                />
              </div>
              <label className="pikmin-toggle-check">
                <input
                  type="checkbox"
                  checked={onlyActiveThisMonth}
                  onChange={(e) => setOnlyActiveThisMonth(e.target.checked)}
                />
                <span>只顯示本月活動加成中</span>
              </label>
            </div>

            {/* Optional Add Custom Decor Form */}
            {addFormOpen && (
              <form className="pikmin-add-form" onSubmit={handleAddDecor}>
                <div className="pikmin-add-grid">
                  <select
                    className="ui-input sm"
                    value={newDecorLayer}
                    onChange={(e) => setNewDecorLayer(Number(e.target.value))}
                  >
                    <option value={1}>Layer 1 · S（標準 1：年度高頻核心）</option>
                    <option value={2}>Layer 2 · A（標準 1：常態復刻輪替）</option>
                    <option value={3}>Layer 3 · B（標準 2：特定主題限定）</option>
                    <option value={4}>Layer 4 · C（標準 2：偶發／稀有地點）</option>
                    <option value={5}>Layer 5 · D（標準 3：一般常駐地點）</option>
                  </select>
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
                    placeholder="副標題（例如：活動年份或色系）"
                    value={newDecorSubtitle}
                    onChange={(e) => setNewDecorSubtitle(e.target.value)}
                  />
                  <input
                    type="text"
                    className="ui-input sm"
                    placeholder="工作力加成說明（例如：活動大幅加成）"
                    value={newDecorBonus}
                    onChange={(e) => setNewDecorBonus(e.target.value)}
                  />
                  <input
                    type="text"
                    className="ui-input sm"
                    placeholder="取得方式提示"
                    value={newDecorHint}
                    onChange={(e) => setNewDecorHint(e.target.value)}
                  />
                  <label className="pikmin-toggle-check">
                    <input
                      type="checkbox"
                      checked={newDecorActive}
                      onChange={(e) => setNewDecorActive(e.target.checked)}
                    />
                    <span>本月活動加成生效</span>
                  </label>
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
                    確認新增至 Layer {newDecorLayer}
                  </button>
                </div>
              </form>
            )}

            {/* 5 Layer Tier Stack */}
            <div className="pikmin-layers-stack">
              {filteredLayers.map((layer) => (
                <div key={layer.layer} className="pikmin-layer-card">
                  <div
                    className="pikmin-layer-head"
                    style={{ borderLeftColor: layer.accentColor }}
                  >
                    <div className="pikmin-layer-head-left">
                      <span
                        className="pikmin-tier-badge"
                        style={{
                          backgroundColor: `${layer.accentColor}16`,
                          color: layer.accentColor,
                          borderColor: `${layer.accentColor}40`,
                        }}
                      >
                        {layer.tierCode}
                      </span>
                      <div>
                        <h3 className="pikmin-layer-title">{layer.title}</h3>
                        <p className="pikmin-layer-desc">{layer.description}</p>
                      </div>
                    </div>
                    <div className="pikmin-layer-head-right">
                      <span className={`pikmin-crit-pill c${layer.criterionCode}`}>
                        標準 {layer.criterionCode}：{layer.criterionLabel}
                      </span>
                      <span className="pikmin-layer-count">{layer.items.length} 組</span>
                    </div>
                  </div>

                  {layer.items.length === 0 ? (
                    <div className="pikmin-layer-empty">目前篩選條件下此 Layer 無符合項目</div>
                  ) : (
                    <div className="pikmin-decor-grid">
                      {layer.items.map((item) => (
                        <div
                          key={item.id}
                          className={`pikmin-decor-item ${item.activeThisMonth ? 'is-active-month' : ''} ${item.owned ? 'is-owned' : ''}`}
                        >
                          <div className="pikmin-decor-top">
                            <div>
                              <div className="pikmin-decor-name-row">
                                <strong>{item.name}</strong>
                                {item.activeThisMonth && (
                                  <span className="pikmin-active-pill">本月加成</span>
                                )}
                              </div>
                              <div className="pikmin-decor-sub">{item.subtitle}</div>
                            </div>

                            <button
                              type="button"
                              className={`pikmin-owned-btn ${item.owned ? 'owned' : ''}`}
                              onClick={() => handleToggleOwned(layer.layer, item.id)}
                              disabled={saving}
                              title="切換我的收藏狀態"
                            >
                              {item.owned ? <IconCheck size={11} /> : null}
                              {item.owned ? '已收藏' : '標記收藏'}
                            </button>
                          </div>

                          <div className="pikmin-decor-power">{item.bonusPowerLabel}</div>
                          <div className="pikmin-decor-hint">取得：{item.obtainHint}</div>
                          {item.note && <div className="pikmin-decor-note">{item.note}</div>}

                          <div className="pikmin-decor-foot">
                            <div className="pikmin-chip-list">
                              {item.tags.map((tag) => (
                                <span key={tag} className="pikmin-chip mini">
                                  {tag}
                                </span>
                              ))}
                            </div>
                            <div className="pikmin-decor-controls">
                              <select
                                className="pikmin-layer-move"
                                value={layer.layer}
                                onChange={(e) =>
                                  handleMoveDecorLayer(layer.layer, Number(e.target.value), item.id)
                                }
                                title="調整所屬 Layer"
                                aria-label={`調整 ${item.name} 的 Layer`}
                              >
                                <option value={1}>L1</option>
                                <option value={2}>L2</option>
                                <option value={3}>L3</option>
                                <option value={4}>L4</option>
                                <option value={5}>L5</option>
                              </select>
                              <button
                                type="button"
                                className="btn-icon sm cal-food-del-btn"
                                onClick={() => handleDeleteDecor(layer.layer, item.id, item.name)}
                                title="刪除此條目"
                              >
                                <IconTrash size={12} />
                              </button>
                            </div>
                          </div>
                        </div>
                      ))}
                    </div>
                  )}
                </div>
              ))}
            </div>
          </section>
        )}
      </div>
    </div>
  );
};
