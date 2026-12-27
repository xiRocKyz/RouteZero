use crate::model::{Game, network, valid_exe};
use std::{collections::BTreeSet, env, mem::size_of};
use windows::{
    Win32::{
        Foundation::*,
        NetworkManagement::WindowsFirewall::*,
        System::{Com::*, Threading::*},
        UI::{Controls::Dialogs::*, Shell::*},
    },
    core::{BSTR, HSTRING, PWSTR, w},
};

const GROUP: &str = "RouteZero";
const DIRECTIONS: [NET_FW_RULE_DIRECTION; 2] = [NET_FW_RULE_DIR_IN, NET_FW_RULE_DIR_OUT];
type Result<T> = std::result::Result<T, String>;

fn name(id: u64, i: usize) -> BSTR {
    // Windows rejects pipes in persisted rule names even if SetName succeeded.
    let label = crate::model::title(id)
        .map(String::from)
        .unwrap_or_else(|| format!("Game {id}"));
    BSTR::from(format!("RouteZero - {label} - {}", ["Inbound", "Outbound"][i]).as_str())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    pub id: u64,
    pub exe: String,
    pub targets: BTreeSet<String>,
    pub tcp: bool,
    pub active: bool,
}
impl Plan {
    pub fn from_game(game: &Game) -> Self {
        Self {
            id: game.id,
            active: true,
            tcp: game.tcp,
            exe: game.exe.clone(),
            targets: game.addresses(),
        }
    }
    pub fn validate(&self) -> Result<()> {
        if self.targets.is_empty() {
            return Ok(());
        }
        if !valid_exe(&self.exe) {
            return Err("Choose a local game executable first.".into());
        }
        if self.targets.len() > 256 || self.csv().len() + self.exe.len() > 12000 {
            return Err("Selection too large. Use fewer addresses.".into());
        }
        for target in &self.targets {
            if network(target, false)? != *target {
                return Err("Invalid network format.".into());
            }
        }
        Ok(())
    }
    pub fn csv(&self) -> String {
        self.targets.iter().cloned().collect::<Vec<_>>().join(",")
    }
}

#[derive(Default, Clone)]
pub struct Snapshot {
    pub enabled: bool,
    pub pair: [Option<Plan>; 2],
}
impl Snapshot {
    // Only a complete, matching pair may be resumed without a new review.
    pub fn installed(&self) -> Option<&Plan> {
        self.pair[0]
            .as_ref()
            .filter(|p| !p.targets.is_empty() && self.matches(p))
    }
    pub fn count(&self) -> usize {
        self.pair.iter().flatten().count()
    }
    pub fn matches(&self, p: &Plan) -> bool {
        if p.targets.is_empty() {
            self.count() == 0
        } else {
            self.pair.iter().all(|r| {
                r.as_ref().is_some_and(|r| {
                    r.active == p.active
                        && r.tcp == p.tcp
                        && r.targets == p.targets
                        && r.exe.eq_ignore_ascii_case(&p.exe)
                })
            })
        }
    }
}

struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { CoUninitialize() }
    }
}

struct Store {
    policy: INetFwPolicy2,
    rules: INetFwRules,
    _com: Apartment,
}

fn message(e: windows::core::Error) -> String {
    e.to_string()
}

#[derive(Debug)]
enum Failure {
    Windows(windows::core::Error),
    Conflict,
    Verify,
    Rollback,
    Incomplete,
}
impl From<windows::core::Error> for Failure {
    fn from(err: windows::core::Error) -> Self {
        Self::Windows(err)
    }
}
type PolicyResult<T> = std::result::Result<T, Failure>;

impl Failure {
    fn exit(&self) -> i32 {
        match self {
            Self::Windows(e) => e.code().0,
            Self::Verify => 3,
            Self::Rollback => 4,
            Self::Conflict => 5,
            Self::Incomplete => 6,
        }
    }
}

