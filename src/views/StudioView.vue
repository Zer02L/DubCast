<script setup lang="ts">
import { onMounted, onUnmounted, ref, watch } from "vue";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { FolderOpen, Headphones, Mic, Settings2, ShieldCheck, Users } from "lucide-vue-next";
import { api } from "@/api/tauri";
import TheaterRail from "@/components/TheaterRail.vue";
import TracksPanel from "@/components/TracksPanel.vue";
import DiscordRolesPanel from "@/components/DiscordRolesPanel.vue";
import TakesPanel from "@/components/TakesPanel.vue";
import AdblockBrowserPanel from "@/components/AdblockBrowserPanel.vue";
import TransportDock from "@/components/TransportDock.vue";
import type {
  AdblockSnapshot,
  Bookmark,
  BridgeInfo,
  BrowserTabsSnapshot,
  DiscordStatus,
  GuildInfo,
  LayoutMode,
  LocalMicStatus,
  ProjectSettings,
  RecordingStateSnapshot,
  TakeMetadata,
  TrackLevelPayload,
  TrackState,
  VideoState,
  VoiceMember,
  VoiceRole,
} from "@/types/dubcast";

type StudioTab = "tracks" | "discord" | "takes" | "adblock";

const activeTab = ref<StudioTab>("tracks");
const loading = ref(true);
const loadError = ref<string | null>(null);
const showProjectSettings = ref(false);
const projectError = ref<string | null>(null);

const layoutMode = ref<LayoutMode>("split");
const project = ref<ProjectSettings>({
  title: "Anime Dub Project",
  episode: "01",
  recordingsDir: "",
  countdownSecs: 3,
  autoPlayOnRec: true,
  duckVideoOnRec: true,
  duckVolume: 0.22,
});
const titleDraft = ref(project.value.title);
const episodeDraft = ref(project.value.episode);
const countdownDraft = ref(project.value.countdownSecs);
const autoPlayDraft = ref(project.value.autoPlayOnRec);
const duckDraft = ref(project.value.duckVideoOnRec);
const duckVolumeDraft = ref(project.value.duckVolume);

watch(
  project,
  (next) => {
    titleDraft.value = next.title;
    episodeDraft.value = next.episode;
    countdownDraft.value = next.countdownSecs;
    autoPlayDraft.value = next.autoPlayOnRec;
    duckDraft.value = next.duckVideoOnRec;
    duckVolumeDraft.value = next.duckVolume;
  },
  { deep: true },
);

const roles = ref<VoiceRole[]>([]);
const bookmarks = ref<Bookmark[]>([]);
const browser = ref<BrowserTabsSnapshot>({
  tabs: [],
  activeTabId: "",
  canGoBack: false,
  canGoForward: false,
});
const videoState = ref<VideoState>({
  hasVideo: false,
  currentTime: 0,
  duration: 0,
  paused: true,
  playbackRate: 1,
  muted: false,
  volume: 1,
  pageTitle: "",
  ducked: false,
});
const adblock = ref<AdblockSnapshot>({
  config: {
    enabled: true,
    videoAds: true,
    popups: true,
    banners: true,
    trackers: true,
    ruAnimeAds: true,
    whitelistDomains: [],
    customRules: "",
  },
  blockedTotal: 0,
  blockedPopups: 0,
  recentLogs: [],
});
const discord = ref<DiscordStatus>({
  phase: "disconnected",
  botTag: null,
  botId: null,
  inviteUrl: null,
  connectedGuildId: null,
  connectedChannelId: null,
  connectedChannelName: null,
  demoMode: false,
  demoSignal: false,
  error: null,
});
const savedToken = ref("");
const rememberToken = ref(false);
const lastGuildId = ref<string | null>(null);
const lastVoiceChannelId = ref<string | null>(null);
const lastTextChannelId = ref<string | null>(null);
const guilds = ref<GuildInfo[]>([]);
const voiceMembers = ref<VoiceMember[]>([]);
const tracks = ref<TrackState[]>([]);
const recording = ref<RecordingStateSnapshot>({
  status: "idle",
  countdownRemaining: 0,
  elapsedSec: 0,
  activeTakeDir: null,
  activeTrackCount: 0,
  markers: [],
});
const takes = ref<TakeMetadata[]>([]);
const bridge = ref<BridgeInfo>({ port: 0, token: "" });
const localMic = ref<LocalMicStatus>({ active: false, deviceName: null, error: null });

