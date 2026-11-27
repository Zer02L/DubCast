<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { openUrl } from "@tauri-apps/plugin-opener";
import {
  CheckCircle2,
  ChevronDown,
  ChevronUp,
  ExternalLink,
  Eye,
  EyeOff,
  LogIn,
  LogOut,
  Plus,
  RefreshCw,
  Send,
  Sparkles,
  Trash2,
  Users,
} from "lucide-vue-next";
import { api } from "@/api/tauri";
import type {
  DiscordStatus,
  GuildInfo,
  RoleSyncReport,
  VoiceMember,
  VoiceRole,
} from "@/types/dubcast";

const ROLE_COLOR_TOKENS = [
  { label: "Бирюзовый", cssVar: "--role-cyan" },
  { label: "Изумрудный", cssVar: "--role-emerald" },
  { label: "Янтарный", cssVar: "--role-amber" },
  { label: "Коралловый", cssVar: "--role-rose" },
  { label: "Небесный", cssVar: "--role-sky" },
  { label: "Оранжевый", cssVar: "--role-orange" },
];

const props = defineProps<{
  discord: DiscordStatus;
  savedToken: string;
  rememberToken: boolean;
  lastGuildId: string | null;
  lastVoiceChannelId: string | null;
  lastTextChannelId: string | null;
  guilds: GuildInfo[];
  voiceMembers: VoiceMember[];
  roles: VoiceRole[];
}>();

const tokenInput = ref(props.savedToken);
const rememberDraft = ref(props.rememberToken);
const showToken = ref(false);
const selectedGuildId = ref(props.lastGuildId ?? "");
const selectedVoiceChannelId = ref(props.lastVoiceChannelId ?? "");
const selectedTextChannelId = ref(props.lastTextChannelId ?? "");
const showConnectionSetup = ref(false);

const newRoleName = ref("");
const newRoleNotes = ref("");
const newRoleVar = ref(ROLE_COLOR_TOKENS[0].cssVar);

const busy = ref(false);
const feedbackMsg = ref<string | null>(null);
const errorMsg = ref<string | null>(null);
const syncReport = ref<RoleSyncReport | null>(null);

watch(
  () => props.savedToken,
  (val) => {
    if (!tokenInput.value && val) tokenInput.value = val;
  },
);

watch(
  () => props.guilds,
  (list) => {
    if (!list.length) return;
    if (!list.some((g) => g.id === selectedGuildId.value)) {
      selectedGuildId.value = list[0].id;
    }
    const g = list.find((item) => item.id === selectedGuildId.value);
    if (g) {
      if (!g.voiceChannels.some((c) => c.id === selectedVoiceChannelId.value)) {
        selectedVoiceChannelId.value = g.voiceChannels[0]?.id ?? "";
      }
      if (!g.textChannels.some((c) => c.id === selectedTextChannelId.value)) {
        selectedTextChannelId.value = g.textChannels[0]?.id ?? "";
      }
    }
  },
  { immediate: true, deep: true },
);

const currentGuild = computed(() =>
  props.guilds.find((g) => g.id === selectedGuildId.value),
);

const isInActiveRoom = computed(
  () =>
    props.discord.phase === "ready" &&
    (Boolean(props.discord.connectedChannelId) || props.discord.demoMode),
);

function resolveCssVarColor(cssVar: string): string {
  const val = getComputedStyle(document.documentElement).getPropertyValue(cssVar).trim();
  return val || "var(--accent)";
}

async function connectBot() {
  busy.value = true;
  errorMsg.value = null;
  feedbackMsg.value = null;
  try {
    await api.discordConnect(tokenInput.value, rememberDraft.value);
  } catch (err) {
    errorMsg.value = String(err);
  } finally {
    busy.value = false;
  }
}

async function disconnectBot() {
  busy.value = true;
  errorMsg.value = null;
  syncReport.value = null;
  try {
    await api.discordDisconnect();
    showConnectionSetup.value = false;
  } catch (err) {
    errorMsg.value = String(err);
  } finally {
    busy.value = false;
  }
}

async function joinVoice() {
  if (!selectedGuildId.value || !selectedVoiceChannelId.value) return;
  busy.value = true;
  errorMsg.value = null;
  try {
    await api.discordJoinVoice(selectedGuildId.value, selectedVoiceChannelId.value);
    showConnectionSetup.value = false;
  } catch (err) {
    errorMsg.value = String(err);
  } finally {
    busy.value = false;
  }
}

