//! N-API bindings for microphone capture and speaker playback.
//!
//! The engine — device discovery, format conversion, mixing, drain semantics —
//! lives in `omp_voice::audio`; these classes adapt its mono `f32` contract to
//! TypeScript callbacks and `Float32Array` buffers.

#[cfg(not(target_os = "android"))]
use std::sync::{Arc, LazyLock, mpsc};

use napi::{
	Error,
	bindgen_prelude::{Float32Array, Result},
	threadsafe_function::{ThreadsafeFunction, ThreadsafeFunctionCallMode, UnknownReturnValue},
};
#[cfg(not(target_os = "android"))]
use napi::{
	Env,
	bindgen_prelude::PromiseRaw,
};
use napi_derive::napi;
#[cfg(not(target_os = "android"))]
use omp_voice::{
	audio::{CaptureOptions, CaptureStream, PlaybackState, PlaybackStream},
	device,
};
#[cfg(not(target_os = "android"))]
use parking_lot::Mutex;
#[cfg(not(target_os = "android"))]
use tokio::sync::oneshot;
#[cfg(not(target_os = "android"))]
use tokio_util::sync::CancellationToken;

#[cfg(not(target_os = "android"))]
use crate::task::{self, AbortReason};

type CaptureCallback = ThreadsafeFunction<Float32Array, UnknownReturnValue>;

#[cfg(not(target_os = "android"))]
/// The JS audio callback, shared with the capture closure so that cancelling
/// an open releases it while the OS still holds the device start.
type CallbackSlot = Arc<Mutex<Option<CaptureCallback>>>;

#[cfg(not(target_os = "android"))]
type OpenResult = std::result::Result<CaptureStream, String>;

#[cfg(not(target_os = "android"))]
struct OpenRequest {
	sample_rate: u32,
	options:     CaptureOptions,
	callback:    CallbackSlot,
	cancelled:   CancellationToken,
	done:        oneshot::Sender<OpenResult>,
}

#[cfg(not(target_os = "android"))]
/// One thread opens every microphone in turn. The OS can hold a capture start
/// indefinitely (macOS does while a microphone permission prompt is
/// unanswered); such an open holds this thread alone, and later opens queue
/// behind it instead of each stranding a thread of their own.
static OPENER: LazyLock<std::result::Result<mpsc::Sender<OpenRequest>, String>> =
	LazyLock::new(|| {
		let (requests, queue) = mpsc::channel::<OpenRequest>();
		std::thread::Builder::new()
			.name("pi-audio-open".into())
			.stack_size(256 * 1024)
			.spawn(move || {
				for request in queue {
					open_requested(request);
				}
			})
			.map(|_| requests)
			.map_err(|error| format!("Failed to start the microphone opener: {error}"))
	});

#[cfg(not(target_os = "android"))]
fn open_requested(request: OpenRequest) {
	let OpenRequest { sample_rate, options, callback, cancelled, done } = request;
	if cancelled.is_cancelled() {
		return;
	}
	let started = CaptureStream::start(sample_rate, options, move |samples| {
		if let Some(on_audio) = callback.lock().as_ref() {
			on_audio
				.call(Ok(Float32Array::new(samples.to_vec())), ThreadsafeFunctionCallMode::NonBlocking);
		}
	});
	match started {
		Ok(mut stream) if cancelled.is_cancelled() => {
			let _ = stream.stop();
		},
		started => {
			// The caller stopped waiting: release the microphone it no longer
			// wants.
			if let Err(Ok(mut stream)) = done.send(started) {
				let _ = stream.stop();
			}
		},
	}
}

/// One host audio endpoint.
#[napi(object)]
pub struct AudioDevice {
	/// Backend-stable id to open the device by: the `CoreAudio` UID on macOS,
	/// the WASAPI endpoint id on Windows, `pulse:<name>` or `alsa:<name>` on
	/// Linux.
	pub id:         String,
	/// Human-readable name.
	pub name:       String,
	/// Whether this is the system default for its direction.
	pub is_default: bool,
}

#[cfg(not(target_os = "android"))]
impl From<device::AudioDevice> for AudioDevice {
	fn from(device: device::AudioDevice) -> Self {
		Self { id: device.id, name: device.name, is_default: device.is_default }
	}
}

/// The host's microphones and speakers.
#[napi(object)]
pub struct AudioDevices {
	/// Capture devices, the system default marked.
	pub inputs:  Vec<AudioDevice>,
	/// Playback devices, the system default marked.
	pub outputs: Vec<AudioDevice>,
}

/// List the host's microphones and speakers. Ids open devices through
/// `AudioCapture.open`'s `deviceId` and `LiveWebRtcPeer`'s `outputDeviceId`.
#[napi]
pub fn list_audio_devices() -> Result<AudioDevices> {
	#[cfg(target_os = "android")]
	{
		Ok(AudioDevices { inputs: Vec::new(), outputs: Vec::new() })
	}
	#[cfg(not(target_os = "android"))]
	{
		let list = |devices: omp_voice::VoiceResult<Vec<device::AudioDevice>>| {
			devices
				.map(|devices| devices.into_iter().map(AudioDevice::from).collect())
				.map_err(Error::from_reason)
		};
		Ok(AudioDevices {
			inputs:  list(device::list_inputs())?,
			outputs: list(device::list_outputs())?,
		})
	}
}

