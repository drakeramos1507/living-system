import type { GroupView, ViewState } from "./types";

const W = 1280;
const H = 760;
const CLASS_COLOR: Record<string, string> = {
  familiar: "#59ff7a",
  new: "#35f0ff",
  anomalous: "#ffe14d",
  suspicious: "#ff9f1a",
  verified: "#ff3b3b",
};
const ACCENT: Record<string, string> = {
  cyan: "#35f0ff",
  green: "#59ff7a",
  magenta: "#ff2e88",
  yellow: "#ffe14d",
  orange: "#ff9f1a",
  red: "#ff3b3b",
};

interface Rect {
  x: number;
  y: number;
  w: number;
  h: number;
}

interface GroupBox {
  rect: Rect;
  group: GroupView;
}

interface Callbacks {
  onRegion(key: string): void;
  onGroup(key: string): void;
  onOverview(): void;
}

interface Point {
  x: number;
  y: number;
}

export class World {
  private canvas: HTMLCanvasElement;
  private ctx: CanvasRenderingContext2D;
  private callbacks: Callbacks;
  private view: ViewState | null = null;
  private groups: GroupView[] = [];
  private mode: "overview" | "region" = "overview";
  private region: string | null = null;
  private selectedGroup: string | null = null;
  private hover: string | null = null;
  private hoverBack = false;
  private regionRects: { rect: Rect; key: string }[] = [];
  private groupBoxes: GroupBox[] = [];
  private backRect: Rect = { x: 0, y: 0, w: 0, h: 0 };
  private camera = { zoom: 1, panX: 0, panY: 0 };
  private dragging = false;
  private dragStart: Point = { x: 0, y: 0 };
  private dragOrigin: Point = { x: 0, y: 0 };
  private moved = false;
  private cssW = 800;
  private cssH = 500;
  private dpr = 1;
  private lastDraw = 0;
  private slotKeys: (string | null)[] = Array.from({ length: 30 }, () => null);
  private slotByKey = new Map<string, number>();
  private stars: { x: number; y: number; b: number }[] = [];
  private resizeObserver: ResizeObserver;

  constructor(canvas: HTMLCanvasElement, callbacks: Callbacks) {
    this.canvas = canvas;
    const context = canvas.getContext("2d", { alpha: false });
    if (!context) throw new Error("Canvas 2D is unavailable");
    this.ctx = context;
    this.callbacks = callbacks;
    for (let index = 0; index < 90; index += 1) {
      this.stars.push({
        x: (index * 197) % 1280,
        y: (index * 311) % 760,
        b: 0.1 + ((index * 7) % 10) / 55,
      });
    }
    this.resizeObserver = new ResizeObserver(() => this.resize());
    this.resizeObserver.observe(canvas.parentElement ?? canvas);
    this.resize();
    this.attach();
    this.loop(0);
  }

  update(view: ViewState) {
    this.view = view;
  }

  setGroups(groups: GroupView[]) {
    this.groups = groups;
    this.reconcileSlots();
  }

  setMode(mode: "overview" | "region", region: string | null) {
    this.mode = mode;
    this.region = region;
    this.hover = null;
    this.camera = { zoom: 1, panX: 0, panY: 0 };
    this.selectedGroup = null;
  }

  setSelected(groupKey: string | null) {
    this.selectedGroup = groupKey;
  }

  focusRegion(region: string | null) {
    this.mode = region ? "region" : "overview";
    this.region = region;
    this.camera = { zoom: 1, panX: 0, panY: 0 };
  }

  private resize() {
    const parent = this.canvas.parentElement;
    if (!parent) return;
    const rect = parent.getBoundingClientRect();
    this.cssW = Math.max(320, rect.width);
    this.cssH = Math.max(240, rect.height);
    this.dpr = Math.min(2, window.devicePixelRatio || 1);
    this.canvas.width = Math.round(this.cssW * this.dpr);
    this.canvas.height = Math.round(this.cssH * this.dpr);
    this.canvas.style.width = `${this.cssW}px`;
    this.canvas.style.height = `${this.cssH}px`;
    this.ctx.setTransform(this.dpr, 0, 0, this.dpr, 0, 0);
    this.ctx.imageSmoothingEnabled = false;
  }

  private attach() {
    this.canvas.addEventListener("pointermove", (event) => this.pointerMove(event));
    this.canvas.addEventListener("pointerdown", (event) => this.pointerDown(event));
    this.canvas.addEventListener("pointerup", (event) => this.pointerUp(event));
    this.canvas.addEventListener("pointerleave", () => {
      this.hover = null;
      this.hoverBack = false;
      this.dragging = false;
    });
    this.canvas.addEventListener("wheel", (event) => this.wheel(event), { passive: false });
    this.canvas.addEventListener("contextmenu", (event) => event.preventDefault());
  }

  private local(event: PointerEvent | WheelEvent): Point {
    const rect = this.canvas.getBoundingClientRect();
    return { x: event.clientX - rect.left, y: event.clientY - rect.top };
  }

