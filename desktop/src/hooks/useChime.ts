/**
 * 铃声：确认弹窗待处理期间循环响铃。
 *  - 设置里指定了 WAV 文件则优先播放它（主进程读成 data URL）；读不到时回退到内置合成音；
 *  - 内置合成音：E6-G6-C7 三连音（正弦 + 轻三角泛音），衰减包络 0.9s；
 *  - 音量 0~100 映射到增益；sound_enabled=false 或 音量=0 时不响。
 */
import { useEffect, useRef } from 'react';
import type { TtApi } from '../lib/api';
import type { Settings } from '../lib/types';

export function playSynth(ctx: AudioContext, volume: number) {
  const t0 = ctx.currentTime;
  const notes: Array<[number, number]> = [
    [1318.51, 0],
    [1567.98, 0.13],
    [2093.0, 0.26],
  ];
  for (const [freq, offset] of notes) {
    for (const [type, mul, detune] of [
      ['sine', 1, 0],
      ['triangle', 0.22, 5],
    ] as const) {
      const osc = ctx.createOscillator();
      const gain = ctx.createGain();
      osc.type = type;
      osc.frequency.value = freq;
      osc.detune.value = detune;
      const start = t0 + offset;
      const peak = Math.max(0.0002, 0.3 * volume * mul);
      gain.gain.setValueAtTime(0.0001, start);
      gain.gain.exponentialRampToValueAtTime(peak, start + 0.012);
      gain.gain.exponentialRampToValueAtTime(0.0001, start + 0.95);
      osc.connect(gain).connect(ctx.destination);
      osc.start(start);
      osc.stop(start + 1.05);
    }
  }
}

export function useChime(api: TtApi, settings: Settings | null, active: boolean, previewTick = 0) {
  const ctxRef = useRef<AudioContext | null>(null);
  const audioRef = useRef<HTMLAudioElement | null>(null);
  const fileUrlRef = useRef<{ path: string; url: string | null }>({ path: '', url: null });

  const playRef = useRef<() => void>(() => {});

  // 文件铃声预加载
  useEffect(() => {
    const path = settings?.sound_file || '';
    if (!path) {
      fileUrlRef.current = { path: '', url: null };
      return;
    }
    if (fileUrlRef.current.path === path) return;
    let cancelled = false;
    api
      .readAudio(path)
      .then((url) => {
        if (!cancelled) fileUrlRef.current = { path, url };
      })
      .catch(() => {
        if (!cancelled) fileUrlRef.current = { path, url: null };
      });
    return () => {
      cancelled = true;
    };
  }, [api, settings?.sound_file]);

  useEffect(() => {
    playRef.current = () => {
      if (!settings || !settings.sound_enabled) return;
      const volume = Math.max(0, Math.min(100, settings.volume)) / 100;
      if (volume <= 0) return;
      const url = fileUrlRef.current.url;
      if (settings.sound_file && url) {
        try {
          const audio = audioRef.current ?? new Audio();
          audioRef.current = audio;
          audio.src = url;
          audio.volume = volume;
          audio.currentTime = 0;
          void audio.play().catch(() => {
            /* 播放失败忽略 */
          });
          return;
        } catch {
          /* 回退到合成音 */
        }
      }
      try {
        if (!ctxRef.current) ctxRef.current = new AudioContext();
        const ctx = ctxRef.current;
        if (ctx.state === 'suspended') void ctx.resume();
        playSynth(ctx, volume);
      } catch {
        /* 无音频环境忽略 */
      }
    };
  }, [settings]);

  // 待确认期间每 2.4s 响一次（响起立即开始）
  useEffect(() => {
    if (!active || !settings?.sound_enabled) return;
    playRef.current();
    const timer = window.setInterval(() => playRef.current(), 2400);
    return () => window.clearInterval(timer);
  }, [active, settings?.sound_enabled, settings?.sound_file, settings?.volume]);

  // 设置页“试听”：previewTick 变化时响一次
  useEffect(() => {
    if (previewTick > 0) playRef.current();
  }, [previewTick]);
}