//! UI shell: owns navigation state, polls the local engine, and pushes a bounded
//! view model into the canvas world and the HTML inspector. Collection runs on
//! the Rust side; rendering never gates telemetry.

import { api, isTauri } from "./api";
import { renderPanel, visibleGroups, visibleProcesses, type UiState } from "./ui";
import { World } from "./world";
import type { Classification, Settings, ViewState } from "./types";

const worldCanvas = document.querySelector<HTMLCanvasElement>("#world");
const panelBody = document.querySelector<HTMLDivElement>("#panel-body");
const panelTitle = document.querySelector<HTMLHeadingElement>("#panel-title");
const panelSubtitle = document.querySelector<HTMLParagraphElement>("#panel-subtitle");
const crumbs = document.querySelector<HTMLDivElement>("#crumbs");
const searchInput = document.querySelector<HTMLInputElement>("#search");
const scopeSelect = document.querySelector<HTMLSelectElement>("#filter-scope");
const protoSelect = document.querySelector<HTMLSelectElement>("#filter-proto");
const stateSelect = document.querySelector<HTMLSelectElement>("#filter-state");
const sortSelect = document.querySelector<HTMLSelectElement>("#filter-sort");
const pauseButton = document.querySelector<HTMLButtonElement>("#btn-pause");
const snapshotButton = document.querySelector<HTMLButtonElement>("#btn-snapshot");
const statusValue = document.querySelector<HTMLSpanElement>("#status-value");
const elevationValue = document.querySelector<HTMLSpanElement>("#elevation-value");
const selfValue = document.querySelector<HTMLSpanElement>("#self-value");
const perfValue = document.querySelector<HTMLSpanElement>("#perf-value");
const dbValue = document.querySelector<HTMLSpanElement>("#db-value");
const snapshotValue = document.querySelector<HTMLSpanElement>("#snapshot-value");
const tickerFeed = document.querySelector<HTMLDivElement>("#ticker-feed");
const tickerMeta = document.querySelector<HTMLDivElement>("#ticker-meta");
const demoBanner = document.querySelector<HTMLDivElement>("#demo-banner");
const worldHint = document.querySelector<HTMLDivElement>("#world-hint");

if (
  !worldCanvas ||
  !panelBody ||
  !panelTitle ||
  !panelSubtitle ||
  !crumbs ||
  !searchInput ||
  !scopeSelect ||
  !protoSelect ||
  !stateSelect ||
  !sortSelect ||
  !pauseButton ||
  !snapshotButton ||
  !statusValue ||
  !elevationValue ||
  !selfValue ||
  !dbValue ||
  !snapshotValue ||
  !tickerFeed ||
  !tickerMeta
) {
  throw new Error("Living System UI shell is missing required elements");
}

const ui: UiState = {
  mode: "overview",
  region: null,
  search: "",
  scope: "all",
  proto: "all",
  connState: "all",
  sort: "activity",
  groupKey: null,
  groupDetail: null,
  processKey: null,
  processDetail: null,
  destinationAddress: null,
  destination: null,
  compare: null,
  connLimit: 120,
  notice: null,
};

let view: ViewState | null = null;
let polling = false;
let currentRegion: string | null = null;
let lastRefreshMs = 1500;
let lastApiMs = 0;
let timer: number | undefined;

const world = new World(worldCanvas, {
  onRegion: (key) => openRegion(key),
  onGroup: (key) => void openGroup(key),
  onProcess: (key) => void openProcess(key),
  onOverview: () => openOverview(),
});

if (!isTauri && demoBanner) {
  demoBanner.classList.remove("hidden");
}
if (worldHint) {
  worldHint.textContent = isTauri
    ? "WHEEL SCROLL · CTRL+WHEEL ZOOM · CTRL+0 RESET · DRAG PAN · CLICK INSPECT · ESC BACK"
    : "DEMO DATASET · WHEEL SCROLL · CTRL+WHEEL ZOOM · CTRL+0 RESET · CLICK INSPECT";
}

function setNotice(text: string, kind: "ok" | "err" = "ok") {
  ui.notice = { text, kind };
}

function clearNotice() {
  ui.notice = null;
}

function setLoadingUi() {
  statusValue!.textContent = "CONNECTING";
}

async function bootstrap() {
  setLoadingUi();
  await poll(true);
}