  private pointerMove(event: PointerEvent) {
    const point = this.local(event);
    if (this.dragging) {
      const dx = point.x - this.dragStart.x;
      const dy = point.y - this.dragStart.y;
      if (Math.abs(dx) + Math.abs(dy) > 4) this.moved = true;
      this.camera.panX = this.dragOrigin.x + dx;
      this.camera.panY = this.dragOrigin.y + dy;
      this.clampCamera();
      return;
    }
    this.hover = null;
    this.hoverBack = this.mode === "region" && inRect(point, this.backRect);
    if (this.mode === "overview") {
      const tile = this.regionRects.find((value) => inRect(point, value.rect));
      this.hover = tile ? `region:${tile.key}` : null;
    } else {
      const box = this.groupBoxes.find((value) => inRect(point, value.rect));
      this.hover = box ? box.group.key : null;
    }
    this.canvas.style.cursor = this.hover || this.hoverBack ? "pointer" : this.mode === "region" ? "grab" : "crosshair";
  }

  private pointerDown(event: PointerEvent) {
    const point = this.local(event);
    this.dragging = true;
    this.moved = false;
    this.dragStart = point;
    this.dragOrigin = { x: this.camera.panX, y: this.camera.panY };
    this.canvas.setPointerCapture(event.pointerId);
    this.canvas.style.cursor = "grabbing";
  }

  private pointerUp(event: PointerEvent) {
    const point = this.local(event);
    const wasDrag = this.moved;
    this.dragging = false;
    this.canvas.style.cursor = "crosshair";
    if (wasDrag) return;
    if (this.mode === "overview") {
      const tile = this.regionRects.find((value) => inRect(point, value.rect));
      if (tile) this.callbacks.onRegion(tile.key);
      return;
    }
    if (inRect(point, this.backRect)) {
      this.callbacks.onOverview();
      return;
    }
    const box = this.groupBoxes.find((value) => inRect(point, value.rect));
    if (box) this.callbacks.onGroup(box.group.key);
  }

  private wheel(event: WheelEvent) {
    if (this.mode !== "region" || !this.region || this.region === "history") return;
    const groupRegion = this.region === "network" || this.region === "processes";
    if (!groupRegion) return;
    event.preventDefault();
    const point = this.local(event);
    const current = this.scale();
    const world = this.screenToWorld(point.x, point.y);
    const next = Math.min(2.6, Math.max(0.6, this.camera.zoom * (event.deltaY > 0 ? 0.9 : 1.1)));
    this.camera.zoom = next;
    const nextScale = this.scale();
    this.camera.panX += (world.x - W / 2) * (current - nextScale);
    this.camera.panY += (world.y - H / 2) * (current - nextScale);
    this.clampCamera();
  }

  private scale(): number {
    return Math.min(this.cssW / W, this.cssH / H) * this.camera.zoom;
  }

  private cameraOffset(): Point {
    const scale = this.scale();
    return {
      x: (this.cssW - W * scale) / 2 + this.camera.panX,
      y: (this.cssH - H * scale) / 2 + this.camera.panY,
    };
  }

  private screenToWorld(x: number, y: number): Point {
    const scale = this.scale();
    const offset = this.cameraOffset();
    return { x: (x - offset.x) / scale, y: (y - offset.y) / scale };
  }

  private clampCamera() {
    const scale = this.scale();
    const maxX = Math.max(0, (W * scale - this.cssW) / 2 + 120);
    const maxY = Math.max(0, (H * scale - this.cssH) / 2 + 120);
    this.camera.panX = Math.min(maxX, Math.max(-maxX, this.camera.panX));
    this.camera.panY = Math.min(maxY, Math.max(-maxY, this.camera.panY));
  }

  private loop(timestamp: number) {
    window.requestAnimationFrame((value) => this.loop(value));
    if (document.hidden || !this.view) return;
    const idle = this.mode === "overview" || this.view.paused;
    const interval = idle ? 200 : 16;
    if (timestamp - this.lastDraw < interval) return;
    this.lastDraw = timestamp;
    this.draw(timestamp);
  }

  private draw(timestamp: number) {
    const ctx = this.ctx;
    ctx.setTransform(this.dpr, 0, 0, this.dpr, 0, 0);
    ctx.fillStyle = "#03060a";
    ctx.fillRect(0, 0, this.cssW, this.cssH);
    this.drawStars(ctx);
    if (!this.view) {
      this.drawBoot(ctx);
      return;
    }
    if (this.mode === "overview") {
      this.drawOverview(ctx, timestamp);
    } else {
      this.drawRegion(ctx, timestamp);
    }
    this.drawScanline(ctx);
  }

  private drawBoot(ctx: CanvasRenderingContext2D) {
    ctx.fillStyle = "#35f0ff";
    ctx.font = "700 14px Consolas, monospace";
    ctx.fillText("BOOTING OBSERVATORY…", 22, 30);
  }

  private drawStars(ctx: CanvasRenderingContext2D) {
    for (const star of this.stars) {
      ctx.fillStyle = `rgba(90, 150, 180, ${star.b})`;
      ctx.fillRect(star.x % this.cssW, star.y % this.cssH, 1, 1);
    }
    ctx.strokeStyle = "rgba(29,48,72,0.28)";
    ctx.lineWidth = 1;
    const step = 48;
    const offsetX = (this.cssW / 2) % step;
    const offsetY = (this.cssH / 2) % step;
    for (let x = offsetX; x < this.cssW; x += step) {
      ctx.beginPath();
      ctx.moveTo(x, 0);
      ctx.lineTo(x, this.cssH);
      ctx.stroke();
    }
    for (let y = offsetY; y < this.cssH; y += step) {
      ctx.beginPath();
      ctx.moveTo(0, y);
      ctx.lineTo(this.cssW, y);
      ctx.stroke();
    }
  }

