//! The usage probes (ADR 0001 §6, "probe usage"; F065 and F122 of the dossier's inventory): what is
//! left of Claude's and Codex's windows, read from two endpoints that are not documented, with the
//! sign-in tokens the two CLIs keep in their files. A token is read into this process and sent only
//! as the bearer of its own provider's request; it never reaches a reading, a reason, a log or a file
//! (threat model §3.12, V19). Nothing is renewed: a token that expired stays so until its CLI runs.
//!
//! **Only with the user's consent** (the owner's decision on #396). With the probes refused, nothing
//! here opens a credentials file or asks an endpoint, and every provider reads
//! [`UsageStatus::ProbeOff`], which is not [`UsageStatus::Unknown`]: a refused probe is a state, not
//! a failure. The only value that holds the credentials' paths and the transport is built from
//! [`ProbeConsent::Granted`].
//!
//! Every failure is a reading with its reason, never an error: the endpoints can change without
//! notice, and an answer the probe does not expect reads unknown.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use regia_identity::prototype_env_var;
use regia_store::{
    Account, AccountId, AccountOrigin, AccountStatus, Accounts, Clock, NO_DATA, Precision,
    ProviderUsage, Reading, SystemClock, TokenState, TokenStatus, WallTime, Window,
};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::{AgentService, Env, LaunchSurface, ServiceId, WakeOutcome};

/// The user's answer, at setup, to the usage probes (ADR 0001 §6). Without an answer there is no
/// consent: see [`crate::Settings::probe_consent`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProbeConsent {
    Granted,
    Refused,
}

/// Claude's endpoint, not documented: the one Claude Code reads its own usage from.
pub const CLAUDE_URL: &str = "https://api.anthropic.com/api/oauth/usage";
/// Codex's endpoint, not documented.
pub const CODEX_URL: &str = "https://chatgpt.com/backend-api/wham/usage";
/// Below this, Codex's token is about to expire and the reading says so: one day, the prototype's
/// `SOGLIA_TOKEN_S` (#314 of the dossier).
pub const TOKEN_WARNING_S: i64 = 24 * 3600;

/// The windows, by name and length in seconds.
const WINDOWS: [(&str, f64); 2] = [("5h", 5.0 * 3600.0), ("7d", 7.0 * 24.0 * 3600.0)];

/// The reason of every provider when the user refused the probes.
pub const PROBES_OFF: &str = "the usage probes are off: the user did not consent to them";
/// Where macOS keeps Claude Code's sign-in is not proven, so the probe does not look there.
pub const MACOS_CLAUDE: &str =
    "where Claude Code keeps its credentials on macOS is not proven: the probe does not read them";
/// The reason of an account other than the main one whose token expired: nobody works on it now, so it is left out of
/// the worst (#804 of the dossier).
pub const NOT_IN_USE: &str = "not in use (token expired)";
/// The reason of the main folder whose token expired: the token wake-up starts from it (#190 of the dossier).
const CLAUDE_EXPIRED: &str = "token expired: Claude Code renews it, the probe does not";
/// The reason of a folder other than the main one whose credentials are there and do not read.
const PROFILE_UNREADABLE: &str = "the profile's credentials cannot be read";
/// The reason of a window of the aggregate that an account read did not give.
const WINDOW_NOT_READ: &str = "window not read";
/// The reason of a window of the aggregate when no account was read.
const NO_ACCOUNT_READ: &str = "no account read";
/// How many characters of an organization a reading shows: the prototype's `ORG_CIFRE`.
const ORGANIZATION_CHARS: usize = 8;
/// Claude Code's file of the signed-in account, in the home beside its folder or inside the folder of its variable.
/// Only the organization and whether extra usage is on are read from it.
const IDENTITY_FILE: &str = ".claude.json";

/// Why a GET gave no body.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransportError {
    /// The endpoint answered with this status, outside 2xx. A redirect is one too: none is followed.
    Status(u16),
    Timeout,
    /// No connection: the name, the network or TLS.
    Unreachable,
    /// The answer could not be read whole.
    Invalid,
}

/// The port the probes ask the endpoints through. The product's is [`crate::Https`]; a test
/// answers from recorded responses and never reaches a real endpoint.
pub trait Transport: Send + Sync {
    /// One GET of `url` with `bearer` as its token and `headers` besides: the body of a 2xx answer.
    /// The bearer must not appear in any error.
    fn get(
        &self,
        url: &str,
        bearer: &Bearer,
        headers: &[(&'static str, String)],
    ) -> Result<Vec<u8>, TransportError>;
}

/// A sign-in token on its way to its endpoint. It does not print: its `Debug` hides it, and it has
/// no `Display`.
pub struct Bearer(pub(crate) String);

impl Bearer {
    /// The token, for the `Authorization` header and nothing else.
    #[must_use]
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for Bearer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Bearer(<hidden>)")
    }
}

/// The system the probes run on: the place of Claude's credentials depends on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    MacOs,
    Other,
}

impl Platform {
    #[must_use]
    pub fn current() -> Platform {
        if cfg!(target_os = "macos") {
            Platform::MacOs
        } else {
            Platform::Other
        }
    }

