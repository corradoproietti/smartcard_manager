use std::ffi::{c_char, c_int, c_uchar, c_ulong, c_void, CString};
use std::fs;
use std::path::Path;
use std::process::Command;
use std::ptr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;
use x509_parser::prelude::*;

use smartcard_driver::apdu::StatusWord;
pub use smartcard_driver::card::CardModel;
use smartcard_driver::cns::{PersonalData, PersonalDataExtra, PersonalDataVar};
pub use smartcard_driver::crypto::sha256;
use smartcard_driver::pcsc::{
    cancel_context_handle, PcscContext, ScardReaderState, MAX_ATR_SIZE, SCARD_E_CANCELLED,
    SCARD_E_TIMEOUT, SCARD_INFINITE, SCARD_PNP_NOTIFICATION, SCARD_STATE_CHANGED,
    SCARD_STATE_PRESENT, SCARD_STATE_UNAWARE,
};
use smartcard_driver::pkcs11::types::*;

unsafe extern "C" {
    fn dlopen(filename: *const c_char, flags: c_int) -> *mut c_void;
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
    fn dlerror() -> *const c_char;
}

const RTLD_NOW: c_int = 2;
const RTLD_LOCAL: c_int = 0;

struct Pkcs11Client {
    pub fns: &'static CK_FUNCTION_LIST,
}

unsafe impl Send for Pkcs11Client {}
unsafe impl Sync for Pkcs11Client {}

static PKCS11_CLIENT: OnceLock<Result<Pkcs11Client, String>> = OnceLock::new();

/// Seleziona il percorso della libreria PKCS#11 (.so) da caricare dinamicamente
fn resolve_pkcs11_module_path() -> String {
    if let Ok(env_path) = std::env::var("ATE_PKCS11_MODULE") {
        if Path::new(&env_path).exists() {
            return env_path;
        }
    }

    "/usr/local/lib/pkcs11/libate_pkcs11.so".to_string()
}

fn get_pkcs11_client() -> Result<&'static Pkcs11Client, String> {
    let res = PKCS11_CLIENT.get_or_init(|| unsafe {
        let path = resolve_pkcs11_module_path();
        let c_path = CString::new(path.as_str()).map_err(|e| format!("Percorso modulo non valido: {}", e))?;
        let handle = dlopen(c_path.as_ptr(), RTLD_NOW | RTLD_LOCAL);
        if handle.is_null() {
            let err_ptr = dlerror();
            let err_msg = if err_ptr.is_null() {
                "Errore sconosciuto".to_string()
            } else {
                std::ffi::CStr::from_ptr(err_ptr).to_string_lossy().to_string()
            };
            return Err(format!("Impossibile caricare il modulo PKCS#11 '{}': {}", path, err_msg));
        }

        let sym_name = CString::new("C_GetFunctionList").unwrap();
        let sym = dlsym(handle, sym_name.as_ptr());
        if sym.is_null() {
            return Err(format!("Simbolo C_GetFunctionList non trovato in '{}'", path));
        }

        type GetFnList = unsafe extern "C" fn(*mut *const CK_FUNCTION_LIST) -> CK_RV;
        let get_fn_list: GetFnList = std::mem::transmute(sym);

        let mut fn_list_ptr: *const CK_FUNCTION_LIST = ptr::null();
        let rv = get_fn_list(&mut fn_list_ptr);
        if rv != CKR_OK || fn_list_ptr.is_null() {
            return Err(format!("C_GetFunctionList fallita (CK_RV = 0x{:08X})", rv));
        }

        let fns = &*fn_list_ptr;
        let init_rv = (fns.C_Initialize)(ptr::null_mut());
        if init_rv != CKR_OK && init_rv != CKR_CRYPTOKI_ALREADY_INITIALIZED {
            return Err(format!("C_Initialize fallita (CK_RV = 0x{:08X})", init_rv));
        }

        Ok(Pkcs11Client { fns })
    });

    res.as_ref().map_err(|e| e.clone())
}

fn trim_padded_bytes(bytes: &[c_uchar]) -> String {
    String::from_utf8_lossy(bytes).trim().to_string()
}

fn model_from_pkcs11_str(s: &str) -> CardModel {
    match s.trim() {
        "ATe (OBC)" => CardModel::AteOberthurCosmo,
        "CMD2" => CardModel::IncardCmd2,
        "CMCC" => CardModel::IncardCmcc,
        "CMD" => CardModel::CardOsCmd1,
        _ => CardModel::AteOberthurCosmo,
    }
}