  private drawOverview(ctx: CanvasRenderingContext2D, timestamp: number) {
    const view = this.view!;
    ctx.fillStyle = "#d9f6ff";
    ctx.font = "700 11px Consolas, monospace";
    ctx.fillText("LEVEL 1 // COMPUTER OVERVIEW", 20, 24);
    ctx.fillStyle = "#6f8aa6";
    ctx.font = "10px Consolas, monospace";
    ctx.fillText("SELECT A REGION. EIGHT REGIONS SHARE ONE DATA MODEL.", 20, 40);
    ctx.textAlign = "right";
    ctx.fillText(`UPDATED ${new Date(view.generatedAt).toLocaleTimeString()}`, this.cssW - 20, 24);
    ctx.textAlign = "left";

    const margin = 20;
    const top = 58;
    const gap = 14;
    const bottom = 26;
    const cols = this.cssW > 900 ? 4 : 2;
    const rows = Math.ceil(view.regions.length / cols);
    const tileW = (this.cssW - margin * 2 - gap * (cols - 1)) / cols;
    const tileH = (this.cssH - top - bottom - gap * (rows - 1)) / rows;
    this.regionRects = [];
    view.regions.forEach((region, index) => {
      const col = index % cols;
      const row = Math.floor(index / cols);
      const rect = {
        x: margin + col * (tileW + gap),
        y: top + row * (tileH + gap),
        w: tileW,
        h: tileH,
      };
      const hovered = this.hover === `region:${region.key}`;
      const accent = ACCENT[region.accent] ?? "#35f0ff";
      const planned = region.status === "planned";
      ctx.fillStyle = planned ? "#060a10" : "#08101c";
      ctx.fillRect(rect.x, rect.y, rect.w, rect.h);
      ctx.strokeStyle = hovered ? accent : planned ? "#1a2432" : "#1d3048";
      ctx.lineWidth = hovered ? 2 : 1;
      ctx.strokeRect(rect.x + 0.5, rect.y + 0.5, rect.w - 1, rect.h - 1);
      if (hovered) {
        ctx.strokeStyle = accent;
        ctx.globalAlpha = 0.25;
        ctx.strokeRect(rect.x - 2.5, rect.y - 2.5, rect.w + 5, rect.h + 5);
        ctx.globalAlpha = 1;
      }
      if (planned) this.hatch(ctx, rect, "#101a26");
      this.drawRegionGlyph(ctx, region.key, rect.x + rect.w - 74, rect.y + 20, planned ? "#1b2a3c" : accent, timestamp);

      ctx.fillStyle = planned ? "#44566a" : "#d9f6ff";
      ctx.font = "700 12px Consolas, monospace";
      ctx.fillText(region.name, rect.x + 12, rect.y + 22);
      const tag = region.status === "active" ? "ACTIVE" : region.status === "partial" ? "PARTIAL" : "NO TELEMETRY";
      ctx.font = "9px Consolas, monospace";
      ctx.fillStyle = planned ? "#334454" : accent;
      ctx.textAlign = "right";
      ctx.fillText(tag, rect.x + rect.w - 12, rect.y + 22);
      ctx.textAlign = "left";

      ctx.fillStyle = planned ? "#3d5165" : accent;
      ctx.font = "700 30px Consolas, monospace";
      ctx.fillText(planned ? "—" : String(region.count), rect.x + 12, rect.y + Math.min(84, rect.h - 58));
      if (!planned) {
        ctx.fillStyle = "#d9f6ff";
        ctx.font = "10px Consolas, monospace";
        const headline = this.wrap(ctx, region.headline, rect.w - 100, 2);
        headline.forEach((line, lineIndex) => {
          ctx.fillText(line, rect.x + 12, rect.y + Math.min(108, rect.h - 38) + lineIndex * 12);
        });
        ctx.fillStyle = "#6f8aa6";
        ctx.font = "9px Consolas, monospace";
        const detail = this.wrap(ctx, region.detail, rect.w - 24, 2);
        detail.forEach((line, lineIndex) => {
          ctx.fillText(line, rect.x + 12, rect.y + rect.h - 28 + lineIndex * 10);
        });
      } else {
        ctx.fillStyle = "#3d5165";
        ctx.font = "9px Consolas, monospace";
        ctx.fillText("NOT COLLECTED IN MILESTONE 1", rect.x + 12, rect.y + rect.h - 24);
      }
      if (region.status === "partial") {
        ctx.fillStyle = "#ff2e88";
        ctx.fillRect(rect.x + 12, rect.y + rect.h - 12, Math.max(18, rect.w * 0.22), 2);
      }
      this.regionRects.push({ rect, key: region.key });
    });
  }

