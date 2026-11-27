<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import {
  ChevronDown,
  ChevronUp,
  Flag,
  Mic,
  MicOff,
  Pause,
  Play,
  Radio,
  RefreshCw,
  RotateCcw,
  RotateCw,
  Square,
  Volume2,
  VolumeX,
  X,
} from "lucide-vue-next";
import { api, formatTimecode } from "@/api/tauri";
import type {
  AudioInputDevice,
  LocalMicStatus,
  ProjectSettings,
  RecordingStateSnapshot,
  TrackState,
  VideoState,
} from "@/types/dubcast";

const props = defineProps<{
  project: ProjectSettings;
  tracks: TrackState[];
  recording: RecordingStateSnapshot;
  videoState: VideoState;
  localMic: LocalMicStatus;
}>();

const emit = defineEmits<{
  openDiscord: [];
}>();

const SPEED_PRESETS = [0.75, 1.0, 1.25, 1.5];

const micDevices = ref<AudioInputDevice[]>([]);
const selectedMic = ref("");
const showMicPicker = ref(false);
const markerText = ref("");
const actionError = ref<string | null>(null);
const recBusy = ref(false);

const armedCount = computed(() => props.tracks.filter((t) => t.armed).length);

const isActive = computed(
  () =>
    props.recording.status === "recording" ||
    props.recording.status === "paused" ||
    props.recording.status === "countdown",
);

const statusSummary = computed(() => {
  if (props.recording.status === "countdown") {
    return { text: `Старт через ${props.recording.countdownRemaining}с`, cls: "text-warn" };
  }
  if (props.recording.status === "recording") {
    return { text: `● Запись · ${props.recording.activeTrackCount} WAV`, cls: "text-rec" };
  }
  if (props.recording.status === "paused") {
    return { text: `Пауза · ${props.recording.activeTrackCount} WAV`, cls: "text-warn" };
  }
  if (props.tracks.length === 0) {
    return { text: "Нет дорожек →", cls: "text-muted" };
  }
  return { text: `Готов · ${armedCount.value}/${props.tracks.length} дор.`, cls: "text-muted" };
});

async function refreshMicDevices() {
  try {
    micDevices.value = await api.localMicListDevices();
    if (!micDevices.value.some((d) => d.name === selectedMic.value)) {
      const def = micDevices.value.find((d) => d.isDefault) ?? micDevices.value[0];
      selectedMic.value = def?.name ?? "";
    }
  } catch {
    micDevices.value = [];
  }
}

async function toggleMic() {
  actionError.value = null;
  try {
    await api.localMicToggle(!props.localMic.active, selectedMic.value || undefined);
  } catch (err) {
    actionError.value = String(err);
  }
}

async function handleRecStart() {
  if (recBusy.value) return;
  recBusy.value = true;
  actionError.value = null;
  try {
    await api.recStart();
  } catch (err) {
    actionError.value = String(err);
  } finally {
    recBusy.value = false;
  }
}

async function handleRecStop() {
  if (recBusy.value) return;
  recBusy.value = true;
  actionError.value = null;
  try {
    await api.recStop();
  } catch (err) {
    actionError.value = String(err);
  } finally {
    recBusy.value = false;
  }
}

async function handleTogglePause() {
  actionError.value = null;
  try {
    if (props.recording.status === "paused") {
      await api.recResume();
    } else {
      await api.recPause();
    }
  } catch (err) {
    actionError.value = String(err);
  }
}

async function handleAddMarker() {
  actionError.value = null;
  try {
    await api.recAddMarker(markerText.value);
    markerText.value = "";
  } catch (err) {
    actionError.value = String(err);
  }
}

async function cycleVideoRate() {
  const cur = props.videoState.playbackRate || 1.0;
  const next = SPEED_PRESETS.find((r) => r > cur + 0.05) ?? SPEED_PRESETS[0];
  try {
    await api.videoControl("set_rate", next);
  } catch (err) {
    actionError.value = String(err);
  }
}

async function toggleDuck() {
  try {
    if (props.videoState.ducked) {
      await api.videoControl("duck_off");
    } else {
      await api.videoControl("duck_on", props.project.duckVolume);
    }
  } catch (err) {
    actionError.value = String(err);
  }
}

onMounted(() => {
  void refreshMicDevices();
});
</script>