async function leaveVoice() {
  busy.value = true;
  errorMsg.value = null;
  try {
    await api.discordLeaveVoice();
  } catch (err) {
    errorMsg.value = String(err);
  } finally {
    busy.value = false;
  }
}

async function toggleDemo(enabled: boolean, signal: boolean) {
  busy.value = true;
  errorMsg.value = null;
  feedbackMsg.value = null;
  try {
    await api.demoRoomToggle(enabled, signal);
    if (!enabled) showConnectionSetup.value = false;
  } catch (err) {
    errorMsg.value = String(err);
  } finally {
    busy.value = false;
  }
}

async function addRole() {
  const name = newRoleName.value.trim();
  if (!name) return;
  errorMsg.value = null;
  try {
    await api.rolesUpsert({
      id: "",
      name,
      color: resolveCssVarColor(newRoleVar.value),
      notes: newRoleNotes.value.trim(),
      discordRoleId: null,
      assignedUserId: null,
    });
    newRoleName.value = "";
    newRoleNotes.value = "";
  } catch (err) {
    errorMsg.value = String(err);
  }
}

async function syncRolesToDiscord() {
  const targetGuild = props.discord.connectedGuildId || selectedGuildId.value;
  if (!targetGuild) {
    errorMsg.value = "Выберите сервер Discord";
    return;
  }
  busy.value = true;
  errorMsg.value = null;
  syncReport.value = null;
  try {
    syncReport.value = await api.discordSyncRoles(targetGuild);
  } catch (err) {
    errorMsg.value = String(err);
  } finally {
    busy.value = false;
  }
}

async function postRoleBoard() {
  if (!selectedTextChannelId.value) {
    errorMsg.value = "Выберите текстовый канал для доски ролей";
    return;
  }
  busy.value = true;
  errorMsg.value = null;
  feedbackMsg.value = null;
  try {
    await api.discordPostRoleBoard(selectedTextChannelId.value);
    feedbackMsg.value = "Интерактивная доска ролей отправлена в Discord";
  } catch (err) {
    errorMsg.value = String(err);
  } finally {
    busy.value = false;
  }
}

async function openInvite() {
  if (props.discord.inviteUrl) {
    await openUrl(props.discord.inviteUrl);
  }
}
</script>

