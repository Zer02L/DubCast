import { onUnmounted, ref, type Ref } from "vue";

import type { BridgeInfo, TakeMetadata, TrackMixOverride } from "@/types/dubcast";

export interface TrackMixEntry {
  muted: boolean;
  solo: boolean;
  gainDb: number;
}

/**
 * Web Audio multitrack audition engine for the takes panel.
 *
 * Kept out of the SFC so the component only wires UI state to playback
 * controls and the audio graph (context, buffers, RAF loop) lives in one
 * place with its own teardown.
 */
export function useTakePlayback(
  bridge: () => BridgeInfo,
  mixState: Ref<Record<string, TrackMixEntry>>,
) {
  const audioLoading = ref(false);
  const audioError = ref<string | null>(null);
  const isPlaying = ref(false);
  const playheadSec = ref(0);
  const loadedTakeId = ref<string | null>(null);

  let audioCtx: AudioContext | null = null;
  let loadedBuffers: Map<string, AudioBuffer> = new Map();
  let activeNodes: Map<string, { source: AudioBufferSourceNode; gain: GainNode }> = new Map();
  let startCtxTime = 0;
  let startOffsetSec = 0;
  let rafId: number | null = null;

  function ensureTrackMix(trackId: string, defaultMuted: boolean, defaultGainDb: number) {
    if (!mixState.value[trackId]) {
      mixState.value[trackId] = {
        muted: defaultMuted,
        solo: false,
        gainDb: defaultGainDb,
      };
    }
    return mixState.value[trackId];
  }

  function effectiveTrackGainLinear(take: TakeMetadata, trackId: string): number {
    const anySolo = take.tracks.some((tr) => mixState.value[tr.trackId]?.solo);
    const st = mixState.value[trackId];
    if (!st) return 1;
    if (st.muted) return 0;
    if (anySolo && !st.solo) return 0;
    return Math.pow(10, st.gainDb / 20);
  }

  function applyLiveGains(take: TakeMetadata) {
    for (const tr of take.tracks) {
      const node = activeNodes.get(tr.trackId);
      if (node && audioCtx) {
        node.gain.gain.setValueAtTime(
          effectiveTrackGainLinear(take, tr.trackId),
          audioCtx.currentTime,
        );
      }
    }
  }

  function stopPlayback(resetPlayhead = false) {
    for (const { source } of activeNodes.values()) {
      try {
        source.stop();
        source.disconnect();
      } catch {
        // ignore already-stopped sources
      }
    }
    activeNodes.clear();
    if (rafId !== null) {
      cancelAnimationFrame(rafId);
      rafId = null;
    }
    isPlaying.value = false;
    if (resetPlayhead) {
      playheadSec.value = 0;
      startOffsetSec = 0;
    }
  }

  async function ensureTakeAudioLoaded(take: TakeMetadata) {
    if (loadedTakeId.value === take.id && loadedBuffers.size > 0) return;
    stopPlayback(true);
    audioLoading.value = true;
    audioError.value = null;
    loadedBuffers.clear();

    try {
      if (!audioCtx) {
        audioCtx = new AudioContext();
      }
      await Promise.all(
        take.tracks.map(async (tr) => {
          ensureTrackMix(tr.trackId, tr.muted, tr.gainDb);
          const currentBridge = bridge();
          const url = `http://127.0.0.1:${currentBridge.port}/take-audio/${encodeURIComponent(
            take.id,
          )}/${encodeURIComponent(tr.fileName)}?token=${encodeURIComponent(currentBridge.token)}`;
          const resp = await fetch(url);
          if (!resp.ok) {
            throw new Error(`Не удалось загрузить ${tr.fileName} (${resp.status})`);
          }
          const arr = await resp.arrayBuffer();
          const decoded = await audioCtx!.decodeAudioData(arr);
          loadedBuffers.set(tr.trackId, decoded);
        }),
      );
      loadedTakeId.value = take.id;
    } catch (err) {
      audioError.value = String(err);
    } finally {
      audioLoading.value = false;
    }
  }

  async function startPlaybackFrom(take: TakeMetadata, offsetSec: number) {
    await ensureTakeAudioLoaded(take);
    if (!audioCtx || loadedBuffers.size === 0) return;
    if (audioCtx.state === "suspended") {
      await audioCtx.resume();
    }
    stopPlayback(false);

    const clamped = Math.max(0, Math.min(offsetSec, Math.max(0.01, take.durationSec)));
    startOffsetSec = clamped;
    playheadSec.value = clamped;
    startCtxTime = audioCtx.currentTime;

    for (const tr of take.tracks) {
      const buf = loadedBuffers.get(tr.trackId);
      if (!buf) continue;
      const src = audioCtx.createBufferSource();
      src.buffer = buf;
      const gain = audioCtx.createGain();
      gain.gain.value = effectiveTrackGainLinear(take, tr.trackId);
      src.connect(gain);
      gain.connect(audioCtx.destination);
      src.start(0, Math.min(clamped, buf.duration));
      activeNodes.set(tr.trackId, { source: src, gain });
    }

    isPlaying.value = true;
    const tick = () => {
      if (!isPlaying.value || !audioCtx) return;
      const elapsed = audioCtx.currentTime - startCtxTime;
      const pos = startOffsetSec + elapsed;
      if (pos >= take.durationSec) {
        stopPlayback(true);
        return;
      }
      playheadSec.value = pos;
      rafId = requestAnimationFrame(tick);
    };
    rafId = requestAnimationFrame(tick);
  }

  async function togglePlay(take: TakeMetadata) {
    if (isPlaying.value) {
      if (audioCtx) {
        startOffsetSec = Math.min(
          take.durationSec,
          startOffsetSec + (audioCtx.currentTime - startCtxTime),
        );
        playheadSec.value = startOffsetSec;
      }
      stopPlayback(false);
    } else {
      await startPlaybackFrom(take, playheadSec.value);
    }
  }

  async function seekTo(take: TakeMetadata, sec: number) {
    playheadSec.value = sec;
    startOffsetSec = sec;
    if (isPlaying.value) {
      await startPlaybackFrom(take, sec);
    }
  }

  function toggleMute(take: TakeMetadata, trackId: string, defMuted: boolean, defGain: number) {
    const st = ensureTrackMix(trackId, defMuted, defGain);
    st.muted = !st.muted;
    applyLiveGains(take);
  }

  function toggleSolo(take: TakeMetadata, trackId: string, defMuted: boolean, defGain: number) {
    const st = ensureTrackMix(trackId, defMuted, defGain);
    st.solo = !st.solo;
    applyLiveGains(take);
  }

  function setGain(take: TakeMetadata, trackId: string, val: number, defMuted: boolean, defGain: number) {
    const st = ensureTrackMix(trackId, defMuted, defGain);
    st.gainDb = val;
    applyLiveGains(take);
  }

  function buildOverrides(take: TakeMetadata): TrackMixOverride[] {
    const anySolo = take.tracks.some((t) => mixState.value[t.trackId]?.solo);
    return take.tracks.map((t) => {
      const st = mixState.value[t.trackId];
      const muted = st ? st.muted || (anySolo && !st.solo) : t.muted;
      return {
        trackId: t.trackId,
        muted,
        gainDb: st ? st.gainDb : t.gainDb,
      };
    });
  }

  function unloadTake(takeId: string) {
    if (loadedTakeId.value === takeId) {
      stopPlayback(true);
      loadedTakeId.value = null;
      loadedBuffers.clear();
    }
  }

  onUnmounted(() => {
    stopPlayback(true);
    if (audioCtx) {
      void audioCtx.close();
      audioCtx = null;
    }
  });

  return {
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
  };
}
