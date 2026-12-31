//! quad-snd converts even a prepared WAV to stereo f32 synchronously.
//! Keep that work and all commands for the same mixer on one FIFO. Its
//! playback callback remains independent. Never access macroquad's global
//! context from another thread.
use quad_snd::AudioContext;
pub use quad_snd::PlaySoundParams;
use std::sync::Arc;

#[cfg(not(target_arch = "wasm32"))]
fn dispatch(command: impl FnOnce(&AudioContext) + Send + 'static) {
    use std::sync::{mpsc, OnceLock};
    type Command = Box<dyn FnOnce(&AudioContext) + Send>;
    static MIXER: OnceLock<mpsc::Sender<Command>> = OnceLock::new();
    let mixer = MIXER.get_or_init(|| {
        // Device initialization stays on the launch thread so the native
        // launcher's no-device fallback still sees any startup error.
        let ctx = AudioContext::new();
        let (tx, rx) = mpsc::channel::<Command>();
        std::thread::Builder::new()
            .name("media-audio".into())
            .spawn(move || {
                for command in rx {
                    command(&ctx);
                }
            })
            .expect("audio worker");
        tx
    });
    let _ = mixer.send(Box::new(command));
}

#[cfg(target_arch = "wasm32")]
fn dispatch(command: impl FnOnce(&AudioContext)) {
    thread_local! { static MIXER: AudioContext = AudioContext::new(); }
    MIXER.with(command);
}

#[derive(Clone)]
pub struct Sound(Arc<Clip>);

// The final owner queues deletion after any pending play/volume commands.
struct Clip {
    sound: Option<quad_snd::Sound>,
}

impl Drop for Clip {
    fn drop(&mut self) {
        if let Some(sound) = self.sound.take() {
            dispatch(move |ctx| sound.delete(ctx));
        }
    }
}

impl Sound {
    fn send(&self, f: impl FnOnce(&quad_snd::Sound, &AudioContext) + Send + 'static) {
        let clip = self.0.clone();
        dispatch(move |ctx| f(clip.sound.as_ref().unwrap(), ctx));
    }
}

pub(super) fn play_sound(sound: &Sound, params: PlaySoundParams) {
    sound.send(move |s, ctx| {
        s.play(ctx, params);
    });
}

pub(super) fn stop_sound(sound: &Sound) {
    sound.send(|s, ctx| s.stop(ctx));
}

pub(super) fn set_sound_volume(sound: &Sound, volume: f32) {
    sound.send(move |s, ctx| s.set_volume(ctx, volume));
}

pub(crate) async fn load(bytes: Vec<u8>) -> Result<Sound, String> {
    let (tx, rx) = std::sync::mpsc::channel();
    dispatch(move |ctx| {
        let sound = quad_snd::Sound::load(ctx, &bytes);
        let _ = tx.send(Sound(Arc::new(Clip { sound: Some(sound) })));
    });
    let sound = crate::assets::receive(rx).await?;
    #[cfg(target_arch = "wasm32")]
    while !sound.0.sound.as_ref().unwrap().is_loaded() {
        macroquad::window::next_frame().await;
    }
    Ok(sound)
}
