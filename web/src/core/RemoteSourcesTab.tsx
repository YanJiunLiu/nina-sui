import React, { useCallback, useEffect, useState } from 'react';
import type {
  RemoteConnectionTestResult,
  RemoteSourceInput,
  RemoteSourcePublic,
} from '../types/companion';
import { formatShortTime } from '../utils/markdown';
import { FolderPickerModal } from './FolderPickerModal';
import { RemoteFolderPickerModal } from './RemoteFolderPickerModal';
import {
  IconCheck,
  IconEdit,
  IconFolderOpen,
  IconGlobe,
  IconPlus,
  IconRefresh,
  IconTrash,
  IconX,
} from '../shared/Icons';

interface RemoteSourcesTabProps {
  onChanged?: () => void;
}

function emptyDraft(): RemoteSourceInput {
  return {
    name: '',
    host: '',
    port: 22,
    username: null,
    remotePath: '~',
    identityFile: null,
    enabled: true,
  };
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

export const RemoteSourcesTab: React.FC<RemoteSourcesTabProps> = ({ onChanged }) => {
  const [sources, setSources] = useState<RemoteSourcePublic[]>([]);
  const [loading, setLoading] = useState(true);
  const [busyId, setBusyId] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  const [editingId, setEditingId] = useState<string | null>(null);
  const [draft, setDraft] = useState<RemoteSourceInput>(() => emptyDraft());
  const [saving, setSaving] = useState(false);
  const [testing, setTesting] = useState(false);
  const [testResult, setTestResult] = useState<RemoteConnectionTestResult | null>(null);
  const [keyPickerOpen, setKeyPickerOpen] = useState(false);
  const [remoteDirPickerOpen, setRemoteDirPickerOpen] = useState(false);

  const loadSources = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const res = await fetch('/api/remote-sources');
      if (!res.ok) throw new Error(await readError(res, `HTTP ${res.status}`));
      const data = (await res.json()) as { sources: RemoteSourcePublic[] };
      setSources(data.sources ?? []);
    } catch (err) {
      setError(err instanceof Error ? err.message : '載入 SSH 遠端來源失敗');
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    loadSources();
  }, [loadSources]);

  const handleEditSource = (src: RemoteSourcePublic) => {
    setEditingId(src.id);
    setTestResult(null);
    setError(null);
    setNotice(null);
    setDraft({
      id: src.id,
      name: src.name,
      host: src.host,
      port: src.port || 22,
      username: src.username,
      remotePath: src.remotePath,
      identityFile: src.identityFile,
      enabled: src.enabled,
    });
  };

  const handleResetForm = () => {
    setEditingId(null);
    setDraft(emptyDraft());
    setTestResult(null);
  };

  const handleTest = async () => {
    setTesting(true);
    setTestResult(null);
    setError(null);
    try {
      const res = await fetch('/api/remote-sources/test', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(draft),
      });
      const data: RemoteConnectionTestResult = await res.json();
      setTestResult(data);
    } catch (err) {
      setTestResult({
        ok: false,
        kind: 'ssh',
        message: err instanceof Error ? err.message : 'SSH 連線測試發生錯誤',
        fileCount: 0,
        latencyMs: 0,
      });
    } finally {
      setTesting(false);
    }
  };

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    setSaving(true);
    setError(null);
    setNotice(null);
    try {
      const url = editingId
        ? `/api/remote-sources/${encodeURIComponent(editingId)}`
        : '/api/remote-sources';
      const method = editingId ? 'PUT' : 'POST';
      const res = await fetch(url, {
        method,
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(draft),
      });
      if (!res.ok) throw new Error(await readError(res, `HTTP ${res.status}`));
      const saved: RemoteSourcePublic = await res.json();
      setNotice(
        saved.connected
          ? `已儲存並透過 SSH 連線至「${saved.name}」（共 ${saved.fileCount} 個遠端檔案）`
          : `已儲存「${saved.name}」${saved.lastError ? `（目前連線提示：${saved.lastError}）` : ''}`
      );
      handleResetForm();
      await loadSources();
      onChanged?.();
    } catch (err) {
      setError(err instanceof Error ? err.message : '儲存 SSH 遠端來源失敗');
    } finally {
      setSaving(false);
    }
  };

  const handleRefreshOne = async (id: string) => {
    setBusyId(id);
    setError(null);
    try {
      const res = await fetch(`/api/remote-sources/${encodeURIComponent(id)}/refresh`, {
        method: 'POST',
      });
      if (!res.ok) throw new Error(await readError(res, `HTTP ${res.status}`));
      const updated: RemoteSourcePublic = await res.json();
      setSources((prev) => prev.map((s) => (s.id === id ? updated : s)));
      setNotice(
        updated.connected
          ? `已重新掃描「${updated.name}」（共 ${updated.fileCount} 個檔案）`
          : `「${updated.name}」SSH 連線失敗：${updated.lastError || '未知錯誤'}`
      );
      onChanged?.();
    } catch (err) {
      setError(err instanceof Error ? err.message : '重新掃描失敗');
    } finally {
      setBusyId(null);
    }
  };

  const handleToggleEnabled = async (src: RemoteSourcePublic) => {
    setBusyId(src.id);
    setError(null);
    try {
      const payload: RemoteSourceInput = {
        id: src.id,
        name: src.name,
        host: src.host,
        port: src.port || 22,
        username: src.username,
        remotePath: src.remotePath,
        identityFile: src.identityFile,
        enabled: !src.enabled,
      };
      const res = await fetch(`/api/remote-sources/${encodeURIComponent(src.id)}`, {
        method: 'PUT',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(payload),
      });
      if (!res.ok) throw new Error(await readError(res, `HTTP ${res.status}`));
      await loadSources();
      onChanged?.();
    } catch (err) {
      setError(err instanceof Error ? err.message : '更新啟用狀態失敗');
    } finally {
      setBusyId(null);
    }
  };

  const handleDelete = async (src: RemoteSourcePublic) => {
    setBusyId(src.id);
    setError(null);
    try {
      const res = await fetch(`/api/remote-sources/${encodeURIComponent(src.id)}`, {
        method: 'DELETE',
      });
      if (!res.ok) throw new Error(await readError(res, `HTTP ${res.status}`));
      if (editingId === src.id) handleResetForm();
      setNotice(`已移除遠端主機「${src.name}」`);
      await loadSources();
      onChanged?.();
    } catch (err) {
      setError(err instanceof Error ? err.message : '移除失敗');
    } finally {
      setBusyId(null);
    }
  };

  return (
    <>
      {error && <div className="set-alert err">{error}</div>}
      {notice && <div className="set-alert ok">{notice}</div>}

      {/* Configured Multi-Host SSH List */}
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
            SSH 遠端主機 ({sources.length})
          </div>
          <button
            type="button"
            className="btn-ghost btn-sm"
            onClick={loadSources}
            disabled={loading}
          >
            <IconRefresh size={12} />
            重整
          </button>
        </div>

        {loading && sources.length === 0 ? (
          <div className="set-help">載入中...</div>
        ) : sources.length === 0 ? (
          <div className="remote-empty-box">
            <IconGlobe size={18} />
            <span>尚無 SSH 遠端連線</span>
          </div>
        ) : (
          <div className="remote-source-list">
            {sources.map((src) => (
              <div
                key={src.id}
                className={`remote-source-card ${!src.enabled ? 'disabled' : ''}`}
              >
                <div className="remote-source-top">
                  <div className="remote-source-title-row">
                    <input
                      type="checkbox"
                      checked={src.enabled}
                      disabled={busyId === src.id}
                      onChange={() => handleToggleEnabled(src)}
                      title={src.enabled ? '停用此連線' : '啟用此連線'}
                    />
                    <span
                      className={`status-dot ${
                        !src.enabled ? 'idle' : src.connected ? 'done' : 'error'
                      }`}
                    />
                    <strong className="remote-source-name">{src.name}</strong>
                    <span className="remote-kind-pill ssh">SSH</span>
                    {src.identityFile && <span className="remote-auth-pill">指定金鑰</span>}
                  </div>
                  <div className="remote-source-actions">
                    <button
                      type="button"
                      className="btn-icon sm"
                      onClick={() => handleRefreshOne(src.id)}
                      disabled={busyId === src.id || !src.enabled}
                      title="立即透過 SSH 重新掃描遠端目錄"
                    >
                      <IconRefresh size={13} />
                    </button>
                    <button
                      type="button"
                      className="btn-icon sm"
                      onClick={() => handleEditSource(src)}
                      title="編輯 SSH 連線設定"
                    >
                      <IconEdit size={13} />
                    </button>
                    <button
                      type="button"
                      className="btn-icon sm"
                      onClick={() => handleDelete(src)}
                      disabled={busyId === src.id}
                      title="移除此遠端主機"
                    >
                      <IconTrash size={13} />
                    </button>
                  </div>
                </div>

                <div className="remote-source-meta">
                  <code className="full-path-text">{src.endpointDisplay}</code>
                </div>

                <div className="remote-source-status-row">
                  {src.enabled ? (
                    src.connected ? (
                      <span className="remote-status-ok">
                        SSH 已連線 · {src.fileCount} 個檔案
                        {src.lastSyncedAt ? ` · 更新於 ${formatShortTime(src.lastSyncedAt)}` : ''}
                      </span>
                    ) : (
                      <span className="remote-status-err">
                        {src.lastError || '尚未連線（請點右上角重新掃描）'}
                      </span>
                    )
                  ) : (
                    <span className="remote-status-muted">已停用</span>
                  )}
                </div>
              </div>
            ))}
          </div>
        )}
      </div>

      {/* Add / Edit SSH Connection Form */}
      <form className="set-card" onSubmit={handleSubmit}>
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
            {editingId ? `編輯（${editingId}）` : '新增 SSH 遠端目錄'}
          </div>
          {editingId && (
            <button type="button" className="btn-ghost btn-sm" onClick={handleResetForm}>
              <IconX size={12} />
              取消
            </button>
          )}
        </div>

        <div className="remote-form-grid">
          <div className="set-field">
            <label className="set-label">名稱 *</label>
            <input
              type="text"
              className="ui-input sm"
              placeholder="例如：Linux Server"
              value={draft.name}
              onChange={(e) => setDraft({ ...draft, name: e.target.value })}
              required
            />
          </div>

          <div className="set-field">
            <label className="set-label">主機（Host / IP）*</label>
            <input
              type="text"
              className="ui-input sm mono"
              placeholder="192.168.1.50 或 ssh-alias"
              value={draft.host}
              onChange={(e) => setDraft({ ...draft, host: e.target.value })}
              required
            />
          </div>

          <div className="set-field">
            <label className="set-label">帳號（選填）</label>
            <input
              type="text"
              className="ui-input sm mono"
              placeholder="選填"
              value={draft.username ?? ''}
              onChange={(e) => setDraft({ ...draft, username: e.target.value || null })}
            />
          </div>

          <div className="set-field">
            <label className="set-label">Port</label>
            <input
              type="number"
              min={1}
              max={65535}
              className="ui-input sm mono"
              value={draft.port}
              onChange={(e) =>
                setDraft({
                  ...draft,
                  port: Math.max(1, Math.min(65535, Number(e.target.value) || 22)),
                })
              }
            />
          </div>

          <div className="set-field remote-field-full">
            <label className="set-label">顯示資料夾層級 *</label>
            <div className="set-path-picker-row">
              <input
                type="text"
                className="ui-input sm mono"
                placeholder="~ 或點擊右側視窗選擇資料夾"
                value={draft.remotePath}
                onChange={(e) => setDraft({ ...draft, remotePath: e.target.value })}
                required
              />
              <button
                type="button"
                className="btn-secondary btn-sm"
                disabled={!draft.host.trim()}
                onClick={() => setRemoteDirPickerOpen(true)}
                title={draft.host.trim() ? '開啟遠端資料夾瀏覽視窗' : '請先填寫主機 Host / IP'}
              >
                <IconFolderOpen size={13} />
                瀏覽遠端資料夾
              </button>
            </div>
          </div>

          <div className="set-field remote-field-full">
            <label className="set-label">SSH 私鑰（選填）</label>
            <div className="set-path-picker-row">
              <input
                type="text"
                className="ui-input sm mono"
                placeholder="留空自動使用 ssh-agent"
                value={draft.identityFile ?? ''}
                onChange={(e) => setDraft({ ...draft, identityFile: e.target.value || null })}
                title={draft.identityFile ?? ''}
              />
              <button
                type="button"
                className="btn-secondary btn-sm"
                onClick={() => setKeyPickerOpen(true)}
              >
                <IconFolderOpen size={13} />
                選擇私鑰
              </button>
              {draft.identityFile && (
                <button
                  type="button"
                  className="btn-ghost btn-sm"
                  onClick={() => setDraft({ ...draft, identityFile: null })}
                  title="清除指定私鑰，改回自動使用 ssh-agent"
                >
                  清除
                </button>
              )}
            </div>
          </div>
        </div>

        {testResult && (
          <div className={`set-alert ${testResult.ok ? 'ok' : 'err'}`} style={{ marginTop: 8 }}>
            <strong>{testResult.ok ? '測試成功' : '測試失敗'}</strong>
            {testResult.latencyMs > 0 ? ` (${testResult.latencyMs}ms)` : ''}：{testResult.message}
          </div>
        )}

        <div className="remote-form-actions">
          <button
            type="button"
            className="btn-secondary btn-sm"
            onClick={handleTest}
            disabled={testing || saving}
          >
            <IconGlobe size={13} />
            {testing ? '測試 SSH 連線中...' : '測試 SSH 連線'}
          </button>
          <button type="submit" className="btn-primary btn-sm" disabled={saving || testing}>
            {editingId ? <IconCheck size={13} /> : <IconPlus size={13} />}
            {saving ? '連線並儲存中...' : editingId ? '更新 SSH 設定' : '新增並連線'}
          </button>
        </div>
      </form>

      {/* Visual SSH Private Key File Picker Modal */}
      <FolderPickerModal
        open={keyPickerOpen}
        mode="file"
        title="選擇 SSH 私鑰檔案"
        initialPath={draft.identityFile || '~/.ssh'}
        initialShowHidden={true}
        onCancel={() => setKeyPickerOpen(false)}
        onSelect={(pickedFile) => {
          setDraft((curr) => ({ ...curr, identityFile: pickedFile }));
          setKeyPickerOpen(false);
        }}
      />

      {/* Visual Remote SSH Folder Layer Picker Modal */}
      <RemoteFolderPickerModal
        open={remoteDirPickerOpen}
        target={
          remoteDirPickerOpen
            ? {
                sourceId: editingId || undefined,
                host: draft.host.trim(),
                port: draft.port || 22,
                username: draft.username,
                identityFile: draft.identityFile,
                initialPath: draft.remotePath || '~',
                title: `選擇遠端目錄層級（${draft.host || editingId}）`,
              }
            : null
        }
        onCancel={() => setRemoteDirPickerOpen(false)}
        onSelect={(pickedPath) => {
          setDraft((curr) => ({ ...curr, remotePath: pickedPath }));
          setRemoteDirPickerOpen(false);
        }}
      />
    </>
  );
};
