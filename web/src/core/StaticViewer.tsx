import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import mermaid from 'mermaid';
import type {
  PaperTone,
  SaveFileResponse,
  SpeedReadConfig,
  StaticFileResponse,
} from '../types/companion';
import {
  applyBionicText,
  estimateReadingStats,
  formatFileSize,
  formatShortTime,
  getFileTypeMeta,
  parseCsv,
  parseMarkdownBlocks,
  renderInlineMarkdown,
} from '../utils/markdown';
import {
  IconArrowLeft,
  IconArrowRight,
  IconBookOpen,
  IconCheck,
  IconColumns,
  IconCopy,
  IconDownload,
  IconEdit,
  IconExternal,
  IconMore,
  IconRefresh,
  IconSave,
  IconZap,
} from '../shared/Icons';
import { SpeedReader } from './SpeedReader';

mermaid.initialize({
  startOnLoad: false,
  theme: 'neutral',
  securityLevel: 'loose',
});

export interface ChapterNavItem {
  path: string;
  title: string;
}

interface StaticViewerProps {
  filePath: string | null;
  chapterNavItems: ChapterNavItem[];
  onSelectFile: (path: string) => void;
  onSaved: () => void;
  onBackToOutline: () => void;
  onNotify: (msg: string, isError?: boolean) => void;
}

type ViewSubMode = 'read' | 'edit' | 'split';

const JsonNodeView: React.FC<{ label?: string; value: unknown; depth?: number }> = ({
  label,
  value,
  depth = 0,
}) => {
  const [open, setOpen] = useState(depth < 2);

  if (value === null) {
    return (
      <div style={{ paddingLeft: depth * 16 }}>
        {label !== undefined && <span className="json-key">"{label}": </span>}
        <span className="json-null">null</span>
      </div>
    );
  }
  if (typeof value === 'boolean') {
    return (
      <div style={{ paddingLeft: depth * 16 }}>
        {label !== undefined && <span className="json-key">"{label}": </span>}
        <span className="json-bool">{String(value)}</span>
      </div>
    );
  }
  if (typeof value === 'number') {
    return (
      <div style={{ paddingLeft: depth * 16 }}>
        {label !== undefined && <span className="json-key">"{label}": </span>}
        <span className="json-num">{value}</span>
      </div>
    );
  }
  if (typeof value === 'string') {
    return (
      <div style={{ paddingLeft: depth * 16 }}>
        {label !== undefined && <span className="json-key">"{label}": </span>}
        <span className="json-str">"{value}"</span>
      </div>
    );
  }

  const isArr = Array.isArray(value);
  const entries = isArr
    ? value.map((v, i) => [String(i), v] as const)
    : Object.entries(value as Record<string, unknown>);
  const openChar = isArr ? '[' : '{';
  const closeChar = isArr ? ']' : '}';

  return (
    <div>
      <div
        className="json-toggle"
        style={{ paddingLeft: depth * 16 }}
        onClick={() => setOpen((o) => !o)}
      >
        <span>{open ? '▾ ' : '▸ '}</span>
        {label !== undefined && <span className="json-key">"{label}": </span>}
        <span>{openChar}</span>
        {!open && (
          <span style={{ color: 'var(--ink-3)', marginLeft: 4 }}>
            {isArr ? `${entries.length} items` : `${entries.length} keys`} {closeChar}
          </span>
        )}
      </div>
      {open && (
        <>
          {entries.map(([k, v]) => (
            <JsonNodeView key={k} label={isArr ? undefined : k} value={v} depth={depth + 1} />
          ))}
          <div style={{ paddingLeft: depth * 16 }}>{closeChar}</div>
        </>
      )}
    </div>
  );
};

