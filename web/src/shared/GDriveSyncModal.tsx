import React, { useCallback, useEffect, useRef, useState } from 'react';
import type {
  GDriveSyncPlan,
  GoogleAuthStatusPublic,
  GoogleDriveSyncProgress,
  McpSyncRunResult,
} from '../types/companion';
import { formatShortTime } from '../utils/markdown';
import { evaluateGoogleFeature } from '../utils/googleGuard';
import { IconCloud, IconDownload, IconRefresh, IconSave, IconX } from './Icons';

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
  const [plan, setPlan] = useState<GDriveSyncPlan | null>(null);
  const [loading, setLoading] = useState(false);
  const [saving, setSaving] = useState(false);
  const [uploading, setUploading] = useState(false);
  const [downloading, setDownloading] = useState(false);
  const [progress, setProgress] = useState<GoogleDriveSyncProgress | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  const [remoteName, setRemoteName] = useState('nina-sui');
  const [remoteId, setRemoteId] = useState('');
  const [localDir, setLocalDir] = useState('');

  const pollRef = useRef<number | null>(null);
  const running = uploading || downloading;
  const driveGuard = evaluateGoogleFeature(googleAuth, 'drive');
  const canUseDrive = driveGuard.allowed;

  useEffect(() => {
    if (!open || !running) {
      if (pollRef.current) {
        window.clearInterval(pollRef.current);
        pollRef.current = null;
      }
      return;
    }
    const poll = async () => {
      try {
        const res = await fetch('/api/gdrive/sync/progress');
        if (res.ok) setProgress(await res.json());
      } catch {
        // ignore
      }
    };
    void poll();
    pollRef.current = window.setInterval(() => void poll(), 350);
    return () => {
      if (pollRef.current) {
        window.clearInterval(pollRef.current);
        pollRef.current = null;
      }
    };
  }, [open, running]);

  const loadPlan = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const res = await fetch('/api/gdrive/plan');
      if (!res.ok) throw new Error(await readError(res, `HTTP ${res.status}`));
      const data: GDriveSyncPlan = await res.json();
      setPlan(data);
      setRemoteName(data.remoteFolderName || data.defaultRemoteFolderName || 'nina-sui');
      setRemoteId(data.remoteFolderId || '');
      setLocalDir(data.localSyncDir || data.defaultLocalSyncDir || '');
      onPlanUpdated?.(data);
    } catch (err) {
      setError(err instanceof Error ? err.message : '無法讀取同步狀態');
    } finally {
      setLoading(false);
    }
  }, [onPlanUpdated]);

  useEffect(() => {
    if (!open) return;
    setNotice(null);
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

  const savePaths = async (e?: React.FormEvent): Promise<boolean> => {
    e?.preventDefault();
    setSaving(true);
    setError(null);
    try {
      const res = await fetch('/api/gdrive/config', {
        method: 'PUT',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          remoteFolderName: remoteName.trim() || plan?.defaultRemoteFolderName || 'nina-sui',
          remoteFolderId: remoteId.trim() || null,
          localSyncDir: localDir.trim(),
        }),
      });
      if (!res.ok) throw new Error(await readError(res, `HTTP ${res.status}`));
      const updated: GDriveSyncPlan = await res.json();
      setPlan(updated);
      setRemoteName(updated.remoteFolderName || 'nina-sui');
      setRemoteId(updated.remoteFolderId || '');
      setLocalDir(updated.localSyncDir || updated.defaultLocalSyncDir || '');
      onPlanUpdated?.(updated);
      if (e) {
        setNotice('已儲存同步路徑');
        onNotify('已更新 Drive 同步路徑');
      }
      return true;
    } catch (err) {
      setError(err instanceof Error ? err.message : '儲存路徑失敗');
      return false;
    } finally {
      setSaving(false);
    }
  };

  const handleResetDefaults = () => {
    setRemoteName(plan?.defaultRemoteFolderName || 'nina-sui');
    setRemoteId('');
    setLocalDir(plan?.defaultLocalSyncDir || '');
  };

  const handleBidirectionalSync = async () => {
    if (running) return;
    const saved = await savePaths();
    if (!saved) return;
    setUploading(true);
    setError(null);
    setNotice(null);
    const controller = new AbortController();
    const timer = window.setTimeout(() => controller.abort(), 260_000);
    try {
      const res = await fetch('/api/mcp/sync/gdrive-bidirectional', {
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
        const msg = data.message || `同步失敗（HTTP ${res.status}）`;
        setError(msg);
        onNotify(msg, true);
      } else {
        const msg = data.message || '已完成 Google Drive 雙向同步';
        setNotice(msg);
        onNotify(msg);
        void loadPlan();
        onSyncedOrRestored?.();
      }
    } catch (err) {
      const isAbort = err instanceof DOMException && err.name === 'AbortError';
      const msg = isAbort ? '同步逾時，請稍後重試' : err instanceof Error ? err.message : '同步失敗';
      setError(msg);
      onNotify(msg, true);
    } finally {
      window.clearTimeout(timer);
      setUploading(false);
    }
  };

  const handleUpload = async () => {
    if (running) return;
    const saved = await savePaths();
    if (!saved) return;
    setUploading(true);
    setError(null);
    setNotice(null);
    const controller = new AbortController();
    const timer = window.setTimeout(() => controller.abort(), 260_000);
    try {
      const res = await fetch('/api/mcp/sync/gdrive', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ groups: null }),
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
        const msg = data.message || `上傳失敗（HTTP ${res.status}）`;
        setError(msg);
        onNotify(msg, true);
      } else {
        const msg = data.message || '已上傳靜態資料至 Google Drive';
        setNotice(msg);
        onNotify(msg);
        void loadPlan();
        onSyncedOrRestored?.();
      }
    } catch (err) {
      const isAbort = err instanceof DOMException && err.name === 'AbortError';
      const msg = isAbort ? '上傳逾時，請稍後重試' : err instanceof Error ? err.message : '上傳失敗';
      setError(msg);
      onNotify(msg, true);
    } finally {
      window.clearTimeout(timer);
      setUploading(false);
    }
  };

  const handleDownload = async () => {
    if (running) return;
    const saved = await savePaths();
    if (!saved) return;
    if (!window.confirm(`確定從 Google Drive「${remoteName}」下載靜態資料至本機目錄？\n（本機既有檔案將自動備份，不會覆蓋 PAT 金鑰）`)) {
      return;
    }
    setDownloading(true);
    setError(null);
    setNotice(null);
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
        const msg = data.message || `下載失敗（HTTP ${res.status}）`;
        setError(msg);
        onNotify(msg, true);
      } else {
        const msg = data.message || '已從 Google Drive 下載靜態資料';
        setNotice(msg);
        onNotify(msg);
        void loadPlan();
        onSyncedOrRestored?.();
      }
    } catch (err) {
      const isAbort = err instanceof DOMException && err.name === 'AbortError';
      const msg = isAbort ? '下載逾時，請稍後重試' : err instanceof Error ? err.message : '下載失敗';
      setError(msg);
      onNotify(msg, true);
    } finally {
      window.clearTimeout(timer);
      setDownloading(false);
    }
  };

  const pendingFiles = (plan?.groups ?? [])
    .flatMap((g) => g.files)
    .filter((f) => f.status !== 'synced');

  return (
    <div className="modal-backdrop" onClick={onClose} role="dialog" aria-modal="true">
      <div
        className="modal-card gdrive-modal"
        style={{ width: 'min(580px, 92vw)' }}
        onClick={(e) => e.stopPropagation()}
      >
        <header className="modal-head">
          <div>
            <h2 className="modal-title" style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
              <IconCloud size={17} />
              Google Drive 同步
            </h2>
            <p className="modal-sub">同步靜態資料（zdoc / wiki-doc / schema / vault）</p>
          </div>
          <button type="button" className="btn-icon" onClick={onClose} aria-label="關閉">
            <IconX size={16} />
          </button>
        </header>

        <div className="modal-body">
          {!canUseDrive ? (
            <div className="google-lock-box" style={{ margin: '8px 0' }}>
              <strong>{driveGuard.title}</strong>
              <p>{driveGuard.reason}</p>
              <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap' }}>
                {driveGuard.layer === 'api_disabled' && driveGuard.activationUrl && (
                  <a
                    href={driveGuard.activationUrl}
                    target="_blank"
                    rel="noreferrer"
                    className="btn-primary btn-sm"
                    style={{ textDecoration: 'none' }}
                  >
                    前往 GCP 開啟 Drive API ↗
                  </a>
                )}
                <button
                  type="button"
                  className={driveGuard.layer === 'api_disabled' ? 'btn-secondary btn-sm' : 'btn-primary btn-sm'}
                  onClick={() => {
                    onClose();
                    onOpenGoogleSettings?.();
                  }}
                >
                  前往設定檢查
                </button>
              </div>
            </div>
          ) : (
            <>
              {running && (
                <div className="nina-live-progress-card" role="status" aria-live="polite">
                  <div className="nina-live-progress-head">
                    <strong>
                      {progress?.stage || (uploading ? '上傳中...' : '下載中...')}
                      {progress?.currentItem ? ` · ${progress.currentItem}` : ''}
                    </strong>
                    <span className="mono">
                      {progress?.percent ?? 12}%（{progress?.elapsedSecs ?? 0}s）
                    </span>
                  </div>
                  <div className="nina-live-progress-track">
                    <div
                      className="nina-live-progress-fill"
                      style={{ width: `${Math.max(8, progress?.percent ?? 12)}%` }}
                    />
                  </div>
                </div>
              )}

              {error && <div className="set-alert err">{error}</div>}
              {notice && <div className="set-alert ok">{notice}</div>}

              {/* 精簡同步路徑設定（雲端預設值 + 本機預設值，皆可修改） */}
              <form className="set-card" onSubmit={savePaths}>
                <div
                  style={{
                    display: 'flex',
                    alignItems: 'center',
                    justifyContent: 'space-between',
                    gap: 8,
                  }}
                >
                  <div className="set-card-title" style={{ marginBottom: 0 }}>
                    同步位置
                  </div>
                  <button
                    type="button"
                    className="btn-ghost btn-sm"
                    onClick={handleResetDefaults}
                    disabled={saving || running}
                  >
                    恢復預設
                  </button>
                </div>

                <div className="set-field" style={{ marginBottom: 0 }}>
                  <label className="set-label">
                    上傳至 Drive（預設：{plan?.defaultRemoteFolderName || 'nina-sui'}）
                  </label>
                  <div style={{ display: 'flex', gap: 6 }}>
                    <input
                      type="text"
                      className="ui-input sm mono"
                      style={{ flex: 1 }}
                      value={remoteName}
                      onChange={(e) => setRemoteName(e.target.value)}
                      placeholder="nina-sui"
                    />
                    <input
                      type="text"
                      className="ui-input sm mono"
                      style={{ width: 150 }}
                      value={remoteId}
                      onChange={(e) => setRemoteId(e.target.value)}
                      placeholder="Folder ID（選填）"
                    />
                  </div>
                </div>

                <div className="set-field" style={{ marginBottom: 0 }}>
                  <label className="set-label">
                    下載至本機（預設：{plan?.defaultLocalSyncDir || 'nina-sui-data'}）
                  </label>
                  <input
                    type="text"
                    className="ui-input sm mono"
                    value={localDir}
                    onChange={(e) => setLocalDir(e.target.value)}
                    placeholder={plan?.defaultLocalSyncDir || '/data/nina-sui-data'}
                  />
                  {plan?.inDocker && (
                    <div style={{ fontSize: 11.5, color: 'var(--ink-3)', marginTop: 4 }}>
                      Docker 模式：建議保持 <code>/data/nina-sui-data</code>（對應{' '}
                      <code>docker-compose.yaml</code> 的 <code>NINA_DATA_HOST_DIR</code> 掛載）
                    </div>
                  )}
                </div>

                <div style={{ display: 'flex', justifyContent: 'flex-end' }}>
                  <button
                    type="submit"
                    className="btn-secondary btn-sm"
                    disabled={saving || running}
                  >
                    <IconSave size={12} />
                    {saving ? '儲存中...' : '儲存路徑'}
                  </button>
                </div>
              </form>

              {/* 精簡檔案狀態列 */}
              <div className="set-card">
                <div
                  style={{
                    display: 'flex',
                    alignItems: 'center',
                    justifyContent: 'space-between',
                    gap: 8,
                  }}
                >
                  <div style={{ fontSize: 12.5, color: 'var(--ink-2)' }}>
                    共 <strong>{plan?.totalFiles ?? 0}</strong> 檔 ·{' '}
                    <strong>{plan?.pendingCount ?? 0}</strong> 項待上傳
                    {plan?.lastSyncedAt && <> · 上次同步 {formatShortTime(plan.lastSyncedAt)}</>}
                  </div>
                  <button
                    type="button"
                    className="btn-ghost btn-sm"
                    onClick={() => void loadPlan()}
                    disabled={loading || running}
                  >
                    <IconRefresh size={12} />
                    重新整理
                  </button>
                </div>

                {pendingFiles.length > 0 && (
                  <div className="gdrive-file-list" style={{ maxHeight: 140 }}>
                    {pendingFiles.map((f) => (
                      <div key={f.relativePath} className={`gdrive-file-row ${f.status}`}>
                        <span className={`gdrive-status-pill ${f.status}`}>
                          {f.status === 'new' ? '新增' : '修改'}
                        </span>
                        <span className="gdrive-file-path" title={f.physicalPath}>
                          {f.virtualPath}
                        </span>
                      </div>
                    ))}
                  </div>
                )}
              </div>
            </>
          )}
        </div>

        <footer className="modal-foot">
          <div className="modal-foot-path">
            {canUseDrive ? `Drive/${remoteName || 'nina-sui'} ⇄ 本機資料夾（含客製化分頁與歷史紀錄）` : '🔒 尚未授權 Drive'}
          </div>
          <div className="modal-foot-actions">
            {canUseDrive && (
              <>
                <button
                  type="button"
                  className="btn-primary btn-sm"
                  onClick={handleBidirectionalSync}
                  disabled={running || saving}
                  title="合併下載與上傳：自動拉取雲端最新資料並上傳本機更新（零空資料夾）"
                >
                  <IconCloud size={13} />
                  {running ? '同步 Drive 中...' : '同步 Drive'}
                </button>
                <button
                  type="button"
                  className="btn-ghost btn-sm"
                  onClick={handleDownload}
                  disabled={running || saving}
                  title="進階：僅從雲端下載還原"
                >
                  <IconDownload size={12} />
                  僅下載
                </button>
                <button
                  type="button"
                  className="btn-ghost btn-sm"
                  onClick={handleUpload}
                  disabled={running || saving}
                  title="進階：僅上傳本機至雲端"
                >
                  僅上傳
                </button>
              </>
            )}
          </div>
        </footer>
      </div>
    </div>
  );
};
