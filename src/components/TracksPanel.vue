<script setup lang="ts">
import { ref } from "vue";
import {
  CheckCircle2,
  Film,
  Flag,
  Mic,
  Radio,
  Users,
  Volume2,
  VolumeX,
} from "lucide-vue-next";
import { api, formatTimecode, trackActorName, trackKindLabel } from "@/api/tauri";
import type {
  DiscordStatus,
  RecordingStateSnapshot,
  TrackState,
  VideoState,
  VoiceRole,
} from "@/types/dubcast";

const props = defineProps<{
  roles: VoiceRole[];
  tracks: TrackState[];
  recording: RecordingStateSnapshot;
  videoState: VideoState;
  discord: DiscordStatus;
}>();

const emit = defineEmits<{
  openDiscord: [];
  openTakes: [];
}>();

const actionError = ref<string | null>(null);

async function assignTrackRole(track: TrackState, roleId: string) {
  actionError.value = null;
  const actorId =
    track.source.kind === "discord_user"
      ? track.source.userId
      : track.source.kind === "demo_actor"
        ? track.source.actorId
        : "local:mic";

  try {
    for (const r of props.roles) {
      if (r.assignedUserId === actorId && r.id !== roleId) {
        await api.rolesAssign(r.id, null);
      }
    }
    if (roleId) {
      await api.rolesAssign(roleId, actorId);
    }
  } catch (err) {
    actionError.value = String(err);
  }
}

async function enableLocalMic() {
  actionError.value = null;
  try {
    await api.localMicToggle(true);
  } catch (err) {
    actionError.value = String(err);
  }
}

async function seekVideoToMarker(videoTimeSec: number | null) {
  if (videoTimeSec === null) return;
  try {
    await api.videoControl("seek_to", videoTimeSec);
  } catch (err) {
    actionError.value = String(err);
  }
}

function meterScale(db: number): number {
  const clamped = Math.max(-60, Math.min(0, db));
  return Math.max(0.02, (clamped + 60) / 60);
}
</script>

