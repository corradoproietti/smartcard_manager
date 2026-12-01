# Smart Card Manager (`smartcard_manager`)

A native **Rust + GTK4** desktop application for managing **Modello ATe (Oberthur / IDEMIA COSMO v7 & v9, Incard CMD-2/CMCC, CardOS)** and **CNS (Carta Nazionale dei Servizi)** smart cards on Linux.

It operates as a lightweight PKCS#11 GUI frontend: at runtime it dynamically loads `libate_pkcs11.so` via `dlopen`/`dlsym`, while depending on the [`smartcard_driver`](https://github.com/corradoproietti/smartcard_driver) crate (`v0.2.0`) for Cryptoki v2.40 types, PC/SC event primitives, and CNS data structures.

---

## Features

### 1. Real-Time Event-Driven Card Monitoring & Event Console
- Uses **zero-polling event-driven monitoring** via PKCS#11 `C_WaitForSlotEvent` (backed by PC/SC `SCardGetStatusChange` / `SCardCancel`, with direct PC/SC fallback), updating the status banner immediately when a reader is attached/removed or a card is inserted/removed.
- Automatically enables or disables PIN operations and clears holder/certificate views on card removal.
- Integrated bottom **Event Log & Operation Console** with color-coded timestamps, **Clear**, and **Copy Log** to clipboard.
- Live runtime **Italian / English** language switcher in the header bar (`src/i18n.rs`, auto-detecting `LC_ALL`, `LC_MESSAGES`, and `LANG`).

### 2. Card Holder (`👤 Card Holder`)
Reads CNS `CKO_DATA` objects (`EF_DATI_PERSONALI`, `EF_DATI_AGGIUNTIVI`, `EF_DATI_VARIABILI`) exposed by the PKCS#11 token:
- **Personal Data**: Full Name, Tax Code (*Codice Fiscale*), Date & Place of Birth, Gender & Height, Citizenship, Residence Municipality & Address, Birth Registry details, Expatriation validity, Issuer code, Issue & Expiry dates.
- **Military & Service Data**: Rank, Branch / Organization, Category, Unit / Department, Current Assignment, Service Serial Number (*Matricola*), Geneva Category, Pension status, Absolute & Rank Seniority dates.

### 3. X.509 Certificate Inspector & Exporter (`📜 Certificates`)
- Lists certificates present on the token (**`Firma Qualificata`** and **`CNS0`**).
- Displays Subject, Issuer, UTC validity dates with remaining-day status, RSA key size, Key Usage & Extended Key Usage, formatted serial hex, and **SHA-1** / **SHA-256** fingerprints.
- Actions:
  - **Export (PEM / `.crt`)**
  - **Export (DER / `.cer`)**
  - **Copy Fingerprint** (both SHA-1 and SHA-256)

### 4. Dual-PIN & PUK Management (`🔑 PIN Management`)
All PIN/PUK operations run asynchronously in background threads using masked `gtk::PasswordEntry` dialogs:
- **Card PIN (CNS / Authentication, 5–8 digits)**: Verify (`C_Login(CKU_USER)`), Change (`C_SetPIN` with `CNS:` prefix), and Unblock with Card PUK (`C_Login(CKU_SO)` + `C_InitPIN`).
- **Digital Signature PIN (Qualified Signature, 8 digits)**: Verify (`C_Login(CKU_CONTEXT_SPECIFIC)` supporting optional hierarchical `Card PIN` + `Signature PIN` input), Change (`C_SetPIN` with `SIG:` prefix), and Unblock with Signature PUK.
- Parses and reports hardware remaining retry counters (`0x63Cx`), irreversible lock status (`0x6983`), and security prerequisite errors (`0x6982`).

### 5. Hardware & Driver Diagnostics (`💳 Hardware` & `⚙️ Driver & Services`)
- **Hardware Tab**: Displays active PC/SC reader, detected card model, hardware serial ID, hex ATR, associated PKCS#11 module path, ISO 7816-3 protocol, and chip power status.
- **Driver & Services Tab**: Inspects `libate_pkcs11.so` metadata (size, permissions, owner, last modified timestamp, ELF architecture via `file`), dynamically queries `C_GetInfo` and `C_GetSlotInfo`, checks `pcscd` / `pcscd.socket` (`systemctl is-active`) and `libpcsclite.so.1`, and provides one-click diagnostic buttons:
  - `pkcs11-tool -L` (Slot & Token test)
  - `pkcs11-tool -I` (Module info)
  - `ldd` (Dynamic library dependencies)

---

## Requirements

### Build Dependencies (Debian / Ubuntu / Linux Mint)
- **Rust toolchain** (Edition **2024**)
- GTK4 development libraries (`libgtk-4-dev`, `pkg-config`, `build-essential`)

### Runtime Dependencies
- `libgtk-4-1`
- `pcscd`, `libpcsclite1`
- `p11-kit`, `p11-kit-modules`, `libp11-kit0`
- `opensc` (provides `pkcs11-tool` for the diagnostic tab buttons)
- **PKCS#11 Driver**: `ate-pkcs11` providing `/usr/local/lib/pkcs11/libate_pkcs11.so` (customizable via `ATE_PKCS11_MODULE`)

---

## Building & Packaging

### Run from Source
```bash
git clone https://github.com/corradoproietti/smartcard_manager.git
cd smartcard_manager
cargo run --release
```

Note: The crate depends on [`smartcard_driver`](https://github.com/corradoproietti/smartcard_driver) at compile time for shared Cryptoki v2.40 types and CNS data structures, and loads `/usr/local/lib/pkcs11/libate_pkcs11.so` at runtime via `dlopen` (set `ATE_PKCS11_MODULE=/path/to/libate_pkcs11.so` to override). On startup, `SMARTCARD_MANAGER_GUI=1` is set in the process environment.

### Build Debian Package (`.deb`)
```bash
./scripts/build-deb.sh
sudo dpkg -i smartcard-manager_0.2.2_amd64.deb
```

The generated `.deb` installs:
- `/usr/bin/smartcard_manager`
- `/usr/share/applications/org.smartcard.smartcard_manager.desktop`
- Desktop icons under `/usr/share/icons/hicolor/` and `/usr/share/pixmaps/`

---

## Project Structure

```text
smartcard_manager/
├── Cargo.toml
├── Cargo.lock
├── LICENSE
├── README.md
├── resources/
│   ├── org.smartcard.smartcard_manager.desktop
│   ├── smartcard-icon-128.png
│   ├── smartcard-icon-48.png
│   └── smartcard-icon.png
├── scripts/
│   └── build-deb.sh            # Builds release binary and Debian package
└── src/
    ├── main.rs                 # GTK4 application entrypoint (`org.smartcard.smartcard_manager`)
    ├── i18n.rs                 # Runtime Italian / English localization
    ├── card_engine.rs          # Dynamic PKCS#11 client (`dlopen`), X.509 parser, PIN & diagnostics
    ├── style.css               # Adaptive GTK4 stylesheet
    └── ui/
        ├── mod.rs              # Shared grid and card UI builders
        ├── dialogs.rs          # Masked PIN/PUK & alert dialogs
        ├── tab_identity.rs     # Card holder personal & military data tab
        ├── tab_certificates.rs # X.509 inspection & PEM/DER export tab
        ├── tab_pin.rs          # Dual PIN/PUK management tab
        ├── tab_hardware.rs     # Reader & smart card hardware tab
        ├── tab_system.rs       # PKCS#11 module & PC/SC daemon diagnostics tab
        └── window.rs           # Main window, event-driven card monitor, runtime i18n, event console
```

---

## License

Licensed under the [MIT License](LICENSE).
