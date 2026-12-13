import type {
  Classification,
  ConnectionView,
  GroupDetail,
  GroupView,
  ProcessCardView,
  ProcessDetail,
  ProcessView,
  Settings,
  SnapshotCompare,
  ViewState,
} from "./types";

export interface UiState {
  mode: "overview" | "region" | "group" | "process" | "destination";
  region: string | null;
  search: string;
  scope: string;
  proto: string;
  connState: string;
  sort: string;
  groupKey: string | null;
  groupDetail: GroupDetail | null;
  processKey: string | null;
  processDetail: ProcessDetail | null;
  destinationAddress: string | null;
  destination: import("./types").DestinationDetail | null;
  compare: SnapshotCompare | null;
  connLimit: number;
  notice: { text: string; kind: "ok" | "err" } | null;
}

const CLASS_LABEL: Record<string, string> = {
  familiar: "FAMILIAR",
  new: "NEW",
  anomalous: "ANOMALOUS",
  suspicious: "SUSPICIOUS",
  verified: "VERIFIED",
};

export function renderPanel(view: ViewState, ui: UiState): { title: string; subtitle: string; body: string } {
  if (ui.mode === "group" && ui.groupDetail) {
    return {
      title: ui.groupDetail.group?.name.toUpperCase() ?? "PROCESS GROUP",
      subtitle: "LEVEL 3/4 — EXECUTABLE GROUP AND ITS RECORDED CONNECTIONS",
      body: renderGroup(view, ui, ui.groupDetail),
    };
  }
  if (ui.mode === "process" && ui.processDetail) {
    return {
      title: `${ui.processDetail.process.name.toUpperCase()} · PID ${ui.processDetail.process.pid}`,
      subtitle: ui.processDetail.alive
        ? "LEVEL 4 — INDIVIDUAL PROCESS INSTANCE / CURRENT SNAPSHOT"
        : "LEVEL 4 — INDIVIDUAL PROCESS INSTANCE / LOCAL HISTORY (NOT CURRENT)",
      body: renderProcessDetail(ui, ui.processDetail),
    };
  }
  if (ui.mode === "destination" && ui.destination) {
    return {
      title: `DESTINATION ${ui.destination.address}`,
      subtitle: "LEVEL 4 — REMOTE ENDPOINT EVIDENCE AND ATTRIBUTION",
      body: renderDestination(ui, ui.destination),
    };
  }
  if (ui.mode === "region" && ui.region) {
    const region = view.regions.find((value) => value.key === ui.region);
    return {
      title: region ? `${region.name} REGION` : "REGION",
      subtitle: region ? `LEVEL 2 — ${region.headline}` : "LEVEL 2",
      body: renderRegion(view, ui, ui.region),
    };
  }
  return {
    title: "SYSTEM OVERVIEW",
    subtitle: "LEVEL 1 — EIGHT REGIONS. ONE COMPUTER. RECORDED EVIDENCE ONLY.",
    body: renderOverview(view, ui),
  };
}