<template>
  <div class="p-2.5 space-y-2.5">
    <p v-if="actionError" class="text-xs text-rec bg-canvas border border-rec rounded p-2">
      {{ actionError }}
    </p>

    <!-- Tracks list: 1 Discord VC user = 1 track -->
    <section class="space-y-2">
      <div class="flex items-center justify-between text-xs px-0.5">
        <span class="font-semibold text-primary">
          Дорожки записи (<span class="tabular-nums">{{ tracks.length }}</span>)
        </span>
        <span class="text-[11px] text-muted">1 участник VC = 1 WAV</span>
      </div>

      <!-- 3-step onboarding checklist when no tracks exist -->
      <div
        v-if="tracks.length === 0"
        class="bg-surface border border-subtle rounded-md p-3 space-y-2.5"
      >
        <div class="text-xs font-semibold text-primary">Быстрый старт озвучки</div>

        <ol class="space-y-2 text-xs">
          <li class="flex items-start gap-2">
            <CheckCircle2
              v-if="videoState.hasVideo"
              class="w-4 h-4 text-ok shrink-0 mt-0.5"
            />
            <Film v-else class="w-4 h-4 text-accent shrink-0 mt-0.5" />
            <div class="min-w-0">
              <div class="font-medium text-primary">1. Откройте видео или серию</div>
              <div class="text-[11px] text-muted">
                {{
                  videoState.hasVideo
                    ? `Видео готово (${formatTimecode(videoState.currentTime)})`
                    : "Откройте аниме-сайт слева или нажмите «Файл» в верхней панели."
                }}
              </div>
            </div>
          </li>

          <li class="flex items-start gap-2">
            <Users class="w-4 h-4 text-accent shrink-0 mt-0.5" />
            <div class="min-w-0 flex-1 space-y-1.5">
              <div class="font-medium text-primary">2. Подключите голоса</div>
              <div class="text-[11px] text-muted">
                {{
                  discord.connectedChannelName
                    ? `Канал #${discord.connectedChannelName} пуст — дождитесь актёров`
                    : "Подключите Discord-бота, запустите Demo (3 актёра) или свой микрофон."
                }}
              </div>
              <div class="flex flex-wrap gap-1.5">
                <button type="button" class="dc-btn dc-btn-primary py-1" @click="emit('openDiscord')">
                  <Users class="w-3.5 h-3.5" />
                  <span>Настроить Discord / Demo</span>
                </button>
                <button type="button" class="dc-btn py-1" @click="enableLocalMic">
                  <Mic class="w-3.5 h-3.5" />
                  <span>Включить микрофон</span>
                </button>
              </div>
            </div>
          </li>

          <li class="flex items-start gap-2">
            <Radio class="w-4 h-4 text-rec shrink-0 mt-0.5" />
            <div class="min-w-0">
              <div class="font-medium text-primary">3. Начните запись</div>
              <div class="text-[11px] text-muted">
                Нажмите <strong class="text-primary">Запись</strong> на нижней панели или <kbd class="dc-kbd">F9</kbd>.
              </div>
            </div>
          </li>
        </ol>
      </div>

      <!-- Compact track cards -->
      <div v-else class="space-y-1.5">
        <article
          v-for="tr in tracks"
          :key="tr.id"
          class="bg-surface border border-l-[3px] rounded-md px-2.5 py-2 space-y-1.5"
          :class="tr.speaking ? 'border-ok' : 'border-subtle'"
          :style="{ borderLeftColor: tr.roleColor || 'var(--border-strong)' }"
        >
          <div class="flex items-center justify-between gap-2">
            <div class="min-w-0 flex items-center gap-1.5">
              <span
                class="w-2 h-2 rounded-full shrink-0"
                :class="tr.speaking ? 'bg-ok' : 'bg-muted'"
              />
              <span class="font-semibold text-xs text-primary truncate">{{ trackActorName(tr) }}</span>
              <span class="text-[10px] text-muted shrink-0">{{ trackKindLabel(tr) }}</span>
            </div>

            <div class="flex items-center gap-1 shrink-0">
              <button
                type="button"
                class="dc-btn px-1.5 py-0.5 text-[11px]"
                :class="tr.armed ? 'dc-btn-rec' : 'text-muted'"
                :aria-label="`Готовность к записи ${trackActorName(tr)}`"
                title="Включить/выключить запись этой дорожки (Arm)"
                @click="api.tracksUpdateControl(tr.id, { armed: !tr.armed })"
              >
                R
              </button>
              <button
                type="button"
                class="dc-btn px-1.5 py-0.5 text-[11px]"
                :class="tr.muted ? 'text-warn border-warn' : ''"
                :aria-label="`Заглушить дорожку ${trackActorName(tr)}`"
                title="Mute в мониторинге/миксе"
                @click="api.tracksUpdateControl(tr.id, { muted: !tr.muted })"
              >
                <VolumeX v-if="tr.muted" class="w-3 h-3" />
                <Volume2 v-else class="w-3 h-3" />
              </button>
              <span class="dc-mono text-[10px] text-secondary w-9 text-right shrink-0 whitespace-nowrap">
                {{ tr.gainDb >= 0 ? `+${tr.gainDb.toFixed(0)}` : tr.gainDb.toFixed(0) }}dB
              </span>
            </div>
          </div>

          <!-- Role selector + gain slider -->
          <div class="grid grid-cols-[1fr_92px] gap-2 items-center">
            <select
              :value="tr.roleId ?? ''"
              class="dc-select w-full py-1 text-xs"
              :aria-label="`Роль озвучки для ${trackActorName(tr)}`"
              @change="assignTrackRole(tr, ($event.target as HTMLSelectElement).value)"
            >
              <option value="">Без назначенной роли</option>
              <option v-for="r in roles" :key="r.id" :value="r.id">
                {{ r.name }}
              </option>
            </select>

            <input
              type="range"
              min="-12"
              max="12"
              step="0.5"
              :value="tr.gainDb"
              class="w-full accent-accent"
              :aria-label="`Усиление дорожки ${trackActorName(tr)}`"
              @input="
                api.tracksUpdateControl(tr.id, {
                  gainDb: Number(($event.target as HTMLInputElement).value),
                })
              "
            />
          </div>

          <!-- VU Meter -->
          <div class="flex items-center gap-2">
            <div class="dc-meter-track flex-1">
              <div
                class="dc-meter-fill"
                :data-hot="tr.peakDb > -12"
                :data-clip="tr.peakDb > -2"
                :style="{ transform: `scaleX(${meterScale(tr.rmsDb)})` }"
              />
            </div>
            <span class="dc-mono text-[10px] text-muted w-12 text-right shrink-0 whitespace-nowrap">
              {{ tr.peakDb <= -59 ? "-∞" : `${tr.peakDb.toFixed(0)} dB` }}
            </span>
          </div>
        </article>
      </div>
    </section>

    <!-- Live Markers -->
    <section
      v-if="recording.markers.length > 0"
      class="bg-surface border border-subtle rounded-md p-2.5 space-y-1.5"
    >
      <div class="flex items-center justify-between text-xs">
        <span class="font-semibold text-primary flex items-center gap-1.5">
          <Flag class="w-3.5 h-3.5 text-warn" />
          Метки дубля (<span class="tabular-nums">{{ recording.markers.length }}</span>)
        </span>
        <span class="text-[11px] text-muted">клик → кадр видео</span>
      </div>

      <div class="max-h-28 overflow-y-auto divide-y divide-subtle">
        <button
          v-for="m in recording.markers"
          :key="m.id"
          type="button"
          class="w-full py-1 flex items-center justify-between text-xs text-left hover:bg-hover rounded px-1 cursor-pointer"
          :disabled="m.videoTimeSec === null"
          @click="seekVideoToMarker(m.videoTimeSec)"
        >
          <span class="text-primary truncate">{{ m.label }}</span>
          <span class="dc-mono text-muted shrink-0 ml-2 whitespace-nowrap">
            {{ formatTimecode(m.recTimeSec) }}
            <template v-if="m.videoTimeSec !== null">
              · vid {{ formatTimecode(m.videoTimeSec) }}
            </template>
          </span>
        </button>
      </div>
    </section>

    <div class="flex justify-end pt-0.5">
      <button type="button" class="dc-btn py-1 text-xs" @click="emit('openTakes')">
        <span>Перейти к тейкам →</span>
      </button>
    </div>
  </div>
</template>
