// Explicitly labelled synthetic dataset used only when the UI runs in a plain
// browser without the Tauri backend. The banner stays visible for the whole
// session. Never treat these values as telemetry.
import type {
  Api,
  Classification,
  ConnectionView,
  DestinationDetail,
  GroupDetail,
  GroupView,
  ProcessCardView,
  ProcessDetail,
  ProcessView,
  Settings,
  SnapshotCompare,
  SnapshotItemView,
  SnapshotSummaryView,
  ViewState,
  NotificationView,
  EventView,
} from "./types";

type RemoteSpec = [address: string, port: number, count: number, scope: "internet" | "lan" | "loopback"];

interface AppSpec {
  key: string;
  name: string;
  exe: string;
  pids: number[];
  processCount: number;
  users: string[];
  classification: Classification;
  signature: string;
  cpu: number;
  memory: number;
  remotes: RemoteSpec[];
  listeners: number;
  cmdline: string;
  newDestinations?: number;
}

const APPS: AppSpec[] = [
  {
    key: "c:\\program files\\demo\\browser.exe",
    name: "browser.exe",
    exe: "C:\\Program Files\\Demo\\browser.exe",
    pids: [4312, 4388, 4404],
    processCount: 8,
    users: ["DEMO\\operator"],
    classification: "familiar",
    signature: "Valid",
    cpu: 4.8,
    memory: 612 * 1024 * 1024,
    remotes: [
      ["203.0.113.24", 443, 6, "internet"],
      ["203.0.113.81", 443, 3, "internet"],
      ["198.51.100.12", 443, 2, "internet"],
      ["192.0.2.44", 53, 1, "internet"],
      ["10.0.0.10", 445, 1, "lan"],
      ["127.0.0.1", 9222, 2, "loopback"],
    ],
    listeners: 1,
    cmdline: '"C:\\Program Files\\Demo\\browser.exe" --profile=default',
  },
  {
    key: "c:\\windows\\system32\\svchost.exe",
    name: "svchost.exe",
    exe: "C:\\Windows\\System32\\svchost.exe",
    pids: [1092, 1240, 1892, 2204],
    processCount: 62,
    users: ["NT AUTHORITY\\SYSTEM", "NT AUTHORITY\\LOCAL SERVICE", "NT AUTHORITY\\NETWORK SERVICE"],
    classification: "familiar",
    signature: "Valid",
    cpu: 0.9,
    memory: 148 * 1024 * 1024,
    remotes: [
      ["203.0.113.7", 123, 2, "internet"],
      ["10.0.0.1", 53, 2, "lan"],
      ["127.0.0.1", 135, 1, "loopback"],
    ],
    listeners: 7,
    cmdline: "C:\\Windows\\System32\\svchost.exe -k netsvcs -p",
  },
  {
    key: "c:\\users\\demo\\appdata\\local\\temp\\game-launcher.exe",
    name: "game-launcher.exe",
    exe: "C:\\Users\\demo\\AppData\\Local\\Temp\\game-launcher.exe",
    pids: [7720],
    processCount: 1,
    users: ["DEMO\\operator"],
    classification: "new",
    signature: "Unsigned",
    cpu: 12.4,
    memory: 88 * 1024 * 1024,
    remotes: [
      ["192.0.2.155", 80, 3, "internet"],
      ["192.0.2.156", 443, 1, "internet"],
    ],
    listeners: 2,
    cmdline: '"C:\\Users\\demo\\AppData\\Local\\Temp\\game-launcher.exe" --update',
    newDestinations: 2,
  },
  {
    key: "c:\\program files\\demo\\chat.exe",
    name: "chat.exe",
    exe: "C:\\Program Files\\Demo\\chat.exe",
    pids: [3180, 3196],
    processCount: 4,
    users: ["DEMO\\operator"],
    classification: "familiar",
    signature: "Valid",
    cpu: 1.1,
    memory: 210 * 1024 * 1024,
    remotes: [
      ["198.51.100.77", 443, 4, "internet"],
      ["10.0.0.22", 3478, 2, "lan"],
    ],
    listeners: 0,
    cmdline: '"C:\\Program Files\\Demo\\chat.exe" /background',
  },
  {
    key: "c:\\windows\\explorer.exe",
    name: "explorer.exe",
    exe: "C:\\Windows\\explorer.exe",
    pids: [5540],
    processCount: 1,
    users: ["DEMO\\operator"],
    classification: "familiar",
    signature: "Valid",
    cpu: 0.4,
    memory: 96 * 1024 * 1024,
    remotes: [["10.0.0.18", 445, 2, "lan"]],
    listeners: 0,
    cmdline: "C:\\Windows\\explorer.exe",
  },
  {
    key: "c:\\program files\\demo\\sync-service.exe",
    name: "sync-service.exe",
    exe: "C:\\Program Files\\Demo\\sync-service.exe",
    pids: [2884],
    processCount: 1,
    users: ["NT AUTHORITY\\SYSTEM"],
    classification: "familiar",
    signature: "Expired",
    cpu: 0.2,
    memory: 54 * 1024 * 1024,
    remotes: [["203.0.113.140", 443, 2, "internet"]],
    listeners: 0,
    cmdline: '"C:\\Program Files\\Demo\\sync-service.exe" /service',
  },
  {
    key: "c:\\windows\\system32\\notepad.exe",
    name: "notepad.exe",
    exe: "C:\\Windows\\System32\\notepad.exe",
    pids: [6612],
    processCount: 1,
    users: ["DEMO\\operator"],
    classification: "familiar",
    signature: "Valid",
    cpu: 0,
    memory: 18 * 1024 * 1024,
    remotes: [],
    listeners: 0,
    cmdline: "C:\\Windows\\System32\\notepad.exe C:\\Users\\demo\\notes.txt",
  },
  {
    key: "__unattributed__",
    name: "Unattributed endpoints",
    exe: "",
    pids: [],
    processCount: 0,
    users: [],
    classification: "familiar",
    signature: "",
    cpu: 0,
    memory: 0,
    remotes: [
      ["203.0.113.90", 443, 2, "internet"],
      ["198.51.100.30", 443, 1, "internet"],
    ],
    listeners: 0,
    cmdline: "",
  },
];