/// Legge gli oggetti di una determinata classe (`CKO_DATA` o `CKO_CERTIFICATE`) tramite API PKCS#11
unsafe fn read_p11_objects_by_class(
    fns: &CK_FUNCTION_LIST,
    session: CK_SESSION_HANDLE,
    obj_class: CK_OBJECT_CLASS,
) -> Result<Vec<(String, Vec<u8>)>, String> {
    let mut cls_val = obj_class;
    let mut tmpl = [CK_ATTRIBUTE {
        type_: CKA_CLASS,
        pValue: (&mut cls_val as *mut CK_OBJECT_CLASS) as *mut c_void,
        ulValueLen: std::mem::size_of::<CK_OBJECT_CLASS>() as c_ulong,
    }];

    let rv = unsafe { (fns.C_FindObjectsInit)(session, tmpl.as_mut_ptr(), 1) };
    if rv != CKR_OK {
        return Err(format!("C_FindObjectsInit fallita: 0x{:08X}", rv));
    }

    let mut handles = [0 as CK_OBJECT_HANDLE; 32];
    let mut found_count: c_ulong = 0;
    let rv_find = unsafe { (fns.C_FindObjects)(session, handles.as_mut_ptr(), 32, &mut found_count) };
    let _ = unsafe { (fns.C_FindObjectsFinal)(session) };

    if rv_find != CKR_OK {
        return Err(format!("C_FindObjects fallita: 0x{:08X}", rv_find));
    }

    let mut out = Vec::new();
    for &h in &handles[..found_count as usize] {
        // 1. Interroga le dimensioni di CKA_LABEL e CKA_VALUE
        let mut attr_query = [
            CK_ATTRIBUTE {
                type_: CKA_LABEL,
                pValue: ptr::null_mut(),
                ulValueLen: 0,
            },
            CK_ATTRIBUTE {
                type_: CKA_VALUE,
                pValue: ptr::null_mut(),
                ulValueLen: 0,
            },
        ];

        let rv_size = unsafe { (fns.C_GetAttributeValue)(session, h, attr_query.as_mut_ptr(), 2) };
        if rv_size != CKR_OK || attr_query[0].ulValueLen == !0 || attr_query[1].ulValueLen == !0 {
            continue;
        }

        let mut label_buf = vec![0u8; attr_query[0].ulValueLen as usize];
        let mut value_buf = vec![0u8; attr_query[1].ulValueLen as usize];

        attr_query[0].pValue = label_buf.as_mut_ptr() as *mut c_void;
        attr_query[1].pValue = value_buf.as_mut_ptr() as *mut c_void;

        let rv_val = unsafe { (fns.C_GetAttributeValue)(session, h, attr_query.as_mut_ptr(), 2) };
        if rv_val == CKR_OK {
            let label = String::from_utf8_lossy(&label_buf).to_string();
            out.push((label, value_buf));
        }
    }

    Ok(out)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CardState {
    NoReader,
    CardAbsent { reader: String },
    CardPresent { serial: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SlotWaitOutcome {
    Changed,
    Finalized,
    Error(String),
}

#[derive(Debug, Clone)]
pub struct CertDetail {
    pub label: String,
    pub der: Vec<u8>,
    pub subject: String,
    pub issuer: String,
    pub valid_from: String,
    pub valid_to: String,
    pub is_valid: bool,
    pub days_remaining: i64,
    pub serial_hex: String,
    pub key_usage: String,
    pub key_size_bits: usize,
    pub sha1_fingerprint: String,
    pub sha256_fingerprint: String,
}

#[derive(Debug, Clone)]
pub struct FullCardData {
    pub reader: String,
    pub atr_hex: String,
    pub model: CardModel,
    pub serial: String,
    pub personal_data: Option<PersonalData>,
    pub extra_data: Option<PersonalDataExtra>,
    pub var_data: Option<PersonalDataVar>,
    pub certificates: Vec<CertDetail>,
}

#[derive(Debug, Clone)]
pub enum PinTarget {
    CardPin,
    SignaturePin,
}

#[derive(Debug, Clone)]
pub enum PinResult {
    Success(String),
    Incorrect { retries_left: Option<u8>, sw_hex: String },
    Blocked(String),
    SecurityNotSatisfied(String),
    Error(String),
}

#[derive(Debug, Clone)]
pub struct DriverStatus {
    // Driver PKCS#11
    pub driver_path: String,
    pub driver_installed: bool,
    pub file_size_str: String,
    pub permissions_str: String,
    pub owner_str: String,
    pub last_modified_str: String,
    pub architecture: String,
    pub cryptoki_version: String,
    pub manufacturer: String,
    pub library_desc: String,
    pub library_version: String,
    pub card_compatibility: String,

    // Demoni & Sottosistema PC/SC
    pub pcscd_active: bool,
    pub pcscd_socket_active: bool,
    pub pcsclite_path: String,
    pub pcsclite_installed: bool,
    pub readers_found: Vec<String>,
}

/// Calcola l'hash SHA-1 (FIPS 180-1) per impronte digitali di certificati
pub fn sha1(data: &[u8]) -> [u8; 20] {
    let mut h0: u32 = 0x67452301;
    let mut h1: u32 = 0xEFCDAB89;
    let mut h2: u32 = 0x98BADCFE;
    let mut h3: u32 = 0x10325476;
    let mut h4: u32 = 0xC3D2E1F0;

    let ml = (data.len() as u64) * 8;
    let mut padded = data.to_vec();
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0x00);
    }
    padded.extend_from_slice(&ml.to_be_bytes());

    for chunk in padded.chunks(64) {
        let mut w = [0u32; 80];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([chunk[4 * i], chunk[4 * i + 1], chunk[4 * i + 2], chunk[4 * i + 3]]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }

        let mut a = h0;
        let mut b = h1;
        let mut c = h2;
        let mut d = h3;
        let mut e = h4;

        for i in 0..80 {
            let (f, k) = match i {
                0..=19 => ((b & c) | ((!b) & d), 0x5A827999),
                20..=39 => (b ^ c ^ d, 0x6ED9EBA1),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8F1BBCDC),
                _ => (b ^ c ^ d, 0xCA62C1D6),
            };
            let temp = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(w[i]);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = temp;
        }

        h0 = h0.wrapping_add(a);
        h1 = h1.wrapping_add(b);
        h2 = h2.wrapping_add(c);
        h3 = h3.wrapping_add(d);
        h4 = h4.wrapping_add(e);
    }

    let mut out = [0u8; 20];
    out[0..4].copy_from_slice(&h0.to_be_bytes());
    out[4..8].copy_from_slice(&h1.to_be_bytes());
    out[8..12].copy_from_slice(&h2.to_be_bytes());
    out[12..16].copy_from_slice(&h3.to_be_bytes());
    out[16..20].copy_from_slice(&h4.to_be_bytes());
    out
}

