import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import type {
  CalendarIntervalReportResponse,
  CalendarMonthResponse,
  DailyHealthRecord,
  GCalCategory,
  GCalEvent,
  GCalMonthResponse,
  GeminiModelOption,
  GeminiModelsListResponse,
  GoogleAuthStatusPublic,
  GoogleSlidesReportResult,
  JiraConfigPublic,
  JiraWorkSyncResult,
  McpInstallStatus,
  McpSyncRunResult,
  MealEntry,
  RoutineTaskItem,
  RoutineTemplate,
  SlidesReportConfig,
  UpsertDayRecordRequest,
  WorkTaskItem,
} from '../../types/companion';
import { getTaiwanHoliday, isWeekendDateKey } from '../../utils/taiwanHolidays';
import { isPlainEnter } from '../../utils/ime';
import { compareJiraKeysDesc } from '../../utils/jiraSort';
import { evaluateGoogleFeature } from '../../utils/googleGuard';
import { SlidesPickerModal, type PickedSlideTarget } from '../../shared/SlidesPickerModal';
import { UnifiedPlanModal } from '../../shared/UnifiedPlanModal';
import {
  IconArrowLeft,
  IconArrowRight,
  IconBriefcase,
  IconCheck,
  IconCheckSquare,
  IconCloud,
  IconCopy,
  IconExternal,
  IconPlus,
  IconPresentation,
  IconRefresh,
  IconSave,
  IconSparkle,
  IconSettings,
  IconTrash,
  IconX,
} from '../../shared/Icons';

interface CalendarViewProps {
  onNotify: (message: string, isError?: boolean) => void;
  onOpenJiraIssue?: (issueKey?: string | null) => void;
  googleAuth?: GoogleAuthStatusPublic | null;
  onOpenGoogleSettings?: () => void;
}

type EditorSection = 'routine' | 'work';

const WORK_JIRA_PREFIX = 'IEINBUIS-';
const WEEKDAYS = ['日', '一', '二', '三', '四', '五', '六'];
const TAG_COLOR_SWATCHES = [
  '#1a73e8',
  '#0b8043',
  '#d50000',
  '#8e24aa',
  '#f97316',
  '#0891b2',
  '#d97706',
  '#475569',
];

function isTargetJiraWork(task: WorkTaskItem): boolean {
  const key = (task.jiraKey ?? '').trim().toUpperCase();
  const titleUpper = task.title.trim().toUpperCase();
  return key.startsWith(WORK_JIRA_PREFIX) || titleUpper.includes(`[${WORK_JIRA_PREFIX}`);
}