export const StaticViewer: React.FC<StaticViewerProps> = ({
  filePath,
  chapterNavItems,
  onSelectFile,
  onSaved,
  onBackToOutline,
  onNotify,
}) => {
  const [file, setFile] = useState<StaticFileResponse | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const [mode, setMode] = useState<ViewSubMode>('read');
  const [draft, setDraft] = useState<string>('');
  const [saving, setSaving] = useState(false);

  // Appearance popover & overflow menu
  const [paperTone, setPaperTone] = useState<PaperTone>('ivory');
  const [fontSize, setFontSize] = useState<number>(17);
  const [scrollProgress, setScrollProgress] = useState<number>(0);
  const [appearanceOpen, setAppearanceOpen] = useState(false);
  const [moreMenuOpen, setMoreMenuOpen] = useState(false);
  const [activeHeadingId, setActiveHeadingId] = useState<string | null>(null);

  // Type-specific states
  const [jsonViewMode, setJsonViewMode] = useState<'tree' | 'raw'>('tree');
  const [htmlViewMode, setHtmlViewMode] = useState<'preview' | 'source'>('preview');
  const [imageZoom, setImageZoom] = useState<'fit' | 75 | 100 | 150>('fit');
  const [csvFilter, setCsvFilter] = useState('');
  const [copiedId, setCopiedId] = useState<string | null>(null);

  // Speed Reading config (default OFF)
  const [speedConfig, setSpeedConfig] = useState<SpeedReadConfig>({
    enabled: false,
    bionic: true,
    pacer: true,
    rsvpOpen: false,
    wpm: 280,
    pacerPlaying: false,
    pacerIndex: 0,
  });

  const scrollContainerRef = useRef<HTMLDivElement | null>(null);
  const bookBodyRef = useRef<HTMLDivElement | null>(null);

  const isDirty = file !== null && file.editable && draft !== (file.content ?? '');

  // Close popovers on outside click
  useEffect(() => {
    const close = () => {
      setAppearanceOpen(false);
      setMoreMenuOpen(false);
    };
    window.addEventListener('click', close);
    return () => window.removeEventListener('click', close);
  }, []);

  // Guard against browser close with unsaved edits
  useEffect(() => {
    if (!isDirty) return;
    const onBeforeUnload = (e: BeforeUnloadEvent) => {
      e.preventDefault();
      e.returnValue = '';
    };
    window.addEventListener('beforeunload', onBeforeUnload);
    return () => window.removeEventListener('beforeunload', onBeforeUnload);
  }, [isDirty]);

  // Fetch file
  useEffect(() => {
    if (!filePath) {
      setFile(null);
      setError(null);
      return;
    }
    let cancelled = false;
    setLoading(true);
    setError(null);
    setCsvFilter('');
    setScrollProgress(0);
    setActiveHeadingId(null);
    setSpeedConfig((p) => ({ ...p, pacerPlaying: false, pacerIndex: 0 }));

    fetch(`/api/static/file?path=${encodeURIComponent(filePath)}`)
      .then(async (res) => {
        if (!res.ok) {
          const raw = await res.text();
          let msg = raw;
          try {
            const parsed = JSON.parse(raw) as { error?: string };
            if (parsed.error) msg = parsed.error;
          } catch {
            // ignore
          }
          throw new Error(msg || `HTTP ${res.status}: 無法載入檔案`);
        }
        return res.json() as Promise<StaticFileResponse>;
      })
      .then((data) => {
        if (cancelled) return;
        setFile(data);
        setDraft(data.content ?? '');
        if (!data.editable) setMode('read');
        setLoading(false);
        if (scrollContainerRef.current) scrollContainerRef.current.scrollTop = 0;
      })
      .catch((err) => {
        if (cancelled) return;
        setError(err instanceof Error ? err.message : '載入失敗');
        setLoading(false);
      });

    return () => {
      cancelled = true;
    };
  }, [filePath]);

  const activeContent = mode === 'read' ? (file?.content ?? '') : draft;

  // Render Mermaid diagrams
  useEffect(() => {
    if (!file || file.fileType !== 'markdown' || mode === 'edit') return;
    const timer = window.setTimeout(() => {
      try {
        if (bookBodyRef.current) {
          const nodes = bookBodyRef.current.querySelectorAll('.mermaid');
          if (nodes.length > 0) {
            mermaid.run({ nodes: Array.from(nodes) as HTMLElement[] });
          }
        }
      } catch (e) {
        console.warn('Mermaid render warning:', e);
      }
    }, 90);
    return () => window.clearTimeout(timer);
  }, [file, activeContent, mode, paperTone]);

  // Smooth scroll to active Pacer paragraph
  useEffect(() => {
    if (!speedConfig.enabled || !speedConfig.pacer || !bookBodyRef.current) return;
    const el = bookBodyRef.current.querySelector(
      `[data-pacer-idx="${speedConfig.pacerIndex}"]`
    ) as HTMLElement | null;
    if (el) el.scrollIntoView({ behavior: 'smooth', block: 'center' });
  }, [speedConfig.enabled, speedConfig.pacer, speedConfig.pacerIndex]);

  const handleSave = useCallback(async () => {
    if (!file || !file.editable || saving) return;
    setSaving(true);
    try {
      const res = await fetch('/api/static/file', {
        method: 'PUT',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ path: file.path, content: draft }),
      });
      if (!res.ok) {
        const raw = await res.text();
        let msg = raw;
        try {
          const parsed = JSON.parse(raw) as { error?: string };
          if (parsed.error) msg = parsed.error;
        } catch {
          // ignore
        }
        throw new Error(msg || `HTTP ${res.status}`);
      }
      const saved: SaveFileResponse = await res.json();
      setFile((prev) =>
        prev ? { ...prev, content: draft, size: saved.size, modifiedAt: saved.modifiedAt } : prev
      );
      onNotify('已儲存變更並更新目錄摘要');
      onSaved();
    } catch (err) {
      onNotify(err instanceof Error ? `儲存失敗：${err.message}` : '儲存失敗', true);
    } finally {
      setSaving(false);
    }
  }, [file, draft, saving, onSaved, onNotify]);

  // Cmd+S / Ctrl+S shortcut
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 's') {
        if (file?.editable && (mode === 'edit' || mode === 'split')) {
          e.preventDefault();
          handleSave();
        }
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [file, mode, handleSave]);

  const guardedNavigate = useCallback(
    (action: () => void) => {
      if (isDirty && !window.confirm('尚有未儲存的修改，確定要離開目前文件嗎？')) {
        return;
      }
      action();
    },
    [isDirty]
  );

  const handleCopy = (text: string, id: string) => {
    navigator.clipboard?.writeText(text).catch(() => {});
    setCopiedId(id);
    window.setTimeout(() => setCopiedId((prev) => (prev === id ? null : prev)), 1600);
  };

  const handleTextareaKeyDown = (e: React.KeyboardEvent<HTMLTextAreaElement>) => {
    if (e.key === 'Tab') {
      e.preventDefault();
      const target = e.currentTarget;
      const start = target.selectionStart;
      const end = target.selectionEnd;
      setDraft(draft.slice(0, start) + '  ' + draft.slice(end));
      window.requestAnimationFrame(() => {
        target.selectionStart = target.selectionEnd = start + 2;
      });
    }
  };

  const handleInternalLink = useCallback(
    (target: string) => {
      if (!file) return;
      const clean = target.split('#')[0].split('?')[0].trim();
      if (!clean) return;
      const normalized = clean.replace(/^\/+/, '');
      if (
        normalized.startsWith('zdoc/') ||
        normalized.startsWith('brain/') ||
        normalized.startsWith('conversations/') ||
        normalized.startsWith('remote/') ||
        normalized.startsWith('antigravity-brain/')
      ) {
        guardedNavigate(() => onSelectFile(normalized));
        return;
      }
      const baseSegments = file.path.includes('/') ? file.path.split('/').slice(0, -1) : [];
      for (const seg of normalized.split('/')) {
        if (!seg || seg === '.') continue;
        if (seg === '..') {
          if (baseSegments.length > 1) baseSegments.pop();
        } else {
          baseSegments.push(seg);
        }
      }
      if (baseSegments.length > 0) {
        guardedNavigate(() => onSelectFile(baseSegments.join('/')));
      }
    },
    [file, onSelectFile, guardedNavigate]
  );

  const resolveRelativeAssetUrl = useCallback(
    (rawSrc: string): string => {
      const clean = rawSrc.trim();
      if (/^(https?:|data:|\/api\/)/i.test(clean)) return clean;
      if (!file) return clean;
      const normalized = clean.replace(/^\/+/, '');
      if (
        normalized.startsWith('zdoc/') ||
        normalized.startsWith('brain/') ||
        normalized.startsWith('conversations/') ||
        normalized.startsWith('remote/')
      ) {
        return `/api/static/raw?path=${encodeURIComponent(normalized)}`;
      }
      const baseSegments = file.path.includes('/') ? file.path.split('/').slice(0, -1) : [];
      for (const seg of normalized.split('/')) {
        if (!seg || seg === '.') continue;
        if (seg === '..') {
          if (baseSegments.length > 0) baseSegments.pop();
        } else {
          baseSegments.push(seg);
        }
      }
      return `/api/static/raw?path=${encodeURIComponent(baseSegments.join('/'))}`;
    },
    [file]
  );

  const markdownBlocks = useMemo(() => {
    if (!file || file.fileType !== 'markdown') return [];
    return parseMarkdownBlocks(activeContent);
  }, [file, activeContent]);

  // Extract On-Page TOC headings (H2 & H3)
  const onPageHeadings = useMemo(() => {
    const out: Array<{ id: string; text: string; level: 2 | 3 }> = [];
    markdownBlocks.forEach((b, idx) => {
      if (b.type === 'h2' || b.type === 'h3') {
        const text = (b.text || '').trim();
        if (text) {
          out.push({ id: `sec-${idx}`, text, level: b.type === 'h2' ? 2 : 3 });
        }
      }
    });
    return out;
  }, [markdownBlocks]);

  const textParagraphs = useMemo(() => {
    if (!file || file.fileType !== 'text') return [];
    return activeContent
      .replace(/\r\n/g, '\n')
      .split(/\n{2,}/)
      .map((p) => p.trim())
      .filter(Boolean);
  }, [file, activeContent]);

  const pacerInfo = useMemo(() => {
    if (!file) return { totalBlocks: 0, blockWordCounts: [] as number[] };
    if (file.fileType === 'markdown') {
      const counts: number[] = [];
      for (const b of markdownBlocks) {
        if (b.type === 'hr' || b.type === 'code' || b.type === 'mermaid' || b.type === 'table') {
          continue;
        }
        const txt = b.items ? b.items.join(' ') : b.text || '';
        counts.push(estimateReadingStats(txt).words);
      }
      return { totalBlocks: counts.length, blockWordCounts: counts };
    }
    if (file.fileType === 'text') {
      const counts = textParagraphs.map((p) => estimateReadingStats(p).words);
      return { totalBlocks: counts.length, blockWordCounts: counts };
    }
    return { totalBlocks: 0, blockWordCounts: [] as number[] };
  }, [file, markdownBlocks, textParagraphs]);

  const readingStats = useMemo(
    () => (activeContent ? estimateReadingStats(activeContent) : { words: 0, cjkChars: 0, minutes: 1 }),
    [activeContent]
  );

  const parsedJson = useMemo(() => {
    if (!file || file.fileType !== 'json') return { ok: false as const, value: null, formatted: '' };
    try {
      const val = JSON.parse(activeContent);
      return { ok: true as const, value: val, formatted: JSON.stringify(val, null, 2) };
    } catch {
      return { ok: false as const, value: null, formatted: activeContent };
    }
  }, [file, activeContent]);

  const parsedCsv = useMemo(() => {
    if (!file || file.fileType !== 'csv') return { headers: [], rows: [] };
    return parseCsv(activeContent);
  }, [file, activeContent]);

  const filteredCsvRows = useMemo(() => {
    if (!csvFilter.trim()) return parsedCsv.rows;
    const q = csvFilter.toLowerCase();
    return parsedCsv.rows.filter((r) => r.some((cell) => cell.toLowerCase().includes(q)));
  }, [parsedCsv.rows, csvFilter]);

  const navIndex = useMemo(
    () => (filePath ? chapterNavItems.findIndex((item) => item.path === filePath) : -1),
    [chapterNavItems, filePath]
  );
  const prevItem = navIndex > 0 ? chapterNavItems[navIndex - 1] : null;
  const nextItem =
    navIndex >= 0 && navIndex < chapterNavItems.length - 1 ? chapterNavItems[navIndex + 1] : null;

  const handleScroll = (e: React.UIEvent<HTMLDivElement>) => {
    const el = e.currentTarget;
    const maxScroll = el.scrollHeight - el.clientHeight;
    setScrollProgress(maxScroll <= 0 ? 0 : Math.min(100, Math.round((el.scrollTop / maxScroll) * 100)));

    if (onPageHeadings.length > 0 && bookBodyRef.current) {
      const containerTop = el.getBoundingClientRect().top;
      let currentId: string | null = onPageHeadings[0].id;
      for (const h of onPageHeadings) {
        const node = bookBodyRef.current.querySelector(`#${h.id}`);
        if (node && node.getBoundingClientRect().top - containerTop <= 100) {
          currentId = h.id;
        }
      }
      setActiveHeadingId(currentId);
    }
  };

  const supportsSpeedRead =
    file !== null && (file.fileType === 'markdown' || file.fileType === 'text');

  if (!filePath) {
    return (
      <div className={`reader-shell tone-${paperTone}`}>
        <div className="reader-empty">
          <div className="reader-empty-card">
            <IconBookOpen size={28} />
            <h2>靜態書本閱讀與編輯器</h2>
            <p>
              從左側資料夾或書本目錄點選任一檔案，即可依照類型呈現並支援書本排版、線上編輯與速讀引導。
            </p>
            <button type="button" className="btn-primary" onClick={onBackToOutline}>
              前往書本目錄
            </button>
          </div>
        </div>
      </div>
    );
  }

  if (loading && !file) {
    return (
      <div className={`reader-shell tone-${paperTone}`}>
        <div className="reader-empty">
          <p style={{ color: 'var(--ink-3)' }}>正在開啟 {filePath} ...</p>
        </div>
      </div>
    );
  }

  if (error || !file) {
    return (
      <div className={`reader-shell tone-${paperTone}`}>
        <div className="reader-empty">
          <div className="reader-empty-card">
            <h2>無法載入檔案</h2>
            <p>{error || '找不到該檔案'}</p>
            <button type="button" className="btn-primary" onClick={onBackToOutline}>
              返回書本目錄
            </button>
          </div>
        </div>
      </div>
    );
  }

  const ft = getFileTypeMeta(file.fileType);
  const bionicActive = speedConfig.enabled && speedConfig.bionic;
  const pacerActive = speedConfig.enabled && speedConfig.pacer;

  const renderReadableBody = () => {
    if (file.fileType === 'markdown') {
      let pacerCursor = 0;
      const wrapPacer = (key: string | number, render: () => React.ReactNode) => {
        const idx = pacerCursor++;
        const isCurrent = pacerActive && speedConfig.pacerIndex === idx;
        const cls = pacerActive ? (isCurrent ? 'pacer-active' : 'pacer-dimmed') : '';
        return (
          <div
            key={key}
            data-pacer-idx={idx}
            className={`pacer-block ${cls}`}
            onClick={() => {
              if (pacerActive) setSpeedConfig((p) => ({ ...p, pacerIndex: idx }));
            }}
          >
            {render()}
          </div>
        );
      };

      return (
        <div ref={bookBodyRef} className="book-prose" style={{ fontSize: `${fontSize}px` }}>
          {(file.title || file.description || file.tags.length > 0) && (
            <header className="book-article-header">
              <div className="book-article-crumb">
                {file.chapter} / {file.name}
              </div>
              {file.title && <h1 className="book-article-title">{file.title}</h1>}
              {file.description && <p className="book-article-desc">{file.description}</p>}
              {file.tags.length > 0 && (
                <div className="book-tags-row">
                  {file.tags.map((t) => (
                    <span key={t} className="book-tag">
                      #{t}
                    </span>
                  ))}
                </div>
              )}
            </header>
          )}

          {markdownBlocks.map((block, bIdx) => {
            if (block.type === 'hr') return <hr key={bIdx} />;

            if (block.type === 'image' && block.src) {
              const imgUrl = resolveRelativeAssetUrl(block.src);
              return (
                <figure key={bIdx} className="book-figure">
                  <img
                    src={imgUrl}
                    alt={block.alt || '文件插圖'}
                    className="book-figure-img"
                    loading="lazy"
                  />
                  {block.alt && <figcaption className="book-figure-cap">{block.alt}</figcaption>}
                </figure>
              );
            }

            if (block.type === 'mermaid') {
              return (
                <div key={bIdx} className="book-mermaid-card">
                  <div className="book-code-bar">
                    <span>MERMAID</span>
                    <button
                      type="button"
                      className="btn-ghost btn-sm"
                      onClick={() => handleCopy(block.text || '', `m-${bIdx}`)}
                    >
                      {copiedId === `m-${bIdx}` ? <IconCheck size={12} /> : <IconCopy size={12} />}
                      {copiedId === `m-${bIdx}` ? '已複製' : '複製'}
                    </button>
                  </div>
                  <div className="mermaid">{block.text}</div>
                </div>
              );
            }

            if (block.type === 'code') {
              return (
                <div key={bIdx} className="book-code-card">
                  <div className="book-code-bar">
                    <span>{(block.lang || 'text').toUpperCase()}</span>
                    <button
                      type="button"
                      className="btn-ghost btn-sm"
                      onClick={() => handleCopy(block.text || '', `c-${bIdx}`)}
                    >
                      {copiedId === `c-${bIdx}` ? <IconCheck size={12} /> : <IconCopy size={12} />}
                      {copiedId === `c-${bIdx}` ? '已複製' : '複製'}
                    </button>
                  </div>
                  <pre className="book-code-pre">
                    <code>{block.text}</code>
                  </pre>
                </div>
              );
            }

            if (block.type === 'table') {
              return (
                <div key={bIdx} className="book-table-wrap">
                  <table className="book-table">
                    <thead>
                      <tr>
                        {(block.headers || []).map((h, hi) => (
                          <th key={hi}>
                            {renderInlineMarkdown(h, {
                              bionic: bionicActive,
                              onNavigateLink: handleInternalLink,
                              keyPrefix: `th-${bIdx}-${hi}`,
                            })}
                          </th>
                        ))}
                      </tr>
                    </thead>
                    <tbody>
                      {(block.rows || []).map((row, ri) => (
                        <tr key={ri}>
                          {row.map((cell, ci) => (
                            <td key={ci}>
                              {renderInlineMarkdown(cell, {
                                bionic: bionicActive,
                                onNavigateLink: handleInternalLink,
                                keyPrefix: `td-${bIdx}-${ri}-${ci}`,
                              })}
                            </td>
                          ))}
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              );
            }

            if (
              block.type === 'h1' ||
              block.type === 'h2' ||
              block.type === 'h3' ||
              block.type === 'h4'
            ) {
              const Tag = block.type;
              return wrapPacer(bIdx, () => (
                <Tag id={`sec-${bIdx}`}>
                  {renderInlineMarkdown(block.text || '', {
                    bionic: bionicActive,
                    onNavigateLink: handleInternalLink,
                    keyPrefix: `h-${bIdx}`,
                  })}
                </Tag>
              ));
            }

            if (block.type === 'blockquote') {
              return wrapPacer(bIdx, () => (
                <blockquote>
                  {renderInlineMarkdown(block.text || '', {
                    bionic: bionicActive,
                    onNavigateLink: handleInternalLink,
                    keyPrefix: `q-${bIdx}`,
                  })}
                </blockquote>
              ));
            }

            if (block.type === 'ul' || block.type === 'ol') {
              const ListTag = block.type;
              return wrapPacer(bIdx, () => (
                <ListTag>
                  {(block.items || []).map((item, ii) => (
                    <li key={ii}>
                      {renderInlineMarkdown(item, {
                        bionic: bionicActive,
                        onNavigateLink: handleInternalLink,
                        keyPrefix: `li-${bIdx}-${ii}`,
                      })}
                    </li>
                  ))}
                </ListTag>
              ));
            }

            return wrapPacer(bIdx, () => (
              <p>
                {renderInlineMarkdown(block.text || '', {
                  bionic: bionicActive,
                  onNavigateLink: handleInternalLink,
                  keyPrefix: `p-${bIdx}`,
                })}
              </p>
            ));
          })}
        </div>
      );
    }

    if (file.fileType === 'json') {
      return (
        <div>
          <div className="structured-bar">
            <div className="segmented-ctrl">
              <button
                type="button"
                className={`seg-btn ${jsonViewMode === 'tree' ? 'active' : ''}`}
                onClick={() => setJsonViewMode('tree')}
                disabled={!parsedJson.ok}
              >
                樹狀檢視
              </button>
              <button
                type="button"
                className={`seg-btn ${jsonViewMode === 'raw' ? 'active' : ''}`}
                onClick={() => setJsonViewMode('raw')}
              >
                格式化文字
              </button>
            </div>
            <button
              type="button"
              className="btn-secondary btn-sm"
              onClick={() => handleCopy(parsedJson.formatted || activeContent, 'json')}
            >
              {copiedId === 'json' ? <IconCheck size={13} /> : <IconCopy size={13} />}
              {copiedId === 'json' ? '已複製' : '複製 JSON'}
            </button>
          </div>
          {jsonViewMode === 'tree' && parsedJson.ok ? (
            <div className="json-tree-box">
              <JsonNodeView value={parsedJson.value} depth={0} />
            </div>
          ) : (
            <pre className="code-lines-pre">
              <code>{parsedJson.formatted || activeContent}</code>
            </pre>
          )}
        </div>
      );
    }

    if (file.fileType === 'code') {
      const lines = activeContent.replace(/\r\n/g, '\n').split('\n');
      return (
        <div>
          <div className="structured-bar">
            <span className="ft-tag ft-code">
              {(file.language || 'CODE').toUpperCase()} · {lines.length} 行
            </span>
            <button
              type="button"
              className="btn-secondary btn-sm"
              onClick={() => handleCopy(activeContent, 'code')}
            >
              {copiedId === 'code' ? <IconCheck size={13} /> : <IconCopy size={13} />}
              {copiedId === 'code' ? '已複製' : '複製程式碼'}
            </button>
          </div>
          <div className="numbered-code-box">
            <table className="numbered-code-table">
              <tbody>
                {lines.map((line, idx) => (
                  <tr key={idx}>
                    <td className="line-num">{idx + 1}</td>
                    <td className="line-code">{line || ' '}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
      );
    }

    if (file.fileType === 'csv') {
      return (
        <div>
          <div className="structured-bar">
            <span className="ft-tag ft-csv">
              {parsedCsv.rows.length} 列 × {parsedCsv.headers.length} 欄
            </span>
            <input
              type="text"
              className="ui-input sm"
              placeholder="篩選表格列..."
              value={csvFilter}
              onChange={(e) => setCsvFilter(e.target.value)}
            />
          </div>
          <div className="book-table-wrap">
            <table className="book-table">
              <thead>
                <tr>
                  <th>#</th>
                  {parsedCsv.headers.map((h, i) => (
                    <th key={i}>{h}</th>
                  ))}
                </tr>
              </thead>
              <tbody>
                {filteredCsvRows.map((row, ri) => (
                  <tr key={ri}>
                    <td style={{ color: 'var(--paper-muted)' }}>{ri + 1}</td>
                    {parsedCsv.headers.map((_, ci) => (
                      <td key={ci}>{row[ci] ?? ''}</td>
                    ))}
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
      );
    }

    if (file.fileType === 'image') {
      return (
        <div>
          <div className="structured-bar">
            <span className="ft-tag ft-img">
              {file.mimeType} · {formatFileSize(file.size)}
            </span>
            <div style={{ display: 'flex', gap: 4 }}>
              {(['fit', 75, 100, 150] as const).map((z) => (
                <button
                  key={String(z)}
                  type="button"
                  className={`btn-ghost btn-sm ${imageZoom === z ? 'active' : ''}`}
                  onClick={() => setImageZoom(z)}
                >
                  {z === 'fit' ? '適合' : `${z}%`}
                </button>
              ))}
              <a
                href={file.rawUrl}
                target="_blank"
                rel="noopener noreferrer"
                className="btn-secondary btn-sm"
              >
                <IconExternal size={12} />
                原圖
              </a>
            </div>
          </div>
          <div className="image-art-frame">
            <img
              src={`${file.rawUrl}&v=${encodeURIComponent(file.modifiedAt)}`}
              alt={file.name}
              style={
                imageZoom === 'fit'
                  ? { maxWidth: '100%', height: 'auto' }
                  : { width: `${imageZoom}%`, maxWidth: 'none', height: 'auto' }
              }
            />
          </div>
        </div>
      );
    }

    if (file.fileType === 'html') {
      return (
        <div>
          <div className="structured-bar">
            <div className="segmented-ctrl">
              <button
                type="button"
                className={`seg-btn ${htmlViewMode === 'preview' ? 'active' : ''}`}
                onClick={() => setHtmlViewMode('preview')}
              >
                沙盒預覽
              </button>
              <button
                type="button"
                className={`seg-btn ${htmlViewMode === 'source' ? 'active' : ''}`}
                onClick={() => setHtmlViewMode('source')}
              >
                原始碼
              </button>
            </div>
            <a
              href={file.rawUrl}
              target="_blank"
              rel="noopener noreferrer"
              className="btn-secondary btn-sm"
            >
              <IconExternal size={12} />
              新分頁開啟
            </a>
          </div>
          {htmlViewMode === 'preview' ? (
            <iframe
              title={file.name}
              sandbox=""
              srcDoc={activeContent}
              className="html-sandbox-frame"
            />
          ) : (
            <pre className="code-lines-pre">
              <code>{activeContent}</code>
            </pre>
          )}
        </div>
      );
    }

    if (file.fileType === 'pdf') {
      return (
        <div>
          <div className="structured-bar">
            <span className="ft-tag ft-pdf">PDF · {formatFileSize(file.size)}</span>
            <a
              href={file.rawUrl}
              target="_blank"
              rel="noopener noreferrer"
              className="btn-secondary btn-sm"
            >
              <IconExternal size={12} />
              新視窗開啟
            </a>
          </div>
          <iframe title={file.name} src={file.rawUrl} className="pdf-embed-frame" />
        </div>
      );
    }

    return (
      <div ref={bookBodyRef} className="book-prose" style={{ fontSize: `${fontSize}px` }}>
        <header className="book-article-header">
          <div className="book-article-crumb">
            {file.chapter} / {file.name}
          </div>
          <h1 className="book-article-title">{file.title || file.name}</h1>
        </header>
        {textParagraphs.map((para, idx) => {
          const isCurrent = pacerActive && speedConfig.pacerIndex === idx;
          const cls = pacerActive ? (isCurrent ? 'pacer-active' : 'pacer-dimmed') : '';
          return (
            <div
              key={idx}
              data-pacer-idx={idx}
              className={`pacer-block ${cls}`}
              onClick={() => {
                if (pacerActive) setSpeedConfig((p) => ({ ...p, pacerIndex: idx }));
              }}
            >
              <p style={{ whiteSpace: 'pre-wrap' }}>
                {bionicActive ? applyBionicText(para, `txt-${idx}`) : para}
              </p>
            </div>
          );
        })}
      </div>
    );
  };

  const showOnPageToc =
    file.fileType === 'markdown' && mode === 'read' && onPageHeadings.length >= 2;

  return (
    <div className={`reader-shell tone-${paperTone}`}>
      <div className="book-progress-track">
        <div className="book-progress-fill" style={{ width: `${scrollProgress}%` }} />
      </div>

      {/* Streamlined 5-Group Reader Toolbar */}
      <div className="reader-toolbar">
        <div className="rt-left">
          <button
            type="button"
            className="btn-ghost btn-sm"
            onClick={() => guardedNavigate(onBackToOutline)}
            title="回到書本目錄"
          >
            <IconArrowLeft size={14} />
            目錄
          </button>
          <span className={`ft-tag ${ft.cls}`}>{ft.tag}</span>
          <span className="rt-filename" title={file.path}>
            {file.name}
          </span>
          {isDirty && <span className="dirty-dot" title="尚有未儲存修改" />}
        </div>

        {file.editable ? (
          <div className="segmented-ctrl" role="tablist">
            <button
              type="button"
              className={`seg-btn ${mode === 'read' ? 'active' : ''}`}
              onClick={() => setMode('read')}
            >
              <IconBookOpen size={13} />
              閱讀
            </button>
            <button
              type="button"
              className={`seg-btn ${mode === 'edit' ? 'active' : ''}`}
              onClick={() => setMode('edit')}
            >
              <IconEdit size={13} />
              編輯
            </button>
            <button
              type="button"
              className={`seg-btn ${mode === 'split' ? 'active' : ''}`}
              onClick={() => setMode('split')}
            >
              <IconColumns size={13} />
              雙欄
            </button>
          </div>
        ) : (
          <span style={{ fontSize: 12, color: 'var(--ink-3)' }}>唯讀檢視</span>
        )}

        <div className="rt-right">
          {supportsSpeedRead && mode !== 'edit' && (
            <button
              type="button"
              className={`btn-secondary btn-sm ${speedConfig.enabled ? 'active' : ''}`}
              style={
                speedConfig.enabled
                  ? { background: 'var(--brand-soft)', borderColor: 'var(--brand)', color: 'var(--brand)' }
                  : undefined
              }
              onClick={() =>
                setSpeedConfig((p) => ({
                  ...p,
                  enabled: !p.enabled,
                  pacerPlaying: false,
                }))
              }
              title="切換速讀輔助引導"
            >
              <IconZap size={13} />
              速讀
            </button>
          )}

          {/* Appearance Popover (Aa) */}
          {mode !== 'edit' && (
            <div className="rt-popover-anchor">
              <button
                type="button"
                className={`btn-ghost btn-sm ${appearanceOpen ? 'active' : ''}`}
                onClick={(e) => {
                  e.stopPropagation();
                  setMoreMenuOpen(false);
                  setAppearanceOpen((v) => !v);
                }}
                title="紙張色調與字體大小"
              >
                Aa
              </button>
              {appearanceOpen && (
                <div className="appearance-popover" onClick={(e) => e.stopPropagation()}>
                  <div>
                    <div className="ap-group-label">閱讀紙張色調</div>
                    <div className="ap-tones">
                      <button
                        type="button"
                        className={`ap-tone-btn ivory ${paperTone === 'ivory' ? 'active' : ''}`}
                        onClick={() => setPaperTone('ivory')}
                      >
                        象牙白
                      </button>
                      <button
                        type="button"
                        className={`ap-tone-btn sepia ${paperTone === 'sepia' ? 'active' : ''}`}
                        onClick={() => setPaperTone('sepia')}
                      >
                        暖米紙
                      </button>
                      <button
                        type="button"
                        className={`ap-tone-btn night ${paperTone === 'night' ? 'active' : ''}`}
                        onClick={() => setPaperTone('night')}
                      >
                        夜間墨
                      </button>
                    </div>
                  </div>

                  <div>
                    <div className="ap-group-label">內文字體大小</div>
                    <div className="ap-font-row">
                      <button
                        type="button"
                        className="btn-secondary btn-sm"
                        onClick={() => setFontSize((s) => Math.max(14, s - 1))}
                      >
                        A-
                      </button>
                      <span className="ap-font-val">{fontSize}px</span>
                      <button
                        type="button"
                        className="btn-secondary btn-sm"
                        onClick={() => setFontSize((s) => Math.min(24, s + 1))}
                      >
                        A+
                      </button>
                    </div>
                  </div>
                </div>
              )}
            </div>
          )}

          {/* Save / Discard when editing */}
          {file.editable && (mode === 'edit' || mode === 'split') && (
            <>
              <button
                type="button"
                className="btn-ghost btn-sm"
                onClick={() => setDraft(file.content ?? '')}
                disabled={!isDirty || saving}
                title="還原修改"
              >
                <IconRefresh size={13} />
              </button>
              <button
                type="button"
                className="btn-primary btn-sm"
                onClick={handleSave}
                disabled={!isDirty || saving}
                title="儲存變更 (Cmd/Ctrl+S)"
              >
                <IconSave size={13} />
                {saving ? '儲存中...' : '儲存'}
              </button>
            </>
          )}

          {/* Overflow Menu (...) */}
          <div className="rt-popover-anchor">
            <button
              type="button"
              className={`btn-icon sm ${moreMenuOpen ? 'active' : ''}`}
              onClick={(e) => {
                e.stopPropagation();
                setAppearanceOpen(false);
                setMoreMenuOpen((v) => !v);
              }}
              aria-label="更多檔案操作"
            >
              <IconMore size={15} />
            </button>
            {moreMenuOpen && (
              <div className="popover-menu" onClick={(e) => e.stopPropagation()}>
                {file.editable && (
                  <button
                    type="button"
                    className="popover-item"
                    onClick={() => {
                      handleCopy(activeContent, 'full');
                      setMoreMenuOpen(false);
                      onNotify('已複製檔案完整內容');
                    }}
                  >
                    <IconCopy size={14} />
                    <span>複製全文內容</span>
                  </button>
                )}
                <a
                  href={file.rawUrl}
                  download={file.name}
                  className="popover-item"
                  onClick={() => setMoreMenuOpen(false)}
                >
                  <IconDownload size={14} />
                  <span>下載原始檔案</span>
                </a>
              </div>
            )}
          </div>
        </div>
      </div>

      {/* Speed Reading Strip (only when toggled ON) */}
      {supportsSpeedRead && mode !== 'edit' && (
        <SpeedReader
          config={speedConfig}
          onChange={setSpeedConfig}
          totalBlocks={pacerInfo.totalBlocks}
          blockWordCounts={pacerInfo.blockWordCounts}
          rawContent={activeContent}
        />
      )}

      {/* Main Content Area */}
      <div className={`reader-body mode-${mode}`}>
        {file.editable && (mode === 'edit' || mode === 'split') && (
          <div className="editor-pane">
            <div className="editor-meta">
              <span>{file.path}</span>
              <span>Cmd/Ctrl+S 儲存 · {readingStats.words.toLocaleString()} 字</span>
            </div>
            <textarea
              className="editor-textarea"
              value={draft}
              onChange={(e) => setDraft(e.target.value)}
              onKeyDown={handleTextareaKeyDown}
              spellCheck={false}
              aria-label="檔案內容編輯器"
            />
          </div>
        )}

        {mode !== 'edit' && (
          <div ref={scrollContainerRef} className="book-scroll" onScroll={handleScroll}>
            <div className="book-reading-grid">
              <div className="book-page-sheet">
                <div className="book-meta-strip">
                  <span>
                    {readingStats.words.toLocaleString()} 字 · 約 {readingStats.minutes} 分鐘閱讀
                  </span>
                  <span>
                    {formatFileSize(file.size)} · 更新於 {formatShortTime(file.modifiedAt)}
                  </span>
                </div>

                {renderReadableBody()}

                <footer className="book-page-footer">
                  <div>
                    {prevItem && (
                      <button
                        type="button"
                        className="page-turn-btn"
                        onClick={() => guardedNavigate(() => onSelectFile(prevItem.path))}
                      >
                        <span className="turn-kicker">
                          <IconArrowLeft size={12} /> 上一頁
                        </span>
                        <span className="turn-title">{prevItem.title}</span>
                      </button>
                    )}
                  </div>
                  <div style={{ display: 'flex', justifyContent: 'flex-end' }}>
                    {nextItem && (
                      <button
                        type="button"
                        className="page-turn-btn next"
                        onClick={() => guardedNavigate(() => onSelectFile(nextItem.path))}
                      >
                        <span className="turn-kicker">
                          下一頁 <IconArrowRight size={12} />
                        </span>
                        <span className="turn-title">{nextItem.title}</span>
                      </button>
                    )}
                  </div>
                </footer>
              </div>

              {/* Sticky On-Page TOC for long Markdown articles */}
              {showOnPageToc && (
                <aside className="onpage-toc" aria-label="本文小節目錄">
                  <div className="onpage-toc-title">本文大綱</div>
                  <ul className="onpage-toc-list">
                    {onPageHeadings.map((h) => (
                      <li key={h.id}>
                        <button
                          type="button"
                          className={`onpage-toc-btn lvl-${h.level} ${
                            activeHeadingId === h.id ? 'active' : ''
                          }`}
                          onClick={() => {
                            const node = bookBodyRef.current?.querySelector(`#${h.id}`);
                            node?.scrollIntoView({ behavior: 'smooth', block: 'start' });
                            setActiveHeadingId(h.id);
                          }}
                          title={h.text}
                        >
                          {h.text}
                        </button>
                      </li>
                    ))}
                  </ul>
                </aside>
              )}
            </div>
          </div>
        )}
      </div>
    </div>
  );
};