function renderOverview(view: ViewState, ui: UiState): string {
  const groups = filteredGroups(view, ui);
  const unacknowledged = view.notifications.filter((value) => !value.acknowledged);
  return `
    ${notice(ui)}
    <section class="section">
      <h3>HOST / COLLECTOR</h3>
      <dl class="kv">
        <dt>HOST</dt><dd>${esc(view.host.hostname)}${view.host.domain ? ` · ${esc(view.host.domain)}` : ""}</dd>
        <dt>PLATFORM</dt><dd>${esc(view.host.platform)}</dd>
        <dt>TOKEN</dt><dd>${view.status.elevated ? "ELEVATED" : "STANDARD USER"}</dd>
        <dt>COLLECTOR</dt><dd>${upper(view.status.collector)} · ${view.metrics.collectionDurationMs} ms collection</dd>
        <dt>SOURCE</dt><dd class="small">${esc(view.status.source)}</dd>
        <dt>BASELINE</dt><dd>${view.baselineInitialized ? `ESTABLISHED ${esc(view.baselineSeededAtText ?? "")}` : "SEEDING NEXT TICK"}</dd>
        <dt>DATABASE</dt><dd class="small wrap">${esc(view.status.databasePath)} · ${fmtBytes(view.metrics.dbBytes)}</dd>
        <dt>SELF</dt><dd>${view.metrics.selfCpuPercent.toFixed(1)}% CPU · ${fmtBytes(view.metrics.selfMemoryBytes)} · ${view.metrics.selfProcessCount} process(es) over ${view.metrics.sampleWindowMs} ms</dd>
      </dl>
    </section>

    <section class="section">
      <h3>REGIONS</h3>
      <div class="region-list">
        ${view.regions
          .map(
            (region) => `
          <button class="region-row ${region.status}" data-action="open-region" data-key="${esc(region.key)}">
            <span class="dot ${esc(region.accent)}"></span>
            <span class="region-name">${esc(region.name)}</span>
            <span class="region-count">${region.status === "planned" ? "—" : region.count}</span>
            <span class="region-state">${region.status === "active" ? "ACTIVE" : region.status === "partial" ? "PARTIAL" : "PLANNED"}</span>
          </button>`,
          )
          .join("")}
      </div>
    </section>

    <section class="section">
      <h3>APPLICATIONS / PROCESS GROUPS <span class="count">${groups.length}</span></h3>
      ${groupList(groups)}
    </section>

    <section class="section">
      <h3>NOTIFICATIONS <span class="count">${unacknowledged.length} UNACK</span></h3>
      <div class="action-row">
        <button class="pixel-btn alt small-btn" data-action="ack-all" ${unacknowledged.length === 0 ? "disabled" : ""}>ACK ALL</button>
        <span class="dim small">${view.status.suppressedNotifications} suppressed by burst limiter</span>
      </div>
      ${notificationsBlock(view.notifications.slice(0, 8), "No notifications recorded.")}
    </section>

    <section class="section">
      <h3>NOTIFICATION RULES / RETENTION</h3>
      <form data-form="settings" class="settings-form">
        ${settingCheckbox("notificationsEnabled", "Notifications enabled", view.settings.notificationsEnabled)}
        ${settingCheckbox("ruleNewExecutable", "New executable", view.settings.ruleNewExecutable)}
        ${settingCheckbox("ruleNewDestination", "New external destination", view.settings.ruleNewDestination)}
        ${settingCheckbox("ruleNewListener", "New TCP listener", view.settings.ruleNewListener)}
        ${settingCheckbox("ruleNewAncestry", "New process ancestry", view.settings.ruleNewAncestry)}
        ${settingCheckbox("ruleUnsignedNetwork", "Unsigned/invalid signature with network activity", view.settings.ruleUnsignedNetwork)}
        <div class="form-grid">
          <label>MAX/MIN<input type="number" name="notificationMaxPerMinute" min="0" max="1000" value="${view.settings.notificationMaxPerMinute}" /></label>
          <label>REFRESH MS<input type="number" name="refreshMs" min="500" max="30000" step="100" value="${view.settings.refreshMs}" /></label>
          <label>CONN RETENTION H<input type="number" name="connectionRetentionHours" min="1" max="8760" value="${view.settings.connectionRetentionHours}" /></label>
          <label>EVENT RETENTION D<input type="number" name="eventRetentionDays" min="1" max="3650" value="${view.settings.eventRetentionDays}" /></label>
          <label>MAX CONN ROWS<input type="number" name="maxConnectionRows" min="1000" max="5000000" step="1000" value="${view.settings.maxConnectionRows}" /></label>
        </div>
        <button class="pixel-btn small-btn" type="submit">SAVE SETTINGS</button>
      </form>
    </section>

    <section class="section">
      <h3>TELEMETRY HONESTY</h3>
      ${view.status.errors.length ? `<div class="notice severe">${view.status.errors.map(esc).join("<br/>")}</div>` : ""}
      <ul class="limitations">
        ${view.status.limitations.map((value) => `<li>${esc(value)}</li>`).join("")}
      </ul>
    </section>
  `;
}

function renderRegion(view: ViewState, ui: UiState, regionKey: string): string {
  const region = view.regions.find((value) => value.key === regionKey);
  if (!region) return notice(ui) + `<div class="notice">Region not found.</div>`;
  if (regionKey === "history") return renderHistory(view, ui);
  if (regionKey === "network" || regionKey === "processes") {
    const groups = filteredGroups(view, ui);
    return `
      ${notice(ui)}
      <section class="section">
        <h3>REGION SUMMARY</h3>
        <div class="stat-grid">
          <div><span>${view.totals.connections}</span><small>SOCKETS</small></div>
          <div><span>${view.totals.applications}</span><small>GROUPS</small></div>
          <div><span>${view.totals.internet}</span><small>INTERNET</small></div>
          <div><span>${view.totals.lan}</span><small>LAN</small></div>
          <div><span>${view.totals.loopback}</span><small>LOOPBACK</small></div>
          <div><span>${view.totals.listening}</span><small>LISTEN/BOUND</small></div>
        </div>
        <p class="dim small">${esc(region.detail)}</p>
        <p class="dim small">${regionKey === "network" ? "Connections are grouped by normalized executable path. The canvas shows every filtered group as a scrollable card; the list below applies the same search and filters." : "Process cards are individual PID + creation-time instances, including instances with zero sockets. Open one for focused investigation; the group list below aggregates the same evidence by image path."}</p>
      </section>
      ${regionKey === "network" ? hostNetwork(view) : ""}
      ${
        regionKey === "processes"
          ? `<section class="section">
              <h3>PROCESS INSTANCES <span class="count">${filteredProcesses(view, ui).length}</span></h3>
              <p class="dim small">CURRENT = present in the latest snapshot. NOT CURRENT = read from local history after exit; live CPU, memory and sockets are UNAVAILABLE, never zero. Text search and sort apply to instance cards; SCOPE, PROTO and STATE apply to socket tables and image groups.</p>
              ${processList(filteredProcesses(view, ui))}
            </section>`
          : ""
      }
      <section class="section">
        <h3>${regionKey === "network" ? "APPLICATION GROUPS" : "IMAGE GROUPS"} <span class="count">${groups.length}</span></h3>
        ${groupList(groups)}
      </section>
      <section class="section">
        <h3>LEVELS</h3>
        <p class="dim small">Level 1 overview → Level 2 region (this view) → Level 3 executable group → Level 4 entity detail → Level 5 raw evidence. Nothing is hidden by aggregation: the group inspector lists the underlying socket rows.</p>
      </section>
    `;
  }
  if (regionKey === "perimeter") {
    return `
      ${notice(ui)}
      <div class="notice">FIREWALL / SECURITY CONTROL TELEMETRY IS NOT IMPLEMENTED. Only adapter inventory is present; do not read this region as evidence that no firewall changes occurred.</div>
      ${hostNetwork(view)}
    `;
  }
  return `
    ${notice(ui)}
    <section class="section">
      <h3>${esc(region.name)}</h3>
      <p class="dim small">${esc(region.detail)}</p>
      <div class="big-empty">NO TELEMETRY<small>This region is deliberately marked as not collected. No entity lists, counts or events are fabricated.</small></div>
      <p class="dim small">This build implements network and process exploration. Registry, file system, identity, services and perimeter collection require separate native collectors and are not included.</p>
    </section>
  `;
}