    /// Whether the probes read Claude's windows and token here, with the consent. On macOS they do not:
    /// where Claude Code keeps its credentials is not proven there ([`MACOS_CLAUDE`]). This is the one
    /// place the rule lives: the probes ask it, and so does whoever must know what they never read, such
    /// as the budget gate of the controller, which then does not trust what the cache holds of Claude.
    #[must_use]
    pub fn probes_read_claude(self) -> bool {
        self != Platform::MacOs
    }
}

/// The usage probes, with the user's consent or without it.
pub struct UsageProbes {
    clock: Arc<dyn Clock>,
    granted: Option<Granted>,
}

/// What only a consent builds: the environment the credentials are found by, and the transport.
struct Granted {
    env: Env,
    transport: Box<dyn Transport>,
    platform: Platform,
}

impl UsageProbes {
    /// The probes as `consent` allows them. With [`ProbeConsent::Refused`] the environment and the
    /// transport are dropped here, unused.
    pub fn new(
        consent: ProbeConsent,
        env: Env,
        transport: impl Transport + 'static,
    ) -> UsageProbes {
        let granted = (consent == ProbeConsent::Granted).then(|| Granted {
            env,
            transport: Box::new(transport),
            platform: Platform::current(),
        });
        UsageProbes {
            clock: Arc::new(SystemClock),
            granted,
        }
    }

    /// Reads time, and the local offset the readings are written in, from `clock`.
    #[must_use]
    pub fn with_clock(mut self, clock: impl Clock + 'static) -> UsageProbes {
        self.clock = Arc::new(clock);
        self
    }

    /// As if on `platform`, for the tests of another system's rule.
    #[must_use]
    pub fn on_platform(mut self, platform: Platform) -> UsageProbes {
        if let Some(granted) = &mut self.granted {
            granted.platform = platform;
        }
        self
    }

    #[must_use]
    pub fn consent(&self) -> ProbeConsent {
        if self.granted.is_some() {
            ProbeConsent::Granted
        } else {
            ProbeConsent::Refused
        }
    }

    /// Both providers, now: the prototype's `sonda()`.
    #[must_use]
    pub fn read(&self) -> Reading {
        let now = self.clock.now();
        Reading {
            generated: Some(self.local(now, Precision::Seconds)),
            providers: vec![
                ("claude".to_owned(), self.claude()),
                ("codex".to_owned(), self.codex()),
            ],
            cache: None,
        }
    }

    /// Claude's windows from every account in use (#804 of the dossier): the home's folder, the folder of
    /// `CLAUDE_CONFIG_DIR` and the profiles of the launch surface with credentials, one reading per account and the
    /// same organization once, never renewing a token. The main account ([`main_folder`]) must read; another one with no
    /// credentials is skipped, and with an expired token is not in use. Each window is the worst account's; an account
    /// in use that cannot be read makes the windows unknown, and the reason names it.
    #[must_use]
    pub fn claude(&self) -> ProviderUsage {
        let provider = ServiceId::Claude.id();
        let Some(granted) = &self.granted else {
            return ProviderUsage::probe_off(provider, PROBES_OFF);
        };
        if !granted.platform.probes_read_claude() {
            return ProviderUsage::unknown(provider, None, MACOS_CLAUDE, None);
        }
        let now = self.clock.now();
        let folders = claude_folders(&granted.env);
        let main = main_folder(&folders).map_or(AccountOrigin::Default, |folder| folder.origin);
        let mut groups: Vec<Vec<Entry>> = Vec::new();
        for (index, folder) in folders.iter().enumerate() {
            let Some(entry) = claude_entry(folder, main, index, now) else {
                continue;
            };
            match groups.iter_mut().find(|group| group[0].key == entry.key) {
                Some(group) => group.push(entry),
                None => groups.push(vec![entry]),
            }
        }
        let accounts: Vec<Account> = groups
            .into_iter()
            .map(|group| self.group_account(granted, group, main, now))
            .collect();
        if accounts.is_empty() {
            return ProviderUsage::unknown(
                provider,
                None,
                "Claude's credentials were not found",
                None,
            );
        }
        aggregate(provider, accounts)
    }

    /// The account of the folders of one organization: the first one's failure, else a reading with a valid token, the
    /// `main` folder's before the others', else the main folder expired (unknown, for the wake-up), else not in use.
    ///
    /// The account of the variable's folder keeps that origin when another folder's token reads it: the reading then
    /// says which account is the main one ([`Accounts::main_origin`]). The home's takes the origin of the folder that
    /// read it, as the prototype's.
    fn group_account(
        &self,
        granted: &Granted,
        mut group: Vec<Entry>,
        main: AccountOrigin,
        now: WallTime,
    ) -> Account {
        if let Some(error) = group[0].error.clone() {
            return group[0].account(AccountStatus::Unknown, Some(error));
        }
        let of_main = group.iter().position(|entry| entry.origin == main);
        let valid = of_main
            .filter(|&index| !group[index].expired)
            .or_else(|| group.iter().position(|entry| !entry.expired));
        if let Some(valid) = valid {
            let mut entry = group.swap_remove(valid);
            if of_main.is_some() && main == AccountOrigin::Environment {
                entry.origin = main;
            }
            return self.claude_account(granted, entry, now);
        }
        match of_main {
            Some(index) => {
                group[index].account(AccountStatus::Unknown, Some(CLAUDE_EXPIRED.to_owned()))
            }
            None => group[0].account(AccountStatus::NotInUse, Some(NOT_IN_USE.to_owned())),
        }
    }