fn describe(exit: u32) -> String {
    match exit {
        2 => "Invalid executable or addresses.".into(),
        3 => {
            "Firewall readback differed from the requested rules. The previous rules were restored."
                .into()
        }
        4 => "Rollback incomplete. Check the RouteZero group in Windows Firewall.".into(),
        5 => "An existing firewall rule with this name belongs to another group.".into(),
        6 => "The rule pair is missing or inconsistent. Review and reapply this game's selection."
            .into(),
        0x80070005 => {
            "Windows denied firewall access (0x80070005). Check administrator and device policies."
                .into()
        }
        n => format!(
            "Windows Firewall returned 0x{n:08X}. {}",
            windows::core::HRESULT(n as i32).message()
        ),
    }
}

impl Store {
    fn open() -> PolicyResult<Self> {
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
            let apartment = Apartment;
            let policy: INetFwPolicy2 =
                CoCreateInstance(&NetFwPolicy2, None, CLSCTX_INPROC_SERVER)?;
            let rules = policy.Rules()?;
            Ok(Self {
                policy,
                rules,
                _com: apartment,
            })
        }
    }
    fn get(&self, id: u64, i: usize) -> PolicyResult<Option<INetFwRule>> {
        unsafe {
            match self.rules.Item(&name(id, i)) {
                Ok(rule) if rule.Grouping()? == GROUP => Ok(Some(rule)),
                Ok(_) => Err(Failure::Conflict),
                Err(e) if e.code() == ERROR_FILE_NOT_FOUND.to_hresult() => Ok(None),
                Err(e) => Err(e.into()),
            }
        }
    }
    fn read(&self, id: u64) -> PolicyResult<Snapshot> {
        unsafe {
            let mut state = Snapshot::default();
            let active = self.policy.CurrentProfileTypes()?;
            state.enabled = active != 0;
            for p in [
                NET_FW_PROFILE2_DOMAIN,
                NET_FW_PROFILE2_PRIVATE,
                NET_FW_PROFILE2_PUBLIC,
            ] {
                if active & p.0 != 0 && !self.policy.get_FirewallEnabled(p)?.as_bool() {
                    state.enabled = false;
                }
            }
            for (i, dir) in DIRECTIONS.iter().enumerate() {
                if let Some(rule) = self.get(id, i)? {
                    let raw = rule.RemoteAddresses()?.to_string();
                    let exe = rule.ApplicationName()?.to_string();
                    let protocol = rule.Protocol()?;
                    let active = rule.Enabled()?.as_bool();
                    let valid = rule.Direction()? == *dir
                        && rule.Action()? == NET_FW_ACTION_BLOCK
                        && matches!(protocol, 6 | 17)
                        && rule.Profiles()? & 7 == 7;
                    let targets = raw
                        .split(',')
                        .map(|s| network(s.trim(), true))
                        .collect::<Result<BTreeSet<_>>>()
                        .unwrap_or_default();
                    state.pair[i] = Some(Plan {
                        id,
                        exe,
                        active,
                        tcp: protocol == 6,
                        targets: if valid { targets } else { BTreeSet::new() },
                    });
                }
            }
            Ok(state)
        }
    }
    fn toggle(&self, id: u64, active: bool) -> PolicyResult<()> {
        let snapshot = self.read(id)?;
        let mut plan = snapshot.installed().ok_or(Failure::Incomplete)?.clone();
        if plan.active == active {
            return Ok(());
        }
        let old = plan.active;
        plan.active = active;
        let rules = [
            self.get(id, 0)?.ok_or(Failure::Incomplete)?,
            self.get(id, 1)?.ok_or(Failure::Incomplete)?,
        ];
        replace_pair(
            &[Some(old); 2],
            &[Some(active); 2],
            |i, state| {
                let enabled = if state == Some(&true) {
                    VARIANT_TRUE
                } else {
                    VARIANT_FALSE
                };
                unsafe { rules[i].SetEnabled(enabled)? }
                Ok(())
            },
            || self.verify(&plan),
        )
    }
    fn verify(&self, plan: &Plan) -> PolicyResult<()> {
        if self.read(plan.id)?.matches(plan) {
            Ok(())
        } else {
            Err(Failure::Verify)
        }
    }
    fn apply(&self, plan: &Plan) -> PolicyResult<()> {
        let id = plan.id;
        let previous = [self.get(id, 0)?, self.get(id, 1)?];
        let next = if plan.targets.is_empty() {
            [None, None]
        } else {
            [Some(make_rule(plan, 0)?), Some(make_rule(plan, 1)?)]
        };
        replace_pair(
            &previous,
            &next,
            |i, rule| unsafe {
                if self.get(id, i)?.is_some() {
                    self.rules.Remove(&name(id, i))?;
                }
                if let Some(rule) = rule {
                    self.rules.Add(rule)?;
                }
                Ok(())
            },
            || self.verify(plan),
        )
    }
}

