//! The folder of music on the device, the right to read it, and the scan of it.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use crate::art::{self, Pictures};
use crate::library::{self, FileStamp, Library};

/// What a phone asks before files can be read. A computer asks nothing.
pub trait Access: Send {
    fn granted(&self) -> bool;
    /// Shows the system's question, if it still has one to show. The answer is read with
    /// [`Access::granted`] once the app is in front again.
    fn request(&self);
    fn open_settings(&self);
    fn open_url(&self, _url: &str) {}
}

/// What stands in the way of the music.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Gate {
    Open,
    Ask,
    Refused,
    Scanning,
    Empty,
}

pub(crate) struct Scanned {
    files: Vec<FileStamp>,
    pub library: Library,
    pub pictures: Pictures,
}

/// After this long with the app still in front, no question is on the screen: it was answered
/// with no, or Android does not ask any more.
const ANSWERED_AFTER: f64 = 1.0;

pub(crate) struct Device {
    folder: PathBuf,
    /// The folder as the listener knows it.
    pub label: String,
    access: Option<Box<dyn Access>>,
    granted: bool,
    /// When the listener was last asked for access.
    asked: Option<f64>,
    refused: bool,
    front: bool,
    /// The files of the library that is shown, once one was read.
    files: Option<Vec<FileStamp>>,
    scan: Option<Receiver<Option<Scanned>>>,
}

impl Device {
    pub fn new(folder: PathBuf, label: String, access: Option<Box<dyn Access>>) -> Self {
        Self {
            folder,
            label,
            access,
            granted: false,
            asked: None,
            refused: false,
            front: false,
            files: None,
            scan: None,
        }
    }

    /// Notices a change of the right to read, and rescans when the app comes to the front.
    pub fn watch(&mut self, time: f64, front: bool) {
        let returned = front && !std::mem::replace(&mut self.front, front);
        self.front = front;
        if returned || (self.asked.is_some() && !self.granted) {
            let granted = self.access.as_ref().is_none_or(|a| a.granted());
            let new = granted && !self.granted;
            self.granted = granted;
            if granted {
                self.asked = None;
                self.refused = false;
                if returned || new {
                    self.rescan();
                }
            } else if front && self.asked.is_some_and(|t| time - t > ANSWERED_AFTER) {
                self.asked = None;
                self.refused = true;
            }
        }
    }

    /// A new window: its clock starts again, and it needs the pictures of the files.
    pub fn reopen(&mut self) {
        self.front = false;
        self.asked = None;
        self.files = None;
        self.scan = None;
    }

    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    pub fn set_access(&mut self, access: Box<dyn Access>) {
        self.access = Some(access);
    }

    pub fn request(&mut self, time: f64) {
        if let Some(a) = &self.access {
            a.request();
            self.asked = Some(time);
        }
    }

    pub fn open_settings(&self) {
        if let Some(a) = &self.access {
            a.open_settings();
        }
    }

    pub fn open_url(&self, url: &str) {
        if let Some(a) = &self.access {
            a.open_url(url);
        }
    }

    /// Looks at the folder again, on a thread. Nothing changes if the files did not.
    pub fn rescan(&mut self) {
        if !self.granted || self.scan.is_some() {
            return;
        }
        let (send, receive) = channel();
        let (folder, label, known) = (self.folder.clone(), self.label.clone(), self.files.clone());
        std::thread::spawn(move || {
            let files = library::list(&folder);
            let scanned = (Some(&files) != known.as_ref()).then(|| {
                let library = Library::read(&files, &format!("Everything in {label}"));
                let pictures = art::pictures(&library);
                Scanned {
                    files,
                    library,
                    pictures,
                }
            });
            let _ = send.send(scanned);
        });
        self.scan = Some(receive);
    }

    /// The new library, once a scan found a change.
    pub fn scanned(&mut self) -> Option<Scanned> {
        match self.scan.as_ref()?.try_recv() {
            Err(TryRecvError::Empty) => None,
            result => {
                self.scan = None;
                let new = result.ok().flatten()?;
                self.files = Some(new.files.clone());
                Some(new)
            }
        }
    }

    /// Whether a frame should come soon, to read an answer.
    pub fn waiting(&self) -> bool {
        self.scan.is_some() || self.asked.is_some()
    }

    pub fn gate(&self, library: &Library) -> Gate {
        if !self.granted {
            if self.refused {
                Gate::Refused
            } else {
                Gate::Ask
            }
        } else if !library.tracks.is_empty() {
            Gate::Open
        } else if self.files.is_none() || self.scan.is_some() {
            Gate::Scanning
        } else {
            Gate::Empty
        }
    }
}

/// Somewhere the phone can send the music.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct AudioOutput {
    /// The id Android and AAudio know it by. A device plugged in again gets a new one.
    pub id: i32,
    pub name: String,
    pub kind: AudioOutputKind,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum AudioOutputKind {
    Speaker,
    Wired,
    Bluetooth,
    Usb,
    Hdmi,
    Dock,
    Aux,
    HearingAid,
}

/// Reads what `PlayerService.getAudioOutputs` answers. What is not understood is left out.
#[cfg_attr(not(any(test, target_os = "android")), allow(dead_code))]
pub(crate) fn parse_audio_outputs(json: &str) -> Vec<AudioOutput> {
    let list: Vec<serde_json::Value> = serde_json::from_str(json).unwrap_or_default();
    list.iter()
        .filter_map(|v| {
            // The numbers of android.media.AudioDeviceInfo.
            let kind = match v["type"].as_i64()? {
                2 => AudioOutputKind::Speaker,
                3 | 4 => AudioOutputKind::Wired,
                8 | 26 | 27 => AudioOutputKind::Bluetooth,
                11 | 22 => AudioOutputKind::Usb,
                9 | 10 | 29 => AudioOutputKind::Hdmi,
                13 | 14 => AudioOutputKind::Dock,
                19 => AudioOutputKind::Aux,
                23 => AudioOutputKind::HearingAid,
                _ => return None,
            };
            Some(AudioOutput {
                id: i32::try_from(v["id"].as_i64()?).ok()?,
                name: v["name"].as_str()?.to_owned(),
                kind,
            })
        })
        .collect()
}

/// A Bluetooth device that is paired but may or may not be connected.
#[derive(Clone, Debug)]
pub(crate) struct PairedBluetooth {
    pub address: String,
    pub name: String,
    pub connected: bool,
}

pub(crate) fn parse_paired_bluetooth(json: &str) -> Vec<PairedBluetooth> {
    let Ok(arr) = serde_json::from_str::<serde_json::Value>(json) else {
        return Vec::new();
    };
    let Some(arr) = arr.as_array() else {
        return Vec::new();
    };
    arr.iter()
        .filter_map(|v| {
            Some(PairedBluetooth {
                address: v["address"].as_str()?.to_owned(),
                name: v["name"].as_str()?.to_owned(),
                connected: v["connected"].as_bool().unwrap_or(false),
            })
        })
        .collect()
}
