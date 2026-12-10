import React, { useCallback, useEffect, useState } from 'react';
import { IconPlus, IconTrash } from './Icons';

export interface AiHistoryTurn {
  role: string;
  content: string;
  timestamp?: string | null;
}

export interface AiHistorySession {
  id: string;
  scope: string;
  title: string;
  model?: string | null;
  createdAt: string;
  updatedAt: string;
  turns: AiHistoryTurn[];
  planJson?: unknown;
  status: string;
}

export type AiHistoryScope = 'jira' | 'pikmin' | 'code_antigravity' | 'calendar_slides';

export async function saveAiHistorySession(
  scope: AiHistoryScope,
  payload: {
    id?: string | null;
    title: string;
    model?: string | null;
    turns: AiHistoryTurn[];
    planJson?: unknown;
    status?: string;
  }
): Promise<AiHistorySession | null> {
  try {
    const res = await fetch(`/api/ai-history/${encodeURIComponent(scope)}`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(payload),
    });
    if (!res.ok) return null;
    const data = (await res.json()) as { session?: AiHistorySession };
    return data.session ?? null;
  } catch {
    return null;
  }
}

interface AiHistoryBarProps {
  scope: AiHistoryScope;
  activeSessionId: string | null;
  refreshTrigger?: number;
  onSelectSession: (session: AiHistorySession) => void;
  onNewSession: () => void;
}

export const AiHistoryBar: React.FC<AiHistoryBarProps> = ({
  scope,
  activeSessionId,
  refreshTrigger = 0,
  onSelectSession,
  onNewSession,
}) => {
  const [sessions, setSessions] = useState<AiHistorySession[]>([]);
  const [open, setOpen] = useState(false);

  const load = useCallback(async () => {
    try {
      const res = await fetch(`/api/ai-history/${encodeURIComponent(scope)}`);
      if (!res.ok) return;
      const data = (await res.json()) as { sessions?: AiHistorySession[] };
      setSessions(data.sessions ?? []);
    } catch {
      // ignore
    }
  }, [scope]);

  useEffect(() => {
    void load();
  }, [load, refreshTrigger]);

  const handleDelete = async (e: React.MouseEvent, id: string) => {
    e.stopPropagation();
    try {
      const res = await fetch(
        `/api/ai-history/${encodeURIComponent(scope)}/${encodeURIComponent(id)}`,
        { method: 'DELETE' }
      );
      if (res.ok) {
        const data = (await res.json()) as { sessions?: AiHistorySession[] };
        setSessions(data.sessions ?? []);
      }
    } catch {
      // ignore
    }
  };

  return (
    <div style={{ position: 'relative', display: 'inline-flex', alignItems: 'center', gap: 6 }}>
      <button
        type="button"
        className={`btn-secondary btn-sm ${open ? 'active' : ''}`}
        onClick={() => setOpen((v) => !v)}
        title="查看此分頁專屬的對話歷史紀錄"
      >
        歷史紀錄 ({sessions.length})
      </button>
      <button
        type="button"
        className="btn-ghost btn-sm"
        onClick={() => {
          setOpen(false);
          onNewSession();
        }}
        title="開啟全新對話"
      >
        <IconPlus size={12} />
        新對話
      </button>

      {open && (
        <div
          style={{
            position: 'absolute',
            top: 'calc(100% + 6px)',
            left: 0,
            zIndex: 60,
            width: 320,
            maxHeight: 340,
            overflowY: 'auto',
            background: 'var(--bg-elevated, #ffffff)',
            border: '1px solid var(--border, #e5dfd6)',
            borderRadius: 10,
            boxShadow: '0 10px 28px rgba(0,0,0,0.14)',
            padding: 6,
          }}
        >
          {sessions.length === 0 ? (
            <div style={{ padding: '14px 10px', fontSize: 12.5, color: 'var(--ink-3)', textAlign: 'center' }}>
              尚無歷史紀錄（產生 Plan 後將自動保存）
            </div>
          ) : (
            sessions.map((s) => {
              const isActive = s.id === activeSessionId;
              return (
                <div
                  key={s.id}
                  role="button"
                  tabIndex={0}
                  onClick={() => {
                    onSelectSession(s);
                    setOpen(false);
                  }}
                  onKeyDown={(e) => {
                    if (e.key === 'Enter') {
                      onSelectSession(s);
                      setOpen(false);
                    }
                  }}
                  style={{
                    display: 'flex',
                    alignItems: 'center',
                    justifyContent: 'space-between',
                    gap: 8,
                    padding: '8px 10px',
                    borderRadius: 7,
                    cursor: 'pointer',
                    background: isActive ? 'color-mix(in srgb, var(--accent) 12%, transparent)' : 'transparent',
                  }}
                >
                  <div style={{ minWidth: 0, flex: 1 }}>
                    <div
                      style={{
                        fontSize: 12.5,
                        fontWeight: isActive ? 700 : 600,
                        color: 'var(--ink-1)',
                        whiteSpace: 'nowrap',
                        overflow: 'hidden',
                        textOverflow: 'ellipsis',
                      }}
                    >
                      {s.title}
                    </div>
                    <div style={{ fontSize: 11, color: 'var(--ink-3)', marginTop: 2 }}>
                      {s.updatedAt.slice(0, 16).replace('T', ' ')}
                      {s.model ? ` · ${s.model}` : ''}
                    </div>
                  </div>
                  <button
                    type="button"
                    className="btn-icon sm"
                    onClick={(e) => void handleDelete(e, s.id)}
                    title="刪除此筆紀錄"
                  >
                    <IconTrash size={12} />
                  </button>
                </div>
              );
            })
          )}
        </div>
      )}
    </div>
  );
};

export const FlatFourStepStepper: React.FC<{ currentStageIndex: number; finalLabel?: string }> = ({
  currentStageIndex,
  finalLabel = '確認執行',
}) => {
  const steps = [
    { num: 1, label: '產生 Plan' },
    { num: 2, label: '重新整理' },
    { num: 3, label: '檢視修改' },
    { num: 4, label: finalLabel },
  ];
  return (
    <div
      className="jgm-stepper-inline jgm-stepper-flat"
      aria-label="執行流程階段"
      style={{
        display: 'inline-flex',
        alignItems: 'center',
        gap: 6,
        flexWrap: 'nowrap',
        overflow: 'visible',
        flexShrink: 0,
      }}
    >
      {steps.map((st) => (
        <span
          key={st.num}
          className={`jgm-step ${
            currentStageIndex === st.num
              ? 'is-current'
              : currentStageIndex > st.num
                ? 'is-done'
                : ''
          }`}
          style={{ whiteSpace: 'nowrap', flexShrink: 0 }}
        >
          <span className="jgm-step-num">{st.num}</span>
          <span>{st.label}</span>
        </span>
      ))}
    </div>
  );
};
