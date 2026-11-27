<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from "vue";
import { emit, listen, type UnlistenFn } from "@tauri-apps/api/event";
import { open as openFileDialog } from "@tauri-apps/plugin-dialog";
import {
  ArrowLeft,
  ArrowRight,
  Columns2,
  Film,
  Home,
  Minimize2,
  PanelRightOpen,
  Pause,
  Play,
  Plus,
  RotateCcw,
  RotateCw,
  ShieldCheck,
  ShieldOff,
  Star,
  Volume2,
  VolumeX,
  X,
} from "lucide-vue-next";
import { api, formatTimecode } from "@/api/tauri";
import type {
  AdblockSnapshot,
  Bookmark,
  BrowserTabsSnapshot,
  DiscordStatus,
  LayoutMode,
  ProjectSettings,
  RecordingStateSnapshot,
  TrackState,
  VideoState,
} from "@/types/dubcast";

type StudioTab = "tracks" | "discord" | "takes" | "adblock";

const browser = ref<BrowserTabsSnapshot>({
  tabs: [],
  activeTabId: "",
  canGoBack: false,
  canGoForward: false,
});
const urlInput = ref("");
const urlFocused = ref(false);
const layoutMode = ref<LayoutMode>("split");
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
const recording = ref<RecordingStateSnapshot>({
  status: "idle",
  countdownRemaining: 0,
  elapsedSec: 0,
  activeTakeDir: null,
  activeTrackCount: 0,
  markers: [],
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
const tracks = ref<TrackState[]>([]);
const bookmarks = ref<Bookmark[]>([]);
const project = ref<ProjectSettings>({
  title: "Anime Dub Project",
  episode: "01",
  recordingsDir: "",
  countdownSecs: 3,
  autoPlayOnRec: true,
  duckVideoOnRec: true,
  duckVolume: 0.22,
});
const topbarError = ref<string | null>(null);

const unlisteners: UnlistenFn[] = [];

const activeTab = computed(() =>
  browser.value.tabs.find((t) => t.id === browser.value.activeTabId),
);

const isRecordingActive = computed(
  () =>
    recording.value.status === "recording" ||
    recording.value.status === "paused" ||
    recording.value.status === "countdown",
);

const canBookmarkActiveTab = computed(() => {
  const tab = activeTab.value;
  return Boolean(tab && !tab.isStartPage && !tab.isLocalVideo && tab.url.startsWith("http"));
});

function normalizeBookmarkUrl(raw: string): string {
  try {
    const parsed = new URL(raw);
    const path = parsed.pathname === "/" ? "" : parsed.pathname.replace(/\/+$/, "");
    return `${parsed.origin.toLowerCase()}${path}${parsed.search}`;
  } catch {
    return raw.trim().replace(/\/+$/, "").toLowerCase();
  }
}

const activeBookmark = computed(() => {
  const tab = activeTab.value;
  if (!tab || !canBookmarkActiveTab.value) return null;
  const target = normalizeBookmarkUrl(tab.url);
  return bookmarks.value.find((b) => normalizeBookmarkUrl(b.url) === target) ?? null;
});

const sessionPill = computed(() => {
  if (recording.value.status === "countdown") {
    return {
      text: `Отсчёт ${recording.value.countdownRemaining}с`,
      cls: "text-warn border-warn bg-warn-soft",
      dotCls: "bg-warn",
    };
  }
  if (recording.value.status === "recording") {
    return {
      text: `REC ${formatTimecode(recording.value.elapsedSec)}`,
      cls: "text-rec border-rec bg-rec-soft",
      dotCls: "bg-rec",
    };
  }
  if (recording.value.status === "paused") {
    return {
      text: `Пауза ${formatTimecode(recording.value.elapsedSec)}`,
      cls: "text-warn border-warn bg-warn-soft",
      dotCls: "bg-warn",
    };
  }
  if (discord.value.connectedChannelName) {
    return {
      text: `#${discord.value.connectedChannelName} · ${tracks.value.length}`,
      cls: "text-ok border-subtle bg-surface",
      dotCls: "bg-ok",
    };
  }
  if (discord.value.demoMode) {
    return {
      text: `Demo · ${tracks.value.length}`,
      cls: "text-accent border-subtle bg-surface",
      dotCls: "bg-accent",
    };
  }
  if (tracks.value.length > 0) {
    return {
      text: `Микрофон · ${tracks.value.length}`,
      cls: "text-ok border-subtle bg-surface",
      dotCls: "bg-ok",
    };
  }
  return {
    text: "Нет комнаты",
    cls: "text-muted border-subtle bg-surface",
    dotCls: "bg-muted",
  };
});

function syncUrlInputFromTab(snap: BrowserTabsSnapshot) {
  if (urlFocused.value) return;
  const tab = snap.tabs.find((t) => t.id === snap.activeTabId);
  if (!tab) return;
  if (tab.isStartPage) {
    urlInput.value = "";
  } else if (tab.isLocalVideo) {
    urlInput.value = "dubcast://local-video";
  } else {
    urlInput.value = tab.url;
  }
}

async function openStudioTab(tab: StudioTab) {
  try {
    await emit("studio:open_tab", tab);
  } catch (err) {
    topbarError.value = String(err);
  }
}

async function onNavigateSubmit() {
  const raw = urlInput.value.trim();
  if (!raw || raw.startsWith("dubcast://")) return;
  topbarError.value = null;
  try {
    const snap = await api.navigate(raw);
    browser.value = snap;
    syncUrlInputFromTab(snap);
  } catch (err) {
    topbarError.value = String(err);
  }
}

async function goHome() {
  topbarError.value = null;
  try {
    const snap = await api.navigate("dubcast://start");
    browser.value = snap;
    syncUrlInputFromTab(snap);
  } catch (err) {
    topbarError.value = String(err);
  }
}

async function toggleBookmark() {
  const tab = activeTab.value;
  if (!tab || !canBookmarkActiveTab.value) return;
  topbarError.value = null;
  try {
    if (activeBookmark.value) {
      const next = bookmarks.value.filter((b) => b.id !== activeBookmark.value!.id);
      bookmarks.value = await api.saveBookmarks(next);
    } else {
      let hostTitle = tab.title;
      try {
        hostTitle = new URL(tab.url).hostname.replace(/^www\./, "");
      } catch {
        // fallback to tab title
      }
      const next: Bookmark[] = [
        ...bookmarks.value,
        {
          id: `bm-${Date.now()}`,
          title: hostTitle || tab.title,
          url: tab.url,
          note: "Закладка из адресной строки",
        },
      ];
      bookmarks.value = await api.saveBookmarks(next);
    }
  } catch (err) {
    topbarError.value = String(err);
  }
}

async function openLocalVideoPicker() {
  topbarError.value = null;
  try {
    const selected = await openFileDialog({
      multiple: false,
      title: "Выберите видеофайл аниме для озвучки",
      filters: [
        {
          name: "Видео",
          extensions: ["mp4", "mkv", "webm", "mov", "avi", "m4v"],
        },
      ],
    });
    if (typeof selected === "string" && selected.length > 0) {
      const snap = await api.openLocalVideo(selected);
      browser.value = snap;
      syncUrlInputFromTab(snap);
    }
  } catch (err) {
    topbarError.value = String(err);
  }
}

async function toggleAdblockMaster() {
  const next = { ...adblock.value.config, enabled: !adblock.value.config.enabled };
  try {
    adblock.value = await api.updateAdblockConfig(next);
  } catch (err) {
    topbarError.value = String(err);
  }
}

async function onShieldClick(event: MouseEvent) {
  if (event.shiftKey) {
    await toggleAdblockMaster();
  } else {
    await openStudioTab("adblock");
  }
}

async function switchLayout(mode: LayoutMode) {
  layoutMode.value = mode;
  await api.setLayoutMode(mode);
}

onMounted(async () => {
  try {
    const boot = await api.bootstrap();
    browser.value = boot.browser;
    layoutMode.value = boot.layoutMode;
    adblock.value = boot.adblock;
    videoState.value = boot.videoState;
    recording.value = boot.recording;
    discord.value = boot.discord;
    tracks.value = boot.tracks;
    bookmarks.value = boot.config.bookmarks;
    project.value = boot.config.project;
    syncUrlInputFromTab(boot.browser);
  } catch (err) {
    topbarError.value = String(err);
  }

  unlisteners.push(
    await listen<BrowserTabsSnapshot>("browser:tabs_updated", (e) => {
      browser.value = e.payload;
      syncUrlInputFromTab(e.payload);
    }),
    await listen<VideoState>("browser:video_state", (e) => {
      videoState.value = e.payload;
    }),
    await listen<AdblockSnapshot>("adblock:snapshot", (e) => {
      adblock.value = e.payload;
    }),
    await listen<RecordingStateSnapshot>("rec:state", (e) => {
      recording.value = e.payload;
    }),
    await listen<LayoutMode>("layout:changed", (e) => {
      layoutMode.value = e.payload;
    }),
    await listen<DiscordStatus>("discord:status", (e) => {
      discord.value = e.payload;
    }),
    await listen<TrackState[]>("tracks:updated", (e) => {
      tracks.value = e.payload;
    }),
    await listen<Bookmark[]>("bookmarks:updated", (e) => {
      bookmarks.value = e.payload;
    }),
    await listen<ProjectSettings>("project:updated", (e) => {
      project.value = e.payload;
    }),
  );
});

onUnmounted(() => {
  for (const unlisten of unlisteners) unlisten();
});
</script>

<template>
  <header class="h-[68px] w-full shrink-0 bg-panel flex flex-col select-none overflow-hidden">
    <!-- Row 1: Browser tabs + inline error + session status + layout mode -->
    <div class="h-[30px] bg-canvas border-b border-subtle px-2 flex items-center justify-between gap-2">
      <div class="flex-1 min-w-0 flex items-center gap-1 overflow-x-auto">
        <div
          v-for="tab in browser.tabs"
          :key="tab.id"
          class="group flex items-center gap-1.5 rounded border px-2 py-0.5 text-[11px] cursor-pointer shrink-0 max-w-[190px]"
          :class="
            tab.id === browser.activeTabId
              ? 'bg-panel border-strong text-primary'
              : 'bg-surface border-transparent text-secondary hover:bg-panel hover:border-subtle'
          "
          @click="api.tabSwitch(tab.id)"
        >
          <span
            class="w-1.5 h-1.5 rounded-full shrink-0"
            :class="tab.isLocalVideo ? 'bg-warn' : tab.isStartPage ? 'bg-muted' : 'bg-accent'"
          />
          <span class="truncate">{{ tab.title }}</span>
          <button
            type="button"
            class="text-muted hover:text-primary rounded p-0.5 shrink-0"
            :aria-label="`Закрыть вкладку ${tab.title}`"
            :title="`Закрыть вкладку ${tab.title}`"
            @click.stop="api.tabClose(tab.id)"
          >
            <X class="w-3 h-3" />
          </button>
        </div>

        <button
          type="button"
          class="dc-btn px-1.5 py-0.5 shrink-0"
          aria-label="Новая вкладка"
          title="Новая вкладка"
          @click="api.tabNew()"
        >
          <Plus class="w-3.5 h-3.5" />
        </button>
      </div>

      <div class="flex items-center gap-1.5 shrink-0">
        <div
          v-if="topbarError"
          class="max-w-[220px] flex items-center gap-1 px-2 py-0.5 rounded bg-rec-soft border border-rec text-[11px] text-rec"
        >
          <span class="truncate" :title="topbarError">{{ topbarError }}</span>
          <button
            type="button"
            class="hover:text-primary shrink-0"
            aria-label="Скрыть ошибку"
            @click="topbarError = null"
          >
            <X class="w-3 h-3" />
          </button>
        </div>

        <button
          type="button"
          class="inline-flex items-center gap-1.5 rounded-full border px-2 py-0.5 text-[11px] font-medium cursor-pointer dc-mono shrink-0"
          :class="sessionPill.cls"
          :title="isRecordingActive ? 'Открыть панель дорожек' : 'Открыть настройки Discord и комнаты'"
          @click="openStudioTab(isRecordingActive ? 'tracks' : 'discord')"
        >
          <span class="w-1.5 h-1.5 rounded-full shrink-0" :class="sessionPill.dotCls" />
          <span class="truncate max-w-[150px]">{{ sessionPill.text }}</span>
        </button>

        <div class="flex items-center bg-panel border border-subtle rounded p-0.5 shrink-0">
          <button
            type="button"
            class="p-1 rounded cursor-pointer"
            :class="layoutMode === 'theater' ? 'bg-surface text-accent' : 'text-muted hover:text-primary'"
            aria-label="Режим кинотеатра (широкое видео)"
            title="Кинотеатр (свернуть студию)"
            @click="switchLayout('theater')"
          >
            <Minimize2 class="w-3.5 h-3.5" />
          </button>
          <button
            type="button"
            class="p-1 rounded cursor-pointer"
            :class="layoutMode === 'split' ? 'bg-surface text-accent' : 'text-muted hover:text-primary'"
            aria-label="Разделённый экран (браузер и студия)"
            title="Браузер + Студия"
            @click="switchLayout('split')"
          >
            <Columns2 class="w-3.5 h-3.5" />
          </button>
          <button
            type="button"
            class="p-1 rounded cursor-pointer"
            :class="layoutMode === 'wide' ? 'bg-surface text-accent' : 'text-muted hover:text-primary'"
            aria-label="Широкая студия"
            title="Широкая студия"
            @click="switchLayout('wide')"
          >
            <PanelRightOpen class="w-3.5 h-3.5" />
          </button>
        </div>
      </div>
    </div>

    <!-- Row 2: Browser nav + URL + bookmark + theater HUD + local file + AdBlock -->
    <div class="h-[38px] bg-panel border-b border-subtle px-2 flex items-center gap-1.5">
      <div class="flex items-center gap-1 shrink-0">
        <button
          type="button"
          class="dc-btn px-2 py-1"
          :disabled="!browser.canGoBack"
          aria-label="Назад"
          title="Назад"
          @click="api.back()"
        >
          <ArrowLeft class="w-3.5 h-3.5" />
        </button>
        <button
          type="button"
          class="dc-btn px-2 py-1"
          :disabled="!browser.canGoForward"
          aria-label="Вперёд"
          title="Вперёд"
          @click="api.forward()"
        >
          <ArrowRight class="w-3.5 h-3.5" />
        </button>
        <button
          type="button"
          class="dc-btn px-2 py-1"
          aria-label="Обновить страницу"
          title="Обновить страницу"
          @click="api.reload()"
        >
          <RotateCw class="w-3.5 h-3.5" />
        </button>
        <button
          type="button"
          class="dc-btn px-2 py-1"
          aria-label="Стартовая страница"
          title="Стартовая страница DubCast"
          @click="goHome"
        >
          <Home class="w-3.5 h-3.5" />
        </button>
      </div>

      <form class="flex-1 min-w-[160px] relative flex items-center" @submit.prevent="onNavigateSubmit">
        <input
          v-model="urlInput"
          type="text"
          class="dc-input w-full dc-mono text-xs py-1"
          :class="canBookmarkActiveTab ? 'pr-8' : ''"
          :placeholder="activeTab?.isStartPage ? 'Введите URL аниме-сайта (например, anilibria.top)' : 'https://...'"
          aria-label="Адресная строка браузера"
          @focus="urlFocused = true"
          @blur="urlFocused = false"
        />
        <button
          v-if="canBookmarkActiveTab"
          type="button"
          class="absolute right-1.5 p-1 rounded hover:bg-hover cursor-pointer"
          :aria-label="activeBookmark ? 'Удалить из закладок' : 'Добавить в закладки'"
          :title="activeBookmark ? 'Убрать из закладок' : 'Добавить страницу в закладки'"
          @click="toggleBookmark"
        >
          <Star
            class="w-3.5 h-3.5"
            :class="activeBookmark ? 'fill-current text-warn' : 'text-muted hover:text-primary'"
          />
        </button>
      </form>

      <!-- Compact video HUD shown when Theater mode hides the Studio Dock -->
      <div
        v-if="layoutMode === 'theater' && videoState.hasVideo"
        class="flex items-center gap-1 bg-surface border border-subtle rounded px-1.5 py-0.5 shrink-0"
      >
        <button
          type="button"
          class="text-secondary hover:text-primary p-0.5 rounded cursor-pointer"
          aria-label="Перемотать на 5 секунд назад"
          title="Перемотать -5 сек"
          @click="api.videoControl('seek_delta', -5)"
        >
          <RotateCcw class="w-3.5 h-3.5" />
        </button>
        <button
          type="button"
          class="text-accent hover:text-primary p-0.5 rounded cursor-pointer"
          :aria-label="videoState.paused ? 'Воспроизвести видео' : 'Пауза видео'"
          :title="videoState.paused ? 'Воспроизвести' : 'Пауза'"
          @click="api.videoControl('toggle')"
        >
          <Play v-if="videoState.paused" class="w-3.5 h-3.5" />
          <Pause v-else class="w-3.5 h-3.5" />
        </button>
        <button
          type="button"
          class="text-secondary hover:text-primary p-0.5 rounded cursor-pointer"
          aria-label="Перемотать на 5 секунд вперёд"
          title="Перемотать +5 сек"
          @click="api.videoControl('seek_delta', 5)"
        >
          <RotateCw class="w-3.5 h-3.5" />
        </button>
        <span class="dc-mono text-[11px] text-primary px-1">
          {{ formatTimecode(videoState.currentTime) }}
        </span>
        <button
          type="button"
          class="p-0.5 rounded cursor-pointer"
          :class="videoState.ducked ? 'text-warn' : 'text-secondary hover:text-primary'"
          :aria-label="videoState.ducked ? 'Вернуть громкость видео' : 'Приглушить видео для озвучки'"
          :title="videoState.ducked ? 'Вернуть громкость видео' : 'Приглушить видео (Duck)'"
          @click="api.videoControl(videoState.ducked ? 'duck_off' : 'duck_on', videoState.ducked ? undefined : project.duckVolume)"
        >
          <VolumeX v-if="videoState.ducked" class="w-3.5 h-3.5" />
          <Volume2 v-else class="w-3.5 h-3.5" />
        </button>
      </div>

      <!-- 1-click Local video launcher -->
      <button
        type="button"
        class="dc-btn py-1 px-2.5 shrink-0"
        title="Открыть локальный видеофайл (MP4, MKV, WebM)"
        @click="openLocalVideoPicker"
      >
        <Film class="w-3.5 h-3.5 text-accent shrink-0" />
        <span>Файл</span>
      </button>

      <!-- Safe AdBlock Shield -->
      <button
        type="button"
        class="dc-btn py-1 px-2 shrink-0"
        :class="adblock.config.enabled ? 'text-ok' : 'text-muted'"
        :title="
          adblock.config.enabled
            ? 'AdBlock включён — клик открывает панель защиты (Shift+клик переключает)'
            : 'AdBlock отключён — клик открывает панель защиты (Shift+клик включает)'
        "
        @click="onShieldClick"
      >
        <ShieldCheck v-if="adblock.config.enabled" class="w-3.5 h-3.5 shrink-0" />
        <ShieldOff v-else class="w-3.5 h-3.5 shrink-0" />
        <span class="tabular-nums dc-mono">{{ adblock.blockedTotal }}</span>
      </button>
    </div>
  </header>
</template>