function renderGroup(view: ViewState, ui: UiState, detail: GroupDetail): string {
  const group = detail.group;
  if (!group) return notice(ui) + `<div class="notice">Group no longer present.</div>`;
  const connections = filteredConnections(detail.connections, ui);
  const notifications = view.notifications.filter((value) => {
    if (!group.exe) return false;
    return value.subject.toLowerCase() === group.exe.toLowerCase() || value.subject.toLowerCase().includes(group.name.toLowerCase());
  });
  const limit = Math.min(ui.connLimit, connections.length);
  return `
    ${notice(ui)}
    <section class="section">
      <h3>CLASSIFICATION</h3>
      <div class="badge-row">
        ${classBadge(group.classification)}
        ${group.manual ? `<span class="badge grey">OPERATOR CLASSIFIED</span>` : `<span class="badge grey">AUTO: ${esc(CLASS_LABEL[group.autoClassification] ?? group.autoClassification)}</span>`}
        ${group.approved ? `<span class="badge green">APPROVED</span>` : ""}
        ${group.newDestinations ? `<span class="badge cyan">${group.newDestinations} NEW DEST</span>` : ""}
      </div>
      <div class="action-row">
        ${classificationButtons("executable", group.key, group.classification)}
      </div>
      <div class="action-row">
        <button class="pixel-btn small-btn" data-action="approve" data-kind="executable" data-key="${esc(group.key)}" ${group.approved ? "disabled" : ""}>APPROVE AS EXPECTED</button>
        <button class="pixel-btn alt small-btn" data-action="clear-class" data-kind="executable" data-key="${esc(group.key)}" ${group.manual ? "" : "disabled"}>CLEAR CLASSIFICATION</button>
      </div>
      <p class="dim small">Approval marks the executable as expected in the local baseline and sets a familiar classification. It is an operator decision, not an automatic trust decision.</p>
    </section>

    <section class="section">
      <h3>EXECUTABLE</h3>
      <dl class="kv">
        <dt>PATH</dt><dd class="wrap">${esc(group.exe ?? "Unavailable (process image path not readable)")}</dd>
        <dt>PIDS</dt><dd>${group.pids.length ? group.pids.join(", ") : "—"}</dd>
        <dt>USERS</dt><dd>${group.users.length ? group.users.map(esc).join("<br/>") : "Unavailable"}</dd>
        <dt>SIGNATURE</dt><dd>${signatureBadge(group.signature, group.signatureError, group.enrichmentPending)}</dd>
        <dt>SHA-256</dt><dd class="mono small wrap">${esc(group.sha256 ?? "pending / unavailable")}</dd>
        <dt>ELEVATED</dt><dd>${group.elevated === null ? "Unavailable" : group.elevated ? "YES" : "NO"}</dd>
        <dt>FIRST SEEN</dt><dd>${esc(group.firstSeenText)}</dd>
        <dt>CPU</dt><dd>${group.cpuPercent.toFixed(1)}% of one core (sum of current processes)</dd>
        <dt>RAM</dt><dd>${memText(group.workingSet)} working set (sum of current processes)</dd>
        <dt>CMDLINE</dt><dd class="wrap small">${esc(group.cmdline ?? (group.processCount > 1 ? "multiple processes — inspect individual process rows" : "Unavailable"))}</dd>
        <dt>GROUP KEY</dt><dd class="mono small wrap">${esc(group.key)}</dd>
      </dl>
    </section>

    <section class="section">
      <h3>PROCESSES <span class="count">${detail.processes.length}</span></h3>
      <p class="dim small">Each row is one PID + creation-time instance. Classify an instance from its own investigation view; instance and group classifications are stored separately.</p>
      <div class="entity-list">
        ${detail.processes.map((process) => renderProcess(process)).join("") || `<div class="dim small">No current process rows for this group.</div>`}
      </div>
    </section>

    <section class="section">
      <h3>CONNECTIONS <span class="count">${connections.length}</span></h3>
      <div class="filter-note">FILTERS: ${esc(ui.scope.toUpperCase())} · ${esc(ui.proto.toUpperCase())} · ${esc(ui.connState.toUpperCase())} · SEARCH ${ui.search ? `"${esc(ui.search)}"` : "OFF"}</div>
      ${connectionsTable(connections.slice(0, limit))}
      ${connections.length > limit ? `<button class="pixel-btn alt small-btn" data-action="show-more">SHOW MORE (${connections.length - limit} REMAIN)</button>` : ""}
      <p class="dim small">${esc(detail.note)}</p>
    </section>

    <section class="section">
      <h3>NOTIFICATIONS FOR THIS EXECUTABLE <span class="count">${notifications.length}</span></h3>
      ${notificationsBlock(notifications, "No notifications for this executable.")}
    </section>
  `;
}