/// Options for `AudioCapture.open`.
#[napi(object)]
pub struct AudioCaptureOptions {
	/// Microphone id from `listAudioDevices().inputs`; unset captures from the
	/// system default. An unknown id fails the open with an error naming it.
	pub device_id: Option<String>,
}

/// Microphone capture converted to mono `f32` at the requested sample rate.
#[cfg(not(target_os = "android"))]
#[napi]
pub struct AudioCapture {
	stream: Mutex<Option<CaptureStream>>,
}

#[cfg(target_os = "android")]
#[napi]
pub struct AudioCapture {
	_private: (),
}

#[cfg(not(target_os = "android"))]
#[napi]
impl AudioCapture {
	/// Start opening a microphone (`options.deviceId`, else the system
	/// default), which delivers low-latency mono PCM chunks to `onAudio` once
	/// open.
	///
	/// The device opens off the JS thread, one open at a time: the OS can hold
	/// a capture start indefinitely (macOS does while a microphone permission
	/// prompt is unanswered). `wait()` on the returned handle resolves with the
	/// capture; `cancel()` stops waiting and releases `onAudio`.
	#[napi]
	pub fn open(
		sample_rate: u32,
		#[napi(ts_arg_type = "(error: Error | null, samples: Float32Array) => void")]
		on_audio: CaptureCallback,
		options: Option<AudioCaptureOptions>,
	) -> Result<AudioCaptureOpening> {
		let options = CaptureOptions { device: options.and_then(|options| options.device_id) };
		let opener = OPENER
			.as_ref()
			.map_err(|error| Error::from_reason(error.clone()))?;
		let callback = Arc::new(Mutex::new(Some(on_audio)));
		let cancelled = CancellationToken::new();
		let (done, opened) = oneshot::channel();
		opener
			.send(OpenRequest {
				sample_rate,
				options,
				callback: Arc::clone(&callback),
				cancelled: cancelled.clone(),
				done,
			})
			.map_err(|_| Error::from_reason("The microphone opener has stopped"))?;
		Ok(AudioCaptureOpening { callback, cancelled, opened: Mutex::new(Some(opened)) })
	}

	/// Stop capture immediately and release the microphone.
	#[napi]
	pub fn stop(&self) -> Result<()> {
		let stream = self.stream.lock().take();
		let Some(mut stream) = stream else {
			return Ok(());
		};
		stream.stop().map_err(Error::from_reason)
	}
}

#[cfg(not(target_os = "android"))]
/// A microphone open in progress, from [`AudioCapture::open`].
#[napi]
pub struct AudioCaptureOpening {
	callback:  CallbackSlot,
	cancelled: CancellationToken,
	opened:    Mutex<Option<oneshot::Receiver<OpenResult>>>,
}

#[cfg(target_os = "android")]
/// A microphone open in progress, from [`AudioCapture::open`].
#[napi]
pub struct AudioCaptureOpening {
	_private: (),
}

#[cfg(not(target_os = "android"))]
#[napi]
impl AudioCaptureOpening {
	/// Wait for the microphone. Rejects with an `AbortError` once `cancel()`
	/// runs, whether the open is queued, held by the OS, or done but not yet
	/// delivered; a microphone opened meanwhile is closed again.
	#[napi(ts_return_type = "Promise<AudioCapture>")]
	pub fn wait<'env>(&self, env: &'env Env) -> Result<PromiseRaw<'env, AudioCapture>> {
		let opened = self.opened.lock().take();
		if opened.is_none() && !self.cancelled.is_cancelled() {
			return Err(Error::from_reason("AudioCaptureOpening.wait() was already called"));
		}
		let cancelled = self.cancelled.clone();
		let settled = self.cancelled.clone();
		env.spawn_future_with_callback(
			async move {
				// `cancel()` already dropped the receiver, closing any opened stream.
				let Some(opened) = opened else {
					return Ok(None);
				};
				tokio::select! {
					biased;
					() = cancelled.cancelled() => Ok(None),
					result = opened => result
						.map_err(|_| Error::from_reason("The microphone opener stopped before opening the microphone"))?
						.map(Some)
						.map_err(Error::from_reason),
				}
			},
			move |env, opened| match opened {
				Some(stream) if !settled.is_cancelled() => {
					Ok(AudioCapture { stream: Mutex::new(Some(stream)) })
				},
				// Dropping a stream that lost to cancellation closes it.
				_ => Err(task::abort_error(*env, AbortReason::Signal)),
			},
		)
	}

	/// Stop waiting and release `onAudio`; a microphone the OS opens later is
	/// closed again. Idempotent.
	#[napi]
	pub fn cancel(&self) {
		self.cancelled.cancel();
		drop(self.callback.lock().take());
		// Unawaited: dropping the receiver closes a microphone already opened.
		drop(self.opened.lock().take());
	}
}