// A failed second write or readback must restore both previous rules, including a partial pair.
fn replace_pair<T>(
    before: &[Option<T>; 2],
    after: &[Option<T>; 2],
    mut write: impl FnMut(usize, Option<&T>) -> PolicyResult<()>,
    verify: impl FnOnce() -> PolicyResult<()>,
) -> PolicyResult<()> {
    let mut changed = 0;
    let result = (0..2)
        .try_for_each(|i| {
            changed = i + 1;
            write(i, after[i].as_ref())
        })
        .and_then(|_| verify());
    if result.is_err() {
        let mut failed = false;
        for i in (0..changed).rev() {
            failed |= write(i, before[i].as_ref()).is_err();
        }
        if failed {
            return Err(Failure::Rollback);
        }
    }
    result
}

fn make_rule(p: &Plan, i: usize) -> windows::core::Result<INetFwRule> {
    unsafe {
        let rule: INetFwRule = CoCreateInstance(&NetFwRule, None, CLSCTX_INPROC_SERVER)?;
        rule.SetName(&name(p.id, i))?;
        rule.SetGrouping(&BSTR::from(GROUP))?;
        rule.SetApplicationName(&BSTR::from(p.exe.as_str()))?;
        rule.SetProtocol(if p.tcp {
            NET_FW_IP_PROTOCOL_TCP.0
        } else {
            NET_FW_IP_PROTOCOL_UDP.0
        })?;
        rule.SetRemoteAddresses(&BSTR::from(p.csv().as_str()))?;
        rule.SetDirection(DIRECTIONS[i])?;
        rule.SetProfiles(NET_FW_PROFILE2_ALL.0)?;
        rule.SetAction(NET_FW_ACTION_BLOCK)?;
        rule.SetEnabled(if p.active {
            VARIANT_TRUE
        } else {
            VARIANT_FALSE
        })?;
        Ok(rule)
    }
}

pub fn inspect(id: u64) -> Result<Snapshot> {
    Store::open()
        .and_then(|s| s.read(id))
        .map_err(|e| describe(e.exit() as u32))
}

pub fn helper(args: &[String]) -> i32 {
    if let [id, action] = args {
        let Ok(id) = id.parse() else { return 2 };
        let active = match action.as_str() {
            "resume" => true,
            "pause" => false,
            _ => return 2,
        };
        return Store::open()
            .and_then(|s| s.toggle(id, active))
            .map_or_else(|e| e.exit(), |_| 0);
    }
    let [id, mode, protocol, exe, addresses] = args else {
        return 2;
    };
    let tcp = match protocol.as_str() {
        "tcp" => true,
        "udp" => false,
        _ => return 2,
    };
    let Ok(id) = id.parse::<u64>() else { return 2 };
    let targets = if addresses == "-" {
        BTreeSet::new()
    } else {
        addresses.split(',').map(String::from).collect()
    };
    let plan = Plan {
        id,
        active: match mode.as_str() {
            "active" => true,
            "paused" => false,
            _ => return 2,
        },
        exe: exe.clone(),
        tcp,
        targets,
    };
    if plan.validate().is_err() {
        return 2;
    }
    match Store::open().and_then(|store| store.apply(&plan)) {
        Ok(()) => 0,
        Err(e) => e.exit(),
    }
}

