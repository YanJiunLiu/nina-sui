export type StaticFileType =
  | 'markdown'
  | 'code'
  | 'json'
  | 'image'
  | 'csv'
  | 'html'
  | 'pdf'
  | 'text';

export type StaticSource = 'workspace' | 'antigravity' | 'conversation' | 'zdoc' | 'remote';

export type RemoteSourceKind = 'ssh';

export interface RemoteSourcePublic {
  id: string;
  name: string;
  kind: RemoteSourceKind | string;
  kindLabel: string;
  host: string;
  port: number;
  username: string | null;
  remotePath: string;
  identityFile: string | null;
  endpointDisplay: string;
  enabled: boolean;
  connected: boolean;
  fileCount: number;
  lastSyncedAt: string | null;
  lastError: string | null;
  createdAt: string;
  updatedAt: string;
}

export interface RemoteSourceInput {
  id?: string;
  name: string;
  host: string;
  port: number;
  username: string | null;
  remotePath: string;
  identityFile: string | null;
  enabled: boolean;
}

export interface RemoteConnectionTestResult {
  ok: boolean;
  kind: string;
  message: string;
  fileCount: number;
  latencyMs: number;
}

export interface FolderGroup {
  id: string;
  name: string;
  icon: string;
  color: string;
  order: number;
}

export interface StaticDirConfig {
  id: string;
  label: string;
  path: string;
  enabled: boolean;
  groupId: string | null;
}

export interface WorkspaceSettings {
  showAntigravityConversations: boolean;
  showAntigravityBrain: boolean;
  antigravityHome: string | null;
  zdocRoot: string | null;
  onboardingDismissed: boolean;
  staticDirs: StaticDirConfig[];
  groups: FolderGroup[];
  folderGroupMap: Record<string, string>;
}

export interface SettingsResponse {
  settings: WorkspaceSettings;
  resolvedAntigravityHome: string | null;
  resolvedZdocRoot: string;
  resolvedStaticDirPaths: string[];
  antigravityConnected: boolean;
  settingsFilePath: string;
  repoRootPath: string;
}

export interface PathBreadcrumb {
  name: string;
  path: string;
}

export interface PathShortcut {
  label: string;
  path: string;
}

export interface BrowseDirEntry {
  name: string;
  path: string;
  isHidden: boolean;
  kind?: 'folder' | 'file';
  size?: number;
}

export interface BrowseFsResponse {
  currentPath: string;
  parentPath: string | null;
  breadcrumbs: PathBreadcrumb[];
  shortcuts: PathShortcut[];
  entries: BrowseDirEntry[];
}

export interface MkdirResponse {
  ok: boolean;
  path: string;
  name: string;
}

export interface HooksInstallStatus {
  installed: boolean;
  configPath: string;
  scope: string;
}

export interface StaticTreeNode {
  id: string;
  name: string;
  path: string;
  physicalPath: string | null;
  kind: 'folder' | 'file';
  source: StaticSource;
  fileType: StaticFileType | null;
  size: number;
  modifiedAt: string;
  fileCount: number;
  groupId: string | null;
  groupName: string | null;
  deletable: boolean;
  children: StaticTreeNode[];
}

export interface StaticTreeResponse {
  roots: StaticTreeNode[];
  groups: FolderGroup[];
  zdocGroups: string[];
  totalFiles: number;
  antigravityHome: string | null;
  zdocRoot: string;
  antigravityConnected: boolean;
  remoteSources?: RemoteSourcePublic[];
}

export interface BookSubChapter {
  number: string;
  id: string;
  title: string;
  path: string;
  kind: 'file' | 'folder';
  fileType: StaticFileType | null;
  summary: string;
  keyPoints: string[];
  wordCount: number;
  modifiedAt: string;
}

export interface BookChapter {
  chapterNumber: number;
  id: string;
  title: string;
  folderPath: string;
  source: StaticSource;
  groupId: string;
  groupName: string;
  groupColor: string;
  groupIcon: string;
  overview: string;
  itemCount: number;
  subChapters: BookSubChapter[];
}

export interface BookOutlineResponse {
  bookTitle: string;
  generatedAt: string;
  groups: FolderGroup[];
  chapters: BookChapter[];
}

export interface StaticFileResponse {
  path: string;
  name: string;
  chapter: string;
  source: StaticSource;
  fileType: StaticFileType;
  language: string | null;
  mimeType: string;
  size: number;
  modifiedAt: string;
  editable: boolean;
  content: string | null;
  rawUrl: string;
  title: string | null;
  description: string | null;
  tags: string[];
}

export interface SaveFileResponse {
  ok: boolean;
  path: string;
  size: number;
  modifiedAt: string;
}

export interface DeleteEntryResponse {
  ok: boolean;
  path: string;
  kind: 'file' | 'folder';
}

export interface RenameEntryResponse {
  ok: boolean;
  oldPath: string;
  newPath: string;
  name: string;
  kind: 'file' | 'folder';
}

export interface CreateFolderResponse {
  ok: boolean;
  path: string;
  name: string;
  groupId: string | null;
}

