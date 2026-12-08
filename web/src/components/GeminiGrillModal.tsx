import React, { useCallback, useEffect, useRef, useState } from 'react';
import { isPlainEnter } from '../utils/ime';
import type {
  GeminiConfigPublic,
  GrillMessage,
  GrillWorkTaskResponse,
  SuggestedWorkTask,
  WorkTaskItem,
} from '../types/companion';
import {
  IconCheck,
  IconCopy,
  IconPlus,
  IconSend,
  IconSettings,
  IconSparkle,
  IconTrash,
  IconX,
} from './Icons';

interface GeminiGrillModalProps {
  open: boolean;
  dateKey: string;
  existingWorkTitles: string[];
  onClose: () => void;
  onConfirmAdd: (task: WorkTaskItem) => void;
  onNotify: (msg: string, isError?: boolean) => void;
}

function makeId(prefix: string): string {
  return `${prefix}-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 6)}`;
}

export const GeminiGrillModal: React.FC<GeminiGrillModalProps> = ({
  open,
  dateKey,
  existingWorkTitles,
  onClose,
  onConfirmAdd,
  onNotify,
}) => {
  const [messages, setMessages] = useState<GrillMessage[]>([]);
  const [input, setInput] = useState('');
  const [loading, setLoading] = useState(false);
  const [mode, setMode] = useState<string>('guided_local');
  const [modelName, setModelName] = useState<string>('gemini-2.5-flash');
  const [questionRound, setQuestionRound] = useState(0);
  const [warning, setWarning] = useState<string | null>(null);
  const [antigravityPrompt, setAntigravityPrompt] = useState('');
  const [copiedPrompt, setCopiedPrompt] = useState(false);

  // Suggested task draft (editable before confirming)
  const [draftTask, setDraftTask] = useState<SuggestedWorkTask | null>(null);
  const [newSubtaskText, setNewSubtaskText] = useState('');

  // Optional Gemini API Key local config panel
  const [configOpen, setConfigOpen] = useState(false);
  const [geminiConfig, setGeminiConfig] = useState<GeminiConfigPublic | null>(null);
  const [apiKeyInput, setApiKeyInput] = useState('');
  const [modelInput, setModelInput] = useState('gemini-2.5-flash');
  const [savingConfig, setSavingConfig] = useState(false);

  const chatEndRef = useRef<HTMLDivElement | null>(null);

  const fetchGeminiConfig = useCallback(async () => {
    try {
      const res = await fetch('/api/calendar/gemini-config');
      if (res.ok) {
        const cfg: GeminiConfigPublic = await res.json();
        setGeminiConfig(cfg);
        setModelInput(cfg.model || 'gemini-2.5-flash');
      }
    } catch {
      // ignore
    }
  }, []);

  const callGrillEndpoint = useCallback(
    async (nextMessages: GrillMessage[], forceFinalize = false) => {
      setLoading(true);
      setWarning(null);
      try {
        const res = await fetch('/api/calendar/grill', {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({
            date: dateKey,
            existingWorkTitles,
            messages: nextMessages,
            forceFinalize,
          }),
        });
        if (!res.ok) throw new Error(`HTTP ${res.status}`);
        const data: GrillWorkTaskResponse = await res.json();
        setMode(data.mode);
        setModelName(data.model);
        setQuestionRound(data.questionRound);
        setWarning(data.warning);
        setAntigravityPrompt(data.antigravityPrompt);

        const aiMsg: GrillMessage = {
          role: 'gemini',
          content: data.reply,
          timestamp: new Date().toISOString(),
        };
        setMessages([...nextMessages, aiMsg]);
        if (data.suggestedTask) {
          setDraftTask(data.suggestedTask);
        }
      } catch (err) {
        onNotify(
          err instanceof Error ? `Gemini Grill Me 失敗：${err.message}` : 'Grill Me 請求失敗',
          true
        );
      } finally {
        setLoading(false);
      }
    },
    [dateKey, existingWorkTitles, onNotify]
  );

  // Initialize fresh grill session whenever modal opens
  useEffect(() => {
    if (!open) return;
    setMessages([]);
    setInput('');
    setDraftTask(null);
    setNewSubtaskText('');
    setWarning(null);
    setQuestionRound(0);
    setCopiedPrompt(false);
    setConfigOpen(false);
    fetchGeminiConfig();
    setMessages([
      {
        role: 'gemini',
        content: `嗨！準備在 **${dateKey}** 新增工作任務嗎？讓我先用 **Grill-Me 模式**幫你把關需求、驗收標準與潛在盲點。\n\n請先告訴我：**你今天打算新增什麼工作任務？**（可以簡短描述目標，若有 Jira 單號也可一併附上）`,
        timestamp: new Date().toISOString(),
      },
    ]);
  }, [open, dateKey, fetchGeminiConfig]);

  useEffect(() => {
    chatEndRef.current?.scrollIntoView({ behavior: 'smooth' });
  }, [messages, draftTask, loading]);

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

  const handleSend = async (e?: React.FormEvent) => {
    e?.preventDefault();
    const trimmed = input.trim();
    if (!trimmed || loading) return;
    const nextMsgs: GrillMessage[] = [
      ...messages,
      { role: 'user', content: trimmed, timestamp: new Date().toISOString() },
    ];
    setMessages(nextMsgs);
    setInput('');
    await callGrillEndpoint(nextMsgs, false);
  };

  const handleForceFinalize = async () => {
    if (loading || userTurns === 0) return;
    await callGrillEndpoint(messages, true);
  };

  const handleSaveGeminiConfig = async (clearKey = false) => {
    setSavingConfig(true);
    try {
      const res = await fetch('/api/calendar/gemini-config', {
        method: 'PUT',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          apiKey: clearKey ? null : apiKeyInput.trim() || null,
          model: modelInput.trim() || 'gemini-2.5-flash',
          clearApiKey: clearKey,
        }),
      });
      if (!res.ok) throw new Error(`HTTP ${res.status}`);
      const updated: GeminiConfigPublic = await res.json();
      setGeminiConfig(updated);
      setApiKeyInput('');
      onNotify(
        clearKey
          ? '已清除本地 Gemini API Key（將改用引導模式或環境變數）'
          : '已更新本地 Gemini API 設定，下一則回覆將立即套用'
      );
    } catch (err) {
      onNotify(err instanceof Error ? `儲存設定失敗：${err.message}` : '儲存設定失敗', true);
    } finally {
      setSavingConfig(false);
    }
  };

  const handleCopyAntigravityPrompt = () => {
    const promptText =
      antigravityPrompt ||
      `/grill-me 請針對我預計加入「${dateKey}」工作清單的新任務進行深度訪談，直到驗收標準、風險與執行步驟完全明確。`;
    navigator.clipboard?.writeText(promptText).catch(() => {});
    setCopiedPrompt(true);
    onNotify('已複製 /grill-me 討論指令，可貼給 Antigravity 中的 Gemini 深度訪談');
    window.setTimeout(() => setCopiedPrompt(false), 2200);
  };

  const handleAddSubtaskToDraft = () => {
    const txt = newSubtaskText.trim();
    if (!txt || !draftTask) return;
    setDraftTask({ ...draftTask, subtasks: [...draftTask.subtasks, txt] });
    setNewSubtaskText('');
  };

  const handleConfirmTask = () => {
    if (!draftTask || !draftTask.title.trim()) {
      onNotify('請確認工作標題不可為空', true);
      return;
    }
    const taskId = makeId('wk');
    const item: WorkTaskItem = {
      id: taskId,
      title: draftTask.title.trim(),
      done: false,
      priority: draftTask.priority || 'medium',
      estimatedMinutes: draftTask.estimatedMinutes ?? null,
      definitionOfDone: draftTask.definitionOfDone.trim(),
      subtasks: draftTask.subtasks
        .map((t) => t.trim())
        .filter(Boolean)
        .map((title, idx) => ({
          id: `${taskId}-s${idx + 1}`,
          title,
          done: false,
        })),
      grillSummary: draftTask.grillSummary.trim() || null,
      grillTranscript: messages,
      jiraKey: draftTask.jiraKey?.trim() ? draftTask.jiraKey.trim().toUpperCase() : null,
      createdAt: new Date().toISOString(),
    };
    onConfirmAdd(item);
  };

  return (
    <div className="modal-backdrop" onClick={onClose} role="dialog" aria-modal="true">
      <div className="modal-card grill-modal" onClick={(e) => e.stopPropagation()}>
        <header className="modal-head">
          <div>
            <h2 className="modal-title" style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
              <IconSparkle size={17} />
              與 Gemini 討論新增工作（Grill Me）
            </h2>
            <p className="modal-sub">
              新增「{dateKey}」工作前，先由 Gemini 逐輪詰問目標、驗收標準 (DoD)、風險與拆解步驟
            </p>
          </div>
          <div className="grill-head-actions">
            <span className={`grill-mode-pill ${geminiConfig?.configured ? 'api' : 'local'}`}>
              {mode === 'gemini_api' || geminiConfig?.configured
                ? `Gemini API · ${geminiConfig?.model || modelName}`
                : '本機引導 Grill-Me'}
            </span>
            <button
              type="button"
              className={`btn-icon sm ${configOpen ? 'active' : ''}`}
              onClick={() => setConfigOpen((v) => !v)}
              title="設定 Gemini API Key 與模型"
            >
              <IconSettings size={14} />
            </button>
            <button type="button" className="btn-icon sm" onClick={onClose} aria-label="關閉">
              <IconX size={16} />
            </button>
          </div>
        </header>

        {/* Optional Gemini API Key local setup panel */}
        {configOpen && (
          <div className="grill-config-bar">
            <div className="grill-config-row">
              <span className="grill-config-status">
                目前狀態：
                <strong>
                  {geminiConfig?.configured
                    ? `已連線（${geminiConfig.source === 'env' ? '環境變數 GEMINI_API_KEY' : geminiConfig.maskedKey}）`
                    : '未設定 API Key（使用本機引導式 Grill-Me）'}
                </strong>
              </span>
              {geminiConfig?.configured && geminiConfig.source === 'local_config' && (
                <button
                  type="button"
                  className="btn-ghost btn-sm"
                  onClick={() => handleSaveGeminiConfig(true)}
                  disabled={savingConfig}
                >
                  清除金鑰
                </button>
              )}
            </div>
            <div className="grill-config-inputs">
              <input
                type="password"
                className="ui-input sm"
                placeholder="選填：輸入 Gemini API Key（僅存於本機 .nina-sui/gemini_config.json）"
                value={apiKeyInput}
                onChange={(e) => setApiKeyInput(e.target.value)}
              />
              <select
                className="ui-input sm grill-model-select"
                value={modelInput}
                onChange={(e) => setModelInput(e.target.value)}
              >
                <option value="gemini-2.5-flash">gemini-2.5-flash</option>
                <option value="gemini-2.5-pro">gemini-2.5-pro</option>
                <option value="gemini-2.0-flash">gemini-2.0-flash</option>
              </select>
              <button
                type="button"
                className="btn-primary btn-sm"
                onClick={() => handleSaveGeminiConfig(false)}
                disabled={savingConfig}
              >
                {savingConfig ? '儲存中...' : '儲存設定'}
              </button>
            </div>
          </div>
        )}

        {warning && <div className="grill-warning-banner">{warning}</div>}

        <div className="grill-body">
          {/* Chat Transcript */}
          <div className="grill-chat-log">
            {messages.map((msg, idx) => (
              <div
                key={`${msg.role}-${idx}`}
                className={`grill-bubble ${msg.role === 'user' ? 'is-user' : 'is-gemini'}`}
              >
                <div className="grill-bubble-meta">
                  <span>{msg.role === 'user' ? '你' : 'Gemini Grill-Me'}</span>
                  {msg.role === 'gemini' && idx > 0 && questionRound > 0 && (
                    <span className="grill-round-tag">第 {Math.min(idx, 4)} 輪</span>
                  )}
                </div>
                <div className="grill-bubble-text">{msg.content}</div>
              </div>
            ))}
            {loading && (
              <div className="grill-bubble is-gemini is-loading">
                <div className="grill-bubble-meta">Gemini Grill-Me</div>
                <div className="grill-bubble-text">正在檢視你的回答並思考下一個關鍵詰問...</div>
              </div>
            )}
            <div ref={chatEndRef} />
          </div>

          {/* Editable Converged Work Task Preview */}
          {draftTask && (
            <div className="grill-result-card">
              <div className="grill-result-head">
                <span className="grill-result-badge">
                  <IconCheck size={12} />
                  討論收斂 · 確認工作卡片
                </span>
                <span className="grill-result-hint">可自由微調欄位後加入清單</span>
              </div>

              <div className="grill-result-grid">
                <div className="grill-field span-2">
                  <label>工作標題</label>
                  <input
                    type="text"
                    className="ui-input sm"
                    value={draftTask.title}
                    onChange={(e) => setDraftTask({ ...draftTask, title: e.target.value })}
                  />
                </div>

                <div className="grill-field">
                  <label>優先級</label>
                  <select
                    className="ui-input sm"
                    value={draftTask.priority}
                    onChange={(e) => setDraftTask({ ...draftTask, priority: e.target.value })}
                  >
                    <option value="high">高優先（High）</option>
                    <option value="medium">中優先（Medium）</option>
                    <option value="low">低優先（Low）</option>
                  </select>
                </div>

                <div className="grill-field">
                  <label>預估時間（分鐘）</label>
                  <input
                    type="number"
                    min={5}
                    max={600}
                    className="ui-input sm"
                    value={draftTask.estimatedMinutes ?? ''}
                    onChange={(e) =>
                      setDraftTask({
                        ...draftTask,
                        estimatedMinutes: e.target.value ? Number(e.target.value) : null,
                      })
                    }
                  />
                </div>

                <div className="grill-field span-2">
                  <label>驗收標準（Definition of Done）</label>
                  <input
                    type="text"
                    className="ui-input sm"
                    value={draftTask.definitionOfDone}
                    onChange={(e) =>
                      setDraftTask({ ...draftTask, definitionOfDone: e.target.value })
                    }
                  />
                </div>

                <div className="grill-field">
                  <label>關聯 Jira 單號（選填）</label>
                  <input
                    type="text"
                    className="ui-input sm"
                    placeholder="例如 PROJ-123"
                    value={draftTask.jiraKey ?? ''}
                    onChange={(e) =>
                      setDraftTask({ ...draftTask, jiraKey: e.target.value || null })
                    }
                  />
                </div>

                <div className="grill-field">
                  <label>Grill-Me 討論摘要</label>
                  <input
                    type="text"
                    className="ui-input sm"
                    value={draftTask.grillSummary}
                    onChange={(e) => setDraftTask({ ...draftTask, grillSummary: e.target.value })}
                  />
                </div>

                <div className="grill-field span-2">
                  <label>執行子步驟（{draftTask.subtasks.length} 項）</label>
                  <div className="grill-subtask-list">
                    {draftTask.subtasks.map((st, idx) => (
                      <div key={idx} className="grill-subtask-row">
                        <input
                          type="text"
                          className="ui-input sm"
                          value={st}
                          onChange={(e) => {
                            const next = [...draftTask.subtasks];
                            next[idx] = e.target.value;
                            setDraftTask({ ...draftTask, subtasks: next });
                          }}
                        />
                        <button
                          type="button"
                          className="btn-icon sm"
                          onClick={() =>
                            setDraftTask({
                              ...draftTask,
                              subtasks: draftTask.subtasks.filter((_, i) => i !== idx),
                            })
                          }
                          title="刪除此步驟"
                        >
                          <IconTrash size={13} />
                        </button>
                      </div>
                    ))}
                    <div className="grill-subtask-add">
                      <input
                        type="text"
                        className="ui-input sm"
                        placeholder="新增子步驟..."
                        value={newSubtaskText}
                        onChange={(e) => setNewSubtaskText(e.target.value)}
                        onKeyDown={(e) => {
                          if (isPlainEnter(e)) {
                            e.preventDefault();
                            handleAddSubtaskToDraft();
                          }
                        }}
                      />
                      <button
                        type="button"
                        className="btn-secondary btn-sm"
                        onClick={handleAddSubtaskToDraft}
                      >
                        <IconPlus size={12} />
                        加入步驟
                      </button>
                    </div>
                  </div>
                </div>
              </div>
            </div>
          )}
        </div>

        {/* Chat Composer & Footer Actions */}
        <footer className="grill-footer">
          <form className="grill-composer" onSubmit={handleSend}>
            <input
              type="text"
              className="ui-input"
              placeholder={
                userTurns === 0
                  ? '輸入想新增的工作內容（例如：整理 Q4 API 文件並修正 auth bug）...'
                  : '回覆 Gemini 的問題，或補充細節...'
              }
              value={input}
              onChange={(e) => setInput(e.target.value)}
              disabled={loading}
              autoFocus
            />
            <button
              type="submit"
              className="btn-primary"
              disabled={loading || !input.trim()}
            >
              <IconSend size={13} />
              送出
            </button>
          </form>

          <div className="grill-footer-actions">
            <button
              type="button"
              className="btn-ghost btn-sm"
              onClick={handleCopyAntigravityPrompt}
              title="複製 /grill-me 提示詞貼至 Antigravity 對話窗"
            >
              {copiedPrompt ? <IconCheck size={12} /> : <IconCopy size={12} />}
              {copiedPrompt ? '已複製 /grill-me 指令' : '複製給 Antigravity /grill-me'}
            </button>

            <div className="grill-footer-right">
              {userTurns > 0 && !draftTask && (
                <button
                  type="button"
                  className="btn-secondary btn-sm"
                  onClick={handleForceFinalize}
                  disabled={loading}
                >
                  <IconSparkle size={12} />
                  立即收斂成工作卡
                </button>
              )}
              {draftTask && (
                <button type="button" className="btn-primary" onClick={handleConfirmTask}>
                  <IconCheck size={14} />
                  確認加入今日工作清單
                </button>
              )}
            </div>
          </div>
        </footer>
      </div>
    </div>
  );
};
