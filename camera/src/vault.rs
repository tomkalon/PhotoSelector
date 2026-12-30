//! Hasło do Wi-Fi aparatu, zapisane szyfrowaniem Windows (DPAPI). Plik odczyta tylko to samo konto na tym samym komputerze.
use crate::{Fault, Network, Result};
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};
use windows_sys::Win32::Foundation::LocalFree;
use windows_sys::Win32::Security::Cryptography::{CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData};

/// Dodatek do klucza, żeby plik nie pasował do danych innych programów.
const OWN: &[u8] = b"PhotoSelector, Wi-Fi aparatu";

pub struct Vault {
    file: PathBuf,
    state: Mutex<State>,
}
#[derive(Default)]
struct State {
    net: Option<Network>,
    /// Z tym hasłem ostatnio się nie udało, więc pytamy o nie jeszcze raz.
    doubt: bool,
}

/// Szyfruje albo odszyfrowuje. Tekst jawny wymazuje po użyciu ten, kto go podał.
fn run(data: &[u8], hide: bool) -> Option<Vec<u8>> {
    let blob = |b: &[u8]| CRYPT_INTEGER_BLOB { cbData: b.len() as u32, pbData: b.as_ptr().cast_mut() };
    let (from, own) = (blob(data), blob(OWN));
    let mut to = CRYPT_INTEGER_BLOB { cbData: 0, pbData: std::ptr::null_mut() };
    // SAFETY: bufory wejściowe żyją przez całe wywołanie i Windows ich nie zmienia, a wynik zwalniamy raz, po skopiowaniu.
    unsafe {
        let ok = if hide {
            CryptProtectData(&from, std::ptr::null(), &own, std::ptr::null(), std::ptr::null(), CRYPTPROTECT_UI_FORBIDDEN, &mut to)
        } else {
            CryptUnprotectData(&from, std::ptr::null_mut(), &own, std::ptr::null(), std::ptr::null(), CRYPTPROTECT_UI_FORBIDDEN, &mut to)
        };
        if ok == 0 || to.pbData.is_null() {
            return None;
        }
        let raw = std::slice::from_raw_parts_mut(to.pbData, to.cbData as usize);
        let out = raw.to_vec();
        wipe(raw);
        LocalFree(to.pbData.cast());
        Some(out)
    }
}
fn wipe(b: &mut [u8]) {
    b.fill(0);
    std::hint::black_box(b);
}
fn read(b: &[u8]) -> Option<Network> {
    let (ssid, password) = b.split_at_checked(1 + usize::from(*b.first()?))?;
    let text = |b: &[u8]| std::str::from_utf8(b).ok().map(str::to_string);
    Some(Network { ssid: text(&ssid[1..])?, password: text(password)? })
}

impl Vault {
    /// Plik z innego konta albo komputera jest nieczytelny i liczy się tak, jakby go nie było.
    pub fn new(file: PathBuf) -> Self {
        let net = std::fs::read(&file).ok().and_then(|b| run(&b, false)).and_then(|mut b| {
            let net = read(&b);
            wipe(&mut b);
            net
        });
        Self { file, state: Mutex::new(State { net, doubt: false }) }
    }
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
    pub fn saved(&self) -> bool {
        self.state().net.is_some()
    }
    /// Czy to sieć, którą już znamy.
    pub fn knows(&self, ssid: &str) -> bool {
        self.state().net.as_ref().is_some_and(|n| n.ssid == ssid)
    }
    /// Zapisana sieć. `None` także wtedy, gdy hasło ostatnio nie zadziałało.
    pub fn get(&self, ssid: &str) -> Option<Network> {
        let s = self.state();
        s.net.clone().filter(|n| !s.doubt && n.ssid == ssid)
    }
    /// Zapamiętuje sieć, z którą się udało. Nawet gdy plik się nie zapisze, działa do zamknięcia programu.
    pub fn keep(&self, net: Network) -> Result<()> {
        let mut s = self.state();
        let same = s.net.as_ref().is_some_and(|n| n.ssid == net.ssid && n.password == net.password);
        s.doubt = false;
        if same {
            return Ok(());
        }
        let mut plain = [&[u8::try_from(net.ssid.len()).unwrap_or(0)], net.ssid.as_bytes(), net.password.as_bytes()].concat();
        s.net = Some(net);
        let hidden = run(&plain, true);
        wipe(&mut plain);
        let hidden = hidden.ok_or(Fault::Disk("Windows nie zaszyfrował hasła".into()))?;
        std::fs::write(&self.file, hidden).map_err(|e| Fault::Disk(e.to_string()))
    }
    pub fn doubt(&self) {
        self.state().doubt = true;
    }
    pub fn forget(&self) -> std::io::Result<()> {
        *self.state() = State::default();
        match std::fs::remove_file(&self.file) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_password_is_kept_encrypted() {
        let file = std::env::temp_dir().join(format!("photoselector-sejf-{}.bin", std::process::id()));
        let _ = std::fs::remove_file(&file);
        let net = |password: &str| Network { ssid: "Z5_2_ąę".into(), password: password.into() };
        let v = Vault::new(file.clone());
        assert!(!v.saved() && v.get("Z5_2_ąę").is_none());
        v.keep(net("tajnehaslo")).unwrap();
        let raw = std::fs::read(&file).unwrap();
        assert!(!raw.windows(5).any(|w| w == b"tajne" || w == b"Z5_2_"));

        // po ponownym uruchomieniu, tylko dla tej samej sieci
        let v = Vault::new(file.clone());
        assert_eq!(v.get("Z5_2_ąę").unwrap().password, "tajnehaslo");
        assert!(v.get("Dom").is_none() && v.knows("Z5_2_ąę") && !v.knows("Dom"));
        // nieudane połączenie nie kasuje hasła, tylko każe zapytać
        v.doubt();
        assert!(v.get("Z5_2_ąę").is_none() && v.saved() && file.exists());
        v.keep(net("nowehaslo")).unwrap();
        assert_eq!(Vault::new(file.clone()).get("Z5_2_ąę").unwrap().password, "nowehaslo");

        v.forget().unwrap();
        v.forget().unwrap();
        assert!(!v.saved() && !file.exists());
        for bad in [&b""[..], b"x", &raw[..raw.len() - 1]] {
            std::fs::write(&file, bad).unwrap();
            assert!(!Vault::new(file.clone()).saved());
        }
        std::fs::remove_file(&file).unwrap();
        assert!(read(&[]).is_none() && read(&[9, 1]).is_none() && read(&[1, 0xff]).is_none());
    }
}
