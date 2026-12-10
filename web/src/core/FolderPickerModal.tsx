import React, { useCallback, useEffect, useState } from 'react';
import type { BrowseFsResponse, MkdirResponse } from '../types/companion';
import {
  IconArrowLeft,
  IconCheck,
  IconChevronRight,
  IconFileText,
  IconFolder,
  IconFolderOpen,
  IconPlus,
  IconX,
} from '../shared/Icons';

interface FolderPickerModalProps {
  open: boolean;
  title: string;
  mode?: 'folder' | 'file';
  initialPath?: string | null;
  initialShowHidden?: boolean;
  onCancel: () => void;
  onSelect: (fullPath: string) => void;
}

function getFileHintTag(name: string): { label: string; cls: string } | null {
  const lower = name.toLowerCase();
  if (lower.endsWith('.pub')) return { label: '公鑰', cls: 'pub' };
  if (lower === 'config' || lower.startsWith('known_hosts') || lower === 'authorized_keys') {
    return { label: '設定', cls: 'cfg' };
  }
  if (
    lower.endsWith('.pem') ||
    lower.endsWith('.key') ||
    lower.startsWith('id_')
  ) {
    return { label: '私鑰', cls: 'key' };
  }
  return null;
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

export const FolderPickerModal: React.FC<FolderPickerModalProps> = ({
  open,
  title,
  mode = 'folder',
  initialPath,
  initialShowHidden = true,
  onCancel,
  onSelect,
}) => {
  const isFileMode = mode === 'file';
  const [data, setData] = useState<BrowseFsResponse | null>(null);
  const [showHidden, setShowHidden] = useState(initialShowHidden);
  const [selectedPath, setSelectedPath] = useState<string>('');
  const [selectedIsFile, setSelectedIsFile] = useState<boolean>(false);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  // Create new folder inside current directory
  const [mkdirOpen, setMkdirOpen] = useState(false);
  const [newDirName, setNewDirName] = useState('');
  const [creating, setCreating] = useState(false);

  const loadDir = useCallback(
    async (targetPath: string | null | undefined, hidden: boolean) => {
      setLoading(true);
      setError(null);
      try {
        const params = new URLSearchParams();
        if (targetPath && targetPath.trim()) params.set('path', targetPath.trim());
        if (hidden) params.set('showHidden', 'true');
        if (isFileMode) params.set('includeFiles', 'true');
        const res = await fetch(`/api/fs/browse?${params.toString()}`);
        if (!res.ok) throw new Error(await readError(res, `HTTP ${res.status}`));
        const json: BrowseFsResponse = await res.json();
        setData(json);
        if (isFileMode) {
          setSelectedPath('');
          setSelectedIsFile(false);
        } else {
          setSelectedPath(json.currentPath);
          setSelectedIsFile(false);
        }
      } catch (err) {
        setError(err instanceof Error ? err.message : '無法讀取目錄清單');
      } finally {
        setLoading(false);
      }
    },
    [isFileMode]
  );

  useEffect(() => {
    if (!open) return;
    setShowHidden(initialShowHidden);
    setMkdirOpen(false);
    setNewDirName('');
    loadDir(initialPath, initialShowHidden);
  }, [open, initialPath, initialShowHidden, loadDir]);

  useEffect(() => {
    if (!open) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.stopPropagation();
        onCancel();
      }
    };
    window.addEventListener('keydown', onKeyDown, true);
    return () => window.removeEventListener('keydown', onKeyDown, true);
  }, [open, onCancel]);

  if (!open) return null;

  const handleToggleHidden = (next: boolean) => {
    setShowHidden(next);
    loadDir(data?.currentPath ?? initialPath, next);
  };

  const handleMkdir = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!data || !newDirName.trim()) return;
    setCreating(true);
    setError(null);
    try {
      const res = await fetch('/api/fs/mkdir', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ parentPath: data.currentPath, name: newDirName.trim() }),
      });
      if (!res.ok) throw new Error(await readError(res, `HTTP ${res.status}`));
      const created: MkdirResponse = await res.json();
      setNewDirName('');
      setMkdirOpen(false);
      await loadDir(created.path, showHidden);
    } catch (err) {
      setError(err instanceof Error ? err.message : '建立資料夾失敗');
    } finally {
      setCreating(false);
    }
  };

  const effectiveSelected = isFileMode
    ? selectedIsFile
      ? selectedPath
      : ''
    : selectedPath || data?.currentPath || '';

  return (
    <div
      className="modal-backdrop picker-backdrop"
      onClick={onCancel}
      role="dialog"
      aria-modal="true"
    >
      <div className="picker-card" onClick={(e) => e.stopPropagation()}>
        <header className="modal-head">
          <div>
            <h3 className="modal-title">{title}</h3>
            <p className="modal-sub">
              {isFileMode
                ? '點選資料夾可進入瀏覽，單擊檔案選取，雙擊檔案即可直接帶入完整路徑'
                : '單擊資料夾選取，雙擊進入子目錄，或點擊快速捷徑切換位置'}
            </p>
          </div>
          <button type="button" className="btn-icon" onClick={onCancel} aria-label="關閉">
            <IconX size={16} />
          </button>
        </header>

        {/* Quick Shortcuts */}
        {data && data.shortcuts.length > 0 && (
          <div className="picker-shortcuts">
            {data.shortcuts.map((sc) => (
              <button
                key={sc.path}
                type="button"
                className={`picker-shortcut-btn ${data.currentPath === sc.path ? 'active' : ''}`}
                onClick={() => loadDir(sc.path, showHidden)}
                title={sc.path}
              >
                <IconFolder size={13} />
                <span>{sc.label}</span>
              </button>
            ))}
          </div>
        )}

        {/* Toolbar: Up + Breadcrumbs + Show Hidden + New Folder */}
        <div className="picker-toolbar">
          <button
            type="button"
            className="btn-secondary btn-sm"
            onClick={() => data?.parentPath && loadDir(data.parentPath, showHidden)}
            disabled={!data?.parentPath || loading}
            title="回到上一層資料夾"
          >
            <IconArrowLeft size={13} />
            上一層
          </button>

          <div className="picker-breadcrumbs" title={data?.currentPath || ''}>
            {data?.breadcrumbs.map((crumb, idx) => (
              <React.Fragment key={crumb.path}>
                {idx > 0 && <IconChevronRight size={12} className="crumb-sep" />}
                <button
                  type="button"
                  className={`picker-crumb-btn ${
                    idx === data.breadcrumbs.length - 1 ? 'current' : ''
                  }`}
                  onClick={() => loadDir(crumb.path, showHidden)}
                >
                  {crumb.name}
                </button>
              </React.Fragment>
            ))}
          </div>

          <label className="picker-hidden-toggle" title="顯示以 . 開頭的隱藏檔案與資料夾（如 .ssh、.gemini）">
            <input
              type="checkbox"
              checked={showHidden}
              onChange={(e) => handleToggleHidden(e.target.checked)}
            />
            <span>{isFileMode ? '顯示隱藏項目' : '顯示隱藏目錄'}</span>
          </label>

          {!isFileMode && (
            <button
              type="button"
              className="btn-secondary btn-sm"
              onClick={() => setMkdirOpen((v) => !v)}
              disabled={!data}
            >
              <IconPlus size={13} />
              新建資料夾
            </button>
          )}
        </div>

        {/* Inline Mkdir Form */}
        {mkdirOpen && data && (
          <form className="picker-mkdir-bar" onSubmit={handleMkdir}>
            <span className="picker-mkdir-label">於目前目錄新建：</span>
            <input
              type="text"
              className="ui-input sm"
              placeholder="輸入新資料夾名稱"
              value={newDirName}
              onChange={(e) => setNewDirName(e.target.value)}
              autoFocus
            />
            <button type="submit" className="btn-primary btn-sm" disabled={creating}>
              {creating ? '建立中...' : '建立並進入'}
            </button>
            <button
              type="button"
              className="btn-ghost btn-sm"
              onClick={() => setMkdirOpen(false)}
            >
              取消
            </button>
          </form>
        )}

        {error && (
          <div style={{ padding: '8px 16px 0' }}>
            <div className="set-alert err">{error}</div>
          </div>
        )}

        {/* Directory Entries List */}
        <div className="picker-list">
          {loading ? (
            <div className="picker-empty">讀取目錄中...</div>
          ) : !data || data.entries.length === 0 ? (
            <div className="picker-empty">
              {isFileMode
                ? '此目錄下沒有檔案或子資料夾，請透過上方捷徑切換至 ~/.ssh 或其他位置。'
                : '此目錄下沒有子資料夾（可直接選擇目前資料夾，或點擊「新建資料夾」）。'}
            </div>
          ) : (
            data.entries.map((entry) => {
              const entryIsFile = entry.kind === 'file';
              const isSelected = selectedPath === entry.path;
              const hintTag = entryIsFile ? getFileHintTag(entry.name) : null;
              return (
                <div
                  key={entry.path}
                  className={`picker-row ${isSelected ? 'selected' : ''} ${
                    entry.isHidden ? 'hidden-dir' : ''
                  }`}
                  onClick={() => {
                    if (isFileMode) {
                      if (entryIsFile) {
                        setSelectedPath(entry.path);
                        setSelectedIsFile(true);
                      } else {
                        loadDir(entry.path, showHidden);
                      }
                    } else {
                      setSelectedPath(entry.path);
                      setSelectedIsFile(false);
                    }
                  }}
                  onDoubleClick={() => {
                    if (entryIsFile) {
                      onSelect(entry.path);
                    } else {
                      loadDir(entry.path, showHidden);
                    }
                  }}
                >
                  <span className="picker-row-ico">
                    {entryIsFile ? (
                      <IconFileText size={16} />
                    ) : isSelected ? (
                      <IconFolderOpen size={16} />
                    ) : (
                      <IconFolder size={16} />
                    )}
                  </span>
                  <div className="picker-row-main">
                    <span className="picker-row-name">
                      {entry.name}
                      {hintTag && (
                        <span className={`picker-file-tag ${hintTag.cls}`}>{hintTag.label}</span>
                      )}
                    </span>
                    <span className="picker-row-fullpath">{entry.path}</span>
                  </div>
                  {!entryIsFile && (
                    <button
                      type="button"
                      className="btn-ghost btn-sm"
                      onClick={(e) => {
                        e.stopPropagation();
                        loadDir(entry.path, showHidden);
                      }}
                      title="進入此資料夾"
                    >
                      進入
                      <IconChevronRight size={13} />
                    </button>
                  )}
                </div>
              );
            })
          )}
        </div>

        {/* Full Selected Path Preview & Confirm Footer */}
        <footer className="picker-foot">
          <div className="picker-selected-box">
            <span className="picker-selected-label">
              {isFileMode ? '已選取檔案路徑' : '完整選取路徑'}
            </span>
            <code className="picker-selected-path">
              {effectiveSelected || (isFileMode ? '（請點選一個私鑰或檔案）' : '')}
            </code>
          </div>
          <div className="modal-foot-actions">
            <button type="button" className="btn-ghost" onClick={onCancel}>
              取消
            </button>
            <button
              type="button"
              className="btn-primary"
              disabled={!effectiveSelected}
              onClick={() => effectiveSelected && onSelect(effectiveSelected)}
            >
              <IconCheck size={14} />
              {isFileMode ? '選擇此檔案' : '選擇此資料夾'}
            </button>
          </div>
        </footer>
      </div>
    </div>
  );
};