const unlisteners: UnlistenFn[] = [];
let hotkeyRecBusy = false;

async function saveProjectSettings() {
  projectError.value = null;
  try {
    await api.projectUpdateSettings({
      ...project.value,
      title: titleDraft.value.trim() || "Anime Dub Project",
      episode: episodeDraft.value.trim() || "01",
      countdownSecs: Number(countdownDraft.value),
      autoPlayOnRec: autoPlayDraft.value,
      duckVideoOnRec: duckDraft.value,
      duckVolume: Number(duckVolumeDraft.value),
    });
  } catch (err) {
    projectError.value = String(err);
  }
}

async function onStudioKeyDown(e: KeyboardEvent) {
  if (e.repeat) return;
  const target = e.target as HTMLElement | null;
  const tag = target?.tagName;
  if (tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT" || target?.isContentEditable) {
    return;
  }

  if (
    !e.ctrlKey &&
    !e.metaKey &&
    !e.altKey &&
    (e.key === "m" || e.key === "M" || e.key === "ь" || e.key === "Ь") &&
    recording.value.status === "recording"
  ) {
    e.preventDefault();
    void api.recAddMarker().catch(() => {});
    return;
  }

  if (e.key === "F9") {
    e.preventDefault();
    if (hotkeyRecBusy) return;
    hotkeyRecBusy = true;
    try {
      const status = recording.value.status;
      if (status === "recording" || status === "paused" || status === "countdown") {
        await api.recStop();
      } else if (tracks.value.some((t) => t.armed)) {
        await api.recStart();
      }
    } catch (err) {
      projectError.value = String(err);
    } finally {
      hotkeyRecBusy = false;
    }
    return;
  }

  if (e.key === "F10") {
    e.preventDefault();
    try {
      if (recording.value.status === "recording") {
        await api.recPause();
      } else if (recording.value.status === "paused") {
        await api.recResume();
      }
    } catch (err) {
      projectError.value = String(err);
    }
  }
}

async function reloadAll() {
  loading.value = true;
  loadError.value = null;
  try {
    const boot = await api.bootstrap();
    layoutMode.value = boot.layoutMode;
    project.value = boot.config.project;
    roles.value = boot.config.roles;
    bookmarks.value = boot.config.bookmarks;
    savedToken.value = boot.config.discord.token;
    rememberToken.value = boot.config.discord.rememberToken;
    lastGuildId.value = boot.config.discord.lastGuildId;
    lastVoiceChannelId.value = boot.config.discord.lastVoiceChannelId;
    lastTextChannelId.value = boot.config.discord.lastTextChannelId;
    browser.value = boot.browser;
    videoState.value = boot.videoState;
    adblock.value = boot.adblock;
    discord.value = boot.discord;
    voiceMembers.value = boot.voiceMembers;
    tracks.value = boot.tracks;
    recording.value = boot.recording;
    takes.value = boot.takes;
    bridge.value = boot.bridge;
    localMic.value = boot.localMic;

    if (boot.discord.phase === "ready" && !boot.discord.demoMode) {
      guilds.value = await api.discordListGuilds();
    }
  } catch (err) {
    loadError.value = String(err);
  } finally {
    loading.value = false;
  }
}