function renderDestination(
  ui: UiState,
  detail: import("./types").DestinationDetail,
): string {
  const connections = filteredConnections(detail.connections, ui);
  const groupKey = ui.groupKey;
  return `
    ${notice(ui)}
    <section class="section">
      <div class="action-row">
        ${groupKey ? `<button class="pixel-btn alt small-btn" data-action="back-group">◀ BACK TO GROUP</button>` : ""}
        <button class="pixel-btn small-btn" data-action="open-region" data-key="network">NETWORK REGION</button>
      </div>
    </section>
    <section class="section">
      <h3>DESTINATION</h3>
      <div class="badge-row">
        ${classBadge(detail.classification)}
        ${detail.manual ? `<span class="badge grey">OPERATOR CLASSIFIED</span>` : `<span class="badge grey">AUTO: ${esc(CLASS_LABEL[detail.autoClassification] ?? detail.autoClassification)}</span>`}
        ${detail.approved ? `<span class="badge green">APPROVED</span>` : ""}
        <span class="badge grey">BASELINE: ${esc(detail.origin.toUpperCase())}</span>
      </div>
      <dl class="kv">
        <dt>ADDRESS</dt><dd class="mono">${esc(detail.address)}</dd>
        <dt>FIRST SEEN</dt><dd>${esc(detail.firstSeenText ?? "Not in baseline")}</dd>
        <dt>SOCKETS</dt><dd>${detail.connections.length}</dd>
        <dt>PROCESSES</dt><dd>${detail.processes.length}</dd>
      </dl>
      <div class="action-row">${classificationButtons("destination", detail.address, detail.classification)}</div>
      <div class="action-row">
        <button class="pixel-btn small-btn" data-action="approve" data-kind="destination" data-key="${esc(detail.address)}" ${detail.approved ? "disabled" : ""}>APPROVE DESTINATION</button>
        <button class="pixel-btn alt small-btn" data-action="clear-class" data-kind="destination" data-key="${esc(detail.address)}" ${detail.manual ? "" : "disabled"}>CLEAR CLASSIFICATION</button>
      </div>
    </section>
    <section class="section">
      <h3>ATTRIBUTED PROCESSES <span class="count">${detail.processes.length}</span></h3>
      <div class="entity-list">${detail.processes.map((process) => renderProcess(process)).join("") || `<div class="dim small">No owning process is currently known. The socket may be kernel-held or the process exited between samples.</div>`}</div>
    </section>
    <section class="section">
      <h3>CONNECTIONS TO THIS ADDRESS <span class="count">${connections.length}</span></h3>
      ${connectionsTable(connections.slice(0, Math.min(ui.connLimit, connections.length)))}
      ${connections.length > ui.connLimit ? `<button class="pixel-btn alt small-btn" data-action="show-more">SHOW MORE</button>` : ""}
    </section>
    <section class="section">
      <h3>RELATED NOTIFICATIONS <span class="count">${detail.notifications.length}</span></h3>
      ${notificationsBlock(detail.notifications, "No notifications for this destination.")}
    </section>
    <p class="dim small">Following an entity preserves the investigation context: this view was reached from a socket owner and links back to its executable group.</p>
  `;
}

function renderHistory(view: ViewState, ui: UiState): string {
  const compare = ui.compare;
  return `
    ${notice(ui)}
    <section class="section">
      <h3>SNAPSHOT</h3>
      <form data-form="snapshot" class="inline-form">
        <input name="name" placeholder="OPTIONAL SNAPSHOT NAME" maxlength="80" />
        <button class="pixel-btn small-btn" type="submit">CREATE SNAPSHOT</button>
      </form>
      <p class="dim small">Snapshots store the current executable, destination and listener inventory in SQLite. Comparison shows additions, removals and changed file facts against the live inventory.</p>
    </section>
    <section class="section">
      <h3>SNAPSHOTS <span class="count">${view.snapshots.length}</span></h3>
      <div class="snapshot-list">
        ${view.snapshots
          .map(
            (snapshot) => `
          <div class="snapshot-row">
            <div><b>${esc(snapshot.name)}</b><div class="dim small">${esc(snapshot.timeText)} · ${snapshot.itemCount} items</div></div>
            <button class="pixel-btn alt small-btn" data-action="compare" data-id="${snapshot.id}">COMPARE</button>
          </div>`,
          )
          .join("") || `<div class="dim small">No snapshots yet.</div>`}
      </div>
    </section>
    ${
      compare
        ? `<section class="section">
            <h3>COMPARISON: ${esc(compare.snapshot.name)}</h3>
            <p class="dim small">${compare.unchanged} unchanged · ${compare.added.length} added · ${compare.removed.length} removed · ${compare.changed.length} changed</p>
            ${snapshotItems("ADDED", compare.added)}
            ${snapshotItems("REMOVED", compare.removed)}
            ${
              compare.changed.length
                ? `<h4 class="subhead">CHANGED</h4>
                   <div class="entity-list">${compare.changed
                     .map(
                       (change) => `<div class="entity static"><span class="swatch yellow"></span><span class="name">${esc(change.label)}</span><span class="count">${esc(change.kind)}</span></div><div class="raw small">BEFORE: ${esc(change.before)}<br/>AFTER: ${esc(change.after)}</div>`,
                     )
                     .join("")}</div>`
                : ""
            }
          </section>`
        : ""
    }
    <section class="section">
      <h3>EVENT TIMELINE <span class="count">${view.events.length}</span></h3>
      <div class="event-list">
        ${view.events
          .slice(0, 100)
          .map(
            (event) => `
          <div class="event-row">
            <span class="dot ${esc(event.classification)}"></span>
            <span class="event-time mono small">${esc(event.timeText)}</span>
            <span class="event-kind small">${esc(event.kind.toUpperCase())}</span>
            <span class="event-detail">${esc(event.detail)}</span>
          </div>`,
          )
          .join("") || `<div class="dim small">No events recorded.</div>`}
      </div>
    </section>
  `;
}