  private drawRegion(ctx: CanvasRenderingContext2D, timestamp: number) {
    const view = this.view!;
    const region = view.regions.find((value) => value.key === this.region);
    if (!region) {
      this.callbacks.onOverview();
      return;
    }
    const accent = ACCENT[region.accent] ?? "#35f0ff";
    this.drawRegionHeader(ctx, region.name, region.status, accent);

    if (region.key === "network" || region.key === "processes") {
      this.drawGroupWorld(ctx, region.key, timestamp);
    } else if (region.key === "history") {
      this.drawHistory(ctx);
    } else if (region.key === "perimeter" && region.count > 0) {
      this.drawPerimeter(ctx, region);
    } else {
      this.drawPlanned(ctx, region.name, region.detail);
    }
  }

  private drawRegionHeader(ctx: CanvasRenderingContext2D, name: string, status: string, accent: string) {
    this.backRect = { x: 16, y: 14, w: 128, h: 24 };
    ctx.fillStyle = "#08101c";
    ctx.fillRect(this.backRect.x, this.backRect.y, this.backRect.w, this.backRect.h);
    ctx.strokeStyle = this.hoverBack ? "#35f0ff" : "#1d3048";
    ctx.strokeRect(this.backRect.x + 0.5, this.backRect.y + 0.5, this.backRect.w - 1, this.backRect.h - 1);
    ctx.fillStyle = this.hoverBack ? "#35f0ff" : "#6f8aa6";
    ctx.font = "10px Consolas, monospace";
    ctx.fillText("◀ OVERVIEW", this.backRect.x + 9, this.backRect.y + 16);
    ctx.fillStyle = accent;
    ctx.font = "700 13px Consolas, monospace";
    ctx.fillText(`${name} // LEVEL 2`, 160, 30);
    ctx.fillStyle = "#6f8aa6";
    ctx.font = "9px Consolas, monospace";
    ctx.fillText(status === "planned" ? "NO TELEMETRY" : "GROUPED ENTITIES / SEMANTIC ZOOM", this.cssW - 20, 30);
    ctx.textAlign = "right";
    ctx.fillText("DRAG PAN · WHEEL ZOOM · CLICK INSPECT", this.cssW - 20, 46);
    ctx.textAlign = "left";
  }

  private drawGroupWorld(ctx: CanvasRenderingContext2D, region: string, timestamp: number) {
    const offset = this.cameraOffset();
    const scale = this.scale();
    ctx.save();
    ctx.translate(offset.x, offset.y);
    ctx.scale(scale, scale);
    ctx.strokeStyle = "rgba(29,48,72,0.6)";
    ctx.strokeRect(0, 0, W, H);
    ctx.fillStyle = "rgba(8,16,28,0.65)";
    ctx.fillRect(0, 0, W, H);

    const visible = this.groups.slice(0, 30);
    this.groupBoxes = [];
    const selectedGroup = this.groups.find((value) => value.key === this.selectedGroup);
    for (const group of visible) {
      const slot = this.slotFor(group.key);
      if (slot === null) continue;
      const col = slot % 6;
      const row = Math.floor(slot / 6);
      const rect = { x: 40 + col * 200, y: 60 + row * 128, w: 176, h: 108 };
      this.drawGroupCard(ctx, group, rect, timestamp, region === "network");
      const screenRect = {
        x: offset.x + rect.x * scale,
        y: offset.y + rect.y * scale,
        w: rect.w * scale,
        h: rect.h * scale,
      };
      this.groupBoxes.push({ rect: screenRect, group });
    }

    if (region === "network" && selectedGroup) {
      const slot = this.slotByKey.get(selectedGroup.key);
      if (slot !== undefined) {
        const col = slot % 6;
        const row = Math.floor(slot / 6);
        const x = 40 + col * 200 + 176;
        const y = 60 + row * 128 + 54;
        this.drawFlow(ctx, x, y, selectedGroup, timestamp);
      }
    }

    const hidden = this.groups.length - visible.length;
    ctx.fillStyle = "#6f8aa6";
    ctx.font = "10px Consolas, monospace";
    ctx.fillText(
      hidden > 0
        ? `SHOWING 30 OF ${this.groups.length} GROUPS · ${hidden} MORE IN THE INSPECTOR LIST`
        : `${this.groups.length} GROUPS · STABLE POSITIONS · LEVEL 2`,
      40,
      H - 18,
    );
    if (region === "network") {
      ctx.fillStyle = "#4a6076";
      ctx.font = "9px Consolas, monospace";
      ctx.fillText("FLOW LINES ARE AGGREGATED OBSERVED SOCKETS, NOT PACKET CAPTURE", 40, H - 34);
    }
    ctx.restore();
  }

