import React from 'react';
import type { StaticFileType } from '../types/companion';

export interface ReadingStats {
  words: number;
  cjkChars: number;
  minutes: number;
}

export function stripFrontmatter(markdown: string): string {
  const normalized = markdown.replace(/\r\n/g, '\n');
  if (normalized.startsWith('---\n')) {
    const endIdx = normalized.indexOf('\n---\n', 4);
    if (endIdx !== -1) {
      return normalized.slice(endIdx + 5).trimStart();
    }
    const endIdxEof = normalized.indexOf('\n---', 4);
    if (endIdxEof !== -1 && endIdxEof + 4 === normalized.length) {
      return '';
    }
  }
  return normalized;
}

export function estimateReadingStats(text: string): ReadingStats {
  const body = stripFrontmatter(text);
  const cjkMatches = body.match(/[\u4e00-\u9fff\u3400-\u4dbf\uf900-\ufaff]/g) || [];
  const latinMatches = body
    .replace(/[\u4e00-\u9fff\u3400-\u4dbf\uf900-\ufaff]/g, ' ')
    .match(/[A-Za-z0-9_'-]+/g) || [];
  const cjkChars = cjkMatches.length;
  const words = cjkChars + latinMatches.length;
  // Average comfortable book reading pace: ~280 CJK chars/min or ~220 English words/min
  const rawMinutes = cjkChars / 280 + latinMatches.length / 220;
  const minutes = Math.max(1, Math.ceil(rawMinutes));
  return { words, cjkChars, minutes };
}

export function formatFileSize(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return '0 B';
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

export function formatShortTime(iso: string | null | undefined): string {
  if (!iso) return '';
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso;
  const pad = (n: number) => String(n).padStart(2, '0');
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())} ${pad(d.getHours())}:${pad(d.getMinutes())}`;
}

export function formatClockTime(iso: string | null | undefined): string {
  if (!iso) return '';
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso;
  const pad = (n: number) => String(n).padStart(2, '0');
  return `${pad(d.getHours())}:${pad(d.getMinutes())}:${pad(d.getSeconds())}`;
}

export function getFileTypeMeta(fileType: StaticFileType | null): {
  tag: string;
  icon: string;
  cls: string;
} {
  switch (fileType) {
    case 'markdown':
      return { tag: 'MD', icon: '📘', cls: 'ft-md' };
    case 'json':
      return { tag: 'JSON', icon: '🧾', cls: 'ft-json' };
    case 'code':
      return { tag: 'CODE', icon: '🧩', cls: 'ft-code' };
    case 'image':
      return { tag: 'IMG', icon: '🖼️', cls: 'ft-img' };
    case 'csv':
      return { tag: 'CSV', icon: '📊', cls: 'ft-csv' };
    case 'html':
      return { tag: 'HTML', icon: '🌐', cls: 'ft-html' };
    case 'pdf':
      return { tag: 'PDF', icon: '📕', cls: 'ft-pdf' };
    case 'text':
      return { tag: 'TXT', icon: '📄', cls: 'ft-txt' };
    default:
      return { tag: 'DIR', icon: '📁', cls: 'ft-dir' };
  }
}

/**
 * Bionic Reading transform for both English words and CJK clauses.
 * - English words: bolds the first ~45% fixation prefix.
 * - CJK runs: subtly anchors the first 1-2 characters of each phrase / 4-char rhythm chunk
 *   so eyes lock onto natural saccade points without visual clutter.
 */
export function applyBionicText(text: string, keyPrefix: string): React.ReactNode {
  // Split into English words, CJK runs, and other separators/punctuation
  const tokens = text.split(/([A-Za-z][A-Za-z0-9'-]*|[\u4e00-\u9fff\u3400-\u4dbf]+)/g);
  return tokens.map((token, i) => {
    if (!token) return null;
    if (/^[A-Za-z]/.test(token)) {
      if (token.length <= 1) {
        return (
          <b key={`${keyPrefix}-e-${i}`} className="bionic-fix">
            {token}
          </b>
        );
      }
      const cut = token.length <= 3 ? 1 : Math.ceil(token.length * 0.45);
      return (
        <span key={`${keyPrefix}-e-${i}`} className="bionic-word">
          <b className="bionic-fix">{token.slice(0, cut)}</b>
          <span className="bionic-rest">{token.slice(cut)}</span>
        </span>
      );
    }
    if (/^[\u4e00-\u9fff\u3400-\u4dbf]/.test(token)) {
      // Break long CJK runs into natural ~4-char visual fixation groups, anchoring first 1-2 chars
      if (token.length <= 2) {
        return (
          <b key={`${keyPrefix}-c-${i}`} className="bionic-fix">
            {token}
          </b>
        );
      }
      const chunks: React.ReactNode[] = [];
      let pos = 0;
      while (pos < token.length) {
        const remaining = token.length - pos;
        const groupLen = remaining <= 5 ? remaining : 4;
        const group = token.slice(pos, pos + groupLen);
        const anchorLen = group.length <= 2 ? 1 : Math.min(2, Math.ceil(group.length * 0.42));
        chunks.push(
          <span key={`${keyPrefix}-c-${i}-${pos}`} className="bionic-cjk">
            <b className="bionic-fix">{group.slice(0, anchorLen)}</b>
            <span className="bionic-rest">{group.slice(anchorLen)}</span>
          </span>
        );
        pos += groupLen;
      }
      return <React.Fragment key={`${keyPrefix}-cg-${i}`}>{chunks}</React.Fragment>;
    }
    return <React.Fragment key={`${keyPrefix}-o-${i}`}>{token}</React.Fragment>;
  });
}

export interface MarkdownBlock {
  type:
    | 'h1'
    | 'h2'
    | 'h3'
    | 'h4'
    | 'p'
    | 'ul'
    | 'ol'
    | 'blockquote'
    | 'code'
    | 'mermaid'
    | 'hr'
    | 'table'
    | 'image';
  text?: string;
  lang?: string;
  items?: string[];
  headers?: string[];
  rows?: string[][];
  alt?: string;
  src?: string;
}

export function parseMarkdownBlocks(rawMarkdown: string): MarkdownBlock[] {
  const content = stripFrontmatter(rawMarkdown);
  const lines = content.split('\n');
  const blocks: MarkdownBlock[] = [];
  let i = 0;

  while (i < lines.length) {
    const line = lines[i];
    const trimmed = line.trim();

    if (!trimmed) {
      i++;
      continue;
    }

    // Fenced code block or Mermaid block
    if (trimmed.startsWith('```')) {
      const lang = trimmed.slice(3).trim().toLowerCase();
      const codeLines: string[] = [];
      i++;
      while (i < lines.length && !lines[i].trim().startsWith('```')) {
        codeLines.push(lines[i]);
        i++;
      }
      if (i < lines.length) i++; // skip closing ```
      const code = codeLines.join('\n');
      if (lang === 'mermaid') {
        blocks.push({ type: 'mermaid', text: code });
      } else {
        blocks.push({ type: 'code', lang: lang || 'text', text: code });
      }
      continue;
    }

    // Standalone Markdown image: ![alt](src)
    const imageMatch = trimmed.match(/^!\[([^\]]*)\]\(([^)]+)\)$/);
    if (imageMatch) {
      blocks.push({
        type: 'image',
        alt: imageMatch[1].trim(),
        src: imageMatch[2].trim(),
      });
      i++;
      continue;
    }

    // Horizontal rule
    if (/^(-{3,}|\*{3,}|_{3,})$/.test(trimmed)) {
      blocks.push({ type: 'hr' });
      i++;
      continue;
    }

    // Headings
    const headingMatch = trimmed.match(/^(#{1,4})\s+(.+)$/);
    if (headingMatch) {
      const level = headingMatch[1].length as 1 | 2 | 3 | 4;
      blocks.push({
        type: `h${level}` as 'h1' | 'h2' | 'h3' | 'h4',
        text: headingMatch[2].trim(),
      });
      i++;
      continue;
    }

    // Blockquote
    if (trimmed.startsWith('>')) {
      const quoteLines: string[] = [];
      while (i < lines.length && lines[i].trim().startsWith('>')) {
        quoteLines.push(lines[i].trim().replace(/^>\s?/, ''));
        i++;
      }
      blocks.push({ type: 'blockquote', text: quoteLines.join('\n') });
      continue;
    }

    // GFM Table
    if (
      trimmed.includes('|') &&
      i + 1 < lines.length &&
      /^\s*\|?[\s:-]+\|[\s|:-]*$/.test(lines[i + 1].trim())
    ) {
      const splitRow = (row: string) =>
        row
          .trim()
          .replace(/^\|/, '')
          .replace(/\|$/, '')
          .split('|')
          .map((c) => c.trim());
      const headers = splitRow(trimmed);
      i += 2; // skip header + separator
      const rows: string[][] = [];
      while (i < lines.length && lines[i].trim().includes('|') && lines[i].trim() !== '') {
        rows.push(splitRow(lines[i]));
        i++;
      }
      blocks.push({ type: 'table', headers, rows });
      continue;
    }

    // Unordered list
    if (/^[-*+]\s+/.test(trimmed)) {
      const items: string[] = [];
      while (i < lines.length && /^[-*+]\s+/.test(lines[i].trim())) {
        items.push(lines[i].trim().replace(/^[-*+]\s+/, ''));
        i++;
      }
      blocks.push({ type: 'ul', items });
      continue;
    }

    // Ordered list
    if (/^\d+\.\s+/.test(trimmed)) {
      const items: string[] = [];
      while (i < lines.length && /^\d+\.\s+/.test(lines[i].trim())) {
        items.push(lines[i].trim().replace(/^\d+\.\s+/, ''));
        i++;
      }
      blocks.push({ type: 'ol', items });
      continue;
    }

    // Regular paragraph (accumulate consecutive plain lines)
    const paraLines: string[] = [trimmed];
    i++;
    while (i < lines.length) {
      const next = lines[i].trim();
      if (
        !next ||
        next.startsWith('```') ||
        /^#{1,4}\s+/.test(next) ||
        next.startsWith('>') ||
        /^[-*+]\s+/.test(next) ||
        /^\d+\.\s+/.test(next) ||
        /^(-{3,}|\*{3,}|_{3,})$/.test(next) ||
        /^!\[([^\]]*)\]\(([^)]+)\)$/.test(next)
      ) {
        break;
      }
      paraLines.push(next);
      i++;
    }
    blocks.push({ type: 'p', text: paraLines.join(' ') });
  }

  return blocks;
}

