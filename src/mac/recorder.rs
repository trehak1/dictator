use std::fs;
use std::path::{Path, PathBuf};

use block2::RcBlock;
use objc2::AnyThread;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Bool};
use objc2_av_foundation::{AVAuthorizationStatus, AVCaptureDevice, AVMediaTypeAudio};
use objc2_avf_audio::{AVAudioRecorder, AVFormatIDKey, AVNumberOfChannelsKey, AVSampleRateKey};
use objc2_foundation::{NSDictionary, NSNumber, NSString, NSURL};

const FLAC: u32 = u32::from_be_bytes(*b"flac");

pub enum Permission {
    Granted,
    Undetermined,
    Denied,
}

pub fn permission() -> Permission {
    let Some(audio) = (unsafe { AVMediaTypeAudio }) else {
        return Permission::Denied;
    };
    match unsafe { AVCaptureDevice::authorizationStatusForMediaType(audio) } {
        AVAuthorizationStatus::Authorized => Permission::Granted,
        AVAuthorizationStatus::NotDetermined => Permission::Undetermined,
        _ => Permission::Denied,
    }
}

/// Asks for the microphone; `done` runs on some other thread with the answer.
pub fn request_permission(done: impl Fn(bool) + Send + 'static) {
    let Some(audio) = (unsafe { AVMediaTypeAudio }) else {
        return done(false);
    };
    let block = RcBlock::new(move |granted: Bool| done(granted.as_bool()));
    unsafe { AVCaptureDevice::requestAccessForMediaType_completionHandler(audio, &block) };
}

/// Records 16 kHz mono FLAC from the default input.
pub struct Recorder {
    recorder: Retained<AVAudioRecorder>,
    path: PathBuf,
}

impl Recorder {
    pub fn start(path: &Path) -> Result<Recorder, String> {
        let (Some(format), Some(rate), Some(channels)) =
            (unsafe { (AVFormatIDKey, AVSampleRateKey, AVNumberOfChannelsKey) })
        else {
            return Err("AVFoundation chybí".to_owned());
        };
        let values: [Retained<AnyObject>; 3] = [
            NSNumber::new_u32(FLAC).into(),
            NSNumber::new_f64(16000.0).into(),
            NSNumber::new_u32(1).into(),
        ];
        let settings = NSDictionary::from_retained_objects(&[format, rate, channels], &values);
        let url = NSURL::fileURLWithPath(&NSString::from_str(&path.to_string_lossy()));
        let recorder =
            unsafe { AVAudioRecorder::initWithURL_settings_error(AVAudioRecorder::alloc(), &url, &settings) }
                .map_err(|e| e.localizedDescription().to_string())?;
        if !unsafe { recorder.record() } {
            return Err("mikrofon nenahrává".to_owned());
        }
        Ok(Recorder {
            recorder,
            path: path.to_owned(),
        })
    }

    pub fn stop(self) -> Result<(), String> {
        unsafe { self.recorder.stop() };
        match fs::metadata(&self.path) {
            Ok(file) if file.len() > 0 => Ok(()),
            _ => Err("nahrávka je prázdná".to_owned()),
        }
    }

    pub fn discard(self) {
        unsafe {
            self.recorder.stop();
            self.recorder.deleteRecording();
        }
    }
}