const now = Date.now();
const groups: GroupView[] = [];
const detailProcesses = new Map<string, ProcessView[]>();
const detailConnections = new Map<string, ConnectionView[]>();
let notificationId = 1;
let eventId = 1;
let snapshotId = 1;

const notifications: NotificationView[] = [];
const events: EventView[] = [];
const snapshots: SnapshotSummaryView[] = [];
const observedProcesses = new Map<string, ProcessView>();

function pushEvent(kind: string, subject: string, detail: string, classification: string) {
  events.unshift({
    id: eventId++,
    ts: Date.now(),
    timeText: new Date().toISOString(),
    kind,
    subject,
    detail,
    classification,
  });
}

APPS.forEach((app, appIndex) => {
  const unattributed = app.key === "__unattributed__";
  const pids = app.pids.length ? app.pids : [0];
  const processes: ProcessView[] = unattributed ? [] : pids.map((pid, index) => ({
    key: `${pid}:demo${index}`,
    pid,
    parentPid: index === 0 ? 4 : pids[0],
    parentName: index === 0 ? "explorer.exe" : app.name,
    parentExe: index === 0 ? "C:\\Windows\\explorer.exe" : app.exe,
    parentAlive: index === 0 ? true : pids.length > 0,
    name: app.name,
    exe: app.exe || null,
    cmdline: app.cmdline || null,
    user: app.users[index % app.users.length] ?? null,
    created: new Date(now - (appIndex + 1) * 86_400_000).toISOString(),
    elevated: app.users.some((user) => user.includes("SYSTEM")) ? true : false,
    cpuPercent: app.cpu / Math.max(1, app.processCount),
    workingSet: Math.round(app.memory / Math.max(1, pids.length)),
    connectionCount: 0,
    signature: app.signature || null,
    sha256: app.signature
      ? "d2c4f0a1b3e5" .padEnd(64, appIndex.toString(16))
      : null,
    signatureError: null,
    enrichmentPending: false,
    identityQuality: "pid+creation-time",
    groupKey: app.key,
    groupName: app.name,
    classification: app.classification,
    autoClassification: app.classification,
    manual: false,
    alive: true,
    lastSeenText: null,
  }));
  const connections: ConnectionView[] = [];
  let localPort = 50120 + appIndex * 40;
  for (const [address, port, count, scope] of app.remotes) {
    for (let index = 0; index < count; index += 1) {
      const connection: ConnectionView = {
        key: `${app.key}:${address}:${port}:${index}`,
        protocol: "TCP",
        state: scope === "loopback" ? "ESTABLISHED" : "ESTABLISHED",
        local: `192.0.2.10:${localPort}`,
        remote: `${address}:${port}`,
        localAddress: "192.0.2.10",
        localPort,
        remoteAddress: address,
        remotePort: port,
        scope,
        activity: "active",
        pid: pids[index % pids.length],
        owner: app.name,
        processKey: processes[index % processes.length]?.key ?? null,
        groupKey: app.key,
        classification: app.classification,
        destinationNew: Boolean(app.newDestinations),
        destinationFirstSeen: Date.now() - 3_600_000,
        destinationFirstSeenText: new Date(Date.now() - 3_600_000).toISOString(),
        firstSeen: Date.now() - (index + 1) * 60_000,
        firstSeenText: new Date(Date.now() - (index + 1) * 60_000).toISOString(),
        attribution: "pid+creation-time",
      };
      connections.push(connection);
      localPort += 1;
    }
  }
  for (let index = 0; index < app.listeners; index += 1) {
    connections.push({
      key: `${app.key}:listen:${index}`,
      protocol: "TCP",
      state: "LISTEN",
      local: `0.0.0.0:${4450 + appIndex * 10 + index}`,
      remote: null,
      localAddress: "0.0.0.0",
      localPort: 4450 + appIndex * 10 + index,
      remoteAddress: null,
      remotePort: null,
      scope: "unspecified",
      activity: "listening",
      pid: pids[0],
      owner: app.name,
      processKey: processes[0]?.key ?? null,
      groupKey: app.key,
      classification: app.classification,
      destinationNew: false,
      destinationFirstSeen: null,
      destinationFirstSeenText: null,
      firstSeen: Date.now() - 7_200_000,
      firstSeenText: new Date(Date.now() - 7_200_000).toISOString(),
      attribution: "pid+creation-time",
    });
  }
  processes.forEach((process) => {
    process.connectionCount = connections.filter((value) => value.processKey === process.key).length;
  });
  detailProcesses.set(app.key, processes);
  detailConnections.set(app.key, connections);
  const internet = app.remotes.filter((value) => value[3] === "internet").reduce((sum, value) => sum + value[2], 0);
  const lan = app.remotes.filter((value) => value[3] === "lan").reduce((sum, value) => sum + value[2], 0);
  const loopback = app.remotes.filter((value) => value[3] === "loopback").reduce((sum, value) => sum + value[2], 0);
  groups.push({
    key: app.key,
    name: app.name,
    exe: app.exe || null,
    processCount: app.processCount,
    connectionCount: connections.length,
    internet,
    lan,
    loopback,
    listening: app.listeners,
    newDestinations: app.newDestinations ?? 0,
    classification: app.classification,
    autoClassification: app.classification,
    manual: false,
    approved: app.classification === "familiar",
    signature: app.signature || null,
    sha256: processes[0]?.sha256 ?? null,
    signatureError: null,
    enrichmentPending: false,
    pids: app.pids,
    users: app.users,
    firstSeen: now - (appIndex + 1) * 2 * 86_400_000,
    firstSeenText: new Date(now - (appIndex + 1) * 2 * 86_400_000).toISOString(),
    cpuPercent: app.cpu,
    workingSet: app.memory,
    elevated: app.users.some((user) => user.includes("SYSTEM")),
    cmdline: app.cmdline || null,
    topRemotes: app.remotes.slice(0, 3).map(([address, port, count]) => `${address}:${port} ×${count}`),
  });
  if (app.newDestinations) {
    notifications.push({
      id: notificationId++,
      ts: Date.now() - 120_000,
      timeText: new Date(Date.now() - 120_000).toISOString(),
      rule: "new_destination",
      classification: "new",
      title: "New external destination",
      subject: "192.0.2.155",
      detail: `${app.name} → 192.0.2.155:80 (TCP) is a destination not present in the baseline.`,
      evidence: JSON.stringify({ demo: true, remote: "192.0.2.155:80", process: app.name, pid: pids[0] }, null, 2),
      acknowledged: false,
    });
    notifications.push({
      id: notificationId++,
      ts: Date.now() - 150_000,
      timeText: new Date(Date.now() - 150_000).toISOString(),
      rule: "new_executable",
      classification: "new",
      title: "New executable observed",
      subject: app.exe,
      detail: `${app.name} (PID ${pids[0]}) was not present in the baseline.`,
      evidence: JSON.stringify({ demo: true, path: app.exe, signature: app.signature }, null, 2),
      acknowledged: false,
    });
  }
});

