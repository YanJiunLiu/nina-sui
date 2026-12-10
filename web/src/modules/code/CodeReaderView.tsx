import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import type {
  CodeFlowAnalyzeResponse,
  GeminiModelOption,
  GeminiModelsListResponse,
  GeminiTokenQuotaResponse,
  GoogleAuthStatusPublic,
} from '../../types/companion';
import { evaluateGoogleFeature } from '../../utils/googleGuard';
import { AntigravityRequestModal } from './AntigravityRequestModal';
import { IconFileCode, IconRefresh, IconSparkle, IconX } from '../../shared/Icons';

export const MAX_CODE_TABS = 8;

interface CodeTabEntry {
  path: string;
  name: string;
  content: string;
  loading: boolean;
  error: string | null;
  analysis: CodeFlowAnalyzeResponse | null;
  analyzingGemini: boolean;
}

interface CodeReaderViewProps {
  openPaths: string[];
  activePath: string | null;
  onSelectPath: (path: string) => void;
  onClosePath: (path: string) => void;
  onCloseAll: () => void;
  googleAuth?: GoogleAuthStatusPublic | null;
  antigravityAvailable: boolean;
  onOpenGoogleSettings?: () => void;
  onQuickGoogleLogin?: () => void;
  onNotify: (msg: string, isError?: boolean) => void;
  onAntigravityDispatched?: () => void;
}

const KIND_LABELS: Record<string, string> = {
  entry: '入口',
  struct: '結構',
  function: '函式',
  branch: '分支',
  io: '非同步 I/O',
  export: '匯出',
};

