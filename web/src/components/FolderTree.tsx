import React, { useEffect, useMemo, useRef, useState } from 'react';
import { isImeComposing, isPlainEnter } from '../utils/ime';
import type {
  CopyToZdocResponse,
  CreateFolderResponse,
  DeleteEntryResponse,
  FolderGroup,
  GDriveSyncPlan,
  RenameEntryResponse,
  StaticBatchDeleteResponse,
  StaticTreeNode,
  StaticTreeResponse,
} from '../types/companion';
import type { SettingsTab } from './SettingsModal';
import {
  FileTypeIcon,
  IconChevronDown,
  IconChevronRight,
  IconCloud,
  IconCopy,
  IconEdit,
  IconFileText,
  IconFolder,
  IconFolderOpen,
  IconGlobe,
  IconMessage,
  IconMore,
  IconPlus,
  IconRefresh,
  IconSearch,
  IconSettings,
  IconSparkle,
  IconTrash,
  IconUpload,
  IconX,
} from './Icons';
import { formatFileSize, getFileTypeMeta } from '../utils/markdown';

interface FolderTreeProps {
  tree: StaticTreeResponse | null;
  gdrivePlan: GDriveSyncPlan | null;
  loading: boolean;
  selectedFilePath: string | null;
  selectedChapterId: string | null;
  activeGroupFilter: string;
  onSelectGroupFilter: (groupId: string) => void;
  onSelectFile: (path: string) => void;
  onSelectChapter: (chapterId: string) => void;
  onRefresh: () => void;
  onCreatedFile: (path: string) => void;
  onRenamedPath: (oldPath: string, newPath: string, kind: 'file' | 'folder') => void;
  onDeletedPath: (deletedPath: string, kind: 'file' | 'folder') => void;
  onOpenGDriveSync: () => void;
  onOpenSettings: (tab?: SettingsTab) => void;
  onNotify: (message: string, isError?: boolean) => void;
}

function filterTreeNodes(nodes: StaticTreeNode[], query: string): StaticTreeNode[] {
  if (!query) return nodes;
  const q = query.toLowerCase();
  const result: StaticTreeNode[] = [];
  for (const node of nodes) {
    const selfMatch =
      node.name.toLowerCase().includes(q) ||
      node.path.toLowerCase().includes(q) ||
      (node.groupName && node.groupName.toLowerCase().includes(q));
    if (node.kind === 'folder') {
      const filteredChildren = filterTreeNodes(node.children || [], query);
      if (selfMatch || filteredChildren.length > 0) {
        result.push({
          ...node,
          children: selfMatch && filteredChildren.length === 0 ? node.children : filteredChildren,
        });
      }
    } else if (selfMatch) {
      result.push(node);
    }
  }
  return result;
}

async function readErrorMessage(res: Response, fallback: string): Promise<string> {
  const txt = await res.text();
  if (!txt) return fallback;
  try {
    const parsed = JSON.parse(txt) as { error?: string };
    if (typeof parsed.error === 'string' && parsed.error.trim()) return parsed.error;
  } catch {
    // ignore
  }
  return txt;
}