const observedKey = "9999:demoexited";
observedProcesses.set(observedKey, {
  key: observedKey,
  pid: 9999,
  parentPid: 4,
  parentName: "explorer.exe",
  parentExe: "C:\\Windows\\explorer.exe",
  parentAlive: true,
  name: "exited-demo.exe",
  exe: "C:\\Users\\demo\\AppData\\Local\\Temp\\exited-demo.exe",
  cmdline: '"C:\\Users\\demo\\AppData\\Local\\Temp\\exited-demo.exe" --once',
  user: "DEMO\\operator",
  created: new Date(now - 7_200_000).toISOString(),
  elevated: false,
  cpuPercent: 0,
  workingSet: 0,
  connectionCount: 0,
  signature: "Unsigned",
  sha256: null,
  signatureError: null,
  enrichmentPending: false,
  identityQuality: "pid+creation-time",
  groupKey: "c:\\users\\demo\\appdata\\local\\temp\\exited-demo.exe",
  groupName: "exited-demo.exe",
  classification: "new",
  autoClassification: "new",
  manual: false,
  alive: false,
  lastSeenText: new Date(now - 300_000).toISOString(),
});

const processCards: ProcessCardView[] = [
  ...[...detailProcesses.values()].flat().map(cardFromProcess),
  ...[...observedProcesses.values()].map(cardFromProcess),
];

