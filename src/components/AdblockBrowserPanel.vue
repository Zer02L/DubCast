<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { open as openFileDialog } from "@tauri-apps/plugin-dialog";
import {
  BookmarkPlus,
  ChevronDown,
  ChevronUp,
  ExternalLink,
  Film,
  Plus,
  ShieldCheck,
  ShieldOff,
  Trash2,
} from "lucide-vue-next";
import { api } from "@/api/tauri";
import type {
  AdblockConfig,
  AdblockSnapshot,
  Bookmark,
  BrowserTabsSnapshot,
} from "@/types/dubcast";

const props = defineProps<{
  adblock: AdblockSnapshot;
  bookmarks: Bookmark[];
  browser: BrowserTabsSnapshot;
}>();

const cfgDraft = ref<AdblockConfig>({ ...props.adblock.config });
const customRulesDraft = ref(props.adblock.config.customRules);
const whitelistInput = ref("");
const bmTitle = ref("");
const bmUrl = ref("");
const showAdvanced = ref(false);
const panelError = ref<string | null>(null);
const panelInfo = ref<string | null>(null);

watch(
  () => props.adblock.config,
  (next) => {
    cfgDraft.value = { ...next };
    customRulesDraft.value = next.customRules;
  },
  { deep: true },
);

const currentHost = computed(() => {
  const tab = props.browser.tabs.find((t) => t.id === props.browser.activeTabId);
  if (!tab || tab.isStartPage || tab.isLocalVideo) return null;
  try {
    return new URL(tab.url).hostname;
  } catch {
    return null;
  }
});

const isCurrentWhitelisted = computed(() => {
  if (!currentHost.value) return false;
  return props.adblock.config.whitelistDomains.some(
    (d) => d.toLowerCase() === currentHost.value!.toLowerCase(),
  );
});

async function saveAdblockConfig(next: AdblockConfig) {
  panelError.value = null;
  try {
    await api.updateAdblockConfig(next);
  } catch (err) {
    panelError.value = String(err);
  }
}

async function applyCustomRules() {
  await saveAdblockConfig({
    ...cfgDraft.value,
    customRules: customRulesDraft.value,
  });
  panelInfo.value = "Пользовательские правила применены";
}

async function addWhitelistDomain() {
  const clean = whitelistInput.value.trim();
  if (!clean) return;
  await api.toggleWhitelist(clean);
  whitelistInput.value = "";
}

async function openLocalVideoPicker() {
  panelError.value = null;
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
      await api.openLocalVideo(selected);
    }
  } catch (err) {
    panelError.value = String(err);
  }
}