export const FolderTree: React.FC<FolderTreeProps> = ({
  tree,
  gdrivePlan,
  loading,
  selectedFilePath,
  selectedChapterId,
  activeGroupFilter,
  onSelectGroupFilter,
  onSelectFile,
  onSelectChapter,
  onRefresh,
  onCreatedFile,
  onRenamedPath,
  onDeletedPath,
  onOpenGDriveSync,
  onOpenSettings,
  onNotify,
}) => {
  const [search, setSearch] = useState('');
  const [sidebarScope, setSidebarScope] = useState<'local' | 'remote'>('local');
  const [collapsed, setCollapsed] = useState<Record<string, boolean>>({});
  const [collapsedGroups, setCollapsedGroups] = useState<Record<string, boolean>>({});
  const [plusMenuOpen, setPlusMenuOpen] = useState(false);
  const [openMenuPath, setOpenMenuPath] = useState<string | null>(null);

  // Create & upload form state
  const [createMode, setCreateMode] = useState<
    'none' | 'file' | 'upload' | 'zdoc-group' | 'subfolder'
  >('none');
  const [targetFolder, setTargetFolder] = useState('');
  const [newItemName, setNewItemName] = useState('');
  const [creating, setCreating] = useState(false);
  const [createError, setCreateError] = useState<string | null>(null);
  const createInputRef = useRef<HTMLInputElement | null>(null);

  // Upload state (images, PDFs, documents, arbitrary files)
  const [uploadFiles, setUploadFiles] = useState<File[]>([]);
  const [uploading, setUploading] = useState(false);
  const [dragOverUpload, setDragOverUpload] = useState(false);
  const uploadInputRef = useRef<HTMLInputElement | null>(null);

  // Inline rename state
  const [renamingNode, setRenamingNode] = useState<StaticTreeNode | null>(null);
  const [renameDraft, setRenameDraft] = useState('');
  const renameInputRef = useRef<HTMLInputElement | null>(null);

  // Delete confirmation state
  const [pendingDelete, setPendingDelete] = useState<StaticTreeNode | null>(null);
  const [deleting, setDeleting] = useState(false);
  const [refreshingRemoteId, setRefreshingRemoteId] = useState<string | null>(null);

  // Batch delete state for local & remote brain / conversations
  const [batchGroup, setBatchGroup] = useState<string | null>(null);
  const [batchSelected, setBatchSelected] = useState<Record<string, boolean>>({});
  const [batchConfirmOpen, setBatchConfirmOpen] = useState(false);
  const [batchDeleting, setBatchDeleting] = useState(false);

  // Instant hover tooltip for full unwrapped directory/file names
  const [hoverTip, setHoverTip] = useState<{
    name: string;
    pathText: string;
    metaText: string;
    top: number;
    left: number;
  } | null>(null);

  const roots = tree?.roots ?? [];
  const groups: FolderGroup[] = tree?.groups ?? [];
  const zdocGroupIds = tree?.zdocGroups ?? [];
  const remoteSourcesMap = useMemo(() => {
    const m = new Map<string, NonNullable<StaticTreeResponse['remoteSources']>[number]>();
    for (const src of tree?.remoteSources ?? []) {
      m.set(`remote/${src.id}`, src);
    }
    return m;
  }, [tree?.remoteSources]);

  useEffect(() => {
    const closeMenus = () => {
      setPlusMenuOpen(false);
      setOpenMenuPath(null);
    };
    window.addEventListener('click', closeMenus);
    return () => window.removeEventListener('click', closeMenus);
  }, []);

  useEffect(() => {
    if (renamingNode) {
      window.setTimeout(() => {
        renameInputRef.current?.focus();
        renameInputRef.current?.select();
      }, 15);
    }
  }, [renamingNode]);

  const { writableFolders, remoteZdocRoots } = useMemo(() => {
    const localOut: StaticTreeNode[] = [];
    const remoteOut: StaticTreeNode[] = [];
    const rZdocRoots: StaticTreeNode[] = [];
    const walk = (nodes: StaticTreeNode[]) => {
      for (const n of nodes) {
        if (n.kind !== 'folder') continue;
        if (n.source === 'zdoc' || n.source === 'workspace') {
          localOut.push(n);
        } else if (n.source === 'remote-zdoc-root') {
          rZdocRoots.push(n);
        } else if (
          n.source === 'remote-zdoc' ||
          (n.source === 'remote' && n.path.split('/').length >= 3)
        ) {
          remoteOut.push(n);
        }
        if (n.children && n.children.length > 0 && n.source.startsWith('remote')) {
          walk(n.children);
        }
      }
    };
    walk(roots);
    return {
      writableFolders: sidebarScope === 'remote' ? remoteOut : localOut,
      remoteZdocRoots: rZdocRoots,
    };
  }, [roots, sidebarScope]);

  const filteredRoots = useMemo(() => {
    const byGroup =
      activeGroupFilter === 'all'
        ? roots
        : roots.filter((r) => (r.groupId || 'uncategorized') === activeGroupFilter);
    return filterTreeNodes(byGroup, search.trim());
  }, [roots, activeGroupFilter, search]);

  const { systemSections, zdocSections, remoteSections, customSections } = useMemo(() => {
    const map = new Map<string, StaticTreeNode[]>();
    for (const root of filteredRoots) {
      const gid = root.groupId || 'custom-folders';
      const arr = map.get(gid) ?? [];
      arr.push(root);
      map.set(gid, arr);
    }

    const sys: Array<{ group: FolderGroup; roots: StaticTreeNode[] }> = [];
    const zdoc: Array<{ group: FolderGroup; roots: StaticTreeNode[] }> = [];
    const remote: Array<{ group: FolderGroup; roots: StaticTreeNode[] }> = [];
    const custom: Array<{ group: FolderGroup; roots: StaticTreeNode[] }> = [];
    const hasSearch = search.trim().length > 0;

    for (const grp of groups) {
      if (activeGroupFilter !== 'all' && grp.id !== activeGroupFilter) continue;
      const items = map.get(grp.id) ?? [];
      map.delete(grp.id);
      if (hasSearch && items.length === 0) continue;

      if (grp.id === 'conversations' || grp.id === 'brain') {
        sys.push({ group: grp, roots: items });
      } else if (grp.id.startsWith('zdoc/')) {
        zdoc.push({ group: grp, roots: items });
      } else if (grp.id.startsWith('remote/')) {
        remote.push({ group: grp, roots: items });
      } else if (items.length > 0) {
        custom.push({ group: grp, roots: items });
      }
    }

    return {
      systemSections: sys,
      zdocSections: zdoc,
      remoteSections: remote,
      customSections: custom,
    };
  }, [filteredRoots, groups, activeGroupFilter, search]);

  const handleRefreshRemoteSource = async (sourceId: string, label: string) => {
    setRefreshingRemoteId(sourceId);
    try {
      const res = await fetch(`/api/remote-sources/${encodeURIComponent(sourceId)}/refresh`, {
        method: 'POST',
      });
      if (!res.ok) throw new Error(await readErrorMessage(res, `HTTP ${res.status}`));
      onNotify(`已重新同步遠端來源「${label}」`);
      onRefresh();
    } catch (err) {
      onNotify(err instanceof Error ? `同步失敗：${err.message}` : '同步失敗', true);
    } finally {
      setRefreshingRemoteId(null);
    }
  };

  const pendingByGroup = useMemo(() => {
    const m = new Map<string, number>();
    for (const g of gdrivePlan?.groups ?? []) {
      m.set(g.groupId, g.pendingCount);
    }
    return m;
  }, [gdrivePlan]);

  const openCreateForm = (
    mode: 'file' | 'upload' | 'zdoc-group' | 'subfolder',
    presetTarget?: string
  ) => {
    setPlusMenuOpen(false);
    setOpenMenuPath(null);
    setCreateError(null);
    setCreateMode(mode);
    if (mode === 'file') {
      const def = presetTarget || writableFolders[0]?.path || '';
      setTargetFolder(def);
      setNewItemName('新增文件.md');
      window.setTimeout(() => {
        const el = createInputRef.current;
        if (el) {
          el.focus();
          el.setSelectionRange(0, '新增文件'.length);
        }
      }, 20);
    } else if (mode === 'upload') {
      const def = presetTarget || writableFolders[0]?.path || '';
      setTargetFolder(def);
      setUploadFiles([]);
      setNewItemName('');
    } else {
      setNewItemName('');
      if (mode === 'subfolder') {
        const def = presetTarget || writableFolders[0]?.path || '';
        setTargetFolder(def);
      } else if (mode === 'zdoc-group') {
        const defaultZdocRoot =
          presetTarget ||
          (sidebarScope === 'remote' ? remoteZdocRoots[0]?.path || 'zdoc' : 'zdoc');
        setTargetFolder(defaultZdocRoot);
      }
      window.setTimeout(() => createInputRef.current?.focus(), 20);
    }
  };

  const handleCreateSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    const cleaned = newItemName.trim().replace(/^\/+/, '');
    if (!cleaned) {
      setCreateError(
        createMode === 'zdoc-group'
          ? '請輸入類群名稱（如 A、B、學習筆記）'
          : createMode === 'subfolder'
            ? '請輸入子資料夾名稱'
            : '請輸入檔名（預設為 新增文件.md）'
      );
      return;
    }

    setCreating(true);
    setCreateError(null);
    try {
      if (createMode === 'zdoc-group') {
        const cleanGroup = cleaned.replace(/^zdoc\//i, '');
        const parentForZdoc = targetFolder && targetFolder.startsWith('remote/') ? targetFolder : 'zdoc';
        const res = await fetch('/api/static/folder', {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({ name: cleanGroup, parentPath: parentForZdoc }),
        });
        if (!res.ok) throw new Error(await readErrorMessage(res, `HTTP ${res.status}`));
        const created: CreateFolderResponse = await res.json();
        setCreateMode('none');
        setNewItemName('');
        onNotify(`已建立類群「${created.path}」`);
        onRefresh();
      } else if (createMode === 'subfolder') {
        if (!targetFolder) {
          throw new Error('請先建立至少一個 zdoc 類群');
        }
        const res = await fetch('/api/static/folder', {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({ name: cleaned, parentPath: targetFolder }),
        });
        if (!res.ok) throw new Error(await readErrorMessage(res, `HTTP ${res.status}`));
        const created: CreateFolderResponse = await res.json();
        setCreateMode('none');
        setNewItemName('');
        onNotify(`已建立資料夾「${created.name}」`);
        onRefresh();
      } else {
        const base = (targetFolder || writableFolders[0]?.path || '').replace(/\/+$/, '');
        if (!base) {
          throw new Error('請先建立一個 zdoc 類群（如 zdoc/A）再新增檔案');
        }
        // 預設一律建立 .md 檔案（若使用者未輸入副檔名則自動補上 .md）
        const finalName = cleaned.includes('.') ? cleaned : `${cleaned}.md`;
        const ext = finalName.split('.').pop()?.toLowerCase();
        const makeStarter = (fname: string) =>
          ext === 'json'
            ? '{\n  "title": "New JSON",\n  "items": []\n}\n'
            : ext === 'csv'
              ? 'name,value,note\nexample,1,initial\n'
              : `# ${fname.replace(/\.[^.]+$/, '')}\n\n在此開始撰寫文件內容。\n`;

        // 若預設「新增文件.md」已存在，自動順延編號（新增文件-2.md ...）讓新增零阻礙
        let chosenName = finalName;
        let createdPath = `${base}/${chosenName}`;
        let res = await fetch('/api/static/file', {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({ path: createdPath, content: makeStarter(chosenName) }),
        });

        if (res.status === 409 && finalName === '新增文件.md') {
          for (let idx = 2; idx <= 50; idx++) {
            chosenName = `新增文件-${idx}.md`;
            createdPath = `${base}/${chosenName}`;
            res = await fetch('/api/static/file', {
              method: 'POST',
              headers: { 'Content-Type': 'application/json' },
              body: JSON.stringify({ path: createdPath, content: makeStarter(chosenName) }),
            });
            if (res.ok || res.status !== 409) break;
          }
        }

        if (!res.ok) throw new Error(await readErrorMessage(res, `HTTP ${res.status}`));
        setCreateMode('none');
        setNewItemName('');
        onNotify(`已建立文件「${chosenName}」`);
        onCreatedFile(createdPath);
      }
    } catch (err) {
      setCreateError(err instanceof Error ? err.message : '建立失敗');
    } finally {
      setCreating(false);
    }
  };

  const appendUploadFiles = (incoming: FileList | File[]) => {
    const arr = Array.from(incoming);
    if (arr.length === 0) return;
    setUploadFiles((prev) => {
      const seen = new Set(prev.map((f) => `${f.name}-${f.size}`));
      const merged = [...prev];
      for (const f of arr) {
        const key = `${f.name}-${f.size}`;
        if (!seen.has(key)) {
          seen.add(key);
          merged.push(f);
        }
      }
      return merged;
    });
    setCreateError(null);
  };

  const handleUploadSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    const base = (targetFolder || writableFolders[0]?.path || '').replace(/\/+$/, '');
    if (!base) {
      setCreateError('請先建立一個 zdoc 類群（如 zdoc/A）再上傳檔案');
      return;
    }
    if (uploadFiles.length === 0) {
      setCreateError('請選擇或拖曳至少一個檔案或圖片');
      return;
    }

    setUploading(true);
    setCreateError(null);
    const uploadedPaths: string[] = [];
    try {
      for (const file of uploadFiles) {
        const url = `/api/static/upload?dir=${encodeURIComponent(base)}&name=${encodeURIComponent(
          file.name
        )}`;
        const res = await fetch(url, {
          method: 'POST',
          headers: {
            'Content-Type': file.type || 'application/octet-stream',
          },
          body: file,
        });
        if (!res.ok) {
          throw new Error(`${file.name}：${await readErrorMessage(res, `HTTP ${res.status}`)}`);
        }
        const data = (await res.json()) as { path: string };
        uploadedPaths.push(data.path);
      }
      setCreateMode('none');
      setUploadFiles([]);
      onNotify(`已上傳 ${uploadedPaths.length} 個檔案至 ${base}`);
      onRefresh();
      if (uploadedPaths.length > 0) {
        onCreatedFile(uploadedPaths[0]);
      }
    } catch (err) {
      setCreateError(err instanceof Error ? err.message : '上傳失敗');
    } finally {
      setUploading(false);
    }
  };

  const handleCopyToZdoc = async (sourcePath: string, targetGroup: string) => {
    setOpenMenuPath(null);
    try {
      const res = await fetch('/api/static/copy-to-zdoc', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ sourcePath, targetGroup }),
      });
      if (!res.ok) throw new Error(await readErrorMessage(res, `HTTP ${res.status}`));
      const data: CopyToZdocResponse = await res.json();
      onNotify(`已歸檔至 ${data.targetPath}`);
      onRefresh();
    } catch (err) {
      onNotify(err instanceof Error ? `歸檔失敗：${err.message}` : '歸檔失敗', true);
    }
  };

  const handleRenameSubmit = async () => {
    if (!renamingNode) return;
    const trimmed = renameDraft.trim();
    if (!trimmed || trimmed === renamingNode.name) {
      setRenamingNode(null);
      return;
    }
    try {
      const res = await fetch('/api/static/rename', {
        method: 'PATCH',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ path: renamingNode.path, newName: trimmed }),
      });
      if (!res.ok) throw new Error(await readErrorMessage(res, `HTTP ${res.status}`));
      const data: RenameEntryResponse = await res.json();
      setRenamingNode(null);
      onNotify(`已重新命名為「${data.name}」`);
      onRenamedPath(data.oldPath, data.newPath, data.kind);
    } catch (err) {
      onNotify(err instanceof Error ? `重命名失敗：${err.message}` : '重命名失敗', true);
      setRenamingNode(null);
    }
  };

  const handleConfirmDelete = async () => {
    if (!pendingDelete) return;
    setDeleting(true);
    try {
      const res = await fetch(
        `/api/static/entry?path=${encodeURIComponent(pendingDelete.path)}`,
        { method: 'DELETE' }
      );
      if (!res.ok) throw new Error(await readErrorMessage(res, `HTTP ${res.status}`));
      const data: DeleteEntryResponse = await res.json();
      const label = pendingDelete.name;
      setPendingDelete(null);
      onNotify(`已刪除「${label}」`);
      onDeletedPath(data.path, data.kind);
    } catch (err) {
      onNotify(err instanceof Error ? `刪除失敗：${err.message}` : '刪除失敗', true);
    } finally {
      setDeleting(false);
    }
  };

  const renderNodeMenu = (node: StaticTreeNode, isRoot: boolean) => {
    if (openMenuPath !== node.path) return null;
    const isWritableFolder =
      node.kind === 'folder' &&
      (node.source === 'zdoc' ||
        node.source === 'workspace' ||
        node.source === 'remote-zdoc-root' ||
        node.source === 'remote-zdoc' ||
        node.source === 'remote');
    const canCopyToZdoc =
      node.kind === 'file' &&
      (node.source === 'conversation' ||
        node.source === 'antigravity' ||
        node.source === 'remote' ||
        node.source === 'remote-brain' ||
        node.source === 'remote-conversation');
    const canRename =
      node.deletable &&
      node.source !== 'conversation' &&
      node.source !== 'remote-conversation' &&
      !(isRoot && (node.source === 'antigravity' || node.source === 'remote-brain'));

    return (
      <div className="popover-menu" onClick={(e) => e.stopPropagation()}>
        {isWritableFolder && (
          <>
            <button
              type="button"
              className="popover-item"
              onClick={() => openCreateForm('file', node.path)}
            >
              <IconFileText size={14} />
              <span>在此新增文件（.md）</span>
            </button>
            <button
              type="button"
              className="popover-item"
              onClick={() => openCreateForm('upload', node.path)}
            >
              <IconUpload size={14} />
              <span>在此上傳檔案／圖片</span>
            </button>
            <button
              type="button"
              className="popover-item"
              onClick={() => openCreateForm('subfolder', node.path)}
            >
              <IconFolder size={14} />
              <span>在此新增子資料夾</span>
            </button>
          </>
        )}

        {canCopyToZdoc && (
          <>
            <div className="popover-sublabel">複製歸檔至本機 zdoc</div>
            {zdocGroupIds.length === 0 ? (
              <button
                type="button"
                className="popover-item"
                onClick={() => openCreateForm('zdoc-group')}
              >
                <IconPlus size={14} />
                <span>先建立 zdoc 類群...</span>
              </button>
            ) : (
              zdocGroupIds.map((gid) => (
                <button
                  key={gid}
                  type="button"
                  className="popover-item"
                  onClick={() => handleCopyToZdoc(node.path, gid)}
                >
                  <IconCopy size={13} />
                  <span>{gid}</span>
                </button>
              ))
            )}
          </>
        )}

        {node.deletable && (
          <>
            <div className="popover-sep" />
            {canRename && (
              <button
                type="button"
                className="popover-item"
                onClick={() => {
                  setOpenMenuPath(null);
                  setRenamingNode(node);
                  setRenameDraft(node.name);
                }}
              >
                <IconEdit size={14} />
                <span>重新命名</span>
              </button>
            )}
            <button
              type="button"
              className="popover-item danger"
              onClick={() => {
                setOpenMenuPath(null);
                setHoverTip(null);
                setPendingDelete(node);
              }}
            >
              <IconTrash size={14} />
              <span>
                {node.source === 'conversation' || node.source === 'remote-conversation'
                  ? '刪除對話紀錄'
                  : isRoot && (node.source === 'antigravity' || node.source === 'remote-brain')
                    ? '刪除 brain 資料夾'
                    : `刪除${node.kind === 'folder' ? '資料夾' : '檔案'}`}
              </span>
            </button>
          </>
        )}
      </div>
    );
  };

  const showNodeTooltip = (node: StaticTreeNode, el: HTMLDivElement) => {
    const rect = el.getBoundingClientRect();
    const maxTop = Math.max(12, window.innerHeight - 110);
    const clampedTop = Math.min(Math.max(12, rect.top - 4), maxTop);
    const left = Math.min(rect.right + 10, window.innerWidth - 340);
    const metaText =
      node.kind === 'folder'
        ? `${node.fileCount} 個可見檔案`
        : `${formatFileSize(node.size)}${node.source === 'conversation' ? ' · 對話紀錄' : ''}`;
    setHoverTip({
      name: node.name,
      pathText: node.physicalPath || node.path,
      metaText,
      top: clampedTop,
      left,
    });
  };

  const handleToggleBatchGroup = (groupKey: string) => {
    setBatchConfirmOpen(false);
    setBatchSelected({});
    setBatchGroup((curr) => (curr === groupKey ? null : groupKey));
  };

  const handleToggleBatchItem = (path: string) => {
    setBatchConfirmOpen(false);
    setBatchSelected((prev) => ({ ...prev, [path]: !prev[path] }));
  };

  const handleBatchSelectAll = (items: StaticTreeNode[], selectAll: boolean) => {
    setBatchConfirmOpen(false);
    if (!selectAll) {
      setBatchSelected({});
      return;
    }
    const next: Record<string, boolean> = {};
    for (const item of items) {
      next[item.path] = true;
    }
    setBatchSelected(next);
  };

  const handleConfirmBatchDelete = async () => {
    const paths = Object.entries(batchSelected)
      .filter(([, checked]) => checked)
      .map(([p]) => p);
    if (paths.length === 0) return;

    setBatchDeleting(true);
    try {
      const res = await fetch('/api/static/batch-delete', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ paths }),
      });
      if (!res.ok) throw new Error(await readErrorMessage(res, `HTTP ${res.status}`));
      const result: StaticBatchDeleteResponse = await res.json();
      if (result.failedCount === 0) {
        onNotify(`已批量刪除 ${result.deletedCount} 個項目`);
      } else {
        onNotify(
          `已刪除 ${result.deletedCount} 個項目，${result.failedCount} 個失敗`,
          true
        );
      }
      setBatchSelected({});
      setBatchConfirmOpen(false);
      setBatchGroup(null);
      if (selectedFilePath && result.deleted.some((d) => selectedFilePath === d || selectedFilePath.startsWith(`${d}/`))) {
        onDeletedPath(selectedFilePath, 'file');
      } else {
        onRefresh();
      }
    } catch (err) {
      onNotify(err instanceof Error ? `批量刪除失敗：${err.message}` : '批量刪除失敗', true);
    } finally {
      setBatchDeleting(false);
    }
  };

  const renderNode = (
    node: StaticTreeNode,
    depth: number,
    isRoot: boolean,
    inBatchMode = false
  ) => {
    const isFolder = node.kind === 'folder';
    const isCollapsed = search.trim() ? false : !!collapsed[node.path];
    const isSelectedFile = !isFolder && selectedFilePath === node.path;
    const isSelectedChapter = isRoot && isFolder && selectedChapterId === node.id;
    const isRenaming = renamingNode?.path === node.path;
    const isBatchChecked = inBatchMode && isRoot && Boolean(batchSelected[node.path]);
    const ft = getFileTypeMeta(node.fileType);
    const hasMenu =
      !inBatchMode &&
      (node.deletable ||
        node.source === 'remote-zdoc-root' ||
        (node.kind === 'file' &&
          (node.source === 'conversation' ||
            node.source === 'antigravity' ||
            node.source === 'remote' ||
            node.source === 'remote-brain' ||
            node.source === 'remote-conversation')));

    return (
      <div key={node.path}>
        <div
          className={`tree-row ${isRoot ? 'is-root' : ''} ${
            isSelectedChapter ? 'active-chapter' : ''
          } ${isSelectedFile ? 'active-file' : ''} ${isBatchChecked ? 'is-batch-checked' : ''}`}
          style={{ paddingLeft: `${(isFolder ? 6 : 16) + depth * 14}px` }}
          onMouseEnter={(e) => {
            if (!isRenaming && openMenuPath !== node.path) {
              showNodeTooltip(node, e.currentTarget);
            }
          }}
          onMouseLeave={() => {
            setHoverTip((curr) => (curr?.pathText === (node.physicalPath || node.path) ? null : curr));
          }}
          onClick={() => {
            if (inBatchMode && isRoot) {
              handleToggleBatchItem(node.path);
              return;
            }
            if (isRenaming) return;
            setHoverTip(null);
            if (isFolder) {
              if (isRoot) onSelectChapter(node.id);
              else setCollapsed((p) => ({ ...p, [node.path]: !p[node.path] }));
            } else {
              onSelectFile(node.path);
            }
          }}
          onKeyDown={(e) => {
            if (
              !inBatchMode &&
              e.key === 'F2' &&
              node.deletable &&
              node.source !== 'conversation' &&
              node.source !== 'remote-conversation' &&
              !(isRoot && (node.source === 'antigravity' || node.source === 'remote-brain')) &&
              !isRenaming
            ) {
              e.preventDefault();
              setRenamingNode(node);
              setRenameDraft(node.name);
            }
          }}
          tabIndex={0}
          title={`${node.name}\n${node.physicalPath || node.path}`}
        >
          {inBatchMode && isRoot && (
            <input
              type="checkbox"
              className="tree-batch-checkbox"
              checked={isBatchChecked}
              onClick={(e) => e.stopPropagation()}
              onChange={() => handleToggleBatchItem(node.path)}
              aria-label={`選取 ${node.name}`}
            />
          )}

          {isFolder && (
            <button
              type="button"
              className="tree-chevron"
              onClick={(e) => {
                e.stopPropagation();
                setCollapsed((p) => ({ ...p, [node.path]: !p[node.path] }));
              }}
              aria-label={isCollapsed ? '展開' : '收合'}
            >
              {isCollapsed ? <IconChevronRight size={13} /> : <IconChevronDown size={13} />}
            </button>
          )}

          <span className="tree-node-icon">
            {isFolder ? (
              isCollapsed ? <IconFolder size={15} /> : <IconFolderOpen size={15} />
            ) : node.source === 'conversation' || node.source === 'remote-conversation' ? (
              <IconMessage size={14} />
            ) : (
              <FileTypeIcon fileType={node.fileType} size={14} />
            )}
          </span>

          {isRenaming ? (
            <input
              ref={renameInputRef}
              type="text"
              className="tree-rename-input"
              value={renameDraft}
              onClick={(e) => e.stopPropagation()}
              onChange={(e) => setRenameDraft(e.target.value)}
              onBlur={handleRenameSubmit}
              onKeyDown={(e) => {
                if (isPlainEnter(e)) {
                  e.preventDefault();
                  handleRenameSubmit();
                } else if (e.key === 'Escape' && !isImeComposing(e)) {
                  setRenamingNode(null);
                }
              }}
            />
          ) : (
            <span className="tree-node-name">{node.name}</span>
          )}

          {!isRenaming && isFolder && <span className="tree-node-count">{node.fileCount}</span>}
          {!isRenaming && !isFolder && node.source !== 'conversation' && node.source !== 'remote-conversation' && (
            <span className={`ft-tag ${ft.cls}`}>{ft.tag}</span>
          )}

          {!isRenaming && hasMenu && (
            <button
              type="button"
              className={`tree-more-btn ${openMenuPath === node.path ? 'open' : ''}`}
              onClick={(e) => {
                e.stopPropagation();
                setHoverTip(null);
                setPlusMenuOpen(false);
                setOpenMenuPath((curr) => (curr === node.path ? null : node.path));
              }}
              aria-label="更多操作"
            >
              <IconMore size={14} />
            </button>
          )}

          {renderNodeMenu(node, isRoot)}
        </div>

        {/* Inline Delete Confirmation */}
        {pendingDelete?.path === node.path && (
          <div className="tree-confirm-bar" onClick={(e) => e.stopPropagation()}>
            <div className="tree-confirm-msg">
              {node.source === 'conversation' || node.source === 'remote-conversation' ? (
                <>
                  確定刪除對話紀錄「<strong>{node.name}</strong>」？（將移除對話日誌，不影響 brain 產出檔）
                </>
              ) : isRoot && (node.source === 'antigravity' || node.source === 'remote-brain') ? (
                <>
                  確定刪除 brain 資料夾「<strong>{node.name}</strong>」（含目錄內全部檔案）？
                </>
              ) : (
                <>
                  確定刪除{node.kind === 'folder' ? `資料夾（含 ${node.fileCount} 檔）` : '檔案'}「
                  <strong>{node.name}</strong>」？
                </>
              )}
            </div>
            <div className="tree-confirm-btns">
              <button
                type="button"
                className="btn-secondary btn-sm"
                onClick={() => setPendingDelete(null)}
                disabled={deleting}
              >
                取消
              </button>
              <button
                type="button"
                className="btn-danger btn-sm"
                onClick={handleConfirmDelete}
                disabled={deleting}
              >
                {deleting ? '刪除中...' : '確認刪除'}
              </button>
            </div>
          </div>
        )}

        {isFolder && !isCollapsed && node.children && node.children.length > 0 && (
          <div>{node.children.map((child) => renderNode(child, depth + 1, false))}</div>
        )}
      </div>
    );
  };

  const renderGroupSection = (
    group: FolderGroup,
    groupRoots: StaticTreeNode[],
    mode: 'system' | 'zdoc' | 'remote' = 'system'
  ) => {
    const isZdocGroup = mode === 'zdoc';
    const isRemoteGroup = mode === 'remote';
    const isGroupCollapsed = !search.trim() && !!collapsedGroups[group.id];
    const singleRootNode = isZdocGroup || isRemoteGroup ? groupRoots[0] : null;
    const pendingCnt = isZdocGroup ? pendingByGroup.get(group.id) ?? 0 : 0;
    const remoteMeta = isRemoteGroup ? remoteSourcesMap.get(group.id) : undefined;

    return (
      <div key={group.id} className="tree-group">
        <div
          className="tree-group-head"
          onClick={() => setCollapsedGroups((p) => ({ ...p, [group.id]: !p[group.id] }))}
          title={
            remoteMeta
              ? `${remoteMeta.name} (SSH) · ${remoteMeta.endpointDisplay}${
                  remoteMeta.lastError ? `\n錯誤：${remoteMeta.lastError}` : ''
                }`
              : undefined
          }
        >
          {isGroupCollapsed ? <IconChevronRight size={13} /> : <IconChevronDown size={13} />}
          {group.id === 'conversations' ? (
            <IconMessage size={13} style={{ color: group.color, flexShrink: 0 }} />
          ) : group.id === 'brain' ? (
            <IconSparkle size={13} style={{ color: group.color, flexShrink: 0 }} />
          ) : isRemoteGroup ? (
            <span
              className={`status-dot ${remoteMeta?.connected ? 'done' : 'error'}`}
              style={{ flexShrink: 0 }}
            />
          ) : (
            <span className="group-dot" style={{ backgroundColor: group.color }} />
          )}
          <span className="tree-group-label">{group.name}</span>
          {isRemoteGroup && remoteMeta && (
            <span className={`tree-remote-tag ${remoteMeta.kind}`}>{remoteMeta.kindLabel}</span>
          )}
          {pendingCnt > 0 && (
            <span
              className="tree-gdrive-pending"
              title={`有 ${pendingCnt} 個檔案待同步至 Google Drive`}
            >
              {pendingCnt}
            </span>
          )}
          <span className="tree-group-cnt">
            {singleRootNode ? singleRootNode.fileCount : groupRoots.length}
          </span>
          {(group.id === 'conversations' || group.id === 'brain') && groupRoots.length > 0 && (
            <button
              type="button"
              className={`tree-group-batch-btn ${batchGroup === group.id ? 'active' : ''}`}
              onClick={(e) => {
                e.stopPropagation();
                if (isGroupCollapsed) {
                  setCollapsedGroups((p) => ({ ...p, [group.id]: false }));
                }
                handleToggleBatchGroup(group.id as 'conversations' | 'brain');
              }}
              title={batchGroup === group.id ? '結束批量刪除' : `批量刪除 ${group.id}`}
              aria-label={`批量刪除 ${group.id}`}
            >
              <IconTrash size={11} />
              <span>{batchGroup === group.id ? '完成' : '批量'}</span>
            </button>
          )}
          {isZdocGroup && singleRootNode && (
            <button
              type="button"
              className="tree-group-quick-add"
              onClick={(e) => {
                e.stopPropagation();
                openCreateForm('file', singleRootNode.path);
              }}
              title={`在 ${group.name} 新增檔案`}
              aria-label={`在 ${group.name} 新增檔案`}
            >
              <IconPlus size={12} />
            </button>
          )}
          {isRemoteGroup && remoteMeta && (
            <button
              type="button"
              className="tree-group-quick-add"
              disabled={refreshingRemoteId === remoteMeta.id}
              onClick={(e) => {
                e.stopPropagation();
                handleRefreshRemoteSource(remoteMeta.id, remoteMeta.name);
              }}
              title={`重新同步遠端來源「${remoteMeta.name}」`}
              aria-label={`重新同步 ${remoteMeta.name}`}
            >
              <IconRefresh size={11} />
            </button>
          )}
        </div>

        {!isGroupCollapsed && (
          <div>
            {batchGroup === group.id && (group.id === 'conversations' || group.id === 'brain') && (
              <div className="tree-batch-bar" onClick={(e) => e.stopPropagation()}>
                {(() => {
                  const selectedCnt = groupRoots.filter((r) => batchSelected[r.path]).length;
                  const allSelected =
                    groupRoots.length > 0 && selectedCnt === groupRoots.length;
                  return (
                    <>
                      <div className="tree-batch-row">
                        <button
                          type="button"
                          className="btn-ghost btn-sm"
                          onClick={() => handleBatchSelectAll(groupRoots, !allSelected)}
                        >
                          {allSelected ? '取消全選' : '全選'}
                        </button>
                        <span className="tree-batch-cnt">已選 {selectedCnt} 項</span>
                        <button
                          type="button"
                          className="btn-danger btn-sm"
                          disabled={selectedCnt === 0 || batchDeleting}
                          onClick={() => setBatchConfirmOpen(true)}
                        >
                          <IconTrash size={11} />
                          刪除 ({selectedCnt})
                        </button>
                      </div>
                      {batchConfirmOpen && selectedCnt > 0 && (
                        <div className="tree-batch-confirm">
                          <span>確定永久刪除這 {selectedCnt} 個項目？</span>
                          <div className="tree-batch-confirm-btns">
                            <button
                              type="button"
                              className="btn-secondary btn-sm"
                              onClick={() => setBatchConfirmOpen(false)}
                              disabled={batchDeleting}
                            >
                              取消
                            </button>
                            <button
                              type="button"
                              className="btn-danger btn-sm"
                              onClick={handleConfirmBatchDelete}
                              disabled={batchDeleting}
                            >
                              {batchDeleting ? '刪除中...' : '確認刪除'}
                            </button>
                          </div>
                        </div>
                      )}
                    </>
                  );
                })()}
              </div>
            )}
            {isRemoteGroup && remoteMeta && !remoteMeta.connected ? (
              <div className="tree-remote-err-hint">
                連線異常：{remoteMeta.lastError || '無法連線至遠端伺服器'}
              </div>
            ) : groupRoots.length === 0 ? (
              <div className="tree-group-drop-hint">
                {group.id === 'conversations'
                  ? '尚無偵測到 Antigravity 對話紀錄'
                  : group.id === 'brain'
                    ? '尚無偵測到 Brain 產出文件'
                    : '此類群尚無檔案'}
              </div>
            ) : isZdocGroup && singleRootNode ? (
              <>{renderNode(singleRootNode, 0, true)}</>
            ) : isRemoteGroup && singleRootNode ? (
              (() => {
                const remoteChildren = singleRootNode.children ?? [];
                const rConv = remoteChildren.find((c) => c.source === 'remote-conversations-root');
                const rBrain = remoteChildren.find((c) => c.source === 'remote-brain-root');
                const rZdoc = remoteChildren.find((c) => c.source === 'remote-zdoc-root');
                const rOthers = remoteChildren.filter(
                  (c) =>
                    c.source !== 'remote-conversations-root' &&
                    c.source !== 'remote-brain-root' &&
                    c.source !== 'remote-zdoc-root'
                );

                const zdocDotColors = ['#2563eb', '#059669', '#d97706', '#db2777', '#7c3aed', '#0891b2'];
                const rZdocFolders = (rZdoc?.children ?? []).filter((c) => c.kind === 'folder');
                const rZdocLooseFiles = (rZdoc?.children ?? []).filter((c) => c.kind !== 'folder');

                const renderRemoteSysSub = (
                  subRoot: StaticTreeNode | undefined,
                  label: string,
                  iconKind: 'conv' | 'brain',
                  color: string,
                  emptyText: string
                ) => {
                  if (!subRoot) return null;
                  const subKey = subRoot.path;
                  const subItems = subRoot.children ?? [];
                  const subCollapsed = !search.trim() && !!collapsedGroups[subKey];
                  const inSubBatch = batchGroup === subKey;
                  const selectedCnt = subItems.filter((r) => batchSelected[r.path]).length;
                  const allSelected = subItems.length > 0 && selectedCnt === subItems.length;
                  return (
                    <div key={subKey} className="tree-group">
                      <div
                        className="tree-group-head"
                        onClick={() =>
                          setCollapsedGroups((p) => ({ ...p, [subKey]: !p[subKey] }))
                        }
                      >
                        {subCollapsed ? (
                          <IconChevronRight size={13} />
                        ) : (
                          <IconChevronDown size={13} />
                        )}
                        {iconKind === 'conv' ? (
                          <IconMessage size={13} style={{ color, flexShrink: 0 }} />
                        ) : (
                          <IconSparkle size={13} style={{ color, flexShrink: 0 }} />
                        )}
                        <span className="tree-group-label">{label}</span>
                        <span className="tree-group-cnt">{subItems.length}</span>
                        {subItems.length > 0 && (
                          <button
                            type="button"
                            className={`tree-group-batch-btn ${inSubBatch ? 'active' : ''}`}
                            onClick={(e) => {
                              e.stopPropagation();
                              if (subCollapsed) {
                                setCollapsedGroups((p) => ({ ...p, [subKey]: false }));
                              }
                              handleToggleBatchGroup(subKey);
                            }}
                            title={inSubBatch ? '結束批量刪除' : `批量刪除遠端 ${label}`}
                          >
                            <IconTrash size={11} />
                            <span>{inSubBatch ? '完成' : '批量'}</span>
                          </button>
                        )}
                      </div>
                      {!subCollapsed && (
                        <div>
                          {inSubBatch && (
                            <div className="tree-batch-bar" onClick={(e) => e.stopPropagation()}>
                              <div className="tree-batch-row">
                                <button
                                  type="button"
                                  className="btn-ghost btn-sm"
                                  onClick={() => handleBatchSelectAll(subItems, !allSelected)}
                                >
                                  {allSelected ? '取消全選' : '全選'}
                                </button>
                                <span className="tree-batch-cnt">已選 {selectedCnt} 項</span>
                                <button
                                  type="button"
                                  className="btn-danger btn-sm"
                                  disabled={selectedCnt === 0 || batchDeleting}
                                  onClick={() => setBatchConfirmOpen(true)}
                                >
                                  <IconTrash size={11} />
                                  刪除 ({selectedCnt})
                                </button>
                              </div>
                              {batchConfirmOpen && selectedCnt > 0 && (
                                <div className="tree-batch-confirm">
                                  <span>確定永久刪除遠端這 {selectedCnt} 個項目？</span>
                                  <div className="tree-batch-confirm-btns">
                                    <button
                                      type="button"
                                      className="btn-secondary btn-sm"
                                      onClick={() => setBatchConfirmOpen(false)}
                                      disabled={batchDeleting}
                                    >
                                      取消
                                    </button>
                                    <button
                                      type="button"
                                      className="btn-danger btn-sm"
                                      onClick={handleConfirmBatchDelete}
                                      disabled={batchDeleting}
                                    >
                                      {batchDeleting ? '刪除中...' : '確認刪除'}
                                    </button>
                                  </div>
                                </div>
                              )}
                            </div>
                          )}
                          {subItems.length === 0 ? (
                            <div className="tree-group-drop-hint">{emptyText}</div>
                          ) : (
                            subItems.map((item) => renderNode(item, 0, true, inSubBatch))
                          )}
                        </div>
                      )}
                    </div>
                  );
                };

                return (
                  <div className="tree-remote-structured">
                    {renderRemoteSysSub(
                      rConv,
                      'conversations（對話紀錄）',
                      'conv',
                      '#0891b2',
                      '尚無偵測到遠端對話紀錄'
                    )}
                    {renderRemoteSysSub(
                      rBrain,
                      'brain（產出文件）',
                      'brain',
                      '#7c3aed',
                      '尚無偵測到遠端 Brain 產出文件'
                    )}

                    {rZdoc && (
                      <>
                        <div className="tree-zdoc-bar">
                          <div className="tree-zdoc-bar-top">
                            <span className="tree-zdoc-bar-title">zdoc 文件庫</span>
                            <span className="tree-group-cnt">{rZdoc.fileCount}</span>
                          </div>
                          <div className="tree-zdoc-bar-grid">
                            <button
                              type="button"
                              className="tree-zdoc-action-btn"
                              onClick={() => openCreateForm('zdoc-group', rZdoc.path)}
                              title="新增遠端 zdoc 類群（如 zdoc/A）"
                            >
                              <IconPlus size={12} />
                              <span>新增類群</span>
                            </button>
                            <button
                              type="button"
                              className="tree-zdoc-action-btn"
                              onClick={() => {
                                if (rZdocFolders.length === 0) {
                                  onNotify('請先建立至少一個遠端 zdoc 類群（如 zdoc/A）再上傳檔案', true);
                                  openCreateForm('zdoc-group', rZdoc.path);
                                } else {
                                  openCreateForm('upload', rZdocFolders[0].path);
                                }
                              }}
                              title="上傳檔案或圖片至遠端 zdoc 類群"
                            >
                              <IconUpload size={12} />
                              <span>上傳檔案</span>
                            </button>
                          </div>
                        </div>

                        {rZdocFolders.length === 0 && rZdocLooseFiles.length === 0 ? (
                          <button
                            type="button"
                            className="tree-zdoc-empty-cta"
                            onClick={() => openCreateForm('zdoc-group', rZdoc.path)}
                          >
                            <IconPlus size={14} />
                            <span>新增第一個 zdoc 類群（如 zdoc/A）</span>
                          </button>
                        ) : (
                          <>
                            {rZdocFolders.map((grpFolder, idx) => {
                              const grpKey = grpFolder.path;
                              const grpCollapsed = !search.trim() && !!collapsedGroups[grpKey];
                              const dotColor = zdocDotColors[idx % zdocDotColors.length];
                              return (
                                <div key={grpKey} className="tree-group">
                                  <div
                                    className="tree-group-head"
                                    onClick={() =>
                                      setCollapsedGroups((p) => ({ ...p, [grpKey]: !p[grpKey] }))
                                    }
                                  >
                                    {grpCollapsed ? (
                                      <IconChevronRight size={13} />
                                    ) : (
                                      <IconChevronDown size={13} />
                                    )}
                                    <span
                                      className="group-dot"
                                      style={{ backgroundColor: dotColor }}
                                    />
                                    <span className="tree-group-label">
                                      zdoc/{grpFolder.name}
                                    </span>
                                    <span className="tree-group-cnt">{grpFolder.fileCount}</span>
                                    <button
                                      type="button"
                                      className="tree-group-quick-add"
                                      onClick={(e) => {
                                        e.stopPropagation();
                                        openCreateForm('file', grpFolder.path);
                                      }}
                                      title={`在 zdoc/${grpFolder.name} 新增檔案`}
                                      aria-label={`在 zdoc/${grpFolder.name} 新增檔案`}
                                    >
                                      <IconPlus size={12} />
                                    </button>
                                  </div>
                                  {!grpCollapsed && (
                                    <div>{renderNode(grpFolder, 0, true)}</div>
                                  )}
                                </div>
                              );
                            })}
                            {rZdocLooseFiles.length > 0 && (
                              <div className="tree-group">
                                {rZdocLooseFiles.map((fileNode) => renderNode(fileNode, 0, false))}
                              </div>
                            )}
                          </>
                        )}
                      </>
                    )}

                    {rOthers.length > 0 && (
                      <div className="tree-group" style={{ marginTop: 8 }}>
                        <div className="tree-zdoc-bar">
                          <div className="tree-zdoc-bar-top">
                            <span className="tree-zdoc-bar-title">遠端其他目錄</span>
                            <span className="tree-group-cnt">{rOthers.length}</span>
                          </div>
                        </div>
                        {rOthers.map((child) => renderNode(child, 0, false))}
                      </div>
                    )}
                  </div>
                );
              })()
            ) : (
              groupRoots.map((root) => renderNode(root, 0, true, batchGroup === group.id))
            )}
          </div>
        )}
      </div>
    );
  };

  return (
    <aside className="folder-sidebar">
      {/* Layer 1: Header + Quick Actions */}
      <div className="sidebar-head">
        <div className="sidebar-title">
          <span>知識目錄</span>
          <span className="sidebar-count">{tree?.totalFiles ?? 0}</span>
        </div>
        <div className="sidebar-head-actions">
          <button
            type="button"
            className="btn-icon sm"
            onClick={onRefresh}
            disabled={loading}
            title="重新掃描 ~/.gemini/antigravity"
            aria-label="重新掃描"
          >
            <IconRefresh size={14} />
          </button>
          <button
            type="button"
            className={`btn-icon sm ${plusMenuOpen ? 'active' : ''}`}
            onClick={(e) => {
              e.stopPropagation();
              setOpenMenuPath(null);
              setPlusMenuOpen((v) => !v);
            }}
            title="新增 zdoc 類群或檔案"
            aria-label="新增選單"
          >
            <IconPlus size={15} />
          </button>

          {plusMenuOpen && (
            <div className="popover-menu" onClick={(e) => e.stopPropagation()}>
              <button
                type="button"
                className="popover-item"
                onClick={() => openCreateForm('file')}
              >
                <IconFileText size={14} />
                <span>新增 zdoc 文件（新增文件.md）</span>
              </button>
              <button
                type="button"
                className="popover-item"
                onClick={() => openCreateForm('upload')}
              >
                <IconUpload size={14} />
                <span>上傳檔案／圖片至 zdoc</span>
              </button>
              <button
                type="button"
                className="popover-item"
                onClick={() => openCreateForm('zdoc-group')}
              >
                <IconFolder size={14} />
                <span>新增 zdoc 類群（如 zdoc/A）</span>
              </button>
              <div className="popover-sep" />
              <button
                type="button"
                className="popover-item"
                onClick={() => {
                  setPlusMenuOpen(false);
                  onOpenSettings('remote');
                }}
              >
                <IconGlobe size={14} />
                <span>透過 SSH 連線遠端電腦目錄</span>
              </button>
              <button
                type="button"
                className="popover-item"
                onClick={() => {
                  setPlusMenuOpen(false);
                  onOpenGDriveSync();
                }}
              >
                <IconCloud size={14} />
                <span>手動更新 zdoc 至 Google Drive</span>
              </button>
            </div>
          )}
        </div>
      </div>

      {/* Layer 2: Local / Remote Scope Switch + Compact Search + Group Filter */}
      <div className="sidebar-controls">
        <div className="sidebar-scope-tabs" role="tablist" aria-label="知識目錄來源切換">
          <button
            type="button"
            role="tab"
            aria-selected={sidebarScope === 'local'}
            className={`sidebar-scope-tab ${sidebarScope === 'local' ? 'active' : ''}`}
            onClick={() => {
              setSidebarScope('local');
              if (activeGroupFilter.startsWith('remote/')) {
                onSelectGroupFilter('all');
              }
            }}
          >
            <span>Local</span>
            <span className="sidebar-scope-cnt">
              {groups.filter((g) => !g.id.startsWith('remote/')).length}
            </span>
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={sidebarScope === 'remote'}
            className={`sidebar-scope-tab ${sidebarScope === 'remote' ? 'active' : ''}`}
            onClick={() => {
              setSidebarScope('remote');
              if (activeGroupFilter !== 'all' && !activeGroupFilter.startsWith('remote/')) {
                onSelectGroupFilter('all');
              }
            }}
          >
            <span>遠端知識目錄</span>
            <span className="sidebar-scope-cnt">
              {groups.filter((g) => g.id.startsWith('remote/')).length}
            </span>
          </button>
        </div>

        <div className="sidebar-search-box">
          <IconSearch size={14} className="search-ico" />
          <input
            type="text"
            className="sidebar-search-input"
            placeholder={
              sidebarScope === 'local'
                ? '篩選本機對話、產出或 zdoc...'
                : '篩選遠端主機對話、產出或 zdoc...'
            }
            value={search}
            onChange={(e) => setSearch(e.target.value)}
          />
          {search && (
            <button
              type="button"
              className="sidebar-search-clear"
              onClick={() => setSearch('')}
              aria-label="清除"
            >
              <IconX size={13} />
            </button>
          )}
        </div>

        <div className="sidebar-filter-row">
          <select
            className="sidebar-group-select"
            value={activeGroupFilter}
            onChange={(e) => onSelectGroupFilter(e.target.value)}
            aria-label="依類群篩選"
          >
            <option value="all">
              {sidebarScope === 'local'
                ? `全部 Local 類群 (${groups.filter((g) => !g.id.startsWith('remote/')).length})`
                : `全部遠端主機 (${groups.filter((g) => g.id.startsWith('remote/')).length})`}
            </option>
            {groups
              .filter((grp) =>
                sidebarScope === 'local'
                  ? !grp.id.startsWith('remote/')
                  : grp.id.startsWith('remote/')
              )
              .map((grp) => (
                <option key={grp.id} value={grp.id}>
                  {grp.name}
                </option>
              ))}
          </select>
        </div>
      </div>

      {/* Inline Create / Upload Form */}
      {createMode === 'upload' ? (
        <form className="sidebar-inline-form" onSubmit={handleUploadSubmit}>
          <div className="inline-form-title">上傳檔案／圖片至 zdoc</div>
          <select
            className="ui-select sm"
            value={targetFolder}
            onChange={(e) => setTargetFolder(e.target.value)}
          >
            {writableFolders.length > 0 ? (
              writableFolders.map((f) => (
                <option key={f.path} value={f.path}>
                  {f.path}/
                </option>
              ))
            ) : (
              <option value="">（請先建立 zdoc 類群）</option>
            )}
          </select>

          <input
            ref={uploadInputRef}
            type="file"
            multiple
            accept="*/*"
            style={{ display: 'none' }}
            onChange={(e) => {
              if (e.target.files) appendUploadFiles(e.target.files);
              e.target.value = '';
            }}
          />

          <div
            className={`upload-dropzone ${dragOverUpload ? 'drag-over' : ''}`}
            onClick={() => uploadInputRef.current?.click()}
            onDragOver={(e) => {
              e.preventDefault();
              setDragOverUpload(true);
            }}
            onDragLeave={() => setDragOverUpload(false)}
            onDrop={(e) => {
              e.preventDefault();
              setDragOverUpload(false);
              if (e.dataTransfer.files) appendUploadFiles(e.dataTransfer.files);
            }}
            role="button"
            tabIndex={0}
            onKeyDown={(e) => {
              if (e.key === 'Enter' || e.key === ' ') {
                e.preventDefault();
                uploadInputRef.current?.click();
              }
            }}
          >
            <IconUpload size={16} />
            <div className="upload-dropzone-text">點此選擇或拖曳檔案／圖片</div>
            <div className="upload-dropzone-hint">
              支援圖片（PNG/JPG/WebP/SVG）、PDF、MD、JSON、CSV 等任意檔案
            </div>
          </div>

          {uploadFiles.length > 0 && (
            <div className="upload-file-list">
              {uploadFiles.map((f, idx) => (
                <div key={`${f.name}-${f.size}-${idx}`} className="upload-file-item">
                  <span className="upload-file-name" title={f.name}>
                    {f.name}
                  </span>
                  <span className="upload-file-size">{formatFileSize(f.size)}</span>
                  <button
                    type="button"
                    className="btn-icon sm"
                    onClick={() =>
                      setUploadFiles((prev) => prev.filter((_, i) => i !== idx))
                    }
                    aria-label="移除檔案"
                  >
                    <IconX size={11} />
                  </button>
                </div>
              ))}
            </div>
          )}

          {createError && <div className="inline-form-error">{createError}</div>}
          <div className="inline-form-actions">
            <button
              type="button"
              className="btn-ghost btn-sm"
              onClick={() => {
                setCreateMode('none');
                setUploadFiles([]);
              }}
            >
              取消
            </button>
            <button
              type="submit"
              className="btn-primary btn-sm"
              disabled={uploading || uploadFiles.length === 0}
            >
              <IconUpload size={12} />
              {uploading ? '上傳中...' : `上傳 (${uploadFiles.length})`}
            </button>
          </div>
        </form>
      ) : createMode !== 'none' ? (
        <form className="sidebar-inline-form" onSubmit={handleCreateSubmit}>
          <div className="inline-form-title">
            {createMode === 'zdoc-group'
              ? targetFolder && targetFolder.startsWith('remote/')
                ? `新增遠端 zdoc 類群（${targetFolder}/）`
                : '新增 zdoc 類群（建立於 zdoc/）'
              : createMode === 'subfolder'
                ? '新增子資料夾'
                : '新增 Markdown 文件（預設 .md）'}
          </div>
          {(createMode === 'file' || createMode === 'subfolder') && (
            <select
              className="ui-select sm"
              value={targetFolder}
              onChange={(e) => setTargetFolder(e.target.value)}
            >
              {writableFolders.length > 0 ? (
                writableFolders.map((f) => (
                  <option key={f.path} value={f.path}>
                    {f.path}/
                  </option>
                ))
              ) : (
                <option value="">（請先建立 zdoc 類群）</option>
              )}
            </select>
          )}
          <input
            ref={createInputRef}
            type="text"
            className="ui-input sm"
            placeholder={
              createMode === 'zdoc-group'
                ? '輸入名稱（例如 A、B、irm_project）'
                : createMode === 'subfolder'
                  ? '子資料夾名稱'
                  : '新增文件.md'
            }
            value={newItemName}
            onChange={(e) => setNewItemName(e.target.value)}
            autoFocus
          />
          {createError && <div className="inline-form-error">{createError}</div>}
          <div className="inline-form-actions">
            <button
              type="button"
              className="btn-ghost btn-sm"
              onClick={() => setCreateMode('none')}
            >
              取消
            </button>
            <button type="submit" className="btn-primary btn-sm" disabled={creating}>
              {creating ? '建立中...' : '建立'}
            </button>
          </div>
        </form>
      ) : null}

      {/* Layer 3: Split View — Local vs 遠端知識目錄 */}
      <div
        className="tree-scroll"
        onScroll={() => setHoverTip(null)}
        onMouseLeave={() => setHoverTip(null)}
      >
        {loading && roots.length === 0 ? (
          <div className="tree-empty">正在串聯 ~/.gemini/antigravity...</div>
        ) : sidebarScope === 'local' ? (
          <>
            {/* Fixed System Groups: conversations & brain */}
            {systemSections.map(({ group, roots: groupRoots }) =>
              renderGroupSection(group, groupRoots, 'system')
            )}

            {/* zdoc Section Divider + Clean Action Bar (Drive button moved to Topbar) */}
            {(activeGroupFilter === 'all' || activeGroupFilter.startsWith('zdoc/')) && (
              <div className="tree-zdoc-bar">
                <div className="tree-zdoc-bar-top">
                  <span className="tree-zdoc-bar-title">zdoc 文件庫</span>
                </div>
                <div className="tree-zdoc-bar-grid">
                  <button
                    type="button"
                    className="tree-zdoc-action-btn"
                    onClick={() => openCreateForm('zdoc-group')}
                    title="新增 zdoc 類群（如 zdoc/A）"
                  >
                    <IconPlus size={12} />
                    <span>新增類群</span>
                  </button>
                  <button
                    type="button"
                    className="tree-zdoc-action-btn"
                    onClick={() => openCreateForm('upload')}
                    title="上傳檔案或圖片至 zdoc"
                  >
                    <IconUpload size={12} />
                    <span>上傳檔案</span>
                  </button>
                </div>
              </div>
            )}

            {zdocSections.length === 0 &&
            !search.trim() &&
            (activeGroupFilter === 'all' || activeGroupFilter.startsWith('zdoc/')) ? (
              <button
                type="button"
                className="tree-zdoc-empty-cta"
                onClick={() => openCreateForm('zdoc-group')}
              >
                <IconPlus size={14} />
                <span>新增第一個 zdoc 類群（如 zdoc/A）</span>
              </button>
            ) : (
              zdocSections.map(({ group, roots: groupRoots }) =>
                renderGroupSection(group, groupRoots, 'zdoc')
              )
            )}

            {/* Extra Custom Mounted Folders (if any) */}
            {customSections.map(({ group, roots: groupRoots }) =>
              renderGroupSection(group, groupRoots, 'system')
            )}
          </>
        ) : (
          <>
            {/* Remote Connected Knowledge Directories Tab */}
            <div className="tree-zdoc-bar" style={{ marginTop: 2 }}>
              <div className="tree-zdoc-bar-top">
                <span className="tree-zdoc-bar-title">SSH 遠端主機</span>
                <button
                  type="button"
                  className="tree-zdoc-mini-btn"
                  onClick={() => onOpenSettings('remote')}
                  title="管理或新增 SSH 遠端電腦知識目錄"
                >
                  <IconGlobe size={11} />
                  <span>SSH 連線</span>
                </button>
              </div>
            </div>

            {remoteSections.length === 0 && !search.trim() ? (
              <button
                type="button"
                className="tree-zdoc-empty-cta"
                onClick={() => onOpenSettings('remote')}
              >
                <IconGlobe size={13} />
                <span>透過 SSH 連線遠端電腦知識目錄</span>
              </button>
            ) : (
              remoteSections.map(({ group, roots: groupRoots }) =>
                renderGroupSection(group, groupRoots, 'remote')
              )
            )}
          </>
        )}
      </div>

      {/* Footer: Connected ANTIGRAVITY_HOME Path */}
      <div className="sidebar-foot">
        <button
          type="button"
          className="sidebar-foot-btn"
          onClick={() => onOpenSettings('antigravity')}
          title={`Antigravity 目錄：${tree?.antigravityHome || '~/.gemini/antigravity'}\nzdoc 路徑：${tree?.zdocRoot || '~/.gemini/antigravity/zdoc'}`}
        >
          <div className="sidebar-foot-top">
            <span
              className={`status-dot ${tree?.antigravityConnected ? 'done' : 'idle'}`}
            />
            <span className="sidebar-foot-label">ANTIGRAVITY_HOME</span>
            <IconSettings size={13} />
          </div>
          <div className="sidebar-foot-fullpath">
            {tree?.antigravityHome || '~/.gemini/antigravity'}
          </div>
        </button>
      </div>

      {/* Instant Full-String Hover Tooltip */}
      {hoverTip && (
        <div
          className="tree-hover-tooltip"
          style={{ top: hoverTip.top, left: hoverTip.left }}
          role="tooltip"
        >
          <div className="tree-hover-tooltip-name">{hoverTip.name}</div>
          <div className="tree-hover-tooltip-path">{hoverTip.pathText}</div>
          <div className="tree-hover-tooltip-meta">{hoverTip.metaText}</div>
        </div>
      )}
    </aside>
  );
};
