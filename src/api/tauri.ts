import { invoke } from "@tauri-apps/api/core";
import type {
  AdblockConfig,
  AdblockSnapshot,
  AppBootstrap,
  AudioInputDevice,
  Bookmark,
  BrowserTabsSnapshot,
  CueMarker,
  DiscordStatus,
  GuildInfo,
  LayoutMode,
  LocalMicStatus,
  ProjectSettings,
  RecordingStateSnapshot,
  RoleSyncReport,
  TakeMetadata,
  TrackMixOverride,
  TrackState,
  VoiceMember,
  VoiceRole,
} from "@/types/dubcast";

export const api = {
  bootstrap: () => invoke<AppBootstrap>("app_bootstrap"),
  setLayoutMode: (mode: LayoutMode) => invoke<LayoutMode>("layout_set_mode", { mode }),

  tabNew: (url?: string) => invoke<BrowserTabsSnapshot>("browser_tab_new", { url: url ?? null }),
  tabSwitch: (tabId: string) => invoke<BrowserTabsSnapshot>("browser_tab_switch", { tabId }),
  tabClose: (tabId: string) => invoke<BrowserTabsSnapshot>("browser_tab_close", { tabId }),
  navigate: (url: string) => invoke<BrowserTabsSnapshot>("browser_navigate", { url }),
  back: () => invoke<void>("browser_back"),
  forward: () => invoke<void>("browser_forward"),
  reload: () => invoke<void>("browser_reload"),
  openLocalVideo: (path: string) =>
    invoke<BrowserTabsSnapshot>("browser_open_local_video", { path }),
  videoControl: (action: string, value?: number) =>
    invoke<void>("browser_video_control", { action, value: value ?? null }),
  saveBookmarks: (bookmarks: Bookmark[]) => invoke<Bookmark[]>("bookmarks_save", { bookmarks }),

  getAdblockState: () => invoke<AdblockSnapshot>("adblock_get_state"),
  updateAdblockConfig: (config: AdblockConfig) =>
    invoke<AdblockSnapshot>("adblock_update_config", { config }),
  toggleWhitelist: (domain: string) =>
    invoke<AdblockSnapshot>("adblock_toggle_whitelist", { domain }),
  clearAdblockLog: () => invoke<AdblockSnapshot>("adblock_clear_log"),

  discordConnect: (token: string, rememberToken: boolean) =>
    invoke<DiscordStatus>("discord_connect", { token, rememberToken }),
  discordDisconnect: () => invoke<DiscordStatus>("discord_disconnect"),
  discordListGuilds: () => invoke<GuildInfo[]>("discord_list_guilds"),
  discordJoinVoice: (guildId: string, channelId: string) =>
    invoke<VoiceMember[]>("discord_join_voice", { guildId, channelId }),
  discordLeaveVoice: () => invoke<DiscordStatus>("discord_leave_voice"),
  discordSyncRoles: (guildId: string) =>
    invoke<RoleSyncReport>("discord_sync_roles", { guildId }),
  discordPostRoleBoard: (channelId: string) =>
    invoke<void>("discord_post_role_board", { channelId }),
  demoRoomToggle: (enabled: boolean, signal: boolean) =>
    invoke<DiscordStatus>("demo_room_toggle", { enabled, signal }),

  rolesUpsert: (role: VoiceRole) => invoke<VoiceRole[]>("roles_upsert", { role }),
  rolesDelete: (roleId: string) => invoke<VoiceRole[]>("roles_delete", { roleId }),
  rolesAssign: (roleId: string, userId: string | null) =>
    invoke<VoiceRole[]>("roles_assign", { roleId, userId }),

  projectUpdateSettings: (settings: ProjectSettings) =>
    invoke<ProjectSettings>("project_update_settings", { settings }),
  tracksList: () => invoke<TrackState[]>("tracks_list"),
  tracksUpdateControl: (
    trackId: string,
    patch: { armed?: boolean; muted?: boolean; gainDb?: number },
  ) =>
    invoke<TrackState[]>("tracks_update_control", {
      trackId,
      armed: patch.armed ?? null,
      muted: patch.muted ?? null,
      gainDb: patch.gainDb ?? null,
    }),

  localMicListDevices: () => invoke<AudioInputDevice[]>("local_mic_list_devices"),
  localMicToggle: (enabled: boolean, deviceName?: string) =>
    invoke<LocalMicStatus>("local_mic_toggle", { enabled, deviceName: deviceName ?? null }),

  recStart: () => invoke<RecordingStateSnapshot>("rec_start"),
  recPause: () => invoke<RecordingStateSnapshot>("rec_pause"),
  recResume: () => invoke<RecordingStateSnapshot>("rec_resume"),
  recStop: () => invoke<TakeMetadata | null>("rec_stop"),
  recAddMarker: (label?: string) =>
    invoke<CueMarker>("rec_add_marker", { label: label ?? null }),

  takesList: () => invoke<TakeMetadata[]>("takes_list"),
  takesDelete: (takeId: string) => invoke<TakeMetadata[]>("takes_delete", { takeId }),
  takesExportMixdown: (takeId: string, overrides: TrackMixOverride[]) =>
    invoke<string>("takes_export_mixdown", { takeId, overrides }),
  takesExportReaper: (takeId: string) => invoke<string>("takes_export_reaper", { takeId }),
  takesExportAudacity: (takeId: string) => invoke<string>("takes_export_audacity", { takeId }),
  takesOpenFolder: (takeId?: string) =>
    invoke<void>("takes_open_folder", { takeId: takeId ?? null }),
};

export function formatTimecode(sec: number): string {
  if (!Number.isFinite(sec) || sec < 0) return "00:00";
  const total = Math.floor(sec);
  const h = Math.floor(total / 3600);
  const m = Math.floor((total % 3600) / 60);
  const s = total % 60;
  const mm = String(m).padStart(2, "0");
  const ss = String(s).padStart(2, "0");
  return h > 0 ? `${h}:${mm}:${ss}` : `${mm}:${ss}`;
}

export function trackActorName(track: TrackState): string {
  if (track.source.kind === "discord_user") return track.source.displayName;
  if (track.source.kind === "demo_actor") return track.source.displayName;
  return track.source.deviceName || "Микрофон";
}

export function trackKindLabel(track: TrackState): string {
  if (track.source.kind === "discord_user") return "Discord VC";
  if (track.source.kind === "demo_actor") return "Demo VC";
  return "Микрофон";
}
