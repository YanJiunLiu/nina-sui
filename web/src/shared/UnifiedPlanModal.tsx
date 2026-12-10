import React, { useEffect, useRef, useState } from 'react';
import { isPlainEnter } from '../utils/ime';
import {
  AiHistoryBar,
  FlatFourStepStepper,
  saveAiHistorySession,
  type AiHistoryScope,
  type AiHistorySession,
  type AiHistoryTurn,
} from './AiHistoryBar';
import { IconCheck, IconSparkle, IconX } from './Icons';

export interface UnifiedModelChoice {
  id: string;
  displayName: string;
  available: boolean;
}

export interface UnifiedPlanModalProps {
  open: boolean;
  scope: AiHistoryScope;
  title: string;
  subtitle?: string;
  welcomeMessage: string;
  inputPlaceholderFirst: string;
  inputPlaceholderRefine: string;
  executeLabel?: string;
  models: UnifiedModelChoice[];
  selectedModel: string;
  onSelectModel: (id: string) => void;
  extraControls?: React.ReactNode;
  onGenerateOrRefinePlan: (params: {
    inputText: string;
    turns: AiHistoryTurn[];
    currentPlan: string | null;
    model: string;
    signal: AbortSignal;
  }) => Promise<{ reply: string; plan: string; modelUsed?: string; warning?: string | null }>;
  onExecutePlan: (params: {
    plan: string;
    model: string;
    signal: AbortSignal;
  }) => Promise<{ message: string; linkUrl?: string | null }>;
  onClose: () => void;
  onNotify: (msg: string, isError?: boolean) => void;
}

