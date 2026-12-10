export type StaticFileType =
  | 'markdown'
  | 'code'
  | 'json'
  | 'image'
  | 'csv'
  | 'html'
  | 'pdf'
  | 'text';

export type StaticSource =
  | 'workspace'
  | 'antigravity'
  | 'conversation'
  | 'zdoc'
  | 'remote'
  | 'remote-conversations-root'
  | 'remote-brain-root'
  | 'remote-zdoc-root'
  | 'remote-conversation'
  | 'remote-brain'
  | 'remote-zdoc';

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
  unifiedDataRoot?: string;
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
  localSyncDir?: string;
  defaultLocalSyncDir?: string;
  defaultRemoteFolderName?: string;
  inDocker?: boolean;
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
  completedAt?: string | null;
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
  jiraStatus?: string | null;
  relations?: string[];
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
  workRelation?: string;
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
  workRelation?: string;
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
export interface PikminSeasonalFlower {
  id: string;
  name: string;
  artKey: string;
  tag?: string;
}

export interface PikminFlowerInfo {
  name: string;
  colors: string[];
  bonusNote: string;
  seasonalFlowers: string[];
  imageUrl?: string;
  seasonalFlowerItems?: PikminSeasonalFlower[];
}

export interface PikminEventDetailSection {
  heading: string;
  items: string[];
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
  imageUrl?: string;
  detailSections?: PikminEventDetailSection[];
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
  imageUrl?: string;
}

