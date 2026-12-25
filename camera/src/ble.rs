//! Bluetooth: szukanie aparatu i prośba, żeby włączył swoje Wi-Fi.
use crate::{CLIENT, Fault, Network, Result};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::sync::{Arc, Mutex};
use std::thread::sleep;
use std::time::{Duration, Instant};
use windows::Devices::Bluetooth::Advertisement::{BluetoothLEAdvertisementReceivedEventArgs, BluetoothLEAdvertisementWatcher, BluetoothLEScanningMode};
use windows::Devices::Bluetooth::GenericAttributeProfile::*;
use windows::Devices::Bluetooth::{BluetoothAddressType, BluetoothCacheMode, BluetoothConnectionStatus, BluetoothLEDevice};
use windows::Foundation::TypedEventHandler;
use windows::Storage::Streams::{DataReader, DataWriter, IBuffer};
use windows::core::{GUID, RuntimeType};
use windows_future::{AsyncStatus, IAsyncOperation};

const FUJI: u16 = 0x04d8;
/// Usługi, po których w reklamie poznajemy aparat Fujifilm.
const ADVERTS: [GUID; 4] = [PAIRING, GUID::from_u128(0xa9d2b304_e8d6_4902_8336_352b772d7597), OTHER, GUID::from_u128(0xaf854c2e_b214_458e_97e2_912c4ecf2cb8)];

const PAIRING: GUID = GUID::from_u128(0x123d8f06_62a1_4935_9322_833c531ee225);
const STATUS: GUID = GUID::from_u128(0xf557d96b_8284_4667_8793_b971c1deca2a);
const NAME: GUID = GUID::from_u128(0x85b9163e_62d1_49ff_a6f5_054b4630d4a1);
const FUNCTIONS: GUID = GUID::from_u128(0x6514eb81_4e8f_458d_aa2a_e691336cdfac);
const LAUNCH: GUID = GUID::from_u128(0x600655e6_3637_42f1_8fb2_44efc5c63b13);
const CONFIG: GUID = GUID::from_u128(0x4c0020fe_f3b6_40de_acc9_77d129067b14);
const WIFI_STATE: GUID = GUID::from_u128(0xa68e3f66_0fcc_4395_8d4c_aa980b5877fa);
const SETTINGS: GUID = GUID::from_u128(0x4e941240_d01d_46b9_a5ea_67636806830b);
const SSID: GUID = GUID::from_u128(0xbf6dc9cf_3606_4ec9_a4c8_d77576e93ea4);
const PASSWORD: GUID = GUID::from_u128(0xe809256a_915c_4967_92e8_53b7d4cad213);
const OTHER: GUID = GUID::from_u128(0x804daa8e_ffeb_4ab3_8e75_6edd7303208d);
/// Pozostałe powiadomienia, które włącza też aplikacja Fujifilm. Usługa, pole, czy wymaga potwierdzania.
const EVENTS: [(GUID, GUID, bool); 10] = [
    (CONFIG, GUID::from_u128(0xbd17ba04_b76b_4892_a545_b73ba1f74dae), true),
    (CONFIG, GUID::from_u128(0xf9150137_5d40_4801_a8dc_f7fc5b01da50), false),
    (CONFIG, GUID::from_u128(0xad06c7b7_f41a_46f4_a29a_712055319122), false),
    (CONFIG, GUID::from_u128(0xe6692c5c_b7cd_44f4_95fc_eda07ce32560), false),
    (OTHER, GUID::from_u128(0x7170fd5a_56d9_4c19_b043_7a7047d8e1a0), false),
    (SETTINGS, SSID, false),
    (SETTINGS, GUID::from_u128(0x75823784_fbb7_4b71_abae_cd9a34072e3c), false),
    (SETTINGS, GUID::from_u128(0xaab609c4_94dd_4d89_bc60_665d5090b828), false),
    (SETTINGS, GUID::from_u128(0x82a9f452_c5ce_4ef5_8203_3fc9a47f8171), false),
    (SETTINGS, GUID::from_u128(0xc95d91ae_b247_4d6d_8661_7dd5d6a0f85b), false),
];

impl From<windows::core::Error> for Fault {
    fn from(e: windows::core::Error) -> Self {
        Fault::Lost(format!("Bluetooth, kod {:08x}", e.code().0))
    }
}

