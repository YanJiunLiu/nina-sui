import React, { useCallback, useEffect, useState } from 'react';
import {
  IconArrowLeft,
  IconCheck,
  IconChevronRight,
  IconFolder,
  IconFolderOpen,
  IconGlobe,
  IconX,
} from '../shared/Icons';

export interface RemoteFolderPickerTarget {
  sourceId?: string;
  host?: string;
  port?: number;
  username?: string | null;
  identityFile?: string | null;
  initialPath?: string | null;
  title?: string;
}

interface RemoteBrowseBreadcrumb {
  name: string;
  path: string;
}

interface RemoteBrowseEntry {
  name: string;
  path: string;
  isHidden: boolean;
}

interface RemoteBrowseResponse {
  currentPath: string;
  parentPath: string | null;
  homePath: string | null;
  breadcrumbs: RemoteBrowseBreadcrumb[];
  entries: RemoteBrowseEntry[];
}

interface RemoteFolderPickerModalProps {
  open: boolean;
  target: RemoteFolderPickerTarget | null;
  onCancel: () => void;
  onSelect: (fullPath: string) => void;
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

export const RemoteFolderPickerModal: React.FC<RemoteFolderPickerModalProps> = ({
  open,
  target,
  onCancel,
  onSelect,
}) => {
  const [data, setData] = useState<RemoteBrowseResponse | null>(null);
  const [showHidden, setShowHidden] = useState(false);
  const [selectedPath, setSelectedPath] = useState('');
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const loadDir = useCallback(
    async (pathToOpen: string | null | undefined, hidden: boolean) => {
      if (!target) return;
      setLoading(true);
      setError(null);
      try {
        const res = await fetch('/api/remote-sources/browse', {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({
            sourceId: target.sourceId || null,
            host: target.host || null,
            port: target.port || 22,
            username: target.username || null,
            identityFile: target.identityFile || null,
            path: pathToOpen && pathToOpen.trim() ? pathToOpen.trim() : '~',
            showHidden: hidden,
          }),
        });
        if (!res.ok) throw new Error(await readErr(res, `HTTP ${res.status}`));
        const payload: RemoteBrowseResponse = await res.json();
        setData(payload);
        setSelectedPath(payload.currentPath);
      } catch (err) {
        setError(err instanceof Error ? err.message : '無法連線瀏覽遠端目錄');
      } finally {
        setLoading(false);
      }
    },
    [target]
  );

  useEffect(() => {
    if (!open || !target) return;
    setData(null);
    setSelectedPath(target.initialPath || '~');
    void loadDir(target.initialPath || '~', showHidden);
  }, [open, target]); // eslint-disable-line react-hooks/exhaustive-deps

  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.stopPropagation();
        onCancel();
      }
    };
    window.addEventListener('keydown', onKey, true);
    return () => window.removeEventListener('keydown', onKey, true);
  }, [open, onCancel]);

  if (!open || !target) return null;

  const effectiveSelected = selectedPath || data?.currentPath || '';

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
            <h3 className="modal-title">{target.title || '選擇遠端顯示資料夾'}</h3>
            <p className="modal-sub">單擊選取層級，雙擊或點「進入」瀏覽下層目錄</p>
          </div>
          <button type="button" className="btn-icon" onClick={onCancel} aria-label="關閉">
            <IconX size={16} />
          </button>
        </header>

        {/* Quick Home / Root Shortcuts */}
        <div className="picker-shortcuts">
          {data?.homePath && (
            <button
              type="button"
              className={`picker-shortcut-btn ${data.currentPath === data.homePath ? 'active' : ''}`}
              onClick={() => void loadDir(data.homePath, showHidden)}
            >
              <IconGlobe size={13} />
              <span>家目錄 (~)</span>
            </button>
          )}
          <button
            type="button"
            className={`picker-shortcut-btn ${data?.currentPath === '/' ? 'active' : ''}`}
            onClick={() => void loadDir('/', showHidden)}
          >
            <IconFolder size={13} />
            <span>根目錄 (/)</span>
          </button>
        </div>

        <div className="picker-toolbar">
          <button
            type="button"
            className="btn-secondary btn-sm"
            onClick={() => data?.parentPath && void loadDir(data.parentPath, showHidden)}
            disabled={!data?.parentPath || loading}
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
                  onClick={() => void loadDir(crumb.path, showHidden)}
                >
                  {crumb.name}
                </button>
              </React.Fragment>
            ))}
          </div>

          <label className="picker-hidden-toggle">
            <input
              type="checkbox"
              checked={showHidden}
              onChange={(e) => {
                const next = e.target.checked;
                setShowHidden(next);
                void loadDir(data?.currentPath ?? target.initialPath, next);
              }}
            />
            <span>顯示隱藏目錄</span>
          </label>
        </div>

        {error && (
          <div style={{ padding: '8px 16px 0' }}>
            <div className="set-alert err">{error}</div>
          </div>
        )}

        <div className="picker-list">
          {loading ? (
            <div className="picker-empty">透過 SSH 讀取遠端目錄中...</div>
          ) : !data || data.entries.length === 0 ? (
            <div className="picker-empty">此層沒有子資料夾，可直接選取目前路徑。</div>
          ) : (
            data.entries.map((entry) => {
              const isSelected = selectedPath === entry.path;
              return (
                <div
                  key={entry.path}
                  className={`picker-row ${isSelected ? 'selected' : ''} ${
                    entry.isHidden ? 'hidden-dir' : ''
                  }`}
                  onClick={() => setSelectedPath(entry.path)}
                  onDoubleClick={() => void loadDir(entry.path, showHidden)}
                >
                  <span className="picker-row-ico">
                    {isSelected ? <IconFolderOpen size={16} /> : <IconFolder size={16} />}
                  </span>
                  <div className="picker-row-main">
                    <span className="picker-row-name">{entry.name}</span>
                    <span className="picker-row-fullpath">{entry.path}</span>
                  </div>
                  <button
                    type="button"
                    className="btn-ghost btn-sm"
                    onClick={(e) => {
                      e.stopPropagation();
                      void loadDir(entry.path, showHidden);
                    }}
                  >
                    進入
                    <IconChevronRight size={13} />
                  </button>
                </div>
              );
            })
          )}
        </div>

        <footer className="picker-foot">
          <div className="picker-selected-box">
            <span className="picker-selected-label">已選取遠端層級</span>
            <code className="picker-selected-path">{effectiveSelected}</code>
          </div>
          <div className="modal-foot-actions">
            <button type="button" className="btn-ghost" onClick={onCancel}>
              取消
            </button>
            <button
              type="button"
              className="btn-primary"
              disabled={!effectiveSelected || loading}
              onClick={() => effectiveSelected && onSelect(effectiveSelected)}
            >
              <IconCheck size={14} />
              套用此層目錄
            </button>
          </div>
        </footer>
      </div>
    </div>
  );
};
