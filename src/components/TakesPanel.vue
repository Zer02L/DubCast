<script setup lang="ts">
import { computed, onUnmounted, ref, watch } from "vue";
import {
  ExternalLink,
  FileAudio,
  FolderOpen,
  Layers,
  Pause,
  Play,
  Square,
  Trash2,
  Volume2,
  VolumeX,
} from "lucide-vue-next";
import { api, formatTimecode } from "@/api/tauri";
import { useTakePlayback } from "@/composables/useTakePlayback";
import type { BridgeInfo, LayoutMode, TakeMetadata } from "@/types/dubcast";

const props = defineProps<{
  takes: TakeMetadata[];
  bridge: BridgeInfo;
  layoutMode: LayoutMode;
}>();

const selectedTakeId = ref<string | null>(null);
const mixState = ref<Record<string, { muted: boolean; solo: boolean; gainDb: number }>>({});
const exportStatus = ref<string | null>(null);
const exportError = ref<string | null>(null);
const busyExport = ref(false);
const confirmDeleteId = ref<string | null>(null);
let deleteResetTimer: ReturnType<typeof setTimeout> | null = null;

const {
  audioLoading,
  audioError,
  isPlaying,
  playheadSec,
  stopPlayback,
  togglePlay,
  seekTo,
  toggleMute,
  toggleSolo,
  setGain,
  buildOverrides,
  unloadTake,
} = useTakePlayback(() => props.bridge, mixState);

const selectedTake = computed(
  () => props.takes.find((t) => t.id === selectedTakeId.value) ?? props.takes[0] ?? null,
);

function clearConfirmDelete() {
  if (deleteResetTimer !== null) {
    clearTimeout(deleteResetTimer);
    deleteResetTimer = null;
  }
  confirmDeleteId.value = null;
}

watch(selectedTakeId, () => {
  clearConfirmDelete();
});

const playheadPct = computed(() => {
  const take = selectedTake.value;
  if (!take || take.durationSec <= 0) return 0;
  return Math.max(0, Math.min(100, (playheadSec.value / take.durationSec) * 100));
});

function markerPct(recTimeSec: number): number {
  const take = selectedTake.value;
  if (!take || take.durationSec <= 0) return 0;
  return Math.max(0, Math.min(100, (recTimeSec / take.durationSec) * 100));
}

async function seekVideoToCue(videoTimeSec: number | null) {
  if (videoTimeSec === null) return;
  exportError.value = null;
  try {
    await api.videoControl("seek_to", videoTimeSec);
  } catch (err) {
    exportError.value = String(err);
  }
}

async function exportMixdown(take: TakeMetadata) {
  busyExport.value = true;
  exportError.value = null;
  exportStatus.value = null;
  try {
    const path = await api.takesExportMixdown(take.id, buildOverrides(take));
    exportStatus.value = `Микс WAV сохранён: ${path}`;
  } catch (err) {
    exportError.value = String(err);
  } finally {
    busyExport.value = false;
  }
}

async function exportReaper(take: TakeMetadata) {
  busyExport.value = true;
  exportError.value = null;
  exportStatus.value = null;
  try {
    const path = await api.takesExportReaper(take.id);
    exportStatus.value = `Проект Reaper сохранён: ${path}`;
  } catch (err) {
    exportError.value = String(err);
  } finally {
    busyExport.value = false;
  }
}

async function exportAudacity(take: TakeMetadata) {
  busyExport.value = true;
  exportError.value = null;
  exportStatus.value = null;
  try {
    const path = await api.takesExportAudacity(take.id);
    exportStatus.value = `Список Audacity (.lof) сохранён: ${path}`;
  } catch (err) {
    exportError.value = String(err);
  } finally {
    busyExport.value = false;
  }
}

async function handleDeleteClick(take: TakeMetadata) {
  if (confirmDeleteId.value !== take.id) {
    clearConfirmDelete();
    confirmDeleteId.value = take.id;
    deleteResetTimer = setTimeout(() => {
      confirmDeleteId.value = null;
      deleteResetTimer = null;
    }, 3000);
    return;
  }
  clearConfirmDelete();
  unloadTake(take.id);
  await api.takesDelete(take.id);
}