#[cfg(target_os = "android")]
#[napi]
impl AudioCapture {
	/// Open a microphone. Unsupported on Android/Termux until a native audio
	/// backend ships for it.
	#[napi]
	pub fn open(
		sample_rate: u32,
		#[napi(ts_arg_type = "(error: Error | null, samples: Float32Array) => void")]
		on_audio: CaptureCallback,
		options: Option<AudioCaptureOptions>,
	) -> Result<AudioCaptureOpening> {
		let _ = (sample_rate, on_audio, options);
		Err(Error::from_reason("Native AudioCapture is unsupported on Android/Termux"))
	}

	/// Stop capture immediately and release the microphone.
	#[napi]
	pub fn stop(&self) -> Result<()> {
		Ok(())
	}
}

#[cfg(target_os = "android")]
#[napi]
impl AudioCaptureOpening {
	/// Wait for the microphone; Android/Termux capture is not available.
	#[napi]
	pub async fn wait(&self) -> Result<AudioCapture> {
		Err(Error::from_reason("Native AudioCapture is unsupported on Android/Termux"))
	}

	/// Stop waiting and release the audio callback. Idempotent.
	#[napi]
	pub fn cancel(&self) {}
}

/// Gapless mono `f32` playback through the default speaker.
#[cfg(not(target_os = "android"))]
#[napi]
pub struct AudioPlayback {
	stream: Mutex<Option<PlaybackStream>>,
	state:  Arc<PlaybackState>,
}

#[cfg(target_os = "android")]
#[napi]
pub struct AudioPlayback {
	_private: (),
}

#[cfg(not(target_os = "android"))]
#[napi]
impl AudioPlayback {
	/// Open the default speaker at the requested logical sample rate.
	#[napi(constructor)]
	pub fn new(sample_rate: u32) -> Result<Self> {
		// Local producers queue whole chunks ahead of playback; no jitter
		// reserve.
		let stream = PlaybackStream::start(sample_rate, 0).map_err(napi::Error::from_reason)?;
		let state = stream.state();
		Ok(Self { stream: Mutex::new(Some(stream)), state })
	}

	/// Queue mono floating-point PCM in playback order.
	#[napi]
	pub fn write(&self, samples: Float32Array) -> Result<()> {
		let stream = self.stream.lock();
		let stream = stream
			.as_ref()
			.ok_or_else(|| napi::Error::from_reason("Native audio playback is closed"))?;
		stream
			.writer()
			.and_then(|writer| writer.write(&samples))
			.map_err(napi::Error::from_reason)
	}

	/// Scale audio at render time so gain changes affect already queued
	/// samples.
	#[napi]
	pub fn set_gain(&self, gain: f64) -> Result<()> {
		let stream = self.stream.lock();
		let stream = stream
			.as_ref()
			.ok_or_else(|| napi::Error::from_reason("Native audio playback is closed"))?;
		stream
			.set_gain(gain as f32)
			.map_err(napi::Error::from_reason)
	}

	/// Close input, wait until queued samples reach the speaker, then release
	/// it.
	#[napi]
	pub async fn end(&self) -> Result<()> {
		{
			let mut stream = self.stream.lock();
			let Some(stream) = stream.as_mut() else {
				return Ok(());
			};
			stream.finish_input();
		}
		self.state.wait_for_drain().await;
		let stream = self.stream.lock().take();
		if let Some(mut stream) = stream {
			stream.stop().map_err(napi::Error::from_reason)?;
		}
		Ok(())
	}

	/// Stop immediately and discard all queued samples.
	#[napi]
	pub fn stop(&self) -> Result<()> {
		let stream = self.stream.lock().take();
		if let Some(mut stream) = stream {
			stream.stop().map_err(napi::Error::from_reason)?;
		}
		Ok(())
	}
}

#[cfg(target_os = "android")]
#[napi]
impl AudioPlayback {
	/// Open the default speaker at the requested logical sample rate.
	#[napi(constructor)]
	pub fn new(sample_rate: u32) -> Result<Self> {
		let _ = sample_rate;
		Err(napi::Error::from_reason("Native AudioPlayback is unsupported on Android/Termux"))
	}

	/// Queue mono floating-point PCM in playback order.
	#[napi]
	pub fn write(&self, samples: Float32Array) -> Result<()> {
		let _ = samples;
		Err(napi::Error::from_reason("Native AudioPlayback is unsupported on Android/Termux"))
	}

	/// Scale audio at render time so gain changes affect already queued
	/// samples.
	#[napi]
	pub fn set_gain(&self, gain: f64) -> Result<()> {
		let _ = gain;
		Err(napi::Error::from_reason("Native AudioPlayback is unsupported on Android/Termux"))
	}

	/// Close input, wait until queued samples reach the speaker, then release
	/// it.
	#[napi]
	pub async fn end(&self) -> Result<()> {
		Ok(())
	}

	/// Stop immediately and discard all queued samples.
	#[napi]
	pub fn stop(&self) -> Result<()> {
		Ok(())
	}
}