async function poll(initial: boolean) {
  if (polling) return;
  polling = true;
  try {
    const apiStarted = performance.now();
    const next = await api.getView();
    lastApiMs = performance.now() - apiStarted;
    view = next;
    lastRefreshMs = Math.max(500, Math.min(30_000, next.settings.refreshMs || 1500));
    if (initial) clearNotice();
    if (ui.mode === "group" && ui.groupKey) {
      ui.groupDetail = await api.getGroup(ui.groupKey);
      if (!ui.groupDetail) {
        ui.mode = "region";
        ui.groupKey = null;
        world.setSelectedGroup(null);
      }
    } else if (ui.mode === "process" && ui.processKey) {
      ui.processDetail = await api.getProcess(ui.processKey);
      if (!ui.processDetail) {
        ui.mode = "region";
        ui.processKey = null;
        world.setSelectedProcess(null);
      }
    } else if (ui.mode === "destination" && ui.destinationAddress) {
      ui.destination = await api.getDestination(ui.destinationAddress);
      if (!ui.destination) {
        ui.mode = "region";
        ui.destinationAddress = null;
      }
    }
    render();
  } catch (error) {
    setNotice(describeError(error), "err");
    statusValue!.textContent = "ERROR";
    renderPanelOnly();
  } finally {
    polling = false;
    scheduleNext();
  }
}

function scheduleNext() {
  if (timer !== undefined) window.clearTimeout(timer);
  timer = window.setTimeout(() => void poll(false), lastRefreshMs);
}

function render() {
  if (!view) return;
  const groups = visibleGroups(view, ui);
  world.update(view);
  world.setGroups(groups);
  world.setProcesses(visibleProcesses(view, ui));
  renderHud(groups.length);
  renderCrumbs();
  renderPanelOnly();
  renderTicker();
}

function renderHud(groupCount: number) {
  if (!view) return;
  statusValue!.textContent = view.paused
    ? "PAUSED"
    : view.status.collector.toUpperCase();
  statusValue!.style.color = view.paused ? "var(--yellow)" : "";
  elevationValue!.textContent = view.status.elevated ? "ELEVATED" : "STANDARD";
  elevationValue!.style.color = view.status.elevated ? "var(--orange)" : "";
  selfValue!.textContent = `${view.metrics.selfCpuPercent.toFixed(1)}% · ${formatBytes(view.metrics.selfMemoryBytes)}`;
  selfValue!.title =
    "Summed CPU (percent of one logical core) and working set for this application's process tree, including WebView2.";
  perfValue!.textContent = `${world.getFps()} FPS · ${lastApiMs.toFixed(1)} MS`;
  perfValue!.title =
    "Measured Canvas draw rate and the last get_view IPC round trip, measured in the webview.";
  dbValue!.textContent = `${formatBytes(view.metrics.dbBytes)} · ${view.metrics.connectionRows.toLocaleString()} rows`;
  dbValue!.title = "Local SQLite database size including the write-ahead log, and stored connection rows.";
  const last = view.snapshots[0];
  snapshotValue!.textContent = last
    ? `${truncate(last.name, 22)} · ${last.timeText.slice(11, 19)}`
    : "NONE";
  pauseButton!.textContent = view.paused ? "RESUME" : "PAUSE";
  pauseButton!.classList.toggle("active", view.paused);
  snapshotValue!.title = `${groupCount} visible groups · refresh ${lastRefreshMs} ms`;
}

function renderCrumbs() {
  const make = (label: string, action?: () => void) => {
    const button = document.createElement("button");
    button.textContent = label;
    if (action) button.addEventListener("click", action);
    else button.disabled = true;
    return button;
  };
  crumbs!.replaceChildren();
  const root = make("OVERVIEW", () => openOverview());
  crumbs!.appendChild(root);
  if (ui.region) {
    crumbs!.appendChild(document.createTextNode(" / "));
    crumbs!.appendChild(make(ui.region.toUpperCase(), () => openRegion(ui.region!)));
  }
  if (ui.mode === "group" && ui.groupDetail?.group) {
    crumbs!.appendChild(document.createTextNode(" / "));
    crumbs!.appendChild(make(ui.groupDetail.group.name.toUpperCase()));
  }
  if (ui.mode === "process" && ui.processDetail) {
    const group = ui.processDetail.group;
    if (group) {
      crumbs!.appendChild(document.createTextNode(" / "));
      crumbs!.appendChild(make(group.name.toUpperCase(), () => void openGroup(group.key)));
    }
    crumbs!.appendChild(document.createTextNode(" / "));
    crumbs!.appendChild(make(`${ui.processDetail.process.name.toUpperCase()} · PID ${ui.processDetail.process.pid}`));
  }
  if (ui.mode === "destination" && ui.destination) {
    crumbs!.appendChild(document.createTextNode(" / "));
    crumbs!.appendChild(make(ui.destination.address));
  }
}

