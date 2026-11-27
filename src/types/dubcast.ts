export type LayoutMode = "split" | "theater" | "wide";

export type RecordingStatus = "idle" | "countdown" | "recording" | "paused";

export type DiscordConnectionPhase = "disconnected" | "connecting" | "ready" | "error";

export interface ProjectSettings {
  title: string;
  episode: string;
  recordingsDir: string;
  countdownSecs: number;
  autoPlayOnRec: boolean;
  duckVideoOnRec: boolean;
  duckVolume: number;
}

export interface VoiceRole {
  id: string;
  name: string;
  color: string;
  notes: string;
  discordRoleId: string | null;
  assignedUserId: string | null;
}

export interface AdblockConfig {
  enabled: boolean;
  videoAds: boolean;
  popups: boolean;
  banners: boolean;
  trackers: boolean;
  ruAnimeAds: boolean;
  whitelistDomains: string[];
  customRules: string;
}

export interface Bookmark {
  id: string;
  title: string;
  url: string;
  note: string;
}

export interface DiscordSavedConfig {
  token: string;
  rememberToken: boolean;
  lastGuildId: string | null;
  lastVoiceChannelId: string | null;
  lastTextChannelId: string | null;
}

export interface PersistedConfig {
  project: ProjectSettings;
  roles: VoiceRole[];
  adblock: AdblockConfig;
  bookmarks: Bookmark[];
  discord: DiscordSavedConfig;
}

export interface BrowserTab {
  id: string;
  title: string;
  url: string;
  isLocalVideo: boolean;
  isStartPage: boolean;
}

export interface BrowserTabsSnapshot {
  tabs: BrowserTab[];
  activeTabId: string;
  canGoBack: boolean;
  canGoForward: boolean;
}

export interface VideoState {
  hasVideo: boolean;
  currentTime: number;
  duration: number;
  paused: boolean;
  playbackRate: number;
  muted: boolean;
  volume: number;
  pageTitle: string;
  ducked: boolean;
}

export interface AdblockBlockedEvent {
  id: string;
  timestamp: string;
  url: string;
  category: string;
  kind: string;
}

export interface AdblockSnapshot {
  config: AdblockConfig;
  blockedTotal: number;
  blockedPopups: number;
  recentLogs: AdblockBlockedEvent[];
}

export interface DiscordStatus {
  phase: DiscordConnectionPhase;
  botTag: string | null;
  botId: string | null;
  inviteUrl: string | null;
  connectedGuildId: string | null;
  connectedChannelId: string | null;
  connectedChannelName: string | null;
  demoMode: boolean;
  demoSignal: boolean;
  error: string | null;
}

export interface ChannelInfo {
  id: string;
  name: string;
  kind: string;
  userCount: number;
}

export interface DiscordRoleInfo {
  id: string;
  name: string;
  color: string;
  managed: boolean;
}

export interface GuildInfo {
  id: string;
  name: string;
  voiceChannels: ChannelInfo[];
  textChannels: ChannelInfo[];
  roles: DiscordRoleInfo[];
}

export interface VoiceMember {
  userId: string;
  username: string;
  displayName: string;
  avatarUrl: string | null;
  selfMute: boolean;
  selfDeaf: boolean;
  isDemo: boolean;
}

export interface RoleSyncReport {
  created: number;
  assigned: number;
  removed: number;
  warnings: string[];
}

export type TrackSource =
  | {
      kind: "discord_user";
      userId: string;
      username: string;
      displayName: string;
      avatarUrl: string | null;
    }
  | {
      kind: "local_mic";
      deviceName: string;
    }
  | {
      kind: "demo_actor";
      actorId: string;
      displayName: string;
    };

export interface TrackState {
  id: string;
  source: TrackSource;
  roleId: string | null;
  roleName: string | null;
  roleColor: string | null;
  armed: boolean;
  muted: boolean;
  gainDb: number;
  online: boolean;
  speaking: boolean;
  rmsDb: number;
  peakDb: number;
}

export interface TrackLevelPayload {
  trackId: string;
  speaking: boolean;
  rmsDb: number;
  peakDb: number;
}

export interface CueMarker {
  id: string;
  recTimeSec: number;
  videoTimeSec: number | null;
  label: string;
}

export interface RecordingStateSnapshot {
  status: RecordingStatus;
  countdownRemaining: number;
  elapsedSec: number;
  activeTakeDir: string | null;
  activeTrackCount: number;
  markers: CueMarker[];
}

export interface RecordedTrackInfo {
  trackId: string;
  fileName: string;
  actorName: string;
  userId: string | null;
  roleId: string | null;
  roleName: string | null;
  roleColor: string | null;
  gainDb: number;
  muted: boolean;
  sampleCount: number;
  durationSec: number;
  waveformPeaks: number[];
}

export interface TakeMetadata {
  id: string;
  projectTitle: string;
  episode: string;
  takeNumber: number;
  createdAt: string;
  durationSec: number;
  sampleRate: number;
  videoUrl: string;
  videoStartSec: number | null;
  dirPath: string;
  tracks: RecordedTrackInfo[];
  markers: CueMarker[];
}

export interface TrackMixOverride {
  trackId: string;
  muted: boolean;
  gainDb: number;
}

export interface AudioInputDevice {
  name: string;
  isDefault: boolean;
}

export interface LocalMicStatus {
  active: boolean;
  deviceName: string | null;
  error: string | null;
}

export interface BridgeInfo {
  port: number;
  token: string;
}

export interface AppBootstrap {
  config: PersistedConfig;
  browser: BrowserTabsSnapshot;
  layoutMode: LayoutMode;
  videoState: VideoState;
  adblock: AdblockSnapshot;
  discord: DiscordStatus;
  voiceMembers: VoiceMember[];
  tracks: TrackState[];
  recording: RecordingStateSnapshot;
  takes: TakeMetadata[];
  bridge: BridgeInfo;
  localMic: LocalMicStatus;
}