function cardFromProcess(process: ProcessView): ProcessCardView {
  return {
    key: process.key,
    pid: process.pid,
    name: process.name,
    groupKey: process.groupKey,
    groupName: process.groupName,
    exe: process.exe,
    user: process.user,
    elevated: process.elevated,
    connectionCount: process.connectionCount,
    cpuPercent: process.cpuPercent,
    workingSet: process.workingSet,
    classification: process.classification,
    autoClassification: process.autoClassification,
    manual: process.manual,
    signature: process.signature,
    signatureError: process.signatureError,
    enrichmentPending: process.enrichmentPending,
    identityQuality: process.identityQuality,
    alive: process.alive,
    lastSeenText: process.lastSeenText,
  };
}

notifications.push({
  id: notificationId++,
  ts: Date.now() - 900_000,
  timeText: new Date(Date.now() - 900_000).toISOString(),
  rule: "new_listener",
  classification: "new",
  title: "New TCP listener",
  subject: "0.0.0.0:4470 game-launcher.exe",
  detail: "game-launcher.exe is listening on 0.0.0.0:4470 and was not in the baseline.",
  evidence: JSON.stringify({ demo: true, protocol: "TCP", port: 4470, process: "game-launcher.exe" }, null, 2),
  acknowledged: false,
});