function hostNetwork(view: ViewState): string {
  return `
    <section class="section">
      <h3>NETWORK INVENTORY</h3>
      <dl class="kv">
        <dt>HOSTNAME</dt><dd>${esc(view.host.hostname)}</dd>
        <dt>DNS</dt><dd>${view.host.dnsServers.length ? view.host.dnsServers.map(esc).join("<br/>") : "Unavailable"}</dd>
      </dl>
      <div class="entity-list">
        ${view.host.interfaces
          .map(
            (item) => `
          <div class="entity static">
            <span class="swatch cyan"></span>
            <span class="name">${esc(item.name)}</span>
            <span class="count mono">${esc(item.mac || "NO MAC")}</span>
          </div>
          <div class="raw small">${item.ipv4.length ? item.ipv4.map(esc).join(" · ") : "No IPv4 address"}${item.gateways.length ? ` · GW ${item.gateways.map(esc).join(", ")}` : ""}</div>`,
          )
          .join("") || `<div class="dim small">GetAdaptersInfo returned no adapters.</div>`}
      </div>
    </section>
  `;
}

function groupList(groups: GroupView[]): string {
  if (groups.length === 0) {
    return `<div class="dim small">No groups match the current search and filters.</div>`;
  }
  return `<div class="entity-list">${groups
    .map(
      (group) => `
      <button class="entity" data-action="open-group" data-key="${esc(group.key)}">
        <span class="swatch ${esc(group.classification)}"></span>
        <span class="name">${esc(group.name)}${group.exe ? "" : " <span class=\"dim\">(unattributed)</span>"}${group.newDestinations ? ` <span class="badge cyan">${group.newDestinations} NEW</span>` : ""}</span>
        <span class="count">${group.connectionCount} · ${group.processCount}p</span>
      </button>`,
    )
    .join("")}
  </div>`;
}

function processList(processes: ProcessCardView[]): string {
  if (processes.length === 0) {
    return `<div class="dim small">No process instances match the current search.</div>`;
  }
  return `<div class="entity-list">${processes
    .map(
      (process) => `
      <button class="entity ${process.alive ? "" : "observed"}" data-action="open-process" data-key="${esc(process.key)}">
        <span class="swatch ${esc(process.classification)}"></span>
        <span class="name">${esc(process.name)} <span class="dim mono">PID ${process.pid}</span>${
          process.manual ? ` <span class="badge grey">OPERATOR</span>` : ""
        }${process.alive ? "" : ` <span class="badge yellow">NOT CURRENT</span>`}</span>
        <span class="count">${process.alive ? `${process.connectionCount} · ${process.cpuPercent.toFixed(1)}%` : esc(process.lastSeenText ?? "UNAVAILABLE")}</span>
      </button>`,
    )
    .join("")}
  </div>`;
}

function renderProcess(process: ProcessView): string {
  return `
    <div class="process-card">
      <div class="process-head">
        <span class="swatch ${process.elevated ? "orange" : "cyan"}"></span>
        <b>${esc(process.name)}</b>
        <span class="mono dim small">PID ${process.pid}</span>
        <span class="mono dim small">${process.connectionCount} sockets</span>
        ${classBadge(process.classification)}
        ${process.manual ? `<span class="badge grey">OPERATOR</span>` : ""}
      </div>
      <dl class="kv small">
        <dt>PARENT</dt><dd>${esc(process.parentName ?? `PID ${process.parentPid} (not in current snapshot)`)} ${process.parentAlive ? "" : `<span class="dim">· parent exited</span>`}</dd>
        <dt>USER</dt><dd>${esc(process.user ?? "Unavailable")}</dd>
        <dt>CREATED</dt><dd>${esc(process.created ?? "Unavailable")}</dd>
        <dt>IDENTITY</dt><dd>${esc(process.identityQuality)}</dd>
        <dt>SIGNATURE</dt><dd>${signatureBadge(process.signature, process.signatureError, process.enrichmentPending)}</dd>
        <dt>CPU / RAM</dt><dd>${process.cpuPercent.toFixed(1)}% · ${memText(process.workingSet)}</dd>
      </dl>
      <div class="action-row">
        <button class="pixel-btn alt small-btn" data-action="open-process" data-key="${esc(process.key)}">INVESTIGATE INSTANCE ▸</button>
      </div>
      <details class="raw-details">
        <summary>RAW PROCESS EVIDENCE</summary>
        <pre>${esc(
          JSON.stringify(
            {
              key: process.key,
              pid: process.pid,
              parentPid: process.parentPid,
              parentExe: process.parentExe,
              exe: process.exe,
              cmdline: process.cmdline,
              elevated: process.elevated,
              sha256: process.sha256,
              signatureError: process.signatureError,
            },
            null,
            2,
          ),
        )}</pre>
      </details>
    </div>
  `;
}

