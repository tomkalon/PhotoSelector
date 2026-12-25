//! Wi-Fi: przejście do sieci aparatu i powrót do poprzedniej. Nie zapisuje w Windows żadnej sieci ani hasła.
use crate::session::{Dial, Link};
use crate::{Fault, Network, Result};
use std::io;
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::sleep;
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::HANDLE;
use windows_sys::Win32::NetworkManagement::IpHelper::{ConvertInterfaceGuidToLuid, FreeMibTable, GetUnicastIpAddressTable, MIB_UNICASTIPADDRESS_TABLE};
use windows_sys::Win32::NetworkManagement::Ndis::NET_LUID_LH;
use windows_sys::Win32::NetworkManagement::WiFi::*;
use windows_sys::Win32::Networking::WinSock::{AF_INET, IpDadStatePreferred};
use windows_sys::core::GUID;

const CAMERA: Ipv4Addr = Ipv4Addr::new(192, 168, 0, 1);
const PORT: u16 = 55740;
const NOT_CONNECTED: u32 = 5023;
const DENIED: u32 = 5;

/// Obecne połączenie Wi-Fi.
struct Current {
    ssid: Vec<u8>,
    profile: Vec<u16>,
    temporary: bool,
}

pub struct Wifi {
    /// Uchwyt trzymany jako liczba, bo wskaźnika nie wolno przekazać do innego wątku.
    handle: isize,
    guid: GUID,
    net: Network,
    /// Sieć, do której wrócimy na końcu.
    before: Option<Vec<u16>>,
    /// Adres, z którego otwarto ostatnie połączenie.
    used: Mutex<Option<Ipv4Addr>>,
    stop: Arc<AtomicBool>,
}

fn call(what: &str, code: u32) -> Result<()> {
    match code {
        0 => Ok(()),
        DENIED => Err(Fault::Needs("Windows nie pozwala sprawdzić sieci Wi-Fi. Włącz w ustawieniach Windows: Prywatność i zabezpieczenia, Lokalizacja, dostęp dla aplikacji klasycznych.".into())),
        n => Err(Fault::Needs(format!("Windows nie wykonał operacji Wi-Fi ({what}, kod {n})."))),
    }
}

/// Tymczasowy opis sieci dla Windows. Nazwa szesnastkowo, żeby nie zależała od znaków specjalnych.
fn profile(net: &Network) -> Result<Vec<u16>> {
    if net.ssid.is_empty() || net.ssid.len() > 32 || !(8..=63).contains(&net.password.len()) || !net.password.bytes().all(|b| (b' '..=b'~').contains(&b)) {
        return Err(Fault::Odd("dane sieci aparatu".into()));
    }
    let hex: String = net.ssid.bytes().map(|b| format!("{b:02X}")).collect();
    let password = net.password.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    Ok(format!("<WLANProfile xmlns=\"http://www.microsoft.com/networking/WLAN/profile/v1\"><name>PhotoSelector</name><SSIDConfig><SSID><hex>{hex}</hex></SSID><nonBroadcast>true</nonBroadcast></SSIDConfig>\
<connectionType>ESS</connectionType><connectionMode>manual</connectionMode><MSM><security><authEncryption><authentication>WPA2PSK</authentication><encryption>AES</encryption><useOneX>false</useOneX></authEncryption>\
<sharedKey><keyType>passPhrase</keyType><protected>false</protected><keyMaterial>{password}</keyMaterial></sharedKey></security></MSM></WLANProfile>").encode_utf16().chain([0]).collect())
}

fn current(handle: isize, guid: &GUID) -> Result<Option<Current>> {
    let (mut size, mut data) = (0u32, null_mut());
    // SAFETY: poprawny uchwyt, a wynik zwalniamy tą samą biblioteką po skopiowaniu.
    unsafe {
        let r = WlanQueryInterface(handle as HANDLE, guid, wlan_intf_opcode_current_connection, null(), &mut size, &mut data, null_mut());
        if r == NOT_CONNECTED {
            return Ok(None);
        }
        call("połączenie", r)?;
        let c = &*(data as *const WLAN_CONNECTION_ATTRIBUTES);
        let id = &c.wlanAssociationAttributes.dot11Ssid;
        let out = (c.isState == wlan_interface_state_connected).then(|| Current {
            ssid: id.ucSSID[..(id.uSSIDLength as usize).min(32)].to_vec(),
            profile: c.strProfileName.iter().copied().take_while(|c| *c != 0).chain([0]).collect(),
            temporary: c.wlanConnectionMode == wlan_connection_mode_temporary_profile,
        });
        WlanFreeMemory(data);
        Ok(out)
    }
}