function waveformBars(peaks: number[]): number[] {
  if (!peaks || peaks.length === 0) {
    return new Array(48).fill(0.08);
  }
  return peaks;
}

onUnmounted(() => {
  clearConfirmDelete();
});
</script>

<template>
  <div class="p-2.5 space-y-2.5">
    <div v-if="takes.length === 0" class="bg-surface border border-subtle rounded-md p-5 text-center space-y-2">
      <p class="text-sm font-medium text-primary">Записанных тейков пока нет</p>
      <p class="text-xs text-secondary">
        Нажмите «Запись» на нижней панели — каждый голос из Discord сохранится в отдельный
        синхронизированный WAV-файл.
      </p>
    </div>

    <div
      v-else
      :class="layoutMode === 'wide' ? 'grid grid-cols-[200px_1fr] gap-3 items-start' : 'space-y-2.5'"
    >
      <!-- Takes selector list -->
      <section class="space-y-1.5">
        <div class="flex items-center justify-between text-xs px-0.5">
          <span class="font-semibold text-primary">
            Тейки (<span class="tabular-nums">{{ takes.length }}</span>)
          </span>
          <button type="button" class="dc-btn py-0.5 px-2 text-[11px]" @click="api.takesOpenFolder()">
            <FolderOpen class="w-3 h-3" />
            <span>Открыть все</span>
          </button>
        </div>

        <div
          class="overflow-y-auto space-y-1.5"
          :class="layoutMode === 'wide' ? 'max-h-[460px]' : 'max-h-36'"
        >
          <button
            v-for="t in takes"
            :key="t.id"
            type="button"
            class="w-full text-left rounded-md border p-2 cursor-pointer flex items-center justify-between gap-2"
            :class="
              selectedTake?.id === t.id
                ? 'bg-elevated border-accent'
                : 'bg-surface border-subtle hover:bg-hover'
            "
            @click="
              selectedTakeId = t.id;
              stopPlayback(true);
            "
          >
            <div class="min-w-0">
              <div class="text-xs font-semibold text-primary truncate">
                Take #{{ t.takeNumber }} · Ep {{ t.episode }}
              </div>
              <div class="text-[10px] text-muted truncate">
                {{ t.projectTitle }} · {{ t.tracks.length }} дор. · {{ t.markers.length }} мет.
              </div>
            </div>
            <span class="dc-mono text-[11px] text-accent shrink-0">
              {{ formatTimecode(t.durationSec) }}
            </span>
          </button>
        </div>
      </section>

      <!-- Selected take multitrack audition & DAW exporter -->
      <section
        v-if="selectedTake"
        class="bg-surface border border-subtle rounded-md p-2.5 space-y-2.5"
      >
        <div class="flex items-center justify-between gap-2">
          <div class="min-w-0">
            <div class="text-xs font-semibold text-primary truncate">
              Take #{{ selectedTake.takeNumber }} · {{ selectedTake.projectTitle }}
            </div>
            <div class="text-[11px] text-muted dc-mono truncate">
              {{ formatTimecode(playheadSec) }} / {{ formatTimecode(selectedTake.durationSec) }} ·
              {{ selectedTake.sampleRate }} Hz
            </div>
          </div>

          <div class="flex items-center gap-1 shrink-0">
            <button
              type="button"
              class="dc-btn dc-btn-primary py-1"
              :disabled="audioLoading"
              @click="togglePlay(selectedTake)"
            >
              <Pause v-if="isPlaying" class="w-3.5 h-3.5" />
              <Play v-else class="w-3.5 h-3.5" />
              <span>{{ audioLoading ? "Загрузка…" : isPlaying ? "Пауза" : "Слушать" }}</span>
            </button>
            <button
              type="button"
              class="dc-btn px-2 py-1"
              aria-label="Стоп прослушивание"
              title="Стоп"
              @click="stopPlayback(true)"
            >
              <Square class="w-3.5 h-3.5" />
            </button>
          </div>
        </div>

        <p v-if="audioError" class="text-xs text-rec bg-canvas border border-rec rounded p-2">
          {{ audioError }}
        </p>

        <!-- Mini-DAW Timeline Ruler -->
        <div class="relative h-5 border-b border-subtle flex items-center justify-between text-[10px] dc-mono text-muted px-0.5 select-none">
          <span>00:00</span>
          <span>{{ formatTimecode(selectedTake.durationSec / 2) }}</span>
          <span>{{ formatTimecode(selectedTake.durationSec) }}</span>

          <!-- Cue Marker Flags -->
          <button
            v-for="(m, idx) in selectedTake.markers"
            :key="m.id"
            type="button"
            class="absolute top-0 -translate-x-1/2 px-1 rounded bg-warn-soft border border-warn text-[9px] text-warn leading-tight cursor-pointer"
            :style="{ left: `${markerPct(m.recTimeSec)}%` }"
            :title="`${formatTimecode(m.recTimeSec)} — ${m.label}`"
            @click="seekTo(selectedTake, m.recTimeSec)"
          >
            M{{ idx + 1 }}
          </button>

          <!-- Ruler Playhead Tick -->
          <div
            class="absolute bottom-0 w-1 h-2 bg-accent -translate-x-1/2 pointer-events-none rounded-t"
            :style="{ left: `${playheadPct}%` }"
          />
        </div>

        <!-- Per-track waveforms with synchronized playhead & marker lines -->
        <div class="space-y-1.5">
          <div
            v-for="tr in selectedTake.tracks"
            :key="tr.trackId"
            class="bg-canvas border border-subtle rounded p-2 space-y-1"
          >
            <div class="flex items-center justify-between gap-2">
              <div class="min-w-0 flex items-center gap-1.5">
                <span
                  class="w-2 h-2 rounded-full shrink-0"
                  :style="{ backgroundColor: tr.roleColor || 'var(--accent)' }"
                />
                <span class="text-xs font-medium text-primary truncate">
                  {{ tr.roleName ? `${tr.roleName} (${tr.actorName})` : tr.actorName }}
                </span>
              </div>

              <div class="flex items-center gap-1 shrink-0">
                <button
                  type="button"
                  class="dc-btn px-1.5 py-0.5 text-[11px]"
                  :class="mixState[tr.trackId]?.solo ? 'dc-btn-primary' : ''"
                  title="Соло"
                  @click="toggleSolo(selectedTake, tr.trackId, tr.muted, tr.gainDb)"
                >
                  S
                </button>
                <button
                  type="button"
                  class="dc-btn px-1.5 py-0.5 text-[11px]"
                  :class="
                    (mixState[tr.trackId]?.muted ?? tr.muted) ? 'text-warn border-warn' : ''
                  "
                  aria-label="Mute дорожки в плеере"
                  title="Заглушить дорожку"
                  @click="toggleMute(selectedTake, tr.trackId, tr.muted, tr.gainDb)"
                >
                  <VolumeX
                    v-if="mixState[tr.trackId]?.muted ?? tr.muted"
                    class="w-3 h-3"
                  />
                  <Volume2 v-else class="w-3 h-3" />
                </button>
                <input
                  type="range"
                  min="-12"
                  max="12"
                  step="0.5"
                  :value="mixState[tr.trackId]?.gainDb ?? tr.gainDb"
                  class="w-16 accent-accent"
                  :aria-label="`Громкость ${tr.actorName}`"
                  @input="
                    setGain(
                      selectedTake,
                      tr.trackId,
                      Number(($event.target as HTMLInputElement).value),
                      tr.muted,
                      tr.gainDb,
                    )
                  "
                />
              </div>
            </div>

            <!-- SVG Waveform + Cue lines + Synchronized Playhead -->
            <svg
              viewBox="0 0 160 28"
              preserveAspectRatio="none"
              class="w-full h-7 rounded bg-panel cursor-pointer"
              @click="
                seekTo(
                  selectedTake,
                  (($event.offsetX / ($event.currentTarget as SVGSVGElement).clientWidth) || 0) *
                    selectedTake.durationSec,
                )
              "
            >
              <rect
                v-for="(pk, idx) in waveformBars(tr.waveformPeaks)"
                :key="idx"
                :x="(idx * 160) / waveformBars(tr.waveformPeaks).length"
                :y="14 - Math.max(1, pk * 13)"
                :width="Math.max(0.7, 160 / waveformBars(tr.waveformPeaks).length - 0.35)"
                :height="Math.max(2, pk * 26)"
                :fill="
                  (mixState[tr.trackId]?.muted ?? tr.muted)
                    ? 'var(--text-muted)'
                    : tr.roleColor || 'var(--accent)'
                "
                opacity="0.85"
              />
              <line
                v-for="m in selectedTake.markers"
                :key="`ln-${m.id}`"
                :x1="markerPct(m.recTimeSec) * 1.6"
                :x2="markerPct(m.recTimeSec) * 1.6"
                y1="0"
                y2="28"
                stroke="var(--warn)"
                stroke-width="0.8"
                stroke-dasharray="2 2"
                opacity="0.8"
              />
              <line
                :x1="playheadPct * 1.6"
                :x2="playheadPct * 1.6"
                y1="0"
                y2="28"
                stroke="var(--accent)"
                stroke-width="1.3"
              />
            </svg>
          </div>
        </div>

        <!-- Cue Markers jump list with optional video seek -->
        <div v-if="selectedTake.markers.length > 0" class="space-y-1">
          <div class="text-[11px] text-muted">Метки сцен и реплик</div>
          <div class="flex flex-wrap gap-1.5">
            <div
              v-for="(m, idx) in selectedTake.markers"
              :key="m.id"
              class="inline-flex items-center rounded border border-subtle bg-canvas overflow-hidden"
            >
              <button
                type="button"
                class="px-2 py-1 text-[11px] hover:bg-hover flex items-center gap-1 cursor-pointer"
                title="Перейти к метке в тейке"
                @click="seekTo(selectedTake, m.recTimeSec)"
              >
                <span class="dc-mono text-warn">M{{ idx + 1 }} {{ formatTimecode(m.recTimeSec) }}</span>
                <span class="text-primary max-w-[120px] truncate">{{ m.label }}</span>
              </button>
              <button
                v-if="m.videoTimeSec !== null"
                type="button"
                class="px-1.5 py-1 border-l border-subtle text-[10px] text-accent hover:bg-hover flex items-center gap-1 cursor-pointer"
                :title="`Перемотать видео в браузере к ${formatTimecode(m.videoTimeSec)}`"
                :aria-label="`Перемотать видео к метке ${m.label}`"
                @click="seekVideoToCue(m.videoTimeSec)"
              >
                <ExternalLink class="w-3 h-3" />
                <span>Кадр</span>
              </button>
            </div>
          </div>
        </div>

        <!-- Export actions -->
        <div class="pt-2 border-t border-subtle grid grid-cols-2 gap-1.5">
          <button
            type="button"
            class="dc-btn py-1"
            @click="api.takesOpenFolder(selectedTake.id)"
          >
            <FolderOpen class="w-3.5 h-3.5" />
            <span>Папка WAV</span>
          </button>
          <button
            type="button"
            class="dc-btn py-1"
            :disabled="busyExport"
            @click="exportMixdown(selectedTake)"
          >
            <FileAudio class="w-3.5 h-3.5 text-ok" />
            <span>Микс WAV</span>
          </button>
          <button
            type="button"
            class="dc-btn py-1"
            :disabled="busyExport"
            @click="exportReaper(selectedTake)"
          >
            <Layers class="w-3.5 h-3.5 text-accent" />
            <span>Reaper (.rpp)</span>
          </button>
          <button
            type="button"
            class="dc-btn py-1"
            :disabled="busyExport"
            @click="exportAudacity(selectedTake)"
          >
            <Layers class="w-3.5 h-3.5 text-secondary" />
            <span>Audacity (.lof)</span>
          </button>
        </div>

        <!-- Safe two-step delete -->
        <div class="flex justify-end">
          <button
            type="button"
            class="dc-btn py-1"
            :class="confirmDeleteId === selectedTake.id ? 'dc-btn-rec' : 'text-rec'"
            @click="handleDeleteClick(selectedTake)"
          >
            <Trash2 class="w-3.5 h-3.5" />
            <span>{{ confirmDeleteId === selectedTake.id ? "Подтвердить удаление?" : "Удалить тейк" }}</span>
          </button>
        </div>

        <p v-if="exportStatus" class="text-xs text-ok bg-canvas border border-ok rounded p-2 break-all">
          {{ exportStatus }}
        </p>
        <p v-if="exportError" class="text-xs text-rec bg-canvas border border-rec rounded p-2">
          {{ exportError }}
        </p>
      </section>
    </div>
  </div>
</template>