async function addBookmark() {
  const title = bmTitle.value.trim();
  let url = bmUrl.value.trim();
  if (!title || !url) return;
  if (!/^https?:\/\//i.test(url)) url = `https://${url}`;
  const next: Bookmark[] = [
    ...props.bookmarks,
    {
      id: `bm-${Date.now()}`,
      title,
      url,
      note: "Пользовательская закладка",
    },
  ];
  await api.saveBookmarks(next);
  bmTitle.value = "";
  bmUrl.value = "";
}

async function deleteBookmark(id: string) {
  await api.saveBookmarks(props.bookmarks.filter((b) => b.id !== id));
}
</script>

<template>
  <div class="p-2.5 space-y-2.5">
    <!-- Active site & AdBlock Master -->
    <section class="bg-surface border border-subtle rounded-md p-2.5 space-y-2.5">
      <div class="flex items-center justify-between gap-2">
        <div class="flex items-center gap-2 min-w-0">
          <ShieldCheck v-if="adblock.config.enabled" class="w-4 h-4 text-ok shrink-0" />
          <ShieldOff v-else class="w-4 h-4 text-muted shrink-0" />
          <div class="min-w-0">
            <div class="text-xs font-semibold text-primary truncate">
              {{ currentHost || "Встроенная страница" }}
            </div>
            <div class="text-[11px] text-muted tabular-nums">
              Заблокировано: {{ adblock.blockedTotal }} (попапов: {{ adblock.blockedPopups }})
            </div>
          </div>
        </div>
        <button
          type="button"
          class="dc-btn py-1 shrink-0"
          :class="adblock.config.enabled ? 'dc-btn-primary' : ''"
          @click="saveAdblockConfig({ ...cfgDraft, enabled: !cfgDraft.enabled })"
        >
          {{ adblock.config.enabled ? "Включён" : "Отключён" }}
        </button>
      </div>

      <button
        v-if="currentHost"
        type="button"
        class="dc-btn w-full py-1 text-xs"
        :class="isCurrentWhitelisted ? 'text-warn border-warn' : ''"
        @click="api.toggleWhitelist(currentHost)"
      >
        {{
          isCurrentWhitelisted
            ? `Включить защиту обратно для ${currentHost}`
            : `Добавить ${currentHost} в белый список`
        }}
      </button>

      <div class="grid grid-cols-2 gap-1.5 text-xs text-secondary pt-1 border-t border-subtle">
        <label class="flex items-center justify-between gap-1.5 bg-canvas border border-subtle rounded px-2 py-1 cursor-pointer">
          <span class="truncate">Видеореклама</span>
          <input
            v-model="cfgDraft.videoAds"
            type="checkbox"
            class="accent-accent"
            @change="saveAdblockConfig(cfgDraft)"
          />
        </label>
        <label class="flex items-center justify-between gap-1.5 bg-canvas border border-subtle rounded px-2 py-1 cursor-pointer">
          <span class="truncate">Попапы</span>
          <input
            v-model="cfgDraft.popups"
            type="checkbox"
            class="accent-accent"
            @change="saveAdblockConfig(cfgDraft)"
          />
        </label>
        <label class="flex items-center justify-between gap-1.5 bg-canvas border border-subtle rounded px-2 py-1 cursor-pointer">
          <span class="truncate">Баннеры</span>
          <input
            v-model="cfgDraft.banners"
            type="checkbox"
            class="accent-accent"
            @change="saveAdblockConfig(cfgDraft)"
          />
        </label>
        <label class="flex items-center justify-between gap-1.5 bg-canvas border border-subtle rounded px-2 py-1 cursor-pointer">
          <span class="truncate">Трекеры</span>
          <input
            v-model="cfgDraft.trackers"
            type="checkbox"
            class="accent-accent"
            @change="saveAdblockConfig(cfgDraft)"
          />
        </label>
        <label class="col-span-2 flex items-center justify-between gap-1.5 bg-canvas border border-subtle rounded px-2 py-1 cursor-pointer">
          <span>RU-аниме реклама (казино / ставки)</span>
          <input
            v-model="cfgDraft.ruAnimeAds"
            type="checkbox"
            class="accent-accent"
            @change="saveAdblockConfig(cfgDraft)"
          />
        </label>
      </div>
    </section>

    <!-- Anime Bookmarks & Local File -->
    <section class="bg-surface border border-subtle rounded-md p-2.5 space-y-2">
      <div class="flex items-center justify-between gap-2">
        <span class="text-xs font-semibold text-primary">Закладки аниме-сайтов</span>
        <button type="button" class="dc-btn py-1 px-2 text-[11px]" @click="openLocalVideoPicker">
          <Film class="w-3.5 h-3.5 text-accent" />
          <span>Локальное видео</span>
        </button>
      </div>

      <div class="space-y-1.5">
        <div
          v-for="b in bookmarks"
          :key="b.id"
          class="bg-canvas border border-subtle rounded p-2 flex items-center justify-between gap-2"
        >
          <button
            type="button"
            class="text-left min-w-0 flex-1 cursor-pointer"
            @click="api.navigate(b.url)"
          >
            <div class="text-xs font-medium text-primary truncate">{{ b.title }}</div>
            <div class="dc-mono text-[11px] text-accent truncate">{{ b.url }}</div>
          </button>
          <div class="flex items-center gap-1 shrink-0">
            <button
              type="button"
              class="dc-btn px-1.5 py-1"
              :aria-label="`Открыть ${b.title}`"
              :title="`Открыть ${b.title}`"
              @click="api.navigate(b.url)"
            >
              <ExternalLink class="w-3.5 h-3.5" />
            </button>
            <button
              type="button"
              class="dc-btn px-1.5 py-1 text-muted hover:text-rec"
              :aria-label="`Удалить закладку ${b.title}`"
              :title="`Удалить закладку ${b.title}`"
              @click="deleteBookmark(b.id)"
            >
              <Trash2 class="w-3.5 h-3.5" />
            </button>
          </div>
        </div>
      </div>

      <form class="grid grid-cols-[1fr_1fr_auto] gap-1.5 pt-1" @submit.prevent="addBookmark">
        <input v-model="bmTitle" type="text" class="dc-input" placeholder="Название" />
        <input v-model="bmUrl" type="text" class="dc-input" placeholder="https://..." />
        <button
          type="submit"
          class="dc-btn"
          aria-label="Добавить закладку"
          title="Добавить закладку"
          :disabled="!bmTitle.trim() || !bmUrl.trim()"
        >
          <BookmarkPlus class="w-3.5 h-3.5" />
        </button>
      </form>
    </section>

    <!-- Collapsible Advanced: Whitelist, Custom Rules & Live Blocked Log -->
    <section class="bg-surface border border-subtle rounded-md overflow-hidden">
      <button
        type="button"
        class="w-full px-2.5 py-2 flex items-center justify-between text-xs font-semibold text-primary hover:bg-hover cursor-pointer"
        @click="showAdvanced = !showAdvanced"
      >
        <span>
          Дополнительно: списки, правила и журнал
          <span class="dc-mono text-muted font-normal">({{ adblock.recentLogs.length }})</span>
        </span>
        <ChevronUp v-if="showAdvanced" class="w-3.5 h-3.5 text-muted" />
        <ChevronDown v-else class="w-3.5 h-3.5 text-muted" />
      </button>

      <div v-if="showAdvanced" class="p-2.5 pt-2 border-t border-subtle space-y-3">
        <!-- Whitelist & Custom Rules -->
        <div class="space-y-2">
          <div class="text-xs font-semibold text-primary">Белый список доменов</div>

          <form class="flex gap-1.5" @submit.prevent="addWhitelistDomain">
            <input
              v-model="whitelistInput"
              type="text"
              class="dc-input flex-1"
              placeholder="domain.org"
              aria-label="Добавить домен в белый список"
            />
            <button type="submit" class="dc-btn" :disabled="!whitelistInput.trim()">
              <Plus class="w-3.5 h-3.5" />
              <span>Добавить</span>
            </button>
          </form>

          <div v-if="adblock.config.whitelistDomains.length > 0" class="flex flex-wrap gap-1.5">
            <span
              v-for="dom in adblock.config.whitelistDomains"
              :key="dom"
              class="inline-flex items-center gap-1 px-2 py-0.5 rounded bg-canvas border border-subtle text-xs dc-mono"
            >
              <span>{{ dom }}</span>
              <button
                type="button"
                class="text-muted hover:text-rec"
                :aria-label="`Убрать ${dom} из белого списка`"
                :title="`Убрать ${dom}`"
                @click="api.toggleWhitelist(dom)"
              >
                <Trash2 class="w-3 h-3" />
              </button>
            </span>
          </div>

          <div class="pt-1 border-t border-subtle space-y-1.5">
            <span class="block text-[11px] text-muted">Свои правила AdBlock (по одному на строку)</span>
            <textarea
              v-model="customRulesDraft"
              rows="3"
              class="dc-textarea w-full dc-mono text-xs"
              placeholder="||ads.example.com^"
            />
            <button type="button" class="dc-btn" @click="applyCustomRules">
              Применить правила
            </button>
          </div>
        </div>

        <!-- Live Blocked Log -->
        <div class="pt-2 border-t border-subtle space-y-2">
          <div class="flex items-center justify-between">
            <span class="text-xs font-semibold text-primary">Журнал блокировок</span>
            <button
              type="button"
              class="dc-btn py-0.5 px-2 text-[11px]"
              :disabled="adblock.recentLogs.length === 0"
              @click="api.clearAdblockLog()"
            >
              Очистить
            </button>
          </div>

          <div v-if="adblock.recentLogs.length === 0" class="text-xs text-muted">
            Пока ничего не заблокировано в этой сессии.
          </div>
          <div v-else class="max-h-36 overflow-y-auto divide-y divide-subtle">
            <div
              v-for="log in adblock.recentLogs"
              :key="log.id"
              class="py-1.5 text-[11px] space-y-0.5"
            >
              <div class="flex items-center justify-between text-muted">
                <span class="text-warn">{{ log.category }}</span>
                <span class="dc-mono">{{ log.timestamp }}</span>
              </div>
              <div class="dc-mono text-secondary truncate">{{ log.url }}</div>
            </div>
          </div>
        </div>
      </div>
    </section>

    <p v-if="panelInfo" class="text-xs text-ok bg-canvas border border-ok rounded p-2">
      {{ panelInfo }}
    </p>
    <p v-if="panelError" class="text-xs text-rec bg-canvas border border-rec rounded p-2">
      {{ panelError }}
    </p>
  </div>
</template>