    /// One reading of the endpoint with an account's token: its windows, or why they are unknown.
    fn claude_account(&self, granted: &Granted, entry: Entry, now: WallTime) -> Account {
        let mut account = entry.account(AccountStatus::Unknown, None);
        let Some(bearer) = entry.bearer else {
            account.reason = Some("Claude's OAuth token is absent".to_owned());
            return account;
        };
        let headers = [("anthropic-beta", "oauth-2025-04-20".to_owned())];
        let answer = match granted.transport.get(CLAUDE_URL, &bearer, &headers) {
            Ok(body) => body,
            Err(error) => {
                account.reason = Some(transport_reason(error));
                return account;
            }
        };
        drop(bearer);
        let Some(data) = json_object(&answer) else {
            account.reason = Some(answer_reason(&answer).to_owned());
            return account;
        };
        let windows = vec![
            (
                "5h".to_owned(),
                self.claude_window(data.get("five_hour"), now),
            ),
            (
                "7d".to_owned(),
                self.claude_window(data.get("seven_day"), now),
            ),
        ];
        if !windows.iter().any(|(_, window)| window.is_ok()) {
            let reason = windows
                .iter()
                .find_map(|(_, window)| window.reason().filter(|reason| !reason.is_empty()))
                .unwrap_or(NO_DATA);
            account.reason = Some(reason.to_owned());
            return account;
        }
        account.status = AccountStatus::Ok;
        account.windows = windows;
        // Extra usage as the endpoint says it, not the local file (#804, D2).
        account.extra_usage = data
            .get("extra_usage")
            .and_then(Value::as_object)
            .and_then(|extra| extra.get("is_enabled"))
            .and_then(Value::as_bool);
        account
    }

    /// Codex's windows, from `tokens` in its `auth.json`. Its token's expiry comes from the token
    /// itself, decoded and never verified or sent elsewhere: past it, the endpoint is not asked.
    #[must_use]
    pub fn codex(&self) -> ProviderUsage {
        let provider = ServiceId::Codex.id();
        let Some(granted) = &self.granted else {
            return ProviderUsage::probe_off(provider, PROBES_OFF);
        };
        let doc = match read_json(credentials(&granted.env, ServiceId::Codex), "Codex") {
            Ok(doc) => doc,
            Err(reason) => return ProviderUsage::unknown(provider, None, reason, None),
        };
        let tokens = doc.get("tokens").and_then(Value::as_object);
        let Some((tokens, bearer)) =
            tokens.and_then(|tokens| Some((tokens, Bearer(text(tokens, "access_token")?))))
        else {
            return ProviderUsage::unknown(provider, None, "Codex's token is absent", None);
        };
        let now = self.clock.now();
        let token = self.token_state(jwt_expiry(bearer.expose()), now);
        if token.status == TokenStatus::Expired {
            let reason = format!(
                "token expired on {}: Codex renews it at its next request (run Codex), the probe does not",
                self.when(token.expires_at.as_deref())
            );
            return ProviderUsage::unknown(provider, None, reason, Some(token));
        }
        let mut headers = Vec::new();
        if let Some(account) = tokens.get("account_id").filter(|account| truthy(account)) {
            headers.push(("ChatGPT-Account-Id", python_str(account)));
        }
        let answer = match granted.transport.get(CODEX_URL, &bearer, &headers) {
            Ok(body) => body,
            Err(TransportError::Status(code @ (401 | 403))) => {
                let reason = if token.expires_at.is_some() {
                    format!(
                        "token refused (HTTP {code}) although its expiry has not passed (it expires on {}): revoked or invalid, Codex may need a new sign-in; the probe does not renew it",
                        self.when(token.expires_at.as_deref())
                    )
                } else {
                    refused_reason(code)
                };
                let refused = TokenState {
                    status: TokenStatus::Refused,
                    http_status: Some(code),
                    ..token
                };
                return ProviderUsage::unknown(provider, None, reason, Some(refused));
            }
            Err(error) => {
                return ProviderUsage::unknown(
                    provider,
                    None,
                    transport_reason(error),
                    Some(token),
                );
            }
        };
        drop(bearer);
        let Some(data) = json_object(&answer) else {
            return ProviderUsage::unknown(provider, None, answer_reason(&answer), Some(token));
        };
        let plan = text(&data, "plan_type");
        ProviderUsage::new(
            provider,
            plan,
            self.codex_windows(data.get("rate_limit")),
            Some(token),
            None,
        )
    }