function renderPanelOnly() {
  if (!view) return;
  const previousScroll = panelBody!.scrollTop;
  const panel = renderPanel(view, ui);
  panelTitle!.textContent = panel.title;
  panelSubtitle!.textContent = panel.subtitle;
  panelBody!.innerHTML = panel.body;
  panelBody!.scrollTop = previousScroll;
}

function renderTicker() {
  if (!view) return;
  const events = view.events.slice(0, 12);
  tickerFeed!.replaceChildren();
  if (events.length === 0) {
    const empty = document.createElement("span");
    empty.className = "dim";
    empty.textContent = "NO EVENTS RECORDED YET — THE TIMELINE FILLS AS THE COLLECTOR OBSERVES CHANGES.";
    tickerFeed!.appendChild(empty);
  }
  events.forEach((event) => {
    const item = document.createElement("span");
    item.className = `ticker-item ${event.classification}`;
    item.textContent = `${event.timeText.slice(11, 19)} ${event.kind.toUpperCase()} · ${event.detail}`;
    item.title = `${event.subject}\n${event.timeText}`;
    tickerFeed!.appendChild(item);
  });
  tickerMeta!.textContent = `${view.totals.connections} SOCKETS · ${view.totals.applications} GROUPS · ${view.metrics.unacknowledgedNotifications} UNACK · ${view.status.duplicates} DUPES`;
}

function openOverview() {
  clearNotice();
  ui.mode = "overview";
  ui.region = null;
  ui.groupKey = null;
  ui.groupDetail = null;
  ui.processKey = null;
  ui.processDetail = null;
  ui.destinationAddress = null;
  ui.destination = null;
  ui.compare = null;
  currentRegion = null;
  world.setMode("overview", null);
  render();
}

function openRegion(key: string) {
  clearNotice();
  ui.mode = "region";
  ui.region = key;
  ui.groupKey = null;
  ui.groupDetail = null;
  ui.processKey = null;
  ui.processDetail = null;
  ui.destinationAddress = null;
  ui.destination = null;
  ui.compare = key === "history" ? null : ui.compare;
  currentRegion = key;
  ui.connLimit = 120;
  world.setMode("region", key);
  render();
}

async function openGroup(key: string) {
  clearNotice();
  try {
    const detail = await api.getGroup(key);
    if (!detail || !detail.group) {
      setNotice("That process group is no longer present in the current snapshot.", "err");
      renderPanelOnly();
      return;
    }
    ui.mode = "group";
    ui.region = currentRegion ?? "network";
    ui.groupKey = key;
    ui.groupDetail = detail;
    ui.processKey = null;
    ui.processDetail = null;
    ui.destinationAddress = null;
    ui.destination = null;
    ui.connLimit = 120;
    world.setSelectedGroup(key);
    world.setSelectedProcess(null);
    if (currentRegion !== ui.region) world.focusRegion(ui.region);
    world.revealGroup(key);
    render();
  } catch (error) {
    setNotice(describeError(error), "err");
    renderPanelOnly();
  }
}

async function openProcess(key: string) {
  clearNotice();
  try {
    const detail = await api.getProcess(key);
    if (!detail) {
      setNotice("That process instance is no longer present in current data or local history.", "err");
      renderPanelOnly();
      return;
    }
    ui.mode = "process";
    ui.region = "processes";
    ui.groupKey = detail.group?.key ?? null;
    ui.groupDetail = null;
    ui.processKey = key;
    ui.processDetail = detail;
    ui.destinationAddress = null;
    ui.destination = null;
    ui.connLimit = 120;
    if (currentRegion !== "processes") world.focusRegion("processes");
    currentRegion = "processes";
    world.setSelectedGroup(detail.group?.key ?? null);
    world.setSelectedProcess(key);
    world.revealProcess(key);
    render();
  } catch (error) {
    setNotice(describeError(error), "err");
    renderPanelOnly();
  }
}