export const UnifiedPlanModal: React.FC<UnifiedPlanModalProps> = ({
  open,
  scope,
  title,
  subtitle,
  welcomeMessage,
  inputPlaceholderFirst,
  inputPlaceholderRefine,
  executeLabel = '確認並執行 Plan',
  models,
  selectedModel,
  onSelectModel,
  extraControls,
  onGenerateOrRefinePlan,
  onExecutePlan,
  onClose,
  onNotify,
}) => {
  const [turns, setTurns] = useState<AiHistoryTurn[]>([]);
  const [input, setInput] = useState('');
  const [planText, setPlanText] = useState<string>('');
  const [loading, setLoading] = useState(false);
  const [executing, setExecuting] = useState(false);
  const [warning, setWarning] = useState<string | null>(null);
  const [execResult, setExecResult] = useState<{ message: string; linkUrl?: string | null } | null>(null);
  const [sessionId, setSessionId] = useState<string | null>(null);
  const [historyRefresh, setHistoryRefresh] = useState(0);

  const abortRef = useRef<AbortController | null>(null);
  const chatEndRef = useRef<HTMLDivElement | null>(null);

  const resetNewSession = () => {
    abortRef.current?.abort();
    setSessionId(null);
    setInput('');
    setPlanText('');
    setWarning(null);
    setExecResult(null);
    setTurns([
      {
        role: 'assistant',
        content: welcomeMessage,
        timestamp: new Date().toISOString(),
      },
    ]);
  };

  useEffect(() => {
    if (!open) return;
    resetNewSession();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [open]);

  useEffect(() => {
    chatEndRef.current?.scrollIntoView({ behavior: 'smooth' });
  }, [turns, loading]);

  if (!open) return null;

  const hasPlan = planText.trim().length > 0;
  const stageIdx = execResult ? 4 : executing ? 4 : hasPlan ? 2 : 1;

  const handleAbort = () => {
    if (abortRef.current) {
      abortRef.current.abort();
      abortRef.current = null;
    }
    setLoading(false);
    setExecuting(false);
    setTurns((prev) => [
      ...prev,
      { role: 'assistant', content: '⏹ 已手動終止本次 Task。', timestamp: new Date().toISOString() },
    ]);
    onNotify('已終止進行中的 Task');
  };

  const handlePlanAction = async () => {
    const trimmed = input.trim();
    if (!trimmed) {
      onNotify('請先輸入需求或調整說明', true);
      return;
    }
    if (loading || executing) return;

    const nextTurns: AiHistoryTurn[] = [
      ...turns,
      { role: 'user', content: trimmed, timestamp: new Date().toISOString() },
    ];
    setTurns(nextTurns);
    setInput('');
    setWarning(null);
    setExecResult(null);
    setLoading(true);

    const ac = new AbortController();
    abortRef.current = ac;

    try {
      const res = await onGenerateOrRefinePlan({
        inputText: trimmed,
        turns: nextTurns,
        currentPlan: hasPlan ? planText : null,
        model: selectedModel,
        signal: ac.signal,
      });
      const updatedTurns: AiHistoryTurn[] = [
        ...nextTurns,
        { role: 'assistant', content: res.reply, timestamp: new Date().toISOString() },
      ];
      setTurns(updatedTurns);
      setPlanText(res.plan);
      if (res.warning) setWarning(res.warning);

      const saved = await saveAiHistorySession(scope, {
        id: sessionId,
        title: trimmed.slice(0, 60),
        model: res.modelUsed || selectedModel,
        turns: updatedTurns,
        planJson: { planText: res.plan },
        status: 'plan_ready',
      });
      if (saved) {
        setSessionId(saved.id);
        setHistoryRefresh((n) => n + 1);
      }
    } catch (err) {
      if ((err as { name?: string })?.name === 'AbortError') return;
      onNotify(err instanceof Error ? err.message : '產生 Plan 失敗', true);
    } finally {
      abortRef.current = null;
      setLoading(false);
    }
  };

  const handleExecute = async () => {
    if (!hasPlan || loading || executing) return;
    setExecuting(true);
    const ac = new AbortController();
    abortRef.current = ac;
    try {
      const res = await onExecutePlan({
        plan: planText,
        model: selectedModel,
        signal: ac.signal,
      });
      setExecResult(res);
      onNotify(res.message);
      const saved = await saveAiHistorySession(scope, {
        id: sessionId,
        title: turns.find((t) => t.role === 'user')?.content.slice(0, 60) || title,
        model: selectedModel,
        turns: [
          ...turns,
          { role: 'assistant', content: `✅ ${res.message}`, timestamp: new Date().toISOString() },
        ],
        planJson: { planText },
        status: 'executed',
      });
      if (saved) {
        setSessionId(saved.id);
        setHistoryRefresh((n) => n + 1);
      }
    } catch (err) {
      if ((err as { name?: string })?.name === 'AbortError') return;
      onNotify(err instanceof Error ? err.message : '執行 Plan 失敗', true);
    } finally {
      abortRef.current = null;
      setExecuting(false);
    }
  };

  const handleLoadHistory = (s: AiHistorySession) => {
    setSessionId(s.id);
    setTurns(s.turns.length > 0 ? s.turns : [{ role: 'assistant', content: welcomeMessage }]);
    const savedPlan =
      s.planJson && typeof s.planJson === 'object' && 'planText' in (s.planJson as Record<string, unknown>)
        ? String((s.planJson as { planText?: string }).planText || '')
        : '';
    setPlanText(savedPlan);
    setExecResult(null);
    setWarning(null);
  };

  return (
    <div
      className="jgm-backdrop"
      style={{ zIndex: 1600 }}
      onClick={onClose}
      role="dialog"
      aria-modal="true"
      aria-label={title}
    >
      <div
        className={`jgm-dialog ${hasPlan ? 'has-plan' : 'is-chat-only'}`}
        onClick={(e) => e.stopPropagation()}
      >
        <header className="jgm-header">
          <div className="jgm-header-left">
            <span className="jgm-avatar-badge">
              <IconSparkle size={16} />
            </span>
            <div className="jgm-header-titles">
              <div className="jgm-title-row">
                <h2>{title}</h2>
                <select
                  className="code-model-select"
                  value={selectedModel}
                  onChange={(e) => onSelectModel(e.target.value)}
                  disabled={loading || executing}
                >
                  {models.map((m) => (
                    <option key={m.id} value={m.id} disabled={!m.available}>
                      {m.displayName}
                      {!m.available ? ' — 不可用' : ''}
                    </option>
                  ))}
                </select>
                <AiHistoryBar
                  scope={scope}
                  activeSessionId={sessionId}
                  refreshTrigger={historyRefresh}
                  onSelectSession={handleLoadHistory}
                  onNewSession={resetNewSession}
                />
                {subtitle && <span className="jgm-meta-chip">{subtitle}</span>}
              </div>
            </div>
          </div>

          <FlatFourStepStepper currentStageIndex={stageIdx} />

          <button type="button" className="jgm-close-btn" onClick={onClose} aria-label="關閉">
            <IconX size={16} />
          </button>
        </header>

        <div className="jgm-workspace">
          {/* Left: Prompt + History Stream */}
          <section className="jgm-chat-pane">
            {extraControls && <div style={{ padding: '10px 16px 0' }}>{extraControls}</div>}
            {warning && (
              <div className="set-alert err" style={{ margin: '10px 16px 0', fontSize: 12.5 }}>
                {warning}
              </div>
            )}
            <div className="jgm-chat-scroll">
              {turns.map((m, idx) => (
                <div key={idx} className={`jgm-msg ${m.role === 'user' ? 'is-user' : 'is-gemini'}`}>
                  <div className="jgm-msg-bubble" style={{ whiteSpace: 'pre-wrap' }}>
                    {m.content}
                  </div>
                </div>
              ))}
              {loading && (
                <div className="jgm-msg is-gemini">
                  <div className="jgm-msg-bubble">正在產生 Implementation Plan…</div>
                </div>
              )}
              <div ref={chatEndRef} />
            </div>

            <div className="jgm-composer-wrap">
              <textarea
                className="jgm-composer-input"
                rows={3}
                value={input}
                onChange={(e) => setInput(e.target.value)}
                onKeyDown={(e) => {
                  if (isPlainEnter(e)) {
                    e.preventDefault();
                    void handlePlanAction();
                  }
                }}
                placeholder={hasPlan ? inputPlaceholderRefine : inputPlaceholderFirst}
                disabled={loading || executing}
              />
              <div className="jgm-composer-actions" style={{ display: 'flex', justifyContent: 'flex-end', gap: 8 }}>
                {(loading || executing) && (
                  <button type="button" className="btn-danger-outline btn-sm" onClick={handleAbort}>
                    ⏹ 終止 Task
                  </button>
                )}
                <button
                  type="button"
                  className="btn-primary btn-sm"
                  onClick={() => void handlePlanAction()}
                  disabled={loading || executing || !input.trim()}
                >
                  <IconSparkle size={13} />
                  {hasPlan ? '重新整理 Plan' : '產生 Plan'}
                </button>
              </div>
            </div>
          </section>

          {/* Right: Implementation Plan Review & Execute */}
          {hasPlan && (
            <section className="jgm-plan-pane" style={{ display: 'flex', flexDirection: 'column', gap: 10, padding: 16 }}>
              <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 8 }}>
                <strong style={{ fontSize: 14 }}>Implementation Plan（可直接微調）</strong>
                <span className="jgm-meta-chip">步驟 3：檢視修改 → 步驟 4：確認執行</span>
              </div>
              <textarea
                className="ui-input mono"
                style={{ flex: 1, minHeight: 320, resize: 'none', lineHeight: 1.55, fontSize: 12.5 }}
                value={planText}
                onChange={(e) => setPlanText(e.target.value)}
                disabled={executing}
              />
              {execResult && (
                <div className="set-alert ok" style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 8 }}>
                  <span>{execResult.message}</span>
                  {execResult.linkUrl && (
                    <a
                      href={execResult.linkUrl}
                      target="_blank"
                      rel="noreferrer"
                      className="btn-secondary btn-sm"
                      style={{ textDecoration: 'none' }}
                    >
                      開啟 Google 簡報 ↗
                    </a>
                  )}
                </div>
              )}
              <div style={{ display: 'flex', justifyContent: 'flex-end', gap: 8 }}>
                {executing && (
                  <button type="button" className="btn-danger-outline btn-sm" onClick={handleAbort}>
                    ⏹ 終止 Task
                  </button>
                )}
                <button
                  type="button"
                  className="btn-primary"
                  onClick={() => void handleExecute()}
                  disabled={loading || executing || !planText.trim()}
                >
                  <IconCheck size={14} />
                  {executing ? '執行中…' : executeLabel}
                </button>
              </div>
            </section>
          )}
        </div>
      </div>
    </div>
  );
};