export interface CopyToZdocResponse {
  ok: boolean;
  sourcePath: string;
  targetPath: string;
  fileName: string;
}

export interface GDriveFileEntry {
  groupId: string;
  relativePath: string;
  virtualPath: string;
  physicalPath: string;
  size: number;
  modifiedAt: string;
  status: 'new' | 'modified' | 'synced';
  lastSyncedAt: string | null;
}

export interface GDriveGroupSummary {
  groupId: string;
  name: string;
  physicalPath: string;
  totalFiles: number;
  newCount: number;
  modifiedCount: number;
  syncedCount: number;
  pendingCount: number;
  files: GDriveFileEntry[];
}

export interface GDriveSyncPlan {
  zdocRoot: string;
  remoteFolderName: string;
  remoteFolderId: string | null;
  lastSyncedAt: string | null;
  totalFiles: number;
  newCount: number;
  modifiedCount: number;
  syncedCount: number;
  pendingCount: number;
  groups: GDriveGroupSummary[];
  antigravityPrompt: string;
}

export interface StaticSearchHit {
  path: string;
  name: string;
  title: string;
  chapter: string;
  groupId: string;
  groupName: string;
  fileType: StaticFileType;
  snippet: string;
  matchType: 'title' | 'filename' | 'content' | string;
}

export interface StaticSearchResponse {
  query: string;
  hits: StaticSearchHit[];
}

export type LiveTaskStatus = 'running' | 'idle' | 'done' | 'error';
export type LiveStepStatus = 'pending' | 'in_progress' | 'done' | 'failed' | 'skipped';
export type LiveEventKind =
  | 'user_input'
  | 'thinking'
  | 'tool_call'
  | 'hook'
  | 'artifact'
  | 'error'
  | 'stop';
export type LiveEventStatus = 'running' | 'done' | 'error';

export interface LiveSessionSummary {
  conversationId: string;
  shortId: string;
  title: string;
  model: string;
  status: LiveTaskStatus;
  currentFocus: string;
  updatedAt: string;
  stepCount: number;
  artifactCount: number;
}

export interface LiveTaskStep {
  id: string;
  title: string;
  status: LiveStepStatus;
  detail: string | null;
  startedAt: string | null;
  finishedAt: string | null;
  durationMs: number | null;
  events: LiveTaskEvent[];
  toolCount: number;
  artifactCount: number;
  errorCount: number;
}

export interface LiveTaskEvent {
  id: string;
  timestamp: string;
  kind: LiveEventKind;
  title: string;
  detail: string;
  status: LiveEventStatus;
  artifactPath: string | null;
}

export interface CapturedArtifact {
  name: string;
  path: string;
  fileType: StaticFileType;
  modifiedAt: string;
}

export interface LiveCurrentTask {
  conversationId: string;
  title: string;
  model: string;
  status: LiveTaskStatus;
  currentFocus: string;
  currentStage: string;
  progressPercent: number;
  updatedAt: string;
  steps: LiveTaskStep[];
  events: LiveTaskEvent[];
  capturedArtifacts: CapturedArtifact[];
}

export interface GoogleAccountStatus {
  connected: boolean;
  status: 'connected' | 'not_signed_in' | 'antigravity_missing' | string;
  accountEmail: string | null;
  checkedSource: string;
  message: string;
}

export interface LiveCaptureSnapshot {
  connected: boolean;
  source: 'brain_watcher' | 'hooks' | 'brain_watcher+hooks' | 'demo' | 'disconnected' | string;
  antigravityHome: string | null;
  activeConversationId: string | null;
  runningCount?: number;
  sessions: LiveSessionSummary[];
  currentTask: LiveCurrentTask | null;
  tasks?: LiveCurrentTask[];
  googleAccount?: GoogleAccountStatus;
}

export interface FoodItem {
  id: string;
  name: string;
  calories: number | null;
  note?: string | null;
}

export interface MealEntry {
  items: FoodItem[];
  time: string | null;
  /** Legacy compatibility fields */
  content?: string;
  calories?: number | null;
}

export interface RoutineTemplate {
  id: string;
  title: string;
  category: string | null;
  enabled: boolean;
}

export interface RoutineTaskItem {
  id: string;
  templateId?: string | null;
  title: string;
  category?: string | null;
  done: boolean;
}

export interface WorkSubtask {
  id: string;
  title: string;
  done: boolean;
}

export interface GrillMessage {
  role: 'user' | 'gemini' | string;
  content: string;
  timestamp?: string | null;
}

export interface WorkTaskItem {
  id: string;
  title: string;
  done: boolean;
  priority: 'high' | 'medium' | 'low' | string;
  estimatedMinutes: number | null;
  definitionOfDone: string;
  subtasks: WorkSubtask[];
  grillSummary: string | null;
  grillTranscript: GrillMessage[];
  jiraKey?: string | null;
  createdAt: string;
}

export interface DailyHealthRecord {
  date: string;
  breakfast: MealEntry;
  lunch: MealEntry;
  dinner: MealEntry;
  snack: string | null;
  weightKg: number | null;
  note: string;
  routineTasks: RoutineTaskItem[];
  workTasks: WorkTaskItem[];
  updatedAt: string;
}