export const CodeReaderView: React.FC<CodeReaderViewProps> = ({
  openPaths,
  activePath,
  onSelectPath,
  onClosePath,
  onCloseAll,
  googleAuth,
  antigravityAvailable,
  onOpenGoogleSettings,
  onQuickGoogleLogin,
  onNotify,
  onAntigravityDispatched,
}) => {
  const [tabsMap, setTabsMap] = useState<Record<string, CodeTabEntry>>({});
  const [activeStepIdx, setActiveStepIdx] = useState<number>(0);
  const [playing, setPlaying] = useState<boolean>(false);
  const [speedMs, setSpeedMs] = useState<number>(2200);

  // Live Gemini model list (disables unusable models!)
  const [geminiModels, setGeminiModels] = useState<GeminiModelOption[]>([]);
  const [selectedModel, setSelectedModel] = useState<string>('');

  // Antigravity quota check (strict lock when exhausted)
  const [agyQuota, setAgyQuota] = useState<GeminiTokenQuotaResponse | null>(null);
  const [agyModalOpen, setAgyModalOpen] = useState(false);

  const lineRefs = useRef<Record<number, HTMLDivElement | null>>({});

  const geminiGuard = evaluateGoogleFeature(googleAuth, 'gemini');

  const loadModels = useCallback(async () => {
    try {
      const res = await fetch('/api/google/gemini-models');
      if (!res.ok) return;
      const data: GeminiModelsListResponse = await res.json();
      setGeminiModels(data.models ?? []);
      setSelectedModel((prev) => {
        if (prev && data.models.some((m) => m.id === prev && m.available)) return prev;
        const firstAvail = data.models.find((m) => m.available);
        return firstAvail?.id || data.defaultModel || 'gemini-2.5-flash';
      });
    } catch {
      // ignore
    }
  }, []);

  useEffect(() => {
    void loadModels();
  }, [loadModels, googleAuth?.hasGeminiApiKey]);

  useEffect(() => {
    if (!antigravityAvailable) {
      setAgyQuota(null);
      return;
    }
    fetch('/api/gemini/token-quota')
      .then((r) => (r.ok ? r.json() : null))
      .then((q: GeminiTokenQuotaResponse | null) => q && setAgyQuota(q))
      .catch(() => {});
  }, [antigravityAvailable, agyModalOpen]);

  const agyExhausted = Boolean(
    agyQuota &&
      (agyQuota.status === 'exhausted' || agyQuota.fiveHourRemainingPercent <= 0)
  );
  const agyQuotaLabel = agyQuota
    ? `5h 剩餘 ${Math.max(0, Math.round(agyQuota.fiveHourRemainingPercent))}%`
    : undefined;

  const fetchAndAnalyzeFile = useCallback(async (filePath: string) => {
    const basename = filePath.split('/').pop() || filePath;
    setTabsMap((prev) => ({
      ...prev,
      [filePath]: {
        path: filePath,
        name: basename,
        content: prev[filePath]?.content ?? '',
        loading: true,
        error: null,
        analysis: prev[filePath]?.analysis ?? null,
        analyzingGemini: false,
      },
    }));
    try {
      const res = await fetch(`/api/static/file?path=${encodeURIComponent(filePath)}`);
      if (!res.ok) throw new Error(`無法讀取檔案（HTTP ${res.status}）`);
      const data = (await res.json()) as { content?: string; error?: string };
      const content = data.content ?? '';

      // 0ms 本地靜態結構進程分析
      let analysis: CodeFlowAnalyzeResponse | null = null;
      try {
        const aRes = await fetch('/api/code/analyze', {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({ path: filePath, content, useGemini: false }),
        });
        if (aRes.ok) analysis = await aRes.json();
      } catch {
        // ignore
      }

      setTabsMap((prev) => ({
        ...prev,
        [filePath]: {
          path: filePath,
          name: basename,
          content,
          loading: false,
          error: null,
          analysis,
          analyzingGemini: false,
        },
      }));
    } catch (err) {
      setTabsMap((prev) => ({
        ...prev,
        [filePath]: {
          path: filePath,
          name: basename,
          content: '',
          loading: false,
          error: err instanceof Error ? err.message : '讀取失敗',
          analysis: null,
          analyzingGemini: false,
        },
      }));
    }
  }, []);

  // Load any newly opened path
  useEffect(() => {
    for (const p of openPaths) {
      if (!tabsMap[p]) {
        void fetchAndAnalyzeFile(p);
      }
    }
  }, [openPaths, tabsMap, fetchAndAnalyzeFile]);

  // Reset step & stop animation when switching active file
  useEffect(() => {
    setActiveStepIdx(0);
    setPlaying(false);
    lineRefs.current = {};
  }, [activePath]);

  const currentTab = activePath ? tabsMap[activePath] ?? null : null;
  const steps = currentTab?.analysis?.steps ?? [];
  const activeStep = steps[activeStepIdx] ?? null;

  // Auto-play animation loop
  useEffect(() => {
    if (!playing || steps.length <= 1) return;
    const timer = window.setInterval(() => {
      setActiveStepIdx((idx) => (idx + 1) % steps.length);
    }, speedMs);
    return () => window.clearInterval(timer);
  }, [playing, steps.length, speedMs]);

  // Smooth-scroll code viewer to the active step's startLine
  useEffect(() => {
    if (!activeStep) return;
    const el = lineRefs.current[activeStep.startLine];
    if (el) {
      el.scrollIntoView({ behavior: 'smooth', block: 'center' });
    }
  }, [activeStep?.id, activePath]);

  const handleGeminiDeepAnalyze = async () => {
    if (!currentTab || currentTab.analyzingGemini) return;
    if (!geminiGuard.allowed) {
      if (geminiGuard.layer === 'login') {
        onQuickGoogleLogin?.();
        return;
      }
      onNotify(geminiGuard.reason, true);
      onOpenGoogleSettings?.();
      return;
    }
    const targetPath = currentTab.path;
    setTabsMap((prev) => ({
      ...prev,
      [targetPath]: { ...prev[targetPath], analyzingGemini: true },
    }));
    try {
      const res = await fetch('/api/code/analyze', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          path: targetPath,
          content: currentTab.content,
          useGemini: true,
          model: selectedModel || null,
        }),
      });
      if (!res.ok) throw new Error(`HTTP ${res.status}`);
      const analysis: CodeFlowAnalyzeResponse = await res.json();
      setTabsMap((prev) => ({
        ...prev,
        [targetPath]: { ...prev[targetPath], analysis, analyzingGemini: false },
      }));
      setActiveStepIdx(0);
      if (analysis.warning) {
        onNotify(analysis.warning, analysis.mode !== 'gemini_deep');
      } else {
        onNotify(`已完成 Gemini 深度進程解析（${analysis.modelUsed || selectedModel}）`);
      }
      void loadModels();
    } catch (err) {
      setTabsMap((prev) => ({
        ...prev,
        [targetPath]: { ...prev[targetPath], analyzingGemini: false },
      }));
      onNotify(err instanceof Error ? `解析失敗：${err.message}` : '解析失敗', true);
    }
  };

  const lines = useMemo(() => (currentTab?.content ?? '').split('\n'), [currentTab?.content]);

  return (
    <div className="cr-shell">
      {/* Top Open Code Tabs Bar (Max 8 tabs) + Exclusive 「請求 Antigravity」 */}
      <div className="cr-tabs-bar">
        <div className="cr-tabs-scroll" role="tablist" aria-label="已開啟程式碼分頁">
          {openPaths.length === 0 ? (
            <span style={{ fontSize: 12, color: 'var(--ink-3)', padding: '2px 4px' }}>
              請從左側「目錄」點選程式碼檔案開啟（唯讀學習模式）
            </span>
          ) : (
            openPaths.map((p) => {
              const name = p.split('/').pop() || p;
              const isAct = p === activePath;
              return (
                <div
                  key={p}
                  role="tab"
                  aria-selected={isAct}
                  className={`cr-file-tab ${isAct ? 'active' : ''}`}
                  onClick={() => onSelectPath(p)}
                  title={p}
                >
                  <IconFileCode size={12} />
                  <span className="mono">{name}</span>
                  <button
                    type="button"
                    className="cr-file-tab-close"
                    onClick={(e) => {
                      e.stopPropagation();
                      onClosePath(p);
                    }}
                    aria-label={`關閉 ${name}`}
                  >
                    <IconX size={11} />
                  </button>
                </div>
              );
            })
          )}
        </div>

        <div className="cr-tabs-right">
          <span className="cr-limit-pill" title={`同時最多開啟 ${MAX_CODE_TABS} 個程式碼檔案`}>
            {openPaths.length}/{MAX_CODE_TABS}
          </span>
          {currentTab && (
            <button
              type="button"
              className="btn-ghost btn-sm"
              onClick={() => void fetchAndAnalyzeFile(currentTab.path)}
              title="重新讀取檔案內容"
            >
              <IconRefresh size={12} />
            </button>
          )}
          {openPaths.length > 1 && (
            <button type="button" className="btn-ghost btn-sm" onClick={onCloseAll}>
              全關
            </button>
          )}
          {/* 「請求 Antigravity」僅於「程式碼」分頁顯示，且依部署環境有無安裝自動隱藏、用完即鎖定 */}
          {antigravityAvailable && (
            <button
              type="button"
              className={`btn-sm ${agyExhausted ? 'btn-secondary is-google-locked' : 'btn-primary'}`}
              disabled={agyExhausted}
              onClick={() => setAgyModalOpen(true)}
              title={
                agyExhausted
                  ? `Antigravity 額度已用盡（${agyQuotaLabel || '0%'}），暫時鎖定`
                  : '使用本機 Antigravity 協助學習專案或透過內部 MCP 自動改碼'
              }
            >
              <IconSparkle size={12} />
              {agyExhausted ? '🔒 額度已用盡' : '請求 Antigravity'}
            </button>
          )}
        </div>
      </div>

      {/* Main Split Workspace */}
      {!currentTab ? (
        <div className="cr-empty">
          <IconFileCode size={32} />
          <div style={{ fontSize: 15, fontWeight: 700, color: 'var(--ink-1)' }}>
            程式碼閱讀與動畫流程圖學習模式
          </div>
          <div style={{ fontSize: 12.5, maxWidth: 420, lineHeight: 1.6 }}>
            請在左側「目錄」（本機或遠端 SSH）點選任一程式碼檔案開啟（同時最多開啟 {MAX_CODE_TABS} 個檔案）。
            右側提供唯讀語法閱讀，左側自動產生互動動畫流程圖並逐行高亮對應程式碼。
          </div>
        </div>
      ) : currentTab.loading ? (
        <div className="cr-empty">讀取 {currentTab.name} 中...</div>
      ) : currentTab.error ? (
        <div className="cr-empty" style={{ color: 'var(--err)' }}>
          {currentTab.error}
        </div>
      ) : (
        <div className="cr-workspace">
          {/* Left: Animated Execution Flowchart */}
          <aside className="cr-flow-pane">
            <div className="cr-flow-head">
              <div className="cr-flow-controls">
                <button
                  type="button"
                  className={`btn-sm ${playing ? 'btn-primary' : 'btn-secondary'}`}
                  onClick={() => setPlaying((v) => !v)}
                  disabled={steps.length <= 1}
                >
                  {playing ? '⏸ 暫停' : '▶ 播放進程'}
                </button>
                <button
                  type="button"
                  className="btn-ghost btn-sm"
                  disabled={steps.length <= 1}
                  onClick={() => {
                    setPlaying(false);
                    setActiveStepIdx((i) => (i - 1 + steps.length) % steps.length);
                  }}
                >
                  ←
                </button>
                <button
                  type="button"
                  className="btn-ghost btn-sm"
                  disabled={steps.length <= 1}
                  onClick={() => {
                    setPlaying(false);
                    setActiveStepIdx((i) => (i + 1) % steps.length);
                  }}
                >
                  →
                </button>
                <button
                  type="button"
                  className="btn-ghost btn-sm mono"
                  onClick={() =>
                    setSpeedMs((ms) => (ms === 2200 ? 1200 : ms === 1200 ? 3200 : 2200))
                  }
                  title="切換動畫播放速度"
                >
                  {speedMs === 1200 ? '2x' : speedMs === 3200 ? '0.7x' : '1x'}
                </button>
              </div>

              <div className="cr-flow-gemini-row">
                <select
                  className="cr-model-select mono"
                  value={selectedModel}
                  onChange={(e) => setSelectedModel(e.target.value)}
                  aria-label="選擇 Gemini 模型"
                >
                  {geminiModels.length === 0 ? (
                    <option value="gemini-2.5-flash">gemini-2.5-flash</option>
                  ) : (
                    geminiModels.map((m) => (
                      <option key={m.id} value={m.id} disabled={!m.available}>
                        {m.available
                          ? `${m.id} (${m.tier === 'pro' ? 'Pro' : '免費'})`
                          : `✕ ${m.id} — ${m.unavailableReason || '不可用'}`}
                      </option>
                    ))
                  )}
                </select>
                <button
                  type="button"
                  className={`btn-sm ${geminiGuard.allowed ? 'btn-primary' : 'btn-secondary is-google-locked'}`}
                  onClick={() => void handleGeminiDeepAnalyze()}
                  disabled={currentTab.analyzingGemini}
                  title={geminiGuard.allowed ? '呼叫 Gemini 產生繁體中文進程解說流程圖' : geminiGuard.reason}
                >
                  <IconSparkle size={11} />
                  {currentTab.analyzingGemini ? '解析中...' : '深度解析'}
                </button>
              </div>
            </div>

            {currentTab.analysis && (
              <div className="cr-flow-summary">
                <strong>
                  {currentTab.analysis.language} ·{' '}
                  {currentTab.analysis.mode === 'gemini_deep'
                    ? `Gemini 深度流程（${currentTab.analysis.modelUsed || ''}）`
                    : '本地靜態流程'}
                </strong>
                <div style={{ marginTop: 2 }}>{currentTab.analysis.summary}</div>
              </div>
            )}

            <div className="cr-flow-list">
              {steps.map((st, idx) => {
                const isAct = idx === activeStepIdx;
                return (
                  <React.Fragment key={st.id}>
                    {idx > 0 && (
                      <div className="cr-step-connector" aria-hidden="true">
                        <svg width="24" height="22" viewBox="0 0 24 22">
                          <line
                            x1="12"
                            y1="0"
                            x2="12"
                            y2="17"
                            stroke={idx <= activeStepIdx ? '#a04a2a' : '#c7bfb2'}
                            strokeWidth="2"
                            className="cr-flow-dash"
                          />
                          <polygon
                            points="8,14 16,14 12,21"
                            fill={idx <= activeStepIdx ? '#a04a2a' : '#c7bfb2'}
                          />
                        </svg>
                      </div>
                    )}
                    <button
                      type="button"
                      className={`cr-step-card ${isAct ? 'is-active' : ''}`}
                      onClick={() => {
                        setPlaying(false);
                        setActiveStepIdx(idx);
                      }}
                    >
                      <div className="cr-step-top">
                        <span className="cr-step-num">{st.stepNumber}</span>
                        <span className="cr-step-title">{st.title}</span>
                        <span className="cr-step-lines">
                          L{st.startLine}–{st.endLine}
                        </span>
                      </div>
                      <div style={{ display: 'flex', alignItems: 'center', gap: 6 }}>
                        <span className={`cr-kind-badge ${st.kind}`}>
                          {KIND_LABELS[st.kind] || st.kind}
                        </span>
                        {st.calls.length > 0 && (
                          <span className="mono" style={{ fontSize: 10, color: 'var(--ink-3)' }}>
                            → {st.calls.slice(0, 2).join(', ')}
                          </span>
                        )}
                      </div>
                      <div className="cr-step-desc">{st.summary}</div>
                    </button>
                  </React.Fragment>
                );
              })}
            </div>
          </aside>

          {/* Right: Read-Only Code Viewer with Active Step Highlight */}
          <section className="cr-code-pane">
            {activeStep && (
              <div className="cr-code-banner">
                <div>
                  <strong>
                    Step {activeStep.stepNumber} · {activeStep.title}
                  </strong>{' '}
                  <span style={{ color: 'var(--ink-2)' }}>— {activeStep.summary}</span>
                </div>
                <span className="cr-step-lines">
                  L{activeStep.startLine}–L{activeStep.endLine}
                </span>
              </div>
            )}

            <div className="cr-code-scroll" role="region" aria-label="程式碼內容">
              {lines.map((lineText, idx) => {
                const ln = idx + 1;
                const isHl = Boolean(
                  activeStep && ln >= activeStep.startLine && ln <= activeStep.endLine
                );
                const isHlStart = Boolean(activeStep && ln === activeStep.startLine);
                return (
                  <div
                    key={ln}
                    ref={(el) => {
                      if (el) lineRefs.current[ln] = el;
                    }}
                    className={`cr-code-line ${isHl ? 'is-hl' : ''} ${isHlStart ? 'is-hl-start' : ''}`}
                  >
                    <span className="cr-ln">{ln}</span>
                    <span className="cr-code-txt">{lineText || ' '}</span>
                  </div>
                );
              })}
            </div>
          </section>
        </div>
      )}

      <AntigravityRequestModal
        open={agyModalOpen}
        openFiles={openPaths}
        quotaExhausted={agyExhausted}
        quotaLabel={agyQuotaLabel}
        onClose={() => setAgyModalOpen(false)}
        onNotify={onNotify}
        onDispatched={onAntigravityDispatched}
      />
    </div>
  );
};