    /// When Claude's sign-in token expires, local time to the second: `expiresAt` alone, never the
    /// token, of the main folder ([`main_folder`]), the account whose expired token makes the budget unknown (#804, D3)
    /// and the one the wake-up's session signs in with. The token wake-up compares it before and after (#190 of the
    /// dossier). `None` without consent, on macOS, or when it cannot be read.
    #[must_use]
    pub fn claude_token_expiry(&self) -> Option<String> {
        let granted = self
            .granted
            .as_ref()
            .filter(|granted| granted.platform.probes_read_claude())?;
        let folders = claude_folders(&granted.env);
        let doc = read_json(main_folder(&folders)?.credentials.clone(), "Claude").ok()?;
        let ms = doc
            .get("claudeAiOauth")?
            .as_object()?
            .get("expiresAt")
            .and_then(number)?;
        WallTime::from_unix_secs_f64(ms / 1000.0).map(|at| self.local(at, Precision::Seconds))
    }

    /// Codex's token from the file alone, no network: its state and expiry, for the brief (#550 of the
    /// dossier). `None` without consent or when the expiry cannot be read.
    #[must_use]
    pub fn codex_token(&self) -> Option<TokenState> {
        let granted = self.granted.as_ref()?;
        let doc = read_json(credentials(&granted.env, ServiceId::Codex), "Codex").ok()?;
        let token = doc
            .get("tokens")?
            .as_object()?
            .get("access_token")?
            .as_str()?;
        Some(self.token_state(jwt_expiry(token), self.clock.now()))
            .filter(|state| state.expires_at.is_some())
    }

    /// The token wake-up of `surface`, with Claude's expiry read before and after it by
    /// [`UsageProbes::claude_token_expiry`]: the real reader the wake-up composes (#462).
    pub fn wake(&self, surface: &dyn LaunchSurface) -> WakeOutcome {
        WakeOutcome::with_expiry(|| self.claude_token_expiry(), || surface.wake())
    }

    fn claude_window(&self, block: Option<&Value>, now: WallTime) -> Window {
        let Some(block) = block.and_then(Value::as_object) else {
            return Window::unknown("field missing in the answer");
        };
        let Some(utilization) = block.get("utilization").filter(|value| !value.is_null()) else {
            return Window::unknown("utilization is null in the answer");
        };
        let unexpected = || Window::unknown("unexpected format of the field");
        let Some(used) = python_float(utilization) else {
            return unexpected();
        };
        match block.get("resets_at").filter(|value| truthy(value)) {
            None => Window::read(used, None),
            Some(reset) => match WallTime::parse_iso(&python_str(reset)) {
                Some(at) => Window::read(
                    used,
                    Some((self.local(at, Precision::Minutes), whole_seconds(now, at))),
                ),
                None => unexpected(),
            },
        }
    }

    /// The prototype's `_finestre_codex`: each window by its length, the order of the answer only as
    /// a fallback for a block that does not say its length.
    fn codex_windows(&self, rate_limit: Option<&Value>) -> Vec<(String, Window)> {
        let Some(rate_limit) = rate_limit.and_then(Value::as_object) else {
            return WINDOWS
                .iter()
                .map(|(name, _)| {
                    (
                        (*name).to_owned(),
                        Window::unknown("rate_limit missing in the answer"),
                    )
                })
                .collect();
        };
        let blocks = [
            rate_limit.get("primary_window"),
            rate_limit.get("secondary_window"),
        ];
        let mut found: Vec<(String, Window)> = Vec::new();
        for block in blocks {
            let length = block
                .and_then(Value::as_object)
                .and_then(|block| block.get("limit_window_seconds"))
                .and_then(Value::as_f64);
            for (name, seconds) in WINDOWS {
                if length == Some(seconds) && !found.iter().any(|(other, _)| other == name) {
                    found.push((name.to_owned(), self.codex_window(block)));
                }
            }
        }
        for ((name, _), block) in WINDOWS.iter().zip(blocks) {
            if !found.iter().any(|(other, _)| other == name) {
                let without_length = block.and_then(Value::as_object).is_some_and(|block| {
                    block.get("limit_window_seconds").is_none_or(Value::is_null)
                });
                let window = if without_length {
                    self.codex_window(block)
                } else {
                    Window::unknown("window missing from the answer")
                };
                found.push(((*name).to_owned(), window));
            }
        }
        found
    }

    fn codex_window(&self, block: Option<&Value>) -> Window {
        let block = block.and_then(Value::as_object);
        let field = |name: &str| {
            block
                .and_then(|block| block.get(name))
                .filter(|value| !value.is_null())
        };
        let (Some(used), Some(reset)) = (field("used_percent"), field("reset_at")) else {
            return Window::unknown("field missing in the answer");
        };
        match (
            python_float(used),
            python_float(reset).and_then(WallTime::from_unix_secs_f64),
        ) {
            (Some(used), Some(at)) => Window::read(
                used,
                Some((
                    self.local(at, Precision::Minutes),
                    whole_seconds(self.clock.now(), at),
                )),
            ),
            _ => Window::unknown("unexpected format of the field"),
        }
    }

    /// The prototype's `_token_codex`: the state from the expiry alone, `expires_at` absolute.
    fn token_state(&self, expiry: Option<WallTime>, now: WallTime) -> TokenState {
        let Some(at) = expiry else {
            return TokenState {
                status: TokenStatus::Unknown,
                expires_at: None,
                expires_in_s: None,
                reason: Some("the token's expiry cannot be read".to_owned()),
                http_status: None,
            };
        };
        let left = now.seconds_until(at).trunc() as i64;
        let status = if left <= 0 {
            TokenStatus::Expired
        } else if left < TOKEN_WARNING_S {
            TokenStatus::Expiring
        } else {
            TokenStatus::Valid
        };
        TokenState {
            status,
            expires_at: Some(self.local(at, Precision::Seconds)),
            expires_in_s: Some(left.max(0)),
            reason: None,
            http_status: None,
        }
    }

