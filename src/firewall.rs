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
    let label = match id {
        1 => "Rocket League".to_owned(),
        2 => "Overwatch 2".to_owned(),
        _ => format!("Game {id}"),
    };
    BSTR::from(format!("RouteZero | {label} | {}", ["Inbound", "Outbound"][i]).as_str())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    pub id: u64,
    pub exe: String,
    pub targets: BTreeSet<String>,
    pub tcp: bool,
}
impl Plan {
    pub fn from_game(game: &Game) -> Self {
        Self {
            id: game.id,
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
    pub fn count(&self) -> usize {
        self.pair.iter().flatten().count()
    }
    pub fn matches(&self, p: &Plan) -> bool {
        if p.targets.is_empty() {
            self.count() == 0
        } else {
            self.pair.iter().all(|r| {
                r.as_ref().is_some_and(|r| {
                    r.tcp == p.tcp && r.targets == p.targets && r.exe.eq_ignore_ascii_case(&p.exe)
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

impl Store {
    fn open() -> Result<Self> {
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED)
                .ok()
                .map_err(message)?;
            let apartment = Apartment;
            let policy: INetFwPolicy2 =
                CoCreateInstance(&NetFwPolicy2, None, CLSCTX_INPROC_SERVER).map_err(message)?;
            let rules = policy.Rules().map_err(message)?;
            Ok(Self {
                policy,
                rules,
                _com: apartment,
            })
        }
    }
    fn get(&self, id: u64, i: usize) -> Result<Option<INetFwRule>> {
        unsafe {
            match self.rules.Item(&name(id, i)) {
                Ok(rule) if rule.Grouping().map_err(message)? == GROUP => Ok(Some(rule)),
                Ok(_) => Err("Rule name conflict. Check Windows Firewall.".into()),
                Err(e) if e.code() == ERROR_FILE_NOT_FOUND.to_hresult() => Ok(None),
                Err(e) => Err(message(e)),
            }
        }
    }
    fn read(&self, id: u64) -> Result<Snapshot> {
        unsafe {
            let mut state = Snapshot::default();
            let active = self.policy.CurrentProfileTypes().map_err(message)?;
            state.enabled = active != 0;
            for p in [
                NET_FW_PROFILE2_DOMAIN,
                NET_FW_PROFILE2_PRIVATE,
                NET_FW_PROFILE2_PUBLIC,
            ] {
                if active & p.0 != 0
                    && !self
                        .policy
                        .get_FirewallEnabled(p)
                        .map_err(message)?
                        .as_bool()
                {
                    state.enabled = false;
                }
            }
            for (i, dir) in DIRECTIONS.iter().enumerate() {
                if let Some(rule) = self.get(id, i)? {
                    let raw = rule.RemoteAddresses().map_err(message)?.to_string();
                    let exe = rule.ApplicationName().map_err(message)?.to_string();
                    let protocol = rule.Protocol().map_err(message)?;
                    let valid = rule.Enabled().map_err(message)?.as_bool()
                        && rule.Direction().map_err(message)? == *dir
                        && rule.Action().map_err(message)? == NET_FW_ACTION_BLOCK
                        && matches!(protocol, 6 | 17)
                        && rule.Profiles().map_err(message)? & 7 == 7;
                    let targets = raw
                        .split(',')
                        .map(|s| network(s.trim(), true))
                        .collect::<Result<BTreeSet<_>>>()
                        .unwrap_or_default();
                    state.pair[i] = Some(Plan {
                        id,
                        exe,
                        tcp: protocol == 6,
                        targets: if valid { targets } else { BTreeSet::new() },
                    });
                }
            }
            Ok(state)
        }
    }
    fn apply(&self, plan: &Plan) -> Result<()> {
        let id = plan.id;
        let previous = [self.get(id, 0)?, self.get(id, 1)?];
        let next = if plan.targets.is_empty() {
            [None, None]
        } else {
            [
                Some(make_rule(plan, 0).map_err(message)?),
                Some(make_rule(plan, 1).map_err(message)?),
            ]
        };
        replace_pair(
            &previous,
            &next,
            |i, rule| unsafe {
                if self.get(id, i)?.is_some() {
                    self.rules.Remove(&name(id, i)).map_err(message)?;
                }
                if let Some(rule) = rule {
                    self.rules.Add(rule).map_err(message)?;
                }
                Ok(())
            },
            || {
                if self.read(id)?.matches(plan) {
                    Ok(())
                } else {
                    Err("Rule verification failed.".into())
                }
            },
        )
    }
}

// A failed second write or readback must restore both previous rules, including a partial pair.
fn replace_pair<T>(
    before: &[Option<T>; 2],
    after: &[Option<T>; 2],
    mut write: impl FnMut(usize, Option<&T>) -> Result<()>,
    verify: impl FnOnce() -> Result<()>,
) -> Result<()> {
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
            return Err("Rollback failed".into());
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
        rule.SetEnabled(VARIANT_TRUE)?;
        Ok(rule)
    }
}

pub fn inspect(id: u64) -> Result<Snapshot> {
    Store::open()?.read(id)
}

pub fn helper(args: &[String]) -> i32 {
    let [id, protocol, exe, addresses] = args else {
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
        exe: exe.clone(),
        tcp,
        targets,
    };
    if plan.validate().is_err() {
        return 2;
    }
    match Store::open().and_then(|store| store.apply(&plan)) {
        Ok(()) => 0,
        Err(e) if e == "Rollback failed" => 4,
        Err(_) => 3,
    }
}

pub fn elevate(plan: &Plan) -> Result<()> {
    plan.validate()?;
    let file = HSTRING::from(env::current_exe().map_err(|e| e.to_string())?.as_path());
    let args = if plan.targets.is_empty() {
        format!("--apply {} udp - -", plan.id)
    } else {
        format!(
            "--apply {} {} \"{}\" {}",
            plan.id,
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
            2 => Err("Invalid executable or addresses.".into()),
            4 => Err("Rollback incomplete. Check the RouteZero group in Windows Firewall.".into()),
            _ => Err(
                "Windows could not apply the rules. Check your firewall policy and permissions."
                    .into(),
            ),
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
                        Err("fault".into())
                    } else {
                        Ok(())
                    }
                },
                || Err("readback".into()),
            );
            assert!(result.is_err());
            assert_eq!(live, before);
        }
    }
    #[test]
    fn partial_rule_is_not_success() {
        let p = Plan {
            id: 1,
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
    fn detached_rules() {
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().unwrap();
            let _com = Apartment;
            let p = Plan {
                id: 1,
                tcp: false,
                exe: env::current_exe().unwrap().display().to_string(),
                targets: BTreeSet::from(["192.0.2.1".into(), "203.0.113.0/24".into()]),
            };
            p.validate().unwrap();
            for (i, dir) in DIRECTIONS.iter().enumerate() {
                let r = make_rule(&p, i).unwrap();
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