onMounted(async () => {
  window.addEventListener("keydown", onStudioKeyDown);
  await reloadAll();

  unlisteners.push(
    await listen<LayoutMode>("layout:changed", (e) => {
      layoutMode.value = e.payload;
    }),
    await listen<StudioTab>("studio:open_tab", async (e) => {
      activeTab.value = e.payload;
      if (layoutMode.value === "theater") {
        await api.setLayoutMode("split");
      }
    }),
    await listen<ProjectSettings>("project:updated", (e) => {
      project.value = e.payload;
    }),
    await listen<VoiceRole[]>("roles:updated", (e) => {
      roles.value = e.payload;
    }),
    await listen<Bookmark[]>("bookmarks:updated", (e) => {
      bookmarks.value = e.payload;
    }),
    await listen<BrowserTabsSnapshot>("browser:tabs_updated", (e) => {
      browser.value = e.payload;
    }),
    await listen<VideoState>("browser:video_state", (e) => {
      videoState.value = e.payload;
    }),
    await listen<AdblockSnapshot>("adblock:snapshot", (e) => {
      adblock.value = e.payload;
    }),
    await listen<DiscordStatus>("discord:status", async (e) => {
      discord.value = e.payload;
      if (e.payload.phase === "ready" && !e.payload.demoMode) {
        guilds.value = await api.discordListGuilds();
      } else if (e.payload.phase === "disconnected") {
        guilds.value = [];
      }
    }),
    await listen<GuildInfo[]>("discord:guilds", (e) => {
      guilds.value = e.payload;
    }),
    await listen<VoiceMember[]>("discord:voice_users", (e) => {
      voiceMembers.value = e.payload;
    }),
    await listen<TrackState[]>("tracks:updated", (e) => {
      tracks.value = e.payload;
    }),
    await listen<TrackLevelPayload[]>("audio:levels", (e) => {
      const map = new Map(e.payload.map((l) => [l.trackId, l]));
      tracks.value = tracks.value.map((t) => {
        const lvl = map.get(t.id);
        return lvl
          ? { ...t, speaking: lvl.speaking, rmsDb: lvl.rmsDb, peakDb: lvl.peakDb }
          : t;
      });
    }),
    await listen<RecordingStateSnapshot>("rec:state", (e) => {
      recording.value = e.payload;
    }),
    await listen<TakeMetadata[]>("takes:updated", (e) => {
      takes.value = e.payload;
    }),
    await listen<LocalMicStatus>("local_mic:status", (e) => {
      localMic.value = e.payload;
    }),
  );
});

onUnmounted(() => {
  window.removeEventListener("keydown", onStudioKeyDown);
  for (const unlisten of unlisteners) unlisten();
});
</script>