<template>
  <div class="p-2.5 space-y-2.5">
    <!-- Collapsed Active Room Summary Banner -->
    <section
      v-if="isInActiveRoom && !showConnectionSetup"
      class="bg-surface border border-ok rounded-md p-2.5 space-y-2"
    >
      <div class="flex items-center justify-between gap-2">
        <div class="min-w-0">
          <div class="text-xs font-semibold text-ok flex items-center gap-1.5 truncate">
            <span class="w-2 h-2 rounded-full bg-ok shrink-0" />
            <span class="truncate">
              {{
                discord.demoMode
                  ? "Тестовая комната (Demo)"
                  : `${discord.botTag || "Бот"} · #${discord.connectedChannelName}`
              }}
            </span>
          </div>
          <div class="text-[11px] text-muted tabular-nums">
            Участников в канале: {{ voiceMembers.length }}
          </div>
        </div>

        <div class="flex items-center gap-1 shrink-0">
          <button
            v-if="discord.demoMode"
            type="button"
            class="dc-btn py-1 px-2 text-[11px]"
            :class="discord.demoSignal ? 'dc-btn-primary' : ''"
            :disabled="busy"
            @click="toggleDemo(true, !discord.demoSignal)"
          >
            {{ discord.demoSignal ? "Сигнал ВКЛ" : "Тишина" }}
          </button>
          <button
            type="button"
            class="dc-btn py-1 px-2 text-[11px]"
            @click="showConnectionSetup = true"
          >
            <span>Настройки</span>
            <ChevronDown class="w-3 h-3" />
          </button>
          <button
            type="button"
            class="dc-btn py-1 px-2 text-[11px]"
            :disabled="busy"
            @click="discord.demoMode ? toggleDemo(false, false) : leaveVoice()"
          >
            <LogOut class="w-3 h-3" />
            <span>Выйти</span>
          </button>
        </div>
      </div>
    </section>

    <!-- Full Connection Setup (shown when idle or expanded) -->
    <template v-else>
      <div v-if="isInActiveRoom" class="flex justify-end">
        <button
          type="button"
          class="dc-btn py-1 px-2 text-[11px]"
          @click="showConnectionSetup = false"
        >
          <span>Свернуть настройки подключения</span>
          <ChevronUp class="w-3 h-3" />
        </button>
      </div>

      <!-- Bot connection -->
      <section class="bg-surface border border-subtle rounded-md p-2.5 space-y-2">
        <div class="flex items-center justify-between gap-2">
          <span class="text-xs font-semibold text-primary">Discord-бот (Voice + Роли)</span>
          <span
            class="text-[11px] px-2 py-0.5 rounded border tabular-nums"
            :class="
              discord.phase === 'ready'
                ? 'text-ok border-ok bg-canvas'
                : discord.phase === 'error'
                  ? 'text-rec border-rec bg-canvas'
                  : 'text-muted border-subtle bg-canvas'
            "
          >
            {{
              discord.phase === "ready"
                ? discord.botTag || "Готов"
                : discord.phase === "connecting"
                  ? "Подключение…"
                  : discord.phase === "error"
                    ? "Ошибка"
                    : "Отключён"
            }}
          </span>
        </div>

        <div class="flex items-center gap-1.5">
          <input
            v-model="tokenInput"
            :type="showToken ? 'text' : 'password'"
            class="dc-input flex-1 dc-mono"
            placeholder="Discord Bot Token"
            :disabled="discord.phase === 'ready' && !discord.demoMode"
            aria-label="Discord Bot Token"
          />
          <button
            type="button"
            class="dc-btn px-2"
            :aria-label="showToken ? 'Скрыть токен' : 'Показать токен'"
            :title="showToken ? 'Скрыть токен' : 'Показать токен'"
            @click="showToken = !showToken"
          >
            <EyeOff v-if="showToken" class="w-3.5 h-3.5" />
            <Eye v-else class="w-3.5 h-3.5" />
          </button>
        </div>

        <div class="flex items-center justify-between gap-2 flex-wrap">
          <label class="inline-flex items-center gap-1.5 text-xs text-secondary cursor-pointer">
            <input v-model="rememberDraft" type="checkbox" class="accent-accent" />
            <span>Сохранить токен локально</span>
          </label>

          <div class="flex items-center gap-1.5">
            <button
              v-if="discord.inviteUrl"
              type="button"
              class="dc-btn"
              @click="openInvite"
            >
              <ExternalLink class="w-3.5 h-3.5" />
              <span>Пригласить бота</span>
            </button>

            <button
              v-if="discord.phase === 'ready' && !discord.demoMode"
              type="button"
              class="dc-btn"
              :disabled="busy"
              @click="disconnectBot"
            >
              <LogOut class="w-3.5 h-3.5" />
              <span>Отключить</span>
            </button>
            <button
              v-else
              type="button"
              class="dc-btn dc-btn-primary"
              :disabled="busy || !tokenInput.trim()"
              @click="connectBot"
            >
              <LogIn class="w-3.5 h-3.5" />
              <span>Подключить</span>
            </button>
          </div>
        </div>

        <p class="text-[11px] text-muted leading-snug">
          Нужны стандартные права бота: Connect, Speak (не требуется), Send Messages и Manage Roles.
          Privileged Intents не нужны.
        </p>
        <p v-if="discord.error" class="text-xs text-rec bg-canvas border border-rec rounded p-2">
          {{ discord.error }}
        </p>
      </section>

      <!-- Demo room simulator -->
      <section class="bg-surface border border-subtle rounded-md p-2.5 space-y-2">
        <div class="flex items-center justify-between gap-2">
          <div>
            <div class="text-xs font-semibold text-primary">Тестовая комната (без токена)</div>
            <div class="text-[11px] text-muted">
              Эмулирует 3 актёров голосового канала для проверки дорожек и ролей
            </div>
          </div>
          <button
            type="button"
            class="dc-btn"
            :class="discord.demoMode ? 'dc-btn-primary' : ''"
            :disabled="busy"
            @click="toggleDemo(!discord.demoMode, true)"
          >
            <Sparkles class="w-3.5 h-3.5" />
            <span>{{ discord.demoMode ? "Выключить Demo" : "Запустить 3 актёров" }}</span>
          </button>
        </div>
        <div v-if="discord.demoMode" class="flex items-center justify-between text-xs pt-1 border-t border-subtle">
          <span class="text-secondary">Тестовый голосовой сигнал в дорожки</span>
          <button
            type="button"
            class="dc-btn py-1"
            @click="toggleDemo(true, !discord.demoSignal)"
          >
            {{ discord.demoSignal ? "Сигнал ВКЛ" : "Тишина" }}
          </button>
        </div>
      </section>

      <!-- Guild & Voice channel selection -->
      <section
        v-if="discord.phase === 'ready' && !discord.demoMode"
        class="bg-surface border border-subtle rounded-md p-2.5 space-y-2"
      >
        <div class="text-xs font-semibold text-primary">Выбор сервера и голосового канала</div>

        <div v-if="guilds.length === 0" class="text-xs text-muted py-2">
          Серверы не найдены. Пригласите бота на сервер кнопкой выше.
        </div>

        <template v-else>
          <div class="grid grid-cols-2 gap-2">
            <label class="block">
              <span class="block text-[11px] text-muted mb-1">Сервер</span>
              <select v-model="selectedGuildId" class="dc-select w-full">
                <option v-for="g in guilds" :key="g.id" :value="g.id">{{ g.name }}</option>
              </select>
            </label>
            <label class="block">
              <span class="block text-[11px] text-muted mb-1">Голосовой канал</span>
              <select v-model="selectedVoiceChannelId" class="dc-select w-full">
                <option
                  v-for="ch in currentGuild?.voiceChannels ?? []"
                  :key="ch.id"
                  :value="ch.id"
                >
                  {{ ch.name }} ({{ ch.userCount }})
                </option>
              </select>
            </label>
          </div>

          <div class="flex items-center justify-between gap-2">
            <span class="text-xs text-secondary truncate">
              {{
                discord.connectedChannelName
                  ? `В канале: ${discord.connectedChannelName}`
                  : "Бот вне голосового канала"
              }}
            </span>
            <div class="flex items-center gap-1.5 shrink-0">
              <button
                v-if="discord.connectedChannelId"
                type="button"
                class="dc-btn"
                :disabled="busy"
                @click="leaveVoice"
              >
                Выйти
              </button>
              <button
                type="button"
                class="dc-btn dc-btn-primary"
                :disabled="busy || !selectedVoiceChannelId"
                @click="joinVoice"
              >
                Войти и слушать
              </button>
            </div>
          </div>
        </template>
      </section>
    </template>

    <!-- Active Voice Channel participants -->
    <section class="bg-surface border border-subtle rounded-md p-2.5 space-y-2">
      <div class="flex items-center justify-between text-xs">
        <span class="font-semibold text-primary flex items-center gap-1.5">
          <Users class="w-3.5 h-3.5 text-accent" />
          Участники канала (<span class="tabular-nums">{{ voiceMembers.length }}</span>)
        </span>
        <span class="text-[11px] text-muted">1 участник = 1 дорожка</span>
      </div>

      <div v-if="voiceMembers.length === 0" class="text-xs text-muted">
        В голосовом канале пока никого нет.
      </div>
      <div v-else class="flex flex-wrap gap-1.5">
        <span
          v-for="m in voiceMembers"
          :key="m.userId"
          class="inline-flex items-center gap-1.5 px-2 py-1 rounded bg-canvas border border-subtle text-xs text-primary"
        >
          <span class="w-1.5 h-1.5 rounded-full" :class="m.selfMute ? 'bg-warn' : 'bg-ok'" />
          <span>{{ m.displayName }}</span>
          <span v-if="m.selfMute" class="text-[10px] text-muted">(mute)</span>
        </span>
      </div>
    </section>

    <!-- Role Distribution Matrix -->
    <section class="bg-surface border border-subtle rounded-md p-2.5 space-y-2.5">
      <div class="flex items-center justify-between">
        <span class="text-xs font-semibold text-primary">Распределение голосовых ролей</span>
        <span class="text-[11px] text-muted tabular-nums">{{ roles.length }} ролей</span>
      </div>

      <!-- Add role form -->
      <form class="space-y-2 bg-canvas border border-subtle rounded p-2" @submit.prevent="addRole">
        <div class="grid grid-cols-[1fr_1fr] gap-2">
          <input
            v-model="newRoleName"
            type="text"
            class="dc-input w-full"
            placeholder="Персонаж (напр. Фрирен)"
            aria-label="Название голосовой роли"
          />
          <input
            v-model="newRoleNotes"
            type="text"
            class="dc-input w-full"
            placeholder="Заметка (спокойный голос)"
            aria-label="Заметка к роли"
          />
        </div>
        <div class="flex items-center justify-between gap-2">
          <div class="flex items-center gap-1.5">
            <button
              v-for="c in ROLE_COLOR_TOKENS"
              :key="c.cssVar"
              type="button"
              class="w-4 h-4 rounded-full border cursor-pointer"
              :class="newRoleVar === c.cssVar ? 'border-primary scale-110' : 'border-subtle'"
              :style="{ backgroundColor: `var(${c.cssVar})` }"
              :aria-label="`Цвет роли: ${c.label}`"
              :title="c.label"
              @click="newRoleVar = c.cssVar"
            />
          </div>
          <button type="submit" class="dc-btn dc-btn-primary" :disabled="!newRoleName.trim()">
            <Plus class="w-3.5 h-3.5" />
            <span>Добавить роль</span>
          </button>
        </div>
      </form>

      <!-- Roles list -->
      <div v-if="roles.length === 0" class="text-xs text-muted py-2 text-center">
        Добавьте роли персонажей, чтобы распределить их между актёрами и синхронизировать с Discord.
      </div>
      <div v-else class="space-y-1.5">
        <div
          v-for="r in roles"
          :key="r.id"
          class="bg-canvas border border-subtle rounded p-2 flex items-center gap-2"
        >
          <span
            class="w-2.5 h-2.5 rounded-full shrink-0"
            :style="{ backgroundColor: r.color }"
          />
          <div class="min-w-0 flex-1">
            <div class="flex items-center gap-1.5">
              <span class="font-medium text-primary truncate">{{ r.name }}</span>
              <CheckCircle2
                v-if="r.discordRoleId"
                class="w-3 h-3 text-ok shrink-0"
                title="Связана с ролью на сервере Discord"
              />
            </div>
            <div v-if="r.notes" class="text-[11px] text-muted truncate">{{ r.notes }}</div>
          </div>

          <select
            :value="r.assignedUserId ?? ''"
            class="dc-select w-36 text-xs shrink-0"
            :aria-label="`Актёр для роли ${r.name}`"
            @change="
              api.rolesAssign(r.id, ($event.target as HTMLSelectElement).value || null)
            "
          >
            <option value="">Свободна</option>
            <option v-for="m in voiceMembers" :key="m.userId" :value="m.userId">
              {{ m.displayName }}
            </option>
          </select>

          <button
            type="button"
            class="dc-btn px-1.5 py-1 text-muted hover:text-rec shrink-0"
            :aria-label="`Удалить роль ${r.name}`"
            :title="`Удалить роль ${r.name}`"
            @click="api.rolesDelete(r.id)"
          >
            <Trash2 class="w-3.5 h-3.5" />
          </button>
        </div>
      </div>

      <!-- Discord Role Sync & Interactive Cast Board -->
      <div class="pt-2 border-t border-subtle space-y-2">
        <button
          type="button"
          class="dc-btn dc-btn-primary w-full"
          :disabled="busy || roles.length === 0 || discord.phase !== 'ready'"
          @click="syncRolesToDiscord"
        >
          <RefreshCw class="w-3.5 h-3.5" />
          <span>Синхронизировать роли в Discord</span>
        </button>

        <div
          v-if="discord.phase === 'ready' && !discord.demoMode && (currentGuild?.textChannels.length ?? 0) > 0"
          class="flex items-center gap-1.5"
        >
          <select
            v-model="selectedTextChannelId"
            class="dc-select flex-1 min-w-0"
            aria-label="Текстовый канал для доски ролей"
          >
            <option
              v-for="tc in currentGuild?.textChannels ?? []"
              :key="tc.id"
              :value="tc.id"
            >
              #{{ tc.name }}
            </option>
          </select>
          <button
            type="button"
            class="dc-btn shrink-0"
            :disabled="busy || !selectedTextChannelId || roles.length === 0"
            @click="postRoleBoard"
          >
            <Send class="w-3.5 h-3.5 text-accent" />
            <span>Отправить доску ролей</span>
          </button>
        </div>
      </div>

      <div v-if="syncReport" class="bg-canvas border border-ok rounded p-2 text-xs space-y-1">
        <div class="text-ok font-medium tabular-nums">
          Синхронизировано: создано {{ syncReport.created }}, выдано {{ syncReport.assigned }},
          снято {{ syncReport.removed }}
        </div>
        <div v-for="(w, i) in syncReport.warnings" :key="i" class="text-warn text-[11px]">
          {{ w }}
        </div>
      </div>

      <p v-if="feedbackMsg" class="text-xs text-ok bg-canvas border border-ok rounded p-2">
        {{ feedbackMsg }}
      </p>
      <p v-if="errorMsg" class="text-xs text-rec bg-canvas border border-rec rounded p-2">
        {{ errorMsg }}
      </p>
    </section>
  </div>
</template>