export function renderInlineMarkdown(
  text: string,
  options: {
    bionic?: boolean;
    onNavigateLink?: (target: string) => void;
    keyPrefix: string;
  }
): React.ReactNode {
  const { bionic = false, onNavigateLink, keyPrefix } = options;
  // Match inline code, links, bold, italic, strikethrough
  const tokenRegex =
    /(`[^`]+`|\[[^\]]+\]\([^)]+\)|\*\*[^*]+\*\*|__[^_]+__|~~[^~]+~~|\*[^*\n]+\*)/g;

  const nodes: React.ReactNode[] = [];
  let lastIdx = 0;
  let match: RegExpExecArray | null;
  let partIdx = 0;

  while ((match = tokenRegex.exec(text)) !== null) {
    if (match.index > lastIdx) {
      const plain = text.slice(lastIdx, match.index);
      nodes.push(
        bionic ? (
          <React.Fragment key={`${keyPrefix}-p-${partIdx++}`}>
            {applyBionicText(plain, `${keyPrefix}-bp-${partIdx}`)}
          </React.Fragment>
        ) : (
          plain
        )
      );
    }

    const tok = match[0];
    const k = `${keyPrefix}-t-${partIdx++}`;

    if (tok.startsWith('`') && tok.endsWith('`')) {
      nodes.push(
        <code key={k} className="book-inline-code">
          {tok.slice(1, -1)}
        </code>
      );
    } else if (tok.startsWith('[')) {
      const linkMatch = tok.match(/^\[([^\]]+)\]\(([^)]+)\)$/);
      if (linkMatch) {
        const label = linkMatch[1];
        const href = linkMatch[2];
        const isExternal = /^https?:\/\//i.test(href);
        if (!isExternal && onNavigateLink) {
          nodes.push(
            <button
              key={k}
              type="button"
              className="book-internal-link"
              onClick={(e) => {
                e.stopPropagation();
                onNavigateLink(href);
              }}
            >
              {bionic ? applyBionicText(label, `${k}-l`) : label}
            </button>
          );
        } else {
          nodes.push(
            <a
              key={k}
              href={href}
              target="_blank"
              rel="noopener noreferrer"
              className="book-external-link"
              onClick={(e) => e.stopPropagation()}
            >
              {bionic ? applyBionicText(label, `${k}-l`) : label}
            </a>
          );
        }
      }
    } else if (
      (tok.startsWith('**') && tok.endsWith('**')) ||
      (tok.startsWith('__') && tok.endsWith('__'))
    ) {
      nodes.push(<strong key={k}>{tok.slice(2, -2)}</strong>);
    } else if (tok.startsWith('~~') && tok.endsWith('~~')) {
      nodes.push(<del key={k}>{tok.slice(2, -2)}</del>);
    } else if (tok.startsWith('*') && tok.endsWith('*')) {
      nodes.push(<em key={k}>{tok.slice(1, -1)}</em>);
    } else {
      nodes.push(tok);
    }

    lastIdx = tokenRegex.lastIndex;
  }

  if (lastIdx < text.length) {
    const tail = text.slice(lastIdx);
    nodes.push(
      bionic ? (
        <React.Fragment key={`${keyPrefix}-tail`}>
          {applyBionicText(tail, `${keyPrefix}-bt`)}
        </React.Fragment>
      ) : (
        tail
      )
    );
  }

  return nodes;
}

export interface RsvpChunk {
  text: string;
  orpIndex: number;
  weight: number; // relative pause multiplier (e.g. punctuation pause)
}

export function extractRsvpChunks(content: string): RsvpChunk[] {
  const cleaned = stripFrontmatter(content)
    .replace(/```[\s\S]*?```/g, ' [程式碼區塊] ')
    .replace(/!\[[^\]]*\]\([^)]+\)/g, '')
    .replace(/\[([^\]]+)\]\([^)]+\)/g, '$1')
    .replace(/[#>*_`~|]/g, ' ')
    .replace(/\s+/g, ' ')
    .trim();

  if (!cleaned) return [];

  const chunks: RsvpChunk[] = [];
  // Segment into CJK phrases (up to 3-4 chars) and Latin word tokens
  const rawTokens = cleaned.match(
    /[\u4e00-\u9fff\u3400-\u4dbf]+[，。！？；：、]?|[A-Za-z0-9_'-]+[.,!?;:]?|[0-9]+%?/g
  );
  if (!rawTokens) return [];

  for (const tok of rawTokens) {
    if (/^[\u4e00-\u9fff\u3400-\u4dbf]/.test(tok)) {
      const hasEndPunct = /[，。！？；：、]$/.test(tok);
      const punct = hasEndPunct ? tok.slice(-1) : '';
      const pure = hasEndPunct ? tok.slice(0, -1) : tok;
      // Split long CJK string into readable 2-4 char chunks
      let pos = 0;
      while (pos < pure.length) {
        const rem = pure.length - pos;
        const size = rem <= 4 ? rem : 3;
        const piece = pure.slice(pos, pos + size) + (pos + size >= pure.length ? punct : '');
        const orpIndex = piece.length <= 1 ? 0 : Math.floor((piece.length - 1) / 2);
        const weight = /[。！？]$/.test(piece) ? 1.85 : /[，；：、]$/.test(piece) ? 1.35 : 1.0;
        chunks.push({ text: piece, orpIndex, weight });
        pos += size;
      }
    } else {
      const orpIndex =
        tok.length <= 1
          ? 0
          : tok.length <= 5
            ? 1
            : tok.length <= 9
              ? 2
              : tok.length <= 13
                ? 3
                : 4;
      const weight = /[.!?]$/.test(tok) ? 1.8 : /[,;:]$/.test(tok) ? 1.35 : tok.length > 9 ? 1.25 : 1.0;
      chunks.push({ text: tok, orpIndex: Math.min(orpIndex, tok.length - 1), weight });
    }
  }

  return chunks;
}

export function parseCsv(raw: string): { headers: string[]; rows: string[][] } {
  const text = raw.replace(/\r\n/g, '\n').replace(/\r/g, '\n').trim();
  if (!text) return { headers: [], rows: [] };

  const parsedRows: string[][] = [];
  let row: string[] = [];
  let field = '';
  let inQuotes = false;

  for (let i = 0; i < text.length; i++) {
    const ch = text[i];
    if (inQuotes) {
      if (ch === '"') {
        if (text[i + 1] === '"') {
          field += '"';
          i++;
        } else {
          inQuotes = false;
        }
      } else {
        field += ch;
      }
    } else if (ch === '"') {
      inQuotes = true;
    } else if (ch === ',') {
      row.push(field.trim());
      field = '';
    } else if (ch === '\n') {
      row.push(field.trim());
      parsedRows.push(row);
      row = [];
      field = '';
    } else {
      field += ch;
    }
  }
  row.push(field.trim());
  if (row.some((c) => c.length > 0)) {
    parsedRows.push(row);
  }

  if (parsedRows.length === 0) return { headers: [], rows: [] };
  return {
    headers: parsedRows[0],
    rows: parsedRows.slice(1),
  };
}