    fn local(&self, at: WallTime, precision: Precision) -> String {
        at.to_local_iso(self.clock.local_offset_s(at), precision)
    }

    /// The day and time of an expiry in a reason.
    fn when(&self, expires_at: Option<&str>) -> String {
        expires_at.and_then(WallTime::parse_iso).map_or_else(
            || "?".to_owned(),
            |at| at.to_local_day_time(self.clock.local_offset_s(at)),
        )
    }
}

/// Where a service's credentials are: the prototype's variable, else the file in the service's folder. Codex's
/// folder follows its own variable (`CODEX_HOME`) and then the home. Claude's here is the home's, whatever
/// `CLAUDE_CONFIG_DIR` says: which of the two is the main one is [`main_folder`]'s to say.
fn credentials(env: &Env, service: ServiceId) -> Option<PathBuf> {
    let agent = AgentService::known(service);
    match service {
        ServiceId::Claude => env
            .get(&prototype_env_var("CLAUDE_CREDENTIALS"))
            .map(PathBuf::from)
            .or_else(|| {
                agent
                    .home_folder(env)
                    .map(|folder| folder.join(agent.credentials_name()))
            }),
        ServiceId::Codex => env
            .get(&prototype_env_var("CODEX_AUTH"))
            .map(PathBuf::from)
            .or_else(|| agent.credentials_file(env)),
    }
}

/// A folder of Claude Code's to read: where its credentials are, where its account's identity may be, and where it
/// was found. Its paths never leave the process.
struct ClaudeFolder {
    origin: AccountOrigin,
    credentials: Option<PathBuf>,
    identity: Vec<PathBuf>,
}

/// The folders of Claude's accounts, in order (the prototype's `_cartelle_claude`): the home's, the folder of
/// `CLAUDE_CONFIG_DIR`, the profiles of the launch surface with credentials, which only its adapter finds. With the
/// prototype's variable of the credentials (the tests) the default is that file and the others come only from the
/// prototype's variable of the folders: neither the machine's variable nor its profiles enter a test. A folder
/// reached two ways counts once.
fn claude_folders(env: &Env) -> Vec<ClaudeFolder> {
    let service = AgentService::known(ServiceId::Claude);
    let name = service.credentials_name();
    let identity_beside = |file: &Path| file.parent().map(|folder| folder.join(IDENTITY_FILE));
    let default = credentials(env, ServiceId::Claude);
    let others: Vec<(AccountOrigin, PathBuf)> =
        if env.get(&prototype_env_var("CLAUDE_CREDENTIALS")).is_some() {
            env.get(&prototype_env_var("CLAUDE_CARTELLE"))
                .map(|list| {
                    std::env::split_paths(list)
                        .filter(|folder| !folder.as_os_str().is_empty())
                        .map(|folder| (AccountOrigin::Profile, folder))
                        .collect()
                })
                .unwrap_or_default()
        } else {
            let moved = env
                .get(service.home_env())
                .map(|folder| (AccountOrigin::Environment, PathBuf::from(folder)));
            let profiles = crate::orca::profiles::claude_profile_homes(env, name)
                .into_iter()
                .map(|home| (AccountOrigin::Profile, home));
            moved.into_iter().chain(profiles).collect()
        };
    let in_the_home = env
        .get(&prototype_env_var("CLAUDE_CREDENTIALS"))
        .is_none()
        .then(|| env.home().map(|home| home.join(IDENTITY_FILE)))
        .flatten();
    let mut seen: Vec<String> = default.as_deref().map(same_file).into_iter().collect();
    let mut folders = vec![ClaudeFolder {
        origin: AccountOrigin::Default,
        identity: in_the_home
            .into_iter()
            .chain(default.as_deref().and_then(identity_beside))
            .collect(),
        credentials: default,
    }];
    for (origin, folder) in others {
        let credentials = folder.join(name);
        let key = same_file(&credentials);
        if !seen.contains(&key) {
            seen.push(key);
            folders.push(ClaudeFolder {
                origin,
                credentials: Some(credentials),
                identity: vec![folder.join(IDENTITY_FILE)],
            });
        }
    }
    folders
}

/// The folder of Claude's main account: the one the product's sessions and the token wake-up sign in with, since both
/// pass `CLAUDE_CONFIG_DIR` on. It is that variable's when it is among the `folders`, that is when it is set and names
/// another folder than the home's, and the home's otherwise. The prototype's is always the home's: a difference on
/// purpose (#927 of the dossier).
fn main_folder(folders: &[ClaudeFolder]) -> Option<&ClaudeFolder> {
    folders
        .iter()
        .find(|folder| folder.origin == AccountOrigin::Environment)
        .or_else(|| folders.first())
}

