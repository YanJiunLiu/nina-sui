import React, { useEffect, useRef, useState } from 'react';
import { isPlainEnter } from '../../utils/ime';
import type {
  CustomTabDetail,
  CustomTabGeminiDiscussResponse,
  CustomTabPlan,
  ExecuteCustomTabPlanResponse,
  GeminiModelOption,
  GeminiModelsListResponse,
} from '../../types/companion';
import { IconCheck, IconPlus, IconSend, IconSparkle, IconX } from '../../shared/Icons';

interface ChatMsg {
  role: 'user' | 'assistant';
  content: string;
}

interface TabBuilderModalProps {
  editingTab?: CustomTabDetail | null;
  googleSignedIn?: boolean;
  onClose: () => void;
  onCreated: (tab: CustomTabDetail) => void;
  onNotify: (message: string, isError?: boolean) => void;
}

export const TabBuilderModal: React.FC<TabBuilderModalProps> = ({
  editingTab,
  googleSignedIn = false,
  onClose,
  onCreated,
  onNotify,
}) => {
  const [messages, setMessages] = useState<ChatMsg[]>(() => [
    {
      role: 'assistant',
      content: editingTab
        ? `目前正在調整分頁「${editingTab.manifest.title}」。請告訴我您想新增或修改的功能，我會先更新 Implementation Plan 與右側即時預覽草圖，確認後 0 秒生效。`
        : '你好！請告訴我你想新增什麼功能的分頁（例如：「團隊值班表」、「API 壓測紀錄板」、「Jira + GitLab 每日總覽」）。我們將依「詢問討論 → 建立 Plan 與即時預覽 → 修改 Plan → 確認執行」完成，免重啟立即啟用！',
    },
  ]);
  const [input, setInput] = useState('');
  const [plan, setPlan] = useState<CustomTabPlan | null>(() =>
    editingTab
      ? {
          id: editingTab.manifest.id,
          title: editingTab.manifest.title,
          icon: editingTab.manifest.icon,
          description: editingTab.manifest.description,
          layout: '既有分頁微調',
          dataFields: [],
          features: [],
          apiEndpoints: [],
          previewHtml: editingTab.html,
          backupToGdrive: editingTab.manifest.backupToGdrive ?? true,
        }
      : null
  );
  const [conversationId, setConversationId] = useState<string | null>(null);
  const [geminiModels, setGeminiModels] = useState<GeminiModelOption[]>([]);
  const [selectedModel, setSelectedModel] = useState<string>('');
  const [discussing, setDiscussing] = useState(false);
  const [executing, setExecuting] = useState(false);
  const [stage, setStage] = useState<1 | 2 | 3 | 4>(editingTab ? 2 : 1);
  const scrollRef = useRef<HTMLDivElement | null>(null);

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
    void loadGeminiModels();
  }, []);

  useEffect(() => {
    scrollRef.current?.scrollTo({ top: scrollRef.current.scrollHeight, behavior: 'smooth' });
  }, [messages, discussing]);

  const sendDiscuss = async (overrideText?: string, forceRequestPlan = false) => {
    const text = (overrideText ?? input).trim();
    if (!text && !forceRequestPlan) return;
    if (discussing || executing) return;

    const nextMsgs: ChatMsg[] = text
      ? [...messages, { role: 'user', content: text }]
      : [...messages, { role: 'user', content: '請根據上述討論整理出完整的 Implementation Plan 與即時預覽。' }];

    setMessages(nextMsgs);
    if (!overrideText) setInput('');
    setDiscussing(true);

    try {
      const res = await fetch('/api/custom-tabs/gemini-discuss', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          messages: nextMsgs,
          currentPlan: plan,
          editingTabId: editingTab?.manifest.id ?? null,
          requestPlan: forceRequestPlan,
          conversationId,
          model: selectedModel || undefined,
        }),
      });
      if (!res.ok) {
        throw new Error((await res.text()) || `HTTP ${res.status}`);
      }
      const data: CustomTabGeminiDiscussResponse = await res.json();
      if (data.conversationId) setConversationId(data.conversationId);
      setMessages((prev) => [...prev, { role: 'assistant', content: data.reply }]);
      if (data.plan) {
        setPlan({
          ...data.plan,
          backupToGdrive: data.plan.backupToGdrive ?? plan?.backupToGdrive ?? true,
        });
        setStage(plan ? 3 : 2);
      }
      if (data.warning) {
        onNotify(`提示：${data.warning}`, false);
        void loadGeminiModels();
      }
    } catch (err) {
      onNotify(err instanceof Error ? `詢問 Gemini 失敗：${err.message}` : '詢問失敗', true);
    } finally {
      setDiscussing(false);
    }
  };

  const handleExecutePlan = async () => {
    if (!plan || executing) return;
    setExecuting(true);
    setStage(4);
    try {
      const res = await fetch('/api/custom-tabs/plan/execute', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          plan,
          conversationId,
        }),
      });
      if (!res.ok) {
        throw new Error((await res.text()) || `HTTP ${res.status}`);
      }
      const data: ExecuteCustomTabPlanResponse = await res.json();
      onNotify(data.message || `已啟用分頁「${data.tab.manifest.title}」`);
      onCreated(data.tab);
      onClose();
    } catch (err) {
      setStage(3);
      onNotify(err instanceof Error ? `建立分頁失敗：${err.message}` : '建立失敗', true);
    } finally {
      setExecuting(false);
    }
  };

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div
        className="modal-card tab-builder-modal"
        onClick={(e) => e.stopPropagation()}
        role="dialog"
        aria-label="Gemini 動態分頁產生器"
      >
        <div className="modal-header">
          <div className="tab-builder-head-left">
            <IconSparkle size={16} />
            <h3>{editingTab ? `修改分頁：${editingTab.manifest.title}` : '新增自訂分頁（Gemini 沙盒引擎）'}</h3>
            <select
              className="code-model-select"
              value={selectedModel}
              onChange={(e) => setSelectedModel(e.target.value)}
              disabled={discussing || executing}
              title="選擇 Gemini 模型（無法使用的進階模型將自動反灰停用並降級免費 Flash）"
            >
              {geminiModels.length === 0 ? (
                <option value={selectedModel || 'gemini-2.5-flash'}>
                  {selectedModel || 'gemini-2.5-flash'}
                </option>
              ) : (
                geminiModels.map((m) => (
                  <option key={m.id} value={m.id} disabled={!m.available}>
                    {m.displayName}
                    {m.tier === 'pro' ? '（進階）' : '（免費）'}
                    {!m.available ? ' — 不可用' : ''}
                  </option>
                ))
              )}
            </select>
          </div>
          <button type="button" className="btn-icon sm" onClick={onClose} aria-label="關閉">
            <IconX size={15} />
          </button>
        </div>

        {/* 4-Stage Stepper (Same UX as Jira "詢問 Gemini") */}
        <div className="tab-builder-stepper">
          {[
            [1, '1. 詢問討論'],
            [2, '2. 建立 Plan'],
            [3, '3. 修改 Plan'],
            [4, '4. 確認執行'],
          ].map(([num, label]) => (
            <div
              key={num}
              className={`tab-builder-step ${stage === num ? 'is-active' : ''} ${stage > Number(num) ? 'is-done' : ''}`}
            >
              {label}
            </div>
          ))}
        </div>

        <div className="tab-builder-body">
          {/* Left: Gemini Conversation */}
          <div className="tab-builder-chat-col">
            <div className="tab-builder-messages" ref={scrollRef}>
              {messages.map((m, idx) => (
                <div key={idx} className={`tab-builder-msg is-${m.role}`}>
                  <div className="tab-builder-msg-role">{m.role === 'user' ? '你' : 'Gemini'}</div>
                  <div className="tab-builder-msg-text">{m.content}</div>
                </div>
              ))}
              {discussing && (
                <div className="tab-builder-msg is-assistant">
                  <div className="tab-builder-msg-role">Gemini</div>
                  <div className="tab-builder-msg-text">正在思考與繪製即時預覽中...</div>
                </div>
              )}
            </div>

            <div className="tab-builder-input-area">
              <textarea
                className="ui-input"
                rows={2}
                placeholder={
                  plan
                    ? '輸入修改意見微調 Plan 與預覽（Enter 送出，Shift+Enter 換行）'
                    : '描述你想打造的分頁功能與介面...'
                }
                value={input}
                onChange={(e) => setInput(e.target.value)}
                onKeyDown={(e) => {
                  if (isPlainEnter(e)) {
                    e.preventDefault();
                    void sendDiscuss();
                  }
                }}
              />
              <div className="tab-builder-input-actions">
                <button
                  type="button"
                  className="btn-secondary btn-sm"
                  onClick={() => void sendDiscuss(undefined, true)}
                  disabled={discussing || executing}
                >
                  <IconPlus size={12} />
                  {plan ? '重新整理 Plan' : '立即建立 Plan 與預覽'}
                </button>
                <button
                  type="button"
                  className="btn-primary btn-sm"
                  onClick={() => void sendDiscuss()}
                  disabled={discussing || executing || !input.trim()}
                >
                  <IconSend size={12} />
                  送出
                </button>
              </div>
            </div>
          </div>

          {/* Right: Live Plan + Live Sandboxed Preview */}
          <div className="tab-builder-preview-col">
            {!plan ? (
              <div className="tab-builder-preview-empty">
                <IconSparkle size={26} />
                <h4>即時預覽畫布</h4>
                <p>在左側與 Gemini 討論需求並建立 Plan 後，這裡會即時渲染分頁草圖預覽，確認無誤後即可 0 秒加入上方分頁列。</p>
              </div>
            ) : (
              <>
                <div className="tab-builder-plan-card">
                  <div className="tab-builder-plan-row">
                    <label>
                      <span>分頁名稱</span>
                      <input
                        type="text"
                        className="ui-input sm"
                        value={plan.title}
                        onChange={(e) => {
                          setPlan({ ...plan, title: e.target.value });
                          setStage(3);
                        }}
                      />
                    </label>
                    <label>
                      <span>簡介</span>
                      <input
                        type="text"
                        className="ui-input sm"
                        value={plan.description}
                        onChange={(e) => {
                          setPlan({ ...plan, description: e.target.value });
                          setStage(3);
                        }}
                      />
                    </label>
                  </div>
                  <div className="tab-builder-backup-opt">
                    <label className="gl-checkbox-label">
                      <input
                        type="checkbox"
                        checked={plan.backupToGdrive ?? true}
                        onChange={(e) => {
                          setPlan({ ...plan, backupToGdrive: e.target.checked });
                          setStage(3);
                        }}
                      />
                      <span>
                        <strong>是否需要 Google Drive 備份</strong>（勾選後將納入{' '}
                        <code>nina-sui/schema/custom_tabs/</code> 隨右上角 Drive 按鈕同步）
                      </span>
                    </label>
                    {!googleSignedIn && (plan.backupToGdrive ?? true) && (
                      <span className="tab-builder-backup-hint">
                        🔒 尚未登入 Google 帳號，登入後即會自動納入雲端備份
                      </span>
                    )}
                  </div>
                  {plan.features.length > 0 && (
                    <div className="tab-builder-plan-features">
                      {plan.features.map((f, i) => (
                        <span key={i} className="tab-builder-feature-chip">
                          ✓ {f}
                        </span>
                      ))}
                    </div>
                  )}
                </div>

                <div className="tab-builder-iframe-wrap">
                  <div className="tab-builder-iframe-bar">
                    <span>即時渲染預覽（Sandbox）</span>
                  </div>
                  <iframe
                    title="分頁即時預覽"
                    className="tab-builder-iframe"
                    sandbox="allow-scripts allow-forms"
                    srcDoc={plan.previewHtml}
                  />
                </div>

                <div className="tab-builder-exec-bar">
                  <button
                    type="button"
                    className="btn-primary"
                    onClick={handleExecutePlan}
                    disabled={executing || discussing || !plan.title.trim()}
                  >
                    <IconCheck size={14} />
                    {executing ? '正在生成並 0 秒掛載分頁...' : '確認執行並立即渲染分頁'}
                  </button>
                </div>
              </>
            )}
          </div>
        </div>
      </div>
    </div>
  );
};
