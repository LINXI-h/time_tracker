//! 铃声：独立线程持有音频输出，循环播放直到收到停止指令。
//!
//! - 未指定自定义铃声（或文件读取失败）时使用内置双音提示音；
//! - 自定义铃声仅支持 WAV（依赖只开启了 WAV 解码）；
//! - 没有可用音频设备时静默降级，不影响计时。

use std::io::Cursor;
use std::sync::mpsc::{self, Sender};
use std::thread;

use rodio::{Decoder, DeviceSinkBuilder, Player};

enum Cmd {
    /// 循环播放，直到 `Stop`。
    Loop { path: String, volume: f32 },
    /// 播放一遍（试听）。
    Once { path: String, volume: f32 },
    Stop,
}

pub struct Ringer {
    tx: Sender<Cmd>,
}

impl Ringer {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel::<Cmd>();
        thread::spawn(move || {
            // 输出流必须与 Player 一起长期持有，否则声音会被截断。
            let mut sink = DeviceSinkBuilder::open_default_sink().ok();
            if let Some(s) = sink.as_mut() {
                s.log_on_drop(false);
            }
            let mut current: Option<Player> = None;
            while let Ok(cmd) = rx.recv() {
                match cmd {
                    Cmd::Stop => drop(current.take()), // Drop 即停止播放
                    Cmd::Loop { path, volume } => {
                        let Some(sink) = sink.as_ref() else { continue };
                        drop(current.take());
                        let bytes = load_bytes(&path);
                        let player = Player::connect_new(sink.mixer());
                        player.set_volume(volume);
                        match Decoder::new_looped(Cursor::new(bytes)) {
                            Ok(dec) => {
                                player.append(dec);
                                current = Some(player);
                            }
                            Err(e) => eprintln!("[铃声] 解码失败：{e}"),
                        }
                    }
                    Cmd::Once { path, volume } => {
                        let Some(sink) = sink.as_ref() else { continue };
                        drop(current.take());
                        let bytes = load_bytes(&path);
                        let player = Player::connect_new(sink.mixer());
                        player.set_volume(volume);
                        match Decoder::new(Cursor::new(bytes)) {
                            Ok(dec) => {
                                player.append(dec);
                                current = Some(player);
                            }
                            Err(e) => eprintln!("[铃声] 解码失败：{e}"),
                        }
                    }
                }
            }
        });
        Self { tx }
    }

    /// 循环响铃（确认弹窗 / 倒计时结束）。
    pub fn start_loop(&self, path: &str, volume: f32) {
        let _ = self.tx.send(Cmd::Loop {
            path: path.to_string(),
            volume,
        });
    }

    /// 试听一遍。
    pub fn play_once(&self, path: &str, volume: f32) {
        let _ = self.tx.send(Cmd::Once {
            path: path.to_string(),
            volume,
        });
    }

    pub fn stop(&self) {
        let _ = self.tx.send(Cmd::Stop);
    }
}

fn load_bytes(path: &str) -> Vec<u8> {
    if !path.trim().is_empty() {
        match std::fs::read(path) {
            Ok(b) if !b.is_empty() => return b,
            Ok(_) => eprintln!("[铃声] 文件为空，使用内置提示音：{path}"),
            Err(e) => eprintln!("[铃声] 读取失败（{e}），使用内置提示音：{path}"),
        }
    }
    builtin_bell()
}

/// 内置提示音：两声渐弱铃音 + 尾部静音（便于循环时留出间隔）。
fn builtin_bell() -> Vec<u8> {
    let sr: u32 = 44_100;
    let mut samples: Vec<i16> = Vec::new();
    for (freq, dur) in [(880.0f32, 0.38f32), (1174.66f32, 0.62f32)] {
        let n = (sr as f32 * dur) as usize;
        for i in 0..n {
            let t = i as f32 / sr as f32;
            let env = (-4.5 * t / dur).exp();
            let v = (2.0 * std::f32::consts::PI * freq * t).sin() * env * 0.55;
            samples.push((v * i16::MAX as f32) as i16);
        }
        samples.extend(std::iter::repeat_n(0i16, (sr as f32 * 0.12) as usize));
    }
    samples.extend(std::iter::repeat_n(0i16, (sr as f32 * 0.45) as usize));
    wav_bytes(&samples, sr)
}

fn wav_bytes(samples: &[i16], sr: u32) -> Vec<u8> {
    let mut b = Vec::with_capacity(44 + samples.len() * 2);
    let data_len = (samples.len() * 2) as u32;
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&(36 + data_len).to_le_bytes());
    b.extend_from_slice(b"WAVE");
    b.extend_from_slice(b"fmt ");
    b.extend_from_slice(&16u32.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes()); // PCM
    b.extend_from_slice(&1u16.to_le_bytes()); // 单声道
    b.extend_from_slice(&sr.to_le_bytes());
    b.extend_from_slice(&(sr * 2).to_le_bytes());
    b.extend_from_slice(&2u16.to_le_bytes());
    b.extend_from_slice(&16u16.to_le_bytes());
    b.extend_from_slice(b"data");
    b.extend_from_slice(&data_len.to_le_bytes());
    for s in samples {
        b.extend_from_slice(&s.to_le_bytes());
    }
    b
}