  private drawGroupCard(
    ctx: CanvasRenderingContext2D,
    group: GroupView,
    rect: Rect,
    timestamp: number,
    network: boolean,
  ) {
    const color = CLASS_COLOR[group.classification] ?? "#59ff7a";
    const selected = group.key === this.selectedGroup;
    const hovered = group.key === this.hover;
    ctx.fillStyle = selected ? "#130a1c" : "#080f19";
    ctx.fillRect(rect.x, rect.y, rect.w, rect.h);
    ctx.strokeStyle = selected ? "#ff2e88" : hovered ? "#35f0ff" : `${color}66`;
    ctx.lineWidth = selected ? 2 : 1;
    ctx.strokeRect(rect.x + 0.5, rect.y + 0.5, rect.w - 1, rect.h - 1);

    ctx.fillStyle = color;
    ctx.fillRect(rect.x, rect.y, rect.w, 2);
    if (group.newDestinations > 0) {
      const pulse = Math.floor(timestamp / 500) % 2 === 0;
      ctx.fillStyle = pulse ? "#35f0ff" : "#1a8fa0";
      ctx.fillRect(rect.x + rect.w - 9, rect.y + 8, 4, 4);
    }

    this.drawCreature(ctx, rect.x + 10, rect.y + 20, color, timestamp, group.key);
    ctx.fillStyle = "#d9f6ff";
    ctx.font = "700 11px Consolas, monospace";
    const name = this.truncate(ctx, group.name, rect.w - 64);
    ctx.fillText(name, rect.x + 42, rect.y + 24);
    ctx.fillStyle = "#6f8aa6";
    ctx.font = "8px Consolas, monospace";
    const subtitle = group.pids.length
      ? `PID ${group.pids.slice(0, 3).join(",")}${group.pids.length > 3 ? "…" : ""}`
      : group.exe
        ? "PROCESS GROUP"
        : "NO OWNING PROCESS";
    ctx.fillText(this.truncate(ctx, subtitle, rect.w - 54), rect.x + 42, rect.y + 38);

    ctx.fillStyle = color;
    ctx.font = "700 22px Consolas, monospace";
    ctx.fillText(String(group.connectionCount), rect.x + 10, rect.y + 72);
    ctx.fillStyle = "#6f8aa6";
    ctx.font = "8px Consolas, monospace";
    ctx.fillText("SOCKETS", rect.x + 10, rect.y + 83);

    const barX = rect.x + 78;
    const barW = rect.w - 88;
    const total = Math.max(1, group.internet + group.lan + group.loopback);
    const segments: [number, string][] = [
      [group.internet, "#35f0ff"],
      [group.lan, "#59ff7a"],
      [group.loopback, "#4a6076"],
    ];
    let cursor = barX;
    segments.forEach(([value, segment]) => {
      const width = (value / total) * barW;
      if (width > 0) {
        ctx.fillStyle = segment;
        ctx.fillRect(cursor, rect.y + 64, Math.max(1, width), 4);
        cursor += width;
      }
    });
    ctx.fillStyle = "#9fc6d8";
    ctx.font = "8px Consolas, monospace";
    ctx.fillText(`NET ${group.internet}  LAN ${group.lan}  LOOP ${group.loopback}`, barX, rect.y + 58);
    ctx.fillStyle = "#6f8aa6";
    ctx.fillText(
      network
        ? `${group.listening} LISTEN/BOUND · ${group.processCount} PROC`
        : `CPU ${group.cpuPercent.toFixed(1)}% · ${(group.workingSet / (1024 * 1024)).toFixed(0)} MB`,
      barX,
      rect.y + 80,
    );
    if (network) {
      const cpuWidth = Math.min(1, group.cpuPercent / 20) * barW;
      ctx.fillStyle = "#1a2a3a";
      ctx.fillRect(barX, rect.y + 88, barW, 3);
      ctx.fillStyle = "#ff2e88";
      ctx.fillRect(barX, rect.y + 88, cpuWidth, 3);
    } else {
      const cpuWidth = Math.min(1, group.cpuPercent / 20) * barW;
      ctx.fillStyle = "#1a2a3a";
      ctx.fillRect(barX, rect.y + 88, barW, 3);
      ctx.fillStyle = group.cpuPercent > 10 ? "#ffe14d" : "#35f0ff";
      ctx.fillRect(barX, rect.y + 88, cpuWidth, 3);
    }
    if (group.enrichmentPending) {
      ctx.fillStyle = "#ffe14d";
      ctx.font = "7px Consolas, monospace";
      ctx.fillText("SIG…", rect.x + rect.w - 32, rect.y + rect.h - 6);
    } else if (group.signature && group.signature !== "Valid") {
      ctx.fillStyle = group.signature === "Unsigned" ? "#ffe14d" : "#ff9f1a";
      ctx.font = "7px Consolas, monospace";
      ctx.textAlign = "right";
      ctx.fillText(this.truncate(ctx, group.signature.toUpperCase(), 22), rect.x + rect.w - 6, rect.y + rect.h - 6);
      ctx.textAlign = "left";
    }
  }