<template>
  <TheaterRail
    v-if="layoutMode === 'theater'"
    :tracks="tracks"
    :recording="recording"
    @expand="api.setLayoutMode('split')"
  />

  <aside
    v-else
    class="h-full w-full bg-panel border-l border-subtle flex flex-col min-h-0 overflow-hidden"
  >
    <!-- Compact Collapsible Project Header Strip -->
    <div class="shrink-0 border-b border-subtle bg-canvas">
      <div class="px-2.5 py-1.5 flex items-center justify-between gap-2">
        <div class="flex items-center gap-1.5 min-w-0">
          <span class="text-xs font-semibold text-primary truncate">{{ project.title }}</span>
          <span class="px-1.5 py-0.5 rounded bg-surface border border-subtle text-[10px] dc-mono text-accent shrink-0">
            Ep {{ project.episode }}
          </span>
        </div>

        <div class="flex items-center gap-1 shrink-0">
          <span class="px-1.5 py-0.5 rounded bg-surface border border-subtle text-[10px] dc-mono text-muted">
            {{ project.countdownSecs }}с
          </span>
          <span
            v-if="project.autoPlayOnRec"
            class="px-1.5 py-0.5 rounded bg-surface border border-subtle text-[10px] text-secondary"
            title="Видео запускается автоматически при старте записи"
          >
            Авто
          </span>
          <span
            v-if="project.duckVideoOnRec"
            class="px-1.5 py-0.5 rounded bg-surface border border-subtle text-[10px] dc-mono text-warn"
            title="Приглушение видео во время записи"
          >
            {{ Math.round(project.duckVolume * 100) }}%
          </span>

          <button
            type="button"
            class="p-1 rounded text-secondary hover:text-primary hover:bg-surface cursor-pointer"
            aria-label="Открыть папку записей"
            title="Открыть папку записей"
            @click="api.takesOpenFolder()"
          >
            <FolderOpen class="w-3.5 h-3.5" />
          </button>
          <button
            type="button"
            class="p-1 rounded cursor-pointer"
            :class="showProjectSettings ? 'bg-surface text-accent' : 'text-secondary hover:text-primary hover:bg-surface'"
            aria-label="Параметры проекта и записи"
            title="Параметры проекта и записи"
            @click="showProjectSettings = !showProjectSettings"
          >
            <Settings2 class="w-3.5 h-3.5" />
          </button>
        </div>
      </div>

      <!-- Expandable Project Settings Drawer -->
      <div
        v-if="showProjectSettings"
        class="bg-surface border-t border-subtle p-2.5 space-y-2"
      >
        <div class="grid grid-cols-[1fr_68px] gap-2">
          <label class="block">
            <span class="block text-[11px] text-muted mb-1">Тайтл / Проект</span>
            <input
              v-model="titleDraft"
              type="text"
              class="dc-input w-full py-1"
              @change="saveProjectSettings"
            />
          </label>
          <label class="block">
            <span class="block text-[11px] text-muted mb-1">Серия</span>
            <input
              v-model="episodeDraft"
              type="text"
              class="dc-input w-full dc-mono py-1"
              @change="saveProjectSettings"
            />
          </label>
        </div>

        <div class="flex flex-wrap items-center gap-3 text-xs text-secondary">
          <label class="inline-flex items-center gap-1.5 cursor-pointer">
            <input
              v-model="autoPlayDraft"
              type="checkbox"
              class="accent-accent"
              @change="saveProjectSettings"
            />
            <span>Автостарт видео</span>
          </label>
          <label class="inline-flex items-center gap-1.5 cursor-pointer">
            <input
              v-model="duckDraft"
              type="checkbox"
              class="accent-accent"
              @change="saveProjectSettings"
            />
            <span>Приглушать при REC</span>
          </label>
          <label class="inline-flex items-center gap-1.5 ml-auto">
            <span class="text-muted">Отсчёт:</span>
            <select
              v-model.number="countdownDraft"
              class="dc-select py-0.5 px-1.5"
              @change="saveProjectSettings"
            >
              <option :value="0">0с</option>
              <option :value="3">3с</option>
              <option :value="5">5с</option>
            </select>
          </label>
        </div>

        <label class="flex items-center gap-2 text-xs text-secondary pt-0.5">
          <span class="text-muted shrink-0">Громкость Duck:</span>
          <input
            v-model.number="duckVolumeDraft"
            type="range"
            min="0"
            max="0.8"
            step="0.05"
            class="flex-1 accent-accent"
            aria-label="Громкость видео при приглушении"
            @change="saveProjectSettings"
          />
          <span class="dc-mono text-primary w-9 text-right shrink-0">
            {{ Math.round(duckVolumeDraft * 100) }}%
          </span>
        </label>

        <p v-if="projectError" class="text-xs text-rec bg-canvas border border-rec rounded p-1.5">
          {{ projectError }}
        </p>
      </div>
    </div>

    <!-- Studio Navigation Tabs -->
    <nav
      class="shrink-0 grid grid-cols-4 border-b border-subtle bg-canvas p-1 gap-1"
      aria-label="Разделы студии озвучки"
    >
      <button
        type="button"
        class="flex items-center justify-center gap-1 py-1.5 px-1.5 rounded text-xs font-medium cursor-pointer"
        :class="
          activeTab === 'tracks'
            ? 'bg-surface text-accent border border-strong'
            : 'text-secondary hover:text-primary border border-transparent'
        "
        @click="activeTab = 'tracks'"
      >
        <Mic class="w-3.5 h-3.5 shrink-0" />
        <span class="truncate">Дорожки</span>
        <span class="tabular-nums text-muted">({{ tracks.length }})</span>
      </button>

      <button
        type="button"
        class="flex items-center justify-center gap-1 py-1.5 px-1.5 rounded text-xs font-medium cursor-pointer"
        :class="
          activeTab === 'discord'
            ? 'bg-surface text-accent border border-strong'
            : 'text-secondary hover:text-primary border border-transparent'
        "
        @click="activeTab = 'discord'"
      >
        <span
          v-if="discord.connectedChannelId"
          class="w-1.5 h-1.5 rounded-full bg-ok shrink-0"
        />
        <span
          v-else-if="discord.demoMode"
          class="w-1.5 h-1.5 rounded-full bg-accent shrink-0"
        />
        <Users v-else class="w-3.5 h-3.5 shrink-0" />
        <span class="truncate">Discord</span>
      </button>

      <button
        type="button"
        class="flex items-center justify-center gap-1 py-1.5 px-1.5 rounded text-xs font-medium cursor-pointer"
        :class="
          activeTab === 'takes'
            ? 'bg-surface text-accent border border-strong'
            : 'text-secondary hover:text-primary border border-transparent'
        "
        @click="activeTab = 'takes'"
      >
        <Headphones class="w-3.5 h-3.5 shrink-0" />
        <span class="truncate">Тейки</span>
        <span class="tabular-nums text-muted">({{ takes.length }})</span>
      </button>

      <button
        type="button"
        class="flex items-center justify-center gap-1 py-1.5 px-1.5 rounded text-xs font-medium cursor-pointer"
        :class="
          activeTab === 'adblock'
            ? 'bg-surface text-accent border border-strong'
            : 'text-secondary hover:text-primary border border-transparent'
        "
        @click="activeTab = 'adblock'"
      >
        <ShieldCheck
          class="w-3.5 h-3.5 shrink-0"
          :class="adblock.config.enabled ? 'text-ok' : ''"
        />
        <span class="truncate">Браузер</span>
      </button>
    </nav>

    <!-- Loading / Error states -->
    <div v-if="loading" class="p-4 space-y-3 flex-1">
      <div class="h-10 rounded bg-surface border border-subtle animate-pulse" />
      <div class="h-24 rounded bg-surface border border-subtle animate-pulse" />
      <div class="h-24 rounded bg-surface border border-subtle animate-pulse" />
    </div>

    <div v-else-if="loadError" class="p-4 m-3 rounded bg-surface border border-rec flex-1">
      <p class="text-sm font-semibold text-rec mb-1">Ошибка инициализации студии</p>
      <p class="text-xs text-secondary mb-3">{{ loadError }}</p>
      <button type="button" class="dc-btn dc-btn-primary" @click="reloadAll">
        Повторить загрузку
      </button>
    </div>

    <template v-else>
      <div class="flex-1 min-h-0 overflow-y-auto">
        <TracksPanel
          v-if="activeTab === 'tracks'"
          :roles="roles"
          :tracks="tracks"
          :recording="recording"
          :video-state="videoState"
          :discord="discord"
          @open-discord="activeTab = 'discord'"
          @open-takes="activeTab = 'takes'"
        />
        <DiscordRolesPanel
          v-else-if="activeTab === 'discord'"
          :discord="discord"
          :saved-token="savedToken"
          :remember-token="rememberToken"
          :last-guild-id="lastGuildId"
          :last-voice-channel-id="lastVoiceChannelId"
          :last-text-channel-id="lastTextChannelId"
          :guilds="guilds"
          :voice-members="voiceMembers"
          :roles="roles"
        />
        <TakesPanel
          v-else-if="activeTab === 'takes'"
          :takes="takes"
          :bridge="bridge"
          :layout-mode="layoutMode"
        />
        <AdblockBrowserPanel
          v-else
          :adblock="adblock"
          :bookmarks="bookmarks"
          :browser="browser"
        />
      </div>

      <!-- Persistent Sticky Transport Dock -->
      <TransportDock
        :project="project"
        :tracks="tracks"
        :recording="recording"
        :video-state="videoState"
        :local-mic="localMic"
        @open-discord="activeTab = 'discord'"
      />
    </template>
  </aside>
</template>
