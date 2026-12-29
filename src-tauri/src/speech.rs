//! libspeech (speech.cpp) through its C API, as Haas-ja streams it.

use std::ffi::{c_char, c_int, c_void, CStr, CString};

#[repr(C)]
struct RawModel([u8; 0]);
#[repr(C)]
struct RawRequest([u8; 0]);
#[repr(C)]
struct RawTranscription([u8; 0]);
#[repr(C)]
struct RawResult([u8; 0]);

const OK: c_int = 0;
const OPT_KEYWORDS: c_int = 60;

#[link(name = "speech")]
extern "C" {
    fn speech_last_error() -> *const c_char;
    fn speech_model_load(path: *const c_char, params: *const c_void, model: *mut *mut RawModel) -> c_int;
    fn speech_model_free(model: *mut RawModel);
    fn speech_request_new(model: *mut RawModel, request: *mut *mut RawRequest) -> c_int;
    fn speech_request_free(request: *mut RawRequest);
    fn speech_request_set_string(request: *mut RawRequest, option: c_int, value: *const c_char) -> c_int;
    fn speech_transcription_start(request: *const RawRequest, rate: c_int, out: *mut *mut RawTranscription) -> c_int;
    fn speech_transcription_free(t: *mut RawTranscription);
    fn speech_transcription_push(t: *mut RawTranscription, samples: *const f32, n: usize) -> c_int;
    fn speech_transcription_end(t: *mut RawTranscription) -> c_int;
    fn speech_transcription_text(t: *const RawTranscription) -> *const c_char;
    fn speech_transcription_result(t: *const RawTranscription) -> *const RawResult;
    fn speech_result_text(r: *const RawResult) -> *const c_char;
}

fn text(p: *const c_char) -> String {
    if p.is_null() {
        return String::new();
    }
    unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
}

fn check(status: c_int, what: &str) -> Result<(), String> {
    if status == OK {
        return Ok(());
    }
    Err(format!("{what}に失敗しました: {}", text(unsafe { speech_last_error() })))
}

/// A loaded model. Loading reads the whole file, so do it once, off the UI thread.
pub struct Model(*mut RawModel);

impl Model {
    pub fn load(path: &str) -> Result<Self, String> {
        let path = CString::new(path).map_err(|e| e.to_string())?;
        let mut model = std::ptr::null_mut();
        check(unsafe { speech_model_load(path.as_ptr(), std::ptr::null(), &mut model) }, "モデルの読み込み")?;
        Ok(Self(model))
    }
}

impl Drop for Model {
    fn drop(&mut self) {
        unsafe { speech_model_free(self.0) }
    }
}

/// One libspeech stream: 16 kHz audio in, settled text (never changes) out.
struct Stream {
    handle: *mut RawTranscription,
    samples: usize,
}

impl Stream {
    fn new(model: &Model, keywords: &CString) -> Result<Self, String> {
        let mut request = std::ptr::null_mut();
        check(unsafe { speech_request_new(model.0, &mut request) }, "認識の準備")?;
        let started = (|| -> Result<_, String> {
            if !keywords.as_bytes().is_empty() {
                check(
                    unsafe { speech_request_set_string(request, OPT_KEYWORDS, keywords.as_ptr()) },
                    "キーワードの設定",
                )?;
            }
            let mut handle = std::ptr::null_mut();
            check(unsafe { speech_transcription_start(request, 16_000, &mut handle) }, "認識の開始")?;
            Ok(handle)
        })();
        unsafe { speech_request_free(request) };
        Ok(Self { handle: started?, samples: 0 })
    }

    fn push(&mut self, audio: &[f32]) -> Result<(), String> {
        check(unsafe { speech_transcription_push(self.handle, audio.as_ptr(), audio.len()) }, "音声の受け渡し")?;
        self.samples += audio.len();
        Ok(())
    }

    fn settled(&self) -> String {
        text(unsafe { speech_transcription_text(self.handle) })
    }

    /// The text of all audio pushed, which `settled` is always a prefix of.
    fn end(self) -> Result<String, String> {
        check(unsafe { speech_transcription_end(self.handle) }, "認識の終了")?;
        Ok(text(unsafe { speech_result_text(speech_transcription_result(self.handle)) }))
    }
}

impl Drop for Stream {
    fn drop(&mut self) {
        unsafe { speech_transcription_free(self.handle) }
    }
}

/// A stream is ended and a new one started at the first sentence end after
/// this many samples, so a two-hour sermon never builds one ever-growing stream.
const RESTART_AFTER: usize = 16_000 * 60;

/// Turns 16 kHz mono audio into settled text, a piece at a time.
pub struct Transcriber<'m> {
    model: &'m Model,
    keywords: CString,
    stream: Option<Stream>,
    /// UTF-8 bytes of the stream's text already handed out.
    said: usize,
}

impl<'m> Transcriber<'m> {
    /// `keywords`: one a line, "表記=よみ,よみ".
    pub fn new(model: &'m Model, keywords: &str) -> Self {
        let keywords = CString::new(keywords.replace('\0', "")).unwrap();
        Self { model, keywords, stream: None, said: 0 }
    }

    /// The text settled since the last call.
    pub fn feed(&mut self, audio: &[f32]) -> Result<String, String> {
        if self.stream.is_none() {
            self.stream = Some(Stream::new(self.model, &self.keywords)?);
            self.said = 0;
        }
        let stream = self.stream.as_mut().unwrap();
        stream.push(audio)?;
        let settled = stream.settled();
        // ponytail: restarts at a sentence end, so a word spoken within the
        // right context after it may be cut; add a silence check if it shows.
        if stream.samples >= RESTART_AFTER && settled.ends_with(['。', '？', '！']) {
            return self.finish();
        }
        Ok(self.take(&settled))
    }

    /// Everything not yet handed out; the next `feed` starts a new stream.
    pub fn finish(&mut self) -> Result<String, String> {
        match self.stream.take() {
            Some(stream) if stream.samples > 0 => {
                let all = stream.end()?;
                Ok(self.take(&all))
            }
            _ => Ok(String::new()),
        }
    }

    fn take(&mut self, all: &str) -> String {
        let new = all.get(self.said..).unwrap_or("").to_owned();
        self.said = all.len().max(self.said);
        new
    }
}
