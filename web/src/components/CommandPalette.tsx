import React, { useEffect, useMemo, useRef, useState } from 'react';
import { isImeComposing } from '../utils/ime';
import type { StaticSearchHit, StaticSearchResponse } from '../types/companion';
import {
  FileTypeIcon,
  IconActivity,
  IconBookOpen,
  IconDownload,
  IconFolder,
  IconSearch,
  IconSettings,
  IconX,
} from './Icons';

export interface PaletteAction {
  id: string;
  label: string;
  description: string;
  icon: 'settings' | 'live' | 'sync' | 'outline' | 'folder';
  onRun: () => void;
}

interface CommandPaletteProps {
  open: boolean;
  actions: PaletteAction[];
  onClose: () => void;
  onSelectFile: (path: string) => void;
}

export const CommandPalette: React.FC<CommandPaletteProps> = ({
  open,
  actions,
  onClose,
  onSelectFile,
}) => {
  const [query, setQuery] = useState('');
  const [hits, setHits] = useState<StaticSearchHit[]>([]);
  const [searching, setSearching] = useState(false);
  const [selectedIndex, setSelectedIndex] = useState(0);
  const inputRef = useRef<HTMLInputElement | null>(null);

  useEffect(() => {
    if (!open) return;
    setQuery('');
    setHits([]);
    setSelectedIndex(0);
    window.setTimeout(() => inputRef.current?.focus(), 20);
  }, [open]);

  // Debounced backend full-text & filename search
  useEffect(() => {
    if (!open) return;
    const q = query.trim();
    if (!q) {
      setHits([]);
      setSearching(false);
      return;
    }

    let cancelled = false;
    setSearching(true);
    const timer = window.setTimeout(async () => {
      try {
        const res = await fetch(`/api/static/search?q=${encodeURIComponent(q)}&limit=18`);
        if (res.ok && !cancelled) {
          const data: StaticSearchResponse = await res.json();
          setHits(data.hits ?? []);
          setSelectedIndex(0);
        }
      } catch {
        // ignore transient search errors
      } finally {
        if (!cancelled) setSearching(false);
      }
    }, 150);

    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [open, query]);

  const filteredActions = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return actions;
    return actions.filter(
      (a) => a.label.toLowerCase().includes(q) || a.description.toLowerCase().includes(q)
    );
  }, [actions, query]);

  const flatItems = useMemo(() => {
    const out: Array<
      | { kind: 'file'; hit: StaticSearchHit }
      | { kind: 'action'; action: PaletteAction }
    > = [];
    for (const hit of hits) out.push({ kind: 'file', hit });
    for (const action of filteredActions) out.push({ kind: 'action', action });
    return out;
  }, [hits, filteredActions]);

  useEffect(() => {
    if (selectedIndex >= flatItems.length) {
      setSelectedIndex(0);
    }
  }, [flatItems.length, selectedIndex]);

  if (!open) return null;

  const runItem = (idx: number) => {
    const item = flatItems[idx];
    if (!item) return;
    if (item.kind === 'file') {
      onSelectFile(item.hit.path);
    } else {
      item.action.onRun();
    }
    onClose();
  };

  const handleKeyDown = (e: React.KeyboardEvent) => {
    if (isImeComposing(e)) return;
    if (e.key === 'Escape') {
      e.preventDefault();
      onClose();
    } else if (e.key === 'ArrowDown') {
      e.preventDefault();
      setSelectedIndex((i) => (flatItems.length ? (i + 1) % flatItems.length : 0));
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      setSelectedIndex((i) =>
        flatItems.length ? (i - 1 + flatItems.length) % flatItems.length : 0
      );
    } else if (e.key === 'Enter') {
      e.preventDefault();
      runItem(selectedIndex);
    }
  };

  const renderActionIcon = (kind: PaletteAction['icon']) => {
    switch (kind) {
      case 'settings':
        return <IconSettings size={15} />;
      case 'live':
        return <IconActivity size={15} />;
      case 'sync':
        return <IconDownload size={15} />;
      case 'folder':
        return <IconFolder size={15} />;
      default:
        return <IconBookOpen size={15} />;
    }
  };

  let cursor = 0;

  return (
    <div className="cmdk-backdrop" onClick={onClose} role="dialog" aria-modal="true">
      <div className="cmdk-card" onClick={(e) => e.stopPropagation()} onKeyDown={handleKeyDown}>
        <div className="cmdk-input-row">
          <IconSearch size={17} />
          <input
            ref={inputRef}
            type="text"
            className="cmdk-input"
            placeholder="搜尋文件標題、內文片段，或輸入指令..."
            value={query}
            onChange={(e) => setQuery(e.target.value)}
          />
          {query && (
            <button
              type="button"
              className="btn-icon sm"
              onClick={() => setQuery('')}
              aria-label="清除"
            >
              <IconX size={14} />
            </button>
          )}
        </div>

        <div className="cmdk-list">
          {searching && <div className="cmdk-section-label">搜尋中...</div>}

          {hits.length > 0 && (
            <>
              <div className="cmdk-section-label">文件與內容結果 ({hits.length})</div>
              {hits.map((hit) => {
                const idx = cursor++;
                return (
                  <button
                    key={hit.path}
                    type="button"
                    className={`cmdk-item ${selectedIndex === idx ? 'selected' : ''}`}
                    onMouseEnter={() => setSelectedIndex(idx)}
                    onClick={() => runItem(idx)}
                  >
                    <FileTypeIcon fileType={hit.fileType} size={15} />
                    <div className="cmdk-item-main">
                      <span className="cmdk-item-title">{hit.title}</span>
                      <span className="cmdk-item-sub">
                        {hit.groupName} · {hit.path}
                        {hit.snippet ? ` — ${hit.snippet}` : ''}
                      </span>
                    </div>
                    <span className="ft-tag">
                      {hit.matchType === 'content' ? '內文' : '標題'}
                    </span>
                  </button>
                );
              })}
            </>
          )}

          {filteredActions.length > 0 && (
            <>
              <div className="cmdk-section-label">快速指令</div>
              {filteredActions.map((act) => {
                const idx = cursor++;
                return (
                  <button
                    key={act.id}
                    type="button"
                    className={`cmdk-item ${selectedIndex === idx ? 'selected' : ''}`}
                    onMouseEnter={() => setSelectedIndex(idx)}
                    onClick={() => runItem(idx)}
                  >
                    {renderActionIcon(act.icon)}
                    <div className="cmdk-item-main">
                      <span className="cmdk-item-title">{act.label}</span>
                      <span className="cmdk-item-sub">{act.description}</span>
                    </div>
                  </button>
                );
              })}
            </>
          )}

          {!searching && flatItems.length === 0 && (
            <div className="tree-empty">找不到符合「{query}」的檔案或指令。</div>
          )}
        </div>

        <div className="cmdk-foot">
          <span>↑↓ 選擇 · Enter 開啟 · Esc 關閉</span>
          <span>⌘K / Ctrl+K</span>
        </div>
      </div>
    </div>
  );
};