export interface PikminDecorEntry {
  id: string;
  rank?: number | null;
  name: string;
  subtitle: string;
  bonusPowerLabel: string;
  activeThisMonth: boolean;
  obtainHint: string;
  tags: string[];
  owned: boolean;
  note: string;
  artKey?: string;
  imageUrl?: string | null;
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

export interface PikminMonthlyBoostItem {
  id: string;
  name: string;
  tier: string;
  bonusLabel: string;
  obtainHint: string;
  artKey: string;
  imageUrl?: string | null;
}

export interface PikminMonthlyCalendarEntry {
  monthNum: number;
  monthLabel: string;
  theme: string;
  decors: string[];
  note?: string;
}

export interface PikminCaveRuleItem {
  badge: string;
  title: string;
  bullets: string[];
}

export interface PikminCavePlayItem {
  step: string;
  title: string;
  summary: string;
  bullets: string[];
}

export interface PikminCaveGuideData {
  versionNote?: string;
  rules: PikminCaveRuleItem[];
  bestPlays: PikminCavePlayItem[];
}

export interface PikminNonEventMushroom {
  category: 'elemental' | 'normal' | string;
  name: string;
  restriction: string;
  restrictionTone: 'strict' | 'flex' | string;
  colorBonus?: string;
  drops: string;
  specialNectar: string;
}

export interface PikminCustomSection {
  id: string;
  tab: 'monthly' | 'caves' | 'ranking' | 'planting' | 'hearts' | 'ratio' | string;
  badge?: string;
  title: string;
  summary?: string;
  items: string[];
}

export interface PikminHubData {
  schemaVersion?: number;
  month: string;
  gameVersion?: string;
  updatedAt: string;
  sourceNote: string;
  flowerOfMonth: PikminFlowerInfo;
  events: PikminEventInfo[];
  eventMushrooms: PikminMushroomInfo[];
  decorLayers: PikminDecorLayer[];
  monthlyBoostPikmin?: PikminMonthlyBoostItem[];
  monthlyCalendarBoosts?: PikminMonthlyCalendarEntry[];
  caveGuide?: PikminCaveGuideData | null;
  nonEventMushrooms?: PikminNonEventMushroom[];
  plantingTips?: string[];
  heartGuideTips?: string[];
  rosterSummaryNote?: string;
  customSections?: PikminCustomSection[];
  antigravityRefreshPrompt: string;
}

export interface PikminImplementationPlan {
  title: string;
  summary: string;
  targetTabs: string[];
  changesSummary: string[];
  patch: Record<string, unknown>;
}

export interface PikminGeminiDiscussResponse {
  mode: 'antigravity_agy' | 'gemini_api' | 'guided_local' | string;
  model: string;
  reply: string;
  phase: 'discuss' | 'plan_ready' | string;
  plan?: PikminImplementationPlan | null;
  conversationId?: string | null;
  warning: string | null;
}

export interface ExecutePikminPlanResponse {
  ok: boolean;
  message: string;
  updatedTabs: string[];
  data: PikminHubData;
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

export interface JiraRelatedIssue {
  key: string;
  summary: string;
  linkType: string;
}

export interface JiraSubtaskItem {
  id: string;
  title: string;
  done: boolean;
  source?: 'description' | 'jira_native' | string;
  key?: string | null;
  completedAt?: string | null;
}

export interface JiraPlanSubtask {
  title: string;
  done: boolean;
  completedAt?: string | null;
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
  relatedIssues?: JiraRelatedIssue[];
  subtasks?: JiraSubtaskItem[];
}

export interface JiraRequiredDateField {
  fieldId: string;
  name: string;
}

export interface JiraProjectCreateMeta {
  projectKey: string;
  issueTypes: string[];
  allowedPriorities: string[];
  requiredDateFields: JiraRequiredDateField[];
  defaultFinishEta: string;
}

export interface JiraPlanAction {
  kind: 'create_issue' | 'update_issue' | string;
  issueKey?: string | null;
  projectKey?: string | null;
  issueType?: string | null;
  summary?: string | null;
  description?: string | null;
  descriptionMode?: 'keep' | 'append' | 'replace' | string | null;
  priority?: string | null;
  finishEta?: string | null;
  labels?: string[];
  linkIssueKey?: string | null;
  comment?: string | null;
  transitionStatus?: string | null;
  subtasks: JiraPlanSubtask[];
  reason?: string;
}

export interface JiraImplementationPlan {
  title: string;
  summary: string;
  actions: JiraPlanAction[];
}

export interface JiraGeminiDiscussResponse {
  mode: 'antigravity_agy' | 'gemini_api' | 'guided_local' | string;
  model: string;
  reply: string;
  phase: 'discuss' | 'plan_ready' | string;
  plan?: JiraImplementationPlan | null;
  conversationId?: string | null;
  warning: string | null;
}

export interface ExecuteJiraPlanItemResult {
  kind: string;
  issueKey: string | null;
  summary: string;
  ok: boolean;
  message: string;
}

export interface ExecuteJiraPlanResponse {
  results: ExecuteJiraPlanItemResult[];
  succeededCount: number;
  failedCount: number;
  syncedToCalendar: boolean;
}

export interface CreateJiraIssueResponse {
  issue: JiraIssueSummary;
  transitionedToInProgress: boolean;
  transitionNote: string | null;
  linkedIssueKey: string | null;
  syncedToCalendar: boolean;
}

export interface BatchCreateJiraIssuesResponse {
  created: CreateJiraIssueResponse[];
  failed: Array<{ summary: string; error: string }>;
  syncedToCalendar: boolean;
}

export interface JiraWorkSyncResult {
  synced: boolean;
  date: string;
  addedCount: number;
  completedCount: number;
  updatedCount: number;
  inProgressTotal: number;
  relations: string[];
  message: string;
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

/* Google Calendar Integration Types (Antigravity Gemini + MCP Unified) */
export interface GCalCategory {
  id: string;
  summary: string;
  color: string;
  primary: boolean;
  visible: boolean;
  icsUrl: string | null;
  remoteCalendarId: string | null;
  role: 'basic' | 'routine' | 'work' | 'general' | string;
}

export interface GCalEvent {
  id: string;
  calendarId: string;
  summary: string;
  date: string;
  endDate: string | null;
  startTime: string | null;
  endTime: string | null;
  allDay: boolean;
  location: string | null;
  description: string | null;
  source: 'manual' | 'gcal_plugin' | 'ics' | string;
  htmlLink: string | null;
  remoteEventId?: string | null;
  synced?: boolean;
}

export interface GCalMonthResponse {
  month: string;
  categories: GCalCategory[];
  events: GCalEvent[];
  lastSyncedAt: string | null;
  syncedAccount: string | null;
  pendingSyncCount: number;
  antigravityPrompt: string;
}

export interface AgyQuotaBucket {
  id: string;
  name: string;
  window: '5h' | 'weekly' | string;
  description: string;
  remainingFraction: number;
  remainingPercent: number;
  resetTime: string | null;
}

export interface AgyQuotaGroup {
  name: string;
  description: string;
  buckets: AgyQuotaBucket[];
}

export interface AgyMcpServerInfo {
  name: string;
  status: string;
  raw: string;
}

export interface AgyLiveStatus {
  ok: boolean;
  signedIn: boolean;
  driver: string;
  accountEmail: string | null;
  message: string;
  quotaGroups: AgyQuotaGroup[];
  mcpServers: AgyMcpServerInfo[];
  checkedAt: string;
}

export interface McpInstallStatus {
  installed: boolean;
  configPath: string;
  serverName: string;
  command: string | null;
  agyCliPath?: string | null;
  oneClickReady?: boolean;
  bridgeVersion?: number;
  binaryMtimeSecs?: number | null;
  bridgeConnected?: boolean;
  mcpServers?: AgyMcpServerInfo[];
}

export interface McpSyncRunResult {
  ok: boolean;
  target: string;
  driver: string;
  message: string;
  outputPreview?: string | null;
  conversationId?: string | null;
  syncedAt: string;
}

/* Batch Delete Types (brain & conversations) */
export interface StaticBatchDeleteResponse {
  ok: boolean;
  deleted: string[];
  failed: Array<{ path: string; error: string }>;
  deletedCount: number;
  failedCount: number;
}

/* Gemini Token Quota / Surplus Types */
export interface TokenQuotaConfig {
  fiveHourTokenLimit: number;
  dailyTokenLimit: number;
  monthlyTokenLimit: number;
  contextWindowLimit: number;
  refreshIntervalSec: number;
  calibratedRemainingPercent?: number | null;
  calibratedAt?: string | null;
  calibratedResetAt?: string | null;
}

export interface TokenUsageBucket {
  inputTokens: number;
  outputTokens: number;
  cacheReadTokens: number;
  totalTokens: number;
  billedTokens: number;
  requestCount: number;
}

export interface ModelTokenSummary {
  model: string;
  inputTokens: number;
  outputTokens: number;
  cacheReadTokens: number;
  totalTokens: number;
  requestCount: number;
}

export interface GeminiTokenQuotaResponse {
  updatedAt: string;
  refreshIntervalSec: number;
  nextFiveHourResetAt: string;
  fiveHourWindowActive: boolean;
  nextDailyResetAt: string;
  nextMonthlyResetAt: string;
  scannedSessions: number;
  config: TokenQuotaConfig;
  fiveHour: TokenUsageBucket;
  today: TokenUsageBucket;
  month: TokenUsageBucket;
  allTime: TokenUsageBucket;
  fiveHourRemainingTokens: number;
  fiveHourRemainingPercent: number;
  dailyRemainingTokens: number;
  dailyRemainingPercent: number;
  monthlyRemainingTokens: number;
  monthlyRemainingPercent: number;
  cacheHitRatePercent: number;
  status: 'healthy' | 'warning' | 'critical' | string;
  byModel: ModelTokenSummary[];
  source?: 'antigravity_live' | 'local_estimate' | string;
  liveGroups?: AgyQuotaGroup[];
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

/* Calendar Interval Progress Report & Google Slides Integration */
export interface CalendarReportSubtaskItem {
  title: string;
  completedAt: string;
}

export interface CalendarReportTaskSummary {
  key: string;
  title: string;
  status: string;
  done: boolean;
  completionPercent: number;
  subtaskDone: number;
  subtaskTotal: number;
  completedSubtasksInRange: CalendarReportSubtaskItem[];
  relations?: string[];
  firstDate: string;
  lastDate: string;
  activeDays: number;
  completedDate: string | null;
  jiraUrl: string | null;
}

export interface CalendarReportDayEntry {
  date: string;
  routineCompleted: number;
  routineTotal: number;
  routineItems: string[];
  workDone: number;
  workTotal: number;
  workItems: string[];
  note: string;
}

export interface CalendarIntervalReportResponse {
  startDate: string;
  endDate: string;
  totalDays: number;
  recordedDays: number;
  routineCompletedTotal: number;
  routineTotalSum: number;
  completedTasks: CalendarReportTaskSummary[];
  inProgressTasks: CalendarReportTaskSummary[];
  dailyLogs: CalendarReportDayEntry[];
  copyText: string;
  copyHtml: string;
  markdown: string;
  html: string;
}

export interface SlidesReportHistoryItem {
  presentationId: string;
  url: string;
  title: string;
  mode: 'create_from_template' | 'update_existing' | string;
  startDate: string;
  endDate: string;
  updatedAt: string;
}

export interface SlidesReportConfig {
  templateUrl: string;
  templateId: string | null;
  targetFolderName: string | null;
  recentPresentations: SlidesReportHistoryItem[];
}

export interface GoogleSlidesReportResult {
  ok: boolean;
  mode: string;
  presentationId: string | null;
  presentationUrl: string | null;
  title: string;
  message: string;
  outputPreview?: string | null;
  driver: string;
}

/* Self-Hosted Corporate GitLab Management */
export interface GitLabConfigPublic {
  configured: boolean;
  baseUrl: string;
  hasToken: boolean;
  maskedToken: string | null;
  ignoreTlsErrors: boolean;
  defaultGroup: string;
}

export interface GitLabConnectionTestResult {
  ok: boolean;
  username: string | null;
  name: string | null;
  email: string | null;
  message: string;
}

export interface GitLabProjectSummary {
  id: number;
  name: string;
  pathWithNamespace: string;
  description: string;
  defaultBranch: string;
  webUrl: string;
  lastActivityAt: string;
  visibility: string;
  openIssuesCount: number;
}

export interface GitLabMergeRequestSummary {
  id: number;
  iid: number;
  projectId: number;
  projectName: string;
  title: string;
  state: string;
  draft: boolean;
  sourceBranch: string;
  targetBranch: string;
  authorName: string;
  webUrl: string;
  updatedAt: string;
  pipelineStatus: string | null;
  hasConflicts: boolean;
  labels: string[];
}

export interface GitLabPipelineSummary {
  id: number;
  iid: number | null;
  projectId: number;
  status: string;
  refName: string;
  sha: string;
  webUrl: string;
  updatedAt: string;
  source: string;
}

export interface GitLabIssueSummary {
  id: number;
  iid: number;
  projectId: number;
  projectName: string;
  title: string;
  state: string;
  authorName: string;
  webUrl: string;
  updatedAt: string;
  labels: string[];
}

export interface GitLabTodoItem {
  id: number;
  actionName: string;
  targetType: string;
  targetTitle: string;
  targetUrl: string;
  projectName: string;
  authorName: string;
  body: string;
  state: string;
  createdAt: string;
}

export interface GitLabEventItem {
  id: number;
  actionName: string;
  targetType: string;
  targetTitle: string;
  authorName: string;
  projectId: number | null;
  pushRef: string | null;
  pushCommitTitle: string | null;
  pushCommitCount: number | null;
  createdAt: string;
}

export interface GitLabGroupSummary {
  id: number;
  name: string;
  fullPath: string;
  description: string;
  webUrl: string;
  visibility: string;
}

export interface GitLabTreeEntry {
  id: string;
  name: string;
  entryType: 'tree' | 'blob' | string;
  path: string;
  mode: string;
}

export interface GitLabBlobContent {
  path: string;
  refName: string;
  content: string;
  truncated: boolean;
}

export interface GitLabBranchSummary {
  name: string;
  default: boolean;
  protected: boolean;
  merged: boolean;
  commitShortId: string;
  commitTitle: string;
  commitAuthor: string;
  committedDate: string;
  webUrl: string;
}

export interface GitLabCommitSummary {
  id: string;
  shortId: string;
  title: string;
  authorName: string;
  authoredDate: string;
  webUrl: string;
}

export interface GitLabJobSummary {
  id: number;
  name: string;
  stage: string;
  status: string;
  duration: number | null;
  webUrl: string;
  runnerDescription: string | null;
}

export interface GitLabMrChange {
  oldPath: string;
  newPath: string;
  newFile: boolean;
  deletedFile: boolean;
  renamedFile: boolean;
  diff: string;
}

export interface GitLabNoteItem {
  id: number;
  body: string;
  authorName: string;
  authorUsername: string;
  system: boolean;
  createdAt: string;
}

export interface GitLabMrDetail {
  summary: GitLabMergeRequestSummary;
  description: string;
  mergeStatus: string;
  changesCount: string;
  changes: GitLabMrChange[];
  notes: GitLabNoteItem[];
}

export interface GitLabSnippetSummary {
  id: number;
  title: string;
  fileName: string;
  description: string;
  visibility: string;
  authorName: string;
  webUrl: string;
  rawUrl: string;
  updatedAt: string;
}

export interface GitLabDashboardSummary {
  openMrsCount: number;
  pendingTodosCount: number;
  openIssuesCount: number;
  projectsCount: number;
  groupsCount: number;
  recentMrs: GitLabMergeRequestSummary[];
  todos: GitLabTodoItem[];
  events: GitLabEventItem[];
  groups: GitLabGroupSummary[];
}

/* Standalone Native Google OAuth 2.0 & Built-in Official Scopes */
export interface GoogleScopeDescriptor {
  uri: string;
  label: string;
  feature: 'auth' | 'drive' | 'calendar' | 'slides' | string;
  description: string;
  required: boolean;
  requested: boolean;
  granted: boolean;
}

export interface GoogleCapabilities {
  drive: boolean;
  calendar: boolean;
  slides: boolean;
  gemini: boolean;
}

export interface GoogleApiProbeStatus {
  status: 'enabled' | 'disabled' | 'no_scope' | 'signed_out' | 'unknown' | string;
  apiName: string;
  serviceId: string;
  activationUrl?: string | null;
  message?: string | null;
  checkedAt?: string | null;
}

export interface GoogleApiHealthMap {
  drive: GoogleApiProbeStatus;
  calendar: GoogleApiProbeStatus;
  slides: GoogleApiProbeStatus;
  gemini: GoogleApiProbeStatus;
}

export interface WorkspaceModulesState {
  enabledModules: string[];
  syncedFromDrive: boolean;
}

export interface GeminiModelOption {
  id: string;
  displayName: string;
  tier: 'pro' | 'flash' | 'lite' | string;
  available: boolean;
  unavailableReason?: string | null;
}

export interface GeminiModelsListResponse {
  hasApiKey: boolean;
  defaultModel: string;
  models: GeminiModelOption[];
  warning?: string | null;
}

export interface CodeFlowStep {
  stepNumber: number;
  id: string;
  title: string;
  kind: 'entry' | 'struct' | 'function' | 'branch' | 'io' | 'export' | string;
  summary: string;
  startLine: number;
  endLine: number;
  calls: string[];
}

export interface CodeFlowAnalyzeResponse {
  path: string;
  language: string;
  totalLines: number;
  mode: 'local_static' | 'gemini_deep' | string;
  modelUsed?: string | null;
  warning?: string | null;
  summary: string;
  steps: CodeFlowStep[];
}

export interface GoogleAuthStatusPublic {
  signedIn: boolean;
  configured: boolean;
  configuredByEnv?: boolean;
  clientId: string;
  hasClientSecret: boolean;
  maskedClientSecret: string | null;
  hasGeminiApiKey?: boolean;
  maskedGeminiApiKey?: string | null;
  geminiModel?: string;
  projectId?: string | null;
  redirectUri: string;
  email: string | null;
  name: string | null;
  picture: string | null;
  requestedScopes: string[];
  grantedScopes: string[];
  scopeCatalog: GoogleScopeDescriptor[];
  capabilities: GoogleCapabilities;
  apiHealth?: GoogleApiHealthMap;
  updatedAt: string | null;
}

export interface GoogleDriveSyncProgress {
  running: boolean;
  operation: 'sync' | 'restore' | 'pull_inbox' | 'idle' | string;
  percent: number;
  stage: string;
  currentItem: string;
  completedCount: number;
  totalCount: number;
  startedAt: string | null;
  finishedAt: string | null;
  elapsedSecs: number;
  message: string | null;
  error: string | null;
}

/* Extensible Unified Wiki-Doc Hub (GitLab Provider + Future Jira Provider) */
export interface GitLabWikiSelectedProject {
  id: number;
  name: string;
  pathWithNamespace: string;
  description: string;
  defaultBranch: string;
  webUrl: string;
}

export interface GitLabWikiProjectDocSummary {
  id: number;
  name: string;
  pathWithNamespace: string;
  slug: string;
  fileRelPath: string;
  techStack: string[];
  openMrCount: number;
  updatedAt: string;
}

export interface WikiBuildProgress {
  domain: string;
  running: boolean;
  percent: number;
  stage: string;
  currentItem: string;
  completedCount: number;
  totalCount: number;
  startedAt: string | null;
  finishedAt: string | null;
  elapsedSecs: number;
  message: string | null;
  error: string | null;
}

export interface GitLabWikiStatusResponse {
  selectedProjects: GitLabWikiSelectedProject[];
  generatedDocs: GitLabWikiProjectDocSummary[];
  lastUpdatedAt: string | null;
  indexMarkdown: string;
  progress: WikiBuildProgress;
}

/* Dynamic Sandbox Custom Tabs ("＋" Gemini Builder) */
export interface CustomTabManifest {
  id: string;
  title: string;
  icon: string;
  description: string;
  backupToGdrive?: boolean;
  createdAt: string;
  updatedAt: string;
}

export interface CustomTabDetail {
  manifest: CustomTabManifest;
  html: string;
  data: unknown;
}

export interface CustomTabPlan {
  id?: string | null;
  title: string;
  icon: string;
  description: string;
  layout: string;
  dataFields: string[];
  features: string[];
  apiEndpoints: string[];
  previewHtml: string;
  backupToGdrive?: boolean;
}

export interface CustomTabGeminiDiscussResponse {
  mode: string;
  model: string;
  reply: string;
  phase: 'discuss' | 'plan_ready' | string;
  plan?: CustomTabPlan | null;
  conversationId?: string | null;
  warning?: string | null;
}

export interface ExecuteCustomTabPlanResponse {
  ok: boolean;
  tab: CustomTabDetail;
  mode: string;
  message: string;
}

export interface WikiTemplatesResponse {
  wikiFolderName: string;
  wikiFolderId: string | null;
  lastWikiSyncedAt: string | null;
  gemInstructions: string;
  mobileShortcutText: string;
  remoteSkillMd: string;
}

export interface RemoteNodeEvent {
  timestamp: string;
  eventType: string;
  message: string;
  tool: string | null;
}

export interface RemoteNodeView {
  nodeId: string;
  hostName: string;
  status: 'running' | 'idle' | 'done' | 'error' | 'stale' | 'offline' | string;
  health: 'online' | 'stale' | 'offline' | string;
  currentTask: string;
  lastTool: string | null;
  lastHeartbeatAt: string;
  secondsSinceHeartbeat: number;
  recentEvents: RemoteNodeEvent[];
}

export interface RemoteAgentScriptResponse {
  token: string;
  maskedToken: string;
  hubUrl: string;
  installCommand: string;
  agentScript: string;
}

export interface VaultCustomSecret {
  id: string;
  label: string;
  username: string;
  secret: string;
  url: string;
  note: string;
  updatedAt: string;
}

export interface VaultServiceSummary {
  hasGoogleOauth: boolean;
  hasJira: boolean;
  hasGitlab: boolean;
  hasGeminiKey: boolean;
  remoteHostCount: number;
  hasLiveToken: boolean;
}

export interface VaultStatusPublic {
  initialized: boolean;
  unlocked: boolean;
  vaultFilePath: string;
  updatedAt: string | null;
  serviceSummary: VaultServiceSummary | null;
  customSecretsCount: number;
  customSecrets: VaultCustomSecret[];
}