/// One key for a file reached two ways, the prototype's `_norma`: the absolute path with its links resolved as far as
/// it exists, without case on Windows.
fn same_file(path: &Path) -> String {
    let resolved = std::fs::canonicalize(path)
        .or_else(|_| {
            let (parent, name) = (path.parent().unwrap_or(path), path.file_name());
            std::fs::canonicalize(parent).map(|parent| match name {
                Some(name) => parent.join(name),
                None => parent,
            })
        })
        .or_else(|_| std::path::absolute(path))
        .unwrap_or_else(|_| path.to_path_buf());
    let text = resolved.to_string_lossy();
    let text = text.strip_prefix(r"\\?\").unwrap_or(&text);
    if cfg!(windows) {
        text.replace('/', "\\").to_lowercase()
    } else {
        text.to_owned()
    }
}

/// What a folder holds, read locally with no network, as the prototype reads it: the account it is, its token
/// and whether it expired, or why it does not read. It holds the token and the whole organization: it does not
/// print, and stays in this module.
struct Entry {
    origin: AccountOrigin,
    plan: Option<String>,
    organization: Option<String>,
    extra_usage_local: Option<bool>,
    /// What tells accounts apart: the organization, else the folder's place, so a folder without one is an account of
    /// its own. Never in a reading.
    key: String,
    bearer: Option<Bearer>,
    expired: bool,
    error: Option<String>,
}

impl Entry {
    /// The account as a reading shows it: the organization shortened, never the token.
    fn account(&self, status: AccountStatus, reason: Option<String>) -> Account {
        Account {
            id: AccountId {
                organization: self
                    .organization
                    .as_ref()
                    .map(|organization| organization.chars().take(ORGANIZATION_CHARS).collect()),
                plan: self.plan.clone(),
                origin: Some(self.origin.value().to_owned()),
            },
            status,
            extra_usage_local: self.extra_usage_local,
            extra_usage: None,
            windows: Vec::new(),
            reason,
        }
    }
}

/// A folder read locally. `None` for a folder other than the `main` one that has no credentials, or no token: it is
/// skipped. A folder whose credentials do not read, or cannot be looked for, gives its failure; the main one's says why.
fn claude_entry(
    folder: &ClaudeFolder,
    main: AccountOrigin,
    index: usize,
    now: WallTime,
) -> Option<Entry> {
    let is_main = folder.origin == main;
    let entry = Entry {
        origin: folder.origin,
        plan: None,
        organization: None,
        extra_usage_local: None,
        key: format!("?{index}"),
        bearer: None,
        expired: false,
        error: None,
    };
    let fail = |mut entry: Entry, reason: String, skip: bool| {
        if !is_main && skip {
            return None;
        }
        entry.error = Some(if is_main {
            reason
        } else {
            PROFILE_UNREADABLE.to_owned()
        });
        Some(entry)
    };
    let looked = folder
        .credentials
        .as_ref()
        .map(|path| (path, std::fs::metadata(path)));
    let path = match looked {
        Some((path, Ok(found))) if found.is_file() => path,
        looked => {
            // Not there, unless the system would not say: then someone may be signed in.
            let absent = !matches!(&looked, Some((_, Err(error))) if !is_absent(error));
            let reason = "Claude's credentials were not found".to_owned();
            return fail(entry, reason, absent);
        }
    };
    let doc = match read_json(Some(path.clone()), "Claude") {
        Ok(doc) => doc,
        Err(reason) => return fail(entry, reason, false),
    };
    let oauth = doc.get("claudeAiOauth").and_then(Value::as_object);
    let Some((oauth, token)) = oauth.and_then(|oauth| Some((oauth, text(oauth, "accessToken")?)))
    else {
        return fail(entry, "Claude's OAuth token is absent".to_owned(), true);
    };
    let (organization, extra_usage_local) = identity(&folder.identity);
    let organization = text(oauth, "organizationUuid").or(organization);
    Some(Entry {
        plan: text(oauth, "subscriptionType"),
        key: organization.clone().unwrap_or(entry.key),
        organization,
        extra_usage_local,
        bearer: Some(Bearer(token)),
        expired: oauth
            .get("expiresAt")
            .and_then(number)
            .is_some_and(|ms| ms / 1000.0 <= now.unix_secs_f64()),
        ..entry
    })
}

/// Whether the failure to look for a file says that it is not there.
fn is_absent(error: &std::io::Error) -> bool {
    use std::io::ErrorKind::{NotADirectory, NotFound};
    matches!(error.kind(), NotFound | NotADirectory)
}

/// The fields of the signed-in account that the probes read: nothing else of it is kept, a name or an address never.
#[derive(Deserialize)]
struct IdentityFile {
    #[serde(rename = "oauthAccount", default)]
    account: Option<IdentityFields>,
}

#[derive(Deserialize)]
struct IdentityFields {
    #[serde(rename = "organizationUuid", default)]
    organization: Option<Value>,
    #[serde(rename = "hasExtraUsageEnabled", default)]
    extra_usage: Option<Value>,
}

/// The organization, whole, and whether extra usage is on, from the account of the first identity file that reads.
fn identity(candidates: &[PathBuf]) -> (Option<String>, Option<bool>) {
    for path in candidates {
        let Ok(bytes) = std::fs::read(path) else {
            continue;
        };
        let Ok(IdentityFile {
            account: Some(account),
        }) = serde_json::from_slice::<IdentityFile>(&bytes)
        else {
            continue;
        };
        let organization = account
            .organization
            .as_ref()
            .and_then(Value::as_str)
            .filter(|organization| !organization.is_empty())
            .map(str::to_owned);
        return (
            organization,
            account.extra_usage.as_ref().and_then(Value::as_bool),
        );
    }
    (None, None)
}

/// `account <organization> (<plan>)`: how a reason names an account.
fn account_name(id: &AccountId) -> String {
    format!(
        "account {} ({})",
        id.organization.as_deref().unwrap_or("?"),
        id.plan.as_deref().unwrap_or("?")
    )
}

/// Claude's reading from the accounts read (the prototype's `aggrega_claude`): each window is the worst account's,
/// the used most, with its reset; on a tie, the first. An account in use that cannot be read makes both windows
/// unknown, and the reason names it, unless it is the main account, whose reason stands alone; a window an account
/// read does not give is unknown. An account not in use is left out, and the note says so.
fn aggregate(provider: &str, accounts: Vec<Account>) -> ProviderUsage {
    let used: Vec<&Account> = accounts
        .iter()
        .filter(|account| account.status != AccountStatus::NotInUse)
        .collect();
    let failed: Vec<&Account> = used
        .iter()
        .copied()
        .filter(|account| account.status == AccountStatus::Unknown)
        .collect();
    let read: Vec<&Account> = used
        .iter()
        .copied()
        .filter(|account| account.status == AccountStatus::Ok)
        .collect();
    let main = Accounts::main_origin(&accounts);
    let mut windows = Vec::new();
    let (mut worst, mut worst_7d) = (None, None);
    for (name, _) in WINDOWS {
        if !failed.is_empty() {
            let reasons: Vec<String> = failed
                .iter()
                .map(|account| {
                    let reason = account.reason.as_deref().unwrap_or_default();
                    if account.id.is_from(main) {
                        reason.to_owned()
                    } else {
                        format!("{}: {reason}", account_name(&account.id))
                    }
                })
                .collect();
            windows.push((name.to_owned(), Window::unknown(reasons.join("; "))));
            continue;
        }
        let missing: Vec<String> = read
            .iter()
            .filter(|account| !account.window(name).is_some_and(Window::is_ok))
            .map(|account| {
                let reason = account
                    .window(name)
                    .and_then(Window::reason)
                    .unwrap_or(WINDOW_NOT_READ);
                format!("{}: {reason}", account_name(&account.id))
            })
            .collect();
        if !missing.is_empty() || read.is_empty() {
            let reason = if missing.is_empty() {
                NO_ACCOUNT_READ.to_owned()
            } else {
                missing.join("; ")
            };
            windows.push((name.to_owned(), Window::unknown(reason)));
            continue;
        }
        let mut best: Option<(&Account, &Window)> = None;
        for account in &read {
            let Some(window) = account.window(name) else {
                continue;
            };
            if best.is_none_or(|(_, best)| window.used_pct() > best.used_pct()) {
                best = Some((account, window));
            }
        }
        if let Some((account, window)) = best {
            windows.push((name.to_owned(), window.clone()));
            let slot = if name == "5h" {
                &mut worst
            } else {
                &mut worst_7d
            };
            *slot = Some(account.id.clone());
        }
    }
    let plan = worst
        .as_ref()
        .or(worst_7d.as_ref())
        .and_then(|worst: &AccountId| worst.plan.clone())
        .or_else(|| used.iter().find_map(|account| account.id.plan.clone()));
    let mut reasons: Vec<&str> = Vec::new();
    for reason in windows.iter().filter_map(|(_, window)| window.reason()) {
        if !reason.is_empty() && !reasons.contains(&reason) {
            reasons.push(reason);
        }
    }
    let reason = (!reasons.is_empty()).then(|| reasons.join("; "));
    let left_out: Vec<String> = accounts
        .iter()
        .filter(|account| account.status == AccountStatus::NotInUse)
        .map(|account| {
            format!(
                "{} {NOT_IN_USE}, left out of the worst",
                account_name(&account.id)
            )
        })
        .collect();
    let mut usage = ProviderUsage::new(provider, plan, windows, None, reason);
    usage.accounts = Some(Accounts {
        accounts,
        worst,
        worst_7d,
        note: (!left_out.is_empty()).then(|| left_out.join("; ")),
    });
    usage
}

/// The prototype's `_leggi_json`: read only, and the reason when it fails. No reason names the path.
fn read_json(path: Option<PathBuf>, name: &str) -> Result<Map<String, Value>, String> {
    let not_found = || format!("{name}'s credentials were not found");
    let path = path.ok_or_else(not_found)?;
    let bytes = match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Err(not_found()),
        Err(_) => return Err(format!("{name}'s credentials cannot be read")),
    };
    match serde_json::from_slice::<Value>(&bytes) {
        Ok(Value::Object(doc)) => Ok(doc),
        Ok(_) => Err(format!("{name}'s credentials are in an unexpected format")),
        Err(_) => Err(format!("{name}'s credentials cannot be read")),
    }
}

