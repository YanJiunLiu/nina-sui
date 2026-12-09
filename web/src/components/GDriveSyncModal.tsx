import React, { useCallback, useEffect, useRef, useState } from 'react';
import type {
  GDriveSyncPlan,
  GoogleAuthStatusPublic,
  GoogleDriveSyncProgress,
  McpInstallStatus,
  McpSyncRunResult,
  WikiTemplatesResponse,
} from '../types/companion';
import { formatShortTime } from '../utils/markdown';
import {
  IconCheck,
  IconCloud,
  IconCopy,
  IconDownload,
  IconFolder,
  IconRefresh,
  IconSparkle,
  IconX,
} from './Icons';

interface GDriveSyncModalProps {
  open: boolean;
  googleAuth?: GoogleAuthStatusPublic | null;
  onOpenGoogleSettings?: () => void;
  onClose: () => void;
  onPlanUpdated?: (plan: GDriveSyncPlan) => void;
  onSyncedOrRestored?: () => void;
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
  googleAuth,
  onOpenGoogleSettings,
  onClose,
  onPlanUpdated,
  onSyncedOrRestored,
  onNotify,
}) => {
  const [activeTab, setActiveTab] = useState<'mirror' | 'wiki'>('mirror');
  const [plan, setPlan] = useState<GDriveSyncPlan | null>(null);
  const [mcpStatus, setMcpStatus] = useState<McpInstallStatus | null>(null);
  const [wikiTemplates, setWikiTemplates] = useState<WikiTemplatesResponse | null>(null);

  const [loading, setLoading] = useState(false);
  const [busy, setBusy] = useState(false);
  const [syncingDrive, setSyncingDrive] = useState(false);
  const [restoringDrive, setRestoringDrive] = useState(false);
  const [syncingWiki, setSyncingWiki] = useState(false);
  const [pullingInbox, setPullingInbox] = useState(false);
  const [installingMcp, setInstallingMcp] = useState(false);
  const [driveProgress, setDriveProgress] = useState<GoogleDriveSyncProgress | null>(null);
  const progressPollRef = useRef<number | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [syncNotice, setSyncNotice] = useState<string | null>(null);
  const [selectedGroups, setSelectedGroups] = useState<string[]>([]);
  const [remoteName, setRemoteName] = useState('nina-sui');
  const [remoteId, setRemoteId] = useState('');

  const anyDriveRunning = syncingDrive || restoringDrive || syncingWiki || pullingInbox;
  const googleSignedIn = Boolean(googleAuth?.signedIn);
  const canUseDrive = Boolean(googleAuth?.signedIn && googleAuth?.capabilities.drive);

  useEffect(() => {
    if (!open || !anyDriveRunning) {
      if (progressPollRef.current) {
        window.clearInterval(progressPollRef.current);
        progressPollRef.current = null;
      }
      return;
    }
    const poll = async () => {
      try {
        const res = await fetch('/api/gdrive/sync/progress');
        if (res.ok) {
          setDriveProgress(await res.json());
        }
      } catch {
        // ignore
      }
    };
    void poll();
    progressPollRef.current = window.setInterval(() => {
      void poll();
    }, 350);
    return () => {
      if (progressPollRef.current) {
        window.clearInterval(progressPollRef.current);
        progressPollRef.current = null;
      }
    };
  }, [open, anyDriveRunning]);

  const loadPlan = useCallback(
    async (groupsFilter?: string[]) => {
      setLoading(true);
      setError(null);
      try {
        const qs =
          groupsFilter && groupsFilter.length > 0
            ? `?groups=${encodeURIComponent(groupsFilter.join(','))}`
            : '';
        const [res, mcpRes, wikiRes] = await Promise.all([
          fetch(`/api/gdrive/plan${qs}`),
          fetch('/api/mcp/status'),
          fetch('/api/wiki/templates'),
        ]);
        if (!res.ok) throw new Error(await readError(res, `HTTP ${res.status}`));
        const data: GDriveSyncPlan = await res.json();
        setPlan(data);
        setRemoteName(data.remoteFolderName || 'zdoc');
        setRemoteId(data.remoteFolderId || '');
        onPlanUpdated?.(data);
        if (mcpRes.ok) {
          setMcpStatus(await mcpRes.json());
        }
        if (wikiRes.ok) {
          setWikiTemplates(await wikiRes.json());
        }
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
    setSyncNotice(null);
    void loadPlan();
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

  const copyText = async (text: string, label: string) => {
    try {
      await navigator.clipboard.writeText(text);
      onNotify(`已複製${label}`);
    } catch {
      onNotify(`複製${label}失敗，請手動選取複製`, true);
    }
  };

  const toggleGroup = (groupId: string) => {
    const next = selectedGroups.includes(groupId)
      ? selectedGroups.filter((g) => g !== groupId)
      : [...selectedGroups, groupId];
    setSelectedGroups(next);
    void loadPlan(next);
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

  const handleInstallMcp = async () => {
    setInstallingMcp(true);
    setError(null);
    try {
      const res = await fetch('/api/mcp/install', { method: 'POST' });
      if (!res.ok) throw new Error(await readError(res, `HTTP ${res.status}`));
      const updated: McpInstallStatus = await res.json();
      setMcpStatus(updated);
      onNotify('已註冊 nina-sui MCP Server 至 Antigravity');
    } catch (err) {
      setError(err instanceof Error ? err.message : '註冊 MCP 失敗');
    } finally {
      setInstallingMcp(false);
    }
  };

  const handleOneClickSyncDrive = async () => {
    if (syncingDrive) return;
    setSyncingDrive(true);
    setError(null);
    setSyncNotice(null);
    const controller = new AbortController();
    const timer = window.setTimeout(() => controller.abort(), 260_000);
    let shouldReload = false;
    try {
      const res = await fetch('/api/mcp/sync/gdrive', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          groups: selectedGroups.length > 0 ? selectedGroups : null,
        }),
        signal: controller.signal,
      });
      const raw = await res.text();
      let data: Partial<McpSyncRunResult> = {};
      try {
        data = raw ? (JSON.parse(raw) as McpSyncRunResult) : {};
      } catch {
        data = { ok: false, message: raw || `HTTP ${res.status}` };
      }
      if (!res.ok || !data.ok) {
        const msg = data.message || `同步失敗（HTTP ${res.status}）`;
        setError(msg);
        onNotify(msg, true);
      } else {
        const msg = data.message || '已一鍵更新 zdoc 至 Google Drive';
        setSyncNotice(msg);
        onNotify(msg);
        shouldReload = true;
      }
    } catch (err) {
      const isAbort = err instanceof DOMException && err.name === 'AbortError';
      const msg = isAbort
        ? 'Google Drive 雲端鏡像同步逾時（超過 260 秒），請稍後重試'
        : err instanceof Error
          ? `一鍵鏡像同步 Google Drive 失敗：${err.message}`
          : '同步失敗';
      setError(msg);
      onNotify(msg, true);
    } finally {
      window.clearTimeout(timer);
      setSyncingDrive(false);
    }
    if (shouldReload) {
      void loadPlan(selectedGroups);
      onSyncedOrRestored?.();
    }
  };

  const handleOneClickRestoreDrive = async () => {
    if (restoringDrive || syncingDrive) return;
    if (
      !window.confirm(
        '確定要從 Google Drive 拉取還原 zdoc 與工作區資料（月曆、自訂分頁、簡報模板、皮克敏）嗎？\n系統會先自動備份目前本機檔案至 .nina-sui/backup-*，且絕不會覆蓋本機 PAT。'
      )
    ) {
      return;
    }
    setRestoringDrive(true);
    setError(null);
    setSyncNotice(null);
    const controller = new AbortController();
    const timer = window.setTimeout(() => controller.abort(), 260_000);
    try {
      const res = await fetch('/api/mcp/sync/gdrive-restore', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({}),
        signal: controller.signal,
      });
      const raw = await res.text();
      let data: Partial<McpSyncRunResult> = {};
      try {
        data = raw ? (JSON.parse(raw) as McpSyncRunResult) : {};
      } catch {
        data = { ok: false, message: raw || `HTTP ${res.status}` };
      }
      if (!res.ok || !data.ok) {
        const msg = data.message || `從 Google Drive 還原失敗（HTTP ${res.status}）`;
        setError(msg);
        onNotify(msg, true);
      } else {
        const msg = data.message || '已從 Google Drive 一鍵還原完成';
        setSyncNotice(msg);
        onNotify(msg);
        void loadPlan(selectedGroups);
        onSyncedOrRestored?.();
      }
    } catch (err) {
      const isAbort = err instanceof DOMException && err.name === 'AbortError';
      const msg = isAbort
        ? '從 Google Drive 還原逾時（超過 260 秒），請稍後重試'
        : err instanceof Error
          ? `還原失敗：${err.message}`
          : '還原失敗';
      setError(msg);
      onNotify(msg, true);
    } finally {
      window.clearTimeout(timer);
      setRestoringDrive(false);
    }
  };

  const handleSyncWiki = async () => {
    if (syncingWiki) return;
    setSyncingWiki(true);
    setError(null);
    setSyncNotice(null);
    const controller = new AbortController();
    const timer = window.setTimeout(() => controller.abort(), 260_000);
    try {
      const res = await fetch('/api/wiki/sync', {
        method: 'POST',
        signal: controller.signal,
      });
      const raw = await res.text();
      let data: Partial<McpSyncRunResult> = {};
      try {
        data = raw ? (JSON.parse(raw) as McpSyncRunResult) : {};
      } catch {
        data = { ok: false, message: raw || `HTTP ${res.status}` };
      }
      if (!res.ok || !data.ok) {
        const msg = data.message || `同步 nina-sui-wiki 失敗（HTTP ${res.status}）`;
        setError(msg);
        onNotify(msg, true);
      } else {
        const msg = data.message || '已同步 nina-sui-wiki 跨端知識庫至 Google Drive';
        setSyncNotice(msg);
        onNotify(msg);
        void loadPlan(selectedGroups);
      }
    } catch (err) {
      const msg = err instanceof Error ? err.message : '同步 Wiki 失敗';
      setError(msg);
      onNotify(msg, true);
    } finally {
      window.clearTimeout(timer);
      setSyncingWiki(false);
    }
  };

  const handlePullWikiInbox = async () => {
    if (pullingInbox) return;
    setPullingInbox(true);
    setError(null);
    setSyncNotice(null);
    const controller = new AbortController();
    const timer = window.setTimeout(() => controller.abort(), 260_000);
    try {
      const res = await fetch('/api/wiki/pull-inbox', {
        method: 'POST',
        signal: controller.signal,
      });
      const raw = await res.text();
      let data: Partial<McpSyncRunResult> = {};
      try {
        data = raw ? (JSON.parse(raw) as McpSyncRunResult) : {};
      } catch {
        data = { ok: false, message: raw || `HTTP ${res.status}` };
      }
      if (!res.ok || !data.ok) {
        const msg = data.message || `拉取遠端回寫 Inbox 失敗（HTTP ${res.status}）`;
        setError(msg);
        onNotify(msg, true);
      } else {
        const msg = data.message || '已從 Google Drive 拉取遠端回寫筆記至 zdoc/inbox/';
        setSyncNotice(msg);
        onNotify(msg);
        void loadPlan(selectedGroups);
      }
    } catch (err) {
      const msg = err instanceof Error ? err.message : '拉取遠端 Inbox 失敗';
      setError(msg);
      onNotify(msg, true);
    } finally {
      window.clearTimeout(timer);
      setPullingInbox(false);
    }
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
              Google Drive 同步與跨端 Wiki 知識庫
            </h2>
            <p className="modal-sub">
              單檔工作區快照＋400ms 平滑節流防 403 限流 · 讓手機 Gemini App 與遠端 Server 共用知識脈絡
            </p>
          </div>
          <button type="button" className="btn-icon" onClick={onClose} aria-label="關閉">
            <IconX size={16} />
          </button>
        </header>

        {/* Modal Tab Switcher */}
        <div
          style={{
            display: 'flex',
            gap: 8,
            padding: '10px 20px 0',
            borderBottom: '1px solid var(--border)',
          }}
        >
          <button
            type="button"
            className={`btn-sm ${activeTab === 'mirror' ? 'btn-primary' : 'btn-ghost'}`}
            style={{ borderBottomLeftRadius: 0, borderBottomRightRadius: 0 }}
            onClick={() => setActiveTab('mirror')}
          >
            zdoc 與工作區同步
          </button>
          <button
            type="button"
            className={`btn-sm ${activeTab === 'wiki' ? 'btn-primary' : 'btn-ghost'}`}
            style={{ borderBottomLeftRadius: 0, borderBottomRightRadius: 0 }}
            onClick={() => setActiveTab('wiki')}
          >
            跨端 Wiki 知識庫（手機 Gem / 遠端 Server）
          </button>
        </div>

        <div className="modal-body">
          {/* 嚴格 Google 登入與 Drive 權限鎖定閘門 */}
          {!canUseDrive ? (
            <div className="google-lock-box" style={{ margin: '12px 0' }}>
              <strong>
                {googleSignedIn
                  ? '🔒 尚未授權 Google Drive 官方權限'
                  : '🔒 Google Drive 同步與跨端 Wiki-Doc 功能已鎖定'}
              </strong>
              <p>
                {googleSignedIn
                  ? '同步 nina-sui/{zdoc, wiki-doc, schema} 至雲端需要「Google Drive」官方 Scope，請前往設定勾選並重新授權。'
                  : 'nina-sui 已解耦 Antigravity，需先登入您的 Google 帳號才可啟用 Google Drive 備份（zdoc ＋ wiki-doc ＋ 骨幹 schema）與換機還原。'}
              </p>
              <button
                type="button"
                className="btn-primary btn-sm"
                onClick={() => {
                  onClose();
                  onOpenGoogleSettings?.();
                }}
              >
                前往設定登入 Google / 更新權限
              </button>
            </div>
          ) : (
            <>
              {/* Live Progress Bar whenever Drive Sync / Restore / Wiki Pull is running */}
              {anyDriveRunning && (
                <div className="nina-live-progress-card" role="status" aria-live="polite" style={{ marginBottom: 12 }}>
                  <div className="nina-live-progress-head">
                    <strong>
                      {driveProgress?.stage || '正在連線 Google Drive 執行同步…'}
                      {driveProgress?.currentItem ? ` · ${driveProgress.currentItem}` : ''}
                    </strong>
                    <span className="mono">
                      {driveProgress?.percent ?? 10}% ·{' '}
                      {driveProgress && driveProgress.totalCount > 0
                        ? `${driveProgress.completedCount}/${driveProgress.totalCount} · `
                        : ''}
                      已耗時 {driveProgress?.elapsedSecs ?? 0}s
                    </span>
                  </div>
                  <div className="nina-live-progress-track">
                    <div
                      className="nina-live-progress-fill"
                      style={{ width: `${Math.max(8, driveProgress?.percent ?? 12)}%` }}
                    />
                  </div>
                </div>
              )}

          {error && <div className="set-alert err">{error}</div>}
          {syncNotice && <div className="set-alert ok">{syncNotice}</div>}

          {activeTab === 'mirror' ? (
            <>
              {/* Antigravity MCP Status Card */}
              <div className="set-card">
                <div
                  style={{
                    display: 'flex',
                    alignItems: 'center',
                    justifyContent: 'space-between',
                    gap: 8,
                  }}
                >
                  <div>
                    <div className="set-card-title" style={{ marginBottom: 2 }}>
                      Antigravity Gemini MCP 連動狀態
                    </div>
                    <p className="set-help" style={{ margin: 0 }}>
                      {mcpStatus?.bridgeConnected || mcpStatus?.oneClickReady
                        ? `已連線 Antigravity（${mcpStatus?.installed ? 'nina-sui MCP 已註冊' : 'CLI / Bridge 就緒'} · 400ms 平滑節流與單檔快照防 403）`
                        : mcpStatus?.installed
                          ? '已註冊 nina-sui MCP（若以 Docker 執行，請確認本機 Bridge 已啟動）'
                          : '尚未註冊 nina-sui MCP Server（點擊右側一鍵註冊至 ~/.gemini/antigravity/mcp_config.json）'}
                    </p>
                  </div>
                  {mcpStatus?.installed ? (
                    <span className="gdrive-status-pill synced">MCP 就緒</span>
                  ) : (
                    <button
                      type="button"
                      className="btn-primary btn-sm"
                      onClick={handleInstallMcp}
                      disabled={installingMcp}
                    >
                      <IconSparkle size={12} />
                      {installingMcp ? '註冊中...' : '一鍵註冊 MCP'}
                    </button>
                  )}
                </div>
              </div>

              {/* Remote Target Config */}
              <form className="set-card" onSubmit={handleSaveConfig}>
                <div className="set-card-title">統一同步目錄（1:1 對應 Google Drive nina-sui/）</div>
                <p className="set-help">
                  包含 <code>zdoc/</code>、<code>wiki-doc/</code>、<code>schema/</code> 與端到端加密 <code>vault/secrets.vault.enc</code>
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
                    <label className="set-label">Folder ID（選填）</label>
                    <input
                      type="text"
                      className="ui-input sm mono"
                      value={remoteId}
                      onChange={(e) => setRemoteId(e.target.value)}
                      placeholder="1AbCdeFgHiJkLmNoP..."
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
                    zdoc 變更清點（待手動同步 {pendingInScope} 檔）
                  </div>
                  <button
                    type="button"
                    className="btn-ghost btn-sm"
                    onClick={() => void loadPlan(selectedGroups)}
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
                      目前 <code>zdoc</code> 尚無任何類群資料夾。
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
                            void loadPlan([]);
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
            </>
          ) : (
            /* ── Tab 2: Cross-Account nina-sui-wiki Knowledge Hub ── */
            <>
              <div className="set-card">
                <div
                  style={{
                    display: 'flex',
                    alignItems: 'center',
                    justifyContent: 'space-between',
                    gap: 10,
                    flexWrap: 'wrap',
                  }}
                >
                  <div>
                    <div className="set-card-title" style={{ marginBottom: 3 }}>
                      Google Drive 共享知識庫：<code>nina-sui-wiki/</code>
                    </div>
                    <p className="set-help" style={{ margin: 0 }}>
                      自動彙整近期工作清單、Sub-tasks、GitLab 環境與 zdoc 目錄為{' '}
                      <code>00-MASTER-WIKI.md</code>（嚴格去敏，絕不含 PAT）
                      {wikiTemplates?.lastWikiSyncedAt && (
                        <> · 上次同步：{formatShortTime(wikiTemplates.lastWikiSyncedAt)}</>
                      )}
                    </p>
                  </div>
                  <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap' }}>
                    <button
                      type="button"
                      className="btn-secondary btn-sm"
                      onClick={handlePullWikiInbox}
                      disabled={pullingInbox || syncingWiki}
                    >
                      <IconDownload size={13} />
                      {pullingInbox ? '拉取 Inbox 中...' : '拉取遠端回寫 Inbox'}
                    </button>
                    <button
                      type="button"
                      className="btn-primary btn-sm"
                      onClick={handleSyncWiki}
                      disabled={syncingWiki || pullingInbox}
                    >
                      <IconCloud size={13} />
                      {syncingWiki ? '同步 Wiki 中...' : '一鍵更新 nina-sui-wiki'}
                    </button>
                  </div>
                </div>
              </div>

              {/* Mobile Gemini App Gem + Keyboard Shortcut */}
              <div className="set-card">
                <div
                  style={{
                    display: 'flex',
                    alignItems: 'center',
                    justifyContent: 'space-between',
                    gap: 8,
                    marginBottom: 6,
                  }}
                >
                  <div className="set-card-title" style={{ marginBottom: 0 }}>
                    手機 Gemini App 零打字捷徑（建立專屬「Nina Wiki」Gem）
                  </div>
                  <button
                    type="button"
                    className="btn-secondary btn-sm"
                    onClick={() =>
                      wikiTemplates &&
                      void copyText(wikiTemplates.gemInstructions, 'Nina Wiki Gem 指令')
                    }
                    disabled={!wikiTemplates}
                  >
                    <IconCopy size={12} />
                    複製 Gem 指令
                  </button>
                </div>
                <p className="set-help" style={{ marginTop: 0 }}>
                  在 gemini.google.com 側邊欄建立名為 <strong>Nina Wiki</strong> 的 Gem 並貼上以下指令；之後在手機 Gemini App 點開該 Gem 就能直接發問（免再打 @Google Drive）。
                </p>
                <pre
                  style={{
                    margin: 0,
                    padding: '10px 12px',
                    borderRadius: 8,
                    background: 'var(--bg-canvas)',
                    border: '1px solid var(--border)',
                    fontSize: 12,
                    whiteSpace: 'pre-wrap',
                    lineHeight: 1.5,
                  }}
                >
                  {wikiTemplates?.gemInstructions || '載入範本中...'}
                </pre>

                <div
                  style={{
                    display: 'flex',
                    alignItems: 'center',
                    justifyContent: 'space-between',
                    gap: 8,
                    marginTop: 10,
                    padding: '8px 10px',
                    borderRadius: 8,
                    background: 'var(--bg-canvas)',
                    border: '1px solid var(--border)',
                    fontSize: 12,
                  }}
                >
                  <span>
                    <strong>鍵盤替代捷徑</strong>（設 <code>nina</code> →）：
                    <code>{wikiTemplates?.mobileShortcutText}</code>
                  </span>
                  <button
                    type="button"
                    className="btn-ghost btn-sm"
                    onClick={() =>
                      wikiTemplates &&
                      void copyText(wikiTemplates.mobileShortcutText, '手機鍵盤替換短語')
                    }
                    disabled={!wikiTemplates}
                  >
                    <IconCopy size={12} />
                    複製
                  </button>
                </div>
              </div>

              {/* Remote Server Antigravity Skill */}
              <div className="set-card">
                <div
                  style={{
                    display: 'flex',
                    alignItems: 'center',
                    justifyContent: 'space-between',
                    gap: 8,
                    marginBottom: 6,
                  }}
                >
                  <div className="set-card-title" style={{ marginBottom: 0 }}>
                    遠端 Server Antigravity 共用 Skill（讀寫 <code>04-INBOX-UPDATES/</code>）
                  </div>
                  <button
                    type="button"
                    className="btn-secondary btn-sm"
                    onClick={() =>
                      wikiTemplates &&
                      void copyText(wikiTemplates.remoteSkillMd, '遠端 Server SKILL.md')
                    }
                    disabled={!wikiTemplates}
                  >
                    <IconCopy size={12} />
                    複製 SKILL.md
                  </button>
                </div>
                <p className="set-help" style={{ marginTop: 0 }}>
                  存於遠端 Server 的 <code>~/.gemini/skills/nina-sui-wiki/SKILL.md</code>，讓每台遠端 Antigravity 自動查閱知識庫並以 Append-Only 方式回寫結論。
                </p>
                <pre
                  style={{
                    margin: 0,
                    padding: '10px 12px',
                    borderRadius: 8,
                    background: 'var(--bg-canvas)',
                    border: '1px solid var(--border)',
                    fontSize: 11.5,
                    fontFamily: 'var(--font-mono)',
                    whiteSpace: 'pre-wrap',
                    maxHeight: 200,
                    overflowY: 'auto',
                  }}
                >
                  {wikiTemplates?.remoteSkillMd || '載入範本中...'}
                </pre>
              </div>
            </>
          )}
            </>
          )}
        </div>

        <footer className="modal-foot">
          <div className="modal-foot-path">
            {!canUseDrive
              ? '🔒 請先登入 Google 帳號並授權 Google Drive 權限'
              : activeTab === 'mirror'
                ? '統一同步 nina-sui/{zdoc, wiki-doc, schema} · 嚴格排除 PAT／Secret'
                : '跨端同帳號 Gemini 共享 wiki-doc · 零機敏資料外洩'}
          </div>
          <div className="modal-foot-actions">
            {canUseDrive && activeTab === 'mirror' && plan && (
              <>
                <button
                  type="button"
                  className="btn-secondary btn-sm"
                  onClick={handleOneClickRestoreDrive}
                  disabled={busy || syncingDrive || restoringDrive}
                  title="新電腦或切換裝置時，從 Google Drive 一鍵還原 zdoc 與工作區資料"
                >
                  <IconDownload size={13} />
                  {restoringDrive ? '從雲端還原中...' : '從 Google Drive 還原'}
                </button>
                <button
                  type="button"
                  className="btn-secondary btn-sm"
                  onClick={handleMarkSynced}
                  disabled={busy || syncingDrive || restoringDrive}
                >
                  <IconCheck size={13} />
                  標記已同步
                </button>
                <button
                  type="button"
                  className="btn-primary"
                  onClick={handleOneClickSyncDrive}
                  disabled={syncingDrive || restoringDrive || busy}
                >
                  <IconCloud size={14} />
                  {syncingDrive
                    ? '雲端完整鏡像同步中...'
                    : pendingInScope > 0
                      ? `完整鏡像同步至 Google Drive (${pendingInScope} 異動)`
                      : '完整鏡像比對並同步 Google Drive'}
                </button>
              </>
            )}
            {canUseDrive && activeTab === 'wiki' && (
              <button
                type="button"
                className="btn-primary"
                onClick={handleSyncWiki}
                disabled={syncingWiki || pullingInbox}
              >
                <IconCloud size={14} />
                {syncingWiki ? '同步 nina-sui-wiki 中...' : '立即同步 nina-sui-wiki 至 Drive'}
              </button>
            )}
          </div>
        </footer>
      </div>
    </div>
  );
};
