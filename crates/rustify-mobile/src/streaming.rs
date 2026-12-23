use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use rustify_core::{
    ApiClient, AudioCache, AuthSession, SpClient,
    await_device_login, load_stored_session,
};

#[derive(Clone)]
pub enum LoginState {
    LoggedOut,
    Pending { user_code: String, uri: String },
    LoggedIn { username: Option<String> },
    Failed(String),
}

pub struct Streaming {
    rt: tokio::runtime::Runtime,
    state: Arc<Mutex<LoginState>>,
    sp: Arc<Mutex<Option<SpClient>>>,
    cache: Option<AudioCache>,
}

impl Streaming {
    pub fn new(data_dir: PathBuf) -> Self {
        #[allow(deprecated)]
        unsafe {
            std::env::set_var("XDG_DATA_HOME", &data_dir);
        }
        let rt = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .worker_threads(2)
            .build()
            .expect("a tokio runtime");
        let cache_dir = data_dir.join("rustify").join("audio-cache");
        let _ = std::fs::create_dir_all(&cache_dir);
        let cache = Some(AudioCache::new(cache_dir, 512 * 1024 * 1024));
        let state = Arc::new(Mutex::new(LoginState::LoggedOut));
        let sp = Arc::new(Mutex::new(None));
        let mut streaming = Self {
            rt,
            state,
            sp,
            cache,
        };
        streaming.try_restore();
        streaming
    }

    pub fn login_state(&self) -> LoginState {
        self.state.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    fn set_state(&self, new: LoginState) {
        *self.state.lock().unwrap_or_else(|e| e.into_inner()) = new;
    }

    fn set_sp(&self, client: Option<SpClient>) {
        *self.sp.lock().unwrap_or_else(|e| e.into_inner()) = client;
    }

    fn try_restore(&mut self) {
        if let Some(stored) = load_stored_session() {
            match self.rt.block_on(AuthSession::from_default()) {
                Ok(session) => {
                    let api = ApiClient::from_session(&session);
                    self.set_sp(Some(SpClient::new(api)));
                    self.set_state(LoginState::LoggedIn {
                        username: stored.username,
                    });
                }
                Err(e) => {
                    eprintln!("rustify: session restore failed: {e}");
                }
            }
        }
    }

    pub fn start_login(&self) {
        let state = self.state.clone();
        let sp = self.sp.clone();
        self.rt.spawn(async move {
            let scope = rustify_core::login::DEFAULT_SCOPES;
            let state2 = state.clone();
            let result = await_device_login(scope, |code, status| {
                if status == "pending" {
                    *state2.lock().unwrap_or_else(|e| e.into_inner()) = LoginState::Pending {
                        user_code: code.user_code.clone(),
                        uri: code.verification_uri_complete.clone(),
                    };
                }
            })
            .await;
            match result {
                Ok(session) => {
                    let username = session.username.clone();
                    match AuthSession::from_default().await {
                        Ok(auth) => {
                            let api = ApiClient::from_session(&auth);
                            *sp.lock().unwrap_or_else(|e| e.into_inner()) =
                                Some(SpClient::new(api));
                            *state.lock().unwrap_or_else(|e| e.into_inner()) =
                                LoginState::LoggedIn { username };
                        }
                        Err(e) => {
                            *state.lock().unwrap_or_else(|e| e.into_inner()) =
                                LoginState::Failed(e.to_string());
                        }
                    }
                }
                Err(e) => {
                    *state.lock().unwrap_or_else(|e| e.into_inner()) =
                        LoginState::Failed(e.to_string());
                }
            }
        });
    }

    pub fn fetch(&self, uri: &str) -> Result<Arc<Vec<u8>>, String> {
        let sp = self
            .sp
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        let Some(sp) = sp else {
            return Err("not logged in".into());
        };
        let cache = self.cache.as_ref();
        let uri = uri.to_owned();
        self.rt
            .block_on(async { sp.fetch_decrypted_ogg_cached(&uri, cache).await })
            .map(|(_format, data)| data)
            .map_err(|e| e.to_string())
    }
}
