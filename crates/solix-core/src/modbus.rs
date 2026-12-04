//! Minimaler, rein lesender Modbus-TCP-Client.
//!
//! Implementiert ausschließlich `FC03` (Read Holding Registers) und `FC04`
//! (Read Input Registers). Schreibende Funktionen existieren bewusst nicht.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::time::Duration;

const TIMEOUT: Duration = Duration::from_secs(3);

pub struct ModbusTcpClient {
    stream: TcpStream,
    transaction_id: u16,
    unit_id: u8,
}

impl ModbusTcpClient {
    /// Baut eine Verbindung auf. `connect_fn` erlaubt es Plattformen
    /// (z. B. Android) einen eigenen Socket-Aufbau zu verwenden.
    pub fn connect(host: &str, port: u16, unit_id: u8) -> Result<Self, String> {
        let host = host.trim();
        let target = format!("{host}:{port}");
        let addresses: Vec<SocketAddr> = (host, port)
            .to_socket_addrs()
            .map_err(|error| crate::tr!("Could not resolve address: {error}", "Adresse konnte nicht aufgelöst werden: {error}"))?
            .collect();

        let mut last_error = None;
        for address in addresses {
            match TcpStream::connect_timeout(&address, TIMEOUT) {
                Ok(stream) => return Self::from_stream(stream, unit_id),
                Err(error) => last_error = Some(error),
            }
        }

        let reason = last_error
            .map(|error| error.to_string())
            .unwrap_or_else(|| crate::i18n::t("no valid address", "keine gültige Adresse").into());
        Err(crate::tr!("No connection to {target}: {reason}", "Keine Verbindung zu {target}: {reason}"))
    }

    /// Verwendet einen bereits verbundenen Stream.
    pub fn from_stream(stream: TcpStream, unit_id: u8) -> Result<Self, String> {
        stream
            .set_read_timeout(Some(TIMEOUT))
            .map_err(|error| error.to_string())?;
        stream
            .set_write_timeout(Some(TIMEOUT))
            .map_err(|error| error.to_string())?;
        let _ = stream.set_nodelay(true);
        Ok(Self {
            stream,
            transaction_id: 0,
            unit_id,
        })
    }

    pub fn read_input(&mut self, address: u16, count: u16) -> Result<Vec<u16>, String> {
        self.read_registers(0x04, address, count)
    }

    pub fn read_holding(&mut self, address: u16, count: u16) -> Result<Vec<u16>, String> {
        self.read_registers(0x03, address, count)
    }

    fn read_registers(&mut self, function: u8, address: u16, count: u16) -> Result<Vec<u16>, String> {
        if count == 0 || count > 125 {
            return Err(crate::i18n::t("Invalid Modbus register count", "Ungültige Modbus-Registeranzahl").into());
        }

        self.transaction_id = self.transaction_id.wrapping_add(1);
        let request = build_request(self.transaction_id, self.unit_id, function, address, count);
        self.stream
            .write_all(&request)
            .map_err(|error| crate::tr!("Modbus request failed: {error}", "Modbus-Anfrage fehlgeschlagen: {error}"))?;

        let mut header = [0_u8; 7];
        self.stream
            .read_exact(&mut header)
            .map_err(|error| crate::tr!("No Modbus response: {error}", "Keine Modbus-Antwort: {error}"))?;

        let length = validate_header(&header, self.transaction_id, self.unit_id)?;
        let mut payload = vec![0_u8; length - 1];
        self.stream
            .read_exact(&mut payload)
            .map_err(|error| crate::tr!("Incomplete Modbus response: {error}", "Unvollständige Modbus-Antwort: {error}"))?;

        parse_payload(&payload, function, address, count)
    }
}

pub(crate) fn build_request(tx: u16, unit_id: u8, function: u8, address: u16, count: u16) -> [u8; 12] {
    let mut request = [0_u8; 12];
    request[0..2].copy_from_slice(&tx.to_be_bytes());
    request[2..4].copy_from_slice(&0_u16.to_be_bytes());
    request[4..6].copy_from_slice(&6_u16.to_be_bytes());
    request[6] = unit_id;
    request[7] = function;
    request[8..10].copy_from_slice(&address.to_be_bytes());
    request[10..12].copy_from_slice(&count.to_be_bytes());
    request
}

