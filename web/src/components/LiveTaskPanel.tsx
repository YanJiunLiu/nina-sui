import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import type {
  LiveCaptureSnapshot,
  LiveCurrentTask,
  LiveEventKind,
  LiveTaskEvent,
  LiveTaskStatus,
  LiveTaskStep,
  RemoteNodeView,
} from '../types/companion';
import { formatClockTime, getFileTypeMeta } from '../utils/markdown';
import {
  FileTypeIcon,
  IconActivity,
  IconAlert,
  IconCheck,
  IconChevronDown,
  IconChevronRight,
  IconClock,
  IconCopy,
  IconPin,
  IconPlay,
  IconRefresh,
  IconSparkle,
  IconX,
} from './Icons';

interface LiveTaskPanelProps {
  open: boolean;
  pinned: boolean;
  onClose: () => void;
  onTogglePin: () => void;
  onOpenArtifact: (path: string) => void;
  onLiveSnapshotChange?: (snapshot: LiveCaptureSnapshot | null) => void;
  onArtifactsUpdated?: () => void;
}

type EventFilter = 'all' | 'tool_call' | 'artifact' | 'error';
type TaskScope = 'running' | 'all';

function getStatusLabel(status: LiveTaskStatus | undefined): string {
  switch (status) {
    case 'running':
      return '執行中';
    case 'done':
      return '已完成';
    case 'error':
      return '異常';
    default:
      return '待機中';
  }
}

function getSourceText(source: string): string {
  switch (source) {
    case 'brain_watcher+hooks':
      return '即時監聽 + Hooks';
    case 'brain_watcher':
      return 'Brain 監聽';
    case 'hooks':
      return 'Hooks 推送';
    case 'demo':
      return '多任務模擬';
    default:
      return '未連線';
  }
}

function getEventKindLabel(kind: LiveEventKind): string {
  switch (kind) {
    case 'user_input':
      return '指令';
    case 'thinking':
      return '思考';
    case 'tool_call':
      return '工具';
    case 'hook':
      return 'Hook';
    case 'artifact':
      return '產出';
    case 'error':
      return '錯誤';
    case 'stop':
      return '結束';
    default:
      return '事件';
  }
}

function formatDurationMs(ms: number | null | undefined): string | null {
  if (ms === null || ms === undefined || ms < 0) return null;
  if (ms < 1000) return `${ms}ms`;
  const secs = ms / 1000;
  if (secs < 60) return `${secs.toFixed(secs < 10 ? 1 : 0)}s`;
  const m = Math.floor(secs / 60);
  const s = Math.floor(secs % 60);
  return `${m}m ${s}s`;
}

function matchesEventFilter(evt: LiveTaskEvent, filter: EventFilter): boolean {
  if (filter === 'all') return true;
  if (filter === 'artifact') return evt.kind === 'artifact' || !!evt.artifactPath;
  if (filter === 'error') return evt.kind === 'error' || evt.status === 'error';
  return evt.kind === 'tool_call' || evt.kind === 'hook';
}

function shortIdOf(convId: string): string {
  return (convId.split('-')[0] || convId).slice(0, 8);
}