async function openDestination(address: string) {
  clearNotice();
  try {
    const detail = await api.getDestination(address);
    if (!detail) {
      setNotice("That destination is no longer present in the current snapshot.", "err");
      renderPanelOnly();
      return;
    }
    ui.mode = "destination";
    ui.destinationAddress = address;
    ui.destination = detail;
    ui.connLimit = 120;
    render();
  } catch (error) {
    setNotice(describeError(error), "err");
    renderPanelOnly();
  }
}

function backToGroup() {
  if (!ui.groupKey) {
    openRegion(ui.region ?? "network");
    return;
  }
  void openGroup(ui.groupKey);
}

function goBack() {
  if (ui.mode === "destination") {
    if (ui.processKey) void openProcess(ui.processKey);
    else if (ui.groupKey) backToGroup();
    else openRegion(ui.region ?? "network");
    return;
  }
  if (ui.mode === "process") {
    if (ui.processDetail?.group) void openGroup(ui.processDetail.group.key);
    else openRegion(ui.region ?? "processes");
    return;
  }
  if (ui.mode === "group") {
    openRegion(ui.region ?? "network");
    return;
  }
  if (ui.mode === "region") {
    openOverview();
    return;
  }
  if (ui.compare) {
    ui.compare = null;
    renderPanelOnly();
  }
}

const SETTINGS_KEYS: (keyof Settings)[] = [
  "notificationsEnabled",
  "ruleNewExecutable",
  "ruleNewDestination",
  "ruleNewListener",
  "ruleNewAncestry",
  "ruleUnsignedNetwork",
  "notificationMaxPerMinute",
  "connectionRetentionHours",
  "eventRetentionDays",
  "maxConnectionRows",
  "refreshMs",
];

function readSettings(form: HTMLFormElement): Settings | null {
  if (!view) return null;
  const next: Settings = { ...view.settings };
  const bag = next as unknown as Record<string, boolean | number>;
  for (const key of SETTINGS_KEYS) {
    const input = form.elements.namedItem(key);
    if (!(input instanceof HTMLInputElement)) continue;
    if (input.type === "checkbox") {
      bag[key] = input.checked;
    } else {
      const value = Number(input.value);
      if (!Number.isFinite(value)) {
        setNotice(`${key} must be a number.`, "err");
        return null;
      }
      bag[key] = value;
    }
  }
  return next;
}

async function submitSettings(form: HTMLFormElement) {
  const next = readSettings(form);
  if (!next || !view) return;
  try {
    await api.setSettings(next);
    view.settings = next;
    setNotice("Settings saved locally. Retention changes take effect on the next tick.", "ok");
    await poll(false);
  } catch (error) {
    setNotice(describeError(error), "err");
    renderPanelOnly();
  }
}

async function createSnapshot(name: string) {
  try {
    await api.createSnapshot(name);
    setNotice("Snapshot written to the local SQLite database.", "ok");
    await poll(false);
  } catch (error) {
    setNotice(describeError(error), "err");
    renderPanelOnly();
  }
}

async function compareSnapshot(id: number) {
  try {
    ui.compare = await api.compareSnapshot(id);
    if (ui.mode !== "region" || ui.region !== "history") {
      ui.mode = "region";
      ui.region = "history";
      currentRegion = "history";
      world.setMode("region", "history");
    }
    render();
  } catch (error) {
    setNotice(describeError(error), "err");
    renderPanelOnly();
  }
}

async function classify(kind: string, key: string, classification: Classification) {
  try {
    await api.classify(kind, key, classification);
    setNotice(`Operator classified ${kind} as ${classification}.`, "ok");
    await poll(false);
  } catch (error) {
    setNotice(describeError(error), "err");
    renderPanelOnly();
  }
}

async function clearClassification(kind: string, key: string) {
  try {
    await api.clearClassification(kind, key);
    setNotice("Operator classification cleared.", "ok");
    await poll(false);
  } catch (error) {
    setNotice(describeError(error), "err");
    renderPanelOnly();
  }
}

async function approveEntity(kind: string, key: string) {
  try {
    await api.approveEntity(kind, key);
    setNotice("Entity approved as expected. This is a local operator decision.", "ok");
    await poll(false);
  } catch (error) {
    setNotice(describeError(error), "err");
    renderPanelOnly();
  }
}

