export type Classification = "familiar" | "new" | "anomalous" | "suspicious" | "verified";
export type Scope = "loopback" | "lan" | "internet" | "unspecified";
export type Activity = "active" | "listening" | "bound";

export interface Settings {
  notificationsEnabled: boolean;
  ruleNewExecutable: boolean;
  ruleNewDestination: boolean;
  ruleNewListener: boolean;
  ruleNewAncestry: boolean;
  ruleUnsignedNetwork: boolean;
  notificationMaxPerMinute: number;
  connectionRetentionHours: number;
  eventRetentionDays: number;
  maxConnectionRows: number;
  refreshMs: number;
}

export interface ViewState {
  generatedAt: number;
  generatedAtText: string;
  paused: boolean;
  baselineInitialized: boolean;
  baselineSeededAt: number | null;
  baselineSeededAtText: string | null;
  status: StatusView;
  metrics: MetricsView;
  host: HostView;
  totals: TotalsView;
  regions: RegionView[];
  groups: GroupView[];
  processes: ProcessCardView[];
  notifications: NotificationView[];
  events: EventView[];
  snapshots: SnapshotSummaryView[];
  settings: Settings;
}

export interface StatusView {
  collector: string;
  elevated: boolean;
  errors: string[];
  duplicates: number;
  lastTickAt: number;
  lastTickText: string;
  startedAt: number;
  startedAtText: string;
  refreshMs: number;
  source: string;
  databasePath: string;
  limitations: string[];
  pidOnlyIdentities: number;
  enrichmentPending: number;
  enrichmentCompleted: number;
  suppressedNotifications: number;
}

export interface MetricsView {
  collectionDurationMs: number;
  tickDurationMs: number;
  selfCpuPercent: number;
  sampleWindowMs: number;
  selfMemoryBytes: number;
  selfProcessCount: number;
  dbBytes: number;
  processRows: number;
  connectionRows: number;
  unacknowledgedNotifications: number;
  groupCount: number;
  connectionCount: number;
  activeConnections: number;
  listeningConnections: number;
}

export interface InterfaceInfo {
  name: string;
  description: string;
  mac: string;
  ipv4: string[];
  gateways: string[];
}

export interface HostView {
  hostname: string;
  domain: string;
  platform: string;
  dnsServers: string[];
  interfaces: InterfaceInfo[];
  networkAvailable: boolean;
}

export interface TotalsView {
  processes: number;
  applications: number;
  connections: number;
  internet: number;
  lan: number;
  loopback: number;
  listening: number;
  unacknowledged: number;
}

export interface RegionView {
  key: string;
  name: string;
  status: "active" | "partial" | "planned" | string;
  count: number;
  headline: string;
  detail: string;
  accent: string;
}

export interface GroupView {
  key: string;
  name: string;
  exe: string | null;
  processCount: number;
  connectionCount: number;
  internet: number;
  lan: number;
  loopback: number;
  listening: number;
  newDestinations: number;
  classification: Classification;
  autoClassification: Classification;
  manual: boolean;
  approved: boolean;
  signature: string | null;
  sha256: string | null;
  signatureError: string | null;
  enrichmentPending: boolean;
  pids: number[];
  users: string[];
  firstSeen: number;
  firstSeenText: string;
  cpuPercent: number;
  workingSet: number;
  elevated: boolean | null;
  cmdline: string | null;
  topRemotes: string[];
}

export interface ConnectionView {
  key: string;
  protocol: string;
  state: string;
  local: string;
  remote: string | null;
  localAddress: string;
  localPort: number;
  remoteAddress: string | null;
  remotePort: number | null;
  scope: Scope;
  activity: Activity;
  pid: number;
  owner: string;
  processKey: string | null;
  groupKey: string;
  classification: Classification;
  destinationNew: boolean;
  destinationFirstSeen: number | null;
  destinationFirstSeenText: string | null;
  firstSeen: number;
  firstSeenText: string;
  attribution: string;
}

export interface ProcessView {
  key: string;
  pid: number;
  parentPid: number;
  parentName: string | null;
  parentExe: string | null;
  parentAlive: boolean;
  name: string;
  exe: string | null;
  cmdline: string | null;
  user: string | null;
  created: string | null;
  elevated: boolean | null;
  cpuPercent: number;
  workingSet: number;
  connectionCount: number;
  signature: string | null;
  sha256: string | null;
  signatureError: string | null;
  enrichmentPending: boolean;
  identityQuality: string;
  groupKey: string;
  groupName: string | null;
  classification: Classification;
  autoClassification: Classification;
  manual: boolean;
  alive: boolean;
  lastSeenText: string | null;
}

export interface ProcessCardView {
  key: string;
  pid: number;
  name: string;
  groupKey: string;
  groupName: string | null;
  exe: string | null;
  user: string | null;
  elevated: boolean | null;
  connectionCount: number;
  cpuPercent: number;
  workingSet: number;
  classification: Classification;
  autoClassification: Classification;
  manual: boolean;
  signature: string | null;
  signatureError: string | null;
  enrichmentPending: boolean;
  identityQuality: string;
  alive: boolean;
  lastSeenText: string | null;
}

export interface ProcessDetail {
  process: ProcessView;
  group: GroupView | null;
  connections: ConnectionView[];
  alive: boolean;
  lastSeenText: string | null;
  note: string;
}

export interface NotificationView {
  id: number;
  ts: number;
  timeText: string;
  rule: string;
  classification: Classification;
  title: string;
  subject: string;
  detail: string;
  evidence: string;
  acknowledged: boolean;
}

export interface EventView {
  id: number;
  ts: number;
  timeText: string;
  kind: string;
  subject: string;
  detail: string;
  classification: string;
}

export interface SnapshotSummaryView {
  id: number;
  name: string;
  ts: number;
  timeText: string;
  itemCount: number;
}

export interface SnapshotItemView {
  kind: string;
  key: string;
  label: string;
  detail: string;
}

export interface SnapshotChange {
  kind: string;
  label: string;
  before: string;
  after: string;
}

export interface SnapshotCompare {
  snapshot: SnapshotSummaryView;
  added: SnapshotItemView[];
  removed: SnapshotItemView[];
  changed: SnapshotChange[];
  unchanged: number;
}

export interface GroupDetail {
  group: GroupView | null;
  processes: ProcessView[];
  connections: ConnectionView[];
  note: string;
}

export interface DestinationDetail {
  address: string;
  classification: Classification;
  autoClassification: Classification;
  manual: boolean;
  approved: boolean;
  origin: string;
  firstSeen: number | null;
  firstSeenText: string | null;
  connections: ConnectionView[];
  processes: ProcessView[];
  notifications: NotificationView[];
}

export interface Api {
  getView(): Promise<ViewState>;
  getGroup(groupKey: string): Promise<GroupDetail | null>;
  getProcess(processKey: string): Promise<ProcessDetail | null>;
  getDestination(address: string): Promise<DestinationDetail | null>;
  createSnapshot(name: string): Promise<number>;
  compareSnapshot(id: number): Promise<SnapshotCompare>;
  acknowledgeNotifications(): Promise<void>;
  classify(kind: string, key: string, classification: Classification): Promise<void>;
  clearClassification(kind: string, key: string): Promise<void>;
  approveEntity(kind: string, key: string): Promise<void>;
  setSettings(settings: Settings): Promise<void>;
  setPaused(paused: boolean): Promise<void>;
  appInfo?(): Promise<{ version: string; database: string; dataDir: string }>;
}