/// Czeka na odpowiedź Windows, ale nie dłużej niż `secs`.
fn wait<T: RuntimeType + 'static>(op: windows::core::Result<IAsyncOperation<T>>, secs: u64) -> Result<T> {
    let (op, start) = (op?, Instant::now());
    while op.Status()? == AsyncStatus::Started {
        if start.elapsed().as_secs() >= secs {
            let _ = op.Cancel();
            return Err(Fault::Lost("aparat nie odpowiada przez Bluetooth".into()));
        }
        sleep(Duration::from_millis(15));
    }
    Ok(op.GetResults()?)
}
fn fine(s: GattCommunicationStatus, what: &str) -> Result<()> {
    match s {
        GattCommunicationStatus::Success => Ok(()),
        GattCommunicationStatus::AccessDenied => {
            Err(Fault::Needs("Windows nie ma dostępu do aparatu przez Bluetooth. Sparuj aparat w ustawieniach Windows jeszcze raz.".into()))
        }
        s => Err(Fault::Lost(format!("Bluetooth, {what}, stan {}", s.0))),
    }
}
fn bytes(b: &IBuffer) -> Result<Vec<u8>> {
    let r = DataReader::FromBuffer(b)?;
    let mut v = vec![0; r.UnconsumedBufferLength()? as usize];
    r.ReadBytes(&mut v)?;
    Ok(v)
}

#[derive(Clone)]
pub struct Found {
    /// Tylko do połączenia, nie do pokazywania ani zapisywania.
    address: u64,
    kind: BluetoothAddressType,
    pub name: String,
    /// Siła sygnału w dBm.
    pub signal: i16,
}

/// Szuka aparatów Fujifilm. Kończy chwilę po znalezieniu pierwszego.
pub fn find(secs: u64, stop: &AtomicBool) -> Result<Vec<Found>> {
    let seen: Arc<Mutex<BTreeMap<u64, (Found, bool)>>> = Arc::default();
    let w = BluetoothLEAdvertisementWatcher::new()?;
    w.SetScanningMode(BluetoothLEScanningMode::Active)?;
    let own = seen.clone();
    w.Received(&TypedEventHandler::new(move |_, e: windows::core::Ref<BluetoothLEAdvertisementReceivedEventArgs>| {
        let e = e.ok()?;
        let ad = e.Advertisement()?;
        let fuji =
            ad.ServiceUuids()?.into_iter().any(|u| ADVERTS.contains(&u)) || ad.ManufacturerData()?.into_iter().any(|m| m.CompanyId().is_ok_and(|c| c == FUJI));
        let (address, name) = (e.BluetoothAddress()?, ad.LocalName()?.to_string_lossy());
        // nazwa i usługi potrafią przyjść w osobnych pakietach
        let mut seen = own.lock().unwrap_or_else(|e| e.into_inner());
        let f = seen.entry(address).or_insert((Found { address, kind: e.BluetoothAddressType()?, name: String::new(), signal: 0 }, false));
        f.1 |= fuji;
        f.0.signal = e.RawSignalStrengthInDBm()?;
        if !name.trim().is_empty() {
            f.0.name = name.trim().into();
        }
        Ok(())
    }))?;
    w.Start().map_err(|_| Fault::Needs("Włącz Bluetooth w Windows.".into()))?;
    let (start, mut first) = (Instant::now(), None);
    let list = loop {
        sleep(Duration::from_millis(100));
        let list: Vec<Found> = seen.lock().unwrap_or_else(|e| e.into_inner()).values().filter(|f| f.1 && !f.0.name.is_empty()).map(|f| f.0.clone()).collect();
        if !list.is_empty() {
            first.get_or_insert_with(Instant::now);
        }
        if first.is_some_and(|t| t.elapsed().as_millis() > 1500) || start.elapsed().as_secs() >= secs || stop.load(Ordering::SeqCst) {
            break list;
        }
    };
    let _ = w.Stop();
    Ok(list)
}

/// Połączenie Bluetooth. Trzyma się je do końca pobierania.
pub struct Awake {
    device: BluetoothLEDevice,
    fields: Vec<(GUID, GattCharacteristic)>,
    _services: Vec<GattDeviceService>,
}