pub fn elevate(plan: &Plan, toggle: bool) -> Result<()> {
    if !toggle {
        plan.validate()?;
    }
    let file = HSTRING::from(env::current_exe().map_err(|e| e.to_string())?.as_path());
    let args = if toggle {
        format!(
            "--apply {} {}",
            plan.id,
            if plan.active { "resume" } else { "pause" }
        )
    } else if plan.targets.is_empty() {
        format!("--apply {} active udp - -", plan.id)
    } else {
        format!(
            "--apply {} {} {} \"{}\" {}",
            plan.id,
            if plan.active { "active" } else { "paused" },
            if plan.tcp { "tcp" } else { "udp" },
            plan.exe,
            plan.csv()
        )
    };
    let parameters = HSTRING::from(args);
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
        lpVerb: w!("runas"),
        lpFile: windows::core::PCWSTR(file.as_ptr()),
        lpParameters: windows::core::PCWSTR(parameters.as_ptr()),
        ..Default::default()
    };
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED)
            .ok()
            .map_err(message)?;
        let _com = Apartment;
        ShellExecuteExW(&mut info).map_err(message)?;
        let handle = info.hProcess;
        WaitForSingleObject(handle, INFINITE);
        let mut exit = 0;
        let result = GetExitCodeProcess(handle, &mut exit);
        let _ = CloseHandle(handle);
        result.map_err(message)?;
        match exit {
            0 => Ok(()),
            code => Err(describe(code)),
        }
    }
}