  private drawCreature(
    ctx: CanvasRenderingContext2D,
    x: number,
    y: number,
    color: string,
    timestamp: number,
    key: string,
  ) {
    const frame = Math.floor(timestamp / 125) % 2;
    const seed = hash(key) % 3;
    ctx.fillStyle = color;
    if (seed === 0) {
      ctx.fillRect(x + 4, y + 4, 16, 12);
      ctx.fillRect(x + 2, y + 8, 2, 4);
      ctx.fillRect(x + 20, y + 8, 2, 4);
      ctx.fillRect(x + 6, y + 16, 3, frame ? 4 : 2);
      ctx.fillRect(x + 15, y + 16, 3, frame ? 2 : 4);
      ctx.fillStyle = "#03060a";
      ctx.fillRect(x + 8, y + 8, 2, 2);
      ctx.fillRect(x + 14, y + 8, 2, 2);
    } else if (seed === 1) {
      ctx.fillRect(x + 3, y + 3, 18, 14);
      ctx.fillRect(x + 6, y + 1, 12, 2);
      ctx.fillRect(x + 7, y + 17, 2, 3);
      ctx.fillRect(x + 15, y + 17, 2, 3);
      ctx.fillStyle = "#03060a";
      ctx.fillRect(x + 7, y + 8, 3, 3);
      ctx.fillRect(x + 14, y + 8, 3, 3);
      ctx.fillStyle = color;
      if (frame === 0) ctx.fillRect(x + 22, y + 6, 3, 8);
    } else {
      ctx.fillRect(x + 5, y + 2, 14, 16);
      ctx.fillRect(x + 2, y + 6, 3, 6);
      ctx.fillRect(x + 19, y + 6, 3, 6);
      ctx.fillRect(x + 7, y + 18, 2, 3);
      ctx.fillRect(x + 15, y + 18, 2, 3);
      ctx.fillStyle = "#03060a";
      ctx.fillRect(x + 8, y + 7, 2, 3);
      ctx.fillRect(x + 14, y + 7, 2, 3);
      ctx.fillRect(x + 9, y + 12, 6, 1);
    }
  }

  private drawFlow(ctx: CanvasRenderingContext2D, x: number, y: number, group: GroupView, timestamp: number) {
    const targetX = 1190;
    const targetY = y;
    ctx.strokeStyle = "#35f0ff44";
    ctx.setLineDash([3, 3]);
    ctx.beginPath();
    ctx.moveTo(x, y);
    ctx.lineTo(targetX, targetY);
    ctx.stroke();
    ctx.setLineDash([]);
    const count = Math.min(8, group.internet + group.lan);
    for (let index = 0; index < count; index += 1) {
      const phase = ((timestamp / 1400 + index / Math.max(1, count)) % 1 + 1) % 1;
      const px = x + (targetX - x) * phase;
      ctx.fillStyle = index < group.internet ? "#35f0ff" : "#59ff7a";
      ctx.fillRect(px, y - 1, 3, 2);
    }
    ctx.fillStyle = "#0b1220";
    ctx.fillRect(targetX + 8, targetY - 32, 74, 64);
    ctx.strokeStyle = "#1d3048";
    ctx.strokeRect(targetX + 8.5, targetY - 31.5, 73, 63);
    ctx.fillStyle = "#35f0ff";
    ctx.font = "700 9px Consolas, monospace";
    ctx.fillText("REMOTE", targetX + 16, targetY - 18);
    ctx.fillStyle = "#6f8aa6";
    ctx.font = "8px Consolas, monospace";
    ctx.fillText(`${group.internet} NET`, targetX + 16, targetY - 4);
    ctx.fillText(`${group.lan} LAN`, targetX + 16, targetY + 8);
    ctx.fillText("AGGREGATE", targetX + 16, targetY + 24);
  }

  private drawHistory(ctx: CanvasRenderingContext2D) {
    const view = this.view!;
    ctx.fillStyle = "#d9f6ff";
    ctx.font = "700 11px Consolas, monospace";
    ctx.fillText("TIMELINE // RECORDED EVENTS ONLY", 24, 76);
    ctx.fillStyle = "#6f8aa6";
    ctx.font = "9px Consolas, monospace";
    ctx.fillText("NOTHING IS FABRICATED. EVENTS BELOW ARE STORED SQLITE ROWS.", 24, 90);
    const events = view.events.slice(0, 26);
    const left = 60;
    const right = this.cssW - 60;
    const y = 150;
    ctx.strokeStyle = "#1d3048";
    ctx.beginPath();
    ctx.moveTo(left, y);
    ctx.lineTo(right, y);
    ctx.stroke();
    events.forEach((event, index) => {
      const x = events.length <= 1 ? left : left + ((right - left) * index) / (events.length - 1);
      const color = CLASS_COLOR[event.classification] ?? "#35f0ff";
      ctx.fillStyle = color;
      const height = 8 + (index % 4) * 6;
      ctx.fillRect(x - 1, y - height, 3, height + 3);
      ctx.fillStyle = "#6f8aa6";
      ctx.font = "7px Consolas, monospace";
      if (index % 2 === 0) {
        ctx.save();
        ctx.translate(x + 2, y + 12);
        ctx.rotate(-Math.PI / 4);
        ctx.fillText(event.kind.toUpperCase(), 0, 0);
        ctx.restore();
      }
    });
    ctx.fillStyle = "#d9f6ff";
    ctx.font = "700 10px Consolas, monospace";
    ctx.fillText("SNAPSHOTS", 24, 250);
    view.snapshots.slice(0, 5).forEach((snapshot, index) => {
      const x = 24 + (index % 5) * 200;
      const boxY = 266;
      ctx.fillStyle = "#08101c";
      ctx.fillRect(x, boxY, 184, 58);
      ctx.strokeStyle = "#2a1830";
      ctx.strokeRect(x + 0.5, boxY + 0.5, 183, 57);
      ctx.fillStyle = "#ff2e88";
      ctx.font = "700 9px Consolas, monospace";
      ctx.fillText(this.truncate(ctx, snapshot.name, 24), x + 8, boxY + 18);
      ctx.fillStyle = "#6f8aa6";
      ctx.font = "8px Consolas, monospace";
      ctx.fillText(`${snapshot.itemCount} ITEMS`, x + 8, boxY + 34);
      ctx.fillText(new Date(snapshot.ts).toLocaleString(), x + 8, boxY + 48);
    });
    ctx.fillStyle = "#4a6076";
    ctx.font = "9px Consolas, monospace";
    ctx.fillText("OPEN THE HISTORY INSPECTOR TO CREATE OR COMPARE SNAPSHOTS.", 24, 360);
  }

