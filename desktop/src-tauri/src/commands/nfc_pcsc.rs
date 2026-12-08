use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NfcReaderInfo {
    pub name: String,
    pub has_card: bool,
    pub atr_hex: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Ntag424ReadResult {
    pub reader: String,
    pub uid_hex: Option<String>,
    pub ats_hex: Option<String>,
    pub status: String,
}

/// List connected PC/SC readers (ACR122U / ACR1252U etc.).
#[tauri::command]
pub async fn nfc_list_readers() -> Result<Vec<NfcReaderInfo>, String> {
    tauri::async_runtime::spawn_blocking(|| list_readers_blocking())
        .await
        .map_err(|e| format!("nfc task join: {e}"))?
}

fn list_readers_blocking() -> Result<Vec<NfcReaderInfo>, String> {
    let ctx = pcsc::Context::establish(pcsc::Scope::User).map_err(|e| format!("pcsc context: {e}"))?;
    let mut buf = vec![0u8; 2048];
    let readers = match ctx.list_readers(&mut buf) {
        Ok(r) => r,
        Err(pcsc::Error::NoReadersAvailable) => return Ok(vec![]),
        Err(e) => return Err(format!("list readers: {e}")),
    };

    let mut out = Vec::new();
    for r in readers {
        let name = r.to_string_lossy().to_string();
        let has_card = ctx
            .connect(r, pcsc::ShareMode::Shared, pcsc::Protocols::ANY)
            .is_ok();
        out.push(NfcReaderInfo {
            name,
            has_card,
            atr_hex: None,
        });
    }
    Ok(out)
}

/// Attempt to read NTAG 424 DNA / ISO 14443-4 card UID via PC/SC APDU.
/// This is a scaffold for USB NFC tap; full SDM CMAC verification happens on backend.
#[tauri::command]
pub async fn nfc_read_ntag424(reader: Option<String>) -> Result<Ntag424ReadResult, String> {
    tauri::async_runtime::spawn_blocking(move || read_ntag424_blocking(reader))
        .await
        .map_err(|e| format!("nfc task join: {e}"))?
}

fn read_ntag424_blocking(reader: Option<String>) -> Result<Ntag424ReadResult, String> {
    let ctx = pcsc::Context::establish(pcsc::Scope::User).map_err(|e| format!("pcsc context: {e}"))?;
    let mut buf = vec![0u8; 2048];
    let readers: Vec<_> = match ctx.list_readers(&mut buf) {
        Ok(r) => r.collect(),
        Err(pcsc::Error::NoReadersAvailable) => {
            return Ok(Ntag424ReadResult {
                reader: reader.unwrap_or_default(),
                uid_hex: None,
                ats_hex: None,
                status: "NO_READER".to_string(),
            })
        }
        Err(e) => return Err(format!("list readers: {e}")),
    };

    let selected = if let Some(ref wanted) = reader {
        readers
            .into_iter()
            .find(|r| r.to_string_lossy().contains(wanted.as_str()))
    } else {
        readers.into_iter().next()
    };

    let Some(selected) = selected else {
        return Ok(Ntag424ReadResult {
            reader: reader.unwrap_or_default(),
            uid_hex: None,
            ats_hex: None,
            status: "NO_READER".to_string(),
        });
    };
    let reader_name = selected.to_string_lossy().to_string();

    let card = match ctx.connect(selected, pcsc::ShareMode::Shared, pcsc::Protocols::ANY) {
        Ok(c) => c,
        Err(pcsc::Error::NoSmartcard) => {
            return Ok(Ntag424ReadResult {
                reader: reader_name,
                uid_hex: None,
                ats_hex: None,
                status: "NO_CARD".to_string(),
            })
        }
        Err(e) => return Err(format!("connect card: {e}")),
    };

    // GET DATA UID: FF CA 00 00 00
    let apdu = [0xFF, 0xCA, 0x00, 0x00, 0x00];
    let mut recv = [0u8; 258];
    let resp = card.transmit(&apdu, &mut recv).map_err(|e| format!("transmit: {e}"))?;
    if resp.len() < 2 {
        return Ok(Ntag424ReadResult {
            reader: reader_name,
            uid_hex: None,
            ats_hex: None,
            status: "BAD_RESPONSE".to_string(),
        });
    }
    let sw1 = resp[resp.len() - 2];
    let sw2 = resp[resp.len() - 1];
    if sw1 == 0x90 && sw2 == 0x00 {
        let uid = &resp[..resp.len() - 2];
        Ok(Ntag424ReadResult {
            reader: reader_name,
            uid_hex: Some(hex::encode(uid)),
            ats_hex: None,
            status: "OK".to_string(),
        })
    } else {
        Ok(Ntag424ReadResult {
            reader: reader_name,
            uid_hex: None,
            ats_hex: None,
            status: format!("SW={:02X}{:02X}", sw1, sw2),
        })
    }
}