pub(crate) fn validate_header(header: &[u8; 7], tx: u16, unit_id: u8) -> Result<usize, String> {
    let response_tx = u16::from_be_bytes([header[0], header[1]]);
    let protocol = u16::from_be_bytes([header[2], header[3]]);
    let length = u16::from_be_bytes([header[4], header[5]]) as usize;
    if response_tx != tx || protocol != 0 || header[6] != unit_id {
        return Err(crate::i18n::t("Invalid Modbus response header", "Ungültiger Modbus-Antwortkopf").into());
    }
    if !(2..=254).contains(&length) {
        return Err(crate::i18n::t("Invalid Modbus response length", "Ungültige Modbus-Antwortlänge").into());
    }
    Ok(length)
}

pub(crate) fn parse_payload(payload: &[u8], function: u8, address: u16, count: u16) -> Result<Vec<u16>, String> {
    if payload.first() == Some(&(function | 0x80)) {
        let code = payload.get(1).copied().unwrap_or(0);
        return Err(crate::tr!("Modbus exception 0x{code:02X} at register {address}", "Modbus-Ausnahme 0x{code:02X} bei Register {address}"));
    }
    if payload.first() != Some(&function) || payload.len() < 2 {
        return Err(crate::i18n::t("Unexpected Modbus function in response", "Unerwartete Modbus-Funktion in der Antwort").into());
    }

    let byte_count = payload[1] as usize;
    let expected = count as usize * 2;
    if byte_count != expected || payload.len() < byte_count + 2 {
        return Err(crate::tr!(
            "Wrong data length: expected {expected}, got {byte_count} bytes",
            "Falsche Datenlänge: erwartet {expected}, erhalten {byte_count} Byte"
        ));
    }

    Ok(payload[2..2 + byte_count]
        .chunks_exact(2)
        .map(|bytes| u16::from_be_bytes([bytes[0], bytes[1]]))
        .collect())
}

// ── Registerdekodierung ──────────────────────────────────────────────────────

pub fn register(block: &[u16], start: u16, address: u16) -> Option<u16> {
    block.get(address.checked_sub(start)? as usize).copied()
}

pub fn int32(block: &[u16], start: u16, address: u16) -> Option<i32> {
    uint32(block, start, address).map(|value| value as i32)
}

pub fn uint32(block: &[u16], start: u16, address: u16) -> Option<u32> {
    let high = register(block, start, address)? as u32;
    let low = register(block, start, address.checked_add(1)?)? as u32;
    Some((high << 16) | low)
}

pub fn decode_string(registers: &[u16]) -> String {
    let bytes: Vec<u8> = registers
        .iter()
        .flat_map(|value| value.to_be_bytes())
        .take_while(|byte| *byte != 0)
        .collect();
    String::from_utf8_lossy(&bytes).trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_big_endian_signed_values() {
        assert_eq!(int32(&[0x0000, 0x012C], 100, 100), Some(300));
        assert_eq!(int32(&[0xFFFF, 0xFED4], 100, 100), Some(-300));
        assert_eq!(int32(&[0x0000], 100, 100), None);
    }

    #[test]
    fn decodes_strings() {
        assert_eq!(decode_string(&[0x4131, 0x3758, 0x3800]), "A17X8");
    }

    #[test]
    fn builds_fc04_request() {
        let request = build_request(7, 1, 0x04, 10000, 51);
        assert_eq!(request, [0, 7, 0, 0, 0, 6, 1, 4, 0x27, 0x10, 0, 51]);
    }

    #[test]
    fn rejects_foreign_header() {
        assert!(validate_header(&[0, 8, 0, 0, 0, 5, 1], 7, 1).is_err());
        assert_eq!(validate_header(&[0, 7, 0, 0, 0, 5, 1], 7, 1), Ok(5));
    }

    #[test]
    fn parses_payload_and_exceptions() {
        assert_eq!(parse_payload(&[4, 4, 0, 1, 0, 2], 4, 0, 2), Ok(vec![1, 2]));
        assert!(parse_payload(&[0x84, 2], 4, 0, 2).unwrap_err().contains("0x02"));
        assert!(parse_payload(&[4, 2, 0, 1], 4, 0, 2).is_err());
    }
}