  private drawPerimeter(ctx: CanvasRenderingContext2D, region: { count: number; detail: string }) {
    ctx.fillStyle = "#d9f6ff";
    ctx.font = "700 12px Consolas, monospace";
    ctx.fillText(`${region.count} NETWORK INTERFACES INVENTORIED`, 24, 88);
    ctx.fillStyle = "#6f8aa6";
    ctx.font = "10px Consolas, monospace";
    this.wrap(ctx, region.detail, this.cssW - 48, 4).forEach((line, index) => {
      ctx.fillText(line, 24, 112 + index * 14);
    });
    ctx.strokeStyle = "#35f0ff";
    ctx.lineWidth = 2;
    ctx.beginPath();
    ctx.moveTo(this.cssW / 2, 180);
    ctx.lineTo(this.cssW / 2 - 90, 260);
    ctx.lineTo(this.cssW / 2 - 52, 330);
    ctx.lineTo(this.cssW / 2, 380);
    ctx.lineTo(this.cssW / 2 + 52, 330);
    ctx.lineTo(this.cssW / 2 + 90, 260);
    ctx.closePath();
    ctx.stroke();
    ctx.fillStyle = "#35f0ff22";
    ctx.fill();
    ctx.fillStyle = "#35f0ff";
    ctx.font = "700 10px Consolas, monospace";
    ctx.textAlign = "center";
    ctx.fillText("FIREWALL TELEMETRY", this.cssW / 2, 280);
    ctx.fillText("NOT COLLECTED", this.cssW / 2, 298);
    ctx.textAlign = "left";
  }

  private drawPlanned(ctx: CanvasRenderingContext2D, name: string, detail: string) {
    ctx.textAlign = "center";
    ctx.fillStyle = "#1b2a3c";
    ctx.font = "700 46px Consolas, monospace";
    ctx.fillText(name, this.cssW / 2, this.cssH / 2 - 20);
    ctx.fillStyle = "#ff2e88";
    ctx.font = "700 12px Consolas, monospace";
    ctx.fillText("NO TELEMETRY / NOT IMPLEMENTED", this.cssW / 2, this.cssH / 2 + 10);
    ctx.fillStyle = "#6f8aa6";
    ctx.font = "10px Consolas, monospace";
    this.wrap(ctx, detail, Math.min(560, this.cssW - 100), 5).forEach((line, index) => {
      ctx.fillText(line, this.cssW / 2, this.cssH / 2 + 40 + index * 15);
    });
    ctx.textAlign = "left";
  }