export interface WeightPoint {
  date: string;
  weightKg: number;
}

export interface MonthHealthSummary {
  recordedDays: number;
  weightDays: number;
  completeMealDays: number;
  avgWeightKg: number | null;
  minWeightKg: number | null;
  maxWeightKg: number | null;
  latestWeightKg: number | null;
  weightDeltaKg: number | null;
  routineCompleted: number;
  routineTotal: number;
  routineCompletionRate: number | null;
  workCompleted: number;
  workTotal: number;
  workCompletionRate: number | null;
}

export interface CalendarMonthResponse {
  month: string;
  records: Record<string, DailyHealthRecord>;
  summary: MonthHealthSummary;
  weightSeries: WeightPoint[];
  latestOverallWeight: WeightPoint | null;
  routineTemplates: RoutineTemplate[];
  geminiConfigured: boolean;
  geminiModel: string;
}

export interface UpsertDayRecordRequest {
  breakfast: MealEntry;
  lunch: MealEntry;
  dinner: MealEntry;
  snack: string | null;
  weightKg: number | null;
  note: string;
  routineTasks: RoutineTaskItem[];
  workTasks: WorkTaskItem[];
}

export interface SuggestedWorkTask {
  title: string;
  priority: 'high' | 'medium' | 'low' | string;
  estimatedMinutes: number | null;
  definitionOfDone: string;
  subtasks: string[];
  grillSummary: string;
  jiraKey?: string | null;
}

export interface GrillWorkTaskResponse {
  mode: 'gemini_api' | 'guided_local' | string;
  model: string;
  reply: string;
  readyToAdd: boolean;
  questionRound: number;
  suggestedTask: SuggestedWorkTask | null;
  antigravityPrompt: string;
  warning: string | null;
}

export interface GeminiConfigPublic {
  configured: boolean;
  source: string;
  model: string;
  maskedKey: string | null;
}

/* Pikmin Bloom Hub Types */
export interface PikminFlowerInfo {
  name: string;
  colors: string[];
  bonusNote: string;
  seasonalFlowers: string[];
}

export interface PikminEventInfo {
  id: string;
  title: string;
  badge: string;
  startDate: string;
  endDate: string;
  status: 'active' | 'upcoming' | 'ended' | string;
  summary: string;
  highlights: string[];
  featuredDecors: string[];
  rewards: string[];
}

export interface PikminMushroomInfo {
  id: string;
  name: string;
  mushroomType: 'event' | 'giant_event' | 'seasonal_tip' | string;
  schedule: string;
  bullhornLimit: string;
  drops: string[];
  strongestDecors: string[];
  strategyTips: string[];
}

export interface PikminDecorEntry {
  id: string;
  name: string;
  subtitle: string;
  bonusPowerLabel: string;
  activeThisMonth: boolean;
  obtainHint: string;
  tags: string[];
  owned: boolean;
  note: string;
}

export interface PikminDecorLayer {
  layer: number;
  tierCode: string;
  title: string;
  criterionCode: 1 | 2 | 3 | number;
  criterionLabel: string;
  description: string;
  accentColor: string;
  items: PikminDecorEntry[];
}

export interface PikminHubData {
  month: string;
  updatedAt: string;
  sourceNote: string;
  flowerOfMonth: PikminFlowerInfo;
  events: PikminEventInfo[];
  eventMushrooms: PikminMushroomInfo[];
  decorLayers: PikminDecorLayer[];
  antigravityRefreshPrompt: string;
}

/* Corporate Self-Hosted Jira Integration Types */
export type JiraAuthMode = 'pat' | 'cookie' | 'basic';

export interface JiraConfigPublic {
  configured: boolean;
  baseUrl: string;
  authMode: JiraAuthMode | string;
  username: string | null;
  hasSecret: boolean;
  maskedSecret: string | null;
  defaultJql: string;
  ignoreTlsErrors: boolean;
  apiVersion: string;
}

export interface JiraConnectionTestResult {
  ok: boolean;
  displayName: string | null;
  emailAddress: string | null;
  username: string | null;
  message: string;
}

export interface JiraCommentItem {
  id: string;
  author: string;
  body: string;
  created: string;
  updated: string;
}

export interface JiraIssueSummary {
  key: string;
  summary: string;
  status: string;
  statusCategory: string;
  priority: string;
  issueType: string;
  assignee: string | null;
  reporter: string | null;
  labels: string[];
  updated: string;
  created: string;
  description: string;
  commentCount: number;
  browseUrl: string;
}

export interface JiraIssueDetail {
  issue: JiraIssueSummary;
  comments: JiraCommentItem[];
}

export interface JiraSearchResponse {
  total: number;
  jql: string;
  issues: JiraIssueSummary[];
}

export interface JiraIssueDraft {
  key: string;
  content: string;
  updatedAt: string;
}

export type PaperTone = 'ivory' | 'sepia' | 'night';

export interface SpeedReadConfig {
  enabled: boolean;
  bionic: boolean;
  pacer: boolean;
  rsvpOpen: boolean;
  wpm: number;
  pacerPlaying: boolean;
  pacerIndex: number;
}
