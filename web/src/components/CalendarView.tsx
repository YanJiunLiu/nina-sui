import React, { useCallback, useEffect, useMemo, useState } from 'react';
import type {
  CalendarMonthResponse,
  DailyHealthRecord,
  FoodItem,
  MealEntry,
  RoutineTaskItem,
  RoutineTemplate,
  UpsertDayRecordRequest,
  WeightPoint,
  WorkTaskItem,
} from '../types/companion';
import { GeminiGrillModal } from './GeminiGrillModal';
import {
  IconArrowLeft,
  IconArrowRight,
  IconBriefcase,
  IconCheck,
  IconCheckSquare,
  IconChevronDown,
  IconChevronRight,
  IconPlus,
  IconRefresh,
  IconSave,
  IconSettings,
  IconSparkle,
  IconTrash,
  IconUser,
} from './Icons';

interface CalendarViewProps {
  onNotify: (message: string, isError?: boolean) => void;
}

type EditorSection = 'basic' | 'routine' | 'work';
type MealKey = 'breakfast' | 'lunch' | 'dinner';

interface DayDraft {
  weightInput: string;
  breakfast: MealEntry;
  lunch: MealEntry;
  dinner: MealEntry;
  routineTasks: RoutineTaskItem[];
  workTasks: WorkTaskItem[];
  newFoodDrafts: Record<MealKey, { name: string; calories: string }>;
  dirty: boolean;
}

const DRAFT_STORAGE_KEY = 'nina-sui:calendar-drafts:v1';
const WEEKDAYS = ['日', '一', '二', '三', '四', '五', '六'];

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

function emptyNewFoodDrafts(): Record<MealKey, { name: string; calories: string }> {
  return {
    breakfast: { name: '', calories: '' },
    lunch: { name: '', calories: '' },
    dinner: { name: '', calories: '' },
  };
}

function normalizeMealEntry(meal?: MealEntry | null, prefix = 'm'): MealEntry {
  if (!meal) return emptyMeal();
  const items: FoodItem[] = Array.isArray(meal.items)
    ? meal.items.map((it, idx) => ({
        id: it.id || `${prefix}-${idx + 1}`,
        name: it.name ?? '',
        calories: it.calories ?? null,
        note: it.note ?? null,
      }))
    : [];
  if (items.length === 0 && (meal.content?.trim() || meal.calories != null)) {
    items.push({
      id: `${prefix}-legacy`,
      name: meal.content?.trim() || '餐點',
      calories: meal.calories ?? null,
      note: null,
    });
  }
  return {
    items,
    time: meal.time ?? null,
  };
}

function mealTotalCalories(meal?: MealEntry | null): number {
  if (!meal) return 0;
  if (Array.isArray(meal.items) && meal.items.length > 0) {
    return meal.items.reduce((acc, it) => acc + (it.calories ?? 0), 0);
  }
  return meal.calories ?? 0;
}

