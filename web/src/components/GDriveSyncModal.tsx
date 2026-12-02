import React, { useCallback, useEffect, useState } from 'react';
import type { GDriveSyncPlan } from '../types/companion';
import { formatShortTime } from '../utils/markdown';
import {
  IconCheck,
  IconCloud,
  IconCopy,
  IconFolder,
  IconRefresh,
  IconX,
} from './Icons';

interface GDriveSyncModalProps {
  open: boolean;
  onClose: () => void;
  onPlanUpdated?: (plan: GDriveSyncPlan) => void;
  onNotify: (msg: string, isError?: boolean) => void;
}

async function readError(res: Response, fallback: string): Promise<string> {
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

export const GDriveSyncModal: React.FC<GDriveSyncModalProps> = ({
  open,
  onClose,
  onPlanUpdated,
  onNotify,
}) => {
  const [plan, setPlan] = useState<GDriveSyncPlan | null>(null);
  const [loading, setLoading] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [selectedGroups, setSelectedGroups] = useState<string[]>([]);
  const [remoteName, setRemoteName] = useState('zdoc');
  const [remoteId, setRemoteId] = useState('');
  const [copiedPrompt, setCopiedPrompt] = useState(false);

  const loadPlan = useCallback(
    async (groupsFilter?: string[]) => {
      setLoading(true);
      setError(null);
      try {
        const qs =
          groupsFilter && groupsFilter.length > 0
            ? `?groups=${encodeURIComponent(groupsFilter.join(','))}`
            : '';
        const res = await fetch(`/api/gdrive/plan${qs}`);
        if (!res.ok) throw new Error(await readError(res, `HTTP ${res.status}`));
        const data: GDriveSyncPlan = await res.json();
        setPlan(data);
        setRemoteName(data.remoteFolderName || 'zdoc');
        setRemoteId(data.remoteFolderId || '');
        onPlanUpdated?.(data);
        return data;
      } catch (err) {
        setError(err instanceof Error ? err.message : '掃描 zdoc 同步狀態失敗');
        return null;
      } finally {
        setLoading(false);
      }
    },
    [onPlanUpdated]
  );

  useEffect(() => {
    if (!open) return;
    setSelectedGroups([]);
    setCopiedPrompt(false);
    loadPlan();
  }, [open, loadPlan]);

  useEffect(() => {
    if (!open) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') onClose();
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [open, onClose]);

  if (!open) return null;

  const toggleGroup = (groupId: string) => {
    const next = selectedGroups.includes(groupId)
      ? selectedGroups.filter((g) => g !== groupId)
      : [...selectedGroups, groupId];
    setSelectedGroups(next);
    loadPlan(next);
  };

  const handleSaveConfig = async (e: React.FormEvent) => {
    e.preventDefault();
    setBusy(true);
    setError(null);
    try {
      const res = await fetch('/api/gdrive/config', {
        method: 'PUT',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          remoteFolderName: remoteName.trim() || 'zdoc',
          remoteFolderId: remoteId.trim() || null,
        }),
      });
      if (!res.ok) throw new Error(await readError(res, `HTTP ${res.status}`));
      const updated: GDriveSyncPlan = await res.json();
      setPlan(updated);
      onPlanUpdated?.(updated);
      onNotify('已更新 Google Drive 目標資料夾設定');
    } catch (err) {
      setError(err instanceof Error ? err.message : '儲存設定失敗');
    } finally {
      setBusy(false);
    }
  };

  const handleCopyPrompt = () => {
    if (!plan) return;
    navigator.clipboard?.writeText(plan.antigravityPrompt).catch(() => {});
    setCopiedPrompt(true);
    onNotify('已複製同步指令，請貼給 Antigravity（官方 Google Drive 外掛）執行上傳');
    window.setTimeout(() => setCopiedPrompt(false), 2200);
  };

  const handleMarkSynced = async () => {
    setBusy(true);
    setError(null);
    try {
      const res = await fetch('/api/gdrive/mark-synced', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          groups: selectedGroups.length > 0 ? selectedGroups : null,
        }),
      });
      if (!res.ok) throw new Error(await readError(res, `HTTP ${res.status}`));
      const updated: GDriveSyncPlan = await res.json();
      setPlan(updated);
      onPlanUpdated?.(updated);
      onNotify('已更新本地同步紀錄快照');
    } catch (err) {
      setError(err instanceof Error ? err.message : '標記已同步失敗');
    } finally {
      setBusy(false);
    }
  };

  const activeGroups =
    plan && selectedGroups.length > 0
      ? plan.groups.filter((g) => selectedGroups.includes(g.groupId))
      : plan?.groups ?? [];

  const pendingInScope = activeGroups.reduce((acc, g) => acc + g.pendingCount, 0);

  return (
    <div className="modal-backdrop" onClick={onClose} role="dialog" aria-modal="true">
      <div className="modal-card gdrive-modal" onClick={(e) => e.stopPropagation()}>
        <header className="modal-head">
          <div>
            <h2 className="modal-title" style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
              <IconCloud size={17} />
              手動更新 zdoc 至 Google Drive
            </h2>
            <p className="modal-sub">
              透過 Antigravity 官方 Google Drive 外掛安全上傳（免自管憑證、不儲存任何 Token）
            </p>
          </div>
          <button type="button" className="btn-icon" onClick={onClose} aria-label="關閉">
            <IconX size={16} />
          </button>
        </header>

        <div className="modal-body">
          {error && <div className="set-alert err">{error}</div>}

          {/* Remote Target Config */}
          <form className="set-card" onSubmit={handleSaveConfig}>
            <div className="set-card-title">Google Drive 目標位置</div>
            <p className="set-help">
              本地 zdoc 路徑：<code>{plan?.zdocRoot || '~/.gemini/antigravity/zdoc'}</code>
              {plan?.lastSyncedAt && (
                <> · 上次同步：{formatShortTime(plan.lastSyncedAt)}</>
              )}
            </p>

            <div className="gdrive-config-row">
              <div className="set-field" style={{ flex: 1, marginBottom: 0 }}>
                <label className="set-label">雲端資料夾名稱</label>
                <input
                  type="text"
                  className="ui-input sm"
                  value={remoteName}
                  onChange={(e) => setRemoteName(e.target.value)}
                  placeholder="zdoc"
                />
              </div>
              <div className="set-field" style={{ flex: 1, marginBottom: 0 }}>
                <label className="set-label">Folder ID（選填，留空依名稱對應）</label>
                <input
                  type="text"
                  className="ui-input sm mono"
                  value={remoteId}
                  onChange={(e) => setRemoteId(e.target.value)}
                  placeholder="例如：1AbCdeFgHiJkLmNoP..."
                />
              </div>
              <button type="submit" className="btn-secondary btn-sm" disabled={busy}>
                套用
              </button>
            </div>
          </form>

          {/* Group Selection & Diff Preview */}
          <div className="set-card">
            <div
              style={{
                display: 'flex',
                alignItems: 'center',
                justifyContent: 'space-between',
                gap: 8,
                marginBottom: 8,
              }}
            >
              <div className="set-card-title" style={{ marginBottom: 0 }}>
                zdoc 類群變更清點（待上傳 {pendingInScope} 檔）
              </div>
              <button
                type="button"
                className="btn-ghost btn-sm"
                onClick={() => loadPlan(selectedGroups)}
                disabled={loading}
              >
                <IconRefresh size={13} />
                重新掃描
              </button>
            </div>

            {!plan || plan.groups.length === 0 ? (
              <div className="gdrive-empty">
                <IconFolder size={20} />
                <div>
                  目前 <code>zdoc</code> 尚無任何類群資料夾。請先在左側 Sidebar 點「＋新增 zdoc 類群」（例如 <code>A</code>、<code>B</code>）並放入文件。
                </div>
              </div>
            ) : (
              <>
                <div className="gdrive-group-chips">
                  {plan.groups.map((grp) => {
                    const checked =
                      selectedGroups.length === 0 || selectedGroups.includes(grp.groupId);
                    const explicit = selectedGroups.includes(grp.groupId);
                    return (
                      <button
                        key={grp.groupId}
                        type="button"
                        className={`gdrive-chip ${explicit ? 'selected' : ''} ${
                          !checked ? 'dim' : ''
                        }`}
                        onClick={() => toggleGroup(grp.groupId)}
                      >
                        <span>{grp.groupId}</span>
                        <span
                          className={`gdrive-chip-badge ${
                            grp.pendingCount > 0 ? 'pending' : 'synced'
                          }`}
                        >
                          {grp.pendingCount > 0 ? `${grp.pendingCount} 待更新` : '已同步'}
                        </span>
                      </button>
                    );
                  })}
                  {selectedGroups.length > 0 && (
                    <button
                      type="button"
                      className="btn-ghost btn-sm"
                      onClick={() => {
                        setSelectedGroups([]);
                        loadPlan([]);
                      }}
                    >
                      全選全部
                    </button>
                  )}
                </div>

                <div className="gdrive-file-list">
                  {activeGroups.flatMap((g) => g.files).length === 0 ? (
                    <div className="set-help" style={{ padding: '6px 0' }}>
                      所選類群內尚未建立檔案。
                    </div>
                  ) : (
                    activeGroups.flatMap((g) =>
                      g.files.map((f) => (
                        <div key={f.relativePath} className={`gdrive-file-row ${f.status}`}>
                          <span className={`gdrive-status-pill ${f.status}`}>
                            {f.status === 'new'
                              ? '新增'
                              : f.status === 'modified'
                                ? '修改'
                                : '已同步'}
                          </span>
                          <span className="gdrive-file-path" title={f.physicalPath}>
                            {f.virtualPath}
                          </span>
                          <span className="gdrive-file-time">
                            {formatShortTime(f.modifiedAt)}
                          </span>
                        </div>
                      ))
                    )
                  )}
                </div>
              </>
            )}
          </div>

          {/* Ready-to-Paste Antigravity Official Plugin Prompt */}
          {plan && plan.groups.length > 0 && (
            <div className="set-card">
              <div className="set-card-title">一步交給 Antigravity 官方 Google Drive 外掛執行</div>
              <p className="set-help">
                步驟：① 複製下方自動整理好的同步指令貼給 Antigravity → ② 等待官方外掛完成上傳 → ③ 點擊「標記為已同步」更新本機快照。
              </p>
              <pre className="gdrive-prompt-box">{plan.antigravityPrompt}</pre>
            </div>
          )}
        </div>

        <footer className="modal-foot">
          <div className="modal-foot-path">
            安全模式：僅透過 Antigravity 官方外掛上傳，絕不刪除雲端檔案
          </div>
          <div className="modal-foot-actions">
            {plan && plan.groups.length > 0 && (
              <>
                <button
                  type="button"
                  className="btn-secondary"
                  onClick={handleMarkSynced}
                  disabled={busy}
                  title="上傳完成後點此更新本地檔案指紋與上次同步時間"
                >
                  <IconCheck size={14} />
                  標記為已同步
                </button>
                <button type="button" className="btn-primary" onClick={handleCopyPrompt}>
                  {copiedPrompt ? <IconCheck size={14} /> : <IconCopy size={14} />}
                  {copiedPrompt ? '已複製指令！' : '複製同步指令給 Antigravity'}
                </button>
              </>
            )}
          </div>
        </footer>
      </div>
    </div>
  );
};