function renderProcessDetail(ui: UiState, detail: ProcessDetail): string {
  const process = detail.process;
  const connections = filteredConnections(detail.connections, ui);
  const limit = Math.min(ui.connLimit, connections.length);
  const observed = !detail.alive;
  return `
    ${notice(ui)}
    <section class="section">
      <div class="action-row">
        ${
          detail.group
            ? `<button class="pixel-btn alt small-btn" data-action="open-group" data-key="${esc(detail.group.key)}">◀ EXECUTABLE GROUP</button>`
            : ""
        }
        <button class="pixel-btn small-btn" data-action="open-region" data-key="processes">PROCESSES REGION</button>
      </div>
    </section>
    <section class="section">
      <h3>INSTANCE CLASSIFICATION</h3>
      <div class="badge-row">
        ${classBadge(process.classification)}
        ${process.manual ? `<span class="badge grey">OPERATOR CLASSIFIED</span>` : `<span class="badge grey">AUTO: ${esc(CLASS_LABEL[process.autoClassification] ?? process.autoClassification)}</span>`}
        <span class="badge ${observed ? "yellow" : "green"}">${observed ? "NOT CURRENT" : "CURRENT"}</span>
      </div>
      <div class="action-row">${classificationButtons("process", process.key, process.classification)}</div>
      <div class="action-row">
        <button class="pixel-btn alt small-btn" data-action="clear-class" data-kind="process" data-key="${esc(process.key)}" ${process.manual ? "" : "disabled"}>CLEAR INSTANCE CLASSIFICATION</button>
      </div>
      <p class="dim small">This classification belongs to this PID + creation-time instance only. It does not change the executable group or sibling instances.</p>
    </section>
    <section class="section">
      <h3>IDENTITY</h3>
      <dl class="kv">
        <dt>PROCESS</dt><dd>${esc(process.name)}</dd>
        <dt>PID</dt><dd>${process.pid}</dd>
        <dt>INSTANCE KEY</dt><dd class="mono small wrap">${esc(process.key)}</dd>
        <dt>IDENTITY</dt><dd>${esc(process.identityQuality)}</dd>
        <dt>CREATED</dt><dd>${esc(process.created ?? "Unavailable")}</dd>
        <dt>STATUS</dt><dd>${observed ? `NOT CURRENT · last observed ${esc(detail.lastSeenText ?? "UNAVAILABLE")}` : "CURRENT SNAPSHOT"}</dd>
        <dt>EXECUTABLE</dt><dd class="wrap">${esc(process.exe ?? "Unavailable (image path not readable)")}</dd>
        <dt>GROUP</dt><dd>${
          detail.group
            ? `<button class="link" data-action="open-group" data-key="${esc(detail.group.key)}">${esc(detail.group.name)}</button>`
            : esc(process.groupName ?? process.groupKey)
        }</dd>
        <dt>PARENT</dt><dd>${esc(process.parentName ?? `PID ${process.parentPid} (not in current snapshot)`)} ${process.parentAlive ? "" : `<span class="dim">· parent exited</span>`}</dd>
        <dt>USER</dt><dd>${esc(process.user ?? "Unavailable")}</dd>
        <dt>ELEVATED</dt><dd>${process.elevated === null ? "Unavailable" : process.elevated ? "YES" : "NO"}</dd>
        <dt>CPU</dt><dd>${observed ? "UNAVAILABLE (process exited)" : `${process.cpuPercent.toFixed(1)}% of one core`}</dd>
        <dt>RAM</dt><dd>${observed ? "UNAVAILABLE (process exited)" : memText(process.workingSet)}</dd>
        <dt>SIGNATURE</dt><dd>${signatureBadge(process.signature, process.signatureError, process.enrichmentPending)}</dd>
        <dt>SHA-256</dt><dd class="mono small wrap">${esc(process.sha256 ?? "pending / unavailable")}</dd>
        <dt>CMDLINE</dt><dd class="wrap small">${esc(process.cmdline ?? "Unavailable")}</dd>
      </dl>
    </section>
    <section class="section">
      <h3>CURRENT SOCKETS FOR THIS INSTANCE <span class="count">${connections.length}</span></h3>
      ${
        observed
          ? `<div class="notice">This process is not in the current snapshot. Historical socket rows are not replayed as present state, so this section is empty by design.</div>`
          : connectionsTable(connections.slice(0, limit))
      }
      ${!observed && connections.length > limit ? `<button class="pixel-btn alt small-btn" data-action="show-more">SHOW MORE (${connections.length - limit} REMAIN)</button>` : ""}
      <p class="dim small">${esc(detail.note)}</p>
    </section>
  `;
}