pushEvent("notification", "192.0.2.155", "New external destination observed", "new");
pushEvent("baseline", "baseline:initial-inventory", "Initial baseline established: 7 executables, 9 destinations, 8 listeners.", "familiar");
pushEvent("notification", "game-launcher.exe", "Unsigned process with network activity", "anomalous");

snapshots.push({
  id: snapshotId++,
  name: "Demo: before launcher",
  ts: Date.now() - 3_600_000,
  timeText: new Date(Date.now() - 3_600_000).toISOString(),
  itemCount: 24,
});

const settings: Settings = {
  notificationsEnabled: true,
  ruleNewExecutable: true,
  ruleNewDestination: true,
  ruleNewListener: true,
  ruleNewAncestry: false,
  ruleUnsignedNetwork: true,
  notificationMaxPerMinute: 40,
  connectionRetentionHours: 168,
  eventRetentionDays: 30,
  maxConnectionRows: 200_000,
  refreshMs: 1500,
};

const state: ViewState = {
  generatedAt: now,
  generatedAtText: new Date(now).toISOString(),
  paused: false,
  baselineInitialized: true,
  baselineSeededAt: now - 86_400_000,
  baselineSeededAtText: new Date(now - 86_400_000).toISOString(),
  status: {
    collector: "demo",
    elevated: false,
    errors: [],
    duplicates: 0,
    lastTickAt: now,
    lastTickText: new Date(now).toISOString(),
    startedAt: now - 40 * 60_000,
    startedAtText: new Date(now - 40 * 60_000).toISOString(),
    refreshMs: 1500,
    source: "DEMO GENERATOR — SYNTHETIC VALUES, NOT SYSTEM TELEMETRY",
    databasePath: "(in-memory demo)",
    limitations: [
      "This window is running without the Tauri backend, so it is showing an explicitly synthetic demonstration dataset.",
      "Demo endpoints use TEST-NET address ranges (192.0.2.0/24, 198.51.100.0/24, 203.0.113.0/24).",
      "Launch the Tauri desktop build to collect real Windows telemetry.",
    ],
    pidOnlyIdentities: 0,
    enrichmentPending: 0,
    enrichmentCompleted: groups.length,
    suppressedNotifications: 0,
  },
  metrics: {
    collectionDurationMs: 82,
    tickDurationMs: 96,
    selfCpuPercent: 1.4,
    sampleWindowMs: 1500,
    selfMemoryBytes: 138 * 1024 * 1024,
    selfProcessCount: 4,
    dbBytes: 3_400_000,
    processRows: groups.reduce((sum, group) => sum + group.processCount, 0),
    connectionRows: groups.reduce((sum, group) => sum + group.connectionCount, 0),
    unacknowledgedNotifications: 3,
    groupCount: groups.length,
    connectionCount: groups.reduce((sum, group) => sum + group.connectionCount, 0),
    activeConnections: 47,
    listeningConnections: 10,
  },
  host: {
    hostname: "DEMO-HOST",
    domain: "demo.invalid",
    platform: "windows / 64 bit",
    dnsServers: ["192.0.2.1"],
    interfaces: [
      {
        name: "Demonstration Adapter",
        description: "Demonstration Adapter",
        mac: "02:00:00:00:00:01",
        ipv4: ["192.0.2.10"],
        gateways: ["192.0.2.1"],
      },
    ],
    networkAvailable: true,
  },
  totals: {
    processes: groups.reduce((sum, group) => sum + group.processCount, 0),
    applications: groups.length,
    connections: groups.reduce((sum, group) => sum + group.connectionCount, 0),
    internet: groups.reduce((sum, group) => sum + group.internet, 0),
    lan: groups.reduce((sum, group) => sum + group.lan, 0),
    loopback: groups.reduce((sum, group) => sum + group.loopback, 0),
    listening: groups.reduce((sum, group) => sum + group.listening, 0),
    unacknowledged: 3,
  },
  regions: [
    { key: "network", name: "NETWORK", status: "active", count: 0, headline: "", detail: "", accent: "cyan" },
    { key: "processes", name: "PROCESSES", status: "active", count: 0, headline: "", detail: "", accent: "green" },
    { key: "registry", name: "REGISTRY", status: "planned", count: 0, headline: "Not collected", detail: "Demo region.", accent: "magenta" },
    { key: "files", name: "FILE SYSTEM", status: "planned", count: 0, headline: "Not collected", detail: "Demo region.", accent: "yellow" },
    { key: "identity", name: "IDENTITY", status: "planned", count: 0, headline: "Not collected", detail: "Demo region.", accent: "orange" },
    { key: "services", name: "SERVICES", status: "planned", count: 0, headline: "Not collected", detail: "Demo region.", accent: "red" },
    { key: "perimeter", name: "PERIMETER", status: "planned", count: 0, headline: "Not collected", detail: "Demo region.", accent: "cyan" },
    { key: "history", name: "HISTORY", status: "partial", count: 0, headline: "", detail: "", accent: "magenta" },
  ],
  groups,
  processes: processCards,
  notifications,
  events,
  snapshots,
  settings,
};