impl Awake {
    fn connect(found: &Found) -> Result<Self> {
        let device = wait(BluetoothLEDevice::FromBluetoothAddressWithBluetoothAddressTypeAsync(found.address, found.kind), 15)?;
        if !device.DeviceInformation()?.Pairing()?.IsPaired()? {
            return Err(Fault::Needs("Aparat nie jest sparowany z tym komputerem. Sparuj go w ustawieniach Bluetooth w Windows.".into()));
        }
        // pierwsze zapytanie dopiero nawiązuje połączenie i bywa, że przepada
        let mut last = Fault::Lost("Bluetooth".into());
        for _ in 0..3 {
            let r = wait(device.GetGattServicesWithCacheModeAsync(BluetoothCacheMode::Uncached), 20)
                .and_then(|r| fine(r.Status()?, "usługi").and_then(|_| Ok(r.Services()?)));
            match r {
                Err(e) => last = e,
                Ok(list) => {
                    let mut a = Self { device, fields: vec![], _services: vec![] };
                    for s in list {
                        if [PAIRING, FUNCTIONS, CONFIG, SETTINGS, OTHER].contains(&s.Uuid()?) {
                            let r = wait(s.GetCharacteristicsWithCacheModeAsync(BluetoothCacheMode::Uncached), 15)?;
                            fine(r.Status()?, "pola")?;
                            for c in r.Characteristics()? {
                                a.fields.push((c.Uuid()?, c));
                            }
                            a._services.push(s);
                        }
                    }
                    return Ok(a);
                }
            }
            sleep(Duration::from_millis(700));
        }
        Err(last)
    }
    fn field(&self, id: GUID) -> Result<&GattCharacteristic> {
        self.fields.iter().find(|f| f.0 == id).map(|f| &f.1).ok_or(Fault::Needs("Ten aparat nie pozwala uruchomić Wi-Fi przez Bluetooth.".into()))
    }
    fn read(&self, id: GUID) -> Result<Vec<u8>> {
        let r = wait(self.field(id)?.ReadValueWithCacheModeAsync(BluetoothCacheMode::Uncached), 10)?;
        fine(r.Status()?, "odczyt")?;
        bytes(&r.Value()?)
    }
    fn word(&self, id: GUID) -> Result<String> {
        String::from_utf8(self.read(id)?.into_iter().take_while(|b| *b != 0).collect()).map_err(|_| Fault::Odd("dane sieci".into()))
    }
    fn write(&self, id: GUID, data: &[u8]) -> Result<()> {
        let w = DataWriter::new()?;
        w.WriteBytes(data)?;
        fine(wait(self.field(id)?.WriteValueWithOptionAsync(&w.DetachBuffer()?, GattWriteOption::WriteWithResponse), 10)?, "zapis")
    }
    fn listen(&self, id: GUID, confirmed: bool) -> Result<()> {
        use GattClientCharacteristicConfigurationDescriptorValue as How;
        fine(wait(self.field(id)?.WriteClientCharacteristicConfigurationDescriptorAsync(if confirmed { How::Indicate } else { How::Notify }), 5)?, "nasłuch")
    }
    pub fn connected(&self) -> bool {
        self.device.ConnectionStatus().is_ok_and(|s| s == BluetoothConnectionStatus::Connected)
    }
}

/// Łączy się z aparatem i prosi go o włączenie Wi-Fi. `log` dostaje kolejne kroki, bez danych sieci.
pub fn wake(found: &Found, stop: &AtomicBool, log: &dyn Fn(&str)) -> Result<(Network, Awake)> {
    let check = || if stop.load(Ordering::SeqCst) { Err(Fault::Stopped) } else { Ok(()) };
    let a = Awake::connect(found)?;
    log("połączono przez Bluetooth");
    check()?;
    let status = a.read(STATUS)?;
    if status.len() != 4 {
        return Err(Fault::Odd("stan parowania".into()));
    }
    a.write(STATUS, &[status[0], status[1], status[2], 0x20])?;
    a.write(NAME, CLIENT.as_bytes())?;
    log("przedstawiono program");

    // najpierw nasłuch: odpowiedź potrafi przyjść przed potwierdzeniem zapisu
    let (tx, rx) = channel();
    a.field(WIFI_STATE)?.ValueChanged(&TypedEventHandler::new(move |_, e: windows::core::Ref<GattValueChangedEventArgs>| {
        let _ = tx.send(bytes(&e.ok()?.CharacteristicValue()?).unwrap_or_default());
        Ok(())
    }))?;
    a.listen(WIFI_STATE, true)?;
    let on = EVENTS.iter().filter(|(_, id, confirmed)| a.listen(*id, *confirmed).is_ok()).count();
    log(&format!("włączono nasłuch, dodatkowych pól {on} z {}", EVENTS.len()));
    check()?;

    let ssid = a.word(SSID)?;
    let (start, mut tries) = (Instant::now(), 0);
    a.write(LAUNCH, &[3, 0])?;
    loop {
        check()?;
        if start.elapsed().as_secs() > 25 {
            return Err(Fault::Needs("Aparat nie włączył Wi-Fi. Wyjdź na nim z menu i spróbuj jeszcze raz.".into()));
        }
        let state = match rx.recv_timeout(Duration::from_millis(300)) {
            Ok(s) => s,
            Err(RecvTimeoutError::Timeout) => continue,
            Err(_) => return Err(Fault::Lost("Bluetooth".into())),
        };
        log(&format!("stan Wi-Fi aparatu: {state:02x?}"));
        match state.first() {
            Some(1) => break,
            Some(2) => {}
            // zajęty, na przykład zapisuje jeszcze zdjęcie
            Some(0) if tries < 2 => {
                tries += 1;
                sleep(Duration::from_millis(600));
                a.write(LAUNCH, &[3, 0])?;
            }
            Some(0) => return Err(Fault::Needs("Aparat jest zajęty. Wyjdź na nim z menu albo z podglądu zdjęć i spróbuj jeszcze raz.".into())),
            _ => return Err(Fault::Odd("stan Wi-Fi".into())),
        }
    }
    let (again, password) = (a.word(SSID)?, a.word(PASSWORD)?);
    if again != ssid {
        log("aparat zmienił nazwę sieci");
    }
    Ok((Network { ssid: again, password }, a))
}