fn json_object(body: &[u8]) -> Option<Map<String, Value>> {
    match serde_json::from_slice::<Value>(body) {
        Ok(Value::Object(doc)) => Some(doc),
        _ => None,
    }
}

/// An answer that is not an object: valid JSON of another shape, or no JSON at all.
fn answer_reason(body: &[u8]) -> &'static str {
    if serde_json::from_slice::<Value>(body).is_ok() {
        "answer in an unexpected format"
    } else {
        "invalid answer"
    }
}

fn refused_reason(code: u16) -> String {
    format!("token refused (HTTP {code}): expired or invalid, the probe does not renew it")
}

/// The prototype's `_get_json`, on the reasons.
fn transport_reason(error: TransportError) -> String {
    match error {
        TransportError::Status(code @ (401 | 403)) => refused_reason(code),
        TransportError::Status(429) => {
            "too many requests (HTTP 429): the endpoint limits the rate, try again later".to_owned()
        }
        TransportError::Status(code) => format!("HTTP error {code}"),
        TransportError::Timeout => "timeout".to_owned(),
        TransportError::Unreachable => "network unreachable".to_owned(),
        TransportError::Invalid => "invalid answer".to_owned(),
    }
}

/// A field that is a non-empty string.
fn text(doc: &Map<String, Value>, key: &str) -> Option<String> {
    doc.get(key)
        .and_then(Value::as_str)
        .filter(|text| !text.is_empty())
        .map(str::to_owned)
}