/// Adres IPv4 karty Wi-Fi w sieci aparatu, dopiero gdy Windows skończył go sprawdzać.
fn address(guid: &GUID) -> Option<Ipv4Addr> {
    // SAFETY: tabela pochodzi z Windows i ma tyle wierszy, ile podaje. Zwalniamy ją raz.
    unsafe {
        let mut luid: NET_LUID_LH = std::mem::zeroed();
        let mut table: *mut MIB_UNICASTIPADDRESS_TABLE = null_mut();
        if ConvertInterfaceGuidToLuid(guid, &mut luid) != 0 || GetUnicastIpAddressTable(AF_INET, &mut table) != 0 {
            return None;
        }
        let rows = std::slice::from_raw_parts(
            (&raw const (*table).Table).cast::<windows_sys::Win32::NetworkManagement::IpHelper::MIB_UNICASTIPADDRESS_ROW>(),
            (*table).NumEntries as usize,
        );
        let found = rows
            .iter()
            .filter(|r| r.InterfaceLuid.Value == luid.Value && r.DadState == IpDadStatePreferred)
            .map(|r| Ipv4Addr::from(u32::from_be(r.Address.Ipv4.sin_addr.S_un.S_addr)))
            .find(|a| a.octets()[..3] == CAMERA.octets()[..3] && *a != CAMERA);
        FreeMibTable(table.cast());
        found
    }
}

