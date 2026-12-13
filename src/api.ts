import { invoke } from "@tauri-apps/api/core";
import { demoApi } from "./demo";
import type {
  Api,
  Classification,
  DestinationDetail,
  GroupDetail,
  Settings,
  SnapshotCompare,
  ViewState,
} from "./types";

export const isTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

const tauriApi: Api = {
  getView: () => invoke<ViewState>("get_view"),
  getGroup: (groupKey: string) => invoke<GroupDetail | null>("get_group", { groupKey }),
  getProcess: (processKey: string) =>
    invoke<import("./types").ProcessDetail | null>("get_process", { processKey }),
  getDestination: (address: string) =>
    invoke<DestinationDetail | null>("get_destination", { address }),
  createSnapshot: (name: string) => invoke<number>("create_snapshot", { name }),
  compareSnapshot: (id: number) => invoke<SnapshotCompare>("compare_snapshot", { id }),
  acknowledgeNotifications: () => invoke<void>("acknowledge_notifications"),
  classify: (kind: string, key: string, classification: Classification) =>
    invoke<void>("classify", { kind, key, class: classification }),
  clearClassification: (kind: string, key: string) =>
    invoke<void>("clear_classification", { kind, key }),
  approveEntity: (kind: string, key: string) => invoke<void>("approve_entity", { kind, key }),
  setSettings: (settings: Settings) => invoke<void>("set_settings", { settings }),
  setPaused: (paused: boolean) => invoke<void>("set_paused", { paused }),
  appInfo: () =>
    invoke<{ version: string; database: string; dataDir: string }>("app_info"),
};

export const api: Api = isTauri ? tauriApi : demoApi;