function connectionsTable(connections: ConnectionView[]): string {
  if (connections.length === 0) {
    return `<div class="dim small">No connection rows match the current filters.</div>`;
  }
  return `
    <div class="table-wrap">
      <table class="grid">
        <thead><tr><th>PROTO</th><th>LOCAL</th><th>REMOTE</th><th>STATE</th><th>SCOPE</th><th>PID / OWNER</th><th>FIRST SEEN</th></tr></thead>
        <tbody>
          ${connections
            .map(
              (connection) => `
            <tr>
              <td>${esc(connection.protocol)}${connection.destinationNew ? ` <span class="badge cyan">NEW</span>` : ""}</td>
              <td class="mono">${esc(connection.local)}</td>
              <td class="mono">${connection.remote ? `<button class="link" data-action="open-dest" data-address="${esc(connection.remoteAddress ?? "")}">${esc(connection.remote)}</button>` : `<span class="dim">—</span>`}</td>
              <td>${esc(connection.state)}</td>
              <td><span class="badge ${scopeClass(connection.scope)}">${esc(connection.scope.toUpperCase())}</span></td>
              <td><span class="mono">${connection.pid}</span> <span class="dim small">${esc(connection.owner)}</span></td>
              <td class="mono small">${esc(connection.firstSeenText)}</td>
            </tr>
            <tr class="raw-row"><td colspan="7">
              <details class="raw-details">
                <summary>RAW SOCKET EVIDENCE</summary>
                <pre>${esc(
                  JSON.stringify(
                    {
                      key: connection.key,
                      protocol: connection.protocol,
                      state: connection.state,
                      local: connection.local,
                      remote: connection.remote,
                      scope: connection.scope,
                      activity: connection.activity,
                      pid: connection.pid,
                      processKey: connection.processKey,
                      attribution: connection.attribution,
                      firstSeen: connection.firstSeenText,
                      destinationFirstSeen: connection.destinationFirstSeenText,
                    },
                    null,
                    2,
                  ),
                )}</pre>
              </details>
            </td></tr>`,
            )
            .join("")}
        </tbody>
      </table>
    </div>
  `;
}

function notificationsBlock(
  notifications: import("./types").NotificationView[],
  empty: string,
): string {
  if (notifications.length === 0) return `<div class="dim small">${esc(empty)}</div>`;
  return `<div class="notify-list">${notifications
    .map(
      (notification) => `
      <div class="notify ${esc(notification.classification)}">
        <div class="notify-head">
          <span class="badge ${esc(notification.classification)}">${esc(CLASS_LABEL[notification.classification] ?? notification.classification)}</span>
          <b>${esc(notification.title)}</b>
          <span class="dim small">${esc(notification.timeText)}</span>
          ${notification.acknowledged ? `<span class="badge grey">ACK</span>` : ""}
        </div>
        <div class="notify-subject mono small">${esc(notification.subject)}</div>
        <div class="small">${esc(notification.detail)}</div>
        <details class="raw-details">
          <summary>TRIGGERING EVIDENCE</summary>
          <pre>${esc(prettyJson(notification.evidence))}</pre>
        </details>
      </div>`,
    )
    .join("")}</div>`;
}

function snapshotItems(label: string, items: import("./types").SnapshotItemView[]): string {
  if (items.length === 0) return "";
  return `<h4 class="subhead">${label} (${items.length})</h4>
    <div class="entity-list">${items
      .slice(0, 60)
      .map(
        (item) => `<div class="entity static"><span class="swatch ${item.kind === "executable" ? "cyan" : item.kind === "destination" ? "green" : "magenta"}"></span><span class="name">${esc(item.label)}</span><span class="count">${esc(item.kind)}</span></div><div class="raw small">${esc(item.detail)}</div>`,
      )
      .join("")}</div>`;
}

export function visibleGroups(view: ViewState, ui: UiState): GroupView[] {
  return filteredGroups(view, ui);
}

export function visibleProcesses(view: ViewState, ui: UiState): ProcessCardView[] {
  return filteredProcesses(view, ui);
}

function filteredProcesses(view: ViewState, ui: UiState): ProcessCardView[] {
  const search = ui.search.trim().toLowerCase();
  let processes = view.processes.filter((process) => {
    if (!search) return true;
    const haystack = [
      process.name,
      process.exe ?? "",
      process.groupKey,
      process.groupName ?? "",
      process.user ?? "",
      process.key,
      process.pid.toString(),
    ]
      .join(" ")
      .toLowerCase();
    return haystack.includes(search);
  });
  processes = [...processes];
  switch (ui.sort) {
    case "name":
      processes.sort((a, b) => a.name.localeCompare(b.name) || a.pid - b.pid);
      break;
    case "pid":
      processes.sort((a, b) => a.pid - b.pid);
      break;
    case "scope":
    case "activity":
      processes.sort(
        (a, b) =>
          Number(b.alive) - Number(a.alive) ||
          b.connectionCount - a.connectionCount ||
          a.name.localeCompare(b.name),
      );
      break;
    default:
      processes.sort(
        (a, b) =>
          Number(b.alive) - Number(a.alive) ||
          b.connectionCount - a.connectionCount ||
          a.name.localeCompare(b.name),
      );
  }
  return processes;
}

