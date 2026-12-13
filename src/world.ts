import type { GroupView, ProcessCardView, ViewState } from "./types";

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

const MARGIN = 18;
const HEADER = 68;
// Bottom space stays clear for the HTML hint and colour legend that sit over
// the canvas, so canvas cards never paint underneath their text.
const FOOTER = 52;
const GAP = 12;
const CARD_H = 150;
const MIN_ZOOM = 0.75;
const MAX_ZOOM = 1.6;

interface Rect {
  x: number;
  y: number;
  w: number;
  h: number;
}

type EntityKind = "group" | "process";

interface CardHit {
  rect: Rect;
  kind: EntityKind;
  key: string;
}

interface Callbacks {
  onRegion(key: string): void;
  onGroup(key: string): void;
  onProcess(key: string): void;
  onOverview(): void;
}

interface Point {
  x: number;
  y: number;
}

interface Layout {
  items: number;
  w: number;
  h: number;
  cols: number;
  rows: number;
  contentH: number;
  maxScroll: number;
}

export class World {
  private canvas: HTMLCanvasElement;
  private ctx: CanvasRenderingContext2D;
  private callbacks: Callbacks;
  private view: ViewState | null = null;
  private groups: GroupView[] = [];
  private processes: ProcessCardView[] = [];
  private mode: "overview" | "region" = "overview";
  private region: string | null = null;
  private selectedGroup: string | null = null;
  private selectedProcess: string | null = null;
  private hover: { kind: EntityKind; key: string } | null = null;
  private hoverBack = false;
  private regionRects: { rect: Rect; key: string }[] = [];
  private cards: CardHit[] = [];
  private backRect: Rect = { x: 0, y: 0, w: 0, h: 0 };
  private zoom = 1;
  private scrollY = 0;
  private dragging = false;
  private dragStart: Point = { x: 0, y: 0 };
  private dragOriginScroll = 0;
  private moved = false;
  private cssW = 800;
  private cssH = 500;
  private dpr = 1;
  private lastDraw = 0;
  private frames = 0;
  private fps = 0;
  private fpsSince = performance.now();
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
  }

  setProcesses(processes: ProcessCardView[]) {
    this.processes = processes;
  }

  setMode(mode: "overview" | "region", region: string | null) {
    this.mode = mode;
    this.region = region;
    this.hover = null;
    this.zoom = 1;
    this.scrollY = 0;
    this.selectedGroup = null;
    this.selectedProcess = null;
  }

  setSelectedGroup(groupKey: string | null) {
    this.selectedGroup = groupKey;
  }

  setSelectedProcess(processKey: string | null) {
    this.selectedProcess = processKey;
  }

  /** Scroll the card grid so the selected group is on screen without resetting zoom. */
  revealGroup(groupKey: string) {
    this.reveal(this.groups.findIndex((group) => group.key === groupKey));
  }

  /** Scroll the card grid so the selected process card is on screen. */
  revealProcess(processKey: string) {
    this.reveal(this.processes.findIndex((process) => process.key === processKey));
  }

  private reveal(index: number) {
    if (index < 0) return;
    const layout = this.layout();
    const row = Math.floor(index / layout.cols);
    this.scrollY = Math.min(layout.maxScroll, Math.max(0, row * (layout.h + GAP)));
  }

  focusRegion(region: string | null) {
    this.mode = region ? "region" : "overview";
    this.region = region;
    this.zoom = 1;
    this.scrollY = 0;
  }

  /** Ctrl+0: back to the default card scale and the start of the list. */
  resetZoom() {
    this.zoom = 1;
    this.scrollY = 0;
  }

  /** Renderer draw rate, measured from completed draws rather than assumed. */
  getFps(): number {
    return this.fps;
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

  private entityRegion(): boolean {
    return (
      this.mode === "region" && (this.region === "network" || this.region === "processes")
    );
  }

  private layout(): Layout {
    const items = this.region === "processes" ? this.processes.length : this.groups.length;
    const h = CARD_H * this.zoom;
    const minW = 240 * this.zoom;
    const cols = Math.max(
      1,
      Math.floor((this.cssW - MARGIN * 2 + GAP) / (minW + GAP)),
    );
    // Stretch cards to use the available width, but do not let a single column
    // become an absurdly wide billboard on a very wide canvas.
    const available = this.cssW - MARGIN * 2 - GAP * (cols - 1);
    const w = Math.min(340 * this.zoom, available / cols);
    const rows = Math.max(1, Math.ceil(items / cols));
    const contentH = HEADER + rows * (h + GAP) + FOOTER;
    return {
      items,
      w,
      h,
      cols,
      rows,
      contentH,
      maxScroll: Math.max(0, contentH - this.cssH),
    };
  }

  private clampScroll() {
    const max = this.layout().maxScroll;
    this.scrollY = Math.min(max, Math.max(0, this.scrollY));
  }

  private pointerMove(event: PointerEvent) {
    const point = this.local(event);
    if (this.dragging) {
      const dy = point.y - this.dragStart.y;
      if (Math.abs(dy) > 3) this.moved = true;
      this.scrollY = this.dragOriginScroll - dy;
      this.clampScroll();
      return;
    }
    this.hover = null;
    this.hoverBack = this.mode === "region" && inRect(point, this.backRect);
    if (this.mode === "overview") {
      const tile = this.regionRects.find((value) => inRect(point, value.rect));
      this.hover = tile ? { kind: "group", key: `region:${tile.key}` } : null;
    } else if (this.entityRegion()) {
      const card = this.cards.find((value) => inRect(point, value.rect));
      this.hover = card ? { kind: card.kind, key: card.key } : null;
    }
    this.canvas.style.cursor =
      this.hover || this.hoverBack
        ? "pointer"
        : this.entityRegion()
          ? this.layout().maxScroll > 0
            ? "grab"
            : "default"
          : this.mode === "region"
            ? "grab"
            : "crosshair";
  }

  private pointerDown(event: PointerEvent) {
    const point = this.local(event);
    this.dragging = true;
    this.moved = false;
    this.dragStart = point;
    this.dragOriginScroll = this.scrollY;
    this.canvas.setPointerCapture(event.pointerId);
    if (this.entityRegion() && this.layout().maxScroll > 0) {
      this.canvas.style.cursor = "grabbing";
    }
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
    if (!this.entityRegion()) return;
    const card = this.cards.find((value) => inRect(point, value.rect));
    if (!card) return;
    if (card.kind === "group") this.callbacks.onGroup(card.key);
    else this.callbacks.onProcess(card.key);
  }

  private wheel(event: WheelEvent) {
    if (!this.entityRegion()) return;
    event.preventDefault();
    const layout = this.layout();
    if (event.ctrlKey) {
      const point = this.local(event);
      const oldZoom = this.zoom;
      const factor = event.deltaY > 0 ? 0.9 : 1.1;
      const next = Math.min(MAX_ZOOM, Math.max(MIN_ZOOM, oldZoom * factor));
      if (next === oldZoom) return;
      const anchor = this.scrollY + Math.max(0, point.y - HEADER);
      this.zoom = next;
      this.scrollY = anchor * (next / oldZoom) - Math.max(0, point.y - HEADER);
      this.clampScroll();
      return;
    }
    if (layout.maxScroll <= 0) return;
    this.scrollY = Math.min(layout.maxScroll, Math.max(0, this.scrollY + event.deltaY));
  }

  private loop(timestamp: number) {
    window.requestAnimationFrame((value) => this.loop(value));
    if (document.hidden || !this.view) return;
    const idle = this.mode === "overview" || this.view.paused;
    const interval = idle ? 200 : 50;
    if (timestamp - this.lastDraw < interval) return;
    this.lastDraw = timestamp;
    // Count actual draws rather than display refresh callbacks, so the HUD
    // frame rate describes the observatory, not the monitor.
    this.frames += 1;
    if (timestamp - this.fpsSince >= 1000) {
      this.fps = Math.round((this.frames * 1000) / (timestamp - this.fpsSince));
      this.frames = 0;
      this.fpsSince = timestamp;
    }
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
      const hovered =
        this.hover?.kind === "group" && this.hover.key === `region:${region.key}`;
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
        ctx.fillText("NO COLLECTOR IN THIS BUILD", rect.x + 12, rect.y + rect.h - 24);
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
      this.drawEntityWorld(ctx, region.key, timestamp);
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
    if (this.cssW > 720) {
      ctx.textAlign = "right";
      ctx.fillText(
        status === "planned" ? "NO TELEMETRY" : "INDIVIDUAL ENTITIES / STABLE CARD GRID",
        this.cssW - 20,
        30,
      );
      if (this.cssW > 760) {
        ctx.fillStyle = "#4a6076";
        ctx.fillText("CTRL+WHEEL ZOOM · CTRL+0 RESET", this.cssW - 20, 46);
      }
      ctx.textAlign = "left";
    }
  }

  private drawEntityWorld(ctx: CanvasRenderingContext2D, region: string, timestamp: number) {
    const isProcess = region === "processes";
    const items: (GroupView | ProcessCardView)[] = isProcess ? this.processes : this.groups;
    const layout = this.layout();
    if (this.scrollY > layout.maxScroll) this.scrollY = layout.maxScroll;
    this.cards = [];

    const listLabel = isProcess
      ? layout.items === 1
        ? "INSTANCE"
        : "INSTANCES"
      : layout.items === 1
        ? "GROUP"
        : "GROUPS";
    const colLabel = layout.cols === 1 ? "COL" : "COLS";
    const firstVisible = Math.min(
      layout.items,
      Math.floor(this.scrollY / (layout.h + GAP)) * layout.cols + 1,
    );
    const visibleRows = Math.ceil((this.cssH - HEADER - FOOTER) / (layout.h + GAP));
    const lastVisible = Math.min(
      layout.items,
      firstVisible + visibleRows * layout.cols - 1,
    );
    ctx.fillStyle = "#6f8aa6";
    ctx.font = "9px Consolas, monospace";
    ctx.fillText(
      layout.items === 0
        ? `0 ${listLabel} · NO MATCHES`
        : `${layout.items} ${listLabel} · ${layout.cols} ${colLabel} · SHOWING ${firstVisible}–${lastVisible}`,
      160,
      46,
    );

    ctx.save();
    ctx.beginPath();
    ctx.rect(0, HEADER - 6, this.cssW, this.cssH - HEADER + 6 - FOOTER);
    ctx.clip();

    const firstRow = Math.max(0, Math.floor((this.scrollY - HEADER) / (layout.h + GAP)));
    const lastRow = Math.min(
      layout.rows,
      Math.ceil((this.scrollY + this.cssH - HEADER - FOOTER) / (layout.h + GAP)) + 1,
    );
    for (let row = firstRow; row < lastRow; row += 1) {
      for (let col = 0; col < layout.cols; col += 1) {
        const index = row * layout.cols + col;
        if (index >= items.length) break;
        const item = items[index];
        const x = MARGIN + col * (layout.w + GAP);
        const y = HEADER + row * (layout.h + GAP) - this.scrollY;
        if (y + layout.h < HEADER - GAP || y > this.cssH) continue;
        const selected = isProcess
          ? (item as ProcessCardView).key === this.selectedProcess
          : (item as GroupView).key === this.selectedGroup;
        const hovered =
          this.hover?.kind === (isProcess ? "process" : "group") &&
          this.hover.key === (item as GroupView).key;
        ctx.save();
        ctx.translate(x, y);
        ctx.scale(this.zoom, this.zoom);
        const cardW = layout.w / this.zoom;
        if (isProcess) {
          this.drawProcessCard(ctx, item as ProcessCardView, selected, hovered, timestamp, cardW);
        } else {
          this.drawGroupCard(
            ctx,
            item as GroupView,
            selected,
            hovered,
            timestamp,
            region === "network",
            cardW,
          );
        }
        ctx.restore();
        this.cards.push({
          rect: { x, y, w: layout.w, h: layout.h },
          kind: isProcess ? "process" : "group",
          key: (item as GroupView).key,
        });
      }
    }
    ctx.restore();

    if (layout.items === 0) {
      ctx.fillStyle = "#6f8aa6";
      ctx.font = "11px Consolas, monospace";
      ctx.fillText(
        isProcess
          ? "NO PROCESSES MATCH THE CURRENT SEARCH AND FILTERS."
          : "NO GROUPS MATCH THE CURRENT SEARCH AND FILTERS.",
        24,
        HEADER + 24,
      );
    }

    if (layout.maxScroll > 0) {
      const trackTop = HEADER;
      const trackH = this.cssH - HEADER - FOOTER;
      const thumbH = Math.max(28, (trackH * trackH) / layout.contentH);
      const thumbY = trackTop + (trackH - thumbH) * (this.scrollY / layout.maxScroll);
      ctx.fillStyle = "#0a1622";
      ctx.fillRect(this.cssW - 7, trackTop, 5, trackH);
      ctx.fillStyle = "#2b4a6b";
      ctx.fillRect(this.cssW - 7, thumbY, 5, thumbH);
    }
  }

  private drawGroupCard(
    ctx: CanvasRenderingContext2D,
    group: GroupView,
    selected: boolean,
    hovered: boolean,
    timestamp: number,
    network: boolean,
    w: number,
  ) {
    const h = CARD_H;
    const color = CLASS_COLOR[group.classification] ?? "#59ff7a";
    ctx.fillStyle = selected ? "#130a1c" : "#080f19";
    ctx.fillRect(0, 0, w, h);
    ctx.strokeStyle = selected ? "#ff2e88" : hovered ? "#35f0ff" : `${color}66`;
    ctx.lineWidth = selected ? 2 : 1;
    ctx.strokeRect(0.5, 0.5, w - 1, h - 1);
    ctx.fillStyle = color;
    ctx.fillRect(0, 0, w, 2);

    if (group.newDestinations > 0) {
      const pulse = Math.floor(timestamp / 500) % 2 === 0;
      ctx.fillStyle = pulse ? "#35f0ff" : "#1a8fa0";
      ctx.fillRect(w - 10, 8, 4, 4);
    }

    this.drawCreature(ctx, 12, 18, color, timestamp, group.key);
    ctx.fillStyle = "#d9f6ff";
    ctx.font = "700 12px Consolas, monospace";
    ctx.fillText(this.truncate(ctx, group.name, w - 64), 44, 24);
    ctx.fillStyle = "#6f8aa6";
    ctx.font = "8px Consolas, monospace";
    const subtitle = group.pids.length
      ? `PID ${group.pids.slice(0, 3).join(",")}${group.pids.length > 3 ? "…" : ""}`
      : group.exe
        ? "PROCESS GROUP"
        : "NO OWNING PROCESS";
    ctx.fillText(this.truncate(ctx, subtitle, w - 56), 44, 38);

    ctx.fillStyle = color;
    ctx.font = "700 24px Consolas, monospace";
    ctx.fillText(String(group.connectionCount), 12, 82);
    ctx.fillStyle = "#6f8aa6";
    ctx.font = "8px Consolas, monospace";
    ctx.fillText("SOCKETS", 12, 94);

    const barX = 92;
    const barW = w - 106;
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
        ctx.fillRect(cursor, 70, Math.max(1, width), 4);
        cursor += width;
      }
    });
    ctx.fillStyle = "#9fc6d8";
    ctx.font = "8px Consolas, monospace";
    ctx.fillText(`NET ${group.internet}  LAN ${group.lan}  LOOP ${group.loopback}`, barX, 64);
    ctx.fillStyle = "#6f8aa6";
    ctx.fillText(
      network
        ? `${group.listening} LISTEN/BOUND · ${group.processCount} PROC`
        : `CPU ${group.cpuPercent.toFixed(1)}% · ${this.memoryText(group.workingSet)}`,
      barX,
      88,
    );
    const cpuWidth = Math.min(1, group.cpuPercent / 20) * barW;
    ctx.fillStyle = "#1a2a3a";
    ctx.fillRect(barX, 96, barW, 3);
    ctx.fillStyle = network ? "#ff2e88" : group.cpuPercent > 10 ? "#ffe14d" : "#35f0ff";
    ctx.fillRect(barX, 96, cpuWidth, 3);

    ctx.fillStyle = "#6f8aa6";
    ctx.font = "8px Consolas, monospace";
    ctx.fillText(`${group.processCount} instance(s) · ${group.users.length || "?"} user(s)`, barX, 116);
    if (group.enrichmentPending) {
      ctx.fillStyle = "#ffe14d";
      ctx.font = "7px Consolas, monospace";
      ctx.fillText("SIG…", w - 32, h - 8);
    } else if (group.signature && group.signature !== "Valid") {
      ctx.fillStyle = group.signature === "Unsigned" ? "#ffe14d" : "#ff9f1a";
      ctx.font = "7px Consolas, monospace";
      ctx.textAlign = "right";
      ctx.fillText(this.truncate(ctx, group.signature.toUpperCase(), 24), w - 8, h - 8);
      ctx.textAlign = "left";
    }
  }

  private drawProcessCard(
    ctx: CanvasRenderingContext2D,
    card: ProcessCardView,
    selected: boolean,
    hovered: boolean,
    timestamp: number,
    w: number,
  ) {
    const h = CARD_H;
    const color = card.alive ? (CLASS_COLOR[card.classification] ?? "#59ff7a") : "#6f8aa6";
    ctx.fillStyle = selected ? "#130a1c" : card.alive ? "#080f19" : "#07090d";
    ctx.fillRect(0, 0, w, h);
    ctx.strokeStyle = selected ? "#ff2e88" : hovered ? "#35f0ff" : `${color}66`;
    ctx.lineWidth = selected ? 2 : 1;
    if (!card.alive) ctx.setLineDash([4, 3]);
    ctx.strokeRect(0.5, 0.5, w - 1, h - 1);
    ctx.setLineDash([]);
    ctx.fillStyle = color;
    ctx.fillRect(0, 0, w, 2);

    this.drawCreature(ctx, 12, 18, color, timestamp, card.key);
    ctx.fillStyle = card.alive ? "#d9f6ff" : "#9fb4c9";
    ctx.font = "700 12px Consolas, monospace";
    ctx.fillText(this.truncate(ctx, card.name, w - 108), 44, 24);
    ctx.fillStyle = card.alive ? "#6f8aa6" : "#ffe14d";
    ctx.font = "8px Consolas, monospace";
    const status = card.alive
      ? `PID ${card.pid} · CURRENT`
      : `PID ${card.pid} · NOT CURRENT · LAST ${shortTime(card.lastSeenText)}`;
    ctx.fillText(this.truncate(ctx, status, w - 60), 44, 38);

    ctx.fillStyle = card.alive ? color : "#6f8aa6";
    ctx.font = "700 22px Consolas, monospace";
    ctx.fillText(card.alive ? String(card.connectionCount) : "—", 12, 82);
    ctx.fillStyle = "#6f8aa6";
    ctx.font = "8px Consolas, monospace";
    ctx.fillText("SOCKETS", 12, 94);

    const barX = 78;
    const barW = w - 92;
    ctx.fillStyle = "#9fc6d8";
    ctx.font = "8px Consolas, monospace";
    ctx.fillText(
      this.truncate(ctx, card.exe ?? "PATH UNAVAILABLE", barW),
      barX,
      62,
    );
    const user = card.user ?? "USER UNAVAILABLE";
    ctx.fillStyle = "#6f8aa6";
    ctx.fillText(this.truncate(ctx, user, barW), barX, 76);

    if (card.alive) {
      ctx.fillStyle = "#d9f6ff";
      ctx.font = "8px Consolas, monospace";
      ctx.fillText(
        `CPU ${card.cpuPercent.toFixed(1)}% · RAM ${this.memoryText(card.workingSet)}`,
        barX,
        92,
      );
      const cpuWidth = Math.min(1, card.cpuPercent / 20) * barW;
      ctx.fillStyle = "#1a2a3a";
      ctx.fillRect(barX, 100, barW, 3);
      ctx.fillStyle = card.cpuPercent > 10 ? "#ffe14d" : "#35f0ff";
      ctx.fillRect(barX, 100, cpuWidth, 3);
    } else {
      ctx.fillStyle = "#ffe14d";
      ctx.font = "8px Consolas, monospace";
      ctx.fillText(
        this.truncate(ctx, "LIVE CPU / MEMORY / SOCKETS: UNAVAILABLE", barW),
        barX,
        92,
      );
    }

    ctx.fillStyle = "#6f8aa6";
    ctx.font = "8px Consolas, monospace";
    ctx.fillText(
      this.truncate(ctx, `GROUP ${card.groupName ?? card.groupKey}`, barW + 60),
      barX,
      118,
    );
    ctx.textAlign = "right";
    if (card.manual) {
      ctx.fillStyle = color;
      ctx.fillText("OPERATOR", w - 8, h - 8);
    } else if (card.enrichmentPending) {
      ctx.fillStyle = "#ffe14d";
      ctx.fillText("SIG…", w - 8, h - 8);
    } else if (card.signature && card.signature !== "Valid") {
      ctx.fillStyle = card.signature === "Unsigned" ? "#ffe14d" : "#ff9f1a";
      ctx.fillText(this.truncate(ctx, card.signature.toUpperCase(), 52), w - 8, h - 8);
    }
    ctx.textAlign = "left";
  }

  private memoryText(bytes: number): string {
    if (!Number.isFinite(bytes) || bytes <= 0) return "UNAVAILABLE";
    const mb = bytes / (1024 * 1024);
    return `${mb >= 10 ? mb.toFixed(0) : mb.toFixed(1)} MB`;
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

function shortTime(value: string | null): string {
  if (!value) return "UNAVAILABLE";
  const parsed = new Date(value);
  if (Number.isNaN(parsed.getTime())) return "UNAVAILABLE";
  return parsed.toLocaleString();
}
