import React, { useCallback, useEffect, useRef, useState } from 'react';
import { IconCloud, IconFolderOpen, IconPresentation, IconRefresh, IconSearch, IconUpload, IconX } from './Icons';

export interface GoogleSlidesFileItem {
  id: string;
  name: string;
  mimeType: string;
  webViewLink: string;
  modifiedTime?: string | null;
  isGoogleSlides: boolean;
}

interface LocalTemplateItem {
  name: string;
  path: string;
  size: number;
}

export interface PickedSlideTarget {
  source: 'google' | 'local';
  label: string;
  value: string;
  id?: string;
}

interface SlidesPickerModalProps {
  open: boolean;
  title: string;
  onSelect: (picked: PickedSlideTarget) => void;
  onClose: () => void;
}

export const SlidesPickerModal: React.FC<SlidesPickerModalProps> = ({
  open,
  title,
  onSelect,
  onClose,
}) => {
  const [tab, setTab] = useState<'google' | 'local'>('google');
  const [query, setQuery] = useState('');
  const [googleFiles, setGoogleFiles] = useState<GoogleSlidesFileItem[]>([]);
  const [loadingGoogle, setLoadingGoogle] = useState(false);
  const [googleErr, setGoogleErr] = useState<string | null>(null);

  const [localTemplates, setLocalTemplates] = useState<LocalTemplateItem[]>([]);
  const [loadingLocal, setLoadingLocal] = useState(false);
  const [uploadingLocal, setUploadingLocal] = useState(false);
  const [localErr, setLocalErr] = useState<string | null>(null);
  const fileInputRef = useRef<HTMLInputElement | null>(null);

  const loadGoogleSlides = useCallback(async (q?: string) => {
    setLoadingGoogle(true);
    setGoogleErr(null);
    try {
      const qs = q && q.trim() ? `?q=${encodeURIComponent(q.trim())}` : '';
      const res = await fetch(`/api/google/slides/list${qs}`);
      if (!res.ok) {
        const txt = await res.text();
        throw new Error(txt || `HTTP ${res.status}`);
      }
      const data = (await res.json()) as { files?: GoogleSlidesFileItem[] };
      setGoogleFiles(data.files ?? []);
    } catch (err) {
      setGoogleErr(err instanceof Error ? err.message : '無法讀取 Google 簡報');
    } finally {
      setLoadingGoogle(false);
    }
  }, []);

  const loadLocalTemplates = useCallback(async () => {
    setLoadingLocal(true);
    setLocalErr(null);
    try {
      const res = await fetch('/api/calendar/slides/local-templates');
      if (!res.ok) throw new Error(`HTTP ${res.status}`);
      const data = (await res.json()) as { files?: LocalTemplateItem[] };
      setLocalTemplates(data.files ?? []);
    } catch (err) {
      setLocalErr(err instanceof Error ? err.message : '無法讀取已上傳模板');
    } finally {
      setLoadingLocal(false);
    }
  }, []);

  useEffect(() => {
    if (!open) return;
    if (tab === 'google') {
      void loadGoogleSlides(query);
    } else {
      void loadLocalTemplates();
    }
  }, [open, tab]); // eslint-disable-line react-hooks/exhaustive-deps

  const handleLocalFileChosen = async (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    e.target.value = '';
    if (!file) return;
    setUploadingLocal(true);
    setLocalErr(null);
    try {
      const dataUrl = await new Promise<string>((resolve, reject) => {
        const reader = new FileReader();
        reader.onload = () => resolve(String(reader.result || ''));
        reader.onerror = () => reject(new Error('讀取本機檔案失敗'));
        reader.readAsDataURL(file);
      });
      const res = await fetch('/api/calendar/slides/upload-local', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          fileName: file.name,
          contentBase64: dataUrl,
        }),
      });
      const data = (await res.json().catch(() => ({}))) as {
        ok?: boolean;
        name?: string;
        path?: string;
        error?: string;
      };
      if (!res.ok || !data.ok || !data.path) {
        throw new Error(data.error || `上傳失敗（HTTP ${res.status}）`);
      }
      onSelect({
        source: 'local',
        label: data.name || file.name,
        value: data.path,
      });
      onClose();
    } catch (err) {
      setLocalErr(err instanceof Error ? err.message : '上傳本機簡報失敗');
    } finally {
      setUploadingLocal(false);
    }
  };

  if (!open) return null;

  return (
    <div
      className="modal-backdrop"
      onClick={onClose}
      role="dialog"
      aria-modal="true"
      style={{ zIndex: 1500 }}
    >
      <div
        className="modal-card"
        style={{ maxWidth: 640, width: '92vw', maxHeight: '80vh', display: 'flex', flexDirection: 'column' }}
        onClick={(e) => e.stopPropagation()}
      >
        <header className="modal-head">
          <h3 className="modal-title" style={{ display: 'inline-flex', alignItems: 'center', gap: 7 }}>
            <IconPresentation size={15} />
            {title}
          </h3>
          <button type="button" className="btn-icon sm" onClick={onClose} aria-label="關閉">
            <IconX size={15} />
          </button>
        </header>

        <nav className="modal-tabs" style={{ padding: '0 16px' }}>
          <button
            type="button"
            className={`modal-tab ${tab === 'google' ? 'active' : ''}`}
            onClick={() => setTab('google')}
          >
            <IconCloud size={13} />
            Google 簡報
          </button>
          <button
            type="button"
            className={`modal-tab ${tab === 'local' ? 'active' : ''}`}
            onClick={() => setTab('local')}
          >
            <IconFolderOpen size={13} />
            本機檔案
          </button>
        </nav>

        <div className="modal-body" style={{ flex: 1, overflowY: 'auto', padding: 16 }}>
          {tab === 'google' ? (
            <div style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
              <div style={{ display: 'flex', gap: 8 }}>
                <input
                  type="text"
                  className="ui-input sm"
                  value={query}
                  onChange={(e) => setQuery(e.target.value)}
                  onKeyDown={(e) => {
                    if (e.key === 'Enter') void loadGoogleSlides(query);
                  }}
                  placeholder="搜尋簡報名稱…"
                />
                <button
                  type="button"
                  className="btn-secondary btn-sm"
                  onClick={() => void loadGoogleSlides(query)}
                  disabled={loadingGoogle}
                >
                  <IconSearch size={12} />
                  搜尋
                </button>
                <button
                  type="button"
                  className="btn-icon sm"
                  onClick={() => void loadGoogleSlides(query)}
                  disabled={loadingGoogle}
                  title="重新整理"
                >
                  <IconRefresh size={13} />
                </button>
              </div>

              {googleErr && <div className="set-alert err">{googleErr}</div>}

              {loadingGoogle ? (
                <div style={{ padding: 20, textAlign: 'center', color: 'var(--ink-3)' }}>載入中…</div>
              ) : googleFiles.length === 0 ? (
                <div style={{ padding: 20, textAlign: 'center', color: 'var(--ink-3)' }}>
                  找不到簡報檔案
                </div>
              ) : (
                <div style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
                  {googleFiles.map((f) => (
                    <button
                      key={f.id}
                      type="button"
                      className="btn-secondary"
                      style={{
                        justifyContent: 'space-between',
                        textAlign: 'left',
                        padding: '9px 12px',
                        width: '100%',
                      }}
                      onClick={() => {
                        onSelect({
                          source: 'google',
                          label: f.name,
                          value: f.webViewLink,
                          id: f.id,
                        });
                        onClose();
                      }}
                    >
                      <span style={{ display: 'inline-flex', alignItems: 'center', gap: 8, minWidth: 0 }}>
                        <IconPresentation size={14} />
                        <strong style={{ overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
                          {f.name}
                        </strong>
                        <span className="gauth-scope-pill is-ok">
                          {f.isGoogleSlides ? 'Slides' : '.pptx'}
                        </span>
                      </span>
                      <span className="mono" style={{ fontSize: 11, color: 'var(--ink-3)', flexShrink: 0 }}>
                        {f.modifiedTime ? f.modifiedTime.slice(0, 10) : ''}
                      </span>
                    </button>
                  ))}
                </div>
              )}
            </div>
          ) : (
            <div style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
              <input
                ref={fileInputRef}
                type="file"
                accept=".pptx,.odp,.ppt"
                style={{ display: 'none' }}
                onChange={(e) => void handleLocalFileChosen(e)}
              />
              <button
                type="button"
                className="btn-primary"
                style={{ justifyContent: 'center', padding: '12px 16px' }}
                onClick={() => fileInputRef.current?.click()}
                disabled={uploadingLocal}
              >
                <IconUpload size={14} />
                {uploadingLocal ? '上傳中…' : '選擇電腦本機簡報（.pptx / .odp / .ppt）'}
              </button>

              {localErr && <div className="set-alert err">{localErr}</div>}

              {loadingLocal ? (
                <div style={{ padding: 16, textAlign: 'center', color: 'var(--ink-3)' }}>載入中…</div>
              ) : localTemplates.length > 0 ? (
                <div style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
                  <div style={{ fontSize: 12, color: 'var(--ink-3)', fontWeight: 600 }}>已上傳的本機簡報</div>
                  {localTemplates.map((item) => (
                    <button
                      key={item.path}
                      type="button"
                      className="btn-secondary"
                      style={{
                        justifyContent: 'space-between',
                        textAlign: 'left',
                        padding: '9px 12px',
                        width: '100%',
                      }}
                      onClick={() => {
                        onSelect({
                          source: 'local',
                          label: item.name,
                          value: item.path,
                        });
                        onClose();
                      }}
                    >
                      <span>📊 {item.name}</span>
                      <span className="mono" style={{ fontSize: 11, color: 'var(--ink-3)' }}>
                        {Math.max(1, Math.round(item.size / 1024))} KB
                      </span>
                    </button>
                  ))}
                </div>
              ) : null}
            </div>
          )}
        </div>
      </div>
    </div>
  );
};
