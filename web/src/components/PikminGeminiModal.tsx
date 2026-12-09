import React, { useEffect, useRef, useState } from 'react';
import { isPlainEnter } from '../utils/ime';
import type {
  ExecutePikminPlanResponse,
  GrillMessage,
  PikminGeminiDiscussResponse,
  PikminHubData,
  PikminImplementationPlan,
} from '../types/companion';
import { IconCheck, IconSend, IconSparkle, IconX } from './Icons';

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
  const [mode, setMode] = useState<string>('antigravity_agy');
  const [modelName, setModelName] = useState<string>('Antigravity Gemini');
  const [warning, setWarning] = useState<string | null>(null);
  const [conversationId, setConversationId] = useState<string | null>(null);

  // Implementation Plan Artifact state
  const [plan, setPlan] = useState<PikminImplementationPlan | null>(null);
  const [patchDraft, setPatchDraft] = useState('');
  const [patchError, setPatchError] = useState<string | null>(null);
  const [showJsonEditor, setShowJsonEditor] = useState(false);
  const [execResult, setExecResult] = useState<ExecutePikminPlanResponse | null>(null);

  const chatEndRef = useRef<HTMLDivElement | null>(null);
  const composerRef = useRef<HTMLTextAreaElement | null>(null);

  useEffect(() => {
    if (!open) return;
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

  const callDiscuss = async (nextMessages: GrillMessage[], forcePlan = false) => {
    setLoading(true);
    setWarning(null);
    try {
      const res = await fetch('/api/pikmin/gemini-discuss', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          messages: nextMessages,
          activeTab,
          currentPlan: getActivePlanPayload(),
          forcePlan,
          conversationId,
        }),
      });
      if (!res.ok) throw new Error(await readErr(res, `HTTP ${res.status}`));
      const data: PikminGeminiDiscussResponse = await res.json();
      setMode(data.mode);
      setModelName(data.model);
      setWarning(data.warning);
      if (data.conversationId) {
        setConversationId(data.conversationId);
      }
      setMessages([
        ...nextMessages,
        { role: 'gemini', content: data.reply, timestamp: new Date().toISOString() },
      ]);
      if (data.plan) {
        applyIncomingPlan(data.plan);
      }
    } catch (err) {
      onNotify(
        err instanceof Error ? `詢問 Antigravity Gemini 失敗：${err.message}` : '詢問失敗',
        true
      );
    } finally {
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
    await callDiscuss(nextMsgs, false);
  };

  const handleSend = async (e?: React.FormEvent) => {
    e?.preventDefault();
    await sendPromptText(input);
  };

  const handleGeneratePlan = async () => {
    if (loading || executing) return;
    const nextMsgs =
      userTurns > 0
        ? messages
        : [
            ...messages,
            {
              role: 'user',
              content: `請上網查詢《Pikmin Bloom》最新遊戲版本與 ${currentData.month} 官方公告，規劃更新「${activeTabLabel}」與相關分頁的 Implementation Plan。`,
              timestamp: new Date().toISOString(),
            },
          ];
    if (nextMsgs !== messages) setMessages(nextMsgs);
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
                <span
                  className={`jgm-engine-pill ${isAntigravityConnected ? 'is-live' : 'is-fallback'}`}
                >
                  <span className="jgm-engine-dot" />
                  {mode === 'antigravity_agy' ? modelName : 'Antigravity Gemini'}
                </span>
                <span className="jgm-meta-chip">
                  目前分頁：{activeTabLabel} · {currentData.month}
                </span>
              </div>
            </div>
          </div>

          <div className="jgm-stepper-inline" aria-label="執行流程階段">
            {[
              { num: 1, label: '討論' },
              { num: 2, label: '建 Plan' },
              { num: 3, label: '檢視修改' },
              { num: 4, label: '套用畫面' },
            ].map((st) => (
              <span
                key={st.num}
                className={`jgm-step ${
                  currentStageIndex === st.num
                    ? 'is-current'
                    : currentStageIndex > st.num
                      ? 'is-done'
                      : ''
                }`}
              >
                <span className="jgm-step-num">{st.num}</span>
                <span>{st.label}</span>
              </span>
            ))}
          </div>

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

            {/* Antigravity-style Rounded Floating Composer */}
            <div className="jgm-composer-wrap">
              <form className="jgm-composer-box" onSubmit={handleSend}>
                <textarea
                  ref={composerRef}
                  className="jgm-composer-textarea"
                  rows={3}
                  placeholder={
                    hasPlan
                      ? '繼續在這裡要求 Gemini 修改右側 Plan（例：把種花重點改成 3 條、補上社群日日期）…'
                      : '輸入你想修改的皮克敏資訊內容、更新當月主花／活動，或新增攻略區塊（Enter 送出 · Shift+Enter 換行）'
                  }
                  value={input}
                  onChange={(e) => setInput(e.target.value)}
                  onKeyDown={(e) => {
                    if (isPlainEnter(e)) {
                      e.preventDefault();
                      void handleSend();
                    }
                  }}
                  disabled={loading || executing}
                />
                <div className="jgm-composer-footer">
                  <div className="jgm-composer-hints">
                    <span>Enter 送出</span>
                    <span>·</span>
                    <span>Shift + Enter 換行</span>
                  </div>
                  <div className="jgm-composer-actions">
                    <button
                      type="button"
                      className="jgm-plan-trigger-btn"
                      onClick={handleGeneratePlan}
                      disabled={loading || executing}
                      title="立即根據對話內容產生或重整皮克敏 Implementation Plan"
                    >
                      <IconSparkle size={13} />
                      <span>{hasPlan ? '重新整理 Plan' : '產生 Plan'}</span>
                    </button>
                    <button
                      type="submit"
                      className="jgm-send-circle-btn"
                      disabled={loading || executing || !input.trim()}
                      aria-label={hasPlan ? '送出修改指示' : '送出訊息'}
                      title={hasPlan ? '送出修改指示' : '送出訊息'}
                    >
                      <IconSend size={15} />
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