function escapeHtml(raw: string): string {
  return raw
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;')
    .replace(/'/g, '&#39;');
}

function linkifyJiraKeysHtml(text: string, jiraBaseUrl: string): string {
  const cleanBase = jiraBaseUrl.trim().replace(/\/+$/, '');
  const escaped = escapeHtml(text);
  if (!cleanBase) return escaped;
  return escaped.replace(/\[([A-Z][A-Z0-9]{1,19}-\d+)\]/gi, (_match, key: string) => {
    const upperKey = key.toUpperCase();
    const href = `${cleanBase}/browse/${encodeURIComponent(upperKey)}`;
    return `<a href="${escapeHtml(href)}">[${upperKey}]</a>`;
  });
}

function formatFlatWorkHead(task: WorkTaskItem): string {
  const title = task.title.trim();
  const jira = task.jiraKey?.trim();
  const hasJiraInTitle = Boolean(
    jira && title.toUpperCase().includes(`[${jira.toUpperCase()}]`)
  );
  const base = jira && !hasJiraInTitle ? `[${jira}]${title}` : title;
  return base.replace(/\s*-\s*\d+%\s*$/, '').trim();
}

function computeTaskPercent(task: WorkTaskItem): number {
  if (task.done) return 100;
  const subs = task.subtasks ?? [];
  if (subs.length === 0) return 0;
  const doneCnt = subs.filter((s) => s.done).length;
  return Math.round((doneCnt / subs.length) * 100);
}

function shortMd(ymd: string): string {
  return ymd.length >= 10 ? `${ymd.slice(5, 7)}/${ymd.slice(8, 10)}` : ymd;
}

function getCompletedSubtasksForDate(task: WorkTaskItem, dateKey: string) {
  return (task.subtasks ?? []).filter((s) => {
    if (!s.done || !s.title.trim()) return false;
    // 若有明確完成日，篩選落在當日者；若舊資料尚未標註完成日，保留顯示以免遺漏
    return !s.completedAt || s.completedAt === dateKey;
  });
}

function formatWorkListForCopy(
  tasks: WorkTaskItem[],
  relation: string,
  dateKey: string
): string {
  const lines: string[] = [];
  let hasPerTaskRelation = false;
  for (const task of tasks) {
    if (!task.title.trim()) continue;
    const head = formatFlatWorkHead(task);
    const pct = computeTaskPercent(task);
    lines.push(`● ${head} (${pct}%)`);
    for (const sub of getCompletedSubtasksForDate(task, dateKey)) {
      const sd = shortMd(sub.completedAt || dateKey);
      lines.push(`  - [已完成 ${sd}] ${sub.title.trim()}`);
    }
    const rels = (task.relations ?? []).map((r) => r.trim()).filter(Boolean);
    if (rels.length > 0) {
      hasPerTaskRelation = true;
      lines.push(`  關聯：${rels.join('、')}`);
    }
  }
  const rel = relation.trim();
  if (rel && !hasPerTaskRelation) {
    if (lines.length > 0) lines.push('');
    lines.push(rel.startsWith('關聯：') || rel.startsWith('關聯:') ? rel : `關聯：${rel}`);
  }
  return lines.join('\n');
}

function formatWorkListHtmlForCopy(
  tasks: WorkTaskItem[],
  relation: string,
  jiraBaseUrl: string,
  dateKey: string
): string {
  const lines: string[] = [];
  let hasPerTaskRelation = false;
  for (const task of tasks) {
    if (!task.title.trim()) continue;
    const head = formatFlatWorkHead(task);
    const pct = computeTaskPercent(task);
    lines.push(`<div>● ${linkifyJiraKeysHtml(head, jiraBaseUrl)} (${pct}%)</div>`);
    for (const sub of getCompletedSubtasksForDate(task, dateKey)) {
      const sd = shortMd(sub.completedAt || dateKey);
      lines.push(
        `<div style="padding-left:16px;">- [已完成 ${escapeHtml(sd)}] ${escapeHtml(sub.title.trim())}</div>`
      );
    }
    const rels = (task.relations ?? []).map((r) => r.trim()).filter(Boolean);
    if (rels.length > 0) {
      hasPerTaskRelation = true;
      lines.push(
        `<div style="padding-left:16px;">關聯：${linkifyJiraKeysHtml(rels.join('、'), jiraBaseUrl)}</div>`
      );
    }
  }
  const rel = relation.trim();
  if (rel && !hasPerTaskRelation) {
    if (lines.length > 0) lines.push('<br/>');
    const relLine =
      rel.startsWith('關聯：') || rel.startsWith('關聯:') ? rel : `關聯：${rel}`;
    lines.push(`<div>${linkifyJiraKeysHtml(relLine, jiraBaseUrl)}</div>`);
  }
  return `<div>${lines.join('')}</div>`;
}

function pad2(n: number): string {
  return String(n).padStart(2, '0');
}

function makeId(prefix: string): string {
  return `${prefix}-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 6)}`;
}

function getLocalTodayKey(): string {
  const d = new Date();
  return `${d.getFullYear()}-${pad2(d.getMonth() + 1)}-${pad2(d.getDate())}`;
}

function monthKeyOf(dateKey: string): string {
  return dateKey.slice(0, 7);
}

function shiftMonth(monthKey: string, delta: number): string {
  const [y, m] = monthKey.split('-').map(Number);
  const d = new Date(y, m - 1 + delta, 1);
  return `${d.getFullYear()}-${pad2(d.getMonth() + 1)}`;
}

function shiftDate(dateKey: string, deltaDays: number): string {
  const [y, m, d] = dateKey.split('-').map(Number);
  const dt = new Date(y, m - 1, d + deltaDays);
  return `${dt.getFullYear()}-${pad2(dt.getMonth() + 1)}-${pad2(dt.getDate())}`;
}

function getWeekBounds(dateKey: string, weekOffset = 0): { start: string; end: string } {
  const [y, m, d] = dateKey.split('-').map(Number);
  const dt = new Date(y, m - 1, d + weekOffset * 7);
  const dow = dt.getDay();
  const mondayDelta = dow === 0 ? -6 : 1 - dow;
  const mon = new Date(dt.getFullYear(), dt.getMonth(), dt.getDate() + mondayDelta);
  const sun = new Date(mon.getFullYear(), mon.getMonth(), mon.getDate() + 6);
  return {
    start: `${mon.getFullYear()}-${pad2(mon.getMonth() + 1)}-${pad2(mon.getDate())}`,
    end: `${sun.getFullYear()}-${pad2(sun.getMonth() + 1)}-${pad2(sun.getDate())}`,
  };
}

function getMonthBounds(monthKey: string): { start: string; end: string } {
  const [y, m] = monthKey.split('-').map(Number);
  const lastDay = new Date(y, m, 0).getDate();
  return {
    start: `${monthKey}-01`,
    end: `${monthKey}-${pad2(lastDay)}`,
  };
}

function formatDateHeading(dateKey: string): string {
  const [y, m, d] = dateKey.split('-').map(Number);
  const dt = new Date(y, m - 1, d);
  const wd = WEEKDAYS[dt.getDay()] ?? '';
  return `${y} 年 ${m} 月 ${d} 日 星期${wd}`;
}

function formatMonthHeading(monthKey: string): string {
  const [y, m] = monthKey.split('-').map(Number);
  return `${y} 年 ${m} 月`;
}

function emptyMeal(): MealEntry {
  return { items: [], time: null };
}

function hydrateRoutinesFromTemplates(templates: RoutineTemplate[]): RoutineTaskItem[] {
  return templates
    .filter((t) => t.enabled)
    .map((t) => ({
      id: makeId('rt'),
      templateId: t.id,
      title: t.title,
      category: t.category ?? null,
      done: false,
    }));
}

function buildCalendarGrid(monthKey: string): Array<{
  dateKey: string;
  day: number;
  inCurrentMonth: boolean;
}> {
  const [year, month] = monthKey.split('-').map(Number);
  const firstDay = new Date(year, month - 1, 1);
  const startWeekday = firstDay.getDay();
  const daysInMonth = new Date(year, month, 0).getDate();
  const prevMonthDays = new Date(year, month - 1, 0).getDate();

  const cells: Array<{ dateKey: string; day: number; inCurrentMonth: boolean }> = [];

  const prevMonthKey = shiftMonth(monthKey, -1);
  for (let i = startWeekday - 1; i >= 0; i--) {
    const day = prevMonthDays - i;
    cells.push({
      dateKey: `${prevMonthKey}-${pad2(day)}`,
      day,
      inCurrentMonth: false,
    });
  }

  for (let day = 1; day <= daysInMonth; day++) {
    cells.push({
      dateKey: `${monthKey}-${pad2(day)}`,
      day,
      inCurrentMonth: true,
    });
  }

  const nextMonthKey = shiftMonth(monthKey, 1);
  let nextDay = 1;
  while (cells.length % 7 !== 0) {
    cells.push({
      dateKey: `${nextMonthKey}-${pad2(nextDay)}`,
      day: nextDay,
      inCurrentMonth: false,
    });
    nextDay++;
  }

  return cells;
}

export const CalendarView: React.FC<CalendarViewProps> = ({
  onNotify,
  onOpenJiraIssue,
  googleAuth,
  onOpenGoogleSettings,
}) => {
  const calGuard = evaluateGoogleFeature(googleAuth, 'calendar');
  const slidesGuard = evaluateGoogleFeature(googleAuth, 'slides');
  const googleSignedIn = Boolean(googleAuth?.signedIn);
  const canUseGoogleCalendar = calGuard.allowed;
  const canUseGoogleSlides = slidesGuard.allowed;
  const todayKey = useMemo(() => getLocalTodayKey(), []);
  const [currentMonth, setCurrentMonth] = useState<string>(() => monthKeyOf(todayKey));
  const [selectedDate, setSelectedDate] = useState<string>(todayKey);
  const [monthData, setMonthData] = useState<CalendarMonthResponse | null>(null);
  const [gcalData, setGcalData] = useState<GCalMonthResponse | null>(null);
  const [mcpStatus, setMcpStatus] = useState<McpInstallStatus | null>(null);
  const [installingMcp, setInstallingMcp] = useState(false);
  const [loading, setLoading] = useState(true);

  const [editorSection, setEditorSection] = useState<EditorSection>('work');
  const [jiraBaseUrl, setJiraBaseUrl] = useState<string>('');
  const autoSeededTodayRef = useRef<string | null>(null);
  const persistChainRef = useRef<Promise<void>>(Promise.resolve());

  // Routine template manager state
  const [newDayRoutineTitle, setNewDayRoutineTitle] = useState('');
  const [templatePanelOpen, setTemplatePanelOpen] = useState(false);
  const [templateDrafts, setTemplateDrafts] = useState<RoutineTemplate[]>([]);
  const [newTemplateTitle, setNewTemplateTitle] = useState('');
  const [newTemplateCategory, setNewTemplateCategory] = useState('');
  const [savingTemplates, setSavingTemplates] = useState(false);

  // Work list state
  const [syncingJira, setSyncingJira] = useState(false);

  // Interval Copy Work List modal state (unified next to 進度報告)
  const [copyListModalOpen, setCopyListModalOpen] = useState(false);
  const [copyListStart, setCopyListStart] = useState(todayKey);
  const [copyListEnd, setCopyListEnd] = useState(todayKey);
  const [copyListData, setCopyListData] = useState<CalendarIntervalReportResponse | null>(null);
  const [loadingCopyList, setLoadingCopyList] = useState(false);
  const [copiedRangeList, setCopiedRangeList] = useState(false);

  // Unified Google Calendar category tags (add / delete / toggle)
  const [hiddenCatIds, setHiddenCatIds] = useState<Record<string, boolean>>({});
  const [tagEditorOpen, setTagEditorOpen] = useState(false);
  const [newTagName, setNewTagName] = useState('');
  const [newTagColor, setNewTagColor] = useState(TAG_COLOR_SWATCHES[0]);
  const [savingTag, setSavingTag] = useState(false);
  const [syncingGcal, setSyncingGcal] = useState(false);

  // Interval Progress Report + Google Slides Modal state
  const defaultWeek = useMemo(() => getWeekBounds(todayKey, 0), [todayKey]);
  const [reportModalOpen, setReportModalOpen] = useState(false);
  const [reportTab, setReportTab] = useState<'summary' | 'slides'>('summary');
  const [reportStart, setReportStart] = useState(defaultWeek.start);
  const [reportEnd, setReportEnd] = useState(defaultWeek.end);
  const [reportData, setReportData] = useState<CalendarIntervalReportResponse | null>(null);
  const [loadingReport, setLoadingReport] = useState(false);
  const [slidesConfig, setSlidesConfig] = useState<SlidesReportConfig | null>(null);
  const [editingTemplateUrl, setEditingTemplateUrl] = useState(false);
  const [templateUrlInput, setTemplateUrlInput] = useState('');
  const [templateFolderInput, setTemplateFolderInput] = useState('');
  const [savingSlidesCfg, setSavingSlidesCfg] = useState(false);
  const [slidesMode, setSlidesMode] = useState<'create_from_template' | 'update_existing'>(
    'create_from_template'
  );
  const [slidesTitleInput, setSlidesTitleInput] = useState('');
  const [existingSlidesUrlInput, setExistingSlidesUrlInput] = useState('');
  const [slidesExtraInput, setSlidesExtraInput] = useState('');
  const [runningSlides, setRunningSlides] = useState(false);
  const [slidesResult, setSlidesResult] = useState<GoogleSlidesReportResult | null>(null);
  const [slidesPickerTarget, setSlidesPickerTarget] = useState<'template' | 'existing' | null>(null);
  const [existingSlidesLabel, setExistingSlidesLabel] = useState('');
  const [slidesPlanModalOpen, setSlidesPlanModalOpen] = useState(false);
  const [slidesGeminiModels, setSlidesGeminiModels] = useState<GeminiModelOption[]>([]);
  const [slidesSelectedModel, setSlidesSelectedModel] = useState('gemini-2.5-flash');

  const loadSlidesGeminiModels = useCallback(async () => {
    try {
      const r = await fetch('/api/google/gemini-models');
      if (!r.ok) return;
      const data: GeminiModelsListResponse = await r.json();
      setSlidesGeminiModels(data.models ?? []);
      setSlidesSelectedModel((prev) => {
        if (prev && data.models.some((m) => m.id === prev && m.available)) return prev;
        const firstAvail = data.models.find((m) => m.available);
        return firstAvail?.id || data.defaultModel || 'gemini-2.5-flash';
      });
    } catch {
      // ignore
    }
  }, []);

  const handlePickedSlide = async (picked: PickedSlideTarget) => {
    if (slidesPickerTarget === 'template') {
      setTemplateUrlInput(picked.value);
      setSavingSlidesCfg(true);
      try {
        const res = await fetch('/api/calendar/slides-config', {
          method: 'PUT',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({ templateUrl: picked.value }),
        });
        if (!res.ok) throw new Error((await res.text()) || `HTTP ${res.status}`);
        const updated: SlidesReportConfig = await res.json();
        setSlidesConfig(updated);
        setEditingTemplateUrl(false);
        onNotify(`已綁定固定模板：${picked.label}（產生時將輸出至 Google 簡報）`);
      } catch (err) {
        onNotify(err instanceof Error ? `儲存模板失敗：${err.message}` : '儲存模板失敗', true);
      } finally {
        setSavingSlidesCfg(false);
      }
    } else if (slidesPickerTarget === 'existing') {
      setExistingSlidesUrlInput(picked.value);
      setExistingSlidesLabel(picked.label);
      onNotify(`已選擇既有簡報：${picked.label}`);
    }
  };

  useEffect(() => {
    fetch('/api/jira/config')
      .then((res) => (res.ok ? res.json() : null))
      .then((cfg: JiraConfigPublic | null) => {
        if (cfg?.baseUrl) {
          setJiraBaseUrl(cfg.baseUrl.trim().replace(/\/+$/, ''));
        }
      })
      .catch(() => {});
  }, []);

  const refreshGcalOnly = useCallback(async (month: string) => {
    try {
      const gcalRes = await fetch(`/api/gcal?month=${encodeURIComponent(month)}`);
      if (gcalRes.ok) {
        setGcalData(await gcalRes.json());
      }
    } catch {
      // Ignore transient refresh failure
    }
  }, []);

  const loadMonth = useCallback(
    async (month: string) => {
      setLoading(true);
      try {
        const [calRes, gcalRes, mcpRes] = await Promise.all([
          fetch(`/api/calendar?month=${encodeURIComponent(month)}`),
          fetch(`/api/gcal?month=${encodeURIComponent(month)}`),
          fetch('/api/mcp/status'),
        ]);
        if (!calRes.ok) throw new Error(`HTTP ${calRes.status}`);
        const data: CalendarMonthResponse = await calRes.json();
        setMonthData(data);
        setTemplateDrafts(data.routineTemplates ?? []);
        if (gcalRes.ok) {
          const gc: GCalMonthResponse = await gcalRes.json();
          setGcalData(gc);
        }
        if (mcpRes.ok) {
          setMcpStatus(await mcpRes.json());
        }
      } catch (err) {
        onNotify(err instanceof Error ? `載入月曆資料失敗：${err.message}` : '載入月曆失敗', true);
      } finally {
        setLoading(false);
      }
    },
    [onNotify]
  );

  useEffect(() => {
    loadMonth(currentMonth);
  }, [currentMonth, loadMonth]);

  // 每日自動將「nina-sui · 固定任務」加入今天（若今日尚無紀錄且有啟用模板）
  useEffect(() => {
    if (!monthData || monthData.month !== monthKeyOf(todayKey)) return;
    if (autoSeededTodayRef.current === todayKey) return;
    const todayRec = monthData.records?.[todayKey];
    const enabledTemplates = (monthData.routineTemplates ?? []).filter((t) => t.enabled);
    if (todayRec && todayRec.routineTasks.length > 0) {
      autoSeededTodayRef.current = todayKey;
      return;
    }
    if (enabledTemplates.length === 0) {
      autoSeededTodayRef.current = todayKey;
      return;
    }
    autoSeededTodayRef.current = todayKey;
    const seededRoutines = hydrateRoutinesFromTemplates(enabledTemplates);
    const payload: UpsertDayRecordRequest = {
      breakfast: todayRec?.breakfast ?? emptyMeal(),
      lunch: todayRec?.lunch ?? emptyMeal(),
      dinner: todayRec?.dinner ?? emptyMeal(),
      snack: todayRec?.snack ?? null,
      weightKg: todayRec?.weightKg ?? null,
      note: todayRec?.note ?? '',
      routineTasks: seededRoutines,
      workTasks: todayRec?.workTasks ?? [],
      workRelation: todayRec?.workRelation ?? '',
    };
    fetch(`/api/calendar/${encodeURIComponent(todayKey)}`, {
      method: 'PUT',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(payload),
    })
      .then((res) => (res.ok ? res.json() : null))
      .then((saved: DailyHealthRecord | null) => {
        if (saved) {
          setMonthData((prev) =>
            prev ? { ...prev, records: { ...prev.records, [todayKey]: saved } } : prev
          );
          void refreshGcalOnly(monthKeyOf(todayKey));
        }
      })
      .catch(() => {});
  }, [monthData, todayKey, refreshGcalOnly]);

  // --- Sync Jira cards (preserving today's Done snapshot) ---
  const handleSyncJiraWork = useCallback(
    async (targetDate: string, silent = false) => {
      setSyncingJira(true);
      try {
        const res = await fetch('/api/calendar/sync-jira', {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({ date: targetDate }),
        });
        if (!res.ok) {
          if (!silent) {
            const txt = await res.text();
            onNotify(`同步 Jira 失敗：${txt || `HTTP ${res.status}`}`, true);
          }
          return;
        }
        const data: JiraWorkSyncResult = await res.json();
        if (!data.synced) {
          if (!silent) onNotify(data.message || '尚未設定 Jira 連線');
          return;
        }
        await loadMonth(monthKeyOf(targetDate));
        if (!silent || data.addedCount > 0 || data.completedCount > 0) {
          onNotify(data.message);
        }
      } catch (err) {
        if (!silent) {
          onNotify(err instanceof Error ? `同步 Jira 失敗：${err.message}` : '同步 Jira 失敗', true);
        }
      } finally {
        setSyncingJira(false);
      }
    },
    [loadMonth, onNotify]
  );

  useEffect(() => {
    void handleSyncJiraWork(todayKey, true);
  }, [todayKey, handleSyncJiraWork]);

  const currentRecord: DailyHealthRecord | undefined = monthData?.records?.[selectedDate];
  const routineTasks: RoutineTaskItem[] = useMemo(() => {
    if (currentRecord) {
      return currentRecord.routineTasks;
    }
    return hydrateRoutinesFromTemplates(monthData?.routineTemplates ?? []);
  }, [currentRecord, monthData?.routineTemplates]);

  const workTasks: WorkTaskItem[] = useMemo(
    () => currentRecord?.workTasks ?? [],
    [currentRecord]
  );
  const workRelation = currentRecord?.workRelation ?? '';

  const handleSelectDate = (dateKey: string) => {
    setSelectedDate(dateKey);
    const m = monthKeyOf(dateKey);
    if (m !== currentMonth) {
      setCurrentMonth(m);
    }
  };

  // --- Auto-save day record & immediately sync daily events (`nina-sui · 固定任務` + `nina-sui · 工作清單`) ---
  const persistDayImmediately = useCallback(
    async (
      updates: { routineTasks?: RoutineTaskItem[]; workTasks?: WorkTaskItem[] },
      toastText?: string
    ) => {
      const existing = monthData?.records?.[selectedDate];
      const nextRoutines = updates.routineTasks ?? routineTasks;
      const nextWorks = updates.workTasks ?? workTasks;
      const payload: UpsertDayRecordRequest = {
        breakfast: existing?.breakfast ?? emptyMeal(),
        lunch: existing?.lunch ?? emptyMeal(),
        dinner: existing?.dinner ?? emptyMeal(),
        snack: existing?.snack ?? null,
        weightKg: existing?.weightKg ?? null,
        note: existing?.note ?? '',
        routineTasks: nextRoutines,
        workTasks: nextWorks,
        workRelation: existing?.workRelation ?? '',
      };

      // Optimistic local state update for instant checkbox responsiveness
      setMonthData((prev) => {
        if (!prev) return prev;
        const optimisticRecord: DailyHealthRecord = {
          date: selectedDate,
          breakfast: payload.breakfast,
          lunch: payload.lunch,
          dinner: payload.dinner,
          snack: payload.snack,
          weightKg: payload.weightKg,
          note: payload.note,
          routineTasks: nextRoutines,
          workTasks: nextWorks,
          workRelation: payload.workRelation,
          updatedAt: new Date().toISOString(),
        };
        return {
          ...prev,
          records: { ...prev.records, [selectedDate]: optimisticRecord },
        };
      });

      const targetDate = selectedDate;
      const targetMonth = currentMonth;
      // 序列排隊寫入，避免短時間內反覆勾選產生並發競態或重複事件
      persistChainRef.current = persistChainRef.current.then(async () => {
        try {
          const res = await fetch(`/api/calendar/${encodeURIComponent(targetDate)}`, {
            method: 'PUT',
            headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify(payload),
          });
          if (!res.ok) {
            const txt = await res.text();
            throw new Error(txt || `HTTP ${res.status}`);
          }
          // 即時刷新該月單日事件（nina-sui · 固定任務 & nina-sui · 工作清單）
          await refreshGcalOnly(targetMonth);
          if (toastText) onNotify(toastText);
        } catch (err) {
          onNotify(err instanceof Error ? `自動儲存失敗：${err.message}` : '自動儲存失敗', true);
          void loadMonth(targetMonth);
        }
      });
      await persistChainRef.current;
    },
    [monthData?.records, selectedDate, routineTasks, workTasks, currentMonth, loadMonth, refreshGcalOnly, onNotify]
  );

  // --- Routine task helpers (all auto-save immediately + update daily event) ---
  const handleToggleRoutine = (id: string) => {
    const next = routineTasks.map((t) => (t.id === id ? { ...t, done: !t.done } : t));
    void persistDayImmediately({ routineTasks: next });
  };

  const handleAddDayRoutine = () => {
    const title = newDayRoutineTitle.trim();
    if (!title) return;
    const next: RoutineTaskItem[] = [
      ...routineTasks,
      { id: makeId('rt'), templateId: null, title, category: null, done: false },
    ];
    setNewDayRoutineTitle('');
    void persistDayImmediately({ routineTasks: next });
  };

  const handleRemoveDayRoutine = (id: string) => {
    const next = routineTasks.filter((t) => t.id !== id);
    void persistDayImmediately({ routineTasks: next });
  };

  const handleSyncTemplatesToDay = () => {
    const enabledTemplates = (monthData?.routineTemplates ?? []).filter((t) => t.enabled);
    const existingByTpl = new Map(
      routineTasks.filter((r) => r.templateId).map((r) => [r.templateId!, r])
    );
    const merged: RoutineTaskItem[] = enabledTemplates.map((tpl) => {
      const ex = existingByTpl.get(tpl.id);
      return ex
        ? { ...ex, title: tpl.title, category: tpl.category }
        : {
            id: makeId('rt'),
            templateId: tpl.id,
            title: tpl.title,
            category: tpl.category,
            done: false,
          };
    });
    const adHoc = routineTasks.filter((r) => !r.templateId);
    void persistDayImmediately({ routineTasks: [...merged, ...adHoc] }, '已同步模板並更新單日事件');
  };

  const handleAddTemplate = () => {
    const title = newTemplateTitle.trim();
    if (!title) return;
    setTemplateDrafts([
      ...templateDrafts,
      {
        id: makeId('tpl'),
        title,
        category: newTemplateCategory.trim() || null,
        enabled: true,
      },
    ]);
    setNewTemplateTitle('');
    setNewTemplateCategory('');
  };

  const handleSaveTemplates = async () => {
    setSavingTemplates(true);
    try {
      const res = await fetch('/api/calendar/routines', {
        method: 'PUT',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ templates: templateDrafts }),
      });
      if (!res.ok) throw new Error(`HTTP ${res.status}`);
      onNotify('已更新固定任務模板');
      await loadMonth(currentMonth);
    } catch (err) {
      onNotify(err instanceof Error ? `儲存模板失敗：${err.message}` : '儲存模板失敗', true);
    } finally {
      setSavingTemplates(false);
    }
  };

  // --- Interval Progress Report & Google Slides ---
  const loadIntervalReport = useCallback(
    async (start: string, end: string) => {
      setLoadingReport(true);
      try {
        const res = await fetch(
          `/api/calendar/report?start=${encodeURIComponent(start)}&end=${encodeURIComponent(end)}`
        );
        if (!res.ok) {
          const txt = await res.text();
          throw new Error(txt || `HTTP ${res.status}`);
        }
        const data: CalendarIntervalReportResponse = await res.json();
        setReportData(data);
        setSlidesTitleInput(`工作進度報告 ${data.startDate} ～ ${data.endDate}`);
      } catch (err) {
        onNotify(err instanceof Error ? `載入進度報告失敗：${err.message}` : '載入報告失敗', true);
      } finally {
        setLoadingReport(false);
      }
    },
    [onNotify]
  );

  const loadSlidesConfig = useCallback(async () => {
    try {
      const res = await fetch('/api/calendar/slides-config');
      if (res.ok) {
        const cfg: SlidesReportConfig = await res.json();
        setSlidesConfig(cfg);
        setTemplateUrlInput(cfg.templateUrl || '');
        setTemplateFolderInput(cfg.targetFolderName || '');
      }
    } catch {
      // Ignore
    }
  }, []);

  const handleOpenReportModal = () => {
    setReportModalOpen(true);
    setReportTab('summary');
    setSlidesResult(null);
    setEditingTemplateUrl(false);
    void loadIntervalReport(reportStart, reportEnd);
    void loadSlidesConfig();
  };

  const handleCopyReport = async (format: 'list' | 'markdown') => {
    if (!reportData) return;
    try {
      if (format === 'list') {
        const plain = reportData.copyText || reportData.markdown;
        const html = reportData.copyHtml || reportData.html;
        if (typeof ClipboardItem !== 'undefined' && navigator.clipboard?.write) {
          const item = new ClipboardItem({
            'text/html': new Blob([html], { type: 'text/html' }),
            'text/plain': new Blob([plain], { type: 'text/plain' }),
          });
          await navigator.clipboard.write([item]);
          onNotify('已複製清單（含主任務完成率、超連結與區間完成子任務）');
        } else {
          await navigator.clipboard.writeText(plain);
          onNotify('已複製清單至剪貼簿');
        }
      } else {
        await navigator.clipboard.writeText(reportData.markdown);
        onNotify('已複製 Markdown 進度報告');
      }
    } catch {
      onNotify('複製失敗，請手動選取內容', true);
    }
  };

  const handleSaveSlidesConfig = async () => {
    setSavingSlidesCfg(true);
    try {
      const res = await fetch('/api/calendar/slides-config', {
        method: 'PUT',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          templateUrl: templateUrlInput.trim(),
          targetFolderName: templateFolderInput.trim() || null,
        }),
      });
      if (!res.ok) {
        const txt = await res.text();
        throw new Error(txt || `HTTP ${res.status}`);
      }
      const saved: SlidesReportConfig = await res.json();
      setSlidesConfig(saved);
      onNotify(saved.templateId ? '已儲存固定 Google 簡報模板' : '已清除模板設定');
    } catch (err) {
      onNotify(err instanceof Error ? `儲存模板失敗：${err.message}` : '儲存模板失敗', true);
    } finally {
      setSavingSlidesCfg(false);
    }
  };

  const handleRunSlidesReport = async () => {
    if (runningSlides) return;
    setRunningSlides(true);
    setSlidesResult(null);
    try {
      const res = await fetch('/api/calendar/report/slides', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          mode: slidesMode,
          startDate: reportStart,
          endDate: reportEnd,
          title: slidesTitleInput.trim() || null,
          targetSlidesUrl: slidesMode === 'update_existing' ? existingSlidesUrlInput.trim() : null,
          extraInstruction: slidesExtraInput.trim() || null,
        }),
      });
      const data: GoogleSlidesReportResult = await res.json();
      setSlidesResult(data);
      if (data.ok) {
        onNotify(data.message);
        void loadSlidesConfig();
      } else {
        onNotify(data.message || '產生 Google 簡報失敗', true);
      }
    } catch (err) {
      onNotify(err instanceof Error ? `產生 Google 簡報失敗：${err.message}` : '產生失敗', true);
    } finally {
      setRunningSlides(false);
    }
  };

  // --- Antigravity Gemini + MCP Unified Sync ---
  const handleInstallMcp = async () => {
    setInstallingMcp(true);
    try {
      const res = await fetch('/api/mcp/install', { method: 'POST' });
      if (!res.ok) throw new Error(`HTTP ${res.status}`);
      const status: McpInstallStatus = await res.json();
      setMcpStatus(status);
      onNotify('已自動註冊 nina-sui MCP Server 至 Antigravity');
    } catch (err) {
      onNotify(err instanceof Error ? `註冊 MCP 失敗：${err.message}` : '註冊 MCP 失敗', true);
    } finally {
      setInstallingMcp(false);
    }
  };

  const handleOneClickSyncGcal = async () => {
    if (syncingGcal) return;
    setSyncingGcal(true);
    const controller = new AbortController();
    const timer = window.setTimeout(() => controller.abort(), 75_000);
    let shouldReload = false;
    try {
      const res = await fetch('/api/mcp/sync/calendar', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ month: currentMonth }),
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
        onNotify(data.message || `同步失敗（HTTP ${res.status}）`, true);
      } else {
        onNotify(data.message || '已一鍵更新至 Google 月曆');
        shouldReload = true;
      }
    } catch (err) {
      const isAbort = err instanceof DOMException && err.name === 'AbortError';
      onNotify(
        isAbort
          ? '同步請求逾時（超過 75 秒），請稍後重新整理確認'
          : err instanceof Error
            ? `一鍵更新 Google 月曆失敗：${err.message}`
            : '一鍵更新失敗',
        true
      );
    } finally {
      window.clearTimeout(timer);
      setSyncingGcal(false);
    }
    if (shouldReload) {
      void loadMonth(currentMonth);
    }
  };

  // --- Calendar Category Tag Add / Delete ---
  const handleAddCategoryTag = async (e?: React.FormEvent) => {
    e?.preventDefault();
    const summary = newTagName.trim();
    if (!summary) return;
    setSavingTag(true);
    try {
      const res = await fetch('/api/gcal/categories', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          summary,
          color: newTagColor,
          visible: true,
        }),
      });
      if (!res.ok) throw new Error(`HTTP ${res.status}`);
      setNewTagName('');
      setTagEditorOpen(false);
      onNotify(`已新增標籤「${summary}」`);
      await loadMonth(currentMonth);
    } catch (err) {
      onNotify(err instanceof Error ? `新增標籤失敗：${err.message}` : '新增標籤失敗', true);
    } finally {
      setSavingTag(false);
    }
  };

  const handleDeleteCategoryTag = async (catId: string, summary: string) => {
    setSavingTag(true);
    try {
      const res = await fetch(`/api/gcal/categories/${encodeURIComponent(catId)}`, {
        method: 'DELETE',
      });
      if (!res.ok) {
        const txt = await res.text();
        throw new Error(txt || `HTTP ${res.status}`);
      }
      setHiddenCatIds((prev) => {
        const next = { ...prev };
        delete next[catId];
        return next;
      });
      onNotify(`已刪除標籤「${summary}」`);
      await loadMonth(currentMonth);
    } catch (err) {
      onNotify(err instanceof Error ? `刪除標籤失敗：${err.message}` : '刪除標籤失敗', true);
    } finally {
      setSavingTag(false);
    }
  };

  // --- Derived Google Calendar maps ---
  const gcalCategories: GCalCategory[] = gcalData?.categories ?? [];
  const catMap = useMemo(() => {
    const m = new Map<string, GCalCategory>();
    for (const c of gcalCategories) m.set(c.id, c);
    return m;
  }, [gcalCategories]);

  const visibleEventsByDate = useMemo(() => {
    const map = new Map<string, GCalEvent[]>();
    for (const ev of gcalData?.events ?? []) {
      if (hiddenCatIds[ev.calendarId]) continue;
      const arr = map.get(ev.date) ?? [];
      arr.push(ev);
      map.set(ev.date, arr);
    }
    return map;
  }, [gcalData?.events, hiddenCatIds]);

  // 保留該日所有 IEINBUIS-* 卡片（包含當日已完成者）
  const visibleWorkTasks = useMemo(
    () =>
      workTasks
        .filter(isTargetJiraWork)
        .sort((a, b) => compareJiraKeysDesc(a.jiraKey || a.title, b.jiraKey || b.title)),
    [workTasks]
  );

  const loadCopyListRange = useCallback(
    async (start: string, end: string) => {
      if (!start || !end) return;
      const [s, e] = start <= end ? [start, end] : [end, start];
      setLoadingCopyList(true);
      try {
        const res = await fetch(
          `/api/calendar/report?start=${encodeURIComponent(s)}&end=${encodeURIComponent(e)}`
        );
        if (!res.ok) {
          const txt = await res.text();
          throw new Error(txt || `HTTP ${res.status}`);
        }
        const data: CalendarIntervalReportResponse = await res.json();
        setCopyListData(data);
      } catch (err) {
        onNotify(err instanceof Error ? `載入區間清單失敗：${err.message}` : '載入區間清單失敗', true);
      } finally {
        setLoadingCopyList(false);
      }
    },
    [onNotify]
  );

  const handleOpenCopyListModal = () => {
    const start = selectedDate || todayKey;
    const end = selectedDate || todayKey;
    setCopyListStart(start);
    setCopyListEnd(end);
    setCopiedRangeList(false);
    setCopyListModalOpen(true);
    void loadCopyListRange(start, end);
  };

  const applyCopyListPreset = (preset: 'today' | 'this_week' | 'last_week' | 'last7' | 'this_month') => {
    let start = todayKey;
    let end = todayKey;
    if (preset === 'today') {
      start = selectedDate || todayKey;
      end = selectedDate || todayKey;
    } else if (preset === 'this_week') {
      const b = getWeekBounds(todayKey, 0);
      start = b.start;
      end = b.end;
    } else if (preset === 'last_week') {
      const b = getWeekBounds(todayKey, -1);
      start = b.start;
      end = b.end;
    } else if (preset === 'last7') {
      const d = new Date(`${todayKey}T00:00:00`);
      d.setDate(d.getDate() - 6);
      start = `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
      end = todayKey;
    } else if (preset === 'this_month') {
      const [y, m] = currentMonth.split('-').map(Number);
      const lastDay = new Date(y, m, 0).getDate();
      start = `${currentMonth}-01`;
      end = `${currentMonth}-${String(lastDay).padStart(2, '0')}`;
    }
    setCopyListStart(start);
    setCopyListEnd(end);
    void loadCopyListRange(start, end);
  };

  const handleCopyRangeListNow = async () => {
    if (!copyListData) return;
    const plain = (copyListData.copyText || copyListData.markdown || '').trim();
    const html = copyListData.copyHtml || copyListData.html || '';
    if (!plain) {
      onNotify('此時間區間沒有可複製的工作清單', true);
      return;
    }
    try {
      if (html && typeof ClipboardItem !== 'undefined' && navigator.clipboard?.write) {
        try {
          const item = new ClipboardItem({
            'text/html': new Blob([html], { type: 'text/html' }),
            'text/plain': new Blob([plain], { type: 'text/plain' }),
          });
          await navigator.clipboard.write([item]);
        } catch {
          await navigator.clipboard.writeText(plain);
        }
      } else {
        await navigator.clipboard.writeText(plain);
      }
      setCopiedRangeList(true);
      onNotify(`已複製 ${copyListStart} ～ ${copyListEnd} 工作清單（含 [IEINBUIS-*] 超連結）`);
      window.setTimeout(() => setCopiedRangeList(false), 2000);
    } catch {
      onNotify('複製失敗，請手動選取內容', true);
    }
  };

  // --- Unified Completion Metrics (Algorithm A: binary card done, identical to Routine Tasks) ---
  const cells = useMemo(() => buildCalendarGrid(currentMonth), [currentMonth]);

  const routineDoneCount = routineTasks.filter((t) => t.done).length;
  const routineTotalCount = routineTasks.length;
  const routinePercent =
    routineTotalCount > 0 ? Math.round((routineDoneCount / routineTotalCount) * 100) : 0;

  const workDoneCount = visibleWorkTasks.filter((w) => w.done).length;
  const workTotalCount = visibleWorkTasks.length;
  const workPercent =
    workTotalCount > 0 ? Math.round((workDoneCount / workTotalCount) * 100) : 0;

  // Monthly KPI: Only Recorded Days + Routine % (Removed Work List monthly %)
  const liveMonthStats = useMemo(() => {
    const prefix = `${currentMonth}-`;
    let rDone = 0;
    let rTotal = 0;
    let recordedDays = 0;

    for (const [d, rec] of Object.entries(monthData?.records ?? {})) {
      if (!d.startsWith(prefix)) continue;
      recordedDays += 1;
      const routines = rec.routineTasks ?? [];
      rTotal += routines.length;
      rDone += routines.filter((t) => t.done).length;
    }

    const routineRate = rTotal > 0 ? Math.round((rDone / rTotal) * 100) : null;
    return { recordedDays, routineRate };
  }, [currentMonth, monthData?.records]);

  const pendingSyncCount = gcalData?.pendingSyncCount ?? 0;

  return (
    <div className="calendar-stage">
      <div className="calendar-layout">
        {/* Left Main Unified Google Calendar */}
        <section className="cal-main-pane">
          <div className="cal-nav-bar">
            <div className="cal-nav-left-actions">
              <button
                type="button"
                className={canUseGoogleCalendar ? 'btn-primary btn-sm' : 'btn-secondary btn-sm is-google-locked'}
                onClick={() => {
                  if (!canUseGoogleCalendar) {
                    onNotify(
                      googleSignedIn
                        ? '尚未授權 Google Calendar 權限，請於「設定 → Google 帳號與權限」勾選並更新權限'
                        : '此功能已鎖定：請先登入您的 Google 帳號',
                      true
                    );
                    onOpenGoogleSettings?.();
                    return;
                  }
                  void handleOneClickSyncGcal();
                }}
                disabled={syncingGcal}
                title={
                  canUseGoogleCalendar
                    ? '透過您的 Google 帳號同步 Google 行事曆'
                    : calGuard.reason
                }
              >
                <IconCloud size={12} />
                <span>
                  {!canUseGoogleCalendar
                    ? calGuard.layer === 'api_disabled'
                      ? '🔒 需開啟 Calendar API'
                      : googleSignedIn
                        ? '🔒 需 Calendar 權限'
                        : '🔒 登入 Google 同步月曆'
                    : syncingGcal
                      ? '更新 Google 月曆中...'
                      : '一鍵更新 Google 月曆'}
                </span>
                {canUseGoogleCalendar && pendingSyncCount > 0 && !syncingGcal && (
                  <span className="cal-sync-badge">{pendingSyncCount}</span>
                )}
              </button>

              <button
                type="button"
                className="btn-secondary btn-sm"
                onClick={handleOpenReportModal}
                title="彙整指定區間工作進度、複製清單並連動 Google 簡報"
              >
                <IconPresentation size={12} />
                <span>進度報告</span>
              </button>
            </div>

            <div className="cal-nav-controls">
              <button
                type="button"
                className="btn-secondary btn-sm"
                onClick={() => setCurrentMonth((m) => shiftMonth(m, -1))}
                aria-label="上個月"
              >
                <IconArrowLeft size={13} />
                上個月
              </button>
              <span className="cal-month-label">{formatMonthHeading(currentMonth)}</span>
              <button
                type="button"
                className="btn-secondary btn-sm"
                onClick={() => {
                  setCurrentMonth(monthKeyOf(todayKey));
                  setSelectedDate(todayKey);
                }}
              >
                今天
              </button>
              <button
                type="button"
                className="btn-secondary btn-sm"
                onClick={() => setCurrentMonth((m) => shiftMonth(m, 1))}
                aria-label="下個月"
              >
                下個月
                <IconArrowRight size={13} />
              </button>
              <button
                type="button"
                className="btn-icon sm"
                onClick={() => loadMonth(currentMonth)}
                disabled={loading}
                aria-label="重新整理"
              >
                <IconRefresh size={14} />
              </button>
            </div>
          </div>

          {/* Unified Google Calendar Category Tags */}
          <div className="cal-gcal-cat-strip">
            {gcalCategories.map((cat) => {
              const hidden = Boolean(hiddenCatIds[cat.id]);
              const count = (gcalData?.events ?? []).filter((e) => e.calendarId === cat.id).length;
              const canDelete = cat.id !== 'primary';
              return (
                <div
                  key={cat.id}
                  className={`cal-gcal-cat-pill-wrap ${hidden ? 'is-hidden' : ''}`}
                >
                  <button
                    type="button"
                    className="cal-gcal-cat-pill-btn"
                    onClick={() =>
                      setHiddenCatIds((prev) => ({ ...prev, [cat.id]: !prev[cat.id] }))
                    }
                    title={hidden ? `顯示「${cat.summary}」` : `隱藏「${cat.summary}」`}
                  >
                    <span
                      className="cal-gcal-dot"
                      style={{
                        backgroundColor:
                          cat.id === 'nina-routine'
                            ? '#2563eb'
                            : cat.id === 'nina-work'
                              ? '#dc2626'
                              : cat.color,
                      }}
                    />
                    <span>{cat.summary}</span>
                    {count > 0 && <span className="cal-gcal-cnt">{count}</span>}
                  </button>
                  {canDelete && (
                    <button
                      type="button"
                      className="cal-gcal-cat-del"
                      onClick={(e) => {
                        e.stopPropagation();
                        void handleDeleteCategoryTag(cat.id, cat.summary);
                      }}
                      disabled={savingTag}
                      title={`刪除標籤「${cat.summary}」`}
                      aria-label={`刪除標籤 ${cat.summary}`}
                    >
                      <IconX size={10} />
                    </button>
                  )}
                </div>
              );
            })}

            <button
              type="button"
              className={`cal-gcal-cat-add-trigger ${tagEditorOpen ? 'active' : ''}`}
              onClick={() => setTagEditorOpen((v) => !v)}
            >
              <IconPlus size={11} />
              <span>新增標籤</span>
            </button>
          </div>

          {tagEditorOpen && (
            <form className="cal-tag-creator-bar" onSubmit={handleAddCategoryTag}>
              <input
                type="text"
                className="ui-input sm cal-tag-name-input"
                placeholder="輸入新標籤名稱（如：專案、健身、旅遊）"
                value={newTagName}
                onChange={(e) => setNewTagName(e.target.value)}
                autoFocus
              />
              <div className="cal-color-picker" role="radiogroup" aria-label="標籤顏色">
                {TAG_COLOR_SWATCHES.map((clr) => (
                  <button
                    key={clr}
                    type="button"
                    className={`cal-color-swatch ${newTagColor === clr ? 'active' : ''}`}
                    style={{ backgroundColor: clr }}
                    onClick={() => setNewTagColor(clr)}
                    aria-label={`選擇顏色 ${clr}`}
                  />
                ))}
              </div>
              <button
                type="submit"
                className="btn-primary btn-sm"
                disabled={savingTag || !newTagName.trim()}
              >
                <IconPlus size={12} />
                新增
              </button>
              <button
                type="button"
                className="btn-ghost btn-sm"
                onClick={() => setTagEditorOpen(false)}
              >
                取消
              </button>
            </form>
          )}

          {/* Monthly KPI Strip (2-column: Recorded Days + Routine %) */}
          <div className="cal-kpi-grid is-two">
            <div className="cal-kpi-card">
              <span className="cal-kpi-label">紀錄天數</span>
              <strong className="cal-kpi-val">{liveMonthStats.recordedDays} 天</strong>
            </div>

            <div className="cal-kpi-card">
              <span className="cal-kpi-label">固定任務</span>
              <strong className="cal-kpi-val">
                {liveMonthStats.routineRate != null ? `${liveMonthStats.routineRate}%` : '—'}
              </strong>
              <div className="cal-kpi-bar">
                <span
                  className="cal-kpi-bar-fill routine"
                  style={{ width: `${liveMonthStats.routineRate ?? 0}%` }}
                />
              </div>
            </div>
          </div>

          {/* 7-Column Calendar Grid */}
          <div className="cal-grid-card">
            <div className="cal-weekdays">
              {WEEKDAYS.map((wd, idx) => (
                <div
                  key={wd}
                  className={`cal-weekday ${idx === 0 || idx === 6 ? 'is-weekend' : ''}`}
                >
                  週{wd}
                </div>
              ))}
            </div>

            <div className="cal-days-grid">
              {cells.map((cell) => {
                const rec = monthData?.records?.[cell.dateKey];
                const isToday = cell.dateKey === todayKey;
                const isSelected = cell.dateKey === selectedDate;
                const isWeekend = isWeekendDateKey(cell.dateKey);
                const holidayName = getTaiwanHoliday(cell.dateKey);
                const isHolidayOrWeekend = isWeekend || Boolean(holidayName);

                const effectiveRoutines = rec?.routineTasks ?? [];
                const effectiveWorks = (rec?.workTasks ?? []).filter(isTargetJiraWork);

                const showRoutine = !hiddenCatIds['nina-routine'];
                const showWork = !hiddenCatIds['nina-work'];

                const rTotal = effectiveRoutines.length;
                const rDone = effectiveRoutines.filter((t) => t.done).length;
                const wTotal = effectiveWorks.length;
                const wDone = effectiveWorks.filter((w) => w.done).length;
                const dayEvents = visibleEventsByDate.get(cell.dateKey) ?? [];

                return (
                  <div
                    key={cell.dateKey}
                    role="button"
                    tabIndex={0}
                    className={`cal-day-cell ${cell.inCurrentMonth ? '' : 'other-month'} ${
                      isHolidayOrWeekend ? 'is-holiday-box' : ''
                    } ${isToday ? 'is-today' : ''} ${isSelected ? 'is-selected' : ''} ${
                      rec ? 'has-record' : ''
                    }`}
                    onClick={() => handleSelectDate(cell.dateKey)}
                    onKeyDown={(e) => {
                      if (e.key === 'Enter' || e.key === ' ') {
                        e.preventDefault();
                        handleSelectDate(cell.dateKey);
                      }
                    }}
                  >
                    <div className="cal-day-top">
                      <div className="cal-day-top-left">
                        <span
                          className={`cal-day-num ${isToday ? 'today-dot' : ''} ${
                            isHolidayOrWeekend ? 'is-red-date' : ''
                          }`}
                        >
                          {cell.day}
                        </span>
                        {holidayName && (
                          <span className="cal-holiday-badge" title={holidayName}>
                            {holidayName}
                          </span>
                        )}
                      </div>
                    </div>

                    {dayEvents.length > 0 && (
                      <div className="cal-day-events">
                        {dayEvents.slice(0, 3).map((ev) => {
                          const cat = catMap.get(ev.calendarId);
                          const evColor =
                            ev.calendarId === 'nina-routine'
                              ? '#2563eb'
                              : ev.calendarId === 'nina-work'
                                ? '#dc2626'
                                : cat?.color || '#1a73e8';
                          return (
                            <div
                              key={ev.id}
                              className="cal-day-ev-chip"
                              style={{ borderLeftColor: evColor }}
                              title={ev.summary}
                            >
                              {ev.summary}
                            </div>
                          );
                        })}
                        {dayEvents.length > 3 && (
                          <div className="cal-day-ev-more">+{dayEvents.length - 3}</div>
                        )}
                      </div>
                    )}

                    {((showRoutine && rTotal > 0) || (showWork && wTotal > 0)) && (
                      <div className="cal-day-progress-badges">
                        {showRoutine && rTotal > 0 && (
                          <span
                            className={`cal-day-badge routine ${rDone === rTotal ? 'done' : ''}`}
                          >
                            固 {rDone}/{rTotal}
                          </span>
                        )}
                        {showWork && wTotal > 0 && (
                          <span
                            className={`cal-day-badge work ${wDone === wTotal ? 'done' : ''}`}
                          >
                            工 {wDone}/{wTotal}
                          </span>
                        )}
                      </div>
                    )}
                  </div>
                );
              })}
            </div>
          </div>
        </section>

        {/* Right Sticky Day Panel (Auto-saved Routines + Flat Work List) */}
        <aside className="cal-editor-pane">
          <div className="cal-editor-head">
            <div className="cal-editor-head-title">
              <h2 className="cal-editor-date">{formatDateHeading(selectedDate)}</h2>
            </div>
            <div className="cal-editor-day-nav">
              <button
                type="button"
                className="btn-icon sm"
                onClick={() => handleSelectDate(shiftDate(selectedDate, -1))}
                aria-label="前一天"
              >
                <IconArrowLeft size={14} />
              </button>
              <button
                type="button"
                className="btn-icon sm"
                onClick={() => handleSelectDate(shiftDate(selectedDate, 1))}
                aria-label="後一天"
              >
                <IconArrowRight size={14} />
              </button>
            </div>
          </div>

          {/* 2 Unified Section Tabs (Routine + Work List) */}
          <div className="cal-section-tabs is-two" role="tablist" aria-label="每日紀錄分類">
            <button
              type="button"
              role="tab"
              aria-selected={editorSection === 'routine'}
              className={`cal-sec-tab ${editorSection === 'routine' ? 'active' : ''}`}
              onClick={() => setEditorSection('routine')}
            >
              <IconCheckSquare size={13} />
              <span>固定任務</span>
              <span
                className={`cal-sec-pill ${routineTotalCount > 0 && routineDoneCount === routineTotalCount ? 'done' : ''}`}
              >
                {routineDoneCount}/{routineTotalCount}
              </span>
            </button>

            <button
              type="button"
              role="tab"
              aria-selected={editorSection === 'work'}
              className={`cal-sec-tab ${editorSection === 'work' ? 'active' : ''}`}
              onClick={() => setEditorSection('work')}
            >
              <IconBriefcase size={13} />
              <span>工作清單</span>
              <span
                className={`cal-sec-pill ${workTotalCount > 0 && workDoneCount === workTotalCount ? 'done' : ''}`}
              >
                {workDoneCount}/{workTotalCount}
              </span>
            </button>
          </div>

          <div className="cal-editor-body">
            {/* TAB 1: DAILY ROUTINE CHECKLIST */}
            {editorSection === 'routine' && (
              <>
                <div className="cal-progress-card">
                  <div className="cal-progress-head">
                    <span className="cal-progress-title">完成進度</span>
                    <strong
                      className={`cal-progress-pct ${routinePercent === 100 && routineTotalCount > 0 ? 'done' : ''}`}
                    >
                      {routineDoneCount} / {routineTotalCount} · {routinePercent}%
                    </strong>
                  </div>
                  <div className="cal-progress-track">
                    <div
                      className="cal-progress-fill routine"
                      style={{ width: `${routinePercent}%` }}
                    />
                  </div>
                </div>

                <div className="cal-routine-toolbar">
                  <button
                    type="button"
                    className="btn-secondary btn-sm"
                    onClick={() => setTemplatePanelOpen((v) => !v)}
                  >
                    <IconSettings size={12} />
                    {templatePanelOpen ? '收合模板' : '管理模板'}
                  </button>
                  <button
                    type="button"
                    className="btn-ghost btn-sm"
                    onClick={handleSyncTemplatesToDay}
                  >
                    <IconRefresh size={12} />
                    同步模板
                  </button>
                </div>

                {templatePanelOpen && (
                  <div className="cal-template-box">
                    <div className="cal-template-head">
                      <strong>固定任務模板</strong>
                    </div>
                    <div className="cal-template-list">
                      {templateDrafts.map((tpl) => (
                        <div key={tpl.id} className="cal-template-row">
                          <input
                            type="checkbox"
                            checked={tpl.enabled}
                            onChange={(e) =>
                              setTemplateDrafts(
                                templateDrafts.map((t) =>
                                  t.id === tpl.id ? { ...t, enabled: e.target.checked } : t
                                )
                              )
                            }
                          />
                          <input
                            type="text"
                            className="cal-food-name-input"
                            value={tpl.title}
                            onChange={(e) =>
                              setTemplateDrafts(
                                templateDrafts.map((t) =>
                                  t.id === tpl.id ? { ...t, title: e.target.value } : t
                                )
                              )
                            }
                          />
                          <input
                            type="text"
                            className="cal-mini-input cal-tpl-cat-inline"
                            placeholder="標籤"
                            value={tpl.category ?? ''}
                            onChange={(e) =>
                              setTemplateDrafts(
                                templateDrafts.map((t) =>
                                  t.id === tpl.id
                                    ? { ...t, category: e.target.value || null }
                                    : t
                                )
                              )
                            }
                          />
                          <button
                            type="button"
                            className="btn-icon sm"
                            onClick={() =>
                              setTemplateDrafts(templateDrafts.filter((t) => t.id !== tpl.id))
                            }
                            aria-label="刪除模板"
                          >
                            <IconTrash size={12} />
                          </button>
                        </div>
                      ))}
                    </div>
                    <div className="cal-template-add">
                      <input
                        type="text"
                        className="ui-input sm"
                        placeholder="任務名稱"
                        value={newTemplateTitle}
                        onChange={(e) => setNewTemplateTitle(e.target.value)}
                      />
                      <input
                        type="text"
                        className="ui-input sm cal-tpl-cat"
                        placeholder="分類"
                        value={newTemplateCategory}
                        onChange={(e) => setNewTemplateCategory(e.target.value)}
                      />
                      <button
                        type="button"
                        className="btn-secondary btn-sm"
                        onClick={handleAddTemplate}
                      >
                        <IconPlus size={12} />
                      </button>
                    </div>
                    <div className="cal-template-foot">
                      <button
                        type="button"
                        className="btn-primary btn-sm"
                        onClick={handleSaveTemplates}
                        disabled={savingTemplates}
                      >
                        <IconSave size={12} />
                        {savingTemplates ? '儲存中...' : '儲存模板'}
                      </button>
                    </div>
                  </div>
                )}

                <div className="cal-checklist">
                  {routineTasks.map((item) => (
                    <div
                      key={item.id}
                      className={`cal-check-item ${item.done ? 'is-done' : ''}`}
                    >
                      <label className="cal-check-main">
                        <input
                          type="checkbox"
                          checked={item.done}
                          onChange={() => handleToggleRoutine(item.id)}
                        />
                        <span className="cal-check-title">{item.title}</span>
                        {item.category && <span className="cal-check-tag">{item.category}</span>}
                      </label>
                      <button
                        type="button"
                        className="btn-icon sm cal-food-del-btn"
                        onClick={() => handleRemoveDayRoutine(item.id)}
                        aria-label={`移除 ${item.title}`}
                      >
                        <IconTrash size={12} />
                      </button>
                    </div>
                  ))}
                </div>

                <div className="cal-food-add-row">
                  <input
                    type="text"
                    className="cal-food-add-name"
                    placeholder="任務名稱（Enter 快速新增，自動更新事件）"
                    value={newDayRoutineTitle}
                    onChange={(e) => setNewDayRoutineTitle(e.target.value)}
                    onKeyDown={(e) => {
                      if (isPlainEnter(e)) {
                        e.preventDefault();
                        handleAddDayRoutine();
                      }
                    }}
                  />
                  <button
                    type="button"
                    className="btn-secondary btn-sm"
                    onClick={handleAddDayRoutine}
                    disabled={!newDayRoutineTitle.trim()}
                  >
                    <IconPlus size={12} />
                    新增
                  </button>
                </div>
              </>
            )}

            {/* TAB 2: DAILY WORK LIST (Flat checklist identical to Routine Tasks — NO subtasks) */}
            {editorSection === 'work' && (
              <>
                <div className="cal-progress-card">
                  <div className="cal-progress-head">
                    <div className="cal-progress-head-left">
                      <span className="cal-progress-title">完成進度</span>
                      <strong
                        className={`cal-progress-pct ${workPercent === 100 && workTotalCount > 0 ? 'done' : ''}`}
                      >
                        {workDoneCount} / {workTotalCount} · {workPercent}%
                      </strong>
                    </div>
                    <div className="cal-work-head-actions">
                      <button
                        type="button"
                        className="btn-ghost btn-sm cal-work-copy-btn"
                        onClick={() => void handleSyncJiraWork(selectedDate, false)}
                        disabled={syncingJira}
                        title="同步 Jira 卡片狀態並更新單日工作清單事件"
                      >
                        <IconRefresh size={11} />
                        {syncingJira ? '同步中...' : '同步 Jira'}
                      </button>
                    </div>
                  </div>
                  <div className="cal-progress-track">
                    <div
                      className="cal-progress-fill work"
                      style={{ width: `${workPercent}%` }}
                    />
                  </div>
                </div>

                {visibleWorkTasks.length === 0 ? (
                  <div className="cal-empty-hint">
                    目前尚無當日工作項目，請點擊上方「同步 Jira」拉取最新清單。
                  </div>
                ) : (
                  <div className="cal-checklist">
                    {visibleWorkTasks.map((task) => {
                      const jumpKey = task.jiraKey ?? null;
                      const statusLabel = task.jiraStatus || (task.done ? 'Done' : 'In Progress');
                      const cardPct = computeTaskPercent(task);
                      return (
                        <div
                          key={task.id}
                          className={`cal-check-item cal-work-flat-item ${task.done ? 'is-done' : ''}`}
                          onClick={() => onOpenJiraIssue?.(jumpKey)}
                          role="button"
                          tabIndex={0}
                          onKeyDown={(e) => {
                            if (isPlainEnter(e)) {
                              e.preventDefault();
                              onOpenJiraIssue?.(jumpKey);
                            }
                          }}
                          title="點擊前往 Jira 分頁檢視或編輯此卡片與 Sub-tasks"
                        >
                          <div className="cal-check-main">
                            <span
                              className={`cal-work-state-ico ${task.done ? 'is-done' : ''}`}
                              aria-hidden="true"
                            >
                              {task.done ? <IconCheck size={12} /> : '●'}
                            </span>
                            <span className="cal-check-title">{task.title}</span>
                          </div>
                          <div className="cal-work-flat-right">
                            <span className={`cal-work-pct-pill ${cardPct === 100 ? 'is-full' : ''}`}>
                              {cardPct}%
                            </span>
                            <span
                              className={`cal-check-tag ${task.done ? 'is-status-done' : ''}`}
                            >
                              {statusLabel}
                            </span>
                            <IconExternal size={11} className="cal-work-jump-ico" />
                          </div>
                        </div>
                      );
                    })}
                  </div>
                )}

                {workRelation.trim() && (
                  <div className="cal-work-relation-box">
                    <span className="cal-work-relation-label">關聯</span>
                    <div
                      style={{
                        fontSize: 12,
                        color: 'var(--ink-2)',
                        lineHeight: 1.5,
                        wordBreak: 'break-word',
                      }}
                    >
                      {workRelation}
                    </div>
                  </div>
                )}
              </>
            )}
          </div>
        </aside>
      </div>

      {/* Minimalist Interval Progress Report × Google Slides Modal */}
      {reportModalOpen && (
        <div className="modal-backdrop" onClick={() => setReportModalOpen(false)}>
          <div
            className="modal-card cal-report-modal"
            onClick={(e) => e.stopPropagation()}
            role="dialog"
            aria-label="區間進度報告"
          >
            <div className="cal-rpt-head">
              <div className="cal-rpt-title-wrap">
                <IconPresentation size={16} />
                <h3>進度報告</h3>
                <div className="cal-rpt-seg" role="tablist">
                  <button
                    type="button"
                    role="tab"
                    aria-selected={reportTab === 'summary'}
                    className={reportTab === 'summary' ? 'active' : ''}
                    onClick={() => setReportTab('summary')}
                  >
                    進度摘要
                  </button>
                  <button
                    type="button"
                    role="tab"
                    aria-selected={reportTab === 'slides'}
                    className={reportTab === 'slides' ? 'active' : ''}
                    onClick={() => setReportTab('slides')}
                  >
                    Google 簡報
                  </button>
                </div>
              </div>
              <button
                type="button"
                className="btn-icon sm"
                onClick={() => setReportModalOpen(false)}
                aria-label="關閉"
              >
                <IconX size={15} />
              </button>
            </div>

            {/* Compact Single-Row Range Strip */}
            <div className="cal-rpt-range-strip">
              <div className="cal-rpt-presets">
                <button
                  type="button"
                  className="cal-rpt-chip-btn"
                  onClick={() => {
                    const b = getWeekBounds(todayKey, 0);
                    setReportStart(b.start);
                    setReportEnd(b.end);
                    void loadIntervalReport(b.start, b.end);
                  }}
                >
                  本週
                </button>
                <button
                  type="button"
                  className="cal-rpt-chip-btn"
                  onClick={() => {
                    const b = getWeekBounds(todayKey, -1);
                    setReportStart(b.start);
                    setReportEnd(b.end);
                    void loadIntervalReport(b.start, b.end);
                  }}
                >
                  上週
                </button>
                <button
                  type="button"
                  className="cal-rpt-chip-btn"
                  onClick={() => {
                    const b = getMonthBounds(currentMonth);
                    setReportStart(b.start);
                    setReportEnd(b.end);
                    void loadIntervalReport(b.start, b.end);
                  }}
                >
                  本月
                </button>
              </div>

              <div className="cal-rpt-dates">
                <input
                  type="date"
                  className="cal-rpt-date-input"
                  value={reportStart}
                  onChange={(e) => {
                    const next = e.target.value;
                    setReportStart(next);
                    if (next && reportEnd && next <= reportEnd) {
                      void loadIntervalReport(next, reportEnd);
                    }
                  }}
                />
                <span className="cal-rpt-sep">–</span>
                <input
                  type="date"
                  className="cal-rpt-date-input"
                  value={reportEnd}
                  onChange={(e) => {
                    const next = e.target.value;
                    setReportEnd(next);
                    if (reportStart && next && reportStart <= next) {
                      void loadIntervalReport(reportStart, next);
                    }
                  }}
                />
              </div>
            </div>

            <div className="cal-rpt-body">
              {reportTab === 'summary' ? (
                loadingReport && !reportData ? (
                  <div className="cal-rpt-empty">彙整中...</div>
                ) : !reportData ||
                  (reportData.completedTasks.length === 0 &&
                    reportData.inProgressTasks.length === 0) ? (
                  <div className="cal-rpt-empty">此區間尚無工作紀錄</div>
                ) : (
                  <>
                    {/* Minimal Stat Pills */}
                    <div className="cal-rpt-stats">
                      <span className="cal-rpt-stat-pill done">
                        已完成 {reportData.completedTasks.length}
                      </span>
                      <span className="cal-rpt-stat-pill">
                        推進中 {reportData.inProgressTasks.length}
                      </span>
                      <span className="cal-rpt-stat-pill subtle">
                        區間子任務 +
                        {[...reportData.completedTasks, ...reportData.inProgressTasks].reduce(
                          (acc, t) => acc + (t.completedSubtasksInRange?.length ?? 0),
                          0
                        )}
                      </span>
                    </div>

                    {/* Clean Unified Task Cards */}
                    <div className="cal-rpt-task-list">
                      {[...reportData.completedTasks, ...reportData.inProgressTasks].map((t) => {
                        const cleanTitle = t.title
                          .replace(new RegExp(`^\\[${t.key}\\]\\s*`, 'i'), '')
                          .trim();
                        return (
                          <div
                            key={t.key}
                            className={`cal-rpt-task-card ${t.done ? 'is-done' : ''}`}
                          >
                            <div className="cal-rpt-task-head">
                              <div className="cal-rpt-task-main">
                                {t.jiraUrl ? (
                                  <a
                                    href={t.jiraUrl}
                                    target="_blank"
                                    rel="noopener noreferrer"
                                    className="cal-rpt-key"
                                  >
                                    {t.key}
                                  </a>
                                ) : (
                                  <span className="cal-rpt-key">{t.key}</span>
                                )}
                                <span className="cal-rpt-task-name">{cleanTitle || t.title}</span>
                              </div>
                              <div className="cal-rpt-task-progress">
                                <span className="cal-rpt-bar">
                                  <span
                                    className={`cal-rpt-bar-fill ${t.completionPercent === 100 ? 'done' : ''}`}
                                    style={{ width: `${t.completionPercent}%` }}
                                  />
                                </span>
                                <strong className="cal-rpt-pct">{t.completionPercent}%</strong>
                              </div>
                            </div>

                            {t.completedSubtasksInRange && t.completedSubtasksInRange.length > 0 && (
                              <ul className="cal-rpt-sublist">
                                {t.completedSubtasksInRange.map((s, idx) => (
                                  <li key={`${t.key}-sub-${idx}`}>
                                    <span className="cal-rpt-sub-date">
                                      {shortMd(s.completedAt)}
                                    </span>
                                    <span>{s.title}</span>
                                  </li>
                                ))}
                              </ul>
                            )}
                          </div>
                        );
                      })}
                    </div>
                  </>
                )
              ) : (
                /* Minimalist Google Slides Panel（未登入或缺少權限時嚴格鎖定） */
                !canUseGoogleSlides ? (
                  <div className="google-lock-box">
                    <strong>
                      {googleSignedIn
                        ? '🔒 Google Slides 權限尚未授權'
                        : '🔒 Google 簡報匯出功能已鎖定'}
                    </strong>
                    <p>
                      {googleSignedIn
                        ? '匯出 Google 簡報需要「Google Slides (presentations)」與「Google Drive」官方權限，請前往設定勾選並更新授權。'
                        : '您尚未登入 Google 帳號，所有與 Google 服務相關的功能（Drive / Calendar / Slides）均已鎖定。'}
                    </p>
                    <button
                      type="button"
                      className="btn-primary btn-sm"
                      onClick={() => {
                        setReportModalOpen(false);
                        onOpenGoogleSettings?.();
                      }}
                    >
                      前往設定登入 Google / 更新權限
                    </button>
                  </div>
                ) : (
                <div className="cal-rpt-slides">
                  <div className="cal-rpt-slides-mode">
                    <button
                      type="button"
                      className={`cal-rpt-chip-btn ${slidesMode === 'create_from_template' ? 'active' : ''}`}
                      onClick={() => setSlidesMode('create_from_template')}
                    >
                      依模板新建
                    </button>
                    <button
                      type="button"
                      className={`cal-rpt-chip-btn ${slidesMode === 'update_existing' ? 'active' : ''}`}
                      onClick={() => setSlidesMode('update_existing')}
                    >
                      更新既有簡報
                    </button>
                  </div>

                  {slidesMode === 'create_from_template' ? (
                    <>
                      <div className="cal-rpt-tpl-pill" style={{ justifyContent: 'space-between' }}>
                        <span>
                          {slidesConfig?.templateId
                            ? `模板：${
                                slidesConfig.templateId.startsWith('local:')
                                  ? slidesConfig.templateId.slice(6)
                                  : '已選擇 Google 簡報'
                              }`
                            : '尚未選擇模板'}
                        </span>
                        <button
                          type="button"
                          className="btn-secondary btn-sm"
                          onClick={() => setSlidesPickerTarget('template')}
                          disabled={savingSlidesCfg}
                        >
                          開啟
                        </button>
                      </div>

                      <input
                        type="text"
                        className="ui-input sm"
                        value={slidesTitleInput}
                        onChange={(e) => setSlidesTitleInput(e.target.value)}
                        placeholder={`報告標題（${reportStart} ～ ${reportEnd}）`}
                      />

                      <textarea
                        className="ui-input sm"
                        rows={5}
                        style={{ minHeight: 112, resize: 'vertical', lineHeight: 1.5 }}
                        value={slidesExtraInput}
                        onChange={(e) => setSlidesExtraInput(e.target.value)}
                        placeholder="補充指示（Gemini 將結合「進度摘要」與此處內容產出 Google 簡報）"
                      />

                      <div className="cal-rpt-slides-go">
                        <button
                          type="button"
                          className="btn-primary btn-sm"
                          onClick={handleRunSlidesReport}
                          disabled={runningSlides || !slidesConfig?.templateId}
                        >
                          <IconPresentation size={13} />
                          <span>{runningSlides ? '產生報告中...' : '產生報告'}</span>
                        </button>
                      </div>
                    </>
                  ) : (
                    <>
                      <div className="cal-rpt-tpl-pill" style={{ justifyContent: 'space-between' }}>
                        <span>
                          {existingSlidesUrlInput.trim()
                            ? `既有簡報：${existingSlidesLabel || '已選擇'}`
                            : '尚未選擇既有簡報'}
                        </span>
                        <button
                          type="button"
                          className="btn-secondary btn-sm"
                          onClick={() => setSlidesPickerTarget('existing')}
                        >
                          開啟
                        </button>
                      </div>

                      <div className="cal-rpt-slides-go" style={{ display: 'flex', gap: 8, flexWrap: 'wrap' }}>
                        <button
                          type="button"
                          className="btn-primary btn-sm"
                          onClick={() => {
                            void loadSlidesGeminiModels();
                            setSlidesPlanModalOpen(true);
                          }}
                          disabled={!existingSlidesUrlInput.trim()}
                        >
                          <IconSparkle size={13} />
                          <span>詢問 Gemini（產生 Plan）</span>
                        </button>
                        <button
                          type="button"
                          className="btn-secondary btn-sm"
                          onClick={handleRunSlidesReport}
                          disabled={runningSlides || !existingSlidesUrlInput.trim()}
                        >
                          <IconPresentation size={13} />
                          <span>{runningSlides ? '更新中...' : '直接更新'}</span>
                        </button>
                      </div>
                    </>
                  )}

                  {slidesResult && (
                    <div className={`cal-slides-result ${slidesResult.ok ? 'is-ok' : 'is-err'}`}>
                      <div className="cal-slides-result-head">
                        <span>{slidesResult.message}</span>
                        {slidesResult.presentationUrl && (
                          <a
                            href={slidesResult.presentationUrl}
                            target="_blank"
                            rel="noopener noreferrer"
                            className="btn-primary btn-sm"
                          >
                            <IconExternal size={12} />
                            開啟簡報
                          </a>
                        )}
                      </div>
                    </div>
                  )}

                  {slidesConfig && slidesConfig.recentPresentations.length > 0 && (
                    <div className="cal-slides-history">
                      <span className="cal-slides-history-label">最近簡報</span>
                      <div className="cal-slides-history-list">
                        {slidesConfig.recentPresentations.slice(0, 3).map((item) => (
                          <div key={item.presentationId} className="cal-slides-history-item">
                            <a href={item.url} target="_blank" rel="noopener noreferrer">
                              <IconExternal size={11} />
                              <span>{item.title}</span>
                            </a>
                            <button
                              type="button"
                              className="cal-rpt-link-btn"
                              onClick={() => {
                                setSlidesMode('update_existing');
                                setExistingSlidesUrlInput(item.url);
                              }}
                            >
                              代入
                            </button>
                          </div>
                        ))}
                      </div>
                    </div>
                  )}
                </div>
                )
              )}
            </div>

            {reportTab === 'summary' && (
              <div className="cal-rpt-foot">
                <div className="cal-rpt-foot-left">
                  <button
                    type="button"
                    className="btn-primary btn-sm"
                    onClick={() => void handleCopyReport('list')}
                    disabled={!reportData}
                  >
                    <IconCopy size={12} />
                    複製清單
                  </button>
                  <button
                    type="button"
                    className="btn-ghost btn-sm"
                    onClick={() => void handleCopyReport('markdown')}
                    disabled={!reportData}
                  >
                    Markdown
                  </button>
                </div>
                <button
                  type="button"
                  className="btn-secondary btn-sm"
                  onClick={() => setReportTab('slides')}
                >
                  <IconPresentation size={12} />
                  Google 簡報 →
                </button>
              </div>
            )}
          </div>
        </div>
      )}

      {/* Range Copy Work List Modal（統一置於「進度報告」旁，可選擇時間區間） */}
      {copyListModalOpen && (
        <div
          className="modal-backdrop"
          onClick={() => setCopyListModalOpen(false)}
          role="dialog"
          aria-modal="true"
          aria-label="選擇時間區間複製工作清單"
        >
          <div className="modal-card cal-rpt-modal" onClick={(e) => e.stopPropagation()}>
            <header className="modal-head">
              <div>
                <h3 className="modal-title">複製清單（選擇時間區間）</h3>
                <p className="modal-sub">
                  依 IEINBUIS-* 由大到小彙整，複製時保留可點擊 Jira 超連結與完成進度
                </p>
              </div>
              <button
                type="button"
                className="btn-icon"
                onClick={() => setCopyListModalOpen(false)}
                aria-label="關閉"
              >
                <IconX size={16} />
              </button>
            </header>

            <div className="cal-rpt-body">
              <div className="cal-rpt-range-bar" style={{ marginBottom: 12 }}>
                <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap', marginBottom: 8 }}>
                  <button
                    type="button"
                    className="btn-ghost btn-sm"
                    onClick={() => applyCopyListPreset('today')}
                  >
                    單日 ({selectedDate})
                  </button>
                  <button
                    type="button"
                    className="btn-ghost btn-sm"
                    onClick={() => applyCopyListPreset('this_week')}
                  >
                    本週
                  </button>
                  <button
                    type="button"
                    className="btn-ghost btn-sm"
                    onClick={() => applyCopyListPreset('last_week')}
                  >
                    上週
                  </button>
                  <button
                    type="button"
                    className="btn-ghost btn-sm"
                    onClick={() => applyCopyListPreset('last7')}
                  >
                    近 7 天
                  </button>
                  <button
                    type="button"
                    className="btn-ghost btn-sm"
                    onClick={() => applyCopyListPreset('this_month')}
                  >
                    本月
                  </button>
                </div>

                <div style={{ display: 'flex', alignItems: 'center', gap: 8, flexWrap: 'wrap' }}>
                  <input
                    type="date"
                    className="ui-input sm"
                    value={copyListStart}
                    onChange={(e) => {
                      const next = e.target.value;
                      setCopyListStart(next);
                      if (next) {
                        const nextEnd = !copyListEnd || next > copyListEnd ? next : copyListEnd;
                        if (nextEnd !== copyListEnd) setCopyListEnd(nextEnd);
                        void loadCopyListRange(next, nextEnd);
                      }
                    }}
                  />
                  <span>～</span>
                  <input
                    type="date"
                    className="ui-input sm"
                    value={copyListEnd}
                    onChange={(e) => {
                      const next = e.target.value;
                      setCopyListEnd(next);
                      if (next) {
                        const nextStart = !copyListStart || next < copyListStart ? next : copyListStart;
                        if (nextStart !== copyListStart) setCopyListStart(nextStart);
                        void loadCopyListRange(nextStart, next);
                      }
                    }}
                  />
                  <button
                    type="button"
                    className="btn-secondary btn-sm"
                    disabled={loadingCopyList || !copyListStart || !copyListEnd}
                    onClick={() => void loadCopyListRange(copyListStart, copyListEnd)}
                  >
                    <IconRefresh size={12} />
                    {loadingCopyList ? '載入中...' : '套用區間'}
                  </button>
                </div>
              </div>

              {loadingCopyList ? (
                <div style={{ padding: 24, textAlign: 'center', color: 'var(--ink-3)' }}>
                  彙整區間工作清單中...
                </div>
              ) : copyListData && (copyListData.copyText || copyListData.markdown) ? (
                copyListData.copyHtml ? (
                  <div
                    className="mono"
                    style={{
                      background: 'var(--surface-2, #faf7f2)',
                      border: '1px solid var(--border, #e6dfd5)',
                      borderRadius: 10,
                      padding: 14,
                      fontSize: 12.5,
                      lineHeight: 1.7,
                      maxHeight: 360,
                      overflowY: 'auto',
                    }}
                    dangerouslySetInnerHTML={{
                      __html: copyListData.copyHtml.replace(
                        /<a href=/g,
                        '<a target="_blank" rel="noreferrer" style="color:var(--brand);text-decoration:underline;" href='
                      ),
                    }}
                  />
                ) : (
                  <pre
                    className="mono"
                    style={{
                      whiteSpace: 'pre-wrap',
                      background: 'var(--surface-2, #faf7f2)',
                      border: '1px solid var(--border, #e6dfd5)',
                      borderRadius: 10,
                      padding: 14,
                      fontSize: 12.5,
                      lineHeight: 1.6,
                      maxHeight: 360,
                      overflowY: 'auto',
                      margin: 0,
                    }}
                  >
                    {copyListData.copyText || copyListData.markdown}
                  </pre>
                )
              ) : (
                <div style={{ padding: 24, textAlign: 'center', color: 'var(--ink-3)' }}>
                  此時間區間尚無工作清單紀錄
                </div>
              )}
            </div>

            <div className="cal-rpt-foot">
              <span className="mono" style={{ fontSize: 12, color: 'var(--ink-3)' }}>
                {copyListStart} ～ {copyListEnd}
              </span>
              <div style={{ display: 'flex', gap: 8 }}>
                <button
                  type="button"
                  className="btn-ghost btn-sm"
                  onClick={() => setCopyListModalOpen(false)}
                >
                  關閉
                </button>
                <button
                  type="button"
                  className="btn-primary btn-sm"
                  onClick={() => void handleCopyRangeListNow()}
                  disabled={loadingCopyList || !copyListData}
                >
                  {copiedRangeList ? <IconCheck size={12} /> : <IconCopy size={12} />}
                  {copiedRangeList ? '已複製！' : '複製清單'}
                </button>
              </div>
            </div>
          </div>
        </div>
      )}
      <SlidesPickerModal
        open={slidesPickerTarget !== null}
        title={slidesPickerTarget === 'template' ? '選擇簡報模板' : '選擇既有簡報'}
        onSelect={(picked) => void handlePickedSlide(picked)}
        onClose={() => setSlidesPickerTarget(null)}
      />

      <UnifiedPlanModal
        open={slidesPlanModalOpen}
        scope="calendar_slides"
        title="更新既有簡報"
        subtitle={`${reportStart} ～ ${reportEnd}`}
        welcomeMessage={`輸入補充指示並點「產生 Plan」，確認後點「確認並執行 Plan」寫入 Google 簡報。`}
        inputPlaceholderFirst="輸入補充指示…"
        inputPlaceholderRefine="輸入調整意見…"
        executeLabel="確認並執行 Plan"
        models={
          slidesGeminiModels.length > 0
            ? slidesGeminiModels.map((m) => ({
                id: m.id,
                displayName: m.displayName,
                available: m.available,
              }))
            : [{ id: 'gemini-2.5-flash', displayName: 'Gemini 2.5 Flash', available: true }]
        }
        selectedModel={slidesSelectedModel}
        onSelectModel={setSlidesSelectedModel}
        onGenerateOrRefinePlan={async ({ turns, currentPlan, model, signal }) => {
          const res = await fetch('/api/calendar/report/slides/gemini-discuss', {
            method: 'POST',
            headers: { 'Content-Type': 'application/json' },
            signal,
            body: JSON.stringify({
              startDate: reportStart,
              endDate: reportEnd,
              targetSlidesLabel: existingSlidesLabel || existingSlidesUrlInput,
              messages: turns.map((t) => ({ role: t.role, content: t.content })),
              currentPlan,
              model,
            }),
          });
          if (!res.ok) throw new Error((await res.text()) || `HTTP ${res.status}`);
          const data = (await res.json()) as {
            reply: string;
            plan: string;
            model?: string;
            warning?: string | null;
          };
          if (data.warning) void loadSlidesGeminiModels();
          return {
            reply: data.reply,
            plan: data.plan,
            modelUsed: data.model,
            warning: data.warning,
          };
        }}
        onExecutePlan={async ({ plan, signal }) => {
          const res = await fetch('/api/calendar/report/slides', {
            method: 'POST',
            headers: { 'Content-Type': 'application/json' },
            signal,
            body: JSON.stringify({
              mode: 'update_existing',
              startDate: reportStart,
              endDate: reportEnd,
              title: slidesTitleInput.trim() || null,
              targetSlidesUrl: existingSlidesUrlInput.trim(),
              extraInstruction: plan,
            }),
          });
          if (!res.ok) throw new Error((await res.text()) || `HTTP ${res.status}`);
          const data: GoogleSlidesReportResult = await res.json();
          setSlidesResult(data);
          return {
            message: data.message || '已成功將 Plan 內容寫入 Google 簡報！',
            linkUrl: data.presentationUrl,
          };
        }}
        onClose={() => setSlidesPlanModalOpen(false)}
        onNotify={onNotify}
      />
    </div>
  );
};