state.regions[0].count = state.totals.connections;
state.regions[0].headline = `${state.totals.connections} sockets / ${groups.length} applications`;
state.regions[0].detail = `${state.totals.internet} internet · ${state.totals.lan} LAN · ${state.totals.loopback} loopback · ${state.totals.listening} listening`;
state.regions[1].count = state.totals.processes;
state.regions[1].headline = `${state.totals.processes} processes / ${groups.length} image groups`;
state.regions[1].detail = `${groups.filter((group) => group.connectionCount > 0).length} with sockets`;
state.regions[7].count = events.length;
state.regions[7].headline = `${events.length} timeline events · ${snapshots.length} snapshots`;
state.regions[7].detail = "Synthetic demo timeline.";

function clone<T>(value: T): T {
  return JSON.parse(JSON.stringify(value)) as T;
}

function groupDetail(key: string): GroupDetail | null {
  const group = state.groups.find((value) => value.key === key);
  if (!group) return null;
  return {
    group,
    processes: detailProcesses.get(key) ?? [],
    connections: detailConnections.get(key) ?? [],
    note: "Demo dataset. Connections are grouped by executable path.",
  };
}

function processDetail(key: string): ProcessDetail | null {
  const current = [...detailProcesses.values()].flat().find((value) => value.key === key);
  const process = current ?? observedProcesses.get(key);
  if (!process) return null;
  const group = state.groups.find((value) => value.key === process.groupKey) ?? null;
  const connections = [...detailConnections.values()]
    .flat()
    .filter((value) => value.processKey === key);
  return {
    process,
    group,
    connections,
    alive: process.alive,
    lastSeenText: process.lastSeenText,
    note: process.alive
      ? "Demo instance. Classification is stored per process instance."
      : "Demo historical instance. Live telemetry is unavailable, not zero.",
  };
}

function destinationDetail(address: string): DestinationDetail | null {
  const connections = [...detailConnections.values()].flat().filter((value) => value.remoteAddress === address);
  if (connections.length === 0) return null;
  const processKeys = new Set(connections.map((value) => value.processKey));
  const processes = [...detailProcesses.values()].flat().filter((value) => processKeys.has(value.key));
  return {
    address,
    classification: connections[0].destinationNew ? "new" : "familiar",
    autoClassification: connections[0].destinationNew ? "new" : "familiar",
    manual: false,
    approved: !connections[0].destinationNew,
    origin: connections[0].destinationNew ? "observed" : "seed",
    firstSeen: connections[0].destinationFirstSeen,
    firstSeenText: connections[0].destinationFirstSeenText,
    connections,
    processes,
    notifications: state.notifications.filter((value) => value.subject === address),
  };
}