pub fn format_fingerprint(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|b| format!("{:02X}", b))
        .collect::<Vec<_>>()
        .join(":")
}

/// Controlla la presenza fisica della smart card nel lettore tramite PKCS#11 (`C_GetSlotList`, `C_GetSlotInfo`, `C_GetTokenInfo`)
pub fn check_card_presence() -> CardState {
    let client = match get_pkcs11_client() {
        Ok(c) => c,
        Err(_) => return CardState::NoReader,
    };
    let fns = client.fns;

    unsafe {
        let mut slot_count: c_ulong = 0;
        let rv = (fns.C_GetSlotList)(CK_FALSE, ptr::null_mut(), &mut slot_count);
        if rv != CKR_OK || slot_count == 0 {
            return CardState::NoReader;
        }

        let mut slot_info: CK_SLOT_INFO = std::mem::zeroed();
        if (fns.C_GetSlotInfo)(0, &mut slot_info) != CKR_OK {
            return CardState::NoReader;
        }

        let reader = trim_padded_bytes(&slot_info.slot_description);
        if (slot_info.flags & CKF_TOKEN_PRESENT) == 0 {
            return CardState::CardAbsent { reader };
        }

        let mut token_info: CK_TOKEN_INFO = std::mem::zeroed();
        if (fns.C_GetTokenInfo)(0, &mut token_info) != CKR_OK {
            return CardState::CardAbsent { reader };
        }

        let serial = trim_padded_bytes(&token_info.serial_number);
        CardState::CardPresent { serial }
    }
}

struct PcscWaitGuard<'a> {
    slot: &'a Mutex<c_ulong>,
}

impl<'a> PcscWaitGuard<'a> {
    fn arm(slot: &'a Mutex<c_ulong>, handle: c_ulong) -> Self {
        if let Ok(mut g) = slot.lock() {
            *g = handle;
        }
        Self { slot }
    }
}