impl Wifi {
    /// Przygotowuje kartę Wi-Fi i zapamiętuje obecną sieć. Niczego jeszcze nie przełącza.
    pub fn new(net: Network, stop: Arc<AtomicBool>) -> Result<Self> {
        let (mut version, mut handle, mut list) = (0u32, null_mut(), null_mut());
        // SAFETY: wskaźniki wyników są poprawne, a listę zwalniamy po odczycie.
        let guid = unsafe {
            call("otwarcie", WlanOpenHandle(2, null(), &mut version, &mut handle))?;
            call("karty", WlanEnumInterfaces(handle, null(), &mut list)).inspect_err(|_| {
                WlanCloseHandle(handle, null());
            })?;
            let guid = ((*list).dwNumberOfItems > 0).then(|| (*list).InterfaceInfo[0].InterfaceGuid);
            WlanFreeMemory(list.cast());
            guid
        };
        let mut w = Self { handle: handle as isize, guid: guid.unwrap_or(GUID::from_u128(0)), net, before: None, used: Mutex::new(None), stop };
        if guid.is_none() {
            return Err(Fault::Needs("Włącz Wi-Fi w Windows.".into()));
        }
        w.before = w.current()?.filter(|c| !c.temporary && c.ssid != w.net.ssid.as_bytes()).map(|c| c.profile);
        Ok(w)
    }
    /// Przy drugiej próbie komputer może nie być jeszcze w swojej sieci. Bierzemy ją wtedy z pierwszej.
    pub fn or_before(mut self, old: Option<&Self>) -> Self {
        if self.before.is_none() {
            self.before = old.and_then(|o| o.before.clone());
        }
        self
    }
    fn current(&self) -> Result<Option<Current>> {
        current(self.handle, &self.guid)
    }
    /// Czy przed przełączeniem było połączenie, do którego można wrócić.
    pub fn can_return(&self) -> bool {
        self.before.is_some()
    }
    fn here(&self) -> Result<bool> {
        Ok(self.current()?.is_some_and(|c| c.ssid == self.net.ssid.as_bytes()))
    }
    fn go(&self, mode: WLAN_CONNECTION_MODE, text: &[u16], hidden: u32) -> Result<()> {
        let p = WLAN_CONNECTION_PARAMETERS {
            wlanConnectionMode: mode,
            strProfile: text.as_ptr(),
            pDot11Ssid: null_mut(),
            pDesiredBssidList: null_mut(),
            dot11BssType: dot11_BSS_type_infrastructure,
            dwFlags: hidden,
        };
        // SAFETY: `text` kończy się zerem i żyje do końca wywołania.
        call("łączenie", unsafe { WlanConnect(self.handle as HANDLE, &self.guid, &p, null()) })
    }
    /// Łączy z siecią aparatu i otwiera do niego połączenie TCP.
    fn reach(&self) -> Result<TcpStream> {
        let start = Instant::now();
        let mut asked: Option<Instant> = None;
        let mut steady: Option<(Ipv4Addr, Instant)> = None;
        let mut last = "nie widać sieci aparatu".to_string();
        // kto raz był w sieci aparatu, wraca do niej w kilka sekund albo wcale
        let back = self.used.lock().unwrap_or_else(|e| e.into_inner()).is_some();
        while start.elapsed().as_secs() < if back { 10 } else { 45 } {
            if self.stop.load(Ordering::SeqCst) {
                return Err(Fault::Stopped);
            }
            if !self.here()? {
                // sieć aparatu potrafi pojawić się dopiero po chwili
                if asked.is_none_or(|t| t.elapsed().as_secs() >= 12) {
                    let mut text = profile(&self.net)?;
                    let r = self.go(wlan_connection_mode_temporary_profile, &text, WLAN_CONNECTION_HIDDEN_NETWORK);
                    text.fill(0);
                    std::hint::black_box(&text);
                    r?;
                    asked = Some(Instant::now());
                }
            } else if let Some(own) = address(&self.guid) {
                // zaraz po połączeniu Windows potrafi jeszcze zmienić adres, a to zrywa rozmowę
                let since = match steady {
                    Some((a, t)) if a == own => t,
                    _ => steady.insert((own, Instant::now())).1,
                };
                if since.elapsed().as_millis() >= 1500 {
                    match self.tcp(own) {
                        Ok(c) => {
                            *self.used.lock().unwrap_or_else(|e| e.into_inner()) = Some(own);
                            return Ok(c);
                        }
                        Err(e) => last = e.to_string(),
                    }
                }
            } else {
                last = "aparat nie nadał adresu".into();
            }
            sleep(Duration::from_millis(300));
        }
        Err(if back { Fault::Gone } else { Fault::Lost(format!("Wi-Fi aparatu: {last}")) })
    }
    /// Stan sieci do raportu, bez nazw i adresów.
    pub fn state(&self) -> String {
        let (here, now, used) = (self.here(), address(&self.guid), *self.used.lock().unwrap_or_else(|e| e.into_inner()));
        format!(
            "w sieci aparatu: {}, adres: {}",
            match here {
                Ok(true) => "tak",
                Ok(false) => "nie",
                Err(_) => "nie wiadomo",
            },
            match (now, used) {
                (None, _) => "brak",
                (Some(a), Some(b)) if a != b => "inny niż przy połączeniu",
                _ => "bez zmian",
            }
        )
    }
    /// Z adresu karty Wi-Fi, żeby połączenie nie poszło inną siecią.
    fn tcp(&self, own: Ipv4Addr) -> io::Result<TcpStream> {
        let s = socket2::Socket::new(socket2::Domain::IPV4, socket2::Type::STREAM, None)?;
        s.bind(&SocketAddr::from((own, 0)).into())?;
        s.connect_timeout(&SocketAddr::from((CAMERA, PORT)).into(), Duration::from_secs(5))?;
        s.set_tcp_nodelay(true)?;
        s.set_read_timeout(Some(Duration::from_secs(12)))?;
        s.set_write_timeout(Some(Duration::from_secs(12)))?;
        Ok(s.into())
    }
    pub fn dial(self: &Arc<Self>) -> Dial {
        let w = self.clone();
        Box::new(move || {
            w.reach()
                .map(|c| Box::new(c) as Box<dyn Link>)
                .map_err(|e| if e == Fault::Gone { io::ErrorKind::NotConnected.into() } else { io::Error::other(e.to_string()) })
        })
    }
    /// Wraca do poprzedniej sieci. Zwraca, czy już działa. Cudzego połączenia nie rusza.
    pub fn back(&self, secs: u64) -> bool {
        match self.current() {
            // SAFETY: poprawny uchwyt i karta.
            Ok(Some(c)) if c.ssid == self.net.ssid.as_bytes() => {
                unsafe { WlanDisconnect(self.handle as HANDLE, &self.guid, null()) };
            }
            Ok(Some(_)) => return true,
            // aparat mógł już sam wyłączyć swoje Wi-Fi, a Windows nie zawsze wraca wtedy do poprzedniej sieci
            _ => {}
        }
        let Some(before) = &self.before else { return false };
        let start = Instant::now();
        let mut asked: Option<Instant> = None;
        while start.elapsed().as_secs() < secs {
            if self.current().ok().flatten().is_some_and(|c| c.profile == *before) {
                return true;
            }
            if asked.is_none_or(|t| t.elapsed().as_secs() >= 8) {
                let _ = self.go(wlan_connection_mode_profile, before, 0);
                asked = Some(Instant::now());
            }
            sleep(Duration::from_millis(300));
        }
        false
    }
}

impl Drop for Wifi {
    fn drop(&mut self) {
        self.back(3);
        // SAFETY: uchwyt zamykamy raz.
        unsafe { WlanCloseHandle(self.handle as HANDLE, null()) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_escapes_and_checks() {
        let net = |s: &str, p: &str| Network { ssid: s.into(), password: p.into() };
        let x = String::from_utf16(&profile(&net("AB", "a<b&c>12")).unwrap()).unwrap();
        assert!(x.contains("<hex>4142</hex>") && x.contains("<keyMaterial>a&lt;b&amp;c&gt;12</keyMaterial>") && x.ends_with("</WLANProfile>\0"));
        assert!(profile(&net("", "12345678")).is_err() && profile(&net("A", "1234567")).is_err() && profile(&net("A", "12345678\n")).is_err());
    }
}