export const demoApi: Api = {
  async getView() {
    state.generatedAt = Date.now();
    state.generatedAtText = new Date().toISOString();
    state.status.lastTickAt = state.generatedAt;
    state.status.lastTickText = state.generatedAtText;
    state.status.collector = state.paused ? "paused" : "demo";
    state.metrics.unacknowledgedNotifications = state.notifications.filter((value) => !value.acknowledged).length;
    state.totals.unacknowledged = state.metrics.unacknowledgedNotifications;
    state.regions[7].count = state.events.length;
    state.regions[7].headline = `${state.events.length} timeline events · ${state.snapshots.length} snapshots`;
    return clone(state);
  },
  async getGroup(groupKey: string) {
    return clone(groupDetail(groupKey));
  },
  async getProcess(processKey: string) {
    return clone(processDetail(processKey));
  },
  async getDestination(address: string) {
    return clone(destinationDetail(address));
  },
  async createSnapshot(name: string) {
    const summary: SnapshotSummaryView = {
      id: snapshotId++,
      name: name.trim() || `Demo snapshot ${new Date().toLocaleTimeString()}`,
      ts: Date.now(),
      timeText: new Date().toISOString(),
      itemCount: state.groups.length + state.totals.connections,
    };
    snapshots.unshift(summary);
    pushEvent("snapshot", summary.name, `Snapshot created with ${summary.itemCount} inventory items.`, "familiar");
    return summary.id;
  },
  async compareSnapshot(id: number) {
    const summary = snapshots.find((value) => value.id === id) ?? snapshots[0];
    const result: SnapshotCompare = {
      snapshot: summary,
      added: [],
      removed: [],
      changed: [],
      unchanged: summary.itemCount,
    };
    return result;
  },
  async acknowledgeNotifications() {
    notifications.forEach((value) => {
      value.acknowledged = true;
    });
  },
  async classify(kind: string, key: string, classification: Classification) {
    if (kind === "executable") {
      const group = state.groups.find((value) => value.key === key);
      if (group) {
        group.classification = classification;
        group.manual = true;
        (detailConnections.get(key) ?? []).forEach((value) => {
          value.classification = classification;
        });
      }
    } else if (kind === "process") {
      const process =
        [...detailProcesses.values()].flat().find((value) => value.key === key) ??
        observedProcesses.get(key);
      if (process) {
        process.classification = classification;
        process.manual = true;
      }
      const card = processCards.find((value) => value.key === key);
      if (card) {
        card.classification = classification;
        card.manual = true;
      }
    }
    pushEvent("classification", key, `Operator classified ${kind} as ${classification}.`, classification);
  },
  async clearClassification(kind: string, key: string) {
    if (kind === "executable") {
      const group = state.groups.find((value) => value.key === key);
      if (group) {
        group.manual = false;
        group.classification = group.autoClassification;
      }
    } else if (kind === "process") {
      const process =
        [...detailProcesses.values()].flat().find((value) => value.key === key) ??
        observedProcesses.get(key);
      if (process) {
        process.manual = false;
        process.classification = process.autoClassification;
      }
      const card = processCards.find((value) => value.key === key);
      if (card) {
        card.manual = false;
        card.classification = card.autoClassification;
      }
    }
    pushEvent("classification", key, `Operator cleared the ${kind} classification.`, "familiar");
  },
  async approveEntity(kind: string, key: string) {
    const group = state.groups.find((value) => value.key === key);
    if (group) {
      group.approved = true;
      group.classification = "familiar";
      group.manual = true;
    }
    pushEvent("baseline", key, `Operator approved ${kind} as expected.`, "familiar");
  },
  async setSettings(next: Settings) {
    Object.assign(settings, next);
    Object.assign(state.settings, next);
    pushEvent("settings", "settings", "Notification and retention settings updated.", "familiar");
  },
  async setPaused(paused: boolean) {
    state.paused = paused;
    state.status.collector = paused ? "paused" : "demo";
  },
};

export const demoNotifications = (): NotificationView[] => clone(notifications);
export const demoEvents = (): EventView[] => clone(events);
export const demoSnapshotItems = (): SnapshotItemView[] => [];
