import React, { useEffect, useRef, useState } from 'react';
import { isPlainEnter } from '../../utils/ime';
import { ensureFinalMrSubtask, MANDATORY_FINAL_MR_SUBTASK } from '../../utils/jiraSort';
import type {
  ExecuteJiraPlanResponse,
  GeminiModelOption,
  GeminiModelsListResponse,
  GitLabWikiSelectedProject,
  GitLabWikiStatusResponse,
  GrillMessage,
  JiraGeminiDiscussResponse,
  JiraImplementationPlan,
  JiraIssueDetail,
  JiraIssueSummary,
  JiraPlanAction,
  JiraPlanSubtask,
  JiraProjectCreateMeta,
} from '../../types/companion';
import {
  AiHistoryBar,
  FlatFourStepStepper,
  saveAiHistorySession,
  type AiHistorySession,
} from '../../shared/AiHistoryBar';
import {
  IconCheck,
  IconPlus,
  IconSparkle,
  IconTrash,
  IconX,
} from '../../shared/Icons';

const DEFAULT_FINISH_ETA = '2030-01-01';

interface JiraGeminiModalProps {
  open: boolean;
  existingProjectKeys: string[];
  existingIssues: JiraIssueSummary[];
  selectedIssueDetail: JiraIssueDetail | null;
  jiraConfigured: boolean;
  onClose: () => void;
  onPlanExecuted: (resp: ExecuteJiraPlanResponse) => void;
  onNotify: (msg: string, isError?: boolean) => void;
}

