import React, { useEffect, useRef, useState } from 'react';
import { isPlainEnter } from '../../utils/ime';
import type {
  ExecutePikminPlanResponse,
  GeminiModelOption,
  GeminiModelsListResponse,
  GrillMessage,
  PikminGeminiDiscussResponse,
  PikminHubData,
  PikminImplementationPlan,
} from '../../types/companion';
import {
  AiHistoryBar,
  FlatFourStepStepper,
  saveAiHistorySession,
  type AiHistorySession,
} from '../../shared/AiHistoryBar';
import { IconCheck, IconSparkle, IconX } from '../../shared/Icons';

interface PikminGeminiModalProps {
  open: boolean;
  activeTab: string;
  activeTabLabel: string;
  currentData: PikminHubData;
  onClose: () => void;
  onPlanExecuted: (resp: ExecutePikminPlanResponse) => void;
  onNotify: (msg: string, isError?: boolean) => void;
}

async function readErr(res: Response, fallback: string): Promise<string> {
  const txt = await res.text();
  if (!txt) return fallback;
  try {
    const parsed = JSON.parse(txt) as { error?: string };
    if (parsed.error) return parsed.error;
  } catch {
    // ignore
  }
  return txt;
}

export const PikminGeminiModal: React.FC<PikminGeminiModalProps> = ({
  open,
  activeTab,
  activeTabLabel,
  currentData,
  onClose,
  onPlanExecuted,
  onNotify,
}) => {
  const [messages, setMessages] = useState<GrillMessage[]>([]);
  const [input, setInput] = useState('');
  const [loading, setLoading] = useState(false);
  const [executing, setExecuting] = useState(false);
  const [mode, setMode] = useState<string>('google_gemini');
  const [modelName, setModelName] = useState<string>('Google Gemini');
  const [geminiModels, setGeminiModels] = useState<GeminiModelOption[]>([]);
  const [selectedModel, setSelectedModel] = useState<string>('');
  const [warning, setWarning] = useState<string | null>(null);
  const [conversationId, setConversationId] = useState<string | null>(null);

  // Implementation Plan Artifact state
  const [plan, setPlan] = useState<PikminImplementationPlan | null>(null);
  const [patchDraft, setPatchDraft] = useState('');
  const [patchError, setPatchError] = useState<string | null>(null);
  const [showJsonEditor, setShowJsonEditor] = useState(false);
  const [execResult, setExecResult] = useState<ExecutePikminPlanResponse | null>(null);
  const [historySessionId, setHistorySessionId] = useState<string | null>(null);
  const [historyRefresh, setHistoryRefresh] = useState(0);

  const abortRef = useRef<AbortController | null>(null);
  const chatEndRef = useRef<HTMLDivElement | null>(null);
  const composerRef = useRef<HTMLTextAreaElement | null>(null);

  const loadGeminiModels = async () => {
    try {
      const r = await fetch('/api/google/gemini-models');
      if (!r.ok) return;
      const data: GeminiModelsListResponse = await r.json();
      setGeminiModels(data.models ?? []);
      setSelectedModel((prev) => {
        if (prev && data.models.some((m) => m.id === prev && m.available)) return prev;
        const firstAvail = data.models.find((m) => m.available);
        return firstAvail?.id || data.defaultModel || 'gemini-2.5-flash';
      });
    } catch {
      // ignore
    }
  };

  useEffect(() => {
    if (!open) return;
    void loadGeminiModels();
    setInput('');
    setPlan(null);
    setPatchDraft('');
    setPatchError(null);
    setShowJsonEditor(false);
    setExecResult(null);
    setWarning(null);
    setConversationId(null);
    setMode('antigravity_agy');
    setModelName('Antigravity Gemini');

    setMessages([
      {
        role: 'gemini',
        content: `已連線 Antigravity Gemini（目前分頁：**${activeTabLabel}** · ${currentData.month}）。\n直接告訴我你想怎麼修改「皮克敏資訊」的畫面內容——無論是上網更新當月主花／活動／香菇、精簡或改寫神秘洞窟 Q&A、調整工作力排行、修改配比或新增自訂攻略區塊，我都會先產出右側 Implementation Plan，等你確認或微調後再一鍵套用更新！`,
        timestamp: new Date().toISOString(),
      },
    ]);
    setTimeout(() => composerRef.current?.focus(), 60);
  }, [open, activeTabLabel, currentData.month]);

  useEffect(() => {
    chatEndRef.current?.scrollIntoView({ behavior: 'smooth' });
  }, [messages, loading]);

  useEffect(() => {
    if (!composerRef.current) return;
    composerRef.current.style.height = 'auto';
    const next = Math.min(Math.max(composerRef.current.scrollHeight, 68), 180);
    composerRef.current.style.height = `${next}px`;
  }, [input, open]);

  useEffect(() => {
    if (!open) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') onClose();
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [open, onClose]);

  if (!open) return null;

  const userTurns = messages.filter((m) => m.role === 'user').length;
  const hasPlan = Boolean(plan);

  const currentStageIndex = execResult
    ? 4
    : executing
      ? 4
      : hasPlan
        ? 3
        : userTurns > 0
          ? 2
          : 1;

  const applyIncomingPlan = (nextPlan: PikminImplementationPlan) => {
    setPlan(nextPlan);
    setPatchDraft(JSON.stringify(nextPlan.patch ?? {}, null, 2));
    setPatchError(null);
    setExecResult(null);
  };

  const getActivePlanPayload = (): PikminImplementationPlan | null => {
    if (!plan) return null;
    if (!patchDraft.trim()) return plan;
    try {
      const parsed = JSON.parse(patchDraft) as Record<string, unknown>;
      return { ...plan, patch: parsed };
    } catch {
      return plan;
    }
  };

  const handleAbortTask = () => {
    abortRef.current?.abort();
    abortRef.current = null;
    setLoading(false);
    setExecuting(false);
    setMessages((prev) => [
      ...prev,
      { role: 'gemini', content: '⏹ 已手動終止本次 Task。', timestamp: new Date().toISOString() },
    ]);
    onNotify('已終止進行中的 Task');
  };

  const handleLoadHistorySession = (s: AiHistorySession) => {
    setHistorySessionId(s.id);
    setMessages(
      s.turns.map((t) => ({
        role: t.role === 'user' ? 'user' : 'gemini',
        content: t.content,
        timestamp: t.timestamp || s.updatedAt,
      }))
    );
    if (s.planJson && typeof s.planJson === 'object' && 'patch' in (s.planJson as Record<string, unknown>)) {
      applyIncomingPlan(s.planJson as PikminImplementationPlan);
    } else {
      setPlan(null);
      setPatchDraft('');
    }
    setExecResult(null);
  };

  const handleResetNewSession = () => {
    abortRef.current?.abort();
    setHistorySessionId(null);
    setInput('');
    setPlan(null);
    setPatchDraft('');
    setExecResult(null);
    setMessages([
      {
        role: 'gemini',
        content: `已連線 Google Gemini（目前分頁：**${activeTabLabel}** · ${currentData.month}）。\n請輸入要修改的皮克敏資訊並點「產生 Plan」，可反覆點「重新整理 Plan」微調，確認後點右側「確認並執行 Plan」。`,
        timestamp: new Date().toISOString(),
      },
    ]);
  };

  const callDiscuss = async (nextMessages: GrillMessage[], forcePlan = true) => {
    setLoading(true);
    setWarning(null);
    const ac = new AbortController();
    abortRef.current = ac;
    try {
      const res = await fetch('/api/pikmin/gemini-discuss', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        signal: ac.signal,
        body: JSON.stringify({
          messages: nextMessages,
          activeTab,
          currentPlan: getActivePlanPayload(),
          forcePlan,
          conversationId,
          model: selectedModel || undefined,
        }),
      });
      if (!res.ok) throw new Error(await readErr(res, `HTTP ${res.status}`));
      const data: PikminGeminiDiscussResponse = await res.json();
      setMode(data.mode);
      setModelName(data.model);
      setWarning(data.warning);
      if (data.warning) {
        void loadGeminiModels();
      }
      if (data.conversationId) {
        setConversationId(data.conversationId);
      }
      const updatedMsgs: GrillMessage[] = [
        ...nextMessages,
        { role: 'gemini', content: data.reply, timestamp: new Date().toISOString() },
      ];
      setMessages(updatedMsgs);
      if (data.plan) {
        applyIncomingPlan(data.plan);
      }
      const firstUser = updatedMsgs.find((m) => m.role === 'user')?.content || '皮克敏 Plan 對話';
      const saved = await saveAiHistorySession('pikmin', {
        id: historySessionId,
        title: data.plan?.title || firstUser.slice(0, 60),
        model: data.model || selectedModel,
        turns: updatedMsgs.map((m) => ({
          role: m.role,
          content: m.content,
          timestamp: m.timestamp,
        })),
        planJson: data.plan ?? getActivePlanPayload(),
        status: data.plan ? 'plan_ready' : 'draft',
      });
      if (saved) {
        setHistorySessionId(saved.id);
        setHistoryRefresh((n) => n + 1);
      }
    } catch (err) {
      if ((err as { name?: string })?.name === 'AbortError') return;
      onNotify(
        err instanceof Error ? `詢問 Google Gemini 失敗：${err.message}` : '詢問失敗',
        true
      );
    } finally {
      abortRef.current = null;
      setLoading(false);
    }
  };

  const sendPromptText = async (rawText: string) => {
    const trimmed = rawText.trim();
    if (!trimmed || loading || executing) return;
    const nextMsgs: GrillMessage[] = [
      ...messages,
      { role: 'user', content: trimmed, timestamp: new Date().toISOString() },
    ];
    setMessages(nextMsgs);
    setInput('');
    await callDiscuss(nextMsgs, true);
  };

  const handleGeneratePlan = async (e?: React.FormEvent) => {
    e?.preventDefault();
    if (loading || executing) return;
    const trimmed = input.trim();
    const fallbackTemplate = hasPlan
      ? `請根據上述最新修改意見，重新整理「${activeTabLabel}」的皮克敏畫面 Implementation Plan。`
      : `請上網查詢《Pikmin Bloom》最新遊戲版本與 ${currentData.month} 官方公告，規劃更新「${activeTabLabel}」與相關分頁的 Implementation Plan。`;
    const nextMsgs: GrillMessage[] =
      trimmed || userTurns === 0
        ? [
            ...messages,
            {
              role: 'user',
              content: trimmed || fallbackTemplate,
              timestamp: new Date().toISOString(),
            },
          ]
        : messages;
    if (nextMsgs !== messages) setMessages(nextMsgs);
    if (trimmed) setInput('');
    await callDiscuss(nextMsgs, true);
  };

  const handleConfirmExecutePlan = async () => {
    if (!plan) return;
    let parsedPatch: Record<string, unknown>;
    try {
      parsedPatch = JSON.parse(patchDraft || '{}') as Record<string, unknown>;
      setPatchError(null);
    } catch (e) {
      const msg = e instanceof Error ? e.message : 'JSON 格式不正確';
      setPatchError(`JSON 語法錯誤：${msg}`);
      onNotify(`Plan JSON 語法錯誤：${msg}`, true);
      return;
    }

    setExecuting(true);
    try {
      const res = await fetch('/api/pikmin/plan/execute', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          plan: {
            ...plan,
            patch: parsedPatch,
          },
        }),
      });
      if (!res.ok) throw new Error(await readErr(res, `HTTP ${res.status}`));
      const result: ExecutePikminPlanResponse = await res.json();
      setExecResult(result);
      onPlanExecuted(result);
      onNotify(result.message || '已套用皮克敏畫面更新');
    } catch (err) {
      onNotify(
        err instanceof Error ? `執行皮克敏 Plan 失敗：${err.message}` : '執行 Plan 失敗',
        true
      );
    } finally {
      setExecuting(false);
    }
  };

  const quickPrompts = [
    `上網查詢《Pikmin Bloom》最新遊戲版本與當月主花、活動、香菇，產出更新 Plan`,
    `在「${activeTabLabel}」新增一個精簡的個人筆記提醒區塊`,
    `幫我精簡「神秘洞窟攻略」的 Q&A 條目，保留最核心重點`,
    `調整「工作力排行」Top 10 的備註與標籤，更貼近我常刷的地點`,
  ];

  const isAntigravityConnected = mode === 'antigravity_agy';
  const patchKeys = Object.keys(plan?.patch ?? {});

  return (
    <div
      className="jgm-backdrop"
      onClick={onClose}
      role="dialog"
      aria-modal="true"
      aria-label="詢問 Gemini（皮克敏資訊畫面編輯）"
    >
      <div
        className={`jgm-dialog ${hasPlan ? 'has-plan' : 'is-chat-only'}`}
        onClick={(e) => e.stopPropagation()}
      >
        {/* Top Bar */}
        <header className="jgm-header">
          <div className="jgm-header-left">
            <span className="jgm-avatar-badge">
              <IconSparkle size={16} />
            </span>
            <div className="jgm-header-titles">
              <div className="jgm-title-row">
                <h2>皮克敏資訊 × Gemini 工作台</h2>
                <select
                  className="code-model-select"
                  value={selectedModel}
                  onChange={(e) => setSelectedModel(e.target.value)}
                  disabled={loading || executing}
                  title="選擇 Gemini 模型（無法使用的進階模型將自動反灰停用並降級免費 Flash）"
                >
                  {geminiModels.length === 0 ? (
                    <option value={selectedModel || 'gemini-3.5-flash'}>
                      {modelName || 'Gemini 3.5 Flash'}
                    </option>
                  ) : (
                    geminiModels.map((m) => (
                      <option key={m.id} value={m.id} disabled={!m.available}>
                        {m.displayName}
                        {!m.available ? ' — 不可用' : ''}
                      </option>
                    ))
                  )}
                </select>
                <AiHistoryBar
                  scope="pikmin"
                  activeSessionId={historySessionId}
                  refreshTrigger={historyRefresh}
                  onSelectSession={handleLoadHistorySession}
                  onNewSession={handleResetNewSession}
                />
                <span className="jgm-meta-chip">
                  目前分頁：{activeTabLabel} · {currentData.month}
                </span>
              </div>
            </div>
          </div>

          <FlatFourStepStepper currentStageIndex={currentStageIndex} finalLabel="套用畫面" />

          <button type="button" className="jgm-close-btn" onClick={onClose} aria-label="關閉">
            <IconX size={16} />
          </button>
        </header>

        {/* Main Workspace: Centered Chatroom OR 55%/45% Split with Implementation Plan */}
        <div className="jgm-workspace">
          {/* Left Pane: Antigravity-style Chat Stream + Spacious Composer */}
          <section className="jgm-chat-pane">
            <div className="jgm-chat-scroll">
              <div className="jgm-chat-inner">
                {warning && <div className="jgm-warning-bar">{warning}</div>}

                <div className="jgm-chat-list">
                  {messages.map((m, idx) => (
                    <div
                      key={`pmsg-${idx}`}
                      className={`jgm-msg ${m.role === 'user' ? 'is-user' : 'is-gemini'}`}
                    >
                      {m.role === 'gemini' && (
                        <div className="jgm-msg-avatar">
                          <IconSparkle size={13} />
                        </div>
                      )}
                      <div className="jgm-msg-col">
                        <div className="jgm-msg-sender">
                          {m.role === 'user' ? '你' : 'Antigravity Gemini'}
                        </div>
                        <div className="jgm-msg-bubble">
                          <div className="jgm-msg-text">{m.content}</div>
                        </div>
                      </div>
                    </div>
                  ))}

                  {loading && (
                    <div className="jgm-msg is-gemini">
                      <div className="jgm-msg-avatar">
                        <IconSparkle size={13} />
                      </div>
                      <div className="jgm-msg-col">
                        <div className="jgm-msg-sender">Antigravity Gemini</div>
                        <div className="jgm-msg-bubble is-thinking">
                          <span className="jgm-dots">
                            <i />
                            <i />
                            <i />
                          </span>
                          <span>正在查證遊戲資訊並規劃皮克敏畫面 Plan…</span>
                        </div>
                      </div>
                    </div>
                  )}
                </div>

                {userTurns === 0 && !loading && (
                  <div className="jgm-quick-chips">
                    {quickPrompts.map((prompt) => (
                      <button
                        key={prompt}
                        type="button"
                        className="jgm-quick-chip"
                        onClick={() => void sendPromptText(prompt)}
                      >
                        <IconSparkle size={12} />
                        <span>{prompt}</span>
                      </button>
                    ))}
                  </div>
                )}

                <div ref={chatEndRef} />
              </div>
            </div>

            {/* Antigravity-style Rounded Floating Composer（無送出按鈕：產生 Plan → 反覆重新整理 Plan ＋ 終止 Task） */}
            <div className="jgm-composer-wrap">
              <form className="jgm-composer-box" onSubmit={handleGeneratePlan}>
                <textarea
                  ref={composerRef}
                  className="jgm-composer-textarea"
                  rows={3}
                  placeholder={
                    hasPlan
                      ? '輸入修改意見後點「重新整理 Plan」（例：把種花重點改成 3 條、補上社群日日期）…'
                      : '輸入你想修改的皮克敏資訊內容、更新當月主花／活動，或新增攻略區塊（Enter 產生 Plan · Shift+Enter 換行）'
                  }
                  value={input}
                  onChange={(e) => setInput(e.target.value)}
                  onKeyDown={(e) => {
                    if (isPlainEnter(e)) {
                      e.preventDefault();
                      void handleGeneratePlan();
                    }
                  }}
                  disabled={loading || executing}
                />
                <div className="jgm-composer-footer">
                  <div className="jgm-composer-hints">
                    <span>Enter {hasPlan ? '重新整理 Plan' : '產生 Plan'}</span>
                    <span>·</span>
                    <span>Shift + Enter 換行</span>
                  </div>
                  <div className="jgm-composer-actions">
                    {(loading || executing) && (
                      <button
                        type="button"
                        className="btn-danger-outline btn-sm"
                        onClick={handleAbortTask}
                      >
                        ⏹ 終止 Task
                      </button>
                    )}
                    <button
                      type="submit"
                      className="jgm-plan-trigger-btn"
                      disabled={loading || executing}
                      title="結合皮克敏模板與輸入文字，產生或重新整理 Implementation Plan"
                    >
                      <IconSparkle size={13} />
                      <span>{hasPlan ? '重新整理 Plan' : '產生 Plan'}</span>
                    </button>
                  </div>
                </div>
              </form>
            </div>
          </section>

          {/* Right Pane: Pikmin Implementation Plan Artifact Panel */}
          {hasPlan && plan && (
            <aside className="jgm-plan-pane" aria-label="皮克敏畫面 Implementation Plan">
              <div className="jgm-plan-pane-head">
                <div className="jgm-plan-pane-title">
                  <span className="jgm-artifact-pill">Implementation Plan</span>
                  <strong>{plan.title}</strong>
                  {plan.summary && <p>{plan.summary}</p>}
                </div>
                <button
                  type="button"
                  className="btn-secondary btn-sm"
                  onClick={() => setShowJsonEditor((v) => !v)}
                >
                  {showJsonEditor ? '隱藏 JSON' : '微調 JSON'}
                </button>
              </div>

              <div className="jgm-plan-scroll">
                {execResult && (
                  <div className="jgm-exec-card">
                    <div className="jgm-exec-card-head">
                      <strong>✓ 已套用並更新皮克敏畫面</strong>
                      <span className="jira-subtask-badge done">已寫入 pikmin.json</span>
                    </div>
                    <div className="jgm-exec-results">
                      <div className="jgm-exec-row is-ok">
                        <strong>✓</strong>
                        <span>{execResult.message}</span>
                      </div>
                    </div>
                  </div>
                )}

                <div className="jgm-draft-cards">
                  {/* Affected Tabs & Fields */}
                  <div className="jgm-draft-item">
                    <div className="jgm-draft-item-head">
                      <span className="jgm-kind-badge is-update">影響分頁與欄位</span>
                      <span className="mono">{patchKeys.length} 個欄位</span>
                    </div>
                    <div className="pikmin-chip-list" style={{ marginTop: 6 }}>
                      {(plan.targetTabs.length > 0 ? plan.targetTabs : [activeTabLabel]).map(
                        (tab) => (
                          <span key={tab} className="pikmin-chip accent">
                            {tab}
                          </span>
                        )
                      )}
                      {patchKeys.map((k) => (
                        <span key={k} className="pikmin-chip soft mono">
                          {k}
                        </span>
                      ))}
                    </div>
                  </div>

                  {/* Human-readable Changes Summary */}
                  <div className="jgm-draft-item">
                    <div className="jgm-draft-item-head">
                      <span className="jgm-kind-badge is-create">預計畫面變更內容</span>
                    </div>
                    <ul className="pikmin-bullet-list compact" style={{ marginTop: 8 }}>
                      {(plan.changesSummary.length > 0
                        ? plan.changesSummary
                        : ['依右側 JSON 補丁更新皮克敏資訊資料與畫面']).map((line, i) => (
                        <li key={i}>{line}</li>
                      ))}
                    </ul>
                  </div>

                  {/* Optional Power-User JSON Patch Editor */}
                  {showJsonEditor && (
                    <div className="jgm-draft-item">
                      <div className="jgm-draft-item-head">
                        <span className="jgm-kind-badge is-update">JSON 補丁預覽（可直接微調）</span>
                      </div>
                      <textarea
                        className="ui-textarea mono"
                        rows={12}
                        style={{ marginTop: 8, fontSize: 12 }}
                        value={patchDraft}
                        onChange={(e) => {
                          setPatchDraft(e.target.value);
                          setPatchError(null);
                        }}
                      />
                      {patchError && (
                        <div className="jgm-warning-bar" style={{ marginTop: 6 }}>
                          {patchError}
                        </div>
                      )}
                    </div>
                  )}
                </div>
              </div>

              <div className="jgm-plan-footer">
                <button
                  type="button"
                  className="btn-ghost btn-sm"
                  onClick={() => {
                    setPlan(null);
                    setPatchDraft('');
                    setExecResult(null);
                  }}
                  disabled={executing}
                >
                  清除 Plan
                </button>
                <button
                  type="button"
                  className="btn-primary btn-sm"
                  onClick={handleConfirmExecutePlan}
                  disabled={executing}
                >
                  <IconCheck size={13} />
                  {executing ? '正在套用至皮克敏畫面…' : '確認並執行 Plan'}
                </button>
              </div>
            </aside>
          )}
        </div>
      </div>
    </div>
  );
};
