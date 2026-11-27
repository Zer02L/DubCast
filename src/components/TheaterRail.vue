<script setup lang="ts">
import { computed, ref } from "vue";
import { Flag, Maximize2, Mic, Pause, Play, Square } from "lucide-vue-next";
import { api, formatTimecode, trackActorName } from "@/api/tauri";
import type { RecordingStateSnapshot, TrackState } from "@/types/dubcast";

const props = defineProps<{
  tracks: TrackState[];
  recording: RecordingStateSnapshot;
}>();

defineEmits<{
  expand: [];
}>();

const busy = ref(false);

const activeRec = computed(
  () =>
    props.recording.status === "recording" ||
    props.recording.status === "paused" ||
    props.recording.status === "countdown",
);

async function toggleRec() {
  if (busy.value) return;
  busy.value = true;
  try {
    if (activeRec.value) {
      await api.recStop();
    } else {
      await api.recStart();
    }
  } finally {
    busy.value = false;
  }
}

async function togglePause() {
  if (props.recording.status === "paused") {
    await api.recResume();
  } else if (props.recording.status === "recording") {
    await api.recPause();
  }
}

function pipBorderClass(tr: TrackState): string {
  if (tr.peakDb > -2) return "border-rec bg-surface text-primary";
  if (tr.peakDb > -12) return "border-warn bg-surface text-primary";
  if (tr.speaking) return "border-ok bg-surface text-primary";
  return "border-subtle bg-canvas text-muted";
}

function meterWidthPct(rmsDb: number): number {
  const clamped = Math.max(-60, Math.min(0, rmsDb));
  return Math.round(((clamped + 60) / 60) * 100);
}
</script>

<template>
  <aside
    class="h-full w-full bg-panel border-l border-subtle flex flex-col items-center py-2.5 px-1.5 gap-2.5 select-none"
    aria-label="Компактная панель кинотеатра"
  >
    <button
      type="button"
      class="dc-btn p-2"
      aria-label="Развернуть студию озвучки"
      title="Развернуть студию"
      @click="$emit('expand')"
    >
      <Maximize2 class="w-4 h-4 text-accent" />
    </button>

    <button
      type="button"
      class="dc-btn p-2.5"
      :class="activeRec ? 'dc-btn-rec' : ''"
      :disabled="busy"
      :aria-label="activeRec ? 'Остановить запись' : 'Начать запись'"
      :title="activeRec ? 'Стоп запись (F9)' : 'Начать запись (F9)'"
      @click="toggleRec"
    >
      <Square v-if="activeRec" class="w-4 h-4" />
      <Mic v-else class="w-4 h-4 text-rec" />
    </button>

    <span
      v-if="activeRec"
      class="dc-mono text-[10px] font-semibold text-center leading-tight"
      :class="recording.status === 'recording' ? 'text-rec' : 'text-warn'"
    >
      {{
        recording.status === "countdown"
          ? `${recording.countdownRemaining}с`
          : formatTimecode(recording.elapsedSec)
      }}
    </span>

    <button
      v-if="recording.status === 'recording' || recording.status === 'paused'"
      type="button"
      class="dc-btn p-2"
      :aria-label="recording.status === 'paused' ? 'Продолжить запись' : 'Пауза записи'"
      :title="recording.status === 'paused' ? 'Продолжить (F10)' : 'Пауза (F10)'"
      @click="togglePause"
    >
      <Play v-if="recording.status === 'paused'" class="w-3.5 h-3.5 text-ok" />
      <Pause v-else class="w-3.5 h-3.5 text-warn" />
    </button>

    <button
      v-if="recording.status === 'recording'"
      type="button"
      class="dc-btn p-2"
      aria-label="Поставить метку реплики"
      title="Поставить метку (M)"
      @click="api.recAddMarker()"
    >
      <Flag class="w-3.5 h-3.5 text-warn" />
    </button>

    <div class="w-full border-t border-subtle my-0.5" />

    <!-- Speaker activity pips with signal level & role color -->
    <div class="flex-1 flex flex-col items-center gap-2 overflow-y-auto w-full">
      <div
        v-for="tr in tracks"
        :key="tr.id"
        class="relative w-9 h-9 rounded-full border-2 flex flex-col items-center justify-center text-[10px] font-semibold shrink-0"
        :class="pipBorderClass(tr)"
        :title="`${trackActorName(tr)}${tr.roleName ? ` — ${tr.roleName}` : ''} (${tr.peakDb <= -59 ? '-∞' : `${tr.peakDb.toFixed(0)} dB`})`"
      >
        <span
          v-if="tr.roleColor"
          class="absolute -top-0.5 -right-0.5 w-2.5 h-2.5 rounded-full border border-panel"
          :style="{ backgroundColor: tr.roleColor }"
        />
        <span class="leading-none">{{ trackActorName(tr).slice(0, 2).toUpperCase() }}</span>
        <span class="w-5 h-0.5 bg-panel rounded-full overflow-hidden mt-0.5">
          <span
            class="block h-full"
            :class="tr.peakDb > -2 ? 'bg-rec' : tr.peakDb > -12 ? 'bg-warn' : 'bg-ok'"
            :style="{ width: `${meterWidthPct(tr.rmsDb)}%` }"
          />
        </span>
      </div>
    </div>
  </aside>
</template>