function filteredGroups(view: ViewState, ui: UiState): GroupView[] {
  const search = ui.search.trim().toLowerCase();
  let groups = view.groups.filter((group) => {
    if (search) {
      const haystack = [
        group.name,
        group.exe ?? "",
        group.key,
        group.pids.join(" "),
        group.users.join(" "),
        group.topRemotes.join(" "),
      ]
        .join(" ")
        .toLowerCase();
      if (!haystack.includes(search)) return false;
    }
    if (ui.scope !== "all") {
      if (ui.scope === "listening") {
        if (group.listening === 0) return false;
      } else if (ui.scope === "internet" && group.internet === 0) return false;
      else if (ui.scope === "lan" && group.lan === 0) return false;
      else if (ui.scope === "loopback" && group.loopback === 0) return false;
    }
    return true;
  });
  groups = [...groups];
  switch (ui.sort) {
    case "name":
      groups.sort((a, b) => a.name.localeCompare(b.name));
      break;
    case "pid":
      groups.sort((a, b) => (a.pids[0] ?? 0) - (b.pids[0] ?? 0));
      break;
    case "scope":
      groups.sort((a, b) => b.internet - a.internet || b.lan - a.lan || b.connectionCount - a.connectionCount);
      break;
    default:
      groups.sort((a, b) => b.connectionCount - a.connectionCount || b.processCount - a.processCount);
  }
  return groups;
}

function filteredConnections(connections: ConnectionView[], ui: UiState): ConnectionView[] {
  const search = ui.search.trim().toLowerCase();
  let result = connections.filter((connection) => {
    if (ui.proto !== "all" && connection.protocol.toLowerCase() !== ui.proto) return false;
    if (ui.connState !== "all") {
      if (ui.connState === "established" && connection.state !== "ESTABLISHED") return false;
      if (ui.connState === "listen" && connection.state !== "LISTEN" && connection.activity !== "bound") return false;
      if (ui.connState === "other" && (connection.state === "ESTABLISHED" || connection.state === "LISTEN" || connection.activity === "bound")) return false;
    }
    if (ui.scope !== "all") {
      if (ui.scope === "listening") {
        if (connection.activity === "active") return false;
      } else if (connection.scope !== ui.scope) {
        return false;
      }
    }
    if (search) {
      const haystack = [
        connection.local,
        connection.remote ?? "",
        connection.owner,
        connection.state,
        connection.pid.toString(),
        connection.scope,
      ]
        .join(" ")
        .toLowerCase();
      if (!haystack.includes(search)) return false;
    }
    return true;
  });
  result = [...result];
  switch (ui.sort) {
    case "name":
      result.sort((a, b) => a.owner.localeCompare(b.owner));
      break;
    case "pid":
      result.sort((a, b) => a.pid - b.pid);
      break;
    case "scope":
      result.sort((a, b) => a.scope.localeCompare(b.scope) || a.local.localeCompare(b.local));
      break;
    default:
      result.sort((a, b) => b.firstSeen - a.firstSeen);
  }
  return result;
}

function classificationButtons(kind: string, key: string, current: Classification): string {
  const classes: Classification[] = ["familiar", "new", "anomalous", "suspicious", "verified"];
  return classes
    .map(
      (value) =>
        `<button class="pixel-btn ${value === "verified" ? "danger" : value === "familiar" ? "" : "alt"} small-btn ${value === current ? "active" : ""}" data-action="classify" data-kind="${esc(kind)}" data-key="${esc(key)}" data-class="${value}">${CLASS_LABEL[value]}</button>`,
    )
    .join("");
}

function settingCheckbox(name: keyof Settings, label: string, checked: boolean): string {
  return `<label class="check"><input type="checkbox" name="${esc(name)}" ${checked ? "checked" : ""}/><span>${esc(label)}</span></label>`;
}

function classBadge(value: string): string {
  return `<span class="badge ${esc(value)}">${esc(CLASS_LABEL[value] ?? value.toUpperCase())}</span>`;
}

function signatureBadge(signature: string | null, error: string | null, pending: boolean): string {
  if (pending) return `<span class="badge yellow">VERIFYING…</span>`;
  if (error) return `<span class="badge grey">UNAVAILABLE</span> <span class="dim small">${esc(error)}</span>`;
  if (!signature) return `<span class="badge grey">UNAVAILABLE</span>`;
  const value = signature.toLowerCase();
  const cls = value === "valid" ? "green" : value === "unsigned" ? "yellow" : "orange";
  return `<span class="badge ${cls}">${esc(signature.toUpperCase())}</span>`;
}

function scopeClass(scope: string): string {
  switch (scope) {
    case "internet":
      return "cyan";
    case "lan":
      return "green";
    case "loopback":
      return "grey";
    default:
      return "yellow";
  }
}

function notice(ui: UiState): string {
  if (!ui.notice) return "";
  return `<div class="notice ${ui.notice.kind === "err" ? "severe" : ""}">${esc(ui.notice.text)}</div>`;
}

function prettyJson(value: string): string {
  try {
    return JSON.stringify(JSON.parse(value), null, 2);
  } catch {
    return value;
  }
}

function upper(value: string): string {
  return value.toUpperCase();
}

function fmtBytes(value: number): string {
  if (!Number.isFinite(value) || value <= 0) return "0 B";
  const units = ["B", "KB", "MB", "GB", "TB"];
  let size = value;
  let index = 0;
  while (size >= 1024 && index < units.length - 1) {
    size /= 1024;
    index += 1;
  }
  return `${size >= 100 ? size.toFixed(0) : size.toFixed(1)} ${units[index]}`;
}

/** A process memory value of zero means the OS did not report it, not that it uses no memory. */
function memText(value: number): string {
  if (!Number.isFinite(value) || value <= 0) return "UNAVAILABLE";
  return fmtBytes(value);
}

function esc(value: string): string {
  return value
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;")
    .replace(/'/g, "&#39;");
}