interface EditablePlanAction extends JiraPlanAction {
  localId: string;
  selected: boolean;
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

function getLocalTodayKey(): string {
  const d = new Date();
  const p = (n: number) => String(n).padStart(2, '0');
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}`;
}

function makeLocalId(prefix: string): string {
  return `${prefix}-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 6)}`;
}

function mapPriorityToAllowed(raw: string | null | undefined, allowed: string[]): string {
  const clean = (raw || '').trim();
  if (allowed.length === 0) return clean || 'P3';
  const exact = allowed.find((p) => p.toLowerCase() === clean.toLowerCase());
  if (exact) return exact;
  const hasP = allowed.some((p) => p.toUpperCase() === 'P1' || p.toUpperCase() === 'P3');
  if (hasP) {
    const low = clean.toLowerCase();
    const mapped =
      low === 'highest' || low === 'critical' || low === 'urgent'
        ? 'P1'
        : low === 'high'
          ? 'P2'
          : low === 'low' || low === 'lowest'
            ? 'P5'
            : 'P3';
    return allowed.find((p) => p.toUpperCase() === mapped) || allowed[0];
  }
  return allowed[0];
}

export const JiraGeminiModal: React.FC<JiraGeminiModalProps> = ({
  open,
  existingProjectKeys,
  existingIssues,
  selectedIssueDetail,
  jiraConfigured,
  onClose,
  onPlanExecuted,
  onNotify,
}) => {
  const [messages, setMessages] = useState<GrillMessage[]>([]);
  const [input, setInput] = useState('');
  const [loading, setLoading] = useState(false);
  const [executing, setExecuting] = useState(false);
  const [mode, setMode] = useState<string>('google_oauth_gemini');
  const [modelName, setModelName] = useState<string>('Google Gemini');
  const [geminiModels, setGeminiModels] = useState<GeminiModelOption[]>([]);
  const [selectedModel, setSelectedModel] = useState<string>('');
  const [warning, setWarning] = useState<string | null>(null);
  const [conversationId, setConversationId] = useState<string | null>(null);
  const [projectMeta, setProjectMeta] = useState<JiraProjectCreateMeta | null>(null);

  // GitLab Wiki-Doc Projects context selector
  const [gitlabWikiProjects, setGitlabWikiProjects] = useState<GitLabWikiSelectedProject[]>([]);
  const [selectedGitlabIds, setSelectedGitlabIds] = useState<number[]>([]);
  const [planSubDrag, setPlanSubDrag] = useState<{ actionId: string; idx: number } | null>(null);

  // Implementation Plan Artifact state
  const [planTitle, setPlanTitle] = useState('');
  const [planSummary, setPlanSummary] = useState('');
  const [planActions, setPlanActions] = useState<EditablePlanAction[]>([]);
  const [newSubInputs, setNewSubInputs] = useState<Record<string, string>>({});
  const [execResult, setExecResult] = useState<ExecuteJiraPlanResponse | null>(null);
  const [historySessionId, setHistorySessionId] = useState<string | null>(null);
  const [historyRefresh, setHistoryRefresh] = useState(0);

  const abortRef = useRef<AbortController | null>(null);
  const chatEndRef = useRef<HTMLDivElement | null>(null);
  const composerRef = useRef<HTMLTextAreaElement | null>(null);

  const defaultProj = existingProjectKeys[0] || 'IEINBUIS';
  const priorityOptions =
    projectMeta && projectMeta.allowedPriorities.length > 0
      ? projectMeta.allowedPriorities
      : ['P1', 'P2', 'P3', 'P4', 'P5'];
  const issueTypeOptions =
    projectMeta && projectMeta.issueTypes.length > 0
      ? projectMeta.issueTypes
      : ['Task', 'Bug'];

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
    setPlanTitle('');
    setPlanSummary('');
    setPlanActions([]);
    setNewSubInputs({});
    setExecResult(null);
    setWarning(null);
    setConversationId(null);
    setMode('google_oauth_gemini');
    setModelName('Google Gemini');

    const ctxLine = selectedIssueDetail
      ? `\n\n目前選中卡片：**${selectedIssueDetail.issue.key}** · ${selectedIssueDetail.issue.summary}`
      : '';

    setMessages([
      {
        role: 'gemini',
        content: `已連線 Google Gemini（Jira 專案 ${defaultProj} × GitLab Wiki-Doc）。\n請先輸入需求與我多輪討論釐清（每張卡最後一步必含「${MANDATORY_FINAL_MR_SUBTASK}」，Finish ETA 預設 ${DEFAULT_FINISH_ETA}），確認方向後再點右側「產生 Implementation Plan」。${ctxLine}`,
        timestamp: new Date().toISOString(),
      },
    ]);

    fetch('/api/wiki/gitlab/status')
      .then((r) => (r.ok ? r.json() : null))
      .then((st: GitLabWikiStatusResponse | null) => {
        const list = st?.selectedProjects ?? [];
        setGitlabWikiProjects(list);
        if (list.length === 1) {
          setSelectedGitlabIds([list[0].id]);
        }
      })
      .catch(() => {
        // best-effort GitLab wiki load
      });

    if (jiraConfigured) {
      fetch(`/api/jira/meta?project=${encodeURIComponent(defaultProj)}`)
        .then((r) => (r.ok ? r.json() : null))
        .then((data: JiraProjectCreateMeta | null) => {
          if (data) setProjectMeta(data);
        })
        .catch(() => {
          // best-effort metadata probe
        });
    }
    setTimeout(() => composerRef.current?.focus(), 60);
  }, [open, defaultProj, selectedIssueDetail, jiraConfigured]);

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
  const hasPlan = planActions.length > 0;
  const selectedActionCount = planActions.filter((a) => a.selected).length;

  const currentStageIndex = execResult
    ? 4
    : executing
      ? 4
      : hasPlan
        ? 3
        : userTurns > 0
          ? 2
          : 1;

  const buildCurrentPlanPayload = (): JiraImplementationPlan | null => {
    if (planActions.length === 0) return null;
    return {
      title: planTitle || 'Jira Implementation Plan',
      summary: planSummary,
      actions: planActions.map(({ localId: _id, selected: _sel, ...rest }) => rest),
    };
  };

  const applyPlanFromResponse = (plan: JiraImplementationPlan) => {
    setPlanTitle(plan.title || 'Jira Implementation Plan');
    setPlanSummary(plan.summary || '');
    setPlanActions(
      (plan.actions ?? []).map((act) => {
        const isUpdate = act.kind === 'update_issue';
        const resolvedIssueType = issueTypeOptions.includes(act.issueType || '')
          ? act.issueType
          : issueTypeOptions[0] || 'Task';
        return {
          ...act,
          issueType: isUpdate ? act.issueType : resolvedIssueType,
          priority: isUpdate
            ? act.priority ?? null
            : mapPriorityToAllowed(act.priority, priorityOptions),
          finishEta: isUpdate
            ? act.finishEta ?? null
            : act.finishEta?.trim() || projectMeta?.defaultFinishEta || DEFAULT_FINISH_ETA,
          subtasks: ensureFinalMrSubtask(
            (act.subtasks ?? []).map((s) => ({
              title: s.title,
              done: Boolean(s.done),
            }))
          ),
          localId: makeLocalId('act'),
          selected: true,
        };
      })
    );
    setExecResult(null);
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
    if (s.planJson && typeof s.planJson === 'object' && 'actions' in (s.planJson as Record<string, unknown>)) {
      applyPlanFromResponse(s.planJson as JiraImplementationPlan);
    } else {
      setPlanActions([]);
      setPlanTitle('');
      setPlanSummary('');
    }
    setExecResult(null);
  };

  const handleResetNewSession = () => {
    abortRef.current?.abort();
    setHistorySessionId(null);
    setInput('');
    setPlanTitle('');
    setPlanSummary('');
    setPlanActions([]);
    setExecResult(null);
    setMessages([
      {
        role: 'gemini',
        content: `已連線 Google Gemini（Jira 專案 ${defaultProj} × GitLab Wiki-Doc）。\n請輸入需求並點「產生 Plan」（自動套用 Jira 模板＋您的文字），可反覆點「重新整理 Plan」微調，最後點「確認並執行 Plan」。`,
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
      const res = await fetch('/api/jira/gemini-discuss', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        signal: ac.signal,
        body: JSON.stringify({
          messages: nextMessages,
          existingProjectKeys,
          existingIssues,
          selectedIssueDetail: selectedIssueDetail ?? null,
          selectedGitlabProjectIds: selectedGitlabIds,
          currentPlan: buildCurrentPlanPayload(),
          forcePlan,
          conversationId,
          model: selectedModel || undefined,
        }),
      });
      if (!res.ok) throw new Error(await readErr(res, `HTTP ${res.status}`));
      const data: JiraGeminiDiscussResponse = await res.json();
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
      if (data.plan && data.plan.actions && data.plan.actions.length > 0) {
        applyPlanFromResponse(data.plan);
      }
      const firstUser = updatedMsgs.find((m) => m.role === 'user')?.content || 'Jira Plan 對話';
      const saved = await saveAiHistorySession('jira', {
        id: historySessionId,
        title: data.plan?.title || firstUser.slice(0, 60),
        model: data.model || selectedModel,
        turns: updatedMsgs.map((m) => ({
          role: m.role,
          content: m.content,
          timestamp: m.timestamp,
        })),
        planJson: data.plan ?? buildCurrentPlanPayload(),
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
      ? '請根據上述對話與最新上下文，重新整理右側 Jira Implementation Plan（保留每張卡最後一步必含 MR Sub-task 與 Finish ETA）。'
      : selectedIssueDetail
        ? `請針對 ${selectedIssueDetail.issue.key} 規劃修改與 Sub-tasks 的 Implementation Plan。`
        : `請針對 ${defaultProj} 建立 Jira 卡片與 Sub-tasks 的 Implementation Plan。`;
    const userContent = trimmed || (userTurns > 0 ? fallbackTemplate : fallbackTemplate);
    const nextMsgs: GrillMessage[] =
      trimmed || userTurns === 0
        ? [
            ...messages,
            {
              role: 'user',
              content: userContent,
              timestamp: new Date().toISOString(),
            },
          ]
        : messages;
    if (nextMsgs !== messages) setMessages(nextMsgs);
    if (trimmed) setInput('');
    await callDiscuss(nextMsgs, true);
  };

  const updateAction = (localId: string, patch: Partial<EditablePlanAction>) => {
    setPlanActions((prev) => prev.map((a) => (a.localId === localId ? { ...a, ...patch } : a)));
  };

  const removeAction = (localId: string) => {
    setPlanActions((prev) => prev.filter((a) => a.localId !== localId));
  };

  const updateSubtask = (
    actionId: string,
    subIdx: number,
    patch: Partial<JiraPlanSubtask>
  ) => {
    setPlanActions((prev) =>
      prev.map((a) => {
        if (a.localId !== actionId) return a;
        return {
          ...a,
          subtasks: a.subtasks.map((s, idx) => (idx === subIdx ? { ...s, ...patch } : s)),
        };
      })
    );
  };

  const addSubtaskToAction = (actionId: string) => {
    const title = (newSubInputs[actionId] ?? '').trim();
    if (!title) return;
    setPlanActions((prev) =>
      prev.map((a) =>
        a.localId === actionId
          ? { ...a, subtasks: [...a.subtasks, { title, done: false }] }
          : a
      )
    );
    setNewSubInputs((prev) => ({ ...prev, [actionId]: '' }));
  };

  const removeSubtaskFromAction = (actionId: string, subIdx: number) => {
    setPlanActions((prev) =>
      prev.map((a) =>
        a.localId === actionId
          ? { ...a, subtasks: a.subtasks.filter((_, idx) => idx !== subIdx) }
          : a
      )
    );
  };

  const reorderSubtaskInAction = (actionId: string, fromIdx: number, toIdx: number) => {
    if (fromIdx === toIdx) return;
    setPlanActions((prev) =>
      prev.map((a) => {
        if (a.localId !== actionId) return a;
        if (fromIdx < 0 || toIdx < 0 || fromIdx >= a.subtasks.length || toIdx >= a.subtasks.length) {
          return a;
        }
        const next = [...a.subtasks];
        const [moved] = next.splice(fromIdx, 1);
        next.splice(toIdx, 0, moved);
        return { ...a, subtasks: next };
      })
    );
  };

  const toggleGitlabProjectId = (pid: number) => {
    setSelectedGitlabIds((prev) =>
      prev.includes(pid) ? prev.filter((id) => id !== pid) : [...prev, pid]
    );
  };

  const handleConfirmExecutePlan = async () => {
    const chosen = planActions.filter((a) => a.selected);
    if (chosen.length === 0) {
      onNotify('請至少勾選一項要執行的 Plan 操作', true);
      return;
    }
    if (!jiraConfigured) {
      onNotify('請先在 Jira 頁面的「連線設定」完成公司 Jira 認證設定', true);
      return;
    }
    for (const act of chosen) {
      if (act.kind === 'update_issue') {
        if (!act.issueKey?.trim()) {
          onNotify('「修改特定卡」動作必須指定 Jira 單號（例：IEINBUIS-1973）', true);
          return;
        }
      } else if (!act.summary?.trim()) {
        onNotify('「建立新卡」動作的卡片標題不可為空', true);
        return;
      }
    }

    setExecuting(true);
    try {
      const payloadPlan: JiraImplementationPlan = {
        title: planTitle || 'Jira Implementation Plan',
        summary: planSummary,
        actions: chosen.map(({ localId: _id, selected: _sel, ...rest }) => ({
          ...rest,
          projectKey: rest.projectKey?.trim().toUpperCase() || defaultProj,
          issueKey: rest.issueKey?.trim().toUpperCase() || null,
          finishEta:
            rest.kind === 'update_issue'
              ? rest.finishEta?.trim() || null
              : rest.finishEta?.trim() || DEFAULT_FINISH_ETA,
          subtasks: ensureFinalMrSubtask(
            rest.subtasks
              .map((s) => ({ title: s.title.trim(), done: Boolean(s.done) }))
              .filter((s) => s.title.length > 0)
          ),
        })),
      };

      const res = await fetch('/api/jira/plan/execute', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          plan: payloadPlan,
          syncDate: getLocalTodayKey(),
        }),
      });
      if (!res.ok) throw new Error(await readErr(res, `HTTP ${res.status}`));
      const result: ExecuteJiraPlanResponse = await res.json();
      setExecResult(result);
      onPlanExecuted(result);
    } catch (err) {
      onNotify(
        err instanceof Error ? `執行 Implementation Plan 失敗：${err.message}` : '執行失敗',
        true
      );
    } finally {
      setExecuting(false);
    }
  };

  const quickPrompts = selectedIssueDetail
    ? [
        `幫 ${selectedIssueDetail.issue.key} 拆解下一步 Sub-tasks 並產生 Plan`,
        `幫 ${selectedIssueDetail.issue.key} 補上今日驗證進度留言`,
        `建立一張新的 ${defaultProj} 測試修復卡片並關聯 ${selectedIssueDetail.issue.key}`,
      ]
    : [
        `幫我在 ${defaultProj} 建立一張新 Task 並拆出 3 個 Sub-tasks`,
        `幫我把這週要做的 2 項開發工作拆成兩張 Jira 卡片`,
        `協助檢視我目前進行中的卡片並規劃下一步 Sub-tasks`,
      ];

  return (
    <div
      className="jgm-backdrop"
      onClick={onClose}
      role="dialog"
      aria-modal="true"
      aria-label="詢問 Gemini（Jira Implementation Plan）"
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
                <h2>Jira × Gemini 工作台</h2>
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
                  scope="jira"
                  activeSessionId={historySessionId}
                  refreshTrigger={historyRefresh}
                  onSelectSession={handleLoadHistorySession}
                  onNewSession={handleResetNewSession}
                />
                {projectMeta && projectMeta.requiredDateFields.length > 0 && (
                  <span className="jgm-meta-chip" title="已自動偵測公司 Jira 必填欄位與優先級">
                    {projectMeta.projectKey} · {priorityOptions.join('/')} ·{' '}
                    {projectMeta.requiredDateFields.map((f) => f.name).join(', ')}
                  </span>
                )}
              </div>
            </div>
          </div>

          <FlatFourStepStepper currentStageIndex={currentStageIndex} finalLabel="執行" />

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
                {gitlabWikiProjects.length > 0 && (
                  <div className="jgm-gitlab-picker">
                    <span className="jgm-gitlab-picker-label">
                      關聯 GitLab 專案（已注入 Wiki-Doc 脈絡）：
                    </span>
                    <div className="jgm-gitlab-picker-chips">
                      {gitlabWikiProjects.map((gp) => {
                        const active = selectedGitlabIds.includes(gp.id);
                        return (
                          <button
                            key={gp.id}
                            type="button"
                            className={`jgm-gitlab-chip ${active ? 'active' : ''}`}
                            onClick={() => toggleGitlabProjectId(gp.id)}
                            title={gp.pathWithNamespace}
                          >
                            {active ? '✓ ' : '+ '}
                            {gp.name}
                          </button>
                        );
                      })}
                    </div>
                  </div>
                )}
                {warning && <div className="jgm-warning-bar">{warning}</div>}

                <div className="jgm-chat-list">
                  {messages.map((m, idx) => (
                    <div
                      key={`msg-${idx}`}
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
                          <span>正在思考與規劃 Jira Implementation Plan…</span>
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
                      ? '輸入修改意見後點「重新整理 Plan」（例：把 Finish ETA 改成 2026-12-31、補上測試 Sub-task）…'
                      : '輸入想建立或修改的 Jira 任務需求，按下「產生 Plan」（Enter 觸發 · Shift+Enter 換行）'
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
                      title="結合 Jira 模板與輸入文字，產生或重新整理 Implementation Plan"
                    >
                      <IconSparkle size={13} />
                      <span>{hasPlan ? '重新整理 Plan' : '產生 Plan'}</span>
                    </button>
                  </div>
                </div>
              </form>
            </div>
          </section>

          {/* Right Pane: Implementation Plan Artifact Panel */}
          {hasPlan && (
            <aside className="jgm-plan-pane" aria-label="Jira Implementation Plan">
              <div className="jgm-plan-pane-head">
                <div className="jgm-plan-pane-title">
                  <span className="jgm-artifact-pill">Implementation Plan</span>
                  <strong>{planTitle || 'Jira Implementation Plan'}</strong>
                  {planSummary && <p>{planSummary}</p>}
                </div>
                <button
                  type="button"
                  className="btn-secondary btn-sm"
                  onClick={() => {
                    setPlanActions((prev) => [
                      ...prev,
                      {
                        localId: makeLocalId('act'),
                        selected: true,
                        kind: 'create_issue',
                        projectKey: defaultProj,
                        issueType: issueTypeOptions[0] || 'Task',
                        summary: '',
                        description: '',
                        priority: mapPriorityToAllowed('P3', priorityOptions),
                        finishEta: projectMeta?.defaultFinishEta || DEFAULT_FINISH_ETA,
                        labels: [],
                        linkIssueKey: selectedIssueDetail?.issue.key ?? null,
                        subtasks: [{ title: '', done: false }],
                        reason: '手動新增計畫項目',
                      },
                    ]);
                  }}
                >
                  <IconPlus size={12} />
                  追加操作
                </button>
              </div>

              <div className="jgm-plan-scroll">
                {execResult && (
                  <div className="jgm-exec-card">
                    <div className="jgm-exec-card-head">
                      <strong>
                        執行結果：成功 {execResult.succeededCount} · 失敗 {execResult.failedCount}
                      </strong>
                      {execResult.syncedToCalendar && (
                        <span className="jira-subtask-badge done">已同步今日工作清單</span>
                      )}
                    </div>
                    <div className="jgm-exec-results">
                      {execResult.results.map((r, i) => (
                        <div
                          key={`res-${i}`}
                          className={`jgm-exec-row ${r.ok ? 'is-ok' : 'is-err'}`}
                        >
                          <strong>{r.ok ? '✓' : '✕'}</strong>
                          <span>{r.message}</span>
                        </div>
                      ))}
                    </div>
                  </div>
                )}

                <div className="jgm-draft-cards">
                  {planActions.map((act, idx) => {
                    const isUpdate = act.kind === 'update_issue';
                    const activePrioList =
                      act.priority && !priorityOptions.includes(act.priority)
                        ? [act.priority, ...priorityOptions]
                        : priorityOptions;
                    const activeTypeList =
                      act.issueType && !issueTypeOptions.includes(act.issueType)
                        ? [act.issueType, ...issueTypeOptions]
                        : issueTypeOptions;

                    return (
                      <div
                        key={act.localId}
                        className={`jgm-draft-item ${act.selected ? '' : 'is-unchecked'}`}
                      >
                        <div className="jgm-draft-item-head">
                          <label className="jgm-check-label">
                            <input
                              type="checkbox"
                              checked={act.selected}
                              onChange={(e) =>
                                updateAction(act.localId, { selected: e.target.checked })
                              }
                            />
                            <span
                              className={`jgm-kind-badge ${isUpdate ? 'is-update' : 'is-create'}`}
                            >
                              {isUpdate ? '修改特定卡' : '建立新卡'}
                            </span>
                            <span className="mono">
                              #{idx + 1}
                              {isUpdate && act.issueKey ? ` · ${act.issueKey}` : ''}
                            </span>
                          </label>

                          <div className="jgm-draft-item-tools">
                            <select
                              className="ui-input sm"
                              value={isUpdate ? 'update_issue' : 'create_issue'}
                              onChange={(e) =>
                                updateAction(act.localId, {
                                  kind: e.target.value,
                                  finishEta:
                                    e.target.value === 'create_issue'
                                      ? act.finishEta || DEFAULT_FINISH_ETA
                                      : act.finishEta ?? null,
                                })
                              }
                            >
                              <option value="create_issue">建立新卡</option>
                              <option value="update_issue">修改特定卡</option>
                            </select>
                            <button
                              type="button"
                              className="btn-icon sm"
                              onClick={() => removeAction(act.localId)}
                              title="從 Plan 移除此項"
                            >
                              <IconTrash size={12} />
                            </button>
                          </div>
                        </div>

                        {act.reason && <div className="jgm-draft-reason">{act.reason}</div>}

                        {isUpdate ? (
                          <div className="jgm-grid-3">
                            <div className="jgm-field">
                              <label>目標 Jira 單號</label>
                              <input
                                type="text"
                                className="ui-input sm mono"
                                placeholder="例：IEINBUIS-1973"
                                value={act.issueKey ?? ''}
                                onChange={(e) =>
                                  updateAction(act.localId, { issueKey: e.target.value })
                                }
                              />
                            </div>
                            <div className="jgm-field">
                              <label>描述更新方式</label>
                              <select
                                className="ui-input sm"
                                value={act.descriptionMode || 'keep'}
                                onChange={(e) =>
                                  updateAction(act.localId, { descriptionMode: e.target.value })
                                }
                              >
                                <option value="keep">保留原描述</option>
                                <option value="append">附加至後方</option>
                                <option value="replace">覆寫原描述</option>
                              </select>
                            </div>
                            <div className="jgm-field">
                              <label>狀態切換（選填）</label>
                              <input
                                type="text"
                                className="ui-input sm"
                                placeholder="In Progress / Done"
                                value={act.transitionStatus ?? ''}
                                onChange={(e) =>
                                  updateAction(act.localId, {
                                    transitionStatus: e.target.value || null,
                                  })
                                }
                              />
                            </div>
                          </div>
                        ) : (
                          <div className="jgm-grid-4">
                            <div className="jgm-field">
                              <label>Project</label>
                              <input
                                type="text"
                                className="ui-input sm mono"
                                value={act.projectKey ?? defaultProj}
                                onChange={(e) =>
                                  updateAction(act.localId, { projectKey: e.target.value })
                                }
                              />
                            </div>
                            <div className="jgm-field">
                              <label>類型</label>
                              <select
                                className="ui-input sm"
                                value={act.issueType || activeTypeList[0] || 'Task'}
                                onChange={(e) =>
                                  updateAction(act.localId, { issueType: e.target.value })
                                }
                              >
                                {activeTypeList.map((t) => (
                                  <option key={t} value={t}>
                                    {t}
                                  </option>
                                ))}
                              </select>
                            </div>
                            <div className="jgm-field">
                              <label>優先級</label>
                              <select
                                className="ui-input sm"
                                value={act.priority || activePrioList[0] || 'P3'}
                                onChange={(e) =>
                                  updateAction(act.localId, { priority: e.target.value })
                                }
                              >
                                {activePrioList.map((p) => (
                                  <option key={p} value={p}>
                                    {p}
                                  </option>
                                ))}
                              </select>
                            </div>
                            <div className="jgm-field">
                              <label>Finish ETA *</label>
                              <input
                                type="date"
                                className="ui-input sm mono"
                                value={act.finishEta || DEFAULT_FINISH_ETA}
                                onChange={(e) =>
                                  updateAction(act.localId, {
                                    finishEta: e.target.value || DEFAULT_FINISH_ETA,
                                  })
                                }
                              />
                            </div>
                          </div>
                        )}

                        <div className="jgm-field">
                          <label>
                            {isUpdate ? '新標題（留空則維持原標題）' : '卡片標題 (Summary)'}
                          </label>
                          <input
                            type="text"
                            className="ui-input sm"
                            placeholder="輸入卡片標題"
                            value={act.summary ?? ''}
                            onChange={(e) =>
                              updateAction(act.localId, { summary: e.target.value })
                            }
                          />
                        </div>

                        {!isUpdate && (
                          <div className="jgm-field">
                            <label>關聯單號（選填）</label>
                            <input
                              type="text"
                              className="ui-input sm mono"
                              placeholder="例：IEINBUIS-1171"
                              value={act.linkIssueKey ?? ''}
                              onChange={(e) =>
                                updateAction(act.localId, {
                                  linkIssueKey: e.target.value.trim() || null,
                                })
                              }
                            />
                          </div>
                        )}

                        {(!isUpdate ||
                          (act.descriptionMode && act.descriptionMode !== 'keep')) && (
                          <div className="jgm-field">
                            <label>描述內容 (Description)</label>
                            <textarea
                              className="jgm-textarea-field"
                              rows={3}
                              value={act.description ?? ''}
                              onChange={(e) =>
                                updateAction(act.localId, { description: e.target.value })
                              }
                            />
                          </div>
                        )}

                        {isUpdate && (
                          <div className="jgm-field">
                            <label>補充留言（選填）</label>
                            <input
                              type="text"
                              className="ui-input sm"
                              placeholder="若需順便在卡片留下進度留言請輸入"
                              value={act.comment ?? ''}
                              onChange={(e) =>
                                updateAction(act.localId, { comment: e.target.value || null })
                              }
                            />
                          </div>
                        )}

                        {/* Sub-tasks */}
                        <div className="jgm-plan-subtasks">
                          <div className="jgm-plan-subtasks-head">
                            <span>Sub-tasks</span>
                            <span className="mono">{act.subtasks.length} 項</span>
                          </div>
                          {act.subtasks.map((sub, sIdx) => (
                            <div
                              key={`${act.localId}-s-${sIdx}`}
                              className="jgm-plan-sub-row"
                              onDragOver={(e) => {
                                if (planSubDrag?.actionId !== act.localId) return;
                                e.preventDefault();
                              }}
                              onDrop={(e) => {
                                e.preventDefault();
                                if (planSubDrag && planSubDrag.actionId === act.localId) {
                                  reorderSubtaskInAction(act.localId, planSubDrag.idx, sIdx);
                                }
                                setPlanSubDrag(null);
                              }}
                            >
                              <span
                                className="jira-subtask-drag-handle"
                                draggable
                                title="拖曳調整順序"
                                onDragStart={(e) => {
                                  setPlanSubDrag({ actionId: act.localId, idx: sIdx });
                                  e.dataTransfer.effectAllowed = 'move';
                                }}
                                onDragEnd={() => setPlanSubDrag(null)}
                              >
                                ⠿
                              </span>
                              <input
                                type="checkbox"
                                checked={sub.done}
                                onChange={(e) =>
                                  updateSubtask(act.localId, sIdx, { done: e.target.checked })
                                }
                              />
                              <span
                                className={`jira-subtask-badge ${sub.done ? 'done' : 'doing'}`}
                              >
                                {sub.done ? '[已完成]' : '[進行中]'}
                              </span>
                              <input
                                type="text"
                                className="ui-input sm"
                                style={{ flex: 1 }}
                                value={sub.title}
                                placeholder="輸入子任務內容"
                                onChange={(e) =>
                                  updateSubtask(act.localId, sIdx, { title: e.target.value })
                                }
                              />
                              <button
                                type="button"
                                className="btn-icon sm"
                                onClick={() => removeSubtaskFromAction(act.localId, sIdx)}
                                aria-label="移除子任務"
                              >
                                <IconTrash size={11} />
                              </button>
                            </div>
                          ))}
                          <div className="jgm-plan-sub-add">
                            <input
                              type="text"
                              className="ui-input sm"
                              placeholder="新增 Sub-task（Enter 加入）"
                              value={newSubInputs[act.localId] ?? ''}
                              onChange={(e) =>
                                setNewSubInputs((prev) => ({
                                  ...prev,
                                  [act.localId]: e.target.value,
                                }))
                              }
                              onKeyDown={(e) => {
                                if (isPlainEnter(e)) {
                                  e.preventDefault();
                                  addSubtaskToAction(act.localId);
                                }
                              }}
                            />
                            <button
                              type="button"
                              className="btn-secondary btn-sm"
                              onClick={() => addSubtaskToAction(act.localId)}
                              disabled={!(newSubInputs[act.localId] ?? '').trim()}
                            >
                              <IconPlus size={11} />
                              加入
                            </button>
                          </div>
                        </div>
                      </div>
                    );
                  })}
                </div>
              </div>

              <div className="jgm-plan-pane-foot">
                <span className="jgm-foot-note">
                  已勾選 {selectedActionCount} / {planActions.length} 項 · 執行後同步工作清單
                </span>
                <button
                  type="button"
                  className="btn-primary btn-sm"
                  onClick={handleConfirmExecutePlan}
                  disabled={executing || selectedActionCount === 0}
                >
                  <IconCheck size={13} />
                  {executing
                    ? '正在執行 Plan…'
                    : `確認並執行 Plan（${selectedActionCount}）`}
                </button>
              </div>
            </aside>
          )}
        </div>
      </div>
    </div>
  );
};
