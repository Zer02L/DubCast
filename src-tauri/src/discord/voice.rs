use std::sync::Arc;

use async_trait::async_trait;
use songbird::events::{CoreEvent, Event, EventContext, EventHandler as SongbirdEventHandler};
use songbird::Songbird;

use crate::audio::recorder::MultitrackRecorder;

struct VoiceReceiverHandler {
    recorder: Arc<MultitrackRecorder>,
}

#[async_trait]
impl SongbirdEventHandler for VoiceReceiverHandler {
    async fn act(&self, ctx: &EventContext<'_>) -> Option<Event> {
        match ctx {
            EventContext::SpeakingStateUpdate(speaking) => {
                if let Some(uid) = speaking.user_id {
                    self.recorder.bind_ssrc(speaking.ssrc, uid.0.to_string());
                }
            }
            EventContext::ClientDisconnect(disc) => {
                self.recorder.remove_discord_user(&disc.user_id.0.to_string());
            }
            EventContext::VoiceTick(tick) => {
                for (&ssrc, voice_data) in &tick.speaking {
                    if let Some(ref pcm) = voice_data.decoded_voice {
                        self.recorder.push_discord_stereo_by_ssrc(ssrc, pcm);
                    }
                }
            }
            _ => {}
        }
        None
    }
}

pub async fn join_voice_and_listen(
    songbird: &Arc<Songbird>,
    guild_id: u64,
    channel_id: u64,
    recorder: Arc<MultitrackRecorder>,
) -> Result<(), String> {
    let g_id = songbird::id::GuildId::from(serenity::model::id::GuildId::new(guild_id));
    let c_id = songbird::id::ChannelId::from(serenity::model::id::ChannelId::new(channel_id));

    let call_lock = songbird
        .join(g_id, c_id)
        .await
        .map_err(|e| format!("Не удалось подключиться к голосовому каналу: {e}"))?;

    recorder.clear_ssrcs();

    let mut call = call_lock.lock().await;
    // Bot MUST NOT be deafened, otherwise Discord stops sending incoming user audio packets
    call.deafen(false)
        .await
        .map_err(|e| format!("Ошибка снятия deafen: {e}"))?;
    let _ = call.mute(true).await;

    call.remove_all_global_events();
    call.add_global_event(
        CoreEvent::SpeakingStateUpdate.into(),
        VoiceReceiverHandler {
            recorder: Arc::clone(&recorder),
        },
    );
    call.add_global_event(
        CoreEvent::ClientDisconnect.into(),
        VoiceReceiverHandler {
            recorder: Arc::clone(&recorder),
        },
    );
    call.add_global_event(
        CoreEvent::VoiceTick.into(),
        VoiceReceiverHandler { recorder },
    );

    Ok(())
}

pub async fn leave_voice(songbird: &Arc<Songbird>, guild_id: u64) -> Result<(), String> {
    let g_id = songbird::id::GuildId::from(serenity::model::id::GuildId::new(guild_id));
    let _ = songbird.remove(g_id).await;
    Ok(())
}
