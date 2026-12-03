use js_sys::{Array, Promise};
use wasm_bindgen::{JsCast, closure::Closure};
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    Blob, BlobEvent, BlobPropertyBag, MediaRecorder, MediaRecorderOptions, MediaStream,
    MediaStreamConstraints, MediaStreamTrack, RecordingState,
};

use super::{Result, window};

pub struct Capture {
    recorder: MediaRecorder,
    stream: MediaStream,
    chunks: Array,
    _on_data: Closure<dyn FnMut(BlobEvent)>,
}

impl Capture {
    pub async fn start() -> Result<Self> {
        let mime = [
            "audio/webm;codecs=opus",
            "audio/mp4",
            "audio/ogg;codecs=opus",
            "audio/webm",
        ]
        .into_iter()
        .find(|mime| MediaRecorder::is_type_supported(mime))
        .ok_or("Este navegador não oferece um formato de gravação compatível.")?;
        let devices = window()
            .navigator()
            .media_devices()
            .map_err(|_| "O microfone precisa de HTTPS ou localhost.")?;
        let constraints = MediaStreamConstraints::new();
        constraints.set_audio_bool(true);
        let stream = JsFuture::from(
            devices
                .get_user_media_with_constraints(&constraints)
                .map_err(|_| "Não foi possível solicitar o microfone.")?,
        )
        .await
        .map_err(|_| "Confira a permissão do microfone e tente novamente.")?
        .unchecked_into::<MediaStream>();
        let options = MediaRecorderOptions::new();
        options.set_mime_type(mime);
        options.set_audio_bits_per_second(48_000);
        let recorder = match MediaRecorder::new_with_media_stream_and_media_recorder_options(
            &stream, &options,
        ) {
            Ok(recorder) => recorder,
            Err(_) => {
                stop_tracks(&stream);
                return Err("Não foi possível iniciar o gravador.".into());
            }
        };
        let chunks = Array::new();
        let target = chunks.clone();
        let on_data = Closure::<dyn FnMut(BlobEvent)>::new(move |event: BlobEvent| {
            if let Some(fragment) = event.data().filter(|blob| blob.size() > 0.0) {
                target.push(fragment.as_ref());
            }
        });
        recorder.set_ondataavailable(Some(on_data.as_ref().unchecked_ref()));
        let capture = Self {
            recorder,
            stream,
            chunks,
            _on_data: on_data,
        };
        capture
            .recorder
            .start_with_time_slice(1_000)
            .map_err(|_| "Não foi possível gravar.")?;
        Ok(capture)
    }

    pub fn pause(&self) -> Result<()> {
        self.recorder
            .pause()
            .map_err(|_| "Não foi possível pausar a gravação.".into())
    }

    pub fn resume(&self) -> Result<()> {
        self.recorder
            .resume()
            .map_err(|_| "Não foi possível retomar a gravação.".into())
    }

    pub async fn finish(self) -> Result<Blob> {
        if self.recorder.state() != RecordingState::Inactive {
            let stopped = Promise::new(&mut |resolve, reject| {
                self.recorder.set_onstop(Some(&resolve));
                self.recorder.set_onerror(Some(&reject));
                if let Err(error) = self.recorder.stop() {
                    let _ = reject.call1(&wasm_bindgen::JsValue::UNDEFINED, &error);
                }
            });
            JsFuture::from(stopped)
                .await
                .map_err(|_| "Não foi possível encerrar a gravação.")?;
        }
        let mime = self.recorder.mime_type();
        let options = BlobPropertyBag::new();
        options.set_type(&mime);
        Blob::new_with_blob_sequence_and_options(self.chunks.as_ref(), &options)
            .map_err(|_| "Não foi possível preparar o áudio.".into())
    }
}

fn stop_tracks(stream: &MediaStream) {
    for track in stream.get_tracks().iter() {
        track.unchecked_into::<MediaStreamTrack>().stop();
    }
}

impl Drop for Capture {
    fn drop(&mut self) {
        self.recorder.set_ondataavailable(None);
        self.recorder.set_onstop(None);
        self.recorder.set_onerror(None);
        if self.recorder.state() != RecordingState::Inactive {
            let _ = self.recorder.stop();
        }
        stop_tracks(&self.stream);
    }
}
