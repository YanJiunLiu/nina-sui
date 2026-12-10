import React, { useEffect, useRef } from 'react';
import type {
  BookChapter,
  BookOutlineResponse,
  BookSubChapter,
} from '../types/companion';
import type { SettingsTab } from '../shared/SettingsModal';
import {
  FileTypeIcon,
  IconFolder,
  IconRefresh,
  IconSettings,
} from '../shared/Icons';
import { formatShortTime, getFileTypeMeta } from '../utils/markdown';

interface BookOutlineProps {
  outline: BookOutlineResponse | null;
  loading: boolean;
  activeChapterId: string | null;
  activeGroupFilter: string;
  onSelectGroupFilter: (groupId: string) => void;
  onOpenSubChapter: (sub: BookSubChapter, chapter: BookChapter) => void;
  onRefresh: () => void;
  onOpenSettings: (tab?: SettingsTab) => void;
}

export const BookOutline: React.FC<BookOutlineProps> = ({
  outline,
  loading,
  activeChapterId,
  activeGroupFilter,
  onSelectGroupFilter,
  onOpenSubChapter,
  onRefresh,
  onOpenSettings,
}) => {
  const chapterRefs = useRef<Record<string, HTMLElement | null>>({});

  useEffect(() => {
    if (activeChapterId && chapterRefs.current[activeChapterId]) {
      chapterRefs.current[activeChapterId]?.scrollIntoView({
        behavior: 'smooth',
        block: 'start',
      });
    }
  }, [activeChapterId]);

  if (loading && !outline) {
    return (
      <div className="book-stage">
        <div className="book-toc-sheet">
          <div className="toc-eyebrow">TABLE OF CONTENTS</div>
          <p style={{ marginTop: 12, color: 'var(--ink-2)' }}>正在整理書本目錄與子章節重點...</p>
        </div>
      </div>
    );
  }

  const allChapters = outline?.chapters ?? [];
  const groups = outline?.groups ?? [];
  const chapters =
    activeGroupFilter === 'all'
      ? allChapters
      : allChapters.filter((c) => (c.groupId || 'uncategorized') === activeGroupFilter);
  const totalSubChapters = chapters.reduce((acc, ch) => acc + ch.subChapters.length, 0);

  return (
    <div className="book-stage">
      {/* Editorial Book Table of Contents Sheet */}
      <article className="book-toc-sheet">
        <header className="toc-header">
          <div className="toc-header-top">
            <span className="toc-eyebrow">目 錄 · TABLE OF CONTENTS</span>
            <button
              type="button"
              className="btn-ghost btn-sm"
              onClick={onRefresh}
              title="重新整理目錄摘要"
            >
              <IconRefresh size={13} />
              更新目錄
            </button>
          </div>

          <h1 className="toc-book-title">
            {outline?.bookTitle || 'nina-sui 靜態知識與產出目錄'}
          </h1>

          <div className="toc-book-meta">
            <span>共 {chapters.length} 章</span>
            <span>·</span>
            <span>{totalSubChapters} 個子章節（深度 1 層）</span>
            {outline?.generatedAt && (
              <>
                <span>·</span>
                <span>更新於 {formatShortTime(outline.generatedAt)}</span>
              </>
            )}
          </div>

          {groups.length > 0 && (
            <nav className="toc-group-bar" aria-label="依類群篩選目錄">
              <button
                type="button"
                className={`toc-group-pill ${activeGroupFilter === 'all' ? 'active' : ''}`}
                onClick={() => onSelectGroupFilter('all')}
              >
                <span>全部類群</span>
                <span className="toc-group-cnt">{allChapters.length}</span>
              </button>
              {groups.map((grp) => {
                const count = allChapters.filter(
                  (c) => (c.groupId || 'uncategorized') === grp.id
                ).length;
                if (count === 0 && grp.id === 'uncategorized') return null;
                return (
                  <button
                    key={grp.id}
                    type="button"
                    className={`toc-group-pill ${activeGroupFilter === grp.id ? 'active' : ''}`}
                    onClick={() => onSelectGroupFilter(grp.id)}
                  >
                    <span className="group-dot" style={{ backgroundColor: grp.color }} />
                    <span>{grp.name}</span>
                    <span className="toc-group-cnt">{count}</span>
                  </button>
                );
              })}
            </nav>
          )}
        </header>

        {chapters.length === 0 ? (
          <div className="toc-empty-box">
            <h3>目前此類群尚無靜態章節</h3>
            <p>
              你可以在左側資料夾欄點擊「+」建立主題資料夾與文件、將其他資料夾拖曳進此類群，或從設定掛載本機既有資料夾。
            </p>
            <button
              type="button"
              className="btn-primary"
              onClick={() => onOpenSettings('google')}
            >
              <IconSettings size={14} />
              前往資料夾來源設定
            </button>
          </div>
        ) : (
          <div className="toc-chapters">
            {chapters.map((chapter) => {
              const chNum = String(chapter.chapterNumber).padStart(2, '0');
              const sourceText =
                chapter.source === 'antigravity'
                  ? 'Antigravity 對話'
                  : chapter.source === 'remote-zdoc'
                    ? 'SSH 遠端 zdoc'
                    : chapter.source.startsWith('remote')
                      ? 'SSH 遠端'
                      : chapter.source === 'zdoc'
                        ? '本機 zdoc'
                        : '靜態產出';
              return (
                <section
                  key={chapter.id}
                  ref={(el) => {
                    chapterRefs.current[chapter.id] = el;
                  }}
                  className={`toc-chapter ${activeChapterId === chapter.id ? 'highlighted' : ''}`}
                >
                  <div className="toc-chapter-meta">
                    <span className="chapter-num">第 {chNum} 章</span>
                    <span className="chapter-group-pill">
                      <span
                        className="group-dot"
                        style={{ backgroundColor: chapter.groupColor || '#64748b' }}
                      />
                      {chapter.groupName}
                    </span>
                    <span className="chapter-source-label">
                      {sourceText} · {chapter.itemCount} 項
                    </span>
                  </div>

                  <h2 className="toc-chapter-title">{chapter.title}</h2>
                  {chapter.overview && (
                    <p className="toc-chapter-overview">{chapter.overview}</p>
                  )}

                  {chapter.subChapters.length === 0 ? (
                    <div style={{ fontSize: 12.5, color: 'var(--ink-3)', padding: '6px 0' }}>
                      此主資料夾目前尚無檔案。
                    </div>
                  ) : (
                    <ol className="toc-sub-list">
                      {chapter.subChapters.map((sub) => {
                        const ft = getFileTypeMeta(sub.fileType);
                        return (
                          <li
                            key={sub.id}
                            className="toc-sub-item"
                            onClick={() => onOpenSubChapter(sub, chapter)}
                            role="button"
                            tabIndex={0}
                            onKeyDown={(e) => {
                              if (e.key === 'Enter' || e.key === ' ') {
                                e.preventDefault();
                                onOpenSubChapter(sub, chapter);
                              }
                            }}
                          >
                            <div className="toc-sub-line">
                              <span className="toc-sub-num">{sub.number}</span>
                              <span className="toc-sub-title">
                                {sub.kind === 'folder' ? (
                                  <IconFolder size={14} />
                                ) : (
                                  <FileTypeIcon fileType={sub.fileType} size={14} />
                                )}
                                {sub.title}
                              </span>
                              <span className="toc-leader" aria-hidden="true" />
                              <span className="toc-sub-trailing">
                                <span className={`ft-tag ${ft.cls}`}>{ft.tag}</span>
                                {sub.wordCount > 0 && (
                                  <span className="toc-word-count">
                                    {sub.wordCount.toLocaleString()} 字
                                  </span>
                                )}
                              </span>
                            </div>

                            {sub.summary && <p className="toc-sub-summary">{sub.summary}</p>}

                            {sub.keyPoints && sub.keyPoints.length > 0 && (
                              <div className="toc-keypoints">
                                {sub.keyPoints.map((kp, i) => (
                                  <span key={i} className="toc-kp-tag">
                                    {kp}
                                  </span>
                                ))}
                              </div>
                            )}
                          </li>
                        );
                      })}
                    </ol>
                  )}
                </section>
              );
            })}
          </div>
        )}
      </article>
    </div>
  );
};