  private drawRegionGlyph(
    ctx: CanvasRenderingContext2D,
    key: string,
    x: number,
    y: number,
    color: string,
    timestamp: number,
  ) {
    ctx.save();
    ctx.translate(x, y);
    ctx.fillStyle = color;
    ctx.strokeStyle = color;
    ctx.lineWidth = 1;
    const pulse = Math.floor(timestamp / 500) % 2;
    if (key === "network") {
      const nodes = [
        [6, 18],
        [30, 4],
        [52, 24],
        [24, 44],
        [60, 48],
      ];
      ctx.globalAlpha = 0.5;
      ctx.beginPath();
      ctx.moveTo(nodes[0][0], nodes[0][1]);
      ctx.lineTo(nodes[1][0], nodes[1][1]);
      ctx.lineTo(nodes[2][0], nodes[2][1]);
      ctx.moveTo(nodes[1][0], nodes[1][1]);
      ctx.lineTo(nodes[3][0], nodes[3][1]);
      ctx.lineTo(nodes[4][0], nodes[4][1]);
      ctx.stroke();
      ctx.globalAlpha = 1;
      nodes.forEach(([nx, ny], index) => {
        ctx.fillRect(nx - 2, ny - 2, 5, 5);
        if (pulse === index % 2) {
          ctx.globalAlpha = 0.35;
          ctx.fillRect(nx - 4, ny - 4, 9, 9);
          ctx.globalAlpha = 1;
        }
      });
    } else if (key === "processes") {
      for (let index = 0; index < 3; index += 1) {
        const px = 8 + index * 18;
        const py = 18 + (index % 2) * 8;
        ctx.fillRect(px, py, 12, 12);
        ctx.fillStyle = "#03060a";
        ctx.fillRect(px + 3, py + 4, 2, 2);
        ctx.fillRect(px + 8, py + 4, 2, 2);
        ctx.fillStyle = color;
        ctx.fillRect(px + 2, py + 14, 2, pulse === index % 2 ? 4 : 2);
      }
    } else if (key === "registry") {
      for (let row = 0; row < 3; row += 1) {
        ctx.fillRect(6, 8 + row * 14, 54, 8);
        ctx.fillStyle = "#08101c";
        ctx.fillRect(10 + row * 6, 10 + row * 14, 16, 4);
        ctx.fillStyle = color;
      }
    } else if (key === "files") {
      ctx.fillRect(6, 16, 22, 28);
      ctx.fillRect(16, 10, 22, 34);
      ctx.fillRect(32, 20, 24, 24);
      ctx.fillStyle = "#08101c";
      ctx.fillRect(10, 22, 12, 2);
      ctx.fillRect(20, 16, 12, 2);
    } else if (key === "identity") {
      ctx.fillRect(10, 12, 32, 32);
      ctx.fillStyle = "#08101c";
      ctx.fillRect(20, 22, 12, 12);
      ctx.fillStyle = color;
      ctx.fillRect(16, 44, 30, 4);
      ctx.fillRect(44, 14, 4, 24);
      ctx.fillRect(40, 38, 12, 4);
    } else if (key === "services") {
      for (let index = 0; index < 3; index += 1) {
        const cx = 16 + index * 20;
        const cy = 26 + (index % 2) * 10;
        ctx.fillRect(cx, cy, 12, 12);
        ctx.fillRect(cx - 3, cy + 4, 18, 4);
        ctx.fillRect(cx + 4, cy - 3, 4, 18);
      }
    } else if (key === "perimeter") {
      ctx.beginPath();
      ctx.moveTo(34, 6);
      ctx.lineTo(58, 18);
      ctx.lineTo(52, 42);
      ctx.lineTo(34, 54);
      ctx.lineTo(16, 42);
      ctx.lineTo(10, 18);
      ctx.closePath();
      ctx.globalAlpha = 0.25;
      ctx.fill();
      ctx.globalAlpha = 1;
      ctx.stroke();
      ctx.fillRect(32, 20, 4, 16);
    } else if (key === "history") {
      ctx.fillRect(6, 30, 56, 2);
      for (let index = 0; index < 5; index += 1) {
        ctx.fillRect(10 + index * 11, 20 + (index % 3) * 4, 3, 12);
      }
    }
    ctx.restore();
  }

  private slotFor(key: string): number | null {
    const existing = this.slotByKey.get(key);
    if (existing !== undefined) return existing;
    const start = hash(key) % this.slotKeys.length;
    for (let index = 0; index < this.slotKeys.length; index += 1) {
      const slot = (start + index) % this.slotKeys.length;
      if (this.slotKeys[slot] === null) {
        this.slotKeys[slot] = key;
        this.slotByKey.set(key, slot);
        return slot;
      }
    }
    return null;
  }

  private reconcileSlots() {
    const live = new Set(this.groups.map((group) => group.key));
    for (let index = 0; index < this.slotKeys.length; index += 1) {
      const key = this.slotKeys[index];
      if (key !== null && !live.has(key)) {
        this.slotKeys[index] = null;
        this.slotByKey.delete(key);
      }
    }
  }

  private hatch(ctx: CanvasRenderingContext2D, rect: Rect, color: string) {
    ctx.save();
    ctx.beginPath();
    ctx.rect(rect.x, rect.y, rect.w, rect.h);
    ctx.clip();
    ctx.strokeStyle = color;
    ctx.lineWidth = 1;
    for (let x = rect.x - rect.h; x < rect.x + rect.w; x += 12) {
      ctx.beginPath();
      ctx.moveTo(x, rect.y + rect.h);
      ctx.lineTo(x + rect.h, rect.y);
      ctx.stroke();
    }
    ctx.restore();
  }

  private drawScanline(ctx: CanvasRenderingContext2D) {
    ctx.fillStyle = "rgba(0,0,0,0.12)";
    for (let y = 0; y < this.cssH; y += 4) {
      ctx.fillRect(0, y, this.cssW, 1);
    }
  }

  private truncate(ctx: CanvasRenderingContext2D, value: string, width: number): string {
    if (ctx.measureText(value).width <= width) return value;
    let text = value;
    while (text.length > 1 && ctx.measureText(`${text}…`).width > width) {
      text = text.slice(0, -1);
    }
    return `${text}…`;
  }

  private wrap(ctx: CanvasRenderingContext2D, value: string, width: number, maxLines: number): string[] {
    const words = value.split(/\s+/);
    const lines: string[] = [];
    let line = "";
    for (const word of words) {
      const candidate = line ? `${line} ${word}` : word;
      if (ctx.measureText(candidate).width > width && line) {
        lines.push(line);
        line = word;
        if (lines.length === maxLines) break;
      } else {
        line = candidate;
      }
    }
    if (lines.length < maxLines && line) lines.push(line);
    return lines.length ? lines : [""];
  }
}

function hash(value: string): number {
  let result = 2166136261;
  for (let index = 0; index < value.length; index += 1) {
    result ^= value.charCodeAt(index);
    result = Math.imul(result, 16777619);
  }
  return result >>> 0;
}

function inRect(point: Point, rect: Rect): boolean {
  return point.x >= rect.x && point.y >= rect.y && point.x <= rect.x + rect.w && point.y <= rect.y + rect.h;
}