async function acknowledgeAll() {
  try {
    await api.acknowledgeNotifications();
    setNotice("All notifications acknowledged.", "ok");
    await poll(false);
  } catch (error) {
    setNotice(describeError(error), "err");
    renderPanelOnly();
  }
}

async function togglePause() {
  if (!view) return;
  try {
    await api.setPaused(!view.paused);
    await poll(false);
  } catch (error) {
    setNotice(describeError(error), "err");
    renderPanelOnly();
  }
}

function targetElement(target: EventTarget | null): HTMLElement | null {
  if (!(target instanceof Element)) return null;
  return target.closest<HTMLElement>("[data-action]");
}

panelBody.addEventListener("click", (event) => {
  const element = targetElement(event.target);
  if (!element) return;
  const action = element.dataset.action;
  const key = element.dataset.key;
  const kind = element.dataset.kind;
  switch (action) {
    case "open-region":
      if (key) openRegion(key);
      break;
    case "open-group":
      if (key) void openGroup(key);
      break;
    case "open-process":
      if (key) void openProcess(key);
      break;
    case "open-dest":
      if (element.dataset.address) void openDestination(element.dataset.address);
      break;
    case "back-group":
      backToGroup();
      break;
    case "classify":
      if (kind && key && element.dataset.class) {
        void classify(kind, key, element.dataset.class as Classification);
      }
      break;
    case "clear-class":
      if (kind && key) void clearClassification(kind, key);
      break;
    case "approve":
      if (kind && key) void approveEntity(kind, key);
      break;
    case "ack-all":
      void acknowledgeAll();
      break;
    case "show-more":
      ui.connLimit += 200;
      renderPanelOnly();
      break;
    case "compare":
      if (element.dataset.id) void compareSnapshot(Number(element.dataset.id));
      break;
    default:
      break;
  }
});

panelBody.addEventListener("submit", (event) => {
  const form = event.target;
  if (!(form instanceof HTMLFormElement)) return;
  event.preventDefault();
  const name = form.dataset.form;
  if (name === "settings") {
    void submitSettings(form);
  } else if (name === "snapshot") {
    const input = form.elements.namedItem("name");
    const value = input instanceof HTMLInputElement ? input.value : "";
    void createSnapshot(value);
  }
});

searchInput.addEventListener("input", () => {
  ui.search = searchInput.value;
  render();
});

for (const select of [scopeSelect, protoSelect, stateSelect, sortSelect]) {
  select.addEventListener("change", () => {
    ui.scope = scopeSelect.value;
    ui.proto = protoSelect.value;
    ui.connState = stateSelect.value;
    ui.sort = sortSelect.value;
    render();
  });
}

pauseButton.addEventListener("click", () => void togglePause());
snapshotButton.addEventListener("click", () => {
  const stamp = new Date().toISOString().slice(0, 19).replace("T", " ");
  void createSnapshot(`Manual ${stamp}`);
  if (ui.mode !== "region" || ui.region !== "history") {
    openRegion("history");
  }
});

window.addEventListener("keydown", (event) => {
  if (event.ctrlKey && event.key === "0") {
    event.preventDefault();
    world.resetZoom();
    return;
  }
  const active = document.activeElement;
  if (active instanceof HTMLInputElement || active instanceof HTMLSelectElement) {
    if (event.key === "Escape") (active as HTMLElement).blur();
    return;
  }
  if (event.key === "Escape") {
    event.preventDefault();
    goBack();
  }
});

// The collector owns cadence; the UI refreshes as soon as the window regains
// focus so an inactive window is not polling unseen.
window.addEventListener("focus", () => {
  if (view) void poll(false);
});

function describeError(error: unknown): string {
  if (typeof error === "string") return error;
  if (error instanceof Error) return error.message;
  return String(error);
}

function truncate(value: string, limit: number): string {
  return value.length <= limit ? value : `${value.slice(0, limit - 1)}…`;
}

function formatBytes(value: number): string {
  if (!Number.isFinite(value) || value <= 0) return "0 B";
  const units = ["B", "KB", "MB", "GB"];
  let size = value;
  let index = 0;
  while (size >= 1024 && index < units.length - 1) {
    size /= 1024;
    index += 1;
  }
  return `${size >= 100 ? size.toFixed(0) : size.toFixed(1)} ${units[index]}`;
}

void bootstrap();