/// A number, not a boolean: Python's `isinstance(x, (int, float))` on JSON.
fn number(value: &Value) -> Option<f64> {
    value.as_f64()
}

/// Python's `float(x)` on a JSON value: a number, a numeric string, or a boolean.
fn python_float(value: &Value) -> Option<f64> {
    match value {
        Value::Number(number) => number.as_f64(),
        Value::String(text) => text.trim().replace('_', "").parse().ok(),
        Value::Bool(flag) => Some(f64::from(u8::from(*flag))),
        _ => None,
    }
}

/// Python's `str(x)` on a JSON value, for the few the probes turn into text.
fn python_str(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Bool(true) => "True".to_owned(),
        Value::Bool(false) => "False".to_owned(),
        Value::Null => "None".to_owned(),
        other => other.to_string(),
    }
}

/// Python's truth of a JSON value.
fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(flag) => *flag,
        Value::Number(number) => number.as_f64().is_some_and(|number| number != 0.0),
        Value::String(text) => !text.is_empty(),
        Value::Array(items) => !items.is_empty(),
        Value::Object(fields) => !fields.is_empty(),
    }
}

/// `max(0, int((at - now).total_seconds()))`.
fn whole_seconds(now: WallTime, at: WallTime) -> i64 {
    (now.seconds_until(at).trunc() as i64).max(0)
}

/// The `exp` of a JWT's payload, which is decoded and never verified: the prototype's `_exp_jwt`.
fn jwt_expiry(jwt: &str) -> Option<WallTime> {
    let payload = jwt.split('.').nth(1)?;
    let claims: Value = serde_json::from_slice(&base64_lenient(payload)).ok()?;
    let exp = claims.as_object()?.get("exp").and_then(number)?;
    WallTime::from_unix_secs_f64(exp)
}

/// Base64 in either alphabet, as Python's `urlsafe_b64decode` without validation reads it: what is
/// outside the alphabet is skipped, and so is a missing padding.
fn base64_lenient(text: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len() * 3 / 4);
    let (mut bits, mut count) = (0_u32, 0_u32);
    for byte in text.bytes() {
        let value = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'-' | b'+' => 62,
            b'_' | b'/' => 63,
            _ => continue,
        };
        bits = (bits << 6) | u32::from(value);
        count += 6;
        if count >= 8 {
            count -= 8;
            out.push((bits >> count) as u8);
            bits &= (1 << count) - 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_jwt_gives_its_expiry_and_nothing_else() {
        // {"exp":1794407822,"sub":"x"} in base64url, without padding.
        let jwt = "eyJhbGciOiJub25lIn0.eyJleHAiOjE3OTQ0MDc4MjIsInN1YiI6IngifQ.signature";
        assert_eq!(
            jwt_expiry(jwt).map(WallTime::unix_micros),
            Some(1_794_407_822_000_000)
        );
        assert_eq!(jwt_expiry("no-dots"), None);
        assert_eq!(
            jwt_expiry("a.eyJleHAiOnRydWV9.c"),
            None,
            "a boolean exp is no expiry"
        );
        assert_eq!(base64_lenient("aGk"), b"hi");
        assert_eq!(base64_lenient("a G\nk="), b"hi");
    }

    #[test]
    fn python_values_read_as_python_reads_them() {
        assert_eq!(python_float(&Value::from(" 14.5 ")), Some(14.5));
        assert_eq!(python_float(&Value::from(true)), Some(1.0));
        assert_eq!(python_float(&serde_json::json!([1])), None);
        assert_eq!(python_str(&Value::from(42)), "42");
        assert!(!truthy(&Value::from("")) && truthy(&Value::from(1)));
        assert_eq!(
            format!("{:?}", Bearer("secret".to_owned())),
            "Bearer(<hidden>)"
        );
    }
}