impl Drop for PcscWaitGuard<'_> {
    fn drop(&mut self) {
        if let Ok(mut g) = self.slot.lock() {
            *g = 0;
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
struct PcscSnapshot {
    entries: Vec<(String, bool, Vec<u8>)>,
}

fn capture_pcsc_snapshot(ctx: &PcscContext) -> (PcscSnapshot, Vec<c_ulong>) {
    let readers = ctx.list_readers().unwrap_or_default();
    if readers.is_empty() {
        return (PcscSnapshot { entries: Vec::new() }, Vec::new());
    }

    let mut valid_names = Vec::with_capacity(readers.len());
    let mut c_names = Vec::with_capacity(readers.len());
    for name in readers {
        if let Ok(c_name) = CString::new(name.as_str()) {
            valid_names.push(name);
            c_names.push(c_name);
        }
    }

    let mut states: Vec<ScardReaderState> = c_names
        .iter()
        .map(|c_name| ScardReaderState {
            sz_reader: c_name.as_ptr(),
            dw_current_state: SCARD_STATE_UNAWARE,
            ..Default::default()
        })
        .collect();
    let _ = ctx.get_status_change(0, &mut states);

    let mut entries = Vec::with_capacity(states.len());
    let mut raw_states = Vec::with_capacity(states.len());
    for (name, st) in valid_names.into_iter().zip(states.iter()) {
        let present = (st.dw_event_state & SCARD_STATE_PRESENT) != 0;
        let atr_len = if present {
            (st.cb_atr as usize).min(MAX_ATR_SIZE)
        } else {
            0
        };
        entries.push((name, present, st.rgb_atr[..atr_len].to_vec()));
        raw_states.push(st.dw_event_state & !SCARD_STATE_CHANGED);
    }

    (PcscSnapshot { entries }, raw_states)
}

fn wait_pcsc_event(stop_flag: &AtomicBool, pcsc_wait_handle: &Mutex<c_ulong>) -> SlotWaitOutcome {
    let ctx = match PcscContext::establish() {
        Ok(c) => c,
        Err(e) => return SlotWaitOutcome::Error(format!("PC/SC non disponibile: {}", e)),
    };
    let _guard = PcscWaitGuard::arm(pcsc_wait_handle, ctx.raw_handle());
    if stop_flag.load(Ordering::SeqCst) {
        return SlotWaitOutcome::Finalized;
    }

    let pnp_cstr = CString::new(SCARD_PNP_NOTIFICATION).expect("Costante PnP valida");
    let mut pnp_known_state = SCARD_STATE_UNAWARE;
    let mut pnp_probe = [ScardReaderState {
        sz_reader: pnp_cstr.as_ptr(),
        dw_current_state: SCARD_STATE_UNAWARE,
        ..Default::default()
    }];
    if ctx.get_status_change(0, &mut pnp_probe).is_ok() {
        pnp_known_state = pnp_probe[0].dw_event_state & !SCARD_STATE_CHANGED;
    }

    let (mut current_snap, mut current_raw_states) = capture_pcsc_snapshot(&ctx);
    let baseline = current_snap.clone();
    let mut unchanged_wakeups: u32 = 0;

    loop {
        if stop_flag.load(Ordering::SeqCst) {
            return SlotWaitOutcome::Finalized;
        }

        let reader_cstrs: Vec<CString> = current_snap
            .entries
            .iter()
            .filter_map(|(name, _, _)| CString::new(name.as_str()).ok())
            .collect();
        let mut watch_states = Vec::with_capacity(1 + reader_cstrs.len());
        watch_states.push(ScardReaderState {
            sz_reader: pnp_cstr.as_ptr(),
            dw_current_state: pnp_known_state,
            ..Default::default()
        });
        for (c_name, &raw_st) in reader_cstrs.iter().zip(current_raw_states.iter()) {
            watch_states.push(ScardReaderState {
                sz_reader: c_name.as_ptr(),
                dw_current_state: raw_st,
                ..Default::default()
            });
        }

        match ctx.get_status_change(SCARD_INFINITE, &mut watch_states) {
            Ok(()) => {
                pnp_known_state = watch_states[0].dw_event_state & !SCARD_STATE_CHANGED;
                if stop_flag.load(Ordering::SeqCst) {
                    return SlotWaitOutcome::Finalized;
                }
                let (next_snap, next_raw) = capture_pcsc_snapshot(&ctx);
                if next_snap != baseline {
                    return SlotWaitOutcome::Changed;
                }
                current_snap = next_snap;
                current_raw_states = next_raw;
                unchanged_wakeups = unchanged_wakeups.saturating_add(1);
                if unchanged_wakeups > 3 {
                    std::thread::sleep(Duration::from_millis(100));
                }
            }
            Err(SCARD_E_TIMEOUT) => {
                unchanged_wakeups = 0;
            }
            Err(SCARD_E_CANCELLED) => return SlotWaitOutcome::Finalized,
            Err(code) => {
                return if stop_flag.load(Ordering::SeqCst) {
                    SlotWaitOutcome::Finalized
                } else {
                    SlotWaitOutcome::Error(format!("SCardGetStatusChange fallita: 0x{:08X}", code))
                };
            }
        }
    }
}

/// Attende un cambiamento di stato sui lettori o smart card senza polling periodico.
/// Usa `C_WaitForSlotEvent` di `libate_pkcs11.so`, ricadendo su PC/SC `SCardGetStatusChange` se necessario.
pub fn wait_for_slot_event_blocking(
    stop_flag: &AtomicBool,
    pcsc_wait_handle: &Mutex<c_ulong>,
) -> SlotWaitOutcome {
    if stop_flag.load(Ordering::SeqCst) {
        return SlotWaitOutcome::Finalized;
    }

    if let Ok(client) = get_pkcs11_client() {
        let mut slot_id: CK_SLOT_ID = 0;
        let rv = unsafe { (client.fns.C_WaitForSlotEvent)(0, &mut slot_id, ptr::null_mut()) };
        match rv {
            CKR_OK => return SlotWaitOutcome::Changed,
            CKR_CRYPTOKI_NOT_INITIALIZED => return SlotWaitOutcome::Finalized,
            CKR_FUNCTION_NOT_SUPPORTED => return wait_pcsc_event(stop_flag, pcsc_wait_handle),
            _ => {
                return if stop_flag.load(Ordering::SeqCst) {
                    SlotWaitOutcome::Finalized
                } else {
                    wait_pcsc_event(stop_flag, pcsc_wait_handle)
                };
            }
        }
    }

    wait_pcsc_event(stop_flag, pcsc_wait_handle)
}

/// Annulla l'eventuale attesa bloccante su PKCS#11 / PC/SC durante la chiusura della finestra.
pub fn shutdown_pkcs11_events(pcsc_wait_handle: &Mutex<c_ulong>) {
    if let Ok(guard) = pcsc_wait_handle.lock() {
        if *guard != 0 {
            let _ = cancel_context_handle(*guard);
        }
    }
    if let Some(Ok(client)) = PKCS11_CLIENT.get() {
        unsafe {
            let _ = (client.fns.C_Finalize)(ptr::null_mut());
        }
    }
}

/// Esegue la lettura completa di tutte le informazioni dalla smart card tramite PKCS#11
pub fn read_full_card() -> Result<FullCardData, String> {
    let client = get_pkcs11_client()?;
    let fns = client.fns;

    unsafe {
        let mut slot_count: c_ulong = 0;
        let rv = (fns.C_GetSlotList)(CK_FALSE, ptr::null_mut(), &mut slot_count);
        if rv != CKR_OK || slot_count == 0 {
            return Err("Nessun lettore smart card collegato (PKCS#11 C_GetSlotList = 0).".into());
        }

        let mut slot_info: CK_SLOT_INFO = std::mem::zeroed();
        let rv_slot = (fns.C_GetSlotInfo)(0, &mut slot_info);
        if rv_slot != CKR_OK {
            return Err(format!("C_GetSlotInfo fallita: 0x{:08X}", rv_slot));
        }
        let reader = trim_padded_bytes(&slot_info.slot_description);

        if (slot_info.flags & CKF_TOKEN_PRESENT) == 0 {
            return Err(format!("Nessuna smart card presente nel lettore '{}'.", reader));
        }

        let mut token_info: CK_TOKEN_INFO = std::mem::zeroed();
        let rv_tok = (fns.C_GetTokenInfo)(0, &mut token_info);
        if rv_tok != CKR_OK {
            return Err(format!("C_GetTokenInfo fallita: 0x{:08X}", rv_tok));
        }

        let serial = trim_padded_bytes(&token_info.serial_number);
        let model = model_from_pkcs11_str(&trim_padded_bytes(&token_info.model));

        let mut session: CK_SESSION_HANDLE = 0;
        let rv_sess = (fns.C_OpenSession)(0, CKF_SERIAL_SESSION, ptr::null_mut(), ptr::null_mut(), &mut session);
        if rv_sess != CKR_OK {
            return Err(format!("C_OpenSession fallita: 0x{:08X}", rv_sess));
        }

        let mut atr_hex = String::new();
        let mut personal_data = None;
        let mut extra_data = None;
        let mut var_data = None;

        // 1. Lettura oggetti CKO_DATA (ATR e Dati Anagrafici/Militari) via PKCS#11
        if let Ok(data_objs) = read_p11_objects_by_class(fns, session, CKO_DATA) {
            for (label, val) in data_objs {
                match label.as_str() {
                    "ATR_HEX" => atr_hex = String::from_utf8_lossy(&val).to_string(),
                    "EF_DATI_PERSONALI" => personal_data = PersonalData::from_bytes(&val),
                    "EF_DATI_AGGIUNTIVI" => extra_data = PersonalDataExtra::from_bytes(&val),
                    "EF_DATI_VARIABILI" => var_data = PersonalDataVar::from_bytes(&val),
                    _ => {}
                }
            }
        }

        // 2. Lettura oggetti CKO_CERTIFICATE (X.509) via PKCS#11
        let mut certificates = Vec::new();
        if let Ok(cert_objs) = read_p11_objects_by_class(fns, session, CKO_CERTIFICATE) {
            for (label, der) in cert_objs {
                if der.is_empty() {
                    continue;
                }
                if label == "Firma Qualificata" {
                    if let Some(detail) = parse_certificate_detail("Firma Qualificata", &der) {
                        certificates.push(detail);
                    }
                } else if label == "CNS0" {
                    if let Some(detail) = parse_certificate_detail("Autenticazione CNS (CNS0)", &der) {
                        certificates.push(detail);
                    }
                }
            }
        }

        let _ = (fns.C_CloseSession)(session);

        Ok(FullCardData {
            reader,
            atr_hex,
            model,
            serial,
            personal_data,
            extra_data,
            var_data,
            certificates,
        })
    }
}

fn parse_certificate_detail(label: &str, der: &[u8]) -> Option<CertDetail> {
    let (_, x509) = parse_x509_certificate(der).ok()?;
    let subject = x509.subject().to_string();
    let issuer = x509.issuer().to_string();

    let not_before_ts = x509.validity().not_before.timestamp();
    let not_after_ts = x509.validity().not_after.timestamp();

    let valid_from = chrono::DateTime::from_timestamp(not_before_ts, 0)
        .map(|dt| dt.format("%d/%m/%Y %H:%M:%S UTC").to_string())
        .unwrap_or_else(|| x509.validity().not_before.to_string());
    let valid_to = chrono::DateTime::from_timestamp(not_after_ts, 0)
        .map(|dt| dt.format("%d/%m/%Y %H:%M:%S UTC").to_string())
        .unwrap_or_else(|| x509.validity().not_after.to_string());

    let now_ts = chrono::Utc::now().timestamp();
    let is_valid = now_ts >= not_before_ts && now_ts <= not_after_ts;
    let days_remaining = (not_after_ts - now_ts) / 86400;

    let serial_hex = x509.raw_serial_as_string();

    let mut usages = Vec::new();
    for ext in x509.extensions() {
        if let ParsedExtension::KeyUsage(ku) = ext.parsed_extension() {
            if ku.digital_signature() {
                usages.push("Firma Digitale");
            }
            if ku.non_repudiation() {
                usages.push("Non Ripudio (Firma Qualificata)");
            }
            if ku.key_encipherment() {
                usages.push("Cifratura Chiave");
            }
            if ku.data_encipherment() {
                usages.push("Cifratura Dati");
            }
        }
        if let ParsedExtension::ExtendedKeyUsage(eku) = ext.parsed_extension() {
            if eku.client_auth {
                usages.push("Autenticazione Client (CNS/SSL)");
            }
            if eku.code_signing {
                usages.push("Firma Codice");
            }
            if eku.email_protection {
                usages.push("Protezione Email");
            }
        }
    }

    let key_usage = if usages.is_empty() {
        "Generico / Standard X.509".to_string()
    } else {
        usages.join(", ")
    };

    let key_size_bits = x509
        .public_key()
        .parsed()
        .ok()
        .map(|pk| match pk {
            x509_parser::public_key::PublicKey::RSA(rsa) => rsa.modulus.len() * 8,
            _ => 2048,
        })
        .unwrap_or(2048);

    let sha1_fp = format_fingerprint(&sha1(der));
    let sha256_fp = format_fingerprint(&sha256(der));

    Some(CertDetail {
        label: label.to_string(),
        der: der.to_vec(),
        subject,
        issuer,
        valid_from,
        valid_to,
        is_valid,
        days_remaining,
        serial_hex,
        key_usage,
        key_size_bits,
        sha1_fingerprint: sha1_fp,
        sha256_fingerprint: sha256_fp,
    })
}

fn interpret_pkcs11_pin_result(rv: CK_RV, device_error: c_ulong) -> PinResult {
    if device_error != 0 {
        let sw = StatusWord(device_error as u16);
        if sw.is_success() {
            return PinResult::Success(format!("Operazione PKCS#11 eseguita con successo ({})", sw));
        } else if let Some(retries) = sw.pin_retries_remaining() {
            return PinResult::Incorrect {
                retries_left: Some(retries),
                sw_hex: format!("0x{:04X}", sw.0),
            };
        } else if sw.is_pin_blocked() {
            return PinResult::Blocked(
                "PIN bloccato per troppi tentativi errati (necessario sblocco con PUK)".into(),
            );
        } else if sw.is_security_status_not_satisfied() {
            return PinResult::SecurityNotSatisfied("Stato di sicurezza non soddisfatto (0x6982)".into());
        } else {
            return PinResult::Error(format!("Errore smart card (PKCS#11): {}", sw));
        }
    }

    match rv {
        CKR_OK => PinResult::Success("Operazione PKCS#11 completata con successo (CKR_OK)".into()),
        CKR_PIN_INCORRECT => PinResult::Incorrect {
            retries_left: None,
            sw_hex: "CKR_PIN_INCORRECT".into(),
        },
        CKR_PIN_LOCKED => PinResult::Blocked(
            "PIN bloccato (CKR_PIN_LOCKED - necessario sblocco con PUK)".into(),
        ),
        CKR_USER_NOT_LOGGED_IN => PinResult::SecurityNotSatisfied(
            "Stato di sicurezza non soddisfatto (CKR_USER_NOT_LOGGED_IN)".into(),
        ),
        _ => PinResult::Error(format!("Errore PKCS#11: 0x{:08X}", rv)),
    }
}

unsafe fn open_rw_session(fns: &CK_FUNCTION_LIST) -> Result<CK_SESSION_HANDLE, String> {
    let mut session: CK_SESSION_HANDLE = 0;
    let rv_open = unsafe {
        (fns.C_OpenSession)(
            0,
            CKF_SERIAL_SESSION | CKF_RW_SESSION,
            ptr::null_mut(),
            ptr::null_mut(),
            &mut session,
        )
    };
    if rv_open != CKR_OK {
        return Err(format!("PKCS#11 C_OpenSession fallita: 0x{:08X}", rv_open));
    }
    Ok(session)
}

/// Verifica il PIN della carta o di firma tramite PKCS#11 (`C_Login`)
pub fn execute_verify_pin(
    target: PinTarget,
    pin: &str,
    pin_carta_hierarchical: Option<&str>,
) -> Result<PinResult, String> {
    let client = get_pkcs11_client()?;
    let fns = client.fns;

    unsafe {
        let session = open_rw_session(fns)?;

        let rv_login = match target {
            PinTarget::CardPin => (fns.C_Login)(
                session,
                CKU_USER,
                pin.as_ptr() as *mut c_uchar,
                pin.len() as c_ulong,
            ),
            PinTarget::SignaturePin => {
                let payload = match pin_carta_hierarchical {
                    Some(pc) if !pc.trim().is_empty() => format!("{}\x1F{}", pc.trim(), pin.trim()),
                    _ => pin.trim().to_string(),
                };
                (fns.C_Login)(
                    session,
                    CKU_CONTEXT_SPECIFIC,
                    payload.as_ptr() as *mut c_uchar,
                    payload.len() as c_ulong,
                )
            }
        };

        let mut sess_info: CK_SESSION_INFO = std::mem::zeroed();
        let _ = (fns.C_GetSessionInfo)(session, &mut sess_info);
        let _ = (fns.C_Logout)(session);
        let _ = (fns.C_CloseSession)(session);

        Ok(interpret_pkcs11_pin_result(rv_login, sess_info.device_error))
    }
}

/// Cambia il PIN della carta o di firma tramite PKCS#11 (`C_SetPIN`)
pub fn execute_change_pin(target: PinTarget, old_pin: &str, new_pin: &str) -> Result<PinResult, String> {
    let client = get_pkcs11_client()?;
    let fns = client.fns;

    unsafe {
        let session = open_rw_session(fns)?;

        let old_payload = match target {
            PinTarget::CardPin => format!("CNS:{}", old_pin.trim()),
            PinTarget::SignaturePin => format!("SIG:{}", old_pin.trim()),
        };

        let rv_set = (fns.C_SetPIN)(
            session,
            old_payload.as_ptr() as *mut c_uchar,
            old_payload.len() as c_ulong,
            new_pin.trim().as_ptr() as *mut c_uchar,
            new_pin.trim().len() as c_ulong,
        );

        let mut sess_info: CK_SESSION_INFO = std::mem::zeroed();
        let _ = (fns.C_GetSessionInfo)(session, &mut sess_info);
        let _ = (fns.C_CloseSession)(session);

        Ok(interpret_pkcs11_pin_result(rv_set, sess_info.device_error))
    }
}

/// Sblocca il PIN tramite PUK usando PKCS#11 (`C_Login(CKU_SO)` + `C_InitPIN`)
pub fn execute_unblock_pin(target: PinTarget, puk: &str, new_pin: &str) -> Result<PinResult, String> {
    let client = get_pkcs11_client()?;
    let fns = client.fns;

    unsafe {
        let session = open_rw_session(fns)?;

        let so_puk = match target {
            PinTarget::CardPin => format!("CNS:{}", puk.trim()),
            PinTarget::SignaturePin => format!("SIG:{}", puk.trim()),
        };

        let rv_so = (fns.C_Login)(
            session,
            CKU_SO,
            so_puk.as_ptr() as *mut c_uchar,
            so_puk.len() as c_ulong,
        );
        if rv_so != CKR_OK {
            let _ = (fns.C_CloseSession)(session);
            return Err(format!("PKCS#11 C_Login(CKU_SO) fallita: 0x{:08X}", rv_so));
        }

        let rv_init = (fns.C_InitPIN)(
            session,
            new_pin.trim().as_ptr() as *mut c_uchar,
            new_pin.trim().len() as c_ulong,
        );

        let mut sess_info: CK_SESSION_INFO = std::mem::zeroed();
        let _ = (fns.C_GetSessionInfo)(session, &mut sess_info);
        let _ = (fns.C_Logout)(session);
        let _ = (fns.C_CloseSession)(session);

        Ok(interpret_pkcs11_pin_result(rv_init, sess_info.device_error))
    }
}

/// Esporta un certificato in formato PEM (.pem / .crt) o binario DER (.cer)
pub fn export_certificate(der: &[u8], target_path: &str, pem_format: bool) -> Result<(), String> {
    if pem_format {
        let b64 = base64_encode(der);
        let mut pem = String::new();
        pem.push_str("-----BEGIN CERTIFICATE-----\n");
        for chunk in b64.as_bytes().chunks(64) {
            pem.push_str(std::str::from_utf8(chunk).unwrap_or(""));
            pem.push('\n');
        }
        pem.push_str("-----END CERTIFICATE-----\n");
        fs::write(target_path, pem).map_err(|e| format!("Salvataggio PEM fallito: {}", e))?;
    } else {
        fs::write(target_path, der).map_err(|e| format!("Salvataggio DER fallito: {}", e))?;
    }
    Ok(())
}

fn base64_encode(data: &[u8]) -> String {
    const CHARSET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((data.len() + 2) / 3 * 4);
    for chunk in data.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;

        out.push(CHARSET[((triple >> 18) & 0x3F) as usize] as char);
        out.push(CHARSET[((triple >> 12) & 0x3F) as usize] as char);
        if chunk.len() > 1 {
            out.push(CHARSET[((triple >> 6) & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(CHARSET[(triple & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

/// Legge lo stato dettagliato del driver PKCS#11 (interrogando C_GetInfo/C_GetSlotInfo) e dei demoni di sistema
pub fn check_driver_status() -> DriverStatus {
    let driver_path = resolve_pkcs11_module_path();
    let p = Path::new(&driver_path);
    let driver_installed = p.exists();

    let mut file_size_str = "N/D (File non trovato)".to_string();
    let mut permissions_str = "N/D".to_string();
    let mut owner_str = "N/D".to_string();
    let mut last_modified_str = "N/D".to_string();
    let mut architecture = "ELF 64-bit x86-64".to_string();

    let mut cryptoki_version = "2.40 (Standard OASIS PKCS#11)".to_string();
    let mut manufacturer = "ATe SmartCard / Rust Driver".to_string();
    let mut library_desc = "ATe PKCS#11 Module (ATe/CNS)".to_string();
    let mut library_version = "1.0.0".to_string();
    let card_compatibility = "Modello ATe (Oberthur/IDEMIA COSMO v7/v9) & CNS".to_string();

    if driver_installed {
        if let Ok(meta) = p.metadata() {
            use std::os::unix::fs::MetadataExt;
            use std::os::unix::fs::PermissionsExt;

            let size = meta.len();
            if size >= 1024 * 1024 {
                file_size_str = format!("{:.2} MB ({} bytes)", size as f64 / 1_048_576.0, size);
            } else {
                file_size_str = format!("{:.1} KB ({} bytes)", size as f64 / 1024.0, size);
            }

            let mode = meta.permissions().mode();
            permissions_str = format!("{:04o} (-rwxr-xr-x)", mode & 0o777);

            let uid = meta.uid();
            let gid = meta.gid();
            if uid == 0 && gid == 0 {
                owner_str = "root:root (amministratore)".to_string();
            } else {
                owner_str = format!("UID: {}, GID: {}", uid, gid);
            }

            if let Ok(modified) = meta.modified() {
                if let Ok(duration) = modified.duration_since(std::time::UNIX_EPOCH) {
                    if let Some(dt) = chrono::DateTime::from_timestamp(duration.as_secs() as i64, 0) {
                        let local: chrono::DateTime<chrono::Local> = chrono::DateTime::from(dt);
                        last_modified_str = local.format("%d/%m/%Y %H:%M:%S").to_string();
                    }
                }
            }
        }

        if let Ok(out) = Command::new("file").arg(&driver_path).output() {
            let desc = String::from_utf8_lossy(&out.stdout);
            if desc.contains("64-bit") && desc.contains("x86-64") {
                architecture = "ELF 64-bit x86-64 (DSO condivisa Linux)".to_string();
            } else if !desc.trim().is_empty() {
                if let Some((_, arch)) = desc.split_once(':') {
                    architecture = arch.trim().to_string();
                }
            }
        }
    }

    // Interroga dinamicamente C_GetInfo e C_GetSlotInfo dal modulo PKCS#11 caricato
    let mut readers_found = Vec::new();
    if let Ok(client) = get_pkcs11_client() {
        let fns = client.fns;
        unsafe {
            let mut info: CK_INFO = std::mem::zeroed();
            if (fns.C_GetInfo)(&mut info) == CKR_OK {
                cryptoki_version = format!(
                    "{}.{} (Standard OASIS PKCS#11)",
                    info.cryptoki_version.major, info.cryptoki_version.minor
                );
                manufacturer = trim_padded_bytes(&info.manufacturer_id);
                library_desc = trim_padded_bytes(&info.library_description);
                library_version = format!("{}.{}", info.library_version.major, info.library_version.minor);
            }

            let mut slot_count: c_ulong = 0;
            if (fns.C_GetSlotList)(CK_FALSE, ptr::null_mut(), &mut slot_count) == CKR_OK && slot_count > 0 {
                let mut slot_info: CK_SLOT_INFO = std::mem::zeroed();
                if (fns.C_GetSlotInfo)(0, &mut slot_info) == CKR_OK {
                    let r_name = trim_padded_bytes(&slot_info.slot_description);
                    if !r_name.is_empty() {
                        readers_found.push(r_name);
                    }
                }
            }
        }
    }

    // 2. Demone pcscd
    let pcscd_active = Command::new("systemctl")
        .args(["is-active", "pcscd"])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim() == "active")
        .unwrap_or(false);

    let pcscd_socket_active = Command::new("systemctl")
        .args(["is-active", "pcscd.socket"])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim() == "active")
        .unwrap_or(false);

    // 3. Libreria di runtime libpcsclite
    let sys_pcsclite = "/usr/lib/x86_64-linux-gnu/libpcsclite.so.1";
    let (pcsclite_installed, pcsclite_path) = if Path::new(sys_pcsclite).exists() {
        (true, sys_pcsclite.to_string())
    } else {
        (false, "Non rilevata".to_string())
    };

    DriverStatus {
        driver_path,
        driver_installed,
        file_size_str,
        permissions_str,
        owner_str,
        last_modified_str,
        architecture,
        cryptoki_version,
        manufacturer,
        library_desc,
        library_version,
        card_compatibility,
        pcscd_active,
        pcscd_socket_active,
        pcsclite_path,
        pcsclite_installed,
        readers_found,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_wait_respects_stop_flag() {
        let stop = AtomicBool::new(true);
        let wait_handle = Mutex::new(0 as c_ulong);
        assert_eq!(wait_for_slot_event_blocking(&stop, &wait_handle), SlotWaitOutcome::Finalized);
        // shutdown_pkcs11_events su handle 0 non deve fallire o andare in panico
        shutdown_pkcs11_events(&wait_handle);
    }

    #[test]
    fn test_card_state_equality_and_sha1() {
        assert_eq!(CardState::NoReader, CardState::NoReader);
        assert_ne!(
            CardState::CardAbsent { reader: "Reader A".into() },
            CardState::CardPresent { serial: "123".into() }
        );
        let digest = sha1(b"abc");
        assert_eq!(digest.len(), 20);
        assert_eq!(digest[0..3], [0xA9, 0x99, 0x3E]);
    }
}