<template>
  <footer class="shrink-0 border-t border-subtle bg-canvas flex flex-col">
    <!-- Dismissible inline error strip -->
    <div
      v-if="actionError"
      class="px-2.5 py-1.5 bg-rec-soft border-b border-rec text-xs text-rec flex items-center justify-between gap-2"
    >
      <span class="truncate" :title="actionError">{{ actionError }}</span>
      <button
        type="button"
        class="hover:text-primary shrink-0 cursor-pointer"
        aria-label="Скрыть ошибку записи"
        @click="actionError = null"
      >
        <X class="w-3.5 h-3.5" />
      </button>
    </div>

    <!-- Collapsible local microphone selector -->
    <div
      v-if="showMicPicker"
      class="px-2.5 py-1.5 border-b border-subtle bg-surface flex items-center gap-1.5"
    >
      <select
        v-model="selectedMic"
        class="dc-select flex-1 min-w-0 py-1 text-xs"
        :disabled="localMic.active || micDevices.length === 0"
        aria-label="Выбор локального микрофона"
      >
        <option v-if="micDevices.length === 0" value="">Нет устройств ввода</option>
        <option v-for="d in micDevices" :key="d.name" :value="d.name">
          {{ d.name }}{{ d.isDefault ? " (по умолчанию)" : "" }}
        </option>
      </select>
      <button
        type="button"
        class="dc-btn p-1.5 shrink-0"
        aria-label="Обновить список микрофонов"
        title="Обновить список устройств"
        @click="refreshMicDevices"
      >
        <RefreshCw class="w-3.5 h-3.5" />
      </button>
    </div>

    <!-- Cue marker quick input while recording/paused -->
    <form
      v-if="recording.status === 'recording' || recording.status === 'paused'"
      class="px-2.5 py-1.5 border-b border-subtle bg-surface flex items-center gap-1.5"
      @submit.prevent="handleAddMarker"
    >
      <input
        v-model="markerText"
        type="text"
        class="dc-input flex-1 py-1 text-xs"
        placeholder="Подпись метки (Enter) или клавиша M"
        aria-label="Подпись метки реплики"
      />
      <button type="submit" class="dc-btn py-1 px-2 text-xs shrink-0">
        <Flag class="w-3.5 h-3.5 text-warn" />
        <span>Метка</span>
      </button>
    </form>

    <!-- Video sync row (when active tab has HTML5 video) -->
    <div
      v-if="videoState.hasVideo"
      class="px-2.5 py-1 border-b border-subtle bg-surface flex items-center justify-between gap-2 text-xs"
    >
      <div class="flex items-center gap-1 min-w-0">
        <button
          type="button"
          class="dc-btn px-1.5 py-0.5 text-[11px]"
          aria-label="Перемотать видео на 5 секунд назад"
          title="-5 сек"
          @click="api.videoControl('seek_delta', -5)"
        >
          <RotateCcw class="w-3 h-3" />
        </button>
        <button
          type="button"
          class="dc-btn px-2 py-0.5"
          :aria-label="videoState.paused ? 'Воспроизвести видео' : 'Пауза видео'"
          :title="videoState.paused ? 'Воспроизвести видео' : 'Пауза видео'"
          @click="api.videoControl('toggle')"
        >
          <Play v-if="videoState.paused" class="w-3 h-3 text-accent" />
          <Pause v-else class="w-3 h-3 text-accent" />
        </button>
        <button
          type="button"
          class="dc-btn px-1.5 py-0.5 text-[11px]"
          aria-label="Перемотать видео на 5 секунд вперёд"
          title="+5 сек"
          @click="api.videoControl('seek_delta', 5)"
        >
          <RotateCw class="w-3 h-3" />
        </button>
        <span class="dc-mono text-[11px] text-primary pl-1 truncate">
          {{ formatTimecode(videoState.currentTime) }}
          <template v-if="videoState.duration > 0">
            <span class="text-muted"> / {{ formatTimecode(videoState.duration) }}</span>
          </template>
        </span>
      </div>

      <div class="flex items-center gap-1 shrink-0">
        <button
          type="button"
          class="dc-btn px-1.5 py-0.5 text-[11px] dc-mono"
          title="Скорость видео (0.75× / 1.0× / 1.25× / 1.5×)"
          aria-label="Переключить скорость воспроизведения видео"
          @click="cycleVideoRate"
        >
          {{ Number(videoState.playbackRate.toFixed(2)) }}×
        </button>
        <button
          type="button"
          class="dc-btn px-2 py-0.5 text-[11px]"
          :class="videoState.ducked ? 'text-warn border-warn' : ''"
          :title="
            videoState.ducked
              ? 'Вернуть полную громкость видео'
              : `Приглушить видео до ${Math.round(project.duckVolume * 100)}%`
          "
          @click="toggleDuck"
        >
          <VolumeX v-if="videoState.ducked" class="w-3 h-3" />
          <Volume2 v-else class="w-3 h-3" />
          <span>Duck</span>
        </button>
      </div>
    </div>

    <!-- Main REC Transport Row -->
    <div class="bg-panel px-2.5 py-2 flex items-center justify-between gap-2">
      <div class="min-w-0">
        <button
          v-if="tracks.length === 0 && !isActive"
          type="button"
          class="text-[10px] uppercase tracking-wider font-semibold text-muted hover:text-accent cursor-pointer block text-left"
          @click="emit('openDiscord')"
        >
          {{ statusSummary.text }}
        </button>
        <div
          v-else
          class="text-[10px] uppercase tracking-wider font-semibold truncate"
          :class="statusSummary.cls"
        >
          {{ statusSummary.text }}
        </div>

        <div
          class="dc-mono text-base font-bold leading-tight"
          :class="
            recording.status === 'recording'
              ? 'text-rec'
              : recording.status === 'countdown' || recording.status === 'paused'
                ? 'text-warn'
                : 'text-primary'
          "
        >
          {{
            recording.status === "countdown"
              ? `00:0${recording.countdownRemaining}`
              : formatTimecode(recording.elapsedSec)
          }}
        </div>
      </div>

      <div class="flex items-center gap-1 shrink-0">
        <!-- Local Mic toggle + device drawer toggle -->
        <div class="flex items-center">
          <button
            type="button"
            class="dc-btn px-2 py-1.5 rounded-r-none border-r-0"
            :class="localMic.active ? 'dc-btn-primary' : ''"
            :title="localMic.active ? `Микрофон включён: ${localMic.deviceName || 'по умолчанию'}` : 'Включить свой микрофон'"
            :aria-label="localMic.active ? 'Выключить локальный микрофон' : 'Включить локальный микрофон'"
            @click="toggleMic"
          >
            <Mic v-if="localMic.active" class="w-3.5 h-3.5" />
            <MicOff v-else class="w-3.5 h-3.5" />
          </button>
          <button
            type="button"
            class="dc-btn px-1 py-1.5 rounded-l-none"
            aria-label="Выбрать микрофон"
            title="Выбрать устройство микрофона"
            @click="showMicPicker = !showMicPicker"
          >
            <ChevronDown v-if="showMicPicker" class="w-3 h-3" />
            <ChevronUp v-else class="w-3 h-3" />
          </button>
        </div>

        <!-- Idle REC button -->
        <button
          v-if="!isActive"
          type="button"
          class="dc-btn dc-btn-rec px-3 py-1.5"
          :disabled="recBusy || armedCount === 0"
          :title="
            armedCount === 0
              ? 'Подключите дорожку или включите Arm (R) для записи'
              : 'Начать многодорожечную запись (F9)'
          "
          @click="handleRecStart"
        >
          <Radio class="w-3.5 h-3.5" />
          <span>Запись</span>
        </button>

        <!-- Active recording controls -->
        <template v-else>
          <button
            type="button"
            class="dc-btn px-2 py-1.5"
            :disabled="recording.status === 'countdown'"
            :aria-label="recording.status === 'paused' ? 'Продолжить запись (F10)' : 'Пауза записи (F10)'"
            :title="recording.status === 'paused' ? 'Продолжить запись (F10)' : 'Пауза (F10)'"
            @click="handleTogglePause"
          >
            <Play v-if="recording.status === 'paused'" class="w-3.5 h-3.5 text-ok" />
            <Pause v-else class="w-3.5 h-3.5 text-warn" />
          </button>
          <button
            v-if="recording.status === 'recording'"
            type="button"
            class="dc-btn px-2 py-1.5"
            title="Поставить метку (клавиша M)"
            aria-label="Поставить метку реплики"
            @click="handleAddMarker"
          >
            <Flag class="w-3.5 h-3.5 text-warn" />
            <kbd class="dc-kbd">M</kbd>
          </button>
          <button
            type="button"
            class="dc-btn dc-btn-rec px-2.5 py-1.5"
            :disabled="recBusy"
            title="Остановить запись (F9)"
            @click="handleRecStop"
          >
            <Square class="w-3.5 h-3.5" />
            <span>Стоп</span>
          </button>
        </template>
      </div>
    </div>
  </footer>
</template>