export const LiveTaskPanel: React.FC<LiveTaskPanelProps> = ({
  open,
  pinned,
  onClose,
  onTogglePin,
  onOpenArtifact,
  onLiveSnapshotChange,
  onArtifactsUpdated,
}) => {
  const [snapshot, setSnapshot] = useState<LiveCaptureSnapshot | null>(null);
  const [sseConnected, setSseConnected] = useState(false);
  const [triggeringDemo, setTriggeringDemo] = useState(false);
  const [taskScope, setTaskScope] = useState<TaskScope>('all');
  const [eventFilter, setEventFilter] = useState<EventFilter>('all');
  const [expandAllSteps, setExpandAllSteps] = useState(false);
  const [taskExpandOverride, setTaskExpandOverride] = useState<Record<string, boolean>>({});
  const [stepToggleOverride, setStepToggleOverride] = useState<Record<string, boolean>>({});
  const [nowTick, setNowTick] = useState<number>(() => Date.now());
  const [copiedCmd, setCopiedCmd] = useState(false);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [remoteNodes, setRemoteNodes] = useState<RemoteNodeView[]>([]);
  const [nodeFilter, setNodeFilter] = useState<'all' | 'local' | string>('all');

  const lastArtifactKeyRef = useRef<string>('');

  const applySnapshot = useCallback(
    (data: LiveCaptureSnapshot) => {
      setSnapshot(data);
      setErrorMsg(null);
      onLiveSnapshotChange?.(data);

      const allTasks = data.tasks?.length
        ? data.tasks
        : data.currentTask
          ? [data.currentTask]
          : [];
      const artKey = allTasks
        .flatMap((t) => t.capturedArtifacts ?? [])
        .map((a) => `${a.path}:${a.modifiedAt}`)
        .join('|');
      if (artKey && artKey !== lastArtifactKeyRef.current) {
        const hadPrev = lastArtifactKeyRef.current !== '';
        lastArtifactKeyRef.current = artKey;
        if (hadPrev) onArtifactsUpdated?.();
      }
    },
    [onLiveSnapshotChange, onArtifactsUpdated]
  );

  const fetchRemoteNodes = useCallback(async () => {
    try {
      const res = await fetch('/api/live/nodes');
      if (res.ok) {
        setRemoteNodes(await res.json());
      }
    } catch {
      // non-fatal
    }
  }, []);

  const fetchLiveState = useCallback(async () => {
    try {
      const res = await fetch('/api/live/state');
      if (!res.ok) throw new Error(`HTTP ${res.status}`);
      const data: LiveCaptureSnapshot = await res.json();
      applySnapshot(data);
      void fetchRemoteNodes();
    } catch (err) {
      setErrorMsg(err instanceof Error ? err.message : '無法連線至即時狀態端點');
    }
  }, [applySnapshot, fetchRemoteNodes]);

  useEffect(() => {
    if (!open) return;
    void fetchRemoteNodes();
    const id = window.setInterval(() => void fetchRemoteNodes(), 5000);
    return () => window.clearInterval(id);
  }, [open, fetchRemoteNodes]);

  useEffect(() => {
    fetchLiveState();

    let es: EventSource | null = null;
    let pollTimer: number | null = null;
    let closed = false;

    const startPoll = () => {
      if (pollTimer !== null || closed) return;
      pollTimer = window.setInterval(() => fetchLiveState(), 3500);
    };
    const stopPoll = () => {
      if (pollTimer !== null) {
        window.clearInterval(pollTimer);
        pollTimer = null;
      }
    };

    try {
      es = new EventSource('/api/live/stream');
      es.onopen = () => {
        setSseConnected(true);
        stopPoll();
      };
      es.onmessage = (evt) => {
        try {
          const parsed: LiveCaptureSnapshot = JSON.parse(evt.data);
          applySnapshot(parsed);
        } catch {
          // ignore heartbeat
        }
      };
      es.onerror = () => {
        setSseConnected(false);
        startPoll();
      };
    } catch {
      startPoll();
    }

    return () => {
      closed = true;
      stopPoll();
      if (es) es.close();
    };
  }, [applySnapshot, fetchLiveState]);

  const allTasks = useMemo<LiveCurrentTask[]>(() => {
    if (snapshot?.tasks && snapshot.tasks.length > 0) return snapshot.tasks;
    if (snapshot?.currentTask) return [snapshot.currentTask];
    return [];
  }, [snapshot]);

  const runningTasks = useMemo(
    () => allTasks.filter((t) => t.status === 'running'),
    [allTasks]
  );

  // Tick every second while ANY task is running so live elapsed timers update smoothly
  useEffect(() => {
    if (!open || runningTasks.length === 0) return;
    const id = window.setInterval(() => setNowTick(Date.now()), 1000);
    return () => window.clearInterval(id);
  }, [open, runningTasks.length]);

  useEffect(() => {
    if (!open || pinned) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') onClose();
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [open, pinned, onClose]);

  const handleTriggerDemo = async () => {
    setTriggeringDemo(true);
    try {
      const res = await fetch('/api/live/demo', { method: 'POST' });
      if (!res.ok) throw new Error(`HTTP ${res.status}`);
      const data: LiveCaptureSnapshot = await res.json();
      setTaskScope('running');
      setTaskExpandOverride({});
      setStepToggleOverride({});
      applySnapshot(data);
    } catch (err) {
      setErrorMsg(err instanceof Error ? err.message : '無法啟動多任務展示模式');
    } finally {
      setTriggeringDemo(false);
    }
  };

  const handleCopyCmd = () => {
    navigator.clipboard?.writeText('nina-sui hooks install').catch(() => {});
    setCopiedCmd(true);
    window.setTimeout(() => setCopiedCmd(false), 1600);
  };

  if (!open) return null;

  const visibleTasks =
    taskScope === 'running' && runningTasks.length > 0 ? runningTasks : allTasks;
  const headerStatus: LiveTaskStatus =
    runningTasks.length > 0
      ? 'running'
      : (allTasks[0]?.status ?? 'idle');

  const isTaskCardExpanded = (task: LiveCurrentTask, idx: number): boolean => {
    if (task.conversationId in taskExpandOverride) {
      return taskExpandOverride[task.conversationId];
    }
    // 所有執行中的任務預設全部展開並行顯示；無執行中任務時展開最新 1 筆
    if (task.status === 'running') return true;
    return runningTasks.length === 0 && idx === 0;
  };

  const toggleTaskCard = (convId: string, currentlyOpen: boolean) => {
    setTaskExpandOverride((prev) => ({ ...prev, [convId]: !currentlyOpen }));
  };

  const isStepExpanded = (
    taskId: string,
    step: LiveTaskStep,
    filteredStepEvents: LiveTaskEvent[]
  ): boolean => {
    const key = `${taskId}:${step.id}`;
    if (expandAllSteps) return true;
    if (eventFilter !== 'all') return filteredStepEvents.length > 0;
    if (key in stepToggleOverride) return stepToggleOverride[key];
    return step.status === 'in_progress' || step.status === 'failed';
  };

  const toggleStep = (taskId: string, stepId: string, currentlyOpen: boolean) => {
    const key = `${taskId}:${stepId}`;
    setStepToggleOverride((prev) => ({ ...prev, [key]: !currentlyOpen }));
  };

  const computeLiveDurationLabel = (step: LiveTaskStep): string | null => {
    if (step.status === 'in_progress' && step.startedAt) {
      const startMs = Date.parse(step.startedAt);
      if (!Number.isNaN(startMs)) {
        return formatDurationMs(Math.max(0, nowTick - startMs));
      }
    }
    return formatDurationMs(step.durationMs);
  };

  return (
    <>
      {!pinned && <div className="live-drawer-backdrop" onClick={onClose} />}
      <aside
        className={`live-drawer ${pinned ? 'pinned' : 'overlay'}`}
        aria-label="Antigravity 即時動態"
      >
        <div className="live-head">
          <div className="live-head-row">
            <div className="live-head-title">
              <span className={`status-dot ${headerStatus}`} />
              <span>Antigravity 即時動態</span>
              {runningTasks.length > 0 && (
                <span className="live-running-badge">
                  {runningTasks.length} 執行中
                </span>
              )}
            </div>
            <div className="live-head-actions">
              <button
                type="button"
                className="btn-icon sm"
                onClick={fetchLiveState}
                title="重新整理多任務狀態"
              >
                <IconRefresh size={14} />
              </button>
              <button
                type="button"
                className={`btn-icon sm ${pinned ? 'active' : ''}`}
                onClick={onTogglePin}
                title={pinned ? '取消釘選（改為滑出抽屜）' : '釘選於右側並排顯示'}
              >
                <IconPin size={14} />
              </button>
              <button
                type="button"
                className="btn-icon sm"
                onClick={onClose}
                title="收合動態面板"
              >
                <IconX size={15} />
              </button>
            </div>
          </div>

          <div className="live-sub-row">
            <span className="live-model-pill">
              <IconSparkle size={12} />
              {runningTasks.length > 1
                ? `${runningTasks.length} 個並行工作階段`
                : allTasks[0]?.model || 'Gemini · Antigravity'}
            </span>
            <span>
              {sseConnected ? 'SSE 即時' : '輪詢'} ·{' '}
              {getSourceText(snapshot?.source || 'disconnected')}
            </span>
          </div>

          {/* Multi-Node Filter Bar (Local + Remote Server HeartBeat Nodes) */}
          {remoteNodes.length > 0 && (
            <div className="live-node-bar" role="tablist" aria-label="節點切換">
              <button
                type="button"
                className={`live-node-pill ${nodeFilter === 'all' ? 'active' : ''}`}
                onClick={() => setNodeFilter('all')}
              >
                全部節點 ({1 + remoteNodes.length})
              </button>
              <button
                type="button"
                className={`live-node-pill ${nodeFilter === 'local' ? 'active' : ''}`}
                onClick={() => setNodeFilter('local')}
              >
                <span className="live-node-dot is-online" />
                本機
              </button>
              {remoteNodes.map((n) => (
                <button
                  key={n.nodeId}
                  type="button"
                  className={`live-node-pill ${nodeFilter === n.nodeId ? 'active' : ''}`}
                  onClick={() => setNodeFilter(n.nodeId)}
                  title={`${n.hostName} · ${n.health} (${n.secondsSinceHeartbeat}s ago)`}
                >
                  <span className={`live-node-dot is-${n.health}`} />
                  {n.hostName}
                </button>
              ))}
            </div>
          )}

          {/* Multi-Task Scope & Event Filter Bar */}
          {allTasks.length > 0 && (
            <div className="live-scope-bar">
              <div className="live-scope-tabs">
                <button
                  type="button"
                  className={`live-scope-tab ${taskScope === 'all' ? 'active' : ''}`}
                  onClick={() => setTaskScope('all')}
                >
                  全部任務 ({allTasks.length})
                </button>
                <button
                  type="button"
                  className={`live-scope-tab ${taskScope === 'running' ? 'active' : ''}`}
                  onClick={() => setTaskScope('running')}
                  disabled={runningTasks.length === 0}
                >
                  並行執行中 ({runningTasks.length})
                </button>
              </div>
              <button
                type="button"
                className="wf-expand-toggle"
                onClick={() => {
                  setExpandAllSteps((v) => !v);
                  setStepToggleOverride({});
                }}
              >
                {expandAllSteps ? '精簡步驟' : '展開步驟'}
              </button>
            </div>
          )}

          {allTasks.length > 0 && (
            <div className="live-filter-pills">
              {(
                [
                  ['all', '全部事件'],
                  ['tool_call', '工具'],
                  ['artifact', '產出'],
                  ['error', '錯誤'],
                ] as const
              ).map(([val, label]) => (
                <button
                  key={val}
                  type="button"
                  className={`live-filter-btn ${eventFilter === val ? 'active' : ''}`}
                  onClick={() => setEventFilter(val)}
                >
                  {label}
                </button>
              ))}
            </div>
          )}
        </div>

        <div className="live-body">
          {errorMsg && <div className="set-alert err">{errorMsg}</div>}

          {/* Remote Server HeartBeat Nodes */}
          {nodeFilter !== 'local' &&
            remoteNodes
              .filter((n) => nodeFilter === 'all' || n.nodeId === nodeFilter)
              .map((node) => (
                <article key={node.nodeId} className={`live-remote-card is-${node.health}`}>
                  <div className="live-remote-head">
                    <div className="live-remote-title">
                      <span className={`live-node-dot is-${node.health}`} />
                      <strong>{node.hostName}</strong>
                      <span className={`live-remote-badge is-${node.health}`}>
                        {node.health === 'online'
                          ? node.status === 'running'
                            ? '執行中'
                            : '線上'
                          : node.health === 'stale'
                            ? '心跳延遲'
                            : '已離線'}
                      </span>
                    </div>
                    <span className="live-remote-age mono">
                      {node.secondsSinceHeartbeat <= 2
                        ? '剛剛'
                        : `${node.secondsSinceHeartbeat}s 前`}
                    </span>
                  </div>
                  {node.currentTask && (
                    <div className="live-remote-task">{node.currentTask}</div>
                  )}
                  {node.lastTool && (
                    <div className="live-remote-tool">
                      最近工具：<code>{node.lastTool}</code>
                    </div>
                  )}
                  {node.recentEvents.length > 0 && (
                    <div className="live-remote-events">
                      {node.recentEvents.slice(0, 4).map((ev, idx) => (
                        <div key={`${node.nodeId}-ev-${idx}`} className="live-remote-ev-row">
                          <span className="mono">{formatClockTime(ev.timestamp)}</span>
                          <span className="live-remote-ev-type">{ev.eventType}</span>
                          <span className="live-remote-ev-msg">{ev.message}</span>
                        </div>
                      ))}
                    </div>
                  )}
                </article>
              ))}

          {nodeFilter !== 'all' && nodeFilter !== 'local' ? null : visibleTasks.length === 0 ? (
            <div className="live-empty">
              <IconActivity size={24} />
              <h3>尚未偵測到進行中的 Gemini 任務</h3>
              <p>
                支援多個 Antigravity 任務同時並行追蹤；當任務啟動時會自動展開即時步驟、工具呼叫與產出檔案。
              </p>
              <div className="cmd-copy-box">
                <code>nina-sui hooks install</code>
                <button
                  type="button"
                  className="btn-icon sm"
                  onClick={handleCopyCmd}
                  title="複製指令"
                >
                  {copiedCmd ? <IconCheck size={14} /> : <IconCopy size={14} />}
                </button>
              </div>
              <button
                type="button"
                className="btn-primary"
                onClick={handleTriggerDemo}
                disabled={triggeringDemo}
              >
                <IconPlay size={13} />
                {triggeringDemo ? '載入模擬任務...' : '體驗多任務並行流程'}
              </button>
            </div>
          ) : (
            <div className="live-task-stack">
              {visibleTasks.map((task, taskIdx) => {
                const isCardOpen = isTaskCardExpanded(task, taskIdx);
                const doneSteps = task.steps.filter((s) => s.status === 'done').length;
                const totalEvents =
                  task.steps.reduce((acc, s) => acc + (s.events?.length ?? 0), 0) ||
                  task.events.length;

                return (
                  <article
                    key={task.conversationId}
                    className={`live-task-card ${task.status} ${isCardOpen ? 'open' : 'collapsed'}`}
                  >
                    {/* Task Card Header (Click to Expand / Collapse) */}
                    <button
                      type="button"
                      className="live-task-card-head"
                      onClick={() => toggleTaskCard(task.conversationId, isCardOpen)}
                      aria-expanded={isCardOpen}
                    >
                      <div className="live-task-head-top">
                        <span className="live-task-head-left">
                          <span className={`status-dot ${task.status}`} />
                          <span className="live-task-shortid">
                            #{shortIdOf(task.conversationId)}
                          </span>
                          <span className="live-stage-pill">
                            {task.currentStage || getStatusLabel(task.status)}
                          </span>
                        </span>
                        <span className="live-task-head-right">
                          <span className={`live-status-text ${task.status}`}>
                            {getStatusLabel(task.status)}
                          </span>
                          {isCardOpen ? (
                            <IconChevronDown size={13} />
                          ) : (
                            <IconChevronRight size={13} />
                          )}
                        </span>
                      </div>

                      <div className="live-task-name">{task.title}</div>
                      <div className="live-focus-desc">
                        {task.currentFocus || '等待最新進度更新...'}
                      </div>

                      <div className="live-task-meta-row">
                        <span className="live-task-model-tag">{task.model}</span>
                        <span>·</span>
                        <span>
                          步驟 {doneSteps}/{task.steps.length}
                        </span>
                        <span>·</span>
                        <span>{totalEvents} 事件</span>
                        {task.updatedAt && (
                          <>
                            <span>·</span>
                            <span>{formatClockTime(task.updatedAt)}</span>
                          </>
                        )}
                      </div>
                    </button>

                    {/* Expanded Task Card Content: Artifacts + Animated Workflow Timeline */}
                    {isCardOpen && (
                      <div className="live-task-card-body">
                        {task.capturedArtifacts.length > 0 && (
                          <div className="live-task-artifacts">
                            <div className="live-mini-sec-title">
                              截獲產出 ({task.capturedArtifacts.length})
                            </div>
                            <div className="live-artifact-list">
                              {task.capturedArtifacts.map((art) => {
                                const ft = getFileTypeMeta(art.fileType);
                                return (
                                  <button
                                    key={art.path}
                                    type="button"
                                    className="live-artifact-btn"
                                    onClick={() => {
                                      onOpenArtifact(art.path);
                                      if (!pinned) onClose();
                                    }}
                                  >
                                    <FileTypeIcon fileType={art.fileType} size={13} />
                                    <span className="live-artifact-name">{art.name}</span>
                                    <span className={`ft-tag ${ft.cls}`}>{ft.tag}</span>
                                  </button>
                                );
                              })}
                            </div>
                          </div>
                        )}

                        <ol className="wf-timeline">
                          {task.steps.map((step, idx) => {
                            const rawEvents = step.events ?? [];
                            const visibleEvents = rawEvents.filter((e) =>
                              matchesEventFilter(e, eventFilter)
                            );
                            const expanded = isStepExpanded(
                              task.conversationId,
                              step,
                              visibleEvents
                            );
                            const isLast = idx === task.steps.length - 1;
                            const durLabel = computeLiveDurationLabel(step);
                            const isFlowingConnector =
                              step.status === 'in_progress' ||
                              (step.status === 'done' &&
                                task.steps[idx + 1]?.status === 'in_progress');

                            return (
                              <li
                                key={`${task.conversationId}-${step.id}`}
                                className={`wf-step ${step.status}`}
                              >
                                <div className="wf-rail">
                                  <span className={`wf-node ${step.status}`}>
                                    {step.status === 'done' ? (
                                      <IconCheck size={11} />
                                    ) : step.status === 'failed' ? (
                                      <IconAlert size={11} />
                                    ) : step.status === 'in_progress' ? (
                                      <span className="wf-node-core" />
                                    ) : (
                                      <span className="wf-node-num">{idx + 1}</span>
                                    )}
                                  </span>
                                  {!isLast && (
                                    <span
                                      className={`wf-spine ${step.status} ${
                                        isFlowingConnector ? 'flowing' : ''
                                      }`}
                                    />
                                  )}
                                </div>

                                <div className="wf-card">
                                  <button
                                    type="button"
                                    className="wf-card-head"
                                    onClick={() =>
                                      toggleStep(task.conversationId, step.id, expanded)
                                    }
                                    aria-expanded={expanded}
                                  >
                                    <div className="wf-card-title-row">
                                      <span className="wf-step-title">{step.title}</span>
                                      <span className="wf-chevron">
                                        {expanded ? (
                                          <IconChevronDown size={13} />
                                        ) : (
                                          <IconChevronRight size={13} />
                                        )}
                                      </span>
                                    </div>

                                    {step.detail && (
                                      <div className="wf-step-detail">{step.detail}</div>
                                    )}

                                    <div className="wf-metrics-row">
                                      {step.toolCount > 0 && (
                                        <span className="wf-metric-pill">
                                          {step.toolCount} 工具
                                        </span>
                                      )}
                                      {step.artifactCount > 0 && (
                                        <span className="wf-metric-pill artifact">
                                          {step.artifactCount} 產出
                                        </span>
                                      )}
                                      {step.errorCount > 0 && (
                                        <span className="wf-metric-pill error">
                                          {step.errorCount} 錯誤
                                        </span>
                                      )}
                                      {rawEvents.length > 0 && (
                                        <span className="wf-metric-pill muted">
                                          {rawEvents.length} 紀錄
                                        </span>
                                      )}
                                      {durLabel && (
                                        <span className="wf-metric-dur">
                                          <IconClock size={10} />
                                          {durLabel}
                                        </span>
                                      )}
                                    </div>
                                  </button>

                                  {expanded && (
                                    <div className="wf-events-wrap">
                                      {visibleEvents.length === 0 ? (
                                        <div className="wf-events-empty">
                                          {rawEvents.length === 0
                                            ? step.status === 'pending'
                                              ? '尚未執行至此步驟'
                                              : '等待事件紀錄...'
                                            : '此篩選條件下無對應事件'}
                                        </div>
                                      ) : (
                                        <div className="wf-event-list">
                                          {visibleEvents.map((evt) => (
                                            <div
                                              key={evt.id}
                                              className={`wf-event-row ${evt.kind} ${evt.status}`}
                                            >
                                              <div className="wf-event-top">
                                                <span className={`event-kind ${evt.kind}`}>
                                                  {getEventKindLabel(evt.kind)}
                                                </span>
                                                <span className="wf-event-title">{evt.title}</span>
                                                <span className="event-time">
                                                  {formatClockTime(evt.timestamp)}
                                                </span>
                                              </div>
                                              {evt.detail && (
                                                <div className="wf-event-detail">{evt.detail}</div>
                                              )}
                                              {evt.artifactPath && (
                                                <button
                                                  type="button"
                                                  className="event-artifact-link"
                                                  onClick={() => {
                                                    onOpenArtifact(evt.artifactPath!);
                                                    if (!pinned) onClose();
                                                  }}
                                                >
                                                  開啟產出：{evt.artifactPath}
                                                </button>
                                              )}
                                            </div>
                                          ))}
                                        </div>
                                      )}
                                    </div>
                                  )}
                                </div>
                              </li>
                            );
                          })}
                        </ol>
                      </div>
                    )}
                  </article>
                );
              })}
            </div>
          )}
        </div>
      </aside>
    </>
  );
};