function mealHasData(meal?: MealEntry | null): boolean {
  if (!meal) return false;
  if (Array.isArray(meal.items) && meal.items.length > 0) return true;
  return Boolean(meal.content?.trim() || meal.calories != null);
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

function buildDraftFromServer(
  rec: DailyHealthRecord | undefined,
  templates: RoutineTemplate[]
): DayDraft {
  if (rec) {
    return {
      weightInput: rec.weightKg != null ? String(rec.weightKg) : '',
      breakfast: normalizeMealEntry(rec.breakfast, 'b'),
      lunch: normalizeMealEntry(rec.lunch, 'l'),
      dinner: normalizeMealEntry(rec.dinner, 'd'),
      routineTasks:
        rec.routineTasks && rec.routineTasks.length > 0
          ? rec.routineTasks
          : hydrateRoutinesFromTemplates(templates),
      workTasks: rec.workTasks ?? [],
      newFoodDrafts: emptyNewFoodDrafts(),
      dirty: false,
    };
  }
  return {
    weightInput: '',
    breakfast: emptyMeal(),
    lunch: emptyMeal(),
    dinner: emptyMeal(),
    routineTasks: hydrateRoutinesFromTemplates(templates),
    workTasks: [],
    newFoodDrafts: emptyNewFoodDrafts(),
    dirty: false,
  };
}

function loadDraftsFromStorage(): Record<string, DayDraft> {
  try {
    const raw = window.localStorage.getItem(DRAFT_STORAGE_KEY);
    if (!raw) return {};
    const parsed = JSON.parse(raw) as Record<string, DayDraft>;
    return parsed && typeof parsed === 'object' ? parsed : {};
  } catch {
    return {};
  }
}

function saveDraftsToStorage(drafts: Record<string, DayDraft>) {
  try {
    window.localStorage.setItem(DRAFT_STORAGE_KEY, JSON.stringify(drafts));
  } catch {
    // ignore storage quota errors
  }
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

const WeightTrendChart: React.FC<{ series: WeightPoint[] }> = ({ series }) => {
  if (series.length < 2) return null;

  const width = 560;
  const height = 100;
  const padX = 28;
  const padY = 18;
  const values = series.map((p) => p.weightKg);
  const minVal = Math.min(...values);
  const maxVal = Math.max(...values);
  const span = Math.max(0.5, maxVal - minVal);
  const yMin = minVal - span * 0.15;
  const yMax = maxVal + span * 0.15;

  const coords = series.map((pt, idx) => {
    const x =
      series.length === 1
        ? width / 2
        : padX + (idx / (series.length - 1)) * (width - padX * 2);
    const y =
      height - padY - ((pt.weightKg - yMin) / (yMax - yMin)) * (height - padY * 2);
    return { x, y, pt };
  });

  const linePath = coords
    .map((c, idx) => `${idx === 0 ? 'M' : 'L'} ${c.x.toFixed(1)} ${c.y.toFixed(1)}`)
    .join(' ');
  const areaPath = `${linePath} L ${coords[coords.length - 1].x.toFixed(1)} ${(height - padY).toFixed(1)} L ${coords[0].x.toFixed(1)} ${(height - padY).toFixed(1)} Z`;

  return (
    <div className="cal-chart-card">
      <div className="cal-chart-head">
        <span className="cal-chart-title">體重趨勢</span>
        <span className="cal-chart-range">
          {minVal.toFixed(1)} – {maxVal.toFixed(1)} kg
        </span>
      </div>
      <svg
        viewBox={`0 0 ${width} ${height}`}
        className="cal-chart-svg"
        role="img"
        aria-label="體重趨勢圖"
      >
        <defs>
          <linearGradient id="calWeightGrad" x1="0" y1="0" x2="0" y2="1">
            <stop offset="0%" stopColor="var(--brand)" stopOpacity="0.24" />
            <stop offset="100%" stopColor="var(--brand)" stopOpacity="0.01" />
          </linearGradient>
        </defs>
        <path d={areaPath} fill="url(#calWeightGrad)" />
        <path
          d={linePath}
          fill="none"
          stroke="var(--brand)"
          strokeWidth="2.2"
          strokeLinecap="round"
          strokeLinejoin="round"
        />
        {coords.map(({ x, y, pt }) => (
          <g key={pt.date}>
            <circle cx={x} cy={y} r="3.6" fill="var(--bg-surface)" stroke="var(--brand)" strokeWidth="2" />
          </g>
        ))}
        <text x={coords[0].x} y={height - 3} fontSize="10" fill="var(--ink-3)" textAnchor="start">
          {series[0].date.slice(5)} ({series[0].weightKg.toFixed(1)})
        </text>
        <text
          x={coords[coords.length - 1].x}
          y={height - 3}
          fontSize="10"
          fill="var(--ink-2)"
          fontWeight="600"
          textAnchor="end"
        >
          {series[series.length - 1].date.slice(5)} ({series[series.length - 1].weightKg.toFixed(1)})
        </text>
      </svg>
    </div>
  );
};

export const CalendarView: React.FC<CalendarViewProps> = ({ onNotify }) => {
  const todayKey = useMemo(() => getLocalTodayKey(), []);
  const [currentMonth, setCurrentMonth] = useState<string>(() => monthKeyOf(todayKey));
  const [selectedDate, setSelectedDate] = useState<string>(todayKey);
  const [monthData, setMonthData] = useState<CalendarMonthResponse | null>(null);
  const [loading, setLoading] = useState(true);
  const [saving, setSaving] = useState(false);
  const [deleting, setDeleting] = useState(false);

  const [editorSection, setEditorSection] = useState<EditorSection>('basic');

  // Per-date local draft cache (survives switching dates & tabs)
  const [draftsByDate, setDraftsByDate] = useState<Record<string, DayDraft>>(() =>
    loadDraftsFromStorage()
  );

  // Sync draft cache to localStorage
  useEffect(() => {
    saveDraftsToStorage(draftsByDate);
  }, [draftsByDate]);

  // Global routine template manager state
  const [newDayRoutineTitle, setNewDayRoutineTitle] = useState('');
  const [templatePanelOpen, setTemplatePanelOpen] = useState(false);
  const [templateDrafts, setTemplateDrafts] = useState<RoutineTemplate[]>([]);
  const [newTemplateTitle, setNewTemplateTitle] = useState('');
  const [newTemplateCategory, setNewTemplateCategory] = useState('');
  const [savingTemplates, setSavingTemplates] = useState(false);

  // Work task UI state
  const [expandedWorkIds, setExpandedWorkIds] = useState<Record<string, boolean>>({});
  const [grillOpen, setGrillOpen] = useState(false);

  const loadMonth = useCallback(
    async (month: string) => {
      setLoading(true);
      try {
        const res = await fetch(`/api/calendar?month=${encodeURIComponent(month)}`);
        if (!res.ok) throw new Error(`HTTP ${res.status}`);
        const data: CalendarMonthResponse = await res.json();
        setMonthData(data);
        setTemplateDrafts(data.routineTemplates ?? []);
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

  // Active day draft: prefer local unsaved draft for selectedDate, else hydrate from server record
  const activeDraft = useMemo<DayDraft>(() => {
    const cached = draftsByDate[selectedDate];
    if (cached) return cached;
    return buildDraftFromServer(
      monthData?.records?.[selectedDate],
      monthData?.routineTemplates ?? []
    );
  }, [draftsByDate, selectedDate, monthData]);

  const { weightInput, breakfast, lunch, dinner, routineTasks, workTasks, newFoodDrafts, dirty } =
    activeDraft;

  const updateCurrentDraft = useCallback(
    (updater: (prev: DayDraft) => DayDraft) => {
      setDraftsByDate((prevMap) => {
        const base =
          prevMap[selectedDate] ??
          buildDraftFromServer(
            monthData?.records?.[selectedDate],
            monthData?.routineTemplates ?? []
          );
        const next = updater(base);
        return { ...prevMap, [selectedDate]: next };
      });
    },
    [selectedDate, monthData]
  );

  const clearDateDraft = useCallback((dateKey: string) => {
    setDraftsByDate((prev) => {
      if (!(dateKey in prev)) return prev;
      const next = { ...prev };
      delete next[dateKey];
      return next;
    });
  }, []);

  const handleSelectDate = (dateKey: string) => {
    setSelectedDate(dateKey);
    const m = monthKeyOf(dateKey);
    if (m !== currentMonth) {
      setCurrentMonth(m);
    }
  };

  const persistRecord = useCallback(
    async (
      overrides?: Partial<{
        breakfast: MealEntry;
        lunch: MealEntry;
        dinner: MealEntry;
        routineTasks: RoutineTaskItem[];
        workTasks: WorkTaskItem[];
      }>,
      toastText?: string
    ) => {
      const trimmedWeight = weightInput.trim();
      let parsedWeight: number | null = null;
      if (trimmedWeight !== '') {
        const n = Number(trimmedWeight);
        if (!Number.isFinite(n) || n <= 0 || n > 500) {
          onNotify('體重請輸入 0.1 至 500 之間的有效數字', true);
          return false;
        }
        parsedWeight = Math.round(n * 10) / 10;
      }

      const payload: UpsertDayRecordRequest = {
        breakfast: overrides?.breakfast ?? breakfast,
        lunch: overrides?.lunch ?? lunch,
        dinner: overrides?.dinner ?? dinner,
        snack: null,
        weightKg: parsedWeight,
        note: '',
        routineTasks: overrides?.routineTasks ?? routineTasks,
        workTasks: overrides?.workTasks ?? workTasks,
      };

      setSaving(true);
      try {
        const res = await fetch(`/api/calendar/${encodeURIComponent(selectedDate)}`, {
          method: 'PUT',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify(payload),
        });
        const contentType = res.headers.get('content-type') || '';
        if (!res.ok) {
          const txt = await res.text();
          throw new Error(txt || `HTTP ${res.status}`);
        }
        if (!contentType.includes('application/json')) {
          throw new Error('伺服器未回傳 JSON，請確認後端版本已重新編譯啟動');
        }
        const saved: DailyHealthRecord = await res.json();
        if (!saved || saved.date !== selectedDate) {
          throw new Error('儲存回應資料異常');
        }
        clearDateDraft(selectedDate);
        if (toastText) {
          onNotify(toastText);
        }
        await loadMonth(currentMonth);
        return true;
      } catch (err) {
        onNotify(err instanceof Error ? `儲存失敗：${err.message}` : '儲存失敗', true);
        return false;
      } finally {
        setSaving(false);
      }
    },
    [
      weightInput,
      breakfast,
      lunch,
      dinner,
      routineTasks,
      workTasks,
      selectedDate,
      currentMonth,
      clearDateDraft,
      loadMonth,
      onNotify,
    ]
  );

  const handleSave = useCallback(() => {
    void persistRecord(undefined, `已儲存 ${selectedDate}`);
  }, [persistRecord, selectedDate]);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 's') {
        e.preventDefault();
        handleSave();
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [handleSave]);

  const handleDeleteDay = async () => {
    setDeleting(true);
    try {
      const res = await fetch(`/api/calendar/${encodeURIComponent(selectedDate)}`, {
        method: 'DELETE',
      });
      if (!res.ok) throw new Error(`HTTP ${res.status}`);
      clearDateDraft(selectedDate);
      onNotify(`已清除 ${selectedDate}`);
      await loadMonth(currentMonth);
    } catch (err) {
      onNotify(err instanceof Error ? `清除失敗：${err.message}` : '清除失敗', true);
    } finally {
      setDeleting(false);
    }
  };

  // --- Food object helpers (strictly button-triggered add) ---
  const handleAddFoodItem = (mealKey: MealKey) => {
    const draft = newFoodDrafts[mealKey];
    const name = draft.name.trim();
    const rawCal = draft.calories.trim();
    if (!name && !rawCal) return;

    const parsedCal = rawCal === '' ? null : Math.max(0, Math.round(Number(rawCal) || 0));
    const nextItem: FoodItem = {
      id: makeId(mealKey[0]),
      name: name || '未命名食物',
      calories: parsedCal,
      note: null,
    };
    updateCurrentDraft((prev) => ({
      ...prev,
      [mealKey]: {
        ...prev[mealKey],
        items: [...prev[mealKey].items, nextItem],
      },
      newFoodDrafts: {
        ...prev.newFoodDrafts,
        [mealKey]: { name: '', calories: '' },
      },
      dirty: true,
    }));
  };

  const handleUpdateFoodItem = (
    mealKey: MealKey,
    itemId: string,
    patch: Partial<FoodItem>
  ) => {
    updateCurrentDraft((prev) => ({
      ...prev,
      [mealKey]: {
        ...prev[mealKey],
        items: prev[mealKey].items.map((it) => (it.id === itemId ? { ...it, ...patch } : it)),
      },
      dirty: true,
    }));
  };

  const handleRemoveFoodItem = (mealKey: MealKey, itemId: string) => {
    updateCurrentDraft((prev) => ({
      ...prev,
      [mealKey]: {
        ...prev[mealKey],
        items: prev[mealKey].items.filter((it) => it.id !== itemId),
      },
      dirty: true,
    }));
  };

  // --- Routine task helpers ---
  const handleToggleRoutine = (id: string) => {
    updateCurrentDraft((prev) => ({
      ...prev,
      routineTasks: prev.routineTasks.map((t) => (t.id === id ? { ...t, done: !t.done } : t)),
      dirty: true,
    }));
  };

  const handleAddDayRoutine = () => {
    const title = newDayRoutineTitle.trim();
    if (!title) return;
    updateCurrentDraft((prev) => ({
      ...prev,
      routineTasks: [
        ...prev.routineTasks,
        { id: makeId('rt'), templateId: null, title, category: null, done: false },
      ],
      dirty: true,
    }));
    setNewDayRoutineTitle('');
  };

  const handleRemoveDayRoutine = (id: string) => {
    updateCurrentDraft((prev) => ({
      ...prev,
      routineTasks: prev.routineTasks.filter((t) => t.id !== id),
      dirty: true,
    }));
  };

  const handleSyncTemplatesToDay = () => {
    const enabledTemplates = (monthData?.routineTemplates ?? []).filter((t) => t.enabled);
    updateCurrentDraft((prev) => {
      const existingByTpl = new Map(
        prev.routineTasks.filter((r) => r.templateId).map((r) => [r.templateId!, r])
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
      const adHoc = prev.routineTasks.filter((r) => !r.templateId);
      return { ...prev, routineTasks: [...merged, ...adHoc], dirty: true };
    });
    onNotify('已同步模板');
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

  // --- Work task helpers ---
  const handleAddGrilledWorkTask = async (task: WorkTaskItem) => {
    const nextWork = [...workTasks, task];
    updateCurrentDraft((prev) => ({
      ...prev,
      workTasks: nextWork,
      dirty: true,
    }));
    setExpandedWorkIds((prev) => ({ ...prev, [task.id]: true }));
    setGrillOpen(false);
    setEditorSection('work');
    await persistRecord({ workTasks: nextWork }, `已加入工作「${task.title}」`);
  };

  const handleToggleWorkTask = (id: string) => {
    updateCurrentDraft((prev) => ({
      ...prev,
      workTasks: prev.workTasks.map((w) => (w.id === id ? { ...w, done: !w.done } : w)),
      dirty: true,
    }));
  };

  const handleToggleWorkSubtask = (taskId: string, subId: string) => {
    updateCurrentDraft((prev) => ({
      ...prev,
      workTasks: prev.workTasks.map((w) => {
        if (w.id !== taskId) return w;
        const nextSubs = w.subtasks.map((s) => (s.id === subId ? { ...s, done: !s.done } : s));
        const allSubsDone = nextSubs.length > 0 && nextSubs.every((s) => s.done);
        return { ...w, subtasks: nextSubs, done: allSubsDone ? true : w.done };
      }),
      dirty: true,
    }));
  };

  const handleDeleteWorkTask = (id: string) => {
    updateCurrentDraft((prev) => ({
      ...prev,
      workTasks: prev.workTasks.filter((w) => w.id !== id),
      dirty: true,
    }));
  };

  // --- Progress metrics ---
  const cells = useMemo(() => buildCalendarGrid(currentMonth), [currentMonth]);
  const summary = monthData?.summary;
  const hasExistingRecord = Boolean(monthData?.records?.[selectedDate]);
  const hasLocalDraft = Boolean(draftsByDate[selectedDate]?.dirty);

  const totalDayCalories =
    mealTotalCalories(breakfast) + mealTotalCalories(lunch) + mealTotalCalories(dinner);

  const routineDoneCount = routineTasks.filter((t) => t.done).length;
  const routineTotalCount = routineTasks.length;
  const routinePercent =
    routineTotalCount > 0 ? Math.round((routineDoneCount / routineTotalCount) * 100) : 0;

  const workDoneCount = workTasks.filter((w) => w.done).length;
  const workTotalCount = workTasks.length;
  const workPercent = workTotalCount > 0 ? Math.round((workDoneCount / workTotalCount) * 100) : 0;
  const workSubTotal = workTasks.reduce((acc, w) => acc + w.subtasks.length, 0);
  const workSubDone = workTasks.reduce(
    (acc, w) => acc + w.subtasks.filter((s) => s.done).length,
    0
  );

  const renderMealCard = (mealKey: MealKey, label: string, tagClass: string) => {
    const meal = activeDraft[mealKey];
    const mealKcal = mealTotalCalories(meal);
    const draft = newFoodDrafts[mealKey];

    return (
      <div className="cal-meal-card">
        <div className="cal-meal-head">
          <div className="cal-meal-title-left">
            <span className={`cal-meal-badge ${tagClass}`}>{label}</span>
            <span className="cal-meal-count">{meal.items.length}</span>
          </div>
          <div className="cal-meal-meta-inputs">
            <input
              type="time"
              className="cal-mini-input"
              value={meal.time ?? ''}
              onChange={(e) => {
                const val = e.target.value || null;
                updateCurrentDraft((prev) => ({
                  ...prev,
                  [mealKey]: { ...prev[mealKey], time: val },
                  dirty: true,
                }));
              }}
              aria-label={`${label}時間`}
            />
            <span className="cal-meal-kcal-pill">{mealKcal} kcal</span>
          </div>
        </div>

        {meal.items.length > 0 && (
          <div className="cal-food-list">
            {meal.items.map((item) => (
              <div key={item.id} className="cal-food-item-row">
                <input
                  type="text"
                  className="cal-food-name-input"
                  value={item.name}
                  placeholder="食物"
                  onChange={(e) =>
                    handleUpdateFoodItem(mealKey, item.id, { name: e.target.value })
                  }
                />
                <div className="cal-kcal-wrap">
                  <input
                    type="number"
                    min={0}
                    max={5000}
                    className="cal-mini-input kcal"
                    placeholder="0"
                    value={item.calories ?? ''}
                    onChange={(e) => {
                      const raw = e.target.value.trim();
                      handleUpdateFoodItem(mealKey, item.id, {
                        calories: raw === '' ? null : Math.max(0, Math.round(Number(raw) || 0)),
                      });
                    }}
                  />
                  <span className="cal-kcal-unit">kcal</span>
                </div>
                <button
                  type="button"
                  className="btn-icon sm cal-food-del-btn"
                  onClick={() => handleRemoveFoodItem(mealKey, item.id)}
                  aria-label={`刪除 ${item.name}`}
                >
                  <IconTrash size={12} />
                </button>
              </div>
            ))}
          </div>
        )}

        {/* Strictly button-triggered food add (no Enter auto-submit) */}
        <div className="cal-food-add-row">
          <input
            type="text"
            className="cal-food-add-name"
            placeholder="食物名稱"
            value={draft.name}
            onChange={(e) => {
              const val = e.target.value;
              updateCurrentDraft((prev) => ({
                ...prev,
                newFoodDrafts: {
                  ...prev.newFoodDrafts,
                  [mealKey]: { ...prev.newFoodDrafts[mealKey], name: val },
                },
                dirty: true,
              }));
            }}
          />
          <input
            type="number"
            min={0}
            max={5000}
            className="cal-mini-input kcal"
            placeholder="kcal"
            value={draft.calories}
            onChange={(e) => {
              const val = e.target.value;
              updateCurrentDraft((prev) => ({
                ...prev,
                newFoodDrafts: {
                  ...prev.newFoodDrafts,
                  [mealKey]: { ...prev.newFoodDrafts[mealKey], calories: val },
                },
                dirty: true,
              }));
            }}
          />
          <button
            type="button"
            className="btn-secondary btn-sm cal-food-add-btn"
            onClick={() => handleAddFoodItem(mealKey)}
            disabled={!draft.name.trim() && !draft.calories.trim()}
          >
            <IconPlus size={12} />
            新增
          </button>
        </div>
      </div>
    );
  };

  return (
    <div className="calendar-stage">
      <div className="calendar-layout">
        {/* Left Main Calendar & Monthly Stats */}
        <section className="cal-main-pane">
          <div className="cal-nav-bar">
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

          {/* Monthly KPI Summary Strip */}
          <div className="cal-kpi-grid">
            <div className="cal-kpi-card">
              <span className="cal-kpi-label">紀錄天數</span>
              <strong className="cal-kpi-val">{summary?.recordedDays ?? 0} 天</strong>
            </div>

            <div className="cal-kpi-card">
              <span className="cal-kpi-label">最新體重</span>
              <strong className="cal-kpi-val">
                {summary?.latestWeightKg != null
                  ? `${summary.latestWeightKg.toFixed(1)} kg`
                  : monthData?.latestOverallWeight
                    ? `${monthData.latestOverallWeight.weightKg.toFixed(1)} kg`
                    : '—'}
              </strong>
            </div>

            <div className="cal-kpi-card">
              <span className="cal-kpi-label">固定任務</span>
              <strong className="cal-kpi-val">
                {summary?.routineCompletionRate != null
                  ? `${summary.routineCompletionRate.toFixed(0)}%`
                  : '—'}
              </strong>
              <div className="cal-kpi-bar">
                <span
                  className="cal-kpi-bar-fill routine"
                  style={{ width: `${summary?.routineCompletionRate ?? 0}%` }}
                />
              </div>
            </div>

            <div className="cal-kpi-card">
              <span className="cal-kpi-label">工作清單</span>
              <strong className="cal-kpi-val">
                {summary?.workCompletionRate != null
                  ? `${summary.workCompletionRate.toFixed(0)}%`
                  : '—'}
              </strong>
              <div className="cal-kpi-bar">
                <span
                  className="cal-kpi-bar-fill work"
                  style={{ width: `${summary?.workCompletionRate ?? 0}%` }}
                />
              </div>
            </div>
          </div>

          {/* Weight Trend Chart */}
          {monthData && <WeightTrendChart series={monthData.weightSeries} />}

          {/* 7-Column Calendar Grid */}
          <div className="cal-grid-card">
            <div className="cal-weekdays">
              {WEEKDAYS.map((wd) => (
                <div key={wd} className="cal-weekday">
                  週{wd}
                </div>
              ))}
            </div>

            <div className="cal-days-grid">
              {cells.map((cell) => {
                const draftRec = draftsByDate[cell.dateKey];
                const rec = monthData?.records?.[cell.dateKey];
                const isToday = cell.dateKey === todayKey;
                const isSelected = cell.dateKey === selectedDate;
                const isDraftDirty = Boolean(draftRec?.dirty);

                const effectiveBreakfast = draftRec ? draftRec.breakfast : rec?.breakfast;
                const effectiveLunch = draftRec ? draftRec.lunch : rec?.lunch;
                const effectiveDinner = draftRec ? draftRec.dinner : rec?.dinner;
                const effectiveWeight = draftRec
                  ? draftRec.weightInput.trim()
                    ? Number(draftRec.weightInput)
                    : null
                  : (rec?.weightKg ?? null);
                const effectiveRoutines = draftRec ? draftRec.routineTasks : (rec?.routineTasks ?? []);
                const effectiveWorks = draftRec ? draftRec.workTasks : (rec?.workTasks ?? []);

                const hasB = mealHasData(effectiveBreakfast);
                const hasL = mealHasData(effectiveLunch);
                const hasD = mealHasData(effectiveDinner);
                const dayKcal =
                  mealTotalCalories(effectiveBreakfast) +
                  mealTotalCalories(effectiveLunch) +
                  mealTotalCalories(effectiveDinner);

                const rTotal = effectiveRoutines.length;
                const rDone = effectiveRoutines.filter((t) => t.done).length;
                const wTotal = effectiveWorks.length;
                const wDone = effectiveWorks.filter((t) => t.done).length;

                return (
                  <button
                    key={cell.dateKey}
                    type="button"
                    className={`cal-day-cell ${cell.inCurrentMonth ? '' : 'other-month'} ${
                      isToday ? 'is-today' : ''
                    } ${isSelected ? 'is-selected' : ''} ${rec ? 'has-record' : ''} ${
                      isDraftDirty ? 'has-draft' : ''
                    }`}
                    onClick={() => handleSelectDate(cell.dateKey)}
                  >
                    <div className="cal-day-top">
                      <span className={`cal-day-num ${isToday ? 'today-dot' : ''}`}>
                        {cell.day}
                      </span>
                      <div className="cal-day-top-right">
                        {isDraftDirty && <span className="cal-draft-dot" />}
                        {effectiveWeight != null && Number.isFinite(effectiveWeight) && effectiveWeight > 0 && (
                          <span className="cal-day-weight">{effectiveWeight.toFixed(1)}kg</span>
                        )}
                      </div>
                    </div>

                    <div className="cal-day-meals">
                      <span className={`cal-meal-pip ${hasB ? 'filled b' : ''}`}>早</span>
                      <span className={`cal-meal-pip ${hasL ? 'filled l' : ''}`}>午</span>
                      <span className={`cal-meal-pip ${hasD ? 'filled d' : ''}`}>晚</span>
                      {dayKcal > 0 && <span className="cal-day-kcal">{dayKcal}</span>}
                    </div>

                    {(rTotal > 0 || wTotal > 0) && (
                      <div className="cal-day-progress-badges">
                        {rTotal > 0 && (
                          <span
                            className={`cal-day-badge routine ${rDone === rTotal ? 'done' : ''}`}
                          >
                            固 {rDone}/{rTotal}
                          </span>
                        )}
                        {wTotal > 0 && (
                          <span
                            className={`cal-day-badge work ${wDone === wTotal ? 'done' : ''}`}
                          >
                            工 {wDone}/{wTotal}
                          </span>
                        )}
                      </div>
                    )}
                  </button>
                );
              })}
            </div>
          </div>
        </section>

        {/* Right Sticky Day Editor */}
        <aside className="cal-editor-pane">
          <div className="cal-editor-head">
            <div className="cal-editor-head-title">
              <h2 className="cal-editor-date">{formatDateHeading(selectedDate)}</h2>
              {hasLocalDraft && <span className="cal-draft-pill">暫存</span>}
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

          {/* 3 Section Tabs */}
          <div className="cal-section-tabs" role="tablist" aria-label="每日紀錄分類">
            <button
              type="button"
              role="tab"
              aria-selected={editorSection === 'basic'}
              className={`cal-sec-tab ${editorSection === 'basic' ? 'active' : ''}`}
              onClick={() => setEditorSection('basic')}
            >
              <IconUser size={13} />
              <span>基本資訊</span>
              {totalDayCalories > 0 && (
                <span className="cal-sec-pill">{totalDayCalories}k</span>
              )}
            </button>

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
            {/* TAB 1: BASIC INFO & FOOD OBJECTS */}
            {editorSection === 'basic' && (
              <>
                <div className="cal-weight-box">
                  <div className="cal-weight-label-row">
                    <label htmlFor="cal-weight-input" className="cal-weight-label">
                      體重
                    </label>
                    <span className="cal-total-kcal">{totalDayCalories} kcal</span>
                  </div>
                  <div className="cal-weight-input-row">
                    <input
                      id="cal-weight-input"
                      type="number"
                      step="0.1"
                      min="1"
                      max="500"
                      className="cal-weight-input"
                      placeholder="0.0"
                      value={weightInput}
                      onChange={(e) => {
                        const val = e.target.value;
                        updateCurrentDraft((prev) => ({
                          ...prev,
                          weightInput: val,
                          dirty: true,
                        }));
                      }}
                    />
                    <span className="cal-weight-unit">kg</span>
                  </div>
                </div>

                {renderMealCard('breakfast', '早餐', 'breakfast')}
                {renderMealCard('lunch', '午餐', 'lunch')}
                {renderMealCard('dinner', '晚餐', 'dinner')}
              </>
            )}

            {/* TAB 2: DAILY ROUTINE CHECKLIST */}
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
                        {item.category && (
                          <span className="cal-check-tag">{item.category}</span>
                        )}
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
                    placeholder="任務名稱"
                    value={newDayRoutineTitle}
                    onChange={(e) => setNewDayRoutineTitle(e.target.value)}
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

            {/* TAB 3: DAILY WORK LIST + GEMINI GRILL ME */}
            {editorSection === 'work' && (
              <>
                <div className="cal-progress-card">
                  <div className="cal-progress-head">
                    <span className="cal-progress-title">完成進度</span>
                    <strong
                      className={`cal-progress-pct ${workPercent === 100 && workTotalCount > 0 ? 'done' : ''}`}
                    >
                      {workDoneCount} / {workTotalCount} · {workPercent}%
                    </strong>
                  </div>
                  <div className="cal-progress-track">
                    <div
                      className="cal-progress-fill work"
                      style={{ width: `${workPercent}%` }}
                    />
                  </div>
                  {workSubTotal > 0 && (
                    <div className="cal-progress-sub">
                      子步驟 {workSubDone} / {workSubTotal}
                    </div>
                  )}
                </div>

                <button
                  type="button"
                  className="btn-primary cal-grill-launch-btn"
                  onClick={() => setGrillOpen(true)}
                >
                  <IconSparkle size={14} />
                  與 Gemini 討論新增工作
                </button>

                <div className="cal-work-list">
                  {workTasks.map((task) => {
                    const isExpanded = Boolean(expandedWorkIds[task.id]);
                    const subDone = task.subtasks.filter((s) => s.done).length;
                    const subTotal = task.subtasks.length;
                    return (
                      <div
                        key={task.id}
                        className={`cal-work-card ${task.done ? 'is-done' : ''}`}
                      >
                        <div className="cal-work-card-head">
                          <label className="cal-work-check">
                            <input
                              type="checkbox"
                              checked={task.done}
                              onChange={() => handleToggleWorkTask(task.id)}
                            />
                            <span className="cal-work-title">{task.title}</span>
                          </label>
                          <div className="cal-work-head-btns">
                            <button
                              type="button"
                              className="btn-icon sm"
                              onClick={() =>
                                setExpandedWorkIds((prev) => ({
                                  ...prev,
                                  [task.id]: !prev[task.id],
                                }))
                              }
                              aria-label="展開或收合細節"
                            >
                              {isExpanded ? (
                                <IconChevronDown size={13} />
                              ) : (
                                <IconChevronRight size={13} />
                              )}
                            </button>
                            <button
                              type="button"
                              className="btn-icon sm cal-food-del-btn"
                              onClick={() => handleDeleteWorkTask(task.id)}
                              aria-label={`刪除 ${task.title}`}
                            >
                              <IconTrash size={12} />
                            </button>
                          </div>
                        </div>

                        <div className="cal-work-meta">
                          <span className={`cal-prio-pill ${task.priority}`}>
                            {task.priority === 'high'
                              ? '高'
                              : task.priority === 'low'
                                ? '低'
                                : '中'}
                          </span>
                          {task.estimatedMinutes != null && (
                            <span className="cal-meta-chip">{task.estimatedMinutes}m</span>
                          )}
                          {task.jiraKey && (
                            <span className="cal-meta-chip jira">{task.jiraKey}</span>
                          )}
                          {subTotal > 0 && (
                            <span className="cal-meta-chip">
                              {subDone}/{subTotal}
                            </span>
                          )}
                        </div>

                        {isExpanded && (
                          <div className="cal-work-detail">
                            {task.definitionOfDone && (
                              <div className="cal-work-dod">
                                <strong>DoD：</strong>
                                <span>{task.definitionOfDone}</span>
                              </div>
                            )}

                            {task.subtasks.length > 0 && (
                              <div className="cal-work-subtasks">
                                {task.subtasks.map((sub) => (
                                  <label
                                    key={sub.id}
                                    className={`cal-subtask-item ${sub.done ? 'is-done' : ''}`}
                                  >
                                    <input
                                      type="checkbox"
                                      checked={sub.done}
                                      onChange={() => handleToggleWorkSubtask(task.id, sub.id)}
                                    />
                                    <span>{sub.title}</span>
                                  </label>
                                ))}
                              </div>
                            )}

                            {task.grillSummary && (
                              <div className="cal-work-grill-note">
                                <IconSparkle size={11} />
                                <span>{task.grillSummary}</span>
                              </div>
                            )}
                          </div>
                        )}
                      </div>
                    );
                  })}
                </div>
              </>
            )}
          </div>

          <footer className="cal-editor-foot">
            <div className="cal-foot-left">
              {hasExistingRecord && (
                <button
                  type="button"
                  className="btn-danger-outline"
                  onClick={handleDeleteDay}
                  disabled={deleting || saving}
                >
                  <IconTrash size={13} />
                  {deleting ? '清除中...' : '清除當日'}
                </button>
              )}
              {hasLocalDraft && (
                <button
                  type="button"
                  className="btn-ghost btn-sm"
                  onClick={() => clearDateDraft(selectedDate)}
                  disabled={saving}
                >
                  捨棄暫存
                </button>
              )}
            </div>
            <button
              type="button"
              className="btn-primary"
              onClick={handleSave}
              disabled={saving}
            >
              {dirty ? <IconSave size={14} /> : <IconCheck size={14} />}
              {saving ? '儲存中...' : dirty ? '儲存紀錄' : '已儲存'}
            </button>
          </footer>
        </aside>
      </div>

      <GeminiGrillModal
        open={grillOpen}
        dateKey={selectedDate}
        existingWorkTitles={workTasks.map((w) => w.title)}
        onClose={() => setGrillOpen(false)}
        onConfirmAdd={handleAddGrilledWorkTask}
        onNotify={onNotify}
      />
    </div>
  );
};