pub fn browse() -> Option<String> {
    let mut buf = [0u16; 32768];
    let mut request = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as u32,
        lpstrFilter: w!("Game executable\0*.exe\0\0"),
        lpstrFile: PWSTR(buf.as_mut_ptr()),
        nMaxFile: buf.len() as u32,
        Flags: OFN_FILEMUSTEXIST | OFN_NOCHANGEDIR | OFN_PATHMUSTEXIST,
        ..Default::default()
    };
    unsafe { GetOpenFileNameW(&mut request) }
        .as_bool()
        .then(|| {
            String::from_utf16_lossy(&buf[..buf.iter().position(|c| *c == 0).unwrap_or(buf.len())])
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    // Only run this exact test from an elevated test binary. No games are touched.
    #[cfg(feature = "live-firewall-test")]
    #[test]
    #[ignore = "creates temporary firewall rules for this test process only"]
    fn isolated_lifecycle() {
        let store = Store::open().unwrap();
        let id = u64::MAX - u64::from(std::process::id());
        assert_eq!(store.read(id).unwrap().count(), 0);
        let mut p = Plan {
            id,
            tcp: false,
            active: true,
            exe: env::current_exe().unwrap().display().to_string(),
            targets: BTreeSet::from(["192.0.2.1".into()]),
        };
        p.validate().unwrap();
        let lifecycle = (|| -> PolicyResult<()> {
            store.apply(&p)?;
            Store::open()?.verify(&p)?;
            for active in [false, true] {
                store.toggle(id, active)?;
                p.active = active;
                Store::open()?.verify(&p)?;
            }
            p.tcp = true;
            store.apply(&p)?;
            Store::open()?.verify(&p)
        })();
        p.targets.clear();
        // Clean up even if a COM operation or readback failed.
        let removed = store.apply(&p);
        if removed.is_err() {
            for i in 0..2 {
                if let Ok(Some(r)) = store.get(id, i)
                    && unsafe { r.ApplicationName() }
                        .is_ok_and(|s| s.to_string().eq_ignore_ascii_case(&p.exe))
                {
                    let _ = unsafe { store.rules.Remove(&name(id, i)) };
                }
            }
        }
        assert_eq!(Store::open().unwrap().read(id).unwrap().count(), 0);
        removed.unwrap();
        lifecycle.unwrap();
    }

    #[test]
    fn rollback() {
        for fault in 0..3 {
            let before = [Some(10), Some(20)];
            let mut live = before;
            let result = replace_pair(
                &before,
                &[Some(1), Some(2)],
                |i, val| {
                    live[i] = val.copied();
                    if i == fault && live[i] != before[i] {
                        Err(Failure::Incomplete)
                    } else {
                        Ok(())
                    }
                },
                || Err(Failure::Verify),
            );
            assert!(result.is_err());
            assert_eq!(live, before);
        }
    }
    #[test]
    fn partial_rule_is_not_success() {
        let p = Plan {
            id: 1,
            active: true,
            tcp: false,
            exe: "game.exe".into(),
            targets: BTreeSet::from(["192.0.2.1".into()]),
        };
        let mut s = Snapshot {
            enabled: true,
            pair: [Some(p.clone()), None],
        };
        assert!(!s.matches(&p));
        s.pair[1] = Some(p.clone());
        assert!(s.matches(&p));
    }
    #[test]
    fn catalog_fits_firewall_rules() {
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().unwrap();
        }
        let _com = Apartment;
        for &(id, _) in crate::model::GAMES {
            let mut game = Game {
                id,
                exe: env::current_exe().unwrap().display().to_string(),
                presets: crate::model::catalog(id),
                ..Game::default()
            };
            game.selected = game.presets.iter().map(|s| s.code.clone()).collect();
            for broad in [false, true] {
                game.broad = broad;
                let p = Plan::from_game(&game);
                p.validate().unwrap();
                let rule = make_rule(&p, 0).unwrap();
                assert!(!unsafe { rule.Name() }.unwrap().to_string().contains('|'));
                let raw = unsafe { rule.RemoteAddresses() }.unwrap().to_string();
                let actual = raw
                    .split(',')
                    .map(|s| network(s.trim(), true))
                    .collect::<Result<BTreeSet<_>>>()
                    .unwrap();
                assert_eq!(actual, p.targets);
            }
        }
    }
    #[test]
    fn native_errors_survive_helper_exit() {
        let code = Failure::Windows(windows::core::Error::from_hresult(E_INVALIDARG)).exit();
        assert!(describe(code as u32).contains("0x80070057"));
        assert_eq!(helper(&["1".into(), "invalid".into()]), 2);
    }
    #[test]
    fn detached_rules() {
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().unwrap();
            let _com = Apartment;
            let p = Plan {
                id: 1,
                active: true,
                tcp: false,
                exe: env::current_exe().unwrap().display().to_string(),
                targets: BTreeSet::from(["192.0.2.1".into(), "203.0.113.0/24".into()]),
            };
            p.validate().unwrap();
            for (i, dir) in DIRECTIONS.iter().enumerate() {
                let r = make_rule(&p, i).unwrap();
                assert!(!r.Name().unwrap().to_string().contains('|'));
                assert_eq!(r.Direction().unwrap(), *dir);
                assert_eq!(r.ApplicationName().unwrap().to_string(), p.exe);
                assert_eq!(r.Action().unwrap(), NET_FW_ACTION_BLOCK);
                assert_eq!(r.Protocol().unwrap(), 17);
                let mut tcp = p.clone();
                tcp.tcp = true;
                assert_eq!(make_rule(&tcp, i).unwrap().Protocol().unwrap(), 6);
                assert_eq!(
                    r.RemoteAddresses()
                        .unwrap()
                        .to_string()
                        .split(',')
                        .map(|s| network(s, true).unwrap())
                        .collect::<BTreeSet<_>>(),
                    p.targets
                );
            }
        }
    }
    #[test]
    #[ignore = "requires access to the Windows Firewall service; read-only"]
    fn read_policy() {
        println!("Rules: {}", inspect(1).unwrap().count());
    }
}
